//! Server configuration (plan §10.1): environment-driven; secrets are never
//! logged anywhere in the crate.

use std::path::PathBuf;

/// Live identitytoolkit endpoint used by `server.ts` for token verification.
pub const DEFAULT_FIREBASE_LOOKUP_URL: &str =
    "https://identitytoolkit.googleapis.com/v1/accounts:lookup";
/// Live OneSignal REST v1 endpoint (Basic auth).
pub const DEFAULT_ONESIGNAL_URL: &str = "https://onesignal.com/api/v1/notifications";

/// Environment variables (plan §10.1): `PORT`, `ONESIGNAL_REST_API_KEY`,
/// `ONESIGNAL_APP_ID`, `FIREBASE_API_KEY`, `STATIC_DIR`.
///
/// Two extra optional overrides (`FIREBASE_LOOKUP_URL`, `ONESIGNAL_URL`)
/// exist purely so the httpmock tests can point the upstreams at a local
/// mock — defaults are the production endpoints (DIFFERENCES.md, stage F).
#[derive(Debug, Clone)]
pub struct Config {
    pub port: u16,
    pub onesignal_rest_api_key: String,
    pub onesignal_app_id: String,
    pub firebase_api_key: String,
    pub static_dir: Option<PathBuf>,
    pub firebase_lookup_url: String,
    pub onesignal_url: String,
}

impl Config {
    /// Reads the environment; empty/invalid values fall back to the §10.1
    /// defaults (PORT 3000, production upstream URLs).
    pub fn from_env() -> Self {
        fn var(key: &str) -> Option<String> {
            std::env::var(key).ok().filter(|v| !v.is_empty())
        }
        Self {
            port: var("PORT").and_then(|v| v.parse().ok()).unwrap_or(3000),
            onesignal_rest_api_key: var("ONESIGNAL_REST_API_KEY").unwrap_or_default(),
            onesignal_app_id: var("ONESIGNAL_APP_ID").unwrap_or_default(),
            firebase_api_key: var("FIREBASE_API_KEY").unwrap_or_default(),
            static_dir: var("STATIC_DIR").map(PathBuf::from),
            firebase_lookup_url: var("FIREBASE_LOOKUP_URL")
                .unwrap_or_else(|| DEFAULT_FIREBASE_LOOKUP_URL.into()),
            onesignal_url: var("ONESIGNAL_URL").unwrap_or_else(|| DEFAULT_ONESIGNAL_URL.into()),
        }
    }

    /// The REST key guard (live `server.ts` refuses to dispatch when unset).
    pub fn has_rest_key(&self) -> bool {
        !self.onesignal_rest_api_key.trim().is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_the_live_endpoints() {
        assert_eq!(
            DEFAULT_ONESIGNAL_URL,
            "https://onesignal.com/api/v1/notifications"
        );
        assert!(DEFAULT_FIREBASE_LOOKUP_URL.contains("identitytoolkit.googleapis.com"));
    }

    #[test]
    fn rest_key_guard_treats_blank_as_unset() {
        let mut cfg = Config {
            port: 3000,
            onesignal_rest_api_key: String::new(),
            onesignal_app_id: String::new(),
            firebase_api_key: String::new(),
            static_dir: None,
            firebase_lookup_url: String::new(),
            onesignal_url: String::new(),
        };
        assert!(!cfg.has_rest_key());
        cfg.onesignal_rest_api_key = "  ".into();
        assert!(!cfg.has_rest_key());
        cfg.onesignal_rest_api_key = "rest-key-x".into();
        assert!(cfg.has_rest_key());
    }
}
