//! Show `NormalizationFilter` (diacritics and tatweel removal) on 20 words.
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
    "كِتَاب",
    "مُحَمَّد",
    "هَٰذَا",
    "كـــتاب",
    "ـكتابـ",
    "روبرـــــت",
    "مَبنا",
    "علِي",
    "بُوات",
    "ولداً",
    "ولدٍ",
    "ولدٌ",
    "نلْسون",
    "هتميّ",
    "كَتَّابٌ",
    "عَلِيٌّ",
    "الشَّمْسُ",
    "الْقَمَرُ",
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

fn main() {
    let mut analyzer = TextAnalyzer::builder(ArabicTokenizer::new())
        .filter(NormalizationFilter::default())
        .build();

    println!("NormalizationFilter (strip_diacritics=true, strip_tatweel=true)\n");
    println!("{:<4} {:<20} normalized", "#", "input");
    println!("{}", "-".repeat(60));
    for (index, word) in WORDS.iter().enumerate() {
        let tokens = normalize_word(&mut analyzer, word);
        let rendered = if tokens.is_empty() {
            "(dropped: empty after normalization)".to_owned()
        } else {
            tokens.join(" | ")
        };
        println!("{:<4} {:<20} {}", index + 1, word, rendered);
    }
}
