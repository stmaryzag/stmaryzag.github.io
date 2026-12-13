//! Subscriptions tab — ChorusAdminDashboard `subscriptions` tab parity: the
//! month list with the toggle-paid button (reuses the D1b
//! ManageSubscriptions write path — the unified deterministic
//! `sub_points_${deaconId}_${monthKey}` award/revert + deacon/parent
//! notification; live chorus diverged with `type:'subscription_reward'`
//! entries — unified per plan §5.2, DIFFERENCES.md).

use leptos::prelude::*;

use stmary_core::model::user::User;

use super::state::{month_key_now, ChorusState};
use crate::store::group::GroupStore;
use crate::store::toasts::Toasts;
use crate::ui::empty_state::EmptyState;
use crate::ui::icon::{Icon, IconName};

fn paid_of(state: &ChorusState, deacon_id: &str) -> bool {
    state
        .subs
        .get()
        .iter()
        .any(|s| s.deacon_id.as_deref() == Some(deacon_id) && s.paid.unwrap_or(false))
}

#[component]
pub fn SubsTab(
    state: ChorusState,
    staff_id: String,
    staff_name: String,
    groups: GroupStore,
    toasts: Toasts,
) -> impl IntoView {
    let busy: RwSignal<Option<String>> = RwSignal::new(None);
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
    let amount = move || {
        let gid = groups.active_group_id.get();
        groups
            .find(&gid)
            .and_then(|g| g.settings)
            .and_then(|s| s.monthly_subscription_amount)
            .unwrap_or(30)
    };

    let toggle_paid = move |deacon: User| {
        if busy.get().is_some() {
            return;
        }
        let uid = deacon.id.clone().unwrap_or_default();
        let name = deacon.full_name.clone().unwrap_or_default();
        busy.set(Some(uid.clone()));
        let currently = paid_of(&state, &uid);
        let amount = amount();
        let points = {
            let gid = groups.active_group_id.get_untracked();
            groups
                .find_untracked(&gid)
                .and_then(|g| g.settings)
                .and_then(|s| s.subscription_points)
                .unwrap_or(300)
        };
        let mkey = month_key_now();
        let now = js_sys::Date::new_0();
        let (y, m) = (now.get_full_year() as i64, now.get_month() as i64 + 1);
        let gid = groups.active_group_id.get_untracked();
        let (rid, rname) = (staff_id.clone(), staff_name.clone());
        let toasts2 = toasts;
        leptos::task::spawn_local(async move {
            match crate::pages::admin::subscriptions::acts::toggle_payment(
                &deacon, &mkey, y, m, amount, points, currently, &rid, &rname, &gid,
            )
            .await
            {
                Ok(crate::pages::admin::subscriptions::acts::ToggleOutcome::MarkedPaid) => {
                    toasts2.success(format!("تم تسجيل سداد اشتراك {name} (+{points} نقطة) 💳"))
                }
                Ok(_) => toasts2.info(format!("تم إلغاء سداد اشتراك {name}.")),
                Err(e) => toasts2.error(format!("تعذّر تحديث حالة الاشتراك: {}", e.arabic())),
            }
            busy.set(None);
        });
    };

    view! {
        <div class="dd-card ast-list">
            <h3 class="adm-section-title">
                <Icon name=IconName::CreditCard size=16/>
                {move || format!("اشتراكات شهر {month_label} ({} ج)", amount())}
            </h3>
            {move || {
                let list = state.deacons.get();
                if list.is_empty() {
                    return view! {
                        <EmptyState icon=IconName::CreditCard hint="لا يوجد شمامسة في هذا الخورس بعد — لا يمكن إدارة الاشتراكات."/>
                    }.into_any();
                }
                let toggle_paid = toggle_paid.clone();
                list.into_iter().map(move |deacon| {
                    let toggle_paid = toggle_paid.clone();
                    let toggle_paid = toggle_paid.clone();
                    let uid = deacon.id.clone().unwrap_or_default();
                    let name = deacon.full_name.clone().unwrap_or_default();
                    let initial = name.chars().next().map(|c| c.to_string()).unwrap_or_else(|| "ش".into());
                    let paid = paid_of(&state, &uid);
                    let d2 = deacon.clone();
                    view! {
                        <div class="ast-sub">
                            <span class="ast-sub-avatar">{initial}</span>
                            <div class="ast-deacon-main">
                                <p class="ast-deacon-name">{name.clone()}</p>
                                <p class="adm-muted">
                                    {move || if paid { "مدفوع ✓".to_string() } else { format!("غير مدفوع • {} ج", amount()) }}
                                </p>
                            </div>
                            <button type="button"
                                class=move || if paid { "btn btn-primary" } else { "btn btn-danger" }
                                disabled=move || busy.get().is_some()
                                on:click=move |_| toggle_paid(d2.clone())>
                                {move || if paid { "مدفوع" } else { "تسجيل دفع" }}
                            </button>
                        </div>
                    }
                }).collect_view().into_any().into_any()
            }}
        </div>
    }
}
