//! Toast host — renders the toast-store queue: 4 colors + progress bar,
//! award toasts sticky (plan §8.2).

use crate::store::toasts::{Toast, ToastKind, Toasts};
use leptos::prelude::*;

fn kind_class(kind: ToastKind) -> &'static str {
    match kind {
        ToastKind::Success => "toast-success",
        ToastKind::Error => "toast-error",
        ToastKind::Info => "toast-info",
        ToastKind::Award => "toast-award",
    }
}

/// Mounts the fixed toast host (once, from `App`).
#[component]
pub fn ToastHost() -> impl IntoView {
    let toasts: Toasts = expect_context();
    let list = toasts.list;
    view! {
        <div class="toast-host" role="status" aria-live="polite">
            <For each=move || list.get() key=|t| t.id let:toast>
                <ToastItem toast=toast/>
            </For>
        </div>
    }
}

#[component]
fn ToastItem(toast: Toast) -> impl IntoView {
    let toasts: Toasts = expect_context();
    let id = toast.id;
    let kind_cls = kind_class(toast.kind);
    let sticky = toast.sticky;
    let message = toast.message.clone();
    view! {
        <div class=format!("toast {kind_cls}")>
            <span class="toast-msg">{message}</span>
            {sticky.then(|| view! {
                <button class="toast-close" aria-label="إغلاق" on:click=move |_| toasts.dismiss(id)>
                    "✕"
                </button>
            })}
            {(!sticky).then(|| view! { <span class="toast-progress"/> })}
        </div>
    }
}
