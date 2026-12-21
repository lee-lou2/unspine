//! E4 Digital PDF Text-Layer + VLM Surgical Alignment Engine & Fail-Closed Trust Gate.
//!
//! Architecture contract:
//! - Runs ONLY when `digital_fusion == true`, the page is born-digital (`!is_scan`), AND
//!   `TextLayerTrustGate::is_trusted_for_fusion()` passes ALL 4 trust-gate checks + hygiene guards.
//! - VLM output is the authoritative layout, reading-order, heading, list, table, and inline-style
//!   skeleton. Fusion NEVER reorders blocks, NEVER appends unmatched digital spans, and NEVER
//!   truncates or injects headers/footers/watermarks.
//! - Uses exact Myers O(ND) diff per VLM text unit to repair ONLY narrow localized OCR confusions
//!   (1-4 chars: digits, `0/O`, `1/l`, Hanja/IVS/JIS variants, Hangul jamo typos, proper nouns,
//!   technical terms, and Korean eojeol spacing) under strict similarity (`>= 0.85`), length-delta
//!   (`<= 15%`), flanking-anchor, and NFC/non-poison hygiene invariants.

use std::collections::{BTreeMap, HashMap};
use std::ops::Range;

use serde::{Deserialize, Serialize};
use unspine_core::cjk::{
    JoinDecision, LineBoundary, detect_broken_cmap_font, detect_caesar_shifted_cmap,
    has_composable_nfd, is_kangxi_radical_char, is_protected_jis_compat, is_pua_char, join_lines,
};
use unspine_core::{
    Block, CmapVerdict, Inline, LangTag, NormBox, PageDraft, PageSignals, RawTextSpan, SpanTrust,
    WritingDirection,
};

/// Maximum normalized length delta between VLM block text and matched digital window (`15%`).
const MAX_BLOCK_LEN_DELTA: f32 = 0.15;
/// Minimum Myers character similarity required before any surgical substitution is allowed.
const MIN_BLOCK_SIMILARITY: f32 = 0.85;
/// Maximum character width of a localized surgical replacement hunk (1-4 chars).
const MAX_HUNK_CHARS: usize = 4;
/// Maximum character length delta within a single localized hunk.
const MAX_HUNK_LEN_DELTA: usize = 2;

/// Page-level eligibility mode for digital text-layer fusion.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FusionMode {
    /// Clean born-digital text layer passing all 4 trust-gate checks and poison hygiene guards.
    Full,
    /// Untrusted, scanned, or poisoned text layer — fusion disabled (fail-closed).
    Disabled,
}

/// Fail-closed diagnostic report from the 4 Digital Trust-Gate checks.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TextLayerTrustGate {
    pub mode: FusionMode,
    pub is_scan: bool,
    pub has_type3_font: bool,
    pub has_tainted_font: bool,
    pub has_occluded_text: bool,
    pub has_shifted_cmap: bool,
    pub has_poison_chars: bool,
    pub has_tr3_text: bool,
    pub trusted_char_count: usize,
    pub reject_reasons: Vec<String>,
}

impl TextLayerTrustGate {
    /// Returns `true` iff the page is a born-digital PDF page passing ALL 4 trust-gate checks
    /// and zero-poison hygiene invariants.
    pub fn is_trusted_for_fusion(&self) -> bool {
        self.mode == FusionMode::Full
            && !self.is_scan
            && !self.has_type3_font
            && !self.has_tainted_font
            && !self.has_occluded_text
            && !self.has_shifted_cmap
            && !self.has_poison_chars
            && !self.has_tr3_text
            && self.reject_reasons.is_empty()
    }
}

/// Record of a surgical edit applied to one VLM text unit.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct FusionBlockEdit {
    pub block_id: String,
    pub vlm_before: String,
    pub digital_after: String,
    pub block_similarity: f32,
    pub char_edits: u32,
}

/// Per-page fusion execution summary and telemetry payload.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PageFusionOutcome {
    pub trust_gate: TextLayerTrustGate,
    pub applied: bool,
    pub rejected_untrusted: bool,
    pub aligned_blocks: u32,
    pub skipped_blocks: u32,
    pub char_edits: u32,
    pub edits: Vec<FusionBlockEdit>,
}

/// Evaluate all 4 Digital Trust-Gate invariants + extra poison guards (fail-closed, $0).
pub fn evaluate_text_layer_trust(signals: &PageSignals) -> TextLayerTrustGate {
    let h = &signals.text_health;
    let mut reject_reasons: Vec<String> = Vec::new();

    // 0. Scan / non-digital check.
    let has_full_page_opaque_img = signals.image_coverage_pct >= 75.0
        || signals
            .images
            .iter()
            .any(|im| !im.has_alpha && im.bbox.area() >= 0.72);
    let sanitized_non_ws = signals
        .sanitized_text
        .chars()
        .filter(|c| !c.is_whitespace())
        .count();
    let is_scan = matches!(h.verdict, Some(CmapVerdict::InvisibleOcr))
        || (has_full_page_opaque_img
            && (h.char_count < 30 || h.has_occluded_text || sanitized_non_ws < 15))
        || (signals.spans.is_empty() && sanitized_non_ws < 15);
    if is_scan {
        reject_reasons.push("page_is_scan_or_non_digital".into());
    }

    // Fix 1: `/Subtype /Type3` font rejection.
    let has_type3_font = h.has_type3_font || h.type3_char_ratio > 0.0;
    if has_type3_font {
        reject_reasons.push("type3_font_detected".into());
    }

    // Fix 3: Image-occluded `0 Tr` / degenerate `W`/`W*` clip / white-on-white / zero-alpha.
    let mut has_occluded_text = h.has_occluded_text;
    for sp in &signals.spans {
        if (sp.is_occluded || sp.trust == SpanTrust::Occluded || sp.fill_alpha < 0.05)
            && !looks_like_arxiv_margin_span(sp)
        {
            has_occluded_text = true;
            break;
        }
    }
    if has_occluded_text {
        reject_reasons.push("occluded_text_detected".into());
    }

    // 3 Tr invisible text check.
    let has_tr3_text = h.tr3_invisible_ratio > 0.0
        || signals
            .spans
            .iter()
            .any(|s| s.tr_mode == 3 || s.trust == SpanTrust::LegacyOcrTr3);
    if has_tr3_text {
        reject_reasons.push("tr3_invisible_text".into());
    }

    // Extra poison checks: unnormalized/origin NFD Hangul, PUA, U+FFFD, Kangxi radicals.
    let mut has_poison_chars = false;
    if h.pua_ratio > 0.0
        || h.fffd_ratio > 0.0
        || contains_pua_or_fffd(&signals.sanitized_text)
        || signals.spans.iter().any(|s| contains_pua_or_fffd(&s.text))
    {
        has_poison_chars = true;
        reject_reasons.push("pua_or_fffd_present".into());
    }
    if h.kangxi_ratio > 0.0
        || signals
            .spans
            .iter()
            .any(|s| s.trust == SpanTrust::NeedsKangxiMap || contains_kangxi(&s.text))
        || contains_kangxi(&signals.sanitized_text)
    {
        has_poison_chars = true;
        reject_reasons.push("kangxi_radicals_present".into());
    }
    if h.nfd_repaired_count > 0
        || h.verdict == Some(CmapVerdict::RecoverableNfd)
        || signals
            .spans
            .iter()
            .any(|s| s.trust == SpanTrust::RecoverableNfd || has_composable_nfd(&s.text))
        || has_composable_nfd(&signals.sanitized_text)
    {
        has_poison_chars = true;
        reject_reasons.push("nfd_decomposed_hangul".into());
    }

    // Fix 2 & Fix 4: Per-font / script-isolated CMap integrity & Caesar-shift detection
    // (defense-in-depth over both `PageTextHealth` flags and raw `PageSignals` spans/text).
    let mut has_tainted_font = h.has_tainted_font
        || h.tainted_span_ratio > 0.0
        || h.cid_unmapped_ratio > 0.0
        || matches!(
            h.verdict,
            Some(CmapVerdict::BrokenCMap | CmapVerdict::PartialTaint | CmapVerdict::InvisibleOcr)
        )
        || signals
            .spans
            .iter()
            .any(|s| matches!(s.trust, SpanTrust::TaintedCMap | SpanTrust::Disagreement));
    let mut has_shifted_cmap = h.has_shifted_cmap;

    let mut by_font: BTreeMap<&str, String> = BTreeMap::new();
    for sp in &signals.spans {
        if sp.tr_mode == 3 || sp.is_occluded {
            continue;
        }
        let buf = by_font.entry(sp.font_name.as_str()).or_default();
        if !buf.is_empty() {
            buf.push(' ');
        }
        buf.push_str(&sp.text);
    }
    for (fname, ftext) in &by_font {
        let audit = detect_broken_cmap_font(ftext);
        if audit.is_shifted {
            has_shifted_cmap = true;
        }
        if audit.is_broken {
            has_tainted_font = true;
            reject_reasons.push(format!(
                "font_cmap_broken:{fname}:{}",
                audit.reasons.join(",")
            ));
        }
    }
    if !signals.sanitized_text.trim().is_empty() {
        let page_audit = detect_broken_cmap_font(&signals.sanitized_text);
        if page_audit.is_shifted {
            has_shifted_cmap = true;
        }
        if page_audit.is_broken {
            has_tainted_font = true;
            reject_reasons.push(format!("page_cmap_broken:{}", page_audit.reasons.join(",")));
        }
        if detect_caesar_shifted_cmap(&signals.sanitized_text).is_some() {
            has_shifted_cmap = true;
        }
    }
    if has_tainted_font && !reject_reasons.iter().any(|r| r.contains("cmap")) {
        reject_reasons.push("tainted_font_or_cmap".into());
    }
    if has_shifted_cmap && !reject_reasons.iter().any(|r| r.contains("shifted")) {
        reject_reasons.push("caesar_shifted_cmap".into());
    }

    if h.used_plain_fallback {
        reject_reasons.push("plain_fallback_no_bboxes".into());
    }

    // Rotated text-layer mismatch guard on horizontal pages.
    if signals.writing_direction == WritingDirection::LtrHorizontal && !signals.spans.is_empty() {
        let mut visible_body = 0usize;
        let mut rotated_body = 0usize;
        for sp in &signals.spans {
            if sp.tr_mode == 3 || sp.is_occluded || looks_like_arxiv_margin_span(sp) {
                continue;
            }
            visible_body += 1;
            if is_rotated_angle(sp.angle_deg) {
                rotated_body += 1;
            }
        }
        if visible_body > 0 && rotated_body * 4 >= visible_body {
            reject_reasons.push(format!(
                "rotated_text_layer_mismatch:{rotated_body}/{visible_body}"
            ));
        }
    }

    // Count trusted digital characters available for alignment.
    let trusted_char_count = if !signals.spans.is_empty() {
        signals
            .spans
            .iter()
            .filter(|s| is_span_trusted_for_pool(s, signals.writing_direction))
            .map(|s| s.text.chars().filter(|c| !c.is_whitespace()).count())
            .sum()
    } else {
        sanitized_non_ws
    };
    if trusted_char_count < 10 {
        reject_reasons.push("insufficient_trusted_chars".into());
    }

    let mode = if reject_reasons.is_empty() {
        FusionMode::Full
    } else {
        FusionMode::Disabled
    };

    TextLayerTrustGate {
        mode,
        is_scan,
        has_type3_font,
        has_tainted_font,
        has_occluded_text,
        has_shifted_cmap,
        has_poison_chars,
        has_tr3_text,
        trusted_char_count,
        reject_reasons,
    }
}

/// Surgically align and repair localized VLM OCR confusions on `draft` using trusted digital
/// spans from `signals`. Fail-closed: if `evaluate_text_layer_trust(signals)` rejects the page,
/// `draft` is NOT modified and `outcome.rejected_untrusted == true`.
pub fn fuse_vlm_draft_with_digital_spans(
    draft: &mut PageDraft,
    signals: &PageSignals,
) -> PageFusionOutcome {
    let trust_gate = evaluate_text_layer_trust(signals);
    if !trust_gate.is_trusted_for_fusion() {
        return PageFusionOutcome {
            trust_gate,
            applied: false,
            rejected_untrusted: true,
            aligned_blocks: 0,
            skipped_blocks: 0,
            char_edits: 0,
            edits: Vec::new(),
        };
    }

    let mut pool = TrustedDigitalPool::build(signals, draft);
    if pool.streams.is_empty() {
        return PageFusionOutcome {
            trust_gate,
            applied: false,
            rejected_untrusted: false,
            aligned_blocks: 0,
            skipped_blocks: 0,
            char_edits: 0,
            edits: Vec::new(),
        };
    }

    let mut aligned_blocks = 0u32;
    let mut skipped_blocks = 0u32;
    let mut total_char_edits = 0u32;
    let mut edits: Vec<FusionBlockEdit> = Vec::new();
    let lang = signals.detected_lang;

    for block in &mut draft.blocks {
        fuse_block(
            block,
            &mut pool,
            lang,
            &mut aligned_blocks,
            &mut skipped_blocks,
            &mut total_char_edits,
            &mut edits,
        );
    }

    PageFusionOutcome {
        trust_gate,
        applied: aligned_blocks > 0 || total_char_edits > 0,
        rejected_untrusted: false,
        aligned_blocks,
        skipped_blocks,
        char_edits: total_char_edits,
        edits,
    }
}

fn fuse_block(
    block: &mut Block,
    pool: &mut TrustedDigitalPool,
    lang: LangTag,
    aligned_blocks: &mut u32,
    skipped_blocks: &mut u32,
    total_char_edits: &mut u32,
    edits: &mut Vec<FusionBlockEdit>,
) {
    match block {
        Block::Heading { id, content, .. } => {
            fuse_inline_unit(
                id,
                content,
                pool,
                lang,
                false,
                aligned_blocks,
                skipped_blocks,
                total_char_edits,
                edits,
            );
        }
        Block::Paragraph {
            id,
            content,
            human_locked,
            ..
        } => {
            if *human_locked {
                return;
            }
            fuse_inline_unit(
                id,
                content,
                pool,
                lang,
                false,
                aligned_blocks,
                skipped_blocks,
                total_char_edits,
                edits,
            );
        }
        Block::FootnoteDef { id, content, .. } => {
            fuse_inline_unit(
                id,
                content,
                pool,
                lang,
                false,
                aligned_blocks,
                skipped_blocks,
                total_char_edits,
                edits,
            );
        }
        Block::List { id, items, .. } => {
            for (idx, item) in items.iter_mut().enumerate() {
                let unit_id = format!("{id}_item_{idx}");
                fuse_inline_unit(
                    &unit_id,
                    item,
                    pool,
                    lang,
                    false,
                    aligned_blocks,
                    skipped_blocks,
                    total_char_edits,
                    edits,
                );
            }
        }
        Block::Table {
            id,
            caption,
            headers,
            rows,
            ..
        } => {
            if let Some(cap) = caption {
                let unit_id = format!("{id}_caption");
                fuse_inline_unit(
                    &unit_id,
                    cap,
                    pool,
                    lang,
                    false,
                    aligned_blocks,
                    skipped_blocks,
                    total_char_edits,
                    edits,
                );
            }
            for (r_idx, row) in headers.iter_mut().chain(rows.iter_mut()).enumerate() {
                for (c_idx, cell) in row.cells.iter_mut().enumerate() {
                    let unit_id = format!("{id}_r{r_idx}_c{c_idx}");
                    fuse_inline_unit(
                        &unit_id,
                        &mut cell.content,
                        pool,
                        lang,
                        true,
                        aligned_blocks,
                        skipped_blocks,
                        total_char_edits,
                        edits,
                    );
                }
            }
        }
        Block::Blockquote { blocks, .. } | Block::Callout { blocks, .. } => {
            for inner in blocks {
                fuse_block(
                    inner,
                    pool,
                    lang,
                    aligned_blocks,
                    skipped_blocks,
                    total_char_edits,
                    edits,
                );
            }
        }
        Block::Figure { id, caption, .. } => {
            // Never alter Figure `alt` text; fuse caption only when present.
            if let Some(cap) = caption {
                let unit_id = format!("{id}_caption");
                fuse_inline_unit(
                    &unit_id,
                    cap,
                    pool,
                    lang,
                    false,
                    aligned_blocks,
                    skipped_blocks,
                    total_char_edits,
                    edits,
                );
            }
        }
        Block::CodeBlock { .. }
        | Block::Equation { .. }
        | Block::ThematicBreak { .. }
        | Block::PageBreak { .. } => {}
    }
}

#[allow(clippy::too_many_arguments)]
fn fuse_inline_unit(
    unit_id: &str,
    content: &mut [Inline],
    pool: &mut TrustedDigitalPool,
    lang: LangTag,
    is_table_cell: bool,
    aligned_blocks: &mut u32,
    skipped_blocks: &mut u32,
    total_char_edits: &mut u32,
    edits: &mut Vec<FusionBlockEdit>,
) {
    let leaves_meta = collect_leaf_ranges(content);
    let vlm_text = leaves_meta.full_text.clone();
    let vlm_chars: Vec<char> = vlm_text.chars().collect();
    let non_ws_len = vlm_chars.iter().filter(|c| !c.is_whitespace()).count();
    if non_ws_len < 4 {
        *skipped_blocks += 1;
        return;
    }

    let Some(matched) = pool.find_best_match(&vlm_chars, is_table_cell) else {
        *skipped_blocks += 1;
        return;
    };

    let dig_chars: Vec<char> = matched.text.chars().collect();
    let len_v = vlm_chars.len().max(1);
    let len_d = dig_chars.len();
    let len_delta = len_v.abs_diff(len_d) as f32 / len_v as f32;
    if len_delta > MAX_BLOCK_LEN_DELTA {
        *skipped_blocks += 1;
        return;
    }

    let max_d = ((len_v.max(len_d) as f32 * 0.30).ceil() as usize).clamp(4, 160);
    let Some(ops) = myers_diff(&vlm_chars, &dig_chars, max_d) else {
        *skipped_blocks += 1;
        return;
    };

    let similarity = compute_ops_similarity(&ops, len_v, len_d);
    if similarity < MIN_BLOCK_SIMILARITY {
        *skipped_blocks += 1;
        return;
    }

    // Consume this digital range so subsequent blocks/columns never double-match it.
    pool.mark_consumed(matched.stream_idx, matched.char_range, matched.y_center);
    *aligned_blocks += 1;

    // Collect valid surgical edits mapped into single editable inline leaves.
    let mut leaf_edits: Vec<(usize, Range<usize>, String, u32)> = Vec::new();
    for (op_idx, op) in ops.iter().enumerate() {
        let DiffOp::Change { a, b } = op else {
            continue;
        };
        let v_slice = &vlm_chars[a.clone()];
        let d_slice = &dig_chars[b.clone()];
        if v_slice.is_empty() && d_slice.is_empty() {
            continue;
        }
        if v_slice.len() > MAX_HUNK_CHARS || d_slice.len() > MAX_HUNK_CHARS {
            continue;
        }
        if v_slice.len().abs_diff(d_slice.len()) > MAX_HUNK_LEN_DELTA {
            continue;
        }

        // Verify flanking exact anchor context from neighboring Equal ops.
        let left_anchor = if op_idx > 0 {
            match &ops[op_idx - 1] {
                DiffOp::Equal { a: prev_a, .. } => vlm_chars[prev_a.clone()]
                    .iter()
                    .filter(|c| !c.is_whitespace())
                    .count(),
                DiffOp::Change { .. } => 0,
            }
        } else {
            0
        };
        let right_anchor = if op_idx + 1 < ops.len() {
            match &ops[op_idx + 1] {
                DiffOp::Equal { a: next_a, .. } => vlm_chars[next_a.clone()]
                    .iter()
                    .filter(|c| !c.is_whitespace())
                    .count(),
                DiffOp::Change { .. } => 0,
            }
        } else {
            0
        };
        let anchor_ok = (left_anchor >= 2 && right_anchor >= 1)
            || (left_anchor >= 1 && right_anchor >= 2)
            || (a.start == 0 && right_anchor >= 3)
            || (a.end == vlm_chars.len() && left_anchor >= 3);
        if !anchor_ok {
            continue;
        }

        // Strict non-poison hygiene check on digital replacement chunk.
        if !is_replacement_chunk_hygienic(d_slice) {
            continue;
        }

        // Surgical category plausibility guard.
        let prev_ch = a
            .start
            .checked_sub(1)
            .and_then(|i| vlm_chars.get(i).copied());
        let next_ch = vlm_chars.get(a.end).copied();
        if !is_surgical_hunk_allowed(v_slice, d_slice, prev_ch, next_ch, lang, similarity) {
            continue;
        }

        // Ensure hunk sits strictly within a single editable leaf (preserving formatting tags).
        let Some((leaf_idx, local_range)) = leaves_meta.map_to_single_leaf(a) else {
            continue;
        };

        let repl_str: String = d_slice.iter().collect();
        let edit_cost = v_slice.len().max(d_slice.len()) as u32;
        leaf_edits.push((leaf_idx, local_range, repl_str, edit_cost));
    }

    if leaf_edits.is_empty() {
        return;
    }

    // Apply edits right-to-left within each leaf, verifying NFC hygiene per leaf before committing.
    let mut edits_by_leaf: BTreeMap<usize, Vec<LeafEdit>> = BTreeMap::new();
    for (leaf_idx, range, repl, cost) in leaf_edits {
        edits_by_leaf
            .entry(leaf_idx)
            .or_default()
            .push((range, repl, cost));
    }

    let mut applied_edits = 0u32;
    let mut leaf_cursor = 0usize;
    apply_leaf_edits_to_inlines(
        content,
        &mut leaf_cursor,
        &edits_by_leaf,
        &mut applied_edits,
    );

    if applied_edits > 0 {
        let updated_text = collect_leaf_ranges(content).full_text;
        *total_char_edits += applied_edits;
        edits.push(FusionBlockEdit {
            block_id: unit_id.to_string(),
            vlm_before: vlm_text,
            digital_after: updated_text,
            block_similarity: similarity,
            char_edits: applied_edits,
        });
    }
}

// ---------- Editable Inline Leaf Mapping ----------

struct LeafRanges {
    full_text: String,
    /// `(leaf_index, char_range_in_full_text, editable)`
    segments: Vec<(usize, Range<usize>, bool)>,
}

impl LeafRanges {
    fn map_to_single_leaf(&self, global: &Range<usize>) -> Option<(usize, Range<usize>)> {
        for &(leaf_idx, ref seg, editable) in &self.segments {
            if !editable {
                continue;
            }
            if global.start >= seg.start && global.end <= seg.end {
                // Pure insertion at the exact boundary of an empty/adjacent segment is safe
                // only when strictly inside or attached to an editable text leaf.
                return Some((
                    leaf_idx,
                    (global.start - seg.start)..(global.end - seg.start),
                ));
            }
        }
        None
    }
}

fn collect_leaf_ranges(inlines: &[Inline]) -> LeafRanges {
    let mut out = LeafRanges {
        full_text: String::new(),
        segments: Vec::new(),
    };
    let mut leaf_idx = 0usize;
    let mut char_pos = 0usize;
    collect_leaf_ranges_rec(inlines, &mut leaf_idx, &mut char_pos, &mut out);
    out
}

fn collect_leaf_ranges_rec(
    inlines: &[Inline],
    leaf_idx: &mut usize,
    char_pos: &mut usize,
    out: &mut LeafRanges,
) {
    for inl in inlines {
        match inl {
            Inline::Text { text }
            | Inline::Tcy { text }
            | Inline::EmDot { text }
            | Inline::Link { text, .. } => {
                let len = text.chars().count();
                let idx = *leaf_idx;
                *leaf_idx += 1;
                out.full_text.push_str(text);
                out.segments.push((idx, *char_pos..(*char_pos + len), true));
                *char_pos += len;
            }
            Inline::Ruby { segments, .. } => {
                for seg in segments {
                    let len = seg.base.chars().count();
                    let idx = *leaf_idx;
                    *leaf_idx += 1;
                    out.full_text.push_str(&seg.base);
                    out.segments.push((idx, *char_pos..(*char_pos + len), true));
                    *char_pos += len;
                }
            }
            Inline::Code { text } => {
                // Include code text in alignment context, but never mutate code spans blindly.
                let len = text.chars().count();
                let idx = *leaf_idx;
                *leaf_idx += 1;
                out.full_text.push_str(text);
                out.segments
                    .push((idx, *char_pos..(*char_pos + len), false));
                *char_pos += len;
            }
            Inline::NoteRef { label, .. } => {
                let len = label.chars().count();
                let idx = *leaf_idx;
                *leaf_idx += 1;
                out.full_text.push_str(label);
                out.segments
                    .push((idx, *char_pos..(*char_pos + len), false));
                *char_pos += len;
            }
            Inline::Strong { children }
            | Inline::Emphasis { children }
            | Inline::Underline { children }
            | Inline::Strike { children }
            | Inline::Sup { children }
            | Inline::Sub { children }
            | Inline::SmallCaps { children }
            | Inline::Bidi { children, .. }
            | Inline::Lang { children, .. } => {
                collect_leaf_ranges_rec(children, leaf_idx, char_pos, out);
            }
            Inline::InlineFigure { .. } | Inline::InlineMath { .. } | Inline::PageBreak { .. } => {}
        }
    }
}

type LeafEdit = (Range<usize>, String, u32);

fn apply_leaf_edits_to_inlines(
    inlines: &mut [Inline],
    leaf_idx: &mut usize,
    edits_by_leaf: &BTreeMap<usize, Vec<LeafEdit>>,
    applied_edits: &mut u32,
) {
    for inl in inlines {
        match inl {
            Inline::Text { text }
            | Inline::Tcy { text }
            | Inline::EmDot { text }
            | Inline::Link { text, .. } => {
                let idx = *leaf_idx;
                *leaf_idx += 1;
                if let Some(ed) = edits_by_leaf.get(&idx) {
                    apply_edits_to_leaf_string(text, ed, applied_edits);
                }
            }
            Inline::Ruby { segments, .. } => {
                for seg in segments {
                    let idx = *leaf_idx;
                    *leaf_idx += 1;
                    if let Some(ed) = edits_by_leaf.get(&idx) {
                        apply_edits_to_leaf_string(&mut seg.base, ed, applied_edits);
                    }
                }
            }
            Inline::Code { .. } | Inline::NoteRef { .. } => {
                *leaf_idx += 1;
            }
            Inline::Strong { children }
            | Inline::Emphasis { children }
            | Inline::Underline { children }
            | Inline::Strike { children }
            | Inline::Sup { children }
            | Inline::Sub { children }
            | Inline::SmallCaps { children }
            | Inline::Bidi { children, .. }
            | Inline::Lang { children, .. } => {
                apply_leaf_edits_to_inlines(children, leaf_idx, edits_by_leaf, applied_edits);
            }
            Inline::InlineFigure { .. } | Inline::InlineMath { .. } | Inline::PageBreak { .. } => {}
        }
    }
}

fn apply_edits_to_leaf_string(target: &mut String, edits: &[LeafEdit], applied_edits: &mut u32) {
    let mut sorted = edits.to_vec();
    sorted.sort_by_key(|a| std::cmp::Reverse(a.0.start));
    let mut chars: Vec<char> = target.chars().collect();
    let mut pending_cost = 0u32;
    let mut prev_start = usize::MAX;

    for (range, repl, cost) in sorted {
        if range.end > chars.len() || range.end > prev_start {
            continue;
        }
        let mut trial = chars.clone();
        trial.splice(range.clone(), repl.chars());
        let trial_str: String = trial.iter().collect();
        // Final per-leaf NFC / non-poison invariant gate before committing edit.
        if has_composable_nfd(&trial_str)
            || contains_pua_or_fffd(&trial_str)
            || contains_kangxi(&trial_str)
        {
            continue;
        }
        chars = trial;
        prev_start = range.start;
        pending_cost += cost;
    }

    if pending_cost > 0 {
        *target = chars.into_iter().collect();
        *applied_edits += pending_cost;
    }
}

// ---------- Trusted Digital Span Pool & Column-Safe Spatial Index ----------

struct DigitalStream {
    is_cell_segment: bool,
    chars: Vec<char>,
    /// Folded characters for robust matching (lowercase + JIS->NFC, 1-to-1 with `chars`).
    folded: Vec<char>,
    /// Per-char spatial y-center in `[0.0, 1.0]`.
    char_y: Vec<f32>,
    consumed: Vec<bool>,
    /// 3-gram -> char start indices in `folded`.
    trigrams: HashMap<[char; 3], Vec<usize>>,
    /// 2-gram -> char start indices for short CJK/cell matches.
    bigrams: HashMap<[char; 2], Vec<usize>>,
}

struct MatchedDigitalWindow {
    stream_idx: usize,
    char_range: Range<usize>,
    text: String,
    y_center: f32,
}

struct TrustedDigitalPool {
    streams: Vec<DigitalStream>,
    expected_y: f32,
}

impl DigitalStream {
    fn from_parts(parts: Vec<(String, f32)>, is_cell_segment: bool) -> Option<Self> {
        let mut text = String::new();
        let mut char_y = Vec::new();
        for (part, y) in parts {
            for ch in part.chars() {
                text.push(ch);
                char_y.push(y);
            }
        }
        let trimmed_len = text.chars().filter(|c| !c.is_whitespace()).count();
        if trimmed_len < 4 {
            return None;
        }
        let chars: Vec<char> = text.chars().collect();
        let folded: Vec<char> = chars.iter().map(|&c| fold_char_for_match(c)).collect();
        let mut trigrams: HashMap<[char; 3], Vec<usize>> = HashMap::new();
        let mut bigrams: HashMap<[char; 2], Vec<usize>> = HashMap::new();
        for (i, w) in folded.windows(3).enumerate() {
            trigrams.entry([w[0], w[1], w[2]]).or_default().push(i);
        }
        for (i, w) in folded.windows(2).enumerate() {
            bigrams.entry([w[0], w[1]]).or_default().push(i);
        }
        let consumed = vec![false; chars.len()];
        Some(Self {
            is_cell_segment,
            chars,
            folded,
            char_y,
            consumed,
            trigrams,
            bigrams,
        })
    }
}

impl TrustedDigitalPool {
    fn build(signals: &PageSignals, draft: &PageDraft) -> Self {
        // Collect figure bboxes and dropped H/F/watermark bboxes so they NEVER enter the pool.
        let mut excluded_boxes: Vec<NormBox> = Vec::new();
        let mut dropped_texts: Vec<String> = Vec::new();
        for d in &draft.dropped_elements {
            if let Some(b) = d.bbox {
                excluded_boxes.push(b);
            }
            let norm = normalize_ws_lower(&d.text_preview);
            if norm.chars().count() >= 3 {
                dropped_texts.push(norm);
            }
        }
        collect_figure_boxes(&draft.blocks, &mut excluded_boxes);

        let mut streams: Vec<DigitalStream> = Vec::new();

        if !signals.spans.is_empty() {
            let clean_spans: Vec<&RawTextSpan> = signals
                .spans
                .iter()
                .filter(|s| is_span_trusted_for_pool(s, signals.writing_direction))
                .filter(|s| {
                    !excluded_boxes
                        .iter()
                        .any(|ex| containment(&s.bbox, ex) >= 0.70 || s.bbox.iou(ex) >= 0.45)
                })
                .filter(|s| {
                    // Exclude margin spans whose text matches a dropped H/F preview.
                    let in_margin = s.bbox.bottom <= 0.11 || s.bbox.top >= 0.89;
                    if !in_margin || dropped_texts.is_empty() {
                        return true;
                    }
                    let low = normalize_ws_lower(&s.text);
                    !dropped_texts
                        .iter()
                        .any(|dt| dt.contains(&low) && low.len() >= 3)
                })
                .collect();

            // Partition into column-safe groups so multi-column pages NEVER interleave columns.
            let col_groups = partition_columns(&clean_spans, signals.likely_two_column);
            for col_spans in col_groups {
                let lines = build_visual_lines(&col_spans);
                // Add full column-ordered stream for paragraphs, headings, lists.
                let mut col_parts: Vec<(String, f32)> = Vec::new();
                for (l_idx, line) in lines.iter().enumerate() {
                    let y = (line.bbox.top + line.bbox.bottom) * 0.5;
                    if l_idx > 0 {
                        let prev = &lines[l_idx - 1];
                        let sep =
                            line_join_separator(&prev.text, &line.text, signals.detected_lang);
                        if !sep.is_empty() {
                            col_parts.push((sep.to_string(), y));
                        }
                    }
                    col_parts.push((line.text.clone(), y));
                    // Also add wide-gap cell segments for isolated table-cell alignment.
                    for seg in &line.cell_segments {
                        if let Some(ds) =
                            DigitalStream::from_parts(vec![(seg.text.clone(), y)], true)
                        {
                            streams.push(ds);
                        }
                    }
                }
                if let Some(ds) = DigitalStream::from_parts(col_parts, false) {
                    streams.push(ds);
                }
            }
        } else if !signals.sanitized_text.trim().is_empty() {
            // Fallback when tests construct `PageSignals` with `sanitized_text` and empty `spans`.
            let lines: Vec<&str> = signals
                .sanitized_text
                .lines()
                .map(str::trim)
                .filter(|l| !l.is_empty())
                .collect();
            let n = lines.len().max(1) as f32;
            let mut parts = Vec::new();
            for (idx, line) in lines.iter().enumerate() {
                let y = (idx as f32 + 0.5) / n;
                if idx > 0 {
                    parts.push(("\n".to_string(), y));
                }
                parts.push(((*line).to_string(), y));
            }
            if let Some(ds) = DigitalStream::from_parts(parts, false) {
                streams.push(ds);
            }
        }

        Self {
            streams,
            expected_y: 0.0,
        }
    }

    fn mark_consumed(&mut self, stream_idx: usize, range: Range<usize>, y_center: f32) {
        if let Some(s) = self.streams.get_mut(stream_idx) {
            for i in range.start..range.end.min(s.consumed.len()) {
                s.consumed[i] = true;
            }
        }
        if y_center >= self.expected_y {
            self.expected_y = y_center;
        }
    }

    fn find_best_match(
        &self,
        vlm_chars: &[char],
        prefer_cell_segments: bool,
    ) -> Option<MatchedDigitalWindow> {
        let vlm_len = vlm_chars.len();
        if vlm_len < 4 {
            return None;
        }
        let vlm_folded: Vec<char> = vlm_chars.iter().map(|&c| fold_char_for_match(c)).collect();
        let use_bigrams = vlm_len < 8;
        let max_d = ((vlm_len as f32 * 0.25).ceil() as usize).clamp(4, 120);

        let mut best: Option<(f32, MatchedDigitalWindow)> = None;

        for (s_idx, stream) in self.streams.iter().enumerate() {
            // Table cells prefer cell segments first, then column streams; prose skips tiny cell segments.
            if !prefer_cell_segments && stream.is_cell_segment {
                continue;
            }
            if stream.chars.len() + ((vlm_len as f32 * MAX_BLOCK_LEN_DELTA).ceil() as usize)
                < vlm_len
            {
                continue;
            }

            // Vote for approximate start offsets via 3-gram (or 2-gram) inverted index.
            let mut votes: HashMap<isize, u32> = HashMap::new();
            if use_bigrams {
                for (q_pos, w) in vlm_folded.windows(2).enumerate() {
                    if let Some(positions) = stream.bigrams.get(&[w[0], w[1]]) {
                        for &p in positions.iter().take(32) {
                            let approx_start = p as isize - q_pos as isize;
                            let bucket = approx_start.div_euclid(4) * 4;
                            *votes.entry(bucket).or_insert(0) += 1;
                        }
                    }
                }
            } else {
                let step = (vlm_len / 64).max(1);
                let mut q_pos = 0usize;
                while q_pos + 3 <= vlm_folded.len() {
                    let key = [
                        vlm_folded[q_pos],
                        vlm_folded[q_pos + 1],
                        vlm_folded[q_pos + 2],
                    ];
                    if let Some(positions) = stream.trigrams.get(&key) {
                        for &p in positions.iter().take(24) {
                            let approx_start = p as isize - q_pos as isize;
                            let bucket = approx_start.div_euclid(6) * 6;
                            *votes.entry(bucket).or_insert(0) += 1;
                        }
                    }
                    q_pos += step;
                }
            }

            if votes.is_empty() {
                continue;
            }

            let mut ranked: Vec<(isize, u32)> = votes.into_iter().collect();
            ranked.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));

            for (approx_start, _v) in ranked.into_iter().take(6) {
                let base_start =
                    approx_start.clamp(0, stream.chars.len().saturating_sub(1) as isize) as usize;
                let (start, end) = refine_window_bounds(&vlm_folded, &stream.folded, base_start);
                if end <= start {
                    continue;
                }
                let cand_len = end - start;
                let len_delta = vlm_len.abs_diff(cand_len) as f32 / vlm_len as f32;
                if len_delta > MAX_BLOCK_LEN_DELTA {
                    continue;
                }
                // Reject candidates that overlap heavily with already-consumed spans.
                let consumed_cnt = stream.consumed[start..end].iter().filter(|&&c| c).count();
                if consumed_cnt * 4 > cand_len {
                    continue;
                }

                let dig_slice = &stream.chars[start..end];
                let Some(ops) = myers_diff(vlm_chars, dig_slice, max_d) else {
                    continue;
                };
                let sim = compute_ops_similarity(&ops, vlm_len, cand_len);
                if sim < MIN_BLOCK_SIMILARITY {
                    continue;
                }

                let y_mid = stream.char_y[(start + end) / 2];
                let spatial_penalty = if y_mid + 0.05 < self.expected_y {
                    0.02
                } else {
                    ((y_mid - self.expected_y).abs() * 0.02).min(0.02)
                };
                let cell_bonus = if prefer_cell_segments && stream.is_cell_segment {
                    0.015
                } else {
                    0.0
                };
                let score = sim - spatial_penalty + cell_bonus;

                if best.as_ref().is_none_or(|(bs, _)| score > *bs) {
                    best = Some((
                        score,
                        MatchedDigitalWindow {
                            stream_idx: s_idx,
                            char_range: start..end,
                            text: dig_slice.iter().collect(),
                            y_center: y_mid,
                        },
                    ));
                }
            }
        }

        best.map(|(_, m)| m)
    }
}

fn refine_window_bounds(
    vlm_folded: &[char],
    dig_folded: &[char],
    approx_start: usize,
) -> (usize, usize) {
    let vlen = vlm_folded.len();
    let dlen = dig_folded.len();
    let slack = (vlen / 6).clamp(4, 16);

    // Refine start index: find exact 2-char (or 1-char) prefix match closest to approx_start,
    // skipping variation selectors so we never slice right onto an orphaned IVS.
    let s_lo = approx_start.saturating_sub(slack);
    let s_hi = (approx_start + slack).min(dlen.saturating_sub(1));
    let mut best_start = approx_start.min(dlen.saturating_sub(1));
    let mut best_start_score = i32::MIN;
    for s in s_lo..=s_hi {
        if is_variation_selector_char(dig_folded[s]) {
            continue;
        }
        let mut sc = 0i32;
        // Next base positions after `s` skipping any variation selector attached to a Han glyph.
        let s1 = next_non_vs_index(dig_folded, s + 1);
        let s2 = s1.and_then(|i| next_non_vs_index(dig_folded, i + 1));
        if dig_folded[s] == vlm_folded[0] {
            sc += 4;
            if let Some(i1) = s1
                && vlen > 1
                && dig_folded[i1] == vlm_folded[1]
            {
                sc += 6;
            }
            if let Some(i2) = s2
                && vlen > 2
                && dig_folded[i2] == vlm_folded[2]
            {
                sc += 4;
            }
        } else if let Some(i1) = s1
            && vlen > 1
            && dig_folded[i1] == vlm_folded[1]
        {
            // Allows single-char mismatch right at index 0 (e.g. `l2.5%` vs `12.5%`).
            sc += 3;
            if let Some(i2) = s2
                && vlen > 2
                && dig_folded[i2] == vlm_folded[2]
            {
                sc += 5;
            }
        }
        // Prefer word boundaries when VLM starts with non-whitespace.
        if s == 0 || dig_folded[s - 1].is_whitespace() {
            sc += 1;
        }
        let dist_pen = (s.abs_diff(approx_start) as i32) / 3;
        let total = sc - dist_pen;
        if total > best_start_score {
            best_start_score = total;
            best_start = s;
        }
    }

    // Refine end index: find exact 2-char suffix match closest to `best_start + vlen`.
    let approx_end = (best_start + vlen).min(dlen);
    let e_lo = approx_end.saturating_sub(slack).max(best_start + 1);
    let e_hi = (approx_end + slack).min(dlen);
    let mut best_end = approx_end;
    let mut best_end_score = -1i32;
    for e in e_lo..=e_hi {
        let mut sc = 0i32;
        if dig_folded[e - 1] == vlm_folded[vlen - 1] {
            sc += 4;
            if e >= 2 && vlen >= 2 && dig_folded[e - 2] == vlm_folded[vlen - 2] {
                sc += 6;
            }
            if e >= 3 && vlen >= 3 && dig_folded[e - 3] == vlm_folded[vlen - 3] {
                sc += 4;
            }
        } else if e >= 2 && vlen >= 2 && dig_folded[e - 2] == vlm_folded[vlen - 2] {
            sc += 3;
            if e >= 3 && vlen >= 3 && dig_folded[e - 3] == vlm_folded[vlen - 3] {
                sc += 5;
            }
        }
        if e == dlen || dig_folded[e].is_whitespace() {
            sc += 1;
        }
        let dist_pen = (e.abs_diff(approx_end) as i32) / 3;
        let total = sc - dist_pen;
        if total > best_end_score {
            best_end_score = total;
            best_end = e;
        }
    }

    // Preserve any trailing variation selector attached to the final matched Han base character.
    while best_end < dlen && is_variation_selector_char(dig_folded[best_end]) {
        best_end += 1;
    }

    // Trim accidental leading/trailing whitespace if VLM does not have it.
    while best_start < best_end
        && dig_folded[best_start].is_whitespace()
        && !vlm_folded[0].is_whitespace()
    {
        best_start += 1;
    }
    while best_end > best_start
        && dig_folded[best_end - 1].is_whitespace()
        && !vlm_folded[vlen - 1].is_whitespace()
    {
        best_end -= 1;
    }

    (best_start, best_end)
}

// ---------- Exact Myers O(ND) Diff ----------

/// Coalesced Myers diff operation between VLM chars (`a`) and trusted digital chars (`b`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DiffOp {
    Equal { a: Range<usize>, b: Range<usize> },
    Change { a: Range<usize>, b: Range<usize> },
}

#[derive(Debug, Clone, Copy)]
enum RawStep {
    Equal(usize, usize),
    Delete(usize),
    Insert(usize),
}

/// Exact bounded Myers O(ND) shortest-edit-script diff on character slices.
/// Returns `None` if the shortest edit distance exceeds `max_d`.
pub fn myers_diff(a: &[char], b: &[char], max_d: usize) -> Option<Vec<DiffOp>> {
    let n = a.len();
    let m = b.len();
    if n == 0 && m == 0 {
        return Some(Vec::new());
    }
    if n.abs_diff(m) > max_d {
        return None;
    }
    if n == 0 {
        return Some(vec![DiffOp::Change { a: 0..0, b: 0..m }]);
    }
    if m == 0 {
        return Some(vec![DiffOp::Change { a: 0..n, b: 0..0 }]);
    }

    let offset = max_d as isize;
    let v_len = 2 * max_d + 1;
    let mut v = vec![0isize; v_len];
    let mut trace: Vec<Vec<isize>> = Vec::with_capacity(max_d.min(n + m) + 1);
    let mut found_d: Option<usize> = None;

    'outer: for d in 0..=max_d {
        trace.push(v.clone());
        let d_i = d as isize;
        let mut k = -d_i;
        while k <= d_i {
            let mut x = if d == 0 {
                0
            } else if k == -d_i
                || (k != d_i && v[(k - 1 + offset) as usize] < v[(k + 1 + offset) as usize])
            {
                v[(k + 1 + offset) as usize]
            } else {
                v[(k - 1 + offset) as usize] + 1
            };
            let mut y = x - k;
            while (x as usize) < n && (y as usize) < m && a[x as usize] == b[y as usize] {
                x += 1;
                y += 1;
            }
            v[(k + offset) as usize] = x;
            if x as usize >= n && y as usize >= m {
                found_d = Some(d);
                break 'outer;
            }
            k += 2;
        }
    }

    let final_d = found_d?;
    let mut steps: Vec<RawStep> = Vec::with_capacity(n.max(m) + final_d);
    let mut x = n as isize;
    let mut y = m as isize;

    for d in (1..=final_d).rev() {
        let prev_v = &trace[d];
        let d_i = d as isize;
        let k = x - y;
        let prev_k = if k == -d_i
            || (k != d_i && prev_v[(k - 1 + offset) as usize] < prev_v[(k + 1 + offset) as usize])
        {
            k + 1
        } else {
            k - 1
        };
        let prev_x = prev_v[(prev_k + offset) as usize];
        let prev_y = prev_x - prev_k;

        while x > prev_x && y > prev_y {
            x -= 1;
            y -= 1;
            steps.push(RawStep::Equal(x as usize, y as usize));
        }
        if x == prev_x {
            y -= 1;
            steps.push(RawStep::Insert(y as usize));
        } else {
            x -= 1;
            steps.push(RawStep::Delete(x as usize));
        }
    }
    while x > 0 && y > 0 {
        x -= 1;
        y -= 1;
        steps.push(RawStep::Equal(x as usize, y as usize));
    }
    steps.reverse();

    // Coalesce consecutive Equal and consecutive Delete/Insert into structured DiffOps.
    let mut ops: Vec<DiffOp> = Vec::new();
    let mut i = 0usize;
    while i < steps.len() {
        match steps[i] {
            RawStep::Equal(ai, bi) => {
                let a_start = ai;
                let b_start = bi;
                let mut a_end = ai + 1;
                let mut b_end = bi + 1;
                i += 1;
                while i < steps.len() {
                    if let RawStep::Equal(na, nb) = steps[i] {
                        a_end = na + 1;
                        b_end = nb + 1;
                        i += 1;
                    } else {
                        break;
                    }
                }
                ops.push(DiffOp::Equal {
                    a: a_start..a_end,
                    b: b_start..b_end,
                });
            }
            RawStep::Delete(_) | RawStep::Insert(_) => {
                let mut a_start: Option<usize> = None;
                let mut a_end = 0usize;
                let mut b_start: Option<usize> = None;
                let mut b_end = 0usize;
                while i < steps.len() {
                    match steps[i] {
                        RawStep::Delete(ai) => {
                            if a_start.is_none() {
                                a_start = Some(ai);
                            }
                            a_end = ai + 1;
                            i += 1;
                        }
                        RawStep::Insert(bi) => {
                            if b_start.is_none() {
                                b_start = Some(bi);
                            }
                            b_end = bi + 1;
                            i += 1;
                        }
                        RawStep::Equal(_, _) => break,
                    }
                }
                let (as_, ae) = match a_start {
                    Some(s) => (s, a_end),
                    None => {
                        let pos = ops
                            .last()
                            .map(|o| match o {
                                DiffOp::Equal { a, .. } | DiffOp::Change { a, .. } => a.end,
                            })
                            .unwrap_or(0);
                        (pos, pos)
                    }
                };
                let (bs_, be) = match b_start {
                    Some(s) => (s, b_end),
                    None => {
                        let pos = ops
                            .last()
                            .map(|o| match o {
                                DiffOp::Equal { b, .. } | DiffOp::Change { b, .. } => b.end,
                            })
                            .unwrap_or(0);
                        (pos, pos)
                    }
                };
                ops.push(DiffOp::Change {
                    a: as_..ae,
                    b: bs_..be,
                });
            }
        }
    }

    Some(ops)
}

fn compute_ops_similarity(ops: &[DiffOp], len_a: usize, len_b: usize) -> f32 {
    let denom = len_a.max(len_b).max(1) as f32;
    let edit_cost: usize = ops
        .iter()
        .map(|op| match op {
            DiffOp::Equal { .. } => 0,
            DiffOp::Change { a, b } => a.len().max(b.len()),
        })
        .sum();
    (1.0 - (edit_cost as f32 / denom)).clamp(0.0, 1.0)
}

// ---------- Visual Line & Column Partitioning ----------

struct CellSegment {
    text: String,
}

struct VisualLine {
    text: String,
    bbox: NormBox,
    cell_segments: Vec<CellSegment>,
}

fn find_true_column_gutter(spans: &[&RawTextSpan]) -> Option<f32> {
    // Only split into two columns when there is a real vertical whitespace strip (>= 2.5% wide)
    // in `[0.40, 0.60]` with substantial non-spanning body text on both left and right sides.
    let body: Vec<&RawTextSpan> = spans
        .iter()
        .copied()
        .filter(|s| s.bbox.top >= 0.08 && s.bbox.bottom <= 0.92 && s.bbox.width() <= 0.50)
        .collect();
    if body.len() < 8 {
        return None;
    }
    let mut best_gutter: Option<(f32, usize)> = None;
    for step in 0..=20 {
        let gx = 0.40 + (step as f32) * 0.01;
        let band_lo = gx - 0.012;
        let band_hi = gx + 0.012;
        let crosses = body
            .iter()
            .filter(|s| s.bbox.right > band_lo && s.bbox.left < band_hi)
            .count();
        if crosses > 0 {
            continue;
        }
        let left_cnt = body.iter().filter(|s| s.bbox.right <= band_lo).count();
        let right_cnt = body.iter().filter(|s| s.bbox.left >= band_hi).count();
        if left_cnt >= 4 && right_cnt >= 4 {
            let balance = left_cnt.min(right_cnt);
            if best_gutter.is_none_or(|(_, b)| balance > b) {
                best_gutter = Some((gx, balance));
            }
        }
    }
    best_gutter.map(|(gx, _)| gx)
}

fn partition_columns<'a>(
    spans: &[&'a RawTextSpan],
    likely_two_column: bool,
) -> Vec<Vec<&'a RawTextSpan>> {
    if !likely_two_column {
        return vec![spans.to_vec()];
    }
    let Some(gutter_x) = find_true_column_gutter(spans) else {
        return vec![spans.to_vec()];
    };
    let mut spanning: Vec<&'a RawTextSpan> = Vec::new();
    let mut left_col: Vec<&'a RawTextSpan> = Vec::new();
    let mut right_col: Vec<&'a RawTextSpan> = Vec::new();
    for &sp in spans {
        if sp.bbox.left < gutter_x - 0.03 && sp.bbox.right > gutter_x + 0.03 {
            spanning.push(sp);
        } else if (sp.bbox.left + sp.bbox.right) * 0.5 < gutter_x {
            left_col.push(sp);
        } else {
            right_col.push(sp);
        }
    }
    let mut groups = Vec::new();
    if !spanning.is_empty() {
        groups.push(spanning);
    }
    if !left_col.is_empty() {
        groups.push(left_col);
    }
    if !right_col.is_empty() {
        groups.push(right_col);
    }
    if groups.is_empty() {
        groups.push(spans.to_vec());
    }
    groups
}

fn build_visual_lines(spans: &[&RawTextSpan]) -> Vec<VisualLine> {
    if spans.is_empty() {
        return Vec::new();
    }
    let mut sorted = spans.to_vec();
    sorted.sort_by(|a, b| {
        a.bbox
            .top
            .total_cmp(&b.bbox.top)
            .then_with(|| a.bbox.left.total_cmp(&b.bbox.left))
    });

    let mut groups: Vec<Vec<&RawTextSpan>> = Vec::new();
    for sp in sorted {
        let cy = (sp.bbox.top + sp.bbox.bottom) * 0.5;
        let mut placed = false;
        for g in groups.iter_mut().rev().take(6) {
            let g_cy: f32 = g
                .iter()
                .map(|s| (s.bbox.top + s.bbox.bottom) * 0.5)
                .sum::<f32>()
                / g.len() as f32;
            let avg_h: f32 = g.iter().map(|s| s.bbox.height()).sum::<f32>() / g.len() as f32;
            let tol = avg_h.max(sp.bbox.height()).max(0.008) * 0.60;
            if (cy - g_cy).abs() <= tol {
                g.push(sp);
                placed = true;
                break;
            }
        }
        if !placed {
            groups.push(vec![sp]);
        }
    }

    groups.sort_by(|a, b| {
        let ya = a.iter().map(|s| s.bbox.top).fold(f32::INFINITY, f32::min);
        let yb = b.iter().map(|s| s.bbox.top).fold(f32::INFINITY, f32::min);
        ya.total_cmp(&yb)
    });

    let mut lines = Vec::with_capacity(groups.len());
    for mut g in groups {
        g.sort_by(|a, b| a.bbox.left.total_cmp(&b.bbox.left));
        let mut bbox = g[0].bbox;
        let mut full_text = String::new();
        let mut cell_segments: Vec<CellSegment> = Vec::new();
        let mut cur_seg = String::new();

        for (i, sp) in g.iter().enumerate() {
            bbox = bbox.union(&sp.bbox);
            if i == 0 {
                full_text.push_str(&sp.text);
                cur_seg.push_str(&sp.text);
                continue;
            }
            let prev = g[i - 1];
            let gap = sp.bbox.left - prev.bbox.right;
            let need_space = should_insert_inline_space(&prev.text, &sp.text, gap);
            if need_space {
                full_text.push(' ');
            }
            full_text.push_str(&sp.text);

            // Split wide horizontal gaps into separate table-cell segments.
            if gap >= 0.032 {
                if !cur_seg.trim().is_empty() {
                    cell_segments.push(CellSegment {
                        text: cur_seg.trim().to_string(),
                    });
                }
                cur_seg = sp.text.clone();
            } else {
                if need_space {
                    cur_seg.push(' ');
                }
                cur_seg.push_str(&sp.text);
            }
        }
        if !cur_seg.trim().is_empty() {
            cell_segments.push(CellSegment {
                text: cur_seg.trim().to_string(),
            });
        }
        lines.push(VisualLine {
            text: full_text,
            bbox,
            cell_segments,
        });
    }
    lines
}

fn should_insert_inline_space(prev: &str, next: &str, x_gap: f32) -> bool {
    let (Some(lc), Some(fc)) = (prev.chars().last(), next.chars().next()) else {
        return false;
    };
    if is_cjk_no_space_char(lc) && is_cjk_no_space_char(fc) && x_gap < 0.012 {
        return false;
    }
    if matches!(lc, '（' | '「' | '『' | '【' | '《')
        || matches!(fc, '。' | '、' | '，' | '）' | '」' | '』' | '】' | '》')
    {
        return false;
    }
    true
}

fn line_join_separator(prev_line: &str, next_line: &str, lang: LangTag) -> &'static str {
    let dec = join_lines(
        &LineBoundary {
            text: prev_line.to_string(),
            fill_ratio: 0.75,
            has_indent: false,
            is_heading_or_list: false,
        },
        &LineBoundary {
            text: next_line.to_string(),
            fill_ratio: 0.75,
            has_indent: false,
            is_heading_or_list: false,
        },
        lang,
    );
    match dec {
        JoinDecision::NoSpace | JoinDecision::StripHyphen | JoinDecision::KeepHyphen => "",
        JoinDecision::Space | JoinDecision::AskDecisions => " ",
    }
}

// ---------- Hygiene & Surgical Substitution Predicates ----------

fn is_span_trusted_for_pool(span: &RawTextSpan, writing_dir: WritingDirection) -> bool {
    if span.trust != SpanTrust::Clean
        || span.tr_mode == 3
        || span.is_occluded
        || span.fill_alpha < 0.05
    {
        return false;
    }
    if writing_dir != WritingDirection::VerticalRl && is_rotated_angle(span.angle_deg) {
        return false;
    }
    !contains_pua_or_fffd(&span.text)
        && !contains_kangxi(&span.text)
        && !has_composable_nfd(&span.text)
}

fn is_replacement_chunk_hygienic(dig_slice: &[char]) -> bool {
    let s: String = dig_slice.iter().collect();
    if s.contains("{{") || s.contains("}}") {
        return false;
    }
    for &ch in dig_slice {
        let cp = ch as u32;
        if ch == '\u{FFFD}'
            || is_pua_char(ch)
            || is_kangxi_radical_char(ch)
            || matches!(cp, 0x00..=0x1F | 0x7F)
        {
            return false;
        }
    }
    true
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ScriptFamily {
    Hangul,
    Han,
    Kana,
    Latin,
    Digit,
    PunctOrOther,
}

fn classify_script(ch: char) -> ScriptFamily {
    let cp = ch as u32;
    if matches!(
        cp,
        0xAC00..=0xD7A3 | 0x1100..=0x11FF | 0x3130..=0x318F | 0xA960..=0xA97F | 0xD7B0..=0xD7FF
    ) {
        ScriptFamily::Hangul
    } else if matches!(
        cp,
        0x3400..=0x4DBF | 0x4E00..=0x9FFF | 0xF900..=0xFAFF | 0x20000..=0x2EE5F
    ) {
        ScriptFamily::Han
    } else if matches!(cp, 0x3040..=0x30FF | 0x31F0..=0x31FF) {
        ScriptFamily::Kana
    } else if ch.is_ascii_alphabetic() {
        ScriptFamily::Latin
    } else if ch.is_ascii_digit() {
        ScriptFamily::Digit
    } else {
        ScriptFamily::PunctOrOther
    }
}

fn is_ocr_confusable_pair(v_slice: &[char], d_slice: &[char]) -> bool {
    let v: String = v_slice.iter().collect();
    let d: String = d_slice.iter().collect();
    // Classic multi-char ligature/OCR confusions.
    if matches!(
        (v.as_str(), d.as_str()),
        ("rn", "m")
            | ("m", "rn")
            | ("cl", "d")
            | ("d", "cl")
            | ("vv", "w")
            | ("w", "vv")
            | ("ii", "u")
            | ("ri", "n")
            | ("ni", "m")
    ) {
        return true;
    }
    // Single-char or short digit/letter confusions (`0/O`, `1/l/I`, `5/S`, `8/B`, decimal/comma).
    let has_digit = v_slice
        .iter()
        .chain(d_slice.iter())
        .any(|c| c.is_ascii_digit());
    let all_ocr_num_chars = v_slice.iter().chain(d_slice.iter()).all(|c| {
        c.is_ascii_digit()
            || matches!(
                c,
                'O' | 'o'
                    | 'l'
                    | 'I'
                    | '|'
                    | 'S'
                    | 's'
                    | 'B'
                    | 'Z'
                    | 'z'
                    | '.'
                    | ','
                    | '%'
                    | '-'
                    | '$'
                    | '₩'
                    | '¥'
                    | '€'
                    | '£'
            )
    });
    has_digit && all_ocr_num_chars
}

fn is_hangul_or_cjk_char(ch: char) -> bool {
    let cp = ch as u32;
    matches!(
        cp,
        0xAC00..=0xD7A3
            | 0x1100..=0x11FF
            | 0x3130..=0x318F
            | 0xA960..=0xA97F
            | 0xD7B0..=0xD7FF
            | 0x4E00..=0x9FFF
            | 0x3400..=0x4DBF
            | 0xF900..=0xFAFF
            | 0x20000..=0x2EE5F
            | 0x3040..=0x30FF
            | 0x31F0..=0x31FF
    )
}

fn strip_ascii_spaces(slice: &[char]) -> Vec<char> {
    slice.iter().copied().filter(|&c| c != ' ').collect()
}

fn has_ascii_space_adjacent_to_hangul_or_cjk(
    slice: &[char],
    prev_ch: Option<char>,
    next_ch: Option<char>,
) -> bool {
    for (idx, &ch) in slice.iter().enumerate() {
        if ch != ' ' {
            continue;
        }
        let left = if idx > 0 {
            Some(slice[idx - 1])
        } else {
            prev_ch
        };
        let right = slice.get(idx + 1).copied().or(next_ch);
        if left.is_some_and(is_hangul_or_cjk_char) || right.is_some_and(is_hangul_or_cjk_char) {
            return true;
        }
    }
    false
}

/// Rejects `pdftotext` kerning mid-word space injections and whitespace-only edits adjacent to
/// Hangul syllables (`U+AC00..=U+D7A3`) or CJK Unified Ideographs/Kana (e.g. `기울기를 -> 기 울기를`,
/// `국무총리 -> 국무 총리`, `热硫化 -> 热 硫化`).
fn is_hangul_cjk_space_injection_or_ws_only(
    v_slice: &[char],
    d_slice: &[char],
    prev_ch: Option<char>,
    next_ch: Option<char>,
) -> bool {
    let v_only_ws = v_slice.iter().all(|c| c.is_whitespace());
    let d_only_ws = d_slice.iter().all(|c| c.is_whitespace());
    if v_only_ws
        && d_only_ws
        && (prev_ch.is_some_and(is_hangul_or_cjk_char)
            || next_ch.is_some_and(is_hangul_or_cjk_char))
    {
        return true;
    }

    let v_has_ascii_space = v_slice.contains(&' ');
    let d_inserts_cjk_space =
        has_ascii_space_adjacent_to_hangul_or_cjk(d_slice, prev_ch, next_ch);
    if d_inserts_cjk_space
        && !v_has_ascii_space
        && (strip_ascii_spaces(v_slice) == strip_ascii_spaces(d_slice) || !d_only_ws)
    {
        return true;
    }

    false
}

fn is_surgical_hunk_allowed(
    v_slice: &[char],
    d_slice: &[char],
    prev_ch: Option<char>,
    next_ch: Option<char>,
    _lang: LangTag,
    _block_similarity: f32,
) -> bool {
    // 0. Hard guard against Hangul/CJK mid-word ASCII space injection and CJK whitespace-only churn.
    if is_hangul_cjk_space_injection_or_ws_only(v_slice, d_slice, prev_ch, next_ch) {
        return false;
    }

    // 1. Lossless Unicode restoration: IVS (U+E0100..=U+E01EF), JIS compat ideographs, Old Hangul.
    if d_slice.iter().any(|&c| is_variation_selector_char(c)) {
        // Pure IVS insertion immediately after a Han base character (never replace the base!).
        if d_slice.iter().all(|&c| is_variation_selector_char(c)) {
            return v_slice.is_empty()
                && prev_ch.is_some_and(|c| classify_script(c) == ScriptFamily::Han);
        }
        // Or `[base, ivs]` restoring IVS on a matching Han base.
        return d_slice.len() == 2
            && classify_script(d_slice[0]) == ScriptFamily::Han
            && is_variation_selector_char(d_slice[1])
            && v_slice.len() == 1
            && classify_script(v_slice[0]) == ScriptFamily::Han;
    }
    if d_slice.iter().any(|&c| {
        is_protected_jis_compat(c)
            || matches!(c as u32, 0x1100..=0x11FF | 0xA960..=0xA97F | 0xD7B0..=0xD7FF)
    }) {
        return true;
    }

    // 2. Digit / critical-token / classic OCR confusable fix (`0/O`, `1/l`, `rn/m`, `125%` -> `12.5%`).
    if is_ocr_confusable_pair(v_slice, d_slice) {
        return true;
    }

    // 3. Reject whitespace-only edits (never inject/drop spacing via digital span kerning).
    let v_only_ws = v_slice.iter().all(|c| c.is_whitespace());
    let d_only_ws = d_slice.iter().all(|c| c.is_whitespace());
    if v_only_ws && d_only_ws {
        return false;
    }

    // 4. Same-script localized character/spelling repair (Hangul<->Hangul, Han<->Han,
    //    Kana<->Kana, Latin<->Latin, Digit<->Digit).
    let v_non_ws: Vec<char> = v_slice
        .iter()
        .copied()
        .filter(|c| !c.is_whitespace())
        .collect();
    let d_non_ws: Vec<char> = d_slice
        .iter()
        .copied()
        .filter(|c| !c.is_whitespace())
        .collect();
    if !v_non_ws.is_empty() && !d_non_ws.is_empty() {
        let fam = classify_script(v_non_ws[0]);
        if fam != ScriptFamily::PunctOrOther
            && v_non_ws.iter().all(|&c| classify_script(c) == fam)
            && d_non_ws.iter().all(|&c| classify_script(c) == fam)
        {
            return true;
        }
    }

    // 5. Single missing/extra character of the same script as its immediate anchor neighbor
    //    (e.g. `PostgrsSQL` -> `PostgreSQL` or missing single Latin/Hangul char inside a word).
    if v_non_ws.is_empty() && d_non_ws.len() == 1 {
        let fam = classify_script(d_non_ws[0]);
        if fam != ScriptFamily::PunctOrOther
            && (prev_ch.is_some_and(|c| classify_script(c) == fam)
                || next_ch.is_some_and(|c| classify_script(c) == fam))
        {
            return true;
        }
    }
    if d_non_ws.is_empty() && v_non_ws.len() == 1 {
        let fam = classify_script(v_non_ws[0]);
        if fam != ScriptFamily::PunctOrOther
            && (prev_ch.is_some_and(|c| classify_script(c) == fam)
                || next_ch.is_some_and(|c| classify_script(c) == fam))
        {
            return true;
        }
    }

    false
}

fn contains_pua_or_fffd(s: &str) -> bool {
    s.chars().any(|c| c == '\u{FFFD}' || is_pua_char(c))
}

fn contains_kangxi(s: &str) -> bool {
    s.chars().any(is_kangxi_radical_char)
}

fn is_rotated_angle(angle_deg: f32) -> bool {
    let a = angle_deg.abs() % 360.0;
    a >= 15.0 && (a - 180.0).abs() >= 15.0 && (360.0 - a) >= 15.0
}

fn looks_like_arxiv_margin_span(sp: &RawTextSpan) -> bool {
    let cx = (sp.bbox.left + sp.bbox.right) * 0.5;
    let in_margin = !(0.06..=0.94).contains(&cx);
    let vertical =
        (sp.angle_deg.abs() - 90.0).abs() < 15.0 || sp.bbox.height() > sp.bbox.width() * 2.5;
    let low = sp.text.to_ascii_lowercase();
    in_margin && vertical && (low.contains("arxiv:") || low.starts_with('['))
}

fn is_variation_selector_char(ch: char) -> bool {
    matches!(ch as u32, 0xFE00..=0xFE0F | 0xE0100..=0xE01EF)
}

fn next_non_vs_index(chars: &[char], mut idx: usize) -> Option<usize> {
    while idx < chars.len() {
        if !is_variation_selector_char(chars[idx]) {
            return Some(idx);
        }
        idx += 1;
    }
    None
}

fn is_cjk_no_space_char(ch: char) -> bool {
    matches!(
        ch as u32,
        0x3040..=0x30FF | 0x31F0..=0x31FF | 0x3400..=0x4DBF | 0x4E00..=0x9FFF | 0xF900..=0xFAFF
    )
}

fn fold_char_for_match(ch: char) -> char {
    if ch.is_ascii_uppercase() {
        return ch.to_ascii_lowercase();
    }
    if is_protected_jis_compat(ch) {
        use unicode_normalization::UnicodeNormalization;
        if let Some(canon) = ch.nfc().next() {
            return canon;
        }
    }
    ch
}

fn normalize_ws_lower(s: &str) -> String {
    s.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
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

fn collect_figure_boxes(blocks: &[Block], out: &mut Vec<NormBox>) {
    for b in blocks {
        match b {
            Block::Figure {
                original_bbox: Some(bx),
                ..
            } => out.push(*bx),
            Block::Blockquote { blocks, .. } | Block::Callout { blocks, .. } => {
                collect_figure_boxes(blocks, out);
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use unspine_core::{
        AnchorTrust, OriginTier, PageRoute, PageTextHealth, PageTransform, PageVerifyState,
        TableCell, TableRenderMode, TableRow,
    };

    fn reconstruct_b(a: &[char], b: &[char], ops: &[DiffOp]) -> String {
        let mut out = String::new();
        for op in ops {
            match op {
                DiffOp::Equal { a: ar, b: br } => {
                    assert_eq!(&a[ar.clone()], &b[br.clone()]);
                    out.extend(&a[ar.clone()]);
                }
                DiffOp::Change { b: br, .. } => {
                    out.extend(&b[br.clone()]);
                }
            }
        }
        out
    }

    #[test]
    fn myers_diff_exact_roundtrip_ascii_and_cjk() {
        let pairs = [
            (
                "The 2O26 Q4 revenue was $1,24O.5O million (l2.5%).",
                "The 2026 Q4 revenue was $1,240.50 million (12.5%).",
            ),
            (
                "서울대학교 김철스 교수는 2026년 3월 결과를 발표했다.",
                "서울대학교 김철수 교수는 2026년 3월 결과를 발표했다.",
            ),
            (
                "We deploy PostgrsSQL and Kubemetes with Rust Axurn.",
                "We deploy PostgreSQL and Kubernetes with Rust Axum.",
            ),
            (
                "葛城市の手綴と鶴見町の統計を確認した。",
                "葛\u{E0100}城市の手続と\u{FA2D}見町の統計を確認した。",
            ),
        ];
        for (a_s, b_s) in pairs {
            let a: Vec<char> = a_s.chars().collect();
            let b: Vec<char> = b_s.chars().collect();
            let ops = myers_diff(&a, &b, 32).expect("myers diff");
            assert_eq!(reconstruct_b(&a, &b, &ops), b_s);
            let sim = compute_ops_similarity(&ops, a.len(), b.len());
            assert!(sim >= 0.85, "expected high sim for {a_s:?}, got {sim}");
        }
    }

    fn clean_digital_signals(lines: &[(&str, f32)], lang: LangTag) -> PageSignals {
        let mut spans = Vec::new();
        let mut all_text = Vec::new();
        for &(line, top) in lines {
            all_text.push(line);
            let words: Vec<&str> = line.split_whitespace().collect();
            let n = words.len().max(1) as f32;
            for (idx, w) in words.iter().enumerate() {
                let left = 0.08 + (idx as f32 / n) * 0.80;
                let right = (left + (0.76 / n)).min(0.95);
                spans.push(RawTextSpan {
                    text: (*w).to_string(),
                    bbox: NormBox::try_new(top, top + 0.025, left, right).unwrap(),
                    font_name: "NotoSans".into(),
                    size_pt: 11.0,
                    weight_est: 400,
                    is_italic: false,
                    is_mono: false,
                    angle_deg: 0.0,
                    tr_mode: 0,
                    fill_alpha: 1.0,
                    is_occluded: false,
                    trust: SpanTrust::Clean,
                });
            }
        }
        let sanitized = all_text.join("\n");
        let char_count = sanitized.chars().count();
        PageSignals {
            page_num: 1,
            transform: PageTransform {
                page_index: 0,
                source_pdf_page: 1,
                spread_half: None,
                width_pt: 595.0,
                height_pt: 842.0,
                rotation_deg: 0,
                deskew_deg: 0.0,
            },
            spans,
            sanitized_text: sanitized,
            text_health: PageTextHealth {
                verdict: Some(CmapVerdict::Clean),
                char_count,
                ..Default::default()
            },
            images: Vec::new(),
            vectors: Vec::new(),
            image_coverage_pct: 0.0,
            detected_lang: lang,
            writing_direction: WritingDirection::LtrHorizontal,
            likely_two_column: false,
            is_blank: false,
        }
    }

    fn vlm_draft_with_blocks(blocks: Vec<Block>) -> PageDraft {
        PageDraft {
            page_num: 1,
            revision: 1,
            route: PageRoute::VlmAnchored,
            anchor_trust: AnchorTrust::High,
            verify_state: PageVerifyState::Provisional,
            human_locked: false,
            writing_direction: WritingDirection::LtrHorizontal,
            printed_folio: None,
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

    #[test]
    fn surgical_fusion_repairs_digits_korean_hanja_and_tech_terms_preserving_structure() {
        let sig = clean_digital_signals(
            &[
                ("Quarterly Financial Report 2026", 0.12),
                (
                    "The 2026 Q4 revenue reached $1,240.50 million (12.5% YoY) on PostgreSQL and Kubernetes.",
                    0.20,
                ),
                (
                    "서울대학교 김철수 교수는 한글 처리 정확도를 98.4%까지 끌어올렸다고 발표했다.",
                    0.30,
                ),
                (
                    "葛\u{E0100}城市の手続と\u{FA2D}見町の最新統計を確認した。",
                    0.40,
                ),
            ],
            LangTag::Mixed,
        );

        let mut draft = vlm_draft_with_blocks(vec![
            Block::Heading {
                id: "h1".into(),
                level: 1,
                content: vec![Inline::Text {
                    text: "Quarterly Financial Report 2O26".into(),
                }],
                source_page: 1,
                origin: OriginTier::VlmPrimary,
            },
            Block::Paragraph {
                id: "p1".into(),
                content: vec![
                    Inline::Text {
                        text: "The 2O26 Q4 revenue reached ".into(),
                    },
                    Inline::Strong {
                        children: vec![Inline::Text {
                            text: "$1,24O.5O million (l2.5% YoY)".into(),
                        }],
                    },
                    Inline::Text {
                        text: " on PostgrsSQL and Kubemetes.".into(),
                    },
                ],
                source_page: 1,
                origin: OriginTier::VlmPrimary,
                human_locked: false,
            },
            Block::Paragraph {
                id: "p2".into(),
                content: vec![Inline::Text {
                    text: "서울대학교 김철스 교수는 한굴 처리 정확도를 98.4%까지 끌어올렸다고 발표했다."
                        .into(),
                }],
                source_page: 1,
                origin: OriginTier::VlmPrimary,
                human_locked: false,
            },
            Block::Table {
                id: "t1".into(),
                caption: None,
                headers: vec![],
                rows: vec![TableRow {
                    cells: vec![TableCell {
                        content: vec![Inline::Text {
                            text: "葛城市の手綴と鶴見町の最新統計を確認した。".into(),
                        }],
                        colspan: 1,
                        rowspan: 1,
                        is_header: false,
                    }],
                }],
                render_mode: TableRenderMode::NativeHtml,
                fallback_asset_id: None,
                original_bbox: None,
                source_page: 1,
            },
        ]);

        let outcome = fuse_vlm_draft_with_digital_spans(&mut draft, &sig);
        assert!(outcome.trust_gate.is_trusted_for_fusion());
        assert!(outcome.applied);
        assert!(!outcome.rejected_untrusted);
        assert!(outcome.char_edits >= 8, "edits={:?}", outcome.edits);

        assert_eq!(
            draft.blocks[0].plain_text(),
            "Quarterly Financial Report 2026"
        );
        assert_eq!(
            draft.blocks[1].plain_text(),
            "The 2026 Q4 revenue reached $1,240.50 million (12.5% YoY) on PostgreSQL and Kubernetes."
        );
        // Verify Strong inline markup survived intact!
        if let Block::Paragraph { content, .. } = &draft.blocks[1] {
            assert!(matches!(&content[1], Inline::Strong { .. }));
        } else {
            panic!("expected paragraph");
        }
        assert_eq!(
            draft.blocks[2].plain_text(),
            "서울대학교 김철수 교수는 한글 처리 정확도를 98.4%까지 끌어올렸다고 발표했다."
        );
        assert_eq!(
            draft.blocks[3].plain_text(),
            "葛\u{E0100}城市の手続と\u{FA2D}見町の最新統計を確認した。"
        );
    }

    #[test]
    fn fusion_rejects_hangul_and_cjk_mid_word_space_injection_while_keeping_real_fixes() {
        // Digital PDF text layer exhibits pdftotext kerning space splits (`기 울기를`, `온 도가`,
        // `국무 총리`, `비 공개`, `热 硫化`) while ALSO carrying genuine character fixes
        // (`기울기롤` -> `기울기를`, `2024` -> `2025`, `热硫化学焊接` -> `热硫化焊接`).
        let sig = clean_digital_signals(
            &[
                (
                    "시행규칙은 보행 경사로의 표준 기 울기를 1/12 이하로 규정하며 체감 온 도가 떨어진다.",
                    0.15,
                ),
                (
                    "신속한 해결을 위하여 국무 총리 소속 위원회는 2025년 기준 비 공개 정보에 해당하지 않는다.",
                    0.25,
                ),
                (
                    "抓好变形缝橡胶止水带接头热硫化焊接质量与穿墙套管柔性封堵即可消除渗漏。",
                    0.35,
                ),
                (
                    "变形缝橡胶止水带接头热 硫化焊接质量与穿墙套管柔性封堵。",
                    0.45,
                ),
            ],
            LangTag::Mixed,
        );

        let mut draft = vlm_draft_with_blocks(vec![
            Block::Paragraph {
                id: "ko_kerning_and_typo".into(),
                content: vec![Inline::Text {
                    text: "시행규칙은 보행 경사로의 표준 기울기롤 1/12 이하로 규정하며 체감 온도가 떨어진다."
                        .into(),
                }],
                source_page: 1,
                origin: OriginTier::VlmPrimary,
                human_locked: false,
            },
            Block::Paragraph {
                id: "ko_law_kerning_and_year".into(),
                content: vec![Inline::Text {
                    text: "신속한 해결을 위하여 국무총리 소속 위원회는 2024년 기준 비공개 정보에 해당하지 않는다."
                        .into(),
                }],
                source_page: 1,
                origin: OriginTier::VlmPrimary,
                human_locked: false,
            },
            Block::Paragraph {
                id: "zh_genuine_fix".into(),
                content: vec![Inline::Text {
                    text: "抓好变形缝橡胶止水带接头热硫化学焊接质量与穿墙套管柔性封堵即可消除渗漏。"
                        .into(),
                }],
                source_page: 1,
                origin: OriginTier::VlmPrimary,
                human_locked: false,
            },
            Block::Paragraph {
                id: "zh_kerning_reject".into(),
                content: vec![Inline::Text {
                    text: "变形缝橡胶止水带接头热硫化焊接质量与穿墙套管柔性封堵。".into(),
                }],
                source_page: 1,
                origin: OriginTier::VlmPrimary,
                human_locked: false,
            },
        ]);

        let outcome = fuse_vlm_draft_with_digital_spans(&mut draft, &sig);
        assert!(outcome.trust_gate.is_trusted_for_fusion());
        assert!(outcome.applied);

        // Mid-word kerning spaces (`기 울기를`, `온 도가`, `국무 총리`, `비 공개`, `热 硫化`) MUST be rejected,
        // while genuine character fixes (`기울기롤->기울기를`, `2024->2025`, `热硫化学焊接->热硫化焊接`) MUST succeed!
        assert_eq!(
            draft.blocks[0].plain_text(),
            "시행규칙은 보행 경사로의 표준 기울기를 1/12 이하로 규정하며 체감 온도가 떨어진다."
        );
        assert_eq!(
            draft.blocks[1].plain_text(),
            "신속한 해결을 위하여 국무총리 소속 위원회는 2025년 기준 비공개 정보에 해당하지 않는다."
        );
        assert_eq!(
            draft.blocks[2].plain_text(),
            "抓好变形缝橡胶止水带接头热硫化焊接质量与穿墙套管柔性封堵即可消除渗漏。"
        );
        assert_eq!(
            draft.blocks[3].plain_text(),
            "变形缝橡胶止水带接头热硫化焊接质量与穿墙套管柔性封堵。"
        );
    }
}
