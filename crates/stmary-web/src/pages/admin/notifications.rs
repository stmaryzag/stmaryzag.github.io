//! `/admin/notifications` — ManageNotifications.tsx parity (plan §7): three
//! tabs — instant (`instant.rs`), scheduled (`scheduled.rs`, server
//! `send_after` + sent/actualSentAt on 2xx + the dispatch-on-load fallback),
//! recurring (`recurring.rs`, dayOfWeek+time+audience+active with the
//! ISO-week dedupe dispatch). The dispatch-on-load engine (state.rs) runs
//! silently on mount (live parity) and via the manual "توزيع الآن" button.

pub(crate) mod instant;
pub(crate) mod recurring;
pub(crate) mod scheduled;
pub(crate) mod state;

use leptos::prelude::*;

use crate::store::auth::AuthStore;
use crate::store::group::GroupStore;
use crate::store::toasts::Toasts;
use crate::ui::icon::{Icon, IconName};
use crate::ui::skeleton::{Skeleton, SkeletonKind};
use crate::ui::tabs::{TabItem, Tabs};

use super::forbidden_once;
use super::staff_user;
use instant::InstantTab;
use recurring::RecurringTab;
use scheduled::ScheduledTab;
use state::{dispatch_notifications, NotifState};

fn notif_tabs() -> Vec<TabItem> {
    ["إرسال فوري", "مجدول", "أسبوعي ثابت"]
        .iter()
        .map(|t| (*t).into())
        .collect()
}

#[component]
pub fn NotificationsPage() -> impl IntoView {
    let auth: AuthStore = expect_context();
    let Some(user) = staff_user(&auth) else {
        return forbidden_once();
    };
    let groups: GroupStore = expect_context();
    let toasts: Toasts = expect_context();

    let staff_id = user.id.clone().unwrap_or_default();
    let state = NotifState::start(&groups);
    let tab: RwSignal<usize> = RwSignal::new(0);

    // Dispatch-on-load (silent — the live runSilentAutoDispatch parity):
    // scheduled due-docs + recurring weekly, then refresh the lists.
    {
        let (state, groups, toasts) = (state, groups, toasts);
        let ran: RwSignal<bool> = RwSignal::new(false);
        Effect::new(move |_| {
            if ran.get() {
                return;
            }
            ran.set(true);
            let (state2, groups2, toasts2) = (state, groups, toasts);
            leptos::task::spawn_local(async move {
                let out = dispatch_notifications(&state2, &groups2, &toasts2, false).await;
                if out.push_failures > 0 {
                    toasts2.error(
                        "تعذّر التوزيع التلقائي لبعض الإشعارات الفورية (تم التسليم للصندوق فقط)."
                            .to_string(),
                    );
                }
            });
        });
    }

    // Manual dispatch (the live "توزيع الآن" button).
    let dispatch_now = {
        let (state, groups, toasts) = (state, groups, toasts);
        move || {
            if state.dispatching.get_untracked() {
                return;
            }
            state.dispatching.set(true);
            let (state2, groups2, toasts2) = (state, groups, toasts);
            leptos::task::spawn_local(async move {
                let out = dispatch_notifications(&state2, &groups2, &toasts2, true).await;
                if out.dispatched > 0 {
                    toasts2.success(format!(
                        "تم توزيع {} إشعار بنجاح وإرسالها لصناديق وارد المستخدمين ✅",
                        out.dispatched
                    ));
                    if out.push_failures > 0 {
                        toasts2.error(format!(
                            "تنبيه: فشل إرسال {} إشعار push عبر الخادم (تم التسليم للصندوق فقط).",
                            out.push_failures
                        ));
                    }
                } else {
                    toasts2.info("لا توجد إشعارات مجدولة مستحقة في الوقت الحالي.");
                }
                state2.dispatching.set(false);
            });
        }
    };

    view! {
        <div class="dd-page nmc-page">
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
                <span class="req-header-icon gold"><Icon name=IconName::Bell/></span>
                <div>
                    <h1 class="adm-title">"إدارة الإشعارات"</h1>
                    <p class="adm-sub">"إرسال فوري، جدولة لمرة واحدة، وإشعارات أسبوعية ثابتة للخورس النشط"</p>
                </div>
                <button type="button" class="btn btn-soft"
                    disabled=move || state.dispatching.get()
                    on:click=move |_| dispatch_now()>
                    <Icon name=IconName::RefreshCw size=14/>
                    {move || if state.dispatching.get() { "جاري التوزيع…" } else { "توزيع المستحقة الآن" }}
                </button>
            </div>
            // tabs
            {move || {
                if !state.loaded.get() {
                    return view! { <Skeleton kind=SkeletonKind::Card/> }.into_any();
                }
                let (sid, sname_un) = (staff_id.clone(), user.full_name.clone().unwrap_or_default());
                let _ = sname_un;
                view! {
                    <div class="dd-tabs">
                        <Tabs items=notif_tabs() selected=tab/>
                        <div class="dd-tab-content">
                            {move || match tab.get() {
                                0 => view! {
                                    <InstantTab state=state groups=groups toasts=toasts/>
                                }.into_any(),
                                1 => view! {
                                    <ScheduledTab
                                        state=state
                                        groups=groups
                                        toasts=toasts
                                        staff_id=sid.clone()/>
                                }.into_any(),
                                _ => view! {
                                    <RecurringTab
                                        state=state
                                        groups=groups
                                        toasts=toasts
                                        staff_id=sid.clone()/>
                                }.into_any(),
                            }}
                        </div>
                    </div>
                }.into_any()
            }}
        </div>
    }
    .into_any()
}
