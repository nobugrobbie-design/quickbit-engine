use std::{
    collections::HashMap,
    sync::RwLock,
    time::{Duration, Instant},
};

use blake2::{Blake2b512, Digest};
use reqwest::{redirect::Policy, Client, Url};
use serde::Deserialize;
use uuid::Uuid;

use crate::{
    config::{Tenant, WidgetSettings},
    error::ApiError,
};

const REQUEST_TIMEOUT: Duration = Duration::from_secs(3);
const MAX_CACHE_ENTRIES: usize = 10_000;

pub struct LiveApiResolver {
    base_url: Url,
    client: Client,
    cache_ttl: Duration,
    tenants: RwLock<HashMap<[u8; 64], CachedTenant>>,
}

struct CachedTenant {
    tenant: Tenant,
    expires_at: Instant,
}

#[derive(Deserialize)]
struct ProjectIdentity {
    id: Uuid,
    name: String,
}

#[derive(Deserialize)]
struct WidgetVerification {
    valid: bool,
    project: ProjectIdentity,
}

#[derive(Deserialize)]
struct ServerResolution {
    project: ProjectIdentity,
    allowed_origins: Vec<String>,
}

impl LiveApiResolver {
    pub fn new(base_url: &str, cache_ttl: Duration) -> Result<Self, String> {
        if cache_ttl.is_zero() || cache_ttl > Duration::from_secs(300) {
            return Err("QuickBit Live cache TTL must be between 1 and 300 seconds".to_string());
        }

        let mut base_url =
            Url::parse(base_url).map_err(|_| "QUICKBIT_LIVE_API_URL is invalid".to_string())?;
        if !matches!(base_url.scheme(), "http" | "https")
            || base_url.host_str().is_none()
            || !base_url.username().is_empty()
            || base_url.password().is_some()
            || base_url.path() != "/"
            || base_url.query().is_some()
            || base_url.fragment().is_some()
        {
            return Err(
                "QUICKBIT_LIVE_API_URL must be an HTTP(S) base URL without credentials or path"
                    .to_string(),
            );
        }
        base_url.set_path("/");

        let client = Client::builder()
            .timeout(REQUEST_TIMEOUT)
            .redirect(Policy::none())
            .build()
            .map_err(|error| format!("cannot create QuickBit Live HTTP client: {error}"))?;

        Ok(Self {
            base_url,
            client,
            cache_ttl,
            tenants: RwLock::new(HashMap::new()),
        })
    }

    pub async fn resolve_server_key(&self, key: &str) -> Result<Tenant, ApiError> {
        if !valid_credential(key, "qb_srv_") {
            return Err(ApiError::unauthorized());
        }

        let cache_key = cache_key(b"server", key, None);
        if let Some(tenant) = self.cached_tenant(cache_key)? {
            return Ok(tenant);
        }

        let url = self.endpoint("v1/server/resolve")?;
        let response = self
            .client
            .post(url)
            .header("x-quickbit-server-key", key)
            .send()
            .await
            .map_err(|error| {
                tracing::warn!(error = %error, "QuickBit Live server-key resolution failed");
                ApiError::service_unavailable()
            })?;
        let resolution: ServerResolution = self.decode_response(response).await?;
        let tenant =
            tenant_from_project(resolution.project, Vec::new(), resolution.allowed_origins)?;
        self.cache_tenant(cache_key, tenant.clone())?;
        Ok(tenant)
    }

    pub async fn resolve_widget_key(&self, key: &str, origin: &str) -> Result<Tenant, ApiError> {
        if !valid_credential(key, "qb_pub_") {
            return Err(ApiError::unauthorized());
        }
        if origin.is_empty() {
            return Err(ApiError::forbidden());
        }

        let cache_key = cache_key(b"widget", key, Some(origin));
        if let Some(tenant) = self.cached_tenant(cache_key)? {
            return Ok(tenant);
        }

        let url = self.endpoint("v1/widget/verify")?;
        let response = self
            .client
            .post(url)
            .header("x-widget-key", key)
            .header("origin", origin)
            .send()
            .await
            .map_err(|error| {
                tracing::warn!(error = %error, "QuickBit Live widget-key verification failed");
                ApiError::service_unavailable()
            })?;
        let verification: WidgetVerification = self.decode_response(response).await?;
        if !verification.valid {
            return Err(ApiError::unauthorized());
        }

        let tenant =
            tenant_from_project(verification.project, vec![origin.to_string()], Vec::new())?;
        self.cache_tenant(cache_key, tenant.clone())?;
        Ok(tenant)
    }

    fn endpoint(&self, path: &str) -> Result<Url, ApiError> {
        self.base_url
            .join(path)
            .map_err(|_| ApiError::service_unavailable())
    }

    async fn decode_response<T: for<'de> Deserialize<'de>>(
        &self,
        response: reqwest::Response,
    ) -> Result<T, ApiError> {
        let status = response.status();
        if !status.is_success() {
            return Err(match status.as_u16() {
                401 | 404 => ApiError::unauthorized(),
                403 => ApiError::forbidden(),
                429 => ApiError::upstream_rate_limited(),
                _ => ApiError::service_unavailable(),
            });
        }

        response.json().await.map_err(|error| {
            tracing::warn!(error = %error, "QuickBit Live returned an invalid resolution response");
            ApiError::service_unavailable()
        })
    }

    fn cached_tenant(&self, key: [u8; 64]) -> Result<Option<Tenant>, ApiError> {
        let now = Instant::now();
        let mut tenants = self
            .tenants
            .write()
            .map_err(|_| ApiError::internal("credential cache is unavailable"))?;
        match tenants.get(&key) {
            Some(cached) if cached.expires_at > now => return Ok(Some(cached.tenant.clone())),
            Some(_) => {
                tenants.remove(&key);
            }
            None => {}
        }
        Ok(None)
    }

    fn cache_tenant(&self, key: [u8; 64], tenant: Tenant) -> Result<(), ApiError> {
        let now = Instant::now();
        let mut tenants = self
            .tenants
            .write()
            .map_err(|_| ApiError::internal("credential cache is unavailable"))?;
        tenants.retain(|_, cached| cached.expires_at > now);
        if tenants.len() >= MAX_CACHE_ENTRIES {
            if let Some(oldest) = tenants
                .iter()
                .min_by_key(|(_, cached)| cached.expires_at)
                .map(|(key, _)| *key)
            {
                tenants.remove(&oldest);
            }
        }
        tenants.insert(
            key,
            CachedTenant {
                tenant,
                expires_at: now + self.cache_ttl,
            },
        );
        Ok(())
    }
}

fn tenant_from_project(
    project: ProjectIdentity,
    allowed_origins: Vec<String>,
    api_allowed_origins: Vec<String>,
) -> Result<Tenant, ApiError> {
    let name = project.name.trim();
    if name.is_empty() || name.chars().count() > 120 {
        return Err(ApiError::service_unavailable());
    }

    Ok(Tenant {
        scope: project.id.to_string(),
        name: name.to_string(),
        api_key: String::new(),
        widget_key: String::new(),
        allowed_origins: if allowed_origins.is_empty() {
            api_allowed_origins
        } else {
            allowed_origins
        },
        widget: WidgetSettings::default(),
    })
}

fn valid_credential(key: &str, prefix: &str) -> bool {
    key.starts_with(prefix)
        && key.len() == 71
        && key[prefix.len()..]
            .bytes()
            .all(|byte| byte.is_ascii_hexdigit())
}

fn cache_key(kind: &[u8], credential: &str, origin: Option<&str>) -> [u8; 64] {
    let mut hasher = Blake2b512::new();
    hasher.update(b"quickbit-live-credential-cache-v1\0");
    hasher.update(kind);
    hasher.update([0]);
    hasher.update(credential.as_bytes());
    if let Some(origin) = origin {
        hasher.update([0]);
        hasher.update(origin.as_bytes());
    }
    hasher.finalize().into()
}

#[cfg(test)]
mod tests {
    use std::{
        sync::{
            atomic::{AtomicUsize, Ordering},
            Arc, RwLock,
        },
        time::Duration,
    };

    use actix_web::{
        http::StatusCode, web, App, HttpRequest, HttpResponse, HttpServer, ResponseError,
    };
    use serde_json::json;
    use tokio::task::JoinHandle;

    use super::*;

    struct MockLiveApi {
        server_key: RwLock<String>,
        widget_key: String,
        allowed_origin: String,
        server_calls: AtomicUsize,
        widget_calls: AtomicUsize,
    }

    async fn resolve_server_key(
        request: HttpRequest,
        state: web::Data<MockLiveApi>,
    ) -> HttpResponse {
        state.server_calls.fetch_add(1, Ordering::SeqCst);
        let key = request
            .headers()
            .get("x-quickbit-server-key")
            .and_then(|value| value.to_str().ok());
        if key != Some(state.server_key.read().expect("server key lock").as_str()) {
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

    async fn verify_widget_key(
        request: HttpRequest,
        state: web::Data<MockLiveApi>,
    ) -> HttpResponse {
        state.widget_calls.fetch_add(1, Ordering::SeqCst);
        let key = request
            .headers()
            .get("x-widget-key")
            .and_then(|value| value.to_str().ok());
        let origin = request
            .headers()
            .get("origin")
            .and_then(|value| value.to_str().ok());
        if key != Some(state.widget_key.as_str()) {
            return HttpResponse::Unauthorized().finish();
        }
        if origin != Some(state.allowed_origin.as_str()) {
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

    async fn start_mock_api(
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
    async fn resolves_server_and_widget_keys_and_expires_cached_credentials() {
        let server_key = format!("qb_srv_{}", "a".repeat(64));
        let rotated_server_key = format!("qb_srv_{}", "b".repeat(64));
        let widget_key = format!("qb_pub_{}", "c".repeat(64));
        let state = Arc::new(MockLiveApi {
            server_key: RwLock::new(server_key.clone()),
            widget_key: widget_key.clone(),
            allowed_origin: "https://shop.example.test".to_string(),
            server_calls: AtomicUsize::new(0),
            widget_calls: AtomicUsize::new(0),
        });
        let (base_url, task, handle) = start_mock_api(state.clone()).await;
        let resolver =
            LiveApiResolver::new(&base_url, Duration::from_millis(50)).expect("create resolver");

        let first = resolver
            .resolve_server_key(&server_key)
            .await
            .expect("resolve server key");
        assert_eq!(first.scope, "c1bde94d-3e71-4e41-9b57-e1d4d7f87018");
        assert_eq!(state.server_calls.load(Ordering::SeqCst), 1);

        *state.server_key.write().expect("server key lock") = rotated_server_key.clone();
        assert!(resolver.resolve_server_key(&server_key).await.is_ok());
        assert_eq!(state.server_calls.load(Ordering::SeqCst), 1);

        tokio::time::sleep(Duration::from_millis(60)).await;
        let revoked = resolver.resolve_server_key(&server_key).await;
        assert_eq!(
            revoked
                .expect_err("revoked key must be rejected")
                .status_code(),
            StatusCode::UNAUTHORIZED
        );
        assert_eq!(state.server_calls.load(Ordering::SeqCst), 2);
        assert!(resolver
            .resolve_server_key(&rotated_server_key)
            .await
            .is_ok());

        let widget = resolver
            .resolve_widget_key(&widget_key, "https://shop.example.test")
            .await
            .expect("resolve widget key");
        assert_eq!(widget.allowed_origins, ["https://shop.example.test"]);
        let wrong_origin = resolver
            .resolve_widget_key(&widget_key, "https://attacker.example.test")
            .await;
        assert_eq!(
            wrong_origin
                .expect_err("wrong origin must be rejected")
                .status_code(),
            StatusCode::FORBIDDEN
        );
        assert_eq!(state.widget_calls.load(Ordering::SeqCst), 2);

        handle.stop(true).await;
        task.await.expect("join mock Live API");
    }

    #[actix_web::test]
    async fn rejects_invalid_live_api_urls_and_cache_ttls() {
        assert!(LiveApiResolver::new("file:///tmp/api", Duration::from_secs(60)).is_err());
        assert!(
            LiveApiResolver::new("https://api.example.test/path", Duration::from_secs(60)).is_err()
        );
        assert!(LiveApiResolver::new("https://api.example.test", Duration::ZERO).is_err());
        assert!(
            LiveApiResolver::new("https://api.example.test", Duration::from_secs(301)).is_err()
        );
    }
}
