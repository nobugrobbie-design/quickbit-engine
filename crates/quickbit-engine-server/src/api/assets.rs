//! Embedded static assets and the demo page.

use actix_web::{web, HttpResponse};
use serde::Deserialize;

use crate::assets;
use crate::state::AppState;

pub async fn widget_js() -> HttpResponse {
    HttpResponse::Ok()
        .content_type("application/javascript; charset=utf-8")
        .append_header(("Cache-Control", "public, max-age=300"))
        .body(assets::WIDGET_JS)
}

pub async fn widget_css() -> HttpResponse {
    HttpResponse::Ok()
        .content_type("text/css; charset=utf-8")
        .append_header(("Cache-Control", "public, max-age=300"))
        .body(assets::WIDGET_CSS)
}

pub async fn demo(state: web::Data<AppState>, query: web::Query<DemoQuery>) -> HttpResponse {
    let key = query
        .key
        .clone()
        .or_else(|| state.tenants.demo_key().map(str::to_string))
        .unwrap_or_default();

    let html = assets::DEMO_HTML.replace("__API_KEY__", &escape_html(&key));

    HttpResponse::Ok()
        .content_type("text/html; charset=utf-8")
        .body(html)
}

fn escape_html(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

#[derive(Debug, Deserialize)]
pub struct DemoQuery {
    pub key: Option<String>,
}
