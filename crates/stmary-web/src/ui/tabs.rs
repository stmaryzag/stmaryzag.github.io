//! Tabs — animated underline tab bar (plan §8.2). Content for the selected
//! tab is rendered by the parent (composable kit part).

use leptos::prelude::*;

#[derive(Clone)]
pub struct TabItem {
    pub label: String,
}

impl From<&str> for TabItem {
    fn from(label: &str) -> Self {
        Self {
            label: label.to_string(),
        }
    }
}

#[component]
pub fn Tabs(items: Vec<TabItem>, selected: RwSignal<usize>) -> impl IntoView {
    view! {
        <div class="tabs" role="tablist">
            {items
                .clone()
                .into_iter()
                .enumerate()
                .map(|(i, item)| {
                    let selected2 = selected;
                    view! {
                        <button
                            type="button"
                            role="tab"
                            aria-selected=move || selected2.get() == i
                            class=move || {
                                if selected2.get() == i { "tab tab-active" } else { "tab" }
                            }
                            on:click=move |_| selected2.set(i)
                        >
                            {item.label}
                        </button>
                    }
                })
                .collect::<Vec<_>>()}
        </div>
    }
}
