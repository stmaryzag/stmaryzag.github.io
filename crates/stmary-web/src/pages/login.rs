//! Login page (plan §7 `/login` row): username-or-email + password with the
//! live `AuthContext.login` semantics (username → `${username}@deacons-app.local`,
//! APP_INVENTORY §5), Arabic error mapping via the interop error codes, a
//! loading state, the honest forgot-password modal (plan §2#8: no self-serve
//! reset exists — "التواصل مع أدمن الخورس لإعادة التعيين"), and redirect to `/`
//! on success. NO remember-me checkbox (APP_INVENTORY §9 issue 14 — it was
//! cosmetic only in the live app).

use crate::interop;
use crate::router::RouterCtx;
use crate::ui::button::{Button, ButtonVariant};
use crate::ui::modal::Modal;
use leptos::prelude::*;
use stmary_core::strings::{LOGIN_PASSWORD_LABEL_AR, LOGIN_USERNAME_LABEL_AR};

/// The `@deacons-app.local` auth-domain suffix (APP_INVENTORY §5, verbatim).
const LOCAL_DOMAIN: &str = "@deacons-app.local";

/// Live `login()` email resolution: trim; pass through when it already looks
/// like an email, else append the local domain.
fn to_auth_email(username_or_email: &str) -> String {
    let trimmed = username_or_email.trim();
    if trimmed.contains('@') {
        trimmed.to_string()
    } else {
        format!("{trimmed}{LOCAL_DOMAIN}")
    }
}

#[component]
pub fn Login() -> impl IntoView {
    let router: RouterCtx = expect_context();
    let username: RwSignal<String> = RwSignal::new(String::new());
    let password: RwSignal<String> = RwSignal::new(String::new());
    let show_pass: RwSignal<bool> = RwSignal::new(false);
    let error: RwSignal<Option<String>> = RwSignal::new(None);
    let loading: RwSignal<bool> = RwSignal::new(false);
    let forgot_open: RwSignal<bool> = RwSignal::new(false);

    // Copy-signal handles only — a plain fn so both submit handlers stay Fn.
    fn attempt_login(
        username: RwSignal<String>,
        password: RwSignal<String>,
        error: RwSignal<Option<String>>,
        loading: RwSignal<bool>,
        router: RouterCtx,
    ) {
        let user = username.get();
        let pass = password.get();
        if user.trim().is_empty() || pass.is_empty() {
            error.set(Some("أدخل اسم المستخدم وكلمة المرور.".into()));
            return;
        }
        error.set(None);
        loading.set(true);
        let email = to_auth_email(&user);
        leptos::task::spawn_local(async move {
            match interop::sign_in(&email, &pass).await {
                Ok(_) => router.navigate("/"),
                Err(e) => {
                    // Arabic mapping keyed on the interop {code} — the shared
                    // core map (Login.tsx verbatim) + message fallback.
                    error.set(Some(e.arabic()));
                    loading.set(false);
                }
            }
        });
    }

    view! {
        <div class="login-page center-screen">
            <div class="login-card">
                <div class="login-hero">
                    <span class="login-orb" aria-hidden="true">"🕊️"</span>
                    <h1 class="login-title">"تطبيق الشمامسة"</h1>
                    <p class="login-tagline">"نظام إدارة خورس الشمامسة"</p>
                </div>
                <form
                    class="login-form"
                    on:submit=move |ev: leptos::ev::SubmitEvent| {
                        ev.prevent_default();
                        attempt_login(username, password, error, loading, router.clone());
                    }
                >
                    {move || error.get().map(|e| view! {
                        <p class="login-error" role="alert">
                            <span class="error-icon" aria-hidden="true">"⚠"</span>
                            {e}
                        </p>
                    })}
                    <label class="login-field">
                        <span class="login-label">{LOGIN_USERNAME_LABEL_AR}</span>
                        <input
                            class="input ltr-token"
                            type="text"
                            name="username"
                            autocomplete="username"
                            dir="ltr"
                            placeholder="username"
                            prop:value=move || username.get()
                            on:input=move |ev| username.set(event_target_value(&ev))
                            disabled=move || loading.get()
                        />
                    </label>
                    <label class="login-field">
                        <span class="login-label">{LOGIN_PASSWORD_LABEL_AR}</span>
                        <span class="login-pass">
                            <input
                                class="input ltr-token"
                                type=move || if show_pass.get() { "text" } else { "password" }
                                name="password"
                                autocomplete="current-password"
                                dir="ltr"
                                placeholder="••••••"
                                prop:value=move || password.get()
                                on:input=move |ev| password.set(event_target_value(&ev))
                                disabled=move || loading.get()
                            />
                            <button
                                type="button"
                                class="login-eye"
                                aria-label=move || if show_pass.get() { "إخفاء كلمة المرور" } else { "إظهار كلمة المرور" }
                                on:click=move |_| show_pass.update(|s| *s = !*s)
                            >
                                {move || if show_pass.get() { "🙈" } else { "👁" }}
                            </button>
                        </span>
                    </label>
                    <button
                        type="submit"
                        class="btn btn-primary login-submit"
                        disabled=move || loading.get()
                    >
                        {move || if loading.get() { "جاري التحقق…" } else { "تسجيل الدخول" }}
                    </button>
                    <button type="button" class="login-forgot" on:click=move |_| forgot_open.set(true)>
                        "نسيت كلمة المرور؟"
                    </button>
                </form>
                <p class="login-demo-hint">
                    "تجربة؟ " <a class="login-demo-link" href="#/demo">"وضع التجربة"</a>
                </p>
            </div>
            <Modal open=forgot_open title="نسيت كلمة المرور؟">
                <div class="forgot-body">
                    <p>
                        "لا توجد إعادة تعيين ذاتية للحسابات — يتم إنشاء الحسابات وإدارة كلمات المرور بواسطة الخدمة. "
                    </p>
                    <p class="forgot-main">"التواصل مع أدمن الخورس لإعادة التعيين"</p>
                    <p class="forgot-sub">"سيصلك إشعار بكلمة مرور مؤقتة بعد إعادة التعيين."</p>
                    <Button variant=ButtonVariant::Soft on_click=Box::new(move |_| forgot_open.set(false))>
                        "إغلاق"
                    </Button>
                </div>
            </Modal>
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn username_becomes_local_domain_email() {
        // APP_INVENTORY §5 semantics — username → `${username}@deacons-app.local`.
        assert_eq!(to_auth_email("mina"), "mina@deacons-app.local");
        assert_eq!(to_auth_email(" mina "), "mina@deacons-app.local");
        // A real email passes through untouched.
        assert_eq!(to_auth_email("mina@example.com"), "mina@example.com");
        // Email-shaped input with surrounding spaces is trimmed.
        assert_eq!(to_auth_email("  a@b.c  "), "a@b.c");
    }
}
