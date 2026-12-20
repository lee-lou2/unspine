//! Tier 1 fast Decisions verification & crop-halo inspection.

use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use serde_json::json;
use unspine_core::{AppError, PageDraft, PageSignals, VerifyCheck};

use crate::tier0::{draft_plain_text, truncate_chars};

const SUMMARY_TEXT_MAX_CHARS: usize = 4_000;

/// Returns `true` for Tier 1 aggregate/routing signals (`overall_fidelity`,
/// `needs_human_review`) that inform proxy scoring and future model arbitration
/// routing, rather than emitting standalone duplicate HITL review cards.
pub fn is_tier1_routing_only_check(name: &str) -> bool {
    matches!(name, "overall_fidelity" | "needs_human_review")
}

/// Structured per-page judgment returned by a Decisions model (e.g. `d1.3-ultra` / `gpt-6-luna`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Tier1Judgment {
    /// Probability in `[0, 1]` that all visible main body text is faithfully present.
    pub transcription_complete: f32,
    /// Probability in `[0, 1]` that block ordering matches natural visual reading flow.
    pub reading_order_correct: f32,
    /// Probability in `[0, 1]` that running headers/footers/page numbers leaked into body text.
    pub header_footer_leaked: f32,
    /// Inverted check: probability in `[0, 1]` that any visible non-text visual (chart/diagram/photo/table)
    /// was NOT boxed during planning (breaks planner-verifier correlation!).
    pub any_unboxed_visual: f32,
    /// Rubric fidelity score in `[0.0, 4.0]`.
    pub overall_fidelity: f32,
    /// Probability in `[0, 1]` that a human should inspect this page.
    pub needs_human_review: f32,
    /// Optional reason label (e.g. `figure_crop_ambiguous`, `chapter_boundary_uncertain`, `damaged_scan`).
    #[serde(default)]
    pub review_reason: Option<String>,
}

/// Structured crop-halo inspection judgment for a single extracted figure/diagram/table crop.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CropHaloJudgment {
    /// Probability in `[0, 1]` that figure content crosses outside the drawn crop cut-line into the halo.
    pub crop_clips_content: f32,
    /// Probability in `[0, 1]` that the region is purely decorative (ornament/rule/background) and should be dropped.
    pub crop_is_decorative: f32,
    /// Probability in `[0, 1]` that body prose or an external caption leaked inside the cut-line.
    #[serde(default)]
    pub crop_includes_body_or_caption: f32,
}

/// Crate-local judge abstraction so `unspine-verify` compiles and tests independently of `unspine-ai`.
/// `unspine-pipeline` implements this trait via `DecisionsProvider` (default `d1.3-ultra`).
#[async_trait]
pub trait Tier1Judge: Send + Sync {
    async fn judge_page(
        &self,
        page_img_jpeg: &[u8],
        summary_json: serde_json::Value,
    ) -> Result<Tier1Judgment, AppError>;

    async fn judge_crop_halo(
        &self,
        halo_png: &[u8],
        slot_id: &str,
    ) -> Result<CropHaloJudgment, AppError>;
}

/// Run batched Tier 1 page verification plus per-figure crop-halo checks.
pub async fn run_tier1_verify(
    judge: &dyn Tier1Judge,
    draft: &PageDraft,
    signals: &PageSignals,
    page_img_jpeg: &[u8],
    halo_crops: &[(String, Vec<u8>)],
) -> Result<Vec<VerifyCheck>, AppError> {
    let summary_text = truncate_chars(&draft_plain_text(draft), SUMMARY_TEXT_MAX_CHARS);
    let summary_json = json!({
        "page_num": draft.page_num,
        "route": draft.route,
        "anchor_trust": draft.anchor_trust,
        "detected_lang": signals.detected_lang,
        "writing_direction": draft.writing_direction,
        "block_count": draft.blocks.len(),
        "slot_accounting": draft.slot_accounting,
        "dropped_elements": draft.dropped_elements,
        "text_excerpt": summary_text,
    });

    let page_j = judge.judge_page(page_img_jpeg, summary_json).await?;

    let tc = clamp_fail_closed(page_j.transcription_complete, 0.0);
    let ro = clamp_fail_closed(page_j.reading_order_correct, 0.0);
    let hf = clamp_fail_closed(page_j.header_footer_leaked, 1.0);
    let unboxed = clamp_fail_closed(page_j.any_unboxed_visual, 1.0);
    let fidelity_raw = if page_j.overall_fidelity.is_finite() {
        page_j.overall_fidelity.clamp(0.0, 4.0)
    } else {
        0.0
    };
    let fidelity_norm = fidelity_raw / 4.0;
    let needs_hr = clamp_fail_closed(page_j.needs_human_review, 1.0);
    let reason = page_j
        .review_reason
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("none");

    let mut checks = vec![
        VerifyCheck {
            name: "transcription_complete".into(),
            tier: 1,
            passed: tc >= 0.85,
            score: Some(tc),
            threshold: Some(0.85),
            detail: format!("p_complete={tc:.3}"),
        },
        VerifyCheck {
            name: "reading_order_correct".into(),
            tier: 1,
            passed: ro >= 0.85,
            score: Some(ro),
            threshold: Some(0.85),
            detail: format!("p_order_ok={ro:.3}"),
        },
        VerifyCheck {
            name: "header_footer_leaked".into(),
            tier: 1,
            passed: hf <= 0.20,
            score: Some(1.0 - hf),
            threshold: Some(0.80),
            detail: format!("p_leaked={hf:.3}"),
        },
        VerifyCheck {
            name: "any_unboxed_visual".into(),
            tier: 1,
            passed: unboxed <= 0.30,
            score: Some(1.0 - unboxed),
            threshold: Some(0.70),
            detail: format!("p_unboxed_visual={unboxed:.3}"),
        },
        VerifyCheck {
            name: "overall_fidelity".into(),
            tier: 1,
            passed: fidelity_raw >= 3.2,
            score: Some(fidelity_norm),
            threshold: Some(0.80),
            detail: format!("fidelity={fidelity_raw:.2}/4.00"),
        },
        VerifyCheck {
            name: "needs_human_review".into(),
            tier: 1,
            passed: needs_hr <= 0.45,
            score: Some(1.0 - needs_hr),
            threshold: Some(0.55),
            detail: format!("p_review={needs_hr:.3}; reason={reason}"),
        },
    ];

    for (slot_id, halo_png) in halo_crops {
        let crop_j = judge.judge_crop_halo(halo_png, slot_id).await?;
        let clips = clamp_fail_closed(crop_j.crop_clips_content, 1.0);
        let deco = clamp_fail_closed(crop_j.crop_is_decorative, 1.0);
        let leak = clamp_fail_closed(crop_j.crop_includes_body_or_caption, 1.0);

        checks.push(VerifyCheck {
            name: format!("crop_clips_content:{slot_id}"),
            tier: 1,
            passed: clips <= 0.25,
            score: Some(1.0 - clips),
            threshold: Some(0.75),
            detail: format!("slot={slot_id}; p_clips={clips:.3}"),
        });
        checks.push(VerifyCheck {
            name: format!("crop_is_decorative:{slot_id}"),
            tier: 1,
            passed: deco <= 0.70,
            score: Some(1.0 - deco),
            threshold: Some(0.30),
            detail: format!("slot={slot_id}; p_decorative={deco:.3}"),
        });
        if leak > 0.30 {
            checks.push(VerifyCheck {
                name: format!("crop_includes_body_or_caption:{slot_id}"),
                tier: 1,
                passed: false,
                score: Some(1.0 - leak),
                threshold: Some(0.70),
                detail: format!("slot={slot_id}; p_body_or_caption={leak:.3}"),
            });
        }
    }

    Ok(checks)
}

fn clamp_fail_closed(value: f32, fallback_on_nan: f32) -> f32 {
    if value.is_finite() {
        value.clamp(0.0, 1.0)
    } else {
        fallback_on_nan
    }
}
