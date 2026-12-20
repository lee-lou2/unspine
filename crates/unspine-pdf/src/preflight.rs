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

/// Per-Form-XObject decompressed stream cap (16 MiB).
/// Empirically audited across 2,897 corpus PDFs / 34,007 pages (v1, v2/dev, layer A/B/C/D):
/// legitimate embedded scientific vector figures reach 11.8 MiB (`arxiv_en_2612_26886v1.pdf` p8),
/// while 32 MiB decompression bombs remain strictly rejected.
pub const MAX_PREFLIGHT_FORM_CONTENT_BYTES: usize = 16 * 1024 * 1024;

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

/// Maximum invoked Form XObject `Do` nesting depth permitted per page.
/// Empirically audited across 2,897 corpus PDFs / 34,007 pages: max actual invoked `Do` depth is 8
/// (`pdfjs_0449_perf_transparency_group_stacks.pdf`; real arXiv max is 7). Capping invoked depth
/// at 24 gives 3× headroom over legitimate PDFs while strictly blocking 32-deep recursive chains.
pub const MAX_FORM_XOBJECT_DEPTH: usize = 24;

/// Maximum distinct Form XObjects invoked per page (`>= 10×` empirical max of 480 across
/// 2,897 corpus PDFs / 34,007 pages; `2612_29145v1.pdf` reaches 480, `GeoTopo` 317).
pub const MAX_FORM_XOBJECTS_PER_PAGE: usize = 8_192;

/// Maximum flat (depth-1) Form XObject `Do` invocations permitted per page (`>= 10×` empirical
/// max of 806 across 2,897 corpus PDFs / 34,007 pages; allows dense scatter-plot markers).
pub const MAX_FORM_XOBJECT_INVOCATIONS_PER_PAGE: usize = 100_000;

/// Maximum expanded nested (depth >= 2) Form XObject `Do` invocations permitted per page.
/// Empirically audited across 2,897 corpus PDFs / 34,007 pages: max legitimate arXiv scatter plot
/// reaches 22,805 (`2612_29218v1.pdf`; `pub_en_arxiv_0009` p8 reaches 12,032), while exponential
/// DAG bombs (e.g. depth-20 2-branch = `2^20` = 1,048,576 calls) are rejected immediately via
/// DAG memoization in `O(V + E)` microseconds.
pub const MAX_FORM_XOBJECT_NESTED_INVOCATIONS_PER_PAGE: usize = 100_000;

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

    #[error("PDF page {page} distinct Form XObject count exceeds safety limit ({limit})")]
    TooManyDistinctFormXObjects { page: u32, limit: usize },

    #[error("PDF page {page} Form XObject invocation count exceeds safety limit ({limit})")]
    TooManyFormXObjects { page: u32, limit: usize },

    #[error(
        "PDF page {page} expanded nested Form XObject invocation count exceeds safety limit ({limit})"
    )]
    TooManyNestedFormXObjects { page: u32, limit: usize },

    #[error("PDF page {page} Form XObject stream exceeds {limit_bytes} byte safety cap")]
    FormStreamTooLarge { page: u32, limit_bytes: usize },

    #[error("PDF contains cyclic or over-deep object/page references")]
    InvalidPageTree,

    #[error("PDF compressed object or stream exceeds safety cap: {detail}")]
    DecompressionBomb { detail: String },
}

impl PdfSafetyError {
    /// Static zero-PII reason slug for operational telemetry and rejection counters.
    pub const fn reason_code(&self) -> &'static str {
        match self {
            Self::ContentStreamTooLarge { .. }
            | Self::DocumentContentTooLarge { .. }
            | Self::TooManyContentStreams { .. }
            | Self::FormStreamTooLarge { .. }
            | Self::DecompressionBomb { .. } => "stream_size",
            Self::GStateStackTooDeep { .. } => "q_stack",
            Self::TooManyOperators { .. } | Self::TooManyTextOperators { .. } => "text_ops",
            Self::GiantPageBox { .. } => "mediabox",
            Self::CyclicFormXObject { .. } => "form_cycle",
            Self::FormXObjectTooDeep { .. } => "form_depth",
            Self::TooManyDistinctFormXObjects { .. }
            | Self::TooManyFormXObjects { .. }
            | Self::TooManyNestedFormXObjects { .. } => "form_invocations",
            Self::InvalidPageTree => "page_tree",
        }
    }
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
    let mut charged_forms: HashSet<ObjectId> = HashSet::new();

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

        // 4. Stream-scan operators, q-stack depth, text-op flood, and Do-invoked Form XObjects
        //    with O(V + E) DAG memoization (blocks cyclic forms, >24-deep chains, and exponential
        //    nested expansion bombs while allowing high-count flat/shallow scatter-plot markers
        //    and ignoring uninvoked cumulative /Resources snapshots).
        let mut scan_state = PageScanState {
            page_num,
            ops_count: 0,
            text_ops: 0,
            flat_form_invocations: 0,
            nested_form_invocations: 0,
            distinct_forms: HashSet::new(),
            remaining_doc_bytes: &mut remaining_doc_bytes,
            charged_forms: &mut charged_forms,
        };
        scan_page_content_stream(doc, &raw_bytes, page_resources, &mut scan_state)?;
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
    flat_form_invocations: usize,
    nested_form_invocations: usize,
    distinct_forms: HashSet<ObjectId>,
    remaining_doc_bytes: &'a mut usize,
    charged_forms: &'a mut HashSet<ObjectId>,
}

/// Memoized execution-tree summary of a verified acyclic Form XObject under a specific
/// effective `/Resources` dictionary pointer.
#[derive(Debug, Default, Clone, Copy)]
struct FormSummary {
    /// Additional Form XObject nesting levels below this form (`0` for leaf forms).
    max_sub_depth: usize,
    /// Peak graphics-state (`q` + child Form save) depth added inside this form's subtree.
    max_gstate_delta: usize,
    /// Total expanded Form XObject `Do` invocations inside this form's subtree (all at depth >= 2).
    nested_do_calls: usize,
    /// Total expanded PDF content operators executed when this form is invoked once.
    expanded_ops: usize,
    /// Total expanded text-showing operators executed when this form is invoked once.
    expanded_text_ops: usize,
}

fn scan_page_content_stream(
    doc: &Document,
    raw_bytes: &[u8],
    page_resources: Option<&Dictionary>,
    state: &mut PageScanState<'_>,
) -> Result<(), PdfSafetyError> {
    let mut gstate_depth = 0usize;
    let mut active_forms: HashSet<ObjectId> = HashSet::new();
    let mut memo: HashMap<(ObjectId, usize), FormSummary> = HashMap::new();

    for op_res in Content::decode_iter(raw_bytes) {
        let Ok(op) = op_res else {
            break;
        };
        state.ops_count = state.ops_count.saturating_add(1);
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
                gstate_depth = gstate_depth.saturating_sub(1);
            }
            "Tj" | "TJ" | "'" | "\"" => {
                state.text_ops = state.text_ops.saturating_add(1);
                if state.text_ops > MAX_PREFLIGHT_TEXT_OPS_PER_PAGE {
                    return Err(PdfSafetyError::TooManyTextOperators {
                        page: state.page_num,
                        limit: MAX_PREFLIGHT_TEXT_OPS_PER_PAGE,
                    });
                }
            }
            "Do" if !op.operands.is_empty() => {
                let (Some(res), Ok(name)) = (page_resources, op.operands[0].as_name()) else {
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

                state.flat_form_invocations = state.flat_form_invocations.saturating_add(1);
                if state.flat_form_invocations > MAX_FORM_XOBJECT_INVOCATIONS_PER_PAGE {
                    return Err(PdfSafetyError::TooManyFormXObjects {
                        page: state.page_num,
                        limit: MAX_FORM_XOBJECT_INVOCATIONS_PER_PAGE,
                    });
                }

                // ISO 32000-1 §8.10.1: Poppler saves/restores graphics state around Form XObjects.
                let nested_gstate = gstate_depth.saturating_add(1);
                let summary = inspect_form_xobject(
                    doc,
                    xobj,
                    obj_id_opt,
                    page_resources,
                    1,
                    nested_gstate,
                    &mut active_forms,
                    &mut memo,
                    state,
                )?;

                state.nested_form_invocations = state
                    .nested_form_invocations
                    .saturating_add(summary.nested_do_calls);
                if state.nested_form_invocations > MAX_FORM_XOBJECT_NESTED_INVOCATIONS_PER_PAGE {
                    return Err(PdfSafetyError::TooManyNestedFormXObjects {
                        page: state.page_num,
                        limit: MAX_FORM_XOBJECT_NESTED_INVOCATIONS_PER_PAGE,
                    });
                }
                state.ops_count = state.ops_count.saturating_add(summary.expanded_ops);
                if state.ops_count > MAX_PREFLIGHT_OPS_PER_PAGE {
                    return Err(PdfSafetyError::TooManyOperators {
                        page: state.page_num,
                        limit: MAX_PREFLIGHT_OPS_PER_PAGE,
                    });
                }
                state.text_ops = state.text_ops.saturating_add(summary.expanded_text_ops);
                if state.text_ops > MAX_PREFLIGHT_TEXT_OPS_PER_PAGE {
                    return Err(PdfSafetyError::TooManyTextOperators {
                        page: state.page_num,
                        limit: MAX_PREFLIGHT_TEXT_OPS_PER_PAGE,
                    });
                }
            }
            _ => {}
        }
    }

    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn inspect_form_xobject(
    doc: &Document,
    xobj: &Stream,
    obj_id_opt: Option<ObjectId>,
    parent_resources: Option<&Dictionary>,
    form_depth: usize,
    entry_gstate: usize,
    active_forms: &mut HashSet<ObjectId>,
    memo: &mut HashMap<(ObjectId, usize), FormSummary>,
    state: &mut PageScanState<'_>,
) -> Result<FormSummary, PdfSafetyError> {
    if let Some(obj_id) = obj_id_opt
        && active_forms.contains(&obj_id)
    {
        return Err(PdfSafetyError::CyclicFormXObject {
            page: state.page_num,
        });
    }
    if form_depth > MAX_FORM_XOBJECT_DEPTH {
        return Err(PdfSafetyError::FormXObjectTooDeep {
            page: state.page_num,
            limit: MAX_FORM_XOBJECT_DEPTH,
        });
    }
    if entry_gstate > MAX_PREFLIGHT_GSTATE_DEPTH {
        return Err(PdfSafetyError::GStateStackTooDeep {
            page: state.page_num,
            depth: entry_gstate,
            limit: MAX_PREFLIGHT_GSTATE_DEPTH,
        });
    }

    let form_res = match xobj.dict.get(b"Resources") {
        Ok(r_obj) => resolve_dict_safe(doc, r_obj)?.or(parent_resources),
        Err(_) => parent_resources,
    };
    let res_key = form_res.map_or(0usize, |r| r as *const Dictionary as usize);

    if let Some(obj_id) = obj_id_opt {
        if let Some(&cached) = memo.get(&(obj_id, res_key)) {
            if form_depth.saturating_add(cached.max_sub_depth) > MAX_FORM_XOBJECT_DEPTH {
                return Err(PdfSafetyError::FormXObjectTooDeep {
                    page: state.page_num,
                    limit: MAX_FORM_XOBJECT_DEPTH,
                });
            }
            let peak_gstate = entry_gstate.saturating_add(cached.max_gstate_delta);
            if peak_gstate > MAX_PREFLIGHT_GSTATE_DEPTH {
                return Err(PdfSafetyError::GStateStackTooDeep {
                    page: state.page_num,
                    depth: peak_gstate,
                    limit: MAX_PREFLIGHT_GSTATE_DEPTH,
                });
            }
            return Ok(cached);
        }
        if state.distinct_forms.insert(obj_id)
            && state.distinct_forms.len() > MAX_FORM_XOBJECTS_PER_PAGE
        {
            return Err(PdfSafetyError::TooManyDistinctFormXObjects {
                page: state.page_num,
                limit: MAX_FORM_XOBJECTS_PER_PAGE,
            });
        }
    }

    let already_charged = obj_id_opt.is_some_and(|id| state.charged_forms.contains(&id));
    let form_limit = if already_charged {
        MAX_PREFLIGHT_FORM_CONTENT_BYTES
    } else {
        MAX_PREFLIGHT_FORM_CONTENT_BYTES.min(*state.remaining_doc_bytes)
    };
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
            if !already_charged && *state.remaining_doc_bytes < MAX_PREFLIGHT_FORM_CONTENT_BYTES {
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
    if !already_charged {
        *state.remaining_doc_bytes = state.remaining_doc_bytes.saturating_sub(form_bytes.len());
        if let Some(obj_id) = obj_id_opt {
            state.charged_forms.insert(obj_id);
        }
    }

    if let Some(obj_id) = obj_id_opt {
        active_forms.insert(obj_id);
    }
    let res = scan_form_body(
        doc,
        &form_bytes,
        form_res,
        form_depth,
        entry_gstate,
        active_forms,
        memo,
        state,
    );
    if let Some(obj_id) = obj_id_opt {
        active_forms.remove(&obj_id);
        if let Ok(summary) = res {
            memo.insert((obj_id, res_key), summary);
        }
    }
    res
}

#[allow(clippy::too_many_arguments)]
fn scan_form_body(
    doc: &Document,
    form_bytes: &[u8],
    form_res: Option<&Dictionary>,
    form_depth: usize,
    entry_gstate: usize,
    active_forms: &mut HashSet<ObjectId>,
    memo: &mut HashMap<(ObjectId, usize), FormSummary>,
    state: &mut PageScanState<'_>,
) -> Result<FormSummary, PdfSafetyError> {
    let mut summary = FormSummary::default();
    let mut rel_gstate = 0usize;

    for op_res in Content::decode_iter(form_bytes) {
        let Ok(op) = op_res else {
            break;
        };
        summary.expanded_ops = summary.expanded_ops.saturating_add(1);
        if state.ops_count.saturating_add(summary.expanded_ops) > MAX_PREFLIGHT_OPS_PER_PAGE {
            return Err(PdfSafetyError::TooManyOperators {
                page: state.page_num,
                limit: MAX_PREFLIGHT_OPS_PER_PAGE,
            });
        }

        match op.operator.as_str() {
            "q" => {
                rel_gstate += 1;
                if rel_gstate > summary.max_gstate_delta {
                    summary.max_gstate_delta = rel_gstate;
                }
                let cur_gstate = entry_gstate.saturating_add(rel_gstate);
                if cur_gstate > MAX_PREFLIGHT_GSTATE_DEPTH {
                    return Err(PdfSafetyError::GStateStackTooDeep {
                        page: state.page_num,
                        depth: cur_gstate,
                        limit: MAX_PREFLIGHT_GSTATE_DEPTH,
                    });
                }
            }
            "Q" => {
                rel_gstate = rel_gstate.saturating_sub(1);
            }
            "Tj" | "TJ" | "'" | "\"" => {
                summary.expanded_text_ops = summary.expanded_text_ops.saturating_add(1);
                if state.text_ops.saturating_add(summary.expanded_text_ops)
                    > MAX_PREFLIGHT_TEXT_OPS_PER_PAGE
                {
                    return Err(PdfSafetyError::TooManyTextOperators {
                        page: state.page_num,
                        limit: MAX_PREFLIGHT_TEXT_OPS_PER_PAGE,
                    });
                }
            }
            "Do" if !op.operands.is_empty() => {
                let (Some(res), Ok(name)) = (form_res, op.operands[0].as_name()) else {
                    continue;
                };
                let Some((child_id, child_xobj)) = lookup_xobject_stream(doc, res, name)? else {
                    continue;
                };
                let is_form = child_xobj
                    .dict
                    .get(b"Subtype")
                    .and_then(Object::as_name)
                    .is_ok_and(|s| s == b"Form");
                if !is_form {
                    continue;
                }

                let child_gstate = entry_gstate.saturating_add(rel_gstate).saturating_add(1);
                let child_sum = inspect_form_xobject(
                    doc,
                    child_xobj,
                    child_id,
                    form_res,
                    form_depth + 1,
                    child_gstate,
                    active_forms,
                    memo,
                    state,
                )?;
                summary.max_sub_depth = summary.max_sub_depth.max(1 + child_sum.max_sub_depth);
                summary.max_gstate_delta = summary.max_gstate_delta.max(
                    rel_gstate
                        .saturating_add(1)
                        .saturating_add(child_sum.max_gstate_delta),
                );
                summary.nested_do_calls = summary
                    .nested_do_calls
                    .saturating_add(1)
                    .saturating_add(child_sum.nested_do_calls);
                if state
                    .nested_form_invocations
                    .saturating_add(summary.nested_do_calls)
                    > MAX_FORM_XOBJECT_NESTED_INVOCATIONS_PER_PAGE
                {
                    return Err(PdfSafetyError::TooManyNestedFormXObjects {
                        page: state.page_num,
                        limit: MAX_FORM_XOBJECT_NESTED_INVOCATIONS_PER_PAGE,
                    });
                }
                summary.expanded_ops = summary.expanded_ops.saturating_add(child_sum.expanded_ops);
                if state.ops_count.saturating_add(summary.expanded_ops) > MAX_PREFLIGHT_OPS_PER_PAGE
                {
                    return Err(PdfSafetyError::TooManyOperators {
                        page: state.page_num,
                        limit: MAX_PREFLIGHT_OPS_PER_PAGE,
                    });
                }
                summary.expanded_text_ops = summary
                    .expanded_text_ops
                    .saturating_add(child_sum.expanded_text_ops);
                if state.text_ops.saturating_add(summary.expanded_text_ops)
                    > MAX_PREFLIGHT_TEXT_OPS_PER_PAGE
                {
                    return Err(PdfSafetyError::TooManyTextOperators {
                        page: state.page_num,
                        limit: MAX_PREFLIGHT_TEXT_OPS_PER_PAGE,
                    });
                }
            }
            _ => {}
        }
    }

    Ok(summary)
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

    #[test]
    fn allows_scatter_plot_markers_and_cumulative_resources_but_rejects_exponential_and_indirect_cycle()
    {
        use std::time::Instant;

        // 1. Flat depth-1 scatter plot: 2,500 flat `/M0 Do` invocations on a page -> PASS.
        {
            let mut doc = Document::with_version("1.4");
            let pages_id = doc.new_object_id();
            let marker_id = doc.add_object(Stream::new(
                dictionary! {
                    "Type" => "XObject",
                    "Subtype" => "Form",
                    "BBox" => vec![0.0.into(), 0.0.into(), 4.0.into(), 4.0.into()],
                },
                b"0 0 2 2 re f\n".to_vec(),
            ));
            let mut page_stream = Vec::with_capacity(2_500 * 32);
            for i in 0..2_500usize {
                let x = (i % 50) * 10;
                let y = (i / 50) * 10;
                page_stream.extend_from_slice(
                    format!("q 1 0 0 1 {x} {y} cm /M0 Do Q\n").as_bytes(),
                );
            }
            let content_id = doc.add_object(Stream::new(dictionary! {}, page_stream));
            let page_id = doc.add_object(dictionary! {
                "Type" => "Page",
                "Parent" => pages_id,
                "MediaBox" => vec![0.0.into(), 0.0.into(), 612.0.into(), 792.0.into()],
                "Resources" => dictionary! {
                    "XObject" => dictionary! { "M0" => marker_id }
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
            doc.save_to(&mut bytes).expect("save flat scatter pdf");
            preflight_pdf_safety_mem(&bytes)
                .expect("2,500 flat depth-1 scatter-plot Form XObject calls must PASS");
        }

        // 2. Depth-2 embedded figure scatter plot (simulates pub_en_arxiv_0009 p8):
        //    Page -> /Fig1 (depth 1) -> 12,500 x /M0 (depth 2 leaf) -> PASS.
        {
            let mut doc = Document::with_version("1.4");
            let pages_id = doc.new_object_id();
            let marker_id = doc.add_object(Stream::new(
                dictionary! {
                    "Type" => "XObject",
                    "Subtype" => "Form",
                    "BBox" => vec![0.0.into(), 0.0.into(), 4.0.into(), 4.0.into()],
                },
                b"0 0 2 2 re f\n".to_vec(),
            ));
            let mut fig_stream = Vec::with_capacity(12_500 * 16);
            for _ in 0..12_500usize {
                fig_stream.extend_from_slice(b"/M0 Do\n");
            }
            let mut fig_obj = Stream::new(
                dictionary! {
                    "Type" => "XObject",
                    "Subtype" => "Form",
                    "BBox" => vec![0.0.into(), 0.0.into(), 500.0.into(), 400.0.into()],
                    "Resources" => dictionary! {
                        "XObject" => dictionary! { "M0" => marker_id }
                    },
                },
                fig_stream,
            );
            let _ = fig_obj.compress();
            let fig_id = doc.add_object(fig_obj);
            let content_id = doc.add_object(Stream::new(dictionary! {}, b"/Fig1 Do\n".to_vec()));
            let page_id = doc.add_object(dictionary! {
                "Type" => "Page",
                "Parent" => pages_id,
                "MediaBox" => vec![0.0.into(), 0.0.into(), 612.0.into(), 792.0.into()],
                "Resources" => dictionary! {
                    "XObject" => dictionary! { "Fig1" => fig_id }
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
            doc.save_to(&mut bytes).expect("save nested scatter pdf");
            preflight_pdf_safety_mem(&bytes)
                .expect("12,500 depth-2 scatter-plot marker calls inside embedded figure must PASS");
        }

        // 3. Cumulative uninvoked /Resources snapshot (simulates pdfjs_0335 / pdfjs_0116):
        //    30 forms RE0..RE29 where each RE_k lists RE0..RE_{k-1} in /Resources but never calls Do -> PASS.
        {
            let mut doc = Document::with_version("1.4");
            let pages_id = doc.new_object_id();
            let mut cumulative = Dictionary::new();
            let mut last_id = None;
            for i in 0..30usize {
                let fid = doc.add_object(Stream::new(
                    dictionary! {
                        "Type" => "XObject",
                        "Subtype" => "Form",
                        "BBox" => vec![0.0.into(), 0.0.into(), 100.0.into(), 100.0.into()],
                        "Resources" => dictionary! {
                            "XObject" => cumulative.clone()
                        },
                    },
                    b"0 0 10 10 re f\n".to_vec(),
                ));
                cumulative.set(format!("RE{i}").as_bytes(), fid);
                last_id = Some(fid);
            }
            let _ = last_id;
            let content_id = doc.add_object(Stream::new(dictionary! {}, b"/RE29 Do\n".to_vec()));
            let page_id = doc.add_object(dictionary! {
                "Type" => "Page",
                "Parent" => pages_id,
                "MediaBox" => vec![0.0.into(), 0.0.into(), 612.0.into(), 792.0.into()],
                "Resources" => dictionary! {
                    "XObject" => cumulative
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
            doc.save_to(&mut bytes).expect("save cumulative res pdf");
            preflight_pdf_safety_mem(&bytes)
                .expect("cumulative uninvoked /Resources snapshot must PASS");
        }

        // 4. Exponential nested Form XObject bomb (depth=20 <= MAX_FORM_XOBJECT_DEPTH, 2 Do per level = 2^20 calls):
        //    MUST be rejected in microseconds via DAG memoization without hanging!
        {
            let mut doc = Document::with_version("1.4");
            let pages_id = doc.new_object_id();
            let mut next_id: Option<ObjectId> = None;
            for depth in (1..=20usize).rev() {
                let (body, res) = match next_id {
                    Some(child) => {
                        let cname = format!("F{}", depth + 1);
                        let mut xdict = Dictionary::new();
                        xdict.set(cname.as_bytes(), child);
                        (
                            format!("/{cname} Do\n/{cname} Do\n").into_bytes(),
                            dictionary! { "XObject" => xdict },
                        )
                    }
                    None => (b"0 0 1 1 re f\n".to_vec(), dictionary! {}),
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
            let mut exp_bytes = Vec::new();
            doc.save_to(&mut exp_bytes).expect("save exponential bomb");
            let t0 = Instant::now();
            let err = preflight_pdf_safety_mem(&exp_bytes)
                .expect_err("depth=20 2^20 exponential Form XObject bomb must be REJECTED");
            assert!(
                t0.elapsed().as_secs_f64() < 1.0,
                "exponential bomb preflight took too long: {:?}",
                t0.elapsed()
            );
            assert!(
                err.to_string().contains("pdf_safety_rejected:")
                    && err.to_string().contains("expanded nested Form XObject"),
                "expected expanded nested Form XObject rejection, got: {err}"
            );
        }

        // 5. Indirect cyclic Form XObject (A -> B -> A) -> REJECT.
        {
            let mut doc = Document::with_version("1.4");
            let pages_id = doc.new_object_id();
            let fa = doc.new_object_id();
            let fb = doc.new_object_id();
            doc.objects.insert(
                fa,
                Object::Stream(Stream::new(
                    dictionary! {
                        "Type" => "XObject",
                        "Subtype" => "Form",
                        "BBox" => vec![0.0.into(), 0.0.into(), 100.0.into(), 100.0.into()],
                        "Resources" => dictionary! { "XObject" => dictionary! { "FB" => fb } },
                    },
                    b"/FB Do\n".to_vec(),
                )),
            );
            doc.objects.insert(
                fb,
                Object::Stream(Stream::new(
                    dictionary! {
                        "Type" => "XObject",
                        "Subtype" => "Form",
                        "BBox" => vec![0.0.into(), 0.0.into(), 100.0.into(), 100.0.into()],
                        "Resources" => dictionary! { "XObject" => dictionary! { "FA" => fa } },
                    },
                    b"/FA Do\n".to_vec(),
                )),
            );
            let content_id = doc.add_object(Stream::new(dictionary! {}, b"/FA Do\n".to_vec()));
            let page_id = doc.add_object(dictionary! {
                "Type" => "Page",
                "Parent" => pages_id,
                "MediaBox" => vec![0.0.into(), 0.0.into(), 612.0.into(), 792.0.into()],
                "Resources" => dictionary! { "XObject" => dictionary! { "FA" => fa } },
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
            let mut cyc_bytes = Vec::new();
            doc.save_to(&mut cyc_bytes).expect("save indirect cycle");
            let err = preflight_pdf_safety_mem(&cyc_bytes)
                .expect_err("indirect A -> B -> A Form XObject cycle must be REJECTED");
            assert!(
                err.to_string().contains("cyclic Form XObject"),
                "expected cyclic Form XObject error, got: {err}"
            );
        }
    }
}
