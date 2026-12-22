use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::PathBuf;

use tantivy::collector::TopDocs;
use tantivy::query::{QueryParser, QueryParserError};
use tantivy::schema::{
    Field, FieldType, IndexRecordOption, STORED, STRING, Schema, TantivyDocument,
    TextFieldIndexing, TextOptions, Value,
};
use tantivy::tokenizer::TextAnalyzer;
use tantivy::{Index, Score, Searcher};
use tantivy_arabic_analyzer::{ArabicAnalyzer, ArabicAnalyzerConfig};
use tantivy_tokenizer_api::TokenStream;
use tempfile::TempDir;

const WRITER_MEMORY_BUDGET: usize = 50 * 1024 * 1024;

/// Documents from `data/eval/corpus.tsv` used by the acceptance gate index:
/// they cover hamza forms, ta marbuta, alef maksura, full and partial
/// diacritics, definite and prefixed forms, plural suffixes, Arabic-Indic
/// digits, and common stop words.
const GATE_DOC_IDS: [&str; 10] = [
    "d03", "d09", "d10", "d11", "d21", "d22", "d23", "d24", "d34", "d35",
];

#[derive(Clone, Debug)]
struct Doc {
    doc_id: String,
    category: String,
    title: String,
    body: String,
}

impl Doc {
    fn new(doc_id: &str, category: &str, title: &str, body: &str) -> Self {
        Self {
            doc_id: doc_id.to_owned(),
            category: category.to_owned(),
            title: title.to_owned(),
            body: body.to_owned(),
        }
    }
}

#[derive(Clone, Copy)]
struct Fields {
    doc_id: Field,
    category: Field,
    title: Field,
    body: Field,
}

/// A Tantivy index backed by a `tempfile::TempDir`. `index` is declared before
/// `_tempdir` so the index and its memory maps are dropped before the
/// directory is removed (important on Windows).
struct TestIndex {
    index: Index,
    fields: Fields,
    _tempdir: TempDir,
}

#[derive(Debug)]
struct Hit {
    doc_id: String,
    title: String,
    body: String,
    score: Score,
}

fn arabic_text_options() -> TextOptions {
    TextOptions::default()
        .set_indexing_options(
            TextFieldIndexing::default()
                .set_tokenizer("arabic")
                .set_index_option(IndexRecordOption::WithFreqsAndPositions),
        )
        .set_stored()
}

fn build_schema() -> (Schema, Fields) {
    let mut builder = Schema::builder();
    let doc_id = builder.add_text_field("doc_id", STRING | STORED);
    let category = builder.add_text_field("category", STRING | STORED);
    let title = builder.add_text_field("title", arabic_text_options());
    let body = builder.add_text_field("body", arabic_text_options());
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

fn create_temp_index() -> TestIndex {
    let (schema, fields) = build_schema();
    let tempdir = tempfile::tempdir().expect("create temporary index directory");
    let index = Index::create_in_dir(tempdir.path(), schema).expect("create index in temp dir");
    index.tokenizers().register(
        "arabic",
        ArabicAnalyzer::new(ArabicAnalyzerConfig::default()),
    );
    TestIndex {
        index,
        fields,
        _tempdir: tempdir,
    }
}

fn index_docs(index: &Index, fields: Fields, docs: &[Doc]) {
    let mut writer = index
        .writer::<TantivyDocument>(WRITER_MEMORY_BUDGET)
        .expect("create index writer");
    for doc in docs {
        let mut tantivy_doc = TantivyDocument::new();
        tantivy_doc.add_text(fields.doc_id, doc.doc_id.as_str());
        tantivy_doc.add_text(fields.category, doc.category.as_str());
        tantivy_doc.add_text(fields.title, doc.title.as_str());
        tantivy_doc.add_text(fields.body, doc.body.as_str());
        writer
            .add_document(tantivy_doc)
            .unwrap_or_else(|err| panic!("add document {}: {err}", doc.doc_id));
    }
    writer.commit().expect("commit documents");
    writer.wait_merging_threads().expect("wait for merges");
}

fn stored_text(doc: &TantivyDocument, field: Field) -> String {
    doc.get_first(field)
        .and_then(|value| value.as_str())
        .unwrap_or_else(|| panic!("missing stored text field {field:?}"))
        .to_owned()
}

/// Returns true when the registered `"arabic"` chain removes every token of
/// `query` (for example a stop-word-only query).
fn query_analyzes_to_no_terms(index: &Index, query: &str) -> bool {
    let mut analyzer = index
        .tokenizers()
        .get("arabic")
        .expect("arabic tokenizer must be registered");
    let mut stream = analyzer.token_stream(query);
    let mut count = 0usize;
    while let Some(_token) = stream.next() {
        count += 1;
    }
    count == 0
}

fn search_hits(
    index: &Index,
    fields: Fields,
    searcher: &Searcher,
    query: &str,
    limit: usize,
) -> Vec<Hit> {
    // A stop-word-only query analyzes to zero tokens, leaving an empty AST
    // that Tantivy's strict QueryParser rejects as `AllButQueryForbidden`
    // (its lenient variant would turn it into a match-all query). Our
    // documented behavior is zero hits, so short-circuit before parsing.
    if query_analyzes_to_no_terms(index, query) {
        return Vec::new();
    }
    // QueryParser clones the index tokenizer manager, so queries use the same
    // registered "arabic" chain as indexing.
    let parser = QueryParser::for_index(index, vec![fields.title, fields.body]);
    let parsed = parser
        .parse_query(query)
        .unwrap_or_else(|err| panic!("parse query {query:?}: {err}"));
    let top_docs = searcher
        .search(&parsed, &TopDocs::with_limit(limit).order_by_score())
        .unwrap_or_else(|err| panic!("search {query:?}: {err}"));
    top_docs
        .into_iter()
        .map(|(score, address)| {
            let doc: TantivyDocument = searcher
                .doc(address)
                .unwrap_or_else(|err| panic!("load stored document for {query:?}: {err}"));
            Hit {
                doc_id: stored_text(&doc, fields.doc_id),
                title: stored_text(&doc, fields.title),
                body: stored_text(&doc, fields.body),
                score,
            }
        })
        .collect()
}

fn hit_ids(hits: &[Hit]) -> BTreeSet<String> {
    hits.iter().map(|hit| hit.doc_id.clone()).collect()
}

fn expected_ids(spec: &str) -> BTreeSet<String> {
    if spec == "<none>" {
        BTreeSet::new()
    } else {
        spec.split(',')
            .map(|id| id.trim().to_owned())
            .filter(|id| !id.is_empty())
            .collect()
    }
}

fn collect_analyzer(analyzer: &mut ArabicAnalyzer, input: &str) -> Vec<String> {
    let mut stream = analyzer.token_stream(input);
    let mut tokens = Vec::new();
    while let Some(token) = stream.next() {
        tokens.push(token.text.clone());
    }
    tokens
}

fn collect_registered(analyzer: &mut TextAnalyzer, input: &str) -> Vec<String> {
    let mut stream = analyzer.token_stream(input);
    let mut tokens = Vec::new();
    while let Some(token) = stream.next() {
        tokens.push(token.text.clone());
    }
    tokens
}

// ---------------------------------------------------------------------------
// S8 acceptance gates
// ---------------------------------------------------------------------------

#[test]
fn registered_analyzer_uses_the_same_chain_for_index_and_queries() {
    let test_index = create_temp_index();
    let schema = test_index.index.schema();

    let entry = schema.get_field_entry(test_index.fields.title);
    let FieldType::Str(options) = entry.field_type() else {
        panic!("title must be a text field");
    };
    let indexing = options
        .get_indexing_options()
        .expect("title must have indexing options");
    assert_eq!(indexing.tokenizer(), "arabic");

    let body_entry = schema.get_field_entry(test_index.fields.body);
    let FieldType::Str(body_options) = body_entry.field_type() else {
        panic!("body must be a text field");
    };
    let body_indexing = body_options
        .get_indexing_options()
        .expect("body must have indexing options");
    assert_eq!(body_indexing.tokenizer(), "arabic");

    let mut expected = ArabicAnalyzer::new(ArabicAnalyzerConfig::default());
    let mut registered = test_index
        .index
        .tokenizers()
        .get("arabic")
        .expect("arabic tokenizer must be registered");

    let samples = [
        "والكتابُ في المكتبةِ",
        "أَحْمَد",
        "إِبْرَاهِيم",
        "الْقِرَاءَةُ",
        "الذَّكَاءُ الاصْطِنَاعِيُّ",
        "مكتبه",
        "كِتَاب",
        "في من على",
        "زرافة",
        "١٣٦٨ هـ",
        "الموسيقى",
    ];
    for input in samples {
        let expected_tokens = collect_analyzer(&mut expected, input);
        let registered_tokens = collect_registered(&mut registered, input);
        assert_eq!(
            registered_tokens, expected_tokens,
            "registered tokenizer diverged from ArabicAnalyzer for {input:?}"
        );
    }
    assert!(collect_registered(&mut registered, "في من على").is_empty());

    // Tantivy 0.27 parses a single stop word into an empty query (zero hits)
    // and rejects several filtered tokens with `AllButQueryForbidden`, while
    // its lenient parser would turn the empty AST into a match-all query.
    // Callers that want zero hits for every stop-word-only query therefore
    // check the registered analyzer's token count first, as `search_hits` does.
    let parser = QueryParser::for_index(
        &test_index.index,
        vec![test_index.fields.title, test_index.fields.body],
    );
    assert!(
        parser.parse_query("في").is_ok(),
        "a single stop word should parse to an empty query"
    );
    assert!(
        matches!(
            parser.parse_query("في من على"),
            Err(QueryParserError::AllButQueryForbidden)
        ),
        "several stop words should be rejected as AllButQueryForbidden"
    );
}

#[test]
fn acceptance_gate_queries_find_diverse_documents() {
    let mut docs: Vec<Doc> = load_corpus()
        .into_iter()
        .filter(|doc| GATE_DOC_IDS.contains(&doc.doc_id.as_str()))
        .collect();
    assert_eq!(docs.len(), GATE_DOC_IDS.len());
    docs.push(Doc::new(
        "ref",
        "مرجع",
        "الكتاب والمكتبة",
        "والكتابُ في المكتبةِ القديمة.",
    ));

    let test_index = create_temp_index();
    let fields = test_index.fields;
    index_docs(&test_index.index, fields, &docs);

    let reader = test_index.index.reader().expect("open index reader");
    let searcher = reader.searcher();
    let index = &test_index.index;

    // "احمد" finds documents containing "أحمد".
    let ahmed = search_hits(index, fields, &searcher, "احمد", 10);
    let ahmed_ids = hit_ids(&ahmed);
    assert!(
        ahmed_ids.contains("d23") && ahmed_ids.contains("d34"),
        "expected d23 and d34 for احمد, got {ahmed_ids:?}"
    );
    assert!(
        ahmed
            .iter()
            .any(|hit| hit.title.contains("أحمد") || hit.body.contains("أحمد")),
        "the أحمد document should be stored and returned"
    );

    // "مكتبه" finds the document containing "المكتبة".
    let library = search_hits(index, fields, &searcher, "مكتبه", 10);
    let library_ids = hit_ids(&library);
    assert!(
        library_ids.contains("d09") && library_ids.contains("ref"),
        "expected d09 and ref for مكتبه, got {library_ids:?}"
    );
    assert!(
        library
            .iter()
            .any(|hit| hit.title.contains("المكتبة") || hit.body.contains("المكتبة")),
        "the المكتبة document should be stored and returned"
    );

    // "كتاب" finds the document containing "والكتابُ" after stemming.
    let book = search_hits(index, fields, &searcher, "كتاب", 10);
    let book_ids = hit_ids(&book);
    assert!(
        book_ids.contains("ref") && book_ids.contains("d09"),
        "expected ref and d09 for كتاب, got {book_ids:?}"
    );
    let ref_hit = book
        .iter()
        .find(|hit| hit.doc_id == "ref")
        .expect("reference document should be returned");
    assert!(
        ref_hit.body.contains("والكتابُ"),
        "stored reference body should contain the vocalized prefixed form"
    );

    // "كِتَاب" analyzes to the same term as "كتاب" and finds it too.
    let vocalized = search_hits(index, fields, &searcher, "كِتَاب", 10);
    let vocalized_ids = hit_ids(&vocalized);
    assert_eq!(
        vocalized_ids, book_ids,
        "plain and vocalized كتاب should return the same documents"
    );

    // Additional normalization and stemming gates from the golden data.
    assert!(
        hit_ids(&search_hits(index, fields, &searcher, "الاثار", 10)).contains("d10"),
        "alef madda normalization should match الآثار"
    );
    assert!(
        hit_ids(&search_hits(index, fields, &searcher, "1368", 10)).contains("d21"),
        "Arabic-Indic digits should match 1368"
    );
    assert!(
        hit_ids(&search_hits(index, fields, &searcher, "موسيقي", 10)).contains("d35"),
        "alef maksura normalization should match الموسيقى"
    );
    assert!(
        hit_ids(&search_hits(index, fields, &searcher, "مدرسة", 10)).contains("d22"),
        "ta marbuta and waw prefix should match والمدرسة"
    );
    assert_eq!(
        hit_ids(&search_hits(index, fields, &searcher, "جامعة", 10)),
        BTreeSet::from(["d21".to_owned(), "d24".to_owned()]),
        "ta marbuta and plural suffixes should match الجامعة and الجامعات"
    );

    // Stop-word-only queries do not return every document: removing all terms
    // leaves Tantivy with an empty query and zero hits.
    let mut analyzer = ArabicAnalyzer::new(ArabicAnalyzerConfig::default());
    assert!(
        collect_analyzer(&mut analyzer, "في من على").is_empty(),
        "stop words should analyze to no tokens"
    );
    for query in ["في", "من", "على", "في من على"] {
        let hits = search_hits(index, fields, &searcher, query, 10);
        assert!(
            hits.is_empty(),
            "stop-word-only query {query:?} should return no documents, got {:?}",
            hit_ids(&hits)
        );
    }
    // A single stop word also parses natively to an empty query with zero hits.
    let parser = QueryParser::for_index(index, vec![fields.title, fields.body]);
    let empty_query = parser
        .parse_query("في")
        .expect("a single stop word should parse to an empty query");
    let native_hits = searcher
        .search(&empty_query, &TopDocs::with_limit(10).order_by_score())
        .expect("search an empty query");
    assert!(
        native_hits.is_empty(),
        "a single stop word should natively return no documents"
    );

    // A word absent from the corpus returns no false positives.
    let negative = search_hits(index, fields, &searcher, "زرافة", 10);
    assert!(
        negative.is_empty(),
        "negative query زرافة should return no documents, got {:?}",
        hit_ids(&negative)
    );
}

#[test]
fn bm25_scores_rank_more_relevant_documents_first() {
    let test_index = create_temp_index();
    let fields = test_index.fields;
    let docs = [
        Doc::new("d_high", "مرجع", "كتاب", "كتاب كتاب كتاب كتاب"),
        Doc::new("d_low", "مرجع", "كتاب", "كتاب"),
        Doc::new(
            "d_long",
            "مرجع",
            "مقال",
            "هذا نص طويل عن الرياضة والزراعة والاقتصاد والتعليم والصحة والفضاء ثم كتاب",
        ),
        Doc::new("d_none", "مرجع", "رياضة", "كرة القدم"),
    ];
    index_docs(&test_index.index, fields, &docs);

    let reader = test_index.index.reader().expect("open index reader");
    let searcher = reader.searcher();
    let hits = search_hits(&test_index.index, fields, &searcher, "كتاب", 10);
    let ranked: Vec<&str> = hits.iter().map(|hit| hit.doc_id.as_str()).collect();

    assert_eq!(
        ranked,
        ["d_high", "d_low", "d_long"],
        "BM25 should rank repeated and short matches above the long single match"
    );
    assert!(
        hits.iter()
            .all(|hit| hit.score.is_finite() && hit.score > 0.0),
        "BM25 scores should be finite and positive: {:?}",
        hits.iter().map(|hit| hit.score).collect::<Vec<_>>()
    );
    assert!(
        hits.windows(2).all(|pair| pair[0].score > pair[1].score),
        "BM25 scores should decrease: {:?}",
        hits.iter().map(|hit| hit.score).collect::<Vec<_>>()
    );
    assert!(
        !ranked.contains(&"d_none"),
        "unrelated documents should not be returned"
    );
}

#[test]
fn corpus_queries_return_expected_document_sets() {
    let corpus = load_corpus();
    assert_eq!(corpus.len(), 40, "corpus.tsv should contain 40 documents");
    let queries = load_queries();

    let test_index = create_temp_index();
    let fields = test_index.fields;
    index_docs(&test_index.index, fields, &corpus);

    let reader = test_index.index.reader().expect("open index reader");
    let searcher = reader.searcher();
    let index = &test_index.index;

    let mut positive = 0;
    let mut negative = 0;
    for query in &queries {
        let hits = search_hits(index, fields, &searcher, &query.text, 40);
        let actual = hit_ids(&hits);
        assert_eq!(
            actual, query.expected,
            "query {} ({:?}) returned {:?}, expected {:?}",
            query.query_id, query.text, actual, query.expected
        );
        if query.expected.is_empty() {
            negative += 1;
        } else {
            positive += 1;
        }
    }
    assert_eq!(positive, 23, "23 positive queries should be checked");
    assert_eq!(
        negative, 2,
        "q24 (stop words only) and q25 (negative) should be checked"
    );
}

// ---------------------------------------------------------------------------
// Data package helpers
// ---------------------------------------------------------------------------

struct QueryCase {
    query_id: String,
    text: String,
    expected: BTreeSet<String>,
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

fn load_corpus() -> Vec<Doc> {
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

fn load_queries() -> Vec<QueryCase> {
    let (q_header, q_rows) = read_tsv("eval/queries.tsv");
    let query_id = column(&q_header, "query_id");
    let text = column(&q_header, "query");
    let expected_column = column(&q_header, "expected_doc_ids");

    let (r_header, r_rows) = read_tsv("eval/qrels.tsv");
    let rel_query_id = column(&r_header, "query_id");
    let rel_doc_id = column(&r_header, "doc_id");
    let mut qrels: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for row in r_rows {
        qrels
            .entry(row[rel_query_id].clone())
            .or_default()
            .insert(row[rel_doc_id].clone());
    }

    q_rows
        .into_iter()
        .map(|row| {
            let id = row[query_id].clone();
            let expected = expected_ids(&row[expected_column]);
            let from_qrels = qrels.get(&id).cloned().unwrap_or_default();
            assert_eq!(
                expected, from_qrels,
                "queries.tsv and qrels.tsv disagree for {id}"
            );
            QueryCase {
                query_id: id,
                text: row[text].clone(),
                expected,
            }
        })
        .collect()
}
