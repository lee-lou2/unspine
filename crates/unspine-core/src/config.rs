use serde::{Deserialize, Serialize};
use std::path::Path;

use crate::error::AppError;
use crate::rules::RuleSet;

pub const USER_AGENT: &str = concat!(
    "unspine/",
    env!("CARGO_PKG_VERSION"),
    " (+https://github.com/lee-lou2/unspine)"
);

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum Preset {
    Fast,
    #[default]
    Balanced,
    MaxAccuracy,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum HitlMode {
    Auto,
    AskOnUncertain,
    AlwaysReviewComplex,
    #[default]
    #[serde(alias = "review-later")]
    ReviewLater,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum ReaderProfile {
    #[default]
    Universal,
    KindleFriendly,
    StrictEpub3,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum PhotoCodec {
    #[default]
    Jpeg,
    Webp,
}

pub const DEFAULT_VISION_INPUT_USD_PER_1M: f64 = 0.15;
pub const DEFAULT_VISION_OUTPUT_USD_PER_1M: f64 = 0.60;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct VisionConfig {
    pub base_url: String,
    pub model: String,
    #[serde(skip_serializing)]
    pub api_key: Option<String>,
    pub reasoning_effort: Option<String>,
    pub max_tokens: u32,
    pub max_tokens_ceiling: u32,
    pub concurrency: usize,
    pub timeout_secs: u64,
    pub input_usd_per_1m: f64,
    pub output_usd_per_1m: f64,
}

impl Default for VisionConfig {
    fn default() -> Self {
        Self {
            base_url: "https://api.meta.ai/v1".into(),
            model: "muse-ember-1.1".into(),
            api_key: None,
            reasoning_effort: Some("low".into()),
            max_tokens: 6144,
            max_tokens_ceiling: 24576,
            concurrency: 6,
            timeout_secs: 120,
            input_usd_per_1m: DEFAULT_VISION_INPUT_USD_PER_1M,
            output_usd_per_1m: DEFAULT_VISION_OUTPUT_USD_PER_1M,
        }
    }
}

impl VisionConfig {
    /// Look up canonical `(input_usd_per_1m, output_usd_per_1m)` rates by bare model suffix
    /// (stripping any provider/account `prefix/`). Never hardcodes any proxy prefix.
    pub fn known_model_rates(model: &str) -> Option<(f64, f64)> {
        let suffix = model
            .trim()
            .rsplit_once('/')
            .map_or(model.trim(), |(_, tail)| tail.trim());
        match suffix {
            "muse-ember-1.1" | "ember-1.1" => Some((0.15, 0.60)),
            "muse-spark-1.3" | "spark-1.3" => Some((0.35, 1.40)),
            "muse-wonder-1.0" | "wonder-1.0" => Some((1.50, 6.00)),
            "muse-wonder-full-1.0" | "wonder-full-1.0" => Some((3.00, 12.00)),
            _ => None,
        }
    }

    /// Returns `true` when both token cost rates are still at the default baseline (`0.15 / 0.60`).
    pub fn has_default_rates(&self) -> bool {
        (self.input_usd_per_1m - DEFAULT_VISION_INPUT_USD_PER_1M).abs() < 1e-12
            && (self.output_usd_per_1m - DEFAULT_VISION_OUTPUT_USD_PER_1M).abs() < 1e-12
    }

    /// Returns `true` when rates match either the baseline default or the known rates for `model`.
    pub fn rates_match_model_default(&self, model: &str) -> bool {
        self.has_default_rates()
            || Self::known_model_rates(model).is_some_and(|(in_r, out_r)| {
                (self.input_usd_per_1m - in_r).abs() < 1e-12
                    && (self.output_usd_per_1m - out_r).abs() < 1e-12
            })
    }

    /// Effective `(input_usd_per_1m, output_usd_per_1m)` rates for cost estimation:
    /// preserves any explicit non-default rate override, and otherwise selects exact rates by
    /// bare model suffix (`muse-spark-1.3`, `muse-wonder-1.0`, `muse-wonder-full-1.0`, `muse-ember-1.1`).
    pub fn effective_rates(&self) -> (f64, f64) {
        if self.has_default_rates()
            && let Some(rates) = Self::known_model_rates(&self.model)
        {
            return rates;
        }
        (self.input_usd_per_1m, self.output_usd_per_1m)
    }

    /// Update `input_usd_per_1m` and `output_usd_per_1m` from `self.model` when rates have not
    /// been explicitly customized away from `prev_model`'s defaults.
    pub fn sync_default_rates_for_model(&mut self, prev_model: &str) {
        if self.rates_match_model_default(prev_model)
            && let Some((in_rate, out_rate)) = Self::known_model_rates(&self.model)
        {
            self.input_usd_per_1m = in_rate;
            self.output_usd_per_1m = out_rate;
        }
    }

    /// Estimate USD cost for `input_tokens` + `output_tokens` using model-aware rates.
    pub fn estimate_cost_usd(&self, input_tokens: u64, output_tokens: u64) -> f64 {
        let (in_rate, out_rate) = self.effective_rates();
        (input_tokens as f64 / 1_000_000.0) * in_rate.max(0.0)
            + (output_tokens as f64 / 1_000_000.0) * out_rate.max(0.0)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EpubConfig {
    pub reader_profile: ReaderProfile,
    pub horizontalize_vertical: bool,
    pub photo_codec: PhotoCodec,
    pub emit_page_list: bool,
    pub emit_ncx: bool,
    pub emit_ruby_rb: bool,
}

impl Default for EpubConfig {
    fn default() -> Self {
        Self {
            reader_profile: ReaderProfile::Universal,
            horizontalize_vertical: false,
            photo_codec: PhotoCodec::Jpeg,
            emit_page_list: true,
            emit_ncx: true,
            emit_ruby_rb: true,
        }
    }
}

fn default_max_cost_usd_cap() -> f64 {
    2.0
}
fn default_daily_budget_usd() -> f64 {
    10.0
}
fn default_ip_max_jobs_per_day() -> u32 {
    10
}
fn default_ip_max_free_jobs_per_day() -> u32 {
    20
}
fn default_ip_max_concurrent_jobs() -> u32 {
    1
}
fn default_max_concurrent_jobs() -> u32 {
    2
}
fn default_max_upload_mb() -> u64 {
    25
}
fn default_max_pages_per_pdf() -> u32 {
    80
}
fn default_max_files_per_upload() -> usize {
    3
}
fn default_job_ttl_secs() -> u64 {
    3600
}
fn default_max_pause_secs() -> u64 {
    300
}
fn default_chat_max_turns_per_job() -> u32 {
    20
}
fn default_chat_max_turns_per_day() -> u32 {
    40
}
fn default_chat_max_message_chars() -> usize {
    2000
}
fn default_chat_max_cost_usd_per_job() -> f64 {
    0.25
}
fn default_max_active_rules() -> usize {
    20
}
fn default_max_rule_chars() -> usize {
    300
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServerConfig {
    pub host: String,
    pub port: u16,
    pub data_dir: String,
    /// Server-enforced ceiling on per-job `max_cost_usd` (requests cannot exceed this).
    #[serde(default = "default_max_cost_usd_cap")]
    pub max_cost_usd_cap: f64,
    /// Server-wide daily UTC API budget in USD (`0.0` disables daily budget enforcement).
    #[serde(default = "default_daily_budget_usd")]
    pub daily_budget_usd: f64,
    /// Maximum conversion jobs accepted per client IP per UTC day (`0` = unlimited).
    #[serde(default = "default_ip_max_jobs_per_day")]
    pub ip_max_jobs_per_day: u32,
    /// Maximum zero-cost (sample replay / dry-run) jobs accepted per client IP per UTC day (`0` = unlimited).
    #[serde(default = "default_ip_max_free_jobs_per_day")]
    pub ip_max_free_jobs_per_day: u32,
    /// Maximum simultaneous active jobs per client IP (`0` = unlimited).
    #[serde(default = "default_ip_max_concurrent_jobs")]
    pub ip_max_concurrent_jobs: u32,
    /// Maximum simultaneous active jobs across the entire server (`0` = unlimited).
    #[serde(default = "default_max_concurrent_jobs")]
    pub max_concurrent_jobs: u32,
    /// Maximum single uploaded PDF size in MiB.
    #[serde(default = "default_max_upload_mb")]
    pub max_upload_mb: u64,
    /// Maximum page count per uploaded PDF (`0` = unlimited).
    #[serde(default = "default_max_pages_per_pdf")]
    pub max_pages_per_pdf: u32,
    /// Maximum number of PDFs allowed in a single multipart upload batch.
    #[serde(default = "default_max_files_per_upload")]
    pub max_files_per_upload: usize,
    /// Completed/failed job retention in seconds before automatic cleanup (`0` = disabled).
    #[serde(default = "default_job_ttl_secs")]
    pub job_ttl_secs: u64,
    /// Hard maximum duration (in seconds) a job may remain paused before auto-cancelling
    /// and releasing its concurrency slot (clamped to `>= 1`).
    #[serde(default = "default_max_pause_secs")]
    pub max_pause_secs: u64,
    /// Trust `CF-Connecting-IP` / `X-Forwarded-For` ONLY when peer is a private/loopback proxy.
    #[serde(default)]
    pub trust_proxy_headers: bool,
    /// When true, blocks clients from modifying server provider URLs/keys via `PUT /api/config`.
    #[serde(default)]
    pub public_mode: bool,
    /// Maximum conversational edit turns allowed per job (`0` = unlimited in local mode).
    #[serde(default = "default_chat_max_turns_per_job")]
    pub chat_max_turns_per_job: u32,
    /// Maximum conversational edit turns allowed per visitor per UTC day.
    #[serde(default = "default_chat_max_turns_per_day")]
    pub chat_max_turns_per_day: u32,
    /// Maximum characters accepted in a single chat message.
    #[serde(default = "default_chat_max_message_chars")]
    pub chat_max_message_chars: usize,
    /// Maximum cumulative chat edit spend (USD) allowed per job.
    #[serde(default = "default_chat_max_cost_usd_per_job")]
    pub chat_max_cost_usd_per_job: f64,
    /// Maximum active conversion rules accepted per user/session.
    #[serde(default = "default_max_active_rules")]
    pub max_active_rules: usize,
    /// Maximum Unicode scalar characters allowed in a rule title or instruction.
    #[serde(default = "default_max_rule_chars")]
    pub max_rule_chars: usize,
}

pub fn default_cache_dir() -> String {
    #[cfg(target_os = "macos")]
    {
        if let Ok(home) = std::env::var("HOME")
            && !home.trim().is_empty()
        {
            return format!("{home}/Library/Caches/unspine");
        }
    }
    #[cfg(target_os = "windows")]
    {
        if let Ok(local) = std::env::var("LOCALAPPDATA")
            && !local.trim().is_empty()
        {
            return format!("{local}\\unspine\\cache");
        }
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        if let Ok(xdg) = std::env::var("XDG_CACHE_HOME")
            && !xdg.trim().is_empty()
        {
            return format!("{xdg}/unspine");
        }
        if let Ok(home) = std::env::var("HOME")
            && !home.trim().is_empty()
        {
            return format!("{home}/.cache/unspine");
        }
    }
    std::env::temp_dir()
        .join("unspine-cache")
        .to_string_lossy()
        .into_owned()
}

pub fn default_data_dir() -> String {
    #[cfg(target_os = "macos")]
    {
        if let Ok(home) = std::env::var("HOME")
            && !home.trim().is_empty()
        {
            return format!("{home}/Library/Application Support/unspine/jobs");
        }
    }
    #[cfg(target_os = "windows")]
    {
        if let Ok(local) = std::env::var("LOCALAPPDATA")
            && !local.trim().is_empty()
        {
            return format!("{local}\\unspine\\jobs");
        }
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        if let Ok(xdg) = std::env::var("XDG_DATA_HOME")
            && !xdg.trim().is_empty()
        {
            return format!("{xdg}/unspine/jobs");
        }
        if let Ok(home) = std::env::var("HOME")
            && !home.trim().is_empty()
        {
            return format!("{home}/.local/share/unspine/jobs");
        }
    }
    std::env::temp_dir()
        .join("unspine-jobs")
        .to_string_lossy()
        .into_owned()
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            host: "127.0.0.1".into(),
            port: 8787,
            data_dir: default_data_dir(),
            max_cost_usd_cap: default_max_cost_usd_cap(),
            daily_budget_usd: default_daily_budget_usd(),
            ip_max_jobs_per_day: default_ip_max_jobs_per_day(),
            ip_max_free_jobs_per_day: default_ip_max_free_jobs_per_day(),
            ip_max_concurrent_jobs: default_ip_max_concurrent_jobs(),
            max_concurrent_jobs: default_max_concurrent_jobs(),
            max_upload_mb: default_max_upload_mb(),
            max_pages_per_pdf: default_max_pages_per_pdf(),
            max_files_per_upload: default_max_files_per_upload(),
            job_ttl_secs: default_job_ttl_secs(),
            max_pause_secs: default_max_pause_secs(),
            trust_proxy_headers: false,
            public_mode: false,
            chat_max_turns_per_job: default_chat_max_turns_per_job(),
            chat_max_turns_per_day: default_chat_max_turns_per_day(),
            chat_max_message_chars: default_chat_max_message_chars(),
            chat_max_cost_usd_per_job: default_chat_max_cost_usd_per_job(),
            max_active_rules: default_max_active_rules(),
            max_rule_chars: default_max_rule_chars(),
        }
    }
}

fn default_render_timeout_secs() -> u64 {
    60
}
fn default_pdftotext_timeout_secs() -> u64 {
    20
}
fn default_pdfinfo_timeout_secs() -> u64 {
    15
}
fn default_max_job_wall_secs() -> u64 {
    1800
}
fn default_poppler_max_mem_mb() -> u64 {
    768
}
fn default_max_poppler_procs() -> usize {
    2
}

pub const DEFAULT_ESCALATION_BUDGET_PCT: u8 = 15;

fn default_escalation_budget_pct() -> u8 {
    DEFAULT_ESCALATION_BUDGET_PCT
}
fn default_true() -> bool {
    true
}
fn default_book_editor() -> Option<String> {
    Some("same".into())
}
fn default_cascade_mode() -> Option<String> {
    Some("aged-scan-300".into())
}

/// Normalize `--cascade` / `UNSPINE_CASCADE_MODE` (`"off"` / blank -> `None`).
pub fn normalize_cascade_mode(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty()
        || trimmed.eq_ignore_ascii_case("off")
        || trimmed.eq_ignore_ascii_case("none")
        || trimmed.eq_ignore_ascii_case("false")
        || trimmed == "0"
    {
        None
    } else {
        let lower = trimmed.to_ascii_lowercase();
        match lower.as_str() {
            "aged_scan_300" => Some("aged-scan-300".into()),
            "aged_scan_wonder" => Some("aged-scan-wonder".into()),
            _ => Some(lower),
        }
    }
}

/// Unified pipeline mode configuration (VLM-First + BookEditor + DigitalFusion + R4b Cascade).
/// Defaults to the validated M2 RC pipeline; every component remains cleanly opt-out via CLI/env.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PipelineOptions {
    /// Book-level editor DSL mode (`Some("same")` default; `"off"` / `None` disables; `"spark"`, `"wonder"`, or explicit model ID).
    #[serde(default = "default_book_editor")]
    pub book_editor: Option<String>,
    /// Surgical alignment fusing trusted born-digital PDF text spans onto VLM output (default `true`; `--no-digital-fusion` disables).
    #[serde(default = "default_true")]
    pub digital_fusion: bool,
    /// Aged-scan 300 DPI retry & targeted model cascade (`Some("aged-scan-300")` default; `"off"` / `None` disables; `"archival"`, `"auto"`, `"aged-scan-wonder"`).
    #[serde(default = "default_cascade_mode")]
    pub cascade_mode: Option<String>,
    /// Maximum percentage of book pages allowed for Tier-2 model escalation (default: `15`).
    #[serde(default = "default_escalation_budget_pct")]
    pub escalation_budget_pct: u8,
    /// EPUB 3.3 `titlepage` landmark separation: emit standalone page-1 cover/titlepage as the
    /// first spine item linked from `<nav epub:type="landmarks">` while omitting it from
    /// `<nav epub:type="toc">` (default `true`; `--no-titlepage-landmark` / `--titlepage-landmark=false` disables).
    #[serde(default = "default_true")]
    pub titlepage_landmark: bool,
    /// Optional user conversion rules applied to prompts, cache keys, and post-page hooks.
    #[serde(default, skip_serializing_if = "RuleSet::is_empty")]
    pub rules: RuleSet,
}

impl Default for PipelineOptions {
    fn default() -> Self {
        Self {
            book_editor: default_book_editor(),
            digital_fusion: true,
            cascade_mode: default_cascade_mode(),
            escalation_budget_pct: DEFAULT_ESCALATION_BUDGET_PCT,
            titlepage_landmark: true,
            rules: RuleSet::default(),
        }
    }
}

impl From<&AppConfig> for PipelineOptions {
    fn from(cfg: &AppConfig) -> Self {
        Self {
            book_editor: cfg.pipeline.book_editor.clone(),
            digital_fusion: cfg.pipeline.digital_fusion,
            cascade_mode: cfg.pipeline.cascade_mode.clone(),
            escalation_budget_pct: cfg.pipeline.escalation_budget_pct.min(100),
            titlepage_landmark: cfg.pipeline.titlepage_landmark,
            rules: cfg.pipeline.rules.clone(),
        }
    }
}

impl PipelineOptions {
    /// Merge explicit caller-supplied options with `AppConfig` settings so explicit overrides
    /// (including disabling a default-ON feature via `--no-titlepage-landmark`, `--book-editor off`,
    /// `--no-digital-fusion`, or `--cascade off`) always take precedence over `cfg.pipeline`.
    pub fn merged_with_config(&self, cfg: &AppConfig) -> Self {
        let def = Self::default();
        Self {
            book_editor: if self.book_editor != def.book_editor {
                self.book_editor.clone()
            } else {
                cfg.pipeline.book_editor.clone()
            },
            digital_fusion: if self.digital_fusion != def.digital_fusion {
                self.digital_fusion
            } else {
                cfg.pipeline.digital_fusion
            },
            cascade_mode: if self.cascade_mode != def.cascade_mode {
                self.cascade_mode.clone()
            } else {
                cfg.pipeline.cascade_mode.clone()
            },
            escalation_budget_pct: if self.escalation_budget_pct != def.escalation_budget_pct {
                self.escalation_budget_pct.min(100)
            } else {
                cfg.pipeline.escalation_budget_pct.min(100)
            },
            titlepage_landmark: if self.titlepage_landmark != def.titlepage_landmark {
                self.titlepage_landmark
            } else {
                cfg.pipeline.titlepage_landmark
            },
            rules: if !self.rules.is_empty() {
                self.rules.clone()
            } else {
                cfg.pipeline.rules.clone()
            },
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    pub preset: Preset,
    pub hitl_mode: HitlMode,
    pub max_cost_usd: f64,
    pub cache_dir: String,
    /// Hard wall-clock deadline (in seconds) for a running conversion job (`0` = disabled).
    #[serde(default = "default_max_job_wall_secs")]
    pub max_job_wall_secs: u64,
    #[serde(default = "default_render_timeout_secs")]
    pub render_timeout_secs: u64,
    #[serde(default = "default_pdftotext_timeout_secs")]
    pub pdftotext_timeout_secs: u64,
    #[serde(default = "default_pdfinfo_timeout_secs")]
    pub pdfinfo_timeout_secs: u64,
    #[serde(default = "default_poppler_max_mem_mb")]
    pub poppler_max_mem_mb: u64,
    #[serde(default = "default_max_poppler_procs")]
    pub max_poppler_procs: usize,
    pub vision: VisionConfig,
    pub supervisor: Option<VisionConfig>,
    pub epub: EpubConfig,
    pub server: ServerConfig,
    #[serde(default)]
    pub pipeline: PipelineOptions,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            preset: Preset::Balanced,
            hitl_mode: HitlMode::ReviewLater,
            max_cost_usd: default_max_cost_usd_cap(),
            cache_dir: default_cache_dir(),
            max_job_wall_secs: default_max_job_wall_secs(),
            render_timeout_secs: default_render_timeout_secs(),
            pdftotext_timeout_secs: default_pdftotext_timeout_secs(),
            pdfinfo_timeout_secs: default_pdfinfo_timeout_secs(),
            poppler_max_mem_mb: default_poppler_max_mem_mb(),
            max_poppler_procs: default_max_poppler_procs(),
            vision: VisionConfig::default(),
            supervisor: None,
            epub: EpubConfig::default(),
            server: ServerConfig::default(),
            pipeline: PipelineOptions::default(),
        }
    }
}

impl AppConfig {
    /// Load config with precedence: env vars > TOML file (if present) > defaults.
    pub fn load(toml_path: Option<&Path>) -> Result<Self, AppError> {
        let mut cfg = Self::default();
        if let Some(p) = toml_path
            && p.exists()
        {
            let raw = std::fs::read_to_string(p)?;
            let parsed: Self = toml::from_str(&raw)
                .map_err(|e| AppError::Config(format!("failed to parse {}: {e}", p.display())))?;
            cfg = parsed;
        }
        cfg.apply_env();
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn apply_env(&mut self) {
        if let Ok(v) = std::env::var("UNSPINE_VISION_API_BASE")
            && !v.trim().is_empty()
        {
            self.vision.base_url = v;
        }
        if let Ok(v) = std::env::var("UNSPINE_VISION_API_KEY")
            && !v.trim().is_empty()
        {
            self.vision.api_key = Some(v);
        } else if self.vision.api_key.is_none()
            && let Ok(v) = std::env::var("OPENAI_API_KEY")
            && !v.trim().is_empty()
        {
            self.vision.api_key = Some(v);
        }
        let prev_vision_model = self.vision.model.clone();
        if let Ok(v) = std::env::var("UNSPINE_VISION_MODEL")
            && !v.trim().is_empty()
        {
            self.vision.model = v;
        }
        self.vision.sync_default_rates_for_model(&prev_vision_model);
        if let Some(rate) = parse_f64_env("UNSPINE_VISION_INPUT_USD_PER_1M") {
            self.vision.input_usd_per_1m = rate.max(0.0);
        }
        if let Some(rate) = parse_f64_env("UNSPINE_VISION_OUTPUT_USD_PER_1M") {
            self.vision.output_usd_per_1m = rate.max(0.0);
        }
        if let Ok(v) = std::env::var("UNSPINE_VISION_REASONING_EFFORT") {
            let t = v.trim();
            self.vision.reasoning_effort = if t.is_empty() {
                None
            } else {
                Some(t.to_string())
            };
        }
        if let Ok(v) = std::env::var("UNSPINE_VISION_MAX_TOKENS")
            && let Ok(n) = v.parse::<u32>()
        {
            self.vision.max_tokens = n;
        }
        if let Ok(v) = std::env::var("UNSPINE_VISION_CONCURRENCY")
            && let Ok(n) = v.parse::<usize>()
        {
            self.vision.concurrency = n.clamp(1, 32);
        }
        if let Ok(v) = std::env::var("UNSPINE_VISION_TIMEOUT_SECS")
            && let Ok(n) = v.parse::<u64>()
        {
            self.vision.timeout_secs = n.max(1);
        }

        let sup_base = std::env::var("UNSPINE_SUPERVISOR_API_BASE")
            .ok()
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty());
        let sup_key = std::env::var("UNSPINE_SUPERVISOR_API_KEY")
            .ok()
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty());
        let sup_model = std::env::var("UNSPINE_SUPERVISOR_MODEL")
            .ok()
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty());
        if sup_base.is_some() || sup_key.is_some() || sup_model.is_some() {
            if let Some(sup) = self.supervisor.as_mut() {
                let prev_model = sup.model.clone();
                if let Some(base) = sup_base {
                    if !same_api_base(&base, &sup.base_url) && sup_key.is_none() {
                        sup.api_key = None;
                    }
                    sup.base_url = base;
                }
                if let Some(key) = sup_key {
                    sup.api_key = Some(key);
                }
                if let Some(model) = sup_model {
                    sup.model = model;
                }
                sup.sync_default_rates_for_model(&prev_model);
            } else {
                let same_endpoint = sup_base
                    .as_deref()
                    .is_none_or(|b| same_api_base(b, &self.vision.base_url));
                let mut sup = VisionConfig {
                    base_url: sup_base.unwrap_or_else(|| self.vision.base_url.clone()),
                    model: sup_model.unwrap_or_else(|| self.vision.model.clone()),
                    api_key: sup_key.or_else(|| {
                        if same_endpoint {
                            self.vision.api_key.clone()
                        } else {
                            None
                        }
                    }),
                    reasoning_effort: self.vision.reasoning_effort.clone(),
                    max_tokens: self.vision.max_tokens,
                    max_tokens_ceiling: self.vision.max_tokens_ceiling,
                    concurrency: self.vision.concurrency,
                    timeout_secs: self.vision.timeout_secs,
                    ..VisionConfig::default()
                };
                let baseline_model = VisionConfig::default().model;
                sup.sync_default_rates_for_model(&baseline_model);
                self.supervisor = Some(sup);
            }
        }

        if let Ok(v) = std::env::var("UNSPINE_PRESET") {
            match v.trim().to_ascii_lowercase().as_str() {
                "fast" => self.preset = Preset::Fast,
                "balanced" => self.preset = Preset::Balanced,
                "max_accuracy" | "max" => self.preset = Preset::MaxAccuracy,
                _ => {}
            }
        }
        if let Ok(v) = std::env::var("UNSPINE_HITL_MODE") {
            match v.trim().to_ascii_lowercase().as_str() {
                "auto" => self.hitl_mode = HitlMode::Auto,
                "ask_on_uncertain" => self.hitl_mode = HitlMode::AskOnUncertain,
                "always_review_complex" => self.hitl_mode = HitlMode::AlwaysReviewComplex,
                "review_later" | "review-later" => self.hitl_mode = HitlMode::ReviewLater,
                _ => {}
            }
        }
        if let Ok(v) = std::env::var("UNSPINE_MAX_COST_USD")
            && let Ok(n) = v.parse::<f64>()
        {
            self.max_cost_usd = n.max(0.0);
        }
        if let Ok(v) = std::env::var("UNSPINE_CACHE_DIR")
            && !v.trim().is_empty()
        {
            self.cache_dir = v;
        }
        if let Ok(v) = std::env::var("UNSPINE_RENDER_TIMEOUT_SECS")
            && let Ok(n) = v.parse::<u64>()
        {
            self.render_timeout_secs = n.max(1);
        }
        if let Ok(v) = std::env::var("UNSPINE_PDFTOTEXT_TIMEOUT_SECS")
            && let Ok(n) = v.parse::<u64>()
        {
            self.pdftotext_timeout_secs = n.max(1);
        }
        if let Ok(v) = std::env::var("UNSPINE_PDFINFO_TIMEOUT_SECS")
            && let Ok(n) = v.parse::<u64>()
        {
            self.pdfinfo_timeout_secs = n.max(1);
        }
        if let Ok(v) = std::env::var("UNSPINE_POPPLER_MAX_MEM_MB")
            && let Ok(n) = v.parse::<u64>()
        {
            self.poppler_max_mem_mb = n;
        }
        if let Ok(v) = std::env::var("UNSPINE_MAX_POPPLER_PROCS")
            && let Ok(n) = v.parse::<usize>()
        {
            self.max_poppler_procs = n.clamp(1, 16);
        }
        if let Ok(v) = std::env::var("UNSPINE_DATA_DIR")
            && !v.trim().is_empty()
        {
            self.server.data_dir = v;
        }
        if let Ok(v) = std::env::var("UNSPINE_HOST")
            && !v.trim().is_empty()
        {
            self.server.host = v;
        }
        if let Ok(v) = std::env::var("UNSPINE_PORT")
            && let Ok(n) = v.parse::<u16>()
        {
            self.server.port = n;
        }
        if let Ok(v) = std::env::var("UNSPINE_MAX_COST_USD_CAP")
            && let Ok(n) = v.parse::<f64>()
        {
            self.server.max_cost_usd_cap = n.max(0.0);
        }
        if let Ok(v) = std::env::var("UNSPINE_DAILY_BUDGET_USD")
            && let Ok(n) = v.parse::<f64>()
        {
            self.server.daily_budget_usd = n.max(0.0);
        }
        if let Ok(v) = std::env::var("UNSPINE_IP_MAX_JOBS_PER_DAY")
            && let Ok(n) = v.parse::<u32>()
        {
            self.server.ip_max_jobs_per_day = n;
        }
        if let Ok(v) = std::env::var("UNSPINE_IP_MAX_FREE_JOBS_PER_DAY")
            && let Ok(n) = v.parse::<u32>()
        {
            self.server.ip_max_free_jobs_per_day = n;
        }
        if let Ok(v) = std::env::var("UNSPINE_IP_MAX_CONCURRENT_JOBS")
            && let Ok(n) = v.parse::<u32>()
        {
            self.server.ip_max_concurrent_jobs = n;
        }
        if let Ok(v) = std::env::var("UNSPINE_MAX_CONCURRENT_JOBS")
            && let Ok(n) = v.parse::<u32>()
        {
            self.server.max_concurrent_jobs = n;
        }
        if let Ok(v) = std::env::var("UNSPINE_MAX_UPLOAD_MB")
            && let Ok(n) = v.parse::<u64>()
        {
            self.server.max_upload_mb = n.max(1);
        }
        if let Ok(v) = std::env::var("UNSPINE_MAX_PAGES_PER_PDF")
            && let Ok(n) = v.parse::<u32>()
        {
            self.server.max_pages_per_pdf = n;
        }
        if let Ok(v) = std::env::var("UNSPINE_MAX_FILES_PER_UPLOAD")
            && let Ok(n) = v.parse::<usize>()
        {
            self.server.max_files_per_upload = n.max(1);
        }
        if let Ok(v) = std::env::var("UNSPINE_JOB_TTL_SECS")
            && let Ok(n) = v.parse::<u64>()
        {
            self.server.job_ttl_secs = n;
        }
        if let Ok(v) = std::env::var("UNSPINE_MAX_PAUSE_SECS")
            && let Ok(n) = v.parse::<u64>()
        {
            self.server.max_pause_secs = n.max(1);
        }
        if let Ok(v) = std::env::var("UNSPINE_BOOK_EDITOR") {
            let trimmed = v.trim();
            if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("off") {
                self.pipeline.book_editor = None;
            } else {
                self.pipeline.book_editor = Some(trimmed.to_string());
            }
        }
        if let Ok(v) = std::env::var("UNSPINE_MAX_JOB_WALL_SECS")
            && let Ok(n) = v.parse::<u64>()
        {
            self.max_job_wall_secs = n;
        }
        if let Ok(v) = std::env::var("UNSPINE_TRUST_PROXY_HEADERS") {
            self.server.trust_proxy_headers = parse_bool_env(&v);
        }
        if let Ok(v) = std::env::var("UNSPINE_PUBLIC_MODE") {
            self.server.public_mode = parse_bool_env(&v);
        }
        if let Ok(v) = std::env::var("UNSPINE_DIGITAL_FUSION") {
            self.pipeline.digital_fusion = parse_bool_env(&v);
        }
        if let Ok(v) = std::env::var("UNSPINE_CASCADE_MODE") {
            self.pipeline.cascade_mode = normalize_cascade_mode(&v);
        }
        if let Ok(v) = std::env::var("UNSPINE_ESCALATION_BUDGET_PCT")
            && let Ok(n) = v.trim().parse::<u8>()
        {
            self.pipeline.escalation_budget_pct = n.min(100);
        }
        if let Ok(v) = std::env::var("UNSPINE_TITLEPAGE_LANDMARK") {
            self.pipeline.titlepage_landmark = parse_bool_env(&v);
        }
        // Enforce server-configured per-job cost cap regardless of lower-precedence settings.
        if self.server.max_cost_usd_cap > 0.0
            && (self.max_cost_usd <= 0.0 || self.max_cost_usd > self.server.max_cost_usd_cap)
        {
            self.max_cost_usd = self.server.max_cost_usd_cap;
        }
    }

    pub fn validate(&self) -> Result<(), AppError> {
        if let Some(raw_cascade) = self.pipeline.cascade_mode.as_deref()
            && let Some(norm) = normalize_cascade_mode(raw_cascade)
            && !matches!(
                norm.as_str(),
                "auto" | "archival" | "aged-scan-300" | "aged-scan-wonder"
            )
        {
            return Err(AppError::Config(format!(
                "invalid cascade_mode '{raw_cascade}'; expected 'off', 'auto', 'archival', 'aged-scan-300', or 'aged-scan-wonder'"
            )));
        }
        Ok(())
    }

    pub fn safe_view(&self) -> SafeConfigView {
        let public = self.server.public_mode;
        SafeConfigView {
            preset: self.preset,
            hitl_mode: self.hitl_mode,
            max_cost_usd: self.max_cost_usd,
            vision: SafeVisionConfigView {
                base_url: if public {
                    "OpenAI-compatible VLM".into()
                } else {
                    self.vision.base_url.clone()
                },
                model: if public {
                    strip_account_prefix(&self.vision.model)
                } else {
                    self.vision.model.clone()
                },
                key_configured: self
                    .vision
                    .api_key
                    .as_deref()
                    .is_some_and(|k| !k.trim().is_empty()),
                key_hint: if public {
                    None
                } else {
                    mask_key(self.vision.api_key.as_deref())
                },
                reasoning_effort: self.vision.reasoning_effort.clone(),
                max_tokens: self.vision.max_tokens,
                concurrency: self.vision.concurrency,
            },
            epub: self.epub.clone(),
            limits: SafeLimitsView {
                max_cost_usd_cap: self.server.max_cost_usd_cap,
                daily_budget_usd: self.server.daily_budget_usd,
                daily_spent_usd: 0.0,
                daily_budget_exhausted: false,
                max_concurrent_jobs: self.server.max_concurrent_jobs,
                active_jobs: 0,
                ip_max_jobs_per_day: self.server.ip_max_jobs_per_day,
                ip_max_free_jobs_per_day: self.server.ip_max_free_jobs_per_day,
                ip_max_concurrent_jobs: self.server.ip_max_concurrent_jobs,
                max_upload_mb: self.server.max_upload_mb,
                max_pages_per_pdf: self.server.max_pages_per_pdf,
                max_files_per_upload: self.server.max_files_per_upload,
                job_ttl_secs: self.server.job_ttl_secs,
                public_mode: self.server.public_mode,
            },
        }
    }
}

fn same_api_base(a: &str, b: &str) -> bool {
    a.trim().trim_end_matches('/') == b.trim().trim_end_matches('/')
}

fn parse_bool_env(v: &str) -> bool {
    matches!(
        v.trim().to_ascii_lowercase().as_str(),
        "1" | "true" | "yes" | "on"
    )
}

fn parse_f64_env(key: &str) -> Option<f64> {
    let v = std::env::var(key).ok()?;
    let n = v.trim().parse::<f64>().ok()?;
    n.is_finite().then_some(n)
}

fn strip_account_prefix(model: &str) -> String {
    let trimmed = model.trim();
    trimmed
        .rsplit_once('/')
        .map(|(_, tail)| tail.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| trimmed.to_string())
}

fn mask_key(key: Option<&str>) -> Option<String> {
    let k = key?.trim();
    if k.len() < 4 {
        return None;
    }
    Some(format!("…{}", &k[k.len() - 4..]))
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SafeVisionConfigView {
    pub base_url: String,
    pub model: String,
    pub key_configured: bool,
    pub key_hint: Option<String>,
    pub reasoning_effort: Option<String>,
    pub max_tokens: u32,
    pub concurrency: usize,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SafeLimitsView {
    pub max_cost_usd_cap: f64,
    pub daily_budget_usd: f64,
    pub daily_spent_usd: f64,
    pub daily_budget_exhausted: bool,
    pub max_concurrent_jobs: u32,
    pub active_jobs: u32,
    pub ip_max_jobs_per_day: u32,
    #[serde(default = "default_ip_max_free_jobs_per_day")]
    pub ip_max_free_jobs_per_day: u32,
    pub ip_max_concurrent_jobs: u32,
    pub max_upload_mb: u64,
    pub max_pages_per_pdf: u32,
    pub max_files_per_upload: usize,
    pub job_ttl_secs: u64,
    pub public_mode: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SafeConfigView {
    pub preset: Preset,
    pub hitl_mode: HitlMode,
    pub max_cost_usd: f64,
    pub vision: SafeVisionConfigView,
    pub epub: EpubConfig,
    #[serde(default)]
    pub limits: SafeLimitsView,
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    static ENV_LOCK: Mutex<()> = Mutex::new(());

    #[test]
    fn apply_env_parses_timeouts_and_canonical_ip_quotas() {
        let _guard = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        // Use unique single-threaded test mutation and restore previous values cleanly.
        let keys = [
            "UNSPINE_VISION_TIMEOUT_SECS",
            "UNSPINE_RENDER_TIMEOUT_SECS",
            "UNSPINE_PDFTOTEXT_TIMEOUT_SECS",
            "UNSPINE_PDFINFO_TIMEOUT_SECS",
            "UNSPINE_POPPLER_MAX_MEM_MB",
            "UNSPINE_MAX_POPPLER_PROCS",
            "UNSPINE_IP_MAX_JOBS_PER_DAY",
            "UNSPINE_IP_MAX_FREE_JOBS_PER_DAY",
            "UNSPINE_MAX_PAUSE_SECS",
            "UNSPINE_BOOK_EDITOR",
            "UNSPINE_DIGITAL_FUSION",
            "UNSPINE_CASCADE_MODE",
            "UNSPINE_ESCALATION_BUDGET_PCT",
            "UNSPINE_HITL_MODE",
            "UNSPINE_MAX_JOB_WALL_SECS",
        ];
        let saved: Vec<(&str, Option<String>)> =
            keys.iter().map(|&k| (k, std::env::var(k).ok())).collect();

        // SAFETY: unit test restores all mutated env vars; no concurrent test reads these keys.
        unsafe {
            std::env::set_var("UNSPINE_VISION_TIMEOUT_SECS", "75");
            std::env::set_var("UNSPINE_RENDER_TIMEOUT_SECS", "90");
            std::env::set_var("UNSPINE_PDFTOTEXT_TIMEOUT_SECS", "35");
            std::env::set_var("UNSPINE_PDFINFO_TIMEOUT_SECS", "25");
            std::env::set_var("UNSPINE_POPPLER_MAX_MEM_MB", "512");
            std::env::set_var("UNSPINE_MAX_POPPLER_PROCS", "4");
            std::env::set_var("UNSPINE_IP_MAX_JOBS_PER_DAY", "7");
            std::env::set_var("UNSPINE_IP_MAX_FREE_JOBS_PER_DAY", "35");
            std::env::set_var("UNSPINE_MAX_PAUSE_SECS", "45");
            std::env::set_var("UNSPINE_BOOK_EDITOR", "spark");
            std::env::set_var("UNSPINE_DIGITAL_FUSION", "true");
            std::env::set_var("UNSPINE_CASCADE_MODE", "archival");
            std::env::set_var("UNSPINE_ESCALATION_BUDGET_PCT", "20");
            std::env::set_var("UNSPINE_HITL_MODE", "review-later");
            std::env::set_var("UNSPINE_MAX_JOB_WALL_SECS", "420");
        }
        let mut cfg = AppConfig::default();
        assert_eq!(cfg.pipeline.book_editor.as_deref(), Some("same"));
        assert!(cfg.pipeline.digital_fusion);
        assert_eq!(cfg.pipeline.cascade_mode.as_deref(), Some("aged-scan-300"));
        assert!(cfg.pipeline.titlepage_landmark);
        assert_eq!(cfg.hitl_mode, HitlMode::ReviewLater);
        assert_eq!(
            cfg.pipeline.escalation_budget_pct,
            DEFAULT_ESCALATION_BUDGET_PCT
        );
        assert_eq!(cfg.max_job_wall_secs, 1800);
        assert_eq!(cfg.render_timeout_secs, 60);
        assert_eq!(cfg.pdftotext_timeout_secs, 20);
        assert_eq!(cfg.pdfinfo_timeout_secs, 15);
        assert_eq!(cfg.poppler_max_mem_mb, 768);
        assert_eq!(cfg.max_poppler_procs, 2);
        assert_eq!(cfg.server.max_pause_secs, 300);
        assert_eq!(cfg.server.ip_max_free_jobs_per_day, 20);
        cfg.apply_env();
        assert_eq!(cfg.pipeline.book_editor.as_deref(), Some("spark"));
        assert!(cfg.pipeline.digital_fusion);
        assert_eq!(cfg.pipeline.cascade_mode.as_deref(), Some("archival"));
        assert_eq!(cfg.pipeline.escalation_budget_pct, 20);
        assert_eq!(cfg.hitl_mode, HitlMode::ReviewLater);
        assert_eq!(cfg.max_job_wall_secs, 420);
        assert_eq!(cfg.vision.timeout_secs, 75);
        assert_eq!(cfg.render_timeout_secs, 90);
        assert_eq!(cfg.pdftotext_timeout_secs, 35);
        assert_eq!(cfg.pdfinfo_timeout_secs, 25);
        assert_eq!(cfg.poppler_max_mem_mb, 512);
        assert_eq!(cfg.max_poppler_procs, 4);
        assert_eq!(cfg.server.ip_max_jobs_per_day, 7);
        assert_eq!(cfg.server.ip_max_free_jobs_per_day, 35);
        assert_eq!(cfg.server.max_pause_secs, 45);

        unsafe {
            for (k, v) in saved {
                match v {
                    Some(val) => std::env::set_var(k, val),
                    None => std::env::remove_var(k),
                }
            }
        }
    }

    #[test]
    fn legacy_vlm_first_json_and_toml_deserialize_cleanly() {
        let cfg = AppConfig::default();

        // Legacy serialized AppConfig JSON with extra `vlm_first` and missing `max_job_wall_secs` deserializes cleanly.
        let mut val = serde_json::to_value(&cfg).unwrap();
        let obj = val.as_object_mut().unwrap();
        obj.insert("vlm_first".into(), serde_json::json!(true));
        obj.remove("max_job_wall_secs");
        let back: AppConfig = serde_json::from_value(val).unwrap();
        assert_eq!(back.max_job_wall_secs, 1800);
        assert!(back.validate().is_ok());
        assert_eq!(back.safe_view().preset, cfg.preset);

        // Legacy TOML containing `vlm_first = true` at top-level and under `[pipeline]` also deserializes cleanly.
        let mut legacy_toml = toml::to_string(&cfg).unwrap();
        legacy_toml = format!("vlm_first = true\n{legacy_toml}\n");
        legacy_toml = legacy_toml.replace("[pipeline]\n", "[pipeline]\nvlm_first = true\n");
        let back_toml: AppConfig = toml::from_str(&legacy_toml).unwrap();
        assert_eq!(back_toml.pipeline, cfg.pipeline);

        // Legacy `PipelineOptions` JSON with `vlm_first: false` also deserializes cleanly.
        let back_opts: PipelineOptions = serde_json::from_str(r#"{"vlm_first":false}"#).unwrap();
        assert_eq!(back_opts, PipelineOptions::default());
    }

    #[test]
    fn cascade_mode_and_hitl_review_later_serde_and_validation() {
        let _guard = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut cfg = AppConfig::default();
        assert_eq!(cfg.pipeline.cascade_mode.as_deref(), Some("aged-scan-300"));
        assert_eq!(cfg.pipeline.escalation_budget_pct, 15);
        assert!(cfg.validate().is_ok());

        // Partial PipelineOptions JSON with legacy `vlm_first` key and without cascade fields deserializes with winning M2 RC defaults.
        let legacy: PipelineOptions = serde_json::from_str(r#"{"vlm_first":true}"#).unwrap();
        assert_eq!(legacy.book_editor.as_deref(), Some("same"));
        assert!(legacy.digital_fusion);
        assert_eq!(legacy.cascade_mode.as_deref(), Some("aged-scan-300"));
        assert_eq!(legacy.escalation_budget_pct, 15);
        assert!(legacy.titlepage_landmark);

        cfg.pipeline.cascade_mode = Some("auto".into());
        assert!(cfg.validate().is_ok());
        cfg.pipeline.cascade_mode = Some("archival".into());
        assert!(cfg.validate().is_ok());
        cfg.pipeline.cascade_mode = Some("aged-scan-300".into());
        assert!(cfg.validate().is_ok());
        cfg.pipeline.cascade_mode = Some("aged-scan-wonder".into());
        assert!(cfg.validate().is_ok());
        assert_eq!(
            normalize_cascade_mode("aged_scan_300").as_deref(),
            Some("aged-scan-300")
        );
        assert_eq!(
            normalize_cascade_mode("aged_scan_wonder").as_deref(),
            Some("aged-scan-wonder")
        );
        cfg.pipeline.cascade_mode = Some("bogus".into());
        assert!(cfg.validate().is_err());

        // `titlepage_landmark` defaults true and parses `UNSPINE_TITLEPAGE_LANDMARK=false` cleanly.
        assert!(cfg.pipeline.titlepage_landmark);
        let prev_tp = std::env::var("UNSPINE_TITLEPAGE_LANDMARK").ok();
        // SAFETY: test restores env var before returning.
        unsafe {
            std::env::set_var("UNSPINE_TITLEPAGE_LANDMARK", "false");
        }
        let mut cfg_env = AppConfig::default();
        cfg_env.apply_env();
        assert!(!cfg_env.pipeline.titlepage_landmark);
        unsafe {
            match prev_tp {
                Some(v) => std::env::set_var("UNSPINE_TITLEPAGE_LANDMARK", v),
                None => std::env::remove_var("UNSPINE_TITLEPAGE_LANDMARK"),
            }
        }

        // Explicit opt-out overrides survive `merged_with_config` against default-ON AppConfig.
        let opt_out = PipelineOptions {
            book_editor: None,
            digital_fusion: false,
            cascade_mode: None,
            escalation_budget_pct: 15,
            titlepage_landmark: false,
            rules: RuleSet::default(),
        };
        let merged = opt_out.merged_with_config(&AppConfig::default());
        assert!(merged.book_editor.is_none());
        assert!(!merged.digital_fusion);
        assert!(merged.cascade_mode.is_none());
        assert!(!merged.titlepage_landmark);

        let h1: HitlMode = serde_json::from_str("\"review_later\"").unwrap();
        let h2: HitlMode = serde_json::from_str("\"review-later\"").unwrap();
        assert_eq!(h1, HitlMode::ReviewLater);
        assert_eq!(h2, HitlMode::ReviewLater);
    }

    #[test]
    fn vision_model_aware_pricing_selects_suffix_rates_and_preserves_env_overrides() {
        let _guard = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let cases = [
            ("muse-ember-1.1", 0.15, 0.60),
            ("org-a/muse-ember-1.1", 0.15, 0.60),
            ("muse-spark-1.3", 0.35, 1.40),
            ("tenant/team/muse-spark-1.3", 0.35, 1.40),
            ("muse-wonder-1.0", 1.50, 6.00),
            ("acct/muse-wonder-1.0", 1.50, 6.00),
            ("muse-wonder-full-1.0", 3.00, 12.00),
            ("acct/muse-wonder-full-1.0", 3.00, 12.00),
            ("custom/unknown-vlm", 0.15, 0.60),
        ];
        for (model, exp_in, exp_out) in cases {
            let vcfg = VisionConfig {
                model: model.into(),
                ..Default::default()
            };
            let (in_r, out_r) = vcfg.effective_rates();
            assert!(
                (in_r - exp_in).abs() < 1e-12 && (out_r - exp_out).abs() < 1e-12,
                "model={model}: expected ({exp_in}, {exp_out}), got ({in_r}, {out_r})"
            );
            let cost = vcfg.estimate_cost_usd(1_000_000, 1_000_000);
            assert!((cost - (exp_in + exp_out)).abs() < 1e-9);
        }

        // Env model selection updates default rates, while explicit canonical env overrides take precedence.
        let keys = [
            "UNSPINE_VISION_MODEL",
            "UNSPINE_VISION_INPUT_USD_PER_1M",
            "UNSPINE_VISION_OUTPUT_USD_PER_1M",
        ];
        let saved: Vec<(&str, Option<String>)> =
            keys.iter().map(|&k| (k, std::env::var(k).ok())).collect();

        // SAFETY: test restores all mutated env vars before returning.
        unsafe {
            for &k in &keys {
                std::env::remove_var(k);
            }
            std::env::set_var("UNSPINE_VISION_MODEL", "acct-x/muse-wonder-full-1.0");
        }
        let mut cfg = AppConfig::default();
        cfg.apply_env();
        assert!((cfg.vision.input_usd_per_1m - 3.00).abs() < 1e-12);
        assert!((cfg.vision.output_usd_per_1m - 12.00).abs() < 1e-12);

        // Switching to spark via env without custom override updates to spark rates.
        unsafe {
            std::env::set_var("UNSPINE_VISION_MODEL", "acct-x/muse-spark-1.3");
        }
        cfg.apply_env();
        assert!((cfg.vision.input_usd_per_1m - 0.35).abs() < 1e-12);
        assert!((cfg.vision.output_usd_per_1m - 1.40).abs() < 1e-12);

        // Explicit canonical env overrides win over model defaults.
        unsafe {
            std::env::set_var("UNSPINE_VISION_INPUT_USD_PER_1M", "0.77");
            std::env::set_var("UNSPINE_VISION_OUTPUT_USD_PER_1M", "2.88");
        }
        cfg.apply_env();
        assert!((cfg.vision.input_usd_per_1m - 0.77).abs() < 1e-12);
        assert!((cfg.vision.output_usd_per_1m - 2.88).abs() < 1e-12);
        assert!((cfg.vision.estimate_cost_usd(1_000_000, 1_000_000) - 3.65).abs() < 1e-9);

        unsafe {
            for (k, v) in saved {
                match v {
                    Some(val) => std::env::set_var(k, val),
                    None => std::env::remove_var(k),
                }
            }
        }
    }

    #[test]
    fn apply_env_parses_supervisor_vars_and_guards_cross_host_key() {
        let _guard = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let keys = [
            "UNSPINE_SUPERVISOR_API_BASE",
            "UNSPINE_SUPERVISOR_API_KEY",
            "UNSPINE_SUPERVISOR_MODEL",
        ];
        let saved: Vec<(&str, Option<String>)> =
            keys.iter().map(|&k| (k, std::env::var(k).ok())).collect();

        // 1. All unset/blank -> supervisor stays None.
        unsafe {
            for &k in &keys {
                std::env::remove_var(k);
            }
            std::env::set_var("UNSPINE_SUPERVISOR_MODEL", "   ");
        }
        let mut cfg = AppConfig::default();
        cfg.vision.base_url = "https://primary.example/v1".into();
        cfg.vision.api_key = Some("primary-secret".into());
        cfg.apply_env();
        assert!(cfg.supervisor.is_none());

        // 2. Only UNSPINE_SUPERVISOR_MODEL set -> inherits same-host base_url & api_key + model rates.
        unsafe {
            std::env::set_var("UNSPINE_SUPERVISOR_MODEL", "muse-wonder-1.0");
        }
        let mut cfg = AppConfig::default();
        cfg.vision.base_url = "https://primary.example/v1".into();
        cfg.vision.api_key = Some("primary-secret".into());
        cfg.apply_env();
        let sup = cfg.supervisor.as_ref().expect("supervisor configured");
        assert_eq!(sup.base_url, "https://primary.example/v1");
        assert_eq!(sup.api_key.as_deref(), Some("primary-secret"));
        assert_eq!(sup.model, "muse-wonder-1.0");
        assert!((sup.input_usd_per_1m - 1.50).abs() < 1e-12);
        assert!((sup.output_usd_per_1m - 6.00).abs() < 1e-12);

        // 2b. Trailing slash only difference on same endpoint still inherits vision.api_key.
        unsafe {
            std::env::set_var("UNSPINE_SUPERVISOR_API_BASE", "https://primary.example/v1/");
            std::env::remove_var("UNSPINE_SUPERVISOR_API_KEY");
            std::env::set_var("UNSPINE_SUPERVISOR_MODEL", "muse-wonder-1.0");
        }
        let mut cfg = AppConfig::default();
        cfg.vision.base_url = "https://primary.example/v1".into();
        cfg.vision.api_key = Some("primary-secret".into());
        cfg.apply_env();
        let sup = cfg.supervisor.as_ref().expect("supervisor configured");
        assert_eq!(sup.api_key.as_deref(), Some("primary-secret"));

        // 3. Different API_BASE without explicit SUPERVISOR_API_KEY -> never leaks vision.api_key.
        unsafe {
            std::env::set_var("UNSPINE_SUPERVISOR_API_BASE", "https://other.example/v1");
            std::env::remove_var("UNSPINE_SUPERVISOR_API_KEY");
            std::env::set_var("UNSPINE_SUPERVISOR_MODEL", "muse-spark-1.3");
        }
        let mut cfg = AppConfig::default();
        cfg.vision.base_url = "https://primary.example/v1".into();
        cfg.vision.api_key = Some("primary-secret".into());
        cfg.apply_env();
        let sup = cfg.supervisor.as_ref().expect("supervisor configured");
        assert_eq!(sup.base_url, "https://other.example/v1");
        assert!(sup.api_key.is_none());
        assert_eq!(sup.model, "muse-spark-1.3");
        assert!((sup.input_usd_per_1m - 0.35).abs() < 1e-12);
        assert!((sup.output_usd_per_1m - 1.40).abs() < 1e-12);

        // 4. All 3 explicit env vars set -> overrides base_url, api_key, model, and updates rates.
        unsafe {
            std::env::set_var("UNSPINE_SUPERVISOR_API_KEY", "sup-secret");
            std::env::set_var("UNSPINE_SUPERVISOR_MODEL", "muse-wonder-full-1.0");
        }
        let mut cfg = AppConfig::default();
        cfg.apply_env();
        let sup = cfg.supervisor.as_ref().expect("supervisor configured");
        assert_eq!(sup.base_url, "https://other.example/v1");
        assert_eq!(sup.api_key.as_deref(), Some("sup-secret"));
        assert_eq!(sup.model, "muse-wonder-full-1.0");
        assert!((sup.input_usd_per_1m - 3.00).abs() < 1e-12);
        assert!((sup.output_usd_per_1m - 12.00).abs() < 1e-12);

        // 5. Partial TOML [supervisor] parses cleanly and env overrides take precedence.
        let mut base_toml = toml::to_string(&AppConfig::default()).unwrap();
        base_toml.push_str(
            "\n[supervisor]\nbase_url = \"https://toml.example/v1\"\napi_key = \"toml-sup-secret\"\nmodel = \"muse-spark-1.3\"\n",
        );
        let mut parsed: AppConfig = toml::from_str(&base_toml).unwrap();
        let toml_sup = parsed.supervisor.as_ref().expect("toml supervisor");
        assert_eq!(toml_sup.base_url, "https://toml.example/v1");
        assert_eq!(toml_sup.api_key.as_deref(), Some("toml-sup-secret"));
        assert_eq!(toml_sup.model, "muse-spark-1.3");
        unsafe {
            std::env::remove_var("UNSPINE_SUPERVISOR_API_BASE");
            std::env::set_var("UNSPINE_SUPERVISOR_API_KEY", "env-sup-key");
            std::env::set_var("UNSPINE_SUPERVISOR_MODEL", "muse-wonder-1.0");
        }
        parsed.apply_env();
        let sup = parsed.supervisor.as_ref().unwrap();
        assert_eq!(sup.base_url, "https://toml.example/v1");
        assert_eq!(sup.api_key.as_deref(), Some("env-sup-key"));
        assert_eq!(sup.model, "muse-wonder-1.0");
        assert!((sup.input_usd_per_1m - 1.50).abs() < 1e-12);

        // 6. TOML [supervisor] with api_key + cross-host UNSPINE_SUPERVISOR_API_BASE (no env key)
        // clears api_key rather than sending TOML's key to the new host.
        let mut parsed_cross: AppConfig = toml::from_str(&base_toml).unwrap();
        unsafe {
            std::env::set_var("UNSPINE_SUPERVISOR_API_BASE", "https://other.example/v1");
            std::env::remove_var("UNSPINE_SUPERVISOR_API_KEY");
            std::env::remove_var("UNSPINE_SUPERVISOR_MODEL");
        }
        parsed_cross.apply_env();
        let sup = parsed_cross.supervisor.as_ref().unwrap();
        assert_eq!(sup.base_url, "https://other.example/v1");
        assert!(sup.api_key.is_none());

        // 6b. TOML [supervisor] with trailing-slash-only API_BASE override preserves TOML api_key.
        let mut parsed_same: AppConfig = toml::from_str(&base_toml).unwrap();
        unsafe {
            std::env::set_var("UNSPINE_SUPERVISOR_API_BASE", "https://toml.example/v1/");
        }
        parsed_same.apply_env();
        let sup = parsed_same.supervisor.as_ref().unwrap();
        assert_eq!(sup.api_key.as_deref(), Some("toml-sup-secret"));

        unsafe {
            for (k, v) in saved {
                match v {
                    Some(val) => std::env::set_var(k, val),
                    None => std::env::remove_var(k),
                }
            }
        }
    }
}
