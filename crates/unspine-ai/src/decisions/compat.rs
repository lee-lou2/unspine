//! Generic OpenAI-compatible Chat Completions JSON fallback provider and zero-API offline
//! heuristic provider (`DecisionsProviderKind::OpenAiCompat` and `DecisionsProviderKind::None`).

use async_trait::async_trait;
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use unspine_core::{AppError, CostEntry, DecisionsConfig};

use super::{
    Answer, DecisionRequest, DecisionResponse, DecisionsProvider, ProviderCapabilities, Question,
    build_http_client, map_http_status_error, require_api_key,
};

pub const DEFAULT_COMPAT_BASE_URL: &str = "https://api.openai.com/v1";
pub const DEFAULT_COMPAT_MODEL: &str = "gpt-4o-mini";

pub(crate) fn compat_capabilities() -> ProviderCapabilities {
    ProviderCapabilities {
        boxes: false,
        multi_label: false,
        multi_image: true,
        calibrated: false,
        max_questions: 64,
        max_body_bytes: 16_000_000,
        max_images_with_boxes: 0,
    }
}

pub(crate) fn heuristic_capabilities() -> ProviderCapabilities {
    ProviderCapabilities {
        boxes: false,
        multi_label: false,
        multi_image: false,
        calibrated: false,
        max_questions: 128,
        max_body_bytes: usize::MAX,
        max_images_with_boxes: 0,
    }
}

/// Calls any OpenAI-compatible `/chat/completions` endpoint asking for batched structured JSON.
/// Marked `calibrated: false` so `PagePlanner` applies stricter fail-closed thresholds.
pub struct OpenAiCompatDecisionsProvider {
    client: reqwest::Client,
    base_url: String,
    model: String,
    api_key: String,
    input_usd_per_1m: f64,
}

impl OpenAiCompatDecisionsProvider {
    pub fn try_new(cfg: &DecisionsConfig) -> Result<Self, AppError> {
        let api_key = require_api_key(cfg, "OPENAI_API_KEY")?.to_string();
        let base_url = if cfg.base_url.trim().is_empty() {
            DEFAULT_COMPAT_BASE_URL.to_string()
        } else {
            cfg.base_url.trim().trim_end_matches('/').to_string()
        };
        let model = if cfg.model.trim().is_empty() {
            DEFAULT_COMPAT_MODEL.to_string()
        } else {
            cfg.model.trim().to_string()
        };
        let client = build_http_client(cfg.timeout_secs)?;
        Ok(Self {
            client,
            base_url,
            model,
            api_key,
            input_usd_per_1m: cfg.input_usd_per_1m.max(0.0),
        })
    }

    pub fn build_payload(&self, req: &DecisionRequest) -> Result<Value, AppError> {
        if let Some((k, _)) = req
            .questions
            .iter()
            .find(|(_, q)| matches!(q, Question::Boxes { .. }))
        {
            return Err(AppError::NonRetryable {
                status: 422,
                message: format!(
                    "OpenAI-compatible JSON decisions fallback does not support 'boxes' question '{k}'"
                ),
            });
        }

        let spec = serde_json::to_string(&req.questions)
            .map_err(|e| AppError::Other(format!("failed to serialize questions: {e}")))?;
        let state_str = req
            .state
            .as_ref()
            .map(|s| serde_json::to_string(s).unwrap_or_default())
            .unwrap_or_else(|| "null".into());

        let system_prompt = "You are a strict structured decision classifier. Respond ONLY with a valid JSON object matching {\"answers\": {\"<key>\": ...}}. \
For noul questions return {\"type\":\"noul\",\"probability\":0.0..1.0}. \
For choice questions return {\"type\":\"choice\",\"choice\":\"<option>\",\"probabilities\":{\"<option>\":0.0..1.0},\"confidence\":0.0..1.0}. \
For score questions return {\"type\":\"score\",\"score\":0.0..<max_index>,\"confidence\":0.0..1.0}.";

        let mut user_content: Vec<Value> = vec![json!({
            "type": "text",
            "text": format!("STATE:\n{state_str}\n\nQUESTIONS:\n{spec}"),
        })];
        for img in &req.images {
            user_content.push(json!({
                "type": "image_url",
                "image_url": { "url": img.to_data_url() },
            }));
        }

        Ok(json!({
            "model": self.model,
            "temperature": 0.0,
            "response_format": { "type": "json_object" },
            "messages": [
                { "role": "system", "content": system_prompt },
                { "role": "user", "content": user_content }
            ]
        }))
    }

    pub fn parse_chat_response(
        &self,
        body: &str,
        expected: &BTreeMap<String, Question>,
        stage: &str,
    ) -> Result<DecisionResponse, AppError> {
        let chat: ChatCompletionResponse = serde_json::from_str(body)
            .map_err(|e| AppError::Transient(format!("invalid compat chat JSON: {e}")))?;
        let content = chat
            .choices
            .first()
            .and_then(|c| c.message.content.as_deref())
            .ok_or_else(|| AppError::Transient("compat decisions returned empty content".into()))?;

        let stripped = strip_json_fence(content);
        let root: Value = serde_json::from_str(stripped).map_err(|e| {
            AppError::Transient(format!("compat decisions content was not valid JSON: {e}"))
        })?;
        let ans_obj = root
            .get("answers")
            .and_then(Value::as_object)
            .unwrap_or_else(|| root.as_object().unwrap_or(empty_map()));

        let mut answers = BTreeMap::new();
        for (key, q) in expected {
            let parsed = ans_obj
                .get(key)
                .map(|v| parse_compat_answer(v, q))
                .unwrap_or_else(|| Answer::Refusal {
                    reason: "missing_compat_answer".into(),
                });
            answers.insert(key.clone(), parsed);
        }

        let input_tokens = chat.usage.as_ref().map_or(0, |u| u.prompt_tokens);
        let output_tokens = chat.usage.as_ref().map_or(0, |u| u.completion_tokens);
        let cached_tokens = chat
            .usage
            .as_ref()
            .and_then(|u| u.prompt_tokens_details.as_ref())
            .map_or(0, |d| d.cached_tokens);
        let estimated_usd = (input_tokens as f64 / 1_000_000.0) * self.input_usd_per_1m;
        let model = chat.model.unwrap_or_else(|| self.model.clone());

        Ok(DecisionResponse {
            provider: "openai_compat".into(),
            model: model.clone(),
            answers,
            cost: CostEntry {
                provider: "openai_compat".into(),
                model,
                stage: stage.to_string(),
                calls: 1,
                input_tokens,
                output_tokens,
                reasoning_tokens: 0,
                cached_tokens,
                estimated_usd,
            },
        })
    }
}

fn empty_map() -> &'static serde_json::Map<String, Value> {
    static EMPTY: std::sync::OnceLock<serde_json::Map<String, Value>> = std::sync::OnceLock::new();
    EMPTY.get_or_init(serde_json::Map::new)
}

fn strip_json_fence(raw: &str) -> &str {
    let t = raw.trim();
    if let Some(rest) = t.strip_prefix("```json").or_else(|| t.strip_prefix("```")) {
        let rest = rest.trim_start();
        if let Some(end) = rest.rfind("```") {
            return rest[..end].trim();
        }
    }
    t
}

fn parse_compat_answer(raw: &Value, expected: &Question) -> Answer {
    match expected {
        Question::Noul { .. } => {
            let p = raw
                .get("probability")
                .or_else(|| raw.get("noul"))
                .and_then(Value::as_f64)
                .or_else(|| raw.as_f64())
                .or_else(|| raw.as_bool().map(|b| if b { 1.0 } else { 0.0 }));
            match p {
                Some(v) => Answer::Noul {
                    probability: v.clamp(0.0, 1.0) as f32,
                },
                None => Answer::Refusal {
                    reason: "unparseable_compat_noul".into(),
                },
            }
        }
        Question::Choice { criteria, .. } => {
            let choice = raw
                .get("choice")
                .and_then(Value::as_str)
                .or_else(|| raw.as_str())
                .unwrap_or("")
                .to_string();
            if choice.is_empty() || (!criteria.is_empty() && !criteria.contains_key(&choice)) {
                return Answer::Refusal {
                    reason: format!("invalid_compat_choice:{choice}"),
                };
            }
            let mut probabilities = BTreeMap::new();
            if let Some(obj) = raw.get("probabilities").and_then(Value::as_object) {
                for (k, v) in obj {
                    if let Some(f) = v.as_f64() {
                        probabilities.insert(k.clone(), f.clamp(0.0, 1.0) as f32);
                    }
                }
            }
            let confidence = raw
                .get("confidence")
                .and_then(Value::as_f64)
                .unwrap_or(0.5)
                .clamp(0.0, 1.0) as f32;
            Answer::Choice {
                choice,
                probabilities,
                confidence,
            }
        }
        Question::Score { criteria, .. } => {
            let max_idx = criteria.len().saturating_sub(1) as f64;
            let score = raw
                .get("score")
                .and_then(Value::as_f64)
                .or_else(|| raw.as_f64());
            match score {
                Some(v) => {
                    let confidence = raw
                        .get("confidence")
                        .and_then(Value::as_f64)
                        .unwrap_or(0.5)
                        .clamp(0.0, 1.0) as f32;
                    Answer::Score {
                        score: v.clamp(0.0, max_idx) as f32,
                        confidence,
                    }
                }
                None => Answer::Refusal {
                    reason: "unparseable_compat_score".into(),
                },
            }
        }
        Question::Boxes { .. } => Answer::Refusal {
            reason: "boxes_unsupported".into(),
        },
    }
}

#[derive(Debug, Deserialize)]
struct ChatCompletionResponse {
    model: Option<String>,
    #[serde(default)]
    choices: Vec<ChatChoice>,
    usage: Option<ChatUsage>,
}

#[derive(Debug, Deserialize)]
struct ChatChoice {
    message: ChatMessage,
}

#[derive(Debug, Deserialize)]
struct ChatMessage {
    content: Option<String>,
}

#[derive(Debug, Deserialize)]
struct ChatUsage {
    #[serde(default)]
    prompt_tokens: u64,
    #[serde(default)]
    completion_tokens: u64,
    prompt_tokens_details: Option<PromptTokensDetails>,
}

#[derive(Debug, Deserialize)]
struct PromptTokensDetails {
    #[serde(default)]
    cached_tokens: u64,
}

#[async_trait]
impl DecisionsProvider for OpenAiCompatDecisionsProvider {
    fn id(&self) -> &'static str {
        "openai_compat"
    }

    fn model(&self) -> &str {
        &self.model
    }

    fn base_url(&self) -> &str {
        &self.base_url
    }

    fn capabilities(&self) -> ProviderCapabilities {
        compat_capabilities()
    }

    async fn probe(&self) -> Result<String, AppError> {
        let mut qs = BTreeMap::new();
        qs.insert(
            "ok".into(),
            Question::Noul {
                instructions: "Return probability 1.0 if state says ok.".into(),
            },
        );
        let req = DecisionRequest::new(Some(json!({"msg": "ok"})), vec![], qs).with_stage("probe");
        let _ = self.decide(req).await?;
        Ok(format!(
            "OpenAI-compatible decisions ready (model={}, boxes=false, uncalibrated)",
            self.model
        ))
    }

    async fn decide(&self, req: DecisionRequest) -> Result<DecisionResponse, AppError> {
        let payload = self.build_payload(&req)?;
        let url = format!("{}/chat/completions", self.base_url);
        let resp = self
            .client
            .post(&url)
            .bearer_auth(&self.api_key)
            .json(&payload)
            .send()
            .await
            .map_err(|e| AppError::Transient(format!("compat decisions request failed: {e}")))?;
        let status = resp.status();
        let headers = resp.headers().clone();
        let body = resp
            .text()
            .await
            .map_err(|e| AppError::Transient(format!("compat decisions body error: {e}")))?;
        if !status.is_success() {
            return Err(map_http_status_error(status, &headers, &body));
        }
        self.parse_chat_response(&body, &req.questions, &req.stage)
    }
}

/// Zero-API offline heuristic decisions provider (`DecisionsProviderKind::None` / offline tests).
/// Evaluates only deterministic PDF telemetry present in `req.state` and fails closed on risk.
#[derive(Debug, Default)]
pub struct HeuristicDecisionsProvider;

impl HeuristicDecisionsProvider {
    pub fn new() -> Self {
        Self
    }
}

#[async_trait]
impl DecisionsProvider for HeuristicDecisionsProvider {
    fn id(&self) -> &'static str {
        "heuristic"
    }

    fn model(&self) -> &str {
        "offline-heuristic-v1"
    }

    fn capabilities(&self) -> ProviderCapabilities {
        heuristic_capabilities()
    }

    async fn probe(&self) -> Result<String, AppError> {
        Ok("offline heuristic decisions provider ready (0 API calls, boxes=false)".into())
    }

    async fn decide(&self, req: DecisionRequest) -> Result<DecisionResponse, AppError> {
        let s = req.state.as_ref();
        let char_count = json_u64(s, "/char_count").unwrap_or(0);
        let is_blank = json_bool(s, "/is_blank").unwrap_or(false);
        let img_cov = json_f32(s, "/image_coverage_pct").unwrap_or(0.0);
        let img_count = json_u64(s, "/image_count").unwrap_or(0);
        let vector_count = json_u64(s, "/vector_count").unwrap_or(0);
        let table_vec_count = json_u64(s, "/table_vector_count").unwrap_or(0);
        let likely_two_col = json_bool(s, "/likely_two_column").unwrap_or(false);
        let writing_dir = json_str(s, "/writing_direction").unwrap_or("ltr_horizontal");
        let verdict = json_str(s, "/text_health/verdict").unwrap_or("clean");
        let tr3 = json_f32(s, "/text_health/tr3_invisible_ratio").unwrap_or(0.0);
        let tainted = json_f32(s, "/text_health/tainted_span_ratio").unwrap_or(0.0);
        let fffd = json_f32(s, "/text_health/fffd_ratio").unwrap_or(0.0);
        let cid = json_f32(s, "/text_health/cid_unmapped_ratio").unwrap_or(0.0);
        let pua = json_f32(s, "/text_health/pua_ratio").unwrap_or(0.0);
        let kangxi = json_f32(s, "/text_health/kangxi_ratio").unwrap_or(0.0);
        let prev_tail = json_str(s, "/prev_tail").unwrap_or("");
        let text_head = json_str(s, "/text_head").unwrap_or("");

        let has_corrupt = matches!(
            verdict,
            "broken_c_map" | "broken_cmap" | "invisible_ocr" | "partial_taint"
        ) || tr3 > 0.0
            || tainted > 0.0
            || fffd > 0.0
            || cid >= 0.005
            || pua >= 0.005
            || kangxi >= 0.005;
        let has_tables = table_vec_count > 0;
        let has_figures = img_count > 0 || img_cov > 2.0 || vector_count > 10;

        let layout = if is_blank && char_count == 0 && img_count == 0 {
            "blank"
        } else if char_count < 30 && img_cov > 30.0 {
            "image_only"
        } else if has_tables && char_count < 400 {
            "table_heavy"
        } else if has_figures || has_tables {
            "mixed_text_figures"
        } else {
            "text_only"
        };

        let col_layout = if likely_two_col {
            "two_column"
        } else {
            "single"
        };
        let trust = if char_count < 30 {
            0.0
        } else if matches!(verdict, "broken_c_map" | "broken_cmap" | "invisible_ocr") || tr3 > 0.1 {
            0.8
        } else if has_corrupt {
            2.0
        } else {
            3.7
        };
        let risk = if char_count < 30
            || matches!(verdict, "broken_c_map" | "broken_cmap" | "invisible_ocr")
        {
            3.0
        } else if has_corrupt || likely_two_col || writing_dir == "vertical_rl" {
            2.2
        } else if has_tables || img_cov > 25.0 {
            1.8
        } else {
            0.5
        };

        let seam_continues = !prev_tail.is_empty()
            && !prev_tail
                .trim_end()
                .ends_with(['.', '!', '?', '。', '！', '？'])
            && !text_head.trim_start().is_empty();
        let seam_hyphen = prev_tail.trim_end().ends_with(['-', '\u{00AD}']);

        let has_readable_text_prob = if is_blank && char_count == 0 && img_count == 0 {
            0.02
        } else if char_count >= 30 {
            0.95
        } else {
            // Zero/low native text on non-blank pages may be a scanned book page or vertical CJK;
            // fail closed toward VLM transcription rather than static FixedLayoutRaster.
            0.60
        };

        let mut answers = BTreeMap::new();
        for key in req.questions.keys() {
            let ans = match key.as_str() {
                "layout_type" => single_choice(layout, 0.85),
                "column_layout" => single_choice(col_layout, 0.80),
                "writing_direction" => single_choice(writing_dir, 0.90),
                "has_readable_text" => Answer::Noul {
                    probability: has_readable_text_prob,
                },
                "has_figures" => Answer::Noul {
                    probability: if has_figures { 0.85 } else { 0.05 },
                },
                "has_tables" => Answer::Noul {
                    probability: if has_tables { 0.85 } else { 0.05 },
                },
                "has_math" => Answer::Noul { probability: 0.05 },
                "has_footnotes" => Answer::Noul { probability: 0.05 },
                "is_chapter_break" => Answer::Noul { probability: 0.05 },
                "continues_prev_page" | "continues_prev" => Answer::Noul {
                    probability: if seam_continues { 0.65 } else { 0.15 },
                },
                "hyphen_join" => Answer::Noul {
                    probability: if seam_hyphen { 0.85 } else { 0.05 },
                },
                "join_insert_space" => Answer::Noul {
                    probability: if seam_hyphen { 0.05 } else { 0.50 },
                },
                "split_table" | "footnote_continues" => Answer::Noul { probability: 0.05 },
                "native_text_trust" => Answer::Score {
                    score: trust,
                    confidence: 0.70,
                },
                "human_review_risk" => Answer::Score {
                    score: risk,
                    confidence: 0.70,
                },
                _ => match &req.questions[key] {
                    Question::Noul { .. } => Answer::Noul { probability: 0.5 },
                    Question::Choice { criteria, .. } => {
                        let first = criteria
                            .keys()
                            .next()
                            .cloned()
                            .unwrap_or_else(|| "other".into());
                        single_choice(&first, 0.5)
                    }
                    Question::Score { .. } => Answer::Score {
                        score: 2.0,
                        confidence: 0.5,
                    },
                    Question::Boxes { .. } => Answer::Refusal {
                        reason: "heuristic_no_boxes".into(),
                    },
                },
            };
            answers.insert(key.clone(), ans);
        }

        Ok(DecisionResponse {
            provider: "heuristic".into(),
            model: "offline-heuristic-v1".into(),
            answers,
            cost: CostEntry {
                provider: "heuristic".into(),
                model: "offline-heuristic-v1".into(),
                stage: req.stage,
                calls: 0,
                ..Default::default()
            },
        })
    }
}

fn single_choice(selected: &str, prob: f32) -> Answer {
    let mut probabilities = BTreeMap::new();
    probabilities.insert(selected.to_string(), prob);
    Answer::Choice {
        choice: selected.to_string(),
        probabilities,
        confidence: prob,
    }
}

fn json_u64(v: Option<&Value>, ptr: &str) -> Option<u64> {
    v?.pointer(ptr)?.as_u64()
}

fn json_f32(v: Option<&Value>, ptr: &str) -> Option<f32> {
    v?.pointer(ptr)?.as_f64().map(|x| x as f32)
}

fn json_bool(v: Option<&Value>, ptr: &str) -> Option<bool> {
    v?.pointer(ptr)?.as_bool()
}

fn json_str<'a>(v: Option<&'a Value>, ptr: &str) -> Option<&'a str> {
    v?.pointer(ptr)?.as_str()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compat_parses_fenced_json_and_marks_uncalibrated() {
        let cfg = DecisionsConfig {
            provider: unspine_core::DecisionsProviderKind::OpenAiCompat,
            base_url: DEFAULT_COMPAT_BASE_URL.into(),
            model: DEFAULT_COMPAT_MODEL.into(),
            api_key: Some("placeholder-test-key".into()),
            concurrency: 2,
            timeout_secs: 10,
            input_usd_per_1m: 0.15,
        };
        let p = OpenAiCompatDecisionsProvider::try_new(&cfg).expect("init");
        assert!(!p.capabilities().calibrated);
        assert!(!p.capabilities().boxes);

        let mut qs = BTreeMap::new();
        qs.insert(
            "has_math".into(),
            Question::Noul {
                instructions: "math?".into(),
            },
        );
        qs.insert(
            "layout_type".into(),
            Question::Choice {
                instructions: "layout".into(),
                criteria: BTreeMap::from([("text_only".into(), "text".into())]),
            },
        );
        let body = r#"{
            "model": "gpt-4o-mini",
            "choices": [{"message": {"content": "```json\n{\"answers\":{\"has_math\":{\"probability\":0.12},\"layout_type\":{\"choice\":\"text_only\",\"confidence\":0.9}}}\n```"}}],
            "usage": {"prompt_tokens": 500, "completion_tokens": 40}
        }"#;
        let resp = p
            .parse_chat_response(body, &qs, "plan_page")
            .expect("parse");
        assert!(matches!(
            resp.answers["has_math"],
            Answer::Noul { probability } if (probability - 0.12).abs() < 1e-5
        ));
        assert_eq!(resp.cost.input_tokens, 500);
        assert_eq!(resp.cost.output_tokens, 40);
    }
}
