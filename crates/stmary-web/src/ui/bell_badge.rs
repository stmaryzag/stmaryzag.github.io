//! BellBadge — bell shortcut with the unread count badge (cap "9+", pop
//! animation class, plan §8.2).

use crate::router::RouterCtx;
use crate::ui::icon::{Icon, IconName};
use crate::ui::nav_items::badge_label;
use leptos::prelude::*;

#[component]
pub fn BellBadge(count: RwSignal<u32>) -> impl IntoView {
    view! {
        <button
            type="button"
            class="bell-btn"
            aria-label="الإشعارات"
            on:click=move |_| {
                let ctx: RouterCtx = expect_context();
                ctx.navigate("/notifications");
            }
        >
            <Icon name=IconName::Bell/>
            {move || {
                count.get().checked_sub(1).map(|_| {
                    view! { <span class="bell-count pop">{move || badge_label(count.get())}</span> }
                })
            }}
        </button>
    }
}
