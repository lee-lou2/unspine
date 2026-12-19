//! Decisions provider trait, provider implementations (Liquid `d1.3-ultra`, OpenAI `gpt-6-luna`,
//! generic OpenAI-compatible JSON fallback, and offline heuristic fallback), and Decisions-first
//! page planning engine.

pub mod compat;
pub mod liquid;
pub mod openai;
pub mod planner;

pub use compat::{HeuristicDecisionsProvider, OpenAiCompatDecisionsProvider};
pub use liquid::LiquidDecisionsProvider;
pub use openai::OpenAiDecisionsProvider;
pub use planner::PagePlanner;

use async_trait::async_trait;
use base64::{Engine as _, engine::general_purpose::STANDARD as BASE64_STANDARD};
use reqwest::header::HeaderMap;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use tracing::warn;
use unspine_core::{
    AppError, ColumnLayout, CostEntry, DecisionsConfig, DecisionsProviderKind, NormBox, USER_AGENT,
    WritingDirection,
};

const CACHE_SCHEMA_VERSION: &str = "decisions-cache-v1";

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub struct ProviderCapabilities {
    pub boxes: bool,
    pub multi_label: bool,
    pub multi_image: bool,
    pub calibrated: bool,
    pub max_questions: usize,
    pub max_body_bytes: usize,
    pub max_images_with_boxes: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Question {
    Noul {
        instructions: String,
    },
    Choice {
        instructions: String,
        criteria: BTreeMap<String, String>,
    },
    Score {
        instructions: String,
        criteria: Vec<String>,
    },
    Boxes {
        instructions: String,
        max: u8,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct RawDetectedBox {
    pub bbox: NormBox,
    pub found: f32,
    pub confidence: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Answer {
    Noul {
        probability: f32,
    },
    Choice {
        choice: String,
        probabilities: BTreeMap<String, f32>,
        confidence: f32,
    },
    Score {
        score: f32,
        confidence: f32,
    },
    Boxes {
        boxes: Vec<RawDetectedBox>,
        at_least: bool,
    },
    Refusal {
        reason: String,
    },
}

#[derive(Debug, Clone)]
pub struct DecisionImage {
    pub mime_type: String,
    pub bytes: Vec<u8>,
}

impl DecisionImage {
    pub fn from_bytes(bytes: Vec<u8>) -> Self {
        let mime_type = detect_image_mime(&bytes).to_string();
        Self { mime_type, bytes }
    }

    pub fn to_data_url(&self) -> String {
        format!(
            "data:{};base64,{}",
            self.mime_type,
            BASE64_STANDARD.encode(&self.bytes)
        )
    }

    pub fn sha256_hex(&self) -> String {
        let mut hasher = Sha256::new();
        hasher.update(&self.bytes);
        hex::encode(hasher.finalize())
    }
}

#[derive(Debug, Clone)]
pub struct DecisionRequest {
    pub state: Option<serde_json::Value>,
    pub images: Vec<DecisionImage>,
    pub questions: BTreeMap<String, Question>,
    pub stage: String,
    pub cache_key: Option<String>,
}

impl DecisionRequest {
    pub fn new(
        state: Option<serde_json::Value>,
        images: Vec<DecisionImage>,
        questions: BTreeMap<String, Question>,
    ) -> Self {
        Self {
            state,
            images,
            questions,
            stage: "decisions".to_string(),
            cache_key: None,
        }
    }

    pub fn with_stage(mut self, stage: impl Into<String>) -> Self {
        self.stage = stage.into();
        self
    }

    pub fn has_boxes(&self) -> bool {
        self.questions
            .values()
            .any(|q| matches!(q, Question::Boxes { .. }))
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DecisionResponse {
    pub provider: String,
    pub model: String,
    pub answers: BTreeMap<String, Answer>,
    pub cost: CostEntry,
}

#[async_trait]
pub trait DecisionsProvider: Send + Sync {
    fn id(&self) -> &'static str;
    fn model(&self) -> &str;
    fn capabilities(&self) -> ProviderCapabilities;
    async fn probe(&self) -> Result<String, AppError>;
    async fn decide(&self, req: DecisionRequest) -> Result<DecisionResponse, AppError>;
}

/// Build a decisions provider from configuration, optionally wrapping it in a SHA-256 flat-file
/// cache. Configuration errors (e.g., deprecated Liquid models or missing keys) are surfaced when
/// `probe()` or `decide()` is invoked so invalid configs fail closed instead of silently degrading.
pub fn build_decisions_provider(
    cfg: &DecisionsConfig,
    cache_dir: Option<PathBuf>,
) -> Arc<dyn DecisionsProvider> {
    let inner: Arc<dyn DecisionsProvider> = match cfg.provider {
        DecisionsProviderKind::Liquid => match LiquidDecisionsProvider::try_new(cfg) {
            Ok(p) => Arc::new(p),
            Err(e) => Arc::new(UnavailableDecisionsProvider {
                id: "liquid",
                model: cfg.model.clone(),
                caps: liquid::liquid_capabilities(),
                reason: e.to_string(),
            }),
        },
        DecisionsProviderKind::OpenAi => match OpenAiDecisionsProvider::try_new(cfg) {
            Ok(p) => Arc::new(p),
            Err(e) => Arc::new(UnavailableDecisionsProvider {
                id: "openai",
                model: cfg.model.clone(),
                caps: openai::openai_capabilities(),
                reason: e.to_string(),
            }),
        },
        DecisionsProviderKind::OpenAiCompat => match OpenAiCompatDecisionsProvider::try_new(cfg) {
            Ok(p) => Arc::new(p),
            Err(e) => Arc::new(UnavailableDecisionsProvider {
                id: "openai_compat",
                model: cfg.model.clone(),
                caps: compat::compat_capabilities(),
                reason: e.to_string(),
            }),
        },
        DecisionsProviderKind::None => Arc::new(HeuristicDecisionsProvider::new()),
    };

    match cache_dir {
        Some(dir) if inner.id() != "heuristic" => Arc::new(CachedDecisionsProvider { inner, dir }),
        _ => inner,
    }
}

struct UnavailableDecisionsProvider {
    id: &'static str,
    model: String,
    caps: ProviderCapabilities,
    reason: String,
}

#[async_trait]
impl DecisionsProvider for UnavailableDecisionsProvider {
    fn id(&self) -> &'static str {
        self.id
    }

    fn model(&self) -> &str {
        &self.model
    }

    fn capabilities(&self) -> ProviderCapabilities {
        self.caps
    }

    async fn probe(&self) -> Result<String, AppError> {
        Err(AppError::Config(self.reason.clone()))
    }

    async fn decide(&self, _req: DecisionRequest) -> Result<DecisionResponse, AppError> {
        Err(AppError::Config(self.reason.clone()))
    }
}

struct CachedDecisionsProvider {
    inner: Arc<dyn DecisionsProvider>,
    dir: PathBuf,
}

impl CachedDecisionsProvider {
    fn cache_path(&self, req: &DecisionRequest) -> PathBuf {
        let key = req.cache_key.clone().unwrap_or_else(|| {
            let mut hasher = Sha256::new();
            hasher.update(CACHE_SCHEMA_VERSION.as_bytes());
            hasher.update(b"\0");
            hasher.update(self.inner.id().as_bytes());
            hasher.update(b"\0");
            hasher.update(self.inner.model().as_bytes());
            hasher.update(b"\0");
            if let Some(state) = &req.state
                && let Ok(bytes) = serde_json::to_vec(state)
            {
                hasher.update(&bytes);
            }
            hasher.update(b"\0");
            for img in &req.images {
                hasher.update(img.sha256_hex().as_bytes());
                hasher.update(b",");
            }
            hasher.update(b"\0");
            if let Ok(bytes) = serde_json::to_vec(&req.questions) {
                hasher.update(&bytes);
            }
            hex::encode(hasher.finalize())
        });
        let shard = key.get(..2).unwrap_or("00");
        self.dir
            .join("decisions")
            .join(shard)
            .join(format!("{key}.json"))
    }
}

#[async_trait]
impl DecisionsProvider for CachedDecisionsProvider {
    fn id(&self) -> &'static str {
        self.inner.id()
    }

    fn model(&self) -> &str {
        self.inner.model()
    }

    fn capabilities(&self) -> ProviderCapabilities {
        self.inner.capabilities()
    }

    async fn probe(&self) -> Result<String, AppError> {
        self.inner.probe().await
    }

    async fn decide(&self, req: DecisionRequest) -> Result<DecisionResponse, AppError> {
        let path = self.cache_path(&req);
        if let Ok(raw) = tokio::fs::read(&path).await
            && let Ok(mut cached) = serde_json::from_slice::<DecisionResponse>(&raw)
        {
            let prev_in = cached.cost.input_tokens;
            cached.cost = CostEntry {
                provider: cached.provider.clone(),
                model: cached.model.clone(),
                stage: req.stage.clone(),
                calls: 0,
                input_tokens: prev_in,
                output_tokens: 0,
                reasoning_tokens: 0,
                cached_tokens: prev_in,
                estimated_usd: 0.0,
            };
            return Ok(cached);
        }

        let resp = self.inner.decide(req).await?;
        if let Some(parent) = path.parent()
            && let Err(e) = tokio::fs::create_dir_all(parent).await
        {
            warn!(
                "failed to create decisions cache dir {}: {e}",
                parent.display()
            );
            return Ok(resp);
        }
        if let Ok(bytes) = serde_json::to_vec(&resp) {
            static TMP_SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
            let seq = TMP_SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            let tmp = path.with_extension(format!("json.{seq}.tmp"));
            if tokio::fs::write(&tmp, &bytes).await.is_ok()
                && let Err(e) = tokio::fs::rename(&tmp, &path).await
            {
                warn!("failed to commit decisions cache {}: {e}", path.display());
                let _ = tokio::fs::remove_file(&tmp).await;
            }
        }
        Ok(resp)
    }
}

pub(crate) fn build_http_client(timeout_secs: u64) -> Result<reqwest::Client, AppError> {
    reqwest::Client::builder()
        .user_agent(USER_AGENT)
        .timeout(Duration::from_secs(timeout_secs.max(1)))
        .build()
        .map_err(|e| AppError::Config(format!("failed to build HTTP client: {e}")))
}

pub(crate) fn detect_image_mime(bytes: &[u8]) -> &'static str {
    if bytes.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]) {
        "image/png"
    } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        "image/jpeg"
    } else if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        "image/webp"
    } else {
        "image/png"
    }
}

pub(crate) fn parse_retry_after(headers: &HeaderMap) -> Option<u64> {
    headers
        .get(reqwest::header::RETRY_AFTER)
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.trim().parse::<u64>().ok())
}

pub(crate) fn map_http_status_error(
    status: reqwest::StatusCode,
    headers: &HeaderMap,
    body: &str,
) -> AppError {
    let code = status.as_u16();
    let msg = extract_safe_error_message(body);
    match code {
        429 | 503 => AppError::RateLimited {
            status: code,
            retry_after_secs: parse_retry_after(headers),
            message: msg,
        },
        400 | 401 | 402 | 403 | 404 | 413 | 422 => AppError::NonRetryable {
            status: code,
            message: msg,
        },
        _ => AppError::Transient(format!("HTTP {code}: {msg}")),
    }
}

fn extract_safe_error_message(body: &str) -> String {
    let raw = serde_json::from_str::<serde_json::Value>(body)
        .ok()
        .and_then(|v| {
            v.pointer("/error/message")
                .or_else(|| v.pointer("/detail"))
                .or_else(|| v.pointer("/message"))
                .and_then(|m| m.as_str())
                .map(str::to_string)
        })
        .unwrap_or_else(|| body.trim().to_string());
    let truncated: String = raw.chars().take(400).collect();
    if truncated.contains("liquid_") || truncated.contains("sk-") {
        "[redacted provider error containing token-like prefix]".to_string()
    } else {
        truncated
    }
}

/// Sort bounding boxes into reading order.
/// Liquid's API returns boxes sorted by `left` edge then `top`; this restores natural top-to-bottom
/// row order for single-column pages and band/column-aware reading order for multi-column/RTL pages.
pub(crate) fn sort_boxes_reading_order(
    boxes: &mut [RawDetectedBox],
    columns: ColumnLayout,
    direction: WritingDirection,
) {
    let indices = reading_order_indices(
        &boxes.iter().map(|b| b.bbox).collect::<Vec<_>>(),
        columns,
        direction,
    );
    let snapshot = boxes.to_vec();
    for (dst, src_idx) in boxes.iter_mut().zip(indices) {
        *dst = snapshot[src_idx].clone();
    }
}

/// Return permutation indices ordering normalized boxes into human reading order.
pub(crate) fn reading_order_indices(
    boxes: &[NormBox],
    columns: ColumnLayout,
    direction: WritingDirection,
) -> Vec<usize> {
    let mut idxs: Vec<usize> = (0..boxes.len()).collect();
    if idxs.len() <= 1 {
        return idxs;
    }

    let rtl = matches!(
        direction,
        WritingDirection::RtlHorizontal | WritingDirection::VerticalRl
    );

    match columns {
        ColumnLayout::Single | ColumnLayout::Mixed => {
            idxs.sort_by(|&a, &b| cmp_row_then_x(&boxes[a], &boxes[b], rtl));
        }
        ColumnLayout::TwoColumn | ColumnLayout::MultiColumn => {
            let num_cols: f32 = if columns == ColumnLayout::TwoColumn {
                2.0
            } else {
                3.0
            };
            // Partition into horizontal bands separated by full-width spanning elements (>65% width).
            let mut spanning: Vec<usize> = idxs
                .iter()
                .copied()
                .filter(|&i| boxes[i].width() > 0.65)
                .collect();
            spanning.sort_by(|&a, &b| boxes[a].top.total_cmp(&boxes[b].top));

            let mut ordered = Vec::with_capacity(boxes.len());
            let mut prev_split_y = f32::NEG_INFINITY;
            for sp in spanning {
                let sp_center = (boxes[sp].top + boxes[sp].bottom) * 0.5;
                let mut band: Vec<usize> = idxs
                    .iter()
                    .copied()
                    .filter(|&i| {
                        i != sp && boxes[i].width() <= 0.65 && {
                            let cy = (boxes[i].top + boxes[i].bottom) * 0.5;
                            cy >= prev_split_y && cy < sp_center
                        }
                    })
                    .collect();
                sort_column_band(&mut band, boxes, num_cols, rtl);
                ordered.extend(band);
                ordered.push(sp);
                prev_split_y = sp_center;
            }
            let mut tail: Vec<usize> = idxs
                .iter()
                .copied()
                .filter(|&i| {
                    boxes[i].width() <= 0.65 && {
                        let cy = (boxes[i].top + boxes[i].bottom) * 0.5;
                        cy >= prev_split_y
                    }
                })
                .collect();
            sort_column_band(&mut tail, boxes, num_cols, rtl);
            ordered.extend(tail);
            idxs = ordered;
        }
    }
    idxs
}

fn sort_column_band(band: &mut [usize], boxes: &[NormBox], num_cols: f32, rtl: bool) {
    band.sort_by(|&a, &b| {
        let ca = column_bucket(&boxes[a], num_cols);
        let cb = column_bucket(&boxes[b], num_cols);
        let col_cmp = if rtl { cb.cmp(&ca) } else { ca.cmp(&cb) };
        col_cmp.then_with(|| boxes[a].top.total_cmp(&boxes[b].top))
    });
}

fn column_bucket(b: &NormBox, num_cols: f32) -> u8 {
    let cx = (b.left + b.right) * 0.5;
    ((cx * num_cols).floor().clamp(0.0, num_cols - 1.0)) as u8
}

fn cmp_row_then_x(a: &NormBox, b: &NormBox, rtl: bool) -> std::cmp::Ordering {
    let v_overlap = (a.bottom.min(b.bottom) - a.top.max(b.top)).max(0.0);
    let min_h = a.height().min(b.height()).max(1e-4);
    let same_row = (v_overlap / min_h) >= 0.45 || (a.top - b.top).abs() < 0.03;
    if same_row {
        if rtl {
            b.left.total_cmp(&a.left)
        } else {
            a.left.total_cmp(&b.left)
        }
    } else {
        a.top.total_cmp(&b.top)
    }
}

pub(crate) fn require_api_key<'a>(
    cfg: &'a DecisionsConfig,
    env_hint: &str,
) -> Result<&'a str, AppError> {
    match cfg.api_key.as_deref().map(str::trim) {
        Some(k) if !k.is_empty() => Ok(k),
        _ => Err(AppError::Config(format!(
            "missing decisions API key (set {env_hint} or UNSPINE_DECISIONS_API_KEY)"
        ))),
    }
}

pub(crate) fn truncate_utf8_chars(s: &str, max_chars: usize) -> String {
    s.chars().take(max_chars).collect()
}

pub(crate) fn truncate_utf8_tail_chars(s: &str, max_chars: usize) -> String {
    let count = s.chars().count();
    if count <= max_chars {
        s.to_string()
    } else {
        s.chars().skip(count - max_chars).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reading_order_sorts_single_column_top_to_bottom() {
        let mut boxes = vec![
            RawDetectedBox {
                bbox: NormBox::try_new(0.60, 0.80, 0.10, 0.40).expect("valid"),
                found: 0.9,
                confidence: 0.8,
            },
            RawDetectedBox {
                bbox: NormBox::try_new(0.10, 0.30, 0.50, 0.90).expect("valid"),
                found: 0.9,
                confidence: 0.8,
            },
        ];
        sort_boxes_reading_order(
            &mut boxes,
            ColumnLayout::Single,
            WritingDirection::LtrHorizontal,
        );
        assert!(boxes[0].bbox.top < boxes[1].bbox.top);
    }

    #[test]
    fn reading_order_respects_two_column_and_spanning_banner() {
        let boxes = vec![
            NormBox::try_new(0.30, 0.45, 0.52, 0.92).expect("valid"), // 0: right col top
            NormBox::try_new(0.05, 0.15, 0.08, 0.92).expect("valid"), // 1: spanning title
            NormBox::try_new(0.55, 0.70, 0.08, 0.45).expect("valid"), // 2: left col bottom
            NormBox::try_new(0.30, 0.45, 0.08, 0.45).expect("valid"), // 3: left col top
        ];
        let order = reading_order_indices(
            &boxes,
            ColumnLayout::TwoColumn,
            WritingDirection::LtrHorizontal,
        );
        assert_eq!(order, vec![1, 3, 2, 0]);
        let rtl_order = reading_order_indices(
            &boxes,
            ColumnLayout::TwoColumn,
            WritingDirection::VerticalRl,
        );
        assert_eq!(rtl_order, vec![1, 0, 3, 2]);
    }

    #[test]
    fn error_mapping_distinguishes_rate_limit_non_retryable_and_transient() {
        let mut headers = HeaderMap::new();
        headers.insert(reqwest::header::RETRY_AFTER, "7".parse().expect("hdr"));
        let e429 = map_http_status_error(
            reqwest::StatusCode::TOO_MANY_REQUESTS,
            &headers,
            r#"{"error":{"message":"slow down"}}"#,
        );
        assert!(matches!(
            e429,
            AppError::RateLimited {
                status: 429,
                retry_after_secs: Some(7),
                ..
            }
        ));

        let e422 = map_http_status_error(
            reqwest::StatusCode::UNPROCESSABLE_ENTITY,
            &HeaderMap::new(),
            r#"{"error":{"message":"bad box schema"}}"#,
        );
        assert!(matches!(e422, AppError::NonRetryable { status: 422, .. }));

        let e502 = map_http_status_error(
            reqwest::StatusCode::BAD_GATEWAY,
            &HeaderMap::new(),
            "upstream reset",
        );
        assert!(matches!(e502, AppError::Transient(_)));
    }
}
