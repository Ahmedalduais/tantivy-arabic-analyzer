use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::PathBuf;

use tantivy::collector::TopDocs;
use tantivy::query::QueryParser;
use tantivy::schema::{
    Field, IndexRecordOption, STORED, STRING, Schema, TantivyDocument, TextFieldIndexing,
    TextOptions, Value,
};
use tantivy::{Index, Searcher};
use tantivy_arabic_analyzer::{ArabicAnalyzer, ArabicAnalyzerConfig};
use tantivy_tokenizer_api::TokenStream;
use tempfile::TempDir;

const WRITER_MEMORY_BUDGET: usize = 50 * 1024 * 1024;
const TOP_K: usize = 5;
const ARABIC_RECALL_TARGET: f64 = 0.90;
const BASELINE_RECALL_LIMIT: f64 = 0.50;

#[derive(Clone, Debug)]
struct Doc {
    doc_id: String,
    category: String,
    title: String,
    body: String,
}

#[derive(Clone, Debug)]
struct QueryCase {
    query_id: String,
    text: String,
    kind: String,
    expected: BTreeSet<String>,
}

impl QueryCase {
    fn is_positive(&self) -> bool {
        !self.expected.is_empty()
    }
}

#[derive(Clone, Copy, Debug)]
struct Fields {
    doc_id: Field,
    content: Field,
}

/// A Tantivy index backed by a `tempfile::TempDir`. `index` is declared before
/// `_tempdir` so the index and its memory maps are dropped before the
/// directory is removed (important on Windows).
struct EvalIndex {
    index: Index,
    fields: Fields,
    tokenizer: &'static str,
    _tempdir: TempDir,
}

#[derive(Clone, Debug)]
struct QueryEval {
    query_id: String,
    query: String,
    kind: String,
    positive: bool,
    relevant: BTreeSet<String>,
    retrieved: Vec<String>,
    hits_in_top_k: usize,
    recall: f64,
}

#[derive(Clone, Debug)]
struct EvalReport {
    tokenizer: &'static str,
    results: Vec<QueryEval>,
    mean_recall: f64,
}

// ---------------------------------------------------------------------------
// Index construction
// ---------------------------------------------------------------------------

fn text_options(tokenizer: &str) -> TextOptions {
    TextOptions::default().set_indexing_options(
        TextFieldIndexing::default()
            .set_tokenizer(tokenizer)
            .set_index_option(IndexRecordOption::WithFreqsAndPositions),
    )
}

fn build_index(tokenizer: &'static str, docs: &[Doc]) -> EvalIndex {
    let mut builder = Schema::builder();
    let doc_id = builder.add_text_field("doc_id", STRING | STORED);
    let content = builder.add_text_field("content", text_options(tokenizer));
    let schema = builder.build();
    let fields = Fields { doc_id, content };

    let tempdir = tempfile::tempdir().expect("create temporary index directory");
    let index = Index::create_in_dir(tempdir.path(), schema).expect("create index in temp dir");
    if tokenizer == "arabic" {
        index.tokenizers().register(
            "arabic",
            ArabicAnalyzer::new(ArabicAnalyzerConfig::default()),
        );
    }

    let mut writer = index
        .writer::<TantivyDocument>(WRITER_MEMORY_BUDGET)
        .expect("create index writer");
    for doc in docs {
        let mut tantivy_doc = TantivyDocument::new();
        tantivy_doc.add_text(fields.doc_id, doc.doc_id.as_str());
        // Protocol step 1: analyze `title + " " + body` as one text field.
        tantivy_doc.add_text(fields.content, format!("{} {}", doc.title, doc.body));
        writer
            .add_document(tantivy_doc)
            .unwrap_or_else(|err| panic!("add document {}: {err}", doc.doc_id));
    }
    writer.commit().expect("commit documents");
    writer.wait_merging_threads().expect("wait for merges");

    EvalIndex {
        index,
        fields,
        tokenizer,
        _tempdir: tempdir,
    }
}

fn text_field_tokenizer(index: &Index, field: Field) -> String {
    let schema = index.schema();
    let entry = schema.get_field_entry(field);
    let tantivy::schema::FieldType::Str(options) = entry.field_type() else {
        panic!("field {field:?} must be a text field");
    };
    options
        .get_indexing_options()
        .expect("text field must have indexing options")
        .tokenizer()
        .to_owned()
}

fn analyzer_token_count(index: &Index, tokenizer: &str, input: &str) -> usize {
    let mut analyzer = index
        .tokenizers()
        .get(tokenizer)
        .unwrap_or_else(|| panic!("tokenizer {tokenizer:?} must be registered"));
    let mut stream = analyzer.token_stream(input);
    let mut count = 0usize;
    while stream.next().is_some() {
        count += 1;
    }
    count
}

fn search_top_ids(
    index: &Index,
    fields: Fields,
    tokenizer: &str,
    searcher: &Searcher,
    query: &str,
    limit: usize,
) -> Vec<String> {
    // A stop-word-only query analyzes to zero tokens. Strict QueryParser
    // rejects several filtered tokens with `AllButQueryForbidden`; our
    // documented behavior for every stop-word-only query is zero hits, so
    // short-circuit before parsing (as `tests/tantivy_integration.rs` does).
    if analyzer_token_count(index, tokenizer, query) == 0 {
        return Vec::new();
    }
    let parser = QueryParser::for_index(index, vec![fields.content]);
    let parsed = parser
        .parse_query(query)
        .unwrap_or_else(|err| panic!("parse query {query:?} with {tokenizer:?}: {err}"));
    let top_docs = searcher
        .search(&parsed, &TopDocs::with_limit(limit).order_by_score())
        .unwrap_or_else(|err| panic!("search {query:?} with {tokenizer:?}: {err}"));
    top_docs
        .into_iter()
        .map(|(_score, address)| {
            let doc: TantivyDocument = searcher
                .doc(address)
                .unwrap_or_else(|err| panic!("load stored document for {query:?}: {err}"));
            doc.get_first(fields.doc_id)
                .and_then(|value| value.as_str())
                .unwrap_or_else(|| panic!("missing stored doc_id for query {query:?}"))
                .to_owned()
        })
        .collect()
}

// ---------------------------------------------------------------------------
// Evaluation protocol (data/eval/README.md)
// ---------------------------------------------------------------------------

fn evaluate(
    eval_index: &EvalIndex,
    queries: &[QueryCase],
    qrels: &BTreeMap<String, BTreeSet<String>>,
) -> EvalReport {
    let reader = eval_index
        .index
        .reader()
        .expect("open index reader for evaluation");
    let searcher = reader.searcher();

    let mut results = Vec::new();
    let mut recall_sum = 0.0_f64;
    let mut positive_count = 0usize;

    for query in queries {
        let relevant = qrels.get(&query.query_id).cloned().unwrap_or_default();
        assert_eq!(
            relevant, query.expected,
            "qrels.tsv and queries.tsv disagree for {}",
            query.query_id
        );
        let retrieved = search_top_ids(
            &eval_index.index,
            eval_index.fields,
            eval_index.tokenizer,
            &searcher,
            &query.text,
            TOP_K,
        );
        let hits_in_top_k = retrieved
            .iter()
            .filter(|doc_id| relevant.contains(*doc_id))
            .count();
        let recall = if relevant.is_empty() {
            0.0
        } else {
            hits_in_top_k as f64 / relevant.len() as f64
        };
        if query.is_positive() {
            assert!(
                !relevant.is_empty(),
                "positive query {} must have relevant documents in qrels.tsv",
                query.query_id
            );
            recall_sum += recall;
            positive_count += 1;
        }
        results.push(QueryEval {
            query_id: query.query_id.clone(),
            query: query.text.clone(),
            kind: query.kind.clone(),
            positive: query.is_positive(),
            relevant,
            retrieved,
            hits_in_top_k,
            recall,
        });
    }

    assert_eq!(
        positive_count, 23,
        "the evaluation protocol expects 23 positive queries"
    );
    EvalReport {
        tokenizer: eval_index.tokenizer,
        results,
        mean_recall: recall_sum / positive_count as f64,
    }
}

fn print_report(label: &str, report: &EvalReport) {
    println!(
        "{label} (tokenizer={:?}) Recall@5 = {:.4}",
        report.tokenizer, report.mean_recall
    );
    for result in report.results.iter().filter(|r| r.positive) {
        println!(
            "  {} {:<16} q={:<20} relevant=[{}] top{}={:?} hits={} recall={:.4}",
            result.query_id,
            result.kind,
            result.query,
            result
                .relevant
                .iter()
                .cloned()
                .collect::<Vec<_>>()
                .join(","),
            TOP_K,
            result.retrieved,
            result.hits_in_top_k,
            result.recall
        );
    }
}

// ---------------------------------------------------------------------------
// S11 acceptance gates
// ---------------------------------------------------------------------------

#[test]
fn corpus_queries_and_qrels_are_well_formed() {
    let corpus = load_corpus();
    assert_eq!(corpus.len(), 40, "corpus.tsv must contain 40 documents");
    let unique_ids: BTreeSet<&str> = corpus.iter().map(|doc| doc.doc_id.as_str()).collect();
    assert_eq!(unique_ids.len(), 40, "doc_id values must be unique");
    let categories: BTreeSet<&str> = corpus.iter().map(|doc| doc.category.as_str()).collect();
    assert_eq!(categories.len(), 12, "corpus must cover 12 categories");

    let queries = load_queries();
    assert_eq!(queries.len(), 25, "queries.tsv must contain 25 queries");
    let positive: Vec<&QueryCase> = queries.iter().filter(|q| q.is_positive()).collect();
    let negative: Vec<&QueryCase> = queries.iter().filter(|q| !q.is_positive()).collect();
    assert_eq!(positive.len(), 23, "23 positive queries expected");
    assert_eq!(negative.len(), 2, "2 negative queries expected");

    let q24 = queries
        .iter()
        .find(|q| q.query_id == "q24")
        .expect("q24 stop-word-only query must exist");
    assert_eq!(q24.kind, "stopword_only");
    assert!(q24.expected.is_empty());
    let q25 = queries
        .iter()
        .find(|q| q.query_id == "q25")
        .expect("q25 negative query must exist");
    assert_eq!(q25.kind, "negative");
    assert!(q25.expected.is_empty());

    let qrels = load_qrels();
    let total_pairs: usize = qrels.values().map(BTreeSet::len).sum();
    assert_eq!(total_pairs, 25, "qrels.tsv must contain 25 relevance pairs");
    for query in &positive {
        let relevant = qrels
            .get(&query.query_id)
            .unwrap_or_else(|| panic!("missing qrels for {}", query.query_id));
        assert_eq!(
            *relevant, query.expected,
            "qrels.tsv and queries.tsv disagree for {}",
            query.query_id
        );
        assert!(
            relevant
                .iter()
                .all(|doc_id| unique_ids.contains(doc_id.as_str())),
            "qrels for {} reference an unknown doc_id",
            query.query_id
        );
    }
    for query in &negative {
        assert!(
            !qrels.contains_key(&query.query_id),
            "negative query {} must not have qrels",
            query.query_id
        );
    }
}

#[test]
fn arabic_search_recall_at_5_meets_target() {
    let docs = load_corpus();
    let queries = load_queries();
    let qrels = load_qrels();

    let eval_index = build_index("arabic", &docs);
    assert_eq!(
        text_field_tokenizer(&eval_index.index, eval_index.fields.content),
        "arabic"
    );

    let report = evaluate(&eval_index, &queries, &qrels);
    print_report("arabic_search", &report);
    let perfect = report
        .results
        .iter()
        .filter(|r| r.positive && (r.recall - 1.0).abs() < f64::EPSILON)
        .count();
    println!(
        "arabic_search: {perfect}/23 positive queries have Recall@5 = 1.0000; mean Recall@5 = {:.4} (target >= {:.2})",
        report.mean_recall, ARABIC_RECALL_TARGET
    );
    assert!(
        report.mean_recall >= ARABIC_RECALL_TARGET,
        "arabic_search Recall@5 {:.4} is below the {:.2} target",
        report.mean_recall,
        ARABIC_RECALL_TARGET
    );
    assert!(
        report.mean_recall <= 1.0,
        "Recall@5 must not exceed 1.0, got {:.4}",
        report.mean_recall
    );
}

#[test]
fn default_analyzer_baseline_recall_at_5_below_half() {
    let docs = load_corpus();
    let queries = load_queries();
    let qrels = load_qrels();

    // Tantivy's default tokenizer (`default` = SimpleTokenizer + RemoveLong +
    // LowerCaser) on the raw UTF-8 text, with no Arabic normalization, stop
    // words, or stemming.
    let eval_index = build_index("default", &docs);
    assert_eq!(
        text_field_tokenizer(&eval_index.index, eval_index.fields.content),
        "default"
    );

    let report = evaluate(&eval_index, &queries, &qrels);
    print_report("default (SimpleTokenizer)", &report);
    let failed = report
        .results
        .iter()
        .filter(|r| r.positive && r.hits_in_top_k == 0)
        .count();
    println!(
        "default analyzer: {failed}/23 positive queries retrieved no relevant document; mean Recall@5 = {:.4} (must be < {:.2})",
        report.mean_recall, BASELINE_RECALL_LIMIT
    );
    assert!(
        report.mean_recall < BASELINE_RECALL_LIMIT,
        "default analyzer Recall@5 {:.4} must be below {:.2}",
        report.mean_recall,
        BASELINE_RECALL_LIMIT
    );
    assert!(
        report.mean_recall >= 0.0,
        "Recall@5 must not be negative, got {:.4}",
        report.mean_recall
    );
}

#[test]
fn stopword_only_and_negative_queries_return_no_results() {
    let docs = load_corpus();
    let queries = load_queries();
    let eval_index = build_index("arabic", &docs);
    let reader = eval_index.index.reader().expect("open index reader");
    let searcher = reader.searcher();

    let q24 = queries
        .iter()
        .find(|q| q.query_id == "q24")
        .expect("q24 must exist");
    let q24_tokens = analyzer_token_count(&eval_index.index, "arabic", &q24.text);
    assert_eq!(q24_tokens, 0, "q24 must analyze to zero tokens");
    let q24_hits = search_top_ids(
        &eval_index.index,
        eval_index.fields,
        "arabic",
        &searcher,
        &q24.text,
        TOP_K,
    );
    assert!(
        q24_hits.is_empty(),
        "q24 stop-word-only query returned {q24_hits:?}"
    );

    let q25 = queries
        .iter()
        .find(|q| q.query_id == "q25")
        .expect("q25 must exist");
    let q25_hits = search_top_ids(
        &eval_index.index,
        eval_index.fields,
        "arabic",
        &searcher,
        &q25.text,
        TOP_K,
    );
    assert!(
        q25_hits.is_empty(),
        "q25 negative query returned {q25_hits:?}"
    );

    println!("q24: tokens=0 hits=0");
    println!("q25: hits=0");
}

// ---------------------------------------------------------------------------
// Data package helpers
// ---------------------------------------------------------------------------

fn read_tsv(relative: &str) -> (Vec<String>, Vec<Vec<String>>) {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("data")
        .join(relative);
    let contents = fs::read_to_string(&path)
        .unwrap_or_else(|err| panic!("failed to read {}: {err}", path.display()));
    let mut lines = contents.lines().filter(|line| !line.is_empty());
    let header: Vec<String> = lines
        .next()
        .unwrap_or_else(|| panic!("{relative} has no header"))
        .split('\t')
        .map(str::to_owned)
        .collect();
    let mut rows = Vec::new();
    for line in lines {
        let fields: Vec<String> = line.split('\t').map(str::to_owned).collect();
        assert_eq!(
            fields.len(),
            header.len(),
            "column count mismatch in {relative}: {line:?}"
        );
        rows.push(fields);
    }
    (header, rows)
}

fn column(header: &[String], name: &str) -> usize {
    header
        .iter()
        .position(|column| column == name)
        .unwrap_or_else(|| panic!("missing column {name:?} in header {header:?}"))
}

fn expected_ids(spec: &str) -> BTreeSet<String> {
    if spec == "<none>" {
        return BTreeSet::new();
    }
    spec.split(',')
        .map(|id| id.trim().to_owned())
        .filter(|id| !id.is_empty())
        .collect()
}

fn load_corpus() -> Vec<Doc> {
    let (header, rows) = read_tsv("eval/corpus.tsv");
    let doc_id = column(&header, "doc_id");
    let category = column(&header, "category");
    let title = column(&header, "title");
    let body = column(&header, "body");
    rows.into_iter()
        .map(|row| {
            let doc = Doc {
                doc_id: row[doc_id].clone(),
                category: row[category].clone(),
                title: row[title].clone(),
                body: row[body].clone(),
            };
            assert!(!doc.title.is_empty(), "empty title for {}", doc.doc_id);
            assert!(!doc.body.is_empty(), "empty body for {}", doc.doc_id);
            doc
        })
        .collect()
}

fn load_queries() -> Vec<QueryCase> {
    let (header, rows) = read_tsv("eval/queries.tsv");
    let query_id = column(&header, "query_id");
    let query = column(&header, "query");
    let kind = column(&header, "type");
    let expected_column = column(&header, "expected_doc_ids");
    rows.into_iter()
        .map(|row| QueryCase {
            query_id: row[query_id].clone(),
            text: row[query].clone(),
            kind: row[kind].clone(),
            expected: expected_ids(&row[expected_column]),
        })
        .collect()
}

fn load_qrels() -> BTreeMap<String, BTreeSet<String>> {
    let (header, rows) = read_tsv("eval/qrels.tsv");
    let query_id = column(&header, "query_id");
    let doc_id = column(&header, "doc_id");
    let relevance = column(&header, "relevance");
    let mut qrels: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for row in rows {
        assert_eq!(
            row[relevance], "1",
            "qrels relevance must be 1 for {} / {}",
            row[query_id], row[doc_id]
        );
        qrels
            .entry(row[query_id].clone())
            .or_default()
            .insert(row[doc_id].clone());
    }
    qrels
}
