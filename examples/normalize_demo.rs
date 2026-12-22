//! Show `NormalizationFilter` on 20 words: the crate default (which keeps ta
//! marbuta and alef maksura), the opt-in reference mappings, and one toggled
//! option per row.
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

const REFERENCE_WORDS: [&str; 5] = ["مَكْتَبَة", "فاطمة", "مُصْطَفَى", "بنى", "الْأَسْئِلَة"];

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

fn analyzer(filter: NormalizationFilter) -> TextAnalyzer {
    TextAnalyzer::builder(ArabicTokenizer::new())
        .filter(filter)
        .build()
}

fn main() {
    let mut default_analyzer = analyzer(NormalizationFilter::default());

    println!("NormalizationFilter crate default (ة and ى preserved)\n");
    println!("{:<4} {:<20} normalized", "#", "input");
    println!("{}", "-".repeat(64));
    for (index, word) in WORDS.iter().enumerate() {
        let tokens = normalize_word(&mut default_analyzer, word);
        let rendered = render(&tokens);
        println!("{:<4} {word:<20} {rendered}", index + 1);
    }

    let reference_filter = NormalizationFilter::default()
        .normalize_ta_marbuta(true)
        .normalize_alef_maksura(true);
    let mut reference_analyzer = analyzer(reference_filter);

    println!("\nOpt-in reference mappings (normalize_ta_marbuta + normalize_alef_maksura)\n");
    println!("{:<4} {:<20} reference", "#", "input");
    println!("{}", "-".repeat(64));
    for (index, word) in REFERENCE_WORDS.iter().enumerate() {
        let tokens = normalize_word(&mut reference_analyzer, word);
        let rendered = render(&tokens);
        println!("{:<4} {word:<20} {rendered}", index + 1);
    }

    println!("\nToggling one option from the crate default\n");
    println!("{:<22} {:<16} {:<18} toggled", "option", "input", "default");
    println!("{}", "-".repeat(76));
    let cases: [(&str, &str, NormalizationFilter); 7] = [
        (
            "strip_diacritics=false",
            "كِتَاب",
            NormalizationFilter::default().strip_diacritics(false),
        ),
        (
            "strip_tatweel=false",
            "كـــتاب",
            NormalizationFilter::default().strip_tatweel(false),
        ),
        (
            "normalize_alef=false",
            "أَحْمَد",
            NormalizationFilter::default().normalize_alef(false),
        ),
        (
            "normalize_ta_marbuta=true",
            "فاطمة",
            NormalizationFilter::default().normalize_ta_marbuta(true),
        ),
        (
            "normalize_alef_maksura=true",
            "بنى",
            NormalizationFilter::default().normalize_alef_maksura(true),
        ),
        (
            "lowercase_latin=false",
            "Hello",
            NormalizationFilter::default().lowercase_latin(false),
        ),
        (
            "normalize_digits=false",
            "١٢٣",
            NormalizationFilter::default().normalize_digits(false),
        ),
    ];
    for (option, word, toggled_filter) in cases {
        let default_tokens = normalize_word(&mut default_analyzer, word);
        let default_rendered = render(&default_tokens);
        let mut toggled_analyzer = analyzer(toggled_filter);
        let toggled_tokens = normalize_word(&mut toggled_analyzer, word);
        let toggled_rendered = render(&toggled_tokens);
        println!("{option:<22} {word:<16} {default_rendered:<18} {toggled_rendered}");
    }
}
