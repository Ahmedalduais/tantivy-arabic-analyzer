//! Compare `NormalizationFilter` with Lucene's `ArabicNormalizer`.
//!
//! The Lucene side is a direct port of `lucene_normalize_exact()` from
//! `data/tools/build_data.py`, which mirrors `ArabicNormalizer` in Lucene
//! (Apache-2.0). It is used only as a reference to explain intended
//! differences; the project's filter is a superset.
//!
//! Run with:
//!
//! ```text
//! cargo run --example compare_lucene_normalization
//! ```

use tantivy::tokenizer::TextAnalyzer;
use tantivy_arabic_analyzer::{ArabicTokenizer, NormalizationFilter};
use tantivy_tokenizer_api::TokenStream;

/// The 14 pairs from `data/sources/lucene-test-vectors.json`
/// (`TestArabicNormalizationFilter`, Apache-2.0), which match
/// `data/golden/normalization.tsv` rows `n-luc-01`..=`n-luc-14`.
const LUCENE_PAIRS: [(&str, &str); 14] = [
    ("آجن", "اجن"),
    ("أحمد", "احمد"),
    ("إعاذ", "اعاذ"),
    ("بنى", "بني"),
    ("فاطمة", "فاطمه"),
    ("روبرـــــت", "روبرت"),
    ("مَبنا", "مبنا"),
    ("علِي", "علي"),
    ("بُوات", "بوات"),
    ("ولداً", "ولدا"),
    ("ولدٍ", "ولد"),
    ("ولدٌ", "ولد"),
    ("نلْسون", "نلسون"),
    ("هتميّ", "هتمي"),
];

/// Project extensions where our default filter intentionally differs from
/// Lucene's `ArabicNormalizer`.
const DIFFERENCES: [(&str, &str); 7] = [
    (
        "ٱلْكِتَاب",
        "ألف وصلية U+0671 ← ا (Lucene يُبقيها)، مع إزالة التشكيل",
    ),
    ("هَٰذَا", "ألف خنجرية U+0670 تُحذف (Lucene يُبقيها)"),
    ("٠١٢٣٤٥٦٧٨٩", "أرقام عربية-هندية U+0660–U+0669 ← 0–9"),
    ("۰۱۲۳۴۵۶۷۸۹", "أرقام عربية-هندية ممتدة U+06F0–U+06F9 ← 0–9"),
    ("Hello", "تصغير الحروف اللاتينية A–Z"),
    ("ا\u{0654}حمد", "NFC قبل التصفية: (ا + U+0654) ← أ ← ا"),
    ("ي\u{0654}", "NFC قبل التصفية: (ي + U+0654) ← ئ ثم تبقى"),
];

/// Direct port of `lucene_normalize_exact()` in `data/tools/build_data.py`.
fn lucene_arabic_normalize(input: &str) -> String {
    let mut out = String::new();
    for c in input.chars() {
        match c {
            '\u{0622}' | '\u{0623}' | '\u{0625}' => out.push('\u{0627}'),
            '\u{0649}' => out.push('\u{064A}'),
            '\u{0629}' => out.push('\u{0647}'),
            '\u{0640}' => {}
            '\u{064B}'..='\u{0652}' => {}
            _ => out.push(c),
        }
    }
    out
}

fn our_normalize(analyzer: &mut TextAnalyzer, word: &str) -> String {
    let mut stream = analyzer.token_stream(word);
    let mut tokens = Vec::new();
    while let Some(token) = stream.next() {
        tokens.push(token.text.clone());
    }
    tokens.join(" | ")
}

fn main() {
    let mut analyzer = TextAnalyzer::builder(ArabicTokenizer::new())
        .filter(NormalizationFilter::default())
        .build();

    println!("Lucene TestArabicNormalizationFilter pairs (14)\n");
    println!(
        "{:<4} {:<16} {:<16} {:<16} match",
        "#", "input", "ours", "Lucene"
    );
    println!("{}", "-".repeat(72));
    let mut matches = 0;
    for (index, (input, expected)) in LUCENE_PAIRS.iter().enumerate() {
        let ours = our_normalize(&mut analyzer, input);
        let lucene = lucene_arabic_normalize(input);
        let same = ours == lucene && ours == *expected;
        if same {
            matches += 1;
        }
        println!(
            "{:<4} {:<16} {:<16} {:<16} {}",
            index + 1,
            input,
            ours,
            lucene,
            if same { "yes" } else { "NO" }
        );
    }
    println!("\nmatches: {matches}/{}", LUCENE_PAIRS.len());

    println!("\nIntentional differences (project extensions)\n");
    println!("{:<20} {:<28} {:<24} why", "input", "ours", "Lucene");
    println!("{}", "-".repeat(120));
    for (input, note) in DIFFERENCES {
        let ours = our_normalize(&mut analyzer, input);
        let lucene = lucene_arabic_normalize(input);
        println!("{:<20} {:<28} {:<24} {}", input, ours, lucene, note);
    }
    println!(
        "\nNote: Lucene's ArabicNormalizer does not run NFC, strip U+0670, map U+0671,\n\
         fold Arabic-Indic digits, or lowercase Latin; these are documented extensions.\n\
         U+0624 (ؤ), U+0626 (ئ), and U+0621 (ء) are kept by both."
    );
}
