//! stmary-server — Axum notification server (RUST_REBUILD_PLAN §10):
//! OneSignal push proxy with Firebase id-token verification, per-IP fixed
//! window rate limiting, and optional static SPA hosting. Tests live in
//! `tests/push_api.rs` (httpmock); the thin binary is `src/main.rs`.

pub mod auth_verify;
pub mod config;
pub mod error;
pub mod onesignal;
pub mod routes;
pub mod state;

use axum::routing::get;
use axum::Router;
use state::AppState;
use tower_http::services::ServeDir;

/// Builds the full application router: API routes + `GET /healthz` and, when
/// `STATIC_DIR` is configured, ServeDir static hosting with SPA fallback
/// (§10.1: `/api` excluded from the fallback; `index.html`/`sw.js` no-cache).
pub fn build_router(state: AppState) -> Router {
    let app = Router::new()
        .route("/api/onesignal/push", axum::routing::post(routes::push))
        .route("/healthz", get(routes::healthz))
        // No-cache for the SW-control pair — registered as explicit routes so
        // ServeDir's plain file response never carries a stale-cache header.
        .route("/", get(routes::serve_index))
        .route("/index.html", get(routes::serve_index))
        .route("/sw.js", get(routes::serve_sw));
    let app = match state.config.static_dir.clone() {
        Some(dir) => {
            let index_dir = dir.clone();
            let serve = ServeDir::new(dir).fallback(tower::service_fn(
                move |req: axum::extract::Request| {
                    let dir = index_dir.clone();
                    async move {
                        Ok::<_, std::convert::Infallible>(routes::spa_fallback(dir, req).await)
                    }
                },
            ));
            app.fallback_service(serve)
        }
        None => app.fallback(routes::api_not_found),
    };
    app.with_state(state)
}
