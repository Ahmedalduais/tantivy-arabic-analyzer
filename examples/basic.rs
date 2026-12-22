//! Print the reference sentence after each stage of the Arabic analyzer
//! pipeline, then compare the three built-in presets.
//!
//! Run with:
//!
//! ```text
//! cargo run --example basic
//! ```

use tantivy::tokenizer::{TextAnalyzer, Token};
use tantivy_arabic_analyzer::{
    ArabicAnalyzer, ArabicTokenizer, NormalizationFilter, StemmerFilter, StopWordFilter,
};
use tantivy_tokenizer_api::TokenStream;

const SENTENCE: &str = "والكتابُ في المكتبةِ";

fn collect(analyzer: &mut TextAnalyzer, input: &str) -> Vec<Token> {
    let mut stream = analyzer.token_stream(input);
    let mut tokens = Vec::new();
    while let Some(token) = stream.next() {
        tokens.push(token.clone());
    }
    tokens
}

fn collect_arabic(analyzer: &mut ArabicAnalyzer, input: &str) -> Vec<String> {
    let mut stream = analyzer.token_stream(input);
    let mut tokens = Vec::new();
    while let Some(token) = stream.next() {
        tokens.push(token.text.clone());
    }
    tokens
}

fn render(tokens: &[Token]) -> String {
    if tokens.is_empty() {
        "(none)".to_owned()
    } else {
        tokens
            .iter()
            .map(|token| token.text.as_str())
            .collect::<Vec<_>>()
            .join(" | ")
    }
}

fn main() {
    println!("Input: {SENTENCE}");

    // Reference normalization configuration from the data package: all seven
    // options enabled, including the opt-in ta marbuta and alef maksura maps.
    let reference_normalization = NormalizationFilter::default()
        .normalize_ta_marbuta(true)
        .normalize_alef_maksura(true);

    let stages: Vec<(&str, TextAnalyzer)> = vec![
        (
            "1. ArabicTokenizer",
            TextAnalyzer::builder(ArabicTokenizer::new()).build(),
        ),
        (
            "2. + NormalizationFilter",
            TextAnalyzer::builder(ArabicTokenizer::new())
                .filter(reference_normalization.clone())
                .build(),
        ),
        (
            "3. + StopWordFilter (442)",
            TextAnalyzer::builder(ArabicTokenizer::new())
                .filter(reference_normalization.clone())
                .filter(StopWordFilter::default())
                .build(),
        ),
        (
            "4. + StemmerFilter (Light)",
            TextAnalyzer::builder(ArabicTokenizer::new())
                .filter(reference_normalization)
                .filter(StopWordFilter::default())
                .filter(StemmerFilter::default())
                .build(),
        ),
    ];

    println!("\nStage by stage:");
    for (label, mut analyzer) in stages {
        let tokens = collect(&mut analyzer, SENTENCE);
        println!("{label}: {}", render(&tokens));
    }

    println!("\nPresets (ArabicAnalyzer):");
    for (label, mut analyzer) in [
        ("arabic_search (default)", ArabicAnalyzer::default()),
        ("lucene_compatible", ArabicAnalyzer::lucene_compatible()),
        ("minimal", ArabicAnalyzer::minimal()),
    ] {
        let tokens = collect_arabic(&mut analyzer, SENTENCE);
        let rendered = if tokens.is_empty() {
            "(none)".to_owned()
        } else {
            tokens.join(" | ")
        };
        println!("{label}: {rendered}");
    }
}
