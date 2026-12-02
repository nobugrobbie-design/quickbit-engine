//! Optional OpenAI-compatible LLM adapter.
//!
//! The engine is fully functional without this crate. When configured, the
//! adapter is used only for narration and widget chat: scores, rankings, and
//! evidence are always produced by the deterministic pipeline.

use std::time::Duration;

use async_trait::async_trait;
use quickbit_engine::error::ProviderError;
use quickbit_engine::ports::LlmProvider;
use serde::Deserialize;
use serde_json::{json, Value};

/// Client for any OpenAI-compatible `/chat/completions` endpoint
/// (OpenAI, Groq, OpenRouter, vLLM, Ollama, LM Studio, ...).
#[derive(Debug, Clone)]
pub struct OpenAiCompatibleLlm {
    client: reqwest::Client,
    base_url: String,
    api_key: String,
    model: String,
}

impl OpenAiCompatibleLlm {
    pub fn new(
        base_url: impl Into<String>,
        api_key: impl Into<String>,
        model: impl Into<String>,
    ) -> Self {
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(30))
            .build()
            .unwrap_or_default();

        Self {
            client,
            base_url: base_url.into().trim_end_matches('/').to_string(),
            api_key: api_key.into(),
            model: model.into(),
        }
    }

    pub fn model(&self) -> &str {
        &self.model
    }

    /// Returns raw assistant text.
    pub async fn complete_text(&self, system: &str, prompt: &str) -> Result<String, ProviderError> {
        let url = format!("{}/chat/completions", self.base_url);

        let response = self
            .client
            .post(&url)
            .bearer_auth(&self.api_key)
            .json(&json!({
                "model": self.model,
                "temperature": 0.2,
                "messages": [
                    {"role": "system", "content": system},
                    {"role": "user", "content": prompt},
                ],
            }))
            .send()
            .await
            .map_err(|error| ProviderError::new(format!("llm request failed: {error}")))?;

        let status = response.status();
        let body = response
            .text()
            .await
            .map_err(|error| ProviderError::new(format!("llm response failed: {error}")))?;

        if !status.is_success() {
            let snippet: String = body.chars().take(500).collect();
            return Err(ProviderError::new(format!(
                "llm returned {status}: {snippet}"
            )));
        }

        let parsed: ChatResponse = serde_json::from_str(&body)
            .map_err(|error| ProviderError::new(format!("invalid llm response: {error}")))?;

        parsed
            .choices
            .into_iter()
            .next()
            .and_then(|choice| choice.message.content)
            .ok_or_else(|| ProviderError::new("llm returned no content"))
    }
}

#[async_trait]
impl LlmProvider for OpenAiCompatibleLlm {
    async fn complete_json(
        &self,
        system: &str,
        prompt: &str,
    ) -> Result<Option<Value>, ProviderError> {
        let content = self.complete_text(system, prompt).await?;
        Ok(parse_json(&content))
    }
}

#[derive(Debug, Deserialize)]
struct ChatResponse {
    #[serde(default)]
    choices: Vec<Choice>,
}

#[derive(Debug, Deserialize)]
struct Choice {
    message: Message,
}

#[derive(Debug, Deserialize)]
struct Message {
    #[serde(default)]
    content: Option<String>,
}

/// Extracts a JSON object from model output, tolerating code fences and prose.
pub fn parse_json(content: &str) -> Option<Value> {
    let trimmed = content.trim();

    if let Ok(value) = serde_json::from_str(trimmed) {
        return Some(value);
    }

    let without_fence = trimmed
        .strip_prefix("```json")
        .or_else(|| trimmed.strip_prefix("```"))
        .and_then(|rest| rest.strip_suffix("```"))
        .map(str::trim)
        .unwrap_or(trimmed);

    if let Ok(value) = serde_json::from_str(without_fence) {
        return Some(value);
    }

    let start = without_fence.find('{')?;
    let end = without_fence.rfind('}')?;
    if end <= start {
        return None;
    }

    serde_json::from_str(&without_fence[start..=end]).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_plain_json() {
        assert_eq!(
            parse_json(r#"{"reply":"hello"}"#),
            Some(json!({"reply": "hello"}))
        );
    }

    #[test]
    fn parses_fenced_json() {
        assert_eq!(
            parse_json("```json\n{\"reply\":\"hello\"}\n```"),
            Some(json!({"reply": "hello"}))
        );
    }

    #[test]
    fn parses_json_inside_prose() {
        assert_eq!(
            parse_json("Sure! {\"reply\":\"hello\"} Hope that helps."),
            Some(json!({"reply": "hello"}))
        );
    }

    #[test]
    fn rejects_non_json() {
        assert_eq!(parse_json("not json"), None);
    }
}
