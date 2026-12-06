//! The panel's languages: built-in translations of PolyPanel's own text, ones the app adds for its
//! labels, and the direction each language is written in.
//!
//! Text is looked up by its English form, with `:name` placeholders, as in
//! `"Delete selected (:count)"`. Text without a translation is shown as written.

use std::collections::HashMap;

use serde_json::{Map, Value};

mod french;
mod spanish;

/// Languages written right to left.
const RTL: &[&str] = &["ar", "fa", "he", "ur"];

/// Whether `locale` (such as `ar` or `ar-EG`) is written right to left.
pub fn is_rtl(locale: &str) -> bool {
    let language = locale.split(['-', '_']).next().unwrap_or(locale);
    RTL.contains(&language)
}

/// The name of a language in that language, for the language menu.
pub fn native_name(locale: &str) -> &str {
    match locale.split(['-', '_']).next().unwrap_or(locale) {
        "ar" => "العربية",
        "en" => "English",
        "fr" => "Français",
        "de" => "Deutsch",
        "es" => "Español",
        "tr" => "Türkçe",
        "fa" => "فارسی",
        "ur" => "اردو",
        "he" => "עברית",
        _ => locale,
    }
}

/// The languages PolyPanel ships translations for, besides English.
pub const BUILT_IN: &[&str] = &["ar", "fr", "es"];

/// PolyPanel's own text in `locale`, when it ships a translation for it.
fn built_in(locale: &str) -> &'static [(&'static str, &'static str)] {
    match locale.split(['-', '_']).next().unwrap_or(locale) {
        "ar" => ARABIC,
        "fr" => french::FRENCH,
        "es" => spanish::SPANISH,
        _ => &[],
    }
}

/// Translations for one panel: the built-in ones, overridden and extended by the app's.
#[derive(Clone, Debug, Default)]
pub(crate) struct Translations {
    custom: HashMap<String, HashMap<String, String>>,
}

impl Translations {
    pub fn add(&mut self, locale: String, pairs: impl IntoIterator<Item = (String, String)>) {
        self.custom.entry(locale).or_default().extend(pairs);
    }

    /// Every translation for `locale`, for the frontend.
    pub fn all(&self, locale: &str) -> Map<String, Value> {
        let mut map: Map<String, Value> = built_in(locale)
            .iter()
            .map(|(english, translated)| ((*english).to_owned(), Value::String((*translated).to_owned())))
            .collect();
        if let Some(custom) = self.custom.get(locale) {
            for (english, translated) in custom {
                map.insert(english.clone(), Value::String(translated.clone()));
            }
        }
        map
    }

    /// `text` in `locale`, with each `:name` replaced by its value in `params`.
    pub fn get(&self, locale: &str, text: &str, params: &[(&str, &str)]) -> String {
        let translated = self
            .custom
            .get(locale)
            .and_then(|custom| custom.get(text))
            .map(String::as_str)
            .or_else(|| {
                built_in(locale)
                    .iter()
                    .find(|(english, _)| *english == text)
                    .map(|(_, translated)| *translated)
            })
            .unwrap_or(text);
        replace(translated, params)
    }
}

/// Replace `:name` placeholders, longest names first so `:count` doesn't eat `:counter`.
pub(crate) fn replace(text: &str, params: &[(&str, &str)]) -> String {
    let mut sorted: Vec<&(&str, &str)> = params.iter().collect();
    sorted.sort_by_key(|(name, _)| std::cmp::Reverse(name.len()));
    let mut result = text.to_owned();
    for (name, value) in sorted {
        result = result.replace(&format!(":{name}"), value);
    }
    result
}

const ARABIC: &[(&str, &str)] = &[
    // Layout and navigation
    ("Dashboard", "لوحة التحكم"),
    ("Search", "بحث"),
    ("Global search", "البحث في كل شيء"),
    ("No results for “:query”.", "لا توجد نتائج لـ “:query”."),
    ("Close", "إغلاق"),
    ("Open sidebar", "فتح القائمة الجانبية"),
    ("Collapse sidebar", "طي القائمة الجانبية"),
    ("Expand sidebar", "توسيع القائمة الجانبية"),
    ("Navigation", "التنقل"),
    ("Record navigation", "التنقل في السجل"),
    ("Show password", "إظهار كلمة المرور"),
    ("Hide password", "إخفاء كلمة المرور"),
    (
        "You have unsaved changes. Leave this page and lose them?",
        "لديك تغييرات غير محفوظة. هل تغادر الصفحة وتفقدها؟",
    ),
    (
        "Profile saved. Open the link we sent to :email to start using it.",
        "حُفظ الملف الشخصي. افتح الرابط الذي أرسلناه إلى :email لبدء استخدامه.",
    ),
    ("Your email address is changed.", "تغيّر بريدك الإلكتروني."),
    (
        "That email address is already taken.",
        "هذا البريد الإلكتروني مستخدم بالفعل.",
    ),
    ("Profile", "الملف الشخصي"),
    ("Sign out", "تسجيل الخروج"),
    ("Account", "الحساب"),
    ("Theme", "المظهر"),
    ("Light", "فاتح"),
    ("Dark", "داكن"),
    ("System", "حسب النظام"),
    ("Language", "اللغة"),
    // Buttons and pages
    ("Cancel", "إلغاء"),
    ("Confirm", "تأكيد"),
    ("List", "القائمة"),
    ("No component is registered for :name.", "لا يوجد مكوّن مسجّل باسم :name."),
    ("Create", "إنشاء"),
    ("Create & create another", "إنشاء وإضافة آخر"),
    ("Creating…", "جارٍ الإنشاء…"),
    ("Edit", "تعديل"),
    ("Edit :label", "تعديل :label"),
    ("View", "عرض"),
    ("Delete", "حذف"),
    ("Restore", "استعادة"),
    ("Force delete", "حذف نهائي"),
    ("Export", "تصدير"),
    ("New :label", ":label جديد"),
    ("Create :label", "إنشاء :label"),
    ("Save changes", "حفظ التغييرات"),
    ("Saving…", "جارٍ الحفظ…"),
    (":language code", "رمز :language"),
    ("Copied", "تم النسخ"),
    ("Copy", "نسخ"),
    // Tables
    ("Export selected", "تصدير المحدد"),
    ("Restore selected", "استعادة المحدد"),
    ("Force delete selected", "حذف المحدد نهائيًا"),
    ("Delete selected (:count)", "حذف المحدد (:count)"),
    ("Reorder", "إعادة الترتيب"),
    ("Done reordering", "إنهاء الترتيب"),
    ("Drag to reorder", "اسحب لإعادة الترتيب"),
    ("Reset", "إعادة تعيين"),
    ("All", "الكل"),
    ("Filters", "عوامل التصفية"),
    ("Columns", "الأعمدة"),
    ("Actions", "الإجراءات"),
    ("More actions", "إجراءات أخرى"),
    ("Per page", "لكل صفحة"),
    ("Yes", "نعم"),
    ("No", "لا"),
    ("Select all", "تحديد الكل"),
    (":count selected", ":count محدد"),
    ("Select :title", "تحديد :title"),
    ("Sort by", "ترتيب حسب"),
    ("Ascending", "تصاعدي"),
    ("Descending", "تنازلي"),
    ("No :label", "لا توجد :label"),
    (
        "Try changing your search or filters.",
        "جرّب تغيير البحث أو عوامل التصفية.",
    ),
    ("No results", "لا توجد نتائج"),
    (
        "Showing :from to :to of :total results",
        "عرض :from إلى :to من أصل :total",
    ),
    ("Previous", "السابق"),
    ("Next", "التالي"),
    ("Back", "رجوع"),
    ("Checking…", "جارٍ التحقق…"),
    ("Sum", "المجموع"),
    ("Average", "المتوسط"),
    ("Min", "الأدنى"),
    ("Max", "الأعلى"),
    ("Count", "العدد"),
    ("Trashed records", "السجلات المحذوفة"),
    ("Without trashed records", "بدون السجلات المحذوفة"),
    ("With trashed records", "مع السجلات المحذوفة"),
    ("Only trashed records", "السجلات المحذوفة فقط"),
    // Confirmations
    ("Delete :label", "حذف :label"),
    ("Force delete :label", "حذف :label نهائيًا"),
    (
        ":name will move to the trash, where you can restore it.",
        "سيُنقل :name إلى سلة المحذوفات، ويمكنك استعادته منها.",
    ),
    (
        "Are you sure you want to delete :name? This can't be undone.",
        "هل أنت متأكد من حذف :name؟ لا يمكن التراجع عن ذلك.",
    ),
    (
        "Are you sure you want to delete :name for good? This can't be undone.",
        "هل أنت متأكد من حذف :name نهائيًا؟ لا يمكن التراجع عن ذلك.",
    ),
    ("This :label is in the trash.", "هذا السجل في سلة المحذوفات."),
    (
        "Are you sure you would like to do this?",
        "هل أنت متأكد من تنفيذ هذا الإجراء؟",
    ),
    // Forms
    ("Select an option", "اختر خيارًا"),
    ("Add row", "إضافة صف"),
    ("Add item", "إضافة عنصر"),
    ("Key", "المفتاح"),
    ("Value", "القيمة"),
    ("Write", "كتابة"),
    ("Preview", "معاينة"),
    ("Nothing to preview", "لا يوجد ما يُعرض"),
    ("Move up", "نقل لأعلى"),
    ("Move down", "نقل لأسفل"),
    ("Remove row", "حذف الصف"),
    ("Remove", "إزالة"),
    ("Clone", "نسخ العنصر"),
    ("Add a tag…", "أضف وسمًا…"),
    ("Choose a file", "اختر ملفًا"),
    ("or drag it here", "أو اسحبه إلى هنا"),
    ("Up to :size KB", "حتى :size كيلوبايت"),
    ("Uploading :name…", "جارٍ رفع :name…"),
    (":name could not be uploaded.", "تعذّر رفع :name."),
    ("Remove :name", "إزالة :name"),
    ("Select a type", "اختر نوعًا"),
    ("Select a type first", "اختر النوع أولًا"),
    (":label type", "نوع :label"),
    ("Digit :number of :count", "الرقم :number من :count"),
    ("Nothing selected", "لم يُختر شيء"),
    ("Browse", "تصفّح"),
    ("Select :label", "اختر :label"),
    ("Select :name", "اختيار :name"),
    ("Page :page of :pages", "الصفحة :page من :pages"),
    ("Done", "تم"),
    ("Searching…", "جارٍ البحث…"),
    ("No options match.", "لا توجد خيارات مطابقة."),
    ("Something went wrong.", "حدث خطأ ما."),
    ("Clear", "مسح"),
    ("Has errors", "يحتوي على أخطاء"),
    ("Expand", "توسيع"),
    ("Collapse", "طي"),
    // Advanced tables
    (":label: :value", ":label: :value"),
    (":label from :date", ":label من :date"),
    (":label until :date", ":label حتى :date"),
    ("From", "من"),
    ("Until", "حتى"),
    ("None", "بدون"),
    ("Active filters", "الفلاتر النشطة"),
    ("Remove filter: :label", "إزالة الفلتر: :label"),
    ("Clear all", "مسح الكل"),
    ("Group by", "التجميع حسب"),
    ("No grouping", "بدون تجميع"),
    ("Group by :label", "تجميع حسب :label"),
    ("Groups in descending order", "المجموعات بترتيب تنازلي"),
    ("Groups in ascending order", "المجموعات بترتيب تصاعدي"),
    ("Clear search and filters", "مسح البحث والفلاتر"),
    // Simple resources, replicating, and keyboard shortcuts
    ("Replicate", "نسخ"),
    ("Replicated.", "تم النسخ."),
    ("A copy of this record will be created.", "ستُنشأ نسخة من هذا السجل."),
    ("Keyboard shortcut: :keys", "اختصار لوحة المفاتيح: :keys"),
    ("Loading…", "جارٍ التحميل…"),
    // Database notifications
    ("Notifications", "الإشعارات"),
    ("Notifications (:count unread)", "الإشعارات (:count غير مقروءة)"),
    ("Import", "استيراد"),
    ("Import :label", "استيراد :label"),
    ("CSV file", "ملف CSV"),
    (
        "Choose a CSV file. Its first row names its columns.",
        "اختر ملف CSV. يحمل صفه الأول أسماء أعمدته.",
    ),
    ("Columns", "الأعمدة"),
    (
        "Match each field to a column of the file.",
        "طابق كل حقل مع عمود من الملف.",
    ),
    ("Don't import", "لا تستورد"),
    ("Download example CSV", "تنزيل ملف CSV نموذجي"),
    ("Start import", "بدء الاستيراد"),
    (":count rows", "عدد الصفوف: :count"),
    ("The file couldn't be read.", "تعذرت قراءة الملف."),
    ("The file must be a CSV file.", "يجب أن يكون الملف بصيغة CSV."),
    (
        "The file may not be larger than 10 MB.",
        "يجب ألا يزيد حجم الملف على 10 ميغابايت.",
    ),
    ("The file has no rows.", "الملف لا يحتوي على صفوف."),
    ("The file has more than :max rows.", "عدد صفوف الملف أكبر من :max."),
    ("Choose the column for :label.", "اختر عمود :label."),
    (
        "Choose at least one column to import.",
        "اختر عموداً واحداً على الأقل لاستيراده.",
    ),
    (
        "Your import has started. You'll get a notification when it's done.",
        "بدأ الاستيراد. سيصلك إشعار عند انتهائه.",
    ),
    ("Import completed", "اكتمل الاستيراد"),
    ("All :count rows were imported.", "تم استيراد جميع الصفوف (:count)."),
    ("None of the :total rows were imported.", "لم يُستورد أي صف من :total."),
    (
        ":successful of :total rows were imported; :failed failed.",
        "تم استيراد :successful من أصل :total، وفشل :failed.",
    ),
    ("View records", "عرض السجلات"),
    ("Download failed rows", "تنزيل الصفوف الفاشلة"),
    ("Error", "الخطأ"),
    (
        "Your export has started. You'll get a notification when it's ready to download.",
        "بدأ التصدير. سيصلك إشعار عندما يصبح جاهزاً للتنزيل.",
    ),
    ("Export completed", "اكتمل التصدير"),
    (
        "Your export of :count rows is ready.",
        "ملف التصدير جاهز (عدد الصفوف: :count).",
    ),
    ("Download", "تنزيل"),
    ("Mark all as read", "تعليم الكل كمقروء"),
    ("Mark as read", "تعليم كمقروء"),
    ("Mark as unread", "تعليم كغير مقروء"),
    ("Unread", "غير مقروء"),
    ("No notifications", "لا توجد إشعارات"),
    ("Please check again later.", "تحقّق مرة أخرى لاحقًا."),
    ("Load more", "تحميل المزيد"),
    // Rich editor and builder
    ("Formatting", "التنسيق"),
    ("Bold", "عريض"),
    ("Italic", "مائل"),
    ("Underline", "تسطير"),
    ("Strikethrough", "يتوسطه خط"),
    ("Link", "رابط"),
    ("Link address", "عنوان الرابط"),
    ("Heading", "عنوان"),
    ("Subheading", "عنوان فرعي"),
    ("Quote", "اقتباس"),
    ("Bulleted list", "قائمة نقطية"),
    ("Numbered list", "قائمة مرقمة"),
    ("Code block", "كتلة شيفرة"),
    ("Undo", "تراجع"),
    ("Redo", "إعادة"),
    ("Add block", "إضافة كتلة"),
    (
        "This block is not one of the builder's.",
        "هذه الكتلة ليست من كتل هذا المنشئ.",
    ),
    // Editable columns
    ("Saved", "تم الحفظ"),
    ("Choose on or off.", "اختر تشغيل أو إيقاف."),
    ("Enter a number.", "أدخل رقمًا."),
    ("Enter text.", "أدخل نصًا."),
    // Dashboard
    ("View all", "عرض الكل"),
    ("No records yet.", "لا توجد سجلات بعد."),
    ("No data yet.", "لا توجد بيانات بعد."),
    ("Other", "أخرى"),
    // Login and profile
    ("Sign in", "تسجيل الدخول"),
    ("Signing in…", "جارٍ تسجيل الدخول…"),
    ("Sign in to :brand", "تسجيل الدخول إلى :brand"),
    ("Email address", "البريد الإلكتروني"),
    ("Password", "كلمة المرور"),
    ("Remember me", "تذكرني"),
    ("Two-factor authentication", "المصادقة الثنائية"),
    (
        "Enter the code from your authenticator app.",
        "أدخل الرمز من تطبيق المصادقة.",
    ),
    ("Enter one of your recovery codes.", "أدخل أحد رموز الاسترداد."),
    ("Recovery code", "رمز الاسترداد"),
    ("Recovery codes", "رموز الاسترداد"),
    ("Code", "الرمز"),
    ("Verify", "تحقق"),
    ("Verifying…", "جارٍ التحقق…"),
    ("Use a recovery code", "استخدم رمز استرداد"),
    ("Use your authenticator app", "استخدم تطبيق المصادقة"),
    ("The code is invalid.", "الرمز غير صحيح."),
    (
        "Too many attempts. Try again in a minute.",
        "محاولات كثيرة. حاول مرة أخرى بعد دقيقة.",
    ),
    ("Authenticator app", "تطبيق المصادقة"),
    (
        "Ask for a code from an app on your phone when you sign in.",
        "اطلب رمزًا من تطبيق على هاتفك عند تسجيل الدخول.",
    ),
    ("Enabled", "مفعّل"),
    ("Disabled", "معطّل"),
    ("Enable", "تفعيل"),
    ("Disable", "تعطيل"),
    ("QR code", "رمز QR"),
    (
        "Scan the QR code with your authenticator app, or enter this key, then type the code it shows.",
        "امسح رمز QR بتطبيق المصادقة أو أدخل هذا المفتاح، ثم اكتب الرمز الذي يظهره.",
    ),
    (
        "Keep these somewhere safe. Each one signs you in once if you lose your phone. They won’t be shown again.",
        "احفظ هذه الرموز في مكان آمن. كل رمز يسجّل دخولك مرة واحدة إن فقدت هاتفك. لن تظهر مرة أخرى.",
    ),
    (":count recovery codes left.", "رموز الاسترداد المتبقية: :count."),
    ("New recovery codes", "رموز استرداد جديدة"),
    (
        "To turn the app off, enter a code from it or a recovery code.",
        "لتعطيل التطبيق، أدخل رمزًا منه أو رمز استرداد.",
    ),
    ("Authenticator app enabled.", "تم تفعيل تطبيق المصادقة."),
    ("Authenticator app disabled.", "تم تعطيل تطبيق المصادقة."),
    ("New recovery codes generated.", "تم إنشاء رموز استرداد جديدة."),
    ("Set up an authenticator app to continue.", "فعّل تطبيق مصادقة للمتابعة."),
    ("Name", "الاسم"),
    (
        "Your name and the email address you sign in with.",
        "اسمك والبريد الإلكتروني الذي تسجّل الدخول به.",
    ),
    (
        "Leave these blank to keep your current password.",
        "اترك هذه الحقول فارغة للإبقاء على كلمة المرور الحالية.",
    ),
    ("Current password", "كلمة المرور الحالية"),
    ("New password", "كلمة المرور الجديدة"),
    ("Confirm new password", "تأكيد كلمة المرور الجديدة"),
    ("Profile saved.", "تم حفظ الملف الشخصي."),
    // Registration, password reset, and email verification
    ("or", "أو"),
    ("contains", "يحتوي على"),
    ("does not contain", "لا يحتوي على"),
    ("starts with", "يبدأ بـ"),
    ("ends with", "ينتهي بـ"),
    ("is", "هو"),
    ("is not", "ليس"),
    ("equals", "يساوي"),
    ("does not equal", "لا يساوي"),
    ("is more than", "أكبر من"),
    ("is at least", "على الأقل"),
    ("is less than", "أقل من"),
    ("is at most", "على الأكثر"),
    ("is on", "في يوم"),
    ("is before", "قبل"),
    ("is after", "بعد"),
    ("is true", "صحيح"),
    ("is false", "خطأ"),
    ("is any of", "أيٌّ من"),
    ("is none of", "ليس أيًّا من"),
    ("is filled", "مُعبّأ"),
    ("is blank", "فارغ"),
    ("No rules yet.", "لا توجد قواعد بعد."),
    ("and", "و"),
    ("Group :number", "المجموعة :number"),
    ("Column", "العمود"),
    ("Remove rule", "إزالة القاعدة"),
    ("Operator", "العامل"),
    ("Add rule", "إضافة قاعدة"),
    ("Add \"or\" group", "إضافة مجموعة \"أو\""),
    ("Apply rules", "تطبيق القواعد"),
    ("Values", "القيم"),
    ("Search :column", "بحث في :column"),
    (":label: 1 rule", ":label: قاعدة واحدة"),
    (":label: :count rules", ":label: :count قواعد"),
    ("create an account", "أنشئ حسابًا"),
    ("Create an account", "إنشاء حساب"),
    ("sign in to your account", "سجّل الدخول إلى حسابك"),
    ("Confirm password", "تأكيد كلمة المرور"),
    ("Sign up", "إنشاء الحساب"),
    ("Signing up…", "جارٍ إنشاء الحساب…"),
    ("Forgot your password?", "نسيت كلمة المرور؟"),
    (
        "Enter your email address and we'll send you a link to choose a new password.",
        "أدخل بريدك الإلكتروني وسنرسل إليك رابطًا لاختيار كلمة مرور جديدة.",
    ),
    ("Back to sign in", "العودة إلى تسجيل الدخول"),
    ("Send reset link", "إرسال رابط إعادة التعيين"),
    ("Sending…", "جارٍ الإرسال…"),
    ("Reset your password", "إعادة تعيين كلمة المرور"),
    ("Reset password", "إعادة تعيين كلمة المرور"),
    (
        "If that email address has an account, we've sent it a link to reset the password.",
        "إذا كان لهذا البريد الإلكتروني حساب، فقد أرسلنا إليه رابطًا لإعادة تعيين كلمة المرور.",
    ),
    (
        "This password reset link is invalid or has expired.",
        "رابط إعادة تعيين كلمة المرور غير صالح أو انتهت صلاحيته.",
    ),
    (
        "Your password has been reset. Sign in with your new password.",
        "تمت إعادة تعيين كلمة المرور. سجّل الدخول بكلمة المرور الجديدة.",
    ),
    ("Verify your email address", "تحقّق من بريدك الإلكتروني"),
    (
        "We've sent a link to :name. Open it to verify your email address.",
        "أرسلنا رابطًا إلى :name. افتحه للتحقق من بريدك الإلكتروني.",
    ),
    (
        "We've sent you a link. Open it to verify your email address.",
        "أرسلنا إليك رابطًا. افتحه للتحقق من بريدك الإلكتروني.",
    ),
    ("Send another link", "إرسال رابط آخر"),
    (
        "We've sent you a new verification link.",
        "أرسلنا إليك رابط تحقق جديدًا.",
    ),
    ("Your email address is verified.", "تم التحقق من بريدك الإلكتروني."),
    ("The current password is incorrect.", "كلمة المرور الحالية غير صحيحة."),
    (
        "The password confirmation does not match.",
        "تأكيد كلمة المرور غير مطابق.",
    ),
    // Notifications
    (":label created.", "تم إنشاء :label."),
    (":label saved.", "تم حفظ :label."),
    (":label deleted.", "تم حذف :label."),
    (":label restored.", "تمت استعادة :label."),
    (":label deleted for good.", "تم حذف :label نهائيًا."),
    ("Deleted :count :label.", "تم حذف :count من :label."),
    ("Attach", "ربط"),
    ("Detach", "فك الربط"),
    ("Attach :label", "ربط :label"),
    ("Detach :label", "فك ربط :label"),
    (
        "Detach :name? The record itself is kept.",
        "فك ربط :name؟ السجل نفسه سيبقى.",
    ),
    ("Search…", "بحث…"),
    (":label attached.", "تم ربط :label."),
    ("Attached :count :label.", "تم ربط :count من :label."),
    (":label detached.", "تم فك ربط :label."),
    ("Detached :count :label.", "تم فك ربط :count من :label."),
    ("Associate", "إسناد"),
    ("Dissociate", "إلغاء الإسناد"),
    ("Associate :label", "إسناد :label"),
    ("Dissociate :label", "إلغاء إسناد :label"),
    (
        "Dissociate :name? The record itself is kept.",
        "إلغاء إسناد :name؟ السجل نفسه سيبقى.",
    ),
    (
        "Dissociate :count records? The records themselves are kept.",
        "إلغاء إسناد :count من السجلات؟ السجلات نفسها ستبقى.",
    ),
    ("Dissociate selected (:count)", "إلغاء إسناد المحدد (:count)"),
    (":label associated.", "تم إسناد :label."),
    ("Associated :count :label.", "تم إسناد :count من :label."),
    (":label dissociated.", "تم إلغاء إسناد :label."),
    ("Dissociated :count :label.", "تم إلغاء إسناد :count من :label."),
    ("Choose at least one record.", "اختر سجلًا واحدًا على الأقل."),
    ("Restored :count :label.", "تمت استعادة :count من :label."),
    ("Deleted :count :label for good.", "تم حذف :count من :label نهائيًا."),
    ("Done.", "تم."),
    // Tenant pages and email codes
    ("The name is required.", "الاسم مطلوب."),
    ("The name is too long.", "الاسم طويل جدًا."),
    (
        "Use lowercase letters, numbers, and dashes.",
        "استخدم حروفًا إنجليزية صغيرة وأرقامًا وشرطات.",
    ),
    ("This slug is already taken.", "هذا المعرّف مستخدم بالفعل."),
    ("Saved.", "تم الحفظ."),
    (
        "Too many codes sent. Try again in a few minutes.",
        "أُرسلت رموز كثيرة. حاول مجددًا بعد بضع دقائق.",
    ),
    ("We sent a code to your email.", "أرسلنا رمزًا إلى بريدك الإلكتروني."),
    ("Email codes enabled.", "تم تفعيل الرموز عبر البريد الإلكتروني."),
    ("Email codes disabled.", "تم تعطيل الرموز عبر البريد الإلكتروني."),
    ("Email codes", "الرموز عبر البريد الإلكتروني"),
    (
        "Ask for a code sent to your email address when you sign in.",
        "اطلب رمزًا يُرسل إلى بريدك الإلكتروني عند تسجيل الدخول.",
    ),
    (
        "To turn email codes on, send yourself a code and enter it.",
        "لتفعيل الرموز عبر البريد، أرسل لنفسك رمزًا ثم أدخله.",
    ),
    (
        "To turn email codes off, send yourself a code and enter it.",
        "لتعطيل الرموز عبر البريد، أرسل لنفسك رمزًا ثم أدخله.",
    ),
    ("Send code", "إرسال رمز"),
    (
        "Enter the code we sent to your email address.",
        "أدخل الرمز الذي أرسلناه إلى بريدك الإلكتروني.",
    ),
    ("Email me a code", "أرسل لي رمزًا بالبريد"),
    ("Send a new code", "إرسال رمز جديد"),
    (":label settings", "إعدادات :label"),
    ("Billing", "الفوترة"),
    ("Register :label", "إنشاء :label"),
    ("You will be its first member.", "ستكون أول عضو فيه."),
    ("Slug", "المعرّف في الرابط"),
    (
        "In its links. Lowercase letters, numbers, and dashes; left empty, it is made from the name.",
        "يظهر في روابطه. حروف إنجليزية صغيرة وأرقام وشرطات؛ وإن تُرك فارغًا يُنشأ من الاسم.",
    ),
    (
        "The name everyone in it sees, and its links.",
        "الاسم الذي يراه كل أعضائه، وروابطه.",
    ),
    // Broadcast notifications
    ("View notifications", "عرض الإشعارات"),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn translations_fall_back_and_fill_placeholders() {
        let mut translations = Translations::default();
        translations.add("ar".into(), [("Products".to_owned(), "المنتجات".to_owned())]);
        assert_eq!(
            translations.get("ar", "Delete selected (:count)", &[("count", "3")]),
            "حذف المحدد (3)"
        );
        assert_eq!(translations.get("ar", "Products", &[]), "المنتجات");
        assert_eq!(
            translations.get("en", "Delete selected (:count)", &[("count", "3")]),
            "Delete selected (3)"
        );
        assert_eq!(translations.get("ar", "Unknown", &[]), "Unknown");
        assert_eq!(
            replace(":count of :counter", &[("count", "1"), ("counter", "9")]),
            "1 of 9"
        );
        assert!(is_rtl("ar-EG") && !is_rtl("en"));
        assert_eq!(translations.get("fr-CA", "Sign in", &[]), "Se connecter");
        assert_eq!(
            translations.get(
                "es",
                "Showing :from to :to of :total results",
                &[("from", "1"), ("to", "10"), ("total", "42")]
            ),
            "Mostrando 1 a 10 de 42 resultados"
        );
    }

    /// Every built-in language translates all of PolyPanel's text, with only its placeholders.
    #[test]
    fn built_in_languages_are_complete() {
        let placeholders = |text: &str| {
            let mut names: Vec<String> = text
                .split(':')
                .skip(1)
                .map(|rest| rest.chars().take_while(char::is_ascii_lowercase).collect())
                .filter(|name: &String| !name.is_empty())
                .collect();
            names.sort();
            names
        };
        let english: Vec<&str> = ARABIC.iter().map(|(english, _)| *english).collect();
        for locale in BUILT_IN {
            let table = built_in(locale);
            let keys: Vec<&str> = table.iter().map(|(english, _)| *english).collect();
            assert_eq!(keys, english, "{locale} has different text from Arabic");
            for (english, translated) in table {
                assert!(!translated.is_empty(), "{locale}: {english}");
                // A translation may leave a placeholder out (Arabic says "this record"), never add one.
                let known = placeholders(english);
                assert!(
                    placeholders(translated).iter().all(|name| known.contains(name)),
                    "{locale}: {english}"
                );
            }
        }
    }
}
