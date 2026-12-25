//! Whitespace-projection smart figure/table cropper, dark-mode classifier,
//! and visual halo-cut preview renderer.

use std::collections::HashSet;

use image::codecs::png::{CompressionType, FilterType, PngEncoder};
use image::{DynamicImage, GrayImage, Luma, Rgb, RgbImage};
use sha2::{Digest, Sha256};
use unspine_core::{AppError, CropAnomaly, DarkModeHint, NormBox, PhotoCodec, RegionKind};

use crate::render::{encode_jpeg_rgb, encode_png, encode_webp_lossless, flatten_to_rgb8};

/// Encoded output of `crop_region`.
#[derive(Debug, Clone)]
pub struct CroppedResult {
    pub bytes: Vec<u8>,
    pub media_type: &'static str,
    pub extension: &'static str,
    pub width_px: u32,
    pub height_px: u32,
    pub snapped_bbox: NormBox,
    pub sha256_hex: String,
    pub dark_mode_hint: DarkModeHint,
    pub anomalies: Vec<CropAnomaly>,
}

/// Snap a candidate box to whitespace boundaries using adaptive background median + MAD,
/// expanding past clipped ink strokes while strictly stopping at `hard_walls` (captions/prose),
/// then trim whitespace and apply clean padding. Auto-selects lossless PNG for line-art/charts/
/// tables/formulas or JPEG q84 (WebP only if explicitly requested) for photos.
pub fn crop_region(
    page_img: &DynamicImage,
    seed: NormBox,
    hard_walls: &[NormBox],
    kind: RegionKind,
    photo_codec: PhotoCodec,
) -> Result<CroppedResult, AppError> {
    let img_w = page_img.width();
    let img_h = page_img.height();
    if img_w == 0 || img_h == 0 {
        return Err(AppError::InvalidBbox("source image is empty".into()));
    }
    if seed.top >= seed.bottom || seed.left >= seed.right {
        return Err(AppError::InvalidBbox("seed box is degenerate".into()));
    }

    let has_alpha = page_img.color().has_alpha();
    let rgb = flatten_to_rgb8(page_img);
    let (sx0, sy0, sw, sh) = seed.to_pixel_rect(img_w, img_h);
    let sx1 = (sx0 + sw).min(img_w);
    let sy1 = (sy0 + sh).min(img_h);

    // Probe halo: generous outward search bounded by image edges and hard walls.
    let halo_x = ((img_w as f32 * 0.06).round() as u32).max(16);
    let halo_top = ((img_h as f32 * 0.05).round() as u32).max(16);
    let halo_bot = ((img_h as f32 * 0.07).round() as u32).max(16);

    let mut p_left = sx0.saturating_sub(halo_x);
    let mut p_right = (sx1 + halo_x).min(img_w);
    let mut p_top = sy0.saturating_sub(halo_top);
    let mut p_bot = (sy1 + halo_bot).min(img_h);

    let mut walled_left = false;
    let mut walled_right = false;
    let mut walled_top = false;
    let mut walled_bot = false;
    let wall_gap = 4u32;

    for wall in hard_walls {
        // Ignore a wall that overwhelmingly overlaps the seed itself (e.g. caller passed self).
        if wall.iou(&seed) > 0.50 {
            continue;
        }
        let (wx0, wy0, ww, wh) = wall.to_pixel_rect(img_w, img_h);
        let wx1 = (wx0 + ww).min(img_w);
        let wy1 = (wy0 + wh).min(img_h);

        let h_overlap = wx1 > sx0 && wx0 < sx1;
        let v_overlap = wy1 > sy0 && wy0 < sy1;

        if h_overlap && wy1 <= sy0 + 4 {
            let cap = (wy1 + wall_gap).min(sy0);
            if cap > p_top {
                p_top = cap;
                walled_top = true;
            }
        }
        if h_overlap && wy0 + 4 >= sy1 {
            let cap = wy0.saturating_sub(wall_gap).max(sy1);
            if cap < p_bot {
                p_bot = cap;
                walled_bot = true;
            }
        }
        if v_overlap && wx1 <= sx0 + 4 {
            let cap = (wx1 + wall_gap).min(sx0);
            if cap > p_left {
                p_left = cap;
                walled_left = true;
            }
        }
        if v_overlap && wx0 + 4 >= sx1 {
            let cap = wx0.saturating_sub(wall_gap).max(sx1);
            if cap < p_right {
                p_right = cap;
                walled_right = true;
            }
        }
    }

    if p_right <= p_left || p_bot <= p_top {
        return Err(AppError::InvalidBbox("probe box collapsed".into()));
    }

    let (bg_rgb, mad_sigma) = estimate_background_stats(&rgb, p_left, p_top, p_right, p_bot);
    let bg_lum = luma_of(bg_rgb[0], bg_rgb[1], bg_rgb[2]);
    let lum_tol = (16.0f32).max(3.5 * mad_sigma);
    let chroma_tol = (22.0f32).max(4.0 * mad_sigma);

    let probe_w = (p_right - p_left) as usize;
    let probe_h = (p_bot - p_top) as usize;
    let mut row_ink = vec![0u32; probe_h];
    let mut col_ink = vec![0u32; probe_w];

    for (dy, r_slot) in row_ink.iter_mut().enumerate().take(probe_h) {
        let y = p_top + dy as u32;
        for (dx, c_slot) in col_ink.iter_mut().enumerate().take(probe_w) {
            let x = p_left + dx as u32;
            let px = rgb.get_pixel(x, y).0;
            if is_ink(px, bg_rgb, bg_lum, lum_tol, chroma_tol) {
                *r_slot += 1;
                *c_slot += 1;
            }
        }
    }

    let noise_floor = if mad_sigma > 4.0 {
        ((probe_w.max(probe_h) / 600) as u32).max(2)
    } else {
        0
    };
    let valley_min = 6usize;

    let mut cur_l = (sx0 - p_left) as usize;
    let mut cur_r = ((sx1 - p_left).saturating_sub(1) as usize).min(probe_w - 1);
    let mut cur_t = (sy0 - p_top) as usize;
    let mut cur_b = ((sy1 - p_top).saturating_sub(1) as usize).min(probe_h - 1);

    let mut anomalies = Vec::new();
    let mut clamped = false;

    // Step A: Expand outward from any edge cutting through ink until hitting a clean valley.
    if row_ink[cur_t] > noise_floor {
        let (pos, hit_edge) = expand_backward(&row_ink, cur_t, noise_floor, valley_min);
        cur_t = pos;
        if hit_edge && (walled_top || p_top > 0) && row_ink[cur_t] > noise_floor {
            clamped = true;
        }
    }
    if row_ink[cur_b] > noise_floor {
        let (pos, hit_edge) = expand_forward(&row_ink, cur_b, noise_floor, valley_min);
        cur_b = pos;
        if hit_edge && (walled_bot || p_bot < img_h) && row_ink[cur_b] > noise_floor {
            clamped = true;
        }
    }
    if col_ink[cur_l] > noise_floor {
        let (pos, hit_edge) = expand_backward(&col_ink, cur_l, noise_floor, valley_min);
        cur_l = pos;
        if hit_edge && (walled_left || p_left > 0) && col_ink[cur_l] > noise_floor {
            clamped = true;
        }
    }
    if col_ink[cur_r] > noise_floor {
        let (pos, hit_edge) = expand_forward(&col_ink, cur_r, noise_floor, valley_min);
        cur_r = pos;
        if hit_edge && (walled_right || p_right < img_w) && col_ink[cur_r] > noise_floor {
            clamped = true;
        }
    }
    if clamped {
        anomalies.push(CropAnomaly::ExpansionClamped);
    }

    // Step B: Trim excess whitespace within the expanded bounds.
    let first_ink_y = (cur_t..=cur_b).find(|&i| row_ink[i] > noise_floor);
    let last_ink_y = (cur_t..=cur_b).rev().find(|&i| row_ink[i] > noise_floor);
    let first_ink_x = (cur_l..=cur_r).find(|&i| col_ink[i] > noise_floor);
    let last_ink_x = (cur_l..=cur_r).rev().find(|&i| col_ink[i] > noise_floor);

    let (mut final_l, mut final_t, mut final_r, mut final_b) =
        match (first_ink_x, last_ink_x, first_ink_y, last_ink_y) {
            (Some(lx), Some(rx), Some(ty), Some(by)) => (
                p_left + lx as u32,
                p_top + ty as u32,
                p_left + rx as u32 + 1,
                p_top + by as u32 + 1,
            ),
            _ => {
                anomalies.push(CropAnomaly::BlankRisk);
                (sx0, sy0, sx1, sy1)
            }
        };

    // Clean symmetric breathing margin, strictly clamped to probe/wall bounds.
    let pad_px = 12u32;
    final_l = final_l.saturating_sub(pad_px).max(p_left);
    final_t = final_t.saturating_sub(pad_px).max(p_top);
    final_r = (final_r + pad_px).min(p_right);
    final_b = (final_b + pad_px).min(p_bot);

    let crop_w = final_r.saturating_sub(final_l).max(1);
    let crop_h = final_b.saturating_sub(final_t).max(1);

    let snapped_bbox = NormBox::try_new(
        final_t as f32 / img_h as f32,
        final_b as f32 / img_h as f32,
        final_l as f32 / img_w as f32,
        final_r as f32 / img_w as f32,
    )?;

    if snapped_bbox.area() > seed.area() * 1.8 {
        anomalies.push(CropAnomaly::LargeExpansion);
    }
    if crop_w < 16 || crop_h < 16 {
        anomalies.push(CropAnomaly::BlankRisk);
    }

    let cropped_rgb = image::imageops::crop_imm(&rgb, final_l, final_t, crop_w, crop_h).to_image();
    let stats = analyze_crop_pixels(&cropped_rgb);
    if stats.is_near_uniform && !anomalies.contains(&CropAnomaly::BlankRisk) {
        anomalies.push(CropAnomaly::BlankRisk);
    }

    let dark_mode_hint = classify_dark_mode(kind, bg_lum, &stats);
    let is_line_art_kind = matches!(
        kind,
        RegionKind::Chart | RegionKind::Diagram | RegionKind::Table | RegionKind::Formula
    );
    let use_png = is_line_art_kind
        || has_alpha
        || stats.unique_colors <= 256
        || stats.flat_pixel_ratio >= 0.72;

    let (bytes, media_type, extension) = if use_png {
        let out_img = if has_alpha {
            let sub_rgba =
                image::imageops::crop_imm(page_img, final_l, final_t, crop_w, crop_h).to_image();
            DynamicImage::ImageRgba8(sub_rgba)
        } else if stats.is_grayscale {
            DynamicImage::ImageLuma8(to_luma8(&cropped_rgb))
        } else {
            DynamicImage::ImageRgb8(cropped_rgb)
        };
        (encode_figure_png(&out_img)?, "image/png", "png")
    } else {
        match photo_codec {
            PhotoCodec::Webp => {
                let bytes = encode_webp_lossless(&DynamicImage::ImageRgb8(cropped_rgb))?;
                (bytes, "image/webp", "webp")
            }
            PhotoCodec::Jpeg => {
                let bytes = encode_jpeg_rgb(&cropped_rgb, 84)?;
                (bytes, "image/jpeg", "jpg")
            }
        }
    };

    let sha256_hex = hex::encode(Sha256::digest(&bytes));

    Ok(CroppedResult {
        bytes,
        media_type,
        extension,
        width_px: crop_w,
        height_px: crop_h,
        snapped_bbox,
        sha256_hex,
        dark_mode_hint,
        anomalies,
    })
}

/// Encode a figure as lossless PNG favoring size over speed: it is written once, then stored in the
/// EPUB and downloaded by every reader. `encode_png` stays the fast choice for throwaway previews.
fn encode_figure_png(img: &DynamicImage) -> Result<Vec<u8>, AppError> {
    let mut buf = Vec::new();
    img.write_with_encoder(PngEncoder::new_with_quality(
        &mut buf,
        CompressionType::Default,
        FilterType::Adaptive,
    ))
    .map_err(|e| AppError::Other(format!("PNG encode failed: {e}")))?;
    Ok(buf)
}

/// Render a preview PNG showing the proposed cut-line rectangle surrounded by a dimmed `halo_px`
/// border (for both the HITL crop modal and Tier 1 crop-halo verifier).
pub fn render_halo_crop(
    page_img: &DynamicImage,
    bbox: NormBox,
    halo_px: u32,
) -> Result<Vec<u8>, AppError> {
    let img_w = page_img.width();
    let img_h = page_img.height();
    if img_w == 0 || img_h == 0 {
        return Err(AppError::InvalidBbox("source image is empty".into()));
    }
    let rgb = flatten_to_rgb8(page_img);
    let (bx0, by0, bw, bh) = bbox.to_pixel_rect(img_w, img_h);
    let bx1 = (bx0 + bw).min(img_w);
    let by1 = (by0 + bh).min(img_h);

    let vx0 = bx0.saturating_sub(halo_px);
    let vy0 = by0.saturating_sub(halo_px);
    let vx1 = (bx1 + halo_px).min(img_w);
    let vy1 = (by1 + halo_px).min(img_h);
    let vw = vx1.saturating_sub(vx0).max(1);
    let vh = vy1.saturating_sub(vy0).max(1);

    let mut out = image::imageops::crop_imm(&rgb, vx0, vy0, vw, vh).to_image();

    // Local coordinates of the proposed cut box inside the halo viewport.
    let rx0 = bx0 - vx0;
    let ry0 = by0 - vy0;
    let rx1 = (bx1 - vx0).min(vw);
    let ry1 = (by1 - vy0).min(vh);

    // Dim pixels outside the proposed cut box.
    for y in 0..vh {
        for x in 0..vw {
            let inside = x >= rx0 && x < rx1 && y >= ry0 && y < ry1;
            if !inside {
                let p = out.get_pixel(x, y).0;
                // Dim toward dark cool slate so cut lines pop on both cream and dark pages.
                let r = (p[0] as f32 * 0.36 + 12.0).min(255.0) as u8;
                let g = (p[1] as f32 * 0.36 + 14.0).min(255.0) as u8;
                let b = (p[2] as f32 * 0.40 + 20.0).min(255.0) as u8;
                out.put_pixel(x, y, Rgb([r, g, b]));
            }
        }
    }

    // Draw crisp 2 px high-contrast proposed cut-line border.
    let border = Rgb([255, 77, 45]);
    if rx1 > rx0 && ry1 > ry0 {
        for t in 0..2u32 {
            let top_y = (ry0 + t).min(vh - 1);
            let bot_y = ry1.saturating_sub(1 + t);
            for x in rx0..rx1 {
                out.put_pixel(x, top_y, border);
                out.put_pixel(x, bot_y, border);
            }
            let left_x = (rx0 + t).min(vw - 1);
            let right_x = rx1.saturating_sub(1 + t);
            for y in ry0..ry1 {
                out.put_pixel(left_x, y, border);
                out.put_pixel(right_x, y, border);
            }
        }
    }

    encode_png(&DynamicImage::ImageRgb8(out))
}

fn estimate_background_stats(rgb: &RgbImage, x0: u32, y0: u32, x1: u32, y1: u32) -> ([u8; 3], f32) {
    let mut rs = Vec::new();
    let mut gs = Vec::new();
    let mut bs = Vec::new();
    let mut lums = Vec::new();

    let ring = 4u32.min((x1 - x0) / 4).min((y1 - y0) / 4);
    let step = ((x1 - x0).max(y1 - y0) / 80).max(1) as usize;

    for y in (y0..y1).step_by(step) {
        for x in (x0..x1).step_by(step) {
            let near_border = x < x0 + ring || x + ring >= x1 || y < y0 + ring || y + ring >= y1;
            if near_border || ring == 0 {
                let p = rgb.get_pixel(x, y).0;
                rs.push(p[0]);
                gs.push(p[1]);
                bs.push(p[2]);
                lums.push(luma_of(p[0], p[1], p[2]));
            }
        }
    }
    if rs.is_empty() {
        return ([255, 255, 255], 0.0);
    }

    rs.sort_unstable();
    gs.sort_unstable();
    bs.sort_unstable();
    let bg = [rs[rs.len() / 2], gs[gs.len() / 2], bs[bs.len() / 2]];
    let bg_lum = luma_of(bg[0], bg[1], bg[2]);

    let mut devs: Vec<f32> = lums.into_iter().map(|l| (l - bg_lum).abs()).collect();
    devs.sort_by(f32::total_cmp);
    let mad = devs[devs.len() / 2];
    (bg, mad * 1.4826)
}

fn is_ink(px: [u8; 3], bg: [u8; 3], bg_lum: f32, lum_tol: f32, chroma_tol: f32) -> bool {
    let lum = luma_of(px[0], px[1], px[2]);
    if (lum - bg_lum).abs() > lum_tol {
        return true;
    }
    let dr = (px[0] as f32 - bg[0] as f32).abs();
    let dg = (px[1] as f32 - bg[1] as f32).abs();
    let db = (px[2] as f32 - bg[2] as f32).abs();
    dr.max(dg).max(db) > chroma_tol
}

fn luma_of(r: u8, g: u8, b: u8) -> f32 {
    0.299 * r as f32 + 0.587 * g as f32 + 0.114 * b as f32
}

fn expand_backward(
    profile: &[u32],
    start: usize,
    noise_floor: u32,
    valley_min: usize,
) -> (usize, bool) {
    let mut pos = start;
    let mut clean_run = 0usize;
    while pos > 0 {
        pos -= 1;
        if profile[pos] <= noise_floor {
            clean_run += 1;
            if clean_run >= valley_min {
                return (pos + clean_run - 1, false);
            }
        } else {
            clean_run = 0;
        }
    }
    (0, true)
}

fn expand_forward(
    profile: &[u32],
    start: usize,
    noise_floor: u32,
    valley_min: usize,
) -> (usize, bool) {
    let mut pos = start;
    let mut clean_run = 0usize;
    let last = profile.len().saturating_sub(1);
    while pos < last {
        pos += 1;
        if profile[pos] <= noise_floor {
            clean_run += 1;
            if clean_run >= valley_min {
                return (pos + 1 - clean_run, false);
            }
        } else {
            clean_run = 0;
        }
    }
    (last, true)
}

struct CropPixelStats {
    unique_colors: usize,
    flat_pixel_ratio: f32,
    high_sat_ratio: f32,
    is_grayscale: bool,
    is_near_uniform: bool,
}

fn analyze_crop_pixels(rgb: &RgbImage) -> CropPixelStats {
    let (w, h) = rgb.dimensions();
    let step_x = (w / 128).max(1);
    let step_y = (h / 128).max(1);

    let mut colors = HashSet::new();
    let mut total = 0u32;
    let mut flat = 0u32;
    let mut high_sat = 0u32;
    let mut non_gray = 0u32;
    let mut lum_min = 255.0f32;
    let mut lum_max = 0.0f32;

    let mut y = 0;
    while y < h {
        let mut prev: Option<[u8; 3]> = None;
        let mut x = 0;
        while x < w {
            let p = rgb.get_pixel(x, y).0;
            if colors.len() <= 512 {
                // Quantize gently to 6-bit/channel? Keep exact for crisp <=256 detection.
                colors.insert(p);
            }
            let max_c = p[0].max(p[1]).max(p[2]);
            let min_c = p[0].min(p[1]).min(p[2]);
            if max_c - min_c > 4 {
                non_gray += 1;
            }
            if max_c > 0 && (max_c - min_c) as f32 / max_c as f32 > 0.25 {
                high_sat += 1;
            }
            let lum = luma_of(p[0], p[1], p[2]);
            lum_min = lum_min.min(lum);
            lum_max = lum_max.max(lum);
            if let Some(pp) = prev {
                let diff = (p[0] as i32 - pp[0] as i32).abs()
                    + (p[1] as i32 - pp[1] as i32).abs()
                    + (p[2] as i32 - pp[2] as i32).abs();
                if diff <= 6 {
                    flat += 1;
                }
            }
            prev = Some(p);
            total += 1;
            x += step_x;
        }
        y += step_y;
    }

    let denom = total.max(1) as f32;
    CropPixelStats {
        unique_colors: colors.len(),
        flat_pixel_ratio: flat as f32 / denom,
        high_sat_ratio: high_sat as f32 / denom,
        is_grayscale: (non_gray as f32 / denom) <= 0.005,
        is_near_uniform: (lum_max - lum_min) < 5.0,
    }
}

fn classify_dark_mode(kind: RegionKind, bg_lum: f32, stats: &CropPixelStats) -> DarkModeHint {
    let is_structural = matches!(
        kind,
        RegionKind::Formula | RegionKind::Diagram | RegionKind::Chart | RegionKind::Table
    );
    if is_structural && stats.is_grayscale && stats.high_sat_ratio < 0.05 && bg_lum >= 200.0 {
        DarkModeHint::LineArtInvert
    } else if is_structural || stats.flat_pixel_ratio >= 0.72 || stats.unique_colors <= 256 {
        DarkModeHint::AddLightPlate
    } else {
        DarkModeHint::NaturalPhoto
    }
}

fn to_luma8(rgb: &RgbImage) -> GrayImage {
    let (w, h) = rgb.dimensions();
    let mut out = GrayImage::new(w, h);
    for (x, y, p) in rgb.enumerate_pixels() {
        let l = luma_of(p[0], p[1], p[2]).round().clamp(0.0, 255.0) as u8;
        out.put_pixel(x, y, Luma([l]));
    }
    out
}
