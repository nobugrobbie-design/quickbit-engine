//! Pairwise relationships and cross-layer hypotheses.

use std::collections::HashMap;

use serde_json::{json, Value};

use super::case::layer_for;
use super::clustering::semantic_similarity;
use super::titles::capitalize;
use super::util::{non_empty, number, round1, round2, span_minutes};
use crate::domain::{Case, Signal};

pub(super) fn pairwise_relationships(
    signals: &[Signal],
    temporal_window_minutes: f32,
) -> Vec<Value> {
    if signals.len() < 2 {
        return Vec::new();
    }

    let mut relationships = Vec::new();

    for i in 0..signals.len() {
        for j in (i + 1)..signals.len() {
            relationships.push(detect_relationship(
                &signals[i],
                &signals[j],
                temporal_window_minutes,
            ));
        }
    }

    relationships.sort_by(|a, b| number(b, "confidence").total_cmp(&number(a, "confidence")));

    relationships
}

fn detect_relationship(s1: &Signal, s2: &Signal, temporal_window_minutes: f32) -> Value {
    let mut reasons = Vec::new();
    let mut score = 0.0_f32;

    let cat1 = non_empty(s1.category.as_deref());
    let cat2 = non_empty(s2.category.as_deref());
    let same_category = matches!((cat1, cat2), (Some(a), Some(b)) if a.eq_ignore_ascii_case(b));
    if same_category {
        score += 0.25;
        reasons.push("same domain".to_string());
    }

    let mode1 = non_empty(s1.failure_mode.as_deref());
    let mode2 = non_empty(s2.failure_mode.as_deref());
    let both_technical = mode1.is_some() && mode2.is_some();

    let layer1 = mode1.and_then(layer_for);
    let layer2 = mode2.and_then(layer_for);

    let operation1 = non_empty(s1.technical.operation.as_deref());
    let operation2 = non_empty(s2.technical.operation.as_deref());

    if matches!((operation1, operation2), (Some(a), Some(b)) if a == b) {
        score += 0.25;
        reasons.push("same workflow".to_string());
    } else if both_technical && same_category {
        score += 0.15;
        reasons.push("same workflow context".to_string());
        if matches!((layer1, layer2), (Some(a), Some(b)) if a != b) {
            score += 0.10;
            reasons.push("compatible operations".to_string());
        }
    }

    let semantic = semantic_similarity(s1, s2);
    if semantic > 0.0 {
        score += 0.35 * semantic;
        if semantic >= 0.75 {
            reasons.push("similar wording".to_string());
        } else if semantic >= 0.55 {
            reasons.push("related wording".to_string());
        }
    }

    let span_minutes = span_minutes(s1.created_at, s2.created_at);
    let temporal = (-span_minutes / temporal_window_minutes.max(0.001)).exp();
    score += 0.15 * temporal;
    if temporal >= 0.5 {
        reasons.push("close in time".to_string());
    } else {
        reasons.push("recurring pattern".to_string());
    }

    let confidence = round2(score.min(1.0));
    let mut relationship = if confidence >= 0.68 {
        "likely_same_incident"
    } else if confidence >= 0.55 {
        "possibly_related"
    } else if confidence >= 0.40 {
        "co_occurrence"
    } else {
        "independent"
    };

    if temporal < 0.5 && relationship == "likely_same_incident" {
        relationship = "possibly_related";
    }

    let mut layers: Vec<&str> = [layer1, layer2].into_iter().flatten().collect();
    layers.sort_unstable();
    layers.dedup();

    json!({
        "signal_ids": [s1.id.to_string(), s2.id.to_string()],
        "relationship": relationship,
        "confidence": confidence,
        "semantic": round2(semantic),
        "temporal": round2(temporal),
        "span_minutes": round1(span_minutes),
        "layers": layers,
        "reasons": reasons,
    })
}

pub(super) fn hypotheses(
    case: &Case,
    technical_layers: &[String],
    multi_layer: bool,
    relationships: &[Value],
) -> Vec<Value> {
    let mut best_confidence: HashMap<String, f32> = HashMap::new();

    for signal in &case.cluster.signals {
        if let Some(mode) = non_empty(signal.failure_mode.as_deref()) {
            let confidence = if signal.semantic_confidence == 0.0 {
                0.5
            } else {
                signal.semantic_confidence
            };
            let entry = best_confidence.entry(mode.to_string()).or_insert(0.0);
            *entry = entry.max(confidence);
        }
    }

    let mut hypotheses = Vec::new();

    for mode in &case.failure_modes {
        let Some(layer) = layer_for(mode) else {
            continue;
        };
        let confidence = best_confidence.get(mode).copied().unwrap_or(0.5);
        let label = mode
            .split('_')
            .map(capitalize)
            .collect::<Vec<_>>()
            .join(" ");
        hypotheses.push(json!({
            "id": format!("H_{layer}_{mode}"),
            "layer": layer,
            "failure_mode": mode,
            "title": format!(
                "{} {} failure ({label})",
                capitalize(layer),
                case.category.as_deref().unwrap_or("product")
            ),
            "confidence": round2(confidence),
        }));
    }

    if multi_layer && technical_layers.len() >= 2 && hypotheses.len() >= 2 {
        let top = hypotheses
            .iter()
            .map(|hypothesis| number(hypothesis, "confidence"))
            .fold(0.0_f32, f32::max);

        let mut shared = round2((top * 0.55).min(1.0));
        let cross_layer = relationships
            .iter()
            .filter(|relationship| {
                relationship
                    .get("layers")
                    .and_then(Value::as_array)
                    .is_some_and(|layers| layers.len() >= 2)
            })
            .map(|relationship| number(relationship, "confidence"))
            .fold(0.0_f32, f32::max);

        if cross_layer > 0.0 {
            shared = round2((0.5 * top + 0.4 * cross_layer).min(1.0));
        }

        hypotheses.push(json!({
            "id": "H_shared",
            "layer": "shared",
            "failure_mode": Value::Null,
            "title": format!(
                "Shared {} workflow issue spanning layers",
                case.category.as_deref().unwrap_or("product")
            ),
            "confidence": shared,
        }));
    }

    hypotheses.sort_by(|a, b| number(b, "confidence").total_cmp(&number(a, "confidence")));
    hypotheses
}
