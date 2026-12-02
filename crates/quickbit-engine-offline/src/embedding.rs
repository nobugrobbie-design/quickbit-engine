//! Deterministic, normalized bag-of-tokens embedding.

use std::sync::LazyLock;

use async_trait::async_trait;
use blake2::digest::{Update, VariableOutput};
use blake2::Blake2bVar;
use quickbit_engine::error::ProviderError;
use quickbit_engine::ports::EmbeddingProvider;
use regex::Regex;

const DEFAULT_DIMENSIONS: usize = 384;

const STOPWORDS: &[&str] = &[
    "the", "a", "an", "is", "are", "was", "were", "to", "of", "and", "or", "in", "on", "for", "at",
    "by", "with", "after", "before", "this", "that", "it", "as", "from", "be", "been", "being",
    "not", "no", "very", "too", "o", "os", "um", "uma", "de", "da", "do", "em", "para", "e", "ou",
    "com", "que", "é", "não", "na",
];

static CANONICAL_TOKEN_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"[a-zA-Z0-9áéíóúâêôãõçü]+").expect("valid canonical token regex"));

fn synonym(token: &str) -> &str {
    match token {
        "broken" | "breaks" | "break" | "broke" | "fails" | "failed" | "failing" | "fail"
        | "falhando" | "falha" | "falhou" | "quebrado" | "quebrou" | "erro" | "bad" | "ruim"
        | "crash" | "crashed" | "crashes" | "bug" | "error" | "errors" => "fail",
        "slow" | "lento" | "lenta" | "demorado" => "slow",
        "login" | "log" | "logging" | "logged" | "logar" | "entrar" | "signin" | "sign" => "login",
        "auth" | "authentication" | "authenticate" | "authorization" | "authorize" => "auth",
        "checkout" => "checkout",
        "carrinho" | "cart" => "cart",
        "pedido" | "order" => "order",
        "compra" | "purchase" => "purchase",
        "pagamento" | "payment" | "pagar" => "payment",
        "billing" => "billing",
        "fatura" | "invoice" => "invoice",
        "subscription" | "assinatura" => "subscription",
        "feio" | "feia" | "ugly" | "botao" | "botão" | "button" | "layout" | "design" => "ui",
        other => other,
    }
}

fn canonical_tokens(text: &str) -> Vec<String> {
    let lowered = text.to_lowercase();
    let mut tokens = Vec::new();

    for found in CANONICAL_TOKEN_RE.find_iter(&lowered) {
        let token = found.as_str();

        if token.chars().count() > 2 && !STOPWORDS.contains(&token) {
            tokens.push(synonym(token).to_string());
        }
    }

    tokens
}

fn hash_embed(text: &str, dimensions: usize) -> Vec<f32> {
    let dimensions = dimensions.max(1);
    let mut vector = vec![0.0_f32; dimensions];

    for token in canonical_tokens(text) {
        let mut hasher = match Blake2bVar::new(16) {
            Ok(hasher) => hasher,
            Err(_) => continue,
        };

        hasher.update(token.as_bytes());

        let mut digest = [0_u8; 16];
        if hasher.finalize_variable(&mut digest).is_err() {
            continue;
        }

        let index =
            u32::from_be_bytes([digest[0], digest[1], digest[2], digest[3]]) as usize % dimensions;
        let sign = if digest[4] % 2 == 1 { 1.0 } else { -1.0 };
        let weight = 1.0 + f32::from(digest[5]) / 255.0;

        vector[index] += sign * weight;
    }

    let norm = vector.iter().map(|value| value * value).sum::<f32>().sqrt();

    if norm > 0.0 {
        for value in &mut vector {
            *value /= norm;
        }
    }

    vector
}

/// Deterministic embedding that needs no model and no network.
///
/// It is not a semantic model: it exists so the engine can run offline, in
/// tests, and in CI. Production hosts should plug a real embedding provider.
#[derive(Debug, Clone)]
pub struct HashEmbedding {
    dimensions: usize,
}

impl HashEmbedding {
    pub fn new(dimensions: usize) -> Self {
        Self {
            dimensions: dimensions.max(1),
        }
    }
}

impl Default for HashEmbedding {
    fn default() -> Self {
        Self::new(DEFAULT_DIMENSIONS)
    }
}

#[async_trait]
impl EmbeddingProvider for HashEmbedding {
    async fn embed(&self, text: &str) -> Result<Vec<f32>, ProviderError> {
        Ok(hash_embed(text, self.dimensions))
    }

    fn dimensions(&self) -> usize {
        self.dimensions
    }
}
