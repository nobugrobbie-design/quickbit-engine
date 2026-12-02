//! Signal clustering and lexical similarity.
//!
//! Clusters are built greedily: a signal joins the cluster with the highest
//! relatedness above the configured threshold. Relatedness combines embeddings
//! with deterministic category/failure-mode/signal-type/intent boosts.

use std::collections::HashSet;

use uuid::Uuid;

use super::titles::build_title;
use super::util::{clamp01, non_empty};
use super::IntelligenceEngine;
use crate::domain::{Cluster, Signal, SignalType};

const STOPWORDS: &[&str] = &[
    "the", "a", "an", "is", "are", "to", "after", "before", "of", "and", "or", "on", "in", "for",
    "users", "user", "cannot", "can", "not", "does", "do", "it", "my", "our", "this",
];

impl<'a> IntelligenceEngine<'a> {
    pub(super) fn build_clusters(&self, signals: &[Signal], previous: &[Cluster]) -> Vec<Cluster> {
        let mut clusters: Vec<Cluster> = Vec::new();

        for signal in signals.iter().filter(|signal| signal.valid) {
            let mut best: Option<(usize, f32)> = None;

            for (index, cluster) in clusters.iter().enumerate() {
                let mut score = 0.0_f32;
                for candidate in &cluster.signals {
                    score = score.max(related_score(signal, candidate));
                }
                if best.map_or(true, |(_, best_score)| score > best_score) {
                    best = Some((index, score));
                }
            }

            if let Some((index, score)) = best {
                if score >= self.config.clustering.similarity_threshold {
                    if !clusters[index]
                        .signals
                        .iter()
                        .any(|current| current.id == signal.id)
                    {
                        clusters[index].signals.push(signal.clone());
                        clusters[index].last_seen =
                            clusters[index].last_seen.max(signal.created_at);
                    }
                    clusters[index].semantic_score = clusters[index].semantic_score.max(score);
                    continue;
                }
            }

            clusters.push(Cluster {
                id: Uuid::nil(),
                title: String::new(),
                signals: vec![signal.clone()],
                centroid: Vec::new(),
                version: 1,
                first_seen: signal.created_at,
                last_seen: signal.created_at,
                embedding: Vec::new(),
                representative_id: Some(signal.id),
                label: None,
                semantic_score: 0.5,
                noise: false,
            });
        }

        let mut used_previous = HashSet::new();
        for cluster in &mut clusters {
            cluster.centroid = mean_embedding(&cluster.signals);
            cluster.embedding = cluster.centroid.clone();
            cluster.representative_id = representative_id(&cluster.signals);

            let reference = cluster
                .representative_id
                .and_then(|id| cluster.signals.iter().find(|signal| signal.id == id))
                .or_else(|| cluster.signals.first());

            if let Some(reference) = reference {
                cluster.title = build_title(
                    reference.category.as_deref(),
                    reference.intent.as_deref(),
                    &reference
                        .failure_mode
                        .as_deref()
                        .filter(|mode| !mode.is_empty())
                        .map(|mode| vec![mode.to_string()])
                        .unwrap_or_default(),
                    &[reference.signal_type.as_str().to_string()],
                    Some(reference),
                );
            }

            if let Some(previous_cluster) =
                best_previous_cluster(&cluster.signals, previous, &used_previous)
            {
                used_previous.insert(previous_cluster.id);
                cluster.id = previous_cluster.id;
                cluster.version = previous_cluster.version.saturating_add(1);
                cluster.label = previous_cluster.label.clone();
                cluster.noise = previous_cluster.noise;
                cluster.first_seen = previous_cluster.first_seen.min(cluster.first_seen);
            } else {
                cluster.id = self.ids.new_id();
                cluster.version = 1;
            }
        }

        clusters
    }
}

pub(super) fn semantic_similarity(a: &Signal, b: &Signal) -> f32 {
    if !a.embedding.is_empty() && a.embedding.len() == b.embedding.len() {
        return cosine(&a.embedding, &b.embedding).max(0.0);
    }

    let a_tokens = tokens(&a.content);
    let b_tokens = tokens(&b.content);
    if a_tokens.is_empty() || b_tokens.is_empty() {
        return 0.0;
    }

    let intersection = a_tokens.intersection(&b_tokens).count() as f32;
    intersection / ((a_tokens.len() * b_tokens.len()) as f32).sqrt()
}

fn related_score(signal: &Signal, candidate: &Signal) -> f32 {
    if signal.id == candidate.id {
        return 0.0;
    }

    let signal_category = non_empty(signal.category.as_deref());
    let candidate_category = non_empty(candidate.category.as_deref());
    if let (Some(signal_category), Some(candidate_category)) = (signal_category, candidate_category)
    {
        if !signal_category.eq_ignore_ascii_case(candidate_category) {
            return 0.0;
        }
    }

    let mut score = semantic_similarity(signal, candidate);

    if matches!((signal_category, candidate_category), (Some(a), Some(b)) if a.eq_ignore_ascii_case(b))
    {
        score += 0.12;
    }
    if matches!(
        (
            non_empty(signal.failure_mode.as_deref()),
            non_empty(candidate.failure_mode.as_deref())
        ),
        (Some(a), Some(b)) if a == b
    ) {
        score += 0.10;
    }
    if signal.signal_type == candidate.signal_type && signal.signal_type != SignalType::Unknown {
        score += 0.04;
    }
    if matches!(
        (non_empty(signal.intent.as_deref()), non_empty(candidate.intent.as_deref())),
        (Some(a), Some(b)) if a.eq_ignore_ascii_case(b)
    ) {
        score += 0.08;
    }

    clamp01(score)
}

fn tokens(text: &str) -> HashSet<String> {
    let mut tokens = HashSet::new();
    for word in text
        .to_lowercase()
        .split(|character: char| !character.is_alphanumeric())
    {
        if word.chars().count() <= 2 || STOPWORDS.contains(&word) {
            continue;
        }
        tokens.insert(synonym(word).to_string());
    }

    let phrase_tokens = text.to_lowercase().replace('-', " ");
    if phrase_tokens.contains("log in") || phrase_tokens.contains("login") {
        tokens.insert("login".to_string());
    }
    if phrase_tokens.contains("password reset") || phrase_tokens.contains("reset password") {
        tokens.insert("password_reset".to_string());
    }

    tokens
}

fn synonym(token: &str) -> &str {
    match token {
        "log" | "logging" | "logged" => "login",
        "resetting" | "resets" => "reset",
        "fails" | "failed" | "broken" | "breaks" | "broke" | "failing" | "falhando" | "falha"
        | "falhou" | "quebrado" | "quebrou" | "erro" | "ruim" | "bad" => "fail",
        "users" => "user",
        "lento" | "lenta" | "demorado" => "slow",
        "feio" | "feia" | "botao" | "botão" => "ui",
        "carrinho" => "cart",
        "pedido" => "order",
        "compra" => "purchase",
        "pagamento" => "payment",
        "fatura" => "invoice",
        other => other,
    }
}

pub(super) fn cosine(a: &[f32], b: &[f32]) -> f32 {
    if a.is_empty() || b.is_empty() || a.len() != b.len() {
        return 0.0;
    }

    let mut dot = 0.0;
    let mut norm_a = 0.0;
    let mut norm_b = 0.0;

    for (x, y) in a.iter().zip(b) {
        dot += x * y;
        norm_a += x * x;
        norm_b += y * y;
    }

    if norm_a == 0.0 || norm_b == 0.0 {
        return 0.0;
    }

    (dot / (norm_a.sqrt() * norm_b.sqrt())).clamp(-1.0, 1.0)
}

fn mean_embedding(signals: &[Signal]) -> Vec<f32> {
    let dimensions = signals
        .iter()
        .find(|signal| !signal.embedding.is_empty())
        .map_or(0, |signal| signal.embedding.len());

    if dimensions == 0 {
        return Vec::new();
    }

    let mut sum = vec![0.0_f32; dimensions];
    let mut count = 0;

    for signal in signals {
        if signal.embedding.len() == dimensions {
            for (index, value) in signal.embedding.iter().enumerate() {
                sum[index] += value;
            }
            count += 1;
        }
    }

    if count > 0 {
        for value in &mut sum {
            *value /= count as f32;
        }
    }

    let norm = sum.iter().map(|value| value * value).sum::<f32>().sqrt();
    if norm > 0.0 {
        for value in &mut sum {
            *value /= norm;
        }
    }

    sum
}

fn representative_id(signals: &[Signal]) -> Option<Uuid> {
    signals
        .iter()
        .max_by(|a, b| {
            a.semantic_confidence
                .total_cmp(&b.semantic_confidence)
                .then_with(|| a.quality_score.total_cmp(&b.quality_score))
        })
        .map(|signal| signal.id)
}

fn best_previous_cluster<'a>(
    signals: &[Signal],
    previous: &'a [Cluster],
    used: &HashSet<Uuid>,
) -> Option<&'a Cluster> {
    let ids: HashSet<Uuid> = signals.iter().map(|signal| signal.id).collect();

    previous
        .iter()
        .filter(|cluster| !used.contains(&cluster.id))
        .filter_map(|cluster| {
            let overlap = cluster
                .signals
                .iter()
                .filter(|signal| ids.contains(&signal.id))
                .count();
            (overlap > 0).then_some((cluster, overlap))
        })
        .max_by_key(|(_, overlap)| *overlap)
        .map(|(cluster, _)| cluster)
}
