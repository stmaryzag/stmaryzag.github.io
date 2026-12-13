//! AssistantDashboard — plan §7 dashboards row (4 tabs parity): attendance
//! quick toggle/bulk, subscriptions toggle, points award/undo, group stats —
//! plus the reminder push button (subscriptions tab). The role dispatch for
//! `assistant` lands here from `/`.

mod attendance_list;
mod attendance_tab;
mod points_tab;
mod state;
mod stats_tab;
mod subs_tab;

use leptos::prelude::*;

use stmary_core::model::user::User;

use crate::router::RouterCtx;
use crate::store::group::GroupStore;
use crate::store::toasts::Toasts;
use crate::ui::confetti::Confetti;
use crate::ui::icon::{Icon, IconName};
use crate::ui::skeleton::{Skeleton, SkeletonKind};
use crate::ui::stat_card::StatCard;
use crate::ui::tabs::{TabItem, Tabs};

use attendance_tab::AttendanceTab;
use points_tab::PointsTab;
use state::AssistantState;
use stats_tab::StatsTab;
use subs_tab::SubsTab;

/// The 4 tab labels (live TABS order verbatim).
fn asst_tabs() -> Vec<TabItem> {
    ["تسجيل الحضور", "الاشتراكات", "النقاط", "إحصائيات"]
        .iter()
        .map(|t| (*t).into())
        .collect()
}

#[component]
pub fn AssistantDashboard(user: User) -> impl IntoView {
    let groups: GroupStore = expect_context();
    let toasts: Toasts = expect_context();
    let router: RouterCtx = expect_context();
    let state = AssistantState::start(&groups);

    let staff_id = user.id.clone().unwrap_or_default();
    let staff_name = user.full_name.clone().unwrap_or_default();
    let tab: RwSignal<usize> = RwSignal::new(0);
    let confetti: RwSignal<bool> = RwSignal::new(false);

    // ---- live stat signals (hero cards) ----
    let deacons_n: RwSignal<i64> = RwSignal::new(0);
    let present_n: RwSignal<i64> = RwSignal::new(0);
    let paid_n: RwSignal<i64> = RwSignal::new(0);
    let quizzes_n: RwSignal<i64> = RwSignal::new(0);
    Effect::new(move |_| {
        deacons_n.set(state.deacons.get().len() as i64);
        paid_n.set(
            state
                .subs
                .get()
                .iter()
                .filter(|s| s.paid.unwrap_or(false))
                .count() as i64,
        );
        quizzes_n.set(state.active_quizzes.get() as i64);
        present_n.set(present_count(&state) as i64);
    });

    let group_name = groups
        .find_untracked(&groups.active_group_id.get_untracked())
        .and_then(|g| g.name)
        .unwrap_or_else(|| "الخورس الرئيسي".into());
    let (_, sub_points) = {
        // Mount-constant read (group settings preferred, system fallback).
        let g = groups.find_untracked(&groups.active_group_id.get_untracked());
        (
            (),
            g.and_then(|g| g.settings)
                .and_then(|s| s.subscription_points)
                .unwrap_or(300),
        )
    };

    view! {
        <div class="dd-page asst-page">
            // hero
            <div class="dd-card reveal ast-hero">
                <div>
                    <div class="subs-chips">
                        <span class="chip gold"><Icon name=IconName::Sparkles size=12/>"بوابة الخادم"</span>
                        <span class="chip">{group_name.clone()}</span>
                        <span class="chip gold">{format!("+{sub_points} نقطة عند دفع الاشتراك")}</span>
                    </div>
                    <h1 class="adm-title">"لوحة تحكم الخادم"</h1>
                    <p class="adm-sub">"تسجيل الحضور السريع، تحصيل الاشتراك، وإدارة نقاط الخورس."</p>
                </div>
            </div>
            // stats row
            <div class="adm-stats">
                <StatCard icon=IconName::Users label="إجمالي الشمامسة" value=deacons_n/>
                <StatCard icon=IconName::UserCheck label="الحاضرون اليوم" value=present_n/>
                <StatCard icon=IconName::CreditCard label="مدفوع هذا الشهر" value=paid_n/>
                <StatCard icon=IconName::Zap label="اختبارات نشطة" value=quizzes_n/>
            </div>
            {move || {
                let err = state.error.get();
                (!err.is_empty()).then(|| view! {
                    <div class="adm-error-banner">
                        <Icon name=IconName::AlertCircle size=18/>
                        <span class="adm-error-text">{err}</span>
                    </div>
                })
            }}
            // tabs
            {move || {
                if !state.loaded.get() {
                    return view! { <Skeleton kind=SkeletonKind::Card/> }.into_any();
                }
                let state2 = state;
                let (sid, sname) = (staff_id.clone(), staff_name.clone());
                view! {
                    <div class="dd-tabs">
                        <Tabs items=asst_tabs() selected=tab/>
                        <div class="dd-tab-content">
                            {move || match tab.get() {
                                0 => view! {
                                    <AttendanceTab
                                        state=state2
                                        staff_id=sid.clone()
                                        staff_name=sname.clone()
                                        groups=groups
                                        toasts=toasts
                                        confetti=confetti
                                    />
                                }.into_any(),
                                1 => view! {
                                    <SubsTab
                                        state=state2
                                        staff_id=sid.clone()
                                        staff_name=sname.clone()
                                        groups=groups
                                        toasts=toasts
                                        confetti=confetti
                                    />
                                }.into_any(),
                                2 => view! {
                                    <PointsTab
                                        state=state2
                                        staff_id=sid.clone()
                                        groups=groups
                                        toasts=toasts
                                        confetti=confetti
                                    />
                                }.into_any(),
                                _ => view! {
                                    <StatsTab state=state2 groups=groups
                                        present=present_count(&state2)/>
                                }.into_any(),
                            }}
                        </div>
                    </div>
                }.into_any()
            }}
            // floating quick actions (live parity)
            {let (r1, r2, r3) = (
                router.clone(),
                router.clone(),
                router.clone(),
            );
            view! { <div class="ast-fab">
                <button type="button" class="btn btn-primary"
                    on:click=move |_| r1.navigate("/admin/users")>
                    <Icon name=IconName::Plus size=16/>"إضافة شماس"
                </button>
                <button type="button" class="btn btn-soft"
                    on:click=move |_| r2.navigate("/admin/notifications")>
                    <Icon name=IconName::Send size=16/>"إرسال إشعار"
                </button>
                <button type="button" class="btn btn-soft"
                    on:click=move |_| r3.navigate("/admin/chorus")>
                    <Icon name=IconName::Layers size=16/>"إدارة الخورس"
                </button>
            </div> } }
            <Confetti show=confetti count=50 seed=13/>
        </div>
    }
}

/// Distinct deacons with an attendance record dated today (hero card + stats).
fn present_count(state: &AssistantState) -> usize {
    let today = state::today_str();
    let mut ids: Vec<String> = state
        .attendance
        .get()
        .iter()
        .filter(|r| {
            r.get("date")
                .and_then(|v| v.as_str())
                .is_some_and(|d| d.starts_with(&today))
        })
        .filter_map(|r| {
            r.get("deaconId")
                .and_then(|v| v.as_str())
                .map(str::to_string)
        })
        .collect();
    ids.sort();
    ids.dedup();
    ids.len()
}
