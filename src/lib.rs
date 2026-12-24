//! # tantivy-arabic-analyzer
//!
//! Arabic language analysis for [Tantivy]: tokenization that respects Arabic
//! diacritics, normalization, stop-word filtering, light stemming, and an
//! assembled analyzer ready to register with Tantivy.
//!
//! Currently available:
//!
//! - [`ArabicAnalyzer`]: the assembled analyzer combining
//!   [`ArabicTokenizer`] → [`NormalizationFilter`] → [`StopWordFilter`] →
//!   [`StemmerFilter`] in that fixed order. It implements
//!   [`Tokenizer`](tantivy_tokenizer_api::Tokenizer), is
//!   `Clone + Send + Sync + 'static`, and can be registered with Tantivy using
//!   `index.tokenizers().register("arabic", analyzer)`. The primary entry point
//!   is [`ArabicAnalyzer::new`], which takes a public [`ArabicAnalyzerConfig`]
//!   directly (`ArabicAnalyzer::new(ArabicAnalyzerConfig::default())`).
//!   [`ArabicAnalyzerConfig::arabic_search`] is the default preset, with
//!   [`ArabicAnalyzerConfig::lucene_compatible`] and
//!   [`ArabicAnalyzerConfig::minimal`] also available.
//! - [`ArabicAnalyzerBuilder`]: optional chainable configuration of
//!   normalization options, stop-word lists, and the stemmer;
//!   [`ArabicAnalyzerConfig`] holds the presets and explicit settings.
//! - [`ArabicTokenizer`]: splits Arabic and Latin text into tokens while keeping
//!   Arabic diacritics, tatweel, letters, and digits together according to the
//!   Arabic rule set.
//! - [`NormalizationFilter`]: a Tantivy token filter that applies NFC, removes
//!   Arabic diacritics, the superscript alef, and tatweel, and applies
//!   configurable letter equivalences (alef forms, optional ta marbuta and
//!   alef maksura mappings, Arabic-Indic digits, and ASCII Latin case) while
//!   preserving byte offsets and dropping tokens that become empty. Ta marbuta
//!   (`ة`) and alef maksura (`ى`) are preserved by default because unifying
//!   them can corrupt meaning; both mappings are opt-in. The bundled
//!   `arabic_search` and `lucene_compatible` presets enable all seven options
//!   to match the data-package reference vectors.
//! - [`StopWordFilter`]: a Tantivy token filter that drops tokens matching an
//!   embedded list of 442 normalized Arabic stop words ([`AR_STOPWORDS`]), the
//!   deduplicated union of normalized Lucene, curated, and ISO entries, with
//!   custom-list, default/ISO-list toggle, and whole-filter disable options.
//!   It is designed to run after [`NormalizationFilter`] and keeps offsets and
//!   positions of surviving tokens unchanged. The 88-word normalized Lucene
//!   list is exported as [`LUCENE_AR_STOPWORDS`] and used by the
//!   `lucene_compatible` preset.
//! - [`StemmerFilter`] / [`light_stem`]: a light Arabic stemmer that is a
//!   literal translation of Apache Lucene's `ArabicStemmer` (Apache-2.0). One
//!   prefix pass over [`LIGHT_PREFIXES`] and one scan over [`LIGHT_SUFFIXES`]
//!   with Lucene's length rules. It runs on normalized tokens, keeps offsets
//!   and positions untouched, never drops a token, and is not idempotent
//!   (for example `وبالكتاب` → `بالكتاب` in one pass).
//! - [`StemmerKind`] and, with the optional `snowball` feature, the more
//!   aggressive Snowball Arabic stemmer (`snowball_stem` and
//!   `StemmerKind::Snowball`). The default build uses the light stemmer and
//!   does not pull in the Snowball dependency.
//!
//! # Unicode encoding policy
//!
//! All APIs take Rust `&str` (valid UTF-8), and every stage handles arbitrary
//! Unicode without panicking (empty input, whitespace, combining marks,
//! symbols, emoji, ZWJ/ZWNJ, and control characters); see
//! `tests/edge_cases.rs` and its `proptest` properties. With normalization
//! enabled, [`NormalizationFilter`] applies **NFC** once per token before
//! filtering and never applies **NFKC** or NFKD, because compatibility
//! decomposition changes meaning and can change token boundaries (for example
//! `U+FDF2` → `الله`, `U+00B2` → `2`, `U+00BD` → `1⁄2`). Pass NFC UTF-8 text;
//! fold compatibility forms yourself before indexing and querying if needed.
//! Normalization is idempotent on all golden vectors and in the property
//! tests, apart from two documented NFC-once boundary classes (conflicting
//! combining hamza marks, and kept harakat reordered after tatweel removal);
//! stemming is intentionally not idempotent. See [`NormalizationFilter`] for
//! details.
//!
//! # Example
//!
//! ```
//! use tantivy::schema::{Schema, TextFieldIndexing, TextOptions};
//! use tantivy::Index;
//! use tantivy_arabic_analyzer::{ArabicAnalyzer, ArabicAnalyzerConfig};
//! use tantivy_tokenizer_api::TokenStream;
//!
//! let mut analyzer = ArabicAnalyzer::new(ArabicAnalyzerConfig::default());
//! let tokens = {
//!     let mut stream = analyzer.token_stream("والكتابُ في المكتبةِ");
//!     let mut tokens = Vec::new();
//!     while let Some(token) = stream.next() {
//!         tokens.push(token.text.clone());
//!     }
//!     tokens
//! };
//! assert_eq!(tokens, ["كتاب", "مكتب"]);
//!
//! // Register the analyzer with Tantivy under the name "arabic".
//! let mut schema_builder = Schema::builder();
//! let _text = schema_builder.add_text_field(
//!     "text",
//!     TextOptions::default()
//!         .set_indexing_options(TextFieldIndexing::default().set_tokenizer("arabic")),
//! );
//! let index = Index::create_in_ram(schema_builder.build());
//! index
//!     .tokenizers()
//!     .register("arabic", ArabicAnalyzer::new(ArabicAnalyzerConfig::default()));
//! ```
//!
//! [Tantivy]: https://github.com/quickwit-oss/tantivy

#![forbid(unsafe_code)]
#![deny(missing_docs)]

pub mod analyzer;
pub mod config;
pub mod normalize;
pub mod stemmer;
pub mod stopwords;
pub mod tokenizer;

pub use analyzer::{ArabicAnalyzer, ArabicAnalyzerBuilder};
pub use config::ArabicAnalyzerConfig;
pub use normalize::{NormalizationFilter, NormalizationTokenStream, NormalizationTokenizer};
#[cfg(feature = "snowball")]
pub use stemmer::snowball_stem;
pub use stemmer::{
    LIGHT_PREFIXES, LIGHT_SUFFIXES, StemmerFilter, StemmerKind, StemmerTokenStream,
    StemmerTokenizer, light_stem,
};
pub use stopwords::{
    AR_STOPWORDS, ISO_AR_STOPWORDS, LUCENE_AR_STOPWORDS, StopWordFilter, StopWordTokenStream,
    StopWordTokenizer,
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
        assert_eq!(env!("CARGO_PKG_VERSION"), "0.1.0");
    }
}
