//! Conversion rules (`ConversionRule`, `RuleSet`, `StyleOverrides`) with canonical
//! SHA-256 cache digesting, precedence merging, sanitization, and strict validation.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeSet, HashSet};
use std::hash::{Hash, Hasher};

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum RuleCategory {
    Table,
    Math,
    HeaderFooter,
    Terminology,
    Layout,
    Style,
    Other,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum StyleTextAlign {
    Start,
    Justify,
}

fn clamp_opt_f32(v: Option<f32>, min: f32, max: f32) -> Option<f32> {
    v.filter(|x| x.is_finite()).map(|x| x.clamp(min, max))
}

fn opt_f32_hundredths(v: Option<f32>) -> Option<i32> {
    v.filter(|x| x.is_finite())
        .map(|x| (x * 100.0).round() as i32)
}

/// Safe, typed allowlist of EPUB/preview typography overrides.
///
/// Hard invariants: no arbitrary CSS strings, no `color`/`background`, no `url()`,
/// no `@import`, and no `writing-mode`. Equality and hashing compare finite floats
/// rounded to integer hundredths so `RuleAction` can derive `PartialEq`, `Eq`, and `Hash`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct StyleOverrides {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub font_size_em: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line_height: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub margin_h_pct: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text_align: Option<StyleTextAlign>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub paragraph_spacing_em: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub heading_scale: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub table_compact: Option<bool>,
}

impl StyleOverrides {
    /// Return a copy with non-finite floats dropped and numeric fields clamped to safe bounds.
    pub fn sanitized(&self) -> Self {
        Self {
            font_size_em: clamp_opt_f32(self.font_size_em, 0.7, 2.0),
            line_height: clamp_opt_f32(self.line_height, 1.2, 2.5),
            margin_h_pct: clamp_opt_f32(self.margin_h_pct, 0.0, 15.0),
            text_align: self.text_align,
            paragraph_spacing_em: clamp_opt_f32(self.paragraph_spacing_em, 0.0, 2.0),
            heading_scale: clamp_opt_f32(self.heading_scale, 1.0, 1.8),
            table_compact: self.table_compact,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.font_size_em.is_none()
            && self.line_height.is_none()
            && self.margin_h_pct.is_none()
            && self.text_align.is_none()
            && self.paragraph_spacing_em.is_none()
            && self.heading_scale.is_none()
            && self.table_compact.is_none()
    }

    /// Overlay any `Some(_)` field from `other` (sanitized) onto `self`.
    pub fn merge_from(&mut self, other: &StyleOverrides) {
        let s = other.sanitized();
        if s.font_size_em.is_some() {
            self.font_size_em = s.font_size_em;
        }
        if s.line_height.is_some() {
            self.line_height = s.line_height;
        }
        if s.margin_h_pct.is_some() {
            self.margin_h_pct = s.margin_h_pct;
        }
        if s.text_align.is_some() {
            self.text_align = s.text_align;
        }
        if s.paragraph_spacing_em.is_some() {
            self.paragraph_spacing_em = s.paragraph_spacing_em;
        }
        if s.heading_scale.is_some() {
            self.heading_scale = s.heading_scale;
        }
        if s.table_compact.is_some() {
            self.table_compact = s.table_compact;
        }
    }
}

impl PartialEq for StyleOverrides {
    fn eq(&self, other: &Self) -> bool {
        opt_f32_hundredths(self.font_size_em) == opt_f32_hundredths(other.font_size_em)
            && opt_f32_hundredths(self.line_height) == opt_f32_hundredths(other.line_height)
            && opt_f32_hundredths(self.margin_h_pct) == opt_f32_hundredths(other.margin_h_pct)
            && self.text_align == other.text_align
            && opt_f32_hundredths(self.paragraph_spacing_em)
                == opt_f32_hundredths(other.paragraph_spacing_em)
            && opt_f32_hundredths(self.heading_scale) == opt_f32_hundredths(other.heading_scale)
            && self.table_compact == other.table_compact
    }
}

impl Eq for StyleOverrides {}

impl Hash for StyleOverrides {
    fn hash<H: Hasher>(&self, state: &mut H) {
        opt_f32_hundredths(self.font_size_em).hash(state);
        opt_f32_hundredths(self.line_height).hash(state);
        opt_f32_hundredths(self.margin_h_pct).hash(state);
        self.text_align.hash(state);
        opt_f32_hundredths(self.paragraph_spacing_em).hash(state);
        opt_f32_hundredths(self.heading_scale).hash(state);
        self.table_compact.hash(state);
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum RuleAction {
    TablesAsImages,
    MathAsImages,
    StripHeadersFooters,
    PreserveOriginalTerms {
        #[serde(default)]
        terms: Vec<String>,
    },
    StyleOverride {
        overrides: StyleOverrides,
    },
    CustomPrompt,
}

impl RuleAction {
    fn canonical_for_digest(&self) -> Self {
        match self {
            Self::PreserveOriginalTerms { terms } => {
                let mut sorted: Vec<String> = terms
                    .iter()
                    .map(|t| t.trim().to_string())
                    .filter(|t| !t.is_empty())
                    .collect();
                sorted.sort();
                sorted.dedup();
                Self::PreserveOriginalTerms { terms: sorted }
            }
            Self::StyleOverride { overrides } => Self::StyleOverride {
                overrides: overrides.sanitized(),
            },
            other => other.clone(),
        }
    }

    /// Dedup key used by `RuleSet::merge_precedence`. Returns `None` for `CustomPrompt`
    /// so distinct custom prompts are deduplicated only by normalized instruction text.
    fn dedup_key(&self) -> Option<String> {
        match self {
            Self::TablesAsImages => Some("tables_as_images".into()),
            Self::MathAsImages => Some("math_as_images".into()),
            Self::StripHeadersFooters => Some("strip_headers_footers".into()),
            Self::PreserveOriginalTerms { .. } => {
                let canon = self.canonical_for_digest();
                serde_json::to_string(&canon).ok()
            }
            Self::StyleOverride { .. } => {
                let canon = self.canonical_for_digest();
                serde_json::to_string(&canon).ok()
            }
            Self::CustomPrompt => None,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash, Default)]
#[serde(rename_all = "snake_case")]
pub enum RuleSource {
    #[default]
    User,
    ChatPromoted,
    Preset,
    Imported,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ConversionRule {
    pub id: String,
    pub title: String,
    pub instruction: String,
    pub category: RuleCategory,
    pub action: RuleAction,
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default)]
    pub source: RuleSource,
    #[serde(default)]
    pub created_at: String,
}

impl ConversionRule {
    /// Six curated Korean/bilingual starter presets.
    pub fn presets() -> Vec<Self> {
        vec![
            Self {
                id: "preset_tables_as_images".into(),
                title: "표는 이미지로 유지 / Tables as images".into(),
                instruction: "모든 표(table)의 원본 레이아웃을 보존하기 위해 표를 고해상도 이미지로 변환하고 접근성 대체 텍스트를 유지하세요.".into(),
                category: RuleCategory::Table,
                action: RuleAction::TablesAsImages,
                enabled: true,
                source: RuleSource::Preset,
                created_at: String::new(),
            },
            Self {
                id: "preset_math_as_images".into(),
                title: "수식은 이미지로 유지 / Math as images".into(),
                instruction: "복잡한 디스플레이 수식(equation)은 렌더링 깨짐 방지를 위해 원본 이미지로 삽입하고 LaTeX 대체 텍스트를 보존하세요.".into(),
                category: RuleCategory::Math,
                action: RuleAction::MathAsImages,
                enabled: true,
                source: RuleSource::Preset,
                created_at: String::new(),
            },
            Self {
                id: "preset_strip_hf".into(),
                title: "머리말·꼬리말 제거 / Strip headers & footers".into(),
                instruction: "페이지마다 반복되는 머리말, 꼬리말, 러닝 타이틀을 본문에서 더 적극적으로 제거하세요.".into(),
                category: RuleCategory::HeaderFooter,
                action: RuleAction::StripHeadersFooters,
                enabled: true,
                source: RuleSource::Preset,
                created_at: String::new(),
            },
            Self {
                id: "preset_keep_terms".into(),
                title: "원어·전문용어 보존 / Preserve original terms".into(),
                instruction: "고유명사, 브랜드명, 기술 용어는 임의로 번역하거나 표기를 바꾸지 말고 원문 표기 그대로 유지하세요.".into(),
                category: RuleCategory::Terminology,
                action: RuleAction::PreserveOriginalTerms { terms: Vec::new() },
                enabled: true,
                source: RuleSource::Preset,
                created_at: String::new(),
            },
            Self {
                id: "preset_footnotes_end".into(),
                title: "각주 위치 일관화 / Footnotes at chapter end".into(),
                instruction: "본문 흐름을 해치지 않도록 각주는 문단 끝에 번호 참조로 남기고 정의는 장 하단 각주 구역으로 깔끔하게 모으세요.".into(),
                category: RuleCategory::Layout,
                action: RuleAction::CustomPrompt,
                enabled: true,
                source: RuleSource::Preset,
                created_at: String::new(),
            },
            Self {
                id: "preset_relaxed_leading".into(),
                title: "여유로운 줄간격 / Relaxed line spacing".into(),
                instruction: "장시간 독서가 편하도록 줄간격과 문단 아래 간격을 넉넉하게 조정하세요.".into(),
                category: RuleCategory::Style,
                action: RuleAction::StyleOverride {
                    overrides: StyleOverrides {
                        line_height: Some(1.8),
                        paragraph_spacing_em: Some(1.0),
                        ..Default::default()
                    },
                },
                enabled: true,
                source: RuleSource::Preset,
                created_at: String::new(),
            },
        ]
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
#[serde(default, deny_unknown_fields)]
pub struct RuleSet {
    #[serde(default)]
    pub rules: Vec<ConversionRule>,
}

impl RuleSet {
    pub fn is_empty(&self) -> bool {
        self.rules.is_empty()
    }

    pub fn active_rules(&self) -> impl Iterator<Item = &ConversionRule> {
        self.rules.iter().filter(|r| r.enabled)
    }

    pub fn is_empty_effective(&self) -> bool {
        !self.rules.iter().any(|r| r.enabled)
    }

    pub fn has_tables_as_images(&self) -> bool {
        self.active_rules()
            .any(|r| matches!(r.action, RuleAction::TablesAsImages))
    }

    pub fn has_math_as_images(&self) -> bool {
        self.active_rules()
            .any(|r| matches!(r.action, RuleAction::MathAsImages))
    }

    pub fn has_strip_headers_footers(&self) -> bool {
        self.active_rules()
            .any(|r| matches!(r.action, RuleAction::StripHeadersFooters))
    }

    /// Trimmed, deduplicated, sorted list of terms across all enabled `PreserveOriginalTerms` rules.
    pub fn preserved_terms(&self) -> Vec<&str> {
        let mut set = BTreeSet::new();
        for rule in self.active_rules() {
            if let RuleAction::PreserveOriginalTerms { terms } = &rule.action {
                for term in terms {
                    let t = term.trim();
                    if !t.is_empty() {
                        set.insert(t);
                    }
                }
            }
        }
        set.into_iter().collect()
    }

    /// Merge all enabled `RuleAction::StyleOverride` rules in order. Returns `None` if empty.
    pub fn merged_style_overrides(&self) -> Option<StyleOverrides> {
        let mut merged = StyleOverrides::default();
        for rule in self.active_rules() {
            if let RuleAction::StyleOverride { overrides } = &rule.action {
                merged.merge_from(overrides);
            }
        }
        (!merged.is_empty()).then_some(merged)
    }

    /// Canonical SHA-256 hex digest of semantically active rules, or `None` when no rule is enabled.
    /// Excludes identity and cosmetic fields (`id`, `title`, `source`, `created_at`) and disabled
    /// rules so semantically identical rules share pipeline caches across uploads.
    pub fn cache_digest(&self) -> Option<String> {
        if self.is_empty_effective() {
            return None;
        }
        let mut items: Vec<(String, String)> = self
            .active_rules()
            .map(|r| {
                let canon_action = r.action.canonical_for_digest();
                let action_json = serde_json::to_string(&canon_action).unwrap_or_default();
                let norm_inst = normalize_instruction(&r.instruction);
                (action_json, norm_inst)
            })
            .collect();
        items.sort();

        let canonical_json = serde_json::to_vec(&items).unwrap_or_default();

        let mut hasher = Sha256::new();
        hasher.update(b"unspine_rules_v2\0");
        hasher.update(&canonical_json);
        Some(hex::encode(hasher.finalize()))
    }

    /// Merge `base` and `override_rules`, giving `override_rules` precedence and deduplicating
    /// by normalized instruction text or matching canonical action.
    pub fn merge_precedence(base: &RuleSet, override_rules: &RuleSet) -> RuleSet {
        let mut seen_instructions: HashSet<String> = HashSet::new();
        let mut seen_actions: HashSet<String> = HashSet::new();
        let mut seen_ids: HashSet<String> = HashSet::new();
        let mut chosen_rev: Vec<ConversionRule> = Vec::new();

        for rule in override_rules
            .rules
            .iter()
            .rev()
            .chain(base.rules.iter().rev())
        {
            let norm_inst = normalize_instruction(&rule.instruction);
            let action_key = rule.action.dedup_key();
            let dup_id = seen_ids.contains(&rule.id);
            let dup_inst = !norm_inst.is_empty() && seen_instructions.contains(&norm_inst);
            let dup_action = action_key
                .as_deref()
                .is_some_and(|k| seen_actions.contains(k));
            if dup_id || dup_inst || dup_action {
                continue;
            }
            seen_ids.insert(rule.id.clone());
            if !norm_inst.is_empty() {
                seen_instructions.insert(norm_inst);
            }
            if let Some(k) = action_key {
                seen_actions.insert(k);
            }
            chosen_rev.push(rule.clone());
        }
        chosen_rev.reverse();
        RuleSet { rules: chosen_rev }
    }
}

fn normalize_instruction(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut prev_space = false;
    for ch in s.chars() {
        if ch.is_control() || ch.is_whitespace() {
            if !prev_space && !out.is_empty() {
                out.push(' ');
                prev_space = true;
            }
        } else if ch.is_alphanumeric() {
            for lc in ch.to_lowercase() {
                out.push(lc);
            }
            prev_space = false;
        }
    }
    out.trim().to_string()
}

/// Strip control characters (converting `\t`/`\n`/`\r` to spaces), trim, and truncate
/// to at most `max_chars` Unicode scalar values.
pub fn sanitize_rule_text(s: &str, max_chars: usize) -> String {
    let mut cleaned = String::with_capacity(s.len());
    for ch in s.chars() {
        if matches!(ch, '\t' | '\n' | '\r') {
            cleaned.push(' ');
        } else if !ch.is_control() {
            cleaned.push(ch);
        }
    }
    let trimmed = cleaned.trim();
    if trimmed.chars().count() <= max_chars {
        trimmed.to_string()
    } else {
        trimmed
            .chars()
            .take(max_chars)
            .collect::<String>()
            .trim()
            .to_string()
    }
}

fn is_safe_rule_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 128
        && !id.contains("..")
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'))
}

/// Validate a slice of `ConversionRule` values against count, length, ID safety, and duplicate IDs.
pub fn validate_rules(
    rules: &[ConversionRule],
    max_rules: usize,
    max_chars: usize,
) -> Result<(), String> {
    if rules.len() > max_rules {
        return Err(format!(
            "too many rules ({} exceeds limit {max_rules})",
            rules.len()
        ));
    }
    let mut seen_ids = HashSet::with_capacity(rules.len());
    for rule in rules {
        if !is_safe_rule_id(&rule.id) {
            return Err(format!("invalid rule id '{}'", rule.id));
        }
        if !seen_ids.insert(rule.id.as_str()) {
            return Err(format!("duplicate rule id '{}'", rule.id));
        }
        let title_trimmed = rule.title.trim();
        if title_trimmed.is_empty() {
            return Err(format!("rule '{}' title must not be empty", rule.id));
        }
        if title_trimmed.chars().count() > max_chars {
            return Err(format!(
                "rule '{}' title exceeds {max_chars} characters",
                rule.id
            ));
        }
        if rule
            .title
            .chars()
            .any(|c| c.is_control() && !matches!(c, '\t' | '\n' | '\r'))
        {
            return Err(format!(
                "rule '{}' title contains control characters",
                rule.id
            ));
        }
        let inst_trimmed = rule.instruction.trim();
        if inst_trimmed.is_empty() {
            return Err(format!("rule '{}' instruction must not be empty", rule.id));
        }
        if inst_trimmed.chars().count() > max_chars {
            return Err(format!(
                "rule '{}' instruction exceeds {max_chars} characters",
                rule.id
            ));
        }
        if rule
            .instruction
            .chars()
            .any(|c| c.is_control() && !matches!(c, '\t' | '\n' | '\r'))
        {
            return Err(format!(
                "rule '{}' instruction contains control characters",
                rule.id
            ));
        }
        if let RuleAction::PreserveOriginalTerms { terms } = &rule.action {
            if terms.len() > 50 {
                return Err(format!(
                    "rule '{}' has too many preserved terms ({} > 50)",
                    rule.id,
                    terms.len()
                ));
            }
            for term in terms {
                if term.chars().count() > max_chars {
                    return Err(format!(
                        "rule '{}' contains a term exceeding {max_chars} characters",
                        rule.id
                    ));
                }
                if term.chars().any(char::is_control) {
                    return Err(format!(
                        "rule '{}' contains a term with control characters",
                        rule.id
                    ));
                }
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mk_rule(id: &str, title: &str, instruction: &str, action: RuleAction) -> ConversionRule {
        ConversionRule {
            id: id.into(),
            title: title.into(),
            instruction: instruction.into(),
            category: RuleCategory::Other,
            action,
            enabled: true,
            source: RuleSource::User,
            created_at: "2026-12-21T00:00:00Z".into(),
        }
    }

    #[test]
    fn style_overrides_sanitize_merge_and_hash_canonically() {
        let raw = StyleOverrides {
            font_size_em: Some(9.0),
            line_height: Some(0.5),
            margin_h_pct: Some(f32::NAN),
            text_align: Some(StyleTextAlign::Justify),
            paragraph_spacing_em: Some(-1.0),
            heading_scale: Some(2.5),
            table_compact: Some(true),
        };
        let s = raw.sanitized();
        assert_eq!(s.font_size_em, Some(2.0));
        assert_eq!(s.line_height, Some(1.2));
        assert_eq!(s.margin_h_pct, None);
        assert_eq!(s.text_align, Some(StyleTextAlign::Justify));
        assert_eq!(s.paragraph_spacing_em, Some(0.0));
        assert_eq!(s.heading_scale, Some(1.8));
        assert_eq!(s.table_compact, Some(true));

        let mut base = StyleOverrides {
            font_size_em: Some(1.1),
            line_height: Some(1.6),
            ..Default::default()
        };
        base.merge_from(&StyleOverrides {
            line_height: Some(1.904),
            table_compact: Some(false),
            ..Default::default()
        });
        assert_eq!(
            base,
            StyleOverrides {
                font_size_em: Some(1.101),
                line_height: Some(1.9),
                table_compact: Some(false),
                ..Default::default()
            }
        );

        let a = StyleOverrides {
            line_height: Some(1.801),
            ..Default::default()
        };
        let b = StyleOverrides {
            line_height: Some(1.804),
            ..Default::default()
        };
        assert_eq!(a, b);
    }

    #[test]
    fn style_overrides_rejects_unknown_fields() {
        let bad = r#"{"line_height": 1.6, "color": "red"}"#;
        assert!(serde_json::from_str::<StyleOverrides>(bad).is_err());
    }

    #[test]
    fn cache_digest_ignores_cosmetic_and_disabled_rules() {
        let empty = RuleSet::default();
        assert!(empty.cache_digest().is_none());

        let mut disabled = mk_rule(
            "r1",
            "Tables",
            "Keep tables as images",
            RuleAction::TablesAsImages,
        );
        disabled.enabled = false;
        assert!(
            RuleSet {
                rules: vec![disabled.clone()]
            }
            .cache_digest()
            .is_none()
        );

        let rs1 = RuleSet {
            rules: vec![
                mk_rule("r1", "Title A", "Inst 1", RuleAction::TablesAsImages),
                mk_rule("r2", "Title B", "Inst 2", RuleAction::MathAsImages),
                disabled,
            ],
        };
        let rs2 = RuleSet {
            rules: vec![
                ConversionRule {
                    id: "r2".into(),
                    title: "Renamed B".into(),
                    instruction: "Inst 2".into(),
                    category: RuleCategory::Math,
                    action: RuleAction::MathAsImages,
                    enabled: true,
                    source: RuleSource::Imported,
                    created_at: "2027-01-01T00:00:00Z".into(),
                },
                ConversionRule {
                    id: "r1".into(),
                    title: "Renamed A".into(),
                    instruction: "Inst 1".into(),
                    category: RuleCategory::Table,
                    action: RuleAction::TablesAsImages,
                    enabled: true,
                    source: RuleSource::ChatPromoted,
                    created_at: "2027-02-02T00:00:00Z".into(),
                },
            ],
        };
        assert_eq!(rs1.cache_digest(), rs2.cache_digest());

        let mut rs3 = rs2.clone();
        rs3.rules[0].instruction = "Inst 2 modified".into();
        assert_ne!(rs1.cache_digest(), rs3.cache_digest());
    }

    #[test]
    fn cache_digest_ignores_random_rule_ids_and_normalizes_instruction() {
        let upload_a = RuleSet {
            rules: vec![
                mk_rule(
                    "doc_9f8e7d6c5b4a",
                    "Tables",
                    "Keep tables as images!",
                    RuleAction::TablesAsImages,
                ),
                mk_rule(
                    "doc_111111111111",
                    "Terms",
                    "Preserve brand names",
                    RuleAction::PreserveOriginalTerms {
                        terms: vec!["Zeta".into(), "Alpha".into()],
                    },
                ),
            ],
        };
        let upload_b = RuleSet {
            rules: vec![
                mk_rule(
                    "doc_aaaaaaaaaaaa",
                    "Different Title",
                    "  keep   tables as images  ",
                    RuleAction::TablesAsImages,
                ),
                mk_rule(
                    "doc_bbbbbbbbbbbb",
                    "Other Title",
                    "preserve brand names",
                    RuleAction::PreserveOriginalTerms {
                        terms: vec![" Alpha ".into(), "Zeta".into()],
                    },
                ),
            ],
        };
        assert_eq!(upload_a.cache_digest(), upload_b.cache_digest());
    }

    #[test]
    fn merge_precedence_and_helpers_work() {
        let base = RuleSet {
            rules: vec![
                mk_rule("base_tbl", "T", "Tables as img", RuleAction::TablesAsImages),
                mk_rule(
                    "base_c1",
                    "C1",
                    "Keep footnotes neat",
                    RuleAction::CustomPrompt,
                ),
                mk_rule(
                    "base_terms",
                    "Terms",
                    "Keep terms",
                    RuleAction::PreserveOriginalTerms {
                        terms: vec![" Zeta ".into(), "Alpha".into()],
                    },
                ),
                mk_rule(
                    "base_style",
                    "Style",
                    "Relaxed",
                    RuleAction::StyleOverride {
                        overrides: StyleOverrides {
                            line_height: Some(1.9),
                            ..Default::default()
                        },
                    },
                ),
            ],
        };
        let over = RuleSet {
            rules: vec![
                mk_rule(
                    "ov_tbl",
                    "T2",
                    "Always keep tables as images",
                    RuleAction::TablesAsImages,
                ),
                mk_rule(
                    "ov_c2",
                    "C2",
                    "Keep footnotes neat!",
                    RuleAction::CustomPrompt,
                ),
                mk_rule(
                    "ov_c3",
                    "C3",
                    "Prefer concise headings",
                    RuleAction::CustomPrompt,
                ),
                mk_rule(
                    "ov_terms",
                    "Terms2",
                    "Keep terms 2",
                    RuleAction::PreserveOriginalTerms {
                        terms: vec!["Beta".into(), "Alpha".into()],
                    },
                ),
            ],
        };
        let merged = RuleSet::merge_precedence(&base, &over);
        assert!(merged.has_tables_as_images());
        assert!(!merged.has_math_as_images());
        assert!(!merged.has_strip_headers_footers());
        assert!(merged.rules.iter().any(|r| r.id == "ov_tbl"));
        assert!(!merged.rules.iter().any(|r| r.id == "base_tbl"));
        assert!(merged.rules.iter().any(|r| r.id == "ov_c2"));
        assert!(!merged.rules.iter().any(|r| r.id == "base_c1"));
        assert!(merged.rules.iter().any(|r| r.id == "ov_c3"));
        assert_eq!(merged.preserved_terms(), vec!["Alpha", "Beta", "Zeta"]);
        assert_eq!(
            merged.merged_style_overrides().and_then(|o| o.line_height),
            Some(1.9)
        );
    }

    #[test]
    fn presets_are_valid_and_unique() {
        let presets = ConversionRule::presets();
        assert_eq!(presets.len(), 6);
        assert!(validate_rules(&presets, 20, 300).is_ok());
        assert_eq!(presets[0].id, "preset_tables_as_images");
        assert_eq!(presets[1].id, "preset_math_as_images");
        assert_eq!(presets[2].id, "preset_strip_hf");
        assert_eq!(presets[3].id, "preset_keep_terms");
        assert_eq!(presets[4].id, "preset_footnotes_end");
        assert_eq!(presets[5].id, "preset_relaxed_leading");
    }

    #[test]
    fn sanitize_and_validate_rules_enforce_limits() {
        assert_eq!(sanitize_rule_text("  a\u{0000}b\nc\td  ", 6), "ab c d");
        assert_eq!(sanitize_rule_text("  a\u{0000}b\nc\td  ", 4), "ab c");
        let valid = mk_rule(
            "rule_1",
            "Title",
            "Valid instruction",
            RuleAction::CustomPrompt,
        );
        assert!(validate_rules(std::slice::from_ref(&valid), 20, 300).is_ok());
        assert!(validate_rules(&[valid.clone(), valid.clone()], 20, 300).is_err());

        let bad_id = mk_rule("../etc", "Title", "Inst", RuleAction::CustomPrompt);
        assert!(validate_rules(&[bad_id], 20, 300).is_err());

        let too_long = mk_rule(
            "r_long",
            "Title",
            &"가".repeat(301),
            RuleAction::CustomPrompt,
        );
        assert!(validate_rules(&[too_long], 20, 300).is_err());

        let ctrl = mk_rule(
            "r_ctrl",
            "Title",
            "bad\u{0007}text",
            RuleAction::CustomPrompt,
        );
        assert!(validate_rules(&[ctrl], 20, 300).is_err());
    }
}
