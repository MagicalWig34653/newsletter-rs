//! Konfiguration aus Umgebungsvariablen.

/// Verschlüsselung zum SMTP-Server (`SMTP_TLS`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SmtpTls {
    /// STARTTLS ist Pflicht; ohne TLS gehen weder Zugangsdaten noch Mails raus (Standard).
    Required,
    /// TLS von Anfang an (implizites TLS, Port 465; Standard bei diesem Port).
    Wrapper,
    /// Klartext, nur ausdrücklich und nur ohne Zugangsdaten (z. B. Mailpit zum Testen).
    None,
}

/// Texte der Anmeldeseite und der Willkommens-Mail; jeder Einsatz liefert seine eigenen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Texts {
    /// Überschrift der Anmeldeseite.
    pub heading: String,
    /// Einleitungssatz der Anmeldeseite.
    pub intro: String,
    /// Beschriftung des Anmeldeknopfs.
    pub button: String,
    /// Worüber der Newsletter informiert („… unseren Newsletter mit {topic}.“); leer: ohne Zusatz.
    pub topic: String,
}

impl Default for Texts {
    fn default() -> Self {
        Texts {
            heading: "Newsletter".into(),
            intro: "Möchten Sie Neuigkeiten von uns per E-Mail erhalten? Dann tragen Sie sich hier ein."
                .into(),
            button: "Anmelden".into(),
            topic: String::new(),
        }
    }
}

/// Höchstlänge der Texte in Zeichen.
pub const MAX_TEXT: usize = 200;
/// Höchstlänge der Knopfbeschriftung in Zeichen.
pub const MAX_BUTTON: usize = 40;

/// Gesamte Konfiguration des Programms.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    pub listen: String,
    pub database_url: String,
    /// Öffentliche Basisadresse für Links in Mails, ohne abschließenden Schrägstrich.
    pub public_url: String,
    pub consent_version: String,
    /// Akzentfarbe als `#rrggbb`.
    pub accent_color: String,
    /// Proxys, deren `X-Forwarded-For` zählt; leer = keinem Header trauen.
    pub trusted_proxies: crate::proxy::TrustedProxies,
    pub texts: Texts,
    /// Schlüssel für die Passwörter der Mailserver (`NEWSLETTER_ENCRYPTION_KEY`, Pflicht).
    pub schluessel: crate::schluessel::Schluessel,
    /// Bisherige Werte `SMTP_*`, `NEWSLETTER_SENDER_NAME`, `NEWSLETTER_SEND_PER_*`: nur noch Quelle der einmaligen
    /// Übernahme als erster Mailserver ([`crate::mailserver::env_uebernehmen`]); `None`, wenn `SMTP_FROM` fehlt.
    pub env_mailserver: Option<crate::mailserver::Eingabe>,
    pub sending: Sending,
    /// Öffentlicher MCP-Endpunkt `/mcp` mit OAuth (`NEWSLETTER_MCP_HTTP=an`).
    pub mcp_http: bool,
    /// Migrationen beim Start einspielen (`NEWSLETTER_MIGRATE_ON_START`, Standard `an`). Im Swarm `aus`:
    /// dort läuft `newsletter migrate` als Einmal-Job vor dem Ausrollen.
    pub migrate_on_start: bool,
    /// Passkeys (einziger Anmeldeweg); `None`, wenn die öffentliche Adresse keine RP-ID hergibt
    /// (IP-Adresse oder http außerhalb von localhost) und nichts Abweichendes eingetragen ist.
    pub passkey: Option<crate::passkey::Rp>,
    /// Anmeldung über den Server der Website (`NEWSLETTER_WEBSITE_KEY` und `NEWSLETTER_TURNSTILE_SECRET`);
    /// `None` = aus.
    pub website: Option<crate::website::Zugang>,
    /// Wo Turnstile-Antworten geprüft werden (`NEWSLETTER_TURNSTILE_VERIFY_URL`, für Tests).
    pub turnstile_url: String,
    /// Erlaubt Mailserver-Ziele im eigenen Rechner und in privaten Netzen (`NEWSLETTER_MAILSERVER_INTERN=an`).
    /// Testhaken: nur der E2E-Bau (Feature `e2e`) liest ihn; im ausgelieferten Programm ist er immer aus.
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
    /// Nur während eines Schlüsselwechsels: der bisherige Schlüssel (`NEWSLETTER_ENCRYPTION_KEY_OLD`).
    pub schluessel_alt: Option<crate::schluessel::Schluessel>,
    /// `NEWSLETTER_REPORT_TO`, `NEWSLETTER_MCP_TEST_ADDRESSES` and `NEWSLETTER_FOTO_QUELLEN`: only the source of the
    /// one-time takeover into the database; afterwards the admin UI applies.
    pub report_to: Vec<String>,
    pub test_addresses: Vec<String>,
    pub photo_sources: Vec<String>,
    /// Folder the assistant may import from (`NEWSLETTER_MCP_IMPORT_DIR`, a test hook; else `/import` if present).
    pub import_dir: Option<std::path::PathBuf>,
    /// Variables of [`OUTDATED_VARIABLES`] that are still set.
    pub outdated_variables: Vec<&'static str>,
}

/// Values that used to come from the environment and are now kept in the admin UI: the log says so for every one
/// that is still set (never a silent override).
const OUTDATED_VARIABLES: &[&str] = &[
    "NEWSLETTER_SIGNUP_HEADING",
    "NEWSLETTER_SIGNUP_INTRO",
    "NEWSLETTER_SIGNUP_BUTTON",
    "NEWSLETTER_TOPIC",
    "NEWSLETTER_ACCENT_COLOR",
    "NEWSLETTER_CONSENT_VERSION",
    "NEWSLETTER_REPORT_TO",
    "NEWSLETTER_MCP_TEST_ADDRESSES",
    "NEWSLETTER_MCP_HTTP",
    "NEWSLETTER_FOTO_QUELLEN",
    "NEWSLETTER_TRUSTED_PROXIES",
];

/// Einstellungen des Newsletter-Versands (die Grenzen stehen je Mailserver in der Datenbank).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sending {
    /// Höchstzahl der Versuche je Empfänger bei vorübergehenden Fehlern.
    pub max_attempts: u32,
    /// Abstand der Versanddurchläufe in Millisekunden.
    pub poll_ms: u64,
}

/// Geheimnisse, die statt als Variable auch aus einer Datei kommen dürfen (`<NAME>_FILE`, z. B. ein
/// Swarm-Secret unter `/run/secrets/…`).
pub const GEHEIMNISSE: [&str; 7] = [
    "DATABASE_URL",
    "DB_PASSWORD",
    "SMTP_PASS",
    "NEWSLETTER_ENCRYPTION_KEY",
    "NEWSLETTER_ENCRYPTION_KEY_OLD",
    "NEWSLETTER_WEBSITE_KEY",
    "NEWSLETTER_TURNSTILE_SECRET",
];

/// Liefert den Wert von `k` oder den Inhalt der Datei aus `k_FILE` (ohne Zeilenende am Schluss).
/// Beides zugleich ist mehrdeutig und ein Fehler.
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

/// Verbindung aus `DB_HOST`, `DB_PORT`, `DB_NAME`, `DB_USER` und `DB_PASSWORD` (Swarm: nur das Passwort ist ein
/// Secret). Ohne `DB_HOST` gilt `DATABASE_URL`; mit `DB_HOST` bleibt eine zusätzlich eingebundene `DATABASE_URL`
/// unbeachtet (sie hält beim Rückweg das Abbild von davor am Laufen).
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

/// Datenbank-Verbindung für die Unterkommandos, die nur die Datenbank brauchen (`*_FILE` wie überall).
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
    /// Liest die Konfiguration aus den Umgebungsvariablen des Prozesses.
    pub fn from_env() -> Result<Self, String> {
        Self::from_lookup_mit_dateien(|k| std::env::var(k).ok())
    }

    /// Wie [`Config::from_lookup`], löst aber vorher die [`GEHEIMNISSE`] über `*_FILE` auf.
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

        // Required: with a fallback the program looks healthy while every link in a mail points to localhost.
        let public_url = need("NEWSLETTER_PUBLIC_URL")?
            .trim_end_matches('/')
            .to_string();
        match url::Url::parse(&public_url) {
            Ok(u) if matches!(u.scheme(), "http" | "https") && u.host_str().is_some() => {}
            _ => return Err(format!("NEWSLETTER_PUBLIC_URL ungültig: {public_url:?}")),
        }
        let accent = val("NEWSLETTER_ACCENT_COLOR", "#0054a3").to_ascii_lowercase();
        if crate::theme::parse_hex(&accent).is_none() {
            return Err(format!(
                "NEWSLETTER_ACCENT_COLOR ungültig (erwartet #rrggbb): {accent:?}"
            ));
        }
        let text = |k: &str, def: &str, max: usize| -> Result<String, String> {
            let v = val(k, def).trim().to_string();
            if v.chars().any(char::is_control) {
                return Err(format!("{k} enthält Steuerzeichen oder Zeilenumbrüche"));
            }
            if v.chars().count() > max {
                return Err(format!("{k} ist länger als {max} Zeichen"));
            }
            Ok(v)
        };
        let d = Texts::default();
        let texts = Texts {
            heading: text("NEWSLETTER_SIGNUP_HEADING", &d.heading, MAX_TEXT)?,
            intro: text("NEWSLETTER_SIGNUP_INTRO", &d.intro, MAX_TEXT)?,
            button: text("NEWSLETTER_SIGNUP_BUTTON", &d.button, MAX_BUTTON)?,
            topic: text("NEWSLETTER_TOPIC", &d.topic, MAX_TEXT)?,
        };
        // Interne Stellschrauben sind fest. Nur der E2E-Bau (Feature `e2e`) liest sie aus der Umgebung, damit die
        // Tests schnell laufen und eine Attrappe statt Turnstile prüfen; im ausgelieferten Programm gilt immer der Standard.
        let fest = |k: &str, def: &str| {
            if cfg!(feature = "e2e") {
                val(k, def)
            } else {
                def.to_string()
            }
        };
        let num = |k: &str, def: u64, min: u64, max: u64| -> Result<u64, String> {
            let raw = if matches!(
                k,
                "NEWSLETTER_SEND_MAX_ATTEMPTS" | "NEWSLETTER_SEND_POLL_MS"
            ) {
                fest(k, &def.to_string())
            } else {
                val(k, &def.to_string())
            };
            match raw.trim().parse::<u64>() {
                Ok(n) if (min..=max).contains(&n) => Ok(n),
                _ => Err(format!(
                    "{k} ungültig (erwartet eine ganze Zahl von {min} bis {max}): {raw:?}"
                )),
            }
        };
        let limit = |k: &str, def: u64| num(k, def, 0, 1_000_000).map(|n| n as u32);
        let sending = Sending {
            max_attempts: num("NEWSLETTER_SEND_MAX_ATTEMPTS", 4, 1, 20)? as u32,
            poll_ms: num("NEWSLETTER_SEND_POLL_MS", 5000, 50, 3_600_000)?,
        };
        if get("NEWSLETTER_TRUST_PROXY").is_some() {
            return Err("NEWSLETTER_TRUST_PROXY gibt es nicht mehr; bitte stattdessen NEWSLETTER_TRUSTED_PROXIES \
                        mit den Adressen oder Netzen der eigenen Proxys setzen (z. B. 10.0.0.0/8)"
                .into());
        }
        let trusted_proxies = crate::proxy::TrustedProxies::parse(
            &get("NEWSLETTER_TRUSTED_PROXIES").unwrap_or_default(),
        )?;
        let mcp_http = match val("NEWSLETTER_MCP_HTTP", "aus").trim() {
            "an" => true,
            "aus" => false,
            v => {
                return Err(format!(
                    "NEWSLETTER_MCP_HTTP ungültig (erwartet an oder aus): {v:?}"
                ));
            }
        };
        if mcp_http {
            // Tokens und Passwörter gehen über diese Adresse: nur https, http nur auf der eigenen Maschine.
            let u = url::Url::parse(&public_url).expect("oben geprüft");
            let lokal = matches!(
                u.host(),
                Some(url::Host::Domain("localhost"))
                    | Some(url::Host::Ipv4(std::net::Ipv4Addr::LOCALHOST))
                    | Some(url::Host::Ipv6(std::net::Ipv6Addr::LOCALHOST))
            );
            if u.scheme() != "https" && !lokal {
                return Err(format!(
                    "NEWSLETTER_MCP_HTTP=an braucht eine https-Adresse in NEWSLETTER_PUBLIC_URL: {public_url:?}"
                ));
            }
            if u.path() != "/" || u.query().is_some() {
                return Err(format!(
                    "NEWSLETTER_MCP_HTTP=an braucht NEWSLETTER_PUBLIC_URL ohne Pfad: {public_url:?}"
                ));
            }
        }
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
            // Ausdrücklich eingetragen, aber falsch: nicht starten.
            Err(e) if rp_id.is_some() || rp_origin.is_some() => return Err(e),
            Err(_) => None,
        };
        let gesetzt = |k: &str| get(k).filter(|v| !v.trim().is_empty());
        let website = match (
            gesetzt("NEWSLETTER_WEBSITE_KEY"),
            gesetzt("NEWSLETTER_TURNSTILE_SECRET"),
        ) {
            (None, None) => None,
            (Some(_), None) => {
                return Err(
                    "NEWSLETTER_WEBSITE_KEY braucht auch NEWSLETTER_TURNSTILE_SECRET".into(),
                );
            }
            (None, Some(_)) => {
                return Err(
                    "NEWSLETTER_TURNSTILE_SECRET braucht auch NEWSLETTER_WEBSITE_KEY".into(),
                );
            }
            (Some(k), Some(t)) => {
                if k.chars().count() < crate::website::MIN_SCHLUESSEL {
                    return Err(format!(
                        "NEWSLETTER_WEBSITE_KEY ist zu kurz (mindestens {} Zeichen)",
                        crate::website::MIN_SCHLUESSEL
                    ));
                }
                Some(crate::website::Zugang {
                    schluessel: k,
                    turnstile_secret: t,
                    turnstile_url: fest(
                        "NEWSLETTER_TURNSTILE_VERIFY_URL",
                        crate::website::TURNSTILE_URL,
                    ),
                })
            }
        };
        let database_url = match url_aus_teilen(&get)? {
            Some(url) => url,
            None => need("DATABASE_URL")?,
        };
        let schluessel = crate::schluessel::Schluessel::aus_text(&need("NEWSLETTER_ENCRYPTION_KEY").map_err(
            |_| {
                "NEWSLETTER_ENCRYPTION_KEY fehlt (oder NEWSLETTER_ENCRYPTION_KEY_FILE): Schlüssel für die Passwörter der \
                 Mailserver, erzeugen mit: openssl rand -base64 32"
                    .to_string()
            },
        )?)?;
        let env_mailserver = env_mailserver(&get, &val, &limit)?;
        Ok(Config {
            listen: val("NEWSLETTER_LISTEN", "0.0.0.0:8080"),
            database_url,
            public_url,
            consent_version: val(
                "NEWSLETTER_CONSENT_VERSION",
                crate::newsletter::STANDARD_EINWILLIGUNG,
            ),
            accent_color: accent,
            trusted_proxies,
            texts,
            schluessel,
            env_mailserver,
            sending,
            mcp_http,
            mailserver_intern,
            link_check_local,
            dns_server,
            smtp_test_root,
            claude_api_url,
            claude_timeout_ms,
            migrate_on_start,
            passkey,
            website,
            turnstile_url: fest(
                "NEWSLETTER_TURNSTILE_VERIFY_URL",
                crate::website::TURNSTILE_URL,
            ),
            schluessel_alt: gesetzt("NEWSLETTER_ENCRYPTION_KEY_OLD")
                .map(|k| crate::schluessel::Schluessel::aus_text(&k))
                .transpose()
                .map_err(|e| format!("NEWSLETTER_ENCRYPTION_KEY_OLD: {e}"))?,
            report_to: crate::mcp::adressliste(&val("NEWSLETTER_REPORT_TO", "")),
            test_addresses: crate::mcp::adressliste(&val("NEWSLETTER_MCP_TEST_ADDRESSES", "")),
            photo_sources: crate::media::sources(&val("NEWSLETTER_FOTO_QUELLEN", ""))?,
            import_dir: gesetzt("NEWSLETTER_MCP_IMPORT_DIR")
                .map(Into::into)
                .or_else(|| {
                    let fixed = std::path::PathBuf::from("/import");
                    fixed.is_dir().then_some(fixed)
                }),
            outdated_variables: OUTDATED_VARIABLES
                .iter()
                .copied()
                .filter(|k| gesetzt(k).is_some())
                .collect(),
        })
    }
}

/// Die bisherigen Werte des Postausgangs als Eingabe für den ersten Mailserver; geprüft wie früher beim Start,
/// damit eine falsche alte `.env` nicht still einen kaputten Mailserver anlegt. `None` ohne `SMTP_FROM`.
fn env_mailserver(
    get: &impl Fn(&str) -> Option<String>,
    val: &impl Fn(&str, &str) -> String,
    limit: &impl Fn(&str, u64) -> Result<u32, String>,
) -> Result<Option<crate::mailserver::Eingabe>, String> {
    let Some(from) = get("SMTP_FROM").filter(|v| !v.trim().is_empty()) else {
        return Ok(None);
    };
    if from.parse::<lettre::Address>().is_err() {
        return Err(format!("SMTP_FROM ist keine gültige Adresse: {from:?}"));
    }
    let port_raw = val("SMTP_PORT", "25");
    let port = match port_raw.parse::<u16>() {
        Ok(p) if p > 0 => p,
        _ => return Err(format!("SMTP_PORT ungültig: {port_raw:?}")),
    };
    let user = get("SMTP_USER").unwrap_or_default();
    let tls_raw = val("SMTP_TLS", if port == 465 { "wrapper" } else { "required" });
    let tls = match tls_raw.trim().to_ascii_lowercase().as_str() {
        "required" => "required",
        "wrapper" => "wrapper",
        "none" if user.is_empty() => "none",
        "none" => {
            return Err("SMTP_TLS=none ist mit SMTP_USER nicht erlaubt: Zugangsdaten gingen im \
                        Klartext über das Netz; bitte required (STARTTLS) oder wrapper (Port 465) setzen"
                .into());
        }
        _ => {
            return Err(format!(
                "SMTP_TLS ungültig (erwartet required, wrapper oder none): {tls_raw:?}"
            ));
        }
    };
    let name = val("NEWSLETTER_SENDER_NAME", "Newsletter");
    if name.chars().any(char::is_control) {
        return Err("NEWSLETTER_SENDER_NAME enthält Steuerzeichen".into());
    }
    let host = val("SMTP_HOST", "localhost");
    Ok(Some(crate::mailserver::Eingabe {
        bezeichnung: host.clone(),
        host,
        port: port.into(),
        tls: tls.into(),
        benutzer: user,
        passwort: get("SMTP_PASS").filter(|p| !p.is_empty()),
        absender_name: name,
        absender_adresse: from,
        antwort_an: String::new(),
        pro_minute: limit("NEWSLETTER_SEND_PER_MINUTE", 10)?,
        pro_stunde: limit("NEWSLETTER_SEND_PER_HOUR", 60)?,
        pro_tag: limit("NEWSLETTER_SEND_PER_DAY", 500)?,
        standard: true,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::proxy::TrustedProxies;
    use std::collections::HashMap;

    /// Regelwerk SECRETS: Geheimnisse als Swarm-Secrets über `*_FILE`.
    #[test]
    fn geheimnisse_aus_dateien() {
        let dir = std::env::temp_dir().join(format!("nl-cfg-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let db = dir.join("db");
        let pw = dir.join("pw");
        std::fs::write(&db, "mysql://u:p@db:3306/nl\n").unwrap();
        std::fs::write(&pw, "geheim\n").unwrap();
        let m: HashMap<String, String> = [
            ("DATABASE_URL_FILE", db.to_str().unwrap()),
            ("SMTP_PASS_FILE", pw.to_str().unwrap()),
            ("SMTP_USER", "u"),
            ("NEWSLETTER_PUBLIC_URL", "http://localhost:8080"),
            ("SMTP_FROM", "newsletter@example.test"),
            (
                "NEWSLETTER_ENCRYPTION_KEY",
                "MDEyMzQ1Njc4OWFiY2RlZjAxMjM0NTY3ODlhYmNkZWY=",
            ),
        ]
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
        let c = Config::from_lookup_mit_dateien(|k| m.get(k).cloned()).unwrap();
        assert_eq!(c.database_url, "mysql://u:p@db:3306/nl");
        assert_eq!(
            c.env_mailserver.unwrap().passwort.as_deref(),
            Some("geheim")
        );

        // Beides zugleich ist mehrdeutig, eine fehlende Datei ein klarer Fehler.
        let mut beide = m.clone();
        beide.insert("DATABASE_URL".into(), "mysql://x@y/z".into());
        let e = Config::from_lookup_mit_dateien(|k| beide.get(k).cloned()).unwrap_err();
        assert!(
            e.contains("DATABASE_URL") && e.contains("DATABASE_URL_FILE"),
            "{e}"
        );
        let mut weg = m.clone();
        weg.insert(
            "SMTP_PASS_FILE".into(),
            dir.join("fehlt").to_str().unwrap().into(),
        );
        let e = Config::from_lookup_mit_dateien(|k| weg.get(k).cloned()).unwrap_err();
        assert!(e.contains("SMTP_PASS_FILE"), "{e}");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    fn load(pairs: &[(&str, &str)]) -> Result<Config, String> {
        let m: HashMap<String, String> = pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        Config::from_lookup(|k| m.get(k).cloned())
    }

    const MIN: [(&str, &str); 4] = [
        ("DATABASE_URL", "mysql://u:p@127.0.0.1:3306/nl"),
        ("NEWSLETTER_PUBLIC_URL", "http://localhost:8080"),
        ("SMTP_FROM", "newsletter@example.test"),
        (
            "NEWSLETTER_ENCRYPTION_KEY",
            "MDEyMzQ1Njc4OWFiY2RlZjAxMjM0NTY3ODlhYmNkZWY=",
        ),
    ];

    fn ms(c: Config) -> crate::mailserver::Eingabe {
        c.env_mailserver.expect("SMTP_FROM gesetzt")
    }

    /// Ohne SMTP_FROM gibt es nichts zu übernehmen; SMTP_* ist keine Pflicht mehr.
    #[test]
    fn smtp_nur_noch_quelle_der_uebernahme() {
        let c = load(&[
            ("DATABASE_URL", "mysql://x@db/nl"),
            ("NEWSLETTER_PUBLIC_URL", "http://localhost:8080"),
            (
                "NEWSLETTER_ENCRYPTION_KEY",
                "MDEyMzQ1Njc4OWFiY2RlZjAxMjM0NTY3ODlhYmNkZWY=",
            ),
        ])
        .unwrap();
        assert!(c.env_mailserver.is_none());
        let e = ms(load(&MIN).unwrap());
        assert!(e.standard);
        assert_eq!(e.absender_name, "Newsletter");
    }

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
        assert!(
            !format!("{:?}", load(&MIN).unwrap())
                .contains("MDEyMzQ1Njc4OWFiY2RlZjAxMjM0NTY3ODlhYmNkZWY=")
        );
    }

    /// F4 (Audit 03.12.): TLS ist Standard; Klartext nur ausdrücklich und ohne Zugangsdaten.
    /// Card 3797971C: no silent fallback to localhost for the links in mails.
    /// K11 (card B30C77D5): these variables are read here, not past the configuration.
    #[test]
    fn report_test_photo_and_import_settings_come_from_config() {
        let mut p = MIN.to_vec();
        p.push(("NEWSLETTER_REPORT_TO", "report@example.test"));
        p.push((
            "NEWSLETTER_MCP_TEST_ADDRESSES",
            "a@example.test, b@example.test",
        ));
        p.push(("NEWSLETTER_FOTO_QUELLEN", "https://chat.example.test/path"));
        p.push(("NEWSLETTER_MCP_IMPORT_DIR", "/srv/import"));
        let c = load(&p).unwrap();
        assert_eq!(c.report_to, ["report@example.test"]);
        assert_eq!(c.test_addresses, ["a@example.test", "b@example.test"]);
        assert_eq!(c.photo_sources, ["https://chat.example.test"]);
        assert_eq!(c.import_dir, Some("/srv/import".into()));
        assert!(c.outdated_variables.contains(&"NEWSLETTER_REPORT_TO"));
        let c = load(&MIN).unwrap();
        assert!(
            c.report_to.is_empty() && c.photo_sources.is_empty() && c.outdated_variables.is_empty()
        );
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
    fn mcp_http_nur_mit_https_und_ohne_pfad() {
        let mit = |url: &str, wert: &str| {
            let mut p = MIN.to_vec();
            p.push(("NEWSLETTER_PUBLIC_URL", url));
            p.push(("NEWSLETTER_MCP_HTTP", wert));
            load(&p)
        };
        assert!(!load(&MIN).unwrap().mcp_http);
        assert!(mit("https://news.example.test", "an").unwrap().mcp_http);
        assert!(mit("https://news.example.test/", "an").unwrap().mcp_http);
        assert!(mit("http://localhost:8080", "an").unwrap().mcp_http);
        assert!(!mit("http://news.example.test", "aus").unwrap().mcp_http);
        let e = mit("http://news.example.test", "an").unwrap_err();
        assert!(e.contains("https"), "{e}");
        let e = mit("https://example.test/news", "an").unwrap_err();
        assert!(e.contains("ohne Pfad"), "{e}");
        let e = mit("https://news.example.test", "ja").unwrap_err();
        assert!(e.contains("NEWSLETTER_MCP_HTTP"), "{e}");
    }

    #[test]
    fn smtp_tls() {
        assert_eq!(ms(load(&MIN).unwrap()).tls, "required");
        let mit = |extra: &[(&'static str, &'static str)]| {
            let mut v = MIN.to_vec();
            v.extend_from_slice(extra);
            load(&v)
        };
        assert_eq!(ms(mit(&[("SMTP_PORT", "465")]).unwrap()).tls, "wrapper");
        assert_eq!(ms(mit(&[("SMTP_PORT", "587")]).unwrap()).tls, "required");
        assert_eq!(ms(mit(&[("SMTP_TLS", "wrapper")]).unwrap()).tls, "wrapper");
        assert_eq!(
            ms(mit(&[("SMTP_TLS", "REQUIRED")]).unwrap()).tls,
            "required"
        );
        assert_eq!(ms(mit(&[("SMTP_TLS", "none")]).unwrap()).tls, "none");
        let e = mit(&[
            ("SMTP_TLS", "none"),
            ("SMTP_USER", "nutzer"),
            ("SMTP_PASS", "geheim"),
        ])
        .unwrap_err();
        assert!(e.contains("SMTP_TLS") && e.contains("SMTP_USER"), "{e}");
        assert!(!e.contains("geheim"), "{e}");
        let e = mit(&[("SMTP_TLS", "opportunistic")]).unwrap_err();
        assert!(e.contains("SMTP_TLS"), "{e}");
    }

    #[test]
    fn standardwerte() {
        let c = load(&MIN).unwrap();
        assert_eq!(c.listen, "0.0.0.0:8080");
        assert_eq!(c.database_url, "mysql://u:p@127.0.0.1:3306/nl");
        assert_eq!(c.public_url, "http://localhost:8080");
        assert_eq!(c.consent_version, "2026-12");
        assert_eq!(c.accent_color, "#0054a3");
        assert_eq!(c.trusted_proxies, TrustedProxies::default());
        let m = ms(c);
        assert_eq!(m.host, "localhost");
        assert_eq!(m.port, 25);
        assert_eq!(m.absender_adresse, "newsletter@example.test");
        assert_eq!(m.benutzer, "");
        assert_eq!((m.pro_minute, m.pro_stunde, m.pro_tag), (10, 60, 500));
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
            ("NEWSLETTER_TRUSTED_PROXIES", "10.0.0.0/8, ::1"),
            ("SMTP_HOST", "mail.example.test"),
            ("SMTP_PORT", "587"),
            ("SMTP_USER", "nutzer"),
            ("SMTP_PASS", "geheim"),
            ("SMTP_FROM", "info@example.test"),
            (
                "NEWSLETTER_ENCRYPTION_KEY",
                "MDEyMzQ1Njc4OWFiY2RlZjAxMjM0NTY3ODlhYmNkZWY=",
            ),
        ])
        .unwrap();
        assert_eq!(c.listen, "127.0.0.1:9000");
        assert_eq!(c.public_url, "https://news.example.test");
        assert_eq!(c.consent_version, "2027-01");
        assert_eq!(c.accent_color, "#aa3300");
        assert_eq!(
            c.trusted_proxies,
            TrustedProxies::parse("10.0.0.0/8,::1").unwrap()
        );
        assert!(
            !format!("{c:?}").contains("geheim"),
            "Passwort im Debug-Text"
        );
        let m = ms(c);
        assert_eq!(m.absender_name, "Praxis am See");
        assert_eq!(m.host, "mail.example.test");
        assert_eq!(m.port, 587);
        assert_eq!(m.benutzer, "nutzer");
        assert_eq!(m.passwort.as_deref(), Some("geheim"));
    }

    #[test]
    fn texte_standard() {
        let t = load(&MIN).unwrap().texts;
        assert_eq!(t.heading, "Newsletter");
        assert_eq!(
            t.intro,
            "Möchten Sie Neuigkeiten von uns per E-Mail erhalten? Dann tragen Sie sich hier ein."
        );
        assert_eq!(t.button, "Anmelden");
        assert_eq!(t.topic, "");
        assert_eq!(t, Texts::default());
    }

    #[test]
    fn texte_ueberschreiben() {
        let mut p = MIN.to_vec();
        p.extend([
            ("NEWSLETTER_SIGNUP_HEADING", "Neues aus dem Verein"),
            ("NEWSLETTER_SIGNUP_INTRO", "Bleiben Sie auf dem Laufenden."),
            ("NEWSLETTER_SIGNUP_BUTTON", "Eintragen"),
            ("NEWSLETTER_TOPIC", "Neuigkeiten aus dem Verein"),
        ]);
        let t = load(&p).unwrap().texts;
        assert_eq!(t.heading, "Neues aus dem Verein");
        assert_eq!(t.intro, "Bleiben Sie auf dem Laufenden.");
        assert_eq!(t.button, "Eintragen");
        assert_eq!(t.topic, "Neuigkeiten aus dem Verein");
    }

    #[test]
    fn texte_begrenzt() {
        let lang = "ä".repeat(201);
        let knopf = "k".repeat(41);
        for (k, v) in [
            ("NEWSLETTER_SIGNUP_HEADING", lang.as_str()),
            ("NEWSLETTER_SIGNUP_INTRO", lang.as_str()),
            ("NEWSLETTER_TOPIC", lang.as_str()),
            ("NEWSLETTER_SIGNUP_BUTTON", knopf.as_str()),
            ("NEWSLETTER_SIGNUP_HEADING", "a\nb"),
            ("NEWSLETTER_SIGNUP_INTRO", "a\rb"),
            ("NEWSLETTER_SIGNUP_BUTTON", "a\tb"),
            ("NEWSLETTER_TOPIC", "Bcc: x\r\nb"),
        ] {
            let mut p = MIN.to_vec();
            p.push((k, v));
            let e = load(&p).expect_err(&format!("{k}={v:?} akzeptiert"));
            assert!(e.contains(k), "{k}: {e}");
        }
        // Genau an der Grenze ist erlaubt (Zeichen, nicht Bytes).
        let ok200 = "ä".repeat(200);
        let ok40 = "k".repeat(40);
        let mut p = MIN.to_vec();
        p.extend([
            ("NEWSLETTER_SIGNUP_INTRO", ok200.as_str()),
            ("NEWSLETTER_SIGNUP_BUTTON", ok40.as_str()),
        ]);
        let t = load(&p).unwrap().texts;
        assert_eq!(t.intro.chars().count(), 200);
        assert_eq!(t.button.len(), 40);
    }

    /// Die Stacks reichen die Übernahmewerte leer durch (kein Standardwert): leer heißt „nicht gesetzt“.
    #[test]
    fn leere_inhaltsvariablen_gelten_als_nicht_gesetzt() {
        let mut p = MIN.to_vec();
        p.extend([
            ("NEWSLETTER_SIGNUP_HEADING", ""),
            ("NEWSLETTER_SIGNUP_INTRO", "   "),
            ("NEWSLETTER_SIGNUP_BUTTON", ""),
            ("NEWSLETTER_TOPIC", " "),
            ("NEWSLETTER_ACCENT_COLOR", ""),
            ("NEWSLETTER_CONSENT_VERSION", ""),
        ]);
        let c = load(&p).unwrap();
        assert_eq!(c.texts, Texts::default());
        assert_eq!(c.accent_color, "#0054a3");
        assert_eq!(c.consent_version, "2026-12");
    }

    /// Interne Stellschrauben sind fest; die Umgebung ändert sie nicht (nur der Testhaken des E2E-Baus).
    #[cfg(not(feature = "e2e"))]
    #[test]
    fn interne_werte_gelten_nicht_aus_der_umgebung() {
        let mut p = MIN.to_vec();
        p.extend([
            ("NEWSLETTER_SEND_MAX_ATTEMPTS", "2"),
            ("NEWSLETTER_SEND_POLL_MS", "200"),
            ("NEWSLETTER_TURNSTILE_VERIFY_URL", "http://x.example.test/v"),
            ("NEWSLETTER_WEBSITE_KEY", "0123456789abcdef0123456789abcdef"),
            ("NEWSLETTER_TURNSTILE_SECRET", "geheim"),
        ]);
        let c = load(&p).unwrap();
        assert_eq!((c.sending.max_attempts, c.sending.poll_ms), (4, 5000));
        assert_eq!(c.turnstile_url, crate::website::TURNSTILE_URL);
        assert_eq!(
            c.website.unwrap().turnstile_url,
            crate::website::TURNSTILE_URL
        );
    }

    /// Mit dem Testhaken (nur im E2E-Bau) lassen sich die Werte setzen.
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
    fn versand_standard_und_eigene_werte() {
        let c = load(&MIN).unwrap();
        assert_eq!((c.sending.max_attempts, c.sending.poll_ms), (4, 5000));
        let mut p = MIN.to_vec();
        p.extend([
            ("NEWSLETTER_SEND_PER_MINUTE", "0"),
            ("NEWSLETTER_SEND_PER_HOUR", "100"),
            ("NEWSLETTER_SEND_PER_DAY", "0"),
        ]);
        let c = load(&p).unwrap();
        let m = ms(c);
        assert_eq!((m.pro_minute, m.pro_stunde, m.pro_tag), (0, 100, 0));
        for (k, val) in [
            ("NEWSLETTER_SEND_PER_MINUTE", "-1"),
            ("NEWSLETTER_SEND_PER_HOUR", "viele"),
            ("NEWSLETTER_SEND_PER_DAY", "1.5"),
        ] {
            let mut p = MIN.to_vec();
            p.push((k, val));
            let e = load(&p).expect_err(&format!("{k}={val} akzeptiert"));
            assert!(e.contains(k), "{k}: {e}");
        }
    }

    #[test]
    fn pflichtwerte_fehlen() {
        let e = load(&[
            ("NEWSLETTER_PUBLIC_URL", "http://localhost:8080"),
            ("SMTP_FROM", "a@example.test"),
        ])
        .unwrap_err();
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

    /// Lino 5.12.: Anmeldung über den Server der Website nur mit Schlüssel und Turnstile zusammen.
    #[test]
    fn website_zugang_braucht_schluessel_und_turnstile() {
        assert!(load(&MIN).unwrap().website.is_none());
        let key = "beispiel-schluessel-0123456789abcdef";
        let mut p = MIN.to_vec();
        p.push(("NEWSLETTER_WEBSITE_KEY", key));
        p.push(("NEWSLETTER_TURNSTILE_SECRET", "turnstile-geheim"));
        let z = load(&p).unwrap().website.unwrap();
        assert_eq!(z.schluessel, key);
        assert_eq!(z.turnstile_secret, "turnstile-geheim");
        assert_eq!(
            z.turnstile_url,
            "https://challenges.cloudflare.com/turnstile/v0/siteverify"
        );
        let dbg = format!("{:?}", load(&p).unwrap());
        assert!(
            !dbg.contains(key) && !dbg.contains("turnstile-geheim"),
            "{dbg}"
        );
        // nur eines von beiden, zu kurzer Schlüssel: nicht starten
        let e = load(&[
            MIN[0],
            MIN[1],
            MIN[2],
            MIN[3],
            ("NEWSLETTER_WEBSITE_KEY", key),
        ])
        .unwrap_err();
        assert!(e.contains("NEWSLETTER_TURNSTILE_SECRET"), "{e}");
        let e = load(&[
            MIN[0],
            MIN[1],
            MIN[2],
            MIN[3],
            ("NEWSLETTER_TURNSTILE_SECRET", "x"),
        ])
        .unwrap_err();
        assert!(e.contains("NEWSLETTER_WEBSITE_KEY"), "{e}");
        let e = load(&[
            MIN[0],
            MIN[1],
            ("NEWSLETTER_WEBSITE_KEY", "zu-kurz"),
            ("NEWSLETTER_TURNSTILE_SECRET", "x"),
        ])
        .unwrap_err();
        assert!(e.contains("32"), "{e}");
        // Geheimnisse auch als Datei
        assert!(GEHEIMNISSE.contains(&"NEWSLETTER_WEBSITE_KEY"));
        assert!(GEHEIMNISSE.contains(&"NEWSLETTER_TURNSTILE_SECRET"));
    }

    #[test]
    fn alte_proxy_variable_und_ungueltige_liste_brechen_ab() {
        for v in ["1", "0", ""] {
            let mut p = MIN.to_vec();
            p.push(("NEWSLETTER_TRUST_PROXY", v));
            let e = load(&p).unwrap_err();
            assert!(
                e.contains("NEWSLETTER_TRUST_PROXY") && e.contains("NEWSLETTER_TRUSTED_PROXIES"),
                "{e}"
            );
        }
        let mut p = MIN.to_vec();
        p.push(("NEWSLETTER_TRUSTED_PROXIES", "10.0.0.0/8, 10.0.0.0/40"));
        let e = load(&p).unwrap_err();
        assert!(e.contains("10.0.0.0/40"), "{e}");
    }
}
