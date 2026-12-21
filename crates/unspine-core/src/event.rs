use serde::{Deserialize, Serialize};

use crate::review::{ReviewItem, VerifyReport};
use crate::types::{BboxPrecision, CostLedger, PageRoute, PageVerifyState, RegionBox};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum JobStatus {
    Queued,
    Running,
    Paused,
    WaitingReview,
    Completed,
    Failed,
    Cancelled,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JobEvent {
    pub seq: u64,
    pub ts_ms: i64,
    pub job_id: String,
    pub page_num: Option<u32>,
    pub revision: u64,
    #[serde(flatten)]
    pub kind: JobEventKind,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", content = "payload", rename_all = "snake_case")]
pub enum JobEventKind {
    JobStarted {
        filename: String,
        total_pages: u32,
        language: String,
    },
    PreflightReady {
        total_pages: u32,
        estimated_native_pages: u32,
        estimated_vlm_pages: u32,
        estimated_cost_usd: f64,
    },
    PageRendered {
        page_num: u32,
        width_px: u32,
        height_px: u32,
        preview_url: String,
    },
    PageRouted {
        page_num: u32,
        route: PageRoute,
        reason: String,
    },
    PageRegionsDetected {
        page_num: u32,
        bbox_precision: BboxPrecision,
        regions: Vec<RegionBox>,
    },
    PageScanProgress {
        page_num: u32,
        progress_pct: u8,
        stage: String,
    },
    PageTranscribed {
        page_num: u32,
        chapter_id: String,
        chapter_title: String,
        html_fragment: String,
        block_count: usize,
        figure_count: usize,
    },
    PageVerified {
        page_num: u32,
        state: PageVerifyState,
        proxy_score: f32,
        char_check_status: String,
        tiers_run: Vec<u8>,
    },
    PageRepairStarted {
        page_num: u32,
        rung: String,
        reason: String,
    },
    RateLimitBackoff {
        provider: String,
        wait_ms: u64,
        concurrency: usize,
    },
    ReviewRequired {
        item: Box<ReviewItem>,
    },
    ReviewResolved {
        review_id: String,
        page_num: u32,
        action: String,
    },
    PageCompleted {
        page_num: u32,
        completed_pages: u32,
        total_pages: u32,
        elapsed_ms: u64,
    },
    BookAssembled {
        chapter_count: usize,
        asset_count: usize,
        epub_size_bytes: u64,
        validation_passed: bool,
    },
    UsageUpdated {
        ledger: CostLedger,
    },
    JobCompleted {
        epub_url: String,
        report: Box<VerifyReport>,
        #[serde(default)]
        dry_run: bool,
    },
    JobFailed {
        message: String,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JobSnapshot {
    pub job_id: String,
    pub batch_id: Option<String>,
    pub filename: String,
    pub status: JobStatus,
    pub total_pages: u32,
    pub completed_pages: u32,
    pub current_page: u32,
    pub pending_reviews: usize,
    pub structure_proxy_score: Option<f32>,
    pub cost_usd: f64,
    pub epub_ready: bool,
    pub error: Option<String>,
    #[serde(default)]
    pub degraded_raster_pages: Vec<u32>,
    #[serde(default)]
    pub intentional_raster_pages: Vec<u32>,
    #[serde(default)]
    pub blank_skipped_pages: Vec<u32>,
    #[serde(default)]
    pub text_layer_fallback_pages: Vec<u32>,
    pub created_at_ms: i64,
    pub updated_at_ms: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BatchSnapshot {
    pub batch_id: String,
    pub jobs: Vec<JobSnapshot>,
}
