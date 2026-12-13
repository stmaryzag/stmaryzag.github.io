//! Fixed-window rate limiter (plan §10.1): `HashMap<IpAddr,(count, minute)>`
//! behind a Mutex, pruned on every tick, 20 requests/minute/IP on the push
//! route; client IP = first `X-Forwarded-For` hop (reverse-proxy aware)
//! else the socket address. Shared `AppState` (config + limiter + http).

use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use axum::http::header::HeaderMap;

use crate::config::Config;

/// Push-route quota (live `server.ts` express-rate-limit parity: 20/min/IP).
pub const PUSH_LIMIT_PER_MINUTE: u32 = 20;

/// Per-IP fixed window counter with prune-on-tick (§10.1).
#[derive(Debug, Default, Clone)]
pub struct RateLimiter {
    buckets: Arc<Mutex<HashMap<IpAddr, (u32, u64)>>>,
}

impl RateLimiter {
    pub fn new() -> Self {
        Self::default()
    }

    /// Current UTC minute bucket (unix seconds / 60).
    fn now_minute() -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or(Duration::ZERO)
            .as_secs()
            / 60
    }

    /// Prune stale buckets then count one request; `false` = over quota.
    pub fn allow(&self, ip: IpAddr) -> bool {
        let minute = Self::now_minute();
        let mut buckets = self
            .buckets
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        // Prune-on-tick: drop everything from an older window.
        buckets.retain(|_, (_, bucket_minute)| *bucket_minute >= minute);
        let entry = buckets.entry(ip).or_insert((0, minute));
        if entry.1 != minute {
            *entry = (0, minute);
        }
        if entry.0 >= PUSH_LIMIT_PER_MINUTE {
            return false;
        }
        entry.0 += 1;
        true
    }

    /// Client IP: first `X-Forwarded-For` hop, else the socket address.
    pub fn client_ip(headers: &HeaderMap, socket: Option<SocketAddr>) -> IpAddr {
        if let Some(xff) = headers
            .get("x-forwarded-for")
            .and_then(|value| value.to_str().ok())
        {
            if let Some(first_hop) = xff.split(',').next().map(str::trim) {
                if let Ok(ip) = first_hop.parse::<IpAddr>() {
                    return ip;
                }
            }
        }
        socket
            .map(|addr| addr.ip())
            .unwrap_or(IpAddr::V4(Ipv4Addr::LOCALHOST))
    }
}

/// Shared application state (config + limiter + one reqwest client).
#[derive(Clone)]
pub struct AppState {
    pub config: Config,
    pub limiter: RateLimiter,
    pub http: reqwest::Client,
}

impl AppState {
    pub fn new(config: Config) -> Self {
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(15))
            .build()
            .expect("reqwest client with rustls webpki roots");
        Self {
            config,
            limiter: RateLimiter::new(),
            http,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fixed_window_counts_twenty_then_blocks() {
        let limiter = RateLimiter::new();
        let ip: IpAddr = "127.0.0.1".parse().unwrap();
        for i in 1..=PUSH_LIMIT_PER_MINUTE {
            assert!(limiter.allow(ip), "request {i} must be allowed");
        }
        assert!(!limiter.allow(ip), "request 21 must be blocked");
        assert!(!limiter.allow(ip));
    }

    #[test]
    fn distinct_ips_get_distinct_buckets() {
        let limiter = RateLimiter::new();
        let a: IpAddr = "127.0.0.1".parse().unwrap();
        let b: IpAddr = "192.0.2.9".parse().unwrap();
        for _ in 0..PUSH_LIMIT_PER_MINUTE {
            assert!(limiter.allow(a));
        }
        assert!(!limiter.allow(a));
        assert!(limiter.allow(b));
    }

    #[test]
    fn xff_first_hop_wins_over_socket() {
        let mut headers = HeaderMap::new();
        headers.insert("x-forwarded-for", "198.51.100.7, 10.0.0.1".parse().unwrap());
        let socket: SocketAddr = "127.0.0.1:9999".parse().unwrap();
        let ip = RateLimiter::client_ip(&headers, Some(socket));
        assert_eq!(ip.to_string(), "198.51.100.7");
        // No XFF → socket address; no socket → localhost fallback.
        assert_eq!(
            RateLimiter::client_ip(&HeaderMap::new(), Some(socket)).to_string(),
            "127.0.0.1"
        );
        assert_eq!(
            RateLimiter::client_ip(&HeaderMap::new(), None).to_string(),
            "127.0.0.1"
        );
    }
}
