//! Privacy-safe closed-schema operational telemetry (`unspine.job_telemetry.v1`).
//!
//! Hard zero-PII contract:
//! - Never records uploaded filenames, document text, book titles, client IPs, cookies, or secrets.
//! - `job_id` is strictly a sanitized random ULID identifier.
//! - `models_used` keys are prefix-stripped bare model names.
//! - `error_code` is a closed static enum slug (never raw `AppError::to_string()`).

use std::collections::BTreeMap;
use std::sync::{LazyLock, Mutex};

use serde::{Deserialize, Serialize};
use unspine_core::{
    AppError, CostLedger, JobStatus, PageDraft, PageRoute, ReviewItem, ReviewStatus,
};

/// Closed schema identifier for per-job operational telemetry events.
pub const TELEMETRY_SCHEMA_V1: &str = "unspine.job_telemetry.v1";

/// Closed schema identifier for zero-PII preflight PDF safety rejection telemetry events.
pub const PREFLIGHT_REJECT_SCHEMA_V1: &str = "unspine.preflight_reject.v1";

static PREFLIGHT_REJECT_COUNTERS: LazyLock<Mutex<BTreeMap<&'static str, u64>>> =
    LazyLock::new(|| Mutex::new(BTreeMap::new()));

/// Closed-schema zero-PII telemetry event emitted whenever PDF safety preflight rejects a file.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct PreflightRejectTelemetryEventV1 {
    pub schema: String,
    pub preflight_reject_reason: String,
    pub count_for_reason: u64,
    pub total_rejections: u64,
}

/// Classify a `pdf_safety_rejected:` `AppError` into a closed static zero-PII reason code
/// (`"stream_size"`, `"q_stack"`, `"text_ops"`, `"mediabox"`, `"form_cycle"`, `"form_depth"`,
/// `"form_invocations"`, `"page_tree"`, or `"other"`). Returns `None` for non-preflight errors.
pub fn classify_preflight_reject_reason(err: &AppError) -> Option<&'static str> {
    let AppError::InvalidPdf(msg) = err else {
        return None;
    };
    let rest = msg.strip_prefix("pdf_safety_rejected:")?.trim();
    if rest.contains("graphics state stack depth") {
        Some("q_stack")
    } else if rest.contains("operator count exceeds") {
        Some("text_ops")
    } else if rest.contains("dimensions (") && rest.contains("exceed safety limit") {
        Some("mediabox")
    } else if rest.contains("cyclic Form XObject") {
        Some("form_cycle")
    } else if rest.contains("Form XObject nesting depth") {
        Some("form_depth")
    } else if rest.contains("Form XObject invocation count")
        || rest.contains("distinct Form XObject count")
    {
        Some("form_invocations")
    } else if rest.contains("content stream exceeds")
        || rest.contains("content streams exceed")
        || rest.contains("content stream parts")
        || rest.contains("Form XObject stream exceeds")
        || rest.contains("compressed object or stream exceeds")
    {
        Some("stream_size")
    } else if rest.contains("cyclic or over-deep object/page references") {
        Some("page_tree")
    } else {
        Some("other")
    }
}

/// Increment process-wide zero-PII preflight rejection counters and emit one single-line
/// structured JSON event on target `"unspine_telemetry"`.
pub fn record_preflight_rejection(reason: &'static str) -> PreflightRejectTelemetryEventV1 {
    let (count_for_reason, total_rejections) = {
        let mut map = PREFLIGHT_REJECT_COUNTERS
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let entry = map.entry(reason).or_insert(0);
        *entry = entry.saturating_add(1);
        let c = *entry;
        let total = map.values().copied().fold(0u64, u64::saturating_add);
        (c, total)
    };
    let event = PreflightRejectTelemetryEventV1 {
        schema: PREFLIGHT_REJECT_SCHEMA_V1.to_string(),
        preflight_reject_reason: reason.to_string(),
        count_for_reason,
        total_rejections,
    };
    let json = serde_json::to_string(&event).unwrap_or_else(|_| {
        format!(
            "{{\"schema\":\"{PREFLIGHT_REJECT_SCHEMA_V1}\",\"preflight_reject_reason\":\"{reason}\",\"count_for_reason\":{count_for_reason},\"total_rejections\":{total_rejections}}}"
        )
    });
    #[cfg(test)]
    tracing::callsite::rebuild_interest_cache();
    tracing::info!(target: "unspine_telemetry", "{json}");
    event
}

/// Snapshot of zero-PII preflight rejection counts keyed by static reason code.
#[cfg_attr(not(test), allow(dead_code))]
pub fn preflight_rejection_counts() -> BTreeMap<String, u64> {
    let map = PREFLIGHT_REJECT_COUNTERS
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    map.iter().map(|(&k, &v)| (k.to_string(), v)).collect()
}

/// Terminal job state reported in `unspine.job_telemetry.v1`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TelemetryJobStatus {
    Completed,
    Failed,
    Cancelled,
    WaitingReview,
}

impl TelemetryJobStatus {
    pub fn from_job_status(status: JobStatus) -> Option<Self> {
        match status {
            JobStatus::Completed => Some(Self::Completed),
            JobStatus::Failed => Some(Self::Failed),
            JobStatus::Cancelled => Some(Self::Cancelled),
            JobStatus::WaitingReview => Some(Self::WaitingReview),
            JobStatus::Queued | JobStatus::Running | JobStatus::Paused => None,
        }
    }
}

/// Closed static error-code taxonomy — never embeds raw error text, filenames, or paths.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TelemetryErrorCode {
    InvalidPdf,
    InvalidBbox,
    BudgetCapHit,
    RateLimited,
    ProviderAuth,
    ProviderUnavailable,
    TokenBudgetExhausted,
    VlmInvalidOutput,
    SlotViolation,
    StaleRevision,
    HumanLocked,
    CriticalCannotAutoApprove,
    RenderTimeout,
    EpubError,
    EvalError,
    ConfigError,
    IoError,
    Cancelled,
    InternalError,
}

impl TelemetryErrorCode {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::InvalidPdf => "invalid_pdf",
            Self::InvalidBbox => "invalid_bbox",
            Self::BudgetCapHit => "budget_cap_hit",
            Self::RateLimited => "rate_limited",
            Self::ProviderAuth => "provider_auth",
            Self::ProviderUnavailable => "provider_unavailable",
            Self::TokenBudgetExhausted => "token_budget_exhausted",
            Self::VlmInvalidOutput => "vlm_invalid_output",
            Self::SlotViolation => "slot_violation",
            Self::StaleRevision => "stale_revision",
            Self::HumanLocked => "human_locked",
            Self::CriticalCannotAutoApprove => "critical_cannot_auto_approve",
            Self::RenderTimeout => "render_timeout",
            Self::EpubError => "epub_error",
            Self::EvalError => "eval_error",
            Self::ConfigError => "config_error",
            Self::IoError => "io_error",
            Self::Cancelled => "cancelled",
            Self::InternalError => "internal_error",
        }
    }
}

/// Map any `AppError` to a closed static `TelemetryErrorCode` without inspecting or retaining PII.
pub fn classify_app_error(err: &AppError) -> TelemetryErrorCode {
    match err {
        AppError::InvalidPdf(msg) => {
            if msg.contains("timed out") {
                TelemetryErrorCode::RenderTimeout
            } else {
                TelemetryErrorCode::InvalidPdf
            }
        }
        AppError::InvalidBbox(_) => TelemetryErrorCode::InvalidBbox,
        AppError::BudgetCapHit { .. } => TelemetryErrorCode::BudgetCapHit,
        AppError::RateLimited { .. } => TelemetryErrorCode::RateLimited,
        AppError::NonRetryable { status, .. } => match status {
            401 | 403 => TelemetryErrorCode::ProviderAuth,
            402 => TelemetryErrorCode::BudgetCapHit,
            429 => TelemetryErrorCode::RateLimited,
            500..=599 => TelemetryErrorCode::ProviderUnavailable,
            _ => TelemetryErrorCode::InternalError,
        },
        AppError::Transient(_) => TelemetryErrorCode::ProviderUnavailable,
        AppError::TokenBudgetExhausted { .. } => TelemetryErrorCode::TokenBudgetExhausted,
        AppError::VlmInvalidOutput { .. } => TelemetryErrorCode::VlmInvalidOutput,
        AppError::SlotViolation { .. } => TelemetryErrorCode::SlotViolation,
        AppError::StaleRevision { .. } => TelemetryErrorCode::StaleRevision,
        AppError::HumanLocked { .. } => TelemetryErrorCode::HumanLocked,
        AppError::CriticalCannotAutoApprove { .. } => TelemetryErrorCode::CriticalCannotAutoApprove,
        AppError::Epub(_) => TelemetryErrorCode::EpubError,
        AppError::Eval(_) => TelemetryErrorCode::EvalError,
        AppError::Config(_) => TelemetryErrorCode::ConfigError,
        AppError::Io(_) => TelemetryErrorCode::IoError,
        AppError::Other(msg) => {
            let lower = msg.to_ascii_lowercase();
            if lower.contains("cancelled") {
                TelemetryErrorCode::Cancelled
            } else if lower.contains("timed out") || lower.contains("timeout") {
                TelemetryErrorCode::RenderTimeout
            } else {
                TelemetryErrorCode::InternalError
            }
        }
    }
}

/// Per-model aggregated token, call, cache, and cost metrics (keyed by bare model name).
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct ModelUsageTelemetry {
    pub calls: u32,
    pub cache_hits: u32,
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub reasoning_tokens: u64,
    pub cost_usd: f64,
}

/// Recovery / escalation counters for a conversion job.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct EscalationCounts {
    pub budget_or_flip: u32,
    pub tile_splits: u32,
    pub supervisor: u32,
    pub native_fallbacks: u32,
    pub raster_fallbacks: u32,
    pub total: u32,
}

/// Per-stage wall-clock latency breakdown in milliseconds.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct StageLatenciesMs {
    pub inspect_ms: u64,
    pub render_ms: u64,
    pub vlm_ms: u64,
    pub pack_ms: u64,
    pub total_ms: u64,
}

/// Closed-schema zero-PII operational telemetry record emitted once per terminal job state.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct JobTelemetryEventV1 {
    pub schema: String,
    pub job_id: String,
    pub status: TelemetryJobStatus,
    pub total_pages: u32,
    pub pages_by_route: BTreeMap<String, u32>,
    pub models_used: BTreeMap<String, ModelUsageTelemetry>,
    pub escalations: EscalationCounts,
    pub cost_usd: f64,
    pub stage_latencies_ms: StageLatenciesMs,
    pub error_code: Option<TelemetryErrorCode>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preflight_reject_reason: Option<String>,
    pub review_requests: u32,
    pub auto_resolved_reviews: u32,
    #[serde(default)]
    pub fusion_pages_applied: u32,
    #[serde(default)]
    pub fusion_pages_rejected_untrusted: u32,
    #[serde(default)]
    pub fusion_char_edits: u32,
}

/// Strip provider/account namespace prefixes (e.g. `org/sub/model-v1` -> `model-v1`)
/// and reject whitespace/control characters so internal account identifiers never leak.
pub fn strip_model_prefix(model: &str) -> String {
    let trimmed = model.trim();
    let bare = trimmed
        .rsplit_once('/')
        .map(|(_, tail)| tail.trim())
        .filter(|s| !s.is_empty())
        .unwrap_or(trimmed);
    let sanitized: String = bare
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | ':'))
        .take(64)
        .collect();
    if sanitized.is_empty() {
        "unknown".to_string()
    } else {
        sanitized
    }
}

/// Sanitize `job_id` to strictly random-ULID-safe ASCII tokens (`[a-zA-Z0-9_-]`, max 64 chars).
pub fn sanitize_job_id(job_id: &str) -> String {
    let clean: String = job_id
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-'))
        .take(64)
        .collect();
    if clean.is_empty() {
        "job_unknown".to_string()
    } else {
        clean
    }
}

/// Closed static route slug for `pages_by_route`.
pub const fn route_slug(route: PageRoute) -> &'static str {
    match route {
        PageRoute::NativeFastPath => "native_fast_path",
        PageRoute::VlmAnchored => "vlm_anchored",
        PageRoute::VlmImageOnly => "vlm_image_only",
        PageRoute::NativePlusVlmRegion => "native_plus_vlm_region",
        PageRoute::FixedLayoutRaster => "fixed_layout_raster",
        PageRoute::SkipBlank => "skip_blank",
    }
}

fn round_usd_6(v: f64) -> f64 {
    if !v.is_finite() || v <= 0.0 {
        0.0
    } else {
        (v * 1_000_000.0).round() / 1_000_000.0
    }
}

/// Assemble a closed-schema `JobTelemetryEventV1` from safe operational counters only.
#[allow(clippy::too_many_arguments)]
pub fn build_job_telemetry(
    job_id: &str,
    status: TelemetryJobStatus,
    total_pages: u32,
    drafts: &[PageDraft],
    ledger: &CostLedger,
    escalations: EscalationCounts,
    stage_latencies_ms: StageLatenciesMs,
    error_code: Option<TelemetryErrorCode>,
    reviews: &BTreeMap<String, ReviewItem>,
    suppressed_auto_reviews: u32,
) -> JobTelemetryEventV1 {
    let mut pages_by_route: BTreeMap<String, u32> = BTreeMap::new();
    for draft in drafts {
        *pages_by_route
            .entry(route_slug(draft.route).to_string())
            .or_insert(0) += 1;
    }

    let mut models_used: BTreeMap<String, ModelUsageTelemetry> = BTreeMap::new();
    for entry in &ledger.entries {
        if entry.model.trim().is_empty() && entry.calls == 0 && entry.cached_tokens == 0 {
            continue;
        }
        let bare = strip_model_prefix(&entry.model);
        let slot = models_used.entry(bare).or_default();
        slot.calls = slot.calls.saturating_add(entry.calls);
        if entry.calls == 0 && entry.cached_tokens > 0 {
            slot.cache_hits = slot.cache_hits.saturating_add(1);
        }
        slot.input_tokens = slot.input_tokens.saturating_add(entry.input_tokens);
        slot.output_tokens = slot.output_tokens.saturating_add(entry.output_tokens);
        slot.reasoning_tokens = slot.reasoning_tokens.saturating_add(entry.reasoning_tokens);
        slot.cost_usd = round_usd_6(slot.cost_usd + entry.estimated_usd.max(0.0));
    }

    let auto_resolved_in_map = reviews
        .values()
        .filter(|r| {
            matches!(
                &r.status,
                ReviewStatus::Resolved { by, .. } if by == "auto_rule"
            )
        })
        .count() as u32;
    let review_requests = (reviews.len() as u32).saturating_add(suppressed_auto_reviews);
    let auto_resolved_reviews = auto_resolved_in_map.saturating_add(suppressed_auto_reviews);

    JobTelemetryEventV1 {
        schema: TELEMETRY_SCHEMA_V1.to_string(),
        job_id: sanitize_job_id(job_id),
        status,
        total_pages,
        pages_by_route,
        models_used,
        escalations,
        cost_usd: round_usd_6(ledger.total_usd),
        stage_latencies_ms,
        error_code,
        preflight_reject_reason: None,
        review_requests,
        auto_resolved_reviews,
        fusion_pages_applied: 0,
        fusion_pages_rejected_untrusted: 0,
        fusion_char_edits: 0,
    }
}

/// Emit one single-line structured JSON event on target `"unspine_telemetry"` and return the JSON.
pub fn emit_job_telemetry(event: &JobTelemetryEventV1) -> String {
    let json = serde_json::to_string(event).unwrap_or_else(|_| {
        format!(
            "{{\"schema\":\"{TELEMETRY_SCHEMA_V1}\",\"job_id\":\"{}\",\"status\":\"failed\",\"error_code\":\"internal_error\"}}",
            sanitize_job_id(&event.job_id)
        )
    });
    #[cfg(test)]
    tracing::callsite::rebuild_interest_cache();
    tracing::info!(target: "unspine_telemetry", "{json}");
    json
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io;
    use std::sync::{Arc, Mutex};
    use tracing::Subscriber;
    use tracing::instrument::WithSubscriber;
    use tracing_subscriber::fmt::MakeWriter;
    use unspine_core::{AppConfig, CostEntry, DecisionsProviderKind, HitlMode};

    use crate::engine_api::{EngineHandle, JobUploadOptions, UploadedPdf};
    use crate::pipeline::{PipelineEngine, build_minimal_fallback_pdf};

    #[derive(Clone, Default)]
    struct SharedBufWriter {
        buf: Arc<Mutex<Vec<u8>>>,
    }

    impl SharedBufWriter {
        fn contents(&self) -> String {
            let guard = self.buf.lock().expect("buf lock");
            String::from_utf8_lossy(&guard).into_owned()
        }
    }

    struct LockedWriter(Arc<Mutex<Vec<u8>>>);

    impl io::Write for LockedWriter {
        fn write(&mut self, data: &[u8]) -> io::Result<usize> {
            self.0.lock().expect("buf lock").extend_from_slice(data);
            Ok(data.len())
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    impl<'a> MakeWriter<'a> for SharedBufWriter {
        type Writer = LockedWriter;
        fn make_writer(&'a self) -> Self::Writer {
            LockedWriter(Arc::clone(&self.buf))
        }
    }

    fn build_capturing_subscriber(writer: SharedBufWriter) -> impl Subscriber + Send + Sync {
        tracing_subscriber::fmt()
            .with_ansi(false)
            .with_target(true)
            .with_max_level(tracing::Level::DEBUG)
            .with_writer(writer)
            .finish()
    }

    #[test]
    fn strip_model_prefix_and_error_classification_strip_all_namespaces_and_raw_text() {
        assert_eq!(strip_model_prefix("acct-9/ember-1.1"), "ember-1.1");
        assert_eq!(strip_model_prefix("org/team/spark-1.3"), "spark-1.3");
        assert_eq!(strip_model_prefix("d1.3-ultra"), "d1.3-ultra");
        assert_eq!(strip_model_prefix("   "), "unknown");

        let err = AppError::InvalidPdf(
            "file 'SECRET_CLIENT_FILENAME_999.pdf' failed with CONFIDENTIAL_PII_TOKEN_XYZ".into(),
        );
        let code = classify_app_error(&err);
        assert_eq!(code, TelemetryErrorCode::InvalidPdf);
        assert_eq!(code.as_str(), "invalid_pdf");

        let mut ledger = CostLedger::default();
        ledger.record(CostEntry {
            provider: "openai_compat_vlm".into(),
            model: "tenant-prod/vision-fast-1.1".into(),
            stage: "vlm_primary".into(),
            calls: 2,
            input_tokens: 1200,
            output_tokens: 300,
            reasoning_tokens: 40,
            cached_tokens: 0,
            estimated_usd: 0.0042,
        });
        ledger.record(CostEntry {
            provider: "openai_compat_vlm".into(),
            model: "tenant-prod/vision-fast-1.1".into(),
            stage: "vlm_primary".into(),
            calls: 0,
            input_tokens: 600,
            output_tokens: 0,
            reasoning_tokens: 0,
            cached_tokens: 600,
            estimated_usd: 0.0,
        });

        let ev = build_job_telemetry(
            "job_01testulid000000000000000",
            TelemetryJobStatus::Completed,
            3,
            &[],
            &ledger,
            EscalationCounts {
                tile_splits: 1,
                total: 1,
                ..Default::default()
            },
            StageLatenciesMs {
                inspect_ms: 10,
                render_ms: 20,
                vlm_ms: 30,
                pack_ms: 40,
                total_ms: 100,
            },
            None,
            &BTreeMap::new(),
            0,
        );
        assert!(ev.models_used.contains_key("vision-fast-1.1"));
        assert!(!ev.models_used.contains_key("tenant-prod/vision-fast-1.1"));
        assert_eq!(ev.models_used["vision-fast-1.1"].calls, 2);
        assert_eq!(ev.models_used["vision-fast-1.1"].cache_hits, 1);

        let serialized = serde_json::to_string(&ev).expect("serialize");
        assert!(!serialized.contains("tenant-prod"));
        let roundtrip: JobTelemetryEventV1 =
            serde_json::from_str(&serialized).expect("strict closed-schema deserialize");
        assert_eq!(roundtrip, ev);
    }

    #[tokio::test]
    async fn privacy_canary_emits_zero_pii_across_completed_failed_and_budget_disk() {
        const SENTINEL_FILENAME: &str = "SECRET_CLIENT_FILENAME_999.pdf";
        const SENTINEL_TEXT: &str = "CONFIDENTIAL_PII_TOKEN_XYZ";
        const SENTINEL_IP: &str = "203.0.113.42";

        let tmp = tempfile::tempdir().expect("tempdir");
        let jobs_dir = tmp.path().join("jobs");
        let mut cfg = AppConfig::default();
        cfg.server.data_dir = jobs_dir.to_string_lossy().into_owned();
        cfg.cache_dir = tmp.path().join("cache").to_string_lossy().into_owned();
        // Allow the corrupt-PDF test case to reach `run_job` (inspect_pdf error path).
        cfg.server.max_pages_per_pdf = 0;
        cfg.decisions.provider = DecisionsProviderKind::None;
        cfg.hitl_mode = HitlMode::Auto;

        let writer = SharedBufWriter::default();
        let subscriber = build_capturing_subscriber(writer.clone());
        let dispatch = tracing::Dispatch::new(subscriber);

        let engine = PipelineEngine::new(cfg).expect("engine");
        let valid_pdf = build_minimal_fallback_pdf(SENTINEL_TEXT);

        // 1. Run a full live-path job with sentinel filename, sentinel PDF body, and sentinel IP.
        let batch = engine
            .submit_files_for_client(
                vec![UploadedPdf {
                    filename: SENTINEL_FILENAME.to_string(),
                    bytes: valid_pdf,
                }],
                false,
                SENTINEL_IP,
                JobUploadOptions::default(),
            )
            .with_subscriber(dispatch.clone())
            .await
            .expect("submit valid sentinel job");
        let ok_job_id = batch.jobs[0].job_id.clone();

        let deadline = tokio::time::Instant::now() + std::time::Duration::from_secs(30);
        loop {
            let snap = engine.get_job(&ok_job_id).await.expect("get job");
            if matches!(
                snap.status,
                JobStatus::Completed | JobStatus::WaitingReview | JobStatus::Failed
            ) {
                break;
            }
            assert!(
                tokio::time::Instant::now() < deadline,
                "sentinel job did not finish in time"
            );
            tokio::time::sleep(std::time::Duration::from_millis(40)).await;
        }

        // 2. Also exercise a failing job (corrupt PDF after admission -> inspect_pdf failure)
        // with the exact same sentinel filename + body + IP to prove error logs never leak filename/text.
        let bad_pdf_bytes =
            format!("%PDF-1.4\n%% {SENTINEL_TEXT}\ncorrupt xref %%EOF\n").into_bytes();
        let fail_batch = engine
            .submit_files_for_client(
                vec![UploadedPdf {
                    filename: SENTINEL_FILENAME.to_string(),
                    bytes: bad_pdf_bytes,
                }],
                false,
                SENTINEL_IP,
                JobUploadOptions::default(),
            )
            .with_subscriber(dispatch.clone())
            .await
            .expect("submit corrupt sentinel job");
        let fail_job_id = fail_batch.jobs[0].job_id.clone();
        let deadline = tokio::time::Instant::now() + std::time::Duration::from_secs(30);
        loop {
            let snap = engine.get_job(&fail_job_id).await.expect("get fail job");
            if matches!(snap.status, JobStatus::Failed | JobStatus::Completed) {
                break;
            }
            assert!(
                tokio::time::Instant::now() < deadline,
                "failing sentinel job did not finish in time"
            );
            tokio::time::sleep(std::time::Duration::from_millis(40)).await;
        }
        // Small grace period for post-run telemetry flush.
        tokio::time::sleep(std::time::Duration::from_millis(80)).await;

        let captured = writer.contents();
        let telemetry_events: Vec<JobTelemetryEventV1> = captured
            .lines()
            .filter(|l| l.contains("unspine_telemetry"))
            .filter_map(|l| {
                let start = l.find('{')?;
                serde_json::from_str::<JobTelemetryEventV1>(&l[start..]).ok()
            })
            .collect();

        assert!(
            telemetry_events.len() >= 2,
            "expected >= 2 closed-schema telemetry events (ok + failed), got {} in:\n{captured}",
            telemetry_events.len()
        );
        assert!(
            telemetry_events
                .iter()
                .any(|e| e.job_id == ok_job_id && e.schema == TELEMETRY_SCHEMA_V1),
            "missing telemetry event for completed sentinel job: {telemetry_events:?}"
        );
        assert!(
            telemetry_events.iter().any(|e| {
                e.job_id == fail_job_id
                    && e.status == TelemetryJobStatus::Failed
                    && e.error_code.is_some()
            }),
            "missing failed telemetry event with static error_code: {telemetry_events:?}"
        );

        // HARD ZERO-PII ASSERTIONS across ALL captured logs & telemetry JSON:
        assert!(
            !captured.contains(SENTINEL_FILENAME),
            "PRIVACY LEAK: filename appeared in logs/telemetry:\n{captured}"
        );
        assert!(
            !captured.contains(SENTINEL_TEXT),
            "PRIVACY LEAK: document content appeared in logs/telemetry:\n{captured}"
        );
        assert!(
            !captured.contains(SENTINEL_IP),
            "PRIVACY LEAK: client IP appeared in logs/telemetry:\n{captured}"
        );

        // Also assert daily_budget.json on disk stores ZERO plaintext client IPs.
        let budget_path = jobs_dir.join("daily_budget.json");
        if let Ok(budget_raw) = std::fs::read_to_string(&budget_path) {
            assert!(
                !budget_raw.contains(SENTINEL_IP),
                "PRIVACY LEAK: raw client IP persisted in daily_budget.json:\n{budget_raw}"
            );
        }
    }

    #[test]
    fn preflight_reject_reason_telemetry_maps_all_safety_variants_with_zero_pii() {
        use unspine_pdf::PdfSafetyError;

        let variants = [
            PdfSafetyError::ContentStreamTooLarge {
                page: 1,
                limit_bytes: 4 * 1024 * 1024,
            },
            PdfSafetyError::DocumentContentTooLarge {
                limit_bytes: 64 * 1024 * 1024,
            },
            PdfSafetyError::TooManyContentStreams {
                page: 1,
                count: 5000,
                limit: 4096,
            },
            PdfSafetyError::FormStreamTooLarge {
                page: 1,
                limit_bytes: 16 * 1024 * 1024,
            },
            PdfSafetyError::DecompressionBomb {
                detail: "SECRET_FILENAME.pdf exceeded cap".into(),
            },
            PdfSafetyError::GStateStackTooDeep {
                page: 2,
                depth: 200,
                limit: 128,
            },
            PdfSafetyError::TooManyOperators {
                page: 3,
                limit: 500_000,
            },
            PdfSafetyError::TooManyTextOperators {
                page: 3,
                limit: 200_000,
            },
            PdfSafetyError::GiantPageBox {
                page: 4,
                box_name: "MediaBox",
                width_pt: 50_000,
                height_pt: 50_000,
            },
            PdfSafetyError::CyclicFormXObject { page: 5 },
            PdfSafetyError::FormXObjectTooDeep { page: 6, limit: 24 },
            PdfSafetyError::TooManyDistinctFormXObjects {
                page: 7,
                limit: 8192,
            },
            PdfSafetyError::TooManyFormXObjects {
                page: 7,
                limit: 100_000,
            },
            PdfSafetyError::TooManyNestedFormXObjects {
                page: 7,
                limit: 100_000,
            },
            PdfSafetyError::InvalidPageTree,
        ];

        for variant in variants {
            let expected = variant.reason_code();
            let app_err = AppError::from(variant);
            let classified = classify_preflight_reject_reason(&app_err);
            assert_eq!(classified, Some(expected), "mismatch for {app_err}");
        }
        assert_eq!(
            classify_preflight_reject_reason(&AppError::InvalidPdf("normal corrupt pdf".into())),
            None
        );

        // Verify counter increments and emits closed-schema zero-PII JSON event.
        let writer = SharedBufWriter::default();
        let subscriber = build_capturing_subscriber(writer.clone());
        let dispatch = tracing::Dispatch::new(subscriber);
        let before = preflight_rejection_counts()
            .get("q_stack")
            .copied()
            .unwrap_or(0);
        let ev = tracing::dispatcher::with_default(&dispatch, || {
            record_preflight_rejection("q_stack")
        });
        assert_eq!(ev.schema, PREFLIGHT_REJECT_SCHEMA_V1);
        assert_eq!(ev.preflight_reject_reason, "q_stack");
        assert_eq!(ev.count_for_reason, before + 1);
        assert!(ev.total_rejections >= ev.count_for_reason);

        let captured = writer.contents();
        let parsed_events: Vec<PreflightRejectTelemetryEventV1> = captured
            .lines()
            .filter(|l| l.contains("unspine_telemetry") && l.contains(PREFLIGHT_REJECT_SCHEMA_V1))
            .filter_map(|l| {
                let start = l.find('{')?;
                serde_json::from_str::<PreflightRejectTelemetryEventV1>(&l[start..]).ok()
            })
            .collect();
        assert_eq!(parsed_events.len(), 1, "captured={captured}");
        assert_eq!(parsed_events[0].preflight_reject_reason, "q_stack");
        assert!(!captured.contains("SECRET_FILENAME"));
    }
}
