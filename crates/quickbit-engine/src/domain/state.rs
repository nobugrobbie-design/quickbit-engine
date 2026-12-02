use serde::{Deserialize, Serialize};

use super::{Case, Cluster, Decision, Event, Insight, Memory, Recommendation, Snapshot};

/// Persisted intelligence for one scope.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct IntelligenceState {
    #[serde(default)]
    pub clusters: Vec<Cluster>,
    #[serde(default)]
    pub cases: Vec<Case>,
    #[serde(default)]
    pub insights: Vec<Insight>,
    #[serde(default)]
    pub recommendations: Vec<Recommendation>,
    #[serde(default)]
    pub decisions: Vec<Decision>,
    #[serde(default)]
    pub snapshot: Option<Snapshot>,
    #[serde(default)]
    pub events: Vec<Event>,
    #[serde(default)]
    pub memories: Vec<Memory>,
}
