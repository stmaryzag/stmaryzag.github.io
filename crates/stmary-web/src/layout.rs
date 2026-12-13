//! Layout — wraps routed content in the nav shell (plan §1.1 layout.rs).

use leptos::prelude::*;

#[component]
pub fn AppShell(children: Children) -> impl IntoView {
    view! {
        <crate::ui::nav_shell::NavShell>
            <div class="page">{children()}</div>
        </crate::ui::nav_shell::NavShell>
    }
}
