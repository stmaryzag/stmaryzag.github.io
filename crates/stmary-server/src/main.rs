//! stmary-server binary (plan §10): tracing boot → env config → router
//! (API + optional static SPA) → bind `0.0.0.0:$PORT` (default 3000) with
//! connect-info for the rate limiter; graceful shutdown on SIGTERM/Ctrl-C.

use std::net::SocketAddr;

use stmary_server::build_router;
use stmary_server::config::Config;
use stmary_server::state::AppState;
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();
    let config = Config::from_env();
    // Never log tokens/keys (§10.1): only shape, never values.
    tracing::info!(
        port = config.port,
        static_dir_configured = config.static_dir.is_some(),
        onesignal_app_id_len = config.onesignal_app_id.len(),
        rest_key_present = config.has_rest_key(),
        "stmary-server starting"
    );
    let state = AppState::new(config.clone());
    let service = build_router(state).into_make_service_with_connect_info::<SocketAddr>();
    let listener = match tokio::net::TcpListener::bind(("0.0.0.0", config.port)).await {
        Ok(listener) => listener,
        Err(error) => {
            tracing::error!(error = %error, port = config.port, "failed to bind");
            std::process::exit(1);
        }
    };
    tracing::info!(
        port = config.port,
        "stmary-server listening on 0.0.0.0:{}",
        config.port
    );
    if let Err(error) = axum::serve(listener, service)
        .with_graceful_shutdown(shutdown_signal())
        .await
    {
        tracing::error!(error = %error, "server terminated with error");
        std::process::exit(1);
    }
}

/// Resolves when the process receives SIGTERM / SIGINT (Docker `SIGTERM`,
/// local Ctrl-C) so axum drains in-flight requests.
async fn shutdown_signal() {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };
    let terminate = async {
        if let Ok(mut signal) =
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
        {
            signal.recv().await;
        }
    };
    tokio::select! {
        _ = ctrl_c => {},
        _ = terminate => {},
    }
}
