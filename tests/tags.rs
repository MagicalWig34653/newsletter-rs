//! Tags and interest list (concept `docs/konzept-interessentenliste.md`) against a real MariaDB, mails in
//! memory: migration, administration interface, pre-registration through the SDK, double opt-in, cases with state
//! `ohne`, rights, customer separation, CSV and MCP.

#[path = "gemeinsam/aufbau.rs"]
mod aufbau;
use aufbau::{MemMailer, datenbank, options, rp};
#[path = "gemeinsam/turnstile.rs"]
mod turnstile;
use turnstile::turnstile_attrappe;

use axum::Router;
use axum::body::Body;
use axum::extract::ConnectInfo;
use axum::http::{Request, StatusCode};
use chrono::{DateTime, Duration, TimeZone, Utc};
use http_body_util::BodyExt;
use newsletter::benutzer;
use newsletter::import;
use newsletter::installation::Installation;
use newsletter::mailer::Mail;
use newsletter::mailserver::MANDANT;
use newsletter::passkey::testgeraet;
use newsletter::proxy::TrustedProxies;
use newsletter::store::{self, SignupInput, Store};
use newsletter::web::{Options, router};
use serde_json::{Value, json};
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use tower::ServiceExt;

const PUBLIC: &str = "http://news.example.test";
const KEY: &str = "beispiel-schluessel-0123456789abcdef";

struct Env {
    app: Router,
    st: Store,
    mail: Arc<MemMailer>,
    now: Arc<Mutex<DateTime<Utc>>>,
    mcp: Arc<newsletter::mcp::Server>,
}

#[derive(Debug)]
struct Resp {
    status: StatusCode,
    body: String,
}

impl Resp {
    fn json(&self) -> Value {
        serde_json::from_str(&self.body)
            .unwrap_or_else(|e| panic!("kein JSON ({e}): {}", self.body))
    }
    fn ok(&self) -> Value {
        assert_eq!(self.status, StatusCode::OK, "{}", self.body);
        self.json()
    }
}

#[derive(Clone)]
struct Wer {
    id: u64,
    token: String,
    csrf: String,
}

async fn env() -> Env {
    let st = datenbank("newsletter@example.test").await;
    let mail = Arc::new(MemMailer::default());
    let now = Arc::new(Mutex::new(
        Utc.with_ymd_and_hms(2026, 12, 17, 10, 0, 0).unwrap(),
    ));
    let n = now.clone();
    let (turnstile_url, _) = turnstile_attrappe().await;
    newsletter::customer::save_settings(
        &st,
        &newsletter::customer::CustomerSettings {
            website_schluessel: Some(KEY.into()),
            ..Default::default()
        },
        &newsletter::encryption::test_key(),
        None,
        Utc::now(),
    )
    .await
    .unwrap();
    // The customer-wide Turnstile secret of the earlier setup is not editable any more; set it straight in the table.
    sqlx::query("UPDATE mandanten SET turnstile_secret = ? WHERE id = 1")
        .bind(newsletter::encryption::test_key().encrypt("turnstile-geheim"))
        .execute(st.pool())
        .await
        .unwrap();
    let installation = Installation::neu(false, vec![], TrustedProxies::default());
    let o = options(&st, mail.clone(), PUBLIC, installation);
    let mcp = o.mcp.clone();
    let app = router(Options {
        clock: Arc::new(move || *n.lock().unwrap()),
        passkey: Some(rp(PUBLIC)),
        turnstile_url,
        ..o
    });
    Env {
        app,
        st,
        mail,
        now,
        mcp,
    }
}

impl Env {
    fn t(&self) -> DateTime<Utc> {
        *self.now.lock().unwrap()
    }

    fn weiter(&self, d: Duration) {
        *self.now.lock().unwrap() += d;
    }

    async fn send(&self, mut r: Request<Body>) -> Resp {
        r.extensions_mut()
            .insert(ConnectInfo(SocketAddr::from(([192, 0, 2, 1], 40000))));
        let res = self.app.clone().oneshot(r).await.unwrap();
        let status = res.status();
        let bytes = res.into_body().collect().await.unwrap().to_bytes();
        Resp {
            status,
            body: String::from_utf8_lossy(&bytes).into_owned(),
        }
    }

    async fn get(&self, w: Option<&Wer>, uri: &str) -> Resp {
        let mut b = Request::builder().method("GET").uri(uri);
        if let Some(w) = w {
            b = b.header("cookie", format!("nl_verwaltung={}", w.token));
        }
        self.send(b.body(Body::empty()).unwrap()).await
    }

    async fn post(&self, w: Option<&Wer>, uri: &str, v: Value) -> Resp {
        let mut b = Request::builder()
            .method("POST")
            .uri(uri)
            .header("content-type", "application/json")
            .header("origin", PUBLIC)
            .header("x-mail-bestaetigt", "ja");
        if let Some(w) = w {
            b = b
                .header("cookie", format!("nl_verwaltung={}", w.token))
                .header("x-csrf-token", &w.csrf);
        }
        self.send(b.body(Body::from(v.to_string())).unwrap()).await
    }

    /// Signed request like the PHP library.
    async fn signiert(&self, pfad: &str, v: Value) -> Resp {
        let body = v.to_string();
        let zeit = self.t().timestamp();
        let sig = newsletter::website::signature(KEY, zeit, body.as_bytes());
        let r = Request::builder()
            .method("POST")
            .uri(pfad)
            .header("content-type", "application/json")
            .header("x-newsletter-zeit", zeit.to_string())
            .header("x-newsletter-signatur", sig)
            .body(Body::from(body))
            .unwrap();
        self.send(r).await
    }

    async fn vormerken(&self, email: &str, tag: &str) -> Resp {
        self.signiert("/api/website/interesse", form(email, tag))
            .await
    }

    async fn sent(&self) -> Vec<Mail> {
        // Mails leave through a background queue; a loaded runner needs more than a few milliseconds.
        let mut n = usize::MAX;
        for _ in 0..100 {
            let m = self.mail.sent.lock().unwrap().len();
            if m == n {
                break;
            }
            n = m;
            tokio::time::sleep(std::time::Duration::from_millis(400)).await;
        }
        self.mail.sent.lock().unwrap().clone()
    }

    async fn mit_rechten(&self, name: &str, rechte: &[&str]) -> Wer {
        benutzer::create_role(&self.st, name, "", rechte, "web", None, self.t())
            .await
            .unwrap();
        let (id, _) = benutzer::anlegen(
            &self.st,
            &format!("{}@example.test", name.to_lowercase()),
            name,
            &[name],
            None,
            benutzer::link_ttl(),
            self.t(),
        )
        .await
        .unwrap();
        self.sitzung(id).await
    }

    async fn sitzung(&self, id: u64) -> Wer {
        let (token, csrf) = benutzer::sitzung_anlegen(&self.st, id, "192.0.2.1", self.t())
            .await
            .unwrap();
        Wer { id, token, csrf }
    }

    /// Administrator with a freshly confirmed passkey (for the export).
    async fn verwalter(&self) -> Wer {
        let (id, _) = testgeraet::person(
            &self.st,
            &rp(PUBLIC),
            "chef@example.test",
            "Chef",
            &["Verwaltung"],
            self.t(),
        )
        .await;
        self.sitzung(id).await
    }

    async fn tag(&self, w: &Wer, name: &str) -> u64 {
        self.post(Some(w), "/admin/api/tags", json!({"name": name}))
            .await
            .ok()["id"]
            .as_u64()
            .unwrap()
    }

    async fn anmeldung(&self, email: &str) -> String {
        self.st
            .signup(&SignupInput {
                email: email.into(),
                source: "website".into(),
                consent_version: "2026-12".into(),
                ip: "192.0.2.9".into(),
                now: self.t(),
            })
            .await
            .unwrap()
            .expect("Token")
            .0
    }

    async fn zahl(&self, sql: &'static str) -> i64 {
        sqlx::query_scalar(sql)
            .fetch_one(self.st.pool())
            .await
            .unwrap()
    }

    /// Enters through a form with the tag, confirms the newsletter mail if there is one (a tag has no confirmation of
    /// its own; a subscriber gets the tag at once) and returns the entry's link token for leaving the tag.
    async fn eingetragen(&self, email: &str, tag: &str) -> String {
        self.weiter(Duration::minutes(16));
        let before = self.sent().await.len();
        self.vormerken(email, tag).await.ok();
        let sent = self.sent().await;
        if let Some(mail) = sent.get(before..).and_then(|m| {
            m.iter()
                .find(|m| m.to == email && m.body.contains("/confirm?token="))
        }) {
            let t = confirm_token(&mail.body);
            self.post(None, "/api/confirm", json!({"token": t}))
                .await
                .ok();
        }
        let tag = self.st.tag_finden(tag).await.unwrap().id;
        sqlx::query_scalar(
            "SELECT token FROM tag_anmeldungen WHERE tag_id = ? AND email_norm = ? ORDER BY id DESC LIMIT 1",
        )
        .bind(tag)
        .bind(email.to_lowercase())
        .fetch_optional(self.st.pool())
        .await
        .unwrap()
        .unwrap_or_default()
    }

    /// A person who is only noted with the tag, without the newsletter (status „ohne“): as the import, the
    /// assignment by staff and the versions before 0.17 made them. A form signup with a tag no longer does.
    async fn noted_only(&self, email: &str, tag: &str) -> u64 {
        self.eingetragen(email, tag).await;
        for sql in [
            "UPDATE contacts SET status = 'ohne', confirmed_at = NULL, confirm_ip = NULL, unsubscribe_token = NULL WHERE email = ?",
            "UPDATE abos a JOIN contacts c ON c.id = a.contact_id SET a.status = 'ohne', a.confirmed_at = NULL, \
             a.confirm_ip = NULL, a.unsubscribe_token = NULL WHERE c.email = ?",
        ] {
            sqlx::query(sql)
                .bind(email)
                .execute(self.st.pool())
                .await
                .unwrap();
        }
        self.id(email).await
    }

    async fn mcp(&self, user: Option<u64>, werkzeug: &str, args: Value) -> (bool, Value, String) {
        let msg = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call",
                         "params": {"name": werkzeug, "arguments": args}});
        let a = self.mcp.handle_fuer(&msg.to_string(), user).await.unwrap();
        let r = &a["result"];
        (
            r["isError"] == json!(true),
            r["structuredContent"].clone(),
            r["content"][0]["text"].as_str().unwrap_or_default().into(),
        )
    }
}

fn form(email: &str, tag: &str) -> Value {
    json!({"email": email, "einwilligung": true, "website": "", "quelle": "shop-seite",
           "leser_ip": "198.51.100.7", "turnstile": "gut", "tag": tag,
           "einwilligung_version": "v-7", "einwilligung_text": "PLATZHALTER_EINWILLIGUNG"})
}

/// Token from the link `…/confirm?token=…` of the newsletter confirmation mail.
fn confirm_token(body: &str) -> String {
    let rest = body
        .split_once("/confirm?token=")
        .unwrap_or_else(|| panic!("no confirmation link: {body}"))
        .1;
    rest.chars().take(43).collect()
}

/// Token from the link `…/preregistration/<art>?token=…` of the mail.
fn token(body: &str, art: &str) -> String {
    let marke = format!("/preregistration/{art}?token=");
    let rest = body
        .split_once(&marke)
        .unwrap_or_else(|| panic!("kein Link {art}: {body}"))
        .1;
    rest.chars().take(43).collect()
}

#[tokio::test]
async fn migration_laesst_den_status_ohne_zu() {
    let st = store::testdb::fresh().await;
    for sql in [
        "INSERT INTO contacts (mandant_id, email, status, source) VALUES (1, 'a@example.test', 'ohne', 'x')",
        "INSERT INTO abos (contact_id, newsletter_id, status) SELECT c.id, n.id, 'ohne' FROM contacts c JOIN newsletters n ON n.mandant_id = c.mandant_id",
        "INSERT INTO tags (mandant_id, kennung, name) VALUES (1, 'a', 'A')",
    ] {
        sqlx::query(sql).execute(st.pool()).await.unwrap();
    }
}

#[tokio::test]
async fn tags_anlegen_umbenennen_loeschen_mit_protokoll() {
    let e = env().await;
    let w = e.verwalter().await;
    let id = e.tag(&w, "Kartenverkauf für Öffnung").await;
    let l = e.get(Some(&w), "/admin/api/tags").await.ok();
    assert_eq!(
        l[0],
        json!({"id": id, "kennung": "kartenverkauf-fuer-oeffnung", "name": "Kartenverkauf für Öffnung",
               "anzahl": 0})
    );
    let r = e
        .post(
            Some(&w),
            "/admin/api/tags",
            json!({"name": "kartenverkauf für öffnung"}),
        )
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{}", r.body);
    assert_eq!(r.json()["fehler"], "Diesen Tag gibt es schon.");
    assert_eq!(r.json()["feld"], "name");
    let r = e
        .post(Some(&w), "/admin/api/tags", json!({"name": "  "}))
        .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.body);
    let r = e
        .post(
            Some(&w),
            "/admin/api/tags",
            json!({"name": "B", "kennung": "Nicht Gut"}),
        )
        .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.body);
    // The same derived slug gets a number.
    e.tag(&w, "Kartenverkauf fuer Oeffnung").await;
    assert_eq!(
        e.zahl("SELECT COUNT(*) FROM tags WHERE kennung = 'kartenverkauf-fuer-oeffnung-2'")
            .await,
        1
    );

    // The mail text moved to the page "Mails an Leser" (cards DD603CB1, 336C5489).
    let r = e
        .post(
            Some(&w),
            &format!("/admin/api/tags/{id}"),
            json!({"name": "Karten", "mail_betreff": "Ihr Eintrag {{tag}}"}),
        )
        .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.body);
    assert!(
        r.json()["fehler"]
            .as_str()
            .unwrap()
            .contains("Mails an Leser")
    );
    e.post(
        Some(&w),
        &format!("/admin/api/tags/{id}"),
        json!({"name": "Karten", "mail_betreff": null, "mail_text": ""}),
    )
    .await
    .ok();
    let l = e.get(Some(&w), "/admin/api/tags").await.ok();
    let t = l
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["id"] == id)
        .unwrap()
        .clone();
    assert_eq!(t["name"], "Karten");
    assert_eq!(
        t["kennung"], "kartenverkauf-fuer-oeffnung",
        "Kennung bleibt"
    );

    e.eingetragen("leser@example.test", "kartenverkauf-fuer-oeffnung")
        .await;
    // The mail asks for the newsletter, the tag has no mail of its own.
    let subjects: Vec<String> = e.sent().await.iter().map(|m| m.subject.clone()).collect();
    assert!(
        subjects.contains(&"Bitte bestätigen Sie Ihre Newsletter-Anmeldung".to_string()),
        "{subjects:?}"
    );
    assert!(
        subjects.iter().all(|s| !s.contains("Karten")),
        "{subjects:?}"
    );
    e.post(Some(&w), &format!("/admin/api/tags/{id}/delete"), json!({}))
        .await
        .ok();
    assert_eq!(e.zahl("SELECT COUNT(*) FROM contact_tags").await, 0);
    assert_eq!(e.zahl("SELECT COUNT(*) FROM contacts").await, 1);
    assert_eq!(
        e.zahl("SELECT COUNT(*) FROM tag_anmeldungen WHERE tag_id IS NULL AND tag_name = 'Karten' AND confirmed_at IS NOT NULL")
            .await,
        1,
        "Nachweis bleibt"
    );
    for a in ["tag.anlegen", "tag.aendern", "tag.loeschen"] {
        let n: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM audit_log WHERE action = ?")
            .bind(a)
            .fetch_one(e.st.pool())
            .await
            .unwrap();
        assert!(n > 0, "{a} fehlt im Protokoll");
    }
    assert_eq!(
        e.vormerken("x@example.test", "kartenverkauf-fuer-oeffnung")
            .await
            .status,
        StatusCode::NOT_FOUND
    );
}

#[tokio::test]
async fn schnittstelle_prueft_tag_version_und_trennt_von_der_anmeldung() {
    let e = env().await;
    let w = e.verwalter().await;
    e.tag(&w, "Kartenverkauf").await;
    for (feld, wert, status) in [
        ("einwilligung_version", json!(""), 422),
        ("einwilligung_version", json!("x".repeat(65)), 422),
        ("einwilligung_text", json!("x".repeat(1001)), 422),
        ("einwilligung", json!(false), 422),
        ("email", json!("kaputt"), 422),
        ("turnstile", json!("schlecht"), 422),
        ("tag", json!("gibt-es-nicht"), 404),
    ] {
        let mut f = form("a@example.test", "kartenverkauf");
        f[feld] = wert;
        let r = e.signiert("/api/website/interesse", f).await;
        assert_eq!(r.status.as_u16(), status, "{feld}: {}", r.body);
    }
    // The message can end up with the reader: no developer sentence, and about pre-registering instead of signing up.
    let spaeter =
        "Das Vormerken ist gerade nicht möglich. Bitte versuchen Sie es später noch einmal.";
    for (feld, wert, status) in [
        ("einwilligung_version", json!(""), 422),
        ("einwilligung_text", json!("x".repeat(1001)), 422),
        ("turnstile", json!("kaputt"), 503),
    ] {
        let mut f = form("a@example.test", "kartenverkauf");
        f[feld] = wert;
        let r = e.signiert("/api/website/interesse", f).await;
        assert_eq!(r.status.as_u16(), status, "{feld}: {}", r.body);
        assert_eq!(r.json()["fehler"], spaeter, "{feld}");
        if status == 422 {
            assert_eq!(r.json()["feld"], feld);
        }
    }
    let r = e
        .post(
            None,
            "/api/website/interesse",
            form("a@example.test", "kartenverkauf"),
        )
        .await;
    assert_eq!(
        r.status,
        StatusCode::UNAUTHORIZED,
        "ohne Signatur: {}",
        r.body
    );
    // A signed pre-registration is never replayed as a newsletter signup.
    let r = e
        .signiert(
            "/api/website/anmelden",
            form("a@example.test", "kartenverkauf"),
        )
        .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST, "{}", r.body);
    let mut bot = form("bot@example.test", "kartenverkauf");
    bot["website"] = json!("http://spam.example.test");
    e.signiert("/api/website/interesse", bot).await.ok();
    assert_eq!(e.sent().await.len(), 0);
    assert_eq!(e.zahl("SELECT COUNT(*) FROM contacts").await, 0);
    assert_eq!(e.zahl("SELECT COUNT(*) FROM tag_anmeldungen").await, 0);

    assert_eq!(
        e.vormerken("a@example.test", "kartenverkauf").await.ok(),
        json!({"ergebnis": "danke"})
    );
    let m = e.sent().await;
    assert_eq!(m.len(), 1);
    assert_eq!(m[0].to, "a@example.test");
    // The one mail asks for the newsletter; the tag has none of its own.
    assert_eq!(
        m[0].subject,
        "Bitte bestätigen Sie Ihre Newsletter-Anmeldung"
    );
    assert!(!m[0].body.contains("/preregistration/"), "{}", m[0].body);
    let t = confirm_token(&m[0].body);
    assert_eq!(
        e.zahl("SELECT COUNT(*) FROM tag_anmeldungen WHERE einwilligung_version = 'v-7' AND einwilligung_text = 'PLATZHALTER_EINWILLIGUNG' AND quelle = 'shop-seite' AND signup_ip = '198.51.100.7' AND confirmed_at IS NULL AND offen = 1")
            .await,
        1
    );
    assert_eq!(
        e.zahl("SELECT COUNT(*) FROM contact_tags").await,
        0,
        "the tag waits for the newsletter click"
    );

    // Minimum gap: no second mail; afterwards token and wording are renewed.
    e.vormerken("A@example.test", "kartenverkauf").await.ok();
    assert_eq!(e.sent().await.len(), 1);
    e.weiter(Duration::minutes(16));
    let mut f = form("a@example.test", "kartenverkauf");
    f["einwilligung_version"] = json!("v-8");
    e.signiert("/api/website/interesse", f).await.ok();
    let m = e.sent().await;
    assert_eq!(m.len(), 2);
    let neu = confirm_token(&m[1].body);
    assert_ne!(neu, t);
    assert_eq!(e.zahl("SELECT COUNT(*) FROM tag_anmeldungen").await, 1);
    assert_eq!(
        e.zahl("SELECT COUNT(*) FROM tag_anmeldungen WHERE einwilligung_version = 'v-8'")
            .await,
        1,
        "the open request carries the new wording"
    );
    let alt = e.post(None, "/api/confirm", json!({"token": t})).await;
    assert_eq!(alt.status, StatusCode::NOT_FOUND, "{}", alt.body);
    e.post(None, "/api/confirm", json!({"token": neu}))
        .await
        .ok();
    assert_eq!(e.zahl("SELECT COUNT(*) FROM contact_tags").await, 1);
}

#[tokio::test]
async fn bestaetigen_je_status_und_doppelklick_und_ablauf() {
    let e = env().await;
    let w = e.verwalter().await;
    e.tag(&w, "Kartenverkauf").await;
    let kontakt = |email: &'static str| {
        let st = e.st.clone();
        async move { st.contact_by_email(email).await.unwrap() }
    };
    // create subscribed, pending, unsubscribed, cleaned
    for x in ["sub", "weg", "kaputt"] {
        let t = e.anmeldung(&format!("{x}@example.test")).await;
        e.st.confirm(&t, e.t(), "192.0.2.1").await.unwrap();
    }
    let weg = kontakt("weg@example.test").await;
    e.st.unsubscribe(weg.unsubscribe_token.as_deref().unwrap(), e.t())
        .await
        .unwrap();
    sqlx::query("UPDATE contacts SET status = 'cleaned' WHERE email = 'kaputt@example.test'")
        .execute(e.st.pool())
        .await
        .unwrap();

    // Who confirmed the newsletter already gets the tag at once, without a mail (one confirmation per newsletter).
    e.weiter(Duration::minutes(16));
    e.vormerken("sub@example.test", "kartenverkauf").await.ok();
    let sent = e.sent().await;
    assert!(
        sent.iter()
            .all(|m| !m.body.contains("/preregistration/confirm")),
        "no confirmation mail for a confirmed address"
    );
    assert_eq!(
        e.zahl("SELECT COUNT(*) FROM contact_tags ct JOIN contacts c ON c.id = ct.contact_id WHERE c.email = 'sub@example.test'")
            .await,
        1
    );

    // A newsletter confirmation is already out: the tag waits for the same click and sends no mail of its own.
    let wartet = e.anmeldung("wartet@example.test").await;
    let mails = e.sent().await.len();
    e.vormerken("wartet@example.test", "kartenverkauf")
        .await
        .ok();
    assert_eq!(
        e.sent().await.len(),
        mails,
        "no second mail while one is out"
    );
    e.st.confirm(&wartet, e.t(), "192.0.2.1").await.unwrap();
    assert_eq!(
        e.zahl("SELECT COUNT(*) FROM contact_tags ct JOIN contacts c ON c.id = ct.contact_id WHERE c.email = 'wartet@example.test'")
            .await,
        1
    );
    e.weiter(Duration::minutes(16));

    for x in ["weg", "kaputt", "neu"] {
        let email = format!("{x}@example.test");
        e.weiter(Duration::minutes(16));
        let before = e.sent().await.len();
        e.vormerken(&email, "kartenverkauf").await.ok();
        let mails = e.sent().await;
        let own: Vec<&Mail> = mails[before..].iter().filter(|m| m.to == email).collect();
        // One mail, the newsletter's: the click confirms the newsletter and sets the tag.
        assert_eq!(own.len(), 1, "{x}");
        assert!(
            !own[0].body.contains("/preregistration/"),
            "{x}: {}",
            own[0].body
        );
        let t = confirm_token(&own[0].body);
        assert_eq!(
            e.zahl("SELECT COUNT(*) FROM contact_tags WHERE herkunft = 'x'")
                .await,
            0
        );
        e.post(None, "/api/confirm", json!({"token": t})).await.ok();
        let again = e.post(None, "/api/confirm", json!({"token": t})).await;
        // a click works once; a second opening only says so (card 8C22F95F)
        assert_eq!(again.status, StatusCode::OK, "{x}");
        assert!(
            again.body.contains("schon-bestaetigt"),
            "{x}: {}",
            again.body
        );
        let after = e.st.contact_by_email(&email).await.unwrap();
        assert_eq!(after.status, "subscribed", "{x}");
        assert!(after.unsubscribe_token.is_some(), "leaving must work");
        if x == "neu" {
            assert_eq!(after.source, "shop-seite");
            assert_eq!(after.signup_ip.as_deref(), Some("198.51.100.7"));
            assert!(after.signup_at.is_some() && after.confirmed_at.is_some());
        }
    }
    assert_eq!(e.zahl("SELECT COUNT(*) FROM contacts").await, 5);
    assert_eq!(
        e.zahl("SELECT COUNT(*) FROM contact_tags WHERE herkunft = 'formular'")
            .await,
        5
    );
    assert_eq!(
        e.zahl("SELECT COUNT(*) FROM abos WHERE status = 'ohne'")
            .await,
        0,
        "ein Tag-Formular meldet beim Newsletter an"
    );
    // Whoever already has the tag with proof gets no confirmation any more, only the info that they are already signed
    // up.
    let n = e.sent().await.len();
    e.weiter(Duration::minutes(16));
    e.vormerken("neu@example.test", "kartenverkauf").await.ok();
    let sent = e.sent().await;
    assert_eq!(sent.len(), n + 1);
    assert!(
        sent.last()
            .unwrap()
            .body
            .contains("Sie sind bereits angemeldet")
    );
    assert!(
        !sent
            .last()
            .unwrap()
            .body
            .contains("/preregistration/confirm")
    );

    // Expired: 410, and the open row disappears 30 days later.
    e.vormerken("spaet@example.test", "kartenverkauf")
        .await
        .ok();
    let t = confirm_token(&e.sent().await.last().unwrap().body);
    e.weiter(Duration::days(8));
    let r = e.post(None, "/api/confirm", json!({"token": t})).await;
    assert_eq!(r.status, StatusCode::GONE, "{}", r.body);
    assert_eq!(e.zahl("SELECT COUNT(*) FROM contact_tags").await, 5);
    e.weiter(Duration::days(30));
    e.vormerken("andere@example.test", "kartenverkauf")
        .await
        .ok();
    assert_eq!(
        e.zahl("SELECT COUNT(*) FROM tag_anmeldungen WHERE email = 'spaet@example.test'")
            .await,
        0
    );
}

#[tokio::test]
async fn handgesetzter_tag_widerruf_und_newsletter_bleiben_getrennt() {
    let e = env().await;
    let w = e.verwalter().await;
    let tag = e.tag(&w, "Kartenverkauf").await;
    let t = e.anmeldung("sub@example.test").await;
    let c = e.st.confirm(&t, e.t(), "192.0.2.1").await.unwrap();
    e.legacy_hand_tag(c.id, tag).await;
    let d = e
        .get(Some(&w), &format!("/admin/api/recipients/{}", c.id))
        .await
        .ok();
    assert_eq!(d["tags"][0]["herkunft"], "verwaltung");
    assert_eq!(d["tags"][0]["name"], "Kartenverkauf");
    assert_eq!(d["vormerkungen"], json!([]));
    // Set by hand, no proof: the address is subscribed, so the entry needs no confirmation; the
    // form writes the proof, and an info mail says that they are already signed up.
    e.weiter(Duration::minutes(16));
    e.vormerken("sub@example.test", "kartenverkauf").await.ok();
    let sent = e.sent().await;
    assert!(
        sent.last()
            .unwrap()
            .body
            .contains("Sie sind bereits angemeldet")
    );
    let token: String =
        sqlx::query_scalar("SELECT token FROM tag_anmeldungen WHERE contact_id = ?")
            .bind(c.id)
            .fetch_one(e.st.pool())
            .await
            .unwrap();
    let d = e
        .get(Some(&w), &format!("/admin/api/recipients/{}", c.id))
        .await
        .ok();
    assert_eq!(d["tags"].as_array().unwrap().len(), 1, "{d}");
    let v = &d["vormerkungen"][0];
    assert_eq!(v["tag_name"], "Kartenverkauf");
    assert_eq!(v["einwilligung_version"], "v-7");
    assert_eq!(v["einwilligung_text"], "PLATZHALTER_EINWILLIGUNG");
    assert_eq!(v["quelle"], "shop-seite");
    assert!(
        v["signup_at"].is_string() && v["confirmed_at"].is_null() && v["widerrufen_at"].is_null()
    );
    assert_eq!(v["ohne_bestaetigung"], json!(true));

    // Withdrawal does not change the newsletter state.
    let vorher = e.st.contact_by_email("sub@example.test").await.unwrap();
    assert_eq!(
        e.get(
            None,
            &format!("/api/preregistration/unsubscribe?token={token}")
        )
        .await
        .ok()["tag"],
        "Kartenverkauf"
    );
    for _ in 0..2 {
        assert_eq!(
            e.post(
                None,
                "/api/preregistration/unsubscribe",
                json!({"token": token})
            )
            .await
            .ok()["ergebnis"],
            "ausgetragen"
        );
    }
    assert_eq!(e.zahl("SELECT COUNT(*) FROM contact_tags").await, 0);
    assert_eq!(
        e.zahl("SELECT COUNT(*) FROM tag_anmeldungen WHERE widerrufen_at IS NOT NULL")
            .await,
        1
    );
    assert_eq!(
        e.st.contact_by_email("sub@example.test").await.unwrap(),
        vorher
    );
    // The old confirm link does not set the tag again.
    let r = e
        .post(
            None,
            "/api/preregistration/confirm",
            json!({"token": token}),
        )
        .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND, "{}", r.body);
    assert_eq!(e.zahl("SELECT COUNT(*) FROM contact_tags").await, 0);
    let r = e
        .post(
            None,
            "/api/preregistration/unsubscribe",
            json!({"token": "falsch"}),
        )
        .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
    // Opting out before confirming takes back the open request.
    e.weiter(Duration::minutes(16));
    e.vormerken("offen@example.test", "kartenverkauf")
        .await
        .ok();
    // The mail is the newsletter's; the link to leave the tag is the entry's own token (it is in the stored entry).
    let news = confirm_token(&e.sent().await.last().unwrap().body);
    let t: String = sqlx::query_scalar(
        "SELECT token FROM tag_anmeldungen WHERE email_norm = 'offen@example.test' AND offen = 1",
    )
    .fetch_one(e.st.pool())
    .await
    .unwrap();
    e.post(
        None,
        "/api/preregistration/unsubscribe",
        json!({"token": t}),
    )
    .await
    .ok();
    // The newsletter click then confirms only the newsletter, the tag stays off.
    e.post(None, "/api/confirm", json!({"token": news}))
        .await
        .ok();
    assert_eq!(e.zahl("SELECT COUNT(*) FROM contact_tags").await, 0);
}

#[tokio::test]
async fn status_ohne_im_bestand() {
    let e = env().await;
    let w = e.verwalter().await;
    e.tag(&w, "Kartenverkauf").await;
    e.noted_only("nur@example.test", "kartenverkauf").await;
    let c = e.st.contact_by_email("nur@example.test").await.unwrap();
    assert_eq!(c.status, "ohne");

    // Sending: subscribers only.
    let v =
        e.st.create_campaign("Betreff", "Text", None, e.t())
            .await
            .unwrap();
    assert_eq!(e.st.count_empfaenger(v).await.unwrap(), 0);
    // Unsubscribe link: no mail.
    let n = e.sent().await.len();
    e.post(
        None,
        "/api/unsubscribe-link",
        json!({"email": "nur@example.test"}),
    )
    .await
    .ok();
    assert_eq!(e.sent().await.len(), n);
    // Change address: rejected with its own sentence.
    let r = e
        .post(
            Some(&w),
            &format!("/admin/api/recipients/{}/address", c.id),
            json!({"email": "neu@example.test"}),
        )
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{}", r.body);
    assert_eq!(
        r.json()["fehler"],
        "Für diese Adresse gilt „kein Newsletter“. Die Person kann sich mit der neuen Adresse selbst vormerken."
    );
    // The assistant gets the same sentence, with the word of the recipient list (card A4AC80AD).
    let (err, _, text) = e
        .mcp(
            Some(w.id),
            "contact_change_address",
            json!({"email": "nur@example.test", "new_email": "neu@example.test"}),
        )
        .await;
    assert!(err, "{text}");
    assert!(text.contains("„kein Newsletter“"), "{text}");
    // „Abmelden“ by staff: there is no subscription.
    let r = e
        .post(
            Some(&w),
            &format!("/admin/api/recipients/{}/unsubscribe", c.id),
            json!({}),
        )
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{}", r.body);
    assert_eq!(
        r.json()["fehler"],
        "Für diese Adresse gilt „kein Newsletter“, es gibt nichts abzumelden."
    );
    // Add a recipient: confirmation mail, no second row.
    e.weiter(Duration::minutes(16));
    let r = e
        .post(
            Some(&w),
            "/admin/api/recipients",
            json!({"email": "nur@example.test"}),
        )
        .await
        .ok();
    assert_eq!(r["bestaetigung_gesendet"], true);
    assert_eq!(e.zahl("SELECT COUNT(*) FROM contacts").await, 1);
    // Newsletter signup: normal double opt-in, tags stay.
    e.weiter(Duration::minutes(16));
    let t = e.anmeldung("nur@example.test").await;
    let c = e.st.confirm(&t, e.t(), "192.0.2.1").await.unwrap();
    assert_eq!(c.status, "subscribed");
    assert!(c.unsubscribe_token.is_some());
    assert_eq!(e.zahl("SELECT COUNT(*) FROM contact_tags").await, 1);
    assert_eq!(e.st.count_empfaenger(v).await.unwrap(), 1);
}

#[tokio::test]
async fn import_behandelt_ohne_wie_noch_nicht_angemeldet() {
    let e = env().await;
    let w = e.verwalter().await;
    e.tag(&w, "Kartenverkauf").await;
    e.eingetragen("an@example.test", "kartenverkauf").await;
    e.eingetragen("ab@example.test", "kartenverkauf").await;
    let datei = |art: &str, name: &str, email: &str| {
        json!({"art": art, "name": name, "inhalt": format!(
            "Email Address,OPTIN_TIME,OPTIN_IP,CONFIRM_TIME,CONFIRM_IP\n{email},2024-01-02 03:04:05,192.0.2.1,2024-01-02 03:10:00,192.0.2.2\n")})
    };
    let w = e.sitzung(w.id).await; // the import demands a fresh confirmation
    let r = e
        .post(
            Some(&w),
            "/admin/api/import",
            json!({"dateien": [datei("angemeldet", "subscribed.csv", "an@example.test"),
                               datei("abgemeldet", "unsubscribed.csv", "ab@example.test")],
                   "ausfuehren": true}),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    assert_eq!(
        e.st.contact_by_email("an@example.test")
            .await
            .unwrap()
            .status,
        "subscribed"
    );
    assert_eq!(
        e.st.contact_by_email("ab@example.test")
            .await
            .unwrap()
            .status,
        "unsubscribed"
    );
    assert_eq!(e.zahl("SELECT COUNT(*) FROM contacts").await, 2);
    assert_eq!(e.zahl("SELECT COUNT(*) FROM contact_tags").await, 2);
}

#[tokio::test]
async fn liste_filtert_nach_tag_und_status_und_export_hat_spalten() {
    let e = env().await;
    let w = e.verwalter().await;
    let karten = e.tag(&w, "Kartenverkauf").await;
    let b = e.tag(&w, "=Beta").await;
    e.eingetragen("nur@example.test", "kartenverkauf").await;
    let t = e.anmeldung("sub@example.test").await;
    let sub = e.st.confirm(&t, e.t(), "192.0.2.1").await.unwrap();
    e.legacy_hand_tag(sub.id, b).await;

    let l = e
        .get(Some(&w), &format!("/admin/api/recipients?tag={karten}"))
        .await
        .ok();
    assert_eq!(l["gesamt"], 1);
    assert_eq!(l["empfaenger"][0]["email"], "nur@example.test");
    assert_eq!(l["empfaenger"][0]["status"], "subscribed");
    assert_eq!(
        l["empfaenger"][0]["tags"],
        json!([
            {"id": null, "name": "Newsletter", "newsletter": true, "state": "active", "without_confirmation": false},
            {"id": karten, "name": "Kartenverkauf", "newsletter": false, "state": "active"}
        ])
    );
    let l = e
        .get(
            Some(&w),
            &format!("/admin/api/recipients?status=subscribed&tag={karten}"),
        )
        .await
        .ok();
    assert_eq!(l["gesamt"], 1);
    let l = e.get(Some(&w), "/admin/api/tags").await.ok();
    assert!(
        l.as_array().unwrap().iter().all(|t| t["anzahl"] == 1),
        "{l}"
    );

    let w = e.sitzung(w.id).await; // the export demands a fresh confirmation
    let csv = e.get(Some(&w), "/admin/api/recipients.csv").await;
    assert_eq!(csv.status, StatusCode::OK, "{}", csv.body);
    let mut z = csv.body.lines();
    assert_eq!(
        z.next().unwrap(),
        "email;status;unzustellbar;herkunft;angemeldet_am;bestaetigt_am;abgemeldet_am;tags"
    );
    assert!(
        z.next().unwrap().ends_with(";Kartenverkauf"),
        "{}",
        csv.body
    );
    assert!(
        z.next().unwrap().ends_with(";'=Beta"),
        "Formelschutz: {}",
        csv.body
    );
    let csv = e
        .get(
            Some(&w),
            &format!("/admin/api/recipients.csv?tag={karten}&status=subscribed"),
        )
        .await;
    assert_eq!(
        csv.body.lines().next().unwrap(),
        "email;status;unzustellbar;herkunft;angemeldet_am;bestaetigt_am;abgemeldet_am;tags;tag_seit"
    );
    assert_eq!(csv.body.lines().count(), 2);
    assert!(
        csv.body
            .lines()
            .nth(1)
            .unwrap()
            .contains(";Kartenverkauf;2026-12-17 "),
        "{}",
        csv.body
    );
}

#[tokio::test]
async fn rechte_und_kundentrennung_mit_gegenprobe() {
    let e = env().await;
    let w = e.verwalter().await;
    let tag = e.tag(&w, "Kartenverkauf").await;
    e.eingetragen("nur@example.test", "kartenverkauf").await;
    let c = e.st.contact_by_email("nur@example.test").await.unwrap();
    let setzen = format!("/admin/api/recipients/{}/tags", c.id);
    let an = json!({"tag_id": tag, "aktiv": false});

    let leser = e.mit_rechten("Leser", &["kontakte.lesen"]).await;
    e.get(Some(&leser), "/admin/api/tags").await.ok();
    for (url, v) in [
        ("/admin/api/tags".to_string(), json!({"name": "X"})),
        (format!("/admin/api/tags/{tag}"), json!({"name": "X"})),
        (format!("/admin/api/tags/{tag}/delete"), json!({})),
        (setzen.clone(), an.clone()),
    ] {
        let r = e.post(Some(&leser), &url, v).await;
        assert_eq!(r.status, StatusCode::FORBIDDEN, "{url}: {}", r.body);
    }
    let fremd = e.mit_rechten("Ohne", &["versand.lesen"]).await;
    assert_eq!(
        e.get(Some(&fremd), "/admin/api/tags").await.status,
        StatusCode::FORBIDDEN
    );
    let pflege = e
        .mit_rechten("Pflege", &["kontakte.lesen", "kontakte.aendern"])
        .await;
    e.post(Some(&pflege), &setzen, an.clone()).await.ok();

    // Other customer: does not see the tag and can neither change nor set it.
    let zwei = newsletter::customer::create(&e.st, "Zweitpraxis", None, e.t())
        .await
        .unwrap();
    let st2 = e.st.fuer(zwei);
    benutzer::create_role(
        &st2,
        "Zwei",
        "",
        &["kontakte.lesen", "kontakte.aendern", "newsletter.verwalten"],
        "web",
        None,
        e.t(),
    )
    .await
    .unwrap();
    let (id2, _) = benutzer::anlegen(
        &st2,
        "zwei@example.test",
        "Zwei",
        &["Zwei"],
        None,
        benutzer::link_ttl(),
        e.t(),
    )
    .await
    .unwrap();
    let w2 = e.sitzung(id2).await;
    assert_eq!(e.get(Some(&w2), "/admin/api/tags").await.ok(), json!([]));
    for (url, v) in [
        (format!("/admin/api/tags/{tag}"), json!({"name": "X"})),
        (format!("/admin/api/tags/{tag}/delete"), json!({})),
        (setzen.clone(), an.clone()),
    ] {
        let r = e.post(Some(&w2), &url, v).await;
        assert_eq!(r.status, StatusCode::NOT_FOUND, "{url}: {}", r.body);
    }
    let l = e
        .get(Some(&w2), &format!("/admin/api/recipients?tag={tag}"))
        .await
        .ok();
    assert_eq!(l["gesamt"], 0);
    assert_eq!(e.zahl("SELECT COUNT(*) FROM tags").await, 1);
    assert!(MANDANT != zwei);
}

#[tokio::test]
async fn mcp_werkzeuge_mit_rechten() {
    let e = env().await;
    let w = e.verwalter().await;
    let t = e.anmeldung("sub@example.test").await;
    e.st.confirm(&t, e.t(), "192.0.2.1").await.unwrap();

    let (err, d, text) = e
        .mcp(None, "tag_speichern", json!({"name": "Kartenverkauf"}))
        .await;
    assert!(!err, "{text}");
    assert_eq!(d["kennung"], "kartenverkauf");
    // One thing, one word: the slug is never called „Name“ (acceptance f-b4957a03, finding 1).
    assert_eq!(
        text,
        "Tag „Kartenverkauf“ gespeichert. Kennung: kartenverkauf."
    );
    let liste = e
        .mcp
        .handle(&json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"}).to_string())
        .await
        .unwrap()
        .to_string();
    for anders in ["Website-Name", "Namen für die Website"] {
        assert!(!liste.contains(anders), "{anders}: {liste}");
    }
    let (err, _, text) = e
        .mcp(
            None,
            "tag_speichern",
            json!({"tag": "kartenverkauf", "name": "Karten"}),
        )
        .await;
    assert!(!err, "{text}");
    let (err, _, text) = e
        .mcp(
            None,
            "tag_setzen",
            json!({"email": "sub@example.test", "tag": "Karten", "aktiv": true, "confirmation": "none"}),
        )
        .await;
    assert!(!err, "{text}");
    assert_eq!(
        e.zahl("SELECT COUNT(*) FROM contact_tags WHERE herkunft = 'unconfirmed'")
            .await,
        1
    );
    let (err, _, _) = e
        .mcp(
            None,
            "tag_setzen",
            json!({"email": "fremd@example.test", "tag": "kartenverkauf", "aktiv": true}),
        )
        .await;
    assert!(err, "legt nie Adressen an");
    assert_eq!(e.zahl("SELECT COUNT(*) FROM contacts").await, 1);
    let (_, d, _) = e.mcp(None, "tags", json!({})).await;
    assert_eq!(
        d["tags"][0],
        json!({"id": 1, "name": "Karten", "kennung": "kartenverkauf", "anzahl": 1})
    );
    let (_, d, _) = e
        .mcp(None, "interessenten", json!({"tag": "kartenverkauf"}))
        .await;
    assert_eq!(d["anzahl"], 1);
    let (_, d, _) = e
        .mcp(
            None,
            "interessenten",
            json!({"tag": "kartenverkauf", "format": "liste"}),
        )
        .await;
    assert_eq!(d["interessenten"][0]["email"], "sub@example.test");
    let (_, d, _) = e
        .mcp(
            None,
            "interessenten",
            json!({"tag": "kartenverkauf", "format": "csv"}),
        )
        .await;
    assert!(
        d["csv"]
            .as_str()
            .unwrap()
            .contains("sub@example.test;subscribed;"),
        "{d}"
    );

    // Rights: reading alone is enough neither for changing nor for the export.
    let leser = e
        .mit_rechten("Assi", &["assistent.lesen", "kontakte.lesen"])
        .await;
    let (err, _, text) = e.mcp(Some(leser.id), "tags", json!({})).await;
    assert!(!err, "{text}");
    for (werkzeug, args) in [
        ("tag_speichern", json!({"name": "X"})),
        (
            "tag_setzen",
            json!({"email": "sub@example.test", "tag": "kartenverkauf", "aktiv": false}),
        ),
        (
            "tag_loeschen",
            json!({"tag": "kartenverkauf", "bestaetigt": true}),
        ),
        (
            "interessenten",
            json!({"tag": "kartenverkauf", "format": "csv"}),
        ),
    ] {
        let (err, _, text) = e.mcp(Some(leser.id), werkzeug, args).await;
        assert!(err, "{werkzeug}: {text}");
    }
    let ohne_kontakte = e.mit_rechten("Nur", &["assistent.lesen"]).await;
    let (err, _, _) = e.mcp(Some(ohne_kontakte.id), "tags", json!({})).await;
    assert!(err);
    let (err, _, text) = e.mcp(Some(w.id), "tags", json!({})).await;
    assert!(!err, "{text}");

    let (err, d, text) = e
        .mcp(None, "tag_loeschen", json!({"tag": "kartenverkauf"}))
        .await;
    assert!(!err, "{text}");
    assert_eq!(d["anzahl"], 1);
    assert_eq!(
        e.zahl("SELECT COUNT(*) FROM tags").await,
        1,
        "nur Rückfrage"
    );
    let (err, _, text) = e
        .mcp(
            None,
            "tag_loeschen",
            json!({"tag": "kartenverkauf", "bestaetigt": true}),
        )
        .await;
    assert!(!err, "{text}");
    assert_eq!(e.zahl("SELECT COUNT(*) FROM tags").await, 0);
}

#[tokio::test]
async fn seiten_der_mail_links_gibt_es_je_kunde() {
    let e = env().await;
    for uri in ["/preregistration/confirm", "/preregistration/unsubscribe"] {
        let r = e.get(None, uri).await;
        assert_eq!(r.status, StatusCode::OK, "{uri}");
    }
    let r = e
        .get(None, "/c/gibt-es-nicht/preregistration/unsubscribe")
        .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
}

// --------------------------------------------------------------- Confirmation mail can be switched off (card 07198739)

async fn mail_aus_newsletter(e: &Env, w: &Wer) {
    e.post(
        Some(w),
        "/admin/api/settings",
        json!({"bestaetigungsmail": false}),
    )
    .await
    .ok();
}

fn anmeldeform(email: &str) -> Value {
    json!({"email": email, "einwilligung": true, "website": "", "quelle": "shop-seite",
           "leser_ip": "198.51.100.7", "turnstile": "gut"})
}

#[tokio::test]
async fn bestaetigungsmail_ist_vorgabe_an_und_bleibt_gespeichert() {
    let e = env().await;
    let w = e.verwalter().await;
    let lesen =
        || async { e.get(Some(&w), "/admin/api/settings").await.ok()["bestaetigungsmail"].clone() };
    assert_eq!(lesen().await, json!(true));
    mail_aus_newsletter(&e, &w).await;
    assert_eq!(lesen().await, json!(false));
    // A save without the field leaves the switch as it is.
    e.post(Some(&w), "/admin/api/settings", json!({"thema": "Termine"}))
        .await
        .ok();
    assert_eq!(lesen().await, json!(false));

    assert_eq!(
        e.zahl("SELECT COUNT(*) FROM audit_log WHERE details LIKE '%Bestätigungs-Mail aus%'")
            .await,
        1
    );
}

/// Card 0192E472: a tag never decides about the confirmation mail; only the newsletter and each form do.
#[tokio::test]
async fn a_tag_has_no_confirmation_switch_of_its_own() {
    let e = env().await;
    let w = e.verwalter().await;
    let id = e.tag(&w, "Kurs").await;
    // An old client that still sends the switch changes nothing.
    e.post(
        Some(&w),
        &format!("/admin/api/tags/{id}"),
        json!({"name": "Kurs", "bestaetigungsmail": false}),
    )
    .await
    .ok();
    let l = e.get(Some(&w), "/admin/api/tags").await.ok();
    assert!(l[0].get("bestaetigungsmail").is_none(), "{l}");
    assert_eq!(
        e.vormerken("new@example.test", "kurs").await.ok(),
        json!({"ergebnis": "danke"})
    );
    assert_eq!(e.sent().await.len(), 1, "an unknown address still confirms");
    let (_, d, text) = e.mcp(None, "tags", json!({})).await;
    assert!(d["tags"][0].get("bestaetigungsmail").is_none(), "{text}");
    assert!(!text.contains("Bestätigungs-Mail"), "{text}");

    // A form without confirmation mail decides for itself: subscriber and tag at once, with proof.
    let (_, form_id) = new_way(
        &e,
        &w,
        json!({"name": "Footer", "tag_id": id, "integration": "php", "publish": true,
               "confirmation_mail": false, "turnstile": true,
               "turnstile_site_key": "0x4AAAA-beispiel", "turnstile_secret_key": "turnstile-geheim"}),
    )
    .await;
    let r = e
        .signiert(
            "/api/website/forms",
            json!({"form_id": form_id, "reader_ip": "198.51.100.8",
                   "email": "now@example.test", "consent": true, "turnstile": "gut"}),
        )
        .await;
    assert_eq!(r.ok()["immediate"], true);
    assert_eq!(e.sent().await.len(), 1);
    assert_eq!(e.zahl("SELECT COUNT(*) FROM contact_tags").await, 1);
    assert_eq!(
        e.zahl("SELECT COUNT(*) FROM tag_anmeldungen WHERE ohne_bestaetigung = 1 AND contact_id IS NOT NULL")
            .await,
        1
    );
}

/// Forms saved before they had their own switch keep what their tag said.
#[tokio::test]
async fn a_form_without_own_switch_keeps_what_its_tag_said() {
    let e = env().await;
    let w = e.verwalter().await;
    let id = e.tag(&w, "Kurs").await;
    new_way(&e, &w, json!({"name": "Old", "tag_id": id})).await;
    for sql in [
        "UPDATE optin_ways SET confirmation_mail = NULL",
        "UPDATE tags SET bestaetigungsmail = 0",
    ] {
        sqlx::query(sql).execute(e.st.pool()).await.unwrap();
    }
    sqlx::raw_sql(include_str!(
        "../migrations/0076_tag_confirmation_to_forms.sql"
    ))
    .execute(e.st.pool())
    .await
    .unwrap();
    let l = e.get(Some(&w), "/admin/api/ways").await.ok();
    assert_eq!(l[0]["confirmation_mail"], json!(false), "{l}");
}

#[tokio::test]
async fn anmeldung_ohne_bestaetigungsmail_gilt_sofort_mit_nachweis() {
    let e = env().await;
    let w = e.verwalter().await;
    // Default: the mail goes out, the answer says so (with the page „Bitte bestätigen“).
    let v = e
        .signiert("/api/website/anmelden", anmeldeform("vor@example.test"))
        .await
        .ok();
    assert_eq!(v["ergebnis"], json!("danke"), "{v}");
    assert!(v.get("sofort").is_none(), "{v}");
    assert!(v["page"]["html"].is_string(), "{v}");
    assert_eq!(e.sent().await.len(), 1);

    mail_aus_newsletter(&e, &w).await;
    // New, still unconfirmed and only pre-registered: all subscribed at once, no mail.
    for adresse in ["neu@example.test", "vor@example.test"] {
        e.weiter(Duration::minutes(16));
        assert_eq!(
            e.signiert("/api/website/anmelden", anmeldeform(adresse))
                .await
                .ok(),
            json!({"ergebnis": "danke", "sofort": true})
        );
        let c = e.st.contact_by_email(adresse).await.unwrap();
        assert_eq!(c.status, "subscribed", "{adresse}");
        assert_eq!(c.signup_ip.as_deref(), Some("198.51.100.7"));
        assert_eq!(c.signup_at, Some(e.t().naive_utc()));
        assert_eq!(c.source, "shop-seite");
        assert_eq!(c.consent_text_version.as_deref(), Some("2026-12"));
        assert_eq!(c.confirmed_at, None, "nicht als bestätigt ausgeben");
        assert!(c.unsubscribe_token.is_some(), "Abmelden muss gehen");
    }
    assert_eq!(e.sent().await.len(), 1);
    assert_eq!(
        e.zahl("SELECT COUNT(*) FROM contacts WHERE ohne_bestaetigung = 1")
            .await,
        2
    );
    assert_eq!(
        e.zahl("SELECT COUNT(*) FROM abos WHERE status = 'subscribed' AND ohne_bestaetigung = 1")
            .await,
        2
    );

    // The hosted page requires its own protection before it accepts an immediate signup.
    let r = e
        .post(
            None,
            "/api/subscribe",
            json!({"email": "seite@example.test", "einwilligung": true, "website": ""}),
        )
        .await;
    assert_eq!(r.status, StatusCode::SERVICE_UNAVAILABLE, "{}", r.body);
    assert!(matches!(
        e.st.contact_by_email("seite@example.test").await,
        Err(newsletter::store::StoreError::NotFound)
    ));
    assert_eq!(e.sent().await.len(), 1);

    // Whoever has unsubscribed comes back only by click: otherwise anyone undoes another person's unsubscribe.
    let c = e.st.contact_by_email("neu@example.test").await.unwrap();
    e.st.unsubscribe(c.unsubscribe_token.as_deref().unwrap(), e.t())
        .await
        .unwrap();
    e.weiter(Duration::minutes(16));
    // The answer does not reveal what is stored for this address.
    assert_eq!(
        e.signiert("/api/website/anmelden", anmeldeform("neu@example.test"))
            .await
            .ok(),
        json!({"ergebnis": "danke", "sofort": true})
    );
    assert_eq!(
        e.st.contact_by_email("neu@example.test")
            .await
            .unwrap()
            .status,
        "unsubscribed"
    );
    assert_eq!(e.sent().await.len(), 2);
}

/// Without a mail there is no link; for the withdrawal in the test the stored token.
async fn token_aus_austragen(e: &Env, kennung: &str) -> String {
    let tag = e.st.tag_finden(kennung).await.unwrap().id;
    sqlx::query_scalar("SELECT token FROM tag_anmeldungen WHERE tag_id = ? ORDER BY id LIMIT 1")
        .bind(tag)
        .fetch_one(e.st.pool())
        .await
        .unwrap()
}

#[tokio::test]
async fn bestaetigungsmail_im_mcp_einstellbar() {
    let e = env().await;
    let (err, d, text) = e
        .mcp(
            None,
            "newsletter_aendern",
            json!({"bestaetigungsmail": false}),
        )
        .await;
    assert!(!err, "{text}");
    assert_eq!(d["changed"], false, "{text}");
    let (err, d, text) = e
        .mcp(
            None,
            "newsletter_aendern",
            json!({"bestaetigungsmail": false, "confirmation_code": d["confirmation_code"]}),
        )
        .await;
    assert!(!err, "{text}");
    assert_eq!(d["bestaetigungsmail"], false);
    let (err, _, text) = e
        .mcp(
            None,
            "newsletter_aendern",
            json!({"bestaetigungsmail": "nein"}),
        )
        .await;
    assert!(err, "{text}");
    // Without the right to manage newsletters the switch stays.
    let w = e
        .mit_rechten(
            "Schreiber",
            &["assistent.versenden", "newsletter.bearbeiten"],
        )
        .await;
    let (err, _, text) = e
        .mcp(
            Some(w.id),
            "newsletter_aendern",
            json!({"bestaetigungsmail": true}),
        )
        .await;
    assert!(err, "{text}");
}

/// Card B21060E7: an opt-in way posts from any website without the PHP library (plain `text/plain` body, so no
/// CORS preflight) and runs through the same double opt-in as the interest list.
async fn way_post(e: &Env, public_id: &str, v: Value) -> (Resp, Option<String>) {
    let mut r = Request::builder()
        .method("POST")
        .uri(format!("/api/ways/{public_id}"))
        .header("content-type", "text/plain;charset=UTF-8")
        .header("origin", "https://shop.example.test")
        .body(Body::from(v.to_string()))
        .unwrap();
    r.extensions_mut()
        .insert(ConnectInfo(SocketAddr::from(([198, 51, 100, 8], 40000))));
    let res = e.app.clone().oneshot(r).await.unwrap();
    let cors = res
        .headers()
        .get("access-control-allow-origin")
        .map(|v| v.to_str().unwrap().to_string());
    let status = res.status();
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    (
        Resp {
            status,
            body: String::from_utf8_lossy(&bytes).into_owned(),
        },
        cors,
    )
}

#[tokio::test]
async fn optin_way_snippet_signup_sets_tag_after_confirmation() {
    let e = env().await;
    let w = e.verwalter().await;
    let tag = e.tag(&w, "Shop-Eröffnung").await;
    let r = e
        .post(
            Some(&w),
            "/admin/api/ways",
            json!({"name": "Shop", "tag_id": tag}),
        )
        .await
        .ok();
    let id = r["id"].as_u64().unwrap();
    let l = e.get(Some(&w), "/admin/api/ways").await.ok();
    let way = &l[0];
    let public_id = way["public_id"].as_str().unwrap().to_string();
    assert_eq!(public_id.len(), 22);
    assert_eq!(way["tag_name"], json!("Shop-Eröffnung"));
    assert_eq!(way["confirmation_mail"], json!(true));
    let snippet = way["snippet"].as_str().unwrap();
    assert!(
        snippet.contains(&format!("{PUBLIC}/api/ways/{public_id}")),
        "{snippet}"
    );
    assert!(
        !snippet.contains("challenges.cloudflare.com"),
        "without Turnstile: {snippet}"
    );

    // Same name twice is refused with the field.
    let r = e
        .post(
            Some(&w),
            "/admin/api/ways",
            json!({"name": "Shop", "tag_id": tag}),
        )
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{}", r.body);
    assert_eq!(r.json()["feld"], json!("name"));

    assert_eq!(way["status"], "test");
    e.post(
        Some(&w),
        &format!("/admin/api/ways/{id}/test"),
        json!({"email": "leser@example.test"}),
    )
    .await
    .ok();
    let (r, cors) = way_post(
        &e,
        &public_id,
        json!({"email": "leser@example.test", "consent": true, "consent_text": "Ja, informiert mich.", "website": ""}),
    )
    .await;
    assert_eq!(r.ok()["immediate"], false);
    assert_eq!(cors.as_deref(), Some("*"));
    let mails = e.sent().await;
    assert_eq!(mails.len(), 1);
    assert_eq!(mails[0].to, "leser@example.test");
    assert_eq!(e.zahl("SELECT COUNT(*) FROM contact_tags").await, 0);
    let t = confirm_token(&mails[0].body);
    e.post(None, "/api/confirm", json!({"token": t})).await.ok();
    assert_eq!(e.zahl("SELECT COUNT(*) FROM contact_tags").await, 1);
    assert_eq!(
        e.zahl("SELECT COUNT(*) FROM tag_anmeldungen WHERE quelle = 'Shop' AND einwilligung_version LIKE 'weg-%' AND einwilligung_text = 'Ja, informiert mich.' AND signup_ip = '198.51.100.8' AND confirmed_at IS NOT NULL")
            .await,
        1
    );

    e.post(
        Some(&w),
        &format!("/admin/api/ways/{id}/publish"),
        json!({}),
    )
    .await
    .ok();

    // Without consent, with the honeypot and for an unknown way.
    let (r, _) = way_post(
        &e,
        &public_id,
        json!({"email": "b@example.test", "consent": false}),
    )
    .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(r.json()["feld"], json!("consent"));
    let (r, _) = way_post(
        &e,
        "AAAAAAAAAAAAAAAAAAAAAA",
        json!({"email": "b@example.test", "consent": true}),
    )
    .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);

    // Turnstile per way: needs the site key; then the answer is checked.
    let r = e
        .post(
            Some(&w),
            &format!("/admin/api/ways/{id}"),
            json!({"name": "Shop", "tag_id": tag, "turnstile": true}),
        )
        .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.body);
    assert_eq!(r.json()["feld"], json!("turnstile_site_key"));
    // The secret key belongs to the form too: without one saved, Turnstile cannot be switched on.
    let r = e
        .post(
            Some(&w),
            &format!("/admin/api/ways/{id}"),
            json!({"name": "Shop", "tag_id": tag, "turnstile": true, "turnstile_site_key": "0x4AAAA-beispiel"}),
        )
        .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.body);
    assert_eq!(r.json()["feld"], json!("turnstile_secret"));
    assert!(r.json()["fehler"].as_str().unwrap().contains("Secret Key"));
    e.post(
        Some(&w),
        &format!("/admin/api/ways/{id}"),
        json!({"name": "Shop", "tag_id": tag, "turnstile": true, "turnstile_site_key": "0x4AAAA-beispiel",
               "turnstile_secret_key": "falsches-geheimnis"}),
    )
    .await
    .ok();
    let l = e.get(Some(&w), "/admin/api/ways").await.ok();
    assert_eq!(l[0]["turnstile_secret_set"], json!(true));
    assert!(!l.to_string().contains("falsches-geheimnis"), "{l}");
    assert!(
        l[0]["snippet"]
            .as_str()
            .unwrap()
            .contains("0x4AAAA-beispiel")
    );
    // An apostrophe in the only free text of the embed code is escaped.
    e.post(
        Some(&w),
        &format!("/admin/api/ways/{id}"),
        json!({"name": "Shop", "tag_id": tag, "turnstile": true, "turnstile_site_key": "0x4AAAA-o'brien"}),
    )
    .await
    .ok();
    let l = e.get(Some(&w), "/admin/api/ways").await.ok();
    let snippet = l[0]["snippet"].as_str().unwrap();
    assert!(
        snippet.contains("data-sitekey=\"0x4AAAA-o&#39;brien\""),
        "{snippet}"
    );
    e.weiter(Duration::minutes(16));
    let (r, _) = way_post(
        &e,
        &public_id,
        json!({"email": "c@example.test", "consent": true}),
    )
    .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.body);
    assert_eq!(r.json()["feld"], json!("turnstile"));
    // The form's own secret key checks the answer: a wrong one fails, the right one (replaced, field left
    // empty on the next save keeps it) passes.
    let (r, _) = way_post(
        &e,
        &public_id,
        json!({"email": "c@example.test", "consent": true, "turnstile": "gut"}),
    )
    .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.body);
    assert_eq!(r.json()["feld"], json!("turnstile"));
    e.post(
        Some(&w),
        &format!("/admin/api/ways/{id}"),
        json!({"name": "Shop", "tag_id": tag, "turnstile": true, "turnstile_site_key": "0x4AAAA-beispiel",
               "turnstile_secret_key": "turnstile-geheim"}),
    )
    .await
    .ok();
    e.post(
        Some(&w),
        &format!("/admin/api/ways/{id}"),
        json!({"name": "Shop", "tag_id": tag, "turnstile": true, "turnstile_site_key": "0x4AAAA-beispiel",
               "turnstile_secret_key": ""}),
    )
    .await
    .ok();
    let (r, _) = way_post(
        &e,
        &public_id,
        json!({"email": "c@example.test", "consent": true, "turnstile": "gut"}),
    )
    .await;
    r.ok();

    // Turning off mail on a browser form requires the built-in protection, even with an older Turnstile key.
    e.post(
        Some(&w),
        &format!("/admin/api/ways/{id}"),
        json!({
            "name": "Shop", "tag_id": tag, "confirmation_mail": false,
            "turnstile": true, "turnstile_site_key": "0x4AAAA-beispiel",
        }),
    )
    .await
    .ok();
    let (r, _) = way_post(
        &e,
        &public_id,
        json!({"email": "d@example.test", "consent": true, "turnstile": "gut"}),
    )
    .await;
    assert_eq!(r.status, StatusCode::SERVICE_UNAVAILABLE, "{}", r.body);
    assert_eq!(e.zahl("SELECT COUNT(*) FROM contact_tags").await, 1);

    // Customer separation: another customer's admin does not see or change the way.
    let fremd = e.mit_rechten("Lesen", &["kontakte.lesen"]).await;
    let r = e
        .post(
            Some(&fremd),
            &format!("/admin/api/ways/{id}/delete"),
            json!({}),
        )
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "{}", r.body);

    // Deleting the way stops the form; the tag stays.
    e.post(Some(&w), &format!("/admin/api/ways/{id}/delete"), json!({}))
        .await
        .ok();
    let (r, _) = way_post(
        &e,
        &public_id,
        json!({"email": "e@example.test", "consent": true, "turnstile": "gut"}),
    )
    .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
    e.st.tag(tag).await.unwrap();
}

/// Migration 0066: a secret saved for the customer so far moves into every form with Turnstile, not into the others.
#[tokio::test]
async fn migration_copies_the_customer_secret_into_forms_with_turnstile() {
    let e = env().await;
    let w = e.verwalter().await;
    let tag = e.tag(&w, "Shop").await;
    for body in [
        json!({"name": "Mit", "tag_id": tag, "turnstile": true, "turnstile_site_key": "0x4AAAA-beispiel",
               "turnstile_secret_key": "wird-ueberschrieben"}),
        json!({"name": "Ohne", "tag_id": tag}),
    ] {
        e.post(Some(&w), "/admin/api/ways", body).await.ok();
    }
    // The state before the migration: the secret sits with the customer, the forms have none.
    sqlx::query("UPDATE mandanten SET turnstile_secret = 'kundenschluessel'")
        .execute(e.st.pool())
        .await
        .unwrap();
    sqlx::query("UPDATE optin_ways SET turnstile_secret = NULL")
        .execute(e.st.pool())
        .await
        .unwrap();
    let sql = include_str!("../migrations/0066_form_turnstile_secret.sql");
    sqlx::query(&sql[sql.find("UPDATE").unwrap()..])
        .execute(e.st.pool())
        .await
        .unwrap();
    let copied: Vec<(String, Option<String>)> =
        sqlx::query_as("SELECT name, turnstile_secret FROM optin_ways ORDER BY name")
            .fetch_all(e.st.pool())
            .await
            .unwrap();
    assert_eq!(
        copied,
        vec![
            ("Mit".to_string(), Some("kundenschluessel".to_string())),
            ("Ohne".to_string(), None)
        ]
    );
}

#[tokio::test]
async fn website_request_with_a_form_id_checks_turnstile_with_that_forms_secret() {
    let e = env().await;
    let w = e.verwalter().await;
    let tag = e.tag(&w, "Shop").await;
    let id = e
        .post(
            Some(&w),
            "/admin/api/ways",
            json!({"name": "Shop", "tag_id": tag, "turnstile": true, "turnstile_site_key": "0x4AAAA-beispiel",
                   "turnstile_secret_key": "falsches-geheimnis"}),
        )
        .await
        .ok()["id"]
        .as_u64()
        .unwrap();
    let public_id = e.get(Some(&w), "/admin/api/ways").await.ok()[0]["public_id"]
        .as_str()
        .unwrap()
        .to_string();
    let request = |email: &str, form_id: &str| {
        let mut body = form("a@example.test", "shop");
        body["email"] = json!(email);
        body["form"] = json!(form_id);
        body
    };
    // The customer-wide secret still checks a request that names no form (existing callers).
    let r = e
        .signiert("/api/website/interesse", request("alt@example.test", ""))
        .await;
    r.ok();
    // With the form id the form's own secret key counts: a wrong one fails, the right one passes.
    let r = e
        .signiert(
            "/api/website/interesse",
            request("a@example.test", &public_id),
        )
        .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.body);
    assert_eq!(r.json()["feld"], json!("turnstile"));
    e.post(
        Some(&w),
        &format!("/admin/api/ways/{id}"),
        json!({"name": "Shop", "tag_id": tag, "turnstile": true, "turnstile_site_key": "0x4AAAA-beispiel",
               "turnstile_secret_key": "turnstile-geheim"}),
    )
    .await
    .ok();
    e.signiert(
        "/api/website/interesse",
        request("a@example.test", &public_id),
    )
    .await
    .ok();
    let r = e
        .signiert(
            "/api/website/interesse",
            request("b@example.test", "AAAAAAAAAAAAAAAAAAAAAA"),
        )
        .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND, "{}", r.body);
}

#[tokio::test]
async fn a_form_can_be_freed_for_everyone_without_the_test() {
    let e = env().await;
    let w = e.verwalter().await;
    let tag = e.tag(&w, "Shop").await;
    // Created straight away free for everyone: no test address needed.
    let id = e
        .post(
            Some(&w),
            "/admin/api/ways",
            json!({"name": "Sofort", "tag_id": tag, "publish": true}),
        )
        .await
        .ok()["id"]
        .as_u64()
        .unwrap();
    // Created in the test: only the test address gets in until it is freed, with no test entry at all.
    let later = e
        .post(
            Some(&w),
            "/admin/api/ways",
            json!({"name": "Später", "tag_id": tag}),
        )
        .await
        .ok()["id"]
        .as_u64()
        .unwrap();
    let state = |l: &Value, name: &str| {
        l.as_array()
            .unwrap()
            .iter()
            .find(|w| w["name"] == name)
            .unwrap()
            .clone()
    };
    let l = e.get(Some(&w), "/admin/api/ways").await.ok();
    assert_eq!(state(&l, "Sofort")["status"], json!("published"));
    assert_eq!(state(&l, "Später")["status"], json!("test"));
    assert_eq!(state(&l, "Später")["tested"], json!(false));
    let public_id = |name: &str| state(&l, name)["public_id"].as_str().unwrap().to_string();
    let (r, _) = way_post(
        &e,
        &public_id("Später"),
        json!({"email": "a@example.test", "consent": true}),
    )
    .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.body);
    e.post(
        Some(&w),
        &format!("/admin/api/ways/{later}/publish"),
        json!({}),
    )
    .await
    .ok();
    let l = e.get(Some(&w), "/admin/api/ways").await.ok();
    assert_eq!(state(&l, "Später")["status"], json!("published"));
    let (r, _) = way_post(
        &e,
        &public_id("Später"),
        json!({"email": "a@example.test", "consent": true}),
    )
    .await;
    r.ok();
    let (r, _) = way_post(
        &e,
        &public_id("Sofort"),
        json!({"email": "b@example.test", "consent": true}),
    )
    .await;
    r.ok();
    // The assistant frees a form the same way, and creates one that is free at once.
    let (err, _, text) = e
        .mcp(
            Some(w.id),
            "optin_way_save",
            json!({"name": "Per Assistent", "tag": "shop", "publish": true}),
        )
        .await;
    assert!(!err, "{text}");
    let l = e.get(Some(&w), "/admin/api/ways").await.ok();
    assert_eq!(state(&l, "Per Assistent")["status"], json!("published"));
    assert!(id > 0);
}

#[tokio::test]
async fn snippet_has_fixed_classes_placeholder_and_accessible_name() {
    let e = env().await;
    let w = e.verwalter().await;
    let tag = e.tag(&w, "Shop").await;
    for integration in ["domain", "php"] {
        e.post(
            Some(&w),
            "/admin/api/ways",
            json!({"name": format!("Form {integration}"), "tag_id": tag, "integration": integration,
                   "turnstile": true, "turnstile_site_key": "0x4AAAA-beispiel",
                   "turnstile_secret_key": "turnstile-geheim", "publish": true}),
        )
        .await
        .ok();
    }
    let l = e.get(Some(&w), "/admin/api/ways").await.ok();
    for way in l.as_array().unwrap() {
        let snippet = way["snippet"].as_str().unwrap();
        let name = way["name"].as_str().unwrap();
        for class in [
            "nl-form",
            "nl-email",
            "nl-consent",
            "nl-turnstile",
            "nl-submit",
            "nl-status",
        ] {
            assert!(
                snippet.contains(&format!("class=\"{class}\"")),
                "{name}: class {class} missing in {snippet}"
            );
        }
        // The e-mail field shows a placeholder, is named for screen readers and has no visible label text.
        assert!(
            snippet.contains(r#"placeholder="Ihre E-Mail" aria-label="E-Mail-Adresse""#),
            "{name}: {snippet}"
        );
        assert!(!snippet.contains("<label>E-Mail-Adresse"), "{name}");
        // The consent stays visible text in the label that wraps its box (the script reads it from there).
        assert!(
            snippet.contains(
                // no closing bracket: the PHP page appends the kept tick
                r#"<label class="nl-consent"><input type="checkbox" name="consent" required"#
            ),
            "{name}: {snippet}"
        );
        // The honeypot stays hidden even if the page's own CSS shows inputs.
        assert!(
            snippet.contains(r#"name="website" tabindex="-1" autocomplete="off" aria-hidden="true" hidden style="display:none""#),
            "{name}: {snippet}"
        );
        assert!(
            way["install_note"].as_str().unwrap().contains("nl-email"),
            "{name}: the instructions name the classes"
        );
        // Turnstile: no script tag of its own, no implicit widget class of Cloudflare.
        assert!(
            !snippet.contains("api.js\" async defer")
                && !snippet.contains("class=\"cf-turnstile\""),
            "{name}: {snippet}"
        );
    }
}

/// Card 58A2A8A5: Turnstile switched off at a form leaves nothing of it in the embed code, in the UI and in MCP.
#[tokio::test]
async fn embed_code_has_no_turnstile_once_it_is_switched_off() {
    let e = env().await;
    let w = e.verwalter().await;
    let tag = e.tag(&w, "Shop").await;
    let no_turnstile = |label: &str, part: &str| {
        let lower = part.to_lowercase();
        assert!(
            !lower.contains("turnstile")
                && !lower.contains("cloudflare")
                && !part.contains("0x4AAAA"),
            "{label}: {part}"
        );
    };
    for integration in ["domain", "php"] {
        let name = format!("Formular {integration}");
        let d = e
            .post(
                Some(&w),
                "/admin/api/ways",
                json!({"name": name, "tag_id": tag, "integration": integration, "turnstile": true,
                       "turnstile_site_key": "0x4AAAA-beispiel", "turnstile_secret_key": "turnstile-geheim",
                       "publish": true}),
            )
            .await
            .ok();
        let id = d["id"].as_u64().unwrap();
        let l = e.get(Some(&w), "/admin/api/ways").await.ok();
        let way = l
            .as_array()
            .unwrap()
            .iter()
            .find(|x| x["id"] == json!(id))
            .unwrap();
        assert!(
            way["snippet"].as_str().unwrap().contains("nl-turnstile"),
            "{way}"
        );
        // Lino switches Turnstile off at the form.
        e.post(
            Some(&w),
            &format!("/admin/api/ways/{id}"),
            json!({"name": name, "tag_id": tag, "integration": integration, "turnstile": false}),
        )
        .await
        .ok();
    }
    let l = e.get(Some(&w), "/admin/api/ways").await.ok();
    assert_eq!(l.as_array().unwrap().len(), 2);
    for way in l.as_array().unwrap() {
        assert_eq!(way["bot_protection"], json!("none"), "{way}");
        no_turnstile("UI code", way["snippet"].as_str().unwrap());
        no_turnstile("UI instructions", way["install_note"].as_str().unwrap());
    }
    let (err, d, text) = e.mcp(Some(w.id), "optin_ways", json!({})).await;
    assert!(!err, "{text}");
    for way in d["ways"].as_array().unwrap() {
        no_turnstile("MCP code", way["snippet"].as_str().unwrap());
        no_turnstile("MCP instructions", way["install_note"].as_str().unwrap());
    }
    let (err, d, text) = e
        .mcp(
            Some(w.id),
            "optin_way_save",
            json!({"way": "Formular php", "name": "Formular php", "tag": "shop", "turnstile": false}),
        )
        .await;
    assert!(!err, "{text}");
    no_turnstile("MCP save", &text);
    no_turnstile("MCP save code", d["snippet"].as_str().unwrap());
}

#[tokio::test]
async fn optin_ways_in_mcp() {
    let e = env().await;
    let w = e.verwalter().await;
    e.tag(&w, "Kurs").await;
    let (err, d, text) = e
        .mcp(
            Some(w.id),
            "optin_way_save",
            json!({"name": "Kursformular", "tag": "kurs"}),
        )
        .await;
    assert!(!err, "{text}");
    assert!(d["snippet"].as_str().unwrap().contains("/api/ways/"), "{d}");
    let (err, d, text) = e.mcp(Some(w.id), "optin_ways", json!({})).await;
    assert!(!err, "{text}");
    assert_eq!(d["ways"][0]["name"], json!("Kursformular"));
    assert!(text.contains("Kursformular"), "{text}");
    let (err, _, text) = e
        .mcp(
            Some(w.id),
            "optin_way_save",
            json!({"way": "Kursformular", "name": "Kurs 2026", "tag": "kurs", "turnstile": false}),
        )
        .await;
    assert!(!err, "{text}");
    let (err, _, text) = e
        .mcp(Some(w.id), "optin_way_delete", json!({"way": "Kurs 2026"}))
        .await;
    assert!(!err, "{text}");
    let (_, d, _) = e.mcp(Some(w.id), "optin_ways", json!({})).await;
    assert_eq!(d["ways"], json!([]));
}

/// Token of the newsletter confirmation link (not the preregistration link).
fn confirmation_token(mail: &Mail) -> String {
    assert!(!mail.body.contains("/preregistration/"), "{}", mail.body);
    let rest = mail
        .body
        .split_once("/confirm?token=")
        .unwrap_or_else(|| panic!("no confirmation link: {}", mail.body))
        .1;
    rest.chars().take(43).collect()
}

async fn new_way(e: &Env, w: &Wer, body: Value) -> (u64, String) {
    let id = e.post(Some(w), "/admin/api/ways", body).await.ok()["id"]
        .as_u64()
        .unwrap();
    let l = e.get(Some(w), "/admin/api/ways").await.ok();
    let public_id = l
        .as_array()
        .unwrap()
        .iter()
        .find(|way| way["id"] == json!(id))
        .unwrap()["public_id"]
        .as_str()
        .unwrap()
        .to_string();
    (id, public_id)
}

/// Card 2C527233: a form without tag is the newsletter signup itself.
#[tokio::test]
async fn form_without_tag_signs_up_for_the_newsletter() {
    let e = env().await;
    let w = e.verwalter().await;
    let (id, public_id) = new_way(&e, &w, json!({"name": "Footer"})).await;
    let l = e.get(Some(&w), "/admin/api/ways").await.ok();
    assert_eq!(l[0]["tag_id"], Value::Null, "{l}");
    assert_eq!(l[0]["tag_name"], Value::Null, "{l}");
    assert_eq!(l[0]["confirmation_mail"], json!(true), "{l}");
    let snippet = l[0]["snippet"].as_str().unwrap();
    assert!(
        snippet.contains("Ja, ich möchte den Newsletter erhalten."),
        "{snippet}"
    );

    // Test mode: published only after the test address has confirmed.
    e.post(
        Some(&w),
        &format!("/admin/api/ways/{id}/test"),
        json!({"email": "reader@example.test"}),
    )
    .await
    .ok();
    let publish = format!("/admin/api/ways/{id}/publish");
    let (r, _) = way_post(
        &e,
        &public_id,
        json!({"email": "reader@example.test", "consent": true}),
    )
    .await;
    assert_eq!(r.ok()["immediate"], false);
    let mails = e.sent().await;
    assert_eq!(mails.len(), 1);
    let t = confirmation_token(&mails[0]);
    assert_eq!(
        e.st.contact_by_email("reader@example.test")
            .await
            .unwrap()
            .status,
        "pending"
    );
    e.post(None, "/api/confirm", json!({"token": t})).await.ok();
    let c = e.st.contact_by_email("reader@example.test").await.unwrap();
    assert_eq!(c.status, "subscribed");
    assert_eq!(c.source, "Footer");
    assert_eq!(c.consent_text_version, Some(format!("weg-{public_id}")));
    assert_eq!(e.zahl("SELECT COUNT(*) FROM contact_tags").await, 0);
    assert_eq!(e.zahl("SELECT COUNT(*) FROM tag_anmeldungen").await, 0);
    e.post(Some(&w), &publish, json!({})).await.ok();

    // The form's own switch requires signup protection when there is no confirmation mail.
    let before = e.sent().await.len();
    e.post(
        Some(&w),
        &format!("/admin/api/ways/{id}"),
        json!({"name": "Footer", "confirmation_mail": false}),
    )
    .await
    .ok();
    let (r, _) = way_post(
        &e,
        &public_id,
        json!({"email": "other@example.test", "consent": true}),
    )
    .await;
    assert_eq!(r.status, StatusCode::SERVICE_UNAVAILABLE, "{}", r.body);
    assert!(matches!(
        e.st.contact_by_email("other@example.test").await,
        Err(store::StoreError::NotFound)
    ));

    let (_, php_id) = new_way(
        &e,
        &w,
        json!({"name": "PHP Footer", "integration": "php", "publish": true,
               "confirmation_mail": false, "turnstile": true,
               "turnstile_site_key": "0x4AAAA-beispiel", "turnstile_secret_key": "turnstile-geheim"}),
    )
    .await;
    let r = e
        .signiert(
            "/api/website/forms",
            json!({"form_id": php_id, "reader_ip": "198.51.100.8",
                   "email": "other@example.test", "consent": true, "turnstile": "gut"}),
        )
        .await;
    assert_eq!(r.ok()["immediate"], true);
    assert_eq!(e.sent().await.len(), before);
    assert_eq!(
        e.st.contact_by_email("other@example.test")
            .await
            .unwrap()
            .status,
        "subscribed"
    );

    // MCP: without a tag, with one, and without it again.
    e.tag(&w, "Kurs").await;
    for (args, expected) in [
        (json!({"name": "Sidebar"}), Value::Null),
        (
            json!({"way": "Sidebar", "name": "Sidebar", "tag": "kurs"}),
            json!("Kurs"),
        ),
        (json!({"way": "Sidebar", "name": "Sidebar"}), json!("Kurs")),
        (
            json!({"way": "Sidebar", "name": "Sidebar", "tag": ""}),
            Value::Null,
        ),
    ] {
        let (err, d, text) = e.mcp(Some(w.id), "optin_way_save", args.clone()).await;
        assert!(!err, "{args}: {text}");
        assert_eq!(d["tag_name"], expected, "{args}: {text}");
    }
}

/// Card 2C527233: every entry names its way; a second form for an address that is already in stays visible.
#[tokio::test]
async fn every_entry_stays_in_the_history_with_its_form() {
    let e = env().await;
    let w = e.verwalter().await;
    let tag = e.tag(&w, "Kurs").await;
    let address = "reader@example.test";
    let (footer, footer_public) = new_way(&e, &w, json!({"name": "Footer"})).await;
    let (course, course_public) =
        new_way(&e, &w, json!({"name": "Kursseite", "tag_id": tag})).await;
    for id in [footer, course] {
        e.post(
            Some(&w),
            &format!("/admin/api/ways/{id}/test"),
            json!({"email": address}),
        )
        .await
        .ok();
    }
    way_post(
        &e,
        &footer_public,
        json!({"email": address, "consent": true}),
    )
    .await;
    let mails = e.sent().await;
    e.post(
        None,
        "/api/confirm",
        json!({"token": confirmation_token(&mails[0])}),
    )
    .await
    .ok();
    // Already signed up: the second form adds its tag and shows up as a second entry.
    way_post(
        &e,
        &course_public,
        json!({"email": address, "consent": true}),
    )
    .await;
    let c = e.st.contact_by_email(address).await.unwrap();
    let d = e
        .get(Some(&w), &format!("/admin/api/recipients/{}", c.id))
        .await
        .ok();
    let history: Vec<&str> = d["verlauf"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|line| line["art"] == "anmeldung")
        .map(|line| line["text"].as_str().unwrap())
        .collect();
    assert_eq!(
        history,
        [
            "Eingetragen über das Formular „Footer“",
            "Eingetragen über das Formular „Kursseite“ · Tag „Kurs“",
        ],
        "{d}"
    );
    // The same form again within a day is no new entry.
    way_post(
        &e,
        &course_public,
        json!({"email": address, "consent": true}),
    )
    .await;
    let d = e
        .get(Some(&w), &format!("/admin/api/recipients/{}", c.id))
        .await
        .ok();
    let count = d["verlauf"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|line| line["art"] == "anmeldung")
        .count();
    assert_eq!(count, 2, "{d}");
}

/// Card 2C527233: per address at most one confirmation mail, across forms and tags.
#[tokio::test]
async fn an_address_gets_one_confirmation_mail_across_forms_and_tags() {
    let e = env().await;
    let w = e.verwalter().await;
    e.tag(&w, "Kurs").await;
    e.tag(&w, "Fest").await;
    let tags_of = |id: u64| {
        let (e, w) = (&e, &w);
        async move {
            let d = e
                .get(Some(w), &format!("/admin/api/recipients/{id}"))
                .await
                .ok();
            let mut names: Vec<String> = d["tags"]
                .as_array()
                .unwrap()
                .iter()
                .map(|t| t["name"].as_str().unwrap().to_string())
                .collect();
            names.sort();
            names
        }
    };

    // Already confirmed for the newsletter: a form with a tag sets it without a confirmation; the info mail tells.
    let t = e.anmeldung("a@example.test").await;
    let c = e.st.confirm(&t, e.t(), "192.0.2.1").await.unwrap();
    let before = e.sent().await.len();
    e.vormerken("a@example.test", "kurs").await.ok();
    let sent = e.sent().await;
    assert_eq!(sent.len(), before + 1, "no second confirmation");
    assert!(
        sent.last()
            .unwrap()
            .body
            .contains("Sie sind bereits angemeldet"),
        "the one mail is the info mail"
    );
    assert_eq!(tags_of(c.id).await, ["Kurs"]);

    // The newsletter confirmation is out: the tag waits for the same click.
    let t = e.anmeldung("b@example.test").await;
    let before = e.sent().await.len();
    e.vormerken("b@example.test", "kurs").await.ok();
    assert_eq!(
        e.sent().await.len(),
        before,
        "no mail next to the newsletter mail"
    );
    let c = e.st.confirm(&t, e.t(), "192.0.2.1").await.unwrap();
    assert_eq!(tags_of(c.id).await, ["Kurs"]);

    // Unknown address, tag form: exactly the newsletter confirmation, no mail of its own for the tag. A second tag
    // meanwhile sends nothing; one click sets both.
    let before = e.sent().await.len();
    e.vormerken("c@example.test", "kurs").await.ok();
    let mails = e.sent().await;
    assert_eq!(mails.len(), before + 1, "one mail for the address");
    let mail = mails.last().unwrap();
    assert!(mail.body.contains("/confirm?token="), "{}", mail.body);
    assert!(!mail.body.contains("/preregistration/"), "{}", mail.body);
    let token = confirm_token(&mail.body);
    e.vormerken("c@example.test", "fest").await.ok();
    assert_eq!(e.sent().await.len(), before + 1, "second tag sends no mail");
    e.post(None, "/api/confirm", json!({"token": token}))
        .await
        .ok();
    let c = e.st.contact_by_email("c@example.test").await.unwrap();
    assert_eq!(tags_of(c.id).await, ["Fest", "Kurs"]);

    // Two forms with different tags in the same newsletter: still one confirmation mail.
    let before = e.sent().await.len();
    e.vormerken("d@example.test", "kurs").await.ok();
    e.vormerken("d@example.test", "fest").await.ok();
    let mails = e.sent().await;
    let to_d = mails[before..]
        .iter()
        .filter(|m| m.to == "d@example.test")
        .count();
    assert_eq!(to_d, 1, "two forms, one mail");

    // An open tag request, then the newsletter signup of the same address: no second confirmation mail.
    e.vormerken("f@example.test", "kurs").await.ok();
    let before = e.sent().await.len();
    e.weiter(Duration::minutes(2));
    let again =
        e.st.signup(&SignupInput {
            email: "f@example.test".into(),
            source: "website".into(),
            consent_version: "2026-12".into(),
            ip: "192.0.2.9".into(),
            now: e.t(),
        })
        .await
        .unwrap();
    assert!(again.is_none(), "inside the gap no new confirmation");
    let after = e.sent().await;
    assert_eq!(
        after.len(),
        before,
        "the newsletter signup adds no second mail while one is out: {:?}",
        after[before..]
            .iter()
            .map(|m| &m.subject)
            .collect::<Vec<_>>()
    );

    // Assignment by staff: at once, never a mail; asking for one is refused.
    let t = e.anmeldung("g@example.test").await;
    let c = e.st.confirm(&t, e.t(), "192.0.2.1").await.unwrap();
    let before = e.sent().await.len();
    let r = e
        .post(
            Some(&w),
            "/admin/api/tag-assignments",
            json!({"target": {"tag_id": e.st.tag_finden("fest").await.unwrap().id},
                   "confirmation": "none", "contacts": [c.id]}),
        )
        .await;
    assert!(r.status.is_success(), "{} {}", r.status, r.body);
    assert_eq!(
        e.sent().await.len(),
        before,
        "staff assignment sends no mail"
    );
    assert_eq!(tags_of(c.id).await, ["Fest"]);
}

/// Card 2C527233: links from tag confirmation mails sent before the change keep working.
#[tokio::test]
async fn an_old_tag_confirmation_link_still_confirms_the_entry() {
    let e = env().await;
    let w = e.verwalter().await;
    e.tag(&w, "Kurs").await;
    e.vormerken("old@example.test", "kurs").await.ok();
    let token: String = sqlx::query_scalar(
        "SELECT token FROM tag_anmeldungen WHERE email_norm = 'old@example.test' AND offen = 1",
    )
    .fetch_one(e.st.pool())
    .await
    .unwrap();
    assert_eq!(
        e.get(None, &format!("/api/preregistration/confirm?token={token}"))
            .await
            .ok()["tag"],
        "Kurs"
    );
    assert_eq!(e.zahl("SELECT COUNT(*) FROM contact_tags").await, 0);
    assert_eq!(
        e.post(
            None,
            "/api/preregistration/confirm",
            json!({"token": token})
        )
        .await
        .ok()["ergebnis"],
        "bestaetigt"
    );
    assert_eq!(e.zahl("SELECT COUNT(*) FROM contact_tags").await, 1);
    let c = e.st.contact_by_email("old@example.test").await.unwrap();
    // An old link only sets the tag; the newsletter signup waits for its own click.
    assert_eq!(c.status, "pending");
}

/// Card 2C527233: a note per address, in the administration and for the assistant.
#[tokio::test]
async fn a_note_per_address_can_be_saved_in_the_administration_and_by_the_assistant() {
    let e = env().await;
    let w = e.verwalter().await;
    let t = e.anmeldung("note@example.test").await;
    let c = e.st.confirm(&t, e.t(), "192.0.2.1").await.unwrap();
    let detail = format!("/admin/api/recipients/{}", c.id);
    let path = format!("{detail}/note");
    assert_eq!(e.get(Some(&w), &detail).await.ok()["kontakt"]["note"], "");

    e.post(Some(&w), &path, json!({"note": "  Ruft montags an.  "}))
        .await
        .ok();
    assert_eq!(
        e.get(Some(&w), &detail).await.ok()["kontakt"]["note"],
        "Ruft montags an."
    );
    let too_long = e
        .post(Some(&w), &path, json!({"note": "x".repeat(2001)}))
        .await;
    assert_eq!(too_long.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        e.get(Some(&w), &detail).await.ok()["kontakt"]["note"],
        "Ruft montags an."
    );

    // Who may only look cannot change it.
    let reader = e.mit_rechten("Lesende", &["kontakte.lesen"]).await;
    assert_eq!(
        e.get(Some(&reader), &detail).await.ok()["kontakt"]["note"],
        "Ruft montags an."
    );
    let r = e.post(Some(&reader), &path, json!({"note": "fremd"})).await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "{}", r.body);

    // The assistant: save, read back with the way it came in, remove.
    let (err, _, text) = e
        .mcp(
            Some(w.id),
            "contact_note_save",
            json!({"email": "note@example.test", "note": "Lieber per Mail."}),
        )
        .await;
    assert!(!err, "{text}");
    let (err, d, text) = e
        .mcp(Some(w.id), "contact", json!({"email": "note@example.test"}))
        .await;
    assert!(!err, "{text}");
    assert_eq!(d["note"], "Lieber per Mail.");
    assert_eq!(
        e.get(Some(&w), &detail).await.ok()["kontakt"]["note"],
        "Lieber per Mail."
    );
    assert!(text.contains("Notiz: Lieber per Mail."), "{text}");
    let (err, _, text) = e
        .mcp(
            Some(w.id),
            "contact_note_save",
            json!({"email": "note@example.test", "note": ""}),
        )
        .await;
    assert!(!err, "{text}");
    assert_eq!(e.get(Some(&w), &detail).await.ok()["kontakt"]["note"], "");
    let (err, _, _) = e
        .mcp(
            Some(w.id),
            "contact_note_save",
            json!({"email": "unknown@example.test", "note": "x"}),
        )
        .await;
    assert!(err, "unknown address");
}

// ---------------------------------------------------------------- Sending to a tag (card 03B32A13)

/// Runs the delivery loop once and returns the mails it sent.
async fn run_delivery(e: &Env) -> Vec<Mail> {
    e.sent().await;
    let before = e.mail.sent.lock().unwrap().len();
    newsletter::versand::run_once(&e.st, &*e.mail, &aufbau::settings(PUBLIC), e.t())
        .await
        .unwrap();
    e.mail.sent.lock().unwrap().split_off(before)
}

/// Sends the test mail for draft `id` and returns the release code and the mail.
async fn test_and_code(e: &Env, w: &Wer, id: u64) -> (String, Mail) {
    e.weiter(Duration::minutes(2));
    // The test mail ignores a second click within three seconds (real time): ask until it is sent.
    let path = format!("/admin/api/campaigns/{id}/test");
    for _ in 0..100 {
        let r = e.post(Some(w), &path, json!({})).await.ok();
        if r["ergebnis"] != "schon_gesendet" {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    let m = e.sent().await.last().unwrap().clone();
    let code = m.body.split_once("Code: ").unwrap().1[..6].to_string();
    (code, m)
}

/// Two confirmed entries (one also a subscriber), one tag set by hand, one left again, one excluded, one
/// subscriber without the tag.
async fn audience(e: &Env, w: &Wer) -> u64 {
    let tag = e.tag(w, "Shop").await;
    let t = e.anmeldung("both@example.test").await;
    e.st.confirm(&t, e.t(), "192.0.2.1").await.unwrap();
    e.eingetragen("both@example.test", "shop").await;
    e.eingetragen("interested@example.test", "shop").await;
    let left = e.eingetragen("left@example.test", "shop").await;
    e.st.austragen(&left, e.t()).await.unwrap();
    e.eingetragen("cleaned@example.test", "shop").await;
    sqlx::query("UPDATE contacts SET status = 'cleaned' WHERE email = 'cleaned@example.test'")
        .execute(e.st.pool())
        .await
        .unwrap();
    for email in ["hand@example.test", "plain@example.test"] {
        let t = e.anmeldung(email).await;
        e.st.confirm(&t, e.t(), "192.0.2.1").await.unwrap();
    }
    let hand = e.st.contact_by_email("hand@example.test").await.unwrap();
    e.st.unsubscribe(hand.unsubscribe_token.as_deref().unwrap(), e.t())
        .await
        .unwrap();
    e.legacy_hand_tag(hand.id, tag).await;
    tag
}

fn recipients_of(mails: &[Mail]) -> Vec<String> {
    let mut to: Vec<String> = mails
        .iter()
        .filter(|m| m.subject == "Shop offen")
        .map(|m| m.to.clone())
        .collect();
    to.sort();
    to
}

#[tokio::test]
async fn send_to_a_tag_without_subscription_needs_an_own_entry() {
    let e = env().await;
    let w = e.verwalter().await;
    let tag = audience(&e, &w).await;

    let choices = e.get(Some(&w), "/admin/api/campaigns/tags").await.ok();
    assert_eq!(
        choices["tags"],
        json!([{"id": tag, "name": "Shop", "recipients": 2, "without_proof": 1}])
    );

    let id = e
        .post(
            Some(&w),
            "/admin/api/campaigns",
            json!({"betreff": "Shop offen", "text": "Wir sind da.", "html": "<p>Wir sind da.</p>", "tags": [tag]}),
        )
        .await
        .ok()["id"]
        .as_u64()
        .unwrap();
    let d = e
        .get(Some(&w), &format!("/admin/api/campaigns/{id}"))
        .await
        .ok();
    assert_eq!(d["versand"]["tags"], json!([{"id": tag, "name": "Shop"}]));
    assert_eq!(d["empfaenger_bei_freigabe"], 2);
    assert_eq!(d["without_proof"], 1);

    // Preview shows the footer the reader gets, also for a not yet saved choice.
    let p = e
        .post(
            Some(&w),
            "/admin/api/campaigns/preview",
            json!({"id": id, "betreff": "Shop offen", "text": "Wir sind da.", "tags": [tag]}),
        )
        .await
        .ok();
    let text = p["text"].as_str().unwrap();
    assert!(text.contains("für „Shop“ eingetragen"), "{text}");
    assert!(
        text.contains("/preregistration/unsubscribe?token="),
        "{text}"
    );
    let p = e
        .post(
            Some(&w),
            "/admin/api/campaigns/preview",
            json!({"id": id, "betreff": "Shop offen", "text": "Wir sind da.", "tags": []}),
        )
        .await
        .ok();
    assert!(p["text"].as_str().unwrap().contains("abonniert"), "{p}");

    let (code, test_mail) = test_and_code(&e, &w, id).await;
    assert!(
        test_mail.body.contains("an 2 Personen mit dem Tag „Shop“"),
        "{}",
        test_mail.body
    );
    assert!(test_mail.headers.is_empty());
    assert!(!test_mail.body.contains("token="), "{}", test_mail.body);

    let n = e
        .post(
            Some(&w),
            &format!("/admin/api/campaigns/{id}/release"),
            json!({"code": code}),
        )
        .await
        .ok();
    assert_eq!(n["sendungen"], 2);
    let mails = run_delivery(&e).await;
    assert_eq!(
        recipients_of(&mails),
        ["both@example.test", "interested@example.test"]
    );

    // Two links that say what they end; the button of the mail program ends both.
    let m = mails.iter().find(|m| m.to == "both@example.test").unwrap();
    let t = format!("{}.{id}", token(&m.body, "unsubscribe"));
    let only = format!("{PUBLIC}/preregistration/unsubscribe?token={t}");
    let all = format!("{PUBLIC}/unsubscribe?token={t}");
    assert!(
        m.body.contains(&format!(
            "Nur „Shop“ beenden: {only}\nVom Newsletter abmelden: {all}\n"
        )),
        "{}",
        m.body
    );
    let html = m.html.as_deref().unwrap();
    assert!(
        html.contains(&format!(
            "<a href=\"{only}\">Nur „Shop“ beenden</a> · <a href=\"{all}\">Vom Newsletter abmelden</a>"
        )),
        "{html}"
    );
    let header = &m
        .headers
        .iter()
        .find(|(k, _)| k == "List-Unsubscribe")
        .unwrap()
        .1;
    assert_eq!(header, &format!("<{all}>"));

    // The page behind the first link offers the second way, too.
    let page = e
        .get(None, &format!("/api/preregistration/unsubscribe?token={t}"))
        .await
        .ok();
    assert_eq!(page["tag"], "Shop");
    assert_eq!(page["subscribed"], true);
    e.get(None, &format!("/api/unsubscribe?token={t}"))
        .await
        .ok();

    // One-click of mail programs (RFC 8058): tag and newsletter end. Mails sent before carry the other address.
    let r = one_click(&e, format!("/unsubscribe?token={t}")).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    assert!(r.body.contains("Sie sind abgemeldet"), "{}", r.body);
    assert_eq!(
        gone(&e, "both@example.test").await,
        ("unsubscribed".into(), 0)
    );
    let earlier = mails
        .iter()
        .find(|m| m.to == "interested@example.test")
        .unwrap();
    let t = token(&earlier.body, "unsubscribe");
    let r = one_click(&e, format!("/preregistration/unsubscribe?token={t}")).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    assert!(
        r.body.contains("Sie sind abgemeldet")
            && r.body
                .contains("Sie bekommen keine weiteren Mails von uns."),
        "{}",
        r.body
    );
    assert_eq!(
        gone(&e, "interested@example.test").await,
        ("unsubscribed".into(), 0)
    );
    let choices = e.get(Some(&w), "/admin/api/campaigns/tags").await.ok();
    assert_eq!(choices["tags"][0]["recipients"], 0);

    // The list shows whom the mail went to.
    let l = e.get(Some(&w), "/admin/api/campaigns").await.ok();
    assert_eq!(l["versaende"][0]["tags"][0]["name"], "Shop");
    assert_eq!(l["versaende"][0]["empfaenger"], 2);
}

#[tokio::test]
async fn tag_send_changes_need_a_new_test_and_leaving_or_deleting_never_widens_the_audience() {
    let e = env().await;
    let w = e.verwalter().await;
    let tag = audience(&e, &w).await;
    let id = e
        .post(
            Some(&w),
            "/admin/api/campaigns",
            json!({"betreff": "Shop offen", "text": "Wir sind da."}),
        )
        .await
        .ok()["id"]
        .as_u64()
        .unwrap();
    let one = format!("/admin/api/campaigns/{id}");
    let approve = format!("{one}/release");
    let (old_code, _) = test_and_code(&e, &w, id).await;
    let save = json!({"betreff": "Shop offen", "text": "Wir sind da.", "tags": [tag]});
    e.post(Some(&w), &one, save).await.ok();
    let r = e.post(Some(&w), &approve, json!({"code": old_code})).await;
    assert_ne!(r.status, StatusCode::OK, "{}", r.body);

    // Saving without naming the choice keeps it.
    e.post(
        Some(&w),
        &one,
        json!({"betreff": "Shop offen", "text": "Wir sind da!"}),
    )
    .await
    .ok();
    assert_eq!(
        e.get(Some(&w), &one).await.ok()["versand"]["tags"][0]["id"],
        tag
    );

    // Leaving between approval and delivery: nothing is sent to that person.
    let (code, _) = test_and_code(&e, &w, id).await;
    e.post(Some(&w), &approve, json!({"code": code})).await.ok();
    let c =
        e.st.contact_by_email("interested@example.test")
            .await
            .unwrap();
    e.post(
        Some(&w),
        &format!("/admin/api/recipients/{}/tags", c.id),
        json!({"tag_id": tag, "aktiv": false}),
    )
    .await
    .ok();
    assert_eq!(
        recipients_of(&run_delivery(&e).await),
        ["both@example.test"]
    );
    assert_eq!(e.get(Some(&w), &one).await.ok()["bericht"]["skipped"], 1);

    // A deleted tag leaves a draft without recipients, never the whole list.
    let id = e
        .post(
            Some(&w),
            "/admin/api/campaigns",
            json!({"betreff": "Noch eins", "text": "x", "tags": [tag]}),
        )
        .await
        .ok()["id"]
        .as_u64()
        .unwrap();
    let (code, _) = test_and_code(&e, &w, id).await;
    e.post(
        Some(&w),
        &format!("/admin/api/tags/{tag}/delete"),
        json!({}),
    )
    .await
    .ok();
    let d = e
        .get(Some(&w), &format!("/admin/api/campaigns/{id}"))
        .await
        .ok();
    assert_eq!(d["versand"]["tags"], json!([{"id": tag, "name": null}]));
    assert_eq!(d["empfaenger_bei_freigabe"], 0);
    let r = e
        .post(
            Some(&w),
            &format!("/admin/api/campaigns/{id}/release"),
            json!({"code": code}),
        )
        .await;
    assert_ne!(r.status, StatusCode::OK, "{}", r.body);
    assert!(r.body.contains("Tag"), "{}", r.body);
}

#[tokio::test]
async fn tag_send_needs_a_tag_of_the_same_customer() {
    let e = env().await;
    let w = e.verwalter().await;
    e.tag(&w, "Shop").await;
    let draft = json!({"betreff": "Shop offen", "text": "x", "tags": [4711]});
    let r = e.post(Some(&w), "/admin/api/campaigns", draft).await;
    assert_eq!(r.status, StatusCode::NOT_FOUND, "{}", r.body);
}

#[tokio::test]
async fn send_to_a_tag_through_the_assistant() {
    let e = env().await;
    let w = e.verwalter().await;
    audience(&e, &w).await;
    let (err, d, text) = e
        .mcp(
            None,
            "entwurf_speichern",
            json!({"betreff": "Shop offen", "text": "Wir sind da.", "tags": ["Shop"]}),
        )
        .await;
    assert!(!err, "{text}");
    assert!(text.contains("2 Personen mit dem Tag „Shop“"), "{text}");
    let id = d["id"].as_u64().unwrap();
    let (err, _, text) = e
        .mcp(
            None,
            "entwurf_speichern",
            json!({"id": id, "betreff": "Shop offen", "text": "x", "tags": ["Gibt es nicht"]}),
        )
        .await;
    assert!(err, "{text}");
    let (err, d, text) = e.mcp(None, "bericht", json!({"id": id})).await;
    assert!(!err, "{text}");
    assert!(text.contains("2 Personen mit dem Tag „Shop“"), "{text}");
    assert!(text.contains("1 "), "{text}");
    assert_eq!(d["tags"], json!(["Shop"]));
    let (err, _, text) = e.mcp(None, "campaign_list", json!({})).await;
    assert!(!err, "{text}");
    assert!(text.contains("Tag „Shop“"), "{text}");

    // An empty string goes back to all subscribers.
    let (err, _, text) = e
        .mcp(
            None,
            "entwurf_speichern",
            json!({"id": id, "betreff": "Shop offen", "text": "x", "tags": []}),
        )
        .await;
    assert!(!err, "{text}");
    let (_, d, _) = e.mcp(None, "bericht", json!({"id": id})).await;
    assert_eq!(d["tags"], json!([]), "{d}");
}

/// Two tags: who has which. Returns (shop, course).
/// a: entered both; b: entered Shop; c: entered Kurs; d: entered Shop, Kurs set by hand; e: Shop set by hand, left the
/// newsletter.
async fn two_tags(e: &Env, w: &Wer) -> (u64, u64) {
    let shop = e.tag(w, "Shop").await;
    let course = e.tag(w, "Kurs").await;
    let k_shop = tag_kennung(e, shop).await;
    let k_course = tag_kennung(e, course).await;
    for (who, tag) in [
        ("a", &k_shop),
        ("a", &k_course),
        ("b", &k_shop),
        ("c", &k_course),
        ("d", &k_shop),
    ] {
        e.eingetragen(&format!("{who}@example.test"), tag).await;
    }
    let token = e.anmeldung("e@example.test").await;
    e.st.confirm(&token, e.t(), "192.0.2.9").await.unwrap();
    for (who, tag) in [("d", course), ("e", shop)] {
        let c =
            e.st.contact_by_email(&format!("{who}@example.test"))
                .await
                .unwrap();
        // e left the newsletter; d (who entered Shop) stays a subscriber.
        if who == "e" {
            e.st.unsubscribe(c.unsubscribe_token.as_deref().unwrap(), e.t())
                .await
                .unwrap();
        }
        e.legacy_hand_tag(c.id, tag).await;
    }
    (shop, course)
}

async fn tag_kennung(e: &Env, id: u64) -> String {
    e.st.tag(id).await.unwrap().kennung
}

#[tokio::test]
async fn several_tags_reach_people_with_any_or_with_all_of_them() {
    let e = env().await;
    let w = e.verwalter().await;
    let (shop, course) = two_tags(&e, &w).await;
    let both = json!([{"id": course, "name": "Kurs"}, {"id": shop, "name": "Shop"}]);

    // The draft shows the number for a not yet saved choice.
    for (mode, recipients, without_proof) in [("any", 4, 1), ("all", 2, 0)] {
        let r = e
            .get(
                Some(&w),
                &format!("/admin/api/campaigns/tags?ids={shop},{course}&match={mode}"),
            )
            .await
            .ok();
        assert_eq!(r["selection"]["recipients"], recipients, "{mode}");
        assert_eq!(r["selection"]["without_proof"], without_proof, "{mode}");
    }
    // Two tags need the word "and" or "or".
    let r = e
        .post(
            Some(&w),
            "/admin/api/campaigns",
            json!({"betreff": "Shop offen", "text": "x", "tags": [shop, course]}),
        )
        .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.body);

    let id = e
        .post(
            Some(&w),
            "/admin/api/campaigns",
            json!({"betreff": "Shop offen", "text": "Wir sind da.", "tags": [shop, course], "tag_match": "any"}),
        )
        .await
        .ok()["id"]
        .as_u64()
        .unwrap();
    let one = format!("/admin/api/campaigns/{id}");
    let d = e.get(Some(&w), &one).await.ok();
    assert_eq!(d["versand"]["tags"], both);
    assert_eq!(d["versand"]["tag_match"], "any");
    assert_eq!(d["empfaenger_bei_freigabe"], 4);
    assert_eq!(d["without_proof"], 1);
    // An older image reads `tag_id`: 0 is no tag, so it never sends such a draft to everybody.
    assert_eq!(
        e.zahl("SELECT CAST(tag_id AS SIGNED) FROM campaigns").await,
        0
    );

    let (old_code, test_mail) = test_and_code(&e, &w, id).await;
    assert!(
        test_mail
            .body
            .contains("an 4 Personen mit dem Tag „Kurs“ oder „Shop“"),
        "{}",
        test_mail.body
    );

    // Switching from "or" to "and" is another audience: the old code is dead.
    e.post(
        Some(&w),
        &one,
        json!({"betreff": "Shop offen", "text": "Wir sind da.", "tags": [shop, course], "tag_match": "all"}),
    )
    .await
    .ok();
    let r = e
        .post(
            Some(&w),
            &format!("{one}/release"),
            json!({"code": old_code}),
        )
        .await;
    assert_ne!(r.status, StatusCode::OK, "{}", r.body);
    let d = e.get(Some(&w), &one).await.ok();
    assert_eq!(d["empfaenger_bei_freigabe"], 2);

    let (code, test_mail) = test_and_code(&e, &w, id).await;
    assert!(
        test_mail
            .body
            .contains("an 2 Personen mit den Tags „Kurs“ und „Shop“"),
        "{}",
        test_mail.body
    );
    let n = e
        .post(Some(&w), &format!("{one}/release"), json!({"code": code}))
        .await
        .ok();
    assert_eq!(n["sendungen"], 2);
    let mails = run_delivery(&e).await;
    assert_eq!(recipients_of(&mails), ["a@example.test", "d@example.test"]);
    let m = mails
        .iter()
        .find(|m| m.subject == "Shop offen" && m.to == "a@example.test")
        .unwrap();
    assert!(
        m.body.contains("für „Kurs“ und „Shop“ eingetragen"),
        "{}",
        m.body
    );

    // The link of the mail removes all of its tags, not only one.
    let link = m
        .body
        .split_once("/preregistration/unsubscribe?token=")
        .unwrap()
        .1
        .split_whitespace()
        .next()
        .unwrap();
    let page = e
        .get(
            None,
            &format!("/api/preregistration/unsubscribe?token={link}"),
        )
        .await
        .ok();
    assert_eq!(page["tag"], "Kurs und Shop");
    e.post(
        None,
        "/api/preregistration/unsubscribe",
        json!({"token": link}),
    )
    .await
    .ok();
    let left = e
        .zahl("SELECT COUNT(*) FROM contact_tags ct JOIN contacts c ON c.id = ct.contact_id WHERE c.email = 'a@example.test'")
        .await;
    assert_eq!(left, 0);
}

#[tokio::test]
async fn any_mail_names_and_removes_only_the_tags_the_reader_has_and_a_deleted_tag_never_widens() {
    let e = env().await;
    let w = e.verwalter().await;
    let (shop, course) = two_tags(&e, &w).await;
    let draft = |mode: &str| json!({"betreff": "Shop offen", "text": "x", "tags": [shop, course], "tag_match": mode});
    let id = e
        .post(Some(&w), "/admin/api/campaigns", draft("any"))
        .await
        .ok()["id"]
        .as_u64()
        .unwrap();
    let (code, _) = test_and_code(&e, &w, id).await;
    e.post(
        Some(&w),
        &format!("/admin/api/campaigns/{id}/release"),
        json!({"code": code}),
    )
    .await
    .ok();
    let mails = run_delivery(&e).await;
    assert_eq!(
        recipients_of(&mails),
        [
            "a@example.test",
            "b@example.test",
            "c@example.test",
            "d@example.test"
        ]
    );
    // d only entered Shop; Kurs was set by hand and is not named.
    for (who, named) in [
        ("b", "für „Shop“"),
        ("c", "für „Kurs“"),
        ("d", "für „Shop“"),
    ] {
        let m = mails
            .iter()
            .find(|m| m.subject == "Shop offen" && m.to.starts_with(who))
            .unwrap();
        assert!(
            m.body.contains(&format!("{named} eingetragen")),
            "{who}: {}",
            m.body
        );
    }

    // The same link works through the page on the customer's website, which first asks whose link it is.
    let both = mails
        .iter()
        .find(|m| m.subject == "Shop offen" && m.to.starts_with("a@"))
        .unwrap();
    let link = both
        .body
        .split_once("/preregistration/unsubscribe?token=")
        .unwrap()
        .1
        .split_whitespace()
        .next()
        .unwrap();
    for run in [false, true] {
        let r = e
            .signiert(
                "/api/website/link",
                json!({"action": "preregister-remove", "token": link, "run": run, "reader_ip": "192.0.2.9"}),
            )
            .await;
        assert_eq!(r.ok()["result"], if run { "removed" } else { "valid" });
    }
    assert_eq!(e.zahl("SELECT COUNT(*) FROM contact_tags ct JOIN contacts c ON c.id = ct.contact_id WHERE c.email = 'a@example.test'").await, 0);

    // The page names exactly what the click removes.
    let hand = mails
        .iter()
        .find(|m| m.subject == "Shop offen" && m.to.starts_with("d@"))
        .unwrap();
    let link = hand
        .body
        .split_once("/preregistration/unsubscribe?token=")
        .unwrap()
        .1
        .split_whitespace()
        .next()
        .unwrap();
    let page = e
        .get(
            None,
            &format!("/api/preregistration/unsubscribe?token={link}"),
        )
        .await
        .ok();
    // d is a subscriber, so the tag set by hand would bring the mail again: named and taken away too.
    assert_eq!(page["tag"], "Kurs und Shop");
    e.post(
        None,
        "/api/preregistration/unsubscribe",
        json!({"token": link}),
    )
    .await
    .ok();
    let left: Vec<u64> = sqlx::query_scalar(
        "SELECT ct.tag_id FROM contact_tags ct JOIN contacts c ON c.id = ct.contact_id WHERE c.email = 'd@example.test'",
    )
    .fetch_all(e.st.pool())
    .await
    .unwrap();
    assert!(left.is_empty(), "{left:?}");

    // With "and", a deleted tag leaves nobody.
    let id = e
        .post(Some(&w), "/admin/api/campaigns", draft("all"))
        .await
        .ok()["id"]
        .as_u64()
        .unwrap();
    e.post(
        Some(&w),
        &format!("/admin/api/tags/{course}/delete"),
        json!({}),
    )
    .await
    .ok();
    let d = e
        .get(Some(&w), &format!("/admin/api/campaigns/{id}"))
        .await
        .ok();
    assert_eq!(d["empfaenger_bei_freigabe"], 0);
    assert_eq!(
        d["versand"]["tags"],
        json!([{"id": shop, "name": "Shop"}, {"id": course, "name": null}])
    );
    // The footer of a mail never prints a placeholder for the deleted tag.
    let preview = e
        .post(
            Some(&w),
            "/admin/api/campaigns/preview",
            json!({"id": id, "betreff": "x", "text": "x", "html": "", "tags": [shop, course], "tag_match": "all"}),
        )
        .await
        .ok();
    let text = preview["text"].as_str().unwrap();
    assert!(
        text.contains("für „Shop“ eingetragen") && !text.contains("(gelöscht)"),
        "{text}"
    );
}

/// The withdrawal is the proof of consent ending: it is recorded even if the tag of the entry no longer exists.
#[tokio::test]
async fn unsubscribe_link_of_a_deleted_tag_still_records_the_withdrawal() {
    let e = env().await;
    let w = e.verwalter().await;
    let shop = e.tag(&w, "Shop").await;
    let identifier = tag_kennung(&e, shop).await;
    e.eingetragen("a@example.test", &identifier).await;
    let token = token_aus_austragen(&e, &identifier).await;
    e.post(
        Some(&w),
        &format!("/admin/api/tags/{shop}/delete"),
        json!({}),
    )
    .await
    .ok();
    e.post(
        None,
        "/api/preregistration/unsubscribe",
        json!({"token": token}),
    )
    .await
    .ok();
    assert_eq!(
        e.zahl("SELECT COUNT(*) FROM tag_anmeldungen WHERE widerrufen_at IS NOT NULL")
            .await,
        1
    );
}

#[tokio::test]
async fn several_tags_through_the_assistant() {
    let e = env().await;
    let w = e.verwalter().await;
    two_tags(&e, &w).await;
    let save = |extra: Value| {
        let mut v = json!({"betreff": "Shop offen", "text": "x"});
        v.as_object_mut()
            .unwrap()
            .extend(extra.as_object().unwrap().clone());
        v
    };
    // Without "and"/"or", and with the former single argument, nothing is saved.
    for wrong in [json!({"tags": ["Shop", "Kurs"]}), json!({"tag": "Shop"})] {
        let (err, _, text) = e.mcp(None, "entwurf_speichern", save(wrong)).await;
        assert!(err, "{text}");
    }
    let (err, d, text) = e
        .mcp(
            None,
            "entwurf_speichern",
            save(json!({"tags": ["Shop", "Kurs"], "tag_match": "all"})),
        )
        .await;
    assert!(!err, "{text}");
    assert!(
        text.contains("2 Personen mit den Tags „Kurs“ und „Shop“"),
        "{text}"
    );
    let id = d["id"].as_u64().unwrap();
    let (_, d, text) = e.mcp(None, "bericht", json!({"id": id})).await;
    assert_eq!(d["tags"], json!(["Kurs", "Shop"]), "{text}");
    assert_eq!(d["tag_match"], "all");
    let (err, _, text) = e
        .mcp(
            None,
            "entwurf_speichern",
            save(json!({"id": id, "tags": ["Shop", "Kurs"], "tag_match": "any"})),
        )
        .await;
    assert!(!err, "{text}");
    assert!(
        text.contains("4 Personen mit dem Tag „Kurs“ oder „Shop“"),
        "{text}"
    );
    let (_, d, text) = e.mcp(None, "campaign_list", json!({})).await;
    assert!(text.contains("Tag „Kurs“ oder „Shop“"), "{text}");
    assert_eq!(d["newsletter"][0]["tags"], json!(["Kurs", "Shop"]));
}

// Address tags, part 1 (card BD23868F): assigning with or without confirmation, groups, removal rules.

const ASSIGN: &str = "/admin/api/tag-assignments";

impl Env {
    /// A tag set by hand before card BD23868F: no entry, so it never causes a mail.
    async fn legacy_hand_tag(&self, contact: u64, tag: u64) {
        sqlx::query("INSERT INTO contact_tags (contact_id, tag_id, seit, herkunft) VALUES (?, ?, ?, 'verwaltung')")
            .bind(contact)
            .bind(tag)
            .bind(self.t().naive_utc())
            .execute(self.st.pool())
            .await
            .unwrap();
    }

    async fn id(&self, email: &str) -> u64 {
        self.st.contact_by_email(email).await.unwrap().id
    }

    /// A confirmed subscriber.
    async fn subscriber(&self, email: &str) -> u64 {
        let t = self.anmeldung(email).await;
        self.st.confirm(&t, self.t(), "192.0.2.1").await.unwrap();
        self.id(email).await
    }

    /// Sends what is queued and returns all mails so far.
    async fn delivered(&self) -> Vec<Mail> {
        self.weiter(Duration::seconds(1));
        newsletter::versand::run_once(&self.st, &*self.mail, &aufbau::settings(PUBLIC), self.t())
            .await
            .unwrap();
        self.sent().await
    }

    async fn subjects_to(&self, email: &str) -> Vec<String> {
        let mails = self.delivered().await;
        mails
            .iter()
            .filter(|m| m.to == email)
            .map(|m| m.subject.clone())
            .collect()
    }

    /// Releases a campaign to a tag and returns who got it.
    async fn send_to_tag(&self, w: &Wer, tag: u64, subject: &str) -> Vec<String> {
        let id = self
            .st
            .create_campaign(subject, "Text", None, self.t())
            .await
            .unwrap();
        self.st
            .set_campaign_tags(id, &newsletter::versand::TagSet::legacy(&[tag], false))
            .await
            .unwrap();
        if let Err(e) = self.st.approve_campaign(id, self.t()).await {
            assert!(e.to_string().contains("den Newsletter abonniert"), "{e}");
            return Vec::new();
        }
        let _ = w;
        let mails = self.delivered().await;
        let mut to: Vec<String> = mails
            .iter()
            .filter(|m| m.subject == subject)
            .map(|m| m.to.clone())
            .collect();
        to.sort();
        to
    }
}

/// Five people: confirmed, only signed up for a tag (confirmed), never confirmed, unsubscribed, undeliverable.
async fn mixed(e: &Env) -> Vec<u64> {
    let ok = e.subscriber("ok@example.test").await;
    e.weiter(Duration::minutes(16));
    let fresh = e.anmeldung("never@example.test").await;
    let _ = fresh;
    let never = e.id("never@example.test").await;
    let left = e.subscriber("left@example.test").await;
    e.st.abmelden_im_umfang(left, &newsletter::permissions::Scope::All, e.t())
        .await
        .unwrap();
    let dead = e.subscriber("dead@example.test").await;
    sqlx::query("UPDATE contacts SET status = 'cleaned' WHERE id = ?")
        .bind(dead)
        .execute(e.st.pool())
        .await
        .unwrap();
    vec![ok, never, left, dead]
}

#[tokio::test]
async fn assigning_without_confirmation_reaches_only_permitted_addresses_and_is_logged() {
    let e = env().await;
    let w = e.verwalter().await;
    let tag = e.tag(&w, "Shop").await;
    let ids = mixed(&e).await;
    e.weiter(Duration::minutes(16));
    let before = e.sent().await.len();
    let body = json!({"target": {"tag_id": tag}, "confirmation": "none", "contacts": ids});

    let preview = e
        .post(Some(&w), &format!("{ASSIGN}/preview"), body.clone())
        .await
        .ok();
    assert_eq!(preview["eligible"], 1, "{preview}");
    assert_eq!(preview["skipped"]["unsubscribed"], 1, "{preview}");
    assert_eq!(preview["skipped"]["undeliverable"], 1, "{preview}");
    assert_eq!(preview["skipped"]["unconfirmed"], 1, "{preview}");
    assert_eq!(
        e.zahl("SELECT COUNT(*) FROM contact_tags").await,
        0,
        "preview writes nothing"
    );

    let done = e.post(Some(&w), ASSIGN, body.clone()).await.ok();
    assert_eq!(done["assigned"], 1, "{done}");
    assert_eq!(done["queued"], 0, "{done}");
    assert_eq!(e.delivered().await.len(), before, "no mail");
    assert_eq!(
        e.zahl("SELECT COUNT(*) FROM audit_log WHERE action = 'kontakt.tag_ohne_bestaetigung' AND details LIKE '%ohne Bestätigung zugeordnet%Shop%' AND details NOT LIKE '%@%'").await,
        1
    );
    let again = e.post(Some(&w), ASSIGN, body).await.ok();
    assert_eq!(again["assigned"], 0);
    assert_eq!(again["skipped"]["has_tag"], 1, "{again}");

    assert_eq!(
        e.send_to_tag(&w, tag, "Shop offen").await,
        ["ok@example.test"]
    );
    // The detail page and the download never call it a confirmed consent.
    let detail = e
        .get(Some(&w), &format!("/admin/api/recipients/{}", ids[0]))
        .await
        .ok();
    assert_eq!(
        detail["vormerkungen"][0]["confirmed_at"],
        Value::Null,
        "{detail}"
    );
    assert_eq!(
        detail["vormerkungen"][0]["ohne_bestaetigung"], true,
        "{detail}"
    );
    let w = e.sitzung(w.id).await;
    let csv = e.get(Some(&w), "/admin/api/recipients.csv").await;
    assert!(
        csv.body
            .lines()
            .any(|l| l.starts_with("ok@example.test;") && l.ends_with(";Shop (ohne Bestätigung)")),
        "{}",
        csv.body
    );
}

#[tokio::test]
async fn the_internal_default_newsletter_name_is_never_shown_as_a_tag() {
    let e = env().await;
    let w = e.verwalter().await;
    let targets = e
        .get(Some(&w), "/admin/api/tag-assignments/targets")
        .await
        .ok();
    assert_eq!(
        targets[0],
        json!({"newsletter": true, "name": "Newsletter"}),
        "{targets}"
    );
}

#[tokio::test]
async fn assigning_a_tag_never_sends_a_mail_and_never_waits_for_a_click() {
    let e = env().await;
    let w = e.verwalter().await;
    let tag = e.tag(&w, "Shop").await;
    let ids = mixed(&e).await;
    e.weiter(Duration::minutes(16));
    let before = e.delivered().await.len();

    // A tag has no confirmation by mail: asking for one is refused, in the administration and for the assistant.
    let body = json!({"target": {"tag_id": tag}, "confirmation": "email", "contacts": ids});
    let refused = e.post(Some(&w), ASSIGN, body.clone()).await;
    assert_eq!(
        refused.status,
        StatusCode::UNPROCESSABLE_ENTITY,
        "{}",
        refused.body
    );
    let (error, _, text) = e
        .mcp(
            Some(w.id),
            "tag_setzen",
            json!({"email": "ok@example.test", "tag": "shop", "aktiv": true, "confirmation": "email"}),
        )
        .await;
    assert!(error, "{text}");
    assert!(text.contains("keine Bestätigungs-Mail"), "{text}");

    // Without a word on the confirmation the tag applies at once; nobody gets a mail, nobody waits.
    let done = e
        .post(
            Some(&w),
            ASSIGN,
            json!({"target": {"tag_id": tag}, "confirmation": "none", "contacts": ids}),
        )
        .await
        .ok();
    assert_eq!(done["queued"], 0, "{done}");
    assert_eq!(done["assigned"], 1, "{done}");
    assert_eq!(done["skipped"]["unconfirmed"], 1, "{done}");
    assert_eq!(e.delivered().await.len(), before, "no mail for a tag");
    assert_eq!(e.zahl("SELECT COUNT(*) FROM confirmation_queue").await, 0);
    assert_eq!(
        e.send_to_tag(&w, tag, "Shop offen").await,
        ["ok@example.test"],
        "reaches at once"
    );
    // The assistant gets the same without naming the confirmation.
    let before = e.delivered().await.len();
    let (error, _, text) = e
        .mcp(
            Some(w.id),
            "tag_setzen",
            json!({"email": "ok@example.test", "tag": "shop", "aktiv": true}),
        )
        .await;
    assert!(!error, "{text}");
    assert_eq!(e.delivered().await.len(), before, "still no mail");
}

#[tokio::test]
async fn newsletter_tag_is_the_subscription_itself() {
    let e = env().await;
    let w = e.verwalter().await;
    let shop = e.tag(&w, "Shop").await;
    // A person who is only noted with a tag, without the newsletter.
    let interested = e.noted_only("interested@example.test", "shop").await;
    let left = e.subscriber("left@example.test").await;
    e.st.abmelden_im_umfang(left, &newsletter::permissions::Scope::All, e.t())
        .await
        .unwrap();
    let _ = shop;
    let targets = e.get(Some(&w), &format!("{ASSIGN}/targets")).await.ok();
    assert_eq!(targets[0]["newsletter"], true, "{targets}");

    let body = json!({"target": {"newsletter": true}, "confirmation": "none", "contacts": [interested, left]});
    let done = e.post(Some(&w), ASSIGN, body).await.ok();
    assert_eq!(done["assigned"], 1, "{done}");
    assert_eq!(done["skipped"]["unsubscribed"], 1, "{done}");
    let c =
        e.st.contact_by_email("interested@example.test")
            .await
            .unwrap();
    assert_eq!(c.status, "subscribed");
    assert_eq!(c.confirmed_at, None, "never shown as confirmed consent");
    assert_eq!(
        e.zahl("SELECT COUNT(*) FROM contacts c JOIN abos a ON a.contact_id = c.id WHERE c.email = 'interested@example.test' AND a.status = 'subscribed' AND a.ohne_bestaetigung = 1").await,
        1,
        "one assignment: the subscription"
    );
    let list = e
        .get(Some(&w), "/admin/api/recipients?suche=interested")
        .await
        .ok();
    let tags = &list["empfaenger"][0]["tags"];
    assert_eq!(tags[0]["newsletter"], true, "{list}");
    assert_eq!(tags[0]["state"], "active", "{list}");
    assert_eq!(
        list["empfaenger"][0]["herkunft_text"], "Ohne Bestätigung zugeordnet",
        "{list}"
    );

    // Removed as a mistake: can be set again, this time with a mail.
    let url = format!("/admin/api/recipients/{interested}/tags");
    e.post(
        Some(&w),
        &url,
        json!({"newsletter_tag": true, "aktiv": false, "reason": "wrong"}),
    )
    .await
    .ok();
    assert_eq!(
        e.st.contact_by_email("interested@example.test")
            .await
            .unwrap()
            .status,
        "ohne"
    );
    e.weiter(Duration::minutes(16));
    let done = e
        .post(Some(&w), ASSIGN, json!({"target": {"newsletter": true}, "confirmation": "email", "contacts": [interested]}))
        .await
        .ok();
    assert_eq!(done["queued"], 1, "{done}");
    let mails = e.delivered().await;
    let confirm = &mails.last().unwrap().body;
    let link = confirm.split("/confirm?token=").nth(1).unwrap();
    let link: String = link.chars().take(43).collect();
    let list = e
        .get(Some(&w), "/admin/api/recipients?suche=interested")
        .await
        .ok();
    assert_eq!(
        list["empfaenger"][0]["tags"][0]["state"], "waiting",
        "{list}"
    );
    e.st.confirm(&link, e.t(), "192.0.2.1").await.unwrap();
    assert_eq!(
        e.st.contact_by_email("interested@example.test")
            .await
            .unwrap()
            .status,
        "subscribed"
    );

    // "Does not want this any more" counts as unsubscribing and can end every tag too.
    e.post(
        Some(&w),
        &url,
        json!({"newsletter_tag": true, "aktiv": false, "reason": "unwanted", "all": true}),
    )
    .await
    .ok();
    assert_eq!(
        e.st.contact_by_email("interested@example.test")
            .await
            .unwrap()
            .status,
        "unsubscribed"
    );
    assert_eq!(e.zahl("SELECT COUNT(*) FROM contact_tags").await, 0);
    let again = e
        .post(
            Some(&w),
            ASSIGN,
            json!({"target": {"tag_id": shop}, "confirmation": "none", "contacts": [interested]}),
        )
        .await
        .ok();
    assert_eq!(again["skipped"]["unsubscribed"], 1, "{again}");
}

#[tokio::test]
async fn failed_confirmation_mails_are_listed_and_can_be_sent_again() {
    let e = env().await;
    let w = e.verwalter().await;
    e.tag(&w, "Shop").await;
    let ok = e.noted_only("ok@example.test", "shop").await;
    e.weiter(Duration::minutes(16));
    let body = json!({"target": {"newsletter": true}, "confirmation": "email", "contacts": [ok]});
    e.post(Some(&w), ASSIGN, body).await.ok();
    e.mail.refuse("ok@example.test");
    e.delivered().await;
    let failed = e.get(Some(&w), &format!("{ASSIGN}/failed")).await.ok();
    assert_eq!(failed[0]["email"], "ok@example.test", "{failed}");
    e.mail.refuse("");
    let again = e
        .post(Some(&w), &format!("{ASSIGN}/retry"), json!({}))
        .await
        .ok();
    assert_eq!(again["queued"], 1, "{again}");
    assert!(
        e.subjects_to("ok@example.test")
            .await
            .iter()
            .any(|s| s.contains("bestätigen")),
        "the newsletter confirmation goes out again"
    );
    let failed = e.get(Some(&w), &format!("{ASSIGN}/failed")).await.ok();
    assert_eq!(failed, json!([]));
}

#[tokio::test]
async fn assignments_need_rights_and_stay_within_the_customer() {
    let e = env().await;
    let w = e.verwalter().await;
    let tag = e.tag(&w, "Shop").await;
    let ok = e.subscriber("ok@example.test").await;
    let reader = e.mit_rechten("Leser", &["kontakte.lesen"]).await;
    let body = json!({"target": {"tag_id": tag}, "confirmation": "none", "contacts": [ok]});
    for uri in [
        ASSIGN.to_string(),
        format!("{ASSIGN}/preview"),
        format!("{ASSIGN}/retry"),
    ] {
        let r = e.post(Some(&reader), &uri, body.clone()).await;
        assert_eq!(r.status, StatusCode::FORBIDDEN, "{uri}: {}", r.body);
    }
    // A foreign contact id matches nothing.
    let r = e
        .post(
            Some(&w),
            ASSIGN,
            json!({"target": {"tag_id": tag}, "confirmation": "none", "contacts": [999999]}),
        )
        .await
        .ok();
    assert_eq!(
        (r["matched"].clone(), r["assigned"].clone()),
        (json!(0), json!(0)),
        "{r}"
    );
    // All hits of a filter, without naming ids.
    let r = e
        .post(
            Some(&w),
            ASSIGN,
            json!({"target": {"tag_id": tag}, "confirmation": "none", "filter": {"suche": "ok@"}}),
        )
        .await
        .ok();
    assert_eq!(r["assigned"], 1, "{r}");
}

#[tokio::test]
async fn groups_only_order_and_never_change_who_gets_a_mail() {
    let e = env().await;
    let w = e.verwalter().await;
    let tag = e.tag(&w, "Shop").await;
    let ok = e.subscriber("ok@example.test").await;
    let other = e.subscriber("other@example.test").await;
    e.post(
        Some(&w),
        ASSIGN,
        json!({"target": {"tag_id": tag}, "confirmation": "none", "contacts": [ok]}),
    )
    .await
    .ok();
    const GROUPS: &str = "/admin/api/contact-groups";
    let group = e
        .post(Some(&w), GROUPS, json!({"name": "Verein"}))
        .await
        .ok()["id"]
        .as_u64()
        .unwrap();
    let dup = e.post(Some(&w), GROUPS, json!({"name": "verein"})).await;
    assert_eq!(dup.status, StatusCode::CONFLICT, "{}", dup.body);
    let n = e
        .post(
            Some(&w),
            &format!("{GROUPS}/{group}/members"),
            json!({"contacts": [ok, other, 999999], "active": true}),
        )
        .await
        .ok();
    assert_eq!(n["changed"], 2, "{n}");
    e.post(
        Some(&w),
        &format!("{GROUPS}/{group}"),
        json!({"name": "Vereine"}),
    )
    .await
    .ok();
    let list = e.get(Some(&w), GROUPS).await.ok();
    assert_eq!(
        (list[0]["name"].clone(), list[0]["count"].clone()),
        (json!("Vereine"), json!(2)),
        "{list}"
    );
    assert_eq!(
        e.send_to_tag(&w, tag, "Shop offen").await,
        ["ok@example.test"]
    );
    let reader = e.mit_rechten("Leser", &["kontakte.lesen"]).await;
    let r = e.post(Some(&reader), GROUPS, json!({"name": "Nein"})).await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "{}", r.body);
    e.post(Some(&w), &format!("{GROUPS}/{group}/delete"), json!({}))
        .await
        .ok();
    assert_eq!(
        e.zahl("SELECT COUNT(*) FROM contacts").await,
        2,
        "no address is deleted"
    );
    assert_eq!(e.get(Some(&w), GROUPS).await.ok(), json!([]));
}

#[tokio::test]
async fn assistant_sets_tags_and_groups_with_the_same_rules() {
    let e = env().await;
    let w = e.verwalter().await;
    let _ = e.tag(&w, "Shop").await;
    e.subscriber("ok@example.test").await;
    // A tag never has a mail of its own: it is set at once and nothing is sent.
    let args = json!({"email": "ok@example.test", "tag": "shop", "aktiv": true});
    let (err, d, text) = e.mcp(None, "tag_setzen", args).await;
    assert!(!err, "{text}");
    assert_eq!(
        (d["mails"].clone(), d["executed"].clone()),
        (json!(0), json!(true)),
        "{text}"
    );
    newsletter::versand::run_once(
        &e.st,
        &*e.mail,
        &aufbau::settings(PUBLIC),
        chrono::Utc::now(),
    )
    .await
    .unwrap();
    assert!(
        e.sent().await.iter().all(|m| m.to != "ok@example.test"),
        "no mail for a tag"
    );
    assert_eq!(
        e.zahl("SELECT COUNT(*) FROM contact_tags").await,
        1,
        "the tag is set"
    );
    let (err, _, text) = e
        .mcp(None, "tag_setzen", json!({"addresses": ["ok@example.test"], "newsletter_tag": true, "aktiv": false, "reason": "wrong"}))
        .await;
    assert!(!err, "{text}");
    assert_eq!(
        text,
        "ok@example.test wurde als falsch zugeordnet vom Newsletter entfernt und bekommt ihn nicht."
    );
    assert_eq!(
        e.st.contact_by_email("ok@example.test")
            .await
            .unwrap()
            .status,
        "ohne"
    );

    let (err, d, text) = e.mcp(None, "group_save", json!({"name": "Presse"})).await;
    assert!(!err, "{text}");
    let group = d["id"].as_u64().unwrap();
    let (err, _, text) = e
        .mcp(
            None,
            "group_members",
            json!({"group": "Presse", "addresses": ["ok@example.test"], "active": true}),
        )
        .await;
    assert!(!err, "{text}");
    let (err, d, text) = e.mcp(None, "groups", json!({})).await;
    assert!(!err, "{text}");
    assert_eq!(d["groups"][0]["id"], group);
    assert_eq!(d["groups"][0]["count"], 1);
    let (err, _, text) = e
        .mcp(None, "group_delete", json!({"group": "Presse"}))
        .await;
    assert!(!err, "{text}");
}

// ---------------------------------------------------------------- A tag is a recipient filter (card 5D74036B)

/// Imports subscribers with the tag through the real Mailchimp import.
async fn import_tagged(e: &Env, addresses: &[&str], tag: &str) {
    let mut csv = String::from("Email Address,OPTIN_TIME,CONFIRM_TIME,TAGS\n");
    for a in addresses {
        csv.push_str(&format!(
            "{a},2024-07-01 12:00:00,2024-07-01 12:05:00,{tag}\n"
        ));
    }
    let file = import::lesen(
        import::Art::Angemeldet,
        "a.csv",
        csv.as_bytes(),
        chrono_tz::UTC,
    )
    .unwrap();
    let options = import::Optionen {
        einwilligung_version: "mailchimp-import".into(),
        ohne_bestaetigung_ueberspringen: false,
        ausfuehren: true,
        umfang: newsletter::permissions::Scope::All,
        ziel: None,
        tags: import::TagRights::ALL,
    };
    import::importieren(&e.st, vec![file], &options, e.t())
        .await
        .unwrap();
}

/// The link of a subscriber's mail, without the token's length being fixed.
fn newsletter_token(body: &str) -> String {
    let marker = format!("{PUBLIC}/unsubscribe?token=");
    let rest = body
        .split_once(&marker)
        .unwrap_or_else(|| panic!("no unsubscribe link: {body}"))
        .1;
    rest.split_whitespace().next().unwrap().to_string()
}

/// Status of the person and how many tags they still have.
async fn gone(e: &Env, email: &str) -> (String, i64) {
    sqlx::query_as(
        "SELECT c.status, (SELECT COUNT(*) FROM contact_tags ct WHERE ct.contact_id = c.id) FROM contacts c WHERE c.email = ?",
    )
    .bind(email)
    .fetch_one(e.st.pool())
    .await
    .unwrap()
}

async fn one_click(e: &Env, path: String) -> Resp {
    e.send(
        Request::builder()
            .method("POST")
            .uri(path)
            .header("content-type", "application/x-www-form-urlencoded")
            .body(Body::from("List-Unsubscribe=One-Click"))
            .unwrap(),
    )
    .await
}

#[tokio::test]
async fn a_tag_reaches_every_subscriber_who_has_it_whatever_its_origin() {
    let e = env().await;
    let w = e.verwalter().await;
    let tag = e.tag(&w, "Kurse").await;
    let other = e.tag(&w, "Sonstiges").await;
    import_tagged(&e, &["imported@example.test", "gone@example.test"], "Kurse").await;
    let gone = e.st.contact_by_email("gone@example.test").await.unwrap();
    e.st.unsubscribe(gone.unsubscribe_token.as_deref().unwrap(), e.t())
        .await
        .unwrap();
    let hand = e.subscriber("hand@example.test").await;
    e.legacy_hand_tag(hand, tag).await;
    e.subscriber("self@example.test").await;
    e.eingetragen("self@example.test", "kurse").await;
    e.eingetragen("interested@example.test", "kurse").await;
    e.subscriber("untagged@example.test").await;
    // Signed up through a form for another tag: a subscriber, so the tag set by hand counts.
    e.eingetragen("other-only@example.test", "sonstiges").await;
    let only = e.id("other-only@example.test").await;
    e.legacy_hand_tag(only, tag).await;
    // Not yet confirmed.
    e.anmeldung("pending@example.test").await;
    let pending = e.id("pending@example.test").await;
    e.legacy_hand_tag(pending, tag).await;
    assert_ne!(tag, other);

    let choices = e.get(Some(&w), "/admin/api/campaigns/tags").await.ok();
    assert_eq!(
        choices["tags"][0],
        json!({"id": tag, "name": "Kurse", "recipients": 5, "without_proof": 2})
    );

    let draft = json!({"betreff": "Shop offen", "text": "Wir sind da.", "html": "<p>Wir sind da.</p>", "tags": [tag]});
    let id = e
        .post(Some(&w), "/admin/api/campaigns", draft.clone())
        .await
        .ok()["id"]
        .as_u64()
        .unwrap();
    let d = e
        .get(Some(&w), &format!("/admin/api/campaigns/{id}"))
        .await
        .ok();
    assert_eq!(
        (&d["empfaenger_bei_freigabe"], &d["without_proof"]),
        (&json!(5), &json!(2))
    );

    // Preview and test mail show the footer a subscriber gets: the tag is only a filter.
    let p = e
        .post(Some(&w), "/admin/api/campaigns/preview", draft)
        .await
        .ok();
    let text = p["text"].as_str().unwrap();
    assert!(text.contains("abonniert haben"), "{text}");
    assert!(!text.contains("eingetragen"), "{text}");
    let (code, test_mail) = test_and_code(&e, &w, id).await;
    assert!(
        test_mail.body.contains("an 5 Personen mit dem Tag „Kurse“"),
        "{}",
        test_mail.body
    );
    assert!(
        test_mail.body.contains("abonniert haben"),
        "{}",
        test_mail.body
    );
    assert!(!test_mail.body.contains("token="), "{}", test_mail.body);

    // The assistant says the same number.
    let (err, _, text) = e
        .mcp(
            None,
            "entwurf_speichern",
            json!({"betreff": "Über MCP", "text": "x", "tags": ["Kurse"]}),
        )
        .await;
    assert!(!err, "{text}");
    assert!(text.contains("5 Personen mit dem Tag „Kurse“"), "{text}");
    assert!(text.contains("2 weitere Personen"), "{text}");

    let released = e
        .post(
            Some(&w),
            &format!("/admin/api/campaigns/{id}/release"),
            json!({"code": code}),
        )
        .await
        .ok();
    assert_eq!(released["sendungen"], 5);
    let mails = run_delivery(&e).await;
    assert_eq!(
        recipients_of(&mails),
        [
            "hand@example.test",
            "imported@example.test",
            "interested@example.test",
            "other-only@example.test",
            "self@example.test"
        ]
    );
    let mail_to = |who: &str| mails.iter().find(|m| m.to == who).unwrap();
    for who in [
        "imported@example.test",
        "hand@example.test",
        "other-only@example.test",
    ] {
        let m = mail_to(who);
        assert!(m.body.contains("abonniert haben"), "{}", m.body);
        assert!(!m.body.contains("/preregistration/"), "{}", m.body);
        assert!(!m.body.contains("Kurse"), "{}", m.body);
        newsletter_token(&m.body);
    }
    for who in ["self@example.test", "interested@example.test"] {
        let m = mail_to(who);
        assert!(m.body.contains("für „Kurse“ eingetragen"), "{}", m.body);
        assert!(
            m.body.contains("/preregistration/unsubscribe?token="),
            "{}",
            m.body
        );
    }

    // Unsubscribing from the newsletter in a tag mail ends the sends to the tag, too.
    let t = newsletter_token(&mail_to("imported@example.test").body);
    let r = one_click(&e, format!("/unsubscribe?token={t}")).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    assert_eq!(
        e.send_to_tag(&w, tag, "Zweiter").await,
        [
            "hand@example.test",
            "interested@example.test",
            "other-only@example.test",
            "self@example.test"
        ]
    );
}

/// The rows as the import of v0.14.0 wrote them: nothing has to be imported again.
#[tokio::test]
async fn tags_imported_by_the_previous_version_count_after_the_update() {
    let e = env().await;
    let w = e.verwalter().await;
    let tag = e.tag(&w, "Kurse").await;
    for sql in [
        "INSERT INTO contacts (mandant_id, email, status, source, unsubscribe_token) \
         VALUES (1, 'old-import@example.test', 'subscribed', 'mailchimp-import', 'old-token')",
        "INSERT INTO abos (contact_id, newsletter_id, status, source, unsubscribe_token) \
         SELECT c.id, n.id, 'subscribed', 'mailchimp-import', c.unsubscribe_token FROM contacts c \
         JOIN newsletters n ON n.mandant_id = c.mandant_id",
        "INSERT INTO contact_tags (contact_id, tag_id, seit, herkunft) \
         SELECT c.id, t.id, '2026-12-20 17:00:00', 'import' FROM contacts c JOIN tags t ON t.mandant_id = c.mandant_id",
    ] {
        sqlx::query(sql).execute(e.st.pool()).await.unwrap();
    }
    assert_eq!(
        e.send_to_tag(&w, tag, "Nach dem Update").await,
        ["old-import@example.test"]
    );
}

#[tokio::test]
async fn leaving_a_tag_mail_removes_every_tag_that_would_bring_it_again() {
    let e = env().await;
    let w = e.verwalter().await;
    let shop = e.tag(&w, "Shop").await;
    let courses = e.tag(&w, "Kurse").await;
    // Two subscribers (one signed up through the shop form only), both entered themselves for the shop and carry a
    // hand-set tag.
    e.subscriber("self@example.test").await;
    e.eingetragen("self@example.test", "shop").await;
    e.eingetragen("interested@example.test", "shop").await;
    for who in ["self@example.test", "interested@example.test"] {
        let id = e.id(who).await;
        e.legacy_hand_tag(id, courses).await;
    }
    let id =
        e.st.create_campaign("Shop offen", "Text", None, e.t())
            .await
            .unwrap();
    e.st.set_campaign_tags(
        id,
        &newsletter::versand::TagSet::legacy(&[shop, courses], false),
    )
    .await
    .unwrap();
    e.st.approve_campaign(id, e.t()).await.unwrap();
    let mails = e.delivered().await;
    for who in ["self@example.test", "interested@example.test"] {
        let m = mails
            .iter()
            .find(|m| m.to == who && m.subject == "Shop offen")
            .unwrap();
        let link = format!("{}.{id}", token(&m.body, "unsubscribe"));
        if who == "self@example.test" {
            let page = e
                .get(
                    None,
                    &format!("/api/preregistration/unsubscribe?token={link}"),
                )
                .await
                .ok();
            assert_eq!(page["tag"], "Kurse und Shop");
        }
        let r = e
            .post(
                None,
                "/api/preregistration/unsubscribe",
                json!({"token": link}),
            )
            .await;
        assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    }
    assert!(
        e.send_to_tag(&w, courses, "Kurse danach").await.is_empty(),
        "nobody may get mail again"
    );
    let status = |who: &'static str| {
        let e = &e;
        async move { e.st.contact_by_email(who).await.unwrap().status }
    };
    assert_eq!(status("self@example.test").await, "subscribed");
    // A person who signed up through a form is a subscriber: every tag that would bring the mail again goes.
    assert_eq!(
        e.zahl(
            "SELECT COUNT(*) FROM contact_tags ct JOIN contacts c ON c.id = ct.contact_id \
             WHERE c.email = 'interested@example.test'"
        )
        .await,
        0
    );
}

/// With several newsletters the way out of a tag mail ends the newsletter that mail belongs to; the others stay and are
/// named, on the page, for mail programs and on the customer's website.
#[tokio::test]
async fn the_way_out_of_a_tag_mail_ends_the_newsletter_it_belongs_to() {
    let e = env().await;
    let w = e.verwalter().await;
    let tag = e.tag(&w, "Kurse").await;
    let people = [
        "page@example.test",
        "program@example.test",
        "site@example.test",
    ];
    for who in people {
        e.subscriber(who).await;
        e.eingetragen(who, "kurse").await;
    }
    for sql in [
        "INSERT INTO newsletters (mandant_id, kennung, name, standard, akzentfarbe, ueberschrift, einleitung, knopf, thema, \
         rueckmeldung_an, pruefadressen) SELECT mandant_id, 'zweiter', 'Zweiter', NULL, akzentfarbe, ueberschrift, einleitung, \
         knopf, thema, rueckmeldung_an, pruefadressen FROM newsletters WHERE standard = 1",
        "INSERT INTO abos (contact_id, newsletter_id, status, unsubscribe_token) SELECT c.id, n.id, 'subscribed', \
         CONCAT('second-', c.id) FROM contacts c JOIN newsletters n ON n.kennung = 'zweiter'",
    ] {
        sqlx::query(sql).execute(e.st.pool()).await.unwrap();
    }
    let id =
        e.st.create_campaign("Shop offen", "Text", None, e.t())
            .await
            .unwrap();
    sqlx::query("UPDATE campaigns SET newsletter_id = (SELECT id FROM newsletters WHERE kennung = 'zweiter') WHERE id = ?")
        .bind(id)
        .execute(e.st.pool())
        .await
        .unwrap();
    e.st.set_campaign_tags(id, &newsletter::versand::TagSet::legacy(&[tag], false))
        .await
        .unwrap();
    e.st.approve_campaign(id, e.t()).await.unwrap();
    let mails = e.delivered().await;
    let link = |who: &str| {
        let m = mails
            .iter()
            .find(|m| m.to == who && m.subject == "Shop offen")
            .unwrap();
        assert!(m.body.contains("Von „Zweiter“ abmelden: "), "{}", m.body);
        format!("{}.{id}", token(&m.body, "unsubscribe"))
    };

    let t = link(people[0]);
    let page = e
        .get(None, &format!("/api/unsubscribe?token={t}"))
        .await
        .ok();
    assert_eq!(page["newsletter"], "Zweiter");
    let r = e
        .post(None, "/api/unsubscribe", json!({"token": t}))
        .await
        .ok();
    assert_eq!(r["newsletter"], "Zweiter");
    assert_eq!(r["weitere"].as_array().unwrap().len(), 1, "{r}");

    let r = one_click(
        &e,
        format!("/preregistration/unsubscribe?token={}", link(people[1])),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    assert!(
        r.body
            .contains("Von „Zweiter“ bekommen Sie keine E-Mails mehr."),
        "{}",
        r.body
    );

    for run in [false, true] {
        let r = e
            .signiert(
                "/api/website/link",
                json!({"action": "unsubscribe", "token": link(people[2]), "run": run, "reader_ip": "192.0.2.9"}),
            )
            .await;
        assert_eq!(r.ok()["result"], if run { "unsubscribed" } else { "valid" });
    }
    for who in people {
        assert_eq!(gone(&e, who).await, ("subscribed".into(), 0), "{who}");
        let ended: String = sqlx::query_scalar(
            "SELECT GROUP_CONCAT(a.status ORDER BY a.newsletter_id) FROM abos a JOIN contacts c ON c.id = a.contact_id WHERE c.email = ?",
        )
        .bind(who)
        .fetch_one(e.st.pool())
        .await
        .unwrap();
        assert_eq!(ended, "subscribed,unsubscribed", "{who}");
    }
}

#[tokio::test]
async fn a_tag_send_reaches_only_subscribers_of_its_newsletter() {
    let e = env().await;
    let w = e.verwalter().await;
    let tag = e.tag(&w, "Kurse").await;
    import_tagged(&e, &["first@example.test", "second@example.test"], "Kurse").await;
    for sql in [
        "INSERT INTO newsletters (mandant_id, kennung, name, standard, akzentfarbe, ueberschrift, einleitung, knopf, thema, \
         rueckmeldung_an, pruefadressen) SELECT mandant_id, 'zweiter', 'Zweiter', NULL, akzentfarbe, ueberschrift, einleitung, \
         knopf, thema, rueckmeldung_an, pruefadressen FROM newsletters WHERE standard = 1",
        // second@ moves to the second newsletter.
        "UPDATE abos a JOIN contacts c ON c.id = a.contact_id JOIN newsletters n ON n.kennung = 'zweiter' \
         SET a.newsletter_id = n.id WHERE c.email = 'second@example.test'",
    ] {
        sqlx::query(sql).execute(e.st.pool()).await.unwrap();
    }
    assert_eq!(
        e.send_to_tag(&w, tag, "Nur der erste").await,
        ["first@example.test"]
    );
}

/// A signup through a form with a tag is a signup for the newsletter (HITL 20.12.): the person is a subscriber with the
/// tag, a send to everybody reaches them, and leaving the newsletter ends every send, tag sends included.
#[tokio::test]
async fn a_form_signup_with_a_tag_is_a_subscriber_and_leaving_ends_every_send() {
    let e = env().await;
    let w = e.verwalter().await;
    let tag = e.tag(&w, "Shop").await;
    e.eingetragen("form@example.test", "shop").await;
    e.eingetragen("other@example.test", "shop").await;

    let c = e.st.contact_by_email("form@example.test").await.unwrap();
    assert_eq!(c.status, "subscribed");
    assert!(c.confirmed_at.is_some());
    assert_eq!(
        e.zahl("SELECT COUNT(*) FROM abos WHERE status = 'subscribed'")
            .await,
        2
    );
    let list = e
        .get(Some(&w), "/admin/api/recipients?status=subscribed")
        .await
        .ok();
    assert_eq!(list["empfaenger"].as_array().unwrap().len(), 2, "{list}");

    // A send to the tag reaches both.
    assert_eq!(
        e.send_to_tag(&w, tag, "Mit Tag").await,
        ["form@example.test", "other@example.test"]
    );

    // Leaving the newsletter: nothing reaches this person any more, also not a send to the tag.
    e.st.unsubscribe(c.unsubscribe_token.as_deref().unwrap(), e.t())
        .await
        .unwrap();
    assert_eq!(
        e.send_to_tag(&w, tag, "Nach dem Abmelden").await,
        ["other@example.test"]
    );
    // Entering a form with a tag again is a new signup for the newsletter: one confirmation mail, and until the
    // click the person stays left. The tag is no reason to sign anybody up without it.
    e.tag(&w, "Kurs").await;
    e.weiter(Duration::minutes(16));
    e.vormerken("form@example.test", "kurs").await.ok();
    assert_eq!(
        e.st.contact_by_email("form@example.test")
            .await
            .unwrap()
            .status,
        "unsubscribed"
    );
    let mails = mails_to(&e, "form@example.test").await;
    assert!(
        mails.last().unwrap().body.contains("/confirm?token="),
        "{mails:#?}"
    );
    let click = confirm_token(&mails.last().unwrap().body);
    e.post(None, "/api/confirm", json!({"token": click}))
        .await
        .ok();
    assert_eq!(
        e.st.contact_by_email("form@example.test")
            .await
            .unwrap()
            .status,
        "subscribed"
    );
}

/// The rows before this version: whoever entered a tag through a form and confirmed it, but stayed „ohne“, becomes a
/// subscriber. Not touched: the unconfirmed, who left, were cleaned, a staff member noted or took the entry back.
#[tokio::test]
async fn the_update_makes_confirmed_tag_entries_subscribers_and_leaves_everybody_else_alone() {
    let e = env().await;
    let w = e.verwalter().await;
    e.tag(&w, "Shop").await;
    let mut sql = vec![];
    for (mail, status, version, confirmed, withdrawn) in [
        ("confirmed", "ohne", "v-7", true, false),
        ("unconfirmed", "ohne", "v-7", false, false),
        ("staff", "ohne", "staff", false, false),
        ("withdrawn", "ohne", "v-7", true, true),
        ("left", "unsubscribed", "v-7", true, false),
        ("cleaned", "cleaned", "v-7", true, false),
    ] {
        sql.push(format!(
            "INSERT INTO contacts (mandant_id, email, status, source) VALUES (1, '{mail}@example.test', '{status}', 'x')"
        ));
        sql.push(format!(
            "INSERT INTO abos (contact_id, newsletter_id, status) SELECT c.id, n.id, IF(c.status = 'cleaned', 'unsubscribed', c.status) \
             FROM contacts c JOIN newsletters n ON n.mandant_id = c.mandant_id WHERE c.email = '{mail}@example.test'"
        ));
        sql.push(format!(
            "INSERT INTO contact_tags (contact_id, tag_id, seit, herkunft) SELECT c.id, t.id, '2026-12-01 10:00:00', 'formular' \
             FROM contacts c JOIN tags t ON t.mandant_id = c.mandant_id WHERE c.email = '{mail}@example.test'"
        ));
        sql.push(format!(
            "INSERT INTO tag_anmeldungen (mandant_id, tag_id, tag_name, contact_id, email, token, einwilligung_version, quelle, \
             signup_at, expires_at, confirmed_at, confirm_ip, widerrufen_at, ohne_bestaetigung) \
             SELECT 1, t.id, t.name, c.id, c.email, SUBSTR(CONCAT('{mail}', REPEAT('x', 43)), 1, 43), '{version}', 'shop', \
             '2026-12-01 10:00:00', '2026-12-08 10:00:00', {}, '192.0.2.1', {}, 0 \
             FROM contacts c JOIN tags t ON t.mandant_id = c.mandant_id WHERE c.email = '{mail}@example.test'",
            if confirmed { "'2026-12-01 10:05:00'" } else { "NULL" },
            if withdrawn { "'2026-12-02 10:00:00'" } else { "NULL" },
        ));
    }
    for q in sql {
        sqlx::query(sqlx::AssertSqlSafe(q))
            .execute(e.st.pool())
            .await
            .unwrap();
    }
    // The temporary table of the migration lives on one connection.
    let mut conn = e.st.pool().acquire().await.unwrap();
    for statement in include_str!("../migrations/0062_tag_signups_subscribe.sql")
        .split(';')
        .filter(|s| {
            s.lines()
                .any(|l| !l.trim().is_empty() && !l.trim().starts_with("--"))
        })
    {
        sqlx::query(sqlx::AssertSqlSafe(statement.to_string()))
            .execute(&mut *conn)
            .await
            .unwrap();
    }
    drop(conn);
    let status = |mail: &'static str| {
        let e = &e;
        async move {
            let c =
                e.st.contact_by_email(&format!("{mail}@example.test"))
                    .await
                    .unwrap();
            let abo: String = sqlx::query_scalar(
                "SELECT a.status FROM abos a JOIN contacts c ON c.id = a.contact_id WHERE c.email = ?",
            )
            .bind(&c.email)
            .fetch_one(e.st.pool())
            .await
            .unwrap();
            (
                c.status,
                abo,
                c.confirmed_at.is_some(),
                c.unsubscribe_token.map(|t| t.len()),
            )
        }
    };
    assert_eq!(
        status("confirmed").await,
        ("subscribed".into(), "subscribed".into(), true, Some(43))
    );
    for (mail, now) in [
        ("unconfirmed", "ohne"),
        ("staff", "ohne"),
        ("withdrawn", "ohne"),
        ("left", "unsubscribed"),
        ("cleaned", "cleaned"),
    ] {
        assert_eq!(status(mail).await.0, now, "{mail} is not touched");
    }
    assert_eq!(
        e.zahl("SELECT COUNT(*) FROM contacts WHERE status = 'subscribed'")
            .await,
        1
    );
}

/// Mails to one address, newest last.
async fn mails_to(e: &Env, email: &str) -> Vec<Mail> {
    e.sent()
        .await
        .into_iter()
        .filter(|m| m.to == email)
        .collect()
}

/// A confirmed subscriber who enters another tag through a form: no confirmation mail, the tag is set at once and a
/// short info mail says so. The answer of the form is the same as for a new address.
#[tokio::test]
async fn a_subscriber_entering_a_new_tag_gets_an_info_mail_and_the_tag() {
    let e = env().await;
    let w = e.verwalter().await;
    e.tag(&w, "Shop").await;
    let course = e.tag(&w, "Kurs").await;
    e.eingetragen("a@example.test", "shop").await;
    let before = mails_to(&e, "a@example.test").await.len();

    e.weiter(Duration::minutes(16));
    let known = e.vormerken("a@example.test", "kurs").await;
    let unknown = e.vormerken("new@example.test", "kurs").await;
    assert_eq!(known.status, unknown.status);
    assert_eq!(known.json(), unknown.json(), "the answer must not tell");

    let mails = mails_to(&e, "a@example.test").await;
    assert_eq!(mails.len(), before + 1, "{mails:#?}");
    let info = mails.last().unwrap();
    assert!(
        info.body.contains("Sie sind bereits angemeldet"),
        "{}",
        info.body
    );
    assert!(
        info.body.contains("zusätzlich Informationen zu Kurs"),
        "{}",
        info.body
    );
    assert!(
        !info.body.contains("/preregistration/confirm"),
        "{}",
        info.body
    );
    // The tag is set and carries its proof, without another confirmation.
    let c = e.st.contact_by_email("a@example.test").await.unwrap();
    assert_eq!(c.status, "subscribed");
    assert_eq!(
        e.zahl(
            "SELECT COUNT(*) FROM contact_tags ct JOIN contacts c ON c.id = ct.contact_id \
                WHERE c.email = 'a@example.test'"
        )
        .await,
        2
    );
    assert_eq!(
        e.send_to_tag(&w, course, "Kurs-Post").await,
        ["a@example.test"]
    );
    // The new address gets the one confirmation mail of the newsletter, none of the tag.
    let theirs = mails_to(&e, "new@example.test").await;
    assert_eq!(theirs.len(), 1);
    assert!(theirs[0].body.contains("/confirm?token="));
    assert!(!theirs[0].body.contains("/preregistration/confirm"));
}

/// The same tag again: only „Sie sind bereits angemeldet.“, nothing new is promised.
#[tokio::test]
async fn a_subscriber_entering_the_same_tag_again_gets_the_short_info_mail() {
    let e = env().await;
    let w = e.verwalter().await;
    e.tag(&w, "Shop").await;
    e.eingetragen("a@example.test", "shop").await;
    let before = mails_to(&e, "a@example.test").await.len();
    e.weiter(Duration::hours(25));
    let r = e.vormerken("a@example.test", "shop").await;
    assert_eq!(r.status, StatusCode::OK);
    let mails = mails_to(&e, "a@example.test").await;
    assert_eq!(mails.len(), before + 1);
    let body = &mails.last().unwrap().body;
    assert!(body.contains("Sie sind bereits angemeldet"), "{body}");
    assert!(!body.contains("zusätzlich"), "{body}");
    assert!(!body.contains("/preregistration/confirm"), "{body}");
}

/// Abuse: one info mail per address in 24 hours, however often the form is sent. The tag is set all the same.
#[tokio::test]
async fn the_info_mail_goes_out_once_in_24_hours() {
    let e = env().await;
    let w = e.verwalter().await;
    e.tag(&w, "Shop").await;
    e.tag(&w, "Kurs").await;
    e.tag(&w, "Werkstatt").await;
    e.eingetragen("a@example.test", "shop").await;
    let before = mails_to(&e, "a@example.test").await.len();
    for tag in ["kurs", "werkstatt", "kurs", "shop"] {
        e.weiter(Duration::minutes(16));
        e.vormerken("a@example.test", tag).await.ok();
    }
    assert_eq!(mails_to(&e, "a@example.test").await.len(), before + 1);
    assert_eq!(
        e.zahl(
            "SELECT COUNT(*) FROM contact_tags ct JOIN contacts c ON c.id = ct.contact_id \
                WHERE c.email = 'a@example.test'"
        )
        .await,
        3,
        "the tags are set although the mail is held back"
    );
    e.weiter(Duration::hours(25));
    e.vormerken("a@example.test", "shop").await.ok();
    assert_eq!(mails_to(&e, "a@example.test").await.len(), before + 2);
}

/// Whoever left the newsletter or was never confirmed is asked to confirm the newsletter, not the tag; the answer of
/// the form is the same for every one of them.
#[tokio::test]
async fn others_are_still_asked_to_confirm() {
    let e = env().await;
    let w = e.verwalter().await;
    e.tag(&w, "Shop").await;
    e.tag(&w, "Kurs").await;
    e.eingetragen("left@example.test", "shop").await;
    let left = e.st.contact_by_email("left@example.test").await.unwrap();
    e.st.unsubscribe(left.unsubscribe_token.as_deref().unwrap(), e.t())
        .await
        .unwrap();
    e.weiter(Duration::minutes(16));
    let r1 = e.vormerken("left@example.test", "kurs").await;
    let r2 = e.vormerken("fresh@example.test", "kurs").await;
    assert_eq!(r1.json(), r2.json());
    for who in ["left@example.test", "fresh@example.test"] {
        let m = mails_to(&e, who).await;
        assert!(
            m.last().unwrap().body.contains("/confirm?token=")
                && !m.last().unwrap().body.contains("/preregistration/confirm"),
            "{who}: {m:#?}"
        );
    }
    assert_eq!(
        e.st.contact_by_email("left@example.test")
            .await
            .unwrap()
            .status,
        "unsubscribed"
    );
}

/// A subscriber with a confirmed newsletter signup, and the mails sent to the address so far.
async fn subscriber_with_mails(e: &Env, email: &str) -> usize {
    let t = e.anmeldung(email).await;
    e.st.confirm(&t, e.t(), "192.0.2.1").await.unwrap();
    mails_to(e, email).await.len()
}

/// Card E81257AE: whoever subscribes already and enters the signup page or a form without tag again gets the info
/// mail, once per address in 24 hours. The answer is the same as for a new address.
#[tokio::test]
async fn a_subscriber_signing_up_again_without_a_tag_gets_the_info_mail() {
    let e = env().await;
    let w = e.verwalter().await;
    mail_aus_newsletter(&e, &w).await;
    sqlx::query("UPDATE newsletters SET bestaetigungsmail = 1")
        .execute(e.st.pool())
        .await
        .unwrap();
    let (_, form) = new_way(&e, &w, json!({"name": "Footer"})).await;
    sqlx::query("UPDATE optin_ways SET published = 1")
        .execute(e.st.pool())
        .await
        .unwrap();
    let before = subscriber_with_mails(&e, "a@example.test").await;

    // Signup page.
    let known = e
        .post(None, "/api/subscribe", anmeldeform("a@example.test"))
        .await;
    let unknown = e
        .post(None, "/api/subscribe", anmeldeform("new@example.test"))
        .await;
    assert_eq!(known.status, unknown.status);
    assert_eq!(known.json(), unknown.json(), "the answer must not tell");
    let mails = mails_to(&e, "a@example.test").await;
    assert_eq!(mails.len(), before + 1, "{mails:#?}");
    let body = &mails.last().unwrap().body;
    assert!(body.contains("Sie sind bereits angemeldet"), "{body}");
    assert!(!body.contains("/confirm?token="), "{body}");

    // A form without tag within 24 hours: the throttle holds it back.
    let entry = |email: &str| json!({"email": email, "consent": true});
    let (known, _) = way_post(&e, &form, entry("a@example.test")).await;
    let (unknown, _) = way_post(&e, &form, entry("other@example.test")).await;
    assert_eq!(known.json(), unknown.json(), "the answer must not tell");
    assert_eq!(mails_to(&e, "a@example.test").await.len(), before + 1);

    // After 24 hours the form without tag sends it.
    e.weiter(Duration::hours(25));
    way_post(&e, &form, entry("a@example.test")).await.0.ok();
    let mails = mails_to(&e, "a@example.test").await;
    assert_eq!(mails.len(), before + 2, "{mails:#?}");
    assert!(
        mails
            .last()
            .unwrap()
            .body
            .contains("Sie sind bereits angemeldet"),
        "{}",
        mails.last().unwrap().body
    );

    // The website of the customer passes signups on in the same way.
    e.weiter(Duration::hours(25));
    e.signiert("/api/website/anmelden", anmeldeform("a@example.test"))
        .await
        .ok();
    assert_eq!(mails_to(&e, "a@example.test").await.len(), before + 3);
}

/// Card E81257AE: the mail can be switched off per newsletter, in the administration and by the assistant. It is on
/// by default, also for newsletters that existed before. Forms with a tag keep their info mail.
#[tokio::test]
async fn the_info_mail_for_signups_without_a_tag_can_be_switched_off() {
    let e = env().await;
    let w = e.verwalter().await;
    e.tag(&w, "Kurs").await;
    let settings = e.get(Some(&w), "/admin/api/settings").await.ok();
    assert_eq!(
        settings["kunde"]["already_subscribed_mail"],
        json!(true),
        "on by default: {settings}"
    );
    let before = subscriber_with_mails(&e, "a@example.test").await;

    e.post(
        Some(&w),
        "/admin/api/settings",
        json!({"already_subscribed_mail": false}),
    )
    .await
    .ok();
    let settings = e.get(Some(&w), "/admin/api/settings").await.ok();
    assert_eq!(settings["kunde"]["already_subscribed_mail"], json!(false));
    let known = e
        .post(None, "/api/subscribe", anmeldeform("a@example.test"))
        .await;
    let unknown = e
        .post(None, "/api/subscribe", anmeldeform("new@example.test"))
        .await;
    assert_eq!(known.json(), unknown.json(), "the answer must not tell");
    assert_eq!(
        mails_to(&e, "a@example.test").await.len(),
        before,
        "switched off"
    );

    // A form with a tag is not affected, and the switched off signup above has not used up the daily mail.
    e.vormerken("a@example.test", "kurs").await.ok();
    assert_eq!(mails_to(&e, "a@example.test").await.len(), before + 1);

    // The assistant reads and switches it.
    let (failed, read, text) = e
        .mcp(None, "newsletter_settings", json!({"customer": "Standard"}))
        .await;
    assert!(!failed, "{text}");
    assert_eq!(read["already_subscribed_mail"], json!(false), "{read}");
    let (failed, _, text) = e
        .mcp(
            None,
            "newsletter_settings_save",
            json!({"customer": "Standard", "already_subscribed_mail": true}),
        )
        .await;
    assert!(!failed, "{text}");
    e.weiter(Duration::hours(25));
    e.post(None, "/api/subscribe", anmeldeform("a@example.test"))
        .await
        .ok();
    assert_eq!(mails_to(&e, "a@example.test").await.len(), before + 2);
}

#[tokio::test]
async fn assistant_asks_before_switching_off_the_confirmation_mail() {
    let e = env().await;
    let state = "SELECT CAST(bestaetigungsmail AS SIGNED) FROM newsletters WHERE standard = 1";
    for (tool, mut args) in [
        (
            "customer_settings_save",
            json!({"customer": "Standard", "confirmation_mail": false}),
        ),
        ("newsletter_aendern", json!({"bestaetigungsmail": false})),
    ] {
        sqlx::query("UPDATE newsletters SET bestaetigungsmail = 1")
            .execute(e.st.pool())
            .await
            .unwrap();
        let (err, d, text) = e.mcp(None, tool, args.clone()).await;
        assert!(!err, "{tool}: {text}");
        assert_eq!(d["changed"], false, "{tool}: {text}");
        assert!(
            text.contains("Bot-Schutz") || text.contains("Sicherheitsprüfung"),
            "{text}"
        );
        assert_eq!(e.zahl(state).await, 1, "{tool}");
        args["confirmation_code"] = d["confirmation_code"].clone();
        let (err, _, text) = e.mcp(None, tool, args).await;
        assert!(!err, "{tool}: {text}");
        assert_eq!(e.zahl(state).await, 0, "{tool}");
    }
}

// Resubscribe addresses that unsubscribed (card 3E487ABA): by default with a confirmation mail, without one only
// with its own right; blocked, undeliverable and deleted addresses never.

const RESUBSCRIBE: &str = "/admin/api/resubscribe";

/// Card 934BA115: people who left come back only when they asked for it, on both ways and in both places, and only
/// one by one. The log says who confirmed that.
#[tokio::test]
async fn resubscribing_needs_the_request_of_the_person() {
    let e = env().await;
    let w = e.verwalter().await;
    let _ = mixed(&e).await;
    let left = e.id("left@example.test").await;
    e.weiter(Duration::minutes(16));
    let untouched = "SELECT (SELECT COUNT(*) FROM confirmation_queue) \
                     + (SELECT COUNT(*) FROM audit_log WHERE action LIKE 'kontakt.wieder_anmelden%')";
    for confirmation in ["email", "none"] {
        let body = json!({"confirmation": confirmation, "contacts": [left]});
        let r = e.post(Some(&w), RESUBSCRIBE, body.clone()).await;
        assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.body);
        assert!(r.body.contains("gebeten"), "{}", r.body);
        // The numbers in the dialog come before the tick.
        let preview = e
            .post(Some(&w), &format!("{RESUBSCRIBE}/preview"), body)
            .await
            .ok();
        assert_eq!(preview["eligible"], 1, "{preview}");
        let (error, _, text) = e
            .mcp(
                Some(w.id),
                "contact_resubscribe",
                json!({"email": "left@example.test", "confirmation": confirmation}),
            )
            .await;
        assert!(error && text.contains("requested_by_person"), "{text}");
    }
    // Everybody a filter finds is nobody's request.
    for path in [RESUBSCRIBE.to_string(), format!("{RESUBSCRIBE}/preview")] {
        let r = e
            .post(
                Some(&w),
                &path,
                json!({"confirmation": "email", "filter": {}, "requested": true}),
            )
            .await;
        assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.body);
        assert!(r.body.contains("einzeln"), "{}", r.body);
    }
    let many: Vec<String> = (0..21).map(|i| format!("p{i}@example.test")).collect();
    let (error, _, text) = e
        .mcp(
            Some(w.id),
            "contact_resubscribe",
            json!({"addresses": many, "requested_by_person": true}),
        )
        .await;
    assert!(error && text.contains("20"), "{text}");
    assert_eq!(e.zahl(untouched).await, 0, "nothing happened so far");

    e.post(
        Some(&w),
        RESUBSCRIBE,
        json!({"confirmation": "email", "contacts": [left], "requested": true}),
    )
    .await
    .ok();
    let (user, details): (Option<u64>, String) = sqlx::query_as(
        "SELECT user_id, details FROM audit_log WHERE action = 'kontakt.wieder_anmelden_bestaetigung'",
    )
    .fetch_one(e.st.pool())
    .await
    .unwrap();
    assert_eq!(user, Some(w.id));
    assert!(details.contains("auf Bitte der Person"), "{details}");
}

/// Card 934BA115: the person never saw the wording of the signup form when the administration asks again, so the
/// proof says how the consent came about instead of naming that wording.
#[tokio::test]
async fn resubscribing_does_not_claim_the_wording_of_the_form() {
    let e = env().await;
    let w = e.verwalter().await;
    let _ = mixed(&e).await;
    let left = e.id("left@example.test").await;
    sqlx::query("UPDATE contacts c JOIN abos a ON a.contact_id = c.id SET c.consent_text_version = 'v1', a.consent_text_version = 'v1' WHERE c.id = ?")
        .bind(left)
        .execute(e.st.pool())
        .await
        .unwrap();
    e.weiter(Duration::minutes(16));
    e.post(
        Some(&w),
        RESUBSCRIBE,
        json!({"confirmation": "email", "contacts": [left], "requested": true}),
    )
    .await
    .ok();
    let mails = e.delivered().await;
    let mail = mails.iter().find(|m| m.to == "left@example.test").unwrap();
    e.st.confirm(&confirm_token(&mail.body), e.t(), "192.0.2.9")
        .await
        .unwrap();
    let versions: Vec<Option<String>> = sqlx::query_scalar(
        "SELECT consent_text_version FROM contacts WHERE id = ? \
         UNION ALL SELECT consent_text_version FROM abos WHERE contact_id = ? AND status = 'subscribed'",
    )
    .bind(left)
    .bind(left)
    .fetch_all(e.st.pool())
    .await
    .unwrap();
    assert_eq!(versions, vec![None, None]);
    let page = e
        .get(Some(&w), &format!("/admin/api/recipients/{left}"))
        .await
        .ok();
    assert!(
        page.to_string()
            .contains("Bestätigung per Mail nach Wiederanmeldung durch die Verwaltung"),
        "{page:#}"
    );
}

#[tokio::test]
async fn resubscribing_asks_by_mail_and_only_the_click_subscribes() {
    let e = env().await;
    let w = e.verwalter().await;
    let ids = mixed(&e).await; // ok, never, left, dead
    let left2 = e.subscriber("left2@example.test").await;
    e.st.abmelden_im_umfang(left2, &newsletter::permissions::Scope::All, e.t())
        .await
        .unwrap();
    let left = e.id("left@example.test").await;
    let mut all = ids.clone();
    all.push(left2);
    e.weiter(Duration::minutes(16));
    let body = json!({"confirmation": "email", "contacts": all, "requested": true});

    let preview = e
        .post(Some(&w), &format!("{RESUBSCRIBE}/preview"), body.clone())
        .await
        .ok();
    assert_eq!(preview["eligible"], 2, "{preview}");
    assert_eq!(preview["skipped"]["not_unsubscribed"], 2, "{preview}");
    assert_eq!(preview["skipped"]["undeliverable"], 1, "{preview}");
    assert_eq!(
        e.zahl("SELECT COUNT(*) FROM confirmation_queue").await,
        0,
        "preview writes nothing"
    );

    let done = e.post(Some(&w), RESUBSCRIBE, body.clone()).await.ok();
    assert_eq!(done["queued"], 2, "{done}");
    assert_eq!(done["assigned"], 0, "{done}");
    // Nothing changes until the person clicks.
    let status: String = sqlx::query_scalar("SELECT status FROM contacts WHERE id = ?")
        .bind(left)
        .fetch_one(e.st.pool())
        .await
        .unwrap();
    assert_eq!(status, "unsubscribed");
    let mails = e.delivered().await;
    let mail = mails
        .iter()
        .find(|m| m.to == "left@example.test")
        .expect("confirmation mail");
    e.st.confirm(&confirm_token(&mail.body), e.t(), "192.0.2.9")
        .await
        .unwrap();
    let status: String = sqlx::query_scalar("SELECT status FROM contacts WHERE id = ?")
        .bind(left)
        .fetch_one(e.st.pool())
        .await
        .unwrap();
    assert_eq!(status, "subscribed");
    assert_eq!(
        e.zahl("SELECT COUNT(*) FROM audit_log a JOIN contacts c ON c.id = a.object_id WHERE a.action = 'kontakt.wieder_anmelden_bestaetigung' \
                AND c.email = 'left@example.test' AND a.details NOT LIKE '%@%'").await,
        1
    );
    // The one that did not click is still unsubscribed; asking again at once sends nothing new.
    let again = e.post(Some(&w), RESUBSCRIBE, body).await.ok();
    assert_eq!(again["queued"], 0, "{again}");
}

#[tokio::test]
async fn resubscribing_without_confirmation_needs_its_own_right_and_is_logged() {
    let e = env().await;
    let w = e.verwalter().await;
    let plain = e
        .mit_rechten("Plain", &["kontakte.lesen", "kontakte.aendern"])
        .await;
    let ids = mixed(&e).await;
    let left = e.id("left@example.test").await;
    e.weiter(Duration::minutes(16));
    let body = json!({"confirmation": "none", "contacts": ids, "requested": true});

    let refused = e.post(Some(&plain), RESUBSCRIBE, body.clone()).await;
    assert_eq!(refused.status, StatusCode::FORBIDDEN, "{}", refused.body);
    assert_eq!(
        e.zahl("SELECT COUNT(*) FROM contacts WHERE status = 'unsubscribed'")
            .await,
        1
    );

    sqlx::query("UPDATE contacts SET confirmed_at = '2026-12-01 10:00:00', confirm_ip = '192.0.2.7', unsubscribed_at = '2026-12-19 23:30:00' WHERE id = ?")
        .bind(left)
        .execute(e.st.pool())
        .await
        .unwrap();
    let before = e.delivered().await.len();
    let done = e.post(Some(&w), RESUBSCRIBE, body).await.ok();
    assert_eq!(done["assigned"], 1, "{done}");
    // The earlier proof of consent stays; only the unsubscribe date goes, and the log keeps it.
    let (confirmed, ip, left_at): (Option<String>, Option<String>, Option<String>) = sqlx::query_as(
        "SELECT CAST(confirmed_at AS CHAR), confirm_ip, CAST(unsubscribed_at AS CHAR) FROM contacts WHERE id = ?",
    )
    .bind(left)
    .fetch_one(e.st.pool())
    .await
    .unwrap();
    assert_eq!(confirmed.as_deref(), Some("2026-12-01 10:00:00.000"));
    assert_eq!(ip.as_deref(), Some("192.0.2.7"));
    assert_eq!(left_at, None);
    assert_eq!(
        e.zahl("SELECT COUNT(*) FROM audit_log WHERE action = 'kontakt.wieder_anmelden_ohne_bestaetigung' AND details LIKE '%abgemeldet seit 20.12.2026%'").await,
        1
    );
    assert_eq!(done["skipped"]["undeliverable"], 1, "{done}");
    assert_eq!(e.delivered().await.len(), before, "no mail");
    let (status, without): (String, bool) =
        sqlx::query_as("SELECT status, ohne_bestaetigung FROM contacts WHERE id = ?")
            .bind(left)
            .fetch_one(e.st.pool())
            .await
            .unwrap();
    // The person confirmed before, so that stays the proof: it is not turned into "without confirmation".
    assert_eq!((status.as_str(), without), ("subscribed", false));
    assert_eq!(
        e.zahl("SELECT COUNT(*) FROM audit_log WHERE action = 'kontakt.wieder_anmelden_ohne_bestaetigung' AND details LIKE '%ohne Bestätigung%' AND details NOT LIKE '%@%'").await,
        1
    );
}

#[tokio::test]
async fn assistant_resubscribes_with_mail_by_default_and_never_a_deleted_address() {
    let e = env().await;
    let w = e.verwalter().await;
    let _ = mixed(&e).await;
    e.weiter(Duration::minutes(16));
    let (error, d, text) = e
        .mcp(
            Some(w.id),
            "contact_resubscribe",
            json!({"addresses": ["left@example.test", "gone@example.test"], "requested_by_person": true}),
        )
        .await;
    assert!(!error, "{text}");
    assert_eq!(d["queued"], 1, "{d}");
    assert_eq!(d["unknown"], json!(["gone@example.test"]), "{d}");
    assert!(text.contains("Bestätigung"), "{text}");
    let (error, _, text) = e
        .mcp(
            Some(w.id),
            "contact_resubscribe",
            json!({"addresses": ["dead@example.test"], "confirmation": "none", "requested_by_person": true}),
        )
        .await;
    assert!(!error, "{text}");
    assert_eq!(
        e.zahl(
            "SELECT COUNT(*) FROM contacts WHERE email = 'dead@example.test' AND status = 'cleaned'"
        )
        .await,
        1
    );
}

#[tokio::test]
async fn pending_resubscribe_shows_as_waiting_mark() {
    let e = env().await;
    let w = e.verwalter().await;
    let ids = mixed(&e).await;
    let left = e.id("left@example.test").await;
    e.weiter(Duration::minutes(16));
    e.post(
        Some(&w),
        RESUBSCRIBE,
        json!({"confirmation": "email", "contacts": ids, "requested": true}),
    )
    .await;
    let marks =
        e.st.tag_marks(&[left], e.t() + Duration::minutes(17))
            .await
            .unwrap();
    assert_eq!(marks[&left][0]["state"], "waiting", "{marks:?}");
}

/// A second list row next to the first: `left@` left only the second one and stays subscribed at the first.
async fn left_second_list(e: &Env) -> (u64, u64) {
    let second = sqlx::query(
        "INSERT INTO newsletters (mandant_id, kennung, name) VALUES (1, 'second', 'Zweiter')",
    )
    .execute(e.st.pool())
    .await
    .unwrap()
    .last_insert_id();
    let left = e.subscriber("left@example.test").await;
    sqlx::query(
        "INSERT INTO abos (contact_id, newsletter_id, status, source, signup_at, confirmed_at, unsubscribed_at, \
         unsubscribe_token) VALUES (?, ?, 'unsubscribed', 'website', ?, ?, ?, 'second-token')",
    )
    .bind(left)
    .bind(second)
    .bind(e.t().naive_utc())
    .bind(e.t().naive_utc())
    .bind(e.t().naive_utc())
    .execute(e.st.pool())
    .await
    .unwrap();
    e.weiter(Duration::minutes(16));
    (left, second)
}

async fn list_status(e: &Env, contact: u64, newsletter: u64) -> String {
    sqlx::query_scalar("SELECT status FROM abos WHERE contact_id = ? AND newsletter_id = ?")
        .bind(contact)
        .bind(newsletter)
        .fetch_one(e.st.pool())
        .await
        .unwrap()
}

#[tokio::test]
async fn resubscribing_with_several_newsletters_follows_the_newsletter_the_address_left() {
    let e = env().await;
    let w = e.verwalter().await;
    let (left, second) = left_second_list(&e).await;
    let done = e
        .post(
            Some(&w),
            RESUBSCRIBE,
            json!({"confirmation": "email", "contacts": [left], "requested": true}),
        )
        .await
        .ok();
    assert_eq!(done["queued"], 1, "{done}");
    assert_eq!(list_status(&e, left, second).await, "unsubscribed");
    let mails = e.delivered().await;
    let mail = mails.last().expect("confirmation mail");
    e.st.confirm_abo(
        &confirm_token(&mail.body),
        e.t(),
        "192.0.2.9",
        newsletter::abos::ConfirmedBy::Button,
    )
    .await
    .unwrap();
    assert_eq!(list_status(&e, left, second).await, "subscribed");
    assert_eq!(
        e.zahl("SELECT COUNT(*) FROM audit_log WHERE action = 'kontakt.wieder_anmelden_bestaetigung' AND details LIKE '%Zweiter%'").await,
        1
    );
}

#[tokio::test]
async fn resubscribing_without_confirmation_with_several_newsletters() {
    let e = env().await;
    let w = e.verwalter().await;
    let (left, second) = left_second_list(&e).await;
    let done = e
        .post(
            Some(&w),
            RESUBSCRIBE,
            json!({"confirmation": "none", "contacts": [left], "requested": true}),
        )
        .await
        .ok();
    assert_eq!(done["assigned"], 1, "{done}");
    assert_eq!(list_status(&e, left, second).await, "subscribed");
}

#[tokio::test]
async fn resubscribing_works_in_every_newsletter_of_the_installation() {
    let e = env().await;
    let w = e.verwalter().await;
    let zwei = newsletter::customer::create(&e.st, "Zweitpraxis", None, e.t())
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO contacts (mandant_id, email, status, source, confirmed_at, unsubscribed_at, unsubscribe_token) \
         VALUES (?, 'two@example.test', 'unsubscribed', 'website', NOW(), NOW(), 'two-token')",
    )
    .bind(zwei)
    .execute(e.st.pool())
    .await
    .unwrap();
    newsletter::newsletter::abgleichen(&e.st).await.unwrap();
    let id: u64 = sqlx::query_scalar("SELECT id FROM contacts WHERE email = 'two@example.test'")
        .fetch_one(e.st.pool())
        .await
        .unwrap();
    let (error, d, text) = e
        .mcp(
            Some(w.id),
            "contact_resubscribe",
            json!({"newsletter": "Zweitpraxis", "email": "two@example.test", "requested_by_person": true}),
        )
        .await;
    assert!(!error, "{text}");
    assert_eq!(d["queued"], 1, "{d} {text}");
    let logged: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM audit_log WHERE mandant_id = ? AND object_id = ? \
         AND action = 'kontakt.wieder_anmelden_bestaetigung' AND details LIKE '%Zweitpraxis%'",
    )
    .bind(zwei)
    .bind(id)
    .fetch_one(e.st.pool())
    .await
    .unwrap();
    assert_eq!(logged, 1);
}

/// Card 83A29B69: the whole privacy markup of a snippet, or `None`.
fn privacy_markup(snippet: &str) -> Option<&str> {
    let start = snippet.find(r#"<div class="nl-privacy">"#)?;
    let rest = &snippet[start..];
    Some(&rest[..rest.find("</div>")? + "</div>".len()])
}

/// The forms of the newsletter as the admin UI and MCP read them; both must agree.
async fn forms_in_ui_and_mcp(e: &Env, w: &Wer) -> (Vec<Value>, String) {
    let ui = e.get(Some(w), "/admin/api/ways").await.ok();
    let (err, d, text) = e.mcp(Some(w.id), "optin_ways", json!({})).await;
    assert!(!err, "{text}");
    let ui = ui.as_array().unwrap().clone();
    for (a, b) in ui.iter().zip(d["ways"].as_array().unwrap()) {
        for key in ["snippet", "privacy_url", "privacy_link"] {
            assert_eq!(a[key], b[key], "{key}");
        }
    }
    (ui, text)
}

/// Card 83A29B69: under the consent every embed code links the privacy page, the form's own address first, else the
/// newsletter's. The consent sentence that is sent as proof stays as it was.
#[tokio::test]
async fn embed_code_links_the_privacy_page_under_the_consent() {
    let e = env().await;
    let w = e.verwalter().await;
    let tag = e.tag(&w, "Shop").await;
    for (name, integration, turnstile) in [
        ("A domain", "domain", false),
        ("B domain check", "domain", true),
        ("C php", "php", false),
        ("D php check", "php", true),
    ] {
        e.post(
            Some(&w),
            "/admin/api/ways",
            json!({"name": name, "tag_id": tag, "integration": integration, "turnstile": turnstile,
                   "turnstile_site_key": "0x4AAAA-beispiel", "turnstile_secret_key": "turnstile-geheim"}),
        )
        .await
        .ok();
    }

    // No address anywhere: no link, and both the UI data and MCP say so.
    let (forms, text) = forms_in_ui_and_mcp(&e, &w).await;
    assert_eq!(forms.len(), 4);
    for way in &forms {
        assert_eq!(
            privacy_markup(way["snippet"].as_str().unwrap()),
            None,
            "{way}"
        );
        assert_eq!(way["privacy_link"], Value::Null, "{way}");
    }
    assert!(text.contains("ohne Datenschutz-Link"), "{text}");

    // The newsletter's address: every variant links it, in a new tab, right under the consent.
    sqlx::query("UPDATE mandanten SET datenschutz_url = 'https://www.example.test/privacy?a=1&b=2' WHERE id = 1")
        .execute(e.st.pool())
        .await
        .unwrap();
    let newsletter_link = "<div class=\"nl-privacy\"><a href=\"https://www.example.test/privacy?a=1&amp;b=2\" \
                           target=\"_blank\" rel=\"noopener\">Datenschutzerklärung</a></div>";
    let check = |forms: &[Value]| {
        for way in forms {
            let code = way["snippet"].as_str().unwrap();
            assert_eq!(privacy_markup(code), Some(newsletter_link), "{way}");
            let consent = code.split_once("<label class=\"nl-consent\">").unwrap().1;
            let (label, after) = consent.split_once("</label>").unwrap();
            assert!(
                after.trim_start().starts_with("<div class=\"nl-privacy\">"),
                "{code}"
            );
            // The script sends the label's text: nothing of the link is in it.
            assert!(
                !label.contains("<a ") && !label.contains("Datenschutz"),
                "{label}"
            );
            assert_eq!(
                way["privacy_link"],
                "https://www.example.test/privacy?a=1&b=2"
            );
        }
    };
    let (forms, text) = forms_in_ui_and_mcp(&e, &w).await;
    check(&forms);
    assert!(!text.contains("ohne Datenschutz-Link"), "{text}");

    // The signup protection replaces Turnstile; the link stays.
    let (err, _, text) = e
        .mcp(
            Some(w.id),
            "signup_protection_save",
            json!({"enabled": true, "forms": true, "form_hosts": ["www.example.test"]}),
        )
        .await;
    assert!(!err, "{text}");
    e.post(
        Some(&w),
        &format!("/admin/api/ways/{}", forms[0]["id"]),
        json!({"name": "A domain", "tag_id": tag, "bot_protection": "torwache"}),
    )
    .await
    .ok();
    let (forms, _) = forms_in_ui_and_mcp(&e, &w).await;
    assert!(forms[0]["snippet"].as_str().unwrap().contains("nl-check"));
    check(&forms);
}

/// Card 83A29B69: a form may name its own privacy address: a whole `https://` address (new tab) or an anchor on the
/// page of the form (same tab, exactly `href="#name"`). Empty goes back to the newsletter's.
#[tokio::test]
async fn a_form_has_its_own_privacy_address() {
    let e = env().await;
    let w = e.verwalter().await;
    sqlx::query(
        "UPDATE mandanten SET datenschutz_url = 'https://www.example.test/privacy' WHERE id = 1",
    )
    .execute(e.st.pool())
    .await
    .unwrap();
    let newsletter_link = "<div class=\"nl-privacy\"><a href=\"https://www.example.test/privacy\" target=\"_blank\" \
                           rel=\"noopener\">Datenschutzerklärung</a></div>";
    let anchor =
        "<div class=\"nl-privacy\"><a href=\"#datenschutz_text\">Datenschutzerklärung</a></div>";

    for integration in ["domain", "php"] {
        let (id, _) = new_way(
            &e,
            &w,
            json!({"name": integration, "integration": integration, "privacy_url": " #datenschutz_text "}),
        )
        .await;
        let way = async |e: &Env, w: &Wer| {
            let (forms, _) = forms_in_ui_and_mcp(e, w).await;
            forms.into_iter().find(|f| f["id"] == json!(id)).unwrap()
        };
        let saved = way(&e, &w).await;
        assert_eq!(saved["privacy_url"], "#datenschutz_text");
        assert_eq!(
            privacy_markup(saved["snippet"].as_str().unwrap()),
            Some(anchor)
        );

        // Saving without the field keeps it, in the UI's request as in MCP.
        e.post(
            Some(&w),
            &format!("/admin/api/ways/{id}"),
            json!({"name": integration}),
        )
        .await
        .ok();
        let (err, _, text) = e
            .mcp(
                Some(w.id),
                "optin_way_save",
                json!({"way": integration, "name": integration}),
            )
            .await;
        assert!(!err, "{text}");
        assert_eq!(way(&e, &w).await["privacy_url"], "#datenschutz_text");

        // A whole address, through MCP.
        let (err, d, text) = e
            .mcp(
                Some(w.id),
                "optin_way_save",
                json!({"way": integration, "name": integration, "privacy_url": "https://shop.example.test/datenschutz"}),
            )
            .await;
        assert!(!err, "{text}");
        assert_eq!(
            privacy_markup(d["snippet"].as_str().unwrap()),
            Some(
                "<div class=\"nl-privacy\"><a href=\"https://shop.example.test/datenschutz\" target=\"_blank\" rel=\"noopener\">Datenschutzerklärung</a></div>"
            )
        );

        // Invalid values are refused by both, and nothing changes.
        for bad in [
            "javascript:alert(1)",
            "http://shop.example.test/datenschutz",
            "datenschutz.html",
            "/datenschutz",
            "#",
            "##",
            "https://",
            "https://shop.example.test/daten schutz",
            "#daten schutz",
            "#a\"><script>",
            "data:text/html,x",
        ] {
            let r = e
                .post(
                    Some(&w),
                    &format!("/admin/api/ways/{id}"),
                    json!({"name": integration, "privacy_url": bad}),
                )
                .await;
            assert_eq!(
                r.status,
                StatusCode::UNPROCESSABLE_ENTITY,
                "{bad}: {}",
                r.body
            );
            assert_eq!(r.json()["field"], "privacy_url", "{bad}");
            let (err, _, text) = e
                .mcp(
                    Some(w.id),
                    "optin_way_save",
                    json!({"way": integration, "name": integration, "privacy_url": bad}),
                )
                .await;
            assert!(
                err && text.contains("https://") && text.contains('#'),
                "{bad}: {text}"
            );
        }
        assert_eq!(
            way(&e, &w).await["privacy_url"],
            "https://shop.example.test/datenschutz"
        );

        // Empty: the newsletter's address again.
        e.post(
            Some(&w),
            &format!("/admin/api/ways/{id}"),
            json!({"name": integration, "privacy_url": "  "}),
        )
        .await
        .ok();
        let empty = way(&e, &w).await;
        assert_eq!(empty["privacy_url"], Value::Null);
        assert_eq!(
            privacy_markup(empty["snippet"].as_str().unwrap()),
            Some(newsletter_link)
        );
    }

    // The forms page shows the newsletter's address as the placeholder, also before there is a form.
    let address = e.get(Some(&w), "/admin/api/link-address").await.ok();
    assert_eq!(address["privacy_url"], "https://www.example.test/privacy");
}

// ---------------------------------------------------------------- Bot protection per form (card 93BCF6BA)

const SITE: &str = "https://shop.example.test";
const PROTECTION: &str = "/admin/api/signup-protection";

/// One call of the widget on the customer's website, from the same reader address as `way_post`.
async fn widget(e: &Env, path: &str, v: Value) -> Resp {
    widget_from(e, [198, 51, 100, 8], path, v).await
}

async fn widget_from(e: &Env, ip: [u8; 4], path: &str, v: Value) -> Resp {
    let mut r = Request::builder()
        .method("POST")
        .uri(path)
        .header("content-type", "application/json")
        .header("origin", SITE)
        .body(Body::from(v.to_string()))
        .unwrap();
    r.extensions_mut()
        .insert(ConnectInfo(SocketAddr::from((ip, 40000))));
    let res = e.app.clone().oneshot(r).await.unwrap();
    let status = res.status();
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    Resp {
        status,
        body: String::from_utf8_lossy(&bytes).into_owned(),
    }
}

async fn solved_task(e: &Env, sitekey: &str) -> String {
    let task = widget(
        e,
        "/protection/v1/challenge",
        json!({"sitekey": sitekey, "action": "signup"}),
    )
    .await
    .ok();
    let challenge = task["challenge"].as_str().unwrap().to_string();
    let bits = task["bits"].as_u64().unwrap() as u32;
    let nonce = (0..)
        .find(|&n| verification::leading_zero_bits(&challenge, n) >= bits)
        .unwrap();
    e.weiter(Duration::seconds(4));
    let solved = widget(
        e,
        "/protection/v1/solve",
        json!({"challenge": challenge, "nonce": nonce}),
    )
    .await
    .ok();
    solved["token"].as_str().unwrap().to_string()
}

#[tokio::test]
async fn each_form_has_exactly_one_bot_protection() {
    let e = env().await;
    let w = e.verwalter().await;
    let tag = e.tag(&w, "Shop").await;
    let torwache =
        json!({"name": "Shop", "tag_id": tag, "bot_protection": "torwache", "publish": true});

    // Torwache needs to know the website the form is on.
    let r = e.post(Some(&w), "/admin/api/ways", torwache.clone()).await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.body);
    assert_eq!(r.json()["field"], "bot_protection");
    assert!(r.json()["fehler"].as_str().unwrap().contains("Website"));
    e.post(
        Some(&w),
        PROTECTION,
        json!({"form_hosts": ["shop.example.test"]}),
    )
    .await
    .ok();
    let id = e.post(Some(&w), "/admin/api/ways", torwache).await.ok()["id"]
        .as_u64()
        .unwrap();
    let path = format!("/admin/api/ways/{id}");
    let way = e.get(Some(&w), "/admin/api/ways").await.ok()[0].clone();
    assert_eq!(way["bot_protection"], "torwache", "{way}");
    let public = way["public_id"].as_str().unwrap().to_string();
    let code = way["snippet"].as_str().unwrap();
    assert!(
        code.contains("nl-check") && !code.contains("turnstile"),
        "{code}"
    );
    let entry =
        |email: &str, answer: &str| json!({"email": email, "consent": true, "turnstile": answer});
    let (r, _) = way_post(&e, &public, entry("a@example.test", "gut")).await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.body);
    let token = solved_task(&e, "c1-forms").await;
    way_post(&e, &public, entry("b@example.test", &token))
        .await
        .0
        .ok();

    // Turnstile instead: only its answer counts, a solved Torwache task does not.
    e.post(
        Some(&w),
        &path,
        json!({"name": "Shop", "tag_id": tag, "bot_protection": "turnstile",
               "turnstile_site_key": "0x4AAAA-beispiel", "turnstile_secret_key": "turnstile-geheim"}),
    )
    .await
    .ok();
    let way = e.get(Some(&w), "/admin/api/ways").await.ok()[0].clone();
    assert_eq!(way["bot_protection"], "turnstile", "{way}");
    let code = way["snippet"].as_str().unwrap();
    assert!(
        code.contains("nl-turnstile") && !code.contains("nl-check"),
        "{code}"
    );
    e.weiter(Duration::minutes(16));
    let (r, _) = way_post(&e, &public, entry("c@example.test", "")).await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.body);
    way_post(&e, &public, entry("c@example.test", "gut"))
        .await
        .0
        .ok();

    // None: nothing is asked for and the code carries no check.
    e.post(
        Some(&w),
        &path,
        json!({"name": "Shop", "tag_id": tag, "bot_protection": "none"}),
    )
    .await
    .ok();
    let way = e.get(Some(&w), "/admin/api/ways").await.ok()[0].clone();
    assert_eq!(way["bot_protection"], "none", "{way}");
    let code = way["snippet"].as_str().unwrap();
    assert!(
        !code.contains("nl-turnstile") && !code.contains("nl-check"),
        "{code}"
    );
    e.weiter(Duration::minutes(16));
    way_post(&e, &public, entry("d@example.test", ""))
        .await
        .0
        .ok();

    // Without a confirmation mail a check is required; on an HTML form Turnstile is not enough.
    for choice in ["none", "turnstile"] {
        let r = e
            .post(
                Some(&w),
                &path,
                json!({"name": "Shop", "tag_id": tag, "confirmation_mail": false, "bot_protection": choice,
                       "turnstile_site_key": "0x4AAAA-beispiel"}),
            )
            .await;
        assert_eq!(
            r.status,
            StatusCode::UNPROCESSABLE_ENTITY,
            "{choice}: {}",
            r.body
        );
        assert_eq!(r.json()["field"], "bot_protection");
    }
    let r = e
        .post(
            Some(&w),
            &path,
            json!({"name": "Shop", "tag_id": tag, "bot_protection": "both"}),
        )
        .await;
    assert!(r.status.is_client_error(), "{}", r.body);

    // The website cannot be removed while a form needs it.
    e.post(
        Some(&w),
        &path,
        json!({"name": "Shop", "tag_id": tag, "bot_protection": "torwache"}),
    )
    .await
    .ok();
    let r = e
        .post(Some(&w), PROTECTION, json!({"form_hosts": []}))
        .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.body);

    // The assistant sets the same field.
    let (err, d, text) = e
        .mcp(
            Some(w.id),
            "optin_way_save",
            json!({"way": "Shop", "name": "Shop", "tag": "Shop", "integration": "domain", "bot_protection": "none"}),
        )
        .await;
    assert!(!err, "{text}");
    assert_eq!(d["bot_protection"], "none", "{d}");
}

#[tokio::test]
async fn protection_numbers_per_entry_and_reason_include_turnstile() {
    let e = env().await;
    let w = e.verwalter().await;
    let tag = e.tag(&w, "Shop").await;
    e.post(
        Some(&w),
        PROTECTION,
        json!({"form_hosts": ["shop.example.test"]}),
    )
    .await
    .ok();
    for body in [
        json!({"name": "Mit Torwache", "tag_id": tag, "bot_protection": "torwache", "publish": true}),
        json!({"name": "Mit Turnstile", "tag_id": tag, "bot_protection": "turnstile", "publish": true,
               "turnstile_site_key": "0x4AAAA-beispiel", "turnstile_secret_key": "turnstile-geheim"}),
    ] {
        e.post(Some(&w), "/admin/api/ways", body).await.ok();
    }
    let ways = e.get(Some(&w), "/admin/api/ways").await.ok();
    let public = |name: &str| {
        ways.as_array()
            .unwrap()
            .iter()
            .find(|w| w["name"] == name)
            .unwrap()["public_id"]
            .as_str()
            .unwrap()
            .to_string()
    };
    for (form, answer) in [
        ("Mit Torwache", ""),
        ("Mit Turnstile", ""),
        ("Mit Turnstile", "gut"),
    ] {
        way_post(
            &e,
            &public(form),
            json!({"email": "a@example.test", "consent": true, "turnstile": answer}),
        )
        .await;
    }
    // The numbers of the core reach the database every few seconds; reading them includes what is pending.
    let shown = e.get(Some(&w), PROTECTION).await.ok();
    let ways = shown["ways"].as_array().unwrap();
    let keys: Vec<&str> = ways.iter().map(|w| w["way"].as_str().unwrap()).collect();
    assert_eq!(keys, ["system", "domain", "forms", "turnstile"]);
    let (torwache, turnstile) = (&ways[2], &ways[3]);
    assert_eq!(torwache["state"], "on", "{torwache}");
    assert_eq!(torwache["rejected"], 1, "{torwache}");
    assert_eq!(
        torwache["reasons"],
        json!([{"reason": "bad_signature", "count": 1}]),
        "{torwache}"
    );
    assert_eq!(turnstile["state"], "on", "{turnstile}");
    assert_eq!(
        (&turnstile["passed"], &turnstile["rejected"]),
        (&json!(1), &json!(1)),
        "{turnstile}"
    );
    assert_eq!(
        turnstile["reasons"],
        json!([{"reason": "turnstile", "count": 1}])
    );
    let today = turnstile["days"]
        .as_array()
        .unwrap()
        .last()
        .unwrap()
        .clone();
    assert_eq!(today["top_reason"], "turnstile", "{today}");
}

#[tokio::test]
async fn sensitivity_and_exempt_addresses_reach_the_protection() {
    let e = env().await;
    let w = e.verwalter().await;
    let task = || json!({"sitekey": "c1-forms", "action": "signup"});
    let tight = json!({"level": "custom", "bits": 10, "seconds": 1.0, "raise_at": 1, "slow_at": 2});
    e.post(
        Some(&w),
        PROTECTION,
        json!({"enabled": true, "forms": true, "form_hosts": ["shop.example.test"], "sensitivity": {"forms": tight}}),
    )
    .await
    .ok();
    let bits = async || {
        widget(&e, "/protection/v1/challenge", task()).await.ok()["bits"]
            .as_u64()
            .unwrap()
    };
    // Nobody is refused for the number of attempts; the task only gets harder.
    let first = bits().await;
    for _ in 0..3 {
        bits().await;
    }
    assert!(bits().await > first, "the own limit makes the task harder");
    // Saving the switches alone keeps the sensitivity.
    e.post(
        Some(&w),
        PROTECTION,
        json!({"enabled": true, "forms": true, "form_hosts": ["shop.example.test"], "exempt_ips": ["198.51.100.0/24"]}),
    )
    .await
    .ok();
    let shown = e.get(Some(&w), PROTECTION).await.ok();
    assert_eq!(shown["sensitivity"]["forms"], tight, "{shown}");
    assert_eq!(shown["sensitivity"]["system"]["level"], "normal", "{shown}");
    assert_eq!(shown["exempt_ips"], json!(["198.51.100.0/24"]));
    let exempted = widget(&e, "/protection/v1/challenge", task()).await.ok();
    assert_eq!(
        exempted["bits"], 10,
        "an exempt address is never slowed down"
    );
    for wrong in [
        json!({"sensitivity": {"forms": {"level": "custom", "bits": 16, "seconds": 2.0, "raise_at": 9, "slow_at": 3}}}),
        json!({"sensitivity": {"forms": {"level": "custom", "bits": 16, "seconds": 9.0, "raise_at": 1, "slow_at": 3}}}),
        json!({"sensitivity": {"forms": {"level": "gentle"}}}),
        json!({"exempt_ips": ["not an address"]}),
    ] {
        let r = e.post(Some(&w), PROTECTION, wrong.clone()).await;
        assert!(r.status.is_client_error(), "{wrong}: {}", r.body);
    }
    let (err, d, text) = e
        .mcp(
            Some(w.id),
            "signup_protection_save",
            json!({"sensitivity": {"system": {"level": "strict"}}, "exempt_ips": []}),
        )
        .await;
    assert!(!err, "{text}");
    assert_eq!(d["sensitivity"]["system"]["level"], "strict", "{d}");
    assert_eq!(d["sensitivity"]["forms"], tight, "{d}");
    assert_eq!(d["exempt_ips"], json!([]), "{d}");
}

/// Card 91DB21BA: the own block list and the field a refusal belongs to.
#[tokio::test]
async fn a_blocked_address_is_turned_away_and_counted() {
    let e = env().await;
    let w = e.verwalter().await;
    let tag = e.tag(&w, "Shop").await;
    let on = json!({"enabled": true, "forms": true, "form_hosts": ["shop.example.test"]});
    e.post(Some(&w), PROTECTION, on.clone()).await.ok();
    e.post(
        Some(&w),
        "/admin/api/ways",
        json!({"name": "Shop", "tag_id": tag, "bot_protection": "torwache", "publish": true}),
    )
    .await
    .ok();
    let ways = e.get(Some(&w), "/admin/api/ways").await.ok();
    let form = ways[0]["public_id"].as_str().unwrap().to_string();
    // The test client sends the form from 198.51.100.8.
    let mut blocked = on.clone();
    blocked["blocked_ips"] = json!(["198.51.100.0/24"]);
    e.post(Some(&w), PROTECTION, blocked).await.ok();
    let token = solved_task(&e, "c1-forms").await;
    let entry = json!({"email": "blocked@example.test", "consent": true, "turnstile": token});
    way_post(&e, &form, entry).await;
    let shown = e.get(Some(&w), PROTECTION).await.ok();
    assert_eq!(shown["blocked_ips"], json!(["198.51.100.0/24"]), "{shown}");
    let forms = shown["ways"]
        .as_array()
        .unwrap()
        .iter()
        .find(|w| w["way"] == "forms")
        .unwrap();
    assert_eq!(forms["rejected"], 1, "{forms}");
    assert_eq!(forms["passed"], 0, "{forms}");
    assert_eq!(
        forms["reasons"],
        json!([{"reason": "blocked", "count": 1}]),
        "{forms}"
    );
    // Saving something else keeps the list.
    e.post(Some(&w), PROTECTION, on.clone()).await.ok();
    let shown = e.get(Some(&w), PROTECTION).await.ok();
    assert_eq!(shown["blocked_ips"], json!(["198.51.100.0/24"]), "{shown}");

    for (wrong, field) in [
        (json!({"blocked_ips": ["nonsense"]}), "blocked_ips"),
        (json!({"exempt_ips": ["nonsense"]}), "exempt_ips"),
        (json!({"form_hosts": []}), "form_hosts"),
        (
            json!({"sensitivity": {"forms": {"level": "custom", "bits": 16, "seconds": 2.0, "raise_at": 9, "slow_at": 3}}}),
            "sensitivity.forms.slow_at",
        ),
        (json!({"public_lists": ["everything"]}), "public_lists"),
    ] {
        let mut body = on.clone();
        for (key, value) in wrong.as_object().unwrap() {
            body[key] = value.clone();
        }
        let r = e.post(Some(&w), PROTECTION, body).await;
        assert_eq!(r.json()["field"], field, "{}", r.body);
    }
    let (err, d, text) = e
        .mcp(
            Some(w.id),
            "signup_protection_save",
            json!({"blocked_ips": [], "public_lists": ["tor"]}),
        )
        .await;
    assert!(!err, "{text}");
    assert_eq!(d["blocked_ips"], json!([]), "{d}");
    assert_eq!(d["public_lists"], json!(["tor"]), "{d}");
}

/// Card 91DB21BA: an address on a public list that is switched on gets a harder task and is not refused.
#[tokio::test]
async fn a_public_list_makes_the_task_harder_only_while_switched_on() {
    use verification::settings::IpList;
    let e = env().await;
    let w = e.verwalter().await;
    let on = json!({"enabled": true, "forms": true, "form_hosts": ["shop.example.test"]});
    e.post(Some(&w), PROTECTION, on.clone()).await.ok();
    let module = newsletter::signup_guard::Module::of(&e.st, PUBLIC)
        .await
        .unwrap();
    // 200 public addresses, the smallest Tor list the core takes over.
    let list: Vec<String> = (1..=200).map(|n| format!("8.8.8.{n}")).collect();
    let now = e.now.lock().unwrap().timestamp_millis() as u64;
    module
        .take_list(IpList::Tor, &[list.join("\n")], now)
        .unwrap();
    let bits = async || {
        widget_from(
            &e,
            [8, 8, 8, 8],
            "/protection/v1/challenge",
            json!({"sitekey": "c1-forms", "action": "signup"}),
        )
        .await
        .ok()["bits"]
            .as_u64()
            .unwrap()
    };
    let plain = bits().await;
    let mut listed = on.clone();
    listed["public_lists"] = json!(["tor"]);
    e.post(Some(&w), PROTECTION, listed).await.ok();
    assert!(bits().await > plain, "the list is switched on");
    let shown = e.get(Some(&w), PROTECTION).await.ok();
    assert_eq!(shown["lists_loaded"], json!(["tor"]), "{shown}");
    assert_eq!(shown["lists_failed"], json!([]), "{shown}");
    // A list that cannot be taken over is named; an older copy that still works is not.
    for list in [IpList::Datacenter, IpList::Tor] {
        assert!(module.take_list(list, &["nonsense".into()], now).is_err());
    }
    let shown = e.get(Some(&w), PROTECTION).await.ok();
    assert_eq!(shown["lists_failed"], json!(["datacenter"]), "{shown}");
}

/// The migration's data rules (the columns already exist here, so only its UPDATE statements run again).
#[tokio::test]
async fn migration_keeps_what_protected_each_form() {
    let e = env().await;
    let w = e.verwalter().await;
    let tag = e.tag(&w, "Shop").await;
    for name in ["Cloudflare", "Ohne"] {
        e.post(
            Some(&w),
            "/admin/api/ways",
            json!({"name": name, "tag_id": tag}),
        )
        .await
        .ok();
    }
    let run = async || {
        let file = std::fs::read_to_string("migrations/0082_bot_protection.sql").unwrap();
        for statement in file.split(';') {
            let statement: String = statement
                .lines()
                .filter(|l| !l.starts_with("--"))
                .collect::<Vec<_>>()
                .join("\n");
            if statement.trim_start().starts_with("UPDATE") {
                sqlx::query(sqlx::AssertSqlSafe(statement))
                    .execute(e.st.pool())
                    .await
                    .unwrap();
            }
        }
    };
    let chosen = async || -> Vec<(String, String)> {
        sqlx::query_as("SELECT name, bot_protection FROM optin_ways ORDER BY name")
            .fetch_all(e.st.pool())
            .await
            .unwrap()
    };
    let both = |a: &str, b: &str| {
        vec![
            ("Cloudflare".to_string(), a.to_string()),
            ("Ohne".to_string(), b.to_string()),
        ]
    };
    sqlx::query("UPDATE optin_ways SET turnstile = (name = 'Cloudflare'), bot_protection = 'none'")
        .execute(e.st.pool())
        .await
        .unwrap();
    run().await;
    assert_eq!(chosen().await, both("turnstile", "none"));
    sqlx::query("INSERT INTO signup_guard_settings (mandant_id, enabled, forms_on, form_hosts) VALUES (1, 1, 1, 'shop.example.test')")
        .execute(e.st.pool())
        .await
        .unwrap();
    run().await;
    assert_eq!(chosen().await, both("torwache", "torwache"));
}

/// Entries without any check show as their own entry, so the sum of all entries is complete (card 93BCF6BA).
#[tokio::test]
async fn forms_without_protection_show_and_count_as_their_own_entry() {
    let e = env().await;
    let w = e.verwalter().await;
    let tag = e.tag(&w, "Shop").await;
    // Nothing set up yet: the own domain says so from the start, and there is no entry for unprotected forms.
    let shown = e.get(Some(&w), PROTECTION).await.ok();
    assert_eq!(shown["ways"][1]["state"], "not_set_up", "{shown}");
    assert_eq!(shown["ways"].as_array().unwrap().len(), 4, "{shown}");

    e.post(
        Some(&w),
        "/admin/api/ways",
        json!({"name": "Offen", "tag_id": tag, "bot_protection": "none", "publish": true}),
    )
    .await
    .ok();
    let public = e.get(Some(&w), "/admin/api/ways").await.ok()[0]["public_id"]
        .as_str()
        .unwrap()
        .to_string();
    way_post(
        &e,
        &public,
        json!({"email": "a@example.test", "consent": true}),
    )
    .await
    .0
    .ok();
    let shown = e.get(Some(&w), PROTECTION).await.ok();
    let open = &shown["ways"][4];
    assert_eq!(
        (&open["way"], &open["state"]),
        (&json!("unprotected"), &json!("unprotected")),
        "{shown}"
    );
    assert_eq!(
        (&open["passed"], &open["rejected"]),
        (&json!(1), &json!(0)),
        "{open}"
    );
    let (err, _, text) = e.mcp(Some(w.id), "signup_protection", json!({})).await;
    assert!(!err && text.contains("Formulare ohne Schutz"), "{text}");
}

/// A deactivated customer takes nothing in, also not through the link page of the customer's website.
#[tokio::test]
async fn website_link_confirms_nothing_for_a_deactivated_customer() {
    let e = env().await;
    let t = e.anmeldung("late@example.test").await;
    let noted = "n".repeat(43);
    sqlx::query(
        "INSERT INTO tag_anmeldungen (mandant_id, contact_id, email, tag_name, token, offen, \
         einwilligung_version, quelle, signup_at, expires_at) \
         SELECT mandant_id, id, email, 'Kurs', ?, 1, 'v', 'x', ?, ? FROM contacts",
    )
    .bind(&noted)
    .bind(e.t().naive_utc())
    .bind((e.t() + Duration::days(7)).naive_utc())
    .execute(e.st.pool())
    .await
    .unwrap();
    sqlx::query("UPDATE mandanten SET archived_at = ?")
        .bind(e.t().naive_utc())
        .execute(e.st.pool())
        .await
        .unwrap();
    for (action, token) in [("confirm", &t), ("preregister-confirm", &noted)] {
        for run in [false, true] {
            let r = e
                .signiert(
                    "/api/website/link",
                    json!({"action": action, "token": token, "reader_ip": "198.51.100.7", "run": run}),
                )
                .await;
            assert_eq!(
                r.status,
                StatusCode::SERVICE_UNAVAILABLE,
                "{action} run={run}: {}",
                r.body
            );
        }
    }
    assert_eq!(
        e.zahl("SELECT COUNT(*) FROM contacts WHERE status = 'pending' AND confirmed_at IS NULL")
            .await,
        1
    );
    assert_eq!(
        e.zahl("SELECT COUNT(*) FROM tag_anmeldungen WHERE confirmed_at IS NULL")
            .await,
        1
    );
}

/// The sentence next to the tick box of a form without a tag is part of the consent proof.
#[tokio::test]
async fn form_without_tag_keeps_the_agreed_wording() {
    let e = env().await;
    let w = e.verwalter().await;
    let (id, public_id) = new_way(&e, &w, json!({"name": "Footer"})).await;
    e.post(
        Some(&w),
        &format!("/admin/api/ways/{id}/test"),
        json!({"email": "reader@example.test"}),
    )
    .await
    .ok();
    way_post(
        &e,
        &public_id,
        json!({"email": "reader@example.test", "consent": true, "consent_text": "AGREED_SENTENCE"}),
    )
    .await
    .0
    .ok();
    let proofs = || async {
        newsletter::customer_lifecycle::consent_proofs_csv(&e.st, 1)
            .await
            .unwrap()
    };
    let t = confirm_token(&e.sent().await.last().unwrap().body);
    e.post(None, "/api/confirm", json!({"token": t})).await.ok();
    let csv = proofs().await;
    assert!(csv.contains("AGREED_SENTENCE"), "{csv}");
    // Signing up again on the signup page: its published sentence replaces the form's wording.
    e.weiter(Duration::days(1));
    leave(&e, "reader@example.test").await;
    join(&e, "reader@example.test").await;
    let kept: Option<String> = sqlx::query_scalar("SELECT consent_wording FROM abos")
        .fetch_one(e.st.pool())
        .await
        .unwrap();
    assert_eq!(
        kept.as_deref(),
        Some(
            "Ich möchte den Newsletter von der Beispielpraxis per E-Mail erhalten. \
             Die Abmeldung ist jederzeit über den Link in jeder E-Mail möglich."
        )
    );
}

async fn join(e: &Env, email: &str) {
    e.post(
        None,
        "/api/subscribe",
        json!({"email": email, "einwilligung": true, "website": "", "quelle": ""}),
    )
    .await
    .ok();
    let t = confirm_token(&e.sent().await.last().unwrap().body);
    e.post(None, "/api/confirm", json!({"token": t})).await.ok();
}

async fn leave(e: &Env, email: &str) {
    let c = e.st.contact_by_email(email).await.unwrap();
    e.post(
        None,
        "/api/unsubscribe",
        json!({"token": c.unsubscribe_token.unwrap()}),
    )
    .await
    .ok();
}

/// Leaving and coming back keeps the first confirmation and the unsubscribe in history and proofs.
#[tokio::test]
async fn resubscribing_keeps_the_earlier_proof_and_the_unsubscribe() {
    let e = env().await;
    let w = e.verwalter().await;
    join(&e, "back@example.test").await;
    e.weiter(Duration::days(30));
    leave(&e, "back@example.test").await;
    e.weiter(Duration::days(30));
    join(&e, "back@example.test").await;
    let c = e.st.contact_by_email("back@example.test").await.unwrap();
    let page = e
        .get(
            Some(&e.sitzung(w.id).await),
            &format!("/admin/api/recipients/{}", c.id),
        )
        .await
        .ok();
    let history = page["verlauf"].as_array().unwrap();
    let of = |art: &str| history.iter().filter(|h| h["art"] == art).count();
    assert_eq!(of("bestaetigung"), 2, "{history:?}");
    assert_eq!(of("abmeldung"), 1, "{history:?}");
    let csv = newsletter::customer_lifecycle::consent_proofs_csv(&e.st, 1)
        .await
        .unwrap();
    assert!(csv.contains("17.12.2026"), "{csv}");
    assert!(csv.contains("16.01.2027"), "{csv}");
}

/// With several newsletters the recipient page and the assistant show every subscription of its own.
#[tokio::test]
async fn second_newsletter_shows_on_the_recipient_page_and_in_the_assistant() {
    let e = env().await;
    let w = e.verwalter().await;
    sqlx::query("INSERT INTO newsletters (mandant_id, kennung, name, oeffentlich) VALUES (1, 'second', 'Zweiter', 1)")
        .execute(e.st.pool())
        .await
        .unwrap();
    e.post(
        None,
        "/api/subscribe",
        json!({"email": "two@example.test", "einwilligung": true, "website": "", "quelle": "",
               "newsletters": ["newsletter-1", "second"]}),
    )
    .await
    .ok();
    for m in &e.sent().await {
        e.post(
            None,
            "/api/confirm",
            json!({"token": confirm_token(&m.body)}),
        )
        .await
        .ok();
    }
    let second: String = sqlx::query_scalar(
        "SELECT a.unsubscribe_token FROM abos a JOIN newsletters n ON n.id = a.newsletter_id WHERE n.kennung = 'second'",
    )
    .fetch_one(e.st.pool())
    .await
    .unwrap();
    e.weiter(Duration::days(1));
    e.post(None, "/api/unsubscribe", json!({"token": second}))
        .await
        .ok();
    let c = e.st.contact_by_email("two@example.test").await.unwrap();
    let page = e
        .get(
            Some(&e.sitzung(w.id).await),
            &format!("/admin/api/recipients/{}", c.id),
        )
        .await
        .ok();
    let subs = &page["subscriptions"];
    assert_eq!(subs[1]["newsletter"], "Zweiter", "{page}");
    assert_eq!(subs[1]["status"], "unsubscribed", "{page}");
    assert_eq!(subs[0]["status"], "subscribed", "{page}");
    assert!(
        page["verlauf"]
            .to_string()
            .contains("Abgemeldet von „Zweiter“"),
        "{page}"
    );
    let (err, d, text) = e
        .mcp(None, "contact", json!({"email": "two@example.test"}))
        .await;
    assert!(!err, "{text}");
    assert_eq!(d["subscriptions"][1]["status"], "unsubscribed", "{d}");
    assert!(text.contains("Zweiter: abgemeldet"), "{text}");
}

/// A confirmation mail that could not be sent is tried again, and one that never left uses up no limit.
#[tokio::test]
async fn failed_confirmation_mail_is_sent_again_later() {
    let e = env().await;
    let signup = |email: &'static str| {
        e.post(
            None,
            "/api/subscribe",
            json!({"email": email, "einwilligung": true, "website": "", "quelle": ""}),
        )
    };
    let run = || async {
        newsletter::versand::run_once(&e.st, &*e.mail, &aufbau::settings(PUBLIC), e.t())
            .await
            .unwrap();
    };
    *e.mail.fail.lock().unwrap() = true;
    signup("x@example.test").await.ok();
    assert_eq!(e.sent().await.len(), 0);
    *e.mail.fail.lock().unwrap() = false;
    e.weiter(Duration::hours(1));
    run().await;
    let mails = e.sent().await;
    assert_eq!(mails.len(), 1, "no second attempt");
    let t = confirm_token(&mails[0].body);
    e.post(None, "/api/confirm", json!({"token": t})).await.ok();

    // Refused for good: it is listed for the staff and counts for no limit.
    e.mail.refuse("y@example.test");
    signup("y@example.test").await.ok();
    e.sent().await;
    e.weiter(Duration::hours(1));
    run().await;
    let failed = e.st.fuer(1).failed_confirmations("1 = 1").await.unwrap();
    assert_eq!(failed.len(), 1, "{failed:?}");
    assert_eq!(failed[0].email, "y@example.test");
    assert_eq!(
        e.zahl("SELECT COUNT(*) FROM notify_log n JOIN contacts c ON c.id = n.contact_id WHERE c.email = 'y@example.test'")
            .await,
        0
    );
}

/// A deleted and blocked address is not stored again when it signs up.
#[tokio::test]
async fn blocked_address_is_not_stored_again() {
    let e = env().await;
    join(&e, "gone@example.test").await;
    let c = e.st.contact_by_email("gone@example.test").await.unwrap();
    newsletter::removal::delete_contacts(
        &e.st,
        newsletter::removal::DeleteContacts {
            ids: &[c.id],
            scope: &newsletter::permissions::Scope::All,
            block: true,
            confirm: true,
            actor: (None, "web"),
            now: e.t(),
        },
    )
    .await
    .unwrap();
    e.weiter(Duration::days(2));
    e.post(
        None,
        "/api/subscribe",
        json!({"email": "gone@example.test", "einwilligung": true, "website": "", "quelle": ""}),
    )
    .await
    .ok();
    assert_eq!(
        e.zahl("SELECT COUNT(*) FROM contact_entries WHERE email_norm = 'gone@example.test'")
            .await,
        0
    );
}

/// Card A4AC80AD: the assistant names a state like the recipient list does.
#[tokio::test]
async fn assistant_names_an_unconfirmed_address_like_the_recipient_list() {
    let e = env().await;
    e.post(
        None,
        "/api/subscribe",
        json!({"email": "open@example.test", "einwilligung": true, "website": "", "quelle": ""}),
    )
    .await
    .ok();
    let (err, _, text) = e
        .mcp(None, "contact", json!({"email": "open@example.test"}))
        .await;
    assert!(!err, "{text}");
    assert!(
        text.starts_with("open@example.test · unbestätigt\n"),
        "{text}"
    );
    let (err, _, text) = e
        .mcp(
            None,
            "contact_change_address",
            json!({"email": "open@example.test", "new_email": "new@example.test"}),
        )
        .await;
    assert!(!err, "{text}");
    assert!(
        text.contains("open@example.test war unbestätigt und ist ersetzt"),
        "{text}"
    );
}
