//! Chat prompt construction and reply extraction.

use quickbit_engine::IntelligenceState;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::config::Tenant;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatMessage {
    pub role: String,
    pub content: String,
}

pub fn chat_prompt(
    tenant: &Tenant,
    message: &str,
    history: &[ChatMessage],
    state: &IntelligenceState,
) -> (String, String) {
    let system = format!(
        "You are QuickBit, the embedded feedback assistant for {}. \
         Be concise, empathetic, and actionable. \
         Return strict JSON with exactly one key: {{\"reply\": \"...\"}}. \
         Never invent private data or promise work that was not agreed.",
        tenant.name
    );

    let mut prompt = String::new();
    prompt.push_str("Current top problems:\n");
    if state.decisions.is_empty() {
        prompt.push_str("- none yet\n");
    } else {
        for decision in state.decisions.iter().take(3) {
            prompt.push_str(&format!(
                "- [{}] {} (score {:.2}): {}\n",
                decision.priority,
                decision.recommendation.insight.case.title,
                decision.score,
                decision.recommendation.action,
            ));
        }
    }

    if !history.is_empty() {
        prompt.push_str("\nConversation so far:\n");
        for item in history.iter().rev().take(6).rev() {
            prompt.push_str(&format!("{}: {}\n", item.role, item.content));
        }
    }

    prompt.push_str(&format!("\nUser message: {message}"));

    (system, prompt)
}

pub fn extract_reply(value: &Value) -> Option<String> {
    value
        .get("reply")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|reply| !reply.is_empty())
        .map(str::to_string)
}
