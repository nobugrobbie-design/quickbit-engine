//! Deterministic intelligence pipeline.
//!
//! Signal → cluster → case → insight → evidence → root cause → prediction →
//! recommendation → decision → snapshot.
//!
//! Everything here is offline and deterministic. The optional LLM only
//! rewrites the decision narrative; it never changes scores, rankings, or the
//! evidence that produced them.
//!
//! Each stage lives in its own module. `rebuild` below is the only
//! orchestrator; stages never call the host.

mod agreements;
mod case;
mod clustering;
mod correlation;
mod decision;
mod evidence;
mod insight;
mod recommendation;
mod relationships;
mod scoring;
mod snapshot;
mod titles;
mod util;

#[cfg(test)]
mod tests;

use self::case::infer_root_cause;
use self::scoring::calculate_confidence;
use self::util::best_memory;
use crate::config::EngineConfig;
use crate::domain::{IntelligenceState, Signal};
use crate::ports::{Clock, IdGenerator};

/// The engine that derives intelligence from a list of signals.
///
/// It is stateless: callers pass the previous state so ids and versions are
/// preserved across ingests.
pub struct IntelligenceEngine<'a> {
    config: &'a EngineConfig,
    ids: &'a dyn IdGenerator,
    clock: &'a dyn Clock,
}

impl<'a> IntelligenceEngine<'a> {
    pub fn new(config: &'a EngineConfig, ids: &'a dyn IdGenerator, clock: &'a dyn Clock) -> Self {
        Self { config, ids, clock }
    }

    /// Rebuilds the full intelligence state from scratch while preserving ids
    /// of clusters, cases, insights, recommendations and decisions that still
    /// exist in the previous state.
    pub fn rebuild(&self, signals: &[Signal], previous: &IntelligenceState) -> IntelligenceState {
        let clusters = self.build_clusters(signals, &previous.clusters);

        let mut cases = Vec::with_capacity(clusters.len());
        let mut insights = Vec::with_capacity(clusters.len());
        let mut recommendations = Vec::with_capacity(clusters.len());
        let mut decisions = Vec::with_capacity(clusters.len());

        for cluster in &clusters {
            let previous_case = previous
                .cases
                .iter()
                .find(|case| case.cluster.id == cluster.id);
            let mut case = self.build_case(cluster, previous_case);
            self.apply_case_intelligence(&mut case);

            let evidence = self.build_evidence(&case);
            let evidence_strength = if evidence.is_empty() {
                0.0
            } else {
                evidence.iter().map(|item| item.score).sum::<f32>() / evidence.len() as f32
            };

            let confidence = calculate_confidence(
                cluster.semantic_score,
                case.impact_score,
                case.severity_score,
                case.recurrence_score,
                case.trend_score,
                evidence_strength,
            );
            let root_cause = infer_root_cause(&case);

            let previous_insight = previous
                .insights
                .iter()
                .find(|insight| insight.case.id == case.id);
            let insight = self.build_insight(case.clone(), confidence, previous_insight);
            let prediction = self.build_prediction(&case);
            let memory = best_memory(&previous.memories, &cluster.title);

            let previous_recommendation = previous
                .recommendations
                .iter()
                .find(|recommendation| recommendation.insight.id == insight.id);
            let recommendation = self.build_recommendation(
                &insight,
                evidence,
                Some(prediction),
                memory,
                root_cause.as_deref(),
                previous_recommendation,
            );

            let previous_decision = previous
                .decisions
                .iter()
                .find(|decision| decision.recommendation.id == recommendation.id);
            let decision =
                self.build_decision(&recommendation, root_cause.as_deref(), previous_decision);

            cases.push(case);
            insights.push(insight);
            recommendations.push(recommendation);
            decisions.push(decision);
        }

        let decisions = self.rank(decisions);
        let events = self.build_events(&decisions, &previous.events);
        let snapshot = self.build_snapshot(
            signals,
            &clusters,
            &cases,
            &insights,
            &recommendations,
            &decisions,
            &events,
            previous,
        );

        IntelligenceState {
            clusters,
            cases,
            insights,
            recommendations,
            decisions,
            snapshot: Some(snapshot),
            events,
            memories: previous.memories.clone(),
        }
    }
}
