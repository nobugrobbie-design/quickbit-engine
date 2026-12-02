//! Widget response action derived from accepted events.

use serde::Serialize;

use super::events::PreparedEvent;
use crate::config::Tenant;

#[derive(Debug, Clone, Serialize)]
pub struct WidgetAction {
    pub show_iris: bool,
    pub mode: String,
    pub expression: String,
    pub message: String,
    pub options: Vec<String>,
    pub duration_ms: u32,
}

impl Default for WidgetAction {
    fn default() -> Self {
        Self {
            show_iris: false,
            mode: "mascot".to_string(),
            expression: "neutral".to_string(),
            message: String::new(),
            options: Vec::new(),
            duration_ms: 0,
        }
    }
}

pub fn action_for(tenant: &Tenant, prepared: &[PreparedEvent]) -> WidgetAction {
    let has_error = prepared.iter().any(|event| {
        matches!(
            event.event_type.as_str(),
            "error"
                | "fetch_error"
                | "network_error"
                | "rage_click"
                | "unresponsive_click"
                | "mouse_shake"
        )
    });

    if has_error {
        return WidgetAction {
            show_iris: true,
            mode: "mascot".to_string(),
            expression: "concerned".to_string(),
            message: tenant.widget.texts.error_prompt.clone(),
            options: vec!["Tell us what happened".to_string(), "Not now".to_string()],
            duration_ms: 0,
        };
    }

    if prepared
        .iter()
        .any(|event| event.event_type == "text_feedback")
    {
        return WidgetAction {
            show_iris: true,
            mode: "toast".to_string(),
            expression: "happy".to_string(),
            message: tenant.widget.texts.thanks.clone(),
            options: Vec::new(),
            duration_ms: 4000,
        };
    }

    WidgetAction::default()
}
