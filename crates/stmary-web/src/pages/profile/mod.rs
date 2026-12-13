//! Profile page (plan §7 `/profile` row): own-profile edit (photo → 280×280
//! @0.75 JPEG base64 via the sanctioned shim `compressImage` + the live
//! editable field set `ownPhone` / `address`; save via `setDoc` merge +
//! the legacy secondary-doc sync), `?userId=` view-others for staff roles
//! (read-only + reveal/copy tempPassword — AdminDashboard parity), and the
//! JSON export `{exportedAt, exportedBy, profile, inbox, points_log}` →
//! `my-data_<name>_<date>.json` (browser blob download).
//!
//! Split: `mod.rs` (dispatcher + shared helpers), `own.rs` (edit + export),
//! `view.rs` (staff view-others) — keeps every file ≤400 non-test lines.

mod own;
mod view;

use leptos::prelude::*;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::JsFuture;

use stmary_core::model::group::Group;
use stmary_core::model::user::User;
use stmary_core::roles::{can, Action, Role};

use crate::interop::DocEntry;
use crate::store::auth::AuthStore;
use crate::store::group::GroupStore;
use crate::store::toasts::Toasts;
use crate::ui::empty_state::EmptyState;
use crate::ui::icon::IconName;

/// Arabic role label (live `getRoleName` parity).
pub(crate) fn role_label_ar(role: Option<Role>) -> String {
    role.map(|r| r.label_ar().to_string())
        .unwrap_or_else(|| "مستخدم".into())
}

/// Sanitized export filename token: `[A-Za-z0-9_-]` else `_`.
pub(crate) fn safe_name_token(raw: &str) -> String {
    let mapped: String = raw
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect();
    if mapped.is_empty() {
        "user".into()
    } else {
        mapped
    }
}

/// Downloads a JSON string as a browser file (blob URL + anchor click).
pub(crate) fn download_json(filename: &str, json: &str) -> Result<(), String> {
    let window = web_sys::window().ok_or("لا يوجد نافذة متصفح")?;
    let doc = window.document().ok_or("لا يوجد مستند")?;
    let opts = web_sys::BlobPropertyBag::new();
    opts.set_type("application/json");
    let parts = js_sys::Array::new();
    parts.push(&wasm_bindgen::JsValue::from_str(json));
    let blob = web_sys::Blob::new_with_str_sequence_and_options(&parts.into(), &opts)
        .map_err(|_| "تعذّر إنشاء الملف".to_string())?;
    let url = web_sys::Url::create_object_url_with_blob(&blob)
        .map_err(|_| "تعذّر إنشاء رابط التنزيل".to_string())?;
    let link = doc
        .create_element("a")
        .map_err(|_| "تعذّر إنشاء رابط".to_string())?;
    let anchor = link.clone().dyn_into::<web_sys::HtmlAnchorElement>();
    if let Ok(a) = anchor {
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

/// Clipboard copy (navigator.clipboard.write_text).
pub(crate) async fn copy_to_clipboard(text: &str) -> Result<(), String> {
    let window = web_sys::window().ok_or("لا يوجد نافذة متصفح")?;
    let clipboard = window.navigator().clipboard();
    let promise = clipboard.write_text(text);
    JsFuture::from(promise)
        .await
        .map(|_| ())
        .map_err(|_| "تعذّر النسخ إلى الحافظة".to_string())
}

/// Re-fetches the signed-in user's doc into the auth store (live
/// `reloadUserData` parity after a successful save).
pub(crate) async fn reload_auth_user(auth: AuthStore) {
    let Some(uid) = auth.uid.get_untracked() else {
        return;
    };
    if let Ok(Some(entry)) = crate::interop::get_doc(&format!("users/{uid}")).await {
        if let Ok(mut u) = serde_json::from_value::<User>(entry.data) {
            u.id = Some(uid);
            auth.user.set(Some(u));
        }
    }
}

/// Group display name (non-empty only).
pub(crate) fn group_name(group: Option<&Group>) -> Option<String> {
    group
        .map(|g| g.name.clone().unwrap_or_default())
        .filter(|n| !n.is_empty())
}

/// Group accent color (empty string when unset).
pub(crate) fn group_color(group: Option<&Group>) -> String {
    group
        .map(|g| g.color.clone().unwrap_or_default())
        .filter(|c| !c.is_empty())
        .unwrap_or_default()
}

/// The export payload (plan §7 shape verbatim).
pub(crate) fn build_export(
    exported_at: String,
    exported_by: &str,
    profile: Option<DocEntry>,
    inbox: &[DocEntry],
    points_log: &[DocEntry],
) -> serde_json::Value {
    fn spread(e: &DocEntry) -> serde_json::Value {
        let mut v = e.data.clone();
        if let Some(map) = v.as_object_mut() {
            map.insert("id".into(), serde_json::json!(e.id));
        }
        v
    }
    serde_json::json!({
        "exportedAt": exported_at,
        "exportedBy": exported_by,
        "profile": profile.as_ref().map(spread).unwrap_or_else(|| serde_json::json!({})),
        "inbox": inbox.iter().map(spread).collect::<Vec<_>>(),
        "points_log": points_log.iter().map(spread).collect::<Vec<_>>(),
    })
}

/// Toast shortcut for clipboard copy flows (shared by view.rs).
pub(crate) fn spawn_copy_toast(toasts: Toasts, text: String) {
    leptos::task::spawn_local(async move {
        match copy_to_clipboard(&text).await {
            Ok(()) => toasts.success("تم نسخ كلمة المرور المؤقتة"),
            Err(e) => toasts.error(e),
        }
    });
}

#[component]
pub fn Profile(user_id: Option<String>) -> impl IntoView {
    let auth: AuthStore = expect_context();
    let groups: GroupStore = expect_context();
    let me = auth.user.get_untracked();
    let my_role = me.as_ref().and_then(|u| u.role);
    let my_id = me.as_ref().and_then(|u| u.id.clone()).unwrap_or_default();
    // Staff viewing someone else (`?userId=`), otherwise own profile.
    let viewing_other = user_id
        .as_deref()
        .map(|id| !id.trim().is_empty() && id != my_id)
        .unwrap_or(false)
        && my_role
            .map(|r| can(r, Action::ViewOthersProfile))
            .unwrap_or(false);

    if viewing_other {
        let uid = user_id.unwrap_or_default();
        return view! { <view::ViewProfile uid=uid groups=groups/> }.into_any();
    }
    let Some(me) = me else {
        return view! {
            <EmptyState icon=IconName::User hint="سجّل الدخول أولاً لعرض بياناتك."/>
        }
        .into_any();
    };
    view! { <own::OwnProfile me=me auth=auth groups=groups/> }.into_any()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn safe_name_token_sanitizes() {
        assert_eq!(safe_name_token("mina"), "mina");
        assert_eq!(safe_name_token("p_mina-x"), "p_mina-x");
        // "يوسف فايز" = 4 + space + 4 = 9 chars → 9 underscores.
        assert_eq!(safe_name_token("يوسف فايز"), "_________");
        assert_eq!(safe_name_token("a b"), "a_b");
        assert_eq!(safe_name_token(""), "user");
        // "!!" maps to underscores (NOT empty) — live replace parity.
        assert_eq!(safe_name_token("!!"), "__");
    }

    #[test]
    fn export_payload_shape() {
        let profile = DocEntry {
            id: "u1".into(),
            data: serde_json::json!({ "fullName": "يوسف" }),
        };
        let inbox = vec![DocEntry {
            id: "i1".into(),
            data: serde_json::json!({ "title": "إشعار" }),
        }];
        let payload = build_export(
            "2026-01-04T09:00:00Z".into(),
            "يوسف",
            Some(profile),
            &inbox,
            &[],
        );
        assert_eq!(payload["exportedBy"], "يوسف");
        assert_eq!(payload["exportedAt"], "2026-01-04T09:00:00Z");
        assert_eq!(payload["profile"]["id"], "u1");
        assert_eq!(payload["profile"]["fullName"], "يوسف");
        assert_eq!(payload["inbox"][0]["id"], "i1");
        assert_eq!(payload["inbox"][0]["title"], "إشعار");
        assert!(payload["points_log"].as_array().is_some_and(Vec::is_empty));
    }

    #[test]
    fn role_labels() {
        assert_eq!(role_label_ar(Some(Role::Deacon)), "شماس");
        assert_eq!(role_label_ar(None), "مستخدم");
    }
}
