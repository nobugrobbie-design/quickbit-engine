use serde::{Deserialize, Serialize};

/// Signal validation limits. Mirrors the current Python engine.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EngineConfig {
    pub min_content_length: usize,
    pub max_content_length: usize,
    pub enrichment: EnrichmentConfig,
    #[serde(default)]
    pub clustering: ClusterConfig,
}

impl Default for EngineConfig {
    fn default() -> Self {
        Self {
            min_content_length: 3,
            max_content_length: 5_000,
            enrichment: EnrichmentConfig::default(),
            clustering: ClusterConfig::default(),
        }
    }
}

/// Enrichment behaviour.
///
/// The deterministic rules are always applied. An LLM is optional and, when
/// present, is only consulted for ambiguous human language — never for
/// technical failures. This is what makes the offline mode possible.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EnrichmentConfig {
    /// Enrichment version written to each signal.
    pub version: String,
    /// Reserved for the optional LLM consultation milestone. The port is
    /// already defined; the rules path does not depend on it.
    pub use_llm: bool,
    /// Below this semantic confidence the LLM will be consulted (when enabled).
    pub llm_confidence_threshold: f32,
}

impl Default for EnrichmentConfig {
    fn default() -> Self {
        Self {
            version: "3.1".to_string(),
            use_llm: false,
            llm_confidence_threshold: 0.72,
        }
    }
}

/// Clustering and case-intelligence tuning.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClusterConfig {
    /// Minimum relatedness score for a signal to join an existing cluster.
    ///
    /// The score is cosine similarity plus the same-category, same-failure,
    /// same-intent and same-signal-type bonuses. `0.72` mirrors the Python
    /// engine's default. Lower it for sparse or short feedback.
    pub similarity_threshold: f32,
    /// Clusters smaller than this are still kept, but flagged as noise when
    /// the host chooses to filter them.
    pub min_cluster_size: usize,
    /// Signals closer than this look like one incident; farther apart they
    /// look like recurrence of the same problem.
    pub temporal_window_minutes: f32,
}

impl Default for ClusterConfig {
    fn default() -> Self {
        Self {
            similarity_threshold: 0.72,
            min_cluster_size: 2,
            temporal_window_minutes: 30.0,
        }
    }
}
