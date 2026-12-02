use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use uuid::Uuid;

use super::Cluster;

fn empty_object() -> Value {
    Value::Object(Map::new())
}

fn feedback_only() -> String {
    "feedback_only".to_string()
}

/// A consolidated problem built from one cluster.
///
/// Nested analyses (`correlation`, `agreements`, `hypotheses`,
/// `relationships`) are JSON objects so the contract stays extensible and
/// mirrors the Python engine.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Case {
    pub id: Uuid,
    pub title: String,
    #[serde(default)]
    pub category: Option<String>,
    #[serde(default)]
    pub intent: Option<String>,
    #[serde(default)]
    pub total_signals: usize,
    #[serde(default)]
    pub negative_signals: usize,
    #[serde(default)]
    pub positive_signals: usize,
    #[serde(default)]
    pub neutral_signals: usize,
    #[serde(default)]
    pub impact_score: f32,
    #[serde(default)]
    pub severity_score: f32,
    #[serde(default)]
    pub recurrence_score: f32,
    #[serde(default)]
    pub trend_score: f32,
    #[serde(default)]
    pub evidence_strength: f32,
    #[serde(default)]
    pub quality_score: f32,
    #[serde(default)]
    pub signal_types: Vec<String>,
    #[serde(default)]
    pub failure_modes: Vec<String>,
    #[serde(default)]
    pub layers: Vec<String>,
    #[serde(default)]
    pub multi_layer: bool,
    #[serde(default = "feedback_only")]
    pub pattern: String,
    #[serde(default = "empty_object")]
    pub correlation: Value,
    #[serde(default)]
    pub hypotheses: Vec<Value>,
    #[serde(default = "empty_object")]
    pub agreements: Value,
    #[serde(default)]
    pub relationships: Vec<Value>,
    pub cluster: Cluster,
}
