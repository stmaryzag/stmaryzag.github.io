//! Motion/device capability probes — thin wrappers over `matchMedia` /
//! `navigator` (plan §8.1 reduced-motion switch, §8.2 iOS home-screen hint).

use wasm_bindgen::JsCast;
use web_sys::window;

/// True when the user asked the OS for reduced motion (§8.1: animations snap
/// instantly, no aurora/starfield movement).
pub fn prefers_reduced_motion() -> bool {
    window()
        .and_then(|w| {
            w.match_media("(prefers-reduced-motion: reduce)")
                .ok()
                .flatten()
        })
        .map(|m| m.matches())
        .unwrap_or(false)
}

/// True on iPhone/iPad/iPod Safari — used by the PushBanner to render the
/// home-screen-install guidance text (§8.2).
pub fn is_ios_safari() -> bool {
    let Some(nav) = window().map(|w| w.navigator()) else {
        return false;
    };
    let platform = nav.platform().unwrap_or_default();
    if platform.contains("iPhone") || platform.contains("iPad") || platform.contains("iPod") {
        return true;
    }
    // Modern iPadOS 13+ masquerades as desktop Safari with Mac platform but
    // no `prefers-touch` alternative — the touch-points heuristic covers it.
    let touch = nav.max_touch_points();
    platform.contains("Mac") && touch > 1
}

/// Reads `window.Notification.permission` via plain JS reflection — avoids
/// depending on web-sys `Notification` feature flags. Returns
/// "default" | "granted" | "denied" | "unsupported".
pub fn notification_permission() -> String {
    js_sys::Reflect::get(
        &js_sys::global(),
        &wasm_bindgen::JsValue::from_str("Notification"),
    )
    .ok()
    .filter(|n| !n.is_undefined() && !n.is_null())
    .and_then(|n| {
        js_sys::Reflect::get(&n, &wasm_bindgen::JsValue::from_str("permission"))
            .ok()
            .and_then(|p| p.as_string())
    })
    .unwrap_or_else(|| "unsupported".to_string())
}

/// Calls `window.Notification.requestPermission()` and runs the callback with
/// the resolved permission string (or the current state on failure).
pub fn request_notification_permission(done: impl Fn(String) + 'static) {
    let res = js_sys::Reflect::get(
        &js_sys::global(),
        &wasm_bindgen::JsValue::from_str("Notification"),
    )
    .map_err(|_| ())
    .and_then(|n| {
        js_sys::Reflect::get(&n, &wasm_bindgen::JsValue::from_str("requestPermission"))
            .map_err(|_| ())
    })
    .and_then(|f| f.dyn_into::<js_sys::Function>().map_err(|_| ()))
    .and_then(|f| f.call0(&js_sys::global()).map_err(|_| ()))
    .and_then(|ret| ret.dyn_into::<js_sys::Promise>().map_err(|_| ()));
    match res {
        Ok(promise) => {
            leptos::task::spawn_local(async move {
                let ret = wasm_bindgen_futures::JsFuture::from(promise).await;
                let perm = ret.ok().and_then(|v| v.as_string()).unwrap_or_default();
                done(perm);
            });
        }
        Err(()) => done(notification_permission()),
    }
}

/// Current epoch milliseconds (the PushBanner suppression clock).
pub fn now_ms() -> f64 {
    js_sys::Date::now()
}
