# tantivy-arabic-analyzer

[![CI](https://github.com/Ahmedalduais/tantivy-arabic-analyzer/actions/workflows/ci.yml/badge.svg)](https://github.com/Ahmedalduais/tantivy-arabic-analyzer/actions/workflows/ci.yml)
[![Crates.io](https://img.shields.io/crates/v/tantivy-arabic-analyzer.svg)](https://crates.io/crates/tantivy-arabic-analyzer)
[![docs.rs](https://docs.rs/tantivy-arabic-analyzer/badge.svg)](https://docs.rs/tantivy-arabic-analyzer)

Arabic language support for [Tantivy](https://github.com/quickwit-oss/tantivy):
tokenizer, normalization, stop words, and stemming.

> **Status:** v0.1.0 is published on
> [crates.io](https://crates.io/crates/tantivy-arabic-analyzer) and
> [docs.rs](https://docs.rs/tantivy-arabic-analyzer) (S15, 2026-12-25).
> `ArabicAnalyzer`
> (config, presets, optional builder, and Tantivy
> registration), `ArabicTokenizer`, `NormalizationFilter`, `StopWordFilter`, and
> `StemmerFilter` (light stemming by default, plus optional Snowball stemming
> behind the `snowball` feature) are implemented and documented with runnable
> examples on every public item. Real Tantivy 0.27 indexing and `QueryParser`
> search are covered by `tests/tantivy_integration.rs` and `examples/search.rs`;
> edge-case hardening, the Unicode encoding policy, and `proptest` properties by
> `tests/edge_cases.rs`; configuration by the Configuration section below,
> `tests/configuration.rs`, and the `ArabicAnalyzerConfig` doctest; and quality
> evaluation by `tests/evaluation.rs` and `data/eval/report.md`
> (`arabic_search` Recall@5 = 1.0000 vs 0.0000 for Tantivy's default analyzer).
> Benchmarks, the optimization pass, a memory-footprint probe, and the
> performance chart are in [`benches/`](benches/README.md) (the default analyzer
> sustains 1.19M words/sec on unvocalized and 782k words/sec on vocalized
> 10,000-word batches; target ≥ 200k; analysis allocation requests −83%).
> Strict CI on stable and MSRV 1.88.0 (fmt, clippy, default/no-default/
> all-features tests, `--features snowball` build, docs with `-D warnings`,
> data package validation), nightly-only `cargo-fuzz` targets in
> [`fuzz/`](fuzz/README.md), and the `v0.1.0` tag complete the release. The
> crate is published on crates.io and documented on docs.rs; feedback is
> welcome via GitHub Issues.

## The problem

Tantivy ships no Arabic analyzer: its default tokenizer is language-agnostic
and keeps diacritics, hamza forms, ta marbuta, alef maksura, attached prefixes,
and stop words as raw token text. In practice a user who types «مكتبه» does not
find «المكتبة», «احمد» does not find «أحمد», «كتاب» does not find «والكتابُ»,
and vocalized text such as «كِتَاب» does not match plain «كتاب». Building a
correct Arabic chain means getting tokenization, Unicode normalization,
stop-word matching order, and stemming to agree on both indexing and query
paths.

## How it works

```text
raw Arabic text
      │
      ▼
ArabicTokenizer ──► NormalizationFilter ──► StopWordFilter ──► StemmerFilter
keeps diacritics    NFC, diacritics/tatweel  442 default words   light (default) or
inside tokens       alef/ة/ى opt-in, digits  (or custom/ISO)     Snowball (feature)
      │
      ▼
final tokens (the exact same chain is used for indexing and queries)
```

| Situation | Tantivy `default` | `tantivy-arabic-analyzer` (`arabic_search`) |
|---|---|---|
| Query `مكتبه` against document `المكتبة` | no match | match (`مكتب`) |
| Query `احمد` against document `أحمد` | no match | match (`احمد`) |
| Query `كتاب` against document `والكتابُ` | no match | match (`كتاب`) |
| `والكتابُ في المكتبةِ` analyzed | no Arabic normalization, stop words, or stemming | `كتاب`, `مكتب` |

The same chain is registered once under a tokenizer name (`"arabic"`) and used
by Tantivy's `IndexWriter` and `QueryParser`. See
[Usage](#usage) and [Searching with Tantivy](#searching-with-tantivy) for the
full API. On the bundled 25-query evaluation set, `arabic_search` reaches
Recall@5 = 1.0000 (23/23 positive queries) while Tantivy's default analyzer
scores 0.0000.

## Installation

The crate requires Rust 1.88 or newer (edition 2024). Add it together with
Tantivy using Cargo:

```bash
cargo add tantivy tantivy-arabic-analyzer
```

Or edit `Cargo.toml` directly:

```toml
[dependencies]
tantivy = "0.27"
tantivy-arabic-analyzer = "0.1"
```

To enable the optional, off-by-default Snowball stemmer as well:

```toml
[dependencies]
tantivy-arabic-analyzer = { version = "0.1", features = ["snowball"] }
```

## Quick start

Create a binary crate (`cargo new arabic-demo && cd arabic-demo`), add the
dependencies shown in [Installation](#installation), and paste this complete
program into `src/main.rs`. It indexes one Arabic sentence and searches for
`مكتبه`, which matches `المكتبة` through normalization and stemming:

```rust
use tantivy::collector::TopDocs;
use tantivy::query::QueryParser;
use tantivy::schema::{IndexRecordOption, Schema, TantivyDocument, TextFieldIndexing, TextOptions};
use tantivy::Index;
use tantivy_arabic_analyzer::{ArabicAnalyzer, ArabicAnalyzerConfig};

fn main() -> tantivy::Result<()> {
    // 1. Define a text field that uses the Arabic analyzer ("arabic").
    let mut schema_builder = Schema::builder();
    let body = schema_builder.add_text_field(
        "body",
        TextOptions::default().set_indexing_options(
            TextFieldIndexing::default()
                .set_tokenizer("arabic")
                .set_index_option(IndexRecordOption::WithFreqsAndPositions),
        ),
    );
    let index = Index::create_in_ram(schema_builder.build());

    // 2. Register the analyzer BEFORE creating a QueryParser.
    index.tokenizers().register(
        "arabic",
        ArabicAnalyzer::new(ArabicAnalyzerConfig::default()),
    );

    // 3. Index a document.
    let mut writer = index.writer::<TantivyDocument>(50_000_000)?;
    let mut doc = TantivyDocument::new();
    doc.add_text(body, "والكتابُ في المكتبةِ");
    writer.add_document(doc)?;
    writer.commit()?;

    // 4. Search: "مكتبه" finds "المكتبة" thanks to normalization + stemming.
    let reader = index.reader()?;
    let searcher = reader.searcher();
    let parser = QueryParser::for_index(&index, vec![body]);
    let query = parser.parse_query("مكتبه")?;
    let hits = searcher.search(&query, &TopDocs::with_limit(10).order_by_score())?;
    assert_eq!(hits.len(), 1);
    println!("Found {} hit(s) for \"مكتبه\"", hits.len());
    Ok(())
}
```

Running it prints `Found 1 hit(s) for "مكتبه"`. More examples are in
[`examples/`](examples/) (`cargo run --example basic`, `--example search`, and
others) and in the sections below.

## Performance

![Arabic analysis throughput before and after optimization: white-background chart with smooth curves, min–max range bars, and stat cards](benches/charts/throughput.svg)

The Criterion benchmarks in `benches/` measure the default `arabic_search`
preset on workloads derived from the 40-document evaluation corpus: 10,000-word
batches for analysis (unvocalized prose and fully vocalized text, reported in
input words per second), 40-document on-disk and 40/400/4,000-document
in-memory Tantivy 0.27 indexes, a primary 1,000-query batch on the
4,000-document index, a diagnostic 100-query batch on the 40-document index,
and a deterministic heap-allocation probe (`benches/memory_bench.rs`). Because
the test laptop is shared with ordinary desktop work, before/after figures are
the median of alternating Criterion runs of the unoptimized (`f8e6491`) and
optimized binaries built from identical bench sources: **5 rounds** for
analysis/scaling and **7 rounds** for indexing/query; raw per-round values are
in [`benches/data/s12_measurements.json`](benches/data/s12_measurements.json).
The bars in the chart span the minimum–maximum throughput across those rounds.

| Benchmark | Before | After | Change |
|---|---:|---:|---:|
| Analyze 10,000 unvocalized words | 11.08 ms (903k words/s; range 769k–939k) | 8.40 ms (**1.19M words/s**; range 1.12M–1.22M) | +31.8% throughput (faster in 5/5 rounds) |
| Analyze 10,000 vocalized words | 17.76 ms (563k words/s; range 486k–641k) | 12.79 ms (**782k words/s**; range 737k–808k) | +38.8% throughput (5/5 rounds) |
| Build a 4,000-document in-memory index | 53.59 ms (74.6k docs/s; range 51.27–58.44 ms) | 44.98 ms (**88.9k docs/s**; range 43.63–48.28 ms) | −16.1% time (faster in 7/7 rounds) |
| Build a 40-document on-disk index | 137.94 ms | 136.77 ms | −0.9% (noise; ranges overlap) |
| 1,000 queries on 4,000-doc index (primary) | 36.55 ms (36.5 µs/query; range 31.66–45.52 ms) | 34.94 ms (34.9 µs/query; range 24.67–46.03 ms) | inconclusive (+4.6%; ranges overlap) |
| 100 queries on 40-doc index (diagnostic) | 2.32 ms (23.2 µs/query; range 1.90–3.53 ms) | 1.93 ms (19.3 µs/query; range 1.62–3.06 ms) | inconclusive (ranges overlap) |

The analysis target of **≥ 200,000 words/sec** is met by a wide margin: about
5.9× the target on unvocalized prose and 3.9× on fully vocalized text at 10,000
words. Measured median throughput stays between 1.16M and 1.21M words/sec from
1,000 to 20,000 unvocalized words (733k–930k before), and every one of the five
alternating rounds is faster after optimization at every analysis size; the
after/before throughput ranges do not overlap.

**Memory footprint** (`cargo bench --bench memory_bench`, deterministic
counting allocator after a warm-up batch): for a 10,000-word unvocalized
analysis batch, allocation requests fall from **3,156 to 528** (−83.3%),
requested bytes from **98.9 KB to 54.9 KB** (−44.5%), and peak live bytes from
**184 B to 104 B**; for vocalized text they fall from **3,336 to 556**
allocations, **104.5 KB to 57.8 KB**, and **176 B to 104 B**. After
optimization there is exactly one heap allocation per document (one boxed
token stream) versus about six before. For the 4,000-document in-memory index,
allocation requests drop from **86,183 to 47,385** (−45.0%) and requested bytes
from **67.17 MB to 66.57 MB** (−0.9%), while peak live bytes (~50.2 MB,
dominated by Tantivy's 50 MiB writer budget), retained index memory (~345 KB),
and process peak RSS (~30.3–30.5 MB, auxiliary) are unchanged within noise.

The optimization is behavior-preserving and adds no dependency: fast paths in
`NormalizationFilter` (`src/normalize.rs`) and `StopWordFilter`
(`src/stopwords.rs`) skip no-op normalization and the second lookup
canonicalization pass, and `ArabicAnalyzer::build_pipeline` (`src/analyzer.rs`)
composes the concrete filter chain and boxes it once. Golden vectors,
configuration and edge-case suites, and quality evaluation
(`Recall@5 = 1.0000`) remain green.

```bash
cargo bench                             # analyze + index + memory benches
cargo bench --bench analyze_bench       # analysis throughput
cargo bench --bench index_bench         # indexing + query batches
cargo bench --bench memory_bench        # allocation counts + indexing peak RSS
python -X utf8 benches/render_chart.py  # regenerate the SVG from the JSON data
```

Full methodology, machine details, scaling results, memory tables, noise
caveats, and optimization notes are in [`benches/README.md`](benches/README.md).
The chart is generated from the recorded JSON by
[`benches/render_chart.py`](benches/render_chart.py) (Python standard library
only).

## Usage

The recommended entry point is `ArabicAnalyzer`, which chains
`ArabicTokenizer → NormalizationFilter → StopWordFilter → StemmerFilter`.
`ArabicAnalyzerConfig` is the primary interface: it is a public struct with
`Default`, presets, and public fields, and is passed directly to
`ArabicAnalyzer::new(config)`. `ArabicAnalyzerBuilder` is an optional chainable
alternative. The default `ArabicAnalyzer::default()` uses the `arabic_search`
preset:

```rust
use tantivy_arabic_analyzer::ArabicAnalyzer;
use tantivy_tokenizer_api::TokenStream;

let mut analyzer = ArabicAnalyzer::default(); // arabic_search preset
let tokens = {
    let mut stream = analyzer.token_stream("والكتابُ في المكتبةِ");
    let mut tokens = Vec::new();
    while let Some(token) = stream.next() {
        tokens.push(token.text.clone());
    }
    tokens
};
assert_eq!(tokens, ["كتاب", "مكتب"]);
```

The default is the `arabic_search` preset: the normalization stage with all
seven options enabled (including the `ة → ه` and `ى → ي` mappings, matching the
data-package reference configuration), the embedded 442-word stop list, and the
light stemmer. Two more presets are available:

| Preset | Config constructor | Normalization | Stop words | Stemming |
|---|---|---|---|---|
| `ArabicAnalyzer::arabic_search()` / `default()` | `ArabicAnalyzerConfig::arabic_search()` / `default()` | all seven options | 442 default words | light |
| `ArabicAnalyzer::lucene_compatible()` | `ArabicAnalyzerConfig::lucene_compatible()` | all seven options | 88 normalized Lucene words | light |
| `ArabicAnalyzer::minimal()` | `ArabicAnalyzerConfig::minimal()` | disabled (no NFC either) | disabled | disabled |

Build from a config or customize with the optional builder:

```rust
use tantivy_arabic_analyzer::{ArabicAnalyzer, ArabicAnalyzerConfig, StemmerKind};

let analyzer = ArabicAnalyzer::new(ArabicAnalyzerConfig::lucene_compatible());

let custom = ArabicAnalyzer::builder()
    .normalize_ta_marbuta(false)
    .normalize_alef_maksura(false)
    .with_default_stopwords(false)
    .with_stemmer(StemmerKind::Light)
    .build();
```

`ArabicAnalyzer` implements Tantivy's `Tokenizer` and is
`Clone + Send + Sync + 'static`. Register it under a name and select that name
in the field's text options:

```rust
use tantivy::schema::{Schema, TextFieldIndexing, TextOptions};
use tantivy::Index;
use tantivy_arabic_analyzer::ArabicAnalyzer;

let mut schema_builder = Schema::builder();
let _text = schema_builder.add_text_field(
    "text",
    TextOptions::default()
        .set_indexing_options(TextFieldIndexing::default().set_tokenizer("arabic")),
);
let index = Index::create_in_ram(schema_builder.build());
index.tokenizers().register("arabic", ArabicAnalyzer::default());
```

Run the example to see the reference sentence after each stage and under each
preset:

```bash
cargo run --example basic
```

### Configuration and presets

`ArabicAnalyzerConfig` is the primary configuration interface: a public struct
with documented fields, a documented `Default` equal to
`ArabicAnalyzerConfig::arabic_search()`, three presets, and standard
conversions (`ArabicAnalyzer::new(config)`, `ArabicAnalyzer::from(config)`,
`ArabicAnalyzerBuilder::from(config)`). The normalization stage has a master
switch, `normalize`, plus seven independent option flags. The `arabic_search`
and `lucene_compatible` presets enable all seven, including the two
meaning-sensitive mappings `ة → ه` and `ى → ي` (matching the data-package
reference configuration). The standalone `NormalizationFilter::default()`
keeps those two mappings off; see [Tokenizer](#tokenizer).

| Field | `arabic_search` / `default()` | `NormalizationFilter::default()` | Effect | Example (enabled → disabled) |
|---|---|---|---|---|
| `normalize` (stage switch) | `true` | — (filter always runs) | Runs NFC and the seven options; `false` skips the whole normalization stage | `أحمد` → `احمد`; disabled keeps `أحمد` |
| `strip_diacritics` | `true` | `true` | Removes `U+064B`–`U+0652` and the superscript alef `U+0670` | `كِتَاب` → `كتاب`; disabled keeps `كِتَاب` (also `هَٰذَا` → `هذا` / `هَٰذَا`) |
| `strip_tatweel` | `true` | `true` | Removes tatweel `U+0640` | `كـــتاب` → `كتاب`; disabled keeps `كـــتاب` |
| `normalize_alef` | `true` | `true` | Maps `آ`, `أ`, `إ`, `ٱ` to `ا` | `أحمد` → `احمد`; disabled keeps `أحمد` |
| `normalize_ta_marbuta` | `true` | `false` | Maps `ة` to `ه` | `مكتبة` → `مكتبه`; disabled keeps `مكتبة` |
| `normalize_alef_maksura` | `true` | `false` | Maps `ى` to `ي` | `مصطفى` → `مصطفي`; disabled keeps `مصطفى` |
| `lowercase_latin` | `true` | `true` | Lowercases ASCII Latin `A`–`Z` | `Hello` → `hello`; disabled keeps `Hello` |
| `normalize_digits` | `true` | `true` | Folds Arabic-Indic `٠`–`٩` and Extended Arabic-Indic `۰`–`۹` digits to ASCII `0`–`9` | `١٢٣` / `۱۲۳` → `123`; disabled keeps `١٢٣` / `۱۲۳` |

`lowercase_latin` and `normalize_digits` are documented project extensions:
Lucene's `ArabicNormalizer` leaves Latin case and Arabic-Indic digits
unchanged (see [Comparison with Lucene's `ArabicNormalizer`](#comparison-with-lucenes-arabicnormalizer)).
The stop-word stage is configured through the `stopwords` field
(`StopWordFilter`), and stemming through `stemmer` (`None` disables stemming).

The options above are mirrored by the doctest on `ArabicAnalyzerConfig` and by
`tests/configuration.rs`. That test also runs all 43 rows of
`data/golden/normalization.tsv` through the analyzer config and verifies each
of the seven options disabled individually. Scenario examples:

| Scenario | Configuration |
|---|---|
| General Arabic search (default balance of recall and precision) | `ArabicAnalyzerConfig::default()` (`arabic_search`) |
| Lucene parity / Lucene-sized stop list | `ArabicAnalyzerConfig::lucene_compatible()` |
| Raw tokenization only (no NFC or filtering) | `ArabicAnalyzerConfig::minimal()` |
| Precision-first: keep `ة` and `ى`, no stemming | `ArabicAnalyzerConfig { normalize_ta_marbuta: false, normalize_alef_maksura: false, stemmer: None, ..ArabicAnalyzerConfig::default() }` |
| Keep stop words while retaining normalization and stemming | `ArabicAnalyzerConfig { stopwords: StopWordFilter::empty().with_enabled(false), ..ArabicAnalyzerConfig::default() }` |

```rust
use tantivy_arabic_analyzer::{
    ArabicAnalyzer, ArabicAnalyzerBuilder, ArabicAnalyzerConfig, StemmerKind,
};

// Precision-first configuration written directly on the public fields.
let mut precision = ArabicAnalyzerConfig::default();
precision.normalize_ta_marbuta = false;
precision.normalize_alef_maksura = false;
precision.stemmer = None;
let mut precision_analyzer = ArabicAnalyzer::new(precision);
// "المكتبة مصطفى" -> ["المكتبة", "مصطفى"] (normalization only; ة and ى kept).

// The builder can start from a preset or any custom config via From.
let builder: ArabicAnalyzerBuilder = ArabicAnalyzerConfig::lucene_compatible().into();
let mut lucene_analyzer = builder.build();

// Or use the optional chainable setters.
let mut custom = ArabicAnalyzer::builder()
    .normalize_ta_marbuta(false)
    .normalize_alef_maksura(false)
    .with_stemmer(StemmerKind::Light)
    .build();
```

#### Stage-combination matrix

All eight combinations of the normalization, stop-word, and stemming stages
are tested on `"والكتابُ في المكتبةِ"`:

| `normalize` | stop words | stemmer | Output tokens |
|---|---|---|---|
| off | off | off | `والكتابُ` \| `في` \| `المكتبةِ` |
| off | off | light | `كتابُ` \| `في` \| `مكتبةِ` |
| off | on | off | `والكتابُ` \| `المكتبةِ` |
| off | on | light | `كتابُ` \| `مكتبةِ` |
| on | off | off | `والكتاب` \| `في` \| `المكتبه` |
| on | off | light | `كتاب` \| `في` \| `مكتب` |
| on | on | off | `والكتاب` \| `المكتبه` |
| on | on | light | `كتاب` \| `مكتب` |

`في` is a stop word and is removed whenever the stop-word stage is on (even
with `normalize=false`, because its raw text matches the list literally). The
`minimal` preset equals the first row (all three stages off).

Run the configuration example to print the option table and two differently
configured analyzers (default general search and precision-first):

```bash
cargo run --example configuration
```

### Searching with Tantivy

Register the analyzer under the tokenizer name used by the text fields
**before** constructing `QueryParser`, because the parser clones the index's
tokenizer manager:

```rust
use tantivy::collector::TopDocs;
use tantivy::query::QueryParser;
use tantivy::schema::{IndexRecordOption, Schema, TantivyDocument, TextFieldIndexing, TextOptions};
use tantivy::Index;
use tantivy_arabic_analyzer::{ArabicAnalyzer, ArabicAnalyzerConfig};

let mut schema_builder = Schema::builder();
let body = schema_builder.add_text_field(
    "body",
    TextOptions::default().set_indexing_options(
        TextFieldIndexing::default()
            .set_tokenizer("arabic")
            .set_index_option(IndexRecordOption::WithFreqsAndPositions),
    ),
);
let index = Index::create_in_ram(schema_builder.build());
index.tokenizers().register(
    "arabic",
    ArabicAnalyzer::new(ArabicAnalyzerConfig::default()),
);

let mut writer = index.writer::<TantivyDocument>(50_000_000)?;
let mut doc = TantivyDocument::new();
doc.add_text(body, "والكتابُ في المكتبةِ");
writer.add_document(doc)?;
writer.commit()?;

let reader = index.reader()?;
let searcher = reader.searcher();
let parser = QueryParser::for_index(&index, vec![body]);
let query = parser.parse_query("مكتبه")?;
let hits = searcher.search(&query, &TopDocs::with_limit(10).order_by_score())?;
assert_eq!(hits.len(), 1);
```

**Stop-word-only queries:** a query such as `في` or `في من على` analyzes to
zero tokens. Tantivy 0.27's strict `QueryParser::parse_query` turns a single
stop word into an empty query (zero hits), but rejects several filtered tokens
with `QueryParserError::AllButQueryForbidden`, while `parse_query_lenient`
would turn the empty AST into a match-all query. Check the registered analyzer
first and return zero hits whenever no tokens survive, as
`tests/tantivy_integration.rs` and `examples/search.rs` do.

Run the search example, which builds a temporary index over the 40-document
evaluation corpus with the default analyzer, runs all 25 queries from
`data/eval/queries.tsv` through `QueryParser`, and prints each query next to
the expected qrels document set and the actual BM25-ranked hits:

```bash
cargo run --example search
cargo run --example search -- "الكتاب في المكتبة"
```

`tests/tantivy_integration.rs` covers the real-engine acceptance gates on a
10-document corpus slice plus a reference document containing `والكتابُ`:
hamza forms (`احمد` finds `أحمد`), ta marbuta (`مكتبه` finds `المكتبة`),
light stemming (`كتاب` finds `والكتابُ`), vocalized input (`كِتَاب` finds
`كتاب`), stop-word-only queries (`في` returns no documents), an absent word
(`زرافة` returns no documents), BM25 ordering, and exact document sets for all
25 evaluation queries against `qrels.tsv` (23 positive, 1 stop-word-only, and
1 negative).

### Quality evaluation

`tests/evaluation.rs` follows the protocol in `data/eval/README.md`: it builds
two temporary Tantivy 0.27 indexes over all 40 corpus documents (each document's
`title + " " + body` in one `content` field), runs the 25 queries from
`data/eval/queries.tsv` through `QueryParser` and `TopDocs` (top 5 by BM25),
and computes mean `Recall@5` over the 23 positive queries against
`data/eval/qrels.tsv`:

| Analyzer | `Recall@5` | Gate |
|---|---:|---|
| `arabic_search` (`ArabicAnalyzerConfig::default()`) | **1.0000** (23/23 queries perfect) | ≥ 0.90 ✅ |
| Tantivy `default` (`SimpleTokenizer` on raw text) | **0.0000** (0/23) | < 0.50 ✅ |

The test also guards `q24` (stop-word-only: zero tokens after analysis and zero
hits) and `q25` (negative: zero hits), and checks the corpus/query/qrels shape.
The full per-query results, why the default analyzer fails all 23 positive
queries, and the comparison with the builder's upper-bound estimate are in
[`data/eval/report.md`](data/eval/report.md). Run the evaluation and print the
per-query table with:

```bash
cargo test --test evaluation -- --nocapture
```

### Tokenizer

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

### Unicode and encoding policy

- **Input is UTF-8, NFC preferred.** All APIs take Rust `&str` (valid UTF-8).
  Callers should store and pass text in Unicode Normalization Form C (NFC);
  standard Arabic keyboard and editor output is normally NFC.
- **NFC once per token; no NFKC.** When normalization is enabled,
  `NormalizationFilter` applies NFC recomposition to each token before removing
  or mapping characters (so decomposed forms such as `ا` + `U+0654` become `أ`
  before `أ → ا` runs). The crate never applies NFKC or NFKD, on either the
  indexing or the query path: compatibility decomposition changes the meaning
  or spelling of Arabic and mixed-script forms and can even change token
  boundaries. Examples that NFC leaves alone and NFKC would rewrite:

  | Code point | NFC (ours) | NFKC would rewrite to |
  |---|---|---|
  | `U+FDF2` (﷽, ARABIC LIGATURE ALLAH ISOLATED FORM) | unchanged | `الله` |
  | `U+FEFB` (ﻻ, ARABIC LIGATURE LAM WITH ALEF ISOLATED FORM) | unchanged | `لا` |
  | `U+00B2` (`²`) / `U+2460` (`①`) | unchanged | `2` / `1` |
  | `U+00BD` (`½`) | unchanged | `1⁄2` (one token splits into two) |
  | `U+FE93` / `U+FEEB` (Arabic presentation forms) | unchanged | `ة` / `ه` |
  | `U+FF21` (`Ａ`) | unchanged | `A` |

  If your data contains compatibility forms that you want folded, normalize it
  yourself before indexing and searching, and keep both paths identical. The
  `minimal` preset skips even NFC and returns raw tokens.
- **Arbitrary Unicode is safe.** Every stage accepts empty strings, whitespace,
  combining marks, tatweel, symbols, emoji, ZWJ/ZWNJ, and control characters
  without panicking. Raw tokenizer offsets are always on UTF-8 boundaries with
  `&text[offset_from..offset_to] == token.text`, and filters keep a surviving
  token's original offsets and position. `tests/edge_cases.rs` checks this with
  a 39-case boundary table, all 36 rows of `data/golden/edge_cases.tsv`, and
  `proptest` properties over random Unicode (1024 generated cases per
  property).
- **Idempotence scope.** Normalization is idempotent on all golden vectors and
  in the property tests for every documented option combination (including the
  default filter). Because NFC runs exactly once before filtering, two
  pathological classes are documented exceptions: an already-composed hamza
  letter followed by a conflicting combining hamza (`أ` + `U+0655` → `ا` +
  `U+0654`, then `ا` on a second pass), and keeping diacritics while stripping
  tatweel when a tatweel separates out-of-order harakat (`U+064F` + tatweel +
  `U+064B` reorders on a second pass). Stemming is intentionally not idempotent
  (one prefix removal per pass); see [Light stemming](#light-stemming).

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

The 88-word normalized Lucene list is exported as `LUCENE_AR_STOPWORDS` and is
used by the `lucene_compatible` analyzer preset.

Try the demo, which prints the paragraph before and after filtering, the number
of removed stop words, and the ISO list on its own:

```bash
cargo run --example stopwords_demo
```

### Light stemming

`StemmerFilter` shortens each normalized token with a light Arabic stemmer that
is a literal translation of Apache Lucene's `ArabicStemmer` (Apache-2.0), the
same reference used by `data/golden/stemming.tsv`:

```rust
use tantivy::tokenizer::TextAnalyzer;
use tantivy_arabic_analyzer::{ArabicTokenizer, NormalizationFilter, StemmerFilter};
use tantivy_tokenizer_api::TokenStream;

let mut analyzer = TextAnalyzer::builder(ArabicTokenizer::new())
    .filter(NormalizationFilter::default())
    .filter(StemmerFilter::default())
    .build();
let mut stream = analyzer.token_stream("وَالْكِتَابُ في الْمَكْتَبَةِ");
let mut tokens = Vec::new();
while let Some(token) = stream.next() {
    tokens.push(token.text.clone());
}
assert_eq!(tokens, ["كتاب", "في", "مكتب"]);
```

The algorithm is a single pass over two ordered tables; lengths are counted in
Unicode characters (`char`s):

1. **Prefix** (first match removed, then the prefix pass stops): `ال`, `وال`,
   `بال`, `كال`, `فال`, `لل`, and the single-letter conjunction `و`. Bare `ب`,
   `ك`, and `ف` are not prefixes. `و` requires at least 4 characters; any other
   prefix requires at least its length + 2 characters.
2. **Suffix** (every table entry is checked in order in the same scan, so more
   than one suffix can be removed): `ها`, `ان`, `ات`, `ون`, `ين`, `يه`, `ية`,
   `ه`, `ة`, `ي`. A suffix is removed only when at least its length + 2
   characters remain, so at least two characters always survive.

The filter never drops a token and leaves `offset_from`, `offset_to`,
`position`, and `position_length` unchanged. One- and two-character words,
Latin words, and digits pass through untouched. Running it directly before
normalization is not recommended; compose it after `NormalizationFilter`.

Because there is only one prefix pass and one suffix scan, the stemmer is
**not idempotent**: `وبالكتاب` becomes `بالكتاب` in one pass, and only a second
pass yields `كتاب`. Run it once per token. Under the crate-default
normalization (`ة` and `ى` preserved), `مصطفى` and `الموسيقى` keep their final
`ى` because the `ي` suffix does not match it; with
`.normalize_alef_maksura(true)` (the data-package reference configuration and
Lucene's own normalization) they stem to `مصطف` and `موسيق`. `المكتبة` stems to
`مكتب` under both configurations because `ة` itself is in the suffix table.

Try the demo, which prints a 40-word table (raw word → normalized → stemmed,
plus an independent port of Lucene's `ArabicStemmer` for comparison; 40/40
matches with reference normalization) and shows the default versus reference
normalization on `مصطفى`, `الموسيقى`, and `المكتبة`:

```bash
cargo run --example stemming_demo
```

### Optional Snowball stemming (`snowball` feature)

The default stemmer is the light stemmer above. For broader recall you can opt
into the Arabic Snowball stemmer with the optional `snowball` feature, which
is off by default and adds no dependency to a default build. Enable it in your
dependency (`features = ["snowball"]`) and select `StemmerKind::Snowball`:

```rust
use tantivy::tokenizer::TextAnalyzer;
use tantivy_arabic_analyzer::{
    ArabicTokenizer, NormalizationFilter, StemmerFilter, StemmerKind,
};
use tantivy_tokenizer_api::TokenStream;

let mut analyzer = TextAnalyzer::builder(ArabicTokenizer::new())
    .filter(NormalizationFilter::default())
    .filter(StemmerFilter::default().with_kind(StemmerKind::Snowball))
    .build();
let mut stream = analyzer.token_stream("المكتبات في المكتبة");
let mut tokens = Vec::new();
while let Some(token) = stream.next() {
    tokens.push(token.text.clone());
}
assert_eq!(tokens, ["مكتب", "في", "مكتب"]);
```

- `StemmerKind::Light` is the default and behaves exactly like S5. The
  `StemmerKind::Snowball` variant and `snowball_stem` exist only when the
  `snowball` feature is enabled, so code that selects Snowball fails to compile
  rather than silently falling back when the feature is off.
- **Precision vs recall:** the light stemmer is conservative and matches
  Lucene's `ArabicStemmer` (one prefix, one suffix scan, at least two characters
  survive). Snowball is more aggressive: it removes more prefixes and suffixes,
  including verb endings, and groups more spelling variants together
  (`كتبوا → كتب`, `مكتبتهم → مكتب`, `المستخدمين → مستخدم`), but it can also
  shorten a word past its root (`برمجة → رمج`, `معلومات → معلوما`). That is why
  Snowball stays opt-in and is not the default.
- **Same filter contract:** like `StemmerFilter` with the light stemmer,
  Snowball never drops a token and leaves `offset_from`, `offset_to`,
  `position`, and `position_length` untouched. It runs after
  `NormalizationFilter` and also performs its own normalization of some hamza
  forms and final alef maksura. Enable `normalize_ta_marbuta(true)` only with
  care: Snowball treats `ة` and `ه` differently, so with the crate default
  `المكتبة` stems to `مكتب`, while after `ة → ه` it stems to `مكتبه`.
- **Dependency and source:** the feature enables the optional
  `tantivy-stemmers = "0.4"` dependency with default features off and only the
  `arabic` feature (BSD-3-Clause; the Snowball Arabic algorithm is by Assem
  Chelli and Abdelkrim Aries, also BSD-3-Clause). A default build does not
  include it (`cargo tree` stays unchanged). No upstream `snowball-data`
  fixtures (GPLv3+) are copied into this repository; all examples and tests are
  original.

Compare light and Snowball stems on 15 words (raw → normalized → both stems):

```bash
cargo run --example snowball_demo --features snowball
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
`ArabicNormalizer`, run the stop-word demo, print the light-stemming table,
compare light and Snowball stemming, or run the full analyzer demo:

```bash
cargo run --example basic
cargo run --example configuration
cargo run --example search
cargo run --example compare_simple_tokenizer
cargo run --example normalize_demo
cargo run --example compare_lucene_normalization
cargo run --example stopwords_demo
cargo run --example stemming_demo
cargo run --example snowball_demo --features snowball
```

## Roadmap

- **Done (S15, 2026-12-25):** published `0.1.0` on crates.io, docs.rs build
  with all features enabled, clean-consumer check, GitHub Release, and
  community outreach (Tantivy issue #1417 follow-up and README link PR #3370).
- **Done (S14, 2026-12-24):** strict CI (fmt, clippy, default/no-default/
  all-features tests, snowball build, docs with `-D warnings`, data package
  validation) on stable and MSRV 1.88.0; nightly-only `cargo-fuzz` workflow;
  `v0.1.0` tag and `cargo publish --dry-run`.
- **Done (S13, 2026-12-24):** final README, rustdoc with runnable examples for
  every public item, CHANGELOG entry for 0.1.0, final `Cargo.toml` metadata,
  and a verified `cargo package` build with reviewed contents.

## CI and fuzzing

- [`.github/workflows/ci.yml`](.github/workflows/ci.yml) runs on every push to
  `main` and every pull request. On `stable` and `1.88.0` (MSRV) it checks
  `cargo fmt`, `cargo clippy --workspace --all-targets -- -D warnings` with
  default and all features, builds `--no-default-features` and
  `--features snowball`, runs `cargo test --workspace` with default,
  no-default, and all features, and builds the docs with
  `RUSTDOCFLAGS="-D warnings"` (default and all features). A separate job runs
  `python -X utf8 data/tools/validate_data.py`.
- [`.github/workflows/fuzz.yml`](.github/workflows/fuzz.yml) runs
  [`cargo-fuzz`](fuzz/README.md) **nightly only** (scheduled at 02:17 UTC plus
  manual `workflow_dispatch`), never on per-push CI. It fuzzes two targets for
  120 seconds each: `analyze` (full analyzer across presets and custom
  configurations) and `normalize` (tokenizer + normalization stage). Crash
  artifacts are uploaded when a target fails. See [`fuzz/README.md`](fuzz/README.md)
  for local commands.
- Test coverage (optional S14 report, measured locally with
  `cargo llvm-cov --workspace --all-features --summary-only`): **96.70% of
  lines** (1288/1332), 97.08% of functions, and 96.44% of regions across the
  workspace; the library `src/` alone is at **97.87% of lines**
  (1196/1222, with `src/stopwords.rs`, `src/stemmer/light.rs`, and
  `src/config.rs` at 100% lines).

## Repository layout

- `src/` — Rust crate (`analyzer.rs`, `config.rs`, `tokenizer.rs`,
  `normalize.rs`, `stopwords.rs`, and `stemmer/`).
- `cli/` — interactive CLI for trying the tokenizer (`cargo run -p tantivy-arabic-cli`). See [`cli/README.md`](cli/README.md).
- `examples/` — runnable examples (analyzer demo, configuration/option-effects
  demo with two configured analyzers, Tantivy search over the evaluation
  corpus, tokenizer comparison, normalization demo, Lucene normalization
  comparison, stop-word demo, light-stemming demo, and the optional Snowball
  comparison demo).
- `tests/` — integration tests, including golden tokenizer, normalization,
  stopping, and stemming vectors, the assembled analyzer chain across all
  presets (`analyzer_chain.rs`), the configuration matrix, option effects, and
  golden rows through `ArabicAnalyzerConfig` (`configuration.rs`), real Tantivy
  indexing and `QueryParser` search (`tantivy_integration.rs`), quality
  evaluation on the bundled corpus with Recall@5 gates (`evaluation.rs`),
  edge-case hardening and `proptest` properties (`edge_cases.rs`), and Snowball
  tests behind the `snowball` feature.
- `benches/` — Criterion benchmarks (`analyze_bench.rs` for analysis
  throughput, `index_bench.rs` for indexing and query batches, `memory_bench.rs`
  for counting-allocator memory footprint and peak RSS), shared corpus/index
  helpers (`common/`), recorded measurements (`data/s12_measurements.json`),
  the white-background chart generator and SVG (`render_chart.py`,
  `charts/throughput.svg`), and the performance report
  ([`benches/README.md`](benches/README.md)).
- `fuzz/` — nightly-only `cargo-fuzz` targets (`analyze`, `normalize`) with
  their invariants and local instructions ([`fuzz/README.md`](fuzz/README.md)).
- `.github/workflows/` — `ci.yml` (per-push and pull-request CI on stable and
  MSRV) and `fuzz.yml` (scheduled nightly fuzzing).
- `data/` — verified Arabic data package: stop-word lists, normalization and
  tokenizer tables, golden test vectors, evaluation corpus and results report
  (`data/eval/report.md`), SQLite mirror, licenses, and build/validation
  scripts. See [`data/README.md`](data/README.md).
- `CHANGELOG.md` — release notes in Keep a Changelog format (current entry:
  0.1.0). `LICENSE-APACHE` and `LICENSE-MIT` hold the project licenses.

## Data package checks

```bash
python -X utf8 data/tools/build_data.py
python -X utf8 data/tools/validate_data.py
```

The first command must print `ALL VALIDATIONS PASSED`, and the second must
print `DATA PACKAGE VALID`.

## Data sources and licenses

The crate embeds the verified data package in `data/` (442 stop words, golden
vectors, and the evaluation corpus), and the package is included in the
published crate. Provenance and license summary:

| Data | Origin | License |
|---|---|---|
| 88 normalized Arabic stop words | Apache Lucene `ar/stopwords.txt` (Jacques Savoy list) | BSD-3-Clause (original header kept) |
| 432 normalized ISO stop words | [stopwords-iso](https://github.com/stopwords-iso/stopwords-iso) © 2020 Gene Diaz | MIT |
| 49 curated stop-word additions, evaluation corpus and queries, project golden cases | original work for this project | MIT OR Apache-2.0 |
| Lucene test vectors (normalization, stemming, analyzer examples) | Apache Lucene `analysis/ar` tests | Apache-2.0 |
| Optional Snowball stemmer | `tantivy-stemmers` 0.4 (Snowball Arabic algorithm by Assem Chelli and Abdelkrim Aries) | BSD-3-Clause |

Full license texts are in `data/LICENSES/` (`Apache-2.0.txt`,
`BSD-3-Clause.txt`, `MIT-stopwords-iso.txt`), with details in
[`data/README.md`](data/README.md) and
[`data/sources/README.md`](data/sources/README.md).

**No GPLv3+ data is included.** Upstream Snowball test data
(`snowball-data/arabic`) derives from a GPLv3+ word list, so it is deliberately
excluded from this repository and crate; all Snowball examples and tests are
original.

## Acknowledgements

This project builds on the Arabic analysis work of [Apache Lucene](https://lucene.apache.org/)
(Apache-2.0). The light stemmer is a literal translation of Lucene's
`ArabicStemmer`; the Lucene stop-word list and normalization/stemming test
vectors come from Lucene; and the normalization behavior is compared with
Lucene's `ArabicNormalizer` throughout the docs and examples. Thanks also to
[Tantivy](https://github.com/quickwit-oss/tantivy) for the tokenizer and search
engine APIs, to [stopwords-iso](https://github.com/stopwords-iso/stopwords-iso)
© 2020 Gene Diaz (MIT) for the expanded stop-word list, to Jacques Savoy for
the BSD-licensed stop-word list distributed with Lucene, and to Assem Chelli
and Abdelkrim Aries for the Snowball Arabic stemming algorithm
(BSD-3-Clause, via `tantivy-stemmers`).

## License

The crate code and original project data are dual-licensed under either of

- [Apache License, Version 2.0](LICENSE-APACHE)
- [MIT license](LICENSE-MIT)

at your option. Third-party data and the optional Snowball dependency keep
their own licenses as described in
[Data sources and licenses](#data-sources-and-licenses); full texts are in
`data/LICENSES/` and in the dependency crates.
