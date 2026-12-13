//! Medal — gold/silver/bronze SVG medal with a periodic shine sweep
//! (plan §8.2). Ranks > 3 render as a neutral rank disc (leaderboard uses
//! that fallback itself).

use leptos::prelude::*;

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum MedalKind {
    #[default]
    Gold,
    Silver,
    Bronze,
}

const fn kind_class(k: MedalKind) -> &'static str {
    match k {
        MedalKind::Gold => "medal-gold",
        MedalKind::Silver => "medal-silver",
        MedalKind::Bronze => "medal-bronze",
    }
}

impl MedalKind {
    /// Podium rank → medal kind (ranks > 3 are NOT medals — callers render a
    /// rank disc instead; this helper returns None for them).
    pub fn from_rank(rank: u32) -> Option<Self> {
        match rank {
            1 => Some(MedalKind::Gold),
            2 => Some(MedalKind::Silver),
            3 => Some(MedalKind::Bronze),
            _ => None,
        }
    }
}

#[component]
pub fn Medal(
    #[prop(default = MedalKind::Gold)] kind: MedalKind,
    #[prop(default = 32u32)] size: u32,
) -> impl IntoView {
    let gold = kind == MedalKind::Gold;
    view! {
        <span class="medal-wrap" style=format!("--medal-size: {size}px")>
            <svg class=format!("medal {}", kind_class(kind)) viewBox="0 0 32 36" aria-hidden="true">
                <path class="medal-ribbon" d="M10 1h5l3 4-4 9-4-9z"/>
                <path class="medal-ribbon" d="M22 1h-5l-3 4 4 9 4-9z"/>
                <circle class="medal-disc" cx="16" cy="23" r="11"/>
                <circle class="medal-inner" cx="16" cy="23" r="8"/>
                <path class="medal-star" d="M16 18.5l1.5 3.2 3.5.5-2.5 2.5.6 3.5-3.1-1.7-3.1 1.7.6-3.5-2.5-2.5 3.5-.5z"/>
            </svg>
            {gold.then(|| view! { <span class="medal-shine"/> })}
            <span class="sr-only">{match kind {
                MedalKind::Gold => "الميدالية الذهبية",
                MedalKind::Silver => "الميدالية الفضية",
                MedalKind::Bronze => "الميدالية البرونزية",
            }}</span>
        </span>
    }
}
