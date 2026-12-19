use std::convert::Infallible;
use std::net::SocketAddr;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use axum::Json;
use axum::extract::{ConnectInfo, Multipart, Path, Query, State};
use axum::http::header::{
    CACHE_CONTROL, CONTENT_DISPOSITION, CONTENT_SECURITY_POLICY, CONTENT_TYPE,
};
use axum::http::{Extensions, HeaderMap, HeaderValue, StatusCode};
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::response::{IntoResponse, Response};
use futures::StreamExt;
use futures::stream::{self, Stream};
use serde::{Deserialize, Serialize};
use tokio_stream::wrappers::BroadcastStream;
use tokio_stream::wrappers::errors::BroadcastStreamRecvError;
use unspine_core::{
    AppError, HitlMode, JobEvent, JobEventKind, NormBox, Preset, ReaderProfile, ReviewAction,
    SafeConfigView,
};

use crate::engine_api::{ConfigPatch, EngineHandle, JobUploadOptions, UploadedPdf};
use crate::server::guard::extract_client_ip;

pub(crate) type AppState = Arc<dyn EngineHandle>;

/// Uniform JSON error response — never leaks secrets or internal stack traces.
#[derive(Debug, Serialize)]
pub(crate) struct ErrorEnvelope {
    error: ErrorBody,
}

#[derive(Debug, Serialize)]
struct ErrorBody {
    code: &'static str,
    message: String,
}

pub(crate) struct ApiError(pub(crate) AppError);

impl From<AppError> for ApiError {
    fn from(value: AppError) -> Self {
        Self(value)
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let (status, code) = map_app_error(&self.0);
        let body = Json(ErrorEnvelope {
            error: ErrorBody {
                code,
                message: self.0.to_string(),
            },
        });
        (status, body).into_response()
    }
}

fn map_app_error(err: &AppError) -> (StatusCode, &'static str) {
    match err {
        AppError::InvalidPdf(_) => (StatusCode::BAD_REQUEST, "invalid_pdf"),
        AppError::InvalidBbox(_) => (StatusCode::BAD_REQUEST, "invalid_bbox"),
        AppError::Config(_) => (StatusCode::BAD_REQUEST, "invalid_config"),
        AppError::StaleRevision { .. } => (StatusCode::CONFLICT, "stale_revision"),
        AppError::HumanLocked { .. } => (StatusCode::CONFLICT, "human_locked"),
        AppError::CriticalCannotAutoApprove { .. } => {
            (StatusCode::CONFLICT, "critical_cannot_auto_approve")
        }
        AppError::BudgetCapHit { .. } => (StatusCode::PAYMENT_REQUIRED, "budget_cap_hit"),
        AppError::RateLimited { .. } => (StatusCode::TOO_MANY_REQUESTS, "rate_limited"),
        AppError::NonRetryable { status, .. } => {
            let code = StatusCode::from_u16(*status).unwrap_or(StatusCode::BAD_GATEWAY);
            let mapped = if code.is_client_error() || code.is_server_error() {
                code
            } else {
                StatusCode::BAD_GATEWAY
            };
            (mapped, "provider_error")
        }
        AppError::Transient(_) => (StatusCode::BAD_GATEWAY, "transient_error"),
        AppError::TokenBudgetExhausted { .. } => {
            (StatusCode::UNPROCESSABLE_ENTITY, "token_budget_exhausted")
        }
        AppError::SlotViolation { .. } => (StatusCode::INTERNAL_SERVER_ERROR, "slot_violation"),
        AppError::Epub(_) => (StatusCode::INTERNAL_SERVER_ERROR, "epub_error"),
        AppError::Eval(_) => (StatusCode::INTERNAL_SERVER_ERROR, "eval_error"),
        AppError::Io(_) => (StatusCode::INTERNAL_SERVER_ERROR, "io_error"),
        AppError::Other(msg) => {
            let lower = msg.to_ascii_lowercase();
            if lower.contains("not found")
                || lower.contains("unknown sample")
                || lower.contains("no such")
            {
                (StatusCode::NOT_FOUND, "not_found")
            } else if lower.contains("conflict") || lower.contains("already resolved") {
                (StatusCode::CONFLICT, "conflict")
            } else {
                (StatusCode::INTERNAL_SERVER_ERROR, "internal_error")
            }
        }
    }
}

fn bad_request(code: &'static str, message: impl Into<String>) -> Response {
    (
        StatusCode::BAD_REQUEST,
        Json(ErrorEnvelope {
            error: ErrorBody {
                code,
                message: message.into(),
            },
        }),
    )
        .into_response()
}

pub(crate) async fn health() -> impl IntoResponse {
    Json(serde_json::json!({
        "status": "ok",
        "service": "unspine",
        "version": env!("CARGO_PKG_VERSION"),
    }))
}

pub(crate) async fn list_samples(State(engine): State<AppState>) -> impl IntoResponse {
    Json(engine.list_samples().await)
}

#[derive(Debug, Deserialize)]
pub(crate) struct SubmitSampleRequest {
    pub sample_id: String,
    #[serde(default = "default_sample_mode")]
    pub mode: String,
}

fn default_sample_mode() -> String {
    "replay".to_string()
}

pub(crate) async fn submit_sample(
    State(engine): State<AppState>,
    Json(req): Json<SubmitSampleRequest>,
) -> Result<impl IntoResponse, ApiError> {
    if req.sample_id.trim().is_empty() {
        return Err(ApiError(AppError::Other(
            "sample_id must not be empty".into(),
        )));
    }
    let mode = match req.mode.trim().to_ascii_lowercase().as_str() {
        "live" => "live",
        _ => "replay",
    };
    let snapshot = engine.submit_sample(req.sample_id.trim(), mode).await?;
    Ok((StatusCode::CREATED, Json(snapshot)))
}

#[derive(Debug, Deserialize)]
pub(crate) struct UploadQuery {
    #[serde(default)]
    pub dry_run: bool,
    #[serde(default)]
    pub preset: Option<Preset>,
    #[serde(default)]
    pub hitl_mode: Option<HitlMode>,
    #[serde(default)]
    pub reader_profile: Option<ReaderProfile>,
    #[serde(default)]
    pub horizontalize_vertical: Option<bool>,
}

/// Accepts multipart uploads (`files[]` or any file part), enforces `%PDF-` magic header,
/// server upload size/count/page limits, per-IP limits, and daily budget guard.
pub(crate) async fn submit_jobs(
    State(engine): State<AppState>,
    headers: HeaderMap,
    extensions: Extensions,
    Query(query): Query<UploadQuery>,
    mut multipart: Multipart,
) -> Response {
    let raw_cfg = engine.get_raw_config().await;
    let peer = extensions.get::<ConnectInfo<SocketAddr>>().map(|ci| ci.0);
    let client_ip = extract_client_ip(&headers, peer, raw_cfg.server.trust_proxy_headers);
    let max_files = raw_cfg.server.max_files_per_upload;
    let max_file_bytes = raw_cfg.server.max_upload_mb.saturating_mul(1024 * 1024);

    let mut files: Vec<UploadedPdf> = Vec::new();

    loop {
        let field = match multipart.next_field().await {
            Ok(Some(f)) => f,
            Ok(None) => break,
            Err(err) => {
                return bad_request("invalid_multipart", format!("failed to read upload: {err}"));
            }
        };

        let field_name = field.name().unwrap_or_default().to_string();
        let raw_name = field.file_name().map(str::to_string);

        // Skip non-file metadata fields silently unless they carry PDF bytes.
        if raw_name.is_none()
            && field_name != "files[]"
            && field_name != "files"
            && field_name != "file"
        {
            continue;
        }

        if max_files > 0 && files.len() >= max_files {
            return bad_request(
                "too_many_files",
                format!("maximum {max_files} PDF files allowed per upload"),
            );
        }

        let filename = sanitize_upload_filename(raw_name.as_deref().unwrap_or("document.pdf"));
        let bytes = match field.bytes().await {
            Ok(b) => b,
            Err(err) => {
                return bad_request(
                    "invalid_upload",
                    format!("failed to buffer '{filename}': {err}"),
                );
            }
        };

        if bytes.is_empty() {
            return bad_request("empty_file", format!("uploaded file '{filename}' is empty"));
        }

        if max_file_bytes > 0 && bytes.len() as u64 > max_file_bytes {
            return (
                StatusCode::PAYLOAD_TOO_LARGE,
                Json(ErrorEnvelope {
                    error: ErrorBody {
                        code: "file_too_large",
                        message: format!(
                            "'{filename}' is {:.1} MB, exceeding the {} MB upload limit",
                            bytes.len() as f64 / (1024.0 * 1024.0),
                            raw_cfg.server.max_upload_mb
                        ),
                    },
                }),
            )
                .into_response();
        }

        if !has_pdf_magic(&bytes) {
            return ApiError(AppError::InvalidPdf(format!(
                "'{filename}' does not start with a valid %PDF- header"
            )))
            .into_response();
        }

        files.push(UploadedPdf {
            filename,
            bytes: bytes.to_vec(),
        });
    }

    if files.is_empty() {
        return bad_request(
            "no_files",
            "attach at least one PDF file using the 'files[]' multipart field",
        );
    }

    let job_opts = JobUploadOptions {
        preset: query.preset,
        hitl_mode: query.hitl_mode,
        reader_profile: query.reader_profile,
        horizontalize_vertical: query.horizontalize_vertical,
    };

    match engine
        .submit_files_for_client(files, query.dry_run, &client_ip, job_opts)
        .await
    {
        Ok(batch) => (StatusCode::CREATED, Json(batch)).into_response(),
        Err(err) => ApiError(err).into_response(),
    }
}

pub(crate) fn has_pdf_magic(bytes: &[u8]) -> bool {
    bytes.len() >= 5 && bytes.starts_with(b"%PDF-")
}

fn sanitize_upload_filename(raw: &str) -> String {
    let base = raw
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or("document.pdf")
        .trim();
    let cleaned: String = base
        .chars()
        .filter(|c| !c.is_control() && *c != '"' && *c != '\'')
        .collect();
    if cleaned.is_empty() || cleaned == "." || cleaned == ".." {
        "document.pdf".to_string()
    } else if cleaned.to_ascii_lowercase().ends_with(".pdf") {
        cleaned
    } else {
        format!("{cleaned}.pdf")
    }
}

pub(crate) async fn list_jobs(State(engine): State<AppState>) -> impl IntoResponse {
    Json(engine.list_jobs().await)
}

pub(crate) async fn get_job(
    State(engine): State<AppState>,
    Path(id): Path<String>,
) -> Result<impl IntoResponse, ApiError> {
    let snap = engine.get_job(&id).await?;
    Ok(Json(snap))
}

#[derive(Debug, Deserialize)]
pub(crate) struct EventsQuery {
    pub after_seq: Option<u64>,
}

fn parse_after_seq(headers: &HeaderMap, query: &EventsQuery) -> u64 {
    if let Some(seq) = query.after_seq {
        return seq;
    }
    headers
        .get("last-event-id")
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.trim().parse::<u64>().ok())
        .unwrap_or(0)
}

pub(crate) fn job_event_type(kind: &JobEventKind) -> &'static str {
    match kind {
        JobEventKind::JobStarted { .. } => "job_started",
        JobEventKind::PreflightReady { .. } => "preflight_ready",
        JobEventKind::PageRendered { .. } => "page_rendered",
        JobEventKind::PageRouted { .. } => "page_routed",
        JobEventKind::PageRegionsDetected { .. } => "page_regions_detected",
        JobEventKind::PageScanProgress { .. } => "page_scan_progress",
        JobEventKind::PageTranscribed { .. } => "page_transcribed",
        JobEventKind::PageVerified { .. } => "page_verified",
        JobEventKind::PageRepairStarted { .. } => "page_repair_started",
        JobEventKind::RateLimitBackoff { .. } => "rate_limit_backoff",
        JobEventKind::ReviewRequired { .. } => "review_required",
        JobEventKind::ReviewResolved { .. } => "review_resolved",
        JobEventKind::PageCompleted { .. } => "page_completed",
        JobEventKind::BookAssembled { .. } => "book_assembled",
        JobEventKind::UsageUpdated { .. } => "usage_updated",
        JobEventKind::JobCompleted { .. } => "job_completed",
        JobEventKind::JobFailed { .. } => "job_failed",
    }
}

fn format_sse_event(ev: &JobEvent) -> Event {
    let base = Event::default()
        .id(ev.seq.to_string())
        .event(job_event_type(&ev.kind));
    match base.json_data(ev) {
        Ok(event) => event,
        Err(err) => Event::default()
            .event("stream_error")
            .data(format!("{{\"message\":\"{err}\"}}")),
    }
}

fn sse_response<S>(stream: S) -> Response
where
    S: Stream<Item = Result<Event, Infallible>> + Send + 'static,
{
    let sse = Sse::new(stream).keep_alive(
        KeepAlive::new()
            .interval(Duration::from_secs(15))
            .text("ping"),
    );
    let mut resp = sse.into_response();
    resp.headers_mut().insert(
        CACHE_CONTROL,
        HeaderValue::from_static("no-cache, no-transform"),
    );
    resp.headers_mut()
        .insert("x-accel-buffering", HeaderValue::from_static("no"));
    resp
}

pub(crate) async fn stream_job_events(
    State(engine): State<AppState>,
    Path(id): Path<String>,
    headers: HeaderMap,
    Query(query): Query<EventsQuery>,
) -> Result<Response, ApiError> {
    // Confirm job exists before opening SSE stream.
    let _ = engine.get_job(&id).await?;
    let mut last_seq = parse_after_seq(&headers, &query);

    // Subscribe BEFORE fetching history so no event slips between replay and live tail.
    let live_rx = engine.subscribe_job_events(&id);
    let history = engine.get_job_history(&id, last_seq).await?;

    let mut initial_items: Vec<Result<Event, Infallible>> = Vec::with_capacity(history.len());
    for ev in history {
        if ev.seq > last_seq {
            last_seq = ev.seq;
            initial_items.push(Ok(format_sse_event(&ev)));
        }
    }

    let history_stream = stream::iter(initial_items);

    let Some(rx) = live_rx else {
        return Ok(sse_response(history_stream));
    };

    let engine_for_lag = Arc::clone(&engine);
    let job_id_for_lag = id.clone();
    let seq_cursor = Arc::new(AtomicU64::new(last_seq));

    let live_stream = BroadcastStream::new(rx)
        .then(move |item| {
            let engine_ref = Arc::clone(&engine_for_lag);
            let job_id_ref = job_id_for_lag.clone();
            let cursor = Arc::clone(&seq_cursor);
            async move {
                match item {
                    Ok(ev) => {
                        let prev = cursor.fetch_max(ev.seq, Ordering::AcqRel);
                        if ev.seq > prev {
                            vec![Ok(format_sse_event(&ev))]
                        } else {
                            Vec::new()
                        }
                    }
                    Err(BroadcastStreamRecvError::Lagged(_)) => {
                        // Recover missed durable events from engine history on slow consumer lag.
                        let cur = cursor.load(Ordering::Acquire);
                        match engine_ref.get_job_history(&job_id_ref, cur).await {
                            Ok(recovered) => {
                                let mut out = Vec::with_capacity(recovered.len());
                                for ev in recovered {
                                    let prev = cursor.fetch_max(ev.seq, Ordering::AcqRel);
                                    if ev.seq > prev {
                                        out.push(Ok(format_sse_event(&ev)));
                                    }
                                }
                                out
                            }
                            Err(_) => Vec::new(),
                        }
                    }
                }
            }
        })
        .flat_map(stream::iter);

    Ok(sse_response(history_stream.chain(live_stream)))
}

pub(crate) async fn stream_all_events(State(engine): State<AppState>) -> Response {
    let rx = engine.subscribe_all_events();
    let jobs = engine.list_jobs().await;
    let init_event = Event::default()
        .event("queue_snapshot")
        .json_data(&jobs)
        .unwrap_or_else(|_| Event::default().event("queue_snapshot").data("[]"));

    let init_stream = stream::once(async move { Ok::<Event, Infallible>(init_event) });
    let live_stream = BroadcastStream::new(rx).filter_map(|res| async move {
        match res {
            Ok(ev) => Some(Ok::<Event, Infallible>(format_sse_event(&ev))),
            Err(BroadcastStreamRecvError::Lagged(_)) => None,
        }
    });

    sse_response(init_stream.chain(live_stream))
}

pub(crate) async fn pause_job(
    State(engine): State<AppState>,
    Path(id): Path<String>,
) -> Result<impl IntoResponse, ApiError> {
    Ok(Json(engine.pause_job(&id).await?))
}

pub(crate) async fn resume_job(
    State(engine): State<AppState>,
    Path(id): Path<String>,
) -> Result<impl IntoResponse, ApiError> {
    Ok(Json(engine.resume_job(&id).await?))
}

pub(crate) async fn cancel_job(
    State(engine): State<AppState>,
    Path(id): Path<String>,
) -> Result<impl IntoResponse, ApiError> {
    Ok(Json(engine.cancel_job(&id).await?))
}

#[derive(Debug, Deserialize)]
pub(crate) struct ReviewsQuery {
    pub status: Option<String>,
}

pub(crate) async fn list_reviews(
    State(engine): State<AppState>,
    Path(id): Path<String>,
    Query(query): Query<ReviewsQuery>,
) -> Result<impl IntoResponse, ApiError> {
    Ok(Json(
        engine.list_reviews(&id, query.status.as_deref()).await?,
    ))
}

pub(crate) async fn resolve_review(
    State(engine): State<AppState>,
    Path((id, review_id)): Path<(String, String)>,
    Json(action): Json<ReviewAction>,
) -> Result<impl IntoResponse, ApiError> {
    Ok(Json(engine.resolve_review(&id, &review_id, action).await?))
}

pub(crate) async fn get_config(State(engine): State<AppState>) -> Json<SafeConfigView> {
    Json(engine.get_config().await)
}

pub(crate) async fn update_config(
    State(engine): State<AppState>,
    Json(patch): Json<ConfigPatch>,
) -> Response {
    let raw_cfg = engine.get_raw_config().await;
    if raw_cfg.server.public_mode {
        return (
            StatusCode::FORBIDDEN,
            Json(ErrorEnvelope {
                error: ErrorBody {
                    code: "forbidden_in_public_mode",
                    message: "Global server configuration is locked in public deployment mode. Per-job options can be selected when uploading.".into(),
                },
            }),
        )
            .into_response();
    }
    match engine.update_config(patch).await {
        Ok(view) => Json(view).into_response(),
        Err(err) => ApiError(err).into_response(),
    }
}

pub(crate) async fn test_config(State(engine): State<AppState>) -> Response {
    let raw_cfg = engine.get_raw_config().await;
    if raw_cfg.server.public_mode {
        return (
            StatusCode::FORBIDDEN,
            Json(ErrorEnvelope {
                error: ErrorBody {
                    code: "forbidden_in_public_mode",
                    message: "Provider connection testing is disabled in public deployment mode."
                        .into(),
                },
            }),
        )
            .into_response();
    }
    Json(engine.test_config().await).into_response()
}

#[derive(Debug, Deserialize)]
pub(crate) struct PageImageQuery {
    #[serde(default)]
    pub variant: Option<String>,
}

pub(crate) async fn get_page_image(
    State(engine): State<AppState>,
    Path((id, page_num)): Path<(String, u32)>,
    Query(query): Query<PageImageQuery>,
) -> Result<Response, ApiError> {
    let hd = matches!(query.variant.as_deref(), Some("hd"));
    let (bytes, mime) = engine.get_page_image(&id, page_num, hd).await?;
    Ok(binary_response(bytes, mime, "private, max-age=3600", None))
}

#[derive(Debug, Deserialize)]
pub(crate) struct CropQuery {
    pub top: f32,
    pub bottom: f32,
    pub left: f32,
    pub right: f32,
    #[serde(default = "default_halo")]
    pub halo: u32,
}

fn default_halo() -> u32 {
    24
}

pub(crate) async fn get_page_crop(
    State(engine): State<AppState>,
    Path((id, page_num)): Path<(String, u32)>,
    Query(query): Query<CropQuery>,
) -> Result<Response, ApiError> {
    let bbox = NormBox::try_new(query.top, query.bottom, query.left, query.right)?;
    let halo = query.halo.min(128);
    let (bytes, mime) = engine.get_page_crop(&id, page_num, bbox, halo).await?;
    Ok(binary_response(bytes, mime, "private, max-age=60", None))
}

pub(crate) async fn get_asset(
    State(engine): State<AppState>,
    Path((id, asset_id)): Path<(String, String)>,
) -> Result<Response, ApiError> {
    if !is_safe_segment(&asset_id) {
        return Err(ApiError(AppError::Other("invalid asset id".into())));
    }
    let (bytes, mime) = engine.get_asset(&id, &asset_id).await?;
    Ok(binary_response(
        bytes,
        &mime,
        "private, max-age=86400, immutable",
        None,
    ))
}

pub(crate) async fn list_chapters(
    State(engine): State<AppState>,
    Path(id): Path<String>,
) -> Result<impl IntoResponse, ApiError> {
    Ok(Json(engine.list_chapters(&id).await?))
}

pub(crate) async fn get_chapter_html(
    State(engine): State<AppState>,
    Path((id, chapter_id)): Path<(String, String)>,
) -> Result<Response, ApiError> {
    if !is_safe_segment(&chapter_id) {
        return Err(ApiError(AppError::Other("invalid chapter id".into())));
    }
    let html = engine.render_chapter_html(&id, &chapter_id).await?;
    let mut resp = (StatusCode::OK, html).into_response();
    resp.headers_mut().insert(
        CONTENT_TYPE,
        HeaderValue::from_static("text/html; charset=utf-8"),
    );
    // Strict CSP: converted PDF content must never execute scripts in the preview iframe.
    resp.headers_mut().insert(
        CONTENT_SECURITY_POLICY,
        HeaderValue::from_static(
            "default-src 'none'; img-src 'self' data:; style-src 'self' 'unsafe-inline'; font-src 'self' data:",
        ),
    );
    resp.headers_mut()
        .insert(CACHE_CONTROL, HeaderValue::from_static("no-cache"));
    Ok(resp)
}

pub(crate) async fn get_epub_css(
    State(engine): State<AppState>,
    Path(id): Path<String>,
) -> Result<Response, ApiError> {
    let css = engine.get_epub_css(&id).await?;
    let mut resp = (StatusCode::OK, css).into_response();
    resp.headers_mut().insert(
        CONTENT_TYPE,
        HeaderValue::from_static("text/css; charset=utf-8"),
    );
    resp.headers_mut()
        .insert(CACHE_CONTROL, HeaderValue::from_static("no-cache"));
    Ok(resp)
}

pub(crate) async fn download_epub(
    State(engine): State<AppState>,
    Path(id): Path<String>,
) -> Result<Response, ApiError> {
    let (filename, bytes) = engine.get_epub_bytes(&id).await?;
    let disposition = content_disposition_attachment(&filename, "book.epub");
    Ok(binary_response(
        bytes,
        "application/epub+zip",
        "no-cache",
        Some(disposition),
    ))
}

pub(crate) async fn download_batch_zip(
    State(engine): State<AppState>,
    Path(batch_id): Path<String>,
) -> Result<Response, ApiError> {
    if !is_safe_segment(&batch_id) {
        return Err(ApiError(AppError::Other("invalid batch id".into())));
    }
    let bytes = engine.get_batch_zip(&batch_id).await?;
    let filename = format!("unspine-{batch_id}.zip");
    let disposition = content_disposition_attachment(&filename, "unspine-batch.zip");
    Ok(binary_response(
        bytes,
        "application/zip",
        "no-cache",
        Some(disposition),
    ))
}

pub(crate) async fn get_report(
    State(engine): State<AppState>,
    Path(id): Path<String>,
) -> Result<impl IntoResponse, ApiError> {
    Ok(Json(engine.get_verify_report(&id).await?))
}

fn binary_response(
    bytes: Vec<u8>,
    mime: &str,
    cache_control: &'static str,
    content_disposition: Option<String>,
) -> Response {
    let mut resp = (StatusCode::OK, bytes).into_response();
    if let Ok(val) = HeaderValue::from_str(mime) {
        resp.headers_mut().insert(CONTENT_TYPE, val);
    }
    resp.headers_mut()
        .insert(CACHE_CONTROL, HeaderValue::from_static(cache_control));
    if let Some(cd) = content_disposition
        && let Ok(val) = HeaderValue::from_str(&cd)
    {
        resp.headers_mut().insert(CONTENT_DISPOSITION, val);
    }
    resp
}

pub(crate) fn is_safe_segment(seg: &str) -> bool {
    !seg.is_empty()
        && seg.len() <= 160
        && !seg.contains("..")
        && !seg.contains('/')
        && !seg.contains('\\')
        && !seg.chars().any(char::is_control)
}

fn content_disposition_attachment(filename: &str, fallback_ascii: &str) -> String {
    let clean: String = filename
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(fallback_ascii)
        .chars()
        .filter(|c| !c.is_control() && *c != '"' && *c != ';')
        .collect();
    let final_name = if clean.trim().is_empty() {
        fallback_ascii
    } else {
        clean.trim()
    };
    let ascii: String = final_name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | ' ') {
                c
            } else {
                '_'
            }
        })
        .collect();
    let encoded = percent_encode_utf8(final_name);
    format!("attachment; filename=\"{ascii}\"; filename*=UTF-8''{encoded}")
}

fn percent_encode_utf8(input: &str) -> String {
    let mut out = String::with_capacity(input.len() * 2);
    for b in input.as_bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(*b as char);
        } else {
            use std::fmt::Write;
            let _ = write!(&mut out, "%{b:02X}");
        }
    }
    out
}
