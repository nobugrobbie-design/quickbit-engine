//! Multi-tenant configuration.
//!
//! Each tenant maps one API key to one engine scope. The engine never sees the
//! key; the host authenticates and passes the opaque scope down.

mod registry;
mod tenant;
mod widget;

pub(crate) use registry::server_key;
pub use registry::TenantRegistry;
pub use tenant::Tenant;
pub use widget::{WidgetSettings, WidgetTexts, WidgetTheme};

#[cfg(test)]
mod tests;
