//! ChorusAdminDashboard — plan §7 `/admin/chorus` row: 8 tabs parity
//! (deacons / attendance / subscriptions / servants / study / quizzes /
//! leaderboard / broadcast), khorus-scoped via the group switcher for
//! chorus_admin (assigned khoruses only) and all khoruses for admin.

mod attendance_tab;
mod broadcast_tab;
mod deacons_tab;
mod leaderboard_tab;
mod lists_tabs;
mod servants_tab;
mod state;
mod subs_tab;

use leptos::prelude::*;

use stmary_core::model::user::User;
use stmary_core::roles::Role;

use crate::store::auth::AuthStore;
use crate::store::group::GroupStore;
use crate::store::toasts::Toasts;
use crate::ui::confetti::Confetti;
use crate::ui::icon::{Icon, IconName};
use crate::ui::skeleton::{Skeleton, SkeletonKind};
use crate::ui::stat_card::StatCard;
use crate::ui::tabs::{TabItem, Tabs};

use attendance_tab::AttendanceTab;
use broadcast_tab::BroadcastTab;
use deacons_tab::DeaconsTab;
use leaderboard_tab::LeaderboardTab;
use lists_tabs::{QuizzesTab, StudyTab};
use servants_tab::ServantsTab;
use state::ChorusState;
use subs_tab::SubsTab;

/// The 8 tab labels (live TABS order verbatim).
fn chorus_tabs() -> Vec<TabItem> {
    [
        "الشمامسة",
        "الحضور",
        "الاشتراكات",
        "الخدام",
        "المواد الدراسية",
        "الاختبارات",
        "المتصدرون",
        "بث إشعار",
    ]
    .iter()
    .map(|t| (*t).into())
    .collect()
}

/// Route wrapper for the `/admin/chorus` render arm (render.rs): the
/// AdminRoute guard (admin | assistant | chorus_admin → dashboard,
/// anything else → forbidden card + toast + `/` redirect) — live App.tsx
/// mounts `ChorusAdminDashboard` inside `<AdminRoute>` verbatim.
#[component]
pub fn ChorusAdminRoute() -> impl IntoView {
    let auth: AuthStore = expect_context();
    view! {
        {move || match auth.user.get() {
            None => view! {
                <div class="center-screen"><Skeleton kind=SkeletonKind::Card/></div>
            }
            .into_any(),
            Some(u) if crate::router::admin_access(Some(&u)) => view! {
                <ChorusAdminDashboard user=u.clone()/>
            }
            .into_any(),
            Some(_) => crate::pages::admin::forbidden_once(),
        }}
    }
}

#[component]
pub fn ChorusAdminDashboard(user: User) -> impl IntoView {
    let groups: GroupStore = expect_context();
    let toasts: Toasts = expect_context();
    let state = ChorusState::start(&groups);

    let staff_id = user.id.clone().unwrap_or_default();
    let staff_name = user.full_name.clone().unwrap_or_default();
    let tab: RwSignal<usize> = RwSignal::new(0);
    let confetti: RwSignal<bool> = RwSignal::new(false);

    let deacons_n: RwSignal<i64> = RwSignal::new(0);
    let today_n: RwSignal<i64> = RwSignal::new(0);
    let paid_n: RwSignal<i64> = RwSignal::new(0);
    let quizzes_n: RwSignal<i64> = RwSignal::new(0);
    Effect::new(move |_| {
        deacons_n.set(state.deacons.get().len() as i64);
        today_n.set(state.today_attendance_count() as i64);
        paid_n.set(
            state
                .subs
                .get()
                .iter()
                .filter(|s| s.paid.unwrap_or(false))
                .count() as i64,
        );
        quizzes_n.set(
            state
                .quizzes
                .get()
                .iter()
                .filter(|q| q.get("active").and_then(|v| v.as_bool()).unwrap_or(true))
                .count() as i64,
        );
    });

    let collected = move || {
        let amount = {
            let gid = groups.active_group_id.get();
            groups
                .find(&gid)
                .and_then(|g| g.settings)
                .and_then(|s| s.monthly_subscription_amount)
                .unwrap_or(30)
        };
        paid_n.get_untracked() * amount
    };

    let group_name = groups
        .find_untracked(&groups.active_group_id.get_untracked())
        .and_then(|g| g.name)
        .unwrap_or_else(|| "الخورس الحالي".into());
    let group_desc = groups
        .find_untracked(&groups.active_group_id.get_untracked())
        .and_then(|g| g.description)
        .unwrap_or_else(|| {
            "إدارة الشمامسة والخدام والقداسات والألحان والاشتراكات لهذا الخورس".into()
        });
    let group_color = groups
        .find_untracked(&groups.active_group_id.get_untracked())
        .and_then(|g| g.color)
        .unwrap_or_else(|| "#4F46E5".into());
    let group_icon = groups
        .find_untracked(&groups.active_group_id.get_untracked())
        .and_then(|g| g.icon)
        .unwrap_or_default();
    let month_key = state::month_key_now();
    let today = state::today_str();

    view! {
        <div class="dd-page ch-page" style=format!("--khorus: {}", group_color)>
            // hero
            <div class="dd-card reveal ch-hero">
                <span class="ch-hero-icon">{group_icon.clone()}</span>
                <div>
                    <div class="subs-chips">
                        <span class="chip gold">"لوحة أدمن الخورس"</span>
                        {if user.role == Some(Role::ChorusAdmin) {
                            view! { <span class="chip">"خاص بخوارسك المسندة"</span> }
                        } else {
                            view! { <span class="chip">"إدارة كاملة (مدير النظام)"</span> }
                        }}
                    </div>
                    <h1 class="adm-title">{group_name.clone()}</h1>
                    <p class="adm-sub">{group_desc.clone()}</p>
                </div>
            </div>
            // stats row
            <div class="adm-stats">
                <StatCard icon=IconName::Users label="إجمالي الشمامسة" value=deacons_n/>
                <StatCard icon=IconName::UserCheck label=format!("حضور اليوم ({today})") value=today_n/>
                <StatCard icon=IconName::CreditCard
                    label=format!("اشتراكات مسددة {month_key} • {} ج", collected())
                    value=paid_n/>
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
                        <Tabs items=chorus_tabs() selected=tab/>
                        <div class="dd-tab-content">
                            {move || match tab.get() {
                                0 => view! {
                                    <DeaconsTab state=state2 staff_id=sid.clone() groups=groups
                                        toasts=toasts confetti=confetti/>
                                }.into_any(),
                                1 => view! {
                                    <AttendanceTab state=state2 staff_id=sid.clone()
                                        staff_name=sname.clone() groups=groups toasts=toasts/>
                                }.into_any(),
                                2 => view! {
                                    <SubsTab state=state2 staff_id=sid.clone()
                                        staff_name=sname.clone() groups=groups toasts=toasts/>
                                }.into_any(),
                                3 => view! { <ServantsTab state=state2 groups=groups toasts=toasts/> }.into_any(),
                                4 => view! { <StudyTab state=state2/> }.into_any(),
                                5 => view! { <QuizzesTab state=state2/> }.into_any(),
                                6 => view! { <LeaderboardTab state=state2/> }.into_any(),
                                _ => view! {
                                    <BroadcastTab state=state2 staff_id=sid.clone()
                                        staff_name=sname.clone() groups=groups toasts=toasts/>
                                }.into_any(),
                            }}
                        </div>
                    </div>
                }.into_any()
            }}
            <Confetti show=confetti count=80 seed=23/>
        </div>
    }
}
