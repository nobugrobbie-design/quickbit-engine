use serde_json::json;
use uuid::Uuid;

use super::correlation::correlation;
use super::titles::{build_title, snippet};
use crate::domain::{Case, Cluster, Signal};

#[test]
fn title_prefers_concrete_error() {
    let mut signal = Signal::from_input(
        &crate::domain::ScopeId::new("test"),
        crate::domain::SignalInput::new("Uncaught TypeError: foo is not defined"),
        chrono::Utc::now(),
        Uuid::from_u128(1),
    );
    signal.technical.error_type = Some("TypeError".to_string());
    signal.technical.component = Some("app".to_string());

    assert_eq!(
        build_title(
            Some("checkout"),
            Some("bug"),
            &[],
            &["technical_error".to_string()],
            Some(&signal)
        ),
        "TypeError in app"
    );
}

#[test]
fn title_uses_category_and_intent() {
    assert_eq!(
        build_title(Some("billing"), Some("performance"), &[], &[], None),
        "Billing performance issue"
    );
}

#[test]
fn title_never_returns_unknown() {
    assert_eq!(build_title(None, None, &[], &[], None), "Untagged");
}

#[test]
fn snippet_collapses_and_truncates() {
    assert_eq!(
        snippet("  The   checkout is broken  ", 64),
        "Checkout is broken"
    );
    assert_eq!(snippet("the very long message", 8), "Very lon…");
}

#[test]
fn correlation_is_empty_for_single_signal() {
    let signal = Signal::from_input(
        &crate::domain::ScopeId::new("test"),
        crate::domain::SignalInput::new("Checkout is broken"),
        chrono::Utc::now(),
        Uuid::from_u128(1),
    );
    let cluster = Cluster {
        id: Uuid::from_u128(2),
        title: "Checkout issue".to_string(),
        signals: vec![signal],
        centroid: Vec::new(),
        version: 1,
        first_seen: chrono::Utc::now(),
        last_seen: chrono::Utc::now(),
        embedding: Vec::new(),
        representative_id: Some(Uuid::from_u128(1)),
        label: None,
        semantic_score: 0.5,
        noise: false,
    };
    let case = Case {
        id: Uuid::from_u128(3),
        title: "Checkout issue".to_string(),
        category: Some("checkout".to_string()),
        intent: Some("bug".to_string()),
        total_signals: 1,
        negative_signals: 1,
        positive_signals: 0,
        neutral_signals: 0,
        impact_score: 0.5,
        severity_score: 0.5,
        recurrence_score: 0.35,
        trend_score: 0.0,
        evidence_strength: 0.5,
        quality_score: 0.6,
        signal_types: vec!["technical_error".to_string()],
        failure_modes: vec!["functional_failure".to_string()],
        layers: Vec::new(),
        multi_layer: false,
        pattern: "single_layer_failure".to_string(),
        correlation: json!({}),
        hypotheses: Vec::new(),
        agreements: json!({}),
        relationships: Vec::new(),
        cluster,
    };

    assert_eq!(correlation(&case, false, 30.0), json!({}));
}
