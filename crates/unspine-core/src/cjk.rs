//! Pure deterministic CJK & multilingual text hygiene, line-joining, cross-page stitching,
//! and broken-CMap detection. Owned by `arch-cjk-edge`.

use serde::{Deserialize, Serialize};
use unicode_normalization::UnicodeNormalization;

use crate::types::{CmapVerdict, LangTag};

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct NormCtx {
    pub lang_hint: LangTag,
    pub preserve_ivs: bool,
    pub preserve_old_hangul: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct CjkNormStats {
    pub nfd_repaired: u32,
    pub compat_jamo_repaired: u32,
    pub kangxi_mapped: u32,
    pub ivs_preserved: u32,
    pub ligatures_expanded: u32,
    pub old_hangul_detected: u32,
    pub suspicious_pua: u32,
    pub fffd_count: u32,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum JoinDecision {
    NoSpace,
    Space,
    KeepHyphen,
    StripHyphen,
    AskDecisions,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum StitchScore {
    Join,
    Split,
    Uncertain(f32),
}

#[derive(Debug, Clone, Default)]
pub struct LineBoundary {
    pub text: String,
    pub fill_ratio: f32,
    pub has_indent: bool,
    pub is_heading_or_list: bool,
}

#[derive(Debug, Clone, Default)]
pub struct FontHealthHint {
    pub missing_tounicode: bool,
    pub tr3_ratio: f32,
    pub extractor_disagreement: f32,
}

/// Day-0 baseline implementation; `arch-cjk-edge` replaces with full 8-step normalizer.
pub fn normalize_span(raw: &str, _ctx: &NormCtx) -> (String, CjkNormStats) {
    let nfc: String = raw.nfc().collect();
    let stats = CjkNormStats {
        nfd_repaired: u32::from(nfc != raw),
        fffd_count: nfc.chars().filter(|&c| c == '\u{FFFD}').count() as u32,
        ..Default::default()
    };
    (nfc, stats)
}

pub fn join_lines(prev: &LineBoundary, next: &LineBoundary, lang: LangTag) -> JoinDecision {
    if prev.text.ends_with('\u{00AD}') {
        return JoinDecision::StripHyphen;
    }
    if prev.text.ends_with('-') {
        return JoinDecision::StripHyphen;
    }
    match lang {
        LangTag::Ja | LangTag::ZhHans | LangTag::ZhHant => JoinDecision::NoSpace,
        _ => {
            if prev.text.is_empty() || next.text.is_empty() {
                JoinDecision::NoSpace
            } else {
                JoinDecision::Space
            }
        }
    }
}

pub fn score_cross_page(tail: &LineBoundary, head: &LineBoundary) -> StitchScore {
    if head.is_heading_or_list || tail.is_heading_or_list {
        return StitchScore::Split;
    }
    let trimmed = tail.text.trim_end();
    if trimmed.ends_with(['-', ',', '、', '，']) {
        return StitchScore::Join;
    }
    if trimmed.ends_with(['.', '!', '?', '。', '！', '？']) && head.has_indent {
        return StitchScore::Split;
    }
    StitchScore::Uncertain(0.5)
}

pub fn detect_broken_cmap(
    stats: &CjkNormStats,
    health: &FontHealthHint,
    sample: &str,
    _lang: LangTag,
) -> CmapVerdict {
    if health.tr3_ratio > 0.5 {
        return CmapVerdict::InvisibleOcr;
    }
    let len = sample.chars().count().max(1) as f32;
    if health.missing_tounicode
        || (stats.fffd_count as f32 / len) > 0.005
        || (stats.suspicious_pua as f32 / len) > 0.02
        || health.extractor_disagreement > 0.15
    {
        return CmapVerdict::BrokenCMap;
    }
    if stats.nfd_repaired > 0 {
        return CmapVerdict::RecoverableNfd;
    }
    CmapVerdict::Clean
}

pub fn detect_dominant_lang(text: &str) -> LangTag {
    let mut ko = 0usize;
    let mut ja_kana = 0usize;
    let mut han = 0usize;
    let mut latin = 0usize;
    for ch in text.chars() {
        match ch as u32 {
            0xAC00..=0xD7A3 | 0x1100..=0x11FF | 0x3130..=0x318F => ko += 1,
            0x3040..=0x30FF | 0x31F0..=0x31FF => ja_kana += 1,
            0x4E00..=0x9FFF | 0x3400..=0x4DBF => han += 1,
            0x0041..=0x005A | 0x0061..=0x007A => latin += 1,
            _ => {}
        }
    }
    let total = (ko + ja_kana + han + latin).max(1);
    if ko * 4 >= total {
        LangTag::Ko
    } else if ja_kana > 0 && (ja_kana + han) * 4 >= total {
        LangTag::Ja
    } else if han * 4 >= total {
        LangTag::ZhHans
    } else {
        LangTag::En
    }
}
