//! Integration test against a real PostgreSQL instance.
//!
//! Run with:
//!
//! ```bash
//! TEST_DATABASE_URL=postgres://quickbit:quickbit@localhost:5432/quickbit \
//!   cargo test -p quickbit-engine-postgres --test postgres_roundtrip -- --ignored
//! ```
//!
//! The test is ignored by default so `cargo test --workspace` works without a
//! database. CI sets `TEST_DATABASE_URL` and runs ignored tests explicitly.

use chrono::Utc;
use quickbit_engine::domain::{IntelligenceState, ScopeId, Signal, SignalInput};
use quickbit_engine::ports::{IntelligenceStore, SignalStore};
use quickbit_engine_postgres::PgStore;
use uuid::Uuid;

#[tokio::test]
#[ignore = "requires TEST_DATABASE_URL pointing to a disposable PostgreSQL database"]
async fn postgres_store_roundtrip() {
    let url = std::env::var("TEST_DATABASE_URL")
        .expect("TEST_DATABASE_URL must point to a disposable PostgreSQL database");
    let store = PgStore::connect(&url).await.expect("connect to PostgreSQL");
    store.migrate().await.expect("apply migrations");

    let scope = ScopeId::new(format!("test-{}", Uuid::new_v4()));
    let other = ScopeId::new(format!("test-{}-other", Uuid::new_v4()));
    let signal = Signal::from_input(
        &scope,
        SignalInput::new("Checkout is broken and billing fails"),
        Utc::now(),
        Uuid::new_v4(),
    );

    store.save(&signal).await.expect("save signal");
    store.save(&signal).await.expect("upsert signal");

    assert_eq!(store.count(&scope).await.expect("count signals"), 1);
    assert_eq!(store.count(&other).await.expect("count other scope"), 0);
    assert_eq!(
        store.get(&scope, signal.id).await.expect("get signal"),
        Some(signal.clone())
    );
    assert!(store
        .get(&other, signal.id)
        .await
        .expect("get from other scope")
        .is_none());
    assert_eq!(
        store.list(&scope).await.expect("list signals"),
        vec![signal.clone()]
    );

    let state = IntelligenceState {
        memories: Vec::new(),
        ..IntelligenceState::default()
    };
    store
        .save_intelligence(&scope, &state)
        .await
        .expect("save intelligence");
    assert_eq!(
        store
            .load_intelligence(&scope)
            .await
            .expect("load intelligence"),
        state
    );
    assert_eq!(
        store
            .load_intelligence(&other)
            .await
            .expect("load empty intelligence"),
        IntelligenceState::default()
    );

    let decision_id = Uuid::new_v4();
    store
        .record_outcome(
            &scope,
            decision_id,
            "checkout::broken",
            "Fix the payment provider",
            true,
            Some("resolved"),
        )
        .await
        .expect("record outcome");

    let outcomes = store.outcomes(&scope, 10).await.expect("list outcomes");
    assert_eq!(outcomes.len(), 1);
    assert_eq!(outcomes[0].decision_id, decision_id);
    assert_eq!(outcomes[0].problem_key, "checkout::broken");
    assert_eq!(outcomes[0].action, "Fix the payment provider");
    assert!(outcomes[0].solved);
    assert_eq!(outcomes[0].outcome.as_deref(), Some("resolved"));
    assert!(store
        .outcomes(&other, 10)
        .await
        .expect("list other outcomes")
        .is_empty());

    sqlx::query("DELETE FROM qb_decision_outcomes WHERE scope_id = $1")
        .bind(scope.as_str())
        .execute(store.pool())
        .await
        .expect("cleanup outcomes");
    sqlx::query("DELETE FROM qb_intelligence WHERE scope_id = $1")
        .bind(scope.as_str())
        .execute(store.pool())
        .await
        .expect("cleanup intelligence");
    sqlx::query("DELETE FROM qb_signals WHERE scope_id = $1")
        .bind(scope.as_str())
        .execute(store.pool())
        .await
        .expect("cleanup signals");
}
