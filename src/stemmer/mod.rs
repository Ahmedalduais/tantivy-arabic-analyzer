//! Arabic stemming token filters for Tantivy.
//!
//! [`StemmerFilter`] is a [`TokenFilter`] that replaces each token's text with
//! its Arabic stem. It supports two algorithms selected by [`StemmerKind`]:
//!
//! - [`StemmerKind::Light`] (the default): a literal translation of Apache
//!   Lucene's `ArabicStemmer` (Apache-2.0). It performs one prefix pass over
//!   [`LIGHT_PREFIXES`] followed by one scan over [`LIGHT_SUFFIXES`], with
//!   Lucene's length rules; see [`light_stem`] and the [`light`] module.
//! - `StemmerKind::Snowball` (only with the optional `snowball` feature): the
//!   Arabic Snowball stemmer bundled by `tantivy-stemmers` (BSD-3-Clause),
//!   exposed as `snowball_stem` in the `snowball` module. It is more aggressive
//!   and groups more variants together, trading some precision for broader
//!   recall. It is never enabled by default and pulls no extra dependency
//!   unless the feature is turned on.
//!
//! Run the filter after [`NormalizationFilter`](crate::NormalizationFilter) so
//! diacritics and tatweel are already gone and letter forms are unified. The
//! filter never drops a token and never touches `offset_from`, `offset_to`,
//! `position`, or `position_length`; offsets keep pointing into the original
//! unstemmed text.
//!
//! The light stemmer is **not idempotent**: it removes at most one prefix and
//! scans the suffix table once, so `وبالكتاب` becomes `بالكتاب` in one pass
//! and `بالكتاب` becomes `كتاب` in a second pass. This matches Lucene.
//!
//! [`NormalizationFilter`]: crate::NormalizationFilter
//!
//! # Example
//!
//! ```
//! use tantivy::tokenizer::TextAnalyzer;
//! use tantivy_arabic_analyzer::{ArabicTokenizer, NormalizationFilter, StemmerFilter};
//! use tantivy_tokenizer_api::TokenStream;
//!
//! let mut analyzer = TextAnalyzer::builder(ArabicTokenizer::new())
//!     .filter(NormalizationFilter::default())
//!     .filter(StemmerFilter::default())
//!     .build();
//! let mut stream = analyzer.token_stream("والكتابُ في المكتبةِ");
//! let mut tokens = Vec::new();
//! while let Some(token) = stream.next() {
//!     tokens.push(token.text.clone());
//! }
//! assert_eq!(tokens, ["كتاب", "في", "مكتب"]);
//! ```

use std::mem;

use tantivy_tokenizer_api::{Token, TokenFilter, TokenStream, Tokenizer};

pub mod light;

#[cfg(feature = "snowball")]
pub mod snowball;

pub use light::{LIGHT_PREFIXES, LIGHT_SUFFIXES, light_stem};

#[cfg(feature = "snowball")]
pub use snowball::snowball_stem;

use light::light_stem_range;

#[cfg(feature = "snowball")]
use std::borrow::Cow;

/// Selects the stemming algorithm used by [`StemmerFilter`].
///
/// [`StemmerKind::Light`] is the default. The `Snowball` variant requires the
/// optional `snowball` feature; without it, only `Light` exists.
///
/// # Example
///
/// ```
/// use tantivy_arabic_analyzer::StemmerKind;
///
/// assert_eq!(StemmerKind::default(), StemmerKind::Light);
/// ```
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum StemmerKind {
    /// Light Arabic stemmer modeled on Lucene's `ArabicStemmer` (Apache-2.0).
    ///
    /// It removes at most one prefix and scans the suffix table once, keeping
    /// at least two characters. This is the default stemmer.
    ///
    /// # Example
    ///
    /// ```
    /// use tantivy_arabic_analyzer::StemmerKind;
    ///
    /// let kind = StemmerKind::Light;
    /// assert_eq!(kind, StemmerKind::default());
    /// ```
    #[default]
    Light,
    /// More aggressive Snowball Arabic stemmer (requires the `snowball`
    /// feature).
    ///
    /// It can shorten words further than [`StemmerKind::Light`] and groups
    /// more spelling variants together, improving recall at the cost of some
    /// precision. It is available only when the crate is built with the
    /// `snowball` feature.
    ///
    /// # Example
    ///
    /// ```
    /// use tantivy_arabic_analyzer::{StemmerFilter, StemmerKind};
    ///
    /// let filter = StemmerFilter::new().with_kind(StemmerKind::Snowball);
    /// assert_eq!(filter.kind(), StemmerKind::Snowball);
    /// ```
    #[cfg(feature = "snowball")]
    Snowball,
}

/// Token filter that replaces each token with its Arabic stem.
///
/// The algorithm is selected with [`StemmerKind`]: [`StemmerKind::Light`] by
/// default (a literal translation of Lucene's `ArabicStemmer`, Apache-2.0;
/// see the [`light`] module for the tables and length rules), or
/// `StemmerKind::Snowball` when the optional `snowball` feature is enabled.
///
/// The filter never drops tokens. Token text is replaced with the stem, while
/// `offset_from`, `offset_to`, `position`, and `position_length` are left
/// untouched, so offsets still point into the original text. Tokens that do
/// not match pass through unchanged.
///
/// # Example
///
/// ```
/// use tantivy::tokenizer::TextAnalyzer;
/// use tantivy_arabic_analyzer::{ArabicTokenizer, NormalizationFilter, StemmerFilter};
/// use tantivy_tokenizer_api::TokenStream;
///
/// let mut analyzer = TextAnalyzer::builder(ArabicTokenizer::new())
///     .filter(NormalizationFilter::default())
///     .filter(StemmerFilter::new())
///     .build();
/// let mut stream = analyzer.token_stream("المكتبات المدرسون المعلمات");
/// let mut tokens = Vec::new();
/// while let Some(token) = stream.next() {
///     tokens.push(token.text.clone());
/// }
/// assert_eq!(tokens, ["مكتب", "مدرس", "معلم"]);
/// ```
///
/// With the `snowball` feature, select Snowball with
/// `StemmerFilter::default().with_kind(StemmerKind::Snowball)`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StemmerFilter {
    kind: StemmerKind,
}

impl StemmerFilter {
    /// Creates a filter using the default [`StemmerKind::Light`] stemmer.
    /// This is the same as [`StemmerFilter::default`].
    ///
    /// # Example
    ///
    /// ```
    /// use tantivy_arabic_analyzer::{StemmerFilter, StemmerKind};
    ///
    /// let filter = StemmerFilter::new();
    /// assert_eq!(filter.kind(), StemmerKind::Light);
    /// ```
    pub const fn new() -> Self {
        Self {
            kind: StemmerKind::Light,
        }
    }

    /// Selects the stemming algorithm used by this filter.
    ///
    /// # Example
    ///
    /// ```
    /// use tantivy_arabic_analyzer::{StemmerFilter, StemmerKind};
    ///
    /// let filter = StemmerFilter::default().with_kind(StemmerKind::Light);
    /// assert_eq!(filter.kind(), StemmerKind::Light);
    /// ```
    pub const fn with_kind(mut self, kind: StemmerKind) -> Self {
        self.kind = kind;
        self
    }

    /// Returns the stemming algorithm used by this filter.
    ///
    /// # Example
    ///
    /// ```
    /// use tantivy_arabic_analyzer::{StemmerFilter, StemmerKind};
    ///
    /// assert_eq!(StemmerFilter::default().kind(), StemmerKind::Light);
    /// ```
    pub const fn kind(&self) -> StemmerKind {
        self.kind
    }
}

impl TokenFilter for StemmerFilter {
    type Tokenizer<T: Tokenizer> = StemmerTokenizer<T>;

    fn transform<T: Tokenizer>(self, tokenizer: T) -> Self::Tokenizer<T> {
        StemmerTokenizer {
            tokenizer,
            kind: self.kind,
            buffer: String::new(),
        }
    }
}

/// [`Tokenizer`] produced by applying [`StemmerFilter`] to another tokenizer.
///
/// # Example
///
/// ```
/// use tantivy_arabic_analyzer::{ArabicTokenizer, StemmerFilter};
/// use tantivy_tokenizer_api::{TokenFilter, TokenStream, Tokenizer};
///
/// let mut tokenizer = StemmerFilter::default().transform(ArabicTokenizer::new());
/// let mut stream = tokenizer.token_stream("المكتبات");
/// assert!(stream.advance());
/// assert_eq!(stream.token().text, "مكتب");
/// ```
#[derive(Clone, Debug)]
pub struct StemmerTokenizer<T> {
    tokenizer: T,
    kind: StemmerKind,
    buffer: String,
}

impl<T: Tokenizer> Tokenizer for StemmerTokenizer<T> {
    type TokenStream<'a> = StemmerTokenStream<'a, T::TokenStream<'a>>;

    fn token_stream<'a>(&'a mut self, text: &'a str) -> Self::TokenStream<'a> {
        self.buffer.clear();
        StemmerTokenStream {
            tail: self.tokenizer.token_stream(text),
            kind: self.kind,
            buffer: &mut self.buffer,
        }
    }
}

/// [`TokenStream`] produced by [`StemmerTokenizer`].
///
/// # Example
///
/// ```
/// use tantivy_arabic_analyzer::{ArabicTokenizer, StemmerFilter};
/// use tantivy_tokenizer_api::{TokenFilter, TokenStream, Tokenizer};
///
/// let mut tokenizer = StemmerFilter::default().transform(ArabicTokenizer::new());
/// let mut stream = tokenizer.token_stream("المكتبات");
/// assert!(stream.advance());
/// assert_eq!(stream.token().text, "مكتب");
/// ```
pub struct StemmerTokenStream<'a, T> {
    tail: T,
    kind: StemmerKind,
    buffer: &'a mut String,
}

impl<T: TokenStream> TokenStream for StemmerTokenStream<'_, T> {
    fn advance(&mut self) -> bool {
        if !self.tail.advance() {
            return false;
        }
        let token = self.tail.token_mut();
        match self.kind {
            StemmerKind::Light => {
                let range = light_stem_range(&token.text);
                if range.start == 0 && range.end == token.text.len() {
                    return true;
                }
                // Reuse one scratch buffer per tokenizer across tokens and
                // streams: copy the stem out of the token, then swap the two
                // allocations.
                self.buffer.clear();
                self.buffer.push_str(&token.text[range]);
                mem::swap(&mut token.text, self.buffer);
            }
            #[cfg(feature = "snowball")]
            StemmerKind::Snowball => match snowball_stem(&token.text) {
                Cow::Borrowed(stem) => {
                    if stem == token.text {
                        return true;
                    }
                    self.buffer.clear();
                    self.buffer.push_str(stem);
                    mem::swap(&mut token.text, self.buffer);
                }
                Cow::Owned(stem) => token.text = stem,
            },
        }
        true
    }

    fn token(&self) -> &Token {
        self.tail.token()
    }

    fn token_mut(&mut self) -> &mut Token {
        self.tail.token_mut()
    }
}

#[cfg(test)]
mod tests {
    use tantivy::tokenizer::TextAnalyzer;
    use tantivy_tokenizer_api::TokenStream;

    use super::{StemmerFilter, StemmerKind, light_stem};
    use crate::tokenizer::ArabicTokenizer;

    #[test]
    fn filter_defaults() {
        assert_eq!(StemmerFilter::default(), StemmerFilter::new());
        let filter: StemmerFilter = Default::default();
        assert_eq!(filter, StemmerFilter::new());
        assert_eq!(filter.kind(), StemmerKind::Light);
        assert_eq!(StemmerKind::default(), StemmerKind::Light);
        assert_eq!(
            StemmerFilter::new().with_kind(StemmerKind::Light),
            StemmerFilter::new()
        );
    }

    #[test]
    fn tokenizer_buffer_is_reused_across_streams() {
        let mut analyzer = TextAnalyzer::builder(ArabicTokenizer::new())
            .filter(StemmerFilter::default())
            .build();

        for (input, expected) in [
            ("الكتاب", "كتاب"),
            ("المكتبات", "مكتب"),
            ("وبالكتاب", "بالكتاب"),
            ("English", "English"),
            ("الكتاب", "كتاب"),
        ] {
            let mut stream = analyzer.token_stream(input);
            assert!(stream.advance());
            assert_eq!(stream.token().text, expected, "input {input}");
            assert!(!stream.advance());
        }
    }

    #[test]
    fn range_stays_within_utf8_boundaries() {
        for word in [
            "الكتاب",
            "وبالكتاب",
            "المكتبه",
            "مصطفى",
            "اللغة",
            "English",
            "1234",
            "",
        ] {
            let stem = light_stem(word);
            assert!(
                word.contains(stem),
                "stem {stem:?} must be a subslice of {word:?}"
            );
            assert!(stem.chars().count() >= 2 || word.chars().count() < 2);
        }
    }

    #[cfg(feature = "snowball")]
    #[test]
    fn snowball_kind_is_selectable_and_reused() {
        let filter = StemmerFilter::default().with_kind(StemmerKind::Snowball);
        assert_eq!(filter.kind(), StemmerKind::Snowball);
        assert_ne!(filter, StemmerFilter::default());

        let mut analyzer = TextAnalyzer::builder(ArabicTokenizer::new())
            .filter(filter)
            .build();
        for (input, expected) in [
            ("المكتبات", "مكتب"),
            ("English", "English"),
            ("المكتبات", "مكتب"),
        ] {
            let mut stream = analyzer.token_stream(input);
            assert!(stream.advance());
            assert_eq!(stream.token().text, expected, "input {input}");
            assert!(!stream.advance());
        }
    }
}
