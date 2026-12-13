//! `/admin/reports` — Reports.tsx parity (plan §7): the monthly report —
//! month picker (year/month selects + prev/next), two tabs: the per-deacon
//! report (points summed from `points_log`, attendance counts per activity,
//! subscription paid flag) and the per-activity monthly totals (present
//! count + points granted), stat cards, the print hook (print stylesheet +
//! `no-print` chrome) and the CSV exports (BOM + Arabic filename via
//! `download_text_file`). Split: `state.rs` (listeners), `derive.rs` (the
//! two report tables), `acts.rs` (CSV + print), `view.rs` (table views).

pub(crate) mod acts;
pub(crate) mod derive;
pub(crate) mod state;
pub(crate) mod view;

use leptos::prelude::*;

use stmary_core::timeutil::MONTH_NAMES_AR;

use crate::store::auth::AuthStore;
use crate::store::group::GroupStore;
use crate::store::toasts::Toasts;
use crate::ui::empty_state::EmptyState;
use crate::ui::icon::{Icon, IconName};
use crate::ui::skeleton::{Skeleton, SkeletonKind};
use crate::ui::stat_card::StatCard;

use super::{download_text_file, forbidden_once, staff_user, today_str};
use acts::{activities_csv, deacons_csv, month_label, print_report};
use derive::{activity_rows, deacon_rows};
use state::{month_key, RepState};

#[component]
pub fn ReportsPage() -> impl IntoView {
    let auth: AuthStore = expect_context();
    let Some(_user) = staff_user(&auth) else {
        return forbidden_once();
    };
    let groups: GroupStore = expect_context();
    let toasts: Toasts = expect_context();

    let now = js_sys::Date::new_0();
    let year: RwSignal<i64> = RwSignal::new(now.get_full_year().into());
    let month: RwSignal<i64> = RwSignal::new((now.get_month() + 1).into());
    let tab: RwSignal<usize> = RwSignal::new(0);

    let state = RepState::start(&groups, year, month);

    // ---- stat signals (recomputed on any report data change) ----
    let deacons_n: RwSignal<i64> = RwSignal::new(0);
    let points_n: RwSignal<i64> = RwSignal::new(0);
    let att_n: RwSignal<i64> = RwSignal::new(0);
    let paid_n: RwSignal<i64> = RwSignal::new(0);
    Effect::new(move |_| {
        let rows = deacon_rows(&state);
        deacons_n.set(rows.len() as i64);
        points_n.set(rows.iter().map(|r| r.points).sum());
        att_n.set(rows.iter().map(|r| r.total_attendance).sum());
        paid_n.set(rows.iter().filter(|r| r.sub_paid).count() as i64);
    });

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

    // ---- CSV export of the active tab ----
    let export_csv = move |_: leptos::ev::MouseEvent| {
        let key = month_key(year.get_untracked(), month.get_untracked());
        let label = month_label(month.get_untracked());
        let (csv, filename) = if tab.get_untracked() == 0 {
            let rows = deacon_rows(&state);
            if rows.is_empty() {
                toasts.error("لا توجد بيانات لتصديرها لهذا الشهر بعد.");
                return;
            }
            (
                deacons_csv(&rows, &label),
                format!("تقرير_الشمامسة_الشهري_{key}.csv"),
            )
        } else {
            let rows = activity_rows(&state);
            if rows.is_empty() {
                toasts.error("لا توجد أنشطة لتصدير تقريرها لهذا الشهر.");
                return;
            }
            (
                activities_csv(&rows, &label),
                format!("تقرير_الأنشطة_الشهري_{key}.csv"),
            )
        };
        match download_text_file(&filename, "text/csv;charset=utf-8;", &csv) {
            Ok(()) => toasts.success("تم تنزيل التقرير الشهري (CSV)."),
            Err(_) => toasts.error("تعذّر تنزيل التقرير."),
        }
    };

    let month_options: Vec<(String, String)> = MONTH_NAMES_AR
        .iter()
        .enumerate()
        .map(|(i, n)| ((i + 1).to_string(), n.to_string()))
        .collect();
    let year_now = now.get_full_year() as i64;
    let year_options: Vec<(String, String)> = (year_now - 2..=year_now + 3)
        .map(|y| (y.to_string(), y.to_string()))
        .collect();
    let today = today_str();

    view! {
        <div class="dd-page rep-page">
            {move || {
                let err = state.error.get();
                (!err.is_empty()).then(|| view! {
                    <div class="adm-error-banner">
                        <Icon name=IconName::AlertCircle size=18/>
                        <span class="adm-error-text">{err}</span>
                    </div>
                })
            }}
            // banner (no-print: the header chrome)
            <div class="dd-card reveal pts-header rep-banner no-print">
                <span class="req-header-icon"><Icon name=IconName::Chart/></span>
                <div>
                    <h1 class="adm-title">"التقارير الشهرية"</h1>
                    <p class="adm-sub">
                        "تقرير النقاط والحضور والاشتراكات لكل شماس ونشاط في الخورس النشط"
                    </p>
                </div>
                <div class="rep-actions">
                    <button type="button" class="btn btn-soft" on:click=move |_| print_report()>
                        <Icon name=IconName::BookOpen size=14/>
                        "طباعة التقرير"
                    </button>
                    <button type="button" class="btn btn-primary" on:click=export_csv>
                        <Icon name=IconName::Download size=14/>
                        "تصدير CSV"
                    </button>
                </div>
            </div>
            // month navigator (no-print)
            <div class="dd-card subs-month-nav no-print">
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
                    "أنت الآن تستعرض تقرير: "
                    <b>{move || format!("{} {}", month_label(month.get()), year.get())}</b>
                </span>
            </div>
            // printed header (screen-reader hidden on screen, visible in print)
            <div class="rep-print-head print-only">
                <h2>{move || format!("تقرير {} {}", month_label(month.get()), year.get())}</h2>
                <p>{move || format!("الخورس: {} · تاريخ الطباعة: {today}",
                    groups.find(&groups.active_group_id.get())
                        .and_then(|g| g.name).unwrap_or_default())}</p>
            </div>
            // tabs (no-print)
            <div class="dd-card rep-tabs no-print">
                <button type="button"
                    class=move || if tab.get() == 0 { "btn btn-primary" } else { "btn btn-soft" }
                    on:click=move |_| tab.set(0)>
                    <Icon name=IconName::Users size=14/>
                    "تقرير الشمامسة"
                </button>
                <button type="button"
                    class=move || if tab.get() == 1 { "btn btn-primary" } else { "btn btn-soft" }
                    on:click=move |_| tab.set(1)>
                    <Icon name=IconName::Activity size=14/>
                    "تقرير الأنشطة"
                </button>
            </div>
            // stats
            <div class="adm-stats rep-stats">
                <StatCard icon=IconName::Users label="الشمامسة" value=deacons_n/>
                <StatCard icon=IconName::Star label="إجمالي نقاط الشهر" value=points_n/>
                <StatCard icon=IconName::CalendarCheck label="سجلات الحضور" value=att_n/>
                <StatCard icon=IconName::Check label="اشتراكات مسددة" value=paid_n/>
            </div>
            // tables
            {move || {
                if !state.loaded.get() {
                    return view! { <Skeleton kind=SkeletonKind::Lines/> }.into_any();
                }
                if tab.get() == 0 {
                    let rows = deacon_rows(&state);
                    if rows.is_empty() {
                        return view! {
                            <div class="dd-card">
                                <EmptyState icon=IconName::Chart
                                    hint="لا يوجد شمامسة في هذا الخورس بعد — لا يمكن إنشاء تقرير."/>
                            </div>
                        }.into_any();
                    }
                    return view! { <view::DeaconTable rows=rows/> }.into_any();
                }
                let rows = activity_rows(&state);
                if rows.is_empty() {
                    return view! {
                        <div class="dd-card">
                            <EmptyState icon=IconName::Chart
                                hint="لا توجد أنشطة نشطة في هذا الخورس بعد — لا يمكن إنشاء تقرير."/>
                        </div>
                    }.into_any();
                }
                view! { <view::ActivityTable rows=rows/> }.into_any()
            }}
        </div>
    }
    .into_any()
}
