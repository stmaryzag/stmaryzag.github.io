//! LevelBadge — shield SVG in the level's catalog color + rank aura glow
//! (plan §8.2 / §9.1). Colors + rank glow are the VERBATIM core catalog
//! (LEVEL_PROGRESSION / getRankInfo) — no business math here.

use leptos::prelude::*;

use stmary_core::gamification::{get_rank_info, rank_for_level, LEVEL_PROGRESSION};

/// Catalog tier for a level number (1-12); clamps outside the ladder.
pub fn tier_for_level(level: u32) -> &'static stmary_core::gamification::LevelProgression {
    LEVEL_PROGRESSION
        .iter()
        .rev()
        .find(|t| level >= t.level)
        .unwrap_or(&LEVEL_PROGRESSION[0])
}

#[component]
pub fn LevelBadge(
    level: u32,
    #[prop(default = 44u32)] size: u32,
    #[prop(default = false)] with_aura: bool,
) -> impl IntoView {
    let tier = tier_for_level(level);
    let rank = rank_for_level(level);
    let info = get_rank_info(rank);
    let color = tier.color;
    view! {
        <span
            class="level-badge"
            style=format!(
                "--level-color: {color}; --level-glow: {}; --level-size: {size}px; {}",
                info.glow,
                if with_aura { "box-shadow: 0 0 18px 4px var(--level-glow)" } else { "" },
            )
        >
            <svg viewBox="0 0 36 40" aria-hidden="true">
                <path
                    class="level-shield"
                    d="M18 2l14 5v12c0 11-6.5 16.5-14 19-7.5-2.5-14-8-14-19V7z"
                    fill=color
                    stroke="rgba(255,255,255,0.25)"
                    stroke-width="1.5"
                />
                <path class="level-shield-inner" d="M18 6l10 3.6v9c0 8.5-4.7 12.8-10 14.8-5.3-2-10-6.3-10-14.8v-9z"/>
            </svg>
            <span class="level-num ltr-token">{level}</span>
        </span>
    }
}
