//! Widget verification, event ingestion and chat.

use std::collections::HashSet;

use actix_web::{web, HttpRequest, HttpResponse};
use quickbit_engine::domain::{ScopeId, SignalInput, SignalSource};
use quickbit_engine::ports::LlmProvider;
use serde::Deserialize;
use serde_json::{json, Value};
use uuid::Uuid;

use super::authenticate_widget;
use super::signals::decision_for_signal;
use crate::error::ApiError;
use crate::state::AppState;
use crate::widget::{self, ChatMessage, WidgetEventsRequest};

pub async fn widget_verify(
    req: HttpRequest,
    state: web::Data<AppState>,
) -> Result<HttpResponse, ApiError> {
    let tenant = authenticate_widget(&req, &state).await?;

    Ok(HttpResponse::Ok().json(json!({
        "ok": true,
        "tenant": {
            "scope": tenant.scope,
            "name": tenant.name,
        },
        "widget": tenant.widget,
    })))
}

pub async fn widget_events(
    req: HttpRequest,
    state: web::Data<AppState>,
    body: web::Json<WidgetEventsRequest>,
) -> Result<HttpResponse, ApiError> {
    let tenant = authenticate_widget(&req, &state).await?;
    let scope = ScopeId::new(tenant.scope.clone());
    let prepared = widget::prepare_events(&state.widget, &body);

    let inputs: Vec<SignalInput> = prepared
        .accepted
        .iter()
        .map(|event| {
            SignalInput::new(event.content.clone())
                .with_source(SignalSource::Widget)
                .with_metadata(event.metadata.clone())
        })
        .collect();

    let outcomes = state.engine.ingest_many(&scope, inputs).await?;
    let signal_ids: HashSet<Uuid> = outcomes.iter().map(|outcome| outcome.signal.id).collect();
    let intelligence = state.engine.intelligence(&scope).await?;
    let decision = widget::decision_for_signals(&intelligence, &signal_ids);
    let action = widget::action_for(&tenant, &prepared.accepted);

    let accepted: Vec<Value> = prepared
        .accepted
        .iter()
        .zip(outcomes.iter())
        .map(|(event, outcome)| {
            json!({
                "type": event.event_type,
                "signal_id": outcome.signal.id,
                "accepted": outcome.accepted,
            })
        })
        .collect();

    Ok(HttpResponse::Ok().json(json!({
        "accepted": accepted,
        "rejected": prepared.rejected,
        "decision": decision,
        "widget": action,
    })))
}

pub async fn widget_chat(
    req: HttpRequest,
    state: web::Data<AppState>,
    body: web::Json<ChatRequest>,
) -> Result<HttpResponse, ApiError> {
    let tenant = authenticate_widget(&req, &state).await?;
    let message = body.message.trim().to_string();
    if message.is_empty() {
        return Err(ApiError::bad_request("message must not be empty"));
    }

    let scope = ScopeId::new(tenant.scope.clone());
    let metadata = json!({
        "event_type": "chat",
        "session_id": body.session_id,
        "anonymous_id": body.anonymous_id,
        "context": body.context,
    });

    let outcome = state
        .engine
        .ingest(
            &scope,
            SignalInput::new(message.clone())
                .with_source(SignalSource::Widget)
                .with_metadata(metadata),
        )
        .await?;

    let intelligence = state.engine.intelligence(&scope).await?;
    let decision = decision_for_signal(&state.engine, &scope, outcome.signal.id).await;

    let reply = if let Some(llm) = &state.llm {
        let (system, prompt) = widget::chat_prompt(&tenant, &message, &body.history, &intelligence);
        match llm.complete_json(&system, &prompt).await {
            Ok(value) => value.as_ref().and_then(widget::extract_reply),
            Err(error) => {
                tracing::warn!("llm chat failed: {error}");
                None
            }
        }
    } else {
        None
    };

    let reply = reply.unwrap_or_else(|| tenant.widget.texts.chat_thanks.clone());

    Ok(HttpResponse::Ok().json(json!({
        "reply": reply,
        "signal_id": outcome.signal.id,
        "decision": decision,
    })))
}

#[derive(Debug, Deserialize)]
pub struct ChatRequest {
    pub message: String,
    #[serde(default)]
    pub history: Vec<ChatMessage>,
    #[serde(default)]
    pub context: Value,
    #[serde(default)]
    pub session_id: Option<String>,
    #[serde(default)]
    pub anonymous_id: Option<String>,
}
