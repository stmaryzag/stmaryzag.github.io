//! Tooltip — CSS-only bubble on hover AND focus-visible (plan §8.2; the
//! style lives in components.css — `::after` with `attr(data-tip)`).

use leptos::prelude::*;

#[component]
pub fn Tooltip(#[prop(into)] text: String, children: ChildrenFn) -> impl IntoView {
    view! {
        <span class="tooltip" data-tip=text tabindex="0">
            {children()}
        </span>
    }
}
