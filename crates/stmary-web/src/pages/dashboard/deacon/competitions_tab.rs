//! "المسابقات" tab — read-only inter-khorus competition standings
//! (`group_competitions` active + `group_competition_participants`), with my
//! khorus rank/score and the top-3 standings bars (CSS, khorus accents).

use leptos::prelude::*;

use super::state::DeaconState;
use crate::store::group::GroupStore;
use crate::ui::badge::{Badge, BadgeTone};
use crate::ui::empty_state::EmptyState;
use crate::ui::icon::IconName;
use crate::ui::number_display::format_grouped;

/// Competition view shape (participants resolved + ranked).
struct CompView {
    name: String,
    description: Option<String>,
    dates: String,
    my_score: f64,
    my_rank: Option<u32>,
    total_groups: usize,
    participating: bool,
    /// (group name, score, is my khorus)
    standings: Vec<(String, f64, bool)>,
}

#[component]
pub fn CompetitionsTab(state: DeaconState) -> impl IntoView {
    let groups: GroupStore = expect_context();
    view! {
        <div class="dd-tab">
            {move || {
                let gid = state.group_id.get();
                let today = state.today.get();
                let participants = state.participants.get();
                let comps: Vec<CompView> = state
                    .competitions
                    .get()
                    .into_iter()
                    .filter(|c| {
                        let end = c.end_date.as_deref().unwrap_or("").get(..10).unwrap_or("");
                        let ongoing = end.is_empty() || end >= today.as_str();
                        let parts = c.participating_group_ids.clone().unwrap_or_default();
                        let eligible = parts.is_empty() || parts.iter().any(|p| p == &gid);
                        ongoing && eligible
                    })
                    .map(|c| {
                        let mut parts: Vec<_> = participants
                            .iter()
                            .filter(|p| p.competition_id == c.id)
                            .collect();
                        parts.sort_by(|a, b| {
                            b.score
                                .partial_cmp(&a.score)
                                .unwrap_or(std::cmp::Ordering::Equal)
                        });
                        let mine = parts
                            .iter()
                            .position(|p| p.group_id.as_deref() == Some(gid.as_str()));
                        let standings: Vec<(String, f64, bool)> = parts
                            .iter()
                            .take(3)
                            .map(|p| {
                                let pgid = p.group_id.clone().unwrap_or_default();
                                let gname = groups
                                    .find(&pgid)
                                    .and_then(|g| g.name)
                                    .unwrap_or(pgid.clone());
                                (gname, p.score.unwrap_or(0.0), pgid == gid)
                            })
                            .collect();
                        let start = c.start_date.as_deref().unwrap_or("").get(..10).unwrap_or("");
                        let end = c.end_date.as_deref().unwrap_or("").get(..10).unwrap_or("");
                        let dates = if !start.is_empty() && !end.is_empty() {
                            format!("{start} — {end}")
                        } else if !end.is_empty() {
                            format!("ينتهي {end}")
                        } else {
                            "مفتوحة".into()
                        };
                        CompView {
                            name: c.name.clone().unwrap_or_default(),
                            description: c.description.clone().filter(|d| !d.is_empty()),
                            dates,
                            my_score: mine
                                .and_then(|i| parts.get(i))
                                .and_then(|p| p.score)
                                .unwrap_or(0.0),
                            my_rank: mine.map(|i| i as u32 + 1),
                            total_groups: parts.len(),
                            participating: mine.is_some(),
                            standings,
                        }
                    })
                    .collect();
                if comps.is_empty() {
                    return view! {
                        <EmptyState icon=IconName::Trophy
                            hint="لا توجد مسابقات نشطة حالياً — ستظهر المسابقات الجماعية بين الخوارس هنا."/>
                    }.into_any();
                }
                view! {
                    <div class="comp-list">
                        {comps.iter().map(|c| {
                            view! {
                                <div class="dd-card reveal comp-card">
                                    <div class="comp-head">
                                        <span class="comp-icon">"🏆"</span>
                                        <div class="quiz-info">
                                            <span class="quiz-title">{c.name.clone()}</span>
                                            {c.description.clone().map(|d| {
                                                view! { <span class="quiz-desc">{d}</span> }
                                            })}
                                            <span class="comp-dates ltr-token">{c.dates.clone()}</span>
                                        </div>
                                        {if c.participating {
                                            view! {
                                                <div class="comp-rank">
                                                    <span class="comp-rank-num ltr-token">
                                                        {c.my_rank.map(|r| format!("#{r}")).unwrap_or_else(|| "—".into())}
                                                    </span>
                                                    <span class="comp-rank-sub">{format!("من {} خورس", c.total_groups)}</span>
                                                </div>
                                            }.into_any()
                                        } else {
                                            view! { <Badge tone=BadgeTone::Info>"غير مشارك"</Badge> }.into_any()
                                        }}
                                    </div>
                                    {c.participating.then(|| view! {
                                        <div class="comp-score">
                                            <span>"نقاط خورسك:"</span>
                                            <span class="ltr-token">{format!("{} XP", format_grouped(c.my_score.round() as i64))}</span>
                                        </div>
                                    })}
                                    {(!c.standings.is_empty()).then(|| {
                                        let max = c
                                            .standings
                                            .iter()
                                            .map(|(_, s, _)| *s)
                                            .fold(0.0_f64, f64::max)
                                            .max(1.0);
                                        view! {
                                            <div class="comp-standings">
                                                <span class="comp-stand-title">"المتصدرون بين الخوارس"</span>
                                                {c.standings.iter().enumerate().map(|(i, (gname, score, mine))| {
                                                    let medal = match i {
                                                        0 => "🥇",
                                                        1 => "🥈",
                                                        _ => "🥉",
                                                    };
                                                    let pct = (*score / max).min(1.0) * 100.0;
                                                    view! {
                                                        <div class=format!("standing {}", if *mine { "mine" } else { "" })>
                                                            <span class="standing-row">
                                                                <span>{medal}</span>
                                                                <span class="standing-name">
                                                                    {format!("{}{}", gname, if *mine { " (خورسك)" } else { "" })}
                                                                </span>
                                                                <span class="standing-score ltr-token">{format_grouped(score.round() as i64)}</span>
                                                            </span>
                                                            <div class="bar-track">
                                                                <div class="bar-fill" style=format!("inline-size: {pct:.0}%")/>
                                                            </div>
                                                        </div>
                                                    }
                                                }).collect_view()}
                                            </div>
                                        }
                                    })}
                                </div>
                            }
                        }).collect_view()}
                    </div>
                }.into_any()
            }}
        </div>
    }
}
