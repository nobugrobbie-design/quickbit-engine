use thiserror::Error;

/// Errors raised by a [`crate::ports::SignalStore`] adapter.
#[derive(Debug, Clone, Error)]
#[error("{message}")]
pub struct StoreError {
    pub message: String,
}

impl StoreError {
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }
}

/// Errors raised by an embedding, LLM, or language-detection adapter.
#[derive(Debug, Clone, Error)]
#[error("{message}")]
pub struct ProviderError {
    pub message: String,
}

impl ProviderError {
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }
}

/// Errors raised by the engine itself.
#[derive(Debug, Error)]
pub enum EngineError {
    #[error("scope id must not be empty")]
    EmptyScope,

    #[error("engine is missing a required component: {0}")]
    MissingComponent(&'static str),

    #[error("not found: {0}")]
    NotFound(String),

    #[error(transparent)]
    Store(#[from] StoreError),

    #[error(transparent)]
    Provider(#[from] ProviderError),
}
