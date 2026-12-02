//! Intelligence, snapshot and refresh reads.

use actix_web::{web, HttpRequest, HttpResponse};
use quickbit_engine::domain::ScopeId;
use serde_json::json;

use super::authenticate;
use crate::error::ApiError;
use crate::state::AppState;

pub async fn intelligence(
    req: HttpRequest,
    state: web::Data<AppState>,
) -> Result<HttpResponse, ApiError> {
    let tenant = authenticate(&req, &state).await?;
    let scope = ScopeId::new(tenant.scope.clone());

    Ok(HttpResponse::Ok().json(state.engine.intelligence(&scope).await?))
}

pub async fn snapshot(
    req: HttpRequest,
    state: web::Data<AppState>,
) -> Result<HttpResponse, ApiError> {
    let tenant = authenticate(&req, &state).await?;
    let scope = ScopeId::new(tenant.scope.clone());

    Ok(HttpResponse::Ok().json(json!({
        "snapshot": state.engine.snapshot(&scope).await?,
    })))
}

pub async fn refresh(
    req: HttpRequest,
    state: web::Data<AppState>,
) -> Result<HttpResponse, ApiError> {
    let tenant = authenticate(&req, &state).await?;
    let scope = ScopeId::new(tenant.scope.clone());

    let state = state.engine.refresh(&scope).await?;

    Ok(HttpResponse::Ok().json(json!({ "snapshot": state.snapshot })))
}
