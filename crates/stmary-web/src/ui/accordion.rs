//! Accordion — exclusive-open collapsible sections (plan §8.2). Bodies are
//! boxed view closures so callers compose arbitrary content per item.

use std::sync::Arc;

use leptos::prelude::*;

/// Lazy body renderer (owned per item; Send+Sync so views stay Send).
pub type ViewFn = Arc<dyn Fn() -> AnyView + Send + Sync>;

/// One accordion entry: heading + lazily-built body.
#[derive(Clone)]
pub struct AccItem {
    pub title: String,
    pub body: ViewFn,
}

impl AccItem {
    pub fn new(
        title: impl Into<String>,
        body: impl Fn() -> AnyView + Send + Sync + 'static,
    ) -> Self {
        Self {
            title: title.into(),
            body: Arc::new(body),
        }
    }
}

#[component]
pub fn Accordion(items: Vec<AccItem>) -> impl IntoView {
    let open: RwSignal<Option<usize>> = RwSignal::new(None);
    view! {
        <div class="accordion">
            {items
                .into_iter()
                .enumerate()
                .map(|(i, item)| {
                    let open2 = open;
                    view! {
                        <div class="acc-item">
                            <button
                                type="button"
                                class=move || {
                                    if open2.get() == Some(i) { "acc-head acc-open" } else { "acc-head" }
                                }
                                aria-expanded=move || open2.get() == Some(i)
                                on:click=move |_| {
                                    open.update(|o| {
                                        *o = if *o == Some(i) { None } else { Some(i) };
                                    });
                                }
                            >
                                <span>{item.title.clone()}</span>
                                <span class="acc-chevron" aria-hidden="true">
                                    <crate::ui::icon::Icon name=crate::ui::icon::IconName::ChevronDown size=16/>
                                </span>
                            </button>
                            {move || {
                                if open.get() == Some(i) {
                                    (item.body)()
                                } else {
                                    view! { <span class="hidden"/> }.into_any()
                                }
                            }}
                        </div>
                    }
                })
                .collect::<Vec<_>>()}
        </div>
    }
}
