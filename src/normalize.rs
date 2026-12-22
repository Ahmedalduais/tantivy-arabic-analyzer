//! Token normalization for Arabic text.
//!
//! [`NormalizationFilter`] is a [`TokenFilter`] that rewrites token text while
//! leaving `offset_from`, `offset_to`, `position`, and `position_length`
//! untouched, so offsets keep pointing into the original text.
//!
//! This stage removes Arabic diacritics, the superscript alef, and tatweel.
//! Letter unifications (alef, ta marbuta, alef maksura, digits, Latin case)
//! and NFC recomposition are added in the next stage.

use std::mem;

use tantivy_tokenizer_api::{Token, TokenFilter, TokenStream, Tokenizer};

/// Tatweel (Arabic letter elongation), `U+0640`.
const TATWEEL: char = '\u{0640}';

/// Filter that removes Arabic diacritics and tatweel from each token.
///
/// By default both steps are enabled:
///
/// - **Diacritics** (`strip_diacritics`): removes the harakat `U+064B`–`U+0652`
///   (fathatan through sukun) and the superscript alef `U+0670`. The marks
///   `U+0653`–`U+065F` are kept so that the later NFC step can recompose
///   decomposed hamza and madda forms.
/// - **Tatweel** (`strip_tatweel`): removes `U+0640`.
///
/// Offsets, `position`, and `position_length` are never modified by this
/// filter. When a token becomes empty after removal (for example `"ـ"` or
/// `"َُِ"`), it is dropped from the stream; positions of the surviving tokens
/// are not renumbered, so they stay aligned with the original token stream
/// (the same convention Tantivy's `StopWordFilter` follows).
///
/// # Example
///
/// ```
/// use tantivy::tokenizer::TextAnalyzer;
/// use tantivy_arabic_analyzer::{ArabicTokenizer, NormalizationFilter};
/// use tantivy_tokenizer_api::TokenStream;
///
/// let mut analyzer = TextAnalyzer::builder(ArabicTokenizer::new())
///     .filter(NormalizationFilter::default())
///     .build();
/// let mut stream = analyzer.token_stream("الكتابُ في المكتبةِ");
/// let mut tokens = Vec::new();
/// while let Some(token) = stream.next() {
///     tokens.push(token.text.clone());
/// }
/// assert_eq!(tokens, ["الكتاب", "في", "المكتبة"]);
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NormalizationFilter {
    strip_diacritics: bool,
    strip_tatweel: bool,
}

impl Default for NormalizationFilter {
    fn default() -> Self {
        Self {
            strip_diacritics: true,
            strip_tatweel: true,
        }
    }
}

impl NormalizationFilter {
    /// Creates a filter with every normalization step enabled.
    ///
    /// This is the same as [`NormalizationFilter::default`].
    pub fn new() -> Self {
        Self::default()
    }

    /// Enables or disables removal of Arabic diacritics (`U+064B`–`U+0652`
    /// and the superscript alef `U+0670`).
    pub fn strip_diacritics(mut self, enabled: bool) -> Self {
        self.strip_diacritics = enabled;
        self
    }

    /// Enables or disables removal of tatweel (`U+0640`).
    pub fn strip_tatweel(mut self, enabled: bool) -> Self {
        self.strip_tatweel = enabled;
        self
    }

    /// Returns `true` when diacritics removal is enabled.
    pub fn strips_diacritics(&self) -> bool {
        self.strip_diacritics
    }

    /// Returns `true` when tatweel removal is enabled.
    pub fn strips_tatweel(&self) -> bool {
        self.strip_tatweel
    }
}

impl TokenFilter for NormalizationFilter {
    type Tokenizer<T: Tokenizer> = NormalizationTokenizer<T>;

    fn transform<T: Tokenizer>(self, tokenizer: T) -> Self::Tokenizer<T> {
        NormalizationTokenizer {
            tokenizer,
            filter: self,
            buffer: String::new(),
        }
    }
}

/// [`Tokenizer`] produced by applying [`NormalizationFilter`] to another
/// tokenizer.
#[derive(Clone, Debug)]
pub struct NormalizationTokenizer<T> {
    tokenizer: T,
    filter: NormalizationFilter,
    buffer: String,
}

impl<T: Tokenizer> Tokenizer for NormalizationTokenizer<T> {
    type TokenStream<'a> = NormalizationTokenStream<'a, T::TokenStream<'a>>;

    fn token_stream<'a>(&'a mut self, text: &'a str) -> Self::TokenStream<'a> {
        self.buffer.clear();
        NormalizationTokenStream {
            tail: self.tokenizer.token_stream(text),
            filter: &self.filter,
            buffer: &mut self.buffer,
        }
    }
}

/// [`TokenStream`] produced by [`NormalizationTokenizer`].
pub struct NormalizationTokenStream<'a, T> {
    tail: T,
    filter: &'a NormalizationFilter,
    buffer: &'a mut String,
}

impl<T: TokenStream> TokenStream for NormalizationTokenStream<'_, T> {
    fn advance(&mut self) -> bool {
        while self.tail.advance() {
            let token = self.tail.token_mut();
            normalize_into(&token.text, self.filter, self.buffer);
            if self.buffer.is_empty() {
                continue;
            }
            mem::swap(&mut token.text, self.buffer);
            return true;
        }
        false
    }

    fn token(&self) -> &Token {
        self.tail.token()
    }

    fn token_mut(&mut self) -> &mut Token {
        self.tail.token_mut()
    }
}

/// Returns `true` for characters removed by `strip_diacritics`: the Arabic
/// harakat `U+064B`–`U+0652` and the superscript alef `U+0670`.
fn is_stripped_diacritic(c: char) -> bool {
    matches!(c, '\u{064B}'..='\u{0652}' | '\u{0670}')
}

/// Writes the normalized form of `input` into `out`, replacing any previous
/// content of `out`.
fn normalize_into(input: &str, filter: &NormalizationFilter, out: &mut String) {
    out.clear();
    if !filter.strip_diacritics && !filter.strip_tatweel {
        out.push_str(input);
        return;
    }
    out.reserve(input.len());
    for c in input.chars() {
        let strip = (filter.strip_diacritics && is_stripped_diacritic(c))
            || (filter.strip_tatweel && c == TATWEEL);
        if !strip {
            out.push(c);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{NormalizationFilter, is_stripped_diacritic};

    #[test]
    fn stripped_diacritic_boundaries() {
        for code in 0x064B..=0x0652 {
            let c = char::from_u32(code).expect("valid Arabic haraka code point");
            assert!(
                is_stripped_diacritic(c),
                "expected stripped diacritic: U+{code:04X}"
            );
        }
        assert!(is_stripped_diacritic('\u{0670}'));

        // U+0653..=U+065F stay in the token until NFC recomposes them later.
        for code in 0x0653..=0x065F {
            let c = char::from_u32(code).expect("valid Arabic mark code point");
            assert!(
                !is_stripped_diacritic(c),
                "expected kept mark: U+{code:04X}"
            );
        }

        for c in ['ـ', 'ا', 'a', '0', '٠', ' ', '\u{200C}'] {
            assert!(
                !is_stripped_diacritic(c),
                "expected non-stripped character: U+{:04X}",
                c as u32
            );
        }
    }

    #[test]
    fn default_filter_enables_both_steps() {
        let filter = NormalizationFilter::default();
        assert_eq!(filter, NormalizationFilter::new());
        assert!(filter.strips_diacritics());
        assert!(filter.strips_tatweel());
        assert!(!filter.clone().strip_diacritics(false).strips_diacritics());
        assert!(filter.clone().strip_diacritics(false).strips_tatweel());
        assert!(filter.clone().strip_tatweel(false).strips_diacritics());
        assert!(!filter.strip_tatweel(false).strips_tatweel());
    }
}
