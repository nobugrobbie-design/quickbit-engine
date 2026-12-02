//! Signal quality, severity and semantic confidence.

use super::lexicon::{ENTITY_TERMS, KEYWORD_STOP};
use super::matchers::{contains_any, KEYWORD_RE};
use crate::domain::{Severity, SignalType, TechnicalInfo};

pub(super) fn severity(
    text: &str,
    signal_type: SignalType,
    intent: Option<&str>,
    technical: &TechnicalInfo,
) -> Severity {
    if !technical.is_empty() {
        if technical.has("http_5xx") || technical.has("database_error") {
            return Severity::Critical;
        }
        if technical.has("javascript_runtime_error") {
            return Severity::High;
        }
        return Severity::Medium;
    }

    if intent == Some("bug")
        && contains_any(
            text,
            &[
                "cannot", "can't", "unable", "blocked", "crash", "broken", "broke", "failing",
                "falhando", "falhou",
            ],
        )
    {
        return Severity::High;
    }

    if signal_type == SignalType::PerformanceEvent || intent == Some("performance") {
        return Severity::Medium;
    }

    if intent == Some("usability") {
        return Severity::Low;
    }

    if intent == Some("bug") {
        Severity::Medium
    } else {
        Severity::Low
    }
}

pub(super) fn keywords(text: &str) -> Vec<String> {
    let mut values: Vec<String> = Vec::new();

    for found in KEYWORD_RE.find_iter(text) {
        let token = found.as_str();
        if token.chars().count() > 2
            && !KEYWORD_STOP.contains(&token)
            && !values.iter().any(|value| value.as_str() == token)
        {
            values.push(token.to_string());
            if values.len() == 16 {
                break;
            }
        }
    }

    values
}

pub(super) fn entities(text: &str, category: Option<&str>) -> Vec<String> {
    let mut values: Vec<String> = Vec::new();

    for term in ENTITY_TERMS {
        if text.contains(*term) && !values.iter().any(|value| value.as_str() == *term) {
            values.push((*term).to_string());
        }
    }

    if let Some(category) = category {
        if !values.iter().any(|value| value.as_str() == category) {
            values.push(category.to_string());
        }
    }

    values
}

pub(super) fn quality_score(
    text: &str,
    signal_type: SignalType,
    technical: &TechnicalInfo,
    keywords: &[String],
) -> f32 {
    let words = text.split_whitespace().count();
    let mut score = 0.35_f32;

    if words >= 4 {
        score += 0.15;
    }
    if words >= 8 {
        score += 0.10;
    }
    if !keywords.is_empty() {
        score += 0.10;
    }
    if !technical.is_empty() {
        score += 0.20;
    }
    if !matches!(signal_type, SignalType::Unknown | SignalType::Complaint) {
        score += 0.05;
    }

    score.min(1.0)
}

pub(super) fn semantic_confidence(
    category: Option<&str>,
    intent: Option<&str>,
    signal_type: SignalType,
    technical: &TechnicalInfo,
    quality: f32,
) -> f32 {
    let mut score = quality * 0.55;

    if category.is_some() {
        score += 0.20;
    }
    if intent.is_some() {
        score += 0.15;
    }
    if signal_type != SignalType::Unknown {
        score += 0.10;
    }
    if !technical.is_empty() {
        score = score.max(0.90);
    }

    score.min(1.0)
}

pub(super) fn semantic_text(
    content: &str,
    category: Option<&str>,
    intent: Option<&str>,
    failure_mode: &str,
    signal_type: SignalType,
    keywords: &[String],
) -> String {
    let mut parts: Vec<String> = Vec::new();

    if !content.is_empty() {
        parts.push(content.to_string());
    }
    if let Some(category) = category {
        parts.push(category.to_string());
    }
    if let Some(intent) = intent {
        parts.push(intent.to_string());
    }
    if !failure_mode.is_empty() {
        parts.push(failure_mode.to_string());
    }
    parts.push(signal_type.as_str().to_string());
    if !keywords.is_empty() {
        parts.push(keywords.join(" "));
    }

    parts.join(" | ")
}
