//! One users-page card — live ManageUsers.tsx card parity: avatar + name +
//! @username (copy), role chip, the credentials box (reveal / copy / reset
//! random-10), linked relations (deacon → parent with the one-click "توليد"
//! when unlinked; parent → linked deacon), contact rows, area/team chips,
//! khorus chips, and the edit + delete actions.

use leptos::prelude::*;

use stmary_core::model::user::User;
use stmary_core::passwords::random_password_10;
use stmary_core::roles::Role;
use stmary_core::strings::role_label_ar;

use crate::interop;
use crate::store::group::{GroupStore, DEFAULT_GROUP_ID};
use crate::store::toasts::Toasts;
use crate::ui::avatar::{Avatar, AvatarSize};
use crate::ui::icon::{Icon, IconName};

use super::super::{copy_value, entropy_u64};
use super::parent_gen::create_and_link_parent_account;
use super::state::{ensure_parent_group_id, UsersState};

fn row_shown(show_pwd: &RwSignal<Vec<String>>, uid: &str) -> bool {
    show_pwd.get().iter().any(|i| i == uid)
}

#[derive(Clone)]
pub(crate) struct RowActions {
    pub editing: RwSignal<Option<User>>,
    pub edit_open: RwSignal<bool>,
    pub orig_group: RwSignal<String>,
    pub delete_target: RwSignal<Option<(String, String)>>,
    pub delete_open: RwSignal<bool>,
}

#[component]
pub(crate) fn UserCard(
    user: User,
    state: UsersState,
    groups: GroupStore,
    toasts: Toasts,
    show_pwd: RwSignal<Vec<String>>,
    copied_key: RwSignal<Option<String>>,
    busy_id: RwSignal<Option<String>>,
    actions: RowActions,
) -> impl IntoView {
    let uid = user.id.clone().unwrap_or_default();
    let name = user.full_name.clone().unwrap_or_else(|| "؟".into());
    let username = user.username.clone().unwrap_or_default();
    let role_label = user.role.map(role_label_ar).unwrap_or_default();
    let is_deacon = user.role == Some(Role::Deacon);
    let is_parent = user.role == Some(Role::Parent);
    let copy_key = format!("{uid}-pwd");
    let user_copy_key = format!("{uid}-user");

    // ---- password reveal toggle ----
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

    // ---- copy username / password ----
    let copy_user = {
        let key = user_copy_key.clone();
        let value = username.clone();
        move |_: leptos::ev::MouseEvent| {
            let key = key.clone();
            let value = value.clone();
            leptos::task::spawn_local(async move {
                if copy_value(&value, "اسم المستخدم", toasts).await {
                    copied_key.set(Some(key.clone()));
                    let clear = copied_key;
                    gloo_timers::callback::Timeout::new(2000, move || {
                        if clear.get() == Some(key) {
                            clear.set(None);
                        }
                    })
                    .forget();
                }
            });
        }
    };
    let copy_pwd = {
        let key = copy_key.clone();
        let value = user.temp_password.clone().unwrap_or_default();
        move |_: leptos::ev::MouseEvent| {
            let key = key.clone();
            let value = value.clone();
            leptos::task::spawn_local(async move {
                if copy_value(&value, "كلمة المرور", toasts).await {
                    copied_key.set(Some(key.clone()));
                    let clear = copied_key;
                    gloo_timers::callback::Timeout::new(2000, move || {
                        if clear.get() == Some(key) {
                            clear.set(None);
                        }
                    })
                    .forget();
                }
            });
        }
    };

    // ---- reset password (random 10-char, reveal + copy) ----
    let reset_handler = {
        let uid = uid.clone();
        let name = name.clone();
        move |_: leptos::ev::MouseEvent| {
            if uid.is_empty() {
                return;
            }
            busy_id.set(Some(uid.clone()));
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
                        if copy_value(&new_pass, "كلمة المرور الجديدة", toasts).await
                        {
                            copied_key.set(Some(format!("{uid}-pwd")));
                        }
                        toasts.success(format!(
                            "تمت إعادة تعيين كلمة مرور {name} — كلمة المرور الجديدة: {new_pass}"
                        ));
                    }
                    Err(e) => toasts.error(format!(
                        "تعذّر إعادة تعيين كلمة المرور لـ {name}: {}",
                        e.arabic()
                    )),
                }
                busy_id.set(None);
            });
        }
    };

    // ---- one-click parent generation for an unlinked deacon ----
    let gen_parent = {
        let user = user.clone();
        move |_: leptos::ev::MouseEvent| {
            let gid = user
                .group_id
                .clone()
                .filter(|g| !g.is_empty())
                .unwrap_or_else(|| state.active_gid.get_untracked());
            let user = user.clone();
            leptos::task::spawn_local(async move {
                let merged = state.merged(true);
                match create_and_link_parent_account(&user, &merged).await {
                    Ok(res) => {
                        ensure_parent_group_id(&res.parent_username, &gid).await;
                        toasts.success(res.message);
                    }
                    Err(e) => toasts.error(e.arabic()),
                }
            });
        }
    };

    // ---- edit (captures the original khorus for the parent-sync compare) ----
    let open_edit = {
        let user = user.clone();
        let actions = actions.clone();
        move |_: leptos::ev::MouseEvent| {
            actions
                .orig_group
                .set(user.group_id.clone().unwrap_or_default());
            actions.editing.set(Some(user.clone()));
            actions.edit_open.set(true);
        }
    };
    let open_delete = {
        let actions = actions.clone();
        let uid = uid.clone();
        let name = name.clone();
        move |_: leptos::ev::MouseEvent| {
            actions.delete_target.set(Some((uid.clone(), name.clone())));
            actions.delete_open.set(true);
        }
    };

    // Group chips: admins may manage multiple khoruses (adminOfGroupIds).
    let user_group_ids: Vec<String> = if user.role == Some(Role::Admin) {
        user.admin_of_group_ids.clone().unwrap_or_default()
    } else {
        user.group_id.clone().map(|g| vec![g]).unwrap_or_default()
    };
    // Per-closure owned clones (reactive view closures must be `Fn` — they
    // may only borrow their captures, so each owning closure gets its own).
    let uid_shown = uid.clone();
    let uid_eye = uid.clone();
    let uid_busy = uid.clone();
    let pwd_value = user
        .temp_password
        .clone()
        .unwrap_or_else(|| "— غير محدد —".into());
    let user_link = user.clone();
    let user_chips = user.clone();

    view! {
        <div class="dd-card reveal mu-card">
            <div class="mu-card-head">
                <span class="mu-id">
                    <Avatar name=name.clone() photo=user.photo_url.clone().unwrap_or_default()
                        color=String::new() size=AvatarSize::Sm/>
                    <span class="mu-id-text">
                        <span class="mu-name">{name.clone()}</span>
                        <span class="mu-username-row">
                            <span class="mu-username ltr-token" dir="ltr">{format!("@{username}")}</span>
                            <button type="button" class="adm-icon-btn" title="نسخ اسم المستخدم"
                                on:click=copy_user>
                                {move || if copied_key.get() == Some(user_copy_key.clone()) {
                                    view! { <Icon name=IconName::Check size=14/> }.into_any()
                                } else {
                                    view! { <Icon name=IconName::Copy size=14/> }.into_any()
                                }}
                            </button>
                        </span>
                    </span>
                </span>
                {(!role_label.is_empty()).then(|| view! {
                    <span class="adm-role-chip">{role_label}</span>
                })}
            </div>
            // credentials box (requirement #5: username + password per account)
            <div class="mu-cred">
                <span class="mu-cred-label">"كلمة المرور:"</span>
                <span class="mu-cred-value ltr-token" dir="ltr">
                    {move || if row_shown(&show_pwd, &uid_shown) {
                        pwd_value.clone()
                    } else {
                        "••••••".to_string()
                    }}
                </span>
                <button type="button" class="adm-icon-btn amber" title="إظهار / إخفاء"
                    on:click=toggle_key>
                    {move || if row_shown(&show_pwd, &uid_eye) {
                        view! { <Icon name=IconName::EyeOff size=14/> }.into_any()
                    } else {
                        view! { <Icon name=IconName::Eye size=14/> }.into_any()
                    }}
                </button>
                <button type="button" class="adm-icon-btn" title="نسخ كلمة المرور" on:click=copy_pwd>
                    {move || if copied_key.get() == Some(copy_key.clone()) {
                        view! { <Icon name=IconName::Check size=14/> }.into_any()
                    } else {
                        view! { <Icon name=IconName::Copy size=14/> }.into_any()
                    }}
                </button>
                <button type="button" class="adm-icon-btn amber"
                    title="إعادة تعيين كلمة المرور (توليد + نسخ تلقائي)"
                    disabled=move || busy_id.get().as_deref() == Some(uid_busy.as_str())
                    on:click=reset_handler>
                    <Icon name=IconName::RotateCcw size=14/>
                </button>
            </div>
            <div class="mu-meta">
                {move || {
                    let linked = if is_deacon {
                        state.linked_parent(&user_link).map(|p| p.full_name.clone().unwrap_or_default())
                    } else {
                        None
                    };
                    is_deacon.then(|| view! {
                        <div class="mu-link-row mu-link-parent">
                            <Icon name=IconName::Users size=14/>
                            <span>
                                "ولي الأمر: "
                                <b>{linked.clone().unwrap_or_else(|| "غير مرتبط".into())}</b>
                            </span>
                            {linked.is_none().then(|| view! {
                                <button type="button" class="mu-mini-btn" on:click=gen_parent.clone()>"توليد"</button>
                            })}
                        </div>
                    })
                }}
                {is_parent.then(|| view! {
                    <div class="mu-link-row mu-link-deacon">
                        <Icon name=IconName::User size=14/>
                        <span>"الشماس التابع له: "
                            {move || {
                                let linked_deacon = user.parent_of_deacon_id.clone()
                                    .and_then(|id| state.merged(true).into_iter()
                                        .find(|d| d.id.as_deref() == Some(id.as_str()))
                                        .and_then(|d| d.full_name));
                                linked_deacon
                            }}
                        </span>
                    </div>
                })}
                {user.birth_date.clone().map(|d| view! {
                    <div class="mu-meta-row"><Icon name=IconName::Cake size=14/><span>{format!("الميلاد: {d}")}</span></div>
                })}
                {(user.own_phone.clone().or_else(|| user.parent_phone.clone())
                    .or_else(|| user.dad_phone.clone()).or_else(|| user.mom_phone.clone()))
                    .map(|p| view! {
                        <div class="mu-meta-row ltr-token" dir="ltr">
                            <Icon name=IconName::Phone size=14/><span>{p}</span>
                        </div>
                    })}
                {user.address.clone().filter(|a| !a.is_empty()).map(|a| view! {
                    <div class="mu-meta-row"><Icon name=IconName::MapPin size=14/><span>{a}</span></div>
                })}
                {move || {
                    let area = user_chips.area_id.clone().and_then(|id| state.areas.get()
                        .into_iter().find(|a| a.id.as_deref() == Some(id.as_str()))
                        .and_then(|a| a.name));
                    let team = user_chips.team_id.clone().and_then(|id| state.teams.get()
                        .into_iter().find(|t| t.id.as_deref() == Some(id.as_str()))
                        .and_then(|t| t.name));
                    (area.is_some() || team.is_some()).then(move || view! {
                        <div class="mu-chips">
                            {area.map(|a| view! { <span class="mu-chip area">{format!("المنطقة: {a}")}</span> })}
                            {team.map(|t| view! { <span class="mu-chip team">{format!("الفريق: {t}")}</span> })}
                        </div>
                    })
                }}
                {(!user_group_ids.is_empty()).then(|| view! {
                    <div class="mu-chips">
                        {user_group_ids
                            .iter()
                            .map(|gid| {
                                let label = groups.find_untracked(gid)
                                    .and_then(|g| g.name)
                                    .unwrap_or_else(|| {
                                        if gid == DEFAULT_GROUP_ID { "الخورس الرئيسي".into() } else { gid.clone() }
                                    });
                                view! { <span class="mu-chip khorus">{label}</span> }
                            })
                            .collect_view()}
                    </div>
                })}
            </div>
            <div class="mu-card-foot">
                <button type="button" class="btn btn-soft mu-edit-btn" on:click=open_edit>
                    <Icon name=IconName::Settings size=14/>
                    "تعديل واستكمال"
                </button>
                <button type="button" class="mu-delete-btn" on:click=open_delete>"حذف"</button>
            </div>
        </div>
    }
}
