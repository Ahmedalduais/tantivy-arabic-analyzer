use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;

use tantivy::tokenizer::{TextAnalyzer, Token};
use tantivy_arabic_analyzer::{ArabicTokenizer, NormalizationFilter};
use tantivy_tokenizer_api::{TokenStream, Tokenizer};
use unicode_normalization::UnicodeNormalization;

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

// ---------------------------------------------------------------------------
// S2: diacritics and tatweel
// ---------------------------------------------------------------------------

#[test]
fn strips_diacritics_by_default() {
    let filter = NormalizationFilter::default();
    assert_normalized("كِتَاب", filter.clone(), &["كتاب"]);
    assert_normalized("مُحَمَّد", filter.clone(), &["محمد"]);
    assert_normalized("هَٰذَا", filter.clone(), &["هذا"]);
    assert_normalized("كَتَّابٌ", filter.clone(), &["كتاب"]);
    assert_normalized("كتاب", filter.clone(), &["كتاب"]);

    // U+0653..=U+065F are not stripped as diacritics. Where NFC can
    // recompose them they become letters; otherwise they stay in the token.
    assert_normalized("ح\u{0654}", filter, &["ح\u{0654}"]);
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

// ---------------------------------------------------------------------------
// S3: NFC and letter unification
// ---------------------------------------------------------------------------

#[test]
fn unifies_alef_forms() {
    let filter = NormalizationFilter::default();
    assert_normalized("أَحْمَد", filter.clone(), &["احمد"]);
    assert_normalized("إِبْرَاهِيم", filter.clone(), &["ابراهيم"]);
    assert_normalized("آدَم", filter.clone(), &["ادم"]);
    assert_normalized("ٱلْكِتَاب", filter.clone(), &["الكتاب"]);
    assert_normalized("أ", filter.clone(), &["ا"]);
    assert_normalized("إ", filter.clone(), &["ا"]);
    assert_normalized("آ", filter.clone(), &["ا"]);
    assert_normalized("ٱ", filter.clone(), &["ا"]);
    assert_normalized("ا", filter.clone(), &["ا"]);
}

#[test]
fn preserves_ta_marbuta_and_alef_maksura_by_default() {
    // Owner feedback: unifying ة→ه or ى→ي can corrupt meaning, so the default
    // filter leaves both letters untouched.
    let filter = NormalizationFilter::default();
    assert_normalized("مَكْتَبَة", filter.clone(), &["مكتبة"]);
    assert_normalized("فاطمة", filter.clone(), &["فاطمة"]);
    assert_normalized("ة", filter.clone(), &["ة"]);
    assert_normalized("مُصْطَفَى", filter.clone(), &["مصطفى"]);
    assert_normalized("بنى", filter.clone(), &["بنى"]);
    assert_normalized("ى", filter.clone(), &["ى"]);

    // Both mappings remain available as opt-in options.
    let map_ta = filter.clone().normalize_ta_marbuta(true);
    assert_normalized("مَكْتَبَة", map_ta.clone(), &["مكتبه"]);
    assert_normalized("فاطمة", map_ta.clone(), &["فاطمه"]);
    assert_normalized("ة", map_ta, &["ه"]);

    let map_maksura = filter.clone().normalize_alef_maksura(true);
    assert_normalized("مُصْطَفَى", map_maksura.clone(), &["مصطفي"]);
    assert_normalized("بنى", map_maksura.clone(), &["بني"]);
    assert_normalized("ى", map_maksura, &["ي"]);

    let map_both = filter
        .normalize_ta_marbuta(true)
        .normalize_alef_maksura(true);
    assert_normalized("مَكْتَبَة", map_both.clone(), &["مكتبه"]);
    assert_normalized("مُصْطَفَى", map_both, &["مصطفي"]);
}

#[test]
fn folds_arabic_indic_and_extended_arabic_indic_digits() {
    let filter = NormalizationFilter::default();
    let ascii = "0123456789";
    assert_normalized("٠١٢٣٤٥٦٧٨٩", filter.clone(), &[ascii]);
    assert_normalized("۰۱۲۳۴۵۶۷۸۹", filter, &[ascii]);
    // The tokenizer accepts digits as one token, and the filter keeps them as
    // one token.
    assert_normalized("رقم ١٢٣", NormalizationFilter::default(), &["رقم", "123"]);
}

#[test]
fn lowercases_ascii_latin() {
    let filter = NormalizationFilter::default();
    assert_normalized("Hello", filter.clone(), &["hello"]);
    assert_normalized("RUST", filter.clone(), &["rust"]);
    assert_normalized("Tantivy 2026", filter.clone(), &["tantivy", "2026"]);
    // Disabling the option keeps the original case.
    let keep_case = filter.lowercase_latin(false);
    assert_normalized("Hello", keep_case.clone(), &["Hello"]);
    assert_normalized("RUST", keep_case, &["RUST"]);
}

#[test]
fn nfc_recomposes_before_unification() {
    let filter = NormalizationFilter::default();
    // alef + U+0654 (hamza above) → NFC → أ → normalize_alef → ا.
    assert_normalized("ا\u{0654}حمد", filter.clone(), &["احمد"]);
    // alef + U+0655 (hamza below) → NFC → إ → ا.
    assert_normalized("ا\u{0655}براهيم", filter.clone(), &["ابراهيم"]);
    // alef + U+0653 (madda above) → NFC → آ → ا.
    assert_normalized("ا\u{0653}دم", filter.clone(), &["ادم"]);

    // NFC runs before filtering even when stripping or alef unification is off.
    assert_normalized(
        "ا\u{0654}حمد",
        filter.clone().normalize_alef(false),
        &["أحمد"],
    );
    assert_normalized(
        "ا\u{0654}حمد",
        filter.clone().strip_diacritics(false),
        &["احمد"],
    );

    // waw/yeh + hamza recompose to ؤ/ئ, which are intentionally kept.
    assert_normalized("و\u{0654}", filter.clone(), &["ؤ"]);
    assert_normalized("ي\u{0654}", filter.clone(), &["ئ"]);
    assert_normalized("ي\u{0654}", filter.clone().normalize_alef(false), &["ئ"]);
}

#[test]
fn each_option_can_be_disabled_individually() {
    // Start from the all-options-enabled reference configuration so disabling
    // each of the seven options can be checked in isolation.
    let base = NormalizationFilter::default()
        .normalize_ta_marbuta(true)
        .normalize_alef_maksura(true);

    // strip_diacritics=false keeps harakat but still unifies alef.
    assert_normalized(
        "أَحْمَد",
        base.clone().strip_diacritics(false),
        &["ا\u{064E}ح\u{0652}م\u{064E}د"],
    );
    // strip_tatweel=false keeps tatweel but still strips harakat.
    assert_normalized("كـــتَاب", base.clone().strip_tatweel(false), &["كـــتاب"]);
    // normalize_alef=false keeps أ/إ/آ/ٱ but still strips diacritics.
    assert_normalized("أَحْمَد", base.clone().normalize_alef(false), &["أحمد"]);
    assert_normalized("ٱلْكِتَاب", base.clone().normalize_alef(false), &["ٱلكتاب"]);
    // normalize_ta_marbuta=false keeps ة.
    assert_normalized(
        "مَكْتَبَة",
        base.clone().normalize_ta_marbuta(false),
        &["مكتبة"],
    );
    // normalize_alef_maksura=false keeps ى.
    assert_normalized(
        "مُصْطَفَى",
        base.clone().normalize_alef_maksura(false),
        &["مصطفى"],
    );
    // lowercase_latin=false keeps ASCII case.
    assert_normalized("Hello", base.clone().lowercase_latin(false), &["Hello"]);
    assert_normalized("RUST", base.clone().lowercase_latin(false), &["RUST"]);
    // normalize_digits=false keeps both digit ranges.
    assert_normalized("١٢٣", base.clone().normalize_digits(false), &["١٢٣"]);
    assert_normalized("۱۲۳", base.normalize_digits(false), &["۱۲۳"]);
}

#[test]
fn hamza_carriers_are_kept_by_default() {
    let filter = NormalizationFilter::default();
    for c in ["ؤ", "ئ", "ء"] {
        assert_normalized(c, filter.clone(), &[c]);
    }
    assert_normalized("سُؤَال", filter.clone(), &["سؤال"]);
    assert_normalized("رَئِيس", filter.clone(), &["رئيس"]);
    // Without normalization of alef/ta marbuta/maksura the carriers still stay.
    let letters_off = filter
        .normalize_alef(false)
        .normalize_ta_marbuta(false)
        .normalize_alef_maksura(false);
    for c in ["ؤ", "ئ", "ء"] {
        assert_normalized(c, letters_off.clone(), &[c]);
    }
}

#[test]
fn combined_diacritics_hamza_and_letter_unification() {
    let filter = NormalizationFilter::default();
    // Ta marbuta stays by default; the rest of the pipeline still applies.
    assert_normalized("الْأَسْئِلَة", filter.clone(), &["الاسئلة"]);
    assert_normalized("ٱلْكِتَاب", filter.clone(), &["الكتاب"]);
    assert_normalized("هَٰذَا", filter.clone(), &["هذا"]);

    let legacy = filter
        .normalize_ta_marbuta(true)
        .normalize_alef_maksura(true);
    assert_normalized("الْأَسْئِلَة", legacy.clone(), &["الاسئله"]);
    assert_normalized("ٱلْكِتَاب", legacy.clone(), &["الكتاب"]);
    assert_normalized("هَٰذَا", legacy, &["هذا"]);
}

#[test]
fn offsets_cover_original_text_after_recomposition_and_mapping() {
    // أَحْمَد: 4 letters + 3 harakat = 7 code points × 2 bytes = 14 bytes.
    let composed = "أَحْمَد";
    assert_eq!(composed.len(), 14);
    let tokens = normalize_with(composed, NormalizationFilter::default());
    assert_eq!(tokens.len(), 1);
    assert_eq!(tokens[0].text, "احمد");
    assert_eq!(tokens[0].offset_from, 0);
    assert_eq!(tokens[0].offset_to, 14);
    assert_eq!(&composed[0..14], composed);

    // Same word decomposed: 5 code points × 2 bytes = 10 bytes.
    let decomposed = "ا\u{0654}حمد";
    assert_eq!(decomposed.len(), 10);
    let tokens = normalize_with(decomposed, NormalizationFilter::default());
    assert_eq!(tokens.len(), 1);
    assert_eq!(tokens[0].text, "احمد");
    assert_eq!(tokens[0].offset_from, 0);
    assert_eq!(tokens[0].offset_to, 10);
    assert_eq!(
        &decomposed[tokens[0].offset_from..tokens[0].offset_to],
        decomposed
    );

    let text = "Hello ١٢٣ أَحْمَد";
    let raw = raw_tokens(text);
    let filtered = normalize_with(text, NormalizationFilter::default());
    assert_eq!(
        filtered.iter().map(|t| t.text.as_str()).collect::<Vec<_>>(),
        ["hello", "123", "احمد"]
    );
    assert_eq!(filtered.len(), raw.len());
    for (raw_token, token) in raw.iter().zip(&filtered) {
        assert_eq!(token.offset_from, raw_token.offset_from);
        assert_eq!(token.offset_to, raw_token.offset_to);
        assert_eq!(token.position, raw_token.position);
        assert_eq!(&text[token.offset_from..token.offset_to], raw_token.text);
    }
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
    assert_eq!(
        collect_through(&mut analyzer, "أَحْمَد Hello ١٢٣"),
        ["احمد", "hello", "123"]
    );
}

// ---------------------------------------------------------------------------
// Golden data
// ---------------------------------------------------------------------------

#[test]
fn golden_normalization_cases_pass_literally() {
    let rows = read_tsv("golden/normalization.tsv");
    assert_eq!(rows.len(), 43, "normalization.tsv should have 43 rows");

    let mut tested = 0;
    for row in &rows {
        let id = field(row, "id");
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
    assert_eq!(tested, 43);
}

#[test]
fn golden_normalize_edge_cases_pass_literally() {
    let rows = read_tsv("golden/edge_cases.tsv");
    assert_eq!(rows.len(), 36, "edge_cases.tsv should have 36 rows");

    let mut tested = 0;
    for row in &rows {
        let id = field(row, "id");
        if field(row, "stage") != "normalize" {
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
    assert_eq!(tested, 13, "normalize stage rows e12..=e24");
}

#[test]
fn normalization_is_idempotent_on_all_golden_rows() {
    let rows = read_tsv("golden/normalization.tsv");
    assert_eq!(rows.len(), 43, "normalization.tsv should have 43 rows");
    for row in &rows {
        let id = field(row, "id");
        let input = parse_tsv_input(field(row, "input"));
        let expected = decode_expected(field(row, "expected"));
        let options = row.get("options").map_or("default", String::as_str);
        let filter = filter_from_options(options);
        let once = join_tokens(&normalize_with(&input, filter.clone()), " ");
        let twice = join_tokens(&normalize_with(&once, filter.clone()), " ");
        assert_eq!(
            once, twice,
            "normalization is not idempotent on {id} ({input:?}, {options:?})"
        );
        // The expected value itself is a fixed point of the same filter.
        let renormalized = join_tokens(&normalize_with(&expected, filter), " ");
        assert_eq!(
            renormalized, expected,
            "expected value is not a fixed point on {id} ({options:?})"
        );
    }
}

// ---------------------------------------------------------------------------
// Independent reference and property test
// ---------------------------------------------------------------------------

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

/// Independent reference: NFC, then removal, then letter equivalences.
fn reference_normalize(input: &str, filter: &NormalizationFilter) -> String {
    let mut out = String::new();
    for c in input.nfc() {
        if filter.strips_diacritics() && matches!(c, '\u{064B}'..='\u{0652}' | '\u{0670}') {
            continue;
        }
        if filter.strips_tatweel() && c == '\u{0640}' {
            continue;
        }
        let mapped = if filter.normalizes_alef() && matches!(c, 'آ' | 'أ' | 'إ' | 'ٱ') {
            'ا'
        } else if filter.normalizes_alef_maksura() && c == 'ى' {
            'ي'
        } else if filter.normalizes_ta_marbuta() && c == 'ة' {
            'ه'
        } else if filter.lowercases_latin() && c.is_ascii_uppercase() {
            c.to_ascii_lowercase()
        } else if filter.normalizes_digits() && ('\u{0660}'..='\u{0669}').contains(&c) {
            char::from_u32(u32::from(c) - 0x0660 + u32::from(b'0')).expect("ASCII digit")
        } else if filter.normalizes_digits() && ('\u{06F0}'..='\u{06F9}').contains(&c) {
            char::from_u32(u32::from(c) - 0x06F0 + u32::from(b'0')).expect("ASCII digit")
        } else {
            c
        };
        out.push(mapped);
    }
    out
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
        ' ', '\t', '\n', '_', '-', '.', ',', '،', '؟', 'ا', 'أ', 'إ', 'آ', 'ٱ', 'ب', 'ت', 'ك', 'م',
        'ة', 'ى', 'و', 'ي', 'ه', 'ء', 'ؤ', 'ئ', '\u{0640}', '\u{064B}', '\u{064C}', '\u{064D}',
        '\u{064E}', '\u{064F}', '\u{0650}', '\u{0651}', '\u{0652}', '\u{0653}', '\u{0654}',
        '\u{0655}', '\u{065F}', '\u{0670}', '٠', '٩', '۰', '۹', '0', '5', '9', 'a', 'A', 'Z', '😀',
        '\u{200C}',
    ];
    let default = NormalizationFilter::default();
    let all_on = default
        .clone()
        .normalize_ta_marbuta(true)
        .normalize_alef_maksura(true);
    let option_sets = [
        default.clone(),
        default.clone().normalize_ta_marbuta(true),
        default.clone().normalize_alef_maksura(true),
        all_on.clone(),
        all_on.clone().strip_diacritics(false),
        all_on.clone().strip_tatweel(false),
        all_on.clone().normalize_alef(false),
        all_on.clone().normalize_ta_marbuta(false),
        all_on.clone().normalize_alef_maksura(false),
        all_on.clone().lowercase_latin(false),
        all_on.clone().normalize_digits(false),
        all_on
            .clone()
            .strip_diacritics(false)
            .strip_tatweel(false)
            .normalize_alef(false)
            .normalize_ta_marbuta(false)
            .normalize_alef_maksura(false)
            .lowercase_latin(false)
            .normalize_digits(false),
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
                .filter(|token| !reference_normalize(&token.text, filter).is_empty())
                .collect();
            assert_eq!(
                tokens.len(),
                expected.len(),
                "case {case}: token count for {text:?} with {filter:?}"
            );

            for (actual, raw_token) in tokens.iter().zip(expected) {
                let expected_text = reference_normalize(&raw_token.text, filter);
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
                    let stripped = (filter.strips_diacritics()
                        && matches!(c, '\u{064B}'..='\u{0652}' | '\u{0670}'))
                        || (filter.strips_tatweel() && c == '\u{0640}');
                    assert!(
                        !stripped,
                        "case {case}: stripped char {c:?} remained in {actual:?}"
                    );
                    let unmapped = (filter.normalizes_alef() && matches!(c, 'آ' | 'أ' | 'إ' | 'ٱ'))
                        || (filter.normalizes_alef_maksura() && c == 'ى')
                        || (filter.normalizes_ta_marbuta() && c == 'ة')
                        || (filter.lowercases_latin() && c.is_ascii_uppercase())
                        || (filter.normalizes_digits()
                            && (('\u{0660}'..='\u{0669}').contains(&c)
                                || ('\u{06F0}'..='\u{06F9}').contains(&c)));
                    assert!(
                        !unmapped,
                        "case {case}: unmapped char {c:?} remained in {actual:?}"
                    );
                    assert!(
                        is_word_char(c),
                        "case {case}: non-word char {c:?} appeared in {actual:?}"
                    );
                }
            }
        }
    }
}

fn filter_from_options(options: &str) -> NormalizationFilter {
    // The golden files record the reference configuration with all seven
    // options enabled. The crate default keeps ta marbuta and alef maksura
    // unchanged after owner feedback, so golden tests start from reference
    // and apply the row's explicit overrides.
    let mut filter = NormalizationFilter::default()
        .normalize_ta_marbuta(true)
        .normalize_alef_maksura(true);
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

// ---------------------------------------------------------------------------
// TSV helpers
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
