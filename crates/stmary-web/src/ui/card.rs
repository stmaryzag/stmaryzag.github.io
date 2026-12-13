//! Card — glass-surface container (plan §8.2).

use leptos::prelude::*;

#[component]
pub fn Card(
    #[prop(optional, into)] class: Option<String>,
    #[prop(optional, into)] title: Option<String>,
    #[prop(optional, into)] subtitle: Option<String>,
    children: Children,
) -> impl IntoView {
    view! {
        <div class=move || format!("card {}", class.clone().unwrap_or_default())>
            {title.map(|t| view! { <h3 class="card-title">{t}</h3> })}
            {subtitle.map(|s| view! { <p class="card-subtitle">{s}</p> })}
            <div class="card-body">{children()}</div>
        </div>
    }
}
