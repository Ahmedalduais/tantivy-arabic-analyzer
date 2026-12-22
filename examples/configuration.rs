//! Print the effect of each `ArabicAnalyzerConfig` normalization option and
//! run two differently configured analyzers: the default general-search
//! preset and a precision-first configuration that keeps `ة`/`ى` and skips
//! stemming.
//!
//! Run with:
//!
//! ```text
//! cargo run --example configuration
//! ```

use tantivy_arabic_analyzer::{
    ArabicAnalyzer, ArabicAnalyzerBuilder, ArabicAnalyzerConfig, StopWordFilter,
};
use tantivy_tokenizer_api::TokenStream;

fn collect(analyzer: &mut ArabicAnalyzer, input: &str) -> Vec<String> {
    let mut stream = analyzer.token_stream(input);
    let mut tokens = Vec::new();
    while let Some(token) = stream.next() {
        tokens.push(token.text.clone());
    }
    tokens
}

fn tokens(config: ArabicAnalyzerConfig, input: &str) -> Vec<String> {
    let mut analyzer = ArabicAnalyzer::new(config);
    collect(&mut analyzer, input)
}

fn render(tokens: &[String]) -> String {
    if tokens.is_empty() {
        "(none)".to_owned()
    } else {
        tokens.join(" | ")
    }
}

/// All seven normalization options enabled, with stop words and stemming off
/// so each option's effect is visible on its own.
fn normalization_only() -> ArabicAnalyzerConfig {
    ArabicAnalyzerConfig {
        stopwords: StopWordFilter::empty().with_enabled(false),
        stemmer: None,
        ..ArabicAnalyzerConfig::default()
    }
}

fn main() {
    println!("Option effects (stop words off, stemmer off):");
    type OptionCase = (&'static str, &'static str, fn(&mut ArabicAnalyzerConfig));
    let cases: [OptionCase; 7] = [
        ("strip_diacritics", "كِتَاب", |c| {
            c.strip_diacritics = false
        }),
        ("strip_tatweel", "كـــتاب", |c| {
            c.strip_tatweel = false
        }),
        ("normalize_alef", "أحمد", |c| c.normalize_alef = false),
        ("normalize_ta_marbuta", "مكتبة", |c| {
            c.normalize_ta_marbuta = false
        }),
        ("normalize_alef_maksura", "مصطفى", |c| {
            c.normalize_alef_maksura = false
        }),
        ("lowercase_latin", "Hello", |c| c.lowercase_latin = false),
        ("normalize_digits", "١٢٣ ۱۲۳", |c| {
            c.normalize_digits = false
        }),
    ];

    for (field, input, disable) in cases {
        let mut config = normalization_only();
        let enabled = render(&tokens(config.clone(), input));
        disable(&mut config);
        let disabled = render(&tokens(config, input));
        println!("{field:<24} {input} | enabled: {enabled} | disabled: {disabled}");
    }

    let mut no_normalization = normalization_only();
    no_normalization.normalize = false;
    println!(
        "{:<24} أحمد | enabled: {} | disabled: {}",
        "normalize (stage)",
        render(&tokens(normalization_only(), "أحمد")),
        render(&tokens(no_normalization, "أحمد"))
    );

    println!("\nScenario 1 — general search (ArabicAnalyzerConfig::default() = arabic_search):");
    let sentence = "والكتابُ في المكتبةِ";
    let mut general = ArabicAnalyzer::new(ArabicAnalyzerConfig::default());
    println!("input:  {sentence}");
    println!("tokens: {}", render(&collect(&mut general, sentence)));

    let precision = ArabicAnalyzerConfig {
        normalize_ta_marbuta: false,
        normalize_alef_maksura: false,
        stemmer: None,
        ..ArabicAnalyzerConfig::default()
    };
    let builder: ArabicAnalyzerBuilder = precision.into();
    let mut precision_analyzer = builder.build();
    let precision_input = "المكتبةُ في مصطفى";
    println!(
        "\nScenario 2 — precision-first (keep ة/ى, no stemming; built via From<ArabicAnalyzerConfig>):"
    );
    println!("input:  {precision_input}");
    println!(
        "tokens: {}",
        render(&collect(&mut precision_analyzer, precision_input))
    );
}
