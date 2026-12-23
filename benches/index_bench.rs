//! Criterion benchmarks for Tantivy indexing and querying with `arabic_search`.
//!
//! Run with:
//!
//! ```text
//! cargo bench --bench index_bench
//! ```
//!
//! - `indexing_disk/40_docs`: builds an on-disk temporary Tantivy 0.27 index
//!   over the 40 evaluation documents (`title` and `body` fields using the
//!   `"arabic"` tokenizer), including the writer commit and commit-time disk
//!   sync. Setup (temporary directory, schema, analyzer registration) is
//!   excluded via `iter_batched`; the timed routine creates the writer, adds
//!   all documents, commits, and waits for merging threads.
//! - `indexing_ram/{40,400,4000}_docs`: the same schema and analyzer on an
//!   in-memory index, scaling from the 40 corpus documents to 400 and 4,000
//!   documents (the 40 repeated 10 and 100 times). This isolates indexing
//!   throughput from filesystem sync cost.
//! - `query_primary/1000_queries_4000_docs`: runs 1,000 queries (the 25
//!   evaluation queries cycled 40 times) against the 4,000-document in-memory
//!   index, each through the same analyzer token check, `QueryParser`, and
//!   BM25 `TopDocs::with_limit(5)` path used in `tests/evaluation.rs`.
//! - `query_diagnostic/100_queries_40_docs`: the original smaller 100-query
//!   batch (25 queries cycled four times) on the 40-document index, kept as a
//!   diagnostic because run-to-run noise can exceed its differences.
//!
//! For both query groups throughput is reported in queries per second;
//! dividing the Criterion mean batch time by the batch size gives the mean
//! latency per query.

#[path = "common/mod.rs"]
mod common;

use std::hint::black_box;
use std::time::Duration;

use criterion::{BatchSize, Criterion, Throughput, criterion_group, criterion_main};
use tantivy::collector::TopDocs;
use tantivy::query::QueryParser;
use tantivy::{Index, Searcher};
use tantivy_tokenizer_api::TokenStream;

use common::index::{
    IndexDoc, add_and_commit, build_schema, corpus_docs, register_analyzer, repeated_docs,
};

const TOP_K: usize = 5;

fn bench_indexing(c: &mut Criterion) {
    let base = corpus_docs();
    let small = base.clone();
    let large = repeated_docs(&base, 10);
    let huge = repeated_docs(&base, 100);

    // On-disk index build: real writer + commit path. On Windows the commit
    // sync/fsync overhead dominates this small build, so the RAM group below
    // isolates indexing throughput from filesystem sync cost.
    let mut disk_group = c.benchmark_group("indexing_disk");
    disk_group.warm_up_time(Duration::from_millis(300));
    disk_group.measurement_time(Duration::from_secs(2));
    disk_group.sample_size(10);
    disk_group.throughput(Throughput::Elements(small.len() as u64));
    disk_group.bench_function("40_docs", |b| {
        b.iter_batched(
            || {
                let (schema, fields) = build_schema();
                let tempdir = tempfile::tempdir().expect("create tempdir");
                let index =
                    Index::create_in_dir(tempdir.path(), schema).expect("create temporary index");
                register_analyzer(&index);
                (index, tempdir, fields)
            },
            |(index, tempdir, fields)| {
                add_and_commit(&index, fields, &small).expect("index documents");
                // Returned output is dropped after timing. Tuple fields drop in
                // order: `Index` first, then `TempDir` (required on Windows).
                (index, tempdir)
            },
            BatchSize::PerIteration,
        );
    });
    disk_group.finish();

    // In-memory index build: same analyzer + writer + commit path without disk
    // fsync, showing how indexing scales from 40 to 4,000 documents.
    let mut ram_group = c.benchmark_group("indexing_ram");
    ram_group.warm_up_time(Duration::from_millis(300));
    ram_group.measurement_time(Duration::from_secs(2));
    ram_group.sample_size(20);
    for (label, docs) in [
        ("40_docs", &small),
        ("400_docs", &large),
        ("4000_docs", &huge),
    ] {
        ram_group.throughput(Throughput::Elements(docs.len() as u64));
        ram_group.bench_function(label, |b| {
            b.iter_batched(
                || {
                    let (schema, fields) = build_schema();
                    let index = Index::create_in_ram(schema);
                    register_analyzer(&index);
                    (index, fields)
                },
                |(index, fields)| {
                    add_and_commit(&index, fields, docs).expect("index documents");
                    index
                },
                BatchSize::PerIteration,
            );
        });
    }
    ram_group.finish();
}

fn analyzer_token_count(index: &Index, input: &str) -> usize {
    let mut analyzer = index
        .tokenizers()
        .get("arabic")
        .expect("arabic tokenizer must be registered");
    let mut stream = analyzer.token_stream(input);
    let mut count = 0usize;
    while stream.next().is_some() {
        count += 1;
    }
    count
}

fn run_queries(searcher: &Searcher, parser: &QueryParser, queries: &[(String, bool)]) -> usize {
    let collector = TopDocs::with_limit(TOP_K).order_by_score();
    let mut hits = 0usize;
    for (query, has_tokens) in queries {
        if !*has_tokens {
            // Same zero-token short-circuit as tests/evaluation.rs: a query
            // whose analysis leaves no tokens returns zero hits.
            continue;
        }
        let parsed = parser
            .parse_query(query)
            .expect("benchmark queries must parse");
        let top_docs = searcher
            .search(&parsed, &collector)
            .expect("benchmark search must succeed");
        hits += top_docs.len();
    }
    hits
}

fn build_queries(
    index: &Index,
    base_queries: &[common::QueryCase],
    repetitions: usize,
) -> Vec<(String, bool)> {
    let mut queries = Vec::with_capacity(base_queries.len() * repetitions);
    for _ in 0..repetitions {
        for query in base_queries {
            let has_tokens = analyzer_token_count(index, &query.text) > 0;
            queries.push((query.text.clone(), has_tokens));
        }
    }
    queries
}

#[allow(clippy::too_many_arguments)]
fn run_query_benchmark(
    c: &mut Criterion,
    group_name: &str,
    bench_name: &str,
    docs: &[IndexDoc],
    base_queries: &[common::QueryCase],
    repetitions: usize,
    sample_size: usize,
) {
    let (schema, fields) = build_schema();
    let index = Index::create_in_ram(schema);
    register_analyzer(&index);
    add_and_commit(&index, fields, docs).expect("index query corpus");

    let reader = index.reader().expect("open reader");
    let searcher = reader.searcher();
    let parser = QueryParser::for_index(&index, vec![fields.title, fields.body]);
    let queries = build_queries(&index, base_queries, repetitions);
    assert_eq!(queries.len(), base_queries.len() * repetitions);

    let warm_hits = run_queries(&searcher, &parser, &queries);
    println!(
        "index_bench: {group_name}/{bench_name}: indexed_docs={}, query_batch={}, total_hits={warm_hits}",
        docs.len(),
        queries.len()
    );

    let mut group = c.benchmark_group(group_name);
    group.warm_up_time(Duration::from_secs(1));
    group.measurement_time(Duration::from_secs(3));
    group.sample_size(sample_size);
    group.throughput(Throughput::Elements(queries.len() as u64));
    group.bench_function(bench_name, |b| {
        b.iter(|| {
            run_queries(
                black_box(&searcher),
                black_box(&parser),
                black_box(&queries),
            )
        });
    });
    group.finish();

    // Keep the index alive until after all queries are measured, then drop it.
    assert_eq!(
        run_queries(&searcher, &parser, &queries),
        warm_hits,
        "query results must be stable"
    );
    drop(searcher);
    drop(reader);
    drop(parser);
    drop(index);
}

fn bench_query(c: &mut Criterion) {
    let base_queries = common::load_queries();
    assert_eq!(base_queries.len(), 25, "expected 25 evaluation queries");
    let base = corpus_docs();
    let docs_4k = repeated_docs(&base, 100);

    // Primary query benchmark: a heavier batch on a 4,000-document index so
    // the signal stands above short-batch scheduling noise.
    run_query_benchmark(
        c,
        "query_primary",
        "1000_queries_4000_docs",
        &docs_4k,
        &base_queries,
        40,
        10,
    );
    // Diagnostic: the original smaller batch, reported separately.
    run_query_benchmark(
        c,
        "query_diagnostic",
        "100_queries_40_docs",
        &base,
        &base_queries,
        4,
        100,
    );
}

criterion_group!(benches, bench_indexing, bench_query);
criterion_main!(benches);
