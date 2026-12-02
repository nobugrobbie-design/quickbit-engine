//! Shared scoring helpers.

use super::util::{clamp01, round2};
use crate::domain::Severity;

pub(super) fn severity_value(severity: Severity) -> f32 {
    match severity {
        Severity::Low => 0.25,
        Severity::Medium => 0.5,
        Severity::High => 0.8,
        Severity::Critical => 1.0,
    }
}

pub(super) fn priority_for(confidence: f32) -> &'static str {
    if confidence >= 0.85 {
        "critical"
    } else if confidence >= 0.70 {
        "high"
    } else if confidence >= 0.50 {
        "medium"
    } else {
        "low"
    }
}

pub(super) fn calculate_confidence(
    semantic: f32,
    impact: f32,
    severity: f32,
    recurrence: f32,
    trend: f32,
    evidence_strength: f32,
) -> f32 {
    let score = clamp01(semantic) * 0.25
        + clamp01(impact) * 0.15
        + clamp01(severity) * 0.15
        + clamp01(recurrence) * 0.15
        + clamp01(trend) * 0.15
        + clamp01(evidence_strength) * 0.15;

    round2(clamp01(score))
}
