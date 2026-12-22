//! Show `NormalizationFilter` (NFC, diacritics, tatweel, and letter
//! equivalences) on 20 words, plus one table of disabled-option cases.
//!
//! Run with:
//!
//! ```text
//! cargo run --example normalize_demo
//! ```

use tantivy::tokenizer::TextAnalyzer;
use tantivy_arabic_analyzer::{ArabicTokenizer, NormalizationFilter};
use tantivy_tokenizer_api::TokenStream;

const WORDS: [&str; 20] = [
    "أَحْمَد",
    "إِبْرَاهِيم",
    "آدَم",
    "ٱلْكِتَاب",
    "مَكْتَبَة",
    "مُصْطَفَى",
    "الْأَسْئِلَة",
    "هَٰذَا",
    "كِتَاب",
    "كـــتاب",
    "روبرـــــت",
    "٠١٢٣٤٥٦٧٨٩",
    "۰۱۲۳۴۵۶۷۸۹",
    "Hello",
    "RUST",
    // Decomposed alef + hamza above: NFC recomposes it to أ, then maps to ا.
    "ا\u{0654}حمد",
    "سُؤَال",
    "رَئِيس",
    "َُِ",
    "ـ",
];

fn normalize_word(analyzer: &mut TextAnalyzer, word: &str) -> Vec<String> {
    let mut stream = analyzer.token_stream(word);
    let mut tokens = Vec::new();
    while let Some(token) = stream.next() {
        tokens.push(token.text.clone());
    }
    tokens
}

fn render(tokens: &[String]) -> String {
    if tokens.is_empty() {
        "(dropped: empty after normalization)".to_owned()
    } else {
        tokens.join(" | ")
    }
}

fn main() {
    let mut analyzer = TextAnalyzer::builder(ArabicTokenizer::new())
        .filter(NormalizationFilter::default())
        .build();

    println!("NormalizationFilter (all options enabled by default)\n");
    println!("{:<4} {:<20} normalized", "#", "input");
    println!("{}", "-".repeat(64));
    for (index, word) in WORDS.iter().enumerate() {
        let tokens = normalize_word(&mut analyzer, word);
        let rendered = render(&tokens);
        println!("{:<4} {word:<20} {rendered}", index + 1);
    }

    println!("\nDisabling one option at a time\n");
    println!("{:<22} {:<16} normalized", "option=false", "input");
    println!("{}", "-".repeat(64));
    let cases: [(&str, &str, NormalizationFilter); 7] = [
        (
            "strip_diacritics",
            "كِتَاب",
            NormalizationFilter::default().strip_diacritics(false),
        ),
        (
            "strip_tatweel",
            "كـــتاب",
            NormalizationFilter::default().strip_tatweel(false),
        ),
        (
            "normalize_alef",
            "أَحْمَد",
            NormalizationFilter::default().normalize_alef(false),
        ),
        (
            "normalize_ta_marbuta",
            "فاطمة",
            NormalizationFilter::default().normalize_ta_marbuta(false),
        ),
        (
            "normalize_alef_maksura",
            "بنى",
            NormalizationFilter::default().normalize_alef_maksura(false),
        ),
        (
            "lowercase_latin",
            "Hello",
            NormalizationFilter::default().lowercase_latin(false),
        ),
        (
            "normalize_digits",
            "١٢٣",
            NormalizationFilter::default().normalize_digits(false),
        ),
    ];
    for (option, word, filter) in cases {
        let mut analyzer = TextAnalyzer::builder(ArabicTokenizer::new())
            .filter(filter)
            .build();
        let tokens = normalize_word(&mut analyzer, word);
        let rendered = render(&tokens);
        println!("{option:<22} {word:<16} {rendered}");
    }
}
