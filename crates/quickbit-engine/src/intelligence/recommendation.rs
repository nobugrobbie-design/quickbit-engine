//! Prediction and recommendation construction.

use super::util::round2;
use super::IntelligenceEngine;
use crate::domain::{Case, Evidence, Insight, Memory, Prediction, Recommendation};

impl<'a> IntelligenceEngine<'a> {
    pub(super) fn build_prediction(&self, case: &Case) -> Prediction {
        let probability = (0.35
            + case.severity_score * 0.25
            + case.trend_score * 0.25
            + case.recurrence_score * 0.15)
            .min(0.99);

        let risk = if probability >= 0.80 {
            "high"
        } else if probability >= 0.60 {
            "medium"
        } else {
            "low"
        };

        let statement = if case.trend_score >= 0.60 {
            "the issue is likely to continue growing"
        } else {
            "the issue is likely to persist if not addressed"
        };

        Prediction {
            id: self.ids.new_id(),
            statement: statement.to_string(),
            risk: risk.to_string(),
            probability: round2(probability),
            horizon_hours: 24,
            drivers: vec![
                format!("severity={:.2}", case.severity_score),
                format!("trend={:.2}", case.trend_score),
                format!("recurrence={:.2}", case.recurrence_score),
            ],
        }
    }

    pub(super) fn build_recommendation(
        &self,
        insight: &Insight,
        evidence: Vec<Evidence>,
        prediction: Option<Prediction>,
        memory: Option<&Memory>,
        root_cause: Option<&str>,
        previous: Option<&Recommendation>,
    ) -> Recommendation {
        let intent = insight.case.intent.as_deref().unwrap_or("");
        let category = insight.case.category.as_deref().unwrap_or("product");

        let (action, reason) = if insight.case.multi_layer {
            let layers = insight.case.layers.join(" and ");
            let modes = insight.case.failure_modes.join(", ");
            (
                format!("Investigate {category} flow across {layers}"),
                format!(
                    "{} Frontend and backend failures co-occur in the {category} workflow ({modes}); investigate them together before treating them as isolated defects.",
                    insight.description
                ),
            )
        } else {
            let action = memory.map_or_else(
                || format!("{} {category}", action_for(intent)),
                |memory| memory.action.clone(),
            );
            let reason = if let Some(root_cause) = root_cause {
                if intent == "bug" || intent == "performance" {
                    format!(
                        "{} Most supported explanation: {root_cause}",
                        insight.description
                    )
                } else {
                    insight.description.clone()
                }
            } else {
                insight.description.clone()
            };
            (action, reason)
        };

        let expected_impact =
            (insight.case.impact_score * 0.6 + insight.case.severity_score * 0.4).min(1.0);
        let effort = if intent == "feature_request" || intent == "request" {
            0.8
        } else if intent == "bug" {
            0.4
        } else {
            0.5
        };
        let risk = 1.0 - insight.confidence;

        Recommendation {
            id: previous.map_or_else(|| self.ids.new_id(), |recommendation| recommendation.id),
            title: insight.title.clone(),
            priority: insight.urgency.clone(),
            action,
            reason,
            confidence: insight.confidence,
            expected_impact: round2(expected_impact),
            effort: round2(effort),
            risk: round2(risk),
            evidence,
            prediction,
            insight: insight.clone(),
        }
    }
}

fn action_for(intent: &str) -> &'static str {
    match intent {
        "bug" => "Fix",
        "performance" => "Optimize",
        "feature_request" | "request" => "Evaluate feature",
        "praise" => "Promote",
        _ => "Investigate",
    }
}
