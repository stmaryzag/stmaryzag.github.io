//! Chip — selectable khorus-colored chip (plan §8.2). `color` (hex) drives the
//! `--khorus` custom property: selected state, glow and gradient accents.

use crate::ui::button::ClickFn;
use leptos::prelude::*;

#[component]
pub fn Chip(
    #[prop(into)] label: String,
    #[prop(default = false)] selected: bool,
    #[prop(optional, into)] color: Option<String>,
    #[prop(optional)] on_click: Option<ClickFn>,
) -> impl IntoView {
    let handler = on_click;
    let style = color.map(|c| format!("--khorus: {c}")).unwrap_or_default();
    view! {
        <button
            type="button"
            class=if selected { "chip chip-selected" } else { "chip" }
            style=style
            aria-pressed=selected
            on:click=move |ev| {
                if let Some(h) = &handler {
                    h(ev);
                }
            }
        >
            {label}
        </button>
    }
}
