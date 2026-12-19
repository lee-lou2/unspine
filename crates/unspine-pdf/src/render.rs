//! PDF raster rendering (`pdftoppm` subprocess with pluggable trait).

use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Output, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use image::codecs::jpeg::JpegEncoder;
use image::codecs::png::PngEncoder;
use image::imageops::FilterType;
use image::{DynamicImage, ImageEncoder, Rgb, RgbImage};
use tempfile::TempDir;
use tracing::debug;
use unspine_core::{AppError, NormBox};

/// Safe raw image payload ceiling (3.0 MB) leaving headroom for +33% base64 JSON inflation
/// under 4.0–4.5 MB provider request caps.
pub const DEFAULT_MAX_API_IMAGE_BYTES: usize = 3_000_000;

/// Hard pixel ceiling (100 MP) guarding against decompression/blueprint OOM bombs.
const MAX_RENDER_PIXELS: u64 = 100_000_000;

/// Subprocess safety limits shared across `render.rs` and `inspect.rs`.
pub(crate) const PDF_TOOL_TIMEOUT: Duration = Duration::from_secs(15);
pub(crate) const PDFTOPPM_TIMEOUT: Duration = Duration::from_secs(25);
pub(crate) const MAX_SUBPROCESS_STDOUT_BYTES: usize = 32 * 1024 * 1024;
const MAX_SUBPROCESS_STDERR_BYTES: usize = 1024 * 1024;

/// Execute a subprocess with concurrent bounded stdout/stderr draining and a hard wall timeout.
/// Kills and reaps the child immediately on timeout or stdout overflow.
pub(crate) fn run_command_with_timeout(
    cmd: &mut Command,
    timeout: Duration,
    max_stdout_bytes: usize,
    label: &str,
) -> Result<Output, AppError> {
    cmd.stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = cmd
        .spawn()
        .map_err(|e| AppError::InvalidPdf(format!("failed to invoke {label}: {e}")))?;

    let mut stdout_pipe = child
        .stdout
        .take()
        .ok_or_else(|| AppError::InvalidPdf(format!("failed to capture stdout for {label}")))?;
    let mut stderr_pipe = child
        .stderr
        .take()
        .ok_or_else(|| AppError::InvalidPdf(format!("failed to capture stderr for {label}")))?;

    let stdout_overflow = Arc::new(AtomicBool::new(false));
    let overflow_flag = Arc::clone(&stdout_overflow);
    let stdout_handle = thread::spawn(move || {
        let mut buf = Vec::new();
        let mut chunk = [0u8; 64 * 1024];
        loop {
            match stdout_pipe.read(&mut chunk) {
                Ok(0) => break,
                Ok(n) => {
                    if buf.len().saturating_add(n) > max_stdout_bytes {
                        overflow_flag.store(true, Ordering::Relaxed);
                        break;
                    }
                    buf.extend_from_slice(&chunk[..n]);
                }
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(_) => break,
            }
        }
        buf
    });

    let stderr_handle = thread::spawn(move || {
        let mut buf = Vec::new();
        let mut chunk = [0u8; 16 * 1024];
        loop {
            match stderr_pipe.read(&mut chunk) {
                Ok(0) => break,
                Ok(n) => {
                    if buf.len() < MAX_SUBPROCESS_STDERR_BYTES {
                        let keep = n.min(MAX_SUBPROCESS_STDERR_BYTES - buf.len());
                        buf.extend_from_slice(&chunk[..keep]);
                    }
                }
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(_) => break,
            }
        }
        buf
    });

    let start = Instant::now();
    let status: ExitStatus = loop {
        if stdout_overflow.load(Ordering::Relaxed) {
            let _ = child.kill();
            let _ = child.wait();
            let _ = stdout_handle.join();
            let _ = stderr_handle.join();
            return Err(AppError::InvalidPdf(format!(
                "{label} stdout exceeded {max_stdout_bytes} byte limit"
            )));
        }
        match child.try_wait() {
            Ok(Some(st)) => break st,
            Ok(None) => {
                if start.elapsed() >= timeout {
                    let _ = child.kill();
                    let _ = child.wait();
                    let _ = stdout_handle.join();
                    let _ = stderr_handle.join();
                    return Err(AppError::InvalidPdf(format!(
                        "{label} timed out after {}s",
                        timeout.as_secs()
                    )));
                }
                thread::sleep(Duration::from_millis(15));
            }
            Err(e) => {
                let _ = child.kill();
                let _ = child.wait();
                let _ = stdout_handle.join();
                let _ = stderr_handle.join();
                return Err(AppError::InvalidPdf(format!(
                    "failed waiting on {label}: {e}"
                )));
            }
        }
    };

    let stdout = stdout_handle.join().unwrap_or_default();
    let stderr = stderr_handle.join().unwrap_or_default();
    if stdout_overflow.load(Ordering::Relaxed) {
        return Err(AppError::InvalidPdf(format!(
            "{label} stdout exceeded {max_stdout_bytes} byte limit"
        )));
    }
    Ok(Output {
        status,
        stdout,
        stderr,
    })
}

pub(crate) fn is_subprocess_limit_error(err: &AppError) -> bool {
    let msg = err.to_string();
    msg.contains("timed out after") || msg.contains("stdout exceeded")
}

/// Availability status for Poppler CLI tools (for `unspine doctor`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PopplerStatus {
    pub available: bool,
    pub pdftoppm_path: Option<PathBuf>,
    pub pdftoppm_version: Option<String>,
    pub pdftotext_available: bool,
    pub pdfinfo_available: bool,
}

/// Target rendering purpose controlling DPI, pixel bounds, and 32px quantization.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum RenderPurpose {
    /// Fast layout planning image (1024–1440 px long edge, multiples of 32 px for Liquid patches).
    Planning,
    /// Interactive UI preview (~150 DPI, capped at 1800 px long edge).
    Preview,
    /// High-detail image for Vision LLM transcription (220–250 DPI, capped at 2400 px long edge).
    VlmHd,
    /// Crisp crop-source raster (300 DPI, capped at 4800 px long edge).
    CropSource,
    /// Explicit caller-defined parameters.
    Custom {
        dpi: f32,
        min_long_px: u32,
        max_long_px: u32,
        align_32: bool,
    },
}

impl RenderPurpose {
    fn params(self) -> (f32, u32, u32, bool) {
        match self {
            Self::Planning => (150.0, 1024, 1440, true),
            Self::Preview => (150.0, 900, 1800, false),
            Self::VlmHd => (240.0, 1536, 2400, false),
            Self::CropSource => (300.0, 1800, 4800, false),
            Self::Custom {
                dpi,
                min_long_px,
                max_long_px,
                align_32,
            } => (
                dpi.max(36.0),
                min_long_px.max(32),
                max_long_px.max(32),
                align_32,
            ),
        }
    }
}

/// Pluggable PDF rasterizer abstraction so Poppler, PDFium, or pure-Rust backends stay swappable.
pub trait PdfRenderer: Send + Sync {
    fn render_page_image(
        &self,
        pdf_path: &Path,
        page_num: u32,
        purpose: RenderPurpose,
    ) -> Result<DynamicImage, AppError>;

    fn render_region_image(
        &self,
        pdf_path: &Path,
        page_num: u32,
        bbox: NormBox,
        dpi: f32,
    ) -> Result<DynamicImage, AppError>;

    fn render_page_png(
        &self,
        pdf_path: &Path,
        page_num: u32,
        purpose: RenderPurpose,
    ) -> Result<Vec<u8>, AppError> {
        let img = self.render_page_image(pdf_path, page_num, purpose)?;
        encode_png(&img)
    }

    fn render_page_jpeg(
        &self,
        pdf_path: &Path,
        page_num: u32,
        purpose: RenderPurpose,
        max_bytes: usize,
    ) -> Result<Vec<u8>, AppError> {
        let img = self.render_page_image(pdf_path, page_num, purpose)?;
        encode_jpeg_under_limit(&img, max_bytes)
    }
}

/// Subprocess renderer backed by Poppler's `pdftoppm` (`-cropbox` enforced for coordinate parity).
#[derive(Debug, Clone)]
pub struct PopplerRenderer {
    pdftoppm_bin: PathBuf,
    pdfinfo_bin: PathBuf,
}

impl Default for PopplerRenderer {
    fn default() -> Self {
        Self::new()
    }
}

impl PopplerRenderer {
    pub fn new() -> Self {
        Self {
            pdftoppm_bin: PathBuf::from("pdftoppm"),
            pdfinfo_bin: PathBuf::from("pdfinfo"),
        }
    }

    pub fn with_bins(pdftoppm_bin: PathBuf, pdfinfo_bin: PathBuf) -> Self {
        Self {
            pdftoppm_bin,
            pdfinfo_bin,
        }
    }

    /// Render a page when displayed `(width_pt, height_pt)` are already known (skips `pdfinfo`).
    pub fn render_page_with_dims(
        &self,
        pdf_path: &Path,
        page_num: u32,
        width_pt: f32,
        height_pt: f32,
        purpose: RenderPurpose,
    ) -> Result<DynamicImage, AppError> {
        if page_num == 0 {
            return Err(AppError::InvalidPdf(
                "page_num is 1-based and must be >= 1".into(),
            ));
        }
        let (dpi, min_long, max_long, align_32) = purpose.params();
        let (target_w, target_h) =
            quantize_dimensions(width_pt, height_pt, dpi, min_long, max_long, align_32);

        let dir = TempDir::new()?;
        let out_prefix = dir.path().join("page");
        let mut cmd = Command::new(&self.pdftoppm_bin);
        cmd.args([
            "-cropbox",
            "-png",
            "-singlefile",
            "-f",
            &page_num.to_string(),
            "-l",
            &page_num.to_string(),
            "-scale-to-x",
            &target_w.to_string(),
            "-scale-to-y",
            &target_h.to_string(),
        ])
        .arg(pdf_path)
        .arg(&out_prefix);
        let status = run_command_with_timeout(
            &mut cmd,
            PDFTOPPM_TIMEOUT,
            MAX_SUBPROCESS_STDOUT_BYTES,
            "pdftoppm",
        )?;

        let png_path = dir.path().join("page.png");
        if !status.status.success() {
            let primary_stderr = String::from_utf8_lossy(&status.stderr).trim().to_string();
            // Retry once with `-r 150` (no `-scale-to-*`) for malformed JP2/JPX streams
            // that succeed in Poppler's native DPI render path (e.g. pdfjs_0151_bug_jpx).
            let fallback_prefix = dir.path().join("page_fallback");
            let mut fb_cmd = Command::new(&self.pdftoppm_bin);
            fb_cmd
                .args([
                    "-cropbox",
                    "-png",
                    "-singlefile",
                    "-r",
                    "150",
                    "-f",
                    &page_num.to_string(),
                    "-l",
                    &page_num.to_string(),
                ])
                .arg(pdf_path)
                .arg(&fallback_prefix);
            let fb_out = run_command_with_timeout(
                &mut fb_cmd,
                PDFTOPPM_TIMEOUT,
                MAX_SUBPROCESS_STDOUT_BYTES,
                "pdftoppm",
            )?;
            if !fb_out.status.success() {
                let fb_stderr = String::from_utf8_lossy(&fb_out.stderr);
                return Err(AppError::InvalidPdf(format!(
                    "pdftoppm failed on page {page_num}: {primary_stderr} (fallback -r 150: {})",
                    fb_stderr.trim()
                )));
            }
            let fb_png = dir.path().join("page_fallback.png");
            let img = image::open(&fb_png)
                .map_err(|e| AppError::InvalidPdf(format!("failed to decode fallback PNG: {e}")))?;
            if (img.width() as u64).saturating_mul(img.height() as u64) > MAX_RENDER_PIXELS {
                return Err(AppError::InvalidPdf(format!(
                    "fallback rendered image exceeds {MAX_RENDER_PIXELS} pixels on page {page_num}"
                )));
            }
            return Ok(if img.width() != target_w || img.height() != target_h {
                img.resize_exact(target_w, target_h, FilterType::Triangle)
            } else {
                img
            });
        }

        let img = image::open(&png_path)
            .map_err(|e| AppError::InvalidPdf(format!("failed to decode rendered PNG: {e}")))?;
        Ok(img)
    }

    fn query_page_dims_pt(&self, pdf_path: &Path, page_num: u32) -> Result<(f32, f32), AppError> {
        let mut cmd = Command::new(&self.pdfinfo_bin);
        cmd.args([
            "-f",
            &page_num.to_string(),
            "-l",
            &page_num.to_string(),
            "-box",
        ])
        .arg(pdf_path);
        let out = run_command_with_timeout(
            &mut cmd,
            PDF_TOOL_TIMEOUT,
            MAX_SUBPROCESS_STDOUT_BYTES,
            "pdfinfo",
        )?;

        if !out.status.success() {
            let stderr = String::from_utf8_lossy(&out.stderr);
            return Err(AppError::InvalidPdf(format!(
                "pdfinfo failed on page {page_num}: {}",
                stderr.trim()
            )));
        }

        let stdout = String::from_utf8_lossy(&out.stdout);
        parse_page_dims_from_pdfinfo(&stdout).ok_or_else(|| {
            AppError::InvalidPdf(format!(
                "could not determine page dimensions for page {page_num} from pdfinfo"
            ))
        })
    }
}

impl PdfRenderer for PopplerRenderer {
    fn render_page_image(
        &self,
        pdf_path: &Path,
        page_num: u32,
        purpose: RenderPurpose,
    ) -> Result<DynamicImage, AppError> {
        let (w_pt, h_pt) = self.query_page_dims_pt(pdf_path, page_num)?;
        self.render_page_with_dims(pdf_path, page_num, w_pt, h_pt, purpose)
    }

    fn render_region_image(
        &self,
        pdf_path: &Path,
        page_num: u32,
        bbox: NormBox,
        dpi: f32,
    ) -> Result<DynamicImage, AppError> {
        if page_num == 0 {
            return Err(AppError::InvalidPdf(
                "page_num is 1-based and must be >= 1".into(),
            ));
        }
        let (w_pt, h_pt) = self.query_page_dims_pt(pdf_path, page_num)?;
        let safe_dpi = dpi.clamp(72.0, 450.0);
        let full_w = ((w_pt / 72.0) * safe_dpi).round().max(1.0) as u64;
        let full_h = ((h_pt / 72.0) * safe_dpi).round().max(1.0) as u64;

        // Guard against enormous pages (e.g. A0 CAD sheets) at high DPI.
        let eff_dpi = if full_w.saturating_mul(full_h) > MAX_RENDER_PIXELS {
            let scale = (MAX_RENDER_PIXELS as f64 / (full_w.saturating_mul(full_h)) as f64).sqrt();
            (safe_dpi as f64 * scale).max(72.0) as f32
        } else {
            safe_dpi
        };

        let render_w = ((w_pt / 72.0) * eff_dpi).round().max(1.0) as u32;
        let render_h = ((h_pt / 72.0) * eff_dpi).round().max(1.0) as u32;
        let (x, y, rw, rh) = bbox.to_pixel_rect(render_w, render_h);

        let dir = TempDir::new()?;
        let out_prefix = dir.path().join("region");
        let mut cmd = Command::new(&self.pdftoppm_bin);
        cmd.args([
            "-cropbox",
            "-png",
            "-singlefile",
            "-r",
            &format!("{eff_dpi:.2}"),
            "-f",
            &page_num.to_string(),
            "-l",
            &page_num.to_string(),
            "-x",
            &x.to_string(),
            "-y",
            &y.to_string(),
            "-W",
            &rw.to_string(),
            "-H",
            &rh.to_string(),
        ])
        .arg(pdf_path)
        .arg(&out_prefix);
        let output = run_command_with_timeout(
            &mut cmd,
            PDFTOPPM_TIMEOUT,
            MAX_SUBPROCESS_STDOUT_BYTES,
            "pdftoppm region",
        )?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(AppError::InvalidPdf(format!(
                "pdftoppm region crop failed on page {page_num}: {}",
                stderr.trim()
            )));
        }

        let png_path = dir.path().join("region.png");
        let img = image::open(&png_path)
            .map_err(|e| AppError::InvalidPdf(format!("failed to decode region PNG: {e}")))?;
        Ok(img)
    }
}

/// Probe installed Poppler CLI utilities (`pdftoppm`, `pdftotext`, `pdfinfo`).
pub fn check_poppler_available() -> PopplerStatus {
    let pdftoppm_path = find_in_path("pdftoppm");
    let pdftoppm_version = pdftoppm_path
        .as_ref()
        .and_then(|p| probe_poppler_version(p));
    let pdftotext_available = find_in_path("pdftotext").is_some();
    let pdfinfo_available = find_in_path("pdfinfo").is_some();
    let available = pdftoppm_path.is_some() && pdftoppm_version.is_some();

    PopplerStatus {
        available,
        pdftoppm_path,
        pdftoppm_version,
        pdftotext_available,
        pdfinfo_available,
    }
}

fn find_in_path(bin: &str) -> Option<PathBuf> {
    let path_var = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path_var) {
        let cand = dir.join(bin);
        if cand.is_file() {
            return Some(cand);
        }
        #[cfg(windows)]
        {
            let exe = dir.join(format!("{bin}.exe"));
            if exe.is_file() {
                return Some(exe);
            }
        }
    }
    None
}

fn probe_poppler_version(bin: &Path) -> Option<String> {
    let mut cmd = Command::new(bin);
    cmd.arg("-v");
    let out = run_command_with_timeout(&mut cmd, Duration::from_secs(5), 64 * 1024, "pdftoppm -v")
        .ok()?;
    let text = format!(
        "{}\n{}",
        String::from_utf8_lossy(&out.stderr),
        String::from_utf8_lossy(&out.stdout)
    );
    text.lines()
        .find(|l| l.to_ascii_lowercase().contains("version"))
        .map(|l| l.trim().to_string())
}

/// Compute target pixel dimensions respecting DPI, min/max long-edge clamp,
/// 100 MP bomb guard, and optional rounding to multiples of 32 px (Liquid patch alignment).
pub fn quantize_dimensions(
    width_pt: f32,
    height_pt: f32,
    dpi: f32,
    min_long_px: u32,
    max_long_px: u32,
    align_32: bool,
) -> (u32, u32) {
    let w_pt = if width_pt.is_finite() && width_pt > 1.0 {
        width_pt
    } else {
        595.0
    };
    let h_pt = if height_pt.is_finite() && height_pt > 1.0 {
        height_pt
    } else {
        842.0
    };
    let long_pt = w_pt.max(h_pt);
    let raw_long = (long_pt / 72.0) * dpi.max(36.0);
    let clamped_long = raw_long.clamp(min_long_px as f32, max_long_px as f32);
    let scale = clamped_long / long_pt;

    let mut w = (w_pt * scale).round().max(32.0) as u32;
    let mut h = (h_pt * scale).round().max(32.0) as u32;

    if align_32 {
        w = round_to_32(w)
            .min(round_down_to_32(max_long_px.max(32)))
            .max(32);
        h = round_to_32(h)
            .min(round_down_to_32(max_long_px.max(32)))
            .max(32);
    }

    let pixels = (w as u64).saturating_mul(h as u64);
    if pixels > MAX_RENDER_PIXELS {
        let shrink = (MAX_RENDER_PIXELS as f64 / pixels as f64).sqrt();
        w = ((w as f64 * shrink) as u32).max(32);
        h = ((h as f64 * shrink) as u32).max(32);
        if align_32 {
            w = round_down_to_32(w).max(32);
            h = round_down_to_32(h).max(32);
        }
    }

    (w, h)
}

fn round_to_32(v: u32) -> u32 {
    ((v + 16) / 32).max(1) * 32
}

fn round_down_to_32(v: u32) -> u32 {
    (v / 32).max(1) * 32
}

/// Flatten RGBA/LA images onto a solid white background so JPEG never turns alpha black.
pub(crate) fn flatten_to_rgb8(img: &DynamicImage) -> RgbImage {
    match img {
        DynamicImage::ImageRgb8(rgb) => rgb.clone(),
        _ => {
            let rgba = img.to_rgba8();
            let (w, h) = rgba.dimensions();
            let mut out = RgbImage::new(w, h);
            for (x, y, px) in rgba.enumerate_pixels() {
                let a = px[3] as u32;
                let inv = 255 - a;
                let r = ((px[0] as u32 * a + 255 * inv) / 255) as u8;
                let g = ((px[1] as u32 * a + 255 * inv) / 255) as u8;
                let b = ((px[2] as u32 * a + 255 * inv) / 255) as u8;
                out.put_pixel(x, y, Rgb([r, g, b]));
            }
            out
        }
    }
}

/// Encode image as lossless PNG bytes.
pub fn encode_png(img: &DynamicImage) -> Result<Vec<u8>, AppError> {
    let mut buf = Vec::new();
    let enc = PngEncoder::new(&mut buf);
    match img {
        DynamicImage::ImageLuma8(l) => enc.write_image(
            l.as_raw(),
            l.width(),
            l.height(),
            image::ExtendedColorType::L8,
        ),
        DynamicImage::ImageRgba8(rgba) => enc.write_image(
            rgba.as_raw(),
            rgba.width(),
            rgba.height(),
            image::ExtendedColorType::Rgba8,
        ),
        _ => {
            let rgb = img.to_rgb8();
            enc.write_image(
                rgb.as_raw(),
                rgb.width(),
                rgb.height(),
                image::ExtendedColorType::Rgb8,
            )
        }
    }
    .map_err(|e| AppError::Other(format!("PNG encode failed: {e}")))?;
    Ok(buf)
}

/// Encode image as JPEG strictly guaranteeing output length `<= max_bytes`.
/// Steps quality down first, then progressively shrinks dimensions while preserving aspect ratio.
pub fn encode_jpeg_under_limit(img: &DynamicImage, max_bytes: usize) -> Result<Vec<u8>, AppError> {
    if max_bytes < 512 {
        return Err(AppError::Other(format!(
            "max_bytes ({max_bytes}) is too small for a valid JPEG"
        )));
    }
    let rgb = flatten_to_rgb8(img);
    for q in [86u8, 80, 72, 64, 54, 44, 34] {
        let bytes = encode_jpeg_rgb(&rgb, q)?;
        if bytes.len() <= max_bytes {
            return Ok(bytes);
        }
    }

    let mut cur = DynamicImage::ImageRgb8(rgb);
    for _ in 0..8 {
        let next_w = ((cur.width() as f32 * 0.82).round() as u32).max(128);
        let next_h = ((cur.height() as f32 * 0.82).round() as u32).max(128);
        if next_w == cur.width() && next_h == cur.height() {
            break;
        }
        cur = cur.resize_exact(next_w, next_h, FilterType::Triangle);
        let cur_rgb = cur.to_rgb8();
        for q in [76u8, 62, 48, 34, 24] {
            let bytes = encode_jpeg_rgb(&cur_rgb, q)?;
            if bytes.len() <= max_bytes {
                debug!(
                    width = next_w,
                    height = next_h,
                    quality = q,
                    bytes = bytes.len(),
                    "downscaled JPEG to fit payload limit"
                );
                return Ok(bytes);
            }
        }
    }

    Err(AppError::Other(format!(
        "could not encode JPEG under {max_bytes} bytes"
    )))
}

pub(crate) fn encode_jpeg_rgb(rgb: &RgbImage, quality: u8) -> Result<Vec<u8>, AppError> {
    let mut buf = Vec::new();
    let mut enc = JpegEncoder::new_with_quality(&mut buf, quality);
    enc.encode_image(rgb)
        .map_err(|e| AppError::Other(format!("JPEG encode failed: {e}")))?;
    Ok(buf)
}

pub(crate) fn encode_webp_lossless(img: &DynamicImage) -> Result<Vec<u8>, AppError> {
    let rgba = img.to_rgba8();
    let mut cursor = Cursor::new(Vec::new());
    let enc = image::codecs::webp::WebPEncoder::new_lossless(&mut cursor);
    enc.encode(
        rgba.as_raw(),
        rgba.width(),
        rgba.height(),
        image::ExtendedColorType::Rgba8,
    )
    .map_err(|e| AppError::Other(format!("WebP encode failed: {e}")))?;
    Ok(cursor.into_inner())
}

/// Extract upright displayed `(width_pt, height_pt)` from `pdfinfo -box` output,
/// honoring CropBox and `/Rotate` (`Page rot`).
pub(crate) fn parse_page_dims_from_pdfinfo(stdout: &str) -> Option<(f32, f32)> {
    let mut rot_deg = 0i32;
    let mut crop_box: Option<[f32; 4]> = None;
    let mut media_box: Option<[f32; 4]> = None;
    let mut page_size: Option<(f32, f32)> = None;

    for line in stdout.lines() {
        let Some((k, v)) = line.split_once(':') else {
            continue;
        };
        let key = k.trim();
        let val = v.trim();
        if key.starts_with("Page") && key.ends_with("rot") {
            if let Ok(r) = val.parse::<i32>() {
                rot_deg = r.rem_euclid(360);
            }
        } else if key.contains("CropBox") {
            crop_box = parse_pdfinfo_box(val);
        } else if key.contains("MediaBox") {
            media_box = parse_pdfinfo_box(val);
        } else if key.starts_with("Page") && key.ends_with("size") {
            page_size = parse_pdfinfo_size(val);
        }
    }

    if let Some(mb) = media_box {
        let eff = match crop_box {
            Some(cb) => [
                cb[0].max(mb[0]),
                cb[1].max(mb[1]),
                cb[2].min(mb[2]),
                cb[3].min(mb[3]),
            ],
            None => mb,
        };
        let mut w = (eff[2] - eff[0]).abs();
        let mut h = (eff[3] - eff[1]).abs();
        if rot_deg == 90 || rot_deg == 270 {
            std::mem::swap(&mut w, &mut h);
        }
        if w > 1.0 && h > 1.0 {
            return Some((w, h));
        }
    }

    page_size
}

fn parse_pdfinfo_box(s: &str) -> Option<[f32; 4]> {
    let nums: Vec<f32> = s
        .split_whitespace()
        .filter_map(|t| t.parse::<f32>().ok())
        .collect();
    if nums.len() >= 4 {
        Some([
            nums[0].min(nums[2]),
            nums[1].min(nums[3]),
            nums[0].max(nums[2]),
            nums[1].max(nums[3]),
        ])
    } else {
        None
    }
}

fn parse_pdfinfo_size(s: &str) -> Option<(f32, f32)> {
    let mut parts = s.split_whitespace();
    let w = parts.next()?.parse::<f32>().ok()?;
    let x = parts.next()?;
    if x != "x" {
        return None;
    }
    let h = parts.next()?.parse::<f32>().ok()?;
    if w > 1.0 && h > 1.0 {
        Some((w, h))
    } else {
        None
    }
}
