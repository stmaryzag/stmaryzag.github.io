//! Collection/doc listener interop (`sub`/`subDoc`/`unsub`) — split from
//! `mod.rs` (C2: the error-callback `sub` extension pushed the file over
//! the ≤400-line budget; the split keeps every re-export path stable —
//! `interop::SubGuard` / `interop::subscribe*` unchanged).

use std::rc::Rc;

use wasm_bindgen::closure::Closure;
use wasm_bindgen::JsValue;

use super::{call_sync, DocEntry, DocSnapshot, DocsSnapshot, InteropError};

// ---------------------------------------------------------------------------
// Listener guard — Drop -> unsub (plan §3.2)
// ---------------------------------------------------------------------------

struct SubInner {
    id: String,
    /// Keep the JS-facing callback alive as long as the subscription lives.
    closure: Closure<dyn FnMut(String)>,
    /// Optional error-callback (`sub` 4th arg) — kept alive with the docs
    /// callback so the shim can invoke either for the listener's lifetime.
    err_closure: Option<Closure<dyn FnMut(String)>>,
}

impl Drop for SubInner {
    fn drop(&mut self) {
        // Remove the JS listener BEFORE the closure fields drop.
        let _ = call_sync("unsub", &[JsValue::from_str(&self.id)]);
    }
}

/// Removes its Firestore listener when the last reference drops.
/// App-lifetime subscriptions use [`SubGuard::leak`].
pub struct SubGuard(Option<Rc<SubInner>>);

impl SubGuard {
    fn new(id: String, closure: Closure<dyn FnMut(String)>) -> Self {
        Self(Some(Rc::new(SubInner {
            id,
            closure,
            err_closure: None,
        })))
    }

    /// Constructs a guard whose error-callback is kept alive alongside the
    /// docs-callback (no `Rc` interior move — `Closure` is not `Clone`).
    fn new_err(
        id: String,
        closure: Closure<dyn FnMut(String)>,
        err_closure: Closure<dyn FnMut(String)>,
    ) -> Self {
        Self(Some(Rc::new(SubInner {
            id,
            closure,
            err_closure: Some(err_closure),
        })))
    }

    /// An empty guard (no listener attached).
    pub fn none() -> Self {
        Self(None)
    }

    /// Disable the Drop-unsub WITHOUT dropping the JS callback (app-lifetime
    /// listener, preflight note 4): the whole inner is leaked so the shim's
    /// stored `cb` stays invokable (dropping it made later shim callbacks
    /// hit wasm-bindgen's "closure invoked after being dropped").
    pub fn leak(mut self) {
        if let Some(inner) = self.0.take() {
            std::mem::forget(inner);
        }
    }

    pub fn id(&self) -> Option<&str> {
        self.0.as_ref().map(|i| i.id.as_str())
    }
}

impl Clone for SubGuard {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}

/// Collection listener → `unsubId` guarded by [`SubGuard`].
pub fn subscribe(
    coll: &str,
    opts: serde_json::Value,
    on_docs: impl Fn(&[DocEntry]) + 'static,
) -> Result<SubGuard, InteropError> {
    subscribe_err(coll, opts, on_docs, |_| {})
}

/// Collection listener with an error callback (`{code, message}` JSON string
/// from the shim's `onSnapshot` error path — FAILED_PRECONDITION composite
/// index misses etc.). Used by the notifications page's composite-index
/// fallback (plan §5.2 §inbox-retry).
pub fn subscribe_err(
    coll: &str,
    opts: serde_json::Value,
    on_docs: impl Fn(&[DocEntry]) + 'static,
    on_err: impl Fn(&InteropError) + 'static,
) -> Result<SubGuard, InteropError> {
    let closure: Closure<dyn FnMut(String)> = Closure::new(move |json: String| {
        if let Ok(snap) = serde_json::from_str::<DocsSnapshot>(&json) {
            on_docs(&snap.docs);
        }
    });
    let err_closure: Closure<dyn FnMut(String)> = Closure::new(move |json: String| {
        if let Ok(e) = serde_json::from_str::<InteropError>(&json) {
            on_err(&e);
        }
    });
    let cb_value: JsValue = closure.as_ref().clone();
    let err_value: JsValue = err_closure.as_ref().clone();
    let id = call_sync(
        "sub",
        &[
            JsValue::from_str(coll),
            JsValue::from_str(&opts.to_string()),
            cb_value,
            err_value,
        ],
    )?
    .as_string()
    .ok_or_else(|| InteropError::new("shim/sub", "no unsub id returned"))?;
    Ok(SubGuard::new_err(id, closure, err_closure))
}

/// Doc-level listener → `unsubId` guarded by [`SubGuard`].
pub fn subscribe_doc(
    path: &str,
    on_doc: impl Fn(Option<DocEntry>) + 'static,
) -> Result<SubGuard, InteropError> {
    let closure: Closure<dyn FnMut(String)> = Closure::new(move |json: String| {
        if let Ok(snap) = serde_json::from_str::<DocSnapshot>(&json) {
            on_doc(snap.data.map(|data| DocEntry { id: snap.id, data }));
        }
    });
    let cb_value: JsValue = closure.as_ref().clone();
    let id = call_sync("subDoc", &[JsValue::from_str(path), cb_value])?
        .as_string()
        .ok_or_else(|| InteropError::new("shim/subDoc", "no unsub id returned"))?;
    Ok(SubGuard::new(id, closure))
}
