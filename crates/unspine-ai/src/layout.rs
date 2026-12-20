//! Pure deterministic page-layout and full-page scan heuristics.

use unspine_core::{CmapVerdict, NormBox, PageSignals, WritingDirection};

const FULL_PAGE_SCAN_AREA_MIN: f32 = 0.60;
const FULL_PAGE_SCAN_WIDTH_MIN: f32 = 0.78;
const FULL_PAGE_SCAN_HEIGHT_MIN: f32 = 0.72;

/// Returns true when a normalized bounding box spans nearly the whole page
/// (`area >= 0.60` or `width >= 0.78 && height >= 0.72`), indicating a full-page
/// scan or uploaded page raster rather than an embedded sub-figure.
pub fn is_full_page_scan_box(bbox: NormBox) -> bool {
    bbox.area() >= FULL_PAGE_SCAN_AREA_MIN
        || (bbox.width() >= FULL_PAGE_SCAN_WIDTH_MIN && bbox.height() >= FULL_PAGE_SCAN_HEIGHT_MIN)
}

/// Returns true when `signals` represents an image-only upload or scanned page where
/// a near-full-page `Figure` box is the page scan raster itself rather than an embedded figure.
pub fn is_scanned_or_image_page(signals: &PageSignals) -> bool {
    let h = &signals.text_health;
    let single_full_page_raster = signals.images.len() == 1
        && is_full_page_scan_box(signals.images[0].bbox)
        && (signals.images[0].bbox.area() >= 0.85
            || signals.spans.is_empty()
            || signals.spans.iter().any(|s| {
                let b = signals.images[0].bbox;
                s.bbox.left >= b.left - 0.02
                    && s.bbox.right <= b.right + 0.02
                    && s.bbox.top >= b.top - 0.02
                    && s.bbox.bottom <= b.bottom + 0.02
            }));
    h.char_count < 30
        || matches!(
            h.verdict,
            Some(CmapVerdict::InvisibleOcr | CmapVerdict::BrokenCMap)
        )
        || h.tr3_invisible_ratio > 0.10
        || h.tainted_span_ratio > 0.30
        || signals.writing_direction == WritingDirection::VerticalRl
        || single_full_page_raster
        || (signals.images.is_empty() && signals.image_coverage_pct >= 85.0)
}
