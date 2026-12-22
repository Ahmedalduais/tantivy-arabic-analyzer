use std::collections::HashSet;
use std::fs;
use std::path::PathBuf;

use proptest::prelude::*;
use tantivy::tokenizer::{TextAnalyzer, Token};
use tantivy_arabic_analyzer::{
    ArabicAnalyzer, ArabicAnalyzerConfig, ArabicTokenizer, NormalizationFilter,
};
use tantivy_tokenizer_api::{TokenStream, Tokenizer};

/// Number of generated cases for every property in this file. The S9 gate
/// requires at least 1000 cases per property.
const PROPTEST_CASES: u32 = 1024;

// ---------------------------------------------------------------------------
// Token collection and invariants
// ---------------------------------------------------------------------------

fn collect_tokens<T: Tokenizer>(tokenizer: &mut T, input: &str) -> Vec<Token> {
    let mut stream = tokenizer.token_stream(input);
    let mut tokens = Vec::new();
    while let Some(token) = stream.next() {
        tokens.push(token.clone());
    }
    tokens
}

fn collect_analyzer(analyzer: &mut ArabicAnalyzer, input: &str) -> Vec<Token> {
    collect_tokens(analyzer, input)
}

/// Collects tokens from a Tantivy `TextAnalyzer` (which has its own inherent
/// `token_stream` method and does not implement `tantivy_tokenizer_api::Tokenizer`).
fn collect_text_analyzer(analyzer: &mut TextAnalyzer, input: &str) -> Vec<Token> {
    let mut stream = analyzer.token_stream(input);
    let mut tokens = Vec::new();
    while let Some(token) = stream.next() {
        tokens.push(token.clone());
    }
    tokens
}

fn texts(tokens: &[Token]) -> Vec<&str> {
    tokens.iter().map(|token| token.text.as_str()).collect()
}

fn format_tokens(tokens: &[Token]) -> String {
    if tokens.is_empty() {
        "<empty>".to_owned()
    } else {
        texts(tokens).join("|")
    }
}

fn preset_analyzers() -> Vec<ArabicAnalyzer> {
    vec![
        ArabicAnalyzer::new(ArabicAnalyzerConfig::arabic_search()),
        ArabicAnalyzer::new(ArabicAnalyzerConfig::lucene_compatible()),
        ArabicAnalyzer::new(ArabicAnalyzerConfig::minimal()),
    ]
}

/// Invariants of raw `ArabicTokenizer` output: sequential positions, valid
/// UTF-8 byte offsets, non-empty tokens, and token text equal to its slice.
fn assert_raw_token_invariants(input: &str, tokens: &[Token]) {
    let mut previous_end = 0;
    for (index, token) in tokens.iter().enumerate() {
        assert_eq!(token.position, index, "position mismatch at token {index}");
        assert_eq!(token.position_length, 1, "position_length at token {index}");
        assert!(!token.text.is_empty(), "empty token at index {index}");
        assert!(
            token.offset_from < token.offset_to,
            "empty range at token {index}: {}..{}",
            token.offset_from,
            token.offset_to
        );
        assert!(
            token.offset_to <= input.len(),
            "token {index} exceeds input length {}",
            input.len()
        );
        assert!(
            input.is_char_boundary(token.offset_from),
            "offset_from of token {index} is not a UTF-8 boundary"
        );
        assert!(
            input.is_char_boundary(token.offset_to),
            "offset_to of token {index} is not a UTF-8 boundary"
        );
        assert_eq!(
            &input[token.offset_from..token.offset_to],
            token.text,
            "slice mismatch at token {index}"
        );
        if index > 0 {
            assert!(
                token.offset_from >= previous_end,
                "token {index} overlaps the previous token"
            );
        }
        previous_end = token.offset_to;
    }
}

/// Invariants of any analyzer stage (normalization, stop words, stemming):
/// tokens are never empty, positions only increase, offsets stay on UTF-8
/// boundaries inside the original input, and every surviving token maps back
/// to one raw tokenizer token with the exact same offsets.
fn assert_derived_token_invariants(input: &str, tokens: &[Token], raw: &[Token]) {
    assert!(
        tokens.len() <= raw.len(),
        "filters cannot invent tokens: {} > {}",
        tokens.len(),
        raw.len()
    );
    let mut raw_index = 0;
    let mut previous_end = 0;
    let mut previous_position = None;
    for (index, token) in tokens.iter().enumerate() {
        assert!(!token.text.is_empty(), "empty output token at {index}");
        assert_eq!(token.position_length, 1, "position_length at {index}");
        assert!(
            token.offset_from < token.offset_to,
            "empty range at token {index}"
        );
        assert!(token.offset_to <= input.len(), "token {index} out of input");
        assert!(
            input.is_char_boundary(token.offset_from),
            "offset_from of token {index} is not a UTF-8 boundary"
        );
        assert!(
            input.is_char_boundary(token.offset_to),
            "offset_to of token {index} is not a UTF-8 boundary"
        );
        assert!(
            token.offset_from >= previous_end,
            "token {index} overlaps the previous token"
        );
        if let Some(previous) = previous_position {
            assert!(
                token.position > previous,
                "positions must increase: {previous} then {}",
                token.position
            );
        }

        while raw_index < raw.len() && raw[raw_index].position < token.position {
            raw_index += 1;
        }
        assert!(
            raw_index < raw.len(),
            "output token position {} is missing from the raw stream",
            token.position
        );
        let origin = &raw[raw_index];
        assert_eq!(origin.position, token.position);
        assert_eq!(origin.offset_from, token.offset_from);
        assert_eq!(origin.offset_to, token.offset_to);
        assert_eq!(&input[token.offset_from..token.offset_to], origin.text);

        raw_index += 1;
        previous_end = token.offset_to;
        previous_position = Some(token.position);
    }
}

// ---------------------------------------------------------------------------
// S9 boundary-case table
// ---------------------------------------------------------------------------

struct BoundaryCase {
    id: &'static str,
    category: &'static str,
    input: String,
    /// Expected `arabic_search` tokens joined with `|`, or `<empty>`.
    expected: String,
}

impl BoundaryCase {
    fn new(
        id: &'static str,
        category: &'static str,
        input: impl Into<String>,
        expected: &str,
    ) -> Self {
        Self {
            id,
            category,
            input: input.into(),
            expected: expected.to_owned(),
        }
    }
}

/// The 39-case S9 boundary table. It is a superset of the 36 golden rows in
/// `data/golden/edge_cases.tsv` and covers every scenario required by the
/// sprint task: empty input, spaces only, diacritics only, tatweel only,
/// emoji, symbols, ZWJ/ZWNJ, Arabic/Latin digits, mixed Arabic/English, a
/// 10k-character word, repeated punctuation, leading/trailing diacritics,
/// and newlines/tabs.
fn boundary_cases() -> Vec<BoundaryCase> {
    let mut cases = vec![
        BoundaryCase::new("b01", "empty", "", "<empty>"),
        BoundaryCase::new("b02", "whitespace_only", "   ", "<empty>"),
        BoundaryCase::new("b03", "whitespace_only", " \t\n\r\n\t ", "<empty>"),
        BoundaryCase::new("b04", "whitespace_only", "\u{00A0}\u{2003}", "<empty>"),
        BoundaryCase::new(
            "b05",
            "diacritics_only",
            "\u{064E}\u{064F}\u{0650}\u{0652}\u{0651}",
            "<empty>",
        ),
        BoundaryCase::new("b06", "diacritics_only", "\u{0670}", "<empty>"),
        BoundaryCase::new("b07", "tatweel_only", "ــــ", "<empty>"),
        BoundaryCase::new("b08", "tatweel_only", "ـ\u{064E}ـ\u{064F}", "<empty>"),
        BoundaryCase::new("b09", "emoji", "😀🚀🧪", "<empty>"),
        BoundaryCase::new("b10", "emoji", "😀كتاب😀مكتبة😀", "كتاب|مكتب"),
        BoundaryCase::new("b11", "symbols", "©®™€£±×÷", "<empty>"),
        BoundaryCase::new("b12", "symbols", "e\u{0301}cole", "e|cole"),
        BoundaryCase::new("b13", "punctuation", "؟!؟!،؛،؛...---", "<empty>"),
        BoundaryCase::new("b14", "punctuation", "الكتاب؟!،؛...المكتبة", "كتاب|مكتب"),
        BoundaryCase::new("b15", "zwj_zwnj", "\u{200C}\u{200D}\u{200C}", "<empty>"),
        BoundaryCase::new("b16", "zwj_zwnj", "مرحبا\u{200C}بالعالم", "مرحبا|عالم"),
        BoundaryCase::new("b17", "zwj_zwnj", "مرحبا\u{200D}بالعالم", "مرحبا|عالم"),
        BoundaryCase::new("b18", "zwj_zwnj", "كتاب\u{200D}", "كتاب"),
        BoundaryCase::new("b19", "digits", "٠١٢٣٤٥٦٧٨٩", "0123456789"),
        BoundaryCase::new("b20", "digits", "۰۱۲۳۴۵۶۷۸۹", "0123456789"),
        BoundaryCase::new("b21", "digits", "0123456789", "0123456789"),
        BoundaryCase::new("b22", "digits", "١٢3٤5", "12345"),
        BoundaryCase::new(
            "b23",
            "mixed_arabic_english",
            "عربي123English٤٥٦",
            "عربي123english456",
        ),
        BoundaryCase::new(
            "b24",
            "mixed_arabic_english",
            "عربي English 123",
            "عرب|english|123",
        ),
        BoundaryCase::new("b25", "mixed_arabic_english", "عربي_إنجليزي", "عرب|انجليز"),
        BoundaryCase::new("b26", "punctuation", "3.14", "3|14"),
        BoundaryCase::new("b27", "diacritics_edges", "\u{064E}كتاب", "كتاب"),
        BoundaryCase::new("b28", "diacritics_edges", "كتابٌ", "كتاب"),
        BoundaryCase::new("b29", "diacritics_edges", "\u{064E}كتابٌ", "كتاب"),
        BoundaryCase::new("b30", "diacritics_edges", "\u{064E} الكتاب", "كتاب"),
        BoundaryCase::new(
            "b31",
            "whitespace_separators",
            "أحمد\tكتب\nفي\r\nالمكتبة",
            "احمد|كتب|مكتب",
        ),
        BoundaryCase::new("b32", "format_characters", "\u{200E}مرحبا\u{200F}", "مرحبا"),
        BoundaryCase::new(
            "b33",
            "whitespace_separators",
            "مرحبا\u{00A0}بالعالم",
            "مرحبا|عالم",
        ),
        BoundaryCase::new("b34", "tatweel", "ـكتابـ", "كتاب"),
        BoundaryCase::new("b35", "stopwords", "في من على", "<empty>"),
        BoundaryCase::new("b36", "stopwords", "من في على كتاب", "كتاب"),
    ];

    let long_word = "ك".repeat(10_000);
    cases.push(BoundaryCase::new(
        "b37",
        "long_input",
        long_word.clone(),
        &long_word,
    ));
    cases.push(BoundaryCase::new(
        "b38",
        "long_input",
        "\u{064E}".repeat(10_000),
        "<empty>",
    ));
    cases.push(BoundaryCase::new(
        "b39",
        "long_input",
        "ـ".repeat(10_000),
        "<empty>",
    ));

    cases
}

const REQUIRED_CATEGORIES: &[&str] = &[
    "empty",
    "whitespace_only",
    "whitespace_separators",
    "diacritics_only",
    "diacritics_edges",
    "tatweel_only",
    "tatweel",
    "emoji",
    "symbols",
    "punctuation",
    "zwj_zwnj",
    "digits",
    "mixed_arabic_english",
    "long_input",
    "stopwords",
];

#[test]
fn boundary_table_covers_required_scenarios() {
    let cases = boundary_cases();
    assert!(
        cases.len() >= 25,
        "the S9 boundary table needs at least 25 cases, found {}",
        cases.len()
    );

    let ids: HashSet<&str> = cases.iter().map(|case| case.id).collect();
    assert_eq!(ids.len(), cases.len(), "boundary case ids must be unique");

    let categories: HashSet<&str> = cases.iter().map(|case| case.category).collect();
    for required in REQUIRED_CATEGORIES {
        assert!(
            categories.contains(required),
            "boundary table is missing required category {required:?}"
        );
    }

    // The dedicated 10k-character cases must really be 10k characters.
    for case in cases.iter().filter(|case| case.category == "long_input") {
        assert_eq!(case.input.chars().count(), 10_000, "{}", case.id);
    }
}

#[test]
fn boundary_table_cases_pass_for_arabic_search() {
    let cases = boundary_cases();
    assert!(cases.len() >= 25);

    let mut analyzer = ArabicAnalyzer::arabic_search();
    for case in &cases {
        let raw = collect_tokens(&mut ArabicTokenizer::new(), &case.input);
        assert_raw_token_invariants(&case.input, &raw);

        let tokens = collect_analyzer(&mut analyzer, &case.input);
        assert_eq!(
            format_tokens(&tokens),
            case.expected,
            "boundary case {} ({}) failed for input {:?}",
            case.id,
            case.category,
            case.input
        );
        assert_derived_token_invariants(&case.input, &tokens, &raw);
    }
}

#[test]
fn boundary_table_cases_are_safe_and_keep_valid_offsets_for_all_presets() {
    let cases = boundary_cases();
    for mut analyzer in preset_analyzers() {
        for case in &cases {
            let raw = collect_tokens(&mut ArabicTokenizer::new(), &case.input);
            let tokens = collect_analyzer(&mut analyzer, &case.input);
            assert_derived_token_invariants(&case.input, &tokens, &raw);
        }
    }
}

// ---------------------------------------------------------------------------
// Golden edge cases: all 36 rows, every stage
// ---------------------------------------------------------------------------

#[test]
fn golden_edge_cases_all_36_rows_pass_literally() {
    let (header, rows) = read_tsv("golden/edge_cases.tsv");
    assert_eq!(
        header,
        ["id", "stage", "preset", "input", "expected", "note"]
    );
    assert_eq!(rows.len(), 36, "edge_cases.tsv should have 36 rows");

    let mut tokenizer_rows = 0;
    let mut normalize_rows = 0;
    let mut analyzer_rows = 0;

    let mut normalize_analyzer = TextAnalyzer::builder(ArabicTokenizer::new())
        .filter(NormalizationFilter::default())
        .build();

    for row in &rows {
        let id = row[0].as_str();
        let stage = row[1].as_str();
        let preset = row[2].as_str();
        let input = parse_tsv_input(&row[3]);
        let expected = decode_display_expected(&row[4]);

        let raw = collect_tokens(&mut ArabicTokenizer::new(), &input);
        assert_raw_token_invariants(&input, &raw);

        match stage {
            "tokenizer" => {
                assert_eq!(
                    format_tokens(&raw),
                    expected,
                    "tokenizer edge case {id} failed for input {input:?}"
                );
                tokenizer_rows += 1;
            }
            "normalize" => {
                let tokens = collect_text_analyzer(&mut normalize_analyzer, &input);
                assert_eq!(
                    format_tokens(&tokens),
                    expected,
                    "normalize edge case {id} failed for input {input:?}"
                );
                assert_derived_token_invariants(&input, &tokens, &raw);
                normalize_rows += 1;
            }
            "analyzer" => {
                let mut analyzer = match preset {
                    "arabic_search" => ArabicAnalyzer::arabic_search(),
                    "lucene_compatible" => ArabicAnalyzer::lucene_compatible(),
                    "minimal" => ArabicAnalyzer::minimal(),
                    other => panic!("unknown preset {other:?} in edge row {id}"),
                };
                let tokens = collect_analyzer(&mut analyzer, &input);
                assert_eq!(
                    format_tokens(&tokens),
                    expected,
                    "analyzer edge case {id} (preset {preset}) failed for input {input:?}"
                );
                assert_derived_token_invariants(&input, &tokens, &raw);
                analyzer_rows += 1;
            }
            other => panic!("unknown stage {other:?} in edge row {id}"),
        }
    }

    assert_eq!(tokenizer_rows, 11, "tokenizer stage rows");
    assert_eq!(normalize_rows, 13, "normalize stage rows");
    assert_eq!(analyzer_rows, 12, "analyzer stage rows");
    assert_eq!(tokenizer_rows + normalize_rows + analyzer_rows, 36);
}

// ---------------------------------------------------------------------------
// Unicode / NFC policy
// ---------------------------------------------------------------------------

#[test]
fn nfc_policy_does_not_apply_nfkc() {
    // Compatibility forms are intentionally left alone: NFKC would expand
    // them (and sometimes split a single token into several tokens), which
    // changes the indexed text. NFC leaves all of these unchanged.
    let mut analyzer = ArabicAnalyzer::default();

    let allah_ligature = "\u{FDF2}"; // ARABIC LIGATURE ALLAH ISOLATED FORM
    assert_eq!(
        texts(&collect_analyzer(&mut analyzer, allah_ligature)),
        [allah_ligature],
        "NFKC would expand U+FDF2 to الله"
    );

    let lam_alef_ligature = "\u{FEFB}"; // ARABIC LIGATURE LAM WITH ALEF ISOLATED FORM
    assert_eq!(
        texts(&collect_analyzer(&mut analyzer, lam_alef_ligature)),
        [lam_alef_ligature],
        "NFKC would expand U+FEFB to لا"
    );

    let superscript_two = "\u{00B2}";
    assert_eq!(
        texts(&collect_analyzer(&mut analyzer, superscript_two)),
        [superscript_two],
        "NFKC would map U+00B2 to ASCII 2"
    );

    let vulgar_half = "\u{00BD}";
    assert_eq!(
        texts(&collect_analyzer(&mut analyzer, vulgar_half)),
        [vulgar_half],
        "NFKC would turn U+00BD into 1⁄2 and split it into two tokens"
    );
}

#[test]
fn normalization_is_idempotent_on_all_golden_edge_rows() {
    let (_, rows) = read_tsv("golden/edge_cases.tsv");
    let filter = NormalizationFilter::default();
    let mut analyzer = TextAnalyzer::builder(ArabicTokenizer::new())
        .filter(filter.clone())
        .build();
    let mut checked = 0;

    for row in rows.iter().filter(|row| row[1] == "normalize") {
        let id = row[0].as_str();
        let input = parse_tsv_input(&row[3]);
        let once = collect_text_analyzer(&mut analyzer, &input);
        let once_text = format_tokens(&once);

        let joined = texts(&once).join(" ");
        let twice = collect_text_analyzer(&mut analyzer, &joined);
        assert_eq!(
            format_tokens(&twice),
            once_text,
            "normalize edge case {id} is not idempotent for input {input:?}"
        );
        checked += 1;
    }
    assert_eq!(checked, 13);
}

#[test]
fn exotic_hamza_mark_sequence_is_documented_outside_nfc_idempotence() {
    // NFC runs once before stripping/mapping (S3 reference behavior). For an
    // already-composed hamza letter followed by a conflicting combining hamza
    // (for example أ + U+0655), the mapped output is ا + U+0654, which a
    // second NFC pass composes to أ and maps to ا. This pathological class is
    // therefore not idempotent and is excluded from the proptest alphabet
    // (which omits U+0653..=U+0655); every golden row remains a fixed point.
    let mut analyzer = TextAnalyzer::builder(ArabicTokenizer::new())
        .filter(NormalizationFilter::default())
        .build();
    let input = "أ\u{0655}";
    let once = collect_text_analyzer(&mut analyzer, input);
    assert_eq!(texts(&once), ["ا\u{0654}"], "first normalization pass");

    let second = collect_text_analyzer(&mut analyzer, &texts(&once).join(" "));
    assert_eq!(texts(&second), ["ا"], "second normalization pass");
    assert_ne!(texts(&once), texts(&second));
}

#[test]
fn kept_harakat_after_tatweel_removal_are_documented_outside_idempotence() {
    // NFC runs once before filtering. With diacritics kept and tatweel
    // stripped, a tatweel separating two harakat in non-canonical combining
    // order blocks NFC reordering on the first pass; removing the tatweel
    // afterwards exposes the marks to canonical reordering on a second pass.
    // This option combination is therefore excluded from the idempotence
    // proptest; every golden row and the default filter remain fixed points.
    let filter = NormalizationFilter::default().strip_diacritics(false);
    let input = "\u{064F}\u{0640}\u{064B}";
    let once = normalize_filtered(input, filter.clone());
    assert_eq!(once, ["\u{064F}\u{064B}"], "first normalization pass");

    let second = normalize_filtered(&once.join(" "), filter);
    assert_eq!(second, ["\u{064B}\u{064F}"], "second normalization pass");
    assert_ne!(second, once);
}

// ---------------------------------------------------------------------------
// Proptest properties (1024 generated cases each)
// ---------------------------------------------------------------------------

fn arbitrary_unicode_text() -> impl Strategy<Value = String> {
    prop::collection::vec(any::<char>(), 0..=64)
        .prop_map(|chars| chars.into_iter().collect::<String>())
}

/// Alphabet for the normalization idempotence property. It covers Arabic
/// letters (including every mapped form), Latin letters and digits, Arabic
/// harakat, tatweel, punctuation, and zero-width characters. It deliberately
/// omits the combining marks U+0653..=U+0655, whose interaction with already
/// composed hamza letters is the documented non-idempotent edge case tested by
/// `exotic_hamza_mark_sequence_is_documented_outside_nfc_idempotence`.
const IDEMPOTENCE_ALPHABET: &[char] = &[
    ' ', '\t', '\n', '\r', '_', '-', '.', ',', '،', '؛', '؟', '!', '?', '»', '«', '\u{066A}',
    '\u{200C}', '\u{200D}', '😀', 'ا', 'أ', 'إ', 'آ', 'ٱ', 'ب', 'ت', 'ث', 'ج', 'ح', 'خ', 'د', 'ذ',
    'ر', 'ز', 'س', 'ش', 'ص', 'ض', 'ط', 'ظ', 'ع', 'غ', 'ف', 'ق', 'ك', 'ل', 'م', 'ن', 'ه', 'و', 'ي',
    'ة', 'ى', 'ء', 'ؤ', 'ئ', '\u{0640}', '\u{064B}', '\u{064C}', '\u{064D}', '\u{064E}',
    '\u{064F}', '\u{0650}', '\u{0651}', '\u{0652}', '\u{0670}', '٠', '١', '٢', '٣', '٤', '٥', '٦',
    '٧', '٨', '٩', '۰', '۱', '۲', '۳', '۴', '۵', '۶', '۷', '۸', '۹', '0', '1', '5', '9', 'a', 'b',
    'z', 'A', 'Z', 'É',
];

fn arabic_text() -> impl Strategy<Value = String> {
    prop::collection::vec(prop::sample::select(IDEMPOTENCE_ALPHABET), 0..=48)
        .prop_map(|chars| chars.into_iter().collect::<String>())
}

fn normalize_filtered(input: &str, filter: NormalizationFilter) -> Vec<String> {
    let mut analyzer = TextAnalyzer::builder(ArabicTokenizer::new())
        .filter(filter)
        .build();
    let mut stream = analyzer.token_stream(input);
    let mut tokens = Vec::new();
    while let Some(token) = stream.next() {
        tokens.push(token.text.clone());
    }
    tokens
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: PROPTEST_CASES,
        failure_persistence: None,
        ..ProptestConfig::default()
    })]

    #[test]
    fn arbitrary_unicode_never_panics_and_offsets_stay_valid(input in arbitrary_unicode_text()) {
        // Raw tokenizer.
        let raw = collect_tokens(&mut ArabicTokenizer::new(), &input);
        assert_raw_token_invariants(&input, &raw);

        // Normalization stage on its own.
        let mut normalize_analyzer = TextAnalyzer::builder(ArabicTokenizer::new())
            .filter(NormalizationFilter::default())
            .build();
        let normalized = collect_text_analyzer(&mut normalize_analyzer, &input);
        assert_derived_token_invariants(&input, &normalized, &raw);

        // Every preset (normalization, stop words, and light stemming).
        for mut analyzer in preset_analyzers() {
            let tokens = collect_analyzer(&mut analyzer, &input);
            assert_derived_token_invariants(&input, &tokens, &raw);
            if analyzer.config() == &ArabicAnalyzerConfig::minimal() {
                let raw_texts: Vec<&str> = raw.iter().map(|token| token.text.as_str()).collect();
                let actual_texts: Vec<&str> = tokens.iter().map(|token| token.text.as_str()).collect();
                prop_assert_eq!(actual_texts, raw_texts);
            }
        }

        // Optional Snowball stemmer when the feature is compiled in.
        #[cfg(feature = "snowball")]
        {
            let mut analyzer = ArabicAnalyzer::builder()
                .with_stemmer(tantivy_arabic_analyzer::StemmerKind::Snowball)
                .build();
            let tokens = collect_analyzer(&mut analyzer, &input);
            assert_derived_token_invariants(&input, &tokens, &raw);
        }
    }

    #[test]
    fn normalization_is_idempotent_on_generated_arabic_text(input in arabic_text()) {
        let reference = NormalizationFilter::default()
            .normalize_ta_marbuta(true)
            .normalize_alef_maksura(true);
        // `strip_diacritics(false)` while `strip_tatweel(true)` is excluded:
        // removing a tatweel between out-of-order harakat exposes them to
        // canonical reordering on a second NFC pass (see
        // `kept_harakat_after_tatweel_removal_are_documented_outside_idempotence`).
        let filters = [
            NormalizationFilter::default(),
            reference.clone(),
            reference.clone().strip_tatweel(false),
            reference.clone().normalize_alef(false),
            reference.clone().normalize_ta_marbuta(false),
            reference.clone().normalize_alef_maksura(false),
            reference.clone().lowercase_latin(false),
            reference.clone().normalize_digits(false),
            reference
                .clone()
                .strip_diacritics(false)
                .strip_tatweel(false)
                .normalize_alef(false)
                .normalize_ta_marbuta(false)
                .normalize_alef_maksura(false)
                .lowercase_latin(false)
                .normalize_digits(false),
        ];

        for filter in filters {
            let once = normalize_filtered(&input, filter.clone());
            let twice = normalize_filtered(&once.join(" "), filter.clone());
            prop_assert_eq!(
                &twice,
                &once,
                "normalization must be idempotent for input {:?} with {:?}",
                input,
                filter
            );
        }
    }
}

// ---------------------------------------------------------------------------
// Data package helpers
// ---------------------------------------------------------------------------

fn read_tsv(relative: &str) -> (Vec<String>, Vec<Vec<String>>) {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("data")
        .join(relative);
    let contents = fs::read_to_string(&path)
        .unwrap_or_else(|err| panic!("failed to read {}: {err}", path.display()));
    let mut lines = contents.lines().filter(|line| !line.is_empty());
    let header: Vec<String> = lines
        .next()
        .unwrap_or_else(|| panic!("{relative} has no header"))
        .split('\t')
        .map(str::to_owned)
        .collect();
    let mut rows = Vec::new();
    for line in lines {
        let fields: Vec<String> = line.split('\t').map(str::to_owned).collect();
        assert_eq!(
            fields.len(),
            header.len(),
            "column count mismatch in {relative}: {line:?}"
        );
        rows.push(fields);
    }
    (header, rows)
}

fn unescape_tsv(input: &str) -> String {
    if input == "<empty>" {
        return String::new();
    }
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

/// Decodes an expected cell for display comparison: `<empty>` stays the
/// `<empty>` marker used by `format_tokens`, other values are unescaped.
fn decode_display_expected(raw: &str) -> String {
    if raw == "<empty>" {
        "<empty>".to_owned()
    } else {
        unescape_tsv(raw)
    }
}
