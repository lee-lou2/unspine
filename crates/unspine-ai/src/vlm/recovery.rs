//! 4-Rung VLM Recovery State Machine guaranteeing zero silent blank or dropped pages.
//!
//! - Attempt 0: Primary VLM call (`B-anchored` or `B-image-only`, configured `max_tokens`)
//! - Rung 1: Budget bump (`max_tokens` up to ceiling), `reasoning_effort` stepped down to `"low"`,
//!   and `Anchored` -> `ImageOnly` flip to break suspected anchor poisoning
//! - Rung 2: Spatial Split & Stitch (2 overlapping 55%/55% tiles; left/right for 2-column)
//! - Rung 3: Optional Supervisor VLM (if configured & under budget) OR clean Native Fallback
//!   (strictly when `anchor_trust == AnchorTrust::High`, marked `DegradedReason::VlmLengthExhausted`)
//! - Rung 4: Lossless Raster Fallback (`Block::Figure` full page, `DegradedReason::RasterFallback`)

use std::collections::HashMap;
use std::path::PathBuf;

use image::DynamicImage;
use unspine_core::{
    AnchorTrust, AppError, Block, ColumnLayout, CostEntry, DegradedReason, FigurePlacement, Inline,
    LangTag, NormBox, OriginTier, PageDraft, PagePlan, PageRoute, PageSignals, PageVerifyState,
    RegionKind, SlotDisposition, SlotLedgerEntry, VisionConfig, WritingDirection,
};

use super::client::{VlmPageRequest, VlmProvider};
use super::context::PageContextHint;
use super::schema::{
    lower_to_page_draft_with_options, reconcile_special_cjk_from_anchor, stitch_tile_transcriptions,
};
use super::som::{
    DEFAULT_VLM_MAX_LONG_EDGE, MAX_VLM_JPEG_BYTES, draw_som_overlay_with_max_edge,
    encode_clean_page_jpeg, project_regions_to_tile, requires_slot_accounting, split_page_tiles,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecoveryRung {
    Attempt0Primary,
    Rung1BudgetOrFlip,
    Rung2SplitStitch,
    Rung3Supervisor,
    Rung3NativeFallback,
    Rung4RasterFallback,
}

pub struct RecoveryContext<'a> {
    pub primary: &'a dyn VlmProvider,
    pub supervisor: Option<&'a dyn VlmProvider>,
    pub primary_cfg: &'a VisionConfig,
    pub supervisor_cfg: Option<&'a VisionConfig>,
    pub max_cost_usd: f64,
    pub spent_usd: f64,
}

pub struct RecoveryInput<'a> {
    pub page_num: u32,
    /// Optional in-memory `DynamicImage`. Pass `None` alongside `preencoded_jpeg: Some(...)`
    /// and `lazy_image_path: Some(...)` so raw uncompressed pixel buffers are dropped BEFORE
    /// any network `.await` (critical for Peak RSS on concurrent 300 DPI scan pages).
    pub page_img: Option<&'a DynamicImage>,
    /// Optional pre-encoded VLM JPEG bytes (clean or SoM-annotated) for Attempt 0 / Rung 1 / Rung 3.
    pub preencoded_jpeg: Option<Vec<u8>>,
    /// Optional disk path to reload the page PNG lazily ONLY if Rung 2 spatial tiling triggers.
    pub lazy_image_path: Option<PathBuf>,
    pub plan: &'a PagePlan,
    pub signals: &'a PageSignals,
    pub asset_map: &'a HashMap<String, String>,
    pub prev_tail: Option<String>,
    pub open_thead_hint: Option<Vec<Vec<String>>>,
    pub context_hint: Option<PageContextHint>,
    pub full_page_raster_asset_id: Option<String>,
    /// Optional explicit long-edge override (e.g. `Some(3200)` for 300 DPI aged-scan retry or
    /// `Some(2400)` for 200 DPI archival escalation). `None` uses `DEFAULT_VLM_MAX_LONG_EDGE` (1600).
    pub max_long_edge_override: Option<u32>,
}

pub struct RecoveryOutput {
    pub draft: PageDraft,
    pub costs: Vec<CostEntry>,
    pub rung_used: RecoveryRung,
    pub attempts: Vec<String>,
    pub failure_codes: Vec<&'static str>,
}

impl RecoveryOutput {
    /// Returns a guaranteed-static, URL-free classification code for SSE `page_repair_started.reason`.
    pub fn repair_reason_code(&self) -> &'static str {
        self.failure_codes
            .first()
            .copied()
            .unwrap_or("recovery_fallback")
    }
}

/// Map any VLM or lowering error to one of the fixed, public-safe static classification codes
/// so raw upstream URLs, internal hostnames, or provider error strings can never leak into SSE.
pub fn classify_recovery_error(err: &AppError) -> &'static str {
    match err {
        AppError::TokenBudgetExhausted { .. } => "token_budget_exhausted",
        AppError::VlmInvalidOutput { kind, .. } => match kind.as_str() {
            "repetition_loop" => "repetition_loop",
            "invalid_json" => "invalid_json",
            _ => "recovery_fallback",
        },
        AppError::RateLimited { status: 503, .. } => "provider_unavailable",
        AppError::RateLimited { .. } => "rate_limited",
        AppError::Transient(msg) => classify_error_message(msg),
        AppError::NonRetryable { status, .. } => match status {
            429 => "rate_limited",
            502..=504 => "provider_unavailable",
            _ => "recovery_fallback",
        },
        AppError::SlotViolation { .. } => "recovery_fallback",
        AppError::Other(msg) if err.is_model_output_defect() => classify_error_message(msg),
        _ => "recovery_fallback",
    }
}

/// Static error-message classifier producing ONLY allowed public classification codes.
pub fn classify_error_message(msg: &str) -> &'static str {
    let m = msg.to_ascii_lowercase();
    if m.contains("timed out") || m.contains("timeout") {
        "upstream_timeout"
    } else if m.contains("repetition loop") || m.contains("repetition_loop") {
        "repetition_loop"
    } else if m.contains("json") || m.contains("parse") || m.contains("schema") {
        "invalid_json"
    } else if m.contains("token budget") || m.contains("finish_reason=length") {
        "token_budget_exhausted"
    } else if m.contains("429") || m.contains("rate limit") || m.contains("too many requests") {
        "rate_limited"
    } else if m.contains("503")
        || m.contains("502")
        || m.contains("504")
        || m.contains("unavailable")
        || m.contains("connection refused")
        || m.contains("error sending request")
        || m.contains("dns")
        || m.contains("connect")
    {
        "provider_unavailable"
    } else {
        "recovery_fallback"
    }
}

fn record_failure_code(codes: &mut Vec<&'static str>, code: &'static str) {
    if !codes.contains(&code) {
        codes.push(code);
    }
}

/// Compute an adaptive Rung 0 `max_tokens` floor to eliminate avoidable Rung 0 -> Rung 1
/// length-truncation retries on dense tables, dense CJK pages, and multi-column layouts.
///
/// - Default floor: `8_192`
/// - Dense / table / multi-column floor: `16_384` (clamped to the configured ceiling)
pub fn adaptive_attempt0_max_tokens(
    cfg: &VisionConfig,
    plan: &PagePlan,
    signals: &PageSignals,
) -> u32 {
    let ceiling = cfg.max_tokens_ceiling.max(cfg.max_tokens).max(16_384);
    let has_tables = plan.has_tables || plan.regions.iter().any(|r| r.kind == RegionKind::Table);
    let is_multi_col = matches!(
        plan.column_layout,
        ColumnLayout::TwoColumn | ColumnLayout::MultiColumn | ColumnLayout::Mixed
    ) || signals.likely_two_column;
    let char_count = signals
        .sanitized_text
        .chars()
        .count()
        .max(signals.text_health.char_count);
    let is_cjk = matches!(
        signals.detected_lang,
        LangTag::Ko | LangTag::Ja | LangTag::ZhHans | LangTag::ZhHant | LangTag::Mixed
    );
    let is_dense_cjk =
        (is_cjk && char_count >= 900) || plan.writing_direction == WritingDirection::VerticalRl;
    let is_dense_general = char_count >= 2_400;

    let floor = if has_tables || is_multi_col || is_dense_cjk || is_dense_general {
        16_384
    } else {
        8_192
    };
    cfg.max_tokens.max(floor).min(ceiling)
}

/// Execute the 4-rung recovery state machine for a single VLM-routed page.
///
/// Only fatal auth/quota errors (`401`, `402`, `403`) abort immediately; all token-exhaustion,
/// empty-content, schema, loop, slot-violation, and transient failures descend safely through Rungs 1–4.
pub async fn transcribe_with_recovery(
    ctx: RecoveryContext<'_>,
    input: RecoveryInput<'_>,
) -> Result<RecoveryOutput, AppError> {
    let mut costs = Vec::new();
    let mut attempts = Vec::new();
    let mut failure_codes: Vec<&'static str> = Vec::new();
    let mut running_spent = ctx.spent_usd;

    let max_long_edge = input
        .max_long_edge_override
        .unwrap_or(DEFAULT_VLM_MAX_LONG_EDGE);
    let som_jpeg = if let Some(pre) = input.preencoded_jpeg {
        pre
    } else if let Some(img) = input.page_img {
        if input.plan.regions.is_empty() {
            encode_clean_page_jpeg(img, max_long_edge, MAX_VLM_JPEG_BYTES)?
        } else {
            draw_som_overlay_with_max_edge(img, &input.plan.regions, max_long_edge)?
        }
    } else if let Some(ref path) = input.lazy_image_path {
        let p = path.clone();
        let regions = input.plan.regions.clone();
        tokio::task::spawn_blocking(move || -> Result<Vec<u8>, AppError> {
            let img = image::open(&p)
                .map_err(|e| AppError::InvalidPdf(format!("decode VLM image failed: {e}")))?;
            let bytes = if regions.is_empty() {
                encode_clean_page_jpeg(&img, max_long_edge, MAX_VLM_JPEG_BYTES)?
            } else {
                draw_som_overlay_with_max_edge(&img, &regions, max_long_edge)?
            };
            drop(img);
            Ok(bytes)
        })
        .await
        .map_err(|e| AppError::Other(format!("VLM JPEG encode task failed: {e}")))??
    } else {
        return Err(AppError::InvalidPdf(
            "RecoveryInput missing both preencoded_jpeg and page_img/lazy_image_path".into(),
        ));
    };
    let allow_deferred_figures = input
        .context_hint
        .as_ref()
        .is_some_and(|c| c.direct_figure_bboxes)
        && input.plan.regions.is_empty();
    let anchor_available = input.plan.anchor_trust != AnchorTrust::None
        && !input.signals.sanitized_text.trim().is_empty();
    let initial_trust = if anchor_available {
        input.plan.anchor_trust
    } else {
        AnchorTrust::None
    };

    let within_budget = |spent: f64| ctx.max_cost_usd <= 0.0 || spent < ctx.max_cost_usd;

    // Attempt 0 — Primary VLM call with adaptive token budget
    let attempt0_max_tokens =
        adaptive_attempt0_max_tokens(ctx.primary_cfg, input.plan, input.signals);
    let req0 = VlmPageRequest {
        page_num: input.page_num,
        image_jpeg: som_jpeg.clone(),
        anchor_text: if anchor_available {
            Some(input.signals.sanitized_text.clone())
        } else {
            None
        },
        anchor_trust: initial_trust,
        expected_slots: input.plan.regions.clone(),
        lang_hint: Some(input.signals.detected_lang),
        writing_dir: input.plan.writing_direction,
        prev_tail: input.prev_tail.clone(),
        open_thead_hint: input.open_thead_hint.clone(),
        context_hint: input.context_hint.clone(),
        max_tokens: attempt0_max_tokens,
        reasoning_effort: ctx.primary_cfg.reasoning_effort.clone(),
        temperature: 0.0,
        tile_label: None,
        is_supervisor: false,
    };

    let mut upstream_down = false;
    match ctx.primary.transcribe_page(req0).await {
        Ok(outcome) => {
            running_spent += outcome.cost.estimated_usd;
            costs.push(outcome.cost);
            match lower_to_page_draft_with_options(
                outcome.transcription,
                input.page_num,
                input.plan.route,
                initial_trust,
                OriginTier::VlmPrimary,
                input.plan.writing_direction,
                &input.plan.regions,
                input.asset_map,
                allow_deferred_figures,
            ) {
                Ok(mut draft) => {
                    if anchor_available {
                        reconcile_special_cjk_from_anchor(
                            &mut draft,
                            &input.signals.sanitized_text,
                        );
                    }
                    attempts.push("attempt0:ok".into());
                    return Ok(RecoveryOutput {
                        draft,
                        costs,
                        rung_used: RecoveryRung::Attempt0Primary,
                        attempts,
                        failure_codes,
                    });
                }
                Err(e) => {
                    let code = classify_recovery_error(&e);
                    tracing::warn!(page_num = input.page_num, code, error = %e, "attempt0 lower failed");
                    record_failure_code(&mut failure_codes, code);
                    attempts.push(format!("attempt0:lower_err({code})"));
                }
            }
        }
        Err(e) if is_fatal_auth_or_quota(&e) => return Err(e),
        Err(mut e) => {
            if let Some(billed) = e.take_billed_cost() {
                running_spent += billed.estimated_usd;
                costs.push(billed);
            }
            let code = classify_recovery_error(&e);
            tracing::warn!(page_num = input.page_num, code, error = %e, "attempt0 VLM failed");
            record_failure_code(&mut failure_codes, code);
            if is_upstream_unavailable(&e) {
                upstream_down = true;
                attempts.push(format!(
                    "attempt0:err({code});short_circuit=upstream_unavailable"
                ));
            } else {
                attempts.push(format!("attempt0:err({code})"));
            }
        }
    }

    let mut budget_hit = !within_budget(running_spent);

    // Rung 1 — Budget bump + reasoning_effort stepped down to "low" + Anchored -> ImageOnly flip
    if !budget_hit && !upstream_down {
        let ceiling = ctx
            .primary_cfg
            .max_tokens_ceiling
            .max(ctx.primary_cfg.max_tokens)
            .max(16_384);
        let bumped_tokens = if attempt0_max_tokens >= 16_384 {
            ceiling
        } else {
            ctx.primary_cfg
                .max_tokens
                .saturating_mul(2)
                .max(14_336)
                .min(ceiling)
        };
        let stepped_effort = if ctx.primary_cfg.reasoning_effort.is_some() {
            Some("low".to_string())
        } else {
            None
        };
        let flipped_route = if anchor_available {
            PageRoute::VlmImageOnly
        } else {
            input.plan.route
        };

        let req1 = VlmPageRequest {
            page_num: input.page_num,
            image_jpeg: som_jpeg.clone(),
            anchor_text: None, // Always drop anchor on Rung 1 to break suspected anchor poisoning.
            anchor_trust: AnchorTrust::None,
            expected_slots: input.plan.regions.clone(),
            lang_hint: Some(input.signals.detected_lang),
            writing_dir: input.plan.writing_direction,
            prev_tail: input.prev_tail.clone(),
            open_thead_hint: input.open_thead_hint.clone(),
            context_hint: input.context_hint.clone(),
            max_tokens: bumped_tokens,
            reasoning_effort: stepped_effort,
            temperature: 0.0,
            tile_label: None,
            is_supervisor: false,
        };

        match ctx.primary.transcribe_page(req1).await {
            Ok(outcome) => {
                running_spent += outcome.cost.estimated_usd;
                costs.push(outcome.cost);
                match lower_to_page_draft_with_options(
                    outcome.transcription,
                    input.page_num,
                    flipped_route,
                    AnchorTrust::None,
                    OriginTier::VlmRepaired,
                    input.plan.writing_direction,
                    &input.plan.regions,
                    input.asset_map,
                    allow_deferred_figures,
                ) {
                    Ok(mut draft) => {
                        if anchor_available {
                            reconcile_special_cjk_from_anchor(
                                &mut draft,
                                &input.signals.sanitized_text,
                            );
                        }
                        attempts.push(format!("rung1:ok(max_tokens={bumped_tokens})"));
                        return Ok(RecoveryOutput {
                            draft,
                            costs,
                            rung_used: RecoveryRung::Rung1BudgetOrFlip,
                            attempts,
                            failure_codes,
                        });
                    }
                    Err(e) => {
                        let code = classify_recovery_error(&e);
                        tracing::warn!(page_num = input.page_num, code, error = %e, "rung1 lower failed");
                        record_failure_code(&mut failure_codes, code);
                        attempts.push(format!("rung1:lower_err({code})"));
                    }
                }
            }
            Err(e) if is_fatal_auth_or_quota(&e) && costs.is_empty() => return Err(e),
            Err(mut e) => {
                if let Some(billed) = e.take_billed_cost() {
                    running_spent += billed.estimated_usd;
                    costs.push(billed);
                }
                let code = classify_recovery_error(&e);
                tracing::warn!(page_num = input.page_num, code, error = %e, "rung1 VLM failed");
                record_failure_code(&mut failure_codes, code);
                if matches!(e, AppError::NonRetryable { status: 402, .. }) {
                    budget_hit = true;
                    upstream_down = true;
                    attempts.push(format!("rung1:err({code});short_circuit=quota"));
                } else if is_fatal_auth_or_quota(&e) || is_upstream_unavailable(&e) {
                    upstream_down = true;
                    attempts.push(format!(
                        "rung1:err({code});short_circuit=upstream_unavailable"
                    ));
                } else {
                    attempts.push(format!("rung1:err({code})"));
                }
            }
        }
        budget_hit |= !within_budget(running_spent);
    }

    // Rung 2 — Spatial Split & Stitch (2 overlapping 55%/55% tiles)
    if !budget_hit && !upstream_down {
        let two_col = matches!(input.plan.column_layout, ColumnLayout::TwoColumn);
        let slots_a = project_regions_to_tile(&input.plan.regions, two_col, false);
        let slots_b = project_regions_to_tile(&input.plan.regions, two_col, true);
        let tile_jpegs: Option<(Vec<u8>, Vec<u8>)> = if let Some(img) = input.page_img {
            let (tile_a_img, tile_b_img) = split_page_tiles(img, two_col);
            let jpeg_a = if slots_a.is_empty() {
                encode_clean_page_jpeg(&tile_a_img, max_long_edge, MAX_VLM_JPEG_BYTES)?
            } else {
                draw_som_overlay_with_max_edge(&tile_a_img, &slots_a, max_long_edge)?
            };
            drop(tile_a_img);
            let jpeg_b = if slots_b.is_empty() {
                encode_clean_page_jpeg(&tile_b_img, max_long_edge, MAX_VLM_JPEG_BYTES)?
            } else {
                draw_som_overlay_with_max_edge(&tile_b_img, &slots_b, max_long_edge)?
            };
            drop(tile_b_img);
            Some((jpeg_a, jpeg_b))
        } else if let Some(ref path) = input.lazy_image_path {
            let p = path.clone();
            let sa = slots_a.clone();
            let sb = slots_b.clone();
            match tokio::task::spawn_blocking(move || -> Result<(Vec<u8>, Vec<u8>), AppError> {
                let loaded = image::open(&p).map_err(|e| {
                    AppError::InvalidPdf(format!("decode Rung 2 tile image failed: {e}"))
                })?;
                let (tile_a_img, tile_b_img) = split_page_tiles(&loaded, two_col);
                drop(loaded);
                let jpeg_a = if sa.is_empty() {
                    encode_clean_page_jpeg(&tile_a_img, max_long_edge, MAX_VLM_JPEG_BYTES)?
                } else {
                    draw_som_overlay_with_max_edge(&tile_a_img, &sa, max_long_edge)?
                };
                drop(tile_a_img);
                let jpeg_b = if sb.is_empty() {
                    encode_clean_page_jpeg(&tile_b_img, max_long_edge, MAX_VLM_JPEG_BYTES)?
                } else {
                    draw_som_overlay_with_max_edge(&tile_b_img, &sb, max_long_edge)?
                };
                drop(tile_b_img);
                Ok((jpeg_a, jpeg_b))
            })
            .await
            {
                Ok(Ok(pair)) => Some(pair),
                Ok(Err(e)) => {
                    tracing::warn!(page_num = input.page_num, error = %e, "rung2 lazy image load failed");
                    None
                }
                Err(e) => {
                    tracing::warn!(page_num = input.page_num, error = %e, "rung2 lazy image task failed");
                    None
                }
            }
        } else {
            None
        };

        if let Some((jpeg_a, jpeg_b)) = tile_jpegs {
        let (label_a, label_b) = if two_col {
            ("left_column", "right_column")
        } else {
            ("top_55pct", "bottom_55pct")
        };
        let tile_max_tokens = ctx.primary_cfg.max_tokens.max(8192);
        let tile_effort = ctx
            .primary_cfg
            .reasoning_effort
            .as_ref()
            .map(|_| "low".to_string());

        let tile_b_ctx = input.context_hint.clone().map(|mut c| {
            c.prev_tail_excerpt = None;
            c.open_table_headers = None;
            c.prev_continues_next = false;
            c
        });
        let req_a = VlmPageRequest {
            page_num: input.page_num,
            image_jpeg: jpeg_a,
            anchor_text: None,
            anchor_trust: AnchorTrust::None,
            expected_slots: slots_a,
            lang_hint: Some(input.signals.detected_lang),
            writing_dir: input.plan.writing_direction,
            prev_tail: input.prev_tail.clone(),
            open_thead_hint: input.open_thead_hint.clone(),
            context_hint: input.context_hint.clone(),
            max_tokens: tile_max_tokens,
            reasoning_effort: tile_effort.clone(),
            temperature: 0.0,
            tile_label: Some(label_a.into()),
            is_supervisor: false,
        };
        let req_b = VlmPageRequest {
            page_num: input.page_num,
            image_jpeg: jpeg_b,
            anchor_text: None,
            anchor_trust: AnchorTrust::None,
            expected_slots: slots_b,
            lang_hint: Some(input.signals.detected_lang),
            writing_dir: input.plan.writing_direction,
            prev_tail: None,
            open_thead_hint: None,
            context_hint: tile_b_ctx,
            max_tokens: tile_max_tokens,
            reasoning_effort: tile_effort,
            temperature: 0.0,
            tile_label: Some(label_b.into()),
            is_supervisor: false,
        };

        let (res_a, res_b) = tokio::join!(
            ctx.primary.transcribe_page(req_a),
            ctx.primary.transcribe_page(req_b),
        );
        match (res_a, res_b) {
            (Ok(out_a), Ok(out_b)) => {
                running_spent += out_a.cost.estimated_usd + out_b.cost.estimated_usd;
                costs.push(out_a.cost);
                costs.push(out_b.cost);
                let merged = stitch_tile_transcriptions(out_a.transcription, out_b.transcription);
                match lower_to_page_draft_with_options(
                    merged,
                    input.page_num,
                    PageRoute::VlmImageOnly,
                    AnchorTrust::None,
                    OriginTier::VlmRepaired,
                    input.plan.writing_direction,
                    &input.plan.regions,
                    input.asset_map,
                    allow_deferred_figures,
                ) {
                    Ok(mut draft) => {
                        if anchor_available {
                            reconcile_special_cjk_from_anchor(
                                &mut draft,
                                &input.signals.sanitized_text,
                            );
                        }
                        attempts.push(format!("rung2:ok(two_col={two_col})"));
                        return Ok(RecoveryOutput {
                            draft,
                            costs,
                            rung_used: RecoveryRung::Rung2SplitStitch,
                            attempts,
                            failure_codes,
                        });
                    }
                    Err(e) => {
                        let code = classify_recovery_error(&e);
                        tracing::warn!(page_num = input.page_num, code, error = %e, "rung2 lower failed");
                        record_failure_code(&mut failure_codes, code);
                        attempts.push(format!("rung2:lower_err({code})"));
                    }
                }
            }
            (res_a, res_b) => {
                let mut fatal_err: Option<AppError> = None;
                for (tag, res) in [("rung2_a", res_a), ("rung2_b", res_b)] {
                    match res {
                        Ok(out) => {
                            running_spent += out.cost.estimated_usd;
                            costs.push(out.cost);
                        }
                        Err(mut e) => {
                            if let Some(billed) = e.take_billed_cost() {
                                running_spent += billed.estimated_usd;
                                costs.push(billed);
                            }
                            let code = classify_recovery_error(&e);
                            tracing::warn!(page_num = input.page_num, tag, code, error = %e, "rung2 tile failed");
                            record_failure_code(&mut failure_codes, code);
                            if matches!(e, AppError::NonRetryable { status: 402, .. }) {
                                budget_hit = true;
                                upstream_down = true;
                                attempts.push(format!("{tag}:err({code});short_circuit=quota"));
                            } else if is_fatal_auth_or_quota(&e) {
                                upstream_down = true;
                                attempts.push(format!("{tag}:err({code});short_circuit=auth"));
                                if fatal_err.is_none() {
                                    fatal_err = Some(e);
                                }
                            } else {
                                if is_upstream_unavailable(&e) {
                                    upstream_down = true;
                                }
                                attempts.push(format!("{tag}:err({code})"));
                            }
                        }
                    }
                }
                if let Some(err) = fatal_err
                    && costs.is_empty()
                {
                    return Err(err);
                }
            }
        }
        }
        budget_hit |= !within_budget(running_spent);
    }

    // Rung 3a — Optional Supervisor VLM (strictly if configured, upstream healthy, and under budget cap)
    if !budget_hit
        && !upstream_down
        && let (Some(sup), Some(sup_cfg)) = (ctx.supervisor, ctx.supervisor_cfg)
    {
        let req_sup = VlmPageRequest {
            page_num: input.page_num,
            image_jpeg: som_jpeg,
            anchor_text: None,
            anchor_trust: AnchorTrust::None,
            expected_slots: input.plan.regions.clone(),
            lang_hint: Some(input.signals.detected_lang),
            writing_dir: input.plan.writing_direction,
            prev_tail: input.prev_tail,
            open_thead_hint: input.open_thead_hint,
            context_hint: input.context_hint,
            max_tokens: sup_cfg.max_tokens.max(12_288),
            reasoning_effort: sup_cfg.reasoning_effort.clone(),
            temperature: 0.0,
            tile_label: None,
            is_supervisor: true,
        };
        match sup.transcribe_page(req_sup).await {
            Ok(outcome) => {
                costs.push(outcome.cost);
                match lower_to_page_draft_with_options(
                    outcome.transcription,
                    input.page_num,
                    PageRoute::VlmImageOnly,
                    AnchorTrust::None,
                    OriginTier::VlmRepaired,
                    input.plan.writing_direction,
                    &input.plan.regions,
                    input.asset_map,
                    allow_deferred_figures,
                ) {
                    Ok(draft) => {
                        attempts.push("rung3_supervisor:ok".into());
                        return Ok(RecoveryOutput {
                            draft,
                            costs,
                            rung_used: RecoveryRung::Rung3Supervisor,
                            attempts,
                            failure_codes,
                        });
                    }
                    Err(e) => {
                        let code = classify_recovery_error(&e);
                        tracing::warn!(page_num = input.page_num, code, error = %e, "rung3 supervisor lower failed");
                        record_failure_code(&mut failure_codes, code);
                        attempts.push(format!("rung3_supervisor:lower_err({code})"));
                    }
                }
            }
            Err(e) if is_fatal_auth_or_quota(&e) && costs.is_empty() => return Err(e),
            Err(mut e) => {
                if let Some(billed) = e.take_billed_cost() {
                    costs.push(billed);
                }
                let code = classify_recovery_error(&e);
                tracing::warn!(page_num = input.page_num, code, error = %e, "rung3 supervisor VLM failed");
                record_failure_code(&mut failure_codes, code);
                if matches!(e, AppError::NonRetryable { status: 402, .. }) {
                    budget_hit = true;
                }
                attempts.push(format!("rung3_supervisor:err({code})"));
            }
        }
    }

    let degraded_reason = if budget_hit {
        DegradedReason::BudgetCapFallback
    } else if failure_codes.contains(&"repetition_loop")
        && !failure_codes.contains(&"token_budget_exhausted")
    {
        DegradedReason::VlmRepetitionLoop
    } else {
        DegradedReason::VlmLengthExhausted
    };

    // Rung 3b — Clean Native Fallback (High trust OR genuinely healthy digital text layer)
    // Prevents crisp digital PDFs (e.g., dense math/tables/2-col papers) from collapsing into
    // zero-text static raster PNGs when VLM transcription exhausts retries.
    let native_text_healthy = (matches!(
        input.signals.text_health.verdict,
        Some(unspine_core::CmapVerdict::Clean | unspine_core::CmapVerdict::RecoverableNfd)
    ) || (matches!(
        input.signals.text_health.verdict,
        Some(unspine_core::CmapVerdict::PartialTaint)
    ) && input.signals.text_health.tainted_span_ratio < 0.15))
        && input.signals.text_health.tr3_invisible_ratio < 0.25
        && input.signals.text_health.fffd_ratio < 0.02
        && input.signals.text_health.char_count >= 40;
    if (input.plan.anchor_trust == AnchorTrust::High || native_text_healthy)
        && !input.signals.sanitized_text.trim().is_empty()
    {
        let draft =
            build_native_fallback_draft(input.page_num, input.plan, input.signals, degraded_reason);
        attempts.push("rung3_native_fallback".into());
        return Ok(RecoveryOutput {
            draft,
            costs,
            rung_used: RecoveryRung::Rung3NativeFallback,
            attempts,
            failure_codes,
        });
    }

    // Rung 4 — Lossless Raster Fallback (guarantees zero blank/dropped pages!)
    let raster_reason = if budget_hit {
        DegradedReason::BudgetCapFallback
    } else {
        DegradedReason::RasterFallback
    };
    let draft = build_raster_fallback_draft(
        input.page_num,
        input.plan,
        input.full_page_raster_asset_id,
        raster_reason,
    );
    attempts.push("rung4_raster_fallback".into());
    Ok(RecoveryOutput {
        draft,
        costs,
        rung_used: RecoveryRung::Rung4RasterFallback,
        attempts,
        failure_codes,
    })
}

fn is_fatal_auth_or_quota(err: &AppError) -> bool {
    matches!(
        err,
        AppError::NonRetryable {
            status: 401..=403,
            ..
        }
    )
}

fn is_upstream_unavailable(err: &AppError) -> bool {
    match err {
        AppError::RateLimited { status: 503, .. } => true,
        AppError::Transient(msg) => {
            let m = msg.to_ascii_lowercase();
            m.contains("timed out")
                || m.contains("timeout")
                || m.contains("http 503")
                || m.contains("status 503")
                || m.contains("503 service unavailable")
                || m.contains("connection refused")
                || m.contains("error sending request")
                || m.contains("connect")
        }
        _ => false,
    }
}

fn build_native_fallback_draft(
    page_num: u32,
    plan: &PagePlan,
    signals: &PageSignals,
    degraded: DegradedReason,
) -> PageDraft {
    let mut blocks = Vec::new();
    for (idx, chunk) in signals
        .sanitized_text
        .split("\n\n")
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .enumerate()
    {
        blocks.push(Block::Paragraph {
            id: format!("p{page_num:04}_nf{:03}", idx + 1),
            content: vec![Inline::Text {
                text: chunk.to_string(),
            }],
            source_page: page_num,
            origin: OriginTier::NativeFast,
            human_locked: false,
        });
    }

    let slot_accounting = plan
        .regions
        .iter()
        .filter(|r| requires_slot_accounting(r.kind))
        .map(|r| SlotLedgerEntry {
            slot_id: r.id.clone(),
            region_id: r.id.clone(),
            disposition: SlotDisposition::PendingHitl("native_fallback".into()),
            verified_by: "recovery_rung3".into(),
        })
        .collect();

    PageDraft {
        page_num,
        revision: 1,
        route: PageRoute::NativeFastPath,
        anchor_trust: AnchorTrust::High,
        verify_state: PageVerifyState::Degraded,
        human_locked: false,
        writing_direction: plan.writing_direction,
        printed_folio: plan.printed_folio.clone(),
        is_chapter_break: plan.is_chapter_break,
        continues_prev_page: false,
        continues_next_page: false,
        blocks,
        slot_accounting,
        dropped_elements: Vec::new(),
        anchor_discrepancies: Vec::new(),
        uncertainty_flags: Vec::new(),
        degraded: Some(degraded),
    }
}

fn build_raster_fallback_draft(
    page_num: u32,
    plan: &PagePlan,
    full_page_raster_asset_id: Option<String>,
    degraded: DegradedReason,
) -> PageDraft {
    let slot_id = format!("raster_p{page_num:04}");
    let asset_id = full_page_raster_asset_id.unwrap_or_else(|| slot_id.clone());

    let mut slot_accounting = vec![SlotLedgerEntry {
        slot_id: slot_id.clone(),
        region_id: slot_id.clone(),
        disposition: SlotDisposition::RasterFallback,
        verified_by: "recovery_rung4".into(),
    }];
    for r in &plan.regions {
        if requires_slot_accounting(r.kind) {
            slot_accounting.push(SlotLedgerEntry {
                slot_id: r.id.clone(),
                region_id: r.id.clone(),
                disposition: SlotDisposition::MergedInto(slot_id.clone()),
                verified_by: "recovery_rung4".into(),
            });
        }
    }

    let blocks = vec![Block::Figure {
        id: format!("p{page_num:04}_raster"),
        slot_id,
        asset_id,
        alt: format!("Rendered facsimile of page {page_num}"),
        caption: None,
        placement: FigurePlacement::FullWidth,
        original_bbox: Some(NormBox::from([0.0, 1.0, 0.0, 1.0])),
        source_page: page_num,
    }];

    PageDraft {
        page_num,
        revision: 1,
        route: PageRoute::FixedLayoutRaster,
        anchor_trust: AnchorTrust::None,
        verify_state: PageVerifyState::FallbackRaster,
        human_locked: false,
        writing_direction: plan.writing_direction,
        printed_folio: plan.printed_folio.clone(),
        is_chapter_break: plan.is_chapter_break,
        continues_prev_page: false,
        continues_next_page: false,
        blocks,
        slot_accounting,
        dropped_elements: Vec::new(),
        anchor_discrepancies: Vec::new(),
        uncertainty_flags: Vec::new(),
        degraded: Some(degraded),
    }
}
