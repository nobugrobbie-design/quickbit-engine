//! Evidence assembly for a case.

use serde_json::Value;
use uuid::Uuid;

use super::util::{number, string_list};
use super::IntelligenceEngine;
use crate::domain::{Case, Evidence};

impl<'a> IntelligenceEngine<'a> {
    pub(super) fn build_evidence(&self, case: &Case) -> Vec<Evidence> {
        let ids: Vec<Uuid> = case
            .cluster
            .signals
            .iter()
            .map(|signal| signal.id)
            .collect();

        let total = case.total_signals;
        let negative = case.negative_signals;

        let mut items = vec![
            Evidence {
                id: self.ids.new_id(),
                kind: "frequency".to_string(),
                title: "Signal frequency".to_string(),
                description: format!("{total} signals belong to this problem."),
                score: (total as f32 / 5.0).min(1.0),
                signal_ids: ids.clone(),
            },
            Evidence {
                id: self.ids.new_id(),
                kind: "quality".to_string(),
                title: "Signal quality".to_string(),
                description: format!("Mean signal quality is {:.2}.", case.quality_score),
                score: case.quality_score,
                signal_ids: ids.clone(),
            },
            Evidence {
                id: self.ids.new_id(),
                kind: "severity".to_string(),
                title: "Negative impact".to_string(),
                description: format!("{negative} signals are negative."),
                score: case.severity_score,
                signal_ids: ids.clone(),
            },
            Evidence {
                id: self.ids.new_id(),
                kind: "semantic".to_string(),
                title: "Semantic coherence".to_string(),
                description: format!(
                    "Signals in the cluster have semantic coherence of {:.2}.",
                    case.cluster.semantic_score
                ),
                score: case.cluster.semantic_score,
                signal_ids: ids.clone(),
            },
            Evidence {
                id: self.ids.new_id(),
                kind: "recurrence".to_string(),
                title: "Recurrence".to_string(),
                description: format!("Recurrence score is {:.2}.", case.recurrence_score),
                score: case.recurrence_score,
                signal_ids: ids.clone(),
            },
            Evidence {
                id: self.ids.new_id(),
                kind: "trend".to_string(),
                title: "Trend".to_string(),
                description: format!("Trend score is {:.2}.", case.trend_score),
                score: case.trend_score,
                signal_ids: ids.clone(),
            },
        ];

        if case
            .correlation
            .as_object()
            .is_some_and(|object| !object.is_empty())
        {
            let basis = string_list(&case.correlation, "basis").join("; ");
            let strength = number(&case.correlation, "strength");
            items.push(Evidence {
                id: self.ids.new_id(),
                kind: "correlation".to_string(),
                title: "Signal correlation".to_string(),
                description: if basis.is_empty() {
                    format!("Correlation strength {strength:.2}.")
                } else {
                    basis
                },
                score: number(&case.correlation, "confidence"),
                signal_ids: ids.clone(),
            });
        }

        if case
            .agreements
            .get("informative")
            .and_then(Value::as_bool)
            .unwrap_or(false)
        {
            let basis = string_list(&case.agreements, "basis").join("; ");
            let agreement = number(&case.agreements, "agreement_score");
            items.push(Evidence {
                id: self.ids.new_id(),
                kind: "coherence".to_string(),
                title: "Evidence agreement".to_string(),
                description: if basis.is_empty() {
                    format!("Agreement {agreement:.2}.")
                } else {
                    basis
                },
                score: agreement,
                signal_ids: ids,
            });
        }

        items
    }
}
