//! AI provider clients: Decisions (`liquid` d1.3-ultra, `openai` gpt-6-luna, `openai_compat`),
//! OpenAI-schema Vision LLM (`vlm`), AIMD rate limiter + flat-file cache, and offline `replay`.

pub mod book_editor;
pub mod cache;
pub mod decisions;
pub mod ratelimit;
pub mod replay;
pub mod vlm;
