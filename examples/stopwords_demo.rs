//! Show `StopWordFilter` removing Arabic stop words from a sample paragraph.
//! The default 442-word list (Lucene + curated + ISO, deduplicated) is shown
//! before and after filtering, followed by the ISO list on its own.
//!
//! Run with:
//!
//! ```text
//! cargo run --example stopwords_demo
//! ```

use tantivy::tokenizer::{TextAnalyzer, Token};
use tantivy_arabic_analyzer::{
    AR_STOPWORDS, ArabicTokenizer, ISO_AR_STOPWORDS, NormalizationFilter, StopWordFilter,
};
use tantivy_tokenizer_api::TokenStream;

const PARAGRAPH: &str = "الكتاب في المكتبة على الطاولة، بينما قرأ الطالب هذا الكتاب الذي في المكتبة، لكنه لم يجد غيره، وهو يقرأ أكثر.";

fn analyze(input: &str, stopwords: StopWordFilter) -> Vec<Token> {
    let mut analyzer = TextAnalyzer::builder(ArabicTokenizer::new())
        .filter(NormalizationFilter::default())
        .filter(stopwords)
        .build();
    let mut stream = analyzer.token_stream(input);
    let mut tokens = Vec::new();
    while let Some(token) = stream.next() {
        tokens.push(token.clone());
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

fn removed<'a>(before: &'a [Token], after: &[Token]) -> Vec<&'a str> {
    let mut kept_index = 0;
    let mut removed = Vec::new();
    for token in before {
        if kept_index < after.len() && after[kept_index].text == token.text {
            kept_index += 1;
        } else {
            removed.push(token.text.as_str());
        }
    }
    removed
}

fn main() {
    let before = analyze(PARAGRAPH, StopWordFilter::empty());
    let after_default = analyze(PARAGRAPH, StopWordFilter::default());
    let default_removed = removed(&before, &after_default);

    println!(
        "StopWordFilter demo — default list ({} words)\n",
        AR_STOPWORDS.len()
    );
    println!("Input:\n  {PARAGRAPH}\n");
    println!("Before stop-word filtering ({} tokens):", before.len());
    println!("  {}\n", render(&before));
    println!(
        "After stop-word filtering ({} tokens, {} removed):",
        after_default.len(),
        default_removed.len()
    );
    println!("  {}\n", render(&after_default));
    println!("Removed stop words:");
    println!("  {}\n", default_removed.join(" | "));

    // All ISO words are included in the default list; running the ISO list on
    // its own shows which words it contributes.
    let after_iso_only = analyze(PARAGRAPH, StopWordFilter::empty().with_iso_stopwords(true));
    let iso_removed = removed(&before, &after_iso_only);
    println!(
        "ISO list alone ({} words; {} tokens, {} removed):",
        ISO_AR_STOPWORDS.len(),
        after_iso_only.len(),
        iso_removed.len()
    );
    println!("  {}", render(&after_iso_only));
    println!("Removed stop words (ISO only):");
    println!("  {}", iso_removed.join(" | "));
}
