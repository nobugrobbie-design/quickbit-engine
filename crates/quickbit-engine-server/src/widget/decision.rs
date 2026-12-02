//! Picks the decision that explains the accepted widget signals.

use std::collections::HashSet;

use quickbit_engine::{Decision, IntelligenceState};
use uuid::Uuid;

/// Picks the highest-ranked decision that contains any of the accepted signals.
pub fn decision_for_signals(
    state: &IntelligenceState,
    signal_ids: &HashSet<Uuid>,
) -> Option<Decision> {
    state
        .decisions
        .iter()
        .filter(|decision| {
            decision
                .recommendation
                .insight
                .case
                .cluster
                .signals
                .iter()
                .any(|signal| signal_ids.contains(&signal.id))
        })
        .max_by(|a, b| {
            priority_order(&a.priority)
                .cmp(&priority_order(&b.priority))
                .then_with(|| a.score.total_cmp(&b.score))
        })
        .cloned()
}

fn priority_order(priority: &str) -> u8 {
    match priority {
        "critical" => 4,
        "high" => 3,
        "medium" => 2,
        _ => 1,
    }
}
