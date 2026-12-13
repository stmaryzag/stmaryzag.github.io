//! LeaderboardRow — rank medal + avatar + XP + level chip + me-highlight
//! (plan §8.2). Level titles/colors come from core `compute_level`.

use leptos::prelude::*;

use crate::ui::avatar::{Avatar, AvatarSize};
use crate::ui::medals::{Medal, MedalKind};
use crate::ui::number_display::format_grouped;
use stmary_core::gamification::compute_level;

#[component]
pub fn LeaderboardRow(
    rank: u32,
    #[prop(into)] name: String,
    #[prop(optional, into)] username: Option<String>,
    #[prop(optional, into)] photo: Option<String>,
    #[prop(optional, into)] color: Option<String>,
    xp: i64,
    #[prop(default = false)] is_me: bool,
) -> impl IntoView {
    let computed = compute_level(xp);
    let tier = computed.level;
    let row_class = if is_me {
        "leaderboard-row me"
    } else {
        "leaderboard-row"
    };
    view! {
        <div class=row_class aria-current=if is_me { "true" } else { "false" }>
            <span class="rank-cell">
                {match MedalKind::from_rank(rank) {
                    Some(kind) => view! { <Medal kind=kind size=24/> }.into_any(),
                    None => view! {
                        <span class="rank-circle ltr-token">{rank}</span>
                    }
                    .into_any(),
                }}
            </span>
            <Avatar name=name.clone() photo=photo.clone().unwrap_or_default() color=color.unwrap_or_default() size=AvatarSize::Sm/>
            <span class="leader-name">
                {name}
                {username.map(|u| view! { <span class="leader-username ltr-token">{u}</span> })}
            </span>
            <span class="leader-level" style=format!("color: {}", tier.color)>
                {tier.title}
            </span>
            <span class="leader-xp ltr-token">{format!("{} XP", format_grouped(xp))}</span>
        </div>
    }
}

/// Convenience for the podium: rank text for a leaderboard position.
pub fn rank_label(rank: u32) -> String {
    format!("المركز {rank}")
}
