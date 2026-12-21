use thiserror::Error;

use crate::types::CostEntry;

fn format_retry_after(retry_after_secs: &Option<u64>) -> String {
    match retry_after_secs {
        Some(secs) => format!(", retry after {secs}s"),
        None => String::new(),
    }
}

#[derive(Debug, Error)]
pub enum AppError {
    #[error("non-retryable provider error (HTTP {status}): {message}")]
    NonRetryable { status: u16, message: String },

    #[error("rate limited (HTTP {status}){}: {message}", format_retry_after(.retry_after_secs))]
    RateLimited {
        status: u16,
        retry_after_secs: Option<u64>,
        message: String,
    },

    #[error("transient network or upstream error: {0}")]
    Transient(String),

    #[error(
        "VLM token budget exhausted (reasoning={reasoning_tokens:?}, completion={completion_tokens})"
    )]
    TokenBudgetExhausted {
        reasoning_tokens: Option<u64>,
        completion_tokens: u64,
        billed_cost: Option<Box<CostEntry>>,
    },

    #[error("VLM output invalid ({kind}): {message}")]
    VlmInvalidOutput {
        kind: String,
        message: String,
        billed_cost: Option<Box<CostEntry>>,
    },

    #[error("slot accounting violation: missing={missing:?}, dangling={dangling:?}")]
    SlotViolation {
        missing: Vec<String>,
        dangling: Vec<String>,
    },

    #[error("cost budget cap exceeded: spent ${spent_usd:.4} > cap ${cap_usd:.4}")]
    BudgetCapHit { spent_usd: f64, cap_usd: f64 },

    #[error("stale page revision: expected {expected}, actual {actual}")]
    StaleRevision { expected: u64, actual: u64 },

    #[error("region {region_id} is human-locked and cannot be overwritten automatically")]
    HumanLocked { region_id: String },

    #[error("critical review item {review_id} cannot be auto-approved")]
    CriticalCannotAutoApprove { review_id: String },

    #[error("invalid or unsupported PDF: {0}")]
    InvalidPdf(String),

    #[error("invalid normalized bounding box: {0}")]
    InvalidBbox(String),

    #[error("EPUB build or validation error: {0}")]
    Epub(String),

    #[error("evaluation error: {0}")]
    Eval(String),

    #[error("configuration error: {0}")]
    Config(String),

    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("{0}")]
    Other(String),
}

impl AppError {
    const MODEL_OUTPUT_DEFECT_PREFIX: &'static str = "model_output_defect: ";

    /// Constructs a non-retryable VLM model-output defect error (repetition loop,
    /// malformed/truncated JSON on HTTP 200, or unparseable schema output).
    ///
    /// Wrapped as `AppError::Other` with a stable prefix so `with_retry` never
    /// amplifies bad model output with HTTP retries while `recovery.rs` transitions
    /// cleanly to the next recovery rung without touching HTTP handler error tables.
    pub fn model_output_defect(reason: impl Into<String>) -> Self {
        Self::Other(format!(
            "{}{}",
            Self::MODEL_OUTPUT_DEFECT_PREFIX,
            reason.into()
        ))
    }

    /// Returns `true` when this error represents a non-retryable VLM model-output defect
    /// (either structured `AppError::VlmInvalidOutput` carrying optional billed cost OR
    /// a tagged `model_output_defect` error from schema parsing).
    pub fn is_model_output_defect(&self) -> bool {
        match self {
            Self::VlmInvalidOutput { .. } => true,
            Self::Other(msg) => msg.starts_with(Self::MODEL_OUTPUT_DEFECT_PREFIX),
            _ => false,
        }
    }

    /// Returns any billed token usage attached to a failed post-200 VLM response.
    pub fn billed_cost(&self) -> Option<&CostEntry> {
        match self {
            Self::TokenBudgetExhausted { billed_cost, .. }
            | Self::VlmInvalidOutput { billed_cost, .. } => billed_cost.as_deref(),
            _ => None,
        }
    }

    /// Takes ownership of any billed token usage attached to a failed post-200 VLM response,
    /// guaranteeing each billed call is recorded at most once.
    pub fn take_billed_cost(&mut self) -> Option<CostEntry> {
        match self {
            Self::TokenBudgetExhausted { billed_cost, .. }
            | Self::VlmInvalidOutput { billed_cost, .. } => billed_cost.take().map(|b| *b),
            _ => None,
        }
    }
}

pub type Result<T> = std::result::Result<T, AppError>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn model_output_defect_helper_tags_error_cleanly() {
        let err = AppError::model_output_defect("repetition loop detected in VLM output");
        assert!(err.is_model_output_defect());
        assert!(err.to_string().contains("model_output_defect:"));
        assert!(err.to_string().contains("repetition loop"));

        let vlm_err = AppError::VlmInvalidOutput {
            kind: "repetition_loop".into(),
            message: "repetition loop detected in VLM output".into(),
            billed_cost: Some(Box::new(CostEntry {
                provider: "openai_compat_vlm".into(),
                model: "test".into(),
                stage: "vlm_primary".into(),
                calls: 1,
                input_tokens: 100,
                output_tokens: 50,
                reasoning_tokens: 0,
                cached_tokens: 0,
                estimated_usd: 0.001,
            })),
        };
        assert!(vlm_err.is_model_output_defect());
        assert!(vlm_err.billed_cost().is_some());

        assert!(!AppError::Transient("timeout".into()).is_model_output_defect());
        assert!(!AppError::Other("unrelated".into()).is_model_output_defect());
    }

    #[test]
    fn rate_limited_display_omits_debug_option() {
        let with_wait = AppError::RateLimited {
            status: 429,
            retry_after_secs: Some(15),
            message: "ip_concurrency_limit".into(),
        };
        assert_eq!(
            with_wait.to_string(),
            "rate limited (HTTP 429), retry after 15s: ip_concurrency_limit"
        );

        let without_wait = AppError::RateLimited {
            status: 429,
            retry_after_secs: None,
            message: "too_many_requests".into(),
        };
        assert_eq!(
            without_wait.to_string(),
            "rate limited (HTTP 429): too_many_requests"
        );
    }
}
