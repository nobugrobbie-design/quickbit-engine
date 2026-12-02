use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use uuid::Uuid;

use super::{Case, Cluster, Decision, Insight, Recommendation};

fn now() -> DateTime<Utc> {
    Utc::now()
}

fn empty_object() -> Value {
    Value::Object(Map::new())
}

/// An event emitted by the engine (audit trail).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Event {
    pub id: Uuid,
    #[serde(rename = "type")]
    pub event_type: String,
    pub entity_id: Uuid,
    #[serde(default)]
    pub category: String,
    #[serde(default = "empty_object")]
    pub data: Value,
    #[serde(default = "now")]
    pub created_at: DateTime<Utc>,
}

/// Learned action outcome for a problem.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Memory {
    pub id: Uuid,
    pub problem_key: String,
    pub action: String,
    #[serde(default)]
    pub attempts: u32,
    #[serde(default)]
    pub successes: u32,
    #[serde(default)]
    pub success_rate: f32,
    #[serde(default = "half")]
    pub confidence: f32,
    #[serde(default)]
    pub last_outcome: Option<String>,
    #[serde(default = "now")]
    pub updated_at: DateTime<Utc>,
}

fn half() -> f32 {
    0.5
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Trend {
    pub id: Uuid,
    pub category: String,
    #[serde(default)]
    pub previous_signals: usize,
    #[serde(default)]
    pub current_signals: usize,
    #[serde(default)]
    pub previous_confidence: f32,
    #[serde(default)]
    pub current_confidence: f32,
    #[serde(default = "same")]
    pub direction: String,
}

fn same() -> String {
    "SAME".to_string()
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TrendPattern {
    pub id: Uuid,
    pub category: String,
    #[serde(default)]
    pub values: Vec<i64>,
    #[serde(default = "stable")]
    pub pattern: String,
    #[serde(default)]
    pub avg_change: f32,
}

fn stable() -> String {
    "STABLE".to_string()
}

/// A full, self-contained view of the engine's intelligence for one scope.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Snapshot {
    pub id: Uuid,
    #[serde(default = "now")]
    pub created_at: DateTime<Utc>,
    #[serde(default)]
    pub total_signals: usize,
    #[serde(default)]
    pub total_clusters: usize,
    #[serde(default)]
    pub total_cases: usize,
    #[serde(default)]
    pub total_insights: usize,
    #[serde(default)]
    pub total_recommendations: usize,
    #[serde(default)]
    pub total_decisions: usize,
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
    pub trends: Vec<Trend>,
    #[serde(default)]
    pub patterns: Vec<TrendPattern>,
    #[serde(default)]
    pub events: Vec<Event>,
}
