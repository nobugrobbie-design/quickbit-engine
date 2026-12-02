//! Human-readable titles for clusters, cases and events.

use serde_json::Value;

use super::util::non_empty;
use crate::domain::{Case, Signal};

const FAILURE_TITLES: &[(&str, &str)] = &[
    ("javascript_runtime_error", "Browser runtime error"),
    ("undefined_reference", "Reference error"),
    ("http_5xx", "Server error"),
    ("http_4xx", "Request error"),
    ("timeout", "Request timeout"),
    ("database_error", "Database error"),
    ("network_error", "Connectivity error"),
    ("performance_degradation", "Performance degradation"),
    ("usability_issue", "Usability issue"),
    ("functional_failure", "Functional failure"),
];

const INTENT_TITLES: &[(&str, &str)] = &[
    ("bug", "Reported bug"),
    ("performance", "Performance issue"),
    ("request", "Feature request"),
    ("usability", "Usability issue"),
    ("praise", "Positive feedback"),
];

const SIGNAL_TYPE_TITLES: &[(&str, &str)] = &[
    ("technical_error", "Technical error"),
    ("system_event", "System event"),
    ("performance_event", "Performance issue"),
    ("complaint", "Reported complaint"),
    ("user_feedback", "User feedback"),
    ("praise", "Positive feedback"),
    ("request", "Feature request"),
];

const USELESS_CATEGORIES: &[&str] = &[
    "other",
    "unknown",
    "unspecified",
    "misc",
    "miscellaneous",
    "n/a",
    "na",
    "none",
    "explore",
    "general",
    "undefined",
];

pub(super) fn build_title(
    category: Option<&str>,
    intent: Option<&str>,
    failure_modes: &[String],
    signal_types: &[String],
    reference: Option<&Signal>,
) -> String {
    let category = category
        .map(str::trim)
        .filter(|category| !category.is_empty())
        .filter(|category| !USELESS_CATEGORIES.contains(&category.to_lowercase().as_str()));
    let intent = intent.map(str::trim).unwrap_or("").to_lowercase();

    if let Some(reference) = reference {
        if let Some(error_type) = non_empty(reference.technical.error_type.as_deref()) {
            if let Some(component) = non_empty(reference.technical.component.as_deref()) {
                return format!("{error_type} in {component}");
            }
            return error_type.to_string();
        }
    }

    for (mode, label) in FAILURE_TITLES {
        if failure_modes.iter().any(|failure| failure == mode) {
            return match category {
                Some(category) => format!("{label} on {category}"),
                None => label.to_string(),
            };
        }
    }

    if let Some(category) = category {
        let category = capitalize(category);
        return match intent.as_str() {
            "bug" => format!("{category} issue"),
            "performance" => format!("{category} performance issue"),
            "request" => format!("{category} improvement request"),
            "usability" => format!("{category} usability issue"),
            "praise" => format!("{category} positive signal"),
            _ => category,
        };
    }

    if let Some((_, title)) = INTENT_TITLES
        .iter()
        .find(|(key, _)| *key == intent.as_str())
    {
        return (*title).to_string();
    }

    if let Some(reference) = reference {
        if let Some(event_type) = reference
            .metadata
            .get("event_type")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|event_type| !event_type.is_empty())
        {
            let title = event_title(event_type, reference);
            if !title.is_empty() {
                return title;
            }
        }

        let content = reference.content.trim();
        if content.chars().count() > 3 {
            return snippet(content, 64);
        }
    }

    for signal_type in signal_types {
        if let Some((_, title)) = SIGNAL_TYPE_TITLES
            .iter()
            .find(|(key, _)| key.eq_ignore_ascii_case(signal_type))
        {
            return (*title).to_string();
        }
    }

    "Untagged".to_string()
}

fn event_title(event_type: &str, reference: &Signal) -> String {
    match event_type.to_lowercase().as_str() {
        "idle" => "Inactive session".to_string(),
        "error" => {
            let content = reference.content.trim();
            if let Some(message) = content.strip_prefix("Page error:") {
                let message = message.trim();
                if !message.is_empty() {
                    let snippet = snippet(message, 60);
                    return if snippet.is_empty() {
                        "Page error".to_string()
                    } else {
                        snippet
                    };
                }
            }
            "Page error".to_string()
        }
        "rage_click" => "Frustrated clicks".to_string(),
        "unresponsive_click" => "Unresponsive page".to_string(),
        "mouse_shake" => "Frustration detected".to_string(),
        "page_view" => "Page navigation".to_string(),
        "text_feedback" => {
            let content = reference.content.trim();
            if !content.is_empty() && content != "Text feedback provided" {
                snippet(content, 64)
            } else {
                "User feedback".to_string()
            }
        }
        "fetch_error" | "network_error" => "Network failure".to_string(),
        other => {
            let normalized = other.replace('_', " ");
            let mut chars = normalized.trim().chars();
            match chars.next() {
                Some(first) => format!("{}{}", first.to_uppercase(), chars.as_str()),
                None => String::new(),
            }
        }
    }
}

pub(super) fn snippet(text: &str, limit: usize) -> String {
    let collapsed = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let trimmed = collapsed.trim();
    if trimmed.is_empty() {
        return String::new();
    }

    let lowered = trimmed.to_lowercase();
    let stripped = ["a ", "an ", "the ", "my ", "i ", "we ", "please "]
        .iter()
        .find_map(|prefix| {
            lowered
                .starts_with(prefix)
                .then(|| trimmed[prefix.len()..].to_string())
        })
        .unwrap_or_else(|| trimmed.to_string());

    let mut chars = stripped.chars();
    let capitalized = match chars.next() {
        Some(first) => format!("{}{}", first.to_uppercase(), chars.as_str()),
        None => String::new(),
    };

    if capitalized.chars().count() <= limit {
        capitalized
    } else {
        let mut output: String = capitalized.chars().take(limit).collect();
        output = output.trim_end().to_string();
        output.push('…');
        output
    }
}

pub(super) fn capitalize(value: &str) -> String {
    let mut chars = value.chars();
    match chars.next() {
        Some(first) => {
            let rest = chars.as_str().to_lowercase();
            format!("{}{rest}", first.to_uppercase())
        }
        None => String::new(),
    }
}

pub(super) fn case_title(case: &Case, multi_layer: bool) -> String {
    let category = case.category.as_deref().unwrap_or("").trim();
    if multi_layer {
        if category.is_empty() {
            "Multi-layer flow failure".to_string()
        } else {
            format!("{} flow failure", capitalize(category))
        }
    } else {
        case.title.clone()
    }
}
