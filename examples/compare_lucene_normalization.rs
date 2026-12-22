//! Compare `NormalizationFilter` with Lucene's `ArabicNormalizer`.
//!
//! The Lucene side is a direct port of `lucene_normalize_exact()` from
//! `data/tools/build_data.py`, which mirrors `ArabicNormalizer` in Lucene
//! (Apache-2.0). It is used only as a reference to explain intended
//! differences; the project's filter is a superset.
//!
//! The crate default keeps ta marbuta (`ة`) and alef maksura (`ى`) unchanged,
//! so 12/14 Lucene pairs match by default. Enabling both opt-in mappings
//! (`normalize_ta_marbuta` and `normalize_alef_maksura`) gives 14/14.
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

/// Project extensions and owner-requested defaults where our filter
/// intentionally differs from Lucene's `ArabicNormalizer`.
const DIFFERENCES: [(&str, &str); 9] = [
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
    (
        "فاطمة",
        "افتراضي المشروع يحفظ ة لأن توحيدها يفسد المعنى (الخيار متاح)",
    ),
    (
        "بنى",
        "افتراضي المشروع يحفظ ى لأن توحيدها يفسد المعنى (الخيار متاح)",
    ),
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

fn analyzer(filter: NormalizationFilter) -> TextAnalyzer {
    TextAnalyzer::builder(ArabicTokenizer::new())
        .filter(filter)
        .build()
}

fn main() {
    let mut default_analyzer = analyzer(NormalizationFilter::default());
    let reference_filter = NormalizationFilter::default()
        .normalize_ta_marbuta(true)
        .normalize_alef_maksura(true);
    let mut reference_analyzer = analyzer(reference_filter);

    println!("Lucene TestArabicNormalizationFilter pairs (14)\n");
    println!(
        "{:<4} {:<16} {:<16} {:<16} {:<16} {:<7} ref",
        "#", "input", "ours default", "ours ref", "Lucene", "default"
    );
    println!("{}", "-".repeat(94));
    let mut default_matches = 0;
    let mut reference_matches = 0;
    for (index, (input, expected)) in LUCENE_PAIRS.iter().enumerate() {
        let ours_default = our_normalize(&mut default_analyzer, input);
        let ours_reference = our_normalize(&mut reference_analyzer, input);
        let lucene = lucene_arabic_normalize(input);
        let default_same = ours_default == lucene && ours_default == *expected;
        let reference_same = ours_reference == lucene && ours_reference == *expected;
        if default_same {
            default_matches += 1;
        }
        if reference_same {
            reference_matches += 1;
        }
        let default_label = if default_same { "yes" } else { "NO" };
        let reference_label = if reference_same { "yes" } else { "NO" };
        println!(
            "{:<4} {input:<16} {ours_default:<16} {ours_reference:<16} {lucene:<16} \
             {default_label:<7} {reference_label}",
            index + 1
        );
    }
    println!(
        "\nmatches: default {default_matches}/{}, reference {reference_matches}/{}",
        LUCENE_PAIRS.len(),
        LUCENE_PAIRS.len()
    );

    println!("\nIntentional differences (default configuration)\n");
    println!(
        "{:<20} {:<28} {:<24} why",
        "input", "ours default", "Lucene"
    );
    println!("{}", "-".repeat(120));
    for (input, note) in DIFFERENCES {
        let ours = our_normalize(&mut default_analyzer, input);
        let lucene = lucene_arabic_normalize(input);
        println!("{input:<20} {ours:<28} {lucene:<24} {note}");
    }
    println!(
        "\nNote: Lucene's ArabicNormalizer runs ة→ه and ى→ي unconditionally, does not\n\
         run NFC, strip U+0670, map U+0671, fold Arabic-Indic digits, or lowercase\n\
         Latin. Our default keeps ة and ى per owner feedback (unifying them can\n\
         corrupt meaning); the two mappings are opt-in options. U+0624 (ؤ),\n\
         U+0626 (ئ), and U+0621 (ء) are kept by both."
    );
}
