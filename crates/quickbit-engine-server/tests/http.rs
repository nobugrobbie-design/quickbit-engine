use std::sync::Arc;
use std::time::Duration;

use actix_web::http::StatusCode;
use actix_web::{test, web, App, HttpRequest, HttpResponse, HttpServer};
use quickbit_engine_memory::MemoryStore;
use quickbit_engine_server::{
    app_config, build_engine, AppState, LiveApiResolver, Tenant, TenantRegistry, WidgetSettings,
};
use serde_json::{json, Value};
use tokio::task::JoinHandle;

const KEY: &str = "test-key-12345678";
const WIDGET_KEY: &str = "test-widget-key-123456";

fn state() -> AppState {
    let store = Arc::new(MemoryStore::new());
    let engine = Arc::new(build_engine(store, 0.35).expect("engine"));
    let tenants = Arc::new(
        TenantRegistry::from_tenants(vec![Tenant {
            scope: "test".to_string(),
            name: "Test".to_string(),
            api_key: KEY.to_string(),
            widget_key: WIDGET_KEY.to_string(),
            allowed_origins: vec!["*".to_string()],
            widget: WidgetSettings::default(),
        }])
        .expect("tenants"),
    );

    AppState::new(engine, tenants, None, None)
}

struct MockLiveApi {
    server_key: String,
    widget_key: String,
}

async fn resolve_server_key(request: HttpRequest, state: web::Data<MockLiveApi>) -> HttpResponse {
    let key = request
        .headers()
        .get("x-quickbit-server-key")
        .and_then(|value| value.to_str().ok());
    if key != Some(state.server_key.as_str()) {
        return HttpResponse::Unauthorized().finish();
    }

    HttpResponse::Ok().json(json!({
        "project": {
            "id": "c1bde94d-3e71-4e41-9b57-e1d4d7f87018",
            "name": "Live project",
            "workspace_id": "bd2fa278-83bb-491d-bcbd-f7e84ec612fc"
        },
        "allowed_origins": ["https://shop.example.test"]
    }))
}

async fn verify_widget_key(request: HttpRequest, state: web::Data<MockLiveApi>) -> HttpResponse {
    let key = request
        .headers()
        .get("x-widget-key")
        .and_then(|value| value.to_str().ok());
    if key != Some(state.widget_key.as_str()) {
        return HttpResponse::Unauthorized().finish();
    }
    if request
        .headers()
        .get("origin")
        .and_then(|value| value.to_str().ok())
        != Some("https://shop.example.test")
    {
        return HttpResponse::Forbidden().finish();
    }

    HttpResponse::Ok().json(json!({
        "valid": true,
        "project": {
            "id": "c1bde94d-3e71-4e41-9b57-e1d4d7f87018",
            "name": "Live project",
            "workspace_id": "bd2fa278-83bb-491d-bcbd-f7e84ec612fc"
        }
    }))
}

async fn start_mock_live_api(
    state: Arc<MockLiveApi>,
) -> (String, JoinHandle<()>, actix_web::dev::ServerHandle) {
    let server = HttpServer::new(move || {
        App::new()
            .app_data(web::Data::from(state.clone()))
            .route("/v1/server/resolve", web::post().to(resolve_server_key))
            .route("/v1/widget/verify", web::post().to(verify_widget_key))
    })
    .bind(("127.0.0.1", 0))
    .expect("bind mock Live API");
    let address = server.addrs()[0];
    let server = server.run();
    let handle = server.handle();
    let task = tokio::spawn(async move {
        server.await.expect("serve mock Live API");
    });
    (format!("http://{address}"), task, handle)
}

#[actix_web::test]
async fn rejects_requests_without_a_key() {
    let app = test::init_service(
        App::new()
            .app_data(web::Data::new(state()))
            .configure(app_config),
    )
    .await;

    let request = test::TestRequest::post()
        .uri("/v1/widget/verify")
        .insert_header(("Origin", "https://example.com"))
        .to_request();
    let response = test::call_service(&app, request).await;

    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
}

#[actix_web::test]
async fn verifies_the_widget_and_returns_texts() {
    let app = test::init_service(
        App::new()
            .app_data(web::Data::new(state()))
            .configure(app_config),
    )
    .await;

    let request = test::TestRequest::post()
        .uri("/v1/widget/verify")
        .insert_header(("X-Widget-Key", WIDGET_KEY))
        .insert_header(("Origin", "https://example.com"))
        .to_request();
    let response = test::call_service(&app, request).await;

    assert_eq!(response.status(), StatusCode::OK);

    let body: Value = test::read_body_json(response).await;
    assert_eq!(body["ok"], true);
    assert_eq!(body["tenant"]["scope"], "test");
    assert!(body["widget"]["texts"]["title"].is_string());
}

#[actix_web::test]
async fn resolves_live_project_keys_for_engine_routes() {
    let server_key = format!("qb_srv_{}", "a".repeat(64));
    let widget_key = format!("qb_pub_{}", "b".repeat(64));
    let mock_api = Arc::new(MockLiveApi {
        server_key: server_key.clone(),
        widget_key: widget_key.clone(),
    });
    let (api_url, api_task, api_handle) = start_mock_live_api(mock_api).await;
    let resolver = Arc::new(
        LiveApiResolver::new(&api_url, Duration::from_secs(60)).expect("create Live API resolver"),
    );
    let app = test::init_service(
        App::new()
            .app_data(web::Data::new(state().with_live_api(resolver)))
            .configure(app_config),
    )
    .await;

    let denied_widget_request = test::TestRequest::post()
        .uri("/v1/widget/verify")
        .insert_header(("X-Widget-Key", widget_key.as_str()))
        .insert_header(("Origin", "https://attacker.example.test"))
        .to_request();
    let denied_widget_response = test::call_service(&app, denied_widget_request).await;
    assert_eq!(denied_widget_response.status(), StatusCode::FORBIDDEN);

    let widget_request = test::TestRequest::post()
        .uri("/v1/widget/verify")
        .insert_header(("X-Widget-Key", widget_key.as_str()))
        .insert_header(("Origin", "https://shop.example.test"))
        .to_request();
    let widget_response = test::call_service(&app, widget_request).await;
    assert_eq!(widget_response.status(), StatusCode::OK);
    let widget: Value = test::read_body_json(widget_response).await;
    assert_eq!(
        widget["tenant"]["scope"],
        "c1bde94d-3e71-4e41-9b57-e1d4d7f87018"
    );

    let ingest_request = test::TestRequest::post()
        .uri("/v1/signals")
        .insert_header(("X-QuickBit-Server-Key", server_key.as_str()))
        .set_json(json!({"content": "Checkout stopped working"}))
        .to_request();
    let ingest_response = test::call_service(&app, ingest_request).await;
    assert_eq!(ingest_response.status(), StatusCode::OK);

    let list_request = test::TestRequest::get()
        .uri("/v1/signals")
        .insert_header(("X-QuickBit-Server-Key", server_key.as_str()))
        .to_request();
    let list_response = test::call_service(&app, list_request).await;
    assert_eq!(list_response.status(), StatusCode::OK);
    let signals: Value = test::read_body_json(list_response).await;
    assert_eq!(signals["total"], 1);

    api_handle.stop(true).await;
    api_task.await.expect("join mock Live API");
}

#[actix_web::test]
async fn ingests_a_signal_and_returns_a_decision() {
    let app = test::init_service(
        App::new()
            .app_data(web::Data::new(state()))
            .configure(app_config),
    )
    .await;

    let request = test::TestRequest::post()
        .uri("/v1/signals")
        .insert_header(("X-API-Key", KEY))
        .set_json(json!({
            "content": "The checkout page is broken and crashes every time"
        }))
        .to_request();
    let response = test::call_service(&app, request).await;

    assert_eq!(response.status(), StatusCode::OK);

    let body: Value = test::read_body_json(response).await;
    assert_eq!(body["accepted"], true);
    assert!(body["signal"]["id"].is_string());
    assert_eq!(body["decision"]["rank"], 1);
    assert!(!body["decision"]["recommendation"]["action"]
        .as_str()
        .unwrap_or_default()
        .is_empty());

    let request = test::TestRequest::get()
        .uri("/v1/intelligence")
        .insert_header(("Authorization", format!("Bearer {KEY}")))
        .to_request();
    let response = test::call_service(&app, request).await;
    assert_eq!(response.status(), StatusCode::OK);

    let body: Value = test::read_body_json(response).await;
    assert_eq!(body["decisions"].as_array().map(Vec::len), Some(1));
    assert_eq!(body["snapshot"]["total_signals"], 1);
}

#[actix_web::test]
async fn widget_events_become_signals_and_trigger_iris() {
    let app = test::init_service(
        App::new()
            .app_data(web::Data::new(state()))
            .configure(app_config),
    )
    .await;

    let request = test::TestRequest::post()
        .uri("/v1/widget/events")
        .insert_header(("X-Widget-Key", WIDGET_KEY))
        .insert_header(("Origin", "https://example.com"))
        .set_json(json!({
            "events": [
                {"type": "scroll", "data": {}},
                {"type": "error", "data": {"message": "boom", "filename": "app.js", "lineno": 12}}
            ],
            "session_id": "s-1",
            "anonymous_id": "a-1"
        }))
        .to_request();
    let response = test::call_service(&app, request).await;

    assert_eq!(response.status(), StatusCode::OK);

    let body: Value = test::read_body_json(response).await;
    assert_eq!(body["accepted"].as_array().map(Vec::len), Some(1));
    assert_eq!(body["rejected"], 1);
    assert_eq!(body["widget"]["show_iris"], true);
    assert!(body["decision"].is_object());
}

#[actix_web::test]
async fn widget_chat_records_feedback_without_an_llm() {
    let app = test::init_service(
        App::new()
            .app_data(web::Data::new(state()))
            .configure(app_config),
    )
    .await;

    let request = test::TestRequest::post()
        .uri("/v1/widget/chat")
        .insert_header(("X-Widget-Key", WIDGET_KEY))
        .insert_header(("Origin", "https://example.com"))
        .set_json(json!({
            "message": "The invoice export is broken",
            "history": []
        }))
        .to_request();
    let response = test::call_service(&app, request).await;

    assert_eq!(response.status(), StatusCode::OK);

    let body: Value = test::read_body_json(response).await;
    assert!(body["reply"]
        .as_str()
        .is_some_and(|reply| !reply.is_empty()));
    assert!(body["signal_id"].is_string());
    assert!(body["decision"].is_object());
}

#[actix_web::test]
async fn records_an_outcome_for_a_decision() {
    let app = test::init_service(
        App::new()
            .app_data(web::Data::new(state()))
            .configure(app_config),
    )
    .await;

    let request = test::TestRequest::post()
        .uri("/v1/signals")
        .insert_header(("X-API-Key", KEY))
        .set_json(json!({"content": "Checkout page is broken"}))
        .to_request();
    let response = test::call_service(&app, request).await;
    let body: Value = test::read_body_json(response).await;
    let decision_id = body["decision"]["id"].as_str().expect("decision id");

    let request = test::TestRequest::post()
        .uri(&format!("/v1/decisions/{decision_id}/outcome"))
        .insert_header(("X-API-Key", KEY))
        .set_json(json!({"solved": true, "outcome": "fixed in release 1.2"}))
        .to_request();
    let response = test::call_service(&app, request).await;

    assert_eq!(response.status(), StatusCode::OK);

    let body: Value = test::read_body_json(response).await;
    assert_eq!(body["memory"]["attempts"], 1);
    assert_eq!(body["memory"]["successes"], 1);
}

#[actix_web::test]
async fn serves_health_widget_assets_and_demo() {
    let app = test::init_service(
        App::new()
            .app_data(web::Data::new(state()))
            .configure(app_config),
    )
    .await;

    for path in ["/health", "/widget.js", "/widget.css", "/demo"] {
        let request = test::TestRequest::get().uri(path).to_request();
        let response = test::call_service(&app, request).await;
        assert_eq!(response.status(), StatusCode::OK, "path: {path}");
    }

    let request = test::TestRequest::get().uri("/health").to_request();
    let response = test::call_service(&app, request).await;
    let body: Value = test::read_body_json(response).await;
    assert_eq!(body["status"], "ok");
    assert_eq!(body["store"], "memory");
    assert_eq!(body["llm"], false);
}
