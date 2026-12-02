//! Browser event filtering and conversion into engine signals.

use serde::Deserialize;
use serde_json::{json, Value};

use crate::state::WidgetGuard;

#[derive(Debug, Clone, Deserialize)]
pub struct WidgetEvent {
    #[serde(rename = "type")]
    pub event_type: String,
    #[serde(default)]
    pub data: Value,
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub timestamp: Option<i64>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct WidgetEventsRequest {
    #[serde(default)]
    pub events: Vec<WidgetEvent>,
    #[serde(default)]
    pub session_id: Option<String>,
    #[serde(default)]
    pub anonymous_id: Option<String>,
    #[serde(default)]
    pub url: Option<String>,
}

#[derive(Debug, Clone)]
pub struct PreparedEvent {
    pub event_type: String,
    pub content: String,
    pub metadata: Value,
}

#[derive(Debug, Default)]
pub struct PreparedEvents {
    pub accepted: Vec<PreparedEvent>,
    pub rejected: usize,
}

/// Converts raw browser events into signals. High-value events are accepted;
/// telemetry noise is rejected before it reaches the engine.
pub fn prepare_events(guard: &WidgetGuard, request: &WidgetEventsRequest) -> PreparedEvents {
    let mut prepared = PreparedEvents::default();

    for event in &request.events {
        let event_type = event.event_type.to_lowercase();
        let url = event
            .url
            .as_deref()
            .or(request.url.as_deref())
            .unwrap_or("");

        let metadata = json!({
            "event_type": event_type,
            "url": url,
            "session_id": request.session_id,
            "anonymous_id": request.anonymous_id,
            "widget_event": event.data,
            "client_timestamp": event.timestamp,
        });

        let content = match event_type.as_str() {
            "error" => {
                let message = string_field(&event.data, "message").unwrap_or("Unknown error");
                let filename = string_field(&event.data, "filename").unwrap_or("");
                let line = number_field(&event.data, "lineno").unwrap_or(0);
                let signature = format!("{message}|{filename}|{line}");

                if !guard.allow_error(&signature) {
                    prepared.rejected += 1;
                    continue;
                }

                if filename.is_empty() {
                    format!("Page error: {message}")
                } else {
                    format!("Page error: {message} at {filename}:{line}")
                }
            }
            "fetch_error" | "network_error" => {
                let message = string_field(&event.data, "message").unwrap_or("Request failed");
                format!("Network failure: {message} at {url}")
            }
            "rage_click" => {
                let selector = string_field(&event.data, "selector").unwrap_or("");
                if selector.is_empty() {
                    format!("Frustrated clicks on {url}")
                } else {
                    format!("Rage click on {selector} at {url}")
                }
            }
            "unresponsive_click" => {
                let selector = string_field(&event.data, "selector").unwrap_or("");
                if selector.is_empty() {
                    format!("Unresponsive page at {url}")
                } else {
                    format!("Unresponsive click on {selector} at {url}")
                }
            }
            "mouse_shake" => format!("Mouse shake at {url}"),
            "text_feedback" => string_field(&event.data, "message")
                .or_else(|| string_field(&event.data, "text"))
                .filter(|message| !message.trim().is_empty())
                .unwrap_or("Text feedback provided")
                .to_string(),
            "idle" => format!("Inactive session on {url}"),
            _ => {
                prepared.rejected += 1;
                continue;
            }
        };

        prepared.accepted.push(PreparedEvent {
            event_type,
            content,
            metadata,
        });
    }

    prepared
}

fn string_field<'a>(value: &'a Value, key: &str) -> Option<&'a str> {
    value.get(key).and_then(Value::as_str).map(str::trim)
}

fn number_field(value: &Value, key: &str) -> Option<i64> {
    value.get(key).and_then(Value::as_i64)
}
