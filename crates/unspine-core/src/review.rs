use serde::{Deserialize, Serialize};

use crate::types::{DegradedReason, NormBox, PageVerifyState};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum ReviewSeverity {
    Info,
    Warn,
    Critical,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ReviewPhase {
    Page,
    WholeBook,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ReviewKind {
    FigureCrop,
    LowConfCjk,
    TableVsImage,
    ReadingOrder,
    ChapterBreak,
    EquationFallback,
    Tier0Mismatch,
    DamagedScan,
    LengthExhausted,
    RepetitionLoop,
    CrossPageCoherence,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ReviewActionKind {
    Approve,
    KeepAsImage,
    CropOverride,
    EditText,
    MarkChapterStart,
    SkipRegion,
    AutoApproveRest,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum ReviewAction {
    Approve,
    KeepAsImage {
        bbox: Option<NormBox>,
        caption_text: Option<String>,
        alt_text: Option<String>,
    },
    CropOverride {
        bbox: NormBox,
        pad_px: Option<u32>,
    },
    EditText {
        content: String,
        #[serde(default = "default_true")]
        re_verify_tier0: bool,
    },
    MarkChapterStart {
        title: String,
        #[serde(default = "default_level")]
        level: u8,
    },
    SkipRegion {
        reason: String,
    },
    AutoApproveRest {
        auto_rule_key: String,
        #[serde(default)]
        min_fidelity_floor: Option<f32>,
    },
}

fn default_true() -> bool {
    true
}
fn default_level() -> u8 {
    1
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum ReviewStatus {
    Pending,
    Resolved {
        by: String,
        action: ReviewActionKind,
        at_ms: i64,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VerifyCheck {
    pub name: String,
    pub tier: u8,
    pub passed: bool,
    pub score: Option<f32>,
    pub threshold: Option<f32>,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReviewItem {
    pub review_id: String,
    pub job_id: String,
    pub phase: ReviewPhase,
    pub page_num: u32,
    pub affected_pages: Vec<u32>,
    pub region_id: Option<String>,
    pub expected_revision: u64,
    pub kind: ReviewKind,
    pub severity: ReviewSeverity,
    pub auto_rule_key: String,
    pub confidence: Option<f32>,
    pub reason_short: String,
    pub bbox: Option<NormBox>,
    pub context_bbox: Option<NormBox>,
    pub proposed_text: Option<String>,
    pub diff_before: Option<String>,
    pub diff_after: Option<String>,
    pub recommended_action: ReviewActionKind,
    pub allowed_actions: Vec<ReviewActionKind>,
    pub tier_evidence: Vec<VerifyCheck>,
    pub status: ReviewStatus,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PageVerifySummary {
    pub page_num: u32,
    pub revision: u64,
    pub state: PageVerifyState,
    pub human_locked: bool,
    pub proxy_score: f32,
    pub char_check_basis: String,
    pub attempts: u8,
    pub checks: Vec<VerifyCheck>,
    /// Zero-cost deterministic pixel-statistics advisory: 0-char scan exhibits aged/degraded
    /// paper darkening, yellowing, low contrast, or shattered/speckled ink strokes.
    #[serde(default)]
    pub aged_scan_low_contrast: bool,
    /// Zero-cost diagnostic advisory: page has `>= 10%` Han and both Traditional-only and
    /// Simplified-only Han characters (`>= 2` each, excluding Japanese Kana pages).
    #[serde(default)]
    pub tc_sc_mixed_warning: bool,
    /// Zero-cost diagnostic advisory: VLM `repetition_loop` triggered fallback on this page.
    #[serde(default)]
    pub repetition_loop_fallback: bool,
    /// Zero-cost diagnostic advisory: trusted digital page where VLM char count / native visible
    /// char count is `< 0.85` or `> 1.25` (when native `>= 100` chars).
    #[serde(default)]
    pub low_text_coverage: bool,
    /// Zero-cost diagnostic advisory: page exhibits a mid-word or mid-sentence non-prose splice
    /// (e.g., journal submission strip, folio, running header, or metadata box inserted between
    /// broken prose fragments or prepended onto a continuing fragment).
    #[serde(default)]
    pub mid_word_splice_warning: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum EpubCheckStatus {
    Passed,
    Failed { errors: usize, warnings: usize },
    SkippedNotInstalled,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DegradedPage {
    pub page_num: u32,
    pub reason: DegradedReason,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct TierCostBreakdown {
    pub planning_usd: f64,
    pub transcription_usd: f64,
    pub verification_usd: f64,
    pub escalation_usd: f64,
    pub total_usd: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VerifyReport {
    pub schema_version: u8,
    pub job_id: String,
    pub is_proxy_score: bool,
    pub structure_proxy_score: f32,
    pub ground_truth_basis: String,
    pub pages: Vec<PageVerifySummary>,
    pub slot_ledger_ok: bool,
    pub orphan_placeholders: usize,
    pub orphan_assets: usize,
    pub epub_tier_a_passed: bool,
    pub epubcheck_status: EpubCheckStatus,
    pub degraded_pages: Vec<DegradedPage>,
    #[serde(default)]
    pub degraded_raster_pages: Vec<u32>,
    #[serde(default)]
    pub intentional_raster_pages: Vec<u32>,
    #[serde(default)]
    pub blank_skipped_pages: Vec<u32>,
    #[serde(default)]
    pub text_layer_fallback_pages: Vec<u32>,
    pub cost_by_tier_usd: TierCostBreakdown,
    #[serde(default)]
    pub fusion_pages_applied: u32,
    #[serde(default)]
    pub fusion_pages_rejected_untrusted: u32,
    #[serde(default)]
    pub fusion_char_edits: u32,
    #[serde(default)]
    pub cascade_dpi300_retries: u32,
    #[serde(default)]
    pub cascade_spark_escalations: u32,
    #[serde(default)]
    pub cascade_wonder_escalations: u32,
    #[serde(default)]
    pub cascade_accepted: u32,
    #[serde(default)]
    pub aged_scan_low_contrast_pages: Vec<u32>,
    #[serde(default)]
    pub tc_sc_mixed_warning_pages: Vec<u32>,
    #[serde(default)]
    pub repetition_loop_fallback_pages: Vec<u32>,
    #[serde(default)]
    pub low_text_coverage_pages: Vec<u32>,
    #[serde(default)]
    pub mid_word_splice_warning_pages: Vec<u32>,
    pub caveats: Vec<String>,
}
