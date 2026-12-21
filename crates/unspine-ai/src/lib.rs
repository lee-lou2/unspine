//! AI provider clients: OpenAI-schema Vision LLM (`vlm`), book-level editor (`book_editor`),
//! deterministic page-layout helpers (`layout`), AIMD rate limiter + flat-file cache, and offline `replay`.

pub mod book_editor;
pub mod cache;
pub mod layout;
pub mod ratelimit;
pub mod replay;
pub mod vlm;

pub use book_editor::run_book_editor_with_rules;
pub use vlm::format_rules_prompt_section;
