//! Multiple newsletters stage C (concept `docs/konzept/mehrfach-newsletter.md`, 2.1, 2.2, 4.3): selection page,
//! `/subscribe/<kennung>`, confirmation and unsubscribe per subscription, website way with `newsletter`, sending per
//! newsletter. HTTP against a real MariaDB (`TEST_DATABASE_URL`), mails in memory.

#[path = "gemeinsam/aufbau.rs"]
mod aufbau;
use aufbau::{MemMailer, datenbank, options, settings};
#[path = "gemeinsam/turnstile.rs"]
mod turnstile;
use turnstile::turnstile_attrappe;

use axum::Router;
use axum::body::Body;
use axum::extract::ConnectInfo;
use axum::http::{Request, StatusCode};
use chrono::{DateTime, Duration, TimeZone, Utc};
use http_body_util::BodyExt;
use newsletter::installation::Installation;
use newsletter::mailer::Mail;
use newsletter::permissions::Scope;
use newsletter::proxy::TrustedProxies;
use newsletter::store::Store;
use newsletter::versand;
use newsletter::web::{Options, router};
use serde_json::{Value, json};
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use tower::ServiceExt;

const PUBLIC: &str = "http://news.example.test";
const WEBSITE_KEY: &str = "beispiel-schluessel-0123456789abcdef";
const PRAXIS: &str = "Praxis-Neuigkeiten";
const REZEPTE: &str = "Rezepte & Tipps";

struct Env {
    app: Router,
    st: Store,
    mail: Arc<MemMailer>,
    now: Arc<Mutex<DateTime<Utc>>>,
}

async fn sql(st: &Store, q: &str) {
    sqlx::raw_sql(sqlx::AssertSqlSafe(q.to_string()))
        .execute(st.pool())
        .await
        .unwrap_or_else(|e| panic!("{e}: {q}"));
}

/// Publishes a signup page with this heading for the newsletter.
async fn publish_signup_page(st: &Store, newsletter_key: &str, title: &str) {
    use newsletter::signup_mails::{Kind, default_template};
    let st = st.fuer(1);
    let id = st
        .newsletter_liste()
        .await
        .unwrap()
        .into_iter()
        .find(|n| n.kennung == newsletter_key)
        .unwrap()
        .id;
    let mut page = default_template(Kind::PageSignup, true, false);
    page.subject = title.into();
    st.signup_mail_save(id, Kind::PageSignup, &page, "test", Utc::now())
        .await
        .unwrap();
    st.signup_mail_tested(id, Kind::PageSignup, Utc::now())
        .await
        .unwrap();
    st.signup_mail_publish(id, Kind::PageSignup, "test", Utc::now())
        .await
        .unwrap();
}

/// Three newsletters of the first customer: „praxis“ (default), „rezepte“ and the non-public „intern“.
/// Created directly in the database; the administration for it comes with stage D.
async fn env() -> Env {
    let st = datenbank("newsletter@example.test").await;
    sql(
        &st,
        "UPDATE newsletters SET kennung = 'praxis', name = 'Praxis-Neuigkeiten', \
           beschreibung = 'Neues aus der Praxis, etwa einmal im Monat' WHERE mandant_id = 1;
         INSERT INTO newsletters (mandant_id, kennung, name, beschreibung, ueberschrift, einleitung, thema) VALUES \
           (1, 'rezepte', 'Rezepte & Tipps', 'Monatliche Ernährungstipps', 'Rezepte aus der Küche', \
            'Jeden Monat ein Rezept.', 'Ernährungstipps');
         INSERT INTO newsletters (mandant_id, kennung, name, oeffentlich) VALUES (1, 'intern', 'Nur Team', 0)",
    )
    .await;
    publish_signup_page(&st, "rezepte", "Rezepte aus der Küche").await;
    let (url, _) = turnstile_attrappe().await;
    newsletter::customer::save_settings(
        &st,
        &newsletter::customer::CustomerSettings {
            website_schluessel: Some(WEBSITE_KEY.into()),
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
    let mail = Arc::new(MemMailer::default());
    let now = Arc::new(Mutex::new(
        Utc.with_ymd_and_hms(2026, 12, 16, 10, 0, 0).unwrap(),
    ));
    let n = now.clone();
    let installation = Installation::neu(false, vec![], TrustedProxies::parse("").unwrap());
    let app = router(Options {
        clock: Arc::new(move || *n.lock().unwrap()),
        turnstile_url: url,
        ..options(&st, mail.clone(), PUBLIC, installation)
    });
    Env { app, st, mail, now }
}

impl Env {
    async fn req(
        &self,
        method: &str,
        uri: &str,
        headers: &[(&str, String)],
        body: String,
    ) -> (StatusCode, String) {
        let mut b = Request::builder().method(method).uri(uri);
        for (k, v) in headers {
            b = b.header(*k, v);
        }
        let mut r = b.body(Body::from(body)).unwrap();
        r.extensions_mut()
            .insert(ConnectInfo(SocketAddr::from(([192, 0, 2, 1], 40000))));
        let res = self.app.clone().oneshot(r).await.unwrap();
        let status = res.status();
        let bytes = res.into_body().collect().await.unwrap().to_bytes();
        (status, String::from_utf8_lossy(&bytes).into_owned())
    }

    async fn get(&self, uri: &str) -> (StatusCode, String) {
        self.req("GET", uri, &[], String::new()).await
    }

    async fn get_json(&self, uri: &str) -> Value {
        let (s, b) = self.get(uri).await;
        assert_eq!(s, 200, "{uri}: {b}");
        serde_json::from_str(&b).unwrap()
    }

    async fn post(&self, uri: &str, v: Value) -> (StatusCode, Value) {
        let (s, b) = self
            .req(
                "POST",
                uri,
                &[("content-type", "application/json".into())],
                v.to_string(),
            )
            .await;
        (s, serde_json::from_str(&b).unwrap_or(Value::String(b)))
    }

    async fn anmelden(&self, email: &str, newsletter: &[&str]) -> (StatusCode, Value) {
        self.post(
            "/api/subscribe",
            json!({"email": email, "einwilligung": true, "newsletters": newsletter}),
        )
        .await
    }

    /// Signup handed on by the customer's website.
    async fn website(&self, answer: &str, mut v: Value) -> (StatusCode, String) {
        v["reader_ip"] = json!("198.51.100.7");
        v["turnstile"] = json!(answer);
        let body = v.to_string();
        let time = self.now().timestamp();
        let signature = newsletter::website::signature(WEBSITE_KEY, time, body.as_bytes());
        self.req(
            "POST",
            "/api/website/subscribe",
            &[
                ("content-type", "application/json".into()),
                ("x-newsletter-time", time.to_string()),
                ("x-newsletter-signature", signature),
            ],
            body,
        )
        .await
    }

    /// Sent mails, once their number no longer changes; afterwards the store is empty.
    async fn mails(&self) -> Vec<Mail> {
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
        std::mem::take(&mut *self.mail.sent.lock().unwrap())
    }

    fn now(&self) -> DateTime<Utc> {
        *self.now.lock().unwrap()
    }

    fn vor(&self, d: Duration) {
        *self.now.lock().unwrap() += d;
    }

    /// State of the subscription (or `None` if there is none).
    async fn abo(&self, email: &str, kennung: &str) -> Option<String> {
        sqlx::query_scalar(
            "SELECT a.status FROM abos a JOIN contacts c ON c.id = a.contact_id \
             JOIN newsletters n ON n.id = a.newsletter_id WHERE c.email = ? AND n.kennung = ?",
        )
        .bind(email)
        .bind(kennung)
        .fetch_optional(self.st.pool())
        .await
        .unwrap()
    }

    /// Signs up, confirms every mail and returns per newsletter name the unsubscribe token from the welcome mail.
    async fn angemeldet(&self, email: &str, newsletter: &[&str]) -> Vec<(String, String)> {
        let (s, b) = self.anmelden(email, newsletter).await;
        assert_eq!(s, 200, "{b}");
        let mut tokens = vec![];
        for m in self.mails().await {
            let (s, b) = self
                .post("/api/confirm", json!({"token": token(&m.body, "confirm")}))
                .await;
            assert_eq!(s, 200, "{b}");
            let w = self.mails().await.pop().expect("Willkommens-Mail");
            tokens.push((
                b["newsletter"].as_str().unwrap_or_default().to_string(),
                token(&w.body, "unsubscribe"),
            ));
        }
        assert_eq!(tokens.len(), newsletter.len(), "eine Mail je Newsletter");
        tokens
    }
}

/// Token from the first link `…/<page>?token=…` of a mail.
fn token(body: &str, seite: &str) -> String {
    let marke = format!("/{seite}?token=");
    let i = body
        .find(&marke)
        .unwrap_or_else(|| panic!("kein Link {marke} in:\n{body}"))
        + marke.len();
    body[i..]
        .split(|c: char| c.is_whitespace() || c == '"')
        .next()
        .unwrap()
        .to_string()
}

fn von<'a>(tokens: &'a [(String, String)], name: &str) -> &'a str {
    &tokens.iter().find(|t| t.0 == name).expect(name).1
}

#[tokio::test]
async fn auswahlseite_und_einzelseite_zeigen_nur_oeffentliche_newsletter() {
    let e = env().await;
    let v = e.get_json("/api/settings").await;
    let liste: Vec<(&str, &str)> = v["liste"]
        .as_array()
        .expect("liste")
        .iter()
        .map(|n| (n["kennung"].as_str().unwrap(), n["name"].as_str().unwrap()))
        .collect();
    assert_eq!(liste, [("praxis", PRAXIS), ("rezepte", REZEPTE)]);
    assert_eq!(v["liste"][1]["beschreibung"], "Monatliche Ernährungstipps");
    assert_eq!(v["newsletter"], Value::Null);

    // Each newsletter has its own signup page.
    let v = e.get_json("/api/settings?newsletter=rezepte").await;
    assert_eq!(v["newsletter"], "rezepte");
    assert_eq!(v["signup"]["title"], "Rezepte aus der Küche");
    assert_eq!(v["signup"]["button"], "Anmelden");

    for unbekannt in ["intern", "gibtsnicht"] {
        let (s, _) = e
            .get(&format!("/api/settings?newsletter={unbekannt}"))
            .await;
        assert_eq!(s, 404, "{unbekannt}");
        let (s, _) = e.get(&format!("/subscribe/{unbekannt}")).await;
        assert_eq!(s, 404, "{unbekannt}");
    }
    let (s, b) = e.get("/subscribe/rezepte").await;
    assert_eq!(s, 200, "{b}");
    assert!(b.contains("<div id=\"app\">"), "{b}");

    // Further customers under /c/<kennung>/.
    let k = newsletter::customer::create(&e.st, "Zweiter Kunde", None, e.now())
        .await
        .unwrap();
    let kennung: String = sqlx::query_scalar("SELECT kennung FROM mandanten WHERE id = ?")
        .bind(k)
        .fetch_one(e.st.pool())
        .await
        .unwrap();
    assert_eq!(
        e.get(&format!("/c/{kennung}/subscribe/newsletter-1"))
            .await
            .0,
        200
    );
    assert_eq!(
        e.get(&format!("/c/{kennung}/subscribe/rezepte")).await.0,
        404
    );
}

#[tokio::test]
async fn jeder_gewaehlte_newsletter_hat_eine_eigene_bestaetigung() {
    let e = env().await;
    sql(
        &e.st,
        "UPDATE newsletters SET absender_name = 'Küchenteam' WHERE kennung = 'rezepte'",
    )
    .await;
    let (s, antwort) = e
        .anmelden("anna@example.test", &["praxis", "rezepte"])
        .await;
    assert_eq!(s, 200, "{antwort}");
    let mails = e.mails().await;
    assert_eq!(mails.len(), 2, "{mails:?}");
    let praxis = mails
        .iter()
        .find(|m| m.subject.contains(PRAXIS))
        .expect("Praxis");
    let rezepte = mails
        .iter()
        .find(|m| m.subject.contains(REZEPTE))
        .expect("Rezepte");
    assert!(
        rezepte.body.contains(REZEPTE) && rezepte.body.contains("Küchenteam"),
        "{}",
        rezepte.body
    );
    assert_ne!(
        token(&praxis.body, "confirm"),
        token(&rezepte.body, "confirm")
    );

    // One click confirms only this newsletter.
    let t = token(&rezepte.body, "confirm");
    let v = e.get_json(&format!("/api/confirm?token={t}")).await;
    assert_eq!(v["newsletter"], REZEPTE);
    let (s, v) = e.post("/api/confirm", json!({"token": t})).await;
    assert_eq!(s, 200, "{v}");
    assert_eq!(v["newsletter"], REZEPTE);
    assert_eq!(v["thema"], "Ernährungstipps");
    assert_eq!(
        e.abo("anna@example.test", "rezepte").await.as_deref(),
        Some("subscribed")
    );
    assert_eq!(
        e.abo("anna@example.test", "praxis").await.as_deref(),
        Some("pending")
    );
    let w = e.mails().await;
    assert_eq!(w.len(), 1);
    assert!(w[0].subject.contains(REZEPTE), "{}", w[0].subject);

    // Choose both again: a mail goes out only for the open one, the answer stays the same.
    e.vor(Duration::minutes(16));
    let (s, zweite) = e
        .anmelden("anna@example.test", &["praxis", "rezepte"])
        .await;
    assert_eq!((s, &zweite), (StatusCode::OK, &antwort));
    let mails = e.mails().await;
    assert_eq!(mails.len(), 1, "{mails:?}");
    assert!(mails[0].subject.contains(PRAXIS));
}

#[tokio::test]
async fn bekannte_adresse_bekommt_je_newsletter_sofort_eine_mail() {
    let e = env().await;
    e.angemeldet("bert@example.test", &["praxis"]).await;
    // Without waiting: the lock against mail floods applies per newsletter.
    let (s, b) = e.anmelden("bert@example.test", &["rezepte"]).await;
    assert_eq!(s, 200, "{b}");
    let mails = e.mails().await;
    assert_eq!(mails.len(), 1, "{mails:?}");
    assert!(mails[0].subject.contains(REZEPTE));
    assert_eq!(
        e.abo("bert@example.test", "praxis").await.as_deref(),
        Some("subscribed")
    );
    assert_eq!(
        e.abo("bert@example.test", "rezepte").await.as_deref(),
        Some("pending")
    );
}

#[tokio::test]
async fn ohne_oeffentliche_auswahl_keine_anmeldung() {
    let e = env().await;
    for (wahl, was) in [
        (vec![], "mindestens"),
        (vec!["intern"], "nicht zur Auswahl"),
        (vec!["praxis", "gibtsnicht"], "nicht zur Auswahl"),
    ] {
        let (s, v) = e.anmelden("carla@example.test", &wahl).await;
        assert_eq!(s, 422, "{wahl:?}: {v}");
        assert_eq!(v["feld"], "newsletter");
        assert!(v["fehler"].as_str().unwrap().contains(was), "{v}");
    }
    assert!(e.mails().await.is_empty());
    assert!(e.st.contact_by_email("carla@example.test").await.is_err());
    // Without the field (older callers): the default newsletter.
    let (s, v) = e
        .post(
            "/api/subscribe",
            json!({"email": "carla@example.test", "einwilligung": true}),
        )
        .await;
    assert_eq!(s, 200, "{v}");
    assert_eq!(
        e.abo("carla@example.test", "praxis").await.as_deref(),
        Some("pending")
    );
    assert_eq!(e.abo("carla@example.test", "rezepte").await, None);
}

#[tokio::test]
async fn abmelden_je_abo_dann_auf_wunsch_von_allen() {
    let e = env().await;
    let t = e
        .angemeldet("dora@example.test", &["praxis", "rezepte"])
        .await;
    let rezepte = von(&t, REZEPTE).to_string();
    assert_ne!(rezepte, von(&t, PRAXIS));

    let v = e
        .get_json(&format!("/api/unsubscribe?token={rezepte}"))
        .await;
    assert_eq!(v["newsletter"], REZEPTE);
    let (s, v) = e.post("/api/unsubscribe", json!({"token": rezepte})).await;
    assert_eq!(s, 200, "{v}");
    assert_eq!(v["newsletter"], REZEPTE);
    assert_eq!(v["weitere"], json!([PRAXIS]));
    assert_eq!(
        e.abo("dora@example.test", "rezepte").await.as_deref(),
        Some("unsubscribed")
    );
    assert_eq!(
        e.abo("dora@example.test", "praxis").await.as_deref(),
        Some("subscribed")
    );
    assert_eq!(
        e.st.contact_by_email("dora@example.test")
            .await
            .unwrap()
            .status,
        "subscribed"
    );

    // Unsubscribed stays unsubscribed, also through `newsletter migrate` (card 339BEF4F).
    e.st.migrate().await.expect("Migration");
    assert_eq!(
        e.abo("dora@example.test", "rezepte").await.as_deref(),
        Some("unsubscribed")
    );
    assert_eq!(
        e.abo("dora@example.test", "praxis").await.as_deref(),
        Some("subscribed")
    );

    let (s, v) = e
        .post("/api/unsubscribe", json!({"token": rezepte, "alle": true}))
        .await;
    assert_eq!(s, 200, "{v}");
    assert_eq!(v["weitere"], json!([]));
    assert_eq!(
        e.abo("dora@example.test", "praxis").await.as_deref(),
        Some("unsubscribed")
    );
    assert_eq!(
        e.st.contact_by_email("dora@example.test")
            .await
            .unwrap()
            .status,
        "unsubscribed"
    );
}

#[tokio::test]
async fn ein_klick_abmeldung_gilt_je_abo() {
    let e = env().await;
    let t = e
        .angemeldet("emil@example.test", &["praxis", "rezepte"])
        .await;
    let (s, b) = e
        .req(
            "POST",
            &format!("/unsubscribe?token={}", von(&t, REZEPTE)),
            &[("content-type", "application/x-www-form-urlencoded".into())],
            "List-Unsubscribe=One-Click".into(),
        )
        .await;
    assert_eq!(s, 200, "{b}");
    assert!(b.contains("Rezepte &amp; Tipps"), "{b}");
    assert_eq!(
        e.abo("emil@example.test", "rezepte").await.as_deref(),
        Some("unsubscribed")
    );
    assert_eq!(
        e.abo("emil@example.test", "praxis").await.as_deref(),
        Some("subscribed")
    );
}

#[tokio::test]
async fn versand_geht_an_die_abos_seines_newsletters_mit_deren_abmeldelink() {
    let e = env().await;
    let beide = e
        .angemeldet("fritz@example.test", &["praxis", "rezepte"])
        .await;
    e.angemeldet("gina@example.test", &["praxis"]).await;
    let spaeter = e.angemeldet("hans@example.test", &["rezepte"]).await;
    let rezepte: u64 = sqlx::query_scalar("SELECT id FROM newsletters WHERE kennung = 'rezepte'")
        .fetch_one(e.st.pool())
        .await
        .unwrap();
    let id =
        e.st.create_campaign_fuer("Kürbissuppe", "Heute Suppe.", None, rezepte, e.now())
            .await
            .unwrap();
    assert_eq!(e.st.approve_campaign(id, e.now()).await.unwrap(), 2);
    // Unsubscribed after the release: no more mail.
    e.post("/api/unsubscribe", json!({"token": von(&spaeter, REZEPTE)}))
        .await;
    versand::run_once(&e.st, e.mail.as_ref(), &settings(PUBLIC), e.now())
        .await
        .unwrap();
    let mails = e.mails().await;
    assert_eq!(mails.len(), 1, "{mails:?}");
    assert_eq!(mails[0].to, "fritz@example.test");
    assert_eq!(token(&mails[0].body, "unsubscribe"), von(&beide, REZEPTE));
    assert!(
        mails[0].body.contains("Von „Rezepte & Tipps“ abmelden"),
        "{}",
        mails[0].body
    );
    let kopf = mails[0]
        .headers
        .iter()
        .find(|h| h.0 == "List-Unsubscribe")
        .expect("List-Unsubscribe");
    assert!(kopf.1.contains(von(&beide, REZEPTE)), "{kopf:?}");
}

#[tokio::test]
async fn abmeldelink_nennt_jeden_angemeldeten_newsletter() {
    let e = env().await;
    let t = e
        .angemeldet("ida@example.test", &["praxis", "rezepte"])
        .await;
    let (s, v) = e
        .post(
            "/api/unsubscribe-link",
            json!({"email": "ida@example.test"}),
        )
        .await;
    assert_eq!(s, 200, "{v}");
    let mails = e.mails().await;
    assert_eq!(mails.len(), 1);
    for (name, tok) in &t {
        assert!(
            mails[0].body.contains(name.as_str()) && mails[0].body.contains(tok.as_str()),
            "{name} fehlt in:\n{}",
            mails[0].body
        );
    }
}

#[tokio::test]
async fn website_weg_mit_und_ohne_newsletter() {
    let e = env().await;
    let website = async |email: &str, newsletter: Option<&str>| {
        let mut v = json!({"email": email, "einwilligung": true, "leser_ip": "198.51.100.7", "turnstile": "gut"});
        if let Some(n) = newsletter {
            v["newsletter"] = json!(n);
        }
        let body = v.to_string();
        let zeit = e.now().timestamp();
        let sig = newsletter::website::signature(WEBSITE_KEY, zeit, body.as_bytes());
        e.req(
            "POST",
            "/api/website/anmelden",
            &[
                ("content-type", "application/json".into()),
                ("x-newsletter-zeit", zeit.to_string()),
                ("x-newsletter-signatur", sig),
            ],
            body,
        )
        .await
    };
    let (s, b) = website("jana@example.test", Some("rezepte")).await;
    assert_eq!(s, 200, "{b}");
    assert_eq!(
        e.abo("jana@example.test", "rezepte").await.as_deref(),
        Some("pending")
    );
    assert_eq!(e.abo("jana@example.test", "praxis").await, None);
    let mails = e.mails().await;
    assert_eq!(mails.len(), 1);
    assert!(mails[0].subject.contains(REZEPTE));

    // Without the field: the default newsletter (existing callers stay unchanged).
    let (s, b) = website("kurt@example.test", None).await;
    assert_eq!(s, 200, "{b}");
    assert_eq!(
        e.abo("kurt@example.test", "praxis").await.as_deref(),
        Some("pending")
    );
    assert_eq!(e.abo("kurt@example.test", "rezepte").await, None);

    for falsch in ["intern", "gibtsnicht"] {
        let (s, b) = website("lea@example.test", Some(falsch)).await;
        assert_eq!(s, 404, "{falsch}: {b}");
    }
    assert!(e.st.contact_by_email("lea@example.test").await.is_err());
}

#[tokio::test]
async fn ein_newsletter_bleibt_wie_bisher_auch_nach_geaenderten_kundentexten() {
    let e = env().await;
    sql(&e.st, "DELETE FROM newsletters WHERE kennung <> 'praxis'").await;
    sql(
        &e.st,
        "UPDATE newsletters SET thema = 'Alte Kopie' WHERE kennung = 'praxis';
         UPDATE mandanten SET thema = 'Neues aus der Beispielpraxis' WHERE id = 1",
    )
    .await;
    for uri in ["/api/settings", "/api/settings?newsletter=praxis"] {
        let v = e.get_json(uri).await;
        assert_eq!(v["thema"], "Neues aus der Beispielpraxis", "{uri}");
    }
    let (s, b) = e
        .post(
            "/api/subscribe",
            json!({"email": "mara@example.test", "einwilligung": true}),
        )
        .await;
    assert_eq!(s, 200, "{b}");
    let mails = e.mails().await;
    assert_eq!(
        mails[0].subject,
        "Bitte bestätigen Sie Ihre Newsletter-Anmeldung"
    );
    assert!(!mails[0].body.contains(PRAXIS), "{}", mails[0].body);
}

/// Pre-registered (state `ohne`, card 1214D1B3) with the subscription the mirror creates with only one newsletter:
/// without an unsubscribe link.
async fn vorgemerkt(e: &Env, email: &str) {
    sql(
        &e.st,
        &format!(
            "INSERT INTO contacts (mandant_id, email, status, source) VALUES (1, '{email}', 'ohne', 'website');
             INSERT INTO abos (contact_id, newsletter_id, status, source) SELECT c.id, n.id, 'ohne', 'website' \
               FROM contacts c JOIN newsletters n ON n.kennung = 'praxis' WHERE c.email = '{email}'"
        ),
    )
    .await;
}

#[tokio::test]
async fn vorgemerkte_person_bekommt_mit_der_anmeldung_einen_abmelde_link() {
    let e = env().await;
    vorgemerkt(&e, "vorgemerkt@example.test").await;
    let tokens = e.angemeldet("vorgemerkt@example.test", &["praxis"]).await;
    let (s, b) = e
        .post("/api/unsubscribe", json!({"token": von(&tokens, PRAXIS)}))
        .await;
    assert_eq!(s, 200, "{b}");
    assert_eq!(
        e.abo("vorgemerkt@example.test", "praxis").await.as_deref(),
        Some("unsubscribed")
    );
}

#[tokio::test]
async fn ein_abo_ohne_zaehlt_weder_beim_spiegeln_noch_beim_abmelden() {
    let e = env().await;
    vorgemerkt(&e, "nur-rezepte@example.test").await;
    let tokens = e.angemeldet("nur-rezepte@example.test", &["rezepte"]).await;
    let person =
        e.st.contact_by_email("nur-rezepte@example.test")
            .await
            .unwrap();
    assert_eq!(person.status, "subscribed");
    let (s, b) = e
        .post(
            "/api/unsubscribe",
            json!({"token": von(&tokens, REZEPTE), "alle": true}),
        )
        .await;
    assert_eq!(s, 200, "{b}");
    assert_eq!(
        e.abo("nur-rezepte@example.test", "praxis").await.as_deref(),
        Some("ohne")
    );
    assert_eq!(
        e.abo("nur-rezepte@example.test", "rezepte")
            .await
            .as_deref(),
        Some("unsubscribed")
    );
}

/// Immediate signup still creates separate subscriptions after the signup protection passes.
#[tokio::test]
async fn without_confirmation_mail_each_chosen_newsletter_counts_at_once() {
    let e = env().await;
    sql(
        &e.st,
        "UPDATE newsletters SET bestaetigungsmail = 0 WHERE mandant_id = 1 AND standard = 1",
    )
    .await;
    let module = newsletter::signup_guard::Module::of(&e.st, PUBLIC)
        .await
        .unwrap();
    module
        .save(
            1,
            newsletter::signup_guard::Switches {
                enabled: true,
                system: true,
                domain: false,
                forms: false,
                form_hosts: vec![],
                ..Default::default()
            },
            (None, "web"),
            e.now(),
        )
        .await
        .unwrap();

    let email = "sofort@example.test";
    let signup = async |newsletters: &[&str]| {
        let headers = [
            ("content-type", "application/json".to_string()),
            ("origin", PUBLIC.to_string()),
        ];
        let (status, challenge) = e
            .req(
                "POST",
                "/protection/v1/challenge",
                &headers,
                json!({"sitekey": "c1-system", "action": "signup"}).to_string(),
            )
            .await;
        assert_eq!(status, StatusCode::OK, "{challenge}");
        let challenge: Value = serde_json::from_str(&challenge).unwrap();
        let task = challenge["challenge"].as_str().unwrap();
        let bits = challenge["bits"].as_u64().unwrap() as u32;
        let nonce = (0..)
            .find(|&n| verification::leading_zero_bits(task, n) >= bits)
            .unwrap();
        e.vor(Duration::seconds(2));
        let (status, solved) = e
            .req(
                "POST",
                "/protection/v1/solve",
                &headers,
                json!({"challenge": task, "nonce": nonce}).to_string(),
            )
            .await;
        assert_eq!(status, StatusCode::OK, "{solved}");
        let solved: Value = serde_json::from_str(&solved).unwrap();
        e.post(
            "/api/subscribe",
            json!({"email": email, "einwilligung": true, "newsletters": newsletters, "protection": solved["token"]}),
        )
        .await
    };
    let (s, b) = signup(&["praxis", "rezepte"]).await;
    assert_eq!(s, 200, "{b}");
    assert_eq!(b["sofort"], true, "{b}");
    assert!(e.mails().await.is_empty());
    for n in ["praxis", "rezepte"] {
        assert_eq!(e.abo(email, n).await.as_deref(), Some("subscribed"), "{n}");
    }
    let proof: (bool, Option<chrono::NaiveDateTime>) =
        sqlx::query_as("SELECT ohne_bestaetigung, confirmed_at FROM contacts WHERE email = ?")
            .bind(email)
            .fetch_one(e.st.pool())
            .await
            .unwrap();
    assert_eq!(proof, (true, None));

    // Unsubscribed from one: nobody who only knows the address brings it back.
    sql(
        &e.st,
        "UPDATE abos a JOIN newsletters n ON n.id = a.newsletter_id SET a.status = 'unsubscribed' \
         WHERE n.kennung = 'rezepte'",
    )
    .await;
    e.vor(Duration::minutes(16));
    let (s, b) = signup(&["rezepte"]).await;
    assert_eq!(s, 200, "{b}");
    assert_eq!(
        e.abo(email, "rezepte").await.as_deref(),
        Some("unsubscribed")
    );
    assert_eq!(e.mails().await.len(), 1, "only the click brings it back");
}

/// Way A and customer addresses decide by token whose link it is; the token of a second newsletter counts too.
#[tokio::test]
async fn link_tokens_of_every_newsletter_belong_to_their_customer() {
    let e = env().await;
    let tokens = e
        .angemeldet("zwei@example.test", &["praxis", "rezepte"])
        .await;
    for name in [PRAXIS, REZEPTE] {
        assert_eq!(
            newsletter::link_address::token_customer(&e.st, von(&tokens, name))
                .await
                .unwrap(),
            Some(1),
            "{name}"
        );
    }
}

/// On a customer's own address (`main`) the page of one newsletter (stage C) exists too, and so does the
/// confirmation link of a second newsletter.
#[tokio::test]
async fn customer_address_serves_the_page_of_one_newsletter() {
    let e = env().await;
    sql(
        &e.st,
        "INSERT INTO customer_hosts (host, mandant_id, created_at) VALUES ('mail.example.test', 1, NOW())",
    )
    .await;
    let host = [("host", "mail.example.test".to_string())];
    for (path, expected) in [
        ("/subscribe/rezepte", 200),
        ("/subscribe/intern", 404),
        ("/subscribe/gibtsnicht", 404),
    ] {
        let (s, _) = e.req("GET", path, &host, String::new()).await;
        assert_eq!(s, expected, "{path}");
    }
}

/// Unsubscribing drops an open request the same way through the link and through the admin UI (card 344A1204).
#[tokio::test]
async fn unsubscribing_without_subscription_clears_every_request_field() {
    let e = env().await;
    for name in ["link", "admin"] {
        sql(
            &e.st,
            &format!(
                "INSERT INTO contacts (mandant_id, email, status, source, unsubscribe_token, confirm_token, \
                   confirm_expires_at, request_at, request_ip, request_source, request_consent_version, request_email) \
                 VALUES (1, '{name}@example.test', 'pending', 'website', 'unsubscribe-{name}', 'confirm-{name}', \
                   NOW(3), NOW(3), '192.0.2.1', 'website', 'v1', 'new-{name}@example.test')"
            ),
        )
        .await;
    }
    let (s, b) = e
        .post("/api/unsubscribe", json!({"token": "unsubscribe-link"}))
        .await;
    assert_eq!(s, 200, "{b}");
    let admin =
        e.st.contact_by_email("admin@example.test")
            .await
            .unwrap()
            .id;
    e.st.abmelden_im_umfang(admin, &Scope::All, e.now())
        .await
        .unwrap();

    for name in ["link", "admin"] {
        let (status, left): (String, i64) = sqlx::query_as(
            "SELECT status, CAST((confirm_token IS NOT NULL) + (confirm_expires_at IS NOT NULL) \
               + (request_at IS NOT NULL) + (request_ip IS NOT NULL) + (request_source IS NOT NULL) \
               + (request_consent_version IS NOT NULL) + (request_email IS NOT NULL) AS SIGNED) \
             FROM contacts WHERE email = ?",
        )
        .bind(format!("{name}@example.test"))
        .fetch_one(e.st.pool())
        .await
        .unwrap();
        assert_eq!((status.as_str(), left), ("unsubscribed", 0), "{name}");
    }
}

/// Card C613767C: signups the customer's website hands on with the PHP library (SDK) belong to "Formulare auf Ihrer
/// Website". Switched on, the task of the signup protection replaces the Turnstile answer; switched off, nothing changes.
#[tokio::test]
async fn website_signups_follow_the_forms_protection() {
    let e = env().await;
    let website = async |email: &str, answer: &str| {
        let body = json!({"email": email, "einwilligung": true, "leser_ip": "198.51.100.7", "turnstile": answer})
            .to_string();
        let zeit = e.now().timestamp();
        let sig = newsletter::website::signature(WEBSITE_KEY, zeit, body.as_bytes());
        e.req(
            "POST",
            "/api/website/anmelden",
            &[
                ("content-type", "application/json".into()),
                ("x-newsletter-zeit", zeit.to_string()),
                ("x-newsletter-signatur", sig),
            ],
            body,
        )
        .await
    };
    let module = newsletter::signup_guard::Module::of(&e.st, PUBLIC)
        .await
        .unwrap();
    let switches = |forms: bool| newsletter::signup_guard::Switches {
        enabled: true,
        system: false,
        domain: false,
        forms,
        form_hosts: vec!["www.example.test".into()],
        ..Default::default()
    };
    module
        .save(1, switches(true), (None, "web"), e.now())
        .await
        .unwrap();

    // The Turnstile answer no longer counts: the website has to hand on the answer of the own widget.
    let (s, b) = website("ohne@example.test", "gut").await;
    assert_eq!(s, StatusCode::UNPROCESSABLE_ENTITY, "{b}");
    assert!(b.contains("\"feld\":\"turnstile\""), "{b}");

    // The widget on the website solves the task; its origin is the entered website.
    let origin = [
        ("content-type", "application/json".to_string()),
        ("origin", "https://www.example.test".to_string()),
    ];
    let (s, task) = e
        .req(
            "POST",
            "/protection/v1/challenge",
            &origin,
            json!({"sitekey": "c1-forms", "action": "signup"}).to_string(),
        )
        .await;
    assert_eq!(s, StatusCode::OK, "{task}");
    let task: Value = serde_json::from_str(&task).unwrap();
    let challenge = task["challenge"].as_str().unwrap();
    let bits = task["bits"].as_u64().unwrap() as u32;
    let nonce = (0..)
        .find(|&n| verification::leading_zero_bits(challenge, n) >= bits)
        .unwrap();
    *e.now.lock().unwrap() += Duration::seconds(2);
    let (s, solved) = e
        .req(
            "POST",
            "/protection/v1/solve",
            &origin,
            json!({"challenge": challenge, "nonce": nonce}).to_string(),
        )
        .await;
    assert_eq!(s, StatusCode::OK, "{solved}");
    let token = serde_json::from_str::<Value>(&solved).unwrap()["token"]
        .as_str()
        .unwrap()
        .to_string();

    let (s, b) = website("mit@example.test", &token).await;
    assert_eq!(s, StatusCode::OK, "{b}");
    let (s, b) = website("nochmal@example.test", &token).await;
    assert_eq!(
        s,
        StatusCode::UNPROCESSABLE_ENTITY,
        "the same answer twice: {b}"
    );

    // Off for forms: the website's Turnstile answer is checked as before.
    module
        .save(1, switches(false), (None, "web"), e.now())
        .await
        .unwrap();
    let (s, b) = website("wieder@example.test", "gut").await;
    assert_eq!(s, StatusCode::OK, "{b}");
}

/// What the contact page and the assistant show for this address.
async fn consent(e: &Env, email: &str) -> Vec<(String, Option<String>, Option<&'static str>)> {
    let st = e.st.fuer(1);
    let id = st.contact_by_email(email).await.unwrap().id;
    st.subscription_records(id, &Scope::All)
        .await
        .unwrap()
        .into_iter()
        .map(|r| {
            let note = r.consent_note();
            (r.newsletter, r.consent_wording, note)
        })
        .collect()
}

/// Card 934BA115: with several newsletters the proof holds what the page said, too: the question, every chosen
/// newsletter with its description and how to leave.
#[tokio::test]
async fn several_newsletters_keep_what_the_person_agreed_to() {
    let e = env().await;
    let v = e.get_json("/api/settings").await;
    let (legend, note) = (
        v["several"]["legend"].as_str().expect("legend"),
        v["several"]["note"].as_str().expect("note"),
    );
    assert!(legend.contains("per E-Mail erhalten"), "{legend}");
    assert!(note.contains("jederzeit"), "{note}");
    let both = format!(
        "{legend}\n{PRAXIS}: Neues aus der Praxis, etwa einmal im Monat\n{REZEPTE}: Monatliche Ernährungstipps\n{note}"
    );
    let one = format!("{legend}\n{REZEPTE}: Monatliche Ernährungstipps\n{note}");
    let body = |email: &str, chosen: &[&str], seen: Option<&str>| json!({"email": email, "einwilligung": true, "newsletters": chosen, "consent_wording": seen});
    let (s, v) = e
        .post(
            "/api/subscribe",
            body("anna@example.test", &["rezepte", "praxis"], Some(&both)),
        )
        .await;
    assert_eq!(s, 200, "{v}");
    for (_, wording, note) in consent(&e, "anna@example.test").await {
        assert_eq!((wording.as_deref(), note), (Some(both.as_str()), None));
    }
    // A page loaded before a description changed: the person saw something else.
    let (s, v) = e
        .post(
            "/api/subscribe",
            body("bert@example.test", &["rezepte"], Some(&both)),
        )
        .await;
    assert_eq!(s, 422, "{v}");
    assert_eq!(v["feld"], "einwilligung", "{v}");
    // A page from before this field: its text is the same.
    let (s, v) = e
        .post(
            "/api/subscribe",
            body("bert@example.test", &["rezepte"], None),
        )
        .await;
    assert_eq!(s, 200, "{v}");
    assert_eq!(
        consent(&e, "bert@example.test").await[0].1.as_deref(),
        Some(one.as_str())
    );
    // The confirmation makes it the proof.
    let mail = e.mails().await.pop().unwrap();
    let (s, b) = e
        .post(
            "/api/confirm",
            json!({"token": token(&mail.body, "confirm")}),
        )
        .await;
    assert_eq!(s, 200, "{b}");
    assert_eq!(
        consent(&e, "bert@example.test").await[0].1.as_deref(),
        Some(one.as_str())
    );
}

/// The words around the list can be changed on every signup page: the proof holds those of the page that was open.
#[tokio::test]
async fn changed_words_around_the_newsletters_are_part_of_the_proof() {
    use newsletter::mail_blocks::Block;
    use newsletter::signup_mails::{Kind, default_template};
    let e = env().await;
    let st = e.st.fuer(1);
    for (key, title, hint) in [
        ("praxis", "Was darf es sein?", "Abmelden geht jederzeit."),
        ("rezepte", "Was kochen wir?", ""),
    ] {
        let id = st
            .newsletter_liste()
            .await
            .unwrap()
            .into_iter()
            .find(|n| n.kennung == key)
            .unwrap()
            .id;
        let mut page = default_template(Kind::PageSignup, true, false);
        for b in page.blocks.iter_mut().flatten() {
            if let Block::Form {
                choice_title,
                choice_hint,
                ..
            } = b
            {
                *choice_title = title.into();
                *choice_hint = hint.into();
            }
        }
        st.signup_mail_save(id, Kind::PageSignup, &page, "test", Utc::now())
            .await
            .unwrap();
        st.signup_mail_tested(id, Kind::PageSignup, Utc::now())
            .await
            .unwrap();
        st.signup_mail_publish(id, Kind::PageSignup, "test", Utc::now())
            .await
            .unwrap();
    }
    for (path, email, title) in [
        ("/api/settings", "anna@example.test", "Was darf es sein?"),
        (
            "/api/settings?newsletter=rezepte",
            "bert@example.test",
            "Was kochen wir?",
        ),
    ] {
        let v = e.get_json(path).await;
        assert_eq!(v["several"]["legend"], title, "{v}");
        let seen = format!(
            "{title}\n{REZEPTE}: Monatliche Ernährungstipps\n{}",
            v["several"]["note"].as_str().expect("note")
        );
        assert!(seen.contains("jederzeit"), "{seen}");
        let (s, b) = e
            .post(
                "/api/subscribe",
                json!({"email": email, "einwilligung": true, "newsletters": ["rezepte"], "consent_wording": seen}),
            )
            .await;
        assert_eq!(s, 200, "{b}");
        assert_eq!(
            consent(&e, email).await[0].1.as_deref(),
            Some(seen.as_str())
        );
    }
}

/// Card 934BA115: the website passes the sentence next to its box on; without it the contact says that it is missing.
#[tokio::test]
async fn the_website_passes_its_consent_text_on() {
    let e = env().await;
    let (s, b) = e
        .website("gut", json!({"email": "anna@example.test", "consent": true, "consent_text": " Ja, ich möchte die Praxis-Neuigkeiten. "}))
        .await;
    assert_eq!(s, 200, "{b}");
    let (s, b) = e
        .website(
            "gut",
            json!({"email": "bert@example.test", "consent": true}),
        )
        .await;
    assert_eq!(s, 200, "calls from before keep working: {b}");
    let (s, b) = e
        .website("gut", json!({"email": "carla@example.test", "consent": true, "consent_text": "x".repeat(1001)}))
        .await;
    assert_eq!(s, 422, "never cut a proof: {b}");
    let wording = |mut l: Vec<(String, Option<String>, Option<&'static str>)>| {
        let (_, wording, note) = l.remove(0);
        (wording, note)
    };
    assert_eq!(
        wording(consent(&e, "anna@example.test").await),
        (Some("Ja, ich möchte die Praxis-Neuigkeiten.".into()), None)
    );
    assert_eq!(
        wording(consent(&e, "bert@example.test").await),
        (None, Some("Wortlaut nicht übermittelt"))
    );
}

/// Card 934BA115: the mail that asked for the confirmation belongs to the proof, without its secret links.
#[tokio::test]
async fn the_sent_confirmation_mail_is_kept_without_its_links() {
    let e = env().await;
    let (s, b) = e.anmelden("anna@example.test", &["rezepte"]).await;
    assert_eq!(s, 200, "{b}");
    let mail = e.mails().await.pop().unwrap();
    let st = e.st.fuer(1);
    let id = st.contact_by_email("anna@example.test").await.unwrap().id;
    let kept = newsletter::confirmation_mails::sent(&st, id).await.unwrap();
    assert_eq!(kept.len(), 1, "{kept:?}");
    assert_eq!(kept[0].subject, mail.subject);
    let secret = token(&mail.body, "confirm");
    assert!(!kept[0].text.contains(&secret), "{}", kept[0].text);
    assert!(
        kept[0].text.contains("/confirm?token=…"),
        "{}",
        kept[0].text
    );
    // Everything else as it went out.
    let first = mail.body.lines().next().unwrap();
    assert!(kept[0].text.starts_with(first), "{}", kept[0].text);
}
