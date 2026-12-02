//! Case construction: aggregate metrics, layers and pattern classification.

use std::collections::HashSet;

use serde_json::{json, Value};

use super::agreements::agreements;
use super::correlation::correlation;
use super::relationships::{hypotheses, pairwise_relationships};
use super::scoring::severity_value;
use super::titles::{build_title, case_title};
use super::util::{most_common, round2, unique_strings};
use super::IntelligenceEngine;
use crate::domain::{Case, Cluster, Sentiment};

const LAYER_MAP: &[(&str, &str)] = &[
    ("javascript_runtime_error", "frontend"),
    ("http_5xx", "backend"),
    ("http_4xx", "backend"),
    ("database_error", "backend"),
    ("network_error", "backend"),
    ("timeout", "backend"),
    ("performance_degradation", "infrastructure"),
];

const FEEDBACK_TYPES: &[&str] = &["user_feedback", "complaint", "praise", "request"];

impl<'a> IntelligenceEngine<'a> {
    pub(super) fn build_case(&self, cluster: &Cluster, previous: Option<&Case>) -> Case {
        let signals = &cluster.signals;
        let total = signals.len();

        let negative = signals
            .iter()
            .filter(|signal| signal.sentiment == Sentiment::Negative)
            .count();
        let positive = signals
            .iter()
            .filter(|signal| signal.sentiment == Sentiment::Positive)
            .count();
        let neutral = total.saturating_sub(negative + positive);

        let intent = most_common(signals.iter().filter_map(|signal| signal.intent.as_deref()));
        let category = most_common(
            signals
                .iter()
                .filter_map(|signal| signal.category.as_deref()),
        );

        let quality = signals
            .iter()
            .map(|signal| {
                if signal.quality_score == 0.0 {
                    0.5
                } else {
                    signal.quality_score
                }
            })
            .sum::<f32>()
            / total as f32;

        let severity = signals
            .iter()
            .map(|signal| severity_value(signal.severity))
            .sum::<f32>()
            / total as f32;

        let evidence = signals
            .iter()
            .map(|signal| {
                let semantic = if signal.semantic_confidence == 0.0 {
                    0.5
                } else {
                    signal.semantic_confidence
                };
                let quality = if signal.quality_score == 0.0 {
                    0.5
                } else {
                    signal.quality_score
                };
                semantic * quality
            })
            .sum::<f32>()
            / total as f32;

        let mut signal_types =
            unique_strings(signals.iter().map(|signal| signal.signal_type.as_str()));
        signal_types.sort();

        let mut failure_modes = unique_strings(
            signals
                .iter()
                .filter_map(|signal| signal.failure_mode.as_deref())
                .filter(|mode| !mode.is_empty()),
        );
        failure_modes.sort();

        let title = build_title(
            category.as_deref(),
            intent.as_deref(),
            &failure_modes,
            &signal_types,
            signals.first(),
        );

        Case {
            id: previous.map_or_else(|| self.ids.new_id(), |case| case.id),
            title,
            category,
            intent,
            total_signals: total,
            negative_signals: negative,
            positive_signals: positive,
            neutral_signals: neutral,
            impact_score: round2(
                (0.30 + 0.20 * severity + 0.10 * total.saturating_sub(1) as f32).min(1.0),
            ),
            severity_score: round2(severity),
            recurrence_score: round2((0.35 + 0.22 * total.saturating_sub(1) as f32).min(1.0)),
            trend_score: previous.map_or(0.0, |case| case.trend_score),
            evidence_strength: round2(evidence),
            quality_score: round2(quality),
            signal_types,
            failure_modes,
            layers: Vec::new(),
            multi_layer: false,
            pattern: "feedback_only".to_string(),
            correlation: json!({}),
            hypotheses: Vec::new(),
            agreements: json!({}),
            relationships: Vec::new(),
            cluster: cluster.clone(),
        }
    }

    pub(super) fn apply_case_intelligence(&self, case: &mut Case) {
        let technical_layers = technical_layers(&case.failure_modes);
        let mut layers = technical_layers.clone();
        if case
            .signal_types
            .iter()
            .any(|signal_type| FEEDBACK_TYPES.contains(&signal_type.as_str()))
        {
            layers.push("feedback".to_string());
        }
        dedupe_preserve(&mut layers);

        let multi_layer = technical_layers.len() >= 2;
        let pattern = if multi_layer {
            "cross_layer_failure"
        } else if !technical_layers.is_empty() {
            "single_layer_failure"
        } else {
            "feedback_only"
        };

        let correlation = correlation(
            case,
            multi_layer,
            self.config.clustering.temporal_window_minutes,
        );
        let agreements = agreements(case, &correlation);
        let relationships = pairwise_relationships(
            &case.cluster.signals,
            self.config.clustering.temporal_window_minutes,
        );
        let hypotheses = hypotheses(case, &technical_layers, multi_layer, &relationships);

        let correlation = if relationships.is_empty() {
            correlation
        } else {
            let mut correlation = correlation;
            correlation["relationships"] = json!(relationships);
            correlation
        };

        case.title = case_title(case, multi_layer);
        case.layers = layers;
        case.multi_layer = multi_layer;
        case.pattern = pattern.to_string();
        case.correlation = correlation;
        case.relationships = relationships;
        case.hypotheses = hypotheses;

        if agreements
            .get("informative")
            .and_then(Value::as_bool)
            .unwrap_or(false)
        {
            if let Some(strength) = agreements.get("evidence_strength").and_then(Value::as_f64) {
                case.evidence_strength = strength as f32;
            }
            case.agreements = agreements;
        }
    }
}

pub(super) fn infer_root_cause(case: &Case) -> Option<String> {
    let category = case.category.as_deref().unwrap_or("").to_lowercase();
    let intent = case.intent.as_deref().unwrap_or("").to_lowercase();

    if category == "login" && intent == "bug" {
        return Some(
            "Probable authentication-flow failure, potentially triggered after password reset."
                .to_string(),
        );
    }
    if category == "export" && intent == "bug" {
        return Some(
            "Probable export workflow failure in the generation or download path.".to_string(),
        );
    }
    if intent == "performance" {
        let category = if category.is_empty() {
            "affected"
        } else {
            &category
        };
        return Some(format!(
            "Probable performance bottleneck in the {category} workflow."
        ));
    }
    if intent == "bug" {
        let category = if category.is_empty() {
            "affected"
        } else {
            &category
        };
        return Some(format!("Probable defect in the {category} workflow."));
    }

    None
}

fn technical_layers(failure_modes: &[String]) -> Vec<String> {
    let mut layers: Vec<String> = failure_modes
        .iter()
        .filter_map(|mode| layer_for(mode).map(str::to_string))
        .collect();
    layers.sort();
    layers.dedup();
    layers
}

pub(super) fn layer_for(mode: &str) -> Option<&'static str> {
    LAYER_MAP
        .iter()
        .find(|(key, _)| *key == mode)
        .map(|(_, layer)| *layer)
}

fn dedupe_preserve(values: &mut Vec<String>) {
    let mut seen = HashSet::new();
    values.retain(|value| seen.insert(value.clone()));
}
