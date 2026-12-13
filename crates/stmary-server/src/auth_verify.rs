//! Firebase id-token verification (plan §10.1): `Authorization: Bearer …` →
//! identitytoolkit `accounts:lookup` with `FIREBASE_API_KEY`; any failure
//! answers 401 Arabic JSON. Tokens are never logged.

use serde::Deserialize;

use crate::config::Config;
use crate::error::ApiError;

/// The authenticated caller (identitytoolkit user record).
#[derive(Debug, Clone)]
pub struct VerifiedUser {
    pub local_id: String,
    pub email: Option<String>,
}

#[derive(Debug, Deserialize)]
struct LookupResponse {
    #[serde(default)]
    users: Vec<LookupUser>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct LookupUser {
    local_id: String,
    #[serde(default)]
    email: Option<String>,
}

/// Extracts the bare bearer token from the `Authorization` header.
pub fn bearer_token(headers: &axum::http::HeaderMap) -> Option<&str> {
    let value = headers.get(axum::http::header::AUTHORIZATION)?;
    let header = value.to_str().ok()?;
    let token = header
        .strip_prefix("Bearer ")
        .or_else(|| header.strip_prefix("bearer "))?;
    if token.is_empty() {
        None
    } else {
        Some(token)
    }
}

/// Verifies the token via `POST {lookup_url}?key={api_key}` `{idToken}` —
/// live `server.ts` parity: non-2xx ⇒ 401; a 200 with an empty `users`
/// array is likewise rejected (the token resolved to nobody).
pub async fn verify_token(
    http: &reqwest::Client,
    cfg: &Config,
    token: &str,
) -> Result<VerifiedUser, ApiError> {
    let url = format!("{}?key={}", cfg.firebase_lookup_url, cfg.firebase_api_key);
    let response = http
        .post(&url)
        .json(&serde_json::json!({ "idToken": token }))
        .send()
        .await
        .map_err(|error| {
            tracing::warn!(error = %error, "identitytoolkit lookup transport failure");
            ApiError::unauthorized_invalid()
        })?;
    if !response.status().is_success() {
        tracing::warn!(
            status = %response.status().as_u16(),
            "identitytoolkit rejected the id token"
        );
        return Err(ApiError::unauthorized_invalid());
    }
    let parsed: LookupResponse = response
        .json()
        .await
        .map_err(|_| ApiError::unauthorized_invalid())?;
    let user = parsed
        .users
        .into_iter()
        .next()
        .ok_or_else(ApiError::unauthorized_invalid)?;
    Ok(VerifiedUser {
        local_id: user.local_id,
        email: user.email,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bearer_extraction_shapes() {
        let mut headers = axum::http::HeaderMap::new();
        assert_eq!(bearer_token(&headers), None);
        headers.insert("authorization", "Bearer abc.def.ghi".parse().unwrap());
        assert_eq!(bearer_token(&headers), Some("abc.def.ghi"));
        let mut lower = axum::http::HeaderMap::new();
        lower.insert("authorization", "bearer xyz".parse().unwrap());
        assert_eq!(bearer_token(&lower), Some("xyz"));
        let mut empty = axum::http::HeaderMap::new();
        empty.insert("authorization", "Bearer ".parse().unwrap());
        assert_eq!(bearer_token(&empty), None);
        let mut basic = axum::http::HeaderMap::new();
        basic.insert("authorization", "Basic dXNlcjpwYXNz".parse().unwrap());
        assert_eq!(bearer_token(&basic), None);
    }
}
