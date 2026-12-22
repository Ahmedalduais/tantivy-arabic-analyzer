//! # tantivy-arabic-analyzer
//!
//! Arabic language analysis for [Tantivy]: tokenization that respects Arabic
//! diacritics, normalization, stop-word filtering, and stemming.
//!
//! Currently available:
//!
//! - [`ArabicTokenizer`]: splits Arabic and Latin text into tokens while keeping
//!   Arabic diacritics, tatweel, letters, and digits together according to the
//!   Arabic rule set.
//!
//! Normalization, stop-word filtering, stemming, and the assembled analyzer are
//! planned for v0.1.0.
//!
//! [Tantivy]: https://github.com/quickwit-oss/tantivy

#![forbid(unsafe_code)]

pub mod tokenizer;

pub use tokenizer::{ArabicTokenStream, ArabicTokenizer};

#[cfg(test)]
mod tests {
    #[test]
    fn smoke_dependencies() {
        // Core dependency resolves and links.
        let _ = std::mem::size_of::<tantivy_tokenizer_api::Token>();
        // Dev-dependency (Tantivy) resolves and links.
        let _ = std::any::type_name::<tantivy::Index>();
    }

    #[test]
    fn package_metadata() {
        assert_eq!(env!("CARGO_PKG_NAME"), "tantivy-arabic-analyzer");
        assert_eq!(env!("CARGO_PKG_VERSION"), "0.0.1");
    }
}
