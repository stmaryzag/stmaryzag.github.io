//! Deacon rows for the attendance tab: one-tap toggle + 4-week sparkline
//! (FastAttendance parity, non-optimistic assistant variant).

use std::sync::Arc;

use leptos::prelude::*;

use stmary_core::model::user::User;

use super::state::AssistantState;
use crate::ui::empty_state::EmptyState;
use crate::ui::icon::{Icon, IconName};

/// Ids of deacons marked present for `activity` on `date` (date prefix match,
/// since stored dates are ISO datetimes "YYYY-MM-DDTHH…").
pub(super) fn present_ids(state: &AssistantState, activity: &str, date: &str) -> Vec<String> {
    if activity.is_empty() {
        return Vec::new();
    }
    state
        .attendance
        .get()
        .into_iter()
        .filter_map(|rec| {
            let act = rec.get("activityTypeId").and_then(|v| v.as_str())?;
            if act != activity {
                return None;
            }
            let rec_date = rec.get("date").and_then(|v| v.as_str())?;
            if !rec_date.starts_with(date) {
                return None;
            }
            rec.get("deaconId")
                .and_then(|v| v.as_str())
                .map(String::from)
        })
        .collect()
}

/// Presence counts for the last 4 weeks (ISO-week buckets) for one deacon.
fn sparkline_weeks(state: &AssistantState, deacon_id: &str) -> Vec<u32> {
    let mut weeks: Vec<u32> = vec![0; 4];
    let today = js_sys::Date::new_0();
    for rec in state.attendance.get() {
        let rid = rec.get("deaconId").and_then(|v| v.as_str());
        if rid != Some(deacon_id) {
            continue;
        }
        let Some(dstr) = rec.get("date").and_then(|v| v.as_str()) else {
            continue;
        };
        let Some(day) = dstr.get(8..10).and_then(|s| s.parse::<i32>().ok()) else {
            continue;
        };
        let Some(mon) = dstr.get(5..7).and_then(|s| s.parse::<i32>().ok()) else {
            continue;
        };
        // days-ago by approximation over the current month view
        let now_day = today.get_date() as i32;
        let now_mon = today.get_month() as i32 + 1;
        let mut diff = (now_mon - mon) * 30 + (now_day - day);
        if diff < 0 {
            diff = 0;
        }
        let bucket = diff / 7;
        if bucket < 4 {
            weeks[3 - bucket as usize] += 1;
        }
    }
    weeks
}

#[component]
pub(super) fn DeaconList(
    state: AssistantState,
    filtered: Arc<dyn Fn() -> Vec<User> + Send + Sync>,
    present: Arc<dyn Fn() -> Vec<String> + Send + Sync>,
    toggle: Arc<dyn Fn(User) + Send + Sync>,
    loading_id: RwSignal<Option<String>>,
    selected_activity: RwSignal<String>,
) -> impl IntoView {
    let empty_activity = move || selected_activity.get().is_empty();
    view! {
        <div class="dd-card ast-list-card">
            {move || {
                let rows = filtered();
                if rows.is_empty() {
                    return view! {
                        <EmptyState icon=IconName::Users hint="لا يوجد شمامسة مطابقون لهذه الفلاتر."/>
                    }.into_any();
                }
                let present_now = present();
                let toggle_rows = toggle.clone();
                let mapped = rows.into_iter().map(move |deacon| {
                    let uid = deacon.id.clone().unwrap_or_default();
                    let is_present = present_now.contains(&uid);
                    let busy = move || loading_id.get().is_some();
                    let weeks = sparkline_weeks(&state, &uid);
                    let row_toggle = toggle_rows.clone();
                    let uid_for_toggle = uid.clone();
                    view! {
                        <div class="ast-row" class:present=is_present>
                            <span class="ast-row-name">
                                {deacon.full_name.clone().unwrap_or_default()}
                            </span>
                            <span class="ast-spark" aria-label="حضور آخر أربعة أسابيع">
                                {weeks
                                    .into_iter()
                                    .map(|w| view! { <i class="ast-spark-bar" style=format!("--h: {}px", (w * 8 + 2))></i> })
                                    .collect::<Vec<_>>()}
                            </span>
                            <button type="button"
                                class=move || if is_present { "ast-toggle on" } else { "ast-toggle" }
                                disabled=busy()
                                title=if is_present { "إلغاء الحضور" } else { "تسجيل حضور" }
                                on:click=move |_| {
                                    if let Some(d) = state.deacons.get().into_iter()
                                        .find(|d| d.id.as_deref() == Some(uid_for_toggle.as_str()))
                                    {
                                        row_toggle(d);
                                    }
                                }>
                                {if is_present {
                                    view! { <Icon name=IconName::Check size=16/> }.into_any()
                                } else {
                                    view! { <Icon name=IconName::Plus size=16/> }.into_any()
                                }}
                            </button>
                        </div>
                    }
                }).collect::<Vec<_>>();
                view! { <div class="ast-rows">{mapped}</div> }.into_any()
            }}
            {move || empty_activity().then(|| view! {
                <p class="ast-hint">"اختر النشاط لبدء تسجيل الحضور."</p>
            })}
        </div>
    }
}
