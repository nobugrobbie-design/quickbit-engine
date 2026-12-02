//! Tenant loading, validation, authentication and CORS policy.

use std::fs;
use std::path::Path;

use actix_web::http::header;
use actix_web::http::header::HeaderMap;
use serde::Deserialize;

use super::tenant::Tenant;
use super::widget::WidgetSettings;

#[derive(Debug, Clone, Default)]
pub struct TenantRegistry {
    tenants: Vec<Tenant>,
}

#[derive(Debug, Deserialize)]
struct TenantFile {
    tenants: Vec<Tenant>,
}

impl TenantRegistry {
    pub fn load(path: impl AsRef<Path>) -> Result<Self, String> {
        let path = path.as_ref();
        let text = fs::read_to_string(path)
            .map_err(|error| format!("cannot read {}: {error}", path.display()))?;

        let tenants = serde_json::from_str::<TenantFile>(&text)
            .map(|file| file.tenants)
            .or_else(|_| serde_json::from_str::<Vec<Tenant>>(&text))
            .map_err(|error| format!("invalid tenants file {}: {error}", path.display()))?;

        Self::from_tenants(tenants)
    }

    pub fn from_tenants(tenants: Vec<Tenant>) -> Result<Self, String> {
        if tenants.is_empty() {
            return Err("at least one tenant is required".to_string());
        }

        for (index, tenant) in tenants.iter().enumerate() {
            if tenant.scope.trim().is_empty() {
                return Err(format!("tenant {index} has an empty scope"));
            }
            if tenant.name.trim().is_empty() {
                return Err(format!("tenant {} has an empty name", tenant.scope));
            }
            if tenant.api_key.trim().len() < 8 {
                return Err(format!(
                    "tenant {} has an API key shorter than 8 characters",
                    tenant.scope
                ));
            }
            if tenant.widget_key.trim().len() < 8 {
                return Err(format!(
                    "tenant {} has a widget key shorter than 8 characters",
                    tenant.scope
                ));
            }
            if tenants[..index]
                .iter()
                .any(|other| other.scope == tenant.scope)
            {
                return Err(format!("duplicate scope: {}", tenant.scope));
            }
            let current_keys = [tenant.api_key.as_str(), tenant.widget_key.as_str()];
            let duplicate_key = tenants[..index].iter().any(|other| {
                let other_keys = [other.api_key.as_str(), other.widget_key.as_str()];
                current_keys
                    .iter()
                    .any(|key| other_keys.iter().any(|other_key| key == other_key))
            });
            if duplicate_key {
                return Err(format!("duplicate API key for scope {}", tenant.scope));
            }
        }

        Ok(Self { tenants })
    }

    /// Local demo tenant. Never use the default key in production.
    pub fn demo() -> Self {
        let api_key = std::env::var("QUICKBIT_DEMO_SERVER_KEY")
            .unwrap_or_else(|_| "qb_demo_server".to_string());
        let widget_key = std::env::var("QUICKBIT_DEMO_WIDGET_KEY")
            .unwrap_or_else(|_| "qb_demo_widget".to_string());

        Self {
            tenants: vec![Tenant {
                scope: "demo".to_string(),
                name: "QuickBit Demo".to_string(),
                api_key,
                widget_key,
                allowed_origins: vec!["*".to_string()],
                widget: WidgetSettings::default(),
            }],
        }
    }

    pub fn tenants(&self) -> &[Tenant] {
        &self.tenants
    }

    pub fn tenant_by_scope(&self, scope: &str) -> Option<&Tenant> {
        self.tenants.iter().find(|tenant| tenant.scope == scope)
    }

    pub fn demo_key(&self) -> Option<&str> {
        self.tenant_by_scope("demo")
            .map(|tenant| tenant.api_key.as_str())
    }

    pub fn demo_widget_key(&self) -> Option<&str> {
        self.tenant_by_scope("demo")
            .map(|tenant| tenant.widget_key.as_str())
    }

    pub fn authenticate(&self, headers: &HeaderMap) -> Option<&Tenant> {
        let key = server_key(headers)?;

        self.tenants
            .iter()
            .find(|tenant| constant_time_eq(&tenant.api_key, key))
    }

    pub fn authenticate_widget(&self, headers: &HeaderMap) -> Option<&Tenant> {
        let key = headers
            .get("x-widget-key")
            .and_then(|value| value.to_str().ok())
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .or_else(|| server_key(headers))?;

        self.tenants
            .iter()
            .find(|tenant| constant_time_eq(&tenant.widget_key, key))
    }

    pub fn any_origin_allowed(&self, origin: &str) -> bool {
        self.tenants.iter().any(|tenant| {
            tenant
                .allowed_origins
                .iter()
                .any(|allowed| allowed == "*" || allowed.eq_ignore_ascii_case(origin))
        })
    }

    pub fn origin_allowed(&self, tenant: &Tenant, origin: &str) -> bool {
        tenant
            .allowed_origins
            .iter()
            .any(|allowed| allowed == "*" || allowed.eq_ignore_ascii_case(origin))
    }
}

pub(crate) fn server_key(headers: &HeaderMap) -> Option<&str> {
    headers
        .get("x-quickbit-server-key")
        .and_then(|value| value.to_str().ok())
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .or_else(|| {
            headers
                .get("x-api-key")
                .and_then(|value| value.to_str().ok())
                .map(str::trim)
                .filter(|value| !value.is_empty())
        })
        .or_else(|| {
            headers
                .get(header::AUTHORIZATION)
                .and_then(|value| value.to_str().ok())
                .and_then(|value| value.strip_prefix("Bearer "))
                .map(str::trim)
                .filter(|value| !value.is_empty())
        })
}

fn constant_time_eq(a: &str, b: &str) -> bool {
    let a = a.as_bytes();
    let b = b.as_bytes();

    if a.len() != b.len() {
        return false;
    }

    let mut difference = 0_u8;
    for (left, right) in a.iter().zip(b) {
        difference |= left ^ right;
    }

    difference == 0
}
