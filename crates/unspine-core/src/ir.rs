use serde::{Deserialize, Serialize};

use crate::rules::StyleOverrides;
use crate::types::{
    AnchorTrust, DegradedReason, LangTag, NormBox, PageRoute, PageVerifyState, SlotLedgerEntry,
    WritingDirection,
};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum OriginTier {
    #[default]
    NativeFast,
    VlmPrimary,
    VlmRepaired,
    HumanEdited,
    RasterFallback,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum DarkModeHint {
    #[default]
    NaturalPhoto,
    AddLightPlate,
    LineArtInvert,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum FigurePlacement {
    #[default]
    Block,
    FullWidth,
    InlineIcon,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum TableRenderMode {
    #[default]
    NativeHtml,
    CompactHtml,
    ImageWithAccessibleFallback,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum CalloutKind {
    Note,
    Tip,
    Warning,
    Sidebar,
    PullQuote,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum NoteKind {
    Footnote,
    Endnote,
    Marginalia,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct RubySegment {
    pub base: String,
    pub rt: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Inline {
    Text {
        text: String,
    },
    Strong {
        children: Vec<Inline>,
    },
    Emphasis {
        children: Vec<Inline>,
    },
    Underline {
        children: Vec<Inline>,
    },
    Strike {
        children: Vec<Inline>,
    },
    Code {
        text: String,
    },
    Sup {
        children: Vec<Inline>,
    },
    Sub {
        children: Vec<Inline>,
    },
    SmallCaps {
        children: Vec<Inline>,
    },
    Ruby {
        segments: Vec<RubySegment>,
        emit_rp: bool,
    },
    Tcy {
        text: String,
    },
    EmDot {
        text: String,
    },
    Bidi {
        rtl: bool,
        children: Vec<Inline>,
    },
    Lang {
        lang: String,
        children: Vec<Inline>,
    },
    NoteRef {
        note_id: String,
        label: String,
        target_href: Option<String>,
    },
    Link {
        text: String,
        href: String,
    },
    InlineFigure {
        asset_id: String,
        alt: String,
    },
    InlineMath {
        latex: String,
        fallback_asset_id: Option<String>,
    },
    PageBreak {
        id: String,
        original_page: u32,
        label: String,
    },
}

impl Inline {
    pub fn plain_text(&self) -> String {
        match self {
            Self::Text { text }
            | Self::Code { text }
            | Self::Tcy { text }
            | Self::EmDot { text } => text.clone(),
            Self::Strong { children }
            | Self::Emphasis { children }
            | Self::Underline { children }
            | Self::Strike { children }
            | Self::Sup { children }
            | Self::Sub { children }
            | Self::SmallCaps { children }
            | Self::Bidi { children, .. }
            | Self::Lang { children, .. } => children.iter().map(Self::plain_text).collect(),
            Self::Ruby { segments, .. } => segments.iter().map(|s| s.base.as_str()).collect(),
            Self::NoteRef { label, .. } => label.clone(),
            Self::Link { text, .. } => text.clone(),
            Self::InlineFigure { alt, .. } => alt.clone(),
            Self::InlineMath { latex, .. } => latex.clone(),
            Self::PageBreak { .. } => String::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct TableCell {
    pub content: Vec<Inline>,
    #[serde(default = "default_one")]
    pub colspan: u16,
    #[serde(default = "default_one")]
    pub rowspan: u16,
    #[serde(default)]
    pub is_header: bool,
}

fn default_one() -> u16 {
    1
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct TableRow {
    pub cells: Vec<TableCell>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Block {
    Heading {
        id: String,
        level: u8,
        content: Vec<Inline>,
        source_page: u32,
        #[serde(default)]
        origin: OriginTier,
    },
    Paragraph {
        id: String,
        content: Vec<Inline>,
        source_page: u32,
        #[serde(default)]
        origin: OriginTier,
        #[serde(default)]
        human_locked: bool,
    },
    List {
        id: String,
        ordered: bool,
        items: Vec<Vec<Inline>>,
        source_page: u32,
        #[serde(default)]
        origin: OriginTier,
    },
    Blockquote {
        id: String,
        blocks: Vec<Block>,
        source_page: u32,
    },
    CodeBlock {
        id: String,
        language: Option<String>,
        code: String,
        source_page: u32,
    },
    Table {
        id: String,
        caption: Option<Vec<Inline>>,
        headers: Vec<TableRow>,
        rows: Vec<TableRow>,
        render_mode: TableRenderMode,
        fallback_asset_id: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        original_bbox: Option<NormBox>,
        source_page: u32,
    },
    Figure {
        id: String,
        slot_id: String,
        asset_id: String,
        alt: String,
        caption: Option<Vec<Inline>>,
        placement: FigurePlacement,
        original_bbox: Option<NormBox>,
        source_page: u32,
    },
    Equation {
        id: String,
        latex: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        label: Option<String>,
        fallback_asset_id: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        original_bbox: Option<NormBox>,
        source_page: u32,
    },
    Callout {
        id: String,
        callout_kind: CalloutKind,
        title: Option<String>,
        blocks: Vec<Block>,
        source_page: u32,
    },
    FootnoteDef {
        id: String,
        note_id: String,
        label: String,
        note_kind: NoteKind,
        content: Vec<Inline>,
        source_page: u32,
    },
    ThematicBreak {
        id: String,
        source_page: u32,
    },
    PageBreak {
        id: String,
        original_page: u32,
        label: String,
    },
}

impl Block {
    pub fn id(&self) -> &str {
        match self {
            Self::Heading { id, .. }
            | Self::Paragraph { id, .. }
            | Self::List { id, .. }
            | Self::Blockquote { id, .. }
            | Self::CodeBlock { id, .. }
            | Self::Table { id, .. }
            | Self::Figure { id, .. }
            | Self::Equation { id, .. }
            | Self::Callout { id, .. }
            | Self::FootnoteDef { id, .. }
            | Self::ThematicBreak { id, .. }
            | Self::PageBreak { id, .. } => id,
        }
    }

    pub fn source_page(&self) -> u32 {
        match self {
            Self::Heading { source_page, .. }
            | Self::Paragraph { source_page, .. }
            | Self::List { source_page, .. }
            | Self::Blockquote { source_page, .. }
            | Self::CodeBlock { source_page, .. }
            | Self::Table { source_page, .. }
            | Self::Figure { source_page, .. }
            | Self::Equation { source_page, .. }
            | Self::Callout { source_page, .. }
            | Self::FootnoteDef { source_page, .. }
            | Self::ThematicBreak { source_page, .. } => *source_page,
            Self::PageBreak { original_page, .. } => *original_page,
        }
    }

    pub fn plain_text(&self) -> String {
        match self {
            Self::Heading { content, .. }
            | Self::Paragraph { content, .. }
            | Self::FootnoteDef { content, .. } => content.iter().map(Inline::plain_text).collect(),
            Self::List { items, .. } => items
                .iter()
                .map(|it| it.iter().map(Inline::plain_text).collect::<String>())
                .collect::<Vec<_>>()
                .join("\n"),
            Self::Blockquote { blocks, .. } => blocks
                .iter()
                .map(Self::plain_text)
                .collect::<Vec<_>>()
                .join("\n"),
            Self::Callout { title, blocks, .. } => {
                let mut parts: Vec<String> = Vec::new();
                if let Some(t) = title.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
                    parts.push(t.to_string());
                }
                for b in blocks {
                    let txt = b.plain_text();
                    if !txt.is_empty() {
                        parts.push(txt);
                    }
                }
                parts.join("\n")
            }
            Self::CodeBlock { code, .. } => code.clone(),
            Self::Table { headers, rows, .. } => headers
                .iter()
                .chain(rows.iter())
                .map(|r| {
                    r.cells
                        .iter()
                        .map(|c| c.content.iter().map(Inline::plain_text).collect::<String>())
                        .collect::<Vec<_>>()
                        .join(" | ")
                })
                .collect::<Vec<_>>()
                .join("\n"),
            Self::Figure { caption, alt, .. } => caption
                .as_ref()
                .map(|c| c.iter().map(Inline::plain_text).collect())
                .unwrap_or_else(|| alt.clone()),
            Self::Equation { latex, .. } => latex.clone(),
            Self::ThematicBreak { .. } | Self::PageBreak { .. } => String::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AssetEntry {
    pub id: String,
    pub filename: String,
    pub media_type: String,
    pub width_px: u32,
    pub height_px: u32,
    pub sha256: String,
    pub dark_mode_hint: DarkModeHint,
    pub source_page: u32,
    pub original_bbox: Option<NormBox>,
    /// Relative or filesystem path where asset bytes are stored.
    pub storage_path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DroppedElement {
    pub kind: String,
    pub text_preview: String,
    pub reason: String,
    pub bbox: Option<NormBox>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnchorDiscrepancy {
    pub native_excerpt: String,
    pub visual_excerpt: String,
    pub note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PageDraft {
    pub page_num: u32,
    pub revision: u64,
    pub route: PageRoute,
    pub anchor_trust: AnchorTrust,
    pub verify_state: PageVerifyState,
    pub human_locked: bool,
    pub writing_direction: WritingDirection,
    pub printed_folio: Option<String>,
    pub is_chapter_break: bool,
    pub continues_prev_page: bool,
    pub continues_next_page: bool,
    pub blocks: Vec<Block>,
    pub slot_accounting: Vec<SlotLedgerEntry>,
    pub dropped_elements: Vec<DroppedElement>,
    pub anchor_discrepancies: Vec<AnchorDiscrepancy>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub uncertainty_flags: Vec<String>,
    pub degraded: Option<DegradedReason>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Chapter {
    pub id: String,
    pub title: String,
    pub language: Option<String>,
    pub writing_direction: Option<WritingDirection>,
    pub start_page: u32,
    pub end_page: u32,
    pub blocks: Vec<Block>,
    pub footnotes: Vec<Block>,
    /// When `true` (opt-in `--titlepage-landmark`), this chapter is emitted as an EPUB 3.3
    /// frontmatter titlepage spine item linked from `<nav epub:type="landmarks">` and omitted
    /// from `<nav epub:type="toc">`.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub is_titlepage: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BookMetadata {
    pub identifier: String,
    pub title: String,
    pub subtitle: Option<String>,
    pub authors: Vec<String>,
    pub language: LangTag,
    pub writing_direction: WritingDirection,
    pub cover_asset_id: Option<String>,
    pub source_filename: String,
    pub source_pages: u32,
    pub modified_utc: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BookIr {
    pub schema_version: u8,
    pub metadata: BookMetadata,
    pub chapters: Vec<Chapter>,
    pub assets: Vec<AssetEntry>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub style_overrides: Option<StyleOverrides>,
}

impl BookIr {
    pub fn find_asset(&self, asset_id: &str) -> Option<&AssetEntry> {
        self.assets.iter().find(|a| a.id == asset_id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn callout_plain_text_includes_title_and_body() {
        let with_title = Block::Callout {
            id: "c1".into(),
            callout_kind: CalloutKind::Note,
            title: Some("핵심요약".into()),
            blocks: vec![Block::Paragraph {
                id: "p1".into(),
                content: vec![Inline::Text {
                    text: "① 해외 유입 감염병 감시 강화".into(),
                }],
                source_page: 2,
                origin: OriginTier::VlmPrimary,
                human_locked: false,
            }],
            source_page: 2,
        };
        assert_eq!(
            with_title.plain_text(),
            "핵심요약\n① 해외 유입 감염병 감시 강화"
        );

        let without_title = Block::Callout {
            id: "c2".into(),
            callout_kind: CalloutKind::Note,
            title: None,
            blocks: vec![Block::Paragraph {
                id: "p2".into(),
                content: vec![Inline::Text {
                    text: "Body only".into(),
                }],
                source_page: 2,
                origin: OriginTier::VlmPrimary,
                human_locked: false,
            }],
            source_page: 2,
        };
        assert_eq!(without_title.plain_text(), "Body only");

        let title_only = Block::Callout {
            id: "c3".into(),
            callout_kind: CalloutKind::Tip,
            title: Some("  핵심요약  ".into()),
            blocks: Vec::new(),
            source_page: 2,
        };
        assert_eq!(title_only.plain_text(), "핵심요약");
    }
}
