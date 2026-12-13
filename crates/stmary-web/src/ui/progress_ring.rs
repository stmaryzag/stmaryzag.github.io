//! ProgressRing — SVG ring with animated `stroke-dashoffset` (plan §8.2;
//! transition animates on percent changes because the node persists).

use leptos::prelude::*;

#[component]
pub fn ProgressRing(
    percent: RwSignal<f64>,
    #[prop(default = 64u32)] size: u32,
    #[prop(default = 6u32)] stroke: u32,
    #[prop(optional, into)] color: Option<String>,
    #[prop(optional, into)] label: Option<String>,
) -> impl IntoView {
    // viewBox 36×36, r = 15.5 → circumference ≈ 97.39.
    let radius = 15.5f64;
    let circ = 2.0 * std::f64::consts::PI * radius;
    let stroke_col = color.unwrap_or_else(|| "var(--accent-2)".into());
    view! {
        <span class="progress-ring" style=format!("--ring-size: {size}px")>
            <svg viewBox="0 0 36 36" aria-hidden="true">
                <circle class="ring-track" cx="18" cy="18" r=radius fill="none" stroke-width=stroke/>
                <circle
                    class="ring-fill"
                    cx="18"
                    cy="18"
                    r=radius
                    fill="none"
                    stroke-width=stroke
                    stroke=stroke_col.clone()
                    stroke-linecap="round"
                    style=move || {
                        let pct = percent.get().clamp(0.0, 100.0);
                        let offset = circ * (1.0 - pct / 100.0);
                        format!(
                            "stroke-dasharray: {circ:.2}; stroke-dashoffset: {offset:.2}; \
                             transform: rotate(-90deg); transform-origin: 50% 50%;"
                        )
                    }
                />
            </svg>
            <span class="ring-center">
                <span class="ring-pct ltr-token">{move || format!("{}%", percent.get().round() as u32)}</span>
                {label.map(|l| view! { <span class="ring-label">{l}</span> })}
            </span>
        </span>
    }
}
