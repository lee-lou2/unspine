//! Deterministic offline `ReplayVlmProvider` for `$0` CI tests.

use std::collections::{BTreeMap, VecDeque};
use std::path::Path;
use std::sync::Mutex;

use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use unspine_core::{AppError, CostEntry};

use crate::vlm::{VlmPageOutcome, VlmPageRequest, VlmProvider, parse_transcription_json};

/// Scripted entry inside a `ReplayVlmProvider` fixture.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ReplayVlmStep {
    Ok {
        raw_content: String,
        #[serde(default = "default_stop")]
        finish_reason: String,
        #[serde(default)]
        input_tokens: u64,
        #[serde(default)]
        output_tokens: u64,
        #[serde(default)]
        reasoning_tokens: u64,
        #[serde(default)]
        cached_tokens: u64,
    },
    TokenBudgetExhausted {
        #[serde(default)]
        reasoning_tokens: Option<u64>,
        #[serde(default)]
        completion_tokens: u64,
        #[serde(default)]
        input_tokens: u64,
        #[serde(default)]
        estimated_usd: f64,
    },
    Transient {
        message: String,
    },
    NonRetryable {
        status: u16,
        message: String,
    },
}

fn default_stop() -> String {
    "stop".into()
}

/// Serializable fixture file for `ReplayVlmProvider`.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ReplayVlmFixture {
    #[serde(default = "default_replay_model")]
    pub model: String,
    #[serde(default)]
    pub pages: BTreeMap<u32, String>,
    #[serde(default)]
    pub tile_pages: BTreeMap<String, String>,
}

fn default_replay_model() -> String {
    "replay-vlm-v1".into()
}

/// Offline deterministic `VlmProvider` for `$0` CI runs and recovery state-machine tests.
pub struct ReplayVlmProvider {
    model: String,
    pages: BTreeMap<u32, String>,
    tile_pages: BTreeMap<String, String>,
    sequences: Mutex<BTreeMap<u32, VecDeque<ReplayVlmStep>>>,
    recorded_requests: Mutex<Vec<VlmPageRequest>>,
}

impl ReplayVlmProvider {
    pub fn new(model: impl Into<String>) -> Self {
        Self {
            model: model.into(),
            pages: BTreeMap::new(),
            tile_pages: BTreeMap::new(),
            sequences: Mutex::new(BTreeMap::new()),
            recorded_requests: Mutex::new(Vec::new()),
        }
    }

    pub fn from_fixture(fixture: ReplayVlmFixture) -> Self {
        Self {
            model: fixture.model,
            pages: fixture.pages,
            tile_pages: fixture.tile_pages,
            sequences: Mutex::new(BTreeMap::new()),
            recorded_requests: Mutex::new(Vec::new()),
        }
    }

    pub fn from_json_file(path: &Path) -> Result<Self, AppError> {
        let raw = std::fs::read_to_string(path)?;
        let fixture: ReplayVlmFixture = serde_json::from_str(&raw)
            .map_err(|e| AppError::Other(format!("failed to parse replay VLM fixture: {e}")))?;
        Ok(Self::from_fixture(fixture))
    }

    pub fn with_page(mut self, page_num: u32, raw_json: impl Into<String>) -> Self {
        self.pages.insert(page_num, raw_json.into());
        self
    }

    pub fn with_tile(
        mut self,
        page_num: u32,
        tile_label: &str,
        raw_json: impl Into<String>,
    ) -> Self {
        self.tile_pages
            .insert(format!("{page_num}:{tile_label}"), raw_json.into());
        self
    }

    pub fn with_sequence(self, page_num: u32, steps: Vec<ReplayVlmStep>) -> Self {
        if let Ok(mut guard) = self.sequences.lock() {
            guard.insert(page_num, steps.into_iter().collect());
        }
        self
    }

    pub fn recorded_requests(&self) -> Vec<VlmPageRequest> {
        self.recorded_requests
            .lock()
            .map(|g| g.clone())
            .unwrap_or_default()
    }

    fn outcome_from_step(&self, step: ReplayVlmStep) -> Result<VlmPageOutcome, AppError> {
        match step {
            ReplayVlmStep::Ok {
                raw_content,
                finish_reason,
                input_tokens,
                output_tokens,
                reasoning_tokens,
                cached_tokens,
            } => {
                let cost = CostEntry {
                    provider: "replay".into(),
                    model: self.model.clone(),
                    stage: "vlm_replay".into(),
                    calls: 1,
                    input_tokens,
                    output_tokens,
                    reasoning_tokens,
                    cached_tokens,
                    estimated_usd: 0.0,
                };
                if finish_reason == "length" || raw_content.trim().is_empty() {
                    return Err(AppError::TokenBudgetExhausted {
                        reasoning_tokens: Some(reasoning_tokens),
                        completion_tokens: output_tokens,
                        billed_cost: Some(Box::new(cost)),
                    });
                }
                let transcription = parse_transcription_json(&raw_content)?;
                Ok(VlmPageOutcome {
                    raw_content,
                    transcription,
                    finish_reason,
                    cost,
                    used_model: self.model.clone(),
                    used_reasoning_effort: Some("low".into()),
                    downgraded_params: Vec::new(),
                })
            }
            ReplayVlmStep::TokenBudgetExhausted {
                reasoning_tokens,
                completion_tokens,
                input_tokens,
                estimated_usd,
            } => {
                let billed_cost =
                    if input_tokens > 0 || completion_tokens > 0 || estimated_usd > 0.0 {
                        Some(Box::new(CostEntry {
                            provider: "replay".into(),
                            model: self.model.clone(),
                            stage: "vlm_replay".into(),
                            calls: 1,
                            input_tokens,
                            output_tokens: completion_tokens,
                            reasoning_tokens: reasoning_tokens.unwrap_or(0),
                            cached_tokens: 0,
                            estimated_usd,
                        }))
                    } else {
                        None
                    };
                Err(AppError::TokenBudgetExhausted {
                    reasoning_tokens,
                    completion_tokens,
                    billed_cost,
                })
            }
            ReplayVlmStep::Transient { message } => Err(AppError::Transient(message)),
            ReplayVlmStep::NonRetryable { status, message } => {
                Err(AppError::NonRetryable { status, message })
            }
        }
    }
}

#[async_trait]
impl VlmProvider for ReplayVlmProvider {
    async fn transcribe_page(&self, req: VlmPageRequest) -> Result<VlmPageOutcome, AppError> {
        if let Ok(mut rec) = self.recorded_requests.lock() {
            rec.push(req.clone());
        }

        if let Ok(mut seqs) = self.sequences.lock()
            && let Some(q) = seqs.get_mut(&req.page_num)
            && let Some(step) = q.pop_front()
        {
            return self.outcome_from_step(step);
        }

        if let Some(tile) = req.tile_label.as_deref() {
            let key = format!("{}:{tile}", req.page_num);
            if let Some(raw) = self.tile_pages.get(&key) {
                return self.outcome_from_step(ReplayVlmStep::Ok {
                    raw_content: raw.clone(),
                    finish_reason: "stop".into(),
                    input_tokens: 512,
                    output_tokens: 256,
                    reasoning_tokens: 64,
                    cached_tokens: 0,
                });
            }
        }

        if let Some(raw) = self.pages.get(&req.page_num) {
            return self.outcome_from_step(ReplayVlmStep::Ok {
                raw_content: raw.clone(),
                finish_reason: "stop".into(),
                input_tokens: 1024,
                output_tokens: 512,
                reasoning_tokens: 128,
                cached_tokens: 512,
            });
        }

        Err(AppError::Transient(format!(
            "no replay VLM fixture for page {} (tile={:?})",
            req.page_num, req.tile_label
        )))
    }

    async fn probe(&self) -> Result<String, AppError> {
        Ok(format!("ok: replay model '{}' ready", self.model))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use unspine_core::{AnchorTrust, LangTag, WritingDirection};

    #[tokio::test]
    async fn replay_vlm_returns_deterministic_outcome() {
        let json = r#"{"schema_version":"1.0","blocks":[{"type":"paragraph","content":["오프라인 리플레이 테스트"]}],"slot_accounting":[],"dropped_elements":[]}"#;
        let provider = ReplayVlmProvider::new("replay-test").with_page(1, json);
        let probe = provider.probe().await.expect("probe should succeed");
        assert!(probe.contains("replay-test"));

        let req = VlmPageRequest {
            page_num: 1,
            image_jpeg: vec![0xFF, 0xD8, 0xFF],
            anchor_text: None,
            anchor_trust: AnchorTrust::None,
            expected_slots: Vec::new(),
            lang_hint: Some(LangTag::Ko),
            writing_dir: WritingDirection::LtrHorizontal,
            prev_tail: None,
            open_thead_hint: None,
            context_hint: None,
            max_tokens: 4096,
            reasoning_effort: Some("low".into()),
            temperature: 0.0,
            tile_label: None,
            is_supervisor: false,
            rules_prompt: None,
            rules_digest: None,
        };
        let out = provider
            .transcribe_page(req)
            .await
            .expect("replay should succeed");
        assert_eq!(out.cost.estimated_usd, 0.0);
        assert_eq!(out.transcription.blocks.len(), 1);
        assert_eq!(provider.recorded_requests().len(), 1);
    }
}
