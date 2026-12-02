//! Tenant identity and credentials.

use serde::{Deserialize, Serialize};

use super::widget::WidgetSettings;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Tenant {
    pub scope: String,
    pub name: String,
    pub api_key: String,
    pub widget_key: String,
    #[serde(default)]
    pub allowed_origins: Vec<String>,
    #[serde(default)]
    pub widget: WidgetSettings,
}
