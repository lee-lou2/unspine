use serde::{Deserialize, Serialize};
use std::path::Path;

use crate::error::AppError;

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
    #[default]
    AskOnUncertain,
    AlwaysReviewComplex,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum DecisionsProviderKind {
    #[default]
    Liquid,
    OpenAi,
    OpenAiCompat,
    None,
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

#[derive(Debug, Clone, Serialize, Deserialize)]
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
            input_usd_per_1m: 0.15,
            output_usd_per_1m: 0.60,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DecisionsConfig {
    pub provider: DecisionsProviderKind,
    pub base_url: String,
    pub model: String,
    #[serde(skip_serializing)]
    pub api_key: Option<String>,
    pub concurrency: usize,
    pub timeout_secs: u64,
    pub input_usd_per_1m: f64,
}

impl Default for DecisionsConfig {
    fn default() -> Self {
        Self {
            provider: DecisionsProviderKind::Liquid,
            base_url: "https://api.liquid.ai/decisions/v1".into(),
            model: "d1.3-ultra".into(),
            api_key: None,
            concurrency: 8,
            timeout_secs: 45,
            input_usd_per_1m: 0.042,
        }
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

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServerConfig {
    pub host: String,
    pub port: u16,
    pub data_dir: String,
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
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    pub preset: Preset,
    pub hitl_mode: HitlMode,
    pub max_cost_usd: f64,
    pub cache_dir: String,
    pub vision: VisionConfig,
    pub decisions: DecisionsConfig,
    pub supervisor: Option<VisionConfig>,
    pub epub: EpubConfig,
    pub server: ServerConfig,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            preset: Preset::Balanced,
            hitl_mode: HitlMode::AskOnUncertain,
            max_cost_usd: 5.0,
            cache_dir: default_cache_dir(),
            vision: VisionConfig::default(),
            decisions: DecisionsConfig::default(),
            supervisor: None,
            epub: EpubConfig::default(),
            server: ServerConfig::default(),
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
        if let Ok(v) = std::env::var("UNSPINE_VISION_MODEL")
            && !v.trim().is_empty()
        {
            self.vision.model = v;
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

        if let Ok(v) = std::env::var("UNSPINE_DECISIONS_PROVIDER") {
            match v.trim().to_ascii_lowercase().as_str() {
                "liquid" => self.decisions.provider = DecisionsProviderKind::Liquid,
                "openai" => self.decisions.provider = DecisionsProviderKind::OpenAi,
                "openai_compat" | "compat" => {
                    self.decisions.provider = DecisionsProviderKind::OpenAiCompat
                }
                "none" | "off" => self.decisions.provider = DecisionsProviderKind::None,
                _ => {}
            }
        }
        if let Ok(v) = std::env::var("UNSPINE_DECISIONS_API_BASE")
            && !v.trim().is_empty()
        {
            self.decisions.base_url = v;
        }
        if let Ok(v) = std::env::var("UNSPINE_DECISIONS_API_KEY")
            && !v.trim().is_empty()
        {
            self.decisions.api_key = Some(v);
        } else if self.decisions.api_key.is_none() {
            match self.decisions.provider {
                DecisionsProviderKind::Liquid => {
                    if let Ok(v) = std::env::var("LIQUID_API_KEY")
                        && !v.trim().is_empty()
                    {
                        self.decisions.api_key = Some(v);
                    }
                }
                DecisionsProviderKind::OpenAi => {
                    if let Ok(v) = std::env::var("OPENAI_API_KEY")
                        && !v.trim().is_empty()
                    {
                        self.decisions.api_key = Some(v);
                    }
                }
                _ => {}
            }
        }
        if let Ok(v) = std::env::var("UNSPINE_DECISIONS_MODEL")
            && !v.trim().is_empty()
        {
            self.decisions.model = v;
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
    }

    pub fn validate(&self) -> Result<(), AppError> {
        if self.decisions.provider == DecisionsProviderKind::Liquid {
            let m = self.decisions.model.trim();
            if matches!(m, "d1" | "d1.1" | "d1-ultra") {
                return Err(AppError::Config(format!(
                    "deprecated Liquid model '{m}'; use 'd1.3-ultra' (or 'd1.2-ultra' / 'd1.2')"
                )));
            }
        }
        Ok(())
    }

    pub fn safe_view(&self) -> SafeConfigView {
        SafeConfigView {
            preset: self.preset,
            hitl_mode: self.hitl_mode,
            max_cost_usd: self.max_cost_usd,
            vision: SafeVisionConfigView {
                base_url: self.vision.base_url.clone(),
                model: self.vision.model.clone(),
                key_configured: self
                    .vision
                    .api_key
                    .as_deref()
                    .is_some_and(|k| !k.trim().is_empty()),
                key_hint: mask_key(self.vision.api_key.as_deref()),
                reasoning_effort: self.vision.reasoning_effort.clone(),
                max_tokens: self.vision.max_tokens,
                concurrency: self.vision.concurrency,
            },
            decisions: SafeDecisionsConfigView {
                provider: self.decisions.provider,
                base_url: self.decisions.base_url.clone(),
                model: self.decisions.model.clone(),
                key_configured: self
                    .decisions
                    .api_key
                    .as_deref()
                    .is_some_and(|k| !k.trim().is_empty()),
                key_hint: mask_key(self.decisions.api_key.as_deref()),
                supports_boxes: self.decisions.provider == DecisionsProviderKind::Liquid,
            },
            epub: self.epub.clone(),
        }
    }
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

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SafeDecisionsConfigView {
    pub provider: DecisionsProviderKind,
    pub base_url: String,
    pub model: String,
    pub key_configured: bool,
    pub key_hint: Option<String>,
    pub supports_boxes: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SafeConfigView {
    pub preset: Preset,
    pub hitl_mode: HitlMode,
    pub max_cost_usd: f64,
    pub vision: SafeVisionConfigView,
    pub decisions: SafeDecisionsConfigView,
    pub epub: EpubConfig,
}
