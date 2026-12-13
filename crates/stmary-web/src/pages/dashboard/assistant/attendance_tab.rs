//! Attendance tab — AssistantDashboard `attendance` tab parity: activity +
//! date pickers, الكل/المُسنَد إليّ scope, search, team filter, bulk
//! mark/unmark, the summary bar, and the deacon list with the one-tap
//! toggle + the 4-week sparkline. Writes ride the ONE attendance path
//! (`crate::pages::acts::attendance`).

use std::sync::Arc;

use leptos::prelude::*;

use stmary_core::model::user::User;

use super::attendance_list::present_ids;
use super::attendance_list::DeaconList;
use super::state::{today_str, AssistantState};
use crate::pages::acts::attendance::{mark_attendance, unmark_attendance, AttendanceCtx};
use crate::store::group::GroupStore;
use crate::store::toasts::Toasts;
use crate::ui::date_input::DateInput;
use crate::ui::icon::{Icon, IconName};
use crate::ui::search_input::SearchInput;
use crate::ui::select::Select;

#[component]
pub fn AttendanceTab(
    state: AssistantState,
    staff_id: String,
    staff_name: String,
    groups: GroupStore,
    toasts: Toasts,
    confetti: RwSignal<bool>,
) -> impl IntoView {
    let selected_activity: RwSignal<String> = RwSignal::new(String::new());
    let date: RwSignal<String> = RwSignal::new(today_str());
    let search: RwSignal<String> = RwSignal::new(String::new());
    let scope_my: RwSignal<bool> = RwSignal::new(false);
    let team: RwSignal<String> = RwSignal::new(String::new());
    let loading_id: RwSignal<Option<String>> = RwSignal::new(None);
    let bulk: RwSignal<bool> = RwSignal::new(false);

    // Keep the selected activity valid once activities load (live effect).
    Effect::new(move |_| {
        let acts = state.activities.get();
        if acts.is_empty() {
            return;
        }
        let current = selected_activity.get();
        if !current.is_empty()
            && acts
                .iter()
                .any(|a| a.id.as_deref() == Some(current.as_str()))
        {
            return;
        }
        selected_activity.set(
            acts.iter()
                .find(|a| a.name.as_deref().unwrap_or_default().contains("قداس الأحد"))
                .or_else(|| acts.first())
                .and_then(|a| a.id.clone())
                .unwrap_or_default(),
        );
    });

    let activity_opts = move || {
        let mut v: Vec<(String, String)> = vec![("".into(), "— اختر النشاط —".into())];
        for a in state.activities.get() {
            v.push((
                a.id.clone().unwrap_or_default(),
                format!(
                    "{} (+{} نقطة)",
                    a.name.clone().unwrap_or_default(),
                    a.default_points.unwrap_or_default()
                ),
            ));
        }
        v
    };

    let team_opts = move || {
        let mut v: Vec<(String, String)> = vec![("".into(), "كل الفرق".into())];
        for t in state.teams.get() {
            v.push((
                t.id.clone().unwrap_or_default(),
                t.name.clone().unwrap_or_default(),
            ));
        }
        v
    };

    // The multi-use closures live as shared Arcs (cloned per consumer).
    let staff_filter = staff_id.clone();
    let filtered: Arc<dyn Fn() -> Vec<User> + Send + Sync> = Arc::new(move || {
        let term = search.get().trim().to_lowercase();
        let team_id = team.get();
        state
            .deacons
            .get()
            .into_iter()
            .filter(|d| {
                if scope_my.get()
                    && d.assigned_assistant_id.as_deref() != Some(staff_filter.as_str())
                {
                    return false;
                }
                if !team_id.is_empty() && d.team_id.as_deref() != Some(team_id.as_str()) {
                    return false;
                }
                if term.is_empty() {
                    return true;
                }
                d.full_name
                    .clone()
                    .unwrap_or_default()
                    .to_lowercase()
                    .contains(&term)
                    || d.username
                        .clone()
                        .unwrap_or_default()
                        .to_lowercase()
                        .contains(&term)
                    || d.own_phone.clone().unwrap_or_default().contains(&term)
                    || d.parent_phone.clone().unwrap_or_default().contains(&term)
            })
            .collect()
    });

    let present: Arc<dyn Fn() -> Vec<String> + Send + Sync> =
        Arc::new(move || present_ids(&state, &selected_activity.get(), &date.get()));

    // One-tap toggle (loading-id pattern — FastAttendance adds the optimistic
    // layer on the same write path).
    let (toggle_sid, toggle_sname) = (staff_id.clone(), staff_name.clone());
    let toggle: Arc<dyn Fn(User) + Send + Sync> = Arc::new(move |deacon: User| {
        if loading_id.get().is_some() || bulk.get() {
            return;
        }
        let activity = selected_activity.get();
        if activity.is_empty() {
            toasts.error("يرجى اختيار النشاط أولاً.");
            return;
        }
        let uid = deacon.id.clone().unwrap_or_default();
        let name = deacon.full_name.clone().unwrap_or_default();
        let already = present_ids(&state, &activity, &date.get()).contains(&uid);
        let acts = state.activities.get();
        let act = acts
            .into_iter()
            .find(|a| a.id.as_deref() == Some(activity.as_str()));
        let act_name = act
            .as_ref()
            .and_then(|a| a.name.clone())
            .unwrap_or_else(|| "نشاط".into());
        let points = act
            .as_ref()
            .and_then(|a| a.default_points)
            .unwrap_or_default();
        let date_s = date.get();
        let gid = groups.active_group_id.get_untracked();
        loading_id.set(Some(uid.clone()));
        let (sid, sname) = (toggle_sid.clone(), toggle_sname.clone());
        let toasts2 = toasts;
        leptos::task::spawn_local(async move {
            let ctx = AttendanceCtx {
                deacon_id: uid.clone(),
                deacon_name: name.clone(),
                activity_id: activity.clone(),
                activity_name: act_name,
                default_points: points,
                date: date_s,
                recorded_by: sid,
                recorded_by_name: sname,
                group_id: gid,
                call_points: 0,
            };
            let res = if already {
                unmark_attendance(&ctx).await.map(|_| 0usize)
            } else {
                mark_attendance(&ctx, false).await
            };
            match res {
                Ok(n) if !already => {
                    if n > 0 {
                        toasts2.success(format!(
                            "تم تسجيل حضور {name} (+{points} نقطة) ومكافأة {n} شماس قاموا بافتقاده ✨"
                        ));
                    } else {
                        toasts2.success(format!("تم تسجيل حضور {name} (+{points} نقطة) ✅"));
                    }
                }
                Ok(_) => toasts2.success(format!("تم إلغاء حضور {name} وخصم النقاط (-{points})")),
                Err(e) => toasts2.error(format!("حدث خطأ أثناء تعديل الحضور: {}", e.arabic())),
            }
            loading_id.set(None);
        });
    });

    // Bulk mark/unmark (live loop semantics — awaits each write in order).
    let bulk_closure = {
        let (sid, sname) = (staff_id.clone(), staff_name.clone());
        let filtered = filtered.clone();
        let present = present.clone();
        move |mark: bool| {
            if bulk.get() {
                return;
            }
            let activity = selected_activity.get();
            if activity.is_empty() {
                toasts.error("يرجى اختيار النشاط أولاً.");
                return;
            }
            let targets: Vec<User> = filtered()
                .into_iter()
                .filter(|d| {
                    let id = d.id.clone().unwrap_or_default();
                    if mark {
                        !present().contains(&id)
                    } else {
                        present().contains(&id)
                    }
                })
                .collect();
            if targets.is_empty() {
                toasts.info(if mark {
                    "جميع الشمامسة حاضرون بالفعل."
                } else {
                    "لا يوجد حضور لإلغائه."
                });
                return;
            }
            bulk.set(true);
            let date_s = date.get();
            let gid = groups.active_group_id.get_untracked();
            let count = targets.len();
            let acts = state.activities.get();
            let act = acts
                .into_iter()
                .find(|a| a.id.as_deref() == Some(activity.as_str()));
            let act_name = act
                .as_ref()
                .and_then(|a| a.name.clone())
                .unwrap_or_else(|| "نشاط".into());
            let points = act
                .as_ref()
                .and_then(|a| a.default_points)
                .unwrap_or_default();
            let toasts2 = toasts;
            let confetti2 = confetti;
            leptos::task::spawn_local(async move {
                let mut ok = 0usize;
                for deacon in targets.iter() {
                    let ctx = AttendanceCtx {
                        deacon_id: deacon.id.clone().unwrap_or_default(),
                        deacon_name: deacon.full_name.clone().unwrap_or_default(),
                        activity_id: activity.clone(),
                        activity_name: act_name.clone(),
                        default_points: points,
                        date: date_s.clone(),
                        recorded_by: sid.clone(),
                        recorded_by_name: sname.clone(),
                        group_id: gid.clone(),
                        call_points: 0,
                    };
                    let res = if mark {
                        mark_attendance(&ctx, true).await.map(|_| 1usize)
                    } else {
                        unmark_attendance(&ctx).await.map(|_| 1usize)
                    };
                    if res.is_ok() {
                        ok += 1;
                    }
                }
                if ok == count {
                    toasts2.success(if mark {
                        format!("تم تحديد {count} شماس كحاضر ✅")
                    } else {
                        format!("تم إلغاء حضور {count} شماس")
                    });
                } else {
                    toasts2.error(format!("فشل التحديد الجماعي ({ok}/{count} فقط)"));
                }
                if mark {
                    confetti2.set(true);
                }
                bulk.set(false);
            });
        }
    };
    let bulk_mark = bulk_closure.clone();
    let bulk_unmark = bulk_closure.clone();

    view! {
        <div class="dd-card reveal ast-ctl">
            <div class="ast-ctl-row">
                <Select value=selected_activity options=activity_opts() aria_label="النشاط"/>
                <DateInput value=date label="التاريخ"/>
            </div>
            <div class="ast-ctl-row">
                <div class="scope-btns">
                    <button type="button"
                        class=move || if !scope_my.get() { "req-status-btn active" } else { "req-status-btn" }
                        on:click=move |_| scope_my.set(false)>
                        {format!("الكل ({})", state.deacons.get().len())}
                    </button>
                    <button type="button"
                        class=move || if scope_my.get() { "req-status-btn active" } else { "req-status-btn" }
                        on:click=move |_| scope_my.set(true)>
                        "المُسنَد إليّ"
                    </button>
                </div>
                <SearchInput query=search placeholder="بحث بالاسم أو الهاتف…"/>
                {move || (!state.teams.get().is_empty()).then(move || view! {
                    <Select value=team options=team_opts() aria_label="تصفية الفريق"/>
                })}
            </div>
            <div class="ast-bulk">
                <button type="button" class="btn btn-primary"
                    disabled=move || bulk.get() || selected_activity.get().is_empty()
                    on:click=move |_| bulk_mark.clone()(true)>
                    <Icon name=IconName::Check size=14/>
                    "تحديد الكل حاضر"
                </button>
                <button type="button" class="btn btn-danger"
                    disabled=move || bulk.get() || selected_activity.get().is_empty()
                    on:click=move |_| bulk_unmark.clone()(false)>
                    <Icon name=IconName::X size=14/>
                    "إلغاء الكل"
                </button>
            </div>
        </div>
        // summary bar (clones for the two reactive closures)
        {let (present_sum, filtered_sum) = (present.clone(), filtered.clone());
         let (present_bar, filtered_bar) = (present.clone(), filtered.clone());
         view! { <div class="dd-card ast-summary">
            <div class="bar-label">
                <span>"ملخص الحضور"</span>
                <span class="ast-summary-count">
                    {move || {
                        format!("{} / {}", present_sum().len(), filtered_sum().len())
                    }}
                </span>
            </div>
            <span class="bar-track">
                <span class="bar-fill" style=move || {
                    let total = filtered_bar().len().max(1);
                    format!("inline-size: {}%", (present_bar().len() * 100) / total)
                }/>
            </span>
        </div> } }
        <DeaconList
            state=state
            filtered=filtered
            present=present
            toggle=toggle
            loading_id=loading_id
            selected_activity=selected_activity/>
    }
}
