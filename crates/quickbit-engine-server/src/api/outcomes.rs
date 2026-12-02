//! Decision outcomes and durable history.

use actix_web::{web, HttpRequest, HttpResponse};
use quickbit_engine::domain::ScopeId;
use serde::Deserialize;
use serde_json::json;
use uuid::Uuid;

use super::authenticate;
use crate::error::ApiError;
use crate::state::AppState;

pub async fn record_outcome(
    req: HttpRequest,
    state: web::Data<AppState>,
    path: web::Path<Uuid>,
    body: web::Json<OutcomeRequest>,
) -> Result<HttpResponse, ApiError> {
    let tenant = authenticate(&req, &state).await?;
    let scope = ScopeId::new(tenant.scope.clone());
    let decision_id = path.into_inner();

    let current = state.engine.intelligence(&scope).await?;
    let decision = current
        .decisions
        .iter()
        .find(|decision| decision.id == decision_id)
        .ok_or_else(|| ApiError::not_found("decision not found"))?;

    let problem_key = decision.recommendation.insight.case.cluster.title.clone();
    let action = decision.recommendation.action.clone();
    let outcome = body.outcome.clone().unwrap_or_default();

    let memory = state
        .engine
        .record_outcome(&scope, decision_id, body.solved, outcome.clone())
        .await?;

    if let Some(pg) = &state.pg {
        pg.record_outcome(
            &scope,
            decision_id,
            &problem_key,
            &action,
            body.solved,
            if outcome.is_empty() {
                None
            } else {
                Some(outcome.as_str())
            },
        )
        .await?;
    }

    Ok(HttpResponse::Ok().json(json!({ "memory": memory })))
}

pub async fn outcomes(
    req: HttpRequest,
    state: web::Data<AppState>,
    query: web::Query<OutcomesQuery>,
) -> Result<HttpResponse, ApiError> {
    let tenant = authenticate(&req, &state).await?;
    let scope = ScopeId::new(tenant.scope.clone());
    let limit = query.limit.unwrap_or(50).clamp(1, 500);

    let outcomes = if let Some(pg) = &state.pg {
        pg.outcomes(&scope, limit).await?
    } else {
        Vec::new()
    };

    Ok(HttpResponse::Ok().json(json!({ "outcomes": outcomes })))
}

#[derive(Debug, Deserialize)]
pub struct OutcomesQuery {
    pub limit: Option<i64>,
}

#[derive(Debug, Deserialize)]
pub struct OutcomeRequest {
    pub solved: bool,
    #[serde(default)]
    pub outcome: Option<String>,
}
