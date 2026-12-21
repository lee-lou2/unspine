//! Pure JPEG payload encoding, resolution capping, and Rung-2 page tiling for Vision LLMs.

use std::borrow::Cow;
use std::io::Cursor;

use image::codecs::jpeg::JpegEncoder;
use image::imageops::FilterType;
use image::{DynamicImage, ExtendedColorType, GenericImageView, RgbImage};
use unspine_core::{AppError, NormBox, RegionBox, RegionKind};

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

/// Tiling axis and reading order for Rung-2 spatial split-and-stitch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TileSplitMode {
    /// Horizontal cut: Tile A = top 55%, Tile B = bottom 55%.
    HorizontalTopBottom,
    /// Vertical cut (LTR 2-column): Tile A = left 55%, Tile B = right 55%.
    VerticalLeftRight,
    /// Vertical cut (RTL vertical `tategaki`): Tile A = right 55% (read first), Tile B = left 55%.
    VerticalRightLeft,
}

/// Split a page image into 2 overlapping 55%/55% tiles respecting reading direction.
pub fn split_page_tiles_for_mode(
    page_img: &DynamicImage,
    mode: TileSplitMode,
) -> (DynamicImage, DynamicImage) {
    let w = page_img.width().max(2);
    let h = page_img.height().max(2);
    match mode {
        TileSplitMode::VerticalLeftRight => {
            let left_w = ((w as f32 * 0.55).round() as u32).clamp(1, w);
            let right_x = ((w as f32 * 0.45).floor() as u32).min(w.saturating_sub(1));
            let right_w = w.saturating_sub(right_x).max(1);
            (
                page_img.crop_imm(0, 0, left_w, h),
                page_img.crop_imm(right_x, 0, right_w, h),
            )
        }
        TileSplitMode::VerticalRightLeft => {
            let right_x = ((w as f32 * 0.45).floor() as u32).min(w.saturating_sub(1));
            let right_w = w.saturating_sub(right_x).max(1);
            let left_w = ((w as f32 * 0.55).round() as u32).clamp(1, w);
            (
                page_img.crop_imm(right_x, 0, right_w, h),
                page_img.crop_imm(0, 0, left_w, h),
            )
        }
        TileSplitMode::HorizontalTopBottom => {
            let top_h = ((h as f32 * 0.55).round() as u32).clamp(1, h);
            let bot_y = ((h as f32 * 0.45).floor() as u32).min(h.saturating_sub(1));
            let bot_h = h.saturating_sub(bot_y).max(1);
            (
                page_img.crop_imm(0, 0, w, top_h),
                page_img.crop_imm(0, bot_y, w, bot_h),
            )
        }
    }
}

/// Split a page image into 2 overlapping tiles (left/right for 2-column, top 55%/bottom 55% otherwise).
pub fn split_page_tiles(page_img: &DynamicImage, two_column: bool) -> (DynamicImage, DynamicImage) {
    let mode = if two_column {
        TileSplitMode::VerticalLeftRight
    } else {
        TileSplitMode::HorizontalTopBottom
    };
    split_page_tiles_for_mode(page_img, mode)
}

fn pixel_is_dark(img: &DynamicImage, x: u32, y: u32, luma_threshold: u32) -> bool {
    let p = img.get_pixel(x, y).0;
    let luma = (p[0] as u32 * 299 + p[1] as u32 * 587 + p[2] as u32 * 114) / 1000;
    luma < luma_threshold
}

/// Returns `true` when the rendered page image has a real vertical whitespace gutter inside
/// the middle band (`x in 0.42..=0.58`, `y in 0.10..=0.90`). Prevents left/right vertical
/// tiling on single-column pages misclassified as two-column.
pub fn has_vertical_gutter(page_img: &DynamicImage) -> bool {
    let (w, h) = page_img.dimensions();
    if w < 32 || h < 32 {
        return false;
    }
    let x_start = ((w as f32 * 0.42).floor() as u32).min(w - 1);
    let x_end = ((w as f32 * 0.58).ceil() as u32).clamp(x_start + 1, w);
    let y_start = ((h as f32 * 0.10).floor() as u32).min(h - 1);
    let y_end = ((h as f32 * 0.90).ceil() as u32).clamp(y_start + 1, h);
    let y_step = (h / 400).max(1);

    let band_w = (x_end - x_start) as usize;
    let strip_w = ((w as f32 * 0.012).round() as usize)
        .clamp(3, 24)
        .min(band_w);
    let mut row_dark_counts = vec![0u32; band_w];
    let mut sampled_rows = 0u32;

    // Require some ink on both halves so blank pages are not treated as two-column.
    let left_x0 = (w as f32 * 0.10) as u32;
    let right_x1 = (w as f32 * 0.90) as u32;
    let mut left_ink = 0u32;
    let mut right_ink = 0u32;
    let side_step_x = (w / 100).max(1);

    let mut y = y_start;
    while y < y_end {
        sampled_rows += 1;
        let mut x = x_start;
        while x < x_end {
            if pixel_is_dark(page_img, x, y, 200) {
                row_dark_counts[(x - x_start) as usize] += 1;
            }
            x += 1;
        }
        let mut sx = left_x0;
        while sx < x_start {
            if pixel_is_dark(page_img, sx, y, 200) {
                left_ink += 1;
            }
            sx += side_step_x;
        }
        let mut rx = x_end;
        while rx < right_x1 {
            if pixel_is_dark(page_img, rx, y, 200) {
                right_ink += 1;
            }
            rx += side_step_x;
        }
        y += y_step;
    }

    if sampled_rows == 0 || left_ink < 10 || right_ink < 10 {
        return false;
    }

    // Ignore a single 1px vertical divider rule inside a gutter strip by checking the
    // best rolling `strip_w` window's second-quietest fraction (allowing up to 0.06 rows
    // with prose crossing, e.g. a brief title/abstract above 2-column body text).
    let max_ink_rows = (sampled_rows as f32 * 0.06).ceil() as u32;
    let mut sorted_strip = Vec::with_capacity(strip_w);
    for win_start in 0..=(band_w - strip_w) {
        sorted_strip.clear();
        sorted_strip.extend_from_slice(&row_dark_counts[win_start..win_start + strip_w]);
        sorted_strip.sort_unstable();
        // Compare near-upper-quartile column (ignores a 1px divider rule while catching
        // single-column prose lines that cross the entire band).
        let probe_idx = (strip_w * 3 / 4).min(strip_w - 1);
        if sorted_strip[probe_idx] <= max_ink_rows {
            return true;
        }
    }
    false
}

/// Count distinct horizontal text-like ink bands strictly outside `excluded_boxes`
/// (figures/tables) and outer 4% page margins. Used as a zero-cost silent under-extraction
/// guard for dense scanned/image pages.
pub fn count_non_figure_text_bands(page_img: &DynamicImage, excluded_boxes: &[NormBox]) -> usize {
    let (w, h) = page_img.dimensions();
    if w < 16 || h < 16 {
        return 0;
    }
    let x_start = ((w as f32 * 0.04).floor() as u32).min(w - 1);
    let x_end = ((w as f32 * 0.96).ceil() as u32).clamp(x_start + 1, w);
    let y_start = ((h as f32 * 0.04).floor() as u32).min(h - 1);
    let y_end = ((h as f32 * 0.96).ceil() as u32).clamp(y_start + 1, h);
    let x_step = (w / 320).max(1);
    let y_step = (h / 500).max(1);
    let total_cols = ((x_end - x_start) as usize)
        .div_ceil(x_step as usize)
        .max(1);
    let min_unmasked_cols = (total_cols / 5).max(8);

    let mut bands = 0usize;
    let mut in_band = false;
    let mut y = y_start;
    while y < y_end {
        let ny = (y as f32 + 0.5) / (h as f32);
        let mut unmasked = 0usize;
        let mut dark = 0usize;
        let mut transitions = 0usize;
        let mut prev_dark: Option<bool> = None;

        let mut x = x_start;
        while x < x_end {
            let nx = (x as f32 + 0.5) / (w as f32);
            let excluded = excluded_boxes
                .iter()
                .any(|b| ny >= b.top && ny <= b.bottom && nx >= b.left && nx <= b.right);
            if excluded {
                prev_dark = None;
                x += x_step;
                continue;
            }
            let is_dark = pixel_is_dark(page_img, x, y, 175);
            unmasked += 1;
            if is_dark {
                dark += 1;
            }
            if let Some(pd) = prev_dark
                && pd != is_dark
            {
                transitions += 1;
            }
            prev_dark = Some(is_dark);
            x += x_step;
        }

        let is_text_row = if unmasked >= min_unmasked_cols {
            let frac = dark as f32 / unmasked as f32;
            (0.03..=0.85).contains(&frac) && transitions >= 6
        } else {
            false
        };
        if is_text_row {
            if !in_band {
                bands += 1;
                in_band = true;
            }
        } else {
            in_band = false;
        }
        y += y_step;
    }
    bands
}

/// Project full-page normalized regions into a split tile's `[0.0, 1.0]` coordinate space
/// according to `mode` and whether this is Tile B (`second_tile = true`).
pub fn project_regions_to_tile_for_mode(
    slots: &[RegionBox],
    mode: TileSplitMode,
    second_tile: bool,
) -> Vec<RegionBox> {
    let vertical_cut = matches!(
        mode,
        TileSplitMode::VerticalLeftRight | TileSplitMode::VerticalRightLeft
    );
    let (start, end) = match (mode, second_tile) {
        (TileSplitMode::VerticalRightLeft, false) => (0.45_f32, 1.0_f32),
        (TileSplitMode::VerticalRightLeft, true) => (0.0_f32, 0.55_f32),
        (_, false) => (0.0_f32, 0.55_f32),
        (_, true) => (0.45_f32, 1.0_f32),
    };
    let span = end - start;
    let mut out = Vec::new();
    for slot in slots {
        if !is_visual_slot(slot.kind) {
            continue;
        }
        let b = slot.snapped_bbox;
        let (c0, c1) = if vertical_cut {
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
            if vertical_cut {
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

/// Project full-page normalized regions into a split tile's `[0.0, 1.0]` coordinate space.
pub fn project_regions_to_tile(
    slots: &[RegionBox],
    two_column: bool,
    second_tile: bool,
) -> Vec<RegionBox> {
    let mode = if two_column {
        TileSplitMode::VerticalLeftRight
    } else {
        TileSplitMode::HorizontalTopBottom
    };
    project_regions_to_tile_for_mode(slots, mode, second_tile)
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
