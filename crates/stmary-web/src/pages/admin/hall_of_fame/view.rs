//! Hall of fame view parts (plan §7): the winner card (photo or initial,
//! team-colored ring, medal + rank badge, points chip) and the month block
//! (one month's top-3 podium — used for the current/previous panels, the
//! archive and the inter-group read-only view).

use leptos::prelude::*;

use crate::ui::medals::{Medal, MedalKind};

/// Live `TEAM_COLORS` palette (verbatim) for the winner-card photo ring.
const TEAM_COLORS: [&str; 12] = [
    "#0ea5e9", "#f59e0b", "#10b981", "#a855f7", "#ef4444", "#6366f1", "#ec4899", "#14b8a6",
    "#f97316", "#84cc16", "#06b6d4", "#8b5cf6",
];

/// Hashes a team id to a stable palette color (live `teamColorFor`).
pub(crate) fn team_color(team_id: &str) -> &'static str {
    if team_id.is_empty() {
        return "#94a3b8"; // slate-400 fallback
    }
    let mut hash: i32 = 0;
    for ch in team_id.chars() {
        hash = hash.wrapping_mul(31).wrapping_add(ch as i32);
    }
    let idx = (hash.unsigned_abs() % TEAM_COLORS.len() as u32) as usize;
    TEAM_COLORS[idx]
}

/// One winner of a `top3[]` entry (parsed from the raw winners doc).
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct WinnerView {
    pub name: String,
    pub photo_url: String,
    pub team_id: String,
    pub total_points: i64,
    pub rank: i64,
}

/// Parses the `top3[]` array of a raw winners doc (empty when undeclared).
pub(crate) fn parse_top3(doc: &serde_json::Value) -> Vec<WinnerView> {
    doc.get("top3")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .map(|w| WinnerView {
                    name: w
                        .get("deaconName")
                        .and_then(|v| v.as_str())
                        .unwrap_or("شماس")
                        .to_string(),
                    photo_url: w
                        .get("photoUrl")
                        .and_then(|v| v.as_str())
                        .unwrap_or_default()
                        .to_string(),
                    team_id: w
                        .get("teamId")
                        .and_then(|v| v.as_str())
                        .unwrap_or_default()
                        .to_string(),
                    total_points: w.get("totalPoints").and_then(|v| v.as_i64()).unwrap_or(0),
                    rank: w.get("rank").and_then(|v| v.as_i64()).unwrap_or_default(),
                })
                .collect()
        })
        .unwrap_or_default()
}

/// The monthKey of a raw winners doc.
pub(crate) fn doc_month(doc: &serde_json::Value) -> String {
    doc.get("monthKey")
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .to_string()
}

/// One winner card: photo/initial in the team-colored ring + medal + points.
#[component]
pub(crate) fn WinnerCard(winner: WinnerView) -> impl IntoView {
    let rank = winner.rank.clamp(0, 3) as u32;
    let color = team_color(&winner.team_id);
    let medal = MedalKind::from_rank(rank);
    let podium = match rank {
        1 => "gold",
        2 => "silver",
        _ => "bronze",
    };
    let has_photo = !winner.photo_url.is_empty();
    view! {
        <div class=format!("hof-winner {podium}")>
            <div class="hof-winner-photo">
                {if has_photo {
                    view! {
                        <img class="hof-photo" src=winner.photo_url.clone()
                            alt=winner.name.clone()
                            style=format!("border-color: {color}")/>
                    }.into_any()
                } else {
                    let initial = winner
                        .name
                        .chars()
                        .next()
                        .map(|c| c.to_string())
                        .unwrap_or_else(|| "ش".into());
                    view! {
                        <span class="hof-initial"
                            style=format!("border-color: {color}; color: {color}; background: {color}20")>
                            {initial}
                        </span>
                    }.into_any()
                }}
                <span class=format!("hof-rank-badge {podium}")>{winner.rank}</span>
            </div>
            <h4 class="hof-winner-name">{winner.name}</h4>
            <span class="hof-points">{format!("{} نقطة", winner.total_points)}</span>
            {medal.map(|m| view! { <Medal kind=m size=20/> })}
        </div>
    }
}

/// One month block: the header (month + optional khorus badge) + the podium.
#[component]
pub(crate) fn MonthBlock(
    doc: serde_json::Value,
    #[prop(optional, into)] group_name: Option<String>,
) -> impl IntoView {
    let month = doc_month(&doc);
    let top3 = parse_top3(&doc);
    let has_group = group_name.as_deref().is_some_and(|g| !g.is_empty());
    view! {
        <div class="dd-card reveal hof-month">
            <div class="hof-month-head">
                <span>{format!("شهر {month}")}</span>
                {has_group.then(|| {
                    view! {
                        <span class="hof-month-group">
                            <Icon2/>
                            {group_name.unwrap_or_default()}
                        </span>
                    }
                })}
            </div>
            <div class="hof-podium">
                {if top3.is_empty() {
                    view! {
                        <p class="hof-undelared">"لم يتم إعلان الفائزين لهذا الشهر بعد."</p>
                    }.into_any()
                } else {
                    top3.into_iter().map(|w| {
                        view! { <WinnerCard winner=w/> }
                    }).collect_view().into_any()
                }}
            </div>
        </div>
    }
}

/// Tiny layers icon stand-in for the group badge (keeps imports local).
#[component]
fn Icon2() -> impl IntoView {
    view! { <span class="hof-badge-icon" aria-hidden="true">"◆"</span> }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn team_color_stable_and_fallback() {
        assert_eq!(team_color(""), "#94a3b8");
        let a = team_color("team_1");
        assert_eq!(a, team_color("team_1"));
        assert!(TEAM_COLORS.contains(&a));
    }

    #[test]
    fn parse_top3_shapes() {
        let doc = serde_json::json!({
            "monthKey": "2026-01",
            "groupId": "chorus_11",
            "top3": [
                {"deaconId": "u1", "deaconName": "يوسف فايز", "photoUrl": "", "teamId": "t1", "totalPoints": 1200, "rank": 1},
                {"deaconId": "u2", "deaconName": "مينا", "photoUrl": "", "teamId": "", "totalPoints": 900, "rank": 2}
            ]
        });
        let list = parse_top3(&doc);
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].name, "يوسف فايز");
        assert_eq!(list[0].total_points, 1200);
        assert_eq!(list[1].rank, 2);
        assert_eq!(doc_month(&doc), "2026-01");
        // Undeclared month → empty.
        assert!(parse_top3(&serde_json::json!({"monthKey": "2026-02"})).is_empty());
    }
}
