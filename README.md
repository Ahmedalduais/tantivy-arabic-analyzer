# tantivy-arabic-analyzer

Arabic language support for [Tantivy](https://github.com/quickwit-oss/tantivy):
tokenizer, normalization, stop words, and stemming.

> **Status:** early development (v0.0.1). `ArabicTokenizer` and the diacritics /
> tatweel stage of `NormalizationFilter` are implemented. Letter unifications
> and NFC, stop-word filtering, stemming, `ArabicAnalyzer`, and the optional
> Snowball stemmer are planned for v0.1.0. The crate has not been published to
> crates.io.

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
let mut stream = analyzer.token_stream("الكتابُ في المكتبةِ");
let mut tokens = Vec::new();
while let Some(token) = stream.next() {
    tokens.push(token.text.clone());
}
assert_eq!(tokens, ["الكتاب", "في", "المكتبة"]);
```

`NormalizationFilter` removes Arabic diacritics (`U+064B`–`U+0652`, including
the superscript alef `U+0670`) and tatweel (`U+0640`) from each token.
`offset_from`, `offset_to`, `position`, and `position_length` are left
unchanged, so offsets keep pointing into the original text, and tokens that
become empty (such as a standalone tatweel or a harakat-only token) are
dropped. Both steps are enabled by default and can be toggled independently
with `.strip_diacritics(false)` and `.strip_tatweel(false)`.

Try it in the terminal with the test CLI:

```bash
# Interactive mode: type a sentence and press Enter (:q to quit)
cargo run -p tantivy-arabic-cli

# Or pass a sentence directly
cargo run -p tantivy-arabic-cli -- "الكتابُ في المكتبةِ"
```

Compare the tokenizer's output with Tantivy's `SimpleTokenizer`, or print the
normalization table of 20 words:

```bash
cargo run --example compare_simple_tokenizer
cargo run --example normalize_demo
```

## Planned scope (v0.1.0)

- Normalization: per-token NFC recomposition, alef / ta marbuta / alef maksura
  unification, Arabic-Indic digit folding, and Latin lowercasing. Every
  normalization step is configurable.
- Stop-word filtering with a built-in default list (137 entries) and custom
  lists.
- Light stemming modeled on Lucene's Arabic stemmer, plus optional Snowball
  stemming behind the `snowball` feature.
- `ArabicAnalyzer` with a builder, presets, and one-line Tantivy registration.

## Repository layout

- `src/` — Rust crate (`tokenizer.rs` and `normalize.rs` available at this stage).
- `cli/` — interactive CLI for trying the tokenizer (`cargo run -p tantivy-arabic-cli`). See [`cli/README.md`](cli/README.md).
- `examples/` — runnable examples (tokenizer comparison, normalization demo).
- `tests/` — integration tests, including golden tokenizer and normalization vectors.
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
