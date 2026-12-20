//! Canonical types, Book IR, configuration, events, and CJK contracts for `unspine`.

pub mod cjk;
mod cjk_tables;
pub mod config;
pub mod error;
pub mod event;
pub mod ir;
pub mod review;
pub mod types;

pub use config::{
    AppConfig, DEFAULT_ESCALATION_BUDGET_PCT, DecisionsConfig, DecisionsProviderKind, EpubConfig,
    HitlMode, PhotoCodec, PipelineOptions, Preset, ReaderProfile, SafeConfigView,
    SafeDecisionsConfigView, SafeLimitsView, SafeVisionConfigView, ServerConfig, USER_AGENT,
    VisionConfig, normalize_cascade_mode,
};
pub use error::AppError;
pub use event::{BatchSnapshot, JobEvent, JobEventKind, JobSnapshot, JobStatus};
pub use ir::{
    AnchorDiscrepancy, AssetEntry, Block, BookIr, BookMetadata, CalloutKind, Chapter, DarkModeHint,
    DroppedElement, FigurePlacement, Inline, NoteKind, OriginTier, PageDraft, RubySegment,
    TableCell, TableRenderMode, TableRow,
};
pub use review::{
    DegradedPage, EpubCheckStatus, PageVerifySummary, ReviewAction, ReviewActionKind, ReviewItem,
    ReviewKind, ReviewPhase, ReviewSeverity, ReviewStatus, TierCostBreakdown, VerifyCheck,
    VerifyReport,
};
pub use types::{
    AnchorTrust, BboxPrecision, BoxSource, CmapVerdict, ColumnLayout, CostEntry, CostLedger,
    CropAnomaly, DegradedReason, ImageObjectHint, LangTag, NormBox, PagePlan, PageRoute,
    PageSignals, PageTextHealth, PageTransform, PageVerifyState, PdfMetadata, PdfOutlineItem,
    RawTextSpan, RegionBox, RegionKind, SeamHint, SlotDisposition, SlotLedgerEntry, SpanTrust,
    SpreadHalf, VectorRegionHint, WritingDirection,
};
