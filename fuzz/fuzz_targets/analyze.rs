#![no_main]

//! Fuzz target for the full analyzer pipeline.
//!
//! Run with: `cargo +nightly fuzz run analyze`

use libfuzzer_sys::fuzz_target;
use tantivy_arabic_analyzer::{ArabicAnalyzer, ArabicAnalyzerConfig, ArabicTokenizer};
use tantivy_tokenizer_api::{Token, TokenStream, Tokenizer};

/// Alphabet of interesting characters for Arabic analysis. Every input byte is
/// mapped to one character so libFuzzer explores Arabic letters, diacritics,
/// tatweel, hamza forms, digits, punctuation, and format characters even
/// though arbitrary byte strings are rarely valid UTF-8.
const ALPHABET: &[char] = &[
    ' ', '\t', '\n', '،', '؛', '؟', '.', ',', '!', '-', '_', '/', '(', ')', '"', '«', '»', 'ا',
    'أ', 'إ', 'آ', 'ٱ', 'ب', 'ت', 'ث', 'ج', 'ح', 'خ', 'د', 'ذ', 'ر', 'ز', 'س', 'ش', 'ص', 'ض', 'ط',
    'ظ', 'ع', 'غ', 'ف', 'ق', 'ك', 'ل', 'م', 'ن', 'ه', 'و', 'ي', 'ة', 'ى', 'ؤ', 'ئ', 'ء',
    '\u{064B}', '\u{064C}', '\u{064D}', '\u{064E}', '\u{064F}', '\u{0650}', '\u{0651}', '\u{0652}',
    '\u{0653}', '\u{0654}', '\u{0655}', '\u{0670}', '\u{0640}', '٠', '١', '٥', '٩', '۰', '۱', '۹',
    '0', '1', '9', 'A', 'z', 'é', '\u{200C}', '\u{200D}', '😀', 'ﬁ', '\u{FDF2}',
];

fn decode(data: &[u8]) -> String {
    data.iter()
        .map(|&byte| ALPHABET[usize::from(byte) % ALPHABET.len()])
        .collect()
}

/// Collects `(position, offset_from, offset_to)` of every raw token.
fn raw_positions(input: &str) -> Vec<(usize, usize, usize)> {
    let mut tokenizer = ArabicTokenizer::new();
    let mut stream = tokenizer.token_stream(input);
    let mut raw = Vec::new();
    let mut previous_end = 0;
    while let Some(token) = stream.next() {
        assert!(
            !token.text.is_empty(),
            "raw tokenizer produced an empty token"
        );
        assert_eq!(
            token.position,
            raw.len(),
            "raw positions must start at 0 and increase by 1"
        );
        assert_eq!(token.position_length, 1);
        assert!(token.offset_from < token.offset_to);
        assert!(token.offset_to <= input.len());
        assert!(input.is_char_boundary(token.offset_from));
        assert!(input.is_char_boundary(token.offset_to));
        assert!(
            token.offset_from >= previous_end,
            "raw tokens must not overlap"
        );
        assert_eq!(&input[token.offset_from..token.offset_to], token.text);
        previous_end = token.offset_to;
        raw.push((token.position, token.offset_from, token.offset_to));
    }
    raw
}

fn assert_derived(
    input: &str,
    token: &Token,
    raw: &[(usize, usize, usize)],
    raw_index: &mut usize,
) {
    assert!(
        !token.text.is_empty(),
        "filters must never emit an empty token"
    );
    assert_eq!(
        token.position_length, 1,
        "filters must keep position_length"
    );
    assert!(token.offset_from < token.offset_to, "empty token range");
    assert!(
        token.offset_to <= input.len(),
        "token range exceeds the input"
    );
    assert!(input.is_char_boundary(token.offset_from));
    assert!(input.is_char_boundary(token.offset_to));

    while *raw_index < raw.len() && raw[*raw_index].0 < token.position {
        *raw_index += 1;
    }
    assert!(
        *raw_index < raw.len(),
        "output token position is missing from the raw stream"
    );
    let (position, offset_from, offset_to) = raw[*raw_index];
    assert_eq!(position, token.position, "position must match a raw token");
    assert_eq!(
        offset_from, token.offset_from,
        "offset_from must match the raw token"
    );
    assert_eq!(
        offset_to, token.offset_to,
        "offset_to must match the raw token"
    );
    *raw_index += 1;
}

fn check_analyzer(analyzer: &mut ArabicAnalyzer, input: &str, raw: &[(usize, usize, usize)]) {
    let mut stream = analyzer.token_stream(input);
    let mut raw_index = 0;
    let mut previous_end = 0;
    let mut previous_position: Option<usize> = None;
    while let Some(token) = stream.next() {
        assert_derived(input, token, raw, &mut raw_index);
        assert!(
            token.offset_from >= previous_end,
            "output tokens must not overlap"
        );
        if let Some(previous) = previous_position {
            assert!(
                token.position > previous,
                "output positions must strictly increase"
            );
        }
        previous_end = token.offset_to;
        previous_position = Some(token.position);
    }
}

fuzz_target!(|data: &[u8]| {
    let input = decode(data);
    let raw = raw_positions(&input);

    let mut analyzers = vec![
        ArabicAnalyzer::new(ArabicAnalyzerConfig::arabic_search()),
        ArabicAnalyzer::new(ArabicAnalyzerConfig::lucene_compatible()),
        ArabicAnalyzer::new(ArabicAnalyzerConfig::minimal()),
        ArabicAnalyzer::new(ArabicAnalyzerConfig {
            normalize: false,
            ..ArabicAnalyzerConfig::default()
        }),
        ArabicAnalyzer::builder()
            .normalize_ta_marbuta(true)
            .normalize_alef_maksura(true)
            .build(),
        ArabicAnalyzer::builder()
            .without_stemmer()
            .with_stopwords_enabled(false)
            .build(),
    ];
    #[cfg(feature = "snowball")]
    analyzers.push(
        ArabicAnalyzer::builder()
            .with_stemmer(tantivy_arabic_analyzer::StemmerKind::Snowball)
            .build(),
    );

    for analyzer in &mut analyzers {
        check_analyzer(analyzer, &input, &raw);
    }
});
