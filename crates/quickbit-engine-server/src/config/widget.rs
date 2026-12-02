//! Per-tenant widget appearance and copy.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct WidgetSettings {
    pub enabled: bool,
    pub theme: WidgetTheme,
    pub texts: WidgetTexts,
}

impl Default for WidgetSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            theme: WidgetTheme::default(),
            texts: WidgetTexts::default(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct WidgetTheme {
    pub accent: String,
    pub position: String,
    pub show_launcher: bool,
}

impl Default for WidgetTheme {
    fn default() -> Self {
        Self {
            accent: "#6d5efc".to_string(),
            position: "right".to_string(),
            show_launcher: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct WidgetTexts {
    pub title: String,
    pub subtitle: String,
    pub placeholder: String,
    pub send: String,
    pub thanks: String,
    pub error_prompt: String,
    pub chat_thanks: String,
    pub launcher: String,
}

impl Default for WidgetTexts {
    fn default() -> Self {
        Self {
            title: "QuickBit".to_string(),
            subtitle: "Tell us what went wrong".to_string(),
            placeholder: "Describe what happened...".to_string(),
            send: "Send feedback".to_string(),
            thanks: "Thanks — we received your feedback.".to_string(),
            error_prompt: "Something went wrong. Want to tell us more?".to_string(),
            chat_thanks: "Thanks — I recorded your message. A teammate can follow up.".to_string(),
            launcher: "Feedback".to_string(),
        }
    }
}
