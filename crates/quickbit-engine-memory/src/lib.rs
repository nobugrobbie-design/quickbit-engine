//! In-memory store adapter.
//!
//! Useful for tests, demos, embedded use, and the offline quickstart. Data is
//! lost when the process exits. Reads are isolated by [`ScopeId`].

use std::collections::HashMap;
use std::sync::RwLock;

use async_trait::async_trait;
use quickbit_engine::domain::{IntelligenceState, ScopeId, Signal};
use quickbit_engine::error::StoreError;
use quickbit_engine::ports::{IntelligenceStore, SignalStore};
use uuid::Uuid;

#[derive(Debug, Default)]
pub struct MemoryStore {
    signals: RwLock<HashMap<ScopeId, Vec<Signal>>>,
    intelligence: RwLock<HashMap<ScopeId, IntelligenceState>>,
}

impl MemoryStore {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn clear(&self) -> Result<(), StoreError> {
        self.signals
            .write()
            .map_err(|_| StoreError::new("memory store lock poisoned"))?
            .clear();
        self.intelligence
            .write()
            .map_err(|_| StoreError::new("memory store lock poisoned"))?
            .clear();
        Ok(())
    }
}

#[async_trait]
impl SignalStore for MemoryStore {
    async fn save(&self, signal: &Signal) -> Result<(), StoreError> {
        let mut guard = self
            .signals
            .write()
            .map_err(|_| StoreError::new("memory store lock poisoned"))?;

        let signals = guard.entry(signal.scope.clone()).or_default();

        if let Some(existing) = signals.iter_mut().find(|current| current.id == signal.id) {
            *existing = signal.clone();
        } else {
            signals.push(signal.clone());
        }

        Ok(())
    }

    async fn get(&self, scope: &ScopeId, id: Uuid) -> Result<Option<Signal>, StoreError> {
        let guard = self
            .signals
            .read()
            .map_err(|_| StoreError::new("memory store lock poisoned"))?;

        Ok(guard
            .get(scope)
            .and_then(|signals| signals.iter().find(|signal| signal.id == id).cloned()))
    }

    async fn list(&self, scope: &ScopeId) -> Result<Vec<Signal>, StoreError> {
        let guard = self
            .signals
            .read()
            .map_err(|_| StoreError::new("memory store lock poisoned"))?;

        Ok(guard.get(scope).cloned().unwrap_or_default())
    }

    async fn count(&self, scope: &ScopeId) -> Result<usize, StoreError> {
        let guard = self
            .signals
            .read()
            .map_err(|_| StoreError::new("memory store lock poisoned"))?;

        Ok(guard.get(scope).map_or(0, Vec::len))
    }
}

#[async_trait]
impl IntelligenceStore for MemoryStore {
    async fn load_intelligence(&self, scope: &ScopeId) -> Result<IntelligenceState, StoreError> {
        let guard = self
            .intelligence
            .read()
            .map_err(|_| StoreError::new("memory store lock poisoned"))?;

        Ok(guard.get(scope).cloned().unwrap_or_default())
    }

    async fn save_intelligence(
        &self,
        scope: &ScopeId,
        state: &IntelligenceState,
    ) -> Result<(), StoreError> {
        self.intelligence
            .write()
            .map_err(|_| StoreError::new("memory store lock poisoned"))?
            .insert(scope.clone(), state.clone());

        Ok(())
    }
}
