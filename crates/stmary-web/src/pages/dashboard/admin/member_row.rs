//! One members-table row — live AdminDashboard.tsx row parity: member cell
//! (avatar / name / @username / role chip / birthday cake), password cell
//! (reveal + copy), the one-click khorus transfer `<select>`, attendance-today
//! and subscription-paid cells, actions (reset password + edit deep-link).

use std::collections::HashSet;

use leptos::prelude::*;

use stmary_core::model::user::User;
use stmary_core::passwords::random_password_10;
use stmary_core::roles::Role;
use stmary_core::strings::role_label_ar;

use crate::interop;
use crate::pages::profile::copy_to_clipboard;
use crate::router::RouterCtx;
use crate::store::group::GroupStore;
use crate::store::toasts::Toasts;
use crate::ui::avatar::{Avatar, AvatarSize};
use crate::ui::icon::{Icon, IconName};

use super::state::AdminState;
use super::transfer::PendingTransfer;

/// Web entropy for the password generator (two Math.random halves — the
/// injected seed for the deterministic core generator).
pub(super) fn entropy_u64() -> u64 {
    let a = (js_sys::Math::random() * f64::from(u32::MAX)) as u64;
    let b = (js_sys::Math::random() * f64::from(u32::MAX)) as u64;
    (a << 32) | b
}

/// Tracked read: is this member's temp password revealed?
fn row_shown(show_pwd: RwSignal<Vec<String>>, uid: &str) -> bool {
    show_pwd.get().iter().any(|i| i == uid)
}

#[component]
pub fn MemberRow(
    user: User,
    state: AdminState,
    groups: GroupStore,
    toasts: Toasts,
    router: RouterCtx,
    busy_id: RwSignal<Option<String>>,
    pending: RwSignal<Option<PendingTransfer>>,
    confirm_open: RwSignal<bool>,
    show_pwd: RwSignal<Vec<String>>,
    copied_key: RwSignal<Option<String>>,
    present: HashSet<String>,
    paid: HashSet<String>,
    birthday: bool,
) -> impl IntoView {
    let uid = user.id.clone().unwrap_or_default();
    let name = user.full_name.clone().unwrap_or_else(|| "؟".into());
    let username = user.username.clone().unwrap_or_default();
    let role_label = user.role.map(role_label_ar).unwrap_or_default();
    let is_deacon = user.role == Some(Role::Deacon);
    let present_now = present.contains(&uid);
    let paid_now = paid.contains(&uid);
    let has_pwd = user
        .temp_password
        .as_deref()
        .map(|p| !p.is_empty())
        .unwrap_or(false);
    let edit_path = format!("/admin/users?edit={uid}");
    let pwd_uid = uid.clone();
    let title_uid = uid.clone();
    let eye_uid = uid.clone();
    let copy_key = format!("{uid}-pwd");

    // ---- reveal toggle ----
    let toggle_key = {
        let uid = uid.clone();
        move |_: leptos::ev::MouseEvent| {
            let uid = uid.clone();
            show_pwd.update(|v| {
                if let Some(pos) = v.iter().position(|i| i == &uid) {
                    v.remove(pos);
                } else {
                    v.push(uid);
                }
            });
        }
    };

    // ---- copy password ----
    let copy_handler = {
        let label = "كلمة المرور".to_string();
        let key = copy_key.clone();
        let value = user.temp_password.clone().unwrap_or_default();
        move |_: leptos::ev::MouseEvent| {
            let key = key.clone();
            let label = label.clone();
            let value = value.clone();
            leptos::task::spawn_local(async move {
                match copy_to_clipboard(&value).await {
                    Ok(()) => {
                        copied_key.set(Some(key.clone()));
                        let clear = copied_key;
                        let key2 = key;
                        gloo_timers::callback::Timeout::new(1500, move || {
                            if clear.get() == Some(key2) {
                                clear.set(None);
                            }
                        })
                        .forget();
                    }
                    Err(_) => toasts.error(format!("تعذّر نسخ {label}.")),
                }
            });
        }
    };

    // ---- reset password (random 10-char via core::passwords) ----
    let reset_handler = {
        let uid = uid.clone();
        let name = name.clone();
        move |_: leptos::ev::MouseEvent| {
            if uid.is_empty() {
                return;
            }
            busy_id.set(Some(uid.clone()));
            state.error.set(String::new());
            let uid = uid.clone();
            let name = name.clone();
            leptos::task::spawn_local(async move {
                let new_pass = random_password_10(entropy_u64());
                let path = format!("users/{uid}");
                match interop::update_fields(
                    &path,
                    serde_json::json!({ "tempPassword": new_pass.clone() }),
                )
                .await
                {
                    Ok(()) => {
                        show_pwd.update(|v| {
                            if !v.iter().any(|i| i == &uid) {
                                v.push(uid.clone());
                            }
                        });
                        if copy_to_clipboard(&new_pass).await.is_ok() {
                            copied_key.set(Some(format!("{uid}-pwd")));
                        }
                        toasts.success(format!("كلمة مرور جديدة لـ {name}: تم نسخها للحافظة."));
                    }
                    Err(e) => {
                        toasts.error(format!(
                            "تعذّر إعادة تعيين كلمة المرور لـ {name}: {}",
                            e.arabic()
                        ));
                    }
                }
                busy_id.set(None);
            });
        }
    };

    view! {
        <tr class="table-row adm-row">
            // member
            <td>
                <div class="adm-member">
                    <Avatar name=name.clone() photo=user.photo_url.clone().unwrap_or_default()
                        color=String::new() size=AvatarSize::Sm/>
                    <span class="adm-member-id">
                        <span class="adm-member-name">{name.clone()}</span>
                        <span class="adm-member-username ltr-token" dir="ltr">
                            {format!("@{username}")}
                        </span>
                    </span>
                    {(!role_label.is_empty()).then(|| view! {
                        <span class="adm-role-chip">{role_label}</span>
                    })}
                    {birthday.then(|| view! {
                        <span class="adm-cake" title="عيد ميلاده اليوم">
                            <Icon name=IconName::Cake size=14/>
                        </span>
                    })}
                </div>
            </td>
            // password
            <td>
                {if has_pwd {
                    let pwd = user.temp_password.clone().unwrap_or_default();
                    let copy_key = copy_key.clone();
                    view! {
                        <div class="adm-pwd">
                            <span class="adm-pwd-text ltr-token" dir="ltr">
                                {move || if row_shown(show_pwd, &pwd_uid) {
                                    pwd.clone()
                                } else {
                                    "••••••••".to_string()
                                }}
                            </span>
                            <button type="button" class="adm-icon-btn"
                                title=move || if row_shown(show_pwd, &title_uid) { "إخفاء" } else { "إظهار" }
                                on:click=toggle_key>
                                {move || if row_shown(show_pwd, &eye_uid) {
                                    view! { <Icon name=IconName::EyeOff size=14/> }.into_any()
                                } else {
                                    view! { <Icon name=IconName::Eye size=14/> }.into_any()
                                }}
                            </button>
                            <button type="button" class="adm-icon-btn" title="نسخ كلمة المرور"
                                on:click=copy_handler>
                                {move || if copied_key.get() == Some(copy_key.clone()) {
                                    view! { <Icon name=IconName::Check size=14/> }.into_any()
                                } else {
                                    view! { <Icon name=IconName::Copy size=14/> }.into_any()
                                }}
                            </button>
                        </div>
                    }.into_any()
                } else {
                    view! { <span class="adm-muted">"غير محفوظة"</span> }.into_any()
                }}
            </td>
            // one-click khorus transfer
            <td>
                <super::members::KhorusSelect
                    user=user.clone() groups=groups busy_id=busy_id
                    pending=pending confirm_open=confirm_open/>
            </td>
            // attendance today
            <td>
                {if is_deacon {
                    view! {
                        <span class=if present_now { "adm-att att-on" } else { "adm-att att-off" }>
                            <span class="att-dot"/>
                            {if present_now { "حاضر" } else { "غائب" }}
                        </span>
                    }.into_any()
                } else {
                    view! { <span class="adm-muted">"—"</span> }.into_any()
                }}
            </td>
            // subscription paid
            <td>
                {if is_deacon {
                    view! {
                        <span class=if paid_now { "adm-paid on" } else { "adm-paid off" }>
                            {if paid_now { "✓ مدفوع" } else { "✗ غير مسدد" }}
                        </span>
                    }.into_any()
                } else {
                    view! { <span class="adm-muted">"—"</span> }.into_any()
                }}
            </td>
            // actions
            <td>
                <div class="adm-actions">
                    <button type="button" class="adm-icon-btn amber"
                        title="إعادة تعيين كلمة المرور ونسخها"
                        disabled=move || busy_id.get().as_deref() == Some(uid.as_str())
                        on:click=reset_handler>
                        <Icon name=IconName::RotateCcw size=14/>
                    </button>
                    <button type="button" class="adm-icon-btn"
                        title="تعديل بيانات العضو الكاملة"
                        on:click=move |_| router.navigate(&edit_path)>
                        <Icon name=IconName::Users size=14/>
                    </button>
                </div>
            </td>
        </tr>
    }
}
