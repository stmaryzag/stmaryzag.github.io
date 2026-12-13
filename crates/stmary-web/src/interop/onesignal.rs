//! OneSignal Web SDK v16 interop (plan §3.3).
//!
//! The SDK initializes itself in `index.html` via the official
//! `OneSignalDeferred` custom-code snippet. These wrappers only **push**
//! closures onto that deferred queue — they never call `init()` again, and
//! they degrade to a no-op when the SDK (or the CDN) is unavailable.
//! Stage C/F refine tag payloads and wire push sending through the Axum server.

use wasm_bindgen::closure::Closure;
use wasm_bindgen::{JsCast, JsValue};

use stmary_core::model::user::User;

fn deferred() -> Option<js_sys::Array> {
    js_sys::Reflect::get(&js_sys::global(), &JsValue::from_str("OneSignalDeferred"))
        .ok()?
        .dyn_into::<js_sys::Array>()
        .ok()
}

fn args_array(args: &[JsValue]) -> js_sys::Array {
    let arr = js_sys::Array::new();
    for a in args {
        arr.push(a);
    }
    arr
}

/// Walk a method chain on an SDK object, invoking the last one with `args`.
fn call_chain(target: &JsValue, chain: &[&str], args: &[JsValue]) -> Result<(), JsValue> {
    let mut obj = target.clone();
    let last = chain.len().checked_sub(1);
    for (i, name) in chain.iter().enumerate() {
        let member = js_sys::Reflect::get(&obj, &JsValue::from_str(name))?;
        if Some(i) == last {
            let func = member.dyn_into::<js_sys::Function>()?;
            func.apply(&obj, &args_array(args))?;
            return Ok(());
        }
        obj = member;
    }
    Ok(())
}

/// `OneSignalDeferred.push(closure)` — the closure stays alive for the queue's
/// lifetime (bounded by app lifetime).
fn push_deferred(closure: Closure<dyn FnMut(JsValue)>) {
    if let Some(arr) = deferred() {
        arr.push(closure.as_ref());
        closure.forget();
    }
    // else: SDK unavailable (blocked CDN / unsupported browser): no-op stub.
}

/// Identify the signed-in user: `login(external_id)` + the live tag set
/// (role, username, fullName, grade?, teamId?, assignedAssistantId? —
/// PII sharing documented in DIFFERENCES.md §onesignal-pii).
pub fn identify(user: &User) {
    let uid = user.id.clone().unwrap_or_default();
    if uid.is_empty() {
        return;
    }
    let tags = js_sys::Object::new();
    let set_tag = |k: &str, v: String| {
        let _ = js_sys::Reflect::set(&tags, &JsValue::from_str(k), &JsValue::from_str(&v));
    };
    set_tag(
        "role",
        user.role
            .map(|r| r.label_ar().to_string())
            .unwrap_or_default(),
    );
    set_tag("username", user.username.clone().unwrap_or_default());
    set_tag("fullName", user.full_name.clone().unwrap_or_default());
    if let Some(grade) = &user.grade {
        set_tag("grade", grade.clone());
    }
    if let Some(team) = &user.team_id {
        set_tag("teamId", team.clone());
    }
    if let Some(assistant) = &user.assigned_assistant_id {
        set_tag("assignedAssistantId", assistant.clone());
    }
    let closure: Closure<dyn FnMut(JsValue)> = Closure::new(move |sdk: JsValue| {
        let _ = call_chain(&sdk, &["login"], &[JsValue::from_str(&uid)]);
        let _ = call_chain(&sdk, &["User", "addTags"], &[tags.clone().into()]);
    });
    push_deferred(closure);
}

/// `logout()` on the OneSignal session.
pub fn logout() {
    let closure: Closure<dyn FnMut(JsValue)> = Closure::new(|sdk: JsValue| {
        let _ = call_chain(&sdk, &["logout"], &[]);
    });
    push_deferred(closure);
}

/// The browser `Notification` constructor (None when unsupported/blocked).
fn notification_ctor() -> Option<JsValue> {
    js_sys::Reflect::get(&js_sys::global(), &JsValue::from_str("Notification")).ok()
}

/// Push notification permission state ("granted"/"denied"/"default").
/// Read via Reflect — the static `Notification.permission` member is not
/// exposed by the web-sys feature set in the dependency budget.
pub fn permission_granted() -> bool {
    notification_ctor()
        .and_then(|ctor| js_sys::Reflect::get(&ctor, &JsValue::from_str("permission")).ok())
        .and_then(|p| p.as_string())
        .is_some_and(|p| p == "granted")
}

/// Prompt for notification permission (`Notification.requestPermission()`).
pub fn prompt_permission() {
    let Some(ctor) = notification_ctor() else {
        return;
    };
    let request = js_sys::Reflect::get(&ctor, &JsValue::from_str("requestPermission"));
    if let Ok(request) = request {
        if let Ok(func) = request.dyn_into::<js_sys::Function>() {
            let _ = func.call0(&ctor);
        }
    }
}
