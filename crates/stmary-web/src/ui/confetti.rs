//! Confetti — CSS particle burst (plan §8.2). Palette is the live
//! `fireConfetti` set verbatim; particle placement is a deterministic LCG so
//! replays are identical (pure — no OS entropy in the core-facing layers).

use std::cell::Cell;
use std::rc::Rc;

use leptos::prelude::*;

/// Live `fireConfetti` colors (src/lib/gamification.ts) — binding.
pub const CONFETTI_COLORS: [&str; 6] = [
    "#F5C242", "#8B5CF6", "#10B981", "#F43F5E", "#0EA5E9", "#FFD700",
];

const FALL_MS: u32 = 4200;

struct Piece {
    left: f64,
    color: &'static str,
    duration_s: f64,
    delay_s: f64,
    round: bool,
    spin: u32,
}

fn particles(count: u32, seed: u64) -> Vec<Piece> {
    let state = Rc::new(Cell::new(seed | 1));
    let rand01 = move || {
        let s = state.get();
        state.set(
            s.wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407),
        );
        ((s >> 33) & 0xffff) as f64 / 65535.0
    };
    let mut out = Vec::with_capacity(count as usize);
    for _ in 0..count {
        let r = rand01();
        out.push(Piece {
            left: r * 100.0,
            color: CONFETTI_COLORS[((rand01() * 6.0) as usize) % CONFETTI_COLORS.len()],
            duration_s: (FALL_MS as f64 / 1000.0) * (0.6 + rand01() * 0.4),
            delay_s: rand01() * 0.5,
            round: rand01() > 0.5,
            spin: (r * 360.0) as u32,
        });
    }
    out
}

/// Fires a burst when `show` flips to `true`; auto-clears after the fall.
/// Setting `show` true again replays the ceremony (§9.2 replay API).
#[component]
pub fn Confetti(
    show: RwSignal<bool>,
    #[prop(default = 50u32)] count: u32,
    #[prop(default = 7u64)] seed: u64,
) -> impl IntoView {
    let pieces = particles(count, seed);
    Effect::new(move |was_shown: Option<bool>| {
        let showing = show.get();
        if showing && was_shown != Some(true) {
            let s = show;
            gloo_timers::callback::Timeout::new(FALL_MS + 600, move || s.set(false)).forget();
        }
        showing
    });
    view! {
        <div class="confetti-layer" aria-hidden="true">
            {move || {
                show.get().then(|| {
                    pieces
                        .iter()
                        .map(|p| {
                            let radius = if p.round { "border-radius: 50%" } else { "" };
                            view! {
                                <span
                                    class="confetti-piece"
                                    style=format!(
                                        "left: {:.1}%; background: {}; animation-duration: {:.2}s; \
                                         animation-delay: {:.2}s; transform: rotate({}deg); {radius}",
                                        p.left,
                                        p.color,
                                        p.duration_s,
                                        p.delay_s,
                                        p.spin,
                                    )
                                />
                            }
                        })
                        .collect::<Vec<_>>()
                })
            }}
        </div>
    }
}
