//! "نقاطي" tab — the hero centerpiece's badge/mastery/goal/feed layer
//! (§9.2): badges grid (locked grayscale + requirement tooltip + live %
//! progress), "next badge" widget, the 12-tier roadmap timeline, hymn-mastery
//! progress rings per study subject, the khorus collective monthly goal bar
//! and the staggered recent-points feed with month filter chips.

use leptos::prelude::*;

use stmary_core::gamification::{BadgeCheckContext, BADGES, LEVEL_PROGRESSION};
use stmary_core::timeutil::MONTH_NAMES_AR;

use super::state::DeaconState;
use crate::ui::badge::{Badge, BadgeTone};
use crate::ui::chip::Chip;
use crate::ui::empty_state::EmptyState;
use crate::ui::icon::{Icon, IconName};
use crate::ui::progress_bar::ProgressBar;
use crate::ui::progress_ring::ProgressRing;
use crate::ui::tooltip::Tooltip;

/// Live progress (current, target) toward one badge's requirement.
fn badge_progress(
    ctx: &BadgeCheckContext,
    key: &stmary_core::gamification::CheckKey,
) -> (u32, u32) {
    use stmary_core::gamification::CheckKey as K;
    match key {
        K::FirstAttendance => (ctx.attendance_count.min(1), 1),
        K::Streak7 => (ctx.attendance_streak.min(7), 7),
        K::Streak30 => (ctx.attendance_streak.min(30), 30),
        K::PerfectQuiz => (ctx.perfect_quiz_count.min(1), 1),
        K::QuizMaster => (ctx.quiz_passed_count.min(5), 5),
        K::Subscription3m => (ctx.subscription_months_paid.min(3), 3),
        K::Top3Month => (ctx.top3_ranks.min(1), 1),
        K::HelpOthers => (ctx.afteqad_completed.min(5), 5),
        K::HymnsMaster => (ctx.hymns_classes.min(20), 20),
        K::Level5 => (ctx.total_xp.clamp(0, 1000) as u32, 1000),
        K::Level10 => (ctx.total_xp.clamp(0, 5500) as u32, 5500),
        K::BirthdayGreeted => (u32::from(ctx.has_birthday_greeting), 1),
    }
}

#[component]
pub fn PointsTab(state: DeaconState) -> impl IntoView {
    let month_filter: RwSignal<String> = RwSignal::new("all".into());
    view! {
        <div class="dd-tab">
            // ---- badges + roadmap (§9.2 e) ----
            <div class="dd-card reveal">
                <div class="dd-card-head">
                    <h3>"الأوسمة والإنجازات"</h3>
                    {move || {
                        let n = state.unlocked_ids.get().len();
                        view! {
                            <Badge tone=BadgeTone::Info>{format!("{n} من {} مفتوحة", BADGES.len())}</Badge>
                        }
                    }}
                </div>
                {move || {
                    let unlocked = state.unlocked_ids.get();
                    let ctx = state.badge_ctx.get();
                    // Next badge = the locked one closest to its requirement.
                    let next = BADGES
                        .iter()
                        .filter(|b| !unlocked.iter().any(|u| u == b.id))
                        .map(|b| {
                            let (cur, tgt) = badge_progress(&ctx, &b.check_key);
                            (b, cur as f64 / tgt.max(1) as f64)
                        })
                        .max_by(|a, b| a.1.total_cmp(&b.1));
                    view! {
                        <div class="badge-grid">
                            {BADGES.iter().map(|b| {
                                let is_unlocked = unlocked.iter().any(|u| u == b.id);
                                let (cur, tgt) = badge_progress(&ctx, &b.check_key);
                                let pct = ((cur as f64 / tgt.max(1) as f64) * 100.0).round() as u32;
                                let tip = format!(
                                    "{} — {}{}",
                                    b.name,
                                    b.requirement,
                                    if is_unlocked { "" } else { " (مقفل)" },
                                );
                                view! {
                                    <Tooltip text=tip>
                                        <div class=format!("db-badge {}", if is_unlocked { "unlocked" } else { "locked" })
                                            style=format!("--badge-color: {}", b.color)>
                                            <span class="db-badge-icon">{b.icon}</span>
                                            <span class="db-badge-name">{b.name}</span>
                                            {if is_unlocked {
                                                view! { <span class="db-badge-xp ltr-token">{format!("+{} XP", b.xp_reward)}</span> }.into_any()
                                            } else {
                                                view! {
                                                    <span class="db-badge-progress">
                                                        <span class="db-badge-pct ltr-token">{format!("{pct}%")}</span>
                                                        <span class="db-badge-bar">
                                                            <span class="db-badge-bar-fill"
                                                                style=format!("inline-size: {pct}%")/>
                                                        </span>
                                                        <span class="db-badge-count ltr-token">{format!("{cur}/{tgt}")}</span>
                                                    </span>
                                                }.into_any()
                                            }}
                                        </div>
                                    </Tooltip>
                                }
                            }).collect_view()}
                        </div>
                        {next.map(|(b, frac)| {
                            let (cur, tgt) = badge_progress(&ctx, &b.check_key);
                            let sig = RwSignal::new((frac * 100.0).clamp(0.0, 100.0));
                            view! {
                                <div class="next-badge" style=format!("--badge-color: {}", b.color)>
                                    <span class="next-badge-icon">{b.icon}</span>
                                    <div class="next-badge-body">
                                        <span class="next-badge-title">{format!("أقرب شارة: {}", b.name)}</span>
                                        <span class="next-badge-req">{b.requirement}</span>
                                        <ProgressBar percent=sig label=format!("{}/{}", cur, tgt)/>
                                    </div>
                                </div>
                            }
                        })}
                        // 12-tier roadmap timeline
                        <div class="roadmap">
                            {LEVEL_PROGRESSION.iter().map(|t| {
                                let lvl_now = state.level().level.level;
                                let cls = if t.level < lvl_now { "tier done" }
                                    else if t.level == lvl_now { "tier current" }
                                    else { "tier" };
                                view! {
                                    <div class=cls style=format!("--tier-color: {}", t.color)>
                                        <span class="tier-dot">{t.icon}</span>
                                        <span class="tier-title">{t.title}</span>
                                        <span class="tier-xp ltr-token">{format!("{} XP", t.min_xp)}</span>
                                    </div>
                                }
                            }).collect_view()}
                        </div>
                    }
                }}
            </div>
            // ---- hymn mastery rings (§9.2 c) + khorus goal (§9.2 d) ----
            {move || {
                let mastery = state.subject_mastery();
                let has_any = mastery.iter().any(|(_, d, _)| *d > 0);
                let (attended, deacons) = state.khorus_goal();
                let pct = if deacons == 0 { 0.0 } else {
                    (attended as f64 / deacons as f64 * 100.0).min(100.0)
                };
                view! {
                    <div class="dd-card reveal">
                        <h3>"إتقان المواد والهدف الجماعي"</h3>
                        <div class="mastery-row">
                            {mastery.into_iter().filter(|(_, d, _)| *d > 0).map(|(subject, denom, passed)| {
                                let (name, icon, color) = subject.info_ar();
                                let frac = (passed as f64 / denom.max(1) as f64).min(1.0);
                                let sig = RwSignal::new(frac * 100.0);
                                view! {
                                    <div class="mastery-cell" style=format!("--subject-color: {color}")>
                                        <ProgressRing percent=sig size=56 stroke=5/>
                                        <span class="mastery-name">{format!("{icon} {name}")}</span>
                                        <span class="mastery-sub ltr-token">{format!("{passed}/{denom}")}</span>
                                    </div>
                                }
                            }).collect_view()}
                            {(!has_any).then(|| view! {
                                <p class="mastery-empty">"لا توجد اختبارات بعد — ستظهر حلقات الإتقان مع أول اختبار."</p>
                            })}
                        </div>
                        <div class="khorus-goal">
                            <div class="goal-head">
                                <span>"🎯 هدف الخورس الجماعي — حضور ٨٠٪ من الشمامسة شهرياً"</span>
                                <span class="goal-pct ltr-token">{format!("{}%", pct.round() as u32)}</span>
                            </div>
                            <div class="bar-track">
                                <div class="bar-fill" style=format!("inline-size: {pct:.1}%")/>
                            </div>
                            <p class="goal-sub">{format!("{attended} من {deacons} شماس لهم حضور هذا الشهر")}</p>
                        </div>
                    </div>
                }
            }}
            // ---- recent points feed (staggered + month chips) ----
            <div class="dd-card reveal">
                <div class="dd-card-head">
                    <h3>"سجل النقاط (آخر ٢٠ نشاط)"</h3>
                </div>
                {move || {
                    let log = state.points_log.get();
                    let months: Vec<String> = {
                        let mut m: Vec<String> = log
                            .iter()
                            .filter_map(|l| l.month_key.clone())
                            .collect();
                        m.sort();
                        m.dedup();
                        m.reverse();
                        m
                    };
                    view! {
                        <div class="month-chips">
                            <Chip label="الكل" selected=month_filter.get() == "all"
                                on_click=Box::new(move |_| month_filter.set("all".into()))/>
                            {months.iter().map(|mk| {
                                let label = mk
                                    .split('-')
                                    .nth(1)
                                    .and_then(|m| m.parse::<usize>().ok())
                                    .and_then(|m| MONTH_NAMES_AR.get(m.saturating_sub(1)).copied())
                                    .map(|m| format!("{m} {}", &mk[..4]))
                                    .unwrap_or_else(|| mk.clone());
                                let key = mk.clone();
                                let selected = month_filter.get() == *mk;
                                view! {
                                    <Chip label=label selected=selected
                                        on_click=Box::new(move |_| month_filter.set(key.clone()))
                                    />
                                }
                            }).collect_view()}
                        </div>
                        {move || {
                            let filter = month_filter.get();
                            let log = state.points_log.get();
                            let rows: Vec<_> = log
                                .iter()
                                .filter(|l| filter == "all" || l.month_key.as_deref() == Some(&filter))
                                .take(20)
                                .collect();
                            if rows.is_empty() {
                                return view! {
                                    <EmptyState icon=IconName::Star
                                        hint="لا توجد نقاط مسجلة في هذه الفترة — ابدأ بتسجيل حضورك!"/>
                                }.into_any();
                            }
                            view! {
                                <div class="feed">
                                    {rows.iter().enumerate().map(|(i, l)| {
                                        let pos = l.points.unwrap_or(0) > 0;
                                        view! {
                                            <div class="feed-row reveal"
                                                style=format!("animation-delay: {}ms", (i.min(9)) * 30)>
                                                <span class=format!("feed-icon {}", if pos { "pos" } else { "neg" })>
                                                    <Icon name=if pos { IconName::Star } else { IconName::AlertTriangle } size=16/>
                                                </span>
                                                <div class="feed-body">
                                                    <span class="feed-reason">{l.reason.clone().unwrap_or_default()}</span>
                                                    <span class="feed-date ltr-token">{l.date.as_deref().unwrap_or("").get(..10).unwrap_or("").to_string()}</span>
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
                    }
                }}
            </div>
        </div>
    }
}
