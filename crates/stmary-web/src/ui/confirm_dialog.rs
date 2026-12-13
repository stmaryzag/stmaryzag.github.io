//! ConfirmDialog — danger-styled confirmation built on Modal (plan §8.2:
//! the unified Arabic replacement for the live app's window dialogs).
//!
//! The confirm action is an `Arc<ConfirmFn>` (Send+Sync) held in a signal:
//! Modal children closures must stay `Fn + Send + Sync`, so a boxed
//! `dyn Fn(MouseEvent)` cannot be captured directly (B1 could — it only
//! closed over `Copy` signals).

use std::sync::Arc;

use crate::ui::button::{Button, ButtonVariant};
use crate::ui::modal::Modal;
use leptos::prelude::*;

/// The confirm action — `Send + Sync` so it can cross the children-closure
/// boundary (`Arc`, cheaply cloneable per render).
pub type ConfirmFn = Arc<dyn Fn(leptos::ev::MouseEvent) + Send + Sync>;

#[component]
pub fn ConfirmDialog(
    open: RwSignal<bool>,
    #[prop(into)] message: String,
    #[prop(default = true)] danger: bool,
    #[prop(optional)] on_confirm: Option<ConfirmFn>,
) -> impl IntoView {
    let confirm_label: String = "تأكيد".into();
    let cancel_label: String = "إلغاء".into();
    let handler: RwSignal<Option<ConfirmFn>> = RwSignal::new(on_confirm);
    view! {
        <Modal open=open title="تأكيد الإجراء">
            <p class="confirm-msg">{message.clone()}</p>
            <div class="confirm-actions">
                <Button
                    clone:confirm_label
                    variant=if danger { ButtonVariant::Danger } else { ButtonVariant::Primary }
                    on_click=Box::new(move |ev| {
                        if let Some(h) = handler.get() {
                            h(ev);
                        }
                        open.set(false);
                    })
                >
                    {confirm_label}
                </Button>
                <Button
                    clone:cancel_label
                    variant=ButtonVariant::Ghost
                    on_click=Box::new(move |_| open.set(false))
                >
                    {cancel_label}
                </Button>
            </div>
        </Modal>
    }
}
