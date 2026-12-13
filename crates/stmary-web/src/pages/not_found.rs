//! 404 fallback view (plan §3.4).

use crate::router::RouterCtx;
use crate::ui::empty_state::EmptyState;
use crate::ui::icon::IconName as EmptyIcon;
use leptos::prelude::*;

#[component]
pub fn NotFound() -> impl IntoView {
    let router: RouterCtx = expect_context();
    let navigate = router.clone();
    view! {
        <div class="center-screen">
            <EmptyState
                icon=EmptyIcon::Search
                hint="الصفحة غير موجودة — تأكد من الرابط"
                action_label="العودة إلى الرئيسية"
                on_action=Box::new(move |_| navigate.navigate("/"))
            />
        </div>
    }
}
