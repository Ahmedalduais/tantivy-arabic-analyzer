//! Arabic stop-word filtering for Tantivy.
//!
//! [`StopWordFilter`] is a [`TokenFilter`] that drops tokens whose text is a
//! stop word. It is meant to run after [`NormalizationFilter`]. The embedded
//! default list has 442 normalized Arabic stop words from
//! `data/stopwords/default-ar.txt`: the deduplicated union of 88 normalized
//! Lucene entries, 49 curated additions, and the 432-word ISO list, exposed as
//! [`AR_STOPWORDS`]. The standalone ISO list is also exported as
//! [`ISO_AR_STOPWORDS`] and can be enabled on its own with
//! [`StopWordFilter::with_iso_stopwords`] when the default list is disabled or
//! replaced; all of its words are already included in the default list. The
//! 88-word normalized Lucene list is exported as [`LUCENE_AR_STOPWORDS`] and is
//! used by the `lucene_compatible` analyzer preset.
//!
//! Matching uses hash sets (O(1) average). A token is first compared literally
//! with the configured sets. On a miss, a quick scan checks whether the lookup
//! normalization could change the token at all; already-normalized tokens skip
//! the second lookup entirely. Otherwise, a reusable scratch buffer computes
//! its lookup canonical form and retries. Lookup canonicalization applies the
//! crate's default normalization plus `ى → ي`, because the checked-in lists
//! were normalized with that mapping. Ta marbuta `ة` is deliberately left
//! unchanged, matching the crate default. The token text is never rewritten;
//! only whole stop-word tokens are dropped, and offsets, positions, and
//! position lengths of surviving tokens are untouched.
//!
//! [`NormalizationFilter`]: crate::NormalizationFilter
//!
//! # Example
//!
//! ```
//! use tantivy::tokenizer::TextAnalyzer;
//! use tantivy_arabic_analyzer::{ArabicTokenizer, NormalizationFilter, StopWordFilter};
//! use tantivy_tokenizer_api::TokenStream;
//!
//! let mut analyzer = TextAnalyzer::builder(ArabicTokenizer::new())
//!     .filter(NormalizationFilter::default())
//!     .filter(StopWordFilter::default())
//!     .build();
//! let mut stream = analyzer.token_stream("الكتابُ في المكتبةِ");
//! let mut tokens = Vec::new();
//! while let Some(token) = stream.next() {
//!     tokens.push(token.text.clone());
//! }
//! assert_eq!(tokens, ["الكتاب", "المكتبة"]);
//! ```

use std::collections::HashSet;
use std::sync::{Arc, LazyLock};

use tantivy_tokenizer_api::{Token, TokenFilter, TokenStream, Tokenizer};
use unicode_normalization::{IsNormalized, is_nfc_quick};

use crate::normalize::{NormalizationFilter, normalize_into};

/// The 88 normalized Arabic stop words from
/// `data/stopwords/lucene-ar-normalized.txt`, used by the
/// `lucene_compatible` analyzer preset.
///
/// # Example
///
/// ```
/// use tantivy_arabic_analyzer::LUCENE_AR_STOPWORDS;
///
/// assert_eq!(LUCENE_AR_STOPWORDS.len(), 88);
/// assert!(LUCENE_AR_STOPWORDS.contains(&"في"));
/// ```
pub const LUCENE_AR_STOPWORDS: [&str; 88] = [
    "من",
    "ومن",
    "منها",
    "منه",
    "في",
    "وفي",
    "فيها",
    "فيه",
    "و",
    "ف",
    "ثم",
    "او",
    "ب",
    "بها",
    "به",
    "ا",
    "اي",
    "لا",
    "ولا",
    "الا",
    "لكن",
    "ما",
    "وما",
    "كما",
    "فما",
    "عن",
    "مع",
    "اذا",
    "ان",
    "انها",
    "انه",
    "بان",
    "فان",
    "وان",
    "التي",
    "الذي",
    "الذين",
    "الي",
    "علي",
    "عليها",
    "عليه",
    "اما",
    "ايضا",
    "كل",
    "وكل",
    "لم",
    "ولم",
    "لن",
    "ولن",
    "هي",
    "هو",
    "وهي",
    "وهو",
    "فهي",
    "فهو",
    "انت",
    "لك",
    "لها",
    "له",
    "هذه",
    "هذا",
    "تلك",
    "ذلك",
    "هناك",
    "كانت",
    "كان",
    "يكون",
    "تكون",
    "وكانت",
    "وكان",
    "غير",
    "بعض",
    "قد",
    "نحو",
    "بين",
    "بينما",
    "منذ",
    "ضمن",
    "حيث",
    "الان",
    "خلال",
    "بعد",
    "قبل",
    "حتي",
    "عند",
    "عندما",
    "لدي",
    "جميع",
];

/// The 442 default Arabic stop words, normalized and unique, in the order of
/// `data/stopwords/default-ar.txt`: the deduplicated union of 88 normalized
/// Lucene entries, 49 curated additions, and 432 normalized ISO entries
/// (305 of which were ISO-only additions).
///
/// # Example
///
/// ```
/// use tantivy_arabic_analyzer::AR_STOPWORDS;
///
/// assert_eq!(AR_STOPWORDS.len(), 442);
/// assert!(AR_STOPWORDS.contains(&"في"));
/// ```
pub const AR_STOPWORDS: [&str; 442] = [
    "من",
    "ومن",
    "منها",
    "منه",
    "في",
    "وفي",
    "فيها",
    "فيه",
    "و",
    "ف",
    "ثم",
    "او",
    "ب",
    "بها",
    "به",
    "ا",
    "اي",
    "لا",
    "ولا",
    "الا",
    "لكن",
    "ما",
    "وما",
    "كما",
    "فما",
    "عن",
    "مع",
    "اذا",
    "ان",
    "انها",
    "انه",
    "بان",
    "فان",
    "وان",
    "التي",
    "الذي",
    "الذين",
    "الي",
    "علي",
    "عليها",
    "عليه",
    "اما",
    "ايضا",
    "كل",
    "وكل",
    "لم",
    "ولم",
    "لن",
    "ولن",
    "هي",
    "هو",
    "وهي",
    "وهو",
    "فهي",
    "فهو",
    "انت",
    "لك",
    "لها",
    "له",
    "هذه",
    "هذا",
    "تلك",
    "ذلك",
    "هناك",
    "كانت",
    "كان",
    "يكون",
    "تكون",
    "وكانت",
    "وكان",
    "غير",
    "بعض",
    "قد",
    "نحو",
    "بين",
    "بينما",
    "منذ",
    "ضمن",
    "حيث",
    "الان",
    "خلال",
    "بعد",
    "قبل",
    "حتي",
    "عند",
    "عندما",
    "لدي",
    "جميع",
    "انا",
    "نحن",
    "انتم",
    "انتما",
    "انتن",
    "هم",
    "هما",
    "هن",
    "هؤلاء",
    "هذان",
    "هذين",
    "اولئك",
    "اللاتي",
    "اللذان",
    "اللذين",
    "اللواتي",
    "اللائي",
    "اللتان",
    "اللتين",
    "هل",
    "كيف",
    "متي",
    "اين",
    "ماذا",
    "لماذا",
    "اينما",
    "حيثما",
    "مهما",
    "اذ",
    "اذن",
    "بل",
    "ام",
    "ليت",
    "لعل",
    "ليس",
    "نعم",
    "سوف",
    "لو",
    "لولا",
    "لوما",
    "كلا",
    "امام",
    "حول",
    "دون",
    "تجاه",
    "تلقاء",
    "حسب",
    "مثل",
    "نفس",
    "اض",
    "امين",
    "اه",
    "اها",
    "اب",
    "اجل",
    "اجمع",
    "اخ",
    "اخذ",
    "اصبح",
    "اضحي",
    "اقبل",
    "اقل",
    "اكثر",
    "امامك",
    "امسي",
    "انشا",
    "اني",
    "اوشك",
    "اولئكم",
    "اولاء",
    "اولالك",
    "اوه",
    "ايا",
    "اف",
    "اذما",
    "اليكم",
    "اليكما",
    "اليكن",
    "اليك",
    "انما",
    "اياك",
    "اياكم",
    "اياكما",
    "اياكن",
    "ايانا",
    "اياه",
    "اياها",
    "اياهم",
    "اياهما",
    "اياهن",
    "اياي",
    "ايه",
    "ابتدا",
    "اثر",
    "احد",
    "اخري",
    "اخلولق",
    "اربعه",
    "ارتد",
    "استحال",
    "اطار",
    "اعاده",
    "اعلنت",
    "اكد",
    "الالاء",
    "الالي",
    "الاخيره",
    "الاول",
    "الاولي",
    "الثاني",
    "الثانيه",
    "الذاتي",
    "السابق",
    "الف",
    "اللتيا",
    "الماضي",
    "المقبل",
    "الوقت",
    "اليوم",
    "امس",
    "انبري",
    "انقلب",
    "اول",
    "ايار",
    "ايام",
    "بات",
    "باسم",
    "بخ",
    "برس",
    "بسبب",
    "بس",
    "بشكل",
    "بضع",
    "بطان",
    "بك",
    "بكم",
    "بكما",
    "بكن",
    "بلي",
    "بما",
    "بماذا",
    "بمن",
    "بن",
    "بنا",
    "بي",
    "بيد",
    "بله",
    "بئس",
    "تان",
    "تانك",
    "تبدل",
    "تحول",
    "تلكم",
    "تلكما",
    "تم",
    "تينك",
    "تين",
    "ته",
    "تي",
    "ثلاثه",
    "ثمه",
    "جعل",
    "جلل",
    "جير",
    "حار",
    "حاشا",
    "حاليا",
    "حاي",
    "حري",
    "حم",
    "حوالي",
    "حين",
    "حي",
    "حبذا",
    "حذار",
    "خلا",
    "دونك",
    "ذا",
    "ذات",
    "ذاك",
    "ذانك",
    "ذان",
    "ذلكم",
    "ذلكما",
    "ذلكن",
    "ذو",
    "ذوا",
    "ذواتا",
    "ذواتي",
    "ذيت",
    "ذينك",
    "ذين",
    "ذه",
    "ذي",
    "راح",
    "رجع",
    "رويدك",
    "ريث",
    "رب",
    "زياره",
    "سبحان",
    "سرعان",
    "سنه",
    "سنوات",
    "سوي",
    "ساء",
    "ساءما",
    "شبه",
    "شخصا",
    "شرع",
    "شتان",
    "صار",
    "صباح",
    "صفر",
    "صه",
    "ضد",
    "طاق",
    "طالما",
    "طفق",
    "طق",
    "ظل",
    "عاد",
    "عام",
    "عاما",
    "عامه",
    "عدا",
    "عده",
    "عدد",
    "عدم",
    "عسي",
    "عشر",
    "عشره",
    "علق",
    "عليك",
    "عل",
    "عوض",
    "عين",
    "عدس",
    "عما",
    "غدا",
    "فلان",
    "فو",
    "فيم",
    "فيما",
    "قال",
    "قام",
    "قط",
    "قلما",
    "قوه",
    "كانما",
    "كاين",
    "كاي",
    "كاد",
    "كذا",
    "كذلك",
    "كرب",
    "كلاهما",
    "كلتا",
    "كلم",
    "كليكما",
    "كليهما",
    "كلما",
    "كم",
    "كي",
    "كيت",
    "كيفما",
    "كخ",
    "لئن",
    "لات",
    "لاسيما",
    "لدن",
    "لعمر",
    "لقاء",
    "لكم",
    "لكما",
    "لكنما",
    "لكي",
    "لكيلا",
    "للامم",
    "لما",
    "لنا",
    "لوكاله",
    "لي",
    "لست",
    "لستم",
    "لستما",
    "لستن",
    "لسن",
    "ليسا",
    "ليستا",
    "ليست",
    "ليسوا",
    "لسنا",
    "ماانفك",
    "مابرح",
    "مادام",
    "مازال",
    "مافتئ",
    "مايو",
    "مذ",
    "مساء",
    "معاذ",
    "مقابل",
    "مكانكم",
    "مكانكما",
    "مكانكن",
    "مكانك",
    "مليار",
    "مليون",
    "مما",
    "ممن",
    "مه",
    "نفسه",
    "نهايه",
    "نخ",
    "نعما",
    "ها",
    "هاؤم",
    "هاك",
    "هاهنا",
    "هب",
    "هكذا",
    "هلم",
    "هلا",
    "هنا",
    "هنالك",
    "هيا",
    "هيت",
    "هاتان",
    "هاتين",
    "هاته",
    "هاتي",
    "هج",
    "هذي",
    "هيهات",
    "و6",
    "وا",
    "واحد",
    "واضاف",
    "واضافت",
    "واكد",
    "واها",
    "واوضح",
    "وراءك",
    "وقال",
    "وقالت",
    "وقد",
    "وقف",
    "ويكان",
    "وي",
    "وشكان",
    "يمكن",
    "يوم",
    "ايان",
];

/// The 432 Arabic stop words from `data/stopwords/iso-ar-normalized.txt`,
/// normalized and unique. All of them are already included in
/// [`AR_STOPWORDS`]; this separate list backs
/// [`StopWordFilter::with_iso_stopwords`] for ISO-only or custom
/// configurations.
///
/// # Example
///
/// ```
/// use tantivy_arabic_analyzer::ISO_AR_STOPWORDS;
///
/// assert_eq!(ISO_AR_STOPWORDS.len(), 432);
/// assert!(ISO_AR_STOPWORDS.contains(&"اض"));
/// ```
pub const ISO_AR_STOPWORDS: [&str; 432] = [
    "اض",
    "امين",
    "اه",
    "اها",
    "اي",
    "ا",
    "اب",
    "اجل",
    "اجمع",
    "اخ",
    "اخذ",
    "اصبح",
    "اضحي",
    "اقبل",
    "اقل",
    "اكثر",
    "الا",
    "ام",
    "اما",
    "امامك",
    "امسي",
    "ان",
    "انا",
    "انت",
    "انتم",
    "انتما",
    "انتن",
    "انشا",
    "اني",
    "او",
    "اوشك",
    "اولئك",
    "اولئكم",
    "اولاء",
    "اولالك",
    "اوه",
    "ايا",
    "اين",
    "اينما",
    "اف",
    "اذ",
    "اذا",
    "اذما",
    "اذن",
    "الي",
    "اليكم",
    "اليكما",
    "اليكن",
    "اليك",
    "انما",
    "اياك",
    "اياكم",
    "اياكما",
    "اياكن",
    "ايانا",
    "اياه",
    "اياها",
    "اياهم",
    "اياهما",
    "اياهن",
    "اياي",
    "ايه",
    "ابتدا",
    "اثر",
    "احد",
    "اخري",
    "اخلولق",
    "اربعه",
    "ارتد",
    "استحال",
    "اطار",
    "اعاده",
    "اعلنت",
    "اكد",
    "الالاء",
    "الالي",
    "الاخيره",
    "الان",
    "الاول",
    "الاولي",
    "التي",
    "الثاني",
    "الثانيه",
    "الذاتي",
    "الذي",
    "الذين",
    "السابق",
    "الف",
    "اللائي",
    "اللاتي",
    "اللتان",
    "اللتيا",
    "اللتين",
    "اللذان",
    "اللذين",
    "اللواتي",
    "الماضي",
    "المقبل",
    "الوقت",
    "اليوم",
    "امام",
    "امس",
    "انبري",
    "انقلب",
    "انه",
    "انها",
    "اول",
    "ايار",
    "ايام",
    "ايضا",
    "ب",
    "بات",
    "باسم",
    "بان",
    "بخ",
    "برس",
    "بسبب",
    "بس",
    "بشكل",
    "بضع",
    "بطان",
    "بعد",
    "بعض",
    "بك",
    "بكم",
    "بكما",
    "بكن",
    "بل",
    "بلي",
    "بما",
    "بماذا",
    "بمن",
    "بن",
    "بنا",
    "به",
    "بها",
    "بي",
    "بيد",
    "بين",
    "بله",
    "بئس",
    "تان",
    "تانك",
    "تبدل",
    "تجاه",
    "تحول",
    "تلقاء",
    "تلك",
    "تلكم",
    "تلكما",
    "تم",
    "تينك",
    "تين",
    "ته",
    "تي",
    "ثلاثه",
    "ثم",
    "ثمه",
    "جعل",
    "جلل",
    "جميع",
    "جير",
    "حار",
    "حاشا",
    "حاليا",
    "حاي",
    "حتي",
    "حري",
    "حسب",
    "حم",
    "حوالي",
    "حول",
    "حيث",
    "حيثما",
    "حين",
    "حي",
    "حبذا",
    "حذار",
    "خلا",
    "خلال",
    "دون",
    "دونك",
    "ذا",
    "ذات",
    "ذاك",
    "ذانك",
    "ذان",
    "ذلك",
    "ذلكم",
    "ذلكما",
    "ذلكن",
    "ذو",
    "ذوا",
    "ذواتا",
    "ذواتي",
    "ذيت",
    "ذينك",
    "ذين",
    "ذه",
    "ذي",
    "راح",
    "رجع",
    "رويدك",
    "ريث",
    "رب",
    "زياره",
    "سبحان",
    "سرعان",
    "سنه",
    "سنوات",
    "سوف",
    "سوي",
    "ساء",
    "ساءما",
    "شبه",
    "شخصا",
    "شرع",
    "شتان",
    "صار",
    "صباح",
    "صفر",
    "صه",
    "ضد",
    "ضمن",
    "طاق",
    "طالما",
    "طفق",
    "طق",
    "ظل",
    "عاد",
    "عام",
    "عاما",
    "عامه",
    "عدا",
    "عده",
    "عدد",
    "عدم",
    "عسي",
    "عشر",
    "عشره",
    "علق",
    "علي",
    "عليك",
    "عليه",
    "عليها",
    "عل",
    "عن",
    "عند",
    "عندما",
    "عوض",
    "عين",
    "عدس",
    "عما",
    "غدا",
    "غير",
    "ف",
    "فان",
    "فلان",
    "فو",
    "في",
    "فيم",
    "فيما",
    "فيه",
    "فيها",
    "قال",
    "قام",
    "قبل",
    "قد",
    "قط",
    "قلما",
    "قوه",
    "كانما",
    "كاين",
    "كاي",
    "كاد",
    "كان",
    "كانت",
    "كذا",
    "كذلك",
    "كرب",
    "كل",
    "كلا",
    "كلاهما",
    "كلتا",
    "كلم",
    "كليكما",
    "كليهما",
    "كلما",
    "كم",
    "كما",
    "كي",
    "كيت",
    "كيف",
    "كيفما",
    "كخ",
    "لئن",
    "لا",
    "لات",
    "لاسيما",
    "لدن",
    "لدي",
    "لعمر",
    "لقاء",
    "لك",
    "لكم",
    "لكما",
    "لكن",
    "لكنما",
    "لكي",
    "لكيلا",
    "للامم",
    "لم",
    "لما",
    "لن",
    "لنا",
    "له",
    "لها",
    "لو",
    "لوكاله",
    "لولا",
    "لوما",
    "لي",
    "لست",
    "لستم",
    "لستما",
    "لستن",
    "لسن",
    "لعل",
    "ليت",
    "ليس",
    "ليسا",
    "ليستا",
    "ليست",
    "ليسوا",
    "لسنا",
    "ما",
    "ماانفك",
    "مابرح",
    "مادام",
    "ماذا",
    "مازال",
    "مافتئ",
    "مايو",
    "متي",
    "مثل",
    "مذ",
    "مساء",
    "مع",
    "معاذ",
    "مقابل",
    "مكانكم",
    "مكانكما",
    "مكانكن",
    "مكانك",
    "مليار",
    "مليون",
    "مما",
    "ممن",
    "من",
    "منذ",
    "منها",
    "مه",
    "مهما",
    "نحن",
    "نحو",
    "نعم",
    "نفس",
    "نفسه",
    "نهايه",
    "نخ",
    "نعما",
    "ها",
    "هاؤم",
    "هاك",
    "هاهنا",
    "هب",
    "هذا",
    "هذه",
    "هكذا",
    "هل",
    "هلم",
    "هلا",
    "هم",
    "هما",
    "هن",
    "هنا",
    "هناك",
    "هنالك",
    "هو",
    "هي",
    "هيا",
    "هيت",
    "هؤلاء",
    "هاتان",
    "هاتين",
    "هاته",
    "هاتي",
    "هج",
    "هذان",
    "هذين",
    "هذي",
    "هيهات",
    "و",
    "و6",
    "وا",
    "واحد",
    "واضاف",
    "واضافت",
    "واكد",
    "وان",
    "واها",
    "واوضح",
    "وراءك",
    "وفي",
    "وقال",
    "وقالت",
    "وقد",
    "وقف",
    "وكان",
    "وكانت",
    "ولا",
    "ولم",
    "ومن",
    "وهو",
    "وهي",
    "ويكان",
    "وي",
    "وشكان",
    "يكون",
    "يمكن",
    "يوم",
    "ايان",
];

/// O(1) lookup set for [`AR_STOPWORDS`], built once on first use.
static DEFAULT_SET: LazyLock<HashSet<&'static str>> =
    LazyLock::new(|| AR_STOPWORDS.into_iter().collect());

/// O(1) lookup set for [`ISO_AR_STOPWORDS`], built once on first use.
static ISO_SET: LazyLock<HashSet<&'static str>> =
    LazyLock::new(|| ISO_AR_STOPWORDS.into_iter().collect());

/// Normalization used for stop-word lookup: crate defaults, plus `ى → ي` so
/// that tokens still match the checked-in lists normalized with that mapping.
/// Ta marbuta is not unified, so `ة` and `ه` stay distinct during lookup.
static LOOKUP_FILTER: LazyLock<NormalizationFilter> =
    LazyLock::new(|| NormalizationFilter::default().normalize_alef_maksura(true));

/// Token filter that removes stop words from a token stream.
///
/// By default it is enabled and uses the embedded 442-word [`AR_STOPWORDS`]
/// list. The default list can be turned off, custom words can be added on top
/// of it, or the whole list can be replaced with [`with_stopwords`]. The
/// separate 432-word [`ISO_AR_STOPWORDS`] list (already included in the
/// default list) can be used on its own with [`with_iso_stopwords`] after
/// turning the default list off. The filter can also be disabled completely
/// with [`with_enabled`], in which case every token passes through.
///
/// Custom words are canonicalized with the lookup normalization, so callers
/// may pass diacritized or alef-variant surface forms. Because lookup keeps
/// `ة` unchanged, adding `"مكتبة"` does not also remove `"مكتبه"`.
///
/// [`with_stopwords`]: StopWordFilter::with_stopwords
/// [`with_iso_stopwords`]: StopWordFilter::with_iso_stopwords
/// [`with_enabled`]: StopWordFilter::with_enabled
///
/// # Example
///
/// ```
/// use tantivy::tokenizer::TextAnalyzer;
/// use tantivy_arabic_analyzer::{ArabicTokenizer, NormalizationFilter, StopWordFilter};
/// use tantivy_tokenizer_api::TokenStream;
///
/// // Replace the default list with a custom one.
/// let filter = StopWordFilter::default().with_stopwords(["كتاب"]);
/// let mut analyzer = TextAnalyzer::builder(ArabicTokenizer::new())
///     .filter(NormalizationFilter::default())
///     .filter(filter)
///     .build();
/// let mut stream = analyzer.token_stream("كتاب في");
/// let mut tokens = Vec::new();
/// while let Some(token) = stream.next() {
///     tokens.push(token.text.clone());
/// }
/// assert_eq!(tokens, ["في"]);
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StopWordFilter {
    enabled: bool,
    default_stopwords: bool,
    iso_stopwords: bool,
    custom: Arc<HashSet<String>>,
}

impl Default for StopWordFilter {
    fn default() -> Self {
        Self {
            enabled: true,
            default_stopwords: true,
            iso_stopwords: false,
            custom: Arc::new(HashSet::new()),
        }
    }
}

impl StopWordFilter {
    /// Creates a filter that is enabled and uses the embedded [`AR_STOPWORDS`]
    /// list. This is the same as [`StopWordFilter::default`].
    ///
    /// # Example
    ///
    /// ```
    /// use tantivy_arabic_analyzer::StopWordFilter;
    ///
    /// let filter = StopWordFilter::new();
    /// assert!(filter.is_enabled());
    /// assert!(filter.uses_default_stopwords());
    /// ```
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates an enabled filter with no stop words at all. Nothing is removed
    /// until custom words or the default or ISO lists are turned on.
    ///
    /// # Example
    ///
    /// ```
    /// use tantivy_arabic_analyzer::StopWordFilter;
    ///
    /// let filter = StopWordFilter::empty();
    /// assert!(!filter.uses_default_stopwords());
    /// assert!(!filter.uses_iso_stopwords());
    /// assert_eq!(filter.custom_stopword_count(), 0);
    /// ```
    pub fn empty() -> Self {
        Self {
            enabled: true,
            default_stopwords: false,
            iso_stopwords: false,
            custom: Arc::new(HashSet::new()),
        }
    }

    /// Enables or disables the filter completely. A disabled filter passes
    /// every token through, including words that would otherwise match.
    ///
    /// # Example
    ///
    /// ```
    /// use tantivy_arabic_analyzer::StopWordFilter;
    ///
    /// let filter = StopWordFilter::default().with_enabled(false);
    /// assert!(!filter.is_enabled());
    /// ```
    pub fn with_enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// Enables or disables the embedded 442-word [`AR_STOPWORDS`] list while
    /// keeping custom words and the ISO-list setting. The list is enabled by
    /// default.
    ///
    /// # Example
    ///
    /// ```
    /// use tantivy_arabic_analyzer::StopWordFilter;
    ///
    /// let filter = StopWordFilter::default().with_default_stopwords(false);
    /// assert!(!filter.uses_default_stopwords());
    /// ```
    pub fn with_default_stopwords(mut self, enabled: bool) -> Self {
        self.default_stopwords = enabled;
        self
    }

    /// Enables or disables the 432-word [`ISO_AR_STOPWORDS`] list while
    /// keeping the default list, custom words, and enabled state. All ISO
    /// words are already part of [`AR_STOPWORDS`], so this setting matters
    /// when the default list is turned off or replaced. The ISO flag is
    /// disabled by default.
    ///
    /// # Example
    ///
    /// ```
    /// use tantivy_arabic_analyzer::StopWordFilter;
    ///
    /// let filter = StopWordFilter::empty().with_iso_stopwords(true);
    /// assert!(filter.uses_iso_stopwords());
    /// ```
    pub fn with_iso_stopwords(mut self, enabled: bool) -> Self {
        self.iso_stopwords = enabled;
        self
    }

    /// Replaces the current stop-word list with `words`, disables the embedded
    /// default and ISO lists, and enables the filter.
    ///
    /// Each word is canonicalized with the lookup normalization; empty
    /// canonical words are ignored.
    ///
    /// # Example
    ///
    /// ```
    /// use tantivy_arabic_analyzer::StopWordFilter;
    ///
    /// let filter = StopWordFilter::default().with_stopwords(["كتاب", "قلم"]);
    /// assert_eq!(filter.custom_stopword_count(), 2);
    /// assert!(!filter.uses_default_stopwords());
    /// ```
    pub fn with_stopwords<I, S>(mut self, words: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        self.enabled = true;
        self.default_stopwords = false;
        self.iso_stopwords = false;
        self.custom = Arc::new(
            words
                .into_iter()
                .map(|word| canonical_word(word.as_ref()))
                .filter(|word| !word.is_empty())
                .collect(),
        );
        self
    }

    /// Adds `words` to the configured list(s) without removing the embedded
    /// default or ISO lists or earlier custom words. The filter is enabled
    /// afterwards.
    ///
    /// Each word is canonicalized with the lookup normalization; empty
    /// canonical words are ignored.
    ///
    /// # Example
    ///
    /// ```
    /// use tantivy_arabic_analyzer::StopWordFilter;
    ///
    /// let filter = StopWordFilter::default().add_stopwords(["كتاب"]);
    /// assert_eq!(filter.custom_stopword_count(), 1);
    /// assert!(filter.uses_default_stopwords());
    /// ```
    pub fn add_stopwords<I, S>(mut self, words: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        let custom = Arc::make_mut(&mut self.custom);
        for word in words {
            let canonical = canonical_word(word.as_ref());
            if !canonical.is_empty() {
                custom.insert(canonical);
            }
        }
        self.enabled = true;
        self
    }

    /// Returns `true` when the filter is enabled.
    ///
    /// # Example
    ///
    /// ```
    /// use tantivy_arabic_analyzer::StopWordFilter;
    ///
    /// assert!(StopWordFilter::default().is_enabled());
    /// ```
    pub fn is_enabled(&self) -> bool {
        self.enabled
    }

    /// Returns `true` when the embedded default stop-word list is enabled.
    ///
    /// # Example
    ///
    /// ```
    /// use tantivy_arabic_analyzer::StopWordFilter;
    ///
    /// assert!(StopWordFilter::default().uses_default_stopwords());
    /// ```
    pub fn uses_default_stopwords(&self) -> bool {
        self.default_stopwords
    }

    /// Returns `true` when the separate ISO stop-word list is enabled.
    ///
    /// # Example
    ///
    /// ```
    /// use tantivy_arabic_analyzer::StopWordFilter;
    ///
    /// assert!(!StopWordFilter::default().uses_iso_stopwords());
    /// ```
    pub fn uses_iso_stopwords(&self) -> bool {
        self.iso_stopwords
    }

    /// Returns the number of distinct custom stop words currently stored.
    ///
    /// # Example
    ///
    /// ```
    /// use tantivy_arabic_analyzer::StopWordFilter;
    ///
    /// let filter = StopWordFilter::default().add_stopwords(["كتاب", "قلم"]);
    /// assert_eq!(filter.custom_stopword_count(), 2);
    /// ```
    pub fn custom_stopword_count(&self) -> usize {
        self.custom.len()
    }

    /// Returns `true` when any stop-word list is enabled (regardless of the
    /// overall filter switch).
    fn has_lists(&self) -> bool {
        self.default_stopwords || self.iso_stopwords || !self.custom.is_empty()
    }

    /// Returns `true` when `word` matches the configured stop-word lists.
    fn is_stopword(&self, word: &str, scratch: &mut String) -> bool {
        if !self.enabled {
            return false;
        }
        if self.matches_lists(word) {
            return true;
        }
        if !self.has_lists() {
            return false;
        }
        if !lookup_may_change(word) {
            return false;
        }
        normalize_into(word, &LOOKUP_FILTER, scratch);
        scratch != word && self.matches_lists(scratch)
    }

    /// Returns `true` when `word` literally belongs to one of the enabled
    /// lists.
    fn matches_lists(&self, word: &str) -> bool {
        (self.default_stopwords && DEFAULT_SET.contains(word))
            || (self.iso_stopwords && ISO_SET.contains(word))
            || self.custom.contains(word)
    }
}

/// Returns `true` when `LOOKUP_FILTER` could alter `word`.
///
/// The lookup filter applies NFC once, removes diacritics and tatweel, maps
/// alef forms and `ى` to `ي`, lowercases ASCII letters, and folds Arabic-Indic
/// digits. A token containing none of the characters in those classes, and
/// already in NFC, is unchanged by `normalize_into`, so re-normalizing it and
/// looking it up a second time cannot find a new match. This check keeps the
/// common path for tokens that already passed `NormalizationFilter` cheap.
fn lookup_may_change(word: &str) -> bool {
    let has_mappable = word.chars().any(|c| {
        c.is_ascii_uppercase()
            || matches!(
                c,
                '\u{0640}'
                    | '\u{064B}'..='\u{0652}'
                    | '\u{0670}'
                    | '\u{0622}'
                    | '\u{0623}'
                    | '\u{0625}'
                    | '\u{0671}'
                    | '\u{0649}'
                    | '\u{0660}'..='\u{0669}'
                    | '\u{06F0}'..='\u{06F9}'
            )
    });
    has_mappable || !matches!(is_nfc_quick(word.chars()), IsNormalized::Yes)
}

/// Canonicalizes a stop word with the lookup normalization.
fn canonical_word(word: &str) -> String {
    let mut canonical = String::with_capacity(word.len());
    normalize_into(word, &LOOKUP_FILTER, &mut canonical);
    canonical
}

impl TokenFilter for StopWordFilter {
    type Tokenizer<T: Tokenizer> = StopWordTokenizer<T>;

    fn transform<T: Tokenizer>(self, tokenizer: T) -> Self::Tokenizer<T> {
        StopWordTokenizer {
            tokenizer,
            filter: self,
        }
    }
}

/// [`Tokenizer`] produced by applying [`StopWordFilter`] to another tokenizer.
///
/// # Example
///
/// ```
/// use tantivy_arabic_analyzer::{ArabicTokenizer, StopWordFilter};
/// use tantivy_tokenizer_api::{TokenFilter, TokenStream, Tokenizer};
///
/// let mut tokenizer = StopWordFilter::default().transform(ArabicTokenizer::new());
/// let mut stream = tokenizer.token_stream("الكتاب في");
/// assert!(stream.advance());
/// assert_eq!(stream.token().text, "الكتاب");
/// assert!(!stream.advance());
/// ```
#[derive(Clone, Debug)]
pub struct StopWordTokenizer<T> {
    tokenizer: T,
    filter: StopWordFilter,
}

impl<T: Tokenizer> Tokenizer for StopWordTokenizer<T> {
    type TokenStream<'a> = StopWordTokenStream<'a, T::TokenStream<'a>>;

    fn token_stream<'a>(&'a mut self, text: &'a str) -> Self::TokenStream<'a> {
        StopWordTokenStream {
            tail: self.tokenizer.token_stream(text),
            filter: &self.filter,
            scratch: String::new(),
        }
    }
}

/// [`TokenStream`] produced by [`StopWordTokenizer`].
///
/// # Example
///
/// ```
/// use tantivy_arabic_analyzer::{ArabicTokenizer, StopWordFilter};
/// use tantivy_tokenizer_api::{TokenFilter, TokenStream, Tokenizer};
///
/// let mut tokenizer = StopWordFilter::default().transform(ArabicTokenizer::new());
/// let mut stream = tokenizer.token_stream("الكتاب في");
/// assert!(stream.advance());
/// assert_eq!(stream.token().text, "الكتاب");
/// assert!(!stream.advance());
/// ```
pub struct StopWordTokenStream<'a, T> {
    tail: T,
    filter: &'a StopWordFilter,
    scratch: String,
}

impl<T: TokenStream> TokenStream for StopWordTokenStream<'_, T> {
    fn advance(&mut self) -> bool {
        while self.tail.advance() {
            let keep = {
                let token = self.tail.token();
                !self.filter.is_stopword(&token.text, &mut self.scratch)
            };
            if keep {
                return true;
            }
        }
        false
    }

    fn token(&self) -> &Token {
        self.tail.token()
    }

    fn token_mut(&mut self) -> &mut Token {
        self.tail.token_mut()
    }
}

#[cfg(test)]
mod tests {
    use super::{
        AR_STOPWORDS, DEFAULT_SET, ISO_AR_STOPWORDS, ISO_SET, LUCENE_AR_STOPWORDS, StopWordFilter,
        canonical_word, lookup_may_change,
    };

    #[test]
    fn default_list_has_442_unique_entries() {
        assert_eq!(AR_STOPWORDS.len(), 442);
        assert_eq!(DEFAULT_SET.len(), 442);
        assert!(AR_STOPWORDS.iter().all(|word| !word.is_empty()));
        assert!(
            AR_STOPWORDS
                .iter()
                .all(|word| canonical_word(word) == *word)
        );
        assert!(AR_STOPWORDS.contains(&"في"));
        assert!(AR_STOPWORDS.contains(&"علي"));
        assert!(AR_STOPWORDS.contains(&"اض"));
        assert!(!AR_STOPWORDS.contains(&"كتاب"));
        assert!(
            ISO_AR_STOPWORDS
                .iter()
                .all(|word| DEFAULT_SET.contains(word))
        );
        assert_eq!(LUCENE_AR_STOPWORDS.len(), 88);
        assert!(LUCENE_AR_STOPWORDS.iter().all(|word| !word.is_empty()));
        assert!(
            LUCENE_AR_STOPWORDS
                .iter()
                .all(|word| DEFAULT_SET.contains(word))
        );
        assert!(
            LUCENE_AR_STOPWORDS
                .iter()
                .all(|word| canonical_word(word) == *word)
        );
    }

    #[test]
    fn iso_list_has_432_unique_entries() {
        assert_eq!(ISO_AR_STOPWORDS.len(), 432);
        assert_eq!(ISO_SET.len(), 432);
        assert!(ISO_AR_STOPWORDS.iter().all(|word| !word.is_empty()));
        assert!(
            ISO_AR_STOPWORDS
                .iter()
                .all(|word| canonical_word(word) == *word)
        );
        assert!(ISO_AR_STOPWORDS.contains(&"اض"));
        assert!(!ISO_AR_STOPWORDS.contains(&"كتاب"));
    }

    #[test]
    fn filter_defaults_and_getters() {
        let filter = StopWordFilter::default();
        assert_eq!(filter, StopWordFilter::new());
        assert!(filter.is_enabled());
        assert!(filter.uses_default_stopwords());
        assert!(!filter.uses_iso_stopwords());
        assert!(filter.has_lists());
        assert_eq!(filter.custom_stopword_count(), 0);

        let empty = StopWordFilter::empty();
        assert!(empty.is_enabled());
        assert!(!empty.uses_default_stopwords());
        assert!(!empty.uses_iso_stopwords());
        assert!(!empty.has_lists());
        assert_eq!(empty.custom_stopword_count(), 0);

        let with_custom = StopWordFilter::default().with_stopwords(["كتاب", "قلم", "كتاب"]);
        assert!(with_custom.is_enabled());
        assert!(!with_custom.uses_default_stopwords());
        assert!(!with_custom.uses_iso_stopwords());
        assert_eq!(with_custom.custom_stopword_count(), 2);

        let added = StopWordFilter::default().add_stopwords(["كتاب", "قلم"]);
        assert!(added.uses_default_stopwords());
        assert!(!added.uses_iso_stopwords());
        assert_eq!(added.custom_stopword_count(), 2);

        let with_iso = StopWordFilter::default().with_iso_stopwords(true);
        assert!(with_iso.uses_default_stopwords());
        assert!(with_iso.uses_iso_stopwords());

        let iso_only = StopWordFilter::empty().with_iso_stopwords(true);
        assert!(!iso_only.uses_default_stopwords());
        assert!(iso_only.uses_iso_stopwords());

        let replaced = with_iso.with_stopwords(["كتاب"]);
        assert!(!replaced.uses_default_stopwords());
        assert!(!replaced.uses_iso_stopwords());

        let disabled = StopWordFilter::default()
            .with_iso_stopwords(true)
            .with_enabled(false);
        assert!(!disabled.is_enabled());
        assert!(disabled.uses_default_stopwords());
        assert!(disabled.uses_iso_stopwords());
    }

    #[test]
    fn custom_words_are_canonicalized_and_empty_ones_ignored() {
        assert_eq!(canonical_word("على"), "علي");
        assert_eq!(canonical_word("أَحْمَد"), "احمد");
        // Ta marbuta is preserved, matching the owner-approved default.
        assert_eq!(canonical_word("مكتبة"), "مكتبة");
        assert_eq!(canonical_word("مكتبه"), "مكتبه");
        assert_eq!(canonical_word("ـ"), "");
        let filter = StopWordFilter::empty().add_stopwords(["ـ", "َ", "على"]);
        assert_eq!(filter.custom_stopword_count(), 1);
    }

    #[test]
    fn lookup_may_change_detects_every_lookup_class() {
        // Already-normalized Arabic tokens skip the second lookup.
        assert!(!lookup_may_change("مكتب"));
        assert!(!lookup_may_change("كتاب"));
        assert!(!lookup_may_change("hello"));
        // ة is deliberately preserved by the lookup filter.
        assert!(!lookup_may_change("مكتبة"));
        assert!(!lookup_may_change(""));

        // Every class the lookup normalization can rewrite is detected.
        for word in [
            "أحمد",         // alef with hamza
            "آدم",          // alef with madda
            "إلى",          // alef with hamza below + alef maksura
            "ٱلله",         // alef wasla
            "على",          // alef maksura
            "كِتَاب",         // harakat
            "هَٰذَا",          // superscript alef
            "كـــتاب",      // tatweel
            "Hello",        // ASCII uppercase
            "١٢٣",          // Arabic-Indic digits
            "۱۲۳",          // Extended Arabic-Indic digits
            "ا\u{0654}حمد", // decomposed alef + hamza needs NFC
        ] {
            assert!(
                lookup_may_change(word),
                "lookup normalization may change {word:?}"
            );
        }
    }

    #[test]
    fn lookup_matching_and_toggles() {
        let mut scratch = String::new();
        let default = StopWordFilter::default();
        assert!(default.is_stopword("في", &mut scratch));
        // على and إلى match through the ى→ي lookup canonicalization.
        assert!(default.is_stopword("على", &mut scratch));
        assert!(default.is_stopword("إِلَى", &mut scratch));
        // A bare maksura spelling also canonicalizes and matches.
        assert!(default.is_stopword("فى", &mut scratch));
        // An already-normalized non-stopword takes the fast path and leaves
        // the scratch buffer untouched.
        scratch.clear();
        assert!(!default.is_stopword("مكتب", &mut scratch));
        assert!(scratch.is_empty());
        // ISO-only words are now part of the default list.
        assert!(default.is_stopword("اض", &mut scratch));
        assert!(!default.is_stopword("مكتبة", &mut scratch));
        assert!(!default.is_stopword("مكتبه", &mut scratch));

        let iso_only = StopWordFilter::empty().with_iso_stopwords(true);
        assert!(iso_only.is_stopword("اض", &mut scratch));
        assert!(!iso_only.is_stopword("بينما", &mut scratch));

        let iso = StopWordFilter::default().with_iso_stopwords(true);
        assert!(iso.is_stopword("اض", &mut scratch));

        let disabled = iso.clone().with_enabled(false);
        assert!(!disabled.is_stopword("في", &mut scratch));
        assert!(!disabled.is_stopword("اض", &mut scratch));

        let custom = StopWordFilter::empty().add_stopwords(["مكتبة"]);
        assert!(custom.is_stopword("مكتبة", &mut scratch));
        assert!(!custom.is_stopword("مكتبه", &mut scratch));
    }
}
