//! Insight construction from a case and its confidence.

use serde_json::Value;

use super::scoring::priority_for;
use super::util::{number, pct};
use super::IntelligenceEngine;
use crate::domain::{Case, Insight, ScoreBreakdown};

impl<'a> IntelligenceEngine<'a> {
    pub(super) fn build_insight(
        &self,
        case: Case,
        confidence: f32,
        previous: Option<&Insight>,
    ) -> Insight {
        let trend = if case.trend_score >= 0.30 {
            "rising"
        } else {
            "stable"
        };

        let urgency = priority_for(confidence);

        let who = if case.total_signals == 1 {
            "1 user".to_string()
        } else {
            format!("{} users", case.total_signals)
        };

        let mut description = format!(
            "{who} reported {} related {}. Severity {}; impact {}.",
            case.category.as_deref().unwrap_or("product"),
            case.intent.as_deref().unwrap_or("issues"),
            pct(case.severity_score),
            pct(case.impact_score),
        );

        if case.multi_layer {
            description.push_str(&format!(
                " Failures span the {} layers ({}).",
                case.layers.join(" and "),
                case.failure_modes.join(", ")
            ));
        }

        if case
            .correlation
            .as_object()
            .is_some_and(|object| !object.is_empty())
        {
            let strength = number(&case.correlation, "strength");
            let method = case
                .correlation
                .get("method")
                .and_then(Value::as_str)
                .unwrap_or("correlation");
            description.push_str(&format!(
                " Correlation strength {} ({}).",
                pct(strength),
                method
            ));
        }

        Insight {
            id: previous.map_or_else(|| self.ids.new_id(), |insight| insight.id),
            title: case.title.clone(),
            description,
            narrative: None,
            confidence,
            trend: trend.to_string(),
            urgency: urgency.to_string(),
            case,
            score: None::<ScoreBreakdown>,
        }
    }
}
