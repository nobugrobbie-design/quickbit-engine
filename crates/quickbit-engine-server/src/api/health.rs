//! Health, identity and the demo redirect.

use actix_web::{web, HttpRequest, HttpResponse};
use chrono::Utc;
use serde::Serialize;
use serde_json::json;

use super::authenticate;
use crate::config::WidgetSettings;
use crate::error::ApiError;
use crate::state::AppState;

pub async fn index() -> HttpResponse {
    HttpResponse::Found()
        .append_header(("Location", "/demo"))
        .finish()
}

pub async fn health(state: web::Data<AppState>) -> HttpResponse {
    HttpResponse::Ok().json(json!({
        "status": "ok",
        "version": env!("CARGO_PKG_VERSION"),
        "store": state.store_label(),
        "llm": state.llm.is_some(),
        "uptime_seconds": (Utc::now() - state.started_at).num_seconds().max(0),
    }))
}

pub async fn me(req: HttpRequest, state: web::Data<AppState>) -> Result<HttpResponse, ApiError> {
    let tenant = authenticate(&req, &state).await?;

    Ok(HttpResponse::Ok().json(TenantView {
        scope: &tenant.scope,
        name: &tenant.name,
        widget: &tenant.widget,
    }))
}

#[derive(Debug, Serialize)]
struct TenantView<'a> {
    scope: &'a str,
    name: &'a str,
    widget: &'a WidgetSettings,
}
