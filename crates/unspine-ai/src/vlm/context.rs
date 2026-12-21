//! Wave-0 deterministic `BookContextSeed` and chunk-parallel `RollingState` / `PageContextHint`
//! for the opt-in VLM-First (`--vlm-first`) pipeline (`E2-NODEC`).

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use unspine_core::{
    Block, CmapVerdict, Inline, LangTag, PageDraft, PageRoute, PageSignals, PdfMetadata, SpanTrust,
    TableRow, WritingDirection,
};

pub const MAX_ROLLING_TAIL_CHARS: usize = 120;
pub const MAX_HEADING_STACK_DEPTH: usize = 3;
pub const MAX_TOC_HINTS: usize = 30;
pub const MAX_RUNNING_HF_HINTS: usize = 16;
const MAX_TITLE_CHARS: usize = 120;
const MAX_HINT_TEXT_CHARS: usize = 80;
const MAX_TABLE_HEADER_ROWS: usize = 2;
const MAX_TABLE_HEADER_COLS: usize = 12;
const MAX_TABLE_CELL_CHARS: usize = 40;

/// Wave-0 deterministic book-level context extracted from `inspect_pdf` (`0ms`, `$0`).
/// Placed ahead of volatile per-page fields in VLM prompts for maximum prefix-cache reuse.
#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
pub struct BookContextSeed {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub book_title: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub toc_hints: Vec<(u8, String)>,
    pub dominant_lang: LangTag,
    pub writing_direction: WritingDirection,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub running_hf_hints: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub toc_style_hint: Option<String>,
}

/// Compact sequential state carried across pages within a chunk (and seeded at chunk boundaries).
#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
pub struct RollingState {
    /// Active `(level, title)` heading ancestor stack (`<= 3` entries).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub last_heading_stack: Vec<(u8, String)>,
    /// Compact tail excerpt of the immediately preceding page (`<= 120` chars).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prev_tail_excerpt: Option<String>,
    /// Whether the immediately preceding page indicated cross-page continuation.
    #[serde(default)]
    pub prev_continues_next: bool,
    /// Column headers of an open table when the preceding page ended on a table.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub open_table_headers: Option<Vec<Vec<String>>>,
}

/// Prompt context bundle injected into `VlmPageRequest` strictly in `--vlm-first` mode.
#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
pub struct PageContextHint {
    pub book_seed: BookContextSeed,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prev_tail_excerpt: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub last_heading_stack: Vec<(u8, String)>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub open_table_headers: Option<Vec<Vec<String>>>,
    #[serde(default)]
    pub prev_continues_next: bool,
    /// When `true`, VLM emits normalized `[top, bottom, left, right]` figure `bbox` directly
    /// without pre-VLM Set-of-Mark overlays or slot-bijection retries.
    #[serde(default)]
    pub direct_figure_bboxes: bool,
}

impl PageContextHint {
    pub fn from_seed_and_state(book_seed: BookContextSeed, state: &RollingState) -> Self {
        Self {
            book_seed,
            prev_tail_excerpt: state
                .prev_tail_excerpt
                .as_deref()
                .map(|s| truncate_tail_chars(s, MAX_ROLLING_TAIL_CHARS))
                .filter(|s| !s.is_empty()),
            last_heading_stack: state.last_heading_stack.clone(),
            open_table_headers: state.open_table_headers.clone(),
            prev_continues_next: state.prev_continues_next,
            direct_figure_bboxes: true,
        }
    }

    /// Deterministic SHA-256 hex digest of this context hint for VLM disk-cache isolation.
    pub fn context_hash(&self) -> String {
        let mut hasher = Sha256::new();
        hasher.update(b"page_context_hint_v1\0");
        let canonical = serde_json::to_vec(self).unwrap_or_default();
        hasher.update(&canonical);
        hex::encode(hasher.finalize())
    }
}

/// Build deterministic Wave-0 `BookContextSeed` from `inspect_pdf` metadata, page signals,
/// dominant language, and repeated margin header/footer candidates.
pub fn build_book_context_seed(
    metadata: &PdfMetadata,
    signals: &[PageSignals],
    dominant_lang: LangTag,
    running_hf_candidates: &[String],
) -> BookContextSeed {
    let book_title = metadata
        .title
        .as_deref()
        .map(normalize_ws)
        .filter(|s| !s.is_empty())
        .map(|s| truncate_head_chars(&s, MAX_TITLE_CHARS));

    let mut toc_hints = Vec::new();
    let mut seen_toc = BTreeSet::new();
    for item in &metadata.outline {
        if toc_hints.len() >= MAX_TOC_HINTS {
            break;
        }
        let cleaned = normalize_ws(&item.title);
        if cleaned.is_empty() {
            continue;
        }
        let level = item.level.clamp(1, 3);
        let title = truncate_head_chars(&cleaned, MAX_HINT_TEXT_CHARS);
        let dedup_key = format!("{level}:{}", title.to_lowercase());
        if seen_toc.insert(dedup_key) {
            toc_hints.push((level, title));
        }
    }

    let writing_direction = detect_book_writing_direction(signals);

    // Canonical sorted/deduped list for byte-stable prompts and cache keys.
    let mut hf_set = BTreeSet::new();
    for cand in running_hf_candidates {
        let cleaned = normalize_ws(cand);
        if cleaned.chars().count() >= 2 {
            hf_set.insert(truncate_head_chars(&cleaned, MAX_HINT_TEXT_CHARS));
        }
    }
    let running_hf_hints: Vec<String> = hf_set.into_iter().take(MAX_RUNNING_HF_HINTS).collect();

    let toc_style_hint = if !toc_hints.is_empty() {
        Some(
            "Match outline hierarchy for H1/H2; keep bold callout labels, figure/table titles, and captions non-heading or H3."
                .into(),
        )
    } else {
        Some(
            "Reserve H1/H2 strictly for genuine chapter/section headings; keep callout labels and bold run-ins as body paragraphs."
                .into(),
        )
    };

    BookContextSeed {
        book_title,
        toc_hints,
        dominant_lang,
        writing_direction,
        running_hf_hints,
        toc_style_hint,
    }
}

/// Seed the starting `RollingState` for a chunk beginning at `chunk_first_page_num`
/// using PDF outline ancestry and (when trustworthy) the preceding page's digital body tail.
pub fn seed_chunk_rolling_state(
    metadata: &PdfMetadata,
    prev_page_signals: Option<&PageSignals>,
    chunk_first_page_num: u32,
) -> RollingState {
    let mut state = RollingState::default();

    for item in &metadata.outline {
        if item.page_num >= chunk_first_page_num {
            break;
        }
        let cleaned = normalize_ws(&item.title);
        if cleaned.is_empty() {
            continue;
        }
        let level = item.level.clamp(1, 3);
        push_heading_stack(
            &mut state.last_heading_stack,
            level,
            truncate_head_chars(&cleaned, MAX_HINT_TEXT_CHARS),
        );
    }

    if let Some(prev) = prev_page_signals {
        let h = &prev.text_health;
        let trusted_text = !prev.is_blank
            && matches!(
                h.verdict,
                Some(CmapVerdict::Clean | CmapVerdict::RecoverableNfd | CmapVerdict::PartialTaint)
            )
            && h.tainted_span_ratio < 0.25
            && h.tr3_invisible_ratio < 0.05
            && h.fffd_ratio < 0.01;

        if trusted_text {
            let body_text = extract_clean_body_text(prev);
            let tail = truncate_tail_chars(&body_text, MAX_ROLLING_TAIL_CHARS);
            if !tail.is_empty() {
                state.prev_tail_excerpt = Some(tail);
            }
        }
    }

    state
}

impl RollingState {
    /// Update rolling state sequentially after a page within a chunk finishes transcription.
    pub fn update_from_draft(&mut self, draft: &PageDraft) {
        if draft.route == PageRoute::SkipBlank
            || draft.route == PageRoute::FixedLayoutRaster
            || draft.degraded.is_some()
        {
            // Keep stable heading ancestor context, but reset volatile seam hints to prevent
            // degraded or blank pages from poisoning the next page.
            self.prev_tail_excerpt = None;
            self.prev_continues_next = false;
            self.open_table_headers = None;
            return;
        }

        for blk in &draft.blocks {
            if let Block::Heading { level, content, .. } = blk
                && *level <= 3
            {
                let text =
                    normalize_ws(&content.iter().map(Inline::plain_text).collect::<String>());
                if !text.is_empty() {
                    push_heading_stack(
                        &mut self.last_heading_stack,
                        (*level).clamp(1, 3),
                        truncate_head_chars(&text, MAX_HINT_TEXT_CHARS),
                    );
                }
            }
        }

        let last_substantive = draft.blocks.iter().rev().find(|b| {
            !matches!(
                b,
                Block::PageBreak { .. } | Block::FootnoteDef { .. } | Block::ThematicBreak { .. }
            )
        });

        self.open_table_headers = match last_substantive {
            Some(Block::Table { headers, rows, .. }) => extract_table_header_hint(headers, rows),
            _ => None,
        };

        // Skip floating tables/figures/callouts/captions/table-notes when extracting the
        // trailing prose tail; if this page contains only floats, carry forward an incomplete
        // prose tail from the preceding page so cross-float stitching stays intact.
        let last_prose = unspine_core::cjk::find_last_seam_prose_idx(&draft.blocks)
            .map(|idx| &draft.blocks[idx])
            .filter(|b| {
                matches!(
                    b,
                    Block::Paragraph { .. }
                        | Block::List { .. }
                        | Block::Blockquote { .. }
                        | Block::Heading { .. }
                )
            });

        if let Some(prose_blk) = last_prose {
            let tail = truncate_tail_chars(
                &normalize_ws(&prose_blk.plain_text()),
                MAX_ROLLING_TAIL_CHARS,
            );
            self.prev_tail_excerpt = (!tail.is_empty()).then_some(tail);
            self.prev_continues_next = draft.continues_next_page
                || (matches!(prose_blk, Block::Paragraph { .. })
                    && !unspine_core::cjk::block_ends_with_terminal_punct(prose_blk));
        } else if !self.prev_continues_next {
            self.prev_tail_excerpt = None;
            self.prev_continues_next = draft.continues_next_page;
        }
    }
}

fn push_heading_stack(stack: &mut Vec<(u8, String)>, level: u8, title: String) {
    while stack.last().is_some_and(|(lvl, _)| *lvl >= level) {
        stack.pop();
    }
    if stack.len() < MAX_HEADING_STACK_DEPTH {
        stack.push((level, title));
    } else if let Some(last) = stack.last_mut() {
        *last = (level, title);
    }
}

fn extract_table_header_hint(headers: &[TableRow], rows: &[TableRow]) -> Option<Vec<Vec<String>>> {
    let source: &[TableRow] = if !headers.is_empty() {
        headers
    } else {
        let first = rows.first()?;
        std::slice::from_ref(first)
    };

    let mut out = Vec::new();
    for row in source.iter().take(MAX_TABLE_HEADER_ROWS) {
        let cells: Vec<String> = row
            .cells
            .iter()
            .take(MAX_TABLE_HEADER_COLS)
            .map(|c| {
                let raw: String = c.content.iter().map(Inline::plain_text).collect();
                truncate_head_chars(&normalize_ws(&raw), MAX_TABLE_CELL_CHARS)
            })
            .collect();
        if cells.iter().any(|s| !s.is_empty()) {
            out.push(cells);
        }
    }
    (!out.is_empty()).then_some(out)
}

fn detect_book_writing_direction(signals: &[PageSignals]) -> WritingDirection {
    let mut vert = 0usize;
    let mut rtl = 0usize;
    let mut ltr = 0usize;
    for sig in signals {
        if sig.is_blank {
            continue;
        }
        match sig.writing_direction {
            WritingDirection::VerticalRl => vert += 1,
            WritingDirection::RtlHorizontal => rtl += 1,
            WritingDirection::LtrHorizontal => ltr += 1,
        }
    }
    if vert > 0 && vert >= ltr / 3 {
        WritingDirection::VerticalRl
    } else if rtl > ltr {
        WritingDirection::RtlHorizontal
    } else {
        WritingDirection::LtrHorizontal
    }
}

fn extract_clean_body_text(sig: &PageSignals) -> String {
    let body_spans: Vec<&str> = sig
        .spans
        .iter()
        .filter(|s| {
            !s.text.trim().is_empty()
                && s.tr_mode != 3
                && !s.is_occluded
                && !matches!(
                    s.trust,
                    SpanTrust::LegacyOcrTr3 | SpanTrust::Occluded | SpanTrust::TaintedCMap
                )
                && s.bbox.top >= 0.09
                && s.bbox.bottom <= 0.91
        })
        .map(|s| s.text.trim())
        .collect();
    if !body_spans.is_empty() {
        normalize_ws(&body_spans.join(" "))
    } else {
        normalize_ws(&sig.sanitized_text)
    }
}

fn normalize_ws(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// UTF-8 char-boundary-safe tail truncation capped strictly to `<= max_chars`.
pub fn truncate_tail_chars(s: &str, max_chars: usize) -> String {
    let trimmed = s.trim();
    if trimmed.is_empty() || max_chars == 0 {
        return String::new();
    }
    let chars: Vec<char> = trimmed.chars().collect();
    if chars.len() <= max_chars {
        return trimmed.to_string();
    }
    let start = chars.len() - max_chars;
    chars[start..].iter().collect()
}

/// UTF-8 char-boundary-safe head truncation capped strictly to `<= max_chars`.
pub fn truncate_head_chars(s: &str, max_chars: usize) -> String {
    let trimmed = s.trim();
    if trimmed.is_empty() || max_chars == 0 {
        return String::new();
    }
    trimmed.chars().take(max_chars).collect()
}
