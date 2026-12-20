//! Disposable Set-of-Mark (SoM) overlay rendering, page tiling, and JPEG payload budgeting.
//!
//! Draws high-contrast 2px boxes and 5x7 bitmap slot labels onto a disposable copy of the
//! rendered page image so the original high-DPI crop source is never mutated.

use std::borrow::Cow;
use std::io::Cursor;

use image::codecs::jpeg::JpegEncoder;
use image::imageops::FilterType;
use image::{DynamicImage, ExtendedColorType, Rgb, RgbImage};
use unspine_core::{AppError, RegionBox, RegionKind};

pub const DEFAULT_VLM_MAX_LONG_EDGE: u32 = 1600;
pub const CASCADE_DPI300_MAX_LONG_EDGE: u32 = 3200;
pub const CASCADE_DPI200_MAX_LONG_EDGE: u32 = 2400;
pub const MAX_VLM_JPEG_BYTES: usize = 2_800_000;
const MIN_RESIZE_LONG_EDGE: u32 = 800;

/// Returns true for region kinds that receive a Set-of-Mark overlay tag on the VLM input copy.
pub fn is_som_slot(kind: RegionKind) -> bool {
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

fn slot_color(kind: RegionKind) -> Rgb<u8> {
    match kind {
        RegionKind::Figure | RegionKind::Chart | RegionKind::Diagram => Rgb([0, 140, 210]),
        RegionKind::Table => Rgb([218, 118, 0]),
        RegionKind::Formula => Rgb([182, 28, 130]),
        RegionKind::Callout => Rgb([18, 142, 74]),
        _ => Rgb([85, 95, 115]),
    }
}

/// Draw crisp 2px color-coded borders and 5x7 bitmap labels onto a disposable copy of `page_img`,
/// resize long edge to `<= 1600px`, and encode JPEG strictly under `2.8 MB`.
pub fn draw_som_overlay(page_img: &DynamicImage, slots: &[RegionBox]) -> Result<Vec<u8>, AppError> {
    draw_som_overlay_with_max_edge(page_img, slots, DEFAULT_VLM_MAX_LONG_EDGE)
}

/// Draw crisp 2px color-coded borders and 5x7 bitmap labels onto a disposable copy of `page_img`,
/// resize long edge to `<= max_long_edge`, and encode JPEG strictly under `2.8 MB`.
/// Used with explicit `max_long_edge = 3200` (300 DPI) or `2400` (200 DPI) ONLY on E5 cascade retries.
pub fn draw_som_overlay_with_max_edge(
    page_img: &DynamicImage,
    slots: &[RegionBox],
    max_long_edge: u32,
) -> Result<Vec<u8>, AppError> {
    let mut canvas = resize_rgb_copy(page_img, max_long_edge.max(MIN_RESIZE_LONG_EDGE))?;
    let (w, h) = canvas.dimensions();

    for slot in slots {
        if !is_som_slot(slot.kind) {
            continue;
        }
        let color = slot_color(slot.kind);
        let (x, y, bw, bh) = slot.snapped_bbox.to_pixel_rect(w, h);
        let x2 = x.saturating_add(bw).saturating_sub(1).min(w - 1);
        let y2 = y.saturating_add(bh).saturating_sub(1).min(h - 1);

        draw_rect_border(&mut canvas, x, y, x2, y2, 2, color);

        let label = sanitize_badge_label(&slot.id);
        if !label.is_empty() {
            draw_badge(&mut canvas, &label, x, y, bh, color);
        }
    }

    encode_rgb_jpeg_under_limit(&canvas, MAX_VLM_JPEG_BYTES)
}

/// Encode a clean (unannotated) image resized to `max_long_edge` as JPEG under `max_bytes`,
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
        if !is_som_slot(slot.kind) {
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

fn draw_rect_border(
    canvas: &mut RgbImage,
    x0: u32,
    y0: u32,
    x1: u32,
    y1: u32,
    thickness: u32,
    color: Rgb<u8>,
) {
    let (w, h) = canvas.dimensions();
    if w == 0 || h == 0 || x0 > x1 || y0 > y1 {
        return;
    }
    for t in 0..thickness {
        let top = (y0 + t).min(h - 1);
        let bot = y1.saturating_sub(t).min(h - 1);
        for x in x0..=x1.min(w - 1) {
            canvas.put_pixel(x, top, color);
            canvas.put_pixel(x, bot, color);
        }
        let left = (x0 + t).min(w - 1);
        let right = x1.saturating_sub(t).min(w - 1);
        for y in y0..=y1.min(h - 1) {
            canvas.put_pixel(left, y, color);
            canvas.put_pixel(right, y, color);
        }
    }
}

fn sanitize_badge_label(raw: &str) -> String {
    raw.chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | ':' | '.'))
        .take(16)
        .collect()
}

fn draw_badge(canvas: &mut RgbImage, label: &str, box_x: u32, box_y: u32, box_h: u32, bg: Rgb<u8>) {
    let (cw, ch) = canvas.dimensions();
    let scale: u32 = if cw >= 900 { 2 } else { 1 };
    let pad_x: u32 = 3 * scale;
    let pad_y: u32 = 2 * scale;
    let glyph_step: u32 = 6 * scale; // 5px glyph + 1px spacing
    let text_w = (label.len() as u32)
        .saturating_mul(glyph_step)
        .saturating_sub(scale);
    let badge_w = text_w + pad_x * 2;
    let badge_h = 7 * scale + pad_y * 2;

    if badge_w >= cw || badge_h >= ch {
        return;
    }

    // Place badge inside top-left for normal boxes; nudge above/below for tiny boxes (< 48px).
    let bx = box_x.min(cw - badge_w);
    let by = if box_h >= badge_h + 6 && box_h >= 48 {
        box_y.min(ch - badge_h)
    } else if box_y > badge_h {
        box_y - badge_h - 1
    } else {
        box_y.min(ch - badge_h)
    };

    for y in by..(by + badge_h).min(ch) {
        for x in bx..(bx + badge_w).min(cw) {
            canvas.put_pixel(x, y, bg);
        }
    }

    let fg = Rgb([255, 255, 255]);
    for (idx, ch_ascii) in label.bytes().enumerate() {
        let glyph = glyph_5x7(ch_ascii);
        let gx = bx + pad_x + (idx as u32) * glyph_step;
        let gy = by + pad_y;
        for (row, bits) in glyph.iter().enumerate() {
            for col in 0..5u32 {
                if (bits >> (4 - col)) & 1 == 1 {
                    for sy in 0..scale {
                        for sx in 0..scale {
                            let px = gx + col * scale + sx;
                            let py = gy + (row as u32) * scale + sy;
                            if px < cw && py < ch {
                                canvas.put_pixel(px, py, fg);
                            }
                        }
                    }
                }
            }
        }
    }
}

/// Pure-Rust 5x7 monochrome bitmap font (zero external font dependencies).
fn glyph_5x7(byte: u8) -> [u8; 7] {
    match byte.to_ascii_uppercase() {
        b'0' => [
            0b01110, 0b10001, 0b10011, 0b10101, 0b11001, 0b10001, 0b01110,
        ],
        b'1' => [
            0b00100, 0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110,
        ],
        b'2' => [
            0b01110, 0b10001, 0b00001, 0b00110, 0b01000, 0b10000, 0b11111,
        ],
        b'3' => [
            0b11110, 0b00001, 0b00001, 0b01110, 0b00001, 0b00001, 0b11110,
        ],
        b'4' => [
            0b00010, 0b00110, 0b01010, 0b10010, 0b11111, 0b00010, 0b00010,
        ],
        b'5' => [
            0b11111, 0b10000, 0b11110, 0b00001, 0b00001, 0b10001, 0b01110,
        ],
        b'6' => [
            0b00110, 0b01000, 0b10000, 0b11110, 0b10001, 0b10001, 0b01110,
        ],
        b'7' => [
            0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b01000, 0b01000,
        ],
        b'8' => [
            0b01110, 0b10001, 0b10001, 0b01110, 0b10001, 0b10001, 0b01110,
        ],
        b'9' => [
            0b01110, 0b10001, 0b10001, 0b01111, 0b00001, 0b00010, 0b01100,
        ],
        b'A' => [
            0b01110, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001,
        ],
        b'B' => [
            0b11110, 0b10001, 0b10001, 0b11110, 0b10001, 0b10001, 0b11110,
        ],
        b'C' => [
            0b01110, 0b10001, 0b10000, 0b10000, 0b10000, 0b10001, 0b01110,
        ],
        b'D' => [
            0b11100, 0b10010, 0b10001, 0b10001, 0b10001, 0b10010, 0b11100,
        ],
        b'E' => [
            0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b11111,
        ],
        b'F' => [
            0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b10000,
        ],
        b'G' => [
            0b01110, 0b10001, 0b10000, 0b10111, 0b10001, 0b10001, 0b01110,
        ],
        b'H' => [
            0b10001, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001,
        ],
        b'I' => [
            0b01110, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110,
        ],
        b'J' => [
            0b00111, 0b00010, 0b00010, 0b00010, 0b10010, 0b10010, 0b01100,
        ],
        b'K' => [
            0b10001, 0b10010, 0b10100, 0b11000, 0b10100, 0b10010, 0b10001,
        ],
        b'L' => [
            0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b11111,
        ],
        b'M' => [
            0b10001, 0b11011, 0b10101, 0b10101, 0b10001, 0b10001, 0b10001,
        ],
        b'N' => [
            0b10001, 0b11001, 0b10101, 0b10011, 0b10001, 0b10001, 0b10001,
        ],
        b'O' => [
            0b01110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110,
        ],
        b'P' => [
            0b11110, 0b10001, 0b10001, 0b11110, 0b10000, 0b10000, 0b10000,
        ],
        b'Q' => [
            0b01110, 0b10001, 0b10001, 0b10001, 0b10101, 0b10010, 0b01101,
        ],
        b'R' => [
            0b11110, 0b10001, 0b10001, 0b11110, 0b10100, 0b10010, 0b10001,
        ],
        b'S' => [
            0b01111, 0b10000, 0b10000, 0b01110, 0b00001, 0b00001, 0b11110,
        ],
        b'T' => [
            0b11111, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100,
        ],
        b'U' => [
            0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110,
        ],
        b'V' => [
            0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01010, 0b00100,
        ],
        b'W' => [
            0b10001, 0b10001, 0b10001, 0b10101, 0b10101, 0b11011, 0b10001,
        ],
        b'X' => [
            0b10001, 0b10001, 0b01010, 0b00100, 0b01010, 0b10001, 0b10001,
        ],
        b'Y' => [
            0b10001, 0b10001, 0b01010, 0b00100, 0b00100, 0b00100, 0b00100,
        ],
        b'Z' => [
            0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b10000, 0b11111,
        ],
        b'_' => [
            0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b11111,
        ],
        b'-' => [
            0b00000, 0b00000, 0b00000, 0b11111, 0b00000, 0b00000, 0b00000,
        ],
        b':' => [
            0b00000, 0b00100, 0b00100, 0b00000, 0b00100, 0b00100, 0b00000,
        ],
        b'.' => [
            0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b01100, 0b01100,
        ],
        _ => [
            0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b00000,
        ],
    }
}
