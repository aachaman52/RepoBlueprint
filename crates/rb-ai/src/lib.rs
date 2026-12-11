//! Unused AI provider trait stub for RepoBlueprint.
//!
//! RepoBlueprint runs 100% offline and deterministically without any LLM, AI API,
//! or HTTP dependencies.

use rb_core::RbError;
use thiserror::Error;

/// Placeholder request payload for a future optional intelligence adapter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AiRequest {
    pub prompt: String,
    pub max_tokens: Option<usize>,
}

/// Placeholder response payload for a future optional intelligence adapter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AiResponse {
    pub verified_facts: Vec<String>,
    pub interpretation: String,
    pub unresolved: Vec<String>,
}

/// Errors returned by future [`AiProvider`] implementations.
#[derive(Debug, Error)]
pub enum AiError {
    #[error("AI provider layer is disabled (deterministic offline mode only)")]
    NotImplemented,

    #[error("core error: {0}")]
    Core(#[from] RbError),
}

/// Stubbed provider trait (unused by `rb-engine` and `apps/cli`).
pub trait AiProvider: Send + Sync {
    fn name(&self) -> &str;
    fn generate(&self, request: &AiRequest) -> Result<AiResponse, AiError>;
}
