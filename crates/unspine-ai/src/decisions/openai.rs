//! OpenAI Decisions API provider (`POST {base_url}/decisions`, model `gpt-6-luna`).
//! Note: OpenAI Decisions API supports `predicate`, `choice`, and `score` only (no `boxes`).

use async_trait::async_trait;
use serde::Deserialize;
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use unspine_core::{AppError, CostEntry, DecisionsConfig};

use super::{
    Answer, DecisionRequest, DecisionResponse, DecisionsProvider, ProviderCapabilities, Question,
    build_http_client, map_http_status_error, require_api_key,
};

pub const DEFAULT_OPENAI_BASE_URL: &str = "https://api.openai.com/v1";
pub const DEFAULT_OPENAI_MODEL: &str = "gpt-6-luna";
pub const DEFAULT_OPENAI_INPUT_USD_PER_1M: f64 = 0.10;
pub const OPENAI_CACHED_INPUT_USD_PER_1M: f64 = 0.01;
pub const OPENAI_MAX_QUESTIONS: usize = 400;

pub(crate) fn openai_capabilities() -> ProviderCapabilities {
    ProviderCapabilities {
        boxes: false,
        multi_label: false,
        multi_image: true,
        calibrated: true,
        max_questions: OPENAI_MAX_QUESTIONS,
        max_body_bytes: 20_000_000,
        max_images_with_boxes: 0,
    }
}

pub struct OpenAiDecisionsProvider {
    client: reqwest::Client,
    base_url: String,
    model: String,
    api_key: String,
    input_usd_per_1m: f64,
}

impl OpenAiDecisionsProvider {
    pub fn try_new(cfg: &DecisionsConfig) -> Result<Self, AppError> {
        let api_key = require_api_key(cfg, "OPENAI_API_KEY")?.to_string();
        let model = if cfg.model.trim().is_empty() {
            DEFAULT_OPENAI_MODEL.to_string()
        } else {
            cfg.model.trim().to_string()
        };
        let base_url = if cfg.base_url.trim().is_empty() {
            DEFAULT_OPENAI_BASE_URL.to_string()
        } else {
            cfg.base_url.trim().trim_end_matches('/').to_string()
        };
        let input_usd_per_1m = if cfg.input_usd_per_1m > 0.0 {
            cfg.input_usd_per_1m
        } else {
            DEFAULT_OPENAI_INPUT_USD_PER_1M
        };
        let client = build_http_client(cfg.timeout_secs)?;
        Ok(Self {
            client,
            base_url,
            model,
            api_key,
            input_usd_per_1m,
        })
    }

    pub fn build_payload(&self, req: &DecisionRequest) -> Result<Value, AppError> {
        if req.questions.is_empty() {
            return Err(AppError::NonRetryable {
                status: 400,
                message: "OpenAI decisions request requires at least one question".into(),
            });
        }
        if req.questions.len() > OPENAI_MAX_QUESTIONS {
            return Err(AppError::NonRetryable {
                status: 400,
                message: format!(
                    "OpenAI Decisions API allows at most {OPENAI_MAX_QUESTIONS} questions (got {})",
                    req.questions.len()
                ),
            });
        }

        let mut content: Vec<Value> = Vec::with_capacity(req.images.len() + 1);
        if let Some(state) = &req.state {
            match state {
                Value::String(s) => content.push(json!({
                    "type": "input_text",
                    "text": s,
                })),
                other => content.push(json!({
                    "type": "input_json",
                    "data": other,
                })),
            }
        }
        for img in &req.images {
            content.push(json!({
                "type": "input_image",
                "image_url": img.to_data_url(),
                "detail": "high",
            }));
        }

        let mut questions: Vec<Value> = Vec::with_capacity(req.questions.len());
        for (name, q) in &req.questions {
            let item = match q {
                Question::Noul { instructions } => json!({
                    "type": "predicate",
                    "name": name,
                    "instructions": instructions,
                }),
                Question::Choice {
                    instructions,
                    criteria,
                } => {
                    let choices: Vec<Value> = criteria
                        .iter()
                        .map(|(value, description)| {
                            json!({ "value": value, "description": description })
                        })
                        .collect();
                    json!({
                        "type": "choice",
                        "name": name,
                        "instructions": instructions,
                        "choices": choices,
                    })
                }
                Question::Score {
                    instructions,
                    criteria,
                } => {
                    if !(2..=10).contains(&criteria.len()) {
                        return Err(AppError::NonRetryable {
                            status: 400,
                            message: format!(
                                "OpenAI score question '{name}' must have 2..=10 levels (got {})",
                                criteria.len()
                            ),
                        });
                    }
                    let levels: Vec<Value> = criteria
                        .iter()
                        .enumerate()
                        .map(|(i, desc)| {
                            json!({ "label": format!("level_{i}"), "description": desc })
                        })
                        .collect();
                    json!({
                        "type": "score",
                        "name": name,
                        "instructions": instructions,
                        "levels": levels,
                    })
                }
                Question::Boxes { .. } => {
                    return Err(AppError::NonRetryable {
                        status: 422,
                        message: format!(
                            "OpenAI Decisions API does not support 'boxes' question '{name}'"
                        ),
                    });
                }
            };
            questions.push(item);
        }

        let mut root = Map::new();
        root.insert("model".into(), Value::String(self.model.clone()));
        root.insert(
            "input".into(),
            json!([{ "role": "user", "content": content }]),
        );
        root.insert("questions".into(), Value::Array(questions));
        Ok(Value::Object(root))
    }

    pub fn parse_response(&self, body: &str, stage: &str) -> Result<DecisionResponse, AppError> {
        let parsed: OpenAiApiResponse = serde_json::from_str(body)
            .map_err(|e| AppError::Transient(format!("invalid OpenAI Decisions JSON: {e}")))?;

        let mut answers = BTreeMap::new();
        for item in parsed.answers {
            let name = item
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or("unnamed")
                .to_string();
            let ans = parse_single_openai_answer(&item);
            answers.insert(name, ans);
        }

        let input_tokens = parsed.usage.as_ref().map_or(0, |u| u.input_tokens);
        let cached_tokens = parsed.usage.as_ref().map_or(0, |u| u.cached_tokens);
        let output_tokens = parsed.usage.as_ref().map_or(0, |u| u.output_tokens);
        let uncached_tokens = input_tokens.saturating_sub(cached_tokens);
        let estimated_usd = (uncached_tokens as f64 / 1_000_000.0) * self.input_usd_per_1m
            + (cached_tokens as f64 / 1_000_000.0) * OPENAI_CACHED_INPUT_USD_PER_1M;
        let model = parsed.model.unwrap_or_else(|| self.model.clone());

        Ok(DecisionResponse {
            provider: "openai".into(),
            model: model.clone(),
            answers,
            cost: CostEntry {
                provider: "openai".into(),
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

fn parse_single_openai_answer(raw: &Value) -> Answer {
    match raw.get("type").and_then(Value::as_str).unwrap_or("") {
        "predicate" => {
            let p = raw
                .get("probability")
                .and_then(Value::as_f64)
                .unwrap_or(0.5)
                .clamp(0.0, 1.0) as f32;
            Answer::Noul { probability: p }
        }
        "choice" => {
            let choice = raw
                .get("choice")
                .and_then(Value::as_str)
                .unwrap_or("other")
                .to_string();
            let mut probabilities = BTreeMap::new();
            match raw.get("probabilities") {
                Some(Value::Object(map)) => {
                    for (k, v) in map {
                        if let Some(f) = v.as_f64() {
                            probabilities.insert(k.clone(), f.clamp(0.0, 1.0) as f32);
                        }
                    }
                }
                Some(Value::Array(arr)) => {
                    for entry in arr {
                        let k = entry
                            .get("value")
                            .or_else(|| entry.get("choice"))
                            .and_then(Value::as_str);
                        let p = entry.get("probability").and_then(Value::as_f64);
                        if let (Some(k), Some(p)) = (k, p) {
                            probabilities.insert(k.to_string(), p.clamp(0.0, 1.0) as f32);
                        }
                    }
                }
                _ => {}
            }
            let confidence = raw
                .get("confidence")
                .and_then(Value::as_f64)
                .unwrap_or(0.0)
                .clamp(0.0, 1.0) as f32;
            Answer::Choice {
                choice,
                probabilities,
                confidence,
            }
        }
        "score" => {
            let score = raw.get("score").and_then(Value::as_f64).unwrap_or(0.0) as f32;
            let confidence = raw
                .get("confidence")
                .and_then(Value::as_f64)
                .unwrap_or(0.0)
                .clamp(0.0, 1.0) as f32;
            Answer::Score { score, confidence }
        }
        "refusal" => Answer::Refusal {
            reason: raw
                .get("reason")
                .and_then(Value::as_str)
                .unwrap_or("policy_refusal")
                .to_string(),
        },
        other => Answer::Refusal {
            reason: format!("unsupported_openai_answer_type:{other}"),
        },
    }
}

#[derive(Debug, Deserialize)]
struct OpenAiApiResponse {
    model: Option<String>,
    #[serde(default)]
    answers: Vec<Value>,
    usage: Option<OpenAiUsage>,
}

#[derive(Debug, Deserialize)]
struct OpenAiUsage {
    #[serde(default)]
    input_tokens: u64,
    #[serde(default)]
    cached_tokens: u64,
    #[serde(default)]
    output_tokens: u64,
}

#[async_trait]
impl DecisionsProvider for OpenAiDecisionsProvider {
    fn id(&self) -> &'static str {
        "openai"
    }

    fn model(&self) -> &str {
        &self.model
    }

    fn base_url(&self) -> &str {
        &self.base_url
    }

    fn capabilities(&self) -> ProviderCapabilities {
        openai_capabilities()
    }

    async fn probe(&self) -> Result<String, AppError> {
        let mut qs = BTreeMap::new();
        qs.insert(
            "ok".into(),
            Question::Noul {
                instructions: "Return true if the input says ok.".into(),
            },
        );
        let req =
            DecisionRequest::new(Some(Value::String("ok".into())), vec![], qs).with_stage("probe");
        let _ = self.decide(req).await?;
        Ok(format!(
            "OpenAI Decisions API ready (model={}, boxes=false)",
            self.model
        ))
    }

    async fn decide(&self, req: DecisionRequest) -> Result<DecisionResponse, AppError> {
        let payload = self.build_payload(&req)?;
        let url = format!("{}/decisions", self.base_url);
        let resp = self
            .client
            .post(&url)
            .bearer_auth(&self.api_key)
            .json(&payload)
            .send()
            .await
            .map_err(|e| AppError::Transient(format!("OpenAI Decisions request failed: {e}")))?;
        let status = resp.status();
        let headers = resp.headers().clone();
        let body = resp
            .text()
            .await
            .map_err(|e| AppError::Transient(format!("OpenAI Decisions body error: {e}")))?;
        if !status.is_success() {
            return Err(map_http_status_error(status, &headers, &body));
        }
        self.parse_response(&body, &req.stage)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_cfg() -> DecisionsConfig {
        DecisionsConfig {
            provider: unspine_core::DecisionsProviderKind::OpenAi,
            base_url: DEFAULT_OPENAI_BASE_URL.into(),
            model: DEFAULT_OPENAI_MODEL.into(),
            api_key: Some("placeholder-test-key".into()),
            concurrency: 2,
            timeout_secs: 10,
            input_usd_per_1m: DEFAULT_OPENAI_INPUT_USD_PER_1M,
        }
    }

    #[test]
    fn translates_noul_choice_score_and_rejects_boxes() {
        let provider = OpenAiDecisionsProvider::try_new(&test_cfg()).expect("init");
        assert!(!provider.capabilities().boxes);

        let mut qs = BTreeMap::new();
        qs.insert(
            "has_tables".into(),
            Question::Noul {
                instructions: "Does page have tables?".into(),
            },
        );
        qs.insert(
            "layout_type".into(),
            Question::Choice {
                instructions: "Pick layout.".into(),
                criteria: BTreeMap::from([
                    ("text_only".into(), "Text".into()),
                    ("table_heavy".into(), "Tables".into()),
                ]),
            },
        );
        qs.insert(
            "trust".into(),
            Question::Score {
                instructions: "Trust level".into(),
                criteria: vec!["bad".into(), "mid".into(), "good".into()],
            },
        );
        let payload = provider
            .build_payload(&DecisionRequest::new(Some(json!({"page": 1})), vec![], qs))
            .expect("build");
        let q_arr = payload["questions"].as_array().expect("array");
        assert!(
            q_arr
                .iter()
                .any(|q| q["type"] == "predicate" && q["name"] == "has_tables")
        );
        assert!(
            q_arr
                .iter()
                .any(|q| q["type"] == "choice" && q["choices"].is_array())
        );
        assert!(
            q_arr
                .iter()
                .any(|q| q["type"] == "score" && q["levels"].is_array())
        );

        let box_qs = BTreeMap::from([(
            "figure_boxes".into(),
            Question::Boxes {
                instructions: "figures".into(),
                max: 4,
            },
        )]);
        let err = provider
            .build_payload(&DecisionRequest::new(None, vec![], box_qs))
            .expect_err("must reject boxes");
        assert!(matches!(err, AppError::NonRetryable { status: 422, .. }));
    }

    #[test]
    fn parses_openai_answers_including_refusal() {
        let provider = OpenAiDecisionsProvider::try_new(&test_cfg()).expect("init");
        let body = r#"{
            "model": "gpt-6-luna",
            "answers": [
                {"type": "predicate", "name": "has_tables", "probability": 0.88},
                {
                    "type": "choice",
                    "name": "layout_type",
                    "choice": "table_heavy",
                    "probabilities": [{"value": "table_heavy", "probability": 0.9}, {"value": "text_only", "probability": 0.1}],
                    "confidence": 0.9
                },
                {"type": "score", "name": "trust", "score": 1.8, "confidence": 0.85},
                {"type": "refusal", "name": "human_review_risk", "reason": "safety_policy"}
            ],
            "usage": {"input_tokens": 1200, "cached_tokens": 1000, "output_tokens": 0}
        }"#;
        let resp = provider.parse_response(body, "plan_page").expect("parse");
        assert!(matches!(
            &resp.answers["human_review_risk"],
            Answer::Refusal { reason } if reason == "safety_policy"
        ));
        assert!(matches!(
            &resp.answers["layout_type"],
            Answer::Choice { choice, probabilities, .. }
                if choice == "table_heavy" && (*probabilities.get("table_heavy").unwrap_or(&0.0) - 0.9).abs() < 1e-5
        ));
        assert_eq!(resp.cost.cached_tokens, 1000);
        // 200 uncached @ $0.10/1M + 1000 cached @ $0.01/1M = $0.00003
        assert!((resp.cost.estimated_usd - 0.00003).abs() < 1e-7);
    }
}
