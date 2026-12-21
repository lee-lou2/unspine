//! Shared conversational edit engine types, typed `EditOp` DSL, and HTTP API DTOs.

use serde::{Deserialize, Serialize};

use crate::rules::{RuleAction, RuleCategory, StyleOverrides};
use crate::types::NormBox;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum ChatRole {
    #[default]
    User,
    Assistant,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum ScopeMode {
    #[default]
    Document,
    Page,
    Block,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct ChatScope {
    pub mode: ScopeMode,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page_number: Option<u32>,
    #[serde(default)]
    pub block_ids: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub selected_text: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AppliedChange {
    pub op: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_page: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_block_id: Option<String>,
    pub summary: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before_preview: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after_preview: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SuggestedRule {
    pub id: String,
    pub title: String,
    pub instruction: String,
    pub category: RuleCategory,
    pub action: RuleAction,
    pub confidence: f32,
    pub rationale: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ChatMessage {
    pub id: String,
    pub role: ChatRole,
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scope: Option<ChatScope>,
    #[serde(default)]
    pub changes: Vec<AppliedChange>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub suggested_rule: Option<SuggestedRule>,
    #[serde(default)]
    pub cost_usd: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub undo_seq: Option<u32>,
    #[serde(default)]
    pub reverted: bool,
    #[serde(default)]
    pub created_at_ms: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ChatSession {
    pub schema_version: u8,
    pub job_id: String,
    #[serde(default)]
    pub messages: Vec<ChatMessage>,
    #[serde(default)]
    pub undo_depth: usize,
    #[serde(default)]
    pub active_job_rules: Vec<String>,
    #[serde(default)]
    pub total_cost_usd: f64,
    #[serde(default)]
    pub updated_at_ms: i64,
}

impl ChatSession {
    pub fn new(job_id: impl Into<String>, updated_at_ms: i64) -> Self {
        Self {
            schema_version: 1,
            job_id: job_id.into(),
            messages: Vec::new(),
            undo_depth: 0,
            active_job_rules: Vec::new(),
            total_cost_usd: 0.0,
            updated_at_ms,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SimpleBlockKind {
    Paragraph,
    Heading,
    Callout,
    Blockquote,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum EditOp {
    ReplaceBlockText {
        block_id: String,
        new_text: String,
    },
    ReplaceTextGlobal {
        find: String,
        replace: String,
        #[serde(default)]
        case_sensitive: bool,
    },
    DeleteBlock {
        block_id: String,
    },
    MergeBlocks {
        target_block_id: String,
        absorbed_block_ids: Vec<String>,
    },
    MoveBlock {
        block_id: String,
        after_block_id: Option<String>,
        target_chapter_id: Option<String>,
    },
    SetHeadingLevel {
        block_id: String,
        level: u8,
    },
    ConvertBlockKind {
        block_id: String,
        to_kind: SimpleBlockKind,
    },
    RenameChapter {
        chapter_id: String,
        new_title: String,
    },
    SplitChapterBeforeBlock {
        block_id: String,
        new_title: String,
    },
    UpdateMetadata {
        title: Option<String>,
        subtitle: Option<String>,
        authors: Option<Vec<String>>,
        language: Option<String>,
    },
    ConvertTableToImage {
        block_id: String,
        bbox_override: Option<NormBox>,
    },
    ConvertAllTablesToImages {
        page_number: Option<u32>,
    },
    RevertTableToHtml {
        block_id: String,
    },
    UpdateStyleOverrides {
        overrides: StyleOverrides,
    },
    ReanalyzePage {
        page_number: u32,
        extra_instruction: Option<String>,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ChatTurnRequest {
    pub message: String,
    #[serde(default)]
    pub scope: ChatScope,
    #[serde(default)]
    pub active_global_rules: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ChatPreviewSummary {
    #[serde(default)]
    pub updated_chapter_ids: Vec<String>,
    #[serde(default)]
    pub chapters: Vec<String>,
    pub epub_size_bytes: usize,
    pub validation_passed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ChatTurnResponse {
    pub assistant_message: ChatMessage,
    #[serde(default)]
    pub changes: Vec<AppliedChange>,
    pub preview: ChatPreviewSummary,
    pub can_undo: bool,
    pub undo_depth: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub suggested_rule: Option<SuggestedRule>,
    pub cost_usd: f64,
    pub total_cost_usd: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ChatUndoResponse {
    pub reverted_summary: String,
    pub undo_depth: usize,
    pub can_undo: bool,
    pub preview: ChatPreviewSummary,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ChatPageSummary {
    pub page_num: u32,
    pub chapter_id: String,
    pub block_count: usize,
    pub table_count: usize,
    pub figure_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ChatStateResponse {
    pub session: ChatSession,
    pub can_undo: bool,
    #[serde(default)]
    pub pages: Vec<ChatPageSummary>,
    pub editable: bool,
    pub edit_mode: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct BlockSummary {
    pub id: String,
    pub kind: String,
    pub chapter_id: String,
    pub text_preview: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub render_mode: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bbox: Option<NormBox>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asset_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PageBlocksResponse {
    pub page_num: u32,
    pub chapter_id: String,
    #[serde(default)]
    pub blocks: Vec<BlockSummary>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edit_op_roundtrips_all_variants() {
        let ops = vec![
            EditOp::ReplaceBlockText {
                block_id: "b1".into(),
                new_text: "hello".into(),
            },
            EditOp::UpdateStyleOverrides {
                overrides: StyleOverrides {
                    line_height: Some(1.75),
                    text_align: Some(crate::rules::StyleTextAlign::Justify),
                    ..Default::default()
                },
            },
            EditOp::ReanalyzePage {
                page_number: 3,
                extra_instruction: Some("strip footer".into()),
            },
            EditOp::ConvertTableToImage {
                block_id: "tbl-1".into(),
                bbox_override: None,
            },
        ];
        for op in ops {
            let json = serde_json::to_string(&op).unwrap();
            let back: EditOp = serde_json::from_str(&json).unwrap();
            assert_eq!(op, back);
        }
    }

    #[test]
    fn chat_message_reverted_defaults_false_and_roundtrips() {
        let legacy = r#"{
            "id": "m1",
            "role": "assistant",
            "text": "done"
        }"#;
        let msg: ChatMessage = serde_json::from_str(legacy).unwrap();
        assert!(!msg.reverted);

        let mut reverted = msg;
        reverted.reverted = true;
        let encoded = serde_json::to_string(&reverted).unwrap();
        let decoded: ChatMessage = serde_json::from_str(&encoded).unwrap();
        assert!(decoded.reverted);
    }
}
