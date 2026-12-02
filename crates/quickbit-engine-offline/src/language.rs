//! Pure-Rust language detection.

use quickbit_engine::ports::LanguageDetector;
use whatlang::Lang;

/// Pure-Rust language detection for English, Portuguese, Spanish, and French.
#[derive(Debug, Clone, Copy, Default)]
pub struct WhatlangDetector;

impl LanguageDetector for WhatlangDetector {
    fn detect(&self, text: &str) -> Option<String> {
        let info = whatlang::detect(text)?;

        if !info.is_reliable() {
            return None;
        }

        match info.lang() {
            Lang::Eng => Some("en".to_string()),
            Lang::Por => Some("pt".to_string()),
            Lang::Spa => Some("es".to_string()),
            Lang::Fra => Some("fr".to_string()),
            _ => None,
        }
    }
}
