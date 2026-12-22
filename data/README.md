# حزمة بيانات المشروع — `tantivy-arabic-analyzer-data` v1.0.0

> **الغرض:** أن تكون كل الكلمات والقوائم والأمثلة والمدونة والاستعلامات التي يحتاجها المشروع جاهزةً ومُتحقَّقًا منها محليًا، فلا نضيّع وقت السبرنتات في البحث عن قوائم أو توليد اختبارات يدويًا.
>
> **تاريخ السحب:** 2026-12-21 · **المولِّد:** `data/tools/build_data.py` · **آخر تحقق:** ناجح بالكامل (`ALL VALIDATIONS PASSED`).

## البدء السريع

```bash
# من جذر المشروع: إعادة توليد كل الملفات المشتقة + SQLite + manifest والتحقق
python -X utf8 data/tools/build_data.py

# تحقق مستقل من الحزمة كما هي على القرص (لا يعدّل أي ملف)
python -X utf8 data/tools/validate_data.py

# استعلام سريع من SQLite
python -c "import sqlite3; c=sqlite3.connect('data/arabic-data.sqlite'); print(c.execute('SELECT word FROM default_stopwords LIMIT 10').fetchall())"
```

- **لا يحتاج البنّاء إلى إنترنت**؛ يقرأ المصادر الخام المحفوظة في `data/sources/`، ويكتب `ALL VALIDATIONS PASSED` عند النجاح.
- **المصدر القانوني** هو ملفات TSV/النصية + `data/sources/`؛ ملف SQLite مرآة استعلامية فقط.
- **`validate_data.py`** يتحقق من بصمات `manifest.json`، وSQLite، والقيم الذهبية، والوقف، والتقييم، ويطبع `DATA PACKAGE VALID`. شغّله بعد أي نقل/نسخ للحزمة، وبعد آخر إعادة بناء (لأنه يتحقق من بصمة البنّاء نفسه أيضًا).

## ماذا تحتوي الحزمة؟

| المسار | المحتوى | العدد |
|---|---|---|
| `stopwords/default-ar.txt` | **قائمة الوقف الافتراضية** (`arabic_search`)، مُطبَّعة وجاهزة للاستخدام | **442** كلمة |
| `stopwords/lucene-ar-normalized.txt` | قائمة Lucene بعد تطبيعها (تُستخدم في `lucene_compatible`) | 88 كلمة |
| `stopwords/lucene-ar-raw.txt` | قائمة Lucene الأصلية كما هي (بترويسة BSD) | 119 مدخلًا |
| `stopwords/iso-ar-raw.txt` / `iso-ar-normalized.txt` | قائمة stopwords-iso الواسعة (مرجع مستقل؛ كلماتها المطبَّعة مدمجة ضمن الافتراضية) | 480 / 432 |
| `sources/curated-stopwords-additions.txt` | إضافاتنا الأصلية (كلمات وظيفية آمنة) | 49 كلمة |
| `stopwords/variants.tsv` | كل الصيغ الخام ← المُطبَّعة مع المصدر وهل في الافتراضية | 648 صفًا |
| `stopwords/merged-normalized.tsv` | اتحاد المُطبَّع من المصادر الثلاثة + أعلام العضوية | 442 كلمة |
| `lexicon/normalization-map.tsv` | خريطة التطبيع حرفًا/نقطة ترميز: U+0622، U+0623، …، التشكيل، التطويل، الأرقام، اللاتينية، والمحفوظ (ؤ/ئ/ء) | 65 صفًا |
| `lexicon/tokenizer-rules.tsv` | قواعد المقطّع: ما يُعدّ داخل الرمز وما يقطع | 11 قاعدة |
| `golden/normalization.tsv` | اختبارات التطبيع: 14 من Lucene + 29 مشروعًا (بالخيارات الافتراضية والمعطّلة) | 43 |
| `golden/stemming.tsv` | اختبارات التجذيع الخفيف (تطبيع ← تجذيع): 21 من Lucene + 28 مشروعًا | 49 |
| `golden/tokenizer.tsv` | حالات التقطيع مع الرموز المتوقعة (تشكيل، ZWJ/ZWNJ، إيموجي، أسطر…) | 30 |
| `golden/analyzer.tsv` | نهاية-إلى-نهاية للـ presets: 12 من Lucene + 32 مشروعًا | 44 |
| `golden/edge_cases.tsv` | حالات حدّية موزّعة على tokenizer / normalize / analyzer | 36 |
| `eval/corpus.tsv` | مدونة تقييم عربية أصلية في 12 مجالًا | 40 مستندًا |
| `eval/queries.tsv` | 23 استعلامًا إيجابيًا (همزات، ة، ى، تشكيل، سوابق، أرقام، جموع…) + استعلام وقف فقط + استعلام سلبي | 25 |
| `eval/qrels.tsv` | أزواج (استعلام، مستند ذو صلة) للاستعلامات الإيجابية فقط | 25 زوجًا |
| `eval/README.md` | بروتوكول التقييم، شرح الأنواع، وطريقة حساب Recall@5 | — |
| `sources/` | لقطات المصادر الخام + `README.md` يوثّق الروابط والتراخيص | — |
| `LICENSES/` | نصوص Apache-2.0 وMIT وBSD-3-Clause | — |
| `arabic-data.sqlite` | كل ما سبق في قاعدة SQLite للاستعلام السريع (القيم الفعلية غير مشفّرة) | 14 جدولًا |
| `manifest.json` | بصمات SHA-256 لكل ملفات الحزمة (عدا نفسه)، الأعداد، ونتائج التحقق | — |
| `tools/build_data.py` | المولّد المرجعي (بايثون، مكتبة قياسية فقط) + التحقق المرجعي | — |
| `tools/validate_data.py` | تحقق مستقل بعد البناء/النقل (لا يعدّل شيئًا) | — |

## خريطة الاستخدام حسب السبرنتات

| السبرنت | الملفات التي تغنيك عن البحث |
|---|---|
| S1 (المقطّع) | `lexicon/tokenizer-rules.tsv` · `golden/tokenizer.tsv` · `golden/edge_cases.tsv` (stage=tokenizer) |
| S2–S3 (التطبيع) | `lexicon/normalization-map.tsv` · `golden/normalization.tsv` · `golden/edge_cases.tsv` (stage=normalize, analyzer) |
| S4 (كلمات الوقف) | `stopwords/default-ar.txt` (الافتراضية 442) · `stopwords/lucene-ar-normalized.txt` · `variants.tsv` للتخصيص |
| S5 (التجذيع الخفيف) | `golden/stemming.tsv` · `golden/analyzer.tsv` · مرجع Lucene في `sources/lucene-test-vectors.json` |
| S6 (Snowball اختياري) | لا بيانات اختبار من Snowball في الحزمة (GPLv3+)؛ استخدم أمثلة أصلية ووثائق Snowball (BSD) — انظر `sources/README.md` |
| S7–S8 (المحلل والتكامل) | `golden/analyzer.tsv` (الـ presets الثلاثة) · `golden/edge_cases.tsv` (stage=analyzer) |
| S9 (الصلابة) | `golden/edge_cases.tsv` + حالات proptest المذكورة في الخطة |
| S10 (التكوين) | `golden/normalization.tsv` (صفوف تعطيل الخيارات) + جدول الخيارات أدناه |
| S11 (التقييم) | `eval/corpus.tsv` · `eval/queries.tsv` · `eval/qrels.tsv` · `eval/README.md` |

## اصطلاحات الملفات (مهمة عند قراءتها برمجيًا)

### 1) القيم الفارغة والهروب في TSV
- `‎<empty>` تعني: **سلسلة فارغة** في أعمدة `input`/`expected`، أو **صفر رموز** في أعمدة `expected_tokens`.
- `input` مشفّر: `\n` سطر جديد، `\t` تبويب، `\r` رجوع، `\\` شرطة مائلة عكسية، و`\uXXXX` لأي محرف تحكم/تنسيق (مثل ZWNJ = `\u200c`، ZWJ = `\u200d`). **فكّ التشفير قبل الاختبار.**
- الرموز المتوقعة تُفصل بالرمز `|` (مثل `كتاب|مكتب`). الرموز نفسها لا تحتوي `|` أبدًا لأن المقطّع يقطع عنده. المحارف المركبة (التشكيل) تبقى ظاهرة حرفيًا في الملف.
- **SQLite لا يشفّر:** أعمدة `input`/`expected` في جداول `*_cases` تحمل النص المشفّر كما في TSV (لأنها مرآة حرفية)، وأما `stopwords.raw/normalized` و`default_stopwords` و`corpus` و`queries` فتحمل القيم الفعلية؛ مثال: `stopwords.normalized = ''` حيث يقابلها `<empty>` في `variants.tsv`.
- **`golden/analyzer.tsv` و`golden/tokenizer.tsv` و`golden/edge_cases.tsv`:** عمود `input` مشفّر، وأعمدة `expected*` نصية كما تُعرض (الرموز مفصولة بـ `|`).

### 2) عمود `options`
- `default` = كل الخيارات الافتراضية.
- `default;strip_diacritics=false;normalize_alef=false` = ابدأ من الافتراضي ثم عدّل المفاتيح المذكورة فقط.

### 3) الخيارات الافتراضية للمحلل

| الخيار | الافتراضي | الأثر | مصدر القرار |
|---|---|---|---|
| `strip_diacritics` | `true` | حذف U+064B–U+0652 وU+0670 | Lucene + امتداد U+0670 |
| `strip_tatweel` | `true` | حذف U+0640 | Lucene |
| `normalize_alef` | `true` | آ/أ/إ/ٱ ← ا | Lucene + امتداد U+0671 |
| `normalize_ta_marbuta` | `true` | ة ← ه | Lucene |
| `normalize_alef_maksura` | `true` | ى ← ي | Lucene |
| `lowercase_latin` | `true` | A–Z ← a–z | مكافئ لـ LowerCaseFilter في Lucene |
| `normalize_digits` | `true` | ٠–٩ و۰–۹ ← 0–9 | مكافئ لـ DecimalDigitFilter في Lucene |
| — (ثابت) | — | NFC لكل رمز قبل التصفية | يسمح بإعادة تركيب الهمزات المفككة |
| — (ثابت) | — | ؤ/ئ/ء **لا** تُوحَّد | مطابقة Lucene |

### 4) الـ presets

| الـ preset | التطبيع | الوقف | التجذيع | ملاحظات |
|---|---|---|---|---|
| `arabic_search` (الافتراضي) | كل الخيارات مفعّلة | `default-ar.txt` (442) | خفيف | البحث العربي العام |
| `lucene_compatible` | كل الخيارات مفعّلة | `lucene-ar-normalized.txt` (88) | خفيف | يقارب `ArabicAnalyzer` في Lucene مع تحسين الترتيب (تطبيع ← وقف ← تجذيع) |
| `minimal` | معطّل كليًا (لا NFC) | لا يوجد | لا يوجد | تقطيع فقط (`ArabicTokenizer`) |

## ما الذي تحقق منه البنّاء آليًا؟

- ✅ **14/14** زوج تطبيع من Lucene يطابق المرجع الحرفي `ArabicNormalizer` **ويطابق** دالتنا؛ والتطبيع **idempotent** على كل حالات `golden/normalization.tsv` (43 حالة) رغم الخيارات المعطّلة.
- ✅ **21/21** زوج تجذيع من Lucene يطابق نقل `ArabicStemmer` بعد التطبيع.
- ✅ **12/12** مثال محلل من Lucene يطابق preset `lucene_compatible`.
- ✅ **23/23** استعلامًا إيجابيًا يطابق بالضبط مجموعة المستندات المتوقعة في `qrels` (لا مستندات زائدة ولا ناقصة).
- ✅ الاستعلام `q24` (كلمات وقف فقط) يُحلَّل إلى صفر رموز ولا يطابق شيئًا، و`q25` (الزرافة) لا يطابق شيئًا.
- ✅ الحد الأعلى لـ Recall@5 لمحلل Tantivy الافتراضي التقديري (SimpleTokenizer + lowercase فقط) = **0.000** (لا يطابق أي استعلام مستندًا ذا صلة؛ أي أن كل الاستعلامات تعتمد على ميزة من محللنا).
> **مكوّن القائمة الافتراضية (442):** اتحاد بلا تكرار لـ 88 كلمة من Lucene المطبَّعة + 49 إضافة أصلية + 432 كلمة من ISO المطبَّعة؛ يتقاطع Lucene/ISO في 79 والإضافات/ISO في 48، فيُضيف ISO 305 كلمات جديدة. أُضيفت هذه الـ305 بقرار المالك في 2026-12-23 (كانت الافتراضية 137 قبلها).

- ✅ لا تكرار ولا كلمات غير مُطبَّعة في القائمة الافتراضية، وأعداد المصادر مطابقة (119، 480، 49)، و`default-ar.txt` يساوي اتحاد Lucene + الإضافات + ISO المطبَّعة.
- ✅ **التجذيع الخفيف ليس idempotent دائمًا** (مثل `وبالكتاب ← بالكتاب ← كتاب`)، وهذا موثّق ومُختبَر ولا يُدّعى خلافه؛ التطبيع وحده هو الـ idempotent.
- ✅ عدد جداول SQLite = 14، وعدد صفوف كل جدول يطابق المصدر في TSV، وبصمات `manifest.json` تطابق الملفات.

## الترخيص

| البيانات | الترخيص | التفاصيل |
|---|---|---|
| `sources/lucene-stopwords.txt` + نسخته الخام | BSD (Jacques Savoy) | الترويسة الأصلية محفوظة؛ انظر `LICENSES/BSD-3-Clause.txt` |
| اختبارات Lucene المستخرجة | Apache-2.0 | `sources/lucene-test-vectors.json` و`LICENSES/Apache-2.0.txt` |
| قائمة stopwords-iso | MIT — © 2020 Gene Diaz | `LICENSES/MIT-stopwords-iso.txt` |
| الإضافات والمدونة والاستعلامات والحالات الأصلية | MIT OR Apache-2.0 | مثل بقية المشروع |

**مستبعد قصدًا:** بيانات اختبار Snowball العربية (GPLv3+)؛ انظر `sources/README.md`.

## الصيانة

1. لتعديل كلمات الوقف الافتراضية: عدّل `sources/curated-stopwords-additions.txt` (أو منطق الدمج في البنّاء — الافتراضية حاليًا اتحاد Lucene + الإضافات + ISO المطبَّعة) ثم أعد التشغيل.
2. لإضافة اختبار ذهبي: أضف الحالة في القوائم الأصلية داخل `data/tools/build_data.py` (`PROJECT_NORM_CASES`، `PROJECT_STEM_CASES`، `PROJECT_ANALYZER_CASES`، `TOKENIZER_CASES`، `EDGE_CASES`) ثم أعد التشغيل.
3. لتعديل المدونة/الاستعلامات: حرّرهما مباشرة في `eval/` ثم أعد التشغيل؛ سيفشل البنّاء إن انكسرت مطابقة `qrels` (وهذا مقصود).
4. **لا تعدّل** الملفات المولّدة يدويًا (`golden/*.tsv`، `stopwords/*normalized*`، `stopwords/variants.tsv`، `stopwords/merged-normalized.tsv`، `eval/qrels.tsv`، `arabic-data.sqlite`، `manifest.json`)؛ التعديل في المصدر ثم إعادة التوليد.
5. بعد أي تعديل على وثائق/سكربتات `data/` (فالملفّات كلها موقّعة في `manifest.json`): أعد `build_data.py` ثم `validate_data.py`. ترتيب التشغيل الصحيح دائمًا: **build ثم validate**.
