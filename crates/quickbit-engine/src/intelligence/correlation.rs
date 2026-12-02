//! Temporal and operational correlation between signals in a case.

use serde_json::{json, Value};

use super::util::{round1, round2};
use crate::domain::{Case, Signal};

pub(super) fn correlation(case: &Case, multi_layer: bool, temporal_window_minutes: f32) -> Value {
    let signals = &case.cluster.signals;
    let total = signals.len();
    if total < 2 {
        return json!({});
    }

    let mut basis = Vec::new();
    let mut cooc = 0.5 + 0.15 * total.saturating_sub(1) as f32;
    basis.push(format!("{total} signals consolidated into one case"));

    if multi_layer {
        cooc += 0.15;
        basis.push("failures span frontend and backend layers".to_string());
    }
    if case.failure_modes.len() >= 2 {
        cooc += 0.10;
        basis.push(format!(
            "multiple failure modes ({})",
            case.failure_modes.join(", ")
        ));
    }
    let cooc = cooc.min(1.0);

    let min = signals
        .iter()
        .map(|signal| signal.created_at)
        .min()
        .unwrap_or_else(chrono::Utc::now);
    let max = signals
        .iter()
        .map(|signal| signal.created_at)
        .max()
        .unwrap_or_else(chrono::Utc::now);
    let span_minutes = (max - min).num_milliseconds().max(0) as f32 / 60_000.0;
    let temporal = (-span_minutes / temporal_window_minutes.max(0.001)).exp();

    if span_minutes < 1.0 {
        basis.push("signals arrived within the same minute".to_string());
    } else if span_minutes < 10.0 {
        basis.push(format!("signals arrived within {span_minutes:.0} minutes"));
    } else {
        basis.push(format!(
            "signals span {span_minutes:.0} minutes (recurrent occurrences, not a single burst)"
        ));
    }

    let (operational, operational_basis) = operational_overlap(signals);
    if let Some(operational_basis) = operational_basis {
        basis.push(operational_basis);
    }

    let strength = round2((0.5 * cooc + 0.3 * temporal + 0.2 * operational).min(1.0));

    json!({
        "strength": strength,
        "confidence": round2((strength * 0.9).min(1.0)),
        "temporal": round2(temporal),
        "operational": round2(operational),
        "span_minutes": round1(span_minutes),
        "basis": basis,
        "method": "temporal+co-occurrence+operational",
    })
}

fn operational_overlap(signals: &[Signal]) -> (f32, Option<String>) {
    let mut operations: Vec<(String, usize)> = Vec::new();

    for signal in signals {
        if let Some(operation) = signal
            .technical
            .operation
            .as_deref()
            .filter(|operation| !operation.is_empty())
        {
            if let Some(entry) = operations
                .iter_mut()
                .find(|(current, _)| current == operation)
            {
                entry.1 += 1;
            } else {
                operations.push((operation.to_string(), 1));
            }
        }
    }

    if signals.len() >= 2 {
        if let Some((operation, count)) = operations.iter().max_by_key(|(_, count)| *count) {
            if *count >= 2 {
                return (1.0, Some(format!("shared operation ({operation})")));
            }
        }
    }

    let technicals: Vec<&Signal> = signals
        .iter()
        .filter(|signal| has_technical_context(signal))
        .collect();
    let mut categories: Vec<&str> = technicals
        .iter()
        .filter_map(|signal| signal.category.as_deref())
        .filter(|category| !category.is_empty())
        .collect();
    categories.sort_unstable();
    categories.dedup();

    if technicals.len() >= 2 && categories.len() == 1 {
        return (
            0.5,
            Some(format!("same {} workflow across signals", categories[0])),
        );
    }

    (0.0, None)
}

fn has_technical_context(signal: &Signal) -> bool {
    !signal.technical.is_empty()
        || signal.technical.operation.is_some()
        || signal.technical.error_type.is_some()
        || signal.technical.component.is_some()
}
