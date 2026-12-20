use thiserror::Error;

use crate::types::CostEntry;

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
