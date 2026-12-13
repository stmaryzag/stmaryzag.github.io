//! PushBanner — the opt-in notification prompt (plan §8.2 spec):
//! hidden when permission is granted/denied/unsupported; "ليس الآن" writes
//! `push_banner_dismissed_at` to localStorage with 48h suppression; iOS
//! Safari additionally gets the home-screen-install guidance; state is
//! re-evaluated after `requestPermission` resolves and on window focus.

use std::sync::Arc;

use leptos::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::window;

use crate::ui::button::{Button, ButtonVariant};
use crate::ui::icon::{Icon, IconName};
use crate::ui::motion::{
    is_ios_safari, notification_permission, now_ms, request_notification_permission,
};

const DISMISS_KEY: &str = "push_banner_dismissed_at";
const SUPPRESS_MS: f64 = 48.0 * 3600.0 * 1000.0;

fn dismissed_recently() -> bool {
    window()
        .and_then(|w| w.local_storage().ok().flatten())
        .and_then(|s| s.get_item(DISMISS_KEY).ok().flatten())
        .and_then(|v| v.parse::<f64>().ok())
        .map(|at| now_ms() - at < SUPPRESS_MS)
        .unwrap_or(false)
}

fn store_dismissal() {
    if let Some(Some(storage)) = window().map(|w| w.local_storage().ok().flatten()) {
        let _ = storage.set_item(DISMISS_KEY, &now_ms().to_string());
    }
}

fn initial_show() -> bool {
    notification_permission() == "default" && !dismissed_recently()
}

#[component]
pub fn PushBanner() -> impl IntoView {
    let state: RwSignal<bool> = RwSignal::new(initial_show());
    let refresh: Arc<dyn Fn() + Send + Sync> = Arc::new(move || {
        state.set(initial_show());
    });
    // Re-evaluate when the tab regains focus (permission-change hook).
    let cb: wasm_bindgen::closure::Closure<dyn Fn()> = wasm_bindgen::closure::Closure::new({
        let refresh = refresh.clone();
        move || refresh()
    });
    if let Some(w) = window() {
        let _ = w.add_event_listener_with_callback("focus", cb.as_ref().unchecked_ref());
    }
    cb.forget();
    let ios = is_ios_safari();
    view! {
        {move || {
            state.get().then(|| {
                let refresh2 = refresh.clone();
                view! {
                    <div class="push-banner" role="dialog" aria-label="تفعيل الإشعارات">
                        <span class="push-icon"><Icon name=IconName::Bell/></span>
                        <div class="push-body">
                            <p class="push-title">فعّل الإشعارات</p>
                            <p class="push-text">لتبقى على اطلاع بالحضور والنقاط والترقيات أولًا بأول.</p>
                            {ios.then(|| view! {
                                <p class="push-ios">
                                    "على iPhone: أضف التطبيق إلى الشاشة الرئيسية أولاً (زر المشاركة ← «إضافة إلى الشاشة الرئيسية») ثم فعّل الإشعارات من إعدادات التطبيق."
                                </p>
                            })}
                        </div>
                        <span class="push-actions">
                            <Button
                                variant=ButtonVariant::Primary
                                on_click=Box::new(move |_| {
                                    let refresh3 = refresh2.clone();
                                    request_notification_permission(move |perm| {
                                        if perm == "granted" || perm == "denied" {
                                            state.set(false);
                                        } else {
                                            refresh3();
                                        }
                                    });
                                })
                            >
                                "تفعيل الإشعارات"
                            </Button>
                            <Button
                                variant=ButtonVariant::Ghost
                                on_click=Box::new(move |_| {
                                    store_dismissal();
                                    state.set(false);
                                })
                            >
                                "ليس الآن"
                            </Button>
                        </span>
                        <button
                            type="button"
                            class="push-close"
                            aria-label="إغلاق"
                            on:click=move |_| {
                                store_dismissal();
                                state.set(false);
                            }
                        >
                            "✕"
                        </button>
                    </div>
                }
            })
        }}
    }
}
