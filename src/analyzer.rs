//! Assembled Arabic analyzer for Tantivy.
//!
//! [`ArabicAnalyzer`] combines [`ArabicTokenizer`] with the optional
//! [`NormalizationFilter`], [`StopWordFilter`], and [`StemmerFilter`] stages in
//! the fixed order normalization → stop words → stemming. It implements
//! [`Tokenizer`], so it can be registered directly with
//! `index.tokenizers().register("arabic", analyzer)` and used by Tantivy's
//! indexing and query pipelines.
//!
//! The analyzer is cheap to clone and is `Send + Sync + 'static`. The primary
//! entry point is [`ArabicAnalyzer::new`], which takes an
//! [`ArabicAnalyzerConfig`] directly (for example
//! `ArabicAnalyzer::new(ArabicAnalyzerConfig::default())`). [`ArabicAnalyzer`]
//! also offers [`Default`] plus convenience constructors
//! [`ArabicAnalyzer::arabic_search`], [`ArabicAnalyzer::lucene_compatible`], and
//! [`ArabicAnalyzer::minimal`]; [`ArabicAnalyzerBuilder`] is an optional
//! chainable alternative.
//!
//! # Example
//!
//! ```
//! use tantivy_arabic_analyzer::ArabicAnalyzer;
//! use tantivy_tokenizer_api::TokenStream;
//!
//! let mut analyzer = ArabicAnalyzer::default();
//! let mut stream = analyzer.token_stream("والكتابُ في المكتبةِ");
//! let mut tokens = Vec::new();
//! while let Some(token) = stream.next() {
//!     tokens.push(token.text.clone());
//! }
//! assert_eq!(tokens, ["كتاب", "مكتب"]);
//! ```

use std::fmt;

use tantivy_tokenizer_api::{BoxTokenStream, TokenFilter, Tokenizer};

use crate::config::ArabicAnalyzerConfig;
use crate::normalize::NormalizationFilter;
use crate::stemmer::{StemmerFilter, StemmerKind};
use crate::stopwords::StopWordFilter;
use crate::tokenizer::ArabicTokenizer;

/// Internal object-safe view of a [`Tokenizer`] used to compose an optional
/// chain of filters while keeping [`ArabicAnalyzer`] cloneable.
trait ErasedTokenizer: Send + Sync + 'static {
    fn erased_token_stream<'a>(&'a mut self, text: &'a str) -> BoxTokenStream<'a>;
    fn erased_clone(&self) -> Box<dyn ErasedTokenizer>;
}

impl<T: Tokenizer> ErasedTokenizer for T {
    fn erased_token_stream<'a>(&'a mut self, text: &'a str) -> BoxTokenStream<'a> {
        BoxTokenStream::new(Tokenizer::token_stream(self, text))
    }

    fn erased_clone(&self) -> Box<dyn ErasedTokenizer> {
        Box::new(self.clone())
    }
}

/// Cloneable owner of an erased tokenizer chain.
struct DynTokenizer(Box<dyn ErasedTokenizer>);

impl DynTokenizer {
    fn new<T: Tokenizer>(tokenizer: T) -> Self {
        Self(Box::new(tokenizer))
    }
}

impl Clone for DynTokenizer {
    fn clone(&self) -> Self {
        Self(self.0.erased_clone())
    }
}

impl fmt::Debug for DynTokenizer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("DynTokenizer")
    }
}

impl Tokenizer for DynTokenizer {
    type TokenStream<'a> = BoxTokenStream<'a>;

    fn token_stream<'a>(&'a mut self, text: &'a str) -> Self::TokenStream<'a> {
        self.0.erased_token_stream(text)
    }
}

/// Wraps `pipeline` in the optional stemming stage, then erases the full
/// concrete chain behind a single box.
///
/// Keeping the chain concrete until this final step (instead of boxing every
/// stage) means each document allocates one token-stream box rather than one
/// per stage, and each token goes through one dynamic dispatch instead of one
/// per stage.
fn box_with_stemmer<T: Tokenizer>(pipeline: T, stemmer: Option<StemmerKind>) -> DynTokenizer {
    match stemmer {
        Some(kind) => {
            DynTokenizer::new(StemmerFilter::default().with_kind(kind).transform(pipeline))
        }
        None => DynTokenizer::new(pipeline),
    }
}

/// Assembles the configured tokenizer and filter chain.
fn build_pipeline(config: &ArabicAnalyzerConfig) -> DynTokenizer {
    let normalization = || {
        NormalizationFilter::default()
            .strip_diacritics(config.strip_diacritics)
            .strip_tatweel(config.strip_tatweel)
            .normalize_alef(config.normalize_alef)
            .normalize_ta_marbuta(config.normalize_ta_marbuta)
            .normalize_alef_maksura(config.normalize_alef_maksura)
            .lowercase_latin(config.lowercase_latin)
            .normalize_digits(config.normalize_digits)
    };

    match (config.normalize, config.stopwords.is_enabled()) {
        (true, true) => {
            let pipeline = normalization().transform(ArabicTokenizer::new());
            let pipeline = config.stopwords.clone().transform(pipeline);
            box_with_stemmer(pipeline, config.stemmer)
        }
        (true, false) => {
            let pipeline = normalization().transform(ArabicTokenizer::new());
            box_with_stemmer(pipeline, config.stemmer)
        }
        (false, true) => {
            let pipeline = config.stopwords.clone().transform(ArabicTokenizer::new());
            box_with_stemmer(pipeline, config.stemmer)
        }
        (false, false) => box_with_stemmer(ArabicTokenizer::new(), config.stemmer),
    }
}

/// Ready-to-use Arabic analyzer for Tantivy.
///
/// The pipeline runs in a fixed order:
///
/// 1. [`ArabicTokenizer`] splits the input into Arabic-aware tokens.
/// 2. [`NormalizationFilter`] runs when [`ArabicAnalyzerConfig::normalize`] is
///    `true` (NFC, diacritics/tatweel removal, and the configured letter
///    mappings).
/// 3. [`StopWordFilter`] drops matching tokens when it is enabled.
/// 4. [`StemmerFilter`] stems each surviving token when
///    [`ArabicAnalyzerConfig::stemmer`] is `Some`.
///
/// Offsets and positions always refer to the original token stream: filters
/// that drop tokens (normalization producing an empty token or stop-word
/// removal) leave gaps in `position`, and never change `offset_from` or
/// `offset_to`.
///
/// `ArabicAnalyzer` implements [`Tokenizer`] and is `Clone + Send + Sync +
/// 'static`, so it can be registered with Tantivy and reused across as many
/// `token_stream` calls as needed without leaking state between calls.
///
/// # Example
///
/// ```
/// use tantivy_arabic_analyzer::{ArabicAnalyzer, StemmerKind};
/// use tantivy_tokenizer_api::TokenStream;
///
/// let mut analyzer = ArabicAnalyzer::builder()
///     .with_default_stopwords(true)
///     .with_stemmer(StemmerKind::Light)
///     .build();
/// let mut stream = analyzer.token_stream("والكتابُ في المكتبةِ");
/// let mut tokens = Vec::new();
/// while let Some(token) = stream.next() {
///     tokens.push(token.text.clone());
/// }
/// assert_eq!(tokens, ["كتاب", "مكتب"]);
/// ```
#[derive(Clone, Debug)]
pub struct ArabicAnalyzer {
    config: ArabicAnalyzerConfig,
    pipeline: DynTokenizer,
}

impl Default for ArabicAnalyzer {
    fn default() -> Self {
        Self::new(ArabicAnalyzerConfig::default())
    }
}

impl ArabicAnalyzer {
    /// Creates an analyzer from `config`.
    ///
    /// This is the primary entry point. [`ArabicAnalyzerConfig`] is a public
    /// struct with a [`Default`] implementation (`arabic_search`), presets, and
    /// public fields, so callers can pass a config directly without going
    /// through a builder:
    ///
    /// ```
    /// use tantivy_arabic_analyzer::{ArabicAnalyzer, ArabicAnalyzerConfig};
    ///
    /// let analyzer = ArabicAnalyzer::new(ArabicAnalyzerConfig::default());
    /// assert!(analyzer.config().normalize);
    ///
    /// let lucene = ArabicAnalyzer::new(ArabicAnalyzerConfig::lucene_compatible());
    /// assert_eq!(lucene.config().stopwords.custom_stopword_count(), 88);
    /// ```
    pub fn new(config: ArabicAnalyzerConfig) -> Self {
        let pipeline = build_pipeline(&config);
        Self { config, pipeline }
    }

    /// Creates an analyzer using the `arabic_search` preset.
    ///
    /// This is the same as [`ArabicAnalyzer::default`] and
    /// `ArabicAnalyzer::new(ArabicAnalyzerConfig::arabic_search())`.
    ///
    /// # Example
    ///
    /// ```
    /// use tantivy_arabic_analyzer::{ArabicAnalyzer, ArabicAnalyzerConfig};
    ///
    /// let analyzer = ArabicAnalyzer::arabic_search();
    /// assert_eq!(analyzer.config(), &ArabicAnalyzerConfig::arabic_search());
    /// ```
    pub fn arabic_search() -> Self {
        Self::new(ArabicAnalyzerConfig::arabic_search())
    }

    /// Creates an analyzer using the `lucene_compatible` preset: all
    /// normalization options, the 88-word normalized Lucene stop list, and
    /// the light stemmer.
    ///
    /// # Example
    ///
    /// ```
    /// use tantivy_arabic_analyzer::{ArabicAnalyzer, ArabicAnalyzerConfig};
    ///
    /// let analyzer = ArabicAnalyzer::lucene_compatible();
    /// assert_eq!(analyzer.config(), &ArabicAnalyzerConfig::lucene_compatible());
    /// assert_eq!(analyzer.config().stopwords.custom_stopword_count(), 88);
    /// ```
    pub fn lucene_compatible() -> Self {
        Self::new(ArabicAnalyzerConfig::lucene_compatible())
    }

    /// Creates an analyzer using the `minimal` preset: tokenization only.
    ///
    /// # Example
    ///
    /// ```
    /// use tantivy_arabic_analyzer::{ArabicAnalyzer, ArabicAnalyzerConfig};
    ///
    /// let analyzer = ArabicAnalyzer::minimal();
    /// assert_eq!(analyzer.config(), &ArabicAnalyzerConfig::minimal());
    /// ```
    pub fn minimal() -> Self {
        Self::new(ArabicAnalyzerConfig::minimal())
    }

    /// Creates an optional builder initialized with the default
    /// `arabic_search` config.
    ///
    /// # Example
    ///
    /// ```
    /// use tantivy_arabic_analyzer::ArabicAnalyzer;
    ///
    /// let analyzer = ArabicAnalyzer::builder().without_stemmer().build();
    /// assert_eq!(analyzer.config().stemmer, None);
    /// ```
    pub fn builder() -> ArabicAnalyzerBuilder {
        ArabicAnalyzerBuilder::new()
    }

    /// Returns the configuration this analyzer was built from.
    ///
    /// # Example
    ///
    /// ```
    /// use tantivy_arabic_analyzer::{ArabicAnalyzer, StemmerKind};
    ///
    /// let analyzer = ArabicAnalyzer::default();
    /// assert!(analyzer.config().normalize);
    /// assert_eq!(analyzer.config().stemmer, Some(StemmerKind::Light));
    /// ```
    pub fn config(&self) -> &ArabicAnalyzerConfig {
        &self.config
    }

    /// Creates a token stream for `text`.
    ///
    /// This is a convenience wrapper around the [`Tokenizer`] implementation;
    /// it borrows the analyzer mutably for the lifetime of the stream.
    ///
    /// # Example
    ///
    /// ```
    /// use tantivy_arabic_analyzer::ArabicAnalyzer;
    /// use tantivy_tokenizer_api::TokenStream;
    ///
    /// let mut analyzer = ArabicAnalyzer::default();
    /// let mut stream = analyzer.token_stream("والكتابُ في المكتبةِ");
    /// let mut tokens = Vec::new();
    /// while let Some(token) = stream.next() {
    ///     tokens.push(token.text.clone());
    /// }
    /// assert_eq!(tokens, ["كتاب", "مكتب"]);
    /// ```
    pub fn token_stream<'a>(&'a mut self, text: &'a str) -> BoxTokenStream<'a> {
        Tokenizer::token_stream(&mut self.pipeline, text)
    }
}

impl From<ArabicAnalyzerConfig> for ArabicAnalyzer {
    fn from(config: ArabicAnalyzerConfig) -> Self {
        Self::new(config)
    }
}

impl Tokenizer for ArabicAnalyzer {
    type TokenStream<'a> = BoxTokenStream<'a>;

    fn token_stream<'a>(&'a mut self, text: &'a str) -> Self::TokenStream<'a> {
        Tokenizer::token_stream(&mut self.pipeline, text)
    }
}

/// Optional builder for [`ArabicAnalyzer`].
///
/// The primary interface is [`ArabicAnalyzer::new`] with an
/// [`ArabicAnalyzerConfig`]; this builder is available when chainable setters
/// are more convenient. It starts from the default
/// [`ArabicAnalyzerConfig::arabic_search`] preset. Every setter returns the
/// updated builder, so calls can be chained. Use
/// [`ArabicAnalyzerBuilder::from_config`] or `ArabicAnalyzerBuilder::from`
/// (the `From<ArabicAnalyzerConfig>` conversion) to start from
/// [`ArabicAnalyzerConfig::lucene_compatible`],
/// [`ArabicAnalyzerConfig::minimal`], or a customized config.
///
/// # Example
///
/// ```
/// use tantivy_arabic_analyzer::{ArabicAnalyzer, ArabicAnalyzerBuilder, ArabicAnalyzerConfig};
///
/// let analyzer = ArabicAnalyzer::builder()
///     .normalize(true)
///     .strip_diacritics(true)
///     .normalize_ta_marbuta(true)
///     .normalize_alef_maksura(true)
///     .with_default_stopwords(true)
///     .build();
/// assert_eq!(analyzer.config(), &ArabicAnalyzerConfig::arabic_search());
///
/// let from_config = ArabicAnalyzerBuilder::from_config(ArabicAnalyzerConfig::minimal());
/// assert_eq!(
///     from_config.build().config(),
///     &ArabicAnalyzerConfig::minimal()
/// );
///
/// let from_into: ArabicAnalyzerBuilder = ArabicAnalyzerConfig::lucene_compatible().into();
/// assert_eq!(
///     from_into.build().config(),
///     &ArabicAnalyzerConfig::lucene_compatible()
/// );
/// ```
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ArabicAnalyzerBuilder {
    config: ArabicAnalyzerConfig,
}

impl ArabicAnalyzerBuilder {
    /// Creates a builder initialized with the default `arabic_search` config.
    ///
    /// # Example
    ///
    /// ```
    /// use tantivy_arabic_analyzer::{ArabicAnalyzerBuilder, ArabicAnalyzerConfig};
    ///
    /// let builder = ArabicAnalyzerBuilder::new();
    /// assert_eq!(builder.config(), &ArabicAnalyzerConfig::arabic_search());
    /// ```
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a builder initialized from `config`.
    ///
    /// The same conversion is available through the standard
    /// `From<ArabicAnalyzerConfig>` implementation (`let builder:
    /// ArabicAnalyzerBuilder = config.into();`).
    ///
    /// # Example
    ///
    /// ```
    /// use tantivy_arabic_analyzer::{ArabicAnalyzerBuilder, ArabicAnalyzerConfig};
    ///
    /// let builder = ArabicAnalyzerBuilder::from_config(ArabicAnalyzerConfig::minimal());
    /// assert_eq!(builder.config(), &ArabicAnalyzerConfig::minimal());
    /// ```
    pub fn from_config(config: ArabicAnalyzerConfig) -> Self {
        Self { config }
    }

    /// Returns the configuration currently accumulated by the builder.
    ///
    /// # Example
    ///
    /// ```
    /// use tantivy_arabic_analyzer::ArabicAnalyzer;
    ///
    /// let builder = ArabicAnalyzer::builder().strip_diacritics(false);
    /// assert!(!builder.config().strip_diacritics);
    /// ```
    pub fn config(&self) -> &ArabicAnalyzerConfig {
        &self.config
    }

    /// Consumes the builder and returns the accumulated configuration.
    ///
    /// # Example
    ///
    /// ```
    /// use tantivy_arabic_analyzer::ArabicAnalyzer;
    ///
    /// let config = ArabicAnalyzer::builder().normalize(false).into_config();
    /// assert!(!config.normalize);
    /// ```
    pub fn into_config(self) -> ArabicAnalyzerConfig {
        self.config
    }

    /// Consumes the builder and builds the [`ArabicAnalyzer`].
    ///
    /// # Example
    ///
    /// ```
    /// use tantivy_arabic_analyzer::ArabicAnalyzer;
    ///
    /// let analyzer = ArabicAnalyzer::builder().normalize(false).build();
    /// assert!(!analyzer.config().normalize);
    /// ```
    pub fn build(self) -> ArabicAnalyzer {
        ArabicAnalyzer::new(self.config)
    }

    /// Enables or disables the whole normalization stage.
    ///
    /// When set to `false`, NFC and all seven normalization options are
    /// skipped. Individual option setters below do not change this switch.
    ///
    /// # Example
    ///
    /// ```
    /// use tantivy_arabic_analyzer::ArabicAnalyzer;
    ///
    /// let config = ArabicAnalyzer::builder().normalize(false).into_config();
    /// assert!(!config.normalize);
    /// ```
    pub fn normalize(mut self, enabled: bool) -> Self {
        self.config.normalize = enabled;
        self
    }

    /// Enables or disables diacritics removal.
    ///
    /// # Example
    ///
    /// ```
    /// use tantivy_arabic_analyzer::ArabicAnalyzer;
    ///
    /// let config = ArabicAnalyzer::builder().strip_diacritics(false).into_config();
    /// assert!(!config.strip_diacritics);
    /// ```
    pub fn strip_diacritics(mut self, enabled: bool) -> Self {
        self.config.strip_diacritics = enabled;
        self
    }

    /// Enables or disables tatweel removal.
    ///
    /// # Example
    ///
    /// ```
    /// use tantivy_arabic_analyzer::ArabicAnalyzer;
    ///
    /// let config = ArabicAnalyzer::builder().strip_tatweel(false).into_config();
    /// assert!(!config.strip_tatweel);
    /// ```
    pub fn strip_tatweel(mut self, enabled: bool) -> Self {
        self.config.strip_tatweel = enabled;
        self
    }

    /// Enables or disables mapping of `آ`, `أ`, `إ`, and `ٱ` to `ا`.
    ///
    /// # Example
    ///
    /// ```
    /// use tantivy_arabic_analyzer::ArabicAnalyzer;
    ///
    /// let config = ArabicAnalyzer::builder().normalize_alef(false).into_config();
    /// assert!(!config.normalize_alef);
    /// ```
    pub fn normalize_alef(mut self, enabled: bool) -> Self {
        self.config.normalize_alef = enabled;
        self
    }

    /// Enables or disables mapping of ta marbuta `ة` to `ه`.
    ///
    /// # Example
    ///
    /// ```
    /// use tantivy_arabic_analyzer::ArabicAnalyzer;
    ///
    /// let config = ArabicAnalyzer::builder().normalize_ta_marbuta(false).into_config();
    /// assert!(!config.normalize_ta_marbuta);
    /// ```
    pub fn normalize_ta_marbuta(mut self, enabled: bool) -> Self {
        self.config.normalize_ta_marbuta = enabled;
        self
    }

    /// Enables or disables mapping of alef maksura `ى` to `ي`.
    ///
    /// # Example
    ///
    /// ```
    /// use tantivy_arabic_analyzer::ArabicAnalyzer;
    ///
    /// let config = ArabicAnalyzer::builder().normalize_alef_maksura(false).into_config();
    /// assert!(!config.normalize_alef_maksura);
    /// ```
    pub fn normalize_alef_maksura(mut self, enabled: bool) -> Self {
        self.config.normalize_alef_maksura = enabled;
        self
    }

    /// Enables or disables ASCII Latin lowercasing.
    ///
    /// # Example
    ///
    /// ```
    /// use tantivy_arabic_analyzer::ArabicAnalyzer;
    ///
    /// let config = ArabicAnalyzer::builder().lowercase_latin(false).into_config();
    /// assert!(!config.lowercase_latin);
    /// ```
    pub fn lowercase_latin(mut self, enabled: bool) -> Self {
        self.config.lowercase_latin = enabled;
        self
    }

    /// Enables or disables folding of Arabic-Indic and Extended
    /// Arabic-Indic digits to ASCII `0`–`9`.
    ///
    /// # Example
    ///
    /// ```
    /// use tantivy_arabic_analyzer::ArabicAnalyzer;
    ///
    /// let config = ArabicAnalyzer::builder().normalize_digits(false).into_config();
    /// assert!(!config.normalize_digits);
    /// ```
    pub fn normalize_digits(mut self, enabled: bool) -> Self {
        self.config.normalize_digits = enabled;
        self
    }

    /// Replaces the stop-word filter configuration.
    ///
    /// This can enable, disable, or customize the whole stop-word stage.
    ///
    /// # Example
    ///
    /// ```
    /// use tantivy_arabic_analyzer::{ArabicAnalyzer, StopWordFilter};
    ///
    /// let filter = StopWordFilter::empty().with_stopwords(["كتاب"]);
    /// let config = ArabicAnalyzer::builder().with_stopword_filter(filter).into_config();
    /// assert!(!config.stopwords.uses_default_stopwords());
    /// assert_eq!(config.stopwords.custom_stopword_count(), 1);
    /// ```
    pub fn with_stopword_filter(mut self, filter: StopWordFilter) -> Self {
        self.config.stopwords = filter;
        self
    }

    /// Enables or disables the embedded 442-word default stop list while
    /// keeping the rest of the stop-word configuration.
    ///
    /// # Example
    ///
    /// ```
    /// use tantivy_arabic_analyzer::ArabicAnalyzer;
    ///
    /// let config = ArabicAnalyzer::builder().with_default_stopwords(false).into_config();
    /// assert!(!config.stopwords.uses_default_stopwords());
    /// ```
    pub fn with_default_stopwords(mut self, enabled: bool) -> Self {
        self.config.stopwords = self.config.stopwords.with_default_stopwords(enabled);
        self
    }

    /// Enables or disables the separate 432-word ISO stop list.
    ///
    /// # Example
    ///
    /// ```
    /// use tantivy_arabic_analyzer::ArabicAnalyzer;
    ///
    /// let config = ArabicAnalyzer::builder().with_iso_stopwords(true).into_config();
    /// assert!(config.stopwords.uses_iso_stopwords());
    /// ```
    pub fn with_iso_stopwords(mut self, enabled: bool) -> Self {
        self.config.stopwords = self.config.stopwords.with_iso_stopwords(enabled);
        self
    }

    /// Enables or disables the stop-word filter completely.
    ///
    /// # Example
    ///
    /// ```
    /// use tantivy_arabic_analyzer::ArabicAnalyzer;
    ///
    /// let config = ArabicAnalyzer::builder().with_stopwords_enabled(false).into_config();
    /// assert!(!config.stopwords.is_enabled());
    /// ```
    pub fn with_stopwords_enabled(mut self, enabled: bool) -> Self {
        self.config.stopwords = self.config.stopwords.with_enabled(enabled);
        self
    }

    /// Replaces the configured stop lists with custom words, enabling the
    /// stop-word filter.
    ///
    /// # Example
    ///
    /// ```
    /// use tantivy_arabic_analyzer::ArabicAnalyzer;
    ///
    /// let config = ArabicAnalyzer::builder().with_stopwords(["في", "على"]).into_config();
    /// assert_eq!(config.stopwords.custom_stopword_count(), 2);
    /// assert!(!config.stopwords.uses_default_stopwords());
    /// ```
    pub fn with_stopwords<I, S>(mut self, words: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        self.config.stopwords = self.config.stopwords.with_stopwords(words);
        self
    }

    /// Adds custom words to the configured stop lists, enabling the
    /// stop-word filter.
    ///
    /// # Example
    ///
    /// ```
    /// use tantivy_arabic_analyzer::ArabicAnalyzer;
    ///
    /// let config = ArabicAnalyzer::builder().add_stopwords(["كتاب"]).into_config();
    /// assert_eq!(config.stopwords.custom_stopword_count(), 1);
    /// assert!(config.stopwords.uses_default_stopwords());
    /// ```
    pub fn add_stopwords<I, S>(mut self, words: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        self.config.stopwords = self.config.stopwords.add_stopwords(words);
        self
    }

    /// Selects the stemming algorithm.
    ///
    /// # Example
    ///
    /// ```
    /// use tantivy_arabic_analyzer::{ArabicAnalyzer, StemmerKind};
    ///
    /// let config = ArabicAnalyzer::builder().with_stemmer(StemmerKind::Light).into_config();
    /// assert_eq!(config.stemmer, Some(StemmerKind::Light));
    /// ```
    pub fn with_stemmer(mut self, kind: StemmerKind) -> Self {
        self.config.stemmer = Some(kind);
        self
    }

    /// Disables stemming.
    ///
    /// # Example
    ///
    /// ```
    /// use tantivy_arabic_analyzer::ArabicAnalyzer;
    ///
    /// let analyzer = ArabicAnalyzer::builder().without_stemmer().build();
    /// assert_eq!(analyzer.config().stemmer, None);
    /// ```
    pub fn without_stemmer(mut self) -> Self {
        self.config.stemmer = None;
        self
    }
}

impl From<ArabicAnalyzerConfig> for ArabicAnalyzerBuilder {
    fn from(config: ArabicAnalyzerConfig) -> Self {
        Self::from_config(config)
    }
}

impl From<ArabicAnalyzerBuilder> for ArabicAnalyzerConfig {
    fn from(builder: ArabicAnalyzerBuilder) -> Self {
        builder.into_config()
    }
}

#[cfg(test)]
mod tests {
    use tantivy::tokenizer::TextAnalyzer;
    use tantivy_tokenizer_api::{TokenStream, Tokenizer};

    use super::ArabicAnalyzer;
    use crate::config::ArabicAnalyzerConfig;

    fn texts(analyzer: &mut ArabicAnalyzer, input: &str) -> Vec<String> {
        let mut stream = Tokenizer::token_stream(analyzer, input);
        let mut tokens = Vec::new();
        while let Some(token) = stream.next() {
            tokens.push(token.text.clone());
        }
        tokens
    }

    #[test]
    fn analyzer_and_builder_defaults_match_arabic_search() {
        let expected = ArabicAnalyzerConfig::arabic_search();
        assert_eq!(
            ArabicAnalyzer::new(ArabicAnalyzerConfig::default()).config(),
            &expected
        );
        assert_eq!(ArabicAnalyzer::default().config(), &expected);
        assert_eq!(ArabicAnalyzer::arabic_search().config(), &expected);
        assert_eq!(ArabicAnalyzer::builder().build().config(), &expected);
        assert_eq!(
            ArabicAnalyzer::builder().config(),
            &ArabicAnalyzerConfig::default()
        );
        assert_eq!(
            super::ArabicAnalyzerBuilder::from(expected.clone())
                .build()
                .config(),
            &expected
        );
        assert_eq!(
            ArabicAnalyzerConfig::from(super::ArabicAnalyzerBuilder::new()),
            expected
        );
    }

    #[test]
    fn builder_can_toggle_stages_and_options() {
        let minimal = ArabicAnalyzer::builder()
            .normalize(false)
            .with_stopwords_enabled(false)
            .without_stemmer()
            .build();
        assert!(!minimal.config().normalize);
        assert!(!minimal.config().stopwords.is_enabled());
        assert_eq!(minimal.config().stemmer, None);
        assert_eq!(
            texts(&mut minimal.clone(), "والكتابُ في المكتبةِ"),
            ["والكتابُ", "في", "المكتبةِ"]
        );

        let custom = ArabicAnalyzer::builder()
            .normalize_ta_marbuta(false)
            .normalize_alef_maksura(false)
            .without_stemmer()
            .build();
        assert_eq!(texts(&mut custom.clone(), "المكتبة"), ["المكتبة"]);
        assert_eq!(texts(&mut custom.clone(), "مصطفى"), ["مصطفى"]);

        let without_diacritics = ArabicAnalyzer::builder()
            .strip_diacritics(false)
            .without_stemmer()
            .build();
        assert_eq!(texts(&mut without_diacritics.clone(), "كِتَاب"), ["كِتَاب"]);

        let keep_stopwords = ArabicAnalyzer::builder()
            .with_default_stopwords(false)
            .without_stemmer()
            .build();
        assert_eq!(
            texts(&mut keep_stopwords.clone(), "في المكتبة"),
            ["في", "المكتبه"]
        );
    }

    #[test]
    fn analyzer_works_as_tantivy_text_analyzer() {
        let mut analyzer = TextAnalyzer::from(ArabicAnalyzer::default());
        let mut stream = analyzer.token_stream("والكتابُ في المكتبةِ");
        let mut tokens = Vec::new();
        while let Some(token) = stream.next() {
            tokens.push(token.text.clone());
        }
        assert_eq!(tokens, ["كتاب", "مكتب"]);
    }
}
