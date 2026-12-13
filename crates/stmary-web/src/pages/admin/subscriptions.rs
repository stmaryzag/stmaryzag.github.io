//! `/admin/subscriptions` — ManageSubscriptions parity (plan §7): month grid
//! (year/month selects + prev/next), group-scoped amount/points chips, 4 stat
//! cards + collection progress, search + paid/unpaid filters, the deacons
//! table with the toggle-paid button, paidAt/recorder columns + notes, the
//! admin amount/points editor and the CSV export (BOM + Arabic filename,
//! column مسجل الدفع). Split: `state.rs` (listeners), `derive.rs`
//! (derivations), `grid.rs` (table), `editor.rs` (points editor), `acts.rs`
//! (write paths).

pub(crate) mod acts;
pub(crate) mod derive;
pub(crate) mod editor;
pub(crate) mod grid;
pub(crate) mod state;

use std::sync::Arc;

use leptos::prelude::*;

use stmary_core::roles::Role;
use stmary_core::timeutil::MONTH_NAMES_AR;

use crate::store::auth::AuthStore;
use crate::store::group::GroupStore;
use crate::store::toasts::Toasts;
use crate::ui::icon::{Icon, IconName};
use crate::ui::search_input::SearchInput;
use crate::ui::stat_card::StatCard;

use super::{forbidden_once, staff_user, today_str};
use acts::{month_label, subscriptions_csv, toggle_payment, ToggleOutcome};
use derive::{amount_points, month_key, paid_count, pct, sub_of, total_deacons};
use state::SubsState;

#[component]
pub fn SubscriptionsPage() -> impl IntoView {
    let auth: AuthStore = expect_context();
    let Some(user) = staff_user(&auth) else {
        return forbidden_once();
    };
    let groups: GroupStore = expect_context();
    let toasts: Toasts = expect_context();

    let reviewer_id = user.id.clone().unwrap_or_default();
    let reviewer_name = user.full_name.clone().unwrap_or_else(|| "المسؤول".into());

    let now = js_sys::Date::new_0();
    let year: RwSignal<i64> = RwSignal::new(now.get_full_year().into());
    let month: RwSignal<i64> = RwSignal::new((now.get_month() + 1).into());
    let search: RwSignal<String> = RwSignal::new(String::new());
    let status: RwSignal<String> = RwSignal::new("all".into());
    let busy: RwSignal<Option<String>> = RwSignal::new(None);
    let saving: RwSignal<bool> = RwSignal::new(false);
    let points_input: RwSignal<String> = RwSignal::new(String::new());

    let state = SubsState::start(&groups, year, month);

    // ---- stat signals ----
    let paid_n: RwSignal<i64> = RwSignal::new(0);
    let unpaid_n: RwSignal<i64> = RwSignal::new(0);
    let total_n: RwSignal<i64> = RwSignal::new(0);
    let collected_n: RwSignal<i64> = RwSignal::new(0);
    let st_groups = groups;
    Effect::new(move |_| {
        let p = paid_count(state) as i64;
        paid_n.set(p);
        unpaid_n.set(total_deacons(state) as i64 - p);
        total_n.set(total_deacons(state) as i64);
        collected_n.set(p * amount_points(state, st_groups).0);
    });

    // ---- actions ----
    let toggle = {
        // Owned clones for THIS closure (the editor keeps its own reviewer).
        let reviewer_id = reviewer_id.clone();
        let reviewer_name = reviewer_name.clone();
        Arc::new(move |deacon: stmary_core::model::user::User| {
            if busy.get().is_some() {
                return;
            }
            let uid = deacon.id.clone().unwrap_or_default();
            let name = deacon.full_name.clone().unwrap_or_default();
            busy.set(Some(uid.clone()));
            let currently = derive::is_paid(state, &uid);
            let (amount, points) = amount_points(state, groups);
            let (y, m, key) = (year.get(), month.get(), month_key(year.get(), month.get()));
            let gid = groups.active_group_id.get_untracked();
            let (rid, rname) = (reviewer_id.clone(), reviewer_name.clone());
            let toasts = toasts;
            leptos::task::spawn_local(async move {
                match toggle_payment(
                    &deacon, &key, y, m, amount, points, currently, &rid, &rname, &gid,
                )
                .await
                {
                    Ok(ToggleOutcome::MarkedPaid) => toasts.success(format!(
                        "تم تسجيل دفع اشتراك {} ({amount} ج) وإضافة +{points} نقطة لـ {name} بنجاح ✅",
                        month_label(m)
                    )),
                    Ok(ToggleOutcome::MarkedUnpaid) => toasts.info(format!(
                        "تم إلغاء تسجيل اشتراك شهر {m} للشماس {name} وخصم النقاط المرتبطة"
                    )),
                    Ok(ToggleOutcome::PointsRevertFailed) => {
                        toasts.error("تحذير: تعذر حذف سجل النقاط المرتبط — تحقق من قاعدة البيانات.")
                    }
                    Err(e) => toasts.error(format!("تعذر تحديث حالة الاشتراك: {}", e.arabic())),
                }
                busy.set(None);
            });
        }) as grid::ToggleFn
    };

    let export_csv = move |_: leptos::ev::MouseEvent| {
        let list = state.deacons.get();
        if list.is_empty() {
            toasts.error("لا يوجد شمامسة لتصدير بياناتهم في هذا الشهر.");
            return;
        }
        let amount = amount_points(state, groups).0;
        let subs = state.subs.get();
        let csv = subscriptions_csv(&list, &|id| sub_of(&subs, id), amount);
        let filename = format!(
            "كشف_اشتراكات_الشمامسة_{}.csv",
            month_key(year.get(), month.get())
        );
        match super::download_text_file(&filename, "text/csv;charset=utf-8;", &csv) {
            Ok(()) => toasts.success("تم تنزيل كشف الاشتراكات (CSV)."),
            Err(_) => toasts.error("تعذّر تنزيل الكشف."),
        }
    };

    let prev_month = move |_: leptos::ev::MouseEvent| {
        if month.get() == 1 {
            month.set(12);
            year.update(|y| *y -= 1);
        } else {
            month.update(|m| *m -= 1);
        }
    };
    let next_month = move |_: leptos::ev::MouseEvent| {
        if month.get() == 12 {
            month.set(1);
            year.update(|y| *y += 1);
        } else {
            month.update(|m| *m += 1);
        }
    };

    let month_options: Vec<(String, String)> = MONTH_NAMES_AR
        .iter()
        .enumerate()
        .map(|(i, n)| ((i + 1).to_string(), n.to_string()))
        .collect();
    let year_now = js_sys::Date::new_0().get_full_year() as i64;
    let year_options: Vec<(String, String)> = (year_now - 1..=year_now + 3)
        .map(|y| (y.to_string(), y.to_string()))
        .collect();
    let today = today_str();

    view! {
        <div class="dd-page subs-page">
            {move || {
                let err = state.error.get();
                (!err.is_empty()).then(|| view! {
                    <div class="adm-error-banner">
                        <Icon name=IconName::AlertCircle size=18/>
                        <span class="adm-error-text">{err}</span>
                    </div>
                })
            }}
            // banner
            <div class="dd-card reveal subs-banner">
                <div class="subs-banner-main">
                    <span class="req-header-icon"><Icon name=IconName::CreditCard/></span>
                    <div>
                        <div class="subs-chips">
                            <span class="subs-chip amount">{move || format!("الاشتراك الشهري: {} جنيه", amount_points(state, groups).0)}</span>
                            <span class="subs-chip points">
                                <Icon name=IconName::Sparkles size=12/>
                                {move || format!("مكافأة السداد: +{} نقطة", amount_points(state, groups).1)}
                            </span>
                            <span class="subs-chip khorus">
                                {move || format!("خورس: {}", groups.find(&groups.active_group_id.get())
                                    .and_then(|g| g.name).unwrap_or_default())}
                            </span>
                        </div>
                        <h1 class="adm-title">"إدارة ومتابعة الاشتراكات الشهرية"</h1>
                        <p class="adm-sub">"تسجيل السداد، منح نقاط التشجيع، وإتاحة الرؤية اللحظية لولي الأمر والشماس"</p>
                    </div>
                </div>
                <button type="button" class="btn btn-primary" on:click=export_csv>
                    <Icon name=IconName::Download size=14/>
                    "تصدير كشف الشهر (CSV)"
                </button>
            </div>
            // month navigator
            <div class="dd-card subs-month-nav">
                <button type="button" class="btn btn-icon" title="الشهر السابق" on:click=prev_month>
                    <Icon name=IconName::ChevronRight size=16/>
                </button>
                <select class="select"
                    on:change=move |ev| month.set(event_target_value(&ev).parse().unwrap_or(1))>
                    {month_options
                        .clone()
                        .into_iter()
                        .map(|(v, l)| {
                            let v2 = v.clone();
                            view! { <option value=v selected=move || month.get().to_string() == v2>{l}</option> }
                        })
                        .collect_view()}
                </select>
                <select class="select"
                    on:change=move |ev| year.set(event_target_value(&ev).parse().unwrap_or(year_now))>
                    {year_options
                        .clone()
                        .into_iter()
                        .map(|(v, l)| {
                            let v2 = v.clone();
                            view! { <option value=v selected=move || year.get().to_string() == v2>{l}</option> }
                        })
                        .collect_view()}
                </select>
                <button type="button" class="btn btn-icon" title="الشهر القادم" on:click=next_month>
                    <Icon name=IconName::ChevronLeft size=16/>
                </button>
                <span class="subs-month-note">
                    "أنت الآن تستعرض اشتراك: "
                    <b>{move || format!("{} {}", month_label(month.get()), year.get())}</b>
                </span>
            </div>
            // stats
            <div class="adm-stats">
                <StatCard icon=IconName::Users label="إجمالي الشمامسة" value=total_n/>
                <StatCard icon=IconName::Check label="المسددين" value=paid_n/>
                <StatCard icon=IconName::X label="المتبقي عليهم دفع" value=unpaid_n/>
                <StatCard icon=IconName::Chart label=format!("إجمالي المحصل (ج.م) · {today}") value=collected_n/>
            </div>
            // progress
            <div class="dd-card subs-progress">
                <div class="bar-label">
                    <span>{move || format!("تقدم تحصيل اشتراك {}", month_label(month.get()))}</span>
                    <span class="subs-progress-pct">
                        {move || {
                            let p = pct(state);
                            format!("{} من {} ({p}%)", paid_count(state), total_deacons(state))
                        }}
                    </span>
                </div>
                <span class="bar-track subs-bar-track">
                    <span class="bar-fill" style=move || format!("inline-size: {}%", pct(state))/>
                </span>
            </div>
            // filters
            <div class="dd-card mu-filters">
                <SearchInput query=search placeholder="بحث بالاسم أو رقم الهاتف…"/>
                {move || {
                    let total = total_deacons(state);
                    let paid = paid_count(state);
                    [("all", format!("الكل ({total})")), ("paid", format!("تم الدفع ({paid})")), ("unpaid", format!("غير مسدد ({})", total - paid))]
                        .into_iter()
                        .map(|(key, label)| {
                            let key2 = key.to_string();
                            view! {
                                <button type="button"
                                    class=move || if status.get() == key { "req-status-btn active" } else { "req-status-btn" }
                                    on:click=move |_| status.set(key2.clone())>
                                    {label}
                                </button>
                            }
                        })
                        .collect_view()
                }}
            </div>
            // table (month grid + toggle paid)
            <grid::SubsTable state=state groups=groups search=search status=status
                busy=busy toggle=toggle.clone()/>
            // points editor (admin only)
            <editor::SubsEditor state=state groups=groups reviewer_id=reviewer_id.clone()
                points_input=points_input saving=saving toasts=toasts
                is_admin=user.role == Some(Role::Admin)/>
        </div>
    }
    .into_any()
}
