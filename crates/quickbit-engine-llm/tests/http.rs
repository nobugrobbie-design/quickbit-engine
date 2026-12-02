//! HTTP-level tests for the OpenAI-compatible adapter using a local mock.

use quickbit_engine::ports::LlmProvider;
use quickbit_engine_llm::OpenAiCompatibleLlm;
use serde_json::json;
use wiremock::matchers::{body_partial_json, header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

fn llm(server: &MockServer) -> OpenAiCompatibleLlm {
    OpenAiCompatibleLlm::new(format!("{}/v1", server.uri()), "test-key", "test-model")
}

#[tokio::test]
async fn sends_openai_compatible_request_and_returns_text() {
    let server = MockServer::start().await;

    Mock::given(method("POST"))
        .and(path("/v1/chat/completions"))
        .and(header("authorization", "Bearer test-key"))
        .and(body_partial_json(json!({ "model": "test-model" })))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "choices": [{ "message": { "content": "olá" } }]
        })))
        .expect(1)
        .mount(&server)
        .await;

    let text = llm(&server)
        .complete_text("system prompt", "hello")
        .await
        .expect("completion");

    assert_eq!(text, "olá");
}

#[tokio::test]
async fn complete_json_parses_fenced_model_output() {
    let server = MockServer::start().await;

    Mock::given(method("POST"))
        .and(path("/v1/chat/completions"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "choices": [{ "message": { "content": "```json\n{\"reply\":\"ok\"}\n```" } }]
        })))
        .expect(1)
        .mount(&server)
        .await;

    let value = llm(&server)
        .complete_json("system prompt", "hello")
        .await
        .expect("completion");

    assert_eq!(value, Some(json!({ "reply": "ok" })));
}

#[tokio::test]
async fn reports_upstream_errors_with_status_and_body() {
    let server = MockServer::start().await;

    Mock::given(method("POST"))
        .and(path("/v1/chat/completions"))
        .respond_with(ResponseTemplate::new(503).set_body_string("upstream unavailable"))
        .expect(1)
        .mount(&server)
        .await;

    let error = llm(&server)
        .complete_text("system prompt", "hello")
        .await
        .expect_err("upstream error");

    let message = error.to_string();
    assert!(message.contains("503"), "unexpected error: {message}");
    assert!(
        message.contains("upstream unavailable"),
        "unexpected error: {message}"
    );
}

#[tokio::test]
async fn reports_empty_choices_as_missing_content() {
    let server = MockServer::start().await;

    Mock::given(method("POST"))
        .and(path("/v1/chat/completions"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "choices": [] })))
        .expect(1)
        .mount(&server)
        .await;

    let error = llm(&server)
        .complete_text("system prompt", "hello")
        .await
        .expect_err("missing content");

    assert!(error.to_string().contains("no content"));
}
