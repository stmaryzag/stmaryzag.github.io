//! ErrorState — failed-load retry card in Arabic (plan §8.2). Companion to
//! EmptyState (B1): `EmptyState` = no data, `ErrorState` = load failed.

use crate::ui::button::{Button, ButtonVariant, ClickFn};
use crate::ui::icon::{Icon, IconName};
use leptos::prelude::*;

#[component]
pub fn ErrorState(
    #[prop(optional, into)] message: Option<String>,
    #[prop(optional)] on_retry: Option<ClickFn>,
) -> impl IntoView {
    let msg =
        message.unwrap_or_else(|| "تعذّر تحميل البيانات — تحقق من الاتصال ثم أعد المحاولة".into());
    let retry_label: String = "إعادة المحاولة".into();
    view! {
        <div class="error-state" role="alert">
            <span class="error-icon"><Icon name=IconName::AlertTriangle/></span>
            <p class="error-msg">{msg}</p>
            {on_retry.map(|retry| {
                view! {
                    <Button
                        variant=ButtonVariant::Soft
                        on_click=Box::new(retry)
                    >
                        <Icon name=IconName::RefreshCw size=16/>
                        {retry_label}
                    </Button>
                }
            })}
        </div>
    }
}
