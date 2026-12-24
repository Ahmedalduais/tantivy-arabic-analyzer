//! Light Arabic stemmer modeled on Apache Lucene's `ArabicStemmer`.
//!
//! This module is a literal translation of Lucene's `ArabicStemmer`
//! (Apache-2.0, `lucene/analysis/common/src/java/org/apache/lucene/analysis/ar/ArabicStemmer.java`)
//! and mirrors `light_stem` in `data/tools/build_data.py`, the reference that
//! generated `data/golden/stemming.tsv` (21 Lucene pairs + 28 project cases).
//!
//! # Algorithm
//!
//! The stemmer runs on token text that has already been normalized (diacritics
//! and tatweel removed, letter forms unified). It performs **one pass** over
//! the prefix table and **one pass** over the suffix table. All lengths are
//! counted in Unicode scalar values (`char`s), exactly like Lucene's `char[]`
//! length.
//!
//! 1. **Prefix** ([`LIGHT_PREFIXES`], in order): `ال`, `وال`, `بال`, `كال`,
//!    `فال`, `لل`, then the single-letter conjunction `و`. The first prefix
//!    that matches is removed and the loop stops. Bare `ب`, `ك`, and `ف` are
//!    not prefixes in Lucene and are intentionally absent here.
//!    - A one-character prefix (`و`) requires at least **4** characters in the
//!      word (leaving at least 3).
//!    - Any other prefix requires at least `prefix length + 2` characters
//!      (so `ال` and `لل` need 4, and `وال`/`بال`/`كال`/`فال` need 5).
//! 2. **Suffix** ([`LIGHT_SUFFIXES`], in order): `ها`, `ان`, `ات`, `ون`, `ين`,
//!    `يه`, `ية`, `ه`, `ة`, `ي`. Every suffix is tried against the current
//!    stem, and each match is removed before moving on to the next suffix in
//!    the same pass (so more than one suffix can be removed, e.g. `ساهدهات`
//!    → `ساهد`). A suffix of length `n` is removed only when the current stem
//!    has at least `n + 2` characters, so at least two characters survive any
//!    suffix cut.
//!
//! Because a prefix is removed at most once and the suffix table is scanned
//! only once, the stemmer is **not idempotent**: `وبالكتاب` → `بالكتاب` in one
//! pass and `بالكتاب` → `كتاب` in a second pass. Short words, Latin letters,
//! and digits do not match any Arabic prefix or suffix and are left untouched.
//!
//! # Example
//!
//! ```
//! use tantivy_arabic_analyzer::light_stem;
//!
//! assert_eq!(light_stem("الكتاب"), "كتاب");
//! assert_eq!(light_stem("المكتبات"), "مكتب");
//! assert_eq!(light_stem("المكتبه"), "مكتب");
//! assert_eq!(light_stem("اللغة"), "لغ");
//! // One pass only: the single-letter و is removed and the rest is kept.
//! assert_eq!(light_stem("وبالكتاب"), "بالكتاب");
//! assert_eq!(light_stem("بالكتاب"), "كتاب");
//! assert_eq!(light_stem("كتب"), "كتب");
//! ```

use std::ops::Range;

/// Prefixes removed by the light stemmer, in Lucene's matching order:
/// `ال`, `وال`, `بال`, `كال`, `فال`, `لل`, then the single-letter conjunction
/// `و`.
///
/// Only the first matching prefix is removed per pass. Bare `ب`, `ك`, and `ف`
/// are intentionally absent, matching Lucene's `ArabicStemmer`.
///
/// # Example
///
/// ```
/// use tantivy_arabic_analyzer::LIGHT_PREFIXES;
///
/// assert_eq!(LIGHT_PREFIXES.len(), 7);
/// assert!(LIGHT_PREFIXES.contains(&"وال"));
/// ```
pub const LIGHT_PREFIXES: [&str; 7] = ["ال", "وال", "بال", "كال", "فال", "لل", "و"];

/// Suffixes removed by the light stemmer, in Lucene's matching order:
/// `ها`, `ان`, `ات`, `ون`, `ين`, `يه`, `ية`, `ه`, `ة`, `ي`.
///
/// Every matching suffix is removed in a single scan of the table, so a word
/// can lose more than one suffix in the same pass.
///
/// # Example
///
/// ```
/// use tantivy_arabic_analyzer::LIGHT_SUFFIXES;
///
/// assert_eq!(LIGHT_SUFFIXES.len(), 10);
/// assert!(LIGHT_SUFFIXES.contains(&"ات"));
/// ```
pub const LIGHT_SUFFIXES: [&str; 10] = ["ها", "ان", "ات", "ون", "ين", "يه", "ية", "ه", "ة", "ي"];

/// Returns the minimum word length (in `char`s) required to remove `prefix`.
///
/// A one-character prefix requires at least 4 characters; any other prefix
/// requires at least `prefix length + 2` (Lucene's `startsWithCheckLength`).
fn prefix_min_chars(prefix: &str) -> usize {
    let prefix_chars = prefix.chars().count();
    if prefix_chars == 1 {
        4
    } else {
        prefix_chars + 2
    }
}

/// Returns the minimum stem length (in `char`s) required to remove `suffix`:
/// `suffix length + 2`, so at least two characters always survive the cut
/// (Lucene's `endsWithCheckLength`).
fn suffix_min_chars(suffix: &str) -> usize {
    suffix.chars().count() + 2
}

/// Computes the byte range of the light stem inside `word`.
///
/// The result is always a contiguous subslice of `word`: prefixes are removed
/// from the front and suffixes from the back, and no character is rewritten.
pub(crate) fn light_stem_range(word: &str) -> Range<usize> {
    let mut start = 0;
    let mut stem = word;
    let mut chars = word.chars().count();

    // One prefix at most: the first table entry that matches and passes the
    // length check is removed, then the loop stops.
    for prefix in LIGHT_PREFIXES {
        if chars >= prefix_min_chars(prefix)
            && let Some(rest) = stem.strip_prefix(prefix)
        {
            stem = rest;
            start += prefix.len();
            chars -= prefix.chars().count();
            break;
        }
    }

    // Single scan over the suffix table: every matching suffix is removed and
    // the check continues on the shortened stem with the next table entry.
    for suffix in LIGHT_SUFFIXES {
        if chars >= suffix_min_chars(suffix)
            && let Some(rest) = stem.strip_suffix(suffix)
        {
            stem = rest;
            chars -= suffix.chars().count();
        }
    }

    start..start + stem.len()
}

/// Returns the light stem of `word` as a subslice of the input.
///
/// `word` is expected to be a normalized token (after
/// [`NormalizationFilter`](crate::NormalizationFilter)). The function never
/// allocates and never rewrites characters; it only trims a matching prefix
/// and matching suffixes according to [`LIGHT_PREFIXES`] and
/// [`LIGHT_SUFFIXES`].
///
/// # Example
///
/// ```
/// use tantivy_arabic_analyzer::light_stem;
///
/// assert_eq!(light_stem("والكتاب"), "كتاب");
/// assert_eq!(light_stem("المكتبات"), "مكتب");
/// assert_eq!(light_stem("جامعة"), "جامع");
/// assert_eq!(light_stem("مصطفي"), "مصطف");
/// assert_eq!(light_stem("الو"), "الو");
/// assert_eq!(light_stem("English"), "English");
/// assert_eq!(light_stem("1234"), "1234");
/// ```
pub fn light_stem(word: &str) -> &str {
    &word[light_stem_range(word)]
}

#[cfg(test)]
mod tests {
    use super::{LIGHT_PREFIXES, LIGHT_SUFFIXES, light_stem, prefix_min_chars, suffix_min_chars};

    #[test]
    fn tables_match_lucene_order() {
        assert_eq!(
            LIGHT_PREFIXES,
            ["ال", "وال", "بال", "كال", "فال", "لل", "و"]
        );
        assert_eq!(
            LIGHT_SUFFIXES,
            ["ها", "ان", "ات", "ون", "ين", "يه", "ية", "ه", "ة", "ي"]
        );
        // Bare ب/ك/ف are not prefixes in Lucene.
        for bare in ["ب", "ك", "ف"] {
            assert!(!LIGHT_PREFIXES.contains(&bare));
        }
    }

    #[test]
    fn prefix_length_rules_cover_every_prefix() {
        for prefix in LIGHT_PREFIXES {
            let prefix_chars = prefix.chars().count();
            let expected_min = if prefix_chars == 1 {
                4
            } else {
                prefix_chars + 2
            };
            assert_eq!(prefix_min_chars(prefix), expected_min, "prefix {prefix}");

            // At the minimum length the prefix is removed, leaving two chars
            // (for و, three chars before the suffix pass).
            let mut word = String::from(prefix);
            word.push_str("كتب");
            assert_eq!(
                light_stem(&word),
                "كتب",
                "prefix {prefix} should be removed from {word}"
            );

            // One character shorter than the minimum the prefix stays. (For
            // the و table entry the word may still be shortened via the
            // suffix table, so only check words it cannot touch.)
            let mut too_short = String::from(prefix);
            too_short.push('ت');
            if prefix == "و" {
                // 2 chars: the و rule requires 4, suffixes need 3+.
                assert_eq!(light_stem(&too_short), too_short);
                assert_eq!(light_stem("وكت"), "وكت");
            } else if prefix == "وال" {
                // 4 chars: وال is rejected (needs 5), then the single و entry
                // still matches (needs 4) and removes only و.
                assert_eq!(light_stem(&too_short), "الت", "word {too_short}");
            } else {
                // 3 chars for a 2-char prefix (الك / للك), or 4 chars for a
                // 3-char prefix starting with bare ب/ك/ف (بالت / كالت / فالت):
                // no prefix matches and no suffix matches.
                assert_eq!(light_stem(&too_short), too_short, "word {too_short}");
            }
        }
        assert_eq!(light_stem("بكتاب"), "بكتاب");
        assert_eq!(light_stem("ككتاب"), "ككتاب");
        assert_eq!(light_stem("فكتاب"), "فكتاب");
    }

    #[test]
    fn suffix_length_rules_cover_every_suffix() {
        for suffix in LIGHT_SUFFIXES {
            let suffix_chars = suffix.chars().count();
            assert_eq!(
                suffix_min_chars(suffix),
                suffix_chars + 2,
                "suffix {suffix}"
            );

            // At the minimum length the suffix is removed, leaving a 2-char stem.
            let mut word = String::from("بت");
            word.push_str(suffix);
            let expected: String = word
                .chars()
                .take(word.chars().count() - suffix_chars)
                .collect();
            assert_eq!(expected.chars().count(), 2);
            assert_eq!(
                light_stem(&word),
                expected,
                "suffix {suffix} should be removed from {word}"
            );
        }

        // Concrete boundary words: a 2-char word is never cut, a 3-char word
        // only loses a 1-char suffix.
        assert_eq!(light_stem("في"), "في");
        assert_eq!(light_stem("به"), "به");
        assert_eq!(light_stem("بها"), "بها");
        assert_eq!(light_stem("بته"), "بت");
        assert_eq!(light_stem("بتها"), "بت");
        assert_eq!(light_stem("بتهات"), "بت");
    }

    #[test]
    fn cascades_suffixes_and_stops_after_one_prefix() {
        // Two suffixes are removed in the same table scan: ات then ه.
        assert_eq!(light_stem("ساهدهات"), "ساهد");
        assert_eq!(light_stem("المكتبه"), "مكتب");
        assert_eq!(light_stem("المكتبات"), "مكتب");
        assert_eq!(light_stem("اللغه"), "لغ");
        assert_eq!(light_stem("الو"), "الو");
        assert_eq!(light_stem("كالحسن"), "حسن");
        assert_eq!(light_stem("فالحسن"), "حسن");
        assert_eq!(light_stem("للاخر"), "اخر");

        // Only one prefix is removed: the remaining بال is not removed again.
        assert_eq!(light_stem("وبالكتاب"), "بالكتاب");
        assert_eq!(light_stem("بالكتاب"), "كتاب");
        assert_eq!(light_stem("كتاب"), "كتاب");

        // Latin letters, digits, and short words are untouched.
        for unchanged in ["كتب", "أب", "في", "English", "hello", "1234", ""] {
            assert_eq!(light_stem(unchanged), unchanged);
        }
    }
}
