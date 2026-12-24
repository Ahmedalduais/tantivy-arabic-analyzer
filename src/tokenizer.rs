//! Arabic-aware tokenizer for Tantivy.
//!
//! # Example
//!
//! ```
//! use tantivy_arabic_analyzer::ArabicTokenizer;
//! use tantivy_tokenizer_api::{TokenStream, Tokenizer};
//!
//! let mut tokenizer = ArabicTokenizer::new();
//! let mut stream = tokenizer.token_stream("الكتابُ في المكتبةِ");
//! let mut tokens = Vec::new();
//! while let Some(token) = stream.next() {
//!     tokens.push(token.text.clone());
//! }
//! assert_eq!(tokens, ["الكتابُ", "في", "المكتبةِ"]);
//! ```

use std::str::CharIndices;

use tantivy_tokenizer_api::{Token, TokenStream, Tokenizer};

/// Tatweel (Arabic letter elongation), kept inside tokens and removed later by
/// normalization.
const TATWEEL: char = '\u{0640}';

/// Tokenizer that splits Arabic and Latin text into word tokens.
///
/// A token is a maximal run of characters that are:
///
/// - alphanumeric (`char::is_alphanumeric()`), which includes Arabic and Latin
///   letters and Latin, Arabic-Indic (`٠`–`٩`), and Extended Arabic-Indic
///   (`۰`–`۹`) digits;
/// - tatweel (`U+0640`);
/// - Arabic combining marks (`U+064B`–`U+065F`), including the superscript alef
///   (`U+0670`).
///
/// Every other character is a delimiter and is discarded: whitespace, control
/// characters, Arabic and Latin punctuation, symbols and emoji, ZWJ and ZWNJ,
/// underscore, and non-Arabic combining marks such as `U+0301`.
///
/// Tokens are never empty, and no non-empty token is dropped. `offset_from` and
/// `offset_to` are byte offsets into the original text, so
/// `&text[token.offset_from..token.offset_to] == token.text`. `position` starts
/// at `0` and increases by one for each token.
///
/// Keeping the diacritics inside the token lets later filters apply NFC (for
/// example to recompose a decomposed hamza) before removing the marks that are
/// not needed for search.
///
/// The rule table lives in `data/lexicon/tokenizer-rules.tsv`.
///
/// # Example
///
/// ```
/// use tantivy_arabic_analyzer::ArabicTokenizer;
/// use tantivy_tokenizer_api::{TokenStream, Tokenizer};
///
/// let mut tokenizer = ArabicTokenizer::new();
/// let mut stream = tokenizer.token_stream("الكتابُ في المكتبةِ");
/// let mut tokens = Vec::new();
/// while let Some(token) = stream.next() {
///     tokens.push(token.text.clone());
/// }
/// assert_eq!(tokens, ["الكتابُ", "في", "المكتبةِ"]);
/// ```
#[derive(Clone, Debug, Default)]
pub struct ArabicTokenizer {
    token: Token,
}

impl ArabicTokenizer {
    /// Creates a new [`ArabicTokenizer`].
    ///
    /// # Example
    ///
    /// ```
    /// use tantivy_arabic_analyzer::ArabicTokenizer;
    /// use tantivy_tokenizer_api::{TokenStream, Tokenizer};
    ///
    /// let mut tokenizer = ArabicTokenizer::new();
    /// let mut stream = tokenizer.token_stream("الكتابُ");
    /// assert!(stream.advance());
    /// assert_eq!(stream.token().text, "الكتابُ");
    /// ```
    pub fn new() -> Self {
        Self::default()
    }
}

/// Token stream produced by [`ArabicTokenizer`].
///
/// # Example
///
/// ```
/// use tantivy_arabic_analyzer::ArabicTokenizer;
/// use tantivy_tokenizer_api::{TokenStream, Tokenizer};
///
/// let mut tokenizer = ArabicTokenizer::new();
/// let mut stream = tokenizer.token_stream("الكتابُ في المكتبةِ");
/// assert!(stream.advance());
/// assert_eq!(stream.token().text, "الكتابُ");
/// ```
pub struct ArabicTokenStream<'a> {
    text: &'a str,
    chars: CharIndices<'a>,
    token: &'a mut Token,
}

impl Tokenizer for ArabicTokenizer {
    type TokenStream<'a> = ArabicTokenStream<'a>;

    fn token_stream<'a>(&'a mut self, text: &'a str) -> Self::TokenStream<'a> {
        self.token.reset();
        ArabicTokenStream {
            text,
            chars: text.char_indices(),
            token: &mut self.token,
        }
    }
}

impl ArabicTokenStream<'_> {
    /// Consumes characters up to (and including) the next delimiter and returns
    /// the byte offset where the token ends.
    fn search_token_end(&mut self) -> usize {
        self.chars
            .find(|(_, c)| !is_word_char(*c))
            .map_or(self.text.len(), |(offset, _)| offset)
    }
}

impl TokenStream for ArabicTokenStream<'_> {
    fn advance(&mut self) -> bool {
        self.token.text.clear();
        self.token.position = self.token.position.wrapping_add(1);
        while let Some((offset_from, c)) = self.chars.next() {
            if is_word_char(c) {
                let offset_to = self.search_token_end();
                self.token.offset_from = offset_from;
                self.token.offset_to = offset_to;
                self.token.text.push_str(&self.text[offset_from..offset_to]);
                return true;
            }
        }
        false
    }

    fn token(&self) -> &Token {
        self.token
    }

    fn token_mut(&mut self) -> &mut Token {
        self.token
    }
}

/// Returns `true` when `c` belongs inside a token rather than acting as a
/// delimiter.
///
/// The Arabic marks are listed explicitly even though current Unicode data marks
/// them as alphabetic, so the Arabic rule set stays visible and stable.
fn is_word_char(c: char) -> bool {
    c.is_alphanumeric() || c == TATWEEL || matches!(c, '\u{064B}'..='\u{065F}' | '\u{0670}')
}

#[cfg(test)]
mod tests {
    use super::is_word_char;

    #[test]
    fn word_char_boundaries() {
        for code in 0x064B..=0x065F {
            let c = char::from_u32(code).expect("valid Arabic combining mark");
            assert!(is_word_char(c), "expected word char: U+{code:04X}");
        }

        let word_chars = [
            'a', 'Z', '0', '9', 'ا', 'ب', 'ة', 'ى', 'ٱ', '١', '٩', '۱', '۹', '\u{0640}',
            '\u{0670}', '\u{0660}', '\u{06F0}',
        ];
        for c in word_chars {
            assert!(is_word_char(c), "expected word char: U+{:04X}", c as u32);
        }

        let delimiters = [
            ' ', '\t', '\n', '\r', '\u{00A0}', '_', '-', '.', ',', '!', '،', '؛', '؟', '»', '«',
            '\u{066A}', '\u{066B}', '\u{066C}', '\u{066D}', '\u{200C}', '\u{200D}', '\u{0301}',
            '😀', '🚀', '—',
        ];
        for c in delimiters {
            assert!(!is_word_char(c), "expected delimiter: U+{:04X}", c as u32);
        }
    }
}
