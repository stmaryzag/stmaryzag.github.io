//! Typed interop with the JS shim (`window.__FB`) — plan §3.2.
//!
//! Contract (binding, plan §3.1):
//! - every value crosses the wasm boundary as a **JSON string**;
//! - every error is `{code, message}` and maps to an Arabic message via
//!   `stmary_core::strings::auth_error_ar`;
//! - listeners return `unsubId`s; [`SubGuard`] removes the listener on `Drop`
//!   (leak-proof, plan §3.2). App-lifetime subscriptions call [`SubGuard::leak`].
//! - async calls go through [`wasm_bindgen_futures::JsFuture`] +
//!   [`leptos::task::spawn_local`].

use wasm_bindgen::closure::Closure;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;

use stmary_core::strings::auth_error_ar;

pub mod onesignal;
pub mod sub;

pub use sub::{subscribe, subscribe_doc, subscribe_err, SubGuard};

/// Interop error — mirror of the JS `{code, message}` error shape.
#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize)]
pub struct InteropError {
    pub code: String,
    pub message: String,
}

impl InteropError {
    pub fn new(code: &str, message: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            message: message.into(),
        }
    }

    /// Arabic message keyed on the error code (Login.tsx verbatim map + fallback).
    pub fn arabic(&self) -> String {
        auth_error_ar(&self.code)
            .map(str::to_string)
            .unwrap_or_else(|| format!("حدث خطأ غير متوقع، حاول مرة أخرى ({})", self.code))
    }
}

impl std::fmt::Display for InteropError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}

fn js_err(e: &JsValue) -> InteropError {
    let code = js_sys::Reflect::get(e, &JsValue::from_str("code"))
        .ok()
        .and_then(|c| c.as_string())
        .unwrap_or_else(|| "shim/unknown".into());
    let message = js_sys::Reflect::get(e, &JsValue::from_str("message"))
        .ok()
        .and_then(|m| m.as_string())
        .unwrap_or_else(|| "unknown shim error".into());
    InteropError { code, message }
}

fn fb_global() -> Result<JsValue, InteropError> {
    let v = js_sys::Reflect::get(&js_sys::global(), &JsValue::from_str("__FB"))
        .map_err(|_| InteropError::new("shim/unavailable", "__FB is not installed"))?;
    if v.is_undefined() || v.is_null() {
        Err(InteropError::new(
            "shim/unavailable",
            "__FB is not installed",
        ))
    } else {
        Ok(v)
    }
}

/// Synchronous shim call (sub/subDoc/unsub/onAuthChange return plain values).
pub(super) fn call_sync(method: &str, args: &[JsValue]) -> Result<JsValue, InteropError> {
    let fb = fb_global()?;
    let f = js_sys::Reflect::get(&fb, &JsValue::from_str(method))
        .map_err(|_| InteropError::new("shim/method", method))?;
    let func = f
        .dyn_into::<js_sys::Function>()
        .map_err(|_| InteropError::new("shim/method", format!("{method} is not a function")))?;
    let arr = js_sys::Array::new();
    for a in args {
        arr.push(a);
    }
    func.apply(&fb, &arr).map_err(|e| js_err(&e))
}

/// Promise-based shim call — resolves with the (string) return value.
async fn call(method: &str, args: &[JsValue]) -> Result<String, InteropError> {
    let ret = call_sync(method, args)?;
    let promise = ret
        .dyn_into::<js_sys::Promise>()
        .map_err(|_| InteropError::new("shim/not-promise", method))?;
    let out = JsFuture::from(promise).await.map_err(|e| js_err(&e))?;
    Ok(out.as_string().unwrap_or_else(|| "null".into()))
}

/// Current time as an ISO-Z string (the only clock the web crate touches).
pub fn now_iso() -> String {
    String::from(js_sys::Date::new_0().to_iso_string())
}

// ---------------------------------------------------------------------------
// Marshaling
// ---------------------------------------------------------------------------

pub fn marshal<T: serde::Serialize>(v: &T) -> Result<String, InteropError> {
    serde_json::to_string(v).map_err(|e| InteropError::new("marshal", e.to_string()))
}

pub fn unmarshal<T: serde::de::DeserializeOwned>(s: &str) -> Result<T, InteropError> {
    serde_json::from_str(s).map_err(|e| InteropError::new("unmarshal", e.to_string()))
}

// ---------------------------------------------------------------------------
// Shapes
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, serde::Deserialize, Default)]
pub struct DocsSnapshot {
    pub docs: Vec<DocEntry>,
}

#[derive(Debug, Clone, serde::Deserialize)]
pub struct DocEntry {
    pub id: String,
    pub data: serde_json::Value,
}

#[derive(Debug, Clone, serde::Deserialize)]
pub struct DocSnapshot {
    pub id: String,
    pub data: Option<serde_json::Value>,
}

#[derive(Debug, Clone, serde::Deserialize, serde::Serialize, PartialEq)]
pub struct AuthIdentity {
    pub uid: String,
    pub email: Option<String>,
}

// ---------------------------------------------------------------------------
// Auth API
// ---------------------------------------------------------------------------

pub async fn shim_ready() -> Result<bool, InteropError> {
    let out = call("init", &[]).await?;
    Ok(out == "true")
}

pub async fn sign_in(user: &str, pass: &str) -> Result<AuthIdentity, InteropError> {
    let out = call(
        "signIn",
        &[JsValue::from_str(user), JsValue::from_str(pass)],
    )
    .await?;
    unmarshal(&out)
}

pub async fn sign_out() -> Result<(), InteropError> {
    call("signOut", &[]).await?;
    Ok(())
}

pub async fn sign_up_secondary(email: &str, pass: &str) -> Result<AuthIdentity, InteropError> {
    let out = call(
        "signUpSecondary",
        &[JsValue::from_str(email), JsValue::from_str(pass)],
    )
    .await?;
    unmarshal(&out)
}

pub async fn get_id_token() -> Result<Option<String>, InteropError> {
    let out = call("getIdToken", &[]).await?;
    if out == "null" || out.is_empty() {
        Ok(None)
    } else {
        Ok(Some(out))
    }
}

/// Registers an app-lifetime auth-state callback (the closure is leaked, as
/// per the verified preflight listener pattern).
pub fn on_auth_change(cb: impl Fn(Option<AuthIdentity>) + 'static) {
    let closure: Closure<dyn FnMut(String)> = Closure::new(move |json: String| {
        let ident: Option<AuthIdentity> = serde_json::from_str(&json).ok().flatten();
        cb(ident);
    });
    let cb_value: JsValue = closure.as_ref().clone();
    let _ = call_sync("onAuthChange", &[cb_value]);
    closure.forget();
}

// ---------------------------------------------------------------------------
// Firestore API
// ---------------------------------------------------------------------------

pub async fn get(coll: &str, opts: serde_json::Value) -> Result<Vec<DocEntry>, InteropError> {
    let out = call(
        "get",
        &[
            JsValue::from_str(coll),
            JsValue::from_str(&opts.to_string()),
        ],
    )
    .await?;
    let snap: DocsSnapshot = unmarshal(&out)?;
    Ok(snap.docs)
}

pub async fn get_doc(path: &str) -> Result<Option<DocEntry>, InteropError> {
    let out = call("getDoc", &[JsValue::from_str(path)]).await?;
    let snap: DocSnapshot = unmarshal(&out)?;
    Ok(snap.data.map(|data| DocEntry { id: snap.id, data }))
}

pub async fn set_doc(path: &str, data: serde_json::Value, merge: bool) -> Result<(), InteropError> {
    call(
        "setDoc",
        &[
            JsValue::from_str(path),
            JsValue::from_str(&data.to_string()),
            JsValue::from_bool(merge),
        ],
    )
    .await?;
    Ok(())
}

pub async fn add_doc(path: &str, data: serde_json::Value) -> Result<String, InteropError> {
    let out = call(
        "addDoc",
        &[
            JsValue::from_str(path),
            JsValue::from_str(&data.to_string()),
        ],
    )
    .await?;
    #[derive(serde::Deserialize)]
    struct Added {
        id: String,
    }
    Ok(unmarshal::<Added>(&out)?.id)
}

pub async fn del_doc(path: &str) -> Result<(), InteropError> {
    call("delDoc", &[JsValue::from_str(path)]).await?;
    Ok(())
}

pub async fn batch(ops: serde_json::Value) -> Result<(), InteropError> {
    call("batch", &[JsValue::from_str(&ops.to_string())]).await?;
    Ok(())
}

/// `updateFields(path, fields)` — the `__DELETE__` sentinel maps to
/// `deleteField()` inside the shim (plan §3.1 transfer clears).
pub async fn update_fields(path: &str, fields: serde_json::Value) -> Result<(), InteropError> {
    call(
        "updateFields",
        &[
            JsValue::from_str(path),
            JsValue::from_str(&fields.to_string()),
        ],
    )
    .await?;
    Ok(())
}
