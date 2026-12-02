//! Application state shared by every Actix worker.

use std::collections::HashMap;
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant};

use chrono::{DateTime, Utc};
use quickbit_engine::config::{ClusterConfig, EngineConfig};
use quickbit_engine::error::EngineError;
use quickbit_engine::ports::Store;
use quickbit_engine::{Engine, EngineBuilder};
use quickbit_engine_llm::OpenAiCompatibleLlm;
use quickbit_engine_offline::{HashEmbedding, WhatlangDetector};
use quickbit_engine_postgres::PgStore;

use crate::config::TenantRegistry;
use crate::live_api::LiveApiResolver;

#[derive(Clone)]
pub struct AppState {
    pub engine: Arc<Engine>,
    pub tenants: Arc<TenantRegistry>,
    pub live_api: Option<Arc<LiveApiResolver>>,
    pub llm: Option<Arc<OpenAiCompatibleLlm>>,
    pub pg: Option<Arc<PgStore>>,
    pub started_at: DateTime<Utc>,
    pub widget: Arc<WidgetGuard>,
}

impl AppState {
    pub fn new(
        engine: Arc<Engine>,
        tenants: Arc<TenantRegistry>,
        llm: Option<Arc<OpenAiCompatibleLlm>>,
        pg: Option<Arc<PgStore>>,
    ) -> Self {
        Self {
            engine,
            tenants,
            live_api: None,
            llm,
            pg,
            started_at: Utc::now(),
            widget: Arc::new(WidgetGuard::default()),
        }
    }

    pub fn with_live_api(mut self, live_api: Arc<LiveApiResolver>) -> Self {
        self.live_api = Some(live_api);
        self
    }

    pub fn store_label(&self) -> &'static str {
        if self.pg.is_some() {
            "postgres"
        } else {
            "memory"
        }
    }
}

/// Builds the engine with the offline adapters.
///
/// The default clustering threshold for the hash embedding is `0.35`. When a
/// real embedding model is plugged in, `0.72` matches the Python engine.
pub fn build_engine(store: Arc<dyn Store>, threshold: f32) -> Result<Engine, EngineError> {
    let config = EngineConfig {
        clustering: ClusterConfig {
            similarity_threshold: threshold,
            ..ClusterConfig::default()
        },
        ..EngineConfig::default()
    };

    EngineBuilder::default()
        .store(store)
        .embedder(Arc::new(HashEmbedding::default()))
        .language_detector(Arc::new(WhatlangDetector))
        .config(config)
        .build()
}

const ERROR_DEDUP_MAX: u32 = 10;
const ERROR_DEDUP_WINDOW: Duration = Duration::from_secs(24 * 3600);

#[derive(Debug, Clone, Copy)]
struct ErrorDedup {
    count: u32,
    first_seen: Instant,
}

/// Deduplicates repeated JavaScript errors across sessions.
#[derive(Debug, Default)]
pub struct WidgetGuard {
    errors: RwLock<HashMap<String, ErrorDedup>>,
}

impl WidgetGuard {
    /// Returns `true` while the signature is below the daily limit.
    pub fn allow_error(&self, signature: &str) -> bool {
        let now = Instant::now();
        let mut errors = match self.errors.write() {
            Ok(errors) => errors,
            Err(_) => return false,
        };

        if errors.len() > 500 {
            errors.retain(|_, record| now.duration_since(record.first_seen) <= ERROR_DEDUP_WINDOW);
        }

        match errors.get_mut(signature) {
            None => {
                errors.insert(
                    signature.to_string(),
                    ErrorDedup {
                        count: 1,
                        first_seen: now,
                    },
                );
                true
            }
            Some(record) => {
                if now.duration_since(record.first_seen) > ERROR_DEDUP_WINDOW {
                    *record = ErrorDedup {
                        count: 1,
                        first_seen: now,
                    };
                    true
                } else if record.count >= ERROR_DEDUP_MAX {
                    false
                } else {
                    record.count += 1;
                    true
                }
            }
        }
    }

    pub fn clear(&self) {
        if let Ok(mut errors) = self.errors.write() {
            errors.clear();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deduplicates_errors_after_the_limit() {
        let guard = WidgetGuard::default();

        for _ in 0..ERROR_DEDUP_MAX {
            assert!(guard.allow_error("same-error"));
        }
        assert!(!guard.allow_error("same-error"));
        assert!(guard.allow_error("another-error"));
    }
}
