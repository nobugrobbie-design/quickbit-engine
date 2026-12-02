use std::sync::Arc;

use chrono::{TimeZone, Utc};
use quickbit_engine::{Engine, ScopeId, Sentiment, Severity, SignalInput, SignalType};
use quickbit_engine_memory::MemoryStore;
use quickbit_engine_offline::{FixedClock, HashEmbedding, SequentialIds, WhatlangDetector};
use uuid::Uuid;

fn fixed_now() -> chrono::DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 1, 1, 0, 0, 0)
        .single()
        .expect("valid fixed date")
}

fn engine() -> (Engine, Arc<MemoryStore>) {
    let store = Arc::new(MemoryStore::new());

    let engine = Engine::builder()
        .store(store.clone())
        .embedder(Arc::new(HashEmbedding::default()))
        .language_detector(Arc::new(WhatlangDetector))
        .clock(Arc::new(FixedClock::new(fixed_now())))
        .id_generator(Arc::new(SequentialIds::new()))
        .build()
        .expect("engine builds with offline adapters");

    (engine, store)
}

#[tokio::test]
async fn ingests_and_enriches_offline() {
    let (engine, _store) = engine();
    let scope = ScopeId::new("project-a");

    let outcome = engine
        .ingest(
            &scope,
            SignalInput::new("The billing page is very slow and crashes every time"),
        )
        .await
        .expect("ingest");

    assert!(outcome.accepted);

    let signal = outcome.signal;

    assert_eq!(signal.category.as_deref(), Some("billing"));
    assert_eq!(signal.intent.as_deref(), Some("performance"));
    assert_eq!(signal.sentiment, Sentiment::Negative);
    assert_eq!(signal.signal_type, SignalType::TechnicalError);
    assert_eq!(signal.severity, Severity::Medium);
    assert_eq!(signal.enrichment_source, "local_rules");
    assert_eq!(signal.enrichment_version.as_deref(), Some("3.1"));
    assert!(signal.enrichment.is_some());
    assert_eq!(signal.embedding.len(), 384);
    assert_eq!(engine.count(&scope).await.expect("count"), 1);
}

#[tokio::test]
async fn extracts_technical_fingerprint() {
    let (engine, _store) = engine();
    let scope = ScopeId::new("project-a");

    let outcome = engine
        .ingest(
            &scope,
            SignalInput::new("Uncaught TypeError: foo is not defined at app.js:42"),
        )
        .await
        .expect("ingest");

    let signal = outcome.signal;

    assert_eq!(signal.signal_type, SignalType::TechnicalError);
    assert_eq!(signal.severity, Severity::High);
    assert_eq!(signal.technical.error_type.as_deref(), Some("TypeError"));
    assert_eq!(signal.technical.component.as_deref(), Some("app"));
    assert_eq!(signal.technical.operation.as_deref(), Some("foo"));
    assert_eq!(
        signal
            .user_impact
            .as_ref()
            .map(|impact| impact.impact_type.as_str()),
        Some("blocked_action")
    );
}

#[tokio::test]
async fn keeps_invalid_signals_with_validation_errors() {
    let (engine, _store) = engine();
    let scope = ScopeId::new("project-a");

    let outcome = engine
        .ingest(&scope, SignalInput::new("hi"))
        .await
        .expect("ingest");

    assert!(!outcome.accepted);
    assert!(outcome
        .signal
        .validation_errors
        .iter()
        .any(|error| error == "Content is too short."));
    assert_eq!(engine.count(&scope).await.expect("count"), 1);
}

#[tokio::test]
async fn normalizes_content() {
    let (engine, _store) = engine();
    let scope = ScopeId::new("project-a");

    let outcome = engine
        .ingest(&scope, SignalInput::new("  CHECKOUT!!!  is BROKEN...  "))
        .await
        .expect("ingest");

    assert_eq!(outcome.signal.content, "checkout is broken");
}

#[tokio::test]
async fn isolates_scopes() {
    let (engine, _store) = engine();
    let scope_a = ScopeId::new("project-a");
    let scope_b = ScopeId::new("project-b");

    engine
        .ingest(&scope_a, SignalInput::new("Checkout is broken"))
        .await
        .expect("ingest a");
    engine
        .ingest(&scope_b, SignalInput::new("Login is broken"))
        .await
        .expect("ingest b");

    assert_eq!(engine.count(&scope_a).await.expect("count a"), 1);
    assert_eq!(engine.count(&scope_b).await.expect("count b"), 1);
    assert_eq!(engine.signals(&scope_a).await.expect("list a").len(), 1);
    assert_eq!(engine.signals(&scope_b).await.expect("list b").len(), 1);
}

#[tokio::test]
async fn uses_injected_clock_and_ids() {
    let (engine, _store) = engine();
    let scope = ScopeId::new("project-a");

    let outcome = engine
        .ingest(&scope, SignalInput::new("Checkout is broken"))
        .await
        .expect("ingest");

    assert_eq!(outcome.signal.created_at, fixed_now());
    assert_eq!(outcome.signal.received_at, fixed_now());
    assert_eq!(outcome.signal.id, Uuid::from_u128(0));
}

#[tokio::test]
async fn rejects_empty_scope() {
    let (engine, _store) = engine();

    let error = engine
        .ingest(&ScopeId::new("  "), SignalInput::new("Checkout is broken"))
        .await
        .expect_err("empty scope must fail");

    assert!(error.to_string().contains("scope id"));
}
