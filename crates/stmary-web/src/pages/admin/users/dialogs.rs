//! ManageUsers dialogs — the add-user form (one click = ready credentials:
//! role select, khorus select, deacon-parent link select, username suggest,
//! readable random password, uniqueness check BEFORE Auth, secondary-app
//! creation, auto-parent for deacons) and the edit-user form (full live
//! field set + khorus transfer that moves the linked parent).

use leptos::prelude::*;

use stmary_core::model::user::User;
use stmary_core::passwords::random_password_10;
use stmary_core::roles::Role;

use crate::interop;
use crate::store::group::{GroupStore, DEFAULT_GROUP_ID};
use crate::store::toasts::Toasts;
use crate::ui::select::Select;

use super::super::{entropy_u64, role_from_key, role_key, role_options};
use super::parent_gen::create_and_link_parent_account;
use super::state::{ensure_parent_group_id, is_username_taken, UsersState};

/// Live `suggestUsername`: ASCII alnum of the name; else `deacon<now%1e6>`.
fn suggest_username(full_name: &str) -> String {
    suggest_username_at(full_name, crate::platform::now_epoch_ms_i64())
}

/// [`suggest_username`] with an injected clock (host-testable).
fn suggest_username_at(full_name: &str, now_ms: i64) -> String {
    let ascii: String = full_name
        .trim()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect::<String>()
        .to_lowercase();
    if !ascii.is_empty() {
        return ascii;
    }
    format!("deacon{}", now_ms.rem_euclid(1_000_000))
}

/// Auth error → Arabic (live ManageUsers if-chain verbatim).
fn auth_error_ar(code: &str) -> Option<&'static str> {
    match code {
        "auth/email-already-in-use" => Some("اسم المستخدم هذا مسجل بالفعل في نظام المصادقة"),
        "auth/weak-password" => Some("كلمة المرور يجب أن تكون 6 أحرف أو أرقام على الأقل"),
        "auth/invalid-email" => {
            Some("صيغة اسم المستخدم غير صالحة — استخدم حروف إنجليزية وأرقام فقط")
        }
        _ => None,
    }
}

/// The add-user dialog (Modal). Auth-first creation: if signUpSecondary
/// fails, NO Firestore doc is written (live requirement #5).
#[component]
pub(crate) fn AddUserDialog(
    open: RwSignal<bool>,
    state: UsersState,
    groups: GroupStore,
    toasts: Toasts,
) -> impl IntoView {
    let full_name: RwSignal<String> = RwSignal::new(String::new());
    let username: RwSignal<String> = RwSignal::new(String::new());
    let password: RwSignal<String> = RwSignal::new(String::new());
    let role: RwSignal<String> = RwSignal::new("deacon".into());
    let parent_of: RwSignal<String> = RwSignal::new(String::new());
    let target_gid: RwSignal<String> = RwSignal::new(String::new());
    let busy: RwSignal<bool> = RwSignal::new(false);
    let error: RwSignal<String> = RwSignal::new(String::new());

    // When opened: default the target khorus to the active one (kept if the
    // operator already picked one — live parity).
    Effect::new(move |prev: Option<bool>| {
        if open.get() && prev != Some(true) && target_gid.get_untracked().is_empty() {
            target_gid.set(state.active_gid.get_untracked());
        }
        open.get()
    });

    let suggest = move |_: leptos::ev::MouseEvent| username.set(suggest_username(&full_name.get()));
    let gen_pass = move |_: leptos::ev::MouseEvent| password.set(random_password_10(entropy_u64()));

    let submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        if busy.get() {
            return;
        }
        error.set(String::new());
        let clean = username.get().trim().to_string();
        let fname = full_name.get().trim().to_string();
        let pass = password.get().trim().to_string();
        if clean.is_empty() || pass.is_empty() || fname.is_empty() {
            error.set("أكمل الاسم واسم الدخول وكلمة المرور أولاً.".into());
            return;
        }
        busy.set(true);
        let role = role_from_key(&role.get()).unwrap_or(Role::Deacon);
        let target = {
            let t = target_gid.get();
            if t.is_empty() {
                state.active_gid.get_untracked()
            } else {
                t
            }
        };
        let parent_of_deacon = parent_of.get();
        let st = state;
        let toasts = toasts;
        leptos::task::spawn_local(async move {
            // 1) client-side username uniqueness across ALL groups.
            if is_username_taken(&clean).await {
                error.set(format!(
                    "اسم المستخدم \"{clean}\" مستخدم بالفعل في خورس آخر. يرجى اختيار اسم مستخدم مختلف."
                ));
                busy.set(false);
                return;
            }
            // 2) Auth FIRST (secondary app) — no Firestore doc on failure.
            let email = format!("{clean}@deacons-app.local");
            let ident = match interop::sign_up_secondary(&email, &pass).await {
                Ok(i) => i,
                Err(e) => {
                    error.set(
                        auth_error_ar(&e.code)
                            .map(str::to_string)
                            .unwrap_or_else(|| e.arabic()),
                    );
                    busy.set(false);
                    return;
                }
            };
            // 3) the Firestore user doc (live field set verbatim).
            let now = interop::now_iso();
            let doc = serde_json::json!({
                "username": clean,
                "role": role_key(role),
                "fullName": fname,
                "createdAt": now,
                "photoUrl": "",
                "ownPhone": "",
                "parentPhone": "",
                "dadPhone": "",
                "momPhone": "",
                "address": "",
                "grade": "",
                "areaId": "",
                "teamId": "",
                "assignedAssistantId": "",
                "parentOfDeaconId": if role == Role::Parent { parent_of_deacon } else { String::new() },
                "tempPassword": pass,
                "groupId": target,
            });
            if let Err(e) = interop::set_doc(&format!("users/{}", ident.uid), doc, false).await {
                error.set(e.arabic());
                busy.set(false);
                return;
            }
            // 4) deacon ⇒ auto-create the linked parent in the same khorus.
            if role == Role::Deacon {
                let deacon = User {
                    id: Some(ident.uid.clone()),
                    username: Some(clean.clone()),
                    role: Some(Role::Deacon),
                    full_name: Some(fname.clone()),
                    temp_password: Some(pass.clone()),
                    group_id: Some(target.clone()),
                    ..User::default()
                };
                let merged = st.merged(true);
                if let Ok(res) = create_and_link_parent_account(&deacon, &merged).await {
                    ensure_parent_group_id(&res.parent_username, &target).await;
                }
            }
            toasts.success(format!(
                "تم إنشاء حساب {fname} بنجاح كـ {}",
                role.label_ar()
            ));
            full_name.set(String::new());
            username.set(String::new());
            password.set(String::new());
            parent_of.set(String::new());
            busy.set(false);
            open.set(false);
        });
    };

    view! {
        <crate::ui::modal::Modal open=open title="إضافة مستخدم جديد".to_string()>
            <form class="mu-form" on:submit=submit>
                {move || {
                    let err = error.get();
                    (!err.is_empty()).then(|| view! {
                        <p class="login-error" role="alert">{err}</p>
                    })
                }}
                <div class="mu-grid">
                    <label class="mu-field">
                        <span>"الاسم الكامل"</span>
                        <input class="input" type="text" placeholder="مثال: بيشوي عماد جرجس"
                            prop:value=move || full_name.get()
                            on:input=move |ev| full_name.set(event_target_value(&ev))/>
                    </label>
                    <label class="mu-field">
                        <span>"اسم الدخول (Username)"</span>
                        <span class="mu-inline">
                            <input class="input ltr-token" dir="ltr" placeholder="bishoy.emad"
                                prop:value=move || username.get()
                                on:input=move |ev| username.set(event_target_value(&ev))/>
                            <button type="button" class="btn btn-soft" title="توليد اسم دخول من الاسم تلقائياً"
                                on:click=suggest>"توليد"</button>
                        </span>
                    </label>
                    <label class="mu-field">
                        <span>"كلمة المرور المبدئية"</span>
                        <span class="mu-inline">
                            <input class="input ltr-token" dir="ltr" placeholder="123456"
                                prop:value=move || password.get()
                                on:input=move |ev| password.set(event_target_value(&ev))/>
                            <button type="button" class="btn btn-soft" title="توليد كلمة مرور قوية تلقائياً"
                                on:click=gen_pass>"توليد"</button>
                        </span>
                    </label>
                    <label class="mu-field">
                        <span>"الدور (Role)"</span>
                        <Select value=role options=role_options() aria_label="الدور"/>
                    </label>
                </div>
                <label class="mu-field">
                    <span class="mu-field-label">"الخورس"</span>
                    <select class="select"
                        prop:value=move || target_gid.get()
                        on:change=move |ev| target_gid.set(event_target_value(&ev))>
                        {move || {
                            let list = assignable_groups(&groups.groups.get_untracked());
                            let current = target_gid.get();
                            list
                                .into_iter()
                                .map(|(v, label)| {
                                    let selected = v == current;
                                    view! { <option value=v selected=selected>{label}</option> }
                                })
                                .collect_view()
                        }}
                    </select>
                    <span class="adm-note">"الحساب يُنشأ في هذا الخورس مباشرة (يمكن تغييره لاحقاً من نافذة التعديل)."</span>
                </label>
                {move || {
                    (role.get() == "parent").then(|| view! {
                        <label class="mu-field mu-parent-link">
                            <span class="mu-field-label">"ربط ولي الأمر بالشماس التابع له (الابن)"</span>
                            <select class="select"
                                prop:value=move || parent_of.get()
                                on:change=move |ev| parent_of.set(event_target_value(&ev))>
                                <option value="">"-- اختر الشماس المرتبط بهذا الحساب --"</option>
                                {deacon_options(&state)}
                            </select>
                        </label>
                    })
                }}
                <div class="confirm-actions">
                    <button type="button" class="btn btn-ghost" on:click=move |_| open.set(false)>"إلغاء"</button>
                    <button type="submit" class="btn btn-primary" disabled=busy>
                        {move || if busy.get() { "جاري الإنشاء…" } else { "حفظ وإنشاء" }}
                    </button>
                </div>
            </form>
        </crate::ui::modal::Modal>
    }
}

/// Assignable khorus options (live `assignableGroups`: active khoruses, main
/// ensured, then ordered by `order` (missing → 999) and Arabic name — so the
/// numbered khoruses come first and `main` (no order) sorts last).
pub(crate) fn assignable_groups(
    groups: &[stmary_core::model::group::Group],
) -> Vec<(String, String)> {
    let mut list: Vec<stmary_core::model::group::Group> = groups
        .iter()
        .filter(|g| g.active.unwrap_or(true))
        .cloned()
        .collect();
    if !list
        .iter()
        .any(|g| g.id.as_deref() == Some(DEFAULT_GROUP_ID))
    {
        list.push(stmary_core::model::group::Group {
            id: Some(DEFAULT_GROUP_ID.into()),
            name: Some("الخورس الرئيسي".into()),
            active: Some(true),
            ..stmary_core::model::group::Group::default()
        });
    }
    list.sort_by_key(|g| (g.order.unwrap_or(999), g.name.clone().unwrap_or_default()));
    list.into_iter()
        .map(|g| {
            (
                g.id.unwrap_or_default(),
                g.name.unwrap_or_else(|| "خورس".into()),
            )
        })
        .collect()
}

/// Deacon options (`fullName (@username)`).
pub(crate) fn deacon_options(state: &UsersState) -> Vec<(String, String)> {
    state
        .merged(true)
        .into_iter()
        .filter(|u| u.role == Some(Role::Deacon))
        .map(|d| {
            let name = d.full_name.clone().unwrap_or_default();
            let uname = d.username.clone().unwrap_or_default();
            (
                d.id.clone().unwrap_or_default(),
                format!("{name} (@{uname})"),
            )
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use stmary_core::model::group::Group;

    #[test]
    fn assignable_groups_ensures_main() {
        // Active khorus + synthetic main fallback when main is missing.
        let groups = vec![Group {
            id: Some("chorus_11".into()),
            name: Some("الخورس الحادي عشر".into()),
            active: Some(true),
            ..Group::default()
        }];
        let opts = assignable_groups(&groups);
        assert_eq!(opts.len(), 2);
        assert_eq!(opts[0].0, "chorus_11");
        assert_eq!(opts[1].0, "main");
        assert_eq!(opts[1].1, "الخورس الرئيسي");
        // Inactive khoruses are not assignable.
        let inactive = vec![Group {
            id: Some("old".into()),
            active: Some(false),
            ..Group::default()
        }];
        let opts2 = assignable_groups(&inactive);
        assert_eq!(opts2.len(), 1); // main only
        assert_eq!(opts2[0].0, "main");
    }

    #[test]
    fn suggest_username_ascii_and_fallback() {
        // Injected clock — deterministic fallback on the host target.
        assert_eq!(suggest_username_at("Bishoy Emad", 0), "bishoyemad");
        assert_eq!(suggest_username_at("", 1_767_225_600_123), "deacon600123");
    }

    #[test]
    fn auth_error_map_live_messages() {
        assert_eq!(
            auth_error_ar("auth/email-already-in-use"),
            Some("اسم المستخدم هذا مسجل بالفعل في نظام المصادقة")
        );
        assert_eq!(
            auth_error_ar("auth/weak-password"),
            Some("كلمة المرور يجب أن تكون 6 أحرف أو أرقام على الأقل")
        );
        assert_eq!(auth_error_ar("auth/other"), None);
    }
}
