use std::convert::Infallible;
use std::net::SocketAddr;
use std::sync::Arc;
use std::sync::LazyLock;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use axum::Json;
use axum::extract::{ConnectInfo, Multipart, Path, Query, State};
use axum::http::header::{
    CACHE_CONTROL, CONTENT_DISPOSITION, CONTENT_SECURITY_POLICY, CONTENT_TYPE, COOKIE, SET_COOKIE,
};
use axum::http::{Extensions, HeaderMap, HeaderValue, StatusCode};
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::response::{IntoResponse, Response};
use futures::StreamExt;
use futures::stream::{self, Stream};
use serde::{Deserialize, Serialize};
use tokio::sync::{Semaphore, watch};
use tokio_stream::wrappers::BroadcastStream;
use tokio_stream::wrappers::errors::BroadcastStreamRecvError;

static UPLOAD_READ_SEMAPHORE: LazyLock<Arc<Semaphore>> =
    LazyLock::new(|| Arc::new(Semaphore::new(4)));
const UPLOAD_READ_PERMIT_TIMEOUT: Duration = Duration::from_secs(5);
const UPLOAD_BODY_READ_TIMEOUT: Duration = Duration::from_secs(60);
use unspine_core::{
    AppError, ChatScope, HitlMode, JobEvent, JobEventKind, NormBox, Preset, ReaderProfile,
    ReviewAction, RuleSet, SafeConfigView,
};
use unspine_pdf::image_pack::{
    SUPPORTED_IMAGE_EXTENSIONS, is_supported_image_magic, natural_cmp,
    pack_images_to_pdf_with_limits,
};

use crate::chat_edit::GlobalRuleRef;
use crate::engine_api::{ChapterSummary, ConfigPatch, EngineHandle, JobUploadOptions, UploadedPdf};
use crate::rules_store::{
    CreateRuleRequest, MAX_RULES_MULTIPART_BYTES, UpdateRuleRequest, hash_owner_session_key,
    infer_rule_action_and_category, parse_rule_category_alias, parse_rules_json_strict,
};
use crate::server::guard::{
    PUBLIC_IP_UPLOAD_LIMITER, PUBLIC_UPLOAD_DECODE_SEMAPHORE, REQUEST_CLIENT_IP,
    UPLOAD_DECODE_PERMIT_TIMEOUT, UPLOAD_DECODE_SEMAPHORE, extract_client_ip, format_usd,
    run_blocking_with_decode_permit,
};
use crate::server::telemetry::{classify_preflight_reject_reason, record_preflight_rejection};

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
        let message = match &self.0 {
            AppError::BudgetCapHit { spent_usd, cap_usd } => format!(
                "daily_budget_exceeded: cost budget cap exceeded (spent {} / cap {} USD). Resets at 00:00 UTC.",
                format_usd(*spent_usd),
                format_usd(*cap_usd),
            ),
            other => other.to_string(),
        };
        let body = Json(ErrorEnvelope {
            error: ErrorBody { code, message },
        });
        (status, body).into_response()
    }
}

fn map_app_error(err: &AppError) -> (StatusCode, &'static str) {
    match err {
        AppError::InvalidPdf(msg) => {
            if msg.starts_with("pdf_safety_rejected:") || msg.starts_with("pdf_resource_limit:") {
                (StatusCode::BAD_REQUEST, "invalid_file")
            } else {
                (StatusCode::BAD_REQUEST, "invalid_pdf")
            }
        }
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
        AppError::VlmInvalidOutput { .. } => (StatusCode::BAD_GATEWAY, "vlm_invalid_output"),
        AppError::SlotViolation { .. } => (StatusCode::INTERNAL_SERVER_ERROR, "slot_violation"),
        AppError::Epub(_) => (StatusCode::INTERNAL_SERVER_ERROR, "epub_error"),
        AppError::Eval(_) => (StatusCode::INTERNAL_SERVER_ERROR, "eval_error"),
        AppError::Io(_) => (StatusCode::INTERNAL_SERVER_ERROR, "io_error"),
        AppError::Other(msg) => {
            let lower = msg.to_ascii_lowercase();
            if lower.starts_with("invalid_rules:")
                || lower.starts_with("invalid_edit_ops:")
                || lower.starts_with("invalid_chat_plan:")
                || lower.starts_with("not_available_for_sample:")
                || lower.contains("invalid asset id")
                || lower.contains("invalid chapter id")
                || lower.contains("invalid batch id")
            {
                let code = if lower.starts_with("invalid_rules:") {
                    "invalid_rules"
                } else if lower.starts_with("not_available_for_sample:") {
                    "not_available_for_sample"
                } else {
                    "invalid_parameter"
                };
                (StatusCode::BAD_REQUEST, code)
            } else if lower.starts_with("edit_validation_failed:") {
                (StatusCode::UNPROCESSABLE_ENTITY, "edit_validation_failed")
            } else if lower.starts_with("chat_busy:") {
                (StatusCode::CONFLICT, "chat_busy")
            } else if lower.starts_with("review_blocked_by_chat_edits:") {
                (StatusCode::CONFLICT, "review_blocked_by_chat_edits")
            } else if lower.starts_with("nothing_to_undo:") {
                (StatusCode::CONFLICT, "nothing_to_undo")
            } else if lower.starts_with("job_not_ready:") {
                (StatusCode::CONFLICT, "job_not_ready")
            } else if lower.starts_with("chat_provider_unavailable:") {
                (StatusCode::SERVICE_UNAVAILABLE, "chat_provider_unavailable")
            } else if lower.starts_with("storage_full:") {
                (StatusCode::SERVICE_UNAVAILABLE, "storage_full")
            } else if lower.contains("epub not ready") {
                (StatusCode::CONFLICT, "epub_not_ready")
            } else if lower.contains("not found")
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

const OWNER_COOKIE_NAME: &str = "unspine_owner";
const OWNER_COOKIE_MAX_AGE_SECS: u64 = 60 * 60 * 24 * 7;

fn generate_owner_token() -> String {
    format!(
        "{}{}",
        uuid::Uuid::new_v4().simple(),
        uuid::Uuid::new_v4().simple()
    )
}

fn is_valid_owner_token(token: &str) -> bool {
    token.len() == 64 && token.bytes().all(|b| b.is_ascii_hexdigit())
}

fn constant_time_eq(a: &str, b: &str) -> bool {
    let ab = a.as_bytes();
    let bb = b.as_bytes();
    if ab.len() != bb.len() {
        return false;
    }
    let mut diff = 0u8;
    for (&x, &y) in ab.iter().zip(bb.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

fn extract_owner_cookie(headers: &HeaderMap) -> Option<String> {
    for val in headers.get_all(COOKIE) {
        let Ok(raw) = val.to_str() else { continue };
        for part in raw.split(';') {
            let trimmed = part.trim();
            if let Some(rest) = trimmed.strip_prefix(OWNER_COOKIE_NAME)
                && let Some(tok) = rest.trim_start().strip_prefix('=')
            {
                let tok = tok.trim();
                if is_valid_owner_token(tok) {
                    return Some(tok.to_string());
                }
            }
        }
    }
    None
}

fn is_loopback_host(host_header: &str) -> bool {
    let raw = host_header.trim();
    let host = if let Some(rest) = raw.strip_prefix('[') {
        rest.split(']').next().unwrap_or(raw)
    } else {
        raw.split(':').next().unwrap_or(raw)
    };
    let h = host.trim().to_ascii_lowercase();
    matches!(h.as_str(), "localhost" | "127.0.0.1" | "::1")
}

fn should_set_secure_cookie(headers: &HeaderMap) -> bool {
    if let Some(proto) = headers
        .get("x-forwarded-proto")
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.split(',').next())
        && proto.trim().eq_ignore_ascii_case("https")
    {
        return true;
    }
    if let Some(fwd) = headers.get("forwarded").and_then(|v| v.to_str().ok()) {
        for entry in fwd.split(',') {
            for part in entry.split(';') {
                let p = part.trim();
                if let Some((k, v)) = p.split_once('=')
                    && k.trim().eq_ignore_ascii_case("proto")
                    && v.trim().trim_matches('"').eq_ignore_ascii_case("https")
                {
                    return true;
                }
            }
        }
    }
    match headers.get("host").and_then(|v| v.to_str().ok()) {
        Some(host) if !host.trim().is_empty() => !is_loopback_host(host),
        // Fail-closed: emit Secure when Host is absent.
        _ => true,
    }
}

fn build_owner_set_cookie(token: &str, secure: bool) -> HeaderValue {
    let secure_attr = if secure { "; Secure" } else { "" };
    let val = format!(
        "{OWNER_COOKIE_NAME}={token}; HttpOnly{secure_attr}; SameSite=Lax; Path=/; Max-Age={OWNER_COOKIE_MAX_AGE_SECS}"
    );
    HeaderValue::from_str(&val).expect("valid hex cookie value")
}

fn not_found_response(message: impl Into<String>) -> Response {
    (
        StatusCode::NOT_FOUND,
        Json(ErrorEnvelope {
            error: ErrorBody {
                code: "not_found",
                message: message.into(),
            },
        }),
    )
        .into_response()
}

async fn require_job_access(
    engine: &AppState,
    headers: &HeaderMap,
    job_id: &str,
) -> Result<(), Response> {
    let raw_cfg = engine.get_raw_config().await;
    if !raw_cfg.server.public_mode {
        return Ok(());
    }
    let Some(req_tok) = extract_owner_cookie(headers) else {
        return Err(not_found_response("Job not found"));
    };
    let Some(owner) = engine.job_owner(job_id).await else {
        return Err(not_found_response("Job not found"));
    };
    if constant_time_eq(&req_tok, &owner) {
        Ok(())
    } else {
        Err(not_found_response("Job not found"))
    }
}

async fn require_batch_access(
    engine: &AppState,
    headers: &HeaderMap,
    batch_id: &str,
) -> Result<(), Response> {
    let raw_cfg = engine.get_raw_config().await;
    if !raw_cfg.server.public_mode {
        return Ok(());
    }
    let Some(req_tok) = extract_owner_cookie(headers) else {
        return Err(not_found_response("Batch not found"));
    };
    let Some(owner) = engine.batch_owner(batch_id).await else {
        return Err(not_found_response("Batch not found"));
    };
    if constant_time_eq(&req_tok, &owner) {
        Ok(())
    } else {
        Err(not_found_response("Batch not found"))
    }
}

fn resolve_or_mint_owner(
    public_mode: bool,
    headers: &HeaderMap,
) -> (Option<String>, Option<HeaderValue>) {
    if !public_mode {
        return (None, None);
    }
    if let Some(existing) = extract_owner_cookie(headers) {
        (Some(existing), None)
    } else {
        let minted = generate_owner_token();
        let cookie = build_owner_set_cookie(&minted, should_set_secure_cookie(headers));
        (Some(minted), Some(cookie))
    }
}

pub(crate) async fn submit_sample(
    State(engine): State<AppState>,
    headers: HeaderMap,
    extensions: Extensions,
    Json(req): Json<SubmitSampleRequest>,
) -> Response {
    if req.sample_id.trim().is_empty() {
        return ApiError(AppError::Other("sample_id must not be empty".into())).into_response();
    }
    let mode = match req.mode.trim().to_ascii_lowercase().as_str() {
        "live" => "live",
        _ => "replay",
    };
    let raw_cfg = engine.get_raw_config().await;
    let peer = extensions.get::<ConnectInfo<SocketAddr>>().map(|ci| ci.0);
    let client_ip = extract_client_ip(&headers, peer, raw_cfg.server.trust_proxy_headers);
    let (owner_token, set_cookie) = resolve_or_mint_owner(raw_cfg.server.public_mode, &headers);
    match REQUEST_CLIENT_IP
        .scope(
            client_ip,
            engine.submit_sample_with_owner(req.sample_id.trim(), mode, owner_token),
        )
        .await
    {
        Ok(snapshot) => {
            let mut resp = (StatusCode::CREATED, Json(snapshot)).into_response();
            if let Some(cookie) = set_cookie {
                resp.headers_mut().append(SET_COOKIE, cookie);
            }
            resp
        }
        Err(err) => ApiError(err).into_response(),
    }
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

/// Accepts multipart uploads (`files[]` or any file part) of PDFs and/or raster images
/// (PNG, JPEG, WebP, GIF, BMP, TIFF), enforcing magic-header checks, server upload
/// size/count/page limits, per-IP limits, and daily budget guard.
/// Multiple uploaded images are naturally sorted by filename and bundled into one multi-page EPUB job.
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

    // Pre-body admission check BEFORE reading a single byte of the multipart upload.
    if let Err(err) = engine
        .check_upload_admission(&client_ip, 1, query.dry_run)
        .await
    {
        return ApiError(err).into_response();
    }

    // Per-IP concurrent upload cap in public_mode BEFORE touching the global read semaphore,
    // so one client sending multiple slow uploads cannot starve unrelated visitors' uploads.
    let ip_read_permit = if raw_cfg.server.public_mode {
        let engine_scope = Arc::as_ptr(&engine) as *const () as usize;
        match PUBLIC_IP_UPLOAD_LIMITER.try_acquire_owned_scoped(engine_scope, &client_ip) {
            Ok(permit) => Some(permit),
            Err(err) => return ApiError(err).into_response(),
        }
    } else {
        None
    };

    // Bound simultaneous upload body readers globally so slow/large uploads cannot exhaust RAM.
    let read_permit = match tokio::time::timeout(
        UPLOAD_READ_PERMIT_TIMEOUT,
        Arc::clone(&*UPLOAD_READ_SEMAPHORE).acquire_owned(),
    )
    .await
    {
        Ok(Ok(permit)) => permit,
        _ => {
            return ApiError(AppError::RateLimited {
                status: 429,
                retry_after_secs: Some(5),
                message:
                    "server_busy: Too many concurrent uploads in progress. Please retry shortly."
                        .into(),
            })
            .into_response();
        }
    };

    let max_files = raw_cfg.server.max_files_per_upload;
    let max_pages = raw_cfg.server.max_pages_per_pdf;
    let max_file_bytes = raw_cfg.server.max_upload_mb.saturating_mul(1024 * 1024);

    let mut pdf_files: Vec<UploadedPdf> = Vec::new();
    let mut image_files: Vec<(String, Vec<u8>)> = Vec::new();
    let mut doc_rules_raw: Option<Vec<u8>> = None;
    let mut global_rules_raw: Option<Vec<u8>> = None;
    let mut bypass_global_rules = false;

    let read_res: Result<(), Response> = tokio::time::timeout(UPLOAD_BODY_READ_TIMEOUT, async {
        loop {
            let mut field = match multipart.next_field().await {
                Ok(Some(f)) => f,
                Ok(None) => break,
                Err(err) => {
                    let msg = err.to_string();
                    if is_body_limit_error(&msg) {
                        return Err((
                            StatusCode::PAYLOAD_TOO_LARGE,
                            Json(ErrorEnvelope {
                                error: ErrorBody {
                                    code: "file_too_large",
                                    message: "upload exceeded server body size limit".into(),
                                },
                            }),
                        )
                            .into_response());
                    }
                    return Err(bad_request(
                        "invalid_multipart",
                        format!("failed to read upload: {msg}"),
                    ));
                }
            };

            let field_name = field.name().unwrap_or_default().to_string();
            let raw_name = field.file_name().map(str::to_string);

            // Handle bounded rules/metadata multipart fields explicitly.
            if raw_name.is_none()
                && matches!(
                    field_name.as_str(),
                    "doc_rules" | "global_rules" | "bypass_global_rules"
                )
            {
                let cap = if field_name == "bypass_global_rules" {
                    64
                } else {
                    MAX_RULES_MULTIPART_BYTES
                };
                let mut buf = Vec::new();
                loop {
                    match field.chunk().await {
                        Ok(Some(chunk)) => {
                            if buf.len().saturating_add(chunk.len()) > cap {
                                return Err(bad_request(
                                    "invalid_rules",
                                    format!("'{field_name}' field exceeded {cap} byte limit"),
                                ));
                            }
                            buf.extend_from_slice(&chunk);
                        }
                        Ok(None) => break,
                        Err(err) => {
                            return Err(bad_request(
                                "invalid_rules",
                                format!("failed to read '{field_name}': {err}"),
                            ));
                        }
                    }
                }
                match field_name.as_str() {
                    "doc_rules" => doc_rules_raw = Some(buf),
                    "global_rules" => global_rules_raw = Some(buf),
                    "bypass_global_rules" => {
                        let s = String::from_utf8_lossy(&buf);
                        bypass_global_rules = matches!(
                            s.trim().to_ascii_lowercase().as_str(),
                            "true" | "1" | "yes"
                        );
                    }
                    _ => {}
                }
                continue;
            }

            // Skip other non-file metadata fields silently unless they carry file bytes.
            if raw_name.is_none()
                && field_name != "files[]"
                && field_name != "files"
                && field_name != "file"
            {
                continue;
            }

            let raw_label = raw_name.as_deref().unwrap_or("document.pdf");
            let display_label = raw_name.as_deref().unwrap_or("upload");
            let mut bytes = Vec::new();
            loop {
                match field.chunk().await {
                    Ok(Some(chunk)) => {
                        let next_len = bytes.len().saturating_add(chunk.len());
                        if max_file_bytes > 0 && next_len as u64 > max_file_bytes {
                            let safe_name = sanitize_display_filename(display_label);
                            return Err((
                                StatusCode::PAYLOAD_TOO_LARGE,
                                Json(ErrorEnvelope {
                                    error: ErrorBody {
                                        code: "file_too_large",
                                        message: format!(
                                            "'{safe_name}' exceeded the {} MB upload limit",
                                            raw_cfg.server.max_upload_mb
                                        ),
                                    },
                                }),
                            )
                                .into_response());
                        }
                        bytes.extend_from_slice(&chunk);
                    }
                    Ok(None) => break,
                    Err(err) => {
                        let msg = err.to_string();
                        let safe_name = sanitize_display_filename(display_label);
                        if is_body_limit_error(&msg) {
                            return Err((
                                StatusCode::PAYLOAD_TOO_LARGE,
                                Json(ErrorEnvelope {
                                    error: ErrorBody {
                                        code: "file_too_large",
                                        message: format!(
                                            "'{safe_name}' exceeded upload body size limit"
                                        ),
                                    },
                                }),
                            )
                                .into_response());
                        }
                        return Err(bad_request(
                            "invalid_upload",
                            format!("failed to read '{safe_name}': {msg}"),
                        ));
                    }
                }
            }

            if bytes.is_empty() {
                let safe_name = sanitize_display_filename(display_label);
                return Err(bad_request(
                    "empty_file",
                    format!("uploaded file '{safe_name}' is empty"),
                ));
            }

            if has_pdf_magic(&bytes) {
                let filename = sanitize_upload_filename(raw_label, false);
                let projected_jobs = pdf_files.len() + 1 + usize::from(!image_files.is_empty());
                if max_files > 0 && projected_jobs > max_files {
                    return Err(bad_request(
                        "too_many_files",
                        format!("maximum {max_files} documents allowed per upload"),
                    ));
                }
                pdf_files.push(UploadedPdf { filename, bytes });
            } else if is_supported_image_magic(&bytes) {
                let filename = sanitize_upload_filename(raw_label, true);
                if max_pages > 0 && image_files.len() >= max_pages as usize {
                    return Err(bad_request(
                        "too_many_pages",
                        format!("maximum {max_pages} images allowed per combined EPUB upload"),
                    ));
                }
                let projected_jobs = pdf_files.len() + 1;
                if max_files > 0 && projected_jobs > max_files {
                    return Err(bad_request(
                        "too_many_files",
                        format!("maximum {max_files} documents allowed per upload"),
                    ));
                }
                image_files.push((filename, bytes));
            } else {
                let filename = sanitize_display_filename(display_label);
                let code = if filename.to_ascii_lowercase().ends_with(".pdf") {
                    "invalid_pdf"
                } else {
                    "invalid_file"
                };
                return Err(bad_request(
                    code,
                    format!(
                        "'{filename}' is not a valid PDF or supported image (PNG, JPEG, WebP, GIF, BMP, TIFF)"
                    ),
                ));
            }
        }
        Ok(())
    })
    .await
    .unwrap_or_else(|_| {
        Err((
            StatusCode::REQUEST_TIMEOUT,
            Json(ErrorEnvelope {
                error: ErrorBody {
                    code: "upload_timeout",
                    message: "upload body read timed out".into(),
                },
            }),
        )
            .into_response())
    });

    // Hold `read_permit` and `ip_read_permit` INSIDE the blocking decode closure (so a mid-decode
    // client disconnect cannot free permits while ~80 MB raw bytes + decoded buffers are live)
    // and keep them held through `submit_files_for_client`.
    if let Err(resp) = read_res {
        return resp;
    }

    let mut files = pdf_files;
    let (_read_permit, _ip_read_permit) = if !image_files.is_empty() {
        let projected_jobs = files.len() + 1;
        // Enforce IP/concurrency/budget pre-check BEFORE running CPU/RAM-heavy image decoding.
        if let Err(err) = engine
            .check_upload_admission(&client_ip, projected_jobs, query.dry_run)
            .await
        {
            return ApiError(err).into_response();
        }
        image_files.sort_by(|a, b| natural_cmp(&a.0, &b.0));
        let combined_filename = build_image_bundle_filename(&image_files);
        let decode_sem = if raw_cfg.server.public_mode {
            &PUBLIC_UPLOAD_DECODE_SEMAPHORE
        } else {
            &UPLOAD_DECODE_SEMAPHORE
        };
        let max_packed_bytes = max_file_bytes.min(64 * 1024 * 1024) as usize;
        let packed = run_blocking_with_decode_permit(
            decode_sem,
            UPLOAD_DECODE_PERMIT_TIMEOUT,
            "server_busy: Server is currently decoding uploaded images. Please retry shortly.",
            move || {
                let res = pack_images_to_pdf_with_limits(&image_files, max_pages, max_packed_bytes);
                drop(image_files);
                (res, read_permit, ip_read_permit)
            },
        )
        .await;
        let (pdf_bytes, rp, ip_p) = match packed {
            Ok((Ok(bytes), rp, ip_p)) => (bytes, rp, ip_p),
            Ok((Err(AppError::InvalidPdf(msg)), _rp, _ip_p)) => {
                return bad_request("invalid_file", msg);
            }
            Ok((Err(err), _rp, _ip_p)) => return ApiError(err).into_response(),
            Err(err) => return ApiError(err).into_response(),
        };
        files.push(UploadedPdf {
            filename: combined_filename,
            bytes: pdf_bytes,
        });
        (rp, ip_p)
    } else {
        (read_permit, ip_read_permit)
    };

    if files.is_empty() {
        return bad_request(
            "no_files",
            "attach at least one PDF or image file using the 'files[]' multipart field",
        );
    }

    let max_active_rules = raw_cfg.server.max_active_rules.max(1);
    let max_rule_chars = raw_cfg.server.max_rule_chars.max(1);
    let parsed_doc_rules: Option<RuleSet> = match doc_rules_raw {
        Some(raw) => match parse_rules_json_strict(&raw, max_active_rules, max_rule_chars) {
            Ok(rs) => Some(rs),
            Err(err) => return bad_request("invalid_rules", err.to_string()),
        },
        None => None,
    };
    let parsed_global_rules: Option<RuleSet> = match global_rules_raw {
        Some(raw) => match parse_rules_json_strict(&raw, max_active_rules, max_rule_chars) {
            Ok(rs) => Some(rs),
            Err(err) => return bad_request("invalid_rules", err.to_string()),
        },
        None => None,
    };

    let (owner_token, set_cookie) = resolve_or_mint_owner(raw_cfg.server.public_mode, &headers);
    let session_key = owner_token.as_deref().map(hash_owner_session_key);
    let effective_rules = engine
        .effective_upload_rules(
            session_key.as_deref(),
            parsed_global_rules.as_ref(),
            parsed_doc_rules.as_ref(),
            bypass_global_rules,
        )
        .await;
    let job_opts = JobUploadOptions {
        preset: query.preset,
        hitl_mode: query.hitl_mode,
        reader_profile: query.reader_profile,
        horizontalize_vertical: query.horizontalize_vertical,
        owner_token,
        rules: (!effective_rules.is_empty()).then_some(effective_rules),
    };

    match engine
        .submit_files_for_client(files, query.dry_run, &client_ip, job_opts)
        .await
    {
        Ok(batch) => {
            let mut resp = (StatusCode::CREATED, Json(batch)).into_response();
            if let Some(cookie) = set_cookie {
                resp.headers_mut().append(SET_COOKIE, cookie);
            }
            resp
        }
        Err(err) => {
            if let Some(reason) = classify_preflight_reject_reason(&err) {
                let _ = record_preflight_rejection(reason);
            }
            ApiError(err).into_response()
        }
    }
}

const MAX_FILENAME_BYTES: usize = 120;

fn is_body_limit_error(msg: &str) -> bool {
    let lower = msg.to_ascii_lowercase();
    lower.contains("length limit")
        || lower.contains("size limit")
        || lower.contains("body limit")
        || lower.contains("too large")
}

/// ISO 32000 permits `%PDF-` anywhere within the first 1,024 bytes of a PDF file.
pub(crate) fn has_pdf_magic(bytes: &[u8]) -> bool {
    let head = &bytes[..bytes.len().min(1024)];
    head.windows(5).any(|w| w == b"%PDF-")
}

fn truncate_utf8_bytes(s: &str, max_bytes: usize) -> &str {
    if s.len() <= max_bytes {
        return s;
    }
    let mut end = max_bytes;
    while end > 0 && !s.is_char_boundary(end) {
        end -= 1;
    }
    &s[..end]
}

/// Sanitize an uploaded filename for error messages without appending any internal extension.
fn sanitize_display_filename(raw: &str) -> String {
    let base = raw.rsplit(['/', '\\']).next().unwrap_or("upload").trim();
    let cleaned: String = base
        .chars()
        .filter(|c| !c.is_control() && *c != '"' && *c != '\'')
        .collect();
    let truncated = truncate_utf8_bytes(&cleaned, MAX_FILENAME_BYTES);
    if truncated.is_empty() || truncated == "." || truncated == ".." {
        "upload".to_string()
    } else {
        truncated.to_string()
    }
}

fn sanitize_upload_filename(raw: &str, is_image: bool) -> String {
    let fallback = if is_image {
        "image.png"
    } else {
        "document.pdf"
    };
    let base = raw.rsplit(['/', '\\']).next().unwrap_or(fallback).trim();
    let cleaned: String = base
        .chars()
        .filter(|c| !c.is_control() && *c != '"' && *c != '\'')
        .collect();
    if cleaned.is_empty() || cleaned == "." || cleaned == ".." {
        return fallback.to_string();
    }
    if is_image {
        let lower = cleaned.to_ascii_lowercase();
        let matched_ext = SUPPORTED_IMAGE_EXTENSIONS
            .iter()
            .copied()
            .find(|ext| lower.ends_with(&format!(".{ext}")));
        let (stem, ext) = if let Some(ext) = matched_ext {
            (&cleaned[..cleaned.len() - ext.len() - 1], ext)
        } else {
            (cleaned.as_str(), "png")
        };
        let suffix = format!(".{ext}");
        let stem_clean = truncate_utf8_bytes(stem, MAX_FILENAME_BYTES.saturating_sub(suffix.len()));
        if stem_clean.is_empty() || stem_clean == "." || stem_clean == ".." {
            fallback.to_string()
        } else {
            format!("{stem_clean}{suffix}")
        }
    } else {
        let has_pdf_ext = cleaned.to_ascii_lowercase().ends_with(".pdf");
        let stem = if has_pdf_ext {
            &cleaned[..cleaned.len() - 4]
        } else {
            cleaned.as_str()
        };
        let stem_clean = truncate_utf8_bytes(stem, MAX_FILENAME_BYTES - 4);
        if stem_clean.is_empty() || stem_clean == "." || stem_clean == ".." {
            "document.pdf".to_string()
        } else {
            format!("{stem_clean}.pdf")
        }
    }
}

fn build_image_bundle_filename(images: &[(String, Vec<u8>)]) -> String {
    let Some((first_name, _)) = images.first() else {
        return "images.png".to_string();
    };
    if images.len() == 1 {
        return first_name.clone();
    }
    let stem = std::path::Path::new(first_name)
        .file_stem()
        .and_then(|s| s.to_str())
        .filter(|s| !s.is_empty())
        .unwrap_or("images");
    let suffix = format!("_{}p.img", images.len());
    let stem_clean = truncate_utf8_bytes(stem, MAX_FILENAME_BYTES.saturating_sub(suffix.len()));
    format!("{stem_clean}{suffix}")
}

pub(crate) async fn list_jobs(
    State(engine): State<AppState>,
    headers: HeaderMap,
) -> impl IntoResponse {
    let raw_cfg = engine.get_raw_config().await;
    if raw_cfg.server.public_mode {
        let Some(tok) = extract_owner_cookie(&headers) else {
            return Json(Vec::new());
        };
        return Json(engine.list_jobs_for_owner(Some(&tok)).await);
    }
    Json(engine.list_jobs().await)
}

pub(crate) async fn get_job(
    State(engine): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Response {
    if let Err(resp) = require_job_access(&engine, &headers, &id).await {
        return resp;
    }
    match engine.get_job(&id).await {
        Ok(snap) => Json(snap).into_response(),
        Err(err) => ApiError(err).into_response(),
    }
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

fn stop_on_shutdown<S>(
    inner: S,
    shutdown_rx: Option<watch::Receiver<bool>>,
) -> futures::stream::BoxStream<'static, Result<Event, Infallible>>
where
    S: Stream<Item = Result<Event, Infallible>> + Send + Unpin + 'static,
{
    let Some(rx) = shutdown_rx else {
        return Box::pin(inner);
    };
    if *rx.borrow() {
        return Box::pin(stream::empty());
    }
    Box::pin(stream::unfold((inner, rx), |(mut s, mut rx)| async move {
        tokio::select! {
            _ = rx.changed() => {
                if *rx.borrow() {
                    None
                } else {
                    s.next().await.map(|item| (item, (s, rx)))
                }
            }
            next_item = s.next() => next_item.map(|item| (item, (s, rx))),
        }
    }))
}

pub(crate) async fn stream_job_events(
    State(engine): State<AppState>,
    Path(id): Path<String>,
    headers: HeaderMap,
    extensions: Extensions,
    Query(query): Query<EventsQuery>,
) -> Response {
    if let Err(resp) = require_job_access(&engine, &headers, &id).await {
        return resp;
    }
    // Confirm job exists before opening SSE stream.
    if let Err(err) = engine.get_job(&id).await {
        return ApiError(err).into_response();
    }
    let shutdown_rx = extensions.get::<watch::Receiver<bool>>().cloned();
    let mut last_seq = parse_after_seq(&headers, &query);

    // Subscribe BEFORE fetching history so no event slips between replay and live tail.
    let live_rx = engine.subscribe_job_events(&id);
    let history = match engine.get_job_history(&id, last_seq).await {
        Ok(h) => h,
        Err(err) => return ApiError(err).into_response(),
    };

    let mut initial_items: Vec<Result<Event, Infallible>> = Vec::with_capacity(history.len());
    for ev in history {
        if ev.seq > last_seq {
            last_seq = ev.seq;
            initial_items.push(Ok(format_sse_event(&ev)));
        }
    }

    let history_stream = stream::iter(initial_items);

    let Some(rx) = live_rx else {
        return sse_response(history_stream);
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

    let combined = Box::pin(history_stream.chain(live_stream));
    sse_response(stop_on_shutdown(combined, shutdown_rx))
}

pub(crate) async fn stream_all_events(
    State(engine): State<AppState>,
    headers: HeaderMap,
    extensions: Extensions,
) -> Response {
    let shutdown_rx = extensions.get::<watch::Receiver<bool>>().cloned();
    let raw_cfg = engine.get_raw_config().await;
    if raw_cfg.server.public_mode {
        let owner = extract_owner_cookie(&headers);
        let Some(owner_tok) = owner else {
            let init_event = Event::default().event("queue_snapshot").data("[]");
            let init_stream = stream::once(async move { Ok::<Event, Infallible>(init_event) });
            let combined = Box::pin(init_stream.chain(stream::pending()));
            return sse_response(stop_on_shutdown(combined, shutdown_rx));
        };
        let rx = engine.subscribe_all_events();
        let jobs = engine.list_jobs_for_owner(Some(&owner_tok)).await;
        let init_event = Event::default()
            .event("queue_snapshot")
            .json_data(&jobs)
            .unwrap_or_else(|_| Event::default().event("queue_snapshot").data("[]"));
        let init_stream = stream::once(async move { Ok::<Event, Infallible>(init_event) });
        let engine_filter = Arc::clone(&engine);
        let live_stream = BroadcastStream::new(rx).filter_map(move |res| {
            let eng = Arc::clone(&engine_filter);
            let tok = owner_tok.clone();
            async move {
                match res {
                    Ok(ev) => {
                        let owned = eng
                            .job_owner(&ev.job_id)
                            .await
                            .is_some_and(|o| constant_time_eq(&o, &tok));
                        if owned {
                            Some(Ok::<Event, Infallible>(format_sse_event(&ev)))
                        } else {
                            None
                        }
                    }
                    Err(BroadcastStreamRecvError::Lagged(_)) => None,
                }
            }
        });
        let combined = Box::pin(init_stream.chain(live_stream));
        return sse_response(stop_on_shutdown(combined, shutdown_rx));
    }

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

    let combined = Box::pin(init_stream.chain(live_stream));
    sse_response(stop_on_shutdown(combined, shutdown_rx))
}

pub(crate) async fn pause_job(
    State(engine): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Response {
    let raw_cfg = engine.get_raw_config().await;
    if raw_cfg.server.public_mode {
        return (
            StatusCode::FORBIDDEN,
            Json(ErrorEnvelope {
                error: ErrorBody {
                    code: "pause_disabled_in_public_mode",
                    message: "Pausing conversions is disabled in public deployment mode.".into(),
                },
            }),
        )
            .into_response();
    }
    if let Err(resp) = require_job_access(&engine, &headers, &id).await {
        return resp;
    }
    match engine.pause_job(&id).await {
        Ok(snap) => Json(snap).into_response(),
        Err(err) => ApiError(err).into_response(),
    }
}

pub(crate) async fn resume_job(
    State(engine): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Response {
    if let Err(resp) = require_job_access(&engine, &headers, &id).await {
        return resp;
    }
    match engine.resume_job(&id).await {
        Ok(snap) => Json(snap).into_response(),
        Err(err) => ApiError(err).into_response(),
    }
}

pub(crate) async fn cancel_job(
    State(engine): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Response {
    if let Err(resp) = require_job_access(&engine, &headers, &id).await {
        return resp;
    }
    match engine.cancel_job(&id).await {
        Ok(snap) => Json(snap).into_response(),
        Err(err) => ApiError(err).into_response(),
    }
}

#[derive(Debug, Deserialize)]
pub(crate) struct ReviewsQuery {
    pub status: Option<String>,
}

pub(crate) async fn list_reviews(
    State(engine): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Query(query): Query<ReviewsQuery>,
) -> Response {
    if let Err(resp) = require_job_access(&engine, &headers, &id).await {
        return resp;
    }
    match engine.list_reviews(&id, query.status.as_deref()).await {
        Ok(items) => Json(items).into_response(),
        Err(err) => ApiError(err).into_response(),
    }
}

pub(crate) async fn resolve_review(
    State(engine): State<AppState>,
    headers: HeaderMap,
    Path((id, review_id)): Path<(String, String)>,
    Json(action): Json<ReviewAction>,
) -> Response {
    if let Err(resp) = require_job_access(&engine, &headers, &id).await {
        return resp;
    }
    match engine.resolve_review(&id, &review_id, action).await {
        Ok(outcome) => Json(outcome).into_response(),
        Err(err) => ApiError(err).into_response(),
    }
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
    headers: HeaderMap,
    Path((id, page_num)): Path<(String, u32)>,
    Query(query): Query<PageImageQuery>,
) -> Response {
    if let Err(resp) = require_job_access(&engine, &headers, &id).await {
        return resp;
    }
    let hd = matches!(query.variant.as_deref(), Some("hd"));
    match engine.get_page_image(&id, page_num, hd).await {
        Ok((bytes, mime)) => binary_response(bytes, mime, "private, max-age=3600", None),
        Err(err) => ApiError(err).into_response(),
    }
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
    headers: HeaderMap,
    Path((id, page_num)): Path<(String, u32)>,
    Query(query): Query<CropQuery>,
) -> Response {
    if let Err(resp) = require_job_access(&engine, &headers, &id).await {
        return resp;
    }
    let bbox = match NormBox::try_new(query.top, query.bottom, query.left, query.right) {
        Ok(b) => b,
        Err(err) => return ApiError(err).into_response(),
    };
    let halo = query.halo.min(128);
    match engine.get_page_crop(&id, page_num, bbox, halo).await {
        Ok((bytes, mime)) => binary_response(bytes, mime, "private, max-age=60", None),
        Err(err) => ApiError(err).into_response(),
    }
}

pub(crate) async fn get_asset(
    State(engine): State<AppState>,
    headers: HeaderMap,
    Path((id, asset_id)): Path<(String, String)>,
) -> Response {
    if let Err(resp) = require_job_access(&engine, &headers, &id).await {
        return resp;
    }
    if !is_safe_segment(&asset_id) {
        return bad_request("invalid_parameter", "invalid asset id");
    }
    match engine.get_asset(&id, &asset_id).await {
        Ok((bytes, mime)) => {
            binary_response(bytes, &mime, "private, max-age=86400, immutable", None)
        }
        Err(err) => ApiError(err).into_response(),
    }
}

pub(crate) async fn list_chapters(
    State(engine): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Response {
    if let Err(resp) = require_job_access(&engine, &headers, &id).await {
        return resp;
    }
    match engine.list_chapters(&id).await {
        Ok(ch) => Json(ch).into_response(),
        Err(err) => ApiError(err).into_response(),
    }
}

pub(crate) async fn get_chapter_html(
    State(engine): State<AppState>,
    headers: HeaderMap,
    Path((id, chapter_id)): Path<(String, String)>,
) -> Response {
    if let Err(resp) = require_job_access(&engine, &headers, &id).await {
        return resp;
    }
    if !is_safe_segment(&chapter_id) {
        return bad_request("invalid_parameter", "invalid chapter id");
    }
    let html = match engine.render_chapter_html(&id, &chapter_id).await {
        Ok(h) => h,
        Err(err) => return ApiError(err).into_response(),
    };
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
    resp
}

pub(crate) async fn get_epub_css(
    State(engine): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Response {
    if let Err(resp) = require_job_access(&engine, &headers, &id).await {
        return resp;
    }
    let css = match engine.get_epub_css(&id).await {
        Ok(c) => c,
        Err(err) => return ApiError(err).into_response(),
    };
    let mut resp = (StatusCode::OK, css).into_response();
    resp.headers_mut().insert(
        CONTENT_TYPE,
        HeaderValue::from_static("text/css; charset=utf-8"),
    );
    resp.headers_mut()
        .insert(CACHE_CONTROL, HeaderValue::from_static("no-cache"));
    resp
}

pub(crate) async fn download_epub(
    State(engine): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Response {
    if let Err(resp) = require_job_access(&engine, &headers, &id).await {
        return resp;
    }
    match engine.get_epub_bytes(&id).await {
        Ok((filename, bytes)) => {
            let disposition = content_disposition_attachment(&filename, "book.epub");
            binary_response(bytes, "application/epub+zip", "no-cache", Some(disposition))
        }
        Err(err) => ApiError(err).into_response(),
    }
}

pub(crate) async fn list_rules(State(engine): State<AppState>, headers: HeaderMap) -> Response {
    let raw_cfg = engine.get_raw_config().await;
    let session_key = if raw_cfg.server.public_mode {
        extract_owner_cookie(&headers).map(|tok| hash_owner_session_key(&tok))
    } else {
        None
    };
    Json(engine.list_rules(session_key.as_deref()).await).into_response()
}

pub(crate) async fn create_rule(
    State(engine): State<AppState>,
    headers: HeaderMap,
    extensions: Extensions,
    Json(req): Json<CreateRuleRequest>,
) -> Response {
    let raw_cfg = engine.get_raw_config().await;
    let peer = extensions.get::<ConnectInfo<SocketAddr>>().map(|ci| ci.0);
    let client_ip = extract_client_ip(&headers, peer, raw_cfg.server.trust_proxy_headers);
    let ip_bucket = match engine.check_rule_write_rate(&client_ip).await {
        Ok(b) => b,
        Err(err) => return ApiError(err).into_response(),
    };
    let (owner_token, set_cookie) = resolve_or_mint_owner(raw_cfg.server.public_mode, &headers);
    let session_key = owner_token.as_deref().map(hash_owner_session_key);
    match engine
        .create_rule_for_ip(session_key.as_deref(), ip_bucket.as_deref(), req)
        .await
    {
        Ok((rule, rules)) => {
            let mut resp = (
                StatusCode::CREATED,
                Json(serde_json::json!({ "rule": rule, "rules": rules })),
            )
                .into_response();
            if let Some(cookie) = set_cookie {
                resp.headers_mut().append(SET_COOKIE, cookie);
            }
            resp
        }
        Err(err) => ApiError(err).into_response(),
    }
}

pub(crate) async fn update_rule(
    State(engine): State<AppState>,
    headers: HeaderMap,
    extensions: Extensions,
    Path(id): Path<String>,
    Json(patch): Json<UpdateRuleRequest>,
) -> Response {
    if !is_safe_segment(&id) {
        return bad_request("invalid_parameter", "invalid rule id");
    }
    let raw_cfg = engine.get_raw_config().await;
    let peer = extensions.get::<ConnectInfo<SocketAddr>>().map(|ci| ci.0);
    let client_ip = extract_client_ip(&headers, peer, raw_cfg.server.trust_proxy_headers);
    if let Err(err) = engine.check_rule_write_rate(&client_ip).await {
        return ApiError(err).into_response();
    }
    let (owner_token, set_cookie) = resolve_or_mint_owner(raw_cfg.server.public_mode, &headers);
    let session_key = owner_token.as_deref().map(hash_owner_session_key);
    match engine.update_rule(session_key.as_deref(), &id, patch).await {
        Ok((rule, rules)) => {
            let mut resp =
                Json(serde_json::json!({ "rule": rule, "rules": rules })).into_response();
            if let Some(cookie) = set_cookie {
                resp.headers_mut().append(SET_COOKIE, cookie);
            }
            resp
        }
        Err(err) => ApiError(err).into_response(),
    }
}

pub(crate) async fn delete_rule(
    State(engine): State<AppState>,
    headers: HeaderMap,
    extensions: Extensions,
    Path(id): Path<String>,
) -> Response {
    if !is_safe_segment(&id) {
        return bad_request("invalid_parameter", "invalid rule id");
    }
    let raw_cfg = engine.get_raw_config().await;
    let peer = extensions.get::<ConnectInfo<SocketAddr>>().map(|ci| ci.0);
    let client_ip = extract_client_ip(&headers, peer, raw_cfg.server.trust_proxy_headers);
    if let Err(err) = engine.check_rule_write_rate(&client_ip).await {
        return ApiError(err).into_response();
    }
    let (owner_token, set_cookie) = resolve_or_mint_owner(raw_cfg.server.public_mode, &headers);
    let session_key = owner_token.as_deref().map(hash_owner_session_key);
    match engine.delete_rule(session_key.as_deref(), &id).await {
        Ok(rules) => {
            let mut resp = Json(serde_json::json!({ "rules": rules })).into_response();
            if let Some(cookie) = set_cookie {
                resp.headers_mut().append(SET_COOKIE, cookie);
            }
            resp
        }
        Err(err) => ApiError(err).into_response(),
    }
}

#[derive(Debug, Deserialize)]
pub(crate) struct ApiChatTurnRequest {
    pub message: String,
    #[serde(default)]
    pub scope: ChatScope,
    #[serde(default)]
    pub active_global_rules: Vec<serde_json::Value>,
}

#[derive(Debug, Serialize)]
struct ApiChatPreviewSummary {
    updated_chapter_ids: Vec<String>,
    chapters: Vec<ChapterSummary>,
    epub_size_bytes: usize,
    validation_passed: bool,
}

fn parse_global_rule_refs(items: &[serde_json::Value]) -> Vec<GlobalRuleRef> {
    let mut out = Vec::new();
    for item in items.iter().take(50) {
        if let Some(s) = item.as_str() {
            let t = s.trim();
            if !t.is_empty() {
                out.push(GlobalRuleRef::from_instruction(t));
            }
        } else if let Some(obj) = item.as_object() {
            let inst = obj
                .get("instruction")
                .and_then(|v| v.as_str())
                .map(str::trim)
                .unwrap_or("");
            if inst.is_empty() {
                continue;
            }
            let explicit_cat = obj
                .get("category")
                .and_then(|v| v.as_str())
                .and_then(parse_rule_category_alias);
            let explicit_act = obj
                .get("action")
                .and_then(|v| {
                    serde_json::from_value::<crate::rules_store::ApiRuleAction>(v.clone()).ok()
                })
                .and_then(|a| a.into_core(300).ok());
            let (cat, act) = infer_rule_action_and_category(inst, explicit_cat, explicit_act);
            out.push(GlobalRuleRef {
                instruction: inst.chars().take(300).collect(),
                action: Some(act),
                category: Some(cat),
            });
        }
    }
    out
}

pub(crate) async fn get_chat_state(
    State(engine): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Response {
    if let Err(resp) = require_job_access(&engine, &headers, &id).await {
        return resp;
    }
    if !is_safe_segment(&id) {
        return bad_request("invalid_parameter", "invalid job id");
    }
    match engine.get_chat_state(&id).await {
        Ok(st) => Json(st).into_response(),
        Err(err) => ApiError(err).into_response(),
    }
}

pub(crate) async fn get_page_blocks(
    State(engine): State<AppState>,
    headers: HeaderMap,
    Path((id, page)): Path<(String, u32)>,
) -> Response {
    if let Err(resp) = require_job_access(&engine, &headers, &id).await {
        return resp;
    }
    if !is_safe_segment(&id) || page == 0 {
        return bad_request("invalid_parameter", "invalid job id or page number");
    }
    match engine.get_page_blocks(&id, page).await {
        Ok(res) => Json(res).into_response(),
        Err(err) => ApiError(err).into_response(),
    }
}

pub(crate) async fn post_chat_turn(
    State(engine): State<AppState>,
    headers: HeaderMap,
    extensions: Extensions,
    Path(id): Path<String>,
    Json(req): Json<ApiChatTurnRequest>,
) -> Response {
    if let Err(resp) = require_job_access(&engine, &headers, &id).await {
        return resp;
    }
    if !is_safe_segment(&id) {
        return bad_request("invalid_parameter", "invalid job id");
    }
    let raw_cfg = engine.get_raw_config().await;
    let max_msg_chars = raw_cfg.server.chat_max_message_chars.max(1);
    let trimmed = req.message.trim();
    if trimmed.is_empty() {
        return bad_request("invalid_message", "chat message must not be empty");
    }
    if trimmed.chars().count() > max_msg_chars {
        return bad_request(
            "invalid_message",
            format!("chat message exceeds {max_msg_chars} character limit"),
        );
    }
    let peer = extensions.get::<ConnectInfo<SocketAddr>>().map(|ci| ci.0);
    let client_ip = extract_client_ip(&headers, peer, raw_cfg.server.trust_proxy_headers);
    let session_key = extract_owner_cookie(&headers).map(|tok| hash_owner_session_key(&tok));
    let global_refs = parse_global_rule_refs(&req.active_global_rules);

    match engine
        .post_chat_turn(
            &id,
            trimmed.to_string(),
            req.scope,
            global_refs,
            &client_ip,
            session_key.as_deref(),
        )
        .await
    {
        Ok(res) => {
            let chapters = engine.list_chapters(&id).await.unwrap_or_default();
            let preview = ApiChatPreviewSummary {
                updated_chapter_ids: res.preview.updated_chapter_ids,
                chapters,
                epub_size_bytes: res.preview.epub_size_bytes,
                validation_passed: res.preview.validation_passed,
            };
            Json(serde_json::json!({
                "assistant_message": res.assistant_message,
                "changes": res.changes,
                "preview": preview,
                "can_undo": res.can_undo,
                "undo_depth": res.undo_depth,
                "suggested_rule": res.suggested_rule,
                "cost_usd": res.cost_usd,
                "total_cost_usd": res.total_cost_usd,
            }))
            .into_response()
        }
        Err(err) => ApiError(err).into_response(),
    }
}

pub(crate) async fn undo_chat_turn(
    State(engine): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Response {
    if let Err(resp) = require_job_access(&engine, &headers, &id).await {
        return resp;
    }
    if !is_safe_segment(&id) {
        return bad_request("invalid_parameter", "invalid job id");
    }
    match engine.undo_chat_turn(&id).await {
        Ok(res) => {
            let chapters = engine.list_chapters(&id).await.unwrap_or_default();
            let preview = ApiChatPreviewSummary {
                updated_chapter_ids: res.preview.updated_chapter_ids,
                chapters,
                epub_size_bytes: res.preview.epub_size_bytes,
                validation_passed: res.preview.validation_passed,
            };
            Json(serde_json::json!({
                "reverted_summary": res.reverted_summary,
                "undo_depth": res.undo_depth,
                "can_undo": res.can_undo,
                "preview": preview,
            }))
            .into_response()
        }
        Err(err) => ApiError(err).into_response(),
    }
}

pub(crate) async fn download_batch_zip(
    State(engine): State<AppState>,
    headers: HeaderMap,
    Path(batch_id): Path<String>,
) -> Response {
    if let Err(resp) = require_batch_access(&engine, &headers, &batch_id).await {
        return resp;
    }
    if !is_safe_segment(&batch_id) {
        return bad_request("invalid_parameter", "invalid batch id");
    }
    match engine.get_batch_zip(&batch_id).await {
        Ok(bytes) => {
            let filename = format!("unspine-{batch_id}.zip");
            let disposition = content_disposition_attachment(&filename, "unspine-batch.zip");
            binary_response(bytes, "application/zip", "no-cache", Some(disposition))
        }
        Err(err) => ApiError(err).into_response(),
    }
}

pub(crate) async fn get_report(
    State(engine): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Response {
    if let Err(resp) = require_job_access(&engine, &headers, &id).await {
        return resp;
    }
    match engine.get_verify_report(&id).await {
        Ok(rep) => Json(rep).into_response(),
        Err(err) => ApiError(err).into_response(),
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn owner_cookie_secure_flag_matches_https_or_non_loopback_host() {
        let tok = "a".repeat(64);

        // Plain HTTP loopback omits Secure while keeping HttpOnly; SameSite=Lax.
        let mut h_local = HeaderMap::new();
        h_local.insert("host", HeaderValue::from_static("127.0.0.1:8787"));
        let c_local = build_owner_set_cookie(&tok, should_set_secure_cookie(&h_local))
            .to_str()
            .unwrap()
            .to_string();
        assert!(c_local.contains("HttpOnly") && c_local.contains("SameSite=Lax"));
        assert!(!c_local.contains("Secure"), "{c_local}");

        let mut h_localhost = HeaderMap::new();
        h_localhost.insert("host", HeaderValue::from_static("localhost:8787"));
        assert!(!should_set_secure_cookie(&h_localhost));

        // Production domain ALWAYS emits Secure.
        let mut h_prod = HeaderMap::new();
        h_prod.insert("host", HeaderValue::from_static("demo.example.com"));
        let c_prod = build_owner_set_cookie(&tok, should_set_secure_cookie(&h_prod))
            .to_str()
            .unwrap()
            .to_string();
        assert!(
            c_prod.contains("HttpOnly")
                && c_prod.contains("Secure")
                && c_prod.contains("SameSite=Lax")
        );

        // X-Forwarded-Proto: https and Forwarded: proto=https emit Secure even on loopback Host.
        let mut h_xfp = HeaderMap::new();
        h_xfp.insert("host", HeaderValue::from_static("127.0.0.1:8787"));
        h_xfp.insert("x-forwarded-proto", HeaderValue::from_static("https"));
        assert!(should_set_secure_cookie(&h_xfp));

        let mut h_fwd = HeaderMap::new();
        h_fwd.insert("host", HeaderValue::from_static("localhost"));
        h_fwd.insert(
            "forwarded",
            HeaderValue::from_static("for=1.2.3.4;proto=https"),
        );
        assert!(should_set_secure_cookie(&h_fwd));
    }

    #[tokio::test]
    async fn public_mode_rules_isolation_chat_authz_and_showcase_table_to_image() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        use tokio::net::{TcpListener, TcpStream};
        use unspine_core::{AppConfig, JobStatus};

        use crate::pipeline::PipelineEngine;
        use crate::server::build_router;

        async fn http_call(
            addr: SocketAddr,
            method: &str,
            path: &str,
            cookie: Option<&str>,
            body: &str,
        ) -> (u16, String, String) {
            let mut stream = TcpStream::connect(addr).await.unwrap();
            let cookie_hdr = cookie
                .map(|c| format!("Cookie: {c}\r\n"))
                .unwrap_or_default();
            let ct_hdr = if body.is_empty() {
                ""
            } else {
                "Content-Type: application/json\r\n"
            };
            let req = format!(
                "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n{cookie_hdr}{ct_hdr}Content-Length: {}\r\n\r\n{body}",
                body.len()
            );
            stream.write_all(req.as_bytes()).await.unwrap();
            let mut raw = Vec::new();
            stream.read_to_end(&mut raw).await.unwrap();
            let text = String::from_utf8_lossy(&raw).into_owned();
            let (head, resp_body) = text.split_once("\r\n\r\n").unwrap_or((&text, ""));
            let status = head
                .lines()
                .next()
                .and_then(|l| l.split_whitespace().nth(1))
                .and_then(|s| s.parse::<u16>().ok())
                .unwrap_or(0);
            (status, head.to_string(), resp_body.to_string())
        }

        let dir = tempfile::tempdir().unwrap();
        let mut cfg = AppConfig::default();
        cfg.server.data_dir = dir.path().to_string_lossy().into_owned();
        cfg.server.public_mode = true;
        cfg.server.chat_max_turns_per_job = 20;
        cfg.server.chat_max_turns_per_day = 40;
        let engine = PipelineEngine::new(cfg).unwrap();
        let app = build_router(engine.clone() as Arc<dyn EngineHandle>);
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let srv = tokio::spawn(async move {
            let _ = axum::serve(listener, app).await;
        });

        // 1. Visitor A creates a rule without cookie -> mints cookie, never writes global_rules.json.
        let (st_a, head_a, _) = http_call(
            addr,
            "POST",
            "/api/rules",
            None,
            r#"{"title":"Tables","instruction":"모든 표는 사진으로 처리해줘"}"#,
        )
        .await;
        assert_eq!(st_a, 201);
        let set_cookie = head_a
            .lines()
            .find_map(|l| {
                let (k, v) = l.split_once(':')?;
                k.trim()
                    .eq_ignore_ascii_case("set-cookie")
                    .then(|| v.trim())
            })
            .expect("Set-Cookie minted on POST /api/rules");
        let cookie_a = set_cookie.split(';').next().unwrap().to_string();
        assert!(!dir.path().join("global_rules.json").exists());

        // Visitor B (no cookie) and Visitor C (different cookie) see empty list.
        let (st_b, _, body_b) = http_call(addr, "GET", "/api/rules", None, "").await;
        assert_eq!(st_b, 200);
        let json_b: serde_json::Value = serde_json::from_str(&body_b).unwrap();
        assert_eq!(json_b["rules"].as_array().unwrap().len(), 0);
        assert_eq!(json_b["storage_mode"], "session");

        let cookie_c = format!("{OWNER_COOKIE_NAME}={}", "c".repeat(64));
        let (st_c, _, body_c) = http_call(addr, "GET", "/api/rules", Some(&cookie_c), "").await;
        assert_eq!(st_c, 200);
        let json_c: serde_json::Value = serde_json::from_str(&body_c).unwrap();
        assert_eq!(json_c["rules"].as_array().unwrap().len(), 0);

        // 2. Submit showcase sample `ko-annual-report` as Visitor A and wait for replay completion.
        let (st_s, _, body_s) = http_call(
            addr,
            "POST",
            "/api/jobs/sample",
            Some(&cookie_a),
            r#"{"sample_id":"ko-annual-report","mode":"replay"}"#,
        )
        .await;
        assert_eq!(st_s, 201);
        let job_json: serde_json::Value = serde_json::from_str(&body_s).unwrap();
        let job_id = job_json["job_id"].as_str().unwrap().to_string();

        for _ in 0..80 {
            let snap = engine.get_job(&job_id).await.unwrap();
            if snap.status == JobStatus::Completed || snap.status == JobStatus::WaitingReview {
                break;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }

        // 3. Authz matrix: Visitor C gets 404 on every chat/blocks endpoint.
        for (method, path, body) in [
            ("GET", format!("/api/jobs/{job_id}/chat"), ""),
            (
                "POST",
                format!("/api/jobs/{job_id}/chat"),
                r#"{"message":"모든 표를 이미지로 바꿔줘"}"#,
            ),
            ("POST", format!("/api/jobs/{job_id}/chat/undo"), ""),
            ("GET", format!("/api/jobs/{job_id}/pages/1/blocks"), ""),
        ] {
            let (st, _, _) = http_call(addr, method, &path, Some(&cookie_c), body).await;
            assert_eq!(st, 404, "{method} {path}");
        }

        // 4. Visitor A gets chapter HTML containing injected data-page & data-block-id hooks.
        let (st_ch, _, ch_html) = http_call(
            addr,
            "GET",
            &format!("/api/jobs/{job_id}/chapters/ch-001/html"),
            Some(&cookie_a),
            "",
        )
        .await;
        assert_eq!(st_ch, 200);
        assert!(ch_html.contains("data-block-id=\"p0001_b003\""));
        assert!(ch_html.contains("data-page=\"1\""));

        // 5. Visitor A converts all tables to images via fast path, gets suggested_rule=None (deduped!),
        //    rebuilds valid EPUB, then undoes cleanly.
        let (st_chat, _, chat_body) = http_call(
            addr,
            "POST",
            &format!("/api/jobs/{job_id}/chat"),
            Some(&cookie_a),
            r#"{"message":"모든 표는 이미지로 바꿔줘","scope":{"mode":"document"},"active_global_rules":[{"instruction":"표는 사진으로 처리해","action":{"type":"tables_as_images"}}]}"#,
        )
        .await;
        assert_eq!(st_chat, 200, "chat failed: {chat_body}");
        let chat_json: serde_json::Value = serde_json::from_str(&chat_body).unwrap();
        assert_eq!(chat_json["preview"]["validation_passed"], true);
        assert!(
            chat_json["suggested_rule"].is_null(),
            "dedup should suppress duplicate TablesAsImages rule"
        );
        assert_eq!(chat_json["can_undo"], true);
        assert!(
            chat_json["preview"]["chapters"][0]["id"].is_string(),
            "chapters should return ChapterSummary objects"
        );
        let changes = chat_json["changes"].as_array().unwrap();
        assert!(changes.iter().any(|c| c["op"] == "convert_table_to_image"));

        // Verify rebuilt HTML switched onto live BookIR with accessible <details> fallback.
        let (st_ch2, _, ch_html2) = http_call(
            addr,
            "GET",
            &format!("/api/jobs/{job_id}/chapters/ch-001/html"),
            Some(&cookie_a),
            "",
        )
        .await;
        assert_eq!(st_ch2, 200);
        assert!(ch_html2.contains("table-fallback-text"));

        // Undo restores original HTML tables.
        let (st_undo, _, undo_body) = http_call(
            addr,
            "POST",
            &format!("/api/jobs/{job_id}/chat/undo"),
            Some(&cookie_a),
            "",
        )
        .await;
        assert_eq!(st_undo, 200, "undo failed: {undo_body}");
        let undo_json: serde_json::Value = serde_json::from_str(&undo_body).unwrap();
        assert_eq!(undo_json["can_undo"], false);
        assert_eq!(undo_json["preview"]["validation_passed"], true);

        srv.abort();
    }

    #[tokio::test]
    async fn admission_guard_enforces_chat_turn_and_budget_caps() {
        use crate::server::guard::AdmissionGuard;
        use unspine_core::ServerConfig;

        let dir = tempfile::tempdir().unwrap();
        let guard = AdmissionGuard::new(dir.path());
        let cfg = ServerConfig {
            host: "127.0.0.1".into(),
            port: 8787,
            data_dir: dir.path().to_string_lossy().into_owned(),
            max_cost_usd_cap: 1.0,
            daily_budget_usd: 1.0,
            ip_max_jobs_per_day: 10,
            ip_max_free_jobs_per_day: 10,
            ip_max_concurrent_jobs: 2,
            max_concurrent_jobs: 4,
            max_upload_mb: 10,
            max_pages_per_pdf: 50,
            max_files_per_upload: 3,
            job_ttl_secs: 3600,
            max_pause_secs: 300,
            trust_proxy_headers: false,
            public_mode: true,
            chat_max_turns_per_job: 20,
            chat_max_turns_per_day: 2,
            chat_max_message_chars: 2000,
            chat_max_cost_usd_per_job: 0.25,
            max_active_rules: 20,
            max_rule_chars: 300,
        };

        // 21st job turn -> 429
        let err_job = guard
            .try_admit_chat_turn(&cfg, "203.0.113.10", Some("s_1"), 20, 0.0, 0.01)
            .await
            .unwrap_err();
        assert!(matches!(err_job, AppError::RateLimited { .. }));

        // Exceeded job chat budget -> 402
        let err_budget = guard
            .try_admit_chat_turn(&cfg, "203.0.113.10", Some("s_1"), 0, 0.24, 0.02)
            .await
            .unwrap_err();
        assert!(matches!(err_budget, AppError::BudgetCapHit { .. }));

        // Daily IP turn limit enforced even after swapping cookie session!
        let r1 = guard
            .try_admit_chat_turn(&cfg, "203.0.113.10", Some("s_1"), 0, 0.0, 0.01)
            .await
            .unwrap();
        guard.reconcile_chat_turn(r1, 0.01, true).await;
        let r2 = guard
            .try_admit_chat_turn(&cfg, "203.0.113.10", Some("s_2"), 1, 0.01, 0.01)
            .await
            .unwrap();
        guard.reconcile_chat_turn(r2, 0.01, true).await;
        let err_ip = guard
            .try_admit_chat_turn(&cfg, "203.0.113.10", Some("s_3"), 2, 0.02, 0.01)
            .await
            .unwrap_err();
        assert!(matches!(err_ip, AppError::RateLimited { .. }));
    }
}
