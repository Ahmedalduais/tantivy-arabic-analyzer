# tantivy-arabic-analyzer

Arabic language support for [Tantivy](https://github.com/quickwit-oss/tantivy):
tokenizer, normalization, stop words, and stemming.

> **Status:** early development (v0.0.1). `ArabicTokenizer`,
> `NormalizationFilter`, and `StopWordFilter` are implemented. Stemming,
> `ArabicAnalyzer`, and the optional Snowball stemmer are planned for v0.1.0.
> The crate has not been published to crates.io.

## Usage

```rust
use tantivy_arabic_analyzer::ArabicTokenizer;
use tantivy_tokenizer_api::{TokenStream, Tokenizer};

let mut tokenizer = ArabicTokenizer::new();
let mut stream = tokenizer.token_stream("الكتابُ في المكتبةِ");
let mut tokens = Vec::new();
while let Some(token) = stream.next() {
    tokens.push(token.text.clone());
}
assert_eq!(tokens, ["الكتابُ", "في", "المكتبةِ"]);
```

`ArabicTokenizer` keeps Arabic combining marks (`U+064B`–`U+065F`), the
superscript alef (`U+0670`), and tatweel (`U+0640`) inside the token, so later
filters can apply NFC before stripping them. Whitespace, punctuation, symbols,
emoji, ZWJ/ZWNJ, and underscores are delimiters. Offsets are byte offsets into
the original text.

Compose it with `NormalizationFilter`, a Tantivy token filter:

```rust
use tantivy::tokenizer::TextAnalyzer;
use tantivy_arabic_analyzer::{ArabicTokenizer, NormalizationFilter};
use tantivy_tokenizer_api::TokenStream;

let mut analyzer = TextAnalyzer::builder(ArabicTokenizer::new())
    .filter(NormalizationFilter::default())
    .build();
let mut stream = analyzer.token_stream("الْأَسْئِلَةُ في المَكْتَبَةِ");
let mut tokens = Vec::new();
while let Some(token) = stream.next() {
    tokens.push(token.text.clone());
}
assert_eq!(tokens, ["الاسئلة", "في", "المكتبة"]);
```

`NormalizationFilter` normalizes each token in this order:

1. NFC recomposition (always on), so decomposed forms such as `ا` + `U+0654`
   become `أ` before anything else runs.
2. Remove Arabic diacritics `U+064B`–`U+0652` and the superscript alef `U+0670`
   (`strip_diacritics`, default on).
3. Remove tatweel `U+0640` (`strip_tatweel`, default on).
4. Map `آ`, `أ`, `إ`, and `ٱ` to `ا` (`normalize_alef`, default on).
5. Optionally map ta marbuta `ة` to `ه` (`normalize_ta_marbuta`, default
   **off**: unifying it can blur semantically different words).
6. Optionally map alef maksura `ى` to `ي` (`normalize_alef_maksura`, default
   **off**: unifying it can blur semantically different words).
7. Lowercase ASCII Latin `A`–`Z` (`lowercase_latin`, default on).
8. Fold Arabic-Indic `٠`–`٩` (`U+0660`–`U+0669`) and Extended Arabic-Indic
   `۰`–`۹` (`U+06F0`–`U+06F9`) digits to ASCII `0`–`9` (`normalize_digits`,
   default on).

Every option can be toggled independently with builder methods such as
`.normalize_alef(false)`, `.strip_diacritics(false)`,
`.normalize_ta_marbuta(true)`, or `.normalize_alef_maksura(true)`. Hamza
carriers `ؤ`, `ئ`, and `ء` are intentionally kept. `offset_from`, `offset_to`,
`position`, and `position_length` are left unchanged, so offsets keep pointing
into the original text, and tokens that become empty (such as a standalone
tatweel or a harakat-only token) are dropped.

### Comparison with Lucene's `ArabicNormalizer`

With the default configuration, `cargo run --example compare_lucene_normalization`
reports 12/14 matches on Lucene's `TestArabicNormalizationFilter` pairs: the
two pairs `بنى → بني` and `فاطمة → فاطمه` are intentionally not applied by
default because `ى` and `ة` are preserved (owner feedback: unifying them can
corrupt meaning). Enabling both opt-in mappings
(`.normalize_ta_marbuta(true).normalize_alef_maksura(true)`) gives 14/14
matches. The remaining differences are intentional project extensions:

| Input | Ours (default) | Lucene | Why |
|---|---|---|---|
| `ٱلْكِتَاب` | `الكتاب` | `ٱلكتاب` | `ٱ` (`U+0671`) → `ا` |
| `هَٰذَا` | `هذا` | `هٰذا` | superscript alef `U+0670` removed |
| `٠١٢٣٤٥٦٧٨٩` / `۰۱۲۳۴۵۶۷۸۹` | `0123456789` | unchanged | Arabic-Indic digits folded to ASCII |
| `Hello` | `hello` | `Hello` | ASCII Latin lowercased |
| `ا` + `U+0654` + `حمد` | `احمد` | unchanged (decomposed) | NFC runs first |
| `بنى` / `فاطمة` | `بنى` / `فاطمة` | `بني` / `فاطمه` | `ى` and `ة` preserved by default; opt-in mappings available |

Both implementations keep `ؤ` (`U+0624`), `ئ` (`U+0626`), and `ء` (`U+0621`).

### Stop-word filtering

`StopWordFilter` runs after normalization and drops whole tokens that match a
stop-word list:

```rust
use tantivy::tokenizer::TextAnalyzer;
use tantivy_arabic_analyzer::{ArabicTokenizer, NormalizationFilter, StopWordFilter};
use tantivy_tokenizer_api::TokenStream;

let mut analyzer = TextAnalyzer::builder(ArabicTokenizer::new())
    .filter(NormalizationFilter::default())
    .filter(StopWordFilter::default())
    .build();
let mut stream = analyzer.token_stream("الكتابُ في المكتبةِ على الطاولةِ");
let mut tokens = Vec::new();
while let Some(token) = stream.next() {
    tokens.push(token.text.clone());
}
assert_eq!(tokens, ["الكتاب", "المكتبة", "الطاولة"]);
```

By default the filter is enabled and uses the embedded 442-word list
`AR_STOPWORDS` from `data/stopwords/default-ar.txt`: the deduplicated union of
88 normalized Lucene entries, 49 curated additions, and the 432-word
normalized ISO list (305 words were ISO-only additions). Matching uses
`HashSet` lookups (O(1) average): the token text is checked literally first,
then a lookup-canonical form (crate-default normalization plus `ى → ي`,
**never** `ة → ه`) is checked. That keeps `على` and `إلى` matching the
normalized list while keeping `مكتبة` and `مكتبه` distinct. Surviving tokens
keep their original offsets, positions, and position lengths.

- `StopWordFilter::default()` / `StopWordFilter::new()`: enabled with
  `AR_STOPWORDS` (442 words, including all ISO words).
- `.with_iso_stopwords(true)`: enable the separate 432-word
  `ISO_AR_STOPWORDS` list from `data/stopwords/iso-ar-normalized.txt` (off by
  default). All its words are already in the default list, so this matters
  when the default list is turned off or replaced.
- `.with_stopwords(["..."])`: replace the configured lists with custom words
  (disables the default and ISO lists).
- `.add_stopwords(["..."])`: add custom words to the configured lists.
- `.with_default_stopwords(false)`: turn off the embedded default list while
  keeping custom words and the ISO setting.
- `.with_enabled(false)`: bypass the filter completely; every token passes.

Try the demo, which prints the paragraph before and after filtering, the number
of removed stop words, and the ISO list on its own:

```bash
cargo run --example stopwords_demo
```

Try it in the terminal with the test CLI:

```bash
# Interactive mode: type a sentence and press Enter (:q to quit)
cargo run -p tantivy-arabic-cli

# Or pass a sentence directly
cargo run -p tantivy-arabic-cli -- "الكتابُ في المكتبةِ"
```

Compare the tokenizer's output with Tantivy's `SimpleTokenizer`, print the
normalization table of 20 words, compare normalization with Lucene's
`ArabicNormalizer`, or run the stop-word demo:

```bash
cargo run --example compare_simple_tokenizer
cargo run --example normalize_demo
cargo run --example compare_lucene_normalization
cargo run --example stopwords_demo
```

## Planned scope (v0.1.0)

- Light stemming modeled on Lucene's Arabic stemmer, plus optional Snowball
  stemming behind the `snowball` feature.
- `ArabicAnalyzer` with a builder, presets, and one-line Tantivy registration.

## Repository layout

- `src/` — Rust crate (`tokenizer.rs`, `normalize.rs`, and `stopwords.rs`
  available at this stage).
- `cli/` — interactive CLI for trying the tokenizer (`cargo run -p tantivy-arabic-cli`). See [`cli/README.md`](cli/README.md).
- `examples/` — runnable examples (tokenizer comparison, normalization demo,
  Lucene normalization comparison, stop-word demo).
- `tests/` — integration tests, including golden tokenizer and normalization
  vectors and stop-word position/data checks.
- `data/` — verified Arabic data package: stop-word lists, normalization and
  tokenizer tables, golden test vectors, evaluation corpus, SQLite mirror,
  licenses, and build/validation scripts. See [`data/README.md`](data/README.md).

## Data package checks

```bash
python -X utf8 data/tools/build_data.py
python -X utf8 data/tools/validate_data.py
```

The first command must print `ALL VALIDATIONS PASSED`, and the second must
print `DATA PACKAGE VALID`.

## License

Licensed under either of

- [Apache License, Version 2.0](LICENSE-APACHE)
- [MIT license](LICENSE-MIT)

at your option.
