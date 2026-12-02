use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::Case;

fn stable() -> String {
    "stable".to_string()
}

fn low() -> String {
    "low".to_string()
}

/// Statistical breakdown of an insight score.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScoreBreakdown {
    pub id: Uuid,
    #[serde(default)]
    pub reach: f32,
    #[serde(default)]
    pub rate: f32,
    #[serde(default)]
    pub growth: f32,
    #[serde(default)]
    pub recency: f32,
    #[serde(default)]
    pub negativity: f32,
    #[serde(default)]
    pub urgency: f32,
    #[serde(default)]
    pub quality: f32,
    #[serde(default)]
    pub total: f32,
    #[serde(default)]
    pub ci_low: f32,
    #[serde(default)]
    pub ci_high: f32,
}

/// The interpreted meaning of a case.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Insight {
    pub id: Uuid,
    pub title: String,
    pub description: String,
    #[serde(default)]
    pub narrative: Option<String>,
    pub confidence: f32,
    #[serde(default = "stable")]
    pub trend: String,
    #[serde(default = "low")]
    pub urgency: String,
    pub case: Case,
    #[serde(default)]
    pub score: Option<ScoreBreakdown>,
}
