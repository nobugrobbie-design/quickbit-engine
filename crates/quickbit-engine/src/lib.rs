//! QuickBit Engine — independent signal intelligence core.
//!
//! This crate deliberately knows nothing about HTTP, databases, authentication,
//! QuickBit Live, or any other host application. Every external capability is
//! expressed as a port (a trait) and implemented by adapters.
//!
//! # Dependency rule
//!
//! `quickbit-engine` must never depend on `actix-web`, `sqlx`, `reqwest`, or
//! any host-specific crate. Run `scripts/check-boundary.sh` to enforce it.
//!
//! # Example
//!
//! ```no_run
//! use quickbit_engine::{Engine, ScopeId, SignalInput};
//!
//! # async fn run(engine: Engine) -> Result<(), Box<dyn std::error::Error>> {
//! let scope = ScopeId::new("my-project");
//! let outcome = engine.ingest(&scope, SignalInput::new("Checkout is broken")).await?;
//! assert!(outcome.accepted);
//! # Ok(())
//! # }
//! ```

pub mod config;
pub mod domain;
pub mod engine;
pub mod enrichment;
pub mod error;
pub mod intelligence;
pub mod ports;

pub use config::{ClusterConfig, EngineConfig, EnrichmentConfig};
pub use domain::{
    BusinessImpact, Case, Cluster, Decision, Enrichment, Event, Evidence, Insight,
    IntelligenceState, Language, Memory, Prediction, Quality, Recommendation, ScopeId,
    ScoreBreakdown, Sentiment, Severity, Signal, SignalInput, SignalSource, SignalType, Snapshot,
    TechnicalInfo, Trend, TrendPattern, UserImpact,
};
pub use engine::{Engine, EngineBuilder, IngestOutcome};
pub use error::{EngineError, ProviderError, StoreError};
pub use intelligence::IntelligenceEngine;
pub use ports::{IntelligenceStore, SignalStore, Store};
