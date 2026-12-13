//! EmptyState — icon + Arabic hint + optional action (plan §8.2).

use crate::ui::button::{Button, ButtonVariant, ClickFn};
use crate::ui::icon::{Icon, IconName};
use leptos::prelude::*;

#[component]
pub fn EmptyState(
    #[prop(default = IconName::Search)] icon: IconName,
    #[prop(into)] hint: String,
    #[prop(optional, into)] action_label: Option<String>,
    #[prop(optional)] on_action: Option<ClickFn>,
) -> impl IntoView {
    view! {
        <div class="empty-state">
            <span class="empty-icon"><Icon name=icon/></span>
            <p class="empty-hint">{hint}</p>
            {action_label.zip(on_action).map(|(label, action)| {
                view! {
                    <Button
                        variant=ButtonVariant::Soft
                        on_click=Box::new(action)
                    >
                        {label}
                    </Button>
                }
            })}
        </div>
    }
}
