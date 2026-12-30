//! Tests of the HTTP interface against a real MariaDB (TEST_DATABASE_URL), mails in memory.

#[path = "gemeinsam/aufbau.rs"]
mod aufbau;
use aufbau::{MemMailer, datenbank, options};
#[path = "gemeinsam/turnstile.rs"]
mod turnstile;
use turnstile::turnstile_attrappe;

use axum::Router;
use axum::body::Body;
use axum::extract::ConnectInfo;
use axum::http::{HeaderMap, Request, StatusCode};
use chrono::{DateTime, Duration, TimeZone, Utc};
use http_body_util::BodyExt;
use newsletter::config::Texts;
use newsletter::installation::Installation;
use newsletter::mailer::Mail;
use newsletter::proxy::TrustedProxies;
use newsletter::store::{self, Store};
use newsletter::web::{Options, router};
use serde_json::{Value, json};
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use tower::ServiceExt;

const PUBLIC: &str = "http://news.example.test";

struct Env {
    app: Router,
    st: Store,
    mail: Arc<MemMailer>,
    now: Arc<Mutex<DateTime<Utc>>>,
}

struct Resp {
    status: StatusCode,
    headers: HeaderMap,
    body: String,
}

impl Resp {
    fn json(&self) -> Value {
        serde_json::from_str(&self.body)
            .unwrap_or_else(|e| panic!("kein JSON ({e}): {}", self.body))
    }
}

async fn env_with(proxies: &str, signup_limit: u32) -> Env {
    env_texts(proxies, signup_limit, Texts::default()).await
}

async fn env_texts(proxies: &str, signup_limit: u32, texts: Texts) -> Env {
    env_full(proxies, signup_limit, texts, 1000).await
}

async fn env_full(proxies: &str, signup_limit: u32, texts: Texts, mails_per_hour: u32) -> Env {
    env_opts(proxies, signup_limit, texts, mails_per_hour, None).await
}

async fn env_opts(
    proxies: &str,
    signup_limit: u32,
    texts: Texts,
    mails_per_hour: u32,
    website: Option<newsletter::website::Access>,
) -> Env {
    let st = datenbank("newsletter@example.test").await;
    let mail = Arc::new(MemMailer::default());
    let now = Arc::new(Mutex::new(
        Utc.with_ymd_and_hms(2026, 12, 3, 10, 0, 0).unwrap(),
    ));
    let n = now.clone();
    // Since tenants stage 2 the website connection is kept in the database per customer.
    let turnstile_url = website
        .as_ref()
        .map_or_else(String::new, |z| z.turnstile_url.clone());
    if let Some(z) = &website {
        newsletter::customer::save_settings(
            &st,
            &newsletter::customer::CustomerSettings {
                website_schluessel: Some(z.key.clone()),
                ..Default::default()
            },
            &newsletter::encryption::test_key(),
            None,
            Utc::now(),
        )
        .await
        .unwrap();
        sqlx::query("UPDATE mandanten SET turnstile_secret = ? WHERE id = 1")
            .bind(newsletter::encryption::test_key().encrypt(&z.turnstile_secret))
            .execute(st.pool())
            .await
            .unwrap();
    }
    // Since the .env cleanup the texts are in the customer's details (administration), not in the environment.
    let installation = Installation::neu(false, vec![], TrustedProxies::parse(proxies).unwrap());
    newsletter::customer::save_settings(
        &st,
        &newsletter::customer::CustomerSettings {
            thema: Some(texts.topic.clone()),
            ..Default::default()
        },
        &newsletter::encryption::test_key(),
        None,
        Utc::now(),
    )
    .await
    .unwrap();
    let app = router(Options {
        signup_limit,
        mail_limit_per_hour: mails_per_hour,
        clock: Arc::new(move || *n.lock().unwrap()),
        turnstile_url,
        ..options(&st, mail.clone(), PUBLIC, installation)
    });
    Env { app, st, mail, now }
}

async fn env() -> Env {
    env_with("", 1000).await
}

impl Env {
    async fn req(
        &self,
        method: &str,
        uri: &str,
        ctype: Option<&str>,
        body: &str,
        xff: Option<&str>,
    ) -> Resp {
        let mut b = Request::builder().method(method).uri(uri);
        if let Some(c) = ctype {
            b = b.header("content-type", c);
        }
        if let Some(x) = xff {
            b = b.header("x-forwarded-for", x);
        }
        let mut r = b.body(Body::from(body.to_string())).unwrap();
        r.extensions_mut()
            .insert(ConnectInfo(SocketAddr::from(([192, 0, 2, 1], 40000))));
        let res = self.app.clone().oneshot(r).await.unwrap();
        let status = res.status();
        let headers = res.headers().clone();
        let bytes = res.into_body().collect().await.unwrap().to_bytes();
        Resp {
            status,
            headers,
            body: String::from_utf8_lossy(&bytes).into_owned(),
        }
    }
    async fn get(&self, uri: &str) -> Resp {
        self.req("GET", uri, None, "", None).await
    }
    async fn post_json(&self, uri: &str, v: Value) -> Resp {
        self.req("POST", uri, Some("application/json"), &v.to_string(), None)
            .await
    }
    /// Sent mails, once their number no longer changes (sending runs in the background).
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
    fn advance(&self, d: Duration) {
        *self.now.lock().unwrap() += d;
    }
    fn now(&self) -> DateTime<Utc> {
        *self.now.lock().unwrap()
    }
    async fn contact(&self, email: &str) -> store::Contact {
        self.st.contact_by_email(email).await.expect("Kontakt")
    }
    async fn signup_token(&self, email: &str) -> String {
        let r = self.post_json("/api/subscribe", form(email)).await;
        assert_eq!(r.status, 200, "{}", r.body);
        token_from(&self.sent().await.last().unwrap().body)
    }
    async fn subscribed(&self, email: &str) -> store::Contact {
        let t = self.signup_token(email).await;
        self.st.confirm(&t, self.now(), "192.0.2.1").await.unwrap()
    }
}

fn form(email: &str) -> Value {
    json!({"email": email, "einwilligung": true, "website": "", "quelle": ""})
}

fn token_from(body: &str) -> String {
    let i = body.find("?token=").expect("Link in Mail") + "?token=".len();
    body[i..]
        .split(|c: char| c.is_whitespace())
        .next()
        .unwrap()
        .to_string()
}

const CSP: &str = "default-src 'none'; script-src 'self'; style-src 'self'; img-src 'self' data:; \
                   connect-src 'self'; worker-src blob:; frame-src 'self'; manifest-src 'self'; form-action 'self'; base-uri 'none'; frame-ancestors 'none'";

#[tokio::test]
async fn healthz() {
    let e = env().await;
    let r = e.get("/healthz").await;
    assert_eq!(r.status, 200);
    assert_eq!(r.json()["status"], "ok");
    let r = e.req("POST", "/healthz", None, "", None).await;
    assert_eq!(r.status, StatusCode::METHOD_NOT_ALLOWED);
}

#[tokio::test]
async fn healthz_ohne_datenbank() {
    let e = env().await;
    e.st.pool().close().await;
    let r = e.get("/healthz").await;
    assert_eq!(r.status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(r.json()["status"], "error");
}

/// Rule set HEALTH: /health process only (no dependencies), /ready with database and schema.
#[tokio::test]
async fn health_und_ready() {
    let e = env().await;
    let r = e.get("/health").await;
    assert_eq!(r.status, 200);
    assert_eq!(r.json()["status"], "ok");
    // The version is in both answers for healthcheck.sh (no secrets, only the program version).
    assert_eq!(r.json()["version"], env!("CARGO_PKG_VERSION"));
    let r = e.get("/ready").await;
    assert_eq!(r.status, 200);
    assert_eq!(r.json()["status"], "ok");
    assert_eq!(r.json()["version"], env!("CARGO_PKG_VERSION"));
    e.st.pool().close().await;
    assert_eq!(e.get("/health").await.status, 200);
    let r = e.get("/ready").await;
    assert_eq!(r.status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(r.json()["status"], "error");
}

#[tokio::test]
async fn unbekannter_pfad_404_und_startseite_leitet_um() {
    let e = env().await;
    // Unknown pages: status 404, but the interface shows an understandable page.
    let r = e.get("/gibtsnicht").await;
    assert_eq!(r.status, 404);
    assert!(r.body.contains("id=\"app\""), "{}", r.body);
    let r = e.get("/api/gibtsnicht").await;
    assert_eq!(r.status, 404);
    assert!(!r.body.contains("id=\"app\""));
    assert_eq!(e.get("/assets/gibtsnicht.js").await.status, 404);
    let r = e.get("/").await;
    assert_eq!(r.status, StatusCode::SEE_OTHER);
    assert_eq!(r.headers["location"], "/admin");
}

#[tokio::test]
async fn seiten_der_oberflaeche_und_sicherheits_kopfzeilen() {
    let e = env().await;
    for p in [
        "/subscribe",
        "/subscribe?quelle=flyer",
        "/confirm?token=x",
        "/unsubscribe?token=x",
        "/unsubscribe",
    ] {
        let r = e.get(p).await;
        assert_eq!(r.status, 200, "{p}");
        assert!(
            r.headers["content-type"]
                .to_str()
                .unwrap()
                .starts_with("text/html"),
            "{p}"
        );
        assert!(r.body.contains("id=\"app\""), "{p}: {}", r.body);
    }
    for p in [
        "/subscribe",
        "/healthz",
        "/api/settings",
        "/theme.css",
        "/gibtsnicht",
    ] {
        let r = e.get(p).await;
        assert_eq!(r.headers["content-security-policy"], CSP, "{p}");
        assert_eq!(r.headers["x-content-type-options"], "nosniff", "{p}");
        assert_eq!(r.headers["referrer-policy"], "no-referrer", "{p}");
    }
}

#[tokio::test]
async fn einstellungen_und_farben() {
    let e = env().await;
    let r = e.get("/api/settings").await;
    assert_eq!(r.status, 200);
    assert_eq!(
        r.json(),
        json!({
            "absender": "Beispielpraxis",
            "akzentfarbe": "#0054a3",
            "signup": {
                "title": "Newsletter",
                "above": "<p class=\"page-text\">Möchten Sie Neuigkeiten von uns per <span class=\"page-nobreak\">E-Mail</span> erhalten? Dann tragen Sie sich hier ein.</p>\n",
                "below": "",
                "email_label": "Ihre E-Mail-Adresse",
                "email_placeholder": "",
                "button": "Anmelden",
                "consent": "Ich möchte den Newsletter von der Beispielpraxis per E-Mail erhalten.",
                "consent_hint": "Die Abmeldung ist jederzeit über den Link in jeder E-Mail möglich.",
            },
            "thema": "",
            "datenschutz_url": null,
            "impressum_url": null,
        })
    );
    let r = e.get("/theme.css").await;
    assert_eq!(r.status, 200);
    assert!(
        r.headers["content-type"]
            .to_str()
            .unwrap()
            .starts_with("text/css")
    );
    assert!(
        r.body.contains("--akzent: #0054a3") && r.body.contains("prefers-color-scheme: dark"),
        "{}",
        r.body
    );
}

#[tokio::test]
async fn anmeldung_neue_adresse() {
    let e = env().await;
    let r = e
        .post_json("/api/subscribe", form("neu@example.test"))
        .await;
    assert_eq!(r.status, 200, "{}", r.body);
    assert_eq!(r.json()["ergebnis"], "danke");
    assert_eq!(r.headers["cache-control"], "no-store");
    let c = e.contact("neu@example.test").await;
    assert_eq!(c.status, "pending");
    assert_eq!(c.source, "website");
    assert_eq!(c.consent_text_version.as_deref(), Some("2026-12"));
    let sent = e.sent().await;
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].to, "neu@example.test");
    for s in [
        &format!("{PUBLIC}/confirm?token="),
        "Anmeldung bestätigen",
        "Beispielpraxis",
        "7 Tage",
    ] {
        assert!(sent[0].body.contains(s), "{s} fehlt");
    }
}

#[tokio::test]
async fn anmeldung_quelle() {
    let e = env().await;
    let mut f = form("q@example.test");
    f["quelle"] = json!(format!("  flyer-{}  ", "x".repeat(100)));
    assert_eq!(e.post_json("/api/subscribe", f).await.status, 200);
    let c = e.contact("q@example.test").await;
    assert_eq!(c.source.chars().count(), 64);
    assert!(c.source.starts_with("flyer-x"));
}

/// Control characters in the origin are not stored (they would otherwise end up in the CSV export).
#[tokio::test]
async fn anmeldung_quelle_ohne_steuerzeichen() {
    let e = env().await;
    let mut f = form("s@example.test");
    f["quelle"] = json!("flyer\r=1+1\n\tmehr");
    assert_eq!(e.post_json("/api/subscribe", f).await.status, 200);
    let c = e.contact("s@example.test").await;
    assert!(!c.source.chars().any(char::is_control), "{:?}", c.source);
    assert!(c.source.starts_with("flyer"));
}

#[tokio::test]
async fn anmeldung_ungueltige_eingaben() {
    let e = env().await;
    let cases = [
        ("leer", form("")),
        ("kaputt", form("keine-adresse")),
        ("mit Name", form("Max <max@example.test>")),
        ("zwei Adressen", form("a@example.test, b@example.test")),
        ("ohne Punkt", form("a@localhost")),
        (
            "ohne Häkchen",
            json!({"email": "ok@example.test", "einwilligung": false}),
        ),
    ];
    for (name, f) in cases {
        let r = e.post_json("/api/subscribe", f).await;
        assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{name}");
        assert!(
            r.json()["fehler"].as_str().is_some_and(|s| !s.is_empty()),
            "{name}"
        );
    }
    let r = e
        .post_json("/api/subscribe", json!({"email": "ok@example.test"}))
        .await;
    assert_eq!(r.json()["feld"], "einwilligung");
    assert!(
        r.json()["fehler"]
            .as_str()
            .unwrap()
            .starts_with("Bitte bestätigen Sie mit dem Häkchen")
    );
    let r = e.post_json("/api/subscribe", form("kaputt")).await;
    assert_eq!(r.json()["feld"], "email");
    assert!(r.json()["fehler"].as_str().unwrap().starts_with(
        "Bitte geben Sie eine gültige E-Mail-Adresse ein, zum Beispiel name@example.org."
    ));
    let r = e
        .req(
            "POST",
            "/api/subscribe",
            Some("application/json"),
            "{kaputt",
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
    assert_eq!(r.json()["fehler"], "Bitte versuchen Sie es noch einmal.");
    let r = e
        .req(
            "POST",
            "/api/subscribe",
            Some("application/json"),
            &"x".repeat(20_000),
            None,
        )
        .await;
    assert!(r.status.is_client_error(), "zu großer Body: {}", r.status);
    assert!(e.sent().await.is_empty());
    assert!(e.st.contact_by_email("ok@example.test").await.is_err());
}

#[tokio::test]
async fn anmeldung_honeypot() {
    let e = env().await;
    let mut f = form("bot@example.test");
    f["website"] = json!("http://spam.example.test");
    let r = e.post_json("/api/subscribe", f).await;
    assert_eq!(r.status, 200);
    assert_eq!(r.json()["ergebnis"], "danke");
    assert!(e.st.contact_by_email("bot@example.test").await.is_err());
    assert!(e.sent().await.is_empty());
}

#[tokio::test]
async fn gleiche_antwort_fuer_bekannte_adressen() {
    let e = env().await;
    let fresh = e.post_json("/api/subscribe", form("a@example.test")).await;
    let t1 = token_from(&e.sent().await[0].body);
    // Again at once: the same answer, but no second mail (limit per recipient, audit F3).
    let gleich = e.post_json("/api/subscribe", form("a@example.test")).await;
    assert_eq!(
        e.sent().await.len(),
        1,
        "innerhalb von 15 Minuten keine neue Mail"
    );
    assert_eq!((gleich.status, &gleich.body), (fresh.status, &fresh.body));
    e.advance(Duration::minutes(16));
    let pending = e.post_json("/api/subscribe", form("a@example.test")).await;
    assert_eq!(e.sent().await.len(), 2, "wartend: neue Mail");
    let t2 = token_from(&e.sent().await[1].body);
    assert_ne!(t1, t2);

    let c = e.st.confirm(&t2, e.now(), "192.0.2.1").await.unwrap();
    e.advance(Duration::hours(1));
    let subscribed = e.post_json("/api/subscribe", form("A@example.test")).await;
    assert_eq!(e.sent().await.len(), 3, "angemeldet: nur die Info-Mail");
    assert_eq!(e.sent().await[2].subject, "Sie sind bereits angemeldet");
    assert_eq!(e.contact("a@example.test").await, c);

    e.st.unsubscribe(c.unsubscribe_token.as_deref().unwrap(), e.now())
        .await
        .unwrap();
    let unsub = e.post_json("/api/subscribe", form("a@example.test")).await;
    assert_eq!(e.sent().await.len(), 4, "abgemeldet: neue Mail");
    // Until the confirmation the unsubscribe stays in place (audit F2).
    assert_eq!(e.contact("a@example.test").await.status, "unsubscribed");

    for (name, r) in [
        ("wartend", pending),
        ("angemeldet", subscribed),
        ("abgemeldet", unsub),
    ] {
        assert_eq!((r.status, &r.body), (fresh.status, &fresh.body), "{name}");
    }
}

#[tokio::test]
async fn anmeldung_mailfehler() {
    // A send failure is only logged; the answer is the same as for a subscribed
    // address (otherwise one could tell whether the address is known, audit F1).
    let e = env().await;
    *e.mail.fail.lock().unwrap() = true;
    let r = e.post_json("/api/subscribe", form("x@example.test")).await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(r.json()["ergebnis"], "danke");
}

#[tokio::test]
async fn drosselung_je_ip() {
    let e = env_with("", 5).await;
    for i in 0..5 {
        // without trust in the proxy X-Forwarded-For does not count
        let xff = format!("203.0.113.{i}");
        let r = e
            .req(
                "POST",
                "/api/subscribe",
                Some("application/json"),
                &form(&format!("r{i}@example.test")).to_string(),
                Some(&xff),
            )
            .await;
        assert_eq!(r.status, 200, "Anmeldung {}", i + 1);
    }
    let r = e.post_json("/api/subscribe", form("r6@example.test")).await;
    assert_eq!(r.status, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(r.json()["fehler"], "zuviele");
    e.advance(Duration::minutes(1));
    assert_eq!(
        e.post_json("/api/subscribe", form("spaeter@example.test"))
            .await
            .status,
        200
    );
}

#[tokio::test]
async fn drosselung_hinter_proxy() {
    let e = env_with("192.0.2.1", 5).await;
    let post = |email: &str, xff: &str| {
        let body = form(email).to_string();
        let xff = xff.to_string();
        let e = &e;
        async move {
            e.req(
                "POST",
                "/api/subscribe",
                Some("application/json"),
                &body,
                Some(&xff),
            )
            .await
            .status
        }
    };
    assert_eq!(post("p1@example.test", "198.51.100.1").await, 200);
    for i in 0..5 {
        assert_eq!(
            post(&format!("p{i}x@example.test"), "198.51.100.2").await,
            200
        );
    }
    assert_eq!(
        post("p3@example.test", "10.0.0.1, 198.51.100.2").await,
        StatusCode::TOO_MANY_REQUESTS
    );
}

#[tokio::test]
async fn bestaetigen_get_aendert_nichts() {
    let e = env().await;
    let tok = e.signup_token("scan@example.test").await;
    let r = e.get(&format!("/api/confirm?token={tok}")).await;
    assert_eq!(r.status, 200);
    assert_eq!(r.headers["cache-control"], "no-store");
    assert_eq!(e.contact("scan@example.test").await.status, "pending");
    assert_eq!(e.sent().await.len(), 1);
}

fn vereinstexte() -> Texts {
    Texts {
        topic: "Neuigkeiten aus dem Verein".into(),
    }
}

#[tokio::test]
async fn einstellungen_liefern_konfigurierte_texte() {
    let e = env_texts("", 1000, vereinstexte()).await;
    let r = e.get("/api/settings").await;
    assert_eq!(r.status, 200);
    let j = r.json();
    assert_eq!(j["thema"], "Neuigkeiten aus dem Verein");
}

#[tokio::test]
async fn willkommens_mail_mit_konfiguriertem_thema() {
    let e = env_texts("", 1000, vereinstexte()).await;
    let tok = e.signup_token("thema@example.test").await;
    let r = e.post_json("/api/confirm", json!({"token": tok})).await;
    assert_eq!(r.status, 200, "{}", r.body);
    let w = e.sent().await.last().unwrap().clone();
    assert!(
        w.body
            .contains("unseren Newsletter mit Neuigkeiten aus dem Verein."),
        "{}",
        w.body
    );
}

#[tokio::test]
async fn bestaetigen_post() {
    let e = env().await;
    let tok = e.signup_token("ja@example.test").await;
    e.advance(Duration::hours(1));
    let r = e.post_json("/api/confirm", json!({"token": tok})).await;
    assert_eq!(r.status, 200, "{}", r.body);
    assert_eq!(r.json()["ergebnis"], "bestaetigt");
    assert_eq!(r.headers["cache-control"], "no-store");
    let c = e.contact("ja@example.test").await;
    assert_eq!(c.status, "subscribed");
    assert_eq!(c.confirmed_at.unwrap().to_string(), "2026-12-03 11:00:00");

    let w = e.sent().await.last().unwrap().clone();
    assert_eq!(w.to, "ja@example.test");
    assert!(w.subject.contains("Willkommen"));
    let link = format!(
        "{PUBLIC}/unsubscribe?token={}",
        c.unsubscribe_token.unwrap()
    );
    assert!(
        w.headers
            .contains(&("List-Unsubscribe".into(), format!("<{link}>")))
    );
    assert!(w.headers.contains(&(
        "List-Unsubscribe-Post".into(),
        "List-Unsubscribe=One-Click".into()
    )));
    assert!(w.body.contains(&link));
    assert!(
        w.body
            .contains("Ab jetzt erhalten Sie unseren Newsletter.\n"),
        "{}",
        w.body
    );

    // A second opening says so instead of "Link abgelaufen" and confirms nothing again (card 8C22F95F).
    let mails = e.sent().await.len();
    let again = e.post_json("/api/confirm", json!({"token": tok})).await;
    assert_eq!(again.status, 200, "{}", again.body);
    assert_eq!(again.json()["ergebnis"], "schon-bestaetigt");
    assert_eq!(e.sent().await.len(), mails);
}

#[tokio::test]
async fn bestaetigen_trotz_mailfehler() {
    let e = env().await;
    let tok = e.signup_token("trotzdem@example.test").await;
    *e.mail.fail.lock().unwrap() = true;
    let r = e.post_json("/api/confirm", json!({"token": tok})).await;
    assert_eq!(r.status, 200);
    assert_eq!(
        e.contact("trotzdem@example.test").await.status,
        "subscribed"
    );
}

/// An unknown or used confirmation link: error and kind as before, plus the page "Link abgelaufen" from
/// "Mails an Leser" (card 336C5489).
fn expired_page(v: &Value) {
    assert_eq!(v["fehler"], "link-ungueltig", "{v}");
    assert_eq!(v["art"], "bestaetigen", "{v}");
    assert_eq!(
        v["page"]["title"], "Dieser Link ist nicht mehr gültig",
        "{v}"
    );
    assert!(
        v["page"]["html"]
            .as_str()
            .unwrap()
            .contains("Schon bestätigt?"),
        "{v}"
    );
}

#[tokio::test]
async fn bestaetigen_unbekannt_und_abgelaufen() {
    let e = env().await;
    let r = e.get("/api/confirm?token=gibtsnicht").await;
    assert_eq!(r.status, 404);
    expired_page(&r.json());
    assert_eq!(
        e.post_json("/api/confirm", json!({"token": "gibtsnicht"}))
            .await
            .status,
        404
    );
    assert_eq!(e.get("/api/confirm").await.status, 404);

    let tok = e.signup_token("alt@example.test").await;
    e.advance(Duration::days(7) + Duration::minutes(1));
    assert_eq!(
        e.get(&format!("/api/confirm?token={tok}")).await.status,
        StatusCode::GONE
    );
    let r = e.post_json("/api/confirm", json!({"token": tok})).await;
    assert_eq!(r.status, StatusCode::GONE);
    assert_eq!(r.json()["fehler"], "link-ungueltig");
    assert_eq!(e.contact("alt@example.test").await.status, "pending");
}

#[tokio::test]
async fn abmelden_ueber_die_seite() {
    let e = env().await;
    let c = e.subscribed("raus@example.test").await;
    let tok = c.unsubscribe_token.unwrap();
    let r = e.get(&format!("/api/unsubscribe?token={tok}")).await;
    assert_eq!(r.status, 200);
    assert_eq!(
        e.contact("raus@example.test").await.status,
        "subscribed",
        "GET ändert nichts"
    );
    for _ in 0..2 {
        let r = e.post_json("/api/unsubscribe", json!({"token": tok})).await;
        assert_eq!(r.status, 200);
        assert_eq!(r.json()["ergebnis"], "abgemeldet");
        assert_eq!(r.headers["cache-control"], "no-store");
    }
    let c = e.contact("raus@example.test").await;
    assert_eq!(c.status, "unsubscribed");
    assert!(c.unsubscribed_at.is_some());
}

#[tokio::test]
async fn abmelden_ein_klick_nach_rfc8058() {
    let e = env().await;
    let c = e.subscribed("klick@example.test").await;
    let (_, h) = newsletter::links::unsubscribe(PUBLIC, c.unsubscribe_token.as_deref().unwrap());
    let url = h[0]
        .1
        .trim_matches(['<', '>'])
        .strip_prefix(PUBLIC)
        .unwrap()
        .to_string();
    let r = e
        .req(
            "POST",
            &url,
            Some("application/x-www-form-urlencoded"),
            "List-Unsubscribe=One-Click",
            None,
        )
        .await;
    assert_eq!(r.status, 200, "{}", r.body);
    assert_eq!(e.contact("klick@example.test").await.status, "unsubscribed");
    assert!(r.body.contains("Sie sind abgemeldet"));
    let r = e
        .req(
            "POST",
            "/unsubscribe?token=gibtsnicht",
            Some("application/x-www-form-urlencoded"),
            "List-Unsubscribe=One-Click",
            None,
        )
        .await;
    assert_eq!(r.status, 404);
    assert!(r.body.contains("nicht mehr gültig"));
}

#[tokio::test]
async fn abmelden_unbekannt() {
    let e = env().await;
    assert_eq!(e.get("/api/unsubscribe?token=gibtsnicht").await.status, 404);
    let r = e
        .post_json("/api/unsubscribe", json!({"token": "gibtsnicht"}))
        .await;
    assert_eq!(r.status, 404);
    assert_eq!(
        r.json(),
        json!({"fehler": "link-ungueltig", "art": "abmelden"})
    );
}

#[tokio::test]
async fn einwilligungsnachweis_mit_ip() {
    let e = env().await;
    let tok = e.signup_token("ip@example.test").await;
    let c = e.contact("ip@example.test").await;
    assert_eq!(c.signup_ip.as_deref(), Some("192.0.2.1"));
    assert_eq!(c.confirm_ip, None);
    e.post_json("/api/confirm", json!({"token": tok})).await;
    let c = e.contact("ip@example.test").await;
    assert_eq!(c.confirm_ip.as_deref(), Some("192.0.2.1"));

    // Behind our own proxy the last entry of X-Forwarded-For counts.
    let e = env_with("192.0.2.1", 1000).await;
    let r = e
        .req(
            "POST",
            "/api/subscribe",
            Some("application/json"),
            &form("proxy@example.test").to_string(),
            Some("10.0.0.1, 198.51.100.4"),
        )
        .await;
    assert_eq!(r.status, 200);
    let tok = token_from(&e.sent().await[0].body);
    let r = e
        .req(
            "POST",
            "/api/confirm",
            Some("application/json"),
            &json!({"token": tok}).to_string(),
            Some("2001:db8::5"),
        )
        .await;
    assert_eq!(r.status, 200);
    let c = e.contact("proxy@example.test").await;
    assert_eq!(c.signup_ip.as_deref(), Some("198.51.100.4"));
    assert_eq!(c.confirm_ip.as_deref(), Some("2001:db8::5"));
}

fn linkform(email: &str) -> Value {
    json!({"email": email, "website": ""})
}

#[tokio::test]
async fn abmeldelink_fuer_angemeldete_adresse() {
    let e = env().await;
    let c = e.subscribed("vergessen@example.test").await;
    let vorher = e.sent().await.len();
    let r = e
        .post_json(
            "/api/unsubscribe-link",
            linkform(" Vergessen@example.test "),
        )
        .await;
    assert_eq!(r.status, 200, "{}", r.body);
    assert_eq!(r.json(), json!({"ergebnis": "gesendet"}));
    assert_eq!(r.headers["cache-control"], "no-store");
    let sent = e.sent().await;
    assert_eq!(sent.len(), vorher + 1);
    let m = sent.last().unwrap();
    assert_eq!(m.to, "vergessen@example.test");
    assert_eq!(m.subject, "Vom Newsletter abmelden");
    let (link, headers) =
        newsletter::links::unsubscribe(PUBLIC, c.unsubscribe_token.as_deref().unwrap());
    assert!(m.body.contains(&link), "{}", m.body);
    assert_eq!(m.headers, headers);
    assert_eq!(
        e.contact("vergessen@example.test").await.status,
        "subscribed",
        "Anfordern allein meldet nicht ab"
    );
}

#[tokio::test]
async fn abmeldelink_ohne_auskunft_ueber_adressen() {
    let e = env().await;
    let angemeldet = {
        e.subscribed("da@example.test").await;
        e.post_json("/api/unsubscribe-link", linkform("da@example.test"))
            .await
    };
    let n = e.sent().await.len();
    e.signup_token("wartet@example.test").await;
    let c = e.subscribed("weg@example.test").await;
    e.st.unsubscribe(c.unsubscribe_token.as_deref().unwrap(), e.now())
        .await
        .unwrap();
    let n2 = e.sent().await.len();
    assert!(n2 > n);
    for addr in [
        "unbekannt@example.test",
        "wartet@example.test",
        "weg@example.test",
    ] {
        let r = e.post_json("/api/unsubscribe-link", linkform(addr)).await;
        assert_eq!(
            (r.status, &r.body),
            (angemeldet.status, &angemeldet.body),
            "{addr}"
        );
    }
    let mut bot = linkform("da@example.test");
    bot["website"] = json!("http://spam.example.test");
    let r = e.post_json("/api/unsubscribe-link", bot).await;
    assert_eq!(
        (r.status, &r.body),
        (angemeldet.status, &angemeldet.body),
        "Honeypot"
    );
    assert_eq!(e.sent().await.len(), n2, "keine Mail");
}

#[tokio::test]
async fn abmeldelink_ungueltige_adresse() {
    let e = env().await;
    for bad in ["", "keine-adresse", "a@localhost"] {
        let r = e.post_json("/api/unsubscribe-link", linkform(bad)).await;
        assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{bad:?}");
        assert_eq!(r.json()["feld"], "email");
        assert_eq!(
            r.json()["fehler"],
            "Bitte geben Sie eine gültige E-Mail-Adresse ein, zum Beispiel name@example.org."
        );
    }
    assert!(e.sent().await.is_empty());
}

#[tokio::test]
async fn abmeldelink_gedrosselt() {
    let e = env_with("", 5).await;
    for i in 0..5 {
        let r = e
            .post_json(
                "/api/unsubscribe-link",
                linkform(&format!("d{i}@example.test")),
            )
            .await;
        assert_eq!(r.status, 200);
    }
    let r = e
        .post_json("/api/unsubscribe-link", linkform("d9@example.test"))
        .await;
    assert_eq!(r.status, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(r.json()["fehler"], "zuviele");
    // Own counter: signing up stays possible.
    assert_eq!(
        e.post_json("/api/subscribe", form("neu@example.test"))
            .await
            .status,
        200
    );
}

#[tokio::test]
async fn bereinigte_adresse_ohne_abmeldelink_und_neu_anmelden_mit_double_opt_in() {
    let e = env().await;
    sqlx::query(
        "INSERT INTO contacts (email, status, source, unsubscribe_token) VALUES (?, 'cleaned', 'test', ?)",
    )
    .bind("bereinigt@example.test")
    .bind(newsletter::links::new_token())
    .execute(e.st.pool())
    .await
    .unwrap();
    let r = e
        .post_json("/api/unsubscribe-link", linkform("bereinigt@example.test"))
        .await;
    assert_eq!(r.status, 200);
    assert!(
        e.sent().await.is_empty(),
        "keine Mail an bereinigte Adresse"
    );
    let tok = e.signup_token("bereinigt@example.test").await;
    assert_eq!(e.sent().await.len(), 1, "nur die Bestätigungs-Mail");
    assert_eq!(e.contact("bereinigt@example.test").await.status, "cleaned");
    let r = e.post_json("/api/confirm", json!({"token": tok})).await;
    assert_eq!(r.status, 200, "{}", r.body);
    assert_eq!(
        e.contact("bereinigt@example.test").await.status,
        "subscribed"
    );
}

async fn anmelden(e: &Env, email: &str, xff: &str) {
    let r = e
        .req(
            "POST",
            "/api/subscribe",
            Some("application/json"),
            &form(email).to_string(),
            Some(xff),
        )
        .await;
    assert_eq!(r.status, 200, "{}", r.body);
}

#[tokio::test]
async fn proxy_liste_gefaelscht_und_zwei_stufen() {
    // The connection (192.0.2.1) is no trusted proxy: the header is forged and does not count.
    let e = env_with("10.0.0.0/8", 1000).await;
    anmelden(&e, "fremd@example.test", "198.51.100.9, 10.0.0.1").await;
    assert_eq!(
        e.contact("fremd@example.test").await.signup_ip.as_deref(),
        Some("192.0.2.1")
    );
    // Two stages: connection from our own proxy, before it another proxy of our own.
    let e = env_with("192.0.2.1, 10.0.0.0/8", 1000).await;
    anmelden(
        &e,
        "zwei@example.test",
        "203.0.113.1, 198.51.100.9, 10.1.2.3",
    )
    .await;
    assert_eq!(
        e.contact("zwei@example.test").await.signup_ip.as_deref(),
        Some("198.51.100.9")
    );
    // IPv6 and an invalid chain
    anmelden(&e, "sechs@example.test", "2001:db8::9").await;
    assert_eq!(
        e.contact("sechs@example.test").await.signup_ip.as_deref(),
        Some("2001:db8::9")
    );
    anmelden(&e, "kaputt@example.test", "198.51.100.9, unbekannt").await;
    assert_eq!(
        e.contact("kaputt@example.test").await.signup_ip.as_deref(),
        Some("192.0.2.1")
    );
}

impl Env {
    /// POST with any content type and optional `Origin` (like a browser of a foreign page).
    async fn post_raw(
        &self,
        uri: &str,
        ctype: Option<&str>,
        origin: Option<&str>,
        body: &str,
    ) -> Resp {
        let mut b = Request::builder().method("POST").uri(uri);
        if let Some(c) = ctype {
            b = b.header("content-type", c);
        }
        if let Some(o) = origin {
            b = b.header("origin", o);
        }
        let mut r = b.body(Body::from(body.to_string())).unwrap();
        r.extensions_mut()
            .insert(ConnectInfo(SocketAddr::from(([192, 0, 2, 9], 40000))));
        let res = self.app.clone().oneshot(r).await.unwrap();
        let status = res.status();
        let headers = res.headers().clone();
        let bytes = res.into_body().collect().await.unwrap().to_bytes();
        Resp {
            status,
            headers,
            body: String::from_utf8_lossy(&bytes).into_owned(),
        }
    }
}

/// F6: foreign websites must not be able to trigger anything through their visitors' browsers (CSRF).
#[tokio::test]
async fn api_nimmt_keine_anfragen_fremder_webseiten_an() {
    let e = env().await;
    let abonniert = "f6-abonniert@example.test";
    e.subscribed(abonniert).await;
    let vorher = e.sent().await.len();
    let neu = "f6-neu@example.test";
    let anmelden = json!({"email": neu, "einwilligung": true}).to_string();
    let link = json!({"email": abonniert}).to_string();

    // Without a preflight a browser sends text/plain (or form types): 415.
    for ctype in [
        Some("text/plain"),
        Some("text/plain;charset=UTF-8"),
        Some("application/x-www-form-urlencoded"),
        Some("multipart/form-data; boundary=x"),
        None,
    ] {
        for (pfad, body) in [
            ("/api/subscribe", &anmelden),
            ("/api/unsubscribe-link", &link),
        ] {
            let r = e.post_raw(pfad, ctype, None, body).await;
            assert_eq!(
                r.status,
                StatusCode::UNSUPPORTED_MEDIA_TYPE,
                "{pfad} {ctype:?}: {}",
                r.body
            );
        }
    }
    // Foreign origin, also with JSON: 403.
    for origin in [
        "http://fremd.example.test",
        "null",
        "http://news.example.test:8080",
        "https://news.example.test",
    ] {
        for (pfad, body) in [
            ("/api/subscribe", &anmelden),
            ("/api/unsubscribe-link", &link),
        ] {
            let r = e
                .post_raw(pfad, Some("application/json"), Some(origin), body)
                .await;
            assert_eq!(
                r.status,
                StatusCode::FORBIDDEN,
                "{pfad} {origin}: {}",
                r.body
            );
        }
    }
    // Nothing created, nothing sent.
    assert!(
        e.st.contact_by_email(neu).await.is_err(),
        "Kontakt angelegt"
    );
    assert_eq!(e.sent().await.len(), vorher, "Mail verschickt");

    // Confirming and unsubscribing through the API are protected the same way.
    let t = e.signup_token("f6-wartend@example.test").await;
    let r = e
        .post_raw(
            "/api/confirm",
            Some("text/plain"),
            None,
            &json!({"token": t}).to_string(),
        )
        .await;
    assert_eq!(r.status, StatusCode::UNSUPPORTED_MEDIA_TYPE);
    assert_eq!(e.contact("f6-wartend@example.test").await.status, "pending");
    let c = e.contact(abonniert).await;
    let r = e
        .post_raw(
            "/api/unsubscribe",
            Some("application/json"),
            Some("http://fremd.example.test"),
            &json!({"token": c.unsubscribe_token}).to_string(),
        )
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    assert_eq!(e.contact(abonniert).await.status, "subscribed");

    // Our own interface (same origin, JSON, also with charset) still works.
    let r = e
        .post_raw(
            "/api/subscribe",
            Some("application/json; charset=utf-8"),
            Some(PUBLIC),
            &anmelden,
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    assert_eq!(e.contact(neu).await.status, "pending");

    // One-click unsubscribe (RFC 8058) comes as a form, often with a foreign or no Origin: still allowed.
    let tok = c.unsubscribe_token.unwrap();
    let r = e
        .post_raw(
            &format!("/unsubscribe?token={tok}"),
            Some("application/x-www-form-urlencoded"),
            Some("null"),
            "List-Unsubscribe=One-Click",
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    assert_eq!(e.contact(abonniert).await.status, "unsubscribed");
}

/// F1: neither response time nor status reveal whether an address is subscribed.
#[tokio::test]
async fn f1_antwort_verraet_keinen_abonnentenstatus() {
    let e = env().await;
    let dabei = "f1-dabei@example.test";
    e.subscribed(dabei).await;
    let vorher = e.sent().await.len();
    // Slow mail server: the answer must not wait for the send.
    *e.mail.delay_ms.lock().unwrap() = 3000;
    let mal = |pfad: &'static str, email: &'static str| {
        let e = &e;
        async move {
            let body = if pfad == "/api/subscribe" {
                form(email)
            } else {
                json!({"email": email})
            };
            let t = std::time::Instant::now();
            let r = e.post_json(pfad, body).await;
            (r.status, r.body, t.elapsed())
        }
    };
    for pfad in ["/api/subscribe", "/api/unsubscribe-link"] {
        let (s1, b1, d1) = mal(pfad, dabei).await;
        let (s2, b2, d2) = mal(pfad, "f1-unbekannt@example.test").await;
        assert_eq!((s1, &b1), (s2, &b2), "{pfad}: gleiche Antwort");
        assert_eq!(s1, StatusCode::OK, "{pfad}: {b1}");
        for d in [d1, d2] {
            assert!(d < std::time::Duration::from_millis(1500), "{pfad}: {d:?}");
        }
    }
    // The mails still go out: confirmation to the new, unsubscribe link to the subscribed address.
    for _ in 0..200 {
        let both = {
            let sent = e.mail.sent.lock().unwrap();
            ["f1-unbekannt@example.test", dabei]
                .iter()
                .all(|to| sent[vorher..].iter().any(|m| m.to == *to))
        };
        if both {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    let sent = e.sent().await;
    let an = |to: &str| sent[vorher..].iter().filter(|m| m.to == to).count();
    assert_eq!(an("f1-unbekannt@example.test"), 1);
    // Already subscribed: the unsubscribe link plus the "already subscribed" mail.
    assert_eq!(an(dabei), 2);

    // Mail server gone: the same answer for subscribed and unknown, no 503.
    *e.mail.delay_ms.lock().unwrap() = 0;
    *e.mail.fail.lock().unwrap() = true;
    let (s1, b1, _) = mal("/api/subscribe", dabei).await;
    let (s2, b2, _) = mal("/api/subscribe", "f1-neu@example.test").await;
    assert_eq!((s1, &b1), (s2, &b2));
    assert_eq!(s1, StatusCode::OK, "{b1}");
}

fn mails_an(sent: &[newsletter::mailer::Mail], to: &str) -> usize {
    sent.iter().filter(|m| m.to == to).count()
}

/// F3: per recipient at most one confirmation or link mail per 15 minutes and 5 per day,
/// with an unchanged answer; the link of the first mail stays valid.
#[tokio::test]
async fn f3_mailgrenze_je_empfaenger() {
    let e = env().await;
    let ziel = "f3-ziel@example.test";
    for _ in 0..20 {
        let r = e.post_json("/api/subscribe", form(ziel)).await;
        assert_eq!(r.status, StatusCode::OK);
        assert_eq!(r.json()["ergebnis"], "danke");
    }
    let sent = e.sent().await;
    assert_eq!(mails_an(&sent, ziel), 1, "nur eine Mail im Zeitfenster");
    let t1 = token_from(&sent[0].body);
    e.st.bestaetigung(&t1, e.now())
        .await
        .expect("erster Link gilt weiter");
    e.advance(Duration::minutes(16));
    e.post_json("/api/subscribe", form(ziel)).await;
    assert_eq!(mails_an(&e.sent().await, ziel), 2, "nach 15 Minuten wieder");
    for _ in 0..10 {
        e.advance(Duration::minutes(16));
        e.post_json("/api/subscribe", form(ziel)).await;
    }
    assert_eq!(mails_an(&e.sent().await, ziel), 5, "höchstens 5 je Tag");
    e.advance(Duration::days(1));
    e.post_json("/api/subscribe", form(ziel)).await;
    assert_eq!(mails_an(&e.sent().await, ziel), 6, "am nächsten Tag wieder");

    // Unsubscribe link to a subscribed address: the same.
    let abo = "f3-abo@example.test";
    e.subscribed(abo).await;
    let vorher = mails_an(&e.sent().await, abo);
    for _ in 0..10 {
        let r = e.post_json("/api/unsubscribe-link", linkform(abo)).await;
        assert_eq!(r.status, StatusCode::OK);
    }
    assert_eq!(mails_an(&e.sent().await, abo), vorher + 1);
}

/// F3: the throttle per IP counts IPv6 addresses per /64 (one connection has a whole /64).
#[tokio::test]
async fn f3_drossel_ipv6_je_64() {
    let e = env_with("192.0.2.1", 5).await;
    let mut status = vec![];
    for i in 1..=6 {
        let r = e
            .req(
                "POST",
                "/api/subscribe",
                Some("application/json"),
                &form(&format!("f3-v6-{i}@example.test")).to_string(),
                Some(&format!("2001:db8:1:2::{i:x}")),
            )
            .await;
        status.push(r.status.as_u16());
    }
    assert_eq!(status, [200, 200, 200, 200, 200, 429]);
    let r = e
        .req(
            "POST",
            "/api/subscribe",
            Some("application/json"),
            &form("f3-v6-anders@example.test").to_string(),
            Some("2001:db8:1:3::1"),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "anderes /64");
}

/// F3: the hourly budget of a customer for confirmation and link mails; beyond it the reader sees an error.
#[tokio::test]
async fn f3_hourly_limit_per_customer() {
    let e = env_full("", 1000, Texts::default(), 3).await;
    for i in 0..5 {
        let r = e
            .post_json(
                "/api/subscribe",
                form(&format!("f3-gesamt-{i}@example.test")),
            )
            .await;
        assert_eq!(r.status.as_u16(), if i < 3 { 200 } else { 429 });
    }
    assert_eq!(e.sent().await.len(), 3);
    e.advance(Duration::minutes(61));
    e.post_json("/api/subscribe", form("f3-gesamt-neu@example.test"))
        .await;
    assert_eq!(e.sent().await.len(), 4);
}

/// F5: one normal form of the address; a similar looking address does not hit a foreign contact,
/// and mails only go to the stored address.
#[tokio::test]
async fn f5_normalform_und_versand_an_gespeicherte_adresse() {
    let e = env().await;
    let opfer = "victim@example.test";
    let c = e.subscribed(opfer).await;
    e.st.unsubscribe(c.unsubscribe_token.as_deref().unwrap(), e.now())
        .await
        .unwrap();
    e.advance(Duration::hours(1));
    let vorher = e.sent().await.len();
    // Non-ASCII in the local part (İ U+0130, Kelvin sign U+212A): rejected, nothing happens.
    for falsch in ["v\u{130}ctim@example.test", "victim\u{212A}@example.test"] {
        let r = e.post_json("/api/subscribe", form(falsch)).await;
        assert_eq!(
            r.status,
            StatusCode::UNPROCESSABLE_ENTITY,
            "{falsch}: {}",
            r.body
        );
        let r = e.post_json("/api/unsubscribe-link", linkform(falsch)).await;
        assert_eq!(
            r.status,
            StatusCode::UNPROCESSABLE_ENTITY,
            "{falsch}: {}",
            r.body
        );
    }
    assert_eq!(e.sent().await.len(), vorher, "keine Mail");
    assert_eq!(e.contact(opfer).await.status, "unsubscribed");

    // Upper/lower case in the ASCII part is the same address; the mail goes to the stored spelling.
    let r = e
        .post_json("/api/subscribe", form("VICTIM@Example.Test"))
        .await;
    assert_eq!(r.status, StatusCode::OK);
    let sent = e.sent().await;
    assert_eq!(sent.len(), vorher + 1);
    assert_eq!(sent.last().unwrap().to, opfer);

    // Internationalised domain: stored and written to in ASCII form (IDNA).
    let r = e
        .post_json("/api/subscribe", form("idn@B\u{dc}CHER.example.test"))
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    let c = e.contact("idn@xn--bcher-kva.example.test").await;
    assert_eq!(c.email, "idn@xn--bcher-kva.example.test");
    assert_eq!(
        e.sent().await.last().unwrap().to,
        "idn@xn--bcher-kva.example.test"
    );
}

// ---- Signup through the website's server (PHP library, key + Turnstile) ----

const WEBSITE_KEY: &str = "beispiel-schluessel-0123456789abcdef";

async fn env_website(signup_limit: u32) -> (Env, Arc<Mutex<Vec<String>>>) {
    let (url, gesehen) = turnstile_attrappe().await;
    let z = newsletter::website::Access {
        key: WEBSITE_KEY.into(),
        turnstile_secret: "turnstile-geheim".into(),
        turnstile_url: url,
    };
    (
        env_opts("", signup_limit, Texts::default(), 1000, Some(z)).await,
        gesehen,
    )
}

impl Env {
    /// Signed request like the PHP library; `zeit_versatz` shifts the timestamp (seconds).
    async fn website(&self, v: Value, schluessel: &str, zeit_versatz: i64) -> Resp {
        let body = v.to_string();
        let zeit = self.now().timestamp() + zeit_versatz;
        let sig = newsletter::website::signature(schluessel, zeit, body.as_bytes());
        let mut r = Request::builder()
            .method("POST")
            .uri("/api/website/anmelden")
            .header("content-type", "application/json")
            .header("x-newsletter-zeit", zeit.to_string())
            .header("x-newsletter-signatur", sig)
            .body(Body::from(body))
            .unwrap();
        // The connection comes from the website's server (not in a proxy list).
        r.extensions_mut()
            .insert(ConnectInfo(SocketAddr::from(([192, 0, 2, 10], 40000))));
        let res = self.app.clone().oneshot(r).await.unwrap();
        let status = res.status();
        let headers = res.headers().clone();
        let bytes = res.into_body().collect().await.unwrap().to_bytes();
        Resp {
            status,
            headers,
            body: String::from_utf8_lossy(&bytes).into_owned(),
        }
    }
}

fn website_form(email: &str, leser_ip: &str, turnstile: &str) -> Value {
    json!({"email": email, "einwilligung": true, "website": "", "quelle": "",
           "leser_ip": leser_ip, "turnstile": turnstile})
}

#[tokio::test]
async fn website_anmeldung_speichert_die_leser_ip_und_prueft_turnstile_mit_ihr() {
    let (e, gesehen) = env_website(1000).await;
    let r = e
        .website(
            website_form("w1@example.test", "198.51.100.50", "gut"),
            WEBSITE_KEY,
            0,
        )
        .await;
    assert_eq!(r.status, 200, "{}", r.body);
    assert_eq!(r.json()["ergebnis"], "danke");
    let c = e.contact("w1@example.test").await;
    assert_eq!(c.signup_ip.as_deref(), Some("198.51.100.50"));
    assert_eq!(c.source, "website");
    assert_eq!(*gesehen.lock().unwrap(), vec!["198.51.100.50".to_string()]);
    assert_eq!(e.sent().await.len(), 1, "Bestätigungs-Mail");
}

#[tokio::test]
async fn website_anmeldung_ohne_gueltige_signatur_wird_abgewiesen() {
    let (e, gesehen) = env_website(1000).await;
    let f = website_form("w2@example.test", "198.51.100.51", "gut");
    // wrong key, time too old, time too far in the future
    for (k, versatz) in [
        ("falscher-schluessel-0123456789abcdef", 0),
        (WEBSITE_KEY, -301),
        (WEBSITE_KEY, 301),
    ] {
        let r = e.website(f.clone(), k, versatz).await;
        assert_eq!(r.status, 401, "{k} {versatz}: {}", r.body);
    }
    // without headers
    let r = e.post_json("/api/website/anmelden", f).await;
    assert_eq!(r.status, 401, "{}", r.body);
    assert!(e.st.contact_by_email("w2@example.test").await.is_err());
    assert!(
        gesehen.lock().unwrap().is_empty(),
        "Turnstile erst nach der Signatur"
    );
    assert!(e.sent().await.is_empty());
}

#[tokio::test]
async fn website_anmeldung_bei_turnstile_fehler() {
    let (e, _) = env_website(1000).await;
    // wrong and missing token: the reader can try again
    for t in ["schlecht", ""] {
        let r = e
            .website(
                website_form("w3@example.test", "198.51.100.52", t),
                WEBSITE_KEY,
                0,
            )
            .await;
        assert_eq!(r.status, 422, "{t:?}: {}", r.body);
        assert_eq!(r.json()["feld"], "turnstile");
    }
    // service unreachable: reject (503), store nothing
    let r = e
        .website(
            website_form("w3@example.test", "198.51.100.52", "kaputt"),
            WEBSITE_KEY,
            0,
        )
        .await;
    assert_eq!(r.status, 503, "{}", r.body);
    assert!(e.st.contact_by_email("w3@example.test").await.is_err());
    assert!(e.sent().await.is_empty());
}

#[tokio::test]
async fn website_anmeldung_prueft_eingaben_vor_turnstile() {
    let (e, gesehen) = env_website(1000).await;
    let mut f = website_form("keine-adresse", "198.51.100.53", "gut");
    let r = e.website(f.clone(), WEBSITE_KEY, 0).await;
    assert_eq!(r.status, 422);
    assert_eq!(r.json()["feld"], "email");
    f["email"] = json!("w4@example.test");
    f["einwilligung"] = json!(false);
    let r = e.website(f.clone(), WEBSITE_KEY, 0).await;
    assert_eq!(r.json()["feld"], "einwilligung");
    f["einwilligung"] = json!(true);
    f["leser_ip"] = json!("kein-ip");
    let r = e.website(f.clone(), WEBSITE_KEY, 0).await;
    assert_eq!(r.status, 400, "{}", r.body);
    // Honeypot: same answer, nothing happens
    f["leser_ip"] = json!("198.51.100.53");
    f["website"] = json!("http://spam.example.test");
    let r = e.website(f, WEBSITE_KEY, 0).await;
    assert_eq!(r.status, 200);
    assert!(gesehen.lock().unwrap().is_empty());
    assert!(e.sent().await.is_empty());
}

#[tokio::test]
async fn website_anmeldung_drosselt_je_leser_ip() {
    let (e, _) = env_website(2).await;
    for i in 0..2 {
        let r = e
            .website(
                website_form(&format!("d{i}@example.test"), "198.51.100.60", "gut"),
                WEBSITE_KEY,
                0,
            )
            .await;
        assert_eq!(r.status, 200, "{}", r.body);
    }
    let r = e
        .website(
            website_form("d2@example.test", "198.51.100.60", "gut"),
            WEBSITE_KEY,
            0,
        )
        .await;
    assert_eq!(r.status, 429);
    // another reader through the same website server is not affected
    let r = e
        .website(
            website_form("d3@example.test", "198.51.100.61", "gut"),
            WEBSITE_KEY,
            0,
        )
        .await;
    assert_eq!(r.status, 200, "{}", r.body);
}

#[tokio::test]
async fn website_anmeldung_ist_ohne_schluessel_aus() {
    let e = env().await;
    let r = e
        .website(
            website_form("w5@example.test", "198.51.100.54", "gut"),
            WEBSITE_KEY,
            0,
        )
        .await;
    assert_eq!(r.status, 404, "{}", r.body);
}

// ---- Mail limits per source and per customer ----

/// Signup through the trusted proxy, so that every reader has an own source address.
async fn signup_from(e: &Env, ip: &str, email: &str, customer: &str) -> Resp {
    let mut body = form(email);
    body["kunde"] = json!(customer);
    e.req(
        "POST",
        "/api/subscribe",
        Some("application/json"),
        &body.to_string(),
        Some(ip),
    )
    .await
}

async fn second_customer(e: &Env) {
    newsletter::customer::create(&e.st, "Zweitkunde", None, e.now())
        .await
        .unwrap();
}

#[tokio::test]
async fn one_address_cannot_fill_the_mail_limit_of_other_customers() {
    let e = env_full("192.0.2.1", 1000, Texts::default(), 200).await;
    second_customer(&e).await;
    let mut refused = None;
    for i in 0..200 {
        let r = signup_from(&e, "203.0.113.9", &format!("bot{i}@example.test"), "").await;
        if r.status != 200 {
            refused = Some((i, r));
            break;
        }
    }
    let (accepted, r) = refused.expect("one source is limited");
    assert!(accepted < 200, "one source must not use the whole limit");
    assert_eq!(r.status, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(r.json()["fehler"], "zuviele");

    let r = signup_from(&e, "198.51.100.7", "reader@example.test", "zweitkunde").await;
    assert_eq!(r.json()["ergebnis"], "danke", "{}", r.body);
    let stored: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM contacts WHERE email = ?")
        .bind("reader@example.test")
        .fetch_one(e.st.pool())
        .await
        .unwrap();
    assert_eq!(stored, 1);
}

#[tokio::test]
async fn a_full_customer_limit_is_a_visible_error_and_spares_other_customers() {
    let e = env_full("192.0.2.1", 1000, Texts::default(), 3).await;
    second_customer(&e).await;
    for i in 0..3 {
        let ip = format!("203.0.113.{i}");
        let r = signup_from(&e, &ip, &format!("a{i}@example.test"), "").await;
        assert_eq!(r.status, 200, "{}", r.body);
    }
    let r = signup_from(&e, "198.51.100.7", "late@example.test", "").await;
    assert_eq!(r.status, StatusCode::TOO_MANY_REQUESTS, "{}", r.body);
    assert_eq!(r.json()["fehler"], "zuviele");
    assert_eq!(r.json()["retry"], "hour");
    let r = signup_from(&e, "198.51.100.7", "other@example.test", "zweitkunde").await;
    assert_eq!(r.status, 200, "{}", r.body);
    e.advance(Duration::hours(1));
    let r = signup_from(&e, "198.51.100.7", "late@example.test", "").await;
    assert_eq!(r.status, 200, "{}", r.body);
}

// ---------------------------------------------------------------- former German paths (card E6D09A52)

#[tokio::test]
async fn former_pages_redirect_to_the_english_path_and_keep_the_query() {
    let e = env().await;
    for (old, new) in [
        ("/anmelden", "/subscribe"),
        ("/bestaetigen?token=a%2Bb", "/confirm?token=a%2Bb"),
        ("/abmelden?token=abc", "/unsubscribe?token=abc"),
        (
            "/vormerkung/bestaetigen?token=abc",
            "/preregistration/confirm?token=abc",
        ),
        (
            "/vormerkung/abmelden?token=abc",
            "/preregistration/unsubscribe?token=abc",
        ),
        ("/anmelden/praxis", "/subscribe/praxis"),
        ("/k/verein/anmelden", "/c/verein/subscribe"),
        (
            "/k/verein/abmelden?token=abc",
            "/c/verein/unsubscribe?token=abc",
        ),
        ("/verwaltung", "/admin"),
        ("/verwaltung/einrichten?token=abc", "/admin/setup?token=abc"),
        ("/verwaltung/adresse?token=abc", "/admin/address?token=abc"),
        (
            "/verwaltung/empfaenger?status=angemeldet",
            "/admin/recipients?status=angemeldet",
        ),
        ("/verwaltung/personen/person/7", "/admin/people/person/7"),
        ("/verwaltung/versaende/5", "/admin/campaigns/5"),
    ] {
        let r = e.get(old).await;
        assert_eq!(r.status, StatusCode::TEMPORARY_REDIRECT, "{old}");
        assert_eq!(r.headers["location"], new, "{old}");
    }
}

/// Mail programs, installed libraries, installed apps and open tabs keep calling the former addresses: these are
/// served directly, never redirected.
#[tokio::test]
async fn former_addresses_of_programs_are_served_directly() {
    let e = env().await;
    let c = e.subscribed("alt@example.test").await;
    let token = c.unsubscribe_token.clone().unwrap();
    let r = e
        .req(
            "POST",
            &format!("/abmelden?token={token}"),
            Some("application/x-www-form-urlencoded"),
            "List-Unsubscribe=One-Click",
            None,
        )
        .await;
    assert_eq!(r.status, 200, "{}", r.body);
    assert_eq!(e.contact("alt@example.test").await.status, "unsubscribed");

    let r = e.post_json("/api/anmelden", form("neu@example.test")).await;
    assert_eq!(r.status, 200, "{}", r.body);
    let mail = e.sent().await.last().unwrap().body.clone();
    assert!(mail.contains("/confirm?token="), "{mail}");
    let t = token_from(&mail);
    let r = e.post_json("/api/bestaetigen", json!({"token": t})).await;
    assert_eq!(r.status, 200, "{}", r.body);
    assert_eq!(e.get("/api/einstellungen").await.status, 200);
    assert_eq!(e.get("/thema.css").await.status, 200);
    assert_eq!(e.get("/verwaltung/").await.status, 200);
    assert_eq!(
        e.get("/verwaltung/icon/manifest.webmanifest").await.status,
        200
    );
    assert_eq!(e.get("/verwaltung/api/sitzung").await.status, 401);
}
