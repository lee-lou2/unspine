//! E5 Aged-Scan 300 DPI Retry & Targeted Model Escalation (`--cascade <off|auto|archival>`).
//!
//! Grounded in `P1-A4-KO-REAL-SCANS-DPI`:
//! - Crisp modern scans stay optimal on `ember-1.1 @ 150 DPI` (`$0.00155/p`).
//! - Aged/degraded scans self-flagging `"illegible_scan"` retry `ember-1.1 @ 300 DPI`
//!   (explicit `max_long_edge = 3200`, bypassing the 1600px cap ONLY on this retry) for
//!   `-31%` relative CER at `+$0.00020/p` — and do NOT escalate to `spark-1.3`.
//! - Hard structural/table/recovery/degraded pages escalate to `muse-spark-1.3` (preserving
//!   any provider `prefix/`), capped at `<= escalation_budget_pct` of book pages (min 1).
//! - In `archival` mode, pages that STILL emit `"illegible_scan"` after the 300 DPI retry
//!   escalate directly to `muse-wonder-1.0 @ 200 DPI` (`max_long_edge = 2400`), within the
//!   same escalation budget cap.

use std::sync::atomic::{AtomicU32, Ordering};

use unspine_core::{
    CmapVerdict, DegradedReason, PageDraft, PageRoute, PageSignals, VerifyCheck, VisionConfig,
    normalize_cascade_mode,
};

use super::recovery::RecoveryRung;
use crate::book_editor::swap_model_suffix;

pub const CASCADE_SPARK_MODEL_SUFFIX: &str = "muse-spark-1.3";
pub const CASCADE_SPARK_INPUT_USD_PER_1M: f64 = 0.35;
pub const CASCADE_SPARK_OUTPUT_USD_PER_1M: f64 = 1.40;

pub const CASCADE_WONDER_MODEL_SUFFIX: &str = "muse-wonder-1.0";
pub const CASCADE_WONDER_INPUT_USD_PER_1M: f64 = 1.50;
pub const CASCADE_WONDER_OUTPUT_USD_PER_1M: f64 = 6.00;

/// Parsed E5 cascade mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CascadeMode {
    #[default]
    Off,
    Auto,
    Archival,
    /// Triggers ONLY `ember-1.1 @ 300 DPI` (up to `3200px`) on aged/illegible scans; zero `spark`/`wonder` escalations.
    AgedScan300,
    /// Triggers `wonder-1.0 @ 200 DPI` (up to `2400px`) directly on aged/illegible scans; zero `spark` escalations.
    AgedScanWonder,
}

impl CascadeMode {
    pub fn from_option(raw: Option<&str>) -> Self {
        match raw.and_then(normalize_cascade_mode).as_deref() {
            Some("auto") => Self::Auto,
            Some("archival") => Self::Archival,
            Some("aged-scan-300") => Self::AgedScan300,
            Some("aged-scan-wonder") => Self::AgedScanWonder,
            _ => Self::Off,
        }
    }

    pub fn is_enabled(self) -> bool {
        self != Self::Off
    }
}

fn model_suffix(model: &str) -> &str {
    let trimmed = model.trim();
    trimmed.rsplit_once('/').map_or(trimmed, |(_, s)| s.trim())
}

/// Build a `VisionConfig` targeting `muse-spark-1.3`, preserving any provider `prefix/`
/// from `vision_cfg.model`. Returns `None` if primary is already `spark` or `wonder`.
pub fn resolve_spark_escalation_config(vision_cfg: &VisionConfig) -> Option<VisionConfig> {
    let cur = model_suffix(&vision_cfg.model).to_ascii_lowercase();
    if matches!(
        cur.as_str(),
        "muse-spark-1.3" | "spark-1.3" | "muse-wonder-1.0" | "wonder-1.0"
    ) {
        return None;
    }
    let mut cfg = vision_cfg.clone();
    cfg.model = swap_model_suffix(&vision_cfg.model, CASCADE_SPARK_MODEL_SUFFIX);
    cfg.input_usd_per_1m = CASCADE_SPARK_INPUT_USD_PER_1M;
    cfg.output_usd_per_1m = CASCADE_SPARK_OUTPUT_USD_PER_1M;
    cfg.reasoning_effort = Some("low".into());
    let ceiling = cfg.max_tokens_ceiling.max(cfg.max_tokens).max(16_384);
    cfg.max_tokens = cfg.max_tokens.max(16_384).min(ceiling);
    Some(cfg)
}

/// Build a `VisionConfig` targeting `muse-wonder-1.0`, preserving any provider `prefix/`
/// from `vision_cfg.model`. Returns `None` if primary is already `wonder`.
pub fn resolve_wonder_escalation_config(vision_cfg: &VisionConfig) -> Option<VisionConfig> {
    let cur = model_suffix(&vision_cfg.model).to_ascii_lowercase();
    if matches!(cur.as_str(), "muse-wonder-1.0" | "wonder-1.0") {
        return None;
    }
    let mut cfg = vision_cfg.clone();
    cfg.model = swap_model_suffix(&vision_cfg.model, CASCADE_WONDER_MODEL_SUFFIX);
    cfg.input_usd_per_1m = CASCADE_WONDER_INPUT_USD_PER_1M;
    cfg.output_usd_per_1m = CASCADE_WONDER_OUTPUT_USD_PER_1M;
    cfg.reasoning_effort = Some("low".into());
    let ceiling = cfg.max_tokens_ceiling.max(cfg.max_tokens).max(16_384);
    cfg.max_tokens = cfg.max_tokens.max(16_384).min(ceiling);
    Some(cfg)
}

/// Returns true when VLM self-flagged an aged/degraded scan suitable for 300 DPI retry.
pub fn has_aged_scan_flag(uncertainty_flags: &[String]) -> bool {
    uncertainty_flags.iter().any(|f| {
        matches!(
            f.trim().to_ascii_lowercase().as_str(),
            "illegible_scan" | "faded_text" | "blurry_scan"
        )
    })
}

/// Returns true when VLM self-flagged a hard structural/table/layout/math defect for Spark escalation.
/// Intentionally excludes `"illegible_scan"` / `"faded_text"` / `"blurry_scan"` because A4 proved
/// `spark-1.3 @ 300 DPI` ties `ember-1.1 @ 300 DPI` on aged scans at 2.5x cost.
pub fn has_structural_escalation_flag(uncertainty_flags: &[String]) -> bool {
    uncertainty_flags.iter().any(|f| {
        matches!(
            f.trim().to_ascii_lowercase().as_str(),
            "dense_table"
                | "complex_layout"
                | "reading_order_uncertain"
                | "math_formula"
                | "complex_math"
                | "broken_table"
        )
    })
}

/// Returns true when a page is a scanned/image page or low-char PDF page eligible for 300 DPI retry.
pub fn is_scan_or_low_char_page(sig: &PageSignals, route: PageRoute) -> bool {
    route == PageRoute::VlmImageOnly
        || sig.text_health.char_count < 80
        || sig.image_coverage_pct >= 0.70
        || matches!(
            sig.text_health.verdict,
            Some(CmapVerdict::BrokenCMap | CmapVerdict::InvisibleOcr)
        )
}

/// Tier-1 Trigger: Zero-model-switch 300 DPI retry for aged/degraded scans.
pub fn should_trigger_dpi300_retry(
    mode: CascadeMode,
    sig: &PageSignals,
    draft: &PageDraft,
    aged_scan_low_contrast: bool,
) -> bool {
    if !matches!(
        mode,
        CascadeMode::Auto | CascadeMode::Archival | CascadeMode::AgedScan300
    ) {
        return false;
    }
    if matches!(
        draft.degraded,
        Some(DegradedReason::BudgetCapFallback | DegradedReason::ProviderUnavailable)
    ) {
        return false;
    }
    is_scan_or_low_char_page(sig, draft.route)
        && (aged_scan_low_contrast || has_aged_scan_flag(&draft.uncertainty_flags))
}

/// Target model for Tier-2 targeted escalation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tier2EscalationTarget {
    None,
    /// `muse-spark-1.3` at standard 150 DPI (`<= 1600px`) for structural/table/recovery/degraded pages.
    Spark150,
    /// `muse-wonder-1.0` at 200 DPI (`<= 2400px`) for still-illegible aged scans in `archival` or `aged-scan-wonder` mode.
    Wonder200,
}

pub struct Tier2TriggerInput<'a> {
    pub mode: CascadeMode,
    pub sig: &'a PageSignals,
    pub rung_used: Option<RecoveryRung>,
    pub draft: &'a PageDraft,
    pub tier0_checks: &'a [VerifyCheck],
    pub dpi300_attempted: bool,
    pub dpi300_still_illegible: bool,
    pub aged_scan_low_contrast: bool,
    pub visually_blank: bool,
}

/// Non-whitespace character count across all blocks in a `PageDraft`.
pub fn draft_non_ws_chars(draft: &PageDraft) -> usize {
    draft
        .blocks
        .iter()
        .map(|b| {
            b.plain_text()
                .chars()
                .filter(|c| !c.is_whitespace())
                .count()
        })
        .sum()
}

fn is_cjk_content_char(c: char) -> bool {
    matches!(
        c as u32,
        // Hangul Jamo / Compat Jamo / Ext A / Syllables / Ext B
        0x1100..=0x11FF
            | 0x3130..=0x318F
            | 0xA960..=0xA97F
            | 0xAC00..=0xD7AF
            | 0xD7B0..=0xD7FF
            // Hiragana / Katakana / Katakana Phonetic Ext / Halfwidth Katakana
            | 0x3040..=0x30FF
            | 0x31F0..=0x31FF
            | 0xFF65..=0xFF9F
            // CJK Unified Ideographs Ext A / Unified / Compat / Ext B-F / Ext G-H
            | 0x3400..=0x4DBF
            | 0x4E00..=0x9FFF
            | 0xF900..=0xFAFF
            | 0x20000..=0x2EBEF
            | 0x30000..=0x323AF
    )
}

/// CJK-weighted non-whitespace character count (`non_ws_chars + 2 * cjk_chars`), since
/// one Han/Kana/Hangul character conveys roughly 2.5–3x the content density of an ASCII char.
pub fn draft_effective_non_ws_chars(draft: &PageDraft) -> usize {
    draft
        .blocks
        .iter()
        .map(|b| {
            b.plain_text()
                .chars()
                .filter(|c| !c.is_whitespace())
                .map(|c| if is_cjk_content_char(c) { 3 } else { 1 })
                .sum::<usize>()
        })
        .sum()
}

/// Returns true when Tier-0 deterministic invariants detect a critical defect
/// (missing digits/currency, empty prose on a high-ink page, repetition/refusal, mojibake, or broken slots).
pub fn has_critical_tier0_mismatch(
    checks: &[VerifyCheck],
    draft: &PageDraft,
    visually_blank: bool,
) -> bool {
    if !visually_blank
        && !matches!(draft.route, PageRoute::SkipBlank)
        && draft_non_ws_chars(draft) == 0
    {
        return true;
    }
    for c in checks {
        if c.passed || c.tier != 0 {
            continue;
        }
        match c.name.as_str() {
            "non_empty_content" if !visually_blank => return true,
            "repetition_and_refusal"
            | "unicode_nfc_and_mojibake"
            | "slot_accounting_bijection" => return true,
            "crit_tok_f1" => {
                let low_score = c.score.is_some_and(|s| s < 0.90);
                let missing_digit_or_currency = c.detail.contains("missing=[")
                    && c.detail.chars().any(|ch| {
                        ch.is_ascii_digit() || matches!(ch, '$' | '₩' | '¥' | '€' | '£' | '%')
                    });
                if low_score || missing_digit_or_currency {
                    return true;
                }
            }
            _ => {}
        }
    }
    false
}

/// Determine whether a page should undergo Tier-2 targeted model escalation (`spark-1.3` or `wonder-1.0`).
pub fn select_tier2_escalation(input: &Tier2TriggerInput<'_>) -> Tier2EscalationTarget {
    if !input.mode.is_enabled() || input.mode == CascadeMode::AgedScan300 {
        return Tier2EscalationTarget::None;
    }
    // Never burn escalation calls when budget was already hit or upstream is down.
    if matches!(
        input.draft.degraded,
        Some(DegradedReason::BudgetCapFallback | DegradedReason::ProviderUnavailable)
    ) {
        return Tier2EscalationTarget::None;
    }
    // Lightweight `aged-scan-wonder` mode: ONLY escalate aged/illegible 0-char scans directly to
    // `wonder-1.0 @ 200 DPI` (ZERO `spark-1.3` escalations).
    if input.mode == CascadeMode::AgedScanWonder {
        return if is_scan_or_low_char_page(input.sig, input.draft.route)
            && (input.aged_scan_low_contrast || has_aged_scan_flag(&input.draft.uncertainty_flags))
        {
            Tier2EscalationTarget::Wonder200
        } else {
            Tier2EscalationTarget::None
        };
    }
    // Archival mode: still-illegible aged scans jump directly to `wonder-1.0 @ 200 DPI` (skipping `spark-1.3`).
    if input.mode == CascadeMode::Archival
        && input.dpi300_attempted
        && input.dpi300_still_illegible
    {
        return Tier2EscalationTarget::Wonder200;
    }

    let hit_recovery = matches!(
        input.rung_used,
        Some(
            RecoveryRung::Rung1BudgetOrFlip
                | RecoveryRung::Rung2SplitStitch
                | RecoveryRung::Rung3Supervisor
                | RecoveryRung::Rung3NativeFallback
                | RecoveryRung::Rung4RasterFallback
        )
    );
    let is_degraded_fallback = matches!(
        input.draft.degraded,
        Some(
            DegradedReason::VlmLengthExhausted
                | DegradedReason::VlmRepetitionLoop
                | DegradedReason::RasterFallback
                | DegradedReason::BoxFallbackMissing
        )
    );
    let crit_t0 = has_critical_tier0_mismatch(input.tier0_checks, input.draft, input.visually_blank);
    let struct_flag = has_structural_escalation_flag(&input.draft.uncertainty_flags);

    if hit_recovery || is_degraded_fallback || crit_t0 || struct_flag {
        Tier2EscalationTarget::Spark150
    } else {
        Tier2EscalationTarget::None
    }
}

/// Compute the maximum number of Tier-2 model escalations allowed for a book
/// (`<= escalation_budget_pct` of `total_pages`, with a minimum of `1` page when `budget_pct > 0`).
pub fn max_tier2_escalations(total_pages: u32, budget_pct: u8) -> u32 {
    if total_pages == 0 || budget_pct == 0 {
        return 0;
    }
    let pct = budget_pct.min(100) as u64;
    let raw = (total_pages as u64 * pct) / 100;
    (raw as u32).max(1).min(total_pages)
}

/// Atomically reserve one Tier-2 escalation slot without exceeding `cap`.
pub fn try_reserve_tier2_escalation_slot(used: &AtomicU32, cap: u32) -> bool {
    if cap == 0 {
        return false;
    }
    let mut cur = used.load(Ordering::SeqCst);
    loop {
        if cur >= cap {
            return false;
        }
        match used.compare_exchange_weak(cur, cur + 1, Ordering::SeqCst, Ordering::SeqCst) {
            Ok(_) => return true,
            Err(observed) => cur = observed,
        }
    }
}

/// Release a previously reserved Tier-2 escalation slot (e.g. if budget reservation failed).
pub fn release_tier2_escalation_slot(used: &AtomicU32) {
    let mut cur = used.load(Ordering::SeqCst);
    while cur > 0 {
        match used.compare_exchange_weak(cur, cur - 1, Ordering::SeqCst, Ordering::SeqCst) {
            Ok(_) => break,
            Err(observed) => cur = observed,
        }
    }
}

/// Tier-1 acceptance guard: keep the 300 DPI retry output if it parsed cleanly and has
/// `>= 80%` as much text as the 150 DPI draft (or rescues empty/degraded output).
pub fn should_accept_dpi300_retry(original: &PageDraft, retry: &PageDraft) -> bool {
    if retry.degraded.is_some() && original.degraded.is_none() {
        return false;
    }
    let orig_chars = draft_non_ws_chars(original);
    let retry_chars = draft_non_ws_chars(retry);
    if retry_chars == 0 {
        return false;
    }
    if original.degraded.is_some() || orig_chars == 0 {
        return retry.degraded.is_none();
    }
    (retry_chars as f64) >= (orig_chars as f64) * 0.80
}

fn count_failed_tier0(checks: &[VerifyCheck]) -> usize {
    checks.iter().filter(|c| c.tier == 0 && !c.passed).count()
}

fn mean_tier0_score(checks: &[VerifyCheck]) -> f32 {
    let mut sum = 0.0f32;
    let mut n = 0u32;
    for c in checks {
        if c.tier != 0 || (c.score.is_none() && c.passed && c.detail.starts_with("skipped")) {
            continue;
        }
        sum += c.score.unwrap_or(if c.passed { 1.0 } else { 0.0 });
        n += 1;
    }
    if n == 0 { 1.0 } else { sum / (n as f32) }
}

/// Tier-2 acceptance guard: accept the escalated draft if it resolves the defect and has
/// no worse Tier-0 errors (and does not severely truncate clean output).
pub fn should_accept_tier2_escalation(
    original: &PageDraft,
    orig_checks: &[VerifyCheck],
    escalated: &PageDraft,
    esc_checks: &[VerifyCheck],
    orig_hit_recovery: bool,
    is_archival_wonder: bool,
) -> bool {
    if escalated.degraded.is_some() && original.degraded.is_none() {
        return false;
    }
    let orig_chars = draft_non_ws_chars(original);
    let esc_chars = draft_non_ws_chars(escalated);
    if esc_chars == 0 && orig_chars > 0 {
        return false;
    }
    if original.degraded.is_none()
        && orig_chars >= 40
        && (esc_chars as f64) < (orig_chars as f64) * 0.70
    {
        return false;
    }

    let orig_fail = count_failed_tier0(orig_checks);
    let esc_fail = count_failed_tier0(esc_checks);
    if esc_fail > orig_fail {
        return false;
    }

    if original.degraded.is_some() && escalated.degraded.is_none() {
        return true;
    }
    if esc_fail < orig_fail {
        return true;
    }
    if orig_hit_recovery || is_archival_wonder {
        return true;
    }
    if has_structural_escalation_flag(&original.uncertainty_flags) {
        return mean_tier0_score(esc_checks) + 1e-4 >= mean_tier0_score(orig_checks);
    }
    mean_tier0_score(esc_checks) > mean_tier0_score(orig_checks) + 1e-4
}

#[cfg(test)]
mod tests {
    use super::*;
    use unspine_core::{
        AnchorTrust, Block, Inline, LangTag, OriginTier, PageTextHealth, PageTransform,
        PageVerifyState, WritingDirection,
    };

    fn sample_signals(char_count: usize, image_coverage_pct: f32) -> PageSignals {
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
            spans: Vec::new(),
            sanitized_text: String::new(),
            text_health: PageTextHealth {
                char_count,
                ..Default::default()
            },
            images: Vec::new(),
            vectors: Vec::new(),
            image_coverage_pct,
            detected_lang: LangTag::Ko,
            writing_direction: WritingDirection::LtrHorizontal,
            likely_two_column: false,
            is_blank: false,
        }
    }

    fn sample_draft(
        route: PageRoute,
        text: &str,
        flags: &[&str],
        degraded: Option<DegradedReason>,
    ) -> PageDraft {
        let blocks = if text.is_empty() {
            Vec::new()
        } else {
            vec![Block::Paragraph {
                id: "p1_b1".into(),
                content: vec![Inline::Text { text: text.into() }],
                source_page: 1,
                origin: OriginTier::VlmPrimary,
                human_locked: false,
            }]
        };
        PageDraft {
            page_num: 1,
            revision: 1,
            route,
            anchor_trust: AnchorTrust::None,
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
            uncertainty_flags: flags.iter().map(|s| (*s).to_string()).collect(),
            degraded,
        }
    }

    #[test]
    fn model_suffix_swap_preserves_provider_prefix_without_hardcoding() {
        let mut cfg = VisionConfig {
            model: "org-a/muse-ember-1.1".into(),
            ..VisionConfig::default()
        };

        let spark = resolve_spark_escalation_config(&cfg).expect("spark cfg");
        assert_eq!(spark.model, "org-a/muse-spark-1.3");
        assert_eq!(spark.input_usd_per_1m, CASCADE_SPARK_INPUT_USD_PER_1M);
        assert_eq!(spark.output_usd_per_1m, CASCADE_SPARK_OUTPUT_USD_PER_1M);

        let wonder = resolve_wonder_escalation_config(&cfg).expect("wonder cfg");
        assert_eq!(wonder.model, "org-a/muse-wonder-1.0");
        assert_eq!(wonder.input_usd_per_1m, CASCADE_WONDER_INPUT_USD_PER_1M);
        assert_eq!(wonder.output_usd_per_1m, CASCADE_WONDER_OUTPUT_USD_PER_1M);

        // No prefix stays bare model ID.
        cfg.model = "muse-ember-1.1".into();
        assert_eq!(
            resolve_spark_escalation_config(&cfg).unwrap().model,
            "muse-spark-1.3"
        );
        assert_eq!(
            resolve_wonder_escalation_config(&cfg).unwrap().model,
            "muse-wonder-1.0"
        );

        // Already on wonder must never downgrade to spark or repeat wonder.
        cfg.model = "org-a/muse-wonder-1.0".into();
        assert!(resolve_spark_escalation_config(&cfg).is_none());
        assert!(resolve_wonder_escalation_config(&cfg).is_none());
    }

    #[test]
    fn aged_scan_triggers_dpi300_and_never_escalates_clean_illegible_scan_to_spark() {
        let scan_sig = sample_signals(0, 0.98);
        let aged_draft = sample_draft(
            PageRoute::VlmImageOnly,
            "제2권 제1호 한국 나비 연구 본문 텍스트입니다.",
            &["illegible_scan"],
            None,
        );

        assert!(!should_trigger_dpi300_retry(
            CascadeMode::Off,
            &scan_sig,
            &aged_draft,
            false
        ));
        assert!(should_trigger_dpi300_retry(
            CascadeMode::Auto,
            &scan_sig,
            &aged_draft,
            false
        ));
        assert!(should_trigger_dpi300_retry(
            CascadeMode::Archival,
            &scan_sig,
            &aged_draft,
            false
        ));
        assert!(should_trigger_dpi300_retry(
            CascadeMode::AgedScan300,
            &scan_sig,
            &aged_draft,
            false
        ));
        assert!(!should_trigger_dpi300_retry(
            CascadeMode::AgedScanWonder,
            &scan_sig,
            &aged_draft,
            true
        ));

        // Deterministic pixel aged_scan_low_contrast triggers 300 DPI retry even without VLM uncertainty_flags!
        let silent_aged = sample_draft(
            PageRoute::VlmImageOnly,
            "제2권 제1호 한국 나비 연구 본문 텍스트입니다.",
            &[],
            None,
        );
        assert!(should_trigger_dpi300_retry(
            CascadeMode::Auto,
            &scan_sig,
            &silent_aged,
            true
        ));
        assert!(should_trigger_dpi300_retry(
            CascadeMode::AgedScan300,
            &scan_sig,
            &silent_aged,
            true
        ));
        assert_eq!(
            select_tier2_escalation(&Tier2TriggerInput {
                mode: CascadeMode::AgedScan300,
                sig: &scan_sig,
                rung_used: Some(RecoveryRung::Rung2SplitStitch),
                draft: &silent_aged,
                tier0_checks: &[],
                dpi300_attempted: true,
                dpi300_still_illegible: true,
                aged_scan_low_contrast: true,
                visually_blank: false,
            }),
            Tier2EscalationTarget::None
        );
        assert_eq!(
            select_tier2_escalation(&Tier2TriggerInput {
                mode: CascadeMode::AgedScanWonder,
                sig: &scan_sig,
                rung_used: Some(RecoveryRung::Attempt0Primary),
                draft: &silent_aged,
                tier0_checks: &[],
                dpi300_attempted: false,
                dpi300_still_illegible: false,
                aged_scan_low_contrast: true,
                visually_blank: false,
            }),
            Tier2EscalationTarget::Wonder200
        );
        // Clean non-aged scan in AgedScanWonder gets zero escalations (even on structural flags).
        let digital_sig = sample_signals(500, 0.05);
        let dense_dig = sample_draft(PageRoute::VlmAnchored, "Table.", &["dense_table"], None);
        assert_eq!(
            select_tier2_escalation(&Tier2TriggerInput {
                mode: CascadeMode::AgedScanWonder,
                sig: &digital_sig,
                rung_used: Some(RecoveryRung::Rung2SplitStitch),
                draft: &dense_dig,
                tier0_checks: &[],
                dpi300_attempted: false,
                dpi300_still_illegible: false,
                aged_scan_low_contrast: false,
                visually_blank: false,
            }),
            Tier2EscalationTarget::None
        );

        // Clean illegible_scan in Auto mode MUST NOT escalate to spark-1.3!
        assert_eq!(
            select_tier2_escalation(&Tier2TriggerInput {
                mode: CascadeMode::Auto,
                sig: &scan_sig,
                rung_used: Some(RecoveryRung::Attempt0Primary),
                draft: &aged_draft,
                tier0_checks: &[],
                dpi300_attempted: true,
                dpi300_still_illegible: true,
                aged_scan_low_contrast: true,
                visually_blank: false,
            }),
            Tier2EscalationTarget::None
        );

        // In Archival mode, still-illegible aged scan after 300 DPI retry escalates directly to wonder-1.0 @ 200 DPI!
        assert_eq!(
            select_tier2_escalation(&Tier2TriggerInput {
                mode: CascadeMode::Archival,
                sig: &scan_sig,
                rung_used: Some(RecoveryRung::Attempt0Primary),
                draft: &aged_draft,
                tier0_checks: &[],
                dpi300_attempted: true,
                dpi300_still_illegible: true,
                aged_scan_low_contrast: true,
                visually_blank: false,
            }),
            Tier2EscalationTarget::Wonder200
        );
    }

    #[test]
    fn structural_flags_recovery_and_tier0_mismatch_escalate_to_spark() {
        let dig_sig = sample_signals(400, 0.1);
        let dense_table = sample_draft(
            PageRoute::VlmAnchored,
            "Summary table prose.",
            &["dense_table"],
            None,
        );
        assert_eq!(
            select_tier2_escalation(&Tier2TriggerInput {
                mode: CascadeMode::Auto,
                sig: &dig_sig,
                rung_used: Some(RecoveryRung::Attempt0Primary),
                draft: &dense_table,
                tier0_checks: &[],
                dpi300_attempted: false,
                dpi300_still_illegible: false,
                aged_scan_low_contrast: false,
                visually_blank: false,
            }),
            Tier2EscalationTarget::Spark150
        );

        let clean = sample_draft(PageRoute::VlmAnchored, "Normal paragraph.", &[], None);
        assert_eq!(
            select_tier2_escalation(&Tier2TriggerInput {
                mode: CascadeMode::Auto,
                sig: &dig_sig,
                rung_used: Some(RecoveryRung::Rung2SplitStitch),
                draft: &clean,
                tier0_checks: &[],
                dpi300_attempted: false,
                dpi300_still_illegible: false,
                aged_scan_low_contrast: false,
                visually_blank: false,
            }),
            Tier2EscalationTarget::Spark150
        );

        let crit_fail = vec![VerifyCheck {
            name: "crit_tok_f1".into(),
            tier: 0,
            passed: false,
            score: Some(0.65),
            threshold: Some(0.99),
            detail: "f1=0.650 missing=[\"$1,240\"] extra=[]".into(),
        }];
        assert_eq!(
            select_tier2_escalation(&Tier2TriggerInput {
                mode: CascadeMode::Auto,
                sig: &dig_sig,
                rung_used: Some(RecoveryRung::Attempt0Primary),
                draft: &clean,
                tier0_checks: &crit_fail,
                dpi300_attempted: false,
                dpi300_still_illegible: false,
                aged_scan_low_contrast: false,
                visually_blank: false,
            }),
            Tier2EscalationTarget::Spark150
        );
    }

    #[test]
    fn escalation_budget_cap_and_acceptance_guards_work_strictly() {
        assert_eq!(max_tier2_escalations(0, 15), 0);
        assert_eq!(max_tier2_escalations(20, 0), 0);
        assert_eq!(max_tier2_escalations(4, 15), 1); // min 1 page if triggered
        assert_eq!(max_tier2_escalations(10, 15), 1);
        assert_eq!(max_tier2_escalations(20, 15), 3);
        assert_eq!(max_tier2_escalations(100, 15), 15);

        let used = AtomicU32::new(0);
        assert!(try_reserve_tier2_escalation_slot(&used, 2));
        assert!(try_reserve_tier2_escalation_slot(&used, 2));
        assert!(!try_reserve_tier2_escalation_slot(&used, 2));
        release_tier2_escalation_slot(&used);
        assert!(try_reserve_tier2_escalation_slot(&used, 2));

        // Tier-1 300 DPI acceptance (>= 80% text length or rescues degraded).
        let orig = sample_draft(
            PageRoute::VlmImageOnly,
            "1234567890",
            &["illegible_scan"],
            None,
        );
        let good_retry = sample_draft(PageRoute::VlmImageOnly, "12345678", &[], None);
        let short_retry = sample_draft(PageRoute::VlmImageOnly, "1234567", &[], None);
        assert!(should_accept_dpi300_retry(&orig, &good_retry));
        assert!(!should_accept_dpi300_retry(&orig, &short_retry));

        let degraded = sample_draft(
            PageRoute::FixedLayoutRaster,
            "",
            &["illegible_scan"],
            Some(DegradedReason::RasterFallback),
        );
        assert!(should_accept_dpi300_retry(&degraded, &good_retry));

        // Tier-2 acceptance rejects worse Tier-0 error count and accepts improvements.
        let fail_check = vec![VerifyCheck {
            name: "crit_tok_f1".into(),
            tier: 0,
            passed: false,
            score: Some(0.70),
            threshold: Some(0.99),
            detail: "missing=[\"2026\"]".into(),
        }];
        let pass_check = vec![VerifyCheck {
            name: "crit_tok_f1".into(),
            tier: 0,
            passed: true,
            score: Some(1.0),
            threshold: Some(0.99),
            detail: "ok".into(),
        }];
        assert!(should_accept_tier2_escalation(
            &orig,
            &fail_check,
            &good_retry,
            &pass_check,
            false,
            false
        ));
        assert!(!should_accept_tier2_escalation(
            &orig,
            &pass_check,
            &good_retry,
            &fail_check,
            false,
            false
        ));
    }
}
