//! Demo login page (plan §3.1 demo mode): 5 one-click role buttons
//! (password `123456`) + `#/demo?role=X` auto-login for scripted
//! verification, wired to the demo shim's signIn.

use crate::interop;
use crate::router::RouterCtx;
use crate::store::auth::AuthStore;
use crate::store::toasts::Toasts;
use crate::ui::button::{Button, ButtonVariant};
use crate::ui::card::Card;
use leptos::prelude::*;

/// Role key (the `?role=` param) → demo username.
fn role_username(role: &str) -> Option<&'static str> {
    match role {
        "admin" => Some("admin"),
        "chorus_admin" => Some("kirlus"),
        "assistant" => Some("bishoy"),
        "deacon" => Some("mina"),
        "parent" => Some("p_mina"),
        _ => None,
    }
}

const ROLE_BUTTONS: [(&str, &str); 5] = [
    ("admin", "مدير النظام"),
    ("chorus_admin", "أدمن الخورس"),
    ("assistant", "خادم"),
    ("deacon", "شماس"),
    ("parent", "ولي أمر"),
];

fn sign_in_as(router: &RouterCtx, toasts: &Toasts, username: &str) {
    let username = username.to_string();
    let router = router.clone();
    let toasts = *toasts;
    leptos::task::spawn_local(async move {
        match interop::sign_in(&username, "123456").await {
            Ok(_) => router.navigate("/"),
            Err(e) => toasts.error(e.arabic()),
        }
    });
}

#[component]
pub fn DemoLogin(role: Option<String>) -> impl IntoView {
    let router: RouterCtx = expect_context();
    let toasts: Toasts = expect_context();
    let auth: AuthStore = expect_context();
    // `#/demo?role=X` auto-login (scripted verification path).
    if let Some(role_key) = role.as_deref().and_then(role_username) {
        sign_in_as(&router, &toasts, role_key);
    }
    let buttons: Vec<(String, String)> = ROLE_BUTTONS
        .iter()
        .map(|(key, label)| (key.to_string(), label.to_string()))
        .collect();
    view! {
        <div class="demo-login center-screen">
            <Card title="وضع التجربة" subtitle="اختر دورًا للدخول — كلمة المرور للجميع 123456">
                <div class="demo-roles">
                    {buttons
                        .into_iter()
                        .map(|(key, label)| {
                            let router2 = router.clone();
                            let toasts2 = toasts;
                            let key2 = key.clone();
                            let class2 = format!("demo-role-{key}");
                            view! {
                                <Button
                                    variant=ButtonVariant::Primary
                                    class=class2
                                    on_click=Box::new(move |_| {
                                        let username = role_username(&key2)
                                            .unwrap_or_default()
                                            .to_string();
                                        sign_in_as(&router2, &toasts2, &username);
                                    })
                                >
                                    {label}
                                </Button>
                            }
                        })
                        .collect_view()}
                </div>
                <p class="demo-status">
                    {move || {
                        let user = auth.user.get();
                        user.map(|u| {
                            format!(
                                "الحساب الحالي: {} ({})",
                                u.full_name.clone().unwrap_or_default(),
                                u.username.clone().unwrap_or_default(),
                            )
                        })
                        .unwrap_or_else(|| "لم تسجّل الدخول بعد".to_string())
                    }}
                </p>
            </Card>
        </div>
    }
}
