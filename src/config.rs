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
/// [`ArabicAnalyzerBuilder::from_config`](crate::ArabicAnalyzerBuilder::from_config).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArabicAnalyzerConfig {
    /// Whether the normalization stage runs at all.
    ///
    /// When `false`, the analyzer skips [`NormalizationFilter`] completely,
    /// so NFC recomposition and all seven mappings are not applied.
    ///
    /// [`NormalizationFilter`]: crate::NormalizationFilter
    pub normalize: bool,
    /// Removes Arabic diacritics (`U+064B`–`U+0652`) and the superscript
    /// alef (`U+0670`). Used only when [`Self::normalize`] is `true`.
    pub strip_diacritics: bool,
    /// Removes tatweel (`U+0640`). Used only when [`Self::normalize`] is
    /// `true`.
    pub strip_tatweel: bool,
    /// Maps `آ`, `أ`, `إ`, and `ٱ` to plain alef `ا`. Used only when
    /// [`Self::normalize`] is `true`.
    pub normalize_alef: bool,
    /// Maps ta marbuta `ة` to `ه`. Enabled in the `arabic_search` and
    /// `lucene_compatible` presets to match the data-package reference
    /// configuration; standalone [`NormalizationFilter::default`] leaves it
    /// off. Used only when [`Self::normalize`] is `true`.
    ///
    /// [`NormalizationFilter::default`]: crate::NormalizationFilter::default
    pub normalize_ta_marbuta: bool,
    /// Maps alef maksura `ى` to `ي`. Enabled in the `arabic_search` and
    /// `lucene_compatible` presets to match the data-package reference
    /// configuration; standalone [`NormalizationFilter::default`] leaves it
    /// off. Used only when [`Self::normalize`] is `true`.
    ///
    /// [`NormalizationFilter::default`]: crate::NormalizationFilter::default
    pub normalize_alef_maksura: bool,
    /// Lowercases ASCII Latin `A`–`Z`. Used only when [`Self::normalize`] is
    /// `true`.
    pub lowercase_latin: bool,
    /// Folds Arabic-Indic and Extended Arabic-Indic digits to ASCII `0`–`9`.
    /// Used only when [`Self::normalize`] is `true`.
    pub normalize_digits: bool,
    /// Stop-word filter configuration.
    ///
    /// The stage runs only when [`StopWordFilter::is_enabled`] returns
    /// `true`; when disabled, tokens pass through unchanged. The
    /// `arabic_search` preset uses [`StopWordFilter::default`] (442 words),
    /// `lucene_compatible` uses the 88-word [`LUCENE_AR_STOPWORDS`] list, and
    /// `minimal` disables the filter.
    pub stopwords: StopWordFilter,
    /// Stemming algorithm, or `None` to leave tokens unstemmed.
    ///
    /// [`StemmerKind::Light`] is used by `arabic_search` and
    /// `lucene_compatible`. With the optional `snowball` feature,
    /// `StemmerKind::Snowball` can be selected as well.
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
