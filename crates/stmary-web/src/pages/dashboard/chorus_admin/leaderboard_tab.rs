//! Leaderboard tab — ChorusAdminDashboard `leaderboard` tab parity: the
//! khorus leaderboard ranked by XP (points-log sum, cached totalXP fallback)
//! with the top-3 podium and the ranked rows with level chips + month points.

use leptos::prelude::*;

use stmary_core::gamification::compute_level;

use super::state::ChorusState;
use crate::ui::empty_state::EmptyState;
use crate::ui::icon::{Icon, IconName};
use crate::ui::number_display::format_grouped;

#[component]
pub fn LeaderboardTab(state: ChorusState) -> impl IntoView {
    #[allow(clippy::type_complexity)] // row tuple: (name, username, xp, points, level, id)
    let ranked: RwSignal<Vec<(String, String, i64, i64, u32, String)>> = RwSignal::new(Vec::new());
    Effect::new(move |_| {
        let deacons = state.deacons.get();
        let xps = state.xp_map();
        let month = state.month_map();
        let mut list: Vec<(String, String, i64, i64, u32, String)> = deacons
            .iter()
            .map(|d| {
                let id = d.id.clone().unwrap_or_default();
                let xp = xps
                    .get(&id)
                    .copied()
                    .unwrap_or_else(|| d.total_xp.unwrap_or_default());
                let month_pts = month.get(&id).copied().unwrap_or_default();
                let lvl = compute_level(xp);
                (
                    id,
                    d.full_name.clone().unwrap_or_else(|| "شماس".into()),
                    xp,
                    month_pts,
                    lvl.level.level,
                    lvl.level.title.to_string(),
                )
            })
            .collect();
        list.sort_by(|a, b| b.2.cmp(&a.2).then(b.3.cmp(&a.3)));
        ranked.set(list);
    });

    view! {
        <div class="dd-card reveal">
            <h3 class="adm-section-title">
                <Icon name=IconName::Trophy size=16/>
                "متصدروا الخورس"
            </h3>
            {move || {
                let list = ranked.get();
                if list.is_empty() {
                    return view! {
                        <EmptyState icon=IconName::Trophy hint="لا يوجد شمامسة بعد — الترتيب يظهر مع أول نقطة مسجلة."/>
                    }.into_any();
                }
                // Top-3 podium.
                let podium: Vec<_> = list.iter().take(3).collect();
                let rest: Vec<_> = list.iter().skip(3).collect();
                view! {
                    <div class="podium">
                        {podium.into_iter().enumerate().map(|(i, (_, name, xp, _, _, _))| {
                            let medal = match i {
                                0 => "🥇",
                                1 => "🥈",
                                _ => "🥉",
                            };
                            let name2 = name.clone();
                            let xp = *xp;
                            view! {
                                <div class="podium-col">
                                    <span class="ast-podium-medal">{medal}</span>
                                    <p class="ast-deacon-name">{name2.clone()}</p>
                                    <span class="chip gold">{format!("{} XP", format_grouped(xp))}</span>
                                </div>
                            }
                        }).collect_view().into_any()}
                    </div>
                    <div class="ast-list">
                        {rest.into_iter().enumerate().map(|(i, (_, name, xp, month, lvl, title))| {
                            let rank = i + 4;
                            let (name2, title2) = (name.clone(), title.clone());
                            view! {
                                <div class="ast-deacon">
                                    <span class="ast-rank-num">{rank}</span>
                                    <div class="ast-deacon-main">
                                        <p class="ast-deacon-name">{name2.clone()}</p>
                                        <span class="adm-muted">{format!("Lv.{lvl} • {title2}")}</span>
                                    </div>
                                    <div class="subs-chips">
                                        <span class="chip gold">{format!("{} XP", format_grouped(*xp))}</span>
                                        <span class="chip">{format!("{} نقطة الشهر", format_grouped(*month))}</span>
                                    </div>
                                </div>
                            }
                        }).collect_view().into_any()}
                    </div>
                }.into_any()
            }}
        </div>
    }
}
