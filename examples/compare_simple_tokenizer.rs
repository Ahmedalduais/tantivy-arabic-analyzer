//! Compare Tantivy's `SimpleTokenizer` with `ArabicTokenizer` on vocalized Arabic text.
//!
//! Run with:
//!
//! ```text
//! cargo run --example compare_simple_tokenizer
//! ```
//!
//! Note: on Tantivy 0.27 and current Rust, `char::is_alphanumeric()` is true for
//! Arabic combining marks, tatweel, and the superscript alef, so `SimpleTokenizer`
//! also keeps diacritics inside tokens. This example prints both token streams so
//! the behavior can be inspected side by side.

use tantivy::tokenizer::SimpleTokenizer;
use tantivy_arabic_analyzer::ArabicTokenizer;
use tantivy_tokenizer_api::{Token, TokenStream, Tokenizer};

const SAMPLE: &str = "كَتَبَ الطالبُ في المكتبةِ، ثم قرأَ كتابًا جديدًا.";

fn collect<T: Tokenizer>(tokenizer: &mut T, text: &str) -> Vec<Token> {
    let mut stream = tokenizer.token_stream(text);
    let mut tokens = Vec::new();
    while let Some(token) = stream.next() {
        tokens.push(token.clone());
    }
    tokens
}

fn main() {
    let mut simple = SimpleTokenizer::default();
    let mut arabic = ArabicTokenizer::new();
    let simple_tokens = collect(&mut simple, SAMPLE);
    let arabic_tokens = collect(&mut arabic, SAMPLE);

    println!("Input: {SAMPLE}\n");
    println!(
        "{:<4} {:<8} {:<28} {:<28}",
        "#", "bytes", "SimpleTokenizer", "ArabicTokenizer"
    );
    println!("{}", "-".repeat(74));

    let row_count = simple_tokens.len().max(arabic_tokens.len());
    for index in 0..row_count {
        let simple_token = simple_tokens.get(index);
        let arabic_token = arabic_tokens.get(index);
        let simple_text = simple_token.map_or("-", |token| token.text.as_str());
        let arabic_text = arabic_token.map_or("-", |token| token.text.as_str());
        let range = arabic_token.or(simple_token).map_or_else(
            || "-".to_owned(),
            |token| format!("{}..{}", token.offset_from, token.offset_to),
        );
        println!("{index:<4} {range:<8} {simple_text:<28} {arabic_text:<28}");
    }

    println!();
    if simple_tokens == arabic_tokens {
        println!("Token streams identical: yes");
        println!(
            "SimpleTokenizer already keeps Arabic diacritics inside tokens on this toolchain; \
             ArabicTokenizer states the Arabic rule set explicitly and is the base for the \
             upcoming normalization, stop-word, and stemming filters."
        );
    } else {
        println!("Token streams identical: no");
    }
}
