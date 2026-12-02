//! Snapshot, trends and audit events.

use std::collections::{HashMap, HashSet};

use serde_json::{json, Value};
use uuid::Uuid;

use super::util::{non_empty, round2};
use super::IntelligenceEngine;
use crate::domain::{
    Case, Cluster, Decision, Event, Insight, IntelligenceState, Recommendation, Signal, Snapshot,
    Trend, TrendPattern,
};

impl<'a> IntelligenceEngine<'a> {
    pub(super) fn build_events(&self, decisions: &[Decision], previous: &[Event]) -> Vec<Event> {
        let mut events = previous.to_vec();
        let seen: HashSet<(Uuid, u32)> = previous
            .iter()
            .filter_map(|event| {
                event
                    .data
                    .get("version")
                    .and_then(Value::as_u64)
                    .map(|version| (event.entity_id, version as u32))
            })
            .collect();

        for decision in decisions {
            if seen.contains(&(decision.id, decision.version)) {
                continue;
            }

            let recommendation = &decision.recommendation;
            let case = &recommendation.insight.case;

            let evidence: Vec<Value> = recommendation
                .evidence
                .iter()
                .map(|item| {
                    json!({
                        "kind": item.kind,
                        "score": round2(item.score),
                    })
                })
                .collect();

            let signals: Vec<Value> = case
                .cluster
                .signals
                .iter()
                .map(|signal| {
                    json!({
                        "id": signal.id,
                        "content": signal.content,
                        "category": signal.category,
                        "intent": signal.intent,
                        "severity": signal.severity.as_str(),
                        "failure_mode": signal.failure_mode,
                        "quality": round2(signal.quality_score),
                        "source": signal.source.as_str(),
                    })
                })
                .collect();

            events.push(Event {
                id: self.ids.new_id(),
                event_type: if decision.version == 1 {
                    "decision_created".to_string()
                } else {
                    "decision_updated".to_string()
                },
                entity_id: decision.id,
                category: case.category.clone().unwrap_or_default(),
                data: json!({
                    "decision_id": decision.id,
                    "case_id": case.id,
                    "version": decision.version,
                    "title": case.title,
                    "priority": decision.priority,
                    "score": decision.score,
                    "confidence": decision.confidence,
                    "pattern": case.pattern,
                    "layers": case.layers,
                    "reason": decision.reason,
                    "recommendation": recommendation.title,
                    "decision": decision.priority,
                    "evidence": evidence,
                    "signals": signals,
                    "model": "deterministic-fallback",
                    "llm_model": "none",
                    "engine_version": "3.1",
                }),
                created_at: self.clock.now(),
            });
        }

        if events.len() > 100 {
            events.drain(0..events.len() - 100);
        }

        events
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn build_snapshot(
        &self,
        signals: &[Signal],
        clusters: &[Cluster],
        cases: &[Case],
        insights: &[Insight],
        recommendations: &[Recommendation],
        decisions: &[Decision],
        events: &[Event],
        previous: &IntelligenceState,
    ) -> Snapshot {
        let current = category_counts_from_signals(signals);
        let previous_counts = previous
            .snapshot
            .as_ref()
            .map(|snapshot| category_counts_from_clusters(&snapshot.clusters))
            .unwrap_or_default();

        let mut categories: Vec<String> = current
            .keys()
            .chain(previous_counts.keys())
            .cloned()
            .collect();
        categories.sort();
        categories.dedup();

        let mut trends = Vec::with_capacity(categories.len());
        let mut patterns = Vec::with_capacity(categories.len());

        for category in categories {
            let previous_signals = *previous_counts.get(&category).unwrap_or(&0);
            let current_signals = *current.get(&category).unwrap_or(&0);

            let direction = if current_signals > previous_signals {
                "UP"
            } else if current_signals < previous_signals {
                "DOWN"
            } else {
                "SAME"
            };

            let pattern = if current_signals > previous_signals {
                "RISING"
            } else if current_signals < previous_signals {
                "FALLING"
            } else {
                "STABLE"
            };

            trends.push(Trend {
                id: self.ids.new_id(),
                category: category.clone(),
                previous_signals,
                current_signals,
                previous_confidence: 0.0,
                current_confidence: 0.0,
                direction: direction.to_string(),
            });

            patterns.push(TrendPattern {
                id: self.ids.new_id(),
                category,
                values: vec![previous_signals as i64, current_signals as i64],
                pattern: pattern.to_string(),
                avg_change: current_signals as f32 - previous_signals as f32,
            });
        }

        Snapshot {
            id: self.ids.new_id(),
            created_at: self.clock.now(),
            total_signals: signals.len(),
            total_clusters: clusters.len(),
            total_cases: cases.len(),
            total_insights: insights.len(),
            total_recommendations: recommendations.len(),
            total_decisions: decisions.len(),
            clusters: clusters.to_vec(),
            cases: cases.to_vec(),
            insights: insights.to_vec(),
            recommendations: recommendations.to_vec(),
            decisions: decisions.to_vec(),
            trends,
            patterns,
            events: events.to_vec(),
        }
    }
}

fn category_counts_from_signals(signals: &[Signal]) -> HashMap<String, usize> {
    let mut counts = HashMap::new();
    for signal in signals {
        if let Some(category) = non_empty(signal.category.as_deref()) {
            *counts.entry(category.to_string()).or_insert(0) += 1;
        }
    }
    counts
}

fn category_counts_from_clusters(clusters: &[Cluster]) -> HashMap<String, usize> {
    let mut counts = HashMap::new();
    for cluster in clusters {
        for signal in &cluster.signals {
            if let Some(category) = non_empty(signal.category.as_deref()) {
                *counts.entry(category.to_string()).or_insert(0) += 1;
            }
        }
    }
    counts
}
