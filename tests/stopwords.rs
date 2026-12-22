use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::PathBuf;

use tantivy::tokenizer::{TextAnalyzer, Token};
use tantivy_arabic_analyzer::{
    AR_STOPWORDS, ArabicTokenizer, ISO_AR_STOPWORDS, LUCENE_AR_STOPWORDS, NormalizationFilter,
    StopWordFilter,
};
use tantivy_tokenizer_api::TokenStream;
use unicode_normalization::UnicodeNormalization;

fn run(input: &str, normalization: NormalizationFilter, stopwords: StopWordFilter) -> Vec<Token> {
    let mut analyzer = TextAnalyzer::builder(ArabicTokenizer::new())
        .filter(normalization)
        .filter(stopwords)
        .build();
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

fn default_run(input: &str) -> Vec<Token> {
    run(
        input,
        NormalizationFilter::default(),
        StopWordFilter::default(),
    )
}

fn reference_normalization() -> NormalizationFilter {
    NormalizationFilter::default()
        .normalize_ta_marbuta(true)
        .normalize_alef_maksura(true)
}

// ---------------------------------------------------------------------------
// S4 acceptance gate
// ---------------------------------------------------------------------------

#[test]
fn removes_common_stopwords_after_normalization() {
    let input = "من في على إلى الذي هذه الذين";
    let default_tokens = default_run(input);
    assert!(
        default_tokens.is_empty(),
        "default pipeline left stop words: {:?}",
        texts(&default_tokens)
    );

    let reference_tokens = run(input, reference_normalization(), StopWordFilter::default());
    assert!(
        reference_tokens.is_empty(),
        "reference pipeline left stop words: {:?}",
        texts(&reference_tokens)
    );
}

#[test]
fn keeps_content_words() {
    let input = "كتاب مكتبة مكتبه علم بحر والكتاب";
    let tokens = default_run(input);
    assert_eq!(
        texts(&tokens),
        ["كتاب", "مكتبة", "مكتبه", "علم", "بحر", "والكتاب"]
    );

    // With the opt-in ta marbuta mapping, مكتبة becomes مكتبه and is kept too.
    let reference_tokens = run(input, reference_normalization(), StopWordFilter::default());
    assert_eq!(
        texts(&reference_tokens),
        ["كتاب", "مكتبه", "مكتبه", "علم", "بحر", "والكتاب"]
    );
}

#[test]
fn removes_vocalized_stopword() {
    let tokens = default_run("إِلَى");
    assert!(
        tokens.is_empty(),
        "vocalized stop word survived: {:?}",
        texts(&tokens)
    );

    let tokens = default_run("عَلَى الْكِتَابِ");
    assert_eq!(texts(&tokens), ["الكتاب"]);
}

#[test]
fn custom_list_replaces_the_default_list() {
    let stopwords = StopWordFilter::default().with_stopwords(["كتاب"]);
    let tokens = run("كتاب في على علم", NormalizationFilter::default(), stopwords);
    assert_eq!(texts(&tokens), ["في", "على", "علم"]);

    // Ta marbuta is not unified: adding مكتبة does not drop مكتبه.
    let stopwords = StopWordFilter::default().with_stopwords(["مكتبة"]);
    let tokens = run("مكتبة مكتبه", NormalizationFilter::default(), stopwords);
    assert_eq!(texts(&tokens), ["مكتبه"]);
}

#[test]
fn empty_list_removes_nothing() {
    let input = "من في على كتاب";
    for stopwords in [
        StopWordFilter::empty(),
        StopWordFilter::default().with_stopwords(Vec::<&str>::new()),
    ] {
        let tokens = run(input, NormalizationFilter::default(), stopwords);
        assert_eq!(texts(&tokens), ["من", "في", "على", "كتاب"]);
    }
}

#[test]
fn disable_option_passes_everything_and_can_be_reenabled() {
    let input = "من في على اض كتاب";
    let disabled = StopWordFilter::default()
        .with_iso_stopwords(true)
        .with_enabled(false);
    let tokens = run(input, NormalizationFilter::default(), disabled.clone());
    assert_eq!(texts(&tokens), ["من", "في", "على", "اض", "كتاب"]);

    let tokens = run(
        input,
        NormalizationFilter::default(),
        disabled.with_enabled(true),
    );
    assert_eq!(texts(&tokens), ["كتاب"]);
}

#[test]
fn add_and_default_toggle_combine_custom_and_default_words() {
    let input = "من في كتاب علم";
    let stopwords = StopWordFilter::default().add_stopwords(["كتاب"]);
    let tokens = run(input, NormalizationFilter::default(), stopwords);
    assert_eq!(texts(&tokens), ["علم"]);

    let stopwords = StopWordFilter::default()
        .add_stopwords(["كتاب"])
        .with_default_stopwords(false);
    let tokens = run(input, NormalizationFilter::default(), stopwords);
    assert_eq!(texts(&tokens), ["من", "في", "علم"]);

    // Turning the default list back on removes both default and custom words.
    let stopwords = StopWordFilter::default()
        .with_stopwords(["كتاب"])
        .with_default_stopwords(true);
    let tokens = run("من كتاب علم", NormalizationFilter::default(), stopwords);
    assert_eq!(texts(&tokens), ["علم"]);
}

#[test]
fn default_list_includes_iso_words_and_iso_list_works_alone() {
    let input = "اض بينما كتاب";
    // ISO-only اض is now part of the 442-word default list; بينما is a
    // default-only word.
    let tokens = default_run(input);
    assert_eq!(texts(&tokens), ["كتاب"]);

    // ISO is already included in the default list, so this flag changes
    // nothing while the default list is enabled.
    let tokens = run(
        input,
        NormalizationFilter::default(),
        StopWordFilter::default().with_iso_stopwords(true),
    );
    assert_eq!(texts(&tokens), ["كتاب"]);

    // With the default list off, the ISO flag removes ISO words (اض) while
    // keeping default-only words (بينما).
    let tokens = run(
        input,
        NormalizationFilter::default(),
        StopWordFilter::default()
            .with_default_stopwords(false)
            .with_iso_stopwords(true),
    );
    assert_eq!(texts(&tokens), ["بينما", "كتاب"]);

    // Turning the default list off without the ISO flag removes nothing.
    let tokens = run(
        input,
        NormalizationFilter::default(),
        StopWordFilter::default().with_default_stopwords(false),
    );
    assert_eq!(texts(&tokens), ["اض", "بينما", "كتاب"]);

    let tokens = run(
        input,
        NormalizationFilter::default(),
        StopWordFilter::empty().with_iso_stopwords(true),
    );
    assert_eq!(texts(&tokens), ["بينما", "كتاب"]);
}

#[test]
fn removed_tokens_do_not_consume_or_shift_positions_or_offsets() {
    let input = "مِنْ كِتَابٍ فِي عِلْمٍ";
    let tokens = default_run(input);
    assert_eq!(texts(&tokens), ["كتاب", "علم"]);

    // مِنْ (position 0) and فِي (position 2) were dropped; the survivors keep
    // their original positions and still point at their original text.
    assert_eq!(tokens[0].position, 1);
    assert_eq!(tokens[0].position_length, 1);
    assert_eq!(tokens[1].position, 3);
    assert_eq!(tokens[1].position_length, 1);
    assert_eq!(&input[tokens[0].offset_from..tokens[0].offset_to], "كِتَابٍ");
    assert_eq!(&input[tokens[1].offset_from..tokens[1].offset_to], "عِلْمٍ");
    assert!(tokens[1].offset_from > tokens[0].offset_to);
}

// ---------------------------------------------------------------------------
// Data package consistency
// ---------------------------------------------------------------------------

fn data_file(relative: &str) -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("data")
        .join(relative);
    fs::read_to_string(&path)
        .unwrap_or_else(|err| panic!("failed to read {}: {err}", path.display()))
}

fn data_lines(relative: &str) -> Vec<String> {
    data_file(relative)
        .lines()
        .filter(|line| !line.is_empty())
        .map(str::to_owned)
        .collect()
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

/// Independent all-options reference normalization matching `build_data.py`.
fn reference_normalize_text(input: &str) -> String {
    let mut out = String::new();
    for c in input.nfc() {
        match c {
            '\u{064B}'..='\u{0652}' | '\u{0670}' | '\u{0640}' => continue,
            'آ' | 'أ' | 'إ' | 'ٱ' => out.push('ا'),
            'ى' => out.push('ي'),
            'ة' => out.push('ه'),
            'A'..='Z' => out.push(c.to_ascii_lowercase()),
            '\u{0660}'..='\u{0669}' => {
                let digit = u32::from(c) - 0x0660 + u32::from(b'0');
                out.push(char::from_u32(digit).expect("ASCII digit"));
            }
            '\u{06F0}'..='\u{06F9}' => {
                let digit = u32::from(c) - 0x06F0 + u32::from(b'0');
                out.push(char::from_u32(digit).expect("ASCII digit"));
            }
            _ => out.push(c),
        }
    }
    out
}

fn flag(row: &[String], index: usize) -> bool {
    match row[index].as_str() {
        "0" => false,
        "1" => true,
        other => panic!("bad TSV flag {other:?}"),
    }
}

#[test]
fn stopword_data_files_match_embedded_lists_and_reference() {
    let default_words = data_lines("stopwords/default-ar.txt");
    let iso_words = data_lines("stopwords/iso-ar-normalized.txt");
    let lucene_words = data_lines("stopwords/lucene-ar-normalized.txt");

    assert_eq!(default_words.len(), 442);
    assert_eq!(iso_words.len(), 432);
    assert_eq!(lucene_words.len(), 88);
    assert_eq!(
        default_words.iter().map(String::as_str).collect::<Vec<_>>(),
        AR_STOPWORDS
    );
    assert_eq!(
        iso_words.iter().map(String::as_str).collect::<Vec<_>>(),
        ISO_AR_STOPWORDS
    );
    assert_eq!(
        lucene_words.iter().map(String::as_str).collect::<Vec<_>>(),
        LUCENE_AR_STOPWORDS
    );

    let default_set: HashSet<&str> = default_words.iter().map(String::as_str).collect();
    let iso_set: HashSet<&str> = iso_words.iter().map(String::as_str).collect();
    let lucene_set: HashSet<&str> = lucene_words.iter().map(String::as_str).collect();
    assert_eq!(default_set.len(), 442, "duplicates in default list");
    assert_eq!(iso_set.len(), 432, "duplicates in ISO list");
    assert_eq!(lucene_set.len(), 88, "duplicates in Lucene list");
    assert!(lucene_set.is_subset(&default_set));
    assert!(iso_set.is_subset(&default_set));
    assert!(iso_set.contains("اض"));

    for word in &default_words {
        assert!(!word.is_empty());
        assert_eq!(
            reference_normalize_text(word),
            *word,
            "default stop word is not normalized: {word:?}"
        );
    }
    for word in &iso_words {
        assert!(!word.is_empty());
        assert_eq!(
            reference_normalize_text(word),
            *word,
            "ISO stop word is not normalized: {word:?}"
        );
    }
    for word in &lucene_words {
        assert_eq!(
            reference_normalize_text(word),
            *word,
            "Lucene stop word is not normalized: {word:?}"
        );
    }

    // variants.tsv: 648 rows (119 Lucene + 480 ISO + 49 curated), each row
    // rebuilt through the same normalization as build_data.py.
    let (variant_header, variant_rows) = read_tsv("stopwords/variants.tsv");
    assert_eq!(
        variant_header,
        ["raw", "normalized", "source", "in_default"]
    );
    assert_eq!(variant_rows.len(), 648);
    let mut source_counts: HashMap<&str, usize> = HashMap::new();
    for row in &variant_rows {
        let raw = unescape_tsv(&row[0]);
        let normalized = unescape_tsv(&row[1]);
        assert_eq!(
            reference_normalize_text(&raw),
            normalized,
            "variants.tsv normalization mismatch for raw {raw:?}"
        );
        let source = row[2].as_str();
        assert!(matches!(source, "lucene" | "iso" | "curated"));
        *source_counts.entry(source).or_default() += 1;
        assert_eq!(
            flag(row, 3),
            default_set.contains(normalized.as_str()),
            "variants.tsv in_default mismatch for raw {raw:?}"
        );
    }
    assert_eq!(source_counts.get("lucene"), Some(&119));
    assert_eq!(source_counts.get("iso"), Some(&480));
    assert_eq!(source_counts.get("curated"), Some(&49));

    // Curated normalized words are the 49 unique normalized values of the
    // curated source rows; they are disjoint from Lucene, and the default
    // list is the deduplicated union of all three normalized sources.
    let curated_set: HashSet<String> = variant_rows
        .iter()
        .filter(|row| row[2] == "curated")
        .map(|row| unescape_tsv(&row[1]))
        .collect();
    assert_eq!(curated_set.len(), 49);
    let curated_refs: HashSet<&str> = curated_set.iter().map(String::as_str).collect();
    assert!(lucene_set.is_disjoint(&curated_refs));
    assert!(curated_refs.is_subset(&default_set));
    let union: HashSet<&str> = lucene_set
        .iter()
        .copied()
        .chain(curated_refs.iter().copied())
        .chain(iso_set.iter().copied())
        .collect();
    assert_eq!(union.len(), 442);
    assert_eq!(default_set, union);

    // merged-normalized.tsv: 442 rows covering the union; every row is in the
    // default list because the default list is now the full union.
    let (merged_header, merged_rows) = read_tsv("stopwords/merged-normalized.tsv");
    assert_eq!(
        merged_header,
        ["word", "in_lucene", "in_iso", "in_curated", "in_default"]
    );
    assert_eq!(merged_rows.len(), 442);
    let merged_words: HashSet<&str> = merged_rows.iter().map(|row| row[0].as_str()).collect();
    assert_eq!(merged_words.len(), 442, "duplicates in merged rows");
    assert_eq!(merged_words, union);
    for row in &merged_rows {
        let word = row[0].as_str();
        assert_eq!(flag(row, 1), lucene_set.contains(word), "in_lucene {word}");
        assert_eq!(flag(row, 2), iso_set.contains(word), "in_iso {word}");
        assert_eq!(
            flag(row, 3),
            curated_refs.contains(word),
            "in_curated {word}"
        );
        assert_eq!(
            flag(row, 4),
            default_set.contains(word),
            "in_default {word}"
        );
        assert!(flag(row, 4), "merged word missing from default: {word}");
    }
}
