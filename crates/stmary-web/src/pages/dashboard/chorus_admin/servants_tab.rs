//! Servants tab — ChorusAdminDashboard `servants` tab parity: the servants
//! list, the user search (assistants + chorus_admins, client-side filter) and
//! add/remove خدام — through the ONE `assign_khorus_staff` semantics
//! (batch: group `adminIds/servantIds` + denormalized names + user
//! `assignedGroupIds`/`adminOfGroupIds` — plan §6; the live divergent
//! user-doc-only path is unified, DIFFERENCES.md §staff-assign).

use std::sync::Arc;

use leptos::prelude::*;

use stmary_core::assign::assign_khorus_staff;
use stmary_core::model::group::Group;
use stmary_core::model::user::User;

use super::state::ChorusState;
use crate::interop;
use crate::store::group::GroupStore;
use crate::store::toasts::Toasts;
use crate::ui::confirm_dialog::{ConfirmDialog, ConfirmFn};
use crate::ui::empty_state::EmptyState;
use crate::ui::icon::{Icon, IconName};

type ServantFn = Arc<dyn Fn(User) + Send + Sync>;

#[component]
pub fn ServantsTab(state: ChorusState, groups: GroupStore, toasts: Toasts) -> impl IntoView {
    let search: RwSignal<String> = RwSignal::new(String::new());
    let results: RwSignal<Vec<User>> = RwSignal::new(Vec::new());
    let searching: RwSignal<bool> = RwSignal::new(false);
    let confirm_remove: RwSignal<bool> = RwSignal::new(false);
    let pending_remove: RwSignal<Option<User>> = RwSignal::new(None);

    // Search users (client-side filter over the staff roles — live parity).
    Effect::new(move |_| {
        let term = search.get().trim().to_lowercase();
        if term.is_empty() {
            results.set(Vec::new());
            return;
        }
        searching.set(true);
        let results2 = results;
        let state2 = state;
        let servants = state.servants.get();
        leptos::task::spawn_local(async move {
            let found = interop::get(
                "users",
                serde_json::json!({ "wheres": [["role", "in", ["assistant", "chorus_admin"]]] }),
            )
            .await;
            if let Ok(docs) = found {
                let all: Vec<User> = docs
                    .iter()
                    .filter_map(|d| {
                        let mut v = d.data.clone();
                        if let Some(map) = v.as_object_mut() {
                            map.insert("id".into(), serde_json::json!(d.id));
                        }
                        serde_json::from_value(v).ok()
                    })
                    .collect();
                let filtered: Vec<User> = all
                    .into_iter()
                    .filter(|u| {
                        u.full_name
                            .clone()
                            .unwrap_or_default()
                            .to_lowercase()
                            .contains(&term)
                            || u.username
                                .clone()
                                .unwrap_or_default()
                                .to_lowercase()
                                .contains(&term)
                            || u.own_phone.clone().unwrap_or_default().contains(&term)
                    })
                    .filter(|u| {
                        let uid = u.id.clone().unwrap_or_default();
                        !servants
                            .iter()
                            .any(|s| s.id.as_deref() == Some(uid.as_str()))
                    })
                    .take(10)
                    .collect();
                let _ = state2;
                results2.set(filtered);
            } else {
                results2.set(Vec::new());
            }
            searching.set(false);
        });
    });

    // Executes the assign plan (group fields + per-user fields) via batch.
    let apply_assign =
        move |group: Group, admins: Vec<String>, servants_ids: Vec<String>, staff: Vec<User>| {
            let plan = assign_khorus_staff(&group, &admins, &servants_ids, &staff);
            let mut ops: Vec<serde_json::Value> =
                vec![serde_json::to_value(&plan.group).unwrap_or_default()];
            ops.extend(
                plan.users
                    .iter()
                    .filter_map(|op| serde_json::to_value(op).ok()),
            );
            let toasts2 = toasts;
            leptos::task::spawn_local(async move {
                match interop::batch(serde_json::json!({ "ops": ops })).await {
                    Ok(()) => toasts2.success("تم تحديث خدام الخورس ✅"),
                    Err(e) => toasts2.error(format!("تعذّر تحديث الخدام: {}", e.arabic())),
                }
            });
        };

    let add_servant: ServantFn = Arc::new(move |servant: User| {
        let Some(sid) = servant.id.clone() else {
            return;
        };
        let gid = groups.active_group_id.get_untracked();
        let Some(mut group) = groups.find_untracked(&gid) else {
            return;
        };
        group.id = Some(gid.clone());
        let mut admins = group.admin_ids.clone().unwrap_or_default();
        // A chorus_admin added as servant becomes a group admin (live role
        // semantics); assistants join servantIds.
        let is_admin_role = servant.role == Some(stmary_core::roles::Role::ChorusAdmin);
        if is_admin_role && !admins.iter().any(|x| x == &sid) {
            admins.push(sid.clone());
        }
        let mut servants_ids = group.servant_ids.clone().unwrap_or_default();
        if !servants_ids.iter().any(|x| x == &sid) {
            servants_ids.push(sid.clone());
        }
        let mut staff = state.servants.get();
        staff.push(servant.clone());
        apply_assign(group, admins, servants_ids, staff);
        search.set(String::new());
        results.set(Vec::new());
    });

    let remove_servant: ServantFn = Arc::new(move |servant: User| {
        let Some(sid) = servant.id.clone() else {
            return;
        };
        let gid = groups.active_group_id.get_untracked();
        let Some(mut group) = groups.find_untracked(&gid) else {
            return;
        };
        group.id = Some(gid.clone());
        let admins: Vec<String> = group
            .admin_ids
            .clone()
            .unwrap_or_default()
            .into_iter()
            .filter(|x| x != &sid)
            .collect();
        let servants_ids: Vec<String> = group
            .servant_ids
            .clone()
            .unwrap_or_default()
            .into_iter()
            .filter(|x| x != &sid)
            .collect();
        let staff = state.servants.get();
        apply_assign(group, admins, servants_ids, staff);
    });

    let on_confirm: ConfirmFn = Arc::new(move |_ev: leptos::ev::MouseEvent| {
        if let Some(servant) = pending_remove.get() {
            remove_servant(servant);
        }
        pending_remove.set(None);
    });

    view! {
        <div class="dd-card reveal">
            <h3 class="adm-section-title">
                <Icon name=IconName::Shield size=16/>
                "خدام الخورس"
            </h3>
            <input class="input" type="text" placeholder="ابحث بالاسم أو الهاتف لإضافة خادم…"
                prop:value=move || search.get()
                on:input=move |ev| search.set(event_target_value(&ev))/>
            {move || searching.get().then(|| view! { <p class="adm-muted">"جاري البحث…"</p> })}
            {move || {
                let list = results.get();
                let add_servant2 = add_servant.clone();
                (!list.is_empty()).then(move || {
                    let list2 = list.clone();
                    view! {
                        <div class="ast-list">
                            {list2.into_iter().map(move |u| {
                                let name = u.full_name.clone().unwrap_or_default();
                                let uname = u.username.clone().unwrap_or_default();
                                let u2 = u.clone();
                                let add = add_servant2.clone();
                                view! {
                                    <div class="ast-deacon">
                                        <div class="ast-deacon-main">
                                            <p class="ast-deacon-name">{name}</p>
                                            <span class="adm-muted ltr-token" dir="ltr">"@"{uname}</span>
                                        </div>
                                        <button type="button" class="btn btn-primary"
                                            on:click=move |_| add(u2.clone())>
                                            <Icon name=IconName::Plus size=14/>
                                            "إضافة كخادم"
                                        </button>
                                    </div>
                                }
                            }).collect_view().into_any()}
                        </div>
                    }
                })
            }}
        </div>
        <div class="dd-card ast-list">
            {move || {
                let list = state.servants.get();
                if list.is_empty() {
                    return view! {
                        <EmptyState icon=IconName::Users hint="لا يوجد خدام مسندون لهذا الخورس بعد."/>
                    }.into_any();
                }
                list.into_iter().map(move |servant| {
                    let name = servant.full_name.clone().unwrap_or_default();
                    let uname = servant.username.clone().unwrap_or_default();
                    let role = servant
                        .role
                        .map(|r| r.label_ar().to_string())
                        .unwrap_or_default();
                    view! {
                        <div class="ast-deacon">
                            <span class="ast-sub-avatar">{role.clone()}</span>
                            <div class="ast-deacon-main">
                                <p class="ast-deacon-name">{name.clone()}</p>
                                <span class="adm-muted ltr-token" dir="ltr">"@"{uname.clone()}</span>
                            </div>
                            <button type="button" class="adm-icon-btn" title="إزالة من الخدام"
                                on:click=move |_| {
                                    pending_remove.set(Some(servant.clone()));
                                    confirm_remove.set(true);
                                }>
                                <Icon name=IconName::X size=14/>
                            </button>
                        </div>
                    }
                }).collect_view().into_any().into_any()
            }}
        </div>
        <ConfirmDialog
            open=confirm_remove
            message="هل تريد إزالة هذا الخادم من قائمة خدام الخورس؟"
            on_confirm=on_confirm/>
    }
}
