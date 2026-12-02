//! Technical signal detection: error type, component, operation and failure mode.

use super::lexicon::{COARSE_NEGATIVE, COARSE_POSITIVE, DETAIL_NEGATIVE, DETAIL_POSITIVE};
use super::matchers::{
    contains_any, COMPONENT_RE, DIGITS_RE, ERROR_TYPE_RE, HEX_RE, OPERATION_RE, TECH_PATTERNS,
};
use crate::domain::{Sentiment, SignalType, TechnicalInfo};

pub(super) fn detailed_sentiment(text: &str) -> Sentiment {
    let negative = DETAIL_NEGATIVE
        .iter()
        .filter(|word| text.contains(**word))
        .count();
    let positive = DETAIL_POSITIVE
        .iter()
        .filter(|word| text.contains(**word))
        .count();

    if negative > positive {
        Sentiment::Negative
    } else if positive > negative {
        Sentiment::Positive
    } else {
        Sentiment::Neutral
    }
}

fn camel_to_snake(value: &str) -> String {
    let mut out = String::with_capacity(value.len() + 4);

    for (index, character) in value.chars().enumerate() {
        if character.is_ascii_uppercase() && index > 0 {
            out.push('_');
        }
        out.extend(character.to_lowercase());
    }

    out
}

fn fingerprint(text: &str, mode: &str) -> String {
    let digits = DIGITS_RE.replace_all(text, "#");
    let hex = HEX_RE.replace_all(&digits, "#");
    let cleaned: String = hex.chars().take(180).collect();

    format!("{mode}:{cleaned}")
}

pub(super) fn detect_technical(text: &str) -> TechnicalInfo {
    let hits: Vec<&'static str> = TECH_PATTERNS
        .iter()
        .filter(|(_, pattern)| pattern.is_match(text))
        .map(|(mode, _)| *mode)
        .collect();

    if hits.is_empty() {
        return TechnicalInfo::default();
    }

    let primary = hits[0];
    let error_type = ERROR_TYPE_RE.captures(text).map(|captures| {
        let raw = captures[1].to_lowercase();
        match raw.as_str() {
            "typeerror" => "TypeError".to_string(),
            "referenceerror" => "ReferenceError".to_string(),
            "syntaxerror" => "SyntaxError".to_string(),
            "rangeerror" => "RangeError".to_string(),
            _ => captures[1].to_string(),
        }
    });

    let mut technical = TechnicalInfo {
        failure_mode: primary.to_string(),
        signals: hits.iter().map(|mode| (*mode).to_string()).collect(),
        language: error_type.as_ref().map(|_| "javascript".to_string()),
        error_type,
        fingerprint: fingerprint(text, primary),
        ..TechnicalInfo::default()
    };

    if technical.has("javascript_runtime_error") {
        technical.component = COMPONENT_RE
            .captures(text)
            .map(|captures| captures[1].to_lowercase());
        technical.operation = OPERATION_RE
            .captures(text)
            .map(|captures| camel_to_snake(&captures[1]));
        technical.user_impact_confidence = Some(0.72);
    }

    technical
}

pub(super) fn classify_signal_type(text: &str, technical: &TechnicalInfo) -> SignalType {
    if !technical.is_empty() {
        return SignalType::TechnicalError;
    }

    if contains_any(
        text,
        &["http ", "status code", "request failed", "endpoint"],
    ) {
        return SignalType::SystemEvent;
    }

    if contains_any(text, &["slow", "latency", "takes ", "timeout", "timed out"]) {
        return SignalType::PerformanceEvent;
    }

    if contains_any(
        text,
        &[
            "please add",
            "would like",
            "feature request",
            "need a feature",
        ],
    ) {
        return SignalType::Request;
    }

    if contains_any(text, COARSE_POSITIVE) {
        return SignalType::Praise;
    }

    if contains_any(text, COARSE_NEGATIVE) {
        return SignalType::Complaint;
    }

    SignalType::UserFeedback
}

pub(super) fn failure_mode(intent: Option<&str>) -> String {
    match intent {
        Some("usability") => "usability_issue",
        Some("performance") => "performance_degradation",
        Some("bug") => "functional_failure",
        _ => "unspecified",
    }
    .to_string()
}
