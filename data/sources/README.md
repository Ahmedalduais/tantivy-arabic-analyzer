# مصادر البيانات (Provenance)

تاريخ السحب: **2026-12-21**. كل الملفات في هذا المجلد إمّا منسوخة حرفيًا من المصدر أو مستخرجة منه آليًا، ما عدا الملفات المعلَّمة «أصلية».

| الملف | المصدر | الترخيص | ما فيه |
|---|---|---|---|
| `lucene-stopwords.txt` | [Apache Lucene — `ar/stopwords.txt`](https://github.com/apache/lucene/blob/main/lucene/analysis/common/src/resources/org/apache/lucene/analysis/ar/stopwords.txt) | BSD (Jacques Savoy؛ الترويسة الأصلية محفوظة في الملف) | 119 مدخلًا خامًا (غير مُطبَّع) |
| `stopwords-iso-ar.json` | [stopwords-iso — `stopwords-iso.json`](https://github.com/stopwords-iso/stopwords-iso/blob/master/stopwords-iso.json) (مفتاح `ar`) | MIT — © 2020 Gene Diaz | 480 مدخلًا (منها 112 مشكولًا) |
| `lucene-test-vectors.json` | [Apache Lucene — اختبارات `analysis/ar`](https://github.com/apache/lucene/tree/main/lucene/analysis/common/src/test/org/apache/lucene/analysis/ar) | Apache-2.0 | 14 زوج تطبيع + 21 زوج تجذيع + 12 مثال محلل (مستخرجة بـ regex من `TestArabic*.java`) |
| `curated-stopwords-additions.txt` | أصلية لهذا المشروع | MIT OR Apache-2.0 | 49 كلمة وظيفية آمنة تُدمج مع قائمتي Lucene وISO المطبَّعتين في القائمة الافتراضية |
| `../eval/corpus.tsv` | أصلية لهذا المشروع | MIT OR Apache-2.0 | 40 مستندًا عربيًا في 12 مجالًا |
| `../eval/queries.tsv` | أصلية لهذا المشروع | MIT OR Apache-2.0 | 25 استعلامًا (23 إيجابيًا + كلمات وقف فقط + سلبي) |
| `../eval/README.md` | أصلية لهذا المشروع | MIT OR Apache-2.0 | بروتوكول التقييم وشرح الأنواع |

ملفات الترخيص الكاملة/النموذجية في `../LICENSES/`:
- `Apache-2.0.txt` (نص Apache الرسمي)
- `MIT-stopwords-iso.txt` (نص MIT من مستودع stopwords-iso)
- `BSD-3-Clause.txt` (نص BSD مع ملاحظة ترويسة قائمة Lucene)

## ما استُبعد عن قصد

- **بيانات اختبار Snowball العربية** (`snowball-data/arabic/voc.txt.gz` و`output.txt.gz`): قائمة الكلمات مشتقة من «Arabic Wordlist for Spellchecking» المرخّصة **GPLv3+**؛ لذلك لا نضعها في حزمة البيانات حتى لا تدخل GPL إلى المشروع. خوارزمية Snowball نفسها (BSD-3-Clause) تبقى مرجعًا للسبرنت S6، ويمكن اختبارها بأمثلة نكتبها بأنفسنا.
- **قوائم stopwords أخرى غير موثقة الترخيص** أو المأخوذة من مدونات/مواقع بلا ترخيص واضح.

## ملاحظات دقة

- `lucene-test-vectors.json` مستخرج آليًا من الاختبارات؛ الوحدة `TestArabicAnalyzer` فيها أيضًا حالات تستخدم قوائم وقف مخصصة واستثناء تجذيع (خارج نطاق v0.1.0)، ولم تُدرج.
- قائمة Lucene للوقف مكتوبة **قبل** التطبيع حسب ترويسة الملف وتُستخدم في Lucene قبل `ArabicNormalizationFilter`؛ محللنا يطبّع أولًا ثم يطابق، لذلك نولّد نسخة مُطبَّعة من القائمة.
- قائمة stopwords-iso الخام تشمل علامات ترقيم (مثل «،») وصيغًا مشكولة وأسماء أفعال؛ لذلك لا تُستخدم خامًا، بل يُرشَّح منها في البنّاء ما بعد التطبيع يكون غير فارغ ويتكوّن من حروف/أرقام فقط (432 كلمة فريدة)، وهذه الكلمات المطبَّعة مدمجة الآن في القائمة الافتراضية بقرار المالك (2026-12-23)، مع بقاء `iso-ar-normalized.txt` كملف مرجعي مستقل.
