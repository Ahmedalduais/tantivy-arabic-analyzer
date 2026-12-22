use std::fs;
use std::path::PathBuf;

use tantivy::tokenizer::SimpleTokenizer;
use tantivy_arabic_analyzer::ArabicTokenizer;
use tantivy_tokenizer_api::{Token, TokenStream, Tokenizer};

fn collect_tokens<T: Tokenizer>(tokenizer: &mut T, text: &str) -> Vec<Token> {
    let mut stream = tokenizer.token_stream(text);
    let mut tokens = Vec::new();
    while let Some(token) = stream.next() {
        tokens.push(token.clone());
    }
    tokens
}

fn arabic_tokens(text: &str) -> Vec<Token> {
    collect_tokens(&mut ArabicTokenizer::new(), text)
}

fn token_texts(text: &str) -> Vec<String> {
    arabic_tokens(text)
        .into_iter()
        .map(|token| token.text)
        .collect()
}

fn texts(tokens: &[Token]) -> Vec<&str> {
    tokens.iter().map(|token| token.text.as_str()).collect()
}

/// Checks positions, byte offsets, UTF-8 boundaries, and slices for a token stream.
fn assert_offsets(text: &str, tokens: &[Token]) {
    let mut previous_end = 0;
    for (index, token) in tokens.iter().enumerate() {
        assert_eq!(token.position, index, "position mismatch for token {index}");
        assert_eq!(
            token.position_length, 1,
            "position_length for token {index}"
        );
        assert!(!token.text.is_empty(), "empty token at index {index}");
        assert!(
            token.offset_from < token.offset_to,
            "empty range for token {index}: {}..{}",
            token.offset_from,
            token.offset_to
        );
        assert!(
            token.offset_to <= text.len(),
            "token {index} range exceeds text length"
        );
        assert!(
            text.is_char_boundary(token.offset_from),
            "offset_from of token {index} is not a UTF-8 boundary"
        );
        assert!(
            text.is_char_boundary(token.offset_to),
            "offset_to of token {index} is not a UTF-8 boundary"
        );
        assert_eq!(
            &text[token.offset_from..token.offset_to],
            token.text,
            "slice mismatch for token {index}"
        );
        if index > 0 {
            assert!(
                token.offset_from > previous_end,
                "token {index} overlaps or touches the previous token without a delimiter"
            );
        }
        previous_end = token.offset_to;
    }
}

#[test]
fn vocalized_word_followed_by_arabic_comma_is_one_token() {
    let text = "كَتَبَ،";
    let tokens = arabic_tokens(text);
    assert_eq!(tokens.len(), 1);
    let token = &tokens[0];
    assert_eq!(token.text, "كَتَبَ");
    assert_eq!(token.offset_from, 0);
    assert_eq!(token.offset_to, "كَتَبَ".len());
    assert_eq!(&text[token.offset_from..token.offset_to], "كَتَبَ");
    assert_offsets(text, &tokens);
}

#[test]
fn vocalized_sentence_produces_three_tokens() {
    let text = "الكتابُ في المكتبةِ";
    let tokens = arabic_tokens(text);
    assert_eq!(texts(&tokens), ["الكتابُ", "في", "المكتبةِ"]);
    assert_offsets(text, &tokens);
}

#[test]
fn surrounding_and_repeated_spaces_are_ignored() {
    let text = "  محمد   علي  ";
    let tokens = arabic_tokens(text);
    assert_eq!(texts(&tokens), ["محمد", "علي"]);
    assert_eq!(tokens[0].offset_from, 2);
    assert_eq!(tokens[0].offset_to, 10);
    assert_eq!(tokens[1].offset_from, 13);
    assert_eq!(tokens[1].offset_to, 19);
    assert_offsets(text, &tokens);
}

#[test]
fn empty_and_whitespace_only_inputs_have_no_tokens() {
    for text in ["", "   ", "\t\n\r", " \u{00A0}\u{2003} "] {
        let tokens = arabic_tokens(text);
        assert!(tokens.is_empty(), "expected no tokens for {text:?}");
    }
}

#[test]
fn letters_and_digits_stay_together_per_golden_examples() {
    let text = "كتاب123";
    let tokens = arabic_tokens(text);
    assert_eq!(texts(&tokens), ["كتاب123"]);
    assert_offsets(text, &tokens);

    let text = "abc_def";
    let tokens = arabic_tokens(text);
    assert_eq!(texts(&tokens), ["abc", "def"]);
    assert_offsets(text, &tokens);
}

#[test]
fn arabic_indic_digits_form_independent_tokens() {
    let text = "٠١٢٣ مرحبا";
    let tokens = arabic_tokens(text);
    assert_eq!(texts(&tokens), ["٠١٢٣", "مرحبا"]);
    assert_offsets(text, &tokens);

    assert_eq!(token_texts("۱۲۳ مرحبا"), ["۱۲۳", "مرحبا"]);
    assert_eq!(token_texts("123 مرحبا"), ["123", "مرحبا"]);
}

#[test]
fn degenerate_inputs_do_not_panic() {
    assert_eq!(token_texts("ـ"), ["ـ"]);
    assert_eq!(token_texts("ـكتابـ"), ["ـكتابـ"]);
    assert_eq!(token_texts("َُِ"), ["َُِ"]);
    assert_eq!(token_texts("ـ\u{064B}\u{0670}"), ["ـ\u{064B}\u{0670}"]);
    assert_eq!(token_texts("\u{200C}"), Vec::<String>::new());
    assert_eq!(token_texts("\u{200D}"), Vec::<String>::new());
    assert_eq!(token_texts("\u{200C}\u{200D}"), Vec::<String>::new());
    assert_eq!(token_texts("مرحبا\u{200C}بالعالم"), ["مرحبا", "بالعالم"]);
    assert_eq!(token_texts("مرحبا\u{200D}بالعالم"), ["مرحبا", "بالعالم"]);
    assert_eq!(token_texts("😀"), Vec::<String>::new());
    assert_eq!(token_texts("😀🚀"), Vec::<String>::new());
    assert_eq!(token_texts("😀 مرحبا 🚀"), ["مرحبا"]);
    assert_eq!(token_texts("e\u{0301}"), ["e"]);
    assert_eq!(token_texts("a\tb\nc\rd"), ["a", "b", "c", "d"]);
    let long = "ا".repeat(1000);
    assert_eq!(token_texts(&long), [long.as_str()]);
}

fn is_word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '\u{0640}' || matches!(c, '\u{064B}'..='\u{065F}' | '\u{0670}')
}

fn next_random(state: &mut u64) -> u64 {
    let mut x = *state;
    x ^= x << 13;
    x ^= x >> 7;
    x ^= x << 17;
    *state = x;
    x
}

#[test]
fn property_offsets_and_tokens_are_well_formed() {
    const ALPHABET: &[char] = &[
        ' ', '\t', '\n', '\r', '_', '-', '.', ',', '!', '?', 'ا', 'ب', 'ت', 'ك', 'م', 'ة', 'ى',
        'ء', '\u{0671}', '\u{0640}', '\u{064B}', '\u{064E}', '\u{0651}', '\u{0652}', '\u{0653}',
        '\u{0654}', '\u{065F}', '\u{0670}', '٠', '١', '٩', '۰', '۹', '0', '1', '9', 'a', 'Z', '،',
        '؛', '؟', '»', '«', '\u{066A}', '\u{066B}', '\u{066C}', '\u{200C}', '\u{200D}', '😀', '🚀',
        '\u{0301}', '\u{066D}', '—',
    ];

    let mut state = 0x9E37_79B9_7F4A_7C15u64;
    for case in 0..4000 {
        let len = (next_random(&mut state) % 48) as usize;
        let mut text = String::new();
        for _ in 0..len {
            let index = (next_random(&mut state) % ALPHABET.len() as u64) as usize;
            text.push(ALPHABET[index]);
        }

        let tokens = arabic_tokens(&text);
        assert_offsets(&text, &tokens);

        let reference: Vec<String> = text
            .split(|c: char| !is_word_char(c))
            .filter(|part| !part.is_empty())
            .map(str::to_owned)
            .collect();
        let actual: Vec<String> = tokens.iter().map(|token| token.text.clone()).collect();
        assert_eq!(actual, reference, "case {case} failed for input {text:?}");

        let mut covered = vec![false; text.len()];
        for token in &tokens {
            for slot in &mut covered[token.offset_from..token.offset_to] {
                *slot = true;
            }
        }
        for (index, c) in text.char_indices() {
            if !covered[index] {
                assert!(
                    !is_word_char(c),
                    "word char {c:?} at byte {index} was dropped in {text:?}"
                );
            }
        }
    }
}

#[test]
fn comparison_with_simple_tokenizer_on_vocalized_text() {
    let text = "كَتَبَ الطالبُ في المكتبةِ، ثم قرأَ كتابًا جديدًا.";
    let mut simple = SimpleTokenizer::default();
    let mut arabic = ArabicTokenizer::new();
    let simple_tokens = collect_tokens(&mut simple, text);
    let arabic_tokens = collect_tokens(&mut arabic, text);

    let expected = [
        "كَتَبَ",
        "الطالبُ",
        "في",
        "المكتبةِ",
        "ثم",
        "قرأَ",
        "كتابًا",
        "جديدًا",
    ];
    assert_eq!(texts(&arabic_tokens), expected);
    assert_offsets(text, &arabic_tokens);

    // Verified on Tantivy 0.27 and Rust 1.88+: `char::is_alphanumeric()` is true
    // for Arabic combining marks (U+064B..=U+065F), the superscript alef (U+0670),
    // and tatweel (U+0640), so `SimpleTokenizer` also keeps diacritics inside the
    // token. This test documents that parity instead of a fragmentation that does
    // not occur on this toolchain.
    assert_eq!(simple_tokens, arabic_tokens);
    assert_eq!(texts(&simple_tokens), expected);
}

fn data_file(relative: &str) -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("data")
        .join(relative);
    fs::read_to_string(&path)
        .unwrap_or_else(|err| panic!("failed to read {}: {err}", path.display()))
}

fn unescape_tsv(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('n') => out.push('\n'),
            Some('t') => out.push('\t'),
            Some('r') => out.push('\r'),
            Some('\\') => out.push('\\'),
            Some('u') => {
                let hex: String = chars.by_ref().take(4).collect();
                assert_eq!(hex.chars().count(), 4, "invalid \\u escape in {input:?}");
                let code = u32::from_str_radix(&hex, 16).expect("valid hex in \\u escape");
                out.push(char::from_u32(code).expect("valid Unicode scalar in \\u escape"));
            }
            other => panic!("unsupported escape \\{other:?} in {input:?}"),
        }
    }
    out
}

fn parse_tsv_input(raw: &str) -> String {
    if raw == "<empty>" {
        String::new()
    } else {
        unescape_tsv(raw)
    }
}

fn parse_expected_tokens(raw: &str) -> Vec<String> {
    if raw == "<empty>" {
        Vec::new()
    } else {
        raw.split('|').map(str::to_owned).collect()
    }
}

#[test]
fn golden_tokenizer_cases_pass_literally() {
    let contents = data_file("golden/tokenizer.tsv");
    let mut lines = contents.lines();
    let header = lines.next().expect("tokenizer.tsv header");
    assert_eq!(header, "id\tinput\texpected_tokens\tsource\tnote");

    let mut count = 0;
    for line in lines.filter(|line| !line.is_empty()) {
        let fields: Vec<&str> = line.split('\t').collect();
        assert_eq!(fields.len(), 5, "unexpected column count in line {line:?}");
        let id = fields[0];
        let input = parse_tsv_input(fields[1]);
        let expected = parse_expected_tokens(fields[2]);
        let tokens = arabic_tokens(&input);
        assert_offsets(&input, &tokens);
        let actual: Vec<String> = tokens.into_iter().map(|token| token.text).collect();
        assert_eq!(
            actual, expected,
            "golden tokenizer case {id} failed for input {input:?}"
        );
        count += 1;
    }
    assert_eq!(count, 30, "expected 30 golden tokenizer cases");
}

#[test]
fn golden_tokenizer_edge_cases_pass_literally() {
    let contents = data_file("golden/edge_cases.tsv");
    let mut lines = contents.lines();
    let header = lines.next().expect("edge_cases.tsv header");
    assert_eq!(header, "id\tstage\tpreset\tinput\texpected\tnote");

    let mut count = 0;
    for line in lines.filter(|line| !line.is_empty()) {
        let fields: Vec<&str> = line.split('\t').collect();
        assert_eq!(fields.len(), 6, "unexpected column count in line {line:?}");
        if fields[1] != "tokenizer" {
            continue;
        }
        let id = fields[0];
        let input = parse_tsv_input(fields[3]);
        let expected = parse_expected_tokens(fields[4]);
        let tokens = arabic_tokens(&input);
        assert_offsets(&input, &tokens);
        let actual: Vec<String> = tokens.into_iter().map(|token| token.text).collect();
        assert_eq!(
            actual, expected,
            "tokenizer edge case {id} failed for input {input:?}"
        );
        count += 1;
    }
    assert_eq!(count, 11, "expected 11 tokenizer edge cases");
}
