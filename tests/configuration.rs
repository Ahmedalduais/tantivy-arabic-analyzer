use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;

use tantivy_arabic_analyzer::{
    ArabicAnalyzer, ArabicAnalyzerBuilder, ArabicAnalyzerConfig, StemmerKind, StopWordFilter,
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

fn assert_tokens(analyzer: &mut ArabicAnalyzer, input: &str, expected: &[&str]) {
    let tokens = collect(analyzer, input);
    let actual: Vec<&str> = tokens.iter().map(String::as_str).collect();
    assert_eq!(
        actual.as_slice(),
        expected,
        "unexpected tokens for {input:?}"
    );
}

/// Reference normalization (all seven options enabled) with stop words and
/// stemming switched off so each option's effect is isolated.
fn normalization_only_config() -> ArabicAnalyzerConfig {
    ArabicAnalyzerConfig {
        stopwords: StopWordFilter::empty().with_enabled(false),
        stemmer: None,
        ..ArabicAnalyzerConfig::default()
    }
}

fn stage_combo_config(normalize: bool, stopwords: bool, stemmer: bool) -> ArabicAnalyzerConfig {
    ArabicAnalyzerConfig {
        normalize,
        stopwords: if stopwords {
            StopWordFilter::default()
        } else {
            StopWordFilter::empty().with_enabled(false)
        },
        stemmer: if stemmer {
            Some(StemmerKind::Light)
        } else {
            None
        },
        ..ArabicAnalyzerConfig::default()
    }
}

// ---------------------------------------------------------------------------
// S10 acceptance gate: 8-combination stage matrix
// ---------------------------------------------------------------------------

const REFERENCE_INPUT: &str = "والكتابُ في المكتبةِ";

fn assert_stage_combo(normalize: bool, stopwords: bool, stemmer: bool, expected: &[&str]) {
    let mut analyzer = ArabicAnalyzer::new(stage_combo_config(normalize, stopwords, stemmer));
    let config = analyzer.config();
    assert_eq!(config.normalize, normalize);
    assert_eq!(config.stopwords.is_enabled(), stopwords);
    assert_eq!(config.stemmer.is_some(), stemmer);
    assert_tokens(&mut analyzer, REFERENCE_INPUT, expected);
}

// The eight combinations of (normalize, stop words, stemmer) on the reference
// sentence, one test per cell of the S10 matrix.

#[test]
fn stage_matrix_raw_tokenization_only() {
    assert_stage_combo(false, false, false, &["والكتابُ", "في", "المكتبةِ"]);
}

#[test]
fn stage_matrix_stemming_only() {
    assert_stage_combo(false, false, true, &["كتابُ", "في", "مكتبةِ"]);
}

#[test]
fn stage_matrix_stopwords_only() {
    assert_stage_combo(false, true, false, &["والكتابُ", "المكتبةِ"]);
}

#[test]
fn stage_matrix_stopwords_and_stemming_only() {
    assert_stage_combo(false, true, true, &["كتابُ", "مكتبةِ"]);
}

#[test]
fn stage_matrix_normalization_only() {
    assert_stage_combo(true, false, false, &["والكتاب", "في", "المكتبه"]);
}

#[test]
fn stage_matrix_normalization_and_stemming() {
    assert_stage_combo(true, false, true, &["كتاب", "في", "مكتب"]);
}

#[test]
fn stage_matrix_normalization_and_stopwords() {
    assert_stage_combo(true, true, false, &["والكتاب", "المكتبه"]);
}

#[test]
fn stage_matrix_all_stages() {
    assert_stage_combo(true, true, true, &["كتاب", "مكتب"]);
}

#[test]
fn default_config_matches_arabic_search() {
    let arabic_search = ArabicAnalyzerConfig::arabic_search();
    assert_eq!(ArabicAnalyzerConfig::default(), arabic_search);
    assert_eq!(ArabicAnalyzer::default().config(), &arabic_search);
    assert_eq!(ArabicAnalyzer::arabic_search().config(), &arabic_search);
    assert_eq!(
        ArabicAnalyzer::new(ArabicAnalyzerConfig::default()).config(),
        &arabic_search
    );
    assert_eq!(ArabicAnalyzer::builder().build().config(), &arabic_search);
}

#[test]
fn config_converts_into_analyzer_and_builder() {
    let config = ArabicAnalyzerConfig {
        strip_diacritics: false,
        normalize_alef: false,
        normalize_ta_marbuta: false,
        lowercase_latin: false,
        stopwords: StopWordFilter::empty().with_enabled(false),
        stemmer: None,
        ..ArabicAnalyzerConfig::default()
    };

    let analyzer = ArabicAnalyzer::from(config.clone());
    assert_eq!(analyzer.config(), &config);

    let builder: ArabicAnalyzerBuilder = config.clone().into();
    let mut built = builder.build();
    assert_eq!(built.config(), &config);
    assert_tokens(&mut built, "كِتَاب Hello أَحْمَد", &["كِتَاب", "Hello", "أَحْمَد"]);
}

// ---------------------------------------------------------------------------
// S10 acceptance gate: each of the seven options disabled individually
// ---------------------------------------------------------------------------

type DisableOption = fn(&mut ArabicAnalyzerConfig);
type OptionCase = (
    &'static str,
    DisableOption,
    &'static str,
    &'static [&'static str],
    &'static [&'static str],
);

#[test]
fn each_option_flag_changes_the_expected_word() {
    let cases: [OptionCase; 7] = [
        (
            "strip_diacritics",
            |config| config.strip_diacritics = false,
            "كِتَاب",
            &["كتاب"],
            &["كِتَاب"],
        ),
        (
            "strip_tatweel",
            |config| config.strip_tatweel = false,
            "كـــتاب",
            &["كتاب"],
            &["كـــتاب"],
        ),
        (
            "normalize_alef",
            |config| config.normalize_alef = false,
            "أحمد",
            &["احمد"],
            &["أحمد"],
        ),
        (
            "normalize_ta_marbuta",
            |config| config.normalize_ta_marbuta = false,
            "مكتبة",
            &["مكتبه"],
            &["مكتبة"],
        ),
        (
            "normalize_alef_maksura",
            |config| config.normalize_alef_maksura = false,
            "مصطفى",
            &["مصطفي"],
            &["مصطفى"],
        ),
        (
            "lowercase_latin",
            |config| config.lowercase_latin = false,
            "Hello",
            &["hello"],
            &["Hello"],
        ),
        (
            "normalize_digits",
            |config| config.normalize_digits = false,
            "١٢٣ ۱۲۳",
            &["123", "123"],
            &["١٢٣", "۱۲۳"],
        ),
    ];

    for (option, disable, input, enabled, disabled) in cases {
        let mut analyzer = ArabicAnalyzer::new(normalization_only_config());
        let enabled_tokens = collect(&mut analyzer, input);
        let enabled_actual: Vec<&str> = enabled_tokens.iter().map(String::as_str).collect();
        assert_eq!(
            enabled_actual.as_slice(),
            enabled,
            "option {option} enabled on {input:?}"
        );

        let mut config = normalization_only_config();
        disable(&mut config);
        let mut analyzer = ArabicAnalyzer::new(config);
        let disabled_tokens = collect(&mut analyzer, input);
        let disabled_actual: Vec<&str> = disabled_tokens.iter().map(String::as_str).collect();
        assert_eq!(
            disabled_actual.as_slice(),
            disabled,
            "option {option} disabled on {input:?}"
        );
    }

    // The stage switch normalize=false skips NFC and all seven options.
    let mut analyzer = ArabicAnalyzer::new(normalization_only_config());
    assert_tokens(&mut analyzer, "أحمد", &["احمد"]);
    let mut config = normalization_only_config();
    config.normalize = false;
    let mut analyzer = ArabicAnalyzer::new(config);
    assert_tokens(&mut analyzer, "أحمد", &["أحمد"]);
}

fn disabled_options(options: &str) -> Vec<&str> {
    options
        .split(';')
        .filter_map(|part| {
            let part = part.trim();
            if part.is_empty() || part == "default" {
                return None;
            }
            let (key, value) = part
                .split_once('=')
                .unwrap_or_else(|| panic!("invalid golden option {part:?}"));
            match value {
                "false" => Some(key),
                "true" => None,
                other => panic!("invalid golden option value {other:?} in {part:?}"),
            }
        })
        .collect()
}

#[test]
fn each_normalization_option_disabled_alone_matches_golden_rows() {
    let rows = read_tsv("golden/normalization.tsv");
    let options: [(&str, DisableOption, usize); 7] = [
        ("strip_diacritics", |c| c.strip_diacritics = false, 2),
        ("strip_tatweel", |c| c.strip_tatweel = false, 1),
        ("normalize_alef", |c| c.normalize_alef = false, 2),
        (
            "normalize_ta_marbuta",
            |c| c.normalize_ta_marbuta = false,
            1,
        ),
        (
            "normalize_alef_maksura",
            |c| c.normalize_alef_maksura = false,
            1,
        ),
        ("lowercase_latin", |c| c.lowercase_latin = false, 1),
        ("normalize_digits", |c| c.normalize_digits = false, 2),
    ];

    for (option, disable, expected_rows) in options {
        let mut tested = 0;
        for row in &rows {
            let raw_options = row.get("options").map_or("default", String::as_str);
            let disabled = disabled_options(raw_options);
            if disabled.len() != 1 || disabled[0] != option {
                continue;
            }
            let id = field(row, "id");
            let input = parse_tsv_input(field(row, "input"));
            let expected = decode_expected(field(row, "expected"));

            let mut config = normalization_only_config();
            disable(&mut config);
            let mut analyzer = ArabicAnalyzer::new(config);
            let actual = collect(&mut analyzer, &input).join(" ");
            assert_eq!(
                actual, expected,
                "option {option} disabled alone on row {id} ({input:?})"
            );
            tested += 1;
        }
        assert_eq!(
            tested, expected_rows,
            "golden row coverage for option {option}"
        );
    }
}

#[test]
fn golden_normalization_rows_pass_through_analyzer_config() {
    let rows = read_tsv("golden/normalization.tsv");
    assert_eq!(rows.len(), 43, "normalization.tsv should have 43 rows");

    for row in &rows {
        let id = field(row, "id");
        let input = parse_tsv_input(field(row, "input"));
        let expected = decode_expected(field(row, "expected"));
        let options = row.get("options").map_or("default", String::as_str);

        let mut analyzer = ArabicAnalyzer::new(config_from_golden_options(options));
        let actual = collect(&mut analyzer, &input).join(" ");
        assert_eq!(
            actual, expected,
            "golden normalization row {id} with options {options:?} and input {input:?}"
        );
    }
}

fn config_from_golden_options(options: &str) -> ArabicAnalyzerConfig {
    let mut config = normalization_only_config();
    for part in options.split(';') {
        let part = part.trim();
        if part.is_empty() || part == "default" {
            continue;
        }
        let (key, value) = part
            .split_once('=')
            .unwrap_or_else(|| panic!("invalid golden option {part:?}"));
        let enabled = match value {
            "true" => true,
            "false" => false,
            other => panic!("invalid golden option value {other:?} in {part:?}"),
        };
        match key {
            "strip_diacritics" => config.strip_diacritics = enabled,
            "strip_tatweel" => config.strip_tatweel = enabled,
            "normalize_alef" => config.normalize_alef = enabled,
            "normalize_ta_marbuta" => config.normalize_ta_marbuta = enabled,
            "normalize_alef_maksura" => config.normalize_alef_maksura = enabled,
            "lowercase_latin" => config.lowercase_latin = enabled,
            "normalize_digits" => config.normalize_digits = enabled,
            other => panic!("unknown golden normalization option {other:?}"),
        }
    }
    config
}

// ---------------------------------------------------------------------------
// Data package helpers
// ---------------------------------------------------------------------------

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
