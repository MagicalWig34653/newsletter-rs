//! Echte End-to-End-Tests: das gebaute Programm läuft als Prozess gegen MariaDB und den
//! Testmailserver Mailpit. Aufruf über `make e2e` (setzt TEST_DATABASE_URL, E2E_SMTP_ADDR,
//! E2E_MAILPIT_API).
#![cfg(feature = "e2e")]

use newsletter::store::{Contact, Store, testdb};
use serde_json::{Value, json};
use std::process::{Child, Command, Stdio};
use std::time::Duration;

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
    base: String,
    store: Store,
    http: reqwest::Client,
    mailpit: String,
}

fn env(k: &str) -> String {
    std::env::var(k).unwrap_or_else(|_| panic!("{k} fehlt; bitte über `make e2e` starten"))
}

fn free_port() -> u16 {
    std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port()
}

async fn start() -> App {
    let db = testdb::fresh_url().await;
    let smtp = env("E2E_SMTP_ADDR");
    let (smtp_host, smtp_port) = smtp.rsplit_once(':').expect("E2E_SMTP_ADDR host:port");
    let port = free_port();
    let base = format!("http://127.0.0.1:{port}");
    let mut child = Proc(
        Command::new(env!("CARGO_BIN_EXE_newsletter"))
            .env_clear()
            .env("NEWSLETTER_LISTEN", format!("127.0.0.1:{port}"))
            .env("DATABASE_URL", &db)
            .env("NEWSLETTER_PUBLIC_URL", &base)
            .env("NEWSLETTER_CONSENT_VERSION", "e2e-1")
            .env("NEWSLETTER_SENDER_NAME", "Beispielpraxis")
            .env("SMTP_HOST", smtp_host)
            .env("SMTP_PORT", smtp_port)
            .env("SMTP_FROM", "newsletter@example.test")
            .env("RUST_LOG", "warn")
            .stdout(Stdio::null())
            .spawn()
            .expect("Programm starten"),
    );
    let http = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .unwrap();
    for _ in 0..100 {
        if let Ok(r) = http.get(format!("{base}/healthz")).send().await
            && r.status() == 200
        {
            // Erst jetzt verbinden: das Programm hat die Migrationen bereits eingespielt.
            let store = Store::connect(&db).await.unwrap();
            let mailpit = env("E2E_MAILPIT_API");
            return App {
                _child: child,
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
    async fn mail_id(&self, to: &str, subject: &str) -> String {
        let q = url::form_urlencoded::byte_serialize(format!("to:\"{to}\"").as_bytes())
            .collect::<String>();
        for _ in 0..100 {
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
                "/api/anmelden",
                json!({"email": email, "einwilligung": true, "quelle": "e2e"}),
            )
            .await;
        assert_eq!(r.status(), 200);
        let id = self.mail_id(email, "Bitte bestätigen Sie").await;
        link(&self.mail_text(&id).await, "/bestaetigen")
    }

    async fn subscribe(&self, email: &str) -> String {
        let l = self.signup_link(email).await;
        let r = self
            .post_json("/api/bestaetigen", json!({"token": token(&l)}))
            .await;
        assert_eq!(r.status(), 200);
        self.mail_id(email, "Willkommen").await
    }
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
        l.starts_with(&format!("{}/bestaetigen?token=", app.base)),
        "{l}"
    );

    // Öffnen des Links (wie ein Link-Scanner) ändert nichts.
    let page = app.http.get(&l).send().await.unwrap();
    assert_eq!(page.status(), 200);
    assert!(page.text().await.unwrap().contains("id=\"app\""));
    assert_eq!(
        app.get(&format!("/api/bestaetigen?token={}", token(&l)))
            .await
            .status(),
        200
    );
    assert_eq!(app.contact(&email).await.status, "pending");

    let r = app
        .post_json("/api/bestaetigen", json!({"token": token(&l)}))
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
        url.starts_with(&format!("{}/abmelden?token=", app.base)),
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
    let l = link(&app.mail_text(&id).await, "/abmelden");
    let page = app.http.get(&l).send().await.unwrap();
    assert_eq!(page.status(), 200);
    assert_eq!(
        app.contact(&email).await.status,
        "subscribed",
        "Öffnen ändert nichts"
    );
    assert_eq!(
        app.get(&format!("/api/abmelden?token={}", token(&l)))
            .await
            .status(),
        200
    );
    for _ in 0..2 {
        let r = app
            .post_json("/api/abmelden", json!({"token": token(&l)}))
            .await;
        assert_eq!(r.status(), 200);
    }
    assert_eq!(app.contact(&email).await.status, "unsubscribed");
}

#[tokio::test]
async fn d_ungueltiger_link() {
    let app = start().await;
    let page = app.get("/bestaetigen?token=gibtsnicht").await;
    assert_eq!(page.status(), 200, "Die Oberfläche zeigt die Meldung");
    let r = app.get("/api/bestaetigen?token=gibtsnicht").await;
    assert_eq!(r.status(), 404);
    assert_eq!(
        r.json::<Value>().await.unwrap(),
        json!({"fehler": "link-ungueltig", "art": "bestaetigen"})
    );
    let r = app.get("/api/abmelden?token=gibtsnicht").await;
    assert_eq!(r.status(), 404);
    let r = app.get("/gibtsnicht").await;
    assert_eq!(r.status(), 404);
    assert!(
        r.text().await.unwrap().contains("id=\"app\""),
        "Seite statt Klartext"
    );
    let r = app
        .http
        .post(format!("{}/abmelden?token=gibtsnicht", app.base))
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
        .post_json("/api/abmeldelink", json!({"email": email, "website": ""}))
        .await;
    assert_eq!(r.status(), 200);
    assert_eq!(
        r.json::<Value>().await.unwrap(),
        json!({"ergebnis": "gesendet"})
    );
    let id = app.mail_id(&email, "Newsletter abbestellen").await;
    let h = app.mail_headers(&id).await;
    assert_eq!(h["List-Unsubscribe-Post"][0], "List-Unsubscribe=One-Click");
    let l = link(&app.mail_text(&id).await, "/abmelden");
    assert_eq!(h["List-Unsubscribe"][0], format!("<{l}>"));
    let r = app
        .post_json("/api/abmelden", json!({"token": token(&l)}))
        .await;
    assert_eq!(r.status(), 200);
    assert_eq!(app.contact(&email).await.status, "unsubscribed");

    // Unbekannte Adresse: dieselbe Antwort, aber keine Mail.
    let fremd = unique("unbekannt");
    let r = app
        .post_json("/api/abmeldelink", json!({"email": fremd, "website": ""}))
        .await;
    assert_eq!(r.status(), 200);
    tokio::time::sleep(Duration::from_millis(500)).await;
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

#[tokio::test]
async fn f_leere_texte_verhindern_den_start() {
    for k in [
        "NEWSLETTER_SIGNUP_HEADING",
        "NEWSLETTER_SIGNUP_INTRO",
        "NEWSLETTER_SIGNUP_BUTTON",
        "NEWSLETTER_SENDER_NAME",
    ] {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_newsletter"));
        cmd.env_clear()
            .env("NEWSLETTER_LISTEN", format!("127.0.0.1:{}", free_port()))
            .env("DATABASE_URL", "mysql://u:p@127.0.0.1:1/nl")
            .env("SMTP_FROM", "newsletter@example.test")
            .env(k, " ");
        let mut child = Proc(
            cmd.stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
                .expect("Programm starten"),
        );
        let mut st = None;
        for _ in 0..100 {
            if let Some(s) = child.0.try_wait().unwrap() {
                st = Some(s);
                break;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        let st = st.unwrap_or_else(|| panic!("{k} leer: Programm läuft weiter"));
        assert!(!st.success(), "{k} leer: Exit-Code {st}");
        let mut out = String::new();
        use std::io::Read;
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
        assert!(out.contains(k) && out.contains("leer"), "{k}: {out}");
    }
}
