//! App — providers (toast store, auth store, group store, notifications store,
//! router context) + router + toast host (plan §1.1 app.rs).

use crate::router::{Router, RouterCtx};
use crate::store::auth::AuthStore;
use crate::store::group::GroupStore;
use crate::store::notifications::NotificationsStore;
use crate::store::toasts::Toasts;
use crate::ui::toast::ToastHost;
use leptos::prelude::*;

#[component]
pub fn App() -> impl IntoView {
    // Seasonal Coptic theming (plan §8.1): the feast/fast detector tags
    // <body> with `season-*` — tokens.css tints the aurora + accent vars
    // under it (ordinary time adds nothing). Mount-time one-shot.
    if let Some(cls) =
        crate::ui::season::body_class(&crate::pages::dashboard::deacon::now_local_date())
    {
        if let Some(body) = web_sys::window()
            .and_then(|w| w.document())
            .and_then(|d| d.body())
        {
            let _ = body.class_list().add_1(cls);
        }
    }
    provide_context(Toasts::new());
    let auth = AuthStore::start();
    provide_context(auth);
    provide_context(GroupStore::start());
    provide_context(NotificationsStore::start(&auth));
    provide_context(RouterCtx::install());
    view! {
        <div class="app-root" dir="rtl" lang="ar">
            // Background FX (§8.1): 2 slow aurora blobs (30s) + 3 starfield
            // layers; `prefers-reduced-motion` freezes them (animations.css).
            <div class="bg-fx" aria-hidden="true">
                <span class="aurora a1"/>
                <span class="aurora a2"/>
                <span class="stars stars-1"/>
                <span class="stars stars-2"/>
                <span class="stars stars-3"/>
            </div>
            <Router/>
            <ToastHost/>
        </div>
    }
}
