//! Embedded pre-analyzed CC0 1.0 showcase samples replayed with zero API spend and zero Poppler calls.

use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};

use rust_embed::RustEmbed;
use serde::{Deserialize, Serialize};
use unspine_core::{
    AppError, EpubCheckStatus, PageRoute, PageVerifyState, PageVerifySummary, RegionBox,
    TierCostBreakdown, VerifyCheck, VerifyReport,
};
use zip::ZipArchive;

use crate::engine_api::SampleInfo;
use crate::pipeline::{ConvertTelemetry, atomic_write_bytes};

#[derive(RustEmbed)]
#[folder = "samples/"]
pub(crate) struct ShowcaseAssets;

pub(crate) const SHOWCASE_IDS: &[&str] = &[
    "ko-annual-report",
    "en-math-code",
    "ja-tategaki-ruby",
    "ko-aged-scan",
    "img-ko-novel-phone",
    "img-ko-blog-shots",
];

/// Resolve canonical showcase sample IDs and backward-compatible legacy aliases.
pub(crate) fn resolve_sample_id(raw: &str) -> Option<&'static str> {
    let norm = raw.trim().to_ascii_lowercase().replace('_', "-");
    if let Some(&id) = SHOWCASE_IDS.iter().find(|&&id| id == norm) {
        return Some(id);
    }
    match norm.as_str() {
        "ko-novel-essay" | "ko-essay" => Some("ko-annual-report"),
        "en-arxiv-2col" | "en-paper" => Some("en-math-code"),
        "ja-ruby-article" | "ja-novel-vertical" => Some("ja-tategaki-ruby"),
        "zh-hans-finance" | "zh-illustrated" => Some("ko-annual-report"),
        _ => None,
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct ShowcaseManifest {
    pub id: String,
    pub filename: String,
    pub title: String,
    pub language: String,
    pub description: String,
    pub pages: u32,
    pub kind: String,
    pub epub_css: String,
    pub chapters: Vec<ShowcaseChapter>,
    pub report: ShowcaseReport,
    pub pages_data: Vec<ShowcasePage>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct ShowcaseChapter {
    pub id: String,
    pub title: String,
    pub start_page: u32,
    pub end_page: u32,
    pub writing_direction: String,
    pub body_html: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct ShowcaseReport {
    pub pages_total: u32,
    pub pages_completed: u32,
    pub structure_proxy_score: f32,
    pub ground_truth_basis: String,
    pub epubcheck_passed: bool,
    pub cost_usd: f64,
    #[serde(default)]
    pub degraded_raster_pages: Vec<u32>,
    #[serde(default)]
    pub review_requests: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct ShowcasePage {
    pub page_num: u32,
    pub width_px: u32,
    pub height_px: u32,
    pub route: PageRoute,
    pub chapter_id: String,
    pub chapter_title: String,
    pub html_fragment: String,
    pub block_count: usize,
    pub figure_count: usize,
    pub proxy_score: f32,
    pub char_check_basis: String,
    pub regions: Vec<RegionBox>,
}

pub(crate) fn load_manifest(sample_id: &str) -> Option<ShowcaseManifest> {
    let key = format!("{sample_id}/showcase.json");
    let asset = ShowcaseAssets::get(&key)?;
    serde_json::from_slice(&asset.data).ok()
}

pub(crate) fn load_epub_bytes(sample_id: &str) -> Option<Vec<u8>> {
    let key = format!("{sample_id}/output.epub");
    ShowcaseAssets::get(&key).map(|f| f.data.into_owned())
}

pub(crate) fn load_page_jpeg(sample_id: &str, page_num: u32) -> Option<Vec<u8>> {
    let key = format!("{sample_id}/pages/p{page_num:04}.jpg");
    ShowcaseAssets::get(&key).map(|f| f.data.into_owned())
}

pub(crate) fn list_sample_infos() -> Vec<SampleInfo> {
    SHOWCASE_IDS
        .iter()
        .filter_map(|&id| {
            let m = load_manifest(id)?;
            Some(SampleInfo {
                id: m.id,
                title: m.title,
                language: m.language,
                description: m.description,
                pages: m.pages,
            })
        })
        .collect()
}

/// Extract image assets stored under `OEBPS/images/*` inside the embedded EPUB archive.
pub(crate) fn extract_epub_images(
    epub_bytes: &[u8],
    assets_dir: &Path,
) -> Result<Vec<(String, String, PathBuf)>, AppError> {
    let mut archive = ZipArchive::new(Cursor::new(epub_bytes))
        .map_err(|e| AppError::Other(format!("failed to read showcase epub archive: {e}")))?;
    let mut extracted = Vec::new();
    for i in 0..archive.len() {
        let mut entry = archive
            .by_index(i)
            .map_err(|e| AppError::Other(format!("failed to open epub zip entry: {e}")))?;
        let name = entry
            .name()
            .map_err(|e| AppError::Other(format!("invalid epub entry name: {e}")))?
            .to_string();
        let Some(rel) = name.strip_prefix("OEBPS/images/") else {
            continue;
        };
        if rel.is_empty() || rel.ends_with('/') || rel.contains("..") || rel.contains('\\') {
            continue;
        }
        let Some(fname) = Path::new(rel).file_name().and_then(|s| s.to_str()) else {
            continue;
        };
        let fname = fname.to_string();
        let mut bytes = Vec::new();
        entry
            .read_to_end(&mut bytes)
            .map_err(|e| AppError::Other(format!("failed to extract asset '{fname}': {e}")))?;
        let dest = assets_dir.join(&fname);
        atomic_write_bytes(&dest, &bytes)?;
        let media_type = mime_guess::from_path(&fname)
            .first_or_octet_stream()
            .essence_str()
            .to_string();
        extracted.push((fname, media_type, dest));
    }
    Ok(extracted)
}

pub(crate) fn route_reason(route: PageRoute, kind: &str) -> String {
    match route {
        PageRoute::VlmAnchored => "Anchored digital layout & optical region analysis".into(),
        PageRoute::VlmImageOnly if kind == "image" => {
            "EXIF-normalized image optical vision transcription".into()
        }
        PageRoute::VlmImageOnly => "Scanned/vertical optical vision transcription".into(),
        other => format!("{other:?} showcase replay"),
    }
}

pub(crate) fn build_verify_report(job_id: &str, manifest: &ShowcaseManifest) -> VerifyReport {
    let pages = manifest
        .pages_data
        .iter()
        .map(|p| PageVerifySummary {
            page_num: p.page_num,
            revision: 1,
            state: PageVerifyState::Verified,
            human_locked: false,
            proxy_score: p.proxy_score,
            char_check_basis: p.char_check_basis.clone(),
            attempts: 1,
            checks: vec![
                VerifyCheck {
                    name: "unicode_nfc_and_mojibake".into(),
                    tier: 0,
                    passed: true,
                    score: Some(1.0),
                    threshold: Some(1.0),
                    detail: "pre-verified showcase bundle".into(),
                },
                VerifyCheck {
                    name: "slot_accounting_bijection".into(),
                    tier: 0,
                    passed: true,
                    score: Some(1.0),
                    threshold: Some(1.0),
                    detail: "all figures and tables accounted".into(),
                },
            ],
            aged_scan_low_contrast: false,
            tc_sc_mixed_warning: false,
            repetition_loop_fallback: false,
            low_text_coverage: false,
            mid_word_splice_warning: false,
        })
        .collect();

    VerifyReport {
        schema_version: 1,
        job_id: job_id.to_string(),
        is_proxy_score: true,
        structure_proxy_score: manifest.report.structure_proxy_score,
        ground_truth_basis: manifest.report.ground_truth_basis.clone(),
        pages,
        slot_ledger_ok: true,
        orphan_placeholders: 0,
        orphan_assets: 0,
        epub_tier_a_passed: true,
        epubcheck_status: if manifest.report.epubcheck_passed {
            EpubCheckStatus::Passed
        } else {
            EpubCheckStatus::SkippedNotInstalled
        },
        degraded_pages: Vec::new(),
        degraded_raster_pages: manifest.report.degraded_raster_pages.clone(),
        intentional_raster_pages: Vec::new(),
        blank_skipped_pages: Vec::new(),
        text_layer_fallback_pages: Vec::new(),
        cost_by_tier_usd: TierCostBreakdown::default(),
        fusion_pages_applied: 0,
        fusion_pages_rejected_untrusted: 0,
        fusion_char_edits: 0,
        cascade_dpi300_retries: 0,
        cascade_spark_escalations: 0,
        cascade_wonder_escalations: 0,
        cascade_accepted: 0,
        aged_scan_low_contrast_pages: Vec::new(),
        tc_sc_mixed_warning_pages: Vec::new(),
        repetition_loop_fallback_pages: Vec::new(),
        low_text_coverage_pages: Vec::new(),
        mid_word_splice_warning_pages: Vec::new(),
        caveats: vec!["Pre-analyzed CC0 1.0 showcase sample replayed at $0.00 API cost.".into()],
    }
}

pub(crate) fn build_telemetry(manifest: &ShowcaseManifest, elapsed_ms: u64) -> ConvertTelemetry {
    ConvertTelemetry {
        vlm_pages: manifest.pages,
        elapsed_ms,
        ..ConvertTelemetry::default()
    }
}

pub(crate) fn inject_preview_block_attrs(html: &str, fallback_page: u32) -> String {
    let marker = "data-region-id=\"";
    let mut out = String::with_capacity(html.len() + 256);
    let mut cursor = 0usize;
    while let Some(rel) = html[cursor..].find(marker) {
        let start = cursor + rel;
        let val_start = start + marker.len();
        let Some(val_end_rel) = html[val_start..].find('"') else {
            break;
        };
        let val_end = val_start + val_end_rel;
        let region_id = &html[val_start..val_end];
        let after = val_end + 1;
        out.push_str(&html[cursor..after]);
        let page_num = region_id
            .strip_prefix('p')
            .and_then(|rest| {
                let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
                if !digits.is_empty() && rest.as_bytes().get(digits.len()) == Some(&b'_') {
                    digits.parse::<u32>().ok().filter(|&p| p > 0)
                } else {
                    None
                }
            })
            .unwrap_or(fallback_page);
        let tag_tail = html[after..].split('>').next().unwrap_or("");
        let mut extra = String::new();
        if !tag_tail.contains("data-page=") {
            extra.push_str(&format!(" data-page=\"{page_num}\""));
        }
        if !tag_tail.contains("data-block-id=") {
            extra.push_str(&format!(" data-block-id=\"{}\"", escape_html(region_id)));
        }
        out.push_str(&extra);
        cursor = after;
    }
    out.push_str(&html[cursor..]);
    out
}

pub(crate) fn render_chapter_html(
    job_id: &str,
    manifest: &ShowcaseManifest,
    chapter: &ShowcaseChapter,
) -> String {
    let body_raw = chapter.body_html.replace("{{JOB_ID}}", job_id);
    let body = inject_preview_block_attrs(&body_raw, chapter.start_page);
    let safe_css = manifest.epub_css.replace("</style", "<\\/style");
    let title = escape_html(&chapter.title);
    let lang = escape_html(&manifest.language);
    let dir_attr = if chapter.writing_direction == "RtlHorizontal" {
        " dir=\"rtl\""
    } else {
        ""
    };
    format!(
        "<!DOCTYPE html>\n\
         <html lang=\"{lang}\"{dir_attr}>\n\
         <head>\n\
           <meta charset=\"utf-8\"/>\n\
           <meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none'; img-src 'self' data:; style-src 'self' 'unsafe-inline'; font-src 'self' data:;\"/>\n\
           <title>{title}</title>\n\
           <style>\n\
             html, body {{ margin: 0; padding: 28px 32px 56px; transition: background 180ms, color 180ms; }}\n\
             body {{ max-width: 64ch; margin: 0 auto; line-height: 1.78; word-break: keep-all; overflow-wrap: break-word; font-family: \"Noto Serif KR\", \"AppleMyungjo\", \"Iowan Old Style\", Georgia, serif; }}\n\
             h1, h2, h3 {{ font-family: \"Pretendard Variable\", \"Pretendard\", \"Inter\", -apple-system, sans-serif; letter-spacing: -0.02em; line-height: 1.35; }}\n\
             img {{ max-width: 100%; height: auto; border-radius: 6px; display: block; margin: 1em auto; }}\n\
             table {{ width: 100%; border-collapse: collapse; margin: 1.2em 0; font-size: 0.9em; }}\n\
             th, td {{ border: 1px solid rgba(128, 128, 128, 0.25); padding: 6px 10px; text-align: left; }}\n\
             th {{ background: rgba(128, 128, 128, 0.08); font-weight: 600; }}\n\
             .is-hl {{ outline: 2px solid #3B5BDB; outline-offset: 4px; border-radius: 4px; }}\n\
           </style>\n\
           <style>{safe_css}</style>\n\
         </head>\n\
         <body>\n\
           <section>{body}</section>\n\
         </body>\n\
         </html>\n"
    )
}

fn escape_html(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}
