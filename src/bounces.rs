//! Bounces (card A4F0A6C5): a mailbox per mail server is read over IMAP, only ever reading (EXAMINE, BODY.PEEK).
//! A delivery status notification (RFC 3464) that carries the mark of one of our deliveries or confirmation mails
//! (see [`crate::confirmation_mails`]) marks it as not delivered. Other mail in the mailbox is looked at by its headers only and never stored.

use std::{sync::Arc, time::Duration};

use chrono::{DateTime, NaiveDateTime, Utc};
use futures_util::TryStreamExt;
use serde::{Deserialize, Serialize};
use sqlx::Row;
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::net::TcpStream;
use tokio_rustls::TlsConnector;
use tokio_rustls::rustls::{ClientConfig, RootCertStore, pki_types};

use crate::config::SmtpTls;
use crate::encryption::EncryptionKey;
use crate::installation::Installation;
use crate::store::{Store, StoreError, millis};

/// The header that carries the mark of a delivery or confirmation mail; the Message-ID carries it too.
pub const MARK_HEADER: &str = "X-Newsletter-Delivery";

/// How often the mailboxes are read.
pub const INTERVAL: Duration = Duration::from_secs(300);
/// Time for one mailbox, from connecting to the last message.
const TIMEOUT: Duration = Duration::from_secs(60);
/// Messages per folder and run; the rest follows in the next run.
const PER_RUN: usize = 200;

/// What the form „Rückläufer abholen“ sends. An empty host switches the reading off.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Input {
    pub host: String,
    pub port: u32,
    pub tls: String,
    pub username: String,
    /// Empty: keep the stored one (only while the target stays the same).
    pub password: String,
}

/// The mailbox of a mail server as shown to whoever manages all servers; never the password.
#[derive(Debug, Clone, Serialize)]
pub struct Settings {
    pub host: String,
    pub port: u16,
    pub tls: String,
    pub username: String,
    pub password_saved: bool,
    pub checked_at: Option<String>,
    pub error: Option<String>,
}

struct Target {
    host: String,
    port: u16,
    tls: SmtpTls,
    username: String,
    password: String,
}

struct Stored {
    host: String,
    port: u16,
    tls: String,
    username: String,
    password: String,
    checked_at: Option<NaiveDateTime>,
    error: Option<String>,
}

fn invalid(text: impl Into<String>) -> StoreError {
    StoreError::State(text.into())
}

async fn stored(store: &Store, server: u64) -> Result<Option<Stored>, StoreError> {
    // nl-frei: Installation level: the mailbox of a mail server, for the operator and the background run
    let row = sqlx::query(
        "SELECT bounce_host, bounce_port, bounce_tls, bounce_username, bounce_password, bounce_checked_at, \
         bounce_error FROM mailserver WHERE id = ?",
    )
    .bind(server)
    .fetch_optional(store.pool())
    .await?
    .ok_or(StoreError::NotFound)?;
    let Some(host) = row.try_get::<Option<String>, _>(0)? else {
        return Ok(None);
    };
    Ok(Some(Stored {
        host,
        port: row.try_get::<Option<u16>, _>(1)?.unwrap_or(993),
        tls: row.try_get::<Option<String>, _>(2)?.unwrap_or_default(),
        username: row.try_get::<Option<String>, _>(3)?.unwrap_or_default(),
        password: row.try_get::<Option<String>, _>(4)?.unwrap_or_default(),
        checked_at: row.try_get(5)?,
        error: row.try_get(6)?,
    }))
}

/// The mailbox of a server for the administration.
pub async fn settings(store: &Store, server: u64) -> Result<Option<Settings>, StoreError> {
    Ok(stored(store, server).await?.map(|s| Settings {
        host: s.host,
        port: s.port,
        tls: s.tls,
        username: s.username,
        password_saved: !s.password.is_empty(),
        checked_at: s.checked_at.map(|t| t.and_utc().to_rfc3339()),
        error: s.error,
    }))
}

/// Stores the mailbox after a login that worked, or removes it (empty host).
pub async fn save(
    store: &Store,
    installation: &Installation,
    key: &EncryptionKey,
    server: u64,
    input: &Input,
) -> Result<(), StoreError> {
    let host = input.host.trim().to_ascii_lowercase();
    let username = input.username.trim().to_string();
    let old = stored(store, server).await?;
    let mut tx = store.pool().begin().await?;
    // Another mailbox starts from the beginning.
    if old
        .as_ref()
        .is_none_or(|o| o.host != host || o.username != username)
    {
        sqlx::query("DELETE FROM bounce_folders WHERE mail_server_id = ?")
            .bind(server)
            .execute(&mut *tx)
            .await?;
    }
    if host.is_empty() {
        sqlx::query(
            "UPDATE mailserver SET bounce_host = NULL, bounce_port = NULL, bounce_tls = NULL, \
             bounce_username = NULL, bounce_password = NULL, bounce_checked_at = NULL, bounce_error = NULL \
             WHERE id = ?",
        )
        .bind(server)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        return Ok(());
    }
    let port = u16::try_from(input.port)
        .ok()
        .filter(|p| *p > 0)
        .ok_or_else(|| invalid("Bitte einen Port zwischen 1 und 65535 eingeben, meist 993."))?;
    let tls = crate::mailserver::tls_lesen(&input.tls)
        .ok_or_else(|| invalid("Bitte eine Verschlüsselung auswählen."))?;
    if username.is_empty() || username.chars().count() > 254 || has_control(&username) {
        return Err(invalid(
            "Bitte den Benutzernamen des Postfachs eingeben, meist die E-Mail-Adresse.",
        ));
    }
    let password = if input.password.is_empty() {
        // A stored password never goes to a target it was not entered for.
        let kept = old
            .filter(|o| {
                o.host == host
                    && o.port == port
                    && o.username == username
                    && (o.tls == input.tls || tls != SmtpTls::None)
            })
            .map(|o| o.password)
            .ok_or_else(|| invalid("Bitte das Passwort des Postfachs eingeben."))?;
        key.decrypt(&kept).map_err(|_| {
            invalid("Das gespeicherte Passwort lässt sich nicht lesen. Bitte neu eingeben.")
        })?
    } else {
        input.password.clone()
    };
    if password.chars().count() > 500 || has_control(&password) {
        return Err(invalid("Das Passwort enthält unerlaubte Zeichen."));
    }
    let target = Target {
        host: host.clone(),
        port,
        tls,
        username: username.clone(),
        password,
    };
    check(installation, &target).await.map_err(invalid)?;
    sqlx::query(
        "UPDATE mailserver SET bounce_host = ?, bounce_port = ?, bounce_tls = ?, bounce_username = ?, \
         bounce_password = ?, bounce_checked_at = NULL, bounce_error = NULL WHERE id = ?",
    )
    .bind(host)
    .bind(port)
    .bind(input.tls.trim().to_ascii_lowercase())
    .bind(username)
    .bind(key.encrypt(&target.password))
    .bind(server)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(())
}

fn has_control(s: &str) -> bool {
    s.chars().any(char::is_control)
}

trait Stream: AsyncRead + AsyncWrite + Unpin + Send + std::fmt::Debug {}
impl<T: AsyncRead + AsyncWrite + Unpin + Send + std::fmt::Debug> Stream for T {}

type Session = async_imap::Session<Box<dyn Stream>>;

const UNREACHABLE: &str =
    "Unter dieser Adresse und diesem Port antwortet kein Postfach-Server (IMAP).";
const NO_TLS: &str = "Die verschlüsselte Verbindung kam nicht zustande. Passen Verschlüsselung und Port \
                      zusammen (meist TLS und 993)?";
const NO_LOGIN: &str =
    "Die Anmeldung am Postfach wurde abgelehnt. Bitte Benutzername und Passwort prüfen.";
const NOT_READABLE: &str = "Der Posteingang ließ sich nicht lesen.";

async fn encrypted(
    installation: &Installation,
    host: &str,
    plain: Box<dyn Stream>,
) -> Result<Box<dyn Stream>, String> {
    let mut roots = RootCertStore::empty();
    roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
    if let Some(pem) = installation.check_test_root() {
        use pki_types::pem::PemObject;
        for cert in pki_types::CertificateDer::pem_slice_iter(&pem).flatten() {
            let _ = roots.add(cert);
        }
    }
    let config = ClientConfig::builder_with_provider(Arc::new(
        tokio_rustls::rustls::crypto::ring::default_provider(),
    ))
    .with_safe_default_protocol_versions()
    .map_err(|_| NO_TLS)?
    .with_root_certificates(roots)
    .with_no_client_auth();
    let name = pki_types::ServerName::try_from(host.to_string()).map_err(|_| NO_TLS)?;
    let stream = TlsConnector::from(Arc::new(config))
        .connect(name, plain)
        .await
        .map_err(|_| NO_TLS)?;
    Ok(Box::new(stream))
}

/// Connects and logs in, with the same guard against internal targets as sending.
async fn open(installation: &Installation, t: &Target) -> Result<Session, String> {
    let ip = crate::mailserver::ziel_aufloesen(&t.host, t.port, installation.interne_ziele(), None)
        .await
        .map_err(|e| e.to_string())?[0];
    let mut stream: Box<dyn Stream> = Box::new(
        TcpStream::connect((ip, t.port))
            .await
            .map_err(|_| UNREACHABLE)?,
    );
    if t.tls == SmtpTls::Wrapper {
        stream = encrypted(installation, &t.host, stream).await?;
    }
    let mut client = async_imap::Client::new(stream);
    match client.read_response().await {
        Ok(Some(_)) => {}
        _ => return Err(UNREACHABLE.into()),
    }
    if t.tls == SmtpTls::Required {
        client
            .run_command_and_check_ok("STARTTLS", None)
            .await
            .map_err(|_| NO_TLS)?;
        let stream = encrypted(installation, &t.host, client.into_inner()).await?;
        client = async_imap::Client::new(stream);
    }
    client
        .login(&t.username, &t.password)
        .await
        .map_err(|_| NO_LOGIN.to_string())
}

/// Login and a look into the inbox, nothing else.
async fn check(installation: &Installation, t: &Target) -> Result<(), String> {
    tokio::time::timeout(TIMEOUT, async {
        let mut session = open(installation, t).await?;
        session.examine("INBOX").await.map_err(|_| NOT_READABLE)?;
        let _ = session.logout().await;
        Ok(())
    })
    .await
    .map_err(|_| UNREACHABLE.to_string())?
}

/// The inbox and the spam folder: bounces often end up there.
async fn folders(session: &mut Session) -> Result<Vec<String>, String> {
    use async_imap::imap_proto::NameAttribute;
    let names: Vec<async_imap::types::Name> = session
        .list(Some(""), Some("*"))
        .await
        .map_err(|_| NOT_READABLE)?
        .try_collect()
        .await
        .map_err(|_| NOT_READABLE)?;
    let junk = names
        .iter()
        .find(|n| n.attributes().contains(&NameAttribute::Junk))
        .or_else(|| {
            names.iter().find(|n| {
                let last = n.name().rsplit(['/', '.']).next().unwrap_or_default();
                ["spam", "junk", "junk e-mail", "spamverdacht"]
                    .contains(&last.to_ascii_lowercase().as_str())
            })
        });
    let mut folders = vec!["INBOX".to_string()];
    folders.extend(junk.map(|n| n.name().to_string()));
    Ok(folders)
}

async fn fetch(session: &mut Session, uid: u32, what: &str) -> Result<String, String> {
    let found: Vec<async_imap::types::Fetch> = session
        .uid_fetch(uid.to_string(), what)
        .await
        .map_err(|_| NOT_READABLE)?
        .try_collect()
        .await
        .map_err(|_| NOT_READABLE)?;
    Ok(found
        .iter()
        .find_map(|f| f.header().or_else(|| f.body()))
        .map(|b| String::from_utf8_lossy(b).into_owned())
        .unwrap_or_default())
}

/// Header lines with their continuation lines joined.
fn unfold(text: &str) -> String {
    text.replace("\r\n", "\n")
        .replace("\n ", " ")
        .replace("\n\t", " ")
}

fn is_report(headers: &str) -> bool {
    unfold(headers).lines().any(|l| {
        let l = l.to_ascii_lowercase();
        l.starts_with("content-type:")
            && l.contains("multipart/report")
            && l.contains("delivery-status")
    })
}

/// The marks of deliveries a report carries and why it failed, in the wording the send errors use
/// (see [`crate::versand::grund_einfach`]). `None`: not a failure (for example only delayed).
// ponytail: line scan, not a MIME parser; delivery status and returned headers are plain text (RFC 3464, 6522).
fn parse(report: &str) -> Option<(Vec<String>, String)> {
    let text = unfold(report);
    let field = |name: &str| {
        text.lines().find_map(|l| {
            let (k, v) = l.split_once(':')?;
            k.eq_ignore_ascii_case(name).then(|| v.trim().to_string())
        })
    };
    if !field("Action")?.eq_ignore_ascii_case("failed") {
        return None;
    }
    let status = field("Status").unwrap_or_default();
    let diagnostic = field("Diagnostic-Code").unwrap_or_default();
    let detail = if status.starts_with('4') {
        format!("transient error (451): {status} {diagnostic}")
    } else {
        format!("permanent error (550): {status} {diagnostic}")
    };
    let mark = |s: &str| {
        let s: String = s.chars().take_while(char::is_ascii_hexdigit).collect();
        (s.len() == 32).then_some(s)
    };
    let mut marks: Vec<String> = text
        .lines()
        .filter_map(|l| {
            let (k, v) = l.split_once(':')?;
            if k.eq_ignore_ascii_case(MARK_HEADER) {
                mark(v.trim())
            } else if k.eq_ignore_ascii_case("Message-ID") {
                let v = v.trim().strip_prefix('<')?;
                mark(v).filter(|m| v[m.len()..].starts_with('@'))
            } else {
                None
            }
        })
        .collect();
    marks.sort();
    marks.dedup();
    Some((marks, detail.trim().chars().take(500).collect()))
}

/// Reads what is new in one mailbox and marks the deliveries that bounced.
async fn read(
    store: &Store,
    installation: &Installation,
    server: u64,
    target: &Target,
    now: DateTime<Utc>,
) -> Result<(), String> {
    let db = |e: sqlx::Error| {
        tracing::error!("bounces: {e}");
        "Die Rückläufer ließen sich nicht speichern.".to_string()
    };
    let mut session = open(installation, target).await?;
    for folder in folders(&mut session).await? {
        let mailbox = session.examine(&folder).await.map_err(|_| NOT_READABLE)?;
        let validity = mailbox.uid_validity.unwrap_or_default();
        let seen: Option<(u32, u32)> = sqlx::query_as(
            "SELECT uid_validity, last_uid FROM bounce_folders WHERE mail_server_id = ? AND folder = ?",
        )
        .bind(server)
        .bind(&folder)
        .fetch_optional(store.pool())
        .await
        .map_err(db)?;
        let last = seen.filter(|(v, _)| *v == validity).map_or(0, |(_, u)| u);
        // „n:*“ always names the last message, also when it is older than n.
        let mut uids: Vec<u32> = session
            .uid_search(format!("UID {}:*", last.saturating_add(1)))
            .await
            .map_err(|_| NOT_READABLE)?
            .into_iter()
            .filter(|u| *u > last)
            .collect();
        uids.sort_unstable();
        for uid in uids.into_iter().take(PER_RUN) {
            let headers = fetch(&mut session, uid, "BODY.PEEK[HEADER]").await?;
            if is_report(&headers) {
                let report = fetch(&mut session, uid, "BODY.PEEK[]<0.1048576>").await?;
                if let Some((marks, detail)) = parse(&report) {
                    for mark in marks {
                        // Only a send that went out over this server.
                        // nl-frei: Systemlauf: the background run; the mark names exactly one delivery.
                        sqlx::query(
                            "UPDATE deliveries d JOIN campaigns c ON c.id = d.campaign_id \
                             SET d.bounced_at = ?, d.bounce_detail = ? WHERE d.tracking_id = ? \
                             AND d.bounced_at IS NULL AND c.mailserver_id = ?",
                        )
                        .bind(millis(now))
                        .bind(&detail)
                        .bind(&mark)
                        .bind(server)
                        .execute(store.pool())
                        .await
                        .map_err(db)?;
                        crate::confirmation_mails::failed(store, &mark, server, &detail, now)
                            .await
                            .map_err(db)?;
                    }
                }
            }
            sqlx::query(
                "INSERT INTO bounce_folders (mail_server_id, folder, uid_validity, last_uid) VALUES (?, ?, ?, ?) \
                 ON DUPLICATE KEY UPDATE uid_validity = VALUES(uid_validity), last_uid = VALUES(last_uid)",
            )
            .bind(server)
            .bind(&folder)
            .bind(validity)
            .bind(uid)
            .execute(store.pool())
            .await
            .map_err(db)?;
        }
    }
    let _ = session.logout().await;
    Ok(())
}

/// One run over all mailboxes; only one instance reads at a time.
pub async fn run_once(
    store: &Store,
    installation: &Installation,
    key: &EncryptionKey,
    now: DateTime<Utc>,
) -> Result<(), StoreError> {
    let mut lock = store.pool().acquire().await?;
    let got: Option<i64> = sqlx::query_scalar("SELECT GET_LOCK(CONCAT('bounces:', DATABASE()), 0)")
        .fetch_one(&mut *lock)
        .await?;
    if got != Some(1) {
        return Ok(());
    }
    // nl-frei: background run over the mail servers of the installation
    let servers: Vec<u64> =
        sqlx::query_scalar("SELECT id FROM mailserver WHERE bounce_host IS NOT NULL")
            .fetch_all(store.pool())
            .await?;
    for server in servers {
        let Some(s) = stored(store, server).await? else {
            continue;
        };
        let result = match (
            key.decrypt(&s.password),
            crate::mailserver::tls_lesen(&s.tls),
        ) {
            (Ok(password), Some(tls)) => {
                let target = Target {
                    host: s.host,
                    port: s.port,
                    tls,
                    username: s.username,
                    password,
                };
                tokio::time::timeout(TIMEOUT, read(store, installation, server, &target, now))
                    .await
                    .unwrap_or_else(|_| {
                        Err("Das Postfach hat nicht rechtzeitig geantwortet.".into())
                    })
            }
            _ => {
                Err("Das gespeicherte Passwort lässt sich nicht lesen. Bitte neu eingeben.".into())
            }
        };
        if let Err(e) = &result {
            tracing::warn!("bounces of mail server {server}: {e}");
        }
        sqlx::query("UPDATE mailserver SET bounce_checked_at = ?, bounce_error = ? WHERE id = ?")
            .bind(millis(now))
            .bind(
                result
                    .err()
                    .map(|e| e.chars().take(500).collect::<String>()),
            )
            .bind(server)
            .execute(store.pool())
            .await?;
    }
    sqlx::query("DO RELEASE_LOCK(CONCAT('bounces:', DATABASE()))")
        .execute(&mut *lock)
        .await?;
    Ok(())
}

/// Reads the mailboxes in the background, on its own so that a slow mailbox never holds up sending.
pub fn spawn(
    store: Store,
    installation: Arc<Installation>,
    key: EncryptionKey,
    interval: Duration,
) {
    tokio::spawn(async move {
        loop {
            if let Err(e) = run_once(&store, &installation, &key, Utc::now()).await {
                tracing::error!("bounces: {e}");
            }
            tokio::time::sleep(interval).await;
        }
    });
}

#[cfg(test)]
mod tests {
    use super::{is_report, parse};

    const MARK: &str = "0123456789abcdef0123456789abcdef";

    fn report(action: &str, status: &str) -> String {
        format!(
            "Content-Type: multipart/report;\r\n report-type=delivery-status; boundary=b\r\n\r\n--b\r\n\
             Content-Type: message/delivery-status\r\n\r\nAction: {action}\r\nStatus: {status}\r\n\
             Diagnostic-Code: smtp; 550 {status}\r\n user unknown\r\n--b\r\n\
             Content-Type: message/rfc822\r\n\r\nMessage-ID: <{MARK}@example.test>\r\n\
             X-Newsletter-Delivery: {MARK}\r\n--b--\r\n"
        )
    }

    #[test]
    fn a_failed_report_names_the_delivery_and_the_reason() {
        let text = report("failed", "5.1.1");
        assert!(is_report(&text), "{text}");
        let (marks, detail) = parse(&text).unwrap();
        assert_eq!(marks, [MARK]);
        assert!(
            crate::versand::grund_einfach(&detail).starts_with("Postfach gibt es nicht"),
            "{detail}"
        );
        let (_, full) = parse(&report("failed", "5.2.2")).unwrap();
        assert_eq!(crate::versand::grund_einfach(&full), "Postfach ist voll.");
    }

    #[test]
    fn a_delay_or_ordinary_mail_is_no_bounce() {
        assert_eq!(parse(&report("delayed", "4.4.1")), None);
        assert!(!is_report(
            "Content-Type: text/plain\r\nSubject: multipart/report\r\n"
        ));
        assert_eq!(parse("Subject: hello\r\n\r\nAction needed\r\n"), None);
    }
}
