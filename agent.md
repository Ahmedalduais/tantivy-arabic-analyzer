# agent.md — خطة تنفيذ «المحلل العربي لمحرك البحث Tantivy»

> **المشروع:** `tantivy-arabic-analyzer` — صندوق أدوات عربي (Tokenizer + Filters) يُركَّب في مكتبة البحث Tantivy فيعطي فهرسة وبحثًا عربيين صحيحين.
> **تاريخ إنشاء الخطة:** 2026-12-21
> **الإصدار المستهدف:** v0.1.0
> **الفرع الرئيسي:** `main`
> **المستودع:** https://github.com/Ahmedalduais/tantivy-arabic-analyzer
> **اسم الكرت:** `tantivy-arabic-analyzer` (تم التحقق بتاريخ 2026-12-21 أنه غير محجوز على crates.io؛ و`tantivy-arabic` غير محجوز أيضًا كبديل)
> **الإصدارات المرجعية وقت وضع الخطة:** `tantivy = 0.27.0`، `tantivy-tokenizer-api = 0.7.0`
> **حزمة البيانات:** جاهزة ومتحقَّق منها آليًا في `data/` (انظر `data/README.md` و`data/eval/README.md`): 442 كلمة وقف افتراضية (اتحاد Lucene والإضافات وISO بلا تكرار)، 202 حالة ذهبية، مدونة 40 مستندًا، 25 استعلامًا، SQLite، تراخيص، وسكربتَا بناء وتحقق.

---

## 0) دليل الرموز وكيفية تحديث الحالة

| الرمز | اللون | المعنى | شكل المهمة في الملف |
|---|---|---|---|
| ⬜ | أبيض | لم يبدأ | `- [ ] ⬜ نص المهمة` |
| 🟨 | أصفر | قيد العمل | `- [ ] 🟨 نص المهمة` |
| 🟩 | أخضر | منجز | `- [x] 🟩 نص المهمة` |

**قواعد التحديث (مهمة للمنفّذ والمساعد):**

1. لا تحذف أي سطر من الخطة؛ غيّر الرمز/المربع فقط.
2. عند بدء سبرنت: غيّر حالة السبرنت إلى 🟨، وأول مهمة تبدأها إلى 🟨.
3. لا تُعلَّم مهمة 🟩 إلا بعد نجاح اختباراتها المذكورة تحتها.
4. لا يُعلَّم السبرنت 🟩 إلا بعد نجاح **بوابة القبول** كاملةً (`- [x] 🟩` لكل اختبارات نهاية السبرنت).
5. سجّل التاريخ في حقلي `ابدأ:` و`انتهى:` في رأس السبرنت.
6. لكل سبرنت commit واحد على الأقل بالصيغة `S<رقم>: <وصف قصير>` ووسم Git بالصيغة `sprint-<رقم>`.
7. كل سبرنت ينتهي بتحديث **لوحة التقدم** (القسم 8) وحفظ ملاحظات **التغذية الراجعة** (القسم 10).
8. عند إضافة اكتشاف جديد: أضفه لقائمة المهام في السبرنت الحالي أو لـ Icebox (القسم 12)، ولا توسّع نطاق السبرنت الجاري.

---

## 1) الرؤية والهدف (Product Goal)

**الرؤية:** أن يصبح البحث النصي العربي في مكتبة Tantivy يعمل «كما يتوقع المتحدث بالعربية»: تكتب «احمد» فيجد «أحمد»، وتكتب «مكتبه» فيجد «المكتبة»، مهما اختلف التشكيل أو الهمزات أو السوابق.

**هدف المنتج v0.1.0:** كرت Rust واحد منشور، مُختبَر، وموثّق، يوفّر `ArabicAnalyzer` جاهزًا للتسجيل في Tantivy بسطرين، مع أدلة أداء وجودة بحث بالأرقام.

**المشكلة اليوم:** Tantivy لا يملك محللًا عربيًا جاهزًا. القطع متفرقة:
- `tantivy-stemmers` (طرف ثالث، آخر إصدار 0.4.0 بتاريخ 2024-06-27): فيه خاصية `arabic` للتجذيع فقط وغير مفعّلة افتراضيًا.
- `rust-stemmers` (التي يعتمد عليها Stemmer الافتراضي في Tantivy): متوقفة عن التحديث منذ 2019.
- `charabia` (فريق Meilisearch): تقطيع/تطبيع عام متعدد اللغات، ليس محللًا لـ Tantivy.
- `nass`: مشروع صغير جدًا مخصص لنصوص القرآن.
- لا يوجد أي كرت باسم `tantivy-arabic-analyzer` أو `tantivy-arabic` (تحقق crates.io: 404).

---

## 2) الأدلة التي تبرر الفرصة

| الدليل | القيمة (2026-12-21) |
|---|---|
| Tantivy مستخدم بكثافة | 25,346,682 تنزيلًا كليًا / 6,805,799 في آخر 90 يومًا |
| Tantivy نشط | آخر تحديث 2026-10-17 (v0.27.0) |
| Lucene (جافا) يملك محللًا عربيًا رسميًا | `ArabicAnalyzer` = تطبيع + كلمات وقف + تجذيع خفيف (مرجع قابل للمقارنة) |
| محلل عربي جاهز لـ Tantivy | غير موجود |
| `tantivy-stemmers` | 116,550 تنزيلًا كليًا، آخر إصدار 2024-06-27، `arabic` خاصية اختيارية |
| الطلب على إعادة تشكيل النص العربي (Python) | `arabic-reshaper` 7.3M/شهر (مؤشر على حجم حاجة التعامل مع العربية) |

---

## 3) المستخدمون وسيناريوهات الاستخدام

| المستخدم | ما يريده | السيناريو |
|---|---|---|
| مطوّر Rust يبني أداة ملاحظات/أرشيف مستندات | بحث عربي «يفهم» اختلاف الكتابة | فهرس لمستندات وقواعد بيانات عربية |
| فريق يبني موقع محتوى عربي (Articles/FAQ) | دقة استرجاع أعلى دون إعداد يدوي | `QueryParser` + حقل بـ tokenizer `arabic` |
| مهندس بيانات يبحث في سجلات ومراسلات | إزالة كلمات الوقف وتوحيد الهمزات | فهرسة بريد/محاضر جلسات |
| مساهم في مشاريع Rust | بناء على كرت نظيف موثّق | استخدام الكرت أو اقتراح دمجه في `tantivy-stemmers` لاحقًا |

---

## 4) النطاق وغير النطاق

**داخل النطاق (v0.1.0):**
- تقطيع عربي يحترم الحركات وعلامات الترقيم العربية.
- تطبيع: إزالة التشكيل والتطويل، توحيد الألف (أ/إ/آ/ٱ ← ا)، التاء المربوطة (ة ← ه)، الألف المقصورة (ى ← ي)، الأرقام العربية-الهندية (٠–٩ و۰–۹ ← 0–9)، وتصغير الحروف اللاتينية (A–Z ← a–z) — كلها قابلة للتفعيل/التعطيل.
- كلمات وقف عربية (قائمة افتراضية جاهزة من 442 كلمة في `data/stopwords/default-ar.txt` + قائمة مخصصة).
- تجذيع خفيف (Light Stemmer) مستوحى من خوارزمية Lucene.
- تجذيع Snowball اختياري خلف feature اسمه `snowball`.
- `ArabicAnalyzer` + Builder + Presets + تسجيل في `Index`.
- اختبارات وحدة + تكامل + خاصية + تقييم جودة + قياسات أداء.
- توثيق وREADME وأمثلة، ونشر v0.1.0.

**خارج النطاق الآن (إلى Icebox):**
- ML أو تشكيل آلي بالنماذج العصبية (diacritization).
- اللهجات العربية، المرادفات، توسيع الاستعلام.
- تجذيع جذري (Root-based/ISRI) أو محلل صرفي كامل.
- روابط Python (PyO3) أو WASM (تأتي بعد v0.1.0 إن طُلبت).
- إعادة كتابة محرك بحث أو تعديل Tantivy نفسه (نكتفي بالكرت + اقتراح تعاون لاحق).

---

## 5) المقاييس (Definition of Success)

1. **الجودة:** Recall@5 على مجموعة التقييم (القسم S11) ≥ 0.90 بمحللنا، وأعلى بوضوح من المحلل الافتراضي البسيط.
2. **الصلابة:** صفر panics في اختبارات الخاصية/الحدود؛ كل الاختبارات خضراء على stable وMSRV.
3. **الأداء:** ≥ 200k كلمة/ثانية في التحليل على جهاز التطوير (يُضبط الرقم بعد أول قياس في S12، ويُسجَّل خط الأساس) — تحقق في S12 (مراجعة 2026-12-24): وسيط الجولات المتبادلة **1,189,887** كلمة/ث غير مشكول و**781,568** مشكول عند 10k (و1.16M–1.21M عبر أحجام 1k–20k)، وخط الأساس والأرقام الخام في `benches/README.md` و`benches/data/s12_measurements.json`.
4. **الاكتمال:** 100% من مهام السبرنتات 0–14 منجزة، وv0.1.0 منشور.
5. **التغذية الراجعة:** 5 ملاحظات خارجية على الأقل بعد الإطلاق (S15).

---

## 6) منهجية العمل (سكرم خفيف)

### الأدوار
- **مالك المنتج (Product Owner):** أنت — ترتّب الأولويات وتجيب على أسئلة التغذية الراجعة.
- **المنفّذ (Team):** أنت + المساعد الذكي (الكتابة والاختبارات والمراجعة).
- **مراجعة الجودة:** المساعد يراجع كل PR/commit قبل إغلاق المهمة.

### طول السبرنت
1–3 أيام عمل. عدد السبرنتات لا يهم؛ المهم أن كل سبرنت يُنتج **شيئًا قابلًا للتجربة** ويولّد **تغذية راجعة**.

### أحداث السبرنت (خفيفة)
| الحدث | متى | المدة | المخرج |
|---|---|---|---|
| تخطيط السبرنت (Planning) | بداية السبرنت | 10–15 دقيقة | تأكيد الهدف والمهام وتفعيل أول مهمة 🟨 |
| المتابعة اليومية (Daily) | يوميًا | 3–5 دقائق | ما أُنجز، ما التالي، أي عائق (تُكتب في تعليق commit/دفتر) |
| مراجعة السبرنت (Review) | نهاية السبرنت | 10 دقائق | تشغيل الاختبارات + عرض المخرَج + الإجابة على أسئلة التغذية الراجعة |
| استرجاع السبرنت (Retro) | نهاية السبرنت | 5–10 دقائق | «استمر / توقف / ابدأ» + تحسين واحد للسبرنت التالي |

### Definition of Ready (متى تكون المهمة جاهزة للبدء؟)
- الهدف مكتوب بوضوح ولها معيار قبول قابل للاختبار.
- ملفات العمل المتوقعة معروفة.
- الاعتماديات (إن وُجدت) جاهزة.

### Definition of Done (بوابة إغلاق كل مهمة/سبرنت)
- [ ] الكود يعمل ويمر `cargo test`.
- [ ] لا تحذيرات: `cargo clippy --all-targets -- -D warnings` و`cargo fmt --check` نظيفان.
- [ ] اختبارات المهمة مضافة وتمر (والاختبار يفشل فعلًا قبل الإصلاح إن كان إصلاحًا لخطأ).
- [ ] التوثيق (rustdoc/README) مُحدَّث إن تغيّر السلوك.
- [ ] حالة المربعات واللوحة محدّثة، وcommit + tag موجودان.

---

## 7) المعمارية المقترحة

### مخطط التدفق (نفس السلسلة تُستخدم للفهرسة وللاستعلام)

```
نص خام ──► ArabicTokenizer ──► NormalizationFilter ──► StopWordFilter ──► StemmerFilter ──► رموز نهائية
            (تقطيع)            (تشكيل/تطويل/توحيد)       (حذف الشائع)      (خفيف أو Snowball)
```

### جدول المراحل

| # | المرحلة | المدخل | المخرج | ملاحظات |
|---|---|---|---|---|
| 1 | `ArabicTokenizer` | نص خام | رموز مع `offset_from/offset_to/position` | الحركات لا تقطع الرمز (وفق `data/lexicon/tokenizer-rules.tsv`) |
| 2 | `NormalizationFilter` | رمز | رمز مُطبّع | NFC ← إزالة تشكيل/تطويل ← توحيد ألف/ة/ى/أرقام/لاتينية؛ offsets تغطي مدى الأصل |
| 3 | `StopWordFilter` | رمز مُطبّع | يُحذف أو يمر | القائمة مخزّنة بصيغة مُطبّعة (`data/stopwords/default-ar.txt`) |
| 4 | `StemmerFilter` | رمز مُطبّع | جذع | خفيف افتراضيًا (نقل حرفي لـ Lucene)، أو Snowball خلف feature |

### شجرة ملفات المشروع

```
tantivy-arabic-analyzer/
├── Cargo.toml
├── README.md
├── CHANGELOG.md
├── LICENSE-MIT
├── LICENSE-APACHE
├── rustfmt.toml
├── .gitignore
├── .github/workflows/ci.yml
├── data/                    # حزمة البيانات الجاهزة والمتحقَّق منها (قبل S0؛ راجع data/README.md)
│   ├── README.md
│   ├── manifest.json        # بصمات SHA-256 لكل ملفات الحزمة + الأعداد + نتائج التحقق
│   ├── arabic-data.sqlite   # مرآة استعلامية (14 جدولًا)
│   ├── sources/             # لقطات Lucene/stopwords-iso + الإضافات الأصلية + README بالروابط والتراخيص
│   ├── LICENSES/            # Apache-2.0.txt · BSD-3-Clause.txt · MIT-stopwords-iso.txt
│   ├── stopwords/           # default-ar.txt (442) · lucene-ar-normalized.txt (88) · iso-ar-normalized.txt (432)
│   ├── lexicon/             # normalization-map.tsv (65) · tokenizer-rules.tsv (11)
│   ├── golden/              # normalization (43) · stemming (49) · tokenizer (30) · analyzer (44) · edge_cases (36)
│   ├── eval/                # corpus.tsv (40) · queries.tsv (25) · qrels.tsv (25) · README.md · report.md (يُنشأ في S11)
│   └── tools/               # build_data.py (المولّد المرجعي) · validate_data.py (تحقق مستقل)
├── src/
│   ├── lib.rs              # إعادة التصدير + توثيق عام
│   ├── analyzer.rs         # ArabicAnalyzer + Builder + register
│   ├── config.rs           # ArabicAnalyzerConfig + presets
│   ├── tokenizer.rs        # ArabicTokenizer + TokenStream
│   ├── normalize.rs        # NormalizationFilter + خياراته
│   ├── stopwords.rs        # AR_STOPWORDS + StopWordFilter
│   └── stemmer/
│       ├── mod.rs          # StemmerKind + StemmerFilter
│       ├── light.rs        # التجذيع الخفيف
│       └── snowball.rs     # خلف feature = "snowball"
├── examples/
│   ├── basic.rs            # طباعة رموز جملة
│   └── search.rs           # فهرس صغير + استعلامات
├── cli/                     # أداة سطر أوامر تفاعلية لتجربة المقطّع (بطلب المالك، خارج السبرنتات)
│   ├── Cargo.toml           # عضو workspace: tantivy-arabic-cli (bin: arabic-cli)
│   ├── README.md            # طريقة التشغيل
│   ├── src/main.rs          # الوضع التفاعلي + وضع الوسائط + :q/:help
│   └── tests/cli.rs         # اختبارات تكامل للـ CLI
├── tests/
│   ├── tokenizer.rs
│   ├── normalization.rs
│   ├── stopwords.rs
│   ├── stemming.rs
│   ├── analyzer_chain.rs
│   ├── tantivy_integration.rs
│   ├── edge_cases.rs
│   └── evaluation.rs
├── benches/
│   ├── analyze_bench.rs
│   ├── index_bench.rs
│   ├── memory_bench.rs       # عدّاد تخصيص + ذروة RSS
│   ├── common/ (mod.rs, index.rs)
│   ├── data/s12_measurements.json
│   ├── charts/throughput.svg
│   ├── render_chart.py
│   └── README.md
└── FEEDBACK.md             # سجل ملاحظات المجتمع
```

### هيكل الاستخدام (المستخدم النهائي)

```rust
use tantivy::schema::*;
use tantivy::Index;
use tantivy_arabic_analyzer::{ArabicAnalyzer, StemmerKind};

let analyzer = ArabicAnalyzer::builder()
    .strip_diacritics(true)          // إزالة الحركات
    .strip_tatweel(true)             // إزالة التطويل
    .normalize_alef(true)            // أ إ آ ٱ → ا
    .normalize_ta_marbuta(true)      // ة → ه
    .normalize_alef_maksura(true)    // ى → ي
    .lowercase_latin(true)           // A–Z → a–z (مكافئ LowerCaseFilter)
    .normalize_digits(true)          // ٠–٩ و۰–۹ → 0–9 (مكافئ DecimalDigitFilter)
    .with_default_stopwords(true)    // قائمة كلمات الوقف
    .with_stemmer(StemmerKind::Light) // أو StemmerKind::Snowball مع feature = "snowball"
    .build();

let mut sb = Schema::builder();
let text = sb.add_text_field(
    "text",
    TextOptions::default().set_tokenizer("arabic"), // اسم المحلل المُسجَّل
);
let index = Index::create_in_dir("index", sb.build())?;
index.tokenizers().register("arabic", analyzer); // سطر واحد

// QueryParser::for_index(&index, vec![text]) سيستخدم نفس المحلل تلقائيًا
```

### القرارات التصميمية الافتراضية (قابلة للنقاش في التغذية الراجعة)

1. **offsets** تشير دائمًا إلى النص الأصل قبل التطبيع.
2. الرمز الذي يصبح فارغًا بعد التطبيع (مثل رمز يتكوّن من تشكيل فقط) **يُسقط** ولا يمر.
3. ترتيب المراحل ثابت: تطبيع ← وقف ← تجذيع (مقصود؛ يخالف Lucene الذي يطابق الوقف قبل التطبيع لأن قائمته غير مطبَّعة).
4. الهمزة المفردة (ؤ/ئ) **لا تُوحَّد افتراضيًا**؛ تُترك خيارًا مستقبليًا.
5. `lowercase_latin` و`normalize_digits` مفعّلان افتراضيًا لمطابقة Lucene (`LowerCaseFilter` + `DecimalDigitFilter`)، وقابلان للتعطيل مثل بقية الخيارات.
6. **`ة ← ه` و`ى ← ي` معطّلان افتراضيًا** بقرار المالك (تغذية S3: «غير مقبول لأنه يفسد المعنى»)؛ يبقيان خيارين opt-in عبر `normalize_ta_marbuta(true)` و`normalize_alef_maksura(true)`.
7. التطبيع يطبّق NFC لكل رمز قبل التصفية، ثم تُقارن النتيجة المُطبَّعة بقائمة الوقف المخزّنة مُطبَّعة؛ ومطابقة الوقف تضيف تسوية بحث `ى → ي` فقط لتوافق القوائم المولّدة، دون توحيد `ة` (يبقى `ة` و`ه` متمايزين).
8. التجذيع الخفيف هو الافتراضي؛ Snowball خلف feature. الخوارزمية الخفيفة تنقل سلوك Lucene حرفيًا (بادئة واحدة ثم تمريرة لواحق واحدة)، وليست idempotent دائمًا.
9. نسخة Rust: edition 2024، وMSRV يُضبط في S0 وفق ما يتطلبه `tantivy 0.27.0`.
10. **حزمة البيانات في `data/` هي المرجع الملزم للاختبارات** (قوائم الوقف، خريطة التطبيع، golden، مدونة التقييم). لا تُعدّل ملفاتها المولّدة يدويًا؛ عدّل المصدر ثم شغّل `build_data.py` ثم `validate_data.py`.
11. **قرار المالك (2026-12-23):** أُضيفت كل كلمات ISO المطبَّعة الفريدة (432) إلى القائمة الافتراضية بعد حذف التكرار، فأصبحت 442 = 88 Lucene + 49 مضافة + 305 من ISO فقط (المشترك 127). حُدِّث المولّد والتحقق وأُعيد توليد `data/`؛ تبقى `ISO_AR_STOPWORDS` و`with_iso_stopwords` لاستخدام قائمة ISO وحدها عند تعطيل/استبدال الافتراضية.

### 7.1) حزمة البيانات الجاهزة (أُعدّت قبل S0)

كل الكلمات والقوائم والحالات والمدونة التي تحتاجها السبرنتات موجودة محليًا ومتحقَّق منها؛ لا حاجة للبحث اليدوي أثناء التنفيذ. التفاصيل الكاملة في `data/README.md`، وبروتوكول التقييم في `data/eval/README.md`، والبصمات في `data/manifest.json`.

| المسار | المحتوى | يستخدمه |
|---|---|---|
| `data/stopwords/default-ar.txt` | **442** كلمة وقف افتراضية مطبّعة وفريدة: اتحاد بلا تكرار لـ 88 من Lucene بعد التطبيع + 49 إضافة أصلية + 432 من ISO المطبَّعة (305 من ISO فقط؛ قرار المالك 2026-12-23) | S4، S7، S10 |
| `data/stopwords/lucene-ar-normalized.txt` · `iso-ar-normalized.txt` | قائمة Lucene المطبَّعة (88) لـ `lucene_compatible`؛ وقائمة stopwords-iso المطبَّعة (432 من 480 خامًا) مدمجة الآن في الافتراضية وتبقى ملفًا مستقلًا للاستخدام الاختياري | S4، S7 |
| `data/lexicon/normalization-map.tsv` · `tokenizer-rules.tsv` | خريطة التطبيع (65 نقطة/قاعدة) وقواعد المقطّع (11 قاعدة) | S1–S3، S10 |
| `data/golden/*.tsv` | **202 صفًا**: `normalization` (43 = 14 Lucene + 29 مشروعًا) · `stemming` (49 = 21 Lucene + 28 مشروعًا) · `tokenizer` (30) · `analyzer` (44 = 12 Lucene + 32 مشروعًا) · `edge_cases` (36) | S1–S10 |
| `data/eval/corpus.tsv` · `queries.tsv` · `qrels.tsv` | مدونة أصلية: 40 مستندًا في 12 مجالًا؛ 25 استعلامًا (23 إيجابيًا + كلمات وقف فقط + سلبي)؛ 25 زوج (استعلام، مستند) | S8، S11 |
| `data/sources/` · `data/LICENSES/` | اللقطات الخام (Lucene stopwords BSD، stopwords-iso MIT، متجهات اختبار Lucene Apache-2.0) ونصوص التراخيص | S1–S6، S13 |
| `data/arabic-data.sqlite` | مرآة استعلامية لكل ما سبق (14 جدولًا) | اختياري للاستعلام السريع |
| `data/tools/build_data.py` · `validate_data.py` | المولّد المرجعي (بايثون 3.9+، مكتبة قياسية، بلا إنترنت) + تحقق مستقل بعد البناء/النقل | S0 وما بعده |

**قواعد استخدام الحزمة:**
- أمر التحقق دائمًا: `python -X utf8 data/tools/build_data.py` (يطبع `ALL VALIDATIONS PASSED`) ثم `python -X utf8 data/tools/validate_data.py` (يطبع `DATA PACKAGE VALID`).
- **الترميز في TSV:** `<empty>` = سلسلة فارغة/صفر رموز؛ `|` يفصل الرموز؛ الهروب `\n` `\t` `\r` `\\` `\uXXXX` في أعمدة `input`/`expected` (فكّه قبل الاختبار). التفاصيل في `data/README.md`.
- **الخيارات في TSV:** `default` = الافتراضي؛ `default;k=v;...` = ابدأ من الافتراضي ثم بدّل المفاتيح المذكورة.
- **الـ presets الثلاثة:** `arabic_search` (الافتراضي = كل الخيارات + قائمة 442 + تجذيع خفيف)، `lucene_compatible` (نفس الخيارات + قائمة Lucene المطبَّعة 88 + تجذيع خفيف؛ الترتيب تطبيع ← وقف ← تجذيع)، `minimal` (تقطيع فقط بلا NFC/تطبيع/وقف/تجذيع).
- **التحقق المرجعي المنجز:** 14/14 تطبيع، 21/21 تجذيع، 12/12 مثال محلل من Lucene؛ 23/23 استعلامًا إيجابيًا يطابق مجموعة `qrels` بالضبط؛ الاستعلامات السالبة لا تطابق شيئًا؛ التطبيع idempotent على الـ43 حالة؛ والتجذيع الخفيف **ليس** idempotent دائمًا (`وبالكتاب ← بالكتاب ← كتاب`) وهذا موثّق.
- **خط الأساس:** Proxy في البنّاء (تقطيع+تصغير بلا تطبيع/وقف/تجذيع) = 0.000 حدًّا أعلى تقديريًا؛ القياس الفعلي بـ Tantivy مطلوب في S11.
- **مستبعد قصدًا:** بيانات اختبار Snowball العربية (`snowball-data/arabic/*`) لأنها GPLv3+؛ خوارزمية Snowball نفسها BSD-3-Clause وتبقى مرجع S6 بأمثلة نكتبها بأنفسنا.

---

## 8) لوحة التقدم

**الحالة العامة للمشروع:** 🟩 مكتمل حتى S14 (S12 مكتمل 🟩 بتاريخ 2026-12-23 مع CI أخضر: التشغيل [51211925671](https://github.com/Ahmedalduais/tantivy-arabic-analyzer/actions/runs/51211925671)؛ ثم روجع بتاريخ 2026-12-24 استجابةً لملاحظات المالك: قياس بصمة الذاكرة + 5/7 جولات متبادلة + فصل الاستعلامات الرئيسية/التشخيصية + أعمدة تشتت على الرسم الأبيض — CI المراجعة أخضر: التشغيل [51463647013](https://github.com/Ahmedalduais/tantivy-arabic-analyzer/actions/runs/51463647013)؛ S13 — التوثيق والتغليف مكتمل 🟩 بتاريخ 2026-12-24 (README كامل + أمثلة rustdoc لكل عنصر pub + CHANGELOG 0.1.0 + حزمة 78 ملفًا تبني بـ cargo package) وCI أخضر: التشغيل [51469071257](https://github.com/Ahmedalduais/tantivy-arabic-analyzer/actions/runs/51469071257)؛ S14 — CI الصارم والإصدار v0.1.0 مكتمل 🟩 بتاريخ 2026-12-24: CI أخضر على stable و1.88.0: التشغيل [51472658407](https://github.com/Ahmedalduais/tantivy-arabic-analyzer/actions/runs/51472658407)، fuzz ليلي مُتحقَّق منه يدويًا: التشغيل [51472727538](https://github.com/Ahmedalduais/tantivy-arabic-analyzer/actions/runs/51472727538)، وسم `v0.1.0`، و`cargo publish --dry-run` ناجح. التالي: S15 — النشر على crates.io بموافقة المالك وجمع التغذية الراجعة.)

| # | السبرنت | الهدف في سطر | الحالة | بدأ | انتهى | المخرَج |
|---|---|---|---|---|---|---|
| S0 | التهيئة | مستودع يبني وCI أخضر | 🟩 | 2026-12-22 | 2026-12-22 | هيكل + CI أخضر |
| S1 | ArabicTokenizer v0 | تقطيع عربي يحترم الحركات | 🟩 | 2026-12-22 | 2026-12-22 | ArabicTokenizer + مثال مقارنة |
| S2 | تطبيع: تشكيل وتطويل | إزالة الحركات والتطويل | 🟩 | 2026-12-22 | 2026-12-22 | NormalizationFilter + جدول 20 كلمة |
| S3 | تطبيع: توحيد الحروف | أ/إ/آ، ة، ى | 🟩 | 2026-12-22 | 2026-12-22 | توحيد الحروف + NFC + مقارنة Lucene |
| S4 | كلمات الوقف | حذف الكلمات الشائعة | 🟩 | 2026-12-22 | 2026-12-22 | StopWordFilter + 442 افتراضية (Lucene+مضافة+ISO؛ كانت 137 ثم أُضيفت ISO بقرار المالك 2026-12-23) + مثال عرض |
| S5 | التجذيع الخفيف | تقصير الكلمات للسوابق/اللواحق | 🟩 | 2026-12-23 | 2026-12-23 | StemmerFilter + light_stem + جدول 40 كلمة (مقارنة Lucene 40/40) + 86 اختبارًا |
| S6 | Snowball اختياري | feature اختياري | 🟩 | 2026-12-23 | 2026-12-23 | StemmerKind::Snowball + snowball_stem + جدول مقارنة 15 كلمة (Light/Snowball) + 87 اختبارًا افتراضيًا / 100 مع feature + CI أخضر |
| S7 | تجميع ArabicAnalyzer | Builder + تسجيل | 🟩 | 2026-12-23 | 2026-12-23 | ArabicAnalyzer + Builder + Config + presets (arabic_search/lucene_compatible/minimal) + تسجيل Tantivy + مثال basic + 107 اختبارًا افتراضيًا / 121 مع feature + CI أخضر |
| S8 | تكامل Tantivy + QueryParser | بحث فعلي يجد الصيغ المختلفة | 🟩 | 2026-12-23 | 2026-12-23 | `tests/tantivy_integration.rs` (4 اختبارات) + `examples/search.rs` + 25/25 مطابقة qrels على 40 مستندًا + 112 اختبارًا افتراضيًا / 126 مع feature + CI أخضر |
| S9 | الحالات الحدّية والصلابة | لا panics ولا offsets فاسدة | 🟩 | 2026-12-23 | 2026-12-23 | `tests/edge_cases.rs` (جدول 39 حالة + 36 golden حرفيًا + proptest 2×1024) + توثيق NFC/no-NFKC + مراجعة unwrap/panic + 122 اختبارًا افتراضيًا / 136 مع feature + CI أخضر |
| S10 | التكوين والتجربة | presets وتركيبات خيارات | 🟩 | 2026-12-23 | 2026-12-23 | `tests/configuration.rs` (13 اختبارًا: 8 تركيبات مراحل + 43 صف golden + تعطيل كل خيار) + rustdoc/doctest لكل خيار + `examples/configuration.rs` + README الخيارات والـ presets + 136 اختبارًا افتراضيًا / 150 مع feature + CI أخضر |
| S11 | تقييم الجودة على مدونة | Recall@5 قبل/بعد | 🟩 | 2026-12-23 | 2026-12-23 | `tests/evaluation.rs` (4 اختبارات: Recall@5 لمحللنا 1.0000 مقابل 0.0000 للافتراضي + q24/q25 + سلامة البيانات) + `data/eval/report.md` (جدول لكل استعلام + شرح الفشل + الفرق عن الحد التقديري) + 140 اختبارًا افتراضيًا / 154 مع feature + CI أخضر |
| S12 | القياسات والأداء | أرقام سرعة موثقة | 🟩 | 2026-12-23 | 2026-12-24 | Criterion (مراجعة 2026-12-24): تحليل 10k غير مشكول **1,189,887 كلمة/ث** (+31.8%، 5/5 جولات) ومشكول **781,568** (+38.8%) فوق هدف 200k + فهرس 4k في الذاكرة 53.59→44.98 ms (−16.1%، 7/7) + بصمة ذاكرة: طلبات تخصيص التحليل 3,156→528 (−83.3%) والفهرس 86,183→47,385 (−45.0%) + استعلامات رئيسية 1,000/4k وتشخيصية 100/40 **غير حاسمة** (مديات متداخلة) + أعمدة مدى أدنى–أقصى على الرسم الأبيض + 142 اختبارًا افتراضيًا / 156 مع feature + CI أخضر |
| S13 | التوثيق والتغليف | README + rustdoc + CHANGELOG | 🟩 | 2026-12-24 | 2026-12-24 | README كامل (المشكلة/الفكرة/التثبيت/بدء سريع مُختبَر/الخيارات/المصادر والتراخيص) + أمثلة rustdoc لكل عنصر pub (101/104 doctests) + CHANGELOG 0.1.0 + `Cargo.toml` نهائي + حزمة 78 ملفًا 1.0 MiB تبني بـ `cargo package` + 227 اختبارًا افتراضيًا / 242 مع feature + CI أخضر: [51469071257](https://github.com/Ahmedalduais/tantivy-arabic-analyzer/actions/runs/51469071257) |
| S14 | CI الصارم والإصدار 0.1.0 | وسم v0.1.0 وpublish dry-run | 🟩 | 2026-12-24 | 2026-12-24 | CI صارم (fmt/clippy/tests/no-default/all-features/snowball/doc -D warnings/validate data) على stable و1.88.0 + fuzz ليلي (analyze/normalize) + تغطية 96.70% أسطر + وسم v0.1.0 (78 ملفًا، 250.7 KiB مضغوطًا) + CI أخضر: [51472658407](https://github.com/Ahmedalduais/tantivy-arabic-analyzer/actions/runs/51472658407) |
| S15 | الإطلاق والتغذية الراجعة | نشر + جمع الملاحظات | ⬜ | — | — | FEEDBACK.md |

> **حزمة البيانات:** جاهزة ومتحقَّق منها في `data/` (ليست سبرنتًا، ولا تغيّر حالة أي سبرنت أعلاه).

---

## 9) السبرنتات التفصيلية

> كل سبرنت: **الحالة** تبدأ ⬜. لا تنسَ تحديثها عند البدء/الانتهاء.

---

### S0 — تهيئة المشروع والبنية التحتية
- **الحالة:** 🟩 | **المدة:** 0.5–1 يوم | **ابدأ:** 2026-12-22 | **انتهى:** 2026-12-22
- **هدف السبرنت:** مستودع Rust نظيف يبني ويمر الاختبارات وCI أخضر قبل كتابة أي منطق.
- **المخرَج (Increment):** هيكل المستودع + CI + commit أول + وسم `sprint-0`.

**المهام:**
- [x] 🟩 إنشاء الكرت: `cargo new --lib tantivy-arabic-analyzer` داخل مجلد المشروع.
- [x] 🟩 ضبط `Cargo.toml`: `edition = "2024"`، `license = "MIT OR Apache-2.0"`، description، keywords (`arabic`, `tantivy`, `tokenizer`, `search`, `nlp`)، categories (`text-processing`, `internationalization` — بدل `search` غير الصالحة في crates.io)، repository.
- [x] 🟩 إضافة `tantivy-tokenizer-api = "0.7"` كاعتمادية أساسية، و`tantivy = "0.27"` كاعتمادية تطوير (dev-dependency).
- [x] 🟩 إضافة `rust-toolchain.toml` أو `.rust-version` (MSRV) وفق ما يتطلبه `tantivy 0.27.0`.
- [x] 🟩 إنشاء `.github/workflows/ci.yml`: `fmt --check`، `clippy --all-targets -- -D warnings`، `cargo test` على stable وMSRV، وخطوة `python -X utf8 data/tools/validate_data.py` للتحقق من حزمة البيانات.
- [x] 🟩 إضافة الملفات: `LICENSE-MIT`، `LICENSE-APACHE`، `CHANGELOG.md` (إصدار 0.0.1 فارغ)، `rustfmt.toml`، `.gitignore`، `README.md` هيكلي.
- [x] 🟩 اختبار دخان في `src/lib.rs` (مستند توثيقي + اختبار وحدة بسيط).
- [x] 🟩 تضمين حزمة البيانات `data/` كما هي (مصادر، تراخيص، stopwords، lexicon، golden، eval، SQLite، manifest، أدوات) في أول commit دون تعديل الملفات المولّدة.
- [x] 🟩 أول commit (`S0: project scaffolding`) + وسم `sprint-0`.

**اختبارات نهاية السبرنت (بوابة القبول):**
- [x] 🟩 `cargo test` ينجح.
- [x] 🟩 `cargo fmt --check` نظيف.
- [x] 🟩 `cargo clippy --all-targets -- -D warnings` نظيف.
- [x] 🟩 CI أخضر على GitHub (stable + MSRV). — التشغيل [51142617945](https://github.com/Ahmedalduais/tantivy-arabic-analyzer/actions/runs/51142617945): `Test (stable)` ✓، `Test (1.88.0)` ✓، `Validate data package` ✓.
- [x] 🟩 `cargo package --list` يعرض الملفات المتوقعة بلا أخطاء.
- [x] 🟩 `python -X utf8 data/tools/build_data.py` يطبع `ALL VALIDATIONS PASSED`، و`python -X utf8 data/tools/validate_data.py` يطبع `DATA PACKAGE VALID` على النسخة المضمّنة في المستودع.

> **ملاحظة تنفيذ S0 (2026-12-22):** أُنجزت كل المهام وبوابة القبول كاملةً: `cargo test` (2/2)، `cargo fmt --check`، `cargo clippy --all-targets -- -D warnings`، `cargo package --list` (45 ملفًا: الحزمة + `data/` كاملة، بلا `agent.md`/`target`/`__pycache__`)، و`build_data.py` ← `ALL VALIDATIONS PASSED` ثم `validate_data.py` ← `DATA PACKAGE VALID`. أُنشئ المستودع العام https://github.com/Ahmedalduais/tantivy-arabic-analyzer ودُفع إليه `main` (commit `49cd75b`) والوسم `sprint-0`، وأول تشغيل لـ CI (run [51142617945](https://github.com/Ahmedalduais/tantivy-arabic-analyzer/actions/runs/51142617945)) أخضر بالكامل: `Test (stable)` ✓، `Test (1.88.0)` ✓ (MSRV متحقق فعليًا)، `Validate data package` ✓.
> **قرارات S0:** التهيئة تمت في جذر مجلد المشروع الحالي باسم الحزمة `tantivy-arabic-analyzer` (بدل مجلد فرعي) للحفاظ على `data/` في جذر الكرت. واستُبدلت الفئة `search` (غير موجودة في تصنيفات crates.io) بـ `internationalization` مع إبقاء `search` ككلمة مفتاحية. MSRV = **1.88** وفق `rust-version` في `tantivy 0.27.0`، والـ `rust-toolchain.toml` يثبّت 1.99.1 للتطوير المحلي، والـ CI يعمل على `stable` و`1.88.0` عبر `RUSTUP_TOOLCHAIN`. أُضيف `.gitattributes` يمنع تحويل أسطر ملفات `data/**` حفاظًا على بصمات `manifest.json`. اختُبر `cargo test` محليًا بنجاح (2/2) على 1.99.1 و1.92.0، أما 1.88.0 فتحقق منه CI على GitHub بنجاح (تعذّر إكمال تنزيل أداته محليًا)؛ والاعتماديات مقفولة بـ Cargo (152 حزمة) بأعلى إصدارات متوافقة مع Rust 1.88.

**عرض السبرنت (Demo):** [CI الأخضر](https://github.com/Ahmedalduais/tantivy-arabic-analyzer/actions/runs/51142617945) + المستودع https://github.com/Ahmedalduais/tantivy-arabic-analyzer + هيكل المجلدات (44 ملفًا متتبعًا).
**أسئلة التغذية الراجعة:** هل نعتمد اسم الكرت `tantivy-arabic-analyzer`؟ الترخيص MIT/Apache-2.0؟ MSRV مقبول؟

---

### S1 — ArabicTokenizer v0 (تقطيع يحترم الحركات)
- **الحالة:** 🟩 | **المدة:** 1–2 يوم | **ابدأ:** 2026-12-22 | **انتهى:** 2026-12-22
- **هدف السبرنت:** تحويل نص عربي خام إلى رموز صحيحة مع offsets سليمة.
- **المخرَج:** `src/tokenizer.rs` + `tests/tokenizer.rs` + مثال مقارنة مع `SimpleTokenizer`.

**المهام:**
- [x] 🟩 تنفيذ `ArabicTokenizer` (يستوفي `Tokenizer` من `tantivy-tokenizer-api`) يقطع عند: المسافات، وعلامات الترقيم العربية (`، ؛ ؟ » «`) واللاتينية، والرموز — وفق `data/lexicon/tokenizer-rules.tsv`.
- [x] 🟩 ضمان أن علامات الجمع العربية (U+064B–U+065F) والألف الخنجرية (U+0670) والتطويل (U+0640) **لا** تقطع الرمز (تُحذف U+064B–U+0652 وU+0670 وU+0640 لاحقًا في التطبيع، وتبقى U+0653–U+065F ليعيد NFC تركيبها).
- [x] 🟩 إبقاء الأرقام العربية-الهندية (٠–٩ و۰–۹) واللاتينية والكلمات اللاتينية رموزًا مستقلة.
- [x] 🟩 تعيين `position` تصاعديًا و`offset_from/offset_to` بالبايت على حدود UTF-8 الصحيحة.
- [x] 🟩 عدم إسقاط أي رمز غير فارغ، وتجاهل الفراغات فقط.
- [x] 🟩 إضافة اختبار مقارن يوثّق سلوك `SimpleTokenizer` الفعلي على النص المشكول مقابل `ArabicTokenizer` (اكتشاف S1: لا يفتّت الحركات في Tantivy 0.27؛ النتيجة تطابق — انظر ملاحظة S1).

**اختبارات نهاية السبرنت (بوابة القبول):**
- [x] 🟩 `"كَتَبَ،"` ← رمز واحد نصه `"كَتَبَ"` و`offset_from=0`.
- [x] 🟩 `"الكتابُ في المكتبةِ"` ← 3 رموز: `الكتابُ`، `في`، `المكتبةِ`.
- [x] 🟩 `"  محمد   علي  "` ← رمزان بلا رموز فراغ.
- [x] 🟩 `""` و`"   "` ← صفر رموز.
- [x] 🟩 `"كتاب123"` ← رمز واحد، و`"abc_def"` ← رمزان (`abc`، `def`) وفق `data/golden/tokenizer.tsv`.
- [x] 🟩 `"٠١٢٣ مرحبا"` ← رمزان: `"٠١٢٣"` و`"مرحبا"`.
- [x] 🟩 اختبار خاصية: لكل رمز `text[offset_from..offset_to]` صالح ويساوي جزءًا متسلسلًا من الأصل.
- [x] 🟩 لا panic على مدخلات: تطويل فقط، حركات فقط، ZWJ/ZWNJ، إيموجي.
- [x] 🟩 كل حالات `data/golden/tokenizer.tsv` (30) و`data/golden/edge_cases.tsv` (stage=tokenizer) تمر حرفيًا.

> **ملاحظة تنفيذ S1 (2026-12-22):** نُفّذ `ArabicTokenizer` و`ArabicTokenStream` في `src/tokenizer.rs` (مُصدَّران من جذر الكرت) وفق `tokenizer-rules.tsv`: الرمز سلسلة متصلة من `char::is_alphanumeric()` + التطويل U+0640 + علامات الجمع U+064B–U+065F + الألف الخنجرية U+0670، وكل ما عداها فاصل يُهمل. في `tests/tokenizer.rs` 11 اختبارًا: اختبارات البوابة التسعة + اختبار خاصية على 4000 سلسلة عشوائية (offset_from/offset_to حدود UTF-8، `text[from..to] == text`، لا إسقاط لحرف كلمة، positions متسلسلة) + اختبار مقارنة مع `SimpleTokenizer`. أُضيف `examples/compare_simple_tokenizer.rs` (جدول مقارنة قابل للتشغيل) وحُدّثت وثائق `lib.rs` و`README.md` و`CHANGELOG.md`.
> **اكتشاف S1 (تصحيح افتراض في الخطة):** `SimpleTokenizer` في Tantivy 0.27 **لا يفتّت** النص المشكول؛ لأن `char::is_alphanumeric()` في Rust يعتبر علامات الجمع العربية U+064B–U+065F والألف الخنجرية U+0670 والتطويل U+0640 أحرفًا ألفبائية. تحققنا من ذلك عمليًا (`examples/compare_simple_tokenizer.rs` واختبار المقارنة: تدفّقا الرموز متطابقان في النص المشكول)، لذا عُدّلت صياغة مهمة المقارنة وعرض السبرنت لتوثيق التطابق الفعلي بدل تفتيت غير موجود. تبقى قيمة `ArabicTokenizer` في أنه قاعدة عربية صريحة وموثّقة قابلة للتركيب مع فلاتر التطبيع/الوقف/التجذيع القادمة، وفي أن قواعده مثبتة باختبارات الحزمة الذهبية.
> **إضافة بطلب المالك (2026-12-22):** أُضيف مجلد `cli/` كعضو workspace (`tantivy-arabic-cli`، تنفيذي `arabic-cli`) لتجربة المقطّع يدويًا: `cargo run -p tantivy-arabic-cli` للوضع التفاعلي أو `cargo run -p tantivy-arabic-cli -- "الجملة"` لتمرير جملة مباشرة؛ يعرض الرموز مع `position` و`bytes` حدود UTF-8. هذا خارج نطاق السبرنتات ولا يغيّر حالة S1.
> **حالة S1:** كل المهام وبوابة القبول 🟩: `cargo test` ← 15 اختبارًا ناجحًا (3 وحدة + 11 تكامل + 1 doctest)، `cargo fmt --check` نظيف، `cargo clippy --all-targets -- -D warnings` نظيف، `cargo doc --no-deps` نظيف مع `-D warnings`، و`validate_data.py` ← `DATA PACKAGE VALID`. ودُمج الفرع `sprint/S1-arabic-tokenizer` في `main` (الـ commit `cb36015` موسوم `sprint-1`، والدمج `c6c8944`)، و[CI على GitHub](https://github.com/Ahmedalduais/tantivy-arabic-analyzer/actions/runs/51145933042) أخضر بالكامل: `Test (stable)` ✓، `Test (1.88.0)` ✓، `Validate data package` ✓.

**عرض السبرنت (Demo):** `cargo run --example compare_simple_tokenizer` ← جدول `SimpleTokenizer` مقابل `ArabicTokenizer` على جملة مشكولة، مع [CI الأخضر](https://github.com/Ahmedalduais/tantivy-arabic-analyzer/actions/runs/51145933042).
**أسئلة التغذية الراجعة:** هل نُبقي الحركات داخل الرمز (خطة S1) أم نفصلها؟ هل تريد رمزًا خاصًا للأرقام؟

---

### S2 — NormalizationFilter: التشكيل والتطويل
- **الحالة:** 🟩 | **المدة:** 1–2 يوم | **ابدأ:** 2026-12-22 | **انتهى:** 2026-12-22
- **هدف السبرنت:** إزالة الحركات والتطويل مع الحفاظ على offsets الأصلية.
- **المخرَج:** `src/normalize.rs` (الجزء الأول) + `tests/normalization.rs`.

**المهام:**
- [x] 🟩 تنفيذ `NormalizationFilter` كغلاف حول `TokenStream` يحذف التشكيل (U+064B–U+0652) والألف الخنجرية (U+0670) عند تفعيل الخيار.
- [x] 🟩 حذف التطويل U+0640 عند تفعيل الخيار.
- [x] 🟩 الحفاظ على `offset_from/offset_to` لتغطية النص الأصلي (وليس المُطبَّع).
- [x] 🟩 إسقاط الرمز إذا أصبح فارغًا بعد الحذف.
- [x] 🟩 خيارات مستقلة: `strip_diacritics`، `strip_tatweel` (كلاهما `true` افتراضيًا).

**اختبارات نهاية السبرنت (بوابة القبول):**
- [x] 🟩 `"كِتَاب"` ← `"كتاب"`.
- [x] 🟩 `"مُحَمَّد"` ← `"محمد"`.
- [x] 🟩 `"هَٰذَا"` ← `"هذا"` (حذف الألف الخنجرية U+0670)، ومع `strip_diacritics=false` تبقى كما هي.
- [x] 🟩 `"كـــتاب"` ← `"كتاب"`، و`"ـكتابـ"` ← `"كتاب"` (تطويل طرفي).
- [x] 🟩 `"ـ"` (تطويل فقط) ← صفر رموز.
- [x] 🟩 `"َُِ"` (حركات فقط) ← صفر رموز.
- [x] 🟩 تعطيل `strip_diacritics` يُبقي `"كِتَاب"` كما هو.
- [x] 🟩 تعطيل `strip_tatweel` يُبقي `"كـــتاب"` كما هو.
- [x] 🟩 idempotence: تطبيع المُطبَّع = المُطبَّع (على كل حالات `data/golden/normalization.tsv` الـ43، بما فيها المعطّلة الخيارات).
- [x] 🟩 offsets: الرمز `"كِتَاب"` يحمل `offset_to = 12` بالبايت (طول الأصل الفعلي؛ صُحِّح من 10 في الخطة — انظر ملاحظة S2).
- [x] 🟩 حالات التشكيل/التطويل/الخيارات في `data/golden/normalization.tsv` و`data/golden/edge_cases.tsv` (stage=normalize) تمر حرفيًا.

> **ملاحظة تنفيذ S2 (2026-12-22):** أُضيف `src/normalize.rs` ويعرّض `NormalizationFilter` (يستوفي `TokenFilter` من `tantivy-tokenizer-api`، فيُركَّب عبر `TextAnalyzer::builder(...).filter(...)`)، مع `NormalizationTokenizer<T>` و`NormalizationTokenStream<T>`، وكلها مُصدَّرة من جذر الكرت. الخياران `strip_diacritics` و`strip_tatweel` (كلاهما `true` افتراضيًا) قابلان للتبديل المستقل بأسلوب builder عبر `.strip_diacritics(bool)` و`.strip_tatweel(bool)` مع getters `strips_diacritics()`/`strips_tatweel()`. عند `strip_diacritics` تُحذف U+064B–U+0652 والألف الخنجرية U+0670، وعند `strip_tatweel` تُحذف U+0640؛ تبقى U+0653–U+065F كما هي ليعيد NFC تركيبها في S3. لا يُعدَّل `offset_from/offset_to/position/position_length` أبدًا، والرمز الذي يصبح فارغًا يُسقط من التدفق دون إعادة ترقيم الرموز الباقية (تبقى positions الأصلية بفواصلها، على عادة `StopWordFilter` في Tantivy)؛ يُعاد استخدام مخزن نصي واحد عبر الرموز والتدفقات لتجنّب تخصيص لكل رمز.
> **اختبارات S2:** في `tests/normalization.rs` 11 اختبارًا: الحذف الافتراضي للحركات (مع إبقاء U+0653–U+065F)، وتعطيل كل خيار، والتطويل الطرفي والداخلي، وإسقاط الرموز الفارغة مع بقاء positions الأصلية للرموز الناجية، وتغطية offsets للنص الأصلي (بما فيها `"كِتَاب"` ← `offset_to = 12` = `input.len()`)، وإعادة استخدام الفلتر عبر تدفقات متعددة، والتحقق الحرفي من 19 صفًا في `data/golden/normalization.tsv` و5 صفوف في `data/golden/edge_cases.tsv` (stage=normalize) تخص S2، واختبار idempotence على الـ43 صفًا كلها (الخيارات التي تخص S3 تُقرأ للتحقق من الصياغة فقط وتُهمل هنا)، واختبار خاصية على 1500 سلسلة عشوائية × 4 تركيبات خيارات يطابق مرجعًا مستقلًا ويتحقق من offsets/positions وحدود UTF-8 وعدم بقاء أي محرف محذوف. وفي `normalize.rs` اختبارا وحدة لحدود U+064B–U+0652/U+0670 وافتراضيات الخيارات. المجموع في الـ workspace: 35 اختبارًا ناجحًا (5 وحدة للكرت + 11 تطبيع + 11 مقطّع + 2 وحدة CLI + 3 تكامل CLI + 3 doctests)، و`cargo fmt --check` و`cargo clippy --workspace --all-targets -- -D warnings` و`cargo doc --no-deps` مع `-D warnings` نظيفة، و`validate_data.py` ← `DATA PACKAGE VALID`.
> **اكتشاف S2 (تصحيح رقم في الخطة):** الرمز `"كِتَاب"` في نص البوابة يحتوي 6 نقاط ترميز (ك، كسرة، ت، فتحة، ا، ب) = **12 بايت** وليس 10؛ لذلك `offset_to = 12` وهو طول الأصل الفعلي. عُدِّل الرقم في بند offsets (وبقي المبدأ: offsets تغطي النص الأصلي كاملًا). الصفوف الذهبية الـ43 في `normalization.tsv` قُسِّمت: 19 صفًا تخص S2 (حركات/تطويل/خياراتهما) تمر الآن، والـ24 الباقية (NFC وتوحيد الألف/ة/ى/الأرقام/اللاتينية) تخص S3؛ ومثلها حالات `edge_cases.tsv` (stage=normalize): 5 لـ S2 و8 لـ S3.
> **حالة S2:** كل المهام وبوابة القبول 🟩: `cargo test --workspace` ← 35 اختبارًا ناجحًا (5 وحدة للكرت + 11 تطبيع + 11 مقطّع + 2 وحدة CLI + 3 تكامل CLI + 3 doctests)، `cargo fmt --all -- --check` نظيف، `cargo clippy --workspace --all-targets -- -D warnings` نظيف، `cargo doc --no-deps` نظيف مع `-D warnings`، و`validate_data.py` ← `DATA PACKAGE VALID`. ودُمج الفرع `sprint/S2-normalization-diacritics` في `main` (الـ commit `f8c1bba` موسوم `sprint-2`، والدمج `1ccab15`)، و[CI على GitHub](https://github.com/Ahmedalduais/tantivy-arabic-analyzer/actions/runs/51155192297) أخضر بالكامل: `Test (stable)` ✓، `Test (1.88.0)` ✓، `Validate data package` ✓.

**عرض السبرنت (Demo):** `cargo run --example normalize_demo` ← جدول 20 كلمة: الأصل ← بعد `NormalizationFilter` (مع إظهار الرموز التي أصبحت فارغة وأُسقطت)، مع [CI الأخضر](https://github.com/Ahmedalduais/tantivy-arabic-analyzer/actions/runs/51155192297).
**أسئلة التغذية الراجعة:** هل تُسقط الرموز الفارغة تمامًا؟ هل موضع offsets الأصلية مفهوم/مناسب؟

---

### S3 — NormalizationFilter: توحيد الحروف وأشكال الهمزة
- **الحالة:** 🟩 | **المدة:** 1–2 يوم | **ابدأ:** 2026-12-22 | **انتهى:** 2026-12-22
- **هدف السبرنت:** جعل الصيغ الإملائية المختلفة للكلمة الواحدة تتقابل.
- **المخرَج:** استكمال `src/normalize.rs` + اختبارات التوحيد + جدول مقارنة مع Lucene.

**المهام:**
- [x] 🟩 توحيد الألف: `أ` `إ` `آ` `ٱ` ← `ا` (خيار `normalize_alef`).
- [x] 🟩 توحيد التاء المربوطة: خيار `normalize_ta_marbuta` (`ة` ← `ه`) — **معطّل افتراضيًا** بقرار المالك لأن توحيده يفسد المعنى، ومتاح عند الطلب.
- [x] 🟩 توحيد الألف المقصورة: خيار `normalize_alef_maksura` (`ى` ← `ي`) — **معطّل افتراضيًا** بقرار المالك لأن توحيده يفسد المعنى، ومتاح عند الطلب.
- [x] 🟩 توحيد الأرقام العربية-الهندية: `٠–٩` (U+0660–U+0669) و`۰–۹` (U+06F0–U+06F9) ← `0–9` (خيار `normalize_digits`؛ مكافئ `DecimalDigitFilter` في Lucene).
- [x] 🟩 تصغير الحروف اللاتينية: `A–Z` ← `a–z` (خيار `lowercase_latin`؛ مكافئ `LowerCaseFilter` في Lucene).
- [x] 🟩 عدم تغيير `ؤ` و`ئ` افتراضيًا (توثيق السبب).
- [x] 🟩 تطبيع NFC لكل رمز باستخدام `unicode-normalization` قبل التصفية (يعيد تركيب الهمزات المفككة مثل `ا + U+0654` ← `أ`) + توثيق الأثر على offsets.
- [x] 🟩 اعتماد الجدول المرجعي `data/golden/normalization.tsv` (43 حالة: 14 من Lucene + 29 مشروعًا) ومقارنته مع `ArabicNormalizationFilter` في Lucene؛ أي اختلاف مقصود يُوثَّق (مثل U+0671 وU+0670 و۰–۹).

**اختبارات نهاية السبرنت (بوابة القبول):**
- [x] 🟩 `"أَحْمَد"` ← `"احمد"` و`"إِبْرَاهِيم"` ← `"ابراهيم"` و`"آدَم"` ← `"ادم"`.
- [x] 🟩 `"مَكْتَبَة"` تبقى `"مكتبة"` افتراضيًا، ومع `normalize_ta_marbuta(true)` ← `"مكتبه"`.
- [x] 🟩 `"مُصْطَفَى"` تبقى `"مصطفى"` افتراضيًا، ومع `normalize_alef_maksura(true)` ← `"مصطفي"`.
- [x] 🟩 `"٠١٢٣٤٥٦٧٨٩"` ← `"0123456789"` و`"۰۱۲۳۴۵۶۷۸۹"` ← `"0123456789"`.
- [x] 🟩 `"Hello"` ← `"hello"` و`"RUST"` ← `"rust"`؛ وتعطيل `lowercase_latin` يُبقيهما كما هما.
- [x] 🟩 `"ا\u0654حمد"` ← `"احمد"` و`"ا\u0655براهيم"` ← `"ابراهيم"` و`"ا\u0653دم"` ← `"ادم"` (NFC ثم توحيد الهمزة).
- [x] 🟩 تعطيل كل خيار على حدة يُبقي الحرف كما هو (اختبار لكل خيار من الخيارات السبعة: `strip_diacritics`، `strip_tatweel`، `normalize_alef`، `normalize_ta_marbuta`، `normalize_alef_maksura`، `lowercase_latin`، `normalize_digits`).
- [x] 🟩 `"ؤ"` و`"ئ"` لا يتغيران افتراضيًا (وكذلك `ء`).
- [x] 🟩 idempotence على كل حالات `data/golden/normalization.tsv` (43 حالة).
- [x] 🟩 سلسلة تجمع الحركات والهمزات: `"الْأَسْئِلَة"` ← `"الاسئلة"` افتراضيًا (ومع الخيارين: `"الاسئله"`)، و`"ٱلْكِتَاب"` ← `"الكتاب"`، و`"هَٰذَا"` ← `"هذا"`.
- [x] 🟩 كل حالات `data/golden/normalization.tsv` (43) و`data/golden/edge_cases.tsv` (stage=normalize) تمر حرفيًا.

> **ملاحظة تنفيذ S3 (2026-12-22):** أُضيفت التبعية `unicode-normalization = "0.1"` (حُلَّت إلى 0.1.26 مع `tinyvec` 1.13.3 في `Cargo.lock`) واستُكمل `src/normalize.rs`: أصبح `NormalizationFilter` يطبّق على كل رمز بترتيب المرجع `data/tools/build_data.py::normalize` نفسه: **NFC دائمًا أولًا** (عبر المكرر `input.nfc()` دون سلسلة وسيطة)، ثم حذف التشكيل والتطويل، ثم توحيد `آ/أ/إ/ٱ ← ا`، `ى ← ي`، `ة ← ه`، تصغير `A–Z`، وطي `٠–٩` و`۰–۹` إلى `0–9`. الخيارات السبعة كلها `true` افتراضيًا وقابلة للتبديل المستقل بـ `.strip_diacritics(bool)`، `.strip_tatweel(bool)`، `.normalize_alef(bool)`، `.normalize_ta_marbuta(bool)`، `.normalize_alef_maksura(bool)`، `.lowercase_latin(bool)`، `.normalize_digits(bool)` مع getters مقابلة (`strips_*`/`normalizes_*`/`lowercases_latin`). لا توجد خيارات لـ NFC (ثابت) ولا للهمزات المحمولة `ؤ/ئ/ء` (تبقى كما هي مثل Lucene)؛ والرمز الفارغ يُسقط كما في S2، وoffsets/positions لا تُمس أبدًا.
> **مقارنة Lucene وعرْض S3 (بعد تعديل الافتراضي):** أُضيف `examples/compare_lucene_normalization.rs` (منقول `lucene_normalize_exact` من `build_data.py` كمرجع توثيقي) ويطبع: **12/14** تطابقًا بالافتراضي و**14/14** بإعداد المرجع (بعد تفعيل `normalize_ta_marbuta` و`normalize_alef_maksura`)؛ والفروق الموثّقة: `ٱ` U+0671، حذف `ٰ` U+0670، طي مجموعتي الأرقام، تصغير اللاتينية، NFC للهمزات المفككة، وحفظ `ة` و`ى` افتراضيًا. كما حُدِّث `examples/normalize_demo.rs` ليعرض الافتراضي الجديد ثم إعداد المرجع ثم جدول تبديل الخيارات، وأُضيف قسم مقارنة Lucene إلى `README.md` و`CHANGELOG.md` ووثائق `lib.rs`.
> **اختبارات S3:** في `tests/normalization.rs` 20 اختبارًا: 11 اختبارًا موروثًا من S2 (مع تحديث `"ح\u{0654}"` ليبقى دليلًا أن U+0653–U+065F لا تُحذف كتشكيل، وتوحيد اختبارَي golden في اختبار واحد لكل ملف، وإزالة تقسيم S2/S3 للصفوف)، و9 اختبارات S3 جديدة تغطي البوابة كاملة: توحيد الألف/التاء/المقصورة، الأرقام (بالمجموعتين)، اللاتينية وتعطيلها، NFC قبل التوحيد وللهمزات المحمولة، تعطيل كل خيار على حدة، بقاء `ؤ/ئ/ء`، السلسلة المدمجة، offsets بعد إعادة التركيب والتحويل (المفكك 10 بايت ← 5 نقاط ← 4 أحرف: `offset_to=10`)، الحالة الذهبية كاملة (43 صفًا)، حالات `edge_cases` للتطبيع كاملة (13: e12–e24)، وidempotence على الـ43 (مع التحقق أن القيمة المتوقعة نقطة ثابتة)، واختبار خاصية على 1500 سلسلة عشوائية × 10 تركيبات خيارات يطابق مرجعًا مستقلًا يبدأ بـ `input.nfc()` ويتحقق من offsets/positions وحدود UTF-8 وغياب أي حرف كان يجب حذفه/تحويله. وفي `normalize.rs` 4 اختبارات وحدة (حدود التشكيل، افتراضيات الخيارات السبعة وتبديلها واحدًا واحدًا، نطاقات التحويل، وترتيب NFC قبل التصفية) + اختبارا الكرت = 7؛ المجموع في الـ workspace: **46 اختبارًا ناجحًا** (7 وحدة للكرت + 20 تطبيع + 11 مقطّع + 2 وحدة CLI + 3 تكامل CLI + 3 doctests)، و`cargo fmt --all -- --check` و`cargo clippy --workspace --all-targets -- -D warnings` و`cargo doc --no-deps` مع `-D warnings` نظيفة، و`validate_data.py` ← `DATA PACKAGE VALID`، و`cargo package --allow-dirty --list` ← 52 ملفًا (بلا `cli` أو `agent.md`).
> **تعديل S3 بتغذية المالك الراجعة (2026-12-22):** بعد إغلاق S3 الأولي، رفض المالك توحيد `ة ← ه` و`ى ← ي`: «لا غير مقبول لانه يفسد المعنى» (بعد أن أوضحت الرسالة السابقة «لا يفسد المعنى» أنه يقصد «لا، يفسد المعنى»). عُدِّل `NormalizationFilter::default()` ليكون `normalize_ta_marbuta=false` و`normalize_alef_maksura=false` مع بقاء الخيارين متاحين عند الطلب (opt-in)، وبقيت الخيارات الخمسة الأخرى مفعّلة افتراضيًا. حُدِّثت الاختبارات والأمثلة و`README.md` و`CHANGELOG.md` ووثائق `lib.rs`: `normalize_demo` يعرض الافتراضي الجديد ثم إعداد المرجع، و`compare_lucene_normalization` يعرض **12/14** افتراضيًا و**14/14** بإعداد المرجع. حالات `normalization.tsv` الـ43 ما زالت تُختبر حرفيًا عبر إعداد المرجع (كل الخيارات مفعّلة) كما هو مسجّل في الحزمة، دون تعديل أي ملف في `data/`، و`validate_data.py` ← `DATA PACKAGE VALID`. ملاحظة المالك الأولى: «نعم اترك الهمزه و ي ئ من دون توحيد وهو الاصح» — `ء` و`ؤ` و`ئ` تبقى دون توحيد.
>
> **اكتشاف S3 (حدود idempotence):** المرجع الملزم يطبّق NFC **مرة واحدة قبل التصفية**. لذلك على مدخلات شاذة تجمع همزتين متضادتين (مثل `أ` + U+0655، حيث NFC يعيد ترتيب العلامات إلى `إ` + U+0654 ثم يحوّل `إ ← ا` فينتج `ا` + U+0654 القابل للتركيب) لا يكون الناتج NFC ولا نقطة ثابتة للتطبيع الثاني. التزمنا بالمرجع حرفيًا (لا NFC ثانية بعد التحويل)؛ اختبار الخاصية يتحقق من التطابق مع المرجع على العشوائيات، بينما idempotence متحققة على كل الصفوف الذهبية الـ43 (وهو نص البوابة). هذا لا يظهر في أي حالة من حالات `normalization.tsv` أو `edge_cases.tsv`.

> **حالة S3:** كل المهام وبوابة القبول 🟩: `cargo test --workspace` ← **46 اختبارًا ناجحًا** (7 وحدة للكرت + 20 تطبيع + 11 مقطّع + 2 وحدة CLI + 3 تكامل CLI + 3 doctests)، و`cargo fmt --all -- --check` نظيف، و`cargo clippy --workspace --all-targets -- -D warnings` نظيف، و`cargo doc --no-deps` مع `-D warnings` نظيف، و`validate_data.py` ← `DATA PACKAGE VALID`. ودُمج الفرع `sprint/S3-letter-unification` في `main` (الـ commit `0f806cc` موسوم `sprint-3`، والدمج `989a2af`). **حادثة CI:** التشغيل الأول للدمج ([51159195642](https://github.com/Ahmedalduais/tantivy-arabic-analyzer/actions/runs/51159195642)) نجح في `Test (stable)` و`Validate data package` لكنه فشل في `Test (1.88.0)` عند خطوة Clippy بسبب linte `uninlined_format_args` في `examples/compare_lucene_normalization.rs` (يظهر في clippy 1.88 ولا يظهر في 1.99 المحلي)؛ أُصلح بتضمين المتغيرات في نصوص التنسيق في `23ad0ad` (دُمج بـ `da8465a`)، والتشغيل [51159819902](https://github.com/Ahmedalduais/tantivy-arabic-analyzer/actions/runs/51159819902) أخضر بالكامل: `Test (stable)` ✓، `Test (1.88.0)` ✓، `Validate data package` ✓.

**عرض السبرنت (Demo):** `cargo run --example normalize_demo` ← جدول 20 كلمة بالافتراضي + 5 كلمات بإعداد المرجع + جدول تبديل الخيارات، و`cargo run --example compare_lucene_normalization` ← 12/14 افتراضيًا و14/14 بإعداد المرجع + الفروق المقصودة موثّقة، مع [CI الأخضر للنسخة الأولى](https://github.com/Ahmedalduais/tantivy-arabic-analyzer/actions/runs/51159819902) ثم CI الأخضر لتعديل الافتراضي.
**أسئلة التغذية الراجعة:** هل نترك الهمزة المفردة دون توحيد؟ هل توحيد `ة ← ه` و`ى ← ي` مقبول لغويًا لك؟

---

### S4 — StopWordFilter (كلمات الوقف)
- **الحالة:** 🟩 | **المدة:** 1–2 يوم | **ابدأ:** 2026-12-22 | **انتهى:** 2026-12-22
- **هدف السبرنت:** حذف الكلمات الشائعة عديمة القيمة البحثية بكفاءة.
- **المخرَج:** `src/stopwords.rs` + `tests/stopwords.rs` + قائمة كلمات الوقف المبدئية.

**المهام:**
- [x] 🟩 اعتماد قائمة كلمات الوقف الافتراضية الجاهزة `data/stopwords/default-ar.txt` (كانت 137 يوم إنجاز S4؛ وبقرار المالك 2026-12-23 صارت 442 كلمة مطبّعة فريدة = اتحاد 88 من Lucene بعد التطبيع + 49 إضافة أصلية + 432 من ISO المطبَّعة بلا تكرار)، مع إتاحة `iso-ar-normalized.txt` (432) كملف مستقل. (نُفِّذت `AR_STOPWORDS` افتراضيًا للقائمة المحدّثة و`ISO_AR_STOPWORDS` خلف `with_iso_stopwords(true)`.)
- [x] 🟩 تنفيذ `StopWordFilter` بمطابقة O(1) (مجموعة `HashSet` أو مجموعة ثابتة).
- [x] 🟩 دعم قائمة مخصصة: `with_stopwords(&["..."])` واستبدال/إضافة الافتراضية.
- [x] 🟩 خيار تعطيل الفلتر كليًا.
- [x] 🟩 ضمان أن الفلتر يعمل بعد التطبيع (مقارنة الرمز المُطبَّع مع القائمة المخزّنة مُطبَّعة؛ يخالف Lucene الذي يطابق الوقف قبل التطبيع).

**اختبارات نهاية السبرنت (بوابة القبول):**
- [x] 🟩 حذف: `"من"`، `"في"`، `"على"`، `"إلى"`، `"الذي"`، `"هذه"`، `"الذين"` (بعد التطبيع).
- [x] 🟩 إبقاء: `"كتاب"`، `"مكتبه"` (من «مكتبة»)، `"علم"`، `"بحر"`، و`"والكتاب"`. (مع الافتراضي الجديد تبقى «مكتبة» وتبقى «مكتبه» أيضًا، وبإعداد المرجع تتحول «مكتبة» إلى «مكتبه» وتبقى.)
- [x] 🟩 `"إِلَى"` مشكولة تُحذف (لأنها تُطبَّع أولًا).
- [x] 🟩 قائمة مخصصة `["كتاب"]` تحذف `"كتاب"` فقط ولا تحذف `"في"` (إن كانت الافتراضية معطّلة).
- [x] 🟩 قائمة فارغة = لا حذف.
- [x] 🟩 لا تكرارات في القائمة الافتراضية (اختبار على المجموعة)، وعددها 442 كلها مطبّعة (كانت 137 ثم أُضيفت 305 كلمات ISO فقط بقرار المالك 2026-12-23)، ولا تقاطع بين الـ88 Lucene والـ49 المضافة، والافتراضية = اتحاد Lucene + المضافة + ISO المطبَّعة.
- [x] 🟩 رمز يُحذف لا يستهلك `position` خاطئًا (اختبار تسلسل الرموز بعد الحذف).
- [x] 🟩 `data/stopwords/default-ar.txt` (442) و`lucene-ar-normalized.txt` (88) و`variants.tsv` (648 صفًا) و`merged-normalized.tsv` (442 صفًا) مطابقة لما يتحقق منه `build_data.py`.

> **ملاحظة تنفيذ S4 (2026-12-22):** أُضيف `src/stopwords.rs` مع `AR_STOPWORDS` (137 كلمة وقت الإنجاز من `data/stopwords/default-ar.txt` بالترتيب نفسه؛ صارت 442 بتحديث المالك 2026-12-23 أدناه) و`ISO_AR_STOPWORDS` (432 كلمة من `data/stopwords/iso-ar-normalized.txt`)، ومجموعتَي `DEFAULT_SET` و`ISO_SET` من نوع `LazyLock<HashSet<&'static str>>` لمطابقة O(1) بمتوسط، و`StopWordFilter` (`Clone + Debug + PartialEq + Eq`) بحقول `enabled` و`default_stopwords` و`iso_stopwords` و`custom: Arc<HashSet<String>>`. يوفّر البنّاء: `new()`، `empty()`، `with_enabled(bool)`، `with_default_stopwords(bool)`، `with_iso_stopwords(bool)`، `with_stopwords(...)` (استبدال مع تعطيل القائمتين المدمجتين)، `add_stopwords(...)` (إضافة مع الإبقاء على القوائم)، إضافةً إلى getters. يعمل `StopWordTokenizer`/`StopWordTokenStream` بعد التطبيع ويمرّر الرموز الباقية بلا أي تغيير في `offset_from/offset_to/position/position_length`؛ الرمز المحذوف لا يُعاد ترقيم ما بعده. الكلمات المخصصة تُقنَّن بتطبيع البحث (افتراضي المتجر + `ى → ي` فقط، **دون** `ة → ه`) وتُهمَل الكلمات الفارغة.
>
> **تسوية تغيير افتراضي S3 مع بيانات S4:** قائمة `default-ar.txt` وقائمة Lucene المولّدتان في `data/` مطبّعتان `ى → ي` (لذلك فيهما `علي` و`الي` و`حتي`...) وخاليتان من `ة` و`ى` أصلًا. بعد قرار المالك إبقاء `ة` و`ى` في `NormalizationFilter::default()`، يجرى البحث أولًا بالمطابقة الحرفية ثم بصيغة بحث تُطبّع افتراضي المتجر وتضيف `ى → ي` فقط. النتيجة: `"على"` و`"إلى"` و`"إِلَى"` تُحذف، و`"مكتبة"` تبقى `"مكتبة"` افتراضيًا و`"مكتبه"` تبقى أيضًا، ولا يُطبَّق `ة → ه` في البحث (فإضافة `"مكتبة"` مخصصة لا تحذف `"مكتبه"`). هذا يحفظ معنى الكلمات ولا يعدّل أي ملف في `data/`؛ `validate_data.py` ← `DATA PACKAGE VALID`.
>
> **اختبارات S4:** في `tests/stopwords.rs` 10 اختبارات: حذف `"من في على إلى الذي هذه الذين"` بافتراضي المتجر وبإعداد المرجع، إبقاء المحتوى (`كتاب، مكتبة، مكتبه، علم، بحر، والكتاب`)، حذف `"إِلَى"` المشكولة و`"عَلَى الْكِتَابِ"` ← `"الكتاب"`، القائمة المخصصة الاستبدالية (ومنها `"مكتبة"` لا تحذف `"مكتبه"`)، القائمة الفارغة (`empty()` و`with_stopwords([])`)، تعطيل الفلتر وإعادة تفعيله، `add_stopwords` مع `with_default_stopwords`، شمول الافتراضية لكلمات ISO وعمل قائمة ISO وحدها عند تعطيل الافتراضية، حفظ `position`/`offset` للرموز الباقية (`كتاب` عند 1 و`علم` عند 3)، وتطابق شامل مع ملفات البيانات: `default-ar.txt` و`AR_STOPWORDS` متطابقان (137 وقت الإنجاز ثم 442 بعد تحديث المالك 2026-12-23)، و`iso-ar-normalized.txt` (432 = `ISO_AR_STOPWORDS`)، و`lucene-ar-normalized.txt` (88)، وجميع المدخلات مطبّعة، ولا تكرارات ولا تقاطع بين 88 Lucene و49 المضافة، والافتراضية = اتحاد المصادر الثلاثة، و`variants.tsv` (648 صفًا = 119+480+49؛ 646 صفًا `in_default=1` وصفّا الترقيم/الفراغ `0`) و`merged-normalized.tsv` (442، كلها `in_default=1`) يطابقان إعادة التطبيع والرايات. وفي `stopwords.rs` 5 اختبارات وحدة (القائمتان وفريدتهما وشمول ISO للافتراضية، الافتراضيات والـgetters، تقنين المخصص، المطابقة والتoggles) + الكرت 12 وحدة و20 تطبيع و10 وقف و11 مقطّع و2 وحدة CLI و3 تكامل CLI و5 doctests = **63 اختبارًا ناجحًا**؛ `cargo fmt --all -- --check` و`cargo clippy --workspace --all-targets -- -D warnings` و`RUSTDOCFLAGS='-D warnings' cargo doc --no-deps` نظيفة، و`validate_data.py` ← `DATA PACKAGE VALID`.
>
> **تحديثات التوثيق والعرض (وقت إغلاق S4):** حُدِّثت وثائق `src/lib.rs` (إضافة `stopwords` وإعادة التصدير و`AR_STOPWORDS`/`ISO_AR_STOPWORDS` والمثال العلوي مع الفلتر)، و`README.md` (قسم كلمات الوقف وخياراتها وأمر العرض)، و`CHANGELOG.md`، وأُضيف `examples/stopwords_demo.rs`: على فقرة من 21 رمزًا يحذف الافتراضي 9 كلمات وقف (21 ← 12 رمزًا) وتُظهر قائمة ISO الاختيارية حذف 10 (21 ← 11، بإزالة `"اكثر"` الإضافية).
>
> **حالة S4:** كل المهام وبوابة القبول 🟩: `cargo test --workspace` ← **63 اختبارًا ناجحًا** (12 وحدة للكرت + 20 تطبيع + 10 وقف + 11 مقطّع + 2 وحدة CLI + 3 تكامل CLI + 5 doctests)، و`cargo fmt --all -- --check` نظيف، و`cargo clippy --workspace --all-targets -- -D warnings` نظيف، و`RUSTDOCFLAGS='-D warnings' cargo doc --no-deps` نظيف، و`validate_data.py` ← `DATA PACKAGE VALID`، و`cargo package --allow-dirty --list` يضم الملفات الجديدة. الفرع `sprint/S4-stopwords` عند الـ commit `a469f79` موسوم `sprint-4`، ودُمج في `main` بالـ commit `c24caa2`. CI التشغيل [51166739723](https://github.com/Ahmedalduais/tantivy-arabic-analyzer/actions/runs/51166739723) أخضر بالكامل: `Test (stable)` ✓، `Test (1.88.0)` ✓، `Validate data package` ✓.

> **تحديث المالك بعد إغلاق S4 (2026-12-23):** سأل المالك عن وجود كلمات أكثر من مصادرنا، ثم طلب «اضفها» بعد الاتفاق أن الإجمالي بلا تكرار 442. عُدِّل `data/tools/build_data.py` ليصبح `default_list = dedupe(lucene_norm + curated_norm + iso_norm)` مع تحقق صريح من 442 وأن الافتراضية = الاتحاد، وعُدِّل `validate_data.py` بالمثل (`manifest.stopwords.default = 442`). أُعيد التوليد بـ `build_data.py` (`ALL VALIDATIONS PASSED`: `default=442`) ثم `validate_data.py` (`DATA PACKAGE VALID`): `default-ar.txt` صار 442 (الصفوف الـ137 القديمة أولًا ثم 305 كلمات ISO فقط بترتيب ISO)، و`merged-normalized.tsv` كل صفوفه الـ442 `in_default=1`، و`variants.tsv` صار 646 صفًا `in_default=1` وصفّان `0` (الفراغ «ـ» والترقيم «،»)، وSQLite `default_stopwords=442`، وتحدّث `manifest.json`؛ لم تتغير `golden/*` ولا `qrels` ولا `iso-ar-normalized.txt` (تحقق تجريبي أن نواتج المحلل والاستعلامات لا تتغير). في Rust استُبدل ثابت `AR_STOPWORDS` بالـ442 بالترتيب نفسه (و`ISO_AR_STOPWORDS` يبقى 432، وكلاهما ثابت تحت تقنين البحث)، وبقيت `with_iso_stopwords` لاستخدام ISO وحدها مع تعطيل/استبدال الافتراضية (إذ صارت كل كلمات ISO ضمن الافتراضية)، وحُدِّثت الوثائق (`src/lib.rs`, `src/stopwords.rs`, `README.md`, `CHANGELOG.md`, `data/README.md`, `data/sources/README.md`) ومثال `stopwords_demo`: فقرة من 20 رمزًا ← 11 رمزًا و9 محذوفات افتراضيًا (منها «بينما» و«اكثر»)، وقائمة ISO وحدها (432) ← 12 رمزًا و8 محذوفات (تُبقي «بينما»). لا يزال مجموع الاختبارات 63 ناجحًا مع fmt/clippy/rustdoc نظيفة و`DATA PACKAGE VALID`. الفرع `fix/s4-include-iso-stopwords` عند الـ commit `215e312`، ودُمج في `main` (مع `244af32`) بالـ commit `6c7cd11`. CI التشغيل [51170358078](https://github.com/Ahmedalduais/tantivy-arabic-analyzer/actions/runs/51170358078) أخضر بالكامل: `Test (stable)` ✓، `Test (1.88.0)` ✓، `Validate data package` ✓.

**عرض السبرنت:** عدد كلمات الوقف المحذوفة من فقرة عربية نموذجية + قبل/بعد (20 رمزًا ← 11 رمزًا و9 محذوفات افتراضيًا بالقائمة المحدّثة 442؛ وقائمة ISO وحدها 20 ← 12 و8 محذوفات).
**أسئلة التغذية الراجعة:** هل حجم القائمة الافتراضية (442 بعد إضافة ISO) مناسب؟ هل هناك كلمات يجب إضافتها/إزالتها؟

---

### S5 — التجذيع الخفيف (Light Stemmer)
- **الحالة:** 🟩 | **المدة:** 2–3 أيام | **ابدأ:** 2026-12-23 | **انتهى:** 2026-12-23
- **هدف السبرنت:** تقصير الكلمات العربية بإزالة السوابق واللواحق الشائعة دون إفراط.
- **المخرَج:** `src/stemmer/light.rs` + `tests/stemming.rs` مع مرجع Lucene.

**المهام:**
- [x] 🟩 دراسة خوارزمية `ArabicStemmer` في Lucene (Apache-2.0) وتوثيق جداول السوابق واللواحق وقواعد الطول؛ المرجع المنقول والمتحقق منه في `light_stem` داخل `data/tools/build_data.py`.
- [x] 🟩 تنفيذ خوارزمية التجذيع الخفيف بجداول قابلة للاختبار مطابقة لـ Lucene — سوابق: `ال`، `وال`، `بال`، `كال`، `فال`، `لل`، `و` (بادئة واحدة فقط؛ **لا** `ب`/`ك`/`ف` المنفردة)؛ لواحق: `ها`، `ان`، `ات`، `ون`، `ين`، `يه`، `ية`، `ه`، `ة`، `ي` — بترتيب Lucene وشرط طول: البادئة الأحادية `و` تتطلب 4 أحرف، وأي بادئة أخرى تتطلب `len ≥ طول البادئة + 2`، واللاحقة تتطلب `len ≥ طولها + 2`.
- [x] 🟩 حواجز ضد الإفراط في التجذيع (حد أدنى لطول الجذع: يبقى حرفان على الأقل بعد أي قصّ، وعدم قصّ كلمات قصيرة).
- [x] 🟩 توثيق أن الخوارزمية تعمل على الرمز بعد التطبيع والتطويل/الحركات محذوفة، وأنها تمريرة واحدة: بادئة واحدة ثم مرور واحد على اللواحق (لا إعادة تطبيق).
- [x] 🟩 اعتماد اختبارات Lucene المستخرجة (21 زوج تجذيع) واختبارات المشروع في `data/golden/stemming.tsv` (49 حالة) مع الإشارة إلى ترخيص Apache-2.0 لمتجهات Lucene.

**اختبارات نهاية السبرنت (بوابة القبول):**
- [x] 🟩 `"الكتاب"` ← `"كتاب"`، `"والكتاب"` ← `"كتاب"`، `"بالكتاب"` ← `"كتاب"`.
- [x] 🟩 `"المكتبه"` (بعد التطبيع) ← `"مكتب"` و`"مكتبه"` ← `"مكتب"` وفق جدول Lucene (مثبّت ومتحقَّق منه).
- [x] 🟩 `"المكتبات"` ← `"مكتب"`، و`"المدرسون"` ← `"مدرس"`، و`"المعلمات"` ← `"معلم"`.
- [x] 🟩 `"مصطفى"` (بعد التطبيع `"مصطفي"`) ← `"مصطف"`، و`"الموسيقى"` (بعد التطبيع `"الموسيقي"`) ← `"موسيق"`.
- [x] 🟩 `"وبالكتاب"` ← `"بالكتاب"` (تمريرة واحدة كسلوك Lucene؛ وليس `"كتاب"`).
- [x] 🟩 `"اللغة"` (بعد التطبيع `"اللغه"`) ← `"لغ"` (جذع من حرفين مسموح به بعد اللاحقة).
- [x] 🟩 كلمات لا تُقصّ: `"كتب"`، `"أب"`، `"في"`.
- [x] 🟩 كلمة من حرف/حرفين لا تُلمس.
- [x] 🟩 كلمات لاتينية وأرقام لا تُغيّر.
- [x] 🟩 **لا يُفترض idempotence:** التجذيع الخفيف ليس idempotent دائمًا؛ مثال موثّق `"وبالكتاب" ← "بالكتاب"` ثم تمريرة ثانية ← `"كتاب"`. نختبر السلوك الفعلي (تمريرة واحدة) ولا ندّعي `تجذيع الجذع = الجذع`.
- [x] 🟩 اختبار مقارنة: كل حالات `data/golden/stemming.tsv` (49 = 21 Lucene + 28 مشروعًا) و`data/golden/analyzer.tsv` (44) تمر؛ أي اختلاف مقصود عن Lucene موثّق ومبرَّر.

> **ملاحظة تنفيذ S5 (2026-12-23):** أُضيف `src/stemmer/mod.rs` و`src/stemmer/light.rs` ويعرّض: `StemmerFilter` (يستوفي `TokenFilter`، يُركَّب عبر `TextAnalyzer::builder(...).filter(...)`، قابل للنسخ/المقارنة و`new()`/`default()`)، و`StemmerTokenizer<T>`/`StemmerTokenStream<'a, T>`، والدالة النقية `light_stem(&str) -> &str` التي لا تخصّص ذاكرة وتعيد شريحة من الكلمة نفسها، والجدولين العلنيين `LIGHT_PREFIXES` (7) و`LIGHT_SUFFIXES` (10). الخوارزمية منقولة حرفيًا من `ArabicStemmer` في Lucene (Apache-2.0) ومطابقة لـ `light_stem` في `data/tools/build_data.py`: مرور واحد على السوابق بالترتيب `ال، وال، بال، كال، فال، لل، و` (أول تطابق يُحذف ثم يتوقف؛ ب/ك/ف المنفردة ليست سوابق) ومرور واحد على اللواحق بالترتيب `ها، ان، ات، ون، ين، يه، ية، ه، ة، ي` (كل لاحقة مطابقة تُحذف في المرور نفسه، فقد تُحذف لاحقتان مثل `ساهدهات ← ساهد`)، والأطوال تُحسب بـ `char` لا بالبايت: `و` تتطلب 4 أحرف وأي بادئة أخرى طولها + 2، واللاحقة طولها + 2 (يبقى حرفان على الأقل دائمًا). `StemmerFilter` لا يُسقط رموزًا ولا يغيّر `offset_from/offset_to/position/position_length`، ويترك الكلمات القصيرة (حرف/حرفان) واللاتينية والأرقام كما هي، ويعيد استخدام مخزن نصي واحد عبر الرموز والتدفقات (تبديل تخصيصين مع نص الرمز). الملف `light.rs` منفصل عن `mod.rs` ليكون جاهزًا لإضافة `StemmerKind` ووحدة Snowball في S6. الخوارزمية غير idempotent عمدًا (`وبالكتاب ← بالكتاب ← كتاب`) وتعمل بعد `NormalizationFilter`؛ مع افتراضي الكرت (`ة` و`ى` محفوظتان) يبقى `مصطفى` و`الموسيقى` كما هما بينما `المكتبة ← مكتب`، ومع إعداد المرجع (`normalize_ta_marbuta(true)` و`normalize_alef_maksura(true)`) تصبح `مصطفى ← مصطف` و`الموسيقى ← موسيق` (وهو إعداد Lucene). لا اختلافات خوارزمية عن Lucene؛ الفرق الوحيد في سلسلة التطبيع الافتراضية للمتجر وهو قرار المالك الموثّق في S3.
>
> **اختبارات S5:** في `tests/stemming.rs` 12 اختبارًا تغطي البوابة كاملة: سوابق `ال/وال/بال`، أمثلة Lucene `المكتبه/مكتبه` (ومع افتراضي الكرت `المكتبة/مكتبة ← مكتب`)، اللواحق `المكتبات/المدرسون/المعلمات`، `مصطفى/الموسيقى` بإعداد المرجع وافتراضي الكرت، التمريرة الواحدة وعدم idempotence، `اللغة ← لغ`، الكلمات القصيرة واللاتينية والأرقام (مع `lowercase_latin=false`)، قواعد الطول لكل السوابق واللواحق وغياب ب/ك/ف، حفظ offsets/positions/position_length (مع وبدون `StopWordFilter`)، إعادة استخدام الفلتر عبر تدفقات متعددة، والتحقق الحرفي من كل صفوف `data/golden/stemming.tsv` (49 = 21 Lucene + 28 مشروعًا، مع خيارات كل صف) و`data/golden/analyzer.tsv` (44 = 22 `arabic_search` + 16 `lucene_compatible` + 6 `minimal`) عبر السلسلة اليدوية: تقطيع ← تطبيع مرجعي (كل الخيارات مفعّلة كما في بيانات golden) ← وقف (الافتراضية 442 أو قائمة Lucene المطبَّعة 88) ← تجذيع. اختبارات الوحدة الجديدة 7: 4 في `light.rs` (الجداول وترتيبها، قواعد طول السوابق واللواحق، تسلسل اللواحق وتمريرة واحدة، حدود UTF-8 والجذع ≥ حرفين) + 3 في `mod.rs` (الافتراضيات/`new`، إعادة استخدام المخزن، حدود الشرائح). المجموع في الـ workspace: **86 اختبارًا ناجحًا** (19 وحدة للكرت + 20 تطبيع + 12 تجذيع + 10 وقف + 11 مقطّع + 2 وحدة CLI + 3 تكامل CLI + 9 doctests).
>
> **تحديثات التوثيق والعرض:** أُضيف `examples/stemming_demo.rs` (جدول 40 كلمة: 21 من Lucene + 19 من المشروع: الأصل ← بعد التطبيع المرجعي ← بعد التجذيع، وعمود مقارنة مع منفذ مستقل لـ `ArabicStemmer` مبني على `Vec<char>`؛ النتيجة 40/40 تطابقًا، ثم إظهار اللاتمريرية ومقارنة افتراضي الكرت بإعداد المرجع على 3 كلمات)، وحُدِّثت وثائق `src/lib.rs` (قسم `stemmer` وإعادة التصدير والمثال العلوي مع `StemmerFilter`)، و`README.md` (قسم «Light stemming» والخوارزمية واللاتمريرية وأمر العرض)، و`CHANGELOG.md`. لم تُعدَّل أي ملفات في `data/`: تشغيل `build_data.py` أعطى `ALL VALIDATIONS PASSED` ثم `validate_data.py` أعطى `DATA PACKAGE VALID`، وأُعيد `data/manifest.json` إلى محتواه المضمّن لأن الفرق الوحيد كان طابع `generated_at` الزمني.
>
> **حالة S5:** كل المهام وبوابة القبول 🟩: `cargo test --workspace` ← **86 اختبارًا ناجحًا** (19 وحدة للكرت + 20 تطبيع + 12 تجذيع + 10 وقف + 11 مقطّع + 2 وحدة CLI + 3 تكامل CLI + 9 doctests)، و`cargo fmt --all -- --check` نظيف، و`cargo clippy --workspace --all-targets -- -D warnings` نظيف، و`RUSTDOCFLAGS='-D warnings' cargo doc --no-deps` نظيف، و`validate_data.py` ← `DATA PACKAGE VALID`، و`cargo package --allow-dirty --list` يضم الملفات الجديدة (`src/stemmer/light.rs` و`src/stemmer/mod.rs` و`tests/stemming.rs` و`examples/stemming_demo.rs`). الفرع `sprint/S5-light-stemmer` عند الـ commit `f5a95ee` موسوم `sprint-5`، ودُمج في `main` بالـ commit `62378d9`. CI التشغيل [51175311677](https://github.com/Ahmedalduais/tantivy-arabic-analyzer/actions/runs/51175311677) أخضر بالكامل: `Test (stable)` ✓، `Test (1.88.0)` ✓، `Validate data package` ✓.

**عرض السبرنت:** جدول 40 كلمة: الأصل ← بعد التطبيع ← بعد التجذيع، وعمود مقارنة مع Lucene.
**أسئلة التغذية الراجعة:** هل النتائج مقبولة لغويًا؟ هل تفضّل خيار Snowball افتراضيًا بدلًا من الخفيف؟

---

### S6 — وضع Snowball الاختياري (feature)
- **الحالة:** 🟩 | **المدة:** 1–2 يوم | **ابدأ:** 2026-12-23 | **انتهى:** 2026-12-23
- **هدف السبرنت:** إتاحة تجذيع Snowball العربي لمن يريده دون إثقال البناء الافتراضي.
- **المخرَج:** feature `snowball` + `src/stemmer/snowball.rs` + جدول مقارنة Light/Snowball.

**المهام:**
- [x] 🟩 إضافة `snowball = ["dep:tantivy-stemmers"]` في `[features]` داخل `Cargo.toml`.
- [x] 🟩 ربط تجذيع Snowball العربي عبر `tantivy-stemmers = { version = "0.4", default-features = false, features = ["arabic"], optional = true }` — قرار التخطيط: استخدام `tantivy-stemmers` بدل النقل المباشر (يتجنب نسخ ~45KB من كود Snowball المولَّد في المستودع، والخوارزمية BSD-3-Clause، والاعتمادية اختيارية بالكامل) مع تعطيل الميزة الافتراضية `english_porter_2` وتفعيل `arabic` فقط.
- [x] 🟩 إضافة `StemmerKind::{Light, Snowball}` للفهرسة العامة — `Light` هي الافتراضية دائمًا، و`Snowball` موجودة فقط خلف `#[cfg(feature = "snowball")]` (اختيار وقت الترجمة: الكود الذي يطلب Snowball بدون الميزة لا يُترجم بدلًا من الرجوع الصامت إلى الخفيف).
- [x] 🟩 التأكد من أن `cargo build` الافتراضي لا يسحب أي اعتمادية إضافية (`cargo tree -e normal -p tantivy-arabic-analyzer` يعرض فقط `tantivy-tokenizer-api` و`unicode-normalization`).
- [x] 🟩 توثيق الفرق بين الوضعين (دقة مقابل استرجاع أوسع) في `README.md` ووثائق `src/stemmer/snowball.rs` و`src/lib.rs` و`examples/snowball_demo.rs` (بما فيه تفاعل Snowball مع `normalize_ta_marbuta`).
- [x] 🟩 عدم نسخ بيانات اختبار Snowball العربية (`snowball-data/arabic/*`، GPLv3+) في المستودع؛ كل الأمثلة والاختبارات أصلية (9 أمثلة في `tests/snowball.rs` + 5 أمثلة في doctest الوحدة + 3 في doctest الدالة).

**اختبارات نهاية السبرنت (بوابة القبول):**
- [x] 🟩 `cargo build` بدون feature ناجح و`cargo tree` لا يُظهر `tantivy-stemmers`.
- [x] 🟩 `cargo test --features snowball` ناجح.
- [x] 🟩 عينات Snowball تعطي الجذور المتوقعة (5 أمثلة أصلية موثقة على الأقل، بلا بيانات GPLv3+).
- [x] 🟩 كل اختبارات S5 تبقى خضراء في الوضع الافتراضي.
- [x] 🟩 `cargo doc --features snowball` بلا تحذيرات.
- [x] 🟩 لا يوجد ملف من `snowball-data` أو أي أثر GPLv3+ في المستودع أو الحزمة.

> **ملاحظة تنفيذ S6 (2026-12-23):** أُضيف `src/stemmer/snowball.rs` (خلف `#[cfg(feature = "snowball")]`) ويعرّض الدالة `snowball_stem(&str) -> Cow<'_, str>` الغلاف المباشر لـ `tantivy_stemmers::algorithms::arabic` (قد تستعير المدخل إذا لم يعدّل الخوارزم مخزنه الداخلي وتخصص سلسلة جديدة وإلا؛ الفلتر يتعامل مع الحالتين)، ووثائقها توضح أن Snowball عدواني أكثر من الخفيف ويجمع صيغًا أكثر (استرجاع أوسع) مقابل دقة أقل، وأن Snowball نفسه يوحّد بعض الهمزات والياء الأخيرة (`ى → ي`). في `src/stemmer/mod.rs` أُضيف `StemmerKind` (`Light` افتراضية، و`Snowball` خلف الميزة) مع `StemmerFilter::with_kind`/`kind` (كلها `const`)، وصار `StemmerTokenStream` يطبّق الفرعين مع الحفاظ على عدم إسقاط أي رمز وعدم تغيير `offset_from/offset_to/position/position_length`؛ وفرع Light لم يتغير سلوكه. في `src/lib.rs` أُعيد تصدير `StemmerKind` دائمًا و`snowball_stem` خلف الميزة فقط. في `Cargo.toml`: الميزة `snowball = ["dep:tantivy-stemmers"]` والاعتمادية الاختيارية `tantivy-stemmers 0.4` بـ `default-features = false` و`features = ["arabic"]`؛ `Cargo.lock` حُدِّث ليقفل شجرة الاعتماديات الاختيارية (تظهر فقط عند تفعيل الميزة: `aho-corasick` و`precis-*` و`serde` ونسخة ثانية `tantivy-tokenizer-api 0.3` التي تستخدمها الحزمة داخليًا؛ لا تعارض لأننا نستدعي الدالة الحرة فقط). لا تغيير على `data/` ولا نسخ لأي ملف من `snowball-data` (GPLv3+)؛ `validate_data.py` ما زال `DATA PACKAGE VALID`. التفاعل المهم الموثّق: مع افتراضي الكرت (`ة` محفوظة) `المكتبة → مكتب` عند Snowball، وبعد `normalize_ta_marbuta(true)` تصبح `المكتبه` وSnowball يعيد `مكتبه` (لأنه يحذف `ة` من الاسم المعرَّف ولا يحذف `ه`)، بينما يبقى الخفيف `مكتب` في الحالتين. أمثلة المقارنة تُظهر اتفاق 5/15 واختلاف 10/15: Snowball يجمع `مكتبتهم → مكتب` و`كتبوا → كتب` و`يستخدم → استخدم`، لكنه يفرط في القصّ في `برمجة → رمج` و`معلومات → معلوما` و`مشروبات → مشروبا` و`ساهدهات → ساهدها` ويُبقي بعض السوابق (`والكتاب`، `اللغة → اللغ`). أُضيف `examples/snowball_demo.rs` مع `required-features = ["snowball"]` (جدول 15 كلمة: الأصل ← بعد التطبيع الافتراضي ← Light ← Snowball) وحُدِّثت `README.md` (قسم الميزة والفرق بين الوضعين والاعتمادية والترخيص) و`CHANGELOG.md` ووثائق `src/lib.rs`.
>
> **اختبارات S6 والبوابات المحلية:** `tests/snowball.rs` (مُقيَّد بـ `#![cfg(feature = "snowball")]`) فيه 9 اختبارات تكامل: `snowball_kind_and_filter_defaults`، `original_snowball_examples` (9 أمثلة أصلية + `Cow`)، `pipeline_with_default_normalization`، `snowball_compares_with_light_stemmer` (19 مقارنة)، `reference_normalization_interacts_with_snowball`، `preserves_offsets_positions_and_never_drops_tokens`، `light_is_still_default_with_snowball_feature_enabled`، `snowball_tokenizer_reuses_state_across_streams`، `short_and_non_arabic_tokens_pass_through`؛ مع اختبار وحدة في `snowball.rs` واختبار `snowball_kind_is_selectable_and_reused` في `mod.rs`. النتيجة: **87 اختبارًا** في الوضع الافتراضي (19 وحدة + 20 تطبيع + 0 snowball + 12 تجذيع + 10 وقف + 11 مقطّع + 2 وحدة CLI + 3 تكامل CLI + 10 doctests) و**100 اختبار** مع `--features snowball` (21 وحدة + 20 تطبيع + 9 snowball + 12 تجذيع + 10 وقف + 11 مقطّع + 2 + 3 + 12 doctests). البوابات المحلية كلها نظيفة: `cargo fmt --all -- --check`، `cargo clippy --workspace --all-targets -- -D warnings` (افتراضي ومع `--features snowball`)، `cargo test --workspace` (افتراضي ومع الميزة)، `RUSTDOCFLAGS='-D warnings' cargo doc --no-deps` (افتراضي ومع الميزة)، `cargo build` الافتراضي و`cargo tree` بلا `tantivy-stemmers`، و`cargo package --allow-dirty --list` يضم `src/stemmer/snowball.rs` و`tests/snowball.rs` و`examples/snowball_demo.rs` ولا يضم أي ملف `snowball-data`. تشغيل العرض: `cargo run --example snowball_demo --features snowball`.
>
> **حالة S6:** كل المهام وبوابة القبول 🟩. البوابات المحلية: **87 اختبارًا** في الوضع الافتراضي (19 وحدة + 20 تطبيع + 0 snowball + 12 تجذيع + 10 وقف + 11 مقطّع + 2 وحدة CLI + 3 تكامل CLI + 10 doctests) و**100 اختبار** مع `--features snowball` (21 وحدة + 20 تطبيع + 9 snowball + 12 تجذيع + 10 وقف + 11 مقطّع + 2 + 3 + 12 doctests)، و`cargo fmt --all -- --check` و`cargo clippy --workspace --all-targets -- -D warnings` (افتراضي ومع الميزة) و`cargo test --workspace` (افتراضي ومع الميزة) و`RUSTDOCFLAGS='-D warnings' cargo doc --no-deps` (افتراضي ومع الميزة) و`cargo build` الافتراضي و`cargo tree` بلا `tantivy-stemmers`، و`python -X utf8 data/tools/validate_data.py` ← `DATA PACKAGE VALID`، و`cargo package --allow-dirty --list` يضم الملفات الجديدة ولا يضم أي ملف `snowball-data`/`GPL`. الفرع `sprint/S6-snowball` عند الـ commit `5f0fcb3` موسوم `sprint-6`، ودُمج في `main` بالـ commit `65c06cb`. CI التشغيل [51179085741](https://github.com/Ahmedalduais/tantivy-arabic-analyzer/actions/runs/51179085741) أخضر بالكامل: `Test (stable)` ✓، `Test (1.88.0)` ✓، `Validate data package` ✓ (مصفوفة CI الحالية تختبر البناء الافتراضي؛ توسيع CI لـ `--features snowball`/`--all-features` مخطَّط في S14).

**عرض السبرنت:** جدول مقارنة 15 كلمة: Light مقابل Snowball.
**أسئلة التغذية الراجعة:** هل تستحق خاصية Snowball الاعتمادية الإضافية؟ هل تريدها افتراضية لاحقًا؟

---

### S7 — تجميع ArabicAnalyzer وتسجيله
- **الحالة:** 🟩 | **المدة:** 1–2 يوم | **ابدأ:** 2026-12-23 | **انتهى:** 2026-12-23
- **هدف السبرنت:** تجميع المراحل في محلل واحد سهل الاستخدام.
- **المخرَج:** `src/analyzer.rs` + `src/config.rs` + `examples/basic.rs` + `tests/analyzer_chain.rs`.

**المهام:**
- [x] 🟩 تنفيذ `ArabicAnalyzer` و`ArabicAnalyzerBuilder` (يربط: ArabicTokenizer ← NormalizationFilter ← StopWordFilter ← StemmerFilter).
- [x] 🟩 تنفيذ `TokenStream` للمحلل وتوصيل `Tokenizer` ليعمل مع Tantivy.
- [x] 🟩 إضافة `ArabicAnalyzerConfig` + `Default` + presets: `arabic_search` (الافتراضي = `Default`)، `lucene_compatible()`، `minimal()`.
- [x] 🟩 التأكد من أن `ArabicAnalyzer: Clone + Send + Sync + 'static` (اختبار جامد/compile-time).
- [x] 🟩 مثال `examples/basic.rs` يطبع رموز جملة بعد كل مرحلة (اختياريًا).
- [x] 🟩 توثيق الاستخدام في `lib.rs` (doctest).

**اختبارات نهاية السبرنت (بوابة القبول):**
- [x] 🟩 السلسلة الكاملة على `"والكتابُ في المكتبةِ"` مع `arabic_search` تعطي `["كتاب", "مكتب"]` (تطبيع ← حذف «في» ← تجذيع؛ المرجع `data/golden/analyzer.tsv`).
- [x] 🟩 إعادة استخدام نفس المحلل على 100 نص متتالٍ دون تسريب حالة (تنفق `token_stream` مرات متعددة).
- [x] 🟩 `preset minimal` يعطّل التطبيع/الوقف/التجذيع ويعيد التقطيع فقط.
- [x] 🟩 `preset lucene_compatible` يفعّل التطبيع والتجذيع الخفيف والوقف بقائمة Lucene المطبَّعة (88) ويطابق أمثلة Lucene الـ12.
- [x] 🟩 كل حالات `data/golden/analyzer.tsv` (44) و`data/golden/edge_cases.tsv` (stage=analyzer) تمر للـ presets الثلاثة.
- [x] 🟩 doctest في `lib.rs` ينجح (`cargo test --doc`).
- [x] 🟩 `cargo run --example basic` يعمل.

> **ملاحظة تنفيذ S7 (2026-12-23):** أُنجزت المهام وبوابة القبول محليًا: `ArabicAnalyzer` + `ArabicAnalyzerBuilder` + `ArabicAnalyzerConfig` (في `src/analyzer.rs` و`src/config.rs`) مع سلسلة ثابتة ArabicTokenizer ← NormalizationFilter ← StopWordFilter ← StemmerFilter، وتطبيق `Tokenizer`/`TokenStream` يعمل مع Tantivy وتسجيل بسطر واحد `index.tokenizers().register("arabic", analyzer)`، و`Clone + Send + Sync + 'static` مثبتة باختبار compile-time. الـ presets: `arabic_search` (= `Default`: خيارات التطبيع السبع كلها مفعّلة بما فيها `ة→ه` و`ى→ي`، 442 كلمة وقف، التجذيع الخفيف)، `lucene_compatible` (قائمة Lucene المطبَّعة 88 المُصدَّرة `LUCENE_AR_STOPWORDS`) و`minimal` (تقطيع فقط بلا NFC/تطبيع/وقف/تجذيع). الاختبارات: **107 اختبارًا** افتراضيًا (25 وحدة + 10 analyzer_chain + 20 تطبيع + 0 snowball + 12 تجذيع + 10 وقف + 11 مقطّع + 2 وحدة CLI + 3 تكامل CLI + 14 doctests) و**121** مع `--features snowball` (27 + 11 + 20 + 9 + 12 + 10 + 11 + 2 + 3 + 16). البوابات: fmt/clippy (افتراضي وسنوبول) نظيف، `RUSTDOCFLAGS='-D warnings' cargo doc --no-deps` نظيف (افتراضي ومع snowball)، `cargo run --example basic` يطبع: `والكتابُ | في | المكتبةِ` ← `والكتاب | في | المكتبه` ← `والكتاب | المكتبه` ← `كتاب | مكتب`، `validate_data.py` ← `DATA PACKAGE VALID` وبلا تغيير في `data/`، و`cargo tree` الافتراضي بلا `tantivy-stemmers`. الفرع `sprint/S7-analyzer` عند الـ commit `c0f76ad` موسوم `sprint-7`، ودُمج في `main` بالـ commit `2cdd005`. CI التشغيل [51182534021](https://github.com/Ahmedalduais/tantivy-arabic-analyzer/actions/runs/51182534021) أخضر بالكامل: `Test (stable)` ✓، `Test (1.88.0)` ✓ (MSRV متحقق في CI)، `Validate data package` ✓ (مصفوفة CI الحالية تختبر البناء الافتراضي؛ توسيع CI لـ `--features snowball`/`--all-features` مخطَّط في S12/S14).

**عرض السبرنت:** تشغيل مثال `basic` وطباعة الرموز.
**أسئلة التغذية الراجعة:** هل تفضّل Builder كما في المثال أم Config struct مباشرة؟ هل أسماء الـ presets مناسبة؟

---

### S8 — التكامل الفعلي مع Tantivy 0.27 وQueryParser
- **الحالة:** 🟩 | **المدة:** 2–3 أيام | **ابدأ:** 2026-12-23 | **انتهى:** 2026-12-23
- **هدف السبرنت:** إثبات أن الكرت يحل المشكلة داخل محرك بحث حقيقي.
- **المخرَج:** `tests/tantivy_integration.rs` + `examples/search.rs` + جدول استعلامات/نتائج.

**المهام:**
- [x] 🟩 إنشاء فهرس مؤقت في الاختبار مع schema بحقل نصي tokenizer="arabic".
- [x] 🟩 تسجيل المحلل: `index.tokenizers().register("arabic", analyzer)`.
- [x] 🟩 إضافة 10 مستندات عربية متنوعة (جزء من `data/eval/corpus.tsv`) تشمل: همزات، تاء مربوطة، تشكيل، سوابق، كلمات وقف.
- [x] 🟩 بناء استعلامات بـ `QueryParser` واختبار النتائج (مستوحاة من `data/eval/queries.tsv`).
- [x] 🟩 التأكد من أن تحليل الاستعلام يستخدم نفس السلسلة (لا اختلاف فهرسة/بحث).
- [x] 🟩 مثال `examples/search.rs` قابل للتشغيل يطبع النتائج.
- [x] 🟩 إضافة dev-dependency `tempfile`.

**اختبارات نهاية السبرنت (بوابة القبول):**
- [x] 🟩 البحث بـ `"احمد"` يجد مستندًا يحتوي `"أحمد"`.
- [x] 🟩 البحث بـ `"مكتبه"` يجد مستندًا يحتوي `"المكتبة"`.
- [x] 🟩 البحث بـ `"كتاب"` يجد مستندًا يحتوي `"والكتابُ"` (بعد التجذيع).
- [x] 🟩 البحث بـ `"كِتَاب"` (مشكول) يجد `"كتاب"`.
- [x] 🟩 البحث بكلمة وقف فقط مثل `"في"` لا يُرجع كل المستندات (أو يُتجاهل وفق توثيقنا).
- [x] 🟩 بحث بكلمة غير موجودة `"زرافة"` لا يُرجع مستندات زائفة.
- [x] 🟩 اختبار أن ترتيب/عشرات BM25 تعمل بلا أخطاء (المستندات ذات الصلة أولًا).
- [x] 🟩 `cargo run --example search` يعمل من repo نظيف.
- [x] 🟩 عيّنة من `data/eval/queries.tsv` (على الأقل الاستعلامات الفردية الإيجابية والسلبيان) تعطي مجموعات المستندات المتوقعة في `qrels.tsv` على مستندات المدونة المقابلة.

> **ملاحظة تنفيذ S8 (2026-12-23):** أُنجزت المهام وبوابة القبول محليًا. `tests/tantivy_integration.rs` يبني فهرسًا مؤقتًا على القرص عبر `tempfile::tempdir()` بمخطط `doc_id`/`category` (STRING مخزّن) و`title`/`body` (TextFieldIndexing بمرمّز `"arabic"` و`WithFreqsAndPositions`)، ويسجّل `ArabicAnalyzer::new(ArabicAnalyzerConfig::default())` باسم `"arabic"`، ويبني `QueryParser::for_index(&index, vec![title, body])` بعد التسجيل (الـ QueryParser ينسخ مدير المرمّزات، فأي تسجيل بعده لا يراه). أربعة اختبارات: (1) تطابق سلسلة المرمّز المسجّل مع `ArabicAnalyzer` على 11 مدخلًا وتوثيق سلوك Tantivy 0.27 للاستعلامات المكوّنة من كلمات وقف فقط: كلمة واحدة تُحلَّل إلى استعلام فارغ (0 نتائج)، وعدة كلمات تُرفض بـ `AllButQueryForbidden` (بينما `parse_query_lenient` يحوّلها إلى مطابقة الكل)؛ (2) بوابة القبول على 10 مستندات من `corpus.tsv` (d03, d09, d10, d11, d21, d22, d23, d24, d34, d35) + مستند مرجعي «والكتابُ في المكتبةِ القديمة.»: «احمد» يجد d23 وd34 (أحمد)، «مكتبه» يجد d09 وref (المكتبة)، «كتاب» يجد ref وd09 (والكتابُ بعد التجذيع)، «كِتَاب» يعيد نفس مجموعة «كتاب»، إضافة إلى «الاثار»←d10 و«1368»←d21 و«موسيقي»←d35 و«مدرسة»←d22 و«جامعة»←d21,d24، واستعلامات الوقف فقط («في»، «من»، «على»، «في من على») بلا نتائج، و«زرافة» بلا نتائج؛ (3) ترتيب BM25 عبر `TopDocs::with_limit(...).order_by_score()`: المستند الأكثر تكرارًا والأقصر أولًا بعشرات موجبة متناقصة وعدم إرجاع غير ذي الصلة؛ (4) جميع استعلامات `queries.tsv` الـ25 على المدونة الكاملة الـ40 تعيد بالضبط مجموعات `qrels.tsv` (23 إيجابيًا + q24 وقف فقط + q25 سلبي) مع التحقق من تطابق `queries.tsv` و`qrels.tsv` أثناء التحميل. المثال `examples/search.rs` يقرأ `data/eval` عبر `CARGO_MANIFEST_DIR`، يبني فهرسًا مؤقتًا بـ40 مستندًا، يطبع جدول الاستعلام ← المتوقع من qrels ← الفعلي بترتيب BM25 والعشرات ← المطابقة، ويدعم استعلامًا مخصصًا: `cargo run --example search -- "الكتاب في المكتبة"` (يطبع رموز الاستعلام ثم النتائج). نتيجة التشغيل: 25/25 مطابقة تامة. أُضيف `tempfile = "3"` إلى `[dev-dependencies]` (موجود أصلًا في `Cargo.lock` فلم تتغير الشجرة)، ولم تتغير `data/` ولا توجد تغييرات جديدة على واجهة المكتبة في S8 (تعديل S7 API `ArabicAnalyzer::new(config)` جزء من هذا الفرع). الاختبارات: **112 اختبارًا** افتراضيًا (25 وحدة + 10 analyzer_chain + 4 tantivy_integration + 20 تطبيع + 0 snowball + 12 تجذيع + 10 وقف + 11 مقطّع + 2 وحدة CLI + 3 تكامل CLI + 15 doctests) و**126** مع `--features snowball` (27 + 11 + 4 + 20 + 9 + 12 + 10 + 11 + 2 + 3 + 17). البوابات المحلية: fmt/clippy (افتراضي وسنوبول) نظيفان، `cargo test --workspace` (افتراضي ومع الميزة) نظيف، `RUSTDOCFLAGS='-D warnings' cargo doc --no-deps --all-features` نظيف، `cargo run --example search` ينجح، `validate_data.py` ← `DATA PACKAGE VALID`، و`cargo package --allow-dirty --list` يضم `tests/tantivy_integration.rs` و`examples/search.rs`. الفرع `sprint/S8-tantivy-integration` عند الـ commit `7160dbe` (وقبله `75f1cae` لتعديل S7 API) موسوم `sprint-8`، ودُمج في `main` بالـ commit `6b41854`. CI التشغيل [51188695561](https://github.com/Ahmedalduais/tantivy-arabic-analyzer/actions/runs/51188695561) أخضر بالكامل: `Test (stable)` ✓، `Test (1.88.0)` ✓ (MSRV متحقق في CI)، `Validate data package` ✓ (مصفوفة CI الحالية تختبر البناء الافتراضي؛ توسيع CI لـ `--features snowball`/`--all-features` مخطَّط في S12/S14).

**عرض السبرنت:** جدول: الاستعلام ← النتائج المتوقعة ← النتائج الفعلية.
**أسئلة التغذية الراجعة:** هل النتائج مقنعة عربيًا؟ أي استعلام توقعت نجاحه وفشل؟

---

### S9 — الحالات الحدّية والصلابة
- **الحالة:** 🟩 | **المدة:** 2 أيام | **ابدأ:** 2026-12-23 | **انتهى:** 2026-12-23
- **هدف السبرنت:** ضمان ألا ينكسر المحلل على أي مدخل.
- **المخرَج:** `tests/edge_cases.rs` + اختبارات `proptest` + توثيق سياسة NFC.

**المهام:**
- [x] 🟩 جدول حالات حدودية (≥ 25 حالة؛ البذرة الجاهزة `data/golden/edge_cases.tsv` = 36 حالة): سلسلة فارغة، مسافات فقط، حركات فقط، تطويل فقط، إيموجي، رموز، ZWJ/ZWNJ، أرقام عربية/لاتينية، خلط عربي/إنجليزي، كلمة بطول 10k حرف، علامات ترقيم متتالية، سلسلة تبدأ/تنتهي بحركة، أسطر جديدة/تبويبات.
- [x] 🟩 اختبارات proptest: (أ) لا panic على سلاسل عشوائية من نطاق Unicode؛ (ب) offsets دائمًا صالحة؛ (ج) idempotence للتطبيع (وليس للتجذيع؛ راجع S5).
- [x] 🟩 توثيق سياسة الترميز: NFC للمدخل؛ لا NFKC (لأنها تغيّر معنى بعض الأشكال).
- [x] 🟩 (اختياري) cargo-fuzz smoke لمدة 60 ثانية وتسجيل النتيجة.
- [x] 🟩 إضافة `proptest` كـ dev-dependency.

**اختبارات نهاية السبرنت (بوابة القبول):**
- [x] 🟩 كل حالات الجدول تمر (25+ حالة).
- [x] 🟩 كل حالات `data/golden/edge_cases.tsv` (36 حالة) تمر حرفيًا.
- [x] 🟩 proptest: 1000 حالة على الأقل بلا فشل.
- [x] 🟩 لا `unwrap()`/`panic!` في مسارات التحويل الحرجة (مراجعة يدوية موثقة).
- [x] 🟩 `cargo test` كامل يبقى أخضر.

> **ملاحظة تنفيذ S9 (2026-12-23):** أُنجزت المهام وبوابة القبول محليًا. أُضيف `tests/edge_cases.rs` (10 اختبارات) و`proptest = "1"` إلى `[dev-dependencies]` (حُلَّت إلى 1.12.0، وMSRV الخاص بها 1.88 مطابق لـ MSRV الكرت؛ تحدَّث `Cargo.lock`). الاختبارات: (1) **جدول حالات حدودية من 39 حالة** (`b01..b39`) يغطي الفئات المطلوبة كلها: سلسلة فارغة (b01)، مسافات فقط (b02–b04)، حركات فقط (b05–b06)، تطويل فقط (b07–b08)، إيموجي (b09–b10)، رموز (b11–b12)، ترقيم متكرر (b13–b14، b26)، ZWJ/ZWNJ (b15–b18)، أرقام عربية-هندية وممتدة ولاتينية (b19–b22)، خلط عربي/إنجليزي (b23–b25)، حركة في البداية/النهاية (b27–b30)، أسطر جديدة وتبويبات ومسافات غير قياسية (b03، b31، b33)، محارف تنسيق (b32)، تطويل (b34)، كلمات وقف (b35–b36)، ومدخلات بطول 10,000 حرف (b37–b39)؛ يتحقق اختبار من اكتمال الفئات وعددها وطول حالات 10k، وتمر كل الحالات على `arabic_search` مع تحقق كامل من offsets/positions، وعلى الـ presets الثلاثة لثوابت السلامة؛ (2) **كل حالات `data/golden/edge_cases.tsv` الـ36 تمر حرفيًا** لمراحل tokenizer (11) وnormalize (13) وanalyzer (12) مع فك تهريب الخلايا ومقارنة `|`/`<empty>`، ومن دون أي تعديل على `data/`؛ (3) **proptest بعدد 1024 حالة لكل خاصية** (`failure_persistence: None` كي لا تُكتب ملفات ارتجاع): خاصية «Unicode عشوائي لا يُسبّب panic وoffsets صالحة» على `any::<char>()` (0..=64 محرفًا) تشغّل المقطّع الخام ومرحلة التطبيع والـ presets الثلاثة (وSnowball عند تفعيل feature) وتتحقق من حدود UTF-8 و`&text[from..to] == token.text` وعدم التداخل وتزايد المواضع ومطابقة كل رمز ناجٍ لرمزه الخام في offsets/position، وخاصية «idempotence التطبيع» على أبجدية عربية/لاتينية/أرقام/ترقيم/ZWJ/تطويل/حركات لتسع تركيبات خيارات (بما فيها الافتراضي وكل الخيارات مفعّلة وكلها معطّلة)؛ (4) **سياسة NFC/NFKC**: اختبار يثبت أن `U+FDF2` و`U+FEFB` و`U+00B2` و`U+00BD` لا تتغير تحت NFC ولا تُطبَّق عليها NFKC، وتوثيق السياسة في README (قسم «Unicode and encoding policy») وrustdoc في `src/lib.rs` و`src/normalize.rs` و`CHANGELOG.md`: المدخل UTF-8/NFC، NFC مرة واحدة لكل رمز، ولا NFKC/NFKD لأنها تغيّر المعنى/التقطيع. **اكتشاف وتوثيق حدود idempotence (لم يُغيَّر السلوك المرجعي):** إضافة إلى حدّ الهمزات المتعارضة الموثَّق من S3 (`أ` + `U+0655` ← `ا` + `U+0654` ثم `ا`)، وجد proptest حالة ثانية: عند إبقاء الحركات (`strip_diacritics(false)`) مع إزالة التطويل، فإن تطويلًا يفصل حركتين بترتيب غير قانوني (`U+064F` + تطويل + `U+064B`) يمنع إعادة الترتيب في NFC الأولى، وبعد إزالة التطويل تُعيد NFC الثانية ترتيبهما (`U+064B` + `U+064F`)؛ لذلك استُثنيت هذه التركيبة من خاصية idempotence ووُثّقت باختبار خاص، بينما الافتراضي وكل الصفوف الذهبية ثابتة. **المراجعة اليدوية لمسارات التحويل الحرجة:** `tokenize` (`src/tokenizer.rs`: الشرائح من `char_indices`/`text.len()` على حدود UTF-8، و`position.wrapping_add`)، `normalize_into`/`fold_digit` (`src/normalize.rs`: `char::from_u32(...).unwrap_or(c)` بديل غير مُسبِّب للpanic للمدى ASCII المضمون، وبلا slicing)، `StopWordFilter::is_stopword` (`HashSet` + `normalize_into` بلا فهرسة/فتح قيم)، `light_stem_range`/`light_stem` (`strip_prefix`/`strip_suffix` وحدود شرائح صحيحة)، و`snowball_stem` (تفويض إلى `tantivy-stemmers` بلا `unwrap`/`panic`) — **لا يوجد `unwrap()`/`expect()`/`panic!`/`unsafe`/فهرسة غير محمية في كود المكتبة غير الاختباري**، والكرت يحتفظ بـ `#![forbid(unsafe_code)]`؛ `expect`/`assert` محصورة في وحدات الاختبار واختبارات doctests. **cargo-fuzz (اختياري):** لم يُشغَّل smoke لأن `cargo-fuzz` غير مثبّت في البيئة (يتطلب تثبيتًا منفصلًا وlibFuzzer/nightly)؛ اكتُفي باختبارات proptest (2×1024 حالة) وجدول الحالات الحدّية كدخان fuzz داخل المستودع. الاختبارات: **122 اختبارًا** افتراضيًا (25 وحدة + 10 analyzer_chain + 10 edge_cases + 20 تطبيع + 12 تجذيع + 10 وقف + 4 tantivy_integration + 11 مقطّع + 2 وحدة CLI + 3 تكامل CLI + 15 doctests) و**136** مع `--features snowball` (27 + 11 + 10 + 20 + 9 + 12 + 10 + 4 + 11 + 2 + 3 + 17). البوابات المحلية: fmt نظيف، clippy نظيف (افتراضي + snowball، و1.88.0)، `cargo test --workspace` نظيف (افتراضي + snowball + 1.88.0)، `RUSTDOCFLAGS='-D warnings' cargo doc --no-deps --all-features` نظيف، `validate_data.py` ← `DATA PACKAGE VALID`، و`cargo package --list` يضم `tests/edge_cases.rs`، ولم تتغير `data/`. الفرع `sprint/S9-edge-cases-hardening` عند الـ commit `0f078c8` موسوم `sprint-9`، ودُمج في `main` بالـ commit `d9baf9e`. CI التشغيل [51193349740](https://github.com/Ahmedalduais/tantivy-arabic-analyzer/actions/runs/51193349740) أخضر بالكامل: `Test (stable)` ✓، `Test (1.88.0)` ✓ (MSRV متحقق في CI)، `Validate data package` ✓ (مصفوفة CI الحالية تختبر البناء الافتراضي؛ توسيع CI لـ `--features snowball`/`--all-features` مخطَّط في S12/S14).

**عرض السبرنت:** تقرير proptest + قائمة الحالات الحدّية.
**أسئلة التغذية الراجعة:** هل نضيف fuzz دائم في CI أم ليلي فقط؟

---

### S10 — التكوين وتجربة المطوّر
- **الحالة:** 🟩 | **المدة:** 1–2 يوم | **ابدأ:** 2026-12-23 | **انتهى:** 2026-12-23
- **هدف السبرنت:** جعل الكرت مريحًا للمستخدمين ذوي الاحتياجات المختلفة.
- **المخرَج:** `ArabicAnalyzerConfig` نهائي + أمثلة سيناريوهات + جدول تركيبات الخيارات.

**المهام:**
- [x] 🟩 تنفيذ `ArabicAnalyzerConfig` بأعلام واضحة (`strip_diacritics`، `strip_tatweel`، `normalize_alef`، `normalize_ta_marbuta`، `normalize_alef_maksura`، `lowercase_latin`، `normalize_digits`) + `Default` موثّق + `From<Config>` للـ Builder.
- [x] 🟩 presets: `arabic_search` (الافتراضي: تطبيع + وقف 442 + تجذيع خفيف)، `lucene_compatible` (تطبيع + وقف Lucene المطبَّع 88 + تجذيع خفيف)، `minimal` (تقطيع فقط).
- [x] 🟩 توثيق كل خيار مع مثال أثره على كلمة، بما فيه الخياران الجديدان `lowercase_latin` و`normalize_digits` (مطابقة Lucene) وخيارات التعطيل.
- [x] 🟩 جدول اختبار تركيبات: 8 تركيبات من (تطبيع مفعّل/معطّل) × (وقف مفعّل/معطّل) × (تجذيع مفعّل/معطّل).
- [x] 🟩 تحديث README بجدول الخيارات وpresets.

**اختبارات نهاية السبرنت (بوابة القبول):**
- [x] 🟩 كل تركيبة من الجدول تعطي مخرجًا متوقعًا (8 اختبارات على الأقل).
- [x] 🟩 `Default` يطابق `arabic_search`.
- [x] 🟩 كل خيار من الخيارات السبعة يُعطَّل منفردًا ويُختبر على الحالة المناسبة في `data/golden/normalization.tsv` (بما فيها `lowercase_latin` و`normalize_digits`).
- [x] 🟩 doc-tests لكل خيار/مثال في README (إن أمكن).
- [x] 🟩 `cargo test --all-features` أخضر.

> **ملاحظة تنفيذ S10 (2026-12-23):** أُنجزت المهام وبوابة القبول محليًا (CI يُسجَّل في commit الإغلاق بعد الدفع). **`ArabicAnalyzerConfig` وتوثيقه:** `src/config.rs` يوثّق الآن كل حقل من الحقول السبعة مع أمثلة قبل/بعد وحالة التعطيل (`strip_diacritics`: `كِتَاب → كتاب`/`هَٰذَا → هذا`، `strip_tatweel`: `كـــتاب → كتاب`، `normalize_alef`: `أحمد → احمد`، `normalize_ta_marbuta`: `مكتبة → مكتبه` مع تنبيه أن الـ stemmer يزيل `ة` حتى عند تعطيل الخيار، `normalize_alef_maksura`: `مصطفى → مصطفي`، `lowercase_latin`: `Hello → hello`، `normalize_digits`: `١٢٣ ۱۲۳ → 123 123`)، ومفتاح المرحلة `normalize=false` الذي يتخطى NFC والخيارات السبعة معًا، وحقلي `stopwords` و`stemmer`؛ ووُضّح أن `lowercase_latin` و`normalize_digits` امتدادان موثّقان للمشروع لأن `ArabicNormalizer` في Lucene يترك حالة اللاتينية والأرقام العربية-الهندية كما هي. أُضيف doctest تنفيذي على `ArabicAnalyzerConfig` يغطي الخيارات السبعة مفعّلةً ومعطّلةً منفردة ومفتاح `normalize` والـ presets والتحويل `From<ArabicAnalyzerConfig>` إلى `ArabicAnalyzerBuilder`. وفي `src/analyzer.rs` وُثّق `from_config`/التحويل القياسي ووُسّع doctest الخاص بالـ Builder ليشمل `from_config` و`into()`. **`tests/configuration.rs` (13 اختبارًا):** (1) **ثمانية اختبارات منفصلة**، واحد لكل خلية في جدول (تطبيع × وقف × تجذيع) على الجملة `والكتابُ في المكتبةِ`: `(off, off, off) → والكتابُ|في|المكتبةِ`، `(off, off, light) → كتابُ|في|مكتبةِ`، `(off, on, off) → والكتابُ|المكتبةِ`، `(off, on, light) → كتابُ|مكتبةِ`، `(on, off, off) → والكتاب|في|المكتبه`، `(on, off, light) → كتاب|في|مكتب`، `(on, on, off) → والكتاب|المكتبه`، `(on, on, light) → كتاب|مكتب`، وكل اختبار يتحقق أيضًا من أن حقول الإعداد تطابق التركيبة؛ (2) `default_config_matches_arabic_search` يثبت تطابق `ArabicAnalyzerConfig::default()` و`ArabicAnalyzer::default()` و`ArabicAnalyzer::builder().build()` مع `arabic_search`؛ (3) `config_converts_into_analyzer_and_builder` يختبر `ArabicAnalyzer::from(config)` و`ArabicAnalyzerBuilder::from(config)` وسلوك التحليل؛ (4) `each_option_flag_changes_the_expected_word` يعطّل كل خيار من السبعة منفردًا على كلمته ويقارن الخرج مفعّلًا ومعطّلًا (مع `normalize=false`)؛ (5) `golden_normalization_rows_pass_through_analyzer_config` يمرّر **كل صفوف `data/golden/normalization.tsv` الـ43** عبر `ArabicAnalyzer::new(config)` (وقف وتجذيع معطّلان، والخيارات تُقرأ من عمود `options`) ويطابق المتوقع حرفيًا؛ (6) `each_normalization_option_disabled_alone_matches_golden_rows` يغطي الحالات التي يكون فيها كل خيار هو الوحيد المعطّل (`strip_diacritics` صفان، `strip_tatweel` صف، `normalize_alef` صفان، `normalize_ta_marbuta` صف، `normalize_alef_maksura` صف، `lowercase_latin` صف، `normalize_digits` صفان = 10 صفوف) مع التحقق من عدد الصفوف لكل خيار. **`README.md`:** قسم «Configuration and presets» جديد يشمل جدول الـ presets مع دوال الـ config، وجدول الحقول الكامل مع افتراضي `arabic_search` ومقارنة `NormalizationFilter::default()` (التي تبقي `ة`/`ى` معطّلتين) وأثر كل خيار وأمثلة مفعّل/معطّل، وجدول سيناريوهات (بحث عام، توافق Lucene، تقطيع خام، دقة أولى بإبقاء `ة`/`ى` بلا تجذيع، إبقاء كلمات الوقف)، ومصفوفة التركيبات الثمانية، وعيّنة كود للـ config والـ `From` والـ builder الاختياري، وأمر تشغيل المثال؛ وحُدّثت الحالة العامة وقائمة الأمثلة وهيكل المستودع والنطاق المخطَّط. **`examples/configuration.rs`:** مثال تنفيذي يطبع جدول أثر الخيارات السبعة (مفعّل/معطّل) ومفتاح `normalize`، ثم يشغّل سيناريوهين مختلفي الإعداد: (1) `ArabicAnalyzerConfig::default()` على `والكتابُ في المكتبةِ` ← `كتاب | مكتب`، و(2) إعداد «الدقة أولًا» (`normalize_ta_marbuta=false`، `normalize_alef_maksura=false`، `stemmer=None`) مبنيًا عبر `From<ArabicAnalyzerConfig>` على `المكتبةُ في مصطفى` ← `المكتبة | مصطفى`؛ شُغّل المثال وتحقّقت مخرجاته. **`CHANGELOG.md`:** قيد S10 تحت `[Unreleased]`. **قرار المالك من S9:** «ليلي فقط» — fuzz (cargo-fuzz) ليلي فقط وليس ضمن CI لكل دفعة، وأُضيفت مهمة صريحة له في S14. الاختبارات: **136 اختبارًا** افتراضيًا (`cargo test --workspace`: 25 وحدة + 10 analyzer_chain + 13 configuration + 10 edge_cases + 20 تطبيع + 12 تجذيع + 10 وقف + 4 tantivy_integration + 11 مقطّع + 2 وحدة CLI + 3 تكامل CLI + 16 doctests) و**150** مع `--workspace --all-features` (27 + 11 + 13 + 10 + 20 + 9 snowball + 12 + 10 + 4 + 11 + 2 + 3 + 18 doctests)؛ و`cargo test --all-features` (بوابة الخطة الحرفية، على الكرت) أخضر بـ **145** اختبارًا. البوابات المحلية: fmt نظيف، clippy نظيف (افتراضي + snowball، و1.88.0)، `cargo test --workspace` و`--all-features` و1.88.0 نظيفة، `RUSTDOCFLAGS='-D warnings' cargo doc --no-deps --all-features` نظيف، `python -X utf8 data/tools/validate_data.py` ← `DATA PACKAGE VALID`، `cargo package --list` يضم `examples/configuration.rs` و`tests/configuration.rs`، ولم تتغير `data/`. الفرع `sprint/S10-config-dx` عند الـ commit `25c0eea` موسوم `sprint-10`، ودُمج في `main` بالـ commit `7d41420`. CI التشغيل [51198911051](https://github.com/Ahmedalduais/tantivy-arabic-analyzer/actions/runs/51198911051) أخضر بالكامل: `Test (stable)` ✓، `Test (1.88.0)` ✓ (MSRV متحقق في CI)، `Validate data package` ✓ (مصفوفة CI الحالية تختبر البناء الافتراضي؛ توسيع CI لـ `--features snowball`/`--all-features` وfuzz الليلي مخطَّط في S14).

**عرض السبرنت:** README محدّث + تشغيل مثالين مختلفين الإعداد.
**أسئلة التغذية الراجعة:** ما الإعداد الافتراضي الأنسب لجمهور عام؟ هل تحتاج preset آخر؟

---

### S11 — تقييم الجودة على مدونة عربية
- **الحالة:** 🟩 | **المدة:** 2 أيام | **ابدأ:** 2026-12-23 | **انتهى:** 2026-12-23
- **هدف السبرنت:** إثبات التحسّن بالأرقام لا بالانطباع.
- **المخرَج:** `data/eval/report.md` + `tests/evaluation.rs` (البيانات جاهزة مسبقًا في `data/eval/`: `corpus.tsv`، `queries.tsv`، `qrels.tsv`، `README.md`).

**المهام:**
- [x] 🟩 اعتماد المدونة الجاهزة `data/eval/corpus.tsv`: 40 مستندًا عربيًا أصليًا في 12 مجالًا (مرخّصة MIT OR Apache-2.0) بدل إنشاء مدونة جديدة، والتحقق من تغطيتها.
- [x] 🟩 اعتماد الاستعلامات الجاهزة `data/eval/queries.tsv` (25 استعلامًا: 23 إيجابيًا تغطي الهمزات وة وى والتشكيل والسوابق والأرقام والجموع + استعلام وقف فقط + استعلام سلبي).
- [x] 🟩 اعتماد `data/eval/qrels.tsv` (25 زوجًا) المولّد من `queries.tsv`؛ يتحقق `build_data.py` آليًا من أن 23/23 استعلامًا إيجابيًا تطابق مجموعة المستندات المتوقعة بالضبط.
- [x] 🟩 كتابة `tests/evaluation.rs` يحسب Recall@5 لمحللنا (`arabic_search`) مقابل محلل Tantivy الافتراضي (`SimpleTokenizer`/`default`) على النص الخام وفق بروتوكول `data/eval/README.md` (لاحظ أن 0.000 في البنّاء حد أعلى تقديري وليس القياس الفعلي).
- [x] 🟩 إعداد `data/eval/report.md`: جدول النتائج الفعلية + شرح الحالات التي فشل فيها المحلل الافتراضي + الفرق بين القياس الفعلي والحد التقديري.

**اختبارات نهاية السبرنت (بوابة القبول):**
- [x] 🟩 Recall@5 لمحللنا ≥ 0.90.
- [x] 🟩 Recall@5 للمحلل البسيط الفعلي أقل من 0.50 (يُسجَّل الرقم الفعلي؛ إن تجاوز 0.50 نراجع قسوة المجموعة).
- [x] 🟩 `tests/evaluation.rs` يحرس العتبتين تلقائيًا، ويتحقق من `q24` (لا رموز/لا نتائج) و`q25` (لا نتائج).
- [x] 🟩 `data/eval/report.md` يعرض الجدول بأرقام محدثة ويشير إلى `qrels.tsv`.
- [x] 🟩 `cargo test` كامل (مع `tests/evaluation.rs`) أخضر.

> **ملاحظة تنفيذ S11 (2026-12-23):** أُنجزت المهام وبوابة القبول محليًا (CI يُسجَّل في commit الإغلاق بعد الدفع). **`tests/evaluation.rs` (4 اختبارات):** يقرأ `corpus.tsv` و`queries.tsv` و`qrels.tsv` عبر `CARGO_MANIFEST_DIR`، ويبني فهرسين مؤقتين منفصلين على القرص بـ `tempfile` (فهرسه مُسقط قبل `TempDir` على Windows) وفق البروتوكول حرفيًا: حقل نصي واحد `content` يحمل `title + " " + body` لكل مستند من الأربعين، مع `doc_id` مخزّنًا. فهرس المحلل يسجّل `ArabicAnalyzer::new(ArabicAnalyzerConfig::default())` باسم `"arabic"`، وفهرس خط الأساس يستخدم محلل Tantivy الافتراضي `"default"` (`SimpleTokenizer` + `RemoveLongFilter` + `LowerCaser`) على النص الخام بلا NFC ولا تطبيع عربي ولا وقف ولا تجذيع. تُشغَّل الاستعلامات الـ25 عبر `QueryParser::for_index` على الحقل `content` مع `TopDocs::with_limit(5).order_by_score()` (BM25)، ويُحسب `Recall@5` لكل استعلام إيجابي = (المستندات ذات الصلة في أفضل 5) ÷ (إجمالي المستندات ذات الصلة في `qrels.tsv`) ثم المتوسط الحسابي على الـ23. **النتائج الفعلية المقاسة:** `arabic_search` ← **Recall@5 = 1.0000** (23/23 استعلامًا عند 1.0000؛ العتبة ≥ 0.90)؛ محلل Tantivy الافتراضي ← **Recall@5 = 0.0000** (0/23 استرجع أي مستند ذي صلة؛ العتبة < 0.50)؛ `q24` («في من على») ← 0 رموز بعد التحليل و0 نتائج؛ `q25` («الزرافة») ← 0 نتائج. اختبار رابع يتحقق من سلامة البيانات: 40 مستندًا فريدًا في 12 مجالًا، 25 استعلامًا (23 إيجابيًا + 2 غير موجبين)، 25 زوج qrels بدرجة صلة 1، وتطابق `expected_doc_ids` في `queries.tsv` مع `qrels.tsv` وعدم وجود qrels للاستعلامين السالبين. **`data/eval/report.md`:** تقرير عربي جديد يعرض المنهجية، جدول النتائج الإجمالية (1.0000 مقابل 0.0000 والحد الأعلى التقديري 0.000)، جدول النتائج لكل استعلام إيجابي (أفضل 5 و`Recall@5` لكل محلل)، جدول `q24`/`q25`، شرح أسباب فشل المحلل الافتراضي في 23/23 مصنّفة حسب الميزة (الهمزات، `ة`/`ى`، التشكيل، السوابق واللواحق، الأرقام العربية-الهندية)، وتوضيح الفرق بين القياس الفعلي داخل Tantivy والحد الأعلى التقديري في `manifest.json`؛ وأُضيف إلى الحزمة عبر إعادة تشغيل `build_data.py` (لتحديث بصمته في `manifest.json`، ولم تتغير ملفات `data/` المولّدة الأخرى) ثم `validate_data.py` ← `DATA PACKAGE VALID`. **`README.md`:** قسم «Quality evaluation» جديد بالجدول والعتبات وأمر إعادة الإنتاج ورابط التقرير، وتحديث الحالة وهيكل المستودع والنطاق المخطَّط. **`CHANGELOG.md`:** قيد S11 تحت `[Unreleased]`. **قرار المالك من S10:** «لا» — لا حاجة إلى preset إضافي والإعداد الافتراضي الحالي (`arabic_search`) مناسب. الاختبارات: **140 اختبارًا** افتراضيًا (`cargo test --workspace`: 25 وحدة + 10 analyzer_chain + 13 configuration + 4 evaluation + 10 edge_cases + 20 تطبيع + 12 تجذيع + 10 وقف + 4 tantivy_integration + 11 مقطّع + 2 وحدة CLI + 3 تكامل CLI + 16 doctests) و**154** مع `--workspace --all-features` (27 + 11 + 13 + 4 + 10 + 20 + 9 snowball + 12 + 10 + 4 + 11 + 2 + 3 + 18 doctests)؛ و`cargo test --all-features` (بوابة الخطة الحرفية، على الكرت) أخضر بـ **149** اختبارًا. البوابات المحلية: fmt نظيف، clippy نظيف (افتراضي + snowball، و1.88.0)، `cargo test --workspace` و`--all-features` و1.88.0 نظيفة، `RUSTDOCFLAGS='-D warnings' cargo doc --no-deps --all-features` نظيف، `build_data.py` ← `ALL VALIDATIONS PASSED` و`validate_data.py` ← `DATA PACKAGE VALID`، `cargo package --list` يضم `tests/evaluation.rs` و`data/eval/report.md`، الفرع `sprint/S11-quality-evaluation` عند الـ commit `14c4ea7` موسوم `sprint-11`، ودُمج في `main` بالـ commit `4d132fa`. CI التشغيل [51202015357](https://github.com/Ahmedalduais/tantivy-arabic-analyzer/actions/runs/51202015357) أخضر بالكامل: `Test (stable)` ✓، `Test (1.88.0)` ✓ (MSRV متحقق في CI)، `Validate data package` ✓ (مصفوفة CI الحالية تختبر البناء الافتراضي؛ توسيع CI لـ `--features snowball`/`--all-features` وfuzz الليلي مخطَّط في S14).

**عرض السبرنت:** جدول قبل/بعد بالأرقام + أمثلة استعلامات فشل فيها البسيط.
**أسئلة التغذية الراجعة:** هل الأرقام مقنعة؟ هل تضيف استعلامات من مجالك؟
**ملاحظة:** المدونة الأصلية جاهزة في `data/eval/corpus.tsv`؛ لا حاجة لمصدر خارجي. أي استعلام جديد يُضاف إلى `queries.tsv` ثم يُعاد تشغيل `build_data.py` و`validate_data.py`.

---

### S12 — القياسات والأداء
- **الحالة:** 🟩 (مراجعة 2026-12-24) | **المدة:** 1–2 يوم | **ابدأ:** 2026-12-23 | **انتهى:** 2026-12-24 (النسخة الأولى 2026-12-23، المراجعة 2026-12-24)
- **هدف السبرنت:** معرفة السرعة وتوثيقها، وإغلاق أي عنق زجاجة واضح.
- **المخرَج:** `benches/analyze_bench.rs` + `benches/index_bench.rs` + `benches/memory_bench.rs` + `benches/common/` + `benches/README.md` + `data/s12_measurements.json` (v2) + الرسم البياني الأبيض بخط منحنٍ وأعمدة تشتت.

**المهام:**
- [x] 🟩 إضافة `criterion` كـ dev-dependency.
- [x] 🟩 Bench للتحليل: 10,000 مستند/كلمة عربية (مشكولة وغير مشكولة) وقياس كلمات/ثانية.
- [x] 🟩 Bench للفهرسة: بناء فهرس صغير وقياس الزمن.
- [x] 🟩 Bench للاستعلام: 100 استعلام وقياس المتوسط.
- [x] 🟩 تسجيل خط الأساس في `benches/README.md` (الجهاز، الإصدار، الأرقام).
- [x] 🟩 تحسين سريع واحد على الأقل إن وُجد عنق زجاجة (توثيق قبل/بعد).
- [x] 🟩 (مراجعة 2026-12-24) `benches/memory_bench.rs`: عدّاد تخصيص عام (`GlobalAlloc`) لطلبات التخصيص والبايتات المطلوبة والذروة الحية والمحتفظ به + ذروة RSS مساعدة للفهرسة + `benches/common/index.rs` المشترك.
- [x] 🟩 (مراجعة) توسيع الجولات المتبادلة: **5 جولات** للتحليل/التحجيم و**7 جولات** للفهرسة/الاستعلام (كانت 3 و5)، ببناء النسختين من ملفات القياس نفسها.
- [x] 🟩 (مراجعة) فصل الاستعلام الرئيسي `query_primary/1000_queries_4000_docs` عن التشخيصي `query_diagnostic/100_queries_40_docs` (كلاهما على فهرس في الذاكرة).
- [x] 🟩 (مراجعة) إضافة أعمدة مدى أدنى–أقصى عبر الجولات إلى الرسم الأبيض وتحديث JSON (schema `s12-benchmarks-v2`) والوثائق.

**اختبارات نهاية السبرنت (بوابة القبول):**
- [x] 🟩 `cargo bench` يعمل وينتج أرقامًا.
- [x] 🟩 تحقيق هدف ≥ 200k كلمة/ثانية في التحليل (أو توثيق الرقم المتحقق وسبب الفارق).
- [x] 🟩 الأرقام موثقة في `benches/README.md`.

> **ملاحظة تنفيذ S12 (2026-12-23):** أُنجزت المهام وبوابة القبول محليًا ثم في CI (التشغيل [51211925671](https://github.com/Ahmedalduais/tantivy-arabic-analyzer/actions/runs/51211925671) أخضر بالكامل). **الاعتماديات والملفات:** أُضيف `criterion = { version = "0.5.1", default-features = false, features = ["cargo_bench_support"] }` كـ dev-dependency (مع `Cargo.lock`، بلا اعتماديات جديدة في بناء المكتبة) وهدفا `[[bench]]` بـ `harness = false`: `analyze_bench` و`index_bench`. ملفات `benches/`: `analyze_bench.rs` (يقيس `ArabicAnalyzerConfig::default()` = `arabic_search`: `arabic_search/unvocalized_10k` = 10,000 كلمة من نثر المدونة الأربعينية بعد إزالة الحركات، 528 مستندًا و8,458 رمزًا ناجيًا؛ `arabic_search/vocalized_10k` = 10,000 كلمة مشكولة من المستند `d03`، 556 مستندًا و8,889 رمزًا؛ ومجموعة `scaling/unvocalized/{1000,2000,5000,20000}`؛ الإنتاجية بكلمات الإدخال/ثانية عبر `Throughput::Elements` لا بالرموز الناجية)، و`index_bench.rs` (`indexing_disk/40_docs` على القرص مع commit/fsync؛ `indexing_ram/{40,400,4000}_docs` بـ `Index::create_in_ram`؛ `query/100_queries_40_docs` = 25 استعلامًا × 4 على فهرس 40 مستندًا عبر `QueryParser` و`TopDocs::with_limit(5)` مع نفس اختصار الاستعلامات الصفرية الرموز في `tests/evaluation.rs`؛ الإعداد مستبعد بـ `iter_batched` والزمن يشمل الكاتب والإضافة و`commit` و`wait_merging_threads`)، و`common/mod.rs` (قارئات `data/eval/corpus.tsv` و`queries.tsv` عبر `CARGO_MANIFEST_DIR`)، و`README.md` (تقرير الأداء بالعربية)، و`data/s12_measurements.json` (الأرقام الخام والوسائط والبيئة والمنهجية)، و`render_chart.py` (مولّد SVG ببايثون القياسي فقط)، و`charts/throughput.svg`. **البيئة:** Lenovo ThinkPad 20EQS3B200، Windows 10 Pro 10.0.19045، Intel Xeon E3-1505M v5 @ 2.80 GHz (4 أنوية/8 خيوط)، 15.8 GB RAM، خطة طاقة Balanced، rustc/cargo 1.99.1 (`x86_64-pc-windows-msvc`)، الكرت 0.0.1، Tantivy 0.27.0، Criterion 0.5.1. **المنهجية ومعالجة الضجيج:** الجهاز مشترك مع عمل مكتبي وظهرت تقلبات كبيرة بين التشغيلات؛ لذلك بُنيت نسختان تنفيذيتان من ملفات القياس نفسها (بلا تحسين/بالتحسين)، وشُغِّلتا بالتناوب على الجهاز نفسه: 3 جولات للتحليل و5 جولات للفهرسة/الاستعلام (الأرقام الخام لكل جولة محفوظة في JSON)، والقيم المنشورة هي **وسيط** متوسطات Criterion عبر الجولات. كما حُفظ خط الأساس الفردي الأول في `baseline_single_run`. **التحسين المنفَّذ (بلا تغيير سلوك أو واجهة عامة ولا اعتمادية جديدة):** (1) `src/stopwords.rs`: `lookup_may_change(word)` يتخطى إعادة التطبيع والنسخ والبحث الثاني في `is_stopword` عندما لا يمكن لمرشِّح البحث تغيير الرمز (مع `is_nfc_quick`)، (2) `src/normalize.rs`: `may_change(token, filter)` يتخطى نسخ المخزن المؤقت في `NormalizationTokenStream::advance` عندما يكون الرمز غير فارغ وNFC مؤكدًا ولا يفعّله أي خيار مفعَّل (الحالات `Maybe`/`No` تبقى على المسار الكامل)، (3) `src/analyzer.rs`: `build_pipeline` يبني السلسلة الملموسة (`NormalizationTokenizer` ← `StopWordTokenizer` ← `StemmerTokenizer`) ويغلّفها مرة واحدة عبر `box_with_stemmer` بدل تغليف كل مرحلة في `DynTokenizer`؛ وأُضيفت اختبارات وحدة (`lookup_may_change_detects_every_lookup_class`، `fast_path_matches_when_normalization_is_a_no_op`، وتحديث `lookup_matching_and_toggles`). **النتائج الأساسية (وسيط الجولات المتبادلة):** التحليل غير المشكول 10k: 13.13 → 11.02 ms = 761,462 → **907,550 كلمة/ث** (**+19.2%**)؛ المشكول 10k: 19.87 → 15.15 ms = 503,172 → **659,960 كلمة/ث** (**+31.2%**)، وكلتاهما فوق هدف ≥ 200k بفارق كبير (≈4.5× و≈3.3×)؛ التحجيم غير المشكول بعد التحسين: 1k = 953,380، 2k = 950,647، 5k = 947,018، 20k = 921,006 كلمة/ث (قبل: 673,925 / 780,846 / 763,357 / 738,557)؛ فهرس الذاكرة 4,000 مستند: 60.94 → 49.15 ms (**−19.3%**، النسخة المحسَّنة أسرع في الجولات الخمس كافة)؛ 400 مستند: 17.02 → 16.58 ms (−2.6% داخل الضجيج)؛ 40 مستندًا في الذاكرة: 14.17 → 15.36 ms (+8.4% ضجيج)؛ 40 مستندًا على القرص: 135.49 → 141.09 ms (+4.1% ضجيج، تكلفة commit/fsync ~130 ms تهيمن)؛ دفعة الـ100 استعلام: 2.92 → 4.13 ms (جولات قبل 2.43–3.56 ms ومقابلها بعد 1.79–4.90 ms؛ **غير حاسم** ولا ندّعي تحسّنًا أو تراجعًا، وخط الأساس الموثوق ~2–5 ms لكل 100 استعلام = 20–50 µs/استعلام). **خط الأساس الفردي الأول:** غير مشكول 11.57 → 8.68 ms (864,184 → 1,152,443 كلمة/ث، +33.4%)؛ مشكول 18.20 → 14.58 ms (549,409 → 686,078، +24.9%)؛ استعلامات 3.61 → 2.43 ms. **الرسم البياني المطلوب من المالك:** `benches/charts/throughput.svg` (960×580) بخلفية بيضاء صريحة `#ffffff`، منحنيان ناعمان بمسارات Cubic Bezier مولّدة بـ PCHIP/Fritsch–Carlson من النقاط المقاسة فعلًا (1k/2k/5k/10k/20k على محور لوغاريتمي)، خط هدف أخضر متقطع عند 200k كلمة/ث، بطاقات أرقام (غير مشكول 10k، مشكول 10k، بناء فهرس 4,000 مستند)، وتذييل بالبيئة؛ `render_chart.py` بلا اعتماديات خارجية ويولّد الملف حتميًا من `s12_measurements.json` (تحقق تجزئة SHA-256 ثابتة عند إعادة التوليد)، والرسم مُضمَّن في `README.md` (قسم Performance جديد بالجدول والأرقام والأوامر) وفي `benches/README.md`؛ كما حُدِّث `CHANGELOG.md` تحت `[Unreleased]` (قسمَا Added وChanged) وهيكل المستودع والنطاق المخطَّط في README. **البوابات المحلية:** `cargo fmt --all -- --check` نظيف؛ `cargo clippy --workspace --all-targets -- -D warnings` نظيف (افتراضي، ومع `--features snowball`، وعلى 1.88.0)؛ `cargo test --workspace` ← **142 اختبارًا ناجحًا** افتراضيًا (27 وحدة + 10 analyzer_chain + 13 configuration + 4 evaluation + 10 edge_cases + 20 normalize + 12 stemming + 10 stopwords + 4 tantivy_integration + 11 tokenizer + 2 وحدة CLI + 3 تكامل CLI + 16 doctests)، و`cargo test --workspace --all-features` ← **156** (29 + 11 + 13 + 10 + 4 + 20 + 9 snowball + 12 + 10 + 4 + 11 + 2 + 3 + 18)، و`cargo test --all-features` على الكرت ← **151**، و`cargo +1.88.0 test --workspace` ← 142 ناجحًا؛ `cargo doc --no-deps --all-features` نظيف؛ `python -X utf8 data/tools/validate_data.py` ← `DATA PACKAGE VALID` ولا تغييرات في `data/`؛ `cargo package --allow-dirty --list` يضم ملفات `benches/` كلها (ومنها SVG وJSON). **تشغيل `cargo bench` النهائي (البوابة الحرفية، بعد الدمج والدفع):** خرج بالرمز 0 وطبع الأرقام: `analyze_bench` غير مشكول 8.91 ms (1,122,900 كلمة/ث) ومشكول 13.37 ms (747,820 كلمة/ث)، و`index_bench` فهرس الذاكرة 4,000 مستند 44.39 ms والقرص 40 مستندًا 138.35 ms و100 استعلام 1.93 ms (تشغيل فردي أسرع من الوسائط بسبب هدوء الجهاز نسبيًا؛ الوسائط المتبادلة هي المعتمدة في الوثائق). **الفرع والدمج:** الفرع `sprint/S12-benchmarks` عند الـ commit `3c72d93` موسوم `sprint-12`، ودُمج في `main` بالـ commit `5bb890a`. **CI التشغيل [51211925671](https://github.com/Ahmedalduais/tantivy-arabic-analyzer/actions/runs/51211925671) أخضر بالكامل:** `Test (stable)` ✓، `Test (1.88.0)` ✓ (MSRV متحقق في CI)، `Validate data package` ✓.

**عرض السبرنت:** جدول أرقام الأداء + الرسم البياني الأبيض بخط منحنٍ في README (حُدِّث بالمراجعة: أعمدة مدى أدنى–أقصى عبر الجولات + جدول بصمة الذاكرة).
**أسئلة التغذية الراجعة:** هل تريد هدف أداء أكثر صرامة؟ هل تهمّك البصمة الذاكرية (memory footprint)؟
**رد المالك (2026-12-24):** «اكتمال القياس ⚠️ ينقص قياس الذاكرة (memory footprint) / عرض النتائج غير الحاسمة ⚠️ يُفضّل فصلها أو تكبير العينة / الرسم البياني ⚠️ يُفضّل إضافة تشتت (error bars) / هل تتفق معي اولا» — وافق المساعد على الخطة، ثم قال المالك «نعم ابداء التنفيذ»، فنُفِّذت مراجعة S12 كاملة أدناه.

> **ملاحظة مراجعة S12 (2026-12-24 — استجابة لملاحظات المالك):** **ما نُفِّذ:** (1) **قياس الذاكرة:** `benches/memory_bench.rs` (هدف `harness = false` ثالث) يثبّت `CountingAllocator` ويسحب بعد التسخين: طلبات التخصيص، إجمالي البايتات المطلوبة، أعلى ذاكرة حية فوق خط الأساس، وصافي المحتفظ به؛ ولفهرس 4,000 مستند يضيف ذروة RSS للعملية وفرقها (Windows `K32GetProcessMemoryInfo` عبر `unsafe extern "system"` داخل bench فقط؛ Linux `/proc/self/status`). **نتائج التحليل (حتمية، تطابقت الجولات الخمس):** غير مشكول 10k: 3,156→**528** طلب تخصيص (−83.3%، طلب واحد لكل مستند من 528) وبايتات 98,866→**54,912** B (−44.5%) وذروة حية 184→**104** B (−43.5%) ومحتفظ به 0؛ مشكول 10k: 3,336→**556** (−83.3%) وبايتات 104,528→**57,824** B (−44.7%) وذروة 176→**104** B (−40.9%). **الفهرسة 4,000 مستند (وسيط 5 جولات متبادلة):** طلبات 86,183→**47,385** (−45.0%، مديات منفصلة 86,059–86,194 مقابل 47,364–47,528)، بايتات مطلوبة 67.17→66.57 MB (−0.9%)، ذروة حية 50.16→50.19 MB (+0.1%، ~50 MB تحكمها ميزانية كاتب Tantivy 50 MiB)، محتفظ به 345.7→344.8 KB (−0.3%)، ذروة RSS مساعدة 30.30→30.45 MB (+0.5%، مديات متداخلة) وفرق الذروة 2.54→2.66 MB (+4.5%، متداخلة). (2) **التحليل (وسيط 5 جولات متبادلة):** غير مشكول 10k: 11.08→8.40 ms = 902,848→**1,189,887 كلمة/ث** (**+31.8%**، أسرع في 5/5، مديات 769k–939k مقابل 1.12M–1.22M غير متداخلة)؛ مشكول 10k: 17.76→12.79 ms = 563,004→**781,568 كلمة/ث** (**+38.8%**، 5/5، 486k–641k مقابل 737k–808k)؛ التحجيم: 1k 732,927→1,211,948 (+65.4%)، 2k 888,370→1,160,224 (+30.6%)، 5k 930,355→1,213,645 (+30.5%)، 20k 914,875→1,155,510 (+26.3%)؛ كل الجولات الخمس أسرع بعد التحسين في كل الأحجام والمديات منفصلة. (3) **الفهرسة والاستعلام (وسيط 7 جولات متبادلة):** فهرس 4k في الذاكرة 53.59→**44.98 ms** (74,646→88,931 مستند/ث، **−16.1%** وقتًا، أسرع 7/7، مديات 51.27–58.44 مقابل 43.63–48.28 منفصلة)؛ 400 مستند 16.68→15.77 ms (−5.5%، 6/7، تداخل جزئي 15.98–18.56 مقابل 15.60–17.72)؛ 40 مستندًا في الذاكرة 13.51→13.54 ms (+0.2%، 4/7، متداخلة)؛ 40 مستندًا على القرص 137.94→136.77 ms (−0.9%، 3/7، متداخلة 129.29–141.65 مقابل 129.72–143.71). **الاستعلام:** فُصل الرئيسي `query_primary/1000_queries_4000_docs` (1,000 استعلام على فهرس 4,000 مستند، 10 عينات) عن التشخيصي `query_diagnostic/100_queries_40_docs` (100 استعلام على 40 مستندًا، 100 عينة)؛ الرئيسي 36.55→34.94 ms (36.55→34.93 µs/استعلام، 27,356→28,625 استعلام/ث، +4.6%، أسرع 5/7، مديات 31.66–45.52 مقابل 24.67–46.03 ms) والتشخيصي 2.32→1.93 ms (23.16→19.33 µs/استعلام، 43,179→51,723، +19.8%، 4/7، 1.90–3.53 مقابل 1.62–3.06 ms) — **كلاهما غير حاسم** لأن مديات الجولات تتداخل ولا يُدّعى فيهما فرق. (4) **الرسم:** `benches/charts/throughput.svg` بقي بخلفية بيضاء صريحة ومنحنيي PCHIP يمران بالوسائط؛ أُضيف عند كل نقطة عمود رأسي بمدى أدنى–أقصى الإنتاجية عبر الجولات (رمادي قبل، أزرق بعد، بطرفين أفقيين ومُزاحين قليلًا) وخلف المنحنيات، وحُدِّث العنوان الفرعي والتذييل والبطاقات. `render_chart.py` يقرأ `chart_scaling_unvocalized` من JSON v2 ويعيد التوليد حتميًا (SHA-256 ثابت). (5) **الملفات:** `benches/common/mod.rs` أُعيد تنظيمه لقارئات/مُنشئ أحمال مشتركة و`benches/common/index.rs` جديد (مخطط/محلل/ميزانية 50 MiB/`add_and_commit`)؛ `benches/analyze_bench.rs` و`index_bench.rs` يستخدمانهما؛ `benches/memory_bench.rs` هدف ثالث؛ `data/s12_measurements.json` ترقية إلى `schema: s12-benchmarks-v2` (بيئة/إصدارات + منهجية + `rounds` + `error_bars` + القيم الخام لكل جولة + `chart_scaling_unvocalized` + قسم `memory`، وأُسقط خط الأساس الفردي القديم)؛ `benches/README.md` و`README.md` (قسم Performance + الحالة + الهيكل) و`CHANGELOG.md` حُدِّثت كلها بأرقام المراجعة؛ ولا تغيير في `src/` ولا `data/`. **البوابات المحلية:** `cargo fmt --all -- --check` نظيف؛ `cargo clippy --workspace --all-targets -- -D warnings` نظيف (افتراضي، ومع `--features snowball`، وعلى MSRV 1.88.0 مع `--all-features`)؛ `cargo test --workspace` ← **142** و`cargo test --workspace --all-features` ← **156** و`cargo test --all-features` على الكرت ← **151** و`cargo +1.88.0 test --workspace` ← **142**؛ `RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --all-features` نظيف؛ `python -X utf8 data/tools/validate_data.py` ← `DATA PACKAGE VALID` ولا تغييرات تحت `data/`؛ `cargo package --allow-dirty --list` يضم `benches/` كلها (`README.md`، `analyze_bench.rs`، `charts/throughput.svg`، `common/index.rs`، `common/mod.rs`، `data/s12_measurements.json`، `index_bench.rs`، `memory_bench.rs`، `render_chart.py`)؛ `python -X utf8 benches/render_chart.py` حتمي (تجزئة SHA-256 ثابتة عند الإعادة). **تشغيل `cargo bench` النهائي (البوابة الحرفية):** خرج بالرمز 0 وشغّل `analyze_bench` و`index_bench` و`memory_bench` وطبع: التحليل غير المشكول 9.99 ms (1,001,500 كلمة/ث) والمشكول 14.49 ms (690,250 كلمة/ث)؛ التحجيم 1k/2k/5k/20k = 1.1558M / 1.1445M / 1.1797M / 1.1984M كلمة/ث؛ فهرس 4,000 مستند في الذاكرة 47.24 ms (84,675 مستند/ث) والقرص 40 مستندًا 139.45 ms و40/400 مستندًا في الذاكرة 13.21/16.33 ms؛ الاستعلام الرئيسي (1,000/4,000) 25.21 ms والتشخيصي (100/40) 2.06 ms؛ والذاكرة حتمية للتحليل (528/556 طلبًا، 54,912/57,824 B، 104 B ذروة) وللفهرس 47,515 طلبًا و66.56 MB و50.17 MB ذروة حية و~30.60 MB RSS (تشغيل فردي؛ الوسائط المتبادلة أعلاه هي المعتمدة). **الفرع والدمج:** الفرع `sprint/S12-benchmarks-revision` عند الـ commit `c56ef89` موسوم `sprint-12-revision` ودُمج في `main` بالـ commit `37e896b`. **CI:** التشغيل الأول [51463313060](https://github.com/Ahmedalduais/tantivy-arabic-analyzer/actions/runs/51463313060) كشف خطأ clippy على Linux فقط في `memory_bench.rs:228` (`trim_split_whitespace` في قراءة `/proc/self/status`، ولم يظهر محليًا على Windows)؛ أُصلح بإزالة `.trim()` قبل `.split_whitespace()` في الـ commit `018d49a`، ثم نجح التشغيل [51463647013](https://github.com/Ahmedalduais/tantivy-arabic-analyzer/actions/runs/51463647013) بالكامل: `Test (stable)` ✓، `Test (1.88.0)` ✓ (MSRV متحقق في CI)، `Validate data package` ✓.

---

### S13 — التوثيق والتغليف
- **الحالة:** 🟩 | **المدة:** 1–2 يوم | **ابدأ:** 2026-12-24 | **انتهى:** 2026-12-24
- **هدف السبرنت:** أن يفهم الكرت مستخدم جديد في خمس دقائق.
- **المخرَج:** README كامل + rustdoc نظيف + CHANGELOG 0.1.0 + حزمة جاهزة.

**المهام:**
- [x] 🟩 كتابة README: المشكلة، الفكرة برسم/جدول، التثبيت والاستخدام، الخيارات وpresets، المقارنة مع Lucene، الأداء، الترخيص، شكر ومرجعية Lucene (Apache-2.0)، وإشارة موجزة إلى `data/` ومصادرها (BSD/MIT/Apache-2.0) واستبعاد GPLv3+.
- [x] 🟩 rustdoc لكل عنصر `pub` مع أمثلة قابلة للتشغيل (`no_run` حيث يلزم).
- [x] 🟩 `CHANGELOG.md` بإصدار 0.1.0 (Keep a Changelog).
- [x] 🟩 ضبط `Cargo.toml` النهائي: keywords/categories/description/readme/license.
- [x] 🟩 `cargo doc --no-deps` نظيف، و`cargo test --doc` ناجح.
- [x] 🟩 `cargo package --list` مراجعة المحتويات.

**اختبارات نهاية السبرنت (بوابة القبول):**
- [x] 🟩 `RUSTDOCFLAGS="-D warnings" cargo doc --no-deps` نظيف.
- [x] 🟩 `cargo test --doc` ناجح.
- [x] 🟩 `cargo package --allow-dirty --no-verify` ثم `cargo package` يبني الحزمة.
- [x] 🟩 README يحتوي أمر تثبيت صحيحًا ومثالًا يعمل عند نسخه.

**عرض السبرنت:** README + صفحة docs.
**أسئلة التغذية الراجعة:** هل الرسالة واضحة لغير الخبير؟ هل هناك سؤال سيسأله مستخدم جديد؟
**رد المالك (2026-12-24):** «نعم / نعم / ابداء السبرنت s14» — الرسالة واضحة لغير الخبير، ولا سؤال إضافي معلّق من مستخدم جديد، وأمر المالك ببدء S14.

> **ملاحظة تنفيذ S13 (2026-12-24):** أُنجزت المهام وبوابة القبول محليًا ثم دُمجت ونجح CI. **`README.md`:** أُضيفت أقسام «The problem» و«How it works» (مخطط السلسلة + جدول مقارنة مع محلل Tantivy الافتراضي) و«Installation» (MSRV 1.88، `cargo add tantivy tantivy-arabic-analyzer`، اعتمادية `Cargo.toml`، ميزة `snowball`، وبدائل git/path حتى النشر على crates.io) و«Quick start» (برنامج كامل يُنسخ إلى `src/main.rs` ويفهرس «والكتابُ في المكتبةِ» ثم يبحث «مكتبه» بـ `QueryParser` ويطبع `Found 1 hit(s) for "مكتبه"`)، مع الإبقاء على أقسام الأداء والاستخدام والخيارات وpresets والبحث وتقييم الجودة والمقطّع والمقارنة مع Lucene وسياسة الترميز وكلمات الوقف والتجذيع الخفيف وSnowball، وتحديث «Roadmap» و«Repository layout» و«Data sources and licenses» (جدول المصادر: Lucene BSD، stopwords-iso MIT، متجهات اختبار Lucene Apache-2.0، المضافة الأصلية MIT OR Apache-2.0، Snowball BSD-3-Clause؛ واستبعاد GPLv3+ صراحةً) و«Acknowledgements» (Lucene Apache-2.0 وغيرها) و«License». تحقّق آلي من 25 عنوانًا و27 رابطًا محليًا/مرساة (أُصلح خطأ إملائي في مرساة `#comparison-with-lucenes-arabicnormalizer`) ومن توازن 52 سياج كود. **اختبار مثال README:** استُخرجت كتلة `rust` من قسم Quick start حرفيًا إلى كرت مؤقت `s13_quickstart` باعتمادية مسار على المستودع، وشُغّل فعليًا فطبع `Found 1 hit(s) for "مكتبه"` بالرمز 0. **rustdoc:** أُضيفت أمثلة تشغيل لكل عنصر عام (بما فيها الحقول العشرة العامة لـ `ArabicAnalyzerConfig` ونوعا `StemmerKind` وطرق `ArabicAnalyzer`/`ArabicAnalyzerBuilder`/`NormalizationFilter`/`StopWordFilter`/`StemmerFilter` والعناصر المُصدَّرة وأنواع المقطّعات والتدفقات)، مع `#![deny(missing_docs)]` في `src/lib.rs`؛ `cargo test --doc` ← **101** اختبارًا افتراضيًا و`--all-features` ← **104**، و`RUSTDOCFLAGS="-D warnings" cargo doc --no-deps` نظيف افتراضيًا ومع كل الميزات وعلى MSRV 1.88.0. **`CHANGELOG.md`:** قسم `[0.1.0] - 2026-12-24` وفق Keep a Changelog (مع إبقاء `[Unreleased]` فارغًا وسجل `[0.0.1] - 2026-12-22`). **`Cargo.toml`:** الإصدار 0.1.0 (وكذلك `cli/Cargo.toml` و`Cargo.lock`)، وصف يذكر Snowball الاختياري، `documentation = "https://docs.rs/tantivy-arabic-analyzer"`، الكلمات الخمس والفئتان الحاليتان، و`exclude` لملفات المستودع فقط (`.github`، `.gitignore`، `rust-toolchain.toml`، `rustfmt.toml` إضافة إلى `agent.md` و`cli`). **الحزمة:** `cargo package --allow-dirty --no-verify` ← **78 ملفًا، 1.0 MiB (249.5 KiB مضغوطًا)**، ثم `cargo package --allow-dirty` بناها وتحقق منها (`Finished dev profile`)؛ المراجعة أكدت ضم `README.md` و`CHANGELOG.md` و`LICENSE-*` و`src/` و`examples/` و`tests/` و`benches/` و`data/` كاملةً، واستبعاد `agent.md` و`cli/` و`.github/` و`.gitignore` و`rust-toolchain.toml` و`rustfmt.toml`. **البوابات:** `cargo fmt --all -- --check` نظيف؛ `cargo clippy --workspace --all-targets -- -D warnings` نظيف افتراضيًا ومع `--all-features` وعلى 1.88.0؛ `cargo test --workspace` ← **227 اختبارًا** (126 وحدة/تكامل + 101 doctest) و`--all-features` ← **242** (138 + 104) وعلى 1.88.0 مع كل الميزات ← **242**؛ `python -X utf8 data/tools/validate_data.py` ← `DATA PACKAGE VALID` ولا تغييرات تحت `data/`. **الفرع والدمج وCI:** الفرع `sprint/S13-docs-packaging` عند الـ commit `e436a3d` موسوم `sprint-13`، ودُمج في `main` بالـ commit `10f3dea`، وأُعيد `cargo package` على الشجرة النظيفة بعد الـ commit فنجح (78 ملفًا). CI التشغيل [51469071257](https://github.com/Ahmedalduais/tantivy-arabic-analyzer/actions/runs/51469071257) أخضر بالكامل: `Test (stable)` ✓، `Test (1.88.0)` ✓، `Validate data package` ✓.

---

### S14 — CI الصارم والإصدار v0.1.0
- **الحالة:** 🟩 | **المدة:** 1 يوم | **ابدأ:** 2026-12-24 | **انتهى:** 2026-12-24
- **هدف السبرنت:** إغلاق المرحلة بإصدار موثوق قابل للنشر.
- **المخرَج:** CI صارم + وسم `v0.1.0` + `cargo publish --dry-run`.

**المهام:**
- [x] 🟩 توسيع CI: `cargo test --all-features`، `cargo test --no-default-features` إن انطبق، `cargo build --features snowball`، `cargo doc` مع `-D warnings`، و`python -X utf8 data/tools/validate_data.py`.
- [x] 🟩 (قرار المالك من S9) إضافة fuzz **ليلي فقط**: workflow مجدول (nightly) يشغّل `cargo-fuzz` على مسارات التحليل/التطبيع، دون تضمينه في CI لكل push.
- [x] 🟩 التأكد من أن CI يعمل على stable وMSRV (واختياريًا beta).
- [x] 🟩 تحديث لوحة التقدم بكل السبرنتات السابقة.
- [x] 🟩 وسم `v0.1.0` + تحديث CHANGELOG بتاريخ اليوم.
- [x] 🟩 تشغيل `cargo publish --dry-run` والتحقق من الحزمة.
- [x] 🟩 (اختياري) تقرير تغطية اختبارات.

**اختبارات نهاية السبرنت (بوابة القبول):**
- [x] 🟩 CI أخضر على كل المصفوفة.
- [x] 🟩 `cargo publish --dry-run` ينجح.
- [x] 🟩 `git tag v0.1.0` موجود على commit الإصدار.
- [x] 🟩 كل مهام السبرنتات S0–S14 معلّمة 🟩.

**عرض السبرنت:** رابط CI + وسم v0.1.0 + سجل الحزمة.
**أسئلة التغذية الراجعة:** هل ننشر فعليًا الآن أم ننتظر مراجعة خارجية أولًا؟

> **ملاحظة تنفيذ S14 (2026-12-24):** أُنجزت كل المهام وبوابة القبول. **CI الصارم (`.github/workflows/ci.yml`):** وُسِّع ليعمل على `stable` وMSRV `1.88.0` (عبر `RUSTUP_TOOLCHAIN`) بالخطوات: `cargo fmt --all -- --check` (stable فقط)، `cargo clippy --workspace --all-targets -- -D warnings` ثم `--all-features`، `cargo build --workspace --no-default-features`، `cargo build --features snowball`، `cargo test --workspace` ثم `--no-default-features` ثم `--all-features`، و`cargo doc --no-deps --workspace` مع `RUSTDOCFLAGS="-D warnings"` (افتراضي وكل الميزات)؛ وبقي job `data` يشغّل `python -X utf8 data/tools/validate_data.py`. أُبقيت المصفوفة على stable و1.88.0 (beta اختيارية في الخطة ولم تُضف). **Fuzz ليلي فقط:** أُنشئت حزمة `fuzz/` (crate مستقلة مستبعدة من الـ workspace ومن الحزمة المنشورة بإضافة `fuzz` إلى `exclude` في `[package]` و`[workspace]` في `Cargo.toml`) بهدفَي `analyze` (المحلل بالـ presets الثلاثة + إعدادات مخصصة + Snowball عند تفعيل الميزة) و`normalize` (المقطّع + خمسة إعدادات للتطبيع)؛ يحوّل كل هدف بايتات الإدخال عبر أبجدية عربية غنية (حروف/حركات/تطويل/همزات/أرقام/لاتينية/ZWJ) ويتحقق من: عدم الـ panic، عدم إفراغ الرموز، صحة offsets على حدود UTF-8، تزايد المواضع، عدم التداخل، ومطابقة كل رمز ناجٍ لرمز خام من `ArabicTokenizer` (الموضع والoffsets)؛ وفي `normalize` يتحقق أيضًا من أثر كل إعداد (إزالة الحركات/التطويل/الأرقام/اللاتينية افتراضيًا، وإزالة `ة`/`ى` في إعداد Lucene). أُضيف `.github/workflows/fuzz.yml`: مجدول يوميًا (`17 2 * * *`) + `workflow_dispatch`، مع nightly و`cargo-fuzz`، ومدة 120 ثانية لكل هدف (`-max_len=4096 -rss_limit_mb=4096 -print_final_stats=1`)، ورفع `fuzz/artifacts/<target>` عند الفشل؛ ولا يعمل في CI لكل push. **التحقق من fuzz:** `cargo check --manifest-path fuzz/Cargo.toml` نجح محليًا (وأُضيف `fuzz/Cargo.lock`)، والتشغيل اليدوي عبر `workflow_dispatch` (التشغيل [51472727538](https://github.com/Ahmedalduais/tantivy-arabic-analyzer/actions/runs/51472727538)) نجح: `normalize` 518,750 تنفيذًا (4,287/ث، 2,479 وحدة جديدة، ذروة RSS 537 MB) و`analyze` 276,626 تنفيذًا (2,286/ث، 2,108 وحدة جديدة، ذروة 494 MB) خلال 120 ثانية لكل هدف، بلا أي انهيار ولا artifacts. **تقرير التغطية (اختياري):** `cargo llvm-cov --workspace --all-features --summary-only` خرج 0: إجمالي workspace **96.44% regions** (2194، 78 مفقودة) و**97.08% دوال** (171، 5) و**96.70% أسطر** (1332، 44)؛ ومكتبة `src/` وحدها **97.87% أسطر** (1196/1222؛ و`config.rs` و`light.rs` و`stopwords.rs` عند 100% أسطر). **التوثيق:** `README.md` (الحالة + Roadmap + قسم «CI and fuzzing» + هيكل المستودع)، و`CHANGELOG.md` تحت `[0.1.0] - 2026-12-24` (قيد S14 في Added مع تقرير التغطية، وقيد في Changed لاستبعاد `fuzz/`)، و`fuzz/README.md`. **البوابات المحلية:** fmt نظيف (workspace وfuzz)؛ clippy نظيف (default + all-features)؛ build no-default وsnowball؛ الاختبارات: **227** افتراضيًا (126 وحدة/تكامل + 101 doctests) و**227** مع `--no-default-features` و**242** مع `--all-features` (138 + 104)؛ doc بـ `-D warnings` نظيف (default + all-features)؛ `validate_data.py` ← `DATA PACKAGE VALID`؛ `cargo package --allow-dirty --list` ← **78 ملفًا** بلا أي ملف من `fuzz/`؛ `cargo publish --dry-run` ← 78 ملفًا، 1.0 MiB (250.7 KiB مضغوطًا)، وبنى الحزمة بنجاح ثم أُجهض الرفع بسبب dry run. وعلى MSRV 1.88.0: clippy (default + all-features) وbuild (no-default + snowball) وdoc (default + all-features) والاختبارات (227/227/242) كلها خضراء. **الوسم والإصدار:** الفرع `sprint/S14-strict-ci-release` عند `97d4c5a` موسوم `sprint-14` ودُمج في `main` بالـ commit `e7b79e4`، وتشغيل CI [51472658407](https://github.com/Ahmedalduais/tantivy-arabic-analyzer/actions/runs/51472658407) أخضر بالكامل: `Test (stable)` ✓، `Test (1.88.0)` ✓، `Validate data package` ✓؛ ثم commit إغلاق S14 على `main` موسوم `v0.1.0`، وأُعيد `cargo publish --dry-run` على شجرة نظيفة فنجح (78 ملفًا، 1.0 MiB / 250.7 KiB مضغوطًا). **التالي:** S15 بانتظار رد المالك على سؤال النشر.

---

### S15 — الإطلاق والتغذية الراجعة المجتمعية
- **الحالة:** ⬜ | **المدة:** 2–3 أيام | **ابدأ:** — | **انتهى:** —
- **هدف السبرنت:** الخروج من الصندوق وجمع آراء مستخدمين حقيقيين.
- **المخرَج:** كرت منشور + إعلان + `FEEDBACK.md` + backlog v0.2.

**المهام:**
- [ ] ⬜ النشر على crates.io بموافقة المالك (`cargo publish`).
- [ ] ⬜ إنشاء موضوع/نقاش في مجتمع Tantivy (GitHub Discussions/Issue) يعرض المشكلة والحل والأرقام.
- [ ] ⬜ نشر منشور قصير في r/rust (اختياري، بموافقة المالك).
- [ ] ⬜ اقتراح تكامل/إشارة إلى `tantivy-stemmers` أو إضافة للتوثيق المجتمعي.
- [ ] ⬜ إنشاء `FEEDBACK.md` وتدوين كل الملاحظات مع تاريخها ومصدرها.
- [ ] ⬜ تحويل الملاحظات إلى مهام مرتبة لـ v0.2 (قسم Icebox).
- [ ] ⬜ تحديث لوحة التقدم: السبرنتات 0–15 = 🟩.

**اختبارات نهاية السبرنت (بوابة القبول):**
- [ ] ⬜ الحزمة تظهر على crates.io وdocs.rs بالرابط الصحيحين.
- [ ] ⬜ مشروع جديد نظيف: `cargo new test-consumer && cargo add tantivy-arabic-analyzer tantivy` ثم مثال صغير يبني ويعمل بنجاح.
- [ ] ⬜ `FEEDBACK.md` يحتوي 5 ملاحظات خارجية على الأقل (أو توثيق محاولات الإعلان إن لم تأتِ).
- [ ] ⬜ قائمة v0.2 مرتبة ومكتوبة.

**عرض السبرنت:** روابط النشر + أول 5 ملاحظات.
**أسئلة التغذية الراجعة:** ما أعلى 3 أولويات للنسخة التالية؟

---

## 10) سجل التغذية الراجعة والاسترجاع

### قالب تغذية راجعة (يُنسخ في `FEEDBACK.md` لكل سبرنت)
```
## سبرنت S<N> — <التاريخ>
- ما الذي أُنجز فعلًا؟
- ما الذي أثار الإعجاب في العرض؟ (استمر)
- ما الذي لم يكن مقنعًا/مزعجًا؟ (توقف/تغيير)
- ما أول تغيير يجب أن نجرّبه في السبرنت القادم؟ (ابدأ)
- قرار: متابعة كما هو / تعديل الخطة / إعادة ترتيب السبرنتات
```

### سجل الاسترجاعات (Retro Log)
| السبرنت | استمر | توقف | ابدأ | تاريخ |
|---|---|---|---|---|
| S0 | التحقق الآلي أولًا (حزمة البيانات + البوابات المحلية) | تأجيل إنشاء المستودع والدفع إلى نهاية السبرنت | دفع أول commit مبكرًا إلى GitHub وربط CI الأخضر بالبوابة | 2026-12-22 |
| S1 | قاعدة `tokenizer-rules.tsv` والاختبارات الذهبية كمرجع | افتراض أن `SimpleTokenizer` يفتّت التشكيل دون التحقق العملي | التحقق التجريبي من سلوك التبعيات قبل بناء اختبارات على افتراضاتها | 2026-12-22 |
| S2 | اختبارات الحالة الذهبية + اختبار خاصية يطابق مرجعًا مستقلًا | افتراض طول «كِتَاب» = 10 بايت دون حساب الحركات | حساب أطوال UTF-8 من البيانات نفسها ومراجعة أرقام الخطة قبل تثبيتها في الاختبارات | 2026-12-22 |
| S3 | المرور عبر المرجع الحرفي `build_data.py::normalize` واختبار خاصية مستقل لكل خيارات التوحيد | افتراض أن clippy 1.88 يطابق 1.99 في `uninlined_format_args` فلم يُمرَّر الـ example بأسلوب 1.88 من أول مرة | كتابة نصوص التنسيق بأسلوب 1.88 (تضمين المتغيرات) وتذكّر أن CI يشمل MSRV عند كتابة الأمثلة | 2026-12-22 |
| S4 | اختبارات تطابق ملفات `data/` المولّدة حرفيًا (variants وmerged) + فصل تسوية البحث عن التطبيع | افتراض بقاء الافتراضي القديم (`ة→ه`، `ى→ي`) رغم تغيير المالك في S3 | إبقاء `ة` دون توحيد في البحث واستخدام `ى→ي` فقط لمطابقة القوائم المولّدة مع توثيق الأثر | 2026-12-22 |
| S4 (تحديث المالك) | سؤال المالك عن الكلمات الإضافية في المصادر ثم أمره «اضفها» | الاكتفاء بالـ137 وترك ISO اختيارية رغم طلبه ضمّها | تعديل مولّد `data/` والتحقق ثم إعادة التوليد (لا تحرير الملفات المولّدة يدويًا)؛ إبقاء خيار ISO مستقلًا عند تعطيل/استبدال الافتراضية | 2026-12-23 |
| S5 | النقل الحرفي من `light_stem` المرجعي في `build_data.py` واختبار الجدولين وكل حدود الطول + الحالة الذهبية (49+44) | كتابة توقعات اختبار من الذاكرة قبل التحقق من افتراضيات التطبيع (`أ ← ا`) وإغفال clippy على unit struct عند استدعاء `default()` | تشغيل fmt/clippy مبكرًا قبل إغلاق البوابة، وإبقاء `default()` نظيفًا بحقل خاص، وتوليد نصوص التنسيق بأسلوب 1.88 عند كتابة الأمثلة | 2026-12-23 |
| S6 | إبقاء Snowball خلف feature اختياري مع `default-features = false` وتفعيل `arabic` فقط، وفحص مخرجاته الفعلية قبل كتابة التوقعات | افتراض أن Snowball سيعطي نتائج الخفيف أو أن التطبيع المرجعي (`ة→ه`) يحسّن نتائجه؛ الفحص أظهر اعتماديات إضافية عند تفعيل الميزة وسلوكًا مختلفًا مع `ه/ة` (المكتبة ← مكتب افتراضيًا، مكتبه بعد `ة→ه`) | فحص الخوارزمية عمليًا أولًا، واختبار افتراضي الكرت ومرجع التطبيع معًا، وإبقاء الخيار opt-in مع توثيق الدقة/الاسترجاع وتفاعل التطبيع وجدول مقارنة 15 كلمة | 2026-12-23 |
| S7 | presets مطابقة لمرجع `build_data.py` مع اختبار البوابة الذهبية لكل الـ presets (44+12) واختبار إعادة استخدام المحلل 100 مرة | افتراض أن `TextOptions::set_tokenizer` متاح مباشرة في Tantivy 0.27 (الفعلي عبر `TextFieldIndexing::set_tokenizer`) وافتراض أن toggles الـ builder تساوي config الـ `minimal` حرفيًا (الحقول تبقى true والمرحلة معطّلة) | التحقق من API التبعية الفعلي قبل كتابة الاختبارات والـ doctests، واختبار السلوك عند تعطيل المراحل لا تساوي الحقول | 2026-12-23 |
| S7 (تحديث المالك) | جعل `ArabicAnalyzerConfig` الواجهة الأساسية عبر `ArabicAnalyzer::new(config)` وإبقاء الـ Builder اختياريًا | إبقاء `new()` بلا وسيط أو إجبار المسار السلسلي فقط | جعل الـ Config العام هو المدخل المباشر مع `Default` والـ presets، والـ Builder طبقة اختيارية للكتابة السلسلة | 2026-12-23 |
| S8 | التحقق من سلوك QueryParser مع الاستعلامات التي يحذفها المحلل بالكامل، وبناء فهرس مؤقت على القرص مع tempfile وإسقاط الفهرس قبل إغلاق TempDir (مهم على Windows)، وفصل فهرس بوابة القبول (10+1) عن فهرس التحقق الكامل (40) | افتراض أن كل استعلام كلمات وقف فقط يعيد EmptyQuery؛ الفعلي: كلمة واحدة ← EmptyQuery، عدة كلمات ← AllButQueryForbidden، وparse_query_lenient يحوّلها لمطابقة الكل؛ وافتراض أن TantivyDocument/QueryParser API قديمان | فحص سلوك QueryParser في المصدر والتجربة، وإرجاع 0 نتائج عند صفر رموز بعد التحليل مع توثيق السلوك واختباره، وتسجيل "arabic" قبل إنشاء QueryParser، وقراءة data عبر CARGO_MANIFEST_DIR، واختبار البوابات محليًا قبل الدفع | 2026-12-23 |
| S9 | مقارنة نتائج الـ proptest بسلوك المرجع المباشر (NFC مرة واحدة قبل التصفية) واختبار حالات golden الحرفية عبر المراحل الثلاث | افتراض أن إزالة التطويل مع إبقاء الحركات تحافظ على idempotence؛ الفعلي أن تطويلًا بين حركتين بترتيب غير قانوني يمنع إعادة ترتيب NFC الأولى ثم يظهر الترتيب في الثانية، ما استدعى استثناء تركيبة الخيارات وتوثيق الحد واختبارها | تشغيل proptest مبكرًا قبل كتابة الوثائق، وتحديد حدود NFC بدقة (همزات متعارضة + حركات بعد إزالة التطويل) وتوثيقها بدل تغيير السلوك المرجعي، وضبط `failure_persistence: None` وتعطيل الكتابة على `data/` | 2026-12-23 |
| S10 | توحيد التوثيق والأمثلة التنفيذية (rustdoc doctest + README + `examples/configuration.rs`) واختبار كل خيار معطّلًا منفردًا مقابل صفوف golden | افتراض أن Stemmer يبقي بادئة `و` مع `normalize=false` (الفعلي: `والكتابُ` ← `كتابُ` لأن `وال` من جدول السوابق)، والاعتماد على `cargo test --all-features` وحده دون `--workspace` فلا يشمل اختبارات CLI | فصل اختبارات مصفوفة التركيبات إلى اختبار لكل خلية، وتشغيل البوابات الحرفية للخطة مع `--workspace`، والتحقق من مخرجات المثال الفعلية قبل تثبيت جداول README | 2026-12-23 |
| S11 | محاكاة البروتوكول حرفيًا (حقل `content` واحد بصيغة `title + " " + body`، QueryParser وTopDocs(5) على فهرسين مؤقتين) وحرس العتبات داخل الاختبار مع طباعة جدول لكل استعلام | الاعتماد على الحد الأعلى التقديري في `manifest.json` بديلًا عن القياس الفعلي، أو إضافة `data/eval/report.md` دون إعادة `build_data.py` (لأن `validate_data.py` يرفض أي ملف تحت `data/` غير مُدرج في manifest) | كتابة سيناريو القياس أولًا وطباعة النتائج الفعلية بـ `--nocapture` قبل صياغة التقرير، وإعادة بناء الحزمة بعد إضافة التقرير ثم التحقق | 2026-12-23 |
| S12 | قياس Criterion على أحجام متعددة (1k–20k) ومدخلات مشكولة/غير مشكولة، ثم بناء نسختين تنفيذيتين وشغلهما بالتناوب لعزل ضجيج الجهاز؛ تحسين مسارات سريعة بلا تغيير سلوك (+19.2% غير مشكول، +31.2% مشكول، فهرس 4k −19.3% وقتًا) وتوليد SVG حتمي ببايثون القياسي فقط | قياس الفهارس الصغيرة ودفعة الاستعلامات القصيرة على حاسوب مشترك يتأثر بتكلفة commit/fsync وبالضجيج أكثر من التحسين؛ الجولات المتناوبة كشفت أن تشغيلًا فرديًا قد يبالغ في نسبة التحسن (33% مقابل 19% للوسيط)، وأن `cargo bench -- --save-baseline` يمرر الوسيط لهدف lib فيفشل | اعتماد الجولات المتبادلة ووسيط متوسطات Criterion مسبقًا لأي مقارنة قبل/بعد، فصل قياس القرص عن الذاكرة، توثيق الأرقام الخام وعدم ادّعاء فرق حيث يتجاوز الضجيج الإشارة، وتوليد الرسم من JSON مقاس فقط | 2026-12-23 |
| S12 (مراجعة) | مراجعة المالك كشفت الحاجة إلى قياس الذاكرة، عينة أكبر، فصل الاستعلام غير الحاسم، وأعمدة تشتت؛ أُنجزت جميعها وأُعيد التحقق: التحليل 5 جولات (1.19M/782k كلمة/ث، +31.8%/+38.8%، 5/5)، الفهرسة 4k 7 جولات (−16.1%، 7/7)، الذاكرة الحتمية (طلبات التحليل −83.3%)، وأعمدة مدى أدنى–أقصى | حصر القياس في الزمن فقط دون بصمة الذاكرة، وإبقاء دفعة استعلام صغيرة وحيدة، ورسم منحنيات بلا تشتت؛ كما أن تكبير عينة الاستعلام لم يزل الضجيج (المديات تتداخل) فلا يُدّعى فرق | إضافة عدّاد تخصيص حتمي وذروة RSS مساعدة، توسيع الجولات (5/7)، فصل استعلام رئيسي ثقيل (1,000/4,000) عن تشخيصي (100/40)، تمثيل المدى الأدنى–الأقصى بأعمدة حول الوسيط، وتسمية كل مقارنة متداخلة «غير حاسمة» | 2026-12-24 |
| S13 | اختبار مثال README حرفيًا عبر استخراجه إلى كرت مؤقت يعتمد على المسار، وفحص روابط/مراسي README وتوازن سياجه، ومراجعة قائمة الحزمة قبل الدفع | الاعتماد على قراءة README بالعين دون تشغيل المثال كما ينسخه المستخدم، وإغفال مراجعة المراسي والإملاء؛ الفحص كشف مرساة خاطئة `#comparison-with-lucenes-arabinnormalizer` | فحص آلي للروابط والمراسي وتشغيل المثال المنسوخ فعليًا، وإضافة أمثلة doctest لحقول الإعداد الثمانية + حقلي stopwords/stemmer ونوعي StemmerKind لتغطية كل عنصر pub، ومراجعة ملفات الحزمة قبل الوسم | 2026-12-24 |
| S14 | مراجعة المالك من S9 (fuzz ليلي فقط) + التحقق المحلي المطابق لمصفوفة CI على stable و1.88.0 قبل الدفع + `workflow_dispatch` يدوي للتحقق من fuzz | CI السابق كان يختبر البناء الافتراضي فقط دون all-features/no-default/doc/fuzz؛ ومحاولة `cargo +nightly` محليًا تعثّرت لأن toolchain الـ nightly المحلي ناقص، فتعذّر تشغيل fuzz محليًا | إبقاء fuzz في workflow ليلي مجدول + تشغيل يدوي (120 ثانية لكل هدف) خارج CI لكل push، توثيق تقرير التغطية بأرقام llvm-cov، وتشغيل fuzz التحقق عبر workflow_dispatch قبل إغلاق السبرنت | 2026-12-24 |
| S15 | — | — | — | — |

### سجل تغذية المالك
| السبرنت | التاريخ | الملاحظة | الحالة |
|---|---|---|---|
| S2 | 2026-12-22 | «نعم موضع offsets الأصلية مفهوم ومناسب» + جرّب `cargo run --example normalize_demo`، ثم وافق على المتابعة («اكمل»). | مغلق — بدأ S3 |
| S3 | 2026-12-22 | «نعم اترك الهمزه و ي ئ من دون توحيد وهو الاصح» (الهمزة المفردة `ء` والهمزات المحمولة `ؤ/ئ` دون توحيد)، ثم «لا غير مقبول لانه يفسد المعنى» بشأن توحيد `ة ← ه` و`ى ← ي`: عُدِّل الافتراضي ليبقي `ة` و`ى` مع إبقاء الخيارين opt-in. | مغلق — عُدِّل الافتراضي وفق الملاحظة |
| S4 | 2026-12-22 / 2026-12-23 | سأل المالك عن الكلمات الإضافية في مصادرنا، ثم أمر «اضفها»: أُضيفت كلمات ISO المطبَّعة غير المكررة (305) إلى القائمة الافتراضية (137 ← 442) وأُعيد توليد `data/` وتحديث الكود والاختبارات والوثائق (CI أخضر: التشغيل 51170358078). ثم ردّ المالك على سؤالَي التغذية الراجعة: «حجم القائمة مناسب في الوقت الحالي ابداء بالسبرنت s5» — أي أن حجم القائمة (442) مناسب حاليًا ولا إضافات/إزالات الآن، وبدأ S5. | مغلق — أُغلقت أسئلة S4 وبُدئ S5 بتاريخ 2026-12-23 |
| S5 | 2026-12-23 | «نعم انا مع خيار تكون خياراً اختيارياً للمطور المستخدم بالنسبة للسؤال الاول نعم النتاجئ مقبولة لغوياً» — النتائج اللغوية مقبولة، وSnowball يبقى خيارًا اختياريًا (feature) للمطور/المستخدم وليس الافتراضي. | مغلق — بُدئ S6 بتاريخ 2026-12-23 |
| S6 | 2026-12-23 | «يفضل ان تكون خيار اختياري وايضاً تكون اعتماديه اضافية» — Snowball يبقى خيارًا اختياريًا (خلف feature `snowball`) مع اعتمادية إضافية تُسحب فقط عند تفعيل الميزة؛ البناء الافتراضي بلا أي اعتمادية جديدة. | مغلق — بُدئ S7 بتاريخ 2026-12-23 |
| S7 | 2026-12-23 | «لا تفرض Builder على المستخدم — لأن الـ config عام أصلاً... الواجهة الأساسية: ArabicAnalyzerConfig (عام، Default، يمرر مباشرة إلى ArabicAnalyzer::new). الواجهة الاختيارية: ArabicAnalyzerBuilder للكتابة السلسلة والتحقق أثناء البناء...» ثم «ابداء والاسماء مناسبة» — presets مقبولة، والـ Config واجهة أساسية والـ Builder اختياري. عُدِّل `ArabicAnalyzer::new(config)` ليقبل الـ Config مباشرةً مع إبقاء `Default` والـ presets والـ Builder. | مغلق — بُدئ S8 بتاريخ 2026-12-23 |
| S8 | 2026-12-23 | «اسئلة التغذية الراجعه جيدة مبدئياً لم يكن هناك شيء في بالي بصراحه ابداء با s9» — أسئلة التغذية الراجعة لـ S8 مقبولة مبدئيًا ولا ملاحظات إضافية على النتائج؛ أمر المالك ببدء S9. | مغلق — بُدئ S9 بتاريخ 2026-12-23 |
| S9 | 2026-12-23 | «ليلي فقط» — ردًا على سؤال «هل نضيف fuzz دائم في CI أم ليلي فقط؟»: قرار المالك أن fuzz (cargo-fuzz) يُشغَّل **ليليًا فقط** ولا يُضاف إلى CI لكل دفعة. | مغلق — بُدئ S10 بتاريخ 2026-12-23؛ يُنفَّذ workflow fuzz الليلي ضمن S14 (CI الصارم) |
| S10 | 2026-12-23 | «لا» — ردًا على سؤال «ما الإعداد الافتراضي الأنسب لجمهور عام؟ هل تحتاج preset آخر؟»: لا حاجة إلى preset إضافي؛ الإعداد الافتراضي الحالي (`arabic_search`) مناسب. | مغلق — بُدئ S11 بتاريخ 2026-12-23 |
| S11 | 2026-12-23 | «جيده للوقت الحالي انتقل الى 12 ولا تنسى بعد قياس الاداء قم بعملارسم البياني الابيض والخطء المنحني الذي يعمله اغلب مطوري البرمجيات في صفحات الجيت هوب» — الأرقام مقبولة حاليًا، والانتقال إلى S12 مع طلب رسم بياني أبيض بخط منحنٍ (SVG) يُعرض في صفحة GitHub/README بعد قياس الأداء. | مغلق — بُدئ S12 بتاريخ 2026-12-23 |
| S12 | 2026-12-23 | — | بانتظار ملاحظات المالك (سؤالان: هل تريد هدف أداء أكثر صرامة؟ هل تهمّك البصمة الذاكرية (memory footprint)؟) |
| S12 | 2026-12-23 / 2026-12-24 | «اكتمال القياس ⚠️ ينقص قياس الذاكرة (memory footprint) / عرض النتائج غير الحاسمة ⚠️ يُفضّل فصلها أو تكبير العينة / الرسم البياني ⚠️ يُفضّل إضافة تشتت (error bars) / هل تتفق معي اولا» — وافق المساعد على خطة المراجعة، ثم قال المالك: «نعم ابداء التنفيذ». نُفِّذت مراجعة S12 كاملة: `memory_bench` + 5/7 جولات متبادلة + فصل استعلام رئيسي (1,000 على 4,000) عن تشخيصي (100 على 40) + أعمدة مدى أدنى–أقصى على الرسم الأبيض + تحديث JSON (v2) و`benches/README.md` و`README.md` و`CHANGELOG.md`، وإعادة البوابات. | مغلق — عُرضت نتائج المراجعة؛ S13 بانتظار موافقة المالك |
| S13 | 2026-12-24 | «نعم / نعم / ابداء السبرنت s14» — ردًا على سؤالَي التغذية الراجعة: الرسالة واضحة لغير الخبير، ولا سؤال إضافي معلّق من مستخدم جديد؛ وأمر المالك ببدء S14. | مغلق — بُدئ S14 بتاريخ 2026-12-24 |
| S14 | 2026-12-24 | — | مكتمل 🟩 محليًا وعلى CI (التشغيل 51472658407) ومع fuzz مُتحقَّق منه (51472727538)؛ بانتظار رد المالك على سؤال: هل ننشر فعليًا الآن على crates.io أم ننتظر مراجعة خارجية أولًا؟ |

---

## 11) المخاطر وإجراءات التعامل

| المخاطرة | الاحتمال | الأثر | التخفيف |
|---|---|---|---|
| الإفراط في التجذيع (قصّ جذور صحيحة) | متوسط | جودة البحث | حواجز طول + جدول Lucene الذهبي (`data/golden/stemming.tsv`) + مراجعة عربية من المستخدم |
| اختلاف خوارزمية Lucene عن تبسيطنا | متوسط | مصداقية | توثيق كل اختلاف مقصود + جدول مقارنة في S3/S5/S10 (بياناته جاهزة في `data/golden/`) |
| فساد حزمة البيانات أو غموض الترخيص | منخفض | نتائج اختبار خاطئة/مخاطر قانونية | بصمات SHA-256 في `manifest.json` + `validate_data.py` + نصوص `LICENSES/` + استبعاد بيانات Snowball ذات GPLv3+ |
| تغيّر واجهة Tantivy في إصدار جديد | منخفض | إعادة عمل بسيطة | الاعتماد على `tantivy-tokenizer-api` وتثبيت الإصدارات في CI |
| ترخيص Lucene والأمثلة | منخفض | التزام قانوني | الإشارة الصريحة إلى Apache-2.0 وأصل الأمثلة في التعليقات والـ README |
| تضخيم الاعتماديات عبر `snowball` | منخفض | حجم/بناء | feature اختياري + توثيق |
| ضعف التغذية الراجعة المجتمعية | متوسط | تراجع الأولوية | إعلان في أكثر من مكان + بدء النقاش داخل مجتمع Tantivy |
| تفكك Scope v0.1.0 | متوسط | انزلاق | Icebox + قاعدة «لا توسعة للسبرنت الجاري» |
| اسم الكرت محجوز عند النشر | منخفض | تغيير اسم | تم فحص crates.io (غير موجود) + بديل `tantivy-arabic` متاح |

---

## 12) أفكار مؤجلة (Icebox — v0.2 وما بعدها)

- [ ] ⬜ تجذيع جذري (root-based) أو محلل صرفي عربي.
- [ ] ⬜ كلمات وقف قابلة للتوسيع من ملفات معيارية.
- [ ] ⬜ محلل عربي للمقارنة والمرادفات وتوسيع الاستعلام.
- [ ] ⬜ دعم اللهجات العربية (المصرية/الخليجية/الشامية).
- [ ] ⬜ نواة Rust مع روابط Python (PyO3/maturin) لمستخدمي بايثون.
- [ ] ⬜ عرض ويب تجريبي بـ WASM.
- [ ] ⬜ تكامل مع `charabia` أو `tantivy-stemmers` upstream.
- [ ] ⬜ دعم إضافي للأرقام العربية-الهندية ومكافئات التطبيع عند استخراج النصوص من PDF.
- [ ] ⬜ خيار في المقطّع لفصل الحركات أو إسقاطها على مستوى التقطيع (أُثير بعد اكتشاف S1 أن `SimpleTokenizer` يبقيها داخل الرمز؛ يحدده المالك بعد سؤال تغذية S1).
- [ ] ⬜ مقارنة أداء مباشرة مع Lucene.
- [ ] ⬜ جعل مطابقة الفروق مع deepdiff / سيناريوهات أخرى (فرصة أخرى).

---

## 13) الملاحق

### أ) جدول التطبيع المرجعي (مُثبَّت ومتحقَّق منه في S2/S3)

| المدخل | بعد التطبيع | ملاحظة |
|---|---|---|
| أَحْمَد | احمد | توحيد الهمزة + حذف التشكيل |
| إِبْرَاهِيم | ابراهيم | توحيد الهمزة |
| آدَم | ادم | توحيد الألف الممدودة |
| ٱلْكِتَاب | الكتاب | توحيد الألف الوصلية U+0671 (امتداد فوق Lucene) |
| مَكْتَبَة | مكتبه | ة ← ه |
| مُصْطَفَى | مصطفي | ى ← ي |
| هَٰذَا | هذا | حذف الألف الخنجرية U+0670 (امتداد فوق Lucene) |
| كِتَاب | كتاب | حذف الحركات |
| كـــتاب | كتاب | حذف التطويل |
| الْأَسْئِلَة | الاسئله | يجمع الكل (ؤ/ئ لا تُغيّر) |
| سُؤَال | سؤال | الهمزة المفردة تبقى |
| ٠١٢٣٤٥٦٧٨٩ | 0123456789 | توحيد الأرقام العربية-الهندية (U+0660–U+0669) |
| ۰۱۲۳۴۵۶۷۸۹ | 0123456789 | الأرقام العربية-الهندية الممتدة (U+06F0–U+06F9) |
| Hello / RUST | hello / rust | تصغير الحروف اللاتينية (خيار `lowercase_latin`) |
| `ا` + U+0654 + `حمد` (مفكك) | احمد | NFC يعيد تركيب «أ» ثم يُوحَّد ألفًا |

> المرجع الكامل: `data/lexicon/normalization-map.tsv` (65 صفًا) و`data/golden/normalization.tsv` (43 حالة).

### ب) أمثلة ذهبية للتجذيع الخفيف (مثبَّتة ومتحقَّق منها في S5)

| الكلمة | بعد التطبيع | الجذع المتوقع |
|---|---|---|
| الكتاب | الكتاب | كتاب |
| والكتاب | والكتاب | كتاب |
| بالكتاب | بالكتاب | كتاب |
| وبالكتاب | وبالكتاب | بالكتاب (تمريرة واحدة فقط؛ ثم «كتاب» في تمريرة ثانية) |
| المكتبة | المكتبه | مكتب |
| المكتبات | المكتبات | مكتب |
| كَتَبَ | كتب | كتب |
| مَكْتُوب | مكتوب | مكتوب |
| المدرسون | المدرسون | مدرس |
| المعلمات | المعلمات | معلم |
| مصطفى | مصطفي | **مصطف** |
| الموسيقى | الموسيقي | موسيق |
| اللغة | اللغه | لغ |

> **تصحيح مهم:** `مصطفى` بعد التطبيع تصبح `مصطفي`، وبعد التجذيع الخفيف (لاحقة `ي`) تصبح **`مصطف`** وليست `مصطفي`. الخوارزمية في Lucene تمرّ على البادئة مرة واحدة ثم اللواحق مرة واحدة، ولذلك **ليست idempotent دائمًا**. المرجع الكامل: `data/golden/stemming.tsv` (49 حالة: 21 Lucene + 28 مشروعًا).

### ج) قائمة كلمات الوقف النهائية (جاهزة في `data/`)

القائمة الافتراضية النهائية هي `data/stopwords/default-ar.txt`: **442 كلمة** مطبّعة وفريدة، هي اتحاد بلا تكرار لـ **88** كلمة من قائمة Lucene بعد تطبيعها (الأصل 119 خامًا بترخيص BSD، قائمة Jacques Savoy) + **49** إضافة أصلية من `data/sources/curated-stopwords-additions.txt` + **432** كلمة من قائمة `stopwords-iso` بعد تطبيعها وترشيحها (الأصل 480 خامًا، ترخيص MIT). التداخل: 79 كلمة بين Lucene وISO و48 بين الإضافات وISO، فلا يوجد تقاطع بين Lucene والإضافات، ويضيف ISO **305** كلمات جديدة فقط؛ أُضيفت هذه الـ305 إلى الافتراضية بقرار المالك في 2026-12-23 (كانت 137 قبلها). أمثلة من الإضافات: `انا`، `نحن`، `هم`، `هؤلاء`، `هل`، `كيف`، `متى`، `اين`، `لماذا`، `بل`، `ليس`، `سوف`، `حول`، `دون`، `حسب`، `مثل`، `نفس`.

- `iso-ar-normalized.txt` (432 من 480 خامًا، ترخيص MIT) يبقى ملفًا مستقلًا، وكلماته كلها ضمن القائمة الافتراضية الآن؛ القائمة الخام تحتوي علامات ترقيم (مثل «،») ومدخلًا فارغًا وأفعالًا وأسماءً، ولذلك يُرشَّح منها في البنّاء ما بعد التطبيع يكون غير فارغ ويتكوّن من حروف/أرقام فقط. تبقى `ISO_AR_STOPWORDS` و`with_iso_stopwords` متاحتين لاستخدام ISO وحدها مع تعطيل/استبدال الافتراضية.
- قائمة `lucene_compatible` تستخدم `data/stopwords/lucene-ar-normalized.txt` (88).
- خريطة كل الصيغ الخام ← المطبَّعة في `data/stopwords/variants.tsv` (648 صفًا)، والاتحاد بالأعلام في `data/stopwords/merged-normalized.tsv` (442 صفًا).
- للاستعلام السريع: جدول `default_stopwords` في `data/arabic-data.sqlite`.

### د) أوامر شائعة

```bash
# التحقق من حزمة البيانات (قبل S0 وبعد أي تعديل عليها)
python -X utf8 data/tools/build_data.py
python -X utf8 data/tools/validate_data.py

# تشغيل الاختبارات
cargo test

# كل الخصائص
cargo test --all-features

# الجودة
cargo fmt --check
cargo clippy --all-targets -- -D warnings

# التوثيق
RUSTDOCFLAGS="-D warnings" cargo doc --no-deps
cargo test --doc

# الأمثلة
cargo run --example basic
cargo run --example search

# البنشمارك
cargo bench
python -X utf8 benches/render_chart.py

# فحص الحزمة
cargo package --list
cargo publish --dry-run
```

### هـ) أوامر Git المعتادة لكل سبرنت

```bash
git switch -c sprint/S<N>-short-name
# ... تنفيذ المهام والاختبارات ...
git add -A
git commit -m "S<N>: <وصف قصير>"
git tag sprint-<N>
git switch main
git merge --no-ff sprint/S<N>-short-name
```

---

## 14) كيف يبدأ المنفّذ (Agent) في كل جلسة؟

0. راجع `data/README.md` وشغّل `python -X utf8 data/tools/validate_data.py`؛ يجب أن يطبع `DATA PACKAGE VALID`. لا تبحث يدويًا عن قوائم وقف أو اختبارات، فالحزمة الجاهزة في `data/` هي المرجع.
1. افتح `agent.md` واقرأ أول سبرنت حالته ⬜ أو 🟨.
2. إن كان ⬜: غيّر حالته إلى 🟨 وسجّل تاريخ البدء.
3. نفّذ المهام بالترتيب، وحوّل كل مهمة إلى 🟨 عند بدئها و🟩 عند إتمامها **بعد** نجاح اختبارها.
4. شغّل اختبارات نهاية السبرنت كاملةً؛ لا تعلّم السبرنت 🟩 إلا بمرور البوابة.
5. حدّث لوحة التقدم (القسم 8)، واذكر المخرَج، واطرح أسئلة التغذية الراجعة على المالك.
6. أنشئ commit ووسم `sprint-<N>`، وسجّل الاسترجاع في القسم 10.
7. لا تبدأ السبرنت التالي قبل رد المالك على أسئلة التغذية الراجعة (أو موافقته على المتابعة).

**ابدأ من: S15 — الإطلاق والتغذية الراجعة المجتمعية.** (S14 مكتمل 🟩 بتاريخ 2026-12-24: CI صارم أخضر على stable و1.88.0 — التشغيل [51472658407](https://github.com/Ahmedalduais/tantivy-arabic-analyzer/actions/runs/51472658407)؛ fuzz ليلي مُتحقَّق منه يدويًا — التشغيل [51472727538](https://github.com/Ahmedalduais/tantivy-arabic-analyzer/actions/runs/51472727538)؛ الفرع `sprint/S14-strict-ci-release` عند `97d4c5a` موسوم `sprint-14` ومُدمج في `main` بالـ commit `e7b79e4`؛ commit إغلاق S14 على `main` موسوم `v0.1.0`؛ `cargo publish --dry-run` ناجح؛ وفق القاعدة 7 لا يبدأ S15 قبل رد المالك على سؤال النشر: هل ننشر فعليًا الآن على crates.io أم ننتظر مراجعة خارجية أولًا؟)
