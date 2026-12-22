use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;

use tantivy::tokenizer::{TextAnalyzer, Token};
use tantivy_arabic_analyzer::{
    ArabicTokenizer, LIGHT_PREFIXES, LIGHT_SUFFIXES, NormalizationFilter, StemmerFilter,
    StopWordFilter, light_stem,
};
use tantivy_tokenizer_api::{TokenStream, Tokenizer};

fn reference_normalization() -> NormalizationFilter {
    NormalizationFilter::default()
        .normalize_ta_marbuta(true)
        .normalize_alef_maksura(true)
}

fn texts(tokens: &[Token]) -> Vec<&str> {
    tokens.iter().map(|token| token.text.as_str()).collect()
}

/// Tokenizer + normalization + light stemmer (no stop-word filter).
fn run_stem(input: &str, normalization: NormalizationFilter) -> Vec<Token> {
    let mut analyzer = TextAnalyzer::builder(ArabicTokenizer::new())
        .filter(normalization)
        .filter(StemmerFilter::default())
        .build();
    let mut stream = analyzer.token_stream(input);
    let mut tokens = Vec::new();
    while let Some(token) = stream.next() {
        tokens.push(token.clone());
    }
    tokens
}

fn stemmed(input: &str, normalization: NormalizationFilter) -> Vec<String> {
    run_stem(input, normalization)
        .into_iter()
        .map(|token| token.text)
        .collect()
}

fn assert_stemmed(input: &str, normalization: NormalizationFilter, expected: &[&str]) {
    let actual = stemmed(input, normalization);
    let expected: Vec<String> = expected.iter().map(|word| (*word).to_owned()).collect();
    assert_eq!(actual, expected, "unexpected stemming for {input:?}");
}

/// Tokenizer + reference normalization + stop words + light stemmer.
///
/// This composes the chain manually to validate the stemmer against the data
/// package before S7 introduces the `ArabicAnalyzer` presets. The data package
/// golden vectors use every normalization option enabled
/// (`data/tools/build_data.py::DEFAULT_OPTS`), hence the reference filter.
fn run_full(input: &str, stopwords: StopWordFilter) -> Vec<Token> {
    let mut analyzer = TextAnalyzer::builder(ArabicTokenizer::new())
        .filter(reference_normalization())
        .filter(stopwords)
        .filter(StemmerFilter::default())
        .build();
    let mut stream = analyzer.token_stream(input);
    let mut tokens = Vec::new();
    while let Some(token) = stream.next() {
        tokens.push(token.clone());
    }
    tokens
}

/// Tokenizer only (the `minimal` preset).
fn run_minimal(input: &str) -> Vec<Token> {
    let mut tokenizer = ArabicTokenizer::new();
    let mut stream = tokenizer.token_stream(input);
    let mut tokens = Vec::new();
    while let Some(token) = stream.next() {
        tokens.push(token.clone());
    }
    tokens
}

// ---------------------------------------------------------------------------
// S5 acceptance gate
// ---------------------------------------------------------------------------

#[test]
fn stems_definite_article_and_preposition_prefixes() {
    let reference = reference_normalization();
    assert_stemmed("الكتاب", reference.clone(), &["كتاب"]);
    assert_stemmed("والكتاب", reference.clone(), &["كتاب"]);
    assert_stemmed("بالكتاب", reference, &["كتاب"]);

    // The same three forms directly on already-normalized text.
    assert_eq!(light_stem("الكتاب"), "كتاب");
    assert_eq!(light_stem("والكتاب"), "كتاب");
    assert_eq!(light_stem("بالكتاب"), "كتاب");
}

#[test]
fn stems_lucene_suffix_examples() {
    let reference = reference_normalization();
    assert_stemmed("المكتبه", reference.clone(), &["مكتب"]);
    assert_stemmed("مكتبه", reference, &["مكتب"]);
    assert_eq!(light_stem("المكتبه"), "مكتب");
    assert_eq!(light_stem("مكتبه"), "مكتب");

    // Under the crate default normalization ة is kept, and the ة suffix in
    // the Lucene table still reduces both forms to the same stem.
    let default = NormalizationFilter::default();
    assert_stemmed("المكتبة", default.clone(), &["مكتب"]);
    assert_stemmed("مكتبة", default, &["مكتب"]);
}

#[test]
fn stems_plural_and_feminine_suffixes() {
    let reference = reference_normalization();
    assert_stemmed("المكتبات", reference.clone(), &["مكتب"]);
    assert_stemmed("المدرسون", reference.clone(), &["مدرس"]);
    assert_stemmed("المعلمات", reference, &["معلم"]);
}

#[test]
fn stems_alef_maksura_after_reference_normalization() {
    let reference = reference_normalization();
    assert_eq!(stemmed("مصطفى", reference.clone()), ["مصطف"]);
    assert_eq!(stemmed("الموسيقى", reference.clone()), ["موسيق"]);
    assert_eq!(stemmed("مُصْطَفَى", reference), ["مصطف"]);

    // The crate default keeps ى, so the ي suffix does not match and the stem
    // keeps the final ى (الموسيقى still loses its ال prefix). The data
    // package reference maps ى → ي first, so both end as موسيق.
    let default = NormalizationFilter::default();
    assert_eq!(stemmed("مصطفى", default.clone()), ["مصطفى"]);
    assert_eq!(stemmed("الموسيقى", default), ["موسيقى"]);
}

#[test]
fn single_prefix_pass_is_not_idempotent() {
    let reference = reference_normalization();
    assert_eq!(stemmed("وبالكتاب", reference.clone()), ["بالكتاب"]);
    assert_eq!(stemmed("بالكتاب", reference.clone()), ["كتاب"]);
    assert_eq!(stemmed("وبالكتاب", reference), ["بالكتاب"]);

    // One pass removes only the single-letter و; a second pass removes بال.
    let once = light_stem("وبالكتاب");
    let twice = light_stem(once);
    assert_eq!(once, "بالكتاب");
    assert_eq!(twice, "كتاب");
    assert_ne!(once, twice);
    // Once the word is down to كتاب, further passes leave it alone.
    assert_eq!(light_stem(twice), "كتاب");
}

#[test]
fn allows_two_letter_stem_after_suffix() {
    let reference = reference_normalization();
    assert_eq!(stemmed("اللغة", reference), ["لغ"]);
    assert_eq!(light_stem("اللغه"), "لغ");
    assert_eq!(light_stem("اللغه").chars().count(), 2);
}

#[test]
fn short_words_and_non_arabic_tokens_are_unchanged() {
    let reference = reference_normalization();
    assert_eq!(stemmed("كتب أب في", reference), ["كتب", "اب", "في"]);
    // Normalization unifies أ → ا by default, and the stemmer leaves the
    // result untouched; applied directly, أب is untouched as well.
    let default = NormalizationFilter::default();
    assert_eq!(stemmed("كتب أب في", default), ["كتب", "اب", "في"]);
    assert_eq!(light_stem("أب"), "أب");

    // One- and two-character words are never cut.
    for word in ["ا", "ب", "في", "ما", "يد"] {
        assert_eq!(light_stem(word), word);
    }
    let default = NormalizationFilter::default();
    assert_eq!(
        stemmed("ا ب في ما يد", default.clone()),
        ["ا", "ب", "في", "ما", "يد"]
    );

    // Latin words and digits are unchanged by the stemmer itself.
    for token in ["English", "hello", "1234", "0", "abc"] {
        assert_eq!(light_stem(token), token);
    }
    // Normalization may lowercase Latin (crate default); stemming does not.
    assert_eq!(
        stemmed("English hello 1234", default),
        ["english", "hello", "1234"]
    );
    let no_lowercase = reference_normalization().lowercase_latin(false);
    assert_eq!(
        stemmed("English hello 1234", no_lowercase),
        ["English", "hello", "1234"]
    );
}

#[test]
fn prefix_and_suffix_tables_follow_lucene_length_rules() {
    let reference = reference_normalization();

    // All seven Lucene prefixes, one pass only.
    assert_eq!(light_stem("الحسن"), "حسن");
    assert_eq!(light_stem("والحسن"), "حسن");
    assert_eq!(light_stem("بالحسن"), "حسن");
    assert_eq!(light_stem("كالحسن"), "حسن");
    assert_eq!(light_stem("فالحسن"), "حسن");
    assert_eq!(light_stem("للاخر"), "اخر");
    assert_eq!(light_stem("وحسن"), "حسن");
    assert_stemmed("وساهدون", reference, &["ساهد"]);

    // و needs 4 characters; ال needs 4 characters.
    assert_eq!(light_stem("وكتب"), "كتب");
    assert_eq!(light_stem("وكت"), "وكت");
    assert_eq!(light_stem("الو"), "الو");

    // Bare ب/ك/ف are not prefixes in Lucene.
    for word in ["بكتاب", "ككتاب", "فكتاب"] {
        assert_eq!(
            light_stem(word),
            word,
            "bare letter must not be a prefix: {word}"
        );
    }

    // Every suffix is removed at its minimum allowed stem length (suffix + 2),
    // leaving a two-character stem.
    for suffix in LIGHT_SUFFIXES {
        let mut word = String::from("بت");
        word.push_str(suffix);
        assert_eq!(light_stem(&word), "بت", "suffix {suffix} in {word}");
    }

    // A suffix needs two surviving characters after the cut.
    assert_eq!(light_stem("به"), "به");
    assert_eq!(light_stem("بها"), "بها");
    assert_eq!(light_stem("بته"), "بت");
    assert_eq!(light_stem("بتها"), "بت");

    // Two suffixes are removed in the same single scan (ات then ه).
    assert_eq!(light_stem("ساهدهات"), "ساهد");
    assert_eq!(LIGHT_PREFIXES.len(), 7);
}

#[test]
fn preserves_offsets_positions_and_position_lengths() {
    let reference = reference_normalization();
    let input = "وَالْكِتَابُ فِي الْمَكْتَبَةِ";
    let tokens = run_stem(input, reference);
    assert_eq!(texts(&tokens), ["كتاب", "في", "مكتب"]);
    let originals = ["وَالْكِتَابُ", "فِي", "الْمَكْتَبَةِ"];
    for (index, token) in tokens.iter().enumerate() {
        assert_eq!(token.position, index);
        assert_eq!(token.position_length, 1);
        assert_eq!(&input[token.offset_from..token.offset_to], originals[index]);
    }
    assert_eq!(tokens[0].offset_from, 0);
    assert_eq!(tokens[0].offset_to, originals[0].len());
    assert_eq!(tokens[2].offset_to, input.len());

    // With a stop-word filter in the chain, the survivors keep their original
    // positions and offsets: the dropped في still leaves a gap at position 1.
    let tokens = run_full(input, StopWordFilter::default());
    assert_eq!(texts(&tokens), ["كتاب", "مكتب"]);
    assert_eq!(tokens[0].position, 0);
    assert_eq!(tokens[1].position, 2);
    assert_eq!(tokens[0].position_length, 1);
    assert_eq!(tokens[1].position_length, 1);
    assert_eq!(
        &input[tokens[0].offset_from..tokens[0].offset_to],
        originals[0]
    );
    assert_eq!(
        &input[tokens[1].offset_from..tokens[1].offset_to],
        originals[2]
    );
}

#[test]
fn filter_can_be_reused_across_streams_without_leaking_state() {
    let mut analyzer = TextAnalyzer::builder(ArabicTokenizer::new())
        .filter(reference_normalization())
        .filter(StemmerFilter::default())
        .build();
    let samples = [
        ("الكتاب", "كتاب"),
        ("المكتبات", "مكتب"),
        ("مكتب", "مكتب"),
        ("وبالكتاب", "بالكتاب"),
        ("جديدة", "جديد"),
    ];
    for _ in 0..3 {
        for (input, expected) in samples {
            let mut stream = analyzer.token_stream(input);
            assert!(stream.advance());
            assert_eq!(stream.token().text, expected, "input {input}");
            assert!(!stream.advance());
        }
    }
}

// ---------------------------------------------------------------------------
// Data package golden vectors
// ---------------------------------------------------------------------------

fn data_file(relative: &str) -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("data")
        .join(relative);
    fs::read_to_string(&path).unwrap_or_else(|err| {
        let path = path.display();
        panic!("failed to read {path}: {err}")
    })
}

fn read_tsv(relative: &str) -> (Vec<String>, Vec<Vec<String>>) {
    let contents = data_file(relative);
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

/// Applies a data-package `options` column on top of the reference filter
/// (all seven normalization options enabled, as in `build_data.py`).
fn apply_options(mut filter: NormalizationFilter, options: &str) -> NormalizationFilter {
    for part in options.split(';') {
        let part = part.trim();
        if part.is_empty() || part == "default" {
            continue;
        }
        let (key, value) = part
            .split_once('=')
            .unwrap_or_else(|| panic!("bad option {part:?}"));
        let enabled = match value {
            "true" => true,
            "false" => false,
            other => panic!("bad option value {other:?} in {part:?}"),
        };
        filter = match key {
            "strip_diacritics" => filter.strip_diacritics(enabled),
            "strip_tatweel" => filter.strip_tatweel(enabled),
            "normalize_alef" => filter.normalize_alef(enabled),
            "normalize_ta_marbuta" => filter.normalize_ta_marbuta(enabled),
            "normalize_alef_maksura" => filter.normalize_alef_maksura(enabled),
            "lowercase_latin" => filter.lowercase_latin(enabled),
            "normalize_digits" => filter.normalize_digits(enabled),
            other => panic!("unknown normalization option {other:?}"),
        };
    }
    filter
}

#[test]
fn golden_stemming_rows_match_the_data_package() {
    let (header, rows) = read_tsv("golden/stemming.tsv");
    assert_eq!(
        header,
        ["id", "input", "expected", "options", "source", "note"]
    );
    assert_eq!(rows.len(), 49);

    let mut lucene_rows = 0;
    let mut project_rows = 0;
    let mut non_idempotent = Vec::new();

    for row in &rows {
        let id = row[0].as_str();
        let input = unescape_tsv(&row[1]);
        let expected = unescape_tsv(&row[2]);
        let filter = apply_options(reference_normalization(), &row[3]);
        let source = row[4].as_str();
        if source.starts_with("lucene:") {
            lucene_rows += 1;
        } else if source == "project" {
            project_rows += 1;
        } else {
            panic!("unknown stemming source {source:?} in row {id}");
        }

        // The data package chain is tokenize -> reference normalization
        // (all options on) -> light stemmer. Our stemmer is a literal
        // translation of Lucene's ArabicStemmer, so there is no algorithmic
        // divergence; the only documented differences come from crate
        // normalization defaults (ة and ى kept), covered by dedicated tests.
        let actual = stemmed(&input, filter);
        assert_eq!(
            actual.as_slice(),
            std::slice::from_ref(&expected),
            "golden stemming row {id} ({input:?})"
        );
        assert!(
            expected.chars().count() >= 2,
            "stem must keep at least two characters: row {id} ({expected:?})"
        );

        let again = light_stem(&expected).to_owned();
        if again != expected {
            non_idempotent.push(format!("{input} -> {expected} -> {again}"));
        }
    }

    assert_eq!(lucene_rows, 21);
    assert_eq!(project_rows, 28);
    assert!(
        non_idempotent
            .iter()
            .any(|entry| entry == "وبالكتاب -> بالكتاب -> كتاب"),
        "expected documented non-idempotence example, got {non_idempotent:?}"
    );
}

#[test]
fn golden_analyzer_rows_match_the_data_package() {
    let (header, rows) = read_tsv("golden/analyzer.tsv");
    assert_eq!(
        header,
        ["id", "preset", "input", "expected_tokens", "source", "note"]
    );
    assert_eq!(rows.len(), 44);

    let lucene_words: Vec<String> = data_file("stopwords/lucene-ar-normalized.txt")
        .lines()
        .filter(|line| !line.is_empty())
        .map(str::to_owned)
        .collect();
    assert_eq!(lucene_words.len(), 88);

    let mut counts: HashMap<&str, usize> = HashMap::new();
    for row in &rows {
        let id = row[0].as_str();
        let preset = row[1].as_str();
        let input = unescape_tsv(&row[2]);
        let expected = row[3].as_str();
        *counts.entry(preset).or_default() += 1;

        let actual_tokens: Vec<String> = match preset {
            "minimal" => run_minimal(&input)
                .into_iter()
                .map(|token| token.text)
                .collect(),
            "arabic_search" => run_full(&input, StopWordFilter::default())
                .into_iter()
                .map(|token| token.text)
                .collect(),
            "lucene_compatible" => run_full(
                &input,
                StopWordFilter::default().with_stopwords(lucene_words.iter()),
            )
            .into_iter()
            .map(|token| token.text)
            .collect(),
            other => panic!("unknown preset {other:?} in row {id}"),
        };
        let actual = if actual_tokens.is_empty() {
            "<empty>".to_owned()
        } else {
            actual_tokens.join("|")
        };
        assert_eq!(
            actual, expected,
            "golden analyzer row {id} (preset {preset}, input {input:?})"
        );
    }

    assert_eq!(counts.get("arabic_search"), Some(&22));
    assert_eq!(counts.get("lucene_compatible"), Some(&16));
    assert_eq!(counts.get("minimal"), Some(&6));
}
