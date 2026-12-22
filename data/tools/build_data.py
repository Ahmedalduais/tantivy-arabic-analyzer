#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""
build_data.py — مُولِّد حزمة بيانات المشروع tantivy-arabic-analyzer.

الاستخدام (من جذر المشروع):
    python -X utf8 data/tools/build_data.py

يقرأ المصادر الخام من data/sources/ ويولّد:
  data/stopwords/*, data/golden/*, data/lexicon/*, data/eval/qrels.tsv,
  data/arabic-data.sqlite, data/manifest.json

ويشغّل تحققًا مرجعيًا (Lucene parity) يفشل بسطر أوامر غير صفري عند أي خلل.
يتطلب Python 3.9+ والمكتبة القياسية فقط (بلا إنترنت).
"""

from __future__ import annotations

import hashlib
import json
import os
import re
import shutil
import sqlite3
import sys
import unicodedata
from datetime import datetime, timezone
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
DATA = ROOT / "data"
SOURCES = DATA / "sources"
GOLDEN = DATA / "golden"
STOPWORDS = DATA / "stopwords"
LEXICON = DATA / "lexicon"
EVAL = DATA / "eval"
SQLITE_PATH = DATA / "arabic-data.sqlite"
MANIFEST_PATH = DATA / "manifest.json"
RETRIEVED = "2026-12-21"

# ---------------------------------------------------------------------------
# 1) المرجع اللغوي: خيارات التطبيع، المقطّع، التطبيع، التجذيع الخفيف
# ---------------------------------------------------------------------------

DEFAULT_OPTS = {
    "strip_diacritics": True,
    "strip_tatweel": True,
    "normalize_alef": True,
    "normalize_ta_marbuta": True,
    "normalize_alef_maksura": True,
    "lowercase_latin": True,
    "normalize_digits": True,
}
NO_OPTS = {k: False for k in DEFAULT_OPTS}

TATWEEL = "\u0640"
DIACRITICS_STRIP = {
    "\u064B", "\u064C", "\u064D", "\u064E", "\u064F", "\u0650", "\u0651", "\u0652", "\u0670",
}
# يحتفظ المقطّع بعلامات الجمع العربية U+064B–U+065F + الألف الخنجرية U+0670 داخل الرمز
# حتى يستطيع NFC إعادة تركيب الصيغ المفككة (مثل ا + U+0654 ← أ) قبل التطبيع.
TOKEN_KEEP = {chr(c) for c in range(0x064B, 0x0660)} | {"\u0670", TATWEEL}
ALEF_MAP = {"\u0622": "\u0627", "\u0623": "\u0627", "\u0625": "\u0627", "\u0671": "\u0627"}

AR_PREFIXES = ["ال", "وال", "بال", "كال", "فال", "لل", "و"]
AR_SUFFIXES = ["ها", "ان", "ات", "ون", "ين", "يه", "ية", "ه", "ة", "ي"]


def dedupe(seq):
    out, seen = [], set()
    for x in seq:
        if x not in seen:
            seen.add(x)
            out.append(x)
    return out


def merge_opts(overrides=None):
    opts = dict(DEFAULT_OPTS)
    if overrides:
        for k, v in overrides.items():
            if k not in opts:
                raise KeyError(f"unknown option: {k}")
            opts[k] = bool(v)
    return opts


def parse_options(options):
    """'default' أو 'default;strip_diacritics=false;...' ← dict overrides"""
    ov = {}
    if not options or options == "default":
        return ov
    for part in options.split(";"):
        part = part.strip()
        if not part or part == "default":
            continue
        k, _, v = part.partition("=")
        if v.lower() not in ("true", "false"):
            raise ValueError(f"bad option value: {part}")
        ov[k] = v.lower() == "true"
    return ov


def format_options(ov):
    if not ov:
        return "default"
    return "default;" + ";".join(f"{k}={str(v).lower()}" for k, v in ov.items())


def tokenize(text):
    tokens, cur = [], []
    for ch in text:
        if ch.isalnum() or ch in TOKEN_KEEP:
            cur.append(ch)
        elif cur:
            tokens.append("".join(cur))
            cur = []
    if cur:
        tokens.append("".join(cur))
    return tokens


def normalize(word, overrides=None):
    opts = merge_opts(overrides)
    s = unicodedata.normalize("NFC", word)
    out = []
    for ch in s:
        if opts["strip_diacritics"] and ch in DIACRITICS_STRIP:
            continue
        if opts["strip_tatweel"] and ch == TATWEEL:
            continue
        if opts["normalize_alef"] and ch in ALEF_MAP:
            ch = ALEF_MAP[ch]
        elif opts["normalize_alef_maksura"] and ch == "\u0649":
            ch = "\u064A"
        elif opts["normalize_ta_marbuta"] and ch == "\u0629":
            ch = "\u0647"
        elif opts["lowercase_latin"] and "A" <= ch <= "Z":
            ch = chr(ord(ch) + 32)
        elif opts["normalize_digits"] and "\u0660" <= ch <= "\u0669":
            ch = chr(ord("0") + ord(ch) - 0x0660)
        elif opts["normalize_digits"] and "\u06F0" <= ch <= "\u06F9":
            ch = chr(ord("0") + ord(ch) - 0x06F0)
        out.append(ch)
    return "".join(out)


def lucene_normalize_exact(word):
    """نقل حرفي لـ ArabicNormalizer في Lucene (للتحقق المرجعي فقط)."""
    out = []
    for ch in word:
        if ch in ("\u0622", "\u0623", "\u0625"):
            out.append("\u0627")
        elif ch == "\u0649":
            out.append("\u064A")
        elif ch == "\u0629":
            out.append("\u0647")
        elif ch == TATWEEL or "\u064B" <= ch <= "\u0652":
            continue
        else:
            out.append(ch)
    return "".join(out)


def _prefix_ok(s, p):
    n = len(s)
    if len(p) == 1 and n < 4:
        return False
    if n < len(p) + 2:
        return False
    return s.startswith(p)


def _suffix_ok(s, suf):
    return len(s) >= len(suf) + 2 and s.endswith(suf)


def light_stem(word):
    """نقل حرفي لـ ArabicStemmer (Light Stemmer) في Lucene."""
    s = word
    for p in AR_PREFIXES:
        if _prefix_ok(s, p):
            s = s[len(p):]
            break
    for suf in AR_SUFFIXES:
        if _suffix_ok(s, suf):
            s = s[: -len(suf)]
    return s


def analyze(text, preset="arabic_search", stopset=None, opts=None, use_stem=None):
    """المحلل المرجعي. presets: minimal | lucene_compatible | arabic_search"""
    if preset == "minimal":
        # تقطيع فقط: لا NFC ولا تطبيع ولا وقف ولا تجذيع
        return tokenize(text)
    elif preset == "lucene_compatible":
        opts = merge_opts() if opts is None else opts
        stopset = LUCENE_NORM_SET if stopset is None else stopset
        use_stem = True if use_stem is None else use_stem
    elif preset == "arabic_search":
        opts = merge_opts() if opts is None else opts
        stopset = DEFAULT_SET if stopset is None else stopset
        use_stem = True if use_stem is None else use_stem
    else:
        raise ValueError(f"unknown preset: {preset}")
    out = []
    for tok in tokenize(text):
        norm = normalize(tok, opts)
        if not norm:
            continue
        if norm in stopset:
            continue
        if use_stem:
            norm = light_stem(norm)
        out.append(norm)
    return out


# ---------------------------------------------------------------------------
# 2) أدوات الترميز والكتابة
# ---------------------------------------------------------------------------


def read_words(path):
    words = []
    with open(path, encoding="utf-8") as f:
        for line in f:
            w = line.strip()
            if w and not w.startswith("#"):
                words.append(w)
    return words


def write_lines(path, lines):
    path.parent.mkdir(parents=True, exist_ok=True)
    with open(path, "w", encoding="utf-8", newline="\n") as f:
        for line in lines:
            f.write(line + "\n")


def write_tsv(path, header, rows):
    path.parent.mkdir(parents=True, exist_ok=True)
    with open(path, "w", encoding="utf-8", newline="\n") as f:
        f.write("\t".join(header) + "\n")
        for row in rows:
            f.write("\t".join(str(c) for c in row) + "\n")


def read_tsv(path, expected_header=None):
    with open(path, encoding="utf-8", newline="") as f:
        raw = f.read()
    lines = raw.split("\n")
    if lines and lines[-1] == "":
        lines.pop()
    header = lines[0].split("\t")
    if expected_header is not None and header != expected_header:
        raise ValueError(f"{path}: unexpected header {header}")
    rows = []
    for line in lines[1:]:
        parts = line.split("\t")
        if len(parts) != len(header):
            raise ValueError(f"{path}: bad column count in line: {line!r}")
        rows.append(dict(zip(header, parts)))
    return rows


def enc(text):
    """ترميز نص للـ TSV: فارغ ← <empty>؛ يهرّب \\n \\t \\r \\\\ وكل محارف Cc/Cf كـ \\uXXXX."""
    if text == "":
        return "<empty>"
    out = []
    for ch in text:
        if ch == "\\":
            out.append("\\\\")
        elif ch == "\n":
            out.append("\\n")
        elif ch == "\r":
            out.append("\\r")
        elif ch == "\t":
            out.append("\\t")
        elif unicodedata.category(ch) in ("Cc", "Cf", "Co", "Cs"):
            out.append("\\u%04x" % ord(ch))
        else:
            out.append(ch)
    return "".join(out)


def format_tokens(tokens):
    return "|".join(tokens) if tokens else "<empty>"


def sha256_file(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 16), b""):
            h.update(chunk)
    return h.hexdigest()


# ---------------------------------------------------------------------------
# 3) البيانات الأصلية (curated) للحزمة
# ---------------------------------------------------------------------------

PROJECT_NORM_CASES = [
    ("ٱلْكِتَاب", None, "ألف الوصل U+0671 + تشكيل (امتداد فوق Lucene)"),
    ("هَٰذَا", None, "ألف خنجرية U+0670 (امتداد فوق Lucene)"),
    ("مَكْتَبَة", None, "توحيد التاء المربوطة مع التشكيل"),
    ("مُصْطَفَى", None, "توحيد الألف المقصورة مع التشكيل"),
    ("الْأَسْئِلَة", None, "ؤ/ئ تبقى كما هي"),
    ("سُؤَال", None, "الهمزة على الواو لا تُوحَّد"),
    ("رَئِيس", None, "الهمزة على الياء لا تُوحَّد"),
    ("٠١٢٣٤٥٦٧٨٩", None, "أرقام عربية-هندية U+0660–U+0669"),
    ("۰۱۲۳۴۵۶۷۸۹", None, "أرقام عربية-هندية ممتدة U+06F0–U+06F9"),
    ("Hello", None, "حروف لاتينية كبيرة ← صغيرة"),
    ("RUST", None, "حروف لاتينية كبيرة ← صغيرة"),
    ("ا\u0654حمد", None, "NFC يعيد تركيب (ا + همزة فوق) ← أ ← ا"),
    ("ا\u0655براهيم", None, "NFC يعيد تركيب (ا + همزة تحت) ← إ ← ا"),
    ("ا\u0653دم", None, "NFC يعيد تركيب (ا + مدة) ← آ ← ا"),
    ("ي\u0654", None, "NFC يعيد تركيب (ي + همزة فوق) ← ئ (تبقى)"),
    ("َُِ", None, "حركات فقط ← رمز فارغ"),
    ("ـ", None, "تطويل فقط ← رمز فارغ"),
    ("", None, "سلسلة فارغة"),
    ("كِتَاب", {"strip_diacritics": False}, "تعطيل إزالة التشكيل"),
    ("هَٰذَا", {"strip_diacritics": False}, "تعطيل إزالة التشكيل يُبقي الألف الخنجرية"),
    ("كـــتاب", {"strip_tatweel": False}, "تعطيل إزالة التطويل"),
    ("أحمد", {"normalize_alef": False}, "تعطيل توحيد الألف"),
    ("ٱلْكِتَاب", {"normalize_alef": False}, "تعطيل توحيد الألف يُبقي ٱ"),
    ("فاطمة", {"normalize_ta_marbuta": False}, "تعطيل توحيد التاء المربوطة"),
    ("بنى", {"normalize_alef_maksura": False}, "تعطيل توحيد الألف المقصورة"),
    ("Hello", {"lowercase_latin": False}, "تعطيل تصغير اللاتينية"),
    ("١٢٣", {"normalize_digits": False}, "تعطيل توحيد الأرقام"),
    ("۱۲۳", {"normalize_digits": False}, "تعطيل توحيد الأرقام"),
    ("أَحْمَد", {"strip_diacritics": False, "normalize_alef": False}, "تعطيل خيارين معًا"),
]

PROJECT_STEM_CASES = [
    ("كبيرة", None, "تاء مربوطة + لاحقة (Lucene TestArabicAnalyzer)"),
    ("مشروبات", None, "جمع مؤنث سالم (Lucene TestArabicAnalyzer)"),
    ("أمريكيين", None, "جمع مذكر سالم + همزة (Lucene TestArabicAnalyzer)"),
    ("امريكي", None, "لاحقة ياء (Lucene TestArabicAnalyzer)"),
    ("الكتاب", None, "سابقة التعريف (Lucene TestArabicAnalyzer)"),
    ("المكتبة", None, "تطبيع: المكتبه ← مكتب"),
    ("المكتبات", None, "تعريف + جمع مؤنث سالم"),
    ("المدرسون", None, "تعريف + جمع مذكر سالم"),
    ("المعلمات", None, "تعريف + جمع مؤنث سالم"),
    ("مصطفى", None, "بعد التطبيع: مصطفي ← مصطف"),
    ("وبالكتاب", None, "تمريرة واحدة (كسلوك Lucene): تُزال «و» فقط ← بالكتاب؛ لا إعادة تجذيع"),
    ("الذين", None, "بدون فلتر وقف: ال ← ذين (الفلتر يحذفها في المحلل)"),
    ("أيمانكم", None, "تطبيع الهمزة ثم لا تجذيع"),
    ("مكتبه", None, "لاحقة هاء"),
    ("جامعة", None, "تاء مربوطة ← ه ثم لاحقة ه"),
    ("الجامعات", None, "تعريف + جمع مؤنث سالم"),
    ("الطلاب", None, "تعريف"),
    ("للطلاب", None, "سابقة للـ"),
    ("الرياضة", None, "تعريف + تاء مربوطة"),
    ("الموسيقى", None, "تعريف + ألف مقصورة ← ياء ثم لاحقة ياء"),
    ("الزراعة", None, "تعريف + تاء مربوطة"),
    ("الطاقة", None, "تعريف + تاء مربوطة"),
    ("الرحلات", None, "تعريف + جمع مؤنث سالم"),
    ("رحلة", None, "تاء مربوطة ← ه ثم لاحقة ه"),
    ("المياه", None, "تعريف + لاحقة ه: مياه ← ميا (وكذلك استعلام مياه ← ميا)"),
    ("اللغة", None, "ال + لغه ← لغه ← لغ (جذع من حرفين)"),
    ("كتاب", None, "لا تغيير"),
    ("English", {"lowercase_latin": False}, "كلمة لاتينية بلا تغيير"),
]

PROJECT_ANALYZER_CASES = [
    ("arabic_search", "والكتابُ في المكتبةِ", "سابقة وال + وقف + تجذيع"),
    ("arabic_search", "مُصْطَفَى", "تطبيع ثم تجذيع"),
    ("arabic_search", "المدرسون", "جمع مذكر سالم"),
    ("arabic_search", "وبالكتاب", "تمريرة تجذيع واحدة: النتيجة بالكتاب (قيد موثق)"),
    ("arabic_search", "الذين", "كلمة وقف افتراضية ← لا رموز"),
    ("arabic_search", "من في على", "كلمات وقف فقط ← لا رموز"),
    ("arabic_search", "الزرافة", "كلمة غير موجودة في المدونة ← رمز زراف"),
    ("arabic_search", "هَٰذَا الكِتَابُ", "هذا وقف، الكتاب ← كتاب"),
    ("arabic_search", "والمكتبة", "سابقة وال + لاحقة ه"),
    ("arabic_search", "فالمدرسة", "سابقة فال + لاحقة ه"),
    ("arabic_search", "وكتب", "سابقة و (الطول 4 يسمح)"),
    ("arabic_search", "ـ", "تطويل فقط ← رمز فارغ يُسقط"),
    ("arabic_search", "َُِ", "حركات فقط ← رمز فارغ يُسقط"),
    ("arabic_search", "١٢٣", "توحيد الأرقام"),
    ("arabic_search", "Hello WORLD", "تصغير اللاتينية"),
    ("arabic_search", "ا\u0654حمد", "NFC ثم تطبيع الهمزة"),
    ("arabic_search", "سُؤَالٌ", "ؤ تبقى + إزالة التشكيل"),
    ("arabic_search", "رَئِيسٌ", "ئ تبقى + إزالة التشكيل"),
    ("arabic_search", "بالجامعة", "سابقة بال + تاء مربوطة"),
    ("arabic_search", "للطلاب", "سابقة لل"),
    ("arabic_search", "الموسيقى", "ألف مقصورة ← ياء + لاحقة ياء"),
    ("arabic_search", "الطاقة الشمسية", "عبارتان تُطبَّعان وتُجذَّعان"),
    ("lucene_compatible", "مكتبه", "نفس سلسلة التطبيع + التجذيع مع قائمة Lucene"),
    ("lucene_compatible", "الذين", "كلمة وقف في قائمة Lucene ← لا رموز"),
    ("lucene_compatible", "مُحَمَّدٌ", "إزالة تشكيل بلا تجذيع"),
    ("lucene_compatible", "الْقِرَاءَةُ", "تطبيع + تجذيع"),
    ("minimal", "كَتَبَ،", "تقطيع فقط: الحركات تبقى والترقيم يُحذف"),
    ("minimal", "الكتابُ", "تقطيع فقط بلا تطبيع"),
    ("minimal", "Hello", "تقطيع فقط بلا تصغير"),
    ("minimal", "١٢٣", "تقطيع فقط بلا توحيد أرقام"),
    ("minimal", "والكتابُ في المكتبةِ", "تقطيع فقط: 3 رموز"),
    ("minimal", "من في على", "تقطيع فقط: كلمات الوقف تبقى"),
]

TOKENIZER_CASES = [
    ("", "سلسلة فارغة"),
    ("   ", "مسافات فقط"),
    ("كَتَبَ،", "الحركات تبقى داخل الرمز، والفاصلة العربية تقطع"),
    ("الكتابُ في المكتبةِ", "ثلاثة رموز مشكولة"),
    ("محمد   علي", "مسافات متعددة لا تُنتج رموزًا فارغة"),
    ("abc_def", "الشرطة السفلية تقطع"),
    ("كتاب123", "حروف وأرقام ملتصقة = رمز واحد"),
    ("مرحبا ١٢٣", "أرقام عربية-هندية رموز مستقلة"),
    ("ـ", "التطويل رمز (يُسقطه المطبّع لاحقًا)"),
    ("َُِ", "الحركات وحدها رمز (يُسقطه المطبّع لاحقًا)"),
    ("«مرحبا» (بالعالم)!", "أقواس وعلامات تعجب لاتينية/عربية تقطع"),
    ("سؤال؟ جواب؛ نعم.", "علامة استفهام عربية وفاصلة منقوطة عربية"),
    ("مرحبا\u200cبالعالم", "ZWNJ فاصل في v0.1 (موثق)"),
    ("مرحبا\u200dبالعالم", "ZWJ فاصل في v0.1 (موثق)"),
    ("😀 مرحبا 🚀", "الإيموجي فاصل"),
    ("line1\nline2\ttab", "سطر جديد وتبويب"),
    ("مُحَمَّدٌ", "كلمة مشكولة بالكامل = رمز واحد"),
    ("1,234.56", "الفواصل العشرية والآلاف تقطع الأرقام"),
    ("a-b", "الشرطة تقطع"),
    ("___", "شرطات سفلية فقط = صفر رموز"),
    ("كتابٌ،قلمٌ؛ورقة", "ترقيم عربي بلا مسافات"),
    ("عربىEnglish123", "خلط عربي/لاتيني/أرقام = رمز واحد"),
    ("ٱلْحَمْدُ لِلَّهِ", "ألف وصلية وتشكيل داخل الرمز"),
    ("هَٰذَا", "ألف خنجرية داخل الرمز"),
    ("ا\u0654", "همزة مركبة U+0654 تبقى داخل الرمز حتى يعيد NFC تركيبها"),
    ("hello\r\nworld", "CRLF"),
    ("ـكتابـ", "تطويل في الطرفين داخل الرمز"),
    ("؟،؛", "ترقيم عربي فقط = صفر رموز"),
    ("مرحبا—بالعالم", "شرطة طويلة تقطع"),
    ("ا" * 200, "رمز طويل جدًا (200 حرف) لا يُقسَّم"),
]

EDGE_CASES = [
    ("tokenizer", "-", "", "سلسلة فارغة"),
    ("tokenizer", "-", "   \t\n  ", "مسافات ورموز تحكم فقط"),
    ("tokenizer", "-", "؟،؛!؟", "ترقيم فقط"),
    ("tokenizer", "-", "😀🚀", "إيموجي فقط"),
    ("tokenizer", "-", "مرحبا\u200cبالعالم", "ZWNJ يقسم الرمز (موثق)"),
    ("tokenizer", "-", "مرحبا\u200dبالعالم", "ZWJ يقسم الرمز (موثق)"),
    ("tokenizer", "-", "ا\u0654", "همزة U+0654 تبقى داخل الرمز"),
    ("tokenizer", "-", "َكتاب", "حركة بادئة تبقى داخل الرمز"),
    ("tokenizer", "-", "كتابٌ", "حركة لاحقة تبقى داخل الرمز"),
    ("tokenizer", "-", "عربي123English٤٥٦", "رمز مختلط واحد"),
    ("tokenizer", "-", "a" * 500, "رمز لاتيني طويل (500 حرف)"),
    ("normalize", "-", "", "فارغ"),
    ("normalize", "-", "ـ", "تطويل فقط ← فارغ"),
    ("normalize", "-", "َُِ", "حركات فقط ← فارغ"),
    ("normalize", "-", "كَتَّابٌ", "تشكيل متراكب (شدة + حركة)"),
    ("normalize", "-", "ا\u0654", "NFC: ا + همزة فوق ← أ ← ا"),
    ("normalize", "-", "ا\u0655", "NFC: ا + همزة تحت ← إ ← ا"),
    ("normalize", "-", "ا\u0653", "NFC: ا + مدة ← آ ← ا"),
    ("normalize", "-", "و\u0654", "NFC: و + همزة فوق ← ؤ (تبقى)"),
    ("normalize", "-", "ي\u0654", "NFC: ي + همزة فوق ← ئ (تبقى)"),
    ("normalize", "-", "٠١٢٣٤٥٦٧٨٩", "أرقام عربية-هندية"),
    ("normalize", "-", "۰۱۲۳۴۵۶۷۸۹", "أرقام عربية-هندية ممتدة"),
    ("normalize", "-", "XYZ", "لاتينية كبيرة"),
    ("normalize", "-", "ـكتابـ", "تطويل في الطرفين"),
    ("analyzer", "arabic_search", "ـ", "تطويل فقط ← لا رموز"),
    ("analyzer", "arabic_search", "َُِ", "حركات فقط ← لا رموز"),
    ("analyzer", "arabic_search", "؟،؛", "ترقيم فقط ← لا رموز"),
    ("analyzer", "arabic_search", "ا", "كلمة وقف أحادية (ا) ← لا رموز"),
    ("analyzer", "arabic_search", "و", "كلمة وقف أحادية (و) ← لا رموز"),
    ("analyzer", "arabic_search", "ف", "كلمة وقف أحادية (ف) ← لا رموز"),
    ("analyzer", "minimal", "ا", "بدون فلتر وقف: يبقى ا"),
    ("analyzer", "arabic_search", "كتاب\u200d", "ZWJ لاحق يُهمل كفاصل"),
    ("analyzer", "arabic_search", "ـكتابـ", "تطويل طرفي يُزال ← كتاب"),
    ("analyzer", "arabic_search", "ا" * 100 + "كتاب", "رمز طويل (104 أحرف) يعبر المحلل"),
    ("analyzer", "arabic_search", "", "سلسلة فارغة"),
    ("analyzer", "arabic_search", "   ", "مسافات فقط"),
]

SOURCES_TABLE = [
    ("sources/lucene-stopwords.txt",
     "https://github.com/apache/lucene/blob/main/lucene/analysis/common/src/resources/org/apache/lucene/analysis/ar/stopwords.txt",
     "BSD (Jacques Savoy; see LICENSES/BSD-3-Clause.txt)", RETRIEVED,
     "119 مدخلًا خامًا غير مُطبَّع؛ الترويسة الأصلية محفوظة"),
    ("sources/stopwords-iso-ar.json",
     "https://github.com/stopwords-iso/stopwords-iso/blob/master/stopwords-iso.json (key: ar)",
     "MIT (c) 2020 Gene Diaz; LICENSES/MIT-stopwords-iso.txt", RETRIEVED,
     "480 مدخلًا خامًا (منها 112 مشكولًا وعلامات ترقيم)"),
    ("sources/lucene-test-vectors.json",
     "https://github.com/apache/lucene/tree/main/lucene/analysis/common/src/test/org/apache/lucene/analysis/ar",
     "Apache-2.0; LICENSES/Apache-2.0.txt", RETRIEVED,
     "14 زوج تطبيع + 21 زوج تجذيع + 12 مثال محلل مستخرجة من TestArabic*.java"),
    ("sources/curated-stopwords-additions.txt",
     "project-original", "MIT OR Apache-2.0", RETRIEVED,
     "49 كلمة وظيفية أصلية تُدمج مع قائمتي Lucene وISO المطبَّعتين في القائمة الافتراضية"),
    ("eval/corpus.tsv", "project-original", "MIT OR Apache-2.0", RETRIEVED,
     "40 مستندًا عربيًا أصليًا في 12 مجالًا"),
    ("eval/queries.tsv", "project-original", "MIT OR Apache-2.0", RETRIEVED,
     "25 استعلامًا: 23 إيجابيًا + كلمات وقف فقط + سلبي"),
    ("eval/README.md", "project-original", "MIT OR Apache-2.0", RETRIEVED,
     "بروتوكول التقييم وشرح الأنواع وqrels"),
]

# ---------------------------------------------------------------------------
# 4) البناء
# ---------------------------------------------------------------------------


def build_lexicon():
    rows = []

    def add(cp, action, target, option, origin, note):
        ch = chr(cp)
        cp_s = f"U+{cp:04X}"
        if target is None:
            tcp_s, tch = "", ""
        else:
            tcp_s, tch = f"U+{target:04X}", chr(target)
        name = unicodedata.name(ch, "UNNAMED").title()
        rows.append({
            "codepoint": cp_s, "char": ch, "name": name, "action": action,
            "target_codepoint": tcp_s, "target_char": tch, "option": option,
            "origin": origin, "note": note,
        })

    add(0x0622, "map", 0x0627, "normalize_alef", "lucene", "ألف مع مدة")
    add(0x0623, "map", 0x0627, "normalize_alef", "lucene", "ألف مع همزة فوق")
    add(0x0625, "map", 0x0627, "normalize_alef", "lucene", "ألف مع همزة تحت")
    add(0x0671, "map", 0x0627, "normalize_alef", "project-extension", "ألف وصلية (غير موجودة في ArabicNormalizer في Lucene)")
    add(0x0649, "map", 0x064A, "normalize_alef_maksura", "lucene", "ألف مقصورة")
    add(0x0629, "map", 0x0647, "normalize_ta_marbuta", "lucene", "تاء مربوطة")
    add(0x0640, "delete", None, "strip_tatweel", "lucene", "تطويل")
    diac_names = [
        (0x064B, "Fathatan"), (0x064C, "Dammatan"), (0x064D, "Kasratan"),
        (0x064E, "Fatha"), (0x064F, "Damma"), (0x0650, "Kasra"),
        (0x0651, "Shadda"), (0x0652, "Sukun"),
    ]
    for cp, nm in diac_names:
        add(cp, "delete", None, "strip_diacritics", "lucene", nm)
    add(0x0670, "delete", None, "strip_diacritics", "project-extension", "ألف خنجرية فوقية (غير محذوفة في Lucene)")
    for i, cp in enumerate(range(0x0660, 0x066A)):
        add(cp, "map", ord("0") + i, "normalize_digits", "lucene-equivalent", "رقم عربي-هندي (يقابل DecimalDigitFilter)")
    for i, cp in enumerate(range(0x06F0, 0x06FA)):
        add(cp, "map", ord("0") + i, "normalize_digits", "project-extension", "رقم عربي-هندي ممتد (فارسي/أردي)")
    for cp in range(ord("A"), ord("Z") + 1):
        add(cp, "map", cp + 32, "lowercase_latin", "lucene-equivalent", "حرف لاتيني كبير (يقابل LowerCaseFilter)")
    for cp, nm, note in [
        (0x0624, "Waw with hamza above", "لا تُوحَّد افتراضيًا"),
        (0x0626, "Yeh with hamza above", "لا تُوحَّد افتراضيًا"),
        (0x0621, "Hamza", "لا تُغيَّر"),
    ]:
        add(cp, "keep", None, "-", "lucene", note)
    return rows


TOKENIZER_RULES = [
    ("letter_or_digit", "char::is_alphanumeric() = Alphabetic + Numeric (N: Nd/Nl/No) (Rust)", "word", "يشمل الحروف العربية واللاتينية والأرقام العربية-الهندية واللاتينية"),
    ("tatweel", "U+0640", "word", "يبقى داخل الرمز؛ يُزيله NormalizationFilter لاحقًا"),
    ("arabic_combining_marks", "U+064B–U+065F", "word", "تبقى داخل الرمز ليعيد NFC تركيب الصيغ المفككة؛ 064B–0652 تُحذف لاحقًا"),
    ("superscript_alef", "U+0670", "word", "يبقى داخل الرمز؛ يُحذف لاحقًا مع strip_diacritics"),
    ("zwnj_zwj", "U+200C U+200D", "delimiter", "قيد v0.1 موثق: يفصل الرمز إلى رمزين (مرشح للتحسين في Icebox)"),
    ("arabic_punctuation", "U+060C U+061B U+061F U+066A–U+066D", "delimiter", "الفاصلة والفاصلة المنقوطة والاستفهام العربية وغيرها"),
    ("latin_digits_and_punct", "ASCII digits are alphanumeric; punctuation is delimiter", "mixed", "1,234.56 ← ثلاثة رموز؛ a-b ← رمزان"),
    ("underscore", "U+005F", "delimiter", "abc_def ← رمزان"),
    ("whitespace_and_controls", "Unicode White_Space + Cc", "delimiter", "مسافات، تبويب، CR، LF"),
    ("emoji_and_symbols", "Unicode So/Sk/Sc etc.", "delimiter", "الإيموجي ورموز العملات لا تدخل الرموز"),
    ("non_arabic_marks", "combining marks outside U+064B–U+065F / U+0670", "delimiter", "مثل U+0301 اللاتيني؛ موثق ومقصود في v0.1"),
]


def main():
    failures = []

    def require(cond, msg):
        if not cond:
            failures.append(msg)

    raw_lucene = read_words(SOURCES / "lucene-stopwords.txt")
    iso_raw = json.loads((SOURCES / "stopwords-iso-ar.json").read_text(encoding="utf-8"))
    curated = read_words(SOURCES / "curated-stopwords-additions.txt")
    vectors = json.loads((SOURCES / "lucene-test-vectors.json").read_text(encoding="utf-8"))

    lucene_norm = dedupe([normalize(w) for w in raw_lucene])
    iso_norm_all = [normalize(w) for w in iso_raw]
    iso_norm = dedupe([w for w in iso_norm_all if w and w.isalnum()])
    curated_norm = dedupe([normalize(w) for w in curated])
    # القائمة الافتراضية = اتحاد Lucene المطبَّعة + الإضافات الأصلية + قائمة ISO المطبَّعة بلا تكرار
    # (قرار المالك 2026-12-23: إضافة كلمات ISO غير المكررة إلى الافتراضية).
    default_list = dedupe(lucene_norm + curated_norm + iso_norm)

    require(len(raw_lucene) == 119, f"lucene raw count {len(raw_lucene)} != 119")
    require(len(iso_raw) == 480, f"iso raw count {len(iso_raw)} != 480")
    require(len(curated) == 49, f"curated count {len(curated)} != 49")
    require(len(lucene_norm) == 88, f"lucene normalized count {len(lucene_norm)} != 88")
    require(len(iso_norm) == 432, f"iso normalized count {len(iso_norm)} != 432")
    require(len(curated_norm) == 49, f"curated normalized unique {len(curated_norm)} != 49")
    require(len(default_list) == 442, f"default list size {len(default_list)} != 442")
    require(set(default_list) == set(lucene_norm) | set(curated_norm) | set(iso_norm),
            "default list is not the union of lucene, curated, and iso normalized lists")
    require(len(set(default_list)) == len(default_list), "default list has duplicates")
    require(all(w and normalize(w) == w for w in default_list), "default list contains a non-normalized word")

    # المجموعتان المستخدمتان في المحلل المرجعي
    global LUCENE_NORM_SET, DEFAULT_SET
    LUCENE_NORM_SET = set(lucene_norm)
    DEFAULT_SET = set(default_list)

    # ---------------- stopwords files ----------------
    shutil.copyfile(SOURCES / "lucene-stopwords.txt", STOPWORDS / "lucene-ar-raw.txt")
    write_lines(STOPWORDS / "iso-ar-raw.txt", [enc(w) for w in iso_raw])
    write_lines(STOPWORDS / "lucene-ar-normalized.txt", lucene_norm)
    write_lines(STOPWORDS / "iso-ar-normalized.txt", iso_norm)
    write_lines(STOPWORDS / "default-ar.txt", default_list)

    union_norm = sorted(set(lucene_norm) | set(iso_norm) | set(curated_norm))
    merged_rows = []
    for w in union_norm:
        merged_rows.append([
            w,
            int(w in LUCENE_NORM_SET),
            int(w in set(iso_norm)),
            int(w in set(curated_norm)),
            int(w in DEFAULT_SET),
        ])
    write_tsv(STOPWORDS / "merged-normalized.tsv",
              ["word", "in_lucene", "in_iso", "in_curated", "in_default"], merged_rows)

    variant_rows = []
    for w in raw_lucene:
        variant_rows.append([enc(w), enc(normalize(w)), "lucene", int(normalize(w) in DEFAULT_SET)])
    for w in iso_raw:
        variant_rows.append([enc(w), enc(normalize(w)), "iso", int(normalize(w) in DEFAULT_SET)])
    for w in curated:
        variant_rows.append([enc(w), enc(normalize(w)), "curated", int(normalize(w) in DEFAULT_SET)])
    write_tsv(STOPWORDS / "variants.tsv",
              ["raw", "normalized", "source", "in_default"], variant_rows)

    # ---------------- lexicon files ----------------
    lex_rows = build_lexicon()
    lex_cols = ["codepoint", "char", "name", "action", "target_codepoint",
                "target_char", "option", "origin", "note"]
    write_tsv(LEXICON / "normalization-map.tsv", lex_cols,
              [[r[c] for c in lex_cols] for r in lex_rows])
    write_tsv(LEXICON / "tokenizer-rules.tsv",
              ["class", "codepoints", "role", "note"],
              [list(r) for r in TOKENIZER_RULES])

    # ---------------- golden: normalization ----------------
    norm_rows = []
    for i, pair in enumerate(vectors["normalization_pairs"], 1):
        inp, exp = pair["input"], pair["expected"]
        got = normalize(inp)
        got_exact = lucene_normalize_exact(inp)
        require(got == exp, f"Lucene norm pair failed (ours): {inp!r} -> {got!r} != {exp!r}")
        require(got_exact == exp, f"Lucene norm pair failed (exact): {inp!r} -> {got_exact!r} != {exp!r}")
        require(normalize(got) == got, f"normalization not idempotent on Lucene pair: {inp!r} -> {got!r} -> {normalize(got)!r}")
        norm_rows.append([f"n-luc-{i:02d}", enc(inp), enc(got), "default",
                          "lucene:TestArabicNormalizationFilter (Apache-2.0)", "زوج اختبار من Lucene"])
    for i, (inp, ov, note) in enumerate(PROJECT_NORM_CASES, 1):
        exp = normalize(inp, ov)
        require(normalize(exp, ov) == exp, f"normalization not idempotent (project): {inp!r} opts={ov} -> {exp!r} -> {normalize(exp, ov)!r}")
        norm_rows.append([f"n-proj-{i:02d}", enc(inp), enc(exp), format_options(ov or {}),
                          "project", note])
    write_tsv(GOLDEN / "normalization.tsv",
              ["id", "input", "expected", "options", "source", "note"], norm_rows)

    # ---------------- golden: stemming ----------------
    stem_rows = []
    stem_non_idempotent = []

    def record_stem_idempotence(inp, got):
        again = light_stem(got)
        if again != got:
            stem_non_idempotent.append(f"{inp} -> {got} -> {again}")

    for i, pair in enumerate(vectors["stemming_pairs"], 1):
        inp, exp = pair["input"], pair["expected"]
        ov = {"lowercase_latin": False} if inp == "English" else None
        got = light_stem(normalize(inp, ov))
        require(got == exp, f"Lucene stem pair failed: {inp!r} -> {got!r} != {exp!r}")
        record_stem_idempotence(inp, got)
        stem_rows.append([f"s-luc-{i:02d}", enc(inp), enc(got), format_options(ov or {}),
                          "lucene:TestArabicStemFilter (Apache-2.0)",
                          "المدخل خام؛ السلسلة: تطبيع ثم تجذيع خفيف"])
    for i, (inp, ov, note) in enumerate(PROJECT_STEM_CASES, 1):
        got = light_stem(normalize(inp, ov))
        record_stem_idempotence(inp, got)
        stem_rows.append([f"s-proj-{i:02d}", enc(inp), enc(got), format_options(ov or {}),
                          "project", note])
    # التجذيع الخفيف في Lucene ليس idempotent دائمًا (يمرّ على السوابق مرة واحدة ثم اللواحق مرة واحدة)؛
    # نوثّق مثالًا مؤكّدًا بدلًا من ادعاء العكس.
    require("وبالكتاب -> بالكتاب -> كتاب" in stem_non_idempotent,
            f"expected documented non-idempotence example missing; got {stem_non_idempotent}")
    write_tsv(GOLDEN / "stemming.tsv",
              ["id", "input", "expected", "options", "source", "note"], stem_rows)

    # ---------------- golden: tokenizer ----------------
    tok_rows = []
    for i, (inp, note) in enumerate(TOKENIZER_CASES, 1):
        toks = tokenize(inp)
        tok_rows.append([f"t{i:02d}", enc(inp), format_tokens(toks), "project", note])
    write_tsv(GOLDEN / "tokenizer.tsv",
              ["id", "input", "expected_tokens", "source", "note"], tok_rows)

    # ---------------- golden: analyzer ----------------
    ana_rows = []
    for i, ex in enumerate(vectors["analyzer_examples"], 1):
        inp, exp = ex["input"], ex["expected"]
        got = analyze(inp, "lucene_compatible")
        require(got == exp, f"Lucene analyzer example failed: {inp!r} -> {got!r} != {exp!r}")
        ana_rows.append([f"a-luc-{i:02d}", "lucene_compatible", enc(inp), format_tokens(got),
                         "lucene:TestArabicAnalyzer (Apache-2.0)",
                         "مثال من Lucene (قائمة الوقف الافتراضية مطبَّعة، والترتيب: تطبيع ← وقف ← تجذيع)"])
    for i, (preset, inp, note) in enumerate(PROJECT_ANALYZER_CASES, 1):
        got = analyze(inp, preset)
        ana_rows.append([f"a-proj-{i:02d}", preset, enc(inp), format_tokens(got),
                         "project", note])
    write_tsv(GOLDEN / "analyzer.tsv",
              ["id", "preset", "input", "expected_tokens", "source", "note"], ana_rows)

    # ---------------- golden: edge cases ----------------
    edge_rows = []
    for i, (stage, preset, inp, note) in enumerate(EDGE_CASES, 1):
        if stage == "tokenizer":
            expected = format_tokens(tokenize(inp))
        elif stage == "normalize":
            expected = enc(normalize(inp))
        elif stage == "analyzer":
            expected = format_tokens(analyze(inp, preset))
        else:
            raise ValueError(stage)
        edge_rows.append([f"e{i:02d}", stage, preset, enc(inp), expected, note])
    write_tsv(GOLDEN / "edge_cases.tsv",
              ["id", "stage", "preset", "input", "expected", "note"], edge_rows)

    # ---------------- eval: corpus + queries + qrels ----------------
    corpus_rows = read_tsv(EVAL / "corpus.tsv", ["doc_id", "category", "title", "body"])
    query_rows = read_tsv(EVAL / "queries.tsv",
                          ["query_id", "query", "type", "expected_doc_ids", "note"])
    doc_ids = [r["doc_id"] for r in corpus_rows]
    require(len(corpus_rows) == 40, f"corpus docs {len(corpus_rows)} != 40")
    require(len(set(doc_ids)) == len(doc_ids), "duplicate doc_id")
    require(len({r["category"] for r in corpus_rows}) == 12,
            f"corpus categories {len({r['category'] for r in corpus_rows})} != 12")
    require(len(query_rows) == 25, f"queries {len(query_rows)} != 25")
    require(len({q['query_id'] for q in query_rows}) == 25, "duplicate query_id")
    for r in corpus_rows:
        require(all(r[k] for k in ("doc_id", "category", "title", "body")),
                f"empty corpus field in {r['doc_id']}")
        require(all(not any(ch in r[k] for ch in "\t\n\r") for k in ("title", "body")),
                f"tab/newline in corpus {r['doc_id']}")

    doc_analysis = {
        r["doc_id"]: analyze(r["title"] + " " + r["body"], "arabic_search")
        for r in corpus_rows
    }
    qrels_rows = []
    positive = [q for q in query_rows if q["expected_doc_ids"] != "<none>"]
    negative = [q for q in query_rows if q["expected_doc_ids"] == "<none>"]
    require(len(negative) == 2, f"expected 2 negative queries, got {len(negative)}")

    match_exact_count = 0
    for q in query_rows:
        qtoks = analyze(q["query"], "arabic_search")
        exp_ids = [] if q["expected_doc_ids"] == "<none>" else q["expected_doc_ids"].split(",")
        for d in exp_ids:
            require(d in doc_ids, f"unknown doc {d} in {q['query_id']}")
        if q["expected_doc_ids"] == "<none>":
            if q["type"] == "stopword_only":
                require(qtoks == [], f"stopword-only query has tokens: {qtoks}")
                matched = [did for did in doc_ids if set(doc_analysis[did]) & set(qtoks)] if qtoks else []
                require(matched == [], f"stopword-only query matches docs {matched}")
            else:
                require(qtoks != [], f"negative query should still produce tokens: {q['query_id']}")
                matched = [did for did in doc_ids if set(doc_analysis[did]) & set(qtoks)]
                require(matched == [], f"negative query unexpectedly matches {matched}")
        else:
            require(qtoks != [], f"positive query has no tokens: {q['query_id']}")
            matched = [did for did in doc_ids if set(doc_analysis[did]) & set(qtoks)]
            require(set(matched) == set(exp_ids),
                    f"{q['query_id']} match set {matched} != expected {exp_ids} (tokens={qtoks})")
            if set(matched) == set(exp_ids):
                match_exact_count += 1
            for d in exp_ids:
                qrels_rows.append([q["query_id"], d, 1])

    require(match_exact_count == len(positive),
            f"only {match_exact_count}/{len(positive)} positive queries match expected sets exactly")
    qrels_rows.sort(key=lambda r: (r[0], r[1]))
    write_tsv(EVAL / "qrels.tsv", ["query_id", "doc_id", "relevance"], qrels_rows)

    # خط أساس تقديري (حد أعلى): SimpleTokenizer + lowercase فقط بلا تطبيع/وقف/تجذيع
    def baseline_tokens(text):
        toks, cur = [], []
        for ch in text:
            if ch.isalnum():
                cur.append(ch.lower())
            elif cur:
                toks.append("".join(cur))
                cur = []
        if cur:
            toks.append("".join(cur))
        return toks

    baseline_hits = 0
    baseline_hit_queries = []
    for q in positive:
        qb = set(baseline_tokens(q["query"]))
        exp_ids = q["expected_doc_ids"].split(",")
        hit = False
        for d in exp_ids:
            row = next(r for r in corpus_rows if r["doc_id"] == d)
            db = set(baseline_tokens(row["title"] + " " + row["body"]))
            if qb & db:
                hit = True
        if hit:
            baseline_hits += 1
            baseline_hit_queries.append(q["query_id"])
    baseline_upper = baseline_hits / len(positive) if positive else 0.0
    require(baseline_upper < 0.5,
            f"baseline upper bound too high: {baseline_upper:.3f} ({baseline_hit_queries})")

    # ---------------- SQLite ----------------
    if SQLITE_PATH.exists():
        SQLITE_PATH.unlink()
    con = sqlite3.connect(SQLITE_PATH)
    cur = con.cursor()
    cur.executescript("""
        CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);
        CREATE TABLE sources (file TEXT PRIMARY KEY, origin TEXT, license TEXT, retrieved TEXT, notes TEXT);
        CREATE TABLE lexicon_normalization (
            codepoint TEXT, char TEXT, name TEXT, action TEXT, target_codepoint TEXT,
            target_char TEXT, option TEXT, origin TEXT, note TEXT
        );
        CREATE TABLE lexicon_tokenizer (class TEXT, codepoints TEXT, role TEXT, note TEXT);
        CREATE TABLE stopwords (
            raw TEXT, normalized TEXT, source TEXT, in_default INTEGER
        );
        CREATE TABLE default_stopwords (word TEXT PRIMARY KEY);
        CREATE TABLE normalization_cases (
            id TEXT PRIMARY KEY, input TEXT, expected TEXT, options TEXT, source TEXT, note TEXT
        );
        CREATE TABLE stemming_cases (
            id TEXT PRIMARY KEY, input TEXT, expected TEXT, options TEXT, source TEXT, note TEXT
        );
        CREATE TABLE tokenizer_cases (
            id TEXT PRIMARY KEY, input TEXT, expected_tokens TEXT, source TEXT, note TEXT
        );
        CREATE TABLE analyzer_cases (
            id TEXT PRIMARY KEY, preset TEXT, input TEXT, expected_tokens TEXT, source TEXT, note TEXT
        );
        CREATE TABLE edge_cases (
            id TEXT PRIMARY KEY, stage TEXT, preset TEXT, input TEXT, expected TEXT, note TEXT
        );
        CREATE TABLE corpus (doc_id TEXT PRIMARY KEY, category TEXT, title TEXT, body TEXT);
        CREATE TABLE queries (
            query_id TEXT PRIMARY KEY, query TEXT, type TEXT, expected_doc_ids TEXT, note TEXT
        );
        CREATE TABLE qrels (
            query_id TEXT, doc_id TEXT, relevance INTEGER, PRIMARY KEY (query_id, doc_id)
        );
    """)
    meta = {
        "name": "tantivy-arabic-analyzer-data",
        "version": "1.0.0",
        "created": RETRIEVED,
        "tokens_legend": "<empty> = empty string / zero tokens; escapes: \\n \\t \\r \\\\ \\uXXXX",
    }
    cur.executemany("INSERT INTO meta VALUES (?, ?)", list(meta.items()))
    cur.executemany("INSERT INTO sources VALUES (?, ?, ?, ?, ?)", SOURCES_TABLE)
    cur.executemany(
        "INSERT INTO lexicon_normalization VALUES (:codepoint,:char,:name,:action,:target_codepoint,:target_char,:option,:origin,:note)",
        lex_rows)
    cur.executemany("INSERT INTO lexicon_tokenizer VALUES (?, ?, ?, ?)", TOKENIZER_RULES)
    cur.executemany(
        "INSERT INTO stopwords VALUES (?, ?, ?, ?)",
        [(w, normalize(w), "lucene", int(normalize(w) in DEFAULT_SET)) for w in raw_lucene]
        + [(w, normalize(w), "iso", int(normalize(w) in DEFAULT_SET)) for w in iso_raw]
        + [(w, normalize(w), "curated", int(normalize(w) in DEFAULT_SET)) for w in curated],
    )
    cur.executemany("INSERT INTO default_stopwords VALUES (?)", [(w,) for w in default_list])
    cur.executemany("INSERT INTO normalization_cases VALUES (?, ?, ?, ?, ?, ?)", norm_rows)
    cur.executemany("INSERT INTO stemming_cases VALUES (?, ?, ?, ?, ?, ?)", stem_rows)
    cur.executemany("INSERT INTO tokenizer_cases VALUES (?, ?, ?, ?, ?)", tok_rows)
    cur.executemany("INSERT INTO analyzer_cases VALUES (?, ?, ?, ?, ?, ?)", ana_rows)
    cur.executemany("INSERT INTO edge_cases VALUES (?, ?, ?, ?, ?, ?)", edge_rows)
    cur.executemany("INSERT INTO corpus VALUES (?, ?, ?, ?)",
                    [(r["doc_id"], r["category"], r["title"], r["body"]) for r in corpus_rows])
    cur.executemany("INSERT INTO queries VALUES (?, ?, ?, ?, ?)",
                    [(q["query_id"], q["query"], q["type"], q["expected_doc_ids"], q["note"]) for q in query_rows])
    cur.executemany("INSERT INTO qrels VALUES (?, ?, ?)", qrels_rows)
    con.commit()
    table_names = ["meta", "sources", "lexicon_normalization", "lexicon_tokenizer",
                   "stopwords", "default_stopwords", "normalization_cases", "stemming_cases",
                   "tokenizer_cases", "analyzer_cases", "edge_cases", "corpus", "queries", "qrels"]
    counts = {t: cur.execute(f"SELECT COUNT(*) FROM {t}").fetchone()[0] for t in table_names}
    con.close()

    require(len(counts) == 14, f"sqlite table count {len(counts)} != 14")
    require(counts["default_stopwords"] == len(default_list), "sqlite default count mismatch")
    require(counts["normalization_cases"] == len(norm_rows), "sqlite normalization count mismatch")
    require(counts["stemming_cases"] == len(stem_rows), "sqlite stemming count mismatch")
    require(counts["tokenizer_cases"] == len(tok_rows), "sqlite tokenizer count mismatch")
    require(counts["analyzer_cases"] == len(ana_rows), "sqlite analyzer count mismatch")
    require(counts["edge_cases"] == len(edge_rows), "sqlite edge count mismatch")
    require(counts["lexicon_normalization"] == len(lex_rows), "sqlite lexicon normalization count mismatch")
    require(counts["lexicon_tokenizer"] == len(TOKENIZER_RULES), "sqlite lexicon tokenizer count mismatch")
    require(counts["corpus"] == 40, "sqlite corpus count mismatch")
    require(counts["queries"] == 25, "sqlite queries count mismatch")
    require(counts["qrels"] == sum(len(q["expected_doc_ids"].split(",")) for q in positive),
            "sqlite qrels count mismatch")

    # ---------------- manifest ----------------
    # بصمات كل ملفات الحزمة (عدا manifest.json نفسه) للتحقق من عدم التلف بعد النقل/النسخ.
    tracked_files = []
    for p in sorted(DATA.rglob("*")):
        if not p.is_file():
            continue
        if p.resolve() == MANIFEST_PATH.resolve():
            continue
        if "__pycache__" in p.parts or p.suffix == ".pyc":
            continue
        rel = p.relative_to(ROOT).as_posix()
        tracked_files.append({"path": rel, "bytes": p.stat().st_size, "sha256": sha256_file(p)})
    tracked_files.sort(key=lambda x: x["path"])

    manifest = {
        "name": "tantivy-arabic-analyzer-data",
        "version": "1.0.0",
        "generated_at": datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
        "builder": "data/tools/build_data.py",
        "retrieved": RETRIEVED,
        "sources": [
            {"file": f, "origin": o, "license": lic, "retrieved": r, "notes": n}
            for f, o, lic, r, n in SOURCES_TABLE
        ],
        "counts": counts,
        "stopwords": {
            "lucene_raw": len(raw_lucene),
            "lucene_normalized": len(lucene_norm),
            "iso_raw": len(iso_raw),
            "iso_normalized_alnum": len(iso_norm),
            "curated_additions": len(curated_norm),
            "default": len(default_list),
        },
        "validation": {
            "lucene_normalization_pairs_passed": len(vectors["normalization_pairs"]),
            "lucene_stemming_pairs_passed": len(vectors["stemming_pairs"]),
            "lucene_analyzer_examples_passed": len(vectors["analyzer_examples"]),
            "normalization_idempotent": True,
            "light_stemming_idempotent": False,
            "light_stemming_non_idempotent_examples": stem_non_idempotent,
            "positive_queries": len(positive),
            "positive_queries_exact_match_set": match_exact_count,
            "negative_queries": len(negative),
            "baseline_any_token_hits": baseline_hits,
            "baseline_upper_bound_recall": round(baseline_upper, 4),
            "baseline_hit_queries": baseline_hit_queries,
            "failures": failures,
        },
        "sqlite": {
            "path": SQLITE_PATH.relative_to(ROOT).as_posix(),
            "bytes": SQLITE_PATH.stat().st_size,
            "sha256": sha256_file(SQLITE_PATH),
            "tables": counts,
        },
        "files": tracked_files,
        "notes": [
            "ملفات eval/corpus.tsv و eval/queries.tsv أصلية وليست مولّدة؛ يتحقق البنّاء منها فقط. أما eval/qrels.tsv فمولّد.",
            "golden/*.tsv تُعاد كتابتها من المرجع البرمجي في هذا الملف؛ عدّل المرجع/القوائم ثم أعد التشغيل.",
            "SQLite مرآة استعلامية؛ المصدر القانوني هو TSV والملفات النصية.",
            "التجذيع الخفيف ليس idempotent دائمًا (مثال: وبالكتاب ← بالكتاب ← كتاب)؛ التطبيع idempotent.",
        ],
    }
    MANIFEST_PATH.write_text(json.dumps(manifest, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")

    # ---------------- تقرير ----------------
    print("== data build summary ==")
    print(f"stopwords: lucene_raw={len(raw_lucene)} lucene_norm={len(lucene_norm)} "
          f"iso_raw={len(iso_raw)} iso_norm={len(iso_norm)} curated={len(curated_norm)} default={len(default_list)}")
    print(f"golden: norm={len(norm_rows)} stem={len(stem_rows)} tokenizer={len(tok_rows)} "
          f"analyzer={len(ana_rows)} edge={len(edge_rows)}")
    print(f"eval: corpus={len(corpus_rows)} queries={len(query_rows)} positive={len(positive)} "
          f"qrels={len(qrels_rows)} match_exact={match_exact_count}/{len(positive)}")
    print(f"baseline_upper_bound={baseline_upper:.3f} hit_queries={baseline_hit_queries}")
    print(f"sqlite: {SQLITE_PATH} ({SQLITE_PATH.stat().st_size} bytes) counts={counts}")
    if failures:
        print("VALIDATION FAILURES:")
        for f in failures:
            print("  -", f)
        sys.exit(1)
    print("ALL VALIDATIONS PASSED")


if __name__ == "__main__":
    main()
