//! Signup through the website's own server (PHP library in `sdk/php`).
//!
//! The website server receives the form and passes it on to `POST /api/website/subscribe`, so the address of the
//! newsletter system stays hidden. It authenticates with a shared key (HMAC-SHA256 over time and body, ±5 minutes)
//! and sends the reader's IP and Turnstile answer along. The program verifies Turnstile itself, with the reader's IP,
//! and stores that IP as proof of the signup.

use hmac::{Hmac, KeyInit, Mac};
use sha2::Sha256;
use std::time::Duration;

/// Default address of Cloudflare's Turnstile verification.
pub const TURNSTILE_URL: &str = "https://challenges.cloudflare.com/turnstile/v0/siteverify";
/// Minimum length of the shared key.
pub const MIN_KEY: usize = 32;
/// Allowed clock difference of the website server in seconds.
pub const TIME_WINDOW: i64 = 300;

/// Access for the website server.
#[derive(Clone, PartialEq, Eq)]
pub struct Access {
    /// Shared key (`NEWSLETTER_WEBSITE_KEY`).
    pub key: String,
    /// Turnstile secret key (`NEWSLETTER_TURNSTILE_SECRET`).
    pub turnstile_secret: String,
    /// Verification address (`NEWSLETTER_TURNSTILE_VERIFY_URL`), a mock in tests.
    pub turnstile_url: String,
}

impl std::fmt::Debug for Access {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Access")
            .field("key", &"***")
            .field("turnstile_secret", &"***")
            .field("turnstile_url", &self.turnstile_url)
            .finish()
    }
}

fn mac(key: &str, time: i64, body: &[u8]) -> Hmac<Sha256> {
    let mut m = Hmac::<Sha256>::new_from_slice(key.as_bytes()).expect("HMAC accepts any length");
    m.update(format!("v1\n{time}\n").as_bytes());
    m.update(body);
    m
}

/// Signature `v1=<hex>` over `"v1\n{time}\n{body}"`, as the PHP library sends it.
pub fn signature(key: &str, time: i64, body: &[u8]) -> String {
    let b = mac(key, time, body).finalize().into_bytes();
    format!("v1={}", crate::hilfe::hex(&b))
}

fn hex(s: &str) -> Option<Vec<u8>> {
    if !s.len().is_multiple_of(2) || !s.is_ascii() {
        return None;
    }
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).ok())
        .collect()
}

/// Checks time and signature (constant-time comparison).
pub fn verify(key: &str, time: Option<&str>, sig: Option<&str>, body: &[u8], now: i64) -> bool {
    let Some(time) = time.and_then(|z| z.trim().parse::<i64>().ok()) else {
        return false;
    };
    if (now - time).abs() > TIME_WINDOW {
        return false;
    }
    let Some(raw) = sig.and_then(|s| s.trim().strip_prefix("v1=")).and_then(hex) else {
        return false;
    };
    mac(key, time, body).verify_slice(&raw).is_ok()
}

/// Result of the Turnstile verification.
#[derive(Debug, PartialEq, Eq)]
pub enum Turnstile {
    Passed,
    Failed,
    /// Service unreachable or unclear answer: refuse the signup (fail closed).
    Unavailable,
}

fn client() -> &'static reqwest::Client {
    static C: std::sync::OnceLock<reqwest::Client> = std::sync::OnceLock::new();
    C.get_or_init(|| {
        reqwest::Client::builder()
            .timeout(Duration::from_secs(10))
            .build()
            .expect("HTTP client")
    })
}

/// Asks Turnstile whether `answer` is valid for the reader with `reader_ip`.
pub async fn turnstile(z: &Access, answer: &str, reader_ip: &str) -> Turnstile {
    // Without a secret nothing can be verified: refuse without asking Cloudflare.
    if answer.is_empty() || z.turnstile_secret.is_empty() {
        return Turnstile::Failed;
    }
    let r = client()
        .post(&z.turnstile_url)
        .form(&[
            ("secret", z.turnstile_secret.as_str()),
            ("response", answer),
            ("remoteip", reader_ip),
        ])
        .send()
        .await;
    let r = match r {
        Ok(r) if r.status().is_success() => r,
        Ok(r) => {
            tracing::error!("Turnstile answered with {}", r.status());
            return Turnstile::Unavailable;
        }
        Err(e) => {
            tracing::error!("Turnstile unreachable: {e}");
            return Turnstile::Unavailable;
        }
    };
    let v: serde_json::Value = match r.bytes().await.map(|b| serde_json::from_slice(&b)) {
        Ok(Ok(v)) => v,
        _ => {
            tracing::error!("Turnstile: unreadable answer");
            return Turnstile::Unavailable;
        }
    };
    match v["success"].as_bool() {
        Some(true) => Turnstile::Passed,
        Some(false) => {
            tracing::info!("Turnstile failed: {}", v["error-codes"]);
            Turnstile::Failed
        }
        None => Turnstile::Unavailable,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Same test vector as in `sdk/php/tests/client_test.php` (computed independently with Python).
    #[test]
    fn signature_test_vector() {
        let k = "beispiel-schluessel-0123456789abcdef";
        let b = br#"{"email":"leser@example.test"}"#;
        let s = signature(k, 1796454000, b);
        assert_eq!(
            s,
            "v1=b11b089c0701d675f805de29315a81e07015da82e08e81105a7c26eece03a1ca"
        );
        assert!(verify(k, Some("1796454000"), Some(&s), b, 1796454000 + 300));
        assert!(!verify(
            k,
            Some("1796454000"),
            Some(&s),
            b,
            1796454000 + 301
        ));
        assert!(!verify(k, Some("1796454000"), Some(&s), b"{}", 1796454000));
        assert!(!verify(k, Some("1796454001"), Some(&s), b, 1796454000));
        assert!(!verify(k, None, Some(&s), b, 1796454000));
        assert!(!verify(k, Some("1796454000"), Some("v1=zz"), b, 1796454000));
        assert!(!verify(k, Some("1796454000"), Some(&s[3..]), b, 1796454000));
        assert!(
            !format!(
                "{:?}",
                Access {
                    key: k.into(),
                    turnstile_secret: "t".into(),
                    turnstile_url: TURNSTILE_URL.into()
                }
            )
            .contains(k)
        );
    }
}
