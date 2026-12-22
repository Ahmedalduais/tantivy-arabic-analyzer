//! Show `StemmerFilter` on a 40-word table: raw word, normalized form, light
//! stem, and a comparison column with an independent port of Lucene's
//! `ArabicStemmer` (Apache-2.0).
//!
//! The normalization column uses the data-package reference configuration
//! (`data/tools/build_data.py::DEFAULT_OPTS`): all normalization options on,
//! including the opt-in `ة → ه` and `ى → ي` mappings, which is what the golden
//! vectors in `data/golden/stemming.tsv` use. The Lucene column applies the
//! independent `ArabicStemmer` port to that normalized form.
//!
//! Run with:
//!
//! ```text
//! cargo run --example stemming_demo
//! ```

use tantivy::tokenizer::TextAnalyzer;
use tantivy_arabic_analyzer::{ArabicTokenizer, NormalizationFilter, StemmerFilter};
use tantivy_tokenizer_api::TokenStream;

/// 40 single-token words: the 21 Lucene `TestArabicStemFilter` inputs
/// (`data/sources/lucene-test-vectors.json`, Apache-2.0) followed by 19
/// project and normalization cases from `data/golden/stemming.tsv`.
const WORDS: [&str; 40] = [
    // 21 Lucene pairs.
    "الحسن",
    "والحسن",
    "بالحسن",
    "كالحسن",
    "فالحسن",
    "للاخر",
    "وحسن",
    "زوجها",
    "ساهدان",
    "ساهدات",
    "ساهدون",
    "ساهدين",
    "ساهديه",
    "ساهدية",
    "ساهده",
    "ساهدة",
    "ساهدي",
    "وساهدون",
    "ساهدهات",
    "الو",
    "English",
    // 19 project and normalization cases.
    "الكتاب",
    "والكتاب",
    "بالكتاب",
    "وبالكتاب",
    "المكتبه",
    "مكتبه",
    "المكتبات",
    "المدرسون",
    "المعلمات",
    "مصطفى",
    "الموسيقى",
    "اللغة",
    "جامعة",
    "أمريكيين",
    "مشروبات",
    "كبيرة",
    "كتب",
    "1234",
    "في",
];

/// Prefixes from Lucene's `ArabicStemmer.prefixes`, in order.
const LUCENE_PREFIXES: [&[char]; 7] = [
    &['ا', 'ل'],
    &['و', 'ا', 'ل'],
    &['ب', 'ا', 'ل'],
    &['ك', 'ا', 'ل'],
    &['ف', 'ا', 'ل'],
    &['ل', 'ل'],
    &['و'],
];

/// Suffixes from Lucene's `ArabicStemmer.suffixes`, in order.
const LUCENE_SUFFIXES: [&[char]; 10] = [
    &['ه', 'ا'],
    &['ا', 'ن'],
    &['ا', 'ت'],
    &['و', 'ن'],
    &['ي', 'ن'],
    &['ي', 'ه'],
    &['ي', 'ة'],
    &['ه'],
    &['ة'],
    &['ي'],
];

/// Direct port of Lucene's `startsWithCheckLength` (Apache-2.0).
fn starts_with_check_length(s: &[char], len: usize, prefix: &[char]) -> bool {
    if prefix.len() == 1 && len < 4 {
        return false;
    }
    if len < prefix.len() + 2 {
        return false;
    }
    s[..prefix.len()] == *prefix
}

/// Direct port of Lucene's `endsWithCheckLength` (Apache-2.0).
fn ends_with_check_length(s: &[char], len: usize, suffix: &[char]) -> bool {
    if len < suffix.len() + 2 {
        return false;
    }
    s[len - suffix.len()..len] == *suffix
}

/// Independent char-buffer port of Lucene's `ArabicStemmer.stem`
/// (Apache-2.0, `org/apache/lucene/analysis/ar/ArabicStemmer.java`), used only
/// as the comparison column.
fn lucene_stem(word: &str) -> String {
    let mut s: Vec<char> = word.chars().collect();
    let mut len = s.len();
    for prefix in LUCENE_PREFIXES {
        if starts_with_check_length(&s, len, prefix) {
            s.drain(..prefix.len());
            len -= prefix.len();
            break;
        }
    }
    for suffix in LUCENE_SUFFIXES {
        if ends_with_check_length(&s, len, suffix) {
            s.truncate(len - suffix.len());
            len -= suffix.len();
        }
    }
    s.into_iter().collect()
}

/// The data-package reference normalization: every option enabled.
fn reference_normalization() -> NormalizationFilter {
    NormalizationFilter::default()
        .normalize_ta_marbuta(true)
        .normalize_alef_maksura(true)
}

fn normalize_word(analyzer: &mut TextAnalyzer, word: &str) -> String {
    let mut stream = analyzer.token_stream(word);
    let mut tokens = Vec::new();
    while let Some(token) = stream.next() {
        tokens.push(token.text.clone());
    }
    tokens.join(" | ")
}

fn main() {
    let mut normalize_analyzer = TextAnalyzer::builder(ArabicTokenizer::new())
        .filter(reference_normalization())
        .build();
    let mut stem_analyzer = TextAnalyzer::builder(ArabicTokenizer::new())
        .filter(reference_normalization())
        .filter(StemmerFilter::default())
        .build();

    println!("Light stemmer demo — 40 words (reference normalization + StemmerFilter)\n");
    println!("#    input        normalized   stemmed      Lucene port  match");
    println!("-----------------------------------------------------------------------");

    let mut matches = 0;
    let total = WORDS.len();
    for (index, word) in WORDS.iter().enumerate() {
        let number = index + 1;
        let normalized = normalize_word(&mut normalize_analyzer, word);
        let stemmed = normalize_word(&mut stem_analyzer, word);
        let lucene = lucene_stem(&normalized);
        let same = stemmed == lucene;
        if same {
            matches += 1;
        }
        let label = if same { "yes" } else { "NO" };
        println!("{number:<4} {word:<12} {normalized:<12} {stemmed:<12} {lucene:<12} {label}");
    }
    println!("\nmatches with Lucene ArabicStemmer port: {matches}/{total}");

    // The stemmer is not idempotent: one pass removes one prefix and scans the
    // suffix table once, exactly like Lucene.
    println!("\nNot idempotent (one pass, like Lucene):");
    println!("  وبالكتاب -> بالكتاب -> كتاب");

    // The crate default keeps ة and ى; the stemmer then behaves differently
    // for ى-final words. Show the crate-default chain on three words.
    let mut default_analyzer = TextAnalyzer::builder(ArabicTokenizer::new())
        .filter(NormalizationFilter::default())
        .filter(StemmerFilter::default())
        .build();
    println!("\nCrate default normalization (ة and ى preserved) + StemmerFilter:");
    for word in ["مصطفى", "الموسيقى", "المكتبة"] {
        let stemmed = normalize_word(&mut default_analyzer, word);
        let reference = normalize_word(&mut stem_analyzer, word);
        println!("  {word:<10} default -> {stemmed:<10} reference -> {reference}");
    }
    println!(
        "\nNote: Lucene's ArabicAnalyzer runs ة→ه and ى→ي before stemming, so the\n\
         reference column matches Lucene; the crate default keeps both letters\n\
         (owner decision). Enable normalize_ta_marbuta(true) and\n\
         normalize_alef_maksura(true) for Lucene-compatible normalization."
    );
}
