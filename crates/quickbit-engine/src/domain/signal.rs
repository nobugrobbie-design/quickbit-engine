use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use uuid::Uuid;

use super::{
    BusinessImpact, DetailedEnrichment, Enrichment, Language, ScopeId, Sentiment, Severity,
    SignalSource, SignalType, TechnicalInfo, UserImpact,
};

fn empty_metadata() -> Value {
    Value::Object(Map::new())
}

fn default_true() -> bool {
    true
}

fn now() -> DateTime<Utc> {
    Utc::now()
}

fn default_enrichment_source() -> String {
    "none".to_string()
}

/// Input accepted by [`crate::Engine::ingest`].
///
/// The engine assigns the id and timestamps when they are absent, which keeps
/// hosts free from having to generate them.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SignalInput {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<Uuid>,
    pub content: String,
    #[serde(default)]
    pub source: SignalSource,
    #[serde(default = "empty_metadata")]
    pub metadata: Value,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub received_at: Option<DateTime<Utc>>,
}

impl SignalInput {
    pub fn new(content: impl Into<String>) -> Self {
        Self {
            id: None,
            content: content.into(),
            source: SignalSource::Api,
            metadata: empty_metadata(),
            received_at: None,
        }
    }

    pub fn with_source(mut self, source: SignalSource) -> Self {
        self.source = source;
        self
    }

    pub fn with_metadata(mut self, metadata: Value) -> Self {
        self.metadata = metadata;
        self
    }

    pub fn with_id(mut self, id: Uuid) -> Self {
        self.id = Some(id);
        self
    }

    pub fn with_received_at(mut self, received_at: DateTime<Utc>) -> Self {
        self.received_at = Some(received_at);
        self
    }
}

/// A single unit of product feedback, error, or behaviour.
///
/// The structure mirrors the Python contract so the two engines can be
/// compared with golden fixtures during the migration.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Signal {
    pub id: Uuid,
    pub scope: ScopeId,
    #[serde(default)]
    pub source: SignalSource,
    pub content: String,
    #[serde(default = "empty_metadata")]
    pub metadata: Value,
    #[serde(default)]
    pub language: Language,
    #[serde(default)]
    pub sentiment: Sentiment,
    #[serde(default)]
    pub summary: Option<String>,
    #[serde(default)]
    pub category: Option<String>,
    #[serde(default)]
    pub intent: Option<String>,
    #[serde(default = "default_true")]
    pub valid: bool,
    #[serde(default)]
    pub validation_errors: Vec<String>,
    #[serde(default)]
    pub embedding: Vec<f32>,
    #[serde(default)]
    pub enrichment: Option<Enrichment>,
    #[serde(default = "now")]
    pub received_at: DateTime<Utc>,

    #[serde(default)]
    pub normalized_content: Option<String>,
    #[serde(default)]
    pub signal_type: SignalType,
    #[serde(default)]
    pub failure_mode: Option<String>,
    #[serde(default)]
    pub severity: Severity,
    #[serde(default)]
    pub quality_score: f32,
    #[serde(default)]
    pub semantic_confidence: f32,
    #[serde(default)]
    pub keywords: Vec<String>,
    #[serde(default)]
    pub entities: Vec<String>,
    #[serde(default)]
    pub technical: TechnicalInfo,
    #[serde(default)]
    pub user_impact: Option<UserImpact>,
    #[serde(default)]
    pub business_impact: Option<BusinessImpact>,
    #[serde(default = "default_enrichment_source")]
    pub enrichment_source: String,
    #[serde(default)]
    pub enrichment_version: Option<String>,
    #[serde(default = "now")]
    pub created_at: DateTime<Utc>,
}

impl Signal {
    pub fn from_input(
        scope: &ScopeId,
        input: SignalInput,
        now: DateTime<Utc>,
        generated_id: Uuid,
    ) -> Self {
        let received_at = input.received_at.unwrap_or(now);

        Self {
            id: input.id.unwrap_or(generated_id),
            scope: scope.clone(),
            source: input.source,
            content: input.content,
            metadata: input.metadata,
            language: Language::Unknown,
            sentiment: Sentiment::Unknown,
            summary: None,
            category: None,
            intent: None,
            valid: true,
            validation_errors: Vec::new(),
            embedding: Vec::new(),
            enrichment: None,
            received_at,
            normalized_content: None,
            signal_type: SignalType::Unknown,
            failure_mode: None,
            severity: Severity::Low,
            quality_score: 0.0,
            semantic_confidence: 0.0,
            keywords: Vec::new(),
            entities: Vec::new(),
            technical: TechnicalInfo::default(),
            user_impact: None,
            business_impact: None,
            enrichment_source: "none".to_string(),
            enrichment_version: None,
            created_at: now,
        }
    }

    /// Applies the coarse enrichment produced by the rules stage.
    pub fn apply_coarse_enrichment(&mut self, enrichment: Enrichment) {
        self.language = enrichment.language;
        self.sentiment = enrichment.sentiment;
        self.summary = enrichment.summary.clone();
        self.category = enrichment.category.clone();
        self.intent = enrichment.intent.clone();
        self.enrichment = Some(enrichment);
    }

    /// Applies the detailed (v2) understanding layer.
    pub fn apply_detailed_enrichment(&mut self, detailed: DetailedEnrichment) {
        self.normalized_content = Some(detailed.normalized_content);
        self.signal_type = detailed.signal_type;
        self.category = detailed.category;
        self.intent = detailed.intent;
        self.sentiment = detailed.sentiment;
        self.severity = detailed.severity;
        self.failure_mode = Some(detailed.failure_mode);
        self.technical = detailed.technical;
        self.keywords = detailed.keywords;
        self.entities = detailed.entities;
        self.quality_score = detailed.quality_score;
        self.semantic_confidence = detailed.semantic_confidence;
        self.user_impact = Some(detailed.user_impact);
        self.business_impact = Some(detailed.business_impact);
        self.enrichment_source = detailed.enrichment_source;
        self.enrichment_version = Some(detailed.enrichment_version);
    }
}
