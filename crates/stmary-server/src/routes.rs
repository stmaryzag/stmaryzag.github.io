//! Route handlers (plan §10.1): `POST /api/onesignal/push` (rate limit →
//! Firebase bearer verification → REST-key guard → payload build → OneSignal
//! send with retries) and `GET /healthz`, plus the static-SPA handlers
//! (index.html / sw.js no-cache, ServeDir fallback, `/api` excluded).

use std::path::PathBuf;

use axum::extract::rejection::JsonRejection;
use axum::extract::{ConnectInfo, Extension, Request, State};
use axum::http::header::{CACHE_CONTROL, CONTENT_TYPE};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde_json::json;

use crate::auth_verify;
use crate::error::ApiError;
use crate::onesignal::{self, PushBody};
use crate::state::{AppState, RateLimiter};

/// `GET /healthz` — the server gate probe (§11.3).
pub async fn healthz() -> Json<serde_json::Value> {
    Json(json!({ "status": "ok" }))
}

/// `POST /api/onesignal/push` — the live `server.ts` contract (§10.1).
/// Ordering matches the express pipeline: rate limiter → token verify →
/// REST-key guard → payload → OneSignal → `{success:true, result}`.
pub async fn push(
    State(state): State<AppState>,
    connect_info: Option<Extension<ConnectInfo<std::net::SocketAddr>>>,
    headers: HeaderMap,
    payload: Result<Json<PushBody>, JsonRejection>,
) -> Response {
    // 1. Fixed-window rate limit, 20/min/IP (first X-Forwarded-For hop else socket).
    let socket = connect_info.map(|Extension(info)| info.0);
    let ip = RateLimiter::client_ip(&headers, socket);
    if !state.limiter.allow(ip) {
        return ApiError::rate_limited().into_response();
    }

    // 2. Firebase id-token verification.
    let token = match auth_verify::bearer_token(&headers) {
        Some(token) => token,
        None => return ApiError::unauthorized_no_token().into_response(),
    };
    let user = match auth_verify::verify_token(&state.http, &state.config, token).await {
        Ok(user) => user,
        Err(error) => return error.into_response(),
    };

    // 3. REST-key guard (live parity: refuse dispatch when unset).
    if !state.config.has_rest_key() {
        return ApiError::misconfigured().into_response();
    }

    // 4. Body (malformed JSON still consumed a rate slot — Arabic 400).
    let Json(body) = match payload {
        Ok(parsed) => parsed,
        Err(_) => return ApiError::bad_request().into_response(),
    };

    // 5-6. Build + send.
    let payload = match onesignal::build_payload(&state.config, &body, &headers) {
        Ok(payload) => payload,
        Err(error) => return error.into_response(),
    };
    let result = match onesignal::send_notification(&state.http, &state.config, &payload).await {
        Ok(result) => result,
        Err(error) => return error.into_response(),
    };
    tracing::info!(
        recipient = %user.local_id,
        upstream_recipients = result
            .get("recipients")
            .and_then(serde_json::Value::as_i64)
            .unwrap_or(0),
        "push dispatched"
    );
    Json(json!({ "success": true, "result": result })).into_response()
}

/// Reads `dir/name` and answers it with `Cache-Control: no-cache` and the
/// given content type — the §10.1 never-stale pair (`index.html`, `sw.js`)
/// plus the SPA history fallback.
async fn serve_file_no_cache(
    dir: &std::path::Path,
    name: &str,
    content_type: &'static str,
) -> Response {
    match tokio::fs::read(dir.join(name)).await {
        Ok(bytes) => {
            let mut response = (StatusCode::OK, bytes).into_response();
            let headers = response.headers_mut();
            headers.insert(CACHE_CONTROL, "no-cache".parse().unwrap());
            headers.insert(CONTENT_TYPE, content_type.parse().unwrap());
            response
        }
        Err(_) => ApiError::not_found().into_response(),
    }
}

/// `GET /` and `GET /index.html` — SPA entry, always `Cache-Control: no-cache`.
pub async fn serve_index(State(state): State<AppState>) -> Response {
    match state.config.static_dir.clone() {
        Some(dir) => serve_file_no_cache(&dir, "index.html", "text/html; charset=utf-8").await,
        None => ApiError::not_found().into_response(),
    }
}

/// `GET /sw.js` — the service worker must revalidate on every load.
pub async fn serve_sw(State(state): State<AppState>) -> Response {
    match state.config.static_dir.clone() {
        Some(dir) => {
            serve_file_no_cache(&dir, "sw.js", "application/javascript; charset=utf-8").await
        }
        None => ApiError::not_found().into_response(),
    }
}

/// ServeDir's fallback (missing file ⇒ index.html no-cache) with `/api`
/// excluded — unknown API paths get the Arabic 404 envelope instead.
pub async fn spa_fallback(dir: PathBuf, req: Request) -> Response {
    let path = req.uri().path().to_string();
    if path.starts_with("/api") {
        return ApiError::not_found().into_response();
    }
    // SPA history-fallback: any non-file route re-serves the app shell.
    serve_file_no_cache(&dir, "index.html", "text/html; charset=utf-8").await
}

/// Plain fallback when no STATIC_DIR is configured (API-only deployments).
pub async fn api_not_found() -> Response {
    ApiError::not_found().into_response()
}
