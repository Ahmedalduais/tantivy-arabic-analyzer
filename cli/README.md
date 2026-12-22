# cli — أداة تجربة المقطّع العربي

أداة سطر أوامر تفاعلية لتجربة `ArabicTokenizer` من `tantivy-arabic-analyzer`:
تكتب جملة فتعرض رموزها مع `position` ومواضع البايتات `offset_from..offset_to`.

## التشغيل

من جذر المستودع:

```bash
# الوضع التفاعلي: اكتب جملة واضغط Enter، واكتب :q للخروج
cargo run -p tantivy-arabic-cli

# تمرير الجملة مباشرة كوسائط
cargo run -p tantivy-arabic-cli -- "الكتابُ في المكتبةِ"

# المساعدة / الإصدار
cargo run -p tantivy-arabic-cli -- --help
cargo run -p tantivy-arabic-cli -- --version
```

أو من داخل مجلد `cli`:

```bash
cd cli
cargo run
cargo run -- "الكتابُ في المكتبةِ"
```

## مثال على الخرج

```text
Input: الكتابُ في المكتبةِ
Tokens (3): الكتابُ | في | المكتبةِ
  #0  position=0  bytes=0..14  text="الكتابُ"
  #1  position=1  bytes=15..19  text="في"
  #2  position=2  bytes=20..36  text="المكتبةِ"
```

- `bytes=from..to` هي إزاحات بايتية (UTF-8) في النص الأصلي، و`text` هو الرمز نفسه.
- الرموز مفصولة بـ ` | ` في سطر الملخص، ويُطبع `(none)` عند عدم وجود رموز.
- يمكن أيضًا تمرير النص عبر الأنبوب (stdin): كل سطر يُقطَّع ويُعرض تقريره.

## الاختبارات

```bash
cargo test -p tantivy-arabic-cli
```
