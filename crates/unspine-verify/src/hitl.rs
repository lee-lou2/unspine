//! Tier 2 ordered auto-repair & Park-and-Release HITL review queue state machine.

use unspine_core::{
    AppError, Block, DegradedReason, FigurePlacement, HitlMode, Inline, NormBox, OriginTier,
    PageDraft, PageVerifyState, RegionBox, ReviewAction, ReviewActionKind, ReviewItem, ReviewKind,
    ReviewPhase, ReviewSeverity, ReviewStatus, SlotDisposition, SlotLedgerEntry, SpreadHalf,
    VerifyCheck,
};

use crate::tier0::{draft_plain_text, truncate_chars};
use crate::tier1::is_tier1_routing_only_check;

/// Build a severity-sorted (`Critical` > `Warn` > `Info`) list of HITL review items from checks.
pub fn build_review_items(
    job_id: &str,
    draft: &PageDraft,
    checks: &[VerifyCheck],
    regions: &[RegionBox],
    hitl_mode: HitlMode,
) -> Vec<ReviewItem> {
    build_review_items_for_spread(job_id, draft, checks, regions, hitl_mode, None)
}

/// Build HITL review items with an optional 2-up `SpreadHalf` tag (`_L` / `_R`) so left and right
/// halves split from the same physical PDF page never collide on `rev_pXXXX_...` keys in `BTreeMap`.
pub fn build_review_items_for_spread(
    job_id: &str,
    draft: &PageDraft,
    checks: &[VerifyCheck],
    regions: &[RegionBox],
    hitl_mode: HitlMode,
    spread_half: Option<SpreadHalf>,
) -> Vec<ReviewItem> {
    let mut items = Vec::new();
    let mut next_idx = 1usize;
    let half_suffix = match spread_half {
        Some(SpreadHalf::Left) => "_L",
        Some(SpreadHalf::Right) => "_R",
        None => "",
    };

    let mut push_item = |spec: ReviewSpec| {
        if !passes_hitl_mode(spec.severity, hitl_mode) {
            return;
        }
        let region_box = spec
            .region_id
            .as_deref()
            .and_then(|rid| regions.iter().find(|r| r.id == rid));
        let bbox = spec.bbox.or_else(|| region_box.map(|r| r.snapped_bbox));
        let context_bbox = bbox.map(expand_context_bbox);

        // Critical items NEVER permit AutoApproveRest.
        let mut allowed_actions = spec.allowed_actions;
        if spec.severity == ReviewSeverity::Critical {
            allowed_actions.retain(|a| *a != ReviewActionKind::AutoApproveRest);
        }

        let review_id = format!(
            "rev_p{:04}{half_suffix}_{:02}_{}",
            draft.page_num,
            next_idx,
            kind_slug(spec.kind)
        );
        next_idx += 1;

        let proposed_text = spec.proposed_text.or_else(|| {
            if matches!(spec.kind, ReviewKind::FigureCrop) {
                None
            } else {
                let text = draft_plain_text(draft);
                let trimmed = text.trim();
                if trimmed.is_empty() {
                    None
                } else {
                    Some(truncate_chars(trimmed, 2400))
                }
            }
        });

        let mut tier_evidence = Vec::with_capacity(1 + spec.extra_evidence.len());
        tier_evidence.push(spec.evidence);
        tier_evidence.extend(spec.extra_evidence);

        items.push(ReviewItem {
            review_id,
            job_id: job_id.to_string(),
            phase: ReviewPhase::Page,
            page_num: draft.page_num,
            affected_pages: vec![draft.page_num],
            region_id: spec.region_id,
            expected_revision: draft.revision,
            kind: spec.kind,
            severity: spec.severity,
            auto_rule_key: spec.auto_rule_key,
            confidence: spec.confidence,
            reason_short: spec.reason_short,
            bbox,
            context_bbox,
            proposed_text,
            diff_before: None,
            diff_after: None,
            recommended_action: spec.recommended_action,
            allowed_actions,
            tier_evidence,
            status: ReviewStatus::Pending,
        });
    };

    if matches!(draft.degraded, Some(DegradedReason::VlmLengthExhausted)) {
        push_item(ReviewSpec {
            region_id: None,
            kind: ReviewKind::LengthExhausted,
            severity: ReviewSeverity::Critical,
            auto_rule_key: "length_exhausted:page".into(),
            confidence: None,
            reason_short: "VLM hit max_tokens before finishing this page".into(),
            bbox: None,
            proposed_text: None,
            recommended_action: ReviewActionKind::KeepAsImage,
            allowed_actions: vec![
                ReviewActionKind::KeepAsImage,
                ReviewActionKind::EditText,
                ReviewActionKind::SkipRegion,
            ],
            evidence: VerifyCheck {
                name: "vlm_length_exhausted".into(),
                tier: 2,
                passed: false,
                score: Some(0.0),
                threshold: Some(1.0),
                detail: "finish_reason=length exhausted recovery ladder".into(),
            },
            extra_evidence: Vec::new(),
        });
    } else if matches!(draft.degraded, Some(DegradedReason::VlmRepetitionLoop)) {
        push_item(ReviewSpec {
            region_id: None,
            kind: ReviewKind::RepetitionLoop,
            severity: ReviewSeverity::Critical,
            auto_rule_key: "repetition_loop_fallback:page".into(),
            confidence: None,
            reason_short: "VLM hit repetition loop before finishing this page".into(),
            bbox: None,
            proposed_text: None,
            recommended_action: ReviewActionKind::KeepAsImage,
            allowed_actions: vec![
                ReviewActionKind::KeepAsImage,
                ReviewActionKind::EditText,
                ReviewActionKind::SkipRegion,
            ],
            evidence: VerifyCheck {
                name: "repetition_loop_fallback".into(),
                tier: 2,
                passed: false,
                score: Some(0.0),
                threshold: Some(1.0),
                detail: "repetition_loop triggered recovery fallback".into(),
            },
            extra_evidence: Vec::new(),
        });
    }

    let mut tier1_candidates: Vec<ReviewSpec> = Vec::new();
    let mut tier1_routing_failures: Vec<VerifyCheck> = Vec::new();
    let mut complex_advisory_check: Option<VerifyCheck> = None;

    for check in checks {
        if check.tier == 1 {
            if is_tier1_routing_only_check(&check.name) {
                if !check.passed {
                    tier1_routing_failures.push(check.clone());
                }
                if hitl_mode == HitlMode::AlwaysReviewComplex
                    && check.name == "overall_fidelity"
                    && check.score.is_some_and(|s| s < 0.875)
                {
                    complex_advisory_check = Some(check.clone());
                }
                continue;
            }
            if !check.passed {
                let spec = check_to_review_spec(check);
                if passes_hitl_mode(spec.severity, hitl_mode) {
                    tier1_candidates.push(spec);
                }
            }
            continue;
        }

        if !check.passed {
            push_item(check_to_review_spec(check));
        }
    }

    // Consolidate all Tier 1 failures on this page into at most 1 highest-severity card
    // (preserving all failing Tier 1 checks + routing signals in `tier_evidence`).
    if !tier1_candidates.is_empty() {
        tier1_candidates.sort_by(|a, b| {
            b.severity
                .cmp(&a.severity)
                .then_with(|| {
                    a.confidence
                        .unwrap_or(0.0)
                        .total_cmp(&b.confidence.unwrap_or(0.0))
                })
                .then_with(|| {
                    tier1_check_priority(&a.evidence.name)
                        .cmp(&tier1_check_priority(&b.evidence.name))
                })
                .then_with(|| a.evidence.name.cmp(&b.evidence.name))
        });

        let mut primary = tier1_candidates.remove(0);
        if !tier1_candidates.is_empty() {
            let sub_notes: Vec<String> = tier1_candidates
                .iter()
                .map(|s| format_subcheck_tag(&s.evidence))
                .collect();
            primary.reason_short = format!(
                "{} (also flagged: {})",
                primary.reason_short,
                sub_notes.join(", ")
            );
            for other in tier1_candidates {
                primary.extra_evidence.push(other.evidence);
            }
        }
        primary.extra_evidence.extend(tier1_routing_failures);
        push_item(primary);
    } else if let Some(adv_check) = complex_advisory_check {
        let extra: Vec<VerifyCheck> = tier1_routing_failures
            .into_iter()
            .filter(|c| c.name != adv_check.name)
            .collect();
        push_item(ReviewSpec {
            region_id: None,
            kind: classify_reason_kind(&adv_check.detail),
            severity: ReviewSeverity::Info,
            auto_rule_key: "complex_page:advisory".into(),
            confidence: adv_check.score,
            reason_short: format!("Complex page flagged for glance ({})", adv_check.detail),
            bbox: None,
            proposed_text: None,
            recommended_action: ReviewActionKind::Approve,
            allowed_actions: vec![
                ReviewActionKind::Approve,
                ReviewActionKind::EditText,
                ReviewActionKind::KeepAsImage,
                ReviewActionKind::AutoApproveRest,
            ],
            evidence: adv_check,
            extra_evidence: extra,
        });
    }

    // Sort highest severity first (Critical > Warn > Info), then deterministic page/id order.
    items.sort_by(|a, b| {
        b.severity
            .cmp(&a.severity)
            .then_with(|| a.page_num.cmp(&b.page_num))
            .then_with(|| a.review_id.cmp(&b.review_id))
    });
    items
}

fn passes_hitl_mode(severity: ReviewSeverity, hitl_mode: HitlMode) -> bool {
    match hitl_mode {
        HitlMode::Auto => severity == ReviewSeverity::Critical,
        HitlMode::AskOnUncertain | HitlMode::ReviewLater => severity != ReviewSeverity::Info,
        HitlMode::AlwaysReviewComplex => true,
    }
}

fn tier1_check_priority(name: &str) -> u8 {
    if name == "transcription_complete" {
        0
    } else if name == "reading_order_correct" {
        1
    } else if name == "any_unboxed_visual" {
        2
    } else if name.starts_with("crop_clips_content:") {
        3
    } else if name.starts_with("crop_includes_body_or_caption:") {
        4
    } else if name == "header_footer_leaked" {
        5
    } else if name.starts_with("crop_is_decorative:") {
        6
    } else {
        7
    }
}

fn format_subcheck_tag(check: &VerifyCheck) -> String {
    match check.score {
        Some(s) => format!("{}={s:.2}", check.name),
        None => check.name.clone(),
    }
}

/// Validate that `action` may be applied to `item` at `current_revision`.
pub fn validate_resolution(
    item: &ReviewItem,
    action: &ReviewAction,
    current_revision: u64,
) -> Result<(), AppError> {
    if current_revision != item.expected_revision {
        return Err(AppError::StaleRevision {
            expected: item.expected_revision,
            actual: current_revision,
        });
    }

    match action {
        ReviewAction::AutoApproveRest { auto_rule_key, .. } => {
            if item.severity == ReviewSeverity::Critical {
                return Err(AppError::CriticalCannotAutoApprove {
                    review_id: item.review_id.clone(),
                });
            }
            if !auto_rule_key.trim().is_empty() && auto_rule_key != &item.auto_rule_key {
                return Err(AppError::Other(format!(
                    "auto_rule_key mismatch: action='{auto_rule_key}', item='{}'",
                    item.auto_rule_key
                )));
            }
        }
        ReviewAction::CropOverride { bbox, .. } => {
            NormBox::try_new(bbox.top, bbox.bottom, bbox.left, bbox.right)?;
        }
        ReviewAction::KeepAsImage { bbox: Some(b), .. } => {
            NormBox::try_new(b.top, b.bottom, b.left, b.right)?;
        }
        _ => {}
    }

    Ok(())
}

/// Guard for automated Tier 2/3 passes: never overwrite human-edited or human-locked drafts.
pub fn ensure_not_human_locked(draft: &PageDraft, region_id: &str) -> Result<(), AppError> {
    if draft.human_locked {
        return Err(AppError::HumanLocked {
            region_id: region_id.to_string(),
        });
    }
    if let Some(Block::Paragraph {
        human_locked: true, ..
    }) = draft.blocks.iter().find(|b| b.id() == region_id)
    {
        return Err(AppError::HumanLocked {
            region_id: region_id.to_string(),
        });
    }
    Ok(())
}

/// Automated Tier 2/3 patch helper enforcing both monotonic CAS and `human_locked` protection.
pub fn apply_automated_patch(
    draft: &mut PageDraft,
    expected_revision: u64,
    region_id: &str,
    new_text: String,
) -> Result<(), AppError> {
    if draft.revision != expected_revision {
        return Err(AppError::StaleRevision {
            expected: expected_revision,
            actual: draft.revision,
        });
    }
    ensure_not_human_locked(draft, region_id)?;

    if let Some(block) = draft.blocks.iter_mut().find(|b| b.id() == region_id) {
        match block {
            Block::Paragraph {
                content, origin, ..
            } => {
                *content = vec![Inline::Text { text: new_text }];
                *origin = OriginTier::VlmRepaired;
            }
            Block::Heading {
                content, origin, ..
            } => {
                *content = vec![Inline::Text { text: new_text }];
                *origin = OriginTier::VlmRepaired;
            }
            Block::FootnoteDef { content, .. } => {
                *content = vec![Inline::Text { text: new_text }];
            }
            _ => {
                return Err(AppError::Other(format!(
                    "region {region_id} does not support automated text patch"
                )));
            }
        }
        draft.verify_state = PageVerifyState::Repaired;
        draft.revision += 1;
        Ok(())
    } else {
        Err(AppError::Other(format!("region {region_id} not found")))
    }
}

/// Validate and apply a HITL `ReviewAction` directly to `draft`.
pub fn apply_review_action_to_draft(
    draft: &mut PageDraft,
    item: &ReviewItem,
    action: &ReviewAction,
) -> Result<(), AppError> {
    validate_resolution(item, action, draft.revision)?;

    match action {
        ReviewAction::Approve => {
            draft.verify_state = PageVerifyState::Reviewed;
            draft.human_locked = true;
            draft.revision += 1;
        }
        ReviewAction::EditText { content, .. } => {
            apply_edit_text(draft, item.region_id.as_deref(), content.clone());
            draft.verify_state = PageVerifyState::Reviewed;
            draft.human_locked = true;
            draft.revision += 1;
        }
        ReviewAction::SkipRegion { reason } => {
            if let Some(rid) = item.region_id.as_deref() {
                draft.blocks.retain(|b| {
                    b.id() != rid && !matches!(b, Block::Figure { slot_id, .. } if slot_id == rid)
                });
                if let Some(slot) = draft
                    .slot_accounting
                    .iter_mut()
                    .find(|s| s.slot_id == rid || s.region_id == rid)
                {
                    slot.disposition = SlotDisposition::Discarded(reason.clone());
                    slot.verified_by = "user_hitl".into();
                } else {
                    draft.slot_accounting.push(SlotLedgerEntry {
                        slot_id: rid.to_string(),
                        region_id: rid.to_string(),
                        disposition: SlotDisposition::Discarded(reason.clone()),
                        verified_by: "user_hitl".into(),
                    });
                }
            }
            draft.verify_state = PageVerifyState::Reviewed;
            draft.human_locked = true;
            draft.revision += 1;
        }
        ReviewAction::KeepAsImage {
            bbox,
            caption_text,
            alt_text,
        } => {
            let slot_id = item
                .region_id
                .clone()
                .unwrap_or_else(|| format!("p{:04}_hitl_img", draft.page_num));
            let resolved_bbox = bbox.or(item.bbox);
            let asset_id = format!("asset_{slot_id}");
            let caption = caption_text
                .as_ref()
                .filter(|s| !s.trim().is_empty())
                .map(|t| vec![Inline::Text { text: t.clone() }]);
            let fig = Block::Figure {
                id: format!("blk_{slot_id}"),
                slot_id: slot_id.clone(),
                asset_id,
                alt: alt_text
                    .clone()
                    .unwrap_or_else(|| format!("Page {} preserved image", draft.page_num)),
                caption,
                placement: FigurePlacement::Block,
                original_bbox: resolved_bbox,
                source_page: draft.page_num,
            };

            if let Some(pos) = draft.blocks.iter().position(|b| {
                b.id() == slot_id || matches!(b, Block::Figure { slot_id: s, .. } if s == &slot_id)
            }) {
                draft.blocks[pos] = fig;
            } else {
                draft.blocks.push(fig);
            }

            if let Some(slot) = draft
                .slot_accounting
                .iter_mut()
                .find(|s| s.slot_id == slot_id || s.region_id == slot_id)
            {
                slot.disposition = SlotDisposition::Placed;
                slot.verified_by = "user_hitl".into();
            } else {
                draft.slot_accounting.push(SlotLedgerEntry {
                    slot_id: slot_id.clone(),
                    region_id: slot_id,
                    disposition: SlotDisposition::Placed,
                    verified_by: "user_hitl".into(),
                });
            }

            draft.verify_state = PageVerifyState::Reviewed;
            draft.human_locked = true;
            draft.revision += 1;
        }
        ReviewAction::MarkChapterStart { title, level } => {
            draft.is_chapter_break = true;
            let clamped = (*level).clamp(1, 6);
            if let Some(Block::Heading {
                content,
                level: lv,
                origin,
                ..
            }) = draft.blocks.first_mut()
            {
                *content = vec![Inline::Text {
                    text: title.clone(),
                }];
                *lv = clamped;
                *origin = OriginTier::HumanEdited;
            } else {
                draft.blocks.insert(
                    0,
                    Block::Heading {
                        id: format!("p{:04}_ch_heading", draft.page_num),
                        level: clamped,
                        content: vec![Inline::Text {
                            text: title.clone(),
                        }],
                        source_page: draft.page_num,
                        origin: OriginTier::HumanEdited,
                    },
                );
            }
            draft.verify_state = PageVerifyState::Reviewed;
            draft.human_locked = true;
            draft.revision += 1;
        }
        ReviewAction::CropOverride { bbox, .. } => {
            let clean = NormBox::try_new(bbox.top, bbox.bottom, bbox.left, bbox.right)?;
            if let Some(rid) = item.region_id.as_deref() {
                for block in &mut draft.blocks {
                    if let Block::Figure {
                        slot_id,
                        id,
                        original_bbox,
                        ..
                    } = block
                        && (slot_id == rid || id == rid)
                    {
                        *original_bbox = Some(clean);
                    }
                }
                if let Some(slot) = draft
                    .slot_accounting
                    .iter_mut()
                    .find(|s| s.slot_id == rid || s.region_id == rid)
                {
                    slot.verified_by = "user_hitl".into();
                }
            }
            draft.verify_state = PageVerifyState::Reviewed;
            draft.human_locked = true;
            draft.revision += 1;
        }
        ReviewAction::AutoApproveRest {
            min_fidelity_floor, ..
        } => {
            let rid = item.region_id.as_deref().unwrap_or("page");
            ensure_not_human_locked(draft, rid)?;
            if let Some(floor) = min_fidelity_floor
                && item.confidence.is_some_and(|c| c < *floor)
            {
                return Err(AppError::Other(format!(
                    "review {} confidence below auto_approve_rest floor ({floor:.2})",
                    item.review_id
                )));
            }
            draft.verify_state = PageVerifyState::Reviewed;
            draft.revision += 1;
        }
    }

    Ok(())
}

fn apply_edit_text(draft: &mut PageDraft, region_id: Option<&str>, content_text: String) {
    if let Some(rid) = region_id
        && let Some(block) = draft.blocks.iter_mut().find(|b| b.id() == rid)
    {
        match block {
            Block::Paragraph {
                content,
                origin,
                human_locked,
                ..
            } => {
                *content = vec![Inline::Text { text: content_text }];
                *origin = OriginTier::HumanEdited;
                *human_locked = true;
                return;
            }
            Block::Heading {
                content, origin, ..
            } => {
                *content = vec![Inline::Text { text: content_text }];
                *origin = OriginTier::HumanEdited;
                return;
            }
            Block::FootnoteDef { content, .. } => {
                *content = vec![Inline::Text { text: content_text }];
                return;
            }
            _ => {}
        }
    }

    if region_id.is_none() {
        let single_para_idx = {
            let mut it = draft
                .blocks
                .iter()
                .enumerate()
                .filter(|(_, b)| matches!(b, Block::Paragraph { .. }));
            match (it.next(), it.next()) {
                (Some((idx, _)), None) => Some(idx),
                _ => None,
            }
        };
        if let Some(idx) = single_para_idx
            && let Some(Block::Paragraph {
                content,
                origin,
                human_locked,
                ..
            }) = draft.blocks.get_mut(idx)
        {
            *content = vec![Inline::Text { text: content_text }];
            *origin = OriginTier::HumanEdited;
            *human_locked = true;
            return;
        }
    }

    let id = region_id
        .map(ToOwned::to_owned)
        .unwrap_or_else(|| format!("p{:04}_hitl_edit", draft.page_num));
    draft.blocks.push(Block::Paragraph {
        id,
        content: vec![Inline::Text { text: content_text }],
        source_page: draft.page_num,
        origin: OriginTier::HumanEdited,
        human_locked: true,
    });
}

struct ReviewSpec {
    region_id: Option<String>,
    kind: ReviewKind,
    severity: ReviewSeverity,
    auto_rule_key: String,
    confidence: Option<f32>,
    reason_short: String,
    bbox: Option<NormBox>,
    proposed_text: Option<String>,
    recommended_action: ReviewActionKind,
    allowed_actions: Vec<ReviewActionKind>,
    evidence: VerifyCheck,
    extra_evidence: Vec<VerifyCheck>,
}

fn check_to_review_spec(check: &VerifyCheck) -> ReviewSpec {
    let score = check.score;
    let name = check.name.as_str();

    if let Some(slot) = name.strip_prefix("crop_clips_content:") {
        return ReviewSpec {
            region_id: Some(slot.to_string()),
            kind: ReviewKind::FigureCrop,
            severity: ReviewSeverity::Warn,
            auto_rule_key: "figure_crop:clip_edge_warn".into(),
            confidence: score,
            reason_short: format!("Figure '{slot}' crop may clip axis or edge content"),
            bbox: None,
            proposed_text: None,
            recommended_action: ReviewActionKind::CropOverride,
            allowed_actions: vec![
                ReviewActionKind::CropOverride,
                ReviewActionKind::KeepAsImage,
                ReviewActionKind::Approve,
                ReviewActionKind::SkipRegion,
                ReviewActionKind::AutoApproveRest,
            ],
            evidence: check.clone(),
            extra_evidence: Vec::new(),
        };
    }
    if let Some(slot) = name.strip_prefix("crop_is_decorative:") {
        return ReviewSpec {
            region_id: Some(slot.to_string()),
            kind: ReviewKind::FigureCrop,
            severity: ReviewSeverity::Info,
            auto_rule_key: "figure_crop:decorative_hint".into(),
            confidence: score,
            reason_short: format!("Region '{slot}' may be a decorative ornament"),
            bbox: None,
            proposed_text: None,
            recommended_action: ReviewActionKind::SkipRegion,
            allowed_actions: vec![
                ReviewActionKind::SkipRegion,
                ReviewActionKind::KeepAsImage,
                ReviewActionKind::Approve,
                ReviewActionKind::AutoApproveRest,
            ],
            evidence: check.clone(),
            extra_evidence: Vec::new(),
        };
    }
    if let Some(slot) = name.strip_prefix("crop_includes_body_or_caption:") {
        return ReviewSpec {
            region_id: Some(slot.to_string()),
            kind: ReviewKind::FigureCrop,
            severity: ReviewSeverity::Warn,
            auto_rule_key: "figure_crop:caption_leak_warn".into(),
            confidence: score,
            reason_short: format!("Figure '{slot}' crop may include prose or caption text"),
            bbox: None,
            proposed_text: None,
            recommended_action: ReviewActionKind::CropOverride,
            allowed_actions: vec![
                ReviewActionKind::CropOverride,
                ReviewActionKind::KeepAsImage,
                ReviewActionKind::Approve,
                ReviewActionKind::AutoApproveRest,
            ],
            evidence: check.clone(),
            extra_evidence: Vec::new(),
        };
    }

    match name {
        "non_empty_content" => ReviewSpec {
            region_id: None,
            kind: ReviewKind::LengthExhausted,
            severity: ReviewSeverity::Critical,
            auto_rule_key: "non_empty:empty_page".into(),
            confidence: score,
            reason_short: "Non-blank page emitted empty content without RasterFallback".into(),
            bbox: None,
            proposed_text: None,
            recommended_action: ReviewActionKind::KeepAsImage,
            allowed_actions: vec![
                ReviewActionKind::KeepAsImage,
                ReviewActionKind::EditText,
                ReviewActionKind::SkipRegion,
            ],
            evidence: check.clone(),
            extra_evidence: Vec::new(),
        },
        "slot_accounting_bijection" => {
            let dropped_elements_only = check.detail.contains("unverified_dropped_elements=")
                && !check.detail.contains("missing_slots=")
                && !check.detail.contains("dangling_placeholders=")
                && !check.detail.contains("unverified_discards=")
                && !check.detail.contains("orphan_figure_blocks=");
            if dropped_elements_only {
                ReviewSpec {
                    region_id: None,
                    kind: ReviewKind::Tier0Mismatch,
                    severity: ReviewSeverity::Critical,
                    auto_rule_key: "tier0:unverified_drop".into(),
                    confidence: score,
                    reason_short: format!(
                        "Dropped header/footer may contain substantive text: {}",
                        truncate_chars(&check.detail, 90)
                    ),
                    bbox: None,
                    proposed_text: None,
                    recommended_action: ReviewActionKind::EditText,
                    allowed_actions: vec![
                        ReviewActionKind::EditText,
                        ReviewActionKind::Approve,
                        ReviewActionKind::KeepAsImage,
                    ],
                    evidence: check.clone(),
                    extra_evidence: Vec::new(),
                }
            } else {
                ReviewSpec {
                    region_id: None,
                    kind: ReviewKind::Tier0Mismatch,
                    severity: ReviewSeverity::Critical,
                    auto_rule_key: "tier0:slot_violation".into(),
                    confidence: score,
                    reason_short: format!(
                        "Figure/table slot invariant failed: {}",
                        truncate_chars(&check.detail, 90)
                    ),
                    bbox: None,
                    proposed_text: None,
                    recommended_action: ReviewActionKind::CropOverride,
                    allowed_actions: vec![
                        ReviewActionKind::CropOverride,
                        ReviewActionKind::KeepAsImage,
                        ReviewActionKind::SkipRegion,
                        ReviewActionKind::Approve,
                    ],
                    evidence: check.clone(),
                    extra_evidence: Vec::new(),
                }
            }
        }
        "unicode_nfc_and_mojibake" => ReviewSpec {
            region_id: None,
            kind: ReviewKind::Tier0Mismatch,
            severity: ReviewSeverity::Critical,
            auto_rule_key: "tier0:encoding_corrupt".into(),
            confidence: score,
            reason_short: format!("Unicode/mojibake guard failed: {}", check.detail),
            bbox: None,
            proposed_text: None,
            recommended_action: ReviewActionKind::EditText,
            allowed_actions: vec![
                ReviewActionKind::EditText,
                ReviewActionKind::KeepAsImage,
                ReviewActionKind::Approve,
            ],
            evidence: check.clone(),
            extra_evidence: Vec::new(),
        },
        "crit_tok_f1" => ReviewSpec {
            region_id: None,
            kind: ReviewKind::Tier0Mismatch,
            severity: if score.is_some_and(|s| s < 0.90) {
                ReviewSeverity::Critical
            } else {
                ReviewSeverity::Warn
            },
            auto_rule_key: "tier0:crit_tok_mismatch".into(),
            confidence: score,
            reason_short: format!(
                "Critical digit/entity mismatch: {}",
                truncate_chars(&check.detail, 90)
            ),
            bbox: None,
            proposed_text: None,
            recommended_action: ReviewActionKind::EditText,
            allowed_actions: vec![
                ReviewActionKind::EditText,
                ReviewActionKind::Approve,
                ReviewActionKind::KeepAsImage,
                ReviewActionKind::AutoApproveRest,
            ],
            evidence: check.clone(),
            extra_evidence: Vec::new(),
        },
        "tc_sc_drift" | "script_preservation" => ReviewSpec {
            region_id: None,
            kind: ReviewKind::LowConfCjk,
            severity: if score.is_some_and(|s| s < 0.70) {
                ReviewSeverity::Critical
            } else {
                ReviewSeverity::Warn
            },
            auto_rule_key: format!("cjk:{name}"),
            confidence: score,
            reason_short: format!(
                "Script drift suspected: {}",
                truncate_chars(&check.detail, 90)
            ),
            bbox: None,
            proposed_text: None,
            recommended_action: ReviewActionKind::EditText,
            allowed_actions: vec![
                ReviewActionKind::EditText,
                ReviewActionKind::KeepAsImage,
                ReviewActionKind::Approve,
                ReviewActionKind::AutoApproveRest,
            ],
            evidence: check.clone(),
            extra_evidence: Vec::new(),
        },
        "footnote_bijection" => ReviewSpec {
            region_id: None,
            kind: ReviewKind::Tier0Mismatch,
            severity: ReviewSeverity::Warn,
            auto_rule_key: "tier0:footnote_mismatch".into(),
            confidence: score,
            reason_short: format!(
                "Footnote reference/definition mismatch: {}",
                truncate_chars(&check.detail, 90)
            ),
            bbox: None,
            proposed_text: None,
            recommended_action: ReviewActionKind::EditText,
            allowed_actions: vec![
                ReviewActionKind::EditText,
                ReviewActionKind::Approve,
                ReviewActionKind::SkipRegion,
                ReviewActionKind::AutoApproveRest,
            ],
            evidence: check.clone(),
            extra_evidence: Vec::new(),
        },
        "repetition_and_refusal" => ReviewSpec {
            region_id: None,
            kind: ReviewKind::DamagedScan,
            severity: ReviewSeverity::Critical,
            auto_rule_key: "tier0:repetition_or_refusal".into(),
            confidence: score,
            reason_short: format!(
                "Degenerate output or refusal: {}",
                truncate_chars(&check.detail, 90)
            ),
            bbox: None,
            proposed_text: None,
            recommended_action: ReviewActionKind::KeepAsImage,
            allowed_actions: vec![
                ReviewActionKind::KeepAsImage,
                ReviewActionKind::EditText,
                ReviewActionKind::SkipRegion,
            ],
            evidence: check.clone(),
            extra_evidence: Vec::new(),
        },
        "transcription_complete" => ReviewSpec {
            region_id: None,
            kind: ReviewKind::DamagedScan,
            severity: if score.is_some_and(|s| s < 0.50) {
                ReviewSeverity::Critical
            } else {
                ReviewSeverity::Warn
            },
            auto_rule_key: "tier1:incomplete_transcription".into(),
            confidence: score,
            reason_short: "Visible body text may be missing or truncated".into(),
            bbox: None,
            proposed_text: None,
            recommended_action: ReviewActionKind::EditText,
            allowed_actions: vec![
                ReviewActionKind::EditText,
                ReviewActionKind::KeepAsImage,
                ReviewActionKind::Approve,
                ReviewActionKind::AutoApproveRest,
            ],
            evidence: check.clone(),
            extra_evidence: Vec::new(),
        },
        "reading_order_correct" => ReviewSpec {
            region_id: None,
            kind: ReviewKind::ReadingOrder,
            severity: if score.is_some_and(|s| s < 0.45) {
                ReviewSeverity::Critical
            } else {
                ReviewSeverity::Warn
            },
            auto_rule_key: "tier1:reading_order".into(),
            confidence: score,
            reason_short: "Block reading order may differ from visual flow".into(),
            bbox: None,
            proposed_text: None,
            recommended_action: ReviewActionKind::EditText,
            allowed_actions: vec![
                ReviewActionKind::EditText,
                ReviewActionKind::Approve,
                ReviewActionKind::KeepAsImage,
                ReviewActionKind::AutoApproveRest,
            ],
            evidence: check.clone(),
            extra_evidence: Vec::new(),
        },
        "header_footer_leaked" => ReviewSpec {
            region_id: None,
            kind: ReviewKind::ReadingOrder,
            severity: if score.is_some_and(|s| s < 0.50) {
                ReviewSeverity::Warn
            } else {
                ReviewSeverity::Info
            },
            auto_rule_key: "header_footer:leak_warn".into(),
            confidence: score,
            reason_short: "Running header, footer, or page number may have leaked".into(),
            bbox: None,
            proposed_text: None,
            recommended_action: ReviewActionKind::EditText,
            allowed_actions: vec![
                ReviewActionKind::EditText,
                ReviewActionKind::Approve,
                ReviewActionKind::AutoApproveRest,
            ],
            evidence: check.clone(),
            extra_evidence: Vec::new(),
        },
        "any_unboxed_visual" => ReviewSpec {
            region_id: None,
            kind: ReviewKind::FigureCrop,
            severity: ReviewSeverity::Warn,
            auto_rule_key: "tier1:unboxed_visual".into(),
            confidence: score,
            reason_short: "Planner may have missed a figure, chart, or table on this page".into(),
            bbox: None,
            proposed_text: None,
            recommended_action: ReviewActionKind::CropOverride,
            allowed_actions: vec![
                ReviewActionKind::CropOverride,
                ReviewActionKind::KeepAsImage,
                ReviewActionKind::Approve,
                ReviewActionKind::SkipRegion,
                ReviewActionKind::AutoApproveRest,
            ],
            evidence: check.clone(),
            extra_evidence: Vec::new(),
        },
        "overall_fidelity" => ReviewSpec {
            region_id: None,
            kind: ReviewKind::ReadingOrder,
            severity: if score.is_some_and(|s| s < 0.45) {
                ReviewSeverity::Critical
            } else {
                ReviewSeverity::Warn
            },
            auto_rule_key: "tier1:overall_fidelity".into(),
            confidence: score,
            reason_short: format!(
                "Overall page quality check flagged ({})",
                truncate_chars(&check.detail, 70)
            ),
            bbox: None,
            proposed_text: None,
            recommended_action: ReviewActionKind::Approve,
            allowed_actions: vec![
                ReviewActionKind::Approve,
                ReviewActionKind::EditText,
                ReviewActionKind::KeepAsImage,
                ReviewActionKind::AutoApproveRest,
            ],
            evidence: check.clone(),
            extra_evidence: Vec::new(),
        },
        _ => ReviewSpec {
            region_id: None,
            kind: classify_reason_kind(&check.detail),
            severity: if score.is_some_and(|s| s < 0.45) {
                ReviewSeverity::Critical
            } else {
                ReviewSeverity::Warn
            },
            auto_rule_key: format!("tier1:{name}"),
            confidence: score,
            reason_short: format!(
                "Review recommended ({name}: {})",
                truncate_chars(&check.detail, 70)
            ),
            bbox: None,
            proposed_text: None,
            recommended_action: ReviewActionKind::Approve,
            allowed_actions: vec![
                ReviewActionKind::Approve,
                ReviewActionKind::EditText,
                ReviewActionKind::KeepAsImage,
                ReviewActionKind::MarkChapterStart,
                ReviewActionKind::AutoApproveRest,
            ],
            evidence: check.clone(),
            extra_evidence: Vec::new(),
        },
    }
}

fn classify_reason_kind(detail: &str) -> ReviewKind {
    let d = detail.to_ascii_lowercase();
    if d.contains("chapter") {
        ReviewKind::ChapterBreak
    } else if d.contains("table") {
        ReviewKind::TableVsImage
    } else if d.contains("math") || d.contains("equation") {
        ReviewKind::EquationFallback
    } else if d.contains("figure") || d.contains("crop") {
        ReviewKind::FigureCrop
    } else if d.contains("order") {
        ReviewKind::ReadingOrder
    } else if d.contains("damaged")
        || d.contains("scan")
        || d.contains("missing")
        || d.contains("garbled")
    {
        ReviewKind::DamagedScan
    } else if d.contains("cjk")
        || d.contains("hanja")
        || d.contains("kanji")
        || d.contains("hanzi")
        || d.contains("script")
        || d.contains("tc_sc")
    {
        ReviewKind::LowConfCjk
    } else {
        ReviewKind::ReadingOrder
    }
}

fn kind_slug(kind: ReviewKind) -> &'static str {
    match kind {
        ReviewKind::FigureCrop => "fig",
        ReviewKind::LowConfCjk => "cjk",
        ReviewKind::TableVsImage => "tbl",
        ReviewKind::ReadingOrder => "ord",
        ReviewKind::ChapterBreak => "ch",
        ReviewKind::EquationFallback => "eq",
        ReviewKind::Tier0Mismatch => "t0",
        ReviewKind::DamagedScan => "scan",
        ReviewKind::LengthExhausted => "len",
        ReviewKind::RepetitionLoop => "rep",
        ReviewKind::CrossPageCoherence => "book",
    }
}

fn expand_context_bbox(b: NormBox) -> NormBox {
    NormBox {
        top: (b.top - 0.04).max(0.0),
        bottom: (b.bottom + 0.04).min(1.0),
        left: (b.left - 0.04).max(0.0),
        right: (b.right + 0.04).min(1.0),
    }
}
