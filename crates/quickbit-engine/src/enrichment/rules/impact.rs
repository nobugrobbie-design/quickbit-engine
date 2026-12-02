//! User and business impact inferred from deterministic facts.

use super::lexicon::TRANSACTIONAL;
use super::matchers::contains_any;
use crate::domain::{BusinessImpact, Severity, SignalType, TechnicalInfo, UserImpact};

pub(super) fn user_impact(
    text: &str,
    signal_type: SignalType,
    intent: Option<&str>,
    category: Option<&str>,
    technical: &TechnicalInfo,
) -> UserImpact {
    if !technical.is_empty() {
        let calibration = technical.user_impact_confidence;
        let action = category.map(|value| value.to_string());

        if technical.has("http_5xx") || technical.has("database_error") {
            return UserImpact {
                impact_type: "transaction_failure".to_string(),
                action,
                operation: None,
                scope: "workflow".to_string(),
                level: "high".to_string(),
                confidence: Some(calibration.unwrap_or(0.91)),
            };
        }

        if technical.has("javascript_runtime_error") {
            return UserImpact {
                impact_type: "blocked_action".to_string(),
                action: technical.component.clone().or(action),
                operation: technical.operation.clone(),
                scope: "workflow".to_string(),
                level: "high".to_string(),
                confidence: Some(calibration.unwrap_or(0.72)),
            };
        }

        if technical.has("http_4xx") {
            return UserImpact {
                impact_type: "access_restricted".to_string(),
                action,
                operation: None,
                scope: "workflow".to_string(),
                level: "medium".to_string(),
                confidence: Some(calibration.unwrap_or(0.60)),
            };
        }

        if technical.has("network_error") || technical.has("timeout") {
            return UserImpact {
                impact_type: "degraded_experience".to_string(),
                action,
                operation: None,
                scope: "workflow".to_string(),
                level: "medium".to_string(),
                confidence: Some(calibration.unwrap_or(0.60)),
            };
        }
    }

    let action = category.map(|value| value.to_string());

    if contains_any(text, &["cannot", "can't", "unable", "blocked", "crash"]) {
        return UserImpact {
            impact_type: "blocked_action".to_string(),
            action,
            operation: None,
            scope: "workflow".to_string(),
            level: "high".to_string(),
            confidence: None,
        };
    }

    if signal_type == SignalType::PerformanceEvent {
        return UserImpact {
            impact_type: "degraded_experience".to_string(),
            action,
            operation: None,
            scope: "workflow".to_string(),
            level: "medium".to_string(),
            confidence: None,
        };
    }

    if intent == Some("usability") {
        return UserImpact {
            impact_type: "usability".to_string(),
            action,
            operation: None,
            scope: "interface".to_string(),
            level: "low".to_string(),
            confidence: None,
        };
    }

    UserImpact {
        impact_type: "unknown".to_string(),
        action,
        operation: None,
        scope: "product".to_string(),
        level: "low".to_string(),
        confidence: None,
    }
}

pub(super) fn business_impact(category: Option<&str>, severity: Severity) -> BusinessImpact {
    let transactional = category
        .map(|category| category.to_lowercase())
        .is_some_and(|category| TRANSACTIONAL.contains(&category.as_str()));

    if !transactional
        || !matches!(
            severity,
            Severity::Medium | Severity::High | Severity::Critical
        )
    {
        return BusinessImpact {
            impact_type: "unknown".to_string(),
            scope: "business".to_string(),
            level: "low".to_string(),
            confidence: 0.0,
            hypothesis: None,
            basis: None,
        };
    }

    let category = category.unwrap_or_default();

    if matches!(severity, Severity::High | Severity::Critical) {
        return BusinessImpact {
            impact_type: "revenue_blocking".to_string(),
            scope: "business".to_string(),
            level: "high".to_string(),
            confidence: 0.68,
            hypothesis: Some(true),
            basis: Some(format!(
                "{category} is a transactional flow reporting a {} failure",
                severity.as_str()
            )),
        };
    }

    BusinessImpact {
        impact_type: "revenue_blocking".to_string(),
        scope: "business".to_string(),
        level: "medium".to_string(),
        confidence: 0.50,
        hypothesis: Some(true),
        basis: Some(format!(
            "{category} is a transactional flow reporting a medium-severity problem"
        )),
    }
}
