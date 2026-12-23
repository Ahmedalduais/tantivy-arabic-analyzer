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

fn bench_arabic_search(c: &mut Criterion) {
    let analyzer_config = ArabicAnalyzerConfig::default();

    let unvocalized = common::build_workload(&common::unvocalized_sources(), common::TARGET_WORDS);
    let vocalized = common::build_workload(&common::vocalized_sources(), common::TARGET_WORDS);

    let mut analyzer = ArabicAnalyzer::new(analyzer_config.clone());
    let unvocalized_tokens = common::analyze_all(&mut analyzer, &unvocalized);
    let vocalized_tokens = common::analyze_all(&mut analyzer, &vocalized);
    assert_eq!(common::count_words(&unvocalized), common::TARGET_WORDS);
    assert_eq!(common::count_words(&vocalized), common::TARGET_WORDS);
    println!(
        "analyze_bench: unvocalized={} docs/{} words/{} tokens, vocalized={} docs/{} words/{} tokens",
        unvocalized.len(),
        common::TARGET_WORDS,
        unvocalized_tokens,
        vocalized.len(),
        common::TARGET_WORDS,
        vocalized_tokens
    );

    let mut group = c.benchmark_group("arabic_search");
    group.warm_up_time(Duration::from_secs(1));
    group.measurement_time(Duration::from_secs(3));

    group.throughput(Throughput::Elements(common::TARGET_WORDS as u64));
    group.bench_function("unvocalized_10k", |b| {
        b.iter(|| common::analyze_all(black_box(&mut analyzer), black_box(&unvocalized)));
    });

    group.throughput(Throughput::Elements(common::TARGET_WORDS as u64));
    group.bench_function("vocalized_10k", |b| {
        b.iter(|| common::analyze_all(black_box(&mut analyzer), black_box(&vocalized)));
    });
    group.finish();
}

fn bench_scaling(c: &mut Criterion) {
    let sources = common::unvocalized_sources();
    let mut analyzer = ArabicAnalyzer::new(ArabicAnalyzerConfig::default());

    let mut group = c.benchmark_group("scaling");
    group.warm_up_time(Duration::from_millis(500));
    group.measurement_time(Duration::from_secs(2));
    group.sample_size(30);

    for words in [1_000usize, 2_000, 5_000, 20_000] {
        let workload = common::build_workload(&sources, words);
        let tokens = common::analyze_all(&mut analyzer, &workload);
        println!("scaling: input_words={words}, surviving_tokens={tokens}");
        // Throughput is reported in input words per second, matching the
        // 10,000-word primary benchmarks.
        group.throughput(Throughput::Elements(words as u64));
        group.bench_with_input(
            BenchmarkId::new("unvocalized", words),
            &workload,
            |b, workload| {
                b.iter(|| common::analyze_all(black_box(&mut analyzer), black_box(workload)));
            },
        );
    }
    group.finish();
}

criterion_group!(benches, bench_arabic_search, bench_scaling);
criterion_main!(benches);
