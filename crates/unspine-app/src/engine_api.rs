//! Frozen interface between the conversion pipeline (`pipeline.rs`) and Axum Web Studio (`server/`).

use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use tokio::sync::broadcast;
use unspine_core::{
    AppConfig, AppError, BatchSnapshot, ChatScope, ChatStateResponse, ChatTurnResponse,
    ChatUndoResponse, ConversionRule, HitlMode, JobEvent, JobSnapshot, NormBox, PageBlocksResponse,
    Preset, ReaderProfile, ReviewAction, ReviewItem, RuleSet, SafeConfigView, VerifyReport,
};

use crate::chat_edit::GlobalRuleRef;
use crate::rules_store::{CreateRuleRequest, RulesListResponse, UpdateRuleRequest};

#[derive(Debug, Clone, Default)]
pub struct JobUploadOptions {
    pub preset: Option<Preset>,
    pub hitl_mode: Option<HitlMode>,
    pub reader_profile: Option<ReaderProfile>,
    pub horizontalize_vertical: Option<bool>,
    pub owner_token: Option<String>,
    pub rules: Option<RuleSet>,
}

#[derive(Debug, Clone)]
pub struct UploadedPdf {
    pub filename: String,
    pub bytes: Vec<u8>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConfigPatch {
    pub preset: Option<Preset>,
    pub hitl_mode: Option<HitlMode>,
    pub max_cost_usd: Option<f64>,
    pub vision_base_url: Option<String>,
    pub vision_model: Option<String>,
    pub vision_api_key: Option<String>,
    pub vision_reasoning_effort: Option<String>,
    pub vision_max_tokens: Option<u32>,
    pub vision_concurrency: Option<usize>,
    pub reader_profile: Option<ReaderProfile>,
    pub horizontalize_vertical: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConnectionTestResult {
    pub vision_ok: bool,
    pub vision_detail: String,
    pub vision_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChapterSummary {
    pub id: String,
    pub title: String,
    pub start_page: u32,
    pub end_page: u32,
    pub writing_direction: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResolveReviewOutcome {
    pub review: ReviewItem,
    pub auto_resolved_ids: Vec<String>,
    pub updated_chapter_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SampleInfo {
    pub id: String,
    pub title: String,
    pub language: String,
    pub description: String,
    pub pages: u32,
}

#[async_trait]
pub trait EngineHandle: Send + Sync {
    async fn submit_files(
        &self,
        files: Vec<UploadedPdf>,
        dry_run: bool,
    ) -> Result<BatchSnapshot, AppError>;

    async fn submit_files_for_client(
        &self,
        files: Vec<UploadedPdf>,
        dry_run: bool,
        _client_ip: &str,
        _options: JobUploadOptions,
    ) -> Result<BatchSnapshot, AppError> {
        self.submit_files(files, dry_run).await
    }

    async fn check_upload_admission(
        &self,
        _client_ip: &str,
        _requested_jobs: usize,
        _dry_run: bool,
    ) -> Result<(), AppError> {
        Ok(())
    }

    async fn cleanup_expired_jobs(&self, _ttl_secs: u64) -> usize {
        0
    }

    async fn list_samples(&self) -> Vec<SampleInfo>;

    async fn submit_sample(&self, sample_id: &str, mode: &str) -> Result<JobSnapshot, AppError>;

    async fn submit_sample_with_owner(
        &self,
        sample_id: &str,
        mode: &str,
        _owner_token: Option<String>,
    ) -> Result<JobSnapshot, AppError> {
        self.submit_sample(sample_id, mode).await
    }

    async fn list_jobs(&self) -> Vec<JobSnapshot>;

    async fn list_jobs_for_owner(&self, _owner_token: Option<&str>) -> Vec<JobSnapshot> {
        self.list_jobs().await
    }

    async fn job_owner(&self, _job_id: &str) -> Option<String> {
        None
    }

    async fn batch_owner(&self, _batch_id: &str) -> Option<String> {
        None
    }

    async fn get_job(&self, job_id: &str) -> Result<JobSnapshot, AppError>;

    async fn get_job_history(
        &self,
        job_id: &str,
        after_seq: u64,
    ) -> Result<Vec<JobEvent>, AppError>;

    fn subscribe_job_events(&self, job_id: &str) -> Option<broadcast::Receiver<JobEvent>>;

    fn subscribe_all_events(&self) -> broadcast::Receiver<JobEvent>;

    async fn pause_job(&self, job_id: &str) -> Result<JobSnapshot, AppError>;

    async fn resume_job(&self, job_id: &str) -> Result<JobSnapshot, AppError>;

    async fn cancel_job(&self, job_id: &str) -> Result<JobSnapshot, AppError>;

    async fn list_reviews(
        &self,
        job_id: &str,
        status_filter: Option<&str>,
    ) -> Result<Vec<ReviewItem>, AppError>;

    async fn resolve_review(
        &self,
        job_id: &str,
        review_id: &str,
        action: ReviewAction,
    ) -> Result<ResolveReviewOutcome, AppError>;

    async fn get_config(&self) -> SafeConfigView;

    async fn update_config(&self, patch: ConfigPatch) -> Result<SafeConfigView, AppError>;

    async fn test_config(&self) -> ConnectionTestResult;

    async fn get_raw_config(&self) -> AppConfig;

    async fn get_page_image(
        &self,
        job_id: &str,
        page_num: u32,
        hd: bool,
    ) -> Result<(Vec<u8>, &'static str), AppError>;

    async fn get_page_crop(
        &self,
        job_id: &str,
        page_num: u32,
        bbox: NormBox,
        halo_px: u32,
    ) -> Result<(Vec<u8>, &'static str), AppError>;

    async fn get_asset(&self, job_id: &str, asset_id: &str) -> Result<(Vec<u8>, String), AppError>;

    async fn list_chapters(&self, job_id: &str) -> Result<Vec<ChapterSummary>, AppError>;

    async fn render_chapter_html(&self, job_id: &str, chapter_id: &str)
    -> Result<String, AppError>;

    async fn get_epub_css(&self, job_id: &str) -> Result<String, AppError>;

    async fn get_epub_bytes(&self, job_id: &str) -> Result<(String, Vec<u8>), AppError>;

    async fn get_batch_zip(&self, batch_id: &str) -> Result<Vec<u8>, AppError>;

    async fn get_verify_report(&self, job_id: &str) -> Result<VerifyReport, AppError>;

    async fn list_rules(&self, _session_key: Option<&str>) -> RulesListResponse {
        RulesListResponse {
            storage_mode: "server",
            max_rules: 50,
            max_active_rules: 20,
            presets: crate::rules_store::preset_rule_views(),
            rules: Vec::new(),
        }
    }

    async fn create_rule(
        &self,
        _session_key: Option<&str>,
        _req: CreateRuleRequest,
    ) -> Result<(ConversionRule, Vec<ConversionRule>), AppError> {
        Err(AppError::Other("rules store unavailable".into()))
    }

    async fn check_rule_write_rate(&self, _client_ip: &str) -> Result<Option<String>, AppError> {
        Ok(None)
    }

    async fn create_rule_for_ip(
        &self,
        session_key: Option<&str>,
        _ip_bucket: Option<&str>,
        req: CreateRuleRequest,
    ) -> Result<(ConversionRule, Vec<ConversionRule>), AppError> {
        self.create_rule(session_key, req).await
    }

    async fn update_rule(
        &self,
        _session_key: Option<&str>,
        _id: &str,
        _patch: UpdateRuleRequest,
    ) -> Result<(ConversionRule, Vec<ConversionRule>), AppError> {
        Err(AppError::Other("rules store unavailable".into()))
    }

    async fn delete_rule(
        &self,
        _session_key: Option<&str>,
        _id: &str,
    ) -> Result<Vec<ConversionRule>, AppError> {
        Err(AppError::Other("rules store unavailable".into()))
    }

    async fn effective_upload_rules(
        &self,
        _session_key: Option<&str>,
        global_override: Option<&RuleSet>,
        doc_rules: Option<&RuleSet>,
        bypass_global: bool,
    ) -> RuleSet {
        let base = if bypass_global {
            RuleSet::default()
        } else {
            global_override.cloned().unwrap_or_default()
        };
        let doc = doc_rules.cloned().unwrap_or_default();
        RuleSet::merge_precedence(&base, &doc)
    }

    async fn get_chat_state(&self, _job_id: &str) -> Result<ChatStateResponse, AppError> {
        Err(AppError::Other("chat not available".into()))
    }

    async fn get_page_blocks(
        &self,
        _job_id: &str,
        _page_num: u32,
    ) -> Result<PageBlocksResponse, AppError> {
        Err(AppError::Other("page blocks not available".into()))
    }

    async fn post_chat_turn(
        &self,
        _job_id: &str,
        _message: String,
        _scope: ChatScope,
        _active_global_rules: Vec<GlobalRuleRef>,
        _client_ip: &str,
        _session_key: Option<&str>,
    ) -> Result<ChatTurnResponse, AppError> {
        Err(AppError::Other("chat not available".into()))
    }

    async fn undo_chat_turn(&self, _job_id: &str) -> Result<ChatUndoResponse, AppError> {
        Err(AppError::Other("chat undo not available".into()))
    }
}
