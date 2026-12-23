//! Shared Tantivy 0.27 index setup for `index_bench` and `memory_bench`.

use super::load_corpus;
use tantivy::schema::{
    Field, IndexRecordOption, STORED, STRING, Schema, TantivyDocument, TextFieldIndexing,
    TextOptions,
};
use tantivy::{Index, TantivyError};
use tantivy_arabic_analyzer::{ArabicAnalyzer, ArabicAnalyzerConfig};

/// Memory budget passed to Tantivy's `Index::writer` in the benchmarks.
pub const WRITER_MEMORY_BUDGET: usize = 50 * 1024 * 1024;

#[derive(Clone, Copy)]
pub struct Fields {
    pub doc_id: Field,
    pub title: Field,
    pub body: Field,
}

#[derive(Clone, Debug)]
pub struct IndexDoc {
    pub doc_id: String,
    pub title: String,
    pub body: String,
}

fn text_options() -> TextOptions {
    TextOptions::default().set_indexing_options(
        TextFieldIndexing::default()
            .set_tokenizer("arabic")
            .set_index_option(IndexRecordOption::WithFreqsAndPositions),
    )
}

pub fn build_schema() -> (Schema, Fields) {
    let mut builder = Schema::builder();
    let doc_id = builder.add_text_field("doc_id", STRING | STORED);
    let title = builder.add_text_field("title", text_options());
    let body = builder.add_text_field("body", text_options());
    (
        builder.build(),
        Fields {
            doc_id,
            title,
            body,
        },
    )
}

pub fn register_analyzer(index: &Index) {
    index.tokenizers().register(
        "arabic",
        ArabicAnalyzer::new(ArabicAnalyzerConfig::default()),
    );
}

pub fn corpus_docs() -> Vec<IndexDoc> {
    load_corpus()
        .into_iter()
        .map(|doc| IndexDoc {
            doc_id: doc.doc_id,
            title: doc.title,
            body: doc.body,
        })
        .collect()
}

pub fn repeated_docs(base: &[IndexDoc], copies: usize) -> Vec<IndexDoc> {
    let mut docs = Vec::with_capacity(base.len() * copies);
    for copy in 0..copies {
        for doc in base {
            docs.push(IndexDoc {
                doc_id: format!("{}_copy{copy}", doc.doc_id),
                title: doc.title.clone(),
                body: doc.body.clone(),
            });
        }
    }
    docs
}

pub fn add_and_commit(
    index: &Index,
    fields: Fields,
    docs: &[IndexDoc],
) -> Result<(), TantivyError> {
    let mut writer = index.writer::<TantivyDocument>(WRITER_MEMORY_BUDGET)?;
    for doc in docs {
        let mut tantivy_doc = TantivyDocument::new();
        tantivy_doc.add_text(fields.doc_id, doc.doc_id.as_str());
        tantivy_doc.add_text(fields.title, doc.title.as_str());
        tantivy_doc.add_text(fields.body, doc.body.as_str());
        writer.add_document(tantivy_doc)?;
    }
    writer.commit()?;
    writer.wait_merging_threads()?;
    Ok(())
}
