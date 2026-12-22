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
//! - [`NormalizationFilter`]: a Tantivy token filter that removes Arabic
//!   diacritics, the superscript alef, and tatweel from tokens while preserving
//!   byte offsets, and drops tokens that become empty.
//!
//! Letter unification, stop-word filtering, stemming, and the assembled
//! analyzer are planned for v0.1.0.
//!
//! # Example
//!
//! ```
//! use tantivy::tokenizer::TextAnalyzer;
//! use tantivy_arabic_analyzer::{ArabicTokenizer, NormalizationFilter};
//! use tantivy_tokenizer_api::TokenStream;
//!
//! let mut analyzer = TextAnalyzer::builder(ArabicTokenizer::new())
//!     .filter(NormalizationFilter::default())
//!     .build();
//! let mut stream = analyzer.token_stream("الكتابُ في المكتبةِ");
//! let mut tokens = Vec::new();
//! while let Some(token) = stream.next() {
//!     tokens.push(token.text.clone());
//! }
//! assert_eq!(tokens, ["الكتاب", "في", "المكتبة"]);
//! ```
//!
//! [Tantivy]: https://github.com/quickwit-oss/tantivy

#![forbid(unsafe_code)]

pub mod normalize;
pub mod tokenizer;

pub use normalize::{NormalizationFilter, NormalizationTokenStream, NormalizationTokenizer};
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
