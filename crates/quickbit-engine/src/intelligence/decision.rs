//! Decision scoring, priority and ranking.

use serde_json::json;

use super::util::{pct, round2};
use super::IntelligenceEngine;
use crate::domain::{Decision, Recommendation};

impl<'a> IntelligenceEngine<'a> {
    pub(super) fn build_decision(
        &self,
        recommendation: &Recommendation,
        root_cause: Option<&str>,
        previous: Option<&Decision>,
    ) -> Decision {
        let case = &recommendation.insight.case;
        let evidence = if recommendation.evidence.is_empty() {
            case.evidence_strength
        } else {
            recommendation
                .evidence
                .iter()
                .map(|item| item.score)
                .sum::<f32>()
                / recommendation.evidence.len() as f32
        };

        let score = round2(
            (case.severity_score * 0.35
                + recommendation.confidence * 0.20
                + case.recurrence_score * 0.15
                + evidence * 0.15
                + case.impact_score * 0.10
                + case.trend_score * 0.05)
                .min(1.0),
        );

        let priority = decision_priority(
            score,
            case.severity_score,
            case.recurrence_score,
            case.total_signals,
            evidence,
        );

        let reason = format!(
            "{} related signals, {} negative, severity {}, recurrence {}, evidence {}, trend {}, confidence {}.",
            case.total_signals,
            case.negative_signals,
            pct(case.severity_score),
            pct(case.recurrence_score),
            pct(evidence),
            pct(case.trend_score),
            pct(recommendation.confidence),
        );

        let version = previous.map_or(1, |decision| decision.version.saturating_add(1));
        let narrative = json!({
            "title": case.title,
            "priority": priority,
            "summary": format!(
                "{} signals were consolidated into one {} problem. Severity is {}, recurrence is {}.",
                case.total_signals,
                case.category.as_deref().unwrap_or("product"),
                pct(case.severity_score),
                pct(case.recurrence_score),
            ),
            "action": recommendation.action,
            "root_cause": root_cause,
            "confidence": recommendation.confidence,
            "source": "deterministic",
        });

        Decision {
            id: previous.map_or_else(|| self.ids.new_id(), |decision| decision.id),
            rank: 0,
            score,
            priority: priority.to_string(),
            confidence: recommendation.confidence,
            version,
            reason: reason.clone(),
            root_cause: root_cause.map(str::to_string),
            narrative: Some(narrative),
            rationale: Some(reason),
            evidence: None,
            recommendation: recommendation.clone(),
        }
    }

    pub(super) fn rank(&self, mut decisions: Vec<Decision>) -> Vec<Decision> {
        decisions.sort_by(|a, b| {
            priority_order(&b.priority)
                .cmp(&priority_order(&a.priority))
                .then_with(|| b.score.total_cmp(&a.score))
        });

        for (index, decision) in decisions.iter_mut().enumerate() {
            decision.rank = index as u32 + 1;
        }

        decisions
    }
}

fn priority_order(priority: &str) -> u8 {
    match priority {
        "critical" => 4,
        "high" => 3,
        "medium" => 2,
        _ => 1,
    }
}

fn decision_priority(
    score: f32,
    severity: f32,
    recurrence: f32,
    total: usize,
    evidence: f32,
) -> &'static str {
    if score >= 0.78 || (severity >= 0.90 && total >= 3) {
        "critical"
    } else if score >= 0.60
        || (severity >= 0.75 && recurrence >= 0.50)
        || (severity >= 0.80 && evidence >= 0.45)
    {
        "high"
    } else if score >= 0.40 {
        "medium"
    } else {
        "low"
    }
}
