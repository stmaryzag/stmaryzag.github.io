//! `/admin/points` — ManualPoints.tsx parity (plan §7): manual ±points with
//! reason, the "نقاط سريعة" keypad mode (±5/10/25 presets + deacon chip
//! picker) in `points/modes.rs`, the admin/assistant guard (no points for
//! staff), and the live recent-20 log with one-click undo (= delete doc,
//! `points/recent.rs`). Write = §5.1 manual entry: addDoc `{deaconId,
//! deaconName, reason, points±, date, addedBy, addedByName, monthKey,
//! groupId, source:'manual', activityTypeId:'manual'}`.

pub(crate) mod modes;
pub(crate) mod recent;

use std::cell::RefCell;

use leptos::prelude::*;

use stmary_core::model::user::User;

use crate::interop::{self, DocEntry, SubGuard};
use crate::store::auth::AuthStore;
use crate::store::group::GroupStore;
use crate::ui::empty_state::EmptyState;
use crate::ui::icon::{Icon, IconName};
use crate::ui::skeleton::{Skeleton, SkeletonKind};

use super::forbidden_once;
use super::staff_user;

thread_local! {
    /// Page listener guards (deacons + points_log of the active khorus).
    static PTS_GUARDS: RefCell<Vec<SubGuard>> = const { RefCell::new(Vec::new()) };
}

/// The store: deacons + the live recent log of the active khorus.
#[derive(Clone, Copy)]
pub(crate) struct PointsState {
    pub deacons: RwSignal<Vec<User>>,
    pub log: RwSignal<Vec<serde_json::Value>>,
    pub error: RwSignal<String>,
    pub loaded: RwSignal<bool>,
}

/// Manual entry doc (§5.1 + the live buildLogEntry fields).
pub(crate) fn manual_entry(
    deacon: &User,
    points: i64,
    reason: &str,
    added_by: &str,
    added_by_name: &str,
    group_id: &str,
) -> serde_json::Value {
    serde_json::json!({
        "deaconId": deacon.id.clone().unwrap_or_default(),
        "deaconName": deacon.full_name.clone().unwrap_or_default(),
        "reason": if reason.trim().is_empty() { "نقاط سريعة" } else { reason.trim() },
        "points": points,
        "date": interop::now_iso(),
        "addedBy": added_by,
        "addedByName": added_by_name,
        "monthKey": interop::now_iso().get(..7).unwrap_or("1970-01").to_string(),
        "groupId": group_id,
        "source": "manual",
        "activityTypeId": "manual",
    })
}

#[component]
pub fn PointsPage() -> impl IntoView {
    let auth: AuthStore = expect_context();
    let Some(user) = staff_user(&auth) else {
        return forbidden_once();
    };
    let groups: GroupStore = expect_context();
    let toasts: crate::store::toasts::Toasts = expect_context();

    let added_by = user.id.clone().unwrap_or_default();
    let added_by_name = user.full_name.clone().unwrap_or_default();
    let gid = groups.resolve_effective_group_id(Some(&user));

    let state = PointsState {
        deacons: RwSignal::new(Vec::new()),
        log: RwSignal::new(Vec::new()),
        error: RwSignal::new(String::new()),
        loaded: RwSignal::new(false),
    };

    // Listeners: deacons + the whole khorus log (recent 20 derive client-side).
    Effect::new(move |prev: Option<String>| {
        let active = groups.active_group_id.get();
        if prev.is_some() && prev != Some(active.clone()) {
            state.deacons.set(Vec::new());
            state.log.set(Vec::new());
            state.loaded.set(false);
        }
        let deacons = state.deacons;
        let loaded = state.loaded;
        let error = state.error;
        let d_guard = interop::subscribe_err(
            "users",
            serde_json::json!({ "wheres": [["role", "==", "deacon"], ["groupId", "==", active]] }),
            move |docs: &[DocEntry]| {
                let mut list: Vec<User> = docs
                    .iter()
                    .filter_map(|d| {
                        let mut v = d.data.clone();
                        if let Some(map) = v.as_object_mut() {
                            map.insert("id".into(), serde_json::json!(d.id));
                        }
                        serde_json::from_value(v).ok()
                    })
                    .collect();
                list.sort_by(|a, b| a.full_name.cmp(&b.full_name));
                deacons.set(list);
                loaded.set(true);
            },
            move |e| {
                leptos::logging::error!("فشل الاشتراك في الشمامسة: {e}");
                error.set("تعذر تحميل قائمة الشمامسة.".into());
            },
        );
        let log = state.log;
        let l_guard = interop::subscribe_err(
            "points_log",
            serde_json::json!({ "wheres": [["groupId", "==", active]] }),
            move |docs: &[DocEntry]| {
                let mut entries: Vec<serde_json::Value> = docs
                    .iter()
                    .map(|d| {
                        let mut v = d.data.clone();
                        if let Some(map) = v.as_object_mut() {
                            map.insert("id".into(), serde_json::json!(d.id));
                        }
                        v
                    })
                    .collect();
                entries.sort_by_key(|e| {
                    std::cmp::Reverse(
                        e.get("date")
                            .and_then(|v| v.as_str())
                            .unwrap_or_default()
                            .to_string(),
                    )
                });
                entries.truncate(20);
                log.set(entries);
            },
            move |e| {
                leptos::logging::error!("فشل الاشتراك في سجل النقاط: {e}");
                error.set(
                    "تعذّر تحميل سجل النقاط — تحقق من الصلاحيات والاتصال ثم أعد المحاولة.".into(),
                );
            },
        );
        PTS_GUARDS.with(|g| {
            *g.borrow_mut() = match (d_guard, l_guard) {
                (Ok(a), Ok(b)) => vec![a, b],
                (Ok(a), Err(_)) => vec![a],
                (Err(_), Ok(b)) => vec![b],
                _ => Vec::new(),
            };
        });
        active
    });

    // ---- manual mode state ----
    let selected: RwSignal<String> = RwSignal::new(String::new());
    let points: RwSignal<String> = RwSignal::new(String::new());
    let reason: RwSignal<String> = RwSignal::new(String::new());
    let busy: RwSignal<bool> = RwSignal::new(false);
    let quick_mode: RwSignal<bool> = RwSignal::new(false);
    let quick_id: RwSignal<String> = RwSignal::new(String::new());
    let quick_reason: RwSignal<String> = RwSignal::new("نقاط سريعة".into());
    let quick_busy: RwSignal<bool> = RwSignal::new(false);

    view! {
        <div class="dd-page pts-page">
            {move || {
                let err = state.error.get();
                (!err.is_empty()).then(|| view! {
                    <div class="adm-error-banner">
                        <Icon name=IconName::AlertCircle size=18/>
                        <span class="adm-error-text">{err}</span>
                    </div>
                })
            }}
            // header
            <div class="dd-card reveal pts-header">
                <span class="req-header-icon gold"><Icon name=IconName::Star/></span>
                <div>
                    <h1 class="adm-title">"إضافة نقاط يدوياً"</h1>
                    <p class="adm-sub">"تصحيح أو إضافة نقاط استثنائية لأي شماس في الخورس النشط"</p>
                </div>
                <button type="button"
                    class=move || if quick_mode.get() { "btn btn-primary" } else { "btn btn-soft" }
                    on:click=move |_| quick_mode.update(|q| *q = !*q)>
                    <Icon name=IconName::Zap size=14/>
                    {move || if quick_mode.get() { "إيقاف النقاط السريعة" } else { "نقاط سريعة" }}
                </button>
            </div>
            // mode card
            {move || {
                if !state.loaded.get() {
                    return view! { <Skeleton kind=SkeletonKind::Lines/> }.into_any();
                }
                if state.deacons.get().is_empty() {
                    return view! {
                        <div class="dd-card">
                            <EmptyState icon=IconName::Star hint="لا يوجد شمامسة في هذا الخورس."/>
                        </div>
                    }.into_any();
                }
                if quick_mode.get() {
                    view! {
                        <modes::QuickCard state=state quick_id=quick_id quick_reason=quick_reason
                            quick_busy=quick_busy added_by=added_by.clone()
                            added_by_name=added_by_name.clone() gid=gid.clone() toasts=toasts/>
                    }.into_any()
                } else {
                    view! {
                        <modes::ManualForm state=state selected=selected points=points
                            reason=reason busy=busy added_by=added_by.clone()
                            added_by_name=added_by_name.clone() gid=gid.clone() toasts=toasts/>
                    }.into_any()
                }
            }}
            // recent 20 + undo
            <recent::RecentPoints state=state toasts=toasts/>
        </div>
    }
    .into_any()
}
