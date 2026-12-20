//! Anmeldung über den Server der Website (PHP-Bibliothek in `sdk/php`).
//!
//! Der Server der Website nimmt das Formular entgegen und reicht es an `POST /api/website/subscribe`
//! weiter. So bleibt die Adresse des Newsletter-Systems verborgen. Er weist sich mit einem gemeinsamen
//! Schlüssel aus (HMAC-SHA256 über Zeit und Inhalt, ±5 Minuten) und schickt die IP des Lesers und
//! dessen Turnstile-Antwort mit. Das Programm prüft Turnstile selbst, mit der IP des Lesers, und
//! speichert diese IP als Nachweis der Anmeldung.

use hmac::{Hmac, KeyInit, Mac};
use sha2::Sha256;
use std::time::Duration;

/// Standard-Adresse der Turnstile-Prüfung von Cloudflare.
pub const TURNSTILE_URL: &str = "https://challenges.cloudflare.com/turnstile/v0/siteverify";
/// Mindestlänge des gemeinsamen Schlüssels.
pub const MIN_SCHLUESSEL: usize = 32;
/// Erlaubte Abweichung der Uhr des Website-Servers in Sekunden.
pub const ZEITFENSTER: i64 = 300;

/// Zugang für den Server der Website.
#[derive(Clone, PartialEq, Eq)]
pub struct Zugang {
    /// Gemeinsamer Schlüssel (`NEWSLETTER_WEBSITE_KEY`).
    pub schluessel: String,
    /// Geheimer Turnstile-Schlüssel (`NEWSLETTER_TURNSTILE_SECRET`).
    pub turnstile_secret: String,
    /// Prüfadresse (`NEWSLETTER_TURNSTILE_VERIFY_URL`), in Tests eine Attrappe.
    pub turnstile_url: String,
}

impl std::fmt::Debug for Zugang {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Zugang")
            .field("schluessel", &"***")
            .field("turnstile_secret", &"***")
            .field("turnstile_url", &self.turnstile_url)
            .finish()
    }
}

fn mac(schluessel: &str, zeit: i64, body: &[u8]) -> Hmac<Sha256> {
    let mut m =
        Hmac::<Sha256>::new_from_slice(schluessel.as_bytes()).expect("HMAC nimmt jede Länge");
    m.update(format!("v1\n{zeit}\n").as_bytes());
    m.update(body);
    m
}

/// Signatur `v1=<hex>` über `"v1\n{zeit}\n{body}"`, wie sie die PHP-Bibliothek schickt.
pub fn signatur(schluessel: &str, zeit: i64, body: &[u8]) -> String {
    let b = mac(schluessel, zeit, body).finalize().into_bytes();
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

/// Prüft Zeit und Signatur (Vergleich in konstanter Zeit).
pub fn pruefen(
    schluessel: &str,
    zeit: Option<&str>,
    sig: Option<&str>,
    body: &[u8],
    jetzt: i64,
) -> bool {
    let Some(zeit) = zeit.and_then(|z| z.trim().parse::<i64>().ok()) else {
        return false;
    };
    if (jetzt - zeit).abs() > ZEITFENSTER {
        return false;
    }
    let Some(roh) = sig.and_then(|s| s.trim().strip_prefix("v1=")).and_then(hex) else {
        return false;
    };
    mac(schluessel, zeit, body).verify_slice(&roh).is_ok()
}

/// Ergebnis der Turnstile-Prüfung.
#[derive(Debug, PartialEq, Eq)]
pub enum Turnstile {
    Bestanden,
    NichtBestanden,
    /// Dienst nicht erreichbar oder unklare Antwort: Anmeldung ablehnen (fail-closed).
    NichtErreichbar,
}

fn client() -> &'static reqwest::Client {
    static C: std::sync::OnceLock<reqwest::Client> = std::sync::OnceLock::new();
    C.get_or_init(|| {
        reqwest::Client::builder()
            .timeout(Duration::from_secs(10))
            .build()
            .expect("HTTP-Client")
    })
}

/// Fragt Turnstile, ob `antwort` für den Leser mit `leser_ip` gilt.
pub async fn turnstile(z: &Zugang, antwort: &str, leser_ip: &str) -> Turnstile {
    // Without a secret nothing can be verified: refuse without asking Cloudflare.
    if antwort.is_empty() || z.turnstile_secret.is_empty() {
        return Turnstile::NichtBestanden;
    }
    let r = client()
        .post(&z.turnstile_url)
        .form(&[
            ("secret", z.turnstile_secret.as_str()),
            ("response", antwort),
            ("remoteip", leser_ip),
        ])
        .send()
        .await;
    let r = match r {
        Ok(r) if r.status().is_success() => r,
        Ok(r) => {
            tracing::error!("Turnstile antwortet mit {}", r.status());
            return Turnstile::NichtErreichbar;
        }
        Err(e) => {
            tracing::error!("Turnstile nicht erreichbar: {e}");
            return Turnstile::NichtErreichbar;
        }
    };
    let v: serde_json::Value = match r.bytes().await.map(|b| serde_json::from_slice(&b)) {
        Ok(Ok(v)) => v,
        _ => {
            tracing::error!("Turnstile: unlesbare Antwort");
            return Turnstile::NichtErreichbar;
        }
    };
    match v["success"].as_bool() {
        Some(true) => Turnstile::Bestanden,
        Some(false) => {
            tracing::info!("Turnstile nicht bestanden: {}", v["error-codes"]);
            Turnstile::NichtBestanden
        }
        None => Turnstile::NichtErreichbar,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Gleicher Testvektor wie in `sdk/php/tests/client_test.php` (unabhängig mit Python berechnet).
    #[test]
    fn signatur_testvektor() {
        let k = "beispiel-schluessel-0123456789abcdef";
        let b = br#"{"email":"leser@example.test"}"#;
        let s = signatur(k, 1796454000, b);
        assert_eq!(
            s,
            "v1=b11b089c0701d675f805de29315a81e07015da82e08e81105a7c26eece03a1ca"
        );
        assert!(pruefen(
            k,
            Some("1796454000"),
            Some(&s),
            b,
            1796454000 + 300
        ));
        assert!(!pruefen(
            k,
            Some("1796454000"),
            Some(&s),
            b,
            1796454000 + 301
        ));
        assert!(!pruefen(k, Some("1796454000"), Some(&s), b"{}", 1796454000));
        assert!(!pruefen(k, Some("1796454001"), Some(&s), b, 1796454000));
        assert!(!pruefen(k, None, Some(&s), b, 1796454000));
        assert!(!pruefen(
            k,
            Some("1796454000"),
            Some("v1=zz"),
            b,
            1796454000
        ));
        assert!(!pruefen(
            k,
            Some("1796454000"),
            Some(&s[3..]),
            b,
            1796454000
        ));
        assert!(
            !format!(
                "{:?}",
                Zugang {
                    schluessel: k.into(),
                    turnstile_secret: "t".into(),
                    turnstile_url: TURNSTILE_URL.into()
                }
            )
            .contains(k)
        );
    }
}
