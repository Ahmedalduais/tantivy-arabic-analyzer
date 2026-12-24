//! Token normalization for Arabic text.
//!
//! [`NormalizationFilter`] is a [`TokenFilter`] that rewrites token text while
//! leaving `offset_from`, `offset_to`, `position`, and `position_length`
//! untouched, so offsets keep pointing into the original text.
//!
//! Every token goes through NFC recomposition first, then configurable
//! removal of diacritics and tatweel, then configurable equivalences for
//! alef forms, ta marbuta, alef maksura, Latin case, and digits.
//!
//! Ta marbuta (`ة`) and alef maksura (`ى`) are **not** unified by default:
//! mapping `ة` to `ه` or `ى` to `ي` can blur semantically different words.
//! Both mappings remain available as opt-in options.
//!
//! # Encoding policy
//!
//! Tokens are valid UTF-8. Only **NFC** recomposition is applied (once per
//! token before the other steps); **NFKC** and NFKD are deliberately never
//! used, because compatibility decomposition changes meaning and can change
//! token boundaries: `U+FDF2` (﷽) would expand to `الله`, `U+00B2` (`²`)
//! would become `2`, and `U+00BD` (`½`) would split into two tokens. Callers
//! should pass NFC text and fold compatibility forms themselves if needed.
//!
//! Output is idempotent on ordinary text and all golden vectors. Because NFC
//! runs once, two pathological classes are documented exceptions: a composed
//! hamza letter followed by a conflicting combining hamza (`أ` + `U+0655`),
//! and keeping diacritics while stripping tatweel between out-of-order
//! harakat (`U+064F` + tatweel + `U+064B`).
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
//! let mut stream = analyzer.token_stream("الْأَسْئِلَةُ في المَكْتَبَةِ");
//! let mut tokens = Vec::new();
//! while let Some(token) = stream.next() {
//!     tokens.push(token.text.clone());
//! }
//! assert_eq!(tokens, ["الاسئلة", "في", "المكتبة"]);
//! ```

use std::mem;

use tantivy_tokenizer_api::{Token, TokenFilter, TokenStream, Tokenizer};
use unicode_normalization::{IsNormalized, UnicodeNormalization, is_nfc_quick};

/// Tatweel (Arabic letter elongation), `U+0640`.
const TATWEEL: char = '\u{0640}';
/// Plain alef, `U+0627`.
const ALEF: char = '\u{0627}';
/// Alef with madda above, `U+0622`.
const ALEF_WITH_MADDA: char = '\u{0622}';
/// Alef with hamza above, `U+0623`.
const ALEF_WITH_HAMZA_ABOVE: char = '\u{0623}';
/// Alef with hamza below, `U+0625`.
const ALEF_WITH_HAMZA_BELOW: char = '\u{0625}';
/// Alef wasla, `U+0671`.
const ALEF_WASLA: char = '\u{0671}';
/// Alef maksura, `U+0649`.
const ALEF_MAKSURA: char = '\u{0649}';
/// Yeh, `U+064A`.
const YEH: char = '\u{064A}';
/// Teh marbuta, `U+0629`.
const TEH_MARBUTA: char = '\u{0629}';
/// Heh, `U+0647`.
const HEH: char = '\u{0647}';

/// Filter that normalizes each token: NFC recomposition, optional removal of
/// diacritics and tatweel, and optional letter equivalences.
///
/// The pipeline runs in this order on every token:
///
/// 1. **NFC recomposition** (always on): decomposed hamza and madda forms such
///    as `ا` + `U+0654` become precomposed letters (`أ`) before any removal or
///    mapping.
/// 2. **Diacritics** (`strip_diacritics`, default `true`): removes the harakat
///    `U+064B`–`U+0652` (fathatan through sukun) and the superscript alef
///    `U+0670`. Other marks (`U+0653`–`U+065F`) that NFC could not recompose
///    are kept.
/// 3. **Tatweel** (`strip_tatweel`, default `true`): removes `U+0640`.
/// 4. **Alef** (`normalize_alef`, default `true`): maps `آ`, `أ`, `إ`, and
///    `ٱ` to plain alef `ا`.
/// 5. **Ta marbuta** (`normalize_ta_marbuta`, default `false`): optionally
///    maps `ة` to `ه`. Off by default because it can blur different words.
/// 6. **Alef maksura** (`normalize_alef_maksura`, default `false`): optionally
///    maps `ى` to `ي`. Off by default because it can blur different words.
/// 7. **Latin case** (`lowercase_latin`, default `true`): maps ASCII `A`–`Z`
///    to `a`–`z`.
/// 8. **Digits** (`normalize_digits`, default `true`): maps Arabic-Indic
///    `٠`–`٩` (`U+0660`–`U+0669`) and Extended Arabic-Indic `۰`–`۹`
///    (`U+06F0`–`U+06F9`) to ASCII `0`–`9`.
///
/// Hamza carriers `ؤ` (`U+0624`), `ئ` (`U+0626`), and `ء` (`U+0621`) are
/// intentionally left unchanged, matching Lucene's `ArabicNormalizer`.
///
/// # Encoding policy
///
/// Only NFC is applied, once per token before the steps above. NFKC and NFKD
/// are never applied: compatibility decomposition changes meaning and token
/// boundaries (for example `U+FDF2` → `الله`, `U+00B2` → `2`, `U+00BD` →
/// `1⁄2`). Because NFC is not re-run after filtering, two pathological inputs
/// are not idempotent: a composed hamza letter followed by a conflicting
/// combining hamza (`أ` + `U+0655` normalizes to `ا` + `U+0654`, and to `ا`
/// on a second pass), and keeping diacritics while stripping tatweel when the
/// tatweel separates out-of-order harakat (`U+064F` + tatweel + `U+064B`).
/// Ordinary NFC text, including every golden vector, is idempotent.
///
/// `NormalizationFilter::default()` therefore enables `strip_diacritics`,
/// `strip_tatweel`, `normalize_alef`, `lowercase_latin`, and
/// `normalize_digits`, and leaves ta marbuta and alef maksura untouched. Enable
/// the two opt-in mappings with `.normalize_ta_marbuta(true)` and
/// `.normalize_alef_maksura(true)` for Lucene-style normalization; the golden
/// data in `data/` uses that all-options-enabled reference configuration.
///
/// Offsets, `position`, and `position_length` are never modified by this
/// filter. When a token becomes empty after normalization (for example
/// `"ـ"` or `"َُِ"`), it is dropped from the stream; positions of the
/// surviving tokens are not renumbered, so they stay aligned with the original
/// token stream (the same convention Tantivy's `StopWordFilter` follows).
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
/// let mut stream = analyzer.token_stream("الْأَسْئِلَةُ في المَكْتَبَةِ");
/// let mut tokens = Vec::new();
/// while let Some(token) = stream.next() {
///     tokens.push(token.text.clone());
/// }
/// assert_eq!(tokens, ["الاسئلة", "في", "المكتبة"]);
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NormalizationFilter {
    strip_diacritics: bool,
    strip_tatweel: bool,
    normalize_alef: bool,
    normalize_ta_marbuta: bool,
    normalize_alef_maksura: bool,
    lowercase_latin: bool,
    normalize_digits: bool,
}

impl Default for NormalizationFilter {
    fn default() -> Self {
        Self {
            strip_diacritics: true,
            strip_tatweel: true,
            normalize_alef: true,
            normalize_ta_marbuta: false,
            normalize_alef_maksura: false,
            lowercase_latin: true,
            normalize_digits: true,
        }
    }
}

impl NormalizationFilter {
    /// Creates a filter with the default options: NFC, diacritics and tatweel
    /// removal, alef unification, Latin lowercasing, and digit folding. Ta
    /// marbuta and alef maksura stay unchanged unless enabled explicitly.
    ///
    /// This is the same as [`NormalizationFilter::default`].
    ///
    /// # Example
    ///
    /// ```
    /// use tantivy_arabic_analyzer::NormalizationFilter;
    ///
    /// let filter = NormalizationFilter::new();
    /// assert!(filter.strips_diacritics());
    /// assert!(!filter.normalizes_ta_marbuta());
    /// ```
    pub fn new() -> Self {
        Self::default()
    }

    /// Enables or disables removal of Arabic diacritics (`U+064B`–`U+0652`
    /// and the superscript alef `U+0670`).
    ///
    /// # Example
    ///
    /// ```
    /// use tantivy_arabic_analyzer::NormalizationFilter;
    ///
    /// let filter = NormalizationFilter::default().strip_diacritics(false);
    /// assert!(!filter.strips_diacritics());
    /// ```
    pub fn strip_diacritics(mut self, enabled: bool) -> Self {
        self.strip_diacritics = enabled;
        self
    }

    /// Enables or disables removal of tatweel (`U+0640`).
    ///
    /// # Example
    ///
    /// ```
    /// use tantivy_arabic_analyzer::NormalizationFilter;
    ///
    /// let filter = NormalizationFilter::default().strip_tatweel(false);
    /// assert!(!filter.strips_tatweel());
    /// ```
    pub fn strip_tatweel(mut self, enabled: bool) -> Self {
        self.strip_tatweel = enabled;
        self
    }

    /// Enables or disables mapping of `آ`, `أ`, `إ`, and `ٱ` to plain alef `ا`.
    ///
    /// # Example
    ///
    /// ```
    /// use tantivy_arabic_analyzer::NormalizationFilter;
    ///
    /// let filter = NormalizationFilter::default().normalize_alef(false);
    /// assert!(!filter.normalizes_alef());
    /// ```
    pub fn normalize_alef(mut self, enabled: bool) -> Self {
        self.normalize_alef = enabled;
        self
    }

    /// Enables or disables mapping of ta marbuta `ة` to `ه`. Disabled by
    /// default because the mapping can blur semantically different words.
    ///
    /// # Example
    ///
    /// ```
    /// use tantivy_arabic_analyzer::NormalizationFilter;
    ///
    /// let filter = NormalizationFilter::default().normalize_ta_marbuta(true);
    /// assert!(filter.normalizes_ta_marbuta());
    /// ```
    pub fn normalize_ta_marbuta(mut self, enabled: bool) -> Self {
        self.normalize_ta_marbuta = enabled;
        self
    }

    /// Enables or disables mapping of alef maksura `ى` to `ي`. Disabled by
    /// default because the mapping can blur semantically different words.
    ///
    /// # Example
    ///
    /// ```
    /// use tantivy_arabic_analyzer::NormalizationFilter;
    ///
    /// let filter = NormalizationFilter::default().normalize_alef_maksura(true);
    /// assert!(filter.normalizes_alef_maksura());
    /// ```
    pub fn normalize_alef_maksura(mut self, enabled: bool) -> Self {
        self.normalize_alef_maksura = enabled;
        self
    }

    /// Enables or disables lowercasing of ASCII Latin letters `A`–`Z`.
    ///
    /// # Example
    ///
    /// ```
    /// use tantivy_arabic_analyzer::NormalizationFilter;
    ///
    /// let filter = NormalizationFilter::default().lowercase_latin(false);
    /// assert!(!filter.lowercases_latin());
    /// ```
    pub fn lowercase_latin(mut self, enabled: bool) -> Self {
        self.lowercase_latin = enabled;
        self
    }

    /// Enables or disables folding of Arabic-Indic (`٠`–`٩`, `U+0660`–`U+0669`)
    /// and Extended Arabic-Indic (`۰`–`۹`, `U+06F0`–`U+06F9`) digits to ASCII
    /// `0`–`9`.
    ///
    /// # Example
    ///
    /// ```
    /// use tantivy_arabic_analyzer::NormalizationFilter;
    ///
    /// let filter = NormalizationFilter::default().normalize_digits(false);
    /// assert!(!filter.normalizes_digits());
    /// ```
    pub fn normalize_digits(mut self, enabled: bool) -> Self {
        self.normalize_digits = enabled;
        self
    }

    /// Returns `true` when diacritics removal is enabled.
    ///
    /// # Example
    ///
    /// ```
    /// use tantivy_arabic_analyzer::NormalizationFilter;
    ///
    /// assert!(NormalizationFilter::default().strips_diacritics());
    /// ```
    pub fn strips_diacritics(&self) -> bool {
        self.strip_diacritics
    }

    /// Returns `true` when tatweel removal is enabled.
    ///
    /// # Example
    ///
    /// ```
    /// use tantivy_arabic_analyzer::NormalizationFilter;
    ///
    /// assert!(NormalizationFilter::default().strips_tatweel());
    /// ```
    pub fn strips_tatweel(&self) -> bool {
        self.strip_tatweel
    }

    /// Returns `true` when alef unification is enabled.
    ///
    /// # Example
    ///
    /// ```
    /// use tantivy_arabic_analyzer::NormalizationFilter;
    ///
    /// assert!(NormalizationFilter::default().normalizes_alef());
    /// ```
    pub fn normalizes_alef(&self) -> bool {
        self.normalize_alef
    }

    /// Returns `true` when ta marbuta unification is enabled.
    ///
    /// # Example
    ///
    /// ```
    /// use tantivy_arabic_analyzer::NormalizationFilter;
    ///
    /// assert!(!NormalizationFilter::default().normalizes_ta_marbuta());
    /// ```
    pub fn normalizes_ta_marbuta(&self) -> bool {
        self.normalize_ta_marbuta
    }

    /// Returns `true` when alef maksura unification is enabled.
    ///
    /// # Example
    ///
    /// ```
    /// use tantivy_arabic_analyzer::NormalizationFilter;
    ///
    /// assert!(!NormalizationFilter::default().normalizes_alef_maksura());
    /// ```
    pub fn normalizes_alef_maksura(&self) -> bool {
        self.normalize_alef_maksura
    }

    /// Returns `true` when Latin lowercasing is enabled.
    ///
    /// # Example
    ///
    /// ```
    /// use tantivy_arabic_analyzer::NormalizationFilter;
    ///
    /// assert!(NormalizationFilter::default().lowercases_latin());
    /// ```
    pub fn lowercases_latin(&self) -> bool {
        self.lowercase_latin
    }

    /// Returns `true` when digit folding is enabled.
    ///
    /// # Example
    ///
    /// ```
    /// use tantivy_arabic_analyzer::NormalizationFilter;
    ///
    /// assert!(NormalizationFilter::default().normalizes_digits());
    /// ```
    pub fn normalizes_digits(&self) -> bool {
        self.normalize_digits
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
///
/// # Example
///
/// ```
/// use tantivy_arabic_analyzer::{ArabicTokenizer, NormalizationFilter};
/// use tantivy_tokenizer_api::{TokenFilter, TokenStream, Tokenizer};
///
/// let mut tokenizer = NormalizationFilter::default().transform(ArabicTokenizer::new());
/// let mut stream = tokenizer.token_stream("الْأَسْئِلَةُ");
/// assert!(stream.advance());
/// assert_eq!(stream.token().text, "الاسئلة");
/// ```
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
///
/// # Example
///
/// ```
/// use tantivy_arabic_analyzer::{ArabicTokenizer, NormalizationFilter};
/// use tantivy_tokenizer_api::{TokenFilter, TokenStream, Tokenizer};
///
/// let mut tokenizer = NormalizationFilter::default().transform(ArabicTokenizer::new());
/// let mut stream = tokenizer.token_stream("الْأَسْئِلَةُ");
/// let token = stream.next().expect("one normalized token");
/// assert_eq!(token.text, "الاسئلة");
/// ```
pub struct NormalizationTokenStream<'a, T> {
    tail: T,
    filter: &'a NormalizationFilter,
    buffer: &'a mut String,
}

impl<T: TokenStream> TokenStream for NormalizationTokenStream<'_, T> {
    fn advance(&mut self) -> bool {
        while self.tail.advance() {
            let token = self.tail.token_mut();
            if !may_change(&token.text, self.filter) {
                return true;
            }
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

/// Maps one code point according to the enabled letter equivalences.
fn map_char(c: char, filter: &NormalizationFilter) -> char {
    if filter.normalize_alef
        && matches!(
            c,
            ALEF_WITH_MADDA | ALEF_WITH_HAMZA_ABOVE | ALEF_WITH_HAMZA_BELOW | ALEF_WASLA
        )
    {
        ALEF
    } else if filter.normalize_alef_maksura && c == ALEF_MAKSURA {
        YEH
    } else if filter.normalize_ta_marbuta && c == TEH_MARBUTA {
        HEH
    } else if filter.lowercase_latin && c.is_ascii_uppercase() {
        c.to_ascii_lowercase()
    } else if filter.normalize_digits {
        fold_digit(c)
    } else {
        c
    }
}

/// Folds Arabic-Indic and Extended Arabic-Indic digits to ASCII `0`–`9`.
fn fold_digit(c: char) -> char {
    let code = c as u32;
    let ascii = if (0x0660..=0x0669).contains(&code) {
        code - 0x0660 + u32::from(b'0')
    } else if (0x06F0..=0x06F9).contains(&code) {
        code - 0x06F0 + u32::from(b'0')
    } else {
        return c;
    };
    char::from_u32(ascii).unwrap_or(c)
}

/// Returns `true` when normalizing `input` with `filter` could change it or
/// drop it.
///
/// This is a conservative fast-path check for [`NormalizationTokenStream`]:
/// when the token is non-empty, already in NFC, and contains no character that
/// an enabled option would remove or remap, `normalize_into` would copy the
/// token unchanged, so the stream returns it directly without touching the
/// scratch buffer.
fn may_change(input: &str, filter: &NormalizationFilter) -> bool {
    if input.is_empty() {
        return true;
    }
    let has_mappable = input.chars().any(|c| {
        (filter.strip_diacritics && is_stripped_diacritic(c))
            || (filter.strip_tatweel && c == TATWEEL)
            || (filter.normalize_alef
                && matches!(
                    c,
                    ALEF_WITH_MADDA | ALEF_WITH_HAMZA_ABOVE | ALEF_WITH_HAMZA_BELOW | ALEF_WASLA
                ))
            || (filter.normalize_ta_marbuta && c == TEH_MARBUTA)
            || (filter.normalize_alef_maksura && c == ALEF_MAKSURA)
            || (filter.lowercase_latin && c.is_ascii_uppercase())
            || (filter.normalize_digits && fold_digit(c) != c)
    });
    has_mappable || !matches!(is_nfc_quick(input.chars()), IsNormalized::Yes)
}

/// Writes the normalized form of `input` into `out`, replacing any previous
/// content of `out`.
pub(crate) fn normalize_into(input: &str, filter: &NormalizationFilter, out: &mut String) {
    out.clear();
    out.reserve(input.len());
    // NFC runs first and unconditionally: decomposed forms such as
    // alef + U+0654 become precomposed letters before removal or mapping.
    for c in input.nfc() {
        if filter.strip_diacritics && is_stripped_diacritic(c) {
            continue;
        }
        if filter.strip_tatweel && c == TATWEEL {
            continue;
        }
        out.push(map_char(c, filter));
    }
}

#[cfg(test)]
mod tests {
    use super::{
        NormalizationFilter, fold_digit, is_stripped_diacritic, map_char, may_change,
        normalize_into,
    };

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

        // U+0653..=U+065F are not removed as diacritics; NFC recomposes them
        // where possible, and any remainder stays in the token.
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
    fn default_filter_enables_every_step() {
        let filter = NormalizationFilter::default();
        assert_eq!(filter, NormalizationFilter::new());
        assert!(filter.strips_diacritics());
        assert!(filter.strips_tatweel());
        assert!(filter.normalizes_alef());
        assert!(!filter.normalizes_ta_marbuta());
        assert!(!filter.normalizes_alef_maksura());
        assert!(filter.lowercases_latin());
        assert!(filter.normalizes_digits());

        // Ta marbuta and alef maksura are opt-in; enabling both gives the
        // reference configuration with every step on.
        let all_on = filter
            .clone()
            .normalize_ta_marbuta(true)
            .normalize_alef_maksura(true);
        assert!(all_on.normalizes_ta_marbuta());
        assert!(all_on.normalizes_alef_maksura());
        let disabled = [
            all_on.clone().strip_diacritics(false),
            all_on.clone().strip_tatweel(false),
            all_on.clone().normalize_alef(false),
            all_on.clone().normalize_ta_marbuta(false),
            all_on.clone().normalize_alef_maksura(false),
            all_on.clone().lowercase_latin(false),
            all_on.normalize_digits(false),
        ];
        let getters: [fn(&NormalizationFilter) -> bool; 7] = [
            NormalizationFilter::strips_diacritics,
            NormalizationFilter::strips_tatweel,
            NormalizationFilter::normalizes_alef,
            NormalizationFilter::normalizes_ta_marbuta,
            NormalizationFilter::normalizes_alef_maksura,
            NormalizationFilter::lowercases_latin,
            NormalizationFilter::normalizes_digits,
        ];
        for (index, disabled_filter) in disabled.iter().enumerate() {
            assert_eq!(enabled_count(disabled_filter), 6);
            for (other, getter) in getters.iter().enumerate() {
                assert_eq!(
                    getter(disabled_filter),
                    other != index,
                    "step {index} toggled, getter {other}"
                );
            }
        }
    }

    fn enabled_count(filter: &NormalizationFilter) -> usize {
        [
            filter.strips_diacritics(),
            filter.strips_tatweel(),
            filter.normalizes_alef(),
            filter.normalizes_ta_marbuta(),
            filter.normalizes_alef_maksura(),
            filter.lowercases_latin(),
            filter.normalizes_digits(),
        ]
        .into_iter()
        .filter(|enabled| *enabled)
        .count()
    }

    #[test]
    fn letter_mappings_cover_their_ranges() {
        let default = NormalizationFilter::default();
        let filter = default
            .clone()
            .normalize_ta_marbuta(true)
            .normalize_alef_maksura(true);
        for c in ['\u{0622}', '\u{0623}', '\u{0625}', '\u{0671}'] {
            assert_eq!(map_char(c, &filter), 'ا');
        }
        assert_eq!(map_char('ى', &filter), 'ي');
        assert_eq!(map_char('ة', &filter), 'ه');
        assert_eq!(map_char('A', &filter), 'a');
        assert_eq!(map_char('Z', &filter), 'z');

        // The default configuration leaves ta marbuta and alef maksura alone.
        assert_eq!(map_char('ى', &default), 'ى');
        assert_eq!(map_char('ة', &default), 'ة');
        // Hamza carriers stay unchanged.
        for c in ['ؤ', 'ئ', 'ء'] {
            assert_eq!(map_char(c, &filter), c);
        }
        // Non-ASCII Latin letters are outside the `A`–`Z` option.
        assert_eq!(map_char('É', &filter), 'É');

        for (offset, code) in (0x0660..=0x0669).enumerate() {
            let c = char::from_u32(code).expect("valid digit");
            assert_eq!(fold_digit(c), char::from(b'0' + offset as u8));
        }
        for (offset, code) in (0x06F0..=0x06F9).enumerate() {
            let c = char::from_u32(code).expect("valid digit");
            assert_eq!(fold_digit(c), char::from(b'0' + offset as u8));
        }
        assert_eq!(fold_digit('0'), '0');
        assert_eq!(fold_digit('a'), 'a');
    }

    #[test]
    fn fast_path_matches_when_normalization_is_a_no_op() {
        let filter = NormalizationFilter::default();

        // Already NFC, no enabled mapping applies: skip copying.
        for unchanged in ["كتاب", "مكتب", "hello", "123"] {
            assert!(!may_change(unchanged, &filter), "no-op for {unchanged:?}");
        }
        // Empty tokens must still be dropped, never passed through.
        assert!(may_change("", &filter));

        // Every default-mapped class disables the fast path.
        for changed in [
            "أحمد",
            "آدم",
            "إلى",
            "ٱلله",
            "كِتَاب",
            "هَٰذَا",
            "كـــتاب",
            "Hello",
            "١٢٣",
            "۱۲۳",
            "ا\u{0654}حمد",
        ] {
            assert!(may_change(changed, &filter), "must normalize {changed:?}");
        }

        // Opt-in mappings are respected: with both disabled, ة and ى are
        // already final and can take the fast path.
        assert!(!may_change("مكتبة", &filter));
        assert!(!may_change("مصطفى", &filter));
        let reference = filter
            .clone()
            .normalize_ta_marbuta(true)
            .normalize_alef_maksura(true);
        assert!(may_change("مكتبة", &reference));
        assert!(may_change("مصطفى", &reference));
        assert!(!may_change("كتاب", &reference));

        // Disabled removal options let their characters through unchanged.
        let keep_harakat = filter.clone().strip_diacritics(false);
        assert!(!may_change("كِتَاب", &keep_harakat));
        let keep_tatweel = filter.clone().strip_tatweel(false);
        assert!(!may_change("كـــتاب", &keep_tatweel));
        let keep_digits = filter.clone().normalize_digits(false);
        assert!(!may_change("١٢٣", &keep_digits));
        let keep_case = filter.clone().lowercase_latin(false);
        assert!(!may_change("Hello", &keep_case));
        let keep_alef = filter.clone().normalize_alef(false);
        assert!(!may_change("أحمد", &keep_alef));
    }

    #[test]
    fn nfc_runs_before_filtering() {
        let mut out = String::new();
        let filter = NormalizationFilter::default();

        // alef + hamza above composes to أ, then maps to ا.
        normalize_into("ا\u{0654}حمد", &filter, &mut out);
        assert_eq!(out, "احمد");
        // With alef unification off, the composed أ survives.
        normalize_into(
            "ا\u{0654}حمد",
            &filter.clone().normalize_alef(false),
            &mut out,
        );
        assert_eq!(out, "أحمد");
        // waw/yeh + hamza compose to ؤ/ئ and are kept.
        normalize_into("و\u{0654}", &filter, &mut out);
        assert_eq!(out, "ؤ");
        normalize_into("ي\u{0654}", &filter, &mut out);
        assert_eq!(out, "ئ");
        // A mark that NFC cannot recompose survives (not a stripped diacritic).
        normalize_into("ح\u{0654}", &filter, &mut out);
        assert_eq!(out, "ح\u{0654}");

        // The opt-in reference mappings leave every other step intact while
        // the default filter preserves both letters.
        let reference = filter
            .clone()
            .normalize_ta_marbuta(true)
            .normalize_alef_maksura(true);
        normalize_into("مَكْتَبَة", &reference, &mut out);
        assert_eq!(out, "مكتبه");
        normalize_into("مُصْطَفَى", &reference, &mut out);
        assert_eq!(out, "مصطفي");
        normalize_into("مَكْتَبَة", &filter, &mut out);
        assert_eq!(out, "مكتبة");
        normalize_into("مُصْطَفَى", &filter, &mut out);
        assert_eq!(out, "مصطفى");
    }
}
