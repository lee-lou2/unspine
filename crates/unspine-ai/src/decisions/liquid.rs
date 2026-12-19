//! Liquid AI System One decisions provider (`POST {base_url}/systemone`, default `d1.3-ultra`).

use async_trait::async_trait;
use serde::Deserialize;
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use tracing::warn;
use unspine_core::{AppError, ColumnLayout, CostEntry, DecisionsConfig, NormBox, WritingDirection};

use super::{
    Answer, DecisionRequest, DecisionResponse, DecisionsProvider, ProviderCapabilities, Question,
    RawDetectedBox, build_http_client, map_http_status_error, require_api_key,
    sort_boxes_reading_order,
};

pub const DEFAULT_LIQUID_BASE_URL: &str = "https://api.liquid.ai/decisions/v1";
pub const DEFAULT_LIQUID_MODEL: &str = "d1.3-ultra";
pub const DEFAULT_LIQUID_INPUT_USD_PER_1M: f64 = 0.042;
pub const LIQUID_MAX_QUESTIONS: usize = 128;
pub const LIQUID_MAX_BODY_BYTES: usize = 4_500_000;
pub const LIQUID_MAX_TEXT_BYTES_PER_QUESTION: usize = 250_000;
pub const LIQUID_MAX_IMAGES_NO_BOXES: usize = 8;

pub(crate) fn liquid_capabilities() -> ProviderCapabilities {
    ProviderCapabilities {
        boxes: true,
        multi_label: true,
        multi_image: true,
        calibrated: true,
        max_questions: LIQUID_MAX_QUESTIONS,
        max_body_bytes: LIQUID_MAX_BODY_BYTES,
        max_images_with_boxes: 1,
    }
}

pub fn reject_deprecated_model(model: &str) -> Result<(), AppError> {
    let trimmed = model.trim();
    if matches!(
        trimmed.to_ascii_lowercase().as_str(),
        "d1" | "d1.1" | "d1-ultra"
    ) {
        return Err(AppError::Config(format!(
            "deprecated Liquid model '{trimmed}'; use '{DEFAULT_LIQUID_MODEL}' (or 'd1.3' / 'd1.2-ultra' / 'd1.2')"
        )));
    }
    Ok(())
}

pub struct LiquidDecisionsProvider {
    client: reqwest::Client,
    base_url: String,
    model: String,
    api_key: String,
    input_usd_per_1m: f64,
}

impl LiquidDecisionsProvider {
    pub fn try_new(cfg: &DecisionsConfig) -> Result<Self, AppError> {
        let model = if cfg.model.trim().is_empty() {
            DEFAULT_LIQUID_MODEL.to_string()
        } else {
            cfg.model.trim().to_string()
        };
        reject_deprecated_model(&model)?;
        let api_key = require_api_key(cfg, "LIQUID_API_KEY")?.to_string();
        let base_url = if cfg.base_url.trim().is_empty() {
            DEFAULT_LIQUID_BASE_URL.to_string()
        } else {
            cfg.base_url.trim().trim_end_matches('/').to_string()
        };
        let input_usd_per_1m = if cfg.input_usd_per_1m > 0.0 {
            cfg.input_usd_per_1m
        } else {
            DEFAULT_LIQUID_INPUT_USD_PER_1M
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
                message: "decisions request requires at least one question".into(),
            });
        }
        if req.questions.len() > LIQUID_MAX_QUESTIONS {
            return Err(AppError::NonRetryable {
                status: 400,
                message: format!(
                    "Liquid allows at most {LIQUID_MAX_QUESTIONS} questions per request (got {})",
                    req.questions.len()
                ),
            });
        }
        if req.has_boxes() && req.images.len() != 1 {
            return Err(AppError::NonRetryable {
                status: 422,
                message: format!(
                    "Liquid box/boxes questions require exactly 1 image (got {})",
                    req.images.len()
                ),
            });
        }
        if req.images.len() > LIQUID_MAX_IMAGES_NO_BOXES {
            return Err(AppError::NonRetryable {
                status: 422,
                message: format!(
                    "Liquid allows at most {LIQUID_MAX_IMAGES_NO_BOXES} images per request (got {})",
                    req.images.len()
                ),
            });
        }

        let state_bytes = req
            .state
            .as_ref()
            .and_then(|v| serde_json::to_vec(v).ok())
            .map_or(0, |b| b.len());

        let mut questions_map = Map::with_capacity(req.questions.len());
        for (key, q) in &req.questions {
            let q_val = match q {
                Question::Noul { instructions } => json!({
                    "type": "noul",
                    "instructions": instructions,
                }),
                Question::Choice {
                    instructions,
                    criteria,
                } => json!({
                    "type": "choice",
                    "instructions": instructions,
                    "criteria": criteria,
                }),
                Question::Score {
                    instructions,
                    criteria,
                } => json!({
                    "type": "score",
                    "instructions": instructions,
                    "criteria": criteria,
                }),
                Question::Boxes { instructions, max } => json!({
                    "type": "boxes",
                    "instructions": instructions,
                    "max": (*max).clamp(1, 64),
                }),
            };
            let q_bytes = serde_json::to_vec(&q_val).map_or(0, |b| b.len());
            if state_bytes + q_bytes > LIQUID_MAX_TEXT_BYTES_PER_QUESTION {
                return Err(AppError::NonRetryable {
                    status: 422,
                    message: format!(
                        "question '{key}' plus state exceeds Liquid {LIQUID_MAX_TEXT_BYTES_PER_QUESTION}-byte UTF-8 limit"
                    ),
                });
            }
            questions_map.insert(key.clone(), q_val);
        }

        let mut root = Map::new();
        root.insert("model".into(), Value::String(self.model.clone()));
        if let Some(state) = &req.state {
            root.insert("state".into(), state.clone());
        } else {
            root.insert("state".into(), Value::Null);
        }
        if !req.images.is_empty() {
            let imgs: Vec<Value> = req
                .images
                .iter()
                .map(|img| Value::String(img.to_data_url()))
                .collect();
            root.insert("images".into(), Value::Array(imgs));
        }
        root.insert("questions".into(), Value::Object(questions_map));

        let payload = Value::Object(root);
        let body_len = serde_json::to_vec(&payload)
            .map_err(|e| AppError::Other(format!("failed to serialize Liquid payload: {e}")))?
            .len();
        if body_len > LIQUID_MAX_BODY_BYTES {
            return Err(AppError::NonRetryable {
                status: 413,
                message: format!(
                    "Liquid request body ({body_len} bytes) exceeds {LIQUID_MAX_BODY_BYTES}-byte limit"
                ),
            });
        }
        Ok(payload)
    }

    pub fn parse_response(&self, body: &str, stage: &str) -> Result<DecisionResponse, AppError> {
        let parsed: LiquidApiResponse = serde_json::from_str(body)
            .map_err(|e| AppError::Transient(format!("invalid Liquid JSON response: {e}")))?;

        let mut answers = BTreeMap::new();
        for (key, raw) in parsed.answers {
            let ans = parse_single_answer(&key, raw);
            answers.insert(key, ans);
        }

        let input_tokens = parsed.usage.as_ref().map_or(0, |u| u.input_tokens);
        let output_tokens = parsed.usage.as_ref().map_or(0, |u| u.output_tokens);
        let estimated_usd = parsed
            .usage
            .as_ref()
            .and_then(|u| u.cost)
            .unwrap_or_else(|| (input_tokens as f64 / 1_000_000.0) * self.input_usd_per_1m);

        let model = parsed.model.unwrap_or_else(|| self.model.clone());
        Ok(DecisionResponse {
            provider: "liquid".into(),
            model: model.clone(),
            answers,
            cost: CostEntry {
                provider: "liquid".into(),
                model,
                stage: stage.to_string(),
                calls: 1,
                input_tokens,
                output_tokens,
                reasoning_tokens: 0,
                cached_tokens: 0,
                estimated_usd,
            },
        })
    }
}

fn parse_single_answer(key: &str, raw: Value) -> Answer {
    let ans_type = raw.get("type").and_then(Value::as_str).unwrap_or("");
    match ans_type {
        "noul" => {
            let p = raw
                .get("noul")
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
        "boxes" => {
            let at_least = raw
                .get("at_least")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let mut boxes = Vec::new();
            if let Some(items) = raw.get("boxes").and_then(Value::as_array) {
                for item in items {
                    let Some(b) = item.get("box").and_then(Value::as_object) else {
                        continue;
                    };
                    let (Some(top), Some(bottom), Some(left), Some(right)) = (
                        b.get("top").and_then(Value::as_f64),
                        b.get("bottom").and_then(Value::as_f64),
                        b.get("left").and_then(Value::as_f64),
                        b.get("right").and_then(Value::as_f64),
                    ) else {
                        warn!("skipping incomplete box entry in question '{key}'");
                        continue;
                    };
                    let bbox = match NormBox::try_new(
                        top as f32,
                        bottom as f32,
                        left as f32,
                        right as f32,
                    ) {
                        Ok(nb) => nb,
                        Err(e) => {
                            warn!("skipping degenerate box in question '{key}': {e}");
                            continue;
                        }
                    };
                    let found = item
                        .get("found")
                        .and_then(Value::as_f64)
                        .unwrap_or(0.0)
                        .clamp(0.0, 1.0) as f32;
                    let confidence = item
                        .get("confidence")
                        .and_then(Value::as_f64)
                        .unwrap_or(0.0)
                        .clamp(0.0, 1.0) as f32;
                    boxes.push(RawDetectedBox {
                        bbox,
                        found,
                        confidence,
                    });
                }
            }
            // Liquid returns boxes sorted by left edge then top; immediately normalize to reading order.
            sort_boxes_reading_order(
                &mut boxes,
                ColumnLayout::Single,
                WritingDirection::LtrHorizontal,
            );
            Answer::Boxes { boxes, at_least }
        }
        "refusal" => Answer::Refusal {
            reason: raw
                .get("reason")
                .and_then(Value::as_str)
                .unwrap_or("refusal")
                .to_string(),
        },
        other => Answer::Refusal {
            reason: format!("unsupported_liquid_answer_type:{other}"),
        },
    }
}

#[derive(Debug, Deserialize)]
struct LiquidApiResponse {
    model: Option<String>,
    #[serde(default)]
    answers: BTreeMap<String, Value>,
    usage: Option<LiquidUsage>,
}

#[derive(Debug, Deserialize)]
struct LiquidUsage {
    #[serde(default)]
    input_tokens: u64,
    #[serde(default)]
    output_tokens: u64,
    cost: Option<f64>,
}

#[async_trait]
impl DecisionsProvider for LiquidDecisionsProvider {
    fn id(&self) -> &'static str {
        "liquid"
    }

    fn model(&self) -> &str {
        &self.model
    }

    fn base_url(&self) -> &str {
        &self.base_url
    }

    fn capabilities(&self) -> ProviderCapabilities {
        liquid_capabilities()
    }

    async fn probe(&self) -> Result<String, AppError> {
        let url = format!("{}/models", self.base_url);
        let resp = self
            .client
            .get(&url)
            .bearer_auth(&self.api_key)
            .send()
            .await
            .map_err(|e| AppError::Transient(format!("Liquid probe request failed: {e}")))?;
        let status = resp.status();
        let headers = resp.headers().clone();
        let body = resp
            .text()
            .await
            .map_err(|e| AppError::Transient(format!("Liquid probe body error: {e}")))?;
        if !status.is_success() {
            return Err(map_http_status_error(status, &headers, &body));
        }

        if let Ok(val) = serde_json::from_str::<Value>(&body)
            && let Some(data) = val.get("data").and_then(Value::as_array)
        {
            let found = data
                .iter()
                .find(|m| m.get("id").and_then(Value::as_str) == Some(self.model.as_str()));
            if let Some(m) = found
                && let Some(mods) = m.get("input_modalities").and_then(Value::as_array)
            {
                let has_image = mods.iter().any(|x| x.as_str() == Some("image"));
                if !has_image {
                    return Err(AppError::Config(format!(
                        "Liquid model '{}' does not advertise 'image' input modality",
                        self.model
                    )));
                }
            }
        }
        Ok(format!(
            "Liquid System One ready (model={}, boxes=true)",
            self.model
        ))
    }

    async fn decide(&self, req: DecisionRequest) -> Result<DecisionResponse, AppError> {
        let payload = self.build_payload(&req)?;
        let url = format!("{}/systemone", self.base_url);
        let resp = self
            .client
            .post(&url)
            .bearer_auth(&self.api_key)
            .json(&payload)
            .send()
            .await
            .map_err(|e| AppError::Transient(format!("Liquid decide request failed: {e}")))?;
        let status = resp.status();
        let headers = resp.headers().clone();
        let body = resp
            .text()
            .await
            .map_err(|e| AppError::Transient(format!("Liquid decide body error: {e}")))?;
        if !status.is_success() {
            return Err(map_http_status_error(status, &headers, &body));
        }
        self.parse_response(&body, &req.stage)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::decisions::DecisionImage;

    fn test_cfg(model: &str) -> DecisionsConfig {
        DecisionsConfig {
            provider: unspine_core::DecisionsProviderKind::Liquid,
            base_url: DEFAULT_LIQUID_BASE_URL.into(),
            model: model.into(),
            api_key: Some("placeholder-test-key".into()),
            concurrency: 2,
            timeout_secs: 10,
            input_usd_per_1m: DEFAULT_LIQUID_INPUT_USD_PER_1M,
        }
    }

    #[test]
    fn rejects_deprecated_liquid_models() {
        for dep in ["d1", "d1.1", "d1-ultra", "D1"] {
            assert!(
                LiquidDecisionsProvider::try_new(&test_cfg(dep)).is_err(),
                "expected {dep} to be rejected"
            );
        }
        assert!(LiquidDecisionsProvider::try_new(&test_cfg("d1.3-ultra")).is_ok());
    }

    #[test]
    fn enforces_single_image_constraint_for_boxes() {
        let provider = LiquidDecisionsProvider::try_new(&test_cfg("d1.3-ultra")).expect("init");
        let mut qs = BTreeMap::new();
        qs.insert(
            "figure_boxes".into(),
            Question::Boxes {
                instructions: "figures".into(),
                max: 8,
            },
        );
        let img = DecisionImage {
            mime_type: "image/jpeg".into(),
            bytes: vec![0xFF, 0xD8, 0xFF, 0xE0],
        };
        let req_two = DecisionRequest::new(None, vec![img.clone(), img.clone()], qs.clone());
        let err = provider
            .build_payload(&req_two)
            .expect_err("must reject 2 images");
        assert!(matches!(err, AppError::NonRetryable { status: 422, .. }));

        let req_one = DecisionRequest::new(None, vec![img], qs);
        let payload = provider.build_payload(&req_one).expect("1 image allowed");
        assert!(
            payload["images"][0]
                .as_str()
                .expect("data url")
                .starts_with("data:image/jpeg;base64,")
        );
        assert_eq!(payload["questions"]["figure_boxes"]["max"], 8);
    }

    #[test]
    fn parses_liquid_response_and_resorts_boxes_into_reading_order() {
        let provider = LiquidDecisionsProvider::try_new(&test_cfg("d1.3-ultra")).expect("init");
        // Intentionally returned in Liquid's left-then-top order: bottom-left first, top-right second.
        let body = r#"{
            "model": "d1.3-ultra",
            "answers": {
                "has_tables": {"type": "noul", "noul": 0.91},
                "layout_type": {
                    "type": "choice",
                    "choice": "mixed_text_figures",
                    "probabilities": {"text_only": 0.05, "mixed_text_figures": 0.95},
                    "confidence": 0.92
                },
                "native_text_trust": {"type": "score", "score": 3.42, "confidence": 0.87},
                "figure_boxes": {
                    "type": "boxes",
                    "boxes": [
                        {"box": {"top": 0.62, "bottom": 0.88, "left": 0.08, "right": 0.45}, "found": 0.97, "confidence": 0.81},
                        {"box": {"top": 0.12, "bottom": 0.36, "left": 0.50, "right": 0.92}, "found": 0.99, "confidence": 0.88},
                        {"box": null, "found": 0.21, "confidence": 0.10}
                    ],
                    "count": 2,
                    "at_least": true,
                    "presence": [0.97, 0.99]
                }
            },
            "usage": {"input_tokens": 5000, "output_tokens": 0}
        }"#;
        let resp = provider.parse_response(body, "plan_page").expect("parse");
        assert_eq!(resp.cost.input_tokens, 5000);
        assert_eq!(resp.cost.output_tokens, 0);
        assert!((resp.cost.estimated_usd - 0.00021).abs() < 1e-7);

        match &resp.answers["figure_boxes"] {
            Answer::Boxes { boxes, at_least } => {
                assert!(*at_least);
                assert_eq!(boxes.len(), 2);
                assert!(
                    boxes[0].bbox.top < boxes[1].bbox.top,
                    "must sort top-to-bottom"
                );
                assert!((boxes[0].bbox.top - 0.12).abs() < 1e-5);
            }
            other => panic!("unexpected answer: {other:?}"),
        }
        assert!(matches!(
            resp.answers["has_tables"],
            Answer::Noul { probability } if (probability - 0.91).abs() < 1e-5
        ));
        assert!(matches!(
            resp.answers["native_text_trust"],
            Answer::Score { score, .. } if (score - 3.42).abs() < 1e-5
        ));
    }
}
