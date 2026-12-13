//! # stmary-web
//!
//! Leptos CSR app for **تطبيق الشمامسة** (plan §1.1 / §3–§8): interop with the
//! `window.__FB` Firebase shim + OneSignal, stores, the custom hash router
//! (plan §3.4 fallback — `leptos_router` 0.8 has no hash mode), the nav
//! shell (§7 shell row) and the B1 core control kit. The wasm entry point is
//! the `stmary-web` bin (`src/main.rs`), which calls [`launch`].
//!
//! Business math lives in `stmary-core` — this crate has none.

#![cfg_attr(
    not(test),
    deny(
        clippy::unwrap_used,
        clippy::expect_used,
        clippy::todo,
        clippy::unimplemented
    )
)]
// cdylib crate-type (plan §1.1) makes rustc treat unused pub items as dead
// code; the full §3.1 shim API + §8.2 kit ship in B1 and are consumed by
// stages C+. Real dead code is still caught by review + verify.sh greps.
#![allow(dead_code)]

mod app;
mod interop;
mod layout;
mod pages;
mod platform;
mod router;
mod store;
mod ui;

use leptos::prelude::*;

/// Mounts the app and removes the static Arabic splash (plan §8.4:
/// "جارٍ تحميل تطبيق الشمامسة…" overlay from `index.html`).
pub fn launch() {
    mount_to_body(app::App);
    remove_splash();
}

/// Removes the `#splash` overlay after the first synchronous render.
fn remove_splash() {
    if let Some(el) = web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.get_element_by_id("splash"))
    {
        el.remove();
    }
}
