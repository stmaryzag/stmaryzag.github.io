//! Stats tab — AssistantDashboard `stats` tab parity: attendance/subscription
//! rate cards + average XP + the top-5 XP list (level chip per deacon) + the
//! level-rank distribution bars (computed from cached `totalXP` per deacon,
//! live semantics).

use leptos::prelude::*;

use stmary_core::gamification::{compute_level, get_rank_info, Rank};

use super::state::AssistantState;
use crate::store::group::GroupStore;
use crate::ui::empty_state::EmptyState;
use crate::ui::icon::{Icon, IconName};
use crate::ui::number_display::format_grouped;
use crate::ui::progress_bar::ProgressBar;

const RANK_BUCKETS: [(Rank, &str, &str); 5] = [
    (Rank::Bronze, "برونزي", "#CD7F32"),
    (Rank::Silver, "فضي", "#C0C0C0"),
    (Rank::Gold, "ذهبي", "#FFD700"),
    (Rank::Platinum, "بلاتيني", "#E5E4E2"),
    (Rank::Diamond, "ماسي", "#B9F2FF"),
];

#[component]
pub fn StatsTab(state: AssistantState, groups: GroupStore, present: usize) -> impl IntoView {
    let _ = groups;
    let attendance_rate: RwSignal<f64> = RwSignal::new(0.0);
    let sub_rate: RwSignal<f64> = RwSignal::new(0.0);
    let avg_xp: RwSignal<i64> = RwSignal::new(0);
    let top5: RwSignal<Vec<(String, i64, u32, String)>> = RwSignal::new(Vec::new());
    let dist: RwSignal<Vec<(&'static str, usize, &'static str)>> = RwSignal::new(Vec::new());
    let attendance_now: RwSignal<usize> = RwSignal::new(present);

    Effect::new(move |prev: Option<()>| {
        if prev.is_none() {
            attendance_now.set(present);
        }
        let deacons = state.deacons.get();
        let total = deacons.len().max(1);
        attendance_rate.set((attendance_now.get() * 100) as f64 / total as f64);
        let paid = state
            .subs
            .get()
            .iter()
            .filter(|s| s.paid.unwrap_or(false))
            .count();
        sub_rate.set((paid * 100) as f64 / total as f64);
        let xp_sum: i64 = deacons.iter().map(|d| d.total_xp.unwrap_or_default()).sum();
        avg_xp.set(xp_sum / total as i64);
        let mut ranked: Vec<(String, i64, u32, String)> = deacons
            .iter()
            .map(|d| {
                let xp = d.total_xp.unwrap_or_default();
                let lvl = compute_level(xp);
                (
                    d.full_name.clone().unwrap_or_else(|| "شماس".into()),
                    xp,
                    lvl.level.level,
                    lvl.level.title.to_string(),
                )
            })
            .collect();
        ranked.sort_by_key(|(_, xp, _, _)| std::cmp::Reverse(*xp));
        top5.set(ranked.into_iter().take(5).collect());
        let dists: Vec<(&'static str, usize, &'static str)> = RANK_BUCKETS
            .iter()
            .map(|(rank, label, color)| {
                let count = deacons
                    .iter()
                    .filter(|d| compute_level(d.total_xp.unwrap_or_default()).rank == *rank)
                    .count();
                (*label, count, *color)
            })
            .collect();
        dist.set(dists);
    });

    view! {
        <div class="adm-stats">
            <div class="dd-card ast-stat">
                <div class="bar-label"><span>"معدل الحضور اليوم"</span><Icon name=IconName::TrendingUp size=14/></div>
                <p class="ast-stat-value">{move || format!("{}%", attendance_rate.get())}</p>
                <ProgressBar percent=attendance_rate/>
            </div>
            <div class="dd-card ast-stat">
                <div class="bar-label"><span>"معدل تحصيل الاشتراك"</span><Icon name=IconName::CreditCard size=14/></div>
                <p class="ast-stat-value gold">{move || format!("{}%", sub_rate.get())}</p>
                <ProgressBar percent=sub_rate/>
            </div>
            <div class="dd-card ast-stat">
                <div class="bar-label"><span>"متوسط XP للخورس"</span><Icon name=IconName::Sparkles size=14/></div>
                <p class="ast-stat-value xp">{move || format!("{} XP", format_grouped(avg_xp.get()))}</p>
            </div>
        </div>
        <div class="dd-card ast-list">
            <h3 class="adm-section-title">
                <Icon name=IconName::Crown size=16/>
                "أعلى 5 شمامسة (XP)"
            </h3>
            {move || {
                let list = top5.get();
                if list.is_empty() {
                    return view! {
                        <EmptyState icon=IconName::Users hint="لا يوجد شمامسة في هذا الخورس بعد."/>
                    }.into_any();
                }
                list.iter().enumerate().map(|(i, entry)| {
                    let (name, xp, lvl, title) = (entry.0.clone(), entry.1, entry.2, entry.3.clone());
                    let rank = get_rank_info(compute_level(xp).rank);
                    let (name, xp, lvl, title) = (name.clone(), xp, lvl, title.clone());
                    let i = i + 1;
                    view! {
                        <div class="ast-deacon">
                            <span class="ast-rank-num" style=format!("background: {}", rank.glow)>{i}</span>
                            <div class="ast-deacon-main">
                                <p class="ast-deacon-name">{name.clone()}</p>
                                <p class="adm-muted">{format!("Lv.{lvl} • {title}")}</p>
                            </div>
                            <span class="chip gold">{format!("{} XP", format_grouped(xp))}</span>
                        </div>
                    }
                }).collect_view().into_any()
            }}
        </div>
        <div class="dd-card ast-list">
            <h3 class="adm-section-title">
                <Icon name=IconName::Chart size=16/>
                "توزيع المستويات"
            </h3>
            <div class="ast-dist">
                {move || {
                    let buckets = dist.get();
                    let max = buckets.iter().map(|(_, c, _)| *c).max().unwrap_or(1).max(1);
                    buckets.iter().map(|&(label, count, color)| {
                        let pct = (count * 100) / max;
                        view! {
                            <div class="ast-dist-row">
                                <span class="ast-dist-label">{label}</span>
                                <span class="bar-track">
                                    <span class="bar-fill" style=format!(
                                        "inline-size: {}%; background: {}", pct.max(8), color
                                    )/>
                                </span>
                                <span class="ast-dist-count">{count}</span>
                            </div>
                        }
                    }).collect_view().into_any()
                }}
            </div>
        </div>
    }
}
