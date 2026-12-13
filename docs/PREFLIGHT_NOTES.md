# PREFLIGHT NOTES — Leptos toolchain facts (VERIFIED in-sandbox, binding for Stages B+)

Verified by compiling + trunk-building a live smoke app (`/home/z/my-project/scripts/leptos-smoke`). Every fact below was proven by the compiler. Follow them EXACTLY; they override any contrary API memory.

1. **Pin these versions** (resolves as):
   - `leptos = { version = "0.8", features = ["csr"] }` → leptos 0.8.23
   - `wasm-bindgen = "0.2"` → 0.2.130 — MUST stay 0.2.130 to match the installed `wasm-bindgen-cli 0.2.130` (mismatch breaks trunk build).
   - `web-sys = { version = "0.3", features = [...] }` → 0.3.107 — use `"0.3"`, NOT `"0.2"` (0.2.x no longer exists in the crates index). Same for `js-sys = "0.3"`.
   - `leptos_router`: NO HashMatching in stable (0.8.17; only exists in 0.9-rc) → **the custom hash router (plan §3.4 contingency) is MANDATORY**. Do NOT add leptos_router as a dependency. Log deviation row in DIFFERENCES.md §router-fallback.
2. **Component signature**: `#[component] pub fn X() -> impl IntoView` — `Element` is NOT in the 0.8 prelude.
3. **Signals**: `let (count, set_count) = signal(0i32);` → tuple (Read, Write); `count.get()`, `set_count.update(|c| *c += 1)`. RwSignal via `RwSignal::new(...)` / `.get()` / `.set()` / `.update()`.
4. **JS listener pattern (verified)**:
   ```rust
   use wasm_bindgen::{closure::Closure, JsCast};
   use web_sys::window;
   let cb: Closure<dyn Fn()> = Closure::new(move || { /* update signal */ });
   let w = window().expect("no window");
   w.add_event_listener_with_callback("hashchange", cb.as_ref().unchecked_ref()).expect("...");
   std::mem::forget(cb); // app-lifetime listener (smoke pattern; in app use a guard type that removes on Drop where lifecycle matters)
   ```
   NOTE: `Closure::new(...)` REQUIRES the explicit type annotation `Closure<dyn Fn()>` (E0283 otherwise).
   web-sys features needed for the above: `["Window", "Location", "EventTarget"]` (add more per use: `Element`, `Document`, `HtmlElement`, `console::log` → `console` feature etc.).
5. **Mounting**: `fn main() { leptos::mount::mount_to_body(App); }` — bin target (src/main.rs) works with trunk; no [lib] crate-type needed for a bin-only crate. App crate name in workspace: keep plan §1.1 layout.
6. **view! macro**: standard syntax; `into_any()` available for dynamic match arms returning different views (`use leptos::prelude::*`).
7. **index.html + trunk**: script tag `<script type="module" src="/src/main.rs"></script>` — trunk 0.22.2 processes it (leading slash OK; the app is served at the site ROOT — user-site GitHub Pages, so root-relative asset paths are correct).
8. **Build commands that work**: `cargo build --target wasm32-unknown-unknown` (full leptos 0.8 tree compiles on this 2-core sandbox, ~10-15 min first time, incremental after), `trunk build` (produces dist/ with hashed wasm+js glue; debug wasm 1.5MB → release with `opt-level = "z"` will be well under the 3MB gate).
9. **Compile-contention rule**: only ONE cargo process at a time in this sandbox (a second concurrent cargo build was OOM-killed with SIGKILL). Orchestrator serializes builds; agents must not background cargo.
10. **Environment**: `export PATH="$HOME/.cargo/bin:$PATH"` needed in every shell. Tools preinstalled: cargo/rustc 1.100.1, wasm32-unknown-unknown target, trunk 0.22.2, wasm-bindgen-cli 0.2.130. crates.io index+CDN reachable.
