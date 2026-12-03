//! Konfiguration aus Umgebungsvariablen.

use std::fmt;

/// Zugang zum SMTP-Server.
#[derive(Clone, PartialEq, Eq)]
pub struct Smtp {
    pub host: String,
    pub port: u16,
    pub user: String,
    pub pass: String,
    pub from: String,
}

impl fmt::Debug for Smtp {
    // Das Passwort taucht nie in Logs auf.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Smtp")
            .field("host", &self.host)
            .field("port", &self.port)
            .field("user", &self.user)
            .field("pass", &if self.pass.is_empty() { "" } else { "***" })
            .field("from", &self.from)
            .finish()
    }
}

/// Gesamte Konfiguration des Programms.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    pub listen: String,
    pub database_url: String,
    /// Öffentliche Basisadresse für Links in Mails, ohne abschließenden Schrägstrich.
    pub public_url: String,
    pub consent_version: String,
    pub sender_name: String,
    /// Akzentfarbe als `#rrggbb`.
    pub accent_color: String,
    pub trust_proxy: bool,
    pub smtp: Smtp,
}

impl Config {
    /// Liest die Konfiguration aus den Umgebungsvariablen des Prozesses.
    pub fn from_env() -> Result<Self, String> {
        Self::from_lookup(|k| std::env::var(k).ok())
    }

    /// Liest die Konfiguration über eine Nachschlagefunktion (für Tests).
    pub fn from_lookup(get: impl Fn(&str) -> Option<String>) -> Result<Self, String> {
        let val = |k: &str, def: &str| {
            get(k)
                .filter(|v| !v.trim().is_empty())
                .unwrap_or_else(|| def.to_string())
        };
        let need = |k: &str| {
            get(k)
                .filter(|v| !v.trim().is_empty())
                .ok_or_else(|| format!("{k} fehlt"))
        };

        let public_url = val("NEWSLETTER_PUBLIC_URL", "http://localhost:8080")
            .trim_end_matches('/')
            .to_string();
        match url::Url::parse(&public_url) {
            Ok(u) if matches!(u.scheme(), "http" | "https") && u.host_str().is_some() => {}
            _ => return Err(format!("NEWSLETTER_PUBLIC_URL ungültig: {public_url:?}")),
        }
        let port_raw = val("SMTP_PORT", "25");
        let port = match port_raw.parse::<u16>() {
            Ok(p) if p > 0 => p,
            _ => return Err(format!("SMTP_PORT ungültig: {port_raw:?}")),
        };
        let accent = val("NEWSLETTER_ACCENT_COLOR", "#0054a3").to_ascii_lowercase();
        if crate::theme::parse_hex(&accent).is_none() {
            return Err(format!(
                "NEWSLETTER_ACCENT_COLOR ungültig (erwartet #rrggbb): {accent:?}"
            ));
        }
        let sender_name = val("NEWSLETTER_SENDER_NAME", "Beispielpraxis");
        if sender_name.chars().any(char::is_control) {
            return Err("NEWSLETTER_SENDER_NAME enthält Steuerzeichen".into());
        }
        let database_url = need("DATABASE_URL")?;
        let from = need("SMTP_FROM")?;
        if from.parse::<lettre::Address>().is_err() {
            return Err(format!("SMTP_FROM ist keine gültige Adresse: {from:?}"));
        }
        Ok(Config {
            listen: val("NEWSLETTER_LISTEN", "0.0.0.0:8080"),
            database_url,
            public_url,
            consent_version: val("NEWSLETTER_CONSENT_VERSION", "2026-12"),
            sender_name,
            accent_color: accent,
            trust_proxy: matches!(get("NEWSLETTER_TRUST_PROXY").as_deref(), Some("1" | "true")),
            smtp: Smtp {
                host: val("SMTP_HOST", "localhost"),
                port,
                user: get("SMTP_USER").unwrap_or_default(),
                pass: get("SMTP_PASS").unwrap_or_default(),
                from,
            },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn load(pairs: &[(&str, &str)]) -> Result<Config, String> {
        let m: HashMap<String, String> = pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        Config::from_lookup(|k| m.get(k).cloned())
    }

    const MIN: [(&str, &str); 2] = [
        ("DATABASE_URL", "mysql://u:p@127.0.0.1:3306/nl"),
        ("SMTP_FROM", "newsletter@example.test"),
    ];

    #[test]
    fn standardwerte() {
        let c = load(&MIN).unwrap();
        assert_eq!(c.listen, "0.0.0.0:8080");
        assert_eq!(c.database_url, "mysql://u:p@127.0.0.1:3306/nl");
        assert_eq!(c.public_url, "http://localhost:8080");
        assert_eq!(c.consent_version, "2026-12");
        assert_eq!(c.sender_name, "Beispielpraxis");
        assert_eq!(c.accent_color, "#0054a3");
        assert!(!c.trust_proxy);
        assert_eq!(c.smtp.host, "localhost");
        assert_eq!(c.smtp.port, 25);
        assert_eq!(c.smtp.from, "newsletter@example.test");
        assert_eq!(c.smtp.user, "");
    }

    #[test]
    fn werte_aus_der_umgebung() {
        let c = load(&[
            ("DATABASE_URL", "mysql://x@db/nl"),
            ("NEWSLETTER_LISTEN", "127.0.0.1:9000"),
            ("NEWSLETTER_PUBLIC_URL", "https://news.example.test/"),
            ("NEWSLETTER_CONSENT_VERSION", "2027-01"),
            ("NEWSLETTER_SENDER_NAME", "Praxis am See"),
            ("NEWSLETTER_ACCENT_COLOR", "#AA3300"),
            ("NEWSLETTER_TRUST_PROXY", "1"),
            ("SMTP_HOST", "mail.example.test"),
            ("SMTP_PORT", "587"),
            ("SMTP_USER", "nutzer"),
            ("SMTP_PASS", "geheim"),
            ("SMTP_FROM", "info@example.test"),
        ])
        .unwrap();
        assert_eq!(c.listen, "127.0.0.1:9000");
        assert_eq!(c.public_url, "https://news.example.test");
        assert_eq!(c.consent_version, "2027-01");
        assert_eq!(c.sender_name, "Praxis am See");
        assert_eq!(c.accent_color, "#aa3300");
        assert!(c.trust_proxy);
        assert_eq!(c.smtp.host, "mail.example.test");
        assert_eq!(c.smtp.port, 587);
        assert_eq!(c.smtp.user, "nutzer");
        assert_eq!(c.smtp.pass, "geheim");
        assert!(
            !format!("{c:?}").contains("geheim"),
            "Passwort im Debug-Text"
        );
    }

    #[test]
    fn pflichtwerte_fehlen() {
        let e = load(&[("SMTP_FROM", "a@example.test")]).unwrap_err();
        assert!(e.contains("DATABASE_URL"), "{e}");
        let e = load(&[("DATABASE_URL", "mysql://x@db/nl")]).unwrap_err();
        assert!(e.contains("SMTP_FROM"), "{e}");
    }

    #[test]
    fn ungueltige_werte() {
        for (k, v) in [
            ("NEWSLETTER_PUBLIC_URL", "ftp://x.example.test"),
            ("NEWSLETTER_PUBLIC_URL", "keine-adresse"),
            ("SMTP_PORT", "0"),
            ("SMTP_PORT", "70000"),
            ("SMTP_PORT", "abc"),
            ("NEWSLETTER_ACCENT_COLOR", "blau"),
            ("NEWSLETTER_ACCENT_COLOR", "#12345"),
            ("SMTP_FROM", "keine adresse"),
            ("NEWSLETTER_SENDER_NAME", "Zeile\numbruch"),
        ] {
            let mut p = MIN.to_vec();
            p.retain(|(pk, _)| *pk != k);
            p.push((k, v));
            let e = load(&p).expect_err(&format!("{k}={v} akzeptiert"));
            assert!(e.contains(k), "{k}: {e}");
        }
    }
}
