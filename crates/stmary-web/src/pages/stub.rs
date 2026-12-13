//! StubView — B1 placeholder for every §7 screen (stage C+ replaces these).

use crate::router::RouterCtx;
use crate::ui::card::Card;
use crate::ui::empty_state::EmptyState;
use crate::ui::icon::IconName as EmptyIcon;
use leptos::prelude::*;

#[component]
pub fn StubView(
    #[prop(into)] title: String,
    #[prop(optional, into)] hint: Option<String>,
) -> impl IntoView {
    let router: RouterCtx = expect_context();
    let path = router.route.get_untracked().path();
    view! {
        <div class="stub-view">
            <Card title=title subtitle="هذه الشاشة تُبنى في مرحلة قادمة من خط الإنتاج">
                {hint.map(|h| view! { <p class="stub-hint">{h}</p> })}
                <p class="stub-path" dir="ltr">{path}</p>
                <EmptyState icon=EmptyIcon::Sparkles hint="لا توجد بيانات لعرضها بعد — أكمل تسجيل الدخول التجريبي"/>
            </Card>
        </div>
    }
}
