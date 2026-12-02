use actix_web::http::header::{self, HeaderMap, HeaderName, HeaderValue};

use super::{Tenant, TenantRegistry, WidgetSettings};

fn tenant(scope: &str, key: &str) -> Tenant {
    Tenant {
        scope: scope.to_string(),
        name: scope.to_string(),
        api_key: key.to_string(),
        widget_key: format!("{scope}-widget-key"),
        allowed_origins: vec!["https://example.com".to_string()],
        widget: WidgetSettings::default(),
    }
}

#[test]
fn rejects_duplicate_scopes() {
    let error =
        TenantRegistry::from_tenants(vec![tenant("a", "key-aaaaa"), tenant("a", "key-bbbbb")])
            .expect_err("duplicate scope");

    assert!(error.contains("duplicate scope"));
}

#[test]
fn authenticates_bearer_and_api_key() {
    let registry = TenantRegistry::from_tenants(vec![tenant("a", "key-aaaaa")]).expect("registry");

    let mut headers = HeaderMap::new();
    headers.insert(
        header::AUTHORIZATION,
        HeaderValue::from_static("Bearer key-aaaaa"),
    );
    assert_eq!(
        registry
            .authenticate(&headers)
            .map(|tenant| tenant.scope.as_str()),
        Some("a")
    );

    let mut headers = HeaderMap::new();
    headers.insert(
        HeaderName::from_static("x-api-key"),
        HeaderValue::from_static("key-aaaaa"),
    );
    assert_eq!(
        registry
            .authenticate(&headers)
            .map(|tenant| tenant.scope.as_str()),
        Some("a")
    );

    let mut headers = HeaderMap::new();
    headers.insert(
        HeaderName::from_static("x-api-key"),
        HeaderValue::from_static("wrong-key"),
    );
    assert!(registry.authenticate(&headers).is_none());
}

#[test]
fn widget_credentials_are_separate_from_server_credentials() {
    let mut configured_tenant = tenant("a", "server-key-123456");
    configured_tenant.widget_key = "widget-key-123456".to_string();
    let registry = TenantRegistry::from_tenants(vec![configured_tenant]).expect("registry");

    let mut headers = HeaderMap::new();
    headers.insert(
        HeaderName::from_static("x-api-key"),
        HeaderValue::from_static("server-key-123456"),
    );
    assert!(registry.authenticate(&headers).is_some());
    assert!(registry.authenticate_widget(&headers).is_none());

    let mut headers = HeaderMap::new();
    headers.insert(
        HeaderName::from_static("x-widget-key"),
        HeaderValue::from_static("widget-key-123456"),
    );
    assert!(registry.authenticate(&headers).is_none());
    assert!(registry.authenticate_widget(&headers).is_some());
}

#[test]
fn origin_wildcard_and_exact_match() {
    let registry = TenantRegistry::from_tenants(vec![tenant("a", "key-aaaaa")]).expect("registry");
    assert!(registry.any_origin_allowed("https://example.com"));
    assert!(!registry.any_origin_allowed("https://other.com"));

    let mut wildcard = tenant("a", "key-aaaaa");
    wildcard.allowed_origins = vec!["*".to_string()];
    let registry = TenantRegistry::from_tenants(vec![wildcard]).expect("registry");
    assert!(registry.any_origin_allowed("https://other.com"));
}
