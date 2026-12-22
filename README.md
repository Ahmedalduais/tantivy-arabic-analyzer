# tantivy-arabic-analyzer

Arabic language support for [Tantivy](https://github.com/quickwit-oss/tantivy):
tokenizer, normalization, stop words, and stemming.

> **Status:** early development (scaffolding, v0.0.1). The analyzer API is not
> implemented yet, and the crate has not been published to crates.io.

## Planned scope (v0.1.0)

- `ArabicTokenizer`: Arabic-aware tokenization that keeps diacritics, tatweel,
  and Arabic-Indic digits inside tokens.
- Normalization: per-token NFC, diacritics and tatweel removal, alef / ta
  marbuta / alef maksura unification, Arabic-Indic digit folding, and Latin
  lowercasing. Every normalization step is configurable.
- Stop-word filtering with a built-in default list (137 entries) and custom
  lists.
- Light stemming modeled on Lucene's Arabic stemmer, plus optional Snowball
  stemming behind the `snowball` feature.
- `ArabicAnalyzer` with a builder, presets, and one-line Tantivy registration.

## Repository layout

- `src/` — Rust crate (placeholder at this stage).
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
