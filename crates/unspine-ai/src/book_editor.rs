//! Decoupled Book-Level Editor DSL (opt-in via `--book-editor`).
//!
//! Serializes a compact structural skeleton (`< 30K` estimated tokens even for 200-page books),
//! issues a single text-only structured JSON call emitting typed edit ops only (never prose),
//! and enforces an `O(N)` deterministic text-invariance proof with atomic rollback.

use std::collections::{HashMap, HashSet};

use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use unicode_normalization::UnicodeNormalization;
use unspine_core::{
    AppError, Block, CostEntry, DroppedElement, Inline, LangTag, NormBox, PageDraft, PageSignals,
    PdfOutlineItem, RuleSet, TableRow, VisionConfig,
};

use crate::cache::DiskCache;
use crate::vlm::client::{OpenAiVlmClient, TextJsonOutcome, TextJsonRequest};
use crate::vlm::schema::{
    extract_first_to_last_brace, extract_outermost_json_object, format_rules_prompt_section,
    repair_bracket_balance, repair_missing_commas, strip_markdown_fence, strip_trailing_commas,
};

pub const BOOK_EDITOR_MAX_TOKENS: u32 = 8192;
pub const BOOK_EDITOR_REASONING_EFFORT: &str = "low";
pub const SKELETON_TOKEN_CAP: usize = 28_000;
/// Books whose full-book structural skeleton exceeds this token threshold automatically
/// partition into overlapping page windows so every LLM call stays strictly `< 26K` tokens.
pub const CHUNKED_SKELETON_TOKEN_THRESHOLD: usize = 26_000;
pub const BOOK_EDITOR_WINDOW_PAGES: usize = 120;
pub const BOOK_EDITOR_WINDOW_OVERLAP: usize = 8;
pub const MIN_BODY_INVARIANCE: f64 = 0.995;
pub const MAX_HF_CHARS: usize = 120;
pub const EDGE_BAND_FRAC: f32 = 0.12;

const SPARK_MODEL_SUFFIX: &str = "muse-spark-1.3";
const SPARK_INPUT_USD_PER_1M: f64 = 0.35;
const SPARK_OUTPUT_USD_PER_1M: f64 = 1.40;

const WONDER_MODEL_SUFFIX: &str = "muse-wonder-1.0";
const WONDER_INPUT_USD_PER_1M: f64 = 1.50;
const WONDER_OUTPUT_USD_PER_1M: f64 = 6.00;

fn default_dsl_version() -> u8 {
    1
}

/// Swap the trailing model segment after the last `/` while preserving any provider/account prefix.
pub fn swap_model_suffix(base_model: &str, new_suffix: &str) -> String {
    let trimmed = base_model.trim();
    match trimmed.rsplit_once('/') {
        Some((prefix, _)) if !prefix.is_empty() => format!("{prefix}/{new_suffix}"),
        _ => new_suffix.to_string(),
    }
}

fn known_model_pricing(model: &str) -> Option<(f64, f64)> {
    VisionConfig::known_model_rates(model)
}

/// Normalize the `--book-editor` CLI value (`"off"` / blank -> `None`).
pub fn normalize_book_editor_mode(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty()
        || trimmed.eq_ignore_ascii_case("off")
        || trimmed.eq_ignore_ascii_case("none")
        || trimmed.eq_ignore_ascii_case("false")
        || trimmed == "0"
    {
        None
    } else {
        Some(trimmed.to_string())
    }
}

/// Resolve a `VisionConfig` for the book editor call from `mode` and the active vision config.
///
/// Supports:
/// - `None` / `"off"` -> `None` (disabled)
/// - `"same"` -> reuse `vision_cfg.model`
/// - `"spark"` -> swap model suffix to `muse-spark-1.3`, preserving any `prefix/` from `vision_cfg.model`
/// - `"wonder"` -> swap model suffix to `muse-wonder-1.0`, preserving any `prefix/` from `vision_cfg.model`
/// - any other non-empty string -> explicit model ID verbatim
pub fn resolve_book_editor_config(
    mode: Option<&str>,
    vision_cfg: &VisionConfig,
) -> Option<VisionConfig> {
    let mode = mode.and_then(normalize_book_editor_mode)?;
    let mut cfg = vision_cfg.clone();
    match mode.to_ascii_lowercase().as_str() {
        "same" => {}
        "spark" => {
            cfg.model = swap_model_suffix(&vision_cfg.model, SPARK_MODEL_SUFFIX);
            cfg.input_usd_per_1m = SPARK_INPUT_USD_PER_1M;
            cfg.output_usd_per_1m = SPARK_OUTPUT_USD_PER_1M;
        }
        "wonder" => {
            cfg.model = swap_model_suffix(&vision_cfg.model, WONDER_MODEL_SUFFIX);
            cfg.input_usd_per_1m = WONDER_INPUT_USD_PER_1M;
            cfg.output_usd_per_1m = WONDER_OUTPUT_USD_PER_1M;
        }
        _ => {
            cfg.model = mode;
            if let Some((in_rate, out_rate)) = known_model_pricing(&cfg.model) {
                cfg.input_usd_per_1m = in_rate;
                cfg.output_usd_per_1m = out_rate;
            }
        }
    }
    cfg.reasoning_effort = Some(BOOK_EDITOR_REASONING_EFFORT.to_string());
    cfg.max_tokens = BOOK_EDITOR_MAX_TOKENS;
    Some(cfg)
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SeamAction {
    Merge,
    KeepSeparate,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum BookEditOp {
    SetHeading {
        block_id: String,
        level: u8,
    },
    DemoteHeadingToParagraph {
        block_id: String,
    },
    SetSeam {
        from_page: u32,
        to_page: u32,
        action: SeamAction,
    },
    #[serde(rename = "remove_running_hf")]
    RemoveRunningHF {
        block_ids: Vec<String>,
        reason: String,
    },
    MergeTables {
        first_block_id: String,
        second_block_id: String,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(deny_unknown_fields)]
pub struct BookEditPlan {
    #[serde(default = "default_dsl_version")]
    pub schema_version: u8,
    #[serde(default)]
    pub ops: Vec<BookEditOp>,
}

/// Compact metadata section of the book structural skeleton.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SkeletonMeta {
    pub title: String,
    pub lang: String,
    pub total_pages: u32,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub outline: Vec<SkeletonOutlineEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SkeletonOutlineEntry {
    pub t: String,
    pub lvl: u8,
    pub p: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SkeletonBoundaryBlock {
    pub id: String,
    pub k: String,
    pub t: String,
    pub tp: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bb: Option<[f32; 4]>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SkeletonHeading {
    pub id: String,
    pub lvl: u8,
    pub t: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pt: Option<f32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SkeletonTable {
    pub id: String,
    pub r: usize,
    pub c: usize,
    pub hp: String,
    pub fb: bool,
    pub lb: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SkeletonEdgeCandidate {
    pub id: String,
    pub e: String,
    pub t: String,
    pub f: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bb: Option<[f32; 4]>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SkeletonPage {
    pub p: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first: Option<SkeletonBoundaryBlock>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last: Option<SkeletonBoundaryBlock>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub h: Vec<SkeletonHeading>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tbl: Vec<SkeletonTable>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub edge: Vec<SkeletonEdgeCandidate>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct BookSkeleton {
    pub meta: SkeletonMeta,
    pub pages: Vec<SkeletonPage>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct BlockGeom {
    pub bbox: Option<NormBox>,
    pub font_pt: Option<f32>,
}

#[derive(Debug, Clone)]
pub struct BuiltSkeleton {
    pub skeleton: BookSkeleton,
    pub json: String,
    pub estimated_tokens: usize,
    pub alias_to_real: HashMap<String, String>,
    pub block_geoms: HashMap<String, BlockGeom>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct BookEditorTelemetry {
    pub model: String,
    pub cache_hit: bool,
    pub skeleton_tokens_est: usize,
    pub ops_total: usize,
    pub ops_applied: usize,
    pub ops_rejected: usize,
    pub invariance_score: f64,
    pub rolled_back: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rollback_reason: Option<String>,
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub reasoning_tokens: u64,
    pub cached_tokens: u64,
    pub estimated_usd: f64,
}

#[derive(Debug, Clone)]
pub struct ApplyPlanOutcome {
    pub committed: bool,
    pub seam_overrides: HashMap<(u32, u32), SeamAction>,
    pub ops_total: usize,
    pub ops_applied: usize,
    pub ops_rejected: usize,
    pub rejected_reasons: Vec<String>,
    pub invariance_score: f64,
    pub rolled_back: bool,
    pub rollback_reason: Option<String>,
}

#[derive(Debug, Clone)]
pub struct BookEditorResult {
    pub drafts_modified: bool,
    pub seam_overrides: HashMap<(u32, u32), SeamAction>,
    pub telemetry: BookEditorTelemetry,
    pub cost_to_record: Option<CostEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct CachedBookEditorEntry {
    model: String,
    raw_content: String,
    plan: BookEditPlan,
    original_cost: CostEntry,
}

#[async_trait]
pub trait BookEditorLlm: Send + Sync {
    fn model_id(&self) -> &str;
    async fn complete_book_editor(
        &self,
        req: &TextJsonRequest,
    ) -> Result<TextJsonOutcome, AppError>;
}

#[async_trait]
impl BookEditorLlm for OpenAiVlmClient {
    fn model_id(&self) -> &str {
        &self.config().model
    }

    async fn complete_book_editor(
        &self,
        req: &TextJsonRequest,
    ) -> Result<TextJsonOutcome, AppError> {
        self.complete_text_json(req).await
    }
}

/// Conservative token estimator for skeleton sizing (`~0.25` tok/ASCII byte + `~1.05` tok/non-ASCII char).
pub fn estimate_tokens(text: &str) -> usize {
    let mut ascii_bytes = 0usize;
    let mut non_ascii_chars = 0usize;
    for ch in text.chars() {
        if ch.is_ascii() {
            ascii_bytes += 1;
        } else {
            non_ascii_chars += 1;
        }
    }
    ((ascii_bytes as f64) * 0.25 + (non_ascii_chars as f64) * 1.05).ceil() as usize
}

/// Build the compact book structural skeleton with adaptive snippet capping so even dense
/// 200-page CJK books stay strictly below `30K` estimated tokens.
pub fn build_book_skeleton(
    title: &str,
    lang: LangTag,
    pdf_outline: &[PdfOutlineItem],
    drafts: &[PageDraft],
    signals: &[PageSignals],
) -> BuiltSkeleton {
    let block_geoms = build_block_geom_index(drafts, signals);
    let hf_counts = collect_hf_page_counts(drafts);

    // Assign stable short alias IDs (`b1..bN`) once across all pages to save tokens.
    let mut next_alias = 1usize;
    let mut alias_to_real = HashMap::new();
    let mut real_to_alias = HashMap::new();
    for draft in drafts {
        for blk in &draft.blocks {
            if is_structural_break(blk) {
                continue;
            }
            let real = blk.id().to_string();
            if let std::collections::hash_map::Entry::Vacant(e) = real_to_alias.entry(real) {
                let alias = format!("b{next_alias}");
                next_alias += 1;
                alias_to_real.insert(alias.clone(), e.key().clone());
                e.insert(alias);
            }
        }
    }

    // Step down snippet lengths only if serialized skeleton exceeds SKELETON_TOKEN_CAP (28K).
    let tiers: &[(usize, usize, usize, usize, usize)] = &[
        (140, 120, 100, 100, 128),
        (80, 96, 80, 64, 96),
        (48, 64, 64, 48, 64),
        (32, 48, 48, 32, 48),
        (24, 36, 36, 24, 32),
    ];

    let mut chosen: Option<(BookSkeleton, String, usize)> = None;
    for &(seam_cap, heading_cap, tbl_cap, edge_cap, outline_cap) in tiers {
        let skeleton = assemble_skeleton_with_caps(
            title,
            lang,
            pdf_outline,
            drafts,
            &real_to_alias,
            &block_geoms,
            &hf_counts,
            seam_cap,
            heading_cap,
            tbl_cap,
            edge_cap,
            outline_cap,
        );
        let json = serde_json::to_string(&skeleton).unwrap_or_else(|_| "{}".into());
        let est = estimate_tokens(&json);
        chosen = Some((skeleton, json, est));
        if est <= SKELETON_TOKEN_CAP {
            break;
        }
    }

    let (skeleton, json, estimated_tokens) = chosen.expect("tiers non-empty");
    BuiltSkeleton {
        skeleton,
        json,
        estimated_tokens,
        alias_to_real,
        block_geoms,
    }
}

#[allow(clippy::too_many_arguments)]
fn assemble_skeleton_with_caps(
    title: &str,
    lang: LangTag,
    pdf_outline: &[PdfOutlineItem],
    drafts: &[PageDraft],
    real_to_alias: &HashMap<String, String>,
    block_geoms: &HashMap<String, BlockGeom>,
    hf_counts: &HashMap<String, HashSet<u32>>,
    seam_cap: usize,
    heading_cap: usize,
    tbl_cap: usize,
    edge_cap: usize,
    outline_cap: usize,
) -> BookSkeleton {
    let outline: Vec<SkeletonOutlineEntry> = pdf_outline
        .iter()
        .take(outline_cap)
        .filter(|o| !o.title.trim().is_empty())
        .map(|o| SkeletonOutlineEntry {
            t: truncate_head(o.title.trim(), 100),
            lvl: o.level.clamp(1, 6),
            p: o.page_num,
        })
        .collect();

    let mut pages = Vec::with_capacity(drafts.len());
    for draft in drafts {
        let float_mask = unspine_core::cjk::classify_floating_seam_blocks(&draft.blocks);
        let non_struct: Vec<(usize, &Block)> = draft
            .blocks
            .iter()
            .enumerate()
            .filter(|(_, b)| !is_structural_break(b))
            .collect();
        let non_float_indices: Vec<usize> = non_struct
            .iter()
            .enumerate()
            .filter(|(_, (orig_idx, _))| !float_mask[*orig_idx])
            .map(|(i, _)| i)
            .collect();

        let first = non_float_indices
            .first()
            .map(|&i| non_struct[i].1)
            .or_else(|| non_struct.first().map(|(_, b)| *b))
            .map(|b| {
                let txt = collapse_ws(&b.plain_text());
                let geom = block_geoms.get(b.id());
                SkeletonBoundaryBlock {
                    id: alias_of(real_to_alias, b.id()),
                    k: block_kind_short(b).to_string(),
                    t: truncate_head(&txt, seam_cap),
                    tp: unspine_core::cjk::block_ends_with_terminal_punct(b),
                    bb: geom.and_then(|g| g.bbox).map(round_bbox),
                }
            });
        let last = non_float_indices
            .last()
            .map(|&i| non_struct[i].1)
            .or_else(|| non_struct.last().map(|(_, b)| *b))
            .map(|b| {
                let txt = collapse_ws(&b.plain_text());
                let geom = block_geoms.get(b.id());
                SkeletonBoundaryBlock {
                    id: alias_of(real_to_alias, b.id()),
                    k: block_kind_short(b).to_string(),
                    t: truncate_tail(&txt, seam_cap),
                    tp: unspine_core::cjk::block_ends_with_terminal_punct(b),
                    bb: geom.and_then(|g| g.bbox).map(round_bbox),
                }
            });

        let mut headings = Vec::new();
        let mut tables = Vec::new();
        for (idx, (_, blk)) in non_struct.iter().enumerate() {
            match blk {
                Block::Heading {
                    id, level, content, ..
                } => {
                    let txt =
                        collapse_ws(&content.iter().map(Inline::plain_text).collect::<String>());
                    headings.push(SkeletonHeading {
                        id: alias_of(real_to_alias, id),
                        lvl: *level,
                        t: truncate_head(&txt, heading_cap),
                        pt: block_geoms.get(id).and_then(|g| g.font_pt),
                    });
                }
                Block::Table {
                    id, headers, rows, ..
                } => {
                    tables.push(SkeletonTable {
                        id: alias_of(real_to_alias, id),
                        r: rows.len(),
                        c: logical_table_cols(headers, rows),
                        hp: truncate_head(&table_header_preview(headers, rows), tbl_cap),
                        fb: idx == 0,
                        lb: idx + 1 == non_struct.len(),
                    });
                }
                _ => {}
            }
        }

        let mut edge = Vec::new();
        let mut seen_edge: HashSet<String> = HashSet::new();
        let last_idx = non_struct.len().saturating_sub(1);
        for (idx, (_, blk)) in non_struct.iter().enumerate() {
            if !matches!(blk, Block::Paragraph { .. } | Block::Heading { .. }) {
                continue;
            }
            let txt = collapse_ws(&blk.plain_text());
            let ch_len = txt.chars().count();
            if ch_len == 0 || ch_len > 100 {
                continue;
            }
            let geom = block_geoms.get(blk.id());
            let bbox = geom.and_then(|g| g.bbox);
            let in_top_band = bbox.is_some_and(|b| b.top < EDGE_BAND_FRAC);
            let in_bot_band = bbox.is_some_and(|b| b.bottom > 1.0 - EDGE_BAND_FRAC);
            let is_first_non_float = non_float_indices.first() == Some(&idx);
            let is_last_non_float = non_float_indices.last() == Some(&idx);

            let edge_label = if in_top_band || (bbox.is_none() && (idx == 0 || is_first_non_float))
            {
                Some("top")
            } else if in_bot_band || (bbox.is_none() && (idx == last_idx || is_last_non_float)) {
                Some("bottom")
            } else {
                None
            };
            let Some(e) = edge_label else {
                continue;
            };
            // Only offer blocks that pass the admissibility guard so BookEditor is never
            // baited into emitting guaranteed-rejected `remove_running_hf` ops on cover imprints
            // or non-repeating scan paragraphs (`f=1`, no bbox, non-folio/masthead).
            if is_admissible_hf_removal(blk, geom, hf_counts).is_err() {
                continue;
            }
            if !seen_edge.insert(blk.id().to_string()) {
                continue;
            }
            let key = normalize_hf_key_basic(&txt);
            let freq = if key.is_empty() {
                1
            } else {
                hf_counts.get(&key).map_or(1, HashSet::len)
            };
            edge.push(SkeletonEdgeCandidate {
                id: alias_of(real_to_alias, blk.id()),
                e: e.to_string(),
                t: truncate_head(&txt, edge_cap),
                f: freq,
                bb: bbox.map(round_bbox),
            });
        }

        pages.push(SkeletonPage {
            p: draft.page_num,
            first,
            last,
            h: headings,
            tbl: tables,
            edge,
        });
    }

    BookSkeleton {
        meta: SkeletonMeta {
            title: truncate_head(title.trim(), 120),
            lang: lang.as_bcp47().to_string(),
            total_pages: drafts.len() as u32,
            outline,
        },
        pages,
    }
}

/// System prompt for the decoupled Book-Level Editor DSL.
pub fn book_editor_system_prompt() -> &'static str {
    r#"You are a book-structure editor. You receive a compact JSON structural skeleton of a transcribed book (`meta` + per-page `first`, `last`, headings `h`, tables `tbl`, and `edge` candidates with book-wide frequency `f`).
Emit EXACTLY ONE strict JSON object with typed structural edit operations ONLY — NEVER emit prose rewrites or extra fields.

SCHEMA:
{
  "schema_version": 1,
  "ops": [
    {"op": "set_heading", "block_id": "b12", "level": 1},
    {"op": "demote_heading_to_paragraph", "block_id": "b19"},
    {"op": "set_seam", "from_page": 3, "to_page": 4, "action": "merge"},
    {"op": "remove_running_hf", "block_ids": ["b1", "b14"], "reason": "running_header"},
    {"op": "merge_tables", "first_block_id": "b22", "second_block_id": "b29"}
  ]
}

RULES:
1. `set_heading`: `level` MUST be 1, 2, or 3. Fix chapter/section hierarchy for clean EPUB TOC.
2. `demote_heading_to_paragraph`: demote false headings (captions, journal mastheads, running headers, table labels).
3. `set_seam`: `action` is `"merge"` or `"keep_separate"` for adjacent pages (`to_page == from_page + 1`). NEVER emit `"merge"` when `from_page`'s last non-floating block has `tp: true` (ends with terminal punctuation `. ! ? 。 ！ ？ ． ｡`), is a heading/list/scene break, or when `to_page`'s first non-floating block is a heading/list/scene break or starts an indented new paragraph.
4. `remove_running_hf`: ONLY include short (`<= 120` chars) running headers, footers, printed page numbers, or journal mastheads (in top/bottom 12% edge band, repeating across >=2 pages, or folio/masthead). NEVER delete body paragraphs, figures, tables, or numeric/financial data.
5. `merge_tables`: ONLY merge a continuation table (`first` at end of page p, `second` at start of page p+1) with matching column count.
6. Use the exact `id` strings from the skeleton. If no edits are needed, return `{"schema_version": 1, "ops": []}`. Output valid JSON only with no markdown fences or commentary."#
}

/// Parse a `BookEditPlan` JSON payload, reusing the crate's stack-aware JSON repair helpers
/// only after strict parsing fails.
pub fn parse_book_edit_plan_json(raw: &str) -> Result<BookEditPlan, AppError> {
    let trimmed = raw.trim().trim_start_matches('\u{FEFF}').trim();
    if trimmed.is_empty() {
        return Err(AppError::model_output_defect("empty book editor response"));
    }
    let unfenced = strip_markdown_fence(trimmed);
    let candidate = extract_outermost_json_object(unfenced).unwrap_or(unfenced);

    if let Ok(plan) = serde_json::from_str::<BookEditPlan>(candidate) {
        return Ok(plan);
    }

    let full_span = extract_first_to_last_brace(unfenced).unwrap_or(unfenced);
    let spans: Vec<&str> = if full_span != candidate {
        vec![full_span, candidate]
    } else {
        vec![candidate]
    };

    let mut last_err = None;
    for span in spans {
        let base = strip_trailing_commas(span);
        match serde_json::from_str::<BookEditPlan>(&base) {
            Ok(plan) => return Ok(plan),
            Err(e) => last_err = Some(e),
        }

        let comma_fixed = repair_missing_commas(&base);
        if comma_fixed != base
            && let Ok(plan) = serde_json::from_str::<BookEditPlan>(&comma_fixed)
        {
            return Ok(plan);
        }

        let drop_fixed = repair_missing_commas(&strip_trailing_commas(&repair_bracket_balance(
            &base, false,
        )));
        if let Ok(plan) = serde_json::from_str::<BookEditPlan>(&drop_fixed) {
            return Ok(plan);
        }

        let close_fixed =
            repair_missing_commas(&strip_trailing_commas(&repair_bracket_balance(&base, true)));
        if close_fixed != drop_fixed
            && let Ok(plan) = serde_json::from_str::<BookEditPlan>(&close_fixed)
        {
            return Ok(plan);
        }
    }

    let preview: String = candidate.chars().take(180).collect();
    let msg = last_err
        .map(|e| e.to_string())
        .unwrap_or_else(|| "invalid JSON".into());
    Err(AppError::model_output_defect(format!(
        "failed to parse BookEditPlan JSON: {msg} (preview: {preview})"
    )))
}

#[derive(Debug, Clone, Copy, Default)]
struct TableSkipSpec {
    skip_headers: bool,
    skip_first_row: bool,
}

/// Apply `BookEditPlan` transactionally with `O(N)` block-ID conservation and body text
/// invariance verification (`>= 0.995`). Performs atomic rollback on failure.
pub fn apply_book_edit_plan(
    drafts: &mut [PageDraft],
    plan: &BookEditPlan,
    alias_to_real: &HashMap<String, String>,
    block_geoms: &HashMap<String, BlockGeom>,
) -> ApplyPlanOutcome {
    let pre_drafts = drafts.to_vec();
    let hf_counts = collect_hf_page_counts(&pre_drafts);
    let mut working = pre_drafts.clone();
    let mut seam_overrides: HashMap<(u32, u32), SeamAction> = HashMap::new();
    let mut admissible_hf_ids: HashSet<String> = HashSet::new();
    let mut merged_second_table_ids: HashSet<String> = HashSet::new();
    let mut merged_table_target: HashMap<String, String> = HashMap::new();
    let mut table_skips: HashMap<String, TableSkipSpec> = HashMap::new();

    let total_ops = plan.ops.len();
    let mut ops_applied = 0usize;
    let mut ops_rejected = 0usize;
    let mut hard_ops_rejected = 0usize;
    let mut soft_skipped_seams = 0usize;
    let mut rejected_reasons: Vec<String> = Vec::new();
    let mut pending_seams: Vec<(u32, u32, SeamAction)> = Vec::new();

    for op in &plan.ops {
        match op {
            BookEditOp::SetHeading { block_id, level } => {
                if !(1..=3).contains(level) {
                    ops_rejected += 1;
                    hard_ops_rejected += 1;
                    rejected_reasons
                        .push(format!("set_heading invalid level {level} for {block_id}"));
                    continue;
                }
                let real_id = resolve_block_id(block_id, alias_to_real);
                if admissible_hf_ids.contains(&real_id)
                    || merged_second_table_ids.contains(&real_id)
                {
                    ops_rejected += 1;
                    hard_ops_rejected += 1;
                    rejected_reasons.push(format!("set_heading targets removed block {real_id}"));
                    continue;
                }
                match find_block_mut(&mut working, &real_id) {
                    Some((draft_locked, blk)) => {
                        if draft_locked {
                            ops_rejected += 1;
                            hard_ops_rejected += 1;
                            rejected_reasons
                                .push(format!("set_heading draft locked for {real_id}"));
                            continue;
                        }
                        match blk {
                            Block::Heading { level: cur_lvl, .. } => {
                                *cur_lvl = *level;
                                ops_applied += 1;
                            }
                            Block::Paragraph {
                                id,
                                content,
                                source_page,
                                origin,
                                human_locked,
                            } if !*human_locked
                                && !content
                                    .iter()
                                    .map(Inline::plain_text)
                                    .collect::<String>()
                                    .trim()
                                    .is_empty() =>
                            {
                                *blk = Block::Heading {
                                    id: id.clone(),
                                    level: *level,
                                    content: content.clone(),
                                    source_page: *source_page,
                                    origin: *origin,
                                };
                                ops_applied += 1;
                            }
                            _ => {
                                ops_rejected += 1;
                                hard_ops_rejected += 1;
                                rejected_reasons.push(format!(
                                    "set_heading unsupported or locked block {real_id}"
                                ));
                            }
                        }
                    }
                    None => {
                        ops_rejected += 1;
                        hard_ops_rejected += 1;
                        rejected_reasons.push(format!("set_heading unknown block {real_id}"));
                    }
                }
            }

            BookEditOp::DemoteHeadingToParagraph { block_id } => {
                let real_id = resolve_block_id(block_id, alias_to_real);
                if admissible_hf_ids.contains(&real_id)
                    || merged_second_table_ids.contains(&real_id)
                {
                    ops_rejected += 1;
                    hard_ops_rejected += 1;
                    rejected_reasons.push(format!("demote targets removed block {real_id}"));
                    continue;
                }
                match find_block_mut(&mut working, &real_id) {
                    Some((draft_locked, blk)) => {
                        if draft_locked {
                            ops_rejected += 1;
                            hard_ops_rejected += 1;
                            rejected_reasons.push(format!("demote draft locked for {real_id}"));
                            continue;
                        }
                        match blk {
                            Block::Heading {
                                id,
                                content,
                                source_page,
                                origin,
                                ..
                            } => {
                                *blk = Block::Paragraph {
                                    id: id.clone(),
                                    content: content.clone(),
                                    source_page: *source_page,
                                    origin: *origin,
                                    human_locked: false,
                                };
                                ops_applied += 1;
                            }
                            Block::Paragraph { .. } => {
                                ops_applied += 1;
                            }
                            _ => {
                                ops_rejected += 1;
                                hard_ops_rejected += 1;
                                rejected_reasons
                                    .push(format!("demote unsupported block kind {real_id}"));
                            }
                        }
                    }
                    None => {
                        ops_rejected += 1;
                        hard_ops_rejected += 1;
                        rejected_reasons.push(format!("demote unknown block {real_id}"));
                    }
                }
            }

            BookEditOp::SetSeam {
                from_page,
                to_page,
                action,
            } => {
                pending_seams.push((*from_page, *to_page, *action));
            }

            BookEditOp::RemoveRunningHF { block_ids, reason } => {
                if block_ids.is_empty() {
                    ops_rejected += 1;
                    hard_ops_rejected += 1;
                    rejected_reasons.push("remove_running_hf empty block_ids".into());
                    continue;
                }
                let mut seen_in_op = HashSet::new();
                let mut resolved_ids = Vec::with_capacity(block_ids.len());
                for raw_id in block_ids {
                    let rid = resolve_block_id(raw_id, alias_to_real);
                    if seen_in_op.insert(rid.clone()) {
                        resolved_ids.push(rid);
                    }
                }

                // Atomically validate EVERY ID in this op before mutating any page.
                let mut per_page_drops: HashMap<usize, usize> = HashMap::new();
                let mut rejection: Option<String> = None;
                for rid in &resolved_ids {
                    if admissible_hf_ids.contains(rid) {
                        continue;
                    }
                    let Some((draft_idx, blk_idx)) = find_block_pos(&working, rid) else {
                        rejection = Some(format!("remove_running_hf unknown block {rid}"));
                        break;
                    };
                    let draft = &working[draft_idx];
                    if draft.human_locked {
                        rejection = Some(format!("remove_running_hf draft locked for {rid}"));
                        break;
                    }
                    let blk = &draft.blocks[blk_idx];
                    let geom = block_geoms.get(rid);
                    if let Err(why) = is_admissible_hf_removal(blk, geom, &hf_counts) {
                        rejection = Some(format!("remove_running_hf rejected {rid}: {why}"));
                        break;
                    }
                    *per_page_drops.entry(draft_idx).or_insert(0) += 1;
                }
                if rejection.is_none() {
                    for (&draft_idx, &drop_cnt) in &per_page_drops {
                        let remaining = working[draft_idx].blocks.len().saturating_sub(drop_cnt);
                        if remaining == 0 {
                            rejection = Some(format!(
                                "remove_running_hf would empty page {}",
                                working[draft_idx].page_num
                            ));
                            break;
                        }
                    }
                }
                if let Some(why) = rejection {
                    ops_rejected += 1;
                    hard_ops_rejected += 1;
                    rejected_reasons.push(why);
                    continue;
                }

                let drop_set: HashSet<String> = resolved_ids.into_iter().collect();
                for draft in &mut working {
                    let mut kept = Vec::with_capacity(draft.blocks.len());
                    for blk in draft.blocks.drain(..) {
                        if drop_set.contains(blk.id()) {
                            let preview: String = blk.plain_text().chars().take(80).collect();
                            let rid = blk.id().to_string();
                            draft.dropped_elements.push(DroppedElement {
                                kind: "running_hf".into(),
                                text_preview: preview,
                                reason: if reason.trim().is_empty() {
                                    "book_editor_dsl".into()
                                } else {
                                    reason.trim().to_string()
                                },
                                bbox: block_geoms.get(&rid).and_then(|g| g.bbox),
                            });
                            admissible_hf_ids.insert(rid);
                        } else {
                            kept.push(blk);
                        }
                    }
                    draft.blocks = kept;
                }
                ops_applied += 1;
            }

            BookEditOp::MergeTables {
                first_block_id,
                second_block_id,
            } => {
                // Chase union-find alias chain so multi-page chained merges like
                // `(b10, b11), (b11, b12), (b12, b13)` fold cleanly into `b10` without rejection!
                let mut first_id = resolve_block_id(first_block_id, alias_to_real);
                let mut hops = 0usize;
                while let Some(parent) = merged_table_target.get(&first_id) {
                    first_id = parent.clone();
                    hops += 1;
                    if hops > 128 {
                        break;
                    }
                }
                let second_id = resolve_block_id(second_block_id, alias_to_real);
                if first_id == second_id {
                    ops_rejected += 1;
                    hard_ops_rejected += 1;
                    rejected_reasons.push("merge_tables identical block IDs".into());
                    continue;
                }
                let Some((p1, i1)) = find_block_pos(&working, &first_id) else {
                    ops_rejected += 1;
                    hard_ops_rejected += 1;
                    rejected_reasons.push(format!("merge_tables missing first table {first_id}"));
                    continue;
                };
                let Some((p2, i2)) = find_block_pos(&working, &second_id) else {
                    ops_rejected += 1;
                    hard_ops_rejected += 1;
                    rejected_reasons.push(format!("merge_tables missing second table {second_id}"));
                    continue;
                };
                if (p1, i1) >= (p2, i2) {
                    ops_rejected += 1;
                    hard_ops_rejected += 1;
                    rejected_reasons.push(format!(
                        "merge_tables out of order {first_id} -> {second_id}"
                    ));
                    continue;
                }
                if working[p1].human_locked || working[p2].human_locked {
                    ops_rejected += 1;
                    hard_ops_rejected += 1;
                    rejected_reasons.push("merge_tables draft human_locked".into());
                    continue;
                }
                if has_intervening_table(&working, (p1, i1), (p2, i2)) {
                    ops_rejected += 1;
                    hard_ops_rejected += 1;
                    rejected_reasons.push(format!(
                        "merge_tables intervening table between {first_id} and {second_id}"
                    ));
                    continue;
                }

                let compatibility = match (&working[p1].blocks[i1], &working[p2].blocks[i2]) {
                    (
                        Block::Table {
                            caption: cap1,
                            headers: h1,
                            rows: r1,
                            ..
                        },
                        Block::Table {
                            caption: cap2,
                            headers: h2,
                            rows: r2,
                            ..
                        },
                    ) => {
                        let cols1 = logical_table_cols(h1, r1);
                        let cols2 = logical_table_cols(h2, r2);
                        let cap1_n = caption_canonical(cap1);
                        let cap2_n = caption_canonical(cap2);
                        if cols1 == 0 || cols1 != cols2 {
                            Err(format!(
                                "merge_tables column mismatch ({cols1} vs {cols2}) for {first_id}/{second_id}"
                            ))
                        } else if !cap2_n.is_empty() && cap2_n != cap1_n {
                            Err(format!(
                                "merge_tables distinct captions for {first_id}/{second_id}"
                            ))
                        } else {
                            let h1_canon = rows_canonical(h1);
                            let h2_canon = rows_canonical(h2);
                            let skip_headers = !h2.is_empty() && h2_canon == h1_canon;
                            let skip_first_row = h1
                                .first()
                                .map(row_sig)
                                .filter(|s| !s.is_empty())
                                .zip(r2.first().map(row_sig))
                                .is_some_and(|(s1, s2)| s1 == s2);
                            Ok((skip_headers, skip_first_row))
                        }
                    }
                    _ => Err(format!(
                        "merge_tables non-table block(s) {first_id}/{second_id}"
                    )),
                };

                let (skip_headers, skip_first_row) = match compatibility {
                    Ok(v) => v,
                    Err(why) => {
                        ops_rejected += 1;
                        hard_ops_rejected += 1;
                        rejected_reasons.push(why);
                        continue;
                    }
                };

                let removed = working[p2].blocks.remove(i2);
                let Block::Table {
                    headers: h2,
                    rows: r2,
                    ..
                } = removed
                else {
                    unreachable!("verified Block::Table above");
                };
                if let Block::Table { rows: r1, .. } = &mut working[p1].blocks[i1] {
                    if !skip_headers {
                        for mut hr in h2 {
                            for cell in &mut hr.cells {
                                cell.is_header = false;
                            }
                            r1.push(hr);
                        }
                    }
                    let start = usize::from(skip_first_row);
                    if start < r2.len() {
                        r1.extend(r2.into_iter().skip(start));
                    }
                }
                merged_second_table_ids.insert(second_id.clone());
                merged_table_target.insert(second_id.clone(), first_id);
                table_skips.insert(
                    second_id,
                    TableSkipSpec {
                        skip_headers,
                        skip_first_row,
                    },
                );
                ops_applied += 1;
            }
        }
    }

    // Validate and apply `SetSeam` ops AFTER structural block edits (headings / running HF removal)
    // so boundary checks inspect the final first/last non-floating blocks. Inadmissible
    // `SetSeam::Merge` ops are softly skipped with a log counter so valid TOC/HF edits never roll back.
    for (from_page, to_page, action) in pending_seams {
        if from_page == 0 || to_page != from_page.saturating_add(1) {
            ops_rejected += 1;
            hard_ops_rejected += 1;
            rejected_reasons.push(format!(
                "set_seam non-adjacent pages {from_page}->{to_page}"
            ));
            continue;
        }
        let from_idx = working.iter().position(|d| d.page_num == from_page);
        let to_idx = working.iter().position(|d| d.page_num == to_page);
        match (from_idx, to_idx) {
            (Some(fi), Some(ti)) => {
                if action == SeamAction::Merge
                    && let Err(why) = validate_seam_merge_admissible(&working[fi], &working[ti])
                {
                    ops_rejected += 1;
                    soft_skipped_seams += 1;
                    rejected_reasons.push(format!(
                        "set_seam merge skipped {from_page}->{to_page}: {why}"
                    ));
                    tracing::info!(
                        from_page,
                        to_page,
                        reason = why,
                        soft_skipped_seams,
                        "book_editor softly skipped inadmissible set_seam merge"
                    );
                    continue;
                }
                let merge = action == SeamAction::Merge;
                working[fi].continues_next_page = merge;
                working[ti].continues_prev_page = merge;
                seam_overrides.insert((from_page, to_page), action);
                ops_applied += 1;
            }
            _ => {
                ops_rejected += 1;
                hard_ops_rejected += 1;
                rejected_reasons.push(format!("set_seam missing page(s) {from_page}->{to_page}"));
            }
        }
    }

    // O(N) block-ID conservation & body text invariance verification.
    let ids_conserved = verify_block_id_conservation(
        &pre_drafts,
        &working,
        &admissible_hf_ids,
        &merged_second_table_ids,
    );
    let pre_prose = canonical_prose_text(&pre_drafts, &admissible_hf_ids);
    let post_prose = canonical_prose_text(&working, &HashSet::new());
    let pre_tables = canonical_table_text(&pre_drafts, &table_skips);
    let post_tables = canonical_table_text(&working, &HashMap::new());
    let prose_score = linear_invariance_score(&pre_prose, &post_prose);
    let table_score = linear_invariance_score(&pre_tables, &post_tables);
    let invariance_score = prose_score.min(table_score);

    let too_many_rejected = total_ops > 0 && hard_ops_rejected * 5 > total_ops;
    let rollback_reason = if !ids_conserved {
        Some("block_id_conservation_failed".to_string())
    } else if invariance_score < MIN_BODY_INVARIANCE {
        Some(format!(
            "body_invariance_below_threshold ({invariance_score:.4} < {MIN_BODY_INVARIANCE:.3})"
        ))
    } else if too_many_rejected {
        Some(format!(
            "rejected_ops_ratio_exceeded ({hard_ops_rejected}/{total_ops} > 20%)"
        ))
    } else {
        None
    };

    if let Some(reason) = rollback_reason {
        return ApplyPlanOutcome {
            committed: false,
            seam_overrides: HashMap::new(),
            ops_total: total_ops,
            ops_applied: 0,
            ops_rejected,
            rejected_reasons,
            invariance_score,
            rolled_back: true,
            rollback_reason: Some(reason),
        };
    }

    drafts.clone_from_slice(&working);
    ApplyPlanOutcome {
        committed: true,
        seam_overrides,
        ops_total: total_ops,
        ops_applied,
        ops_rejected,
        rejected_reasons,
        invariance_score,
        rolled_back: false,
        rollback_reason: None,
    }
}

/// A single overlapping page window produced when a large book (`> 26K` skeleton tokens)
/// is partitioned for chunked `BookEditor` execution.
#[derive(Debug, Clone)]
pub struct SkeletonWindow {
    /// Inclusive start index into `drafts`.
    pub start_idx: usize,
    /// Exclusive end index into `drafts`.
    pub end_idx: usize,
    /// Inclusive authoritative ownership start index for overlap deduplication.
    pub own_start_idx: usize,
    /// Exclusive authoritative ownership end index for overlap deduplication.
    pub own_end_idx: usize,
    /// Compact window skeleton strictly below `CHUNKED_SKELETON_TOKEN_THRESHOLD`.
    pub built: BuiltSkeleton,
}

#[allow(clippy::too_many_arguments)]
fn build_skeleton_slice(
    title: &str,
    lang: LangTag,
    pdf_outline: &[PdfOutlineItem],
    slice_drafts: &[PageDraft],
    total_book_pages: u32,
    block_geoms: &HashMap<String, BlockGeom>,
    hf_counts: &HashMap<String, HashSet<u32>>,
    token_cap: usize,
) -> BuiltSkeleton {
    let mut next_alias = 1usize;
    let mut alias_to_real = HashMap::new();
    let mut real_to_alias = HashMap::new();
    for draft in slice_drafts {
        for blk in &draft.blocks {
            if is_structural_break(blk) {
                continue;
            }
            let real = blk.id().to_string();
            if let std::collections::hash_map::Entry::Vacant(e) = real_to_alias.entry(real) {
                let alias = format!("b{next_alias}");
                next_alias += 1;
                alias_to_real.insert(alias.clone(), e.key().clone());
                e.insert(alias);
            }
        }
    }

    let min_page = slice_drafts.first().map(|d| d.page_num).unwrap_or(1);
    let max_page = slice_drafts.last().map(|d| d.page_num).unwrap_or(min_page);
    let slice_outline: Vec<PdfOutlineItem> = pdf_outline
        .iter()
        .filter(|o| o.page_num >= min_page && o.page_num <= max_page)
        .cloned()
        .collect();

    let tiers: &[(usize, usize, usize, usize, usize)] = &[
        (140, 120, 100, 100, 128),
        (80, 96, 80, 64, 96),
        (48, 64, 64, 48, 64),
        (32, 48, 48, 32, 48),
        (24, 36, 36, 24, 32),
    ];

    let mut chosen: Option<(BookSkeleton, String, usize)> = None;
    for &(seam_cap, heading_cap, tbl_cap, edge_cap, outline_cap) in tiers {
        let mut skeleton = assemble_skeleton_with_caps(
            title,
            lang,
            &slice_outline,
            slice_drafts,
            &real_to_alias,
            block_geoms,
            hf_counts,
            seam_cap,
            heading_cap,
            tbl_cap,
            edge_cap,
            outline_cap,
        );
        skeleton.meta.total_pages = total_book_pages;
        let json = serde_json::to_string(&skeleton).unwrap_or_else(|_| "{}".into());
        let est = estimate_tokens(&json);
        chosen = Some((skeleton, json, est));
        if est <= token_cap {
            break;
        }
    }

    let (skeleton, json, estimated_tokens) = chosen.expect("tiers non-empty");
    BuiltSkeleton {
        skeleton,
        json,
        estimated_tokens,
        alias_to_real,
        block_geoms: block_geoms.clone(),
    }
}

/// Partition a large book (`> 26K` estimated skeleton tokens) into overlapping page windows
/// (`120p` default with `8p` overlap, adaptively shrunk on ultra-dense windows) so EVERY window
/// stays strictly below `CHUNKED_SKELETON_TOKEN_THRESHOLD` (`26,000` tokens) while preserving
/// book-wide running header/footer frequency counts.
pub fn partition_book_skeleton_windows(
    title: &str,
    lang: LangTag,
    pdf_outline: &[PdfOutlineItem],
    drafts: &[PageDraft],
    signals: &[PageSignals],
) -> Vec<SkeletonWindow> {
    if drafts.is_empty() {
        return Vec::new();
    }
    let block_geoms = build_block_geom_index(drafts, signals);
    let hf_counts = collect_hf_page_counts(drafts);
    let total = drafts.len();
    let total_u32 = total as u32;
    let strict_cap = CHUNKED_SKELETON_TOKEN_THRESHOLD.saturating_sub(1);

    let mut windows: Vec<SkeletonWindow> = Vec::new();
    let mut start = 0usize;
    while start < total {
        let mut len = BOOK_EDITOR_WINDOW_PAGES.min(total - start);
        let built = loop {
            let candidate = build_skeleton_slice(
                title,
                lang,
                pdf_outline,
                &drafts[start..start + len],
                total_u32,
                &block_geoms,
                &hf_counts,
                strict_cap,
            );
            if candidate.estimated_tokens < CHUNKED_SKELETON_TOKEN_THRESHOLD || len <= 8 {
                break candidate;
            }
            len = (len / 2).max(8);
        };
        let end = start + len;
        windows.push(SkeletonWindow {
            start_idx: start,
            end_idx: end,
            own_start_idx: start,
            own_end_idx: end,
            built,
        });
        if end >= total {
            break;
        }
        let overlap = BOOK_EDITOR_WINDOW_OVERLAP.min(len.saturating_sub(1));
        start = end.saturating_sub(overlap);
    }

    // Assign disjoint authoritative ownership ranges by splitting each overlap at its midpoint.
    for i in 1..windows.len() {
        let prev_end = windows[i - 1].end_idx;
        let cur_start = windows[i].start_idx;
        let split = cur_start + prev_end.saturating_sub(cur_start) / 2;
        windows[i - 1].own_end_idx = split;
        windows[i].own_start_idx = split;
    }
    if let Some(first) = windows.first_mut() {
        first.own_start_idx = 0;
    }
    if let Some(last) = windows.last_mut() {
        last.own_end_idx = total;
    }
    windows
}

fn resolve_plan_aliases(
    plan: &BookEditPlan,
    alias_to_real: &HashMap<String, String>,
) -> BookEditPlan {
    let ops = plan
        .ops
        .iter()
        .map(|op| match op {
            BookEditOp::SetHeading { block_id, level } => BookEditOp::SetHeading {
                block_id: resolve_block_id(block_id, alias_to_real),
                level: *level,
            },
            BookEditOp::DemoteHeadingToParagraph { block_id } => {
                BookEditOp::DemoteHeadingToParagraph {
                    block_id: resolve_block_id(block_id, alias_to_real),
                }
            }
            BookEditOp::SetSeam {
                from_page,
                to_page,
                action,
            } => BookEditOp::SetSeam {
                from_page: *from_page,
                to_page: *to_page,
                action: *action,
            },
            BookEditOp::RemoveRunningHF { block_ids, reason } => BookEditOp::RemoveRunningHF {
                block_ids: block_ids
                    .iter()
                    .map(|id| resolve_block_id(id, alias_to_real))
                    .collect(),
                reason: reason.clone(),
            },
            BookEditOp::MergeTables {
                first_block_id,
                second_block_id,
            } => BookEditOp::MergeTables {
                first_block_id: resolve_block_id(first_block_id, alias_to_real),
                second_block_id: resolve_block_id(second_block_id, alias_to_real),
            },
        })
        .collect();
    BookEditPlan {
        schema_version: plan.schema_version,
        ops,
    }
}

/// Deterministically merge alias-resolved `BookEditPlan`s emitted across overlapping page windows,
/// deduplicating overlap ops by page order and authoritative window ownership before running the
/// global `O(N)` invariance verifier and atomic rollback.
pub fn merge_window_edit_plans(
    drafts: &[PageDraft],
    window_plans: &[(usize, usize, BookEditPlan)],
) -> BookEditPlan {
    let mut block_order: HashMap<String, (usize, usize)> = HashMap::new();
    let mut page_num_to_idx: HashMap<u32, usize> = HashMap::new();
    for (p_idx, d) in drafts.iter().enumerate() {
        page_num_to_idx.insert(d.page_num, p_idx);
        for (b_idx, blk) in d.blocks.iter().enumerate() {
            if !is_structural_break(blk) {
                block_order
                    .entry(blk.id().to_string())
                    .or_insert((p_idx, b_idx));
            }
        }
    }

    let owns_page = |own_start: usize, own_end: usize, p_idx: Option<usize>| -> bool {
        p_idx.is_some_and(|p| p >= own_start && p < own_end)
    };

    // 1. Heading ops (`SetHeading` / `DemoteHeadingToParagraph`), keyed by real `block_id`.
    let mut heading_ops: HashMap<String, (bool, (usize, usize), BookEditOp)> = HashMap::new();
    // 2. Running H/F removals: track owning preference per `block_id` and preserve page order.
    let mut hf_entries: HashMap<String, (bool, (usize, usize), String)> = HashMap::new();
    // 3. Table merges keyed by `(first_block_id, second_block_id)`.
    let mut table_merges: HashMap<(String, String), (bool, (usize, usize))> = HashMap::new();
    // 4. Cross-page seams keyed by `(from_page, to_page)`.
    let mut seams: HashMap<(u32, u32), (bool, SeamAction)> = HashMap::new();

    for (own_start, own_end, plan) in window_plans {
        for op in &plan.ops {
            match op {
                BookEditOp::SetHeading { block_id, .. }
                | BookEditOp::DemoteHeadingToParagraph { block_id } => {
                    let ord = block_order
                        .get(block_id)
                        .copied()
                        .unwrap_or((usize::MAX, usize::MAX));
                    let is_owner =
                        owns_page(*own_start, *own_end, (ord.0 != usize::MAX).then_some(ord.0));
                    match heading_ops.get(block_id) {
                        Some((prev_owner, _, _)) if *prev_owner && !is_owner => {}
                        Some((prev_owner, _, _)) if *prev_owner == is_owner => {}
                        _ => {
                            heading_ops.insert(block_id.clone(), (is_owner, ord, op.clone()));
                        }
                    }
                }
                BookEditOp::RemoveRunningHF { block_ids, reason } => {
                    for rid in block_ids {
                        let ord = block_order
                            .get(rid)
                            .copied()
                            .unwrap_or((usize::MAX, usize::MAX));
                        let is_owner =
                            owns_page(*own_start, *own_end, (ord.0 != usize::MAX).then_some(ord.0));
                        match hf_entries.get(rid) {
                            Some((prev_owner, _, _)) if *prev_owner && !is_owner => {}
                            Some((prev_owner, _, _)) if *prev_owner == is_owner => {}
                            _ => {
                                hf_entries.insert(rid.clone(), (is_owner, ord, reason.clone()));
                            }
                        }
                    }
                }
                BookEditOp::MergeTables {
                    first_block_id,
                    second_block_id,
                } => {
                    let ord = block_order
                        .get(first_block_id)
                        .copied()
                        .unwrap_or((usize::MAX, usize::MAX));
                    let is_owner =
                        owns_page(*own_start, *own_end, (ord.0 != usize::MAX).then_some(ord.0));
                    let key = (first_block_id.clone(), second_block_id.clone());
                    match table_merges.get(&key) {
                        Some((prev_owner, _)) if *prev_owner && !is_owner => {}
                        Some((prev_owner, _)) if *prev_owner == is_owner => {}
                        _ => {
                            table_merges.insert(key, (is_owner, ord));
                        }
                    }
                }
                BookEditOp::SetSeam {
                    from_page,
                    to_page,
                    action,
                } => {
                    let p_idx = page_num_to_idx.get(from_page).copied();
                    let is_owner = owns_page(*own_start, *own_end, p_idx);
                    let key = (*from_page, *to_page);
                    match seams.get(&key) {
                        Some((prev_owner, _)) if *prev_owner && !is_owner => {}
                        Some((prev_owner, _)) if *prev_owner == is_owner => {}
                        _ => {
                            seams.insert(key, (is_owner, *action));
                        }
                    }
                }
            }
        }
    }

    let mut ops: Vec<BookEditOp> = Vec::new();

    let mut sorted_headings: Vec<((usize, usize), String, BookEditOp)> = heading_ops
        .into_iter()
        .map(|(id, (_, ord, op))| (ord, id, op))
        .collect();
    sorted_headings.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
    ops.extend(sorted_headings.into_iter().map(|(_, _, op)| op));

    // Group `RemoveRunningHF` deterministically by reason while preserving ascending page order.
    let mut sorted_hf: Vec<((usize, usize), String, String)> = hf_entries
        .into_iter()
        .map(|(id, (_, ord, reason))| (ord, id, reason))
        .collect();
    sorted_hf.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
    let mut reason_order: Vec<String> = Vec::new();
    let mut by_reason: HashMap<String, Vec<String>> = HashMap::new();
    for (_, id, reason) in sorted_hf {
        if !by_reason.contains_key(&reason) {
            reason_order.push(reason.clone());
        }
        by_reason.entry(reason).or_default().push(id);
    }
    for reason in reason_order {
        if let Some(block_ids) = by_reason.remove(&reason)
            && !block_ids.is_empty()
        {
            ops.push(BookEditOp::RemoveRunningHF { block_ids, reason });
        }
    }

    let mut sorted_tables: Vec<((usize, usize), String, String)> = table_merges
        .into_iter()
        .map(|((a, b), (_, ord))| (ord, a, b))
        .collect();
    sorted_tables.sort_by(|x, y| {
        x.0.cmp(&y.0)
            .then_with(|| x.1.cmp(&y.1))
            .then_with(|| x.2.cmp(&y.2))
    });
    for (_, first_block_id, second_block_id) in sorted_tables {
        ops.push(BookEditOp::MergeTables {
            first_block_id,
            second_block_id,
        });
    }

    let mut sorted_seams: Vec<(u32, u32, SeamAction)> = seams
        .into_iter()
        .map(|((f, t), (_, act))| (f, t, act))
        .collect();
    sorted_seams.sort_by_key(|&(f, t, _)| (f, t));
    for (from_page, to_page, action) in sorted_seams {
        ops.push(BookEditOp::SetSeam {
            from_page,
            to_page,
            action,
        });
    }

    BookEditPlan {
        schema_version: 1,
        ops,
    }
}

struct WindowExecOk {
    plan: BookEditPlan,
    cache_hit: bool,
    cost: CostEntry,
    in_tok: u64,
    out_tok: u64,
    reas_tok: u64,
    cached_tok: u64,
    est_usd: f64,
}

async fn execute_single_editor_window(
    llm: &dyn BookEditorLlm,
    cache: Option<&DiskCache>,
    cache_namespace: &[u8],
    model: &str,
    built_json: &str,
    rules_prompt: Option<&str>,
    rules_digest: Option<&str>,
) -> Result<WindowExecOk, Box<(String, Option<CostEntry>)>> {
    let cache_key = match rules_digest {
        Some(digest) => DiskCache::compute_key(&[
            cache_namespace,
            model.as_bytes(),
            built_json.as_bytes(),
            digest.as_bytes(),
        ]),
        None => DiskCache::compute_key(&[cache_namespace, model.as_bytes(), built_json.as_bytes()]),
    };
    if let Some(c) = cache
        && let Ok(Some(hit)) = c.get::<CachedBookEditorEntry>(&cache_key)
    {
        let zero_cost = CostEntry {
            provider: "openai_compat_vlm".into(),
            model: hit.model.clone(),
            stage: "book_editor_cache".into(),
            calls: 0,
            input_tokens: 0,
            output_tokens: 0,
            reasoning_tokens: 0,
            cached_tokens: hit.original_cost.input_tokens,
            estimated_usd: 0.0,
        };
        return Ok(WindowExecOk {
            plan: hit.plan,
            cache_hit: true,
            cost: zero_cost,
            in_tok: 0,
            out_tok: 0,
            reas_tok: 0,
            cached_tok: hit.original_cost.input_tokens,
            est_usd: 0.0,
        });
    }

    let system_prompt = match rules_prompt {
        Some(section) => format!(
            "{}\n\n{section}\nApply rules strictly via the typed DSL ops above; never invent prose or break invariance.",
            book_editor_system_prompt()
        ),
        None => book_editor_system_prompt().to_string(),
    };
    let req = TextJsonRequest {
        system_prompt,
        user_prompt: format!("Book structural skeleton JSON:\n{built_json}"),
        max_tokens: BOOK_EDITOR_MAX_TOKENS,
        reasoning_effort: Some(BOOK_EDITOR_REASONING_EFFORT.to_string()),
        temperature: 0.0,
        stage: "book_editor".to_string(),
    };
    let outcome = llm.complete_book_editor(&req).await.map_err(|mut err| {
        let billed = err.take_billed_cost();
        Box::new((format!("llm_error: {err}"), billed))
    })?;

    let plan = parse_book_edit_plan_json(&outcome.raw_content).map_err(|err| {
        Box::new((
            format!("invalid_dsl_json: {err}"),
            Some(outcome.cost.clone()),
        ))
    })?;

    if let Some(c) = cache {
        let entry = CachedBookEditorEntry {
            model: outcome.used_model.clone(),
            raw_content: outcome.raw_content,
            plan: plan.clone(),
            original_cost: outcome.cost.clone(),
        };
        if let Err(err) = c.put(&cache_key, &entry) {
            tracing::warn!(error = %err, "failed to persist book_editor cache entry");
        }
    }

    let c = outcome.cost;
    Ok(WindowExecOk {
        plan,
        cache_hit: false,
        cost: c.clone(),
        in_tok: c.input_tokens,
        out_tok: c.output_tokens,
        reas_tok: c.reasoning_tokens,
        cached_tok: c.cached_tokens,
        est_usd: c.estimated_usd,
    })
}

/// Execute the full Book Editor pass with optional conversion rules.
///
/// When `rules` is `None` or has no enabled rules, prompts and cache keys are byte-for-byte
/// identical to the baseline `book_editor_v1` / `book_editor_v1_win` namespaces.
#[allow(clippy::too_many_arguments)]
pub async fn run_book_editor_with_rules(
    llm: &dyn BookEditorLlm,
    cache: Option<&DiskCache>,
    title: &str,
    lang: LangTag,
    pdf_outline: &[PdfOutlineItem],
    drafts: &mut [PageDraft],
    signals: &[PageSignals],
    rules: Option<&RuleSet>,
) -> BookEditorResult {
    let rules_digest = rules.and_then(RuleSet::cache_digest);
    let rules_prompt = rules.and_then(format_rules_prompt_section);
    let single_ns: &[u8] = if rules_digest.is_some() {
        b"book_editor_v1_rules"
    } else {
        b"book_editor_v1"
    };
    let win_ns: &[u8] = if rules_digest.is_some() {
        b"book_editor_v1_win_rules"
    } else {
        b"book_editor_v1_win"
    };
    let model = llm.model_id().to_string();
    let built = build_book_skeleton(title, lang, pdf_outline, drafts, signals);

    // Single-shot path for books `<= 26,000` estimated tokens (100% cache-key compatible!).
    if built.estimated_tokens <= CHUNKED_SKELETON_TOKEN_THRESHOLD {
        match execute_single_editor_window(
            llm,
            cache,
            single_ns,
            &model,
            &built.json,
            rules_prompt.as_deref(),
            rules_digest.as_deref(),
        )
        .await
        {
            Ok(w) => {
                let applied =
                    apply_book_edit_plan(drafts, &w.plan, &built.alias_to_real, &built.block_geoms);
                return BookEditorResult {
                    drafts_modified: applied.committed && applied.ops_applied > 0,
                    seam_overrides: applied.seam_overrides,
                    telemetry: BookEditorTelemetry {
                        model,
                        cache_hit: w.cache_hit,
                        skeleton_tokens_est: built.estimated_tokens,
                        ops_total: applied.ops_total,
                        ops_applied: applied.ops_applied,
                        ops_rejected: applied.ops_rejected,
                        invariance_score: applied.invariance_score,
                        rolled_back: applied.rolled_back,
                        rollback_reason: applied.rollback_reason,
                        input_tokens: w.in_tok,
                        output_tokens: w.out_tok,
                        reasoning_tokens: w.reas_tok,
                        cached_tokens: w.cached_tok,
                        estimated_usd: w.est_usd,
                    },
                    cost_to_record: Some(w.cost),
                };
            }
            Err(boxed) => {
                let (reason, billed) = *boxed;
                let (it, ot, rt, ct, usd) = billed
                    .as_ref()
                    .map(|c| {
                        (
                            c.input_tokens,
                            c.output_tokens,
                            c.reasoning_tokens,
                            c.cached_tokens,
                            c.estimated_usd,
                        )
                    })
                    .unwrap_or((0, 0, 0, 0, 0.0));
                return BookEditorResult {
                    drafts_modified: false,
                    seam_overrides: HashMap::new(),
                    telemetry: BookEditorTelemetry {
                        model,
                        cache_hit: false,
                        skeleton_tokens_est: built.estimated_tokens,
                        ops_total: 0,
                        ops_applied: 0,
                        ops_rejected: 0,
                        invariance_score: 1.0,
                        rolled_back: true,
                        rollback_reason: Some(reason),
                        input_tokens: it,
                        output_tokens: ot,
                        reasoning_tokens: rt,
                        cached_tokens: ct,
                        estimated_usd: usd,
                    },
                    cost_to_record: billed,
                };
            }
        }
    }

    // Chunked overlapping window path for mega-books (`> 26K` estimated tokens, e.g. 300p+).
    let windows = partition_book_skeleton_windows(title, lang, pdf_outline, drafts, signals);
    let max_window_tokens = windows
        .iter()
        .map(|w| w.built.estimated_tokens)
        .max()
        .unwrap_or(0);
    tracing::info!(
        total_pages = drafts.len(),
        full_skeleton_tokens_est = built.estimated_tokens,
        window_count = windows.len(),
        max_window_tokens,
        "book_editor skeleton exceeded 26K cap; running overlapping chunked windows"
    );

    let mut all_cache_hit = !windows.is_empty();
    let mut agg_cost = CostEntry {
        provider: "openai_compat_vlm".into(),
        model: model.clone(),
        stage: "book_editor".into(),
        calls: 0,
        input_tokens: 0,
        output_tokens: 0,
        reasoning_tokens: 0,
        cached_tokens: 0,
        estimated_usd: 0.0,
    };
    let mut in_tok = 0u64;
    let mut out_tok = 0u64;
    let mut reas_tok = 0u64;
    let mut cached_tok = 0u64;
    let mut est_usd = 0.0f64;
    let mut resolved_windows: Vec<(usize, usize, BookEditPlan)> = Vec::with_capacity(windows.len());

    for (win_idx, win) in windows.iter().enumerate() {
        match execute_single_editor_window(
            llm,
            cache,
            win_ns,
            &model,
            &win.built.json,
            rules_prompt.as_deref(),
            rules_digest.as_deref(),
        )
        .await
        {
            Ok(w) => {
                all_cache_hit &= w.cache_hit;
                agg_cost.calls += w.cost.calls;
                agg_cost.input_tokens += w.cost.input_tokens;
                agg_cost.output_tokens += w.cost.output_tokens;
                agg_cost.reasoning_tokens += w.cost.reasoning_tokens;
                agg_cost.cached_tokens += w.cost.cached_tokens;
                agg_cost.estimated_usd += w.cost.estimated_usd;
                in_tok += w.in_tok;
                out_tok += w.out_tok;
                reas_tok += w.reas_tok;
                cached_tok += w.cached_tok;
                est_usd += w.est_usd;
                let resolved = resolve_plan_aliases(&w.plan, &win.built.alias_to_real);
                resolved_windows.push((win.own_start_idx, win.own_end_idx, resolved));
            }
            Err(boxed) => {
                let (reason, billed) = *boxed;
                if let Some(c) = billed {
                    agg_cost.calls += c.calls;
                    agg_cost.input_tokens += c.input_tokens;
                    agg_cost.output_tokens += c.output_tokens;
                    agg_cost.reasoning_tokens += c.reasoning_tokens;
                    agg_cost.cached_tokens += c.cached_tokens;
                    agg_cost.estimated_usd += c.estimated_usd;
                    in_tok += c.input_tokens;
                    out_tok += c.output_tokens;
                    reas_tok += c.reasoning_tokens;
                    cached_tok += c.cached_tokens;
                    est_usd += c.estimated_usd;
                }
                let cost_opt =
                    (agg_cost.calls > 0 || agg_cost.cached_tokens > 0).then_some(agg_cost);
                return BookEditorResult {
                    drafts_modified: false,
                    seam_overrides: HashMap::new(),
                    telemetry: BookEditorTelemetry {
                        model,
                        cache_hit: false,
                        skeleton_tokens_est: max_window_tokens,
                        ops_total: 0,
                        ops_applied: 0,
                        ops_rejected: 0,
                        invariance_score: 1.0,
                        rolled_back: true,
                        rollback_reason: Some(format!("window_{win_idx}_{reason}")),
                        input_tokens: in_tok,
                        output_tokens: out_tok,
                        reasoning_tokens: reas_tok,
                        cached_tokens: cached_tok,
                        estimated_usd: est_usd,
                    },
                    cost_to_record: cost_opt,
                };
            }
        }
    }

    if all_cache_hit {
        agg_cost.stage = "book_editor_cache".into();
    }
    let merged_plan = merge_window_edit_plans(drafts, &resolved_windows);
    let empty_aliases = HashMap::new();
    let applied = apply_book_edit_plan(drafts, &merged_plan, &empty_aliases, &built.block_geoms);
    BookEditorResult {
        drafts_modified: applied.committed && applied.ops_applied > 0,
        seam_overrides: applied.seam_overrides,
        telemetry: BookEditorTelemetry {
            model,
            cache_hit: all_cache_hit,
            skeleton_tokens_est: max_window_tokens,
            ops_total: applied.ops_total,
            ops_applied: applied.ops_applied,
            ops_rejected: applied.ops_rejected,
            invariance_score: applied.invariance_score,
            rolled_back: applied.rolled_back,
            rollback_reason: applied.rollback_reason,
            input_tokens: in_tok,
            output_tokens: out_tok,
            reasoning_tokens: reas_tok,
            cached_tokens: cached_tok,
            estimated_usd: est_usd,
        },
        cost_to_record: Some(agg_cost),
    }
}

/// Execute the full Book Editor pass: skeleton -> SHA-256 disk cache -> single LLM call (or
/// overlapping `< 26K`-token page windows when full skeleton exceeds `26,000` tokens) ->
/// stack-aware JSON parse -> `O(N)` invariance-verified transactional apply with atomic rollback.
pub async fn run_book_editor(
    llm: &dyn BookEditorLlm,
    cache: Option<&DiskCache>,
    title: &str,
    lang: LangTag,
    pdf_outline: &[PdfOutlineItem],
    drafts: &mut [PageDraft],
    signals: &[PageSignals],
) -> BookEditorResult {
    run_book_editor_with_rules(llm, cache, title, lang, pdf_outline, drafts, signals, None).await
}

/// Linear `O(N)` body-text invariance score (strict lower bound on normalized edit similarity).
/// Returns `1.0` on exact equality and `(common_prefix + common_suffix) / max_len` otherwise.
pub fn linear_invariance_score(pre: &str, post: &str) -> f64 {
    if pre == post {
        return 1.0;
    }
    let a: Vec<char> = pre.chars().collect();
    let b: Vec<char> = post.chars().collect();
    let max_len = a.len().max(b.len());
    if max_len == 0 {
        return 1.0;
    }
    let prefix = a.iter().zip(b.iter()).take_while(|(x, y)| x == y).count();
    let suffix = a[prefix..]
        .iter()
        .rev()
        .zip(b[prefix..].iter().rev())
        .take_while(|(x, y)| x == y)
        .count();
    let matched = (prefix + suffix).min(max_len);
    matched as f64 / max_len as f64
}

fn canonical_prose_text(drafts: &[PageDraft], excluded_ids: &HashSet<String>) -> String {
    let mut raw = String::new();
    for draft in drafts {
        for blk in &draft.blocks {
            if is_structural_break(blk)
                || matches!(blk, Block::Table { .. })
                || excluded_ids.contains(blk.id())
            {
                continue;
            }
            push_canonical_chars(&blk.plain_text(), &mut raw);
        }
    }
    raw
}

fn canonical_table_text(drafts: &[PageDraft], skips: &HashMap<String, TableSkipSpec>) -> String {
    let mut raw = String::new();
    for draft in drafts {
        for blk in &draft.blocks {
            let Block::Table {
                id, headers, rows, ..
            } = blk
            else {
                continue;
            };
            let spec = skips.get(id).copied().unwrap_or_default();
            if !spec.skip_headers {
                for r in headers {
                    push_canonical_row(r, &mut raw);
                }
            }
            let start = usize::from(spec.skip_first_row);
            for r in rows.iter().skip(start) {
                push_canonical_row(r, &mut raw);
            }
        }
    }
    raw
}

fn push_canonical_row(row: &TableRow, out: &mut String) {
    for cell in &row.cells {
        let txt: String = cell.content.iter().map(Inline::plain_text).collect();
        push_canonical_chars(&txt, out);
        out.push('|');
    }
}

fn push_canonical_chars(text: &str, out: &mut String) {
    for ch in text.nfc() {
        if !ch.is_whitespace() && ch != '\u{00AD}' {
            out.push(ch);
        }
    }
}

fn verify_block_id_conservation(
    pre: &[PageDraft],
    post: &[PageDraft],
    removed_hf: &HashSet<String>,
    merged_tables: &HashSet<String>,
) -> bool {
    let mut expected: HashMap<&str, usize> = HashMap::new();
    for draft in pre {
        for blk in &draft.blocks {
            if is_structural_break(blk) {
                continue;
            }
            let id = blk.id();
            if removed_hf.contains(id) || merged_tables.contains(id) {
                continue;
            }
            *expected.entry(id).or_insert(0) += 1;
        }
    }
    for draft in post {
        for blk in &draft.blocks {
            if is_structural_break(blk) {
                continue;
            }
            let Some(cnt) = expected.get_mut(blk.id()) else {
                return false;
            };
            if *cnt == 0 {
                return false;
            }
            *cnt -= 1;
        }
    }
    expected.values().all(|&c| c == 0)
}

fn is_admissible_hf_removal(
    blk: &Block,
    geom: Option<&BlockGeom>,
    hf_counts: &HashMap<String, HashSet<u32>>,
) -> Result<(), &'static str> {
    match blk {
        Block::Paragraph { human_locked, .. } if *human_locked => {
            return Err("human_locked_block");
        }
        Block::Paragraph { .. } | Block::Heading { .. } => {}
        _ => return Err("non_hf_block_kind"),
    }

    let txt = collapse_ws(&blk.plain_text());
    let char_len = txt.chars().count();
    if char_len == 0 {
        return Err("empty_block");
    }
    if char_len > MAX_HF_CHARS {
        return Err("too_long_for_hf");
    }
    if has_currency_symbol(&txt) {
        return Err("contains_currency_symbol");
    }
    if has_contact_cues(&txt) {
        return Err("contains_contact_cues");
    }
    if is_non_biblio_multi_numeric(&txt) {
        return Err("multi_numeric_non_masthead");
    }

    let in_edge_band = geom
        .and_then(|g| g.bbox)
        .is_some_and(|b| b.top < EDGE_BAND_FRAC || b.bottom > 1.0 - EDGE_BAND_FRAC);
    let key = normalize_hf_key_basic(&txt);
    let repeats_across_pages = !key.is_empty() && hf_counts.get(&key).is_some_and(|s| s.len() >= 2);
    let is_folio_or_masthead = is_page_number_line_basic(&txt) || looks_like_journal_masthead(&txt);

    if in_edge_band || repeats_across_pages || is_folio_or_masthead {
        Ok(())
    } else {
        Err("not_edge_or_repeated_or_folio")
    }
}

fn has_currency_symbol(text: &str) -> bool {
    text.chars()
        .any(|c| matches!(c, '₩' | '$' | '¥' | '€' | '£'))
}

fn has_contact_cues(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    lower.contains("corresponding author")
        || lower.contains("e-mail")
        || lower.contains("email:")
        || lower.contains("tel:")
        || lower.contains("tel.")
        || lower.contains("fax:")
        || text.contains("교신저자")
        || text.contains("연락처")
        || text.split_whitespace().any(|tok| {
            let trimmed =
                tok.trim_matches(|c: char| matches!(c, '(' | ')' | ',' | ';' | '<' | '>'));
            if let Some((local, domain)) = trimmed.split_once('@') {
                !local.is_empty() && domain.contains('.') && domain.len() >= 4
            } else {
                false
            }
        })
}

fn is_non_biblio_multi_numeric(text: &str) -> bool {
    if is_page_number_line_basic(text) || looks_like_journal_masthead(text) {
        return false;
    }
    let numeric_tokens = text
        .split_whitespace()
        .filter(|tok| {
            tok.chars().any(|c| c.is_ascii_digit())
                && tok.chars().all(|c| {
                    c.is_ascii_digit()
                        || matches!(c, ',' | '.' | '%' | '+' | '-' | '(' | ')' | '/' | ':')
                })
        })
        .count();
    numeric_tokens >= 3
}

fn looks_like_journal_masthead(text: &str) -> bool {
    let trimmed = text.trim();
    if trimmed.is_empty() || trimmed.chars().count() > MAX_HF_CHARS {
        return false;
    }
    let lower = trimmed.to_ascii_lowercase();
    if lower.contains("issn")
        || lower.contains("doi:")
        || lower.contains("doi.org")
        || lower.contains("www.")
        || lower.contains("http://")
        || lower.contains("https://")
        || lower.contains("journal")
        || lower.contains("weekly report")
        || lower.contains("proceedings")
        || lower.contains("transactions")
    {
        return true;
    }
    if trimmed.chars().any(|c| c.is_ascii_digit())
        && (trimmed.contains('권')
            || trimmed.contains('호')
            || trimmed.contains('巻')
            || trimmed.contains('卷')
            || trimmed.contains('号')
            || trimmed.contains('號'))
    {
        return true;
    }
    lower.split_whitespace().any(|tok| {
        let clean =
            tok.trim_matches(|c: char| matches!(c, ',' | ';' | ':' | '(' | ')' | '[' | ']'));
        matches!(
            clean,
            "vol" | "vol." | "no" | "no." | "issue" | "pp" | "pp." | "p."
        ) || clean.starts_with("vol.")
            || clean.starts_with("no.")
            || clean.starts_with("pp.")
    })
}

fn is_page_number_line_basic(text: &str) -> bool {
    let t = text
        .trim()
        .trim_matches(|c: char| matches!(c, '-' | '–' | '—' | '·' | '|' | '[' | ']' | '(' | ')'))
        .trim();
    if t.is_empty() || t.chars().count() > 20 {
        return false;
    }
    if t.chars().all(|c| c.is_ascii_digit()) {
        return true;
    }
    let lower = t.to_ascii_lowercase();
    if let Some(rest) = lower
        .strip_prefix("page ")
        .or_else(|| lower.strip_prefix("p. "))
        .or_else(|| lower.strip_prefix("p."))
    {
        let cleaned = rest.trim().replace(" of ", "/");
        return cleaned.split('/').all(|part| {
            let p = part.trim();
            !p.is_empty() && p.chars().all(|c| c.is_ascii_digit())
        });
    }
    if let Some((a, b)) = t.split_once('/') {
        let (a, b) = (a.trim(), b.trim());
        if !a.is_empty()
            && !b.is_empty()
            && a.chars().all(|c| c.is_ascii_digit())
            && b.chars().all(|c| c.is_ascii_digit())
        {
            return true;
        }
    }
    if let Some(stem) = t
        .strip_prefix('제')
        .unwrap_or(t)
        .strip_suffix("쪽")
        .or_else(|| t.strip_suffix("페이지"))
        .or_else(|| t.strip_prefix('第').and_then(|s| s.strip_suffix('頁')))
        .or_else(|| t.strip_prefix('第').and_then(|s| s.strip_suffix('页')))
        .or_else(|| t.strip_suffix('頁'))
        .or_else(|| t.strip_suffix('页'))
    {
        let core = stem.trim();
        if !core.is_empty() && core.chars().all(|c| c.is_ascii_digit()) {
            return true;
        }
    }
    t.len() <= 7
        && t.bytes()
            .all(|b| matches!(b.to_ascii_lowercase(), b'i' | b'v' | b'x' | b'l' | b'c'))
}

fn normalize_hf_key_basic(text: &str) -> String {
    let trimmed = text.trim();
    if trimmed.is_empty() || has_currency_symbol(trimmed) {
        return String::new();
    }
    let mut out = String::with_capacity(trimmed.len());
    let mut prev_digit = false;
    let mut prev_space = false;
    for ch in trimmed.nfc() {
        if ch.is_ascii_digit() {
            if !prev_digit {
                out.push('#');
            }
            prev_digit = true;
            prev_space = false;
        } else if ch.is_whitespace() {
            if !prev_space && !out.is_empty() {
                out.push(' ');
            }
            prev_space = true;
            prev_digit = false;
        } else {
            out.push(ch.to_ascii_lowercase());
            prev_digit = false;
            prev_space = false;
        }
    }
    out.trim().to_string()
}

fn collect_hf_page_counts(drafts: &[PageDraft]) -> HashMap<String, HashSet<u32>> {
    let mut counts: HashMap<String, HashSet<u32>> = HashMap::new();
    for draft in drafts {
        for blk in &draft.blocks {
            if !matches!(blk, Block::Paragraph { .. } | Block::Heading { .. }) {
                continue;
            }
            let txt = collapse_ws(&blk.plain_text());
            if txt.is_empty() || txt.chars().count() > MAX_HF_CHARS {
                continue;
            }
            let key = normalize_hf_key_basic(&txt);
            if !key.is_empty() {
                counts.entry(key).or_default().insert(draft.page_num);
            }
        }
    }
    counts
}

fn build_block_geom_index(
    drafts: &[PageDraft],
    signals: &[PageSignals],
) -> HashMap<String, BlockGeom> {
    let sig_by_page: HashMap<u32, &PageSignals> = signals.iter().map(|s| (s.page_num, s)).collect();
    let mut out = HashMap::new();
    for draft in drafts {
        let sig = sig_by_page.get(&draft.page_num).copied();
        for blk in &draft.blocks {
            if is_structural_break(blk) {
                continue;
            }
            if let Block::Figure {
                id, original_bbox, ..
            } = blk
            {
                out.insert(
                    id.clone(),
                    BlockGeom {
                        bbox: *original_bbox,
                        font_pt: None,
                    },
                );
                continue;
            }
            if let Some(s) = sig
                && !s.spans.is_empty()
                && let Some(geom) = match_block_geom_from_spans(blk, s)
            {
                out.insert(blk.id().to_string(), geom);
            }
        }
    }
    out
}

fn match_block_geom_from_spans(blk: &Block, sig: &PageSignals) -> Option<BlockGeom> {
    let target: String = blk
        .plain_text()
        .chars()
        .filter(|c| !c.is_whitespace())
        .take(18)
        .collect();
    if target.is_empty() {
        return None;
    }
    let mut matched = Vec::new();
    let mut acc = String::new();
    let mut started = false;
    for sp in &sig.spans {
        if sp.tr_mode == 3 || sp.is_occluded {
            continue;
        }
        let s_clean: String = sp.text.chars().filter(|c| !c.is_whitespace()).collect();
        if s_clean.is_empty() {
            continue;
        }
        if !started {
            if s_clean.starts_with(target.as_str())
                || target.starts_with(s_clean.as_str())
                || s_clean.contains(target.as_str())
            {
                started = true;
                matched.push(sp);
                acc.push_str(&s_clean);
                if acc.len() >= target.len() {
                    break;
                }
            }
        } else {
            matched.push(sp);
            acc.push_str(&s_clean);
            if acc.len() >= target.len() {
                break;
            }
        }
    }
    if matched.is_empty() {
        return None;
    }
    let top = matched.iter().map(|s| s.bbox.top).fold(1.0f32, f32::min);
    let bottom = matched.iter().map(|s| s.bbox.bottom).fold(0.0f32, f32::max);
    let left = matched.iter().map(|s| s.bbox.left).fold(1.0f32, f32::min);
    let right = matched.iter().map(|s| s.bbox.right).fold(0.0f32, f32::max);
    let bbox = NormBox::try_new(top, bottom, left, right).ok();
    let mut chars_sum = 0usize;
    let mut pt_sum = 0.0f32;
    for sp in &matched {
        let len = sp.text.chars().count();
        if len > 0 && sp.size_pt > 0.0 {
            chars_sum += len;
            pt_sum += sp.size_pt * len as f32;
        }
    }
    let font_pt = if chars_sum > 0 {
        Some(((pt_sum / chars_sum as f32) * 10.0).round() / 10.0)
    } else {
        None
    };
    Some(BlockGeom { bbox, font_pt })
}

fn find_block_pos(drafts: &[PageDraft], id: &str) -> Option<(usize, usize)> {
    for (di, draft) in drafts.iter().enumerate() {
        for (bi, blk) in draft.blocks.iter().enumerate() {
            if blk.id() == id {
                return Some((di, bi));
            }
        }
    }
    None
}

fn find_block_mut<'a>(drafts: &'a mut [PageDraft], id: &str) -> Option<(bool, &'a mut Block)> {
    for draft in drafts.iter_mut() {
        let locked = draft.human_locked;
        for blk in &mut draft.blocks {
            if blk.id() == id {
                return Some((locked, blk));
            }
        }
    }
    None
}

fn has_intervening_table(
    drafts: &[PageDraft],
    first: (usize, usize),
    second: (usize, usize),
) -> bool {
    for (di, draft) in drafts.iter().enumerate().take(second.0 + 1).skip(first.0) {
        let start = if di == first.0 { first.1 + 1 } else { 0 };
        let end = if di == second.0 {
            second.1
        } else {
            draft.blocks.len()
        };
        if draft.blocks[start..end]
            .iter()
            .any(|b| matches!(b, Block::Table { .. }))
        {
            return true;
        }
    }
    false
}

fn resolve_block_id(id: &str, alias_to_real: &HashMap<String, String>) -> String {
    alias_to_real
        .get(id)
        .cloned()
        .unwrap_or_else(|| id.to_string())
}

fn alias_of(real_to_alias: &HashMap<String, String>, real_id: &str) -> String {
    real_to_alias
        .get(real_id)
        .cloned()
        .unwrap_or_else(|| real_id.to_string())
}

fn is_structural_break(blk: &Block) -> bool {
    matches!(blk, Block::PageBreak { .. } | Block::ThematicBreak { .. })
}

fn block_kind_short(blk: &Block) -> &'static str {
    match blk {
        Block::Heading { .. } => "h",
        Block::Paragraph { .. } => "p",
        Block::List { .. } => "li",
        Block::Blockquote { .. } => "bq",
        Block::CodeBlock { .. } => "code",
        Block::Table { .. } => "tbl",
        Block::Figure { .. } => "fig",
        Block::Equation { .. } => "eq",
        Block::Callout { .. } => "call",
        Block::FootnoteDef { .. } => "fn",
        Block::ThematicBreak { .. } => "hr",
        Block::PageBreak { .. } => "pb",
    }
}

fn validate_seam_merge_admissible(
    from_draft: &PageDraft,
    to_draft: &PageDraft,
) -> Result<(), &'static str> {
    let Some(from_idx) = unspine_core::cjk::find_last_seam_prose_idx(&from_draft.blocks) else {
        return Err("from_page_no_non_floating_block");
    };
    let from_blk = &from_draft.blocks[from_idx];
    if matches!(
        from_blk,
        Block::Heading { .. } | Block::List { .. } | Block::ThematicBreak { .. }
    ) {
        return Err("from_block_heading_list_or_scene_break");
    }
    let from_raw = from_blk.plain_text();
    let from_trim = from_raw.trim_end();
    if from_trim.trim().is_empty() {
        return Err("from_block_empty");
    }
    if unspine_core::cjk::block_ends_with_terminal_punct(from_blk) {
        return Err("from_block_terminal_punct");
    }
    if unspine_core::cjk::is_scene_break(from_trim.trim()) {
        return Err("from_block_scene_break");
    }

    let Some(to_idx) = unspine_core::cjk::find_first_seam_prose_idx(&to_draft.blocks) else {
        return Err("to_page_no_non_floating_block");
    };
    let to_blk = &to_draft.blocks[to_idx];
    if matches!(
        to_blk,
        Block::Heading { .. } | Block::List { .. } | Block::ThematicBreak { .. }
    ) {
        return Err("to_block_heading_list_or_scene_break");
    }
    let to_raw = to_blk.plain_text();
    if to_raw.trim().is_empty() {
        return Err("to_block_empty");
    }
    if unspine_core::cjk::is_scene_break(to_raw.trim()) {
        return Err("to_block_scene_break");
    }
    if to_raw.starts_with('\u{3000}') || to_raw.starts_with("  ") {
        return Err("to_block_indented_paragraph");
    }
    Ok(())
}

fn collapse_ws(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn truncate_head(s: &str, max_chars: usize) -> String {
    let mut chars = s.chars();
    let head: String = chars.by_ref().take(max_chars).collect();
    head
}

fn truncate_tail(s: &str, max_chars: usize) -> String {
    let chars: Vec<char> = s.chars().collect();
    let start = chars.len().saturating_sub(max_chars);
    chars[start..].iter().collect()
}

fn round_bbox(b: NormBox) -> [f32; 4] {
    let r = |v: f32| (v * 1000.0).round() / 1000.0;
    [r(b.top), r(b.bottom), r(b.left), r(b.right)]
}

fn logical_table_cols(headers: &[TableRow], rows: &[TableRow]) -> usize {
    headers
        .iter()
        .chain(rows.iter())
        .map(|row| {
            row.cells
                .iter()
                .map(|c| c.colspan.max(1) as usize)
                .sum::<usize>()
        })
        .max()
        .unwrap_or(0)
}

fn table_header_preview(headers: &[TableRow], rows: &[TableRow]) -> String {
    let src = headers.first().or_else(|| rows.first());
    let Some(row) = src else {
        return String::new();
    };
    row.cells
        .iter()
        .map(|c| collapse_ws(&c.content.iter().map(Inline::plain_text).collect::<String>()))
        .collect::<Vec<_>>()
        .join(" | ")
}

fn caption_canonical(cap: &Option<Vec<Inline>>) -> String {
    let Some(inls) = cap else {
        return String::new();
    };
    let mut out = String::new();
    for inl in inls {
        push_canonical_chars(&inl.plain_text(), &mut out);
    }
    out
}

fn rows_canonical(rows: &[TableRow]) -> String {
    let mut out = String::new();
    for r in rows {
        push_canonical_row(r, &mut out);
    }
    out
}

fn row_sig(row: &TableRow) -> String {
    row.cells
        .iter()
        .map(|c| {
            collapse_ws(&c.content.iter().map(Inline::plain_text).collect::<String>())
                .to_lowercase()
        })
        .collect::<Vec<_>>()
        .join("\x1f")
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use unspine_core::{
        AnchorTrust, OriginTier, PageRoute, PageTextHealth, PageTransform, PageVerifyState,
        RawTextSpan, SpanTrust, TableCell, TableRenderMode, WritingDirection,
    };

    use super::*;

    fn para(id: &str, page: u32, text: &str) -> Block {
        Block::Paragraph {
            id: id.into(),
            content: vec![Inline::Text { text: text.into() }],
            source_page: page,
            origin: OriginTier::VlmPrimary,
            human_locked: false,
        }
    }

    fn heading(id: &str, page: u32, level: u8, text: &str) -> Block {
        Block::Heading {
            id: id.into(),
            level,
            content: vec![Inline::Text { text: text.into() }],
            source_page: page,
            origin: OriginTier::VlmPrimary,
        }
    }

    fn table_blk(id: &str, page: u32, hdrs: &[&str], data: &[&[&str]]) -> Block {
        Block::Table {
            id: id.into(),
            caption: None,
            headers: if hdrs.is_empty() {
                Vec::new()
            } else {
                vec![TableRow {
                    cells: hdrs
                        .iter()
                        .map(|h| TableCell {
                            content: vec![Inline::Text { text: (*h).into() }],
                            colspan: 1,
                            rowspan: 1,
                            is_header: true,
                        })
                        .collect(),
                }]
            },
            rows: data
                .iter()
                .map(|r| TableRow {
                    cells: r
                        .iter()
                        .map(|c| TableCell {
                            content: vec![Inline::Text { text: (*c).into() }],
                            colspan: 1,
                            rowspan: 1,
                            is_header: false,
                        })
                        .collect(),
                })
                .collect(),
            render_mode: TableRenderMode::NativeHtml,
            fallback_asset_id: None,
            original_bbox: None,
            source_page: page,
        }
    }

    fn draft(page: u32, blocks: Vec<Block>) -> PageDraft {
        PageDraft {
            page_num: page,
            revision: 1,
            route: PageRoute::VlmAnchored,
            anchor_trust: AnchorTrust::High,
            verify_state: PageVerifyState::Verified,
            human_locked: false,
            writing_direction: WritingDirection::LtrHorizontal,
            printed_folio: Some(page.to_string()),
            is_chapter_break: false,
            continues_prev_page: false,
            continues_next_page: false,
            blocks,
            slot_accounting: Vec::new(),
            dropped_elements: Vec::new(),
            anchor_discrepancies: Vec::new(),
            uncertainty_flags: Vec::new(),
            degraded: None,
        }
    }

    fn signal_with_spans(page: u32, spans: Vec<RawTextSpan>) -> PageSignals {
        PageSignals {
            page_num: page,
            transform: PageTransform {
                page_index: page,
                source_pdf_page: page,
                spread_half: None,
                width_pt: 595.0,
                height_pt: 842.0,
                rotation_deg: 0,
                deskew_deg: 0.0,
            },
            spans,
            sanitized_text: String::new(),
            text_health: PageTextHealth::default(),
            images: Vec::new(),
            vectors: Vec::new(),
            image_coverage_pct: 0.0,
            detected_lang: LangTag::En,
            writing_direction: WritingDirection::LtrHorizontal,
            likely_two_column: false,
            is_blank: false,
        }
    }

    fn span(text: &str, bbox: [f32; 4], size_pt: f32) -> RawTextSpan {
        RawTextSpan {
            text: text.into(),
            bbox: NormBox::from(bbox),
            font_name: "Test".into(),
            size_pt,
            weight_est: 400,
            is_italic: false,
            is_mono: false,
            angle_deg: 0.0,
            tr_mode: 0,
            fill_alpha: 1.0,
            is_occluded: false,
            trust: SpanTrust::Clean,
        }
    }

    struct MockBookEditorLlm {
        model: String,
        response: Mutex<Result<String, AppError>>,
        calls: AtomicUsize,
    }

    #[async_trait]
    impl BookEditorLlm for MockBookEditorLlm {
        fn model_id(&self) -> &str {
            &self.model
        }

        async fn complete_book_editor(
            &self,
            _req: &TextJsonRequest,
        ) -> Result<TextJsonOutcome, AppError> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            let res = self.response.lock().unwrap();
            match &*res {
                Ok(raw) => Ok(TextJsonOutcome {
                    raw_content: raw.clone(),
                    finish_reason: "stop".into(),
                    cost: CostEntry {
                        provider: "mock".into(),
                        model: self.model.clone(),
                        stage: "book_editor".into(),
                        calls: 1,
                        input_tokens: 1200,
                        output_tokens: 150,
                        reasoning_tokens: 20,
                        cached_tokens: 0,
                        estimated_usd: 0.00063,
                    },
                    used_model: self.model.clone(),
                    used_reasoning_effort: Some("low".into()),
                    downgraded_params: Vec::new(),
                }),
                Err(e) => Err(AppError::Transient(e.to_string())),
            }
        }
    }

    #[test]
    fn model_suffix_resolution_preserves_env_prefix_without_hardcoding() {
        let mut base = VisionConfig {
            model: "my-org/team-a/muse-ember-1.1".into(),
            ..Default::default()
        };

        assert!(resolve_book_editor_config(None, &base).is_none());
        assert!(resolve_book_editor_config(Some("off"), &base).is_none());
        assert!(resolve_book_editor_config(Some("  "), &base).is_none());

        let same = resolve_book_editor_config(Some("same"), &base).unwrap();
        assert_eq!(same.model, "my-org/team-a/muse-ember-1.1");
        assert_eq!(same.reasoning_effort.as_deref(), Some("low"));
        assert_eq!(same.max_tokens, 8192);

        let spark = resolve_book_editor_config(Some("spark"), &base).unwrap();
        assert_eq!(spark.model, "my-org/team-a/muse-spark-1.3");
        assert!((spark.input_usd_per_1m - 0.35).abs() < 1e-9);
        assert!((spark.output_usd_per_1m - 1.40).abs() < 1e-9);

        let wonder = resolve_book_editor_config(Some("wonder"), &base).unwrap();
        assert_eq!(wonder.model, "my-org/team-a/muse-wonder-1.0");
        assert!((wonder.input_usd_per_1m - 1.50).abs() < 1e-9);
        assert!((wonder.output_usd_per_1m - 6.00).abs() < 1e-9);

        // Bare vision model produces bare spark/wonder IDs with zero prefix added.
        base.model = "muse-ember-1.1".into();
        assert_eq!(
            resolve_book_editor_config(Some("spark"), &base)
                .unwrap()
                .model,
            "muse-spark-1.3"
        );
        assert_eq!(
            resolve_book_editor_config(Some("custom/editor-v9"), &base)
                .unwrap()
                .model,
            "custom/editor-v9"
        );
    }

    #[test]
    fn skeleton_200_page_en_and_cjk_stay_under_30k_tokens() {
        let mut en_drafts = Vec::with_capacity(200);
        let mut ko_drafts = Vec::with_capacity(200);
        let mut outline = Vec::new();
        for p in 1..=200u32 {
            let mut en_blocks = vec![para(&format!("p{p}_hdr"), p, "Journal of Systems Research")];
            let mut ko_blocks = vec![para(
                &format!("kp{p}_hdr"),
                p,
                "한국시스템연구지 제12권 제3호",
            )];
            if p % 10 == 1 {
                en_blocks.push(heading(
                    &format!("p{p}_h"),
                    p,
                    1,
                    &format!("Chapter {p}: Overview"),
                ));
                ko_blocks.push(heading(
                    &format!("kp{p}_h"),
                    p,
                    1,
                    &format!("제{p}장 시스템 개요"),
                ));
                outline.push(PdfOutlineItem {
                    title: format!("Chapter {p}"),
                    level: 1,
                    page_num: p,
                });
            }
            en_blocks.push(para(
                &format!("p{p}_b1"),
                p,
                &"This opening body paragraph contains realistic multi-sentence prose across the page width without ending prematurely ".repeat(4),
            ));
            en_blocks.push(para(
                &format!("p{p}_b2"),
                p,
                &"Interior long paragraph that must NOT be dumped into the skeleton JSON "
                    .repeat(8),
            ));
            if p % 10 == 0 {
                en_blocks.push(table_blk(
                    &format!("p{p}_t"),
                    p,
                    &["Metric", "Value"],
                    &[&["Latency", "12ms"]],
                ));
                ko_blocks.push(table_blk(
                    &format!("kp{p}_t"),
                    p,
                    &["지표", "값"],
                    &[&["지연시간", "12ms"]],
                ));
            }
            en_blocks.push(para(
                &format!("p{p}_b3"),
                p,
                &"Closing paragraph continuing across the page seam with ample context words "
                    .repeat(3),
            ));
            en_blocks.push(para(&format!("p{p}_ftr"), p, &format!("{p}")));

            ko_blocks.push(para(
                &format!("kp{p}_b1"),
                p,
                &"이 문단은 페이지 시작 부분에 배치된 실제 한국어 본문 텍스트로서 구조 편집을 위한 최소 문맥을 제공합니다. ".repeat(4),
            ));
            ko_blocks.push(para(
                &format!("kp{p}_b2"),
                p,
                &"내부 긴 문단은 절대 스켈레톤 JSON에 전체 포함되면 안 됩니다. ".repeat(10),
            ));
            ko_blocks.push(para(
                &format!("kp{p}_b3"),
                p,
                &"페이지 마지막 문단은 다음 페이지와 문장이 이어지는지 판별하는 데 필요한 끝부분입니다 ".repeat(3),
            ));
            ko_blocks.push(para(&format!("kp{p}_ftr"), p, &format!("- {p} -")));

            en_drafts.push(draft(p, en_blocks));
            ko_drafts.push(draft(p, ko_blocks));
        }

        let en_skel = build_book_skeleton("EN Book", LangTag::En, &outline, &en_drafts, &[]);
        assert!(
            en_skel.estimated_tokens < 30_000,
            "EN 200p skeleton too large: {} tokens",
            en_skel.estimated_tokens
        );
        assert!(
            !en_skel.json.contains("Interior long paragraph"),
            "interior prose must never be dumped into skeleton"
        );
        // Running header appears across all 200 pages.
        assert_eq!(en_skel.skeleton.pages[0].edge[0].f, 200);
        // Table on page 10 captured with row/col metadata.
        assert_eq!(en_skel.skeleton.pages[9].tbl.len(), 1);
        assert_eq!(en_skel.skeleton.pages[9].tbl[0].c, 2);

        let ko_skel = build_book_skeleton("KO Book", LangTag::Ko, &outline, &ko_drafts, &[]);
        assert!(
            ko_skel.estimated_tokens < 30_000,
            "KO 200p skeleton too large: {} tokens",
            ko_skel.estimated_tokens
        );
        assert!(
            !ko_skel.json.contains("내부 긴 문단은"),
            "CJK interior prose must never be dumped into skeleton"
        );
    }

    #[test]
    fn dsl_serde_roundtrip_and_strict_unknown_field_rejection() {
        let raw = r#"{
            "schema_version": 1,
            "ops": [
                {"op": "set_heading", "block_id": "b1", "level": 2},
                {"op": "demote_heading_to_paragraph", "block_id": "b2"},
                {"op": "set_seam", "from_page": 1, "to_page": 2, "action": "merge"},
                {"op": "remove_running_hf", "block_ids": ["b3", "b4"], "reason": "running_header"},
                {"op": "merge_tables", "first_block_id": "b5", "second_block_id": "b6"}
            ]
        }"#;
        let parsed = parse_book_edit_plan_json(raw).expect("valid plan");
        assert_eq!(parsed.ops.len(), 5);
        assert!(matches!(
            &parsed.ops[3],
            BookEditOp::RemoveRunningHF { block_ids, .. } if block_ids.len() == 2
        ));

        // Reject hallucinated prose replacement field.
        let bad = r#"{"schema_version":1,"ops":[{"op":"set_heading","block_id":"b1","level":2,"text":"evil"}]}"#;
        assert!(parse_book_edit_plan_json(bad).is_err());

        // Repair markdown fence + trailing comma via shared stack-aware helpers.
        let fenced = "```json\n{\"schema_version\":1,\"ops\":[{\"op\":\"set_seam\",\"from_page\":1,\"to_page\":2,\"action\":\"keep_separate\",},]}\n```";
        let repaired = parse_book_edit_plan_json(fenced).expect("fenced trailing comma repair");
        assert_eq!(repaired.ops.len(), 1);
    }

    #[test]
    fn apply_all_five_ops_passes_invariance_with_exact_1_0() {
        let mut drafts = vec![
            draft(
                1,
                vec![
                    para("p1_hdr", 1, "Quarterly Engineering Review"),
                    para("p1_h", 1, "1. Architecture Overview"),
                    heading("p1_fake_h", 1, 2, "Figure 1. Caption mistakenly heading"),
                    para("p1_body", 1, "This paragraph flows seamlessly into"),
                    table_blk("p1_t1", 1, &["Name", "Score"], &[&["Alpha", "91"]]),
                ],
            ),
            draft(
                2,
                vec![
                    para("p2_hdr", 2, "Quarterly Engineering Review"),
                    table_blk(
                        "p2_t2",
                        2,
                        &["Name", "Score"],
                        &[&["Name", "Score"], &["Beta", "95"]],
                    ),
                    para("p2_cont", 2, "the second page with full fidelity."),
                    para("p2_ftr", 2, "2"),
                ],
            ),
            draft(
                3,
                vec![
                    para("p3_top", 3, "Fresh standalone heading paragraph."),
                    para("p3_body", 3, "Body content on page three."),
                ],
            ),
        ];
        // Give p3_top middle bbox to confirm SetSeam KeepSeparate works cleanly.
        let signals = vec![
            signal_with_spans(
                1,
                vec![span(
                    "Quarterly Engineering Review",
                    [0.03, 0.06, 0.1, 0.6],
                    9.0,
                )],
            ),
            signal_with_spans(
                2,
                vec![span(
                    "Quarterly Engineering Review",
                    [0.03, 0.06, 0.1, 0.6],
                    9.0,
                )],
            ),
            signal_with_spans(
                3,
                vec![span("Fresh standalone", [0.20, 0.25, 0.1, 0.8], 11.0)],
            ),
        ];
        let skel = build_book_skeleton("Review", LangTag::En, &[], &drafts, &signals);
        let plan = BookEditPlan {
            schema_version: 1,
            ops: vec![
                BookEditOp::SetHeading {
                    block_id: "p1_h".into(),
                    level: 1,
                },
                BookEditOp::DemoteHeadingToParagraph {
                    block_id: "p1_fake_h".into(),
                },
                BookEditOp::SetSeam {
                    from_page: 1,
                    to_page: 2,
                    action: SeamAction::Merge,
                },
                BookEditOp::SetSeam {
                    from_page: 2,
                    to_page: 3,
                    action: SeamAction::KeepSeparate,
                },
                BookEditOp::RemoveRunningHF {
                    block_ids: vec!["p1_hdr".into(), "p2_hdr".into(), "p2_ftr".into()],
                    reason: "running_header_and_folio".into(),
                },
                BookEditOp::MergeTables {
                    first_block_id: "p1_t1".into(),
                    second_block_id: "p2_t2".into(),
                },
            ],
        };

        let out = apply_book_edit_plan(&mut drafts, &plan, &skel.alias_to_real, &skel.block_geoms);
        assert!(
            out.committed,
            "expected commit, got {:?}",
            out.rollback_reason
        );
        assert!(!out.rolled_back);
        assert_eq!(out.ops_applied, 6);
        assert_eq!(out.ops_rejected, 0);
        assert!((out.invariance_score - 1.0).abs() < 1e-9);

        assert!(matches!(
            &drafts[0].blocks[0],
            Block::Heading { id, level: 1, .. } if id == "p1_h"
        ));
        assert!(matches!(
            &drafts[0].blocks[1],
            Block::Paragraph { id, .. } if id == "p1_fake_h"
        ));
        assert_eq!(out.seam_overrides.get(&(1, 2)), Some(&SeamAction::Merge));
        assert_eq!(
            out.seam_overrides.get(&(2, 3)),
            Some(&SeamAction::KeepSeparate)
        );
        assert!(drafts[1].continues_prev_page);
        assert!(!drafts[2].continues_prev_page);
        // Merged table contains Alpha and Beta (duplicate header row dropped cleanly).
        match &drafts[0].blocks[3] {
            Block::Table { id, rows, .. } => {
                assert_eq!(id, "p1_t1");
                assert_eq!(rows.len(), 2);
                assert_eq!(rows[0].cells[0].content[0].plain_text(), "Alpha");
                assert_eq!(rows[1].cells[0].content[0].plain_text(), "Beta");
            }
            other => panic!("expected merged table, got {other:?}"),
        }
        assert!(drafts[1].blocks.iter().all(|b| b.id() != "p2_t2"));
        assert!(drafts[0].blocks.iter().all(|b| b.id() != "p1_hdr"));
        assert!(drafts[1].blocks.iter().all(|b| b.id() != "p2_ftr"));
    }

    #[test]
    fn hf_guard_rejects_body_paragraph_deletion_and_rolls_back_when_over_threshold() {
        let mut drafts = vec![
            draft(
                1,
                vec![
                    para("p1_hdr", 1, "Journal of AI Vol. 12 No. 4"),
                    para("p1_body", 1, "Crucial short body paragraph."),
                    para("p1_money", 1, "Net profit: $12,450"),
                ],
            ),
            draft(2, vec![para("p2_body", 2, "Second page body text.")]),
        ];
        let signals = vec![signal_with_spans(
            1,
            vec![
                span("Journal of AI Vol. 12 No. 4", [0.03, 0.06, 0.1, 0.6], 9.0),
                span(
                    "Crucial short body paragraph.",
                    [0.40, 0.45, 0.1, 0.8],
                    11.0,
                ),
                span("Net profit: $12,450", [0.04, 0.07, 0.1, 0.5], 10.0),
            ],
        )];
        let original = drafts.clone();
        let skel = build_book_skeleton("Test", LangTag::En, &[], &drafts, &signals);

        // Attempt to delete middle body paragraph (1/2 ops = 50% > 20%) -> atomic rollback!
        let bad_plan = BookEditPlan {
            schema_version: 1,
            ops: vec![
                BookEditOp::SetHeading {
                    block_id: "p1_hdr".into(),
                    level: 2,
                },
                BookEditOp::RemoveRunningHF {
                    block_ids: vec!["p1_body".into()],
                    reason: "hallucinated_footer".into(),
                },
            ],
        };
        let rolled = apply_book_edit_plan(
            &mut drafts,
            &bad_plan,
            &skel.alias_to_real,
            &skel.block_geoms,
        );
        assert!(rolled.rolled_back);
        assert!(!rolled.committed);
        assert_eq!(drafts.len(), original.len());
        assert_eq!(drafts[0].blocks, original[0].blocks);

        // Currency line in top 12% band MUST also be rejected individually while valid ops commit.
        let mixed_plan = BookEditPlan {
            schema_version: 1,
            ops: vec![
                BookEditOp::SetSeam {
                    from_page: 1,
                    to_page: 2,
                    action: SeamAction::KeepSeparate,
                },
                BookEditOp::SetSeam {
                    from_page: 1,
                    to_page: 2,
                    action: SeamAction::KeepSeparate,
                },
                BookEditOp::SetSeam {
                    from_page: 1,
                    to_page: 2,
                    action: SeamAction::KeepSeparate,
                },
                BookEditOp::SetSeam {
                    from_page: 1,
                    to_page: 2,
                    action: SeamAction::KeepSeparate,
                },
                BookEditOp::RemoveRunningHF {
                    block_ids: vec!["p1_hdr".into()],
                    reason: "masthead".into(),
                },
                BookEditOp::RemoveRunningHF {
                    block_ids: vec!["p1_money".into()],
                    reason: "bad_delete".into(),
                },
            ],
        };
        let mixed_out = apply_book_edit_plan(
            &mut drafts,
            &mixed_plan,
            &skel.alias_to_real,
            &skel.block_geoms,
        );
        assert!(mixed_out.committed);
        assert_eq!(mixed_out.ops_rejected, 1);
        assert!(drafts[0].blocks.iter().any(|b| b.id() == "p1_money"));
        assert!(drafts[0].blocks.iter().all(|b| b.id() != "p1_hdr"));
        assert!(drafts[0].blocks.iter().any(|b| b.id() == "p1_body"));
    }

    #[tokio::test]
    async fn run_book_editor_caches_by_skeleton_and_model_and_rolls_back_on_error() {
        struct TempDir(std::path::PathBuf);
        impl Drop for TempDir {
            fn drop(&mut self) {
                let _ = std::fs::remove_dir_all(&self.0);
            }
        }
        let dir = TempDir(
            std::env::temp_dir().join(format!("unspine-book-editor-test-{}", std::process::id())),
        );
        let _ = std::fs::remove_dir_all(&dir.0);
        std::fs::create_dir_all(&dir.0).unwrap();
        let cache = DiskCache::new(&dir.0);
        let mut drafts = vec![
            draft(
                1,
                vec![para("p1_h", 1, "Intro"), para("p1_b", 1, "Body 1.")],
            ),
            draft(2, vec![para("p2_b", 2, "Body 2.")]),
        ];
        let llm_ok = MockBookEditorLlm {
            model: "mock-spark".into(),
            response: Mutex::new(Ok(
                r#"{"schema_version":1,"ops":[{"op":"set_heading","block_id":"b1","level":1}]}"#
                    .into(),
            )),
            calls: AtomicUsize::new(0),
        };

        let r1 = run_book_editor(
            &llm_ok,
            Some(&cache),
            "T",
            LangTag::En,
            &[],
            &mut drafts,
            &[],
        )
        .await;
        assert!(r1.drafts_modified);
        assert!(!r1.telemetry.cache_hit);
        assert_eq!(llm_ok.calls.load(Ordering::SeqCst), 1);
        assert!(r1.cost_to_record.as_ref().unwrap().estimated_usd > 0.0);

        // Second run on identical pre-DSL drafts hits cache with 0 LLM calls and $0.00 cost.
        let mut drafts2 = vec![
            draft(
                1,
                vec![para("p1_h", 1, "Intro"), para("p1_b", 1, "Body 1.")],
            ),
            draft(2, vec![para("p2_b", 2, "Body 2.")]),
        ];
        let r2 = run_book_editor(
            &llm_ok,
            Some(&cache),
            "T",
            LangTag::En,
            &[],
            &mut drafts2,
            &[],
        )
        .await;
        assert!(r2.drafts_modified);
        assert!(r2.telemetry.cache_hit);
        assert_eq!(llm_ok.calls.load(Ordering::SeqCst), 1);
        assert_eq!(r2.cost_to_record.as_ref().unwrap().estimated_usd, 0.0);

        // Upstream error rolls back cleanly without modifying drafts.
        let mut drafts3 = vec![draft(1, vec![para("p1_b", 1, "Untouched.")])];
        let llm_err = MockBookEditorLlm {
            model: "mock-err".into(),
            response: Mutex::new(Err(AppError::Transient("timeout".into()))),
            calls: AtomicUsize::new(0),
        };
        let r3 = run_book_editor(
            &llm_err,
            Some(&cache),
            "T",
            LangTag::En,
            &[],
            &mut drafts3,
            &[],
        )
        .await;
        assert!(r3.telemetry.rolled_back);
        assert!(!r3.drafts_modified);
        assert_eq!(drafts3[0].blocks[0].plain_text(), "Untouched.");
    }

    #[test]
    fn linear_invariance_score_detects_missing_prose() {
        assert_eq!(linear_invariance_score("abcdef", "abcdef"), 1.0);
        let dropped = linear_invariance_score(
            "The quick brown fox jumps over the lazy dog",
            "The quick brown dog",
        );
        assert!(dropped < 0.995, "dropped={dropped}");
        assert!(dropped > 0.0);
    }

    #[test]
    fn set_seam_merge_across_terminal_punct_and_headings_is_skipped_without_rollback() {
        let mut drafts = vec![
            draft(
                1,
                vec![
                    para("p1_h", 1, "Chapter 1 Overview"),
                    para("p1_end", 1, "This sentence finishes cleanly with a period."),
                ],
            ),
            draft(
                2,
                vec![para(
                    "p2_start",
                    2,
                    "Next paragraph on page two ends with CJK period。",
                )],
            ),
            draft(
                3,
                vec![para("p3_start", 3, "한국어 문장이 마침표로 끝난다.")],
            ),
            draft(
                4,
                vec![para(
                    "p4_mid",
                    4,
                    "Mid-sentence clause without terminal punctuation",
                )],
            ),
            draft(
                5,
                vec![
                    heading("p5_h", 5, 2, "Section 2 Heading"),
                    para(
                        "p5_mid",
                        5,
                        "Another mid-sentence clause without punctuation",
                    ),
                ],
            ),
            draft(
                6,
                vec![para("p6_indent", 6, "\u{3000}Indented new CJK paragraph.")],
            ),
        ];

        // 1 valid SetHeading + 5 inadmissible SetSeam::Merge ops (83% skipped > 20%):
        // all inadmissible merges must be softly skipped WITHOUT rolling back the valid SetHeading!
        let plan = BookEditPlan {
            schema_version: 1,
            ops: vec![
                BookEditOp::SetHeading {
                    block_id: "p1_h".into(),
                    level: 1,
                },
                BookEditOp::SetSeam {
                    from_page: 1,
                    to_page: 2,
                    action: SeamAction::Merge,
                },
                BookEditOp::SetSeam {
                    from_page: 2,
                    to_page: 3,
                    action: SeamAction::Merge,
                },
                BookEditOp::SetSeam {
                    from_page: 3,
                    to_page: 4,
                    action: SeamAction::Merge,
                },
                BookEditOp::SetSeam {
                    from_page: 4,
                    to_page: 5,
                    action: SeamAction::Merge,
                },
                BookEditOp::SetSeam {
                    from_page: 5,
                    to_page: 6,
                    action: SeamAction::Merge,
                },
            ],
        };

        let out = apply_book_edit_plan(&mut drafts, &plan, &HashMap::new(), &HashMap::new());
        assert!(
            out.committed && !out.rolled_back,
            "inadmissible SetSeam::Merge must NOT roll back valid SetHeading: {:?}",
            out.rollback_reason
        );
        assert_eq!(out.ops_applied, 1);
        assert_eq!(out.ops_rejected, 5);
        assert!(out.seam_overrides.is_empty());
        assert!(matches!(
            &drafts[0].blocks[0],
            Block::Heading { id, level: 1, .. } if id == "p1_h"
        ));
        for d in &drafts {
            assert!(!d.continues_prev_page);
            assert!(!d.continues_next_page);
        }
    }

    #[test]
    fn skeleton_and_seam_validator_skip_floating_table_and_attached_table_note() {
        let mut d1 = draft(
            1,
            vec![
                para("p1_prose", 1, "2019년에 비하여 2023년에 증가함을"),
                para("p1_corr", 1, "* Corresponding author: demo@example.org"),
            ],
        );
        d1.continues_next_page = true;

        let d2 = draft(
            2,
            vec![
                para("p2_cap", 2, "표 3. 감염병 대응 인력 변화"),
                Block::Table {
                    id: "p2_tbl".into(),
                    caption: None,
                    headers: vec![],
                    rows: vec![],
                    render_mode: unspine_core::TableRenderMode::NativeHtml,
                    fallback_asset_id: None,
                    original_bbox: None,
                    source_page: 2,
                },
                para("p2_note", 2, "최대 인력 수임."),
                para(
                    "p2_prose",
                    2,
                    "알 수 있었다. 지자체 대응 역량이 강화되었다.",
                ),
            ],
        );

        let d3 = draft(3, vec![para("p3_end", 3, "本データセットが転用できる．")]);
        let d4 = draft(4, vec![para("p4_next", 4, "図 1 に示すように")]);

        let built = build_book_skeleton(
            "Float Seam Test",
            LangTag::Ko,
            &[],
            &[d1.clone(), d2.clone(), d3.clone(), d4.clone()],
            &[],
        );
        // Skeleton `last` of p1 and `first` of p2 must surface the prose blocks, not the table/note/correspondence!
        assert!(
            built.skeleton.pages[0]
                .last
                .as_ref()
                .is_some_and(|b| b.t.contains("증가함을")),
            "p1 last={:?}",
            built.skeleton.pages[0].last
        );
        assert!(
            built.skeleton.pages[1]
                .first
                .as_ref()
                .is_some_and(|b| b.t.starts_with("알 수 있었다")),
            "p2 first={:?}",
            built.skeleton.pages[1].first
        );
        // p3 ending with fullwidth U+FF0E `．` must report tp=true and reject SetSeam::Merge!
        assert!(built.skeleton.pages[2].last.as_ref().is_some_and(|b| b.tp));

        let mut drafts = vec![d1, d2, d3, d4];
        let plan = BookEditPlan {
            schema_version: 1,
            ops: vec![
                BookEditOp::SetSeam {
                    from_page: 1,
                    to_page: 2,
                    action: SeamAction::Merge,
                },
                BookEditOp::SetSeam {
                    from_page: 3,
                    to_page: 4,
                    action: SeamAction::Merge,
                },
            ],
        };
        let out = apply_book_edit_plan(&mut drafts, &plan, &HashMap::new(), &HashMap::new());
        assert!(out.committed && !out.rolled_back);
        assert_eq!(out.seam_overrides.get(&(1, 2)), Some(&SeamAction::Merge));
        assert!(
            !out.seam_overrides.contains_key(&(3, 4)),
            "U+FF0E fullwidth period must block SetSeam::Merge"
        );
    }

    #[test]
    fn chained_merge_tables_across_four_pages_commits_with_zero_rejections() {
        let mut drafts = vec![
            draft(
                1,
                vec![
                    heading("p1_kicker", 1, 2, "中華人民共和國國務院公布"),
                    heading("p1_title", 1, 1, "漢字簡化方案"),
                ],
            ),
            draft(
                2,
                vec![
                    heading("p2_h", 2, 2, "汉字简化第一表"),
                    table_blk("p2_t", 2, &["簡", "繁"], &[&["万", "萬"]]),
                ],
            ),
            draft(
                3,
                vec![table_blk("p3_t", 3, &["簡", "繁"], &[&["与", "與"]])],
            ),
            draft(
                4,
                vec![table_blk("p4_t", 4, &["簡", "繁"], &[&["专", "專"]])],
            ),
            draft(
                5,
                vec![table_blk("p5_t", 5, &["簡", "繁"], &[&["东", "東"]])],
            ),
        ];
        let skel = build_book_skeleton("1956", LangTag::ZhHans, &[], &drafts, &[]);
        // Non-repeating cover kicker without bbox must NOT appear in `edge` candidates.
        assert!(skel.skeleton.pages[0].edge.is_empty());

        let plan = BookEditPlan {
            schema_version: 1,
            ops: vec![
                BookEditOp::DemoteHeadingToParagraph {
                    block_id: "p1_kicker".into(),
                },
                BookEditOp::SetHeading {
                    block_id: "p2_h".into(),
                    level: 1,
                },
                BookEditOp::MergeTables {
                    first_block_id: "p2_t".into(),
                    second_block_id: "p3_t".into(),
                },
                BookEditOp::MergeTables {
                    first_block_id: "p3_t".into(),
                    second_block_id: "p4_t".into(),
                },
                BookEditOp::MergeTables {
                    first_block_id: "p4_t".into(),
                    second_block_id: "p5_t".into(),
                },
            ],
        };
        let out = apply_book_edit_plan(&mut drafts, &plan, &skel.alias_to_real, &skel.block_geoms);
        assert!(
            out.committed && !out.rolled_back,
            "chained merge_tables must not roll back: {:?}",
            out.rejected_reasons
        );
        assert_eq!(out.ops_rejected, 0);
        assert_eq!(out.ops_applied, 5);
        assert!((out.invariance_score - 1.0).abs() < 1e-6);
        assert!(matches!(drafts[0].blocks[0], Block::Paragraph { .. }));
        assert!(matches!(
            drafts[1].blocks[0],
            Block::Heading { level: 1, .. }
        ));
        let Block::Table { rows, .. } = &drafts[1].blocks[1] else {
            panic!("expected merged table on page 2");
        };
        assert_eq!(rows.len(), 4);
    }

    struct ChunkedMockEditor {
        calls: std::sync::Mutex<Vec<usize>>,
        corrupt_overlap: bool,
    }

    #[async_trait]
    impl BookEditorLlm for ChunkedMockEditor {
        fn model_id(&self) -> &str {
            "mock/muse-ember-1.1"
        }

        async fn complete_book_editor(
            &self,
            req: &TextJsonRequest,
        ) -> Result<TextJsonOutcome, AppError> {
            let skel_json = req
                .user_prompt
                .strip_prefix("Book structural skeleton JSON:\n")
                .expect("prompt prefix");
            let est = estimate_tokens(skel_json);
            assert!(
                est < CHUNKED_SKELETON_TOKEN_THRESHOLD,
                "every chunked BookEditor window must be strictly < 26K tokens, got {est}"
            );
            self.calls.lock().unwrap().push(est);

            let skel: BookSkeleton = serde_json::from_str(skel_json).expect("valid window json");
            let mut ops: Vec<BookEditOp> = Vec::new();
            let mut hf_ids: Vec<String> = Vec::new();
            for page in &skel.pages {
                if let Some(h) = page.h.first()
                    && page.p % 35 == 1
                {
                    ops.push(BookEditOp::SetHeading {
                        block_id: h.id.clone(),
                        level: if self.corrupt_overlap { 9 } else { 1 },
                    });
                }
                for edge in &page.edge {
                    if edge.t.contains("標準ガイドライン") {
                        hf_ids.push(edge.id.clone());
                    }
                }
            }
            if !hf_ids.is_empty() {
                ops.push(BookEditOp::RemoveRunningHF {
                    block_ids: hf_ids,
                    reason: "running_header".into(),
                });
            }
            // Emit a seam op in the overlap region when page 116->117 is visible.
            if skel.pages.iter().any(|p| p.p == 116) && skel.pages.iter().any(|p| p.p == 117) {
                ops.push(BookEditOp::SetSeam {
                    from_page: 116,
                    to_page: 117,
                    action: SeamAction::Merge,
                });
            }

            let plan = BookEditPlan {
                schema_version: 1,
                ops,
            };
            let raw = serde_json::to_string(&plan).unwrap();
            Ok(TextJsonOutcome {
                raw_content: raw,
                finish_reason: "stop".into(),
                used_model: self.model_id().into(),
                used_reasoning_effort: Some(BOOK_EDITOR_REASONING_EFFORT.into()),
                downgraded_params: Vec::new(),
                cost: CostEntry {
                    provider: "mock".into(),
                    model: self.model_id().into(),
                    stage: "book_editor".into(),
                    calls: 1,
                    input_tokens: est as u64,
                    output_tokens: 120,
                    reasoning_tokens: 40,
                    cached_tokens: 0,
                    estimated_usd: 0.001,
                },
            })
        }
    }

    fn synthetic_dense_350p_book() -> Vec<PageDraft> {
        (1..=350u32)
            .map(|p| {
                let mut blocks = vec![para(
                    &format!("p{p:04}_hf"),
                    p,
                    "デジタル庁標準ガイドライン仕様書 2026",
                )];
                if p == 117 {
                    blocks.push(para(
                        &format!("p{p:04}_cont"),
                        p,
                        "継続的な検証と監査プロセスを通じて高い信頼性を維持する。",
                    ));
                }
                blocks.extend([
                    heading(
                        &format!("p{p:04}_h1"),
                        p,
                        2,
                        &format!("第{p}節 システム基盤およびデータ連携仕様の詳細要件"),
                    ),
                    heading(
                        &format!("p{p:04}_h2"),
                        p,
                        3,
                        &format!("{p}.1 認証・認可および監査ログの運用基準と検証手順"),
                    ),
                    heading(
                        &format!("p{p:04}_h3"),
                        p,
                        3,
                        &format!("{p}.2 可用性設計と障害復旧時の切替フロー定義"),
                    ),
                ]);
                let body_text = if p == 116 {
                    "本仕様書におけるデータ連携基盤は相互運用性を確保するため標準化されたインターフェースを採用し"
                } else {
                    "本仕様書におけるデータ連携基盤は相互運用性を確保するため標準化されたインターフェースを採用する。"
                };
                blocks.push(para(&format!("p{p:04}_body"), p, body_text));
                draft(p, blocks)
            })
            .collect()
    }

    #[tokio::test]
    async fn chunked_350p_book_editor_keeps_every_window_under_26k_and_merges_globally() {
        let mut drafts = synthetic_dense_350p_book();
        let full = build_book_skeleton("Dense 350p Spec", LangTag::Ja, &[], &drafts, &[]);
        assert!(
            full.estimated_tokens > CHUNKED_SKELETON_TOKEN_THRESHOLD,
            "350p dense CJK book must exceed 26K threshold, got {}",
            full.estimated_tokens
        );

        let windows =
            partition_book_skeleton_windows("Dense 350p Spec", LangTag::Ja, &[], &drafts, &[]);
        assert!(
            windows.len() >= 3,
            "expected >= 3 overlapping windows for 350p book, got {}",
            windows.len()
        );
        for (i, w) in windows.iter().enumerate() {
            assert!(
                w.built.estimated_tokens < CHUNKED_SKELETON_TOKEN_THRESHOLD,
                "window {i} exceeded 26K cap: {}",
                w.built.estimated_tokens
            );
            if i > 0 {
                assert!(
                    w.start_idx < windows[i - 1].end_idx,
                    "adjacent windows {i}-1 and {i} must overlap"
                );
                assert_eq!(
                    w.own_start_idx,
                    windows[i - 1].own_end_idx,
                    "ownership ranges must be contiguous and disjoint"
                );
            }
        }
        assert_eq!(windows.first().unwrap().own_start_idx, 0);
        assert_eq!(windows.last().unwrap().own_end_idx, 350);

        let mock = ChunkedMockEditor {
            calls: std::sync::Mutex::new(Vec::new()),
            corrupt_overlap: false,
        };
        let res = run_book_editor(
            &mock,
            None,
            "Dense 350p Spec",
            LangTag::Ja,
            &[],
            &mut drafts,
            &[],
        )
        .await;
        assert!(res.drafts_modified);
        assert!(!res.telemetry.rolled_back, "{:?}", res.telemetry);
        assert!((res.telemetry.invariance_score - 1.0).abs() < 1e-6);
        assert!(res.telemetry.skeleton_tokens_est < CHUNKED_SKELETON_TOKEN_THRESHOLD);
        assert_eq!(mock.calls.lock().unwrap().len(), windows.len());
        assert_eq!(
            res.seam_overrides.get(&(116, 117)),
            Some(&SeamAction::Merge)
        );
        // Running header removed cleanly across all 350 pages without duplicating overlap drops.
        assert!(
            drafts
                .iter()
                .all(|d| !d.blocks.iter().any(|b| b.id().ends_with("_hf")))
        );
        // Promoted headings on page 1, 36, ..., 316 committed globally.
        assert!(matches!(
            drafts[0].blocks[0],
            Block::Heading { level: 1, .. }
        ));

        // Verify atomic rollback when merged ops violate global validity (>20% hard rejections).
        let mut rollback_drafts = synthetic_dense_350p_book();
        let before = rollback_drafts.clone();
        let bad_mock = ChunkedMockEditor {
            calls: std::sync::Mutex::new(Vec::new()),
            corrupt_overlap: true,
        };
        let bad_res = run_book_editor(
            &bad_mock,
            None,
            "Dense 350p Spec",
            LangTag::Ja,
            &[],
            &mut rollback_drafts,
            &[],
        )
        .await;
        assert!(bad_res.telemetry.rolled_back);
        assert!(!bad_res.drafts_modified);
        assert_eq!(
            serde_json::to_string(&rollback_drafts).unwrap(),
            serde_json::to_string(&before).unwrap()
        );
    }
}
