//! OneSignal v1 transport (plan §10.1): builds the payload from the live
//! `server.ts` contract — `headings`/`contents` as `{ar,en}`, iOS badge
//! `Increase`/1, url/data passthrough, `send_after` passthrough, targeting
//! priority `filters` > `include_external_user_ids` + `channel 'push'` >
//! `included_segments` > `['Subscribed Users']` — then POSTs it with Basic
//! auth (2 retries with backoff; 429/5xx after retries ⇒ 502 Arabic JSON).

use std::time::Duration;

use axum::http::header::{HeaderMap, ORIGIN, REFERER};
use serde::Deserialize;
use serde_json::{json, Value};

use crate::config::Config;
use crate::error::ApiError;

/// Initial attempt + 2 retries (§10.1).
const MAX_ATTEMPTS: u8 = 3;
/// Backoff between attempts (test-friendly: sub-second).
const RETRY_BACKOFF_MS: [u64; 2] = [200, 400];

/// The client→server push body (§10.1 `sendOneSignalPush` contract): the
/// live field set (`title`/`body`/`externalUserIds`/`includedSegments`/
/// `filters`/`url`/`data`/`send_after`) plus the plan §10.1 aliases
/// (`headings`/`contents`/`targeting`), all optional and tolerant.
#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PushBody {
    /// Live client field; plan §10.1 alias `headings`.
    #[serde(default, alias = "headings")]
    pub title: Option<String>,
    /// Live client field; plan §10.1 alias `contents`.
    #[serde(default, alias = "contents")]
    pub body: Option<String>,
    /// Specific recipients — OneSignal login ids.
    #[serde(default)]
    pub external_user_ids: Option<Vec<String>>,
    #[serde(default)]
    pub included_segments: Option<Vec<String>>,
    /// OneSignal filter expressions (passthrough).
    #[serde(default)]
    pub filters: Option<Vec<Value>>,
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub data: Option<Value>,
    /// ISO one-time scheduled delivery — passed through to OneSignal.
    #[serde(default, alias = "send_after")]
    pub send_after: Option<String>,
    /// §10.1 structured targeting alternative.
    #[serde(default)]
    pub targeting: Option<Targeting>,
}

/// Structured targeting (plan §10.1): filters / external ids / segments.
#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Targeting {
    #[serde(default)]
    pub filters: Option<Vec<Value>>,
    #[serde(default)]
    pub external_user_ids: Option<Vec<String>>,
    #[serde(default)]
    pub included_segments: Option<Vec<String>>,
}

impl PushBody {
    /// Targeting priority: top-level wins, `targeting.*` is the fallback.
    fn effective_filters(&self) -> Vec<Value> {
        self.filters
            .clone()
            .or_else(|| self.targeting.as_ref().and_then(|t| t.filters.clone()))
            .unwrap_or_default()
    }
    fn effective_external_ids(&self) -> Vec<String> {
        self.external_user_ids
            .clone()
            .or_else(|| {
                self.targeting
                    .as_ref()
                    .and_then(|t| t.external_user_ids.clone())
            })
            .unwrap_or_default()
    }
    fn effective_segments(&self) -> Vec<String> {
        self.included_segments
            .clone()
            .or_else(|| {
                self.targeting
                    .as_ref()
                    .and_then(|t| t.included_segments.clone())
            })
            .unwrap_or_default()
    }
}

/// Builds the outgoing OneSignal payload (live `server.ts` shape).
pub fn build_payload(
    cfg: &Config,
    body: &PushBody,
    headers: &HeaderMap,
) -> Result<Value, ApiError> {
    let text = body.body.clone().unwrap_or_default();
    if text.trim().is_empty() {
        return Err(ApiError::missing_content());
    }
    let mut payload = json!({
        "app_id": cfg.onesignal_app_id,
        "contents": { "ar": text, "en": text },
        "ios_badgeType": "Increase",
        "ios_badgeCount": 1,
    });
    let map = payload
        .as_object_mut()
        .expect("payload root is a JSON object");
    let title = body.title.clone().unwrap_or_default();
    if !title.trim().is_empty() {
        map.insert("headings".into(), json!({ "ar": title, "en": title }));
    }
    // Always try a click url so tapping opens the PWA (live parity:
    // explicit url → Origin header → Referer header).
    let header_str = |name: &axum::http::HeaderName| {
        headers
            .get(name)
            .and_then(|value| value.to_str().ok())
            .map(str::to_string)
    };
    let click_url = body
        .url
        .clone()
        .filter(|url| !url.trim().is_empty())
        .or_else(|| header_str(&ORIGIN))
        .or_else(|| header_str(&REFERER));
    if let Some(url) = click_url {
        map.insert("url".into(), json!(url));
    }
    if let Some(data) = &body.data {
        map.insert("data".into(), data.clone());
    }
    if let Some(send_after) = body.send_after.as_ref().filter(|value| !value.is_empty()) {
        map.insert("send_after".into(), json!(send_after));
    }
    // Targeting priority (§10.1): filters > external ids + push channel >
    // segments > ['Subscribed Users'].
    let filters = body.effective_filters();
    let external_ids = body.effective_external_ids();
    let segments = body.effective_segments();
    if !filters.is_empty() {
        map.insert("filters".into(), Value::Array(filters));
    } else if !external_ids.is_empty() {
        map.insert("include_external_user_ids".into(), json!(external_ids));
        map.insert("channel_for_external_user_ids".into(), json!("push"));
    } else if !segments.is_empty() {
        map.insert("included_segments".into(), json!(segments));
    } else {
        map.insert("included_segments".into(), json!(["Subscribed Users"]));
    }
    Ok(payload)
}

/// POSTs the payload to OneSignal REST v1 with Basic auth; retries 429/5xx
/// (and transport errors) twice with backoff, then gives up as 502.
pub async fn send_notification(
    http: &reqwest::Client,
    cfg: &Config,
    payload: &Value,
) -> Result<Value, ApiError> {
    let url = cfg.onesignal_url.clone();
    let key = cfg.onesignal_rest_api_key.clone();
    let mut last_status: Option<u16> = None;
    for attempt in 0..MAX_ATTEMPTS {
        if attempt > 0 {
            tokio::time::sleep(Duration::from_millis(
                RETRY_BACKOFF_MS[(attempt - 1) as usize],
            ))
            .await;
        }
        let sent = http
            .post(&url)
            .basic_auth(&key, Some(""))
            .json(payload)
            .send()
            .await;
        let response = match sent {
            Ok(response) => response,
            Err(error) => {
                tracing::warn!(attempt, error = %error, "OneSignal transport failure");
                last_status = None;
                continue;
            }
        };
        let status = response.status().as_u16();
        if (200..300).contains(&status) {
            // 2xx: pass the OneSignal receipt through verbatim.
            return Ok(response.json().await.unwrap_or(Value::Null));
        }
        tracing::warn!(attempt, status, "OneSignal non-2xx response");
        last_status = Some(status);
        let retryable = status == 429 || (500..600).contains(&status);
        if !retryable {
            break;
        }
    }
    tracing::warn!(
        upstream_status = last_status.unwrap_or(0),
        "OneSignal push failed after retries"
    );
    Err(ApiError::upstream())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config() -> Config {
        Config {
            port: 0,
            onesignal_rest_api_key: "rest-key".into(),
            onesignal_app_id: "app-id".into(),
            firebase_api_key: String::new(),
            static_dir: None,
            firebase_lookup_url: String::new(),
            onesignal_url: String::new(),
        }
    }

    fn headers(origin: Option<&str>) -> HeaderMap {
        let mut headers = HeaderMap::new();
        if let Some(origin) = origin {
            headers.insert(ORIGIN, origin.parse().unwrap());
        }
        headers
    }

    #[test]
    fn payload_targeting_priority_and_badge() {
        let cfg = config();
        // ids beat segments.
        let body = PushBody {
            title: Some("عنوان".into()),
            body: Some("نص".into()),
            external_user_ids: Some(vec!["u1".into(), "u2".into()]),
            included_segments: Some(vec!["Subscribed Users".into()]),
            ..PushBody::default()
        };
        let payload = build_payload(&cfg, &body, &headers(None)).unwrap();
        assert_eq!(payload["app_id"], "app-id");
        assert_eq!(payload["headings"]["ar"], "عنوان");
        assert_eq!(payload["headings"]["en"], "عنوان");
        assert_eq!(payload["contents"]["ar"], "نص");
        assert_eq!(payload["ios_badgeType"], "Increase");
        assert_eq!(payload["ios_badgeCount"], 1);
        assert_eq!(payload["include_external_user_ids"], json!(["u1", "u2"]));
        assert_eq!(payload["channel_for_external_user_ids"], "push");
        assert!(payload.get("included_segments").is_none());

        // default when nothing targeted.
        let empty = PushBody {
            body: Some("نص".into()),
            ..PushBody::default()
        };
        let payload = build_payload(&cfg, &empty, &headers(None)).unwrap();
        assert_eq!(payload["included_segments"], json!(["Subscribed Users"]));

        // segments beat nothing; filters beat segments; send_after passes.
        let segments = PushBody {
            body: Some("نص".into()),
            included_segments: Some(vec!["خورس ١١".into()]),
            send_after: Some("2026-02-01T18:00:00Z".into()),
            ..PushBody::default()
        };
        let payload = build_payload(&cfg, &segments, &headers(None)).unwrap();
        assert_eq!(payload["included_segments"], json!(["خورس ١١"]));
        assert_eq!(payload["send_after"], "2026-02-01T18:00:00Z");

        let filters = PushBody {
            body: Some("نص".into()),
            filters: Some(vec![
                json!({ "field": "tag", "key": "role", "relation": "=", "value": "deacon" }),
            ]),
            included_segments: Some(vec!["Subscribed Users".into()]),
            ..PushBody::default()
        };
        let payload = build_payload(&cfg, &filters, &headers(None)).unwrap();
        assert_eq!(payload["filters"][0]["key"], "role");
        assert!(payload.get("included_segments").is_none());
    }

    #[test]
    fn payload_url_falls_back_to_origin_then_referer() {
        let cfg = config();
        let body = PushBody {
            body: Some("نص".into()),
            url: Some("https://app.example/x".into()),
            ..PushBody::default()
        };
        let payload = build_payload(&cfg, &body, &headers(Some("https://ignored"))).unwrap();
        assert_eq!(payload["url"], "https://app.example/x");

        let no_url = PushBody {
            body: Some("نص".into()),
            ..PushBody::default()
        };
        let payload = build_payload(&cfg, &no_url, &headers(Some("https://site.example"))).unwrap();
        assert_eq!(payload["url"], "https://site.example");

        let mut referer_headers = HeaderMap::new();
        referer_headers.insert(REFERER, "https://refer.example/page".parse().unwrap());
        let payload = build_payload(&cfg, &no_url, &referer_headers).unwrap();
        assert_eq!(payload["url"], "https://refer.example/page");

        let payload = build_payload(&cfg, &no_url, &headers(None)).unwrap();
        assert!(payload.get("url").is_none());
    }

    #[test]
    fn missing_body_text_is_rejected() {
        let cfg = config();
        let body = PushBody {
            title: Some("عنوان".into()),
            body: None,
            ..PushBody::default()
        };
        assert!(build_payload(&cfg, &body, &headers(None)).is_err());
        let blank = PushBody {
            body: Some("   ".into()),
            ..PushBody::default()
        };
        assert!(build_payload(&cfg, &blank, &headers(None)).is_err());
    }

    #[test]
    fn body_accepts_live_and_plan_aliases() {
        let live: PushBody = serde_json::from_str(
            r#"{"title":"t","body":"b","externalUserIds":["u1"],"url":"u","data":{"k":1},"send_after":"s"}"#,
        )
        .unwrap();
        assert_eq!(live.title.as_deref(), Some("t"));
        assert_eq!(
            live.external_user_ids.as_deref(),
            Some(&["u1".to_string()][..])
        );
        assert_eq!(live.send_after.as_deref(), Some("s"));

        let plan: PushBody = serde_json::from_str(
            r#"{"headings":"h","contents":"c","targeting":{"externalUserIds":["u9"],"filters":[{"field":"tag"}]}}"#,
        )
        .unwrap();
        assert_eq!(plan.title.as_deref(), Some("h"));
        assert_eq!(plan.body.as_deref(), Some("c"));
        assert_eq!(
            plan.targeting.as_ref().unwrap().external_user_ids,
            Some(vec!["u9".to_string()])
        );
        assert_eq!(plan.effective_external_ids(), vec!["u9".to_string()]);
        assert_eq!(plan.effective_filters().len(), 1);
    }
}
