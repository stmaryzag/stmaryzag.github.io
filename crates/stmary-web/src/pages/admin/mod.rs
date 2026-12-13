//! D1b admin management pages (plan §7): `/admin/users` (`users.rs` +
//! `users/` sub-files), `/admin/requests` (`requests.rs` + `requests/`),
//! `/admin/subscriptions` (`subscriptions.rs` + `subscriptions/`) and
//! `/admin/points` (`points.rs` + `points/`). Shared plumbing: the staff
//! guard (AdminRoute parity: forbidden view + one redirect toast), web
//! entropy for the core password generators, the CSV blob downloader, the
//! WhatsApp deep-link opener and the role option list used by every
//! user-editing select.

pub mod activities;
pub mod afetqad;
pub mod areas;
pub mod attendance;
pub mod competitions;
pub mod groups;
pub mod hall_of_fame;
pub mod levels;
pub mod notifications;
pub mod points;
pub mod reports;
pub mod requests;
pub mod subscriptions;
pub mod teams;
pub mod users;

use std::sync::Arc;

use leptos::prelude::*;
use wasm_bindgen::JsCast;

use stmary_core::model::user::User;
use stmary_core::roles::Role;

use crate::router::RouterCtx;
use crate::store::auth::AuthStore;
use crate::store::toasts::Toasts;
use crate::ui::empty_state::EmptyState;
use crate::ui::icon::IconName;

/// ConfirmFn alias re-export (used across the four pages).
pub(crate) type Confirm = Arc<dyn Fn(leptos::ev::MouseEvent) + Send + Sync>;

/// The signed-in user, IF the role may enter the admin area (plan §4
/// AdminRoute: admin | assistant | chorus_admin).
pub(crate) fn staff_user(auth: &AuthStore) -> Option<User> {
    auth.user
        .get_untracked()
        .filter(|u| crate::router::admin_access(Some(u)))
}

/// Forbidden view for a non-staff visitor.
pub(crate) fn forbidden() -> AnyView {
    view! {
        <div class="admin-forbidden">
            <EmptyState
                icon=IconName::Shield
                hint="هذه الصفحة مخصصة للمدراء والخدام — لا يمكنك الوصول إليها."
            />
        </div>
    }
    .into_any()
}

/// One-shot forbidden gate used at page mount: shows the card AND fires the
/// Arabic toast + `/` redirect exactly once (live AdminRoute parity).
pub(crate) fn forbidden_once() -> AnyView {
    let router: RouterCtx = expect_context();
    let toasts: Toasts = expect_context();
    let fired: RwSignal<bool> = RwSignal::new(false);
    Effect::new(move |_| {
        if !fired.get() {
            fired.set(true);
            toasts.error("غير مصرح لك بالدخول إلى لوحة الإدارة");
            router.navigate("/");
        }
    });
    forbidden()
}

/// Web entropy for the deterministic core password/username generators —
/// delegated to the platform seam (`Math.random` halves on wasm, a
/// host-safe mix off-wasm so tests never panic).
pub(crate) fn entropy_u64() -> u64 {
    crate::platform::rand_u64()
}

/// Downloads a text file (CSV with BOM / JSON) via a blob URL + anchor
/// click (same pattern as the profile export).
pub(crate) fn download_text_file(filename: &str, mime: &str, text: &str) -> Result<(), String> {
    let window = web_sys::window().ok_or("لا يوجد نافذة متصفح")?;
    let doc = window.document().ok_or("لا يوجد مستند")?;
    let opts = web_sys::BlobPropertyBag::new();
    opts.set_type(mime);
    let parts = js_sys::Array::new();
    parts.push(&wasm_bindgen::JsValue::from_str(text));
    let blob = web_sys::Blob::new_with_str_sequence_and_options(&parts.into(), &opts)
        .map_err(|_| "تعذّر إنشاء الملف".to_string())?;
    let url = web_sys::Url::create_object_url_with_blob(&blob)
        .map_err(|_| "تعذّر إنشاء رابط التنزيل".to_string())?;
    let link = doc
        .create_element("a")
        .map_err(|_| "تعذّر إنشاء رابط".to_string())?;
    if let Ok(a) = link.clone().dyn_into::<web_sys::HtmlAnchorElement>() {
        a.set_href(url.as_str());
        a.set_download(filename);
        a.click();
    }
    if let Some(body) = doc.body() {
        let _ = body.remove_child(&link);
    }
    let _ = web_sys::Url::revoke_object_url(&url);
    Ok(())
}

/// Opens `https://wa.me/<digits>?text=<msg>` in a new tab (an anchor click —
/// no extra web-sys feature needed).
pub(crate) fn open_whatsapp(digits: &str, message: &str) {
    let clean: String = digits.chars().filter(|c| c.is_ascii_digit()).collect();
    if clean.is_empty() {
        return;
    }
    let encoded = js_sys::encode_uri_component(message);
    let url = format!("https://wa.me/{clean}?text={encoded}");
    let window = web_sys::window();
    if let Some(doc) = window.as_ref().and_then(|w| w.document()) {
        if let Ok(link) = doc.create_element("a") {
            if let Ok(a) = link.dyn_into::<web_sys::HtmlAnchorElement>() {
                a.set_href(url.as_str());
                a.set_target("_blank");
                a.set_rel("noreferrer");
                a.click();
            }
        }
    }
}

/// `(role-key, Arabic label)` options for every role select (live order).
pub(crate) fn role_options() -> Vec<(String, String)> {
    [
        (Role::Deacon, "شماس"),
        (Role::Assistant, "خادم"),
        (Role::Parent, "ولي أمر"),
        (Role::Admin, "أدمن (مدير)"),
        (Role::ChorusAdmin, "أدمن خورس"),
    ]
    .into_iter()
    .map(|(r, label)| (role_key(r), label.to_string()))
    .collect()
}

/// Firestore role key of a Role (the exact serde string).
pub(crate) fn role_key(r: Role) -> String {
    match r {
        Role::Deacon => "deacon".into(),
        Role::Parent => "parent".into(),
        Role::Admin => "admin".into(),
        Role::ChorusAdmin => "chorus_admin".into(),
        Role::Assistant => "assistant".into(),
    }
}

/// Role key → Role (select values are the Firestore strings).
pub(crate) fn role_from_key(key: &str) -> Option<Role> {
    match key {
        "deacon" => Some(Role::Deacon),
        "parent" => Some(Role::Parent),
        "admin" => Some(Role::Admin),
        "chorus_admin" => Some(Role::ChorusAdmin),
        "assistant" => Some(Role::Assistant),
        _ => None,
    }
}

/// Clipboard copy of a value with an Arabic toast on failure.
pub(crate) async fn copy_value(text: &str, label: &str, toasts: Toasts) -> bool {
    match crate::pages::profile::copy_to_clipboard(text).await {
        Ok(()) => true,
        Err(_) => {
            toasts.error(format!("تعذّر نسخ {label}."));
            false
        }
    }
}

/// today "YYYY-MM-DD" via the JS clock (the web layer's only date source).
pub(crate) fn today_str() -> String {
    let d = js_sys::Date::new_0();
    format!(
        "{:04}-{:02}-{:02}",
        d.get_full_year(),
        d.get_month() + 1,
        d.get_date()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn role_options_cover_all_five_roles() {
        let opts = role_options();
        assert_eq!(opts.len(), 5);
        assert_eq!(opts[0].0, "deacon");
        assert_eq!(opts[4].0, "chorus_admin");
        assert_eq!(opts[2].1, "ولي أمر");
    }

    #[test]
    fn role_key_round_trips() {
        for r in Role::ALL {
            assert_eq!(role_from_key(&role_key(r)), Some(r));
        }
        assert_eq!(role_from_key("nope"), None);
    }

    #[test]
    fn whatsapp_digits_filter() {
        // open_whatsapp's digit filter keeps ASCII digits only.
        let digits: String = "0100-123 45"
            .chars()
            .filter(|c| c.is_ascii_digit())
            .collect();
        assert_eq!(digits, "010012345");
    }
}
