//! `/admin/attendance` — FastAttendance.tsx parity (plan §7): activity +
//! date pickers (quick mode قداس الأحد), the `assignedAssistantId` assistant
//! filter, search, the OPTIMISTIC one-tap toggle grid with the 300ms undo
//! snackbar (`rows.rs`), bulk mark/unmark of the filtered set (`bulk.rs`)
//! and the 4-week liturgical sparkline per deacon (`state.rs` sparkline).

pub(crate) mod bulk;
pub(crate) mod rows;
pub(crate) mod state;

use leptos::prelude::*;

use crate::store::auth::AuthStore;
use crate::store::group::GroupStore;
use crate::store::toasts::Toasts;
use crate::ui::date_input::DateInput;
use crate::ui::empty_state::EmptyState;
use crate::ui::icon::{Icon, IconName};
use crate::ui::select::Select;
use crate::ui::skeleton::{Skeleton, SkeletonKind};

use super::activities::support::seed_default_activities;
use super::forbidden_once;
use super::staff_user;
use state::FastState;

/// The 4 tab-less quick-mode presets (the live quick chips).
const QUICK_ACTIVITY_HINT: &str = "قداس الأحد";

#[component]
pub fn AttendancePage() -> impl IntoView {
    let auth: AuthStore = expect_context();
    let Some(user) = staff_user(&auth) else {
        return forbidden_once();
    };
    let groups: GroupStore = expect_context();
    let toasts: Toasts = expect_context();

    let staff_id = user.id.clone().unwrap_or_default();
    let staff_name = user.full_name.clone().unwrap_or_default();
    let state = FastState::start(&groups);

    let selected_activity: RwSignal<String> = RwSignal::new(String::new());
    let date: RwSignal<String> = RwSignal::new(state::today_str());
    let assistant_filter: RwSignal<String> = RwSignal::new("all".into());
    let search: RwSignal<String> = RwSignal::new(String::new());
    let quick_mode: RwSignal<bool> = RwSignal::new(true);
    // Seed-defaults busy guard (the empty-state action).
    let seed_busy: RwSignal<bool> = RwSignal::new(false);

    // Stage-g polish: with zero activities the page can't record anything —
    // show the proper EmptyState (icon + hint + seed-defaults action) instead
    // of bare dark panels. Seeding rides the shared activities-page flow.
    let seed_action = move |_: leptos::ev::MouseEvent| {
        let gid = groups.active_group_id.get_untracked();
        seed_default_activities(gid, toasts, seed_busy);
    };

    // Default the activity to قداس الأحد / first (the live effect parity) —
    // quick mode keeps the mass + today selected.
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
                .find(|a| {
                    a.name
                        .as_deref()
                        .unwrap_or_default()
                        .contains(QUICK_ACTIVITY_HINT)
                })
                .or_else(|| acts.first())
                .and_then(|a| a.id.clone())
                .unwrap_or_default(),
        );
    });

    // Quick mode keeps (قداس الأحد, today) on toggle-on.
    Effect::new(move |_| {
        if !quick_mode.get() {
            return;
        }
        date.set(state::today_str());
        let acts = state.activities.get();
        if let Some(mass) = acts.iter().find(|a| {
            a.name
                .as_deref()
                .unwrap_or_default()
                .contains(QUICK_ACTIVITY_HINT)
        }) {
            if let Some(id) = mass.id.clone() {
                selected_activity.set(id);
            }
        }
    });

    let activity_opts = move || {
        let mut opts: Vec<(String, String)> = state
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
            .collect();
        if opts.is_empty() {
            opts.push((String::new(), "لا توجد أنشطة".into()));
        }
        opts
    };

    let assistant_opts = move || {
        let mut opts = vec![
            ("all".to_string(), "كل الخدام (بلا فلتر)".to_string()),
            (String::new(), "بلا خادم مسند".to_string()),
        ];
        opts.extend(state.assistants.get().into_iter().filter_map(|a| {
            let id = a.id?;
            Some((id, a.full_name.unwrap_or_default()))
        }));
        opts
    };

    view! {
        <div class="dd-page fa-page">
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
                <span class="req-header-icon gold"><Icon name=IconName::CalendarCheck/></span>
                <div>
                    <h1 class="adm-title">"الحضور السريع"</h1>
                    <p class="adm-sub">"اضغط على الشماس لتسجيل حضوره — نقاطه ومكافآت الافتقاد تُحسب تلقائياً"</p>
                </div>
                <button type="button"
                    class=move || if quick_mode.get() { "btn btn-primary" } else { "btn btn-soft" }
                    on:click=move |_| quick_mode.update(|q| *q = !*q)>
                    <Icon name=IconName::Zap size=14/>
                    {move || if quick_mode.get() { "وضع سريع: قداس الأحد" } else { "تشغيل الوضع السريع" }}
                </button>
            </div>
            // controls / empty states
            {move || {
                if !state.loaded.get() {
                    return view! { <Skeleton kind=SkeletonKind::Card/> }.into_any();
                }
                if state.activities.get().is_empty() {
                    return view! {
                        <div class="dd-card">
                            <EmptyState
                                icon=IconName::CalendarCheck
                                hint="لا توجد أنشطة في هذا الخورس بعد — زرع حزمة القداسات الافتراضية للبدء بتسجيل الحضور."
                                action_label="زرع الأنشطة الافتراضية"
                                on_action=Box::new(seed_action)
                            />
                        </div>
                    }.into_any();
                }
                if state.deacons.get().is_empty() {
                    return view! {
                        <div class="dd-card">
                            <EmptyState icon=IconName::CalendarCheck hint="لا يوجد شمامسة في هذا الخورس."/>
                        </div>
                    }.into_any();
                }
                view! {
                    <div class="dd-card reveal ast-ctl">
                        <div class="ast-ctl-row">
                            <Select value=selected_activity options=activity_opts() aria_label="النشاط"/>
                            <DateInput value=date label="التاريخ"/>
                            <Select value=assistant_filter options=assistant_opts() aria_label="خادم المسؤول"/>
                        </div>
                        <input class="input" type="text" placeholder="ابحث باسم الشماس…"
                            prop:value=move || search.get()
                            on:input=move |ev| search.set(event_target_value(&ev))/>
                    </div>
                }.into_any()
            }}
            // bulk + rows (hidden until activities exist — the empty state
            // above carries the message until the pack is seeded)
            {move || {
                if !state.loaded.get() {
                    return view! { <Skeleton kind=SkeletonKind::Lines/> }.into_any();
                }
                if state.activities.get().is_empty() {
                    return ().into_any();
                }
                let (sid, sname) = (staff_id.clone(), staff_name.clone());
                view! {
                    <bulk::BulkBar
                        state=state
                        groups=groups
                        toasts=toasts
                        staff_id=sid.clone()
                        staff_name=sname.clone()
                        selected_activity=selected_activity
                        date=date
                        assistant_filter=assistant_filter
                        search=search/>
                    <rows::DeaconRows
                        state=state
                        groups=groups
                        toasts=toasts
                        staff_id=sid
                        staff_name=sname
                        selected_activity=selected_activity
                        date=date
                        assistant_filter=assistant_filter
                        search=search/>
                }.into_any()
            }}
            <rows::UndoSnackbar state=state toasts=toasts/>
        </div>
    }
    .into_any()
}
