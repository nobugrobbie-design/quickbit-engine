use serde::{Deserialize, Serialize};

use super::{Language, Quality, Sentiment, Severity, SignalType};

/// Structured enrichment of a signal.
///
/// `source` records provenance: `"rules"` for the deterministic offline path,
/// or a provider name (for example `"groq"`) when an LLM contributed.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Enrichment {
    pub language: Language,
    pub sentiment: Sentiment,
    pub sentiment_confidence: f32,
    pub sentiment_nuance: Option<String>,
    pub category: Option<String>,
    pub category_confidence: f32,
    pub topic: Option<String>,
    pub intent: Option<String>,
    pub urgency: f32,
    pub urgency_reason: Option<String>,
    pub quality: Quality,
    pub entities: Vec<String>,
    pub pii_flags: Vec<String>,
    pub summary: Option<String>,
    pub source: String,
}

impl Default for Enrichment {
    fn default() -> Self {
        Self {
            language: Language::Unknown,
            sentiment: Sentiment::Neutral,
            sentiment_confidence: 0.0,
            sentiment_nuance: None,
            category: None,
            category_confidence: 0.0,
            topic: None,
            intent: None,
            urgency: 0.0,
            urgency_reason: None,
            quality: Quality::Low,
            entities: Vec::new(),
            pii_flags: Vec::new(),
            summary: None,
            source: "rules".to_string(),
        }
    }
}

impl Enrichment {
    pub fn is_llm(&self) -> bool {
        matches!(
            self.source.as_str(),
            "groq" | "openrouter" | "openai" | "local_rules+llm"
        )
    }
}

/// Deterministic technical fingerprint extracted from the signal.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct TechnicalInfo {
    #[serde(skip_serializing_if = "String::is_empty")]
    pub failure_mode: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub signals: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error_type: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub fingerprint: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub component: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub operation: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub user_impact_confidence: Option<f32>,
}

impl TechnicalInfo {
    pub fn is_empty(&self) -> bool {
        self.failure_mode.is_empty() && self.signals.is_empty()
    }

    pub fn has(&self, mode: &str) -> bool {
        self.signals.iter().any(|signal| signal == mode)
    }
}

/// What the signal says about the user's ability to complete an action.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UserImpact {
    #[serde(rename = "type")]
    pub impact_type: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub action: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub operation: Option<String>,
    pub scope: String,
    pub level: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub confidence: Option<f32>,
}

/// Hypothetical business impact. Always a hypothesis, never a fact.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BusinessImpact {
    #[serde(rename = "type")]
    pub impact_type: String,
    pub scope: String,
    pub level: String,
    pub confidence: f32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hypothesis: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub basis: Option<String>,
}

/// Fields produced by the v2 signal-understanding layer.
#[derive(Debug, Clone, PartialEq)]
pub struct DetailedEnrichment {
    pub normalized_content: String,
    pub signal_type: SignalType,
    pub category: Option<String>,
    pub intent: Option<String>,
    pub sentiment: Sentiment,
    pub severity: Severity,
    pub failure_mode: String,
    pub technical: TechnicalInfo,
    pub keywords: Vec<String>,
    pub entities: Vec<String>,
    pub quality_score: f32,
    pub semantic_confidence: f32,
    pub user_impact: UserImpact,
    pub business_impact: BusinessImpact,
    pub enrichment_source: String,
    pub enrichment_version: String,
    pub embedding_text: String,
}
