//! Agreement between independent signals in a case.

use serde_json::{json, Value};

use super::clustering::cosine;
use super::util::{number, round2};
use crate::domain::{Case, Sentiment, Signal};

pub(super) fn agreements(case: &Case, correlation: &Value) -> Value {
    let signals = &case.cluster.signals;
    let total = signals.len();

    if total < 2 {
        return json!({
            "informative": false,
            "agreement_score": 0.0,
            "evidence_strength": 0.0,
            "basis": ["single signal: agreement not computable"],
        });
    }

    let semantic = semantic_agreement(signals);
    let category = majority_agreement(
        signals
            .iter()
            .filter_map(|signal| signal.category.as_deref()),
    );
    let intent = majority_agreement(signals.iter().filter_map(|signal| signal.intent.as_deref()));
    let informative_sentiments: Vec<&str> = signals
        .iter()
        .filter(|signal| signal.sentiment != Sentiment::Neutral)
        .map(|signal| signal.sentiment.as_str())
        .collect();
    let sentiment = if informative_sentiments.len() >= 2 {
        majority_agreement(informative_sentiments.into_iter())
    } else {
        None
    };

    let terms: Vec<f32> = [semantic, category, intent, sentiment]
        .into_iter()
        .flatten()
        .collect();
    let agreement_score = if terms.is_empty() {
        0.0
    } else {
        round2(terms.iter().sum::<f32>() / terms.len() as f32)
    };

    let mut basis = Vec::new();
    if let Some(semantic) = semantic {
        basis.push(format!("semantic agreement {semantic:.2}"));
    }
    if let Some(category) = category {
        basis.push(format!("category agreement {category:.2}"));
    }
    if let Some(intent) = intent {
        basis.push(format!("intent agreement {intent:.2}"));
    }
    if let Some(sentiment) = sentiment {
        basis.push(format!("sentiment agreement {sentiment:.2}"));
    }

    let correlation_confidence = number(correlation, "confidence");
    let coherence = if correlation_confidence > 0.0 {
        correlation_confidence
    } else {
        case.cluster.semantic_score
    };
    let evidence_strength = round2(
        (0.30 * agreement_score
            + 0.25 * (total as f32 / 5.0).min(1.0)
            + 0.20 * case.quality_score
            + 0.25 * coherence)
            .min(1.0),
    );

    json!({
        "informative": true,
        "semantic_agreement": semantic,
        "category_agreement": category,
        "intent_agreement": intent,
        "sentiment_agreement": sentiment,
        "sentiment_informative": sentiment.is_some(),
        "agreement_score": agreement_score,
        "evidence_strength": evidence_strength,
        "basis": basis,
    })
}

fn majority_agreement<'a>(values: impl Iterator<Item = &'a str>) -> Option<f32> {
    let mut counts: Vec<(String, usize)> = Vec::new();
    let mut total = 0;

    for value in values.filter(|value| !value.is_empty()) {
        total += 1;
        if let Some(entry) = counts.iter_mut().find(|(current, _)| current == value) {
            entry.1 += 1;
        } else {
            counts.push((value.to_string(), 1));
        }
    }

    if total == 0 {
        return None;
    }

    let mut best = 0;
    for (_, count) in counts {
        if count > best {
            best = count;
        }
    }

    Some(round2(best as f32 / total as f32))
}

fn semantic_agreement(signals: &[Signal]) -> Option<f32> {
    let embeddings: Vec<&[f32]> = signals
        .iter()
        .filter(|signal| !signal.embedding.is_empty())
        .map(|signal| signal.embedding.as_slice())
        .collect();

    if embeddings.len() < 2 {
        return None;
    }

    let mut sum = 0.0;
    let mut pairs = 0;

    for i in 0..embeddings.len() {
        for j in (i + 1)..embeddings.len() {
            sum += cosine(embeddings[i], embeddings[j]).max(0.0);
            pairs += 1;
        }
    }

    if pairs == 0 {
        None
    } else {
        Some(round2(sum / pairs as f32))
    }
}
