//! Select — styled native select (plan §8.2; the full dropdown-menu control
//! is a later kit part).

use leptos::prelude::*;

/// `(value, label)` pairs; `value` mirrors the chosen `value`.
#[component]
pub fn Select(
    value: RwSignal<String>,
    options: Vec<(String, String)>,
    #[prop(optional, into)] aria_label: Option<String>,
) -> impl IntoView {
    view! {
        <select
            class="select"
            aria-label=aria_label
            on:change=move |ev| value.set(event_target_value(&ev))
        >
            {options
                .into_iter()
                .map(|(v, label)| {
                    let v2 = v.clone();
                    view! {
                        <option value=v.clone() selected=move || value.get() == v2>
                            {label}
                        </option>
                    }
                })
                .collect::<Vec<_>>()}
        </select>
    }
}
