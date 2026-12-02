use async_trait::async_trait;
use serde_json::Value;

use crate::error::ProviderError;

/// Optional LLM port.
///
/// The engine is fully functional without it. The port is defined now so hosts
/// can prepare adapters; the enrichment stage will consult it in the next
/// milestone, only for ambiguous human language, never overriding
/// deterministic technical facts.
#[async_trait]
pub trait LlmProvider: Send + Sync {
    /// Returns a JSON object produced by the model, or `None` when the provider
    /// has no answer.
    async fn complete_json(
        &self,
        system: &str,
        prompt: &str,
    ) -> Result<Option<Value>, ProviderError>;
}
