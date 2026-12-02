use std::sync::Arc;

use uuid::Uuid;

use crate::config::EngineConfig;
use crate::domain::{IntelligenceState, Memory, ScopeId, Signal, SignalInput, Snapshot};
use crate::enrichment::{normalize_content, validate_content, RuleEnricher};
use crate::error::EngineError;
use crate::intelligence::IntelligenceEngine;
use crate::ports::{
    Clock, EmbeddingProvider, IdGenerator, LanguageDetector, LlmProvider, Store, SystemClock,
    UuidGenerator,
};

/// Result of ingesting one signal.
#[derive(Debug, Clone)]
pub struct IngestOutcome {
    /// `false` when validation rejected the content. The signal is still
    /// persisted (with `validation_errors`) so hosts can audit it.
    pub accepted: bool,
    pub signal: Signal,
}

/// The host-independent engine.
///
/// It owns no HTTP server, no database connection, and no global state. All
/// external capabilities are injected through [`EngineBuilder`].
pub struct Engine {
    store: Arc<dyn Store>,
    embedder: Arc<dyn EmbeddingProvider>,
    detector: Arc<dyn LanguageDetector>,
    #[allow(dead_code)]
    llm: Option<Arc<dyn LlmProvider>>,
    clock: Arc<dyn Clock>,
    ids: Arc<dyn IdGenerator>,
    config: EngineConfig,
}

impl Engine {
    pub fn builder() -> EngineBuilder {
        EngineBuilder::default()
    }

    pub fn config(&self) -> &EngineConfig {
        &self.config
    }

    /// Normalizes, validates, enriches, embeds, persists a signal, and then
    /// recomputes the derived intelligence for the scope.
    ///
    /// The deterministic rules always run. No network call is made unless the
    /// host explicitly plugs an LLM provider and enables it in the config.
    pub async fn ingest(
        &self,
        scope: &ScopeId,
        input: SignalInput,
    ) -> Result<IngestOutcome, EngineError> {
        let mut outcomes = self.ingest_many(scope, vec![input]).await?;
        outcomes
            .pop()
            .ok_or_else(|| EngineError::NotFound("ingest outcome".to_string()))
    }

    /// Ingests a batch and rebuilds the derived intelligence exactly once.
    ///
    /// Widgets send several events at a time; batching avoids an O(n) rebuild
    /// per event while keeping the same per-signal enrichment.
    pub async fn ingest_many(
        &self,
        scope: &ScopeId,
        inputs: Vec<SignalInput>,
    ) -> Result<Vec<IngestOutcome>, EngineError> {
        if scope.is_empty() {
            return Err(EngineError::EmptyScope);
        }

        let mut outcomes = Vec::with_capacity(inputs.len());

        for input in inputs {
            let now = self.clock.now();
            let mut signal = Signal::from_input(scope, input, now, self.ids.new_id());

            signal.content = normalize_content(&signal.content);
            validate_content(&mut signal, &self.config);

            let enriched =
                RuleEnricher::new(self.detector.as_ref(), &self.config.enrichment.version)
                    .enrich(&signal.content);
            let embedding_text = enriched.detailed.embedding_text.clone();

            if signal.valid {
                signal.apply_coarse_enrichment(enriched.coarse);
            }
            signal.apply_detailed_enrichment(enriched.detailed);

            signal.embedding = self.embedder.embed(&embedding_text).await?;
            self.store.save(&signal).await?;

            outcomes.push(IngestOutcome {
                accepted: signal.valid,
                signal,
            });
        }

        if !outcomes.is_empty() {
            self.rebuild_intelligence(scope).await?;
        }

        Ok(outcomes)
    }

    pub async fn signal(&self, scope: &ScopeId, id: Uuid) -> Result<Option<Signal>, EngineError> {
        Ok(self.store.get(scope, id).await?)
    }

    pub async fn signals(&self, scope: &ScopeId) -> Result<Vec<Signal>, EngineError> {
        Ok(self.store.list(scope).await?)
    }

    pub async fn count(&self, scope: &ScopeId) -> Result<usize, EngineError> {
        Ok(self.store.count(scope).await?)
    }

    /// Returns the latest persisted intelligence for the scope.
    pub async fn intelligence(&self, scope: &ScopeId) -> Result<IntelligenceState, EngineError> {
        Ok(self.store.load_intelligence(scope).await?)
    }

    /// Returns the latest snapshot, if the scope has been processed.
    pub async fn snapshot(&self, scope: &ScopeId) -> Result<Option<Snapshot>, EngineError> {
        Ok(self.store.load_intelligence(scope).await?.snapshot)
    }

    /// Rebuilds all derived intelligence from the stored signals.
    ///
    /// Useful after importing historical data or changing the clustering
    /// configuration.
    pub async fn refresh(&self, scope: &ScopeId) -> Result<IntelligenceState, EngineError> {
        if scope.is_empty() {
            return Err(EngineError::EmptyScope);
        }

        self.rebuild_intelligence(scope).await
    }

    /// Records a human outcome for a decision and updates the learned memory.
    ///
    /// The next rebuild uses the best remembered action for the same problem.
    pub async fn record_outcome(
        &self,
        scope: &ScopeId,
        decision_id: Uuid,
        solved: bool,
        outcome: String,
    ) -> Result<Memory, EngineError> {
        if scope.is_empty() {
            return Err(EngineError::EmptyScope);
        }

        let mut state = self.store.load_intelligence(scope).await?;
        let decision = state
            .decisions
            .iter()
            .find(|decision| decision.id == decision_id)
            .ok_or_else(|| EngineError::NotFound(format!("decision {decision_id}")))?;

        let problem_key = decision.recommendation.insight.case.cluster.title.clone();
        let action = decision.recommendation.action.clone();
        let now = self.clock.now();

        let existing = state
            .memories
            .iter_mut()
            .find(|memory| memory.problem_key == problem_key && memory.action == action);

        let memory = if let Some(memory) = existing {
            memory.attempts = memory.attempts.saturating_add(1);
            if solved {
                memory.successes = memory.successes.saturating_add(1);
            }
            memory.success_rate = round2(memory.successes as f32 / memory.attempts.max(1) as f32);
            memory.confidence = round2(0.5 * memory.confidence + 0.5 * memory.success_rate);
            memory.last_outcome = Some(outcome);
            memory.updated_at = now;
            memory.clone()
        } else {
            let successes = u32::from(solved);
            let success_rate = if solved { 1.0 } else { 0.0 };
            let memory = Memory {
                id: self.ids.new_id(),
                problem_key: problem_key.clone(),
                action: action.clone(),
                attempts: 1,
                successes,
                success_rate,
                confidence: round2(0.5 * 0.5 + 0.5 * success_rate),
                last_outcome: Some(outcome),
                updated_at: now,
            };
            state.memories.push(memory.clone());
            memory
        };

        self.store.save_intelligence(scope, &state).await?;

        Ok(memory)
    }

    async fn rebuild_intelligence(
        &self,
        scope: &ScopeId,
    ) -> Result<IntelligenceState, EngineError> {
        let signals = self.store.list(scope).await?;
        let previous = self.store.load_intelligence(scope).await?;
        let intelligence =
            IntelligenceEngine::new(&self.config, self.ids.as_ref(), self.clock.as_ref());
        let state = intelligence.rebuild(&signals, &previous);
        self.store.save_intelligence(scope, &state).await?;
        Ok(state)
    }
}

fn round2(value: f32) -> f32 {
    (value * 100.0).round() / 100.0
}

/// Builder that makes every dependency explicit.
pub struct EngineBuilder {
    store: Option<Arc<dyn Store>>,
    embedder: Option<Arc<dyn EmbeddingProvider>>,
    detector: Option<Arc<dyn LanguageDetector>>,
    llm: Option<Arc<dyn LlmProvider>>,
    clock: Arc<dyn Clock>,
    ids: Arc<dyn IdGenerator>,
    config: EngineConfig,
}

impl Default for EngineBuilder {
    fn default() -> Self {
        Self {
            store: None,
            embedder: None,
            detector: None,
            llm: None,
            clock: Arc::new(SystemClock),
            ids: Arc::new(UuidGenerator),
            config: EngineConfig::default(),
        }
    }
}

impl EngineBuilder {
    pub fn store(mut self, store: Arc<dyn Store>) -> Self {
        self.store = Some(store);
        self
    }

    pub fn embedder(mut self, embedder: Arc<dyn EmbeddingProvider>) -> Self {
        self.embedder = Some(embedder);
        self
    }

    pub fn language_detector(mut self, detector: Arc<dyn LanguageDetector>) -> Self {
        self.detector = Some(detector);
        self
    }

    pub fn llm(mut self, llm: Arc<dyn LlmProvider>) -> Self {
        self.llm = Some(llm);
        self
    }

    pub fn clock(mut self, clock: Arc<dyn Clock>) -> Self {
        self.clock = clock;
        self
    }

    pub fn id_generator(mut self, ids: Arc<dyn IdGenerator>) -> Self {
        self.ids = ids;
        self
    }

    pub fn config(mut self, config: EngineConfig) -> Self {
        self.config = config;
        self
    }

    pub fn build(self) -> Result<Engine, EngineError> {
        let store = self.store.ok_or(EngineError::MissingComponent("store"))?;
        let embedder = self
            .embedder
            .ok_or(EngineError::MissingComponent("embedder"))?;
        let detector = self
            .detector
            .ok_or(EngineError::MissingComponent("language detector"))?;

        Ok(Engine {
            store,
            embedder,
            detector,
            llm: self.llm,
            clock: self.clock,
            ids: self.ids,
            config: self.config,
        })
    }
}
