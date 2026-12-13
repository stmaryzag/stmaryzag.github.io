//! StatCard — icon + animated count-up (600ms ease-out, gloo-timers tick loop
//! — the rAF-equivalent of the live `animateNumber`) + delta chip
//! (plan §8.2). Snaps instantly under `prefers-reduced-motion` (§8.1).

use leptos::prelude::*;

use crate::ui::icon::{Icon, IconName};
use crate::ui::motion::prefers_reduced_motion;
use crate::ui::number_display::format_grouped;

const DURATION_MS: u32 = 600;
const STEP_MS: u32 = 40;

/// One tick of the count-up curve (ease-out cubic — live `animateNumber`).
fn eased_value(from: i64, to: i64, t: f64) -> i64 {
    let eased = 1.0 - (1.0 - t).powi(3);
    (from as f64 + (to - from) as f64 * eased).round() as i64
}

/// Self-terminating tick loop: each step schedules exactly one follow-up, so
/// the animation chain ends at `steps` ticks (no leaked timers).
fn step(displayed: RwSignal<i64>, from: i64, to: i64, steps: u32, n: u32) {
    if n >= steps {
        displayed.set(to);
        return;
    }
    displayed.set(eased_value(from, to, n as f64 / steps as f64));
    gloo_timers::callback::Timeout::new(STEP_MS, move || {
        step(displayed, from, to, steps, n + 1);
    })
    .forget();
}

fn animate_to(displayed: RwSignal<i64>, to: i64) {
    let from = displayed.get();
    if from == to {
        return;
    }
    if prefers_reduced_motion() {
        displayed.set(to);
        return;
    }
    let steps = (DURATION_MS / STEP_MS).max(1);
    step(displayed, from, to, steps, 0);
}

#[component]
pub fn StatCard(
    icon: IconName,
    #[prop(into)] label: String,
    value: RwSignal<i64>,
    #[prop(optional)] delta: Option<i64>,
    #[prop(optional, into)] color: Option<String>,
) -> impl IntoView {
    let displayed: RwSignal<i64> = RwSignal::new(0);
    Effect::new(move |prev: Option<i64>| {
        let target = value.get();
        if prev != Some(target) {
            animate_to(displayed, target);
        }
        target
    });
    view! {
        // Canonical anatomy (components.css `.stat-card`): icon tile at
        // inline-start, value+label stacked in the flexible inline-end body,
        // delta chip pinned to the inline-end edge — identical everywhere.
        <div class="stat-card" style=color>
            <span class="stat-icon"><Icon name=icon/></span>
            <div class="stat-body">
                <span class="stat-value count-up">{move || format_grouped(displayed.get())}</span>
                <span class="stat-label">{label}</span>
            </div>
            {delta.map(|d| {
                let up = d >= 0;
                let sign = if up { "+" } else { "-" };
                let cls = if up { "stat-delta delta-up" } else { "stat-delta delta-down" };
                view! {
                    <span class=cls dir="ltr">
                        <Icon name=if up { IconName::TrendingUp } else { IconName::TrendingDown } size=12/>
                        {format!("{sign}{}", format_grouped(d.unsigned_abs() as i64))}
                    </span>
                }
            })}
        </div>
    }
}
