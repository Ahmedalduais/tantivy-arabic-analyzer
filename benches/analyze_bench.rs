//! Criterion benchmarks for the Arabic analysis pipeline.
//!
//! Run with:
//!
//! ```text
//! cargo bench --bench analyze_bench
//! ```
//!
//! Workloads (all derived from `data/eval/corpus.tsv`):
//!
//! - `arabic_search/unvocalized_10k`: 10,000 words of unvocalized Arabic prose
//!   (the 40 corpus documents with harakat stripped, repeated).
//! - `arabic_search/vocalized_10k`: 10,000 words of fully vocalized Arabic text
//!   (the 18-word fully vocalized document `d03`, repeated).
//! - `scaling/unvocalized/{1000,2000,5000,20000}`: the same unvocalized prose
//!   at smaller and larger sizes to check throughput scaling. The 10,000-word
//!   point is the primary `unvocalized_10k` benchmark above.
//!
//! Each iteration analyzes the whole workload document by document through
//! `ArabicAnalyzerConfig::default()` (`arabic_search`: full normalization with
//! `ة → ه` and `ى → ي`, 442 stop words, light stemming).

#[path = "common/mod.rs"]
mod common;

use std::hint::black_box;
use std::time::Duration;

use criterion::{BenchmarkId, Criterion, Throughput, criterion_group, criterion_main};
use tantivy_arabic_analyzer::{ArabicAnalyzer, ArabicAnalyzerConfig};
use tantivy_tokenizer_api::TokenStream;

const TARGET_WORDS: usize = 10_000;
const VOCALIZED_DOC_ID: &str = "d03";

fn is_haraka(c: char) -> bool {
    matches!(c, '\u{064B}'..='\u{065F}' | '\u{0670}')
}

fn strip_harakat(text: &str) -> String {
    text.chars().filter(|c| !is_haraka(*c)).collect()
}

/// Builds a workload of at least `target_words` words by cycling `sources`,
/// splitting the last document at a word boundary so the total is closer to
/// `target_words`. Each entry of `sources` is treated as one document, so the
/// benchmark exercises per-document stream setup as well as token analysis.
fn build_workload(sources: &[String], target_words: usize) -> Vec<String> {
    let mut docs = Vec::new();
    let mut words = 0usize;
    let mut index = 0usize;
    while words < target_words {
        let source = &sources[index % sources.len()];
        let source_words: Vec<&str> = source.split_whitespace().collect();
        let remaining = target_words - words;
        if source_words.len() <= remaining {
            docs.push(source.clone());
            words += source_words.len();
        } else {
            docs.push(source_words[..remaining].join(" "));
            words += remaining;
        }
        index += 1;
    }
    assert_eq!(
        words, target_words,
        "workload must have the target word count"
    );
    docs
}

fn count_words(docs: &[String]) -> usize {
    docs.iter().map(|doc| doc.split_whitespace().count()).sum()
}

fn analyze_all(analyzer: &mut ArabicAnalyzer, docs: &[String]) -> usize {
    let mut tokens = 0usize;
    for doc in docs {
        let mut stream = analyzer.token_stream(doc);
        while stream.next().is_some() {
            tokens += 1;
        }
    }
    tokens
}

fn unvocalized_sources() -> Vec<String> {
    common::load_corpus()
        .iter()
        .map(|doc| strip_harakat(&doc.full_text()))
        .collect()
}

fn vocalized_sources() -> Vec<String> {
    let corpus = common::load_corpus();
    corpus
        .iter()
        .filter(|doc| doc.doc_id == VOCALIZED_DOC_ID)
        .map(common::Doc::full_text)
        .collect()
}

fn bench_arabic_search(c: &mut Criterion) {
    let analyzer_config = ArabicAnalyzerConfig::default();

    let unvocalized = build_workload(&unvocalized_sources(), TARGET_WORDS);
    let vocalized = build_workload(&vocalized_sources(), TARGET_WORDS);

    let mut analyzer = ArabicAnalyzer::new(analyzer_config.clone());
    let unvocalized_tokens = analyze_all(&mut analyzer, &unvocalized);
    let vocalized_tokens = analyze_all(&mut analyzer, &vocalized);
    assert_eq!(count_words(&unvocalized), TARGET_WORDS);
    assert_eq!(count_words(&vocalized), TARGET_WORDS);
    println!(
        "analyze_bench: unvocalized={} docs/{} words/{} tokens, vocalized={} docs/{} words/{} tokens",
        unvocalized.len(),
        TARGET_WORDS,
        unvocalized_tokens,
        vocalized.len(),
        TARGET_WORDS,
        vocalized_tokens
    );

    let mut group = c.benchmark_group("arabic_search");
    group.warm_up_time(Duration::from_secs(1));
    group.measurement_time(Duration::from_secs(3));

    group.throughput(Throughput::Elements(TARGET_WORDS as u64));
    group.bench_function("unvocalized_10k", |b| {
        b.iter(|| analyze_all(black_box(&mut analyzer), black_box(&unvocalized)));
    });

    group.throughput(Throughput::Elements(TARGET_WORDS as u64));
    group.bench_function("vocalized_10k", |b| {
        b.iter(|| analyze_all(black_box(&mut analyzer), black_box(&vocalized)));
    });
    group.finish();
}

fn bench_scaling(c: &mut Criterion) {
    let sources = unvocalized_sources();
    let mut analyzer = ArabicAnalyzer::new(ArabicAnalyzerConfig::default());

    let mut group = c.benchmark_group("scaling");
    group.warm_up_time(Duration::from_millis(500));
    group.measurement_time(Duration::from_secs(2));
    group.sample_size(30);

    for words in [1_000usize, 2_000, 5_000, 20_000] {
        let workload = build_workload(&sources, words);
        let tokens = analyze_all(&mut analyzer, &workload);
        println!("scaling: input_words={words}, surviving_tokens={tokens}");
        // Throughput is reported in input words per second, matching the
        // 10,000-word primary benchmarks.
        group.throughput(Throughput::Elements(words as u64));
        group.bench_with_input(
            BenchmarkId::new("unvocalized", words),
            &workload,
            |b, workload| {
                b.iter(|| analyze_all(black_box(&mut analyzer), black_box(workload)));
            },
        );
    }
    group.finish();
}

criterion_group!(benches, bench_arabic_search, bench_scaling);
criterion_main!(benches);
