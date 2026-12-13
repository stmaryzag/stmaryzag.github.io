//! ParentDashboard tabs (live TABS verbatim): نقاط ابنك (month-filtered feed) /
//! الحضور (8-week rate + CSS bars + recent) / الاشتراك (current + 6-month
//! history) / الاختبارات (submissions w/ pass bar) / المتصدرون (top-10 with
//! the child rank highlighted). READ-ONLY — no write actions anywhere.

use leptos::prelude::*;

use stmary_core::timeutil::MONTH_NAMES_AR;

use super::state::{last_month_keys, ParentState};
use crate::ui::badge::{Badge, BadgeTone};
use crate::ui::empty_state::EmptyState;
use crate::ui::icon::{Icon, IconName};
use crate::ui::progress_bar::ProgressBar;
use crate::ui::select::Select;

fn month_label(month_key: &str) -> String {
    month_key
        .split('-')
        .nth(1)
        .and_then(|m| m.parse::<usize>().ok())
        .and_then(|m| MONTH_NAMES_AR.get(m.saturating_sub(1)).copied())
        .map(|m| format!("{m} {}", &month_key[..4]))
        .unwrap_or_else(|| month_key.to_string())
}

// ---------------------------------------------------------------------------
// نقاط ابنك
// ---------------------------------------------------------------------------
#[component]
pub fn PointsTab(state: ParentState) -> impl IntoView {
    let month_filter: RwSignal<String> = RwSignal::new("all".into());
    view! {
        <div class="dd-tab">
            // summary: month points + total XP + month filter
            <div class="dd-card reveal pd-summary">
                <div class="pd-summary-cell">
                    <span class="att-label">{format!("مجموع نقاط شهر {}", month_label(&state.month_key.get_untracked()))}</span>
                    <span class="pd-big gold ltr-token">
                        {move || format!("+{}", state.month_points.get())}
                    </span>
                </div>
                <div class="pd-summary-cell">
                    <span class="att-label">"إجمالي النقاط (للتاريخ)"</span>
                    <span class="pd-big ltr-token">{move || state.total_xp.get().to_string()}</span>
                </div>
                <div class="pd-summary-filter">
                    <span class="att-label">"فلترة بالشهر"</span>
                    {move || {
                        let months = state.available_months();
                        let mut options = vec![("all".to_string(), "كل الأشهر".to_string())];
                        options.extend(months.into_iter().map(|mk| {
                            let label = month_label(&mk);
                            (mk, label)
                        }));
                        view! { <Select value=month_filter options=options aria_label="فلترة بالشهر"/> }
                    }}
                </div>
            </div>
            // feed (last 20 filtered rows)
            <div class="dd-card reveal">
                <div class="dd-card-head">
                    <h3>"آخر النقاط (٢٠)"</h3>
                    <Icon name=IconName::Clipboard size=18/>
                </div>
                {move || {
                    let rows = state.filtered_points(&month_filter.get());
                    if rows.is_empty() {
                        return view! {
                            <EmptyState icon=IconName::Star hint="لا توجد سجلات نقاط بعد لهذا الابن."/>
                        }.into_any();
                    }
                    view! {
                        <div class="feed">
                            {rows.iter().enumerate().map(|(i, l)| {
                                let pos = l.points.unwrap_or(0) > 0;
                                view! {
                                    <div class="feed-row reveal" style=format!("animation-delay: {}ms", i.min(9) * 30)>
                                        <span class=format!("feed-icon {}", if pos { "pos" } else { "neg" })>
                                            <Icon name=if pos { IconName::Star } else { IconName::AlertTriangle } size=16/>
                                        </span>
                                        <div class="feed-body">
                                            <span class="feed-reason">{l.reason.clone().unwrap_or_default()}</span>
                                            <span class="feed-date ltr-token">
                                                {l.date.as_deref().unwrap_or("").get(..10).unwrap_or("").to_string()}
                                            </span>
                                        </div>
                                        <span class=format!("feed-points ltr-token {}", if pos { "pos" } else { "neg" })>
                                            {format!("{}{}", if pos { "+" } else { "" }, l.points.unwrap_or(0))}
                                        </span>
                                    </div>
                                }
                            }).collect_view()}
                        </div>
                    }.into_any()
                }}
            </div>
        </div>
    }
}

// ---------------------------------------------------------------------------
// الحضور
// ---------------------------------------------------------------------------
#[component]
pub fn AttendanceTab(state: ParentState) -> impl IntoView {
    view! {
        <div class="dd-tab">
            // rate card (last 4 weeks)
            <div class="dd-card reveal">
                <div class="dd-card-head">
                    <h3>"معدل الحضور (آخر ٤ أسابيع)"</h3>
                    {move || view! {
                        <Badge tone=BadgeTone::Success>{format!("{}٪", state.attendance_rate.get())}</Badge>
                    }}
                </div>
                {move || {
                    let rate = state.attendance_rate.get() as f64;
                    let sig = RwSignal::new(rate);
                    view! { <ProgressBar percent=sig/> }
                }}
                <p class="att-sub">
                    {move || format!(
                        "إجمالي سجلات الحضور: {} • أطول تتابع: {} قداس",
                        state.attendance.get().len(),
                        state.streak.get().longest
                    )}
                </p>
            </div>
            // 8-week calendar (CSS bars)
            <div class="dd-card reveal">
                <div class="dd-card-head">
                    <h3>"تقويم آخر ٨ أسابيع"</h3>
                    <Icon name=IconName::Chart size=18/>
                </div>
                <div class="pd-weeks">
                    {move || {
                        state.week_buckets().into_iter().map(|w| {
                            let intensity = (w.count.min(5)) as f64 / 5.0;
                            view! {
                                <div class="pd-week">
                                    <span class="pd-week-label ltr-token">{w.label}</span>
                                    <span class="pd-week-bar"
                                        style=format!(
                                            "background: rgba(52, 211, 153, {}); min-block-size: {}px",
                                            (0.25 + intensity * 0.75).min(1.0),
                                            24 + w.count.min(6) * 8,
                                        )>
                                        {w.count}
                                    </span>
                                </div>
                            }
                        }).collect_view()
                    }}
                </div>
            </div>
            // recent records
            <div class="dd-card reveal">
                <div class="dd-card-head">
                    <h3>"آخر سجلات الحضور"</h3>
                    <Icon name=IconName::CalendarCheck size=18/>
                </div>
                {move || {
                    let att = state.attendance.get();
                    if att.is_empty() {
                        return view! {
                            <EmptyState icon=IconName::CalendarCheck hint="لا توجد سجلات حضور بعد."/>
                        }.into_any();
                    }
                    view! {
                        <div class="pd-att-list">
                            {att.iter().take(12).map(|r| {
                                view! {
                                    <div class="feed-row">
                                        <span class="feed-icon pos">
                                            <Icon name=IconName::Check size=16/>
                                        </span>
                                        <div class="feed-body">
                                            <span class="feed-reason">{r.activity_name.clone().unwrap_or_else(|| "قداس".into())}</span>
                                            <span class="feed-date ltr-token">
                                                {r.date.as_deref().unwrap_or("").get(..10).unwrap_or("").to_string()}
                                            </span>
                                        </div>
                                    </div>
                                }
                            }).collect_view()}
                        </div>
                    }.into_any()
                }}
            </div>
        </div>
    }
}

// ---------------------------------------------------------------------------
// الاشتراك
// ---------------------------------------------------------------------------
#[component]
pub fn SubscriptionTab(state: ParentState) -> impl IntoView {
    view! {
        <div class="dd-tab">
            // current month status
            <div class="dd-card reveal">
                <div class="dd-card-head">
                    <h3>{format!("اشتراك شهر {}", month_label(&state.month_key.get_untracked()))}</h3>
                    {move || {
                        let paid = state.subscription.get().is_some_and(|s| s.paid == Some(true));
                        if paid {
                            view! { <Badge tone=BadgeTone::Success>"مدفوع"</Badge> }.into_any()
                        } else {
                            view! { <Badge tone=BadgeTone::Danger>"غير مدفوع"</Badge> }.into_any()
                        }
                    }}
                </div>
                {move || {
                    state.subscription.get().and_then(|s| {
                        (s.paid == Some(true)).then(|| {
                            let recorder = s.recorded_by_name.clone().unwrap_or_else(|| "الخادم".into());
                            let paid_at = s.paid_at.as_deref().unwrap_or("—").get(..10).unwrap_or("—").to_string();
                            view! {
                                <p class="att-sub">
                                    {format!("تم السداد بواسطة: {recorder} • التاريخ: {paid_at}")}
                                </p>
                            }
                        })
                    })
                }}
            </div>
            // 6-month history grid
            <div class="dd-card reveal">
                <div class="dd-card-head">
                    <h3>"سجل الاشتراكات (آخر ٦ أشهر)"</h3>
                    <Icon name=IconName::Award size=18/>
                </div>
                <div class="pd-history">
                    {move || {
                        let history = state.history.get();
                        let keys = last_month_keys(&state.today.get_untracked(), 6);
                        keys.into_iter().rev().map(|mk| {
                            let rec = history.iter().find(|s| s.month_key.as_deref() == Some(&mk));
                            let paid = rec.is_some_and(|s| s.paid == Some(true));
                            view! {
                                <div class=format!("pd-month {}", if paid { "paid" } else { "unpaid" })>
                                    <span class="pd-month-name">{month_label(&mk)}</span>
                                    <span class="pd-month-icon">{if paid { "✅" } else { "❌" }}</span>
                                    <span class="pd-month-status">{if paid { "مدفوع" } else { "غير مدفوع" }}</span>
                                </div>
                            }
                        }).collect_view()
                    }}
                </div>
            </div>
        </div>
    }
}

// ---------------------------------------------------------------------------
// الاختبارات
// ---------------------------------------------------------------------------
#[component]
pub fn QuizzesTab(state: ParentState) -> impl IntoView {
    view! {
        <div class="dd-tab">
            <div class="dd-card reveal">
                <div class="dd-card-head">
                    <h3>"اختبارات ابنك"</h3>
                    <Icon name=IconName::Clipboard size=18/>
                </div>
                {move || {
                    let subs = state.submissions.get();
                    if subs.is_empty() {
                        return view! {
                            <EmptyState icon=IconName::Clipboard hint="لم يُقدّم ابنك أي اختبارات بعد."/>
                        }.into_any();
                    }
                    view! {
                        <div class="pd-quiz-list">
                            {subs.iter().map(|s| {
                                let pct = s.percentage.unwrap_or(0).clamp(0, 100) as f64;
                                let sig = RwSignal::new(pct);
                                view! {
                                    <div class="pd-quiz">
                                        <div class="pd-quiz-head">
                                            <div class="pd-quiz-title">
                                                <span class="pd-quiz-name">{s.quiz_title.clone().unwrap_or_else(|| "اختبار".into())}</span>
                                                <span class="feed-date ltr-token">
                                                    {s.submitted_at.as_deref().unwrap_or("").get(..10).unwrap_or("").to_string()}
                                                </span>
                                            </div>
                                            {if s.passed == Some(true) {
                                                view! { <Badge tone=BadgeTone::Success>"ناجح"</Badge> }.into_any()
                                            } else {
                                                view! { <Badge tone=BadgeTone::Danger>"لم يجتز"</Badge> }.into_any()
                                            }}
                                        </div>
                                        <div class="pd-quiz-result">
                                            <ProgressBar percent=sig/>
                                            <span class="pd-quiz-score ltr-token">{format!("{}٪", pct.round() as u32)}</span>
                                            {(s.points_awarded.unwrap_or(0) > 0).then(|| view! {
                                                <Badge tone=BadgeTone::Warning>
                                                    {format!("+{} نقطة", s.points_awarded.unwrap_or(0))}
                                                </Badge>
                                            })}
                                        </div>
                                    </div>
                                }
                            }).collect_view()}
                        </div>
                    }.into_any()
                }}
            </div>
        </div>
    }
}

// ---------------------------------------------------------------------------
// المتصدرون
// ---------------------------------------------------------------------------
#[component]
pub fn LeaderboardTab(state: ParentState) -> impl IntoView {
    view! {
        <div class="dd-tab">
            <div class="dd-card reveal">
                <div class="dd-card-head">
                    <h3>"متصدروا الخورس"</h3>
                    {move || {
                        let rank = state.child_rank.get();
                        (rank > 0).then(|| view! {
                            <Badge tone=BadgeTone::Warning>{format!("ترتيب ابنك: #{rank}")}</Badge>
                        })
                    }}
                </div>
                {move || {
                    let rows = state.leaderboard();
                    if rows.is_empty() {
                        return view! {
                            <EmptyState icon=IconName::Trophy hint="لا يوجد شمامسة في هذا الخورس بعد."/>
                        }.into_any();
                    }
                    let child_rank = state.child_rank.get();
                    view! {
                        <div class="board-list">
                            {rows.iter().take(10).enumerate().map(|(i, row)| {
                                view! {
                                    <div class=format!("pd-board-row {}", if row.is_child { "child" } else { "" })>
                                        <span class="rank-cell">
                                            {if i == 0 {
                                                view! { <Icon name=IconName::Crown size=18/> }.into_any()
                                            } else {
                                                view! { <span class="rank-circle ltr-token">{i + 1}</span> }.into_any()
                                            }}
                                        </span>
                                        <span class="pd-board-name">{row.name.clone()}</span>
                                        {row.is_child.then(|| view! { <span class="pd-child-tag">"(ابنك)"</span> })}
                                        <span class="pd-board-points ltr-token">{row.points}</span>
                                    </div>
                                }
                            }).collect_view()}
                            {(child_rank > 10).then(|| view! {
                                <p class="att-sub pd-rank-note">
                                    {format!(
                                        "ترتيب ابنك الكامل: #{} من {}",
                                        child_rank,
                                        state.leaderboard_len.get()
                                    )}
                                </p>
                            })}
                        </div>
                    }.into_any()
                }}
            </div>
        </div>
    }
}
