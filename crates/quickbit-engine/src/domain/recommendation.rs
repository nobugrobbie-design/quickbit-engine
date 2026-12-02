use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::Insight;

/// One piece of evidence supporting a recommendation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Evidence {
    pub id: Uuid,
    pub kind: String,
    pub title: String,
    pub description: String,
    #[serde(default)]
    pub score: f32,
    #[serde(default)]
    pub signal_ids: Vec<Uuid>,
}

/// Forward-looking hypothesis attached to a recommendation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Prediction {
    pub id: Uuid,
    pub statement: String,
    pub risk: String,
    pub probability: f32,
    pub horizon_hours: u32,
    #[serde(default)]
    pub drivers: Vec<String>,
}

/// The recommended action for an insight.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Recommendation {
    pub id: Uuid,
    pub title: String,
    pub priority: String,
    pub action: String,
    pub reason: String,
    pub confidence: f32,
    #[serde(default)]
    pub expected_impact: f32,
    #[serde(default)]
    pub effort: f32,
    #[serde(default)]
    pub risk: f32,
    #[serde(default)]
    pub evidence: Vec<Evidence>,
    #[serde(default)]
    pub prediction: Option<Prediction>,
    pub insight: Insight,
}
