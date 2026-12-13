//! StreakFlame — animated gradient flame whose scale grows with the streak
//! (plan §8.2). Pure presentation: the streak number itself is computed by
//! core `compute_streak` upstream.

use leptos::prelude::*;

#[component]
pub fn StreakFlame(streak: u32, #[prop(optional, into)] label: Option<String>) -> impl IntoView {
    // 1.0 at streak 0 → 1.5 at streak ≥ 30 (diminishing returns).
    let scale = 1.0 + (streak.min(30) as f64 / 60.0);
    let label = label.unwrap_or_else(|| "يوم حضور متتالي".into());
    let low = streak < 7;
    view! {
        <span
            class=if low { "streak-flame flame-low" } else { "streak-flame" }
            style=format!("--flame-scale: {scale:.3}")
            role="img"
        >
            <span class="flame-core" aria-hidden="true">
                <span class="flame-inner"/>
            </span>
            <span class="streak-count ltr-token">{streak}</span>
            <span class="streak-label">{label}</span>
        </span>
    }
}
