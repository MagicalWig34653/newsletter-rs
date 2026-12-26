//! Configuration from environment variables.

/// Encryption towards the SMTP server (`SMTP_TLS`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SmtpTls {
    /// STARTTLS is mandatory; without TLS neither credentials nor mails go out (default).
    Required,
    /// TLS from the start (implicit TLS, port 465; default for this port).
    Wrapper,
    /// Plain text, only if set explicitly and only without credentials (e.g. Mailpit for testing).
    None,
}

/// What a newsletter is about. The words of the signup page are blocks of "Mails an Leser" (card E2A85267).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Texts {
    /// What the newsletter informs about („… unseren Newsletter mit {topic}.“); empty: without the addition.
    pub topic: String,
}

/// Maximum length of the texts in characters.
pub const MAX_TEXT: usize = 200;

/// Complete configuration of the program.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    pub listen: String,
    pub database_url: String,
    /// Public base address for links in mails, without a trailing slash.
    pub public_url: String,
    /// Key for the mail server passwords (`NEWSLETTER_ENCRYPTION_KEY`, required).
    pub schluessel: crate::encryption::EncryptionKey,
    pub sending: Sending,
    /// Apply migrations at startup (`NEWSLETTER_MIGRATE_ON_START`, default `an`). In Swarm `aus`: there `newsletter
    /// migrate` runs as a one-off job before the rollout.
    pub migrate_on_start: bool,
    /// Passkeys (the only way to sign in); `None` if the public address yields no RP ID (IP address, or http outside
    /// localhost) and nothing else is configured.
    pub passkey: Option<crate::passkey::Rp>,
    /// Where Turnstile responses are verified (`NEWSLETTER_TURNSTILE_VERIFY_URL`, for tests).
    pub turnstile_url: String,
    /// Allows mail server targets on the own machine and in private networks (`NEWSLETTER_MAILSERVER_INTERN=an`).
    /// Test hook: only the E2E build (feature `e2e`) reads it; in the shipped program it is always off.
    pub mailserver_intern: bool,
    /// Test hook (`NEWSLETTER_LINK_CHECK_LOCAL=on`, E2E build only): the check of a customer address connects to
    /// the program's own listening address and sends the entered address as `Host`.
    pub link_check_local: bool,
    /// Test hook (`NEWSLETTER_DNS_SERVER=<ip:port>`, E2E build only): the DNS check of a mail server asks this server.
    pub dns_server: Option<std::net::SocketAddr>,
    /// Test hook (`NEWSLETTER_SMTP_TEST_ROOT=<PEM file>`, E2E build only): additional root certificate of the
    /// connection check.
    pub smtp_test_root: Option<Vec<u8>>,
    /// Test hooks (`NEWSLETTER_CLAUDE_API_URL`, `NEWSLETTER_CLAUDE_TIMEOUT_MS`, E2E build only): the AI help calls a
    /// faked Claude API, and gives up early.
    pub claude_api_url: Option<String>,
    pub claude_timeout_ms: Option<u64>,
    /// Only during a key change: the previous key (`NEWSLETTER_ENCRYPTION_KEY_OLD`).
    pub schluessel_alt: Option<crate::encryption::EncryptionKey>,
    /// Folder the assistant may import from (`NEWSLETTER_MCP_IMPORT_DIR`, a test hook; else `/import` if present).
    pub import_dir: Option<std::path::PathBuf>,
}

/// Settings of newsletter sending (the limits are stored per mail server in the database).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sending {
    /// Maximum number of attempts per recipient for temporary errors.
    pub max_attempts: u32,
    /// Interval between sending passes in milliseconds.
    pub poll_ms: u64,
}

/// Secrets that may also come from a file instead of a variable (`<NAME>_FILE`, e.g. a Swarm secret under
/// `/run/secrets/…`).
pub const GEHEIMNISSE: [&str; 4] = [
    "DATABASE_URL",
    "DB_PASSWORD",
    "NEWSLETTER_ENCRYPTION_KEY",
    "NEWSLETTER_ENCRYPTION_KEY_OLD",
];

/// Returns the value of `k` or the content of the file from `k_FILE` (without the trailing line end). Both at once is
/// ambiguous and an error.
pub fn geheimnis(get: &impl Fn(&str) -> Option<String>, k: &str) -> Result<Option<String>, String> {
    let gesetzt = |n: &str| get(n).filter(|v| !v.trim().is_empty());
    match (gesetzt(k), gesetzt(&format!("{k}_FILE"))) {
        (Some(_), Some(_)) => Err(format!(
            "{k} und {k}_FILE sind beide gesetzt; bitte nur eines"
        )),
        (Some(v), None) => Ok(Some(v)),
        (None, Some(pfad)) => std::fs::read_to_string(&pfad)
            .map(|v| Some(v.trim_end_matches(['\r', '\n']).to_string()))
            .map_err(|e| format!("{k}_FILE {pfad:?} nicht lesbar: {e}")),
        (None, None) => Ok(None),
    }
}

/// Connection from `DB_HOST`, `DB_PORT`, `DB_NAME`, `DB_USER` and `DB_PASSWORD` (Swarm: only the password is a secret).
/// Without `DB_HOST`, `DATABASE_URL` applies; with `DB_HOST` an additionally provided `DATABASE_URL` is ignored (on
/// rollback it keeps the previous image running).
fn url_aus_teilen(get: &impl Fn(&str) -> Option<String>) -> Result<Option<String>, String> {
    let wert = |k: &str| get(k).filter(|v| !v.trim().is_empty());
    let Some(host) = wert("DB_HOST") else {
        return Ok(None);
    };
    let passwort = wert("DB_PASSWORD").ok_or("DB_PASSWORD fehlt (oder DB_PASSWORD_FILE)")?;
    let kodiert = |s: &str| {
        s.bytes()
            .map(|b| match b {
                b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                    (b as char).to_string()
                }
                _ => format!("%{b:02X}"),
            })
            .collect::<String>()
    };
    let host = if host.contains(':') && !host.starts_with('[') {
        format!("[{host}]")
    } else {
        host
    };
    Ok(Some(format!(
        "mysql://{}:{}@{host}:{}/{}",
        kodiert(&wert("DB_USER").unwrap_or_else(|| "newsletter".into())),
        kodiert(&passwort),
        wert("DB_PORT").unwrap_or_else(|| "3306".into()),
        kodiert(&wert("DB_NAME").unwrap_or_else(|| "newsletter".into())),
    )))
}

/// Database connection for the subcommands that only need the database (`*_FILE` as everywhere).
pub fn datenbank_url(get: &impl Fn(&str) -> Option<String>) -> Result<String, String> {
    let passwort = geheimnis(get, "DB_PASSWORD")?;
    let teile = url_aus_teilen(&|k| {
        if k == "DB_PASSWORD" {
            passwort.clone()
        } else {
            get(k)
        }
    })?;
    match teile {
        Some(url) => Ok(url),
        None => geheimnis(get, "DATABASE_URL")?.ok_or_else(|| {
            "Datenbank fehlt: DB_HOST und DB_PASSWORD_FILE (oder DATABASE_URL)".into()
        }),
    }
}

impl Config {
    /// Reads the configuration from the environment variables of the process.
    pub fn from_env() -> Result<Self, String> {
        Self::from_lookup_mit_dateien(|k| std::env::var(k).ok())
    }

    /// Like [`Config::from_lookup`], but first resolves the [`GEHEIMNISSE`] via `*_FILE`.
    pub fn from_lookup_mit_dateien(get: impl Fn(&str) -> Option<String>) -> Result<Self, String> {
        let mut werte = std::collections::HashMap::new();
        for k in GEHEIMNISSE {
            if let Some(v) = geheimnis(&get, k)? {
                werte.insert(k, v);
            }
        }
        Self::from_lookup(|k| {
            if GEHEIMNISSE.contains(&k) {
                werte.get(k).cloned()
            } else {
                get(k)
            }
        })
    }

    /// Reads the configuration via a lookup function (for tests).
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

        // Required: with a fallback the program looks healthy while every link in a mail points to localhost.
        let public_url = need("NEWSLETTER_PUBLIC_URL")?
            .trim_end_matches('/')
            .to_string();
        match url::Url::parse(&public_url) {
            Ok(u) if matches!(u.scheme(), "http" | "https") && u.host_str().is_some() => {}
            _ => return Err(format!("NEWSLETTER_PUBLIC_URL ungültig: {public_url:?}")),
        }
        // Internal tuning knobs are fixed. Only the E2E build (feature `e2e`) reads them from the environment, so that
        // the tests run fast and check a fake instead of Turnstile; in the shipped program the default always applies.
        let fest = |k: &str, def: &str| {
            if cfg!(feature = "e2e") {
                val(k, def)
            } else {
                def.to_string()
            }
        };
        let num = |k: &str, def: u64, min: u64, max: u64| -> Result<u64, String> {
            let raw = fest(k, &def.to_string());
            match raw.trim().parse::<u64>() {
                Ok(n) if (min..=max).contains(&n) => Ok(n),
                _ => Err(format!(
                    "{k} ungültig (erwartet eine ganze Zahl von {min} bis {max}): {raw:?}"
                )),
            }
        };
        let sending = Sending {
            max_attempts: num("NEWSLETTER_SEND_MAX_ATTEMPTS", 4, 1, 20)? as u32,
            poll_ms: num("NEWSLETTER_SEND_POLL_MS", 5000, 50, 3_600_000)?,
        };
        let link_check_local = fest("NEWSLETTER_LINK_CHECK_LOCAL", "off").trim() == "on";
        let dns_server = match fest("NEWSLETTER_DNS_SERVER", "").trim() {
            "" => None,
            v => Some(
                v.parse()
                    .map_err(|e| format!("NEWSLETTER_DNS_SERVER invalid ({v:?}): {e}"))?,
            ),
        };
        let smtp_test_root = match fest("NEWSLETTER_SMTP_TEST_ROOT", "").trim() {
            "" => None,
            v => Some(
                std::fs::read(v).map_err(|e| format!("NEWSLETTER_SMTP_TEST_ROOT ({v:?}): {e}"))?,
            ),
        };
        let claude_api_url = match fest("NEWSLETTER_CLAUDE_API_URL", "").trim() {
            "" => None,
            v => Some(v.to_string()),
        };
        let claude_timeout_ms = match fest("NEWSLETTER_CLAUDE_TIMEOUT_MS", "").trim() {
            "" => None,
            v => Some(
                v.parse()
                    .map_err(|e| format!("NEWSLETTER_CLAUDE_TIMEOUT_MS invalid ({v:?}): {e}"))?,
            ),
        };
        let mailserver_intern = match fest("NEWSLETTER_MAILSERVER_INTERN", "aus").trim() {
            "an" => true,
            "aus" => false,
            v => {
                return Err(format!(
                    "NEWSLETTER_MAILSERVER_INTERN ungültig (erwartet an oder aus): {v:?}"
                ));
            }
        };
        let migrate_on_start = match val("NEWSLETTER_MIGRATE_ON_START", "an").trim() {
            "an" => true,
            "aus" => false,
            v => {
                return Err(format!(
                    "NEWSLETTER_MIGRATE_ON_START ungültig (erwartet an oder aus): {v:?}"
                ));
            }
        };
        let rp_id = get("NEWSLETTER_PASSKEY_RP_ID").filter(|v| !v.trim().is_empty());
        let rp_origin = get("NEWSLETTER_PASSKEY_ORIGIN").filter(|v| !v.trim().is_empty());
        let rp = crate::passkey::Rp::neu(
            &public_url,
            rp_id.as_deref(),
            rp_origin.as_deref(),
            "Newsletter",
        );
        let passkey = match rp {
            Ok(rp) => Some(rp),
            // Set explicitly but wrong: do not start.
            Err(e) if rp_id.is_some() || rp_origin.is_some() => return Err(e),
            Err(_) => None,
        };
        let gesetzt = |k: &str| get(k).filter(|v| !v.trim().is_empty());
        let database_url = match url_aus_teilen(&get)? {
            Some(url) => url,
            None => need("DATABASE_URL")?,
        };
        let schluessel = crate::encryption::EncryptionKey::from_text(&need("NEWSLETTER_ENCRYPTION_KEY").map_err(
            |_| {
                "NEWSLETTER_ENCRYPTION_KEY fehlt (oder NEWSLETTER_ENCRYPTION_KEY_FILE): Schlüssel für die Passwörter der \
                 Mailserver, erzeugen mit: openssl rand -base64 32"
                    .to_string()
            },
        )?)?;
        Ok(Config {
            listen: val("NEWSLETTER_LISTEN", "0.0.0.0:8080"),
            database_url,
            public_url,
            schluessel,
            sending,
            mailserver_intern,
            link_check_local,
            dns_server,
            smtp_test_root,
            claude_api_url,
            claude_timeout_ms,
            migrate_on_start,
            passkey,
            turnstile_url: fest(
                "NEWSLETTER_TURNSTILE_VERIFY_URL",
                crate::website::TURNSTILE_URL,
            ),
            schluessel_alt: gesetzt("NEWSLETTER_ENCRYPTION_KEY_OLD")
                .map(|k| crate::encryption::EncryptionKey::from_text(&k))
                .transpose()
                .map_err(|e| format!("NEWSLETTER_ENCRYPTION_KEY_OLD: {e}"))?,
            import_dir: gesetzt("NEWSLETTER_MCP_IMPORT_DIR")
                .map(Into::into)
                .or_else(|| {
                    let fixed = std::path::PathBuf::from("/import");
                    fixed.is_dir().then_some(fixed)
                }),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    /// Rule set SECRETS: secrets as Swarm secrets via `*_FILE`.
    #[test]
    fn geheimnisse_aus_dateien() {
        let dir = std::env::temp_dir().join(format!("nl-cfg-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let db = dir.join("db");
        let key = dir.join("key");
        std::fs::write(&db, "mysql://u:p@db:3306/nl\n").unwrap();
        std::fs::write(&key, "MDEyMzQ1Njc4OWFiY2RlZjAxMjM0NTY3ODlhYmNkZWY=\n").unwrap();
        let m: HashMap<String, String> = [
            ("DATABASE_URL_FILE", db.to_str().unwrap()),
            ("NEWSLETTER_ENCRYPTION_KEY_FILE", key.to_str().unwrap()),
            ("NEWSLETTER_PUBLIC_URL", "http://localhost:8080"),
        ]
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
        let c = Config::from_lookup_mit_dateien(|k| m.get(k).cloned()).unwrap();
        assert_eq!(c.database_url, "mysql://u:p@db:3306/nl");

        // Both at once is ambiguous, a missing file a clear error.
        let mut beide = m.clone();
        beide.insert("DATABASE_URL".into(), "mysql://x@y/z".into());
        let e = Config::from_lookup_mit_dateien(|k| beide.get(k).cloned()).unwrap_err();
        assert!(
            e.contains("DATABASE_URL") && e.contains("DATABASE_URL_FILE"),
            "{e}"
        );
        let mut weg = m.clone();
        weg.insert(
            "NEWSLETTER_ENCRYPTION_KEY_FILE".into(),
            dir.join("fehlt").to_str().unwrap().into(),
        );
        let e = Config::from_lookup_mit_dateien(|k| weg.get(k).cloned()).unwrap_err();
        assert!(e.contains("NEWSLETTER_ENCRYPTION_KEY_FILE"), "{e}");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    fn load(pairs: &[(&str, &str)]) -> Result<Config, String> {
        let m: HashMap<String, String> = pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        Config::from_lookup(|k| m.get(k).cloned())
    }

    const MIN: [(&str, &str); 3] = [
        ("DATABASE_URL", "mysql://u:p@127.0.0.1:3306/nl"),
        ("NEWSLETTER_PUBLIC_URL", "http://localhost:8080"),
        (
            "NEWSLETTER_ENCRYPTION_KEY",
            "MDEyMzQ1Njc4OWFiY2RlZjAxMjM0NTY3ODlhYmNkZWY=",
        ),
    ];

    #[test]
    fn schluessel_ist_pflicht_und_wird_geprueft() {
        let e = load(&MIN[..2]).unwrap_err();
        assert!(
            e.contains("NEWSLETTER_ENCRYPTION_KEY") && e.contains("openssl rand -base64 32"),
            "{e}"
        );
        let mut p = MIN[..2].to_vec();
        p.push(("NEWSLETTER_ENCRYPTION_KEY", "zu-kurz"));
        let e = load(&p).unwrap_err();
        assert!(e.contains("NEWSLETTER_ENCRYPTION_KEY"), "{e}");
        let mut p = MIN.to_vec();
        p.push(("NEWSLETTER_ENCRYPTION_KEY_OLD", "zu-kurz"));
        let e = load(&p).unwrap_err();
        assert!(e.contains("NEWSLETTER_ENCRYPTION_KEY_OLD"), "{e}");
        let mut p = MIN.to_vec();
        p.push((
            "NEWSLETTER_ENCRYPTION_KEY_OLD",
            "QUJDREVGR0hJSktMTU5PUFFSU1RVVldYWVowMTIzNDU=",
        ));
        assert!(load(&p).unwrap().schluessel_alt.is_some());
    }

    #[test]
    fn import_dir_comes_from_config() {
        let mut p = MIN.to_vec();
        p.push(("NEWSLETTER_MCP_IMPORT_DIR", "/srv/import"));
        assert_eq!(load(&p).unwrap().import_dir, Some("/srv/import".into()));
    }

    #[test]
    fn missing_public_url_is_an_error() {
        let without: Vec<_> = MIN
            .iter()
            .copied()
            .filter(|(k, _)| *k != "NEWSLETTER_PUBLIC_URL")
            .collect();
        let e = load(&without).unwrap_err();
        assert!(e.contains("NEWSLETTER_PUBLIC_URL fehlt"), "{e}");
    }

    #[test]
    fn standardwerte() {
        let c = load(&MIN).unwrap();
        assert_eq!(c.listen, "0.0.0.0:8080");
        assert_eq!(c.database_url, "mysql://u:p@127.0.0.1:3306/nl");
        assert_eq!(c.public_url, "http://localhost:8080");
        assert_eq!((c.sending.max_attempts, c.sending.poll_ms), (4, 5000));
    }

    #[test]
    fn werte_aus_der_umgebung() {
        let c = load(&[
            ("DATABASE_URL", "mysql://x@db/nl"),
            ("NEWSLETTER_LISTEN", "127.0.0.1:9000"),
            ("NEWSLETTER_PUBLIC_URL", "https://news.example.test/"),
            (
                "NEWSLETTER_ENCRYPTION_KEY",
                "MDEyMzQ1Njc4OWFiY2RlZjAxMjM0NTY3ODlhYmNkZWY=",
            ),
        ])
        .unwrap();
        assert_eq!(c.listen, "127.0.0.1:9000");
        assert_eq!(c.public_url, "https://news.example.test");
    }

    /// Internal tuning knobs are fixed; the environment does not change them (only the test hook of the E2E build).
    #[cfg(not(feature = "e2e"))]
    #[test]
    fn interne_werte_gelten_nicht_aus_der_umgebung() {
        let mut p = MIN.to_vec();
        p.extend([
            ("NEWSLETTER_SEND_MAX_ATTEMPTS", "2"),
            ("NEWSLETTER_SEND_POLL_MS", "200"),
            ("NEWSLETTER_TURNSTILE_VERIFY_URL", "http://x.example.test/v"),
        ]);
        let c = load(&p).unwrap();
        assert_eq!((c.sending.max_attempts, c.sending.poll_ms), (4, 5000));
        assert_eq!(c.turnstile_url, crate::website::TURNSTILE_URL);
    }

    /// With the test hook (only in the E2E build) the values can be set.
    #[cfg(feature = "e2e")]
    #[test]
    fn testhaken_setzt_interne_werte() {
        let mut p = MIN.to_vec();
        p.extend([
            ("NEWSLETTER_SEND_MAX_ATTEMPTS", "2"),
            ("NEWSLETTER_SEND_POLL_MS", "200"),
        ]);
        let c = load(&p).unwrap();
        assert_eq!((c.sending.max_attempts, c.sending.poll_ms), (2, 200));
        for (k, val) in [
            ("NEWSLETTER_SEND_MAX_ATTEMPTS", "0"),
            ("NEWSLETTER_SEND_POLL_MS", "10"),
        ] {
            let mut p = MIN.to_vec();
            p.push((k, val));
            assert!(load(&p).expect_err(k).contains(k));
        }
    }

    #[test]
    fn pflichtwerte_fehlen() {
        let e = load(&[("NEWSLETTER_PUBLIC_URL", "http://localhost:8080")]).unwrap_err();
        assert!(e.contains("DATABASE_URL"), "{e}");
        let e = load(&[
            ("NEWSLETTER_PUBLIC_URL", "http://localhost:8080"),
            ("DATABASE_URL", "mysql://x@db/nl"),
        ])
        .unwrap_err();
        assert!(e.contains("NEWSLETTER_ENCRYPTION_KEY"), "{e}");
    }

    #[test]
    fn ungueltige_werte() {
        for (k, v) in [
            ("NEWSLETTER_PUBLIC_URL", "ftp://x.example.test"),
            ("NEWSLETTER_PUBLIC_URL", "keine-adresse"),
        ] {
            let mut p = MIN.to_vec();
            p.retain(|(pk, _)| *pk != k);
            p.push((k, v));
            let e = load(&p).expect_err(&format!("{k}={v} akzeptiert"));
            assert!(e.contains(k), "{e}");
        }
    }
}
