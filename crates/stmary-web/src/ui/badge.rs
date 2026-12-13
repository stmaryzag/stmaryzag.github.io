//! Badge — status pill with dot (plan §8.2). Tones map to the token palette;
//! text stays ≥14px normal-weight on translucent tone backgrounds (AA).

use leptos::prelude::*;

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum BadgeTone {
    #[default]
    Neutral,
    Success,
    Info,
    Warning,
    Danger,
}

const fn tone_class(t: BadgeTone) -> &'static str {
    match t {
        BadgeTone::Neutral => "badge-neutral",
        BadgeTone::Success => "badge-success",
        BadgeTone::Info => "badge-info",
        BadgeTone::Warning => "badge-warning",
        BadgeTone::Danger => "badge-danger",
    }
}

#[component]
pub fn Badge(
    #[prop(default = BadgeTone::Neutral)] tone: BadgeTone,
    #[prop(default = true)] dot: bool,
    children: Children,
) -> impl IntoView {
    view! {
        <span class=format!("badge {}", tone_class(tone))>
            {dot.then(|| view! { <span class="badge-dot"/> })}
            {children()}
        </span>
    }
}
