//! Subscriptions tab — AssistantDashboard `subscriptions` tab parity:
//! 4 summary cards (مدفوع / غير مدفوع / المحصّل / المتوقع) + the current
//! month list with the toggle-paid button and the تذكير push for unpaid
//! deacons. The paid toggle reuses the ManageSubscriptions write path
//! (`admin::subscriptions::acts::toggle_payment`).

use leptos::prelude::*;

use stmary_core::model::group::{GroupSettings, SystemSettings};
use stmary_core::model::user::User;

use super::state::{month_key_now, AssistantState};
use crate::interop;
use crate::pages::acts::push::{send_push, PushParams};
use crate::store::group::GroupStore;
use crate::store::toasts::Toasts;
use crate::ui::empty_state::EmptyState;
use crate::ui::icon::{Icon, IconName};
use crate::ui::stat_card::StatCard;

pub(crate) fn amount_points(state: &AssistantState, groups: &GroupStore) -> (i64, i64) {
    let gid = groups.active_group_id.get();
    let settings: GroupSettings = groups
        .find(&gid)
        .and_then(|g| g.settings)
        .unwrap_or_default();
    let amount = settings.monthly_subscription_amount.unwrap_or(30);
    let points = settings
        .subscription_points
        .or(state.system_points.get())
        .unwrap_or(300);
    (amount, points)
}

fn paid_of(state: &AssistantState, deacon_id: &str) -> bool {
    state
        .subs
        .get()
        .iter()
        .any(|s| s.deacon_id.as_deref() == Some(deacon_id) && s.paid.unwrap_or(false))
}

fn sub_of(
    state: &AssistantState,
    deacon_id: &str,
) -> Option<stmary_core::model::activity::Subscription> {
    state
        .subs
        .get()
        .into_iter()
        .find(|s| s.deacon_id.as_deref() == Some(deacon_id))
}

/// Group settings (preferred) → system_settings fallback → defaults.
async fn scoped_afteqad_points(state: &AssistantState, groups: &GroupStore) -> i64 {
    let gid = groups.active_group_id.get_untracked();
    if let Some(g) = groups.find_untracked(&gid).and_then(|g| g.settings) {
        if let Some(p) = g.afteqad_call_points {
            return p;
        }
    }
    if let Some(p) = state.system_points.get_untracked() {
        return p;
    }
    if let Ok(Some(doc)) = interop::get_doc("system_settings/general_config").await {
        if let Ok(cfg) = serde_json::from_value::<SystemSettings>(doc.data) {
            if let Some(p) = cfg.afteqad_call_points {
                return p;
            }
        }
    }
    50
}

/// The current scoped afteqad call points (used by the attendance ctx).
pub(crate) async fn afteqad_points(state: &AssistantState, groups: &GroupStore) -> i64 {
    scoped_afteqad_points(state, groups).await
}

#[component]
pub fn SubsTab(
    state: AssistantState,
    staff_id: String,
    staff_name: String,
    groups: GroupStore,
    toasts: Toasts,
    confetti: RwSignal<bool>,
) -> impl IntoView {
    let busy: RwSignal<Option<String>> = RwSignal::new(None);
    let push_busy: RwSignal<Option<String>> = RwSignal::new(None);

    let paid_n: RwSignal<i64> = RwSignal::new(0);
    let unpaid_n: RwSignal<i64> = RwSignal::new(0);
    let collected: RwSignal<i64> = RwSignal::new(0);
    let expected: RwSignal<i64> = RwSignal::new(0);
    Effect::new(move |_| {
        let deacons = state.deacons.get();
        let paid = deacons
            .iter()
            .filter(|d| paid_of(&state, d.id.as_deref().unwrap_or_default()))
            .count() as i64;
        let (amount, _) = amount_points(&state, &groups);
        paid_n.set(paid);
        unpaid_n.set(deacons.len() as i64 - paid);
        collected.set(paid * amount);
        expected.set(deacons.len() as i64 * amount);
    });

    let month_label = {
        let mkey = month_key_now();
        let m: u32 = mkey
            .get(5..7)
            .and_then(|s| s.parse().ok())
            .unwrap_or_default();
        stmary_core::timeutil::month_name_ar(m)
            .unwrap_or("الشهر")
            .to_string()
    };

    // Toggle paid (same write path as /admin/subscriptions).
    let toggle_paid: std::sync::Arc<dyn Fn(User) + Send + Sync> =
        std::sync::Arc::new(move |deacon: User| {
            if busy.get().is_some() {
                return;
            }
            let uid = deacon.id.clone().unwrap_or_default();
            let name = deacon.full_name.clone().unwrap_or_default();
            busy.set(Some(uid.clone()));
            let currently = paid_of(&state, &uid);
            let (amount, points) = amount_points(&state, &groups);
            let mkey = month_key_now();
            let now = js_sys::Date::new_0();
            let (y, m) = (now.get_full_year() as i64, now.get_month() as i64 + 1);
            let gid = groups.active_group_id.get_untracked();
            let (rid, rname) = (staff_id.clone(), staff_name.clone());
            let toasts2 = toasts;
            let confetti2 = confetti;
            leptos::task::spawn_local(async move {
                match crate::pages::admin::subscriptions::acts::toggle_payment(
                    &deacon, &mkey, y, m, amount, points, currently, &rid, &rname, &gid,
                )
                .await
                {
                    Ok(crate::pages::admin::subscriptions::acts::ToggleOutcome::MarkedPaid) => {
                        confetti2.set(true);
                        toasts2.success(format!(
                            "تم تسجيل دفع {amount} ج لـ {name} (+{points} نقطة) ✨"
                        ));
                    }
                    Ok(_) => {
                        toasts2.info(format!("تم إلغاء سداد اشتراك {name} وخصم نقاط المكافأة"))
                    }
                    Err(e) => toasts2.error(format!("حدث خطأ: {}", e.arabic())),
                }
                busy.set(None);
            });
        });

    // تذكير push (server route; Arabic degradation on failure).
    let remind: std::sync::Arc<dyn Fn(User) + Send + Sync> = std::sync::Arc::new(
        move |deacon: User| {
            let uid = deacon.id.clone().unwrap_or_default();
            let name = deacon.full_name.clone().unwrap_or_default();
            if uid.is_empty() || push_busy.get().is_some() {
                return;
            }
            push_busy.set(Some(uid.clone()));
            let (amount, _) = amount_points(&state, &groups);
            let mkey = month_key_now();
            let gid = groups.active_group_id.get_untracked();
            let toasts2 = toasts;
            leptos::task::spawn_local(async move {
                let params = PushParams::to_users(
                "تذكير ودي بدفع الاشتراك الشهري",
                &format!(
                    "لم يُسجل دفع اشتراك الخورس الشهري ({mkey}) البالغ {amount} جنيهاً. برجاء التواصل مع الخادم. شكراً لالتزامكم 🌹"
                ),
                std::slice::from_ref(&uid),
            );
                let mut params = params;
                params.data = Some(serde_json::json!({
                    "type": "subscription_reminder",
                    "monthKey": mkey,
                    "deaconId": uid,
                    "groupId": gid,
                }));
                match send_push(&params).await {
                    Ok(Some(_)) => toasts2.success(format!("تم إرسال إشعار تذكير إلى {name} 📨")),
                    Ok(None) => toasts2.info(format!("تم تجهيز الإشعار إلى {name} (قد يصل لاحقاً)")),
                    Err(_) => toasts2.error("تعذر إرسال الإشعار: تحقق من الاتصال أو حالة الخدمة."),
                }
                push_busy.set(None);
            });
        },
    );

    view! {
        <div class="adm-stats">
            <StatCard icon=IconName::Check label="مدفوع" value=paid_n/>
            <StatCard icon=IconName::X label="غير مدفوع" value=unpaid_n/>
            <StatCard icon=IconName::CreditCard label=format!("المحصّل ({})", amount_points(&state, &groups).0) value=collected/>
            <StatCard icon=IconName::Chart label="المتوقع (ج)" value=expected/>
        </div>
        <div class="dd-card ast-list">
            <h3 class="adm-section-title">
                <Icon name=IconName::CreditCard size=16/>
                {format!("اشتراكات شهر {month_label} ({} ج)", amount_points(&state, &groups).0)}
            </h3>
            {move || {
                let list = state.deacons.get();
                if list.is_empty() {
                    return view! {
                        <EmptyState icon=IconName::CreditCard hint="لا يوجد شمامسة في هذا الخورس بعد — لا يمكن إدارة الاشتراكات."/>
                    }.into_any();
                }
                let (toggle_paid, remind) = (toggle_paid.clone(), remind.clone());
                list.into_iter().map(move |deacon| {
                    let (toggle_paid, remind) = (toggle_paid.clone(), remind.clone());

                    let id = deacon.id.clone().unwrap_or_default();
                    let name = deacon.full_name.clone().unwrap_or_default();
                    let initial = name.chars().next().map(|c| c.to_string()).unwrap_or_else(|| "ش".into());
                    let paid = paid_of(&state, &id);
                    let paid_at = sub_of(&state, &id)
                        .and_then(|s| s.paid_at.clone())
                        .map(|t| t.get(0..10).unwrap_or_default().to_string())
                        .unwrap_or_default();
                    let deacon2 = deacon.clone();
                    let deacon3 = deacon.clone();
                    view! {
                        <div class="ast-sub">
                            <span class="ast-sub-avatar">{initial}</span>
                            <div class="ast-deacon-main">
                                <p class="ast-deacon-name">{name.clone()}</p>
                                <p class="adm-muted">
                                    {move || if paid {
                                        format!("مدفوع • {paid_at}")
                                    } else {
                                        format!("غير مدفوع • {} ج", amount_points(&state, &groups).0)
                                    }}
                                </p>
                            </div>
                            {(!paid).then(move || {
                                let d = deacon2.clone();
                                view! {
                                    <button type="button" class="btn btn-soft"
                                        disabled=move || push_busy.get().is_some()
                                        title="إرسال إشعار تذكير"
                                        on:click=move |_| remind(d.clone())>
                                        <Icon name=IconName::Send size=14/>
                                        "تذكير"
                                    </button>
                                }
                            })}
                            <button type="button"
                                class=move || if paid { "btn btn-primary" } else { "btn btn-danger" }
                                disabled=move || busy.get().is_some()
                                on:click=move |_| toggle_paid(deacon3.clone())>
                                {move || if paid { "مدفوع" } else { "تسجيل دفع" }}
                            </button>
                        </div>
                    }
                }).collect_view().into_any().into_any()
            }}
        </div>
    }
}
