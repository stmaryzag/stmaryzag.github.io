//! "المتصدرون" tab — top-3 podium (medals + avatars) + LeaderboardRow list
//! for ranks 4-10 + my own rank highlight card.

use leptos::prelude::*;

use super::derive::LeaderEntry;
use super::state::DeaconState;
use crate::ui::avatar::{Avatar, AvatarSize};
use crate::ui::empty_state::EmptyState;
use crate::ui::icon::IconName;
use crate::ui::leaderboard_row::LeaderboardRow;
use crate::ui::medals::{Medal, MedalKind};
use crate::ui::number_display::format_grouped;

#[component]
pub fn LeaderboardTab(state: DeaconState) -> impl IntoView {
    view! {
        <div class="dd-tab">
            {move || {
                let entries = state.leaderboard();
                if entries.is_empty() {
                    return view! {
                        <EmptyState icon=IconName::Users hint="لا يوجد متصدرون بعد في خورسك."/>
                    }.into_any();
                }
                view! {
                    <Podium entries=entries.clone()/>
                    <div class="dd-card reveal">
                        <div class="board-list">
                            {entries.iter().take(10).enumerate()
                                .filter(|(i, _)| *i >= 3)
                                .map(|(i, entry)| {
                                    view! {
                                        <LeaderboardRow
                                            rank=(i + 1) as u32
                                            name=entry.name.clone()
                                            photo=entry.photo.clone().unwrap_or_default()
                                            xp=entry.xp
                                            is_me=entry.is_me
                                        />
                                    }
                                })
                                .collect_view()}
                        </div>
                    </div>
                    <MyRankCard entries=entries/>
                }.into_any()
            }}
        </div>
    }
}

/// The 2nd/1st/3rd podium columns (live display order).
#[component]
fn Podium(entries: Vec<LeaderEntry>) -> impl IntoView {
    view! {
        <div class="podium reveal" aria-label="أول ثلاثة متصدرين">
            {[1usize, 0, 2].iter().map(|&i| {
                match entries.get(i) {
                    Some(entry) => {
                        let kind = match i {
                            0 => MedalKind::Gold,
                            1 => MedalKind::Silver,
                            _ => MedalKind::Bronze,
                        };
                        view! {
                            <div class=format!("podium-col {}", if kind == MedalKind::Gold { "first" } else { "" })>
                                <Medal kind=kind size=34/>
                                <Avatar name=entry.name.clone()
                                    photo=entry.photo.clone().unwrap_or_default()
                                    size=AvatarSize::Lg/>
                                <span class="p-name">{if entry.is_me { "أنت".to_string() } else { entry.name.clone() }}</span>
                                <span class="p-xp ltr-token">{format_grouped(entry.xp)}</span>
                                <span class="p-xp-sub">"XP"</span>
                            </div>
                        }.into_any()
                    }
                    None => view! { <div class="podium-col empty"/> }.into_any(),
                }
            }).collect_view()}
        </div>
    }
}

/// My own rank card (shown when outside the top 10).
#[component]
fn MyRankCard(entries: Vec<LeaderEntry>) -> impl IntoView {
    view! {
        {entries.iter().position(|e| e.is_me).map(|idx| {
            let rank = idx + 1;
            (rank > 10).then(|| view! {
                <div class="dd-card reveal my-rank">
                    <span class="rank-circle ltr-token">{format!("#{rank}")}</span>
                    <span>{format!("ترتيبك الكلي في الخورس من {} شماس — اجمع نقاطاً لتتقدم!", entries.len())}</span>
                </div>
            })
        })}
    }
}
