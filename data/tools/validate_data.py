#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""
validate_data.py — تحقق مستقل من حزمة البيانات بعد البناء أو بعد النقل/النسخ.

الاستخدام (من جذر المشروع):
    python -X utf8 data/tools/validate_data.py

لا يعدّل أي ملف. يتحقق ممّا يلي:
  1) بصمات SHA-256 وأحجام كل الملفات المذكورة في data/manifest.json، وعدم وجود ملفات غير مُدرجة.
  2) سلامة SQLite (integrity_check) وتطابق عدد الصفوف والمحتوى مع ملفات TSV/المصادر.
  3) إمكانية فكّ ترميز TSV الذهبية وتطابق كل حالة مع المرجع البرمجي (تطبيع/تجذيع/تقطيع/محلل/حدود).
  4) قوائم الوقف: الأعداد، التطبيع، عدم التكرار، والمصادر الثلاثة.
  5) مجموعة التقييم: qrels ↔ queries ↔ corpus، والمطابقة التامة للاستعلامات الإيجابية والسالبة.
"""

from __future__ import annotations

import hashlib
import importlib.util
import json
import re
import sqlite3
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
DATA = HERE.parent
ROOT = DATA.parent
MANIFEST = DATA / "manifest.json"
SQLITE = DATA / "arabic-data.sqlite"


def load_builder():
    spec = importlib.util.spec_from_file_location("build_data", HERE / "build_data.py")
    bd = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(bd)
    bd.LUCENE_NORM_SET = set(bd.dedupe([bd.normalize(w) for w in bd.read_words(bd.SOURCES / "lucene-stopwords.txt")]))
    bd.DEFAULT_SET = set(bd.read_words(bd.STOPWORDS / "default-ar.txt"))
    return bd


def sha256_file(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 16), b""):
            h.update(chunk)
    return h.hexdigest()


def dec(text):
    """عكس build_data.enc تمامًا."""
    if text == "<empty>":
        return ""
    out, i = [], 0
    simple = {"n": "\n", "r": "\r", "t": "\t", "\\": "\\"}
    while i < len(text):
        ch = text[i]
        if ch != "\\":
            out.append(ch)
            i += 1
            continue
        nxt = text[i + 1]
        if nxt == "u":
            out.append(chr(int(text[i + 2:i + 6], 16)))
            i += 6
        else:
            out.append(simple[nxt])
            i += 2
    return "".join(out)


def check_manifest(fail):
    actual = {}
    for p in DATA.rglob("*"):
        if not p.is_file() or p.resolve() == MANIFEST.resolve():
            continue
        if "__pycache__" in p.parts or p.suffix == ".pyc":
            continue
        actual[p.relative_to(ROOT).as_posix()] = p

    manifest = json.loads(MANIFEST.read_text(encoding="utf-8"))
    listed = {e["path"]: e for e in manifest["files"]}
    missing = sorted(set(listed) - set(actual))
    extra = sorted(set(actual) - set(listed))
    if missing:
        fail(f"manifest files missing on disk: {missing}")
    if extra:
        fail(f"files present but not in manifest: {extra}")
    for rel, entry in listed.items():
        p = actual.get(rel)
        if p is None:
            continue
        if p.stat().st_size != entry["bytes"]:
            fail(f"size mismatch: {rel} {p.stat().st_size} != {entry['bytes']}")
        if sha256_file(p) != entry["sha256"]:
            fail(f"sha256 mismatch: {rel}")
    # الملفات المذكورة في sources يجب أن تكون ضمن files الموقّعة.
    for src in manifest["sources"]:
        rel = f"data/{src['file']}"
        if rel not in listed:
            fail(f"source file not hashed in manifest: {rel}")
    return manifest, len(listed)


def check_sqlite(manifest, bd, fail):
    con = sqlite3.connect(f"file:{SQLITE}?mode=ro", uri=True)
    cur = con.cursor()
    integrity = cur.execute("PRAGMA integrity_check").fetchone()[0]
    if integrity != "ok":
        fail(f"sqlite integrity_check = {integrity}")
    tables = sorted(r[0] for r in cur.execute(
        "SELECT name FROM sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite_%'"))
    expected_tables = sorted(manifest["counts"].keys())
    if tables != expected_tables:
        fail(f"sqlite tables mismatch: {tables} != {expected_tables}")
    for t in tables:
        n = cur.execute(f'SELECT COUNT(*) FROM "{t}"').fetchone()[0]
        if n != manifest["counts"][t]:
            fail(f"sqlite count mismatch {t}: {n} != {manifest['counts'][t]}")

    def table_rows(sql, params=()):
        cur.execute(sql, params)
        return [tuple(r) for r in cur.fetchall()]

    def tsv_rows(rel, header):
        return [tuple(r[h] for h in header) for r in bd.read_tsv(DATA / rel, header)]

    # مطابقة الجداول مع ملفاتها
    checks = [
        ("normalization_cases", ["id", "input", "expected", "options", "source", "note"], "golden/normalization.tsv"),
        ("stemming_cases", ["id", "input", "expected", "options", "source", "note"], "golden/stemming.tsv"),
        ("tokenizer_cases", ["id", "input", "expected_tokens", "source", "note"], "golden/tokenizer.tsv"),
        ("analyzer_cases", ["id", "preset", "input", "expected_tokens", "source", "note"], "golden/analyzer.tsv"),
        ("edge_cases", ["id", "stage", "preset", "input", "expected", "note"], "golden/edge_cases.tsv"),
        ("lexicon_normalization", ["codepoint", "char", "name", "action", "target_codepoint", "target_char", "option", "origin", "note"], "lexicon/normalization-map.tsv"),
        ("lexicon_tokenizer", ["class", "codepoints", "role", "note"], "lexicon/tokenizer-rules.tsv"),
        ("stopwords", ["raw", "normalized", "source", "in_default"], "stopwords/variants.tsv"),
        ("corpus", ["doc_id", "category", "title", "body"], "eval/corpus.tsv"),
        ("queries", ["query_id", "query", "type", "expected_doc_ids", "note"], "eval/queries.tsv"),
        ("qrels", ["query_id", "doc_id", "relevance"], "eval/qrels.tsv"),
    ]
    for table, cols, rel in checks:
        db_rows = [tuple(str(v) for v in row) for row in table_rows(f'SELECT {", ".join(cols)} FROM "{table}"')]
        file_rows = tsv_rows(rel, cols)
        if table == "stopwords":
            # variants.tsv يشفّر raw/normalized (مثل <empty> و\uXXXX)؛ SQLite يخزّن القيم الفعلية.
            file_rows = [(dec(r[0]), dec(r[1]), r[2], r[3]) for r in file_rows]
        if sorted(db_rows) != sorted(file_rows):
            fail(f"sqlite table {table} differs from {rel} ({len(db_rows)} vs {len(file_rows)} rows)")

    default_file = [w for w in (DATA / "stopwords/default-ar.txt").read_text(encoding="utf-8").splitlines() if w]
    default_db = [r[0] for r in table_rows("SELECT word FROM default_stopwords")]
    if default_file != default_db:
        fail("default_stopwords table/order differs from default-ar.txt")

    meta = dict(table_rows("SELECT key, value FROM meta"))
    if meta.get("name") != manifest["name"] or meta.get("version") != manifest["version"]:
        fail(f"sqlite meta mismatch: {meta}")

    src_db = table_rows("SELECT file, origin, license, retrieved, notes FROM sources")
    src_manifest = [(s["file"], s["origin"], s["license"], s["retrieved"], s["notes"]) for s in manifest["sources"]]
    if sorted(src_db) != sorted(src_manifest):
        fail("sqlite sources table differs from manifest sources")

    con.close()
    return {t: manifest["counts"][t] for t in tables}


def check_golden(bd, fail):
    counts = {}
    # 1) التطبيع
    rows = bd.read_tsv(DATA / "golden/normalization.tsv", ["id", "input", "expected", "options", "source", "note"])
    counts["normalization"] = len(rows)
    for r in rows:
        inp, exp, ov = dec(r["input"]), dec(r["expected"]), bd.parse_options(r["options"])
        got = bd.normalize(inp, ov)
        if bd.enc(got) != r["expected"]:
            fail(f"normalization {r['id']}: {inp!r} -> {got!r}, file says {exp!r}")
        if bd.normalize(exp, ov) != exp:
            fail(f"normalization not idempotent in file: {r['id']}")

    # 2) التجذيع (المدخل خام؛ تطبيع ثم تجذيع)
    rows = bd.read_tsv(DATA / "golden/stemming.tsv", ["id", "input", "expected", "options", "source", "note"])
    counts["stemming"] = len(rows)
    for r in rows:
        inp, exp, ov = dec(r["input"]), dec(r["expected"]), bd.parse_options(r["options"])
        got = bd.light_stem(bd.normalize(inp, ov))
        if bd.enc(got) != r["expected"]:
            fail(f"stemming {r['id']}: {inp!r} -> {got!r}, file says {exp!r}")

    # 3) التقطيع
    rows = bd.read_tsv(DATA / "golden/tokenizer.tsv", ["id", "input", "expected_tokens", "source", "note"])
    counts["tokenizer"] = len(rows)
    for r in rows:
        inp = dec(r["input"])
        got = bd.tokenize(inp)
        if bd.format_tokens(got) != r["expected_tokens"]:
            fail(f"tokenizer {r['id']}: {inp!r} -> {got!r}, file says {r['expected_tokens']!r}")

    # 4) المحلل (presets)
    rows = bd.read_tsv(DATA / "golden/analyzer.tsv", ["id", "preset", "input", "expected_tokens", "source", "note"])
    counts["analyzer"] = len(rows)
    for r in rows:
        inp = dec(r["input"])
        got = bd.analyze(inp, r["preset"])
        if bd.format_tokens(got) != r["expected_tokens"]:
            fail(f"analyzer {r['id']}: preset={r['preset']} {inp!r} -> {got!r}, file says {r['expected_tokens']!r}")

    # 5) الحالات الحدّية
    rows = bd.read_tsv(DATA / "golden/edge_cases.tsv", ["id", "stage", "preset", "input", "expected", "note"])
    counts["edge"] = len(rows)
    for r in rows:
        inp = dec(r["input"])
        if r["stage"] == "tokenizer":
            actual = bd.format_tokens(bd.tokenize(inp))
        elif r["stage"] == "normalize":
            actual = bd.enc(bd.normalize(inp))
        elif r["stage"] == "analyzer":
            actual = bd.format_tokens(bd.analyze(inp, r["preset"]))
        else:
            fail(f"edge {r['id']}: unknown stage {r['stage']!r}")
            continue
        if actual != r["expected"]:
            fail(f"edge {r['id']}: stage={r['stage']} {inp!r} -> {actual!r}, file says {r['expected']!r}")

    return counts


def check_stopwords(bd, manifest, fail):
    raw_lucene = bd.read_words(bd.SOURCES / "lucene-stopwords.txt")
    iso_raw = json.loads((bd.SOURCES / "stopwords-iso-ar.json").read_text(encoding="utf-8"))
    curated = bd.read_words(bd.SOURCES / "curated-stopwords-additions.txt")
    lucene_norm = bd.dedupe([bd.normalize(w) for w in raw_lucene])
    iso_norm = bd.dedupe([bd.normalize(w) for w in iso_raw if bd.normalize(w) and bd.normalize(w).isalnum()])
    curated_norm = bd.dedupe([bd.normalize(w) for w in curated])
    default_list = bd.dedupe(lucene_norm + curated_norm + iso_norm)

    if len(raw_lucene) != 119 or len(iso_raw) != 480 or len(curated) != 49:
        fail(f"raw source counts changed: {len(raw_lucene)}, {len(iso_raw)}, {len(curated)}")
    if len(lucene_norm) != 88 or len(iso_norm) != 432 or len(curated_norm) != 49:
        fail(f"normalized counts changed: {len(lucene_norm)}, {len(iso_norm)}, {len(curated_norm)}")
    if len(default_list) != 442 or len(set(default_list)) != 442:
        fail(f"default list count/duplicates: {len(default_list)} / {len(set(default_list))}")
    if set(default_list) != set(lucene_norm) | set(curated_norm) | set(iso_norm):
        fail("default list is not the union of lucene, curated, and iso normalized lists")
    if any(not w or bd.normalize(w) != w for w in default_list):
        fail("default list has empty or non-normalized entries")
    if set(lucene_norm) & set(curated_norm):
        fail(f"overlap between Lucene normalized and curated: {sorted(set(lucene_norm) & set(curated_norm))}")

    files = {
        "stopwords/default-ar.txt": default_list,
        "stopwords/lucene-ar-normalized.txt": lucene_norm,
        "stopwords/iso-ar-normalized.txt": iso_norm,
    }
    for rel, expected in files.items():
        got = [w for w in (DATA / rel).read_text(encoding="utf-8").splitlines() if w]
        if got != expected:
            fail(f"{rel} differs from rebuilt list ({len(got)} vs {len(expected)})")

    # variants.tsv: 648 صفًا، وكل صف مطبّعته صحيحة
    variants = bd.read_tsv(DATA / "stopwords/variants.tsv", ["raw", "normalized", "source", "in_default"])
    if len(variants) != 648:
        fail(f"variants.tsv rows {len(variants)} != 648")
    for v in variants:
        raw = dec(v["raw"])
        if bd.enc(bd.normalize(raw)) != v["normalized"]:
            fail(f"variants.tsv bad normalization for {raw!r}")
        if v["source"] not in ("lucene", "iso", "curated"):
            fail(f"variants.tsv bad source {v['source']!r}")
        if v["in_default"] not in ("0", "1"):
            fail(f"variants.tsv bad in_default {v['in_default']!r}")

    merged = bd.read_tsv(DATA / "stopwords/merged-normalized.tsv",
                         ["word", "in_lucene", "in_iso", "in_curated", "in_default"])
    union = set(lucene_norm) | set(iso_norm) | set(curated_norm)
    if len(merged) != 442 or {m["word"] for m in merged} != union:
        fail(f"merged-normalized.tsv mismatch: {len(merged)} rows, union {len(union)}")
    default_set = set(default_list)
    for m in merged:
        expected_flags = {
            "in_lucene": str(int(m["word"] in set(lucene_norm))),
            "in_iso": str(int(m["word"] in set(iso_norm))),
            "in_curated": str(int(m["word"] in set(curated_norm))),
            "in_default": str(int(m["word"] in default_set)),
        }
        for k, exp in expected_flags.items():
            if m[k] != exp:
                fail(f"merged-normalized.tsv flag {k} wrong for {m['word']!r}")

    sw = manifest["stopwords"]
    expected_sw = {"lucene_raw": 119, "lucene_normalized": 88, "iso_raw": 480,
                   "iso_normalized_alnum": 432, "curated_additions": 49, "default": 442}
    if sw != expected_sw:
        fail(f"manifest.stopwords mismatch: {sw}")
    return default_list


def check_eval(bd, manifest, fail):
    corpus = bd.read_tsv(DATA / "eval/corpus.tsv", ["doc_id", "category", "title", "body"])
    queries = bd.read_tsv(DATA / "eval/queries.tsv", ["query_id", "query", "type", "expected_doc_ids", "note"])
    qrels = bd.read_tsv(DATA / "eval/qrels.tsv", ["query_id", "doc_id", "relevance"])
    if len(corpus) != 40 or len({r["doc_id"] for r in corpus}) != 40:
        fail("corpus docs count / unique doc_id failed")
    if len({r["category"] for r in corpus}) != 12:
        fail("corpus categories count != 12")
    if len(queries) != 25 or len({q["query_id"] for q in queries}) != 25:
        fail("queries count / unique query_id failed")
    doc_ids = [r["doc_id"] for r in corpus]
    docs = {r["doc_id"]: set(bd.analyze(r["title"] + " " + r["body"], "arabic_search")) for r in corpus}

    expected_qrels = set()
    positive = negative = 0
    for q in queries:
        qtoks = bd.analyze(q["query"], "arabic_search")
        exp = [] if q["expected_doc_ids"] == "<none>" else q["expected_doc_ids"].split(",")
        if any(d not in doc_ids for d in exp):
            fail(f"{q['query_id']}: unknown doc_id in expected_doc_ids")
        matched = [d for d in doc_ids if docs[d] & set(qtoks)]
        if set(matched) != set(exp):
            fail(f"{q['query_id']}: match {matched} != expected {exp} (tokens={qtoks})")
        if q["expected_doc_ids"] == "<none>":
            negative += 1
            if q["type"] == "stopword_only" and qtoks != []:
                fail(f"{q['query_id']}: stopword-only query has tokens {qtoks}")
            if matched:
                fail(f"{q['query_id']}: negative query returned {matched}")
        else:
            positive += 1
            if not qtoks:
                fail(f"{q['query_id']}: positive query has no tokens")
            for d in exp:
                expected_qrels.add((q["query_id"], d, "1"))

    actual_qrels = {(r["query_id"], r["doc_id"], r["relevance"]) for r in qrels}
    if actual_qrels != expected_qrels:
        fail(f"qrels mismatch: extra={sorted(actual_qrels - expected_qrels)} missing={sorted(expected_qrels - actual_qrels)}")
    if len(qrels) != len(actual_qrels) or len(qrels) != 25:
        fail(f"qrels rows/duplicates: {len(qrels)} / {len(actual_qrels)}")
    if positive != 23 or negative != 2:
        fail(f"query split mismatch: positive={positive}, negative={negative}")

    val = manifest["validation"]
    if val.get("failures"):
        fail(f"manifest contains validation failures: {val['failures']}")
    if val.get("positive_queries_exact_match_set") != 23:
        fail("manifest positive_queries_exact_match_set != 23")
    if val.get("baseline_upper_bound_recall", 1.0) >= 0.5:
        fail("manifest baseline upper bound >= 0.5")
    return len(corpus), len(queries), len(qrels), positive, negative


def main():
    failures = []

    def fail(msg):
        failures.append(msg)

    try:
        manifest, n_files = check_manifest(fail)
        bd = load_builder()
        counts = check_sqlite(manifest, bd, fail)
        g = check_golden(bd, fail)
        default_list = check_stopwords(bd, manifest, fail)
        c, q, qr, pos, neg = check_eval(bd, manifest, fail)
        # وجود ملفات التراخيص والمصادر الأساسية
        for rel in ["LICENSES/Apache-2.0.txt", "LICENSES/MIT-stopwords-iso.txt",
                    "LICENSES/BSD-3-Clause.txt", "sources/README.md", "eval/README.md"]:
            if not (DATA / rel).is_file():
                fail(f"missing required file: {rel}")
    except Exception as exc:  # أي استثناء = فشل تحقق
        import traceback
        traceback.print_exc()
        print(f"VALIDATION ERROR: {exc!r}")
        sys.exit(2)

    print("== data validation summary ==")
    print(f"manifest: {n_files} files hashed; sources={len(manifest['sources'])}")
    print(f"sqlite: {len(counts)} tables, counts={counts}")
    print(f"golden: norm={g['normalization']} stem={g['stemming']} tokenizer={g['tokenizer']} "
          f"analyzer={g['analyzer']} edge={g['edge']}")
    print(f"stopwords: default={len(default_list)} (union of lucene=88 + curated=49 + iso=432; unique)")
    print(f"eval: corpus={c} queries={q} (positive={pos}, negative={neg}) qrels={qr}")
    if failures:
        print("VALIDATION FAILURES:")
        for f in failures:
            print("  -", f)
        sys.exit(1)
    print("DATA PACKAGE VALID")


if __name__ == "__main__":
    main()
