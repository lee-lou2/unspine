//! Dual-mode conversion rules store (atomic disk JSON locally, bounded in-memory per-session in public mode).

use std::collections::{HashMap, HashSet};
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
pub const MAX_PUBLIC_RULE_SESSIONS_PER_IP: usize = 20;
pub const MAX_PUBLIC_RULES_TOTAL_BYTES: usize = 16 * 1024 * 1024;
pub const MAX_LOCAL_STORED_RULES: usize = 50;
pub const MAX_RULES_MULTIPART_BYTES: usize = 32 * 1024;
const DEFAULT_MAX_ACTIVE_RULES: usize = 20;
const DEFAULT_MAX_RULE_CHARS: usize = 300;
pub const MAX_PRESERVED_TERMS: usize = 20;
pub const MAX_PRESERVED_TERMS_TOTAL_CHARS: usize = 1_000;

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
    ip_bucket: Option<String>,
    estimated_bytes: usize,
    last_access_ms: i64,
}

#[derive(Debug, Default)]
struct PublicRulesState {
    sessions: HashMap<String, SessionRules>,
    ip_sessions: HashMap<String, HashSet<String>>,
    total_bytes: usize,
}

enum RulesBacking {
    Local {
        path: PathBuf,
        rules: Mutex<Vec<ConversionRule>>,
    },
    Public {
        state: Mutex<PublicRulesState>,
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
                state: Mutex::new(PublicRulesState::default()),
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
            RulesBacking::Public { state } => {
                let Some(key) = session_key else {
                    return Vec::new();
                };
                let mut st = state.lock().expect("public rules lock");
                if let Some(entry) = st.sessions.get_mut(key) {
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
        self.create_with_ip(session_key, None, req)
    }

    pub fn create_with_ip(
        &self,
        session_key: Option<&str>,
        ip_bucket: Option<&str>,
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
        let explicit_cat = req.category.as_deref().and_then(parse_rule_category_alias);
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
                let next_active =
                    guard.iter().filter(|r| r.enabled).count() + usize::from(rule.enabled);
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
            RulesBacking::Public { state } => {
                let key = session_key.ok_or_else(|| {
                    AppError::Other("invalid_rules: missing session owner key".into())
                })?;
                let rule_bytes = estimate_rule_bytes(&rule);
                let mut st = state.lock().expect("public rules lock");
                let now = now_ms();
                let is_new_session = !st.sessions.contains_key(key);
                if is_new_session {
                    if let Some(ip) = ip_bucket {
                        let count = st.ip_sessions.get(ip).map(HashSet::len).unwrap_or(0);
                        if count >= MAX_PUBLIC_RULE_SESSIONS_PER_IP {
                            return Err(AppError::RateLimited {
                                status: 429,
                                retry_after_secs: Some(300),
                                message: format!(
                                    "rules_session_limit: maximum {MAX_PUBLIC_RULE_SESSIONS_PER_IP} rule sessions per address reached"
                                ),
                            });
                        }
                    }
                    if st.sessions.len() >= MAX_PUBLIC_RULE_SESSIONS {
                        return Err(AppError::RateLimited {
                            status: 429,
                            retry_after_secs: Some(60),
                            message: "rules_storage_full: public rules capacity reached; please retry later".into(),
                        });
                    }
                }
                if st.total_bytes.saturating_add(rule_bytes) > MAX_PUBLIC_RULES_TOTAL_BYTES {
                    return Err(AppError::RateLimited {
                        status: 429,
                        retry_after_secs: Some(60),
                        message: "rules_storage_full: public rules memory cap reached; please retry later".into(),
                    });
                }

                let existing_rules = st
                    .sessions
                    .get(key)
                    .map(|e| e.rules.clone())
                    .unwrap_or_default();
                if existing_rules.len() >= self.max_active_rules {
                    return Err(AppError::Other(format!(
                        "invalid_rules: maximum {} rules reached",
                        self.max_active_rules
                    )));
                }
                let mut candidate = existing_rules;
                candidate.push(rule.clone());
                validate_rules(&candidate, self.max_active_rules, self.max_rule_chars)
                    .map_err(|e| AppError::Other(format!("invalid_rules: {e}")))?;

                if is_new_session {
                    if let Some(ip) = ip_bucket {
                        st.ip_sessions
                            .entry(ip.to_string())
                            .or_default()
                            .insert(key.to_string());
                    }
                    st.sessions.insert(
                        key.to_string(),
                        SessionRules {
                            rules: candidate.clone(),
                            ip_bucket: ip_bucket.map(str::to_string),
                            estimated_bytes: rule_bytes,
                            last_access_ms: now,
                        },
                    );
                } else if let Some(entry) = st.sessions.get_mut(key) {
                    entry.rules = candidate.clone();
                    entry.estimated_bytes = entry.estimated_bytes.saturating_add(rule_bytes);
                    entry.last_access_ms = now;
                }
                st.total_bytes = st.total_bytes.saturating_add(rule_bytes);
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
            RulesBacking::Public { state } => {
                let key =
                    session_key.ok_or_else(|| AppError::Other(format!("rule not found: {id}")))?;
                let mut st = state.lock().expect("public rules lock");
                let (old_bytes, mut candidate) = {
                    let entry = st
                        .sessions
                        .get(key)
                        .ok_or_else(|| AppError::Other(format!("rule not found: {id}")))?;
                    (entry.estimated_bytes, entry.rules.clone())
                };
                let u = apply_patch(&mut candidate)?;
                let new_bytes: usize = candidate.iter().map(estimate_rule_bytes).sum();
                let projected_total = st
                    .total_bytes
                    .saturating_sub(old_bytes)
                    .saturating_add(new_bytes);
                if projected_total > MAX_PUBLIC_RULES_TOTAL_BYTES {
                    return Err(AppError::RateLimited {
                        status: 429,
                        retry_after_secs: Some(60),
                        message: "rules_storage_full: public rules memory cap reached; please retry later".into(),
                    });
                }
                if let Some(entry) = st.sessions.get_mut(key) {
                    entry.rules = candidate.clone();
                    entry.estimated_bytes = new_bytes;
                    entry.last_access_ms = now_ms();
                }
                st.total_bytes = projected_total;
                (u, candidate)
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
            RulesBacking::Public { state } => {
                let key =
                    session_key.ok_or_else(|| AppError::Other(format!("rule not found: {id}")))?;
                let mut st = state.lock().expect("public rules lock");
                let (old_bytes, ip_bucket, out) = {
                    let entry = st
                        .sessions
                        .get_mut(key)
                        .ok_or_else(|| AppError::Other(format!("rule not found: {id}")))?;
                    let before = entry.rules.len();
                    let old_bytes = entry.estimated_bytes;
                    entry.rules.retain(|r| r.id != id);
                    if entry.rules.len() == before {
                        return Err(AppError::Other(format!("rule not found: {id}")));
                    }
                    entry.last_access_ms = now_ms();
                    let new_bytes: usize = entry.rules.iter().map(estimate_rule_bytes).sum();
                    entry.estimated_bytes = new_bytes;
                    (
                        old_bytes.saturating_sub(new_bytes),
                        entry.ip_bucket.clone(),
                        entry.rules.clone(),
                    )
                };
                st.total_bytes = st.total_bytes.saturating_sub(old_bytes);
                if out.is_empty() {
                    st.sessions.remove(key);
                    if let Some(ip) = ip_bucket {
                        remove_session_from_ip_index(&mut st.ip_sessions, &ip, key);
                    }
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
        let RulesBacking::Public { state } = &self.backing else {
            return 0;
        };
        let ttl_ms = ttl_secs.saturating_mul(1000).min(i64::MAX as u64) as i64;
        let cutoff_ms = now_ms().saturating_sub(ttl_ms);
        let mut st = state.lock().expect("public rules lock");
        let expired: Vec<(String, Option<String>, usize)> = st
            .sessions
            .iter()
            .filter(|(_, entry)| entry.last_access_ms <= cutoff_ms)
            .map(|(k, entry)| (k.clone(), entry.ip_bucket.clone(), entry.estimated_bytes))
            .collect();
        let removed = expired.len();
        for (k, ip_bucket, bytes) in expired {
            st.sessions.remove(&k);
            st.total_bytes = st.total_bytes.saturating_sub(bytes);
            if let Some(ip) = ip_bucket {
                remove_session_from_ip_index(&mut st.ip_sessions, &ip, &k);
            }
        }
        removed
    }
}

fn estimate_rule_bytes(rule: &ConversionRule) -> usize {
    let action_bytes = match &rule.action {
        RuleAction::PreserveOriginalTerms { terms } => terms.iter().map(|t| t.len()).sum::<usize>(),
        _ => 0,
    };
    rule.id.len()
        + rule.title.len()
        + rule.instruction.len()
        + rule.created_at.len()
        + action_bytes
        + 256
}

fn remove_session_from_ip_index(
    ip_sessions: &mut HashMap<String, HashSet<String>>,
    ip: &str,
    session_key: &str,
) {
    if let Some(set) = ip_sessions.get_mut(ip) {
        set.remove(session_key);
        if set.is_empty() {
            ip_sessions.remove(ip);
        }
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
                let total_chars: usize = cleaned.iter().map(|t| t.chars().count()).sum();
                if total_chars > MAX_PRESERVED_TERMS_TOTAL_CHARS {
                    return Err(AppError::Other(format!(
                        "invalid_rules: preserved terms total characters ({total_chars}) exceed {MAX_PRESERVED_TERMS_TOTAL_CHARS}"
                    )));
                }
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
            let ko_title = r.title.split(" / ").next().unwrap_or(&r.title).to_string();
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
        let raw_title = item
            .title
            .unwrap_or_else(|| instruction.chars().take(48).collect::<String>());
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
        let explicit_cat = item.category.as_deref().and_then(parse_rule_category_alias);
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
pub fn build_rule_from_cli_text(
    raw: &str,
    max_rule_chars: usize,
) -> Result<ConversionRule, AppError> {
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

fn is_hangul_char(c: char) -> bool {
    matches!(
        c as u32,
        0xAC00..=0xD7A3 | 0x1100..=0x11FF | 0x3130..=0x318F | 0xA960..=0xA97F | 0xD7B0..=0xD7FF
    )
}

fn has_ascii_word(lower: &str, word: &str) -> bool {
    let mut from = 0usize;
    while let Some(rel) = lower[from..].find(word) {
        let start = from + rel;
        let end = start + word.len();
        let left_ok = lower[..start]
            .chars()
            .next_back()
            .is_none_or(|c| !c.is_alphanumeric());
        let right_ok = lower[end..]
            .chars()
            .next()
            .is_none_or(|c| !c.is_alphanumeric());
        if left_ok && right_ok {
            return true;
        }
        from = end;
    }
    false
}

/// Returns `true` when `text` refers to a document table (`표`, `표는`, `표를`, `표가`, `표만`,
/// `표들`, `표에`, `표의`, `table`, `tables`) and NEVER matches substrings like `표지`, `발표`,
/// `목표`, `지표`, `대표`, `표현`, `표준`, `표시`, `투표`, `도표`.
pub fn mentions_table_word(text: &str) -> bool {
    let lower = text.to_lowercase();
    if has_ascii_word(&lower, "table") || has_ascii_word(&lower, "tables") {
        return true;
    }
    const ALLOWED_SUFFIXES: &[&str] = &[
        "들은",
        "들을",
        "들이",
        "들만",
        "들에",
        "들의",
        "들도",
        "들로",
        "들과",
        "들와",
        "들까지",
        "까지",
        "부터",
        "마다",
        "라도",
        "이나",
        "이며",
        "이고",
        "는",
        "를",
        "가",
        "만",
        "들",
        "에",
        "의",
        "도",
        "와",
        "과",
        "로",
        "은",
        "인",
    ];
    let mut from = 0usize;
    while let Some(rel) = lower[from..].find('표') {
        let start = from + rel;
        let end = start + '표'.len_utf8();
        let prev_char = lower[..start].chars().next_back();
        let left_ok = prev_char.is_none_or(|c| !is_hangul_char(c));
        if left_ok {
            let tail = &lower[end..];
            let next_char = tail.chars().next();
            let right_ok = match next_char {
                None => true,
                Some(c) if !is_hangul_char(c) => true,
                Some(_) => ALLOWED_SUFFIXES.iter().any(|sfx| {
                    if let Some(after) = tail.strip_prefix(sfx) {
                        after
                            .chars()
                            .next()
                            .is_none_or(|c| !is_hangul_char(c) && !c.is_alphanumeric())
                    } else {
                        false
                    }
                }),
            };
            if right_ok {
                return true;
            }
        }
        from = end;
    }
    false
}

/// Returns `true` when `lower` mentions a page running header/footer, ignoring phrases such as
/// `table header`, `표 머리글`, or `표 헤더`.
pub fn is_page_header_footer_mention(lower: &str) -> bool {
    let mut cleaned = lower.to_string();
    for ignore in [
        "table headers",
        "table header",
        "table-header",
        "column headers",
        "column header",
        "row headers",
        "row header",
        "표의 머리글",
        "표의 헤더",
        "표 머리글",
        "표 헤더",
        "http header",
        "request header",
        "response header",
    ] {
        cleaned = cleaned.replace(ignore, " ");
    }
    cleaned.contains("머리글")
        || cleaned.contains("머리말")
        || cleaned.contains("바닥글")
        || cleaned.contains("꼬리글")
        || cleaned.contains("꼬리말")
        || cleaned.contains("러닝 타이틀")
        || cleaned.contains("running header")
        || has_ascii_word(&cleaned, "header")
        || has_ascii_word(&cleaned, "headers")
        || has_ascii_word(&cleaned, "footer")
        || has_ascii_word(&cleaned, "footers")
        || cleaned.contains("헤더")
        || cleaned.contains("푸터")
}

pub const TABLE_IMAGE_ACTION_KEYWORDS: &[&str] = &[
    "이미지",
    "사진",
    "그림",
    "캡처",
    "변환",
    "바꾸",
    "바꿔",
    "바꿀",
    "만들",
    "넣어",
    "처리",
    "image",
    "images",
    "photo",
    "photos",
    "picture",
    "pictures",
    "convert",
    "converting",
    "converted",
];
pub const MATH_IMAGE_ACTION_KEYWORDS: &[&str] = TABLE_IMAGE_ACTION_KEYWORDS;
pub const HEADER_FOOTER_STRIP_ACTION_KEYWORDS: &[&str] = &[
    "제거", "삭제", "빼", "없애", "지워", "지우", "strip", "remove", "removing", "removed", "omit",
    "drop",
];
pub const PRESERVE_TERMS_ACTION_KEYWORDS: &[&str] = &[
    "유지",
    "원어",
    "원문 유지",
    "원문 표기",
    "원문 그대로",
    "preserve",
    "preserving",
    "preserved",
    "verbatim",
    "keep terms",
    "original term",
];
pub const STYLE_ACTION_KEYWORDS: &[&str] = &[
    "줄간격",
    "줄 간격",
    "행간",
    "글자 크기",
    "폰트 크기",
    "문단 간격",
    "여백",
    "제목 크기",
    "양쪽 정렬",
    "양쪽정렬",
    "왼쪽 정렬",
    "왼쪽정렬",
    "표 압축",
    "컴팩트 표",
    "line-height",
    "line height",
    "line spacing",
    "font-size",
    "font size",
    "paragraph spacing",
    "margin",
    "heading scale",
    "justify",
    "left align",
    "compact table",
];
pub const REVERT_HTML_ACTION_KEYWORDS: &[&str] =
    &["다시 표", "html", "되돌", "복원", "revert", "back to html"];
pub const REANALYZE_ACTION_KEYWORDS: &[&str] = &["다시 분석", "재분석", "reanalyze"];

fn normalize_apostrophes(s: &str) -> String {
    s.replace(['\u{2019}', '\u{2018}', '\u{02bc}', '\u{02b9}'], "'")
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PolarizedClause {
    pub text: String,
    pub contrastively_negated: bool,
}

fn find_ascii_phrase_word_boundary(haystack: &str, needle: &str) -> Option<usize> {
    let mut from = 0usize;
    while let Some(rel) = haystack[from..].find(needle) {
        let start = from + rel;
        let end = start + needle.len();
        let left_ok = haystack[..start]
            .chars()
            .next_back()
            .is_none_or(|c| !c.is_alphanumeric());
        let right_ok = haystack[end..]
            .chars()
            .next()
            .is_none_or(|c| !c.is_alphanumeric());
        if left_ok && right_ok {
            return Some(start);
        }
        from = end;
    }
    None
}

/// Re-join parenthetical English negations such as
/// `"don't, under any circumstances, convert tables to images"`
/// so the commas around the parenthetical do not detach the negation opener from the action.
fn rejoin_parenthetical_negations(sentence: &str) -> String {
    const OPENERS: &[&str] = &[
        "please don't",
        "please dont",
        "please do not",
        "please never",
        "don't",
        "dont",
        "do not",
        "does not",
        "did not",
        "never",
        "cannot",
        "can't",
        "cant",
        "shouldn't",
        "should not",
        "mustn't",
        "must not",
        "won't",
        "will not",
        "wouldn't",
        "would not",
        "couldn't",
        "could not",
    ];
    let trimmed = sentence.trim();
    if let Some(first_comma) = trimmed.find(',') {
        let prefix = trimmed[..first_comma].trim();
        if OPENERS.contains(&prefix) {
            let after_first = &trimmed[first_comma + 1..];
            if let Some(second_comma) = after_first.find(',') {
                let paren = after_first[..second_comma].trim();
                let rest = after_first[second_comma + 1..].trim();
                if !paren.is_empty() && !rest.is_empty() {
                    return format!("{prefix} {paren} {rest}");
                }
            }
        }
    }
    trimmed.to_string()
}

fn has_korean_strip_verb(s: &str) -> bool {
    s.contains("제거")
        || s.contains("삭제")
        || s.contains("빼")
        || s.contains("없애")
        || s.contains("지워")
        || s.contains("지우")
}

fn find_korean_contrastive_marker(segment: &str) -> Option<(usize, usize, &'static str)> {
    let mut best: Option<(usize, usize, &'static str)> = None;
    for marker in [
        "대신해서",
        "대신에",
        "대신",
        "말고요",
        "말고",
        "말구",
        "아니라",
        "아니고",
        "보다는",
        "보다",
        "빼고",
        "없이",
    ] {
        let mut from = 0usize;
        while let Some(rel) = segment[from..].find(marker) {
            let start = from + rel;
            let end = start + marker.len();
            let next_char = segment[end..].chars().next();
            let left_slice = segment[..start].trim();
            let right_ok = match marker {
                "말고요" | "말구" => {
                    next_char.is_none_or(|c| !is_hangul_char(c) && !c.is_alphanumeric())
                }
                "말고" => next_char
                    .is_none_or(|c| !is_hangul_char(c) && !c.is_alphanumeric() || c == '도'),
                "대신해서" | "대신에" | "아니고" | "빼고" | "없이" => {
                    next_char.is_none_or(|c| !is_hangul_char(c) && !c.is_alphanumeric())
                }
                "대신" => next_char
                    .is_none_or(|c| !is_hangul_char(c) && !c.is_alphanumeric() || c == '에'),
                // Avoid conditional "아니라면"
                "아니라" => next_char.is_none_or(|c| !is_hangul_char(c) && !c.is_alphanumeric()),
                // Only treat "보다"/"보다는" as contrastive when comparing against an action/object
                // (not style comparisons like "본문보다 크게").
                "보다는" | "보다" => {
                    next_char.is_none_or(|c| !is_hangul_char(c) && !c.is_alphanumeric())
                        && (left_slice.contains("이미지")
                            || left_slice.contains("사진")
                            || left_slice.contains("그림")
                            || left_slice.contains("캡처")
                            || left_slice.contains("수식")
                            || left_slice.contains("원어")
                            || left_slice.contains("원문")
                            || left_slice.contains("제거")
                            || left_slice.contains("삭제")
                            || left_slice.contains("바꾸")
                            || left_slice.contains("변환"))
                }
                _ => false,
            };
            if right_ok {
                if best.is_none_or(|(b_start, _, _)| start < b_start) {
                    best = Some((start, end, marker));
                }
                break;
            }
            from = end;
        }
    }
    best
}

fn split_neutral_clauses(segment: &str) -> Vec<String> {
    let mut parts: Vec<String> = vec![segment.to_string()];
    for ko_sep in [
        "그리고",
        "하지만",
        "그러나",
        "남겨두고",
        "남겨 두고",
        "유지하고",
        "유지하며",
        "놔두고",
        "놔 두고",
        "내버려두고",
        "내버려 두고",
    ] {
        let mut next = Vec::new();
        for p in parts {
            for sub in p.split(ko_sep) {
                next.push(sub.to_string());
            }
        }
        parts = next;
    }
    for word_sep in ["however", "but", "and"] {
        let mut next = Vec::new();
        for p in parts {
            let mut rest = p.as_str();
            let mut pushed_any = false;
            while let Some(rel) = find_ascii_phrase_word_boundary(rest, word_sep) {
                let end = rel + word_sep.len();
                next.push(rest[..rel].to_string());
                rest = &rest[end..];
                pushed_any = true;
            }
            if pushed_any || !rest.is_empty() {
                next.push(rest.to_string());
            }
        }
        parts = next;
    }
    parts
        .into_iter()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect()
}

fn split_korean_contrastive(segment: &str, out: &mut Vec<PolarizedClause>) {
    let trimmed = segment.trim();
    if trimmed.is_empty() {
        return;
    }
    if let Some((pos, end, marker)) = find_korean_contrastive_marker(trimmed) {
        let left = trimmed[..pos].trim();
        let right = trimmed[end..].trim();
        // Protective discarding phrasing: "머리글과 바닥글은 남기지 말고 제거해줘"
        // ("don't leave headers/footers, remove them") keeps subject + remove verb together.
        if marker == "말고"
            && left.ends_with("남기지")
            && has_korean_strip_verb(right)
            && !has_korean_strip_verb(left)
            && !left.contains("이미지")
            && !left.contains("사진")
            && !left.contains("그림")
            && !left.contains("캡처")
            && !left.contains("원어")
            && !left.contains("원문")
        {
            let stem = left.trim_end_matches("남기지").trim();
            let combined = format!("{stem} {right}");
            split_korean_contrastive(&combined, out);
            return;
        }
        if !left.is_empty() {
            out.push(PolarizedClause {
                text: left.to_string(),
                contrastively_negated: true,
            });
        }
        if !right.is_empty() {
            split_korean_contrastive(right, out);
        }
        return;
    }
    for leaf in split_neutral_clauses(trimmed) {
        out.push(PolarizedClause {
            text: leaf,
            contrastively_negated: false,
        });
    }
}

fn split_sentence_polarized(sentence: &str, out: &mut Vec<PolarizedClause>) {
    let rejoined = rejoin_parenthetical_negations(sentence);
    let trimmed = rejoined.trim();
    if trimmed.is_empty() {
        return;
    }

    // Handle English contrastive "instead of X" / "rather than X" BEFORE comma splitting so
    // sentence-initial "Instead of images, keep tables as text" marks ONLY "images" negated
    // and "keep tables as text" positive.
    let mut en_best: Option<(usize, usize)> = None;
    for marker in ["instead of", "rather than"] {
        if let Some(pos) = find_ascii_phrase_word_boundary(trimmed, marker)
            && en_best.is_none_or(|(b_pos, _)| pos < b_pos)
        {
            en_best = Some((pos, pos + marker.len()));
        }
    }
    // Also handle "prefer/choose/use/keep <Y> over <X>" (e.g. "Prefer text over images for tables")
    // where `<X>` after "over" is the rejected option.
    if en_best.is_none()
        && let Some(pos) = find_ascii_phrase_word_boundary(trimmed, "over")
    {
        let left = trimmed[..pos].trim();
        if has_ascii_word(left, "prefer")
            || has_ascii_word(left, "choose")
            || has_ascii_word(left, "use")
            || has_ascii_word(left, "keep")
            || has_ascii_word(left, "favor")
            || has_ascii_word(left, "favour")
        {
            en_best = Some((pos, pos + "over".len()));
        }
    }
    if let Some((pos, end)) = en_best {
        let left = trimmed[..pos].trim();
        let rest = trimmed[end..].trim();
        if !left.is_empty() {
            split_sentence_polarized(left, out);
        }
        if let Some(comma_idx) = rest.find(',') {
            let neg_part = rest[..comma_idx].trim();
            let pos_after = rest[comma_idx + 1..].trim();
            if !neg_part.is_empty() {
                out.push(PolarizedClause {
                    text: neg_part.to_string(),
                    contrastively_negated: true,
                });
            }
            if !pos_after.is_empty() {
                split_sentence_polarized(pos_after, out);
            }
        } else if !rest.is_empty() {
            out.push(PolarizedClause {
                text: rest.to_string(),
                contrastively_negated: true,
            });
        }
        return;
    }

    // Split remaining commas, then process Korean contrastive markers inside each comma segment.
    for comma_part in trimmed.split(',') {
        split_korean_contrastive(comma_part, out);
    }
}

/// Parse an instruction into polarity-tagged clauses, preserving which side of contrastive
/// constructions (`X 말고 Y`, `X 대신 Y`, `X 아니라 Y`, `instead of X`, `rather than X`) is
/// negated vs positive, and re-joining parenthetical English negations.
pub(crate) fn parse_polarized_clauses(text: &str) -> Vec<PolarizedClause> {
    let lower_norm = normalize_apostrophes(&text.to_lowercase());
    let mut out = Vec::new();
    for sentence in lower_norm.split(['.', ';', '\n', '!', '?']) {
        split_sentence_polarized(sentence, &mut out);
    }
    out
}

fn clause_mentions_keyword(clause: &str, keyword: &str) -> bool {
    if keyword.is_ascii() {
        if keyword.contains(' ') || keyword.contains('-') {
            clause.contains(keyword)
        } else {
            has_ascii_word(clause, keyword)
        }
    } else {
        clause.contains(keyword)
    }
}

fn mask_protective_qualifiers(clause: &str) -> String {
    let mut cleaned = clause.to_string();
    const DAMAGE_STEMS: &[&str] = &[
        "망가지지",
        "흐트러지지",
        "이상하지",
        "깨지지",
        "잘리지",
        "끊기지",
        "틀어지지",
        "무너지지",
        "뭉개지지",
        "흐려지지",
        "누락되지",
        "사라지지",
        "훼손되지",
        "바뀌지",
        "변하지",
    ];
    for stem in DAMAGE_STEMS {
        for tail in [" 않게", " 않도록", " 않고", " 않", "않게", "않도록", "않고"] {
            let pat = format!("{stem}{tail}");
            if cleaned.contains(&pat) {
                cleaned = cleaned.replace(&pat, " ");
            }
        }
    }
    for benign in [
        "안 보여",
        "안 보이",
        "안보여",
        "안보이",
        "남기지 말고",
        "남기지 않고",
        "남기지 않게",
        "남기지 않도록",
        "번역하지 않고",
        "번역하지 않게",
        "번역하지 않도록",
    ] {
        if cleaned.contains(benign) {
            cleaned = cleaned.replace(benign, " ");
        }
    }
    cleaned
}

/// Detect genuine Korean verb-negation patterns `~지 마` / `~진 마` / `~지 말` while rejecting
/// cross-word false matches like `"표 이미[지 마]지막 페이지까지"`, `"페이지 마"`, `"까지 마"`.
fn has_korean_ji_ma_negation(clause: &str) -> bool {
    const NON_VERB_JI_PREFIXES: &[&str] = &["이미", "페이", "까", "표", "용", "잡", "편", "단"];
    for pat in ["지 마", "지마", "진 마", "진마"] {
        let mut from = 0usize;
        while let Some(rel) = clause[from..].find(pat) {
            let start = from + rel;
            let end = start + pat.len();
            let before = &clause[..start];
            let after = &clause[end..];
            let is_noun_ji = NON_VERB_JI_PREFIXES
                .iter()
                .any(|pref| before.ends_with(pref));
            let next_char = after.chars().next();
            // Reject "마지..." (e.g. "마지막") and require a valid verb ending / boundary after "마".
            let valid_after_ma = next_char.is_none_or(|c| {
                !is_hangul_char(c) && !c.is_alphanumeric()
                    || matches!(c, '세' | '십' | '시' | '라' | '요' | '아' | '고')
            });
            if !is_noun_ji && valid_after_ma {
                return true;
            }
            from = end;
        }
    }
    for pat in ["지 말", "지말", "진 말", "진말"] {
        let mut from = 0usize;
        while let Some(rel) = clause[from..].find(pat) {
            let start = from + rel;
            let end = start + pat.len();
            let before = &clause[..start];
            let after = &clause[end..];
            let is_noun_ji = NON_VERB_JI_PREFIXES
                .iter()
                .any(|pref| before.ends_with(pref));
            let next_char = after.chars().next();
            let valid_after_mal = next_char.is_none_or(|c| {
                !is_hangul_char(c) && !c.is_alphanumeric()
                    || matches!(c, '고' | '아' | '라' | '기' | '자' | '것' | '게')
            });
            if !is_noun_ji && valid_after_mal {
                return true;
            }
            from = end;
        }
    }
    false
}

fn has_korean_an_negation_compound(clause: &str) -> bool {
    const AN_COMPOUNDS: &[&str] = &[
        "안 돼", "안돼", "안 됨", "안됨", "안 바", "안바", "안 만", "안만", "안 넣", "안넣",
        "안 하", "안하", "안 해", "안해", "안 할", "안할", "안 쓰", "안쓰", "안 변", "안변",
        "안 제", "안제", "안 삭", "안삭", "안 지", "안지", "안 건", "안건", "안 유", "안유",
        "안 남", "안남", "안 빼", "안빼", "안 없", "안없",
    ];
    for pat in AN_COMPOUNDS {
        let mut from = 0usize;
        while let Some(rel) = clause[from..].find(pat) {
            let start = from + rel;
            let left_ok = clause[..start]
                .chars()
                .next_back()
                .is_none_or(|c| !is_hangul_char(c) && !c.is_alphanumeric());
            if left_ok {
                return true;
            }
            from = start + pat.len();
        }
    }
    false
}

pub(crate) fn clause_has_negation_cue(clause: &str, action_keywords: &[&str]) -> bool {
    // Handle English "without <tail>": only negate when `<tail>` mentions the action itself
    // (so "Convert tables to images without changing the text" stays positive).
    let mut target = clause.to_string();
    if let Some(idx) = find_ascii_phrase_word_boundary(&target, "without") {
        let tail = &target[idx + "without".len()..];
        if action_keywords
            .iter()
            .any(|kw| clause_mentions_keyword(tail, kw))
        {
            return true;
        }
        target.truncate(idx);
    }

    if !action_keywords
        .iter()
        .any(|kw| clause_mentions_keyword(&target, kw))
    {
        return false;
    }

    let cleaned = mask_protective_qualifiers(&target);

    if has_korean_ji_ma_negation(&cleaned) || has_korean_an_negation_compound(&cleaned) {
        return true;
    }

    for ko in [
        "하지 않",
        "하지않",
        "하지 마",
        "하지마",
        "하지 말",
        "하지말",
        "하지 못",
        "하지못",
        "하지는",
        "하진",
        "말아",
        "말 것",
        "말것",
        "지 않",
        "않아",
        "바꾸면 안",
        "만들면 안",
        "변환하면 안",
        "하면 안",
        "삭제하면 안",
        "제거하면 안",
        "빼면 안",
        "없애면 안",
        "지우면 안",
        "유지하면 안",
        "바꾸지",
        "바꾸진",
        "만들지",
        "만들진",
        "변환하지",
        "변환하진",
        "삭제하지",
        "삭제하진",
        "제거하지",
        "제거하진",
        "유지하지",
        "유지하진",
        "빼지",
        "빼진",
        "없애지",
        "지우지",
        "건드리지",
        "사양할",
        "사양합",
        "사양하",
        "사양해",
        "필요 없",
        "필요없",
        "취소",
        "금지",
        "제외",
    ] {
        if cleaned.contains(ko) {
            return true;
        }
    }
    // English contractions (`don't`, `shouldn't`, `can't`, `won't`, etc.) and negation words.
    if cleaned.contains("n't") {
        return true;
    }
    for en in [
        "dont",
        "cannot",
        "cant",
        "do not",
        "does not",
        "did not",
        "should not",
        "must not",
        "will not",
        "would not",
        "could not",
        "never",
        "not",
        "no",
        "avoid",
        "stop",
        "skip",
        "cancel",
        "leave",
    ] {
        if en.contains(' ') {
            if cleaned.contains(en) {
                return true;
            }
        } else if has_ascii_word(&cleaned, en) {
            return true;
        }
    }
    if has_ascii_word(&cleaned, "keep") {
        let is_positive_image_keep = cleaned.contains("as image")
            || cleaned.contains("as images")
            || cleaned.contains("as photo")
            || cleaned.contains("as photos")
            || cleaned.contains("as picture")
            || cleaned.contains("as pictures");
        if !is_positive_image_keep
            && (cleaned.contains("as html")
                || cleaned.contains("as text")
                || cleaned.contains("intact")
                || cleaned.contains("unchanged")
                || cleaned.contains("as-is")
                || cleaned.contains("as is"))
        {
            return true;
        }
    }
    false
}

/// Clause-aware & contrastive negation guard: returns `true` when any contrastive-negated clause
/// mentions one of `action_keywords` OR any positive clause contains a negation cue targeting
/// `action_keywords`.
pub fn is_action_negated(text: &str, action_keywords: &[&str]) -> bool {
    for clause in parse_polarized_clauses(text) {
        if clause.contrastively_negated {
            if action_keywords
                .iter()
                .any(|kw| clause_mentions_keyword(&clause.text, kw))
            {
                return true;
            }
        } else if clause_has_negation_cue(&clause.text, action_keywords) {
            return true;
        }
    }
    false
}

pub(crate) fn has_image_cue(lower: &str) -> bool {
    lower.contains("사진")
        || lower.contains("이미지")
        || lower.contains("그림")
        || lower.contains("캡처")
        || has_ascii_word(lower, "image")
        || has_ascii_word(lower, "images")
        || has_ascii_word(lower, "photo")
        || has_ascii_word(lower, "photos")
        || has_ascii_word(lower, "picture")
        || has_ascii_word(lower, "pictures")
}

pub(crate) fn has_strip_cue(lower: &str) -> bool {
    lower.contains("제거")
        || lower.contains("삭제")
        || lower.contains("빼")
        || has_ascii_word(lower, "strip")
        || has_ascii_word(lower, "remove")
        || has_ascii_word(lower, "omit")
        || has_ascii_word(lower, "drop")
}

/// Returns `true` when `text` has at least one positive (non-negated) clause containing BOTH
/// a page header/footer mention AND a remove/strip verb (preventing cross-clause false matches
/// like `"머리글은 남겨두고 각주만 삭제해줘"` or `"Keep headers, remove footnotes"`).
pub(crate) fn has_positive_header_footer_strip_clause(text: &str) -> bool {
    parse_polarized_clauses(text).iter().any(|c| {
        !c.contrastively_negated
            && is_page_header_footer_mention(&c.text)
            && has_strip_cue(&c.text)
            && !clause_has_negation_cue(&c.text, HEADER_FOOTER_STRIP_ACTION_KEYWORDS)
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
    let clauses = parse_polarized_clauses(instruction);
    let has_table = mentions_table_word(&lower);
    let has_positive_image_cue = clauses.iter().any(|c| {
        !c.contrastively_negated
            && has_image_cue(&c.text)
            && !clause_has_negation_cue(&c.text, TABLE_IMAGE_ACTION_KEYWORDS)
    });
    let wants_html_revert = clauses.iter().any(|c| {
        !c.contrastively_negated
            && (c.text.contains("html") || c.text.contains("텍스트 표"))
            && !clause_has_negation_cue(&c.text, REVERT_HTML_ACTION_KEYWORDS)
    });
    let has_math = lower.contains("수식")
        || has_ascii_word(&lower, "formula")
        || has_ascii_word(&lower, "formulas")
        || has_ascii_word(&lower, "equation")
        || has_ascii_word(&lower, "equations")
        || has_ascii_word(&lower, "math");
    let has_hf = is_page_header_footer_mention(&lower);

    if has_table
        && has_positive_image_cue
        && !wants_html_revert
        && !is_action_negated(instruction, TABLE_IMAGE_ACTION_KEYWORDS)
    {
        return (RuleCategory::Table, RuleAction::TablesAsImages);
    }

    if has_math
        && has_positive_image_cue
        && !is_action_negated(instruction, MATH_IMAGE_ACTION_KEYWORDS)
    {
        return (RuleCategory::Math, RuleAction::MathAsImages);
    }

    if has_positive_header_footer_strip_clause(instruction)
        && !is_action_negated(instruction, HEADER_FOOTER_STRIP_ACTION_KEYWORDS)
    {
        return (RuleCategory::HeaderFooter, RuleAction::StripHeadersFooters);
    }

    let has_positive_preserve_term = clauses.iter().any(|c| {
        !c.contrastively_negated
            && (c.text.contains("원어")
                || c.text.contains("원문 유지")
                || c.text.contains("원문 표기")
                || c.text.contains("원문 그대로")
                || c.text.contains("번역하지")
                || c.text.contains("고유명사")
                || c.text.contains("전문용어")
                || c.text.contains("original term")
                || c.text.contains("preserve")
                || c.text.contains("verbatim")
                || c.text.contains("keep terms"))
            && !clause_has_negation_cue(&c.text, PRESERVE_TERMS_ACTION_KEYWORDS)
    });
    if has_positive_preserve_term && !is_action_negated(instruction, PRESERVE_TERMS_ACTION_KEYWORDS)
    {
        let terms = extract_quoted_terms(instruction);
        return (
            RuleCategory::Terminology,
            RuleAction::PreserveOriginalTerms { terms },
        );
    }

    if !is_action_negated(instruction, STYLE_ACTION_KEYWORDS)
        && let Some(overrides) = parse_style_overrides_from_text(instruction)
    {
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
        } else if lower.contains("각주") || lower.contains("footnote") || lower.contains("레이아웃")
        {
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
    let mut total_chars = 0usize;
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
                let t_chars = t.chars().count();
                if !t.is_empty()
                    && t_chars <= 80
                    && !terms.iter().any(|x| x == t)
                    && terms.len() < MAX_PRESERVED_TERMS
                    && total_chars.saturating_add(t_chars) <= MAX_PRESERVED_TERMS_TOTAL_CHARS
                {
                    total_chars += t_chars;
                    terms.push(t.to_string());
                }
                i = j + 1;
                continue;
            }
        }
        i += 1;
    }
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
    if let Some(v) = extract_number_after(&["글자 크기", "폰트 크기", "font-size", "font size"])
    {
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
    if lower.contains("양쪽 정렬") || lower.contains("양쪽정렬") || lower.contains("justify")
    {
        ov.text_align = Some(StyleTextAlign::Justify);
    } else if lower.contains("왼쪽 정렬")
        || lower.contains("왼쪽정렬")
        || lower.contains("left align")
    {
        ov.text_align = Some(StyleTextAlign::Start);
    }
    if lower.contains("표 압축") || lower.contains("컴팩트 표") || lower.contains("compact table")
    {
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

    #[test]
    fn r3_contrastive_parenthetical_locality_and_positive_intent_matrix() {
        // All P0 contrastive, parenthetical, and object-action locality phrases MUST stay CustomPrompt.
        let p0_must_not_trigger = [
            "표는 이미지 말고 텍스트로 넣어줘",
            "표는 사진 말고 글자 표로 해줘",
            "표는 이미지 변환 말고 그대로 둬",
            "표 이미지 말고 텍스트",
            "표는 이미지 말고 텍스트로 해줘",
            "표는 이미지 말고 그대로 둬",
            "Keep tables as text instead of images",
            "Instead of images, keep tables as text",
            "머리글은 삭제 말고 유지해줘",
            "머리글 제거 말고 그대로 둬",
            "머리글은 남겨두고 각주만 삭제해줘",
            "Keep headers, remove footnotes",
            "수식은 이미지 말고 LaTeX로 해줘",
            "원어 유지 말고 번역해줘",
            "Don't, under any circumstances, convert tables to images",
            "표를 이미지로 만드는 대신 텍스트로 유지해줘",
            "표를 이미지로 바꾸는 대신 텍스트로 둬",
            "표는 이미지가 아니라 텍스트로 넣어줘",
            "표는 이미지가 아니라 텍스트로 해줘",
            "Use text rather than images for tables",
            "Tables as text rather than images",
        ];
        for text in p0_must_not_trigger {
            let (_, act) = infer_rule_action_and_category(text, None, None);
            assert_eq!(
                act,
                RuleAction::CustomPrompt,
                "P0 contrastive/locality phrase must NOT trigger structured action: {text}"
            );
        }

        // All 12 R2 negated variants remain CustomPrompt.
        let r2_negated = [
            "표는 이미지로 바꾸면 안돼",
            "표는 이미지로 바꾸진 마",
            "표는 이미지로 안바꿔도 돼",
            "표 이미지 변환 취소해줘",
            "표는 이미지로 만들면 안돼",
            "표를 이미지로 하면 안됨",
            "표 이미지 변환은 사양할게",
            "표를 이미지로 바꿀 필요 없어",
            "Don\u{2019}t convert tables to images",
            "Tables shouldn't be converted to images",
            "You can't convert tables to images",
            "I cannot convert tables to images",
        ];
        for text in r2_negated {
            let (_, act) = infer_rule_action_and_category(text, None, None);
            assert_eq!(
                act,
                RuleAction::CustomPrompt,
                "R2 negated phrase must remain CustomPrompt: {text}"
            );
        }

        // Required positive phrases (including P1-1 fixes) + 6 extra positive phrases.
        let positive_cases = [
            (
                "표가 깨지지 않게 이미지로 바꿔줘",
                RuleAction::TablesAsImages,
            ),
            (
                "표가 망가지지 않게 사진으로 변환해줘",
                RuleAction::TablesAsImages,
            ),
            (
                "원본 레이아웃을 살려서 표는 이미지로",
                RuleAction::TablesAsImages,
            ),
            (
                "표 모양 그대로 두고 이미지로 넣어줘",
                RuleAction::TablesAsImages,
            ),
            (
                "표는 글자가 잘리지 않고 보이게 이미지로",
                RuleAction::TablesAsImages,
            ),
            (
                "Convert tables to images without changing the text",
                RuleAction::TablesAsImages,
            ),
            (
                "Convert tables to images without losing layout",
                RuleAction::TablesAsImages,
            ),
            (
                "Instead of raw text, keep tables as images",
                RuleAction::TablesAsImages,
            ),
            (
                "Don't leave tables as broken HTML; convert tables to images",
                RuleAction::TablesAsImages,
            ),
            (
                "Tables are not rendering well, convert them to images",
                RuleAction::TablesAsImages,
            ),
            ("표가 안 보여서 이미지로 바꿔줘", RuleAction::TablesAsImages),
            (
                "표가 복잡하지만 이미지로 바꿔줘",
                RuleAction::TablesAsImages,
            ),
            ("제품 사양 표는 이미지로 바꿔줘", RuleAction::TablesAsImages),
            (
                "표가 흐트러지지 않게 이미지로 바꿔줘",
                RuleAction::TablesAsImages,
            ),
            (
                "표가 이상하지 않게 이미지로 바꿔줘",
                RuleAction::TablesAsImages,
            ),
            (
                "표 이미지 마지막 페이지까지 넣어줘",
                RuleAction::TablesAsImages,
            ),
            ("수식이 깨지지 않도록 이미지로", RuleAction::MathAsImages),
            (
                "머리글과 바닥글은 남기지 말고 제거해줘",
                RuleAction::StripHeadersFooters,
            ),
            (
                "Remove headers and footers, not the footnotes",
                RuleAction::StripHeadersFooters,
            ),
        ];
        for (text, expected) in positive_cases {
            let (_, act) = infer_rule_action_and_category(text, None, None);
            assert_eq!(
                act, expected,
                "positive phrase wrongly blocked or misclassified: {text}"
            );
        }

        // R4 extra colloquial Korean & English contrast phrases must NEVER invert to TablesAsImages.
        for text in [
            "표는 이미지 아니고 텍스트로 넣어줘",
            "표는 이미지보다 텍스트로 넣어줘",
            "표를 사진으로 바꾸기보다는 텍스트로 둬",
            "표는 이미지 빼고 텍스트로 넣어줘",
            "표는 이미지 없이 텍스트로 넣어줘",
            "표는 이미지 말구 텍스트로 넣어줘",
            "표는 이미지 말고요 텍스트로 넣어주세요",
            "표는 이미지 대신해서 텍스트로 넣어줘",
            "Prefer text over images for tables",
        ] {
            let (_, act) = infer_rule_action_and_category(text, None, None);
            assert_eq!(
                act,
                RuleAction::CustomPrompt,
                "R4 extra contrast phrase must stay CustomPrompt: {text}"
            );
        }
    }
}
