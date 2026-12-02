//! LLM port implementation that never calls a model.

use async_trait::async_trait;
use quickbit_engine::error::ProviderError;
use quickbit_engine::ports::LlmProvider;
use serde_json::Value;

/// LLM port implementation that never calls a model.
///
/// Use it when the host has not configured a provider. The rules layer already
/// produces a complete enrichment, so the engine stays fully functional.
#[derive(Debug, Clone, Copy, Default)]
pub struct NoopLlm;

#[async_trait]
impl LlmProvider for NoopLlm {
    async fn complete_json(
        &self,
        _system: &str,
        _prompt: &str,
    ) -> Result<Option<Value>, ProviderError> {
        Ok(None)
    }
}
