use async_trait::async_trait;

use crate::error::ProviderError;

/// Text embedding port.
///
/// Production hosts can plug a real model (HTTP sidecar, ONNX, candle). The
/// offline adapter ships a deterministic hash embedding so the engine always
/// runs without network access.
#[async_trait]
pub trait EmbeddingProvider: Send + Sync {
    async fn embed(&self, text: &str) -> Result<Vec<f32>, ProviderError>;

    fn dimensions(&self) -> usize;
}
