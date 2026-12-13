//! ProgressBar — gradient fill from the inline-start origin (plan §8.2/§8.1:
//! RTL-logical geometry — the fill grows from the reading start edge).

use leptos::prelude::*;

#[component]
pub fn ProgressBar(
    percent: RwSignal<f64>,
    #[prop(optional, into)] color: Option<String>,
    #[prop(optional, into)] label: Option<String>,
) -> impl IntoView {
    let fill = color.unwrap_or_default();
    view! {
        <div class="progress-bar" role="progressbar">
            {label.map(|l| view! { <span class="bar-label">{l}</span> })}
            <div class="bar-track">
                <div
                    class="bar-fill"
                    style=move || {
                        let pct = percent.get().clamp(0.0, 100.0);
                        let extra = if fill.is_empty() { String::new() } else { format!("; background: {fill}") };
                        format!("inline-size: {pct:.1}%{extra}")
                    }
                />
            </div>
        </div>
    }
}
