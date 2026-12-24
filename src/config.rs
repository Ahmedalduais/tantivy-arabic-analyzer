//! Configuration and presets for [`ArabicAnalyzer`](crate::ArabicAnalyzer).
//!
//! [`ArabicAnalyzerConfig`] stores every switch needed to assemble the
//! analyzer pipeline: whether the normalization stage runs, its seven
//! individual normalization options, the stop-word filter configuration, and
//! the optional stemmer.
//!
//! Three presets cover the common setups:
//!
//! - [`ArabicAnalyzerConfig::arabic_search`] (the default): all normalization
//!   options enabled, the embedded 442-word stop list, and the light stemmer.
//! - [`ArabicAnalyzerConfig::lucene_compatible`]: the same normalization and
//!   light stemmer with the 88-word normalized Lucene stop list.
//! - [`ArabicAnalyzerConfig::minimal`]: tokenization only, with no
//!   normalization (not even NFC), stop-word filtering, or stemming.
//!
//! # Example
//!
//! ```
//! use tantivy_arabic_analyzer::{ArabicAnalyzerConfig, StemmerKind};
//!
//! let preset = ArabicAnalyzerConfig::default();
//! assert_eq!(preset, ArabicAnalyzerConfig::arabic_search());
//! assert!(preset.normalize);
//! assert_eq!(preset.stemmer, Some(StemmerKind::Light));
//! assert_eq!(preset.stopwords.custom_stopword_count(), 0);
//!
//! let lucene = ArabicAnalyzerConfig::lucene_compatible();
//! assert_eq!(lucene.stopwords.custom_stopword_count(), 88);
//!
//! let minimal = ArabicAnalyzerConfig::minimal();
//! assert!(!minimal.normalize);
//! assert_eq!(minimal.stemmer, None);
//! assert!(!minimal.stopwords.is_enabled());
//! ```

use crate::stemmer::StemmerKind;
use crate::stopwords::{LUCENE_AR_STOPWORDS, StopWordFilter};

/// Configuration for [`ArabicAnalyzer`](crate::ArabicAnalyzer).
///
/// The defaults match [`ArabicAnalyzerConfig::arabic_search`]: the
/// normalization stage is enabled with every normalization option on
/// (including the opt-in `ة → ه` and `ى → ي` mappings, matching the data
/// package reference configuration), the embedded 442-word default stop list
/// is active, and the light stemmer is selected.
///
/// Use [`ArabicAnalyzerConfig::lucene_compatible`] for the 88-word normalized
/// Lucene stop list, or [`ArabicAnalyzerConfig::minimal`] for tokenization
/// only. Pass a config directly to
/// [`ArabicAnalyzer::new`](crate::ArabicAnalyzer::new); the optional
/// [`ArabicAnalyzerBuilder`](crate::ArabicAnalyzerBuilder) can also be started
/// from a config with
/// [`ArabicAnalyzerBuilder::from_config`](crate::ArabicAnalyzerBuilder::from_config)
/// or `ArabicAnalyzerBuilder::from(config)`.
///
/// # Option effects
///
/// Each of the seven normalization options can be disabled individually.
/// These examples isolate the normalization stage by disabling stop words and
/// stemming; the default `arabic_search` preset has all seven options enabled.
///
/// ```
/// use tantivy_arabic_analyzer::{
///     ArabicAnalyzer, ArabicAnalyzerBuilder, ArabicAnalyzerConfig, StopWordFilter,
/// };
/// use tantivy_tokenizer_api::TokenStream;
///
/// fn tokens(config: ArabicAnalyzerConfig, input: &str) -> Vec<String> {
///     let mut analyzer = ArabicAnalyzer::new(config);
///     let mut stream = analyzer.token_stream(input);
///     let mut out = Vec::new();
///     while let Some(token) = stream.next() {
///         out.push(token.text.clone());
///     }
///     out
/// }
///
/// // Reference normalization (all seven options on), without stop words or
/// // stemming so each option's effect is visible on its own.
/// let base = || ArabicAnalyzerConfig {
///     stopwords: StopWordFilter::empty().with_enabled(false),
///     stemmer: None,
///     ..ArabicAnalyzerConfig::default()
/// };
///
/// // The default arabic_search preset runs the full pipeline.
/// assert_eq!(
///     tokens(ArabicAnalyzerConfig::default(), "والكتابُ في المكتبةِ"),
///     ["كتاب", "مكتب"]
/// );
///
/// // normalize=false skips NFC and all seven options.
/// let mut no_normalization = base();
/// no_normalization.normalize = false;
/// assert_eq!(tokens(no_normalization, "أحمد"), ["أحمد"]);
///
/// // strip_diacritics: كِتَاب → كتاب, هَٰذَا → هذا.
/// assert_eq!(tokens(base(), "كِتَاب هَٰذَا"), ["كتاب", "هذا"]);
/// assert_eq!(
///     tokens(
///         ArabicAnalyzerConfig {
///             strip_diacritics: false,
///             ..base()
///         },
///         "كِتَاب هَٰذَا"
///     ),
///     ["كِتَاب", "هَٰذَا"]
/// );
///
/// // strip_tatweel: كـــتاب → كتاب.
/// assert_eq!(tokens(base(), "كـــتاب"), ["كتاب"]);
/// assert_eq!(
///     tokens(
///         ArabicAnalyzerConfig {
///             strip_tatweel: false,
///             ..base()
///         },
///         "كـــتاب"
///     ),
///     ["كـــتاب"]
/// );
///
/// // normalize_alef: آ/أ/إ/ٱ → ا.
/// assert_eq!(tokens(base(), "أحمد"), ["احمد"]);
/// assert_eq!(
///     tokens(
///         ArabicAnalyzerConfig {
///             normalize_alef: false,
///             ..base()
///         },
///         "أحمد"
///     ),
///     ["أحمد"]
/// );
///
/// // normalize_ta_marbuta: ة → ه.
/// assert_eq!(tokens(base(), "مكتبة"), ["مكتبه"]);
/// assert_eq!(
///     tokens(
///         ArabicAnalyzerConfig {
///             normalize_ta_marbuta: false,
///             ..base()
///         },
///         "مكتبة"
///     ),
///     ["مكتبة"]
/// );
///
/// // normalize_alef_maksura: ى → ي.
/// assert_eq!(tokens(base(), "مصطفى"), ["مصطفي"]);
/// assert_eq!(
///     tokens(
///         ArabicAnalyzerConfig {
///             normalize_alef_maksura: false,
///             ..base()
///         },
///         "مصطفى"
///     ),
///     ["مصطفى"]
/// );
///
/// // lowercase_latin: ASCII A–Z → a–z.
/// assert_eq!(tokens(base(), "Hello"), ["hello"]);
/// assert_eq!(
///     tokens(
///         ArabicAnalyzerConfig {
///             lowercase_latin: false,
///             ..base()
///         },
///         "Hello"
///     ),
///     ["Hello"]
/// );
///
/// // normalize_digits: ٠–٩ and ۰–۹ → 0–9.
/// assert_eq!(tokens(base(), "١٢٣ ۱۲۳"), ["123", "123"]);
/// assert_eq!(
///     tokens(
///         ArabicAnalyzerConfig {
///             normalize_digits: false,
///             ..base()
///         },
///         "١٢٣ ۱۲۳"
///     ),
///     ["١٢٣", "۱۲۳"]
/// );
///
/// // The builder can also start from any config via From<ArabicAnalyzerConfig>.
/// let builder: ArabicAnalyzerBuilder = ArabicAnalyzerConfig::lucene_compatible().into();
/// assert_eq!(
///     builder.build().config(),
///     &ArabicAnalyzerConfig::lucene_compatible()
/// );
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArabicAnalyzerConfig {
    /// Whether the normalization stage runs at all.
    ///
    /// When `false`, the analyzer skips [`NormalizationFilter`] completely,
    /// so NFC recomposition and all seven mappings are not applied: `أحمد`
    /// stays `أحمد` instead of becoming `احمد`. The seven option flags below
    /// are ignored in that case.
    ///
    /// # Example
    ///
    /// ```
    /// use tantivy_arabic_analyzer::ArabicAnalyzerConfig;
    ///
    /// let config = ArabicAnalyzerConfig {
    ///     normalize: false,
    ///     ..ArabicAnalyzerConfig::default()
    /// };
    /// assert!(!config.normalize);
    /// ```
    ///
    /// [`NormalizationFilter`]: crate::NormalizationFilter
    pub normalize: bool,
    /// Removes Arabic diacritics (`U+064B`–`U+0652`) and the superscript
    /// alef (`U+0670`). Used only when [`Self::normalize`] is `true`.
    ///
    /// Effect: `كِتَاب` → `كتاب` and `هَٰذَا` → `هذا`. Disabling it keeps
    /// `كِتَاب` and `هَٰذَا` (with NFC still applied).
    ///
    /// # Example
    ///
    /// ```
    /// use tantivy_arabic_analyzer::ArabicAnalyzerConfig;
    ///
    /// let config = ArabicAnalyzerConfig {
    ///     strip_diacritics: false,
    ///     ..ArabicAnalyzerConfig::default()
    /// };
    /// assert!(!config.strip_diacritics);
    /// ```
    pub strip_diacritics: bool,
    /// Removes tatweel (`U+0640`). Used only when [`Self::normalize`] is
    /// `true`.
    ///
    /// Effect: `كـــتاب` → `كتاب`. Disabling it keeps `كـــتاب`.
    ///
    /// # Example
    ///
    /// ```
    /// use tantivy_arabic_analyzer::ArabicAnalyzerConfig;
    ///
    /// let config = ArabicAnalyzerConfig {
    ///     strip_tatweel: false,
    ///     ..ArabicAnalyzerConfig::default()
    /// };
    /// assert!(!config.strip_tatweel);
    /// ```
    pub strip_tatweel: bool,
    /// Maps `آ`, `أ`, `إ`, and `ٱ` to plain alef `ا`. Used only when
    /// [`Self::normalize`] is `true`.
    ///
    /// Effect: `أحمد` → `احمد` (also `آدم` → `ادم`, `إبراهيم` → `ابراهيم`,
    /// `ٱلكتاب` → `الكتاب`). Disabling it keeps `أحمد` after the other steps.
    ///
    /// # Example
    ///
    /// ```
    /// use tantivy_arabic_analyzer::ArabicAnalyzerConfig;
    ///
    /// let config = ArabicAnalyzerConfig {
    ///     normalize_alef: false,
    ///     ..ArabicAnalyzerConfig::default()
    /// };
    /// assert!(!config.normalize_alef);
    /// ```
    pub normalize_alef: bool,
    /// Maps ta marbuta `ة` to `ه`. Enabled in the `arabic_search` and
    /// `lucene_compatible` presets to match the data-package reference
    /// configuration; standalone [`NormalizationFilter::default`] leaves it
    /// off. Used only when [`Self::normalize`] is `true`.
    ///
    /// Effect: `مكتبة` → `مكتبه`. Disabling it keeps `مكتبة`. Note that the
    /// light stemmer still has `ة` in its suffix table, so `المكتبة` stems to
    /// `مكتب` either way.
    ///
    /// # Example
    ///
    /// ```
    /// use tantivy_arabic_analyzer::ArabicAnalyzerConfig;
    ///
    /// let config = ArabicAnalyzerConfig {
    ///     normalize_ta_marbuta: false,
    ///     ..ArabicAnalyzerConfig::default()
    /// };
    /// assert!(!config.normalize_ta_marbuta);
    /// ```
    ///
    /// [`NormalizationFilter::default`]: crate::NormalizationFilter::default
    pub normalize_ta_marbuta: bool,
    /// Maps alef maksura `ى` to `ي`. Enabled in the `arabic_search` and
    /// `lucene_compatible` presets to match the data-package reference
    /// configuration; standalone [`NormalizationFilter::default`] leaves it
    /// off. Used only when [`Self::normalize`] is `true`.
    ///
    /// Effect: `مصطفى` → `مصطفي`. Disabling it keeps `مصطفى`.
    ///
    /// # Example
    ///
    /// ```
    /// use tantivy_arabic_analyzer::ArabicAnalyzerConfig;
    ///
    /// let config = ArabicAnalyzerConfig {
    ///     normalize_alef_maksura: false,
    ///     ..ArabicAnalyzerConfig::default()
    /// };
    /// assert!(!config.normalize_alef_maksura);
    /// ```
    ///
    /// [`NormalizationFilter::default`]: crate::NormalizationFilter::default
    pub normalize_alef_maksura: bool,
    /// Lowercases ASCII Latin `A`–`Z`. Used only when [`Self::normalize`] is
    /// `true`.
    ///
    /// Effect: `Hello` → `hello` and `RUST` → `rust`. Disabling it keeps
    /// `Hello` and `RUST`. Lucene's `ArabicNormalizer` leaves Latin case
    /// unchanged; lowercasing is a documented project extension.
    ///
    /// # Example
    ///
    /// ```
    /// use tantivy_arabic_analyzer::ArabicAnalyzerConfig;
    ///
    /// let config = ArabicAnalyzerConfig {
    ///     lowercase_latin: false,
    ///     ..ArabicAnalyzerConfig::default()
    /// };
    /// assert!(!config.lowercase_latin);
    /// ```
    pub lowercase_latin: bool,
    /// Folds Arabic-Indic and Extended Arabic-Indic digits to ASCII `0`–`9`.
    /// Used only when [`Self::normalize`] is `true`.
    ///
    /// Effect: `١٢٣` → `123` and `۱۲۳` → `123`. Disabling it keeps `١٢٣`
    /// and `۱۲۳`. Lucene's `ArabicNormalizer` leaves Arabic-Indic digits
    /// unchanged; digit folding is a documented project extension.
    ///
    /// # Example
    ///
    /// ```
    /// use tantivy_arabic_analyzer::ArabicAnalyzerConfig;
    ///
    /// let config = ArabicAnalyzerConfig {
    ///     normalize_digits: false,
    ///     ..ArabicAnalyzerConfig::default()
    /// };
    /// assert!(!config.normalize_digits);
    /// ```
    pub normalize_digits: bool,
    /// Stop-word filter configuration.
    ///
    /// The stage runs only when [`StopWordFilter::is_enabled`] returns
    /// `true`; when disabled, tokens pass through unchanged. The
    /// `arabic_search` preset uses [`StopWordFilter::default`] (442 words),
    /// `lucene_compatible` uses the 88-word [`LUCENE_AR_STOPWORDS`] list, and
    /// `minimal` disables the filter. For example, with `arabic_search`,
    /// `في` is removed from `والكتابُ في المكتبةِ`.
    ///
    /// # Example
    ///
    /// ```
    /// use tantivy_arabic_analyzer::{ArabicAnalyzerConfig, StopWordFilter};
    ///
    /// let config = ArabicAnalyzerConfig {
    ///     stopwords: StopWordFilter::empty().with_stopwords(["في", "على"]),
    ///     ..ArabicAnalyzerConfig::default()
    /// };
    /// assert_eq!(config.stopwords.custom_stopword_count(), 2);
    /// assert!(!config.stopwords.uses_default_stopwords());
    /// ```
    pub stopwords: StopWordFilter,
    /// Stemming algorithm, or `None` to leave tokens unstemmed.
    ///
    /// [`StemmerKind::Light`] is used by `arabic_search` and
    /// `lucene_compatible`; it turns `المدرسون` into `مدرس` and `والكتاب`
    /// into `كتاب`. With the optional `snowball` feature,
    /// `StemmerKind::Snowball` can be selected as well. `None` disables the
    /// stemming stage.
    ///
    /// # Example
    ///
    /// ```
    /// use tantivy_arabic_analyzer::{ArabicAnalyzerConfig, StemmerKind};
    ///
    /// let config = ArabicAnalyzerConfig {
    ///     stemmer: Some(StemmerKind::Light),
    ///     ..ArabicAnalyzerConfig::default()
    /// };
    /// assert_eq!(config.stemmer, Some(StemmerKind::Light));
    ///
    /// let unstemmed = ArabicAnalyzerConfig {
    ///     stemmer: None,
    ///     ..ArabicAnalyzerConfig::default()
    /// };
    /// assert_eq!(unstemmed.stemmer, None);
    /// ```
    pub stemmer: Option<StemmerKind>,
}

impl Default for ArabicAnalyzerConfig {
    fn default() -> Self {
        Self::arabic_search()
    }
}

impl ArabicAnalyzerConfig {
    /// Returns the default Arabic search preset.
    ///
    /// This preset enables the normalization stage with all seven options on
    /// (including `ة → ه` and `ى → ي`, matching the data-package reference
    /// configuration), keeps the embedded 442-word default stop list, and
    /// selects the light stemmer. It is identical to
    /// [`ArabicAnalyzerConfig::default`].
    ///
    /// # Example
    ///
    /// ```
    /// use tantivy_arabic_analyzer::{ArabicAnalyzerConfig, StemmerKind};
    ///
    /// let preset = ArabicAnalyzerConfig::arabic_search();
    /// assert_eq!(preset, ArabicAnalyzerConfig::default());
    /// assert_eq!(preset.stemmer, Some(StemmerKind::Light));
    /// assert!(preset.stopwords.uses_default_stopwords());
    /// ```
    pub fn arabic_search() -> Self {
        Self {
            normalize: true,
            strip_diacritics: true,
            strip_tatweel: true,
            normalize_alef: true,
            normalize_ta_marbuta: true,
            normalize_alef_maksura: true,
            lowercase_latin: true,
            normalize_digits: true,
            stopwords: StopWordFilter::default(),
            stemmer: Some(StemmerKind::Light),
        }
    }

    /// Returns the Lucene-compatible preset.
    ///
    /// It uses the same normalization options and light stemmer as
    /// [`ArabicAnalyzerConfig::arabic_search`], but replaces the stop list
    /// with the 88 normalized words of [`LUCENE_AR_STOPWORDS`]
    /// (`data/stopwords/lucene-ar-normalized.txt`).
    ///
    /// # Example
    ///
    /// ```
    /// use tantivy_arabic_analyzer::ArabicAnalyzerConfig;
    ///
    /// let preset = ArabicAnalyzerConfig::lucene_compatible();
    /// assert!(preset.normalize);
    /// assert_eq!(preset.stopwords.custom_stopword_count(), 88);
    /// assert!(!preset.stopwords.uses_default_stopwords());
    /// ```
    pub fn lucene_compatible() -> Self {
        Self {
            stopwords: StopWordFilter::empty().with_stopwords(LUCENE_AR_STOPWORDS),
            ..Self::arabic_search()
        }
    }

    /// Returns the minimal preset: tokenization only.
    ///
    /// The normalization stage, stop-word filter, and stemmer are all
    /// disabled, so the analyzer returns exactly the tokens produced by
    /// [`ArabicTokenizer`](crate::ArabicTokenizer), including diacritics and
    /// original letter forms.
    ///
    /// # Example
    ///
    /// ```
    /// use tantivy_arabic_analyzer::ArabicAnalyzerConfig;
    ///
    /// let preset = ArabicAnalyzerConfig::minimal();
    /// assert!(!preset.normalize);
    /// assert_eq!(preset.stemmer, None);
    /// assert!(!preset.stopwords.is_enabled());
    /// ```
    pub fn minimal() -> Self {
        Self {
            normalize: false,
            strip_diacritics: false,
            strip_tatweel: false,
            normalize_alef: false,
            normalize_ta_marbuta: false,
            normalize_alef_maksura: false,
            lowercase_latin: false,
            normalize_digits: false,
            stopwords: StopWordFilter::empty().with_enabled(false),
            stemmer: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::ArabicAnalyzerConfig;
    use crate::stemmer::StemmerKind;

    #[test]
    fn default_matches_arabic_search_preset() {
        let default = ArabicAnalyzerConfig::default();
        assert_eq!(default, ArabicAnalyzerConfig::arabic_search());
        assert!(default.normalize);
        assert!(default.strip_diacritics);
        assert!(default.strip_tatweel);
        assert!(default.normalize_alef);
        assert!(default.normalize_ta_marbuta);
        assert!(default.normalize_alef_maksura);
        assert!(default.lowercase_latin);
        assert!(default.normalize_digits);
        assert_eq!(default.stemmer, Some(StemmerKind::Light));
        assert!(default.stopwords.is_enabled());
        assert!(default.stopwords.uses_default_stopwords());
        assert!(!default.stopwords.uses_iso_stopwords());
        assert_eq!(default.stopwords.custom_stopword_count(), 0);
    }

    #[test]
    fn lucene_compatible_uses_the_88_word_list() {
        let lucene = ArabicAnalyzerConfig::lucene_compatible();
        assert!(lucene.normalize);
        assert!(lucene.strip_diacritics);
        assert!(lucene.strip_tatweel);
        assert!(lucene.normalize_alef);
        assert!(lucene.normalize_ta_marbuta);
        assert!(lucene.normalize_alef_maksura);
        assert!(lucene.lowercase_latin);
        assert!(lucene.normalize_digits);
        assert_eq!(lucene.stemmer, Some(StemmerKind::Light));
        assert!(lucene.stopwords.is_enabled());
        assert!(!lucene.stopwords.uses_default_stopwords());
        assert!(!lucene.stopwords.uses_iso_stopwords());
        assert_eq!(lucene.stopwords.custom_stopword_count(), 88);
        assert_ne!(lucene, ArabicAnalyzerConfig::arabic_search());
    }

    #[test]
    fn minimal_disables_every_stage_and_option() {
        let minimal = ArabicAnalyzerConfig::minimal();
        assert!(!minimal.normalize);
        assert!(!minimal.strip_diacritics);
        assert!(!minimal.strip_tatweel);
        assert!(!minimal.normalize_alef);
        assert!(!minimal.normalize_ta_marbuta);
        assert!(!minimal.normalize_alef_maksura);
        assert!(!minimal.lowercase_latin);
        assert!(!minimal.normalize_digits);
        assert_eq!(minimal.stemmer, None);
        assert!(!minimal.stopwords.is_enabled());
        assert!(!minimal.stopwords.uses_default_stopwords());
        assert!(!minimal.stopwords.uses_iso_stopwords());
        assert_eq!(minimal.stopwords.custom_stopword_count(), 0);
    }
}
