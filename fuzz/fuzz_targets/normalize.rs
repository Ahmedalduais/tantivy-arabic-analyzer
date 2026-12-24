#![no_main]

//! Fuzz target for tokenization + the normalization stage.
//!
//! Run with: `cargo +nightly fuzz run normalize`

use libfuzzer_sys::fuzz_target;
use tantivy_arabic_analyzer::{ArabicTokenizer, NormalizationFilter};
use tantivy_tokenizer_api::{Token, TokenFilter, TokenStream, Tokenizer};

/// Alphabet of interesting characters for Arabic normalization, covering
/// letters, all diacritic classes, tatweel, digits, Latin case, and format
/// characters. Input bytes are mapped modulo the alphabet length.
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

/// Collects the raw tokens and checks their invariants; returns
/// `(position, offset_from, offset_to)` for each raw token.
fn raw_positions(input: &str) -> Vec<(usize, usize, usize)> {
    let mut tokenizer = ArabicTokenizer::new();
    let mut stream = tokenizer.token_stream(input);
    let mut raw = Vec::new();
    let mut previous_end = 0;
    while let Some(token) = stream.next() {
        assert!(!token.text.is_empty());
        assert_eq!(token.position, raw.len());
        assert_eq!(token.position_length, 1);
        assert!(token.offset_from < token.offset_to);
        assert!(token.offset_to <= input.len());
        assert!(input.is_char_boundary(token.offset_from));
        assert!(input.is_char_boundary(token.offset_to));
        assert!(token.offset_from >= previous_end);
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
        "an emitted normalized token must not be empty"
    );
    assert_eq!(token.position_length, 1);
    assert!(token.offset_from < token.offset_to);
    assert!(token.offset_to <= input.len());
    assert!(input.is_char_boundary(token.offset_from));
    assert!(input.is_char_boundary(token.offset_to));

    while *raw_index < raw.len() && raw[*raw_index].0 < token.position {
        *raw_index += 1;
    }
    assert!(
        *raw_index < raw.len(),
        "normalized position missing from raw stream"
    );
    let (position, offset_from, offset_to) = raw[*raw_index];
    assert_eq!(position, token.position);
    assert_eq!(offset_from, token.offset_from);
    assert_eq!(offset_to, token.offset_to);
    *raw_index += 1;
}

fn check(
    filter: NormalizationFilter,
    input: &str,
    raw: &[(usize, usize, usize)],
    assert_text: impl Fn(&str),
) {
    let mut tokenizer = filter.transform(ArabicTokenizer::new());
    let mut stream = tokenizer.token_stream(input);
    let mut raw_index = 0;
    let mut previous_end = 0;
    let mut previous_position: Option<usize> = None;
    while let Some(token) = stream.next() {
        assert_derived(input, token, raw, &mut raw_index);
        assert!(token.offset_from >= previous_end);
        if let Some(previous) = previous_position {
            assert!(token.position > previous);
        }
        assert_text(&token.text);
        previous_end = token.offset_to;
        previous_position = Some(token.position);
    }
}

fuzz_target!(|data: &[u8]| {
    let input = decode(data);
    let raw = raw_positions(&input);

    // Default filter: diacritics and tatweel stripped, alef/digits/Latin case
    // unified, ta marbuta and alef maksura preserved.
    check(NormalizationFilter::default(), &input, &raw, |text| {
        for c in text.chars() {
            assert!(!matches!(
                c,
                '\u{064B}'..='\u{0652}' | '\u{0670}' | '\u{0640}'
            ));
            assert!(!c.is_ascii_uppercase());
            assert!(!matches!(c, '\u{0660}'..='\u{0669}' | '\u{06F0}'..='\u{06F9}'));
        }
    });

    // Reference configuration (Lucene-equivalent): ta marbuta and alef
    // maksura are unified as well.
    check(
        NormalizationFilter::default()
            .normalize_ta_marbuta(true)
            .normalize_alef_maksura(true),
        &input,
        &raw,
        |text| {
            assert!(!text.chars().any(|c| matches!(c, 'ة' | 'ى')));
        },
    );

    // Everything disabled except NFC: tokens keep their letters.
    check(
        NormalizationFilter::default()
            .strip_diacritics(false)
            .strip_tatweel(false)
            .normalize_alef(false)
            .lowercase_latin(false)
            .normalize_digits(false),
        &input,
        &raw,
        |_| {},
    );

    // Keep diacritics while still stripping tatweel and unifying letters.
    check(
        NormalizationFilter::default().strip_diacritics(false),
        &input,
        &raw,
        |text| {
            assert!(!text.contains('\u{0640}'));
        },
    );

    // Keep alef forms.
    check(
        NormalizationFilter::default().normalize_alef(false),
        &input,
        &raw,
        |_| {},
    );
});
