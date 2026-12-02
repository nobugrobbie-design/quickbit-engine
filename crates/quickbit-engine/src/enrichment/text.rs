use std::sync::LazyLock;

use regex::Regex;

use crate::config::EngineConfig;
use crate::domain::Signal;

static REPEATED_PUNCTUATION: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"[!?.,]{2,}").expect("valid repeated punctuation regex"));

/// Lowercases, collapses whitespace, and removes repeated punctuation.
///
/// Mirrors `NormalizeStage` from the Python engine.
pub fn normalize_content(text: &str) -> String {
    let lowered = text.trim().to_lowercase();
    let collapsed = lowered.split_whitespace().collect::<Vec<_>>().join(" ");
    REPEATED_PUNCTUATION
        .replace_all(&collapsed, "")
        .into_owned()
}

/// Marks a signal valid/invalid and records human-readable errors.
///
/// Mirrors `ValidateStage` from the Python engine.
pub fn validate_content(signal: &mut Signal, config: &EngineConfig) {
    signal.validation_errors.clear();
    signal.valid = true;

    let content = signal.content.trim();
    let length = content.chars().count();

    if content.is_empty() {
        signal.valid = false;
        signal
            .validation_errors
            .push("Content cannot be empty.".to_string());
    }

    if length < config.min_content_length {
        signal.valid = false;
        signal
            .validation_errors
            .push("Content is too short.".to_string());
    }

    if length > config.max_content_length {
        signal.valid = false;
        signal
            .validation_errors
            .push("Content is too long.".to_string());
    }
}
