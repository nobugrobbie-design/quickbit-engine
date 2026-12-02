/// Language detection port.
///
/// Returning `None` means "unknown". The offline adapter uses a pure-Rust
/// detector, so no network or model download is required.
pub trait LanguageDetector: Send + Sync {
    fn detect(&self, text: &str) -> Option<String>;
}
