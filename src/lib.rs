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
//! - [`NormalizationFilter`]: a Tantivy token filter that applies NFC, removes
//!   Arabic diacritics, the superscript alef, and tatweel, and applies
//!   configurable letter equivalences (alef forms, optional ta marbuta and
//!   alef maksura mappings, Arabic-Indic digits, and ASCII Latin case) while
//!   preserving byte offsets and dropping tokens that become empty. Ta marbuta
//!   (`ة`) and alef maksura (`ى`) are preserved by default because unifying
//!   them can corrupt meaning; both mappings are opt-in.
//! - [`StopWordFilter`]: a Tantivy token filter that drops tokens matching an
//!   embedded list of 442 normalized Arabic stop words ([`AR_STOPWORDS`]), the
//!   deduplicated union of normalized Lucene, curated, and ISO entries, with
//!   custom-list, default/ISO-list toggle, and whole-filter disable options.
//!   It is designed to run after [`NormalizationFilter`] and keeps offsets and
//!   positions of surviving tokens unchanged.
//!
//! Stemming and the assembled analyzer are planned for v0.1.0.
//!
//! # Example
//!
//! ```
//! use tantivy::tokenizer::TextAnalyzer;
//! use tantivy_arabic_analyzer::{ArabicTokenizer, NormalizationFilter, StopWordFilter};
//! use tantivy_tokenizer_api::TokenStream;
//!
//! let mut analyzer = TextAnalyzer::builder(ArabicTokenizer::new())
//!     .filter(NormalizationFilter::default())
//!     .filter(StopWordFilter::default())
//!     .build();
//! let mut stream = analyzer.token_stream("الْأَسْئِلَةُ في المَكْتَبَةِ");
//! let mut tokens = Vec::new();
//! while let Some(token) = stream.next() {
//!     tokens.push(token.text.clone());
//! }
//! assert_eq!(tokens, ["الاسئلة", "المكتبة"]);
//! ```
//!
//! [Tantivy]: https://github.com/quickwit-oss/tantivy

#![forbid(unsafe_code)]

pub mod normalize;
pub mod stopwords;
pub mod tokenizer;

pub use normalize::{NormalizationFilter, NormalizationTokenStream, NormalizationTokenizer};
pub use stopwords::{
    AR_STOPWORDS, ISO_AR_STOPWORDS, StopWordFilter, StopWordTokenStream, StopWordTokenizer,
};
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
