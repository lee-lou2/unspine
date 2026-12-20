//! Fast pre-Poppler `lopdf` structural safety preflight.
//!
//! Runs BEFORE spawning any Poppler subprocess (`pdfinfo`, `pdftotext`, `pdftoppm`, `pdfimages`)
//! to reject PDF memory/CPU DoS payloads (decompression bombs, deep `q`-stacks, operator floods,
//! giant `/MediaBox`/`/CropBox` pixel explosions, and cyclic/deeply nested Form XObjects)
//! before Poppler C++ can allocate gigabytes or crash.

use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex};
use std::time::UNIX_EPOCH;

use lopdf::content::Content;
use lopdf::{DecompressError, Dictionary, Document, Object, ObjectId, Stream};
use sha2::{Digest, Sha256};
use thiserror::Error;
use unspine_core::AppError;

use crate::inspect::{
    MAX_GSTATE_DEPTH, MAX_OPS_PER_PAGE, inspect_load_options,
};

/// Per-page decompressed content stream cap (4 MiB).
/// Empirically audited across 2,919 corpus PDFs / 34,114 pages (v1, v2 dev/test,
/// layer A/B/C/D): 0 / 34,114 legitimate pages exceed 4 MiB (max book page 2.16 MiB,
/// max layer_a bug repro 3.15 MiB).
pub const MAX_PREFLIGHT_PAGE_CONTENT_BYTES: usize = 4 * 1024 * 1024;

/// Total document decompressed content stream cap across all pages & invoked Form XObjects.
pub const MAX_PREFLIGHT_DOC_CONTENT_BYTES: usize = 64 * 1024 * 1024;

/// Per-Form-XObject decompressed stream cap.
pub const MAX_PREFLIGHT_FORM_CONTENT_BYTES: usize = 4 * 1024 * 1024;

/// Maximum PDF graphics-state (`q`) nesting depth before rejecting as a stack bomb.
/// Real-book corpus max is 34 (PDF 1.7 Annex C guarantees 28); Poppler allocates ~1 KB/level
/// with no cap, so `q\n` × 16.7M explodes to >2 GiB anon-rss.
pub const MAX_PREFLIGHT_GSTATE_DEPTH: usize = MAX_GSTATE_DEPTH;

/// Maximum streaming PDF content operators permitted per page.
pub const MAX_PREFLIGHT_OPS_PER_PAGE: usize = MAX_OPS_PER_PAGE;

/// Maximum text-showing operators (`Tj`/`TJ`/`'`/`"`) permitted per page.
/// Real-book corpus max is 2,377 (layer_a max 16,388); rejects 499k-`Tj` op floods cleanly.
pub const MAX_PREFLIGHT_TEXT_OPS_PER_PAGE: usize = 200_000;

/// Maximum `/MediaBox` or `/CropBox` edge length in PDF points (~7.05 meters; A0 is 3,370 pt).
pub const MAX_PAGE_DIM_PT: f64 = 20_000.0;

/// Maximum pixel area at 150 DPI (100 MP; A0 at 150 DPI is 34.8 MP).
pub const MAX_PAGE_PIXELS_AT_150_DPI: f64 = 100_000_000.0;

/// Maximum Form XObject nesting depth permitted per page.
pub const MAX_FORM_XOBJECT_DEPTH: usize = 16;

/// Maximum distinct Form XObjects traversed per page during the `/Resources /XObject` walk.
pub const MAX_FORM_XOBJECTS_PER_PAGE: usize = 256;

/// Maximum total `Do` Form XObject invocations permitted per page (blocks exponential DAG bombs
/// and Poppler-crashing recursive fixtures while allowing complex flat vector diagrams).
pub const MAX_FORM_XOBJECT_INVOCATIONS_PER_PAGE: usize = 1_024;

/// Maximum `/Contents` array streams per page.
const MAX_CONTENT_STREAMS_PER_PAGE: usize = 4_096;

/// Maximum `/Parent` chain depth when resolving inherited page attributes.
const MAX_PARENT_DEPTH: usize = 16;

/// Maximum indirect-reference dereference hops when resolving boxes/resources.
const MAX_REF_HOPS: usize = 8;

/// Bounded cache of recently verified-safe PDF fingerprints so multi-page rendering does not
/// re-parse an unchanged book on every page.
const MAX_SAFE_CACHE_ENTRIES: usize = 64;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct FileFingerprint {
    path: PathBuf,
    len: u64,
    mtime_secs: u64,
    mtime_nanos: u32,
    sample_hash: [u8; 32],
}

static SAFE_PREFLIGHT_CACHE: LazyLock<Mutex<Vec<FileFingerprint>>> =
    LazyLock::new(|| Mutex::new(Vec::new()));

/// Typed structural safety violation detected before Poppler is ever spawned.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum PdfSafetyError {
    #[error("PDF page {page} content stream exceeds {limit_bytes} byte safety cap")]
    ContentStreamTooLarge { page: u32, limit_bytes: usize },

    #[error("PDF document decompressed content streams exceed {limit_bytes} byte safety cap")]
    DocumentContentTooLarge { limit_bytes: usize },

    #[error("PDF page {page} has too many content stream parts ({count} > {limit})")]
    TooManyContentStreams {
        page: u32,
        count: usize,
        limit: usize,
    },

    #[error("PDF page {page} graphics state stack depth ({depth}) exceeds safety limit ({limit})")]
    GStateStackTooDeep {
        page: u32,
        depth: usize,
        limit: usize,
    },

    #[error("PDF page {page} content operator count exceeds safety limit ({limit})")]
    TooManyOperators { page: u32, limit: usize },

    #[error("PDF page {page} text operator count exceeds safety limit ({limit})")]
    TooManyTextOperators { page: u32, limit: usize },

    #[error(
        "PDF page {page} {box_name} dimensions ({width_pt}x{height_pt} pt) exceed safety limit"
    )]
    GiantPageBox {
        page: u32,
        box_name: &'static str,
        width_pt: u64,
        height_pt: u64,
    },

    #[error("PDF page {page} contains a cyclic Form XObject reference")]
    CyclicFormXObject { page: u32 },

    #[error("PDF page {page} Form XObject nesting depth exceeds safety limit ({limit})")]
    FormXObjectTooDeep { page: u32, limit: usize },

    #[error("PDF page {page} Form XObject invocation count exceeds safety limit ({limit})")]
    TooManyFormXObjects { page: u32, limit: usize },

    #[error("PDF page {page} Form XObject stream exceeds {limit_bytes} byte safety cap")]
    FormStreamTooLarge { page: u32, limit_bytes: usize },

    #[error("PDF contains cyclic or over-deep object/page references")]
    InvalidPageTree,

    #[error("PDF compressed object or stream exceeds safety cap: {detail}")]
    DecompressionBomb { detail: String },
}

impl From<PdfSafetyError> for AppError {
    fn from(err: PdfSafetyError) -> Self {
        AppError::InvalidPdf(format!("pdf_safety_rejected: {err}"))
    }
}

/// Classify fatal `lopdf` load errors that definitively indicate a decompression or cycle bomb.
/// Non-bomb load errors (e.g. encrypted PDFs or unsupported syntax) return `None` so callers
/// can fall back cleanly while still relying on Layer A Poppler `RLIMIT_AS` + concurrency caps.
pub(crate) fn classify_lopdf_load_error(err: &lopdf::Error) -> Option<PdfSafetyError> {
    match err {
        lopdf::Error::Decompress(DecompressError::MemoryLimitExceeded { limit }) => {
            Some(PdfSafetyError::DecompressionBomb {
                detail: format!("stream exceeded {limit} byte decompression cap"),
            })
        }
        lopdf::Error::Decompress(DecompressError::TooManyFilters { count, limit }) => {
            Some(PdfSafetyError::DecompressionBomb {
                detail: format!("stream declares {count} filters (limit {limit})"),
            })
        }
        lopdf::Error::ReferenceCycle(_)
        | lopdf::Error::ReferenceLimit
        | lopdf::Error::RecursionLimit => Some(PdfSafetyError::InvalidPageTree),
        _ => None,
    }
}

/// Run structural pre-Poppler safety checks on a PDF file on disk.
pub fn preflight_pdf_safety(pdf_path: &Path) -> Result<(), AppError> {
    if !pdf_path.exists() {
        return Err(AppError::InvalidPdf(format!(
            "file does not exist: {}",
            pdf_path.display()
        )));
    }
    match Document::load_with_options(pdf_path, inspect_load_options()) {
        Ok(doc) => {
            preflight_document_safety(&doc).map_err(AppError::from)?;
            mark_pdf_preflight_safe(pdf_path);
            Ok(())
        }
        Err(err) => {
            if let Some(safety) = classify_lopdf_load_error(&err) {
                return Err(safety.into());
            }
            Ok(())
        }
    }
}

/// Run structural pre-Poppler safety checks on in-memory PDF bytes (used on HTTP upload).
pub fn preflight_pdf_safety_mem(bytes: &[u8]) -> Result<(), AppError> {
    match Document::load_mem_with_options(bytes, inspect_load_options()) {
        Ok(doc) => preflight_document_safety(&doc).map_err(AppError::from),
        Err(err) => {
            if let Some(safety) = classify_lopdf_load_error(&err) {
                return Err(safety.into());
            }
            Ok(())
        }
    }
}

/// Cached variant of `preflight_pdf_safety` for multi-page `PopplerRenderer` calls on the same
/// unchanged PDF file; always verifies any new or modified file before spawning Poppler.
pub(crate) fn preflight_pdf_safety_cached(pdf_path: &Path) -> Result<(), AppError> {
    if let Some(fp) = compute_file_fingerprint(pdf_path)
        && let Ok(cache) = SAFE_PREFLIGHT_CACHE.lock()
        && cache.iter().any(|existing| existing == &fp)
    {
        return Ok(());
    }
    preflight_pdf_safety(pdf_path)
}

/// Record a PDF path as verified safe (called right after `preflight_document_safety` succeeds).
pub(crate) fn mark_pdf_preflight_safe(pdf_path: &Path) {
    let Some(fp) = compute_file_fingerprint(pdf_path) else {
        return;
    };
    let Ok(mut cache) = SAFE_PREFLIGHT_CACHE.lock() else {
        return;
    };
    if cache.iter().any(|existing| existing == &fp) {
        return;
    }
    if cache.len() >= MAX_SAFE_CACHE_ENTRIES {
        cache.remove(0);
    }
    cache.push(fp);
}

fn compute_file_fingerprint(pdf_path: &Path) -> Option<FileFingerprint> {
    let meta = std::fs::metadata(pdf_path).ok()?;
    let len = meta.len();
    let mtime = meta.modified().ok()?.duration_since(UNIX_EPOCH).ok()?;
    let mut f = File::open(pdf_path).ok()?;
    let mut hasher = Sha256::new();
    let mut head = [0u8; 256];
    let n_head = f.read(&mut head).ok()?;
    hasher.update(&head[..n_head]);
    if len > 256 {
        let tail_start = len.saturating_sub(256);
        if f.seek(SeekFrom::Start(tail_start)).is_ok() {
            let mut tail = [0u8; 256];
            if let Ok(n_tail) = f.read(&mut tail) {
                hasher.update(&tail[..n_tail]);
            }
        }
    }
    let digest: [u8; 32] = hasher.finalize().into();
    let canon = std::fs::canonicalize(pdf_path).unwrap_or_else(|_| pdf_path.to_path_buf());
    Some(FileFingerprint {
        path: canon,
        len,
        mtime_secs: mtime.as_secs(),
        mtime_nanos: mtime.subsec_nanos(),
        sample_hash: digest,
    })
}

/// Core structural safety verifier on a parsed `lopdf::Document`.
pub(crate) fn preflight_document_safety(doc: &Document) -> Result<(), PdfSafetyError> {
    let pages = doc.get_pages();
    let mut remaining_doc_bytes = MAX_PREFLIGHT_DOC_CONTENT_BYTES;

    for (page_num, page_id) in pages {
        // 1. Verify /Parent chain is acyclic and bounded.
        check_parent_chain(doc, page_id)?;

        // 2. Reject absurd /MediaBox and /CropBox dimensions (Poppler pixel explosion).
        check_page_boxes(doc, page_num, page_id)?;

        // 3. Check page content stream count & bounded decompression.
        let content_ids = doc.get_page_contents(page_id);
        if content_ids.len() > MAX_CONTENT_STREAMS_PER_PAGE {
            return Err(PdfSafetyError::TooManyContentStreams {
                page: page_num,
                count: content_ids.len(),
                limit: MAX_CONTENT_STREAMS_PER_PAGE,
            });
        }

        let page_limit = MAX_PREFLIGHT_PAGE_CONTENT_BYTES.min(remaining_doc_bytes);
        if !content_ids.is_empty() && page_limit == 0 {
            return Err(PdfSafetyError::DocumentContentTooLarge {
                limit_bytes: MAX_PREFLIGHT_DOC_CONTENT_BYTES,
            });
        }

        let raw_bytes = if content_ids.is_empty() {
            Vec::new()
        } else {
            match doc.get_page_content_with_limit(page_id, page_limit) {
                Ok(b) => b,
                Err(lopdf::Error::Decompress(
                    DecompressError::MemoryLimitExceeded { .. }
                    | DecompressError::TooManyFilters { .. },
                )) => {
                    if remaining_doc_bytes < MAX_PREFLIGHT_PAGE_CONTENT_BYTES {
                        return Err(PdfSafetyError::DocumentContentTooLarge {
                            limit_bytes: MAX_PREFLIGHT_DOC_CONTENT_BYTES,
                        });
                    }
                    return Err(PdfSafetyError::ContentStreamTooLarge {
                        page: page_num,
                        limit_bytes: MAX_PREFLIGHT_PAGE_CONTENT_BYTES,
                    });
                }
                Err(_) => Vec::new(),
            }
        };
        remaining_doc_bytes = remaining_doc_bytes.saturating_sub(raw_bytes.len());

        let page_resources = resolve_page_resources(doc, page_id)?;

        // 4. Stream-scan operators, q-stack depth, text-op flood, and Do-invoked Form XObjects.
        let mut scan_state = PageScanState {
            page_num,
            ops_count: 0,
            text_ops: 0,
            form_invocations: 0,
            remaining_doc_bytes: &mut remaining_doc_bytes,
        };
        let mut active_forms = HashSet::new();
        scan_content_stream(
            doc,
            &raw_bytes,
            page_resources,
            0,
            0,
            &mut active_forms,
            &mut scan_state,
        )?;

        // 5. Structural /Resources /XObject walk per page (catches deep Form chains > 16
        //    and empty-stream self-referential cycles even when not invoked by page Do).
        if let Some(res) = page_resources {
            let mut active = HashSet::new();
            let mut memo_depth = HashMap::new();
            let mut visited_count = 0usize;
            walk_resources_form_graph(
                doc,
                page_num,
                res,
                0,
                &mut active,
                &mut memo_depth,
                &mut visited_count,
            )?;
        }
    }

    Ok(())
}

fn check_parent_chain(doc: &Document, page_id: ObjectId) -> Result<(), PdfSafetyError> {
    let mut seen = HashSet::new();
    let mut cur = Some(page_id);
    for _ in 0..=MAX_PARENT_DEPTH {
        let Some(id) = cur else {
            return Ok(());
        };
        if !seen.insert(id) {
            return Err(PdfSafetyError::InvalidPageTree);
        }
        let Ok(dict) = doc.get_dictionary(id) else {
            return Ok(());
        };
        cur = match dict.get(b"Parent") {
            Ok(Object::Reference(parent_id)) => Some(*parent_id),
            _ => None,
        };
    }
    Err(PdfSafetyError::InvalidPageTree)
}

fn check_page_boxes(doc: &Document, page_num: u32, page_id: ObjectId) -> Result<(), PdfSafetyError> {
    for (key, name) in [
        (b"MediaBox".as_slice(), "MediaBox"),
        (b"CropBox".as_slice(), "CropBox"),
    ] {
        if let Some([x0, y0, x1, y1]) = find_inherited_box_safe(doc, page_id, key)? {
            let w = (x1 - x0).abs();
            let h = (y1 - y0).abs();
            let pixels_150 = (w / 72.0 * 150.0) * (h / 72.0 * 150.0);
            if !w.is_finite()
                || !h.is_finite()
                || !pixels_150.is_finite()
                || w > MAX_PAGE_DIM_PT
                || h > MAX_PAGE_DIM_PT
                || pixels_150 > MAX_PAGE_PIXELS_AT_150_DPI
            {
                return Err(PdfSafetyError::GiantPageBox {
                    page: page_num,
                    box_name: name,
                    width_pt: if w.is_finite() { w.round() as u64 } else { u64::MAX },
                    height_pt: if h.is_finite() { h.round() as u64 } else { u64::MAX },
                });
            }
        }
    }
    Ok(())
}

fn find_inherited_box_safe(
    doc: &Document,
    start_id: ObjectId,
    key: &[u8],
) -> Result<Option<[f64; 4]>, PdfSafetyError> {
    let mut cur = Some(start_id);
    let mut seen_pages = HashSet::new();
    for _ in 0..=MAX_PARENT_DEPTH {
        let Some(id) = cur else {
            return Ok(None);
        };
        if !seen_pages.insert(id) {
            return Err(PdfSafetyError::InvalidPageTree);
        }
        let Ok(dict) = doc.get_dictionary(id) else {
            return Ok(None);
        };
        if let Ok(obj) = dict.get(key) {
            let resolved = resolve_object_safe(doc, obj)?;
            if let Some(Object::Array(arr)) = resolved
                && arr.len() >= 4
            {
                let mut vals = [0.0f64; 4];
                let mut ok = true;
                for (slot, item) in vals.iter_mut().zip(arr.iter().take(4)) {
                    let item_resolved = resolve_object_safe(doc, item)?;
                    match item_resolved {
                        Some(Object::Real(r)) => *slot = *r,
                        Some(Object::Integer(i)) => *slot = *i as f64,
                        _ => {
                            ok = false;
                            break;
                        }
                    }
                }
                if ok {
                    return Ok(Some(vals));
                }
            }
        }
        cur = match dict.get(b"Parent") {
            Ok(Object::Reference(parent_id)) => Some(*parent_id),
            _ => None,
        };
    }
    Err(PdfSafetyError::InvalidPageTree)
}

fn resolve_object_safe<'a>(
    doc: &'a Document,
    mut obj: &'a Object,
) -> Result<Option<&'a Object>, PdfSafetyError> {
    let mut seen = HashSet::new();
    for _ in 0..=MAX_REF_HOPS {
        match obj {
            Object::Reference(id) => {
                if !seen.insert(*id) {
                    return Err(PdfSafetyError::InvalidPageTree);
                }
                match doc.get_object(*id) {
                    Ok(next) => obj = next,
                    Err(_) => return Ok(None),
                }
            }
            other => return Ok(Some(other)),
        }
    }
    Err(PdfSafetyError::InvalidPageTree)
}

fn resolve_dict_safe<'a>(
    doc: &'a Document,
    obj: &'a Object,
) -> Result<Option<&'a Dictionary>, PdfSafetyError> {
    match resolve_object_safe(doc, obj)? {
        Some(Object::Dictionary(d)) => Ok(Some(d)),
        _ => Ok(None),
    }
}

fn resolve_page_resources(
    doc: &Document,
    page_id: ObjectId,
) -> Result<Option<&Dictionary>, PdfSafetyError> {
    let mut cur = Some(page_id);
    let mut seen = HashSet::new();
    for _ in 0..=MAX_PARENT_DEPTH {
        let Some(id) = cur else {
            return Ok(None);
        };
        if !seen.insert(id) {
            return Err(PdfSafetyError::InvalidPageTree);
        }
        let Ok(dict) = doc.get_dictionary(id) else {
            return Ok(None);
        };
        if let Ok(res_obj) = dict.get(b"Resources")
            && let Some(res_dict) = resolve_dict_safe(doc, res_obj)?
        {
            return Ok(Some(res_dict));
        }
        cur = match dict.get(b"Parent") {
            Ok(Object::Reference(parent_id)) => Some(*parent_id),
            _ => None,
        };
    }
    Err(PdfSafetyError::InvalidPageTree)
}

fn lookup_xobject_stream<'a>(
    doc: &'a Document,
    resources: &'a Dictionary,
    name: &[u8],
) -> Result<Option<(Option<ObjectId>, &'a Stream)>, PdfSafetyError> {
    let Ok(xobj_entry) = resources.get(b"XObject") else {
        return Ok(None);
    };
    let Some(xobj_dict) = resolve_dict_safe(doc, xobj_entry)? else {
        return Ok(None);
    };
    let Ok(entry) = xobj_dict.get(name) else {
        return Ok(None);
    };
    let mut seen = HashSet::new();
    let mut last_id = None;
    let mut cur = entry;
    for _ in 0..=MAX_REF_HOPS {
        match cur {
            Object::Reference(id) => {
                if !seen.insert(*id) {
                    return Err(PdfSafetyError::InvalidPageTree);
                }
                last_id = Some(*id);
                match doc.get_object(*id) {
                    Ok(next) => cur = next,
                    Err(_) => return Ok(None),
                }
            }
            Object::Stream(stream) => return Ok(Some((last_id, stream))),
            _ => return Ok(None),
        }
    }
    Err(PdfSafetyError::InvalidPageTree)
}

struct PageScanState<'a> {
    page_num: u32,
    ops_count: usize,
    text_ops: usize,
    form_invocations: usize,
    remaining_doc_bytes: &'a mut usize,
}

fn scan_content_stream(
    doc: &Document,
    raw_bytes: &[u8],
    resources: Option<&Dictionary>,
    form_depth: usize,
    base_gstate_depth: usize,
    active_forms: &mut HashSet<ObjectId>,
    state: &mut PageScanState<'_>,
) -> Result<(), PdfSafetyError> {
    if form_depth > MAX_FORM_XOBJECT_DEPTH {
        return Err(PdfSafetyError::FormXObjectTooDeep {
            page: state.page_num,
            limit: MAX_FORM_XOBJECT_DEPTH,
        });
    }

    let mut gstate_depth = base_gstate_depth;
    for op_res in Content::decode_iter(raw_bytes) {
        let Ok(op) = op_res else {
            break;
        };
        state.ops_count += 1;
        if state.ops_count > MAX_PREFLIGHT_OPS_PER_PAGE {
            return Err(PdfSafetyError::TooManyOperators {
                page: state.page_num,
                limit: MAX_PREFLIGHT_OPS_PER_PAGE,
            });
        }

        match op.operator.as_str() {
            "q" => {
                gstate_depth += 1;
                if gstate_depth > MAX_PREFLIGHT_GSTATE_DEPTH {
                    return Err(PdfSafetyError::GStateStackTooDeep {
                        page: state.page_num,
                        depth: gstate_depth,
                        limit: MAX_PREFLIGHT_GSTATE_DEPTH,
                    });
                }
            }
            "Q" => {
                if gstate_depth > base_gstate_depth {
                    gstate_depth -= 1;
                }
            }
            "Tj" | "TJ" | "'" | "\"" => {
                state.text_ops += 1;
                if state.text_ops > MAX_PREFLIGHT_TEXT_OPS_PER_PAGE {
                    return Err(PdfSafetyError::TooManyTextOperators {
                        page: state.page_num,
                        limit: MAX_PREFLIGHT_TEXT_OPS_PER_PAGE,
                    });
                }
            }
            "Do" if !op.operands.is_empty() => {
                let (Some(res), Ok(name)) = (resources, op.operands[0].as_name()) else {
                    continue;
                };
                let Some((obj_id_opt, xobj)) = lookup_xobject_stream(doc, res, name)? else {
                    continue;
                };
                let is_form = xobj
                    .dict
                    .get(b"Subtype")
                    .and_then(Object::as_name)
                    .is_ok_and(|s| s == b"Form");
                if !is_form {
                    continue;
                }
                if let Some(obj_id) = obj_id_opt
                    && active_forms.contains(&obj_id)
                {
                    return Err(PdfSafetyError::CyclicFormXObject {
                        page: state.page_num,
                    });
                }
                let next_depth = form_depth + 1;
                if next_depth > MAX_FORM_XOBJECT_DEPTH {
                    return Err(PdfSafetyError::FormXObjectTooDeep {
                        page: state.page_num,
                        limit: MAX_FORM_XOBJECT_DEPTH,
                    });
                }
                state.form_invocations += 1;
                if state.form_invocations > MAX_FORM_XOBJECT_INVOCATIONS_PER_PAGE {
                    return Err(PdfSafetyError::TooManyFormXObjects {
                        page: state.page_num,
                        limit: MAX_FORM_XOBJECT_INVOCATIONS_PER_PAGE,
                    });
                }

                let form_limit = MAX_PREFLIGHT_FORM_CONTENT_BYTES.min(*state.remaining_doc_bytes);
                if form_limit == 0 {
                    return Err(PdfSafetyError::DocumentContentTooLarge {
                        limit_bytes: MAX_PREFLIGHT_DOC_CONTENT_BYTES,
                    });
                }
                let form_bytes = match xobj.decompressed_content_with_limit(form_limit) {
                    Ok(b) => b,
                    Err(lopdf::Error::Decompress(
                        DecompressError::MemoryLimitExceeded { .. }
                        | DecompressError::TooManyFilters { .. },
                    )) => {
                        if *state.remaining_doc_bytes < MAX_PREFLIGHT_FORM_CONTENT_BYTES {
                            return Err(PdfSafetyError::DocumentContentTooLarge {
                                limit_bytes: MAX_PREFLIGHT_DOC_CONTENT_BYTES,
                            });
                        }
                        return Err(PdfSafetyError::FormStreamTooLarge {
                            page: state.page_num,
                            limit_bytes: MAX_PREFLIGHT_FORM_CONTENT_BYTES,
                        });
                    }
                    Err(_) if xobj.content.len() <= form_limit => xobj.content.clone(),
                    Err(_) => {
                        return Err(PdfSafetyError::FormStreamTooLarge {
                            page: state.page_num,
                            limit_bytes: MAX_PREFLIGHT_FORM_CONTENT_BYTES,
                        });
                    }
                };
                *state.remaining_doc_bytes =
                    state.remaining_doc_bytes.saturating_sub(form_bytes.len());

                let form_res = match xobj.dict.get(b"Resources") {
                    Ok(r_obj) => resolve_dict_safe(doc, r_obj)?.or(resources),
                    Err(_) => resources,
                };

                // ISO 32000-1 §8.10.1: Poppler saves/restores graphics state around Form XObjects.
                let nested_gstate = gstate_depth + 1;
                if nested_gstate > MAX_PREFLIGHT_GSTATE_DEPTH {
                    return Err(PdfSafetyError::GStateStackTooDeep {
                        page: state.page_num,
                        depth: nested_gstate,
                        limit: MAX_PREFLIGHT_GSTATE_DEPTH,
                    });
                }

                if let Some(obj_id) = obj_id_opt {
                    active_forms.insert(obj_id);
                }
                let res_walk = scan_content_stream(
                    doc,
                    &form_bytes,
                    form_res,
                    next_depth,
                    nested_gstate,
                    active_forms,
                    state,
                );
                if let Some(obj_id) = obj_id_opt {
                    active_forms.remove(&obj_id);
                }
                res_walk?;
            }
            _ => {}
        }
    }

    Ok(())
}

/// Structural `/Resources /XObject` Form graph walk per page:
/// - Enforces `MAX_FORM_XOBJECT_DEPTH` (16) even on uninvoked deep chains.
/// - Memoizes verified acyclic subtrees so DAGs stay `O(V+E)`.
/// - Caps per-page traversal budget at `MAX_FORM_XOBJECTS_PER_PAGE` (256) so legitimate
///   flat vector diagrams (e.g. 308 leaf icons at depth 2) neither stall preflight nor false-fail.
/// - Rejects self/ancestor cycles when the form's content stream is empty/unreadable (true
///   `Do` invocation cycles are already rejected unconditionally by `scan_content_stream`, while
///   shared `/Resources` dicts in benign PDFs like `qpdf` fixtures do not false-fail).
fn walk_resources_form_graph(
    doc: &Document,
    page_num: u32,
    resources: &Dictionary,
    depth: usize,
    active: &mut HashSet<ObjectId>,
    memo_subtree_depth: &mut HashMap<ObjectId, usize>,
    visited_count: &mut usize,
) -> Result<usize, PdfSafetyError> {
    if depth > MAX_FORM_XOBJECT_DEPTH {
        return Err(PdfSafetyError::FormXObjectTooDeep {
            page: page_num,
            limit: MAX_FORM_XOBJECT_DEPTH,
        });
    }
    let Ok(xobj_entry) = resources.get(b"XObject") else {
        return Ok(0);
    };
    let Some(xobj_dict) = resolve_dict_safe(doc, xobj_entry)? else {
        return Ok(0);
    };

    let mut max_child_height = 0usize;
    for (_, val) in xobj_dict.iter() {
        if *visited_count >= MAX_FORM_XOBJECTS_PER_PAGE {
            break;
        }
        let mut seen_hops = HashSet::new();
        let mut obj_id_opt = None;
        let mut cur = val;
        let mut stream_opt = None;
        for _ in 0..=MAX_REF_HOPS {
            match cur {
                Object::Reference(id) => {
                    if !seen_hops.insert(*id) {
                        return Err(PdfSafetyError::InvalidPageTree);
                    }
                    obj_id_opt = Some(*id);
                    match doc.get_object(*id) {
                        Ok(next) => cur = next,
                        Err(_) => break,
                    }
                }
                Object::Stream(s) => {
                    stream_opt = Some(s);
                    break;
                }
                _ => break,
            }
        }
        let Some(xobj) = stream_opt else {
            continue;
        };
        let is_form = xobj
            .dict
            .get(b"Subtype")
            .and_then(Object::as_name)
            .is_ok_and(|s| s == b"Form");
        if !is_form {
            continue;
        }

        let next_depth = depth + 1;
        if next_depth > MAX_FORM_XOBJECT_DEPTH {
            return Err(PdfSafetyError::FormXObjectTooDeep {
                page: page_num,
                limit: MAX_FORM_XOBJECT_DEPTH,
            });
        }

        if let Some(obj_id) = obj_id_opt {
            if active.contains(&obj_id) {
                // If this form has no non-comment drawing stream of its own (synthetic
                // resource-only cycle), reject; benign shared /Resources dicts on drawing
                // forms that do NOT call `Do` on themselves were already cleared by scan_content_stream.
                if is_effectively_empty_form_stream(xobj) {
                    return Err(PdfSafetyError::CyclicFormXObject { page: page_num });
                }
                continue;
            }
            if let Some(&cached_h) = memo_subtree_depth.get(&obj_id) {
                if next_depth + cached_h > MAX_FORM_XOBJECT_DEPTH {
                    return Err(PdfSafetyError::FormXObjectTooDeep {
                        page: page_num,
                        limit: MAX_FORM_XOBJECT_DEPTH,
                    });
                }
                max_child_height = max_child_height.max(1 + cached_h);
                continue;
            }
        }

        *visited_count += 1;
        if let Some(obj_id) = obj_id_opt {
            active.insert(obj_id);
        }
        let sub_h = if let Ok(sub_res_obj) = xobj.dict.get(b"Resources")
            && let Some(sub_res) = resolve_dict_safe(doc, sub_res_obj)?
        {
            walk_resources_form_graph(
                doc,
                page_num,
                sub_res,
                next_depth,
                active,
                memo_subtree_depth,
                visited_count,
            )?
        } else {
            0
        };
        if let Some(obj_id) = obj_id_opt {
            active.remove(&obj_id);
            memo_subtree_depth.insert(obj_id, sub_h);
        }
        max_child_height = max_child_height.max(1 + sub_h);
    }

    Ok(max_child_height)
}

fn is_effectively_empty_form_stream(xobj: &Stream) -> bool {
    let raw = match xobj.decompressed_content_with_limit(4096) {
        Ok(b) => b,
        Err(_) => xobj.content.clone(),
    };
    raw.iter().all(|b| b.is_ascii_whitespace())
}

#[cfg(test)]
mod tests {
    use super::*;
    use lopdf::dictionary;

    fn build_single_page_doc(
        media_box: Vec<Object>,
        content: Vec<u8>,
        compress: bool,
    ) -> Vec<u8> {
        let mut doc = Document::with_version("1.4");
        let pages_id = doc.new_object_id();
        let mut stream = Stream::new(dictionary! {}, content);
        if compress {
            let _ = stream.compress();
        }
        let content_id = doc.add_object(stream);
        let page_id = doc.add_object(dictionary! {
            "Type" => "Page",
            "Parent" => pages_id,
            "MediaBox" => media_box,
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
        let mut out = Vec::new();
        doc.save_to(&mut out).expect("save pdf");
        out
    }

    #[test]
    fn rejects_q_stack_bomb_and_32mib_stream_bomb() {
        let q_200 = build_single_page_doc(
            vec![0.0.into(), 0.0.into(), 612.0.into(), 792.0.into()],
            b"q\n".repeat(200),
            true,
        );
        let err = preflight_pdf_safety_mem(&q_200).unwrap_err();
        assert!(
            err.to_string().contains("pdf_safety_rejected:")
                && err.to_string().contains("graphics state stack depth"),
            "unexpected err: {err}"
        );

        let q_32mib = build_single_page_doc(
            vec![0.0.into(), 0.0.into(), 612.0.into(), 792.0.into()],
            b"q\n".repeat(16 * 1024 * 1024),
            true,
        );
        let err32 = preflight_pdf_safety_mem(&q_32mib).unwrap_err();
        assert!(
            err32.to_string().contains("pdf_safety_rejected:")
                && err32.to_string().contains("content stream exceeds"),
            "unexpected err32: {err32}"
        );
    }

    #[test]
    fn rejects_499k_tj_font_key_flood_but_allows_normal_pages() {
        let mut raw = Vec::new();
        raw.extend_from_slice(b"BT\n/");
        raw.extend(std::iter::repeat_n(b'F', 4096));
        raw.extend_from_slice(b" 12 Tf\n");
        for _ in 0..499_000 {
            raw.extend_from_slice(b"() Tj\n");
        }
        raw.extend_from_slice(b"ET\n");
        let pdf = build_single_page_doc(
            vec![0.0.into(), 0.0.into(), 612.0.into(), 792.0.into()],
            raw,
            true,
        );
        let err = preflight_pdf_safety_mem(&pdf).unwrap_err();
        assert!(
            err.to_string().contains("pdf_safety_rejected:")
                && err.to_string().contains("text operator count"),
            "unexpected err: {err}"
        );

        let ok_pdf = build_single_page_doc(
            vec![0.0.into(), 0.0.into(), 612.0.into(), 792.0.into()],
            b"BT /F1 12 Tf 72 720 Td (Hello world) Tj ET\n".to_vec(),
            true,
        );
        preflight_pdf_safety_mem(&ok_pdf).expect("normal page must pass preflight");
    }

    #[test]
    fn rejects_giant_mediabox_and_cropbox() {
        let giant_mb = build_single_page_doc(
            vec![0.0.into(), 0.0.into(), 1_000_000.0.into(), 1_000_000.0.into()],
            b"BT /F1 12 Tf (Huge) Tj ET".to_vec(),
            false,
        );
        let err = preflight_pdf_safety_mem(&giant_mb).unwrap_err();
        assert!(
            err.to_string().contains("pdf_safety_rejected:")
                && err.to_string().contains("MediaBox"),
            "unexpected err: {err}"
        );

        // A0 sheet (2384 x 3370 pt, ~34.8 MP at 150 DPI) must PASS cleanly.
        let a0 = build_single_page_doc(
            vec![0.0.into(), 0.0.into(), 2384.0.into(), 3370.0.into()],
            b"BT /F1 12 Tf (A0) Tj ET".to_vec(),
            false,
        );
        preflight_pdf_safety_mem(&a0).expect("A0 sheet must pass preflight");
    }

    #[test]
    fn rejects_deep_and_cyclic_form_xobjects() {
        // 1. 32-deep nested Form XObject chain.
        let mut doc = Document::with_version("1.4");
        let pages_id = doc.new_object_id();
        let mut next_id: Option<ObjectId> = None;
        for depth in (1..=32).rev() {
            let (body, res) = match next_id {
                Some(child) => {
                    let cname = format!("F{}", depth + 1);
                    let mut xdict = Dictionary::new();
                    xdict.set(cname.as_bytes(), child);
                    (
                        format!("/{cname} Do\n").into_bytes(),
                        dictionary! { "XObject" => xdict },
                    )
                }
                None => (b"0 0 10 10 re f\n".to_vec(), dictionary! {}),
            };
            let fid = doc.add_object(Stream::new(
                dictionary! {
                    "Type" => "XObject",
                    "Subtype" => "Form",
                    "BBox" => vec![0.0.into(), 0.0.into(), 100.0.into(), 100.0.into()],
                    "Resources" => res,
                },
                body,
            ));
            next_id = Some(fid);
        }
        let root_form = next_id.unwrap();
        let content_id = doc.add_object(Stream::new(dictionary! {}, b"/F1 Do\n".to_vec()));
        let page_id = doc.add_object(dictionary! {
            "Type" => "Page",
            "Parent" => pages_id,
            "MediaBox" => vec![0.0.into(), 0.0.into(), 612.0.into(), 792.0.into()],
            "Resources" => dictionary! {
                "XObject" => dictionary! { "F1" => root_form }
            },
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
        let cat = doc.add_object(dictionary! { "Type" => "Catalog", "Pages" => pages_id });
        doc.trailer.set("Root", cat);
        let mut deep_bytes = Vec::new();
        doc.save_to(&mut deep_bytes).expect("save deep form pdf");
        let err_deep = preflight_pdf_safety_mem(&deep_bytes).unwrap_err();
        assert!(
            err_deep.to_string().contains("Form XObject nesting depth"),
            "expected deep form error, got: {err_deep}"
        );

        // 2. Direct cyclic self-referencing Form XObject.
        let mut cdoc = Document::with_version("1.4");
        let cpages = cdoc.new_object_id();
        let fself = cdoc.new_object_id();
        cdoc.objects.insert(
            fself,
            Object::Stream(Stream::new(
                dictionary! {
                    "Type" => "XObject",
                    "Subtype" => "Form",
                    "BBox" => vec![0.0.into(), 0.0.into(), 100.0.into(), 100.0.into()],
                    "Resources" => dictionary! {
                        "XObject" => dictionary! { "F1" => fself }
                    },
                },
                b"/F1 Do\n".to_vec(),
            )),
        );
        let ccontent = cdoc.add_object(Stream::new(dictionary! {}, b"/F1 Do\n".to_vec()));
        let cpage = cdoc.add_object(dictionary! {
            "Type" => "Page",
            "Parent" => cpages,
            "MediaBox" => vec![0.0.into(), 0.0.into(), 612.0.into(), 792.0.into()],
            "Resources" => dictionary! {
                "XObject" => dictionary! { "F1" => fself }
            },
            "Contents" => ccontent,
        });
        cdoc.objects.insert(
            cpages,
            Object::Dictionary(dictionary! {
                "Type" => "Pages",
                "Count" => 1i64,
                "Kids" => vec![cpage.into()],
            }),
        );
        let ccat = cdoc.add_object(dictionary! { "Type" => "Catalog", "Pages" => cpages });
        cdoc.trailer.set("Root", ccat);
        let mut cyc_bytes = Vec::new();
        cdoc.save_to(&mut cyc_bytes).expect("save cyclic form pdf");
        let err_cyc = preflight_pdf_safety_mem(&cyc_bytes).unwrap_err();
        assert!(
            err_cyc.to_string().contains("cyclic Form XObject"),
            "expected cyclic form error, got: {err_cyc}"
        );
    }

    #[test]
    fn allows_shared_resources_dict_without_do_cycle() {
        // Matches real-world qpdf/pdfjs fixtures where a Form XObject's /Resources dict
        // includes its own ObjectId alongside images, while its stream never invokes itself.
        let mut doc = Document::with_version("1.4");
        let pages_id = doc.new_object_id();
        let f1 = doc.new_object_id();
        doc.objects.insert(
            f1,
            Object::Stream(Stream::new(
                dictionary! {
                    "Type" => "XObject",
                    "Subtype" => "Form",
                    "BBox" => vec![0.0.into(), 0.0.into(), 100.0.into(), 100.0.into()],
                    "Resources" => dictionary! {
                        "XObject" => dictionary! { "Fx0" => f1 }
                    },
                },
                b"0 0 10 10 re f\n".to_vec(),
            )),
        );
        let content_id = doc.add_object(Stream::new(dictionary! {}, b"/Fx0 Do\n".to_vec()));
        let page_id = doc.add_object(dictionary! {
            "Type" => "Page",
            "Parent" => pages_id,
            "MediaBox" => vec![0.0.into(), 0.0.into(), 612.0.into(), 792.0.into()],
            "Resources" => dictionary! {
                "XObject" => dictionary! { "Fx0" => f1 }
            },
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
        let cat = doc.add_object(dictionary! { "Type" => "Catalog", "Pages" => pages_id });
        doc.trailer.set("Root", cat);
        let mut bytes = Vec::new();
        doc.save_to(&mut bytes).expect("save shared-res pdf");
        preflight_pdf_safety_mem(&bytes)
            .expect("benign shared /Resources without self-Do must pass preflight");
    }
}
