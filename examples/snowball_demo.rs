//! Compare the default light stemmer with the optional Snowball stemmer on 15
//! original words (requires the `snowball` feature).
//!
//! Both stemmer columns run on the same tokenized and normalized text
//! (`NormalizationFilter::default()`), mirroring the recommended pipeline:
//! tokenize -> normalize -> stem. The words are original project examples; no
//! upstream `snowball-data` fixtures (GPLv3+) are used.
//!
//! Run with:
//!
//! ```text
//! cargo run --example snowball_demo --features snowball
//! ```

use tantivy::tokenizer::TextAnalyzer;
use tantivy_arabic_analyzer::{ArabicTokenizer, NormalizationFilter, StemmerFilter, StemmerKind};
use tantivy_tokenizer_api::TokenStream;

/// 15 original words showing where the two stemmers agree and where Snowball
/// broadens recall (`مكتبتهم`, `كتبوا`, `يستخدم`) or over-stems (`برمجة`,
/// `معلومات`, `مشروبات`).
const WORDS: [&str; 15] = [
    "الكتاب",
    "المكتبة",
    "المكتبات",
    "المدرسون",
    "المعلمات",
    "برمجة",
    "مكتبتهم",
    "كتبوا",
    "يستخدم",
    "مصطفى",
    "الموسيقى",
    "اللغة",
    "مشروبات",
    "معلومات",
    "ساهدهات",
];

fn tokens_text(analyzer: &mut TextAnalyzer, input: &str) -> String {
    let mut stream = analyzer.token_stream(input);
    let mut tokens = Vec::new();
    while let Some(token) = stream.next() {
        tokens.push(token.text.clone());
    }
    tokens.join(" | ")
}

fn main() {
    let mut normalize_analyzer = TextAnalyzer::builder(ArabicTokenizer::new())
        .filter(NormalizationFilter::default())
        .build();
    let mut light_analyzer = TextAnalyzer::builder(ArabicTokenizer::new())
        .filter(NormalizationFilter::default())
        .filter(StemmerFilter::default())
        .build();
    let mut snowball_analyzer = TextAnalyzer::builder(ArabicTokenizer::new())
        .filter(NormalizationFilter::default())
        .filter(StemmerFilter::default().with_kind(StemmerKind::Snowball))
        .build();

    println!("Light vs Snowball stemmer — 15 words (default normalization + StemmerFilter)\n");
    println!("#    input        normalized   light        snowball");
    println!("------------------------------------------------------------------");

    let mut same = 0;
    let total = WORDS.len();
    for (index, word) in WORDS.iter().enumerate() {
        let number = index + 1;
        let normalized = tokens_text(&mut normalize_analyzer, word);
        let light = tokens_text(&mut light_analyzer, word);
        let snowball = tokens_text(&mut snowball_analyzer, word);
        if light == snowball {
            same += 1;
        }
        println!("{number:<4} {word:<12} {normalized:<12} {light:<12} {snowball}");
    }
    let different = total - same;
    println!("\nagreements: {same}/{total}; differences: {different}/{total}");

    println!(
        "\nNotes:\n\
         - Light (default) matches Lucene's ArabicStemmer: one prefix pass and one\n\
         \x20 suffix scan, at least two characters survive. It is conservative and\n\
         \x20 leaves verb endings such as كتبوا and مكتبتهم untouched.\n\
         - Snowball is more aggressive: it groups more variants together\n\
         \x20 (مكتبتهم -> مكتب, كتبوا -> كتب, يستخدم -> استخدم) but can over-stem\n\
         \x20 (برمجة -> رمج, معلومات -> معلوما, مشروبات -> مشروبا, ساهدهات -> ساهدها)\n\
         \x20 and keeps some prefixes the light stemmer removes (والكتاب، اللغة).\n\
         - Snowball also runs its own normalization, e.g. final ى becomes ي\n\
         \x20 (مصطفى -> مصطفي) and it treats ة and ه differently: with the crate\n\
         \x20 default المكتبة -> مكتب, but after normalize_ta_marbuta(true) the\n\
         \x20 input is المكتبه and Snowball returns مكتبه.\n\
         - Snowball stays opt-in: the default build does not pull its dependency,\n\
         \x20 and no GPLv3+ snowball-data fixtures are included."
    );
}
