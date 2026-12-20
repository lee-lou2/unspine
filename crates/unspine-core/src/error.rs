use thiserror::Error;

#[derive(Debug, Error)]
pub enum AppError {
    #[error("non-retryable provider error (HTTP {status}): {message}")]
    NonRetryable { status: u16, message: String },

    #[error("rate limited (HTTP {status}), retry_after={retry_after_secs:?}s: {message}")]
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

    /// Returns `true` when this error represents a non-retryable VLM model-output defect.
    pub fn is_model_output_defect(&self) -> bool {
        matches!(
            self,
            Self::Other(msg) if msg.starts_with(Self::MODEL_OUTPUT_DEFECT_PREFIX)
        )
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
        assert!(!AppError::Transient("timeout".into()).is_model_output_defect());
        assert!(!AppError::Other("unrelated".into()).is_model_output_defect());
    }
}
