//! Optional Arabic Snowball stemmer (requires the `snowball` feature).
//!
//! This module exposes the Arabic Snowball algorithm bundled by the
//! [`tantivy-stemmers`] crate (BSD-3-Clause, Snowball algorithm by Assem
//! Chelli and Abdelkrim Aries). It is available only when the crate is built
//! with the `snowball` feature and is never pulled in by a default build.
//!
//! Snowball is more aggressive than the default light stemmer: it removes
//! more prefixes and suffixes, including verb endings, and normalizes some
//! hamza forms and final alef maksura internally. That groups more spelling
//! variants together (broader recall) at the cost of some precision, because
//! it can also shorten words past their root (for example `برمجة` → `رمج`).
//!
//! Use it as a [`TokenFilter`](tantivy_tokenizer_api::TokenFilter) through
//! [`StemmerFilter`](crate::StemmerFilter) with
//! [`StemmerKind::Snowball`](crate::StemmerKind::Snowball), placed after
//! [`NormalizationFilter`](crate::NormalizationFilter) like the light stemmer.
//!
//! No Snowball test data is copied into this repository: the upstream
//! `snowball-data/arabic` word lists are GPLv3+, so the examples and tests in
//! this crate are original.
//!
//! [`tantivy-stemmers`]: https://crates.io/crates/tantivy-stemmers
//!
//! # Example
//!
//! ```
//! use tantivy_arabic_analyzer::snowball_stem;
//!
//! assert_eq!(snowball_stem("المكتبات"), "مكتب");
//! assert_eq!(snowball_stem("المدرسون"), "مدرس");
//! assert_eq!(snowball_stem("المعلمات"), "معلم");
//! assert_eq!(snowball_stem("المستخدمين"), "مستخدم");
//! assert_eq!(snowball_stem("الاختبارات"), "اختبار");
//! ```

use std::borrow::Cow;

/// Stems an Arabic token with the Snowball Arabic algorithm.
///
/// Expects normalized token text (run it after
/// [`NormalizationFilter`](crate::NormalizationFilter)); Snowball also
/// normalizes some hamza forms and final alef maksura internally. The returned
/// [`Cow`] borrows `input` when the algorithm leaves its internal buffer
/// untouched and allocates otherwise, so compare the stem text rather than the
/// `Cow` variant to decide whether the token changed.
///
/// Unlike [`light_stem`](super::light_stem), Snowball is more aggressive: it
/// strips more prefixes and suffixes and can also remove root letters. It is
/// intended for callers who prefer broader recall over the precision of the
/// default light stemmer.
///
/// # Example
///
/// ```
/// use tantivy_arabic_analyzer::snowball_stem;
///
/// assert_eq!(snowball_stem("المكتبات"), "مكتب");
/// assert_eq!(snowball_stem("كتبوا"), "كتب");
/// assert_eq!(snowball_stem("1234"), "1234");
/// ```
pub fn snowball_stem(input: &str) -> Cow<'_, str> {
    tantivy_stemmers::algorithms::arabic(input)
}

#[cfg(test)]
mod tests {
    use std::borrow::Cow;

    use super::snowball_stem;

    #[test]
    fn borrows_unchanged_words_and_owns_changed_stems() {
        let unchanged = snowball_stem("كتب");
        assert!(matches!(unchanged, Cow::Borrowed("كتب")));
        let unchanged_latin = snowball_stem("English");
        assert!(matches!(unchanged_latin, Cow::Borrowed("English")));
        let unchanged_digits = snowball_stem("1234");
        assert!(matches!(unchanged_digits, Cow::Borrowed("1234")));

        let changed = snowball_stem("المكتبات");
        assert!(matches!(changed, Cow::Owned(_)));
        assert_eq!(changed, "مكتب");
    }
}
