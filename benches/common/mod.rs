//! Shared TSV loaders for the Criterion benchmarks.
//!
//! The benchmark inputs are the binding data-package files under `data/eval/`:
//! all 40 corpus documents and all 25 evaluation queries.

#![allow(dead_code)]

use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;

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
