#![cfg(feature = "snowball")]

//! Integration tests for the optional Snowball stemmer (`snowball` feature).
//!
//! Every example below is an original project case; no upstream
//! `snowball-data` fixtures (GPLv3+) are copied into this repository.

use std::borrow::Cow;

use tantivy::tokenizer::{TextAnalyzer, Token};
use tantivy_arabic_analyzer::{
    ArabicTokenizer, NormalizationFilter, StemmerFilter, StemmerKind, light_stem, snowball_stem,
};
use tantivy_tokenizer_api::TokenStream;

fn snowball_filter() -> StemmerFilter {
    StemmerFilter::default().with_kind(StemmerKind::Snowball)
}

fn reference_normalization() -> NormalizationFilter {
    NormalizationFilter::default()
        .normalize_ta_marbuta(true)
        .normalize_alef_maksura(true)
}

fn collect(analyzer: &mut TextAnalyzer, input: &str) -> Vec<Token> {
    let mut stream = analyzer.token_stream(input);
    let mut tokens = Vec::new();
    while let Some(token) = stream.next() {
        tokens.push(token.clone());
    }
    tokens
}

fn normalized_tokens(input: &str, normalization: NormalizationFilter) -> Vec<Token> {
    let mut analyzer = TextAnalyzer::builder(ArabicTokenizer::new())
        .filter(normalization)
        .build();
    collect(&mut analyzer, input)
}

fn stemmed_tokens(
    input: &str,
    normalization: NormalizationFilter,
    filter: StemmerFilter,
) -> Vec<Token> {
    let mut analyzer = TextAnalyzer::builder(ArabicTokenizer::new())
        .filter(normalization)
        .filter(filter)
        .build();
    collect(&mut analyzer, input)
}

fn stemmed(input: &str, normalization: NormalizationFilter, filter: StemmerFilter) -> Vec<String> {
    stemmed_tokens(input, normalization, filter)
        .into_iter()
        .map(|token| token.text)
        .collect()
}

fn assert_snowball(input: &str, normalization: NormalizationFilter, expected: &[&str]) {
    let actual = stemmed(input, normalization, snowball_filter());
    let expected: Vec<String> = expected.iter().map(|word| (*word).to_owned()).collect();
    assert_eq!(
        actual, expected,
        "unexpected Snowball stemming for {input:?}"
    );
}

#[test]
fn snowball_kind_and_filter_defaults() {
    assert_eq!(StemmerKind::default(), StemmerKind::Light);

    let default_filter = StemmerFilter::default();
    assert_eq!(default_filter.kind(), StemmerKind::Light);
    assert_eq!(StemmerFilter::new().kind(), StemmerKind::Light);

    let snowball = snowball_filter();
    assert_eq!(snowball.kind(), StemmerKind::Snowball);
    assert_ne!(snowball, default_filter);
    assert_eq!(
        StemmerFilter::new().with_kind(StemmerKind::Snowball),
        snowball
    );

    const SNOWBALL: StemmerFilter = StemmerFilter::new().with_kind(StemmerKind::Snowball);
    assert_eq!(SNOWBALL.kind(), StemmerKind::Snowball);
}

#[test]
fn original_snowball_examples() {
    // Original examples written for this project (not from snowball-data).
    for (input, expected) in [
        ("المكتبات", "مكتب"),
        ("المدرسون", "مدرس"),
        ("المعلمات", "معلم"),
        ("المستخدمين", "مستخدم"),
        ("الاختبارات", "اختبار"),
        ("العربية", "عرب"),
        ("الباحثين", "باحث"),
        ("كتبوا", "كتب"),
        ("مكتبتهم", "مكتب"),
    ] {
        assert_eq!(snowball_stem(input), expected, "input {input}");
    }

    let borrowed = snowball_stem("كتب");
    assert!(matches!(borrowed, Cow::Borrowed("كتب")));
    assert_eq!(borrowed, "كتب");

    let changed = snowball_stem("المكتبات");
    assert!(matches!(changed, Cow::Owned(_)));
    assert_eq!(changed, "مكتب");
}

#[test]
fn pipeline_with_default_normalization() {
    let default = NormalizationFilter::default();
    for (input, expected) in [
        ("الكتاب", "كتاب"),
        ("المكتبات", "مكتب"),
        ("المكتبة", "مكتب"),
        // Snowball removes ة from a defined noun but does not remove ه.
        ("المكتبه", "مكتبه"),
        ("المدرسون", "مدرس"),
        ("المعلمات", "معلم"),
        ("الاختبارات", "اختبار"),
        ("المستخدمين", "مستخدم"),
        ("الباحثين", "باحث"),
        ("العربية", "عرب"),
        ("جامعة", "جامع"),
        ("كبيرة", "كبير"),
        ("كتب", "كتب"),
        ("في", "في"),
        ("English", "english"),
        ("1234", "1234"),
    ] {
        assert_snowball(input, default.clone(), &[expected]);
    }
}

#[test]
fn snowball_compares_with_light_stemmer() {
    let default = NormalizationFilter::default();
    // (input, light stem, Snowball stem) under default normalization.
    for (input, light, snowball) in [
        ("الكتاب", "كتاب", "كتاب"),
        ("المكتبة", "مكتب", "مكتب"),
        ("المكتبات", "مكتب", "مكتب"),
        ("المدرسون", "مدرس", "مدرس"),
        ("المعلمات", "معلم", "معلم"),
        // Snowball broadens recall on verb and pronoun endings.
        ("مكتبتهم", "مكتبتهم", "مكتب"),
        ("كتبوا", "كتبوا", "كتب"),
        ("يستخدم", "يستخدم", "استخدم"),
        // Snowball can also over-stem compared with the conservative light stemmer.
        ("برمجة", "برمج", "رمج"),
        ("مشروبات", "مشروب", "مشروبا"),
        ("معلومات", "معلوم", "معلوما"),
        ("ساهدهات", "ساهد", "ساهدها"),
        ("اللغة", "لغ", "اللغ"),
        ("وحسن", "حسن", "وحس"),
        ("والمكتبة", "مكتب", "والمكتب"),
        ("والكتاب", "كتاب", "والكتاب"),
        // Snowball normalizes final alef maksura to yeh as part of stemming.
        ("مصطفى", "مصطفى", "مصطفي"),
        ("الموسيقى", "موسيقى", "موسيقي"),
        ("أبحاث", "ابحاث", "ابحاث"),
    ] {
        assert_eq!(
            stemmed(input, default.clone(), StemmerFilter::default()),
            [light],
            "light stemmer for {input}"
        );
        assert_eq!(
            stemmed(input, default.clone(), snowball_filter()),
            [snowball],
            "Snowball stemmer for {input}"
        );
    }
}

#[test]
fn reference_normalization_interacts_with_snowball() {
    let reference = reference_normalization();

    assert_snowball("مصطفى", reference.clone(), &["مصطف"]);
    assert_snowball("الموسيقى", reference.clone(), &["موسيق"]);
    assert_snowball("المكتبات", reference.clone(), &["مكتب"]);
    assert_snowball("المدرسون", reference.clone(), &["مدرس"]);
    assert_snowball("المعلمات", reference.clone(), &["معلم"]);
    assert_snowball("برمجة", reference.clone(), &["رمج"]);

    // Snowball removes ة from a defined noun, but not ه; mapping ة -> ه before
    // stemming therefore changes the result relative to the crate default.
    assert_snowball("المكتبة", NormalizationFilter::default(), &["مكتب"]);
    assert_snowball("المكتبة", reference.clone(), &["مكتبه"]);
    assert_snowball("اللغة", reference.clone(), &["لغه"]);

    // The light stemmer still removes ه/ة through its suffix table.
    assert_eq!(
        stemmed("المكتبة", reference, StemmerFilter::default()),
        ["مكتب"]
    );
}

#[test]
fn preserves_offsets_positions_and_never_drops_tokens() {
    let input = "المكتباتُ في المكتبةِ، والكتابُ";
    let default = NormalizationFilter::default();
    let before = normalized_tokens(input, default.clone());
    let after = stemmed_tokens(input, default.clone(), snowball_filter());

    assert_eq!(before.len(), 4);
    assert_eq!(after.len(), before.len());
    let texts: Vec<&str> = after.iter().map(|token| token.text.as_str()).collect();
    assert_eq!(texts, ["مكتب", "في", "مكتب", "والكتاب"]);

    for (plain, stemmed) in before.iter().zip(&after) {
        assert_eq!(plain.offset_from, stemmed.offset_from);
        assert_eq!(plain.offset_to, stemmed.offset_to);
        assert_eq!(plain.position, stemmed.position);
        assert_eq!(plain.position_length, stemmed.position_length);
        assert!(input.get(plain.offset_from..plain.offset_to).is_some());
    }

    assert!(stemmed_tokens("", default, snowball_filter()).is_empty());
}

#[test]
fn light_is_still_default_with_snowball_feature_enabled() {
    let default = NormalizationFilter::default();
    for (input, expected) in [
        ("الكتاب", "كتاب"),
        ("والكتاب", "كتاب"),
        ("بالكتاب", "كتاب"),
        ("وبالكتاب", "بالكتاب"),
        ("المكتبة", "مكتب"),
        ("المكتبه", "مكتب"),
        ("المكتبات", "مكتب"),
        ("المدرسون", "مدرس"),
        ("المعلمات", "معلم"),
        ("مصطفى", "مصطفى"),
        ("اللغة", "لغ"),
        ("كتب", "كتب"),
        ("في", "في"),
        ("English", "english"),
        ("1234", "1234"),
    ] {
        assert_eq!(
            stemmed(input, default.clone(), StemmerFilter::default()),
            [expected],
            "default filter for {input}"
        );
        assert_eq!(
            stemmed(input, default.clone(), StemmerFilter::new()),
            [expected],
            "new filter for {input}"
        );
    }

    assert_eq!(light_stem("المكتبات"), "مكتب");
    assert_eq!(light_stem("وبالكتاب"), "بالكتاب");
}

#[test]
fn snowball_tokenizer_reuses_state_across_streams() {
    let mut analyzer = TextAnalyzer::builder(ArabicTokenizer::new())
        .filter(NormalizationFilter::default())
        .filter(snowball_filter())
        .build();
    for (input, expected) in [
        ("المكتبات", "مكتب"),
        ("English", "english"),
        ("كتب", "كتب"),
        ("المكتبات", "مكتب"),
        ("1234", "1234"),
        ("المكتبة", "مكتب"),
    ] {
        let actual = collect(&mut analyzer, input);
        assert_eq!(actual.len(), 1, "input {input}");
        assert_eq!(actual[0].text, expected, "input {input}");
    }
}

#[test]
fn short_and_non_arabic_tokens_pass_through() {
    let default = NormalizationFilter::default();
    for (input, expected) in [
        ("كتب", "كتب"),
        ("في", "في"),
        ("الو", "الو"),
        ("ال", "ال"),
        ("1234", "1234"),
        ("Hello", "hello"),
        ("أب", "اب"),
    ] {
        assert_snowball(input, default.clone(), &[expected]);
    }

    assert_eq!(snowball_stem("Hello"), "Hello");
    assert_eq!(snowball_stem("1234"), "1234");
    assert_eq!(snowball_stem("أب"), "اب");
}
