use std::{
    collections::{HashMap, VecDeque},
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use argon2::{
    Argon2,
    password_hash::{PasswordHasher, PasswordVerifier, phc::PasswordHash},
};
use axum::http::{HeaderMap, header};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use cookie::{Cookie, SameSite};
use rand::{TryRngCore, rngs::OsRng};
use sha2::{Digest, Sha256};
use thiserror::Error;

use crate::error::AppError;

pub const SESSION_COOKIE: &str = "na_session";
pub const CSRF_HEADER: &str = "x-csrf-token";

#[derive(Debug, Error)]
pub enum SecurityError {
    #[error("randomness unavailable")]
    Randomness,
}

pub fn random_token() -> Result<String, SecurityError> {
    let mut bytes = [0_u8; 32];
    OsRng
        .try_fill_bytes(&mut bytes)
        .map_err(|_| SecurityError::Randomness)?;
    Ok(URL_SAFE_NO_PAD.encode(bytes))
}

pub fn hash_token(token: &str) -> String {
    let digest = Sha256::digest(token.as_bytes());
    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}

pub async fn hash_password(password: String) -> Result<String, AppError> {
    tokio::task::spawn_blocking(move || {
        Argon2::default()
            .hash_password(password.as_bytes())
            .map(|hash| hash.to_string())
            .map_err(|_| AppError::Internal)
    })
    .await
    .map_err(|_| AppError::Internal)?
}

pub async fn verify_password(password: String, password_hash: String) -> Result<bool, AppError> {
    tokio::task::spawn_blocking(move || {
        let Ok(parsed) = PasswordHash::new(&password_hash) else {
            return Ok(false);
        };
        Ok(Argon2::default()
            .verify_password(password.as_bytes(), &parsed)
            .is_ok())
    })
    .await
    .map_err(|_| AppError::Internal)?
}

pub fn session_token(headers: &HeaderMap) -> Option<String> {
    let raw = headers.get(header::COOKIE)?.to_str().ok()?;
    Cookie::split_parse(raw)
        .filter_map(Result::ok)
        .find_map(|cookie| (cookie.name() == SESSION_COOKIE).then(|| cookie.value().to_string()))
}

pub fn csrf_token(headers: &HeaderMap) -> Option<&str> {
    headers
        .get(CSRF_HEADER)
        .and_then(|value| value.to_str().ok())
}

pub fn session_cookie(token: &str, secure: bool, max_age: i64) -> String {
    Cookie::build((SESSION_COOKIE, token.to_string()))
        .path("/")
        .http_only(true)
        .same_site(SameSite::Lax)
        .secure(secure)
        .max_age(cookie::time::Duration::seconds(max_age))
        .build()
        .to_string()
}

pub fn removal_cookie(secure: bool) -> String {
    Cookie::build((SESSION_COOKIE, ""))
        .path("/")
        .http_only(true)
        .same_site(SameSite::Lax)
        .secure(secure)
        .max_age(cookie::time::Duration::seconds(0))
        .build()
        .to_string()
}

pub fn check_origin(
    headers: &HeaderMap,
    allowed_origins: &std::collections::HashSet<String>,
) -> Result<(), AppError> {
    let Some(origin) = headers
        .get(header::ORIGIN)
        .and_then(|value| value.to_str().ok())
    else {
        return Err(AppError::forbidden());
    };
    if !allowed_origins.contains(origin) {
        return Err(AppError::forbidden());
    }
    Ok(())
}

pub fn constant_time_eq(left: &str, right: &str) -> bool {
    let max_len = left.len().max(right.len());
    let mut difference = left.len() ^ right.len();
    for index in 0..max_len {
        let a = left.as_bytes().get(index).copied().unwrap_or_default();
        let b = right.as_bytes().get(index).copied().unwrap_or_default();
        difference |= usize::from(a ^ b);
    }
    difference == 0
}

#[derive(Clone, Default)]
pub struct RateLimiter {
    events: Arc<Mutex<HashMap<String, VecDeque<Instant>>>>,
}

impl RateLimiter {
    pub fn check(&self, key: &str, limit: usize, window: Duration) -> bool {
        if key.is_empty() || key.len() > 320 {
            return false;
        }
        let Ok(mut events) = self.events.lock() else {
            return false;
        };
        let now = Instant::now();
        if !events.contains_key(key) && events.len() >= 10_000 {
            events.retain(|_, bucket| {
                while bucket
                    .front()
                    .is_some_and(|event| now.duration_since(*event) > window)
                {
                    bucket.pop_front();
                }
                !bucket.is_empty()
            });
            if events.len() >= 10_000 {
                return false;
            }
        }
        let bucket = events.entry(key.to_string()).or_default();
        while bucket
            .front()
            .is_some_and(|event| now.duration_since(*event) > window)
        {
            bucket.pop_front();
        }
        if bucket.len() >= limit {
            return false;
        }
        bucket.push_back(now);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::{
        CSRF_HEADER, RateLimiter, SESSION_COOKIE, check_origin, constant_time_eq, csrf_token,
        hash_password, removal_cookie, session_cookie, session_token, verify_password,
    };
    use axum::http::{HeaderMap, HeaderValue, header};
    use std::{collections::HashSet, time::Duration};

    #[test]
    fn rate_limiter_rejects_after_limit_and_keeps_keys_isolated() {
        let limiter = RateLimiter::default();
        for _ in 0..3 {
            assert!(limiter.check("login:user@example.test", 3, Duration::from_secs(60)));
        }
        assert!(!limiter.check("login:user@example.test", 3, Duration::from_secs(60)));
        assert!(limiter.check("login:other@example.test", 3, Duration::from_secs(60)));
    }

    #[test]
    fn constant_time_eq_compares_equal_and_different_tokens_including_256_byte_length_diff() {
        assert!(constant_time_eq("token-abc-123", "token-abc-123"));
        assert!(!constant_time_eq("token-abc-123", "token-abc-124"));
        assert!(!constant_time_eq("token-abc", "token-abc-123"));
        assert!(!constant_time_eq("", &"\0".repeat(256)));
    }

    #[test]
    fn check_origin_allows_listed_origin_and_rejects_missing_or_unlisted() {
        let allowed = HashSet::from([String::from("https://nabarbearia.com")]);

        let mut ok_headers = HeaderMap::new();
        ok_headers.insert(
            header::ORIGIN,
            HeaderValue::from_static("https://nabarbearia.com"),
        );
        assert!(check_origin(&ok_headers, &allowed).is_ok());

        let mut bad_headers = HeaderMap::new();
        bad_headers.insert(
            header::ORIGIN,
            HeaderValue::from_static("https://evil.test"),
        );
        assert!(check_origin(&bad_headers, &allowed).is_err());

        assert!(check_origin(&HeaderMap::new(), &allowed).is_err());
    }

    #[test]
    fn session_and_csrf_headers_extract_expected_tokens() {
        let mut headers = HeaderMap::new();
        headers.insert(
            header::COOKIE,
            HeaderValue::from_str(&format!("theme=dark; {SESSION_COOKIE}=sess-123; other=1"))
                .unwrap(),
        );
        headers.insert(CSRF_HEADER, HeaderValue::from_static("csrf-456"));

        assert_eq!(session_token(&headers).as_deref(), Some("sess-123"));
        assert_eq!(csrf_token(&headers), Some("csrf-456"));
        assert_eq!(session_token(&HeaderMap::new()), None);
        assert_eq!(csrf_token(&HeaderMap::new()), None);
    }

    #[test]
    fn session_and_removal_cookies_set_expected_security_attributes() {
        let active = session_cookie("tok-1", true, 3600);
        assert!(active.contains(&format!("{SESSION_COOKIE}=tok-1")));
        assert!(active.contains("HttpOnly"));
        assert!(active.contains("SameSite=Lax"));
        assert!(active.contains("Secure"));
        assert!(active.contains("Max-Age=3600"));

        let removed = removal_cookie(false);
        assert!(removed.contains(&format!("{SESSION_COOKIE}=")));
        assert!(removed.contains("Max-Age=0"));
        assert!(!removed.contains("Secure"));
    }

    #[tokio::test]
    async fn password_hashing_verifies_matching_password_and_rejects_wrong_or_malformed_hash() {
        let hash = hash_password(String::from("SenhaForte!2026"))
            .await
            .expect("hashing should succeed");
        assert!(
            verify_password(String::from("SenhaForte!2026"), hash.clone())
                .await
                .unwrap()
        );
        assert!(
            !verify_password(String::from("SenhaErrada!2026"), hash)
                .await
                .unwrap()
        );
        assert!(
            !verify_password(
                String::from("SenhaForte!2026"),
                String::from("not-a-valid-phc-hash")
            )
            .await
            .unwrap()
        );
    }
}
