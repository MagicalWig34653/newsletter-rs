//! Echte End-to-End-Tests: das gebaute Programm läuft als Prozess gegen MariaDB und den
//! Testmailserver Mailpit. Aufruf über `make e2e` (setzt TEST_DATABASE_URL, E2E_SMTP_ADDR,
//! E2E_MAILPIT_API).
#![cfg(feature = "e2e")]

use newsletter::e2e_seed::Seed;
use newsletter::store::{Contact, Store, testdb};
use serde_json::{Value, json};
use std::process::{Child, Command, Stdio};
use std::time::Duration;

#[path = "gemeinsam/old_access.rs"]
mod old_access;
#[path = "gemeinsam/turnstile.rs"]
mod turnstile;
use turnstile::turnstile_attrappe;
#[path = "e2e_teile/aborted_requests.rs"]
mod aborted_requests;
#[path = "e2e_teile/access.rs"]
mod access;
#[path = "e2e_teile/ai_assist.rs"]
mod ai_assist;
#[path = "e2e_teile/anmeldung.rs"]
mod anmeldung;
#[path = "e2e_teile/assign.rs"]
mod assign;
#[path = "e2e_teile/audience_preview.rs"]
mod audience_preview;
#[path = "e2e_teile/audit_log.rs"]
mod audit_log;
#[path = "e2e_teile/bounces.rs"]
mod bounces;

#[path = "e2e_teile/contact_delete.rs"]
mod contact_delete;
#[path = "e2e_teile/customer_domains.rs"]
mod customer_domains;
#[path = "e2e_teile/customer_lifecycle.rs"]
mod customer_lifecycle;
#[path = "e2e_teile/draft_delete.rs"]
mod draft_delete;
#[path = "e2e_teile/draft_editor.rs"]
mod draft_editor;
#[path = "e2e_teile/draft_list.rs"]
mod draft_list;
#[path = "e2e_teile/editability.rs"]
mod editability;
#[path = "e2e_teile/former_paths.rs"]
mod former_paths;
#[path = "e2e_teile/german_time.rs"]
mod german_time;
#[path = "e2e_teile/import_limits.rs"]
mod import_limits;
#[path = "e2e_teile/link_preview.rs"]
mod link_preview;
#[path = "e2e_teile/mail_blocks.rs"]
mod mail_blocks;
#[path = "e2e_teile/mail_convert.rs"]
mod mail_convert;
#[path = "e2e_teile/mail_servers.rs"]
mod mail_servers;
#[path = "e2e_teile/media.rs"]
mod media;
#[path = "e2e_teile/newsletter_groups.rs"]
mod newsletter_groups;
#[path = "e2e_teile/people.rs"]
mod people;
#[path = "e2e_teile/reader_pages.rs"]
mod reader_pages;
#[path = "e2e_teile/reader_symbol.rs"]
mod reader_symbol;
#[path = "e2e_teile/recipient_tools.rs"]
mod recipient_tools;
#[path = "e2e_teile/removed_variables.rs"]
mod removed_variables;
#[path = "e2e_teile/roles.rs"]
mod roles;
#[path = "e2e_teile/scheduled_send.rs"]
mod scheduled_send;
#[path = "e2e_teile/send_findings.rs"]
mod send_findings;

#[path = "e2e_teile/senders.rs"]
mod senders;
#[path = "e2e_teile/severe_fixes.rs"]
mod severe_fixes;
#[path = "e2e_teile/signup_address.rs"]
mod signup_address;
#[path = "e2e_teile/signup_mails.rs"]
mod signup_mails;
#[path = "e2e_teile/signup_page.rs"]
mod signup_page;
#[path = "e2e_teile/tag_buckets.rs"]
mod tag_buckets;
#[path = "e2e_teile/templates.rs"]
mod templates;
#[path = "e2e_teile/test_leftovers.rs"]
mod test_leftovers;
#[path = "e2e_teile/text_edit.rs"]
mod text_edit;

/// Beendet den eigenen Kindprozess, auch wenn ein Test vorher abbricht.
struct Proc(Child);

impl Drop for Proc {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

struct App {
    _child: Proc,
    db: String,
    smtp: String,
    base: String,
    store: Store,
    http: reqwest::Client,
    mailpit: String,
}

/// Fester Schlüssel für die Mailserver-Passwörter (nur Tests).
const SCHLUESSEL: &str = "MDEyMzQ1Njc4OWFiY2RlZjAxMjM0NTY3ODlhYmNkZWY=";

fn env(k: &str) -> String {
    std::env::var(k).unwrap_or_else(|_| panic!("{k} fehlt; bitte über `make e2e` starten"))
}

/// Below the range the system takes for outgoing connections: a port from there could be taken again before the program
/// listens on it ("Address already in use").
fn free_port() -> u16 {
    static NEXT: std::sync::atomic::AtomicU16 = std::sync::atomic::AtomicU16::new(0);
    let first = 20_000 + (std::process::id() % 20) as u16 * 500;
    loop {
        let port = first + NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        if std::net::TcpListener::bind(("127.0.0.1", port)).is_ok() {
            return port;
        }
    }
}

async fn start() -> App {
    start_with(None, None, &[]).await
}

/// Startet das Programm; ohne `db` mit frischer Datenbank, ohne `smtp` gegen Mailpit.
async fn start_with(db: Option<String>, smtp: Option<String>, extra: &[(&str, &str)]) -> App {
    start_auf(db, smtp, extra, "127.0.0.1").await
}

/// Wie [`start_with`], aber unter `http://localhost:PORT`: Passkeys brauchen einen Namen statt einer
/// IP-Adresse (lokal ist `localhost` die einzige Ausnahme von https).
async fn start_lokal(extra: &[(&str, &str)]) -> App {
    start_auf(None, None, extra, "localhost").await
}

/// The program with an empty environment, the only way the tests start it: it ends with this test run, also when
/// that run is killed.
fn program_command() -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_newsletter"));
    c.env_clear().env(
        "NEWSLETTER_EXIT_WITH_PARENT",
        std::process::id().to_string(),
    );
    c
}

/// The program with the environment every end-to-end start shares; callers add only what differs.
/// The mail server and the texts are not part of it: they live in the database ([`seed_for`]).
fn program(db: &str, base: &str) -> Command {
    let mut c = program_command();
    c.env("DATABASE_URL", db)
        .env("NEWSLETTER_ENCRYPTION_KEY", SCHLUESSEL)
        .env("NEWSLETTER_PUBLIC_URL", base)
        // Mailpit and the fakes run on 127.0.0.1; without this switch the admin UI rejects internal
        // mail server targets (dedicated tests turn it off).
        .env("NEWSLETTER_MAILSERVER_INTERN", "an")
        .env("RUST_LOG", "warn");
    c
}

/// Splits what a test passes as `extra`: names of the former environment variables set up the database (mail
/// server, texts, switches) the way an operator does it in the administration; everything else stays an
/// environment variable of the program.
fn seed_for<'a>(smtp: &str, extra: &[(&'a str, &'a str)]) -> (Seed, Vec<(&'a str, &'a str)>) {
    let mut seed = Seed {
        smtp: Some(smtp.to_string()),
        consent_version: Some("e2e-1".into()),
        ..Seed::default()
    };
    let mut rest = Vec::new();
    for &(k, v) in extra {
        let num = || v.parse::<u32>().expect("number");
        let text = || Some(v.to_string());
        match k {
            // An empty sender address means: no mail server.
            "SMTP_FROM" if v.is_empty() => seed.smtp = None,
            "SMTP_FROM" => seed.sender_address = text(),
            "SMTP_TLS" => {
                seed.smtp_tls = Some(if v.is_empty() {
                    "required".into()
                } else {
                    v.into()
                })
            }
            "SMTP_USER" => seed.smtp_user = text(),
            "SMTP_PASS" => seed.smtp_pass = text(),
            "NEWSLETTER_SENDER_NAME" => seed.sender_name = text(),
            "NEWSLETTER_SEND_PER_MINUTE" => seed.per_minute = Some(num()),
            "NEWSLETTER_SEND_PER_HOUR" => seed.per_hour = Some(num()),
            "NEWSLETTER_SEND_PER_DAY" => seed.per_day = Some(num()),
            "NEWSLETTER_REPORT_TO" => seed.report_to = text(),
            "NEWSLETTER_MCP_TEST_ADDRESSES" => seed.test_addresses = text(),
            "NEWSLETTER_MCP_HTTP" => seed.mcp_http = v == "an",
            "NEWSLETTER_TRUSTED_PROXIES" => seed.proxies = text(),
            "NEWSLETTER_FOTO_QUELLEN" => seed.photo_sources = text(),
            "NEWSLETTER_SIGNUP_HEADING" => seed.heading = text(),
            "NEWSLETTER_SIGNUP_INTRO" => seed.intro = text(),
            "NEWSLETTER_SIGNUP_BUTTON" => seed.button = text(),
            "NEWSLETTER_TOPIC" => seed.topic = text(),
            "NEWSLETTER_ACCENT_COLOR" => seed.accent = text(),
            "NEWSLETTER_CONSENT_VERSION" => seed.consent_version = text(),
            "NEWSLETTER_WEBSITE_KEY" => seed.website_key = text(),
            "NEWSLETTER_TURNSTILE_SECRET" => seed.turnstile_secret = text(),
            _ => rest.push((k, v)),
        }
    }
    (seed, rest)
}

/// Sets the database up before the program starts. A database that already has a mail server (a second start
/// on the same data) keeps it.
async fn seed_database(db: &str, base: &str, mut seed: Seed) {
    let store = Store::connect(db).await.unwrap();
    let have: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM mailserver")
        .fetch_one(store.pool())
        .await
        .unwrap();
    if have > 0 {
        seed.smtp = None;
    }
    let key = newsletter::encryption::EncryptionKey::from_text(SCHLUESSEL).unwrap();
    newsletter::e2e_seed::apply(&store, &key, base, &seed)
        .await
        .unwrap();
}

async fn start_auf(
    db: Option<String>,
    smtp: Option<String>,
    extra: &[(&str, &str)],
    host: &str,
) -> App {
    let db = match db {
        Some(d) => d,
        None => testdb::fresh_url().await,
    };
    let smtp = smtp.unwrap_or_else(|| env("E2E_SMTP_ADDR"));
    let port = free_port();
    let base = format!("http://{host}:{port}");
    let (seed, rest) = seed_for(&smtp, extra);
    seed_database(&db, &base, seed).await;
    let mut child = Proc(
        program(&db, &base)
            .env("NEWSLETTER_LISTEN", format!("127.0.0.1:{port}"))
            .env("NEWSLETTER_SEND_POLL_MS", "100")
            .envs(rest)
            .stdout(Stdio::null())
            .spawn()
            .expect("Programm starten"),
    );
    let http = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .unwrap();
    for _ in 0..600 {
        if let Ok(r) = http.get(format!("{base}/healthz")).send().await
            && r.status() == 200
        {
            // Erst jetzt verbinden: das Programm hat die Migrationen bereits eingespielt.
            let store = Store::connect(&db).await.unwrap();
            let mailpit = env("E2E_MAILPIT_API");
            return App {
                _child: child,
                db,
                smtp: smtp.clone(),
                base,
                store,
                http,
                mailpit,
            };
        }
        if let Ok(Some(st)) = child.0.try_wait() {
            panic!("Programm beendet: {st}");
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    panic!("Programm antwortet nicht");
}

fn unique(tag: &str) -> String {
    format!(
        "e2e-{tag}-{}@example.test",
        newsletter::links::new_token()[..10]
            .replace(['-', '_'], "x")
            .to_lowercase()
    )
}

impl App {
    async fn post_json(&self, path: &str, v: Value) -> reqwest::Response {
        self.http
            .post(format!("{}{path}", self.base))
            .json(&v)
            .send()
            .await
            .unwrap()
    }
    async fn get(&self, path: &str) -> reqwest::Response {
        self.http
            .get(format!("{}{path}", self.base))
            .send()
            .await
            .unwrap()
    }
    async fn contact(&self, email: &str) -> Contact {
        self.store.contact_by_email(email).await.unwrap()
    }

    /// Wartet auf eine Mail an `to` mit Betreff-Anfang `subject` und liefert ihre ID.
    /// Zahl der Mails an eine Adresse in Mailpit.
    async fn mail_anzahl(&self, to: &str) -> usize {
        let q = url::form_urlencoded::byte_serialize(format!("to:\"{to}\"").as_bytes())
            .collect::<String>();
        let r: Value = self
            .http
            .get(format!("{}/api/v1/search?query={q}", self.mailpit))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        r["messages"].as_array().map_or(0, Vec::len)
    }

    async fn mail_id(&self, to: &str, subject: &str) -> String {
        let q = url::form_urlencoded::byte_serialize(format!("to:\"{to}\"").as_bytes())
            .collect::<String>();
        for _ in 0..600 {
            let r: Value = self
                .http
                .get(format!("{}/api/v1/search?query={q}", self.mailpit))
                .send()
                .await
                .unwrap()
                .json()
                .await
                .unwrap();
            if let Some(m) = r["messages"].as_array().and_then(|a| {
                a.iter().find(|m| {
                    m["Subject"]
                        .as_str()
                        .is_some_and(|s| s.starts_with(subject))
                })
            }) {
                return m["ID"].as_str().unwrap().to_string();
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        panic!("keine Mail {subject:?} an {to}");
    }
    async fn mail_text(&self, id: &str) -> String {
        let m: Value = self
            .http
            .get(format!("{}/api/v1/message/{id}", self.mailpit))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        m["Text"].as_str().unwrap().to_string()
    }
    async fn mail_headers(&self, id: &str) -> Value {
        self.http
            .get(format!("{}/api/v1/message/{id}/headers", self.mailpit))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap()
    }

    /// Anmeldung über die API und Bestätigungslink aus der echten Mail.
    async fn signup_link(&self, email: &str) -> String {
        let r = self
            .post_json(
                "/api/subscribe",
                json!({"email": email, "einwilligung": true, "quelle": "e2e"}),
            )
            .await;
        assert_eq!(r.status(), 200);
        let id = self.mail_id(email, "Bitte bestätigen Sie").await;
        link(&self.mail_text(&id).await, "/confirm")
    }

    async fn subscribe(&self, email: &str) -> String {
        let l = self.signup_link(email).await;
        let r = self
            .post_json("/api/confirm", json!({"token": token(&l)}))
            .await;
        assert_eq!(r.status(), 200);
        self.mail_id(email, "Willkommen").await
    }
}

/// Freigabe-Code aus dem Text einer Test-Mail.
fn code_aus(text: &str) -> String {
    let i = text
        .find("Freigabe-Code: ")
        .unwrap_or_else(|| panic!("kein Freigabe-Code in\n{text}"))
        + "Freigabe-Code: ".len();
    text[i..].chars().take_while(char::is_ascii_digit).collect()
}

fn link(text: &str, path: &str) -> String {
    let i = text
        .find(&format!("{path}?token="))
        .unwrap_or_else(|| panic!("kein Link {path} in\n{text}"));
    let start = text[..i].rfind("http").unwrap();
    text[start..].split_whitespace().next().unwrap().to_string()
}

fn token(link: &str) -> String {
    link.split("token=").nth(1).unwrap().to_string()
}

#[tokio::test]
async fn a_anmeldung_bestaetigungsmail_und_bestaetigen() {
    let app = start().await;
    let email = unique("anmelden");
    let l = app.signup_link(&email).await;
    assert!(
        l.starts_with(&format!("{}/confirm?token=", app.base)),
        "{l}"
    );

    // Öffnen des Links (wie ein Link-Scanner) ändert nichts.
    let page = app.http.get(&l).send().await.unwrap();
    assert_eq!(page.status(), 200);
    assert!(page.text().await.unwrap().contains("id=\"app\""));
    assert_eq!(
        app.get(&format!("/api/confirm?token={}", token(&l)))
            .await
            .status(),
        200
    );
    assert_eq!(app.contact(&email).await.status, "pending");

    let r = app
        .post_json("/api/confirm", json!({"token": token(&l)}))
        .await;
    assert_eq!(r.status(), 200);
    let c = app.contact(&email).await;
    assert_eq!(c.status, "subscribed");
    assert!(c.signup_at.is_some() && c.confirmed_at.is_some());
    assert_eq!(c.source, "e2e");
    assert_eq!(c.consent_text_version.as_deref(), Some("e2e-1"));
    // Einwilligungsnachweis: IP bei Anmeldung und Bestätigung (Aufruf kommt von 127.0.0.1).
    assert_eq!(c.signup_ip.as_deref(), Some("127.0.0.1"));
    assert_eq!(c.confirm_ip.as_deref(), Some("127.0.0.1"));
}

#[tokio::test]
async fn b_willkommensmail_mit_kopfzeilen_und_ein_klick_abmeldung() {
    let app = start().await;
    let email = unique("einklick");
    let id = app.subscribe(&email).await;
    let h = app.mail_headers(&id).await;
    let lu = h["List-Unsubscribe"][0]
        .as_str()
        .expect("List-Unsubscribe fehlt")
        .to_string();
    assert_eq!(h["List-Unsubscribe-Post"][0], "List-Unsubscribe=One-Click");
    let url = lu.trim_matches(['<', '>']);
    assert!(
        url.starts_with(&format!("{}/unsubscribe?token=", app.base)),
        "{url}"
    );
    assert!(
        app.mail_text(&id).await.contains(url),
        "Abmelde-Link im Text"
    );

    // So ruft ein Mail-Programm die Ein-Klick-Abmeldung auf: reiner POST, kein JavaScript.
    let r = app
        .http
        .post(url)
        .header("content-type", "application/x-www-form-urlencoded")
        .body("List-Unsubscribe=One-Click")
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 200);
    let c = app.contact(&email).await;
    assert_eq!(c.status, "unsubscribed");
    assert!(c.unsubscribed_at.is_some());
}

#[tokio::test]
async fn c_abmeldung_ueber_die_seite() {
    let app = start().await;
    let email = unique("abmelden");
    let id = app.subscribe(&email).await;
    let l = link(&app.mail_text(&id).await, "/unsubscribe");
    let page = app.http.get(&l).send().await.unwrap();
    assert_eq!(page.status(), 200);
    assert_eq!(
        app.contact(&email).await.status,
        "subscribed",
        "Öffnen ändert nichts"
    );
    assert_eq!(
        app.get(&format!("/api/unsubscribe?token={}", token(&l)))
            .await
            .status(),
        200
    );
    for _ in 0..2 {
        let r = app
            .post_json("/api/unsubscribe", json!({"token": token(&l)}))
            .await;
        assert_eq!(r.status(), 200);
    }
    assert_eq!(app.contact(&email).await.status, "unsubscribed");
}

#[tokio::test]
async fn d_ungueltiger_link() {
    let app = start().await;
    let page = app.get("/confirm?token=gibtsnicht").await;
    assert_eq!(page.status(), 200, "Die Oberfläche zeigt die Meldung");
    let r = app.get("/api/confirm?token=gibtsnicht").await;
    assert_eq!(r.status(), 404);
    let v = r.json::<Value>().await.unwrap();
    assert_eq!(v["fehler"], "link-ungueltig", "{v}");
    assert_eq!(v["art"], "bestaetigen", "{v}");
    // The page "Link abgelaufen" from "Mails an Leser" comes along (card 336C5489).
    assert_eq!(
        v["page"]["title"], "Dieser Link ist nicht mehr gültig",
        "{v}"
    );
    let r = app.get("/api/unsubscribe?token=gibtsnicht").await;
    assert_eq!(r.status(), 404);
    let r = app.get("/gibtsnicht").await;
    assert_eq!(r.status(), 404);
    assert!(
        r.text().await.unwrap().contains("id=\"app\""),
        "Seite statt Klartext"
    );
    let r = app
        .http
        .post(format!("{}/unsubscribe?token=gibtsnicht", app.base))
        .header("content-type", "application/x-www-form-urlencoded")
        .body("List-Unsubscribe=One-Click")
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 404);
    assert!(
        r.text()
            .await
            .unwrap()
            .contains("Dieser Link ist nicht mehr gültig")
    );
}

#[tokio::test]
async fn e_neuer_abmeldelink_per_mail() {
    let app = start().await;
    let email = unique("neuerlink");
    app.subscribe(&email).await;
    let r = app
        .post_json(
            "/api/unsubscribe-link",
            json!({"email": email, "website": ""}),
        )
        .await;
    assert_eq!(r.status(), 200);
    assert_eq!(
        r.json::<Value>().await.unwrap(),
        json!({"ergebnis": "gesendet"})
    );
    let id = app.mail_id(&email, "Vom Newsletter abmelden").await;
    let h = app.mail_headers(&id).await;
    assert_eq!(h["List-Unsubscribe-Post"][0], "List-Unsubscribe=One-Click");
    let l = link(&app.mail_text(&id).await, "/unsubscribe");
    assert_eq!(h["List-Unsubscribe"][0], format!("<{l}>"));
    let r = app
        .post_json("/api/unsubscribe", json!({"token": token(&l)}))
        .await;
    assert_eq!(r.status(), 200);
    assert_eq!(app.contact(&email).await.status, "unsubscribed");

    // Unbekannte Adresse: dieselbe Antwort, aber keine Mail.
    let fremd = unique("unbekannt");
    let r = app
        .post_json(
            "/api/unsubscribe-link",
            json!({"email": fremd, "website": ""}),
        )
        .await;
    assert_eq!(r.status(), 200);
    app.wait_for_outbox().await;
    let q = url::form_urlencoded::byte_serialize(format!("to:\"{fremd}\"").as_bytes())
        .collect::<String>();
    let found: Value = app
        .http
        .get(format!("{}/api/v1/search?query={q}", app.mailpit))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(found["messages_count"], 0, "{found}");
}

// ---------------------------------------------------------------------------------------------
// Versand

impl App {
    /// Ruft das interne Unterkommando `newsletter campaign …` mit derselben Konfiguration auf.
    fn cli_roh(&self, args: &[&str]) -> (bool, String, String) {
        let mut a = vec!["campaign"];
        a.extend_from_slice(args);
        self.befehl(&a)
    }

    /// Ruft ein Unterkommando des Programms mit derselben Konfiguration auf (`benutzer anlegen …`).
    fn befehl(&self, args: &[&str]) -> (bool, String, String) {
        let out = program(&self.db, &self.base)
            .args(args)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("Unterkommando starten");
        // Höchstens 20 s; ein Unterkommando, das nicht endet, ist ein Fehler.
        let mut child = out;
        let start = std::time::Instant::now();
        while child.try_wait().unwrap().is_none() {
            if start.elapsed() > Duration::from_secs(20) {
                let _ = child.kill();
                let _ = child.wait();
                panic!("{args:?} endet nicht");
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        let out = child.wait_with_output().unwrap();
        (
            out.status.success(),
            String::from_utf8_lossy(&out.stdout).trim().to_string(),
            String::from_utf8_lossy(&out.stderr).to_string(),
        )
    }

    fn cli(&self, args: &[&str]) -> String {
        let (ok, out, err) = self.cli_roh(args);
        assert!(ok, "campaign {args:?}: {err}\n{out}");
        out
    }

    /// Kontakt direkt in der Datenbank anlegen; liefert sein Abmelde-Token.
    async fn kontakt(&self, email: &str, status: &str) -> String {
        let tok = newsletter::links::new_token();
        sqlx::query(
            "INSERT INTO contacts (email, status, source, unsubscribe_token) VALUES (?, ?, 'e2e', ?)",
        )
        .bind(email)
        .bind(status)
        .bind(&tok)
        .execute(self.store.pool())
        .await
        .unwrap();
        tok
    }

    /// Legt einen Newsletter über das Unterkommando an und liefert seine ID.
    fn newsletter(&self, subject: &str) -> String {
        let dir = testdb::temp_dir().join(format!(
            "nl-e2e-{}",
            newsletter::links::new_token()[..8].replace(['-', '_'], "x")
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let text = dir.join("text.txt");
        std::fs::write(&text, "Guten Tag,\n\nhier sind unsere Neuigkeiten.\n").unwrap();
        let id = self.cli(&[
            "create",
            "--subject",
            subject,
            "--text",
            text.to_str().unwrap(),
        ]);
        let _ = std::fs::remove_dir_all(&dir);
        assert!(id.parse::<u64>().is_ok(), "keine ID: {id}");
        id
    }

    /// Freigabe über das Unterkommando wie im Betrieb: Test-Mail an eine Prüfadresse, Code aus der
    /// Mail lesen, damit freigeben. Liefert die Ausgabe von `approve` (Zahl der Sendungen).
    async fn freigeben(&self, id: &str) -> String {
        let pruefer = unique("cliprüfer").replace('ü', "ue");
        self.cli(&["test", id, &pruefer]);
        let mid = self.mail_id(&pruefer, "[Test]").await;
        let code = code_aus(&self.mail_text(&mid).await);
        self.cli(&["approve", id, &code])
    }

    fn bericht(&self, id: &str) -> Value {
        serde_json::from_str(&self.cli(&["report", id])).unwrap()
    }

    /// Wartet, bis `pred` auf den Bericht zutrifft.
    async fn warte_auf_bericht(&self, id: &str, pred: impl Fn(&Value) -> bool) -> Value {
        for _ in 0..600 {
            let b = self.bericht(id);
            if pred(&b) {
                return b;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        panic!("Bericht erreicht den Zustand nicht: {}", self.bericht(id));
    }

    /// Waits until the delivery loop has run a whole pass that started after this call: a campaign
    /// without deliveries is marked `done` at the end of a pass. Twice, because the pass that finishes
    /// the first one may already have been running.
    async fn wait_for_delivery_pass(&self) {
        for _ in 0..2 {
            let id = self.newsletter("delivery-sentinel");
            sqlx::query("UPDATE campaigns SET status = 'approved' WHERE id = ?")
                .bind(id.parse::<u64>().unwrap())
                .execute(self.store.pool())
                .await
                .unwrap();
            self.warte_auf_bericht(&id, |b| b["status"] == "done").await;
        }
    }

    /// Waits until a mail queued now has arrived: whatever the program put into its outbox before this
    /// call has been picked up and sent by then.
    async fn wait_for_outbox(&self) {
        let admin = self.verwalter(&["Verwaltung"]).await;
        let to = unique("outbox-sentinel");
        let (s, j) = self
            .v_post(&admin, "recipients", json!({"email": to}))
            .await;
        assert_eq!(s, 200, "{j}");
        self.mail_id(&to, "Bitte bestätigen").await;
    }

    /// Alle Mails an `to` in Mailpit.
    async fn mails_an(&self, to: &str) -> Vec<Value> {
        let q = url::form_urlencoded::byte_serialize(format!("to:\"{to}\"").as_bytes())
            .collect::<String>();
        let r: Value = self
            .http
            .get(format!("{}/api/v1/search?query={q}", self.mailpit))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        r["messages"].as_array().cloned().unwrap_or_default()
    }
}

#[tokio::test]
async fn g_versand_an_alle_bestaetigten() {
    let bericht_an = unique("versandbericht");
    let app = start_with(
        None,
        None,
        &[
            ("NEWSLETTER_SEND_PER_MINUTE", "0"),
            ("NEWSLETTER_REPORT_TO", &bericht_an),
        ],
    )
    .await;
    let mut an = vec![];
    for i in 0..3 {
        let e = unique(&format!("versand{i}"));
        let tok = app.kontakt(&e, "subscribed").await;
        an.push((e, tok));
    }
    let weg = unique("versandweg");
    app.kontakt(&weg, "unsubscribed").await;
    let betreff = format!("Neuigkeiten {}", &an[0].1[..6]);
    let id = app.newsletter(&betreff);
    assert_eq!(app.freigeben(&id).await, "3");
    let b = app.warte_auf_bericht(&id, |b| b["status"] == "done").await;
    assert_eq!(
        (
            b["total"].as_u64(),
            b["sent"].as_u64(),
            b["pending"].as_u64()
        ),
        (Some(3), Some(3), Some(0)),
        "{b}"
    );
    assert_eq!(b["failed"], json!([]));
    for (email, tok) in &an {
        let m = app.mails_an(email).await;
        assert_eq!(m.len(), 1, "genau eine Mail an {email}: {m:?}");
        assert_eq!(m[0]["Subject"], betreff.as_str());
        let mid = m[0]["ID"].as_str().unwrap();
        let h = app.mail_headers(mid).await;
        let erwartet = format!("{}/unsubscribe?token={tok}", app.base);
        assert_eq!(h["List-Unsubscribe"][0], format!("<{erwartet}>"));
        assert_eq!(h["List-Unsubscribe-Post"][0], "List-Unsubscribe=One-Click");
        let text = app.mail_text(mid).await;
        assert!(text.contains("hier sind unsere Neuigkeiten"), "{text}");
        assert!(
            text.contains(&erwartet),
            "persönlicher Abmelde-Link fehlt:\n{text}"
        );
    }
    assert!(
        app.mails_an(&weg).await.is_empty(),
        "Mail an abgemeldeten Kontakt"
    );
    // Rückmeldung ohne Nachfrage: eine Mail an die Berichtsadresse, sobald der Versand fertig ist.
    let mid = app
        .mail_id(&bericht_an, &format!("Versand abgeschlossen: {betreff}"))
        .await;
    let text = app.mail_text(&mid).await;
    assert!(text.contains("3 von 3"), "{text}");
    let html = app.mail_html(&mid).await;
    // The newsletter is part of the address: the person may belong to several.
    let report = format!("{}/admin/campaigns/{id}?newsletter=1", app.base);
    assert!(text.contains(&report), "{text}");
    assert!(html.contains(&format!("href=\"{report}\"")), "{html}");
    assert!(html.contains("3 von 3"), "{html}");
    app.wait_for_delivery_pass().await;
    let subject = format!("Versand abgeschlossen: {betreff}");
    let reports = app.mails_an(&bericht_an).await;
    assert_eq!(
        reports
            .iter()
            .filter(|m| m["Subject"] == subject.as_str())
            .count(),
        1,
        "genau eine Rückmeldung"
    );
}

#[tokio::test]
async fn h_drosselung_je_minute() {
    let app = start_with(None, None, &[("NEWSLETTER_SEND_PER_MINUTE", "2")]).await;
    let mut an = vec![];
    for i in 0..5 {
        let e = unique(&format!("drossel{i}"));
        app.kontakt(&e, "subscribed").await;
        an.push(e);
    }
    let id = app.newsletter("Gedrosselt");
    app.freigeben(&id).await;
    app.warte_auf_bericht(&id, |b| b["sent"] == 2).await;
    // Further passes may not send anything more within this minute.
    app.wait_for_delivery_pass().await;
    let b = app.bericht(&id);
    assert_eq!(
        (b["sent"].as_u64(), b["pending"].as_u64()),
        (Some(2), Some(3)),
        "{b}"
    );
    let mut gesamt = 0;
    for e in &an {
        gesamt += app.mails_an(e).await.len();
    }
    assert_eq!(gesamt, 2);
}

#[tokio::test]
async fn i_neustart_mitten_im_versand_sendet_nicht_doppelt() {
    let erst = start_with(None, None, &[("NEWSLETTER_SEND_PER_MINUTE", "2")]).await;
    let mut an = vec![];
    for i in 0..5 {
        let e = unique(&format!("neustart{i}"));
        erst.kontakt(&e, "subscribed").await;
        an.push(e);
    }
    let id = erst.newsletter("Neustart");
    erst.freigeben(&id).await;
    erst.warte_auf_bericht(&id, |b| b["sent"] == 2).await;
    let db = erst.db.clone();
    drop(erst); // Programm hart beenden (SIGKILL)
    // Die Grenzen stehen seit dem ersten Start am Mailserver (die Umgebung zählt nur einmal): dort aufheben.
    let zweit = start_with(Some(db), None, &[]).await;
    sqlx::query("UPDATE mailserver SET pro_minute = 0")
        .execute(zweit.store.pool())
        .await
        .unwrap();
    let b = zweit
        .warte_auf_bericht(&id, |b| b["status"] == "done")
        .await;
    assert_eq!(b["sent"], 5, "{b}");
    for e in &an {
        assert_eq!(zweit.mails_an(e).await.len(), 1, "{e}");
    }
}

/// Kleiner SMTP-Server, der jeden Empfänger endgültig ablehnt (550).
async fn ablehnender_smtp() -> String {
    use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = l.local_addr().unwrap().to_string();
    tokio::spawn(async move {
        loop {
            let Ok((s, _)) = l.accept().await else { return };
            tokio::spawn(async move {
                let (r, mut w) = s.into_split();
                let mut r = BufReader::new(r).lines();
                let _ = w.write_all(b"220 test ESMTP\r\n").await;
                while let Ok(Some(line)) = r.next_line().await {
                    let cmd = line.to_ascii_uppercase();
                    let antwort: &[u8] = if cmd.starts_with("EHLO") || cmd.starts_with("HELO") {
                        b"250 test\r\n"
                    } else if cmd.starts_with("RCPT") {
                        b"550 5.1.1 Postfach unbekannt\r\n"
                    } else if cmd.starts_with("QUIT") {
                        let _ = w.write_all(b"221 tschuess\r\n").await;
                        return;
                    } else {
                        b"250 ok\r\n"
                    };
                    if w.write_all(antwort).await.is_err() {
                        return;
                    }
                }
            });
        }
    });
    addr
}

#[tokio::test]
async fn j_endgueltiger_fehler_im_bericht() {
    let smtp = ablehnender_smtp().await;
    let app = start_with(None, Some(smtp), &[("NEWSLETTER_SEND_PER_MINUTE", "0")]).await;
    let e = unique("abgelehnt");
    app.kontakt(&e, "subscribed").await;
    let id = app.newsletter("Abgelehnt");
    // Dieser Mailserver lehnt auch die Test-Mail ab; hier geht es nur um den Bericht.
    app.store
        .approve_campaign(id.parse().unwrap(), chrono::Utc::now())
        .await
        .unwrap();
    let b = app.warte_auf_bericht(&id, |b| b["status"] == "done").await;
    assert_eq!(b["sent"], 0, "{b}");
    assert_eq!(b["failed"][0]["email"], e.as_str(), "{b}");
    let fehler = b["failed"][0]["error"].as_str().unwrap();
    assert!(
        fehler.contains("550") || fehler.contains("Postfach unbekannt"),
        "{fehler}"
    );
}

#[tokio::test]
async fn k_test_mail_nur_an_eine_adresse() {
    let app = start().await;
    let abonnent = unique("nichttest");
    app.kontakt(&abonnent, "subscribed").await;
    let pruefer = unique("pruefer");
    let id = app.newsletter("Probelauf");
    app.cli(&["test", &id, &pruefer]);
    let mid = app.mail_id(&pruefer, "[Test] Probelauf").await;
    assert!(
        app.mail_text(&mid)
            .await
            .contains("hier sind unsere Neuigkeiten")
    );
    assert!(
        app.mails_an(&abonnent).await.is_empty(),
        "Test-Mail an Abonnenten"
    );
    assert_eq!(app.mails_an(&pruefer).await.len(), 1);
    let b = app.bericht(&id);
    assert_eq!(
        (b["status"].as_str(), b["total"].as_u64()),
        (Some("draft"), Some(0)),
        "{b}"
    );
    // Auch über die Kommandozeile keine Freigabe ohne den Code der Test-Mail.
    let (ok, _, err) = app.cli_roh(&["approve", &id]);
    assert!(!ok && err.contains("Freigabe-Code"), "{err}");
    let (ok, _, err) = app.cli_roh(&["approve", &id, "000000"]);
    assert!(!ok && err.contains("Freigabe-Code"), "{err}");
    let code = code_aus(&app.mail_text(&mid).await);
    assert_eq!(app.cli(&["approve", &id, &code]), "1");
}

// ---------------------------------------------------------------------------------------------
// Import aus Mailchimp (erfundene Exportdateien unter tests/fixtures/mailchimp)

fn fixture(name: &str) -> String {
    format!(
        "{}/tests/fixtures/mailchimp/{name}",
        env!("CARGO_MANIFEST_DIR")
    )
}

impl App {
    /// Ruft `newsletter import mailchimp …` auf; liefert Erfolg, Ausgabe und Fehlerausgabe.
    fn import(&self, args: &[&str]) -> (bool, String, String) {
        let out = program_command()
            .env("DATABASE_URL", &self.db)
            .env("RUST_LOG", "warn")
            .args(["import", "mailchimp"])
            .args(args)
            .output()
            .expect("Unterkommando starten");
        (
            out.status.success(),
            String::from_utf8_lossy(&out.stdout).to_string(),
            String::from_utf8_lossy(&out.stderr).to_string(),
        )
    }

    fn import_json(&self, extra: &[&str]) -> Value {
        let (a, b, c) = (
            fixture("angemeldet.csv"),
            fixture("abgemeldet.csv"),
            fixture("bereinigt.csv"),
        );
        let mut args = vec![
            "--angemeldet",
            a.as_str(),
            "--abgemeldet",
            b.as_str(),
            "--bereinigt",
            c.as_str(),
            "--zeitzone",
            "Europe/Berlin",
            "--json",
        ];
        args.extend_from_slice(extra);
        let (ok, out, err) = self.import(&args);
        assert!(ok, "import: {err}\n{out}");
        serde_json::from_str(&out).unwrap_or_else(|e| panic!("kein JSON ({e}): {out}"))
    }

    /// Entfernt in Mailpit nur die Mails an diese Adressen (die Fixture-Adressen sind fest).
    async fn mails_loeschen(&self, an: &[&str]) {
        for to in an {
            let q = url::form_urlencoded::byte_serialize(format!("to:\"{to}\"").as_bytes())
                .collect::<String>();
            self.http
                .delete(format!("{}/api/v1/search?query={q}", self.mailpit))
                .send()
                .await
                .unwrap();
        }
    }

    async fn alle_kontakte(&self) -> Vec<Contact> {
        let mails: Vec<String> = sqlx::query_scalar("SELECT email FROM contacts ORDER BY id")
            .fetch_all(self.store.pool())
            .await
            .unwrap();
        let mut v = vec![];
        for m in mails {
            v.push(self.contact(&m).await);
        }
        v
    }
}

const IMPORT_AKTIV: [&str; 5] = [
    "import-anna@example.test",
    "import-bert@example.test",
    "import-clara@example.test",
    "import-hanna@example.test",
    "import-gustav@example.test",
];
const IMPORT_INAKTIV: [&str; 3] = [
    "import-dora@example.test",
    "import-emil@example.test",
    "import-frieda@example.test",
];

#[tokio::test]
async fn l_import_aus_mailchimp_trockenlauf_lauf_wiederholung_und_versand() {
    let app = start_with(None, None, &[("NEWSLETTER_SEND_PER_MINUTE", "0")]).await;
    app.mails_loeschen(&IMPORT_AKTIV).await;
    app.mails_loeschen(&IMPORT_INAKTIV).await;
    // Vorher: über das Formular angemeldet (nach der Abmeldung in Mailchimp) und ein wartender Kontakt.
    sqlx::query(
        "INSERT INTO contacts (email, status, source, signup_at, signup_ip, confirmed_at, confirm_ip, unsubscribe_token) \
         VALUES ('import-gustav@example.test', 'subscribed', 'website', '2026-01-01 09:00:00', '198.51.100.1', \
         '2026-01-01 09:05:00', '198.51.100.2', ?)",
    )
    .bind(newsletter::links::new_token())
    .execute(app.store.pool())
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO contacts (email, status, source, signup_at, confirm_token, confirm_expires_at, unsubscribe_token) \
         VALUES ('import-hanna@example.test', 'pending', 'website', '2026-11-30 09:00:00', ?, '2026-12-07 09:00:00', ?)",
    )
    .bind(newsletter::links::new_token())
    .bind(newsletter::links::new_token())
    .execute(app.store.pool())
    .await
    .unwrap();
    let vorher = app.alle_kontakte().await;

    // (a) Trockenlauf: nichts gespeichert, Bericht stimmt.
    let (a, b, c) = (
        fixture("angemeldet.csv"),
        fixture("abgemeldet.csv"),
        fixture("bereinigt.csv"),
    );
    let (ok, text, err) = app.import(&[
        "--angemeldet",
        &a,
        "--abgemeldet",
        &b,
        "--bereinigt",
        &c,
        "--zeitzone",
        "Europe/Berlin",
    ]);
    assert!(ok, "{err}");
    assert!(text.contains("Trockenlauf – nichts gespeichert"), "{text}");
    assert!(text.contains("angemeldet.csv Zeile 5: k…"), "{text}");
    let tr = app.import_json(&[]);
    assert_eq!(
        app.alle_kontakte().await,
        vorher,
        "Trockenlauf schreibt nichts"
    );
    assert_eq!(tr["gespeichert"], false);
    assert_eq!(
        tr["dateien"],
        json!([
            {"art": "angemeldet", "datei": "angemeldet.csv", "zeilen": 7},
            {"art": "abgemeldet", "datei": "abgemeldet.csv", "zeilen": 3},
            {"art": "bereinigt", "datei": "bereinigt.csv", "zeilen": 1}
        ])
    );
    assert_eq!(
        tr["neu"],
        json!({"subscribed": 3, "unsubscribed": 2, "cleaned": 1})
    );
    assert_eq!(tr["geaendert"], json!({"pending -> subscribed": 1}));
    assert_eq!(tr["unveraendert"], 1);
    assert_eq!(tr["doppelte"], 2);
    assert_eq!(tr["ohne_bestaetigungszeit"], 1);
    assert_eq!(tr["aktiv_geblieben"], 1);
    assert_eq!(
        tr["uebersprungen"],
        json!([{"datei": "angemeldet.csv", "zeile": 5, "adresse": "k…", "grund": "ungültige Adresse"}])
    );
    assert_eq!(
        tr["leer_gelassen"],
        json!([{"datei": "angemeldet.csv", "zeile": 6, "adresse": "i…@example.test", "grund": "OPTIN_TIME nicht lesbar"}])
    );

    // (b) Echter Lauf: Zustände, Nachweis und Tokens stimmen; keine Mail.
    let echt = app.import_json(&["--ausfuehren"]);
    assert_eq!(echt["gespeichert"], true);
    let mut tr2 = tr.clone();
    tr2["gespeichert"] = json!(true);
    assert_eq!(echt, tr2, "Trockenlauf und Lauf zählen gleich");
    let anna = app.contact("import-anna@example.test").await;
    assert_eq!(anna.email, "import-anna@example.test");
    assert_eq!(anna.status, "subscribed");
    assert_eq!(anna.source, "mailchimp-import");
    assert_eq!(
        anna.consent_text_version.as_deref(),
        Some("mailchimp-import")
    );
    assert_eq!(
        anna.signup_at.unwrap().to_string(),
        "2024-07-01 10:00:00",
        "Europe/Berlin → UTC"
    );
    assert_eq!(anna.signup_ip.as_deref(), Some("192.0.2.11"));
    assert_eq!(
        anna.confirmed_at.unwrap().to_string(),
        "2024-07-01 10:05:00"
    );
    assert_eq!(anna.confirm_ip.as_deref(), Some("192.0.2.12"));
    assert_eq!(
        app.contact("import-bert@example.test").await.confirmed_at,
        None
    );
    assert_eq!(
        app.contact("import-clara@example.test").await.signup_at,
        None
    );
    let gustav = app.contact("import-gustav@example.test").await;
    assert_eq!(
        (gustav.status.as_str(), gustav.source.as_str()),
        ("subscribed", "website")
    );
    let hanna = app.contact("import-hanna@example.test").await;
    assert_eq!(hanna.status, "subscribed");
    assert_eq!(hanna.confirm_expires_at, None);
    for (e, s) in [
        ("import-dora@example.test", "unsubscribed"),
        ("import-emil@example.test", "unsubscribed"),
        ("import-frieda@example.test", "cleaned"),
    ] {
        assert_eq!(app.contact(e).await.status, s, "{e}");
    }
    assert_eq!(
        app.contact("import-emil@example.test")
            .await
            .unsubscribed_at
            .unwrap()
            .to_string(),
        "2025-03-01 09:00:00"
    );
    let alle = app.alle_kontakte().await;
    assert_eq!(alle.len(), 8);
    for k in &alle {
        assert_eq!(
            k.unsubscribe_token.as_ref().map(String::len),
            Some(43),
            "{}",
            k.email
        );
    }
    for e in IMPORT_AKTIV.iter().chain(IMPORT_INAKTIV.iter()) {
        assert!(
            app.mails_an(e).await.is_empty(),
            "Import schickt keine Mail an {e}"
        );
    }

    // (c) Zweiter Lauf: alles unverändert, Datenbank identisch.
    let nochmal = app.import_json(&["--ausfuehren"]);
    assert_eq!(
        nochmal["neu"],
        json!({"subscribed": 0, "unsubscribed": 0, "cleaned": 0})
    );
    assert_eq!(nochmal["geaendert"], json!({}));
    assert_eq!(nochmal["unveraendert"], 8);
    assert_eq!(app.alle_kontakte().await, alle);

    // (d) Newsletter: Mails nur an die aktiven Kontakte.
    let id = app.newsletter("Neuigkeiten nach dem Import");
    assert_eq!(app.freigeben(&id).await, "5");
    let bericht = app.warte_auf_bericht(&id, |b| b["status"] == "done").await;
    assert_eq!(bericht["sent"], 5, "{bericht}");
    for e in IMPORT_AKTIV {
        let m = app.mails_an(e).await;
        assert_eq!(m.len(), 1, "{e}: {m:?}");
        assert_eq!(m[0]["Subject"], "Neuigkeiten nach dem Import");
    }
    for e in IMPORT_INAKTIV {
        assert!(
            app.mails_an(e).await.is_empty(),
            "Mail an inaktiven Kontakt {e}"
        );
    }
}

#[tokio::test]
async fn m_import_kaputte_datei_speichert_nichts() {
    let app = start().await;
    let (a, k) = (fixture("angemeldet.csv"), fixture("kaputt.csv"));
    let (ok, out, err) = app.import(&["--angemeldet", &a, "--abgemeldet", &k, "--ausfuehren"]);
    assert!(!ok, "Exit-Code ≠ 0 erwartet: {out}");
    assert!(
        err.contains("kaputt.csv") && err.contains("Zeile 3"),
        "{err}"
    );
    assert!(app.alle_kontakte().await.is_empty(), "nichts gespeichert");
    // Ohne Datei ist der Aufruf ein Fehler.
    let (ok, _, err) = app.import(&["--ausfuehren"]);
    assert!(!ok && err.contains("--angemeldet"), "{err}");
}

// ---------------------------------------------------------------------------------------------
// Echte Leser-IP hinter eigenen Proxys

/// Startet das Programm mit ungültiger Konfiguration; erwartet Abbruch und liefert die Ausgabe.
async fn start_scheitert(extra: &[(&str, &str)]) -> String {
    let mut child = Proc(
        program_command()
            .env("NEWSLETTER_LISTEN", format!("127.0.0.1:{}", free_port()))
            .env("DATABASE_URL", testdb::fresh_url().await)
            .env("NEWSLETTER_ENCRYPTION_KEY", SCHLUESSEL)
            .env("NEWSLETTER_PUBLIC_URL", "http://localhost:8080")
            .envs(extra.iter().copied())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("Programm starten"),
    );
    let mut st = None;
    for _ in 0..600 {
        if let Some(s) = child.0.try_wait().unwrap() {
            st = Some(s);
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    let st = st.unwrap_or_else(|| panic!("{extra:?}: Programm läuft weiter"));
    assert!(!st.success(), "{extra:?}: Exit-Code {st}");
    use std::io::Read;
    let mut out = String::new();
    child
        .0
        .stdout
        .take()
        .unwrap()
        .read_to_string(&mut out)
        .unwrap();
    child
        .0
        .stderr
        .take()
        .unwrap()
        .read_to_string(&mut out)
        .unwrap();
    out
}

impl App {
    /// Trägt Angaben des ersten Kunden ein, wie es die Verwaltung unter „Einstellungen“ tut.
    async fn kunde_setzen(&self, a: newsletter::customer::CustomerSettings) {
        newsletter::customer::save_settings(
            &self.store,
            &a,
            &newsletter::encryption::EncryptionKey::from_text(SCHLUESSEL).unwrap(),
            None,
            chrono::Utc::now(),
        )
        .await
        .unwrap();
    }

    async fn pruefadressen(&self, liste: &str) {
        self.kunde_setzen(newsletter::customer::CustomerSettings {
            pruefadressen: Some(liste.into()),
            ..Default::default()
        })
        .await;
    }

    async fn rueckmeldung(&self, liste: &str) {
        self.kunde_setzen(newsletter::customer::CustomerSettings {
            rueckmeldung_an: Some(liste.into()),
            ..Default::default()
        })
        .await;
    }

    /// Schalter der Installation setzen, wie es der Superadmin unter „Server“ tut.
    async fn foto_quellen(&self, liste: &str) {
        newsletter::installation::Installation::laden(&self.store)
            .await
            .unwrap()
            .setzen(
                &self.store,
                &newsletter::installation::Aenderung {
                    foto_quellen: Some(liste.into()),
                    ..Default::default()
                },
                &self.base,
                None,
                chrono::Utc::now(),
            )
            .await
            .unwrap();
    }

    async fn anmelden_mit_xff(&self, email: &str, xff: &str) {
        let r = self
            .http
            .post(format!("{}/api/subscribe", self.base))
            .header("x-forwarded-for", xff)
            .json(&json!({"email": email, "einwilligung": true}))
            .send()
            .await
            .unwrap();
        assert_eq!(r.status(), 200);
    }
}

#[tokio::test]
async fn n_leser_ip_hinter_vertrauenswuerdigem_proxy() {
    // Der Test verbindet sich von 127.0.0.1 und spielt damit den eigenen Proxy: Verbindungen aus privaten
    // Netzen gelten ohne Eintrag als Proxy (die Zusätze aus der Verwaltung sind nur für öffentliche Proxys).
    let app = start().await;
    let e = unique("proxy");
    app.anmelden_mit_xff(&e, "203.0.113.200, 198.51.100.77, 10.1.2.3")
        .await;
    assert_eq!(
        app.contact(&e).await.signup_ip.as_deref(),
        Some("198.51.100.77")
    );
    // Direkt aus dem Internet zählt der Header nie: siehe Test `proxy_netz_wird_automatisch_erkannt`.
}

/// Einwilligungsnachweis mit echter Leser-IP, auch wenn der Server der Website die Anmeldung
/// weiterreicht (Konzept 3.5 c). Der Test spielt den eigenen Reverse-Proxy (Verbindung von 127.0.0.1),
/// der seinen Absender an `X-Forwarded-For` anhängt; `192.0.2.10` ist der eingetragene Website-Server.
#[tokio::test]
async fn n2_weitergereichte_anmeldung_ueber_den_website_server() {
    let app = start_with(
        None,
        None,
        &[("NEWSLETTER_TRUSTED_PROXIES", "127.0.0.1, ::1, 192.0.2.10")],
    )
    .await;

    // Direkt: Der Leser kommt selbst über den Proxy; ein vorangestellter falscher Eintrag zählt nicht.
    let e = unique("direkt");
    app.anmelden_mit_xff(&e, "203.0.113.66, 198.51.100.20")
        .await;
    assert_eq!(
        app.contact(&e).await.signup_ip.as_deref(),
        Some("198.51.100.20")
    );

    // Weitergereicht: Der Website-Server setzt die Adresse des Lesers, der Proxy hängt den
    // Website-Server an. Gespeichert wird der Leser, auch wenn dieser selbst einen Header mitschickt.
    let e = unique("weitergereicht");
    app.anmelden_mit_xff(&e, "198.51.100.30, 192.0.2.10").await;
    assert_eq!(
        app.contact(&e).await.signup_ip.as_deref(),
        Some("198.51.100.30")
    );
    let e = unique("weitergereicht-mit-eigenem-header");
    app.anmelden_mit_xff(&e, "203.0.113.66, 198.51.100.31, 192.0.2.10")
        .await;
    assert_eq!(
        app.contact(&e).await.signup_ip.as_deref(),
        Some("198.51.100.31")
    );

    // Gefälscht: Ein nicht eingetragener Server gibt sich als Weiterleitung aus. Seine Angabe wird
    // abgewiesen, gespeichert wird seine eigene Adresse.
    let e = unique("gefaelscht");
    app.anmelden_mit_xff(&e, "198.51.100.40, 192.0.2.99").await;
    assert_eq!(
        app.contact(&e).await.signup_ip.as_deref(),
        Some("192.0.2.99")
    );
}

// ---------------------------------------------------------------------------------------------
// One rule, one place: import time zone, unsubscribe, images (card B30C77D5)

/// `signup_at` of the first fixture contact; its export time is 12:00 in summer.
async fn anna_signup(app: &App) -> String {
    sqlx::query_scalar(
        "SELECT DATE_FORMAT(signup_at, '%H:%i') FROM contacts WHERE email = 'import-anna@example.test'",
    )
    .fetch_one(&sqlx::MySqlPool::connect(&app.db).await.unwrap())
    .await
    .unwrap()
}

#[tokio::test]
async fn import_without_time_zone_means_berlin_on_command_line_and_assistant() {
    let app = start().await;
    let file = fixture("angemeldet.csv");
    let (ok, out, err) = app.import(&["--angemeldet", &file, "--ausfuehren"]);
    assert!(ok, "{err}\n{out}");
    assert_eq!(anna_signup(&app).await, "10:00", "command line");

    let app = start().await;
    let folder = format!("{}/tests/fixtures/mailchimp", env!("CARGO_MANIFEST_DIR"));
    let mut mcp = app.mcp(&[("NEWSLETTER_MCP_IMPORT_DIR", &folder)]);
    let mut args = json!({"angemeldet": "angemeldet.csv"});
    let (err, text, d) = mcp.werkzeug("import_mailchimp", args.clone());
    assert!(!err, "{text}");
    args["ausfuehren_code"] = d["ausfuehren_code"].clone();
    let (err, text, _) = mcp.werkzeug("import_mailchimp", args);
    assert!(!err, "{text}");
    assert_eq!(anna_signup(&app).await, "10:00", "assistant");
}

#[tokio::test]
async fn unsubscribe_link_closes_an_open_request_and_command_line_rejects_bad_images() {
    let app = start().await;
    let token = app.kontakt("open-request@example.test", "subscribed").await;
    let pool = sqlx::MySqlPool::connect(&app.db).await.unwrap();
    sqlx::query("UPDATE contacts SET request_at = NOW(), request_source = 'e2e'")
        .execute(&pool)
        .await
        .unwrap();
    let r = reqwest::Client::new()
        .post(format!("{}/api/unsubscribe", app.base))
        .header("content-type", "application/json")
        .body(json!({"token": token}).to_string())
        .send()
        .await
        .unwrap();
    assert!(r.status().is_success(), "{}", r.status());
    let open: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM contacts WHERE request_at IS NOT NULL")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(open, 0);

    let dir = testdb::temp_dir();
    let text = dir.join(format!("nl-img-{}.txt", std::process::id()));
    let html = dir.join(format!("nl-img-{}.html", std::process::id()));
    std::fs::write(&text, "Hallo").unwrap();
    std::fs::write(&html, "<img src=\"data:image/png;base64,AAAA\">").unwrap();
    let (ok, out, err) = app.cli_roh(&[
        "create",
        "--subject",
        "Neu",
        "--text",
        text.to_str().unwrap(),
        "--html",
        html.to_str().unwrap(),
    ]);
    let _ = (std::fs::remove_file(text), std::fs::remove_file(html));
    assert!(!ok && err.contains("https://"), "{out}\n{err}");
}

/// B2/B4 (acceptance f-1bd7d90f): the rule reads the real `src` attribute, and every way in says the same thing.
#[tokio::test]
async fn image_rule_reads_the_real_src_on_command_line_and_assistant() {
    const MESSAGE: &str = "Jedes Bild braucht eine Adresse, die mit https:// beginnt";
    let good = "<img srcset=\"https://example.test/a.jpg 2x\" src=\"https://example.test/a.jpg\">";
    let bad = "<img data-src=\"https://example.test/a.jpg\" src=\"data:image/png;base64,AAAA\">";
    let app = start().await;
    let dir = testdb::temp_dir();
    let text = dir.join(format!("nl-src-{}.txt", std::process::id()));
    let html = dir.join(format!("nl-src-{}.html", std::process::id()));
    std::fs::write(&text, "Hallo").unwrap();
    let create = |body: &str| {
        std::fs::write(&html, body).unwrap();
        app.cli_roh(&[
            "create",
            "--subject",
            "Neu",
            "--text",
            text.to_str().unwrap(),
            "--html",
            html.to_str().unwrap(),
        ])
    };
    let accepted = create(good);
    let refused = create(bad);
    let _ = (std::fs::remove_file(&text), std::fs::remove_file(&html));
    assert!(accepted.0, "{}\n{}", accepted.1, accepted.2);
    assert!(
        !refused.0 && refused.2.contains(MESSAGE),
        "{}\n{}",
        refused.1,
        refused.2
    );

    let mut mcp = app.mcp(&[]);
    let draft = |body: &str| json!({"betreff": "Neu", "text": "Hallo", "html": body});
    let (err, answer, _) = mcp.werkzeug("entwurf_speichern", draft(good));
    assert!(!err, "{answer}");
    let (err, answer, _) = mcp.werkzeug("entwurf_speichern", draft(bad));
    assert!(err && answer.contains(MESSAGE), "{answer}");
}

// ---------------------------------------------------------------------------------------------
// Bedienung durch den Assistenten: MCP über stdio (`newsletter mcp`), JSON-RPC je Zeile

/// Ein laufender MCP-Server als Kindprozess; Antworten kommen über einen Lesefaden.
struct Mcp {
    _child: Proc,
    stdin: std::process::ChildStdin,
    zeilen: std::sync::mpsc::Receiver<String>,
    naechste_id: u64,
}

impl Mcp {
    fn senden(&mut self, v: &Value) {
        use std::io::Write;
        writeln!(self.stdin, "{v}").unwrap();
        self.stdin.flush().unwrap();
    }

    /// Anfrage senden und die Antwort mit derselben ID abwarten (höchstens 20 s).
    fn anfrage(&mut self, method: &str, params: Value) -> Value {
        self.naechste_id += 1;
        let id = self.naechste_id;
        self.senden(&json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}));
        loop {
            let z = self
                .zeilen
                .recv_timeout(Duration::from_secs(20))
                .unwrap_or_else(|_| panic!("keine Antwort auf {method}"));
            let v: Value =
                serde_json::from_str(&z).unwrap_or_else(|e| panic!("kein JSON ({e}): {z}"));
            assert_eq!(v["jsonrpc"], "2.0", "{v}");
            if v["id"] == id {
                return v;
            }
        }
    }

    /// Werkzeug aufrufen; liefert (Fehler?, Text, strukturierte Daten).
    fn werkzeug(&mut self, name: &str, args: Value) -> (bool, String, Value) {
        let v = self.anfrage("tools/call", json!({"name": name, "arguments": args}));
        let r = &v["result"];
        assert!(r.is_object(), "kein Ergebnis: {v}");
        (
            r["isError"].as_bool().unwrap_or(false),
            r["content"][0]["text"]
                .as_str()
                .unwrap_or_default()
                .to_string(),
            r["structuredContent"].clone(),
        )
    }
}

impl App {
    /// Startet `newsletter mcp` mit derselben Konfiguration und führt die Begrüßung durch.
    fn mcp(&self, extra: &[(&str, &str)]) -> Mcp {
        let mut child = program(&self.db, &self.base)
            .envs(extra.iter().copied())
            .arg("mcp")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()
            .expect("MCP-Server starten");
        let stdin = child.stdin.take().unwrap();
        let stdout = child.stdout.take().unwrap();
        let (tx, zeilen) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            use std::io::BufRead;
            for z in std::io::BufReader::new(stdout).lines() {
                let Ok(z) = z else { return };
                if tx.send(z).is_err() {
                    return;
                }
            }
        });
        let mut m = Mcp {
            _child: Proc(child),
            stdin,
            zeilen,
            naechste_id: 0,
        };
        let v = m.anfrage(
            "initialize",
            json!({"protocolVersion": "2025-06-18", "capabilities": {},
                   "clientInfo": {"name": "e2e", "version": "1"}}),
        );
        assert_eq!(v["result"]["protocolVersion"], "2025-06-18", "{v}");
        assert_eq!(v["result"]["serverInfo"]["name"], "newsletter", "{v}");
        assert!(v["result"]["capabilities"]["tools"].is_object(), "{v}");
        // Die Anleitung sagt, wie Leser auf die Liste kommen, damit der Assistent keinen Weg erfindet.
        let anl = v["result"]["instructions"].as_str().unwrap_or_default();
        assert!(anl.contains("Anmeldung auf der Website"), "{anl}");
        // Keine feste Dauer (kleine Listen sind in Minuten durch); der Import widerspricht nicht.
        assert!(!anl.contains("über Stunden"), "{anl}");
        assert!(
            anl.contains("außer der einmaligen Übernahme aus Mailchimp"),
            "{anl}"
        );
        m.senden(&json!({"jsonrpc": "2.0", "method": "notifications/initialized"}));
        m
    }
}

/// Card 4E74AE45: the assistant sets the status line of the signup protection; the running program tells the widget of a
/// form, and the served script carries the code that asks.
#[tokio::test]
async fn status_line_set_by_the_assistant_reaches_the_widget() {
    let app = start().await;
    let mut mcp = app.mcp(&[]);
    let (err, text, _) = mcp.werkzeug("optin_way_save", json!({"name": "Footer"}));
    assert!(!err, "{text}");
    let (err, text, d) = mcp.werkzeug("signup_protection", json!({}));
    assert!(!err && text.contains("Statuszeile: versteckt"), "{text}");
    assert_eq!(d["status_line"]["value"], "hidden", "{d}");

    let public_id: String = sqlx::query_scalar("SELECT public_id FROM optin_ways")
        .fetch_one(&sqlx::MySqlPool::connect(&app.db).await.unwrap())
        .await
        .unwrap();
    let path = format!("/protection/v1/status-line?form={public_id}");
    let told = async || app.get(&path).await.json::<Value>().await.unwrap()["visible"] == true;
    assert!(!told().await);
    let (err, text, _) = mcp.werkzeug(
        "status_line_save",
        json!({"embed": "Footer", "value": "visible"}),
    );
    assert!(
        !err && text.contains("Formular „Footer“ sichtbar"),
        "{text}"
    );
    assert!(told().await);
    let (err, text, _) = mcp.werkzeug("status_line_save", json!({"value": "default"}));
    assert!(err && text.contains("sichtbar"), "{text}");

    let script = app.get("/protection/api.js").await.text().await.unwrap();
    assert!(script.contains("v1/status-line"), "the served widget asks");
}

#[tokio::test]
async fn assistant_names_a_single_recipient_in_the_singular() {
    let app = start().await;
    app.kontakt(&unique("onereader"), "subscribed").await;
    let tester = unique("onetester");
    app.pruefadressen(&tester).await;
    let mut mcp = app.mcp(&[]);
    let subject = format!("Single {}", &tester[..8]);
    let (err, text, d) = mcp.werkzeug(
        "entwurf_speichern",
        json!({"betreff": subject, "text": "Guten Tag,\n\nNeues.\n"}),
    );
    assert!(!err, "{text}");
    let id = d["id"].as_u64().expect("id");
    let phrase = "1 angemeldeten Empfänger";

    let (err, text, _) = mcp.werkzeug("test_mail_senden", json!({"id": id}));
    assert!(!err && text.contains(phrase), "{text}");
    let mid = app.mail_id(&tester, &format!("[Test] {subject}")).await;
    let mail = app.mail_text(&mid).await;
    assert!(mail.contains(&format!("an {phrase}.")), "{mail}");

    let (err, text, _) = mcp.werkzeug("bericht", json!({"id": id}));
    assert!(!err && text.contains(phrase), "{text}");

    let (err, text, _) = mcp.werkzeug(
        "freigeben",
        json!({"id": id, "freigabe_code": code_aus(&mail)}),
    );
    assert!(!err && text.contains(&format!("für {phrase}.")), "{text}");
}

/// Card 3797971C: without the public address the program must not come up and link to localhost.
#[tokio::test]
async fn start_without_public_url_stops_with_a_clear_message() {
    let out = start_scheitert(&[("NEWSLETTER_PUBLIC_URL", "")]).await;
    assert!(out.contains("NEWSLETTER_PUBLIC_URL fehlt"), "{out}");
}

#[tokio::test]
async fn p_assistent_entwurf_test_mail_freigabe_und_bericht() {
    let app = start_with(None, None, &[("NEWSLETTER_SEND_PER_MINUTE", "0")]).await;
    let leser: Vec<String> = (0..2).map(|i| unique(&format!("mcpleser{i}"))).collect();
    for e in &leser {
        app.kontakt(e, "subscribed").await;
    }
    let weg = unique("mcpweg");
    app.kontakt(&weg, "unsubscribed").await;
    let pruefer = unique("mcppruefer");
    let fremd = unique("mcpfremd");
    app.pruefadressen(&format!(" {pruefer} ,andere@example.test"))
        .await;
    let mut mcp = app.mcp(&[]);

    // Werkzeuge mit Beschreibung; die Freigabe ist als folgenreich markiert.
    let liste = mcp.anfrage("tools/list", json!({}));
    let tools = liste["result"]["tools"].as_array().expect("tools").clone();
    let namen: Vec<&str> = tools.iter().map(|t| t["name"].as_str().unwrap()).collect();
    for n in [
        "entwurf_speichern",
        "test_mail_senden",
        "freigeben",
        "send_reschedule",
        "send_cancel",
        "anhalten",
        "fortsetzen",
        "bericht",
        "campaign_list",
        "import_mailchimp",
        "newsletter_aendern",
        "check_draft",
        "draft_convert_blocks",
    ] {
        assert!(namen.contains(&n), "{n} fehlt: {namen:?}");
    }
    let freigeben = tools.iter().find(|t| t["name"] == "freigeben").unwrap();
    assert_eq!(
        freigeben["annotations"]["destructiveHint"], true,
        "{freigeben}"
    );
    let beschreibung = freigeben["description"].as_str().unwrap();
    assert!(!beschreibung.contains("Nicht rückgängig"), "{beschreibung}");
    assert!(beschreibung.contains("anhalten"), "{beschreibung}");
    assert_eq!(
        mcp.anfrage("gibt/es/nicht", json!({}))["error"]["code"],
        -32601
    );

    let betreff = format!("Neuigkeiten {}", &pruefer[8..14]);
    let (err, text, d) = mcp.werkzeug(
        "entwurf_speichern",
        json!({"betreff": format!("{betreff} (Entwurf)"), "text": "Guten Tag,\n\nerste Fassung.\n"}),
    );
    assert!(!err, "{text}");
    let id = d["id"].as_u64().expect("ID");

    // Ohne Test-Mail keine Freigabe; Test-Mail nur an eingetragene Prüfadressen.
    let (err, text, _) = mcp.werkzeug("freigeben", json!({"id": id, "freigabe_code": "123456"}));
    assert!(err, "Freigabe ohne Test-Mail: {text}");
    let (err, text, _) = mcp.werkzeug("test_mail_senden", json!({"id": id, "adresse": fremd}));
    assert!(err && text.contains("Prüfadresse"), "{text}");
    let (err, text, d) = mcp.werkzeug("test_mail_senden", json!({"id": id, "adresse": pruefer}));
    assert!(!err, "{text}");
    // Den Code kennt nur, wer die Test-Mail gelesen hat; der Assistent bekommt ihn nicht.
    assert!(d.get("freigabe_code").is_none(), "{d}");
    assert!(!text.contains("Freigabe-Code:"), "{text}");
    assert!(text.contains("2 angemeldete Empfänger"), "{text}");
    let mid = app
        .mail_id(&pruefer, &format!("[Test] {betreff} (Entwurf)"))
        .await;
    let test_text = app.mail_text(&mid).await;
    assert!(
        test_text.contains("diesen Code im Chat nennen"),
        "{test_text}"
    );
    let alter_code = code_aus(&test_text);

    // Änderung nach dem Test: der alte Code gilt nicht mehr.
    let (err, text, _) = mcp.werkzeug(
        "entwurf_speichern",
        json!({"id": id, "betreff": betreff, "text": "Guten Tag,\n\nab Januar gilt Neues.\n"}),
    );
    assert!(!err, "{text}");
    let (err, text, _) = mcp.werkzeug("freigeben", json!({"id": id, "freigabe_code": alter_code}));
    assert!(err && text.contains("Test-Mail"), "{text}");
    let (err, text, _) = mcp.werkzeug("test_mail_senden", json!({"id": id, "adresse": pruefer}));
    assert!(!err, "{text}");
    let mid = app.mail_id(&pruefer, &format!("[Test] {betreff}")).await;
    let test_text = app.mail_text(&mid).await;
    assert!(test_text.contains("ab Januar"), "{test_text}");
    assert!(
        test_text.contains("an 2 angemeldete Empfänger"),
        "{test_text}"
    );
    assert!(
        !test_text.contains("token=test"),
        "toter Abmelde-Link:\n{test_text}"
    );
    assert!(
        test_text.contains("nur im echten Newsletter"),
        "{test_text}"
    );
    let code = code_aus(&test_text);
    assert_ne!(code, alter_code);
    assert_eq!(
        app.bericht(&id.to_string())["total"],
        0,
        "vor der Freigabe keine Sendungen"
    );
    for e in &leser {
        assert!(
            app.mails_an(e).await.is_empty(),
            "vor der Freigabe Mail an {e}"
        );
    }
    assert!(app.mails_an(&fremd).await.is_empty());

    // Vor der Freigabe nennt der Bericht die Zahl der Empfänger.
    let (err, text, _) = mcp.werkzeug("bericht", json!({"id": id}));
    assert!(
        !err && text.contains("Entwurf") && text.contains("2 angemeldete Empfänger"),
        "{text}"
    );

    // Freigabe mit dem Code der letzten Test-Mail: alle Angemeldeten, nicht die Abgemeldeten.
    let (err, text, d) = mcp.werkzeug(
        "freigeben",
        json!({"id": id, "freigabe_code": format!(" {code} ")}),
    );
    assert!(!err, "{text}");
    assert_eq!(d["empfaenger"], 2, "{d}");
    assert!(
        !text.contains("kommt automatisch eine Rückmeldung") && text.contains("bericht"),
        "ohne NEWSLETTER_REPORT_TO keine Rückmeldung versprechen: {text}"
    );
    let (err, text2, _) = mcp.werkzeug("test_mail_senden", json!({"id": id, "adresse": pruefer}));
    assert!(
        err && text2.contains("nur für Entwürfe"),
        "Test-Mail nach der Freigabe: {text2}"
    );
    let (err, text, _) = mcp.werkzeug("freigeben", json!({"id": id, "freigabe_code": code}));
    assert!(
        err && text.contains("schon freigegeben") && !text.contains("\"sending\""),
        "zweite Freigabe: {text}"
    );
    let (err, text, _) = mcp.werkzeug(
        "entwurf_speichern",
        json!({"id": id, "betreff": betreff, "text": "zu spät"}),
    );
    assert!(err, "Änderung nach Freigabe: {text}");

    let mut bericht = Value::Null;
    for _ in 0..600 {
        let (err, text, d) = mcp.werkzeug("bericht", json!({"id": id}));
        assert!(!err, "{text}");
        bericht = d;
        if bericht["status"] == "done" {
            assert!(text.contains("2 von 2"), "{text}");
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert_eq!(
        (bericht["sent"].as_u64(), bericht["failed"].clone()),
        (Some(2), json!([])),
        "{bericht}"
    );
    for e in &leser {
        let m = app.mails_an(e).await;
        assert_eq!(m.len(), 1, "{e}: {m:?}");
        assert_eq!(m[0]["Subject"], betreff.as_str());
    }
    assert!(app.mails_an(&weg).await.is_empty(), "Mail an Abgemeldeten");
    assert_eq!(
        app.mails_an(&pruefer).await.len(),
        2,
        "nur die zwei Test-Mails"
    );

    // Ein neues Gespräch findet den Newsletter ohne Nummer über die Liste.
    let mut neu = app.mcp(&[]);
    let (err, text, d) = neu.werkzeug("campaign_list", json!({}));
    assert!(!err, "{text}");
    assert_eq!(d["newsletter"][0]["id"], id, "{d}");
    assert_eq!(d["newsletter"][0]["betreff"], betreff.as_str(), "{d}");
    assert!(
        text.contains(&betreff) && text.contains("fertig") && text.contains("2 von 2"),
        "{text}"
    );
    let (err, text, _) = neu.werkzeug("bericht", json!({"id": 999_999}));
    assert!(
        err && text.contains("gibt es nicht") && text.contains("campaign_list"),
        "{text}"
    );
}

#[tokio::test]
async fn r_assistent_leerer_verteiler_und_fotos() {
    let app = start().await;
    app.kontakt(&unique("leerweg"), "unsubscribed").await;
    let pruefer = unique("leerpruefer");
    app.pruefadressen(&pruefer).await;
    let mut mcp = app.mcp(&[]);

    // Fotos nur als https-Link; eingebettete oder lokale Bilder werden mit Erklärung abgelehnt.
    for src in [
        "data:image/png;base64,AAAA",
        "foto.jpg",
        "http://example.test/foto.jpg",
    ] {
        let (err, text, _) = mcp.werkzeug(
            "entwurf_speichern",
            json!({"betreff": "Mit Foto", "text": "Text", "html": format!("<p>Hallo</p><img src=\"{src}\" alt=\"Foto\">")}),
        );
        assert!(err && text.contains("https://"), "{src}: {text}");
    }
    let (err, text, d) = mcp.werkzeug(
        "entwurf_speichern",
        json!({"betreff": "Leer", "text": "Text",
               "html": "<p>Hallo</p><img src=\"https://example.test/foto.jpg\" alt=\"Foto\">"}),
    );
    assert!(!err, "{text}");
    let id = d["id"].as_u64().unwrap();

    let (err, text, _) = mcp.werkzeug("test_mail_senden", json!({"id": id, "adresse": pruefer}));
    assert!(
        !err && text.contains("keine angemeldeten Kontakte"),
        "{text}"
    );
    let mid = app.mail_id(&pruefer, "[Test] Leer").await;
    let code = code_aus(&app.mail_text(&mid).await);
    let (err, text, _) = mcp.werkzeug("freigeben", json!({"id": id, "freigabe_code": code}));
    assert!(
        err && text.contains("keine angemeldeten Kontakte"),
        "{text}"
    );
    // Der Newsletter ist nicht verbraucht: weiter Entwurf und änderbar.
    assert_eq!(app.bericht(&id.to_string())["status"], "draft");
    let (err, text, _) = mcp.werkzeug(
        "entwurf_speichern",
        json!({"id": id, "betreff": "Leer, zweite Fassung", "text": "Text"}),
    );
    assert!(!err, "{text}");
}

// Mehrere Threads: der ablehnende SMTP-Server läuft im selben Prozess, während der Aufruf blockiert wartet.
#[tokio::test(flavor = "multi_thread")]
async fn t_assistent_test_mail_wenn_der_postausgang_ablehnt() {
    let smtp = ablehnender_smtp().await;
    let app = start_with(None, Some(smtp), &[]).await;
    app.pruefadressen("pruefer@example.test").await;
    let mut mcp = app.mcp(&[]);
    let (err, text, d) = mcp.werkzeug(
        "entwurf_speichern",
        json!({"betreff": "Neuigkeiten", "text": "Guten Tag"}),
    );
    assert!(!err, "{text}");
    let (err, text, _) = mcp.werkzeug(
        "test_mail_senden",
        json!({"id": d["id"], "adresse": "pruefer@example.test"}),
    );
    assert!(err, "{text}");
    assert!(text.contains("Test-Mail ist nicht rausgegangen"), "{text}");
    assert!(text.contains("erneut versuchen"), "{text}");
}

#[tokio::test]
async fn s_assistent_anhalten_und_fortsetzen() {
    let app = start_with(None, None, &[("NEWSLETTER_SEND_PER_MINUTE", "0")]).await;
    let mut leser = vec![];
    for i in 0..30 {
        let e = unique(&format!("pause{i}"));
        app.kontakt(&e, "subscribed").await;
        leser.push(e);
    }
    let pruefer = unique("pausepruefer");
    app.pruefadressen(&pruefer).await;
    app.rueckmeldung("bericht@example.test").await;
    let mut mcp = app.mcp(&[]);
    let (_, _, d) = mcp.werkzeug(
        "entwurf_speichern",
        json!({"betreff": "Anhalten", "text": "Text"}),
    );
    let id = d["id"].as_u64().unwrap();
    let (err, text, _) = mcp.werkzeug("anhalten", json!({"id": id}));
    assert!(
        err && text.contains("Entwurf"),
        "Anhalten vor der Freigabe: {text}"
    );
    mcp.werkzeug("test_mail_senden", json!({"id": id, "adresse": pruefer}));
    let mid = app.mail_id(&pruefer, "[Test] Anhalten").await;
    let code = code_aus(&app.mail_text(&mid).await);
    let (err, text, _) = mcp.werkzeug("freigeben", json!({"id": id, "freigabe_code": code}));
    assert!(!err, "{text}");
    assert!(
        text.contains("Rückmeldung per Mail an bericht@example.test"),
        "{text}"
    );
    let (err, text, _) = mcp.werkzeug("anhalten", json!({"id": id}));
    assert!(!err && text.contains("angehalten"), "{text}");
    app.wait_for_delivery_pass().await;
    let (_, text, b) = mcp.werkzeug("bericht", json!({"id": id}));
    assert_eq!(b["status"], "paused", "{b}");
    assert!(text.contains("angehalten"), "{text}");
    let gesendet = b["sent"].as_u64().unwrap();
    assert!(gesendet < 30, "Anhalten wirkt nicht: {b}");
    app.wait_for_delivery_pass().await;
    assert_eq!(
        app.bericht(&id.to_string())["sent"].as_u64(),
        Some(gesendet),
        "Versand trotz Anhalten"
    );

    let (err, text, _) = mcp.werkzeug("fortsetzen", json!({"id": id}));
    assert!(!err, "{text}");
    let b = app
        .warte_auf_bericht(&id.to_string(), |b| b["status"] == "done")
        .await;
    assert_eq!(b["sent"], 30, "{b}");
    let (err, text, _) = mcp.werkzeug("fortsetzen", json!({"id": id}));
    assert!(err && text.contains("fertig"), "{text}");
}

#[tokio::test]
async fn q_assistent_import_mailchimp_mit_probelauf() {
    let app = start().await;
    let ordner = format!("{}/tests/fixtures/mailchimp", env!("CARGO_MANIFEST_DIR"));
    let mut ohne = app.mcp(&[]);
    let (err, text, _) = ohne.werkzeug("import_mailchimp", json!({"angemeldet": "angemeldet.csv"}));
    assert!(err && text.contains("nicht eingerichtet"), "{text}");

    let mut mcp = app.mcp(&[("NEWSLETTER_MCP_IMPORT_DIR", &ordner)]);
    for pfad in ["../../../Cargo.toml", "/etc/hosts", "fehlt.csv"] {
        let (err, text, _) = mcp.werkzeug("import_mailchimp", json!({"angemeldet": pfad}));
        assert!(err, "{pfad}: {text}");
    }
    let dateien = json!({"angemeldet": "angemeldet.csv", "abgemeldet": "abgemeldet.csv",
                         "bereinigt": "bereinigt.csv", "zeitzone": "Europe/Berlin"});
    let (err, text, d) = mcp.werkzeug("import_mailchimp", dateien.clone());
    assert!(!err, "{text}");
    assert!(text.contains("Trockenlauf"), "{text}");
    assert_eq!(d["gespeichert"], false, "{d}");
    let code = d["ausfuehren_code"].as_str().expect("Code").to_string();
    assert!(
        app.alle_kontakte().await.is_empty(),
        "Probelauf hat gespeichert"
    );

    let mut falsch = dateien.clone();
    falsch["ausfuehren_code"] = json!("falsch");
    let (err, text, _) = mcp.werkzeug("import_mailchimp", falsch);
    assert!(err, "{text}");
    // Ein Code gilt nur für genau diese Dateien und Einstellungen.
    let mut anders = dateien.clone();
    anders["zeitzone"] = json!("UTC");
    anders["ausfuehren_code"] = json!(code);
    let (err, text, _) = mcp.werkzeug("import_mailchimp", anders);
    assert!(err, "{text}");
    assert!(app.alle_kontakte().await.is_empty());

    let mut echt = dateien.clone();
    echt["ausfuehren_code"] = json!(code);
    let (err, text, d) = mcp.werkzeug("import_mailchimp", echt);
    assert!(!err, "{text}");
    assert_eq!(d["gespeichert"], true, "{d}");
    assert_eq!(app.contact(IMPORT_AKTIV[0]).await.status, "subscribed");
    assert_eq!(app.contact(IMPORT_INAKTIV[0]).await.status, "unsubscribed");
}

/// Tags and columns of the export: command line and assistant report the same, a second run changes nothing,
/// nobody gets mail.
#[tokio::test]
async fn mailchimp_import_takes_over_tags_without_mail() {
    let app = start().await;
    let file = fixture("tags.csv");
    let run = |extra: &[&str]| {
        let mut args = vec!["--angemeldet", file.as_str(), "--json"];
        args.extend_from_slice(extra);
        let (ok, out, err) = app.import(&args);
        assert!(ok, "{err}\n{out}");
        serde_json::from_str::<Value>(&out).unwrap()
    };
    let dry = run(&[]);
    assert_eq!(
        dry["tags"],
        json!([
            {"name": "Kurse", "people": 3, "added": 3, "created": true, "blocked": null},
            {"name": "Rundbrief Herbst", "people": 1, "added": 1, "created": true, "blocked": null},
            {"name": "Vortrag, abends", "people": 1, "added": 1, "created": true, "blocked": null}
        ])
    );
    assert_eq!(
        dry["fields"][0],
        json!({"column": "OPTIN_TIME", "people": 3})
    );
    assert!(
        dry["ignored_columns"]
            .as_array()
            .unwrap()
            .contains(&json!("First Name"))
    );
    let count = async |table: &str| -> i64 {
        sqlx::query_scalar(sqlx::AssertSqlSafe(format!("SELECT COUNT(*) FROM {table}")))
            .fetch_one(app.store.pool())
            .await
            .unwrap()
    };
    assert_eq!(count("tags").await + count("contacts").await, 0);

    // The assistant: same file, same numbers.
    let folder = format!("{}/tests/fixtures/mailchimp", env!("CARGO_MANIFEST_DIR"));
    let mut mcp = app.mcp(&[("NEWSLETTER_MCP_IMPORT_DIR", &folder)]);
    let mut args = json!({"angemeldet": "tags.csv"});
    let (err, text, d) = mcp.werkzeug("import_mailchimp", args.clone());
    assert!(!err, "{text}");
    assert_eq!(d["tags"], dry["tags"]);
    assert!(
        text.contains("Kurse (neu): 3, 3") && text.contains("First Name"),
        "{text}"
    );
    args["ausfuehren_code"] = d["ausfuehren_code"].clone();
    let (err, text, d) = mcp.werkzeug("import_mailchimp", args);
    assert!(!err, "{text}");
    assert_eq!(d["tags"], dry["tags"]);
    assert_eq!((count("tags").await, count("contact_tags").await), (3, 5));
    assert_eq!(count("tag_anmeldungen").await, 0);

    let again = run(&["--ausfuehren"]);
    assert_eq!(again["supplemented"], 0, "{again}");
    assert_eq!(again["tags"][0]["added"], 0, "{again}");
    assert_eq!(count("contact_tags").await, 5);
    for e in [
        "tags-anna@example.test",
        "tags-bert@example.test",
        "tags-clara@example.test",
    ] {
        assert!(app.mails_an(e).await.is_empty(), "mail to {e}");
    }
}

/// The sentence the import dialog, the dry run and the assistant show (card BCFD0D25).
const NO_MAIL_NOTICE: &str = "Beim Import werden keine Mails verschickt. Schon freigegebene Newsletter \
                              gehen nicht an die neuen Kontakte.";

/// An approved send that is still open, and an export with addresses no other test uses.
struct ImportWithOpenSend {
    app: App,
    admin: Verwalter,
    campaign: String,
    folder: std::path::PathBuf,
    csv: String,
    imported: Vec<String>,
    recipients: Vec<(u64, u64)>,
}

impl ImportWithOpenSend {
    async fn recipients_now(app: &App) -> Vec<(u64, u64)> {
        sqlx::query_as("SELECT campaign_id, contact_id FROM deliveries ORDER BY 1, 2")
            .fetch_all(app.store.pool())
            .await
            .unwrap()
    }

    async fn new() -> Self {
        // One mail per minute and two recipients: the send cannot finish before it is paused.
        let app = start_with(None, None, &[("NEWSLETTER_SEND_PER_MINUTE", "1")]).await;
        let admin = app.verwalter(&["Verwaltung"]).await;
        app.kontakt(&unique("before-import"), "subscribed").await;
        app.kontakt(&unique("before-import-too"), "subscribed")
            .await;
        let campaign = app.newsletter("Approved before the import");
        app.freigeben(&campaign).await;
        let (s, j) = app
            .v_post(&admin, &format!("campaigns/{campaign}/pause"), json!({}))
            .await;
        assert_eq!(s, 200, "{j}");
        // Lift the limit at the mail server, so the resumed send finishes at once.
        sqlx::query("UPDATE mailserver SET pro_minute = 0")
            .execute(app.store.pool())
            .await
            .unwrap();
        let imported: Vec<String> = ["imp-anna", "imp-bert"].map(unique).into();
        let csv = format!(
            "Email Address,OPTIN_TIME,CONFIRM_TIME,TAGS\n\
             {},2024-07-01 12:00:00,2024-07-01 12:05:00,Kurse\n\
             {},2024-07-01 12:00:00,2024-07-01 12:05:00,Kurse\n",
            imported[0], imported[1]
        );
        let folder = testdb::temp_dir().join(unique("import"));
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("subscribed.csv"), &csv).unwrap();
        let recipients = Self::recipients_now(&app).await;
        assert!(!recipients.is_empty());
        ImportWithOpenSend {
            app,
            admin,
            campaign,
            folder,
            csv,
            imported,
            recipients,
        }
    }

    /// After the imports: same recipient rows, nothing queued, and the resumed send reaches none of the new ones.
    async fn assert_no_mail(self) {
        let app = &self.app;
        let count = async |sql: &'static str| -> i64 {
            sqlx::query_scalar(sql)
                .fetch_one(app.store.pool())
                .await
                .unwrap()
        };
        assert_eq!(count("SELECT COUNT(*) FROM contact_tags").await, 2);
        assert_eq!(count("SELECT COUNT(*) FROM confirmation_queue").await, 0);
        assert_eq!(Self::recipients_now(app).await, self.recipients);
        let (s, j) = app
            .v_post(
                &self.admin,
                &format!("campaigns/{}/resume", self.campaign),
                json!({}),
            )
            .await;
        assert_eq!(s, 200, "{j}");
        app.warte_auf_bericht(&self.campaign, |b| b["status"] == "done")
            .await;
        app.wait_for_outbox().await;
        for email in &self.imported {
            assert!(app.mails_an(email).await.is_empty(), "mail to {email}");
        }
        assert_eq!(Self::recipients_now(app).await, self.recipients);
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

#[tokio::test]
async fn ui_import_sends_no_mail_and_keeps_approved_recipients() {
    let t = ImportWithOpenSend::new().await;
    let body = |execute: bool| {
        json!({"ausfuehren": execute, "zeitzone": "Europe/Berlin",
               "dateien": [{"art": "angemeldet", "name": "subscribed.csv", "inhalt": t.csv}]})
    };
    // Dry run, import, second import.
    for execute in [false, true, true] {
        let (s, j) = t.app.v_post(&t.admin, "import", body(execute)).await;
        assert_eq!(s, 200, "{j}");
        assert_eq!(j["gespeichert"], execute, "{j}");
    }
    t.assert_no_mail().await;
}

#[tokio::test]
async fn mcp_import_sends_no_mail_and_keeps_approved_recipients() {
    let t = ImportWithOpenSend::new().await;
    let folder = t.folder.to_str().unwrap().to_string();
    {
        let mut mcp = t.app.mcp(&[("NEWSLETTER_MCP_IMPORT_DIR", &folder)]);
        // Import and second import, each with its dry run first.
        for _ in 0..2 {
            let mut args = json!({"angemeldet": "subscribed.csv"});
            let (err, text, d) = mcp.werkzeug("import_mailchimp", args.clone());
            assert!(!err, "{text}");
            assert!(text.contains(NO_MAIL_NOTICE), "{text}");
            args["ausfuehren_code"] = d["ausfuehren_code"].clone();
            let (err, text, _) = mcp.werkzeug("import_mailchimp", args);
            assert!(!err, "{text}");
            assert!(text.contains(NO_MAIL_NOTICE), "{text}");
        }
    }
    t.assert_no_mail().await;
}

/// Der Import über den Assistenten wirkt nur auf den gewählten Newsletter (Prüfrunde, Fund S9).
#[tokio::test]
async fn q_assistent_import_wirkt_nur_auf_den_gewaehlten_newsletter() {
    let app = start().await;
    let ordner = format!("{}/tests/fixtures/mailchimp", env!("CARGO_MANIFEST_DIR"));
    let n1: u64 = sqlx::query_scalar("SELECT id FROM newsletters WHERE standard = 1")
        .fetch_one(app.store.pool())
        .await
        .unwrap();
    let n2 = sqlx::query(
        "INSERT INTO newsletters (mandant_id, kennung, name) VALUES (1, 'zweiter', 'Zweiter Newsletter')",
    )
    .execute(app.store.pool())
    .await
    .unwrap()
    .last_insert_id();
    // Gustav steht in der Abmelde-Datei, ist aber nur bei Newsletter 1 angemeldet.
    app.kontakt("import-gustav@example.test", "subscribed")
        .await;
    sqlx::query(
        "DELETE FROM abos WHERE contact_id = (SELECT id FROM contacts WHERE email = 'import-gustav@example.test')",
    )
    .execute(app.store.pool())
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO abos (contact_id, newsletter_id, status) \
         SELECT id, ?, 'subscribed' FROM contacts WHERE email = 'import-gustav@example.test'",
    )
    .bind(n1)
    .execute(app.store.pool())
    .await
    .unwrap();
    let mut mcp = app.mcp(&[("NEWSLETTER_MCP_IMPORT_DIR", &ordner)]);
    let dateien = json!({"angemeldet": "angemeldet.csv", "abgemeldet": "abgemeldet.csv",
                         "bereinigt": "bereinigt.csv", "newsletter": "zweiter"});
    let (err, text, d) = mcp.werkzeug("import_mailchimp", dateien.clone());
    assert!(!err, "{text}");
    let mut echt = dateien.clone();
    echt["ausfuehren_code"] = d["ausfuehren_code"].clone();
    let (err, text, d) = mcp.werkzeug("import_mailchimp", echt);
    assert!(!err, "{text}");
    assert!(d["fremd"].as_u64().unwrap() >= 1, "{d}");
    assert_eq!(
        app.contact("import-gustav@example.test").await.status,
        "subscribed"
    );
    let abos = |email: &'static str| {
        let st = app.store.clone();
        async move {
            sqlx::query_scalar::<_, u64>(
                "SELECT a.newsletter_id FROM abos a JOIN contacts c ON c.id = a.contact_id \
                 WHERE c.email = ? ORDER BY a.newsletter_id",
            )
            .bind(email)
            .fetch_all(st.pool())
            .await
            .unwrap()
        }
    };
    assert_eq!(abos(IMPORT_AKTIV[0]).await, vec![n2]);
    assert_eq!(abos("import-gustav@example.test").await, vec![n1]);
}

#[tokio::test]
async fn w_healthcheck_unterkommando() {
    // Für den Container-Healthcheck: das Abbild enthält weder Shell noch curl.
    let app = start().await;
    let listen = app.base.trim_start_matches("http://").to_string();
    let lauf = |listen: String| {
        program_command()
            .env("NEWSLETTER_LISTEN", listen)
            .arg("healthcheck")
            .output()
            .expect("healthcheck starten")
    };
    let gut = lauf(listen);
    assert!(gut.status.success(), "{gut:?}");
    // Platzhalter-Adresse wie im Container: geprüft wird über die Loopback-Adresse.
    let port = app.base.rsplit(':').next().unwrap();
    let gut = lauf(format!("0.0.0.0:{port}"));
    assert!(gut.status.success(), "{gut:?}");
    let schlecht = lauf(format!("127.0.0.1:{}", free_port()));
    assert!(!schlecht.status.success(), "{schlecht:?}");
}

impl App {
    /// Anzahl der Mails an `to` in Mailpit (ohne Warten).
    async fn mail_count(&self, to: &str) -> u64 {
        let q = url::form_urlencoded::byte_serialize(format!("to:\"{to}\"").as_bytes())
            .collect::<String>();
        let r: Value = self
            .http
            .get(format!("{}/api/v1/search?query={q}", self.mailpit))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        r["messages_count"].as_u64().unwrap()
    }
    async fn post_raw(
        &self,
        path: &str,
        ctype: Option<&str>,
        origin: Option<&str>,
        body: String,
    ) -> reqwest::Response {
        let mut b = self.http.post(format!("{}{path}", self.base)).body(body);
        if let Some(c) = ctype {
            b = b.header("content-type", c);
        }
        if let Some(o) = origin {
            b = b.header("origin", o);
        }
        b.send().await.unwrap()
    }
}

/// F6 (Audit 03.12.): Anfragen fremder Webseiten (text/plain ohne Vorabfrage, fremder Origin) lösen
/// weder Anmeldung noch Mail aus; eigene Oberfläche und Ein-Klick-Abmeldung gehen weiter.
#[tokio::test]
async fn sec_f6_keine_anfragen_fremder_webseiten() {
    let app = start().await;
    let abonniert = unique("f6-abo");
    let welcome = app.subscribe(&abonniert).await;
    let neu = unique("f6-neu");
    let anmelden = json!({"email": neu, "einwilligung": true}).to_string();
    let link = json!({"email": abonniert}).to_string();
    for (pfad, body) in [
        ("/api/subscribe", &anmelden),
        ("/api/unsubscribe-link", &link),
    ] {
        let r = app
            .post_raw(
                pfad,
                Some("text/plain;charset=UTF-8"),
                Some("http://fremd.example.test"),
                body.clone(),
            )
            .await;
        assert_eq!(r.status(), 415, "{pfad}");
        let r = app
            .post_raw(
                pfad,
                Some("application/json"),
                Some("http://fremd.example.test"),
                body.clone(),
            )
            .await;
        assert_eq!(r.status(), 403, "{pfad}");
    }
    app.wait_for_outbox().await;
    assert!(
        app.store.contact_by_email(&neu).await.is_err(),
        "Kontakt angelegt"
    );
    assert_eq!(app.mail_count(&neu).await, 0);
    // Nur Bestätigungs- und Willkommens-Mail, keine Abmelde-Link-Mail.
    assert_eq!(app.mail_count(&abonniert).await, 2);

    // Eigene Oberfläche: gleicher Ursprung mit JSON.
    let r = app
        .post_raw(
            "/api/subscribe",
            Some("application/json"),
            Some(&app.base),
            anmelden,
        )
        .await;
    assert_eq!(r.status(), 200);
    app.mail_id(&neu, "Bitte bestätigen Sie").await;

    // Ein-Klick-Abmeldung aus dem Mail-Programm (Formular, ohne Prüfung) wirkt weiter.
    let headers = app.mail_headers(&welcome).await;
    let lu = headers["List-Unsubscribe"][0].as_str().unwrap();
    let url = lu
        .trim_start_matches('<')
        .split('>')
        .next()
        .unwrap()
        .to_string();
    let r = app
        .http
        .post(&url)
        .header("content-type", "application/x-www-form-urlencoded")
        .header("origin", "null")
        .body("List-Unsubscribe=One-Click")
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 200);
    assert_eq!(app.contact(&abonniert).await.status, "unsubscribed");
}

/// Attrappe eines Mailservers, der jede Mail annimmt, aber erst nach `ms` Millisekunden grüßt.
async fn langsamer_smtp(ms: u64) -> String {
    use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = l.local_addr().unwrap().to_string();
    tokio::spawn(async move {
        loop {
            let Ok((s, _)) = l.accept().await else { return };
            tokio::spawn(async move {
                tokio::time::sleep(Duration::from_millis(ms)).await;
                let (r, mut w) = s.into_split();
                let mut r = BufReader::new(r).lines();
                let _ = w.write_all(b"220 test ESMTP\r\n").await;
                let mut daten = false;
                while let Ok(Some(line)) = r.next_line().await {
                    if daten {
                        if line == "." {
                            daten = false;
                            let _ = w.write_all(b"250 angenommen\r\n").await;
                        }
                        continue;
                    }
                    let cmd = line.to_ascii_uppercase();
                    let antwort: &[u8] = if cmd.starts_with("DATA") {
                        daten = true;
                        b"354 los\r\n"
                    } else if cmd.starts_with("QUIT") {
                        let _ = w.write_all(b"221 tschuess\r\n").await;
                        return;
                    } else {
                        b"250 ok\r\n"
                    };
                    if w.write_all(antwort).await.is_err() {
                        return;
                    }
                }
            });
        }
    });
    addr
}

/// F1 (Audit 03.12.): Antwortzeit und Status verraten nicht, ob eine Adresse abonniert ist,
/// auch nicht bei langsamem oder ausgefallenem Mailserver.
#[tokio::test]
async fn sec_f1_antwort_verraet_keinen_abonnentenstatus() {
    let app = start().await;
    let dabei = unique("f1-dabei");
    app.subscribe(&dabei).await;
    // Gleiche Datenbank, aber Mailserver mit 10 s Verzögerung (Abstand zur Grenze von 5 s, auch unter Last).
    let langsam = start_with(
        Some(app.db.clone()),
        Some(langsamer_smtp(10_000).await),
        &[],
    )
    .await;
    let unbekannt = unique("f1-unbekannt");
    for pfad in ["/api/subscribe", "/api/unsubscribe-link"] {
        let mut antworten = vec![];
        for email in [&dabei, &unbekannt] {
            let t = std::time::Instant::now();
            let r = langsam
                .post_json(pfad, json!({"email": email, "einwilligung": true}))
                .await;
            let d = t.elapsed();
            assert!(d < Duration::from_millis(5000), "{pfad} {email}: {d:?}");
            antworten.push((r.status(), r.text().await.unwrap()));
        }
        assert_eq!(antworten[0], antworten[1], "{pfad}");
        assert_eq!(antworten[0].0, 200, "{pfad}");
    }
    // Die Bestätigungs-Mail ist trotzdem verschickt worden (Kontakt wartet).
    assert_eq!(langsam.contact(&unbekannt).await.status, "pending");

    // Mailserver nicht erreichbar: dieselbe Antwort, kein 503.
    let weg = start_with(
        Some(app.db.clone()),
        Some(format!("127.0.0.1:{}", free_port())),
        &[],
    )
    .await;
    let a = weg
        .post_json(
            "/api/subscribe",
            json!({"email": dabei, "einwilligung": true}),
        )
        .await;
    let b = weg
        .post_json(
            "/api/subscribe",
            json!({"email": unique("f1-neu"), "einwilligung": true}),
        )
        .await;
    let (a, b) = (
        (a.status(), a.text().await.unwrap()),
        (b.status(), b.text().await.unwrap()),
    );
    assert_eq!(a, b);
    assert_eq!(a.0, 200);
}

/// F2 (Audit 03.12.): Wer nur die Adresse kennt, hebt mit einer Neuanmeldung weder die Abmeldung noch
/// ihren Nachweis auf; ein späterer Import mit einer älteren Angemeldet-Datei macht den Kontakt nicht aktiv.
#[tokio::test]
async fn sec_f2_fremde_neuanmeldung_hebt_abmeldung_nicht_auf() {
    let app = start().await;
    let email = unique("f2-opfer");
    let welcome = app.subscribe(&email).await;
    let lu = app.mail_headers(&welcome).await["List-Unsubscribe"][0]
        .as_str()
        .unwrap()
        .to_string();
    let r = app
        .post_json(
            "/api/unsubscribe",
            json!({"token": token(lu.trim_matches(['<', '>']))}),
        )
        .await;
    assert_eq!(r.status(), 200);
    let vorher = app.contact(&email).await;
    assert_eq!(vorher.status, "unsubscribed");

    // Fremde Neuanmeldung (ohne Zugriff aufs Postfach).
    let r = app
        .post_json(
            "/api/subscribe",
            json!({"email": email, "einwilligung": true, "quelle": "fremd"}),
        )
        .await;
    assert_eq!(r.status(), 200);
    let nachher = app.contact(&email).await;
    assert_eq!(nachher.status, "unsubscribed");
    assert_eq!(nachher.unsubscribed_at, vorher.unsubscribed_at);
    assert_eq!(nachher.confirm_ip, vorher.confirm_ip);
    assert_eq!(nachher.signup_ip, vorher.signup_ip);
    assert_eq!(nachher.source, vorher.source);

    // Import einer älteren Mailchimp-Datei, die die Adresse als angemeldet führt.
    let dir = testdb::temp_dir().join(format!("newsletter-f2-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let kopf = |name: &str| {
        std::fs::read_to_string(fixture(name))
            .unwrap()
            .lines()
            .next()
            .unwrap()
            .to_string()
    };
    let an = dir.join("angemeldet.csv");
    std::fs::write(
        &an,
        format!(
            "{}\n{email},F,Zwei,2,2024-07-01 12:00:00,192.0.2.11,2024-07-01 12:05:00,192.0.2.12,,,,,,DE,,2025-01-01 00:00:00,1,abc,,\n",
            kopf("angemeldet.csv")
        ),
    )
    .unwrap();
    let ab = dir.join("abgemeldet.csv");
    std::fs::write(&ab, format!("{}\n", kopf("abgemeldet.csv"))).unwrap();
    let be = dir.join("bereinigt.csv");
    std::fs::write(&be, format!("{}\n", kopf("bereinigt.csv"))).unwrap();
    let (ok, out, err) = app.import(&[
        "--angemeldet",
        an.to_str().unwrap(),
        "--abgemeldet",
        ab.to_str().unwrap(),
        "--bereinigt",
        be.to_str().unwrap(),
        "--ausfuehren",
    ]);
    std::fs::remove_dir_all(&dir).unwrap();
    assert!(ok, "{err}\n{out}");
    assert_eq!(app.contact(&email).await.status, "unsubscribed", "{out}");
}

/// Karte A15787B6: Wer sich abgemeldet hat, bleibt ohne Klick abgemeldet (samt Zeitstempel). Zwei
/// Neuanmeldungen direkt nacheinander schicken genau eine Bestätigungs-Mail; erst deren Link meldet wieder an.
#[tokio::test]
async fn sec_abgemeldet_bleibt_bis_zur_bestaetigung() {
    let app = start().await;
    let email = unique("abgemeldet-neu");
    let abmelden = app.kontakt(&email, "subscribed").await;
    let r = app
        .post_json("/api/unsubscribe", json!({"token": abmelden}))
        .await;
    assert_eq!(r.status(), 200);
    let vorher = app.contact(&email).await;
    assert!(vorher.unsubscribed_at.is_some());

    for _ in 0..2 {
        let r = app
            .post_json(
                "/api/subscribe",
                json!({"email": email, "einwilligung": true}),
            )
            .await;
        assert_eq!(r.status(), 200);
    }
    let mail = app.mail_id(&email, "Bitte bestätigen Sie").await;
    app.wait_for_outbox().await;
    assert_eq!(app.mail_count(&email).await, 1, "genau eine Mail");
    let nachher = app.contact(&email).await;
    assert_eq!(nachher.status, "unsubscribed");
    assert_eq!(nachher.unsubscribed_at, vorher.unsubscribed_at);

    // Der Link der einen Mail gilt und meldet wieder an.
    let text = app.mail_text(&mail).await;
    let link = text
        .split_whitespace()
        .find(|w| w.contains("/confirm"))
        .expect("Bestätigungs-Link");
    let r = app
        .post_json("/api/confirm", json!({"token": token(link)}))
        .await;
    assert_eq!(r.status(), 200);
    let c = app.contact(&email).await;
    assert_eq!(c.status, "subscribed");
    assert_eq!(c.unsubscribed_at, None);
}

/// F3 (Audit 03.12.): Keine Mailflut an eine fremde Adresse: je Empfänger eine Bestätigungs-Mail im
/// Zeitfenster; die Drossel je IP zählt IPv6 je /64.
#[tokio::test]
async fn sec_f3_mailgrenze_je_empfaenger_und_ipv6_je_64() {
    let app = start_with(None, None, &[("NEWSLETTER_TRUSTED_PROXIES", "127.0.0.1")]).await;
    let ziel = unique("f3-ziel");
    // Wechselnde Absender aus verschiedenen /64 (Drossel je IP greift nicht), dieselbe Zieladresse.
    for i in 1..=10 {
        let r = app
            .http
            .post(format!("{}/api/subscribe", app.base))
            .header("x-forwarded-for", format!("2001:db8:{i:x}::1"))
            .json(&json!({"email": ziel, "einwilligung": true}))
            .send()
            .await
            .unwrap();
        assert_eq!(r.status(), 200);
    }
    app.mail_id(&ziel, "Bitte bestätigen Sie").await;
    app.wait_for_outbox().await;
    assert_eq!(app.mail_count(&ziel).await, 1);

    // Wechselnde Adressen aus einem /64: ab der sechsten Anfrage gedrosselt.
    let mut status = vec![];
    for i in 1..=6 {
        let r = app
            .http
            .post(format!("{}/api/subscribe", app.base))
            .header("x-forwarded-for", format!("2001:db8:ff:1::{i:x}"))
            .json(&json!({"email": unique("f3-v6"), "einwilligung": true}))
            .send()
            .await
            .unwrap();
        status.push(r.status().as_u16());
    }
    assert_eq!(status, [200, 200, 200, 200, 200, 429]);
}

/// Log line of `smtp_ohne_starttls` once a connection is over.
const CONNECTION_CLOSED: &str = "<connection closed>";

/// Attrappe eines Mailservers, der Anmeldung (AUTH) anbietet, aber kein STARTTLS, und jede empfangene
/// Zeile mitschreibt.
async fn smtp_ohne_starttls() -> (String, std::sync::Arc<std::sync::Mutex<Vec<String>>>) {
    use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
    let log = std::sync::Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = l.local_addr().unwrap().to_string();
    let log2 = log.clone();
    tokio::spawn(async move {
        loop {
            let Ok((s, _)) = l.accept().await else { return };
            let log = log2.clone();
            tokio::spawn(async move {
                let (r, mut w) = s.into_split();
                let mut r = BufReader::new(r).lines();
                let _ = w.write_all(b"220 test ESMTP\r\n").await;
                let mut daten = false;
                while let Ok(Some(line)) = r.next_line().await {
                    log.lock().unwrap().push(line.clone());
                    if daten {
                        if line == "." {
                            daten = false;
                            let _ = w.write_all(b"250 angenommen\r\n").await;
                        }
                        continue;
                    }
                    let cmd = line.to_ascii_uppercase();
                    let antwort: &[u8] = if cmd.starts_with("EHLO") {
                        b"250-test\r\n250 AUTH PLAIN LOGIN\r\n"
                    } else if cmd.starts_with("AUTH") {
                        b"235 ok\r\n"
                    } else if cmd.starts_with("DATA") {
                        daten = true;
                        b"354 los\r\n"
                    } else if cmd.starts_with("QUIT") {
                        let _ = w.write_all(b"221 tschuess\r\n").await;
                        break;
                    } else {
                        b"250 ok\r\n"
                    };
                    if w.write_all(antwort).await.is_err() {
                        break;
                    }
                }
                log.lock().unwrap().push(CONNECTION_CLOSED.into());
            });
        }
    });
    (addr, log)
}

/// F4 (Audit 03.12.): Ohne TLS gehen weder Zugangsdaten noch Mails an den SMTP-Server. Standard ist
/// Encryption `required`; plain text only explicitly with `none` and without credentials (checked when the mail
/// server is saved, see the unit tests of `mailserver`).
#[tokio::test]
async fn sec_f4_smtp_verlangt_tls() {
    let (addr, log) = smtp_ohne_starttls().await;
    let app = start_with(
        None,
        Some(addr),
        &[
            ("SMTP_TLS", ""),
            ("SMTP_USER", "nutzer"),
            ("SMTP_PASS", "geheim"),
        ],
    )
    .await;
    let r = app
        .post_json(
            "/api/subscribe",
            json!({"email": unique("f4"), "einwilligung": true}),
        )
        .await;
    assert_eq!(r.status(), 200);
    // The signup mail goes out in the background: wait until the client has given up on the connection.
    for _ in 0..600 {
        if log.lock().unwrap().iter().any(|z| z == CONNECTION_CLOSED) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    let zeilen = log.lock().unwrap().clone();
    assert!(zeilen.iter().any(|z| z == CONNECTION_CLOSED), "{zeilen:?}");
    assert!(
        !zeilen.iter().any(|z| {
            let z = z.to_ascii_uppercase();
            z.starts_with("AUTH") || z.starts_with("MAIL FROM") || z.starts_with("DATA")
        }),
        "Klartext an den SMTP-Server: {zeilen:?}"
    );
}

/// F5 (Audit 03.12.): Eine Anmeldung mit `vİctim@` (İ U+0130) ändert `victim@` nicht und schickt dessen
/// Bestätigungs-Token nicht an die andere Adresse.
#[tokio::test]
async fn sec_f5_aehnliche_adresse_trifft_keinen_fremden_kontakt() {
    let app = start().await;
    let opfer = unique("f5-victim");
    let welcome = app.subscribe(&opfer).await;
    let lu = app.mail_headers(&welcome).await["List-Unsubscribe"][0]
        .as_str()
        .unwrap()
        .to_string();
    let r = app
        .post_json(
            "/api/unsubscribe",
            json!({"token": token(lu.trim_matches(['<', '>']))}),
        )
        .await;
    assert_eq!(r.status(), 200);
    let falsch = opfer.replacen('i', "\u{130}", 1);
    assert_ne!(falsch, opfer);
    let r = app
        .post_json(
            "/api/subscribe",
            json!({"email": falsch, "einwilligung": true}),
        )
        .await;
    assert_eq!(r.status(), 422);
    app.wait_for_outbox().await;
    // Die Suche von Mailpit faltet Zeichen; daher exakt nach Empfänger zählen.
    let alle: Value = app
        .http
        .get(format!("{}/api/v1/messages?limit=1000", app.mailpit))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let an = |adr: &str| {
        alle["messages"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|m| {
                m["To"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|t| t["Address"] == adr)
            })
            .count()
    };
    assert_eq!(an(&falsch), 0, "Mail an die ähnliche Adresse");
    assert_eq!(an(&opfer), 2, "nur Bestätigung und Willkommen");
    assert_eq!(app.contact(&opfer).await.status, "unsubscribed");
}

/// SMTP-Vermittler vor Mailpit: Empfänger mit „unbekannt“ in der Adresse lehnt er so ab, wie es ein
/// echter Mailserver tut (550, englischer Text); alles andere reicht er unverändert an Mailpit weiter.
async fn teils_ablehnender_smtp() -> String {
    use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
    let ziel = env("E2E_SMTP_ADDR");
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = l.local_addr().unwrap().to_string();
    tokio::spawn(async move {
        loop {
            let Ok((s, _)) = l.accept().await else { return };
            let ziel = ziel.clone();
            tokio::spawn(async move {
                let Ok(up) = tokio::net::TcpStream::connect(&ziel).await else {
                    return;
                };
                let (ur, mut uw) = up.into_split();
                let mut ur = BufReader::new(ur);
                let (r, mut w) = s.into_split();
                let mut r = BufReader::new(r);
                // Eine (auch mehrzeilige) Antwort von Mailpit an den Client weiterreichen.
                async fn antwort(
                    ur: &mut BufReader<tokio::net::tcp::OwnedReadHalf>,
                    w: &mut tokio::net::tcp::OwnedWriteHalf,
                ) -> Option<String> {
                    loop {
                        let mut z = String::new();
                        if ur.read_line(&mut z).await.ok()? == 0 {
                            return None;
                        }
                        w.write_all(z.as_bytes()).await.ok()?;
                        if z.as_bytes().get(3) != Some(&b'-') {
                            return Some(z);
                        }
                    }
                }
                if antwort(&mut ur, &mut w).await.is_none() {
                    return;
                }
                let mut daten = false;
                loop {
                    let mut z = String::new();
                    if r.read_line(&mut z).await.unwrap_or(0) == 0 {
                        return;
                    }
                    if !daten
                        && z.to_ascii_uppercase().starts_with("RCPT")
                        && z.contains("unbekannt")
                    {
                        let _ = w
                            .write_all(
                                b"550 5.1.1 <unbekannt>: Recipient address rejected: User unknown in virtual mailbox table\r\n",
                            )
                            .await;
                        continue;
                    }
                    if uw.write_all(z.as_bytes()).await.is_err() {
                        return;
                    }
                    if daten {
                        if z == ".\r\n" {
                            daten = false;
                        } else {
                            continue;
                        }
                    }
                    let Some(a) = antwort(&mut ur, &mut w).await else {
                        return;
                    };
                    if a.starts_with("354") {
                        daten = true;
                    }
                }
            });
        }
    });
    addr
}

#[tokio::test]
async fn u_rueckmeldung_nennt_gruende_verstaendlich() {
    let smtp = teils_ablehnender_smtp().await;
    let bericht_an = unique("rueckmeldung");
    let app = start_with(
        None,
        Some(smtp),
        &[
            ("NEWSLETTER_SEND_PER_MINUTE", "0"),
            ("NEWSLETTER_REPORT_TO", &bericht_an),
        ],
    )
    .await;
    let gut = unique("leser");
    let weg = unique("unbekannt");
    app.kontakt(&gut, "subscribed").await;
    app.kontakt(&weg, "subscribed").await;
    let id = app.newsletter("Mit Ablehnung");
    app.store
        .approve_campaign(id.parse().unwrap(), chrono::Utc::now())
        .await
        .unwrap();
    let mid = app
        .mail_id(&bericht_an, "Versand abgeschlossen: Mit Ablehnung")
        .await;
    let text = app.mail_text(&mid).await;
    assert!(text.contains("Gesendet: 1 von 2"), "{text}");
    let zeile = text.lines().find(|z| z.contains(&weg)).unwrap_or_default();
    assert!(zeile.contains("Postfach gibt es nicht"), "{text}");
    for roh in ["550", "5.1.1", "Recipient", "rejected", "SMTP", "error"] {
        assert!(!text.contains(roh), "„{roh}“ in der Rückmeldung:\n{text}");
    }
    assert_eq!(app.mails_an(&gut).await.len(), 1);
    // Auch der Assistent bekommt nur den einfachen Grund, nie den Rohtext des Mailservers.
    let mut mcp = app.mcp(&[]);
    let (err, text, b) = mcp.werkzeug("bericht", json!({"id": id.parse::<u64>().unwrap()}));
    assert!(!err && text.contains("Postfach gibt es nicht"), "{text}");
    // Was die Kundin mit den Adressen tun kann: nichts selbst eintragen, Leser melden sich selbst an.
    assert!(text.contains("Anmeldung auf der Website"), "{text}");
    let alles = format!("{text}\n{b}");
    for roh in ["550", "5.1.1", "Recipient", "rejected", "SMTP", "error"] {
        assert!(!alles.contains(roh), "„{roh}“ beim Assistenten:\n{alles}");
    }
    assert!(
        b["failed"][0]["grund"]
            .as_str()
            .is_some_and(|g| g.contains("Postfach gibt es nicht")),
        "{b}"
    );
}

#[tokio::test]
async fn v_freigabe_code_nach_fuenf_fehlversuchen_gesperrt() {
    let app = start().await;
    app.kontakt(&unique("sperre"), "subscribed").await;
    let pruefer = unique("sperrpruefer");
    app.pruefadressen(&pruefer).await;
    let mut mcp = app.mcp(&[]);
    let (_, _, d) = mcp.werkzeug(
        "entwurf_speichern",
        json!({"betreff": "Sperre", "text": "Text"}),
    );
    let id = d["id"].as_u64().unwrap();
    mcp.werkzeug("test_mail_senden", json!({"id": id, "adresse": pruefer}));
    let code = code_aus(
        &app.mail_text(&app.mail_id(&pruefer, "[Test] Sperre").await)
            .await,
    );
    let falsch = if code == "000000" { "111111" } else { "000000" };
    // Vier Fehlversuche über den Assistenten, der fünfte über die Kommandozeile: beide zählen.
    for noch in (1..=4).rev() {
        let (err, text, _) = mcp.werkzeug("freigeben", json!({"id": id, "freigabe_code": falsch}));
        assert!(err && text.contains(&format!("Noch {noch} ")), "{text}");
    }
    let (ok, out, err) = app.cli_roh(&["approve", &id.to_string(), falsch]);
    assert!(!ok && err.contains("neue Test-Mail"), "{out}\n{err}");
    let (err, text, _) = mcp.werkzeug("freigeben", json!({"id": id, "freigabe_code": code}));
    assert!(err && text.contains("neue Test-Mail"), "{text}");
    // Neue Test-Mail, neuer Code: jetzt geht die Freigabe über die Kommandozeile.
    mcp.werkzeug("test_mail_senden", json!({"id": id, "adresse": pruefer}));
    let neu = loop {
        let mails = app.mails_an(&pruefer).await;
        if mails.len() == 2 {
            break code_aus(&app.mail_text(mails[0]["ID"].as_str().unwrap()).await);
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    };
    assert_eq!(app.cli(&["approve", &id.to_string(), &neu]), "1");
}

/// Befund aus einem echten Gespräch mit dem Assistenten: Er kennt die Prüfadresse nicht und fragte die
/// Person danach; außerdem reicht der Client nur die strukturierte Antwort weiter, nicht den Text.
#[tokio::test]
async fn x_test_mail_ohne_adresse_und_meldung_in_der_strukturierten_antwort() {
    let app = start_with(None, None, &[("NEWSLETTER_SEND_PER_MINUTE", "0")]).await;
    app.kontakt(&unique("xleser"), "subscribed").await;
    let pruefer = unique("xpruefer");
    app.pruefadressen(&format!("{pruefer},zweite@example.test"))
        .await;
    let mut mcp = app.mcp(&[]);
    let liste = mcp.anfrage("tools/list", json!({}));
    let tm = liste["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["name"] == "test_mail_senden")
        .unwrap()
        .clone();
    assert_eq!(tm["inputSchema"]["required"], json!(["id"]), "{tm}");

    let betreff = format!("Ohne Adresse {}", &pruefer[8..14]);
    let (err, text, d) = mcp.werkzeug(
        "entwurf_speichern",
        json!({"betreff": betreff, "text": "Guten Tag.\n"}),
    );
    assert!(!err, "{text}");
    assert_eq!(d["meldung"], json!(text), "{d}");
    let id = d["id"].as_u64().unwrap();

    // Ohne Adresse an die erste eingetragene Prüfadresse.
    let (err, text, d) = mcp.werkzeug("test_mail_senden", json!({"id": id}));
    assert!(!err, "{text}");
    assert!(text.contains(&pruefer), "{text}");
    assert_eq!(d["meldung"], json!(text), "{d}");
    app.mail_id(&pruefer, &format!("[Test] {betreff}")).await;

    let (err, text, d) = mcp.werkzeug("bericht", json!({"id": id}));
    assert!(!err, "{text}");
    assert_eq!(d["meldung"], json!(text), "{d}");
}

/// Öffentlicher MCP-Endpunkt: erster Verwalter über den Einrichtungslink aus `newsletter benutzer anlegen`,
/// Passkey auf einem virtuellen Authenticator, echter OAuth-Ablauf mit Selbstanmeldung des Clients,
/// Anmeldung per Passkey, PKCE-Tausch und Refresh, dann Entwurf, Test-Mail (Mailpit), Freigabe mit dem
/// Code aus der Test-Mail und Versand an alle. Nur Testdaten.
#[tokio::test]
async fn x_remote_mcp_mit_oauth_bis_zum_versand() {
    use base64::Engine;
    use sha2::Digest;
    let pruefer = unique("rmcppruefer");
    let app = start_lokal(&[
        ("NEWSLETTER_SEND_PER_MINUTE", "0"),
        ("NEWSLETTER_MCP_HTTP", "an"),
        ("NEWSLETTER_MCP_TEST_ADDRESSES", &pruefer),
    ])
    .await;
    let leser: Vec<String> = (0..2).map(|i| unique(&format!("rmcpleser{i}"))).collect();
    for e in &leser {
        app.kontakt(e, "subscribed").await;
    }
    let resource = format!("{}/mcp", app.base);
    let mcp = |token: Option<&str>, msg: Value| {
        let mut r = app
            .http
            .post(&resource)
            .header("accept", "application/json, text/event-stream")
            .json(&msg);
        if let Some(t) = token {
            r = r.bearer_auth(t);
        }
        r.send()
    };

    // Schnellprobe wie in der Deploy-Anleitung: 401 ohne Token, Metadaten erreichbar.
    let r = mcp(None, json!({"jsonrpc": "2.0", "id": 1, "method": "ping"}))
        .await
        .unwrap();
    assert_eq!(r.status(), 401);
    let w = r.headers()["www-authenticate"]
        .to_str()
        .unwrap()
        .to_string();
    assert!(w.contains("resource_metadata="), "{w}");
    let prm: Value = app
        .get("/.well-known/oauth-protected-resource/mcp")
        .await
        .json()
        .await
        .unwrap();
    assert_eq!(prm["resource"], resource);
    let asm: Value = app
        .get("/.well-known/oauth-authorization-server")
        .await
        .json()
        .await
        .unwrap();
    assert_eq!(asm["issuer"], app.base);

    // Erster Verwalter wie auf dem Server: einmaliger Link aus `newsletter benutzer anlegen` (Gruppe
    // „Verwaltung“ hat beide Assistenten-Rechte), Passkey über diesen Link auf einem virtuellen Gerät.
    let email = unique("rmcpleitung");
    let (ok, link, err) = app.befehl(&[
        "benutzer", "anlegen", "--email", &email, "--name", "Leitung",
    ]);
    assert!(ok, "{err}");
    assert!(!err.contains("Passkeys sind aus"), "{err}");
    let prefix = format!("{}/admin/setup?token=", app.base);
    let token = link
        .strip_prefix(&prefix)
        .unwrap_or_else(|| panic!("Link {link:?}"))
        .to_string();
    let mut geraet = newsletter::passkey::testgeraet::Geraet::neu(&app.base);
    let api = |pfad: &str, v: Value| {
        app.http
            .post(format!("{}/admin/api/{pfad}", app.base))
            .header("origin", &app.base)
            .json(&v)
            .send()
    };
    let o: Value = api("setup/options", json!({"token": token}))
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(o["rp"]["id"], "localhost", "{o}");
    let r = api(
        "setup",
        json!({"token": token, "name": "E2E-Gerät", "credential": geraet.erzeugen(&o)}),
    )
    .await
    .unwrap();
    assert_eq!(r.status(), 200, "{}", r.text().await.unwrap());
    // Ein Passwort gibt es nirgends mehr.
    let r = api(
        "sign-in",
        json!({"email": email, "passwort": "irgendein-langes-passwort"}),
    )
    .await
    .unwrap();
    assert_eq!(r.status(), 401);

    // Client meldet sich selbst an (wie Claude beim Eintragen der Connector-URL).
    let redirect = "http://127.0.0.1:9/callback";
    let reg: Value = app
        .http
        .post(asm["registration_endpoint"].as_str().unwrap())
        .json(&json!({"client_name": "E2E-Client", "redirect_uris": [redirect]}))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let client = reg["client_id"].as_str().unwrap().to_string();
    let verifier = newsletter::links::new_token();
    let challenge = base64::engine::general_purpose::URL_SAFE_NO_PAD
        .encode(sha2::Sha256::digest(verifier.as_bytes()));
    let params = [
        ("response_type", "code"),
        ("client_id", &client),
        ("redirect_uri", redirect),
        ("code_challenge", &challenge),
        ("code_challenge_method", "S256"),
        ("resource", &resource),
        ("state", "e2e-state"),
    ];
    let seite = app
        .http
        .get(asm["authorization_endpoint"].as_str().unwrap())
        .query(&params)
        .send()
        .await
        .unwrap();
    assert_eq!(seite.status(), 200);
    let html = seite.text().await.unwrap();
    assert!(
        html.contains("E2E-Client") && html.contains("Mit Passkey anmelden"),
        "{html}"
    );
    assert!(
        html.contains("type=\"password\""),
        "Passwort neben dem Passkey: {html}"
    );
    // Wie /oauth/passkey.js: Optionen holen, das Gerät unterschreibt, das Formular geht ab.
    let o: Value = app
        .http
        .post(format!("{}/oauth/passkey/optionen", app.base))
        .header("origin", &app.base)
        .json(&json!({}))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let passkey = geraet.holen(&o).to_string();
    let mut formular: Vec<(&str, &str)> = params.to_vec();
    formular.extend([("passkey", passkey.as_str()), ("entscheidung", "zulassen")]);
    let r = app
        .http
        .post(asm["authorization_endpoint"].as_str().unwrap())
        .form(&formular)
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 303);
    let loc = url::Url::parse(r.headers()["location"].to_str().unwrap()).unwrap();
    let q: std::collections::HashMap<_, _> = loc.query_pairs().into_owned().collect();
    assert_eq!(q["state"], "e2e-state");
    let tausch = |extra: Vec<(&'static str, String)>| {
        let mut f = vec![("client_id", client.clone())];
        f.extend(extra);
        app.http
            .post(asm["token_endpoint"].as_str().unwrap())
            .form(&f)
            .send()
    };
    let t: Value = tausch(vec![
        ("grant_type", "authorization_code".into()),
        ("code", q["code"].clone()),
        ("redirect_uri", redirect.into()),
        ("code_verifier", verifier.clone()),
        ("resource", resource.clone()),
    ])
    .await
    .unwrap()
    .json()
    .await
    .unwrap();
    assert_eq!(t["scope"], "assistent.lesen assistent.versenden", "{t}");
    // Erneuern liefert ein neues Paar; damit geht es weiter.
    let t: Value = tausch(vec![
        ("grant_type", "refresh_token".into()),
        ("refresh_token", t["refresh_token"].as_str().unwrap().into()),
    ])
    .await
    .unwrap()
    .json()
    .await
    .unwrap();
    let access = t["access_token"]
        .as_str()
        .expect("access_token")
        .to_string();

    let mut nr = 0;
    let mut werkzeug = async |name: &str, args: Value| -> (bool, String, Value) {
        nr += 1;
        let v: Value = mcp(
            Some(&access),
            json!({"jsonrpc": "2.0", "id": nr, "method": "tools/call",
                   "params": {"name": name, "arguments": args}}),
        )
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
        let r = &v["result"];
        (
            r["isError"].as_bool().unwrap_or(false),
            r["content"][0]["text"]
                .as_str()
                .unwrap_or_default()
                .to_string(),
            r["structuredContent"].clone(),
        )
    };
    let betreff = format!("Fernzugang {}", &pruefer[12..18]);
    let (err, text, d) = werkzeug(
        "entwurf_speichern",
        json!({"betreff": betreff, "text": "Guten Tag,\n\nüber den öffentlichen Endpunkt.\n"}),
    )
    .await;
    assert!(!err, "{text}");
    let id = d["id"].as_u64().expect("ID");
    let (err, text, _) = werkzeug("test_mail_senden", json!({"id": id})).await;
    assert!(!err, "{text}");
    assert!(!text.contains("Freigabe-Code:"), "{text}");
    let mid = app.mail_id(&pruefer, &format!("[Test] {betreff}")).await;
    let code = code_aus(&app.mail_text(&mid).await);
    let (err, text, _) = werkzeug("freigeben", json!({"id": id, "freigabe_code": "000000"})).await;
    assert!(err, "falscher Code: {text}");
    let (err, text, d) = werkzeug("freigeben", json!({"id": id, "freigabe_code": code})).await;
    assert!(!err, "{text}");
    assert_eq!(d["empfaenger"], 2, "{d}");
    app.warte_auf_bericht(&id.to_string(), |b| b["sent"] == 2)
        .await;
    for e in &leser {
        let m = app.mails_an(e).await;
        assert_eq!(m.len(), 1, "{e}: {m:?}");
    }
    let (err, text, _) = werkzeug("bericht", json!({"id": id})).await;
    assert!(!err, "{text}");
}

/// Role rights over the public MCP endpoint: people with passkeys and a real OAuth flow, one with all sending
/// rights, one without the right to manage the newsletter, one who may draft but not release.
#[tokio::test]
async fn y_remote_mcp_role_rights() {
    use base64::Engine;
    use sha2::Digest;
    let pruefer = unique("rechtepruefer");
    let app = start_lokal(&[
        ("NEWSLETTER_SEND_PER_MINUTE", "0"),
        ("NEWSLETTER_MCP_HTTP", "an"),
        ("NEWSLETTER_MCP_TEST_ADDRESSES", &pruefer),
    ])
    .await;
    // Zwei Newsletter, drei Leser: einer nur bei Newsletter 1, einer nur bei Newsletter 2, einer bei beiden.
    let n1: u64 = sqlx::query_scalar("SELECT id FROM newsletters WHERE standard = 1")
        .fetch_one(app.store.pool())
        .await
        .unwrap();
    let n2 = sqlx::query(
        "INSERT INTO newsletters (mandant_id, kennung, name) VALUES (1, 'zweiter', 'Zweiter Newsletter')",
    )
    .execute(app.store.pool())
    .await
    .unwrap()
    .last_insert_id();
    let nur_eins = unique("rechteleser1");
    let nur_zwei = unique("rechteleser2");
    let beide = unique("rechteleser3");
    for (e, nl) in [
        (&nur_eins, vec![n1]),
        (&nur_zwei, vec![n2]),
        (&beide, vec![n1, n2]),
    ] {
        app.kontakt(e, "subscribed").await;
        // Der Spiegel von Stufe B legt Abos nur bei genau einem Newsletter an; hier setzen wir sie selbst.
        sqlx::query(
            "DELETE FROM abos WHERE contact_id = (SELECT id FROM contacts WHERE email = ?)",
        )
        .bind(e)
        .execute(app.store.pool())
        .await
        .unwrap();
        for n in nl {
            sqlx::query(
                "INSERT INTO abos (contact_id, newsletter_id, status) \
                 SELECT id, ?, 'subscribed' FROM contacts WHERE email = ?",
            )
            .bind(n)
            .bind(e)
            .execute(app.store.pool())
            .await
            .unwrap();
        }
    }
    newsletter::benutzer::create_role(
        &app.store,
        "AlleNewsletter",
        "",
        &[
            "assistent.lesen",
            "assistent.versenden",
            "newsletter.bearbeiten",
            "newsletter.verwalten",
            "versand.lesen",
            "versand.bearbeiten",
            "versand.freigeben",
        ],
        "web",
        None,
        chrono::Utc::now(),
    )
    .await
    .unwrap();
    newsletter::benutzer::create_role(
        &app.store,
        "Editor",
        "",
        &[
            "assistent.lesen",
            "assistent.versenden",
            "newsletter.bearbeiten",
            "versand.lesen",
            "versand.bearbeiten",
            "versand.freigeben",
        ],
        "web",
        None,
        chrono::Utc::now(),
    )
    .await
    .unwrap();
    // May write in the chat, but lacks the right to release in the administration.
    newsletter::benutzer::create_role(
        &app.store,
        "DraftsOnly",
        "",
        &[
            "assistent.lesen",
            "assistent.versenden",
            "versand.lesen",
            "versand.bearbeiten",
        ],
        "web",
        None,
        chrono::Utc::now(),
    )
    .await
    .unwrap();
    let rp = newsletter::passkey::Rp {
        id: "localhost".into(),
        origin: app.base.clone(),
        name: "E2E".into(),
    };
    let (alle_id, mut g_alle) = newsletter::passkey::testgeraet::person(
        &app.store,
        &rp,
        &unique("rechtealle"),
        "Alle",
        &["AlleNewsletter"],
        chrono::Utc::now(),
    )
    .await;
    let (eins_id, mut g_eins) = newsletter::passkey::testgeraet::person(
        &app.store,
        &rp,
        &unique("rechteeins"),
        "Eins",
        &["Editor"],
        chrono::Utc::now(),
    )
    .await;

    let (_, mut drafts_device) = newsletter::passkey::testgeraet::person(
        &app.store,
        &rp,
        &unique("draftsonly"),
        "Drafts",
        &["DraftsOnly"],
        chrono::Utc::now(),
    )
    .await;

    let resource = format!("{}/mcp", app.base);
    let asm: Value = app
        .get("/.well-known/oauth-authorization-server")
        .await
        .json()
        .await
        .unwrap();
    // Echter OAuth-Ablauf je Person: Client anmelden, Passkey, Code gegen Token tauschen.
    let zugang = async |geraet: &mut newsletter::passkey::testgeraet::Geraet| -> String {
        let redirect = "http://127.0.0.1:9/callback";
        let reg: Value = app
            .http
            .post(asm["registration_endpoint"].as_str().unwrap())
            .json(&json!({"client_name": "E2E-Client", "redirect_uris": [redirect]}))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        let client = reg["client_id"].as_str().unwrap().to_string();
        let verifier = newsletter::links::new_token();
        let challenge = base64::engine::general_purpose::URL_SAFE_NO_PAD
            .encode(sha2::Sha256::digest(verifier.as_bytes()));
        let params = [
            ("response_type", "code"),
            ("client_id", client.as_str()),
            ("redirect_uri", redirect),
            ("code_challenge", challenge.as_str()),
            ("code_challenge_method", "S256"),
            ("resource", resource.as_str()),
            ("state", "e2e-state"),
        ];
        let o: Value = app
            .http
            .post(format!("{}/oauth/passkey/optionen", app.base))
            .header("origin", &app.base)
            .json(&json!({}))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        let passkey = geraet.holen(&o).to_string();
        let mut formular: Vec<(&str, &str)> = params.to_vec();
        formular.extend([("passkey", passkey.as_str()), ("entscheidung", "zulassen")]);
        let r = app
            .http
            .post(asm["authorization_endpoint"].as_str().unwrap())
            .form(&formular)
            .send()
            .await
            .unwrap();
        assert_eq!(r.status(), 303);
        let loc = url::Url::parse(r.headers()["location"].to_str().unwrap()).unwrap();
        let q: std::collections::HashMap<_, _> = loc.query_pairs().into_owned().collect();
        let t: Value = app
            .http
            .post(asm["token_endpoint"].as_str().unwrap())
            .form(&[
                ("client_id", client.as_str()),
                ("grant_type", "authorization_code"),
                ("code", q["code"].as_str()),
                ("redirect_uri", redirect),
                ("code_verifier", verifier.as_str()),
                ("resource", resource.as_str()),
            ])
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        t["access_token"]
            .as_str()
            .expect("access_token")
            .to_string()
    };
    let t_alle = zugang(&mut g_alle).await;
    let t_eins = zugang(&mut g_eins).await;
    let drafts_token = zugang(&mut drafts_device).await;
    let mut nr = 0;
    let mut werkzeug = async |token: &str, name: &str, args: Value| -> (bool, String, Value) {
        nr += 1;
        let v: Value = app
            .http
            .post(&resource)
            .header("accept", "application/json, text/event-stream")
            .bearer_auth(token)
            .json(&json!({"jsonrpc": "2.0", "id": nr, "method": "tools/call",
                          "params": {"name": name, "arguments": args}}))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        let r = &v["result"];
        (
            r["isError"].as_bool().unwrap_or(false),
            r["content"][0]["text"]
                .as_str()
                .unwrap_or_default()
                .to_string(),
            r["structuredContent"].clone(),
        )
    };

    // A draft for the second list goes to that list only.
    let betreff = format!("Zweiter {}", &pruefer[14..20]);
    let (err, text, d) = werkzeug(
        &t_alle,
        "entwurf_speichern",
        json!({"newsletter": "zweiter", "betreff": betreff, "text": "Nur für den zweiten Newsletter.\n"}),
    )
    .await;
    assert!(!err, "{text}");
    let id = d["id"].as_u64().expect("ID");
    let ziel: u64 = sqlx::query_scalar("SELECT newsletter_id FROM campaigns WHERE id = ?")
        .bind(id)
        .fetch_one(app.store.pool())
        .await
        .unwrap();
    assert_eq!(ziel, n2);
    // Mit Rechten: Test-Mail, Freigabe mit Code; die Mail geht nur an die Abos von Newsletter 2.
    let (err, text, _) = werkzeug(&t_alle, "test_mail_senden", json!({"id": id})).await;
    assert!(!err, "{text}");
    let mid = app.mail_id(&pruefer, &format!("[Test] {betreff}")).await;
    let code = code_aus(&app.mail_text(&mid).await);
    let (err, text, d) = werkzeug(
        &t_alle,
        "freigeben",
        json!({"id": id, "freigabe_code": code}),
    )
    .await;
    assert!(!err, "{text}");
    assert_eq!(d["empfaenger"], 2, "nur nur_zwei und beide: {d}");
    app.warte_auf_bericht(&id.to_string(), |b| b["sent"] == 2)
        .await;
    assert_eq!(app.mails_an(&nur_zwei).await.len(), 1);
    assert_eq!(app.mails_an(&beide).await.len(), 1);
    assert!(
        app.mails_an(&nur_eins).await.is_empty(),
        "kein Abo bei Newsletter 2"
    );

    // The editor drafts, tests and releases in the first list.
    let betreff1 = format!("Erster {}", &pruefer[14..20]);
    let (err, text, d) = werkzeug(
        &t_eins,
        "entwurf_speichern",
        json!({"betreff": betreff1, "text": "Nur für den ersten Newsletter.\n"}),
    )
    .await;
    assert!(!err, "{text}");
    let id1 = d["id"].as_u64().expect("ID");
    let ziel: u64 = sqlx::query_scalar("SELECT newsletter_id FROM campaigns WHERE id = ?")
        .bind(id1)
        .fetch_one(app.store.pool())
        .await
        .unwrap();
    assert_eq!(ziel, n1);
    let (err, text, _) = werkzeug(&t_eins, "test_mail_senden", json!({"id": id1})).await;
    assert!(!err, "{text}");
    let mid = app.mail_id(&pruefer, &format!("[Test] {betreff1}")).await;
    let code1 = code_aus(&app.mail_text(&mid).await);

    // Without the right to release, the chat refuses even with a valid code; nothing is sent.
    let (err, text, _) = werkzeug(
        &drafts_token,
        "freigeben",
        json!({"id": id1, "freigabe_code": code1}),
    )
    .await;
    assert!(err && text.contains("fehlt dir das Recht"), "{text}");
    assert!(app.mails_an(&nur_eins).await.is_empty());

    // Freigabe im erlaubten Newsletter: nur die Abos von Newsletter 1 bekommen die Mail.
    let (err, text, d) = werkzeug(
        &t_eins,
        "freigeben",
        json!({"id": id1, "freigabe_code": code1}),
    )
    .await;
    assert!(!err, "{text}");
    assert_eq!(d["empfaenger"], 2, "nur_eins und beide: {d}");
    app.mail_id(&nur_eins, &betreff1).await;
    app.mail_id(&beide, &betreff1).await;
    app.warte_auf_bericht(&id1.to_string(), |b| b["sent"] == 2)
        .await;
    assert!(
        app.mails_an(&nur_zwei)
            .await
            .iter()
            .all(|m| m["Subject"] != json!(betreff1)),
        "kein Abo bei Newsletter 1"
    );

    // Name (`newsletter.bearbeiten`, je Newsletter) und Kennung (`newsletter.verwalten`) über den Assistenten.
    let (err, text, _) = werkzeug(
        &t_eins,
        "newsletter_aendern",
        json!({"newsletter": "newsletter-1", "kennung": "gekapert"}),
    )
    .await;
    assert!(err && text.contains("fehlt dir das Recht"), "{text}");
    let (err, text, _) = werkzeug(
        &t_eins,
        "newsletter_aendern",
        json!({"name": "Praxisbrief"}),
    )
    .await;
    assert!(!err, "{text}");
    let (err, text, _) = werkzeug(
        &t_alle,
        "newsletter_aendern",
        json!({"newsletter": "zweiter", "kennung": "rezepte"}),
    )
    .await;
    assert!(!err, "{text}");
    let (err, text, _) = werkzeug(&t_alle, "newsletters", json!({})).await;
    assert!(
        !err && text.contains("Praxisbrief (newsletter-1)") && text.contains("(rezepte)"),
        "{text}"
    );

    // Dasselbe über die Verwaltung des laufenden Programms.
    for (person, n, pfad, body, status) in [
        (eins_id, n1, "slug", json!({"kennung": "gekapert"}), 403),
        (alle_id, n2, "slug", json!({"kennung": "kueche"}), 200),
    ] {
        let (token, csrf) = newsletter::benutzer::sitzung_anlegen(
            &app.store,
            person,
            "127.0.0.1",
            chrono::Utc::now(),
        )
        .await
        .unwrap();
        let r = app
            .http
            .post(format!("{}/admin/api/newsletter/{n}/{pfad}", app.base))
            .header("cookie", format!("nl_verwaltung={token}"))
            .header("x-csrf-token", csrf)
            .header("origin", &app.base)
            .json(&body)
            .send()
            .await
            .unwrap();
        assert_eq!(r.status().as_u16(), status, "{n} {pfad} {body}");
    }
    let namen: Vec<(String, String)> =
        sqlx::query_as("SELECT name, kennung FROM newsletters ORDER BY id")
            .fetch_all(app.store.pool())
            .await
            .unwrap();
    assert_eq!(
        namen,
        [
            ("Praxisbrief", "newsletter-1"),
            ("Zweiter Newsletter", "kueche")
        ]
        .map(|(n, k)| (n.to_string(), k.to_string()))
    );
}

/// Swarm-Betrieb (Regelwerk MIGRATION-JOB, SECRETS, HEALTH): Die Repliken migrieren nicht selbst
/// (`NEWSLETTER_MIGRATE_ON_START=aus`), `/ready` meldet 503, bis der Einmal-Job `newsletter migrate`
/// gelaufen ist; die Datenbank-Adresse kommt als Datei (`DATABASE_URL_FILE`, wie ein Swarm-Secret).
#[tokio::test]
async fn x_migration_als_job_und_geheimnis_aus_datei() {
    let db = testdb::fresh_url().await;
    let dir = testdb::temp_dir().join(format!("nl-e2e-x-{}", free_port()));
    std::fs::create_dir_all(&dir).unwrap();
    let datei = dir.join("database_url");
    std::fs::write(&datei, format!("{db}\n")).unwrap();
    let port = free_port();
    let base = format!("http://127.0.0.1:{port}");
    let programm = || {
        let mut c = program_command();
        c.env("NEWSLETTER_LISTEN", format!("127.0.0.1:{port}"))
            .env("DATABASE_URL_FILE", &datei)
            .env("NEWSLETTER_ENCRYPTION_KEY", SCHLUESSEL)
            .env("NEWSLETTER_PUBLIC_URL", &base)
            .env("NEWSLETTER_MAILSERVER_INTERN", "an")
            .env("RUST_LOG", "warn");
        c
    };
    let mut child = Proc(
        programm()
            .env("NEWSLETTER_MIGRATE_ON_START", "aus")
            .stdout(Stdio::null())
            .spawn()
            .expect("Programm starten"),
    );
    let http = reqwest::Client::new();
    let status = |pfad: &'static str| {
        let http = http.clone();
        let url = format!("{base}{pfad}");
        async move { http.get(url).send().await.map(|r| r.status().as_u16()).ok() }
    };
    let mut lebt = false;
    for _ in 0..600 {
        if status("/health").await == Some(200) {
            lebt = true;
            break;
        }
        if let Ok(Some(st)) = child.0.try_wait() {
            panic!("Programm beendet: {st}");
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert!(lebt, "/health antwortet nicht");
    assert_eq!(
        status("/ready").await,
        Some(503),
        "Schema fehlt, /ready muss 503 melden"
    );
    assert_eq!(
        status("/healthz").await,
        Some(503),
        "/healthz ist Alias von /ready"
    );

    let out = programm().arg("migrate").output().expect("migrate starten");
    assert!(out.status.success(), "{out:?}");
    // Ein zweiter Lauf findet nichts mehr zu tun und gelingt ebenso (Job darf wiederholt werden).
    let out = programm().arg("migrate").output().expect("migrate starten");
    assert!(out.status.success(), "{out:?}");

    let mut bereit = false;
    for _ in 0..100 {
        if status("/ready").await == Some(200) {
            bereit = true;
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert!(bereit, "/ready nach der Migration nicht 200");
    let hc = program_command()
        .env("NEWSLETTER_LISTEN", format!("127.0.0.1:{port}"))
        .arg("healthcheck")
        .output()
        .unwrap();
    assert!(hc.status.success(), "{hc:?}");

    let v = program_command().arg("--version").output().unwrap();
    assert!(v.status.success(), "{v:?}");
    assert!(
        String::from_utf8_lossy(&v.stdout).starts_with("newsletter "),
        "{v:?}"
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Testfoto wie vom Handy: 2400×1600, im Exif „um 90° gedreht“ (Orientation 6) und mit einer
/// Ortsangabe, die nach der Übernahme nicht mehr im Bild stehen darf.
fn handyfoto() -> Vec<u8> {
    let img = image::RgbImage::from_fn(2400, 1600, |x, y| {
        image::Rgb([(x / 10) as u8, (y / 7) as u8, 160])
    });
    let mut jpeg = vec![];
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 85)
        .encode_image(&img)
        .unwrap();
    // TIFF (little endian): Orientation = 6, ImageDescription = "GEHEIMORT".
    let mut tiff = b"II\x2a\x00\x08\x00\x00\x00\x02\x00".to_vec();
    tiff.extend([0x12, 0x01, 3, 0, 1, 0, 0, 0, 6, 0, 0, 0]);
    tiff.extend([0x0e, 0x01, 2, 0, 10, 0, 0, 0, 38, 0, 0, 0]);
    tiff.extend([0, 0, 0, 0]);
    tiff.extend(b"GEHEIMORT\0");
    let mut app1 = vec![0xff, 0xe1];
    app1.extend(((2 + 6 + tiff.len()) as u16).to_be_bytes());
    app1.extend(b"Exif\0\0");
    app1.extend(tiff);
    jpeg.splice(2..2, app1);
    jpeg
}

/// Kleiner Webserver als Ablage eines Chats: liefert Anhänge unter kurzlebigen Links aus.
async fn chat_ablage() -> String {
    let foto = std::sync::Arc::new(handyfoto());
    // A second, smaller image for replacing a medium.
    let mut newer = std::io::Cursor::new(vec![]);
    image::DynamicImage::from(image::RgbImage::from_pixel(
        640,
        320,
        image::Rgb([200, 120, 40]),
    ))
    .write_to(&mut newer, image::ImageFormat::Jpeg)
    .unwrap();
    let newer = std::sync::Arc::new(newer.into_inner());
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let origin = format!("http://{}", l.local_addr().unwrap());
    tokio::spawn(async move {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        loop {
            let Ok((mut s, _)) = l.accept().await else {
                return;
            };
            let (foto, newer) = (foto.clone(), newer.clone());
            tokio::spawn(async move {
                let mut buf = vec![0u8; 4096];
                let n = s.read(&mut buf).await.unwrap_or(0);
                let anfrage = String::from_utf8_lossy(&buf[..n]).to_string();
                let pfad = anfrage.split_whitespace().nth(1).unwrap_or("/").to_string();
                let (kopf, inhalt): (&str, Vec<u8>) = match pfad.split('?').next().unwrap() {
                    "/anhang/foto.jpg" => ("200 OK\r\nContent-Type: image/jpeg", foto.to_vec()),
                    "/anhang/neu.jpg" => ("200 OK\r\nContent-Type: image/jpeg", newer.to_vec()),
                    "/anhang/notiz.txt" => {
                        ("200 OK\r\nContent-Type: text/plain", b"kein Bild".to_vec())
                    }
                    "/anhang/weiter.jpg" => {
                        ("302 Found\r\nLocation: http://127.0.0.1:9/foto.jpg", vec![])
                    }
                    _ => ("404 Not Found\r\nContent-Type: text/plain", b"weg".to_vec()),
                };
                let _ = s
                    .write_all(
                        format!(
                            "HTTP/1.1 {kopf}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                            inhalt.len()
                        )
                        .as_bytes(),
                    )
                    .await;
                let _ = s.write_all(&inhalt).await;
            });
        }
    });
    origin
}

/// Stufe 2: Ein Foto aus dem Chat übernimmt der Assistent über den Download-Link des Anhangs. Das
/// Programm lädt es nur von eingetragenen Quellen, dreht es richtig, verkleinert es auf Mailbreite,
/// entfernt Exif-Daten (Ort) und legt es unter einem öffentlichen Link in „Medien“ ab; die Test-Mail zeigt es.
/// The old tool stays as an alias; nothing is deleted on its own any more.
#[tokio::test(flavor = "multi_thread")]
async fn y_assistent_foto_aus_dem_chat_in_der_test_mail() {
    let app = start().await;
    let ablage = chat_ablage().await;
    let pruefer = unique("fotopruefer");
    let link = format!("{ablage}/anhang/foto.jpg?gueltig=5min");
    let beschreibung = "Blick ins neue Wartezimmer";

    // Ohne eingetragene Quelle ist die Übernahme aus.
    app.pruefadressen(&pruefer).await;
    let mut ohne = app.mcp(&[]);
    let (err, text, _) = ohne.werkzeug(
        "foto_uebernehmen",
        json!({"link": link, "beschreibung": beschreibung}),
    );
    assert!(err && text.contains("nicht eingerichtet"), "{text}");
    drop(ohne);

    app.foto_quellen(&ablage).await;
    let mut mcp = app.mcp(&[]);
    let liste = mcp.anfrage("tools/list", json!({}));
    let fu = liste["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["name"] == "foto_uebernehmen")
        .expect("Werkzeug foto_uebernehmen")
        .clone();
    assert_eq!(
        fu["inputSchema"]["required"],
        json!(["link", "beschreibung"]),
        "{fu}"
    );

    // Abgelehnt mit verständlichem Grund: fremde Quelle, Umleitung, kein Bild, abgelaufener Link,
    // fehlende Beschreibung.
    for (args, erwartet) in [
        (
            json!({"link": "https://example.test/foto.jpg", "beschreibung": "x"}),
            "aus dem Chat",
        ),
        (
            json!({"link": format!("{ablage}/anhang/weiter.jpg"), "beschreibung": "x"}),
            "nicht laden",
        ),
        (
            json!({"link": format!("{ablage}/anhang/notiz.txt"), "beschreibung": "x"}),
            "JPEG, PNG, GIF oder WebP",
        ),
        (
            json!({"link": format!("{ablage}/anhang/alt.jpg"), "beschreibung": "x"}),
            "abgelaufen",
        ),
        (json!({"link": link, "beschreibung": "  "}), "beschreibung"),
    ] {
        let (err, text, _) = mcp.werkzeug("foto_uebernehmen", args.clone());
        assert!(err && text.contains(erwartet), "{args}: {text}");
    }

    let (err, text, d) = mcp.werkzeug(
        "foto_uebernehmen",
        json!({"link": link, "beschreibung": beschreibung}),
    );
    assert!(!err, "{text}");
    let url = d["url"].as_str().unwrap().to_string();
    assert!(url.starts_with(&format!("{}/media/", app.base)), "{d}");
    assert!(url.ends_with(".jpg"), "{d}");
    // Hochkant (Exif-Drehung angewendet) und auf 1200 Pixel Breite verkleinert.
    assert_eq!(
        (d["breite"].as_u64(), d["hoehe"].as_u64()),
        (Some(1200), Some(1800)),
        "{d}"
    );
    let html = d["html"].as_str().unwrap().to_string();
    assert!(html.contains(&format!("src=\"{url}\"")), "{html}");
    assert!(html.contains(&format!("alt=\"{beschreibung}\"")), "{html}");
    assert!(text.contains("entwurf_speichern"), "{text}");

    let r = app.http.get(&url).send().await.unwrap();
    assert_eq!(r.status(), 200);
    assert_eq!(r.headers()["content-type"], "image/jpeg");
    assert!(
        r.headers()["cache-control"]
            .to_str()
            .unwrap()
            .contains("max-age"),
        "{:?}",
        r.headers()
    );
    let bild = r.bytes().await.unwrap();
    let dekodiert = image::load_from_memory(&bild).unwrap();
    assert_eq!((dekodiert.width(), dekodiert.height()), (1200, 1800));
    let roh = String::from_utf8_lossy(&bild);
    assert!(
        !roh.contains("Exif") && !roh.contains("GEHEIMORT"),
        "Exif-Daten im Bild"
    );

    // In den Entwurf und in die Test-Mail.
    let betreff = format!("Mit Foto {}", &pruefer[10..16]);
    let (err, text, d) = mcp.werkzeug(
        "entwurf_speichern",
        json!({"betreff": betreff, "text": "Unser Wartezimmer ist fertig.",
               "html": format!("<p>Unser Wartezimmer ist fertig.</p>{html}")}),
    );
    assert!(!err, "{text}");
    let id = d["id"].as_u64().unwrap();
    let (err, text, _) = mcp.werkzeug("test_mail_senden", json!({"id": id}));
    assert!(!err, "{text}");
    let mid = app.mail_id(&pruefer, &format!("[Test] {betreff}")).await;
    let m: Value = app
        .http
        .get(format!("{}/api/v1/message/{mid}", app.mailpit))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let mail_html = m["HTML"].as_str().unwrap();
    assert!(mail_html.contains(&url), "{mail_html}");
    assert!(mail_html.contains(beschreibung), "{mail_html}");

    // A second, unused photo stays too, however old it is.
    let (err, text, d) = mcp.werkzeug(
        "foto_uebernehmen",
        json!({"link": link, "beschreibung": "Nicht verwendet"}),
    );
    assert!(!err, "{text}");
    let unused = d["url"].as_str().unwrap().to_string();
    assert_ne!(unused, url);
    sqlx::query("UPDATE media SET created_at = created_at - INTERVAL 8 DAY")
        .execute(app.store.pool())
        .await
        .unwrap();
    let again = start_with(Some(app.db.clone()), None, &[]).await;
    for stored in [&url, &unused] {
        let path = url::Url::parse(stored).unwrap().path().to_string();
        assert_eq!(again.get(&path).await.status(), 200, "{path}");
    }
    assert_eq!(app.get("/photos/gibtesnicht.jpg").await.status(), 404);
}

#[tokio::test]
async fn m_import_nimmt_das_zip_aus_mailchimp() {
    let app = start().await;
    // A rejected archive says why in German and stores nothing.
    let unknown = fixture("audience_export_unbekannt.zip");
    let (ok, text, err) = app.import(&["--zip", unknown.as_str(), "--ausfuehren"]);
    assert!(!ok, "{text}");
    assert!(
        err.contains("kontakte.csv ist keiner Art zuzuordnen"),
        "{err}"
    );
    let zip = fixture("audience_export.zip");
    let args = ["--zip", zip.as_str(), "--zeitzone", "Europe/Berlin"];
    let (ok, text, err) = app.import(&args);
    assert!(ok, "{err}\n{text}");
    assert!(text.contains("nichts gespeichert"), "{text}");
    assert!(text.contains("Nicht übernommen"), "{text}");
    assert!(text.contains("mit --ausfuehren wiederholen"), "{text}");
    assert!(
        text.contains("nonsubscribed_email_audience_export_"),
        "{text}"
    );
    assert!(app.alle_kontakte().await.is_empty());
    let (ok, text, err) = app.import(&[&args[..], &["--ausfuehren"]].concat());
    assert!(ok, "{err}\n{text}");
    for (e, s) in [
        ("zip-anna@example.test", "subscribed"),
        ("zip-bert@example.test", "subscribed"),
        ("zip-clara@example.test", "subscribed"),
        ("zip-dora@example.test", "unsubscribed"),
        ("zip-frieda@example.test", "cleaned"),
    ] {
        assert_eq!(app.contact(e).await.status, s, "{e}");
    }
    assert_eq!(app.alle_kontakte().await.len(), 5);
}

/// Ruft die PHP-Bibliothek wie der Server der Website auf (`sdk/php/tests/e2e_subscribe.php`), ohne die Laufzeit
/// zu blockieren: Die Turnstile-Attrappe läuft im selben Test und muss währenddessen antworten.
async fn php_anmelden(
    base: &str,
    schluessel_datei: &str,
    email: &str,
    remote_addr: &str,
    token: &str,
    newsletter: &str,
) -> Value {
    php_treiber(
        "e2e_subscribe.php",
        &[
            base,
            schluessel_datei,
            email,
            remote_addr,
            token,
            newsletter,
        ],
    )
    .await
}

/// Startet einen der Treiber in `sdk/php/tests/` und liest seine JSON-Ausgabe.
async fn php_treiber(skript: &str, args: &[&str]) -> Value {
    let out = tokio::process::Command::new("php")
        .arg(format!(
            "{}/sdk/php/tests/{skript}",
            env!("CARGO_MANIFEST_DIR")
        ))
        .args(args)
        .output()
        .await
        .expect("php starten");
    assert!(
        out.status.success(),
        "php: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    serde_json::from_slice(&out.stdout)
        .unwrap_or_else(|e| panic!("{e}: {}", String::from_utf8_lossy(&out.stdout)))
}

/// Lino 5.12.: Die Website reicht Anmeldungen über eine kleine PHP-Bibliothek weiter, angemeldet per
/// Schlüssel und geprüft mit Turnstile. Gespeichert wird die IP des Lesers, nicht die des Website-Servers.
#[tokio::test]
async fn p_php_bibliothek_der_website_meldet_mit_schluessel_und_turnstile_an() {
    let (turnstile, gesehen) = turnstile_attrappe().await;
    let dir = testdb::temp_dir().join(format!("nl-e2e-{}", unique("key")));
    std::fs::create_dir_all(&dir).unwrap();
    let key = "e2e-website-schluessel-0123456789abcdef";
    let datei = dir.join("website-key");
    std::fs::write(&datei, format!("{key}\n")).unwrap();
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&datei, std::fs::Permissions::from_mode(0o600)).unwrap();
    let app = start_with(
        None,
        None,
        &[
            ("NEWSLETTER_WEBSITE_KEY", key),
            ("NEWSLETTER_TURNSTILE_SECRET", "turnstile-geheim"),
            ("NEWSLETTER_TURNSTILE_VERIFY_URL", &turnstile),
        ],
    )
    .await;
    let datei = datei.to_str().unwrap();

    // Leser 198.51.100.70 meldet sich auf der Website an; der Website-Server (127.0.0.1) reicht weiter.
    let e = unique("php");
    let r = php_anmelden(&app.base, datei, &e, "198.51.100.70", "gut", "").await;
    assert_eq!(r["ok"], true, "{r}");
    assert_eq!(
        app.contact(&e).await.signup_ip.as_deref(),
        Some("198.51.100.70")
    );
    assert!(
        gesehen
            .lock()
            .unwrap()
            .contains(&"198.51.100.70".to_string())
    );
    app.mail_id(&e, "Bitte bestätigen Sie").await;
    assert_eq!(
        app.mails_an(&e).await.len(),
        1,
        "genau eine Bestätigungs-Mail"
    );

    // Turnstile nicht bestanden: Feld `turnstile`, nichts gespeichert
    let e2 = unique("php-turnstile");
    let r = php_anmelden(&app.base, datei, &e2, "198.51.100.71", "schlecht", "").await;
    assert_eq!(r["ok"], false, "{r}");
    assert_eq!(r["field"], "turnstile", "{r}");
    assert!(app.store.contact_by_email(&e2).await.is_err());

    // Falscher Schlüssel: abgelehnt, bevor Turnstile gefragt wird
    let falsch = dir.join("falscher-key");
    std::fs::write(&falsch, "falscher-schluessel-0123456789abcdef").unwrap();
    std::fs::set_permissions(&falsch, std::fs::Permissions::from_mode(0o600)).unwrap();
    let vorher = gesehen.lock().unwrap().len();
    let e3 = unique("php-falsch");
    let r = php_anmelden(
        &app.base,
        falsch.to_str().unwrap(),
        &e3,
        "198.51.100.72",
        "gut",
        "",
    )
    .await;
    assert_eq!(r["exception"], "RejectedException", "{r}");
    assert_eq!(gesehen.lock().unwrap().len(), vorher);
    assert!(app.store.contact_by_email(&e3).await.is_err());
    let _ = std::fs::remove_dir_all(&dir);
}

/// Mehrfach-Newsletter Stufe C (Karte CD5DB3F6) mit dem laufenden Programm und echten Mails: Website-Weg mit
/// `newsletter`, eigene Bestätigung je Newsletter, Versand an die Abos, Ein-Klick-Abmeldung nur dieses Newsletters.
#[tokio::test]
async fn p2_mehrere_newsletter_eigene_bestaetigung_versand_und_abmeldung_je_abo() {
    let (turnstile, _) = turnstile_attrappe().await;
    let dir = testdb::temp_dir().join(format!("nl-e2e-{}", unique("abo")));
    std::fs::create_dir_all(&dir).unwrap();
    let key = "e2e-website-schluessel-0123456789abcdef";
    let datei = dir.join("website-key");
    std::fs::write(&datei, format!("{key}\n")).unwrap();
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&datei, std::fs::Permissions::from_mode(0o600)).unwrap();
    let app = start_with(
        None,
        None,
        &[
            ("NEWSLETTER_WEBSITE_KEY", key),
            ("NEWSLETTER_TURNSTILE_SECRET", "turnstile-geheim"),
            ("NEWSLETTER_TURNSTILE_VERIFY_URL", &turnstile),
        ],
    )
    .await;
    // Die Verwaltung für weitere Newsletter kommt mit Stufe D; bis dahin direkt in der Datenbank.
    sqlx::query(
        "INSERT INTO newsletters (mandant_id, kennung, name, beschreibung) \
         VALUES (1, 'rezepte', 'Rezepte & Tipps', 'Monatliche Ernährungstipps')",
    )
    .execute(app.store.pool())
    .await
    .unwrap();
    assert_eq!(app.get("/subscribe/rezepte").await.status(), 200);
    assert_eq!(app.get("/subscribe/gibtsnicht").await.status(), 404);

    // Website: Anmeldung für „rezepte“ über die PHP-Bibliothek.
    let e = unique("abo");
    let datei = datei.to_str().unwrap();
    let r = php_anmelden(&app.base, datei, &e, "198.51.100.73", "gut", "rezepte").await;
    assert_eq!(r["ok"], true, "{r}");
    let id = app
        .mail_id(&e, "Bitte bestätigen Sie Ihre Anmeldung: Rezepte & Tipps")
        .await;
    let l = link(&app.mail_text(&id).await, "/confirm");
    let r = app
        .post_json("/api/confirm", json!({"token": token(&l)}))
        .await;
    assert_eq!(r.status(), 200);
    app.mail_id(&e, "Willkommen: Rezepte & Tipps").await;

    // Öffentliche Seite: dazu „Newsletter 1“, sofort und mit eigener Mail.
    let r = app
        .post_json(
            "/api/subscribe",
            json!({"email": e, "einwilligung": true, "newsletters": ["newsletter-1"]}),
        )
        .await;
    assert_eq!(r.status(), 200);
    let id = app
        .mail_id(&e, "Bitte bestätigen Sie Ihre Anmeldung: Newsletter 1")
        .await;
    let l = link(&app.mail_text(&id).await, "/confirm");
    app.post_json("/api/confirm", json!({"token": token(&l)}))
        .await;
    app.mail_id(&e, "Willkommen: Newsletter 1").await;

    // Versand an „rezepte“: Die laufende App verschickt ihn mit dem Abmelde-Link dieses Abos.
    let rezepte: u64 = sqlx::query_scalar("SELECT id FROM newsletters WHERE kennung = 'rezepte'")
        .fetch_one(app.store.pool())
        .await
        .unwrap();
    let campaign = app
        .store
        .create_campaign_fuer(
            "Kuerbissuppe",
            "Heute Suppe.",
            None,
            rezepte,
            chrono::Utc::now(),
        )
        .await
        .unwrap();
    app.store
        .approve_campaign(campaign, chrono::Utc::now())
        .await
        .unwrap();
    let id = app.mail_id(&e, "Kuerbissuppe").await;
    assert!(
        app.mail_text(&id)
            .await
            .contains("Von „Rezepte & Tipps“ abmelden")
    );

    // Ein Klick aus dem Mail-Programm (RFC 8058): nur dieses Abo.
    let h = app.mail_headers(&id).await;
    let url = h["List-Unsubscribe"][0]
        .as_str()
        .unwrap()
        .trim_start_matches('<')
        .split('>')
        .next()
        .unwrap()
        .to_string();
    let r = app
        .http
        .post(url)
        .form(&[("List-Unsubscribe", "One-Click")])
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 200);
    let abos: Vec<(String, String)> = sqlx::query_as(
        "SELECT n.kennung, a.status FROM abos a JOIN newsletters n ON n.id = a.newsletter_id \
         JOIN contacts c ON c.id = a.contact_id WHERE c.email = ? ORDER BY n.kennung",
    )
    .bind(&e)
    .fetch_all(app.store.pool())
    .await
    .unwrap();
    assert_eq!(
        abos,
        [
            ("newsletter-1".to_string(), "subscribed".to_string()),
            ("rezepte".to_string(), "unsubscribed".to_string()),
        ]
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// An entry for a tag over the earlier way of the website, which older copies of the PHP library still call. The
/// library itself has no method for it any more (card 0192E472): a tag comes with a form.
async fn earlier_tag_entry(app: &App, key: &str, tag: &str, email: &str, ip: &str) -> Value {
    let body = json!({"tag": tag, "email": email, "consent": true, "consent_version": "PLATZHALTER_VERSION",
        "consent_text": "PLATZHALTER_EINWILLIGUNG", "website": "", "source": "website", "reader_ip": ip,
        "turnstile": "gut"});
    let (status, answer) = app.website_call("preregister", key, body).await;
    json!({"ok": status == 200, "status": status, "immediate": answer["immediate"] == json!(true)})
}

/// Karte 1214D1B3: Die Website merkt Personen über die PHP-Bibliothek für ein Angebot vor. Erst der Klick in der
/// Mail setzt den Tag; zum Newsletter meldet er nicht an. Dazu alle fünf Werkzeuge des Assistenten.
#[tokio::test]
async fn v_interessentenliste_mit_double_opt_in_bis_zum_austragen() {
    let (turnstile, _) = turnstile_attrappe().await;
    let key = "e2e-website-schluessel-0123456789abcdef";
    let app = start_with(
        None,
        None,
        &[
            ("NEWSLETTER_WEBSITE_KEY", key),
            ("NEWSLETTER_TURNSTILE_SECRET", "turnstile-geheim"),
            ("NEWSLETTER_TURNSTILE_VERIFY_URL", &turnstile),
            ("NEWSLETTER_SEND_PER_MINUTE", "0"),
        ],
    )
    .await;
    let mut mcp = app.mcp(&[]);
    let (err, text, d) = mcp.werkzeug("tag_speichern", json!({"name": "Kurs"}));
    assert!(!err, "{text}");
    let kennung = d["kennung"].as_str().unwrap().to_string();
    let vormerken = |email: &str, ip: &str| {
        let (app, kennung, email, ip) = (&app, kennung.clone(), email.to_string(), ip.to_string());
        async move { earlier_tag_entry(app, key, &kennung, &email, &ip).await }
    };
    let anzahl = |mcp: &mut Mcp| {
        let (err, text, d) = mcp.werkzeug("interessenten", json!({"tag": "Kurs"}));
        assert!(!err, "{text}");
        d["anzahl"].as_u64().unwrap()
    };

    // Vormerken: eine Mail (die des Newsletters), noch kein Tag, noch nicht angemeldet.
    let neu = unique("vormerkung");
    let r = vormerken(&neu, "198.51.100.80").await;
    assert_eq!(r["ok"], true, "{r}");
    let answer_of_a_new_address = r.clone();
    let mid = app
        .mail_id(&neu, "Bitte bestätigen Sie Ihre Newsletter-Anmeldung")
        .await;
    let mail = app.mail_text(&mid).await;
    assert_ne!(app.contact(&neu).await.status, "subscribed");
    assert_eq!(anzahl(&mut mcp), 0);

    // Von Hand gesetzt, danach selbst über das Formular eingetragen: Die Adresse ist schon angemeldet, also keine
    // Bestätigung, sondern eine Info-Mail; der Nachweis entsteht trotzdem.
    let hand = unique("vonhand");
    app.kontakt(&hand, "subscribed").await;
    legacy_hand_tag(&app, &hand, "Kurs").await;
    let r = vormerken(&hand, "198.51.100.81").await;
    assert_eq!(r["ok"], true, "{r}");
    assert_eq!(
        r, answer_of_a_new_address,
        "the answer must not tell who is known"
    );
    let info_mid = app.mail_id(&hand, "Sie sind bereits angemeldet").await;
    let info = app.mail_text(&info_mid).await;
    assert!(info.contains("Sie sind bereits angemeldet"), "{info}");
    assert!(!info.contains("/preregistration/confirm"), "{info}");
    // A second entry within 24 hours: same answer, no second info mail.
    let again = vormerken(&hand, "198.51.100.83").await;
    assert_eq!(again, answer_of_a_new_address);
    tokio::time::sleep(Duration::from_millis(500)).await;
    let infos = app
        .mails_an(&hand)
        .await
        .iter()
        .filter(|m| m["Subject"] == "Sie sind bereits angemeldet")
        .count();
    assert_eq!(infos, 1);

    // Bestätigen wie auf der Seite hinter dem Link: ein Klick für Newsletter und Tag.
    let l = link(&mail, "/confirm");
    assert!(l.starts_with(&app.base), "{l}");
    assert_eq!(app.http.get(&l).send().await.unwrap().status(), 200);
    let r = app
        .post_json("/api/confirm", json!({"token": token(&l)}))
        .await;
    assert_eq!(r.status(), 200);

    // Eine Eintragung über ein Formular mit Tag meldet beim Newsletter an.
    assert_eq!(app.contact(&neu).await.status, "subscribed");
    assert_eq!(app.contact(&hand).await.status, "subscribed");
    assert_eq!(anzahl(&mut mcp), 2);

    // Filtern, Nachweis und Export in der Verwaltung.
    let w = app.verwalter(&["Verwaltung"]).await;
    let (s, t) = app.v_get(&w, "tags").await;
    assert_eq!(s, 200, "{t}");
    let t = t[0].clone();
    assert_eq!(
        (t["name"].as_str(), t["anzahl"].as_u64()),
        (Some("Kurs"), Some(2))
    );
    let tag_id = t["id"].as_u64().unwrap();
    let (s, l) = app.v_get(&w, &format!("recipients?tag={tag_id}")).await;
    assert_eq!(s, 200, "{l}");
    for e in [&neu, &hand] {
        assert!(l.to_string().contains(e.as_str()), "{l}");
    }
    let id = app.contact(&hand).await.id;
    let (s, p) = app.v_get(&w, &format!("recipients/{id}")).await;
    assert_eq!(s, 200, "{p}");
    let v = &p["vormerkungen"][0];
    assert!(
        v["confirmed_at"].is_null() && v["ohne_bestaetigung"] == true,
        "{p}"
    );
    assert_eq!(v["einwilligung_version"], "PLATZHALTER_VERSION", "{p}");
    assert_eq!(v["einwilligung_text"], "PLATZHALTER_EINWILLIGUNG", "{p}");
    let csv = app
        .http
        .get(format!(
            "{}/admin/api/recipients.csv?tag={tag_id}",
            app.base
        ))
        .header("cookie", format!("nl_verwaltung={}", w.token))
        .header("x-mail-bestaetigt", "ja")
        .send()
        .await
        .unwrap();
    assert_eq!(csv.status(), 200);
    let csv = csv.text().await.unwrap();
    assert!(csv.contains(&neu) && csv.contains("tag_seit"), "{csv}");

    // Dasselbe über den Assistenten.
    let (err, text, _) = mcp.werkzeug("tags", json!({}));
    assert!(!err && text.contains("Kurs"), "{text}");
    for format in ["liste", "csv"] {
        let (err, text, _) =
            mcp.werkzeug("interessenten", json!({"tag": "Kurs", "format": format}));
        assert!(!err && text.contains(&neu), "{format}: {text}");
    }

    // Ein Newsletter an alle erreicht auch die, die sich über das Formular eingetragen haben.
    let betreff = format!("Neuigkeiten {}", unique("interesse"));
    let nl = app.newsletter(&betreff);
    assert_eq!(app.freigeben(&nl).await, "2");
    app.warte_auf_bericht(&nl, |b| b["status"] == "done").await;
    app.mail_id(&hand, &betreff).await;
    app.mail_id(&neu, &betreff).await;
    let an_neu = app.mails_an(&neu).await;
    assert_eq!(
        an_neu.len(),
        3,
        "Bestätigung, Willkommen und Newsletter: {an_neu:?}"
    );

    // Austragen über den Link zum Tag (er steht in Mails an den Tag; hier der gespeicherte Token des Eintrags).
    let leave: String = sqlx::query_scalar(
        "SELECT token FROM tag_anmeldungen WHERE email_norm = ? AND widerrufen_at IS NULL",
    )
    .bind(neu.to_lowercase())
    .fetch_one(app.store.pool())
    .await
    .unwrap();
    let l = format!("{}/preregistration/unsubscribe?token={leave}", app.base);
    assert_eq!(app.http.get(&l).send().await.unwrap().status(), 200);
    let r = app
        .post_json("/api/preregistration/unsubscribe", json!({"token": leave}))
        .await;
    assert_eq!(r.status(), 200);
    assert_eq!(
        r.json::<Value>().await.unwrap(),
        json!({"ergebnis": "ausgetragen"})
    );
    assert_eq!(anzahl(&mut mcp), 1);

    // Löschen erst nach Rückfrage.
    let (err, text, _) = mcp.werkzeug("tag_loeschen", json!({"tag": "Kurs"}));
    assert!(!err && text.contains("1 Person"), "{text}");
    assert_eq!(anzahl(&mut mcp), 1);
    let (err, text, _) = mcp.werkzeug("tag_loeschen", json!({"tag": "Kurs", "bestaetigt": true}));
    assert!(!err, "{text}");
    let (err, text, d) = mcp.werkzeug("tags", json!({}));
    assert!(!err, "{text}");
    assert_eq!(d["tags"], json!([]));

    // Unbekannter Tag: eine Ausnahme für die Website, nichts gespeichert.
    let fremd = unique("ohnetag");
    let r = vormerken(&fremd, "198.51.100.82").await;
    assert_eq!(r["status"], 404, "{r}");
    assert!(app.store.contact_by_email(&fremd).await.is_err());
}

// ---------------------------------------------------------------------------------------------
// Mailserver in der Verwaltung (Konzept Mandanten, Stufe 1)

/// Angemeldete Person der Verwaltung (Sitzung direkt in der Datenbank; die Anmeldung selbst prüfen andere Tests).
struct Verwalter {
    email: String,
    token: String,
    csrf: String,
}

impl App {
    /// Legt eine Person in den Gruppen `gruppen` an und meldet sie an.
    async fn verwalter(&self, gruppen: &[&str]) -> Verwalter {
        let email = unique("msverwalter");
        let now = chrono::Utc::now();
        let (id, _) = newsletter::benutzer::anlegen(
            &self.store,
            &email,
            "Leitung",
            gruppen,
            None,
            newsletter::benutzer::einladung_ttl(),
            now,
        )
        .await
        .unwrap();
        let (token, csrf) =
            newsletter::benutzer::sitzung_anlegen(&self.store, id, "127.0.0.1", now)
                .await
                .unwrap();
        Verwalter { email, token, csrf }
    }

    async fn v_get(&self, w: &Verwalter, pfad: &str) -> (u16, Value) {
        let r = self
            .http
            .get(format!("{}/admin/api/{pfad}", self.base))
            .header("cookie", format!("nl_verwaltung={}", w.token))
            .send()
            .await
            .unwrap();
        let s = r.status().as_u16();
        (s, r.json().await.unwrap_or(Value::Null))
    }

    async fn v_post(&self, w: &Verwalter, pfad: &str, v: Value) -> (u16, Value) {
        let r = self
            .http
            .post(format!("{}/admin/api/{pfad}", self.base))
            .header("cookie", format!("nl_verwaltung={}", w.token))
            .header("x-csrf-token", &w.csrf)
            .header("x-mail-bestaetigt", "ja")
            .header("origin", &self.base)
            .json(&v)
            .send()
            .await
            .unwrap();
        let s = r.status().as_u16();
        (s, r.json().await.unwrap_or(Value::Null))
    }

    /// Wie `v_post`, aber ohne die Mail-Bestätigung: so kommt der erste Klick beim Server an.
    async fn v_post_roh(&self, w: &Verwalter, pfad: &str, v: Value) -> (u16, Value) {
        let r = self
            .http
            .post(format!("{}/admin/api/{pfad}", self.base))
            .header("cookie", format!("nl_verwaltung={}", w.token))
            .header("x-csrf-token", &w.csrf)
            .header("origin", &self.base)
            .json(&v)
            .send()
            .await
            .unwrap();
        let s = r.status().as_u16();
        (s, r.json().await.unwrap_or(Value::Null))
    }

    /// Eingabe für einen Mailserver, der auf Mailpit zeigt.
    fn ms_eingabe(&self, bezeichnung: &str, absender: &str, standard: bool) -> Value {
        let (h, p) = self.smtp.rsplit_once(':').unwrap();
        json!({
            "bezeichnung": bezeichnung, "host": h, "port": p.parse::<u16>().unwrap(), "tls": "none",
            "benutzer": "", "passwort": null, "absender_name": bezeichnung, "absender_adresse": absender,
            "antwort_an": "", "pro_minute": 0, "pro_stunde": 0, "pro_tag": 0, "standard": standard,
        })
    }

    /// The first sender on a mail server (made together with it from the sender fields).
    async fn sender_id(&self, w: &Verwalter, server: u64) -> u64 {
        let (_, l) = self.v_get(w, "senders").await;
        l["senders"]
            .as_array()
            .unwrap()
            .iter()
            .find(|x| x["mail_server"]["id"] == server)
            .unwrap_or_else(|| panic!("no sender on {server}: {l}"))["id"]
            .as_u64()
            .unwrap()
    }
}

/// Ohne SMTP_* in der Umgebung startet das Programm ohne Mailserver; in der Verwaltung angelegt, geht die
/// Test-Mail über ihn an die angemeldete Person in Mailpit. Das Passwort kommt nie zurück.
#[tokio::test]
async fn ms_mailserver_anlegen_und_test_mail() {
    let app = start_with(None, None, &[("SMTP_FROM", "")]).await;
    let w = app.verwalter(&["Verwaltung"]).await;
    let (s, l) = app.v_get(&w, "mail-servers").await;
    assert_eq!(s, 200, "{l}");
    assert_eq!(l["mailserver"], json!([]), "leer ohne Übernahme");

    // Ohne Mailserver geht die Bestätigungs-Mail nicht raus, die Anmeldung bleibt aber gespeichert.
    let leser = unique("msleser");
    let r = app
        .post_json(
            "/api/subscribe",
            json!({"email": leser, "einwilligung": true}),
        )
        .await;
    assert_eq!(r.status(), 200);

    let (s, a) = app
        .v_post(
            &w,
            "mail-servers",
            app.ms_eingabe("Praxis", "praxis@example.test", true),
        )
        .await;
    assert_eq!(s, 200, "{a}");
    let id = a["id"].as_u64().unwrap();
    let (_, l) = app.v_get(&w, "mail-servers").await;
    assert_eq!(l["mailserver"][0]["standard"], true, "{l}");
    assert_eq!(
        l["mailserver"][0]["absender_adresse"],
        "praxis@example.test"
    );

    let (s, t) = app
        .v_post(&w, &format!("mail-servers/{id}/test"), json!({}))
        .await;
    assert_eq!(s, 200, "{t}");
    assert_eq!(t["an"], w.email.as_str());
    let mid = app.mail_id(&w.email, "Test-Mail über „Praxis“").await;
    let h = app.mail_headers(&mid).await;
    let from = h["From"][0].as_str().unwrap();
    assert!(
        from.contains("praxis@example.test") && from.contains("Praxis"),
        "{from}"
    );

    // Fehlerfall: Mailserver nicht erreichbar → einfacher Text, kein technischer Fehler.
    // Mit Anmeldung: das Passwort steht nur verschlüsselt in der Datenbank und kommt nie zurück.
    let mut kaputt = app.ms_eingabe("Kaputt", "kaputt@example.test", false);
    kaputt["host"] = json!("127.0.0.1");
    kaputt["port"] = json!(free_port());
    kaputt["tls"] = json!("required");
    kaputt["benutzer"] = json!("nutzer");
    kaputt["passwort"] = json!("geheim-nie-zurueck");
    let (s, a) = app.v_post(&w, "mail-servers", kaputt).await;
    assert_eq!(s, 200, "{a}");
    let kid = a["id"].as_u64().unwrap();
    let (_, l) = app.v_get(&w, "mail-servers").await;
    let roh = l.to_string();
    assert!(
        !roh.contains("geheim-nie-zurueck"),
        "Passwort an der Oberfläche: {roh}"
    );
    assert!(roh.contains("\"passwort_gespeichert\":true"), "{roh}");
    let pw: Option<String> = sqlx::query_scalar("SELECT passwort FROM mailserver WHERE id = ?")
        .bind(kid)
        .fetch_one(app.store.pool())
        .await
        .unwrap();
    let pw = pw.expect("Passwort gespeichert");
    assert!(pw.starts_with("v1:") && !pw.contains("geheim"), "{pw}");
    let (s, t) = app
        .v_post(&w, &format!("mail-servers/{kid}/test"), json!({}))
        .await;
    assert_eq!(s, 502, "{t}");
    assert!(
        t["fehler"].as_str().unwrap().contains("nicht erreichbar"),
        "{t}"
    );

    // Löschen: nicht, solange ein Absender ihn nutzt; ohne seinen Absender schon.
    let (s, t) = app
        .v_post(&w, &format!("mail-servers/{id}/delete"), json!({}))
        .await;
    assert_eq!(s, 409, "{t}");
    let (s, t) = app
        .v_post(&w, &format!("mail-servers/{kid}/delete"), json!({}))
        .await;
    assert_eq!(s, 409, "{t}");
    let sid = app.sender_id(&w, kid).await;
    let (s, t) = app
        .v_post(&w, &format!("senders/{sid}/delete"), json!({}))
        .await;
    assert_eq!(s, 200, "{t}");
    let (s, t) = app
        .v_post(&w, &format!("mail-servers/{kid}/delete"), json!({}))
        .await;
    assert_eq!(s, 200, "{t}");
    let (_, l) = app.v_get(&w, "mail-servers").await;
    assert_eq!(l["mailserver"].as_array().unwrap().len(), 1, "{l}");
}

/// Zwei Mailserver: der dem Newsletter zugewiesene verschickt (Absender in Mailpit), der andere bleibt Standard; ein
/// freigegebener Versand behält seinen Server, und im Entwurf gibt es keine zweite Wahl (Karte 9BF35111).
#[tokio::test]
async fn ms_two_mail_servers_the_assigned_one_sends() {
    let app = start().await;
    let w = app.verwalter(&["Verwaltung"]).await;
    // Der erste kam aus der Umgebung (Übernahme) und ist Standard.
    let (_, l) = app.v_get(&w, "mail-servers").await;
    assert_eq!(l["mailserver"].as_array().unwrap().len(), 1, "{l}");
    assert_eq!(
        l["mailserver"][0]["absender_adresse"],
        "newsletter@example.test"
    );
    let standard = l["mailserver"][0]["id"].as_u64().unwrap();
    let (s, a) = app
        .v_post(
            &w,
            "mail-servers",
            app.ms_eingabe("Verein", "verein@example.test", false),
        )
        .await;
    assert_eq!(s, 200, "{a}");
    let verein = a["id"].as_u64().unwrap();
    let sender = app.sender_id(&w, verein).await;
    let (s, t) = app
        .v_post(&w, "senders/assignment", json!({"sender": sender}))
        .await;
    assert_eq!(s, 200, "{t}");
    let (_, l) = app.v_get(&w, "senders").await;
    assert_eq!(l["assignment"], json!(sender), "{l}");

    let leser = unique("msleser");
    app.kontakt(&leser, "subscribed").await;
    let betreff = format!("Vereinsnachrichten {}", &leser[7..13]);
    let id = app.newsletter(&betreff);
    // Die Wahl je Entwurf gibt es nicht mehr.
    let (s, _) = app
        .v_post(
            &w,
            &format!("campaigns/{id}/mail-servers"),
            json!({"mailserver": standard}),
        )
        .await;
    assert!(s >= 400, "{s}");
    assert_eq!(app.freigeben(&id).await, "1");
    app.warte_auf_bericht(&id, |b| b["status"] == "done").await;
    let m = app.mails_an(&leser).await;
    assert_eq!(m.len(), 1, "{m:?}");
    let h = app.mail_headers(m[0]["ID"].as_str().unwrap()).await;
    let from = h["From"][0].as_str().unwrap();
    assert!(from.contains("verein@example.test"), "{from}");
    // Gewählt: weder Absender noch Server löschbar. Zurück auf den Standard, dann geht es; der Newsletter behält
    // seinen Bericht.
    let (s, t) = app
        .v_post(&w, &format!("mail-servers/{verein}/delete"), json!({}))
        .await;
    assert_eq!(s, 409, "{t}");
    let (s, t) = app
        .v_post(&w, &format!("senders/{sender}/delete"), json!({}))
        .await;
    assert_eq!(s, 409, "{t}");
    let (s, t) = app
        .v_post(&w, "senders/assignment", json!({"sender": null}))
        .await;
    assert_eq!(s, 200, "{t}");
    let (s, t) = app
        .v_post(&w, &format!("senders/{sender}/delete"), json!({}))
        .await;
    assert_eq!(s, 200, "{t}");
    let (s, t) = app
        .v_post(&w, &format!("mail-servers/{verein}/delete"), json!({}))
        .await;
    assert_eq!(s, 200, "{t}");
    assert_eq!(app.bericht(&id)["sent"], 1);
}

/// Nur mit dem Recht „Mailserver einrichten“: alle Mailserver-Routen sind sonst 403, auch die Zuweisung.
#[tokio::test]
async fn ms_rechte() {
    let app = start().await;
    newsletter::benutzer::create_role(
        &app.store,
        "Redaktion",
        "Newsletter schreiben",
        &["versand.lesen", "versand.bearbeiten"],
        "web",
        None,
        chrono::Utc::now(),
    )
    .await
    .unwrap();
    let red = app.verwalter(&["Redaktion"]).await;
    let pflege = app.verwalter(&["Adresspflege"]).await;
    let chef = app.verwalter(&["Verwaltung"]).await;
    let (_, l) = app.v_get(&chef, "mail-servers").await;
    let id = l["mailserver"][0]["id"].as_u64().unwrap();
    for w in [&red, &pflege] {
        assert_eq!(app.v_get(w, "mail-servers").await.0, 403);
        assert_eq!(
            app.v_post(
                w,
                "mail-servers",
                app.ms_eingabe("X", "x@example.test", false)
            )
            .await
            .0,
            403
        );
        assert_eq!(
            app.v_post(
                w,
                &format!("mail-servers/{id}"),
                app.ms_eingabe("X", "x@example.test", true)
            )
            .await
            .0,
            403
        );
        assert_eq!(
            app.v_post(w, &format!("mail-servers/{id}/test"), json!({}))
                .await
                .0,
            403
        );
        assert_eq!(
            app.v_post(w, &format!("mail-servers/{id}/delete"), json!({}))
                .await
                .0,
            403
        );
    }
    // Den Absender des Newsletters wählt nur, wer Mailserver einrichten darf (Karten 9BF35111, CE415332).
    for w in [&red, &pflege] {
        assert_eq!(app.v_get(w, "senders").await.0, 403);
        assert_eq!(
            app.v_post(w, "senders/assignment", json!({"sender": null}))
                .await
                .0,
            403
        );
    }
    assert_eq!(app.v_get(&chef, "mail-servers").await.0, 200);
    assert_eq!(
        app.store.mailserver_liste(1).await.unwrap().len(),
        1,
        "nichts verändert"
    );
}

/// Ein anderer Absender wird Standard für alle (Karte CE415332): danach ist genau dieser der Standard, der alte nicht
/// mehr; ohne das Recht „Mailserver einrichten“ 403, unbekannte Nummer 404.
#[tokio::test]
async fn ms_zum_standard_machen() {
    let app = start().await;
    let chef = app.verwalter(&["Verwaltung"]).await;
    let pflege = app.verwalter(&["Adresspflege"]).await;
    let (_, l) = app.v_get(&chef, "mail-servers").await;
    let alt = l["mailserver"][0]["id"].as_u64().unwrap();
    let alt_sender = app.sender_id(&chef, alt).await;
    let (s, neu) = app
        .v_post(
            &chef,
            "mail-servers",
            app.ms_eingabe("Verein", "verein@example.test", false),
        )
        .await;
    assert_eq!(s, 200, "{neu}");
    let neu = neu["id"].as_u64().unwrap();
    let sender = app.sender_id(&chef, neu).await;

    let (s, j) = app
        .v_post(&pflege, &format!("senders/{sender}/default"), json!({}))
        .await;
    assert_eq!(s, 403, "{j}");
    let (s, j) = app.v_post(&chef, "senders/999999/default", json!({})).await;
    assert_eq!(s, 404, "{j}");

    let (s, j) = app
        .v_post(&chef, &format!("senders/{sender}/default"), json!({}))
        .await;
    assert_eq!(s, 200, "{j}");
    let (_, l) = app.v_get(&chef, "senders").await;
    let standard: Vec<u64> = l["senders"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|x| x["standard"] == true)
        .map(|x| x["id"].as_u64().unwrap())
        .collect();
    assert_eq!(standard, vec![sender], "{l}");
    // Der alte Absender ist jetzt löschbar und mit ihm sein Server, der neue Standard nicht.
    let (s, _) = app
        .v_post(&chef, &format!("senders/{sender}/delete"), json!({}))
        .await;
    assert_eq!(s, 409);
    let (s, j) = app
        .v_post(&chef, &format!("senders/{alt_sender}/delete"), json!({}))
        .await;
    assert_eq!(s, 200, "{j}");
    let (s, j) = app
        .v_post(&chef, &format!("mail-servers/{alt}/delete"), json!({}))
        .await;
    assert_eq!(s, 200, "{j}");
    // Zweimal hintereinander schadet nicht.
    let (s, _) = app
        .v_post(&chef, &format!("senders/{sender}/default"), json!({}))
        .await;
    assert_eq!(s, 200);
}

/// Der Seitenkopf nennt den Kunden (Karte 046F640A), nicht den Absender: die Sitzung liefert nur den Kunden,
/// auch ohne Mailserver.
#[tokio::test]
async fn ms_ohne_mailserver_hat_der_kopf_einen_namen() {
    let app = start_with(None, None, &[("SMTP_FROM", "")]).await;
    let w = app.verwalter(&["Verwaltung"]).await;
    let (s, j) = app.v_get(&w, "session").await;
    assert_eq!(s, 200, "{j}");
    assert_eq!(j["mandant"]["name"], "Standard", "{j}");
    assert!(j.get("absender").is_none(), "{j}");
    let (s, l) = app.v_get(&w, "mail-servers").await;
    assert_eq!(s, 200);
    assert_eq!(l["mailserver"], json!([]));
}

/// Ein Absendername mit E-Mail-Adresse oder spitzen Klammern wirkt in Postfächern wie eine Fälschung
/// (Karte 046F640A): Anlegen und Ändern lehnen ihn ab und sagen, was ins Feld gehört.
#[tokio::test]
async fn ms_absendername_mit_adresse_wird_abgelehnt() {
    let app = start().await;
    let w = app.verwalter(&["Verwaltung"]).await;
    let (_, l) = app.v_get(&w, "mail-servers").await;
    let id = l["mailserver"][0]["id"].as_u64().unwrap();
    for name in [
        "Name <a@example.test>",
        "a@example.test",
        "Praxis (info@example.test)",
        "Praxis <",
        "> Praxis",
    ] {
        let mut e = app.ms_eingabe("Zweiter", "zwei@example.test", false);
        e["absender_name"] = json!(name);
        for pfad in ["mail-servers".to_string(), format!("mail-servers/{id}")] {
            e["standard"] = json!(pfad != "mail-servers");
            let (s, j) = app.v_post(&w, &pfad, e.clone()).await;
            assert_eq!(s, 422, "{pfad} {name:?}: {j}");
            let text = j["fehler"].as_str().unwrap_or_default();
            assert!(text.contains("Praxis Muster"), "{pfad} {name:?}: {j}");
        }
    }
    let (_, nachher) = app.v_get(&w, "mail-servers").await;
    assert_eq!(nachher, l, "abgelehnte Eingaben ändern nichts");
    // Ein „@“ ohne Adresse ist ein Name.
    let mut e = app.ms_eingabe("Zweiter", "zwei@example.test", false);
    e["absender_name"] = json!("Praxis @ Muster");
    let (s, j) = app.v_post(&w, "mail-servers", e).await;
    assert_eq!(s, 200, "{j}");
}

/// Bestehende Einträge mit Adresse im Absendernamen: Hinweis in „Mailserver“ und auf der Übersicht, geändert
/// wird nichts, auch nicht beim nächsten Start.
#[tokio::test]
async fn ms_bestehender_absendername_mit_adresse_bekommt_hinweis() {
    let db = testdb::fresh_url().await;
    let app = start_with(Some(db.clone()), None, &[]).await;
    let w = app.verwalter(&["Verwaltung"]).await;
    let hinweise = |u: &Value| {
        u["warnungen"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|x| x["art"] == "absendername")
            .map(|x| x["text"].as_str().unwrap().to_string())
            .collect::<Vec<_>>()
    };
    let (_, l) = app.v_get(&w, "mail-servers").await;
    assert_eq!(l["mailserver"][0]["absender_hinweis"], Value::Null, "{l}");
    let (s, u) = app.v_get(&w, "overview").await;
    assert_eq!(s, 200, "{u}");
    assert!(hinweise(&u).is_empty(), "{u}");

    // So wie vor dieser Prüfung gespeichert.
    let alt = "Newsletter <newsletter@example.test>";
    sqlx::query("UPDATE senders SET name = ?")
        .bind(alt)
        .execute(app.store.pool())
        .await
        .unwrap();
    drop(app);
    let app = start_with(Some(db), None, &[]).await;

    let (_, l) = app.v_get(&w, "mail-servers").await;
    let m = &l["mailserver"][0];
    assert_eq!(m["absender_name"], alt, "nichts still geändert");
    let h = m["absender_hinweis"].as_str().unwrap_or_default();
    assert!(h.contains("Praxis Muster"), "{l}");
    let (_, u) = app.v_get(&w, "overview").await;
    let h = hinweise(&u);
    assert_eq!(h.len(), 1, "{u}");
    assert!(
        h[0].contains(m["absender_adresse"].as_str().unwrap()) && h[0].contains("Praxis Muster"),
        "{u}"
    );
}

/// Die Zeile „Anmeldung“ an der Karte und der Hinweis darüber sagen dasselbe: Passwort gespeichert, fehlt oder
/// nicht lesbar (gespeichert, aber mit dem aktuellen Schlüssel nicht zu entschlüsseln).
#[tokio::test]
async fn ms_passwort_status_passt_zum_hinweis() {
    let app = start().await;
    let w = app.verwalter(&["Verwaltung"]).await;
    let mit = |bez: &str, pw: Option<&str>| {
        let mut e = app.ms_eingabe(bez, "status@example.test", false);
        e["benutzer"] = json!("nutzer");
        e["tls"] = json!("required");
        e["passwort"] = pw.map_or(json!(null), |p| json!(p));
        e
    };
    let (s, a) = app
        .v_post(&w, "mail-servers", mit("Mit", Some("geheim")))
        .await;
    assert_eq!(s, 200, "{a}");
    let mit_id = a["id"].as_u64().unwrap();
    let (s, a) = app.v_post(&w, "mail-servers", mit("Ohne", None)).await;
    assert_eq!(s, 200, "{a}");
    let ohne_id = a["id"].as_u64().unwrap();

    let status = |l: &serde_json::Value, id: u64| {
        let m = l["mailserver"]
            .as_array()
            .unwrap()
            .iter()
            .find(|m| m["id"].as_u64() == Some(id))
            .unwrap()
            .clone();
        (m["passwort_status"].clone(), m["passwort_problem"].clone())
    };
    let (_, l) = app.v_get(&w, "mail-servers").await;
    assert_eq!(
        status(&l, mit_id),
        (json!("gespeichert"), json!(null)),
        "{l}"
    );
    assert_eq!(status(&l, ohne_id).0, json!("fehlt"), "{l}");

    // Schlüssel passt nicht mehr (hier: unlesbarer Wert in der Datenbank).
    sqlx::query("UPDATE mailserver SET passwort = 'v1:AAAAAAAAAAAAAAAAAAAAAAAA' WHERE id = ?")
        .bind(mit_id)
        .execute(app.store.pool())
        .await
        .unwrap();
    let (_, l) = app.v_get(&w, "mail-servers").await;
    let (st, problem) = status(&l, mit_id);
    assert_eq!(st, json!("nicht lesbar"), "{l}");
    assert!(problem.is_string(), "{l}");
}

impl App {
    /// POST an die Verwaltung beim Kunden `kunde` (Kopfzeile wie die Oberfläche).
    /// A key that existed before the key file was the only way (typed keys stay valid).
    async fn store_website_key(&self, customer: u64, key: &str) {
        newsletter::customer::save_settings(
            &self.store.fuer(customer),
            &newsletter::customer::CustomerSettings {
                website_schluessel: Some(key.into()),
                ..Default::default()
            },
            &newsletter::encryption::EncryptionKey::from_text(SCHLUESSEL).unwrap(),
            None,
            chrono::Utc::now(),
        )
        .await
        .unwrap();
    }

    /// The customer-wide Turnstile secret of the earlier setup (no longer editable; forms have their own).
    async fn store_turnstile_secret(&self, customer: u64, secret: &str) {
        let key = newsletter::encryption::EncryptionKey::from_text(SCHLUESSEL).unwrap();
        sqlx::query("UPDATE mandanten SET turnstile_secret = ? WHERE id = ?")
            .bind(key.encrypt(secret))
            .bind(customer)
            .execute(self.store.pool())
            .await
            .unwrap();
    }

    async fn k_post(&self, w: &Verwalter, kunde: u64, pfad: &str, v: Value) -> (u16, Value) {
        let r = self
            .http
            .post(format!("{}/admin/api/{pfad}", self.base))
            .header("cookie", format!("nl_verwaltung={}", w.token))
            .header("x-csrf-token", &w.csrf)
            .header("origin", &self.base)
            .header("x-mail-bestaetigt", "ja")
            .header("x-mandant", kunde.to_string())
            .json(&v)
            .send()
            .await
            .unwrap();
        let s = r.status().as_u16();
        (s, r.json().await.unwrap_or(Value::Null))
    }

    /// Anmeldung, wie sie der Server einer Website weiterreicht.
    async fn website_anmelden(&self, email: &str, schluessel: &str) -> u16 {
        let body = json!({"email": email, "einwilligung": true, "website": "", "quelle": "",
                          "leser_ip": "198.51.100.70", "turnstile": "gut"})
        .to_string();
        let zeit = chrono::Utc::now().timestamp();
        self.http
            .post(format!("{}/api/website/anmelden", self.base))
            .header("content-type", "application/json")
            .header("x-newsletter-zeit", zeit.to_string())
            .header(
                "x-newsletter-signatur",
                newsletter::website::signature(schluessel, zeit, body.as_bytes()),
            )
            .body(body)
            .send()
            .await
            .unwrap()
            .status()
            .as_u16()
    }

    /// Status des Kontakts `email` bei Kunde `kunde` (gleiche Adresse kann bei zwei Kunden stehen).
    async fn status_von(&self, email: &str, kunde: u64) -> String {
        sqlx::query_scalar("SELECT status FROM contacts WHERE email = ? AND mandant_id = ?")
            .bind(email)
            .bind(kunde)
            .fetch_one(self.store.pool())
            .await
            .unwrap()
    }

    /// Wartet, bis an `to` eine Mail mit Betreff-Anfang `betreff` liegt, deren Text einen Link mit `pfad` enthält;
    /// `ohne_k` verlangt, dass es kein Link unter `/c/…` ist (der Link von Kunde 1 hat keine Kennung im Pfad).
    async fn mail_mit_link(&self, to: &str, betreff: &str, pfad: &str, ohne_k: bool) -> String {
        for _ in 0..600 {
            for m in self.mails_an(to).await {
                if !m["Subject"]
                    .as_str()
                    .is_some_and(|s| s.starts_with(betreff))
                {
                    continue;
                }
                let text = self.mail_text(m["ID"].as_str().unwrap()).await;
                let pass =
                    text.contains(&format!("{pfad}?token=")) && (!ohne_k || !text.contains("/c/"));
                if pass {
                    return link(&text, pfad);
                }
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        panic!("keine Mail {betreff:?} mit Link {pfad} an {to}");
    }

    async fn customer_of(&self, email: &str) -> u64 {
        sqlx::query_scalar("SELECT mandant_id FROM contacts WHERE email = ?")
            .bind(email)
            .fetch_one(self.store.pool())
            .await
            .unwrap()
    }
}

/// Wartet über das Werkzeug `bericht`, bis der Versand `id` des Kunden `kunde` `soll` Mails verschickt hat.
async fn mcp_bericht_wartet(m: &mut Mcp, kunde: &str, id: u64, soll: u64) {
    let mut letzte = Value::Null;
    for _ in 0..600 {
        let (f, t, d) = m.werkzeug("bericht", json!({"kunde": kunde, "id": id}));
        assert!(!f, "{t}");
        if d["sent"] == soll || d["gesendet"] == soll {
            return;
        }
        letzte = d;
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    panic!("Versand {id} erreicht {soll} nicht: {letzte}");
}

/// Mandanten Stufe 2 mit dem echten Programm: zweiter Kunde mit eigenem Absender, eigener Anmeldeseite und
/// Website-Anbindung; Versand über den Assistenten nur an dessen Empfänger; danach Schlüsselwechsel.
#[tokio::test]
async fn z_zwei_kunden_website_versand_assistent_und_schluesselwechsel() {
    const SCHLUESSEL_ERSTER: &str = "erster-kunde-schluessel-0123456789abcdef";
    const SCHLUESSEL_VEREIN: &str = "verein-kunde-schluessel-0123456789abcdef";
    const NEU: &str = "ZmVkY2JhOTg3NjU0MzIxMGZlZGNiYTk4NzY1NDMyMTA=";
    let (turnstile, _) = turnstile_attrappe().await;
    let app = start_with(
        None,
        None,
        &[
            ("NEWSLETTER_TURNSTILE_VERIFY_URL", &turnstile),
            ("NEWSLETTER_WEBSITE_KEY", SCHLUESSEL_ERSTER),
            ("NEWSLETTER_TURNSTILE_SECRET", "turnstile-geheim"),
        ],
    )
    .await;
    let chef = app.verwalter(&["Verwaltung"]).await;
    let (s, a) = app
        .v_post(&chef, "customers", json!({"name": "Beispielverein"}))
        .await;
    assert_eq!(s, 200, "{a}");
    let verein = a["id"].as_u64().unwrap();
    let (s, a) = app
        .k_post(
            &chef,
            verein,
            "mail-servers",
            app.ms_eingabe("Beispielverein", "verein@example.test", true),
        )
        .await;
    assert_eq!(s, 200, "{a}");
    let pruefer = unique("vorstand");
    app.store_website_key(verein, SCHLUESSEL_VEREIN).await;
    let (s, a) = app
        .k_post(
            &chef,
            verein,
            "settings",
            json!({"thema": "Neues vom Verein", "pruefadressen": pruefer}),
        )
        .await;
    assert_eq!(s, 200, "{a}");
    app.store_turnstile_secret(verein, "turnstile-geheim").await;

    // Eigene Anmeldeseite und eigene Texte.
    assert_eq!(app.get("/c/beispielverein/subscribe").await.status(), 200);
    assert_eq!(app.get("/c/gibtsnicht/subscribe").await.status(), 404);
    let t: Value = app
        .get("/api/settings?kunde=beispielverein")
        .await
        .json()
        .await
        .unwrap();
    assert_eq!(t["thema"], "Neues vom Verein", "{t}");
    assert_eq!(t["absender"], "Beispielverein", "{t}");

    // Der Schlüssel entscheidet, bei welchem Kunden die Website-Anmeldung landet.
    let patient = unique("patient");
    let mitglied = unique("mitglied");
    assert_eq!(app.website_anmelden(&patient, SCHLUESSEL_ERSTER).await, 200);
    assert_eq!(
        app.website_anmelden(&mitglied, SCHLUESSEL_VEREIN).await,
        200
    );
    assert_eq!(app.customer_of(&patient).await, 1);
    assert_eq!(app.customer_of(&mitglied).await, verein);
    let id = app.mail_id(&mitglied, "Bitte bestätigen Sie").await;
    let l = link(&app.mail_text(&id).await, "/c/beispielverein/confirm");
    let r = app
        .post_json("/api/confirm", json!({"token": token(&l)}))
        .await;
    assert_eq!(r.status(), 200);
    // Auch der Kontakt von Kunde 1 ist bestätigt; sonst bewiese „keine Mail an patient“ unten nichts.
    let id = app.mail_id(&patient, "Bitte bestätigen Sie").await;
    let l = link(&app.mail_text(&id).await, "/confirm");
    let r = app
        .post_json("/api/confirm", json!({"token": token(&l)}))
        .await;
    assert_eq!(r.status(), 200);
    assert_eq!(app.status_von(&patient, 1).await, "subscribed");
    // Dieselbe Adresse bei beiden Kunden: zwei getrennte Kontakte, je mit eigener Bestätigung.
    let gleich = unique("gleich");
    assert_eq!(app.website_anmelden(&gleich, SCHLUESSEL_ERSTER).await, 200);
    assert_eq!(app.website_anmelden(&gleich, SCHLUESSEL_VEREIN).await, 200);
    for (kunde, pfad) in [(1, "/confirm"), (verein, "/c/beispielverein/confirm")] {
        let l = app
            .mail_mit_link(&gleich, "Bitte bestätigen Sie", pfad, kunde == 1)
            .await;
        let r = app
            .post_json("/api/confirm", json!({"token": token(&l)}))
            .await;
        assert_eq!(r.status(), 200, "{kunde}");
        assert_eq!(app.status_von(&gleich, kunde).await, "subscribed");
    }

    // Der Assistent arbeitet für den genannten Kunden; versendet wird nur an dessen Empfänger.
    let mut m = app.mcp(&[]);
    let (f, t, _) = m.werkzeug("newsletters", json!({}));
    assert!(!f && t.contains("Beispielverein"), "{t}");
    let betreff = format!("Vereinsfest {}", &unique("v")[4..14]);
    let (f, t, d) = m.werkzeug(
        "entwurf_speichern",
        json!({"kunde": "Beispielverein", "betreff": betreff, "text": "Hallo zusammen"}),
    );
    assert!(!f, "{t}");
    let nr = d["id"].as_u64().unwrap();
    let (f, t, _) = m.werkzeug(
        "test_mail_senden",
        json!({"kunde": "Beispielverein", "id": nr}),
    );
    assert!(!f, "{t}");
    let id = app.mail_id(&pruefer, "[Test]").await;
    let code = code_aus(&app.mail_text(&id).await);
    let (f, t, d) = m.werkzeug(
        "freigeben",
        json!({"kunde": "Beispielverein", "id": nr, "freigabe_code": code}),
    );
    assert!(!f, "{t}");
    // Nur die zwei bestätigten Kontakte des Vereins; patient (Kunde 1) und gleich bei Kunde 1 zählen nicht.
    assert_eq!(d["empfaenger"], 2, "{t}");
    let id = app.mail_id(&mitglied, &betreff).await;
    let kopf = app.mail_headers(&id).await.to_string();
    assert!(kopf.contains("verein@example.test"), "{kopf}");
    assert!(kopf.contains("/c/beispielverein/unsubscribe"), "{kopf}");
    let gleich_id = app.mail_id(&gleich, &betreff).await;
    let kopf = app.mail_headers(&gleich_id).await.to_string();
    assert!(kopf.contains("/c/beispielverein/unsubscribe"), "{kopf}");
    mcp_bericht_wartet(&mut m, "Beispielverein", nr, 2).await;
    assert!(
        app.mails_an(&patient)
            .await
            .iter()
            .all(|m| m["Subject"] != json!(betreff)),
        "Newsletter beim Empfänger des anderen Kunden"
    );
    assert_eq!(
        app.mails_an(&gleich)
            .await
            .iter()
            .filter(|m| m["Subject"] == json!(betreff))
            .count(),
        1,
        "dieselbe Adresse bei Kunde 1 bekam den Newsletter des Vereins mit"
    );

    // Abmelden mit dem Link des Vereins trifft nur den Kontakt des Vereins; bei Kunde 1 bleibt die Adresse angemeldet.
    let l = link(
        &app.mail_text(&gleich_id).await,
        "/c/beispielverein/unsubscribe",
    );
    let r = app
        .post_json("/api/unsubscribe", json!({"token": token(&l)}))
        .await;
    assert_eq!(r.status(), 200);
    assert_eq!(app.status_von(&gleich, verein).await, "unsubscribed");
    assert_eq!(app.status_von(&gleich, 1).await, "subscribed");
    assert_eq!(app.status_von(&mitglied, verein).await, "subscribed");

    // Umgekehrt: Versand von Kunde 1 erreicht patient und gleich (dort noch angemeldet), nie den Verein.
    let praxis: String = sqlx::query_scalar("SELECT name FROM mandanten WHERE id = 1")
        .fetch_one(app.store.pool())
        .await
        .unwrap();
    let pruefer1 = unique("praxispruefer");
    app.pruefadressen(&pruefer1).await;
    let betreff1 = format!("Praxisinfo {}", &unique("p")[4..14]);
    let (f, t, d) = m.werkzeug(
        "entwurf_speichern",
        json!({"kunde": praxis, "betreff": betreff1, "text": "Hallo Praxis"}),
    );
    assert!(!f, "{t}");
    let nr1 = d["id"].as_u64().unwrap();
    let (f, t, _) = m.werkzeug("test_mail_senden", json!({"kunde": praxis, "id": nr1}));
    assert!(!f, "{t}");
    let id = app.mail_id(&pruefer1, "[Test]").await;
    let code = code_aus(&app.mail_text(&id).await);
    let (f, t, d) = m.werkzeug(
        "freigeben",
        json!({"kunde": praxis, "id": nr1, "freigabe_code": code}),
    );
    assert!(!f, "{t}");
    assert_eq!(d["empfaenger"], 2, "patient und gleich bei Kunde 1: {t}");
    app.mail_id(&patient, &betreff1).await;
    let id = app.mail_id(&gleich, &betreff1).await;
    let kopf = app.mail_headers(&id).await.to_string();
    assert!(!kopf.contains("/c/beispielverein"), "{kopf}");
    mcp_bericht_wartet(&mut m, &praxis, nr1, 2).await;
    assert!(
        app.mails_an(&mitglied)
            .await
            .iter()
            .all(|m| m["Subject"] != json!(betreff1)),
        "Newsletter von Kunde 1 beim Empfänger des Vereins"
    );
    drop(m);

    // Schlüsselwechsel: einmal mit beiden Schlüsseln starten, danach genügt der neue.
    let db = app.db.clone();
    drop(app);
    let vorher = start_with(
        Some(db.clone()),
        None,
        &[
            ("NEWSLETTER_ENCRYPTION_KEY", NEU),
            ("NEWSLETTER_ENCRYPTION_KEY_OLD", SCHLUESSEL),
            ("NEWSLETTER_TURNSTILE_VERIFY_URL", &turnstile),
        ],
    )
    .await;
    assert_eq!(
        vorher
            .website_anmelden(&unique("wechsel"), SCHLUESSEL_VEREIN)
            .await,
        200
    );
    drop(vorher);
    let danach = start_with(
        Some(db),
        None,
        &[
            ("NEWSLETTER_ENCRYPTION_KEY", NEU),
            ("NEWSLETTER_TURNSTILE_VERIFY_URL", &turnstile),
        ],
    )
    .await;
    let spaeter = unique("spaeter");
    assert_eq!(
        danach.website_anmelden(&spaeter, SCHLUESSEL_VEREIN).await,
        200
    );
    assert_eq!(danach.customer_of(&spaeter).await, verein);
    danach.mail_id(&spaeter, "Bitte bestätigen Sie").await;
}

/// Ändert die Verwaltung die Adresse eines Empfängers beim zweiten Kunden, führt der Bestätigungs-Link auf dessen
/// Seite (Name und Farbe), nicht auf die allgemeine des ersten Kunden.
#[tokio::test]
async fn z_adresswechsel_beim_zweiten_kunden_verlinkt_auf_seine_seite() {
    let app = start().await;
    let chef = app.verwalter(&["Verwaltung"]).await;
    let (s, a) = app
        .v_post(&chef, "customers", json!({"name": "Beispielverein"}))
        .await;
    assert_eq!(s, 200, "{a}");
    let verein = a["id"].as_u64().unwrap();
    let (s, a) = app
        .k_post(
            &chef,
            verein,
            "mail-servers",
            app.ms_eingabe("Beispielverein", "verein@example.test", true),
        )
        .await;
    assert_eq!(s, 200, "{a}");

    let alt = unique("mitglied");
    let (s, a) = app
        .k_post(&chef, verein, "recipients", json!({"email": alt}))
        .await;
    assert_eq!(s, 200, "{a}");
    let id = a["id"].as_u64().unwrap();
    let mail = app.mail_id(&alt, "Bitte bestätigen Sie").await;
    let l = link(&app.mail_text(&mail).await, "/c/beispielverein/confirm");
    let r = app
        .post_json("/api/confirm", json!({"token": token(&l)}))
        .await;
    assert_eq!(r.status(), 200);

    let neu = unique("mitglied-neu");
    let (s, a) = app
        .k_post(
            &chef,
            verein,
            &format!("recipients/{id}/address"),
            json!({"email": neu}),
        )
        .await;
    assert_eq!(s, 200, "{a}");
    let mail = app.mail_id(&neu, "Bitte bestätigen Sie").await;
    let l = link(&app.mail_text(&mail).await, "/confirm");
    assert!(
        l.starts_with(&format!("{}/c/beispielverein/confirm?token=", app.base)),
        "{l}"
    );
    assert_eq!(reqwest::get(&l).await.unwrap().status(), 200);
    let r = app
        .post_json("/api/confirm", json!({"token": token(&l)}))
        .await;
    assert_eq!(r.status(), 200);
    assert_eq!(app.customer_of(&neu).await, verein);
}

/// Swarm wie Todolino: Host, Port, Name und Benutzer als Variablen, nur das Passwort aus einer Datei (Secret).
/// Das alte URL-Secret (samt `ssl-mode=required`) darf nach der Umstellung noch eingebunden sein und stört nicht.
#[tokio::test]
async fn x_datenbank_aus_einzelnen_variablen() {
    let db = testdb::fresh_url().await;
    let url = reqwest::Url::parse(&db).unwrap();
    let name = url.path().trim_start_matches('/').to_string();
    let benutzer = format!("e2e_{}", free_port());
    let passwort = "p@ss wort/1%?#:\\x";
    let pool = sqlx::mysql::MySqlPool::connect(&db).await.unwrap();
    for sql in [
        format!(
            "CREATE USER '{benutzer}'@'%' IDENTIFIED BY '{}'",
            passwort.replace('\\', "\\\\")
        ),
        format!("GRANT ALL PRIVILEGES ON `{name}`.* TO '{benutzer}'@'%'"),
    ] {
        sqlx::raw_sql(sqlx::AssertSqlSafe(sql))
            .execute(&pool)
            .await
            .unwrap();
    }
    let dir = testdb::temp_dir().join(format!("nl-e2e-db-{}", free_port()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("db_password"), format!("{passwort}\n")).unwrap();
    std::fs::write(
        dir.join("database_url"),
        "mysql://alt:alt@127.0.0.1:1/alt?ssl-mode=required\n",
    )
    .unwrap();
    let out = program_command()
        .env("DB_HOST", url.host_str().unwrap())
        .env("DB_PORT", url.port().unwrap_or(3306).to_string())
        .env("DB_NAME", &name)
        .env("DB_USER", &benutzer)
        .env("DB_PASSWORD_FILE", dir.join("db_password"))
        .env("DATABASE_URL_FILE", dir.join("database_url"))
        .arg("migrate")
        .output()
        .expect("migrate starten");
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(out.status.success(), "{text}");
    assert!(!text.contains(passwort), "Passwort in der Ausgabe");
    std::fs::remove_dir_all(&dir).unwrap();
}

// ---------------------------------------------------------------------------------------------
// Texts and colour live in the database: a change in the administration applies without a restart
// ---------------------------------------------------------------------------------------------

async fn einstellungen_seite(app: &App) -> Value {
    app.get("/api/settings").await.json().await.unwrap()
}

#[tokio::test]
async fn n_text_changes_in_the_administration_apply_without_restart() {
    // A fresh installation shows the default texts.
    let fresh = start().await;
    let s = einstellungen_seite(&fresh).await;
    assert_eq!(s["signup"]["title"], "Newsletter", "{s}");
    assert_eq!(s["signup"]["button"], "Anmelden");
    assert_eq!(s["akzentfarbe"], "#0054a3");
    drop(fresh);

    // Texts set up in the database before the start (the harness does it through the same functions as the pages).
    let seeded = [
        ("NEWSLETTER_SIGNUP_HEADING", "Neues aus der Beispielpraxis"),
        ("NEWSLETTER_SIGNUP_BUTTON", "Dabei sein"),
        ("NEWSLETTER_ACCENT_COLOR", "#aa2200"),
    ];
    let app = start_with(None, None, &seeded).await;
    let s = einstellungen_seite(&app).await;
    assert_eq!(s["signup"]["title"], "Neues aus der Beispielpraxis", "{s}");
    assert_eq!(s["signup"]["button"], "Dabei sein");
    assert_eq!(s["akzentfarbe"], "#aa2200");
    // The rest stays at the default text of the program.
    assert!(
        s["signup"]["above"]
            .as_str()
            .unwrap()
            .contains("Neuigkeiten"),
        "{s}"
    );

    // A change in the administration (same saving as the page) applies on the next request, without a restart.
    newsletter::customer::save_settings(
        &app.store,
        &newsletter::customer::CustomerSettings {
            thema: Some("Aus der Verwaltung".into()),
            ..Default::default()
        },
        &newsletter::encryption::EncryptionKey::from_text(SCHLUESSEL).unwrap(),
        None,
        chrono::Utc::now(),
    )
    .await
    .unwrap();
    let s = einstellungen_seite(&app).await;
    assert_eq!(s["thema"], "Aus der Verwaltung", "{s}");
    assert_eq!(s["signup"]["button"], "Dabei sein");
}

/// Zwei Repliken an einer Datenbank: Was der Superadmin unter „Server“ in der einen ändert, gilt kurz danach auch
/// in der anderen, ohne Neustart (Karte 11D4B3AD).
#[tokio::test]
async fn server_aenderung_gilt_in_der_zweiten_replik() {
    let a = start().await;
    let b = start_with(Some(a.db.clone()), None, &[]).await;
    let w = a.verwalter(&["Verwaltung"]).await;
    sqlx::query("UPDATE users SET superadmin = 1 WHERE email = ?")
        .bind(&w.email)
        .execute(a.store.pool())
        .await
        .unwrap();
    const ZUGANG: &str = "/.well-known/oauth-authorization-server";
    assert_eq!(b.get(ZUGANG).await.status(), 404, "vorher aus");

    for (an, status) in [(true, 200), (false, 404)] {
        let (s, r) = a
            .v_post(
                &w,
                "installation",
                json!({"assistent_http": an, "foto_quellen": "https://dateien.example.test"}),
            )
            .await;
        assert_eq!(s, 200, "{r}");
        assert_eq!(
            a.get(ZUGANG).await.status(),
            status,
            "in der ändernden Replik sofort"
        );
        let mut ist = 0;
        for _ in 0..100 {
            ist = b.get(ZUGANG).await.status().as_u16();
            if ist == status {
                break;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        assert_eq!(ist, status, "zweite Replik, Assistenten-Zugang an={an}");
        let (s, r) = b.v_get(&w, "installation").await;
        assert_eq!(s, 200, "{r}");
        assert_eq!(r["foto_quellen"], "https://dateien.example.test", "{r}");
    }
}

/// Installation switches, customers and a role's rights need the same fresh confirmation as
/// every sensitive change; an unknown right saves nothing (card 043A3814).
#[tokio::test]
async fn sensitive_server_customer_and_role_changes_need_fresh_confirmation() {
    let app = start().await;
    let w = app.verwalter(&["Verwaltung"]).await;
    let pool = app.store.pool();
    sqlx::query("UPDATE users SET superadmin = 1 WHERE email = ?")
        .bind(&w.email)
        .execute(pool)
        .await
        .unwrap();
    let (s, r) = app
        .v_post(&w, "roles", json!({"name": "Redaktion", "rights": []}))
        .await;
    assert_eq!(s, 200, "{r}");
    let role = r["id"].as_u64().unwrap();
    let rights_path = format!("roles/{role}/rights");
    let choice = json!({"rights": ["kontakte.lesen"]});
    let changes = [
        (
            "installation",
            json!({"foto_quellen": "https://dateien.example.test"}),
        ),
        ("customers", json!({"name": "Beispielverein"})),
        ("customers/1", json!({"name": "Beispielpraxis"})),
        (rights_path.as_str(), choice.clone()),
    ];
    let state = || async {
        let (_, installation) = app.v_get(&w, "installation").await;
        let (_, customers) = app.v_get(&w, "customers").await;
        let (_, roles) = app.v_get(&w, "roles").await;
        json!([
            installation["foto_quellen"],
            customers["mandanten"],
            roles["roles"]
        ])
    };
    let confirmed = |minutes: i64| {
        sqlx::query("UPDATE sessions SET confirmed_at = UTC_TIMESTAMP() - INTERVAL ? MINUTE")
            .bind(minutes)
            .execute(pool)
    };
    let before = state().await;
    confirmed(10).await.unwrap();
    for (path, body) in &changes {
        let (s, r) = app.v_post(&w, path, body.clone()).await;
        assert_eq!(s, 403, "{path}: {r}");
        assert_eq!(r["fehler"], "bestaetigung", "{path}: {r}");
    }
    assert_eq!(state().await, before, "nothing saved without confirmation");

    confirmed(0).await.unwrap();
    // A rejected right leaves the role untouched.
    let (s, r) = app
        .v_post(
            &w,
            &rights_path,
            json!({"rights": ["kontakte.lesen", "no.such.right"]}),
        )
        .await;
    assert_eq!(s, 422, "{r}");
    assert_eq!(state().await, before, "all rights or none");
    for (path, body) in &changes {
        let (s, r) = app.v_post(&w, path, body.clone()).await;
        assert_eq!(s, 200, "{path}: {r}");
    }
    let (_, roles) = app.v_get(&w, "roles").await;
    let saved = roles["roles"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["id"] == role)
        .unwrap();
    assert_eq!(saved["rights"], json!(["kontakte.lesen"]), "{saved}");
}

/// Mailserver-Ziele: Ohne ausdrücklichen Testschalter lehnt die Verwaltung Adressen im eigenen Rechner und
/// in privaten Netzen ab (Anlegen, Ändern und Test-Mail); öffentliche Adressen gehen. Mit Schalter gehen alle.
#[tokio::test]
async fn ms_interne_ziele_nur_mit_testschalter() {
    let app = start_with(None, None, &[("NEWSLETTER_MAILSERVER_INTERN", "aus")]).await;
    let w = app.verwalter(&["Verwaltung"]).await;
    let (_, l) = app.v_get(&w, "mail-servers").await;
    let uebernommen = l["mailserver"][0]["id"].as_u64().unwrap();
    for host in [
        "127.0.0.1",
        "localhost",
        "10.1.2.3",
        "172.16.0.9",
        "192.168.1.1",
        "169.254.169.254",
        "0.0.0.0",
        "[::1]",
        "[fd00::1]",
        "[fe80::1]",
        "100.64.0.1",
    ] {
        let mut e = app.ms_eingabe("Intern", "intern@example.test", false);
        e["host"] = json!(host);
        e["port"] = json!(587);
        e["tls"] = json!("required");
        let (s, a) = app.v_post(&w, "mail-servers", e.clone()).await;
        assert_eq!(s, 422, "anlegen {host}: {a}");
        assert!(
            a["fehler"].as_str().unwrap().contains("Mailserver"),
            "{host}: {a}"
        );
        let (s, a) = app
            .v_post(&w, &format!("mail-servers/{uebernommen}"), e)
            .await;
        assert_eq!(s, 422, "ändern {host}: {a}");
    }
    let (_, l) = app.v_get(&w, "mail-servers").await;
    assert_eq!(l["mailserver"].as_array().unwrap().len(), 1, "{l}");
    assert_eq!(
        l["mailserver"][0]["host"],
        app.smtp.rsplit_once(':').unwrap().0
    );

    // Eine öffentliche Adresse (Zielnetz aus der Dokumentation) wird angenommen.
    let mut e = app.ms_eingabe("Extern", "extern@example.test", false);
    e["host"] = json!("192.0.2.25");
    e["tls"] = json!("required");
    let (s, a) = app.v_post(&w, "mail-servers", e).await;
    assert_eq!(s, 200, "{a}");

    // Test-Mail: Steht ein internes Ziel schon in der Datenbank (älterer Stand), geht keine Mail hinaus.
    let mail_vorher = app.mail_anzahl(&w.email).await;
    let (s, t) = app
        .v_post(&w, &format!("mail-servers/{uebernommen}/test"), json!({}))
        .await;
    assert_eq!(s, 422, "{t}");
    assert_eq!(app.mail_anzahl(&w.email).await, mail_vorher);

    // Mit Testschalter geht dasselbe Ziel.
    let app = start().await;
    let w = app.verwalter(&["Verwaltung"]).await;
    let (_, l) = app.v_get(&w, "mail-servers").await;
    let id = l["mailserver"][0]["id"].as_u64().unwrap();
    let (s, t) = app
        .v_post(&w, &format!("mail-servers/{id}/test"), json!({}))
        .await;
    assert_eq!(s, 200, "{t}");
}

/// Das gespeicherte Passwort folgt weder einem neuen Server noch Port noch Benutzer (HTTP, mit Datenbank).
#[tokio::test]
async fn ms_gespeichertes_passwort_bleibt_nur_beim_gleichen_ziel() {
    let app = start().await;
    let w = app.verwalter(&["Verwaltung"]).await;
    let mut basis = app.ms_eingabe("Mit Konto", "konto@example.test", false);
    basis["host"] = json!("127.0.0.1");
    basis["port"] = json!(free_port());
    basis["tls"] = json!("required");
    basis["benutzer"] = json!("nutzer");
    basis["passwort"] = json!("geheim-nur-fuer-dieses-ziel");
    let (s, a) = app.v_post(&w, "mail-servers", basis.clone()).await;
    assert_eq!(s, 200, "{a}");
    let id = a["id"].as_u64().unwrap();
    let pw = |id: u64| {
        let store = app.store.clone();
        async move {
            sqlx::query_scalar::<_, Option<String>>("SELECT passwort FROM mailserver WHERE id = ?")
                .bind(id)
                .fetch_one(store.pool())
                .await
                .unwrap()
        }
    };
    let urspruenglich = pw(id).await.expect("gespeichert");

    // Gleiches Ziel, leeres Passwortfeld: bleibt.
    let mut e = basis.clone();
    e["passwort"] = json!("");
    e["bezeichnung"] = json!("Umbenannt");
    let (s, a) = app.v_post(&w, &format!("mail-servers/{id}"), e).await;
    assert_eq!(s, 200, "{a}");
    assert_eq!(pw(id).await.as_deref(), Some(urspruenglich.as_str()));
    let (_, l) = app.v_get(&w, "mail-servers").await;
    let m = l["mailserver"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["id"] == id)
        .unwrap();
    assert_eq!(m["passwort_status"], "gespeichert", "{m}");

    // Anderes Ziel oder anderer Benutzer ohne neues Passwort: entfällt, Oberfläche verlangt es neu.
    for (was, feld, wert) in [
        ("Server", "host", json!("localhost")),
        ("Port", "port", json!(free_port())),
        ("Benutzer", "benutzer", json!("anderer")),
    ] {
        let (_, a) = app.v_post(&w, "mail-servers", basis.clone()).await;
        let id2 = a["id"].as_u64().unwrap();
        let mut e = basis.clone();
        e["passwort"] = json!("");
        e[feld] = wert;
        let (s, a) = app.v_post(&w, &format!("mail-servers/{id2}"), e).await;
        assert_eq!(s, 200, "{was}: {a}");
        assert_eq!(pw(id2).await, None, "{was}: Passwort blieb stehen");
        let (_, l) = app.v_get(&w, "mail-servers").await;
        let m = l["mailserver"]
            .as_array()
            .unwrap()
            .iter()
            .find(|m| m["id"] == id2)
            .unwrap();
        assert_eq!(m["passwort_status"], "fehlt", "{was}: {m}");
    }

    // Benutzer entfernen löscht es ebenfalls; ein neues Passwort mit neuem Ziel gilt.
    let mut e = app.ms_eingabe("Mit Konto", "konto@example.test", false);
    e["bezeichnung"] = json!("Umbenannt");
    let (s, a) = app.v_post(&w, &format!("mail-servers/{id}"), e).await;
    assert_eq!(s, 200, "{a}");
    assert_eq!(pw(id).await, None);
    let mut e = basis.clone();
    e["host"] = json!("localhost");
    e["passwort"] = json!("neues-passwort");
    let (s, a) = app.v_post(&w, &format!("mail-servers/{id}"), e).await;
    assert_eq!(s, 200, "{a}");
    let neu = pw(id).await.expect("neues Passwort gespeichert");
    let schluessel = newsletter::encryption::EncryptionKey::from_text(SCHLUESSEL).unwrap();
    assert_eq!(schluessel.decrypt(&neu).unwrap(), "neues-passwort");
}

/// Die Test-Mail des Mailservers (nicht der Kampagnenversand; der ist in
/// `ms_betreiber_gibt_interne_ziele_frei_und_der_versand_prueft_das_ziel` und `tests/ziel_bindung.rs`
/// abgedeckt) meldet sich mit dem gespeicherten Passwort am Mailserver an; ohne gespeichertes Passwort
/// (nach Zielwechsel) meldet sie sich gar nicht erst an.
#[tokio::test]
async fn ms_gespeichertes_passwort_wird_von_der_test_mail_benutzt() {
    use base64::Engine;
    let (addr, log) = smtp_ohne_starttls().await;
    let (host, port) = addr.rsplit_once(':').unwrap();
    let app = start().await;
    let w = app.verwalter(&["Verwaltung"]).await;
    let mut e = app.ms_eingabe("Mit Konto", "konto@example.test", false);
    e["host"] = json!(host);
    e["port"] = json!(port.parse::<u16>().unwrap());
    e["tls"] = json!("required");
    e["benutzer"] = json!("nutzer");
    e["passwort"] = json!("kennwort-aus-der-datenbank");
    let (s, a) = app.v_post(&w, "mail-servers", e.clone()).await;
    assert_eq!(s, 200, "{a}");
    let id = a["id"].as_u64().unwrap();
    // Die Attrappe kann kein STARTTLS; nur für diesen Test die Verschlüsselung in der Datenbank abschalten.
    sqlx::query("UPDATE mailserver SET tls = 'none' WHERE id = ?")
        .bind(id)
        .execute(app.store.pool())
        .await
        .unwrap();
    let (s, t) = app
        .v_post(&w, &format!("mail-servers/{id}/test"), json!({}))
        .await;
    assert_eq!(s, 200, "{t}");
    let zeilen = log.lock().unwrap().clone();
    let auth = zeilen
        .iter()
        .find(|z| z.to_ascii_uppercase().starts_with("AUTH PLAIN "))
        .unwrap_or_else(|| panic!("keine Anmeldung: {zeilen:?}"));
    let roh = base64::engine::general_purpose::STANDARD
        .decode(auth.rsplit(' ').next().unwrap())
        .unwrap();
    assert_eq!(roh, b"\0nutzer\0kennwort-aus-der-datenbank");

    // Anderes Ziel ohne neues Passwort: kein Passwort mehr, also keine Anmeldung und keine Mail.
    log.lock().unwrap().clear();
    e["passwort"] = json!("");
    e["port"] = json!(port.parse::<u16>().unwrap());
    e["bezeichnung"] = json!("Anderes Ziel");
    e["host"] = json!("localhost");
    let (s, a) = app.v_post(&w, &format!("mail-servers/{id}"), e).await;
    assert_eq!(s, 200, "{a}");
    sqlx::query("UPDATE mailserver SET tls = 'none' WHERE id = ?")
        .bind(id)
        .execute(app.store.pool())
        .await
        .unwrap();
    let (s, t) = app
        .v_post(&w, &format!("mail-servers/{id}/test"), json!({}))
        .await;
    assert_eq!(s, 502, "{t}");
    assert!(t["fehler"].as_str().unwrap().contains("Passwort"), "{t}");
    assert!(
        !log.lock()
            .unwrap()
            .iter()
            .any(|z| z.to_ascii_uppercase().starts_with("AUTH")),
        "Anmeldung ohne Passwort"
    );
}

/// Ein schon gespeicherter interner Mailserver (etwa aus der Übernahme der Umgebung) bleibt bearbeitbar, solange
/// Server und Port bleiben; ein anderes internes Ziel lehnt die Verwaltung weiter ab.
#[tokio::test]
async fn ms_gespeicherter_interner_mailserver_bleibt_bearbeitbar() {
    let app = start_with(None, None, &[("NEWSLETTER_MAILSERVER_INTERN", "aus")]).await;
    let w = app.verwalter(&["Verwaltung"]).await;
    let (_, l) = app.v_get(&w, "mail-servers").await;
    let m = l["mailserver"][0].clone();
    let id = m["id"].as_u64().unwrap();
    let mut e = json!({
        "bezeichnung": "Umbenannt", "host": m["host"], "port": m["port"], "tls": m["tls"],
        "benutzer": "", "passwort": null, "absender_name": m["absender_name"],
        "absender_adresse": m["absender_adresse"], "antwort_an": "",
        "pro_minute": 7, "pro_stunde": 70, "pro_tag": 700, "standard": true,
    });
    let (s, a) = app
        .v_post(&w, &format!("mail-servers/{id}"), e.clone())
        .await;
    assert_eq!(
        s, 200,
        "gleiches internes Ziel, nur Bezeichnung und Grenzen: {a}"
    );
    let (_, l) = app.v_get(&w, "mail-servers").await;
    assert_eq!(l["mailserver"][0]["bezeichnung"], "Umbenannt", "{l}");
    assert_eq!(l["mailserver"][0]["pro_minute"], 7, "{l}");
    // Anderer Server oder anderer Port: wieder geprüft.
    e["host"] = json!("10.1.2.3");
    let (s, a) = app
        .v_post(&w, &format!("mail-servers/{id}"), e.clone())
        .await;
    assert_eq!(s, 422, "{a}");
    e["host"] = m["host"].clone();
    e["port"] = json!(2525);
    let (s, a) = app.v_post(&w, &format!("mail-servers/{id}"), e).await;
    assert_eq!(s, 422, "{a}");
}

/// Der Betreiber gibt interne Ziele unter „Server“ frei (nur Superadmin, gilt sofort, ohne Neustart). Solange das
/// nicht geschehen ist, geht auch über einen schon gespeicherten internen Mailserver nichts hinaus: weder die
/// Test-Mail eines Newsletters noch die des Mailservers.
#[tokio::test]
async fn ms_betreiber_gibt_interne_ziele_frei_und_der_versand_prueft_das_ziel() {
    let app = start_with(None, None, &[("NEWSLETTER_MAILSERVER_INTERN", "aus")]).await;
    let w = app.verwalter(&["Verwaltung"]).await;
    let (_, l) = app.v_get(&w, "mail-servers").await;
    let ms = l["mailserver"][0]["id"].as_u64().unwrap();
    let id = app.newsletter(&format!("Sperre {}", unique("n")));

    // Gesperrt: keine Mail, auch nicht über das schon gespeicherte Ziel.
    let vorher = app.mail_anzahl(&w.email).await;
    let (s, t) = app
        .v_post(&w, &format!("campaigns/{id}/test"), json!({}))
        .await;
    assert_eq!(s, 409, "{t}");
    assert!(
        t["fehler"].as_str().unwrap().contains("privaten Netz"),
        "{t}"
    );
    // Eine Test-Mail wartet auf nichts: kein Versprechen, dass der Versand „von selbst weiterläuft“.
    let text = t["fehler"].as_str().unwrap();
    assert!(
        text.contains("„Server“") && text.contains("Test-Mail erneut senden"),
        "{t}"
    );
    for nicht in ["Versand wartet", "von selbst"] {
        assert!(!text.contains(nicht), "{nicht}: {t}");
    }
    let (s, t) = app
        .v_post(&w, &format!("mail-servers/{ms}/test"), json!({}))
        .await;
    assert_eq!(s, 422, "{t}");
    assert_eq!(app.mail_anzahl(&w.email).await, vorher);

    // Ohne Recht „Server“ (kein Superadmin) lässt sich der Schalter nicht umlegen. (Der erste Benutzer
    // einer leeren Installation wird Superadmin; hier ausdrücklich zurückgenommen.)
    sqlx::query("UPDATE users SET superadmin = 0 WHERE email = ?")
        .bind(&w.email)
        .execute(app.store.pool())
        .await
        .unwrap();
    let (s, r) = app
        .v_post(&w, "installation", json!({"interne_mailserver": true}))
        .await;
    assert_eq!(s, 403, "{r}");

    sqlx::query("UPDATE users SET superadmin = 1 WHERE email = ?")
        .bind(&w.email)
        .execute(app.store.pool())
        .await
        .unwrap();
    let (s, r) = app.v_get(&w, "installation").await;
    assert_eq!(s, 200, "{r}");
    assert_eq!(r["interne_mailserver"], false, "{r}");
    let (s, r) = app
        .v_post(&w, "installation", json!({"interne_mailserver": true}))
        .await;
    assert_eq!(s, 200, "{r}");
    assert_eq!(r["interne_mailserver"], true, "{r}");

    // Freigegeben: Anlegen, Test-Mail des Mailservers und Test-Mail des Newsletters gehen.
    let (s, a) = app
        .v_post(
            &w,
            "mail-servers",
            app.ms_eingabe("Relay", "relay@example.test", false),
        )
        .await;
    assert_eq!(s, 200, "{a}");
    let (s, t) = app
        .v_post(&w, &format!("mail-servers/{ms}/test"), json!({}))
        .await;
    assert_eq!(s, 200, "{t}");
    let (s, t) = app
        .v_post(&w, &format!("campaigns/{id}/test"), json!({}))
        .await;
    assert_eq!(s, 200, "{t}");

    // Wieder aus: gilt sofort auch für den Versand.
    let (s, r) = app
        .v_post(&w, "installation", json!({"interne_mailserver": false}))
        .await;
    assert_eq!(s, 200, "{r}");
    // Within the double-click window the last test mail still counts as the same action: ask until it is over.
    let path = format!("campaigns/{id}/test");
    let (mut s, mut t) = app.v_post(&w, &path, json!({})).await;
    for _ in 0..100 {
        if t["ergebnis"] != "schon_gesendet" {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
        (s, t) = app.v_post(&w, &path, json!({})).await;
    }
    assert_eq!(s, 409, "{t}");
}

/// Ein Newsletter über einen Mailserver im eigenen Netz, den der Betreiber noch nicht freigegeben hat, bleibt
/// stehen (mit Grund in Übersicht und Versandseite), verbraucht keine Versuche und läuft nach der Freigabe von
/// selbst zu Ende. Mit nur einem erlaubten Versuch würde ein Fehlversuch sofort endgültig scheitern.
#[tokio::test]
async fn ms_gesperrtes_ziel_laesst_den_newsletter_warten_bis_zur_freigabe() {
    let app = start_with(
        None,
        None,
        &[
            ("NEWSLETTER_MAILSERVER_INTERN", "aus"),
            ("NEWSLETTER_SEND_MAX_ATTEMPTS", "1"),
        ],
    )
    .await;
    let w = app.verwalter(&["Verwaltung"]).await;
    let leser = unique("wartet");
    let leser2 = unique("wartet");
    app.kontakt(&leser, "subscribed").await;
    app.kontakt(&leser2, "subscribed").await;
    let betreff = format!("Warten {}", unique("n"));
    let id = app.newsletter(&betreff);
    // Freigabe über die Befehlszeile (dort gilt der Testhaken): der laufende Dienst bleibt gesperrt.
    assert_eq!(app.freigeben(&id).await, "2");

    // Der Dienst versucht es und wartet: nichts gesendet, nichts gescheitert, kein Versuch verbraucht.
    for _ in 0..50 {
        let (_, v) = app.v_get(&w, &format!("campaigns/{id}")).await;
        if v["bericht"]["wartet"].is_string() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    let (s, v) = app.v_get(&w, &format!("campaigns/{id}")).await;
    assert_eq!(s, 200, "{v}");
    let grund = v["bericht"]["wartet"].as_str().expect("Grund fehlt");
    assert!(
        grund.contains("privaten Netz") && grund.contains("„Server“"),
        "{grund}"
    );
    assert!(
        !grund.contains("von selbst") && !grund.contains("Der Versand wartet"),
        "Der Grund nennt nur Grund und Weg: {grund}"
    );
    assert_eq!(v["bericht"]["pending"], 2, "{v}");
    assert_eq!(v["bericht"]["failed"], json!([]), "{v}");
    // Alle offenen Sendungen tragen den Grund, nicht nur die, die an die Sperre gelaufen ist.
    let ohne_grund: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM deliveries WHERE campaign_id = ? AND (last_error IS NULL OR last_error NOT LIKE 'Wartet: %')",
    )
    .bind(id.parse::<u64>().unwrap())
    .fetch_one(app.store.pool())
    .await
    .unwrap();
    assert_eq!(ohne_grund, 0);
    let (_, u) = app.v_get(&w, "overview").await;
    let warnung = u["warnungen"]
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["art"] == "wartet")
        .unwrap_or_else(|| panic!("keine Warnung „wartet“: {u}"));
    let wtext = warnung["text"].as_str().unwrap();
    assert!(
        wtext.contains("„Server“")
            && wtext.contains("Der Versand „")
            && wtext.contains("von selbst weiter"),
        "{warnung}"
    );
    app.wait_for_delivery_pass().await;
    let versuche: i64 = sqlx::query_scalar(
        "SELECT CAST(COALESCE(SUM(attempts), 0) AS SIGNED) FROM deliveries WHERE campaign_id = ?",
    )
    .bind(id.parse::<u64>().unwrap())
    .fetch_one(app.store.pool())
    .await
    .unwrap();
    assert_eq!(versuche, 0);
    assert!(app.mails_an(&leser).await.is_empty());
    assert!(app.mails_an(&leser2).await.is_empty());

    // Freigabe durch den Betreiber: der Versand läuft sofort weiter, ohne neue Freigabe des Newsletters.
    let (s, r) = app
        .v_post(&w, "installation", json!({"interne_mailserver": true}))
        .await;
    assert_eq!(s, 200, "{r}");
    // Sofort nach der Freigabe sind noch Sendungen offen (sie gehen erst nach der kurzen Weckfrist hinaus), aber
    // Versandseite und Übersicht melden kein Warten mehr.
    let (_, v) = app.v_get(&w, &format!("campaigns/{id}")).await;
    assert!(
        v["bericht"]["pending"].as_u64().unwrap() > 0,
        "es sollten noch Sendungen offen sein: {v}"
    );
    assert!(
        v["bericht"]["wartet"].is_null(),
        "Vermerk „Wartet“ bleibt nach der Freigabe stehen: {v}"
    );
    let (_, u) = app.v_get(&w, "overview").await;
    assert!(
        u["warnungen"]
            .as_array()
            .unwrap()
            .iter()
            .all(|x| x["art"] != "wartet"),
        "Übersicht warnt nach der Freigabe noch: {u}"
    );
    let b = app.warte_auf_bericht(&id, |b| b["status"] == "done").await;
    assert_eq!(
        (b["sent"].as_u64(), b["pending"].as_u64()),
        (Some(2), Some(0)),
        "{b}"
    );
    assert_eq!(b["failed"], json!([]));
    assert_eq!(app.mails_an(&leser).await.len(), 1);
    assert_eq!(app.mails_an(&leser2).await.len(), 1);
    let (_, u) = app.v_get(&w, "overview").await;
    assert!(
        u["warnungen"]
            .as_array()
            .unwrap()
            .iter()
            .all(|x| x["art"] != "wartet"),
        "{u}"
    );
}

/// Rückfrage vor jeder Mail aus der Verwaltung (Karte C7D02F07), mit echtem Postausgang und Mailpit: Der erste
/// Klick liefert die Angaben zur Mail (428) und schickt nichts; nach „Ja“ kommt genau eine Mail an, auch wenn
/// der Klick doppelt ankommt.
async fn rueckfrage_dann_ja(app: &App, w: &Verwalter, pfad: &str, body: Value, an: &str) -> Value {
    let vorher = app.mail_anzahl(an).await;
    let (s, j) = app.v_post_roh(w, pfad, body.clone()).await;
    assert_eq!(s, 428, "{pfad}: {j}");
    assert_eq!(j["fehler"], "mail_bestaetigung", "{pfad}: {j}");
    assert_eq!(j["mail"]["an"], an, "{pfad}: {j}");
    assert!(!j["mail"]["betreff"].as_str().unwrap().is_empty(), "{j}");
    assert!(!j["mail"]["absender"].as_str().unwrap().is_empty(), "{j}");
    app.wait_for_outbox().await;
    assert_eq!(
        app.mail_anzahl(an).await,
        vorher,
        "{pfad}: Mail vor der Bestätigung"
    );
    let ((s1, a), (s2, b)) = tokio::join!(
        app.v_post(w, pfad, body.clone()),
        app.v_post(w, pfad, body.clone())
    );
    assert_eq!((s1, s2), (200, 200), "{pfad}: {a} {b}");
    // Der zweite Klick kann auch erst gelesen werden, wenn der erste schon fertig ist: ebenfalls kein Fehler.
    let (s3, c) = app.v_post(w, pfad, body).await;
    assert_eq!(s3, 200, "{pfad} nachträglich: {c}");
    for _ in 0..60 {
        if app.mail_anzahl(an).await > vorher {
            break;
        }
        tokio::time::sleep(Duration::from_millis(250)).await;
    }
    app.wait_for_outbox().await;
    assert_eq!(
        app.mail_anzahl(an).await,
        vorher + 1,
        "{pfad}: genau eine Mail"
    );
    j["mail"].clone()
}

#[tokio::test]
async fn invitation_mail_is_designed_and_keeps_the_same_link_as_text() {
    let app = start().await;
    let w = app.verwalter(&["Verwaltung"]).await;
    let to = unique("designed");
    rueckfrage_dann_ja(
        &app,
        &w,
        "users",
        json!({"email": to, "name": "Neue Person", "roles": ["Adresspflege"]}),
        &to,
    )
    .await;
    let id = app.mail_id(&to, "Ihr Zugang").await;
    let text = app.mail_text(&id).await;
    let html = app.mail_html(&id).await;
    let link = text
        .lines()
        .find(|l| l.contains("token="))
        .expect("link in text")
        .trim();
    // Button and the address to copy.
    assert_eq!(
        html.matches(&format!("href=\"{link}\"")).count(),
        2,
        "{html}"
    );
    assert!(
        html.contains("bgcolor=") && html.contains("48 Stunden"),
        "{html}"
    );
    assert!(!html.contains("<img") && !html.contains("url("), "{html}");
    // Nobody asks for their own invitation.
    for part in [&text, &html] {
        assert!(!part.contains("nichts angefordert"), "{part}");
        assert!(
            part.contains("nicht mit dieser Einladung gerechnet"),
            "{part}"
        );
    }
}

#[tokio::test]
async fn mail_rueckfrage_vor_jeder_aktion_mit_echtem_postausgang() {
    let app = start().await;
    let w = app.verwalter(&["Verwaltung"]).await;

    // 1. Einladen: danach gibt es die Person genau einmal.
    let neu = unique("einladung");
    let m = rueckfrage_dann_ja(
        &app,
        &w,
        "users",
        json!({"email": neu, "name": "Neue Person", "roles": ["Adresspflege"]}),
        &neu,
    )
    .await;
    assert_eq!(m["gueltig"], "48 Stunden", "{m}");
    let (_, l) = app.v_get(&w, "users").await;
    let n = l["benutzer"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|b| b["email"] == json!(neu))
        .count();
    assert_eq!(n, 1, "{l}");
    let id = l["benutzer"]
        .as_array()
        .unwrap()
        .iter()
        .find(|b| b["email"] == json!(neu))
        .unwrap()["id"]
        .as_u64()
        .unwrap();

    // 2. Neuen Einrichtungslink schicken.
    rueckfrage_dann_ja(&app, &w, &format!("users/{id}/link"), json!({}), &neu).await;

    // 3. Eigene Anmelde-Adresse ändern: Mail an die neue Adresse.
    let neue_adresse = unique("anmeldung");
    let m = rueckfrage_dann_ja(
        &app,
        &w,
        "account/address",
        json!({"email": neue_adresse}),
        &neue_adresse,
    )
    .await;
    assert!(m["hinweis"].as_str().unwrap().contains(&w.email), "{m}");

    // 4. Empfänger hinzufügen und 5. seine Adresse ändern.
    let leser = unique("leser");
    rueckfrage_dann_ja(&app, &w, "recipients", json!({"email": leser}), &leser).await;
    let kid = app.store.contact_by_email(&leser).await.unwrap().id;
    let leser2 = unique("leser2");
    rueckfrage_dann_ja(
        &app,
        &w,
        &format!("recipients/{kid}/address"),
        json!({"email": leser2}),
        &leser2,
    )
    .await;

    // 6. Test-Mail eines Newsletters und 7. Test-Mail eines Mailservers: beide an die eigene Adresse.
    let nl = app.newsletter(&format!("Rückfrage {}", unique("n")));
    let m = rueckfrage_dann_ja(
        &app,
        &w,
        &format!("campaigns/{nl}/test"),
        json!({}),
        &w.email,
    )
    .await;
    assert!(m["betreff"].as_str().unwrap().starts_with("[Test] "), "{m}");
    let (_, l) = app.v_get(&w, "mail-servers").await;
    let ms = l["mailserver"][0]["id"].as_u64().unwrap();
    rueckfrage_dann_ja(
        &app,
        &w,
        &format!("mail-servers/{ms}/test"),
        json!({}),
        &w.email,
    )
    .await;

    // 8. Wer schon zu diesem Kunden gehört, bekommt keine Mail: keine Rückfrage, gleich die Meldung des Servers.
    let vorher = app.mail_anzahl(&neu).await;
    let (s, j) = app
        .v_post_roh(
            &w,
            "users",
            json!({"email": neu, "name": "Neue Person", "roles": ["Adresspflege"]}),
        )
        .await;
    assert_eq!(s, 409, "{j}");
    assert!(
        j["fehler"].as_str().unwrap().contains("schon einen Zugang"),
        "{j}"
    );
    app.wait_for_outbox().await;
    assert_eq!(app.mail_anzahl(&neu).await, vorher, "keine Mail");

    // 9. Empfänger, der eben erst eine Bestätigungs-Mail bekam: erneut hinzufügen schickt (Grenze je Empfänger)
    // nichts, also keine Rückfrage, und die Antwort nennt den Grund.
    let eben = unique("eben");
    rueckfrage_dann_ja(&app, &w, "recipients", json!({"email": eben}), &eben).await;
    let (s, j) = app
        .v_post_roh(&w, "recipients", json!({"email": eben}))
        .await;
    assert_eq!(s, 200, "{j}");
    assert_eq!(j["bestaetigung_gesendet"], false, "{j}");
    assert_eq!(j["grund"], "sperrfrist", "{j}");
    app.wait_for_outbox().await;
    assert_eq!(app.mail_anzahl(&eben).await, 1, "keine zweite Mail");

    // 10. Abgemeldet und dauerhaft ausgeschlossen (noch nie angeschrieben): die Rückfrage nennt den wahren Status.
    for (status, wort) in [
        ("unsubscribed", "abgemeldet"),
        ("cleaned", "dauerhaft ausgeschlossen"),
    ] {
        let adr = unique(status);
        sqlx::query(
            "INSERT INTO contacts (email, status, source, unsubscribe_token) VALUES (?, ?, 'test', ?)",
        )
        .bind(&adr)
        .bind(status)
        .bind(newsletter::links::new_token())
        .execute(app.store.pool())
        .await
        .unwrap();
        let m = rueckfrage_dann_ja(&app, &w, "recipients", json!({"email": adr}), &adr).await;
        let h = m["hinweis"].as_str().unwrap();
        assert!(h.contains(wort), "{status}: {m}");
        assert!(!h.contains("noch nicht bestätigt"), "{status}: {m}");
    }
}

/// Mehrere Repliken (Karte 538EB068): Das Routing Mesh verteilt Anfragen auf alle, die Vorschau der Mail muss
/// darum auf jeder Replik abrufbar sein, nicht nur auf der, die sie gebaut hat.
#[tokio::test]
async fn zweite_replik_liefert_die_vorschau_der_ersten() {
    let a = start().await;
    let b = start_with(Some(a.db.clone()), None, &[]).await;
    let w = a.verwalter(&["Verwaltung"]).await;
    let (s, v) = a
        .v_post(
            &w,
            "campaigns/preview",
            json!({"betreff": "Sommerfest", "text": "Hallo", "html": "<p>Aus Replik eins</p>"}),
        )
        .await;
    assert_eq!(s, 200, "{v}");
    let r = b
        .http
        .get(format!("{}{}", b.base, v["url"].as_str().unwrap()))
        .header("cookie", format!("nl_verwaltung={}", w.token))
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 200);
    assert!(r.text().await.unwrap().contains("Aus Replik eins"));
}

#[tokio::test]
async fn setup_checklist_clears_after_test_email_and_respects_permissions() {
    let app = start().await;
    let admin = app.verwalter(&["Verwaltung"]).await;
    let reader = app.verwalter(&["Adresspflege"]).await;
    let (status, overview) = app.v_get(&reader, "overview").await;
    assert_eq!(status, 200, "{overview}");
    assert_eq!(overview["setup_tasks"], json!([]));

    let (status, overview) = app.v_get(&admin, "overview").await;
    assert_eq!(status, 200, "{overview}");
    assert_eq!(
        overview["setup_tasks"],
        json!(["test_email", "assistant_test_address", "report_address"])
    );

    let (_, list) = app.v_get(&admin, "mail-servers").await;
    let server = &list["mailserver"][0];
    let id = server["id"].as_u64().unwrap();
    let (status, result) = app
        .v_post(&admin, &format!("mail-servers/{id}/test"), json!({}))
        .await;
    assert_eq!(status, 200, "{result}");
    let name = server["bezeichnung"].as_str().unwrap();
    app.mail_id(&admin.email, &format!("Test-Mail über „{name}“"))
        .await;

    let (status, overview) = app.v_get(&admin, "overview").await;
    assert_eq!(status, 200, "{overview}");
    assert_eq!(
        overview["setup_tasks"],
        json!(["assistant_test_address", "report_address"])
    );
}

/// Card CBE35A29: the test mail from the web UI points to the code field on the draft, there is no chat.
#[tokio::test]
async fn test_mail_from_the_web_ui_names_the_code_field() {
    let app = start().await;
    let w = app.verwalter(&["Verwaltung"]).await;
    let subject = format!("Code field {}", unique("n"));
    let id = app.newsletter(&subject);
    let (status, result) = app
        .v_post(&w, &format!("campaigns/{id}/test"), json!({}))
        .await;
    assert_eq!(status, 200, "{result}");
    let mid = app.mail_id(&w.email, &format!("[Test] {subject}")).await;
    let text = app.mail_text(&mid).await;
    assert!(text.contains("„Code aus der Test-Mail“"), "{text}");
    assert!(!text.contains("Chat"), "{text}");
    assert_eq!(code_aus(&text).len(), 6, "{text}");
}

/// Card 56DAEE03: the history of a recipient never reports a confirmation mail that did not go out.
#[tokio::test]
async fn recipient_history_reports_only_confirmation_mails_that_went_out() {
    let app = start().await;
    let w = app.verwalter(&["Verwaltung"]).await;
    async fn history(app: &App, w: &Verwalter, email: &str) -> Vec<String> {
        let id = app.store.contact_by_email(email).await.unwrap().id;
        let (status, j) = app.v_get(w, &format!("recipients/{id}")).await;
        assert_eq!(status, 200, "{j}");
        j["verlauf"]
            .as_array()
            .unwrap_or_else(|| panic!("no history in {j}"))
            .iter()
            .filter(|e| e["art"] == "mitarbeiter")
            .map(|e| e["text"].as_str().unwrap().to_string())
            .collect()
    }
    let sent = "Bestätigungs-Mail verschickt";

    // Already confirmed: adding again sends nothing.
    let confirmed = unique("confirmed");
    app.subscribe(&confirmed).await;
    let (status, j) = app
        .v_post(&w, "recipients", json!({"email": confirmed}))
        .await;
    assert_eq!(status, 200, "{j}");
    assert_eq!(j["bestaetigung_gesendet"], false, "{j}");
    let h = history(&app, &w, &confirmed).await;
    assert_eq!(h.len(), 1, "{h:?}");
    assert!(!h[0].contains(sent), "{h:?}");
    assert!(h[0].contains("die Adresse ist schon bestätigt"), "{h:?}");

    // Lock time: the second add right after the first one sends nothing either.
    let recent = unique("recent");
    for gesendet in [true, false] {
        let (status, j) = app.v_post(&w, "recipients", json!({"email": recent})).await;
        assert_eq!(status, 200, "{j}");
        assert_eq!(j["bestaetigung_gesendet"], gesendet, "{j}");
        app.wait_for_outbox().await;
    }
    let h = history(&app, &w, &recent).await;
    assert_eq!(h.len(), 2, "{h:?}");
    assert!(h[0].ends_with(&format!("hinzugefügt, {sent}")), "{h:?}");
    assert!(!h[1].contains(sent), "{h:?}");
    assert!(h[1].contains("mindestens 15 Minuten"), "{h:?}");
    assert!(!h[1].contains("Bestätigungs-Mails"), "{h:?}");
    assert_eq!(app.mail_anzahl(&recent).await, 1, "no second mail");
}

/// Card 56DAEE03: a mail the mail server refused is not reported as sent, neither in the administration nor over MCP.
// Several threads: the rejecting SMTP server runs in this process while the MCP call waits.
#[tokio::test(flavor = "multi_thread")]
async fn recipient_history_says_when_the_confirmation_mail_could_not_be_sent() {
    let smtp = ablehnender_smtp().await;
    let app = start_with(None, Some(smtp), &[]).await;
    let w = app.verwalter(&["Verwaltung"]).await;
    async fn staff_history(app: &App, w: &Verwalter, email: &str) -> String {
        let id = app.store.contact_by_email(email).await.unwrap().id;
        let (status, j) = app.v_get(w, &format!("recipients/{id}")).await;
        assert_eq!(status, 200, "{j}");
        j["verlauf"]
            .as_array()
            .unwrap_or_else(|| panic!("no history in {j}"))
            .iter()
            .filter(|e| e["art"] == "mitarbeiter")
            .map(|e| e["text"].as_str().unwrap())
            .collect::<Vec<_>>()
            .join("\n")
    }
    let check = |history: String, what: &str| {
        assert!(!history.contains("Mail verschickt"), "{history}");
        assert!(
            history.contains(&format!(
                "{what}, die Bestätigungs-Mail ließ sich nicht verschicken"
            )),
            "{history}"
        );
    };

    let added = unique("refused");
    let (status, j) = app.v_post(&w, "recipients", json!({"email": added})).await;
    assert_eq!(status, 200, "{j}");
    assert_eq!(j["bestaetigung_gesendet"], false, "{j}");
    assert_eq!(j["grund"], "versand_fehlgeschlagen", "{j}");
    check(staff_history(&app, &w, &added).await, "hinzugefügt");

    // Trying again within the lock time: no mail ever went out, so neither history nor answer may suppose one.
    let attempts = "zwischen zwei Versuchen liegen mindestens 15 Minuten";
    let (status, j) = app.v_post(&w, "recipients", json!({"email": added})).await;
    assert_eq!(status, 200, "{j}");
    assert_eq!(j["grund"], "sperrfrist", "{j}");
    let history = staff_history(&app, &w, &added).await;
    assert!(history.contains(attempts), "{history}");
    assert!(!history.contains("Bestätigungs-Mails"), "{history}");
    let (failed, text, _) = app
        .mcp(&[])
        .werkzeug("contact_add", json!({"email": added}));
    assert!(!failed, "{text}");
    assert!(text.contains(attempts), "{text}");
    assert!(!text.contains("keine weitere"), "{text}");

    let (old, new) = (unique("old"), unique("new"));
    app.kontakt(&old, "subscribed").await;
    let id = app.store.contact_by_email(&old).await.unwrap().id;
    let (status, j) = app
        .v_post(
            &w,
            &format!("recipients/{id}/address"),
            json!({"email": new}),
        )
        .await;
    assert_eq!(status, 200, "{j}");
    assert_eq!(j["ergebnis"], "versand_fehlgeschlagen", "{j}");
    check(
        staff_history(&app, &w, &old).await,
        "neue Adresse eingetragen",
    );

    let mut mcp = app.mcp(&[]);
    let added = unique("mcp-refused");
    let (failed, text, _) = mcp.werkzeug("contact_add", json!({"email": added}));
    assert!(failed, "{text}");
    check(staff_history(&app, &w, &added).await, "hinzugefügt");

    let (old, new) = (unique("mcp-old"), unique("mcp-new"));
    app.kontakt(&old, "subscribed").await;
    let (failed, text, _) = mcp.werkzeug(
        "contact_change_address",
        json!({"email": old, "new_email": new}),
    );
    assert!(failed, "{text}");
    check(
        staff_history(&app, &w, &old).await,
        "neue Adresse eingetragen",
    );
}

#[tokio::test]
async fn setup_checklist_links_to_first_mail_server_when_none_is_configured() {
    let app = start_with(None, None, &[("SMTP_FROM", "")]).await;
    let admin = app.verwalter(&["Verwaltung"]).await;
    let (status, overview) = app.v_get(&admin, "overview").await;
    assert_eq!(status, 200, "{overview}");
    assert_eq!(overview["setup_tasks"][0], "mail_server");
}

#[tokio::test]
async fn an_hourly_mail_limit_does_not_save_a_partial_signup() {
    let app = start_with(None, None, &[]).await;
    let newsletters: Vec<_> = (1..=31).map(|id| format!("quota-fixture-{id}")).collect();
    for newsletter in &newsletters {
        sqlx::query(
            "INSERT INTO newsletters (mandant_id, kennung, name, oeffentlich) VALUES (1, ?, ?, 1)",
        )
        .bind(newsletter)
        .bind(newsletter)
        .execute(app.store.pool())
        .await
        .unwrap();
    }
    let email = unique("mail-limit");
    let response = app
        .post_json(
            "/api/subscribe",
            json!({"email": email, "einwilligung": true, "newsletters": newsletters}),
        )
        .await;
    assert_eq!(response.status(), 429);
    assert_eq!(response.json::<Value>().await.unwrap()["retry"], "hour");
    assert!(matches!(
        app.store.contact_by_email(&email).await,
        Err(newsletter::store::StoreError::NotFound)
    ));

    let response = app
        .post_json(
            "/api/subscribe",
            json!({"email": email, "einwilligung": true, "newsletters": [&newsletters[0]]}),
        )
        .await;
    assert_eq!(response.status(), 200);
    assert_eq!(app.contact(&email).await.status, "pending");
}

/// Karte 07198739: Bestätigungs-Mail je Formular abschaltbar. Website über die PHP-Bibliothek, Schalter über den
/// Assistenten: Aus heißt sofort angemeldet bzw. vorgemerkt, ohne eine einzige Mail.
#[tokio::test]
async fn w_ohne_bestaetigungsmail_gilt_die_anmeldung_sofort_und_still() {
    let (turnstile, _) = turnstile_attrappe().await;
    let dir = testdb::temp_dir().join(format!("nl-e2e-{}", unique("key")));
    std::fs::create_dir_all(&dir).unwrap();
    let key = "e2e-website-schluessel-0123456789abcdef";
    let datei = dir.join("website-key");
    std::fs::write(&datei, format!("{key}\n")).unwrap();
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&datei, std::fs::Permissions::from_mode(0o600)).unwrap();
    let datei = datei.to_str().unwrap();
    let app = start_with(
        None,
        None,
        &[
            ("NEWSLETTER_WEBSITE_KEY", key),
            ("NEWSLETTER_TURNSTILE_SECRET", "turnstile-geheim"),
            ("NEWSLETTER_TURNSTILE_VERIFY_URL", &turnstile),
            ("NEWSLETTER_SEND_PER_MINUTE", "0"),
        ],
    )
    .await;
    let mut mcp = app.mcp(&[]);
    // Vorgabe: Mail unterwegs.
    let vorher = unique("mit-mail");
    let r = php_anmelden(&app.base, datei, &vorher, "198.51.100.90", "gut", "").await;
    assert_eq!(
        (&r["ok"], &r["immediate"]),
        (&json!(true), &json!(false)),
        "{r}"
    );
    app.mail_id(&vorher, "Bitte bestätigen Sie").await;

    let mut off = json!({"bestaetigungsmail": false});
    let (err, text, d) = mcp.werkzeug("newsletter_aendern", off.clone());
    assert!(!err && d["changed"] == false, "{text}");
    off["confirmation_code"] = d["confirmation_code"].clone();
    let (err, text, _) = mcp.werkzeug("newsletter_aendern", off);
    assert!(!err, "{text}");
    let neu = unique("sofort");
    let r = php_anmelden(&app.base, datei, &neu, "198.51.100.91", "gut", "").await;
    assert_eq!(
        (&r["ok"], &r["immediate"]),
        (&json!(true), &json!(true)),
        "{r}"
    );
    let c = app.contact(&neu).await;
    assert_eq!(c.status, "subscribed");
    assert_eq!(c.signup_ip.as_deref(), Some("198.51.100.91"));

    // No mail to them, also once the outbox is through.
    app.wait_for_outbox().await;
    assert_eq!(app.mails_an(&neu).await.len(), 0);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Card B21060E7: second opt-in way per customer. Create the way (MCP), take the embed code, sign up from a foreign
/// origin like the browser does (`text/plain`, no preflight), confirm from the Mailpit mail, tag is set. Turnstile
/// per way is optional.
#[tokio::test]
async fn x_optin_way_embed_code_signup_confirm_sets_tag() {
    let (turnstile, _) = turnstile_attrappe().await;
    let app = start_with(
        None,
        None,
        &[
            (
                "NEWSLETTER_WEBSITE_KEY",
                "e2e-website-schluessel-0123456789abcdef",
            ),
            ("NEWSLETTER_TURNSTILE_SECRET", "turnstile-geheim"),
            ("NEWSLETTER_TURNSTILE_VERIFY_URL", &turnstile),
            ("NEWSLETTER_SEND_PER_MINUTE", "0"),
        ],
    )
    .await;
    let mut mcp = app.mcp(&[]);
    let (err, text, _) = mcp.werkzeug("tag_speichern", json!({"name": "Shop-Eröffnung"}));
    assert!(!err, "{text}");
    let (err, text, d) = mcp.werkzeug(
        "optin_way_save",
        json!({
            "name": "Shop",
            "tag": "Shop-Eröffnung",
            "integration": "domain",
        }),
    );
    assert!(!err, "{text}");
    assert_eq!(d["integration"], "domain", "{d}");
    assert_eq!(d["status"], "test", "{d}");
    let snippet = d["snippet"].as_str().unwrap();
    let action = snippet
        .split("action=\"")
        .nth(1)
        .and_then(|r| r.split('"').next())
        .unwrap()
        .to_string();
    assert!(
        action.starts_with(&format!("{}/api/ways/", app.base)),
        "{action}"
    );

    let send = |body: Value| {
        let http = app.http.clone();
        let action = action.clone();
        async move {
            http.post(&action)
                .header("content-type", "text/plain")
                .header("origin", "https://shop.example.test")
                .body(body.to_string())
                .send()
                .await
                .unwrap()
        }
    };
    let blocked = unique("unreleased-form");
    let r = send(json!({"email": blocked, "consent": true})).await;
    assert_eq!(r.status(), 422);
    let email = unique("domain-form");
    let (err, text, _) = mcp.werkzeug("optin_way_test", json!({"way": "Shop", "email": email}));
    assert!(!err, "{text}");
    let r = send(json!({"email": email, "consent": true, "consent_text": "Ja, informiert mich.", "website": "", "turnstile": ""})).await;
    assert_eq!(r.status(), 200);
    assert_eq!(
        r.headers()["access-control-allow-origin"].to_str().unwrap(),
        "*"
    );
    assert_eq!(r.json::<Value>().await.unwrap()["immediate"], false);
    let id = app
        .mail_id(&email, "Bitte bestätigen Sie Ihre Newsletter-Anmeldung")
        .await;
    let text = app.mail_text(&id).await;
    let l = link(&text, "/confirm");
    let r = app
        .post_json("/api/confirm", json!({"token": token(&l)}))
        .await;
    assert_eq!(r.status(), 200);
    let (err, text, d) = mcp.werkzeug("interessenten", json!({"tag": "Shop-Eröffnung"}));
    assert!(!err, "{text}");
    assert_eq!(d["anzahl"], 1, "{text}");
    assert_eq!(app.contact(&email).await.status, "subscribed");
    let (err, text, data) = mcp.werkzeug("optin_way_publish", json!({"way": "Shop"}));
    assert!(!err, "{text}");
    assert_eq!(data["status"], "published");

    // Turnstile on: without an answer refused, with a valid answer accepted.
    let (err, text, _) = mcp.werkzeug(
        "optin_way_save",
        json!({"way": "Shop", "name": "Shop", "tag": "Shop-Eröffnung", "turnstile": true, "turnstile_site_key": "0x4AAAA-beispiel", "turnstile_secret_key": "turnstile-geheim"}),
    );
    assert!(!err, "{text}");
    let zweite = unique("weg-ts");
    let r = send(json!({"email": zweite, "consent": true})).await;
    assert_eq!(r.status(), 422);
    let r = send(json!({"email": zweite, "consent": true, "turnstile": "gut"})).await;
    assert_eq!(r.status(), 200);
    app.mail_id(&zweite, "Bitte bestätigen Sie Ihre Newsletter-Anmeldung")
        .await;

    // An apostrophe is escaped in the code the operator copies.
    let (err, text, d) = mcp.werkzeug(
        "optin_way_save",
        json!({"way": "Shop", "name": "Shop", "tag": "Shop-Eröffnung", "turnstile": true, "turnstile_site_key": "0x4AAAA-o'brien"}),
    );
    assert!(!err, "{text}");
    let snippet = d["snippet"].as_str().unwrap();
    assert!(
        snippet.contains("data-sitekey=\"0x4AAAA-o&#39;brien\""),
        "{snippet}"
    );
}

#[tokio::test]
async fn x_optin_way_php_snippet_submits_the_selected_form() {
    let (turnstile, _) = turnstile_attrappe().await;
    let key = "e2e-website-schluessel-0123456789abcdef";
    let app = start_with(
        None,
        None,
        &[
            ("NEWSLETTER_WEBSITE_KEY", key),
            ("NEWSLETTER_TURNSTILE_SECRET", "turnstile-geheim"),
            ("NEWSLETTER_TURNSTILE_VERIFY_URL", &turnstile),
        ],
    )
    .await;
    let mut mcp = app.mcp(&[]);
    let (err, text, _) = mcp.werkzeug("tag_speichern", json!({"name": "Werkstatt"}));
    assert!(!err, "{text}");
    let (err, text, way) = mcp.werkzeug(
        "optin_way_save",
        json!({"name": "Angebote", "tag": "Werkstatt", "integration": "php", "confirmation_mail": false,
               "turnstile": true, "turnstile_site_key": "0x4AAAA-beispiel", "turnstile_secret_key": "turnstile-geheim"}),
    );
    assert!(!err, "{text}");
    assert_eq!(way["status"], "test");
    assert_eq!(way["confirmation_mail"], false);
    assert!(
        way["install_instructions"]
            .as_str()
            .unwrap()
            .contains("signup.php")
    );

    let temp = testdb::temp_dir().join(format!("newsletter-sdk-{}", unique("form")));
    let public = temp.join("public");
    let sdk = temp.join("newsletter-sdk");
    std::fs::create_dir_all(&public).unwrap();
    std::os::unix::fs::symlink(concat!(env!("CARGO_MANIFEST_DIR"), "/sdk/php"), sdk).unwrap();
    let script = public.join("signup.php");
    std::fs::write(&script, way["snippet"].as_str().unwrap()).unwrap();
    let email = unique("php-form");
    let (err, text, _) = mcp.werkzeug("optin_way_test", json!({"way": "Angebote", "email": email}));
    assert!(!err, "{text}");

    let bypass = app
        .post_json(
            &format!("/api/ways/{}", way["public_id"].as_str().unwrap()),
            json!({"email": email, "consent": true}),
        )
        .await;
    assert_eq!(bypass.status(), 404);

    let result = tokio::process::Command::new("php")
        .arg("-r")
        .arg(
            r#"
            $_SERVER['REQUEST_METHOD'] = 'POST';
            $_SERVER['REMOTE_ADDR'] = '198.51.100.27';
            $_POST = ['email' => $argv[2], 'consent' => 'on', 'cf-turnstile-response' => 'gut'];
            require $argv[1];
        "#,
        )
        .arg(&script)
        .arg(&email)
        .env("NEWSLETTER_WEBSITE_KEY", key)
        .output()
        .await;
    std::fs::remove_dir_all(&temp).unwrap();
    let result = result.unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let markup = String::from_utf8(result.stdout).unwrap();
    assert!(markup.contains("Danke, Sie sind eingetragen."), "{markup}");
    let (err, text, data) = mcp.werkzeug("optin_way_publish", json!({"way": "Angebote"}));
    assert!(!err, "{text}");
    assert_eq!(data["status"], "published");
    let contact = app.contact(&email).await;
    assert_eq!(contact.status, "subscribed");
    assert_eq!(contact.signup_ip.as_deref(), Some("198.51.100.27"));
    let (err, text, data) = mcp.werkzeug("interessenten", json!({"tag": "Werkstatt"}));
    assert!(!err, "{text}");
    assert_eq!(data["anzahl"], 1, "{data}");
    assert!(app.mails_an(&email).await.is_empty());
}

/// Card 03B32A13: a campaign to several tags, "or" and "and", from the signup on the website to the inbox, through
/// the assistant, and the unsubscribe link of such a mail leaves every tag of the mail.
#[tokio::test]
async fn z_send_to_several_tags_reaches_the_right_inboxes() {
    let (turnstile, _) = turnstile_attrappe().await;
    let key = "e2e-website-schluessel-0123456789abcdef";
    let app = start_with(
        None,
        None,
        &[
            ("NEWSLETTER_WEBSITE_KEY", key),
            ("NEWSLETTER_TURNSTILE_SECRET", "turnstile-geheim"),
            ("NEWSLETTER_TURNSTILE_VERIFY_URL", &turnstile),
            ("NEWSLETTER_SEND_PER_MINUTE", "0"),
        ],
    )
    .await;
    let tester = unique("tagtester");
    app.pruefadressen(&tester).await;
    let mut mcp = app.mcp(&[]);
    let mut ids = vec![];
    for name in ["Shop", "Kurs"] {
        let (err, text, d) = mcp.werkzeug("tag_speichern", json!({ "name": name }));
        assert!(!err, "{text}");
        ids.push(d["kennung"].as_str().unwrap().to_string());
    }

    let (both, shop, course) = (unique("both"), unique("shop"), unique("course"));
    for (n, (email, tag)) in [(&both, 0), (&both, 1), (&shop, 0), (&course, 1)]
        .into_iter()
        .enumerate()
    {
        let ip = format!("198.51.100.{}", 120 + n);
        let r = earlier_tag_entry(&app, key, &ids[tag], email, &ip).await;
        assert_eq!(r["ok"], true, "{r}");
        if n == 1 {
            // `both` is a subscriber since the first entry: the second tag comes with an info mail, not a confirmation.
            app.mail_id(email, "Sie sind bereits angemeldet").await;
            continue;
        }
        // A tag has no confirmation of its own: the one mail is the newsletter's.
        let mail = app
            .mail_text(
                &app.mail_id(email, "Bitte bestätigen Sie Ihre Newsletter-Anmeldung")
                    .await,
            )
            .await;
        let l = link(&mail, "/confirm");
        let r = app
            .post_json("/api/confirm", json!({"token": token(&l)}))
            .await;
        assert_eq!(r.status(), 200);
    }

    // The signup through the form made `shop` a subscriber, so the tag set by hand brings the mail too.
    legacy_hand_tag(&app, &shop, "Kurs").await;

    let mut unsubscribe = None;
    let mut by_hand = None;
    for (word, expected, phrase) in [
        ("all", vec![&both, &shop], "mit den Tags „Kurs“ und „Shop“"),
        (
            "any",
            vec![&both, &shop, &course],
            "mit dem Tag „Kurs“ oder „Shop“",
        ),
    ] {
        let subject = format!("Tags {word} {}", &tester[..8]);
        let draft = json!({"betreff": subject, "text": "Guten Tag,\n\nNeues.\n",
                           "tags": ["Shop", "Kurs"], "tag_match": word});
        let (err, text, d) = mcp.werkzeug("entwurf_speichern", draft);
        assert!(!err, "{text}");
        let id = d["id"].as_u64().expect("id");
        let (err, text, _) = mcp.werkzeug("test_mail_senden", json!({"id": id}));
        assert!(!err && text.contains(phrase), "{text}");
        let mail = app
            .mail_text(&app.mail_id(&tester, &format!("[Test] {subject}")).await)
            .await;
        let (err, text, _) = mcp.werkzeug(
            "freigeben",
            json!({"id": id, "freigabe_code": code_aus(&mail)}),
        );
        assert!(!err && text.contains(phrase), "{text}");
        app.warte_auf_bericht(&id.to_string(), |b| b["status"] == "done")
            .await;
        for person in [&both, &shop, &course] {
            if expected.contains(&person) {
                let mid = app.mail_id(person, &subject).await;
                if word == "any" && person != &course {
                    let l = link(&app.mail_text(&mid).await, "/preregistration/unsubscribe");
                    if person == &both {
                        unsubscribe = Some(l);
                    } else {
                        by_hand = Some(l);
                    }
                }
            } else {
                // The report is done, so a missing mail is never sent later: only the two signup mails.
                let got = app.mails_an(person).await;
                assert!(
                    !format!("{got:?}").contains(&subject),
                    "{person} must not get {word}: {got:?}"
                );
            }
        }
    }

    // One click leaves every tag of the mail.
    let l = unsubscribe.unwrap();
    assert_eq!(app.http.get(&l).send().await.unwrap().status(), 200);
    let t = l.split_once("token=").unwrap().1;
    let r = app
        .post_json("/api/preregistration/unsubscribe", json!({ "token": t }))
        .await;
    assert_eq!(r.status(), 200);
    for (tag, left) in [("Shop", 1), ("Kurs", 2)] {
        let (err, text, d) = mcp.werkzeug("interessenten", json!({ "tag": tag }));
        assert!(!err, "{text}");
        assert_eq!(d["anzahl"], left, "{tag}: {text}");
    }

    // The page names exactly what the click removes: the tag set by hand would bring the mail again.
    let l = by_hand.unwrap();
    let t = l.split_once("token=").unwrap().1;
    let page: Value = app
        .http
        .get(format!(
            "{}/api/preregistration/unsubscribe?token={t}",
            app.base
        ))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(page["tag"], "Kurs und Shop", "{page}");
    let r = app
        .post_json("/api/preregistration/unsubscribe", json!({ "token": t }))
        .await;
    assert_eq!(r.status(), 200);
    for (tag, left) in [("Shop", 0), ("Kurs", 1)] {
        let (err, text, d) = mcp.werkzeug("interessenten", json!({ "tag": tag }));
        assert!(!err, "{text}");
        assert_eq!(d["anzahl"], left, "{tag}: {text}");
    }
}

/// A tag set by hand before card BD23868F: no entry of the person, so it never causes a mail.
async fn legacy_hand_tag(app: &App, email: &str, tag: &str) {
    sqlx::query(
        "INSERT INTO contact_tags (contact_id, tag_id, seit, herkunft) \
         SELECT c.id, t.id, NOW(), 'verwaltung' FROM contacts c JOIN tags t ON t.mandant_id = c.mandant_id \
         WHERE c.email = ? AND t.name = ?",
    )
    .bind(email)
    .bind(tag)
    .execute(app.store.pool())
    .await
    .unwrap();
}

#[tokio::test]
async fn z_assigned_tags_reach_exactly_the_permitted_addresses() {
    let app = start_with(None, None, &[("NEWSLETTER_SEND_PER_MINUTE", "0")]).await;
    let tester = unique("assigntester");
    app.pruefadressen(&tester).await;
    let mut mcp = app.mcp(&[]);
    let tag = format!("Verein {}", &tester[..8]);
    let (err, text, _) = mcp.werkzeug("tag_speichern", json!({ "name": tag }));
    assert!(!err, "{text}");

    let (direct, asked, left) = (unique("direct"), unique("asked"), unique("left"));
    for (email, status) in [
        (&direct, "subscribed"),
        (&asked, "subscribed"),
        (&left, "unsubscribed"),
    ] {
        app.kontakt(email, status).await;
    }
    // Without confirmation: at once and without a mail; never for someone who left.
    let (err, text, d) = mcp.werkzeug(
        "tag_setzen",
        json!({"addresses": [direct, left], "tag": tag, "aktiv": true, "confirmation": "none"}),
    );
    assert!(!err, "{text}");
    assert_eq!(d["assigned"], 1, "{d}");
    assert_eq!(d["skipped"]["unsubscribed"], 1, "{d}");
    // A tag never has a mail of its own: asking for one is refused, the default sets it at once.
    let (err, text, _) = mcp.werkzeug(
        "tag_setzen",
        json!({"email": asked, "tag": tag, "aktiv": true, "confirmation": "email"}),
    );
    assert!(err, "{text}");
    let (err, text, d) = mcp.werkzeug(
        "tag_setzen",
        json!({"email": asked, "tag": tag, "aktiv": true}),
    );
    assert!(!err, "{text}");
    assert_eq!(
        (d["mails"].as_u64(), d["executed"].as_bool()),
        (Some(0), Some(true)),
        "{d}"
    );

    let send = async |mcp: &mut Mcp, subject: &str| {
        let draft = json!({"betreff": subject, "text": "Guten Tag,\n\nNeues.\n", "tags": [tag]});
        let (err, text, d) = mcp.werkzeug("entwurf_speichern", draft);
        assert!(!err, "{text}");
        let id = d["id"].as_u64().expect("id");
        let (err, text, _) = mcp.werkzeug("test_mail_senden", json!({"id": id}));
        assert!(!err, "{text}");
        let mail = app
            .mail_text(&app.mail_id(&tester, &format!("[Test] {subject}")).await)
            .await;
        let (err, text, _) = mcp.werkzeug(
            "freigeben",
            json!({"id": id, "freigabe_code": code_aus(&mail)}),
        );
        assert!(!err, "{text}");
        app.warte_auf_bericht(&id.to_string(), |b| b["status"] == "done")
            .await;
    };
    let before = format!("To the tag {}", &tester[..8]);
    send(&mut mcp, &before).await;
    app.mail_id(&direct, &before).await;
    app.mail_id(&asked, &before).await;
    assert!(
        !format!("{:?}", app.mails_an(&left).await).contains(&before),
        "{left}"
    );
    assert!(
        !format!("{:?}", app.mails_an(&asked).await).contains("Bitte bestätigen"),
        "no confirmation for a tag"
    );
    assert!(
        app.mails_an(&left).await.is_empty(),
        "nobody writes to someone who left"
    );

    // Unsubscribing through the assistant: the answer says who left which newsletter and what follows.
    let off = json!({"email": direct, "newsletter_tag": true, "aktiv": false});
    let (err, text, _) = mcp.werkzeug("tag_setzen", off.clone());
    assert!(err && text.starts_with("Der Grund fehlt"), "{text}");
    let mut off = off;
    off["reason"] = json!("unwanted");
    let (err, text, _) = mcp.werkzeug("tag_setzen", off);
    assert!(!err, "{text}");
    assert_eq!(
        text,
        format!("{direct} wurde vom Newsletter abgemeldet und bekommt ihn nicht mehr.")
    );

    // Several addresses, all tags, one unknown: nothing of that goes unsaid.
    let nobody = unique("nobody");
    let (err, text, _) = mcp.werkzeug(
        "tag_setzen",
        json!({"addresses": [asked, direct, nobody], "newsletter_tag": true, "aktiv": false,
               "reason": "unwanted", "all": true}),
    );
    assert!(!err, "{text}");
    assert_eq!(
        text,
        format!(
            "{asked}, {direct} wurden vom Newsletter abgemeldet und bekommen ihn nicht mehr. \
             Auch alle anderen Tags sind entfernt.\nNicht in der Liste: {nobody}"
        )
    );

    // Removed as a mistake: the same kind of sentence, for several addresses and an unknown one.
    let (first, second) = (unique("wrong1"), unique("wrong2"));
    for email in [&first, &second] {
        app.kontakt(email, "subscribed").await;
    }
    let (err, text, _) = mcp.werkzeug(
        "tag_setzen",
        json!({"addresses": [first, second, nobody], "newsletter_tag": true, "aktiv": false, "reason": "wrong"}),
    );
    assert!(!err, "{text}");
    assert_eq!(
        text,
        format!(
            "{first}, {second} wurden als falsch zugeordnet vom Newsletter entfernt und bekommen ihn nicht.\n\
             Nicht in der Liste: {nobody}"
        )
    );
}

/// Nobody grants or removes more than they may: invite, change and remove through the running administration.
#[tokio::test]
async fn z_rights_limits_for_granting_and_removing() {
    let app = start().await;
    for (name, rights) in [
        ("Lead", &["benutzer.verwalten", "versand.lesen"][..]),
        ("Publisher", &["versand.lesen", "versand.freigeben"][..]),
        ("Reader", &["versand.lesen"][..]),
    ] {
        newsletter::benutzer::create_role(
            &app.store,
            name,
            "",
            rights,
            "web",
            None,
            chrono::Utc::now(),
        )
        .await
        .unwrap();
    }
    // The first account that manages people becomes the superadmin.
    let _owner = app.verwalter(&["Verwaltung"]).await;
    let lead = app.verwalter(&["Lead"]).await;
    let publisher = app.verwalter(&["Publisher"]).await;
    let reader = app.verwalter(&["Reader"]).await;
    let id = async |email: &str| -> u64 {
        sqlx::query_scalar("SELECT id FROM users WHERE email = ?")
            .bind(email)
            .fetch_one(app.store.pool())
            .await
            .unwrap()
    };
    let publisher_id = id(&publisher.email).await;
    let reader_id = id(&reader.email).await;

    let guest = unique("guest");
    let (status, v) = app
        .v_post(
            &lead,
            "users",
            json!({"email": guest, "name": "Guest", "roles": ["Publisher"]}),
        )
        .await;
    assert_eq!(status, 403, "{v}");
    assert!(app.mails_an(&guest).await.is_empty(), "no invitation");
    let (status, v) = app
        .v_post(
            &lead,
            &format!("users/{reader_id}/roles"),
            json!({"roles": ["Publisher"]}),
        )
        .await;
    assert_eq!(status, 403, "{v}");
    for action in ["remove", "block"] {
        let (status, v) = app
            .v_post(&lead, &format!("users/{publisher_id}/{action}"), json!({}))
            .await;
        assert_eq!(status, 403, "{action}: {v}");
    }
    assert_eq!(
        app.v_get(&publisher, "session").await.0,
        200,
        "still signed in"
    );

    let (status, v) = app
        .v_post(
            &lead,
            "users",
            json!({"email": guest, "name": "Guest", "roles": ["Reader"]}),
        )
        .await;
    assert_eq!(status, 200, "{v}");
    app.mail_id(&guest, "").await;

    // Every locked group says why.
    let (_, list) = app.v_get(&lead, "users").await;
    let reason = list["locked_roles"]["Publisher"].as_str().unwrap();
    assert_eq!(
        reason,
        "Nicht änderbar, weil Sie das selbst nicht dürfen: „Newsletter freigeben, anhalten und fortsetzen“."
    );
    assert!(list["locked_roles"].get("Reader").is_none(), "{list}");

    // Removing is its own action; for a person without another customer it ends the access.
    let (status, v) = app
        .v_post(&lead, &format!("users/{reader_id}/remove"), json!({}))
        .await;
    assert_eq!(status, 200, "{v}");
    assert_eq!(v["ergebnis"], "entfernt");
    assert_eq!(app.v_get(&reader, "session").await.0, 401);
    let (_, list) = app.v_get(&lead, "users").await;
    let gone = list["benutzer"]
        .as_array()
        .unwrap()
        .iter()
        .find(|b| b["id"] == reader_id)
        .unwrap();
    assert_eq!(gone["removed"], true, "{gone}");
    assert_eq!(gone["removable"], false, "{gone}");
    let (status, v) = app
        .v_post(
            &lead,
            "users",
            json!({"email": reader.email, "name": "Again", "roles": ["Reader"]}),
        )
        .await;
    assert_eq!(status, 409, "{v}");
    assert!(v.to_string().contains("wurde entfernt"), "{v}");
}

/// The three chart series are the same over HTTP and MCP, and the last subscriber point is the "Angemeldet" tile.
#[tokio::test]
async fn overview_series_match_http_and_mcp() {
    let app = start().await;
    let admin = app.verwalter(&["Verwaltung"]).await;
    let mut mcp = app.mcp(&[]);
    let now = chrono::Utc::now().naive_utc();
    let days_ago = |days: i64| now - chrono::Duration::days(days);
    let mut ids = vec![];
    for (email, status, confirmed, left) in [
        ("a@example.test", "subscribed", days_ago(200), None),
        ("b@example.test", "subscribed", days_ago(20), None),
        (
            "c@example.test",
            "unsubscribed",
            days_ago(15),
            Some(days_ago(3)),
        ),
        ("d@example.test", "subscribed", days_ago(1), None),
        ("e@example.test", "pending", days_ago(1), None),
    ] {
        app.kontakt(email, status).await;
        let id: u64 = sqlx::query_scalar("SELECT id FROM contacts WHERE email = ?")
            .bind(email)
            .fetch_one(app.store.pool())
            .await
            .unwrap();
        let confirmed = (status != "pending").then_some(confirmed);
        sqlx::query("UPDATE contacts SET confirmed_at = ?, unsubscribed_at = ? WHERE id = ?")
            .bind(confirmed)
            .bind(left)
            .bind(id)
            .execute(app.store.pool())
            .await
            .unwrap();
        ids.push(id);
    }
    let campaign = app
        .store
        .create_campaign("Herbst", "Text", None, chrono::Utc::now())
        .await
        .unwrap();
    sqlx::query("UPDATE campaigns SET status = 'done', approved_at = ? WHERE id = ?")
        .bind(days_ago(2))
        .bind(campaign)
        .execute(app.store.pool())
        .await
        .unwrap();
    for (contact, status) in [(ids[0], "sent"), (ids[1], "sent"), (ids[3], "failed")] {
        sqlx::query("INSERT INTO deliveries (campaign_id, contact_id, status, next_attempt_at, sent_at) VALUES (?, ?, ?, ?, ?)")
            .bind(campaign)
            .bind(contact)
            .bind(status)
            .bind(days_ago(2))
            .bind(days_ago(2))
            .execute(app.store.pool())
            .await
            .unwrap();
    }
    let (code, overview) = app.v_get(&admin, "overview").await;
    assert_eq!(code, 200, "{overview}");
    for range in ["30d", "12m", "all"] {
        let (code, http) = app
            .v_get(&admin, &format!("overview/series?range={range}"))
            .await;
        assert_eq!(code, 200, "{http}");
        let (error, message, data) = mcp.werkzeug("overview", json!({"range": range}));
        assert!(!error, "{message}");
        // Same numbers; the moment of a send goes to the assistant in German time.
        let mut series = data["series"].clone();
        for (send, stored) in series["sends"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .zip(http["sends"].as_array().unwrap())
        {
            let german = send["approved_at"].as_str().unwrap();
            let at = chrono::DateTime::parse_from_rfc3339(german).unwrap();
            assert_eq!(
                Some(at.naive_utc()),
                stored["approved_at"].as_str().unwrap().parse().ok(),
                "{range}"
            );
            assert!(
                german.ends_with("+01:00") || german.ends_with("+02:00"),
                "{german}"
            );
            send["approved_at"] = stored["approved_at"].clone();
        }
        assert_eq!(series, http, "{range}");
        assert_eq!(data["counts"]["subscribed"], overview["angemeldet"]);
        assert_eq!(data["counts"]["unsubscribed"], overview["abgemeldet"]);
        assert_eq!(data["counts"]["pending"], overview["unbestaetigt"]);
        let last = http["subscribers"].as_array().unwrap().last().unwrap();
        assert_eq!(last["value"], overview["angemeldet"], "{range}");
        assert_eq!(http["sends"][0]["delivered"], 2, "{range}");
        assert_eq!(http["sends"][0]["failed"], 1, "{range}");
        assert!(message.contains("angemeldet"), "{message}");
    }
    let (error, _, _) = mcp.werkzeug("overview", json!({"range": "7d"}));
    assert!(error);
}

#[tokio::test]
async fn contact_filter_matches_http_and_mcp() {
    let app = start().await;
    let admin = app.verwalter(&["Verwaltung"]).await;
    let mut mcp = app.mcp(&[]);
    let names = ["Praxis", "Chor", "Rat", "Archiv", "Verein"];
    let mut ids = Vec::new();
    for name in names {
        let (error, message, _) = mcp.werkzeug("tag_speichern", json!({"name": name}));
        assert!(!error, "{message}");
        ids.push(
            sqlx::query_scalar::<_, u64>("SELECT id FROM tags WHERE name = ?")
                .bind(name)
                .fetch_one(app.store.pool())
                .await
                .unwrap(),
        );
    }
    let masks = [19, 21, 17, 27, 2, 3, 0];
    for mask in masks {
        let email = format!("case{mask}@example.test");
        app.kontakt(&email, "subscribed").await;
        for (i, name) in names.iter().enumerate() {
            if mask & (1 << i) != 0 {
                legacy_hand_tag(&app, &email, name).await;
            }
        }
    }
    for combination in (0..8).rev() {
        let mut args = json!({"search":"case", "statuses":["subscribed"]});
        let mut path = "recipients?search=case&statuses=subscribed".to_string();
        for (bit, key, values) in [
            (1, "tags_all", vec![ids[0], ids[4]]),
            (2, "tags_any", vec![ids[1], ids[2]]),
            (4, "tags_none", vec![ids[3]]),
        ] {
            if combination & bit != 0 {
                path.push_str(&format!(
                    "&{key}={}",
                    values
                        .iter()
                        .map(u64::to_string)
                        .collect::<Vec<_>>()
                        .join(",")
                ));
                args[key] = json!(values);
            }
        }
        let expected: Vec<_> = masks
            .into_iter()
            .rev()
            .filter(|mask| {
                (combination & 1 == 0 || mask & 17 == 17)
                    && (combination & 2 == 0 || mask & 6 != 0)
                    && (combination & 4 == 0 || mask & 8 == 0)
            })
            .map(|mask| format!("case{mask}@example.test"))
            .collect();
        let (code, response) = app.v_get(&admin, &path).await;
        assert_eq!(code, 200, "{response}");
        let emails = |rows: &Value| {
            rows.as_array()
                .unwrap()
                .iter()
                .map(|row| row["email"].as_str().unwrap().to_owned())
                .collect::<Vec<_>>()
        };
        assert_eq!(emails(&response["empfaenger"]), expected, "{path}");
        assert_eq!(response["gesamt"], expected.len());
        let (error, message, data) = mcp.werkzeug("contacts", args);
        assert!(!error, "{message}");
        assert_eq!(emails(&data["contacts"]), expected);
        assert_eq!(data["total"], expected.len());
        assert_eq!(response["sentence"], data["sentence"]);
        if combination == 7 {
            assert!(
                message.contains("Praxis und Verein und (Chor oder Rat), ohne Archiv"),
                "{message}"
            );
        }
    }
}

#[tokio::test]
async fn contact_filter_combines_groups_sources_and_berlin_dates() {
    let app = start().await;
    let admin = app.verwalter(&["Verwaltung"]).await;
    let mut mcp = app.mcp(&[]);
    let group = app.store.create_contact_group("Chor").await.unwrap();
    for (name, time, source) in [
        ("start", "2026-03-28 23:00:00", "website"),
        ("end", "2026-03-29 21:59:59", "mitarbeiter"),
        ("late", "2026-03-29 22:00:00", "website"),
        ("early", "2026-03-28 22:59:59", "website"),
        ("other", "2026-03-29 10:00:00", "mailchimp-import"),
        ("outside", "2026-03-29 10:00:00", "website"),
    ] {
        let email = format!("{name}@example.test");
        app.kontakt(&email, "subscribed").await;
        sqlx::query("UPDATE contacts SET signup_at=?,source=? WHERE email=?")
            .bind(time)
            .bind(source)
            .bind(&email)
            .execute(app.store.pool())
            .await
            .unwrap();
        if name != "outside" {
            app.store
                .set_group_members(
                    group,
                    &[app.contact(&email).await.id],
                    true,
                    chrono::Utc::now(),
                )
                .await
                .unwrap();
        }
    }
    let path = format!(
        "recipients?groups={group}&sources=form,staff&statuses=pending,subscribed&signed_up_from=2026-03-29&signed_up_to=2026-03-29&deliverable=true"
    );
    let (code, response) = app.v_get(&admin, &path).await;
    assert_eq!(code, 200, "{response}");
    assert_eq!(response["gesamt"], 2, "{response}");
    let (error,message,data)=mcp.werkzeug("contacts",json!({"groups":[group],"sources":["form","staff"],"statuses":["pending","subscribed"],"signed_up_from":"2026-03-29","signed_up_to":"2026-03-29","deliverable":true}));
    assert!(!error, "{message}");
    assert_eq!(data["contacts"][0]["email"], "end@example.test");
    assert_eq!(data["contacts"][1]["email"], "start@example.test");
    for i in 0..2 {
        assert_eq!(
            data["contacts"][i]["email"],
            response["empfaenger"][i]["email"]
        );
    }
    assert_eq!(
        app.v_get(
            &admin,
            "recipients?signed_up_from=2026-05-01&signed_up_to=2026-04-30"
        )
        .await
        .0,
        400
    );
}
