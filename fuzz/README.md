# Fuzz targets

`cargo-fuzz` targets for `tantivy-arabic-analyzer`. Fuzzing runs **nightly
only** in the scheduled `Fuzz (nightly)` GitHub Actions workflow
(`.github/workflows/fuzz.yml`) and is intentionally not part of the per-push
CI workflow.

| Target | Path exercised | Invariants checked |
|---|---|---|
| `analyze` | `ArabicAnalyzer` (all three presets plus custom configurations, and Snowball when the `snowball` feature is enabled) | no panic; tokens are non-empty; offsets are valid UTF-8 boundaries inside the input; positions strictly increase; every surviving token matches a raw `ArabicTokenizer` token (position and offsets); tokens never overlap |
| `normalize` | `ArabicTokenizer` + `NormalizationFilter` (default, Lucene-equivalent, all options off, diacritics kept, alef kept) | no panic; raw tokenizer invariants; normalization keeps raw positions/offsets, emits no empty tokens, and removes/transforms only what the enabled options allow |

Input bytes are mapped through an alphabet of Arabic letters, diacritics,
tatweel, hamza forms, digits, Latin letters, punctuation, and format
characters, so every byte sequence produces a meaningful Arabic test string.

## Running locally

Requires a nightly toolchain (the repository's `rust-toolchain.toml` pins the
stable development toolchain, so override it explicitly):

```bash
cargo install cargo-fuzz --locked

# Run one target (CTRL-C to stop).
cargo +nightly fuzz run analyze
cargo +nightly fuzz run normalize

# Or run for a fixed time.
cargo +nightly fuzz run analyze -- -max_total_time=60 -max_len=4096

# With the optional Snowball stemmer included in the analyze target.
cargo +nightly fuzz run analyze --features snowball

# Reproduce a crash artifact.
cargo +nightly fuzz run analyze fuzz/artifacts/analyze/crash-...
```

Corpus, artifacts, coverage, and build output under `fuzz/` are ignored by
`fuzz/.gitignore`. The `fuzz` crate is excluded from the root Cargo workspace
and from the published package.
