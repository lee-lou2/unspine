//! PDF structural inspection (`lopdf` + `pdftotext -bbox-layout` + `pdfinfo`),
//! per-span trust/CMap health, faux-bold deduplication, and 2-up spread detection.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;
use std::process::Command;

use image::DynamicImage;
use lopdf::content::Content;
use lopdf::{Dictionary, Document, LoadOptions, Object, ObjectId};
use quick_xml::events::Event;
use quick_xml::reader::Reader;
use regex::Regex;
use serde::{Deserialize, Serialize};
use tracing::debug;
use unicode_normalization::UnicodeNormalization;
use unspine_core::cjk::{
    CjkNormStats, FontHealthHint, NormCtx, detect_broken_cmap, detect_broken_cmap_font,
    detect_broken_cmap_page, detect_caesar_shifted_cmap, detect_dominant_lang, normalize_span,
};
use unspine_core::{
    AppError, CmapVerdict, ImageObjectHint, LangTag, NormBox, PageSignals, PageTextHealth,
    PageTransform, PdfMetadata, PdfOutlineItem, RawTextSpan, SpanTrust, VectorRegionHint,
    WritingDirection,
};

use crate::preflight::{
    MAX_FORM_XOBJECT_DEPTH, MAX_PREFLIGHT_RAW_SCAN_FILE_BYTES, MAX_TOTAL_OBJSTM_DECOMPRESS_BYTES,
    PdfPreflightLimits, classify_lopdf_load_error, mark_pdf_preflight_safe,
    preflight_document_safety, preflight_scan_raw_pdf_bytes,
};
use crate::render::{
    MAX_SUBPROCESS_STDOUT_BYTES, is_subprocess_hard_limit_error, is_subprocess_limit_error,
    is_subprocess_resource_limit_error, pdfinfo_timeout, pdftotext_timeout,
    run_command_with_timeout,
};

const MAX_CONTENT_DECOMPRESS_BYTES: usize = 4 * 1024 * 1024;
const MAX_DOC_CONTENT_DECOMPRESS_BYTES: usize = 64 * 1024 * 1024;
const MAX_FORM_DECOMPRESS_BYTES: usize = 4 * 1024 * 1024;
const MAX_OBJSTM_DECOMPRESS_BYTES: usize = MAX_TOTAL_OBJSTM_DECOMPRESS_BYTES;
const MAX_ANNOT_ARRAY_KEEP: usize = 256;
const MAX_FORM_DEPTH: usize = MAX_FORM_XOBJECT_DEPTH;
const MAX_PARENT_DEPTH: usize = 16;
pub const MAX_GSTATE_DEPTH: usize = 128;
pub const MAX_OPS_PER_PAGE: usize = 500_000;
/// PDF 1.7 / ISO 32000-1 Annex C maximum Name object length.
pub const MAX_FONT_KEY_BYTES: usize = 127;
const MAX_INTERNED_FONT_KEYS: usize = 4_096;
const EMPTY_FONT_KEY: u32 = 0;

/// Per-page font resource name interner: caps names at `MAX_FONT_KEY_BYTES` (127 B)
/// and maps them to compact `Copy` `u32` IDs so `q` pushes and `Tj`/`TJ` entries
/// never clone font key buffers on the heap.
#[derive(Debug)]
struct FontKeyInterner {
    keys: Vec<Box<[u8]>>,
    index: HashMap<Box<[u8]>, u32>,
}

impl FontKeyInterner {
    fn new() -> Self {
        let mut keys = Vec::with_capacity(16);
        keys.push(Box::from(&b""[..]));
        Self {
            keys,
            index: HashMap::new(),
        }
    }

    fn intern(&mut self, raw: &[u8]) -> u32 {
        let capped = &raw[..raw.len().min(MAX_FONT_KEY_BYTES)];
        if capped.is_empty() {
            return EMPTY_FONT_KEY;
        }
        if let Some(&id) = self.index.get(capped) {
            return id;
        }
        if self.keys.len() >= MAX_INTERNED_FONT_KEYS {
            return EMPTY_FONT_KEY;
        }
        let id = self.keys.len() as u32;
        let owned: Box<[u8]> = Box::from(capped);
        self.keys.push(owned.clone());
        self.index.insert(owned, id);
        id
    }

    #[cfg(test)]
    fn len(&self) -> usize {
        self.keys.len()
    }

    #[cfg(test)]
    fn resolve(&self, id: u32) -> &[u8] {
        self.keys.get(id as usize).map(|b| &**b).unwrap_or(&[])
    }
}

#[derive(Debug, Default, Clone, Copy)]
struct ContentWalkStats {
    ops_processed: usize,
    peak_gstate_depth: usize,
    truncated_ops: bool,
}

/// Detected vertical center split seam for a landscape two-up book spread scan.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub struct SpreadSplit {
    pub split_x_norm: f32,
    pub gutter_ink_ratio: f32,
    pub confidence: f32,
}

/// Parsed page from `pdftotext -bbox-layout` XML.
#[derive(Debug, Clone, PartialEq)]
pub struct BboxLayoutPage {
    pub width_pt: f32,
    pub height_pt: f32,
    pub words: Vec<BboxWord>,
}

/// Parsed word entry from `pdftotext -bbox-layout` XML.
#[derive(Debug, Clone, PartialEq)]
pub struct BboxWord {
    pub text: String,
    pub bbox: NormBox,
    /// Raw `[xMin, yMin, xMax, yMax]` points as emitted by `pdftotext -bbox-layout`.
    pub raw_pt: [f32; 4],
    pub block_idx: usize,
    pub line_idx: usize,
}

#[derive(Debug, Clone)]
struct FontMeta {
    name: String,
    weight_est: u16,
    is_italic: bool,
    is_mono: bool,
    is_type3: bool,
    has_tounicode: bool,
    has_custom_differences: bool,
    missing_tounicode: bool,
    is_embedded: bool,
}

#[derive(Debug, Clone)]
pub(crate) struct StreamTextEntry {
    pub(crate) bbox: NormBox,
    pub(crate) font_key: u32,
    pub(crate) size_pt: f32,
    pub(crate) tr_mode: u8,
    pub(crate) fill_alpha: f32,
    pub(crate) fill_lum: f32,
    pub(crate) angle_deg: f32,
    pub(crate) z_index: usize,
    pub(crate) is_clipped: bool,
    pub(crate) text_hint: String,
}

#[derive(Debug, Clone)]
struct PaintedImage {
    bbox: NormBox,
    has_alpha: bool,
    z_index: usize,
}

#[derive(Debug, Clone)]
struct FilledRect {
    bbox: NormBox,
    alpha: f32,
    lum: f32,
    z_index: usize,
}

#[derive(Debug, Clone, Copy)]
struct GraphicsState {
    ctm: [f32; 6],
    tr_mode: u8,
    fill_alpha: f32,
    fill_lum: f32,
    font_key: u32,
    font_size: f32,
    clip_box: Option<[f32; 4]>,
    clip_degenerate: bool,
}

impl Default for GraphicsState {
    fn default() -> Self {
        Self {
            ctm: [1.0, 0.0, 0.0, 1.0, 0.0, 0.0],
            tr_mode: 0,
            fill_alpha: 1.0,
            fill_lum: 0.0,
            font_key: EMPTY_FONT_KEY,
            font_size: 10.0,
            clip_box: None,
            clip_degenerate: false,
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct PageGeom {
    media_box: [f32; 4],   // [x0, y0, x1, y1] unrotated MediaBox
    visible_box: [f32; 4], // [x0, y0, x1, y1] unrotated CropBox ∩ MediaBox
    rotation_deg: u16,
    width_pt: f32,
    height_pt: f32,
    cropbox_clips_mediabox: bool,
}

impl PageGeom {
    /// Project raw `pdftotext -bbox-layout` `[xMin, yMin, xMax, yMax]` coordinates
    /// (which Poppler emits in rotated MediaBox frame, even with swapped `<page>` attrs on 90/270!)
    /// into upright post-`/Rotate`, post-`/CropBox` `[0.0, 1.0]` normalized space.
    /// Returns `None` if the word lies entirely outside `CropBox`.
    fn pdftotext_rect_to_crop_norm(&self, r: [f32; 4]) -> Option<NormBox> {
        let [mx0, my0, mx1, my1] = self.media_box;
        let [cx0, cy0, cx1, cy1] = self.visible_box;
        let (off_x, off_y, disp_w, disp_h) = match self.rotation_deg {
            90 => (cy0 - my0, cx0 - mx0, cy1 - cy0, cx1 - cx0),
            180 => (mx1 - cx1, cy0 - my0, cx1 - cx0, cy1 - cy0),
            270 => (my1 - cy1, mx1 - cx1, cy1 - cy0, cx1 - cx0),
            _ => (cx0 - mx0, my1 - cy1, cx1 - cx0, cy1 - cy0),
        };
        let dw = disp_w.max(1.0);
        let dh = disp_h.max(1.0);
        let left = (r[0] - off_x) / dw;
        let right = (r[2] - off_x) / dw;
        let top = (r[1] - off_y) / dh;
        let bottom = (r[3] - off_y) / dh;
        if right <= 0.0 || left >= 1.0 || bottom <= 0.0 || top >= 1.0 {
            return None;
        }
        NormBox::try_new(top, bottom, left, right).ok()
    }
    fn pdf_rect_to_norm(&self, rect: [f32; 4]) -> Option<NormBox> {
        let corners = [
            (rect[0], rect[1]),
            (rect[2], rect[1]),
            (rect[2], rect[3]),
            (rect[0], rect[3]),
        ];
        let mut min_x = f32::INFINITY;
        let mut max_x = f32::NEG_INFINITY;
        let mut min_y = f32::INFINITY;
        let mut max_y = f32::NEG_INFINITY;
        for (px, py) in corners {
            let (nx, ny) = self.pdf_point_to_norm(px, py);
            min_x = min_x.min(nx);
            max_x = max_x.max(nx);
            min_y = min_y.min(ny);
            max_y = max_y.max(ny);
        }
        NormBox::try_new(min_y, max_y, min_x, max_x).ok()
    }

    /// Map unrotated PDF user-space point (bottom-left origin) to displayed top-left `[0, 1]`.
    fn pdf_point_to_norm(&self, x: f32, y: f32) -> (f32, f32) {
        let vx = (self.visible_box[2] - self.visible_box[0]).max(1.0);
        let vy = (self.visible_box[3] - self.visible_box[1]).max(1.0);
        let ux = ((x - self.visible_box[0]) / vx).clamp(0.0, 1.0);
        let uy = ((y - self.visible_box[1]) / vy).clamp(0.0, 1.0);
        match self.rotation_deg {
            90 => (uy, ux),
            180 => (1.0 - ux, uy),
            270 => (1.0 - uy, 1.0 - ux),
            _ => (ux, 1.0 - uy),
        }
    }
}

pub(crate) fn inspect_load_options() -> LoadOptions {
    LoadOptions {
        max_decompressed_size: Some(MAX_OBJSTM_DECOMPRESS_BYTES),
        filter: Some(filter_inspect_object),
        ..Default::default()
    }
}

/// Drop annotation objects and truncate huge `/Annots` arrays during inspection
/// to neutralize malformed annotation memory spikes (e.g. pdfjs_0132_bug1978317).
fn filter_inspect_object(id: ObjectId, obj: &mut Object) -> Option<(ObjectId, Object)> {
    if let Object::Dictionary(dict) = obj {
        if dict
            .get(b"Type")
            .and_then(Object::as_name)
            .is_ok_and(|t| t == b"Annot")
        {
            return None;
        }
        if dict
            .get(b"Type")
            .and_then(Object::as_name)
            .is_ok_and(|t| t == b"Page")
            && dict
                .get(b"Annots")
                .and_then(Object::as_array)
                .is_ok_and(|a| a.len() > MAX_ANNOT_ARRAY_KEEP)
        {
            dict.remove(b"Annots");
        }
    }
    Some((id, obj.clone()))
}

/// Fast in-memory PDF safety preflight + page count (with bounded `pdfinfo` fallback)
/// for admission checks before queuing.
pub fn count_pdf_pages_mem(bytes: &[u8]) -> Result<u32, AppError> {
    preflight_scan_raw_pdf_bytes(bytes, &PdfPreflightLimits::default()).map_err(AppError::from)?;
    match Document::load_mem_with_options(bytes, inspect_load_options()) {
        Ok(doc) => {
            preflight_document_safety(&doc).map_err(AppError::from)?;
            let count = doc.get_pages().len() as u32;
            if count > 0 {
                return Ok(count);
            }
        }
        Err(err) => {
            if let Some(safety) = classify_lopdf_load_error(&err) {
                return Err(safety.into());
            }
        }
    }
    let tmp_path = std::env::temp_dir().join(format!(
        "unspine_pgchk_{}_{}.pdf",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    ));
    std::fs::write(&tmp_path, bytes)?;
    let info = run_pdfinfo(&tmp_path);
    let _ = std::fs::remove_file(&tmp_path);
    if let Some(meta) = info?
        && meta.page_count > 0
    {
        return Ok(meta.page_count);
    }
    Err(AppError::InvalidPdf(
        "could not determine PDF page count; file may be corrupted or encrypted".into(),
    ))
}

/// Inspect a PDF combining pre-Poppler `lopdf` structural safety preflight, `pdfinfo`,
/// `lopdf` content inspection, and `pdftotext -bbox-layout`.
pub fn inspect_pdf(pdf_path: &Path) -> Result<(PdfMetadata, Vec<PageSignals>), AppError> {
    if !pdf_path.exists() {
        return Err(AppError::InvalidPdf(format!(
            "file does not exist: {}",
            pdf_path.display()
        )));
    }

    // Layer B pre-Poppler structural safety gate: MUST run BEFORE spawning pdfinfo/pdftotext/pdfimages.
    let meta = std::fs::metadata(pdf_path)?;
    let lopdf_load = if meta.len() <= MAX_PREFLIGHT_RAW_SCAN_FILE_BYTES {
        let bytes = std::fs::read(pdf_path)?;
        preflight_scan_raw_pdf_bytes(&bytes, &PdfPreflightLimits::default())
            .map_err(AppError::from)?;
        Document::load_mem_with_options(&bytes, inspect_load_options())
    } else {
        Document::load_with_options(pdf_path, inspect_load_options())
    };
    let lopdf_doc = match lopdf_load {
        Ok(doc) => {
            preflight_document_safety(&doc).map_err(AppError::from)?;
            mark_pdf_preflight_safe(pdf_path);
            Some(doc)
        }
        Err(err) => {
            if let Some(safety) = classify_lopdf_load_error(&err) {
                return Err(safety.into());
            }
            None
        }
    };

    let pdfinfo_meta = match run_pdfinfo(pdf_path) {
        Ok(meta) => meta,
        Err(err) if lopdf_doc.is_some() && is_subprocess_resource_limit_error(&err) => {
            tracing::warn!(
                path = %pdf_path.display(),
                error = %err,
                "optional pdfinfo metadata lookup terminated by signal/resource limit; continuing with lopdf metadata"
            );
            None
        }
        Err(err) => return Err(err),
    };

    if lopdf_doc.is_none() && pdfinfo_meta.is_none() {
        return Err(AppError::InvalidPdf(format!(
            "neither lopdf nor pdfinfo could open {}",
            pdf_path.display()
        )));
    }

    let mut metadata = PdfMetadata::default();
    if let Some(ref info) = pdfinfo_meta {
        metadata.title = info.title.clone();
        metadata.author = info.author.clone();
        metadata.subject = info.subject.clone();
        metadata.page_count = info.page_count;
    }

    let mut pages_by_num: BTreeMap<u32, ObjectId> = BTreeMap::new();
    if let Some(ref doc) = lopdf_doc {
        merge_lopdf_metadata(doc, &mut metadata);
        pages_by_num = doc.get_pages();
        if metadata.page_count == 0 {
            metadata.page_count = pages_by_num.len() as u32;
        }
    }

    // `pdftotext` and `pdfimages` each interpret every page and dominate inspection of long books.
    // They are independent, so overlap them; the global Poppler semaphore still caps processes.
    let (text_layer, pdfimages_by_page) = std::thread::scope(|scope| {
        let pdfimages = scope.spawn(|| run_pdfimages_list(pdf_path));
        let text_layer = extract_text_layer(pdf_path);
        (text_layer, pdfimages.join().unwrap_or_default())
    });
    let (bbox_pages, used_plain_fallback) = text_layer?;
    if metadata.page_count == 0 {
        metadata.page_count = bbox_pages.len() as u32;
    }
    if metadata.page_count == 0 {
        return Err(AppError::InvalidPdf("PDF reports zero pages".into()));
    }

    let cid_literal_re = Regex::new(r"\(cid:\d+\)").ok();
    let mut all_signals = Vec::with_capacity(metadata.page_count as usize);
    let mut remaining_doc_bytes = MAX_DOC_CONTENT_DECOMPRESS_BYTES;

    for page_num in 1..=metadata.page_count {
        let mut geom = PageGeom {
            media_box: [0.0, 0.0, 595.0, 842.0],
            visible_box: [0.0, 0.0, 595.0, 842.0],
            rotation_deg: 0,
            width_pt: 595.0,
            height_pt: 842.0,
            cropbox_clips_mediabox: false,
        };
        let mut has_lopdf_geom = false;
        let mut font_interner = FontKeyInterner::new();
        let mut font_map: HashMap<u32, FontMeta> = HashMap::new();
        let mut text_entries: Vec<StreamTextEntry> = Vec::new();
        let mut filled_rects: Vec<FilledRect> = Vec::new();
        let mut painted_images: Vec<PaintedImage> = Vec::new();
        let mut images: Vec<ImageObjectHint> = Vec::new();
        let mut vectors: Vec<VectorRegionHint> = Vec::new();
        let mut total_text_ops = 0usize;
        let mut tr3_text_ops = 0usize;
        let mut missing_tu_ops = 0usize;
        let mut type3_text_ops = 0usize;
        let mut vector_op_count = 0u32;

        if let (Some(doc), Some(&page_id)) = (lopdf_doc.as_ref(), pages_by_num.get(&page_num)) {
            if let Some(g) = extract_page_geom(doc, page_id) {
                geom = g;
                has_lopdf_geom = true;
            }
            font_map = extract_page_fonts(doc, page_id, &mut font_interner);
            if font_map.values().any(|f| f.is_embedded) {
                metadata.has_embedded_fonts = true;
            }
            let mut visited_forms = HashSet::new();
            let mut z_counter = 0usize;
            let mut walk_stats = ContentWalkStats::default();
            let mut raw_vec_boxes: Vec<(NormBox, u32, bool)> = Vec::new();
            walk_page_content(
                doc,
                page_id,
                &geom,
                &mut font_map,
                &mut font_interner,
                &mut visited_forms,
                0,
                GraphicsState::default(),
                &mut z_counter,
                &mut remaining_doc_bytes,
                &mut walk_stats,
                &mut text_entries,
                &mut filled_rects,
                &mut painted_images,
                &mut images,
                &mut raw_vec_boxes,
                &mut total_text_ops,
                &mut tr3_text_ops,
                &mut missing_tu_ops,
                &mut type3_text_ops,
                &mut vector_op_count,
            );
            vectors = cluster_vector_regions(raw_vec_boxes);
        }

        // Fallback image detection via `pdfimages -list` when lopdf misses nested/indirect XObjects
        // or cannot load a PDF 2.0 stream, so figure-bearing pages are never misrouted to NativeFastPath.
        if images.is_empty()
            && let Some(ext_imgs) = pdfimages_by_page.get(&page_num)
        {
            for (idx, &(pw, ph)) in ext_imgs.iter().enumerate() {
                images.push(ImageObjectHint {
                    id: format!("pdfimg_{}", idx + 1),
                    bbox: NormBox::from([0.12, 0.62, 0.10, 0.90]),
                    pixel_width: pw,
                    pixel_height: ph,
                    has_alpha: false,
                });
            }
        }

        let bbox_page = bbox_pages.get((page_num - 1) as usize);
        if !has_lopdf_geom
            && let Some(bp) = bbox_page
            && bp.width_pt > 1.0
            && bp.height_pt > 1.0
        {
            geom.width_pt = bp.width_pt;
            geom.height_pt = bp.height_pt;
            geom.media_box = [0.0, 0.0, bp.width_pt, bp.height_pt];
            geom.visible_box = geom.media_box;
        }

        let mut spans: Vec<RawTextSpan> = Vec::new();
        let mut has_occluded_text = text_entries.iter().any(|e| {
            e.is_clipped
                || e.fill_alpha < 0.05
                || painted_images.iter().any(|img| {
                    !img.has_alpha
                        && img.z_index > e.z_index
                        && containment(&e.bbox, &img.bbox) >= 0.70
                })
        });
        let mut hard_occluded_chars = 0usize;
        let max_text_z = text_entries.iter().map(|e| e.z_index).max().unwrap_or(0);
        let all_entries_clipped =
            !text_entries.is_empty() && text_entries.iter().all(|e| e.is_clipped);

        if let Some(bp) = bbox_page {
            let plain_lines: HashMap<usize, String> = if used_plain_fallback && tr3_text_ops > 0 {
                let mut acc: HashMap<usize, Vec<&str>> = HashMap::new();
                for w in &bp.words {
                    acc.entry(w.line_idx).or_default().push(w.text.as_str());
                }
                acc.into_iter()
                    .map(|(idx, parts)| (idx, parts.join(" ").to_lowercase()))
                    .collect()
            } else {
                HashMap::new()
            };
            for w in &bp.words {
                let Some(word_bbox) = (if has_lopdf_geom {
                    geom.pdftotext_rect_to_crop_norm(w.raw_pt)
                } else {
                    Some(w.bbox)
                }) else {
                    // Word lies outside CropBox (printer marks / bleed / slug).
                    continue;
                };
                let matched = match_stream_entry(&word_bbox, &text_entries);
                let default_tr = if total_text_ops > 0 && tr3_text_ops == total_text_ops {
                    3
                } else {
                    0
                };
                let default_angle = if !text_entries.is_empty()
                    && text_entries.iter().all(|e| is_rotated_angle(e.angle_deg))
                {
                    text_entries[0].angle_deg
                } else {
                    0.0
                };
                let (
                    font_meta,
                    size_pt,
                    mut tr_mode,
                    fill_alpha,
                    fill_lum,
                    angle_deg,
                    z_idx,
                    is_clipped,
                ) = match matched {
                    Some(entry) => (
                        font_map.get(&entry.font_key),
                        entry.size_pt,
                        entry.tr_mode,
                        entry.fill_alpha,
                        entry.fill_lum,
                        entry.angle_deg,
                        entry.z_index,
                        entry.is_clipped,
                    ),
                    None => (
                        None,
                        estimate_size_pt(&word_bbox, geom.height_pt),
                        default_tr,
                        1.0,
                        0.0,
                        default_angle,
                        0,
                        all_entries_clipped,
                    ),
                };

                // On plain-text fallback (no real bboxes), suppress `3 Tr` lines/words by content.
                if tr_mode != 3
                    && tr3_text_ops > 0
                    && ((used_plain_fallback
                        && matches_plain_fallback_tr3(
                            &w.text,
                            plain_lines
                                .get(&w.line_idx)
                                .map(String::as_str)
                                .unwrap_or(""),
                            &text_entries,
                        ))
                        || (!used_plain_fallback
                            && matches_tr3_y_band(&word_bbox, &w.text, matched, &text_entries)))
                {
                    tr_mode = 3;
                }

                // Fix 3: Detect invisible alpha, white-on-white text (unless painted on a darker
                // fill behind it), degenerate `W`/`W*` clip box, text buried under a higher-z
                // opaque image XObject (`0 Tr` behind raster image) or higher-z opaque redaction
                // rectangle, plus translucent rotated watermark stamps (`fill_alpha < 0.35 && rotated`).
                let has_dark_backdrop = matched.is_some()
                    && filled_rects.iter().any(|r| {
                        r.z_index < z_idx
                            && r.alpha >= 0.5
                            && r.lum < 0.70
                            && containment(&word_bbox, &r.bbox) >= 0.80
                    });
                let white_on_white = fill_lum >= 0.98 && !has_dark_backdrop;
                let translucent_rotated_wm = fill_alpha < 0.35 && is_rotated_angle(angle_deg);
                let occluded_by_rect = matched.is_some()
                    && filled_rects.iter().any(|r| {
                        r.z_index > z_idx
                            && r.alpha >= 0.85
                            && (r.lum >= 0.96 || r.lum <= 0.12)
                            && containment(&word_bbox, &r.bbox) >= 0.80
                    });
                let occluded_by_image = if matched.is_some() {
                    painted_images.iter().any(|img| {
                        !img.has_alpha
                            && img.z_index > z_idx
                            && containment(&word_bbox, &img.bbox) >= 0.70
                    })
                } else if !text_entries.is_empty() {
                    painted_images.iter().any(|img| {
                        !img.has_alpha
                            && img.z_index > max_text_z
                            && containment(&word_bbox, &img.bbox) >= 0.70
                    })
                } else {
                    false
                };
                let hard_occluded = fill_alpha < 0.05
                    || white_on_white
                    || is_clipped
                    || occluded_by_rect
                    || occluded_by_image;
                if hard_occluded {
                    has_occluded_text = true;
                    hard_occluded_chars += w.text.chars().count().max(1);
                }
                let is_occluded = hard_occluded || translucent_rotated_wm;

                spans.push(RawTextSpan {
                    text: w.text.clone(),
                    bbox: word_bbox,
                    font_name: font_meta
                        .map(|f| f.name.clone())
                        .unwrap_or_else(|| "unknown".into()),
                    size_pt,
                    weight_est: font_meta.map(|f| f.weight_est).unwrap_or(400),
                    is_italic: font_meta.is_some_and(|f| f.is_italic),
                    is_mono: font_meta.is_some_and(|f| f.is_mono),
                    angle_deg,
                    tr_mode,
                    fill_alpha,
                    is_occluded,
                    trust: SpanTrust::Clean,
                });
            }
        }

        mark_arxiv_margin_watermarks(&mut spans);
        let spans = dedup_faux_bold(spans);

        // Compute rough language sample before CJK normalization, excluding `3 Tr` and occluded
        // spans so poisoned invisible OCR layers cannot hijack the detected page language.
        let raw_concat: String = spans
            .iter()
            .filter(|s| s.tr_mode != 3 && !s.is_occluded)
            .map(|s| s.text.as_str())
            .collect::<Vec<_>>()
            .join(" ");
        let detected_lang = detect_dominant_lang(&raw_concat);
        let norm_ctx = NormCtx {
            lang_hint: detected_lang,
            preserve_ivs: true,
            preserve_old_hangul: true,
        };

        let font_missing_tu: HashMap<String, bool> = font_map
            .values()
            .map(|f| (f.name.clone(), f.missing_tounicode))
            .collect();
        let font_is_type3: HashMap<String, bool> = font_map
            .values()
            .map(|f| (f.name.clone(), f.is_type3))
            .collect();
        let font_custom_diff_no_tu: HashMap<String, bool> = font_map
            .values()
            .map(|f| (f.name.clone(), f.has_custom_differences && !f.has_tounicode))
            .collect();
        let all_ops_type3 = total_text_ops > 0 && type3_text_ops == total_text_ops;
        let has_type3_font = font_map.values().any(|f| f.is_type3) || type3_text_ops > 0;

        // Fix 2 & Fix 4: Per-font / script-isolated CMap integrity audit BEFORE page-level aggregation
        // so clean Latin prose in one font can NEVER dilute a broken CJK or shifted font on the same page.
        let mut per_font_samples: BTreeMap<String, String> = BTreeMap::new();
        for s in &spans {
            if s.tr_mode == 3 || s.is_occluded {
                continue;
            }
            let entry = per_font_samples.entry(s.font_name.clone()).or_default();
            if !entry.is_empty() {
                entry.push(' ');
            }
            entry.push_str(&s.text);
        }
        let mut tainted_fonts: HashSet<String> = HashSet::new();
        let mut has_tainted_font = false;
        let mut has_shifted_cmap = false;
        let mut font_audit_notes: Vec<String> = Vec::new();
        for (fname, ftext) in &per_font_samples {
            let (norm_font_text, _) = normalize_span(ftext, &norm_ctx);
            let struct_taint = font_is_type3.get(fname).copied().unwrap_or(false)
                || font_missing_tu.get(fname).copied().unwrap_or(false)
                || font_custom_diff_no_tu.get(fname).copied().unwrap_or(false);
            let audit = detect_broken_cmap_font(&norm_font_text);
            if audit.is_shifted {
                has_shifted_cmap = true;
            }
            if struct_taint || audit.is_broken {
                tainted_fonts.insert(fname.clone());
                has_tainted_font = true;
                if !audit.reasons.is_empty() {
                    font_audit_notes
                        .push(format!("font_tainted:{fname}:{}", audit.reasons.join(",")));
                } else {
                    font_audit_notes.push(format!("font_tainted:{fname}:structural"));
                }
            }
        }

        let mut agg_stats = CjkNormStats::default();
        let mut total_chars = 0usize;
        let mut kangxi_chars = 0usize;
        let mut pua_chars = 0usize;
        let mut cid_literal_chars = 0usize;
        let mut old_hangul_seen = false;
        let mut tainted_chars = 0usize;
        let mut type3_chars = 0usize;
        let mut tr3_chars = 0usize;
        let mut sanitized_parts: Vec<String> = Vec::new();
        let mut final_spans: Vec<RawTextSpan> = Vec::with_capacity(spans.len());

        for mut span in spans {
            let (norm_text, stats) = normalize_span(&span.text, &norm_ctx);
            let span_chars = norm_text.chars().count().max(1);
            let span_kangxi = count_kangxi(&span.text);
            let span_pua = count_pua(&norm_text);
            let span_cid_lit = cid_literal_re
                .as_ref()
                .map(|re| re.find_iter(&span.text).count())
                .unwrap_or(0);
            let span_old_hangul = has_old_hangul(&norm_text);
            let missing_tu = font_missing_tu
                .get(&span.font_name)
                .copied()
                .unwrap_or(false);
            let is_type3_span =
                all_ops_type3 || font_is_type3.get(&span.font_name).copied().unwrap_or(false);
            let font_tainted = tainted_fonts.contains(&span.font_name);

            total_chars += span_chars;
            kangxi_chars += span_kangxi;
            pua_chars += span_pua;
            cid_literal_chars += span_cid_lit * 6;
            old_hangul_seen |= span_old_hangul || stats.old_hangul_detected > 0;
            agg_stats.nfd_repaired += stats.nfd_repaired;
            agg_stats.compat_jamo_repaired += stats.compat_jamo_repaired;
            agg_stats.kangxi_mapped += stats.kangxi_mapped;
            agg_stats.ivs_preserved += stats.ivs_preserved;
            agg_stats.ligatures_expanded += stats.ligatures_expanded;
            agg_stats.old_hangul_detected += stats.old_hangul_detected;
            agg_stats.suspicious_pua += span_pua as u32 + stats.suspicious_pua;
            agg_stats.fffd_count += stats.fffd_count;

            let fffd_ratio = stats.fffd_count as f32 / span_chars as f32;
            let pua_ratio = span_pua as f32 / span_chars as f32;

            let span_verdict = detect_broken_cmap(
                &CjkNormStats {
                    suspicious_pua: span_pua as u32,
                    ..stats.clone()
                },
                &FontHealthHint {
                    missing_tounicode: missing_tu,
                    tr3_ratio: if span.tr_mode == 3 { 1.0 } else { 0.0 },
                    extractor_disagreement: 0.0,
                },
                &norm_text,
                detected_lang,
            );

            span.trust = if span.tr_mode == 3 {
                tr3_chars += span_chars;
                SpanTrust::LegacyOcrTr3
            } else if span.is_occluded {
                SpanTrust::Occluded
            } else if is_type3_span {
                type3_chars += span_chars;
                tainted_chars += span_chars;
                SpanTrust::TaintedCMap
            } else if missing_tu
                || font_tainted
                || span_cid_lit > 0
                || fffd_ratio > 0.05
                || (pua_ratio > 0.05 && span_chars > 1)
                || span_verdict == CmapVerdict::BrokenCMap
            {
                tainted_chars += span_chars;
                SpanTrust::TaintedCMap
            } else if span_kangxi > 0 {
                SpanTrust::NeedsKangxiMap
            } else if stats.nfd_repaired > 0 {
                SpanTrust::RecoverableNfd
            } else {
                SpanTrust::Clean
            };

            if matches!(
                span.trust,
                SpanTrust::Clean | SpanTrust::RecoverableNfd | SpanTrust::NeedsKangxiMap
            ) {
                span.text = norm_text.clone();
                sanitized_parts.push(norm_text);
            }
            final_spans.push(span);
        }

        let denom = total_chars.max(1) as f32;
        let tr3_stream_ratio = if total_text_ops > 0 {
            tr3_text_ops as f32 / total_text_ops as f32
        } else {
            0.0
        };
        let tr3_invisible_ratio = (tr3_chars as f32 / denom).max(tr3_stream_ratio);
        let missing_tu_ratio = if total_text_ops > 0 {
            missing_tu_ops as f32 / total_text_ops as f32
        } else {
            0.0
        };
        let type3_char_ratio = (type3_chars as f32 / denom).clamp(0.0, 1.0);
        let tainted_span_ratio = (tainted_chars as f32 / denom).clamp(0.0, 1.0);
        let cid_unmapped_ratio =
            ((cid_literal_chars as f32 / denom) + missing_tu_ratio).clamp(0.0, 1.0);

        let sanitized_text = sanitized_parts.join(" ");
        let final_lang = if sanitized_text.is_empty() {
            detected_lang
        } else {
            detect_dominant_lang(&sanitized_text)
        };
        let (page_script_broken, ks_x_1001_ratio, page_cmap_reasons) =
            detect_broken_cmap_page(&sanitized_text);
        if detect_caesar_shifted_cmap(&sanitized_text).is_some() {
            has_shifted_cmap = true;
            has_tainted_font = true;
        }
        if page_script_broken {
            has_tainted_font = true;
        }
        let page_cmap_verdict = detect_broken_cmap(
            &agg_stats,
            &FontHealthHint {
                missing_tounicode: missing_tu_ratio > 0.15,
                tr3_ratio: tr3_invisible_ratio,
                extractor_disagreement: 0.0,
            },
            &sanitized_text,
            final_lang,
        );

        let image_occluded_all = has_occluded_text
            && hard_occluded_chars > 0
            && hard_occluded_chars * 2 >= total_chars.max(1)
            && sanitized_text.trim().is_empty();

        let page_verdict = if tr3_invisible_ratio > 0.5 || image_occluded_all {
            CmapVerdict::InvisibleOcr
        } else if cid_unmapped_ratio > 0.15
            || type3_char_ratio > 0.35
            || (has_type3_font && total_text_ops > 0 && type3_text_ops * 2 >= total_text_ops)
            || has_shifted_cmap
            || (agg_stats.fffd_count as f32 / denom) > 0.01
            || (pua_chars as f32 / denom) > 0.04
            || tainted_span_ratio > 0.35
            || page_script_broken
            || page_cmap_verdict == CmapVerdict::BrokenCMap
        {
            CmapVerdict::BrokenCMap
        } else if tainted_span_ratio > 0.01
            || missing_tu_ratio > 0.01
            || has_type3_font
            || has_tainted_font
        {
            CmapVerdict::PartialTaint
        } else if agg_stats.nfd_repaired > 0 {
            CmapVerdict::RecoverableNfd
        } else {
            CmapVerdict::Clean
        };

        let mut notes = Vec::new();
        if has_type3_font {
            notes.push("type3_font_detected".into());
        }
        if has_occluded_text {
            notes.push("occluded_text_detected".into());
        }
        if has_shifted_cmap {
            notes.push("caesar_shifted_cmap_detected".into());
        }
        notes.extend(font_audit_notes);
        if missing_tu_ratio > 0.0 {
            notes.push(format!(
                "missing_tounicode_ops={:.1}%",
                missing_tu_ratio * 100.0
            ));
        }
        if tr3_invisible_ratio > 0.05 {
            notes.push(format!("tr3_invisible={:.1}%", tr3_invisible_ratio * 100.0));
        }
        if kangxi_chars > 0 {
            notes.push(format!("kangxi_chars={kangxi_chars}"));
        }
        if old_hangul_seen {
            notes.push("old_hangul_detected".into());
        }
        if geom.cropbox_clips_mediabox {
            notes.push("cropbox_clips_mediabox".into());
        }
        if used_plain_fallback {
            notes.push("pdftotext_plain_fallback".into());
        }
        if page_script_broken {
            notes.extend(page_cmap_reasons);
        } else if page_cmap_verdict == CmapVerdict::BrokenCMap && tainted_span_ratio <= 0.35 {
            notes.push("page_level_broken_cmap".into());
        }

        let text_health = PageTextHealth {
            verdict: Some(page_verdict),
            char_count: total_chars,
            fffd_ratio: agg_stats.fffd_count as f32 / denom,
            pua_ratio: pua_chars as f32 / denom,
            cid_unmapped_ratio,
            kangxi_ratio: kangxi_chars as f32 / denom,
            tr3_invisible_ratio,
            nfd_repaired_count: agg_stats.nfd_repaired,
            old_hangul_detected: old_hangul_seen,
            tainted_span_ratio,
            ks_x_1001_ratio,
            has_type3_font,
            type3_char_ratio,
            has_tainted_font,
            has_occluded_text,
            has_shifted_cmap,
            used_plain_fallback,
            notes,
        };

        let writing_direction = detect_writing_direction(&final_spans, final_lang);
        let likely_two_column = !used_plain_fallback && detect_two_column(&final_spans);
        let image_coverage_pct = estimate_image_coverage_pct(&images);
        let is_blank = sanitized_text.trim().is_empty()
            && images.is_empty()
            && vector_op_count < 3
            && tr3_invisible_ratio < 0.05;

        all_signals.push(PageSignals {
            page_num,
            transform: PageTransform {
                page_index: page_num,
                source_pdf_page: page_num,
                spread_half: None,
                width_pt: geom.width_pt,
                height_pt: geom.height_pt,
                rotation_deg: geom.rotation_deg,
                deskew_deg: 0.0,
            },
            spans: final_spans,
            sanitized_text,
            text_health,
            images,
            vectors,
            image_coverage_pct,
            detected_lang: final_lang,
            writing_direction,
            likely_two_column,
            is_blank,
        });
    }

    Ok((metadata, all_signals))
}

/// Parse `pdftotext -bbox-layout` XHTML output into structured pages and normalized words.
/// Handles XML character references (`Event::GeneralRef`) produced by `quick-xml` 0.42+.
pub fn parse_bbox_layout_xml(xml: &str) -> Result<Vec<BboxLayoutPage>, AppError> {
    let mut reader = Reader::from_str(xml);
    reader.config_mut().trim_text(false);

    let mut pages = Vec::new();
    let mut cur_page: Option<BboxLayoutPage> = None;
    let mut block_idx = 0usize;
    let mut line_idx = 0usize;
    let mut cur_word_box: Option<(NormBox, [f32; 4])> = None;
    let mut cur_word_text = String::new();

    loop {
        match reader.read_event() {
            Ok(Event::Start(ref e)) => match e.local_name().as_ref() {
                "page" => {
                    let mut w = 0.0f32;
                    let mut h = 0.0f32;
                    for attr in e.attributes().flatten() {
                        match attr.key.local_name().as_ref() {
                            "width" => {
                                if let Ok(v) =
                                    attr.normalized_value(quick_xml::XmlVersion::Explicit1_0)
                                {
                                    w = v.parse::<f32>().unwrap_or(0.0);
                                }
                            }
                            "height" => {
                                if let Ok(v) =
                                    attr.normalized_value(quick_xml::XmlVersion::Explicit1_0)
                                {
                                    h = v.parse::<f32>().unwrap_or(0.0);
                                }
                            }
                            _ => {}
                        }
                    }
                    block_idx = 0;
                    line_idx = 0;
                    cur_page = Some(BboxLayoutPage {
                        width_pt: w,
                        height_pt: h,
                        words: Vec::new(),
                    });
                }
                "block" => {
                    block_idx += 1;
                }
                "line" => {
                    line_idx += 1;
                }
                "word" => {
                    if let Some(ref pg) = cur_page
                        && pg.width_pt > 0.0
                        && pg.height_pt > 0.0
                    {
                        let (mut xmin, mut ymin, mut xmax, mut ymax) =
                            (0.0f32, 0.0f32, 0.0f32, 0.0f32);
                        for attr in e.attributes().flatten() {
                            let val = attr
                                .normalized_value(quick_xml::XmlVersion::Explicit1_0)
                                .ok()
                                .and_then(|s| s.parse::<f32>().ok());
                            let Some(v) = val else { continue };
                            match attr.key.local_name().as_ref() {
                                "xMin" => xmin = v,
                                "yMin" => ymin = v,
                                "xMax" => xmax = v,
                                "yMax" => ymax = v,
                                _ => {}
                            }
                        }
                        // Preserve raw point coordinates even when `xMax > pg.width_pt` or
                        // `yMax > pg.height_pt` (Poppler emits unswapped `<page>` attrs on
                        // `/Rotate 90`/`270`), deferring CropBox clipping to `pdftotext_rect_to_crop_norm`.
                        if xmin.is_finite()
                            && ymin.is_finite()
                            && xmax.is_finite()
                            && ymax.is_finite()
                            && xmax > xmin
                            && ymax > ymin
                        {
                            let raw_left = (xmin / pg.width_pt).clamp(0.0, 0.9999);
                            let raw_top = (ymin / pg.height_pt).clamp(0.0, 0.9999);
                            let raw_right = (xmax / pg.width_pt).clamp(raw_left + 0.0001, 1.0);
                            let raw_bottom = (ymax / pg.height_pt).clamp(raw_top + 0.0001, 1.0);
                            cur_word_box =
                                NormBox::try_new(raw_top, raw_bottom, raw_left, raw_right)
                                    .ok()
                                    .map(|b| (b, [xmin, ymin, xmax, ymax]));
                            cur_word_text.clear();
                        } else {
                            cur_word_box = None;
                            cur_word_text.clear();
                        }
                    }
                }
                _ => {}
            },
            Ok(Event::Text(e)) if cur_word_box.is_some() => {
                cur_word_text.push_str(e.as_ref());
            }
            Ok(Event::GeneralRef(e)) if cur_word_box.is_some() => {
                if let Some(ch) = decode_xml_entity(e.as_ref()) {
                    cur_word_text.push_str(&ch);
                }
            }
            Ok(Event::End(ref e)) => match e.local_name().as_ref() {
                "word" => {
                    if let (Some((bbox, raw_pt)), Some(pg)) =
                        (cur_word_box.take(), cur_page.as_mut())
                    {
                        let text = cur_word_text.trim().to_string();
                        if !text.is_empty() {
                            pg.words.push(BboxWord {
                                text,
                                bbox,
                                raw_pt,
                                block_idx,
                                line_idx,
                            });
                        }
                    }
                    cur_word_text.clear();
                }
                "page" => {
                    if let Some(pg) = cur_page.take() {
                        pages.push(pg);
                    }
                }
                _ => {}
            },
            Ok(Event::Eof) => break,
            Err(e) => {
                return Err(AppError::InvalidPdf(format!(
                    "failed to parse pdftotext bbox-layout XML: {e}"
                )));
            }
            _ => {}
        }
    }

    Ok(pages)
}

fn decode_xml_entity(name: &str) -> Option<String> {
    match name {
        "amp" => Some("&".into()),
        "lt" => Some("<".into()),
        "gt" => Some(">".into()),
        "quot" => Some("\"".into()),
        "apos" => Some("'".into()),
        other => {
            if let Some(hex) = other
                .strip_prefix("#x")
                .or_else(|| other.strip_prefix("#X"))
            {
                let code = u32::from_str_radix(hex, 16).ok()?;
                char::from_u32(code).map(|c| c.to_string())
            } else if let Some(dec) = other.strip_prefix('#') {
                let code = dec.parse::<u32>().ok()?;
                char::from_u32(code).map(|c| c.to_string())
            } else {
                None
            }
        }
    }
}

/// Collapse faux-bold / drop-shadow duplicate spans shifted by `|dx|, |dy| <= 0.003`
/// (or overlapping `IoU >= 0.85` with identical normalized text), setting `weight_est >= 700`.
pub fn dedup_faux_bold(spans: Vec<RawTextSpan>) -> Vec<RawTextSpan> {
    let mut kept: Vec<RawTextSpan> = Vec::with_capacity(spans.len());
    // NFC text of each kept span, so the 24-span look-back compares instead of renormalizing.
    let mut kept_norms: Vec<String> = Vec::with_capacity(spans.len());
    for span in spans {
        let norm_new: String = span.text.nfc().collect();
        let mut merged = false;
        for (existing, norm) in kept.iter_mut().zip(&kept_norms).rev().take(24) {
            if *norm != norm_new {
                continue;
            }
            let dx = (existing.bbox.left - span.bbox.left).abs();
            let dy = (existing.bbox.top - span.bbox.top).abs();
            if (dx <= 0.003 && dy <= 0.003) || existing.bbox.iou(&span.bbox) >= 0.85 {
                existing.weight_est = existing.weight_est.max(700);
                merged = true;
                break;
            }
        }
        if !merged {
            kept.push(span);
            kept_norms.push(norm_new);
        }
    }
    kept
}

/// Detect landscape two-up book spreads with a clear illumination-normalized central ink
/// valley in `[0.43w, 0.57w]`. Near-square/4:3 pages (`1.20 <= w/h < 1.38`) require strict
/// gutter sharpness, substantial ink on both halves, and symmetric margins so 4:3 slides
/// never false-split.
pub fn detect_two_up_spread(img: &DynamicImage) -> Option<SpreadSplit> {
    let gray = img.to_luma8();
    let (w, h) = gray.dimensions();
    if w < 100 || h < 100 {
        return None;
    }
    let aspect = w as f32 / h as f32;
    if aspect < 1.20 {
        return None;
    }
    let strict_near_square = aspect < 1.38;

    let ink_tol = 28i32;

    let y0 = ((h as f32 * 0.06) as u32).min(h.saturating_sub(1));
    let y1 = ((h as f32 * 0.94) as u32).max(y0 + 1).min(h);
    let band_h = (y1 - y0).max(1) as f32;

    // Illumination-normalized per-column ink ratio: use each column's 85th-percentile
    // luminance as local paper baseline so dark curved spine gutter shadows (uniformly
    // dimmed top-to-bottom) score as low ink instead of repelling the split seam off-center.
    let col_ink = |x: u32| -> f32 {
        let mut hist = [0u32; 256];
        let count = y1 - y0;
        for y in y0..y1 {
            hist[gray.get_pixel(x, y)[0] as usize] += 1;
        }
        let target = ((count as f32 * 0.85) as u32).min(count.saturating_sub(1));
        let mut cum = 0u32;
        let mut local_paper = 255i32;
        for (lum, &c) in hist.iter().enumerate() {
            cum += c;
            if cum > target {
                local_paper = lum as i32;
                break;
            }
        }
        let mut ink = 0u32;
        for y in y0..y1 {
            let lum = gray.get_pixel(x, y)[0] as i32;
            if (local_paper - lum) > ink_tol {
                ink += 1;
            }
        }
        ink as f32 / band_h
    };

    // Confirm real content exists on both halves so blank scans don't false-split.
    let sample_half_ink = |x0_f: f32, x1_f: f32| -> f32 {
        let sx0 = (w as f32 * x0_f) as u32;
        let sx1 = (w as f32 * x1_f) as u32;
        let step = ((sx1.saturating_sub(sx0)) / 32).max(1);
        let mut sum = 0.0f32;
        let mut cnt = 0u32;
        let mut x = sx0;
        while x < sx1 {
            sum += col_ink(x);
            cnt += 1;
            x += step;
        }
        if cnt == 0 { 0.0 } else { sum / cnt as f32 }
    };

    let (left_ink, right_ink) = if strict_near_square {
        let li = sample_half_ink(0.08, 0.42);
        let ri = sample_half_ink(0.58, 0.92);
        if li < 0.04 || ri < 0.04 {
            return None;
        }
        // Symmetric outer margins check so asymmetric 4:3 PPT slides do not split.
        let left_margin = (0..w / 2)
            .find(|&x| col_ink(x) >= 0.01)
            .map(|x| x as f32 / w as f32)
            .unwrap_or(0.5);
        let right_margin = (0..w / 2)
            .find(|&dx| col_ink(w - 1 - dx) >= 0.01)
            .map(|dx| dx as f32 / w as f32)
            .unwrap_or(0.5);
        if (left_margin - right_margin).abs() > 0.10 {
            return None;
        }
        (li, ri)
    } else {
        let li = sample_half_ink(0.05, 0.40);
        let ri = sample_half_ink(0.60, 0.95);
        if li < 0.004 || ri < 0.004 {
            return None;
        }
        (li, ri)
    };

    let cx0 = ((w as f32 * 0.43) as u32).max(1);
    let cx1 = ((w as f32 * 0.57) as u32).min(w.saturating_sub(2));
    if cx0 >= cx1 {
        return None;
    }

    let center_vals: Vec<f32> = (cx0..=cx1).map(col_ink).collect();
    let mut best_idx = 0usize;
    let mut best_score = f32::INFINITY;
    let mid_x = (w as f32 * 0.5) - cx0 as f32;
    for i in 0..center_vals.len() {
        let lo = i.saturating_sub(1);
        let hi = (i + 1).min(center_vals.len() - 1);
        let smooth = (center_vals[lo] + center_vals[i] + center_vals[hi]) / 3.0;
        // Gentle tie-break toward exact center.
        let dist_pen = ((i as f32 - mid_x).abs() / w as f32) * 0.015;
        let score = smooth + dist_pen;
        if score < best_score {
            best_score = score;
            best_idx = i;
        }
    }

    let gutter_ink_ratio = center_vals[best_idx];
    let max_gutter = if strict_near_square { 0.015 } else { 0.06 };
    if gutter_ink_ratio >= max_gutter && (strict_near_square || gutter_ink_ratio > 0.06) {
        return None;
    }

    let split_x_norm = (cx0 as usize + best_idx) as f32 / w as f32;
    let valley_contrast =
        (1.0 - gutter_ink_ratio / (left_ink.min(right_ink).max(0.01))).clamp(0.0, 1.0);
    let aspect_bonus = ((aspect - 1.18) / 0.4).clamp(0.0, 1.0) * 0.25;
    let confidence = (0.55 + valley_contrast * 0.20 + aspect_bonus).clamp(0.0, 0.99);

    Some(SpreadSplit {
        split_x_norm,
        gutter_ink_ratio,
        confidence,
    })
}

/// Extract words with `pdftotext -bbox-layout`, degrading to plain `pdftotext` and then to an empty
/// text layer. The flag reports whether the plain fallback was used. Only hard subprocess limits
/// (timeout, output cap) are errors.
fn extract_text_layer(pdf_path: &Path) -> Result<(Vec<BboxLayoutPage>, bool), AppError> {
    match run_pdftotext_bbox_layout(pdf_path) {
        Ok(pages) if !pages.is_empty() => Ok((pages, false)),
        Err(err) if is_subprocess_hard_limit_error(&err) => Err(err),
        bbox_outcome => {
            if let Err(ref err) = bbox_outcome
                && is_subprocess_resource_limit_error(err)
            {
                tracing::warn!(
                    path = %pdf_path.display(),
                    error = %err,
                    "optional pdftotext -bbox-layout terminated by signal/resource limit; falling back to plain pdftotext"
                );
            }
            match run_pdftotext_plain_fallback(pdf_path) {
                Ok(pages) => Ok((pages, true)),
                Err(err) if is_subprocess_hard_limit_error(&err) => Err(err),
                Err(err) => {
                    if is_subprocess_resource_limit_error(&err) {
                        tracing::warn!(
                            path = %pdf_path.display(),
                            error = %err,
                            "optional pdftotext plain fallback terminated by signal/resource limit; continuing with empty text layer"
                        );
                    }
                    Ok((Vec::new(), true))
                }
            }
        }
    }
}

struct PdfInfoMeta {
    title: Option<String>,
    author: Option<String>,
    subject: Option<String>,
    page_count: u32,
}

fn run_pdfinfo(pdf_path: &Path) -> Result<Option<PdfInfoMeta>, AppError> {
    let mut cmd = Command::new("pdfinfo");
    cmd.arg("-isodates").arg(pdf_path);
    let out = match run_command_with_timeout(
        &mut cmd,
        pdfinfo_timeout(),
        MAX_SUBPROCESS_STDOUT_BYTES,
        "pdfinfo",
    ) {
        Ok(o) => o,
        Err(err) if is_subprocess_limit_error(&err) => return Err(err),
        Err(_) => return Ok(None),
    };
    if !out.status.success() {
        return Ok(None);
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let mut meta = PdfInfoMeta {
        title: None,
        author: None,
        subject: None,
        page_count: 0,
    };
    for line in text.lines() {
        let Some((k, v)) = line.split_once(':') else {
            continue;
        };
        let val = v.trim();
        if val.is_empty() {
            continue;
        }
        match k.trim() {
            "Title" => meta.title = Some(val.to_string()),
            "Author" => meta.author = Some(val.to_string()),
            "Subject" => meta.subject = Some(val.to_string()),
            "Pages" => meta.page_count = val.parse::<u32>().unwrap_or(0),
            _ => {}
        }
    }
    Ok(Some(meta))
}

fn run_pdftotext_bbox_layout(pdf_path: &Path) -> Result<Vec<BboxLayoutPage>, AppError> {
    let mut cmd = Command::new("pdftotext");
    cmd.args(["-bbox-layout", "-enc", "UTF-8"])
        .arg(pdf_path)
        .arg("-");
    let out = run_command_with_timeout(
        &mut cmd,
        pdftotext_timeout(),
        MAX_SUBPROCESS_STDOUT_BYTES,
        "pdftotext",
    )?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        debug!("pdftotext -bbox-layout failed: {}", stderr.trim());
        return Err(AppError::InvalidPdf(format!(
            "pdftotext failed: {}",
            stderr.trim()
        )));
    }
    let xml = String::from_utf8_lossy(&out.stdout);
    parse_bbox_layout_xml(&xml)
}

fn run_pdftotext_plain_fallback(pdf_path: &Path) -> Result<Vec<BboxLayoutPage>, AppError> {
    let mut cmd = Command::new("pdftotext");
    cmd.args(["-enc", "UTF-8"]).arg(pdf_path).arg("-");
    let out = run_command_with_timeout(
        &mut cmd,
        pdftotext_timeout(),
        MAX_SUBPROCESS_STDOUT_BYTES,
        "pdftotext fallback",
    )?;
    if !out.status.success() {
        return Ok(Vec::new());
    }
    let raw = String::from_utf8_lossy(&out.stdout);
    let mut pages = Vec::new();
    for (p_idx, page_txt) in raw.split('\x0c').enumerate() {
        if page_txt.is_empty() && p_idx > 0 {
            continue;
        }
        let mut words = Vec::new();
        let lines: Vec<&str> = page_txt.lines().collect();
        let total_lines = lines.len().max(1) as f32;
        for (l_idx, line) in lines.iter().enumerate() {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            let top = (0.06 + (l_idx as f32 / total_lines) * 0.86).clamp(0.0, 0.98);
            let bottom = (top + (0.86 / total_lines).min(0.03)).clamp(top + 0.004, 1.0);
            let tokens: Vec<&str> = trimmed.split_whitespace().collect();
            let n_tok = tokens.len().max(1) as f32;
            for (t_idx, tok) in tokens.into_iter().enumerate() {
                let left = (0.08 + (t_idx as f32 / n_tok) * 0.84).clamp(0.0, 0.98);
                let right = (left + (0.80 / n_tok)).clamp(left + 0.005, 0.99);
                if let Ok(bbox) = NormBox::try_new(top, bottom, left, right) {
                    words.push(BboxWord {
                        text: tok.to_string(),
                        bbox,
                        raw_pt: [left * 595.0, top * 842.0, right * 595.0, bottom * 842.0],
                        block_idx: l_idx,
                        line_idx: l_idx,
                    });
                }
            }
        }
        pages.push(BboxLayoutPage {
            width_pt: 595.0,
            height_pt: 842.0,
            words,
        });
    }
    Ok(pages)
}

fn run_pdfimages_list(pdf_path: &Path) -> HashMap<u32, Vec<(u32, u32)>> {
    let mut out_map: HashMap<u32, Vec<(u32, u32)>> = HashMap::new();
    let mut cmd = Command::new("pdfimages");
    cmd.arg("-list").arg(pdf_path);
    let out = match run_command_with_timeout(
        &mut cmd,
        pdfinfo_timeout(),
        MAX_SUBPROCESS_STDOUT_BYTES,
        "pdfimages",
    ) {
        Ok(o) => o,
        Err(err) => {
            if is_subprocess_limit_error(&err) {
                tracing::warn!(
                    path = %pdf_path.display(),
                    error = %err,
                    "optional pdfimages subprocess terminated by signal/limit; skipping fallback image hints"
                );
            }
            return out_map;
        }
    };
    if !out.status.success() {
        return out_map;
    }
    let text = String::from_utf8_lossy(&out.stdout);
    for line in text.lines().skip(2) {
        let cols: Vec<&str> = line.split_whitespace().collect();
        if cols.len() < 5 {
            continue;
        }
        let Ok(page) = cols[0].parse::<u32>() else {
            continue;
        };
        let kind = cols[2];
        if kind != "image" {
            continue;
        }
        let Ok(w) = cols[3].parse::<u32>() else {
            continue;
        };
        let Ok(h) = cols[4].parse::<u32>() else {
            continue;
        };
        // Ignore tiny 1-pixel or decorative bullet/icon images.
        if w >= 48 && h >= 48 {
            out_map.entry(page).or_default().push((w, h));
        }
    }
    out_map
}

fn merge_lopdf_metadata(doc: &Document, metadata: &mut PdfMetadata) {
    if let Ok(info_id) = doc.trailer.get(b"Info").and_then(Object::as_reference)
        && let Ok(dict) = doc.get_dictionary(info_id)
    {
        if metadata.title.is_none() {
            metadata.title = decode_pdf_string_field(dict, b"Title");
        }
        if metadata.author.is_none() {
            metadata.author = decode_pdf_string_field(dict, b"Author");
        }
        if metadata.subject.is_none() {
            metadata.subject = decode_pdf_string_field(dict, b"Subject");
        }
    }
    if let Ok(catalog) = doc.catalog() {
        metadata.language = decode_pdf_string_field(catalog, b"Lang");
    }
    if let Ok(toc) = doc.get_toc() {
        metadata.outline = toc
            .toc
            .into_iter()
            .filter_map(|item| {
                let title = item.title.trim().to_string();
                if title.is_empty() {
                    return None;
                }
                Some(PdfOutlineItem {
                    title,
                    level: item.level.min(255) as u8,
                    page_num: item.page.max(1) as u32,
                })
            })
            .collect();
    }
}

fn decode_pdf_string_field(dict: &Dictionary, key: &[u8]) -> Option<String> {
    let bytes = dict.get(key).ok()?.as_str().ok()?;
    let decoded = if bytes.starts_with(&[0xFE, 0xFF]) {
        let u16s: Vec<u16> = bytes[2..]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| u16::from_be_bytes([c[0], c[1]]))
            .collect();
        String::from_utf16_lossy(&u16s)
    } else if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
        String::from_utf8_lossy(&bytes[3..]).into_owned()
    } else {
        match std::str::from_utf8(bytes) {
            Ok(s) => s.to_string(),
            Err(_) => bytes.iter().map(|&b| b as char).collect(),
        }
    };
    let trimmed = decoded.trim().to_string();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed)
    }
}

fn extract_page_geom(doc: &Document, page_id: ObjectId) -> Option<PageGeom> {
    let mb = find_inherited_rect(doc, page_id, b"MediaBox")?;
    let cb = find_inherited_rect(doc, page_id, b"CropBox");
    let visible = match cb {
        Some(c) => {
            let x0 = c[0].max(mb[0]);
            let y0 = c[1].max(mb[1]);
            let x1 = c[2].min(mb[2]);
            let y1 = c[3].min(mb[3]);
            if x1 > x0 && y1 > y0 {
                [x0, y0, x1, y1]
            } else {
                mb
            }
        }
        None => mb,
    };
    let rot = find_inherited_int(doc, page_id, b"Rotate")
        .unwrap_or(0)
        .rem_euclid(360) as u16;
    let rot_norm = match rot {
        90 | 180 | 270 => rot,
        _ => 0,
    };
    let mut w = (visible[2] - visible[0]).abs().max(1.0);
    let mut h = (visible[3] - visible[1]).abs().max(1.0);
    if rot_norm == 90 || rot_norm == 270 {
        std::mem::swap(&mut w, &mut h);
    }
    let cropbox_clips_mediabox = (visible[0] - mb[0]) > 1.0
        || (visible[1] - mb[1]) > 1.0
        || (mb[2] - visible[2]) > 1.0
        || (mb[3] - visible[3]) > 1.0;
    Some(PageGeom {
        media_box: mb,
        visible_box: visible,
        rotation_deg: rot_norm,
        width_pt: w,
        height_pt: h,
        cropbox_clips_mediabox,
    })
}

fn find_inherited_rect(doc: &Document, start_id: ObjectId, key: &[u8]) -> Option<[f32; 4]> {
    let mut cur = Some(start_id);
    for _ in 0..MAX_PARENT_DEPTH {
        let id = cur?;
        let dict = doc.get_dictionary(id).ok()?;
        if let Ok(obj) = dict.get(key)
            && let Some(rect) = obj_to_rect(doc, obj)
        {
            return Some(rect);
        }
        cur = dict.get(b"Parent").and_then(Object::as_reference).ok();
    }
    None
}

fn find_inherited_int(doc: &Document, start_id: ObjectId, key: &[u8]) -> Option<i64> {
    let mut cur = Some(start_id);
    for _ in 0..MAX_PARENT_DEPTH {
        let id = cur?;
        let dict = doc.get_dictionary(id).ok()?;
        if let Ok(v) = dict.get(key).and_then(Object::as_i64) {
            return Some(v);
        }
        cur = dict.get(b"Parent").and_then(Object::as_reference).ok();
    }
    None
}

fn obj_to_rect(doc: &Document, obj: &Object) -> Option<[f32; 4]> {
    let arr = match obj {
        Object::Array(a) => a,
        Object::Reference(id) => doc.get_object(*id).ok()?.as_array().ok()?,
        _ => return None,
    };
    if arr.len() < 4 {
        return None;
    }
    let vals: Option<Vec<f32>> = arr.iter().take(4).map(obj_as_f32).collect();
    let v = vals?;
    Some([
        v[0].min(v[2]),
        v[1].min(v[3]),
        v[0].max(v[2]),
        v[1].max(v[3]),
    ])
}

fn obj_as_f32(obj: &Object) -> Option<f32> {
    match obj {
        Object::Real(r) => Some(*r as f32),
        Object::Integer(i) => Some(*i as f32),
        _ => None,
    }
}

fn extract_page_fonts(
    doc: &Document,
    page_id: ObjectId,
    font_interner: &mut FontKeyInterner,
) -> HashMap<u32, FontMeta> {
    let mut map = HashMap::new();
    let Ok(fonts) = doc.get_page_fonts(page_id) else {
        return map;
    };
    for (key, dict) in fonts {
        let key_id = font_interner.intern(&key);
        map.insert(key_id, build_font_meta(doc, &key, dict));
    }
    map
}

fn extract_fonts_from_resources(
    doc: &Document,
    resources: &Dictionary,
    font_interner: &mut FontKeyInterner,
) -> HashMap<u32, FontMeta> {
    let mut map = HashMap::new();
    let Some(font_dict) = resources.get(b"Font").ok().and_then(|o| match o {
        Object::Reference(id) => doc.get_dictionary(*id).ok(),
        Object::Dictionary(d) => Some(d),
        _ => None,
    }) else {
        return map;
    };
    for (key, val) in font_dict.iter() {
        let dict = match val {
            Object::Reference(id) => doc.get_dictionary(*id).ok(),
            Object::Dictionary(d) => Some(d),
            _ => None,
        };
        if let Some(d) = dict {
            let key_id = font_interner.intern(key);
            map.insert(key_id, build_font_meta(doc, key, d));
        }
    }
    map
}

fn font_encoding_has_differences(doc: &Document, dict: &Dictionary) -> bool {
    let enc_dict = dict.get(b"Encoding").ok().and_then(|o| match o {
        Object::Reference(id) => doc.get_dictionary(*id).ok(),
        Object::Dictionary(d) => Some(d),
        _ => None,
    });
    enc_dict.is_some_and(|d| d.has(b"Differences"))
}

fn build_font_meta(doc: &Document, key: &[u8], dict: &Dictionary) -> FontMeta {
    let subtype = dict
        .get(b"Subtype")
        .and_then(Object::as_name)
        .map(|n| n.to_vec())
        .unwrap_or_default();
    let is_type0 = subtype == b"Type0";
    let is_type3 = subtype == b"Type3";
    let base_raw = dict
        .get(b"BaseFont")
        .and_then(Object::as_name)
        .map(|n| String::from_utf8_lossy(n).into_owned())
        .unwrap_or_else(|_| {
            if is_type3 {
                let bounded = &key[..key.len().min(MAX_FONT_KEY_BYTES)];
                format!("Type3_{}", String::from_utf8_lossy(bounded))
            } else {
                "unknown".into()
            }
        });
    let name = strip_subset_prefix(&base_raw).to_string();
    let has_tounicode = dict.has(b"ToUnicode");
    let has_custom_differences = font_encoding_has_differences(doc, dict);
    let encoding_identity = dict
        .get(b"Encoding")
        .and_then(Object::as_name)
        .is_ok_and(|e| e == b"Identity-H" || e == b"Identity-V");
    let has_std_encoding = dict
        .get(b"Encoding")
        .and_then(Object::as_name)
        .is_ok_and(|e| {
            e == b"WinAnsiEncoding" || e == b"MacRomanEncoding" || e == b"StandardEncoding"
        });
    let missing_tounicode = (is_type0 && encoding_identity && !has_tounicode)
        || (is_type3 && !has_tounicode)
        || (has_custom_differences && !has_tounicode)
        || (!is_type0 && !has_tounicode && !has_std_encoding && dict.has(b"Encoding"));

    let (is_embedded, stem_v, flags) = extract_font_descriptor_hints(doc, dict, is_type0);
    let lower = name.to_ascii_lowercase();
    let is_bold = lower.contains("bold")
        || lower.contains("heavy")
        || lower.contains("black")
        || lower.contains("semibold")
        || lower.contains("-w6")
        || lower.contains("-w7")
        || lower.contains("-w8")
        || stem_v.is_some_and(|v| v >= 110.0);
    let is_italic = lower.contains("italic")
        || lower.contains("oblique")
        || lower.contains("slant")
        || (flags & 0x40) != 0;
    let is_mono = lower.contains("mono")
        || lower.contains("courier")
        || lower.contains("consolas")
        || lower.contains("menlo")
        || lower.contains("monaco")
        || lower.contains("d2coding")
        || lower.contains("inconsolata")
        || (flags & 0x01) != 0;

    FontMeta {
        name,
        weight_est: if is_bold { 700 } else { 400 },
        is_italic,
        is_mono,
        is_type3,
        has_tounicode,
        has_custom_differences,
        missing_tounicode,
        is_embedded,
    }
}

fn strip_subset_prefix(name: &str) -> &str {
    if name.len() > 7
        && name.as_bytes()[6] == b'+'
        && name.as_bytes()[..6].iter().all(|b| b.is_ascii_uppercase())
    {
        &name[7..]
    } else {
        name
    }
}

fn extract_font_descriptor_hints(
    doc: &Document,
    font_dict: &Dictionary,
    is_type0: bool,
) -> (bool, Option<f32>, i64) {
    let target_dict = if is_type0 {
        font_dict
            .get(b"DescendantFonts")
            .ok()
            .and_then(|o| match o {
                Object::Array(a) => a.first(),
                Object::Reference(id) => doc
                    .get_object(*id)
                    .ok()
                    .and_then(|x| x.as_array().ok())
                    .and_then(|a| a.first()),
                _ => None,
            })
            .and_then(|o| match o {
                Object::Reference(id) => doc.get_dictionary(*id).ok(),
                Object::Dictionary(d) => Some(d),
                _ => None,
            })
    } else {
        Some(font_dict)
    };
    let Some(fd_owner) = target_dict else {
        return (false, None, 0);
    };
    let desc = fd_owner.get(b"FontDescriptor").ok().and_then(|o| match o {
        Object::Reference(id) => doc.get_dictionary(*id).ok(),
        Object::Dictionary(d) => Some(d),
        _ => None,
    });
    let Some(d) = desc else {
        return (false, None, 0);
    };
    let embedded = d.has(b"FontFile") || d.has(b"FontFile2") || d.has(b"FontFile3");
    let stem_v = d.get(b"StemV").ok().and_then(obj_as_f32);
    let flags = d.get(b"Flags").and_then(Object::as_i64).unwrap_or(0);
    (embedded, stem_v, flags)
}

#[allow(clippy::too_many_arguments)]
fn walk_page_content(
    doc: &Document,
    page_id: ObjectId,
    geom: &PageGeom,
    font_map: &mut HashMap<u32, FontMeta>,
    font_interner: &mut FontKeyInterner,
    visited_forms: &mut HashSet<ObjectId>,
    depth: usize,
    init_state: GraphicsState,
    z_counter: &mut usize,
    remaining_doc_bytes: &mut usize,
    walk_stats: &mut ContentWalkStats,
    text_entries: &mut Vec<StreamTextEntry>,
    filled_rects: &mut Vec<FilledRect>,
    painted_images: &mut Vec<PaintedImage>,
    images: &mut Vec<ImageObjectHint>,
    raw_vec_boxes: &mut Vec<(NormBox, u32, bool)>,
    total_text_ops: &mut usize,
    tr3_text_ops: &mut usize,
    missing_tu_ops: &mut usize,
    type3_text_ops: &mut usize,
    vector_op_count: &mut u32,
) {
    let limit = MAX_CONTENT_DECOMPRESS_BYTES.min(*remaining_doc_bytes);
    if limit == 0 {
        return;
    }
    let raw_bytes = match doc.get_page_content_with_limit(page_id, limit) {
        Ok(b) => b,
        Err(_) => return,
    };
    *remaining_doc_bytes = remaining_doc_bytes.saturating_sub(raw_bytes.len());
    let resources = doc
        .get_page_resources(page_id)
        .ok()
        .and_then(|(direct, ids)| {
            direct.or_else(|| ids.first().and_then(|id| doc.get_dictionary(*id).ok()))
        });
    walk_content_bytes(
        doc,
        &raw_bytes,
        resources,
        geom,
        font_map,
        font_interner,
        visited_forms,
        depth,
        init_state,
        z_counter,
        remaining_doc_bytes,
        walk_stats,
        text_entries,
        filled_rects,
        painted_images,
        images,
        raw_vec_boxes,
        total_text_ops,
        tr3_text_ops,
        missing_tu_ops,
        type3_text_ops,
        vector_op_count,
    );
}

#[allow(clippy::too_many_arguments)]
fn walk_content_bytes(
    doc: &Document,
    raw_bytes: &[u8],
    resources: Option<&Dictionary>,
    geom: &PageGeom,
    font_map: &mut HashMap<u32, FontMeta>,
    font_interner: &mut FontKeyInterner,
    visited_forms: &mut HashSet<ObjectId>,
    depth: usize,
    init_state: GraphicsState,
    z_counter: &mut usize,
    remaining_doc_bytes: &mut usize,
    walk_stats: &mut ContentWalkStats,
    text_entries: &mut Vec<StreamTextEntry>,
    filled_rects: &mut Vec<FilledRect>,
    painted_images: &mut Vec<PaintedImage>,
    images: &mut Vec<ImageObjectHint>,
    raw_vec_boxes: &mut Vec<(NormBox, u32, bool)>,
    total_text_ops: &mut usize,
    tr3_text_ops: &mut usize,
    missing_tu_ops: &mut usize,
    type3_text_ops: &mut usize,
    vector_op_count: &mut u32,
) {
    if depth > MAX_FORM_DEPTH || walk_stats.ops_processed >= MAX_OPS_PER_PAGE {
        return;
    }

    let mut stack: Vec<GraphicsState> = Vec::new();
    let mut overflow_depth = 0usize;
    let mut gs = init_state;
    let mut text_mat = [1.0f32, 0.0, 0.0, 1.0, 0.0, 0.0];
    let mut line_mat = [1.0f32, 0.0, 0.0, 1.0, 0.0, 0.0];
    let mut leading = 0.0f32;
    let mut cur_path_bbox: Option<[f32; 4]> = None;
    let mut cur_path_ops = 0u32;
    let mut cur_path_has_rect = false;
    let mut pending_clip = false;

    for op_res in Content::decode_iter(raw_bytes) {
        let Ok(op) = op_res else {
            break;
        };
        if walk_stats.ops_processed >= MAX_OPS_PER_PAGE {
            walk_stats.truncated_ops = true;
            tracing::warn!(
                max_ops = MAX_OPS_PER_PAGE,
                "PDF content stream exceeded MAX_OPS_PER_PAGE; truncating inspection"
            );
            break;
        }
        walk_stats.ops_processed += 1;

        match op.operator.as_str() {
            "q" => {
                if stack.len() < MAX_GSTATE_DEPTH {
                    stack.push(gs);
                    if stack.len() > walk_stats.peak_gstate_depth {
                        walk_stats.peak_gstate_depth = stack.len();
                    }
                } else {
                    overflow_depth = overflow_depth.saturating_add(1);
                }
            }
            "Q" => {
                if overflow_depth > 0 {
                    overflow_depth -= 1;
                } else if let Some(prev) = stack.pop() {
                    gs = prev;
                }
            }
            "cm" if op.operands.len() >= 6 => {
                if let Some(m) = operands_to_mat(&op.operands) {
                    gs.ctm = mat_mul(m, gs.ctm);
                }
            }
            "gs" if !op.operands.is_empty() => {
                if let (Some(res), Ok(name)) = (resources, op.operands[0].as_name())
                    && let Some(alpha) = lookup_extgstate_ca(doc, res, name)
                {
                    gs.fill_alpha = alpha;
                }
            }
            "g" if !op.operands.is_empty() => {
                if let Some(v) = obj_as_f32(&op.operands[0]) {
                    gs.fill_lum = v.clamp(0.0, 1.0);
                }
            }
            "rg" if op.operands.len() >= 3 => {
                if let (Some(r), Some(g), Some(b)) = (
                    obj_as_f32(&op.operands[0]),
                    obj_as_f32(&op.operands[1]),
                    obj_as_f32(&op.operands[2]),
                ) {
                    gs.fill_lum = (0.299 * r + 0.587 * g + 0.114 * b).clamp(0.0, 1.0);
                }
            }
            "k" if op.operands.len() >= 4 => {
                if let (Some(c), Some(m), Some(y), Some(k)) = (
                    obj_as_f32(&op.operands[0]),
                    obj_as_f32(&op.operands[1]),
                    obj_as_f32(&op.operands[2]),
                    obj_as_f32(&op.operands[3]),
                ) {
                    let r = (1.0 - c) * (1.0 - k);
                    let g = (1.0 - m) * (1.0 - k);
                    let b = (1.0 - y) * (1.0 - k);
                    gs.fill_lum = (0.299 * r + 0.587 * g + 0.114 * b).clamp(0.0, 1.0);
                }
            }
            "BT" => {
                text_mat = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];
                line_mat = text_mat;
            }
            "Tf" if op.operands.len() >= 2 => {
                if let Ok(name) = op.operands[0].as_name() {
                    gs.font_key = font_interner.intern(name);
                }
                if let Some(sz) = obj_as_f32(&op.operands[1]) {
                    gs.font_size = sz.abs().max(1.0);
                }
            }
            "Tr" if !op.operands.is_empty() => {
                if let Ok(mode) = op.operands[0].as_i64() {
                    gs.tr_mode = mode.clamp(0, 7) as u8;
                }
            }
            "TL" if !op.operands.is_empty() => {
                if let Some(v) = obj_as_f32(&op.operands[0]) {
                    leading = v;
                }
            }
            "Tm" if op.operands.len() >= 6 => {
                if let Some(m) = operands_to_mat(&op.operands) {
                    text_mat = m;
                    line_mat = m;
                }
            }
            "Td" if op.operands.len() >= 2 => {
                if let (Some(tx), Some(ty)) =
                    (obj_as_f32(&op.operands[0]), obj_as_f32(&op.operands[1]))
                {
                    line_mat = mat_mul([1.0, 0.0, 0.0, 1.0, tx, ty], line_mat);
                    text_mat = line_mat;
                }
            }
            "TD" if op.operands.len() >= 2 => {
                if let (Some(tx), Some(ty)) =
                    (obj_as_f32(&op.operands[0]), obj_as_f32(&op.operands[1]))
                {
                    leading = -ty;
                    line_mat = mat_mul([1.0, 0.0, 0.0, 1.0, tx, ty], line_mat);
                    text_mat = line_mat;
                }
            }
            "T*" => {
                line_mat = mat_mul([1.0, 0.0, 0.0, 1.0, 0.0, -leading], line_mat);
                text_mat = line_mat;
            }
            "Tj" | "TJ" | "'" | "\"" => {
                if op.operator == "'" || op.operator == "\"" {
                    line_mat = mat_mul([1.0, 0.0, 0.0, 1.0, 0.0, -leading], line_mat);
                    text_mat = line_mat;
                }
                *total_text_ops += 1;
                if gs.tr_mode == 3 {
                    *tr3_text_ops += 1;
                }
                if font_map
                    .get(&gs.font_key)
                    .is_some_and(|f| f.missing_tounicode)
                {
                    *missing_tu_ops += 1;
                }
                if font_map.get(&gs.font_key).is_some_and(|f| f.is_type3) {
                    *type3_text_ops += 1;
                }
                *z_counter += 1;
                let combined = mat_mul(text_mat, gs.ctm);
                let eff_sz = (gs.font_size
                    * (combined[0] * combined[0] + combined[1] * combined[1]).sqrt())
                .abs()
                .clamp(1.0, 300.0);
                let angle_deg = combined[1].atan2(combined[0]).to_degrees();
                let glyph_units = estimate_text_op_glyph_units(&op.operands);
                let raw_w = (gs.font_size * (glyph_units.max(1.0) * 0.58)).max(gs.font_size * 2.0);
                let rect =
                    transform_rect([0.0, -gs.font_size * 0.25, raw_w, gs.font_size], combined);
                let is_clipped = gs.clip_degenerate
                    || gs
                        .clip_box
                        .is_some_and(|cb| !rect_overlaps_meaningfully(rect, cb));
                if let Some(bbox) = geom.pdf_rect_to_norm(rect) {
                    let text_hint = extract_text_op_hint(&op.operands);
                    text_entries.push(StreamTextEntry {
                        bbox,
                        font_key: gs.font_key,
                        size_pt: eff_sz,
                        tr_mode: gs.tr_mode,
                        fill_alpha: gs.fill_alpha,
                        fill_lum: gs.fill_lum,
                        angle_deg,
                        z_index: *z_counter,
                        is_clipped,
                        text_hint,
                    });
                }
            }
            "m" | "l" if op.operands.len() >= 2 => {
                if let (Some(x), Some(y)) =
                    (obj_as_f32(&op.operands[0]), obj_as_f32(&op.operands[1]))
                {
                    let (px, py) = apply_ctm(x, y, gs.ctm);
                    expand_rect(&mut cur_path_bbox, px, py);
                    cur_path_ops += 1;
                }
            }
            "c" | "v" | "y" if op.operands.len() >= 4 => {
                let mut i = 0;
                while i + 1 < op.operands.len() {
                    if let (Some(x), Some(y)) =
                        (obj_as_f32(&op.operands[i]), obj_as_f32(&op.operands[i + 1]))
                    {
                        let (px, py) = apply_ctm(x, y, gs.ctm);
                        expand_rect(&mut cur_path_bbox, px, py);
                    }
                    i += 2;
                }
                cur_path_ops += 1;
            }
            "re" if op.operands.len() >= 4 => {
                if let (Some(x), Some(y), Some(w), Some(h)) = (
                    obj_as_f32(&op.operands[0]),
                    obj_as_f32(&op.operands[1]),
                    obj_as_f32(&op.operands[2]),
                    obj_as_f32(&op.operands[3]),
                ) {
                    let rect = transform_rect([x, y, x + w, y + h], gs.ctm);
                    expand_rect(&mut cur_path_bbox, rect[0], rect[1]);
                    expand_rect(&mut cur_path_bbox, rect[2], rect[3]);
                    cur_path_ops += 1;
                    cur_path_has_rect = true;
                }
            }
            "W" | "W*" => {
                pending_clip = true;
            }
            "n" => {
                if pending_clip {
                    apply_pending_clip(&mut gs, cur_path_bbox);
                }
                cur_path_bbox = None;
                cur_path_ops = 0;
                cur_path_has_rect = false;
                pending_clip = false;
            }
            "S" | "s" | "f" | "F" | "f*" | "B" | "B*" | "b" | "b*" => {
                *z_counter += 1;
                *vector_op_count += cur_path_ops.max(1);
                let is_fill = matches!(
                    op.operator.as_str(),
                    "f" | "F" | "f*" | "B" | "B*" | "b" | "b*"
                );
                if let Some(pb) = cur_path_bbox {
                    let clipped = if gs.clip_degenerate {
                        None
                    } else {
                        match gs.clip_box {
                            Some(cb) => intersect_rect_checked(pb, cb),
                            None => Some(pb),
                        }
                    };
                    if let Some(clipped) = clipped
                        && let Some(norm) = geom.pdf_rect_to_norm(clipped)
                    {
                        if is_fill && cur_path_has_rect {
                            filled_rects.push(FilledRect {
                                bbox: norm,
                                alpha: gs.fill_alpha,
                                lum: gs.fill_lum,
                                z_index: *z_counter,
                            });
                        }
                        if norm.area() >= 0.002 && norm.area() < 0.92 {
                            raw_vec_boxes.push((norm, cur_path_ops.max(1), cur_path_has_rect));
                        }
                    }
                    if pending_clip {
                        apply_pending_clip(&mut gs, Some(pb));
                    }
                } else if pending_clip {
                    apply_pending_clip(&mut gs, None);
                }
                cur_path_bbox = None;
                cur_path_ops = 0;
                cur_path_has_rect = false;
                pending_clip = false;
            }
            "Do" if !op.operands.is_empty() => {
                *z_counter += 1;
                if let (Some(res), Ok(name)) = (resources, op.operands[0].as_name())
                    && let Some((obj_id, xobj)) = lookup_xobject(doc, res, name)
                {
                    let subtype = xobj
                        .dict
                        .get(b"Subtype")
                        .and_then(Object::as_name)
                        .unwrap_or_default();
                    if subtype == b"Image" {
                        let raw_rect = transform_rect([0.0, 0.0, 1.0, 1.0], gs.ctm);
                        let clipped = if gs.clip_degenerate {
                            None
                        } else {
                            match gs.clip_box {
                                Some(cb) => intersect_rect_checked(raw_rect, cb),
                                None => Some(raw_rect),
                            }
                        };
                        if let Some(clipped) = clipped
                            && let Some(norm) = geom.pdf_rect_to_norm(clipped)
                            && norm.width() >= 0.005
                            && norm.height() >= 0.005
                        {
                            let pw = xobj
                                .dict
                                .get(b"Width")
                                .and_then(Object::as_i64)
                                .unwrap_or(0) as u32;
                            let ph = xobj
                                .dict
                                .get(b"Height")
                                .and_then(Object::as_i64)
                                .unwrap_or(0) as u32;
                            let has_alpha = xobj.dict.has(b"SMask") || xobj.dict.has(b"Mask");
                            painted_images.push(PaintedImage {
                                bbox: norm,
                                has_alpha,
                                z_index: *z_counter,
                            });
                            images.push(ImageObjectHint {
                                id: format!("img_{}", images.len() + 1),
                                bbox: norm,
                                pixel_width: pw,
                                pixel_height: ph,
                                has_alpha,
                            });
                        }
                    } else if subtype == b"Form" && visited_forms.insert(obj_id) {
                        let form_limit = MAX_FORM_DECOMPRESS_BYTES.min(*remaining_doc_bytes);
                        if form_limit == 0 {
                            visited_forms.remove(&obj_id);
                            continue;
                        }
                        let form_bytes = match xobj.decompressed_content_with_limit(form_limit) {
                            Ok(b) => b,
                            Err(_) if xobj.content.len() <= form_limit => xobj.content.clone(),
                            Err(_) => {
                                visited_forms.remove(&obj_id);
                                continue;
                            }
                        };
                        *remaining_doc_bytes = remaining_doc_bytes.saturating_sub(form_bytes.len());
                        let mut next_gs = gs;
                        if let Ok(m_obj) = xobj.dict.get(b"Matrix")
                            && let Some(arr) = m_obj.as_array().ok()
                            && let Some(m) = operands_to_mat(arr)
                        {
                            next_gs.ctm = mat_mul(m, next_gs.ctm);
                        }
                        let form_res = xobj
                            .dict
                            .get(b"Resources")
                            .ok()
                            .and_then(|o| match o {
                                Object::Reference(id) => doc.get_dictionary(*id).ok(),
                                Object::Dictionary(d) => Some(d),
                                _ => None,
                            })
                            .or(resources);
                        if let Some(fres) = form_res {
                            let form_fonts = extract_fonts_from_resources(doc, fres, font_interner);
                            for (fk, fm) in form_fonts {
                                font_map.entry(fk).or_insert(fm);
                            }
                        }
                        walk_content_bytes(
                            doc,
                            &form_bytes,
                            form_res,
                            geom,
                            font_map,
                            font_interner,
                            visited_forms,
                            depth + 1,
                            next_gs,
                            z_counter,
                            remaining_doc_bytes,
                            walk_stats,
                            text_entries,
                            filled_rects,
                            painted_images,
                            images,
                            raw_vec_boxes,
                            total_text_ops,
                            tr3_text_ops,
                            missing_tu_ops,
                            type3_text_ops,
                            vector_op_count,
                        );
                        visited_forms.remove(&obj_id);
                    }
                }
            }
            _ => {}
        }
    }
}

fn lookup_extgstate_ca(doc: &Document, res: &Dictionary, name: &[u8]) -> Option<f32> {
    let gs_dict = res.get(b"ExtGState").ok().and_then(|o| match o {
        Object::Reference(id) => doc.get_dictionary(*id).ok(),
        Object::Dictionary(d) => Some(d),
        _ => None,
    })?;
    let entry = gs_dict.get(name).ok().and_then(|o| match o {
        Object::Reference(id) => doc.get_dictionary(*id).ok(),
        Object::Dictionary(d) => Some(d),
        _ => None,
    })?;
    entry
        .get(b"ca")
        .ok()
        .and_then(obj_as_f32)
        .map(|v| v.clamp(0.0, 1.0))
}

fn lookup_xobject<'a>(
    doc: &'a Document,
    res: &'a Dictionary,
    name: &[u8],
) -> Option<(ObjectId, &'a lopdf::Stream)> {
    let xobjs = res.get(b"XObject").ok().and_then(|o| match o {
        Object::Reference(id) => doc.get_dictionary(*id).ok(),
        Object::Dictionary(d) => Some(d),
        _ => None,
    })?;
    let id = xobjs.get(name).and_then(Object::as_reference).ok()?;
    let stream = doc.get_object(id).ok()?.as_stream().ok()?;
    Some((id, stream))
}

fn estimate_text_op_glyph_units(operands: &[Object]) -> f32 {
    let mut bytes = 0usize;
    for op in operands {
        match op {
            Object::String(s, _) => bytes += s.len(),
            Object::Array(arr) => {
                for item in arr {
                    if let Object::String(s, _) = item {
                        bytes += s.len();
                    }
                }
            }
            _ => {}
        }
    }
    bytes as f32
}

fn operands_to_mat(ops: &[Object]) -> Option<[f32; 6]> {
    if ops.len() < 6 {
        return None;
    }
    Some([
        obj_as_f32(&ops[0])?,
        obj_as_f32(&ops[1])?,
        obj_as_f32(&ops[2])?,
        obj_as_f32(&ops[3])?,
        obj_as_f32(&ops[4])?,
        obj_as_f32(&ops[5])?,
    ])
}

fn mat_mul(a: [f32; 6], b: [f32; 6]) -> [f32; 6] {
    [
        a[0] * b[0] + a[1] * b[2],
        a[0] * b[1] + a[1] * b[3],
        a[2] * b[0] + a[3] * b[2],
        a[2] * b[1] + a[3] * b[3],
        a[4] * b[0] + a[5] * b[2] + b[4],
        a[4] * b[1] + a[5] * b[3] + b[5],
    ]
}

fn apply_ctm(x: f32, y: f32, m: [f32; 6]) -> (f32, f32) {
    (m[0] * x + m[2] * y + m[4], m[1] * x + m[3] * y + m[5])
}

fn transform_rect(r: [f32; 4], m: [f32; 6]) -> [f32; 4] {
    let pts = [
        apply_ctm(r[0], r[1], m),
        apply_ctm(r[2], r[1], m),
        apply_ctm(r[2], r[3], m),
        apply_ctm(r[0], r[3], m),
    ];
    let min_x = pts.iter().map(|p| p.0).fold(f32::INFINITY, f32::min);
    let max_x = pts.iter().map(|p| p.0).fold(f32::NEG_INFINITY, f32::max);
    let min_y = pts.iter().map(|p| p.1).fold(f32::INFINITY, f32::min);
    let max_y = pts.iter().map(|p| p.1).fold(f32::NEG_INFINITY, f32::max);
    [min_x, min_y, max_x, max_y]
}

fn intersect_rect_checked(a: [f32; 4], b: [f32; 4]) -> Option<[f32; 4]> {
    let x0 = a[0].max(b[0]);
    let y0 = a[1].max(b[1]);
    let x1 = a[2].min(b[2]);
    let y1 = a[3].min(b[3]);
    if x1 > x0 + 0.5 && y1 > y0 + 0.5 {
        Some([x0, y0, x1, y1])
    } else {
        None
    }
}

fn apply_pending_clip(gs: &mut GraphicsState, path_bbox: Option<[f32; 4]>) {
    let Some(pb) = path_bbox else {
        gs.clip_degenerate = true;
        return;
    };
    if (pb[2] - pb[0]) <= 0.5 || (pb[3] - pb[1]) <= 0.5 {
        gs.clip_degenerate = true;
        gs.clip_box = Some([pb[0], pb[1], pb[0], pb[1]]);
        return;
    }
    match gs.clip_box {
        Some(cb) => match intersect_rect_checked(cb, pb) {
            Some(inter) => gs.clip_box = Some(inter),
            None => {
                gs.clip_degenerate = true;
                gs.clip_box = Some([cb[0], cb[1], cb[0], cb[1]]);
            }
        },
        None => gs.clip_box = Some(pb),
    }
}

fn rect_overlaps_meaningfully(text_rect: [f32; 4], clip_rect: [f32; 4]) -> bool {
    let ix = (text_rect[2].min(clip_rect[2]) - text_rect[0].max(clip_rect[0])).max(0.0);
    let iy = (text_rect[3].min(clip_rect[3]) - text_rect[1].max(clip_rect[1])).max(0.0);
    let inter_area = ix * iy;
    let text_area =
        ((text_rect[2] - text_rect[0]).max(0.0)) * ((text_rect[3] - text_rect[1]).max(0.0));
    if text_area <= 0.0 {
        return false;
    }
    (inter_area / text_area) >= 0.10
}

fn expand_rect(target: &mut Option<[f32; 4]>, x: f32, y: f32) {
    match target {
        Some(r) => {
            r[0] = r[0].min(x);
            r[1] = r[1].min(y);
            r[2] = r[2].max(x);
            r[3] = r[3].max(y);
        }
        None => *target = Some([x, y, x, y]),
    }
}

fn cluster_vector_regions(raw: Vec<(NormBox, u32, bool)>) -> Vec<VectorRegionHint> {
    let mut clusters: Vec<(NormBox, u32, usize)> = Vec::new();
    for (bbox, ops, is_rect) in raw {
        let mut merged = false;
        for c in &mut clusters {
            if c.0.iou(&bbox) > 0.05 || boxes_close(&c.0, &bbox, 0.015) {
                c.0 = c.0.union(&bbox);
                c.1 += ops;
                c.2 += usize::from(is_rect);
                merged = true;
                break;
            }
        }
        if !merged {
            clusters.push((bbox, ops, usize::from(is_rect)));
        }
    }
    clusters
        .into_iter()
        .filter(|(b, ops, _)| *ops >= 4 && b.area() >= 0.004 && b.area() < 0.90)
        .enumerate()
        .map(|(idx, (bbox, op_count, rect_count))| VectorRegionHint {
            id: format!("vec_{}", idx + 1),
            bbox,
            op_count,
            looks_like_table_grid: rect_count >= 4 || (op_count >= 12 && bbox.width() > 0.35),
            looks_like_callout: (1..=2).contains(&rect_count)
                && op_count <= 8
                && bbox.area() > 0.02,
        })
        .collect()
}

fn boxes_close(a: &NormBox, b: &NormBox, tol: f32) -> bool {
    a.left - tol <= b.right
        && b.left - tol <= a.right
        && a.top - tol <= b.bottom
        && b.top - tol <= a.bottom
}

fn match_stream_entry<'a>(
    word: &NormBox,
    entries: &'a [StreamTextEntry],
) -> Option<&'a StreamTextEntry> {
    let cx = (word.left + word.right) * 0.5;
    let cy = (word.top + word.bottom) * 0.5;
    entries
        .iter()
        .filter_map(|e| {
            let iou = word.iou(&e.bbox);
            let inside = cx >= e.bbox.left - 0.015
                && cx <= e.bbox.right + 0.015
                && cy >= e.bbox.top - 0.015
                && cy <= e.bbox.bottom + 0.015;
            if iou > 0.0 || inside {
                let d2 = {
                    let ecx = (e.bbox.left + e.bbox.right) * 0.5;
                    let ecy = (e.bbox.top + e.bbox.bottom) * 0.5;
                    (cx - ecx) * (cx - ecx) + (cy - ecy) * (cy - ecy)
                };
                Some((e, iou, inside, d2))
            } else {
                None
            }
        })
        .max_by(|a, b| {
            a.1.total_cmp(&b.1)
                .then_with(|| a.2.cmp(&b.2))
                .then_with(|| b.3.total_cmp(&a.3))
        })
        .map(|(e, _, _, _)| e)
}

fn containment(inner: &NormBox, outer: &NormBox) -> f32 {
    let il = inner.left.max(outer.left);
    let ir = inner.right.min(outer.right);
    let it = inner.top.max(outer.top);
    let ib = inner.bottom.min(outer.bottom);
    let inter = (ir - il).max(0.0) * (ib - it).max(0.0);
    let area = inner.area();
    if area <= 0.0 { 0.0 } else { inter / area }
}

fn estimate_size_pt(bbox: &NormBox, page_h_pt: f32) -> f32 {
    (bbox.height() * page_h_pt * 0.85).clamp(4.0, 96.0)
}

fn count_kangxi(s: &str) -> usize {
    s.chars()
        .filter(|&c| matches!(c as u32, 0x2E80..=0x2FDF))
        .count()
}

fn count_pua(s: &str) -> usize {
    s.chars()
        .filter(|&c| {
            matches!(
                c as u32,
                0xE000..=0xF8FF | 0xF0000..=0xFFFFD | 0x100000..=0x10FFFD
            )
        })
        .count()
}

fn has_old_hangul(s: &str) -> bool {
    s.chars()
        .any(|c| matches!(c as u32, 0x1100..=0x11FF | 0xA960..=0xA97F | 0xD7B0..=0xD7FF))
}

fn is_rotated_angle(angle_deg: f32) -> bool {
    let a = angle_deg.abs() % 360.0;
    a >= 5.0 && (a - 180.0).abs() >= 5.0 && (360.0 - a) >= 5.0
}

pub(crate) fn mark_arxiv_margin_watermarks(spans: &mut [RawTextSpan]) {
    for is_left in [true, false] {
        let mut idxs: Vec<usize> = Vec::new();
        for (i, s) in spans.iter().enumerate() {
            let cx = (s.bbox.left + s.bbox.right) * 0.5;
            let in_band = if is_left { cx < 0.06 } else { cx > 0.94 };
            let vertical =
                (s.angle_deg.abs() - 90.0).abs() < 15.0 || s.bbox.height() > s.bbox.width() * 2.5;
            if in_band && vertical {
                idxs.push(i);
            }
        }
        if idxs.is_empty() {
            continue;
        }
        let combined: String = idxs
            .iter()
            .map(|&i| spans[i].text.as_str())
            .collect::<Vec<_>>()
            .join(" ")
            .to_ascii_lowercase();
        if combined.contains("arxiv:") {
            for i in idxs {
                spans[i].is_occluded = true;
            }
        }
    }
}

fn extract_text_op_hint(operands: &[Object]) -> String {
    let mut raw = Vec::new();
    for op in operands {
        match op {
            Object::String(s, _) => raw.extend_from_slice(s),
            Object::Array(arr) => {
                for item in arr {
                    if let Object::String(s, _) = item {
                        raw.extend_from_slice(s);
                    }
                }
            }
            _ => {}
        }
        if raw.len() >= 512 {
            break;
        }
    }
    let decoded = if raw.starts_with(&[0xFE, 0xFF]) {
        let u16s: Vec<u16> = raw[2..]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| u16::from_be_bytes([c[0], c[1]]))
            .collect();
        String::from_utf16_lossy(&u16s)
    } else if let Ok(s) = std::str::from_utf8(&raw) {
        s.to_string()
    } else {
        raw.iter().map(|&b| b as char).collect()
    };
    decoded.chars().take(256).collect::<String>().to_lowercase()
}

pub(crate) fn matches_plain_fallback_tr3(
    word_text: &str,
    line_text: &str,
    entries: &[StreamTextEntry],
) -> bool {
    let w_low = word_text.trim().to_lowercase();
    let l_low = line_text.trim().to_lowercase();
    let norm_ws = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ");
    let l_norm = norm_ws(&l_low);
    let has_visible_word = w_low.chars().count() >= 2
        && entries
            .iter()
            .any(|e| e.tr_mode != 3 && !e.text_hint.is_empty() && e.text_hint.contains(&w_low));

    entries.iter().any(|e| {
        if e.tr_mode != 3 || e.text_hint.is_empty() {
            return false;
        }
        let h_norm = norm_ws(&e.text_hint);
        if h_norm.chars().count() >= 4
            && !l_norm.is_empty()
            && (h_norm == l_norm || h_norm.contains(&l_norm) || l_norm.contains(&h_norm))
            && !has_visible_word
        {
            return true;
        }
        if !has_visible_word && w_low.chars().count() >= 3 && h_norm.contains(&w_low) {
            return true;
        }
        false
    })
}

fn matches_tr3_y_band(
    word: &NormBox,
    word_text: &str,
    matched: Option<&StreamTextEntry>,
    entries: &[StreamTextEntry],
) -> bool {
    let cy = (word.top + word.bottom) * 0.5;
    let w_low = word_text.trim().to_lowercase();
    let has_strong_visible_match =
        matched.is_some_and(|e| e.tr_mode != 3 && word.iou(&e.bbox) >= 0.05);
    entries.iter().any(|e| {
        if e.tr_mode != 3 {
            return false;
        }
        let ecy = (e.bbox.top + e.bbox.bottom) * 0.5;
        let v_overlap = (word.bottom.min(e.bbox.bottom) - word.top.max(e.bbox.top)) > 0.0;
        let tol = (e.bbox.height().max(word.height()) * 0.75).max(0.012);
        if !v_overlap && (cy - ecy).abs() > tol {
            return false;
        }
        let hint_hit =
            w_low.chars().count() >= 3 && !e.text_hint.is_empty() && e.text_hint.contains(&w_low);
        hint_hit || !has_strong_visible_match
    })
}

pub(crate) fn detect_writing_direction(spans: &[RawTextSpan], lang: LangTag) -> WritingDirection {
    if !matches!(
        lang,
        LangTag::Ja | LangTag::ZhHant | LangTag::ZhHans | LangTag::Mixed
    ) {
        return WritingDirection::LtrHorizontal;
    }
    let mut vertical_hits = 0usize;
    let mut horiz_hits = 0usize;
    let mut single_cjk: Vec<(f32, f32)> = Vec::new();
    for s in spans {
        if s.tr_mode == 3 || s.is_occluded {
            continue;
        }
        let mut chars = s.text.chars();
        let Some(first) = chars.next() else {
            continue;
        };
        if chars.next().is_some() {
            if (s.angle_deg.abs() - 90.0).abs() < 15.0 || s.bbox.height() > s.bbox.width() * 2.2 {
                vertical_hits += 1;
            } else if s.bbox.width() > s.bbox.height() * 1.4 {
                horiz_hits += 1;
            }
        } else if is_cjk_vertical_char(first) {
            let cx = (s.bbox.left + s.bbox.right) * 0.5;
            let cy = (s.bbox.top + s.bbox.bottom) * 0.5;
            single_cjk.push((cx, cy));
        }
    }
    if vertical_hits >= 3 && vertical_hits > horiz_hits {
        return WritingDirection::VerticalRl;
    }

    // Detect single-glyph vertical CJK columns (e.g. ReportLab vertical-rl docs where each
    // character is emitted as its own glyph box).
    let mut columns: Vec<(f32, Vec<f32>)> = Vec::new();
    for (cx, cy) in single_cjk {
        if let Some(col) = columns
            .iter_mut()
            .find(|(col_x, _)| (*col_x - cx).abs() <= 0.015)
        {
            col.1.push(cy);
        } else {
            columns.push((cx, vec![cy]));
        }
    }
    let mut max_run = 0usize;
    let mut run_spans = 0usize;
    for (_, mut ys) in columns {
        if ys.len() < 5 {
            continue;
        }
        ys.sort_by(|a, b| a.total_cmp(b));
        let mut run = 1usize;
        let mut best = 1usize;
        for w in ys.windows(2) {
            let dy = w[1] - w[0];
            if dy > 0.002 && dy <= 0.12 {
                run += 1;
                best = best.max(run);
            } else if dy > 0.12 {
                run = 1;
            }
        }
        if best >= 5 {
            max_run = max_run.max(best);
            run_spans += best;
        }
    }
    if max_run >= 5 && (horiz_hits <= 3 || run_spans >= horiz_hits) {
        WritingDirection::VerticalRl
    } else {
        WritingDirection::LtrHorizontal
    }
}

fn is_cjk_vertical_char(ch: char) -> bool {
    matches!(
        ch as u32,
        0x2F00..=0x2FDF
            | 0x3000..=0x303F
            | 0x3040..=0x30FF
            | 0x31F0..=0x31FF
            | 0x3400..=0x4DBF
            | 0x4E00..=0x9FFF
            | 0xAC00..=0xD7A3
            | 0xF900..=0xFAFF
            | 0xFE10..=0xFE19
            | 0xFE30..=0xFE4F
    )
}

fn detect_two_column(spans: &[RawTextSpan]) -> bool {
    const BINS: usize = 40;
    let mut hist = [0u32; BINS];
    let mut total_body = 0u32;
    let mut body_spans: Vec<&RawTextSpan> = Vec::new();

    for s in spans {
        // Ignore running headers/footers.
        if s.bbox.top < 0.08 || s.bbox.bottom > 0.92 {
            continue;
        }
        if matches!(s.trust, SpanTrust::LegacyOcrTr3 | SpanTrust::Occluded) {
            continue;
        }
        body_spans.push(s);
        if s.bbox.width() > 0.55 {
            continue;
        }
        let cx = ((s.bbox.left + s.bbox.right) * 0.5).clamp(0.0, 0.9999);
        let bin = (cx * BINS as f32) as usize;
        hist[bin.min(BINS - 1)] += 1;
        total_body += 1;
    }

    // Reconstruct contiguous horizontal text runs from word-level `pdftotext -bbox-layout`
    // spans so full-width single-column prose lines are detected accurately without bridging
    // genuine two-column gutters (typically >= 0.029 of page width).
    let mut sorted = body_spans;
    sorted.sort_by(|a, b| {
        let acy = (a.bbox.top + a.bbox.bottom) * 0.5;
        let bcy = (b.bbox.top + b.bbox.bottom) * 0.5;
        acy.total_cmp(&bcy)
            .then_with(|| a.bbox.left.total_cmp(&b.bbox.left))
    });
    struct HorizRun {
        cy: f32,
        left: f32,
        right: f32,
        chars: usize,
    }
    let mut runs: Vec<HorizRun> = Vec::new();
    for s in sorted {
        let cy = (s.bbox.top + s.bbox.bottom) * 0.5;
        let chars = s.text.chars().filter(|c| !c.is_whitespace()).count();
        if chars == 0 {
            continue;
        }
        if let Some(run) = runs
            .iter_mut()
            .rev()
            .take_while(|r| (cy - r.cy).abs() <= 0.008)
            .find(|r| s.bbox.left <= r.right + 0.025 && s.bbox.right >= r.left - 0.025)
        {
            run.left = run.left.min(s.bbox.left);
            run.right = run.right.max(s.bbox.right);
            run.chars += chars;
        } else {
            runs.push(HorizRun {
                cy,
                left: s.bbox.left,
                right: s.bbox.right,
                chars,
            });
        }
    }
    let total_body_chars: usize = runs.iter().map(|r| r.chars).sum();
    let wide_body_chars: usize = runs
        .iter()
        .filter(|r| (r.right - r.left) > 0.55)
        .map(|r| r.chars)
        .sum();
    if total_body_chars > 0 && (wide_body_chars as f32 / total_body_chars as f32) >= 0.35 {
        return false;
    }
    if total_body < 18 {
        return false;
    }

    let left_mass: u32 = hist[2..18].iter().sum();
    let right_mass: u32 = hist[22..38].iter().sum();
    let peak = *hist.iter().max().unwrap_or(&0);
    if peak == 0 || left_mass < total_body / 4 || right_mass < total_body / 4 {
        return false;
    }
    let min_center = *hist[17..23].iter().min().unwrap_or(&peak);
    (min_center as f32) <= (peak as f32 * 0.15)
}

fn estimate_image_coverage_pct(images: &[ImageObjectHint]) -> f32 {
    let mut total = 0.0f32;
    for (i, img) in images.iter().enumerate() {
        let dup = images[..i]
            .iter()
            .any(|prev| prev.bbox.iou(&img.bbox) >= 0.80);
        if !dup {
            total += img.bbox.area();
        }
    }
    (total * 100.0).clamp(0.0, 100.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use lopdf::{Stream, dictionary};
    use tempfile::NamedTempFile;

    fn current_rss_kib() -> Option<u64> {
        #[cfg(target_os = "linux")]
        {
            if let Ok(status) = std::fs::read_to_string("/proc/self/status") {
                for line in status.lines() {
                    if let Some(rest) = line.strip_prefix("VmRSS:")
                        && let Some(num) = rest.split_whitespace().next()
                        && let Ok(kib) = num.parse::<u64>()
                    {
                        return Some(kib);
                    }
                }
            }
        }
        let out = Command::new("ps")
            .args(["-o", "rss=", "-p", &std::process::id().to_string()])
            .output()
            .ok()?;
        if !out.status.success() {
            return None;
        }
        String::from_utf8_lossy(&out.stdout)
            .trim()
            .parse::<u64>()
            .ok()
    }

    fn build_single_page_pdf_bytes(raw_stream: Vec<u8>, compress: bool) -> Vec<u8> {
        let mut doc = Document::with_version("1.4");
        let pages_id = doc.new_object_id();
        let mut stream = Stream::new(dictionary! {}, raw_stream);
        if compress {
            let _ = stream.compress();
        }
        let content_id = doc.add_object(stream);
        let page_id = doc.add_object(dictionary! {
            "Type" => "Page",
            "Parent" => pages_id,
            "MediaBox" => vec![0.0.into(), 0.0.into(), 612.0.into(), 792.0.into()],
            "Contents" => content_id,
        });
        doc.objects.insert(
            pages_id,
            Object::Dictionary(dictionary! {
                "Type" => "Pages",
                "Count" => 1i64,
                "Kids" => vec![page_id.into()],
            }),
        );
        let catalog_id = doc.add_object(dictionary! {
            "Type" => "Catalog",
            "Pages" => pages_id,
        });
        doc.trailer.set("Root", catalog_id);
        let mut pdf_bytes = Vec::new();
        doc.save_to(&mut pdf_bytes).expect("save pdf");
        pdf_bytes
    }

    #[test]
    fn malicious_deep_q_stack_caps_at_max_gstate_depth_without_oom() {
        let mut raw = Vec::with_capacity(100_050);
        for _ in 0..50_000 {
            raw.extend_from_slice(b"q\n");
        }
        // Build a valid minimal PDF containing the 50,000-deep `q` content stream.
        let mut doc = Document::with_version("1.4");
        let pages_id = doc.new_object_id();
        let content_id = doc.add_object(Stream::new(dictionary! {}, raw.clone()));
        let page_id = doc.add_object(dictionary! {
            "Type" => "Page",
            "Parent" => pages_id,
            "MediaBox" => vec![0.0.into(), 0.0.into(), 612.0.into(), 792.0.into()],
            "Contents" => content_id,
        });
        doc.objects.insert(
            pages_id,
            Object::Dictionary(dictionary! {
                "Type" => "Pages",
                "Count" => 1i64,
                "Kids" => vec![page_id.into()],
            }),
        );
        let catalog_id = doc.add_object(dictionary! {
            "Type" => "Catalog",
            "Pages" => pages_id,
        });
        doc.trailer.set("Root", catalog_id);

        // 1. Direct content walker check verifies stack depth is capped strictly at MAX_GSTATE_DEPTH (128).
        let geom = PageGeom {
            media_box: [0.0, 0.0, 612.0, 792.0],
            visible_box: [0.0, 0.0, 612.0, 792.0],
            rotation_deg: 0,
            width_pt: 612.0,
            height_pt: 792.0,
            cropbox_clips_mediabox: false,
        };
        let mut font_interner = FontKeyInterner::new();
        let mut font_map = HashMap::new();
        let mut visited_forms = HashSet::new();
        let mut z_counter = 0usize;
        let mut remaining_doc_bytes = MAX_DOC_CONTENT_DECOMPRESS_BYTES;
        let mut walk_stats = ContentWalkStats::default();
        let mut text_entries = Vec::new();
        let mut filled_rects = Vec::new();
        let mut painted_images = Vec::new();
        let mut images = Vec::new();
        let mut raw_vec_boxes = Vec::new();
        let mut total_text_ops = 0usize;
        let mut tr3_text_ops = 0usize;
        let mut missing_tu_ops = 0usize;
        let mut type3_text_ops = 0usize;
        let mut vector_op_count = 0u32;

        walk_content_bytes(
            &doc,
            &raw,
            None,
            &geom,
            &mut font_map,
            &mut font_interner,
            &mut visited_forms,
            0,
            GraphicsState::default(),
            &mut z_counter,
            &mut remaining_doc_bytes,
            &mut walk_stats,
            &mut text_entries,
            &mut filled_rects,
            &mut painted_images,
            &mut images,
            &mut raw_vec_boxes,
            &mut total_text_ops,
            &mut tr3_text_ops,
            &mut missing_tu_ops,
            &mut type3_text_ops,
            &mut vector_op_count,
        );
        assert_eq!(walk_stats.ops_processed, 50_000);
        assert_eq!(walk_stats.peak_gstate_depth, MAX_GSTATE_DEPTH);
        assert!(!walk_stats.truncated_ops);

        // 2. Full `inspect_pdf` now rejects the 50,000-deep `q` bomb in Layer B preflight
        //    BEFORE spawning Poppler (preventing Poppler's ~58 MiB / unbounded C++ stack growth).
        let tmp = NamedTempFile::new().expect("tempfile");
        let mut pdf_bytes = Vec::new();
        doc.save_to(&mut pdf_bytes).expect("save pdf");
        std::fs::write(tmp.path(), &pdf_bytes).expect("write pdf");
        let err = inspect_pdf(tmp.path()).expect_err("q-bomb must be rejected pre-Poppler");
        assert!(
            err.to_string().contains("pdf_safety_rejected:")
                && err.to_string().contains("graphics state stack depth"),
            "expected preflight q-stack rejection, got: {err}"
        );
    }

    #[test]
    fn content_stream_truncates_at_max_ops_per_page() {
        let doc = Document::with_version("1.4");
        let geom = PageGeom {
            media_box: [0.0, 0.0, 612.0, 792.0],
            visible_box: [0.0, 0.0, 612.0, 792.0],
            rotation_deg: 0,
            width_pt: 612.0,
            height_pt: 792.0,
            cropbox_clips_mediabox: false,
        };
        let mut font_interner = FontKeyInterner::new();
        let mut font_map = HashMap::new();
        let mut visited_forms = HashSet::new();
        let mut z_counter = 0usize;
        let mut remaining_doc_bytes = MAX_DOC_CONTENT_DECOMPRESS_BYTES;
        let mut walk_stats = ContentWalkStats {
            ops_processed: MAX_OPS_PER_PAGE - 5,
            ..Default::default()
        };
        let mut text_entries = Vec::new();
        let mut filled_rects = Vec::new();
        let mut painted_images = Vec::new();
        let mut images = Vec::new();
        let mut raw_vec_boxes = Vec::new();
        let mut total_text_ops = 0usize;
        let mut tr3_text_ops = 0usize;
        let mut missing_tu_ops = 0usize;
        let mut type3_text_ops = 0usize;
        let mut vector_op_count = 0u32;

        // 20 `q` ops when only 5 ops remain before MAX_OPS_PER_PAGE.
        let raw = b"q\n".repeat(20);
        walk_content_bytes(
            &doc,
            &raw,
            None,
            &geom,
            &mut font_map,
            &mut font_interner,
            &mut visited_forms,
            0,
            GraphicsState::default(),
            &mut z_counter,
            &mut remaining_doc_bytes,
            &mut walk_stats,
            &mut text_entries,
            &mut filled_rects,
            &mut painted_images,
            &mut images,
            &mut raw_vec_boxes,
            &mut total_text_ops,
            &mut tr3_text_ops,
            &mut missing_tu_ops,
            &mut type3_text_ops,
            &mut vector_op_count,
        );
        assert_eq!(walk_stats.ops_processed, MAX_OPS_PER_PAGE);
        assert!(walk_stats.truncated_ops);
        assert_eq!(walk_stats.peak_gstate_depth, 5);
    }

    #[test]
    fn p1_3_bounded_interned_font_key_4kb_100k_tj_stays_low_rss() {
        const TJ_COUNT: usize = 120_000;
        let huge_font = vec![b'F'; 4096];
        let mut raw = Vec::with_capacity(4200 + TJ_COUNT * 6);
        raw.extend_from_slice(b"BT\n/");
        raw.extend_from_slice(&huge_font);
        raw.extend_from_slice(b" 12 Tf\n");
        for _ in 0..TJ_COUNT {
            raw.extend_from_slice(b"() Tj\n");
        }
        raw.extend_from_slice(b"ET\n");

        let doc = Document::with_version("1.4");
        let geom = PageGeom {
            media_box: [0.0, 0.0, 612.0, 792.0],
            visible_box: [0.0, 0.0, 612.0, 792.0],
            rotation_deg: 0,
            width_pt: 612.0,
            height_pt: 792.0,
            cropbox_clips_mediabox: false,
        };
        let mut font_interner = FontKeyInterner::new();
        let mut font_map = HashMap::new();
        let mut visited_forms = HashSet::new();
        let mut z_counter = 0usize;
        let mut remaining_doc_bytes = MAX_DOC_CONTENT_DECOMPRESS_BYTES;
        let mut walk_stats = ContentWalkStats::default();
        let mut text_entries = Vec::new();
        let mut filled_rects = Vec::new();
        let mut painted_images = Vec::new();
        let mut images = Vec::new();
        let mut raw_vec_boxes = Vec::new();
        let mut total_text_ops = 0usize;
        let mut tr3_text_ops = 0usize;
        let mut missing_tu_ops = 0usize;
        let mut type3_text_ops = 0usize;
        let mut vector_op_count = 0u32;

        let rss_before_kib = current_rss_kib();
        walk_content_bytes(
            &doc,
            &raw,
            None,
            &geom,
            &mut font_map,
            &mut font_interner,
            &mut visited_forms,
            0,
            GraphicsState::default(),
            &mut z_counter,
            &mut remaining_doc_bytes,
            &mut walk_stats,
            &mut text_entries,
            &mut filled_rects,
            &mut painted_images,
            &mut images,
            &mut raw_vec_boxes,
            &mut total_text_ops,
            &mut tr3_text_ops,
            &mut missing_tu_ops,
            &mut type3_text_ops,
            &mut vector_op_count,
        );
        let rss_after_kib = current_rss_kib();

        assert_eq!(total_text_ops, TJ_COUNT);
        assert_eq!(text_entries.len(), TJ_COUNT);
        assert!(!walk_stats.truncated_ops);
        assert_eq!(
            font_interner.len(),
            2,
            "4KB font name must be interned exactly once alongside empty sentinel"
        );
        let interned_id = text_entries[0].font_key;
        assert_ne!(interned_id, EMPTY_FONT_KEY);
        assert_eq!(
            font_interner.resolve(interned_id).len(),
            MAX_FONT_KEY_BYTES,
            "font key must be capped at PDF spec 127-byte maximum"
        );
        assert!(
            text_entries.iter().all(|e| e.font_key == interned_id),
            "all Tj entries must share the same Copy u32 interned font_key"
        );
        assert!(
            std::mem::size_of::<GraphicsState>() <= 64,
            "GraphicsState must stay compact Copy without heap Vec"
        );
        if let (Some(before), Some(after)) = (rss_before_kib, rss_after_kib) {
            let delta_mib = after.saturating_sub(before) as f64 / 1024.0;
            eprintln!(
                "[P1-3 #1 RSS] 4KB font x {TJ_COUNT} Tj: before={before} KiB, after={after} KiB, delta={delta_mib:.2} MiB"
            );
            assert!(
                delta_mib < 128.0,
                "4KB font x {TJ_COUNT} Tj spiked RSS by {delta_mib:.2} MiB (expected << 128 MiB)"
            );
        }

        // End-to-end inspect_pdf on the same 4KB-font x 120k Tj PDF completes cleanly.
        let pdf_bytes = build_single_page_pdf_bytes(raw, true);
        let tmp = NamedTempFile::new().expect("tempfile");
        std::fs::write(tmp.path(), &pdf_bytes).expect("write pdf");
        let (meta, pages) = inspect_pdf(tmp.path()).expect("inspect 4kb font bomb pdf");
        assert_eq!(meta.page_count, 1);
        assert_eq!(pages.len(), 1);
    }

    #[test]
    fn p1_3_streaming_decode_huge_q_stream_stays_low_rss() {
        // 32 MiB of `q\n` = 16,777,216 operators (previously ~1.1-1.3 GB via eager Content::decode!).
        let huge_q_32mib = b"q\n".repeat(16 * 1024 * 1024);
        assert_eq!(huge_q_32mib.len(), 32 * 1024 * 1024);

        let doc = Document::with_version("1.4");
        let geom = PageGeom {
            media_box: [0.0, 0.0, 612.0, 792.0],
            visible_box: [0.0, 0.0, 612.0, 792.0],
            rotation_deg: 0,
            width_pt: 612.0,
            height_pt: 792.0,
            cropbox_clips_mediabox: false,
        };
        let mut font_interner = FontKeyInterner::new();
        let mut font_map = HashMap::new();
        let mut visited_forms = HashSet::new();
        let mut z_counter = 0usize;
        let mut remaining_doc_bytes = MAX_DOC_CONTENT_DECOMPRESS_BYTES;
        let mut walk_stats = ContentWalkStats::default();
        let mut text_entries = Vec::new();
        let mut filled_rects = Vec::new();
        let mut painted_images = Vec::new();
        let mut images = Vec::new();
        let mut raw_vec_boxes = Vec::new();
        let mut total_text_ops = 0usize;
        let mut tr3_text_ops = 0usize;
        let mut missing_tu_ops = 0usize;
        let mut type3_text_ops = 0usize;
        let mut vector_op_count = 0u32;

        let rss_before_kib = current_rss_kib();
        walk_content_bytes(
            &doc,
            &huge_q_32mib,
            None,
            &geom,
            &mut font_map,
            &mut font_interner,
            &mut visited_forms,
            0,
            GraphicsState::default(),
            &mut z_counter,
            &mut remaining_doc_bytes,
            &mut walk_stats,
            &mut text_entries,
            &mut filled_rects,
            &mut painted_images,
            &mut images,
            &mut raw_vec_boxes,
            &mut total_text_ops,
            &mut tr3_text_ops,
            &mut missing_tu_ops,
            &mut type3_text_ops,
            &mut vector_op_count,
        );
        let rss_after_kib = current_rss_kib();

        assert_eq!(walk_stats.ops_processed, MAX_OPS_PER_PAGE);
        assert!(walk_stats.truncated_ops);
        assert_eq!(walk_stats.peak_gstate_depth, MAX_GSTATE_DEPTH);
        if let (Some(before), Some(after)) = (rss_before_kib, rss_after_kib) {
            let delta_mib = after.saturating_sub(before) as f64 / 1024.0;
            eprintln!(
                "[P1-3 #2 RSS] 32 MiB q-stream (16.7M ops): before={before} KiB, after={after} KiB, delta={delta_mib:.2} MiB"
            );
            assert!(
                delta_mib < 64.0,
                "32 MiB q-stream spiked RSS by {delta_mib:.2} MiB (expected << 64 MiB)"
            );
        }

        // End-to-end inspect_pdf on (a) 3.5 MiB compressed q-stream (under 4 MiB cap, >1.8M ops)
        // and (b) 5 MiB compressed q-stream (exceeds 4 MiB decompress cap) now rejects both
        // BEFORE spawning Poppler (closing the Poppler C++ 2 GiB OOM vector).
        for (label, raw_stream) in [
            ("3.5MiB_q_stream", b"q\n".repeat(1_800_000)),
            ("5MiB_q_over_cap", b"q\n".repeat(2_600_000)),
        ] {
            let pdf_bytes = build_single_page_pdf_bytes(raw_stream, true);
            let tmp = NamedTempFile::new().expect("tempfile");
            std::fs::write(tmp.path(), &pdf_bytes).expect("write pdf");
            let err = inspect_pdf(tmp.path())
                .expect_err(&format!("{label} must be rejected pre-Poppler"));
            assert!(
                err.to_string().contains("pdf_safety_rejected:"),
                "{label} unexpected error: {err}"
            );
        }
    }
}
