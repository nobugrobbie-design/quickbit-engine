//! Offline adapters.
//!
//! These adapters make the engine runnable with zero network access and zero
//! configuration:
//!
//! - [`HashEmbedding`] — deterministic, normalized bag-of-tokens embedding.
//! - [`WhatlangDetector`] — pure-Rust language detection.
//! - [`NoopLlm`] — satisfies the LLM port without ever calling a model.
//! - [`FixedClock`] / [`SequentialIds`] — deterministic time and ids for tests
//!   and reproducible replays.

mod embedding;
mod language;
mod llm;
mod runtime;

pub use embedding::HashEmbedding;
pub use language::WhatlangDetector;
pub use llm::NoopLlm;
pub use runtime::{FixedClock, SequentialIds};

#[cfg(test)]
mod tests;
