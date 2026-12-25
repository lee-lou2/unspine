//! PDF raster rendering (`pdftoppm` subprocess with pluggable trait).

use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Output, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, LazyLock, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use image::codecs::jpeg::JpegEncoder;
use image::codecs::png::{CompressionType, FilterType as PngFilterType, PngEncoder};
use image::imageops::FilterType;
use image::{DynamicImage, ImageEncoder, Rgb, RgbImage};
use tempfile::TempDir;
use tracing::debug;
use unspine_core::{AppError, NormBox};

use crate::preflight::preflight_pdf_safety_cached;

/// Safe raw image payload ceiling (3.0 MB) leaving headroom for +33% base64 JSON inflation
/// under 4.0–4.5 MB provider request caps.
pub const DEFAULT_MAX_API_IMAGE_BYTES: usize = 3_000_000;

/// Default per-Poppler-child virtual address space cap on Linux (768 MiB).
/// Calibrated empirically against `corpus/v2/dev` (max 69.6 MiB RSS @ 300 DPI) and
/// `layer_c/dev` full 31 MB books (max 94.0 MiB RSS @ 300 DPI) with generous headroom for
/// Linux shared libraries and Noto CJK font mmaps while keeping `2 × 768 MiB` safely below a
/// 2 GiB pod memory limit alongside the ~150 MiB Rust server.
pub const DEFAULT_POPPLER_MAX_MEM_MB: u64 = 768;

/// Default maximum concurrent Poppler child processes across all jobs and worker threads.
pub const DEFAULT_MAX_POPPLER_PROCS: usize = 2;

const MAX_POPPLER_PROCS_UPPER: usize = 16;
const MAX_POPPLER_MEM_MB_UPPER: u64 = 65_536;

/// Hard pixel ceiling (100 MP) guarding against decompression/blueprint OOM bombs.
const MAX_RENDER_PIXELS: u64 = 100_000_000;

/// Subprocess safety limits shared across `render.rs` and `inspect.rs`.
pub(crate) const MAX_SUBPROCESS_STDOUT_BYTES: usize = 32 * 1024 * 1024;
const MAX_SUBPROCESS_STDERR_HEAD_BYTES: usize = 512 * 1024;
const MAX_SUBPROCESS_STDERR_TAIL_BYTES: usize = 64 * 1024;
/// Initial buffer reservation ceiling (4 MiB) for raw PPM stdout streaming so huge raster
/// ceilings never pre-allocate 50 MiB+ before `pdftoppm` emits its first byte.
const MAX_STREAM_INITIAL_CAPACITY: usize = 4 * 1024 * 1024;

pub(crate) fn stream_initial_capacity(max_bytes: usize) -> usize {
    max_bytes.min(MAX_STREAM_INITIAL_CAPACITY)
}

/// Blocking fair counting semaphore protecting global Poppler subprocess concurrency.
pub(crate) struct SyncSemaphore {
    available: Mutex<usize>,
    cvar: Condvar,
}

pub(crate) struct SyncSemaphorePermit<'a> {
    sem: &'a SyncSemaphore,
}

impl SyncSemaphore {
    pub(crate) fn new(permits: usize) -> Self {
        Self {
            available: Mutex::new(permits.max(1)),
            cvar: Condvar::new(),
        }
    }

    pub(crate) fn acquire(&self) -> SyncSemaphorePermit<'_> {
        let mut avail = self.available.lock().unwrap_or_else(|e| e.into_inner());
        while *avail == 0 {
            avail = self.cvar.wait(avail).unwrap_or_else(|e| e.into_inner());
        }
        *avail -= 1;
        SyncSemaphorePermit { sem: self }
    }
}

impl Drop for SyncSemaphorePermit<'_> {
    fn drop(&mut self) {
        let mut avail = self.sem.available.lock().unwrap_or_else(|e| e.into_inner());
        *avail += 1;
        self.sem.cvar.notify_one();
    }
}

static POPPLER_CONCURRENCY_SEMAPHORE: LazyLock<SyncSemaphore> =
    LazyLock::new(|| SyncSemaphore::new(poppler_max_procs()));

/// Env-configurable max concurrent Poppler processes (`UNSPINE_MAX_POPPLER_PROCS`, default `2`,
/// clamped `1..=16`).
pub fn poppler_max_procs() -> usize {
    let raw = std::env::var("UNSPINE_MAX_POPPLER_PROCS").ok();
    parse_poppler_max_procs(raw.as_deref())
}

pub(crate) fn parse_poppler_max_procs(raw: Option<&str>) -> usize {
    raw.and_then(|v| v.trim().parse::<usize>().ok())
        .map(|n| n.clamp(1, MAX_POPPLER_PROCS_UPPER))
        .unwrap_or(DEFAULT_MAX_POPPLER_PROCS)
}

/// Env-configurable per-Poppler-child memory limit in bytes (`UNSPINE_POPPLER_MAX_MEM_MB`,
/// default `768` MiB; explicit `0` disables the OS rlimit).
pub fn poppler_max_mem_bytes() -> Option<u64> {
    let raw = std::env::var("UNSPINE_POPPLER_MAX_MEM_MB").ok();
    parse_poppler_max_mem_bytes(raw.as_deref())
}

pub(crate) fn parse_poppler_max_mem_bytes(raw: Option<&str>) -> Option<u64> {
    match raw.and_then(|v| v.trim().parse::<u64>().ok()) {
        Some(0) => None,
        Some(mb) => Some(mb.min(MAX_POPPLER_MEM_MB_UPPER).saturating_mul(1024 * 1024)),
        None => Some(DEFAULT_POPPLER_MAX_MEM_MB * 1024 * 1024),
    }
}

#[cfg(unix)]
#[allow(dead_code)]
pub(crate) fn compute_effective_rlimit(
    requested_bytes: u64,
    cur_cur: libc::rlim_t,
    cur_max: libc::rlim_t,
) -> (libc::rlim_t, libc::rlim_t) {
    #[allow(clippy::unnecessary_cast)]
    let requested = requested_bytes.min(libc::rlim_t::MAX as u64) as libc::rlim_t;
    let next_max = if cur_max == libc::RLIM_INFINITY {
        requested
    } else {
        requested.min(cur_max)
    };
    let next_cur = if cur_cur == libc::RLIM_INFINITY {
        next_max
    } else {
        next_max.min(cur_cur)
    };
    (next_cur, next_max)
}

/// Enforce `RLIMIT_AS` on Linux Poppler subprocesses prior to `exec`.
/// Intentionally omitted on macOS where dyld's shared cache maps multi-GiB virtual address space
/// and breaks `exec` under `RLIMIT_AS` (Layer B `lopdf` preflight blocks pathological PDFs on all OSes).
#[cfg(target_os = "linux")]
fn apply_poppler_mem_limit(cmd: &mut Command, limit_bytes: u64) {
    use std::os::unix::process::CommandExt;
    // SAFETY: `getrlimit` and `setrlimit` are direct async-signal-safe syscalls that only
    // tighten the forked child's virtual address space limit prior to `exec`.
    unsafe {
        cmd.pre_exec(move || {
            let mut cur = libc::rlimit {
                rlim_cur: 0,
                rlim_max: 0,
            };
            if libc::getrlimit(libc::RLIMIT_AS, &mut cur) != 0 {
                return Err(std::io::Error::last_os_error());
            }
            let (next_cur, next_max) =
                compute_effective_rlimit(limit_bytes, cur.rlim_cur, cur.rlim_max);
            let next = libc::rlimit {
                rlim_cur: next_cur,
                rlim_max: next_max,
            };
            if libc::setrlimit(libc::RLIMIT_AS, &next) != 0 {
                return Err(std::io::Error::last_os_error());
            }
            Ok(())
        });
    }
}

#[cfg(not(target_os = "linux"))]
fn apply_poppler_mem_limit(_cmd: &mut Command, _limit_bytes: u64) {}

const INVALID_PDF_PREFIX: &str = "invalid or unsupported PDF:";

/// Repeatedly strip any leading `"invalid or unsupported PDF:"` prefix (case-insensitive)
/// so wrapping a child error in `AppError::InvalidPdf` never duplicates the display prefix.
pub(crate) fn strip_invalid_pdf_prefix(mut s: &str) -> &str {
    loop {
        let trimmed = s.trim_start();
        if let Some((head, tail)) = trimmed.split_at_checked(INVALID_PDF_PREFIX.len())
            && head.eq_ignore_ascii_case(INVALID_PDF_PREFIX)
        {
            s = tail.trim_start();
            continue;
        }
        return trimmed;
    }
}

/// Sanitize child-process stderr for user-facing `AppError::InvalidPdf` messages:
/// strips Rust runtime panic/OOM boilerplate (`note: run with RUST_BACKTRACE=1...`,
/// `note: some details are omitted`, `stack backtrace:` and following frames),
/// removes duplicate leading `"invalid or unsupported PDF:"` prefixes, collapses lines,
/// and truncates cleanly to `max_chars` Unicode scalar values.
pub(crate) fn sanitize_child_stderr(stderr: &[u8], max_chars: usize) -> String {
    let raw = String::from_utf8_lossy(stderr);
    let mut kept = Vec::new();
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let lower = trimmed.to_ascii_lowercase();
        if lower == "stack backtrace:"
            || lower.starts_with("stack backtrace:")
            || lower == "backtrace:"
        {
            break;
        }
        if lower.contains("rust_backtrace")
            || lower.starts_with("note: run with ")
            || lower.starts_with("note: some details are omitted")
        {
            continue;
        }
        kept.push(trimmed);
    }
    let joined = kept.join("; ");
    let stripped = strip_invalid_pdf_prefix(&joined);
    stripped.chars().take(max_chars).collect()
}

/// Detect Poppler termination caused by memory/resource limits (`RLIMIT_AS`, OOM-kill, `SIGABRT`,
/// `std::bad_alloc`, etc.) so callers fail cleanly instead of retrying or misclassifying as a scan.
pub(crate) fn classify_subprocess_resource_failure(
    status: ExitStatus,
    stderr: &[u8],
    label: &str,
) -> Option<AppError> {
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt;
        if let Some(sig) = status.signal()
            && matches!(
                sig,
                libc::SIGKILL | libc::SIGABRT | libc::SIGSEGV | libc::SIGBUS | libc::SIGXCPU
            )
        {
            let lower_tail = String::from_utf8_lossy(stderr).to_ascii_lowercase();
            // Poppler's `-bbox-layout` can abort on certain CJK PDFs with `std::out_of_range`
            // (a string-indexing bug, not OOM) while plain `pdftotext` succeeds cleanly.
            if sig == libc::SIGABRT
                && lower_tail.contains("std::out_of_range")
                && !lower_tail.contains("bad_alloc")
                && !lower_tail.contains("out of memory")
            {
                return None;
            }
            let brief = sanitize_child_stderr(stderr, 180);
            let detail = if brief.is_empty() {
                format!("signal {sig}")
            } else {
                format!("signal {sig}: {brief}")
            };
            return Some(AppError::InvalidPdf(format!(
                "pdf_resource_limit: {label} terminated by memory/resource limit ({detail})"
            )));
        }
    }
    if !status.success() {
        let lower = String::from_utf8_lossy(stderr).to_ascii_lowercase();
        if lower.contains("bad_alloc")
            || lower.contains("out of memory")
            || lower.contains("cannot allocate memory")
            || lower.contains("memory exhausted")
            || lower.contains("memory allocation failed")
            || (lower.contains("memory allocation of ") && lower.contains("bytes failed"))
            || lower.contains("not enough memory")
        {
            let brief = sanitize_child_stderr(stderr, 180);
            let msg = if brief.is_empty() {
                format!("pdf_resource_limit: {label} exceeded memory limit")
            } else {
                format!("pdf_resource_limit: {label} exceeded memory limit ({brief})")
            };
            return Some(AppError::InvalidPdf(msg));
        }
    }
    None
}

/// Env-configurable render timeout scaled by DPI (default `60s`, clamped `10..=600s`;
/// `1.5x` for `dpi >= 240` so high-DPI crops never spuriously time out on slow ARM hosts).
pub(crate) fn render_timeout_for_dpi(dpi: u32) -> Duration {
    let base_secs = read_env_secs("UNSPINE_RENDER_TIMEOUT_SECS", 60, 10, 600);
    compute_render_timeout(base_secs, dpi)
}

pub(crate) fn compute_render_timeout(base_secs: u64, dpi: u32) -> Duration {
    let clamped = base_secs.clamp(10, 600);
    let secs = if dpi >= 240 {
        ((clamped as f64) * 1.5).round() as u64
    } else {
        clamped
    };
    Duration::from_secs(secs)
}

/// Env-configurable `pdftotext` timeout (default `20s`, clamped `5..=300s`).
pub(crate) fn pdftotext_timeout() -> Duration {
    Duration::from_secs(read_env_secs("UNSPINE_PDFTOTEXT_TIMEOUT_SECS", 20, 5, 300))
}

/// Env-configurable `pdfinfo` / `pdfimages` timeout (default `15s`, clamped `5..=180s`).
pub(crate) fn pdfinfo_timeout() -> Duration {
    Duration::from_secs(read_env_secs("UNSPINE_PDFINFO_TIMEOUT_SECS", 15, 5, 180))
}

pub(crate) fn parse_timeout_secs(
    raw: Option<&str>,
    default_secs: u64,
    min_secs: u64,
    max_secs: u64,
) -> u64 {
    raw.and_then(|v| v.trim().parse::<u64>().ok())
        .map(|n| n.clamp(min_secs, max_secs))
        .unwrap_or(default_secs)
}

fn read_env_secs(var: &str, default_secs: u64, min_secs: u64, max_secs: u64) -> u64 {
    let val = std::env::var(var).ok();
    parse_timeout_secs(val.as_deref(), default_secs, min_secs, max_secs)
}

/// Execute a Poppler subprocess through the shared global concurrency semaphore, Linux `RLIMIT_AS`
/// memory cap, bounded stdout/stderr pipes, and hard wall timeout.
pub fn run_poppler_command(
    cmd: &mut Command,
    timeout: Duration,
    label: &str,
) -> Result<Output, AppError> {
    run_command_with_timeout(cmd, timeout, MAX_SUBPROCESS_STDOUT_BYTES, label)
}

/// Execute a subprocess with global Poppler concurrency limiting, Linux `RLIMIT_AS` memory cap,
/// concurrent bounded stdout/stderr draining, and a hard wall timeout.
/// Kills and reaps the child immediately on timeout or stdout overflow.
pub(crate) fn run_command_with_timeout(
    cmd: &mut Command,
    timeout: Duration,
    max_stdout_bytes: usize,
    label: &str,
) -> Result<Output, AppError> {
    run_bounded_command_with_mem(
        cmd,
        &POPPLER_CONCURRENCY_SEMAPHORE,
        poppler_max_mem_bytes(),
        timeout,
        max_stdout_bytes,
        label,
    )
}

fn spawn_bounded_stderr_reader(
    mut stderr_pipe: std::process::ChildStderr,
) -> thread::JoinHandle<Vec<u8>> {
    thread::spawn(move || {
        let mut head = Vec::new();
        let mut tail = Vec::new();
        let mut truncated = false;
        let mut chunk = [0u8; 16 * 1024];
        loop {
            match stderr_pipe.read(&mut chunk) {
                Ok(0) => break,
                Ok(n) => {
                    let mut slice = &chunk[..n];
                    if head.len() < MAX_SUBPROCESS_STDERR_HEAD_BYTES {
                        let keep = slice
                            .len()
                            .min(MAX_SUBPROCESS_STDERR_HEAD_BYTES - head.len());
                        head.extend_from_slice(&slice[..keep]);
                        slice = &slice[keep..];
                    }
                    if !slice.is_empty() {
                        truncated = true;
                        if slice.len() >= MAX_SUBPROCESS_STDERR_TAIL_BYTES {
                            tail.clear();
                            tail.extend_from_slice(
                                &slice[slice.len() - MAX_SUBPROCESS_STDERR_TAIL_BYTES..],
                            );
                        } else {
                            let overflow = (tail.len() + slice.len())
                                .saturating_sub(MAX_SUBPROCESS_STDERR_TAIL_BYTES);
                            if overflow > 0 {
                                tail.drain(..overflow);
                            }
                            tail.extend_from_slice(slice);
                        }
                    }
                }
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(_) => break,
            }
        }
        if truncated && !tail.is_empty() {
            head.extend_from_slice(b"\n...[stderr truncated]...\n");
            head.extend_from_slice(&tail);
        }
        head
    })
}

/// Run a Poppler subprocess streaming stdout with a hard `max_stdout_bytes` read bound through the
/// shared global concurrency semaphore, Linux `RLIMIT_AS` memory cap, bounded stderr capture, and
/// `classify_subprocess_resource_failure`.
///
/// Initial vector capacity is capped at 4 MiB so large raster limits do not eagerly allocate
/// 50 MiB+ before the child emits data. Timeouts and memory/resource limit terminations return
/// `Err(AppError::InvalidPdf(...))` so callers never retry an OOMing PDF; spawn failures and
/// ordinary non-zero exits (including `SIGPIPE` on oversized stdout) return `Ok(None)`.
pub fn run_poppler_stdout_bounded(
    cmd: &mut Command,
    max_stdout_bytes: usize,
    timeout: Duration,
    label: &str,
) -> Result<Option<Vec<u8>>, AppError> {
    let _permit = POPPLER_CONCURRENCY_SEMAPHORE.acquire();
    if let Some(limit_bytes) = poppler_max_mem_bytes() {
        apply_poppler_mem_limit(cmd, limit_bytes);
    }
    cmd.stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let Ok(mut child) = cmd.spawn() else {
        return Ok(None);
    };
    let (Some(stdout_pipe), Some(stderr_pipe)) = (child.stdout.take(), child.stderr.take()) else {
        let _ = child.kill();
        let _ = child.wait();
        return Ok(None);
    };
    let stdout_handle = thread::spawn(move || {
        let mut buf = Vec::with_capacity(stream_initial_capacity(max_stdout_bytes));
        stdout_pipe
            .take(max_stdout_bytes as u64)
            .read_to_end(&mut buf)
            .map(|_| buf)
    });
    let stderr_handle = spawn_bounded_stderr_reader(stderr_pipe);

    let start = Instant::now();
    let status = loop {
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
                thread::sleep(Duration::from_millis(10));
            }
            Err(_) => {
                let _ = child.kill();
                let _ = child.wait();
                let _ = stdout_handle.join();
                let _ = stderr_handle.join();
                return Ok(None);
            }
        }
    };
    let raster = stdout_handle.join();
    let stderr = stderr_handle.join().unwrap_or_default();
    if let Some(limit_err) = classify_subprocess_resource_failure(status, &stderr, label) {
        return Err(limit_err);
    }
    if !status.success() {
        return Ok(None);
    }
    Ok(match raster {
        Ok(Ok(bytes)) => Some(bytes),
        _ => None,
    })
}

/// Execute a subprocess under a dedicated concurrency semaphore, optional Linux `RLIMIT_AS`
/// memory cap, concurrent bounded stdout/stderr draining, and a hard wall timeout.
/// Kills and reaps the child immediately on timeout or stdout overflow.
pub(crate) fn run_bounded_command_with_mem(
    cmd: &mut Command,
    semaphore: &SyncSemaphore,
    mem_limit_bytes: Option<u64>,
    timeout: Duration,
    max_stdout_bytes: usize,
    label: &str,
) -> Result<Output, AppError> {
    let _permit = semaphore.acquire();
    if let Some(limit_bytes) = mem_limit_bytes {
        apply_poppler_mem_limit(cmd, limit_bytes);
    }
    cmd.stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = cmd
        .spawn()
        .map_err(|e| AppError::InvalidPdf(format!("failed to invoke {label}: {e}")))?;

    let mut stdout_pipe = child
        .stdout
        .take()
        .ok_or_else(|| AppError::InvalidPdf(format!("failed to capture stdout for {label}")))?;
    let stderr_pipe = child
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

    let stderr_handle = spawn_bounded_stderr_reader(stderr_pipe);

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
    if let Some(limit_err) = classify_subprocess_resource_failure(status, &stderr, label) {
        return Err(limit_err);
    }
    Ok(Output {
        status,
        stdout,
        stderr,
    })
}

/// Hard subprocess limits (wall-clock timeout, stdout cap, or preflight rejection) that must
/// fail even on auxiliary inspection helpers.
pub(crate) fn is_subprocess_hard_limit_error(err: &AppError) -> bool {
    let msg = err.to_string();
    msg.contains("timed out after")
        || msg.contains("stdout exceeded")
        || msg.contains("pdf_safety_rejected:")
}

/// Subprocess termination due to OS signal or memory/resource limit (`RLIMIT_AS`, OOM, SIGSEGV/SIGABRT/SIGKILL).
pub(crate) fn is_subprocess_resource_limit_error(err: &AppError) -> bool {
    err.to_string().contains("pdf_resource_limit:")
}

pub(crate) fn is_subprocess_limit_error(err: &AppError) -> bool {
    is_subprocess_hard_limit_error(err) || is_subprocess_resource_limit_error(err)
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
    /// Fast layout planning image (1024–1440 px long edge, optional 32 px alignment).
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

    /// Render a page when displayed `(width_pt, height_pt)` are already known.
    /// Runs pre-Poppler safety preflight first, then queries `/Rotate` via `pdfinfo`.
    pub fn render_page_with_dims(
        &self,
        pdf_path: &Path,
        page_num: u32,
        width_pt: f32,
        height_pt: f32,
        purpose: RenderPurpose,
    ) -> Result<DynamicImage, AppError> {
        preflight_pdf_safety_cached(pdf_path)?;
        let rot_deg = match self.query_page_info(pdf_path, page_num) {
            Ok((_, _, r)) => r,
            Err(err) if is_subprocess_limit_error(&err) => return Err(err),
            Err(_) => 0,
        };
        self.render_page_with_dims_and_rot(
            pdf_path, page_num, width_pt, height_pt, rot_deg, purpose,
        )
    }

    /// Render a page with known displayed `(width_pt, height_pt)` and `/Rotate` degrees.
    /// Poppler applies `-scale-to-x/-y` BEFORE `/Rotate 90`/`270`, so those axes are swapped.
    fn render_page_with_dims_and_rot(
        &self,
        pdf_path: &Path,
        page_num: u32,
        width_pt: f32,
        height_pt: f32,
        rotation_deg: i32,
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
        let (scale_x, scale_y) = if rotation_deg.rem_euclid(180) == 90 {
            (target_h, target_w)
        } else {
            (target_w, target_h)
        };
        let timeout = render_timeout_for_dpi(dpi.round() as u32);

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
            &scale_x.to_string(),
            "-scale-to-y",
            &scale_y.to_string(),
        ])
        .arg(pdf_path)
        .arg(&out_prefix);
        let status =
            run_command_with_timeout(&mut cmd, timeout, MAX_SUBPROCESS_STDOUT_BYTES, "pdftoppm")?;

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
                timeout,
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

    fn query_page_info(&self, pdf_path: &Path, page_num: u32) -> Result<(f32, f32, i32), AppError> {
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
            pdfinfo_timeout(),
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
        parse_page_info_from_pdfinfo(&stdout).ok_or_else(|| {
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
        preflight_pdf_safety_cached(pdf_path)?;
        let (w_pt, h_pt, rot_deg) = self.query_page_info(pdf_path, page_num)?;
        self.render_page_with_dims_and_rot(pdf_path, page_num, w_pt, h_pt, rot_deg, purpose)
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
        preflight_pdf_safety_cached(pdf_path)?;
        let (w_pt, h_pt, _) = self.query_page_info(pdf_path, page_num)?;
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
            render_timeout_for_dpi(eff_dpi.round() as u32),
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
/// 100 MP bomb guard, and optional rounding to multiples of 32 px.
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
        DynamicImage::ImageRgb8(rgb) => enc.write_image(
            rgb.as_raw(),
            rgb.width(),
            rgb.height(),
            image::ExtendedColorType::Rgb8,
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

/// Encode a full-page raster as lossless PNG for disk and preview use.
///
/// zlib level 2 with adaptive filtering lands close to the size of Poppler's own `-png` output at
/// a small fraction of its CPU cost.
pub fn encode_page_png(rgb: &RgbImage) -> Result<Vec<u8>, AppError> {
    let mut buf = Vec::new();
    PngEncoder::new_with_quality(&mut buf, CompressionType::Level(2), PngFilterType::Adaptive)
        .write_image(
            rgb.as_raw(),
            rgb.width(),
            rgb.height(),
            image::ExtendedColorType::Rgb8,
        )
        .map_err(|e| AppError::Other(format!("PNG encode failed: {e}")))?;
    Ok(buf)
}

/// Encode an image as lossless PNG favoring size over speed, for images that ship in the EPUB.
/// Preserves the input color mode (grayscale `L8`, alpha `RGBA8`, `RGB8`, etc.).
pub fn encode_png_compact(img: &DynamicImage) -> Result<Vec<u8>, AppError> {
    let mut buf = Vec::new();
    img.write_with_encoder(PngEncoder::new_with_quality(
        &mut buf,
        CompressionType::Default,
        PngFilterType::Adaptive,
    ))
    .map_err(|e| AppError::Other(format!("PNG encode failed: {e}")))?;
    Ok(buf)
}

/// Decode the 8-bit binary PPM (`P6`) that `pdftoppm` emits, reusing the input buffer for pixels.
/// Returns `None` unless the payload holds exactly the pixels its header declares.
pub fn decode_ppm_rgb8(mut bytes: Vec<u8>) -> Option<RgbImage> {
    let mut rest = bytes.strip_prefix(b"P6")?;
    let mut fields = [0u32; 3];
    for field in &mut fields {
        let start = rest.iter().position(|b| !b.is_ascii_whitespace())?;
        if start == 0 {
            return None;
        }
        rest = &rest[start..];
        let end = rest.iter().position(|b| !b.is_ascii_digit())?;
        *field = std::str::from_utf8(&rest[..end]).ok()?.parse().ok()?;
        rest = &rest[end..];
    }
    let [width, height, max_value] = fields;
    // Exactly one whitespace byte separates the header from the pixels.
    let (separator, pixels) = rest.split_first()?;
    let expected = (width as usize)
        .checked_mul(height as usize)?
        .checked_mul(3)?;
    if !separator.is_ascii_whitespace()
        || max_value != 255
        || expected == 0
        || pixels.len() != expected
    {
        return None;
    }
    let header_len = bytes.len() - expected;
    bytes.drain(..header_len);
    RgbImage::from_raw(width, height, bytes)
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

/// Illumination-normalized blank-page detector operating on the inner 86% crop so dark
/// scanner borders, aged/yellowed paper, and smooth creases do not defeat blank detection.
pub fn is_image_visually_blank(img: &DynamicImage) -> bool {
    let gray = img.to_luma8();
    let (w, h) = gray.dimensions();
    if w < 16 || h < 16 {
        return true;
    }

    let x0 = (w as f32 * 0.07) as u32;
    let x1 = ((w as f32 * 0.93) as u32).max(x0 + 1).min(w);
    let y0 = (h as f32 * 0.07) as u32;
    let y1 = ((h as f32 * 0.93) as u32).max(y0 + 1).min(h);
    let iw = (x1 - x0).max(1);
    let ih = (y1 - y0).max(1);
    let step = (iw.min(ih) / 300).max(1);

    // Compute per-cell 85th-percentile paper baseline on an 8x8 illumination grid.
    const GRID: u32 = 8;
    let mut cell_paper = [255i32; (GRID * GRID) as usize];
    for gy in 0..GRID {
        let cy0 = y0 + (ih * gy) / GRID;
        let cy1 = (y0 + (ih * (gy + 1)) / GRID).max(cy0 + 1).min(y1);
        for gx in 0..GRID {
            let cx0 = x0 + (iw * gx) / GRID;
            let cx1 = (x0 + (iw * (gx + 1)) / GRID).max(cx0 + 1).min(x1);
            let mut hist = [0u32; 256];
            let mut cnt = 0u32;
            let mut y = cy0;
            while y < cy1 {
                let mut x = cx0;
                while x < cx1 {
                    hist[gray.get_pixel(x, y)[0] as usize] += 1;
                    cnt += 1;
                    x += step;
                }
                y += step;
            }
            if cnt == 0 {
                continue;
            }
            let target = ((cnt as f32 * 0.85) as u32).min(cnt.saturating_sub(1));
            let mut cum = 0u32;
            for (lum, &c) in hist.iter().enumerate() {
                cum += c;
                if cum > target {
                    cell_paper[(gy * GRID + gx) as usize] = lum as i32;
                    break;
                }
            }
        }
    }

    let mut ink = 0u64;
    let mut total = 0u64;
    let mut y = y0;
    while y < y1 {
        let gy = (((y - y0) * GRID) / ih).min(GRID - 1);
        let mut x = x0;
        while x < x1 {
            let gx = (((x - x0) * GRID) / iw).min(GRID - 1);
            let paper = cell_paper[(gy * GRID + gx) as usize];
            let lum = gray.get_pixel(x, y)[0] as i32;
            if paper - lum > 32 {
                ink += 1;
            }
            total += 1;
            x += step;
        }
        y += step;
    }
    if total == 0 {
        return true;
    }
    (ink as f32 / total as f32) < 0.0015
}

/// Deterministic pixel-statistics summary (`R4b`) for detecting aged, yellowed, low-contrast,
/// or bitonal/quantized archival scans (`0` LLM calls, ~1–3 ms on a 150 DPI preview image).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AgedScanMetrics {
    pub p05: u8,
    pub p50: u8,
    pub p75: u8,
    pub p90: u8,
    pub contrast_gap: u8,
    pub n_unique_lum: u16,
    pub bg_rb_spread: f32,
    pub offwhite_rb_spread: f32,
    pub midtone_ratio: f32,
    pub is_aged_scan_low_contrast: bool,
}

impl Default for AgedScanMetrics {
    fn default() -> Self {
        Self {
            p05: 255,
            p50: 255,
            p75: 255,
            p90: 255,
            contrast_gap: 0,
            n_unique_lum: 1,
            bg_rb_spread: 0.0,
            offwhite_rb_spread: 0.0,
            midtone_ratio: 0.0,
            is_aged_scan_low_contrast: false,
        }
    }
}

/// Fast deterministic pixel-statistics detector (`R4b`) for aged/degraded scans.
///
/// Measured on the 10%-margin interior crop (`x in 0.10..0.90, y in 0.10..0.90`,
/// ignoring black scanner borders and warm wooden desk borders on phone photos),
/// with `lum = 0.299R + 0.587G + 0.114B`:
/// - `p50 < 120`: rejected immediately (dark-mode / inverted digital screenshots)
/// - `p90 < 235`: darkened/sepia/woodblock archival paper background
/// - `bg_rb_spread >= 4.0 && bg_grain >= 0.04`: warm/yellowed (`mean(R - B)`) background pixels
///   (`lum >= p75`) with real paper/sensor grain (rejects flat digital cream PDFs & blue UI accents)
/// - `offwhite_rb_spread >= 3.0 && bg_rb_spread < 2.0 && p90 >= 252`: white-thresholded scan with
///   yellowed off-white (`160..=248`, `> 1%` of crop) bleed/header tint (e.g. archival scans)
/// - `n_unique_lum <= 16 && speckle_ratio >= 0.001`: quantized 1-bit CCITT/JBIG2 archival scans
///   with isolated scan speckle (rejects clean flat-shape digital B&W slides/diagrams)
pub fn detect_aged_scan_low_contrast(img: &DynamicImage) -> AgedScanMetrics {
    let rgb = img.to_rgb8();
    let (w, h) = rgb.dimensions();
    if w < 16 || h < 16 {
        return AgedScanMetrics::default();
    }

    // 10%-margin interior crop ignores black scanner edges and warm desk borders on phone photos.
    let x0 = ((w as u64 * 10) / 100) as u32;
    let x1 = (((w as u64 * 90) / 100) as u32).max(x0 + 1).min(w);
    let y0 = ((h as u64 * 10) / 100) as u32;
    let y1 = (((h as u64 * 90) / 100) as u32).max(y0 + 1).min(h);
    let iw = (x1 - x0) as usize;
    let ih = (y1 - y0) as usize;
    let total_inner = (iw * ih) as u64;
    if total_inner == 0 {
        return AgedScanMetrics::default();
    }

    // Single pass: accumulate luminance histogram AND signed per-luminance `(R - B)` sums so
    // `bg_rb_spread` (`lum >= p75`) and `offwhite_rb_spread` (`160..=248`) need ZERO heap alloc.
    let mut hist = [0u64; 256];
    let mut signed_rb_by_lum = [0i64; 256];
    let raw = rgb.as_raw();
    let stride = (w as usize) * 3;
    let lum_at = |x: u32, y: u32| -> u8 {
        let p_off = (y as usize) * stride + (x as usize) * 3;
        ((299u32 * raw[p_off] as u32
            + 587u32 * raw[p_off + 1] as u32
            + 114u32 * raw[p_off + 2] as u32)
            / 1000) as u8
    };
    for y in y0..y1 {
        let row_off = (y as usize) * stride;
        for x in x0..x1 {
            let p_off = row_off + (x as usize) * 3;
            let r = raw[p_off];
            let g = raw[p_off + 1];
            let b = raw[p_off + 2];
            let luma =
                ((299u32 * r as u32 + 587u32 * g as u32 + 114u32 * b as u32) / 1000) as usize;
            hist[luma] += 1;
            signed_rb_by_lum[luma] += i64::from(r) - i64::from(b);
        }
    }

    let n_unique_lum = hist.iter().filter(|&&c| c > 0).count() as u16;
    let pct_from_hist = |frac: f64| -> u8 {
        let target = ((total_inner as f64) * frac) as u64;
        let mut cum = 0u64;
        for (lum, &c) in hist.iter().enumerate() {
            cum += c;
            if cum > target {
                return lum as u8;
            }
        }
        255
    };

    let p05 = pct_from_hist(0.05);
    let p50 = pct_from_hist(0.50);
    let p75 = pct_from_hist(0.75);
    let p90 = pct_from_hist(0.90);
    let contrast_gap = p90.saturating_sub(p05);

    let midtone_ratio = if contrast_gap >= 10 {
        let lo = ((p05 as f32) + 0.15 * (contrast_gap as f32))
            .round()
            .clamp(0.0, 255.0) as usize;
        let hi = ((p90 as f32) - 0.15 * (contrast_gap as f32))
            .round()
            .clamp(0.0, 255.0) as usize;
        if hi >= lo {
            let mid_cnt: u64 = hist[lo..=hi].iter().sum();
            mid_cnt as f32 / total_inner as f32
        } else {
            0.0
        }
    } else {
        0.0
    };

    let bg_cnt: u64 = hist[p75 as usize..].iter().sum();
    let bg_rb_sum: i64 = signed_rb_by_lum[p75 as usize..].iter().sum();
    let bg_rb_spread = if bg_cnt > 0 {
        bg_rb_sum as f32 / bg_cnt as f32
    } else {
        0.0
    };

    let offw_cnt: u64 = hist[160..=248].iter().sum();
    let offw_rb_sum: i64 = signed_rb_by_lum[160..=248].iter().sum();
    let offw_significant = offw_cnt * 100 > total_inner;
    let offwhite_rb_spread = if offw_significant {
        offw_rb_sum as f32 / offw_cnt as f32
    } else {
        0.0
    };

    // Never flag dark-mode / inverted digital screenshots (aged paper is bright/mid-tone).
    if p50 < 120 {
        return AgedScanMetrics {
            p05,
            p50,
            p75,
            p90,
            contrast_gap,
            n_unique_lum,
            bg_rb_spread,
            offwhite_rb_spread,
            midtone_ratio,
            is_aged_scan_low_contrast: false,
        };
    }

    let darkened_paper = p90 < 235;
    // Only compute background grain / speckle when needed to disambiguate warm bg or bitonal scans.
    let yellowed_noisy_bg = if !darkened_paper && bg_rb_spread >= 4.0 {
        let mut bg_pairs = 0u64;
        let mut bg_diffs = 0u64;
        for y in y0..y1 {
            let mut prev = lum_at(x0, y);
            for x in (x0 + 1)..x1 {
                let curr = lum_at(x, y);
                if prev >= p75 && curr >= p75 {
                    bg_pairs += 1;
                    if prev != curr {
                        bg_diffs += 1;
                    }
                }
                prev = curr;
            }
        }
        bg_pairs > 0 && (bg_diffs as f32 / bg_pairs as f32) >= 0.04
    } else {
        false
    };

    let yellowed_offwhite_bleed =
        offw_significant && offwhite_rb_spread >= 3.0 && bg_rb_spread < 2.0 && p90 >= 252;

    let bitonal_noisy_archival = if !darkened_paper && n_unique_lum <= 16 && iw >= 3 && ih >= 3 {
        let mut speckles = 0u64;
        let inner_checked = ((iw - 2) * (ih - 2)) as u64;
        for y in (y0 + 1)..(y1 - 1) {
            for x in (x0 + 1)..(x1 - 1) {
                let mid = lum_at(x, y);
                if mid.abs_diff(lum_at(x, y - 1)) > 80
                    && mid.abs_diff(lum_at(x, y + 1)) > 80
                    && mid.abs_diff(lum_at(x - 1, y)) > 80
                    && mid.abs_diff(lum_at(x + 1, y)) > 80
                {
                    speckles += 1;
                }
            }
        }
        inner_checked > 0 && (speckles as f32 / inner_checked as f32) >= 0.001
    } else {
        false
    };

    let is_aged_scan_low_contrast =
        darkened_paper || yellowed_noisy_bg || yellowed_offwhite_bleed || bitonal_noisy_archival;

    AgedScanMetrics {
        p05,
        p50,
        p75,
        p90,
        contrast_gap,
        n_unique_lum,
        bg_rb_spread,
        offwhite_rb_spread,
        midtone_ratio,
        is_aged_scan_low_contrast,
    }
}

/// Extract upright displayed `(width_pt, height_pt, rot_deg)` from `pdfinfo -box` output,
/// honoring CropBox and `/Rotate` (`Page rot`).
pub(crate) fn parse_page_info_from_pdfinfo(stdout: &str) -> Option<(f32, f32, i32)> {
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
            return Some((w, h, rot_deg));
        }
    }

    page_size.map(|(w, h)| (w, h, rot_deg))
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
