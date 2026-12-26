//! OpenAI-compatible Vision LLM client (`POST {base_url}/chat/completions`) with
//! explicit `User-Agent`, prompt-cache-ordered payloads, capability auto-downgrade,
//! Untrusted-200 (`finish_reason == "length"` / empty) guards, and repetition-loop detection.

use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64_STANDARD;
use reqwest::header::RETRY_AFTER;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tokio::sync::RwLock;
use unspine_core::{
    AnchorTrust, AppError, CostEntry, LangTag, RegionBox, USER_AGENT, VisionConfig,
    WritingDirection,
};

use super::context::PageContextHint;
use super::schema::{
    PageTranscriptionV1, parse_transcription_json, system_prompt_v1, system_prompt_vlm_first,
};

#[derive(Debug, Clone)]
pub struct VlmPageRequest {
    pub page_num: u32,
    pub image_jpeg: Vec<u8>,
    pub anchor_text: Option<String>,
    pub anchor_trust: AnchorTrust,
    pub expected_slots: Vec<RegionBox>,
    pub lang_hint: Option<LangTag>,
    pub writing_dir: WritingDirection,
    pub prev_tail: Option<String>,
    pub open_thead_hint: Option<Vec<Vec<String>>>,
    /// Optional Wave-0 `BookContextSeed` + chunk-parallel `RollingState` bundle (VLM-first pipeline).
    pub context_hint: Option<PageContextHint>,
    pub max_tokens: u32,
    pub reasoning_effort: Option<String>,
    pub temperature: f32,
    pub tile_label: Option<String>,
    pub is_supervisor: bool,
    pub rules_prompt: Option<String>,
    pub rules_digest: Option<String>,
}

#[derive(Debug, Clone)]
pub struct VlmPageOutcome {
    pub raw_content: String,
    pub transcription: PageTranscriptionV1,
    pub finish_reason: String,
    pub cost: CostEntry,
    pub used_model: String,
    pub used_reasoning_effort: Option<String>,
    pub downgraded_params: Vec<String>,
}

/// Request payload for a text-only structured JSON chat completion via `OpenAiVlmClient`.
#[derive(Debug, Clone)]
pub struct TextJsonRequest {
    pub system_prompt: String,
    pub user_prompt: String,
    pub max_tokens: u32,
    pub reasoning_effort: Option<String>,
    pub temperature: f32,
    pub stage: String,
}

/// Raw validated outcome from a text-only structured JSON chat completion.
#[derive(Debug, Clone)]
pub struct TextJsonOutcome {
    pub raw_content: String,
    pub finish_reason: String,
    pub cost: CostEntry,
    pub used_model: String,
    pub used_reasoning_effort: Option<String>,
    pub downgraded_params: Vec<String>,
}

#[async_trait]
pub trait VlmProvider: Send + Sync {
    async fn transcribe_page(&self, req: VlmPageRequest) -> Result<VlmPageOutcome, AppError>;
    async fn probe(&self) -> Result<String, AppError>;
}

#[derive(Debug, Clone, Copy)]
struct CompatFlags {
    send_reasoning_effort: bool,
    send_response_format: bool,
    send_temperature: bool,
}

impl Default for CompatFlags {
    fn default() -> Self {
        Self {
            send_reasoning_effort: true,
            send_response_format: true,
            send_temperature: true,
        }
    }
}

pub struct OpenAiVlmClient {
    http: reqwest::Client,
    cfg: VisionConfig,
    compat: Arc<RwLock<CompatFlags>>,
}

impl OpenAiVlmClient {
    pub fn new(cfg: VisionConfig) -> Result<Self, AppError> {
        let http = reqwest::Client::builder()
            .user_agent(USER_AGENT)
            .timeout(Duration::from_secs(cfg.timeout_secs.max(10)))
            .build()
            .map_err(|e| AppError::Config(format!("failed to build VLM HTTP client: {e}")))?;
        Ok(Self {
            http,
            cfg,
            compat: Arc::new(RwLock::new(CompatFlags::default())),
        })
    }

    pub fn config(&self) -> &VisionConfig {
        &self.cfg
    }

    fn endpoint(&self, suffix: &str) -> String {
        format!("{}{}", self.cfg.base_url.trim_end_matches('/'), suffix)
    }

    /// Build the exact OpenAI-compatible Chat Completions JSON body using default compat flags
    /// (also useful for zero-API deterministic prompt-layout inspection & testing).
    pub fn build_request_body_json(&self, req: &VlmPageRequest) -> Value {
        let effort = req
            .reasoning_effort
            .as_deref()
            .or(self.cfg.reasoning_effort.as_deref());
        self.build_request_body(req, CompatFlags::default(), effort)
    }

    fn build_request_body(
        &self,
        req: &VlmPageRequest,
        compat: CompatFlags,
        effort_override: Option<&str>,
    ) -> Value {
        let slots_summary: Vec<Value> = req
            .expected_slots
            .iter()
            .map(|r| {
                json!({
                    "id": r.id,
                    "kind": r.kind,
                    "bbox": [r.snapped_bbox.top, r.snapped_bbox.bottom, r.snapped_bbox.left, r.snapped_bbox.right]
                })
            })
            .collect();

        let mode_label = if req.anchor_trust != AnchorTrust::None
            && req
                .anchor_text
                .as_deref()
                .is_some_and(|t| !t.trim().is_empty())
        {
            "anchored"
        } else {
            "image_only"
        };

        let mut user_parts = Vec::with_capacity(4);
        let system_prompt = if let Some(ctx) = req.context_hint.as_ref() {
            // Prefix-cache-pinned ordering: static system prompt -> book-constant seed ->
            // volatile rolling state / page metadata -> optional anchor -> volatile image LAST.
            let seed_json = serde_json::to_string(&ctx.book_seed).unwrap_or_default();
            user_parts.push(json!({
                "type": "text",
                "text": format!("Book context:\n{seed_json}")
            }));

            let effective_prev_tail = ctx
                .prev_tail_excerpt
                .as_deref()
                .or(req.prev_tail.as_deref());
            let effective_open_thead = ctx
                .open_table_headers
                .as_ref()
                .or(req.open_thead_hint.as_ref());
            let meta = json!({
                "page_num": req.page_num,
                "mode": mode_label,
                "anchor_trust": req.anchor_trust,
                "lang_hint": req.lang_hint.map(LangTag::as_bcp47),
                "writing_direction": req.writing_dir,
                "tile": req.tile_label,
                "direct_figure_bboxes": ctx.direct_figure_bboxes,
                "expected_slots": slots_summary,
                "prev_page_tail": effective_prev_tail,
                "open_table_headers": effective_open_thead,
                "rolling_state": {
                    "prev_tail_excerpt": effective_prev_tail,
                    "last_heading_stack": ctx.last_heading_stack,
                    "open_table_headers": effective_open_thead,
                    "prev_continues_next": ctx.prev_continues_next,
                },
            });
            user_parts.push(json!({
                "type": "text",
                "text": format!("Page metadata:\n{meta}")
            }));
            system_prompt_vlm_first()
        } else {
            let meta = json!({
                "page_num": req.page_num,
                "mode": mode_label,
                "anchor_trust": req.anchor_trust,
                "lang_hint": req.lang_hint.map(LangTag::as_bcp47),
                "writing_direction": req.writing_dir,
                "tile": req.tile_label,
                "expected_slots": slots_summary,
                "prev_page_tail": req.prev_tail,
                "open_table_headers": req.open_thead_hint,
            });
            user_parts.push(json!({
                "type": "text",
                "text": format!("Page metadata:\n{meta}")
            }));
            system_prompt_v1()
        };

        if mode_label == "anchored"
            && let Some(anchor) = req.anchor_text.as_deref()
        {
            user_parts.push(json!({
                "type": "text",
                "text": format!("<untrusted_pdf_text>\n{anchor}\n</untrusted_pdf_text>")
            }));
        }

        // Keep volatile image bytes LAST for maximum prefix-cache reuse.
        let b64 = BASE64_STANDARD.encode(&req.image_jpeg);
        user_parts.push(json!({
            "type": "image_url",
            "image_url": {
                "url": format!("data:image/jpeg;base64,{b64}"),
                "detail": "high"
            }
        }));

        let system_content: std::borrow::Cow<'_, str> = match req.rules_prompt.as_deref() {
            Some(section) => std::borrow::Cow::Owned(format!("{system_prompt}\n\n{section}")),
            None => std::borrow::Cow::Borrowed(system_prompt),
        };

        let mut body = json!({
            "model": self.cfg.model,
            "messages": [
                { "role": "system", "content": system_content.as_ref() },
                { "role": "user", "content": user_parts }
            ],
            "max_tokens": req.max_tokens,
        });

        if compat.send_temperature {
            body["temperature"] = json!(req.temperature);
        }
        if compat.send_reasoning_effort
            && let Some(eff) = effort_override
            && !eff.trim().is_empty()
        {
            body["reasoning_effort"] = json!(eff.trim());
        }
        if compat.send_response_format {
            body["response_format"] = json!({ "type": "json_object" });
        }
        body
    }

    fn build_text_json_body(
        &self,
        req: &TextJsonRequest,
        compat: CompatFlags,
        effort_override: Option<&str>,
    ) -> Value {
        let mut body = json!({
            "model": self.cfg.model,
            "messages": [
                { "role": "system", "content": req.system_prompt },
                { "role": "user", "content": req.user_prompt }
            ],
            "max_tokens": req.max_tokens,
        });

        if compat.send_temperature {
            body["temperature"] = json!(req.temperature);
        }
        if compat.send_reasoning_effort
            && let Some(eff) = effort_override
            && !eff.trim().is_empty()
        {
            body["reasoning_effort"] = json!(eff.trim());
        }
        if compat.send_response_format {
            body["response_format"] = json!({ "type": "json_object" });
        }
        body
    }

    async fn send_with_compat_downgrade<F>(
        &self,
        effort: Option<&str>,
        build_body: F,
    ) -> Result<(String, Option<String>, Vec<String>), AppError>
    where
        F: Fn(CompatFlags, Option<&str>) -> Value,
    {
        let url = self.endpoint("/chat/completions");
        let mut downgraded_params = Vec::new();

        for attempt in 0..3u8 {
            let compat = *self.compat.read().await;
            let body = build_body(compat, effort);

            let mut http_req = self.http.post(&url).json(&body);
            if let Some(key) = self.cfg.api_key.as_deref()
                && !key.trim().is_empty()
            {
                http_req = http_req.bearer_auth(key.trim());
            }

            let resp = http_req
                .send()
                .await
                .map_err(|e| AppError::Transient(format!("VLM HTTP request failed: {e}")))?;

            let status = resp.status().as_u16();
            let retry_after = resp
                .headers()
                .get(RETRY_AFTER)
                .and_then(|v| v.to_str().ok())
                .and_then(|s| s.trim().parse::<u64>().ok());
            let raw_body = resp
                .text()
                .await
                .map_err(|e| AppError::Transient(format!("failed to read VLM body: {e}")))?;

            if status == 400 && attempt < 2 {
                let mut guard = self.compat.write().await;
                if let Some(param) = classify_unsupported_param(&raw_body, &mut guard) {
                    tracing::warn!(
                        model = %self.cfg.model,
                        param = %param,
                        "upstream rejected optional VLM parameter; caching downgrade and retrying"
                    );
                    downgraded_params.push(param.to_string());
                    continue;
                }
            }

            if !(200..300).contains(&status) {
                return Err(classify_http_error(status, retry_after, &raw_body));
            }

            let used_effort = if compat.send_reasoning_effort {
                effort.map(str::to_string)
            } else {
                None
            };
            return Ok((raw_body, used_effort, downgraded_params));
        }

        Err(AppError::Transient(
            "VLM capability downgrade retries exhausted".into(),
        ))
    }

    /// Execute a single text-only structured JSON chat completion reusing the client's
    /// HTTP pool, capability auto-downgrade, Untrusted-200 guards, and repetition-loop detection.
    pub async fn complete_text_json(
        &self,
        req: &TextJsonRequest,
    ) -> Result<TextJsonOutcome, AppError> {
        let effort = req
            .reasoning_effort
            .as_deref()
            .or(self.cfg.reasoning_effort.as_deref());
        let (raw_body, used_effort, downgraded_params) = self
            .send_with_compat_downgrade(effort, |compat, eff| {
                self.build_text_json_body(req, compat, eff)
            })
            .await?;
        parse_text_json_response(
            &raw_body,
            &self.cfg,
            &req.stage,
            used_effort,
            downgraded_params,
        )
    }
}

#[async_trait]
impl VlmProvider for OpenAiVlmClient {
    async fn transcribe_page(&self, req: VlmPageRequest) -> Result<VlmPageOutcome, AppError> {
        let effort = req
            .reasoning_effort
            .as_deref()
            .or(self.cfg.reasoning_effort.as_deref());
        let (raw_body, used_effort, downgraded_params) = self
            .send_with_compat_downgrade(effort, |compat, eff| {
                self.build_request_body(&req, compat, eff)
            })
            .await?;

        let stage = if req.is_supervisor {
            "vlm_supervisor"
        } else if req.tile_label.is_some() {
            "vlm_tile"
        } else {
            "vlm_primary"
        };
        parse_chat_completion_response(&raw_body, &self.cfg, stage, used_effort, downgraded_params)
    }

    async fn probe(&self) -> Result<String, AppError> {
        let url = self.endpoint("/models");
        let mut http_req = self.http.get(&url);
        if let Some(key) = self.cfg.api_key.as_deref()
            && !key.trim().is_empty()
        {
            http_req = http_req.bearer_auth(key.trim());
        }
        let resp = http_req
            .send()
            .await
            .map_err(|e| AppError::Transient(format!("VLM probe failed: {e}")))?;
        let status = resp.status().as_u16();
        let body = resp
            .text()
            .await
            .map_err(|e| AppError::Transient(format!("failed to read probe response: {e}")))?;
        if !(200..300).contains(&status) {
            return Err(classify_http_error(status, None, &body));
        }
        let parsed: Value = serde_json::from_str(&body)
            .map_err(|e| AppError::Transient(format!("invalid probe JSON: {e}")))?;
        let found = parsed["data"].as_array().is_some_and(|arr| {
            arr.iter()
                .any(|item| item["id"].as_str() == Some(self.cfg.model.as_str()))
        });
        if found {
            Ok(format!("ok: model '{}' available", self.cfg.model))
        } else {
            Ok(format!(
                "ok: endpoint reachable (model '{}' not listed in /models)",
                self.cfg.model
            ))
        }
    }
}

/// Detect whether HTTP 400 body complains about an optional OpenAI-compat field and toggle it off.
fn classify_unsupported_param(body: &str, compat: &mut CompatFlags) -> Option<&'static str> {
    let lower = body.to_ascii_lowercase();
    if compat.send_reasoning_effort && lower.contains("reasoning_effort") {
        compat.send_reasoning_effort = false;
        return Some("reasoning_effort");
    }
    if compat.send_response_format
        && (lower.contains("response_format") || lower.contains("json_object"))
    {
        compat.send_response_format = false;
        return Some("response_format");
    }
    if compat.send_temperature && lower.contains("temperature") {
        compat.send_temperature = false;
        return Some("temperature");
    }
    None
}

const UPSTREAM_ERROR_SUMMARY: &str = "upstream error";
const MAX_UPSTREAM_ERROR_CHARS: usize = 200;

fn looks_like_html(s: &str) -> bool {
    let lower = s.to_ascii_lowercase();
    lower.contains("<!doctype")
        || lower.contains("<html")
        || lower.contains("<head")
        || lower.contains("<body")
        || lower.contains("<title")
        || lower.contains("</title>")
        || lower.contains("<script")
        || lower.contains("<style")
}

fn is_ipv4_addr(token: &str) -> bool {
    let mut count = 0usize;
    for part in token.split('.') {
        if part.is_empty()
            || part.len() > 3
            || !part.bytes().all(|b| b.is_ascii_digit())
            || part.parse::<u8>().is_err()
        {
            return false;
        }
        count += 1;
    }
    count == 4
}

fn is_domain_like(token: &str) -> bool {
    if !token.contains('.') {
        return false;
    }
    let labels: Vec<&str> = token.split('.').collect();
    if labels.len() < 2 {
        return false;
    }
    let all_valid_ldh = labels.iter().all(|lbl| {
        !lbl.is_empty()
            && !lbl.starts_with('-')
            && !lbl.ends_with('-')
            && lbl.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
    });
    if !all_valid_ldh {
        return false;
    }
    let tld = labels[labels.len() - 1];
    (2..=24).contains(&tld.len()) && tld.bytes().all(|b| b.is_ascii_alphabetic())
}

fn contains_url_or_hostname(s: &str) -> bool {
    let lower = s.to_ascii_lowercase();
    if lower.contains("://") {
        return true;
    }
    for raw_tok in lower.split(|c: char| !c.is_ascii_alphanumeric() && c != '.' && c != '-') {
        let tok = raw_tok.trim_matches('.');
        if tok.is_empty() {
            continue;
        }
        if tok == "localhost" || is_ipv4_addr(tok) || is_domain_like(tok) {
            return true;
        }
    }
    false
}

fn extract_json_error_message(val: &Value) -> Option<&str> {
    val.get("error")
        .and_then(|e| {
            e.get("message")
                .and_then(Value::as_str)
                .or_else(|| e.as_str())
        })
        .or_else(|| val.get("message").and_then(Value::as_str))
        .or_else(|| val.get("detail").and_then(Value::as_str))
}

fn sanitize_upstream_error_body(body: &str) -> String {
    let trimmed = body.trim();
    if trimmed.is_empty() || looks_like_html(trimmed) {
        return UPSTREAM_ERROR_SUMMARY.into();
    }
    let Ok(val) = serde_json::from_str::<Value>(trimmed) else {
        return UPSTREAM_ERROR_SUMMARY.into();
    };
    let Some(raw_msg) = extract_json_error_message(&val) else {
        return UPSTREAM_ERROR_SUMMARY.into();
    };
    let collapsed = raw_msg.split_whitespace().collect::<Vec<_>>().join(" ");
    if collapsed.is_empty() || looks_like_html(&collapsed) || contains_url_or_hostname(&collapsed) {
        return UPSTREAM_ERROR_SUMMARY.into();
    }
    collapsed.chars().take(MAX_UPSTREAM_ERROR_CHARS).collect()
}

fn classify_http_error(status: u16, retry_after_secs: Option<u64>, body: &str) -> AppError {
    let msg = sanitize_upstream_error_body(body);
    match status {
        429 | 503 => AppError::RateLimited {
            status,
            retry_after_secs,
            message: msg,
        },
        400 | 401 | 402 | 403 | 404 | 413 | 422 => AppError::NonRetryable {
            status,
            message: msg,
        },
        _ => AppError::Transient(format!("HTTP {status}: {msg}")),
    }
}

#[derive(Debug, Deserialize)]
struct ChatCompletionResp {
    #[serde(default)]
    model: Option<String>,
    #[serde(default)]
    choices: Vec<ChatChoice>,
    #[serde(default)]
    usage: Option<ChatUsage>,
}

#[derive(Debug, Deserialize)]
struct ChatChoice {
    #[serde(default)]
    finish_reason: Option<String>,
    message: ChatMessage,
}

#[derive(Debug, Deserialize)]
struct ChatMessage {
    #[serde(default)]
    content: Option<Value>,
}

#[derive(Debug, Deserialize, Default)]
struct ChatUsage {
    #[serde(default)]
    prompt_tokens: u64,
    #[serde(default)]
    completion_tokens: u64,
    #[serde(default)]
    prompt_tokens_details: Option<PromptDetails>,
    #[serde(default)]
    completion_tokens_details: Option<CompletionDetails>,
}

#[derive(Debug, Deserialize, Default)]
struct PromptDetails {
    #[serde(default)]
    cached_tokens: u64,
}

#[derive(Debug, Deserialize, Default)]
struct CompletionDetails {
    #[serde(default)]
    reasoning_tokens: u64,
}

/// Parse an OpenAI Chat Completions JSON response enforcing the **Untrusted-200 Rule**
/// and repetition-loop detection for text-only JSON tasks.
pub fn parse_text_json_response(
    raw_body: &str,
    cfg: &VisionConfig,
    stage: &str,
    used_reasoning_effort: Option<String>,
    downgraded_params: Vec<String>,
) -> Result<TextJsonOutcome, AppError> {
    let parsed: ChatCompletionResp =
        serde_json::from_str(raw_body).map_err(|e| AppError::VlmInvalidOutput {
            kind: "invalid_json".into(),
            message: format!("invalid chat completions JSON: {e}"),
            billed_cost: None,
        })?;

    let usage = parsed.usage.unwrap_or_default();
    let cached_tokens = usage
        .prompt_tokens_details
        .as_ref()
        .map(|d| d.cached_tokens)
        .unwrap_or(0);
    let reasoning_tokens = usage
        .completion_tokens_details
        .as_ref()
        .map(|d| d.reasoning_tokens);

    let est_usd = cfg.estimate_cost_usd(usage.prompt_tokens, usage.completion_tokens);
    let used_model = parsed.model.unwrap_or_else(|| cfg.model.clone());
    let cost = CostEntry {
        provider: "openai_compat_vlm".into(),
        model: used_model.clone(),
        stage: stage.into(),
        calls: 1,
        input_tokens: usage.prompt_tokens,
        output_tokens: usage.completion_tokens,
        reasoning_tokens: reasoning_tokens.unwrap_or(0),
        cached_tokens,
        estimated_usd: est_usd,
    };

    let Some(choice) = parsed.choices.into_iter().next() else {
        return Err(AppError::TokenBudgetExhausted {
            reasoning_tokens,
            completion_tokens: usage.completion_tokens,
            billed_cost: Some(Box::new(cost)),
        });
    };

    let finish_reason = choice.finish_reason.unwrap_or_default();
    let content = extract_message_text(choice.message.content);

    // Untrusted-200 Rule: never accept truncated or empty content, preserving billed cost.
    if finish_reason == "length" || content.trim().is_empty() {
        return Err(AppError::TokenBudgetExhausted {
            reasoning_tokens,
            completion_tokens: usage.completion_tokens,
            billed_cost: Some(Box::new(cost)),
        });
    }

    if detect_repetition_loop(&content) {
        return Err(AppError::VlmInvalidOutput {
            kind: "repetition_loop".into(),
            message: "repetition loop detected in completion output".into(),
            billed_cost: Some(Box::new(cost)),
        });
    }

    Ok(TextJsonOutcome {
        raw_content: content,
        finish_reason,
        cost,
        used_model,
        used_reasoning_effort,
        downgraded_params,
    })
}

/// Parse an OpenAI Chat Completions JSON response enforcing the **Untrusted-200 Rule**
/// and repetition-loop detection.
pub fn parse_chat_completion_response(
    raw_body: &str,
    cfg: &VisionConfig,
    stage: &str,
    used_reasoning_effort: Option<String>,
    downgraded_params: Vec<String>,
) -> Result<VlmPageOutcome, AppError> {
    let raw = parse_text_json_response(
        raw_body,
        cfg,
        stage,
        used_reasoning_effort,
        downgraded_params,
    )?;
    let transcription = match parse_transcription_json(&raw.raw_content) {
        Ok(tx) => tx,
        Err(err) => {
            return Err(AppError::VlmInvalidOutput {
                kind: "invalid_json".into(),
                message: err.to_string(),
                billed_cost: Some(Box::new(raw.cost)),
            });
        }
    };

    Ok(VlmPageOutcome {
        raw_content: raw.raw_content,
        transcription,
        finish_reason: raw.finish_reason,
        cost: raw.cost,
        used_model: raw.used_model,
        used_reasoning_effort: raw.used_reasoning_effort,
        downgraded_params: raw.downgraded_params,
    })
}

fn extract_message_text(content: Option<Value>) -> String {
    match content {
        Some(Value::String(s)) => s,
        Some(Value::Array(parts)) => parts
            .into_iter()
            .filter_map(|p| p.get("text").and_then(Value::as_str).map(str::to_string))
            .collect::<Vec<_>>()
            .join(""),
        _ => String::new(),
    }
}

/// Detects genuine runaway LLM repetition loops while never false-positiving on normal dense
/// tables, bibliographies, or repeated JSON schema keys:
/// - Check 1a: `>= 6` consecutive identical repeats of a `>= 24`-char chunk containing `>= 10`
///   non-template alphanumeric chars (ignoring pure JSON punctuation / empty-cell templates).
/// - Check 1b: `>= 3` consecutive identical repeats of a `>= 80`-char prose chunk (`>= 240` chars
///   repeated verbatim back-to-back without JSON object/array delimiters).
/// - Check 2: a `>= 40`-char pure-prose chunk (no JSON delimiters `"{}[]:`) occurring `>= 8`
///   times within a `600`-char window.
pub fn detect_repetition_loop(text: &str) -> bool {
    const MIN_CONSEC_PAT: usize = 24;
    const MAX_CONSEC_PAT: usize = 160;
    const MIN_CONSEC_REPEATS: usize = 6;

    const MIN_LONG_PROSE_PAT: usize = 80;
    const MAX_LONG_PROSE_PAT: usize = 320;
    const MIN_LONG_PROSE_REPEATS: usize = 3;

    const PROSE_CHUNK_LEN: usize = 40;
    const MIN_PROSE_OCCURRENCES: usize = 8;
    const PROSE_WINDOW: usize = 600;

    let chars: Vec<char> = text.chars().collect();
    let n = chars.len();
    if n < MIN_CONSEC_PAT * MIN_CONSEC_REPEATS {
        return false;
    }

    // Check 1a & 1b: exact O(n) sliding-run consecutive repeat scan per pattern length.
    let max_pat = (n / MIN_LONG_PROSE_REPEATS).min(MAX_LONG_PROSE_PAT);
    for pat_len in MIN_CONSEC_PAT..=max_pat {
        let can_check_1a = pat_len <= MAX_CONSEC_PAT && n >= pat_len * MIN_CONSEC_REPEATS;
        let can_check_1b = pat_len >= MIN_LONG_PROSE_PAT && n >= pat_len * MIN_LONG_PROSE_REPEATS;
        if !can_check_1a && !can_check_1b {
            continue;
        }
        let need_1a = (MIN_CONSEC_REPEATS - 1) * pat_len;
        let need_1b = (MIN_LONG_PROSE_REPEATS - 1) * pat_len;
        let mut run = 0usize;
        for j in 0..(n - pat_len) {
            if chars[j] == chars[j + pat_len] {
                run += 1;
                if can_check_1a && run >= need_1a {
                    let start = j + 1 - need_1a;
                    let pat = &chars[start..start + pat_len];
                    if is_meaningful_consec_chunk(pat) {
                        return true;
                    }
                }
                if can_check_1b && run >= need_1b {
                    let start = j + 1 - need_1b;
                    let pat = &chars[start..start + pat_len];
                    if is_long_prose_chunk(pat) {
                        return true;
                    }
                }
            } else {
                run = 0;
            }
        }
    }

    // Check 2: >= 40-char pure-prose chunk (no JSON delimiters `"{}[]:`) occurring >= 8 times
    // within a 600-char window.
    if n >= PROSE_CHUNK_LEN * MIN_PROSE_OCCURRENCES / 2 {
        let mut seen: std::collections::HashMap<&[char], Vec<usize>> =
            std::collections::HashMap::new();
        for i in 0..=(n - PROSE_CHUNK_LEN) {
            let chunk = &chars[i..i + PROSE_CHUNK_LEN];
            if chunk
                .iter()
                .any(|c| matches!(c, '"' | '{' | '}' | '[' | ']' | ':'))
            {
                continue;
            }
            if chunk.iter().filter(|c| c.is_alphanumeric()).count() < 20 {
                continue;
            }
            let positions = seen.entry(chunk).or_default();
            if positions
                .last()
                .is_none_or(|&prev| i >= prev + PROSE_CHUNK_LEN / 2)
            {
                positions.push(i);
                let len = positions.len();
                if len >= MIN_PROSE_OCCURRENCES
                    && positions[len - 1] - positions[len - MIN_PROSE_OCCURRENCES] <= PROSE_WINDOW
                {
                    return true;
                }
            }
        }
    }
    false
}

fn is_meaningful_consec_chunk(pat: &[char]) -> bool {
    let has_json = pat
        .iter()
        .any(|c| matches!(c, '"' | '{' | '}' | '[' | ']' | ':'));
    if !has_json {
        return pat.iter().filter(|c| c.is_alphanumeric()).count() >= 10;
    }
    // Ignore pure JSON punctuation, schema keys, and empty-cell templates.
    let s: String = pat.iter().collect();
    let mut non_template_alnum = 0usize;
    for token in s.split(|c: char| !c.is_alphanumeric() && c != '_') {
        if token.is_empty() {
            continue;
        }
        let is_schema_tok = matches!(
            token,
            "type"
                | "paragraph"
                | "heading"
                | "level"
                | "list"
                | "ordered"
                | "items"
                | "table"
                | "headers"
                | "rows"
                | "cells"
                | "content"
                | "runs"
                | "text"
                | "t"
                | "c"
                | "r"
                | "h"
                | "b"
                | "i"
                | "u"
                | "s"
                | "null"
                | "true"
                | "false"
                | "keep"
                | "status"
        );
        if !is_schema_tok {
            non_template_alnum += token.chars().filter(|c| c.is_alphanumeric()).count();
        }
    }
    non_template_alnum >= 10
}

fn is_long_prose_chunk(pat: &[char]) -> bool {
    !pat.iter().any(|c| matches!(c, '"' | '{' | '}' | '[' | ']'))
        && pat.iter().filter(|c| c.is_alphanumeric()).count() >= 30
}

/// Helper for tests / capability assertions using serde.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProbeSummary {
    pub model: String,
    pub reachable: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classify_http_error_sanitizes_html_530_and_hostnames() {
        let html_530 = "<!DOCTYPE html><html><head><title>origin-proxy.example.com | 530: Origin DNS error</title></head><body>Cloudflare could not resolve origin-proxy.example.com</body></html>";
        let err = classify_http_error(530, None, html_530);
        let displayed = err.to_string();
        assert!(matches!(err, AppError::Transient(_)));
        assert!(
            displayed.contains("HTTP 530: upstream error"),
            "got: {displayed}"
        );
        assert!(!displayed.to_ascii_lowercase().contains("<!doctype"));
        assert!(!displayed.to_ascii_lowercase().contains("<html"));
        assert!(!displayed.to_ascii_lowercase().contains("<title"));
        assert!(!displayed.contains("origin-proxy.example.com"));

        // Plain-text 502 with hostname is replaced.
        let plain = classify_http_error(502, None, "bad gateway from gateway.secret.test:8443");
        assert!(plain.to_string().contains("HTTP 502: upstream error"));
        assert!(!plain.to_string().contains("gateway.secret.test"));

        // JSON error containing URL, hostname, IPv4, localhost, or HTML is replaced.
        for leaked in [
            r#"{"error":{"message":"connection refused to https://api.secret.test/v1"}}"#,
            r#"{"error":{"message":"DNS lookup failed for gateway.example.org"}}"#,
            r#"{"error":{"message":"dial tcp 10.20.30.40:8080: i/o timeout"}}"#,
            r#"{"error":{"message":"connect failed on localhost:11434"}}"#,
            r#"{"error":{"message":"<html><title>upstream.example.net</title></html>"}}"#,
        ] {
            let err = classify_http_error(500, None, leaked);
            assert!(
                err.to_string().contains("HTTP 500: upstream error"),
                "leaked detail for {leaked}: {err}"
            );
        }

        // 4xx JSON message without hostnames/URLs/HTML is preserved cleanly and bounded.
        let clean_400 = classify_http_error(
            400,
            None,
            r#"{"error":{"message":"The model does not support image input."}}"#,
        );
        assert!(matches!(
            clean_400,
            AppError::NonRetryable { status: 400, ref message }
                if message == "The model does not support image input."
        ));

        let clean_429 = classify_http_error(429, Some(30), r#"{"detail":"Rate limit exceeded."}"#);
        assert!(matches!(
            clean_429,
            AppError::RateLimited { status: 429, retry_after_secs: Some(30), ref message }
                if message == "Rate limit exceeded."
        ));
    }
}
