use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::Signal;

fn one() -> u32 {
    1
}

/// A group of signals that describe the same problem.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Cluster {
    pub id: Uuid,
    pub title: String,
    #[serde(default)]
    pub signals: Vec<Signal>,
    #[serde(default)]
    pub centroid: Vec<f32>,
    #[serde(default = "one")]
    pub version: u32,
    pub first_seen: DateTime<Utc>,
    pub last_seen: DateTime<Utc>,
    #[serde(default)]
    pub embedding: Vec<f32>,
    #[serde(default)]
    pub representative_id: Option<Uuid>,
    #[serde(default)]
    pub label: Option<String>,
    #[serde(default)]
    pub semantic_score: f32,
    #[serde(default)]
    pub noise: bool,
}

impl Cluster {
    pub fn display_title(&self) -> &str {
        self.label.as_deref().unwrap_or(&self.title)
    }
}
