//! Integration tests for the §10.1 push contract (httpmock upstreams):
//! valid push (full outgoing payload + Basic auth), invalid token, missing
//! REST key, upstream failure with 2 retries, send_after passthrough,
//! targeting priorities/default segment, rate limit + X-Forwarded-For, and
//! the static SPA layer (no-cache index/sw.js, /api excluded).

use std::net::SocketAddr;
use std::path::PathBuf;

use httpmock::prelude::*;
use serde_json::{json, Value};
use stmary_server::build_router;
use stmary_server::config::Config;
use stmary_server::state::AppState;

/// A test config pointing both upstreams at the given mock endpoints.
fn test_config(lookup_url: String, notif_url: String, rest_key: &str) -> Config {
    Config {
        port: 0,
        onesignal_rest_api_key: rest_key.to_string(),
        onesignal_app_id: "app-id-test".to_string(),
        firebase_api_key: "fb-key-test".to_string(),
        static_dir: None,
        firebase_lookup_url: lookup_url,
        onesignal_url: notif_url,
    }
}

/// Spawns the app on an ephemeral port; returns the base URL.
async fn spawn_server(state: AppState) -> String {
    let app = build_router(state).into_make_service_with_connect_info::<SocketAddr>();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });
    format!("http://{addr}")
}

/// A signed-in identitytoolkit mock (token verifies, user uid-1).
fn ok_identity(server: &MockServer) -> httpmock::Mock<'_> {
    server.mock(|when, then| {
        when.method(POST)
            .path("/v1/accounts:lookup")
            .query_param("key", "fb-key-test")
            .json_body_includes(r#"{"idToken":"tok-good"}"#);
        then.status(200).json_body(json!({
            "users": [{ "localId": "uid-1", "email": "mina@example.com" }]
        }));
    })
}

/// The OneSignal v1 notification mock with the full §10.1 contract asserts.
fn contract_onesignal(server: &MockServer) -> httpmock::Mock<'_> {
    server.mock(|when, then| {
        when.method(POST)
            .path("/api/v1/notifications")
            .header_prefix("Authorization", "Basic ")
            .json_body_includes(r#"{"app_id":"app-id-test"}"#)
            .json_body_includes(r#"{"contents":{"ar":"نص الإشعار","en":"نص الإشعار"}}"#)
            .json_body_includes(r#"{"headings":{"ar":"عنوان","en":"عنوان"}}"#)
            .json_body_includes(r#"{"ios_badgeType":"Increase","ios_badgeCount":1}"#)
            .json_body_includes(r#"{"include_external_user_ids":["u1","u2"]}"#)
            .json_body_includes(r#"{"channel_for_external_user_ids":"push"}"#)
            .json_body_includes(r#"{"url":"https://app.example/open"}"#)
            .json_body_includes(r#"{"data":{"type":"chorus_broadcast"}}"#)
            .json_body_includes(r#"{"send_after":"2026-02-01T18:00:00Z"}"#);
        then.status(200).json_body(json!({
            "id": "notif-1", "recipients": 5
        }));
    })
}

async fn post_push(base: &str, bearer: Option<&str>, body: Value) -> reqwest::Response {
    let mut request = reqwest::Client::new()
        .post(format!("{base}/api/onesignal/push"))
        .header("content-type", "application/json");
    if let Some(bearer) = bearer {
        request = request.header("authorization", format!("Bearer {bearer}"));
    }
    request.json(&body).send().await.unwrap()
}

#[tokio::test]
async fn healthz_returns_ok() {
    let server = MockServer::start();
    let base = spawn_server(AppState::new(test_config(
        server.url("/v1/accounts:lookup"),
        server.url("/api/v1/notifications"),
        "rest-key",
    )))
    .await;
    let response = reqwest::Client::new()
        .get(format!("{base}/healthz"))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 200);
    let body: Value = response.json().await.unwrap();
    assert_eq!(body["status"], "ok");
}

#[tokio::test]
async fn valid_push_dispatches_contract_payload() {
    let server = MockServer::start();
    let identity = ok_identity(&server);
    let onesignal = contract_onesignal(&server);
    let base = spawn_server(AppState::new(test_config(
        server.url("/v1/accounts:lookup"),
        server.url("/api/v1/notifications"),
        "rest-key",
    )))
    .await;

    let response = post_push(
        &base,
        Some("tok-good"),
        json!({
            "title": "عنوان",
            "body": "نص الإشعار",
            "externalUserIds": ["u1", "u2"],
            "url": "https://app.example/open",
            "data": { "type": "chorus_broadcast" },
            "send_after": "2026-02-01T18:00:00Z",
        }),
    )
    .await;
    assert_eq!(response.status(), 200);
    let body: Value = response.json().await.unwrap();
    assert_eq!(body["success"], true);
    assert_eq!(body["result"]["recipients"], 5);
    assert_eq!(identity.calls(), 1);
    assert_eq!(onesignal.calls(), 1);
}

#[tokio::test]
async fn invalid_token_rejected_before_onesignal() {
    let server = MockServer::start();
    server.mock(|when, then| {
        when.method(POST).path("/v1/accounts:lookup");
        then.status(400).json_body(json!({
            "error": { "message": "INVALID_ID_TOKEN" }
        }));
    });
    let onesignal = server.mock(|when, then| {
        when.method(POST).path("/api/v1/notifications");
        then.status(200);
    });
    let base = spawn_server(AppState::new(test_config(
        server.url("/v1/accounts:lookup"),
        server.url("/api/v1/notifications"),
        "rest-key",
    )))
    .await;

    let response = post_push(
        &base,
        Some("tok-bad"),
        json!({ "title": "عنوان", "body": "نص" }),
    )
    .await;
    assert_eq!(response.status(), 401);
    let body: Value = response.json().await.unwrap();
    assert_eq!(body["success"], false);
    assert!(body["error"].as_str().unwrap().contains("غير مصرح"));
    assert_eq!(onesignal.calls(), 0);

    // Missing header entirely is also a 401 (Arabic, no token).
    let response = post_push(&base, None, json!({ "title": "t", "body": "b" })).await;
    assert_eq!(response.status(), 401);
    let body: Value = response.json().await.unwrap();
    assert!(body["error"].as_str().unwrap().contains("توكن"));
}

#[tokio::test]
async fn missing_rest_key_returns_503_arabic() {
    let server = MockServer::start();
    let identity = ok_identity(&server);
    let onesignal = server.mock(|when, then| {
        when.method(POST).path("/api/v1/notifications");
        then.status(200);
    });
    let base = spawn_server(AppState::new(test_config(
        server.url("/v1/accounts:lookup"),
        server.url("/api/v1/notifications"),
        "",
    )))
    .await;

    let response = post_push(
        &base,
        Some("tok-good"),
        json!({ "title": "عنوان", "body": "نص" }),
    )
    .await;
    assert_eq!(response.status(), 503);
    let body: Value = response.json().await.unwrap();
    assert_eq!(body["success"], false);
    assert!(body["error"]
        .as_str()
        .unwrap()
        .contains("ONESIGNAL_REST_API_KEY"));
    assert_eq!(identity.calls(), 1);
    assert_eq!(onesignal.calls(), 0);
}

#[tokio::test]
async fn upstream_failure_retries_twice_then_502_arabic() {
    let server = MockServer::start();
    ok_identity(&server);
    let onesignal = server.mock(|when, then| {
        when.method(POST).path("/api/v1/notifications");
        then.status(500);
    });
    let base = spawn_server(AppState::new(test_config(
        server.url("/v1/accounts:lookup"),
        server.url("/api/v1/notifications"),
        "rest-key",
    )))
    .await;

    let response = post_push(
        &base,
        Some("tok-good"),
        json!({ "title": "عنوان", "body": "نص" }),
    )
    .await;
    assert_eq!(response.status(), 502);
    let body: Value = response.json().await.unwrap();
    assert_eq!(body["success"], false);
    assert!(body["error"].as_str().unwrap().contains("OneSignal"));
    // Initial attempt + 2 retries (§10.1).
    assert_eq!(onesignal.calls(), 3);
}

#[tokio::test]
async fn send_after_passthrough_with_segments() {
    let server = MockServer::start();
    ok_identity(&server);
    let onesignal = server.mock(|when, then| {
        when.method(POST)
            .path("/api/v1/notifications")
            .json_body_includes(r#"{"send_after":"2026-03-09T09:30:00Z"}"#)
            .json_body_includes(r#"{"included_segments":["Chorus 11"]}"#);
        then.status(200).json_body(json!({ "recipients": 12 }));
    });
    let base = spawn_server(AppState::new(test_config(
        server.url("/v1/accounts:lookup"),
        server.url("/api/v1/notifications"),
        "rest-key",
    )))
    .await;

    let response = post_push(
        &base,
        Some("tok-good"),
        json!({
            "title": "تذكير",
            "body": "التسبحة مساء اليوم",
            "includedSegments": ["Chorus 11"],
            "send_after": "2026-03-09T09:30:00Z",
        }),
    )
    .await;
    assert_eq!(response.status(), 200);
    assert_eq!(onesignal.calls(), 1);
    let body: Value = response.json().await.unwrap();
    assert_eq!(body["result"]["recipients"], 12);
}

#[tokio::test]
async fn default_segment_when_no_targeting_and_filters_priority() {
    let server = MockServer::start();
    ok_identity(&server);
    let default_segment = server.mock(|when, then| {
        when.method(POST)
            .path("/api/v1/notifications")
            .json_body_includes(r#"{"included_segments":["Subscribed Users"]}"#);
        then.status(200).json_body(json!({ "recipients": 99 }));
    });
    let filtered = server.mock(|when, then| {
        when.method(POST)
            .path("/api/v1/notifications")
            .json_body_includes(
                r#"{"filters":[{"field":"tag","key":"role","relation":"=","value":"deacon"}]}"#,
            );
        then.status(200).json_body(json!({ "recipients": 7 }));
    });
    let base = spawn_server(AppState::new(test_config(
        server.url("/v1/accounts:lookup"),
        server.url("/api/v1/notifications"),
        "rest-key",
    )))
    .await;

    // No targeting at all ⇒ ['Subscribed Users'].
    let response = post_push(
        &base,
        Some("tok-good"),
        json!({ "title": "t", "body": "b" }),
    )
    .await;
    assert_eq!(response.status(), 200);
    assert_eq!(default_segment.calls(), 1);
    assert_eq!(filtered.calls(), 0);

    // filters beat segments (§10.1 priority).
    let response = post_push(
        &base,
        Some("tok-good"),
        json!({
            "title": "t",
            "body": "b",
            "includedSegments": ["Subscribed Users"],
            "filters": [
                { "field": "tag", "key": "role", "relation": "=", "value": "deacon" }
            ],
        }),
    )
    .await;
    assert_eq!(response.status(), 200);
    assert_eq!(filtered.calls(), 1);
}

#[tokio::test]
async fn rate_limit_blocks_after_twenty_and_xff_separates_buckets() {
    let server = MockServer::start();
    let base = spawn_server(AppState::new(test_config(
        server.url("/v1/accounts:lookup"),
        server.url("/api/v1/notifications"),
        "rest-key",
    )))
    .await;
    let client = reqwest::Client::new();

    // Twenty requests from the socket IP (127.0.0.1): unauthorized but
    // never rate-limited (the limiter runs before auth).
    for i in 1..=20 {
        let response = client
            .post(format!("{base}/api/onesignal/push"))
            .json(&json!({ "title": "t", "body": "b" }))
            .send()
            .await
            .unwrap();
        assert_eq!(
            response.status(),
            401,
            "request {i} should pass the limiter"
        );
    }
    // 21st from the same socket IP ⇒ 429 Arabic.
    let response = client
        .post(format!("{base}/api/onesignal/push"))
        .json(&json!({ "title": "t", "body": "b" }))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 429);
    let body: Value = response.json().await.unwrap();
    assert!(body["error"].as_str().unwrap().contains("دقيقة"));

    // First X-Forwarded-For hop = a DIFFERENT client IP ⇒ its own bucket.
    let response = client
        .post(format!("{base}/api/onesignal/push"))
        .header("x-forwarded-for", "198.51.100.7, 10.0.0.1")
        .json(&json!({ "title": "t", "body": "b" }))
        .send()
        .await
        .unwrap();
    assert_eq!(
        response.status(),
        401,
        "XFF first hop must get a fresh bucket"
    );
    // Another distinct XFF hop ⇒ still its own bucket.
    let response = client
        .post(format!("{base}/api/onesignal/push"))
        .header("x-forwarded-for", "203.0.113.9")
        .json(&json!({ "title": "t", "body": "b" }))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 401);
}

#[tokio::test]
async fn malformed_body_returns_400_arabic() {
    let server = MockServer::start();
    let base = spawn_server(AppState::new(test_config(
        server.url("/v1/accounts:lookup"),
        server.url("/api/v1/notifications"),
        "rest-key",
    )))
    .await;
    ok_identity(&server);
    let response = reqwest::Client::new()
        .post(format!("{base}/api/onesignal/push"))
        .header("authorization", "Bearer tok-good")
        .header("content-type", "application/json")
        .body("this is not json")
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 400);
    let body: Value = response.json().await.unwrap();
    assert!(body["error"].as_str().unwrap().contains("غير صالح"));

    // Valid JSON with no notification text is also a 400.
    let response = post_push(&base, Some("tok-good"), json!({ "title": "only-title" })).await;
    assert_eq!(response.status(), 400);
}

#[tokio::test]
async fn static_spa_serves_no_cache_index_and_sw() {
    let dir = std::env::temp_dir().join(format!("stmary-server-static-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("index.html"),
        "<!doctype html><html lang=\"ar\" dir=\"rtl\"><body>app shell</body></html>",
    )
    .unwrap();
    std::fs::write(dir.join("sw.js"), "// sw.js fixture").unwrap();
    std::fs::write(dir.join("app.css"), "body { background: #0b1026; }").unwrap();

    let mut config = test_config(String::new(), String::new(), "rest-key");
    config.static_dir = Some(PathBuf::from(&dir));
    let base = spawn_server(AppState::new(config)).await;
    let client = reqwest::Client::new();

    // GET /healthz still answers alongside the static layer.
    let response = client.get(format!("{base}/healthz")).send().await.unwrap();
    assert_eq!(response.status(), 200);

    // "/" and "/sw.js" are served no-cache.
    for path in ["/", "/index.html", "/sw.js"] {
        let response = client.get(format!("{base}{path}")).send().await.unwrap();
        assert_eq!(response.status(), 200, "GET {path}");
        let cache = response
            .headers()
            .get("cache-control")
            .and_then(|v| v.to_str().ok())
            .unwrap_or_default()
            .to_string();
        assert_eq!(cache, "no-cache", "GET {path} must be no-cache");
    }

    // A real static file goes through ServeDir.
    let response = client.get(format!("{base}/app.css")).send().await.unwrap();
    assert_eq!(response.status(), 200);
    let css: String = response.text().await.unwrap();
    assert!(css.contains("#0b1026"));

    // SPA history fallback: unknown route re-serves the shell (no-cache).
    let response = client
        .get(format!("{base}/admin/users"))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 200);
    let spa_cache = response
        .headers()
        .get("cache-control")
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default()
        .to_string();
    let html: String = response.text().await.unwrap();
    assert!(html.contains("app shell"));
    assert_eq!(spa_cache, "no-cache");

    // /api is excluded from the fallback: Arabic 404 envelope.
    let response = client
        .get(format!("{base}/api/unknown"))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 404);
    let body: Value = response.json().await.unwrap();
    assert_eq!(body["success"], false);

    std::fs::remove_dir_all(&dir).ok();
}
