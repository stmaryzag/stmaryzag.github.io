//! Own-profile edit + JSON export (live `Profile.tsx` parity): the header
//! card (avatar → click → shim `compressImage` 280×280 @0.75 JPEG base64,
//! fullName, @username, role + khorus chips, the admin's managed-khorus
//! chips), the live editable form (`ownPhone` / `address` — the live app's
//! exact field set), save = `setDoc` merge on `users/{uid}` + the legacy
//! secondary-doc sync (`users/{docId}` when the users-doc id differs from
//! the Auth uid) + auth-store reload + Arabic toast, and the JSON export
//! card (`{exportedAt, exportedBy, profile, inbox, points_log}` →
//! `my-data_<name>_<date>.json` browser blob download — own data only).

use leptos::prelude::*;

use stmary_core::model::user::User;

use super::{
    build_export, download_json, group_color, group_name, reload_auth_user, role_label_ar,
    safe_name_token,
};
use crate::interop;
use crate::store::auth::AuthStore;
use crate::store::group::GroupStore;
use crate::store::toasts::Toasts;
use crate::ui::avatar::{Avatar, AvatarSize};
use crate::ui::badge::{Badge, BadgeTone};
use crate::ui::button::{Button, ButtonVariant};
use crate::ui::file_upload::compress_picked;
use crate::ui::icon::{Icon, IconName};

/// Export filename (live shape): `my-data_<safe>_<YYYY-MM-DD>.json` where
/// `<safe>` is the sanitized `username || id || 'user'` token.
pub(crate) fn export_filename(name_token: &str, today_iso: &str) -> String {
    let day = today_iso.get(..10).unwrap_or(today_iso);
    format!("my-data_{}_{day}.json", safe_name_token(name_token))
}

#[component]
pub fn OwnProfile(me: User, auth: AuthStore, groups: GroupStore) -> impl IntoView {
    let toasts: Toasts = expect_context();

    let name = me.full_name.clone().unwrap_or_else(|| "مستخدم".into());
    let username = me.username.clone().unwrap_or_default();
    let role = me.role;
    // The Auth uid drives the primary write; the users-doc id may differ
    // (legacy migration accounts) and is synced secondarily.
    let uid = auth
        .uid
        .get_untracked()
        .or_else(|| me.id.clone())
        .unwrap_or_default();
    let doc_id = me.id.clone().unwrap_or_default();
    let group = groups.find_untracked(me.group_id.as_deref().unwrap_or_default());
    let group_chip = group_name(group.as_ref());
    let group_accent = group_color(group.as_ref());
    let managed = me.admin_of_group_ids.clone().unwrap_or_default();

    let phone: RwSignal<String> = RwSignal::new(me.own_phone.clone().unwrap_or_default());
    let address: RwSignal<String> = RwSignal::new(me.address.clone().unwrap_or_default());
    let photo: RwSignal<String> = RwSignal::new(me.photo_url.clone().unwrap_or_default());
    let avatar_name_src = name.clone();
    let compressing: RwSignal<bool> = RwSignal::new(false);
    let saving: RwSignal<bool> = RwSignal::new(false);
    let downloading: RwSignal<bool> = RwSignal::new(false);

    // Save (live handleUpdate minus the Firebase-Auth password change — the
    // shim has no updatePassword; see the stage report's remainder list).
    let save_doc_id = doc_id.clone();
    let save = move |_: leptos::ev::MouseEvent| {
        if saving.get() {
            return;
        }
        saving.set(true);
        let fields = serde_json::json!({
            "ownPhone": phone.get().trim(),
            "address": address.get().trim(),
            "photoUrl": photo.get(),
        });
        let uid2 = uid.clone();
        let doc_id2 = save_doc_id.clone();
        let auth2 = auth;
        leptos::task::spawn_local(async move {
            let primary = interop::set_doc(&format!("users/{uid2}"), fields.clone(), true).await;
            // Legacy secondary-doc sync (non-fatal, live parity).
            if primary.is_ok() && !doc_id2.is_empty() && doc_id2 != uid2 {
                let _ = interop::set_doc(&format!("users/{doc_id2}"), fields, true).await;
            }
            match primary {
                Ok(()) => {
                    reload_auth_user(auth2).await;
                    toasts.success("تم تحديث البيانات بنجاح");
                }
                Err(e) => toasts.error(format!("حدث خطأ أثناء حفظ التعديلات: {}", e.arabic())),
            }
            saving.set(false);
        });
    };

    // Download my data (live handleDownloadMyData: profile + own inbox +
    // own points_log only).
    let username_for_export = username.clone();
    let download = move |_: leptos::ev::MouseEvent| {
        if downloading.get() || doc_id.is_empty() {
            return;
        }
        downloading.set(true);
        let doc_id2 = doc_id.clone();
        let exported_by = me.full_name.clone().unwrap_or_default();
        let token_src = if username_for_export.is_empty() {
            doc_id2.clone()
        } else {
            username_for_export.clone()
        };
        leptos::task::spawn_local(async move {
            let profile = interop::get_doc(&format!("users/{doc_id2}"))
                .await
                .ok()
                .flatten();
            let inbox = interop::get(
                "notifications_inbox",
                serde_json::json!({ "wheres": [["userId", "==", doc_id2.clone()]] }),
            )
            .await
            .unwrap_or_default();
            let points = interop::get(
                "points_log",
                serde_json::json!({ "wheres": [["deaconId", "==", doc_id2]] }),
            )
            .await
            .unwrap_or_default();
            let now = interop::now_iso();
            let payload = build_export(now.clone(), &exported_by, profile, &inbox, &points);
            let filename = export_filename(&token_src, &now);
            let json = serde_json::to_string_pretty(&payload).unwrap_or_default();
            match download_json(&filename, &json) {
                Ok(()) => toasts.success("تم تنزيل بياناتك بنجاح"),
                Err(e) => toasts.error(e),
            }
            downloading.set(false);
        });
    };

    view! {
        <div class="prof-page">
            // ---- header card: editable avatar + identity chips ----
            <div class="card prof-header">
                <label class="prof-avatar-wrap" title="تغيير الصورة الشخصية">
                    {move || {
                        let p = photo.get();
                        let color = group_accent.clone();
                        let avatar_name = avatar_name_src.clone();
                        view! {
                            <Avatar name=avatar_name photo=p color=color
                                size=AvatarSize::Lg/>
                            <span class="prof-avatar-overlay" aria-hidden="true">
                                <Icon name=IconName::Camera size=24/>
                            </span>
                        }
                    }}
                    <input
                        class="prof-input-hidden"
                        type="file"
                        accept="image/*"
                        aria-label="تغيير الصورة الشخصية"
                        on:change=move |ev| {
                            let file = event_target::<web_sys::HtmlInputElement>(&ev)
                                .files()
                                .and_then(|list| list.item(0));
                            if let Some(file) = file {
                                compressing.set(true);
                                compress_picked(file, 280, 0.75, move |res| {
                                    compressing.set(false);
                                    match res {
                                        Ok(url) => photo.set(url),
                                        Err(msg) => toasts.error(msg),
                                    }
                                });
                            }
                        }
                    />
                </label>
                {move || compressing.get().then(|| view! {
                    <span class="prof-uploading">"جاري ضغط الصورة…"</span>
                })}
                <span class="prof-change-photo">"تغيير الصورة الشخصية"</span>
                <h2 class="prof-name">{name.clone()}</h2>
                <p class="att-sub ltr-token" dir="ltr">{format!("@{username}")}</p>
                <div class="hero-chips">
                    <Badge tone=BadgeTone::Info>{role_label_ar(role)}</Badge>
                    {group_chip.clone().map(|g| view! {
                        <Badge tone=BadgeTone::Neutral dot=false>{g}</Badge>
                    })}
                </div>
                {(!managed.is_empty()).then(|| view! {
                    <div class="prof-managed">
                        <span class="req-label">{format!("الخوارس التي تديرها ({})", managed.len())}</span>
                        <div class="hero-chips">
                            {managed.iter().filter_map(|gid| {
                                let g = groups.find_untracked(gid);
                                group_name(g.as_ref()).map(|n| view! {
                                    <Badge tone=BadgeTone::Neutral dot=false>{n}</Badge>
                                })
                            }).collect_view()}
                        </div>
                    </div>
                })}
            </div>
            // ---- the live editable form ----
            <div class="card prof-form">
                <div class="dd-card-head">
                    <h3>"تعديل البيانات الشخصية"</h3>
                    <Icon name=IconName::User size=18/>
                </div>
                <label class="prof-field">
                    <span class="req-label">"رقم الهاتف"</span>
                    <input
                        class="input ltr-token"
                        type="tel"
                        dir="ltr"
                        placeholder="01xxxxxxxxx"
                        prop:value=move || phone.get()
                        on:input=move |ev| phone.set(event_target_value(&ev))
                    />
                </label>
                <label class="prof-field">
                    <span class="req-label">"العنوان"</span>
                    <input
                        class="input"
                        type="text"
                        placeholder="العنوان (حي / شارع / مدينة)"
                        prop:value=move || address.get()
                        on:input=move |ev| address.set(event_target_value(&ev))
                    />
                </label>
                <Button variant=ButtonVariant::Primary class="prof-save"
                    on_click=Box::new(save)>
                    {move || if saving.get() { "جاري الحفظ…" } else { "حفظ التعديلات" }}
                </Button>
            </div>
            // ---- download my data ----
            <div class="card prof-export">
                <div class="dd-card-head">
                    <h3>"تنزيل بياناتي"</h3>
                    <Icon name=IconName::Download size=18/>
                </div>
                <p class="att-sub">
                    "يمكنك تنزيل نسخة JSON من بياناتك الشخصية الكاملة (ملفك الشخصي + سجل الإشعارات + سجل النقاط). يتم تخزين الملف على جهازك فقط."
                </p>
                <Button variant=ButtonVariant::Soft class="prof-download"
                    on_click=Box::new(download)>
                    {move || if downloading.get() { "جاري التنزيل…" } else { "تنزيل بياناتي (JSON)" }}
                </Button>
            </div>
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn export_filename_shape() {
        // Plan §7 binding shape: `my-data_<name>_<date>.json` (underscores).
        assert_eq!(
            export_filename("mina", "2026-01-04T09:00:00Z"),
            "my-data_mina_2026-01-04.json"
        );
        // Arabic name → sanitized to underscores (live replace parity).
        assert_eq!(
            export_filename("يوسف", "2026-01-04"),
            "my-data______2026-01-04.json"
        );
        // Short dates survive without the time part.
        assert_eq!(
            export_filename("user", "2026-01-04"),
            "my-data_user_2026-01-04.json"
        );
    }
}
