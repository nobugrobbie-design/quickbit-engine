//! Standalone QuickBit server.
//!
//! The HTTP layer is intentionally thin: it authenticates tenants, translates
//! requests into engine calls, and serves the widget. All intelligence lives in
//! `quickbit-engine`, which has no HTTP or database dependency.

pub mod api;
pub mod assets;
pub mod config;
pub mod error;
mod live_api;
pub mod state;
pub mod widget;

use actix_web::web;

pub use api::*;
pub use config::{Tenant, TenantRegistry, WidgetSettings};
pub use live_api::LiveApiResolver;
pub use state::{build_engine, AppState, WidgetGuard};

/// Registers every route. Used by `main` and by integration tests.
pub fn app_config(cfg: &mut web::ServiceConfig) {
    cfg.app_data(web::JsonConfig::default().limit(256 * 1024))
        .route("/", web::get().to(api::index))
        .route("/health", web::get().to(api::health))
        .route("/demo", web::get().to(api::demo))
        .route("/widget.js", web::get().to(api::widget_js))
        .route("/widget.css", web::get().to(api::widget_css))
        .service(
            web::scope("/v1")
                .route("/me", web::get().to(api::me))
                .route("/signals", web::post().to(api::ingest_signal))
                .route("/signals", web::get().to(api::list_signals))
                .route("/signals/{id}", web::get().to(api::get_signal))
                .route("/intelligence", web::get().to(api::intelligence))
                .route("/snapshot", web::get().to(api::snapshot))
                .route("/refresh", web::post().to(api::refresh))
                .route(
                    "/decisions/{id}/outcome",
                    web::post().to(api::record_outcome),
                )
                .route("/outcomes", web::get().to(api::outcomes))
                .route("/widget/verify", web::post().to(api::widget_verify))
                .route("/widget/events", web::post().to(api::widget_events))
                .route("/widget/chat", web::post().to(api::widget_chat)),
        );
}
