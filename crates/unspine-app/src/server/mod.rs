//! Axum 0.8 visual Web Studio server & embedded static assets.

pub mod guard;
mod handlers;
#[cfg(test)]
mod rules_chat_tests;
pub mod telemetry;

use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Instant;

use axum::Router;
use axum::body::Body;
use axum::extract::{DefaultBodyLimit, MatchedPath, Request, State};
use axum::http::header::{
    CACHE_CONTROL, CONTENT_SECURITY_POLICY, CONTENT_TYPE, HOST, HeaderName, ORIGIN,
    REFERRER_POLICY, STRICT_TRANSPORT_SECURITY, X_CONTENT_TYPE_OPTIONS, X_FRAME_OPTIONS,
};
use axum::http::{HeaderValue, Method, StatusCode, Uri};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post, put};
use rust_embed::RustEmbed;
use tokio::sync::watch;
use tower_http::cors::{AllowOrigin, CorsLayer};

use crate::engine_api::EngineHandle;

const MAX_UPLOAD_BYTES: usize = 250 * 1024 * 1024;
const MAX_RULES_BODY_BYTES: usize = 64 * 1024;

#[derive(RustEmbed)]
#[folder = "web/"]
struct WebAssets;

#[cfg_attr(not(test), allow(dead_code))]
pub fn build_router(engine: Arc<dyn EngineHandle>) -> Router {
    build_router_with_body_limit(engine, MAX_UPLOAD_BYTES)
}

fn is_loopback_origin(origin: &HeaderValue) -> bool {
    let Ok(s) = origin.to_str() else {
        return false;
    };
    let Ok(uri) = s.parse::<Uri>() else {
        return false;
    };
    if uri.scheme_str() != Some("http") {
        return false;
    }
    let Some(host) = uri.host() else {
        return false;
    };
    matches!(host, "localhost" | "127.0.0.1" | "::1" | "[::1]")
}

pub fn build_router_with_body_limit(
    engine: Arc<dyn EngineHandle>,
    max_body_bytes: usize,
) -> Router {
    build_router_with_body_limit_and_shutdown(engine, max_body_bytes, None)
}

pub fn build_router_with_body_limit_and_shutdown(
    engine: Arc<dyn EngineHandle>,
    max_body_bytes: usize,
    shutdown_rx: Option<watch::Receiver<bool>>,
) -> Router {
    let cors = CorsLayer::new()
        .allow_origin(AllowOrigin::predicate(|origin, _req| {
            is_loopback_origin(origin)
        }))
        .allow_methods([
            Method::GET,
            Method::POST,
            Method::PUT,
            Method::PATCH,
            Method::DELETE,
            Method::OPTIONS,
        ])
        .allow_headers([CONTENT_TYPE, HeaderName::from_static("last-event-id")]);

    let rules_router = Router::new()
        .route(
            "/api/rules",
            get(handlers::list_rules).post(handlers::create_rule),
        )
        .route(
            "/api/rules/{id}",
            put(handlers::update_rule)
                .patch(handlers::update_rule)
                .delete(handlers::delete_rule),
        )
        .layer(DefaultBodyLimit::max(MAX_RULES_BODY_BYTES));

    let mut router = Router::new()
        .route("/api/health", get(handlers::health))
        .route("/api/events", get(handlers::stream_all_events))
        .route("/api/samples", get(handlers::list_samples))
        .route("/api/jobs/sample", post(handlers::submit_sample))
        .route(
            "/api/jobs",
            get(handlers::list_jobs).post(handlers::submit_jobs),
        )
        .route("/api/jobs/{id}", get(handlers::get_job))
        .route("/api/jobs/{id}/events", get(handlers::stream_job_events))
        .route("/api/jobs/{id}/pause", post(handlers::pause_job))
        .route("/api/jobs/{id}/resume", post(handlers::resume_job))
        .route("/api/jobs/{id}/cancel", post(handlers::cancel_job))
        .route("/api/jobs/{id}/reviews", get(handlers::list_reviews))
        .route(
            "/api/jobs/{id}/reviews/{review_id}/resolve",
            post(handlers::resolve_review),
        )
        .route(
            "/api/config",
            get(handlers::get_config).put(handlers::update_config),
        )
        .route("/api/config/test", post(handlers::test_config))
        .route(
            "/api/jobs/{id}/pages/{page_num}/image",
            get(handlers::get_page_image),
        )
        .route(
            "/api/jobs/{id}/pages/{page_num}/crop",
            get(handlers::get_page_crop),
        )
        .route("/api/jobs/{id}/assets/{asset_id}", get(handlers::get_asset))
        .route("/api/jobs/{id}/chapters", get(handlers::list_chapters))
        .route(
            "/api/jobs/{id}/chapters/{chapter_id}/html",
            get(handlers::get_chapter_html),
        )
        .route("/api/jobs/{id}/epub/css", get(handlers::get_epub_css))
        .route("/api/jobs/{id}/epub", get(handlers::download_epub))
        .route("/api/jobs/{id}/report", get(handlers::get_report))
        .merge(rules_router)
        .route("/api/jobs/{id}/chat", get(handlers::get_chat_state))
        .merge(
            Router::new()
                .route("/api/jobs/{id}/chat", post(handlers::post_chat_turn))
                .layer(DefaultBodyLimit::max(64 * 1024)),
        )
        .route("/api/jobs/{id}/chat/undo", post(handlers::undo_chat_turn))
        .route(
            "/api/jobs/{id}/pages/{page}/blocks",
            get(handlers::get_page_blocks),
        )
        .route(
            "/api/batches/{batch_id}/download",
            get(handlers::download_batch_zip),
        )
        .fallback(serve_static)
        .route_layer(middleware::from_fn(trace_http_privacy_safe))
        .layer(middleware::from_fn_with_state(
            Arc::clone(&engine),
            verify_same_origin_on_writes,
        ))
        .layer(DefaultBodyLimit::max(max_body_bytes))
        .layer(cors)
        .layer(middleware::from_fn_with_state(
            Arc::clone(&engine),
            apply_security_headers,
        ));

    if let Some(rx) = shutdown_rx {
        router = router.layer(axum::Extension(rx));
    }

    router.with_state(engine)
}

pub async fn serve(engine: Arc<dyn EngineHandle>, host: &str, port: u16) -> anyhow::Result<()> {
    let addr: SocketAddr = format!("{host}:{port}").parse()?;
    if !addr.ip().is_loopback() {
        tracing::warn!(
            %addr,
            "binding Web Studio to a non-loopback address; ensure access is restricted"
        );
    }

    let raw_cfg = engine.get_raw_config().await;
    let ttl_secs = raw_cfg.server.job_ttl_secs;
    if ttl_secs > 0 {
        let reaper_engine = Arc::clone(&engine);
        let tick_secs = ttl_secs.clamp(5, 60);
        tokio::spawn(async move {
            let mut interval = tokio::time::interval(std::time::Duration::from_secs(tick_secs));
            interval.tick().await;
            loop {
                interval.tick().await;
                let removed = reaper_engine.cleanup_expired_jobs(ttl_secs).await;
                if removed > 0 {
                    tracing::info!(
                        removed,
                        ttl_secs,
                        "reaped expired job artifacts (PDF + EPUB + cache + state)"
                    );
                }
            }
        });
    }

    let body_limit = raw_cfg
        .server
        .max_upload_mb
        .saturating_mul(raw_cfg.server.max_files_per_upload.max(1) as u64)
        .saturating_add(4)
        .saturating_mul(1024 * 1024)
        .clamp(4 * 1024 * 1024, MAX_UPLOAD_BYTES as u64) as usize;

    let (shutdown_tx, shutdown_rx) = watch::channel(false);
    let app = build_router_with_body_limit_and_shutdown(engine, body_limit, Some(shutdown_rx));
    let listener = tokio::net::TcpListener::bind(addr).await?;
    tracing::info!(
        "unspine Web Studio listening on http://{addr} (body_limit={}MB, ttl={}s, public_mode={})",
        body_limit / (1024 * 1024),
        ttl_secs,
        raw_cfg.server.public_mode
    );
    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(shutdown_signal(shutdown_tx))
    .await?;
    Ok(())
}

async fn shutdown_signal(shutdown_tx: watch::Sender<bool>) {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{SignalKind, signal};
        let mut sigterm =
            signal(SignalKind::terminate()).expect("failed to install SIGTERM handler");
        tokio::select! {
            _ = tokio::signal::ctrl_c() => {}
            _ = sigterm.recv() => {}
        }
    }
    #[cfg(not(unix))]
    {
        let _ = tokio::signal::ctrl_c().await;
    }
    let _ = shutdown_tx.send(true);
    tracing::info!("shutdown signal received, draining SSE streams and stopping Web Studio");
}

fn split_host_and_port(authority: &str) -> (String, Option<u16>) {
    let raw = authority.trim();
    if let Some(rest) = raw.strip_prefix('[') {
        let end = rest.find(']').unwrap_or(rest.len());
        let host = rest[..end].to_ascii_lowercase();
        let port = rest[end..]
            .strip_prefix("]:")
            .and_then(|p| p.parse::<u16>().ok());
        (host, port)
    } else if let Some((h, p)) = raw.rsplit_once(':')
        && let Ok(port) = p.parse::<u16>()
    {
        (h.to_ascii_lowercase(), Some(port))
    } else {
        (raw.to_ascii_lowercase(), None)
    }
}

async fn verify_same_origin_on_writes(
    State(engine): State<Arc<dyn EngineHandle>>,
    req: Request<Body>,
    next: Next,
) -> Response {
    let is_write = matches!(
        *req.method(),
        Method::POST | Method::PUT | Method::PATCH | Method::DELETE
    );
    if is_write && engine.get_raw_config().await.server.public_mode {
        let headers = req.headers();
        if let Some(sfs) = headers
            .get("sec-fetch-site")
            .and_then(|v| v.to_str().ok())
            .map(|s| s.trim().to_ascii_lowercase())
            && sfs == "cross-site"
        {
            return (
                StatusCode::FORBIDDEN,
                [(CONTENT_TYPE, HeaderValue::from_static("application/json"))],
                "{\"error\":{\"code\":\"csrf_origin_mismatch\",\"message\":\"Cross-site write request rejected\"}}",
            )
                .into_response();
        }
        if let Some(origin_raw) = headers.get(ORIGIN).and_then(|v| v.to_str().ok()) {
            let origin_ok = if let Ok(origin_uri) = origin_raw.trim().parse::<Uri>()
                && let Some(origin_host) = origin_uri.host()
                && let Some(host_raw) = headers.get(HOST).and_then(|v| v.to_str().ok())
            {
                let (req_host, req_port) = split_host_and_port(host_raw);
                let orig_host_norm = origin_host
                    .trim_matches(|c| c == '[' || c == ']')
                    .to_ascii_lowercase();
                let orig_port = origin_uri.port_u16();
                orig_host_norm == req_host
                    && match (orig_port, req_port) {
                        (Some(op), Some(rp)) => op == rp,
                        _ => true,
                    }
            } else {
                false
            };
            if !origin_ok {
                return (
                    StatusCode::FORBIDDEN,
                    [(CONTENT_TYPE, HeaderValue::from_static("application/json"))],
                    "{\"error\":{\"code\":\"csrf_origin_mismatch\",\"message\":\"Origin does not match request host\"}}",
                )
                    .into_response();
            }
        }
    }
    next.run(req).await
}

async fn trace_http_privacy_safe(req: Request<Body>, next: Next) -> Response {
    let start = Instant::now();
    let method = req.method().clone();
    let matched_path = req
        .extensions()
        .get::<MatchedPath>()
        .map(|p| p.as_str().to_string())
        .unwrap_or_else(|| "unmatched".to_string());
    let resp = next.run(req).await;
    let status = resp.status().as_u16();
    let latency_ms = start.elapsed().as_millis() as u64;
    tracing::debug!(
        target: "unspine_http",
        method = %method,
        matched_path = %matched_path,
        status,
        latency_ms,
        "http request"
    );
    resp
}

async fn apply_security_headers(
    State(engine): State<Arc<dyn EngineHandle>>,
    req: Request<Body>,
    next: Next,
) -> Response {
    let public_mode = engine.get_raw_config().await.server.public_mode;
    let forwarded_https = req
        .headers()
        .get("x-forwarded-proto")
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.split(',').next())
        .is_some_and(|p| p.trim().eq_ignore_ascii_case("https"));
    let cf_visitor_https = req
        .headers()
        .get("cf-visitor")
        .and_then(|v| v.to_str().ok())
        .is_some_and(|s| s.to_ascii_lowercase().contains("\"https\""));
    let is_https = public_mode || forwarded_https || cf_visitor_https;
    let mut resp = next.run(req).await;
    let headers = resp.headers_mut();
    headers
        .entry(X_CONTENT_TYPE_OPTIONS)
        .or_insert(HeaderValue::from_static("nosniff"));
    headers
        .entry(X_FRAME_OPTIONS)
        .or_insert(HeaderValue::from_static("SAMEORIGIN"));
    headers
        .entry(REFERRER_POLICY)
        .or_insert(HeaderValue::from_static("same-origin"));
    if is_https {
        headers
            .entry(STRICT_TRANSPORT_SECURITY)
            .or_insert(HeaderValue::from_static(
                "max-age=31536000; includeSubDomains",
            ));
    }
    // Chapter HTML 200 responses already set a stricter script-blocking CSP before reaching here;
    // error responses (400/404) on `/html` still receive the default CSP.
    if !headers.contains_key(CONTENT_SECURITY_POLICY) {
        headers.insert(
            CONTENT_SECURITY_POLICY,
            HeaderValue::from_static(
                "default-src 'self'; img-src 'self' data: blob:; style-src 'self' 'unsafe-inline'; script-src 'self'; frame-src 'self' data: blob:; connect-src 'self'; font-src 'self' data:; object-src 'none'; base-uri 'self'",
            ),
        );
    }
    resp
}

async fn serve_static(uri: Uri) -> Response {
    let raw_path = uri.path();
    if raw_path.starts_with("/api/") || raw_path == "/api" {
        return (
            StatusCode::NOT_FOUND,
            [(CONTENT_TYPE, HeaderValue::from_static("application/json"))],
            "{\"error\":{\"code\":\"not_found\",\"message\":\"API endpoint not found\"}}",
        )
            .into_response();
    }

    let trimmed = raw_path.trim_start_matches('/');
    if trimmed.contains("..") || trimmed.contains('\\') {
        return StatusCode::BAD_REQUEST.into_response();
    }

    let requested = if trimmed.is_empty() {
        "index.html"
    } else {
        trimmed
    };

    if let Some(file) = WebAssets::get(requested) {
        return asset_response(requested, file.data.into_owned());
    }

    // SPA navigation fallback only for extension-less routes.
    if !requested.contains('.')
        && let Some(index) = WebAssets::get("index.html")
    {
        return asset_response("index.html", index.data.into_owned());
    }

    StatusCode::NOT_FOUND.into_response()
}

fn asset_response(path: &str, bytes: Vec<u8>) -> Response {
    let mime = mime_guess::from_path(path).first_or_octet_stream();
    let cache = if path == "index.html" {
        "no-cache"
    } else {
        "public, max-age=300"
    };
    let mut resp = (StatusCode::OK, bytes).into_response();
    if let Ok(val) = HeaderValue::from_str(mime.as_ref()) {
        resp.headers_mut().insert(CONTENT_TYPE, val);
    }
    resp.headers_mut()
        .insert(CACHE_CONTROL, HeaderValue::from_static(cache));
    resp
}

#[cfg(test)]
mod tests {
    use super::*;
    use async_trait::async_trait;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::{TcpListener, TcpStream};
    use tokio::sync::{RwLock, broadcast};
    use unspine_core::{
        AppConfig, AppError, BatchSnapshot, EpubCheckStatus, HitlMode, JobEvent, JobEventKind,
        JobSnapshot, JobStatus, NormBox, PageRoute, Preset, ReaderProfile, ReviewAction,
        ReviewActionKind, ReviewItem, ReviewKind, ReviewPhase, ReviewSeverity, ReviewStatus,
        SafeConfigView, TierCostBreakdown, VerifyReport,
    };

    use crate::engine_api::{
        ChapterSummary, ConfigPatch, ConnectionTestResult, ResolveReviewOutcome, SampleInfo,
        UploadedPdf,
    };

    struct MockEngine {
        cfg: RwLock<AppConfig>,
        job_tx: broadcast::Sender<JobEvent>,
        review_mode: RwLock<MockReviewBehavior>,
    }

    #[derive(Clone, Copy)]
    enum MockReviewBehavior {
        Ok,
        Stale,
        CriticalAuto,
    }

    impl MockEngine {
        fn new(secret_vision: &str) -> Self {
            let mut cfg = AppConfig::default();
            cfg.vision.api_key = Some(secret_vision.to_string());
            let (job_tx, _) = broadcast::channel(32);
            Self {
                cfg: RwLock::new(cfg),
                job_tx,
                review_mode: RwLock::new(MockReviewBehavior::Ok),
            }
        }

        fn sample_job(id: &str) -> JobSnapshot {
            JobSnapshot {
                job_id: id.into(),
                batch_id: Some("batch-1".into()),
                filename: "sample.pdf".into(),
                status: JobStatus::Running,
                total_pages: 4,
                completed_pages: 1,
                current_page: 2,
                pending_reviews: 0,
                structure_proxy_score: Some(0.95),
                cost_usd: 0.0042,
                epub_ready: false,
                error: None,
                degraded_raster_pages: Vec::new(),
                intentional_raster_pages: Vec::new(),
                blank_skipped_pages: Vec::new(),
                text_layer_fallback_pages: Vec::new(),
                created_at_ms: 1000,
                updated_at_ms: 2000,
            }
        }

        fn sample_review(job_id: &str, review_id: &str) -> ReviewItem {
            ReviewItem {
                review_id: review_id.into(),
                job_id: job_id.into(),
                phase: ReviewPhase::Page,
                page_num: 2,
                affected_pages: vec![2],
                region_id: Some("reg-1".into()),
                expected_revision: 1,
                kind: ReviewKind::FigureCrop,
                severity: ReviewSeverity::Warn,
                auto_rule_key: "figure_crop:margin".into(),
                confidence: Some(0.58),
                reason_short: "Axis label may be clipped".into(),
                bbox: Some(NormBox::from([0.1, 0.5, 0.1, 0.9])),
                context_bbox: Some(NormBox::from([0.05, 0.55, 0.05, 0.95])),
                proposed_text: None,
                diff_before: None,
                diff_after: None,
                recommended_action: ReviewActionKind::CropOverride,
                allowed_actions: vec![
                    ReviewActionKind::Approve,
                    ReviewActionKind::CropOverride,
                    ReviewActionKind::SkipRegion,
                ],
                tier_evidence: vec![],
                status: ReviewStatus::Pending,
            }
        }
    }

    #[async_trait]
    impl EngineHandle for MockEngine {
        async fn submit_files(
            &self,
            files: Vec<UploadedPdf>,
            _dry_run: bool,
        ) -> Result<BatchSnapshot, AppError> {
            let jobs = files
                .into_iter()
                .enumerate()
                .map(|(i, f)| JobSnapshot {
                    job_id: format!("job-{i}"),
                    filename: f.filename,
                    ..Self::sample_job(&format!("job-{i}"))
                })
                .collect();
            Ok(BatchSnapshot {
                batch_id: "batch-test".into(),
                jobs,
            })
        }

        async fn list_samples(&self) -> Vec<SampleInfo> {
            vec![SampleInfo {
                id: "ko-essay".into(),
                title: "Korean Essay".into(),
                language: "ko".into(),
                description: "Editorial test".into(),
                pages: 3,
            }]
        }

        async fn submit_sample(
            &self,
            sample_id: &str,
            _mode: &str,
        ) -> Result<JobSnapshot, AppError> {
            Ok(Self::sample_job(sample_id))
        }

        async fn list_jobs(&self) -> Vec<JobSnapshot> {
            vec![Self::sample_job("job-1")]
        }

        async fn get_job(&self, job_id: &str) -> Result<JobSnapshot, AppError> {
            if job_id == "missing" {
                Err(AppError::Other("job not found".into()))
            } else {
                Ok(Self::sample_job(job_id))
            }
        }

        async fn get_job_history(
            &self,
            job_id: &str,
            after_seq: u64,
        ) -> Result<Vec<JobEvent>, AppError> {
            let ev = JobEvent {
                seq: 1,
                ts_ms: 1234,
                job_id: job_id.into(),
                page_num: Some(1),
                revision: 1,
                kind: JobEventKind::PageRouted {
                    page_num: 1,
                    route: PageRoute::NativeFastPath,
                    reason: "clean text".into(),
                },
            };
            Ok(if ev.seq > after_seq { vec![ev] } else { vec![] })
        }

        fn subscribe_job_events(&self, _job_id: &str) -> Option<broadcast::Receiver<JobEvent>> {
            Some(self.job_tx.subscribe())
        }

        fn subscribe_all_events(&self) -> broadcast::Receiver<JobEvent> {
            self.job_tx.subscribe()
        }

        async fn pause_job(&self, job_id: &str) -> Result<JobSnapshot, AppError> {
            let mut j = Self::sample_job(job_id);
            j.status = JobStatus::Paused;
            Ok(j)
        }

        async fn resume_job(&self, job_id: &str) -> Result<JobSnapshot, AppError> {
            Ok(Self::sample_job(job_id))
        }

        async fn cancel_job(&self, job_id: &str) -> Result<JobSnapshot, AppError> {
            let mut j = Self::sample_job(job_id);
            j.status = JobStatus::Cancelled;
            Ok(j)
        }

        async fn list_reviews(
            &self,
            job_id: &str,
            _status_filter: Option<&str>,
        ) -> Result<Vec<ReviewItem>, AppError> {
            Ok(vec![Self::sample_review(job_id, "rev-1")])
        }

        async fn resolve_review(
            &self,
            job_id: &str,
            review_id: &str,
            _action: ReviewAction,
        ) -> Result<ResolveReviewOutcome, AppError> {
            match *self.review_mode.read().await {
                MockReviewBehavior::Stale => Err(AppError::StaleRevision {
                    expected: 1,
                    actual: 3,
                }),
                MockReviewBehavior::CriticalAuto => Err(AppError::CriticalCannotAutoApprove {
                    review_id: review_id.into(),
                }),
                MockReviewBehavior::Ok => Ok(ResolveReviewOutcome {
                    review: Self::sample_review(job_id, review_id),
                    auto_resolved_ids: vec![],
                    updated_chapter_id: Some("ch-1".into()),
                }),
            }
        }

        async fn get_config(&self) -> SafeConfigView {
            self.cfg.read().await.safe_view()
        }

        async fn update_config(&self, patch: ConfigPatch) -> Result<SafeConfigView, AppError> {
            let mut cfg = self.cfg.write().await;
            if let Some(p) = patch.preset {
                cfg.preset = p;
            }
            if let Some(h) = patch.hitl_mode {
                cfg.hitl_mode = h;
            }
            if let Some(k) = patch.vision_api_key
                && !k.trim().is_empty()
            {
                cfg.vision.api_key = Some(k);
            }
            if let Some(r) = patch.reader_profile {
                cfg.epub.reader_profile = r;
            }
            Ok(cfg.safe_view())
        }

        async fn test_config(&self) -> ConnectionTestResult {
            ConnectionTestResult {
                vision_ok: true,
                vision_detail: "ok".into(),
                vision_ms: 42,
            }
        }

        async fn get_raw_config(&self) -> AppConfig {
            self.cfg.read().await.clone()
        }

        async fn get_page_image(
            &self,
            _job_id: &str,
            _page_num: u32,
            _hd: bool,
        ) -> Result<(Vec<u8>, &'static str), AppError> {
            Ok((vec![1, 2, 3], "image/png"))
        }

        async fn get_page_crop(
            &self,
            _job_id: &str,
            _page_num: u32,
            _bbox: NormBox,
            _halo_px: u32,
        ) -> Result<(Vec<u8>, &'static str), AppError> {
            Ok((vec![4, 5, 6], "image/png"))
        }

        async fn get_asset(
            &self,
            _job_id: &str,
            _asset_id: &str,
        ) -> Result<(Vec<u8>, String), AppError> {
            Ok((vec![7, 8, 9], "image/png".into()))
        }

        async fn list_chapters(&self, _job_id: &str) -> Result<Vec<ChapterSummary>, AppError> {
            Ok(vec![ChapterSummary {
                id: "ch-1".into(),
                title: "Chapter 1".into(),
                start_page: 1,
                end_page: 4,
                writing_direction: "ltr_horizontal".into(),
            }])
        }

        async fn render_chapter_html(
            &self,
            _job_id: &str,
            _chapter_id: &str,
        ) -> Result<String, AppError> {
            Ok("<p>Hello unspine</p>".into())
        }

        async fn get_epub_css(&self, _job_id: &str) -> Result<String, AppError> {
            Ok("body { line-height: 1.7; }".into())
        }

        async fn get_epub_bytes(&self, _job_id: &str) -> Result<(String, Vec<u8>), AppError> {
            Ok(("sample.epub".into(), b"PK\x03\x04test".to_vec()))
        }

        async fn get_batch_zip(&self, _batch_id: &str) -> Result<Vec<u8>, AppError> {
            Ok(b"PK\x03\x04zip".to_vec())
        }

        async fn get_verify_report(&self, job_id: &str) -> Result<VerifyReport, AppError> {
            Ok(VerifyReport {
                schema_version: 1,
                job_id: job_id.into(),
                is_proxy_score: true,
                structure_proxy_score: 0.95,
                ground_truth_basis: "native_match".into(),
                pages: vec![],
                slot_ledger_ok: true,
                orphan_placeholders: 0,
                orphan_assets: 0,
                epub_tier_a_passed: true,
                epubcheck_status: EpubCheckStatus::SkippedNotInstalled,
                degraded_pages: vec![],
                degraded_raster_pages: vec![],
                intentional_raster_pages: vec![],
                blank_skipped_pages: vec![],
                text_layer_fallback_pages: vec![],
                cost_by_tier_usd: TierCostBreakdown::default(),
                fusion_pages_applied: 0,
                fusion_pages_rejected_untrusted: 0,
                fusion_char_edits: 0,
                cascade_dpi300_retries: 0,
                cascade_spark_escalations: 0,
                cascade_wonder_escalations: 0,
                cascade_accepted: 0,
                aged_scan_low_contrast_pages: vec![],
                tc_sc_mixed_warning_pages: vec![],
                repetition_loop_fallback_pages: vec![],
                low_text_coverage_pages: vec![],
                mid_word_splice_warning_pages: vec![],
                caveats: vec![],
            })
        }
    }

    async fn spawn_test_server(
        engine: Arc<MockEngine>,
    ) -> (SocketAddr, tokio::task::JoinHandle<()>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let addr = listener.local_addr().expect("local_addr");
        let router = build_router(engine);
        let handle = tokio::spawn(async move {
            let _ = axum::serve(listener, router).await;
        });
        (addr, handle)
    }

    async fn raw_request(addr: SocketAddr, req: &str) -> String {
        let mut stream = TcpStream::connect(addr).await.expect("connect");
        stream.write_all(req.as_bytes()).await.expect("write");
        let mut buf = Vec::new();
        stream.read_to_end(&mut buf).await.expect("read");
        String::from_utf8_lossy(&buf).into_owned()
    }

    async fn raw_request_bytes(addr: SocketAddr, req: &[u8]) -> String {
        let mut stream = TcpStream::connect(addr).await.expect("connect");
        stream.write_all(req).await.expect("write");
        let mut buf = Vec::new();
        stream.read_to_end(&mut buf).await.expect("read");
        String::from_utf8_lossy(&buf).into_owned()
    }

    #[tokio::test]
    async fn health_config_and_static_assets_work_without_leaking_keys() {
        let vision_secret = "SUPER_SECRET_VISION_TOKEN_9911";
        let engine = Arc::new(MockEngine::new(vision_secret));
        let (addr, handle) = spawn_test_server(engine).await;

        let health = raw_request(
            addr,
            "GET /api/health HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n",
        )
        .await;
        assert!(health.starts_with("HTTP/1.1 200 OK"), "{health}");
        assert!(health.contains("\"service\":\"unspine\""));

        let cfg = raw_request(
            addr,
            "GET /api/config HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n",
        )
        .await;
        assert!(cfg.starts_with("HTTP/1.1 200 OK"), "{cfg}");
        assert!(cfg.contains("\"key_configured\":true"));
        assert!(cfg.contains("…9911"));
        assert!(!cfg.contains(vision_secret));

        let index = raw_request(
            addr,
            "GET / HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n",
        )
        .await;
        assert!(index.starts_with("HTTP/1.1 200 OK"), "{index}");
        assert!(index.contains("text/html"));
        assert!(
            index
                .to_ascii_lowercase()
                .contains("x-content-type-options: nosniff")
        );

        handle.abort();
    }

    #[tokio::test]
    async fn upload_validates_pdf_magic_and_review_conflicts_return_409() {
        let engine = Arc::new(MockEngine::new("vkey-1234"));
        let (addr, handle) = spawn_test_server(Arc::clone(&engine)).await;

        let boundary = "----unspineBoundary";
        let bad_body = format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"files[]\"; filename=\"fake.pdf\"\r\nContent-Type: application/pdf\r\n\r\nNOT_A_PDF\r\n--{boundary}--\r\n"
        );
        let bad_req = format!(
            "POST /api/jobs HTTP/1.1\r\nHost: localhost\r\nContent-Type: multipart/form-data; boundary={boundary}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{bad_body}",
            bad_body.len()
        );
        let bad_resp = raw_request_bytes(addr, bad_req.as_bytes()).await;
        assert!(
            bad_resp.starts_with("HTTP/1.1 400 Bad Request"),
            "{bad_resp}"
        );
        assert!(bad_resp.contains("invalid_pdf"));
        assert!(bad_resp.contains("'fake.pdf'"));
        assert!(!bad_resp.contains("fake.pdf.pdf"));

        // Invalid non-PDF (e.g. fake.png) must NOT expose an internal '.pdf' suffix and returns 'invalid_file'.
        let bad_png_body = format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"files[]\"; filename=\"fake.png\"\r\nContent-Type: image/png\r\n\r\nNOT_A_PNG\r\n--{boundary}--\r\n"
        );
        let bad_png_req = format!(
            "POST /api/jobs HTTP/1.1\r\nHost: localhost\r\nContent-Type: multipart/form-data; boundary={boundary}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{bad_png_body}",
            bad_png_body.len()
        );
        let bad_png_resp = raw_request_bytes(addr, bad_png_req.as_bytes()).await;
        assert!(
            bad_png_resp.starts_with("HTTP/1.1 400 Bad Request"),
            "{bad_png_resp}"
        );
        let bad_png_json = extract_json_body(&bad_png_resp);
        assert_eq!(
            bad_png_json["error"]["code"].as_str(),
            Some("invalid_file"),
            "{bad_png_resp}"
        );
        let bad_png_msg = bad_png_json["error"]["message"].as_str().unwrap_or("");
        assert!(
            bad_png_msg.contains("'fake.png'"),
            "expected 'fake.png' in message: {bad_png_msg}"
        );
        assert!(
            !bad_png_msg.contains("fake.png.pdf"),
            "must not leak internal '.pdf' suffix: {bad_png_msg}"
        );

        let good_body = format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"files[]\"; filename=\"ok.pdf\"\r\nContent-Type: application/pdf\r\n\r\n%PDF-1.7\n%%EOF\r\n--{boundary}--\r\n"
        );
        let good_req = format!(
            "POST /api/jobs HTTP/1.1\r\nHost: localhost\r\nContent-Type: multipart/form-data; boundary={boundary}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{good_body}",
            good_body.len()
        );
        let good_resp = raw_request_bytes(addr, good_req.as_bytes()).await;
        assert!(good_resp.starts_with("HTTP/1.1 201 Created"), "{good_resp}");
        assert!(good_resp.contains("batch-test"));

        *engine.review_mode.write().await = MockReviewBehavior::Stale;
        let resolve_body = r#"{"action":"approve"}"#;
        let resolve_req = format!(
            "POST /api/jobs/job-1/reviews/rev-1/resolve HTTP/1.1\r\nHost: localhost\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{resolve_body}",
            resolve_body.len()
        );
        let stale_resp = raw_request(addr, &resolve_req).await;
        assert!(
            stale_resp.starts_with("HTTP/1.1 409 Conflict"),
            "{stale_resp}"
        );
        assert!(stale_resp.contains("stale_revision"));

        *engine.review_mode.write().await = MockReviewBehavior::CriticalAuto;
        let crit_body = r#"{"action":"auto_approve_rest","auto_rule_key":"tier0:drop"}"#;
        let crit_req = format!(
            "POST /api/jobs/job-1/reviews/rev-1/resolve HTTP/1.1\r\nHost: localhost\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{crit_body}",
            crit_body.len()
        );
        let crit_resp = raw_request(addr, &crit_req).await;
        assert!(
            crit_resp.starts_with("HTTP/1.1 409 Conflict"),
            "{crit_resp}"
        );
        assert!(crit_resp.contains("critical_cannot_auto_approve"));

        // Chapter HTML enforces strict script-blocking CSP.
        let ch_resp = raw_request(
            addr,
            "GET /api/jobs/job-1/chapters/ch-1/html HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n",
        )
        .await;
        assert!(ch_resp.starts_with("HTTP/1.1 200 OK"), "{ch_resp}");
        assert!(ch_resp.to_ascii_lowercase().contains("default-src 'none'"));

        // Invalid crop box rejected cleanly with 400.
        let bad_crop = raw_request(
            addr,
            "GET /api/jobs/job-1/pages/1/crop?top=0.8&bottom=0.2&left=0.1&right=0.9 HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n",
        )
        .await;
        assert!(
            bad_crop.starts_with("HTTP/1.1 400 Bad Request"),
            "{bad_crop}"
        );

        // Config patch updates cleanly without exposing api_key.
        let patch = serde_json::to_string(&ConfigPatch {
            preset: Some(Preset::MaxAccuracy),
            hitl_mode: Some(HitlMode::AlwaysReviewComplex),
            max_cost_usd: None,
            vision_base_url: None,
            vision_model: None,
            vision_api_key: Some("NEW_SECRET_7777".into()),
            vision_reasoning_effort: None,
            vision_max_tokens: None,
            vision_concurrency: None,
            reader_profile: Some(ReaderProfile::KindleFriendly),
            horizontalize_vertical: None,
        })
        .expect("serialize patch");
        let put_req = format!(
            "PUT /api/config HTTP/1.1\r\nHost: localhost\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{patch}",
            patch.len()
        );
        let put_resp = raw_request(addr, &put_req).await;
        assert!(put_resp.starts_with("HTTP/1.1 200 OK"), "{put_resp}");
        assert!(!put_resp.contains("NEW_SECRET_7777"));
        assert!(put_resp.contains("…7777"));
        assert!(put_resp.contains("max_accuracy"));

        handle.abort();
    }

    #[tokio::test]
    async fn sse_replays_history_and_streams_events() {
        let engine = Arc::new(MockEngine::new("vkey-1234"));
        let tx = engine.job_tx.clone();
        let (addr, handle) = spawn_test_server(engine).await;

        let mut stream = TcpStream::connect(addr).await.expect("connect");
        stream
            .write_all(
                b"GET /api/jobs/job-1/events HTTP/1.1\r\nHost: localhost\r\nAccept: text/event-stream\r\n\r\n",
            )
            .await
            .expect("write");

        tokio::time::sleep(std::time::Duration::from_millis(40)).await;
        let _ = tx.send(JobEvent {
            seq: 2,
            ts_ms: 2345,
            job_id: "job-1".into(),
            page_num: Some(1),
            revision: 1,
            kind: JobEventKind::PageCompleted {
                page_num: 1,
                completed_pages: 1,
                total_pages: 4,
                elapsed_ms: 120,
            },
        });

        let mut acc = Vec::new();
        let mut chunk = [0u8; 2048];
        let deadline = tokio::time::Instant::now() + std::time::Duration::from_secs(2);
        while tokio::time::Instant::now() < deadline {
            match tokio::time::timeout(
                std::time::Duration::from_millis(300),
                stream.read(&mut chunk),
            )
            .await
            {
                Ok(Ok(n)) if n > 0 => {
                    acc.extend_from_slice(&chunk[..n]);
                    let s = String::from_utf8_lossy(&acc);
                    if s.contains("event: page_routed") && s.contains("event: page_completed") {
                        break;
                    }
                }
                _ => break,
            }
        }
        let body = String::from_utf8_lossy(&acc);
        assert!(body.contains("text/event-stream"), "{body}");
        assert!(body.contains("event: page_routed"), "{body}");
        assert!(body.contains("event: page_completed"), "{body}");
        assert!(body.contains("id: 2"), "{body}");

        handle.abort();
    }

    #[tokio::test]
    async fn public_mode_redacts_config_and_blocks_config_mutation_and_test() {
        let engine = Arc::new(MockEngine::new("vkey-secret-1111"));
        {
            let mut cfg = engine.cfg.write().await;
            cfg.server.public_mode = true;
            cfg.vision.base_url = "https://private-proxy.example.test/v1".into();
            cfg.vision.model = "acct1/muse-ember-1.1".into();
        }
        let (addr, handle) = spawn_test_server(engine).await;

        let cfg = raw_request(
            addr,
            "GET /api/config HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n",
        )
        .await;
        assert!(cfg.starts_with("HTTP/1.1 200 OK"), "{cfg}");
        assert!(cfg.contains("\"public_mode\":true"), "{cfg}");
        assert!(cfg.contains("\"model\":\"muse-ember-1.1\""), "{cfg}");
        assert!(!cfg.contains("private-proxy.example.test"), "{cfg}");
        assert!(!cfg.contains("acct1/"), "{cfg}");
        assert!(!cfg.contains("1111"), "{cfg}");

        let test_resp = raw_request(
            addr,
            "POST /api/config/test HTTP/1.1\r\nHost: localhost\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
        )
        .await;
        assert!(
            test_resp.starts_with("HTTP/1.1 403 Forbidden"),
            "{test_resp}"
        );
        assert!(
            test_resp.contains("forbidden_in_public_mode"),
            "{test_resp}"
        );

        let put_body = r#"{"preset":"max_accuracy"}"#;
        let put_req = format!(
            "PUT /api/config HTTP/1.1\r\nHost: localhost\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{put_body}",
            put_body.len()
        );
        let put_resp = raw_request(addr, &put_req).await;
        assert!(put_resp.starts_with("HTTP/1.1 403 Forbidden"), "{put_resp}");
        assert!(put_resp.contains("forbidden_in_public_mode"), "{put_resp}");

        handle.abort();
    }

    fn extract_set_cookie_pair(resp: &str) -> (String, String) {
        let line = resp
            .lines()
            .find(|l| l.to_ascii_lowercase().starts_with("set-cookie:"))
            .expect("Set-Cookie header present");
        let val = line.split_once(':').unwrap().1.trim();
        let pair = val.split(';').next().unwrap().trim().to_string();
        (pair, val.to_string())
    }

    fn extract_json_body(resp: &str) -> serde_json::Value {
        let (_, body) = resp.split_once("\r\n\r\n").expect("http body separator");
        serde_json::from_str(body).expect("valid json body")
    }

    #[tokio::test]
    async fn public_mode_isolates_visitor_jobs_events_epub_images_and_reviews() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let mut cfg = AppConfig::default();
        cfg.server.public_mode = true;
        cfg.server.data_dir = tmp.path().join("jobs").to_string_lossy().into_owned();
        cfg.cache_dir = tmp.path().join("cache").to_string_lossy().into_owned();
        let engine = crate::pipeline::PipelineEngine::new(cfg).expect("engine");
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let addr = listener.local_addr().expect("local_addr");
        let router = build_router(engine);
        let handle = tokio::spawn(async move {
            let _ = axum::serve(listener, router).await;
        });

        // Client A submits a replay sample job -> receives HttpOnly; SameSite=Lax owner cookie
        // (Secure is omitted on plain HTTP localhost and included on HTTPS / non-loopback hosts).
        let sample_body = r#"{"sample_id":"ko-novel-essay","mode":"replay"}"#;
        let sample_req = format!(
            "POST /api/jobs/sample HTTP/1.1\r\nHost: localhost\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{sample_body}",
            sample_body.len()
        );
        let resp_a = raw_request(addr, &sample_req).await;
        assert!(resp_a.starts_with("HTTP/1.1 201 Created"), "{resp_a}");
        let (cookie_a, full_set_cookie_a) = extract_set_cookie_pair(&resp_a);
        assert!(
            cookie_a.starts_with("unspine_owner="),
            "{full_set_cookie_a}"
        );
        assert!(
            full_set_cookie_a.contains("HttpOnly"),
            "{full_set_cookie_a}"
        );
        assert!(
            !full_set_cookie_a.contains("Secure"),
            "plain HTTP localhost should omit Secure: {full_set_cookie_a}"
        );
        assert!(
            full_set_cookie_a.contains("SameSite=Lax"),
            "{full_set_cookie_a}"
        );
        let job_a_id = extract_json_body(&resp_a)["job_id"]
            .as_str()
            .expect("job_a id")
            .to_string();

        // Wait until Client A's replay job completes so EPUB + page image exist.
        let mut ready = false;
        for _ in 0..240 {
            let poll = raw_request(
                addr,
                &format!(
                    "GET /api/jobs/{job_a_id} HTTP/1.1\r\nHost: localhost\r\nCookie: {cookie_a}\r\nConnection: close\r\n\r\n"
                ),
            )
            .await;
            assert!(poll.starts_with("HTTP/1.1 200 OK"), "{poll}");
            if extract_json_body(&poll)["epub_ready"].as_bool() == Some(true) {
                ready = true;
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        }
        assert!(
            ready,
            "Client A replay job did not reach epub_ready in time"
        );

        // Client B (behind HTTPS proxy) submits its own job -> receives a DIFFERENT owner cookie with Secure.
        let https_req = format!(
            "POST /api/jobs/sample HTTP/1.1\r\nHost: demo.example.com\r\nX-Forwarded-Proto: https\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{sample_body}",
            sample_body.len()
        );
        let resp_b = raw_request(addr, &https_req).await;
        assert!(resp_b.starts_with("HTTP/1.1 201 Created"), "{resp_b}");
        let (cookie_b, full_set_cookie_b) = extract_set_cookie_pair(&resp_b);
        assert!(full_set_cookie_b.contains("Secure"), "{full_set_cookie_b}");
        assert_ne!(cookie_a, cookie_b);
        let job_b_id = extract_json_body(&resp_b)["job_id"]
            .as_str()
            .expect("job_b id")
            .to_string();

        // 1. Anonymous (no cookie) GET /api/jobs returns [] and never leaks Client A or B.
        let anon_jobs = raw_request(
            addr,
            "GET /api/jobs HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n",
        )
        .await;
        assert!(anon_jobs.starts_with("HTTP/1.1 200 OK"), "{anon_jobs}");
        assert_eq!(extract_json_body(&anon_jobs).as_array().unwrap().len(), 0);

        // 2. Client B's GET /api/jobs only contains job_b_id, NEVER job_a_id.
        let list_b = raw_request(
            addr,
            &format!(
                "GET /api/jobs HTTP/1.1\r\nHost: localhost\r\nCookie: {cookie_b}\r\nConnection: close\r\n\r\n"
            ),
        )
        .await;
        assert!(list_b.starts_with("HTTP/1.1 200 OK"), "{list_b}");
        assert!(list_b.contains(&job_b_id), "{list_b}");
        assert!(
            !list_b.contains(&job_a_id),
            "Client B saw Client A's job: {list_b}"
        );

        // 3. Global SSE /api/events for Client B only snapshots job_b_id, never job_a_id.
        let mut sse_stream = TcpStream::connect(addr).await.expect("sse connect");
        sse_stream
            .write_all(
                format!(
                    "GET /api/events HTTP/1.1\r\nHost: localhost\r\nCookie: {cookie_b}\r\nAccept: text/event-stream\r\n\r\n"
                )
                .as_bytes(),
            )
            .await
            .expect("sse write");
        let mut sse_buf = [0u8; 4096];
        let n = tokio::time::timeout(
            std::time::Duration::from_secs(2),
            sse_stream.read(&mut sse_buf),
        )
        .await
        .expect("sse timeout")
        .expect("sse read");
        let sse_text = String::from_utf8_lossy(&sse_buf[..n]);
        assert!(sse_text.contains("event: queue_snapshot"), "{sse_text}");
        assert!(sse_text.contains(&job_b_id), "{sse_text}");
        assert!(
            !sse_text.contains(&job_a_id),
            "Client B SSE leaked Client A: {sse_text}"
        );

        // 4. Client B gets 404 Not Found on ALL of Client A's endpoints (job, events, epub, page image, report, reviews, resolve).
        for (method, path, body) in [
            ("GET", format!("/api/jobs/{job_a_id}"), ""),
            ("GET", format!("/api/jobs/{job_a_id}/events"), ""),
            ("GET", format!("/api/jobs/{job_a_id}/epub"), ""),
            ("GET", format!("/api/jobs/{job_a_id}/pages/1/image"), ""),
            ("GET", format!("/api/jobs/{job_a_id}/report"), ""),
            ("GET", format!("/api/jobs/{job_a_id}/chapters"), ""),
            ("GET", format!("/api/jobs/{job_a_id}/reviews"), ""),
            (
                "POST",
                format!("/api/jobs/{job_a_id}/reviews/rev_1/resolve"),
                r#"{"action":"approve"}"#,
            ),
            ("POST", format!("/api/jobs/{job_a_id}/cancel"), ""),
        ] {
            let req = if body.is_empty() {
                format!(
                    "{method} {path} HTTP/1.1\r\nHost: localhost\r\nCookie: {cookie_b}\r\nConnection: close\r\n\r\n"
                )
            } else {
                format!(
                    "{method} {path} HTTP/1.1\r\nHost: localhost\r\nCookie: {cookie_b}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                )
            };
            let resp = raw_request(addr, &req).await;
            assert!(
                resp.starts_with("HTTP/1.1 404 Not Found"),
                "expected 404 for Client B on {method} {path}, got: {resp}"
            );
        }

        // 5. Client A CAN access its own EPUB and page image cleanly with 200 OK.
        let epub_a = raw_request(
            addr,
            &format!(
                "GET /api/jobs/{job_a_id}/epub HTTP/1.1\r\nHost: localhost\r\nCookie: {cookie_a}\r\nConnection: close\r\n\r\n"
            ),
        )
        .await;
        assert!(epub_a.starts_with("HTTP/1.1 200 OK"), "{epub_a}");
        let img_a = raw_request(
            addr,
            &format!(
                "GET /api/jobs/{job_a_id}/pages/1/image HTTP/1.1\r\nHost: localhost\r\nCookie: {cookie_a}\r\nConnection: close\r\n\r\n"
            ),
        )
        .await;
        assert!(img_a.starts_with("HTTP/1.1 200 OK"), "{img_a}");

        handle.abort();
    }

    #[tokio::test]
    async fn cors_rejects_evil_origin_and_allows_loopback() {
        let engine = Arc::new(MockEngine::new("vkey-1234"));
        let (addr, handle) = spawn_test_server(engine).await;

        let evil = raw_request(
            addr,
            "GET /api/config HTTP/1.1\r\nHost: 127.0.0.1\r\nOrigin: https://evil.example\r\nConnection: close\r\n\r\n",
        )
        .await;
        assert!(
            !evil
                .to_ascii_lowercase()
                .contains("access-control-allow-origin"),
            "evil origin must not receive ACAO header: {evil}"
        );

        let evil_sub = raw_request(
            addr,
            "GET /api/config HTTP/1.1\r\nHost: 127.0.0.1\r\nOrigin: http://localhost.evil.example\r\nConnection: close\r\n\r\n",
        )
        .await;
        assert!(
            !evil_sub
                .to_ascii_lowercase()
                .contains("access-control-allow-origin"),
            "spoofed subdomain must not receive ACAO header: {evil_sub}"
        );

        let good = raw_request(
            addr,
            "GET /api/config HTTP/1.1\r\nHost: 127.0.0.1\r\nOrigin: http://127.0.0.1:8787\r\nConnection: close\r\n\r\n",
        )
        .await;
        assert!(
            good.to_ascii_lowercase()
                .contains("access-control-allow-origin: http://127.0.0.1:8787"),
            "loopback origin should be allowed: {good}"
        );

        handle.abort();
    }

    #[tokio::test]
    async fn security_status_codes_leading_junk_pdf_and_error_csp() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let mut cfg = AppConfig::default();
        cfg.server.data_dir = tmp.path().join("jobs").to_string_lossy().into_owned();
        cfg.cache_dir = tmp.path().join("cache").to_string_lossy().into_owned();
        let engine = crate::pipeline::PipelineEngine::new(cfg).expect("engine");
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let addr = listener.local_addr().expect("local_addr");
        let router = build_router(engine);
        let handle = tokio::spawn(async move {
            let _ = axum::serve(listener, router).await;
        });

        // %2F traversal segment -> 400 Bad Request (not 500)
        for path in [
            "/api/jobs/job_1/assets/foo%2Fbar",
            "/api/jobs/job_1/chapters/foo%2Fbar/html",
            "/api/batches/foo%2Fbar/download",
        ] {
            let resp = raw_request(
                addr,
                &format!("GET {path} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n"),
            )
            .await;
            assert!(
                resp.starts_with("HTTP/1.1 400 Bad Request"),
                "expected 400 for {path}, got: {resp}"
            );
            if path.ends_with("/html") {
                assert!(
                    resp.to_ascii_lowercase()
                        .contains("content-security-policy:"),
                    "error response on /html must include CSP: {resp}"
                );
            }
        }

        // Leading-junk PDF (<1024 bytes before %PDF-) + 1,004-char filename + dry_run=true -> 201 Created!
        let boundary = "----unspineBoundary2";
        let long_name = format!("{}.pdf", "a".repeat(1000));
        assert_eq!(long_name.len(), 1004);
        let mut pdf_bytes = vec![b'x'; 128];
        pdf_bytes.extend_from_slice(&crate::pipeline::build_minimal_fallback_pdf("Junk Lead"));
        let mut body = Vec::new();
        body.extend_from_slice(
            format!(
                "--{boundary}\r\nContent-Disposition: form-data; name=\"files[]\"; filename=\"{long_name}\"\r\nContent-Type: application/pdf\r\n\r\n"
            )
            .as_bytes(),
        );
        body.extend_from_slice(&pdf_bytes);
        body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
        let req_head = format!(
            "POST /api/jobs?dry_run=true HTTP/1.1\r\nHost: localhost\r\nContent-Type: multipart/form-data; boundary={boundary}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            body.len()
        );
        let mut full_req = req_head.into_bytes();
        full_req.extend_from_slice(&body);
        let upload_resp = raw_request_bytes(addr, &full_req).await;
        assert!(
            upload_resp.starts_with("HTTP/1.1 201 Created"),
            "expected 201 for leading-junk PDF with 1004-char name, got: {upload_resp}"
        );
        let json_start = upload_resp.find("\r\n\r\n").expect("http sep") + 4;
        let parsed: serde_json::Value =
            serde_json::from_str(&upload_resp[json_start..]).expect("batch json");
        let saved_name = parsed["jobs"][0]["filename"].as_str().expect("filename");
        assert!(saved_name.len() <= 120 && saved_name.ends_with(".pdf"));
        let job_id = parsed["jobs"][0]["job_id"].as_str().expect("job_id");

        // Wait briefly for dry_run completion, then GET /epub must return 409 Conflict (epub_not_ready).
        tokio::time::sleep(std::time::Duration::from_millis(250)).await;
        let epub_resp = raw_request(
            addr,
            &format!(
                "GET /api/jobs/{job_id}/epub HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n"
            ),
        )
        .await;
        assert!(
            epub_resp.starts_with("HTTP/1.1 409 Conflict") && epub_resp.contains("epub_not_ready"),
            "expected 409 epub_not_ready for dry_run job, got: {epub_resp}"
        );

        handle.abort();
    }

    #[tokio::test]
    async fn image_upload_accepts_single_and_bundles_multi_images_in_natural_order() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let mut cfg = unspine_core::AppConfig::default();
        cfg.server.data_dir = tmp.path().join("jobs").to_string_lossy().into_owned();
        cfg.cache_dir = tmp.path().join("cache").to_string_lossy().into_owned();
        cfg.server.max_files_per_upload = 1;
        cfg.server.max_pages_per_pdf = 10;
        let engine = crate::pipeline::PipelineEngine::new(cfg).expect("engine");
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let addr = listener.local_addr().expect("local_addr");
        let router = build_router(engine);
        let handle = tokio::spawn(async move {
            let _ = axum::serve(listener, router).await;
        });

        let make_img = |w: u32, h: u32, fmt: image::ImageFormat| -> Vec<u8> {
            let img = image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(
                w,
                h,
                image::Rgb([240, 238, 232]),
            ));
            let mut cur = std::io::Cursor::new(Vec::new());
            img.write_to(&mut cur, fmt).expect("encode image");
            cur.into_inner()
        };

        // 1. Single PNG upload -> 201 Created, preserves filename "note.png"
        let png_bytes = make_img(500, 700, image::ImageFormat::Png);
        let boundary = "----unspineImgSingle";
        let mut body = Vec::new();
        body.extend_from_slice(
            format!(
                "--{boundary}\r\nContent-Disposition: form-data; name=\"files[]\"; filename=\"note.png\"\r\nContent-Type: image/png\r\n\r\n"
            )
            .as_bytes(),
        );
        body.extend_from_slice(&png_bytes);
        body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
        let mut req = format!(
            "POST /api/jobs?dry_run=true HTTP/1.1\r\nHost: localhost\r\nContent-Type: multipart/form-data; boundary={boundary}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            body.len()
        )
        .into_bytes();
        req.extend_from_slice(&body);
        let resp = raw_request_bytes(addr, &req).await;
        assert!(
            resp.starts_with("HTTP/1.1 201 Created"),
            "single png failed: {resp}"
        );
        let parsed: serde_json::Value =
            serde_json::from_str(&resp[resp.find("\r\n\r\n").unwrap() + 4..]).unwrap();
        assert_eq!(parsed["jobs"].as_array().unwrap().len(), 1);
        assert_eq!(parsed["jobs"][0]["filename"].as_str(), Some("note.png"));

        // 2. Multi-image upload (3 images, out of order) -> 1 combined 3-page job even when max_files_per_upload=1!
        let p10 = make_img(480, 640, image::ImageFormat::Png);
        let p2 = make_img(480, 640, image::ImageFormat::Jpeg);
        let p1 = make_img(480, 640, image::ImageFormat::WebP);
        let b2 = "----unspineImgMulti";
        let mut body2 = Vec::new();
        for (name, ct, bytes) in [
            ("page_10.png", "image/png", &p10),
            ("page_2.jpg", "image/jpeg", &p2),
            ("page_1.webp", "image/webp", &p1),
        ] {
            body2.extend_from_slice(
                format!(
                    "--{b2}\r\nContent-Disposition: form-data; name=\"files[]\"; filename=\"{name}\"\r\nContent-Type: {ct}\r\n\r\n"
                )
                .as_bytes(),
            );
            body2.extend_from_slice(bytes);
            body2.extend_from_slice(b"\r\n");
        }
        body2.extend_from_slice(format!("--{b2}--\r\n").as_bytes());
        let mut req2 = format!(
            "POST /api/jobs?dry_run=true HTTP/1.1\r\nHost: localhost\r\nContent-Type: multipart/form-data; boundary={b2}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            body2.len()
        )
        .into_bytes();
        req2.extend_from_slice(&body2);
        let resp2 = raw_request_bytes(addr, &req2).await;
        assert!(
            resp2.starts_with("HTTP/1.1 201 Created"),
            "multi image failed: {resp2}"
        );
        let parsed2: serde_json::Value =
            serde_json::from_str(&resp2[resp2.find("\r\n\r\n").unwrap() + 4..]).unwrap();
        assert_eq!(parsed2["jobs"].as_array().unwrap().len(), 1);
        assert_eq!(
            parsed2["jobs"][0]["filename"].as_str(),
            Some("page_1_3p.img")
        );
        let multi_job_id = parsed2["jobs"][0]["job_id"].as_str().unwrap();

        // Wait briefly for dry_run inspection to count all 3 packed pages
        let mut total_pages = 0u64;
        for _ in 0..20 {
            tokio::time::sleep(std::time::Duration::from_millis(100)).await;
            let job_resp = raw_request(
                addr,
                &format!(
                    "GET /api/jobs/{multi_job_id} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n"
                ),
            )
            .await;
            let jp: serde_json::Value =
                serde_json::from_str(&job_resp[job_resp.find("\r\n\r\n").unwrap() + 4..]).unwrap();
            total_pages = jp["total_pages"].as_u64().unwrap_or(0);
            if total_pages == 3 {
                break;
            }
        }
        assert_eq!(
            total_pages, 3,
            "expected 3 pages packed from 3 uploaded images"
        );

        handle.abort();
    }

    fn build_header_only_png(width: u32, height: u32) -> Vec<u8> {
        fn crc32(bytes: &[u8]) -> u32 {
            let mut crc: u32 = 0xFFFF_FFFF;
            for &b in bytes {
                crc ^= b as u32;
                for _ in 0..8 {
                    if (crc & 1) != 0 {
                        crc = (crc >> 1) ^ 0xEDB8_8320;
                    } else {
                        crc >>= 1;
                    }
                }
            }
            !crc
        }

        let mut out = Vec::new();
        out.extend_from_slice(b"\x89PNG\r\n\x1a\n");

        // IHDR chunk (13 bytes payload): width, height, 8-bit RGB, deflate, standard filter, no interlace.
        let mut ihdr = Vec::with_capacity(17);
        ihdr.extend_from_slice(b"IHDR");
        ihdr.extend_from_slice(&width.to_be_bytes());
        ihdr.extend_from_slice(&height.to_be_bytes());
        ihdr.extend_from_slice(&[8, 2, 0, 0, 0]);
        out.extend_from_slice(&13u32.to_be_bytes());
        out.extend_from_slice(&ihdr);
        out.extend_from_slice(&crc32(&ihdr).to_be_bytes());

        // IEND chunk.
        out.extend_from_slice(&0u32.to_be_bytes());
        out.extend_from_slice(b"IEND");
        out.extend_from_slice(&crc32(b"IEND").to_be_bytes());
        out
    }

    #[tokio::test]
    async fn image_bomb_upload_returns_http_400_invalid_file_with_clean_filename() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let mut cfg = unspine_core::AppConfig::default();
        cfg.server.data_dir = tmp.path().join("jobs").to_string_lossy().into_owned();
        cfg.cache_dir = tmp.path().join("cache").to_string_lossy().into_owned();
        let engine = crate::pipeline::PipelineEngine::new(cfg).expect("engine");
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let addr = listener.local_addr().expect("local_addr");
        let router = build_router(engine);
        let handle = tokio::spawn(async move {
            let _ = axum::serve(listener, router).await;
        });

        for (dims, label) in [
            ((30_000, 30_000), "30000x30000"),
            ((9_000, 9_000), "9000x9000"),
        ] {
            let bomb_png = build_header_only_png(dims.0, dims.1);
            let boundary = "----unspineBombBoundary";
            let mut body = Vec::new();
            body.extend_from_slice(
                format!(
                    "--{boundary}\r\nContent-Disposition: form-data; name=\"files[]\"; filename=\"bomb.png\"\r\nContent-Type: image/png\r\n\r\n"
                )
                .as_bytes(),
            );
            body.extend_from_slice(&bomb_png);
            body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
            let mut req = format!(
                "POST /api/jobs HTTP/1.1\r\nHost: localhost\r\nContent-Type: multipart/form-data; boundary={boundary}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            )
            .into_bytes();
            req.extend_from_slice(&body);

            let resp = raw_request_bytes(addr, &req).await;
            assert!(
                resp.starts_with("HTTP/1.1 400 Bad Request"),
                "bomb PNG ({label}) must return 400 Bad Request, got: {resp}"
            );
            let parsed = extract_json_body(&resp);
            assert_eq!(
                parsed["error"]["code"].as_str(),
                Some("invalid_file"),
                "bomb PNG ({label}) must return code 'invalid_file', got: {resp}"
            );
            let msg = parsed["error"]["message"].as_str().unwrap_or("");
            assert!(
                msg.contains("'bomb.png'"),
                "bomb PNG ({label}) error message must preserve clean filename 'bomb.png': {msg}"
            );
            assert!(
                !resp.contains("invalid_pdf"),
                "bomb PNG ({label}) response must not report invalid_pdf: {resp}"
            );
            assert!(
                !msg.contains("bomb.png.pdf"),
                "bomb PNG ({label}) error message must not leak '.pdf' suffix: {msg}"
            );
        }

        handle.abort();
    }

    #[tokio::test(flavor = "current_thread")]
    async fn http_trace_middleware_omits_query_cookies_and_client_ip() {
        use std::io;
        use std::sync::Mutex as StdMutex;
        use tracing_subscriber::fmt::MakeWriter;

        #[derive(Clone, Default)]
        struct BufWriter(Arc<StdMutex<Vec<u8>>>);
        struct W(Arc<StdMutex<Vec<u8>>>);
        impl io::Write for W {
            fn write(&mut self, data: &[u8]) -> io::Result<usize> {
                self.0.lock().unwrap().extend_from_slice(data);
                Ok(data.len())
            }
            fn flush(&mut self) -> io::Result<()> {
                Ok(())
            }
        }
        impl<'a> MakeWriter<'a> for BufWriter {
            type Writer = W;
            fn make_writer(&'a self) -> Self::Writer {
                W(Arc::clone(&self.0))
            }
        }

        let buf = BufWriter::default();
        let sub = tracing_subscriber::fmt()
            .with_ansi(false)
            .with_target(true)
            .with_max_level(tracing::Level::DEBUG)
            .with_writer(buf.clone())
            .finish();
        let dispatch = tracing::Dispatch::new(sub);
        let _guard = tracing::dispatcher::set_default(&dispatch);

        let engine = Arc::new(MockEngine::new("vkey-1234"));
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let addr = listener.local_addr().expect("local_addr");
        let router = build_router(engine);
        let handle = tokio::spawn(async move {
            let _ = axum::serve(listener, router).await;
        });

        let resp = raw_request(
            addr,
            "GET /api/jobs/job_1?secret=SECRET_CLIENT_FILENAME_999.pdf HTTP/1.1\r\nHost: localhost\r\nCookie: unspine_owner=CONFIDENTIAL_PII_TOKEN_XYZ\r\nCF-Connecting-IP: 203.0.113.42\r\nConnection: close\r\n\r\n",
        )
        .await;
        assert!(resp.starts_with("HTTP/1.1 200 OK"), "{resp}");
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;

        let logs = String::from_utf8_lossy(&buf.0.lock().unwrap()).into_owned();
        assert!(
            logs.contains("/api/jobs/{id}"),
            "expected matched route template in http trace logs: {logs}"
        );
        assert!(!logs.contains("SECRET_CLIENT_FILENAME_999.pdf"), "{logs}");
        assert!(!logs.contains("CONFIDENTIAL_PII_TOKEN_XYZ"), "{logs}");
        assert!(!logs.contains("203.0.113.42"), "{logs}");

        handle.abort();
    }

    #[tokio::test]
    async fn b1_public_mode_disables_pause_endpoint_and_ui_discloses_raster_fallback() {
        let engine = Arc::new(MockEngine::new("vkey-1234"));
        engine.cfg.write().await.server.public_mode = true;
        let (addr, handle) = spawn_test_server(engine).await;

        let pause_resp = raw_request(
            addr,
            "POST /api/jobs/job-1/pause HTTP/1.1\r\nHost: localhost\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
        )
        .await;
        assert!(
            pause_resp.starts_with("HTTP/1.1 403 Forbidden"),
            "pause in public_mode must return 403 Forbidden, got: {pause_resp}"
        );
        let pause_json = extract_json_body(&pause_resp);
        assert_eq!(
            pause_json["error"]["code"].as_str(),
            Some("pause_disabled_in_public_mode"),
            "{pause_resp}"
        );

        // Verify embedded Web Studio JS hides #jobPauseBtn in public mode and includes
        // explicit disclosures for degraded_raster_pages, intentional_raster_pages,
        // blank_skipped_pages, and text_layer_fallback_pages (without counting intentional
        // cover/artwork fixed_layout_raster pages as degraded).
        let app_js = raw_request(
            addr,
            "GET /app.js HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n",
        )
        .await;
        assert!(app_js.starts_with("HTTP/1.1 200 OK"));
        assert!(app_js.contains("pauseBtn.hidden = isPublicMode()"));
        assert!(app_js.contains("degraded_raster_pages"));
        assert!(app_js.contains("intentional_raster_pages"));
        assert!(app_js.contains("blank_skipped_pages"));
        assert!(app_js.contains("text_layer_fallback_pages"));
        assert!(app_js.contains("쪽은 원본 이미지로 포함됨 (텍스트 추출 불가)"));
        assert!(app_js.contains("page(s) included as original image"));
        assert!(app_js.contains("빈 쪽 ${n}쪽 건너뜀"));
        assert!(app_js.contains("PDF 원문 텍스트 레이어로 대체됨"));
        assert!(
            !app_js.contains(r#"p?.route === "fixed_layout_raster""#),
            "intentional fixed_layout_raster pages must never be counted as degraded in app.js"
        );

        handle.abort();
    }

    #[tokio::test]
    async fn b2_public_mode_enforces_admission_for_dry_run_replay_and_image_precheck() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let mut cfg = unspine_core::AppConfig::default();
        cfg.server.public_mode = true;
        cfg.server.data_dir = tmp.path().join("jobs").to_string_lossy().into_owned();
        cfg.cache_dir = tmp.path().join("cache").to_string_lossy().into_owned();
        cfg.server.ip_max_jobs_per_day = 1;
        cfg.server.ip_max_free_jobs_per_day = 1;
        cfg.server.ip_max_concurrent_jobs = 1;
        cfg.server.max_concurrent_jobs = 2;
        cfg.server.daily_budget_usd = 0.001;

        let engine = crate::pipeline::PipelineEngine::new(cfg).expect("engine");
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let addr = listener.local_addr().expect("local_addr");
        let router = build_router(Arc::clone(&engine) as Arc<dyn EngineHandle>);
        let handle = tokio::spawn(async move {
            let _ = axum::serve(listener, router).await;
        });

        let pdf_bytes = crate::pipeline::build_minimal_fallback_pdf("Dry Run Guard");
        let make_pdf_upload = |query: &str| {
            let boundary = "----unspineB2Boundary";
            let mut body = Vec::new();
            body.extend_from_slice(
                format!(
                    "--{boundary}\r\nContent-Disposition: form-data; name=\"files[]\"; filename=\"doc.pdf\"\r\nContent-Type: application/pdf\r\n\r\n"
                )
                .as_bytes(),
            );
            body.extend_from_slice(&pdf_bytes);
            body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
            let mut req = format!(
                "POST /api/jobs{query} HTTP/1.1\r\nHost: localhost\r\nContent-Type: multipart/form-data; boundary={boundary}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            )
            .into_bytes();
            req.extend_from_slice(&body);
            req
        };

        // 1. First dry_run=true upload in public_mode succeeds and consumes the IP's 1/1 FREE daily quota.
        let r1 = raw_request_bytes(addr, &make_pdf_upload("?dry_run=true")).await;
        assert!(
            r1.starts_with("HTTP/1.1 201 Created"),
            "1st dry_run failed: {r1}"
        );

        // Deterministically wait for dry_run completion via Notify (no flaky sleep).
        tokio::time::timeout(std::time::Duration::from_secs(30), engine.wait_until_idle())
            .await
            .expect("dry_run job finished deterministically");

        // 2. Second dry_run=true upload from the same IP MUST be rejected with 429 (ip_free_daily_limit).
        let r2 = raw_request_bytes(addr, &make_pdf_upload("?dry_run=true")).await;
        assert!(
            r2.starts_with("HTTP/1.1 429 Too Many Requests"),
            "2nd dry_run in public_mode must return 429, got: {r2}"
        );
        assert!(r2.contains("ip_free_daily_limit"), "{r2}");

        // 3. Replay sample from the same IP MUST also be rejected with 429 (shares free daily quota).
        let sample_body = r#"{"sample_id":"ko-novel-essay","mode":"replay"}"#;
        let sample_req = format!(
            "POST /api/jobs/sample HTTP/1.1\r\nHost: localhost\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{sample_body}",
            sample_body.len()
        );
        let r_sample = raw_request(addr, &sample_req).await;
        assert!(
            r_sample.starts_with("HTTP/1.1 429 Too Many Requests"),
            "replay sample over free quota in public_mode must return 429, got: {r_sample}"
        );
        assert!(r_sample.contains("ip_free_daily_limit"), "{r_sample}");

        // 4. Paid daily quota (1/1) is STILL untouched by free dry_run/sample jobs!
        let r_paid = raw_request_bytes(addr, &make_pdf_upload("")).await;
        assert!(
            r_paid.starts_with("HTTP/1.1 201 Created"),
            "paid job must not be burned by prior free dry_run quota: {r_paid}"
        );
        tokio::time::timeout(std::time::Duration::from_secs(30), engine.wait_until_idle())
            .await
            .expect("paid job finished deterministically");

        // 5. Image upload over paid quota (even a header-only bomb PNG!) MUST be rejected with 429
        // BEFORE image decoding runs!
        let bomb_png = build_header_only_png(30_000, 30_000);
        let boundary = "----unspineB2Img";
        let mut img_body = Vec::new();
        img_body.extend_from_slice(
            format!(
                "--{boundary}\r\nContent-Disposition: form-data; name=\"files[]\"; filename=\"bomb.png\"\r\nContent-Type: image/png\r\n\r\n"
            )
            .as_bytes(),
        );
        img_body.extend_from_slice(&bomb_png);
        img_body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
        let mut img_req = format!(
            "POST /api/jobs HTTP/1.1\r\nHost: localhost\r\nContent-Type: multipart/form-data; boundary={boundary}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            img_body.len()
        )
        .into_bytes();
        img_req.extend_from_slice(&img_body);
        let r_img = raw_request_bytes(addr, &img_req).await;
        assert!(
            r_img.starts_with("HTTP/1.1 429 Too Many Requests"),
            "image upload over paid quota must fail with 429 BEFORE decoding image, got: {r_img}"
        );
        assert!(r_img.contains("ip_daily_limit"), "{r_img}");

        handle.abort();

        // 6. Dedicated replay-sample admission check: 1st replay sample succeeds (201), 2nd returns 429!
        let tmp2 = tempfile::tempdir().expect("tempdir2");
        let mut cfg2 = unspine_core::AppConfig::default();
        cfg2.server.public_mode = true;
        cfg2.server.data_dir = tmp2.path().join("jobs").to_string_lossy().into_owned();
        cfg2.cache_dir = tmp2.path().join("cache").to_string_lossy().into_owned();
        cfg2.server.ip_max_jobs_per_day = 5;
        cfg2.server.ip_max_free_jobs_per_day = 1;
        cfg2.server.ip_max_concurrent_jobs = 1;
        let engine2 = crate::pipeline::PipelineEngine::new(cfg2).expect("engine2");
        let listener2 = TcpListener::bind("127.0.0.1:0").await.expect("bind2");
        let addr2 = listener2.local_addr().expect("local_addr2");
        let router2 = build_router(Arc::clone(&engine2) as Arc<dyn EngineHandle>);
        let handle2 = tokio::spawn(async move {
            let _ = axum::serve(listener2, router2).await;
        });

        let s1 = raw_request(addr2, &sample_req).await;
        assert!(
            s1.starts_with("HTTP/1.1 201 Created"),
            "1st replay failed: {s1}"
        );
        tokio::time::timeout(
            std::time::Duration::from_secs(30),
            engine2.wait_until_idle(),
        )
        .await
        .expect("replay finished deterministically");
        let s2 = raw_request(addr2, &sample_req).await;
        assert!(
            s2.starts_with("HTTP/1.1 429 Too Many Requests"),
            "2nd replay sample must be rejected with 429, got: {s2}"
        );

        handle2.abort();
    }

    fn build_n_page_pdf(pages: usize) -> Vec<u8> {
        let img = image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(
            32,
            32,
            image::Rgb([245, 245, 240]),
        ));
        let mut cur = std::io::Cursor::new(Vec::new());
        img.write_to(&mut cur, image::ImageFormat::Png)
            .expect("encode tiny png");
        let png = cur.into_inner();
        let imgs: Vec<(String, Vec<u8>)> = (1..=pages)
            .map(|i| (format!("page_{i}.png"), png.clone()))
            .collect();
        unspine_pdf::image_pack::pack_images_to_pdf(&imgs).expect("pack n-page pdf")
    }

    #[tokio::test]
    async fn p1_3_pdf_admission_runs_before_page_count_and_rolls_back_on_invalid_or_overlimit_pdf()
    {
        let tmp = tempfile::tempdir().expect("tempdir");
        let mut cfg = unspine_core::AppConfig::default();
        cfg.server.public_mode = true;
        cfg.server.data_dir = tmp.path().join("jobs").to_string_lossy().into_owned();
        cfg.cache_dir = tmp.path().join("cache").to_string_lossy().into_owned();
        cfg.server.ip_max_jobs_per_day = 1;
        cfg.server.ip_max_concurrent_jobs = 1;
        cfg.server.max_concurrent_jobs = 2;
        cfg.server.max_pages_per_pdf = 1;

        let engine = crate::pipeline::PipelineEngine::new(cfg).expect("engine");
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let addr = listener.local_addr().expect("local_addr");
        let router = build_router(Arc::clone(&engine) as Arc<dyn EngineHandle>);
        let handle = tokio::spawn(async move {
            let _ = axum::serve(listener, router).await;
        });

        let make_upload = |filename: &str, bytes: &[u8]| {
            let boundary = "----unspineP13PdfBoundary";
            let mut body = Vec::new();
            body.extend_from_slice(
                format!(
                    "--{boundary}\r\nContent-Disposition: form-data; name=\"files[]\"; filename=\"{filename}\"\r\nContent-Type: application/pdf\r\n\r\n"
                )
                .as_bytes(),
            );
            body.extend_from_slice(bytes);
            body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
            let mut req = format!(
                "POST /api/jobs HTTP/1.1\r\nHost: localhost\r\nContent-Type: multipart/form-data; boundary={boundary}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            )
            .into_bytes();
            req.extend_from_slice(&body);
            req
        };

        let corrupt_pdf = b"%PDF-1.4\nthis is corrupted garbage without valid xref or pages";
        let two_page_pdf = build_n_page_pdf(2);
        let one_page_pdf = build_n_page_pdf(1);

        // 1. Corrupt PDF fails with 400 invalid_pdf and MUST roll back admitted slot & daily count.
        let r_corrupt = raw_request_bytes(addr, &make_upload("corrupt.pdf", corrupt_pdf)).await;
        assert!(
            r_corrupt.starts_with("HTTP/1.1 400 Bad Request") && r_corrupt.contains("invalid_pdf"),
            "corrupt PDF must return 400 invalid_pdf, got: {r_corrupt}"
        );
        assert_eq!(engine.get_config().await.limits.active_jobs, 0);

        // 2. Over-page-limit PDF (2 > max_pages_per_pdf=1) fails with 400 invalid_pdf and MUST roll back!
        let r_over = raw_request_bytes(addr, &make_upload("too_long.pdf", &two_page_pdf)).await;
        assert!(
            r_over.starts_with("HTTP/1.1 400 Bad Request")
                && r_over.contains("exceeding the 1 page limit"),
            "over-limit PDF must return 400 invalid_pdf, got: {r_over}"
        );
        assert_eq!(engine.get_config().await.limits.active_jobs, 0);

        // 3. Valid 1-page PDF succeeds with 201 Created (proving rollbacks preserved the 1/1 daily quota!).
        let r_ok = raw_request_bytes(addr, &make_upload("ok.pdf", &one_page_pdf)).await;
        assert!(
            r_ok.starts_with("HTTP/1.1 201 Created"),
            "valid 1-page PDF must succeed after prior rollbacks, got: {r_ok}"
        );
        tokio::time::timeout(std::time::Duration::from_secs(30), engine.wait_until_idle())
            .await
            .expect("1-page job finished deterministically");

        // 4. Now IP daily quota (1/1) is exhausted: BOTH corrupt PDF and over-limit 2-page PDF
        // MUST return 429 Too Many Requests BEFORE count_pdf_pages_fast runs (never 400)!
        let r_corrupt_after =
            raw_request_bytes(addr, &make_upload("corrupt2.pdf", corrupt_pdf)).await;
        assert!(
            r_corrupt_after.starts_with("HTTP/1.1 429 Too Many Requests")
                && r_corrupt_after.contains("ip_daily_limit"),
            "over-quota corrupt PDF must fail admission (429) BEFORE PDF parse, got: {r_corrupt_after}"
        );
        let r_over_after =
            raw_request_bytes(addr, &make_upload("too_long2.pdf", &two_page_pdf)).await;
        assert!(
            r_over_after.starts_with("HTTP/1.1 429 Too Many Requests")
                && r_over_after.contains("ip_daily_limit"),
            "over-quota 2-page PDF must fail admission (429) BEFORE page count, got: {r_over_after}"
        );

        handle.abort();
    }

    #[tokio::test]
    async fn p1_4_attack_pdfs_rejected_at_upload_with_400_invalid_file_and_admission_rollback() {
        let dir = tempfile::tempdir().expect("tempdir");
        let mut cfg = AppConfig::default();
        cfg.server.public_mode = true;
        cfg.server.data_dir = dir.path().join("jobs").to_string_lossy().to_string();
        cfg.cache_dir = dir.path().join("cache").to_string_lossy().to_string();
        cfg.server.max_pages_per_pdf = 10;
        cfg.server.ip_max_jobs_per_day = 2;
        cfg.server.ip_max_free_jobs_per_day = 2;
        cfg.server.ip_max_concurrent_jobs = 1;
        cfg.server.max_concurrent_jobs = 2;
        cfg.server.daily_budget_usd = 10.0;

        let engine = crate::pipeline::PipelineEngine::new(cfg).expect("engine");
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let addr = listener.local_addr().expect("local_addr");
        let router = build_router(Arc::clone(&engine) as Arc<dyn EngineHandle>);
        let handle = tokio::spawn(async move {
            let _ = axum::serve(listener, router).await;
        });

        let make_raw_pdf = |objs: &[Vec<u8>]| -> Vec<u8> {
            let mut out = b"%PDF-1.4\n".to_vec();
            let mut offs = vec![0usize];
            for (idx, body) in objs.iter().enumerate() {
                offs.push(out.len());
                out.extend_from_slice(format!("{} 0 obj\n", idx + 1).as_bytes());
                out.extend_from_slice(body);
                out.extend_from_slice(b"\nendobj\n");
            }
            let xref = out.len();
            out.extend_from_slice(
                format!("xref\n0 {}\n0000000000 65535 f \n", objs.len() + 1).as_bytes(),
            );
            for &off in &offs[1..] {
                out.extend_from_slice(format!("{off:010} 00000 n \n").as_bytes());
            }
            out.extend_from_slice(
                format!(
                    "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
                    objs.len() + 1
                )
                .as_bytes(),
            );
            out
        };

        // Attack 1: deep q-stack bomb (500 unclosed `q\n` operators > 128 cap).
        let q_stream = b"q\n".repeat(500);
        let attack1_q = make_raw_pdf(&[
            b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
            b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
            b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R >>".to_vec(),
            [
                format!("<< /Length {} >>\nstream\n", q_stream.len()).into_bytes(),
                q_stream,
                b"\nendstream".to_vec(),
            ]
            .concat(),
        ]);

        // Attack 2: 4096-byte font key + 250,000 `() Tj` flood (> 200,000 text-op cap).
        let font_key = vec![b'F'; 4096];
        let mut tj_stream = Vec::with_capacity(4200 + 250_000 * 6);
        tj_stream.extend_from_slice(b"BT\n/");
        tj_stream.extend_from_slice(&font_key);
        tj_stream.extend_from_slice(b" 12 Tf\n");
        for _ in 0..250_000 {
            tj_stream.extend_from_slice(b"() Tj\n");
        }
        tj_stream.extend_from_slice(b"ET\n");
        let attack2_tj = make_raw_pdf(&[
            b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
            b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
            [
                b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R /Resources << /Font << /"
                    .to_vec(),
                font_key,
                b" 5 0 R >> >> >>".to_vec(),
            ]
            .concat(),
            [
                format!("<< /Length {} >>\nstream\n", tj_stream.len()).into_bytes(),
                tj_stream,
                b"\nendstream".to_vec(),
            ]
            .concat(),
            b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_vec(),
        ]);

        // Attack 3: Giant /MediaBox [0 0 1000000 1000000].
        let attack3_mbox = make_raw_pdf(&[
            b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
            b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
            b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 1000000 1000000] /Contents 4 0 R >>"
                .to_vec(),
            b"<< /Length 21 >>\nstream\nBT /F1 12 Tf (X) Tj ET\nendstream".to_vec(),
        ]);

        // Attack 4a: Cyclic self-referencing Form XObject.
        let attack4_cyclic = make_raw_pdf(&[
            b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
            b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
            b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << /XObject << /F1 5 0 R >> >> /Contents 4 0 R >>"
                .to_vec(),
            b"<< /Length 6 >>\nstream\n/F1 Do\nendstream".to_vec(),
            b"<< /Type /XObject /Subtype /Form /BBox [0 0 100 100] /Resources << /XObject << /F1 5 0 R >> >> /Length 6 >>\nstream\n/F1 Do\nendstream"
                .to_vec(),
        ]);

        // Attack 4b: 32-deep nested Form XObject chain.
        let mut deep_objs: Vec<Vec<u8>> = vec![
            b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
            b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
            b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << /XObject << /F1 5 0 R >> >> /Contents 4 0 R >>"
                .to_vec(),
            b"<< /Length 6 >>\nstream\n/F1 Do\nendstream".to_vec(),
        ];
        for i in 1..=32usize {
            let next_obj = 5 + i;
            if i < 32 {
                let body = format!("/F{} Do", i + 1);
                deep_objs.push(
                    format!(
                        "<< /Type /XObject /Subtype /Form /BBox [0 0 100 100] /Resources << /XObject << /F{} {next_obj} 0 R >> >> /Length {} >>\nstream\n{body}\nendstream",
                        i + 1,
                        body.len()
                    )
                    .into_bytes(),
                );
            } else {
                deep_objs.push(
                    b"<< /Type /XObject /Subtype /Form /BBox [0 0 100 100] /Length 15 >>\nstream\n0 0 10 10 re f\nendstream"
                        .to_vec(),
                );
            }
        }
        let attack4_deep = make_raw_pdf(&deep_objs);

        // Attack 4c: Exponential nested Form XObject bomb (depth=20 <= 24, 2 Do per level = 2^20 calls).
        let mut exp_objs: Vec<Vec<u8>> = vec![
            b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
            b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
            b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << /XObject << /F1 5 0 R >> >> /Contents 4 0 R >>"
                .to_vec(),
            b"<< /Length 6 >>\nstream\n/F1 Do\nendstream".to_vec(),
        ];
        for i in 1..=20usize {
            let next_obj = 5 + i;
            if i < 20 {
                let body = format!("/F{} Do\n/F{} Do", i + 1, i + 1);
                exp_objs.push(
                    format!(
                        "<< /Type /XObject /Subtype /Form /BBox [0 0 100 100] /Resources << /XObject << /F{} {next_obj} 0 R >> >> /Length {} >>\nstream\n{body}\nendstream",
                        i + 1,
                        body.len()
                    )
                    .into_bytes(),
                );
            } else {
                exp_objs.push(
                    b"<< /Type /XObject /Subtype /Form /BBox [0 0 100 100] /Length 13 >>\nstream\n0 0 1 1 re f\nendstream"
                        .to_vec(),
                );
            }
        }
        let attack4_exp = make_raw_pdf(&exp_objs);

        let upload = |path: &str, name: &str, bytes: &[u8]| -> Vec<u8> {
            let boundary = "----p14AttackBoundary";
            let mut body = Vec::new();
            body.extend_from_slice(
                format!(
                    "--{boundary}\r\nContent-Disposition: form-data; name=\"files[]\"; filename=\"{name}\"\r\nContent-Type: application/pdf\r\n\r\n"
                )
                .as_bytes(),
            );
            body.extend_from_slice(bytes);
            body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
            let mut req = format!(
                "POST {path} HTTP/1.1\r\nHost: localhost\r\nContent-Type: multipart/form-data; boundary={boundary}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            )
            .into_bytes();
            req.extend_from_slice(&body);
            req
        };

        for (label, pdf) in [
            ("attack1_q_bomb", attack1_q.as_slice()),
            ("attack2_tj_flood", attack2_tj.as_slice()),
            ("attack3_giant_mediabox", attack3_mbox.as_slice()),
            ("attack4_cyclic_form", attack4_cyclic.as_slice()),
            ("attack4_deep_form_32", attack4_deep.as_slice()),
            ("attack4_exp_form_2p20", attack4_exp.as_slice()),
        ] {
            for path in ["/api/jobs?dry_run=true", "/api/jobs"] {
                let resp =
                    raw_request_bytes(addr, &upload(path, &format!("{label}.pdf"), pdf)).await;
                assert!(
                    resp.starts_with("HTTP/1.1 400 Bad Request")
                        && resp.contains("\"invalid_file\""),
                    "{label} on {path} must return 400 invalid_file, got: {resp}"
                );
                assert_eq!(
                    engine.get_config().await.limits.active_jobs,
                    0,
                    "{label} on {path} must roll back active job slot"
                );
            }
        }

        // After 10 rejected attack uploads, daily free quota (2/day) must still be untouched,
        // and a legitimate PDF must upload & complete cleanly!
        let normal_pdf = crate::pipeline::build_minimal_fallback_pdf("Healthy Book After Attacks");
        let ok_resp = raw_request_bytes(
            addr,
            &upload("/api/jobs?dry_run=true", "healthy.pdf", &normal_pdf),
        )
        .await;
        assert!(
            ok_resp.starts_with("HTTP/1.1 201 Created"),
            "valid PDF after 10 rejected attacks must succeed (quota rolled back), got: {ok_resp}"
        );
        tokio::time::timeout(std::time::Duration::from_secs(30), engine.wait_until_idle())
            .await
            .expect("healthy dry_run finished cleanly");

        handle.abort();
    }
}
