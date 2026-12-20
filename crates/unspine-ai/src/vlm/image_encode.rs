//! Pure JPEG payload encoding, resolution capping, and Rung-2 page tiling for Vision LLMs.

use std::borrow::Cow;
use std::io::Cursor;

use image::codecs::jpeg::JpegEncoder;
use image::imageops::FilterType;
use image::{DynamicImage, ExtendedColorType, RgbImage};
use unspine_core::{AppError, RegionBox, RegionKind};

pub const DEFAULT_VLM_MAX_LONG_EDGE: u32 = 1600;
pub const CASCADE_DPI300_MAX_LONG_EDGE: u32 = 3200;
pub const CASCADE_DPI200_MAX_LONG_EDGE: u32 = 2400;
pub const MAX_VLM_JPEG_BYTES: usize = 2_800_000;
const MIN_RESIZE_LONG_EDGE: u32 = 800;

/// Returns true for visual region kinds tracked across page tiles.
fn is_visual_slot(kind: RegionKind) -> bool {
    matches!(
        kind,
        RegionKind::Figure
            | RegionKind::Chart
            | RegionKind::Diagram
            | RegionKind::Table
            | RegionKind::Formula
            | RegionKind::Callout
    )
}

/// Returns true for region kinds that require explicit accounting (`placed`/`discarded`/`merged`).
pub fn requires_slot_accounting(kind: RegionKind) -> bool {
    matches!(
        kind,
        RegionKind::Figure
            | RegionKind::Chart
            | RegionKind::Diagram
            | RegionKind::Table
            | RegionKind::Formula
    )
}

/// Encode a clean page image resized to `max_long_edge` as JPEG strictly under `max_bytes`,
/// borrowing `RgbImage` directly without full-resolution buffer cloning whenever possible.
pub fn encode_clean_page_jpeg(
    page_img: &DynamicImage,
    max_long_edge: u32,
    max_bytes: usize,
) -> Result<Vec<u8>, AppError> {
    let w = page_img.width();
    let h = page_img.height();
    if w == 0 || h == 0 {
        return Err(AppError::InvalidPdf(
            "zero-sized rendered page image".into(),
        ));
    }
    let long = w.max(h);
    if long <= max_long_edge
        && let Some(rgb) = page_img.as_rgb8()
    {
        return encode_rgb_jpeg_under_limit(rgb, max_bytes);
    }
    let rgb = resize_rgb_copy(page_img, max_long_edge)?;
    encode_rgb_jpeg_under_limit(&rgb, max_bytes)
}

/// Convenience helper encoding `page_img` resized to `max_long_edge` (at least `800px`)
/// strictly under `MAX_VLM_JPEG_BYTES`.
pub fn encode_image_for_vlm_with_cap(
    page_img: &DynamicImage,
    max_long_edge: u32,
) -> Result<Vec<u8>, AppError> {
    encode_clean_page_jpeg(
        page_img,
        max_long_edge.max(MIN_RESIZE_LONG_EDGE),
        MAX_VLM_JPEG_BYTES,
    )
}

/// Split a page image into 2 overlapping tiles (left/right for 2-column, top 55%/bottom 55% otherwise).
pub fn split_page_tiles(page_img: &DynamicImage, two_column: bool) -> (DynamicImage, DynamicImage) {
    let w = page_img.width().max(2);
    let h = page_img.height().max(2);
    if two_column {
        let left_w = ((w as f32 * 0.55).round() as u32).clamp(1, w);
        let right_x = ((w as f32 * 0.45).floor() as u32).min(w.saturating_sub(1));
        let right_w = w.saturating_sub(right_x).max(1);
        (
            page_img.crop_imm(0, 0, left_w, h),
            page_img.crop_imm(right_x, 0, right_w, h),
        )
    } else {
        let top_h = ((h as f32 * 0.55).round() as u32).clamp(1, h);
        let bot_y = ((h as f32 * 0.45).floor() as u32).min(h.saturating_sub(1));
        let bot_h = h.saturating_sub(bot_y).max(1);
        (
            page_img.crop_imm(0, 0, w, top_h),
            page_img.crop_imm(0, bot_y, w, bot_h),
        )
    }
}

/// Project full-page normalized regions into a split tile's `[0.0, 1.0]` coordinate space.
pub fn project_regions_to_tile(
    slots: &[RegionBox],
    two_column: bool,
    second_tile: bool,
) -> Vec<RegionBox> {
    let (start, end) = if second_tile {
        (0.45_f32, 1.0_f32)
    } else {
        (0.0_f32, 0.55_f32)
    };
    let span = end - start;
    let mut out = Vec::new();
    for slot in slots {
        if !is_visual_slot(slot.kind) {
            continue;
        }
        let b = slot.snapped_bbox;
        let (c0, c1) = if two_column {
            (b.left, b.right)
        } else {
            (b.top, b.bottom)
        };
        let inter0 = c0.max(start);
        let inter1 = c1.min(end);
        let orig_len = (c1 - c0).max(1e-4);
        // Include slot if at least 25% of its extent falls inside this tile.
        if inter1 <= inter0 || (inter1 - inter0) / orig_len < 0.25 {
            continue;
        }
        let mut cloned = slot.clone();
        let mapped0 = ((inter0 - start) / span).clamp(0.0, 1.0);
        let mapped1 = ((inter1 - start) / span).clamp(0.0, 1.0);
        if mapped0 < mapped1 {
            if two_column {
                cloned.snapped_bbox.left = mapped0;
                cloned.snapped_bbox.right = mapped1;
            } else {
                cloned.snapped_bbox.top = mapped0;
                cloned.snapped_bbox.bottom = mapped1;
            }
            out.push(cloned);
        }
    }
    out
}

fn resize_rgb_copy(page_img: &DynamicImage, max_long_edge: u32) -> Result<RgbImage, AppError> {
    let w = page_img.width();
    let h = page_img.height();
    if w == 0 || h == 0 {
        return Err(AppError::InvalidPdf(
            "zero-sized rendered page image".into(),
        ));
    }
    let long = w.max(h);
    if long <= max_long_edge {
        return Ok(page_img.to_rgb8());
    }
    let scale = max_long_edge as f64 / long as f64;
    let nw = ((w as f64 * scale).round() as u32).max(1);
    let nh = ((h as f64 * scale).round() as u32).max(1);
    Ok(page_img
        .resize_exact(nw, nh, FilterType::Lanczos3)
        .to_rgb8())
}

fn resize_rgb_image(rgb: &RgbImage, max_long_edge: u32) -> RgbImage {
    let (w, h) = rgb.dimensions();
    let long = w.max(h);
    if long <= max_long_edge {
        return rgb.clone();
    }
    let scale = max_long_edge as f64 / long as f64;
    let nw = ((w as f64 * scale).round() as u32).max(1);
    let nh = ((h as f64 * scale).round() as u32).max(1);
    image::imageops::resize(rgb, nw, nh, FilterType::Lanczos3)
}

fn encode_rgb_jpeg_under_limit(rgb: &RgbImage, max_bytes: usize) -> Result<Vec<u8>, AppError> {
    let orig_long = rgb.width().max(rgb.height());
    let mut current_max_edge = orig_long;
    let qualities: [u8; 5] = [86, 80, 72, 62, 50];

    loop {
        let work: Cow<'_, RgbImage> = if orig_long > current_max_edge {
            Cow::Owned(resize_rgb_image(rgb, current_max_edge))
        } else {
            Cow::Borrowed(rgb)
        };
        let (w, h) = work.dimensions();
        let raw = work.as_raw();
        for q in qualities {
            let mut buf = Vec::new();
            let mut encoder = JpegEncoder::new_with_quality(Cursor::new(&mut buf), q);
            encoder
                .encode(raw, w, h, ExtendedColorType::Rgb8)
                .map_err(|e| AppError::Other(format!("JPEG encode failed: {e}")))?;
            if buf.len() <= max_bytes {
                return Ok(buf);
            }
        }
        drop(work);
        if current_max_edge <= MIN_RESIZE_LONG_EDGE {
            return Err(AppError::Other(format!(
                "unable to encode page JPEG under {max_bytes} bytes"
            )));
        }
        current_max_edge =
            ((current_max_edge as f32 * 0.85).round() as u32).max(MIN_RESIZE_LONG_EDGE);
    }
}
