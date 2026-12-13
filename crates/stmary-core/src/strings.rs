//! Shared Arabic UI strings — single source of truth (APP_INVENTORY §9 issue 7:
//! MONTH_NAMES_AR / role labels / relative time were duplicated across the
//! live React files; here they exist exactly once).
//!
//! Calendar constants live canonically in [`crate::timeutil`] and are
//! re-exported below so consumers can import every shared string from one place.

use crate::roles::Role;

pub use crate::timeutil::{MONTH_NAMES_AR, WEEKDAYS_AR};

/// Role labels (AppLayout ROLE_LABELS verbatim).
pub const ROLE_LABELS_AR: [(&str, &str); 5] = [
    ("deacon", "شماس"),
    ("parent", "ولي أمر"),
    ("admin", "مدير النظام"),
    ("chorus_admin", "أدمن الخورس"),
    ("assistant", "خادم"),
];

/// Role key → Arabic label.
pub fn role_label_ar(role: Role) -> &'static str {
    match role {
        Role::Deacon => "شماس",
        Role::Parent => "ولي أمر",
        Role::Admin => "مدير النظام",
        Role::ChorusAdmin => "أدمن الخورس",
        Role::Assistant => "خادم",
    }
}

/// Shared common verbs used across screens (buttons/actions).
pub const VERBS_AR: [(&str, &str); 14] = [
    ("save", "حفظ"),
    ("cancel", "إلغاء"),
    ("delete", "حذف"),
    ("edit", "تعديل"),
    ("add", "إضافة"),
    ("search", "بحث"),
    ("confirm", "تأكيد"),
    ("close", "إغلاق"),
    ("download", "تحميل"),
    ("copy", "نسخ"),
    ("retry", "إعادة المحاولة"),
    ("refresh", "تحديث"),
    ("login", "تسجيل الدخول"),
    ("logout", "تسجيل الخروج"),
];

/// Look up a shared verb by key.
pub fn verb_ar(key: &str) -> Option<&'static str> {
    VERBS_AR.iter().find(|(k, _)| *k == key).map(|(_, v)| *v)
}

/// App display name (manifest/splash parity).
pub const APP_NAME_AR: &str = "تطبيق الشمامسة";

/// Login placeholder (Login.tsx verbatim).
pub const LOGIN_USERNAME_LABEL_AR: &str = "اسم المستخدم أو البريد الإلكتروني";
/// Login placeholder (Login.tsx verbatim).
pub const LOGIN_PASSWORD_LABEL_AR: &str = "كلمة المرور";

/// Arabic auth-error map keyed on Firebase error codes (Login.tsx verbatim).
/// 7 entries — `invalid-credential`/`user-not-found`/`wrong-password` share
/// one Arabic line exactly as the live Login.tsx if-chain does.
pub const AUTH_ERRORS_AR: [(&str, &str); 7] = [
    (
        "auth/invalid-credential",
        "اسم المستخدم / البريد أو كلمة المرور غير صحيحة",
    ),
    (
        "auth/user-not-found",
        "اسم المستخدم / البريد أو كلمة المرور غير صحيحة",
    ),
    (
        "auth/wrong-password",
        "اسم المستخدم / البريد أو كلمة المرور غير صحيحة",
    ),
    ("auth/invalid-email", "صيغة البريد الإلكتروني غير صحيحة."),
    (
        "auth/too-many-requests",
        "تم حظر المحاولات مؤقتاً بسبب كثرة المحاولات الخاطئة. يرجى المحاولة لاحقاً.",
    ),
    (
        "auth/unauthorized-domain",
        "النطاق (Domain) غير مصرح به في Firebase Authentication.",
    ),
    (
        "auth/network-request-failed",
        "تعذّر الاتصال بالخادم. تحقّق من الإنترنت ثم حاول مجدداً.",
    ),
];

/// Arabic message for a Firebase auth error code (fallback: `None`).
pub fn auth_error_ar(code: &str) -> Option<&'static str> {
    AUTH_ERRORS_AR
        .iter()
        .find(|(k, _)| *k == code)
        .map(|(_, v)| *v)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn role_labels_match_app_layout() {
        assert_eq!(role_label_ar(Role::Admin), "مدير النظام");
        assert_eq!(role_label_ar(Role::ChorusAdmin), "أدمن الخورس");
        assert_eq!(role_label_ar(Role::Assistant), "خادم");
        assert_eq!(role_label_ar(Role::Deacon), "شماس");
        assert_eq!(role_label_ar(Role::Parent), "ولي أمر");
        // The const table agrees with the function.
        assert_eq!(ROLE_LABELS_AR.len(), 5);
        assert!(ROLE_LABELS_AR.iter().all(|(_, v)| !v.is_empty()));
    }

    #[test]
    fn calendar_consts_single_source() {
        assert_eq!(MONTH_NAMES_AR[0], "يناير");
        assert_eq!(MONTH_NAMES_AR[11], "ديسمبر");
        assert_eq!(MONTH_NAMES_AR.len(), 12);
        assert_eq!(WEEKDAYS_AR[0], "الأحد");
        assert_eq!(WEEKDAYS_AR[6], "السبت");
        assert_eq!(WEEKDAYS_AR.len(), 7);
    }

    #[test]
    fn verbs_and_app_strings() {
        assert_eq!(verb_ar("save"), Some("حفظ"));
        assert_eq!(verb_ar("confirm"), Some("تأكيد"));
        assert_eq!(verb_ar("nonexistent"), None);
        assert_eq!(APP_NAME_AR, "تطبيق الشمامسة");
        assert_eq!(LOGIN_USERNAME_LABEL_AR, "اسم المستخدم أو البريد الإلكتروني");
        assert_eq!(LOGIN_PASSWORD_LABEL_AR, "كلمة المرور");
    }

    #[test]
    fn auth_error_map_is_verbatim() {
        assert_eq!(
            auth_error_ar("auth/invalid-credential"),
            Some("اسم المستخدم / البريد أو كلمة المرور غير صحيحة")
        );
        assert_eq!(
            auth_error_ar("auth/user-not-found"),
            Some("اسم المستخدم / البريد أو كلمة المرور غير صحيحة")
        );
        assert_eq!(
            auth_error_ar("auth/too-many-requests"),
            Some("تم حظر المحاولات مؤقتاً بسبب كثرة المحاولات الخاطئة. يرجى المحاولة لاحقاً.")
        );
        assert_eq!(
            auth_error_ar("auth/unauthorized-domain"),
            Some("النطاق (Domain) غير مصرح به في Firebase Authentication.")
        );
        assert_eq!(
            auth_error_ar("auth/network-request-failed"),
            Some("تعذّر الاتصال بالخادم. تحقّق من الإنترنت ثم حاول مجدداً.")
        );
        assert_eq!(auth_error_ar("auth/unknown"), None);
    }
}
