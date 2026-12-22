# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- `ArabicTokenizer`, an Arabic-aware Tantivy tokenizer that keeps diacritics,
  tatweel, letters, and digits inside tokens and reports byte offsets.
- `NormalizationFilter`, a Tantivy token filter that removes Arabic diacritics
  (`U+064B`–`U+0652`, `U+0670`) and tatweel (`U+0640`) while keeping original
  byte offsets and positions; tokens that become empty are dropped.
- `arabic-cli` (`cli/` workspace member, run with `cargo run -p tantivy-arabic-cli`):
  interactive and one-shot tokenizer test console showing tokens, positions,
  and byte offsets.

## [0.0.1] - 2026-12-22

### Added

- Initial project scaffolding: Cargo package, CI workflow, license files, and
  the verified Arabic data package under `data/`.
