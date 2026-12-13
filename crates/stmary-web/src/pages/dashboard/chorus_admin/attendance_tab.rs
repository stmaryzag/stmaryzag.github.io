//! Attendance tab — ChorusAdminDashboard `attendance` tab parity: activity +
//! date pickers, bulk mark/unmark, the summary chip, the deacon rows with the
//! one-tap toggle. Writes ride the ONE attendance path (unified with
//! FastAttendance/AssistantDashboard — incl. the afetqad reward semantics).

use leptos::prelude::*;

use stmary_core::model::user::User;

use super::state::{today_str, ChorusState};
use crate::pages::acts::attendance::{mark_attendance, unmark_attendance, AttendanceCtx};
use crate::store::group::GroupStore;
use crate::store::toasts::Toasts;
use crate::ui::date_input::DateInput;
use crate::ui::empty_state::EmptyState;
use crate::ui::icon::{Icon, IconName};
use crate::ui::select::Select;

/// One toggle (awaited by BOTH the single and the bulk paths).
#[allow(clippy::too_many_arguments)] // plain prop-bag helper
async fn toggle_once(
    state: &ChorusState,
    deacon: &User,
    selected_activity: &str,
    date: &str,
    staff_id: &str,
    staff_name: &str,
    gid: &str,
    bulk_mode: bool,
    present: bool,
) -> Result<usize, crate::interop::InteropError> {
    let acts = state.activities.get();
    let act = acts
        .into_iter()
        .find(|a| a.id.as_deref() == Some(selected_activity));
    let act_name = act
        .as_ref()
        .and_then(|a| a.name.clone())
        .unwrap_or_else(|| "نشاط".into());
    let points = act
        .as_ref()
        .and_then(|a| a.default_points)
        .unwrap_or_default();
    let ctx = AttendanceCtx {
        deacon_id: deacon.id.clone().unwrap_or_default(),
        deacon_name: deacon.full_name.clone().unwrap_or_default(),
        activity_id: selected_activity.to_string(),
        activity_name: act_name,
        default_points: points,
        date: date.to_string(),
        recorded_by: staff_id.to_string(),
        recorded_by_name: staff_name.to_string(),
        group_id: gid.to_string(),
        call_points: 0,
    };
    if present {
        unmark_attendance(&ctx).await.map(|_| 0)
    } else {
        mark_attendance(&ctx, bulk_mode).await
    }
}

#[component]
pub fn AttendanceTab(
    state: ChorusState,
    staff_id: String,
    staff_name: String,
    groups: GroupStore,
    toasts: Toasts,
) -> impl IntoView {
    let selected_activity: RwSignal<String> = RwSignal::new(String::new());
    let date: RwSignal<String> = RwSignal::new(today_str());
    let busy_id: RwSignal<Option<String>> = RwSignal::new(None);
    let bulk: RwSignal<bool> = RwSignal::new(false);
    // Records come from the shared khorus-scoped listener (state.attendance).
    let records = state.attendance;

    // Default the activity to قداس الأحد / first (live effect parity).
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
        state
            .activities
            .get()
            .into_iter()
            .map(|a| {
                (
                    a.id.clone().unwrap_or_default(),
                    format!(
                        "{} (+{} نقطة)",
                        a.name.clone().unwrap_or_default(),
                        a.default_points.unwrap_or_default()
                    ),
                )
            })
            .collect::<Vec<(String, String)>>()
    };

    let present_ids = move || {
        let act = selected_activity.get();
        let d = date.get();
        records
            .get()
            .iter()
            .filter(|r| {
                r.get("activityTypeId")
                    .or_else(|| r.get("activityId"))
                    .and_then(|v| v.as_str())
                    == Some(act.as_str())
                    && r.get("date")
                        .and_then(|v| v.as_str())
                        .is_some_and(|x| x.starts_with(&d))
            })
            .filter_map(|r| {
                r.get("deaconId")
                    .and_then(|v| v.as_str())
                    .map(str::to_string)
            })
            .collect::<Vec<String>>()
    };

    let (toggle_sid, toggle_sname) = (staff_id.clone(), staff_name.clone());
    let toggle: std::sync::Arc<dyn Fn(User) + Send + Sync> =
        std::sync::Arc::new(move |deacon: User| {
            if busy_id.get().is_some() {
                return;
            }
            let act = selected_activity.get();
            if act.is_empty() {
                toasts.error("يرجى اختيار النشاط أولاً.");
                return;
            }
            let uid = deacon.id.clone().unwrap_or_default();
            let name = deacon.full_name.clone().unwrap_or_default();
            let present = present_ids().contains(&uid);
            let date_s = date.get();
            let gid = groups.active_group_id.get_untracked();
            let (sid, sname, state2, toasts2) =
                (toggle_sid.clone(), toggle_sname.clone(), state, toasts);
            busy_id.set(Some(uid));
            leptos::task::spawn_local(async move {
                match toggle_once(
                    &state2, &deacon, &act, &date_s, &sid, &sname, &gid, false, present,
                )
                .await
                {
                    Ok(_) if !present => {
                        toasts2.success(format!("تم تسجيل حضور {name} ✅"));
                    }
                    Ok(_) => toasts2.success(format!("تم إلغاء تحضير {name}")),
                    Err(e) => toasts2.error(format!("حدث خطأ أثناء تعديل الحضور: {}", e.arabic())),
                }
                busy_id.set(None);
            });
        });

    let bulk_toggle: std::sync::Arc<dyn Fn(bool) + Send + Sync> =
        std::sync::Arc::new(move |mark: bool| {
            if bulk.get() || selected_activity.get().is_empty() {
                return;
            }
            let act = selected_activity.get();
            let targets: Vec<User> = state
                .deacons
                .get()
                .into_iter()
                .filter(|d| {
                    let id = d.id.clone().unwrap_or_default();
                    if mark {
                        !present_ids().contains(&id)
                    } else {
                        present_ids().contains(&id)
                    }
                })
                .collect();
            if targets.is_empty() {
                toasts.info(if mark {
                    "جميع الشمامسة مسجّلون بالفعل."
                } else {
                    "لا يوجد حضور لإلغائه."
                });
                return;
            }
            bulk.set(true);
            let count = targets.len();
            let date_s = date.get();
            let gid = groups.active_group_id.get_untracked();
            let (sid, sname, state2, toasts2) =
                (staff_id.clone(), staff_name.clone(), state, toasts);
            leptos::task::spawn_local(async move {
                let mut ok = 0usize;
                for deacon in targets.iter() {
                    let present = !mark; // mark ⇒ all targets were absent
                    if toggle_once(
                        &state2, deacon, &act, &date_s, &sid, &sname, &gid, true, present,
                    )
                    .await
                    .is_ok()
                    {
                        ok += 1;
                    }
                }
                if ok == count {
                    toasts2.success(if mark {
                        format!("تم تسجيل الحضور الجماعي لـ {count} شماس 🎉")
                    } else {
                        format!("تم إلغاء حضور {count} شماس.")
                    });
                } else {
                    toasts2.error("حدث خطأ أثناء التسجيل الجماعي.");
                }
                bulk.set(false);
            });
        });

    let (bulk_mark, bulk_unmark) = (bulk_toggle.clone(), bulk_toggle.clone());
    view! {
        <div class="dd-card reveal ast-ctl">
            <div class="ast-ctl-row">
                <Select value=selected_activity options=activity_opts() aria_label="النشاط"/>
                <DateInput value=date label="التاريخ"/>
            </div>
            <div class="ast-bulk">
                <button type="button" class="btn btn-primary"
                    disabled=move || bulk.get()
                    on:click=move |_| bulk_mark(true)>
                    <Icon name=IconName::Check size=14/>
                    {move || format!("تحديد الكل ({})", state.deacons.get().len().saturating_sub(present_ids().len()))}
                </button>
                <button type="button" class="btn btn-danger"
                    disabled=move || bulk.get()
                    on:click=move |_| bulk_unmark(false)>
                    <Icon name=IconName::X size=14/>
                    {move || format!("إلغاء الكل ({})", present_ids().len())}
                </button>
                <span class="chip gold">
                    {move || format!("الحاضرون: {} / {}", present_ids().len(), state.deacons.get().len())}
                </span>
            </div>
        </div>
        <div class="dd-card ast-list">
            {move || {
                let list = state.deacons.get();
                let present = present_ids();
                if list.is_empty() {
                    return view! {
                        <EmptyState icon=IconName::Users hint="لا يوجد شمامسة في هذا الخورس."/>
                    }.into_any();
                }
                let toggle = toggle.clone();
                list.into_iter().map(move |deacon| {
                    let toggle = toggle.clone();
                    let uid = deacon.id.clone().unwrap_or_default();
                    let name = deacon.full_name.clone().unwrap_or_default();
                    let attended = present.contains(&uid);
                    let busy = busy_id.get() == Some(uid.clone());
                    let d2 = deacon.clone();
                    view! {
                        <div class="ast-deacon" class:attended=attended>
                            <button type="button" class="ast-toggle" class:on=attended
                                disabled=move || busy || bulk.get()
                                title=if attended { "إلغاء الحضور وخصم النقاط" } else { "تسجيل الحضور" }
                                on:click=move |_| toggle(d2.clone())>
                                <Icon name=if attended { IconName::X } else { IconName::UserCheck } size=18/>
                            </button>
                            <div class="ast-deacon-main">
                                <p class="ast-deacon-name">{name.clone()}</p>
                                {attended.then(|| view! { <span class="chip gold">"حاضر ✓"</span> })}
                            </div>
                        </div>
                    }
                }).collect_view().into_any()
            }}
        </div>
    }
}
