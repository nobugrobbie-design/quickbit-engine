use async_trait::async_trait;
use uuid::Uuid;

use crate::domain::{IntelligenceState, ScopeId, Signal};
use crate::error::StoreError;

/// Persistence port for signals.
///
/// Implementations are free to use memory, PostgreSQL, SQLite, an object store,
/// or anything else. The engine only requires that reads and writes are
/// isolated by [`ScopeId`].
#[async_trait]
pub trait SignalStore: Send + Sync {
    /// Inserts or replaces a signal, keyed by `(signal.scope, signal.id)`.
    async fn save(&self, signal: &Signal) -> Result<(), StoreError>;

    async fn get(&self, scope: &ScopeId, id: Uuid) -> Result<Option<Signal>, StoreError>;

    /// Returns signals in insertion order.
    async fn list(&self, scope: &ScopeId) -> Result<Vec<Signal>, StoreError>;

    async fn count(&self, scope: &ScopeId) -> Result<usize, StoreError>;
}

/// Persistence port for the derived intelligence (clusters, cases, insights,
/// recommendations, decisions, snapshot, telemetry, learned memories).
#[async_trait]
pub trait IntelligenceStore: Send + Sync {
    async fn load_intelligence(&self, scope: &ScopeId) -> Result<IntelligenceState, StoreError>;

    async fn save_intelligence(
        &self,
        scope: &ScopeId,
        state: &IntelligenceState,
    ) -> Result<(), StoreError>;
}

/// The complete persistence contract expected by [`crate::Engine`].
///
/// Any adapter that implements both ports gets this trait for free.
pub trait Store: SignalStore + IntelligenceStore {}

impl<T: SignalStore + IntelligenceStore> Store for T {}
