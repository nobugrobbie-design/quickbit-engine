use std::sync::Arc;

use chrono::{TimeZone, Utc};
use quickbit_engine::{ClusterConfig, Engine, EngineConfig, ScopeId, SignalInput};
use quickbit_engine_memory::MemoryStore;
use quickbit_engine_offline::{FixedClock, HashEmbedding, SequentialIds, WhatlangDetector};

fn fixed_now() -> chrono::DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 1, 1, 0, 0, 0)
        .single()
        .expect("valid fixed date")
}

fn engine() -> (Engine, Arc<MemoryStore>) {
    engine_with_config(EngineConfig::default())
}

fn engine_with_config(config: EngineConfig) -> (Engine, Arc<MemoryStore>) {
    let store = Arc::new(MemoryStore::new());

    let engine = Engine::builder()
        .store(store.clone())
        .embedder(Arc::new(HashEmbedding::default()))
        .language_detector(Arc::new(WhatlangDetector))
        .clock(Arc::new(FixedClock::new(fixed_now())))
        .id_generator(Arc::new(SequentialIds::new()))
        .config(config)
        .build()
        .expect("engine builds with offline adapters");

    (engine, store)
}

#[tokio::test]
async fn builds_the_full_intelligence_chain_offline() {
    let (engine, _store) = engine();
    let scope = ScopeId::new("project-a");

    for _ in 0..2 {
        engine
            .ingest(
                &scope,
                SignalInput::new("The checkout page is broken and crashes every time"),
            )
            .await
            .expect("ingest");
    }

    let state = engine.intelligence(&scope).await.expect("intelligence");

    assert_eq!(state.clusters.len(), 1, "one cluster");
    assert_eq!(state.cases.len(), 1, "one case");
    assert_eq!(state.insights.len(), 1, "one insight");
    assert_eq!(state.recommendations.len(), 1, "one recommendation");
    assert_eq!(state.decisions.len(), 1, "one decision");

    let cluster = &state.clusters[0];
    assert_eq!(cluster.signals.len(), 2);
    assert!(cluster.semantic_score >= 0.5);

    let case = &state.cases[0];
    assert_eq!(case.total_signals, 2);
    assert!(case.correlation.get("strength").is_some());
    assert!(!case.relationships.is_empty());

    let decision = &state.decisions[0];
    assert_eq!(decision.rank, 1);
    assert!(decision.score > 0.0);
    assert!(!decision.recommendation.evidence.is_empty());
    assert!(decision.narrative.is_some());

    let snapshot = state.snapshot.expect("snapshot");
    assert_eq!(snapshot.total_signals, 2);
    assert_eq!(snapshot.total_clusters, 1);
    assert_eq!(snapshot.total_cases, 1);
    assert_eq!(snapshot.total_decisions, 1);
    assert!(!snapshot.trends.is_empty());
    assert!(!snapshot.events.is_empty());
}

#[tokio::test]
async fn preserves_ids_and_bumps_decision_version() {
    let (engine, _store) = engine();
    let scope = ScopeId::new("project-a");

    engine
        .ingest(&scope, SignalInput::new("Checkout page is broken"))
        .await
        .expect("first ingest");

    let first = engine.intelligence(&scope).await.expect("first state");
    let cluster_id = first.clusters[0].id;
    let case_id = first.cases[0].id;
    let insight_id = first.insights[0].id;
    let recommendation_id = first.recommendations[0].id;
    let decision_id = first.decisions[0].id;

    engine
        .ingest(&scope, SignalInput::new("Checkout page is broken"))
        .await
        .expect("second ingest");

    let second = engine.intelligence(&scope).await.expect("second state");

    assert_eq!(second.clusters[0].id, cluster_id);
    assert_eq!(second.cases[0].id, case_id);
    assert_eq!(second.insights[0].id, insight_id);
    assert_eq!(second.recommendations[0].id, recommendation_id);
    assert_eq!(second.decisions[0].id, decision_id);
    assert_eq!(second.decisions[0].version, 2);
}

#[tokio::test]
async fn separates_unrelated_problems() {
    let (engine, _store) = engine();
    let scope = ScopeId::new("project-a");

    engine
        .ingest(&scope, SignalInput::new("Checkout page is broken"))
        .await
        .expect("checkout");
    engine
        .ingest(&scope, SignalInput::new("Login page is broken"))
        .await
        .expect("login");

    let state = engine.intelligence(&scope).await.expect("intelligence");

    assert_eq!(state.clusters.len(), 2);
    assert_eq!(state.cases.len(), 2);
    assert_eq!(state.decisions.len(), 2);
}

#[tokio::test]
async fn records_outcomes_and_keeps_learned_memory() {
    let (engine, _store) = engine();
    let scope = ScopeId::new("project-a");

    for _ in 0..2 {
        engine
            .ingest(&scope, SignalInput::new("Checkout page is broken"))
            .await
            .expect("ingest");
    }

    let state = engine.intelligence(&scope).await.expect("intelligence");
    let decision_id = state.decisions[0].id;

    let memory = engine
        .record_outcome(
            &scope,
            decision_id,
            true,
            "fixed in release 1.2".to_string(),
        )
        .await
        .expect("record solved outcome");

    assert_eq!(memory.attempts, 1);
    assert_eq!(memory.successes, 1);
    assert_eq!(memory.success_rate, 1.0);
    assert_eq!(memory.confidence, 0.75);

    let memory = engine
        .record_outcome(&scope, decision_id, false, "regressed".to_string())
        .await
        .expect("record failed outcome");

    assert_eq!(memory.attempts, 2);
    assert_eq!(memory.successes, 1);
    assert_eq!(memory.success_rate, 0.5);
    assert_eq!(memory.confidence, 0.63);

    let refreshed = engine.refresh(&scope).await.expect("refresh");
    assert_eq!(refreshed.memories.len(), 1);
    assert_eq!(refreshed.memories[0].attempts, 2);
}

#[tokio::test]
async fn invalid_signals_are_not_clustered() {
    let (engine, _store) = engine();
    let scope = ScopeId::new("project-a");

    engine
        .ingest(&scope, SignalInput::new("hi"))
        .await
        .expect("ingest");

    let state = engine.intelligence(&scope).await.expect("intelligence");

    assert!(state.clusters.is_empty());
    assert!(state.cases.is_empty());
    assert!(state.decisions.is_empty());
    assert_eq!(
        state
            .snapshot
            .as_ref()
            .map(|snapshot| snapshot.total_signals),
        Some(1)
    );
}

#[tokio::test]
async fn detects_multi_layer_cases() {
    let config = EngineConfig {
        clustering: ClusterConfig {
            similarity_threshold: 0.35,
            ..ClusterConfig::default()
        },
        ..EngineConfig::default()
    };
    let (engine, _store) = engine_with_config(config);
    let scope = ScopeId::new("project-a");

    engine
        .ingest(
            &scope,
            SignalInput::new(
                "Uncaught TypeError: foo is not defined on the checkout page at app.js:42",
            ),
        )
        .await
        .expect("frontend");
    engine
        .ingest(
            &scope,
            SignalInput::new("Internal server error 500 on the checkout page"),
        )
        .await
        .expect("backend");

    let state = engine.intelligence(&scope).await.expect("intelligence");

    assert_eq!(state.clusters.len(), 1, "signals should cluster");
    let case = &state.cases[0];
    assert!(case.multi_layer, "case must span layers");
    assert!(case.layers.contains(&"frontend".to_string()));
    assert!(case.layers.contains(&"backend".to_string()));
    assert_eq!(case.pattern, "cross_layer_failure");
    assert!(
        case.hypotheses
            .iter()
            .any(|hypothesis| hypothesis["id"] == "H_shared"),
        "shared hypothesis expected"
    );
}
