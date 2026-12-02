use serde::{Deserialize, Serialize};

/// Where a signal came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SignalSource {
    Widget,
    #[default]
    Api,
    Support,
    Slack,
    Discord,
    Github,
    Analytics,
    ErrorTracking,
    SessionReplay,
    Interview,
}

impl SignalSource {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Widget => "widget",
            Self::Api => "api",
            Self::Support => "support",
            Self::Slack => "slack",
            Self::Discord => "discord",
            Self::Github => "github",
            Self::Analytics => "analytics",
            Self::ErrorTracking => "error_tracking",
            Self::SessionReplay => "session_replay",
            Self::Interview => "interview",
        }
    }
}

/// Languages supported by the core contract.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Language {
    #[default]
    Unknown,
    En,
    Pt,
    Es,
    Fr,
}

impl Language {
    pub fn from_code(code: &str) -> Self {
        let code = code
            .trim()
            .to_lowercase()
            .split(['-', '_'])
            .next()
            .unwrap_or_default()
            .to_string();

        match code.as_str() {
            "en" => Self::En,
            "pt" => Self::Pt,
            "es" => Self::Es,
            "fr" => Self::Fr,
            _ => Self::Unknown,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Unknown => "unknown",
            Self::En => "en",
            Self::Pt => "pt",
            Self::Es => "es",
            Self::Fr => "fr",
        }
    }
}

/// Sentiment attached to a signal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Sentiment {
    Positive,
    Negative,
    #[default]
    Neutral,
    Mixed,
    Unknown,
}

impl Sentiment {
    pub fn from_code(code: &str) -> Self {
        match code.trim().to_lowercase().as_str() {
            "positive" => Self::Positive,
            "negative" => Self::Negative,
            "neutral" => Self::Neutral,
            "mixed" => Self::Mixed,
            _ => Self::Unknown,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Positive => "positive",
            Self::Negative => "negative",
            Self::Neutral => "neutral",
            Self::Mixed => "mixed",
            Self::Unknown => "unknown",
        }
    }
}

/// Severity of the user impact described by a signal.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum Severity {
    #[default]
    Low,
    Medium,
    High,
    Critical,
}

impl Severity {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
            Self::Critical => "critical",
        }
    }
}

/// Classified nature of the signal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SignalType {
    UserFeedback,
    TechnicalError,
    BehavioralEvent,
    SystemEvent,
    PerformanceEvent,
    Request,
    Praise,
    Complaint,
    #[default]
    Unknown,
}

impl SignalType {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::UserFeedback => "user_feedback",
            Self::TechnicalError => "technical_error",
            Self::BehavioralEvent => "behavioral_event",
            Self::SystemEvent => "system_event",
            Self::PerformanceEvent => "performance_event",
            Self::Request => "request",
            Self::Praise => "praise",
            Self::Complaint => "complaint",
            Self::Unknown => "unknown",
        }
    }
}

/// Quality bucket used by downstream scoring.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Quality {
    Spam,
    #[default]
    Low,
    Actionable,
    High,
}

impl Quality {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Spam => "spam",
            Self::Low => "low",
            Self::Actionable => "actionable",
            Self::High => "high",
        }
    }

    /// Numeric value used by downstream averages.
    pub fn value(self) -> f32 {
        match self {
            Self::Spam => 0.0,
            Self::Low => 0.25,
            Self::Actionable => 0.6,
            Self::High => 1.0,
        }
    }
}
