//! Modal — overlay dialog with focus trap + mobile full-bleed sheet ≤480px
//! (plan §8.2). Rendering is driven by the `open` signal (rendered only when
//! open, so the trap owns the top layer).

use leptos::prelude::*;
use wasm_bindgen::JsCast;

const FOCUSABLE: &str =
    "button:not([disabled]), [href], input, select, textarea, [tabindex]:not([tabindex=\"-1\"])";

/// Tab trap: cycle focusables inside the modal panel (current target).
fn trap_cycle(ev: &leptos::ev::KeyboardEvent) {
    if ev.key() != "Tab" {
        return;
    }
    let Some(panel) = ev
        .current_target()
        .and_then(|t| t.dyn_into::<web_sys::Element>().ok())
    else {
        return;
    };
    let Ok(list) = panel.query_selector_all(FOCUSABLE) else {
        return;
    };
    let len = list.length();
    if len == 0 {
        return;
    }
    let items: Vec<web_sys::HtmlElement> = (0..len)
        .filter_map(|i| list.item(i))
        .filter_map(|n| n.dyn_into::<web_sys::HtmlElement>().ok())
        .collect();
    let active = web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.active_element());
    let idx = active
        .as_ref()
        .and_then(|a| {
            let a_node: &web_sys::Node = a;
            items.iter().position(|i| i.is_same_node(Some(a_node)))
        })
        .unwrap_or(0);
    let next = if ev.shift_key() {
        if idx == 0 {
            items.len() - 1
        } else {
            idx - 1
        }
    } else {
        (idx + 1) % items.len()
    };
    ev.prevent_default();
    if let Some(el) = items.get(next) {
        let _ = el.focus();
    }
}

#[component]
pub fn Modal(
    open: RwSignal<bool>,
    #[prop(optional, into)] title: Option<String>,
    children: ChildrenFn,
) -> impl IntoView {
    view! {
        {move || {
            open.get().then(|| {
                view! {
                    <div class="modal-overlay" on:click=move |_| open.set(false)>
                        <div
                            class="modal-panel"
                            role="dialog"
                            aria-modal="true"
                            tabindex="-1"
                            autofocus
                            on:click=|ev| {
                                // clicks inside the panel must not close the modal
                                ev.stop_propagation();
                            }
                            on:keydown=move |ev: leptos::ev::KeyboardEvent| trap_cycle(&ev)
                        >
                            <span
                                class="modal-close"
                                role="button"
                                aria-label="إغلاق"
                                tabindex="0"
                                on:click=move |_| open.set(false)
                            >
                                "✕"
                            </span>
                            {title.clone().map(|t| view! { <h3 class="modal-title">{t}</h3> })}
                            <div class="modal-content">{children()}</div>
                        </div>
                    </div>
                }
            })
        }}
    }
}
