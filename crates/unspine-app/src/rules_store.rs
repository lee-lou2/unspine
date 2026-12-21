//! Dual-mode conversion rules store (atomic disk JSON locally, bounded in-memory per-session in public mode).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use chrono::Utc;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use unspine_core::{
    AppError, ConversionRule, RuleAction, RuleCategory, RuleSet, RuleSource, StyleOverrides,
    StyleTextAlign, sanitize_rule_text, validate_rules,
};

pub const MAX_PUBLIC_RULE_SESSIONS: usize = 10_000;
pub const MAX_LOCAL_STORED_RULES: usize = 50;
pub const MAX_RULES_MULTIPART_BYTES: usize = 32 * 1024;
const DEFAULT_MAX_ACTIVE_RULES: usize = 20;
const DEFAULT_MAX_RULE_CHARS: usize = 300;
const MAX_PRESERVED_TERMS: usize = 50;

/// Non-reversible session bucket key (`s_<16 hex>`) derived from the `unspine_owner` cookie token.
/// Never logs or persists raw cookie tokens.
pub fn hash_owner_session_key(owner_token: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(b"unspine-rules-session-v1:");
    hasher.update(owner_token.trim().as_bytes());
    let digest = hasher.finalize();
    format!("s_{}", hex::encode(&digest[..8]))
}

#[derive(Debug, Clone)]
struct SessionRules {
    rules: Vec<ConversionRule>,
    last_access_ms: i64,
}

enum RulesBacking {
    Local {
        path: PathBuf,
        rules: Mutex<Vec<ConversionRule>>,
    },
    Public {
        sessions: Mutex<HashMap<String, SessionRules>>,
    },
}

/// Dual-mode storage for user conversion rules.
///
/// - Local mode (`!public_mode`): persists `<data_dir>/global_rules.json` atomically.
/// - Public mode (`public_mode`): strictly in-memory per `s_<16 hex>` owner session key,
///   bounded to `MAX_PUBLIC_RULE_SESSIONS` with oldest-access eviction and TTL cleanup.
///   Never creates or writes `global_rules.json` on disk.
pub struct RulesStore {
    public_mode: bool,
    max_active_rules: usize,
    max_rule_chars: usize,
    backing: RulesBacking,
}

impl RulesStore {
    pub fn new(
        data_dir: &Path,
        public_mode: bool,
        max_active_rules: usize,
        max_rule_chars: usize,
    ) -> Self {
        let max_active = if max_active_rules == 0 {
            DEFAULT_MAX_ACTIVE_RULES
        } else {
            max_active_rules
        };
        let max_chars = if max_rule_chars == 0 {
            DEFAULT_MAX_RULE_CHARS
        } else {
            max_rule_chars
        };
        let backing = if public_mode {
            RulesBacking::Public {
                sessions: Mutex::new(HashMap::new()),
            }
        } else {
            let path = data_dir.join("global_rules.json");
            let loaded = load_local_rules(&path, MAX_LOCAL_STORED_RULES, max_chars);
            RulesBacking::Local {
                path,
                rules: Mutex::new(loaded),
            }
        };
        Self {
            public_mode,
            max_active_rules: max_active,
            max_rule_chars: max_chars,
            backing,
        }
    }

    pub fn storage_mode(&self) -> &'static str {
        if self.public_mode {
            "session"
        } else {
            "server"
        }
    }

    pub fn max_stored_rules(&self) -> usize {
        if self.public_mode {
            self.max_active_rules
        } else {
            MAX_LOCAL_STORED_RULES
        }
    }

    pub fn list(&self, session_key: Option<&str>) -> Vec<ConversionRule> {
        match &self.backing {
            RulesBacking::Local { rules, .. } => rules.lock().expect("rules lock").clone(),
            RulesBacking::Public { sessions } => {
                let Some(key) = session_key else {
                    return Vec::new();
                };
                let mut map = sessions.lock().expect("public rules lock");
                if let Some(entry) = map.get_mut(key) {
                    entry.last_access_ms = now_ms();
                    entry.rules.clone()
                } else {
                    Vec::new()
                }
            }
        }
    }

    pub fn list_response(&self, session_key: Option<&str>) -> RulesListResponse {
        RulesListResponse {
            storage_mode: self.storage_mode(),
            max_rules: self.max_stored_rules(),
            max_active_rules: self.max_active_rules,
            presets: preset_rule_views(),
            rules: self.list(session_key),
        }
    }

    pub fn create(
        &self,
        session_key: Option<&str>,
        req: CreateRuleRequest,
    ) -> Result<(ConversionRule, Vec<ConversionRule>), AppError> {
        let title = sanitize_rule_text(&req.title, self.max_rule_chars);
        let instruction = sanitize_rule_text(&req.instruction, self.max_rule_chars);
        if title.is_empty() || instruction.is_empty() {
            return Err(AppError::Other(
                "invalid_rules: title and instruction must not be empty".into(),
            ));
        }
        if req.title.chars().count() > self.max_rule_chars
            || req.instruction.chars().count() > self.max_rule_chars
        {
            return Err(AppError::Other(format!(
                "invalid_rules: title and instruction must be <= {} characters",
                self.max_rule_chars
            )));
        }
        let explicit_cat = req
            .category
            .as_deref()
            .and_then(parse_rule_category_alias);
        let explicit_action = req
            .action
            .map(|a| a.into_core(self.max_rule_chars))
            .transpose()?;
        let (category, action) =
            infer_rule_action_and_category(&instruction, explicit_cat, explicit_action);

        let rule = ConversionRule {
            id: generate_rule_id(),
            title,
            instruction,
            category,
            action,
            enabled: req.enabled.unwrap_or(true),
            source: req.source.unwrap_or(RuleSource::User),
            created_at: Utc::now().to_rfc3339(),
        };

        let all = match &self.backing {
            RulesBacking::Local { path, rules } => {
                let mut guard = rules.lock().expect("rules lock");
                if guard.len() >= MAX_LOCAL_STORED_RULES {
                    return Err(AppError::Other(format!(
                        "invalid_rules: maximum {MAX_LOCAL_STORED_RULES} stored rules reached"
                    )));
                }
                let next_active = guard.iter().filter(|r| r.enabled).count()
                    + usize::from(rule.enabled);
                if next_active > self.max_active_rules {
                    return Err(AppError::Other(format!(
                        "invalid_rules: maximum {} active rules reached",
                        self.max_active_rules
                    )));
                }
                let mut candidate = guard.clone();
                candidate.push(rule.clone());
                validate_rules(&candidate, MAX_LOCAL_STORED_RULES, self.max_rule_chars)
                    .map_err(|e| AppError::Other(format!("invalid_rules: {e}")))?;
                persist_local_rules_atomic(path, &candidate)?;
                *guard = candidate.clone();
                candidate
            }
            RulesBacking::Public { sessions } => {
                let key = session_key.ok_or_else(|| {
                    AppError::Other("invalid_rules: missing session owner key".into())
                })?;
                let mut map = sessions.lock().expect("public rules lock");
                evict_if_over_cap(&mut map, key);
                let now = now_ms();
                let entry = map.entry(key.to_string()).or_insert_with(|| SessionRules {
                    rules: Vec::new(),
                    last_access_ms: now,
                });
                entry.last_access_ms = now;
                if entry.rules.len() >= self.max_active_rules {
                    return Err(AppError::Other(format!(
                        "invalid_rules: maximum {} rules reached",
                        self.max_active_rules
                    )));
                }
                let mut candidate = entry.rules.clone();
                candidate.push(rule.clone());
                validate_rules(&candidate, self.max_active_rules, self.max_rule_chars)
                    .map_err(|e| AppError::Other(format!("invalid_rules: {e}")))?;
                entry.rules = candidate.clone();
                candidate
            }
        };

        Ok((rule, all))
    }

    pub fn update(
        &self,
        session_key: Option<&str>,
        id: &str,
        patch: UpdateRuleRequest,
    ) -> Result<(ConversionRule, Vec<ConversionRule>), AppError> {
        let max_stored = self.max_stored_rules();
        let max_active = self.max_active_rules;
        let max_chars = self.max_rule_chars;

        let apply_patch = |list: &mut Vec<ConversionRule>| -> Result<ConversionRule, AppError> {
            let idx = list
                .iter()
                .position(|r| r.id == id)
                .ok_or_else(|| AppError::Other(format!("rule not found: {id}")))?;
            let mut next = list[idx].clone();
            if let Some(raw_title) = patch.title {
                if raw_title.chars().count() > max_chars {
                    return Err(AppError::Other(format!(
                        "invalid_rules: title exceeds {max_chars} characters"
                    )));
                }
                let t = sanitize_rule_text(&raw_title, max_chars);
                if t.is_empty() {
                    return Err(AppError::Other(
                        "invalid_rules: title must not be empty".into(),
                    ));
                }
                next.title = t;
            }
            let mut instruction_changed = false;
            if let Some(raw_inst) = patch.instruction {
                if raw_inst.chars().count() > max_chars {
                    return Err(AppError::Other(format!(
                        "invalid_rules: instruction exceeds {max_chars} characters"
                    )));
                }
                let inst = sanitize_rule_text(&raw_inst, max_chars);
                if inst.is_empty() {
                    return Err(AppError::Other(
                        "invalid_rules: instruction must not be empty".into(),
                    ));
                }
                next.instruction = inst;
                instruction_changed = true;
            }
            let explicit_cat = patch
                .category
                .as_deref()
                .and_then(parse_rule_category_alias);
            if let Some(cat) = explicit_cat {
                next.category = cat;
            }
            if let Some(act) = patch.action {
                let core_act = act.into_core(max_chars)?;
                let (cat, inferred) = infer_rule_action_and_category(
                    &next.instruction,
                    explicit_cat.or(Some(next.category)),
                    Some(core_act),
                );
                if explicit_cat.is_none() && inferred != RuleAction::CustomPrompt {
                    next.category = cat;
                }
                next.action = inferred;
            } else if instruction_changed && next.action == RuleAction::CustomPrompt {
                let (cat, inferred) =
                    infer_rule_action_and_category(&next.instruction, explicit_cat, None);
                if inferred != RuleAction::CustomPrompt {
                    next.action = inferred;
                    if explicit_cat.is_none() {
                        next.category = cat;
                    }
                }
            }
            if let Some(enabled) = patch.enabled {
                next.enabled = enabled;
            }
            if let Some(source) = patch.source {
                next.source = source;
            }

            let mut candidate = list.clone();
            candidate[idx] = next.clone();
            let active_count = candidate.iter().filter(|r| r.enabled).count();
            if active_count > max_active {
                return Err(AppError::Other(format!(
                    "invalid_rules: maximum {max_active} active rules reached"
                )));
            }
            validate_rules(&candidate, max_stored, max_chars)
                .map_err(|e| AppError::Other(format!("invalid_rules: {e}")))?;
            *list = candidate;
            Ok(next)
        };

        let (updated_rule, all) = match &self.backing {
            RulesBacking::Local { path, rules } => {
                let mut guard = rules.lock().expect("rules lock");
                let mut candidate = guard.clone();
                let u = apply_patch(&mut candidate)?;
                persist_local_rules_atomic(path, &candidate)?;
                *guard = candidate.clone();
                (u, candidate)
            }
            RulesBacking::Public { sessions } => {
                let key = session_key
                    .ok_or_else(|| AppError::Other(format!("rule not found: {id}")))?;
                let mut map = sessions.lock().expect("public rules lock");
                let entry = map
                    .get_mut(key)
                    .ok_or_else(|| AppError::Other(format!("rule not found: {id}")))?;
                entry.last_access_ms = now_ms();
                let u = apply_patch(&mut entry.rules)?;
                (u, entry.rules.clone())
            }
        };

        Ok((updated_rule, all))
    }

    pub fn delete(
        &self,
        session_key: Option<&str>,
        id: &str,
    ) -> Result<Vec<ConversionRule>, AppError> {
        match &self.backing {
            RulesBacking::Local { path, rules } => {
                let mut guard = rules.lock().expect("rules lock");
                let before = guard.len();
                let mut candidate = guard.clone();
                candidate.retain(|r| r.id != id);
                if candidate.len() == before {
                    return Err(AppError::Other(format!("rule not found: {id}")));
                }
                persist_local_rules_atomic(path, &candidate)?;
                *guard = candidate.clone();
                Ok(candidate)
            }
            RulesBacking::Public { sessions } => {
                let key = session_key
                    .ok_or_else(|| AppError::Other(format!("rule not found: {id}")))?;
                let mut map = sessions.lock().expect("public rules lock");
                let entry = map
                    .get_mut(key)
                    .ok_or_else(|| AppError::Other(format!("rule not found: {id}")))?;
                let before = entry.rules.len();
                entry.rules.retain(|r| r.id != id);
                if entry.rules.len() == before {
                    return Err(AppError::Other(format!("rule not found: {id}")));
                }
                entry.last_access_ms = now_ms();
                let out = entry.rules.clone();
                if out.is_empty() {
                    map.remove(key);
                }
                Ok(out)
            }
        }
    }

    /// Compute the effective `RuleSet` for a job conversion:
    /// - If `bypass_global` is true, ignores global/session rules and applies only `doc_rules`.
    /// - Otherwise merges global rules (`global_override` when supplied in public mode, else stored rules)
    ///   with `doc_rules` giving `doc_rules` precedence.
    pub fn effective_rules(
        &self,
        session_key: Option<&str>,
        global_override: Option<&RuleSet>,
        doc_rules: Option<&RuleSet>,
        bypass_global: bool,
    ) -> RuleSet {
        let base = if bypass_global {
            RuleSet::default()
        } else if let Some(ov) = global_override {
            ov.clone()
        } else {
            RuleSet {
                rules: self.list(session_key),
            }
        };
        let doc = doc_rules.cloned().unwrap_or_default();
        let merged = RuleSet::merge_precedence(&base, &doc);
        // Filter out disabled rules from job snapshot? Keep disabled rules absent only if caller wants,
        // preserving active rules capped at `max_active_rules`.
        let mut active: Vec<ConversionRule> = merged
            .rules
            .into_iter()
            .filter(|r| r.enabled)
            .take(self.max_active_rules)
            .collect();
        // Ensure canonical IDs exist and text stays sanitized.
        for r in &mut active {
            r.title = sanitize_rule_text(&r.title, self.max_rule_chars);
            r.instruction = sanitize_rule_text(&r.instruction, self.max_rule_chars);
        }
        RuleSet { rules: active }
    }

    /// Remove public-mode session rule buckets idle longer than `ttl_secs`.
    /// No-op in local mode.
    pub fn cleanup_expired_sessions(&self, ttl_secs: u64) -> usize {
        if ttl_secs == 0 {
            return 0;
        }
        let RulesBacking::Public { sessions } = &self.backing else {
            return 0;
        };
        let ttl_ms = ttl_secs.saturating_mul(1000).min(i64::MAX as u64) as i64;
        let cutoff_ms = now_ms().saturating_sub(ttl_ms);
        let mut map = sessions.lock().expect("public rules lock");
        let before = map.len();
        map.retain(|_, entry| entry.last_access_ms > cutoff_ms);
        before.saturating_sub(map.len())
    }
}

fn evict_if_over_cap(map: &mut HashMap<String, SessionRules>, keep_key: &str) {
    if map.contains_key(keep_key) || map.len() < MAX_PUBLIC_RULE_SESSIONS {
        return;
    }
    let to_remove = (map.len() + 1).saturating_sub(MAX_PUBLIC_RULE_SESSIONS);
    let mut keys_by_age: Vec<(String, i64)> = map
        .iter()
        .map(|(k, v)| (k.clone(), v.last_access_ms))
        .collect();
    keys_by_age.sort_by_key(|(_, ts)| *ts);
    for (k, _) in keys_by_age.into_iter().take(to_remove) {
        map.remove(&k);
    }
}

fn load_local_rules(path: &Path, max_stored: usize, max_chars: usize) -> Vec<ConversionRule> {
    let Ok(raw) = std::fs::read_to_string(path) else {
        return Vec::new();
    };
    let parsed: RuleSet = match serde_json::from_str(&raw) {
        Ok(rs) => rs,
        Err(_) => return Vec::new(),
    };
    if validate_rules(&parsed.rules, max_stored, max_chars).is_ok() {
        parsed.rules
    } else {
        Vec::new()
    }
}

fn persist_local_rules_atomic(path: &Path, rules: &[ConversionRule]) -> Result<(), AppError> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let payload = RuleSet {
        rules: rules.to_vec(),
    };
    let bytes = serde_json::to_vec_pretty(&payload)
        .map_err(|e| AppError::Other(format!("failed to serialize rules: {e}")))?;
    let tmp = path.with_extension("json.tmp");
    {
        use std::io::Write;
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(&bytes)?;
        f.sync_all()?;
    }
    std::fs::rename(&tmp, path)?;
    Ok(())
}

pub fn generate_rule_id() -> String {
    format!(
        "rule_{}",
        ulid::Ulid::generate().to_string().to_ascii_lowercase()
    )
}

fn now_ms() -> i64 {
    Utc::now().timestamp_millis()
}

/// API rule action DTO accepting both canonical `unspine-core` shape and frontend `prompt` alias.
#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ApiRuleAction {
    TablesAsImages,
    MathAsImages,
    StripHeadersFooters,
    PreserveOriginalTerms {
        #[serde(default)]
        terms: Vec<String>,
    },
    StyleOverride {
        #[serde(default)]
        overrides: StyleOverrides,
    },
    CustomPrompt {
        #[serde(default)]
        prompt: Option<String>,
    },
}

impl ApiRuleAction {
    pub fn into_core(self, max_chars: usize) -> Result<RuleAction, AppError> {
        match self {
            Self::TablesAsImages => Ok(RuleAction::TablesAsImages),
            Self::MathAsImages => Ok(RuleAction::MathAsImages),
            Self::StripHeadersFooters => Ok(RuleAction::StripHeadersFooters),
            Self::PreserveOriginalTerms { terms } => {
                if terms.len() > MAX_PRESERVED_TERMS {
                    return Err(AppError::Other(format!(
                        "invalid_rules: preserved terms exceed {MAX_PRESERVED_TERMS}"
                    )));
                }
                let cleaned: Vec<String> = terms
                    .into_iter()
                    .map(|t| sanitize_rule_text(&t, max_chars))
                    .filter(|t| !t.is_empty())
                    .collect();
                Ok(RuleAction::PreserveOriginalTerms { terms: cleaned })
            }
            Self::StyleOverride { overrides } => Ok(RuleAction::StyleOverride {
                overrides: overrides.sanitized(),
            }),
            Self::CustomPrompt { .. } => Ok(RuleAction::CustomPrompt),
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CreateRuleRequest {
    pub title: String,
    pub instruction: String,
    #[serde(default)]
    pub category: Option<String>,
    #[serde(default)]
    pub action: Option<ApiRuleAction>,
    #[serde(default)]
    pub enabled: Option<bool>,
    #[serde(default)]
    pub source: Option<RuleSource>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UpdateRuleRequest {
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub instruction: Option<String>,
    #[serde(default)]
    pub category: Option<String>,
    #[serde(default)]
    pub action: Option<ApiRuleAction>,
    #[serde(default)]
    pub enabled: Option<bool>,
    #[serde(default)]
    pub source: Option<RuleSource>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct MultipartRuleItem {
    #[serde(default)]
    id: Option<String>,
    #[serde(default)]
    title: Option<String>,
    instruction: String,
    #[serde(default)]
    category: Option<String>,
    #[serde(default)]
    action: Option<ApiRuleAction>,
    #[serde(default)]
    enabled: Option<bool>,
    #[serde(default)]
    source: Option<RuleSource>,
    #[serde(default)]
    created_at: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct PresetRuleView {
    pub id: String,
    pub title: String,
    pub title_en: String,
    pub instruction: String,
    pub instruction_en: String,
    pub category: RuleCategory,
    pub action: RuleAction,
    pub enabled: bool,
    pub source: RuleSource,
}

#[derive(Debug, Clone, Serialize)]
pub struct RulesListResponse {
    pub storage_mode: &'static str,
    pub max_rules: usize,
    pub max_active_rules: usize,
    pub presets: Vec<PresetRuleView>,
    pub rules: Vec<ConversionRule>,
}

pub fn preset_rule_views() -> Vec<PresetRuleView> {
    let en_copy = [
        (
            "Tables as images",
            "Keep every table rendered as a lossless high-res image while preserving accessible fallback text.",
        ),
        (
            "Math as images",
            "Keep complex display equations rendered as lossless source images with LaTeX fallback text.",
        ),
        (
            "Strip headers & footers",
            "Aggressively remove repeating running headers, footers, and margin titles across pages.",
        ),
        (
            "Preserve original terms",
            "Keep proper nouns, brand names, and technical terms verbatim without translating or altering them.",
        ),
        (
            "Footnotes at chapter end",
            "Keep numbered inline footnote references and group footnote definitions cleanly at chapter end.",
        ),
        (
            "Relaxed line spacing",
            "Use relaxed line height and comfortable paragraph spacing for long-form reading.",
        ),
    ];
    ConversionRule::presets()
        .into_iter()
        .zip(en_copy)
        .map(|(r, (title_en, instruction_en))| {
            let ko_title = r
                .title
                .split(" / ")
                .next()
                .unwrap_or(&r.title)
                .to_string();
            PresetRuleView {
                id: r.id,
                title: ko_title,
                title_en: title_en.to_string(),
                instruction: r.instruction,
                instruction_en: instruction_en.to_string(),
                category: r.category,
                action: r.action,
                enabled: r.enabled,
                source: r.source,
            }
        })
        .collect()
}

pub fn parse_rule_category_alias(raw: &str) -> Option<RuleCategory> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "table" | "tables" | "figure" | "figures" | "image" | "images" | "tables_as_images" => {
            Some(RuleCategory::Table)
        }
        "math" | "formula" | "formulas" | "equation" | "equations" | "math_as_images" => {
            Some(RuleCategory::Math)
        }
        "header_footer" | "header" | "headers" | "footer" | "footers" | "strip_headers_footers" => {
            Some(RuleCategory::HeaderFooter)
        }
        "terminology" | "term" | "terms" | "language" | "english" | "preserve_original_terms" => {
            Some(RuleCategory::Terminology)
        }
        "layout" | "column" | "columns" | "footnote" | "footnotes" | "note" | "notes" => {
            Some(RuleCategory::Layout)
        }
        "style" | "typography" | "tone" | "formatting" | "callout" | "style_override" => {
            Some(RuleCategory::Style)
        }
        "other" | "custom" => Some(RuleCategory::Other),
        _ => None,
    }
}

/// Strictly parse and validate a JSON array or `RuleSet` payload from multipart upload fields
/// (`global_rules` / `doc_rules`). Ignores client-supplied IDs/timestamps and regenerates safe IDs.
pub fn parse_rules_json_strict(
    raw_bytes: &[u8],
    max_active_rules: usize,
    max_rule_chars: usize,
) -> Result<RuleSet, AppError> {
    if raw_bytes.len() > MAX_RULES_MULTIPART_BYTES {
        return Err(AppError::Other(
            "invalid_rules: rules payload exceeds 32 KiB limit".into(),
        ));
    }
    let text = std::str::from_utf8(raw_bytes)
        .map_err(|_| AppError::Other("invalid_rules: rules payload must be valid UTF-8".into()))?;
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Ok(RuleSet::default());
    }

    let items: Vec<MultipartRuleItem> = if trimmed.starts_with('[') {
        serde_json::from_str(trimmed)
            .map_err(|e| AppError::Other(format!("invalid_rules: malformed JSON array ({e})")))?
    } else if trimmed.starts_with('{') {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Wrapper {
            rules: Vec<MultipartRuleItem>,
        }
        let w: Wrapper = serde_json::from_str(trimmed)
            .map_err(|e| AppError::Other(format!("invalid_rules: malformed RuleSet JSON ({e})")))?;
        w.rules
    } else {
        return Err(AppError::Other(
            "invalid_rules: expected JSON array or object with 'rules'".into(),
        ));
    };

    if items.len() > max_active_rules {
        return Err(AppError::Other(format!(
            "invalid_rules: too many rules ({} exceeds limit {max_active_rules})",
            items.len()
        )));
    }

    let mut out = Vec::with_capacity(items.len());
    for item in items {
        let _ = item.id;
        let _ = item.created_at;
        if item.instruction.chars().count() > max_rule_chars {
            return Err(AppError::Other(format!(
                "invalid_rules: rule instruction exceeds {max_rule_chars} characters"
            )));
        }
        let instruction = sanitize_rule_text(&item.instruction, max_rule_chars);
        if instruction.is_empty() {
            return Err(AppError::Other(
                "invalid_rules: rule instruction must not be empty".into(),
            ));
        }
        let raw_title = item.title.unwrap_or_else(|| {
            instruction.chars().take(48).collect::<String>()
        });
        if raw_title.chars().count() > max_rule_chars {
            return Err(AppError::Other(format!(
                "invalid_rules: rule title exceeds {max_rule_chars} characters"
            )));
        }
        let title = sanitize_rule_text(&raw_title, max_rule_chars);
        if title.is_empty() {
            return Err(AppError::Other(
                "invalid_rules: rule title must not be empty".into(),
            ));
        }
        let explicit_cat = item
            .category
            .as_deref()
            .and_then(parse_rule_category_alias);
        let explicit_action = item
            .action
            .map(|a| a.into_core(max_rule_chars))
            .transpose()?;
        let (category, action) =
            infer_rule_action_and_category(&instruction, explicit_cat, explicit_action);
        out.push(ConversionRule {
            id: generate_rule_id(),
            title,
            instruction,
            category,
            action,
            enabled: item.enabled.unwrap_or(true),
            source: item.source.unwrap_or(RuleSource::User),
            created_at: Utc::now().to_rfc3339(),
        });
    }

    validate_rules(&out, max_active_rules, max_rule_chars)
        .map_err(|e| AppError::Other(format!("invalid_rules: {e}")))?;
    Ok(RuleSet { rules: out })
}

/// Build a single `ConversionRule` from a CLI `--rule "..."` text flag.
pub fn build_rule_from_cli_text(raw: &str, max_rule_chars: usize) -> Result<ConversionRule, AppError> {
    let instruction = sanitize_rule_text(raw, max_rule_chars);
    if instruction.is_empty() {
        return Err(AppError::Config("--rule text must not be empty".into()));
    }
    let (category, action) = infer_rule_action_and_category(&instruction, None, None);
    let title: String = instruction.chars().take(48).collect();
    Ok(ConversionRule {
        id: generate_rule_id(),
        title,
        instruction,
        category,
        action,
        enabled: true,
        source: RuleSource::User,
        created_at: Utc::now().to_rfc3339(),
    })
}

/// Infer a canonical `RuleCategory` and `RuleAction` from a Korean or English natural-language
/// rule instruction when `explicit_action` is absent or `CustomPrompt`.
pub fn infer_rule_action_and_category(
    instruction: &str,
    explicit_category: Option<RuleCategory>,
    explicit_action: Option<RuleAction>,
) -> (RuleCategory, RuleAction) {
    if let Some(act) = explicit_action
        && !matches!(act, RuleAction::CustomPrompt)
    {
        let cat = explicit_category.unwrap_or(match &act {
            RuleAction::TablesAsImages => RuleCategory::Table,
            RuleAction::MathAsImages => RuleCategory::Math,
            RuleAction::StripHeadersFooters => RuleCategory::HeaderFooter,
            RuleAction::PreserveOriginalTerms { .. } => RuleCategory::Terminology,
            RuleAction::StyleOverride { .. } => RuleCategory::Style,
            RuleAction::CustomPrompt => RuleCategory::Other,
        });
        return (cat, act);
    }

    let lower = instruction.to_lowercase();
    let has_table = lower.contains("표") || lower.contains("table");
    let has_image_cue = lower.contains("사진")
        || lower.contains("이미지")
        || lower.contains("그림")
        || lower.contains("캡처")
        || lower.contains("image")
        || lower.contains("photo")
        || lower.contains("picture");
    let wants_html_revert = lower.contains("html") || lower.contains("텍스트 표");
    if has_table && has_image_cue && !wants_html_revert {
        return (RuleCategory::Table, RuleAction::TablesAsImages);
    }

    let has_math = lower.contains("수식")
        || lower.contains("formula")
        || lower.contains("equation")
        || lower.contains("math");
    if has_math && has_image_cue {
        return (RuleCategory::Math, RuleAction::MathAsImages);
    }

    let has_hf = lower.contains("머리글")
        || lower.contains("머리말")
        || lower.contains("바닥글")
        || lower.contains("꼬리글")
        || lower.contains("꼬리말")
        || lower.contains("러닝 타이틀")
        || lower.contains("running header")
        || lower.contains("header")
        || lower.contains("footer")
        || lower.contains("헤더")
        || lower.contains("푸터");
    let has_strip = lower.contains("제거")
        || lower.contains("삭제")
        || lower.contains("빼")
        || lower.contains("strip")
        || lower.contains("remove")
        || lower.contains("omit")
        || lower.contains("drop");
    if has_hf && has_strip {
        return (RuleCategory::HeaderFooter, RuleAction::StripHeadersFooters);
    }

    let has_preserve_term = lower.contains("원어")
        || lower.contains("원문 유지")
        || lower.contains("원문 표기")
        || lower.contains("원문 그대로")
        || lower.contains("번역하지")
        || lower.contains("고유명사")
        || lower.contains("전문용어")
        || lower.contains("original term")
        || lower.contains("preserve")
        || lower.contains("verbatim")
        || lower.contains("keep terms");
    if has_preserve_term {
        let terms = extract_quoted_terms(instruction);
        return (
            RuleCategory::Terminology,
            RuleAction::PreserveOriginalTerms { terms },
        );
    }

    if let Some(overrides) = parse_style_overrides_from_text(instruction) {
        return (
            explicit_category.unwrap_or(RuleCategory::Style),
            RuleAction::StyleOverride { overrides },
        );
    }

    let cat = explicit_category.unwrap_or_else(|| {
        if has_table {
            RuleCategory::Table
        } else if has_math {
            RuleCategory::Math
        } else if has_hf {
            RuleCategory::HeaderFooter
        } else if lower.contains("각주") || lower.contains("footnote") || lower.contains("레이아웃") {
            RuleCategory::Layout
        } else {
            RuleCategory::Other
        }
    });
    (cat, RuleAction::CustomPrompt)
}

/// Extract quoted terms (`"..."`, `'...'`, `「...」`) from an instruction string.
pub fn extract_quoted_terms(text: &str) -> Vec<String> {
    let mut terms = Vec::new();
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let close = match chars[i] {
            '"' => Some('"'),
            '\'' => Some('\''),
            '“' => Some('”'),
            '「' => Some('」'),
            '『' => Some('』'),
            _ => None,
        };
        if let Some(end_ch) = close {
            let start = i + 1;
            let mut j = start;
            while j < chars.len() && chars[j] != end_ch {
                j += 1;
            }
            if j < chars.len() && j > start {
                let candidate: String = chars[start..j].iter().collect();
                let t = candidate.trim();
                if !t.is_empty() && t.chars().count() <= 80 && !terms.iter().any(|x| x == t) {
                    terms.push(t.to_string());
                }
                i = j + 1;
                continue;
            }
        }
        i += 1;
    }
    terms.truncate(MAX_PRESERVED_TERMS);
    terms
}

/// Parse explicit typography overrides (e.g., `"줄간격 1.9"`, `"line height 1.8"`, `"font size 1.1"`, `"양쪽 정렬"`)
/// from a natural-language Korean or English instruction.
pub fn parse_style_overrides_from_text(text: &str) -> Option<StyleOverrides> {
    let lower = text.to_lowercase();
    let mut ov = StyleOverrides::default();

    let extract_number_after = |needles: &[&str]| -> Option<f32> {
        for needle in needles {
            if let Some(idx) = lower.find(needle) {
                let tail = &lower[idx + needle.len()..];
                let num_str: String = tail
                    .chars()
                    .skip_while(|c| !c.is_ascii_digit() && *c != '.')
                    .take_while(|c| c.is_ascii_digit() || *c == '.')
                    .collect();
                if let Ok(val) = num_str.parse::<f32>()
                    && val.is_finite()
                {
                    return Some(val);
                }
            }
        }
        None
    };

    if let Some(v) = extract_number_after(&[
        "줄간격",
        "줄 간격",
        "행간",
        "line-height",
        "line height",
        "line spacing",
    ]) {
        ov.line_height = Some(v);
    }
    if let Some(v) = extract_number_after(&["글자 크기", "폰트 크기", "font-size", "font size"]) {
        ov.font_size_em = Some(v);
    }
    if let Some(v) = extract_number_after(&["문단 간격", "paragraph spacing"]) {
        ov.paragraph_spacing_em = Some(v);
    }
    if let Some(v) = extract_number_after(&["여백", "margin"]) {
        ov.margin_h_pct = Some(v);
    }
    if let Some(v) = extract_number_after(&["제목 크기", "heading scale"]) {
        ov.heading_scale = Some(v);
    }
    if lower.contains("양쪽 정렬") || lower.contains("양쪽정렬") || lower.contains("justify") {
        ov.text_align = Some(StyleTextAlign::Justify);
    } else if lower.contains("왼쪽 정렬") || lower.contains("왼쪽정렬") || lower.contains("left align") {
        ov.text_align = Some(StyleTextAlign::Start);
    }
    if lower.contains("표 압축") || lower.contains("컴팩트 표") || lower.contains("compact table") {
        ov.table_compact = Some(true);
    }

    let s = ov.sanitized();
    (!s.is_empty()).then_some(s)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn public_mode_never_writes_disk_and_isolates_sessions() {
        let dir = tempfile::tempdir().unwrap();
        let store = RulesStore::new(dir.path(), true, 20, 300);
        let sess_a = hash_owner_session_key("a".repeat(64).as_str());
        let sess_b = hash_owner_session_key("b".repeat(64).as_str());
        assert!(sess_a.starts_with("s_"));
        assert_ne!(sess_a, sess_b);

        store
            .create(
                Some(&sess_a),
                CreateRuleRequest {
                    title: "Tables".into(),
                    instruction: "표는 사진으로 처리해줘".into(),
                    category: None,
                    action: None,
                    enabled: Some(true),
                    source: Some(RuleSource::User),
                },
            )
            .unwrap();

        assert_eq!(store.list(Some(&sess_a)).len(), 1);
        assert!(store.list(Some(&sess_b)).is_empty());
        assert!(store.list(None).is_empty());
        assert!(!dir.path().join("global_rules.json").exists());
        assert_eq!(store.cleanup_expired_sessions(3600), 0);
    }

    #[test]
    fn local_mode_persists_atomically_and_reloads() {
        let dir = tempfile::tempdir().unwrap();
        let store = RulesStore::new(dir.path(), false, 20, 300);
        let (created, _) = store
            .create(
                None,
                CreateRuleRequest {
                    title: "Spacing".into(),
                    instruction: "줄간격 1.9".into(),
                    category: Some("style".into()),
                    action: None,
                    enabled: Some(true),
                    source: Some(RuleSource::User),
                },
            )
            .unwrap();
        assert_eq!(created.category, RuleCategory::Style);
        assert_eq!(
            created.action,
            RuleAction::StyleOverride {
                overrides: StyleOverrides {
                    line_height: Some(1.9),
                    ..Default::default()
                }
            }
        );
        assert!(dir.path().join("global_rules.json").exists());

        let reloaded = RulesStore::new(dir.path(), false, 20, 300);
        assert_eq!(reloaded.list(None).len(), 1);
        assert_eq!(reloaded.list(None)[0].id, created.id);
    }

    #[test]
    fn infer_action_handles_korean_and_english_directives() {
        assert_eq!(
            infer_rule_action_and_category("표는 사진으로 변환해줘", None, None),
            (RuleCategory::Table, RuleAction::TablesAsImages)
        );
        assert_eq!(
            infer_rule_action_and_category("Keep every table as image", None, None),
            (RuleCategory::Table, RuleAction::TablesAsImages)
        );
        assert_eq!(
            infer_rule_action_and_category("수식은 이미지로 유지", None, None),
            (RuleCategory::Math, RuleAction::MathAsImages)
        );
        assert_eq!(
            infer_rule_action_and_category("머리글과 꼬리말 제거", None, None),
            (RuleCategory::HeaderFooter, RuleAction::StripHeadersFooters)
        );
        assert_eq!(
            infer_rule_action_and_category("원어 \"PyTorch\" 표기는 원문 유지", None, None),
            (
                RuleCategory::Terminology,
                RuleAction::PreserveOriginalTerms {
                    terms: vec!["PyTorch".into()]
                }
            )
        );
    }

    #[test]
    fn strict_multipart_parser_rejects_oversized_or_unknown_fields() {
        let ok = r#"[{"title":"T","instruction":"표는 이미지로","category":"custom","action":{"type":"custom_prompt","prompt":"x"}}]"#.as_bytes();
        let parsed = parse_rules_json_strict(ok, 20, 300).unwrap();
        assert_eq!(parsed.rules.len(), 1);
        assert_eq!(parsed.rules[0].action, RuleAction::TablesAsImages);
        assert!(parsed.rules[0].id.starts_with("rule_"));

        let bad_unknown = br#"[{"instruction":"ok","evil_field":1}]"#;
        assert!(parse_rules_json_strict(bad_unknown, 20, 300).is_err());

        let too_long = format!(r#"[{{"instruction":"{}"}}]"#, "가".repeat(301));
        assert!(parse_rules_json_strict(too_long.as_bytes(), 20, 300).is_err());

        let too_many: Vec<serde_json::Value> = (0..21)
            .map(|i| serde_json::json!({ "instruction": format!("rule {i}") }))
            .collect();
        let bytes = serde_json::to_vec(&too_many).unwrap();
        assert!(parse_rules_json_strict(&bytes, 20, 300).is_err());
    }
}
