//! Signal ingestion and reads.

use actix_web::{web, HttpRequest, HttpResponse};
use quickbit_engine::domain::{ScopeId, SignalInput};
use quickbit_engine::{Decision, Engine, Signal};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::authenticate;
use crate::error::ApiError;
use crate::state::AppState;

pub async fn ingest_signal(
    req: HttpRequest,
    state: web::Data<AppState>,
    body: web::Json<SignalInput>,
) -> Result<HttpResponse, ApiError> {
    let tenant = authenticate(&req, &state).await?;
    let scope = ScopeId::new(tenant.scope.clone());

    let outcome = state.engine.ingest(&scope, body.into_inner()).await?;
    let decision = decision_for_signal(&state.engine, &scope, outcome.signal.id).await;

    Ok(HttpResponse::Ok().json(IngestResponse {
        accepted: outcome.accepted,
        signal: outcome.signal,
        decision,
    }))
}

pub async fn list_signals(
    req: HttpRequest,
    state: web::Data<AppState>,
    query: web::Query<ListSignalsQuery>,
) -> Result<HttpResponse, ApiError> {
    let tenant = authenticate(&req, &state).await?;
    let scope = ScopeId::new(tenant.scope.clone());

    let limit = query.limit.unwrap_or(50).clamp(1, 500);
    let offset = query.offset.unwrap_or(0);
    let signals = state.engine.signals(&scope).await?;
    let total = signals.len();
    let page = signals.into_iter().skip(offset).take(limit).collect();

    Ok(HttpResponse::Ok().json(SignalList {
        total,
        signals: page,
    }))
}

pub async fn get_signal(
    req: HttpRequest,
    state: web::Data<AppState>,
    path: web::Path<Uuid>,
) -> Result<HttpResponse, ApiError> {
    let tenant = authenticate(&req, &state).await?;
    let scope = ScopeId::new(tenant.scope.clone());

    let signal = state
        .engine
        .signal(&scope, path.into_inner())
        .await?
        .ok_or_else(|| ApiError::not_found("signal not found"))?;

    Ok(HttpResponse::Ok().json(signal))
}

pub(super) async fn decision_for_signal(
    engine: &Engine,
    scope: &ScopeId,
    signal_id: Uuid,
) -> Option<Decision> {
    let state = engine.intelligence(scope).await.ok()?;

    state.decisions.into_iter().find(|decision| {
        decision
            .recommendation
            .insight
            .case
            .cluster
            .signals
            .iter()
            .any(|signal| signal.id == signal_id)
    })
}

#[derive(Debug, Deserialize)]
pub struct ListSignalsQuery {
    pub limit: Option<usize>,
    pub offset: Option<usize>,
}

#[derive(Debug, Serialize)]
struct IngestResponse {
    accepted: bool,
    signal: Signal,
    decision: Option<Decision>,
}

#[derive(Debug, Serialize)]
struct SignalList {
    total: usize,
    signals: Vec<Signal>,
}
