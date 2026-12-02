//! Deterministic rules-only enrichment.
//!
//! This is the heart of the engine's independence: no network, no model, no
//! host application. An optional LLM can complement it later, but the rules
//! always decide technical facts.
//!
//! The implementation is split by concern: lexicons, compiled matchers,
//! technical detection, quality scoring and impact inference.

mod impact;
mod lexicon;
mod matchers;
mod quality;
mod technical;

use self::impact::{business_impact, user_impact};
use self::matchers::{
    any_match, best_by_score, first_match, COARSE_CATEGORY_RE, COARSE_INTENT_RE,
    COARSE_NEGATIVE_RE, COARSE_POSITIVE_RE, DETAIL_CATEGORY_RE, DETAIL_INTENT_RE,
};
use self::quality::{
    entities, keywords, quality_score, semantic_confidence, semantic_text, severity,
};
use self::technical::{classify_signal_type, detailed_sentiment, detect_technical, failure_mode};
use crate::domain::{DetailedEnrichment, Enrichment, Language, Quality, Sentiment};
use crate::ports::LanguageDetector;

/// Deterministic enrichment result: the coarse contract plus the detailed
/// signal-understanding fields.
#[derive(Debug, Clone)]
pub struct RuleEnrichment {
    pub coarse: Enrichment,
    pub detailed: DetailedEnrichment,
}

/// Offline, rules-only enricher.
///
/// This is the heart of the engine's independence: no network, no model, no
/// host application. An optional LLM can complement it later, but the rules
/// always decide technical facts.
pub struct RuleEnricher<'a> {
    detector: &'a dyn LanguageDetector,
    version: &'a str,
}

impl<'a> RuleEnricher<'a> {
    pub fn new(detector: &'a dyn LanguageDetector, version: &'a str) -> Self {
        Self { detector, version }
    }

    pub fn enrich(&self, content: &str) -> RuleEnrichment {
        let detected_language = self
            .detector
            .detect(content)
            .map(|code| Language::from_code(&code))
            .unwrap_or(Language::Unknown);

        let negative = any_match(&COARSE_NEGATIVE_RE, content);
        let positive = any_match(&COARSE_POSITIVE_RE, content);
        let coarse_sentiment = if negative {
            Sentiment::Negative
        } else if positive {
            Sentiment::Positive
        } else {
            Sentiment::Neutral
        };

        let coarse_category = first_match(&COARSE_CATEGORY_RE, content);
        let coarse_intent = first_match(&COARSE_INTENT_RE, content);

        let coarse = Enrichment {
            language: detected_language,
            sentiment: coarse_sentiment,
            sentiment_confidence: if negative || positive { 0.75 } else { 0.30 },
            category: coarse_category.map(|value| value.to_string()),
            category_confidence: if coarse_category.is_some() {
                0.75
            } else {
                0.30
            },
            intent: coarse_intent.map(|value| value.to_string()),
            quality: Quality::Low,
            summary: if content.is_empty() {
                None
            } else {
                Some(content.chars().take(120).collect())
            },
            source: "rules".to_string(),
            ..Enrichment::default()
        };

        let category = best_by_score(&DETAIL_CATEGORY_RE, content);
        let intent = best_by_score(&DETAIL_INTENT_RE, content);
        let sentiment = detailed_sentiment(content);
        let technical = detect_technical(content);
        let signal_type = classify_signal_type(content, &technical);
        let failure_mode = if technical.failure_mode.is_empty() {
            failure_mode(intent)
        } else {
            technical.failure_mode.clone()
        };
        let severity = severity(content, signal_type, intent, &technical);
        let keywords = keywords(content);
        let entities = entities(content, category);
        let quality_score = quality_score(content, signal_type, &technical, &keywords);
        let semantic_confidence =
            semantic_confidence(category, intent, signal_type, &technical, quality_score);
        let user_impact = user_impact(content, signal_type, intent, category, &technical);
        let business_impact = business_impact(category, severity);
        let embedding_text = semantic_text(
            content,
            category,
            intent,
            &failure_mode,
            signal_type,
            &keywords,
        );

        let detailed = DetailedEnrichment {
            normalized_content: content.to_string(),
            signal_type,
            category: category.map(|value| value.to_string()),
            intent: intent.map(|value| value.to_string()),
            sentiment,
            severity,
            failure_mode,
            technical,
            keywords,
            entities,
            quality_score,
            semantic_confidence,
            user_impact,
            business_impact,
            enrichment_source: "local_rules".to_string(),
            enrichment_version: self.version.to_string(),
            embedding_text,
        };

        RuleEnrichment { coarse, detailed }
    }
}
