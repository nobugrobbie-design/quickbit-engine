use std::env;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use actix_cors::Cors;
use actix_web::middleware::Logger;
use actix_web::{web, App, HttpServer};
use quickbit_engine::ports::Store;
use quickbit_engine_llm::OpenAiCompatibleLlm;
use quickbit_engine_memory::MemoryStore;
use quickbit_engine_postgres::PgStore;
use quickbit_engine_server::{app_config, build_engine, AppState, LiveApiResolver, TenantRegistry};
use reqwest::Url;
use tracing::{info, warn};
use tracing_subscriber::EnvFilter;

#[actix_web::main]
async fn main() -> std::io::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| EnvFilter::new("info,actix_web=info")),
        )
        .init();

    let bind = env::var("BIND").unwrap_or_else(|_| "127.0.0.1:8080".to_string());
    let threshold = env::var("QUICKBIT_CLUSTERING_THRESHOLD")
        .ok()
        .and_then(|value| value.parse::<f32>().ok())
        .unwrap_or(0.35);

    let (store, pg): (Arc<dyn Store>, Option<Arc<PgStore>>) = match env::var("DATABASE_URL") {
        Ok(url) if !url.trim().is_empty() => {
            let pg = Arc::new(
                PgStore::connect(&url)
                    .await
                    .expect("failed to connect to PostgreSQL"),
            );
            pg.migrate()
                .await
                .expect("failed to apply PostgreSQL migrations");
            info!("using PostgreSQL store");
            (pg.clone(), Some(pg))
        }
        _ => {
            warn!("DATABASE_URL is not set: using the in-memory store (data is lost on restart)");
            (Arc::new(MemoryStore::new()), None)
        }
    };

    let tenants_path = env::var("QUICKBIT_TENANTS").unwrap_or_else(|_| "tenants.json".to_string());
    let live_api_url = env::var("QUICKBIT_LIVE_API_URL")
        .ok()
        .filter(|value| !value.trim().is_empty());
    let (tenants, live_api) = if let Some(api_url) = live_api_url {
        let cache_ttl_seconds = env::var("QUICKBIT_LIVE_API_CACHE_TTL_SECONDS")
            .unwrap_or_else(|_| "60".to_string())
            .parse::<u64>()
            .map_err(|error| {
                std::io::Error::other(format!(
                    "QUICKBIT_LIVE_API_CACHE_TTL_SECONDS must be an integer: {error}"
                ))
            })?;
        let resolver = LiveApiResolver::new(&api_url, Duration::from_secs(cache_ttl_seconds))
            .map_err(std::io::Error::other)?;
        info!(
            cache_ttl_seconds,
            "using QuickBit Live for dynamic tenant resolution"
        );
        (TenantRegistry::default(), Some(Arc::new(resolver)))
    } else {
        let tenants = if Path::new(&tenants_path).exists() {
            TenantRegistry::load(&tenants_path)
                .unwrap_or_else(|error| panic!("invalid tenant configuration: {error}"))
        } else {
            warn!(
                "{} not found: using the local demo tenant. \
                 Set QUICKBIT_TENANTS to a tenants.json file for production.",
                tenants_path
            );
            TenantRegistry::demo()
        };
        (tenants, None)
    };
    let tenants = Arc::new(tenants);

    let llm = match (
        env::var("QUICKBIT_LLM_BASE_URL"),
        env::var("QUICKBIT_LLM_API_KEY"),
        env::var("QUICKBIT_LLM_MODEL"),
    ) {
        (Ok(base_url), Ok(api_key), Ok(model))
            if !base_url.trim().is_empty()
                && !api_key.trim().is_empty()
                && !model.trim().is_empty() =>
        {
            info!("LLM narration/chat enabled (model: {model})");
            Some(Arc::new(OpenAiCompatibleLlm::new(base_url, api_key, model)))
        }
        _ => {
            info!("LLM disabled: deterministic offline narration is active");
            None
        }
    };

    let engine =
        Arc::new(build_engine(store, threshold).expect("failed to build the QuickBit engine"));
    let mut state = AppState::new(engine, tenants.clone(), llm, pg);
    if let Some(live_api) = live_api {
        state = state.with_live_api(live_api);
    }
    let live_api_enabled = state.live_api.is_some();
    let cors_tenants = tenants.clone();
    let demo_key = tenants
        .demo_widget_key()
        .map(str::to_string)
        .unwrap_or_default();

    info!("QuickBit engine listening on http://{bind}");
    if demo_key.is_empty() {
        info!("Demo: http://{bind}/demo?key=<project-widget-key>");
    } else {
        info!("Demo: http://{bind}/demo (key: {demo_key})");
    }

    HttpServer::new(move || {
        let cors_tenants = cors_tenants.clone();
        let cors = Cors::default()
            .allow_any_method()
            .allow_any_header()
            .allowed_origin_fn(move |origin, request| {
                let Ok(origin) = origin.to_str() else {
                    return false;
                };
                cors_tenants.any_origin_allowed(origin)
                    || (live_api_enabled
                        && request.uri.path().starts_with("/v1/widget/")
                        && is_http_origin(origin))
            });

        App::new()
            .wrap(Logger::default())
            .wrap(cors)
            .app_data(web::Data::new(state.clone()))
            .configure(app_config)
    })
    .bind(bind)?
    .run()
    .await
}

fn is_http_origin(origin: &str) -> bool {
    let Ok(url) = Url::parse(origin) else {
        return false;
    };
    matches!(url.scheme(), "http" | "https")
        && url.host_str().is_some()
        && url.path() == "/"
        && url.query().is_none()
        && url.fragment().is_none()
        && url.username().is_empty()
        && url.password().is_none()
}
