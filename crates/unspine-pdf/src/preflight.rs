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
use std::process::Command;
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, UNIX_EPOCH};

use lopdf::content::Content;
use lopdf::{DecompressError, Dictionary, Document, Object, ObjectId, Stream};
use sha2::{Digest, Sha256};
use thiserror::Error;
use unspine_core::AppError;

use crate::inspect::{
    MAX_GSTATE_DEPTH, MAX_OPS_PER_PAGE, count_pdf_pages_mem, inspect_load_options,
};
use crate::render::{
    SyncSemaphore, run_bounded_command_with_mem, sanitize_child_stderr, strip_invalid_pdf_prefix,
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

/// Default per-child virtual address space limit for isolated PDF preflight (512 MiB, Linux).
pub const DEFAULT_PREFLIGHT_MAX_MEM_MB: u64 = 512;

/// Default wall-clock timeout for isolated PDF preflight (15 seconds).
pub const DEFAULT_PREFLIGHT_TIMEOUT_SECS: u64 = 15;

/// Document-wide total decompressed `/ObjStm` byte cap across all object streams (16 MiB).
pub const MAX_TOTAL_OBJSTM_DECOMPRESS_BYTES: usize = 16 * 1024 * 1024;

/// Maximum elements allowed in a single PDF `[...]` array outside stream payloads.
pub const MAX_PDF_ARRAY_ELEMENTS: usize = 200_000;

/// Maximum cumulative elements allowed across all PDF `[...]` arrays outside stream payloads.
pub const MAX_PDF_TOTAL_ARRAY_ELEMENTS: usize = 1_000_000;

/// Maximum entries allowed in a single PDF `<<...>>` dictionary outside stream payloads.
pub const MAX_PDF_DICT_ENTRIES: usize = 200_000;

/// Maximum nested container (`[` / `<<`) depth permitted during pre-parse scanning.
pub const MAX_PDF_CONTAINER_DEPTH: usize = 128;

/// Maximum file/stdin size buffered for pre-parse raw byte scanning (128 MiB).
pub const MAX_PREFLIGHT_RAW_SCAN_FILE_BYTES: u64 = 128 * 1024 * 1024;

/// Limits governing isolated child-process PDF preflight and pre-parse byte scanning.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PdfPreflightLimits {
    /// Per-child virtual address space limit in bytes (enforced via `RLIMIT_AS` on Linux).
    pub max_mem_bytes: Option<u64>,
    /// Wall-clock timeout for the isolated preflight child process.
    pub timeout: Duration,
    /// Document-wide total decompressed `/ObjStm` byte cap.
    pub max_total_objstm_bytes: usize,
    /// Maximum elements permitted in any single PDF `[...]` array outside streams.
    pub max_single_array_elements: usize,
    /// Maximum cumulative elements permitted across all PDF `[...]` arrays outside streams.
    pub max_total_array_elements: usize,
    /// Maximum entries permitted in any single PDF `<<...>>` dictionary outside streams.
    pub max_single_dict_entries: usize,
}

impl Default for PdfPreflightLimits {
    fn default() -> Self {
        Self {
            max_mem_bytes: Some(DEFAULT_PREFLIGHT_MAX_MEM_MB * 1024 * 1024),
            timeout: Duration::from_secs(DEFAULT_PREFLIGHT_TIMEOUT_SECS),
            max_total_objstm_bytes: MAX_TOTAL_OBJSTM_DECOMPRESS_BYTES,
            max_single_array_elements: MAX_PDF_ARRAY_ELEMENTS,
            max_total_array_elements: MAX_PDF_TOTAL_ARRAY_ELEMENTS,
            max_single_dict_entries: MAX_PDF_DICT_ENTRIES,
        }
    }
}

const MAX_PREFLIGHT_CONCURRENT_PROCS: usize = 4;
const MAX_PREFLIGHT_STDOUT_BYTES: usize = 64 * 1024;
const MAX_PREFLIGHT_DICT_SLICE_BYTES: usize = 64 * 1024;
const MAX_PREFLIGHT_DICT_PARSE_DEPTH: usize = 8;

static PREFLIGHT_CONCURRENCY_SEMAPHORE: LazyLock<SyncSemaphore> =
    LazyLock::new(|| SyncSemaphore::new(MAX_PREFLIGHT_CONCURRENT_PROCS));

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
    let meta = std::fs::metadata(pdf_path)?;
    if meta.len() <= MAX_PREFLIGHT_RAW_SCAN_FILE_BYTES {
        let bytes = std::fs::read(pdf_path)?;
        preflight_scan_raw_pdf_bytes(&bytes, &PdfPreflightLimits::default())
            .map_err(AppError::from)?;
        return match Document::load_mem_with_options(&bytes, inspect_load_options()) {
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
        };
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
    preflight_scan_raw_pdf_bytes(bytes, &PdfPreflightLimits::default()).map_err(AppError::from)?;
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

/// Worker entrypoint invoked by the hidden `unspine __preflight-pdf <path>` child subprocess.
///
/// Pass `"-"` to read PDF bytes from stdin (bounded by `MAX_PREFLIGHT_RAW_SCAN_FILE_BYTES`),
/// or a filesystem path to validate and count pages from disk.
pub fn run_preflight_worker_stdin_or_path(path: &Path) -> Result<u32, AppError> {
    if path == Path::new("-") {
        let mut bytes = Vec::new();
        let cap = MAX_PREFLIGHT_RAW_SCAN_FILE_BYTES.saturating_add(1);
        std::io::stdin().take(cap).read_to_end(&mut bytes)?;
        if bytes.len() as u64 > MAX_PREFLIGHT_RAW_SCAN_FILE_BYTES {
            return Err(PdfSafetyError::DecompressionBomb {
                detail: format!(
                    "preflight input exceeds {} byte safety cap",
                    MAX_PREFLIGHT_RAW_SCAN_FILE_BYTES
                ),
            }
            .into());
        }
        return count_pdf_pages_mem(&bytes);
    }
    if !path.exists() {
        return Err(AppError::InvalidPdf(format!(
            "file does not exist: {}",
            path.display()
        )));
    }
    let meta = std::fs::metadata(path)?;
    if meta.len() <= MAX_PREFLIGHT_RAW_SCAN_FILE_BYTES {
        let bytes = std::fs::read(path)?;
        return count_pdf_pages_mem(&bytes);
    }
    preflight_pdf_safety(path)?;
    match Document::load_with_options(path, inspect_load_options()) {
        Ok(doc) => {
            let pages = doc.get_pages().len() as u32;
            if pages > 0 {
                return Ok(pages);
            }
        }
        Err(err) => {
            if let Some(safety) = classify_lopdf_load_error(&err) {
                return Err(safety.into());
            }
        }
    }
    Err(AppError::InvalidPdf(
        "could not determine PDF page count; file may be corrupted or encrypted".into(),
    ))
}

/// Run PDF structural preflight and page counting inside a dedicated child subprocess
/// (`<exe> __preflight-pdf -- <path>`) capped with `RLIMIT_AS` (on Linux) and a wall timeout.
///
/// The child writes the positive `u32` page count to stdout on exit code 0, or a diagnostic
/// message to stderr on non-zero exit. Any crash, OOM/signal kill, timeout, or malformed
/// stdout is rejected as `AppError::InvalidPdf`.
pub fn preflight_and_count_pdf_isolated(
    path: &Path,
    limits: &PdfPreflightLimits,
    exe_path: Option<&Path>,
) -> Result<u32, AppError> {
    if !path.exists() {
        return Err(AppError::InvalidPdf(format!(
            "file does not exist: {}",
            path.display()
        )));
    }
    let exe = match exe_path {
        Some(p) => p.to_path_buf(),
        None => std::env::current_exe().map_err(|e| {
            AppError::InvalidPdf(format!(
                "pdf_safety_rejected: failed to locate preflight executable: {e}"
            ))
        })?,
    };
    let mut cmd = Command::new(exe);
    cmd.arg("__preflight-pdf").arg("--").arg(path);
    let out = run_bounded_command_with_mem(
        &mut cmd,
        &PREFLIGHT_CONCURRENCY_SEMAPHORE,
        limits.max_mem_bytes,
        limits.timeout,
        MAX_PREFLIGHT_STDOUT_BYTES,
        "pdf-preflight",
    )
    .map_err(|err| {
        let msg = err.to_string();
        if msg.contains("pdf_safety_rejected:") || msg.contains("pdf_resource_limit:") {
            err
        } else {
            let inner = match err {
                AppError::InvalidPdf(s) => strip_invalid_pdf_prefix(&s).to_string(),
                other => other.to_string(),
            };
            AppError::InvalidPdf(format!("pdf_safety_rejected: {inner}"))
        }
    })?;
    if !out.status.success() {
        let brief = sanitize_child_stderr(&out.stderr, 240);
        if let Some(idx) = [
            brief.find("pdf_safety_rejected:"),
            brief.find("pdf_resource_limit:"),
        ]
        .into_iter()
        .flatten()
        .min()
        {
            return Err(AppError::InvalidPdf(brief[idx..].to_string()));
        }
        let detail = if brief.is_empty() {
            format!("exit status {}", out.status)
        } else {
            brief
        };
        return Err(AppError::InvalidPdf(format!(
            "pdf_safety_rejected: isolated preflight failed: {detail}"
        )));
    }
    let stdout = String::from_utf8_lossy(&out.stdout);
    let pages = stdout.trim().parse::<u32>().map_err(|_| {
        AppError::InvalidPdf(
            "pdf_safety_rejected: isolated preflight returned invalid page count".into(),
        )
    })?;
    if pages == 0 {
        return Err(AppError::InvalidPdf(
            "could not determine PDF page count; file may be corrupted or encrypted".into(),
        ));
    }
    Ok(pages)
}

#[derive(Debug, Clone, Copy)]
enum ContainerFrame {
    Array {
        elem_count: usize,
    },
    Dict {
        start_offset: usize,
        token_count: usize,
    },
}

/// Pre-parse raw PDF bytes and decompressed `/ObjStm` streams BEFORE `lopdf::Document::load_*`
/// can materialize millions of `Object`s in memory.
///
/// Enforces:
/// - Document-wide cumulative decompressed `/ObjStm` byte cap (`max_total_objstm_bytes`)
/// - Per-array and cumulative array element caps outside stream payloads
/// - Per-dictionary entry cap outside stream payloads
/// - Maximum container nesting depth (`MAX_PDF_CONTAINER_DEPTH`)
pub(crate) fn preflight_scan_raw_pdf_bytes(
    bytes: &[u8],
    limits: &PdfPreflightLimits,
) -> Result<(), PdfSafetyError> {
    let mut stack: Vec<ContainerFrame> = Vec::new();
    let mut last_dict_slice: Option<&[u8]> = None;
    let mut remaining_objstm_bytes = limits.max_total_objstm_bytes;
    let mut total_array_elems = 0usize;
    let mut i = 0usize;

    while i < bytes.len() {
        let b = bytes[i];
        if is_pdf_whitespace(b) {
            i += 1;
            continue;
        }
        if b == b'%' {
            i = skip_pdf_comment(bytes, i);
            continue;
        }
        if b == b'(' {
            record_container_token(&mut stack, limits, &mut total_array_elems)?;
            i = skip_pdf_literal_string(bytes, i);
            continue;
        }
        if b == b'<' {
            if bytes.get(i + 1) == Some(&b'<') {
                record_container_token(&mut stack, limits, &mut total_array_elems)?;
                if stack.len() >= MAX_PDF_CONTAINER_DEPTH {
                    return Err(PdfSafetyError::DecompressionBomb {
                        detail: format!(
                            "PDF container nesting depth exceeds {MAX_PDF_CONTAINER_DEPTH}"
                        ),
                    });
                }
                stack.push(ContainerFrame::Dict {
                    start_offset: i,
                    token_count: 0,
                });
                i += 2;
            } else {
                record_container_token(&mut stack, limits, &mut total_array_elems)?;
                i = skip_pdf_hex_string(bytes, i);
            }
            continue;
        }
        if b == b'>' && bytes.get(i + 1) == Some(&b'>') {
            if let Some(ContainerFrame::Dict { start_offset, .. }) = stack.last().copied() {
                stack.pop();
                if stack.is_empty() {
                    last_dict_slice = Some(&bytes[start_offset..i + 2]);
                }
            }
            i += 2;
            continue;
        }
        if b == b'[' {
            record_container_token(&mut stack, limits, &mut total_array_elems)?;
            if stack.len() >= MAX_PDF_CONTAINER_DEPTH {
                return Err(PdfSafetyError::DecompressionBomb {
                    detail: format!(
                        "PDF container nesting depth exceeds {MAX_PDF_CONTAINER_DEPTH}"
                    ),
                });
            }
            stack.push(ContainerFrame::Array { elem_count: 0 });
            i += 1;
            continue;
        }
        if b == b']' {
            if matches!(stack.last(), Some(ContainerFrame::Array { .. })) {
                stack.pop();
            }
            i += 1;
            continue;
        }
        if b == b'/' {
            record_container_token(&mut stack, limits, &mut total_array_elems)?;
            i = skip_pdf_name(bytes, i);
            continue;
        }

        // Top-level `stream` keyword immediately following a stream dictionary.
        if stack.is_empty()
            && let Some(dict_bytes) = last_dict_slice
            && let Some(stream_start) = match_stream_keyword(bytes, i)
        {
            last_dict_slice = None;
            let (is_objstm, parsed_dict, direct_len) = inspect_stream_dict_header(dict_bytes)?;
            let (stream_end, next_i) = locate_stream_end(bytes, stream_start, direct_len);
            if is_objstm {
                let raw_stream = &bytes[stream_start..stream_end];
                if remaining_objstm_bytes == 0 {
                    return Err(PdfSafetyError::DecompressionBomb {
                        detail: format!(
                            "document decompressed ObjStm total exceeds {} byte safety cap",
                            limits.max_total_objstm_bytes
                        ),
                    });
                }
                if let Some(dict) = parsed_dict {
                    let has_filter = dict.get(b"Filter").is_ok();
                    if !has_filter {
                        if raw_stream.len() > remaining_objstm_bytes {
                            return Err(PdfSafetyError::DecompressionBomb {
                                detail: format!(
                                    "document decompressed ObjStm total exceeds {} byte safety cap",
                                    limits.max_total_objstm_bytes
                                ),
                            });
                        }
                        remaining_objstm_bytes -= raw_stream.len();
                        scan_pdf_token_stream(raw_stream, limits, &mut total_array_elems)?;
                    } else {
                        let stream = Stream::new(dict, raw_stream.to_vec());
                        match stream.get_plain_content_with_limit(remaining_objstm_bytes) {
                            Ok(decoded) => {
                                remaining_objstm_bytes =
                                    remaining_objstm_bytes.saturating_sub(decoded.len());
                                scan_pdf_token_stream(&decoded, limits, &mut total_array_elems)?;
                            }
                            Err(lopdf::Error::Decompress(
                                DecompressError::MemoryLimitExceeded { .. }
                                | DecompressError::TooManyFilters { .. },
                            )) => {
                                return Err(PdfSafetyError::DecompressionBomb {
                                    detail: format!(
                                        "document decompressed ObjStm total exceeds {} byte safety cap",
                                        limits.max_total_objstm_bytes
                                    ),
                                });
                            }
                            Err(_) => {
                                // Encrypted or malformed non-bomb ObjStm; isolated child RLIMIT_AS
                                // still protects against memory amplification during load.
                            }
                        }
                    }
                }
            }
            i = next_i;
            continue;
        }

        // Regular token (number, keyword, indirect ref token, etc.).
        record_container_token(&mut stack, limits, &mut total_array_elems)?;
        i += 1;
        while i < bytes.len() && !is_pdf_whitespace(bytes[i]) && !is_pdf_delimiter(bytes[i]) {
            i += 1;
        }
    }

    Ok(())
}

/// Scan a decompressed `/ObjStm` body for array/dict element floods and deep nesting.
fn scan_pdf_token_stream(
    bytes: &[u8],
    limits: &PdfPreflightLimits,
    total_array_elems: &mut usize,
) -> Result<(), PdfSafetyError> {
    let mut stack: Vec<ContainerFrame> = Vec::new();
    let mut i = 0usize;

    while i < bytes.len() {
        let b = bytes[i];
        if is_pdf_whitespace(b) {
            i += 1;
            continue;
        }
        if b == b'%' {
            i = skip_pdf_comment(bytes, i);
            continue;
        }
        if b == b'(' {
            record_container_token(&mut stack, limits, total_array_elems)?;
            i = skip_pdf_literal_string(bytes, i);
            continue;
        }
        if b == b'<' {
            if bytes.get(i + 1) == Some(&b'<') {
                record_container_token(&mut stack, limits, total_array_elems)?;
                if stack.len() >= MAX_PDF_CONTAINER_DEPTH {
                    return Err(PdfSafetyError::DecompressionBomb {
                        detail: format!(
                            "PDF container nesting depth exceeds {MAX_PDF_CONTAINER_DEPTH}"
                        ),
                    });
                }
                stack.push(ContainerFrame::Dict {
                    start_offset: i,
                    token_count: 0,
                });
                i += 2;
            } else {
                record_container_token(&mut stack, limits, total_array_elems)?;
                i = skip_pdf_hex_string(bytes, i);
            }
            continue;
        }
        if b == b'>' && bytes.get(i + 1) == Some(&b'>') {
            if matches!(stack.last(), Some(ContainerFrame::Dict { .. })) {
                stack.pop();
            }
            i += 2;
            continue;
        }
        if b == b'[' {
            record_container_token(&mut stack, limits, total_array_elems)?;
            if stack.len() >= MAX_PDF_CONTAINER_DEPTH {
                return Err(PdfSafetyError::DecompressionBomb {
                    detail: format!(
                        "PDF container nesting depth exceeds {MAX_PDF_CONTAINER_DEPTH}"
                    ),
                });
            }
            stack.push(ContainerFrame::Array { elem_count: 0 });
            i += 1;
            continue;
        }
        if b == b']' {
            if matches!(stack.last(), Some(ContainerFrame::Array { .. })) {
                stack.pop();
            }
            i += 1;
            continue;
        }
        if b == b'/' {
            record_container_token(&mut stack, limits, total_array_elems)?;
            i = skip_pdf_name(bytes, i);
            continue;
        }

        record_container_token(&mut stack, limits, total_array_elems)?;
        i += 1;
        while i < bytes.len() && !is_pdf_whitespace(bytes[i]) && !is_pdf_delimiter(bytes[i]) {
            i += 1;
        }
    }

    Ok(())
}

fn record_container_token(
    stack: &mut [ContainerFrame],
    limits: &PdfPreflightLimits,
    total_array_elems: &mut usize,
) -> Result<(), PdfSafetyError> {
    let Some(frame) = stack.last_mut() else {
        return Ok(());
    };
    match frame {
        ContainerFrame::Array { elem_count } => {
            *elem_count = elem_count.saturating_add(1);
            *total_array_elems = total_array_elems.saturating_add(1);
            if *elem_count > limits.max_single_array_elements {
                return Err(PdfSafetyError::DecompressionBomb {
                    detail: format!(
                        "PDF array exceeds {} element safety cap",
                        limits.max_single_array_elements
                    ),
                });
            }
            if *total_array_elems > limits.max_total_array_elements {
                return Err(PdfSafetyError::DecompressionBomb {
                    detail: format!(
                        "PDF document total array elements exceed {} safety cap",
                        limits.max_total_array_elements
                    ),
                });
            }
        }
        ContainerFrame::Dict { token_count, .. } => {
            *token_count = token_count.saturating_add(1);
            if *token_count > limits.max_single_dict_entries.saturating_mul(2) {
                return Err(PdfSafetyError::DecompressionBomb {
                    detail: format!(
                        "PDF dictionary exceeds {} entry safety cap",
                        limits.max_single_dict_entries
                    ),
                });
            }
        }
    }
    Ok(())
}

fn is_pdf_whitespace(b: u8) -> bool {
    matches!(b, 0x00 | 0x09 | 0x0A | 0x0C | 0x0D | 0x20)
}

fn is_pdf_delimiter(b: u8) -> bool {
    matches!(
        b,
        b'(' | b')' | b'<' | b'>' | b'[' | b']' | b'{' | b'}' | b'/' | b'%'
    )
}

fn skip_pdf_comment(bytes: &[u8], mut i: usize) -> usize {
    while i < bytes.len() && !matches!(bytes[i], b'\r' | b'\n') {
        i += 1;
    }
    i
}

fn skip_pdf_literal_string(bytes: &[u8], start: usize) -> usize {
    let mut i = start + 1;
    let mut depth = 1usize;
    while i < bytes.len() && depth > 0 {
        match bytes[i] {
            b'\\' => i = (i + 2).min(bytes.len()),
            b'(' => {
                depth += 1;
                i += 1;
            }
            b')' => {
                depth -= 1;
                i += 1;
            }
            _ => i += 1,
        }
    }
    i
}

fn skip_pdf_hex_string(bytes: &[u8], start: usize) -> usize {
    let mut i = start + 1;
    while i < bytes.len() && bytes[i] != b'>' {
        i += 1;
    }
    (i + 1).min(bytes.len())
}

fn skip_pdf_name(bytes: &[u8], start: usize) -> usize {
    let mut i = start + 1;
    while i < bytes.len() && !is_pdf_whitespace(bytes[i]) && !is_pdf_delimiter(bytes[i]) {
        i += 1;
    }
    i
}

fn match_stream_keyword(bytes: &[u8], start: usize) -> Option<usize> {
    if !bytes[start..].starts_with(b"stream") {
        return None;
    }
    let mut j = start + 6;
    while j < bytes.len() && matches!(bytes[j], b' ' | b'\t') {
        j += 1;
    }
    if bytes.get(j) == Some(&b'\r') {
        if bytes.get(j + 1) == Some(&b'\n') {
            Some(j + 2)
        } else {
            Some(j + 1)
        }
    } else if bytes.get(j) == Some(&b'\n') {
        Some(j + 1)
    } else {
        None
    }
}

fn contains_subslice(haystack: &[u8], needle: &[u8]) -> bool {
    !needle.is_empty() && haystack.windows(needle.len()).any(|w| w == needle)
}

fn inspect_stream_dict_header(
    dict_bytes: &[u8],
) -> Result<(bool, Option<Dictionary>, Option<usize>), PdfSafetyError> {
    let maybe_objstm = contains_subslice(dict_bytes, b"ObjStm")
        || (contains_subslice(dict_bytes, b"/Type") && dict_bytes.contains(&b'#'));
    if maybe_objstm {
        if dict_bytes.len() > MAX_PREFLIGHT_DICT_SLICE_BYTES {
            return Err(PdfSafetyError::DecompressionBomb {
                detail: "ObjStm stream dictionary exceeds 64 KiB safety cap".into(),
            });
        }
        if let Some(dict) = parse_pdf_dict_slice(dict_bytes) {
            let is_objstm = dict
                .get(b"Type")
                .and_then(Object::as_name)
                .is_ok_and(|n| n == b"ObjStm");
            let direct_len = dict
                .get(b"Length")
                .and_then(Object::as_i64)
                .ok()
                .and_then(|v| usize::try_from(v).ok());
            return Ok((is_objstm, Some(dict), direct_len));
        }
    }
    let direct_len = extract_direct_length_fast(dict_bytes);
    Ok((false, None, direct_len))
}

fn extract_direct_length_fast(dict_bytes: &[u8]) -> Option<usize> {
    let mut pos = 0usize;
    while pos < dict_bytes.len() {
        let rel = dict_bytes[pos..].windows(7).position(|w| w == b"/Length")?;
        let after = pos + rel + 7;
        if let Some(&b) = dict_bytes.get(after)
            && !is_pdf_whitespace(b)
            && !is_pdf_delimiter(b)
        {
            pos = after;
            continue;
        }
        let mut cursor = DictCursor {
            bytes: dict_bytes,
            pos: after,
        };
        cursor.skip_ws_comments();
        let val = cursor.read_value(0)?;
        return match val {
            Object::Integer(n) => usize::try_from(n).ok(),
            _ => None,
        };
    }
    None
}

fn locate_stream_end(
    bytes: &[u8],
    stream_start: usize,
    direct_len: Option<usize>,
) -> (usize, usize) {
    if let Some(len) = direct_len
        && let Some(candidate_end) = stream_start.checked_add(len)
        && candidate_end <= bytes.len()
    {
        let mut j = candidate_end;
        while j < bytes.len() && is_pdf_whitespace(bytes[j]) {
            j += 1;
        }
        if bytes[j..].starts_with(b"endstream")
            && bytes
                .get(j + 9)
                .is_none_or(|&b| is_pdf_whitespace(b) || is_pdf_delimiter(b))
        {
            return (candidate_end, j + 9);
        }
    }
    // Fallback when `/Length` is indirect, omitted, or incorrect.
    let needle = b"endstream";
    let mut pos = stream_start;
    while pos + needle.len() <= bytes.len() {
        let Some(rel) = bytes[pos..].windows(needle.len()).position(|w| w == needle) else {
            break;
        };
        let hit = pos + rel;
        let prev_ok = hit == stream_start || is_pdf_whitespace(bytes[hit - 1]);
        let next_ok = bytes
            .get(hit + needle.len())
            .is_none_or(|&b| is_pdf_whitespace(b) || is_pdf_delimiter(b));
        if prev_ok && next_ok {
            let mut end = hit;
            if end > stream_start && bytes[end - 1] == b'\n' {
                end -= 1;
                if end > stream_start && bytes[end - 1] == b'\r' {
                    end -= 1;
                }
            } else if end > stream_start && bytes[end - 1] == b'\r' {
                end -= 1;
            }
            return (end, hit + needle.len());
        }
        pos = hit + 1;
    }
    (bytes.len(), bytes.len())
}

struct DictCursor<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> DictCursor<'a> {
    fn skip_ws_comments(&mut self) {
        while self.pos < self.bytes.len() {
            let b = self.bytes[self.pos];
            if is_pdf_whitespace(b) {
                self.pos += 1;
            } else if b == b'%' {
                self.pos = skip_pdf_comment(self.bytes, self.pos);
            } else {
                break;
            }
        }
    }

    fn read_name(&mut self) -> Option<Vec<u8>> {
        if self.bytes.get(self.pos) != Some(&b'/') {
            return None;
        }
        self.pos += 1;
        let mut out = Vec::new();
        while self.pos < self.bytes.len() {
            let b = self.bytes[self.pos];
            if is_pdf_whitespace(b) || is_pdf_delimiter(b) {
                break;
            }
            if b == b'#'
                && let (Some(&hi), Some(&lo)) =
                    (self.bytes.get(self.pos + 1), self.bytes.get(self.pos + 2))
                && let (Some(h), Some(l)) = (hex_nibble(hi), hex_nibble(lo))
            {
                out.push((h << 4) | l);
                self.pos += 3;
                continue;
            }
            out.push(b);
            self.pos += 1;
        }
        Some(out)
    }

    fn read_token(&mut self) -> Option<&'a [u8]> {
        self.skip_ws_comments();
        let start = self.pos;
        while self.pos < self.bytes.len()
            && !is_pdf_whitespace(self.bytes[self.pos])
            && !is_pdf_delimiter(self.bytes[self.pos])
        {
            self.pos += 1;
        }
        (self.pos > start).then_some(&self.bytes[start..self.pos])
    }

    fn read_dict(&mut self, depth: usize) -> Option<Dictionary> {
        if depth > MAX_PREFLIGHT_DICT_PARSE_DEPTH {
            return None;
        }
        self.skip_ws_comments();
        if !self.bytes[self.pos..].starts_with(b"<<") {
            return None;
        }
        self.pos += 2;
        let mut dict = Dictionary::new();
        for _ in 0..512 {
            self.skip_ws_comments();
            if self.bytes[self.pos..].starts_with(b">>") {
                self.pos += 2;
                return Some(dict);
            }
            let key = self.read_name()?;
            let val = self.read_value(depth + 1)?;
            dict.set(key, val);
        }
        None
    }

    fn read_value(&mut self, depth: usize) -> Option<Object> {
        if depth > MAX_PREFLIGHT_DICT_PARSE_DEPTH {
            return None;
        }
        self.skip_ws_comments();
        let &b = self.bytes.get(self.pos)?;
        if b == b'/' {
            return self.read_name().map(Object::Name);
        }
        if b == b'<' {
            if self.bytes.get(self.pos + 1) == Some(&b'<') {
                return self.read_dict(depth + 1).map(Object::Dictionary);
            }
            self.pos = skip_pdf_hex_string(self.bytes, self.pos);
            return Some(Object::Null);
        }
        if b == b'(' {
            self.pos = skip_pdf_literal_string(self.bytes, self.pos);
            return Some(Object::Null);
        }
        if b == b'[' {
            self.pos += 1;
            let mut items = Vec::new();
            for _ in 0..256 {
                self.skip_ws_comments();
                if self.bytes.get(self.pos) == Some(&b']') {
                    self.pos += 1;
                    return Some(Object::Array(items));
                }
                items.push(self.read_value(depth + 1)?);
            }
            return None;
        }
        let tok = self.read_token()?;
        let tok_str = std::str::from_utf8(tok).ok()?;
        match tok_str {
            "true" => Some(Object::Boolean(true)),
            "false" => Some(Object::Boolean(false)),
            "null" => Some(Object::Null),
            _ => {
                if let Ok(n) = tok_str.parse::<i64>() {
                    // Distinguish direct integers from indirect references (`N G R`).
                    let saved = self.pos;
                    if let (Some(gen_tok), Some(r_tok)) = (self.read_token(), self.read_token())
                        && r_tok == b"R"
                        && let (Ok(obj_num), Ok(gen_num)) = (
                            u32::try_from(n),
                            std::str::from_utf8(gen_tok)
                                .ok()
                                .and_then(|s| s.parse::<u16>().ok())
                                .ok_or(()),
                        )
                    {
                        return Some(Object::Reference((obj_num, gen_num)));
                    }
                    self.pos = saved;
                    Some(Object::Integer(n))
                } else if let Ok(r) = tok_str.parse::<f64>() {
                    Some(Object::Real(r))
                } else {
                    Some(Object::Null)
                }
            }
        }
    }
}

fn parse_pdf_dict_slice(slice: &[u8]) -> Option<Dictionary> {
    let mut cursor = DictCursor {
        bytes: slice,
        pos: 0,
    };
    cursor.read_dict(0)
}

fn hex_nibble(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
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

fn check_page_boxes(
    doc: &Document,
    page_num: u32,
    page_id: ObjectId,
) -> Result<(), PdfSafetyError> {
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
                    width_pt: if w.is_finite() {
                        w.round() as u64
                    } else {
                        u64::MAX
                    },
                    height_pt: if h.is_finite() {
                        h.round() as u64
                    } else {
                        u64::MAX
                    },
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
            DecompressError::MemoryLimitExceeded { .. } | DecompressError::TooManyFilters { .. },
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

    fn build_single_page_doc(media_box: Vec<Object>, content: Vec<u8>, compress: bool) -> Vec<u8> {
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
            vec![
                0.0.into(),
                0.0.into(),
                1_000_000.0.into(),
                1_000_000.0.into(),
            ],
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
                page_stream
                    .extend_from_slice(format!("q 1 0 0 1 {x} {y} cm /M0 Do Q\n").as_bytes());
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
            preflight_pdf_safety_mem(&bytes).expect(
                "12,500 depth-2 scatter-plot marker calls inside embedded figure must PASS",
            );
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

    #[test]
    fn raw_scanner_enforces_array_dict_and_depth_caps_with_tiny_inputs() {
        let small = PdfPreflightLimits {
            max_total_objstm_bytes: 128,
            max_single_array_elements: 10,
            max_total_array_elements: 15,
            max_single_dict_entries: 5,
            ..Default::default()
        };
        let arr_pdf = b"%PDF-1.7\n1 0 obj [0 1 2 3 4 5 6 7 8 9 10] endobj\n";
        assert!(
            preflight_scan_raw_pdf_bytes(arr_pdf, &small)
                .unwrap_err()
                .to_string()
                .contains("array exceeds")
        );

        let split_arr =
            b"%PDF-1.7\n1 0 obj [1 2 3 4 5 6 7 8] endobj\n2 0 obj [1 2 3 4 5 6 7 8] endobj\n";
        assert!(
            preflight_scan_raw_pdf_bytes(split_arr, &small)
                .unwrap_err()
                .to_string()
                .contains("total array elements")
        );

        let dict_pdf = b"%PDF-1.7\n1 0 obj <</A 1 /B 2 /C 3 /D 4 /E 5 /F 6>> endobj\n";
        assert!(
            preflight_scan_raw_pdf_bytes(dict_pdf, &small)
                .unwrap_err()
                .to_string()
                .contains("dictionary exceeds")
        );

        let deep_pdf = format!(
            "%PDF-1.7\n1 0 obj {}{} endobj\n",
            "[".repeat(MAX_PDF_CONTAINER_DEPTH + 2),
            "]".repeat(MAX_PDF_CONTAINER_DEPTH + 2)
        );
        assert!(
            preflight_scan_raw_pdf_bytes(deep_pdf.as_bytes(), &PdfPreflightLimits::default())
                .unwrap_err()
                .to_string()
                .contains("nesting depth")
        );

        // Literal strings containing brackets/ObjStm tokens must not false-positive.
        let benign = b"%PDF-1.7\n1 0 obj ([[[[[[[[[[[[[ /ObjStm) endobj\n";
        preflight_scan_raw_pdf_bytes(benign, &small).expect("literal string ignored");

        // Encoded `/Type /ObjStm` using `#4f` hex escape must still be detected and capped.
        let mut s = Stream::new(Dictionary::new(), vec![b' '; 200]);
        s.compress().expect("compress");
        let mut escaped_objstm = format!(
            "%PDF-1.7\n4 0 obj\n<</Type /#4fbjStm /Filter /FlateDecode /Length {}>>\nstream\n",
            s.content.len()
        )
        .into_bytes();
        escaped_objstm.extend_from_slice(&s.content);
        escaped_objstm.extend_from_slice(b"\nendstream\nendobj\n");
        assert!(
            preflight_scan_raw_pdf_bytes(&escaped_objstm, &small)
                .unwrap_err()
                .to_string()
                .contains("ObjStm total exceeds")
        );
    }

    #[cfg(unix)]
    #[test]
    fn isolated_preflight_handles_ok_reject_timeout_and_signal_kill() {
        use std::os::unix::fs::PermissionsExt;

        let dir = tempfile::TempDir::new().expect("dir");
        let pdf_path = dir.path().join("doc.pdf");
        std::fs::write(&pdf_path, b"%PDF-1.4\n").expect("write pdf");

        let write_script = |name: &str, body: &str| {
            let p = dir.path().join(name);
            std::fs::write(&p, format!("#!/bin/sh\n{body}\n")).expect("write script");
            let mut perms = std::fs::metadata(&p).unwrap().permissions();
            perms.set_mode(0o755);
            std::fs::set_permissions(&p, perms).unwrap();
            p
        };

        let limits = PdfPreflightLimits {
            max_mem_bytes: None,
            timeout: Duration::from_secs(5),
            ..Default::default()
        };
        let timeout_limits = PdfPreflightLimits {
            max_mem_bytes: None,
            timeout: Duration::from_millis(200),
            ..Default::default()
        };

        let ok_exe = write_script("ok.sh", "echo 7");
        assert_eq!(
            preflight_and_count_pdf_isolated(&pdf_path, &limits, Some(&ok_exe)).unwrap(),
            7
        );

        let rej_exe = write_script(
            "rej.sh",
            "echo 'pdf_safety_rejected: bomb detected' >&2\nexit 2",
        );
        let rej_err =
            preflight_and_count_pdf_isolated(&pdf_path, &limits, Some(&rej_exe)).unwrap_err();
        assert!(
            rej_err
                .to_string()
                .contains("pdf_safety_rejected: bomb detected")
        );

        let slow_exe = write_script("slow.sh", "sleep 5");
        let slow_err =
            preflight_and_count_pdf_isolated(&pdf_path, &timeout_limits, Some(&slow_exe))
                .unwrap_err();
        assert!(slow_err.to_string().contains("timed out after"));

        let kill_exe = write_script("kill.sh", "kill -9 $$");
        let kill_err =
            preflight_and_count_pdf_isolated(&pdf_path, &limits, Some(&kill_exe)).unwrap_err();
        assert!(
            kill_err.to_string().contains("pdf_resource_limit:"),
            "unexpected kill err: {kill_err}"
        );

        let wrapped_exe = write_script(
            "wrapped.sh",
            "printf 'invalid or unsupported PDF: pdf_safety_rejected: bomb\\nnote: run with `RUST_BACKTRACE=1` environment variable to display a backtrace\\nstack backtrace:\\n   0: secret::frame\\n' >&2\nexit 1",
        );
        let wrapped_err =
            preflight_and_count_pdf_isolated(&pdf_path, &limits, Some(&wrapped_exe)).unwrap_err();
        let AppError::InvalidPdf(ref inner) = wrapped_err else {
            panic!("expected InvalidPdf, got {wrapped_err:?}");
        };
        assert_eq!(inner, "pdf_safety_rejected: bomb");
        let displayed = wrapped_err.to_string();
        assert_eq!(
            displayed.matches("invalid or unsupported PDF:").count(),
            1,
            "duplicate prefix in {displayed}"
        );
        assert!(
            !displayed.contains("RUST_BACKTRACE"),
            "leaked backtrace note: {displayed}"
        );
        assert!(
            !displayed.contains("secret::frame"),
            "leaked backtrace frame: {displayed}"
        );

        let oom_exe = write_script(
            "oom.sh",
            "printf 'memory allocation of 1048576 bytes failed\\nnote: run with `RUST_BACKTRACE=1` environment variable to display a backtrace\\n' >&2\nexit 101",
        );
        let oom_err =
            preflight_and_count_pdf_isolated(&pdf_path, &limits, Some(&oom_exe)).unwrap_err();
        let oom_displayed = oom_err.to_string();
        assert!(
            oom_displayed.contains("pdf_resource_limit:"),
            "unexpected oom err: {oom_displayed}"
        );
        assert!(
            !oom_displayed.contains("RUST_BACKTRACE"),
            "leaked backtrace note: {oom_displayed}"
        );
        assert!(
            !oom_displayed.contains("note: run with"),
            "leaked rust note: {oom_displayed}"
        );

        let dup_generic_exe = write_script(
            "dup_generic.sh",
            "printf 'invalid or unsupported PDF: could not determine PDF page count\\nnote: some details are omitted\\n' >&2\nexit 1",
        );
        let dup_generic_err =
            preflight_and_count_pdf_isolated(&pdf_path, &limits, Some(&dup_generic_exe))
                .unwrap_err();
        let dup_generic_displayed = dup_generic_err.to_string();
        assert_eq!(
            dup_generic_displayed
                .matches("invalid or unsupported PDF:")
                .count(),
            1,
            "duplicate prefix in {dup_generic_displayed}"
        );
        assert!(
            !dup_generic_displayed.contains("note: some details are omitted"),
            "leaked rust note: {dup_generic_displayed}"
        );
    }
}
