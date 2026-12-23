//! Shared inputs and helpers for the Criterion benchmarks and the memory
//! probe.
//!
//! The benchmark inputs are the binding data-package files under `data/eval/`:
//! all 40 corpus documents and all 25 evaluation queries. Workload builders
//! live here so `analyze_bench`, `index_bench`, and `memory_bench` all measure
//! exactly the same inputs.

#![allow(dead_code)]

pub mod index;

use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;

use tantivy_arabic_analyzer::ArabicAnalyzer;
use tantivy_tokenizer_api::TokenStream;

/// Primary analysis workload size (input words).
pub const TARGET_WORDS: usize = 10_000;
/// The only fully vocalized document in `data/eval/corpus.tsv`.
pub const VOCALIZED_DOC_ID: &str = "d03";

#[derive(Clone, Debug)]
pub struct Doc {
    pub doc_id: String,
    pub category: String,
    pub title: String,
    pub body: String,
}

impl Doc {
    /// `title + " " + body`, the text unit used by the evaluation protocol.
    pub fn full_text(&self) -> String {
        format!("{} {}", self.title, self.body)
    }
}

#[derive(Clone, Debug)]
pub struct QueryCase {
    pub query_id: String,
    pub text: String,
    pub kind: String,
    pub expected: BTreeSet<String>,
}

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

pub fn load_corpus() -> Vec<Doc> {
    let (header, rows) = read_tsv("eval/corpus.tsv");
    let doc_id = column(&header, "doc_id");
    let category = column(&header, "category");
    let title = column(&header, "title");
    let body = column(&header, "body");
    rows.into_iter()
        .map(|row| Doc {
            doc_id: row[doc_id].clone(),
            category: row[category].clone(),
            title: row[title].clone(),
            body: row[body].clone(),
        })
        .collect()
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

pub fn load_queries() -> Vec<QueryCase> {
    let (header, rows) = read_tsv("eval/queries.tsv");
    let query_id = column(&header, "query_id");
    let query = column(&header, "query");
    let kind = column(&header, "type");
    let expected = column(&header, "expected_doc_ids");
    rows.into_iter()
        .map(|row| QueryCase {
            query_id: row[query_id].clone(),
            text: row[query].clone(),
            kind: row[kind].clone(),
            expected: expected_ids(&row[expected]),
        })
        .collect()
}

fn is_haraka(c: char) -> bool {
    matches!(c, '\u{064B}'..='\u{065F}' | '\u{0670}')
}

fn strip_harakat(text: &str) -> String {
    text.chars().filter(|c| !is_haraka(*c)).collect()
}

/// The 40 corpus documents with harakat stripped, one document per entry.
pub fn unvocalized_sources() -> Vec<String> {
    load_corpus()
        .iter()
        .map(|doc| strip_harakat(&doc.full_text()))
        .collect()
}

/// The fully vocalized corpus document (`d03`), one source per entry.
pub fn vocalized_sources() -> Vec<String> {
    load_corpus()
        .iter()
        .filter(|doc| doc.doc_id == VOCALIZED_DOC_ID)
        .map(Doc::full_text)
        .collect()
}

/// Builds a workload of at least `target_words` words by cycling `sources`,
/// splitting the last document at a word boundary so the total is closer to
/// `target_words`. Each entry of `sources` is treated as one document, so the
/// benchmark exercises per-document stream setup as well as token analysis.
pub fn build_workload(sources: &[String], target_words: usize) -> Vec<String> {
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

/// Counts whitespace-separated input words in `docs`.
pub fn count_words(docs: &[String]) -> usize {
    docs.iter().map(|doc| doc.split_whitespace().count()).sum()
}

/// Analyzes every document in `docs` through `analyzer` and counts the
/// surviving tokens.
pub fn analyze_all(analyzer: &mut ArabicAnalyzer, docs: &[String]) -> usize {
    let mut tokens = 0usize;
    for doc in docs {
        let mut stream = analyzer.token_stream(doc);
        while stream.next().is_some() {
            tokens += 1;
        }
    }
    tokens
}
