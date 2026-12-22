use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;

use tantivy::tokenizer::{TextAnalyzer, Token};
use tantivy_arabic_analyzer::{ArabicTokenizer, NormalizationFilter};
use tantivy_tokenizer_api::{TokenStream, Tokenizer};

fn normalize_with(input: &str, filter: NormalizationFilter) -> Vec<Token> {
    let mut analyzer = TextAnalyzer::builder(ArabicTokenizer::new())
        .filter(filter)
        .build();
    let mut stream = analyzer.token_stream(input);
    let mut tokens = Vec::new();
    while let Some(token) = stream.next() {
        tokens.push(token.clone());
    }
    tokens
}

fn join_tokens(tokens: &[Token], separator: &str) -> String {
    tokens
        .iter()
        .map(|token| token.text.as_str())
        .collect::<Vec<_>>()
        .join(separator)
}

fn assert_normalized(input: &str, filter: NormalizationFilter, expected: &[&str]) {
    let tokens = normalize_with(input, filter);
    let actual: Vec<&str> = tokens.iter().map(|token| token.text.as_str()).collect();
    assert_eq!(actual, expected, "unexpected normalization for {input:?}");
}

#[test]
fn strips_diacritics_by_default() {
    let filter = NormalizationFilter::default();
    assert_normalized("كِتَاب", filter.clone(), &["كتاب"]);
    assert_normalized("مُحَمَّد", filter.clone(), &["محمد"]);
    assert_normalized("هَٰذَا", filter.clone(), &["هذا"]);
    assert_normalized("كَتَّابٌ", filter.clone(), &["كتاب"]);
    assert_normalized("كتاب", filter.clone(), &["كتاب"]);

    // U+0653..=U+065F are not stripped: they stay for NFC recomposition (S3).
    assert_normalized("ا\u{0654}حمد", filter, &["ا\u{0654}حمد"]);
}

#[test]
fn strip_diacritics_false_keeps_the_token_unchanged() {
    let filter = NormalizationFilter::default().strip_diacritics(false);
    assert_normalized("كِتَاب", filter.clone(), &["كِتَاب"]);
    assert_normalized("هَٰذَا", filter.clone(), &["هَٰذَا"]);
    assert_normalized("مُحَمَّد", filter.clone(), &["مُحَمَّد"]);
    // Tatweel removal still applies when only diacritics removal is disabled.
    assert_normalized("كِتَابٌ", filter.strip_tatweel(true), &["كِتَابٌ"]);

    let both_off = NormalizationFilter::default()
        .strip_diacritics(false)
        .strip_tatweel(false);
    assert_normalized("كِتَابٌ", both_off, &["كِتَابٌ"]);
}

#[test]
fn strips_tatweel_including_edges() {
    let filter = NormalizationFilter::default();
    assert_normalized("كـــتاب", filter.clone(), &["كتاب"]);
    assert_normalized("ـكتابـ", filter.clone(), &["كتاب"]);
    assert_normalized("روبرـــــت", filter.clone(), &["روبرت"]);
    assert_normalized("ـ", filter.clone(), &[]);
    assert_normalized("كتاب", filter.clone(), &["كتاب"]);

    // Diacritics removal still applies when only tatweel removal is disabled.
    assert_normalized("كِتَابٌ", filter.clone().strip_tatweel(false), &["كتاب"]);
}

#[test]
fn strip_tatweel_false_keeps_the_token_unchanged() {
    let filter = NormalizationFilter::default().strip_tatweel(false);
    assert_normalized("كـــتاب", filter.clone(), &["كـــتاب"]);
    assert_normalized("ـكتابـ", filter.clone(), &["ـكتابـ"]);
    assert_normalized("ـ", filter.clone(), &["ـ"]);

    let both_off = filter.strip_diacritics(false);
    assert_normalized("كِتَابٌ", both_off, &["كِتَابٌ"]);
}

#[test]
fn drops_tokens_that_become_empty() {
    let filter = NormalizationFilter::default();
    assert_normalized("ـ", filter.clone(), &[]);
    assert_normalized("َُِ", filter.clone(), &[]);

    // With the matching option disabled the token is not empty and survives.
    assert_normalized("ـ", filter.clone().strip_tatweel(false), &["ـ"]);
    assert_normalized("َُِ", filter.clone().strip_diacritics(false), &["َُِ"]);

    // Dropping happens per token; the other tokens are still normalized.
    let text = "قَبْلُ َُِ بَعْدُ";
    let tokens = normalize_with(text, filter);
    assert_eq!(
        tokens.iter().map(|t| t.text.as_str()).collect::<Vec<_>>(),
        ["قبل", "بعد"]
    );
    // The dropped token was at position 1, so the surviving positions keep
    // their original values (0 and 2) and are not renumbered.
    assert_eq!(tokens[0].position, 0);
    assert_eq!(tokens[1].position, 2);
    assert_eq!(&text[tokens[0].offset_from..tokens[0].offset_to], "قَبْلُ");
    assert_eq!(&text[tokens[1].offset_from..tokens[1].offset_to], "بَعْدُ");
}

#[test]
fn offsets_cover_the_original_text_and_positions_stay_untouched() {
    let input = "كِتَاب";
    // Six code points (ك, kasra, ت, fatha, ا, ب) × 2 bytes each.
    assert_eq!(input.len(), 12);
    let tokens = normalize_with(input, NormalizationFilter::default());
    assert_eq!(tokens.len(), 1);
    let token = &tokens[0];
    assert_eq!(token.text, "كتاب");
    assert_eq!(token.offset_from, 0);
    assert_eq!(token.offset_to, 12);
    assert_eq!(&input[token.offset_from..token.offset_to], "كِتَاب");
    assert_eq!(token.position, 0);
    assert_eq!(token.position_length, 1);

    let text = "  كِتَابُ   مُحَمَّدٌ  ";
    let raw = raw_tokens(text);
    let filtered = normalize_with(text, NormalizationFilter::default());
    assert_eq!(
        filtered.iter().map(|t| t.text.as_str()).collect::<Vec<_>>(),
        ["كتاب", "محمد"]
    );
    assert_eq!(filtered.len(), raw.len());
    for (raw_token, token) in raw.iter().zip(&filtered) {
        assert_eq!(token.position, raw_token.position);
        assert_eq!(token.position_length, raw_token.position_length);
        assert_eq!(token.offset_from, raw_token.offset_from);
        assert_eq!(token.offset_to, raw_token.offset_to);
        assert!(text.is_char_boundary(token.offset_from));
        assert!(text.is_char_boundary(token.offset_to));
        assert_eq!(&text[token.offset_from..token.offset_to], raw_token.text);
    }
    assert_eq!(
        filtered
            .iter()
            .map(|t| &text[t.offset_from..t.offset_to])
            .collect::<Vec<_>>(),
        ["كِتَابُ", "مُحَمَّدٌ"]
    );
}

fn collect_through(analyzer: &mut TextAnalyzer, text: &str) -> Vec<String> {
    let mut stream = analyzer.token_stream(text);
    let mut tokens = Vec::new();
    while let Some(token) = stream.next() {
        tokens.push(token.text.clone());
    }
    tokens
}

#[test]
fn filter_is_reusable_across_streams() {
    let mut analyzer = TextAnalyzer::builder(ArabicTokenizer::new())
        .filter(NormalizationFilter::default())
        .build();
    assert_eq!(collect_through(&mut analyzer, "كِتَابٌ"), ["كتاب"]);
    assert_eq!(collect_through(&mut analyzer, "ـ َُِ"), Vec::<String>::new());
    assert_eq!(collect_through(&mut analyzer, "مُحَمَّدٌ"), ["محمد"]);
}

// Rows whose expected output is fully determined by the S2 option subset
// (`strip_diacritics`, `strip_tatweel`). The remaining 24 rows depend on NFC
// and letter unification and are covered by S3.
const S2_NORMALIZATION_IDS: [&str; 19] = [
    "n-luc-06",
    "n-luc-07",
    "n-luc-08",
    "n-luc-09",
    "n-luc-10",
    "n-luc-11",
    "n-luc-12",
    "n-luc-13",
    "n-luc-14",
    "n-proj-02",
    "n-proj-06",
    "n-proj-07",
    "n-proj-16",
    "n-proj-17",
    "n-proj-18",
    "n-proj-19",
    "n-proj-20",
    "n-proj-21",
    "n-proj-29",
];

// Normalize stage edge cases that only need diacritics/tatweel removal.
const S2_EDGE_IDS: [&str; 5] = ["e12", "e13", "e14", "e15", "e24"];

#[test]
fn golden_s2_normalization_cases_pass_literally() {
    let rows = read_tsv("golden/normalization.tsv");
    assert_eq!(rows.len(), 43, "normalization.tsv should have 43 rows");

    let mut tested = 0;
    for row in &rows {
        let id = field(row, "id");
        if !S2_NORMALIZATION_IDS.contains(&id) {
            continue;
        }
        let input = parse_tsv_input(field(row, "input"));
        let expected = decode_expected(field(row, "expected"));
        let options = row.get("options").map_or("default", String::as_str);
        let filter = filter_from_options(options);
        let actual = join_tokens(&normalize_with(&input, filter), " ");
        assert_eq!(
            actual, expected,
            "golden normalization row {id} failed for input {input:?} with options {options:?}"
        );
        tested += 1;
    }
    assert_eq!(tested, S2_NORMALIZATION_IDS.len());
}

#[test]
fn golden_s2_edge_cases_pass_literally() {
    let rows = read_tsv("golden/edge_cases.tsv");
    assert_eq!(rows.len(), 36, "edge_cases.tsv should have 36 rows");

    let mut tested = 0;
    for row in &rows {
        let id = field(row, "id");
        if field(row, "stage") != "normalize" || !S2_EDGE_IDS.contains(&id) {
            continue;
        }
        let input = parse_tsv_input(field(row, "input"));
        let expected = decode_expected(field(row, "expected"));
        let actual = join_tokens(&normalize_with(&input, NormalizationFilter::default()), "|");
        assert_eq!(
            actual, expected,
            "edge case {id} failed for input {input:?}"
        );
        tested += 1;
    }
    assert_eq!(tested, S2_EDGE_IDS.len());
}

#[test]
fn normalization_is_idempotent_on_all_golden_rows() {
    let rows = read_tsv("golden/normalization.tsv");
    assert_eq!(rows.len(), 43, "normalization.tsv should have 43 rows");
    for row in &rows {
        let id = field(row, "id");
        let input = parse_tsv_input(field(row, "input"));
        let options = row.get("options").map_or("default", String::as_str);
        // Options owned by S3 are parsed for syntax only and are no-ops here.
        let filter = filter_from_options(options);
        let once = join_tokens(&normalize_with(&input, filter.clone()), " ");
        let twice = join_tokens(&normalize_with(&once, filter), " ");
        assert_eq!(
            once, twice,
            "normalization is not idempotent on {id} ({input:?}, {options:?})"
        );
    }
}

fn is_word_char(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, '\u{0640}' | '\u{064B}'..='\u{065F}' | '\u{0670}')
}

fn raw_tokens(text: &str) -> Vec<Token> {
    let mut tokenizer = ArabicTokenizer::new();
    let mut stream = tokenizer.token_stream(text);
    let mut tokens = Vec::new();
    while let Some(token) = stream.next() {
        tokens.push(token.clone());
    }
    tokens
}

fn reference_normalize(token: &Token, filter: &NormalizationFilter) -> String {
    token
        .text
        .chars()
        .filter(|&c| {
            let is_diacritic = matches!(c, '\u{064B}'..='\u{0652}' | '\u{0670}');
            !((filter.strips_diacritics() && is_diacritic)
                || (filter.strips_tatweel() && c == '\u{0640}'))
        })
        .collect()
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
fn property_matches_reference_and_preserves_offsets() {
    const ALPHABET: &[char] = &[
        ' ', '\t', '\n', '_', '-', '.', ',', '،', '؟', 'ا', 'ب', 'ت', 'ك', 'م', 'ة', 'ى', 'ء', 'ؤ',
        'ئ', '\u{0671}', '\u{0640}', '\u{064B}', '\u{064C}', '\u{064D}', '\u{064E}', '\u{064F}',
        '\u{0650}', '\u{0651}', '\u{0652}', '\u{0653}', '\u{0654}', '\u{0655}', '\u{065F}',
        '\u{0670}', '٠', '٩', '۰', '۹', '0', '9', 'a', 'Z', '😀', '\u{200C}',
    ];
    let option_sets = [
        NormalizationFilter::default(),
        NormalizationFilter::default().strip_diacritics(false),
        NormalizationFilter::default().strip_tatweel(false),
        NormalizationFilter::default()
            .strip_diacritics(false)
            .strip_tatweel(false),
    ];

    let mut state = 0xD1B5_4A32_D192_ED03u64;
    for case in 0..1500 {
        let len = (next_random(&mut state) % 36) as usize;
        let mut text = String::new();
        for _ in 0..len {
            let index = (next_random(&mut state) % ALPHABET.len() as u64) as usize;
            text.push(ALPHABET[index]);
        }

        let raw = raw_tokens(&text);
        for filter in &option_sets {
            let tokens = normalize_with(&text, filter.clone());
            let expected: Vec<&Token> = raw
                .iter()
                .filter(|token| !reference_normalize(token, filter).is_empty())
                .collect();
            assert_eq!(
                tokens.len(),
                expected.len(),
                "case {case}: token count for {text:?} with {filter:?}"
            );

            for (actual, raw_token) in tokens.iter().zip(expected) {
                let expected_text = reference_normalize(raw_token, filter);
                assert_eq!(
                    actual.text, expected_text,
                    "case {case}: text for {text:?} with {filter:?}"
                );
                assert_eq!(
                    actual.offset_from, raw_token.offset_from,
                    "case {case}: offset_from for {text:?}"
                );
                assert_eq!(
                    actual.offset_to, raw_token.offset_to,
                    "case {case}: offset_to for {text:?}"
                );
                assert_eq!(
                    actual.position, raw_token.position,
                    "case {case}: position for {text:?}"
                );
                assert_eq!(
                    actual.position_length, raw_token.position_length,
                    "case {case}: position_length for {text:?}"
                );
                assert!(text.is_char_boundary(actual.offset_from));
                assert!(text.is_char_boundary(actual.offset_to));
                assert_eq!(
                    &text[actual.offset_from..actual.offset_to],
                    raw_token.text,
                    "case {case}: offset slice for {text:?}"
                );

                for c in actual.text.chars() {
                    let is_diacritic = matches!(c, '\u{064B}'..='\u{0652}' | '\u{0670}');
                    let stripped = (filter.strips_diacritics() && is_diacritic)
                        || (filter.strips_tatweel() && c == '\u{0640}');
                    assert!(
                        !stripped,
                        "case {case}: stripped char {c:?} remained in {actual:?}"
                    );
                    assert!(
                        is_word_char(c),
                        "case {case}: non-word char {c:?} appeared in {actual:?}"
                    );
                }

                assert_eq!(
                    reference_normalize(actual, filter),
                    actual.text,
                    "case {case}: token is not idempotent: {actual:?}"
                );
            }
        }
    }
}

fn filter_from_options(options: &str) -> NormalizationFilter {
    let mut filter = NormalizationFilter::default();
    for part in options.split(';') {
        let part = part.trim();
        if part.is_empty() || part == "default" {
            continue;
        }
        let (key, value) = part
            .split_once('=')
            .unwrap_or_else(|| panic!("invalid option {part:?}"));
        let enabled = match value {
            "true" => true,
            "false" => false,
            other => panic!("invalid option value {other:?} in {part:?}"),
        };
        match key {
            "strip_diacritics" => filter = filter.strip_diacritics(enabled),
            "strip_tatweel" => filter = filter.strip_tatweel(enabled),
            // Validated above; these options belong to S3 and are no-ops here.
            "normalize_alef"
            | "normalize_ta_marbuta"
            | "normalize_alef_maksura"
            | "lowercase_latin"
            | "normalize_digits" => {}
            other => panic!("unknown normalization option {other:?}"),
        }
    }
    filter
}

fn data_file(relative: &str) -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("data")
        .join(relative);
    fs::read_to_string(&path)
        .unwrap_or_else(|err| panic!("failed to read {}: {err}", path.display()))
}

fn read_tsv(relative: &str) -> Vec<HashMap<String, String>> {
    let contents = data_file(relative);
    let mut lines = contents.lines();
    let header_line = lines
        .next()
        .unwrap_or_else(|| panic!("{relative} has no header"));
    let header: Vec<&str> = header_line.split('\t').collect();
    let mut rows = Vec::new();
    for line in lines.filter(|line| !line.is_empty()) {
        let fields: Vec<&str> = line.split('\t').collect();
        assert_eq!(
            fields.len(),
            header.len(),
            "column count mismatch in {relative}: {line:?}"
        );
        let mut row = HashMap::new();
        for (name, value) in header.iter().zip(fields) {
            row.insert((*name).to_owned(), value.to_owned());
        }
        rows.push(row);
    }
    rows
}

fn field<'a>(row: &'a HashMap<String, String>, name: &str) -> &'a str {
    row.get(name)
        .unwrap_or_else(|| panic!("missing column {name}"))
        .as_str()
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

fn decode_expected(raw: &str) -> String {
    if raw == "<empty>" {
        String::new()
    } else {
        unescape_tsv(raw)
    }
}
