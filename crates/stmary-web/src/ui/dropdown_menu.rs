//! DropdownMenu — row-actions "⋮" menu (plan §8.2). Click-outside closing via
//! a transparent fixed backdrop rendered while open (no document listener to
//! manage).

use std::sync::Arc;

use leptos::prelude::*;

use crate::ui::icon::{Icon, IconName};

/// One action row; `danger` renders the destructive tone.
#[derive(Clone)]
pub struct MenuAction {
    pub label: String,
    pub danger: bool,
    pub on_select: Arc<dyn Fn() + Send + Sync>,
}

impl MenuAction {
    pub fn new(
        label: impl Into<String>,
        danger: bool,
        on_select: impl Fn() + Send + Sync + 'static,
    ) -> Self {
        Self {
            label: label.into(),
            danger,
            on_select: Arc::new(on_select),
        }
    }
}

#[component]
pub fn DropdownMenu(actions: Vec<MenuAction>) -> impl IntoView {
    let open: RwSignal<bool> = RwSignal::new(false);
    view! {
        <span class="dropdown-menu">
            {move || {
                open.get().then(|| {
                    view! {
                        <span
                            class="menu-backdrop"
                            aria-hidden="true"
                            on:click=move |_| open.set(false)
                        />
                    }
                })
            }}
            <button
                type="button"
                class="menu-trigger"
                aria-label="إجراءات"
                aria-haspopup="menu"
                aria-expanded=move || open.get()
                on:click=move |_| open.update(|o| *o = !*o)
            >
                <Icon name=IconName::MoreVertical/>
            </button>
            {move || {
                open.get().then(|| {
                    view! {
                        <div class="menu-pop" role="menu">
                            {actions
                                .clone()
                                .into_iter()
                                .map(|a| {
                                    let open2 = open;
                                    view! {
                                        <button
                                            type="button"
                                            role="menuitem"
                                            class=if a.danger { "menu-item menu-danger" } else { "menu-item" }
                                            on:click=move |_| {
                                                open2.set(false);
                                                (a.on_select)();
                                            }
                                        >
                                            {a.label.clone()}
                                        </button>
                                    }
                                })
                                .collect::<Vec<_>>()}
                        </div>
                    }
                })
            }}
        </span>
    }
}
