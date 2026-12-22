use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;

use tantivy::Index;
use tantivy::schema::{Schema, TextFieldIndexing, TextOptions};
use tantivy::tokenizer::TextAnalyzer;
use tantivy_arabic_analyzer::{
    ArabicAnalyzer, ArabicAnalyzerBuilder, ArabicAnalyzerConfig, StemmerKind,
};
use tantivy_tokenizer_api::{Token, TokenStream};

fn collect(analyzer: &mut ArabicAnalyzer, input: &str) -> Vec<Token> {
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

fn assert_analyzer_texts(analyzer: &mut ArabicAnalyzer, input: &str, expected: &[&str]) {
    let tokens = collect(analyzer, input);
    assert_eq!(
        texts(&tokens).as_slice(),
        expected,
        "unexpected analyzer output for {input:?}"
    );
}

// ---------------------------------------------------------------------------
// S7 acceptance gate
// ---------------------------------------------------------------------------

#[test]
fn full_chain_on_reference_sentence() {
    let input = "والكتابُ في المكتبةِ";
    let mut analyzer = ArabicAnalyzer::default();
    let tokens = collect(&mut analyzer, input);

    assert_eq!(texts(&tokens), ["كتاب", "مكتب"]);

    // The stop word في is still at position 1, so the survivor gets position 2.
    assert_eq!(tokens[0].position, 0);
    assert_eq!(tokens[1].position, 2);
    assert_eq!(tokens[0].position_length, 1);
    assert_eq!(tokens[1].position_length, 1);

    // Offsets always point into the original text.
    assert_eq!(
        &input[tokens[0].offset_from..tokens[0].offset_to],
        "والكتابُ"
    );
    assert_eq!(
        &input[tokens[1].offset_from..tokens[1].offset_to],
        "المكتبةِ"
    );
    assert_eq!(tokens[0].offset_from, 0);
    assert_eq!(tokens[1].offset_to, input.len());
}

#[test]
fn analyzer_is_clone_send_sync_and_static() {
    fn assert_traits<T: Clone + Send + Sync + 'static>() {}

    assert_traits::<ArabicAnalyzer>();
    assert_traits::<ArabicAnalyzerBuilder>();

    let mut original = ArabicAnalyzer::default();
    let mut cloned = original.clone();
    assert_eq!(
        texts(&collect(&mut original, "المدرسون")),
        texts(&collect(&mut cloned, "المدرسون"))
    );
    assert_eq!(texts(&collect(&mut cloned, "المعلمات")), ["معلم"]);
}

#[test]
fn reuses_same_analyzer_on_100_inputs_without_state_leak() {
    let samples: &[(&str, &[&str])] = &[
        ("والكتابُ في المكتبةِ", &["كتاب", "مكتب"]),
        ("المدرسون", &["مدرس"]),
        ("الذين", &[]),
        ("مُصْطَفَى", &["مصطف"]),
        ("Hello WORLD ١٢٣", &["hello", "world", "123"]),
        ("ـ", &[]),
        ("الموسيقى", &["موسيق"]),
        ("والمكتبة", &["مكتب"]),
        ("سُؤَالٌ", &["سؤال"]),
        ("من في على", &[]),
    ];

    let mut analyzer = ArabicAnalyzer::default();
    let mut runs = 0;
    for iteration in 0..10 {
        for &(input, expected) in samples {
            let tokens = collect(&mut analyzer, input);
            assert_eq!(
                texts(&tokens).as_slice(),
                expected,
                "iteration {iteration}, input {input:?}"
            );
            runs += 1;
        }
    }
    assert_eq!(runs, 100);

    // Dropping a stream before it is exhausted must not affect the next one.
    {
        let mut stream = analyzer.token_stream("والكتابُ في المكتبةِ");
        assert!(stream.advance());
        assert_eq!(stream.token().text, "كتاب");
    }
    assert_analyzer_texts(&mut analyzer, "المدرسون", &["مدرس"]);
    assert_analyzer_texts(&mut analyzer, "والكتابُ في المكتبةِ", &["كتاب", "مكتب"]);
}

#[test]
fn minimal_preset_returns_tokenization_only() {
    let mut analyzer = ArabicAnalyzer::minimal();
    let config = analyzer.config();
    assert!(!config.normalize);
    assert_eq!(config.stemmer, None);
    assert!(!config.stopwords.is_enabled());

    assert_analyzer_texts(&mut analyzer, "كَتَبَ،", &["كَتَبَ"]);
    assert_analyzer_texts(&mut analyzer, "الكتابُ", &["الكتابُ"]);
    assert_analyzer_texts(&mut analyzer, "Hello", &["Hello"]);
    assert_analyzer_texts(&mut analyzer, "١٢٣", &["١٢٣"]);
    assert_analyzer_texts(
        &mut analyzer,
        "والكتابُ في المكتبةِ",
        &["والكتابُ", "في", "المكتبةِ"],
    );
    assert_analyzer_texts(&mut analyzer, "من في على", &["من", "في", "على"]);
}

#[test]
fn lucene_compatible_matches_the_12_lucene_examples() {
    let (header, rows) = read_tsv("golden/analyzer.tsv");
    assert_eq!(
        header,
        ["id", "preset", "input", "expected_tokens", "source", "note"]
    );

    let mut lucene_rows = 0;
    let mut analyzer = ArabicAnalyzer::lucene_compatible();
    assert_eq!(analyzer.config().stopwords.custom_stopword_count(), 88);
    assert!(!analyzer.config().stopwords.uses_default_stopwords());

    for row in &rows {
        if row[1] != "lucene_compatible" || !row[4].starts_with("lucene:") {
            continue;
        }
        let id = row[0].as_str();
        let input = unescape_tsv(&row[2]);
        let tokens = collect(&mut analyzer, &input);
        assert_eq!(
            format_tokens(&tokens),
            row[3],
            "Lucene example {id} ({input:?})"
        );
        lucene_rows += 1;
    }
    assert_eq!(lucene_rows, 12);

    // The Lucene list has 88 words while the default list has 442. اض is an
    // ISO-only stop word: it survives the Lucene preset and is dropped by the
    // default arabic_search preset.
    let mut lucene = ArabicAnalyzer::lucene_compatible();
    assert_analyzer_texts(&mut lucene, "اض", &["اض"]);
    let mut default = ArabicAnalyzer::default();
    assert_analyzer_texts(&mut default, "اض", &[]);
    assert_analyzer_texts(&mut lucene, "الذين", &[]);
}

#[test]
fn all_golden_analyzer_rows_pass_for_their_presets() {
    let (header, rows) = read_tsv("golden/analyzer.tsv");
    assert_eq!(
        header,
        ["id", "preset", "input", "expected_tokens", "source", "note"]
    );
    assert_eq!(rows.len(), 44);

    let mut counts: HashMap<&str, usize> = HashMap::new();
    for row in &rows {
        let id = row[0].as_str();
        let preset = row[1].as_str();
        let input = unescape_tsv(&row[2]);
        *counts.entry(preset).or_default() += 1;

        let mut analyzer = match preset {
            "arabic_search" => ArabicAnalyzer::arabic_search(),
            "lucene_compatible" => ArabicAnalyzer::lucene_compatible(),
            "minimal" => ArabicAnalyzer::minimal(),
            other => panic!("unknown preset {other:?} in row {id}"),
        };
        let tokens = collect(&mut analyzer, &input);
        assert_eq!(
            format_tokens(&tokens),
            row[3],
            "golden analyzer row {id} (preset {preset}, input {input:?})"
        );
    }

    assert_eq!(counts.get("arabic_search"), Some(&22));
    assert_eq!(counts.get("lucene_compatible"), Some(&16));
    assert_eq!(counts.get("minimal"), Some(&6));
}

#[test]
fn all_golden_analyzer_edge_cases_pass_for_their_presets() {
    let (header, rows) = read_tsv("golden/edge_cases.tsv");
    assert_eq!(
        header,
        ["id", "stage", "preset", "input", "expected", "note"]
    );

    let mut checked = 0;
    for row in &rows {
        if row[1] != "analyzer" {
            continue;
        }
        let id = row[0].as_str();
        let preset = row[2].as_str();
        let input = unescape_tsv(&row[3]);
        let mut analyzer = match preset {
            "arabic_search" => ArabicAnalyzer::arabic_search(),
            "lucene_compatible" => ArabicAnalyzer::lucene_compatible(),
            "minimal" => ArabicAnalyzer::minimal(),
            other => panic!("unknown preset {other:?} in edge row {id}"),
        };
        let tokens = collect(&mut analyzer, &input);
        assert_eq!(
            format_tokens(&tokens),
            row[4],
            "edge case {id} (preset {preset}, input {input:?})"
        );
        checked += 1;
    }
    assert_eq!(checked, 12);
}

#[test]
fn defaults_and_presets_agree_between_config_builder_and_analyzer() {
    let arabic_search = ArabicAnalyzerConfig::arabic_search();
    let lucene = ArabicAnalyzerConfig::lucene_compatible();
    let minimal = ArabicAnalyzerConfig::minimal();

    assert_eq!(ArabicAnalyzerConfig::default(), arabic_search);
    assert_eq!(ArabicAnalyzer::default().config(), &arabic_search);
    assert_eq!(
        ArabicAnalyzer::new(ArabicAnalyzerConfig::default()).config(),
        &arabic_search
    );
    assert_eq!(ArabicAnalyzer::builder().build().config(), &arabic_search);
    assert_eq!(
        ArabicAnalyzer::builder()
            .normalize(true)
            .strip_diacritics(true)
            .strip_tatweel(true)
            .normalize_alef(true)
            .normalize_ta_marbuta(true)
            .normalize_alef_maksura(true)
            .lowercase_latin(true)
            .normalize_digits(true)
            .with_default_stopwords(true)
            .with_stemmer(StemmerKind::Light)
            .build()
            .config(),
        &arabic_search
    );
    assert_eq!(ArabicAnalyzer::new(lucene.clone()).config(), &lucene);
    let builder: ArabicAnalyzerBuilder = lucene.clone().into();
    assert_eq!(builder.build().config(), &lucene);
    let mut builder_minimal = ArabicAnalyzer::builder()
        .normalize(false)
        .with_stopwords_enabled(false)
        .without_stemmer()
        .build();
    assert!(!builder_minimal.config().normalize);
    assert!(!builder_minimal.config().stopwords.is_enabled());
    assert_eq!(builder_minimal.config().stemmer, None);
    let mut preset_minimal = ArabicAnalyzer::new(minimal.clone());
    assert_eq!(preset_minimal.config(), &minimal);
    for input in ["والكتابُ في المكتبةِ", "كَتَبَ،", "Hello ١٢٣", "من في على"]
    {
        assert_eq!(
            texts(&collect(&mut builder_minimal, input)),
            texts(&collect(&mut preset_minimal, input)),
            "builder toggles and minimal preset should agree on {input:?}"
        );
    }
}

#[test]
fn builder_options_change_the_pipeline() {
    let mut keep_stopwords = ArabicAnalyzer::builder()
        .with_default_stopwords(false)
        .without_stemmer()
        .build();
    assert_analyzer_texts(&mut keep_stopwords, "في المكتبة", &["في", "المكتبه"]);

    let mut no_diacritics = ArabicAnalyzer::builder()
        .strip_diacritics(false)
        .without_stemmer()
        .build();
    assert_analyzer_texts(&mut no_diacritics, "كِتَاب", &["كِتَاب"]);

    let mut no_stemmer = ArabicAnalyzer::builder().without_stemmer().build();
    assert_analyzer_texts(&mut no_stemmer, "المدرسون", &["المدرسون"]);

    let mut custom_stopwords = ArabicAnalyzer::builder()
        .with_stopwords(["كتاب"])
        .without_stemmer()
        .build();
    assert_analyzer_texts(&mut custom_stopwords, "كتاب في المكتبة", &["في", "المكتبه"]);

    let mut custom_options = ArabicAnalyzer::builder()
        .normalize_ta_marbuta(false)
        .normalize_alef_maksura(false)
        .without_stemmer()
        .build();
    assert_analyzer_texts(&mut custom_options, "المكتبة مصطفى", &["المكتبة", "مصطفى"]);
}

#[cfg(feature = "snowball")]
#[test]
fn builder_selects_snowball_when_feature_is_enabled() {
    let mut analyzer = ArabicAnalyzer::builder()
        .with_stemmer(StemmerKind::Snowball)
        .build();
    assert_eq!(analyzer.config().stemmer, Some(StemmerKind::Snowball));
    assert_analyzer_texts(&mut analyzer, "كتبوا", &["كتب"]);
    assert_analyzer_texts(&mut analyzer, "مكتبتهم", &["مكتب"]);
    // The arabic_search preset maps ta marbuta to ه before stemming, and
    // Snowball treats ه differently from ة.
    assert_analyzer_texts(&mut analyzer, "المكتبة", &["مكتبه"]);

    // Light stays the default even when the feature is compiled in.
    let mut default = ArabicAnalyzer::default();
    assert_eq!(default.config().stemmer, Some(StemmerKind::Light));
    assert_analyzer_texts(&mut default, "كتبوا", &["كتبوا"]);
}

#[test]
fn analyzer_works_as_tantivy_text_analyzer_and_registers_in_index() {
    let mut text_analyzer = TextAnalyzer::from(ArabicAnalyzer::default());
    let mut stream = text_analyzer.token_stream("والكتابُ في المكتبةِ");
    let mut tokens = Vec::new();
    while let Some(token) = stream.next() {
        tokens.push(token.text.clone());
    }
    assert_eq!(tokens, ["كتاب", "مكتب"]);

    let mut schema_builder = Schema::builder();
    let _text = schema_builder.add_text_field(
        "text",
        TextOptions::default()
            .set_indexing_options(TextFieldIndexing::default().set_tokenizer("arabic")),
    );
    let index = Index::create_in_ram(schema_builder.build());
    index
        .tokenizers()
        .register("arabic", ArabicAnalyzer::default());

    let mut registered = index
        .tokenizers()
        .get("arabic")
        .expect("arabic analyzer should be registered");
    let mut stream = registered.token_stream("والمكتبة في المكتبة");
    let mut tokens = Vec::new();
    while let Some(token) = stream.next() {
        tokens.push(token.text.clone());
    }
    assert_eq!(tokens, ["مكتب", "مكتب"]);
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
