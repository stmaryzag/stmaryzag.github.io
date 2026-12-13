//! `/admin/teams` — ManageTeams.tsx parity (plan §7): khorus teams CRUD +
//! delete-with-members → the member-relocation dialog: batch `users.teamId`
//! rewrite to a destination team (+ the destination's `memberIds` union) or
//! an unassign clear (`teamId: ''`), resilient to stale uids, then the team
//! delete. Row rendering lives in `teams/row.rs`; guards, mapper and the
//! relocation executor in `teams/support.rs`.

mod row;
mod support;

use std::sync::Arc;

use leptos::prelude::*;

use crate::interop::{self, DocEntry};
use crate::store::auth::AuthStore;
use crate::store::group::GroupStore;
use crate::store::toasts::Toasts;
use crate::ui::empty_state::EmptyState;
use crate::ui::icon::{Icon, IconName};
use crate::ui::modal::Modal;
use crate::ui::select::Select;
use crate::ui::skeleton::{Skeleton, SkeletonKind};

use super::forbidden_once;
use super::staff_user;
use row::TeamRow;
use support::{parse_teams, relocate_members, TEAM_GUARDS};

#[component]
pub fn TeamsPage() -> impl IntoView {
    let auth: AuthStore = expect_context();
    let Some(_user) = staff_user(&auth) else {
        return forbidden_once();
    };
    let groups: GroupStore = expect_context();
    let toasts: Toasts = expect_context();

    let teams: RwSignal<Vec<serde_json::Value>> = RwSignal::new(Vec::new());
    let loaded: RwSignal<bool> = RwSignal::new(false);
    let name: RwSignal<String> = RwSignal::new(String::new());
    let busy: RwSignal<bool> = RwSignal::new(false);
    let rename_id: RwSignal<Option<String>> = RwSignal::new(None);
    let rename_value: RwSignal<String> = RwSignal::new(String::new());
    let del_open: RwSignal<bool> = RwSignal::new(false);
    let del_target: RwSignal<Option<serde_json::Value>> = RwSignal::new(None);
    let move_target: RwSignal<String> = RwSignal::new(String::new());
    let relocating: RwSignal<bool> = RwSignal::new(false);

    Effect::new(move |prev: Option<String>| {
        let gid = groups.active_group_id.get();
        if prev.is_some() && prev != Some(gid.clone()) {
            teams.set(Vec::new());
            loaded.set(false);
        }
        let t = teams;
        let ld = loaded;
        let guard = interop::subscribe_err(
            "teams",
            serde_json::json!({ "wheres": [["groupId", "==", gid]] }),
            move |docs: &[DocEntry]| {
                t.set(parse_teams(docs));
                ld.set(true);
            },
            |e| leptos::logging::error!("فشل الاشتراك في الفرق: {e}"),
        );
        if let Ok(g) = guard {
            TEAM_GUARDS.with(|s| *s.borrow_mut() = vec![g]);
        }
        gid
    });

    let add = move |_: leptos::ev::MouseEvent| {
        let n = name.get().trim().to_string();
        if n.is_empty() {
            toasts.error("يرجى إدخال اسم الفريق.");
            return;
        }
        if busy.get() {
            return;
        }
        busy.set(true);
        let gid = groups.active_group_id.get_untracked();
        let doc = serde_json::json!({
            "name": n,
            "memberIds": [],
            "groupId": gid,
            "createdAt": interop::now_iso(),
        });
        let toasts2 = toasts;
        leptos::task::spawn_local(async move {
            match interop::add_doc("teams", doc).await {
                Ok(_) => toasts2.success("تم إنشاء الفريق ✅"),
                Err(e) => toasts2.error(format!("تعذر إنشاء الفريق: {}", e.arabic())),
            }
            name.set(String::new());
            busy.set(false);
        });
    };

    let save_rename: Arc<dyn Fn(String) + Send + Sync> = Arc::new(move |id: String| {
        let n = rename_value.get_untracked().trim().to_string();
        if n.is_empty() {
            toasts.error("اسم الفريق غير صالح.");
            rename_id.set(None);
            return;
        }
        let toasts2 = toasts;
        leptos::task::spawn_local(async move {
            match interop::update_fields(&format!("teams/{id}"), serde_json::json!({ "name": n }))
                .await
            {
                Ok(()) => toasts2.success("تم تحديث اسم الفريق ✅"),
                Err(e) => toasts2.error(format!("تعذر تحديث الاسم: {}", e.arabic())),
            }
            rename_id.set(None);
        });
    });

    let ask_del: Arc<dyn Fn(serde_json::Value) + Send + Sync> = Arc::new(move |t| {
        del_target.set(Some(t));
        move_target.set("__unassign__".into());
        del_open.set(true);
    });

    view! {
        <div class="dd-page tm-page">
            // header
            <div class="dd-card reveal pts-header">
                <span class="req-header-icon gold"><Icon name=IconName::Users/></span>
                <div>
                    <h1 class="adm-title">"فرق الخورس"</h1>
                    <p class="adm-sub">"إنشاء الفرق، إعادة التسمية، وحذف فريق مع نقل أعضائه"</p>
                </div>
            </div>
            // add form
            <div class="dd-card reveal act-form">
                <input class="input" placeholder="اسم الفريق الجديد *"
                    prop:value=move || name.get()
                    on:input=move |ev| name.set(event_target_value(&ev))/>
                <button type="button" class="btn btn-primary" disabled=move || busy.get()
                    on:click=add>
                    <Icon name=IconName::Plus size=14/>
                    "إنشاء فريق"
                </button>
            </div>
            // the teams rows
            {move || {
                if !loaded.get() {
                    return view! { <Skeleton kind=SkeletonKind::Lines/> }.into_any();
                }
                let list = teams.get();
                if list.is_empty() {
                    return view! {
                        <div class="dd-card">
                            <EmptyState icon=IconName::Users hint="لا فرق في هذا الخورس بعد."/>
                        </div>
                    }.into_any();
                }
                let save_rename = save_rename.clone();
                let ask_del = ask_del.clone();
                list.into_iter().map(move |t| {
                    view! {
                        <TeamRow
                            team=t
                            rename_id=rename_id
                            rename_value=rename_value
                            on_rename=save_rename.clone()
                            on_delete=ask_del.clone()/>
                    }
                }).collect_view().into_any()
            }}
            // delete-with-members relocation modal
            <Modal open=del_open title="حذف الفريق مع نقل الأعضاء">
                {move || {
                    let team = del_target.get();
                    let id = team
                        .as_ref()
                        .and_then(|t| t.get("id"))
                        .and_then(|v| v.as_str())
                        .unwrap_or_default()
                        .to_string();
                    let tname = team
                        .as_ref()
                        .and_then(|t| t.get("name"))
                        .and_then(|v| v.as_str())
                        .unwrap_or_default()
                        .to_string();
                    let members = team
                        .as_ref()
                        .and_then(|t| t.get("memberIds"))
                        .and_then(|v| v.as_array())
                        .map(|a| a.len())
                        .unwrap_or(0);
                    let others = teams
                        .get()
                        .into_iter()
                        .filter(|t| t.get("id").and_then(|v| v.as_str()) != Some(id.as_str()))
                        .map(|t| {
                            (
                                t.get("id").and_then(|v| v.as_str()).unwrap_or_default().to_string(),
                                t.get("name").and_then(|v| v.as_str()).unwrap_or_default().to_string(),
                            )
                        })
                        .collect::<Vec<(String, String)>>();
                    let mut opts = vec![("__unassign__".to_string(), "إفراغ الانتماء (بلا فريق)".to_string())];
                    opts.extend(others);
                    view! {
                        <p class="confirm-msg">{format!("حذف الفريق «{tname}»؟")}</p>
                        <p class="adm-muted">
                            {format!("لدى هذا الفريق {members} عضو — اختر وجهة الأعضاء قبل الحذف:")}
                        </p>
                        <Select value=move_target options=opts aria_label="نقل الأعضاء"/>
                        <button type="button" class="btn btn-danger" disabled=move || relocating.get()
                            on:click=move |_| {
                                // Inline delete-with-relocation (Copy captures only).
                                if relocating.get() {
                                    return;
                                }
                                let Some(team) = del_target.get() else { return };
                                let id = team
                                    .get("id")
                                    .and_then(|v| v.as_str())
                                    .unwrap_or_default()
                                    .to_string();
                                if id.is_empty() {
                                    return;
                                }
                                relocating.set(true);
                                let move_to = move_target.get();
                                leptos::task::spawn_local(async move {
                                    let list = teams.get_untracked();
                                    let moved = relocate_members(&list, &id, &move_to).await;
                                    match interop::del_doc(&format!("teams/{id}")).await {
                                        Ok(()) => {
                                            let extra = if moved > 0 {
                                                format!(" — نُقل/أُفرغ {moved} عضو")
                                            } else {
                                                String::new()
                                            };
                                            toasts.success(format!("تم حذف الفريق بنجاح{extra}"));
                                        }
                                        Err(e) => {
                                            toasts.error(format!("تعذر حذف الفريق: {}", e.arabic()))
                                        }
                                    }
                                    del_target.set(None);
                                    del_open.set(false);
                                    relocating.set(false);
                                });
                            }>
                            <Icon name=IconName::X size=14/>
                            {move || if relocating.get() { "جاري الحذف…" } else { "حذف الفريق" }}
                        </button>
                    }
                }}
            </Modal>
        </div>
    }
    .into_any()
}
