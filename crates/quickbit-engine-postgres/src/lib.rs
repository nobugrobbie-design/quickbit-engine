//! PostgreSQL adapter for the QuickBit engine.
//!
//! - Signals are stored normalized in `qb_signals`.
//! - Derived intelligence is stored as one JSONB document per scope in
//!   `qb_intelligence` (rebuilt atomically by the engine).
//! - Outcome history is appended to `qb_decision_outcomes`.
//!
//! Migrations are embedded in the binary, so a standalone server only needs a
//! `DATABASE_URL` to bootstrap its schema.

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use quickbit_engine::domain::{IntelligenceState, ScopeId, Signal};
use quickbit_engine::error::StoreError;
use quickbit_engine::ports::{IntelligenceStore, SignalStore};
use serde::Serialize;
use sqlx::postgres::{PgPool, PgPoolOptions};
use sqlx::Row;
use uuid::Uuid;

static MIGRATOR: sqlx::migrate::Migrator = sqlx::migrate!("./migrations");

/// SQLx-backed store.
#[derive(Debug, Clone)]
pub struct PgStore {
    pool: PgPool,
}

impl PgStore {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    /// Connects to PostgreSQL using `DATABASE_URL`-style configuration.
    pub async fn connect(database_url: &str) -> Result<Self, sqlx::Error> {
        let pool = PgPoolOptions::new()
            .max_connections(10)
            .connect(database_url)
            .await?;

        Ok(Self::new(pool))
    }

    /// Applies every embedded migration. Safe to call on every boot.
    pub async fn migrate(&self) -> Result<(), sqlx::migrate::MigrateError> {
        MIGRATOR.run(&self.pool).await
    }

    pub fn pool(&self) -> &PgPool {
        &self.pool
    }

    /// Appends a durable outcome record.
    #[allow(clippy::too_many_arguments)]
    pub async fn record_outcome(
        &self,
        scope: &ScopeId,
        decision_id: Uuid,
        problem_key: &str,
        action: &str,
        solved: bool,
        outcome: Option<&str>,
    ) -> Result<(), StoreError> {
        sqlx::query(
            "INSERT INTO qb_decision_outcomes \
             (id, scope_id, decision_id, problem_key, action, solved, outcome) \
             VALUES ($1, $2, $3, $4, $5, $6, $7)",
        )
        .bind(Uuid::new_v4())
        .bind(scope.as_str())
        .bind(decision_id)
        .bind(problem_key)
        .bind(action)
        .bind(solved)
        .bind(outcome)
        .execute(&self.pool)
        .await
        .map_err(store_error)?;

        Ok(())
    }

    /// Returns the latest outcome history for a scope, newest first.
    pub async fn outcomes(
        &self,
        scope: &ScopeId,
        limit: i64,
    ) -> Result<Vec<OutcomeRecord>, StoreError> {
        let rows = sqlx::query(
            "SELECT id, decision_id, problem_key, action, solved, outcome, created_at \
             FROM qb_decision_outcomes \
             WHERE scope_id = $1 \
             ORDER BY created_at DESC \
             LIMIT $2",
        )
        .bind(scope.as_str())
        .bind(limit)
        .fetch_all(&self.pool)
        .await
        .map_err(store_error)?;

        Ok(rows
            .into_iter()
            .map(|row| OutcomeRecord {
                id: row.get("id"),
                decision_id: row.get("decision_id"),
                problem_key: row.get("problem_key"),
                action: row.get("action"),
                solved: row.get("solved"),
                outcome: row.get("outcome"),
                created_at: row.get("created_at"),
            })
            .collect())
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct OutcomeRecord {
    pub id: Uuid,
    pub decision_id: Uuid,
    pub problem_key: String,
    pub action: String,
    pub solved: bool,
    pub outcome: Option<String>,
    pub created_at: DateTime<Utc>,
}

#[async_trait]
impl SignalStore for PgStore {
    async fn save(&self, signal: &Signal) -> Result<(), StoreError> {
        let data = serde_json::to_value(signal).map_err(json_error)?;

        sqlx::query(
            "INSERT INTO qb_signals (scope_id, id, data, created_at) \
             VALUES ($1, $2, $3, $4) \
             ON CONFLICT (scope_id, id) DO UPDATE \
             SET data = EXCLUDED.data, created_at = EXCLUDED.created_at",
        )
        .bind(signal.scope.as_str())
        .bind(signal.id)
        .bind(data)
        .bind(signal.created_at)
        .execute(&self.pool)
        .await
        .map_err(store_error)?;

        Ok(())
    }

    async fn get(&self, scope: &ScopeId, id: Uuid) -> Result<Option<Signal>, StoreError> {
        let row = sqlx::query("SELECT data FROM qb_signals WHERE scope_id = $1 AND id = $2")
            .bind(scope.as_str())
            .bind(id)
            .fetch_optional(&self.pool)
            .await
            .map_err(store_error)?;

        row.map(|row| {
            let data: serde_json::Value = row.get("data");
            serde_json::from_value(data).map_err(json_error)
        })
        .transpose()
    }

    async fn list(&self, scope: &ScopeId) -> Result<Vec<Signal>, StoreError> {
        let rows = sqlx::query("SELECT data FROM qb_signals WHERE scope_id = $1 ORDER BY seq ASC")
            .bind(scope.as_str())
            .fetch_all(&self.pool)
            .await
            .map_err(store_error)?;

        rows.into_iter()
            .map(|row| {
                let data: serde_json::Value = row.get("data");
                serde_json::from_value(data).map_err(json_error)
            })
            .collect()
    }

    async fn count(&self, scope: &ScopeId) -> Result<usize, StoreError> {
        let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM qb_signals WHERE scope_id = $1")
            .bind(scope.as_str())
            .fetch_one(&self.pool)
            .await
            .map_err(store_error)?;

        Ok(count as usize)
    }
}

#[async_trait]
impl IntelligenceStore for PgStore {
    async fn load_intelligence(&self, scope: &ScopeId) -> Result<IntelligenceState, StoreError> {
        let row = sqlx::query("SELECT data FROM qb_intelligence WHERE scope_id = $1")
            .bind(scope.as_str())
            .fetch_optional(&self.pool)
            .await
            .map_err(store_error)?;

        match row {
            Some(row) => {
                let data: serde_json::Value = row.get("data");
                serde_json::from_value(data).map_err(json_error)
            }
            None => Ok(IntelligenceState::default()),
        }
    }

    async fn save_intelligence(
        &self,
        scope: &ScopeId,
        state: &IntelligenceState,
    ) -> Result<(), StoreError> {
        let data = serde_json::to_value(state).map_err(json_error)?;

        sqlx::query(
            "INSERT INTO qb_intelligence (scope_id, data, updated_at) \
             VALUES ($1, $2, now()) \
             ON CONFLICT (scope_id) DO UPDATE \
             SET data = EXCLUDED.data, updated_at = now()",
        )
        .bind(scope.as_str())
        .bind(data)
        .execute(&self.pool)
        .await
        .map_err(store_error)?;

        Ok(())
    }
}

fn store_error(error: sqlx::Error) -> StoreError {
    StoreError::new(format!("postgres: {error}"))
}

fn json_error(error: serde_json::Error) -> StoreError {
    StoreError::new(format!("json: {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migrations_are_embedded() {
        assert!(!MIGRATOR.migrations.is_empty());
    }
}
