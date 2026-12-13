//! SearchInput — debounced (300ms) search field (plan §8.2).

use std::cell::Cell;
use std::rc::Rc;

use leptos::prelude::*;

const DEBOUNCE_MS: u32 = 300;

/// `query` receives the debounced value; the raw input text stays internal.
#[component]
pub fn SearchInput(
    query: RwSignal<String>,
    #[prop(optional, into)] placeholder: Option<String>,
    #[prop(default = DEBOUNCE_MS)] debounce_ms: u32,
) -> impl IntoView {
    let (text, set_text) = signal(String::new());
    let placeholder = placeholder.unwrap_or_else(|| "بحث…".into());
    let generation: Rc<Cell<u32>> = Rc::new(Cell::new(0));
    let gen2 = generation.clone();
    view! {
        <div class="search-input">
            <span class="search-icon" aria-hidden="true">"🔍"</span>
            <input
                type="search"
                class="input"
                placeholder=placeholder
                prop:value=move || text.get()
                on:input=move |ev| {
                    let v = event_target_value(&ev);
                    set_text.set(v.clone());
                    gen2.set(gen2.get() + 1);
                    let gen = gen2.get();
                    let probe = generation.clone();
                    gloo_timers::callback::Timeout::new(debounce_ms, move || {
                        if probe.get() == gen {
                            query.set(v);
                        }
                    })
                    .forget();
                }
            />
        </div>
    }
}
