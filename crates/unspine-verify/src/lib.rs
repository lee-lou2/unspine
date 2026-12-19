//! Multi-tier verification engine (Tier 0 deterministic, Tier 1 Decisions, Tier 2 repair/HITL, Tier 3 book audit).

pub mod book_audit;
pub mod hitl;
pub mod tier0;
pub mod tier1;
