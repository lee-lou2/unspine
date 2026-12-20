//! Tier 3 whole-book coherence audit.

use std::collections::BTreeSet;

use unspine_core::{
    Block, BookIr, DegradedPage, EpubCheckStatus, Inline, PageVerifySummary, TableRenderMode,
    TierCostBreakdown, VerifyReport,
};

use crate::tier0::{
    collect_all_block_text, collect_footnotes_in_block, find_dangling_placeholders,
};

/// Run deterministic Tier 3 cross-page and book-level coherence audits and produce an honest `VerifyReport`.
pub fn run_tier3_book_audit(
    job_id: &str,
    ir: &BookIr,
    page_summaries: &[PageVerifySummary],
    degraded: Vec<DegradedPage>,
    epub_tier_a_passed: bool,
    epubcheck_status: EpubCheckStatus,
    mut costs: TierCostBreakdown,
) -> VerifyReport {
    let mut caveats = Vec::new();
    let mut orphan_placeholders = 0usize;
    let mut referenced_assets = BTreeSet::new();
    let mut local_note_refs = BTreeSet::new();
    let mut external_note_refs = BTreeSet::new();
    let mut note_defs = BTreeSet::new();

    if let Some(cover) = ir.metadata.cover_asset_id.as_deref() {
        referenced_assets.insert(cover.to_string());
    }

    let mut prev_start_page = 0u32;
    let mut prev_title: Option<String> = None;

    for chapter in &ir.chapters {
        let title_trimmed = chapter.title.trim();
        if title_trimmed.is_empty() {
            caveats.push(format!("chapter '{}' has an empty title", chapter.id));
        } else if prev_title.as_deref() == Some(title_trimmed) {
            caveats.push(format!(
                "duplicate consecutive chapter title '{}' at '{}'",
                title_trimmed, chapter.id
            ));
        }
        prev_title = if title_trimmed.is_empty() {
            None
        } else {
            Some(title_trimmed.to_string())
        };

        if chapter.start_page < prev_start_page {
            caveats.push(format!(
                "non-monotonic chapter start_page at '{}': {} < {}",
                chapter.id, chapter.start_page, prev_start_page
            ));
        }
        prev_start_page = chapter.start_page;

        if chapter.blocks.is_empty() && chapter.footnotes.is_empty() {
            caveats.push(format!("chapter '{}' is empty", chapter.id));
        }

        let mut prev_heading_level: Option<u8> = None;
        for block in chapter.blocks.iter().chain(chapter.footnotes.iter()) {
            let mut text_parts = Vec::new();
            collect_all_block_text(block, &mut text_parts);
            for part in &text_parts {
                orphan_placeholders += find_dangling_placeholders(part).len();
            }

            collect_assets_in_block(block, &mut referenced_assets);
            collect_footnotes_in_block(
                block,
                &mut local_note_refs,
                &mut external_note_refs,
                &mut note_defs,
            );

            if let Block::Heading { level, .. } = block {
                if let Some(prev) = prev_heading_level
                    && *level > prev.saturating_add(1)
                {
                    caveats.push(format!(
                        "heading level jump H{prev} -> H{level} in chapter '{}'",
                        chapter.id
                    ));
                }
                prev_heading_level = Some(*level);
            }
        }
    }

    if orphan_placeholders > 0 {
        caveats.push(format!(
            "{orphan_placeholders} unrendered placeholder token(s) remain in book IR"
        ));
    }

    // Asset bijection & sanity checks.
    let declared_assets: BTreeSet<&str> = ir.assets.iter().map(|a| a.id.as_str()).collect();
    let orphan_assets = ir
        .assets
        .iter()
        .filter(|a| !referenced_assets.contains(a.id.as_str()))
        .count();
    if orphan_assets > 0 {
        caveats.push(format!(
            "{orphan_assets} orphan asset(s) declared but unreferenced"
        ));
    }

    let dangling_assets: Vec<&str> = referenced_assets
        .iter()
        .map(String::as_str)
        .filter(|id| !declared_assets.contains(*id))
        .collect();
    if !dangling_assets.is_empty() {
        caveats.push(format!(
            "{} dangling asset reference(s) missing from manifest: {:?}",
            dangling_assets.len(),
            dangling_assets
        ));
    }

    for asset in &ir.assets {
        let is_cover = ir.metadata.cover_asset_id.as_deref() == Some(asset.id.as_str());
        if asset.width_px == 0 || asset.height_px == 0 {
            caveats.push(format!(
                "asset '{}' has zero dimension ({}x{})",
                asset.id, asset.width_px, asset.height_px
            ));
        } else if !is_cover && asset.width_px < 16 && asset.height_px < 16 {
            caveats.push(format!(
                "asset '{}' is unusually tiny ({}x{} px); verify not a stray speck",
                asset.id, asset.width_px, asset.height_px
            ));
        }
    }

    // Cross-chapter footnote bijection.
    let dangling_notes: Vec<&String> = local_note_refs.difference(&note_defs).collect();
    let orphan_notes: Vec<&String> = note_defs.difference(&local_note_refs).collect();
    if !dangling_notes.is_empty() {
        caveats.push(format!(
            "{} dangling footnote reference(s) across book: {:?}",
            dangling_notes.len(),
            dangling_notes
        ));
    }
    if !orphan_notes.is_empty() {
        caveats.push(format!(
            "{} orphan footnote definition(s) across book: {:?}",
            orphan_notes.len(),
            orphan_notes
        ));
    }

    if !epub_tier_a_passed {
        caveats.push("built-in Tier A EPUB3 structural validation failed".into());
    }
    match &epubcheck_status {
        EpubCheckStatus::Passed => {}
        EpubCheckStatus::Failed { errors, warnings } => {
            caveats.push(format!(
                "EPUBCheck reported {errors} error(s) and {warnings} warning(s)"
            ));
        }
        EpubCheckStatus::SkippedNotInstalled => {
            caveats.push(
                "EPUBCheck skipped (not installed); only built-in Tier A validation ran".into(),
            );
        }
    }
    if !degraded.is_empty() {
        caveats.push(format!(
            "{} page(s) finished in a degraded/fallback state",
            degraded.len()
        ));
    }

    // Honest ground-truth basis labeling.
    let ground_truth_basis = infer_ground_truth_basis(page_summaries);
    if ground_truth_basis != "native_diff" {
        caveats.push(format!(
            "structure_proxy_score is a proxy (basis={ground_truth_basis}), not ground-truth character error rate"
        ));
    }

    let slot_ledger_failed = page_summaries.iter().any(|p| {
        p.checks
            .iter()
            .any(|c| c.name == "slot_accounting_bijection" && !c.passed)
    });
    let slot_ledger_ok = orphan_placeholders == 0
        && dangling_assets.is_empty()
        && dangling_notes.is_empty()
        && !slot_ledger_failed;

    // Composite proxy score.
    let base_mean = if page_summaries.is_empty() {
        0.0
    } else {
        page_summaries
            .iter()
            .map(|p| p.proxy_score.clamp(0.0, 100.0))
            .sum::<f32>()
            / page_summaries.len() as f32
    };
    let mut score = base_mean;
    score -= (orphan_placeholders.min(5) as f32) * 8.0;
    score -= (orphan_assets.min(5) as f32) * 1.5;
    score -= (dangling_assets.len().min(5) as f32) * 6.0;
    score -= (dangling_notes.len().min(5) as f32) * 4.0;
    score -= (degraded.len().min(10) as f32) * 2.0;
    if !epub_tier_a_passed {
        score = score.min(60.0);
    }
    if orphan_placeholders > 0 {
        score = score.min(60.0);
    }
    if matches!(epubcheck_status, EpubCheckStatus::Failed { errors, .. } if errors > 0) {
        score = score.min(65.0);
    }
    score = score.clamp(0.0, 100.0);

    let sub_sum = costs.planning_usd
        + costs.transcription_usd
        + costs.verification_usd
        + costs.escalation_usd;
    if costs.total_usd == 0.0 && sub_sum > 0.0 {
        costs.total_usd = sub_sum;
    }

    let aged_scan_low_contrast_pages: Vec<u32> = page_summaries
        .iter()
        .filter(|p| p.aged_scan_low_contrast)
        .map(|p| p.page_num)
        .collect();
    let tc_sc_mixed_warning_pages: Vec<u32> = page_summaries
        .iter()
        .filter(|p| p.tc_sc_mixed_warning)
        .map(|p| p.page_num)
        .collect();
    let repetition_loop_fallback_pages: Vec<u32> = page_summaries
        .iter()
        .filter(|p| p.repetition_loop_fallback)
        .map(|p| p.page_num)
        .collect();
    let low_text_coverage_pages: Vec<u32> = page_summaries
        .iter()
        .filter(|p| p.low_text_coverage)
        .map(|p| p.page_num)
        .collect();
    let mid_word_splice_warning_pages: Vec<u32> = page_summaries
        .iter()
        .filter(|p| p.mid_word_splice_warning)
        .map(|p| p.page_num)
        .collect();

    VerifyReport {
        schema_version: 1,
        job_id: job_id.to_string(),
        is_proxy_score: true,
        structure_proxy_score: score,
        ground_truth_basis,
        pages: page_summaries.to_vec(),
        slot_ledger_ok,
        orphan_placeholders,
        orphan_assets,
        epub_tier_a_passed,
        epubcheck_status,
        degraded_pages: degraded,
        degraded_raster_pages: Vec::new(),
        intentional_raster_pages: Vec::new(),
        blank_skipped_pages: Vec::new(),
        text_layer_fallback_pages: Vec::new(),
        cost_by_tier_usd: costs,
        fusion_pages_applied: 0,
        fusion_pages_rejected_untrusted: 0,
        fusion_char_edits: 0,
        cascade_dpi300_retries: 0,
        cascade_spark_escalations: 0,
        cascade_wonder_escalations: 0,
        cascade_accepted: 0,
        aged_scan_low_contrast_pages,
        tc_sc_mixed_warning_pages,
        repetition_loop_fallback_pages,
        low_text_coverage_pages,
        mid_word_splice_warning_pages,
        caveats,
    }
}

fn infer_ground_truth_basis(pages: &[PageVerifySummary]) -> String {
    if pages.is_empty() {
        return "no_pages".into();
    }
    let has_native = pages
        .iter()
        .any(|p| p.char_check_basis.starts_with("native"));
    let has_canary = pages.iter().any(|p| p.char_check_basis.contains("canary"));
    let has_scan = pages
        .iter()
        .any(|p| p.char_check_basis.contains("scan") || p.char_check_basis == "none");

    match (has_native, has_canary, has_scan) {
        (true, false, false) => "native_diff".into(),
        (false, true, _) => "canary_sample".into(),
        (true, _, true) | (true, true, _) => "mixed_native_and_scan".into(),
        (false, false, true) => "scan_unverified".into(),
        (false, false, false) => "proxy_only".into(),
    }
}

fn collect_assets_in_block(block: &Block, out: &mut BTreeSet<String>) {
    match block {
        Block::Figure {
            asset_id, caption, ..
        } => {
            out.insert(asset_id.clone());
            if let Some(cap) = caption {
                for inl in cap {
                    collect_assets_in_inline(inl, out);
                }
            }
        }
        Block::Table {
            caption,
            headers,
            rows,
            render_mode,
            fallback_asset_id,
            ..
        } => {
            if *render_mode == TableRenderMode::ImageWithAccessibleFallback
                && let Some(id) = fallback_asset_id
            {
                out.insert(id.clone());
            }
            if let Some(cap) = caption {
                for inl in cap {
                    collect_assets_in_inline(inl, out);
                }
            }
            for row in headers.iter().chain(rows.iter()) {
                for cell in &row.cells {
                    for inl in &cell.content {
                        collect_assets_in_inline(inl, out);
                    }
                }
            }
        }
        Block::Equation {
            fallback_asset_id, ..
        } => {
            if let Some(id) = fallback_asset_id {
                out.insert(id.clone());
            }
        }
        Block::Heading { content, .. }
        | Block::Paragraph { content, .. }
        | Block::FootnoteDef { content, .. } => {
            for inl in content {
                collect_assets_in_inline(inl, out);
            }
        }
        Block::List { items, .. } => {
            for item in items {
                for inl in item {
                    collect_assets_in_inline(inl, out);
                }
            }
        }
        Block::Blockquote { blocks, .. } | Block::Callout { blocks, .. } => {
            for b in blocks {
                collect_assets_in_block(b, out);
            }
        }
        Block::CodeBlock { .. } | Block::ThematicBreak { .. } | Block::PageBreak { .. } => {}
    }
}

fn collect_assets_in_inline(inl: &Inline, out: &mut BTreeSet<String>) {
    match inl {
        Inline::InlineFigure { asset_id, .. } => {
            out.insert(asset_id.clone());
        }
        Inline::InlineMath {
            fallback_asset_id: Some(id),
            ..
        } => {
            out.insert(id.clone());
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
            for c in children {
                collect_assets_in_inline(c, out);
            }
        }
        _ => {}
    }
}
