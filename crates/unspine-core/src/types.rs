use serde::{Deserialize, Serialize};

use crate::error::AppError;

/// Canonical normalized bounding box in upright post-`/Rotate`, post-`/CropBox` page image space.
/// Origin is top-left `[0.0, 1.0]`. Field order matches Decisions APIs verbatim.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub struct NormBox {
    pub top: f32,
    pub bottom: f32,
    pub left: f32,
    pub right: f32,
}

impl NormBox {
    pub fn try_new(top: f32, bottom: f32, left: f32, right: f32) -> Result<Self, AppError> {
        if ![top, bottom, left, right].iter().all(|v| v.is_finite()) {
            return Err(AppError::InvalidBbox("non-finite coordinates".into()));
        }
        let top = top.clamp(0.0, 1.0);
        let bottom = bottom.clamp(0.0, 1.0);
        let left = left.clamp(0.0, 1.0);
        let right = right.clamp(0.0, 1.0);
        if top >= bottom || left >= right {
            return Err(AppError::InvalidBbox(format!(
                "degenerate box top={top} bottom={bottom} left={left} right={right}"
            )));
        }
        Ok(Self {
            top,
            bottom,
            left,
            right,
        })
    }

    pub fn width(&self) -> f32 {
        (self.right - self.left).max(0.0)
    }

    pub fn height(&self) -> f32 {
        (self.bottom - self.top).max(0.0)
    }

    pub fn area(&self) -> f32 {
        self.width() * self.height()
    }

    pub fn iou(&self, other: &Self) -> f32 {
        let il = self.left.max(other.left);
        let ir = self.right.min(other.right);
        let it = self.top.max(other.top);
        let ib = self.bottom.min(other.bottom);
        let inter = (ir - il).max(0.0) * (ib - it).max(0.0);
        let union = self.area() + other.area() - inter;
        if union <= 0.0 { 0.0 } else { inter / union }
    }

    pub fn union(&self, other: &Self) -> Self {
        Self {
            top: self.top.min(other.top),
            bottom: self.bottom.max(other.bottom),
            left: self.left.min(other.left),
            right: self.right.max(other.right),
        }
    }

    pub fn to_pixel_rect(&self, img_w: u32, img_h: u32) -> (u32, u32, u32, u32) {
        let x = (self.left * img_w as f32).floor().max(0.0) as u32;
        let y = (self.top * img_h as f32).floor().max(0.0) as u32;
        let x2 = (self.right * img_w as f32).ceil().min(img_w as f32) as u32;
        let y2 = (self.bottom * img_h as f32).ceil().min(img_h as f32) as u32;
        let w = x2.saturating_sub(x).max(1);
        let h = y2.saturating_sub(y).max(1);
        (
            x.min(img_w.saturating_sub(1)),
            y.min(img_h.saturating_sub(1)),
            w,
            h,
        )
    }
}

impl From<[f32; 4]> for NormBox {
    fn from(v: [f32; 4]) -> Self {
        Self {
            top: v[0].clamp(0.0, 1.0),
            bottom: v[1].clamp(0.0, 1.0),
            left: v[2].clamp(0.0, 1.0),
            right: v[3].clamp(0.0, 1.0),
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum RegionKind {
    Text,
    Heading,
    Figure,
    Chart,
    Diagram,
    Table,
    Formula,
    Callout,
    Caption,
    Footnote,
    Header,
    Footer,
    Watermark,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum BoxSource {
    LiquidBox,
    NativeObject,
    NativeVector,
    VlmFallback,
    UserOverride,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum BboxPrecision {
    Exact,
    Snapped,
    Coarse,
    Unavailable,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum CropAnomaly {
    ExpansionClamped,
    LargeExpansion,
    AtLeastTruncated,
    LowDpi,
    BlankRisk,
    BleedRisk,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RegionBox {
    pub id: String,
    pub kind: RegionKind,
    pub raw_bbox: Option<NormBox>,
    pub snapped_bbox: NormBox,
    pub caption_bbox: Option<NormBox>,
    pub precision: BboxPrecision,
    pub reading_order: u16,
    pub confidence: f32,
    pub source: BoxSource,
    pub anomalies: Vec<CropAnomaly>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SpanTrust {
    Clean,
    RecoverableNfd,
    NeedsKangxiMap,
    LegacyOcrTr3,
    TaintedCMap,
    Occluded,
    Disagreement,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum CmapVerdict {
    Clean,
    RecoverableNfd,
    PartialTaint,
    BrokenCMap,
    InvisibleOcr,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum WritingDirection {
    #[default]
    LtrHorizontal,
    RtlHorizontal,
    VerticalRl,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum ColumnLayout {
    #[default]
    Single,
    TwoColumn,
    MultiColumn,
    Mixed,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum PageRoute {
    NativeFastPath,
    NativePlusVlmRegion,
    VlmAnchored,
    VlmImageOnly,
    FixedLayoutRaster,
    SkipBlank,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum AnchorTrust {
    High,
    Partial,
    None,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum LangTag {
    Ko,
    #[default]
    En,
    Ja,
    #[serde(alias = "zh-Hans", alias = "zh-hans", alias = "zh")]
    ZhHans,
    #[serde(alias = "zh-Hant", alias = "zh-hant")]
    ZhHant,
    #[serde(alias = "ar")]
    Ar,
    Mixed,
}

impl LangTag {
    pub fn as_bcp47(self) -> &'static str {
        match self {
            Self::Ko => "ko",
            Self::En => "en",
            Self::Ja => "ja",
            Self::ZhHans => "zh-Hans",
            Self::ZhHant => "zh-Hant",
            Self::Ar => "ar",
            Self::Mixed => "en",
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SpreadHalf {
    Left,
    Right,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PageTransform {
    pub page_index: u32,
    pub source_pdf_page: u32,
    pub spread_half: Option<SpreadHalf>,
    pub width_pt: f32,
    pub height_pt: f32,
    pub rotation_deg: u16,
    pub deskew_deg: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RawTextSpan {
    pub text: String,
    pub bbox: NormBox,
    pub font_name: String,
    pub size_pt: f32,
    pub weight_est: u16,
    pub is_italic: bool,
    pub is_mono: bool,
    pub angle_deg: f32,
    pub tr_mode: u8,
    pub fill_alpha: f32,
    pub is_occluded: bool,
    pub trust: SpanTrust,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImageObjectHint {
    pub id: String,
    pub bbox: NormBox,
    pub pixel_width: u32,
    pub pixel_height: u32,
    pub has_alpha: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VectorRegionHint {
    pub id: String,
    pub bbox: NormBox,
    pub op_count: u32,
    pub looks_like_table_grid: bool,
    pub looks_like_callout: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct PageTextHealth {
    pub verdict: Option<CmapVerdict>,
    pub char_count: usize,
    pub fffd_ratio: f32,
    pub pua_ratio: f32,
    pub cid_unmapped_ratio: f32,
    pub kangxi_ratio: f32,
    pub tr3_invisible_ratio: f32,
    pub nfd_repaired_count: u32,
    pub old_hangul_detected: bool,
    pub tainted_span_ratio: f32,
    pub ks_x_1001_ratio: Option<f32>,
    /// True when any `/Subtype /Type3` font is present on the page (untrusted for digital fusion).
    #[serde(default)]
    pub has_type3_font: bool,
    /// Fraction of page characters drawn using `/Subtype /Type3` fonts.
    #[serde(default)]
    pub type3_char_ratio: f32,
    /// True when any individual font (or isolated script family) fails CMap integrity checks.
    #[serde(default)]
    pub has_tainted_font: bool,
    /// True when text is hidden/occluded (image XObject over text, degenerate clip, white-on-white,
    /// zero alpha, or opaque redaction rect).
    #[serde(default)]
    pub has_occluded_text: bool,
    /// True when a `+1`/`-1` or Caesar-shifted CMap is detected in Latin, Hangul, or Han text.
    #[serde(default)]
    pub has_shifted_cmap: bool,
    /// True when `pdftotext -bbox-layout` fell back to plain text without real span bboxes.
    #[serde(default)]
    pub used_plain_fallback: bool,
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PageSignals {
    pub page_num: u32,
    pub transform: PageTransform,
    pub spans: Vec<RawTextSpan>,
    pub sanitized_text: String,
    pub text_health: PageTextHealth,
    pub images: Vec<ImageObjectHint>,
    pub vectors: Vec<VectorRegionHint>,
    pub image_coverage_pct: f32,
    pub detected_lang: LangTag,
    pub writing_direction: WritingDirection,
    pub likely_two_column: bool,
    pub is_blank: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PdfOutlineItem {
    pub title: String,
    pub level: u8,
    pub page_num: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct PdfMetadata {
    pub title: Option<String>,
    pub author: Option<String>,
    pub subject: Option<String>,
    pub language: Option<String>,
    pub page_count: u32,
    pub outline: Vec<PdfOutlineItem>,
    pub has_embedded_fonts: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SeamHint {
    pub continues_prev: bool,
    pub hyphen_join: bool,
    pub join_insert_space: bool,
    pub split_table: bool,
    pub footnote_continues: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PagePlan {
    pub page_num: u32,
    pub route: PageRoute,
    pub anchor_trust: AnchorTrust,
    pub writing_direction: WritingDirection,
    pub column_layout: ColumnLayout,
    pub is_chapter_break: bool,
    pub chapter_title_hint: Option<String>,
    pub printed_folio: Option<String>,
    pub has_figures: bool,
    pub has_tables: bool,
    pub has_math: bool,
    pub has_footnotes: bool,
    pub needs_human_review: bool,
    pub review_reason: Option<String>,
    pub confidence: f32,
    pub regions: Vec<RegionBox>,
    pub seam_hint: SeamHint,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct CostEntry {
    pub provider: String,
    pub model: String,
    pub stage: String,
    pub calls: u32,
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub reasoning_tokens: u64,
    pub cached_tokens: u64,
    pub estimated_usd: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct CostLedger {
    pub entries: Vec<CostEntry>,
    pub total_input_tokens: u64,
    pub total_output_tokens: u64,
    pub total_reasoning_tokens: u64,
    pub total_cached_tokens: u64,
    pub total_usd: f64,
}

impl CostLedger {
    pub fn record(&mut self, entry: CostEntry) {
        self.total_input_tokens += entry.input_tokens;
        self.total_output_tokens += entry.output_tokens;
        self.total_reasoning_tokens += entry.reasoning_tokens;
        self.total_cached_tokens += entry.cached_tokens;
        self.total_usd += entry.estimated_usd;
        self.entries.push(entry);
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SlotDisposition {
    Placed,
    PlacedInline,
    RenderedAsTable,
    MergedInto(String),
    Discarded(String),
    RasterFallback,
    PendingHitl(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SlotLedgerEntry {
    pub slot_id: String,
    pub region_id: String,
    pub disposition: SlotDisposition,
    pub verified_by: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum DegradedReason {
    VlmLengthExhausted,
    VlmRepetitionLoop,
    RasterFallback,
    BoxFallbackMissing,
    ProviderUnavailable,
    BudgetCapFallback,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum PageVerifyState {
    Provisional,
    Verified,
    Repaired,
    Reviewed,
    Degraded,
    FallbackRaster,
    PendingReview,
}
