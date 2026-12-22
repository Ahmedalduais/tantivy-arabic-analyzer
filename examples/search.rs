//! Run real Tantivy queries against the bundled Arabic evaluation corpus.
//!
//! The example builds a temporary on-disk index whose `title` and `body`
//! fields use the `"arabic"` tokenizer (the default `arabic_search` preset:
//! normalization, 442 stop words, light stemming), indexes all 40 documents
//! of `data/eval/corpus.tsv`, and runs the queries of `data/eval/queries.tsv`
//! through Tantivy's `QueryParser` and BM25 `TopDocs` collector.
//!
//! With no arguments it prints a table of query, expected qrels document set,
//! and actual BM25-ranked hits. Pass a query to run just that query:
//!
//! ```text
//! cargo run --example search
//! cargo run --example search -- "الكتاب في المكتبة"
//! ```

use std::collections::{BTreeMap, BTreeSet};
use std::env;
use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};

use tantivy::collector::TopDocs;
use tantivy::query::QueryParser;
use tantivy::schema::{
    Field, IndexRecordOption, STORED, STRING, Schema, TantivyDocument, TextFieldIndexing,
    TextOptions, Value,
};
use tantivy::{Index, Score, Searcher};
use tantivy_arabic_analyzer::{ArabicAnalyzer, ArabicAnalyzerConfig};
use tantivy_tokenizer_api::TokenStream;

type AnyError = Box<dyn Error>;

const WRITER_MEMORY_BUDGET: usize = 50 * 1024 * 1024;

#[derive(Clone, Debug)]
struct Doc {
    doc_id: String,
    category: String,
    title: String,
    body: String,
}

#[derive(Clone, Copy)]
struct Fields {
    doc_id: Field,
    category: Field,
    title: Field,
    body: Field,
}

struct Hit {
    doc_id: String,
    title: String,
    score: Score,
}

struct QueryCase {
    query_id: String,
    text: String,
    expected: BTreeSet<String>,
}

struct TsvTable {
    header: Vec<String>,
    rows: Vec<Vec<String>>,
}

impl TsvTable {
    fn read(path: &Path) -> Result<Self, AnyError> {
        let contents = fs::read_to_string(path)
            .map_err(|err| format!("failed to read {}: {err}", path.display()))?;
        let mut lines = contents.lines().filter(|line| !line.is_empty());
        let header: Vec<String> = lines
            .next()
            .ok_or_else(|| format!("{} has no header", path.display()))?
            .split('\t')
            .map(str::to_owned)
            .collect();
        let mut rows = Vec::new();
        for line in lines {
            let fields: Vec<String> = line.split('\t').map(str::to_owned).collect();
            if fields.len() != header.len() {
                return Err(
                    format!("column count mismatch in {}: {line:?}", path.display()).into(),
                );
            }
            rows.push(fields);
        }
        Ok(Self { header, rows })
    }

    fn column(&self, name: &str) -> Result<usize, AnyError> {
        self.header
            .iter()
            .position(|column| column == name)
            .ok_or_else(|| format!("missing column {name:?} in header {:?}", self.header).into())
    }
}

fn load_corpus(path: &Path) -> Result<Vec<Doc>, AnyError> {
    let table = TsvTable::read(path)?;
    let doc_id = table.column("doc_id")?;
    let category = table.column("category")?;
    let title = table.column("title")?;
    let body = table.column("body")?;
    Ok(table
        .rows
        .into_iter()
        .map(|row| Doc {
            doc_id: row[doc_id].clone(),
            category: row[category].clone(),
            title: row[title].clone(),
            body: row[body].clone(),
        })
        .collect())
}

fn load_queries(queries_path: &Path, qrels_path: &Path) -> Result<Vec<QueryCase>, AnyError> {
    let queries = TsvTable::read(queries_path)?;
    let query_id = queries.column("query_id")?;
    let query_text = queries.column("query")?;
    let expected_column = queries.column("expected_doc_ids")?;

    let qrels = TsvTable::read(qrels_path)?;
    let rel_query_id = qrels.column("query_id")?;
    let rel_doc_id = qrels.column("doc_id")?;
    let mut expected_by_query: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for row in qrels.rows {
        expected_by_query
            .entry(row[rel_query_id].clone())
            .or_default()
            .insert(row[rel_doc_id].clone());
    }

    let mut cases = Vec::new();
    for row in queries.rows {
        let id = row[query_id].clone();
        let from_qrels = expected_by_query.remove(&id).unwrap_or_default();
        let from_queries = parse_expected_ids(&row[expected_column]);
        if from_qrels != from_queries {
            return Err(format!(
                "queries.tsv and qrels.tsv disagree for {id}: {from_queries:?} vs {from_qrels:?}"
            )
            .into());
        }
        cases.push(QueryCase {
            query_id: id,
            text: row[query_text].clone(),
            expected: from_qrels,
        });
    }
    Ok(cases)
}

fn parse_expected_ids(spec: &str) -> BTreeSet<String> {
    if spec == "<none>" {
        BTreeSet::new()
    } else {
        spec.split(',')
            .map(|id| id.trim().to_owned())
            .filter(|id| !id.is_empty())
            .collect()
    }
}

fn build_schema() -> (Schema, Fields) {
    let mut builder = Schema::builder();
    let doc_id = builder.add_text_field("doc_id", STRING | STORED);
    let category = builder.add_text_field("category", STRING | STORED);
    let text_options = TextOptions::default()
        .set_indexing_options(
            TextFieldIndexing::default()
                .set_tokenizer("arabic")
                .set_index_option(IndexRecordOption::WithFreqsAndPositions),
        )
        .set_stored();
    let title = builder.add_text_field("title", text_options.clone());
    let body = builder.add_text_field("body", text_options);
    (
        builder.build(),
        Fields {
            doc_id,
            category,
            title,
            body,
        },
    )
}

fn index_docs(index: &Index, fields: Fields, docs: &[Doc]) -> Result<(), AnyError> {
    let mut writer = index.writer::<TantivyDocument>(WRITER_MEMORY_BUDGET)?;
    for doc in docs {
        let mut tantivy_doc = TantivyDocument::new();
        tantivy_doc.add_text(fields.doc_id, doc.doc_id.as_str());
        tantivy_doc.add_text(fields.category, doc.category.as_str());
        tantivy_doc.add_text(fields.title, doc.title.as_str());
        tantivy_doc.add_text(fields.body, doc.body.as_str());
        writer.add_document(tantivy_doc)?;
    }
    writer.commit()?;
    writer.wait_merging_threads()?;
    Ok(())
}

fn stored_text(doc: &TantivyDocument, field: Field) -> Result<String, AnyError> {
    doc.get_first(field)
        .and_then(|value| value.as_str())
        .map(str::to_owned)
        .ok_or_else(|| format!("missing stored text field {field:?}").into())
}

fn analyze(index: &Index, input: &str) -> Vec<String> {
    let mut analyzer = index
        .tokenizers()
        .get("arabic")
        .expect("arabic tokenizer must be registered");
    let mut stream = analyzer.token_stream(input);
    let mut tokens = Vec::new();
    while let Some(token) = stream.next() {
        tokens.push(token.text.clone());
    }
    tokens
}

fn search(
    index: &Index,
    fields: Fields,
    searcher: &Searcher,
    query: &str,
    limit: usize,
) -> Result<Vec<Hit>, AnyError> {
    // Stop-word-only queries analyze to zero tokens. Tantivy's strict
    // QueryParser rejects the resulting empty AST (`AllButQueryForbidden`),
    // while its lenient parser would match every document; return no hits.
    if analyze(index, query).is_empty() {
        return Ok(Vec::new());
    }
    // QueryParser clones the index tokenizer manager, so both indexing and
    // query parsing use the same registered "arabic" analyzer chain.
    let parser = QueryParser::for_index(index, vec![fields.title, fields.body]);
    let parsed = parser.parse_query(query)?;
    let top_docs = searcher.search(&parsed, &TopDocs::with_limit(limit).order_by_score())?;
    let mut hits = Vec::with_capacity(top_docs.len());
    for (score, address) in top_docs {
        let doc: TantivyDocument = searcher.doc(address)?;
        hits.push(Hit {
            doc_id: stored_text(&doc, fields.doc_id)?,
            title: stored_text(&doc, fields.title)?,
            score,
        });
    }
    Ok(hits)
}

fn render_ids(ids: &BTreeSet<String>) -> String {
    if ids.is_empty() {
        "<none>".to_owned()
    } else {
        ids.iter().cloned().collect::<Vec<_>>().join(", ")
    }
}

fn render_hits(hits: &[Hit]) -> String {
    if hits.is_empty() {
        "<none>".to_owned()
    } else {
        hits.iter()
            .map(|hit| format!("{} ({:.4})", hit.doc_id, hit.score))
            .collect::<Vec<_>>()
            .join(", ")
    }
}

fn run_custom_query(
    index: &Index,
    fields: Fields,
    searcher: &Searcher,
    query: &str,
) -> Result<(), AnyError> {
    let tokens = analyze(index, query);
    println!("Query: {query}");
    if tokens.is_empty() {
        println!("Analyzed tokens: <none> (all tokens removed by the analyzer)");
    } else {
        println!("Analyzed tokens: {}", tokens.join(" | "));
    }
    let hits = search(index, fields, searcher, query, 10)?;
    println!("Hits: {}", hits.len());
    if !hits.is_empty() {
        println!();
        println!("| Rank | Doc ID | Title | BM25 score |");
        println!("|---:|---|---|---:|");
        for (rank, hit) in hits.iter().enumerate() {
            println!(
                "| {} | {} | {} | {:.4} |",
                rank + 1,
                hit.doc_id,
                hit.title,
                hit.score
            );
        }
    }
    Ok(())
}

fn run_eval_table(
    index: &Index,
    fields: Fields,
    searcher: &Searcher,
    queries: &[QueryCase],
) -> Result<(), AnyError> {
    println!("| Query ID | Query | Expected (qrels.tsv) | Actual (BM25 order, score) | Match |");
    println!("|---|---|---|---|---|");
    let mut matched = 0usize;
    for query in queries {
        let hits = search(index, fields, searcher, &query.text, 40)?;
        let actual: BTreeSet<String> = hits.iter().map(|hit| hit.doc_id.clone()).collect();
        let is_match = actual == query.expected;
        if is_match {
            matched += 1;
        }
        println!(
            "| {} | {} | {} | {} | {} |",
            query.query_id,
            query.text,
            render_ids(&query.expected),
            render_hits(&hits),
            if is_match { "yes" } else { "NO" }
        );
    }
    println!();
    println!(
        "Matched {matched}/{} queries exactly against qrels.tsv.",
        queries.len()
    );
    Ok(())
}

fn main() -> Result<(), AnyError> {
    let eval_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("data")
        .join("eval");
    let docs = load_corpus(&eval_dir.join("corpus.tsv"))?;
    let queries = load_queries(&eval_dir.join("queries.tsv"), &eval_dir.join("qrels.tsv"))?;

    let tempdir = tempfile::tempdir()?;
    let (schema, fields) = build_schema();
    let index = Index::create_in_dir(tempdir.path(), schema)?;
    index.tokenizers().register(
        "arabic",
        ArabicAnalyzer::new(ArabicAnalyzerConfig::default()),
    );
    index_docs(&index, fields, &docs)?;

    let reader = index.reader()?;
    let searcher: Searcher = reader.searcher();
    let custom_query = env::args().skip(1).collect::<Vec<_>>().join(" ");
    let custom_query = custom_query.trim();

    if custom_query.is_empty() {
        println!(
            "Indexed {} documents from data/eval/corpus.tsv with ArabicAnalyzerConfig::default() (arabic_search).",
            docs.len()
        );
        println!("Temporary index: {}", tempdir.path().display());
        println!();
        run_eval_table(&index, fields, &searcher, &queries)?;
    } else {
        run_custom_query(&index, fields, &searcher, custom_query)?;
    }

    drop(searcher);
    drop(reader);
    drop(index);
    tempdir.close()?;
    Ok(())
}
