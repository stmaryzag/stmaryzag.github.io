//! Push-send interop — the typed client of the stmary-server route
//! `POST /api/onesignal/push` (plan §3.3 / §10.1 contract; the live
//! `sendOneSignalPush` semantics). Push SEND always goes through OUR server;
//! failures degrade to a typed Arabic error the caller turns into a toast
//! (§2 #6 — GH-Pages hosting cannot serve `/api`, so the inbox-only fallback
//! stays usable).

use wasm_bindgen::JsCast;
use wasm_bindgen_futures::JsFuture;

use crate::interop;

/// The client→server push body (live field set + §10.1 `send_after`).
#[derive(Debug, Clone, Default)]
pub struct PushParams {
    pub title: String,
    pub body: String,
    /// `externalUserIds` — specific recipients (empty ⇒ not sent).
    pub external_user_ids: Vec<String>,
    /// `includedSegments` — e.g. `["Subscribed Users"]`.
    pub included_segments: Vec<String>,
    pub url: Option<String>,
    /// Custom push payload (e.g. `{type:'chorus_broadcast',groupId,audience}`).
    pub data: Option<serde_json::Value>,
    /// ISO `send_after` — one-time scheduled delivery (server passes to OneSignal).
    pub send_after: Option<String>,
}

impl PushParams {
    /// Targeted push (specific user ids — the default shape of the app).
    pub fn to_users(title: &str, body: &str, ids: &[String]) -> Self {
        Self {
            title: title.into(),
            body: body.into(),
            external_user_ids: ids.to_vec(),
            ..Self::default()
        }
    }

    /// Broadcast push to the subscribed segment.
    pub fn to_segment(title: &str, body: &str) -> Self {
        Self {
            title: title.into(),
            body: body.into(),
            included_segments: vec!["Subscribed Users".into()],
            ..Self::default()
        }
    }

    fn to_json(&self) -> serde_json::Value {
        let mut v = serde_json::json!({ "title": self.title, "body": self.body });
        if let Some(map) = v.as_object_mut() {
            if !self.external_user_ids.is_empty() {
                map.insert(
                    "externalUserIds".into(),
                    serde_json::to_value(&self.external_user_ids).unwrap_or_default(),
                );
            }
            if !self.included_segments.is_empty() {
                map.insert(
                    "includedSegments".into(),
                    serde_json::to_value(&self.included_segments).unwrap_or_default(),
                );
            }
            if let Some(url) = &self.url {
                map.insert("url".into(), serde_json::json!(url));
            }
            if let Some(data) = &self.data {
                map.insert("data".into(), data.clone());
            }
            if let Some(send_after) = &self.send_after {
                map.insert("send_after".into(), serde_json::json!(send_after));
            }
        }
        v
    }
}

/// Why a push send failed (all degrade to one Arabic toast — §2 #6).
#[derive(Debug, Clone)]
pub enum PushError {
    /// No signed-in Firebase session → no id token for the Bearer auth.
    NoToken,
    /// Browser/network/server failure (fetch threw or non-2xx status).
    Transport(String),
}

impl PushError {
    /// The unified Arabic degradation message (§3.3).
    pub fn arabic(&self) -> String {
        match self {
            PushError::NoToken => "تعذر إرسال الإشعار — لا توجد جلسة موثّقة للإرسال.".into(),
            PushError::Transport(_) => {
                "فشل إرسال الإشعار عبر الخادم — تحقق من الاتصال أو حالة الخدمة.".into()
            }
        }
    }
}

impl std::fmt::Display for PushError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PushError::NoToken => write!(f, "no-id-token"),
            PushError::Transport(d) => write!(f, "transport: {d}"),
        }
    }
}

/// OneSignal receipt extracted from the server JSON (`{result:{recipients…}}`
/// or the OneSignal body itself — the live `data.result || data` chain).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PushReceipt {
    pub recipients: i64,
    /// The OneSignal errors array (e.g. "All included players are not subscribed").
    pub errors: Vec<String>,
}

/// Sends a push through the server route. `Ok(None)` = no ids and no segment
/// (caller chose not to push at all).
pub async fn send_push(params: &PushParams) -> Result<Option<PushReceipt>, PushError> {
    let has_targets = !params.external_user_ids.is_empty() || !params.included_segments.is_empty();
    if !has_targets {
        return Ok(None);
    }
    let token = interop::get_id_token()
        .await
        .map_err(|e| PushError::Transport(e.to_string()))?
        .filter(|t| !t.is_empty())
        .ok_or(PushError::NoToken)?;

    let Some(window) = web_sys::window() else {
        return Err(PushError::Transport("no-window".into()));
    };
    let init = web_sys::RequestInit::new();
    init.set_method("POST");
    let headers = web_sys::Headers::new().map_err(|e| PushError::Transport(js_err(&e)))?;
    headers
        .set("Content-Type", "application/json")
        .and_then(|_| headers.set("Authorization", &format!("Bearer {token}")))
        .map_err(|e| PushError::Transport(js_err(&e)))?;
    init.set_headers(&headers);
    init.set_body(&wasm_bindgen::JsValue::from_str(
        &params.to_json().to_string(),
    ));
    let request = web_sys::Request::new_with_str_and_init("/api/onesignal/push", &init)
        .map_err(|e| PushError::Transport(js_err(&e)))?;

    let resp: web_sys::Response = JsFuture::from(window.fetch_with_request(&request))
        .await
        .map_err(|e| PushError::Transport(js_err(&e)))?
        .dyn_into()
        .map_err(|_| PushError::Transport("bad-response".into()))?;
    if !resp.ok() {
        return Err(PushError::Transport(format!("status {}", resp.status())));
    }
    let text = JsFuture::from(resp.text().map_err(|e| PushError::Transport(js_err(&e)))?)
        .await
        .map_err(|e| PushError::Transport(js_err(&e)))?
        .as_string()
        .unwrap_or_default();
    Ok(Some(parse_receipt(&text)))
}

/// `data.result || data` recipient/errors extraction (live chain parity).
fn parse_receipt(text: &str) -> PushReceipt {
    let json: serde_json::Value = serde_json::from_str(text).unwrap_or(serde_json::Value::Null);
    let body = json.get("result").unwrap_or(&json);
    PushReceipt {
        recipients: body
            .get("recipients")
            .and_then(|v| v.as_i64())
            .unwrap_or_default(),
        errors: body
            .get("errors")
            .and_then(|v| v.as_array())
            .map(|a| {
                a.iter()
                    .filter_map(|e| e.as_str().map(str::to_string))
                    .collect()
            })
            .unwrap_or_default(),
    }
}

fn js_err(e: &wasm_bindgen::JsValue) -> String {
    e.as_string().unwrap_or_else(|| "js-error".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn params_json_carries_live_field_names() {
        let p = PushParams {
            title: "عنوان".into(),
            body: "نص".into(),
            external_user_ids: vec!["u1".into(), "u2".into()],
            url: Some("https://x".into()),
            data: Some(serde_json::json!({ "type": "chorus_broadcast" })),
            send_after: Some("2026-01-09T18:00:00Z".into()),
            ..PushParams::default()
        };
        let v = p.to_json();
        assert_eq!(v["title"], "عنوان");
        assert_eq!(v["body"], "نص");
        assert_eq!(v["externalUserIds"][0], "u1");
        assert_eq!(v["includedSegments"], serde_json::Value::Null);
        assert_eq!(v["send_after"], "2026-01-09T18:00:00Z");
        assert_eq!(v["data"]["type"], "chorus_broadcast");
    }

    #[test]
    fn receipt_parsing_result_or_body() {
        // Server shape {success, result:{recipients, errors}}.
        let r = parse_receipt(r#"{"success":true,"result":{"recipients":3,"errors":["x"]}}"#);
        assert_eq!(r.recipients, 3);
        assert_eq!(r.errors, vec!["x".to_string()]);
        // Bare OneSignal body.
        let r2 = parse_receipt(
            r#"{"recipients":0,"errors":["All included players are not subscribed"]}"#,
        );
        assert_eq!(r2.recipients, 0);
        assert_eq!(r2.errors.len(), 1);
        // Junk degrades to an empty receipt (never a panic).
        assert_eq!(parse_receipt("nope"), PushReceipt::default());
    }

    #[test]
    fn error_arabic_is_unified() {
        assert!(PushError::NoToken.arabic().contains("جلسة"));
        assert!(PushError::Transport("x".into()).arabic().contains("الخادم"));
    }
}
