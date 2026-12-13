//! AdminDashboard — plan §7 "dashboards" row, **SIMPLIFIED per user request**
//! (live AdminDashboard.tsx parity): one flat page — 4 live stat cards
//! (members / attendance today / month subscriptions / pending requests),
//! 6 quick actions (إضافة شماس deep-links `#/admin/users?add=1`), the alert
//! row (unpaid / 14-day inactive / pending — each deep-linked), khorus chips
//! in the header (KhorusSwitcher — switches the whole dashboard scope), the
//! members table with the ONE-CLICK khorus transfer select (`members.rs` +
//! `transfer.rs`), birthdays (`birthdays.rs`) and the recent-activity +
//! top-3 side sections (`side.rs`). Data: [`state::AdminState`].

mod birthdays;
mod derive;
mod member_row;
mod members;
mod side;
mod state;
mod transfer;

use std::sync::Arc;

use leptos::prelude::*;

use stmary_core::model::user::User;
use stmary_core::timeutil::{month_name_ar, WEEKDAYS_AR};

use crate::router::RouterCtx;
use crate::store::group::GroupStore;
use crate::store::toasts::Toasts;
use crate::ui::icon::{Icon, IconName};
use crate::ui::khorus_switcher::KhorusSwitcher;
use crate::ui::stat_card::StatCard;

use birthdays::Birthdays;
use members::MembersSection;
use side::{ActivityFeed, Top3};
use state::AdminState;

/// The 6 quick actions (live order + labels; الطلبات carries the count).
fn quick_actions(pending: usize) -> Vec<(IconName, String, String, bool)> {
    let requests = if pending > 0 {
        format!("الطلبات ({pending})")
    } else {
        "الطلبات".into()
    };
    vec![
        (
            IconName::Plus,
            "إضافة شماس".into(),
            "/admin/users?add=1".into(),
            true,
        ),
        (
            IconName::UserCheck,
            "تسجيل حضور".into(),
            "/admin/attendance".into(),
            false,
        ),
        (IconName::Clock, requests, "/admin/requests".into(), false),
        (
            IconName::CreditCard,
            "الاشتراكات".into(),
            "/admin/subscriptions".into(),
            false,
        ),
        (
            IconName::Star,
            "إضافة نقاط".into(),
            "/admin/points".into(),
            false,
        ),
        (
            IconName::Send,
            "إرسال إشعار".into(),
            "/admin/notifications".into(),
            false,
        ),
    ]
}

/// Arabic today label ("الأحد 4 يناير" — live toLocaleDateString composite).
fn today_label() -> String {
    let d = js_sys::Date::new_0();
    let weekday = WEEKDAYS_AR
        .get(d.get_day() as usize)
        .copied()
        .unwrap_or_default();
    let month = month_name_ar(d.get_month() + 1).unwrap_or_default();
    format!("{} {} {}", weekday, d.get_date(), month)
}

#[component]
pub fn AdminDashboard(user: User) -> impl IntoView {
    let groups: GroupStore = expect_context();
    let toasts: Toasts = expect_context();
    let router: RouterCtx = expect_context();
    let admin_uid = user.id.clone().unwrap_or_default();
    let effective = groups.resolve_effective_group_id(Some(&user));
    let state = AdminState::start(&user, &effective);

    // Re-scope the whole dashboard when the chips switch khorus.
    let groups_eff = groups;
    Effect::new(move |prev: Option<String>| {
        let gid = groups_eff.resolve_effective_group_id(Some(&user));
        if prev.is_some() && prev != Some(gid.clone()) {
            state.reinstall(&gid);
        }
        gid
    });

    // 4 live count-up stat signals.
    let members_n: RwSignal<i64> = RwSignal::new(0);
    let present_n: RwSignal<i64> = RwSignal::new(0);
    let paid_n: RwSignal<i64> = RwSignal::new(0);
    let pending_n: RwSignal<i64> = RwSignal::new(0);
    let s = state;
    Effect::new(move |_| members_n.set(s.deacons().len() as i64));
    let s = state;
    Effect::new(move |_| present_n.set(s.present_today_ids().len() as i64));
    let s = state;
    Effect::new(move |_| paid_n.set(s.paid_sub_ids().len() as i64));
    let s = state;
    Effect::new(move |_| pending_n.set(s.requests.get().len() as i64));

    let sub_label = format!(
        "اشتراكات {}",
        month_name_ar(js_sys::Date::new_0().get_month() + 1).unwrap_or_default()
    );
    let header_today = today_label();
    let quick_router = router.clone();
    let alert_router = router.clone();
    let switch_groups = groups.groups;
    let active_gid = groups.active_group_id;
    let set_active: Arc<dyn Fn(String) + Send + Sync> =
        Arc::new(move |gid: String| groups.set_active(&gid));

    view! {
        <div class="dd-page adm-page">
            // visible error banner (live dashboardError parity)
            {move || {
                let err = state.error.get();
                if err.is_empty() {
                    return view! { <span/> }.into_any();
                }
                view! {
                    <div class="adm-error-banner">
                        <Icon name=IconName::AlertCircle size=18/>
                        <span class="adm-error-text">{err}</span>
                        <button type="button" class="adm-error-close" aria-label="إغلاق التنبيه"
                            on:click=move |_| state.error.set(String::new())>
                            "✕"
                        </button>
                    </div>
                }.into_any()
            }}
            // header: title + khorus chips
            <div class="dd-card reveal adm-header">
                <div class="adm-header-main">
                    <h1 class="adm-title">
                        {move || format!(
                            "لوحة الإدارة — {}",
                            groups.find(&state.group_id.get())
                                .and_then(|g| g.name)
                                .unwrap_or_else(|| "الخورس الحالي".into()),
                        )}
                    </h1>
                    <p class="adm-sub">
                        {format!("{header_today} · بيانات مباشرة (لا تحتاج تحديثاً يدوياً)")}
                    </p>
                </div>
                {move || {
                    let on_select = set_active.clone();
                    view! {
                        <KhorusSwitcher
                            groups=switch_groups.get()
                            active=active_gid
                            on_select=on_select/>
                    }
                }}
            </div>
            // 4 stat cards
            <div class="adm-stats">
                <StatCard icon=IconName::Users label="شمامسة الخورس" value=members_n/>
                <StatCard icon=IconName::UserCheck label="حضور اليوم" value=present_n/>
                <StatCard icon=IconName::CreditCard label=sub_label.clone() value=paid_n/>
                <StatCard icon=IconName::Clock label="طلبات معلقة" value=pending_n/>
            </div>
            // 6 quick actions
            <div class="dd-card reveal adm-quick-card">
                <h3 class="adm-section-title">"إجراءات سريعة"</h3>
                <div class="adm-quick-grid">
                    {move || {
                        let pending = state.requests.get().len();
                        quick_actions(pending)
                            .into_iter()
                            .map(|(icon, label, path, primary)| {
                                let router = quick_router.clone();
                                view! {
                                    <button type="button"
                                        class=if primary { "adm-quick primary" } else { "adm-quick" }
                                        on:click=move |_| router.navigate(&path)>
                                        <Icon name=icon/>
                                        <span class="adm-quick-label">{label}</span>
                                    </button>
                                }
                            })
                            .collect_view()
                    }}
                </div>
            </div>
            // members table (with the one-click khorus transfer select)
            <MembersSection state=state groups=groups toasts=toasts router=router.clone()/>
            // alert row (each deep-linked)
            {move || {
                let unpaid = state.unpaid_count();
                let inactive = state.inactive_deacon_count();
                let pending = state.requests.get().len();
                let mut alerts: Vec<(&'static str, IconName, &'static str, String)> = Vec::new();
                if unpaid > 0 {
                    alerts.push((
                        "danger",
                        IconName::CreditCard,
                        "/admin/subscriptions",
                        format!("{unpaid} اشتراك غير مسدد — متابعة التحصيل"),
                    ));
                }
                if inactive > 0 {
                    alerts.push((
                        "warning",
                        IconName::UserCheck,
                        "/admin/attendance",
                        format!("{inactive} شماس بلا حضور منذ أسبوعين"),
                    ));
                }
                if pending > 0 {
                    alerts.push((
                        "info",
                        IconName::Clock,
                        "/admin/requests",
                        format!("{pending} طلب تسجيل بانتظار المراجعة"),
                    ));
                }
                if alerts.is_empty() {
                    return view! { <span/> }.into_any();
                }
                view! {
                    <div class="adm-alerts">
                        {alerts
                            .into_iter()
                            .map(|(tone, icon, path, text)| {
                                let router = alert_router.clone();
                                view! {
                                    <button type="button" class=format!("adm-alert {tone}")
                                        on:click=move |_| router.navigate(path)>
                                        <Icon name=icon size=14/>
                                        {text}
                                    </button>
                                }
                            })
                            .collect_view()}
                    </div>
                }.into_any()
            }}
            // birthdays (today + upcoming-7)
            <Birthdays state=state admin_uid=admin_uid.clone() toasts=toasts/>
            // recent activity + top-3 XP
            <div class="adm-two">
                <ActivityFeed state=state/>
                <Top3 state=state router=router.clone()/>
            </div>
        </div>
    }
}
