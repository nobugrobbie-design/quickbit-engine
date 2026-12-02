//! Small shared helpers with no domain decisions.

use chrono::DateTime;
use serde_json::Value;

use crate::domain::Memory;

pub(super) fn round2(value: f32) -> f32 {
    (value * 100.0).round() / 100.0
}

pub(super) fn clamp01(value: f32) -> f32 {
    value.clamp(0.0, 1.0)
}

pub(super) fn pct(value: f32) -> String {
    format!("{:.0}%", value * 100.0)
}

pub(super) fn round1(value: f32) -> f32 {
    (value * 10.0).round() / 10.0
}

pub(super) fn best_memory<'a>(memories: &'a [Memory], problem_key: &str) -> Option<&'a Memory> {
    memories
        .iter()
        .filter(|memory| memory.problem_key == problem_key)
        .max_by(|a, b| {
            a.success_rate
                .total_cmp(&b.success_rate)
                .then_with(|| a.confidence.total_cmp(&b.confidence))
                .then_with(|| a.attempts.cmp(&b.attempts))
        })
}

pub(super) fn most_common<'a>(values: impl Iterator<Item = &'a str>) -> Option<String> {
    let mut counts: Vec<(String, usize)> = Vec::new();

    for value in values.filter(|value| !value.is_empty()) {
        if let Some(entry) = counts.iter_mut().find(|(current, _)| current == value) {
            entry.1 += 1;
        } else {
            counts.push((value.to_string(), 1));
        }
    }

    let mut best: Option<(String, usize)> = None;
    for (value, count) in counts {
        if best
            .as_ref()
            .map_or(true, |(_, best_count)| count > *best_count)
        {
            best = Some((value, count));
        }
    }

    best.map(|(value, _)| value)
}

pub(super) fn unique_strings<'a>(values: impl Iterator<Item = &'a str>) -> Vec<String> {
    let mut output: Vec<String> = Vec::new();
    for value in values.filter(|value| !value.is_empty()) {
        if !output.iter().any(|current| current == value) {
            output.push(value.to_string());
        }
    }
    output
}

pub(super) fn non_empty(value: Option<&str>) -> Option<&str> {
    value.filter(|value| !value.trim().is_empty())
}

pub(super) fn number(value: &Value, key: &str) -> f32 {
    value.get(key).and_then(Value::as_f64).unwrap_or(0.0) as f32
}

pub(super) fn string_list(value: &Value, key: &str) -> Vec<String> {
    value
        .get(key)
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default()
}

pub(super) fn span_minutes(a: DateTime<chrono::Utc>, b: DateTime<chrono::Utc>) -> f32 {
    (a - b).num_milliseconds().abs() as f32 / 60_000.0
}
