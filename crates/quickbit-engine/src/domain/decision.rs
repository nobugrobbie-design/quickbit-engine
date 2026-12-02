use serde::{Deserialize, Serialize};
use serde_json::Value;
use uuid::Uuid;

use super::Recommendation;

/// The ranked, actionable decision produced by the engine.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Decision {
    pub id: Uuid,
    #[serde(default)]
    pub rank: u32,
    #[serde(default)]
    pub score: f32,
    #[serde(default = "low")]
    pub priority: String,
    #[serde(default)]
    pub confidence: f32,
    #[serde(default = "one")]
    pub version: u32,
    #[serde(default)]
    pub reason: String,
    #[serde(default)]
    pub root_cause: Option<String>,
    #[serde(default)]
    pub narrative: Option<Value>,
    #[serde(default)]
    pub rationale: Option<String>,
    #[serde(default)]
    pub evidence: Option<Value>,
    pub recommendation: Recommendation,
}

fn low() -> String {
    "low".to_string()
}

fn one() -> u32 {
    1
}
