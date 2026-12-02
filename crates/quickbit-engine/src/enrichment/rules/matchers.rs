//! Compiled regex tables and matching helpers.

use std::sync::LazyLock;

use regex::Regex;

use super::lexicon::{
    COARSE_CATEGORIES, COARSE_INTENTS, COARSE_NEGATIVE, COARSE_POSITIVE, DETAIL_CATEGORIES,
    DETAIL_INTENTS,
};

pub(super) struct CompiledTerms {
    name: &'static str,
    terms: Vec<(&'static str, Regex)>,
}

fn compile_terms(
    entries: &'static [(&'static str, &'static [&'static str])],
) -> Vec<CompiledTerms> {
    entries
        .iter()
        .map(|(name, terms)| CompiledTerms {
            name,
            terms: terms
                .iter()
                .map(|term| {
                    (
                        *term,
                        Regex::new(&format!(r"\b{}\b", regex::escape(term)))
                            .expect("valid term regex"),
                    )
                })
                .collect(),
        })
        .collect()
}

fn compile_words(words: &'static [&'static str]) -> Vec<Regex> {
    words
        .iter()
        .map(|word| Regex::new(&format!(r"\b{}\b", regex::escape(word))).expect("valid word regex"))
        .collect()
}

pub(super) static COARSE_NEGATIVE_RE: LazyLock<Vec<Regex>> =
    LazyLock::new(|| compile_words(COARSE_NEGATIVE));
pub(super) static COARSE_POSITIVE_RE: LazyLock<Vec<Regex>> =
    LazyLock::new(|| compile_words(COARSE_POSITIVE));
pub(super) static COARSE_CATEGORY_RE: LazyLock<Vec<CompiledTerms>> =
    LazyLock::new(|| compile_terms(COARSE_CATEGORIES));
pub(super) static COARSE_INTENT_RE: LazyLock<Vec<CompiledTerms>> =
    LazyLock::new(|| compile_terms(COARSE_INTENTS));

pub(super) static DETAIL_CATEGORY_RE: LazyLock<Vec<CompiledTerms>> =
    LazyLock::new(|| compile_terms(DETAIL_CATEGORIES));
pub(super) static DETAIL_INTENT_RE: LazyLock<Vec<CompiledTerms>> =
    LazyLock::new(|| compile_terms(DETAIL_INTENTS));

pub(super) static TECH_PATTERNS: LazyLock<Vec<(&'static str, Regex)>> = LazyLock::new(|| {
    [
        (
            "javascript_runtime_error",
            r"\b(?:typeerror|referenceerror|syntaxerror|rangeerror|uncaught)\b",
        ),
        (
            "undefined_reference",
            r"\b(?:undefined|not defined|is not defined)\b",
        ),
        (
            "http_5xx",
            r"\b5\d\d\b|\b(?:internal server error|server error)\b",
        ),
        (
            "http_4xx",
            r"\b4\d\d\b|\b(?:unauthorized|forbidden|not found)\b",
        ),
        ("timeout", r"\b(?:timeout|timed out|timing out)\b"),
        (
            "database_error",
            r"\b(?:database|sql|query|deadlock|constraint violation)\b",
        ),
        (
            "network_error",
            r"\b(?:network|connection refused|connection reset|dns)\b",
        ),
        (
            "performance_degradation",
            r"\b(?:slow|latency|takes \d+ ?(?:s|sec|seconds|ms)|too long|lag)\b",
        ),
    ]
    .into_iter()
    .map(|(name, pattern)| {
        (
            name,
            Regex::new(&format!("(?i){pattern}")).expect("valid technical regex"),
        )
    })
    .collect()
});

pub(super) static ERROR_TYPE_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\b(typeerror|referenceerror|syntaxerror|rangeerror)\b")
        .expect("valid error type regex")
});
pub(super) static COMPONENT_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"([a-z0-9_-]+)\.js(?::\d+)?").expect("valid component regex"));
pub(super) static OPERATION_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\b([a-zA-Z0-9_]+)\s+is not defined\b").expect("valid operation regex")
});
pub(super) static DIGITS_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\b\d+\b").expect("valid digits regex"));
pub(super) static HEX_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"0x[0-9a-f]+").expect("valid hex regex"));
pub(super) static KEYWORD_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"[\w-]+").expect("valid keyword regex"));

pub(super) fn any_match(patterns: &[Regex], text: &str) -> bool {
    patterns.iter().any(|pattern| pattern.is_match(text))
}

pub(super) fn first_match(compiled: &[CompiledTerms], text: &str) -> Option<&'static str> {
    compiled
        .iter()
        .find(|entry| {
            entry
                .terms
                .iter()
                .any(|(_, pattern)| pattern.is_match(text))
        })
        .map(|entry| entry.name)
}

fn term_score(terms: &[(&'static str, Regex)], text: &str) -> usize {
    terms
        .iter()
        .filter(|(_, pattern)| pattern.is_match(text))
        .map(|(term, _)| term.chars().count())
        .sum()
}

pub(super) fn best_by_score(compiled: &[CompiledTerms], text: &str) -> Option<&'static str> {
    let mut best: Option<(&'static str, usize)> = None;

    for entry in compiled {
        let score = term_score(&entry.terms, text);
        if score > 0 && best.map_or(true, |(_, best_score)| score > best_score) {
            best = Some((entry.name, score));
        }
    }

    best.map(|(name, _)| name)
}

pub(super) fn contains_any(text: &str, values: &[&str]) -> bool {
    values.iter().any(|value| text.contains(value))
}
