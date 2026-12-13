//! One competition card: header (name/active badge/description/dates/scoring
//! mode), participating-khorus chips (+ categories & weights chips), the live
//! or finalized leaderboard (per-khorus score bars with khorus color
//! accents), and the actions row (تحديث النتيجة / إنهاء وتثبيت / حذف).

use std::sync::Arc;

use leptos::prelude::*;

use stmary_core::model::competition::GroupCompetition;

use super::acts::{category_label, participating_ids, RankedGroup};
use super::state::CompState;
use crate::store::group::GroupStore;
use crate::ui::icon::{Icon, IconName};

/// The per-card actions (owned `Arc` handlers — card renders re-clone them).
pub(crate) type CardActions = Arc<dyn Fn(&str, &'static str) + Send + Sync>;

/// Score-bar percentage: `clamp(2..100, |score| / max * 100)` (live math).
pub(crate) fn bar_pct(score: f64, max: f64) -> f64 {
    if max > 0.0 {
        ((score.abs() / max) * 100.0).clamp(2.0, 100.0)
    } else {
        0.0
    }
}

/// The leaderboard rows: rank badge (gold/silver/bronze), khorus name +
/// «خورسك الحالي» chip, grouped score, and the accent-colored score bar.
fn standings_view(rows: &[RankedGroup], groups: &GroupStore) -> leptos::prelude::AnyView {
    let max = rows
        .iter()
        .map(|r| r.score.abs())
        .fold(0.0_f64, f64::max)
        .max(1.0);
    let active_gid = groups.active_group_id.get_untracked();
    let rows: Vec<(RankedGroup, String, bool, f64)> = rows
        .iter()
        .map(|r| {
            let color = groups
                .find(&r.group_id)
                .and_then(|g| g.color.clone())
                .unwrap_or_default();
            (
                r.clone(),
                color,
                r.group_id == active_gid,
                bar_pct(r.score, max),
            )
        })
        .collect();
    view! {
        <div class="comp-adm-standings">
            {rows.into_iter().map(|(r, color, mine, pct)| {
                let badge = match r.rank {
                    1 => "rank-gold",
                    2 => "rank-silver",
                    3 => "rank-bronze",
                    _ => "rank-plain",
                };
                let bar_style = if color.is_empty() {
                    String::new()
                } else {
                    format!("background: {color};")
                };
                view! {
                    <div class=format!("comp-adm-row {}", if mine { "mine" } else { "" })>
                        <span class=format!("rank-badge {badge}")>{r.rank}</span>
                        <div class="comp-adm-row-body">
                            <div class="comp-adm-row-head">
                                <span class="comp-adm-name">
                                    {if r.rank == 1 { "👑 " } else { "" }.to_string() + &r.group_name}
                                    {mine.then(|| view! { <span class="comp-adm-you">"خورسك الحالي"</span> })}
                                </span>
                                <span class="comp-adm-score ltr-token" dir="ltr">{r.score}</span>
                            </div>
                            <div class="bar-track">
                                <div class="bar-fill" style=format!("inline-size: {pct:.0}%; {bar_style}")/>
                            </div>
                        </div>
                    </div>
                }
            }).collect_view()}
        </div>
    }
    .into_any()
}

#[component]
pub(crate) fn CompetitionCard(
    comp: GroupCompetition,
    state: CompState,
    groups: GroupStore,
    action: CardActions,
) -> impl IntoView {
    let comp_id = comp.id.clone().unwrap_or_default();
    let active = comp.active.unwrap_or(false);
    let dates = format!(
        "{} ← {}",
        comp.start_date.clone().unwrap_or_default(),
        comp.end_date.clone().unwrap_or_default()
    );
    let scoring = if comp.scoring_mode.as_deref() == Some("average_per_deacon") {
        "متوسط لكل شماس"
    } else {
        "مجموع كلي"
    };
    let parts = participating_ids(&comp, &groups);
    let part_chips: Vec<(String, String, bool)> = parts
        .iter()
        .map(|gid| {
            let name = groups
                .find(gid)
                .and_then(|g| g.name)
                .unwrap_or_else(|| gid.clone());
            (
                name,
                gid.clone(),
                gid == &groups.active_group_id.get_untracked(),
            )
        })
        .collect();
    let cats: Vec<String> = comp.included_categories.clone().unwrap_or_default();
    let has_cats = !cats.is_empty();
    let weights: Vec<(String, f64)> = comp
        .category_weights
        .clone()
        .unwrap_or_default()
        .into_iter()
        .collect();
    let has_weights = !weights.is_empty();
    let finalized_at = comp.finalized_at.clone().unwrap_or_default();
    let comp2 = comp.clone();
    let id_live = comp_id.clone();
    view! {
        <div class=format!("dd-card reveal comp-adm-card {}", if active { "active" } else { "finalized" })>
            <div class="comp-adm-head">
                <div class="comp-adm-title">
                    <h3>{comp.name.clone().unwrap_or_default()}</h3>
                    <span class=format!("comp-adm-badge {}", if active { "on" } else { "off" })>
                        {if active { "نشطة" } else { "منتهية" }}
                    </span>
                </div>
                {comp.description.clone().filter(|d| !d.is_empty()).map(|d| {
                    view! { <p class="adm-sub">{d}</p> }
                })}
                <div class="comp-adm-meta">
                    <span class="ltr-token" dir="ltr">{dates}</span>
                    <span class="comp-adm-dot">"·"</span>
                    <span>{scoring}</span>
                    {(!finalized_at.is_empty()).then(|| view! {
                        <span class="comp-adm-dot">"·"</span>
                        <span class="adm-muted">{format!("أُنهيت: {}", finalized_at.get(..10).unwrap_or(&finalized_at))}</span>
                    })}
                </div>
            </div>
            <div class="comp-adm-chips">
                {part_chips.into_iter().map(|(name, _gid, mine)| {
                    view! {
                        <span class=format!("comp-adm-chip {}", if mine { "mine" } else { "" })>
                            {name}{mine.then_some(" ★")}
                        </span>
                    }
                }).collect_view()}
            </div>
            {has_cats.then(move || view! {
                <div class="comp-adm-subset">
                    <span class="adm-muted">"التصنيفات:"</span>
                    {cats.iter().map(|c| {
                        let label = category_label(c).to_string();
                        view! { <span class="comp-adm-cat">{label}</span> }
                    }).collect_view()}
                </div>
            })}
            {has_weights.then(move || view! {
                <div class="comp-adm-subset">
                    <span class="adm-muted">"الأوزان:"</span>
                    {weights.into_iter().map(|(k, v)| {
                        view! { <span class="comp-adm-weight">{format!("{}: ×{}", category_label(&k), v)}</span> }
                    }).collect_view()}
                </div>
            })}
            {move || {
                // Active comps show the live (cached) rows; finalized comps
                // fall back to the stored finalizedRankings snapshot.
                let rows: Vec<RankedGroup> = if active {
                    state.rows_of(&id_live)
                } else {
                    comp2
                        .finalized_rankings
                        .clone()
                        .unwrap_or_default()
                        .into_iter()
                        .map(|f| RankedGroup {
                            group_id: f.group_id.clone().unwrap_or_default(),
                            group_name: f.group_name.clone().unwrap_or_default(),
                            score: f.score.unwrap_or(0.0),
                            rank: f.rank.unwrap_or_default(),
                        })
                        .collect()
                };
                if rows.is_empty() {
                    return view! {
                        <p class="comp-adm-empty">
                            {if active {
                                "لا توجد نتائج بعد. اضغط «تحديث النتيجة» لاحتساب الترتيب المباشر."
                            } else {
                                "لا يوجد ترتيب مثبت لهذه المسابقة."
                            }}
                        </p>
                    }.into_any();
                }
                standings_view(&rows, &groups)
            }}
            <div class="comp-adm-actions">
                {active.then(|| {
                    let refresh = action.clone();
                    let finalize = action.clone();
                    let id_refresh = comp_id.clone();
                    let id_finalize = comp_id.clone();
                    view! {
                        <>
                        <button type="button" class="btn btn-soft"
                            disabled=move || state.busy.get().is_some()
                            on:click=move |_| refresh(&id_refresh, "refresh")>
                            <Icon name=IconName::RefreshCw size=14/>
                            "تحديث النتيجة"
                        </button>
                        <button type="button" class="btn btn-gold"
                            disabled=move || state.busy.get().is_some()
                            on:click=move |_| finalize(&id_finalize, "finalize")>
                            <Icon name=IconName::X size=14/>
                            "إنهاء وتثبيت الترتيب"
                        </button>
                        </>
                    }
                })}
                <button type="button" class="btn btn-danger comp-adm-del"
                    disabled=move || state.busy.get().is_some()
                    on:click=move |_| action(&comp_id, "delete")>
                    <Icon name=IconName::AlertCircle size=14/>
                    "حذف"
                </button>
            </div>
        </div>
    }
}

/// The leaderboard header (used by the card container in competitions.rs).
pub(crate) fn standings_title(active: bool) -> &'static str {
    if active {
        "الترتيب المباشر"
    } else {
        "الترتيب النهائي"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bar_pct_clamps_like_live() {
        assert_eq!(bar_pct(50.0, 100.0), 50.0);
        assert_eq!(bar_pct(0.0, 100.0), 2.0); // min 2%
        assert_eq!(bar_pct(500.0, 100.0), 100.0); // max 100%
        assert_eq!(bar_pct(10.0, 0.0), 0.0); // no max → 0
                                             // Negative (deducted) scores use the magnitude.
        assert_eq!(bar_pct(-50.0, 100.0), 50.0);
    }

    #[test]
    fn standings_title_by_state() {
        assert_eq!(standings_title(true), "الترتيب المباشر");
        assert_eq!(standings_title(false), "الترتيب النهائي");
    }
}
