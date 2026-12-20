//! Tags und Interessentenliste (Konzept `docs/konzept-interessentenliste.md`) gegen eine echte MariaDB, Mails im
//! Speicher: Migration, Verwaltungs-Schnittstelle, Vormerkung über das SDK, Double-Opt-in, Fälle mit Status `ohne`,
//! Rechte, Kundentrennung, CSV und MCP.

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
    newsletter::mandanten::website_uebernehmen(
        &st,
        Some((KEY, "turnstile-geheim")),
        &newsletter::schluessel::test_schluessel(),
        Utc::now(),
    )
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

    /// Signierte Anfrage wie die PHP-Bibliothek.
    async fn signiert(&self, pfad: &str, v: Value) -> Resp {
        let body = v.to_string();
        let zeit = self.t().timestamp();
        let sig = newsletter::website::signatur(KEY, zeit, body.as_bytes());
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
        let mut n = usize::MAX;
        for _ in 0..100 {
            let m = self.mail.sent.lock().unwrap().len();
            if m == n {
                break;
            }
            n = m;
            tokio::time::sleep(std::time::Duration::from_millis(30)).await;
        }
        self.mail.sent.lock().unwrap().clone()
    }

    async fn mit_rechten(&self, name: &str, rechte: &[&str]) -> Wer {
        benutzer::gruppe_anlegen(&self.st, name, "", rechte, None, self.t())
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

    /// Verwalter mit frisch bestätigtem Passkey (für den Export).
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
        self.post(Some(w), "/verwaltung/api/tags", json!({"name": name}))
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

    /// Vormerken, Mail lesen, bestätigen; liefert das Token.
    async fn eingetragen(&self, email: &str, tag: &str) -> String {
        self.weiter(Duration::minutes(16));
        self.vormerken(email, tag).await.ok();
        let t = token(&self.sent().await.last().unwrap().body, "bestaetigen");
        self.post(None, "/api/interesse/bestaetigen", json!({"token": t}))
            .await
            .ok();
        t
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

/// Token aus dem Link `…/vormerkung/<art>?token=…` der Mail.
fn token(body: &str, art: &str) -> String {
    let marke = format!("/vormerkung/{art}?token=");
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
    let l = e.get(Some(&w), "/verwaltung/api/tags").await.ok();
    assert_eq!(
        l[0],
        json!({"id": id, "kennung": "kartenverkauf-fuer-oeffnung", "name": "Kartenverkauf für Öffnung",
               "mail_betreff": null, "mail_text": null, "anzahl": 0, "bestaetigungsmail": true})
    );
    let r = e
        .post(
            Some(&w),
            "/verwaltung/api/tags",
            json!({"name": "kartenverkauf für öffnung"}),
        )
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{}", r.body);
    assert_eq!(r.json()["fehler"], "Diesen Tag gibt es schon.");
    assert_eq!(r.json()["feld"], "name");
    let r = e
        .post(Some(&w), "/verwaltung/api/tags", json!({"name": "  "}))
        .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.body);
    let r = e
        .post(
            Some(&w),
            "/verwaltung/api/tags",
            json!({"name": "B", "kennung": "Nicht Gut"}),
        )
        .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.body);
    // Gleiche abgeleitete Kennung bekommt eine Nummer.
    e.tag(&w, "Kartenverkauf fuer Oeffnung").await;
    assert_eq!(
        e.zahl("SELECT COUNT(*) FROM tags WHERE kennung = 'kartenverkauf-fuer-oeffnung-2'")
            .await,
        1
    );

    e.post(
        Some(&w),
        &format!("/verwaltung/api/tags/{id}"),
        json!({"name": "Karten", "mail_betreff": "Ihr Eintrag {{tag}}", "mail_text": ""}),
    )
    .await
    .ok();
    let l = e.get(Some(&w), "/verwaltung/api/tags").await.ok();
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
    assert_eq!(t["mail_betreff"], "Ihr Eintrag {{tag}}");
    assert_eq!(t["mail_text"], Value::Null);

    e.eingetragen("leser@example.test", "kartenverkauf-fuer-oeffnung")
        .await;
    assert_eq!(e.sent().await.last().unwrap().subject, "Ihr Eintrag Karten");
    e.post(
        Some(&w),
        &format!("/verwaltung/api/tags/{id}/loeschen"),
        json!({}),
    )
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
    // Die Meldung kann beim Leser landen: kein Entwickler-Satz, und vom Vormerken statt von der Anmeldung.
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
    // Eine signierte Vormerkung wird nie als Newsletter-Anmeldung eingespielt.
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
    assert_eq!(m[0].subject, "Bitte bestätigen: Kartenverkauf");
    assert!(
        m[0].body.starts_with(
            "Bitte bestätigen Sie Ihren Eintrag „Kartenverkauf“. Wenn Sie das nicht waren, müssen Sie nichts tun."
        ),
        "{}",
        m[0].body
    );
    let t = token(&m[0].body, "bestaetigen");
    assert_eq!(token(&m[0].body, "abmelden"), t);
    assert_eq!(
        e.zahl("SELECT COUNT(*) FROM tag_anmeldungen WHERE einwilligung_version = 'v-7' AND einwilligung_text = 'PLATZHALTER_EINWILLIGUNG' AND quelle = 'shop-seite' AND signup_ip = '198.51.100.7' AND confirmed_at IS NULL")
            .await,
        1
    );
    assert_eq!(
        e.zahl("SELECT COUNT(*) FROM contacts").await,
        0,
        "erst beim Bestätigen"
    );

    // Mindestabstand: keine zweite Mail; danach erneuert sich Token und Wortlaut.
    e.vormerken("A@example.test", "kartenverkauf").await.ok();
    assert_eq!(e.sent().await.len(), 1);
    e.weiter(Duration::minutes(16));
    let mut f = form("a@example.test", "kartenverkauf");
    f["einwilligung_version"] = json!("v-8");
    e.signiert("/api/website/interesse", f).await.ok();
    let m = e.sent().await;
    assert_eq!(m.len(), 2);
    let neu = token(&m[1].body, "bestaetigen");
    assert_ne!(neu, t);
    assert_eq!(e.zahl("SELECT COUNT(*) FROM tag_anmeldungen").await, 1);
    let alt = e
        .get(None, &format!("/api/interesse/bestaetigen?token={t}"))
        .await;
    assert_eq!(alt.status, StatusCode::NOT_FOUND);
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
    // subscribed, pending, unsubscribed, cleaned anlegen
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
    e.anmeldung("wartet@example.test").await;

    for x in ["sub", "weg", "kaputt", "wartet", "neu"] {
        let email = format!("{x}@example.test");
        let vorher = e.st.contact_by_email(&email).await.ok();
        e.weiter(Duration::minutes(16));
        e.vormerken(&email, "kartenverkauf").await.ok();
        let t = token(&e.sent().await.last().unwrap().body, "bestaetigen");
        // GET ändert nichts.
        // Die Seite hinter dem Link nennt den Tag.
        assert_eq!(
            e.get(None, &format!("/api/interesse/bestaetigen?token={t}"))
                .await
                .ok()["tag"],
            "Kartenverkauf"
        );
        assert_eq!(
            e.zahl("SELECT COUNT(*) FROM contact_tags WHERE herkunft = 'x'")
                .await,
            0
        );
        for _ in 0..2 {
            assert_eq!(
                e.post(None, "/api/interesse/bestaetigen", json!({"token": t}))
                    .await
                    .ok()["ergebnis"],
                "bestaetigt",
                "{x}"
            );
        }
        let nachher = e.st.contact_by_email(&email).await.unwrap();
        match vorher {
            Some(v) => assert_eq!(v, nachher, "{x}: Kontakt unverändert"),
            None => {
                assert_eq!(nachher.status, "ohne");
                assert_eq!(nachher.source, "shop-seite");
                assert_eq!(nachher.signup_ip.as_deref(), Some("198.51.100.7"));
                assert!(nachher.signup_at.is_some() && nachher.confirmed_at.is_none());
            }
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
        1
    );
    // Wer den Tag schon nachweislich hat, bekommt keine Mail.
    let n = e.sent().await.len();
    e.weiter(Duration::minutes(16));
    e.vormerken("neu@example.test", "kartenverkauf").await.ok();
    assert_eq!(e.sent().await.len(), n);

    // Abgelaufen: 410, und die offene Zeile verschwindet 30 Tage danach.
    e.vormerken("spaet@example.test", "kartenverkauf")
        .await
        .ok();
    let t = token(&e.sent().await.last().unwrap().body, "bestaetigen");
    e.weiter(Duration::days(8));
    let r = e
        .post(None, "/api/interesse/bestaetigen", json!({"token": t}))
        .await;
    assert_eq!(r.status, StatusCode::GONE, "{}", r.body);
    assert!(e.st.contact_by_email("spaet@example.test").await.is_err());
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
    let url = format!("/verwaltung/api/empfaenger/{}/tags", c.id);
    e.post(Some(&w), &url, json!({"tag_id": tag, "aktiv": true}))
        .await
        .ok();
    let d = e
        .get(Some(&w), &format!("/verwaltung/api/empfaenger/{}", c.id))
        .await
        .ok();
    assert_eq!(d["tags"][0]["herkunft"], "verwaltung");
    assert_eq!(d["tags"][0]["name"], "Kartenverkauf");
    assert_eq!(d["vormerkungen"], json!([]));
    // Von Hand gesetzt: kein Nachweis, also kommt die Mail, und das Bestätigen schafft ihn.
    let token = e.eingetragen("sub@example.test", "kartenverkauf").await;
    let d = e
        .get(Some(&w), &format!("/verwaltung/api/empfaenger/{}", c.id))
        .await
        .ok();
    assert_eq!(d["tags"][0]["herkunft"], "formular");
    let v = &d["vormerkungen"][0];
    assert_eq!(v["tag_name"], "Kartenverkauf");
    assert_eq!(v["einwilligung_version"], "v-7");
    assert_eq!(v["einwilligung_text"], "PLATZHALTER_EINWILLIGUNG");
    assert_eq!(v["quelle"], "shop-seite");
    assert!(
        v["signup_at"].is_string() && v["confirmed_at"].is_string() && v["widerrufen_at"].is_null()
    );

    // Newsletter abmelden entfernt keine Tags.
    e.st.unsubscribe(c.unsubscribe_token.as_deref().unwrap(), e.t())
        .await
        .unwrap();
    assert_eq!(e.zahl("SELECT COUNT(*) FROM contact_tags").await, 1);
    // Widerruf ändert den Newsletter-Status nicht.
    let vorher = e.st.contact_by_email("sub@example.test").await.unwrap();
    assert_eq!(
        e.get(None, &format!("/api/interesse/abmelden?token={token}"))
            .await
            .ok()["tag"],
        "Kartenverkauf"
    );
    for _ in 0..2 {
        assert_eq!(
            e.post(None, "/api/interesse/abmelden", json!({"token": token}))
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
    // Der alte Bestätigen-Link setzt den Tag nicht wieder.
    let r = e
        .post(None, "/api/interesse/bestaetigen", json!({"token": token}))
        .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND, "{}", r.body);
    assert_eq!(e.zahl("SELECT COUNT(*) FROM contact_tags").await, 0);
    let r = e
        .post(None, "/api/interesse/abmelden", json!({"token": "falsch"}))
        .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
    // Austragen vor dem Bestätigen nimmt die offene Anfrage zurück.
    e.weiter(Duration::minutes(16));
    e.vormerken("offen@example.test", "kartenverkauf")
        .await
        .ok();
    let t = self::token(&e.sent().await.last().unwrap().body, "abmelden");
    e.post(None, "/api/interesse/abmelden", json!({"token": t}))
        .await
        .ok();
    let r = e
        .post(None, "/api/interesse/bestaetigen", json!({"token": t}))
        .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND, "{}", r.body);
}

#[tokio::test]
async fn status_ohne_im_bestand() {
    let e = env().await;
    let w = e.verwalter().await;
    e.tag(&w, "Kartenverkauf").await;
    e.eingetragen("nur@example.test", "kartenverkauf").await;
    let c = e.st.contact_by_email("nur@example.test").await.unwrap();
    assert_eq!(c.status, "ohne");

    // Versand: nur Angemeldete.
    let v =
        e.st.create_campaign("Betreff", "Text", None, e.t())
            .await
            .unwrap();
    assert_eq!(e.st.count_empfaenger(v).await.unwrap(), 0);
    // Abmeldelink: keine Mail.
    let n = e.sent().await.len();
    e.post(
        None,
        "/api/abmeldelink",
        json!({"email": "nur@example.test"}),
    )
    .await
    .ok();
    assert_eq!(e.sent().await.len(), n);
    // Adresse ändern: abgelehnt mit eigenem Satz.
    let r = e
        .post(
            Some(&w),
            &format!("/verwaltung/api/empfaenger/{}/adresse", c.id),
            json!({"email": "neu@example.test"}),
        )
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{}", r.body);
    assert_eq!(
        r.json()["fehler"],
        "Diese Adresse ist nur vorgemerkt. Die Person kann sich mit der neuen Adresse selbst vormerken."
    );
    // „Abmelden“ durch Mitarbeiter: es gibt kein Abo.
    let r = e
        .post(
            Some(&w),
            &format!("/verwaltung/api/empfaenger/{}/abmelden", c.id),
            json!({}),
        )
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{}", r.body);
    // Empfänger hinzufügen: Bestätigungs-Mail, keine zweite Zeile.
    e.weiter(Duration::minutes(16));
    let r = e
        .post(
            Some(&w),
            "/verwaltung/api/empfaenger",
            json!({"email": "nur@example.test"}),
        )
        .await
        .ok();
    assert_eq!(r["bestaetigung_gesendet"], true);
    assert_eq!(e.zahl("SELECT COUNT(*) FROM contacts").await, 1);
    // Newsletter-Anmeldung: normaler Double-Opt-in, Tags bleiben.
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
    let w = e.sitzung(w.id).await; // der Import verlangt eine frische Bestätigung
    let r = e
        .post(
            Some(&w),
            "/verwaltung/api/import",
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
    e.post(
        Some(&w),
        &format!("/verwaltung/api/empfaenger/{}/tags", sub.id),
        json!({"tag_id": b, "aktiv": true}),
    )
    .await
    .ok();

    let l = e
        .get(
            Some(&w),
            &format!("/verwaltung/api/empfaenger?tag={karten}"),
        )
        .await
        .ok();
    assert_eq!(l["gesamt"], 1);
    assert_eq!(l["empfaenger"][0]["email"], "nur@example.test");
    assert_eq!(l["empfaenger"][0]["status"], "ohne");
    assert_eq!(
        l["empfaenger"][0]["tags"],
        json!([{"id": karten, "name": "Kartenverkauf"}])
    );
    let l = e
        .get(Some(&w), "/verwaltung/api/empfaenger?status=ohne")
        .await
        .ok();
    assert_eq!(l["gesamt"], 1);
    let l = e.get(Some(&w), "/verwaltung/api/tags").await.ok();
    assert!(
        l.as_array().unwrap().iter().all(|t| t["anzahl"] == 1),
        "{l}"
    );

    let w = e.sitzung(w.id).await; // der Export verlangt eine frische Bestätigung
    let csv = e.get(Some(&w), "/verwaltung/api/empfaenger.csv").await;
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
            &format!("/verwaltung/api/empfaenger.csv?tag={karten}&status=ohne"),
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
    let setzen = format!("/verwaltung/api/empfaenger/{}/tags", c.id);
    let an = json!({"tag_id": tag, "aktiv": true});

    let leser = e.mit_rechten("Leser", &["kontakte.lesen"]).await;
    e.get(Some(&leser), "/verwaltung/api/tags").await.ok();
    for (url, v) in [
        ("/verwaltung/api/tags".to_string(), json!({"name": "X"})),
        (format!("/verwaltung/api/tags/{tag}"), json!({"name": "X"})),
        (format!("/verwaltung/api/tags/{tag}/loeschen"), json!({})),
        (setzen.clone(), an.clone()),
    ] {
        let r = e.post(Some(&leser), &url, v).await;
        assert_eq!(r.status, StatusCode::FORBIDDEN, "{url}: {}", r.body);
    }
    let fremd = e.mit_rechten("Ohne", &["versand.lesen"]).await;
    assert_eq!(
        e.get(Some(&fremd), "/verwaltung/api/tags").await.status,
        StatusCode::FORBIDDEN
    );
    let pflege = e
        .mit_rechten("Pflege", &["kontakte.lesen", "kontakte.aendern"])
        .await;
    e.post(Some(&pflege), &setzen, an.clone()).await.ok();

    // Anderer Kunde: sieht den Tag nicht und kann ihn weder ändern noch setzen.
    let zwei = newsletter::mandanten::anlegen(&e.st, "Zweitpraxis", None, e.t())
        .await
        .unwrap();
    let st2 = e.st.fuer(zwei);
    benutzer::gruppe_anlegen(
        &st2,
        "Zwei",
        "",
        &["kontakte.lesen", "kontakte.aendern", "newsletter.verwalten"],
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
    assert_eq!(
        e.get(Some(&w2), "/verwaltung/api/tags").await.ok(),
        json!([])
    );
    for (url, v) in [
        (format!("/verwaltung/api/tags/{tag}"), json!({"name": "X"})),
        (format!("/verwaltung/api/tags/{tag}/loeschen"), json!({})),
        (setzen.clone(), an.clone()),
    ] {
        let r = e.post(Some(&w2), &url, v).await;
        assert_eq!(r.status, StatusCode::NOT_FOUND, "{url}: {}", r.body);
    }
    let l = e
        .get(Some(&w2), &format!("/verwaltung/api/empfaenger?tag={tag}"))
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
    // Ein Ding, ein Wort: die Kennung heißt nie „Name“ (Abnahme f-b4957a03, Befund 1).
    assert_eq!(
        text,
        "Tag „Kartenverkauf“ gespeichert. Kennung: kartenverkauf. Mit ihr trägt die Website Personen ein."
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
            json!({"tag": "kartenverkauf", "name": "Karten", "mail_betreff": "Hallo {{tag}}"}),
        )
        .await;
    assert!(!err, "{text}");
    let (err, _, text) = e
        .mcp(
            None,
            "tag_setzen",
            json!({"email": "sub@example.test", "tag": "Karten", "aktiv": true}),
        )
        .await;
    assert!(!err, "{text}");
    assert_eq!(
        e.zahl("SELECT COUNT(*) FROM contact_tags WHERE herkunft = 'assistent'")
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
        json!({"name": "Karten", "kennung": "kartenverkauf", "anzahl": 1, "bestaetigungsmail": true})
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

    // Rechte: lesen allein reicht weder zum Ändern noch zum Export.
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
    for uri in ["/vormerkung/bestaetigen", "/vormerkung/abmelden"] {
        let r = e.get(None, uri).await;
        assert_eq!(r.status, StatusCode::OK, "{uri}");
    }
    let r = e.get(None, "/k/gibt-es-nicht/vormerkung/abmelden").await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
}

// ---------------------------------------------------------------- Bestätigungs-Mail abschaltbar (Karte 07198739)

async fn mail_aus_newsletter(e: &Env, w: &Wer) {
    e.post(
        Some(w),
        "/verwaltung/api/einstellungen",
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
    let lesen = || async {
        e.get(Some(&w), "/verwaltung/api/einstellungen").await.ok()["bestaetigungsmail"].clone()
    };
    assert_eq!(lesen().await, json!(true));
    mail_aus_newsletter(&e, &w).await;
    assert_eq!(lesen().await, json!(false));
    // Ein Speichern ohne das Feld lässt den Schalter stehen.
    e.post(
        Some(&w),
        "/verwaltung/api/einstellungen",
        json!({"knopf": "Los"}),
    )
    .await
    .ok();
    assert_eq!(lesen().await, json!(false));

    let id = e.tag(&w, "Kurs").await;
    let an = || async {
        e.get(Some(&w), "/verwaltung/api/tags").await.ok()[0]["bestaetigungsmail"].clone()
    };
    assert_eq!(an().await, json!(true));
    e.post(
        Some(&w),
        &format!("/verwaltung/api/tags/{id}"),
        json!({"name": "Kurs", "bestaetigungsmail": false}),
    )
    .await
    .ok();
    assert_eq!(an().await, json!(false));
    e.post(
        Some(&w),
        &format!("/verwaltung/api/tags/{id}"),
        json!({"name": "Kurse"}),
    )
    .await
    .ok();
    assert_eq!(an().await, json!(false));
    assert_eq!(
        e.zahl("SELECT COUNT(*) FROM audit_log WHERE details LIKE '%Bestätigungs-Mail aus%'")
            .await,
        2
    );
}

#[tokio::test]
async fn anmeldung_ohne_bestaetigungsmail_gilt_sofort_mit_nachweis() {
    let e = env().await;
    let w = e.verwalter().await;
    // Vorgabe: Mail geht raus, die Antwort sagt es.
    assert_eq!(
        e.signiert("/api/website/anmelden", anmeldeform("vor@example.test"))
            .await
            .ok(),
        json!({"ergebnis": "danke"})
    );
    assert_eq!(e.sent().await.len(), 1);

    mail_aus_newsletter(&e, &w).await;
    // Neu, noch unbestätigt und nur vorgemerkt: alle sofort angemeldet, keine Mail.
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

    // Die eigene Anmeldeseite ohne Website-Server verhält sich gleich.
    let r = e
        .post(
            None,
            "/api/anmelden",
            json!({"email": "seite@example.test", "einwilligung": true, "website": ""}),
        )
        .await;
    assert_eq!(r.ok(), json!({"ergebnis": "danke", "sofort": true}));
    assert_eq!(
        e.st.contact_by_email("seite@example.test")
            .await
            .unwrap()
            .status,
        "subscribed"
    );
    assert_eq!(e.sent().await.len(), 1);

    // Wer sich abgemeldet hat, kommt nur per Klick zurück: sonst hebt jeder die Abmeldung eines anderen auf.
    let c = e.st.contact_by_email("neu@example.test").await.unwrap();
    e.st.unsubscribe(c.unsubscribe_token.as_deref().unwrap(), e.t())
        .await
        .unwrap();
    e.weiter(Duration::minutes(16));
    // Die Antwort verrät nicht, was bei dieser Adresse gespeichert ist.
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

#[tokio::test]
async fn vormerken_ohne_bestaetigungsmail_setzt_den_tag_mit_nachweis() {
    let e = env().await;
    let w = e.verwalter().await;
    let id = e.tag(&w, "Kurs").await;
    e.tag(&w, "Fest").await;
    e.post(
        Some(&w),
        &format!("/verwaltung/api/tags/{id}"),
        json!({"name": "Kurs", "bestaetigungsmail": false}),
    )
    .await
    .ok();
    for _ in 0..2 {
        assert_eq!(
            e.vormerken("a@example.test", "kurs").await.ok(),
            json!({"ergebnis": "danke", "sofort": true})
        );
        e.weiter(Duration::minutes(16));
    }
    assert_eq!(e.sent().await.len(), 0);
    let c = e.st.contact_by_email("a@example.test").await.unwrap();
    assert_eq!(c.status, "ohne", "kein Newsletter");
    assert_eq!(e.zahl("SELECT COUNT(*) FROM contact_tags").await, 1);
    assert_eq!(
        e.zahl("SELECT COUNT(*) FROM tag_anmeldungen WHERE ohne_bestaetigung = 1 AND confirmed_at IS NULL AND offen IS NULL AND contact_id IS NOT NULL AND tag_name = 'Kurs' AND einwilligung_version = 'v-7' AND einwilligung_text = 'PLATZHALTER_EINWILLIGUNG' AND signup_ip = '198.51.100.7' AND signup_at IS NOT NULL AND quelle = 'shop-seite'")
            .await,
        1
    );
    let v = e.st.vormerkungen(c.id, &c.email).await.unwrap();
    assert_eq!(v[0]["ohne_bestaetigung"], json!(true));

    // Der andere Tag behält die Mail.
    assert_eq!(
        e.vormerken("a@example.test", "fest").await.ok(),
        json!({"ergebnis": "danke"})
    );
    assert_eq!(e.sent().await.len(), 1);

    // Eine offene Anfrage von vorher wird beim Abschalten sofort wirksam; ihr Link bleibt harmlos.
    let t = token(&e.sent().await[0].body, "bestaetigen");
    let fest = e.st.tag_finden("fest").await.unwrap().id;
    e.post(
        Some(&w),
        &format!("/verwaltung/api/tags/{fest}"),
        json!({"name": "Fest", "bestaetigungsmail": false}),
    )
    .await
    .ok();
    e.vormerken("a@example.test", "fest").await.ok();
    assert_eq!(e.zahl("SELECT COUNT(*) FROM contact_tags").await, 2);
    e.post(None, "/api/interesse/bestaetigen", json!({"token": t}))
        .await
        .ok();

    // Ausgetragen: zurück nur per Klick.
    let t = token_aus_austragen(&e, "kurs").await;
    e.st.austragen(&t, e.t()).await.unwrap();
    e.weiter(Duration::minutes(16));
    e.vormerken("a@example.test", "kurs").await.ok();
    assert_eq!(e.zahl("SELECT COUNT(*) FROM contact_tags").await, 1);
    assert_eq!(e.sent().await.len(), 2);
}

/// Ohne Mail gibt es keinen Link; für den Widerruf im Test das gespeicherte Token.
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
            "tag_speichern",
            json!({"name": "Kurs", "bestaetigungsmail": false}),
        )
        .await;
    assert!(!err, "{text}");
    assert_eq!(d["bestaetigungsmail"], json!(false));
    assert!(text.contains("ohne Bestätigungs-Mail"), "{text}");
    let (_, d, _) = e.mcp(None, "tags", json!({})).await;
    assert_eq!(d["tags"][0]["bestaetigungsmail"], json!(false));

    let (err, d, text) = e
        .mcp(
            None,
            "newsletter_aendern",
            json!({"bestaetigungsmail": false}),
        )
        .await;
    assert!(!err, "{text}");
    assert_eq!(d["bestaetigungsmail"], json!(false));
    assert_eq!(
        e.zahl("SELECT CAST(bestaetigungsmail AS SIGNED) FROM newsletters WHERE standard = 1")
            .await,
        0
    );
    let (err, _, text) = e
        .mcp(
            None,
            "newsletter_aendern",
            json!({"bestaetigungsmail": "nein"}),
        )
        .await;
    assert!(err, "{text}");
    // Ohne das Recht, Newsletter zu verwalten, bleibt der Schalter.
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
            "/verwaltung/api/ways",
            json!({"name": "Shop", "tag_id": tag}),
        )
        .await
        .ok();
    let id = r["id"].as_u64().unwrap();
    let l = e.get(Some(&w), "/verwaltung/api/ways").await.ok();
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
            "/verwaltung/api/ways",
            json!({"name": "Shop", "tag_id": tag}),
        )
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{}", r.body);
    assert_eq!(r.json()["feld"], json!("name"));

    assert_eq!(way["status"], "test");
    e.post(
        Some(&w),
        &format!("/verwaltung/api/ways/{id}/test"),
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
    let t = token(&mails[0].body, "bestaetigen");
    e.post(None, "/api/interesse/bestaetigen", json!({"token": t}))
        .await
        .ok();
    assert_eq!(e.zahl("SELECT COUNT(*) FROM contact_tags").await, 1);
    assert_eq!(
        e.zahl("SELECT COUNT(*) FROM tag_anmeldungen WHERE quelle = 'Shop' AND einwilligung_version LIKE 'weg-%' AND einwilligung_text = 'Ja, informiert mich.' AND signup_ip = '198.51.100.8' AND confirmed_at IS NOT NULL")
            .await,
        1
    );

    e.post(
        Some(&w),
        &format!("/verwaltung/api/ways/{id}/publish"),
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
            &format!("/verwaltung/api/ways/{id}"),
            json!({"name": "Shop", "tag_id": tag, "turnstile": true}),
        )
        .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.body);
    assert_eq!(r.json()["feld"], json!("turnstile_site_key"));
    e.post(
        Some(&w),
        &format!("/verwaltung/api/ways/{id}"),
        json!({"name": "Shop", "tag_id": tag, "turnstile": true, "turnstile_site_key": "0x4AAAA-beispiel"}),
    )
    .await
    .ok();
    let l = e.get(Some(&w), "/verwaltung/api/ways").await.ok();
    assert!(
        l[0]["snippet"]
            .as_str()
            .unwrap()
            .contains("0x4AAAA-beispiel")
    );
    // An apostrophe in the only free text of the embed code is escaped.
    e.post(
        Some(&w),
        &format!("/verwaltung/api/ways/{id}"),
        json!({"name": "Shop", "tag_id": tag, "turnstile": true, "turnstile_site_key": "0x4AAAA-o'brien"}),
    )
    .await
    .ok();
    let l = e.get(Some(&w), "/verwaltung/api/ways").await.ok();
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
    let (r, _) = way_post(
        &e,
        &public_id,
        json!({"email": "c@example.test", "consent": true, "turnstile": "gut"}),
    )
    .await;
    r.ok();

    // This form can turn off mail while the tag keeps its own choice.
    e.post(
        Some(&w),
        &format!("/verwaltung/api/ways/{id}"),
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
    let response = r.ok();
    assert_eq!(response["immediate"], true);
    assert_eq!(response["sofort"], true);
    assert!(e.st.tag(tag).await.unwrap().bestaetigungsmail);
    assert_eq!(e.zahl("SELECT COUNT(*) FROM contact_tags").await, 2);

    // Customer separation: another customer's admin does not see or change the way.
    let fremd = e.mit_rechten("Lesen", &["kontakte.lesen"]).await;
    let r = e
        .post(
            Some(&fremd),
            &format!("/verwaltung/api/ways/{id}/delete"),
            json!({}),
        )
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "{}", r.body);

    // Deleting the way stops the form; the tag stays.
    e.post(
        Some(&w),
        &format!("/verwaltung/api/ways/{id}/delete"),
        json!({}),
    )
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
    e.post(
        Some(w),
        &format!("/verwaltung/api/versaende/{id}/test"),
        json!({}),
    )
    .await
    .ok();
    let m = e.sent().await.last().unwrap().clone();
    let code = m.body.split_once("Freigabe-Code: ").unwrap().1[..6].to_string();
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
    let hand = e.st.contact_by_email("hand@example.test").await.unwrap().id;
    e.post(
        Some(w),
        &format!("/verwaltung/api/empfaenger/{hand}/tags"),
        json!({"tag_id": tag, "aktiv": true}),
    )
    .await
    .ok();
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
async fn send_to_a_tag_reaches_only_people_with_their_own_entry() {
    let e = env().await;
    let w = e.verwalter().await;
    let tag = audience(&e, &w).await;

    let choices = e.get(Some(&w), "/verwaltung/api/versaende/tags").await.ok();
    assert_eq!(
        choices["tags"],
        json!([{"id": tag, "name": "Shop", "recipients": 2, "without_proof": 1}])
    );

    let id = e
        .post(
            Some(&w),
            "/verwaltung/api/versaende",
            json!({"betreff": "Shop offen", "text": "Wir sind da.", "html": "<p>Wir sind da.</p>", "tags": [tag]}),
        )
        .await
        .ok()["id"]
        .as_u64()
        .unwrap();
    let d = e
        .get(Some(&w), &format!("/verwaltung/api/versaende/{id}"))
        .await
        .ok();
    assert_eq!(d["versand"]["tags"], json!([{"id": tag, "name": "Shop"}]));
    assert_eq!(d["empfaenger_bei_freigabe"], 2);
    assert_eq!(d["without_proof"], 1);

    // Preview shows the footer the reader gets, also for a not yet saved choice.
    let p = e
        .post(
            Some(&w),
            "/verwaltung/api/versaende/vorschau",
            json!({"id": id, "betreff": "Shop offen", "text": "Wir sind da.", "tags": [tag]}),
        )
        .await
        .ok();
    let text = p["text"].as_str().unwrap();
    assert!(text.contains("für „Shop“ eingetragen"), "{text}");
    assert!(text.contains("/vormerkung/abmelden?token="), "{text}");
    let p = e
        .post(
            Some(&w),
            "/verwaltung/api/versaende/vorschau",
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
            &format!("/verwaltung/api/versaende/{id}/freigeben"),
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

    let m = mails.iter().find(|m| m.to == "both@example.test").unwrap();
    assert!(m.body.contains("Austragen: "), "{}", m.body);
    assert!(!m.body.contains("/abmelden?token=") || m.body.contains("/vormerkung/abmelden?token="));
    let t = token(&m.body, "abmelden");
    let header = &m
        .headers
        .iter()
        .find(|(k, _)| k == "List-Unsubscribe")
        .unwrap()
        .1;
    assert_eq!(header, &format!("<{PUBLIC}/vormerkung/abmelden?token={t}>"));
    let html = m.html.as_deref().unwrap();
    assert!(
        html.contains(&format!("{PUBLIC}/vormerkung/abmelden?token={t}")),
        "{html}"
    );

    // One-click removal of mail programs (RFC 8058): leaves the list, keeps the newsletter.
    let r = e
        .send(
            Request::builder()
                .method("POST")
                .uri(format!("/vormerkung/abmelden?token={t}"))
                .header("content-type", "application/x-www-form-urlencoded")
                .body(Body::from("List-Unsubscribe=One-Click"))
                .unwrap(),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    assert!(r.body.contains("ausgetragen"), "{}", r.body);
    let c = e.st.contact_by_email("both@example.test").await.unwrap();
    assert_eq!(c.status, "subscribed");
    let choices = e.get(Some(&w), "/verwaltung/api/versaende/tags").await.ok();
    assert_eq!(choices["tags"][0]["recipients"], 1);

    // The list shows whom the mail went to.
    let l = e.get(Some(&w), "/verwaltung/api/versaende").await.ok();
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
            "/verwaltung/api/versaende",
            json!({"betreff": "Shop offen", "text": "Wir sind da."}),
        )
        .await
        .ok()["id"]
        .as_u64()
        .unwrap();
    let one = format!("/verwaltung/api/versaende/{id}");
    let approve = format!("{one}/freigeben");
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
    // The test mail ignores a second click within three seconds (real time).
    tokio::time::sleep(std::time::Duration::from_millis(3100)).await;
    let (code, _) = test_and_code(&e, &w, id).await;
    e.post(Some(&w), &approve, json!({"code": code})).await.ok();
    let c =
        e.st.contact_by_email("interested@example.test")
            .await
            .unwrap();
    e.post(
        Some(&w),
        &format!("/verwaltung/api/empfaenger/{}/tags", c.id),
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
            "/verwaltung/api/versaende",
            json!({"betreff": "Noch eins", "text": "x", "tags": [tag]}),
        )
        .await
        .ok()["id"]
        .as_u64()
        .unwrap();
    let (code, _) = test_and_code(&e, &w, id).await;
    e.post(
        Some(&w),
        &format!("/verwaltung/api/tags/{tag}/loeschen"),
        json!({}),
    )
    .await
    .ok();
    let d = e
        .get(Some(&w), &format!("/verwaltung/api/versaende/{id}"))
        .await
        .ok();
    assert_eq!(d["versand"]["tags"], json!([{"id": tag, "name": null}]));
    assert_eq!(d["empfaenger_bei_freigabe"], 0);
    let r = e
        .post(
            Some(&w),
            &format!("/verwaltung/api/versaende/{id}/freigeben"),
            json!({"code": code}),
        )
        .await;
    assert_ne!(r.status, StatusCode::OK, "{}", r.body);
    assert!(r.body.contains("Tag"), "{}", r.body);
}

#[tokio::test]
async fn tag_send_needs_rights_for_all_newsletters_and_a_tag_of_the_same_customer() {
    let e = env().await;
    let w = e.verwalter().await;
    let tag = e.tag(&w, "Shop").await;
    let draft = json!({"betreff": "Shop offen", "text": "x", "tags": [4711]});
    let r = e.post(Some(&w), "/verwaltung/api/versaende", draft).await;
    assert_eq!(r.status, StatusCode::NOT_FOUND, "{}", r.body);

    // Restricted to one newsletter: tags belong to the whole customer, so no tag send.
    let standard: u64 = sqlx::query_scalar("SELECT id FROM newsletters WHERE standard = 1")
        .fetch_one(e.st.pool())
        .await
        .unwrap();
    let narrow = e
        .mit_rechten("Eng", &["versand.lesen", "versand.bearbeiten"])
        .await;
    sqlx::query("UPDATE user_groups SET alle_newsletter = 0 WHERE name = 'Eng'")
        .execute(e.st.pool())
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO gruppe_newsletter (group_id, newsletter_id) SELECT id, ? FROM user_groups WHERE name = 'Eng'",
    )
    .bind(standard)
    .execute(e.st.pool())
    .await
    .unwrap();
    assert_eq!(
        e.get(Some(&narrow), "/verwaltung/api/versaende/tags")
            .await
            .ok()["tags"],
        json!([])
    );
    let r = e
        .post(
            Some(&narrow),
            "/verwaltung/api/versaende",
            json!({"betreff": "Shop offen", "text": "x", "tags": [tag]}),
        )
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "{}", r.body);
    // Also not for testing a tag draft somebody else made.
    let id = e
        .post(
            Some(&w),
            "/verwaltung/api/versaende",
            json!({"betreff": "Shop offen", "text": "x", "tags": [tag]}),
        )
        .await
        .ok()["id"]
        .as_u64()
        .unwrap();
    let r = e
        .post(
            Some(&narrow),
            &format!("/verwaltung/api/versaende/{id}/test"),
            json!({}),
        )
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "{}", r.body);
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
    let (err, _, text) = e.mcp(None, "newsletter_liste", json!({})).await;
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
/// a: entered both; b: entered Shop; c: entered Kurs; d: entered Shop, Kurs set by hand; e: Shop set by hand only.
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
        e.post(
            Some(w),
            &format!("/verwaltung/api/empfaenger/{}/tags", c.id),
            json!({"tag_id": tag, "aktiv": true}),
        )
        .await
        .ok();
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
    for (mode, recipients, without_proof) in [("any", 4, 1), ("all", 1, 1)] {
        let r = e
            .get(
                Some(&w),
                &format!("/verwaltung/api/versaende/tags?ids={shop},{course}&match={mode}"),
            )
            .await
            .ok();
        assert_eq!(
            r["selection"],
            json!({"recipients": recipients, "without_proof": without_proof}),
            "{mode}"
        );
    }
    // Two tags need the word "and" or "or".
    let r = e
        .post(
            Some(&w),
            "/verwaltung/api/versaende",
            json!({"betreff": "Shop offen", "text": "x", "tags": [shop, course]}),
        )
        .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.body);

    let id = e
        .post(
            Some(&w),
            "/verwaltung/api/versaende",
            json!({"betreff": "Shop offen", "text": "Wir sind da.", "tags": [shop, course], "tag_match": "any"}),
        )
        .await
        .ok()["id"]
        .as_u64()
        .unwrap();
    let one = format!("/verwaltung/api/versaende/{id}");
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
            &format!("{one}/freigeben"),
            json!({"code": old_code}),
        )
        .await;
    assert_ne!(r.status, StatusCode::OK, "{}", r.body);
    let d = e.get(Some(&w), &one).await.ok();
    assert_eq!(d["empfaenger_bei_freigabe"], 1);

    tokio::time::sleep(std::time::Duration::from_millis(3100)).await;
    let (code, test_mail) = test_and_code(&e, &w, id).await;
    assert!(
        test_mail
            .body
            .contains("an 1 Person mit den Tags „Kurs“ und „Shop“"),
        "{}",
        test_mail.body
    );
    let n = e
        .post(Some(&w), &format!("{one}/freigeben"), json!({"code": code}))
        .await
        .ok();
    assert_eq!(n["sendungen"], 1);
    let mails = run_delivery(&e).await;
    assert_eq!(recipients_of(&mails), ["a@example.test"]);
    let m = mails.iter().find(|m| m.subject == "Shop offen").unwrap();
    assert!(
        m.body.contains("für „Kurs“ und „Shop“ eingetragen"),
        "{}",
        m.body
    );

    // The link of the mail removes all of its tags, not only one.
    let link = m
        .body
        .split_once("/vormerkung/abmelden?token=")
        .unwrap()
        .1
        .split_whitespace()
        .next()
        .unwrap();
    let page = e
        .get(None, &format!("/api/interesse/abmelden?token={link}"))
        .await
        .ok();
    assert_eq!(page["tag"], "Kurs und Shop");
    e.post(None, "/api/interesse/abmelden", json!({"token": link}))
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
        .post(Some(&w), "/verwaltung/api/versaende", draft("any"))
        .await
        .ok()["id"]
        .as_u64()
        .unwrap();
    let (code, _) = test_and_code(&e, &w, id).await;
    e.post(
        Some(&w),
        &format!("/verwaltung/api/versaende/{id}/freigeben"),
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
        .split_once("/vormerkung/abmelden?token=")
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

    // The page names exactly what the click removes: a tag set by hand is neither named nor taken away.
    let hand = mails
        .iter()
        .find(|m| m.subject == "Shop offen" && m.to.starts_with("d@"))
        .unwrap();
    let link = hand
        .body
        .split_once("/vormerkung/abmelden?token=")
        .unwrap()
        .1
        .split_whitespace()
        .next()
        .unwrap();
    let page = e
        .get(None, &format!("/api/interesse/abmelden?token={link}"))
        .await
        .ok();
    assert_eq!(page["tag"], "Shop");
    e.post(None, "/api/interesse/abmelden", json!({"token": link}))
        .await
        .ok();
    let left: Vec<u64> = sqlx::query_scalar(
        "SELECT ct.tag_id FROM contact_tags ct JOIN contacts c ON c.id = ct.contact_id WHERE c.email = 'd@example.test'",
    )
    .fetch_all(e.st.pool())
    .await
    .unwrap();
    assert_eq!(left, [course]);

    // With "and", a deleted tag leaves nobody.
    let id = e
        .post(Some(&w), "/verwaltung/api/versaende", draft("all"))
        .await
        .ok()["id"]
        .as_u64()
        .unwrap();
    e.post(
        Some(&w),
        &format!("/verwaltung/api/tags/{course}/loeschen"),
        json!({}),
    )
    .await
    .ok();
    let d = e
        .get(Some(&w), &format!("/verwaltung/api/versaende/{id}"))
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
            "/verwaltung/api/versaende/vorschau",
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
        &format!("/verwaltung/api/tags/{shop}/loeschen"),
        json!({}),
    )
    .await
    .ok();
    e.post(None, "/api/interesse/abmelden", json!({"token": token}))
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
        text.contains("1 Person mit den Tags „Kurs“ und „Shop“"),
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
    let (_, d, text) = e.mcp(None, "newsletter_liste", json!({})).await;
    assert!(text.contains("Tag „Kurs“ oder „Shop“"), "{text}");
    assert_eq!(d["newsletter"][0]["tags"], json!(["Kurs", "Shop"]));
}
