//! RankUpMoment — the 2.5s golden rank-up ceremony (plan §9.2 a):
//! full-screen golden overlay, halo particles, shield reveal, level title
//! reveal; auto-closes; REPLAY API = flip `open` true again (profile screen
//! wires a "replay" button). Level color from the core catalog.

use leptos::prelude::*;

use crate::ui::level_badge::tier_for_level;

const CEREMONY_MS: u32 = 2500;

#[component]
pub fn RankUpMoment(open: RwSignal<bool>, level: u32) -> impl IntoView {
    let tier = tier_for_level(level);
    let color = tier.color;
    let title = tier.title;
    let icon = tier.icon;
    Effect::new(move |was_open: Option<bool>| {
        let is_open = open.get();
        if is_open && was_open != Some(true) {
            let o = open;
            gloo_timers::callback::Timeout::new(CEREMONY_MS, move || o.set(false)).forget();
        }
        is_open
    });
    view! {
        {move || {
            open.get().then(|| {
                view! {
                    <div class="rankup-overlay" role="alert" aria-label="ترقية مستوى">
                        // halo particles (CSS-animated golden dots)
                        <span class="halo" aria-hidden="true">
                            {(0..14)
                                .map(|i| view! {
                                    <span class="halo-dot" style=format!("--h: {i}")/>
                                })
                                .collect::<Vec<_>>()}
                        </span>
                        <div class="rankup-core">
                            <crate::ui::level_badge::LevelBadge level=level size=84 with_aura=true/>
                            <span class="rankup-eyebrow">"🎉 ترقية المستوى!"</span>
                            <h2 class="rankup-title" style=color>
                                {format!("{icon} {title}")}
                            </h2>
                            <p class="rankup-sub">{format!("وصلت إلى المستوى {level} — أحسنت! واصل التقدم")}</p>
                            <button
                                type="button"
                                class="rankup-skip"
                                aria-label="تخطي"
                                on:click=move |_| open.set(false)
                            >
                                "تخطي"
                            </button>
                        </div>
                    </div>
                }
            })
        }}
    }
}
