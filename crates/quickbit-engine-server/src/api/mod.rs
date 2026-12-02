//! HTTP API handlers grouped by resource.
//!
//! Every handler authenticates the tenant, builds the opaque scope and calls
//! the engine. Business logic stays in `quickbit-engine`.

mod assets;
mod health;
mod intelligence;
mod outcomes;
mod signals;
mod widget;

pub use assets::{demo, widget_css, widget_js};
pub use health::{health, index, me};
pub use intelligence::{intelligence, refresh, snapshot};
pub use outcomes::{outcomes, record_outcome};
pub use signals::{get_signal, ingest_signal, list_signals};
pub use widget::{widget_chat, widget_events, widget_verify};

use actix_web::{http::header, HttpRequest};

use crate::config::{server_key, Tenant};
use crate::error::ApiError;
use crate::state::AppState;

/// Authenticates a request and returns the matching tenant.
pub(crate) async fn authenticate(req: &HttpRequest, state: &AppState) -> Result<Tenant, ApiError> {
    if let Some(tenant) = state.tenants.authenticate(req.headers()) {
        return Ok(tenant.clone());
    }
    let Some(live_api) = state.live_api.as_ref() else {
        return Err(ApiError::unauthorized());
    };
    let key = server_key(req.headers()).ok_or_else(ApiError::unauthorized)?;
    live_api.resolve_server_key(key).await
}

pub(crate) async fn authenticate_widget(
    req: &HttpRequest,
    state: &AppState,
) -> Result<Tenant, ApiError> {
    let origin = req
        .headers()
        .get(header::ORIGIN)
        .and_then(|value| value.to_str().ok())
        .ok_or_else(ApiError::forbidden)?;

    if let Some(tenant) = state.tenants.authenticate_widget(req.headers()) {
        if !state.tenants.origin_allowed(tenant, origin) {
            return Err(ApiError::forbidden());
        }
        return Ok(tenant.clone());
    }

    let Some(live_api) = state.live_api.as_ref() else {
        return Err(ApiError::unauthorized());
    };
    let key = req
        .headers()
        .get("x-widget-key")
        .and_then(|value| value.to_str().ok())
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .ok_or_else(ApiError::unauthorized)?;
    live_api.resolve_widget_key(key, origin).await
}
