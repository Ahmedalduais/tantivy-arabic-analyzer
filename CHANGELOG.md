# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.1.0] - 2026-12-25

### Added

- Published release (S15): `tantivy-arabic-analyzer` 0.1.0 released on
  crates.io with docs.rs built using all features, followed by a clean
  consumer project check and community outreach.
- Strict CI and release hardening (S14): `.github/workflows/ci.yml` now runs,
  on both `stable` and MSRV `1.88.0`, `cargo fmt --check`, clippy (default and
  all features), `--no-default-features` and `--features snowball` builds,
  tests with default, no-default, and all features, and rustdoc with
  `RUSTDOCFLAGS="-D warnings"` (default and all features); the data package
  validation job remains. Added nightly-only `cargo-fuzz` targets under `fuzz/`
  (`analyze` for the full analyzer across presets and custom configurations,
  `normalize` for the tokenizer + normalization stage) checking no-panic,
  non-empty tokens, valid UTF-8 offsets, strictly increasing positions,
  non-overlap, and exact mapping of surviving tokens to raw tokenizer tokens.
  Added `.github/workflows/fuzz.yml`, scheduled nightly at 02:17 UTC plus
  manual `workflow_dispatch` (120 seconds per target, crash artifacts
  uploaded), intentionally outside the per-push CI. Tagged `v0.1.0` and
  verified `cargo publish --dry-run`. Recorded an optional local test-coverage
  report (`cargo llvm-cov --workspace --all-features --summary-only`): 96.70%
  of lines workspace-wide and 97.87% for the library `src/`.
- Documentation and packaging (S13): a complete `README.md` covering the
  problem, the analyzer pipeline, installation and a copy-paste quick start,
  usage, configuration and presets, Tantivy search integration, tokenizer and
  normalization contracts, comparison with Lucene, performance and memory
  results, quality evaluation, data sources and licenses, and
  acknowledgements. Rustdoc examples were added for every public item,
  including configuration fields, and `#![deny(missing_docs)]` now guards the
  public API. `Cargo.toml` carries the final 0.1.0 description, `documentation`
  link, keywords, categories, and package excludes.
- `ArabicAnalyzer`, `ArabicAnalyzerBuilder`, and `ArabicAnalyzerConfig`: an
  assembled analyzer that chains `ArabicTokenizer → NormalizationFilter →
  StopWordFilter → StemmerFilter`. `ArabicAnalyzerConfig` is the primary
  interface (public fields, `Default`, and presets) passed directly to
  `ArabicAnalyzer::new(config)`; `ArabicAnalyzerBuilder` remains an optional
  chainable layer. The analyzer implements Tantivy's `Tokenizer`, implements
  `Clone + Send + Sync + 'static`, and registers in one line with
  `index.tokenizers().register("arabic", analyzer)`. Presets:
  `arabic_search()` (the default; all seven normalization options including
  `ة → ه` and `ى → ي`, the 442-word default stop list, light stemmer),
  `lucene_compatible()` (same normalization and stemming with the 88-word
  normalized Lucene stop list, exported as `LUCENE_AR_STOPWORDS`), and
  `minimal()` (tokenization only, with no NFC, normalization, stop words, or
  stemming). The builder can toggle each stage and option and accepts custom
  stop-word lists and `StemmerKind` (including `Snowball` with the `snowball`
  feature). All 44 rows of `data/golden/analyzer.tsv` and the analyzer rows of
  `data/golden/edge_cases.tsv` pass for their presets; see
  `examples/basic.rs`.
- `ArabicTokenizer`, an Arabic-aware Tantivy tokenizer that keeps diacritics,
  tatweel, letters, and digits inside tokens and reports byte offsets.
- `NormalizationFilter`, a Tantivy token filter that applies NFC, removes Arabic
  diacritics (`U+064B`–`U+0652`, `U+0670`) and tatweel (`U+0640`), and unifies
  alef forms (`آ أ إ ٱ`), Arabic-Indic digits, and ASCII Latin case. Ta marbuta
  (`ة`) and alef maksura (`ى`) are preserved by default because unifying them
  can corrupt meaning; both mappings are opt-in options. Hamza carriers
  (`ؤ ئ ء`) are kept. Original byte offsets and positions are kept; tokens that
  become empty are dropped. Every step is configurable except NFC, which always
  runs first. See `compare_lucene_normalization` for the documented differences
  from Lucene's `ArabicNormalizer` (12/14 pairs match by default; 14/14 with
  both `ة` and `ى` mappings enabled; U+0671, U+0670, digits, Latin case, and
  NFC are documented extensions).
- `StopWordFilter`, a Tantivy token filter that drops whole stop-word tokens
  after normalization using O(1) `HashSet` lookups. The embedded default list
  `AR_STOPWORDS` has 442 normalized words from `data/stopwords/default-ar.txt`:
  the deduplicated union of 88 normalized Lucene entries, 49 curated
  additions, and 432 normalized ISO entries (305 ISO-only words were added to
  the default list at the owner's request). The standalone 432-word
  `ISO_AR_STOPWORDS` list is also exported and can be enabled separately when
  the default list is off or replaced. Builder options cover custom
  replacement (`with_stopwords`), additions (`add_stopwords`), default/ISO
  toggles, and disabling the filter completely. Lookup canonicalization adds
  `ى → ي` for list compatibility without unifying `ة`, and surviving tokens
  keep their offsets and positions. See `examples/stopwords_demo.rs`.
- `StemmerFilter` and `light_stem`, a light Arabic stemmer that is a literal
  translation of Apache Lucene's `ArabicStemmer` (Apache-2.0): one prefix pass
  (`ال`, `وال`, `بال`, `كال`, `فال`, `لل`, `و`; first match only; bare
  `ب`/`ك`/`ف` excluded) followed by one suffix scan (`ها`, `ان`, `ات`, `ون`,
  `ين`, `يه`, `ية`, `ه`, `ة`, `ي`; multiple suffixes may be removed in the same
  scan), with Lucene's character-length rules (at least two characters always
  survive; `و` needs 4 characters). The tables are exported as
  `LIGHT_PREFIXES` and `LIGHT_SUFFIXES`. Tokens that do not match pass through
  unchanged, no token is dropped, and offsets and positions are preserved. The
  stemmer is intentionally not idempotent (`وبالكتاب` → `بالكتاب` in one pass,
  matching Lucene). All 49 rows of `data/golden/stemming.tsv` (21 Lucene + 28
  project) and all 44 rows of `data/golden/analyzer.tsv` pass; see
  `examples/stemming_demo.rs` (40-word table with a Lucene comparison column).
- Optional Arabic Snowball stemming behind the off-by-default `snowball`
  feature (`StemmerKind::{Light, Snowball}`, `StemmerFilter::with_kind`, and
  `snowball_stem`). The feature enables the optional `tantivy-stemmers = "0.4"`
  dependency with default features off and only `arabic` enabled (BSD-3-Clause);
  default builds and `cargo tree` are unchanged. `StemmerKind::Light` stays the
  default and keeps all S5 behavior. Snowball is more aggressive and improves
  recall at the cost of precision (for example `كتبوا → كتب` but also
  `برمجة → رمج`); it never drops tokens and preserves offsets and positions.
  No GPLv3+ `snowball-data` fixtures are included; see
  `examples/snowball_demo.rs` (15-word Light vs Snowball comparison).
- Real Tantivy 0.27 indexing and `QueryParser` search:
  `tests/tantivy_integration.rs` builds a temporary on-disk index with text
  fields whose tokenizer is `"arabic"`, registers
  `ArabicAnalyzer::new(ArabicAnalyzerConfig::default())`, verifies that
  indexing and query parsing use the same registered chain, and runs the S8
  acceptance gates on a 10-document slice of `data/eval/corpus.tsv` plus a
  reference document (`والكتابُ في المكتبةِ القديمة.`): `احمد` matches
  `أحمد`, `مكتبه` matches `المكتبة`, `كتاب` matches `والكتابُ`, `كِتَاب`
  matches `كتاب`, stop-word-only queries (`في`, `من`, `على`, `في من على`)
  return zero documents, `زرافة` returns no false positives, BM25 `TopDocs`
  ranks more relevant documents first with decreasing finite scores, and all
  25 queries in `data/eval/queries.tsv` return exactly the document sets in
  `data/eval/qrels.tsv` (23 positive, 1 stop-word-only, 1 negative).
  `examples/search.rs` (`cargo run --example search`) indexes all 40 corpus
  documents in a temporary directory, prints a query → expected → actual BM25
  table (25/25 exact matches), and accepts a custom query argument
  (`cargo run --example search -- "الكتاب في المكتبة"`). Single stop words
  parse to Tantivy's empty query (zero hits), while several stop words are
  rejected by the strict `QueryParser` as `AllButQueryForbidden` (the lenient
  parser would match all documents), so the test and example helpers return
  zero hits whenever the registered analyzer removes every token. Added
  `tempfile = "3"` as a dev-dependency.
- Edge-case hardening and property tests (`tests/edge_cases.rs`, dev-dependency
  `proptest = "1"`): a 39-case boundary table (empty input, whitespace,
  diacritics only, tatweel only, emoji, symbols, ZWJ/ZWNJ, Arabic/Latin digits,
  mixed Arabic/English, a 10k-character word, repeated punctuation,
  leading/trailing diacritics, newlines/tabs), all 36 rows of
  `data/golden/edge_cases.tsv` verified literally across tokenizer, normalize,
  and analyzer stages, and `proptest` properties with 1024 generated cases each
  (no panic on arbitrary Unicode, valid offsets/positions with exact raw-token
  mapping for every preset, normalization idempotence). The Unicode encoding
  policy is documented in the README and rustdoc: NFC UTF-8 input, NFC once
  per token, no NFKC/NFKD (compatibility forms such as `U+FDF2`, `U+00B2`, and
  `U+00BD` are left unchanged), with two documented NFC-once idempotence
  boundaries (conflicting combining hamza marks; kept harakat reordered after
  tatweel removal) and the intentional non-idempotence of stemming. A
  documented manual review of the critical transformation paths (`tokenize`,
  `normalize_into`/`fold_digit`, stop-word lookup, `light_stem_range`, and the
  Snowball wrapper) found no `unwrap()`, `expect()`, `panic!`, or unchecked
  slicing in non-test library code, and the crate keeps
  `#![forbid(unsafe_code)]`.
- Configuration guide and developer experience (S10): a dedicated README
  section with the full field table for `ArabicAnalyzerConfig` (all seven
  normalization options, the `normalize` stage switch, and the standalone
  `NormalizationFilter::default()` contrast), before/after word examples and
  disable behavior for every option, scenario configurations (general search,
  Lucene parity, minimal, precision-first, keep stop words), the 8-combination
  stage matrix on `والكتابُ في المكتبةِ`, and `examples/configuration.rs` which
  prints the option table plus two differently configured analyzers.
  `tests/configuration.rs` (13 tests) verifies all eight stage combinations
  (one test per cell of the matrix), `Default` equals `arabic_search`, `From<ArabicAnalyzerConfig>` conversions to
  `ArabicAnalyzer` and `ArabicAnalyzerBuilder`, each option disabled both
  individually on its word and alone against the matching rows of
  `data/golden/normalization.tsv`, and all 43 golden normalization rows through
  the analyzer config path. The `ArabicAnalyzerConfig` rustdoc now documents
  each field's effect and includes an executable doctest covering every option
  and disable case (mirroring the README tables).
- Quality evaluation (S11): `tests/evaluation.rs` implements the protocol in
  `data/eval/README.md` with two temporary Tantivy 0.27 indexes over all 40
  corpus documents (`title + " " + body` in one `content` field), 25 queries
  through `QueryParser` and BM25 top-5, and mean `Recall@5` over the 23
  positive queries against `data/eval/qrels.tsv`. `arabic_search`
  (`ArabicAnalyzerConfig::default()`) scores **Recall@5 = 1.0000** (23/23
  queries perfect; gate ≥ 0.90), while Tantivy's `default` tokenizer
  (`SimpleTokenizer` on raw text) scores **0.0000** (0/23; gate < 0.50). The
  suite also verifies `q24` (stop-word-only query analyzes to zero tokens and
  returns zero hits), `q25` (negative query returns zero hits), and the
  corpus/query/qrels shape (40 documents in 12 categories, 25 queries: 23
  positive + 2 negative, 25 qrels). `data/eval/report.md` records the
  per-query table, the feature-based explanation of all 23 baseline failures,
  and the distinction between the actual measured baseline (0.0000) and the
  builder's upper-bound estimate (0.000). The report is tracked by the data
  package manifest (`build_data.py` + `validate_data.py` still pass).
- `arabic-cli` (`cli/` workspace member, run with `cargo run -p tantivy-arabic-cli`):
  interactive and one-shot tokenizer test console showing tokens, positions,
  and byte offsets.
- Benchmarks and performance (S12; revision 2026-12-24 after owner review): Criterion 0.5.1 benchmarks
  (`benches/analyze_bench.rs`, `benches/index_bench.rs`,
  `benches/memory_bench.rs`, dev-dependency `criterion = "0.5.1"` with
  `cargo_bench_support` only and `harness = false`, shared TSV loaders and
  Tantivy index helpers in `benches/common/`). Analysis benchmarks run
  10,000-word unvocalized and fully vocalized batches from
  `data/eval/corpus.tsv` through the default `arabic_search` analyzer plus
  1k/2k/5k/20k scaling points (throughput in input words/sec); indexing
  benchmarks build 40-document on-disk and 40/400/4,000-document in-memory
  Tantivy 0.27 indexes; queries run a primary 1,000-query batch on the
  4,000-document in-memory index and a diagnostic 100-query batch on the
  40-document index with BM25 top-5; `memory_bench` counts heap allocation
  requests, requested bytes, peak live bytes, and retained bytes with a
  counting global allocator and reports auxiliary process peak RSS for
  indexing. `benches/README.md` (Arabic) records the machine, versions,
  methodology (5 alternating rounds for analysis/scaling and 7 for
  indexing/query; median of per-run Criterion means, raw per-round values in
  `benches/data/s12_measurements.json`, schema `s12-benchmarks-v2`), memory
  results, noise caveats, and reproduce commands. `benches/render_chart.py`
  (Python standard library only) reads the JSON and generates
  `benches/charts/throughput.svg`, a self-contained white-background SVG with
  smooth PCHIP cubic curves of unvocalized throughput versus input size (before
  vs after), min-max range bars across rounds, a 200k words/sec target line, and
  stat cards; it is embedded in `README.md` and `benches/README.md`. Primary
  results: 10k unvocalized 903k → 1.19M words/sec (+31.8%, faster in 5/5
  rounds), 10k vocalized 563k → 782k (+38.8%), 4,000-doc in-memory index 53.59
  → 44.98 ms (−16.1%, faster in 7/7 rounds), comfortably above the ≥ 200k
  words/sec target; analysis allocation requests fell 3,156 → 528 (−83.3%)
  unvocalized and 3,336 → 556 vocalized, while 4,000-doc index allocation
  requests fell 86,183 → 47,385 (−45.0%) with unchanged peak/retained memory.
  Query deltas (primary +4.6%, diagnostic +19.8%) remain within cross-round
  noise and are reported as inconclusive.

### Changed

- Packaging (S14): `fuzz/` is excluded from the Cargo workspace and from the
  published package, so `cargo package` and `cargo publish` never include fuzz
  targets or their lockfile.
- Release metadata (S13): bumped the crate and test CLI to version `0.1.0`
  and excluded repository-only files (`.github`, `.gitignore`,
  `rust-toolchain.toml`, `rustfmt.toml`) from the published package. No
  runtime behavior changed.
- Performance (S12): behavior-preserving fast paths in `NormalizationFilter`
  (`src/normalize.rs`: `may_change` returns tokens unchanged when they are
  non-empty, NFC, and no enabled option can alter them) and `StopWordFilter`
  (`src/stopwords.rs`: `lookup_may_change` skips the second lookup
  normalization for tokens already canonical for lookup), plus
  `ArabicAnalyzer::build_pipeline` (`src/analyzer.rs`) now composes the
  concrete filter chain and boxes it once instead of boxing every stage.
  Measured with 5 alternating analysis rounds and 7 indexing/query rounds on the
  same machine: unvocalized 10k analysis 902,848 → 1,189,887 words/sec
  (+31.8%, faster in 5/5 rounds), vocalized 10k analysis 563,004 → 781,568
  words/sec (+38.8%), and the 4,000-document in-memory index 53.59 → 44.98 ms
  (−16.1%, faster in 7/7 rounds). Small index builds and both query batches
  (1,000 queries / 4,000 docs and 100 queries / 40 docs) were noise-dominated
  and are documented without a claimed delta. No public API, analysis output, or
  dependency changed; analysis allocation requests dropped by 83.3% (one
  token-stream allocation per document after optimization).

## [0.0.1] - 2026-12-22

### Added

- Initial project scaffolding: Cargo package, CI workflow, license files, and
  the verified Arabic data package under `data/`.
