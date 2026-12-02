use serde_json::json;

use super::action::action_for;
use super::chat::extract_reply;
use super::events::{prepare_events, WidgetEvent, WidgetEventsRequest};
use crate::config::{Tenant, WidgetSettings};
use crate::state::WidgetGuard;

fn tenant() -> Tenant {
    Tenant {
        scope: "test".to_string(),
        name: "Test".to_string(),
        api_key: "key-12345678".to_string(),
        widget_key: "widget-key-123456".to_string(),
        allowed_origins: vec!["*".to_string()],
        widget: WidgetSettings::default(),
    }
}

#[test]
fn converts_errors_and_deduplicates() {
    let guard = WidgetGuard::default();
    let request = WidgetEventsRequest {
        events: vec![WidgetEvent {
            event_type: "error".to_string(),
            data: json!({"message": "boom", "filename": "app.js", "lineno": 10}),
            url: Some("https://example.com".to_string()),
            timestamp: None,
        }],
        session_id: Some("s".to_string()),
        anonymous_id: Some("a".to_string()),
        url: None,
    };

    for _ in 0..10 {
        let prepared = prepare_events(&guard, &request);
        assert_eq!(prepared.accepted.len(), 1);
        assert!(prepared.accepted[0].content.contains("Page error: boom"));
    }

    let prepared = prepare_events(&guard, &request);
    assert!(prepared.accepted.is_empty());
    assert_eq!(prepared.rejected, 1);
}

#[test]
fn ignores_telemetry_noise() {
    let guard = WidgetGuard::default();
    let request = WidgetEventsRequest {
        events: vec![
            WidgetEvent {
                event_type: "scroll".to_string(),
                data: json!({}),
                url: None,
                timestamp: None,
            },
            WidgetEvent {
                event_type: "mousemove".to_string(),
                data: json!({}),
                url: None,
                timestamp: None,
            },
        ],
        session_id: None,
        anonymous_id: None,
        url: None,
    };

    let prepared = prepare_events(&guard, &request);
    assert!(prepared.accepted.is_empty());
    assert_eq!(prepared.rejected, 2);
}

#[test]
fn converts_text_feedback() {
    let guard = WidgetGuard::default();
    let request = WidgetEventsRequest {
        events: vec![WidgetEvent {
            event_type: "text_feedback".to_string(),
            data: json!({"message": "The invoice export is broken"}),
            url: None,
            timestamp: None,
        }],
        session_id: None,
        anonymous_id: None,
        url: Some("https://example.com".to_string()),
    };

    let prepared = prepare_events(&guard, &request);
    assert_eq!(prepared.accepted.len(), 1);
    assert_eq!(prepared.accepted[0].content, "The invoice export is broken");

    let action = action_for(&tenant(), &prepared.accepted);
    assert!(action.show_iris);
    assert_eq!(action.mode, "toast");
}

#[test]
fn extracts_reply() {
    assert_eq!(
        extract_reply(&json!({"reply": "hello"})),
        Some("hello".to_string())
    );
    assert_eq!(extract_reply(&json!({"reply": "  "})), None);
    assert_eq!(extract_reply(&json!({})), None);
}
