//! HTTP interface of the administration against a real MariaDB, mails in memory:
//! login by passkey (virtual authenticator `passkey::testgeraet`), exactly one right per route, CSRF,
//! session expiry, last administrator, own passkeys and the flows.

#[path = "gemeinsam/aufbau.rs"]
mod aufbau;
use aufbau::{MemMailer, datenbank, options, rp};

use axum::Router;
use axum::body::Body;
use axum::extract::ConnectInfo;
use axum::http::{HeaderMap, Request, StatusCode};
use base64::Engine;
use chrono::{DateTime, Duration, TimeZone, Utc};
use http_body_util::BodyExt;
use newsletter::benutzer::{self, RECHTE};
use newsletter::installation::Installation;
use newsletter::mailer::Mail;
use newsletter::passkey::testgeraet::{self, Geraet};
use newsletter::proxy::TrustedProxies;
use newsletter::store::{self, SignupInput, Store};
use newsletter::web::{Options, router};
use serde_json::{Value, json};
use std::collections::BTreeSet;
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
    /// Raw bytes (images): `body` converts to text and destroys them.
    bytes: Vec<u8>,
}

impl Resp {
    /// The answer must be a success; gives the JSON body.
    fn ok(&self) -> Value {
        assert_eq!(self.status, StatusCode::OK, "{}", self.body);
        self.json()
    }

    fn json(&self) -> Value {
        serde_json::from_str(&self.body)
            .unwrap_or_else(|e| panic!("kein JSON ({e}): {}", self.body))
    }
}

/// Logged in: cookie token and CSRF token.
#[derive(Clone)]
struct Wer {
    token: String,
    csrf: String,
}

async fn env() -> Env {
    let st = datenbank("newsletter@example.test").await;
    let mail = Arc::new(MemMailer::default());
    let now = Arc::new(Mutex::new(
        Utc.with_ymd_and_hms(2026, 12, 4, 10, 0, 0).unwrap(),
    ));
    let n = now.clone();
    let installation = Installation::neu(false, vec![], TrustedProxies::default());
    let app = router(Options {
        clock: Arc::new(move || *n.lock().unwrap()),
        passkey: Some(rp(PUBLIC)),
        ..options(&st, mail.clone(), PUBLIC, installation)
    });
    Env { app, st, mail, now }
}

impl Env {
    fn t(&self) -> DateTime<Utc> {
        *self.now.lock().unwrap()
    }

    async fn send(&self, mut b: axum::http::request::Builder, body: String) -> Resp {
        b = b.header("host", "news.example.test");
        let mut r = b.body(Body::from(body)).unwrap();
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
            bytes: bytes.to_vec(),
        }
    }

    async fn get(&self, w: Option<&Wer>, uri: &str) -> Resp {
        let mut b = Request::builder().method("GET").uri(uri);
        if let Some(w) = w {
            b = b.header("cookie", format!("nl_verwaltung={}", w.token));
        }
        self.send(b, String::new()).await
    }

    /// Like the browser after „Ja, senden“: with the mail confirmation (header `x-mail-bestaetigt`).
    async fn post(&self, w: Option<&Wer>, uri: &str, v: Value) -> Resp {
        self.post_mit(w, uri, v, true).await
    }

    /// Without mail confirmation: this is how the first click arrives at the server.
    async fn post_roh(&self, w: Option<&Wer>, uri: &str, v: Value) -> Resp {
        self.post_mit(w, uri, v, false).await
    }

    async fn post_mit(&self, w: Option<&Wer>, uri: &str, v: Value, mail_ok: bool) -> Resp {
        let mut b = Request::builder()
            .method("POST")
            .uri(uri)
            .header("content-type", "application/json")
            .header("origin", PUBLIC);
        if mail_ok {
            b = b.header("x-mail-bestaetigt", "ja");
        }
        if let Some(w) = w {
            b = b
                .header("cookie", format!("nl_verwaltung={}", w.token))
                .header("x-csrf-token", &w.csrf);
        }
        self.send(b, v.to_string()).await
    }

    /// User with exactly these rights (own group), logged in without a password check.
    async fn mit_rechten(&self, name: &str, rechte: &[&str]) -> (u64, Wer) {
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
        let (token, csrf) = benutzer::sitzung_anlegen(&self.st, id, "192.0.2.1", self.t())
            .await
            .unwrap();
        (id, Wer { token, csrf })
    }

    async fn verwalter(&self) -> (u64, Wer) {
        let (id, w, _) = self.verwalter_mit_geraet().await;
        (id, w)
    }

    /// Administrator with a passkey set up on a virtual device, logged in.
    async fn verwalter_mit_geraet(&self) -> (u64, Wer, Geraet) {
        let (id, g) = testgeraet::person(
            &self.st,
            &rp(PUBLIC),
            "chef@example.test",
            "Chef",
            &["Verwaltung"],
            self.t(),
        )
        .await;
        let (token, csrf) = benutzer::sitzung_anlegen(&self.st, id, "192.0.2.1", self.t())
            .await
            .unwrap();
        (id, Wer { token, csrf }, g)
    }

    /// Login as in the browser: fetch options, let the device answer, send the answer.
    async fn anmelden(&self, g: &mut Geraet) -> Resp {
        let o = self
            .post(None, "/admin/api/passkey/options", json!({}))
            .await;
        assert_eq!(o.status, StatusCode::OK, "{}", o.body);
        let c = g.holen(&o.json());
        self.post(None, "/admin/api/sign-in", json!({"credential": c}))
            .await
    }

    async fn kontakt(&self, email: &str) -> u64 {
        self.st
            .signup(&SignupInput {
                email: email.into(),
                source: "test".into(),
                consent_version: "2026-12".into(),
                ip: "192.0.2.9".into(),
                now: self.t(),
            })
            .await
            .unwrap();
        self.st.contact_by_email(email).await.unwrap().id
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
}

#[tokio::test]
async fn anmelden_setzt_sicheres_cookie_und_gleiche_antwort_bei_fehlern() {
    let e = env().await;
    let (_, _, mut g) = e.verwalter_mit_geraet().await;
    // Options: user verification on the device mandatory, no list of passkeys (reveals no accounts).
    let o = e
        .post(None, "/admin/api/passkey/options", json!({}))
        .await
        .json();
    assert_eq!(o["rpId"], "news.example.test");
    assert_eq!(o["userVerification"], "required");
    assert_eq!(o["allowCredentials"], json!([]));
    let r = e.anmelden(&mut g).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    let c = r
        .headers
        .get("set-cookie")
        .unwrap()
        .to_str()
        .unwrap()
        .to_string();
    assert!(c.starts_with("nl_verwaltung="), "{c}");
    for teil in ["HttpOnly", "SameSite=Strict", "Path=/admin"] {
        assert!(c.contains(teil), "{teil} fehlt: {c}");
    }
    // The cookie has an expiry time (survives closing the browser) and is valid at most as long as the session.
    assert!(c.contains("Max-Age=86400"), "Max-Age fehlt: {c}");
    let j = r.json();
    assert_eq!(j["benutzer"]["name"], "Chef");
    assert!(j["csrf"].as_str().unwrap().len() >= 40);
    assert!(
        j["rechte"]
            .as_array()
            .unwrap()
            .iter()
            .any(|x| x == "benutzer.verwalten")
    );
    // The cookie is valid.
    let token = c.split(';').next().unwrap().split('=').nth(1).unwrap();
    let w = Wer {
        token: token.into(),
        csrf: j["csrf"].as_str().unwrap().into(),
    };
    assert_eq!(
        e.get(Some(&w), "/admin/api/session").await.status,
        StatusCode::OK
    );

    // Unknown device, wrong signature and foreign origin look the same.
    let mut fremd = Geraet::neu(PUBLIC);
    let (andere, _) = e.mit_rechten("Andere", &["kontakte.lesen"]).await;
    let o = newsletter::passkey::registrierung_beginnen(&e.st, &rp(PUBLIC), andere, None, e.t())
        .await
        .unwrap();
    fremd.erzeugen(&o);
    let unbekannt = e.anmelden(&mut fremd).await;
    let o = e
        .post(None, "/admin/api/passkey/options", json!({}))
        .await
        .json();
    let mut c = g.holen(&o);
    c["response"]["signature"] = json!(
        "MEQCIAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAiAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA"
    );
    let falsch = e
        .post(None, "/admin/api/sign-in", json!({"credential": c}))
        .await;
    g.origin = "http://boese.example.test".into();
    let phishing = e.anmelden(&mut g).await;
    g.origin = PUBLIC.into();
    for r in [&unbekannt, &falsch, &phishing] {
        assert_eq!(r.status, StatusCode::UNAUTHORIZED, "{}", r.body);
        assert_eq!(r.body, unbekannt.body);
        assert!(r.headers.get("set-cookie").is_none());
    }
    // There is no password any more.
    let r = e
        .post(
            None,
            "/admin/api/sign-in",
            json!({"email": "chef@example.test", "passwort": "irgendwas-langes"}),
        )
        .await;
    assert!(r.status.is_client_error(), "{}", r.status);
    assert!(r.headers.get("set-cookie").is_none());
}

#[tokio::test]
async fn ohne_sitzung_401_und_sitzung_laeuft_ab() {
    let e = env().await;
    assert_eq!(
        e.get(None, "/admin/api/overview").await.status,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        e.get(None, "/admin/api/session").await.status,
        StatusCode::UNAUTHORIZED
    );
    let (w_id, w) = e.verwalter().await;
    assert_eq!(
        e.get(Some(&w), "/admin/api/session").await.status,
        StatusCode::OK
    );
    // After 7 h 59 min without use still logged in, after 8 h 1 min of pause no more.
    *e.now.lock().unwrap() += Duration::hours(7) + Duration::minutes(59);
    assert_eq!(
        e.get(Some(&w), "/admin/api/overview").await.status,
        StatusCode::OK
    );
    *e.now.lock().unwrap() += Duration::hours(8) + Duration::minutes(1);
    let r = e.get(Some(&w), "/admin/api/overview").await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
    assert_eq!(r.json()["fehler"], "sitzung");
    // Logging out ends the session.
    let (_, w) = {
        let id = w_id;
        let (token, csrf) = benutzer::sitzung_anlegen(&e.st, id, "192.0.2.1", e.t())
            .await
            .unwrap();
        (id, Wer { token, csrf })
    };
    let r = e.post(Some(&w), "/admin/api/sign-out", json!({})).await;
    assert_eq!(r.status, StatusCode::OK);
    // Deleted with the same attributes as set.
    assert_eq!(
        r.headers["set-cookie"],
        "nl_verwaltung=; Path=/admin; HttpOnly; SameSite=Strict; Max-Age=0"
    );
    assert_eq!(
        e.get(Some(&w), "/admin/api/session").await.status,
        StatusCode::UNAUTHORIZED
    );
}

/// All routes of `verwaltung::routes()` as (method, path), read from the source: a new route stands out.
fn routen_im_quelltext() -> BTreeSet<(&'static str, String)> {
    let (_, ab) = include_str!("../src/verwaltung.rs")
        .split_once("fn routes() -> Router<Arc<App>> {")
        .expect("routes()");
    let (rumpf, _) = ab.split_once("\n}\n").expect("Ende von routes()");
    for anders in [".nest(", ".merge(", ".route_service(", ".fallback("] {
        assert!(!rumpf.contains(anders), "{anders} liest dieser Test nicht");
    }
    let mut aus = BTreeSet::new();
    for teil in rumpf.split(".route(").skip(1) {
        let mut zitat = teil.splitn(3, '"').skip(1);
        let (pfad, rest) = (zitat.next().expect("Pfad"), zitat.next().expect("Handler"));
        for anders in ["put(", "patch(", "delete(", "head(", "options(", "any("] {
            assert!(
                !rest.contains(anders),
                "{pfad}: {anders} liest dieser Test nicht"
            );
        }
        for (wort, methode) in [("get(", "GET"), ("post(", "POST")] {
            if rest.contains(wort) {
                aus.insert((methode, pfad.to_string()));
            }
        }
    }
    aus
}

/// Reachable without login: interface, login, setup and links from mails.
const OEFFENTLICH: &[(&str, &str)] = &[
    ("GET", "/admin"),
    ("GET", "/admin/"),
    ("GET", "/admin/theme.js"),
    ("GET", "/admin/icon/{datei}"),
    // Look of the administration: the sign-in page needs it before anybody is signed in.
    ("GET", "/admin/theme.css"),
    ("GET", "/admin/theme-preview.css"),
    ("GET", "/admin/branding/{picture}"),
    ("GET", "/admin/api/branding"),
    ("GET", "/admin/{*rest}"),
    ("GET", "/admin/preview/{token}"),
    ("GET", "/admin/text-edit/{token}"),
    ("GET", "/admin/page-preview/{token}"),
    ("GET", "/admin/form-preview/{token}"),
    ("POST", "/admin/api/passkey/options"),
    ("POST", "/admin/api/sign-in"),
    ("POST", "/admin/api/sign-in/password"),
    ("POST", "/admin/api/sign-in/code"),
    ("GET", "/admin/api/password-suggestion"),
    ("POST", "/admin/api/setup/password"),
    ("GET", "/admin/api/setup"),
    ("POST", "/admin/api/setup"),
    ("POST", "/admin/api/setup/options"),
    ("POST", "/admin/api/request-link"),
    ("GET", "/admin/api/address"),
    ("POST", "/admin/api/address"),
];

/// For every logged-in person, without a special right: only one's own account.
const ANGEMELDET: &[(&str, &str)] = &[
    ("GET", "/admin/api/session"),
    ("POST", "/admin/api/sign-out"),
    ("GET", "/admin/api/account/sign-in"),
    ("POST", "/admin/api/account/password"),
    ("POST", "/admin/api/account/password/remove"),
    ("POST", "/admin/api/account/two-factor/begin"),
    ("POST", "/admin/api/account/two-factor/activate"),
    ("POST", "/admin/api/account/two-factor/disable"),
    ("POST", "/admin/api/account/devices/{id}/remove"),
    ("GET", "/admin/api/account/passkeys"),
    ("POST", "/admin/api/account/passkeys"),
    ("POST", "/admin/api/account/passkeys/options"),
    ("POST", "/admin/api/account/passkeys/{id}/name"),
    ("POST", "/admin/api/account/passkeys/{id}/remove"),
    ("GET", "/admin/api/account/sessions"),
    ("POST", "/admin/api/account/sessions/sign-out-others"),
    ("POST", "/admin/api/account/sessions/{id}/sign-out"),
    ("POST", "/admin/api/account/name"),
    ("POST", "/admin/api/account/address"),
    ("GET", "/admin/api/confirmation"),
    ("POST", "/admin/api/confirmation"),
    ("POST", "/admin/api/confirmation/options"),
];

/// Only for the operator (superadmin); no right of a group is enough.
const SUPERADMIN: &[(&str, &str)] = &[
    ("POST", "/admin/api/customers"),
    ("GET", "/admin/api/customers/{id}/group"),
    ("POST", "/admin/api/customers/{id}/group"),
    ("GET", "/admin/api/newsletter-groups"),
    ("POST", "/admin/api/newsletter-groups"),
    ("POST", "/admin/api/newsletter-groups/{id}"),
    ("POST", "/admin/api/newsletter-groups/{id}/delete"),
    ("POST", "/admin/api/customers/{id}/archive"),
    ("POST", "/admin/api/customers/{id}/restore"),
    ("GET", "/admin/api/customers/{id}/deletion"),
    ("POST", "/admin/api/customers/{id}/delete"),
    ("GET", "/admin/api/customers/{id}/consent-proofs.csv"),
    ("GET", "/admin/api/installation"),
    ("POST", "/admin/api/installation"),
    ("POST", "/admin/api/branding"),
    ("POST", "/admin/api/people/{id}/customers"),
    ("POST", "/admin/api/people/{id}/manages-all"),
    ("GET", "/admin/api/assign/targets"),
    ("POST", "/admin/api/assign/preview"),
    ("POST", "/admin/api/assign"),
    // Mail servers belong to the installation (card 9BF35111).
    ("POST", "/admin/api/mail-servers"),
    ("POST", "/admin/api/mail-servers/{id}"),
    ("POST", "/admin/api/mail-servers/{id}/delete"),
    ("POST", "/admin/api/mail-servers/{id}/bounces"),
    // Senders and their keys belong to the installation as well (card CE415332).
    ("POST", "/admin/api/senders"),
    ("POST", "/admin/api/senders/{id}"),
    ("POST", "/admin/api/senders/{id}/delete"),
    ("POST", "/admin/api/senders/{id}/default"),
];

/// Every route demands exactly one right: without this right `403` (also with all others), with only this right the
/// expected status. Every route of `verwaltung::routes()` is in exactly one of the four lists.
/// "Text ändern" on pasted HTML under "Mails an Leser" belongs to whoever may edit those mails, not to the drafts.
#[tokio::test]
async fn text_edit_of_a_reader_mail_needs_the_right_of_reader_mails() {
    let e = env().await;
    let (_, reader) = e
        .mit_rechten("Readermails", &["newsletter.verwalten"])
        .await;
    let (_, drafts) = e.mit_rechten("Drafts", &["versand.bearbeiten"]).await;
    let open = json!({"html": "<p>Hallo</p>", "reader_mail": true});
    let apply = json!({"html": "<p>Hallo</p>", "reader_mail": true, "texts": [{"index": 0, "value": "Hi"}]});
    for (path, body) in [
        ("/admin/api/campaigns/text-edit", open),
        ("/admin/api/campaigns/text-edit/apply", apply),
    ] {
        let r = e.post(Some(&reader), path, body.clone()).await;
        assert_eq!(r.status, StatusCode::OK, "{path}: {}", r.body);
        let r = e.post(Some(&drafts), path, body).await;
        assert_eq!(r.status, StatusCode::FORBIDDEN, "{path}: {}", r.body);
    }
}

#[tokio::test]
async fn jede_route_genau_ein_recht() {
    let e = env().await;
    // The person set up first on the server becomes operator (superadmin); all following ones are not.
    e.verwalter().await;
    let k = e.kontakt("leser@example.test").await;
    let k2 = e.kontakt("wechsel@example.test").await;
    let c =
        e.st.create_campaign("Betreff", "Text", None, e.t())
            .await
            .unwrap();
    let throwaway =
        e.st.create_campaign("Delete me", "Text", None, e.t())
            .await
            .unwrap();
    // Two templates: one to read, rename and use, one to delete.
    let tpl =
        e.st.template_from_campaign(c, "Vorlage eins", e.t())
            .await
            .unwrap();
    let tpl2 =
        e.st.template_from_campaign(c, "Vorlage zwei", e.t())
            .await
            .unwrap();
    // Target for changes to people and groups, and a second mail server to delete.
    let (ziel, _) = e.mit_rechten("Ziel", &[]).await;
    let gid = benutzer::roles(&e.st)
        .await
        .unwrap()
        .into_iter()
        .find(|g| g.name == "Ziel")
        .unwrap()
        .id;
    let ms2 =
        e.st.mailserver_anlegen(
            &newsletter::mailserver::Eingabe {
                standard: false,
                // A public test address (RFC 5737): the test mail route checks the target before sending.
                ..newsletter::mailserver::test_eingabe(
                    "Zweiter",
                    "192.0.2.25",
                    587,
                    "zweiter@example.test",
                )
            },
            &newsletter::encryption::test_key(),
            e.t(),
        )
        .await
        .unwrap();
    // The server's first sender, made together with it from the sender fields.
    let sender2: u64 = sqlx::query_scalar("SELECT id FROM senders WHERE mail_server_id = ?")
        .bind(ms2)
        .fetch_one(e.st.pool())
        .await
        .unwrap();
    let nl: u64 = sqlx::query_scalar("SELECT id FROM newsletters WHERE mandant_id = 1")
        .fetch_one(e.st.pool())
        .await
        .unwrap();
    // Two tags: one to change and set, one to delete.
    let neuer_tag = |name: &str| newsletter::tags::eingabe(name).unwrap();
    let tag = e.st.tag_anlegen(&neuer_tag("Kurs"), None).await.unwrap();
    let tag2 = e.st.tag_anlegen(&neuer_tag("Weg"), None).await.unwrap();
    // Two opt-in ways on the first tag: one to change, one to delete.
    let neuer_weg = |name: &str| newsletter::ways::WayInput {
        name: name.into(),
        tag_id: Some(tag),
        ..Default::default()
    };
    let weg = e.st.way_create(&neuer_weg("Formular")).await.unwrap();
    let weg2 = e.st.way_create(&neuer_weg("Formular 2")).await.unwrap();
    let group = e.st.create_contact_group("Matrix").await.unwrap();
    let group2 = e.st.create_contact_group("Remove").await.unwrap();
    // A confirmed person: only she can be assigned the tag without asking.
    let k3 = e.kontakt("zuordnen@example.test").await;
    sqlx::query("UPDATE contacts SET status = 'subscribed', confirmed_at = signup_at WHERE id = ?")
        .bind(k3)
        .execute(e.st.pool())
        .await
        .unwrap();
    // A former address of the customer, so that removing it has something to remove.
    sqlx::query("INSERT INTO customer_hosts (host, mandant_id) VALUES ('alt.example.test', 1)")
        .execute(e.st.pool())
        .await
        .unwrap();
    let assignment = json!({"target": {"tag_id": tag}, "confirmation": "none", "contacts": [k3]});
    let resubscribe = json!({"confirmation": "email", "contacts": [], "requested": true});
    // A 1×1 PNG, and two media: one to change, one to delete.
    const PIXEL: &str = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==";
    let mut media = vec![];
    for name in ["eins.png", "zwei.png"] {
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(PIXEL)
            .unwrap();
        media.push(e.st.add_medium(name, bytes, "", e.t()).await.unwrap().id);
    }
    let (medium, medium2) = (media[0], media[1]);
    let entwurf = json!({"betreff": "Neu", "text": "Hallo"});
    let leer = json!({});
    const OK: StatusCode = StatusCode::OK;
    // The state does not permit the action (wrong code, not released): the right was already checked.
    const ZUSTAND: StatusCode = StatusCode::CONFLICT;
    // (method, route, `{id}`, right, body, status with the right)
    #[rustfmt::skip]
    let routen: Vec<(&str, &str, u64, &str, Value, StatusCode)> = vec![
        ("GET", "/admin/api/overview", 0, "kontakte.lesen", leer.clone(), OK),
        ("GET", "/admin/api/overview/series", 0, "kontakte.lesen", leer.clone(), OK),
        ("GET", "/admin/api/overview/layout", 0, "kontakte.lesen", leer.clone(), OK),
        ("POST", "/admin/api/overview/layout", 0, "kontakte.lesen", json!({"tiles": []}), OK),
        ("POST", "/admin/api/overview/layout/reset", 0, "kontakte.lesen", leer.clone(), OK),
        ("GET", "/admin/api/recipients", 0, "kontakte.lesen", leer.clone(), OK),
        ("GET", "/admin/api/recipients/{id}", k, "kontakte.lesen", leer.clone(), OK),
        ("POST", "/admin/api/recipients", 0, "kontakte.anlegen", json!({"email": "neu@example.test"}), OK),
        ("POST", "/admin/api/recipients/{id}/unsubscribe", k, "kontakte.abmelden", leer.clone(), OK),
        // A number nobody has: the right is checked, nothing is deleted.
        ("POST", "/admin/api/contacts/delete", 0, "kontakte.loeschen", json!({"contacts": [999_999], "confirm": true}), OK),
        ("POST", "/admin/api/recipients/{id}/address", k2, "kontakte.aendern", json!({"email": "anders@example.test"}), OK),
        ("GET", "/admin/api/recipients.csv", 0, "kontakte.export", leer.clone(), OK),
        ("GET", "/admin/api/tags", 0, "kontakte.lesen", leer.clone(), OK),
        ("POST", "/admin/api/tags", 0, "newsletter.verwalten", json!({"name": "Angelegt"}), OK),
        ("POST", "/admin/api/tags/{id}", tag, "newsletter.verwalten", json!({"name": "Umbenannt"}), OK),
        ("POST", "/admin/api/tags/{id}/delete", tag2, "newsletter.verwalten", leer.clone(), OK),
        ("GET", "/admin/api/ways", 0, "kontakte.lesen", leer.clone(), OK),
        ("POST", "/admin/api/ways", 0, "newsletter.verwalten", json!({"name": "Neu", "tag_id": tag}), OK),
        ("POST", "/admin/api/ways/{id}", weg, "newsletter.verwalten", json!({"name": "Anders", "tag_id": tag}), OK),
        ("POST", "/admin/api/ways/{id}/test", weg, "newsletter.verwalten", json!({"email": "test@example.test"}), OK),
        ("POST", "/admin/api/ways/{id}/publish", weg, "newsletter.verwalten", leer.clone(), OK),
        ("GET", "/admin/api/form-templates/{target}", 0, "kontakte.lesen", leer.clone(), OK),
        ("POST", "/admin/api/form-templates/{target}", 0, "forms.edit_html", json!({"html": FORM_HTML}), OK),
        ("POST", "/admin/api/form-templates/{target}/preview", 0, "kontakte.lesen", json!({"html": FORM_HTML}), OK),
        ("POST", "/admin/api/form-templates/{target}/preview-link", 0, "kontakte.lesen", leer.clone(), ZUSTAND),
        ("POST", "/admin/api/form-templates/{target}/publish", 0, "forms.edit_html", leer.clone(), ZUSTAND),
        ("POST", "/admin/api/form-templates/{target}/discard", 0, "forms.edit_html", leer.clone(), OK),
        ("POST", "/admin/api/form-templates/{target}/restore", 0, "forms.edit_html", json!({"version": 999_999}), ZUSTAND),
        ("POST", "/admin/api/form-templates/{target}/use-newsletter", weg, "forms.edit_html", leer.clone(), ZUSTAND),
        ("POST", "/admin/api/form-look", 0, "forms.edit_html", json!({"url": "https://127.0.0.1/"}), StatusCode::UNPROCESSABLE_ENTITY),
        ("POST", "/admin/api/ways/{id}/link-address", weg, "kunde.verwalten", json!({"mode": "default"}), OK),
        ("POST", "/admin/api/ways/{id}/delete", weg2, "newsletter.verwalten", leer.clone(), OK),
        ("POST", "/admin/api/recipients/{id}/tags", k2, "kontakte.aendern", json!({"tag_id": tag, "aktiv": false}), OK),
        ("POST", "/admin/api/recipients/{id}/note", k2, "kontakte.aendern", json!({"note": "Hinweis"}), OK),
        ("GET", "/admin/api/contact-groups", 0, "kontakte.lesen", leer.clone(), OK),
        ("POST", "/admin/api/contact-groups", 0, "kontakte.aendern", json!({"name": "Angelegt"}), OK),
        ("POST", "/admin/api/contact-groups/{id}", group, "kontakte.aendern", json!({"name": "Umbenannt"}), OK),
        ("POST", "/admin/api/contact-groups/{id}/members", group, "kontakte.aendern", json!({"contacts": [k2], "active": true}), OK),
        ("POST", "/admin/api/contact-groups/{id}/delete", group2, "kontakte.aendern", leer.clone(), OK),
        ("GET", "/admin/api/tag-assignments/targets", 0, "kontakte.aendern", leer.clone(), OK),
        ("GET", "/admin/api/tag-assignments/failed", 0, "kontakte.aendern", leer.clone(), OK),
        ("POST", "/admin/api/tag-assignments/preview", 0, "kontakte.aendern", assignment.clone(), OK),
        ("POST", "/admin/api/tag-assignments", 0, "kontakte.aendern", assignment.clone(), OK),
        ("POST", "/admin/api/resubscribe/preview", 0, "kontakte.aendern", resubscribe.clone(), OK),
        ("POST", "/admin/api/resubscribe", 0, "kontakte.aendern", resubscribe.clone(), OK),
        ("POST", "/admin/api/tag-assignments/retry", 0, "kontakte.aendern", leer.clone(), OK),
        ("GET", "/admin/api/campaigns", 0, "versand.lesen", leer.clone(), OK),
        ("POST", "/admin/api/campaigns/preview", 0, "versand.lesen", json!({"id": c}), OK),
        ("POST", "/admin/api/mail-blocks/render", 0, "versand.lesen", json!({"blocks": [{"type": "divider"}]}), OK),
        ("GET", "/admin/api/mail-blocks/footer", 0, "versand.lesen", leer.clone(), OK),
        ("POST", "/admin/api/campaigns/text-edit", 0, "versand.bearbeiten", json!({"html": "<p>Hallo</p>"}), OK),
        ("POST", "/admin/api/campaigns/text-edit/apply", 0, "versand.bearbeiten", json!({"html": "<p>Hallo</p>", "texts": [{"index": 0, "value": "Hi"}]}), OK),
        ("GET", "/admin/api/campaigns/tags", 0, "versand.bearbeiten", leer.clone(), OK),
        ("GET", "/admin/api/campaigns/{id}/spam-check", c, "versand.lesen", leer.clone(), OK),
        ("GET", "/admin/api/ai-assist/status", 0, "versand.bearbeiten", leer.clone(), OK),
        ("POST", "/admin/api/ai-assist", 0, "versand.bearbeiten", json!({"action": "repair", "html": "<p>x"}), ZUSTAND),
        ("POST", "/admin/api/mail-blocks/convert", 0, "versand.lesen", json!({"html": "<h1>Hallo</h1>"}), OK),
        ("GET", "/admin/api/campaigns/{id}", c, "versand.lesen", leer.clone(), OK),
        ("GET", "/admin/thumbnail/{id}", c, "versand.lesen", leer.clone(), OK),
        ("GET", "/admin/api/campaigns/{id}/versions", c, "versand.lesen", leer.clone(), OK),
        ("GET", "/admin/api/campaigns/{id}/versions/{version}", c, "versand.lesen", leer.clone(), StatusCode::NOT_FOUND),
        ("POST", "/admin/api/campaigns/{id}/versions/restore", c, "versand.bearbeiten", json!({"version": 999_999}), StatusCode::NOT_FOUND),
        ("POST", "/admin/api/campaigns", 0, "versand.bearbeiten", entwurf.clone(), OK),
        ("POST", "/admin/api/campaigns/{id}", c, "versand.bearbeiten", entwurf.clone(), OK),
        ("POST", "/admin/api/campaigns/{id}/test", c, "versand.bearbeiten", leer.clone(), OK),
        ("POST", "/admin/api/campaigns/{id}/copy", c, "versand.bearbeiten", leer.clone(), OK),
        ("POST", "/admin/api/drafts/delete", 0, "versand.bearbeiten", json!({"ids": [throwaway], "confirm": true}), OK),
        ("POST", "/admin/api/campaigns/{id}/release", c, "versand.freigeben", json!({"code": "000000"}), ZUSTAND),
        ("POST", "/admin/api/campaigns/{id}/schedule", c, "versand.freigeben", json!({"send_at": null}), ZUSTAND),
        ("POST", "/admin/api/campaigns/{id}/cancel", c, "versand.freigeben", leer.clone(), ZUSTAND),
        ("POST", "/admin/api/campaigns/{id}/pause", c, "versand.freigeben", leer.clone(), ZUSTAND),
        ("POST", "/admin/api/campaigns/{id}/resume", c, "versand.freigeben", leer.clone(), ZUSTAND),
        ("POST", "/admin/api/campaigns/{id}/resend", c, "versand.freigeben", leer.clone(), ZUSTAND),
        ("GET", "/admin/api/templates", 0, "versand.lesen", leer.clone(), OK),
        ("GET", "/admin/api/templates/{id}/preview", tpl, "versand.lesen", leer.clone(), OK),
        ("POST", "/admin/api/templates", 0, "versand.bearbeiten", json!({"campaign": c, "name": "Vorlage drei"}), OK),
        ("POST", "/admin/api/templates/{id}", tpl, "versand.bearbeiten", json!({"name": "Vorlage eins neu"}), OK),
        ("POST", "/admin/api/templates/{id}/draft", tpl, "versand.bearbeiten", json!({"name": ""}), OK),
        ("POST", "/admin/api/templates/{id}/delete", tpl2, "versand.bearbeiten", leer.clone(), OK),
        ("GET", "/admin/api/media", 0, "versand.lesen", leer.clone(), OK),
        ("GET", "/admin/api/media/{id}", medium, "versand.lesen", leer.clone(), OK),
        ("POST", "/admin/api/media", 0, "versand.bearbeiten", json!({"filename": "neu.png", "data": PIXEL}), OK),
        ("POST", "/admin/api/media/{id}/alt-text", medium, "versand.bearbeiten", json!({"alt_text": "Punkt"}), OK),
        ("POST", "/admin/api/media/{id}/replace", medium, "versand.bearbeiten", json!({"data": PIXEL}), OK),
        ("POST", "/admin/api/media/{id}/restore", medium, "versand.bearbeiten", leer.clone(), OK),
        ("POST", "/admin/api/media/{id}/delete", medium2, "versand.bearbeiten", leer.clone(), OK),
        ("POST", "/admin/api/import", 0, "import.ausfuehren", json!({"ausfuehren": true, "dateien": [{"art": "angemeldet", "name": "x.csv", "inhalt": "Email Address\nimport@example.test\n"}]}), OK),
        ("GET", "/admin/api/users", 0, "benutzer.verwalten", leer.clone(), OK),
        ("POST", "/admin/api/users", 0, "benutzer.verwalten", json!({"email": "eingeladen@example.test", "name": "Neu", "roles": ["Ziel"]}), OK),
        ("POST", "/admin/api/users/{id}/block", ziel, "benutzer.verwalten", leer.clone(), OK),
        ("POST", "/admin/api/users/{id}/unblock", ziel, "benutzer.verwalten", leer.clone(), OK),
        ("POST", "/admin/api/users/{id}/roles", ziel, "benutzer.verwalten", json!({"roles": ["Ziel"]}), OK),
        ("POST", "/admin/api/users/{id}/link", ziel, "benutzer.verwalten", leer.clone(), OK),
        ("POST", "/admin/api/users/{id}/remove", ziel, "benutzer.verwalten", leer.clone(), OK),
        ("GET", "/admin/api/audit-log", 0, "benutzer.verwalten", leer.clone(), OK),
        ("GET", "/admin/api/audit-log/export", 0, "benutzer.verwalten", leer.clone(), OK),
        // Without an object there is nothing to ask for: the right was checked first.
        ("GET", "/admin/api/audit-log/last", 0, "benutzer.verwalten", leer.clone(), StatusCode::BAD_REQUEST),
        ("GET", "/admin/api/people/{id}", ziel, "benutzer.verwalten", leer.clone(), OK),
        ("POST", "/admin/api/people/{id}/name", ziel, "benutzer.verwalten", json!({"name": "Ziel neu"}), OK),
        ("POST", "/admin/api/people/{id}/statistics-level", ziel, "benutzer.verwalten", json!({"level": "simple"}), OK),
        ("POST", "/admin/api/people/{id}/email", ziel, "benutzer.verwalten", json!({"email": "ziel-neu@example.test"}), OK),
        ("POST", "/admin/api/people/{id}/sign-out", ziel, "benutzer.verwalten", leer.clone(), OK),
        ("POST", "/admin/api/people/{id}/setup-link", ziel, "benutzer.verwalten", leer.clone(), ZUSTAND),
        ("GET", "/admin/api/roles", 0, "gruppen.verwalten", leer.clone(), OK),
        ("POST", "/admin/api/roles", 0, "gruppen.verwalten", json!({"name": "Angelegt", "rights": []}), OK),
        ("POST", "/admin/api/roles/{id}/rights", gid, "gruppen.verwalten", json!({"rights": []}), OK),
        ("POST", "/admin/api/roles/{id}", gid, "gruppen.verwalten", json!({"name": "Ziel", "description": "Neu"}), OK),
        // The role of the target is held by somebody: it stays, the answer says so (after the right was checked).
        ("POST", "/admin/api/roles/{id}/delete", gid, "gruppen.verwalten", leer.clone(), ZUSTAND),
        ("POST", "/admin/api/newsletter/{id}/slug", nl, "newsletter.verwalten", json!({"kennung": "neu"}), OK),
        // The page „Newsletter“ for who may rename: its list and the name; `{id}` is the newsletter itself.
        ("GET", "/admin/api/customers", 0, "newsletter.bearbeiten", leer.clone(), OK),
        ("POST", "/admin/api/customers/{id}", 1, "newsletter.bearbeiten", json!({"name": "Umbenannt"}), OK),
        // `{key}` becomes the mail of newsletter `{id}`: confirm, for `/enabled` the welcome mail. Saved, tested, then published.
        ("GET", "/admin/api/reader-messages", 0, "newsletter.verwalten", leer.clone(), OK),
        ("POST", "/admin/api/reader-messages/{key}", 0, "newsletter.verwalten", json!({"text": ""}), OK),
        ("GET", "/admin/api/signup-mails", 0, "newsletter.verwalten", leer.clone(), OK),
        ("GET", "/admin/api/signup-mails/{key}", nl, "newsletter.verwalten", leer.clone(), OK),
        ("POST", "/admin/api/signup-mails/{key}", nl, "newsletter.verwalten", json!({"subject": "Bitte bestätigen", "text": "Hier klicken: {{confirm_link}}"}), OK),
        ("POST", "/admin/api/signup-mails/{key}/preview", nl, "newsletter.verwalten", json!({"subject": "Bitte bestätigen", "text": "Hier klicken: {{confirm_link}}"}), OK),
        ("POST", "/admin/api/signup-mails/{key}/test", nl, "newsletter.verwalten", leer.clone(), OK),
        ("POST", "/admin/api/signup-mails/{key}/publish", nl, "newsletter.verwalten", leer.clone(), OK),
        ("POST", "/admin/api/signup-mails/{key}/reset", nl, "newsletter.verwalten", leer.clone(), OK),
        ("POST", "/admin/api/signup-mails/{key}/restore", nl, "newsletter.verwalten", json!({"version": 0}), ZUSTAND),
        ("POST", "/admin/api/signup-mails/{key}/enabled", nl, "newsletter.verwalten", json!({"enabled": false}), OK),
        ("GET", "/admin/api/settings", 0, "einstellungen.lesen", leer.clone(), OK),
        ("POST", "/admin/api/settings/preview", nl, "einstellungen.lesen", leer.clone(), OK),
        ("GET", "/admin/api/signup-protection", 0, "einstellungen.lesen", leer.clone(), OK),
        ("GET", "/admin/api/signup-protection/rejections?reason=bad_origin", 0, "einstellungen.lesen", leer.clone(), OK),
        ("POST", "/admin/api/signup-protection", 0, "kunde.verwalten", json!({"enabled": false}), OK),
        ("POST", "/admin/api/signup-protection/status-line", 0, "kunde.verwalten", json!({"value": "hidden"}), OK),
        ("GET", "/admin/api/website-files", 0, "einstellungen.lesen", leer.clone(), OK),
        ("GET", "/admin/api/link-address", 0, "kontakte.lesen", leer.clone(), OK),
        ("POST", "/admin/api/settings", 0, "kunde.verwalten", leer.clone(), OK),
        ("GET", "/admin/api/deletion-periods", 0, "kontakte.loeschen", leer.clone(), OK),
        ("POST", "/admin/api/deletion-periods", 0, "kontakte.loeschen", json!({"years": 3, "seen": 0}), OK),
        ("GET", "/admin/api/link-address/manage", 0, "kunde.verwalten", leer.clone(), OK),
        ("POST", "/admin/api/link-address", 0, "kunde.verwalten", json!({"mode": "system"}), OK),
        ("POST", "/admin/api/link-address/key", 0, "kunde.verwalten", json!({"replace": true}), OK),
        ("POST", "/admin/api/link-address/remove", 0, "kunde.verwalten", json!({"host": "alt.example.test"}), OK),
        ("GET", "/admin/api/mail-servers", 0, "mailserver.verwalten", leer.clone(), OK),
        ("POST", "/admin/api/mail-servers/{id}/check", ms2, "mailserver.verwalten", leer.clone(), OK),
        ("POST", "/admin/api/mail-servers/{id}/test", ms2, "mailserver.verwalten", leer.clone(), OK),
        ("GET", "/admin/api/senders", 0, "mailserver.verwalten", leer.clone(), OK),
        ("GET", "/admin/api/senders/{id}", sender2, "mailserver.verwalten", leer.clone(), OK),
        ("POST", "/admin/api/senders/{id}/check", sender2, "mailserver.verwalten", leer.clone(), OK),
        ("POST", "/admin/api/senders/{id}/test", sender2, "mailserver.verwalten", leer.clone(), OK),
        ("POST", "/admin/api/senders/{id}/signature", sender2, "mailserver.verwalten", json!({"mail": ""}), OK),
        ("POST", "/admin/api/senders/assignment", 0, "mailserver.verwalten", json!({"sender": sender2}), OK),
        // The filter bar asks for the right of its list; the sends stand for all four (tests/e2e_teile/list_filters.rs).
        ("GET", "/admin/api/list-filter/{list}", 0, "versand.lesen", leer.clone(), OK),
        // Saved views: a private one is made for real; another person's view does not exist for the caller.
        ("GET", "/admin/api/saved-views", 0, "kontakte.lesen", leer.clone(), OK),
        ("POST", "/admin/api/saved-views", 0, "kontakte.lesen", json!({"list": "recipients", "name": "Matrix", "filter": {"search": "a"}}), OK),
        ("POST", "/admin/api/saved-views/{id}", 999_999, "kontakte.lesen", json!({"name": "Neu"}), StatusCode::NOT_FOUND),
        ("POST", "/admin/api/saved-views/{id}/delete", 999_999, "kontakte.lesen", leer.clone(), StatusCode::NOT_FOUND),
        ("GET", "/admin/api/domains", 0, "mailserver.verwalten", leer.clone(), OK),
        ("POST", "/admin/api/domains", 0, "mailserver.verwalten", json!({"domain": "matrix.example.test", "purposes": ["website"]}), OK),
        ("POST", "/admin/api/domains/check", 0, "mailserver.verwalten", json!({"domain": "matrix.example.test"}), OK),
        ("POST", "/admin/api/domains/remove", 0, "mailserver.verwalten", json!({"domain": "matrix.example.test"}), OK),
    ];

    // Completeness: every route of the program classified exactly once, no invented one among them.
    let mut eingeordnet = BTreeSet::new();
    let mit_recht = routen.iter().map(|r| (r.0, r.1));
    for (m, p) in mit_recht.chain([OEFFENTLICH, ANGEMELDET, SUPERADMIN].concat()) {
        // The matrix may call a route with a query string; the route is the path.
        let path = p.split('?').next().unwrap_or(p);
        assert!(eingeordnet.insert((m, path.to_string())), "{m} {p} doppelt");
    }
    let im_programm = routen_im_quelltext();
    let fehlt: Vec<_> = im_programm.difference(&eingeordnet).collect();
    let zu_viel: Vec<_> = eingeordnet.difference(&im_programm).collect();
    assert!(
        fehlt.is_empty() && zu_viel.is_empty(),
        "nicht eingeordnet: {fehlt:?}\ngibt es nicht: {zu_viel:?}"
    );

    // Without login there is nothing besides the public routes.
    let ruf = |w: Option<Wer>, methode: &'static str, pfad: String, body: Value| {
        let e = &e;
        async move {
            if methode == "GET" {
                e.get(w.as_ref(), &pfad).await
            } else {
                e.post(w.as_ref(), &pfad, body).await
            }
        }
    };
    let geschuetzt = routen.iter().map(|r| (r.0, r.1));
    for (m, p) in geschuetzt.chain([ANGEMELDET, SUPERADMIN].concat()) {
        let r = ruf(
            None,
            m,
            p.replace("{id}", "1")
                .replace("{version}", "1")
                .replace("{list}", "sends"),
            json!({}),
        )
        .await;
        assert_eq!(r.status, StatusCode::UNAUTHORIZED, "{m} {p}: {}", r.body);
    }
    // Even all rights together make nobody an operator.
    let alle: Vec<&str> = RECHTE.iter().map(|(r, _)| *r).collect();
    let (_, alles) = e.mit_rechten("Alles", &alle).await;
    for (m, p) in SUPERADMIN {
        let r = ruf(
            Some(alles.clone()),
            m,
            p.replace("{id}", "1")
                .replace("{version}", "1")
                .replace("{list}", "sends"),
            json!({}),
        )
        .await;
        assert_eq!(r.status, StatusCode::FORBIDDEN, "{m} {p}: {}", r.body);
        // The newsletter lifecycle routes answer with the English key.
        let key = if p.contains("/customers/")
            && ["/archive", "/restore", "/deletion", "/delete"]
                .iter()
                .any(|end| p.ends_with(end))
        {
            "error"
        } else {
            "fehler"
        };
        assert_eq!(r.json(), json!({key: "recht"}), "{m} {p}");
    }

    let mut falsch = vec![];
    let mut ohne_zeile: Vec<String> = vec![];
    for (i, (m, p, id, recht, body, soll)) in routen.into_iter().enumerate() {
        let kind = if p.ends_with("/enabled") {
            "welcome"
        } else {
            "confirm"
        };
        let pfad = p
            .replace("{id}", &id.to_string())
            .replace("{list}", "sends")
            .replace("{version}", "999999")
            .replace(
                "{target}",
                &if id == 0 {
                    "newsletter".into()
                } else {
                    id.to_string()
                },
            )
            .replace("reader-messages/{key}", "reader-messages/invalid_email")
            .replace("{key}", &format!("newsletter-{id}-{kind}"));
        // The list of saved views says which list it is about.
        let pfad = if (m, p) == ("GET", "/admin/api/saved-views") {
            format!("{pfad}?list=recipients")
        } else {
            pfad
        };
        let andere: Vec<&str> = RECHTE
            .iter()
            .map(|(r, _)| *r)
            .filter(|r| *r != recht)
            .collect();
        let (_, ohne) = e.mit_rechten(&format!("Ohne{i}"), &andere).await;
        let (_, nur) = e.mit_rechten(&format!("Nur{i}"), &[recht]).await;
        let a = ruf(Some(ohne), m, pfad.clone(), body.clone()).await;
        assert_eq!(
            a.status,
            StatusCode::FORBIDDEN,
            "{m} {pfad} ohne {recht}: {}",
            a.body
        );
        // The routes of the addresses in mails answer with the English key.
        let key = if p.contains("link-address") || p.contains("website-files") {
            "error"
        } else {
            "fehler"
        };
        assert_eq!(
            a.json(),
            json!({key: "recht", "recht": recht}),
            "{m} {pfad}"
        );
        let vorher = audit_zeilen(&e).await;
        let b = ruf(Some(nur), m, pfad.clone(), body).await;
        if b.status != soll {
            falsch.push(format!(
                "{m} {pfad} mit {recht}: {} statt {soll}: {}",
                b.status, b.body
            ));
        }
        // Audit rule: a changing route writes exactly one row, a route that changes nothing none.
        if m == "POST" {
            let zeilen = audit_zeilen(&e).await - vorher;
            let soll_zeilen = if OHNE_AENDERUNG_HIER.iter().any(|(r, _)| *r == p) {
                0
            } else if b.status != StatusCode::OK {
                ohne_zeile.push(format!(
                    "{m} {p}: Status {}, steht nicht in OHNE_AENDERUNG_HIER",
                    b.status
                ));
                0
            } else if NICHTS_GEAENDERT.contains(&p) {
                0
            } else {
                1
            };
            if zeilen != soll_zeilen {
                ohne_zeile.push(format!("{m} {p}: {zeilen} Zeilen statt {soll_zeilen}"));
            }
        }
    }
    assert!(falsch.is_empty(), "{}", falsch.join("\n"));
    assert!(
        ohne_zeile.is_empty(),
        "Protokollzeilen je Route:\n{}",
        ohne_zeile.join("\n")
    );
    // The tests named for the routes that cannot change anything here exist.
    let tests: String = [
        concat!(env!("CARGO_MANIFEST_DIR"), "/tests"),
        concat!(env!("CARGO_MANIFEST_DIR"), "/tests/e2e_teile"),
    ]
    .iter()
    .flat_map(|dir| std::fs::read_dir(dir).unwrap())
    .filter_map(|f| std::fs::read_to_string(f.unwrap().path()).ok())
    .collect();
    for (route, test) in OHNE_AENDERUNG_HIER {
        assert!(
            tests.contains(&format!("async fn {test}(")),
            "{route}: Test {test} fehlt"
        );
    }
}

/// Card 934BA115: before anything is deleted by itself, the page says how many addresses go; nobody agrees to more than
/// they have seen.
#[tokio::test]
async fn deletion_periods_say_how_many_go_before_they_are_switched_on() {
    let e = env().await;
    e.verwalter().await;
    let (_, who) = e.mit_rechten("Periods", &["kontakte.loeschen"]).await;
    let uri = "/admin/api/deletion-periods";
    let left = async |email: &str| {
        sqlx::query(
            "INSERT INTO contacts (mandant_id, email, status, source, signup_at, confirmed_at, unsubscribed_at, \
             unsubscribe_token) VALUES (1, ?, 'unsubscribed', 'website', '2015-01-01', '2015-01-01', '2016-01-01', UUID())",
        )
        .bind(email)
        .execute(e.st.pool())
        .await
        .unwrap();
    };
    left("one@example.test").await;
    let v = e.get(Some(&who), uri).await.json();
    assert_eq!(v["periods"], Value::Null, "{v}");
    assert_eq!(v["suggested_years"], 3, "{v}");
    assert_eq!(
        v["due"],
        json!({"unconfirmed": 0, "unsubscribed": 1}),
        "{v}"
    );
    let v = e.get(Some(&who), &format!("{uri}?years=10")).await.json();
    assert_eq!(v["due"]["unsubscribed"], 0, "{v}");
    for bad in [
        json!({"years": 3}),
        json!({"years": 0, "seen": 9}),
        json!({"years": 11, "seen": 9}),
    ] {
        let r = e.post(Some(&who), uri, bad.clone()).await;
        assert_eq!(
            r.status,
            StatusCode::UNPROCESSABLE_ENTITY,
            "{bad}: {}",
            r.body
        );
    }
    // One more came in since the page was opened.
    left("two@example.test").await;
    let since = letzte_zeile(&e).await;
    let r = e
        .post(Some(&who), uri, json!({"years": 3, "seen": 1}))
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{}", r.body);
    assert_eq!(r.json()["due"]["unsubscribed"], 2, "{}", r.body);
    assert!(zeilen_seit(&e, since).await.is_empty());
    let r = e
        .post(Some(&who), uri, json!({"years": 3, "seen": 2}))
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    let v = e.get(Some(&who), uri).await.json();
    assert_eq!(v["periods"]["years"], 3, "{v}");
    assert_eq!(v["periods"]["set_by"], "Periods", "{v}");
    let rows = zeilen_seit(&e, since).await;
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert!(
        rows[0].1.contains("0 nie bestätigt, 2 abgemeldet"),
        "{rows:?}"
    );
    let r = e.post(Some(&who), uri, json!({"years": null})).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    assert_eq!(e.get(Some(&who), uri).await.json()["periods"], Value::Null);
    // Long after signing in the change asks for the passkey again.
    *e.now.lock().unwrap() += chrono::Duration::minutes(30);
    let r = e
        .post(Some(&who), uri, json!({"years": 3, "seen": 2}))
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "{}", r.body);
    assert_eq!(r.json()["fehler"], "bestaetigung", "{}", r.body);
}

#[tokio::test]
async fn saved_views_are_logged_only_when_shared() {
    let e = env().await;
    e.verwalter().await;
    let (_, who) = e
        .mit_rechten("Views", &["kontakte.lesen", "kunde.verwalten"])
        .await;
    for (shared, rows) in [(false, 0), (true, 1)] {
        let body = json!({"list": "recipients", "name": format!("View {shared}"), "shared": shared, "filter": {"search": "a"}});
        let since = letzte_zeile(&e).await;
        let r = e.post(Some(&who), "/admin/api/saved-views", body).await;
        assert_eq!(r.status, StatusCode::OK, "{}", r.body);
        let id = r.json()["id"].clone();
        assert_eq!(zeilen_seit(&e, since).await.len(), rows, "create {shared}");
        for (path, body) in [
            (
                format!("/admin/api/saved-views/{id}"),
                json!({"filter": {"search": "b"}}),
            ),
            (format!("/admin/api/saved-views/{id}/delete"), json!({})),
        ] {
            let since = letzte_zeile(&e).await;
            let r = e.post(Some(&who), &path, body).await;
            assert_eq!(r.status, StatusCode::OK, "{}", r.body);
            assert_eq!(zeilen_seit(&e, since).await.len(), rows, "{path} {shared}");
        }
    }
}

/// Rows written since `seit` (id of the last row before), as (action, details).
async fn zeilen_seit(e: &Env, seit: i64) -> Vec<(String, String)> {
    sqlx::query_as("SELECT action, details FROM audit_log WHERE id > ? ORDER BY id")
        .bind(seit)
        .fetch_all(e.st.pool())
        .await
        .unwrap()
}

async fn letzte_zeile(e: &Env) -> i64 {
    sqlx::query_scalar("SELECT CAST(COALESCE(MAX(id), 0) AS SIGNED) FROM audit_log")
        .fetch_one(e.st.pool())
        .await
        .unwrap()
}

/// Exactly one row with this action since `seit`; returns its details.
async fn eine_zeile(e: &Env, seit: i64, action: &str, was: &str) -> String {
    let z = zeilen_seit(e, seit).await;
    assert_eq!(z.len(), 1, "{was}: {z:?}");
    assert_eq!(z[0].0, action, "{was}: {z:?}");
    z[0].1.clone()
}

/// Retention: the nightly run deletes log entries older than two years and keeps younger ones.
#[tokio::test]
async fn audit_entries_older_than_two_years_are_deleted() {
    let e = env().await;
    let now = e.t();
    let at = |days: i64| now - Duration::days(days);
    for (days, details) in [(731, "old"), (729, "young")] {
        newsletter::benutzer::protokollieren(
            e.st.pool(),
            1,
            None,
            "web",
            "tag.anlegen",
            ("tag", None),
            details,
            at(days),
        )
        .await
        .unwrap();
    }
    let deleted = newsletter::audit::purge(e.st.pool(), now).await.unwrap();
    assert_eq!(deleted, 1);
    let left: Vec<String> =
        sqlx::query_scalar("SELECT details FROM audit_log WHERE details IN ('old', 'young')")
            .fetch_all(e.st.pool())
            .await
            .unwrap();
    assert_eq!(left, ["young"]);
}

/// Audit rule for the routes of the own account, the login and the operator: each action of a person writes exactly one
/// row, logins with the device and never with an address of the network.
#[tokio::test]
async fn login_and_account_routes_write_one_row_each() {
    let e = env().await;
    let (_, _, mut g) = e.verwalter_mit_geraet().await;
    // Passkey login
    let seit = letzte_zeile(&e).await;
    let w = e.anmelden_von(&mut g, MAC).await;
    let d = eine_zeile(&e, seit, "anmeldung.erfolg", "login").await;
    assert_eq!(d, "Gerät: Mac");
    // Failed logins of a known person: with the device, never the address
    let seit = letzte_zeile(&e).await;
    let r = e.falsch_anmelden(&mut g).await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED, "{}", r.body);
    let d = eine_zeile(&e, seit, "anmeldung.fehlgeschlagen", "bad passkey").await;
    assert_eq!(d, "Passkey");
    let seit = letzte_zeile(&e).await;
    let r = e
        .post(
            None,
            "/admin/api/sign-in/password",
            json!({"email": "chef@example.test", "passwort": "falsch"}),
        )
        .await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED, "{}", r.body);
    let d = eine_zeile(&e, seit, "anmeldung.fehlgeschlagen", "bad password").await;
    assert_eq!(d, "Passwort");
    // An unknown address belongs to no person and no customer: nothing to write
    let seit = letzte_zeile(&e).await;
    let r = e
        .post(
            None,
            "/admin/api/sign-in/password",
            json!({"email": "niemand@example.test", "passwort": "falsch"}),
        )
        .await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED, "{}", r.body);
    assert!(zeilen_seit(&e, seit).await.is_empty());
    // Own account
    let seit = letzte_zeile(&e).await;
    e.post(
        Some(&w),
        "/admin/api/account/name",
        json!({"name": "Clara Chef"}),
    )
    .await
    .ok();
    eine_zeile(&e, seit, "konto.name", "name").await;
    // Sessions: a second device, end it, a third, end all others
    e.anmelden_von(&mut g, IPHONE).await;
    let l = e.get(Some(&w), "/admin/api/account/sessions").await.json();
    let fremd = l["sitzungen"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["geraet"] == "iPhone")
        .unwrap()["id"]
        .as_u64()
        .unwrap();
    let seit = letzte_zeile(&e).await;
    e.post(
        Some(&w),
        &format!("/admin/api/account/sessions/{fremd}/sign-out"),
        json!({}),
    )
    .await
    .ok();
    eine_zeile(&e, seit, "anmeldung.sitzung_beendet", "end one session").await;
    e.anmelden_von(&mut g, IPHONE).await;
    let seit = letzte_zeile(&e).await;
    e.post(
        Some(&w),
        "/admin/api/account/sessions/sign-out-others",
        json!({}),
    )
    .await
    .ok();
    eine_zeile(&e, seit, "anmeldung.andere_beendet", "end the others").await;
    // Logout
    let seit = letzte_zeile(&e).await;
    e.post(Some(&w), "/admin/api/sign-out", json!({}))
        .await
        .ok();
    eine_zeile(&e, seit, "anmeldung.abgemeldet", "logout").await;
    // Never an address of the network in the log, also not through the interface
    let alle: Vec<String> = sqlx::query_scalar("SELECT details FROM audit_log")
        .fetch_all(e.st.pool())
        .await
        .unwrap();
    assert!(
        alle.iter().all(|d| !d.contains("192.0.2.")),
        "address in the log: {alle:?}"
    );
}

async fn audit_zeilen(e: &Env) -> i64 {
    sqlx::query_scalar("SELECT COUNT(*) FROM audit_log")
        .fetch_one(e.st.pool())
        .await
        .unwrap()
}

/// POST routes that only look: preview, dry run. They write no audit row.
/// A form that can be published.
const FORM_HTML: &str = "<label>E-Mail-Adresse <input type=\"email\" name=\"email\"></label>\
    <label><input type=\"checkbox\" name=\"consent\"> {{consent_text}}</label>\
    <a href=\"{{privacy_url}}\">Datenschutz</a><button>{{button_label}}</button><p class=\"nl-status\"></p>";

const NICHTS_GEAENDERT: &[&str] = &[
    "/admin/api/form-templates/{target}/preview",
    // The own arrangement of the overview is a personal view, nothing of the newsletter changes.
    "/admin/api/overview/layout",
    "/admin/api/overview/layout/reset",
    "/admin/api/campaigns/preview",
    // "Text ändern" only computes; the draft page saves the result like any change (logged there).
    "/admin/api/campaigns/text-edit",
    "/admin/api/campaigns/text-edit/apply",
    "/admin/api/tag-assignments/preview",
    "/admin/api/resubscribe/preview",
    "/admin/api/mail-blocks/render",
    "/admin/api/mail-blocks/convert",
    "/admin/api/signup-mails/{key}/preview",
    "/admin/api/mail-blocks/render",
    "/admin/api/settings/preview",
];

/// Routes whose action the state of this test does not allow (wrong code, not released, nothing to remove); the named
/// test runs them with a real change and counts the row.
const OHNE_AENDERUNG_HIER: &[(&str, &str)] = &[
    (
        "/admin/api/campaigns/{id}/resend",
        "resend_unreached_is_the_same_in_the_ui_and_over_mcp",
    ),
    (
        "/admin/api/form-templates/{target}/restore",
        "form_template_versions_come_back_as_a_draft_and_drafts_can_be_dropped",
    ),
    // No form shows the fields from here yet.
    (
        "/admin/api/form-templates/{target}/preview-link",
        "a_preview_link_shows_the_draft_only_to_whoever_opens_it_and_expires",
    ),
    // Without the state the person saw nothing is published.
    (
        "/admin/api/form-templates/{target}/publish",
        "a_published_template_reaches_the_website_without_a_new_code",
    ),
    (
        "/admin/api/form-templates/{target}/use-newsletter",
        "a_published_template_reaches_the_website_without_a_new_code",
    ),
    (
        "/admin/api/form-look",
        "website_look_is_never_read_from_internal_or_foreign_addresses",
    ),
    // Only shared views are logged; the matrix user has no right to share.
    (
        "/admin/api/saved-views",
        "saved_views_are_logged_only_when_shared",
    ),
    (
        "/admin/api/saved-views/{id}",
        "saved_views_are_logged_only_when_shared",
    ),
    (
        "/admin/api/saved-views/{id}/delete",
        "saved_views_are_logged_only_when_shared",
    ),
    (
        "/admin/api/campaigns/{id}/schedule",
        "scheduled_send_is_rescheduled_cancelled_and_sent_now",
    ),
    (
        "/admin/api/campaigns/{id}/cancel",
        "scheduled_send_is_rescheduled_cancelled_and_sent_now",
    ),
    // Without a key there is nothing to ask; the named test asks with a key (and a fake Claude) and checks that
    // nothing is saved or logged by a proposal.
    (
        "/admin/api/ai-assist",
        "generate_gives_a_proposal_and_changes_nothing_by_itself",
    ),
    (
        "/admin/api/roles/{id}/delete",
        "role_api_creates_shows_changes_and_deletes",
    ),
    (
        "/admin/api/signup-mails/{key}/restore",
        "signup_mails_earlier_versions_come_back_and_concurrent_changes_are_noticed",
    ),
    (
        "/admin/api/contacts/delete",
        "contact_delete_over_http_one_and_several_with_block",
    ),
    (
        "/admin/api/people/{id}/setup-link",
        "access_person_without_mail_gets_a_link_to_hand_over",
    ),
    (
        "/admin/api/resubscribe",
        "resubscribing_without_confirmation_needs_its_own_right_and_is_logged",
    ),
    (
        "/admin/api/tag-assignments/retry",
        "failed_confirmation_mails_are_listed_and_can_be_sent_again",
    ),
    (
        "/admin/api/campaigns/{id}/versions/restore",
        "earlier_versions_come_back_in_the_ui_and_for_the_assistant",
    ),
    (
        "/admin/api/campaigns/{id}/release",
        "versand_entwurf_test_an_mich_freigabe_mit_code_bericht",
    ),
    (
        "/admin/api/campaigns/{id}/pause",
        "versand_entwurf_test_an_mich_freigabe_mit_code_bericht",
    ),
    (
        "/admin/api/campaigns/{id}/resume",
        "versand_entwurf_test_an_mich_freigabe_mit_code_bericht",
    ),
];

#[tokio::test]
async fn csrf_schutz_aendert_nichts() {
    let e = env().await;
    let (_, w) = e.verwalter().await;
    let k = e.kontakt("leser@example.test").await;
    let uri = format!("/admin/api/recipients/{k}/unsubscribe");
    // Without a token.
    let b = Request::builder()
        .method("POST")
        .uri(&uri)
        .header("content-type", "application/json")
        .header("origin", PUBLIC)
        .header("cookie", format!("nl_verwaltung={}", w.token));
    let r = e.send(b, "{}".into()).await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    assert_eq!(r.json()["fehler"], "csrf");
    // Wrong token.
    let mut w2 = w.clone();
    w2.csrf = "falsch".into();
    assert_eq!(
        e.post(Some(&w2), &uri, json!({})).await.status,
        StatusCode::FORBIDDEN
    );
    // Foreign origin.
    let b = Request::builder()
        .method("POST")
        .uri(&uri)
        .header("content-type", "application/json")
        .header("origin", "https://boese.example.test")
        .header("cookie", format!("nl_verwaltung={}", w.token))
        .header("x-csrf-token", &w.csrf);
    assert_eq!(e.send(b, "{}".into()).await.status, StatusCode::FORBIDDEN);
    // No JSON.
    let b = Request::builder()
        .method("POST")
        .uri(&uri)
        .header("content-type", "text/plain")
        .header("origin", PUBLIC)
        .header("cookie", format!("nl_verwaltung={}", w.token))
        .header("x-csrf-token", &w.csrf);
    assert_eq!(
        e.send(b, "{}".into()).await.status,
        StatusCode::UNSUPPORTED_MEDIA_TYPE
    );
    assert_eq!(
        e.st.contact_by_email("leser@example.test")
            .await
            .unwrap()
            .status,
        "pending"
    );
    // With everything: takes effect.
    assert_eq!(
        e.post(Some(&w), &uri, json!({})).await.status,
        StatusCode::OK
    );
    assert_eq!(
        e.st.contact_by_email("leser@example.test")
            .await
            .unwrap()
            .status,
        "unsubscribed"
    );
}

#[tokio::test]
async fn letzter_verwalter_nicht_sperrbar() {
    let e = env().await;
    let (chef, w) = e.verwalter().await;
    let r = e
        .post(
            Some(&w),
            &format!("/admin/api/users/{chef}/block"),
            json!({}),
        )
        .await;
    // The last administrator is at the same time themselves: the self-lock is rejected first.
    assert_eq!(r.status, StatusCode::CONFLICT, "{}", r.body);
    assert!(r.json()["fehler"].as_str().unwrap().contains("selbst"));
    let r = e
        .post(
            Some(&w),
            &format!("/admin/api/users/{chef}/roles"),
            json!({"roles": ["Adresspflege"]}),
        )
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT);
    assert!(
        r.json()["fehler"]
            .as_str()
            .unwrap()
            .contains("niemanden mehr")
    );
    assert!(benutzer::aktiv(&e.st, chef).await.unwrap());
    assert_eq!(
        e.get(Some(&w), "/admin/api/session").await.status,
        StatusCode::OK
    );
}

#[tokio::test]
async fn sperren_nur_wo_es_geht_mit_grund() {
    let e = env().await;
    let (chef, w) = e.verwalter().await;
    let l = e.get(Some(&w), "/admin/api/users").await.json();
    let ich = &l["benutzer"][0];
    assert_eq!(ich["id"], chef);
    assert_eq!(ich["sperrbar"], false);
    assert!(
        ich["sperr_grund"].as_str().unwrap().contains("selbst"),
        "{ich}"
    );
    // Second administrator: one's own entry stays locked, the other can be locked.
    let (b, _) = benutzer::anlegen(
        &e.st,
        "b@example.test",
        "B",
        &["Verwaltung"],
        None,
        benutzer::link_ttl(),
        e.t(),
    )
    .await
    .unwrap();
    let l = e.get(Some(&w), "/admin/api/users").await.json();
    let zeile = |id: u64| {
        l["benutzer"]
            .as_array()
            .unwrap()
            .iter()
            .find(|x| x["id"] == id)
            .unwrap()
            .clone()
    };
    assert_eq!(zeile(chef)["sperrbar"], false);
    assert_eq!(zeile(b)["sperrbar"], true);
    assert!(zeile(b)["sperr_grund"].is_null());
    // The server rejects the self-lock with two administrators too.
    let r = e
        .post(
            Some(&w),
            &format!("/admin/api/users/{chef}/block"),
            json!({}),
        )
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{}", r.body);
    assert!(r.json()["fehler"].as_str().unwrap().contains("selbst"));
    assert!(benutzer::aktiv(&e.st, chef).await.unwrap());
}

#[tokio::test]
async fn rechte_namen_aus_einer_quelle() {
    let e = env().await;
    let (_, w) = e.verwalter().await;
    let sitzung = e.get(Some(&w), "/admin/api/session").await.json();
    let gruppen = e.get(Some(&w), "/admin/api/roles").await.json();
    // Account (session) and „Rollen“ show the same names with area.
    assert_eq!(sitzung["rechte_namen"], gruppen["rights"]);
    let r = &gruppen["rights"][0];
    assert_eq!(r["recht"], "kontakte.lesen");
    assert_eq!(r["bereich"], "Empfänger");
    assert_eq!(r["beschreibung"], RECHTE[0].1);
}

#[tokio::test]
async fn benutzer_einladen_passkey_einrichten_und_sperren() {
    let e = env().await;
    let (_, w) = e.verwalter().await;
    let r = e
        .post(
            Some(&w),
            "/admin/api/users",
            json!({"email": "pflege@example.test", "name": "Pflege", "roles": ["Adresspflege"]}),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    let id = r.json()["id"].as_u64().unwrap();
    let m = e.sent().await;
    let m = m
        .iter()
        .find(|m| m.to == "pflege@example.test")
        .expect("Einladung");
    assert!(m.subject.contains("Zugang"), "{}", m.subject);
    assert!(m.body.contains("Passkey") && m.body.contains("48 Stunden"));
    assert!(!m.body.contains("Passwort festlegen"));
    let link = m
        .body
        .lines()
        .find(|l| l.contains("/admin/setup?token="))
        .unwrap()
        .trim()
        .to_string();
    assert!(link.starts_with(PUBLIC));
    let token = link.split("token=").nth(1).unwrap();
    let l = e.get(Some(&w), "/admin/api/users").await.json();
    let p = l["benutzer"]
        .as_array()
        .unwrap()
        .iter()
        .find(|b| b["id"] == id)
        .unwrap()
        .clone();
    assert_eq!(p["eingerichtet"], false, "Einladung offen");

    let r = e
        .get(None, &format!("/admin/api/setup?token={token}"))
        .await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(r.json()["name"], "Pflege");
    assert_eq!(
        e.get(None, "/admin/api/setup?token=falsch").await.status,
        StatusCode::NOT_FOUND
    );
    // Options only with a valid link.
    let o = e
        .post(None, "/admin/api/setup/options", json!({"token": "falsch"}))
        .await;
    assert_eq!(o.status, StatusCode::NOT_FOUND);
    let o = e
        .post(None, "/admin/api/setup/options", json!({"token": token}))
        .await;
    assert_eq!(o.status, StatusCode::OK, "{}", o.body);
    let o = o.json();
    assert_eq!(o["rp"]["id"], "news.example.test");
    assert_eq!(o["user"]["name"], "pflege@example.test");
    assert_eq!(o["authenticatorSelection"]["residentKey"], "required");
    let mut g = Geraet::neu(PUBLIC);
    let c = g.erzeugen(&o);
    let r = e
        .post(
            None,
            "/admin/api/setup",
            json!({"token": token, "name": "Büro-PC", "credential": c}),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    assert!(r.headers.get("set-cookie").is_some(), "gleich angemeldet");
    assert_eq!(r.json()["benutzer"]["eingerichtet"], true);
    // Setting up is at the same time the first login with this passkey: the list in the account shows it,
    // matching „Letzte Anmeldung“ under people.
    let c = r.headers["set-cookie"].to_str().unwrap().to_string();
    let paula = Wer {
        token: c
            .split(';')
            .next()
            .unwrap()
            .split('=')
            .nth(1)
            .unwrap()
            .into(),
        csrf: r.json()["csrf"].as_str().unwrap().into(),
    };
    let l = e
        .get(Some(&paula), "/admin/api/account/passkeys")
        .await
        .json();
    assert!(
        l["passkeys"][0]["zuletzt"].is_string(),
        "zuletzt benutzt fehlt: {l}"
    );
    // The link is used up.
    let r = e
        .post(
            None,
            "/admin/api/setup",
            json!({"token": token, "name": "nochmal", "credential": c}),
        )
        .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND, "{}", r.body);
    // Log in with the new passkey.
    let r = e.anmelden(&mut g).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    assert_eq!(r.json()["benutzer"]["id"], id);

    // New link from the administrator (device lost).
    let r = e
        .post(Some(&w), &format!("/admin/api/users/{id}/link"), json!({}))
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    let m = e.sent().await;
    assert!(
        m.iter()
            .filter(|m| m.to == "pflege@example.test")
            .any(|m| m.body.contains("/admin/setup?token=")
                && m.subject.contains("Neuer Zugangslink"))
    );

    let r = e
        .post(Some(&w), &format!("/admin/api/users/{id}/block"), json!({}))
        .await;
    assert_eq!(r.status, StatusCode::OK);
    assert!(!benutzer::aktiv(&e.st, id).await.unwrap());
    let l = e.get(Some(&w), "/admin/api/users").await.json();
    let p = l["benutzer"]
        .as_array()
        .unwrap()
        .iter()
        .find(|b| b["id"] == id)
        .unwrap()
        .clone();
    assert_eq!(p["gesperrt"], true);
    assert!(
        l["roles"]
            .as_array()
            .unwrap()
            .iter()
            .any(|g| g == "Adresspflege")
    );
    let log = e.get(Some(&w), "/admin/api/audit-log").await.json();
    assert!(
        log["entries"]
            .as_array()
            .unwrap()
            .iter()
            .any(|z| z["action"] == "benutzer.sperren")
    );
}

#[tokio::test]
async fn kein_passkey_zur_hand_antwortet_immer_gleich() {
    let e = env().await;
    e.verwalter().await;
    let a = e
        .post(
            None,
            "/admin/api/request-link",
            json!({"email": "chef@example.test"}),
        )
        .await;
    let b = e
        .post(
            None,
            "/admin/api/request-link",
            json!({"email": "wer@example.test"}),
        )
        .await;
    assert_eq!(a.status, StatusCode::OK);
    assert_eq!((a.status, a.body), (b.status, b.body));
    let m = e.sent().await;
    assert_eq!(m.len(), 1);
    assert_eq!(m[0].to, "chef@example.test");
    assert!(m[0].body.contains("60 Minuten"));
    assert!(m[0].body.contains("/admin/setup?token="));
    // The old password routes no longer exist.
    for p in ["/admin/api/passwort-vergessen", "/admin/api/password"] {
        let r = e.post(None, p, json!({"email": "chef@example.test"})).await;
        assert!(
            r.status == StatusCode::NOT_FOUND || r.status == StatusCode::METHOD_NOT_ALLOWED,
            "{p}: {}",
            r.status
        );
    }
}

#[tokio::test]
async fn eigene_passkeys_anlegen_umbenennen_letzter_bleibt() {
    let e = env().await;
    let (id, w, mut g) = e.verwalter_mit_geraet().await;
    // Without a session nothing.
    assert_eq!(
        e.get(None, "/admin/api/account/passkeys").await.status,
        StatusCode::UNAUTHORIZED
    );
    let l = e.get(Some(&w), "/admin/api/account/passkeys").await.json();
    let erster = l["passkeys"][0]["id"].as_u64().unwrap();
    assert_eq!(l["passkeys"].as_array().unwrap().len(), 1);
    // The last one cannot be removed.
    let r = e
        .post(
            Some(&w),
            &format!("/admin/api/account/passkeys/{erster}/remove"),
            json!({}),
        )
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{}", r.body);
    assert!(
        r.json()["fehler"]
            .as_str()
            .unwrap()
            .contains("letzter Passkey")
    );
    // Second passkey.
    let o = e
        .post(Some(&w), "/admin/api/account/passkeys/options", json!({}))
        .await;
    assert_eq!(o.status, StatusCode::OK, "{}", o.body);
    let mut handy = Geraet::neu(PUBLIC);
    let c = handy.erzeugen(&o.json());
    let r = e
        .post(
            Some(&w),
            "/admin/api/account/passkeys",
            json!({"name": "Handy", "credential": c}),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    let zweiter = r.json()["id"].as_u64().unwrap();
    // The same answer once more: challenge consumed.
    let r = e
        .post(
            Some(&w),
            "/admin/api/account/passkeys",
            json!({"name": "Handy", "credential": c}),
        )
        .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST, "{}", r.body);
    // Rename.
    let r = e
        .post(
            Some(&w),
            &format!("/admin/api/account/passkeys/{zweiter}/name"),
            json!({"name": "Handy privat"}),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    let r = e
        .post(
            Some(&w),
            &format!("/admin/api/account/passkeys/{zweiter}/name"),
            json!({"name": "x".repeat(65)}),
        )
        .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    let l = e.get(Some(&w), "/admin/api/account/passkeys").await.json();
    assert_eq!(l["passkeys"][1]["name"], "Handy privat");
    // Beide melden an.
    assert_eq!(e.anmelden(&mut handy).await.json()["benutzer"]["id"], id);
    assert_eq!(e.anmelden(&mut g).await.json()["benutzer"]["id"], id);
    // Without a CSRF token nothing is removed.
    let b = Request::builder()
        .method("POST")
        .uri(format!("/admin/api/account/passkeys/{erster}/remove"))
        .header("content-type", "application/json")
        .header("origin", PUBLIC)
        .header("cookie", format!("nl_verwaltung={}", w.token));
    assert_eq!(e.send(b, "{}".into()).await.status, StatusCode::FORBIDDEN);
    // Remove the first one: works, afterwards it no longer logs in.
    let r = e
        .post(
            Some(&w),
            &format!("/admin/api/account/passkeys/{erster}/remove"),
            json!({}),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    assert_eq!(e.anmelden(&mut g).await.status, StatusCode::UNAUTHORIZED);
    // Foreign passkeys are out of reach.
    let (_, andere) = e.mit_rechten("Andere", &["kontakte.lesen"]).await;
    let r = e
        .post(
            Some(&andere),
            &format!("/admin/api/account/passkeys/{zweiter}/remove"),
            json!({}),
        )
        .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
    let log = e.get(Some(&w), "/admin/api/audit-log").await.json();
    for a in ["passkey.anlegen", "passkey.umbenennen", "passkey.entfernen"] {
        assert!(
            log["entries"]
                .as_array()
                .unwrap()
                .iter()
                .any(|z| z["action"] == a),
            "{a}"
        );
    }
}

#[tokio::test]
async fn empfaenger_anlegen_schickt_bestaetigung_und_bleibt_unbestaetigt() {
    let e = env().await;
    let (_, w) = e.verwalter().await;
    let r = e
        .post(
            Some(&w),
            "/admin/api/recipients",
            json!({"email": "neu@example.test"}),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    let c = e.st.contact_by_email("neu@example.test").await.unwrap();
    assert_eq!(c.status, "pending");
    assert_eq!(c.source, "mitarbeiter");
    let m = e.sent().await;
    assert!(
        m.iter()
            .any(|m| m.to == "neu@example.test" && m.subject.starts_with("Bitte bestätigen"))
    );
    let r = e
        .post(
            Some(&w),
            "/admin/api/recipients",
            json!({"email": "kein-at"}),
        )
        .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    let log = e.get(Some(&w), "/admin/api/audit-log").await.json();
    assert!(
        log["entries"]
            .as_array()
            .unwrap()
            .iter()
            .any(|z| z["action"] == "kontakt.anlegen")
    );
}

/// Enter a new address (concept: counts as a new address, the old one stays until the confirmation).
#[tokio::test]
async fn empfaenger_adresse_aendern_erst_nach_bestaetigung() {
    let e = env().await;
    let (_, w) = e.verwalter().await;
    let id = e.kontakt("alt@example.test").await;
    e.kontakt("belegt@example.test").await;
    let token = |m: &Mail| {
        let s = m.body.split("token=").nth(1).unwrap();
        s.split_whitespace().next().unwrap().to_string()
    };
    let uri = format!("/admin/api/recipients/{id}/address");
    let einzeln = format!("/admin/api/recipients/{id}");
    let aendern = |email: &str| e.post(Some(&w), &uri, json!({"email": email}));

    // Unconfirmed: the address was never valid and is replaced at once, but stays unconfirmed.
    let r = aendern("tippfehler@example.test").await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    let m = e.sent().await.pop().unwrap();
    assert_eq!(m.to, "tippfehler@example.test");
    let c =
        e.st.contact_by_email("tippfehler@example.test")
            .await
            .unwrap();
    assert_eq!(
        (c.id, c.status.as_str(), c.source.as_str()),
        (id, "pending", "test")
    );
    let c = e.st.confirm(&token(&m), e.t(), "192.0.2.5").await.unwrap();
    assert_eq!(c.status, "subscribed");

    // A change is in the history with both addresses.
    let v = e.get(Some(&w), &einzeln).await.json()["verlauf"].to_string();
    assert!(
        v.contains("Adresse ersetzt: von alt@example.test auf tippfehler@example.test"),
        "{v}"
    );

    // The last delivery did not arrive: „unzustellbar“, the most common reason for a new address.
    let c =
        e.st.create_campaign("Betreff", "Text", None, e.t())
            .await
            .unwrap();
    sqlx::query("INSERT INTO deliveries (campaign_id, contact_id, status, next_attempt_at) VALUES (?, ?, 'failed', ?)")
        .bind(c)
        .bind(id)
        .bind(e.t().naive_utc())
        .execute(e.st.pool())
        .await
        .unwrap();
    assert_eq!(
        e.get(Some(&w), &einzeln).await.json()["kontakt"]["unzustellbar"],
        true
    );
    *e.now.lock().unwrap() += Duration::minutes(1);
    let einwilligung = |k: &Value| {
        [
            "herkunft",
            "einwilligung_version",
            "angemeldet_am",
            "anmelde_ip",
            "bestaetigt_am",
            "bestaetigungs_ip",
        ]
        .map(|f| k["kontakt"][f].clone())
    };
    let vorher_nachweis = einwilligung(&e.get(Some(&w), &einzeln).await.json());

    // Subscribed: the old address stays valid until the new one is confirmed.
    let r = aendern("Neu@Example.test").await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    let m = e.sent().await.pop().unwrap();
    assert_eq!(m.to, "Neu@example.test");
    let k = e.get(Some(&w), &einzeln).await.json();
    assert_eq!(k["kontakt"]["email"], "tippfehler@example.test");
    assert_eq!(k["kontakt"]["status"], "subscribed");
    assert_eq!(k["kontakt"]["neue_adresse"], "Neu@example.test");
    assert_eq!(k["kontakt"]["neue_adresse_abgelaufen"], false);
    assert!(
        k["verlauf"]
            .to_string()
            .contains("neue Adresse eingetragen"),
        "{k}"
    );
    assert!(
        !k["verlauf"]
            .to_string()
            .contains("Neue Anmeldung angefragt"),
        "{k}"
    );
    e.st.bestaetigung(&token(&m), e.t()).await.unwrap();
    let c = e.st.confirm(&token(&m), e.t(), "192.0.2.5").await.unwrap();
    assert_eq!(
        (c.id, c.email.as_str(), c.status.as_str()),
        (id, "Neu@example.test", "subscribed")
    );
    let k = e.get(Some(&w), &einzeln).await.json();
    assert_eq!(k["kontakt"]["neue_adresse"], Value::Null);
    assert_eq!(
        k["kontakt"]["unzustellbar"], false,
        "gilt für die alte Adresse: {k}"
    );
    // The original signup stays, the change names both addresses.
    assert_eq!(einwilligung(&k), vorher_nachweis, "{k}");
    let v = k["verlauf"].to_string();
    assert!(
        v.contains("Neue Adresse bestätigt: von tippfehler@example.test auf Neu@example.test"),
        "{v}"
    );
    assert!(v.contains("192.0.2.5"), "{v}");

    // Refused, without a change and without a mail.
    let vorher = e.sent().await.len();
    for (email, status) in [
        ("kein-at", StatusCode::UNPROCESSABLE_ENTITY),
        ("neu@example.test", StatusCode::CONFLICT),
        ("belegt@example.test", StatusCode::CONFLICT),
    ] {
        let r = aendern(email).await;
        assert_eq!(r.status, status, "{email}: {}", r.body);
        assert_eq!(r.json()["feld"], "email", "{}", r.body);
    }
    assert_eq!(e.sent().await.len(), vorher);

    // Discard: enter the previous address, the link is then no longer valid.
    aendern("vertan@example.test").await;
    let m = e.sent().await.pop().unwrap();
    sqlx::query("UPDATE contacts SET confirm_expires_at = '2000-01-01' WHERE id = ?")
        .bind(id)
        .execute(e.st.pool())
        .await
        .unwrap();
    let k = e.get(Some(&w), &einzeln).await.json();
    assert_eq!(k["kontakt"]["neue_adresse_abgelaufen"], true, "{k}");
    // The same action shortly after sending counts as a double click (3 s); this here is a new decision.
    let mut r = aendern("Neu@example.test").await;
    for _ in 0..100 {
        if r.json()["ergebnis"] != "schon_gesendet" {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        r = aendern("Neu@example.test").await;
    }
    assert_eq!(r.json()["ergebnis"], "verworfen", "{}", r.body);
    assert!(e.st.confirm(&token(&m), e.t(), "192.0.2.5").await.is_err());

    // Taken elsewhere in the meantime: the link is not valid, nothing changes.
    aendern("spaeter@example.test").await;
    let m = e.sent().await.pop().unwrap();
    e.kontakt("spaeter@example.test").await;
    let err =
        e.st.confirm(&token(&m), e.t(), "192.0.2.5")
            .await
            .unwrap_err();
    assert!(
        matches!(err, newsletter::store::StoreError::NotFound),
        "{err}"
    );

    // Unsubscribing discards the open change; unsubscribed people get no new address.
    aendern("nie@example.test").await;
    let m = e.sent().await.pop().unwrap();
    e.post(
        Some(&w),
        &format!("/admin/api/recipients/{id}/unsubscribe"),
        json!({}),
    )
    .await;
    assert!(e.st.confirm(&token(&m), e.t(), "192.0.2.5").await.is_err());
    let k = e.get(Some(&w), &einzeln).await.json();
    assert_eq!(k["kontakt"]["neue_adresse"], Value::Null);
    let r = aendern("doch@example.test").await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{}", r.body);

    let log = e.get(Some(&w), "/admin/api/audit-log").await.json();
    assert!(log.to_string().contains("kontakt.aendern"));
    assert!(!log.to_string().contains("vertan@"));
}

#[tokio::test]
async fn empfaenger_suche_filter_einzelansicht_export() {
    let e = env().await;
    let (_, w) = e.verwalter().await;
    let a = e.kontakt("anna@example.test").await;
    e.kontakt("bert@example.test").await;
    e.post(
        Some(&w),
        &format!("/admin/api/recipients/{a}/unsubscribe"),
        json!({}),
    )
    .await;
    let l = e
        .get(Some(&w), "/admin/api/recipients?status=abgemeldet")
        .await
        .json();
    let liste = l["empfaenger"].as_array().unwrap();
    assert_eq!(liste.len(), 1);
    assert_eq!(liste[0]["email"], "anna@example.test");
    assert_eq!(l["gesamt"], 1);
    let l = e
        .get(Some(&w), "/admin/api/recipients?suche=BERT")
        .await
        .json();
    assert_eq!(l["empfaenger"].as_array().unwrap().len(), 1);
    let l = e
        .get(Some(&w), "/admin/api/recipients?status=unbestaetigt")
        .await
        .json();
    assert_eq!(l["empfaenger"][0]["email"], "bert@example.test");
    let d = e
        .get(Some(&w), &format!("/admin/api/recipients/{a}"))
        .await
        .json();
    assert_eq!(d["kontakt"]["status"], "unsubscribed");
    let arten: Vec<_> = d["verlauf"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v["art"].as_str().unwrap().to_string())
        .collect();
    assert!(arten.contains(&"anmeldung".to_string()), "{arten:?}");
    assert!(arten.contains(&"abmeldung".to_string()), "{arten:?}");
    // Origin everywhere as the same plain words, in the history too.
    sqlx::query("UPDATE contacts SET source = 'website'")
        .execute(e.st.pool())
        .await
        .unwrap();
    let d = e
        .get(Some(&w), &format!("/admin/api/recipients/{a}"))
        .await
        .json();
    assert_eq!(d["kontakt"]["herkunft_text"], "Anmeldeseite");
    let text = d["verlauf"].to_string();
    assert!(
        text.contains("Anmeldeseite") && !text.contains("website"),
        "{text}"
    );
    let l = e.get(Some(&w), "/admin/api/recipients").await.json();
    assert_eq!(l["empfaenger"][0]["herkunft_text"], "Anmeldeseite");
    let csv = e
        .get(Some(&w), "/admin/api/recipients.csv?status=alle")
        .await;
    assert_eq!(csv.status, StatusCode::OK);
    assert!(
        csv.headers["content-type"]
            .to_str()
            .unwrap()
            .starts_with("text/csv")
    );
    assert!(
        csv.headers["content-disposition"]
            .to_str()
            .unwrap()
            .contains("attachment")
    );
    assert!(csv.body.starts_with("email;status;"), "{}", csv.body);
    assert_eq!(csv.body.lines().count(), 3);
    assert_eq!(
        e.get(Some(&w), "/admin/api/recipients/999999").await.status,
        StatusCode::NOT_FOUND
    );
}

#[tokio::test]
async fn versand_entwurf_test_an_mich_freigabe_mit_code_bericht() {
    let e = env().await;
    let (_, w) = e.verwalter().await;
    let k = e.kontakt("leser@example.test").await;
    sqlx::query("UPDATE contacts SET status = 'subscribed', confirmed_at = signup_at WHERE id = ?")
        .bind(k)
        .execute(e.st.pool())
        .await
        .unwrap();
    let r = e
        .post(
            Some(&w),
            "/admin/api/campaigns",
            json!({"betreff": "Neuigkeiten", "text": "Hallo"}),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    let id = r.json()["id"].as_u64().unwrap();
    let r = e
        .post(
            Some(&w),
            &format!("/admin/api/campaigns/{id}"),
            json!({"betreff": "Neuigkeiten im Dezember", "text": "Hallo zusammen"}),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    // No release without a test.
    let r = e
        .post(
            Some(&w),
            &format!("/admin/api/campaigns/{id}/release"),
            json!({"code": "000000"}),
        )
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{}", r.body);
    // The test mail goes to one's own address, not to a given one.
    let r = e
        .post(
            Some(&w),
            &format!("/admin/api/campaigns/{id}/test"),
            json!({"adresse": "fremd@example.test"}),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    let m = e.sent().await;
    assert_eq!(m.len(), 1);
    assert_eq!(m[0].to, "chef@example.test");
    let code = m[0]
        .body
        .split_whitespace()
        .find(|t| t.len() == 6 && t.chars().all(|c| c.is_ascii_digit()))
        .unwrap_or_else(|| panic!("kein Code in {}", m[0].body))
        .to_string();
    let r = e
        .post(
            Some(&w),
            &format!("/admin/api/campaigns/{id}/release"),
            json!({"code": code}),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    let r = e
        .post(
            Some(&w),
            &format!("/admin/api/campaigns/{id}/pause"),
            json!({}),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    let d = e
        .get(Some(&w), &format!("/admin/api/campaigns/{id}"))
        .await
        .json();
    assert_eq!(d["versand"]["status"], "paused");
    assert_eq!(d["versand"]["betreff"], "Neuigkeiten im Dezember");
    assert!(d["bericht"]["total"].is_number());
    let l = e.get(Some(&w), "/admin/api/campaigns").await.json();
    assert_eq!(l["versaende"][0]["id"], id);
    // The list „Versände“ shows per row the number of recipients, delivered and failed.
    assert_eq!(l["versaende"][0]["empfaenger"], 1, "{l}");
    assert!(l["versaende"][0]["zugestellt"].is_number(), "{l}");
    assert!(l["versaende"][0]["gescheitert"].is_number(), "{l}");
    // Paused: the list says how many are still open.
    assert_eq!(l["versaende"][0]["offen"], 1, "{l}");
    let log = e.get(Some(&w), "/admin/api/audit-log").await.json();
    let z = log["entries"].as_array().unwrap();
    let released = z
        .iter()
        .find(|z| z["action"] == "versand.freigeben")
        .unwrap();
    // Exactly one recipient: singular, not "1 Sendungen".
    assert!(released.to_string().contains("1 Sendung\""), "{released}");
    assert!(z.iter().any(|z| z["action"] == "versand.anhalten"));
}

#[tokio::test]
async fn uebersicht_und_einstellungen_ohne_secrets() {
    let e = env().await;
    let (_, w) = e.verwalter().await;
    e.kontakt("anna@example.test").await;
    let u = e.get(Some(&w), "/admin/api/overview").await.json();
    assert_eq!(u["unbestaetigt"], 1);
    assert_eq!(u["angemeldet"], 0);
    assert!(u["warnungen"].is_array());
    // The empty start page says „Noch kein Newsletter verschickt.“ as long as there is no draft.
    assert_eq!(u["hat_entwurf"], false, "{u}");
    e.st.create_campaign("Betreff", "Text", None, e.t())
        .await
        .unwrap();
    let u = e.get(Some(&w), "/admin/api/overview").await.json();
    assert_eq!(u["hat_entwurf"], true, "{u}");
    let s = e.get(Some(&w), "/admin/api/settings").await;
    let j = s.json();
    assert_eq!(j["absender"], "Beispielpraxis");
    // Sending limits are per mail server (page „Mailserver“), no longer under the settings.
    assert!(j.get("grenzen").is_none(), "{j}");
    assert_eq!(j["texte"]["thema"], "");
    for verboten in ["passw", "smtp", "mysql", "database"] {
        assert!(
            !s.body.to_lowercase().contains(verboten),
            "{verboten} in {}",
            s.body
        );
    }
}

/// The overview offers to write on where the person left off: the draft changed last, never a released one, and
/// only to somebody who may read drafts.
#[tokio::test]
async fn overview_names_the_started_draft() {
    let e = env().await;
    let (_, w) = e.verwalter().await;
    let u = e.get(Some(&w), "/admin/api/overview").await.json();
    assert_eq!(u["open_draft"], Value::Null, "{u}");
    let older =
        e.st.create_campaign("Sprechzeiten", "Text", None, e.t() - Duration::days(9))
            .await
            .unwrap();
    let newer =
        e.st.create_campaign("Urlaub", "Text", None, e.t() - Duration::days(2))
            .await
            .unwrap();
    let u = e.get(Some(&w), "/admin/api/overview").await.json();
    assert_eq!(u["open_draft"]["id"], newer, "{u}");
    assert_eq!(u["open_draft"]["subject"], "Urlaub", "{u}");
    sqlx::query("UPDATE campaigns SET edited_at = ? WHERE id = ?")
        .bind((e.t() - Duration::hours(1)).naive_utc())
        .bind(older)
        .execute(e.st.pool())
        .await
        .unwrap();
    let u = e.get(Some(&w), "/admin/api/overview").await.json();
    assert_eq!(u["open_draft"]["id"], older, "{u}");
    assert!(u["open_draft"]["saved_at"].is_string(), "{u}");
    let (_, reader) = e.mit_rechten("Adressen", &["kontakte.lesen"]).await;
    let u = e.get(Some(&reader), "/admin/api/overview").await.json();
    assert_eq!(u["open_draft"], Value::Null, "{u}");
    sqlx::query("UPDATE campaigns SET status = 'done', approved_at = ? WHERE id = ?")
        .bind(e.t().naive_utc())
        .bind(older)
        .execute(e.st.pool())
        .await
        .unwrap();
    let u = e.get(Some(&w), "/admin/api/overview").await.json();
    assert_eq!(u["open_draft"]["id"], newer, "{u}");
}

/// A planned send is not the last one: the card keeps naming what really went out and carries the planned one apart.
#[tokio::test]
async fn overview_names_the_planned_send_apart_from_the_last_one() {
    let e = env().await;
    let (_, w) = e.verwalter().await;
    let approve =
        |id: u64, approved: DateTime<Utc>, scheduled: Option<DateTime<Utc>>, status: &str| {
            let (pool, status) = (e.st.pool().clone(), status.to_string());
            async move {
                sqlx::query(
                "UPDATE campaigns SET status = ?, approved_at = ?, scheduled_at = ? WHERE id = ?",
            )
            .bind(status)
            .bind(approved.naive_utc())
            .bind(scheduled.map(|t| t.naive_utc()))
            .bind(id)
            .execute(&pool)
            .await
            .unwrap();
            }
        };
    let planned =
        e.st.create_campaign("Geplant", "Text", None, e.t())
            .await
            .unwrap();
    approve(planned, e.t(), Some(e.t() + Duration::days(12)), "approved").await;
    let u = e.get(Some(&w), "/admin/api/overview").await.json();
    assert_eq!(u["letzter_versand"], Value::Null, "{u}");
    assert_eq!(u["next_send"]["id"], planned, "{u}");
    assert_eq!(u["next_send"]["betreff"], "Geplant", "{u}");
    assert!(
        u["next_send"]["zustand"]
            .as_str()
            .unwrap()
            .starts_with("geplant für "),
        "{u}"
    );
    let sent =
        e.st.create_campaign("Verschickt", "Text", None, e.t())
            .await
            .unwrap();
    approve(sent, e.t() - Duration::days(3), None, "done").await;
    let u = e.get(Some(&w), "/admin/api/overview").await.json();
    assert_eq!(u["letzter_versand"]["id"], sent, "{u}");
    assert_eq!(u["next_send"]["id"], planned, "{u}");
}

/// An image that still exists is named in the log, not reported as deleted.
#[tokio::test]
async fn audit_log_names_an_existing_image() {
    let e = env().await;
    let (_, w) = e.verwalter().await;
    let png = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==";
    let r = e
        .post(
            Some(&w),
            "/admin/api/media",
            json!({"filename": "sommerfest.png", "data": png}),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    let id: u64 = sqlx::query_scalar("SELECT id FROM media")
        .fetch_one(e.st.pool())
        .await
        .unwrap();
    let label = newsletter::audit::object_label(&e.st, "media", id)
        .await
        .unwrap();
    assert!(label.starts_with("Bild „sommerfest"), "{label}");
    let log = e.get(Some(&w), "/admin/api/audit-log").await.body;
    assert!(!log.contains("Bild (gelöscht)"), "{log}");
}

#[tokio::test]
async fn uebersicht_einzahl_bei_genau_einem_unzustellbaren() {
    let e = env().await;
    let (_, w) = e.verwalter().await;
    let id = e.kontakt("anna@example.test").await;
    sqlx::query("UPDATE contacts SET status = 'subscribed' WHERE id = ?")
        .bind(id)
        .execute(e.st.pool())
        .await
        .unwrap();
    let c =
        e.st.create_campaign("Betreff", "Text", None, e.t())
            .await
            .unwrap();
    sqlx::query("INSERT INTO deliveries (campaign_id, contact_id, status, next_attempt_at) VALUES (?, ?, 'failed', ?)")
        .bind(c)
        .bind(id)
        .bind(e.t().naive_utc())
        .execute(e.st.pool())
        .await
        .unwrap();
    sqlx::query("UPDATE campaigns SET status = 'done', approved_at = ? WHERE id = ?")
        .bind(e.t().naive_utc())
        .bind(c)
        .execute(e.st.pool())
        .await
        .unwrap();
    let u = e.get(Some(&w), "/admin/api/overview").await.json();
    let warnung = |art: &str| {
        u["warnungen"]
            .as_array()
            .unwrap()
            .iter()
            .find(|x| x["art"] == art)
            .unwrap_or_else(|| panic!("{art} fehlt: {u}"))["text"]
            .clone()
    };
    assert_eq!(
        warnung("unzustellbar"),
        "1 Empfänger ist zurzeit nicht erreichbar."
    );
    assert_eq!(
        warnung("fehlschlaege"),
        "1 Sendung von „Betreff“ ist endgültig gescheitert."
    );
}

#[tokio::test]
async fn import_probelauf_speichert_nichts() {
    let e = env().await;
    let (_, w) = e.verwalter().await;
    let csv = std::fs::read_to_string("tests/fixtures/mailchimp/angemeldet.csv").unwrap();
    let body = json!({"dateien": [{"art": "angemeldet", "name": "angemeldet.csv", "inhalt": csv}], "zeitzone": "Europe/Berlin"});
    let r = e.post(Some(&w), "/admin/api/import", body.clone()).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    assert_eq!(r.json()["gespeichert"], false);
    let n: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM contacts")
        .fetch_one(e.st.pool())
        .await
        .unwrap();
    assert_eq!(n, 0);
    let mut b = body;
    b["ausfuehren"] = json!(true);
    let r = e.post(Some(&w), "/admin/api/import", b).await;
    assert_eq!(r.json()["gespeichert"], true, "{}", r.body);
    let n: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM contacts")
        .fetch_one(e.st.pool())
        .await
        .unwrap();
    assert!(n > 0);
}

#[tokio::test]
async fn oberflaeche_unter_verwaltung() {
    let e = env().await;
    for p in ["/admin", "/admin/recipients", "/admin/setup"] {
        let r = e.get(None, p).await;
        assert_eq!(r.status, StatusCode::OK, "{p}");
        assert!(r.body.contains("<div id=\"app\">"), "{p}");
        assert!(
            r.headers["content-security-policy"]
                .to_str()
                .unwrap()
                .contains("default-src 'none'")
        );
    }
    assert_eq!(
        e.get(None, "/admin/api/gibtsnicht").await.status,
        StatusCode::NOT_FOUND
    );
    // Theme before the first paint: own script (no inline scripts allowed).
    let t = e.get(None, "/admin/theme.js").await;
    assert_eq!(t.status, StatusCode::OK);
    assert!(
        t.headers["content-type"]
            .to_str()
            .unwrap()
            .starts_with("text/javascript")
    );
    assert!(t.body.contains("classList.toggle('dark'"));
}

const FEHLGESCHLAGEN: &str =
    "Anmeldung fehlgeschlagen. Bitte Passkey prüfen oder einen Link per E-Mail anfordern.";

impl Env {
    /// Login with a valid passkey but a forged signature (counts as a failed attempt of this account).
    async fn falsch_anmelden(&self, g: &mut Geraet) -> Resp {
        let o = self
            .post(None, "/admin/api/passkey/options", json!({}))
            .await;
        assert_eq!(o.status, StatusCode::OK, "{}", o.body);
        let mut c = g.holen(&o.json());
        c["response"]["signature"] = json!("AAAA");
        self.post(None, "/admin/api/sign-in", json!({"credential": c}))
            .await
    }

    /// Login from a device with this browser identification; returns the new session.
    async fn anmelden_von(&self, g: &mut Geraet, user_agent: &str) -> Wer {
        let o = self
            .post(None, "/admin/api/passkey/options", json!({}))
            .await;
        let c = g.holen(&o.json());
        let b = Request::builder()
            .method("POST")
            .uri("/admin/api/sign-in")
            .header("content-type", "application/json")
            .header("origin", PUBLIC)
            .header("user-agent", user_agent);
        let r = self.send(b, json!({"credential": c}).to_string()).await;
        assert_eq!(r.status, StatusCode::OK, "{}", r.body);
        let cookie = r.headers.get("set-cookie").unwrap().to_str().unwrap();
        let token = cookie.split(';').next().unwrap().split('=').nth(1).unwrap();
        Wer {
            token: token.into(),
            csrf: r.json()["csrf"].as_str().unwrap().into(),
        }
    }

    /// Reconfirmation with the passkey.
    async fn bestaetigen(&self, w: &Wer, g: &mut Geraet) -> Resp {
        let o = self
            .post(Some(w), "/admin/api/confirmation/options", json!({}))
            .await;
        assert_eq!(o.status, StatusCode::OK, "{}", o.body);
        let c = g.holen(&o.json());
        self.post(Some(w), "/admin/api/confirmation", json!({"credential": c}))
            .await
    }

    fn vor(&self, d: Duration) {
        *self.now.lock().unwrap() += d;
    }
}

/// Design 24/25: always the same sentence; after 5 failed attempts the address is locked for 15 minutes, the answer
/// names the end; the link by e-mail works during the lockout too.
#[tokio::test]
async fn fuenf_fehlversuche_sperren_die_adresse_mit_uhrzeit() {
    let e = env().await;
    let (_, _, mut g) = e.verwalter_mit_geraet().await;
    for i in 0..4 {
        let r = e.falsch_anmelden(&mut g).await;
        assert_eq!(r.status, StatusCode::UNAUTHORIZED, "{i}: {}", r.body);
        assert_eq!(r.json()["fehler"], FEHLGESCHLAGEN);
    }
    let ende = (e.t() + Duration::minutes(15)).to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
    let r = e.falsch_anmelden(&mut g).await;
    assert_eq!(r.status, StatusCode::TOO_MANY_REQUESTS, "{}", r.body);
    assert_eq!(r.json()["gesperrt_bis"], json!(ende));
    // The right passkey does not get through either, already the options name the lockout.
    e.vor(Duration::minutes(5));
    let o = e.post(None, "/admin/api/passkey/options", json!({})).await;
    assert_eq!(o.status, StatusCode::TOO_MANY_REQUESTS, "{}", o.body);
    assert_eq!(o.json()["gesperrt_bis"], json!(ende));
    let r = e
        .post(None, "/admin/api/sign-in", json!({"credential": {}}))
        .await;
    assert_eq!(r.json()["gesperrt_bis"], json!(ende));
    // The way by e-mail stays open.
    let r = e
        .post(
            None,
            "/admin/api/request-link",
            json!({"email": "chef@example.test"}),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK);
    assert!(e.sent().await.iter().any(|m| m.to == "chef@example.test"));
    // After it has passed, login works again.
    e.vor(Duration::minutes(11));
    assert_eq!(e.anmelden(&mut g).await.status, StatusCode::OK);
}

#[tokio::test]
async fn anmelden_hoechstens_zehnmal_je_minute() {
    let e = env().await;
    let (_, _, mut g) = e.verwalter_mit_geraet().await;
    for _ in 0..10 {
        assert_eq!(e.anmelden(&mut g).await.status, StatusCode::OK);
    }
    let r = e
        .post(None, "/admin/api/sign-in", json!({"credential": {}}))
        .await;
    assert_eq!(r.status, StatusCode::TOO_MANY_REQUESTS, "{}", r.body);
    e.vor(Duration::minutes(2));
    assert_eq!(e.anmelden(&mut g).await.status, StatusCode::OK);
}

/// Emergency brake as at Fleet: 50 failed attempts in 24 hours lock the account for one hour; the administration
/// gets exactly one mail.
#[tokio::test]
async fn viele_fehlversuche_sperren_das_konto_und_melden_es_der_verwaltung() {
    let e = env().await;
    e.verwalter().await;
    let (_, mut g) = testgeraet::person(
        &e.st,
        &rp(PUBLIC),
        "opfer@example.test",
        "Olga Opfer",
        &["Adresspflege"],
        e.t(),
    )
    .await;
    for i in 0..50 {
        if i % 4 == 0 {
            // Stay below the threshold of the address lockout.
            e.vor(Duration::minutes(16));
        }
        e.falsch_anmelden(&mut g).await;
    }
    e.vor(Duration::minutes(16));
    let r = e.anmelden(&mut g).await;
    assert_eq!(r.status, StatusCode::TOO_MANY_REQUESTS, "{}", r.body);
    assert!(r.json()["gesperrt_bis"].is_string(), "{}", r.body);
    let m = e.sent().await;
    assert_eq!(m.len(), 1, "{m:?}");
    assert_eq!(m[0].to, "chef@example.test");
    assert!(m[0].subject.contains("gesperrt"), "{}", m[0].subject);
    assert!(m[0].body.contains("Olga Opfer"), "{}", m[0].body);
    e.vor(Duration::minutes(45));
    assert_eq!(e.anmelden(&mut g).await.status, StatusCode::OK);
}

const IPHONE: &str = "Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X) AppleWebKit/605.1.15";
const MAC: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15";

/// Design 28: view logged-in devices, log out one by one or everywhere but here.
#[tokio::test]
async fn angemeldete_geraete_ansehen_und_abmelden() {
    let e = env().await;
    let (chef, _, mut g) = e.verwalter_mit_geraet().await;
    // Only the two sessions of this test count.
    sqlx::query("DELETE FROM sessions WHERE user_id = ?")
        .bind(chef)
        .execute(e.st.pool())
        .await
        .unwrap();
    let mac = e.anmelden_von(&mut g, MAC).await;
    e.vor(Duration::minutes(1));
    let iphone = e.anmelden_von(&mut g, IPHONE).await;
    let l = e.get(Some(&iphone), "/admin/api/account/sessions").await;
    assert_eq!(l.status, StatusCode::OK, "{}", l.body);
    let l = l.json();
    let l = l["sitzungen"].as_array().unwrap();
    assert_eq!(l.len(), 2, "{l:?}");
    // One's own device is listed first.
    assert_eq!(l[0]["geraet"], "iPhone");
    assert_eq!(l[0]["aktuell"], true);
    assert_eq!(l[1]["geraet"], "Mac");
    assert_eq!(l[1]["aktuell"], false);
    assert!(l[1]["zuletzt"].is_string());
    let mac_id = l[1]["id"].as_u64().unwrap();
    // Nobody can log out foreign sessions.
    let (_, andere) = e.mit_rechten("Andere", &["kontakte.lesen"]).await;
    let r = e
        .post(
            Some(&andere),
            &format!("/admin/api/account/sessions/{mac_id}/sign-out"),
            json!({}),
        )
        .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND, "{}", r.body);
    let r = e
        .post(
            Some(&iphone),
            &format!("/admin/api/account/sessions/{mac_id}/sign-out"),
            json!({}),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    assert_eq!(
        e.get(Some(&mac), "/admin/api/session").await.status,
        StatusCode::UNAUTHORIZED
    );
    // Everywhere but here.
    let mac = e.anmelden_von(&mut g, MAC).await;
    let r = e
        .post(
            Some(&iphone),
            "/admin/api/account/sessions/sign-out-others",
            json!({}),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    assert_eq!(
        e.get(Some(&mac), "/admin/api/session").await.status,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        e.get(Some(&iphone), "/admin/api/session").await.status,
        StatusCode::OK
    );
    assert_eq!(
        e.get(Some(&andere), "/admin/api/session").await.status,
        StatusCode::OK
    );
}

/// Design 27: 5 minutes after the last passkey check sensitive changes demand a new
/// confirmation; without it nothing is saved.
#[tokio::test]
async fn sensible_aenderungen_verlangen_erneute_bestaetigung() {
    let e = env().await;
    let (chef, w, mut g) = e.verwalter_mit_geraet().await;
    // Installation switches and customers are superadmin only; they need the same confirmation.
    sqlx::query("UPDATE users SET superadmin = 1 WHERE id = ?")
        .bind(chef)
        .execute(e.st.pool())
        .await
        .unwrap();
    let gid = benutzer::roles(&e.st).await.unwrap()[0].id;
    let neue_gruppe = json!({"name": "Neu", "rechte": ["kontakte.lesen"]});
    // Freshly logged in counts as confirmed.
    let r = e.get(Some(&w), "/admin/api/confirmation").await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    e.vor(Duration::minutes(6));
    let sensibel: Vec<(&str, String)> = vec![
        ("POST", "/admin/api/users".into()),
        ("POST", format!("/admin/api/users/{chef}/link")),
        ("POST", format!("/admin/api/users/{chef}/block")),
        ("POST", format!("/admin/api/users/{chef}/unblock")),
        ("POST", format!("/admin/api/users/{chef}/roles")),
        ("POST", "/admin/api/roles".into()),
        ("POST", format!("/admin/api/roles/{gid}/rights")),
        ("POST", "/admin/api/mail-servers".into()),
        ("POST", "/admin/api/mail-servers/1".into()),
        ("POST", "/admin/api/mail-servers/1/delete".into()),
        ("POST", "/admin/api/mail-servers/1/bounces".into()),
        ("POST", "/admin/api/senders".into()),
        ("POST", "/admin/api/senders/1".into()),
        ("POST", "/admin/api/senders/1/delete".into()),
        ("POST", "/admin/api/senders/1/default".into()),
        ("POST", "/admin/api/senders/assignment".into()),
        ("POST", "/admin/api/settings".into()),
        ("POST", "/admin/api/installation".into()),
        ("POST", "/admin/api/branding".into()),
        ("POST", "/admin/api/customers".into()),
        ("POST", "/admin/api/customers/1".into()),
        (
            "POST",
            "/admin/api/form-templates/newsletter/publish".into(),
        ),
        ("POST", "/admin/api/form-templates/1/use-newsletter".into()),
        ("POST", "/admin/api/account/passkeys/options".into()),
        ("POST", "/admin/api/account/passkeys".into()),
        ("POST", "/admin/api/account/passkeys/1/remove".into()),
        ("POST", "/admin/api/account/address".into()),
        ("GET", "/admin/api/recipients.csv".into()),
    ];
    for (m, pfad) in &sensibel {
        let r = if *m == "GET" {
            e.get(Some(&w), pfad).await
        } else {
            e.post(Some(&w), pfad, neue_gruppe.clone()).await
        };
        assert_eq!(r.status, StatusCode::FORBIDDEN, "{m} {pfad}: {}", r.body);
        assert_eq!(r.json()["fehler"], "bestaetigung", "{m} {pfad}");
        assert!(
            r.json()["text"].as_str().unwrap().starts_with("Sie "),
            "{m} {pfad}: {}",
            r.body
        );
    }
    assert!(
        !benutzer::roles(&e.st)
            .await
            .unwrap()
            .iter()
            .any(|g| g.name == "Neu"),
        "nichts gespeichert"
    );
    let customers: Vec<String> = sqlx::query_scalar("SELECT name FROM mandanten")
        .fetch_all(e.st.pool())
        .await
        .unwrap();
    assert_eq!(customers, ["Standard"], "no customer created or renamed");
    // Everything else still works.
    assert_eq!(
        e.get(Some(&w), "/admin/api/overview").await.status,
        StatusCode::OK
    );

    // Another person's passkey does not count.
    let (_, mut fremd) = testgeraet::person(
        &e.st,
        &rp(PUBLIC),
        "fremd@example.test",
        "Fremd",
        &["Verwaltung"],
        e.t(),
    )
    .await;
    // 422, not 401: the session stays.
    let r = e.bestaetigen(&w, &mut fremd).await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.body);
    // A login challenge does not count as a confirmation.
    let o = e
        .post(None, "/admin/api/passkey/options", json!({}))
        .await
        .json();
    let c = g.holen(&o);
    let r = e
        .post(
            Some(&w),
            "/admin/api/confirmation",
            json!({"credential": c}),
        )
        .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.body);

    let r = e.bestaetigen(&w, &mut g).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    let r = e
        .post(Some(&w), "/admin/api/roles", neue_gruppe.clone())
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    // Valid for 5 minutes, then ask again.
    e.vor(Duration::minutes(4));
    assert_eq!(
        e.get(Some(&w), "/admin/api/recipients.csv").await.status,
        StatusCode::OK
    );
    e.vor(Duration::minutes(2));
    assert_eq!(
        e.get(Some(&w), "/admin/api/recipients.csv").await.status,
        StatusCode::FORBIDDEN
    );
}

/// My account: the name directly, the login address only after confirmation through the new address.
#[tokio::test]
async fn name_und_adresse_im_konto_aendern() {
    let e = env().await;
    let (chef, w) = e.verwalter().await;
    let r = e
        .post(
            Some(&w),
            "/admin/api/account/name",
            json!({"name": "  Anna Beispiel  "}),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    let s = e.get(Some(&w), "/admin/api/session").await.json();
    assert_eq!(s["benutzer"]["name"], "Anna Beispiel");
    let r = e
        .post(Some(&w), "/admin/api/account/name", json!({"name": " "}))
        .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.body);
    let r = e
        .post(
            Some(&w),
            "/admin/api/account/address",
            json!({"email": "kein-at"}),
        )
        .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.body);

    // An old setup link to the previous address.
    let (_, alter_link) = benutzer::link_anfordern(&e.st, "chef@example.test", "192.0.2.1", e.t())
        .await
        .unwrap()
        .unwrap();
    let r = e
        .post(
            Some(&w),
            "/admin/api/account/address",
            json!({"email": "anna@example.test"}),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    let m = e.sent().await;
    let m = m
        .iter()
        .find(|m| m.to == "anna@example.test")
        .expect("Mail");
    let token = m
        .body
        .split("/admin/address?token=")
        .nth(1)
        .expect("Link")
        .split_whitespace()
        .next()
        .unwrap()
        .to_string();
    let s = e.get(Some(&w), "/admin/api/session").await.json();
    assert_eq!(s["benutzer"]["email"], "chef@example.test", "noch die alte");

    // Viewing changes nothing (mail scanners open links).
    let r = e
        .get(None, &format!("/admin/api/address?token={token}"))
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    assert_eq!(r.json()["email"], "anna@example.test");
    let r = e
        .post(None, "/admin/api/address", json!({"token": token}))
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    assert_eq!(
        benutzer::benutzer(&e.st, chef).await.unwrap().email,
        "anna@example.test"
    );
    // The old address learns of it, its old link is no longer valid, the new one only once.
    assert!(
        e.sent()
            .await
            .iter()
            .any(|m| m.to == "chef@example.test" && m.body.contains("anna@example.test"))
    );
    assert!(
        benutzer::link_pruefen(&e.st, &alter_link, e.t())
            .await
            .is_err()
    );
    let r = e
        .post(None, "/admin/api/address", json!({"token": token}))
        .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND, "{}", r.body);
}

/// Design 26: the setup page names the sender and the remaining time of the link.
#[tokio::test]
async fn einrichtungslink_nennt_absender_und_restzeit() {
    let e = env().await;
    e.verwalter().await;
    let (_, token) = benutzer::link_anfordern(&e.st, "chef@example.test", "192.0.2.1", e.t())
        .await
        .unwrap()
        .unwrap();
    e.vor(Duration::minutes(2));
    let r = e
        .get(None, &format!("/admin/api/setup?token={token}"))
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    assert_eq!(r.json()["noch_minuten"], 58);
    assert!(!r.json()["absender"].as_str().unwrap().is_empty());
}

// ---------------------------------------------------------------- HTML preview of the mail (card FF6A109B)

const BEISPIEL_HTML: &str = "<!doctype html><html><head><title>x</title><style>h1{color:#0054a3}</style></head>\
    <body><h1>Einladung zum Sommerfest</h1><p>Wir freuen uns auf Sie.</p>\
    <img src=\"https://bilder.example.test/fest.jpg\" alt=\"Fest\">\
    <script>document.title='gelaufen'</script></body></html>";

/// The mail as it goes to a reader, only with the placeholder link instead of a real token.
fn erwartete_mail(c: &newsletter::versand::Campaign) -> Mail {
    let k = newsletter::store::Contact {
        id: 0,
        mandant_id: c.mandant_id,
        email: "vorschau@example.test".into(),
        status: store::STATUS_SUBSCRIBED.into(),
        source: String::new(),
        consent_text_version: None,
        signup_at: None,
        signup_ip: None,
        confirmed_at: None,
        confirm_ip: None,
        unsubscribed_at: None,
        confirm_expires_at: None,
        unsubscribe_token: Some("vorschau".into()),
    };
    newsletter::mailer::campaign_mail("Beispielpraxis", None, c, &k, PUBLIC, &Default::default())
}

#[tokio::test]
async fn vorschau_zeigt_die_mail_wie_sie_rausgeht_in_enger_sandbox() {
    let e = env().await;
    let (_, w) = e.verwalter().await;
    // A real reader with a token: their unsubscribe link must never be in the preview.
    let k = e.kontakt("leser@example.test").await;
    sqlx::query("UPDATE contacts SET status = 'subscribed', confirmed_at = signup_at, unsubscribe_token = 'GEHEIMER-TOKEN' WHERE id = ?")
        .bind(k)
        .execute(e.st.pool())
        .await
        .unwrap();
    let id = e
        .post(
            Some(&w),
            "/admin/api/campaigns",
            json!({"betreff": "Sommerfest", "text": "Hallo zusammen", "html": BEISPIEL_HTML}),
        )
        .await
        .json()["id"]
        .as_u64()
        .unwrap();
    let c = e.st.campaign(id).await.unwrap();
    let soll = erwartete_mail(&c);

    // Saved state: preview = sent mail (except for the placeholder link).
    let r = e
        .post(Some(&w), "/admin/api/campaigns/preview", json!({"id": id}))
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    let v = r.json();
    assert_eq!(v["betreff"], "Sommerfest");
    assert_eq!(v["text"], soll.body);
    assert_eq!(v["hat_html"], true);
    assert!(
        v["absender"]
            .as_str()
            .unwrap()
            .contains("newsletter@example.test"),
        "{v}"
    );
    let url = v["url"].as_str().unwrap().to_string();
    let seite = e.get(Some(&w), &url).await;
    assert_eq!(seite.status, StatusCode::OK, "{}", seite.body);
    assert_eq!(
        seite.body.replace("<base target=\"_blank\">", ""),
        soll.html.clone().unwrap()
    );
    assert!(seite.body.contains("Vom Newsletter abmelden"));
    assert!(!seite.body.contains("GEHEIMER-TOKEN"));
    assert!(!v.to_string().contains("GEHEIMER-TOKEN"));

    // Own, strict policy: sandbox, no script, only own styles and https images, no form.
    let csp = seite.headers["content-security-policy"].to_str().unwrap();
    for muss in [
        "default-src 'none'",
        "sandbox",
        // This installation is plain http: its own images load too, no other http origin.
        &format!("img-src https: {PUBLIC};"),
        "style-src 'unsafe-inline'",
        "form-action 'none'",
        "frame-ancestors 'self'",
    ] {
        assert!(csp.contains(muss), "{muss} fehlt in {csp}");
    }
    assert!(!csp.contains("script-src"), "{csp}");
    assert!(!csp.contains("allow-"), "{csp}");
    assert!(
        seite.headers["content-type"]
            .to_str()
            .unwrap()
            .starts_with("text/html")
    );
    assert_eq!(seite.headers["cache-control"], "no-store");
    assert_eq!(seite.headers["x-content-type-options"], "nosniff");

    // Unsaved state: what was sent is in the preview, the database stays unchanged.
    let r = e
        .post(
            Some(&w),
            "/admin/api/campaigns/preview",
            json!({"id": id, "betreff": "Neu", "text": "Neuer Text", "html": "<p>Neu im Entwurf</p>"}),
        )
        .await
        .json();
    assert_eq!(r["betreff"], "Neu");
    assert!(r["text"].as_str().unwrap().starts_with("Neuer Text"));
    let seite = e.get(Some(&w), r["url"].as_str().unwrap()).await;
    assert!(seite.body.contains("Neu im Entwurf"), "{}", seite.body);
    assert!(seite.body.contains("Vom Newsletter abmelden"));
    assert_eq!(e.st.campaign(id).await.unwrap().subject, "Sommerfest");

    // New draft without an ID, text only: no HTML version, no document.
    let r = e
        .post(
            Some(&w),
            "/admin/api/campaigns/preview",
            json!({"betreff": "Nur Text", "text": "Nur Text hier"}),
        )
        .await
        .json();
    assert_eq!(r["hat_html"], false);
    assert!(r["url"].is_null());
    assert!(r["text"].as_str().unwrap().contains("Nur Text hier"));

    // After the release the preview shows the stored state, not the body.
    sqlx::query("UPDATE campaigns SET status = 'done' WHERE id = ?")
        .bind(id)
        .execute(e.st.pool())
        .await
        .unwrap();
    let r = e
        .post(
            Some(&w),
            "/admin/api/campaigns/preview",
            json!({"id": id, "betreff": "Untergeschoben", "text": "X", "html": "<p>X</p>"}),
        )
        .await
        .json();
    assert_eq!(r["betreff"], "Sommerfest");
    let seite = e.get(Some(&w), r["url"].as_str().unwrap()).await;
    assert!(seite.body.contains("Einladung zum Sommerfest"));

    // Nichts ging an Leser.
    assert!(e.sent().await.is_empty());
}

#[tokio::test]
async fn vorschau_braucht_sitzung_recht_und_gehoert_der_person() {
    let e = env().await;
    let (_, w) = e.verwalter().await;
    let id = e
        .post(
            Some(&w),
            "/admin/api/campaigns",
            json!({"betreff": "A", "text": "B", "html": "<p>Geheimer Entwurf</p>"}),
        )
        .await
        .json()["id"]
        .as_u64()
        .unwrap();
    let url = e
        .post(Some(&w), "/admin/api/campaigns/preview", json!({"id": id}))
        .await
        .json()["url"]
        .as_str()
        .unwrap()
        .to_string();
    // Without a session, with a foreign session, with an invented link: nothing.
    assert_eq!(e.get(None, &url).await.status, StatusCode::UNAUTHORIZED);
    let (_, fremd) = e.mit_rechten("Fremd", &["versand.lesen"]).await;
    let r = e.get(Some(&fremd), &url).await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
    assert!(!r.body.contains("Geheimer Entwurf"));
    assert_eq!(
        e.get(Some(&w), "/admin/preview/erfunden").await.status,
        StatusCode::NOT_FOUND
    );
    // Without the right „versand.lesen“ no link.
    let (_, ohne) = e.mit_rechten("OhneLesen", &["kontakte.lesen"]).await;
    let r = e
        .post(
            Some(&ohne),
            "/admin/api/campaigns/preview",
            json!({"id": id}),
        )
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    // Unknown send: 404.
    let r = e
        .post(
            Some(&w),
            "/admin/api/campaigns/preview",
            json!({"id": 999999}),
        )
        .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn vorschau_bleibt_bei_gleichem_inhalt_gleich_und_verdraengt_nur_eigene_alte() {
    let e = env().await;
    let (_, w) = e.verwalter().await;
    let (_, andere) = e.mit_rechten("Andere", &["versand.lesen"]).await;
    let vorschau = |sitzung: &Wer, html: String| {
        let sitzung = sitzung.clone();
        let e = &e;
        async move {
            let r = e
                .post(
                    Some(&sitzung),
                    "/admin/api/campaigns/preview",
                    json!({"betreff": "Sommerfest", "text": "Hallo", "html": html}),
                )
                .await;
            assert_eq!(r.status, StatusCode::OK, "{}", r.body);
            r.json()["url"].as_str().unwrap().to_string()
        }
    };

    // The same content requested several times (progress polling while a send runs): the same address,
    // the frame does not reload and takes up nothing extra.
    let erste = vorschau(&w, "<p>Eins</p>".into()).await;
    for _ in 0..30 {
        assert_eq!(vorschau(&w, "<p>Eins</p>".into()).await, erste);
    }
    let fremde = vorschau(&andere, "<p>Fremde Mail</p>".into()).await;

    // Many different states of one person (typing): never an error, the latest is valid, the oldest are dropped.
    let mut urls = vec![erste.clone()];
    for i in 0..60 {
        urls.push(vorschau(&w, format!("<p>Stand {i}</p>")).await);
    }
    let jüngste = urls.last().unwrap();
    assert_eq!(e.get(Some(&w), jüngste).await.status, StatusCode::OK);
    assert_eq!(e.get(Some(&w), &erste).await.status, StatusCode::NOT_FOUND);
    // Another person loses nothing through it.
    assert_eq!(e.get(Some(&andere), &fremde).await.status, StatusCode::OK);
}

// ------------------------------------------------------------- Confirmation question before every mail (card C7D02F07)
//
// Every action of the interface that triggers a mail asks back first: the first click (without the header
// `x-mail-bestaetigt`) gets `428` with recipient, subject, sender and validity and has no effect.
// Only „Ja, senden“ (with the header) executes; a double click still sends only one mail.

/// First click: `428`, details of the mail, and nothing is created or sent.
/// The block builder asks the server for the HTML: the same function the mail is built with, with the
/// customer's accent colour, one piece per block for the canvas and a message naming a broken block.
#[tokio::test]
async fn mail_blocks_render_like_the_mail() {
    let e = env().await;
    let (_, w) = e.verwalter().await;
    let blocks = json!([
        {"type": "heading", "text": "Sommerfest"},
        {"type": "button", "label": "Anmelden", "url": "https://example.test/fest"}
    ]);
    let r = e
        .post(
            Some(&w),
            "/admin/api/mail-blocks/render",
            json!({"blocks": blocks}),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    let v = r.json();
    let parsed = newsletter::mail_blocks::parse(&blocks.to_string()).unwrap();
    assert_eq!(
        v["html"],
        newsletter::mail_blocks::render_html(
            &parsed,
            &newsletter::mail_blocks::Context::new("#0054a3")
        )
    );
    assert_eq!(v["text"], newsletter::mail_blocks::render_text(&parsed));
    assert_eq!(v["parts"].as_array().unwrap().len(), 2);
    assert!(v["parts"][1].as_str().unwrap().contains(">Anmelden</a>"));
    assert!(v["error"].is_null(), "{v}");

    let r = e
        .post(
            Some(&w),
            "/admin/api/mail-blocks/render",
            json!({"blocks": [{"type": "divider"}, {"type": "button", "label": "x", "url": "javascript:alert(1)"}]}),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    let v = r.json();
    assert_eq!(v["error"]["index"], 1, "{v}");
    assert!(
        v["error"]["text"]
            .as_str()
            .unwrap()
            .starts_with("Baustein 2 (Knopf)")
    );
    // A broken link never reaches the canvas.
    assert!(
        !v["parts"][1].as_str().unwrap().contains("javascript:"),
        "{v}"
    );

    let r = e
        .post(
            Some(&w),
            "/admin/api/mail-blocks/render",
            json!({"blocks": [{"type": "video"}]}),
        )
        .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.body);
}

async fn mail_frage(e: &Env, w: &Wer, uri: &str, body: Value) -> Value {
    let r = e.post_roh(Some(w), uri, body).await;
    assert_eq!(r.status.as_u16(), 428, "{}: {}", uri, r.body);
    let j = r.json();
    assert_eq!(j["fehler"], "mail_bestaetigung", "{j}");
    assert!(
        e.sent().await.is_empty(),
        "{uri}: vor der Bestätigung ging eine Mail raus"
    );
    j["mail"].clone()
}

/// „Ja, senden“ twice at the same time (double click): both answers good, but only one mail.
async fn doppelt_senden(e: &Env, w: &Wer, uri: &str, body: Value) {
    let (a, b) = tokio::join!(
        e.post(Some(w), uri, body.clone()),
        e.post(Some(w), uri, body)
    );
    assert_eq!(a.status, StatusCode::OK, "{}", a.body);
    assert_eq!(b.status, StatusCode::OK, "{}", b.body);
}

#[tokio::test]
async fn einladen_fragt_erst_zurueck_und_schickt_nach_ja_genau_eine_mail() {
    let e = env().await;
    let (_, w) = e.verwalter().await;
    let body = json!({"email": "neu@example.test", "name": "Neu", "roles": ["Adresspflege"]});
    let m = mail_frage(&e, &w, "/admin/api/users", body.clone()).await;
    assert_eq!(m["an"], "neu@example.test");
    assert!(
        m["betreff"]
            .as_str()
            .unwrap()
            .contains("Zugang zur Newsletter-Verwaltung"),
        "{m}"
    );
    assert!(
        m["absender"]
            .as_str()
            .unwrap()
            .contains("newsletter@example.test"),
        "{m}"
    );
    assert_eq!(m["gueltig"], "48 Stunden");
    assert_eq!(m["knopf"], "Einladen und E-Mail senden");
    // Nothing created.
    let l = e.get(Some(&w), "/admin/api/users").await.json();
    assert!(
        !l["benutzer"]
            .as_array()
            .unwrap()
            .iter()
            .any(|b| b["email"] == "neu@example.test"),
        "{l}"
    );
    doppelt_senden(&e, &w, "/admin/api/users", body).await;
    let gesendet = e.sent().await;
    assert_eq!(gesendet.len(), 1, "{gesendet:?}");
    assert_eq!(gesendet[0].to, "neu@example.test");
    assert!(gesendet[0].body.contains("/admin/setup?token="));
    let l = e.get(Some(&w), "/admin/api/users").await.json();
    let n = l["benutzer"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|b| b["email"] == "neu@example.test")
        .count();
    assert_eq!(n, 1, "{l}");
}

/// The second „Ja“ click may also be read only when the first is already done. Then it sees the new
/// state and still must not report an error.
#[tokio::test]
async fn einladen_zweiter_klick_nach_dem_ersten_ist_kein_fehler() {
    let e = env().await;
    let (_, w) = e.verwalter().await;
    let body = json!({"email": "neu@example.test", "name": "Neu", "roles": ["Adresspflege"]});
    for _ in 0..2 {
        let r = e.post(Some(&w), "/admin/api/users", body.clone()).await;
        assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    }
    assert_eq!(e.sent().await.len(), 1);
}

#[tokio::test]
async fn link_schicken_fragt_erst_zurueck() {
    let e = env().await;
    let (_, w) = e.verwalter().await;
    let (id, _) = benutzer::anlegen(
        &e.st,
        "pflege@example.test",
        "Pflege",
        &["Adresspflege"],
        None,
        benutzer::link_ttl(),
        e.t(),
    )
    .await
    .unwrap();
    let uri = format!("/admin/api/users/{id}/link");
    let m = mail_frage(&e, &w, &uri, json!({})).await;
    assert_eq!(m["an"], "pflege@example.test");
    // Never set up: the invitation again, not a reset.
    assert!(
        m["betreff"].as_str().unwrap().contains("Ihr Zugang zur"),
        "{m}"
    );
    assert_eq!(m["gueltig"], "48 Stunden");
    doppelt_senden(&e, &w, &uri, json!({})).await;
    let gesendet = e.sent().await;
    assert_eq!(gesendet.len(), 1, "{gesendet:?}");
    assert_eq!(gesendet[0].to, "pflege@example.test");
}

#[tokio::test]
async fn anmelde_adresse_die_eigene_fragt_nicht_und_sagt_es_gleich() {
    let e = env().await;
    let (_, w) = e.verwalter().await;
    let r = e
        .post_roh(
            Some(&w),
            "/admin/api/account/address",
            json!({"email": "Chef@Example.test"}),
        )
        .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.body);
    assert!(r.body.contains("schon Ihre Adresse"), "{}", r.body);
    assert!(e.sent().await.is_empty());
}

#[tokio::test]
async fn anmelde_adresse_aendern_fragt_erst_zurueck() {
    let e = env().await;
    let (_, w) = e.verwalter().await;
    let body = json!({"email": "anna@example.test"});
    let m = mail_frage(&e, &w, "/admin/api/account/address", body.clone()).await;
    assert_eq!(m["an"], "anna@example.test");
    assert!(
        m["betreff"]
            .as_str()
            .unwrap()
            .contains("neue Anmelde-Adresse"),
        "{m}"
    );
    assert_eq!(m["gueltig"], "60 Minuten");
    // The later notice to the old address is in the confirmation question.
    assert!(
        m["hinweis"].as_str().unwrap().contains("chef@example.test"),
        "{m}"
    );
    doppelt_senden(&e, &w, "/admin/api/account/address", body).await;
    let gesendet = e.sent().await;
    assert_eq!(gesendet.len(), 1, "{gesendet:?}");
    assert_eq!(gesendet[0].to, "anna@example.test");
}

#[tokio::test]
async fn empfaenger_hinzufuegen_fragt_erst_zurueck() {
    let e = env().await;
    let (_, w) = e.verwalter().await;
    let body = json!({"email": "leser@example.test"});
    let m = mail_frage(&e, &w, "/admin/api/recipients", body.clone()).await;
    assert_eq!(m["an"], "leser@example.test");
    assert_eq!(
        m["betreff"],
        "Bitte bestätigen Sie Ihre Newsletter-Anmeldung"
    );
    assert!(
        e.st.contact_by_email("leser@example.test").await.is_err(),
        "nichts angelegt"
    );
    doppelt_senden(&e, &w, "/admin/api/recipients", body).await;
    let gesendet = e.sent().await;
    assert_eq!(gesendet.len(), 1, "{gesendet:?}");
    assert_eq!(gesendet[0].to, "leser@example.test");
}

#[tokio::test]
async fn empfaenger_adresse_aendern_fragt_erst_zurueck() {
    let e = env().await;
    let (_, w) = e.verwalter().await;
    let id = e.kontakt("alt@example.test").await;
    let uri = format!("/admin/api/recipients/{id}/address");
    let body = json!({"email": "neu@example.test"});
    let m = mail_frage(&e, &w, &uri, body.clone()).await;
    assert_eq!(m["an"], "neu@example.test");
    assert_eq!(
        m["betreff"],
        "Bitte bestätigen Sie Ihre Newsletter-Anmeldung"
    );
    assert_eq!(
        e.st.contact_by_email("alt@example.test").await.unwrap().id,
        id,
        "Adresse unverändert"
    );
    doppelt_senden(&e, &w, &uri, body).await;
    let gesendet = e.sent().await;
    assert_eq!(gesendet.len(), 1, "{gesendet:?}");
    assert_eq!(gesendet[0].to, "neu@example.test");
}

#[tokio::test]
async fn empfaenger_adresse_ersetzen_zweiter_klick_nach_dem_ersten_ist_kein_fehler() {
    let e = env().await;
    let (_, w) = e.verwalter().await;
    // Never confirmed: the first request replaces the address at once, the second already finds it there.
    let id = e.kontakt("tipp@example.test").await;
    let uri = format!("/admin/api/recipients/{id}/address");
    let body = json!({"email": "richtig@example.test"});
    for _ in 0..2 {
        let r = e.post(Some(&w), &uri, body.clone()).await;
        assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    }
    assert_eq!(e.sent().await.len(), 1);
}

#[tokio::test]
async fn test_mail_zum_newsletter_fragt_erst_zurueck() {
    let e = env().await;
    let (_, w) = e.verwalter().await;
    let r = e
        .post(
            Some(&w),
            "/admin/api/campaigns",
            json!({"betreff": "Neuigkeiten", "text": "Hallo"}),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    let id = r.json()["id"].as_u64().unwrap();
    let uri = format!("/admin/api/campaigns/{id}/test");
    let m = mail_frage(&e, &w, &uri, json!({})).await;
    assert_eq!(m["an"], "chef@example.test");
    assert_eq!(m["betreff"], "[Test] Neuigkeiten");
    doppelt_senden(&e, &w, &uri, json!({})).await;
    let gesendet = e.sent().await;
    assert_eq!(gesendet.len(), 1, "{gesendet:?}");
    assert_eq!(gesendet[0].to, "chef@example.test");
}

#[tokio::test]
async fn test_mail_des_mailservers_fragt_erst_zurueck() {
    let e = env().await;
    let (_, w) = e.verwalter().await;
    let ms =
        e.st.mailserver_standard(newsletter::mailserver::MANDANT)
            .await
            .unwrap()
            .unwrap();
    let uri = format!("/admin/api/mail-servers/{}/test", ms.id);
    let m = mail_frage(&e, &w, &uri, json!({})).await;
    assert_eq!(m["an"], "chef@example.test");
    assert!(
        m["betreff"].as_str().unwrap().starts_with("Test-Mail über"),
        "{m}"
    );
    // With „Ja“ the request goes through the confirmation question (whether the target is reachable, the E2E test
    // checks).
    let r = e.post(Some(&w), &uri, json!({})).await;
    assert_ne!(r.status.as_u16(), 428, "{}", r.body);
}

// ---------------------------------------------------------------- Ask back only when a mail really goes out
//
// Demand from the acceptance: the question must not announce a mail that does not come, and its text must fit
// the case. These tests never answer the question automatically (`post_roh`).

/// A subscribed recipient (confirmation passed) with an open address change.
async fn angemeldet_mit_offenem_wechsel(e: &Env, w: &Wer, alt: &str, neu: &str) -> u64 {
    let (tok, _) =
        e.st.signup(&SignupInput {
            email: alt.into(),
            source: "test".into(),
            consent_version: "2026-12".into(),
            ip: "192.0.2.9".into(),
            now: e.t(),
        })
        .await
        .unwrap()
        .unwrap();
    e.st.confirm(&tok, e.t(), "192.0.2.5").await.unwrap();
    let id = e.st.contact_by_email(alt).await.unwrap().id;
    let r = e
        .post(
            Some(w),
            &format!("/admin/api/recipients/{id}/address"),
            json!({"email": neu}),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    id
}

#[tokio::test]
async fn neue_adresse_verwerfen_geht_ohne_rueckfrage_und_ohne_mail() {
    let e = env().await;
    let (_, w) = e.verwalter().await;
    let id = angemeldet_mit_offenem_wechsel(&e, &w, "alt@example.test", "neu@example.test").await;
    let vorher = e.sent().await.len();
    let uri = format!("/admin/api/recipients/{id}/address");
    // Entering the previous address again = discard the open change; without header, without a question.
    let r = e
        .post_roh(Some(&w), &uri, json!({"email": "alt@example.test"}))
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    assert_eq!(r.json()["ergebnis"], "verworfen");
    let k = e
        .get(Some(&w), &format!("/admin/api/recipients/{id}"))
        .await
        .json();
    assert_eq!(k["kontakt"]["neue_adresse"], Value::Null, "{k}");
    assert_eq!(e.sent().await.len(), vorher, "es geht keine Mail raus");
    // Without an open change it is no mail and no question, but the server's message.
    let r = e
        .post_roh(Some(&w), &uri, json!({"email": "alt@example.test"}))
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{}", r.body);
    assert_eq!(e.sent().await.len(), vorher);
}

#[tokio::test]
async fn adresse_aendern_frage_nennt_den_wahren_fall() {
    let e = env().await;
    let (_, w) = e.verwalter().await;
    // Never confirmed: replaced at once, the newsletter went nowhere so far.
    let id = e.kontakt("tipp@example.test").await;
    let m = mail_frage(
        &e,
        &w,
        &format!("/admin/api/recipients/{id}/address"),
        json!({"email": "richtig@example.test"}),
    )
    .await;
    let h = m["hinweis"].as_str().unwrap();
    assert!(h.contains("tipp@example.test"), "{m}");
    assert!(h.contains("sofort ersetzt"), "{m}");
    assert!(!h.contains("weiter an die bisherige"), "{m}");
    // Subscribed: the old address keeps getting the newsletter until the confirmation.
    let (tok, _) =
        e.st.signup(&SignupInput {
            email: "alt@example.test".into(),
            source: "test".into(),
            consent_version: "2026-12".into(),
            ip: "192.0.2.9".into(),
            now: e.t(),
        })
        .await
        .unwrap()
        .unwrap();
    e.st.confirm(&tok, e.t(), "192.0.2.5").await.unwrap();
    let id = e.st.contact_by_email("alt@example.test").await.unwrap().id;
    let m = mail_frage(
        &e,
        &w,
        &format!("/admin/api/recipients/{id}/address"),
        json!({"email": "neu@example.test"}),
    )
    .await;
    let h = m["hinweis"].as_str().unwrap();
    assert!(h.contains("weiter an alt@example.test"), "{m}");
    assert!(!h.contains("sofort ersetzt"), "{m}");
}

#[tokio::test]
async fn empfaenger_hinzufuegen_frage_passt_zum_fall() {
    let e = env().await;
    let (_, w) = e.verwalter().await;
    // New address: the mail goes out; the hint does not contradict that.
    let m = mail_frage(
        &e,
        &w,
        "/admin/api/recipients",
        json!({"email": "neu@example.test"}),
    )
    .await;
    let h = m["hinweis"].as_str().unwrap_or_default();
    assert!(!h.contains("keine Mail"), "{m}");
    // Already entered, never confirmed, last mail longer ago: a new confirmation mail, and the question says so.
    e.kontakt("offen@example.test").await;
    *e.now.lock().unwrap() += Duration::minutes(16);
    let m = mail_frage(
        &e,
        &w,
        "/admin/api/recipients",
        json!({"email": "offen@example.test"}),
    )
    .await;
    assert!(
        m["hinweis"].as_str().unwrap().contains("noch unbestätigt"),
        "{m}"
    );
    // Already confirmed: no mail, so no question either.
    let (tok, _) =
        e.st.signup(&SignupInput {
            email: "da@example.test".into(),
            source: "test".into(),
            consent_version: "2026-12".into(),
            ip: "192.0.2.9".into(),
            now: e.t(),
        })
        .await
        .unwrap()
        .unwrap();
    e.st.confirm(&tok, e.t(), "192.0.2.5").await.unwrap();
    let vorher = e.sent().await.len();
    let r = e
        .post_roh(
            Some(&w),
            "/admin/api/recipients",
            json!({"email": "da@example.test"}),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    assert_eq!(r.json()["bestaetigung_gesendet"], false);
    assert_eq!(e.sent().await.len(), vorher, "keine Mail");
}

/// A recipient with the state `status` whose last confirmation mail is more than 15 minutes ago.
async fn kontakt_mit_status(e: &Env, email: &str, status: &str) {
    let id = e.kontakt(email).await;
    sqlx::query("UPDATE contacts SET status = ? WHERE id = ?")
        .bind(status)
        .bind(id)
        .execute(e.st.pool())
        .await
        .unwrap();
    *e.now.lock().unwrap() += Duration::minutes(16);
}

#[tokio::test]
async fn empfaenger_hinzufuegen_abgemeldet_nennt_die_abmeldung() {
    let e = env().await;
    let (_, w) = e.verwalter().await;
    kontakt_mit_status(&e, "weg@example.test", "unsubscribed").await;
    let m = mail_frage(
        &e,
        &w,
        "/admin/api/recipients",
        json!({"email": "weg@example.test"}),
    )
    .await;
    let h = m["hinweis"].as_str().unwrap();
    assert!(h.contains("abgemeldet"), "{m}");
    assert!(!h.contains("unbestätigt"), "{m}");
    // After „Ja“ exactly one mail goes out.
    let r = e
        .post(
            Some(&w),
            "/admin/api/recipients",
            json!({"email": "weg@example.test"}),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    assert_eq!(r.json()["bestaetigung_gesendet"], true);
    assert_eq!(e.sent().await.len(), 1);
}

#[tokio::test]
async fn empfaenger_hinzufuegen_bereinigt_nennt_die_bereinigung() {
    let e = env().await;
    let (_, w) = e.verwalter().await;
    kontakt_mit_status(&e, "tot@example.test", "cleaned").await;
    let m = mail_frage(
        &e,
        &w,
        "/admin/api/recipients",
        json!({"email": "tot@example.test"}),
    )
    .await;
    let h = m["hinweis"].as_str().unwrap();
    assert!(h.contains("dauerhaft ausgeschlossen"), "{m}");
    assert!(!h.contains("unbestätigt"), "{m}");
}

#[tokio::test]
async fn empfaenger_hinzufuegen_in_der_sperrfrist_fragt_nicht_und_sagt_warum() {
    let e = env().await;
    let (_, w) = e.verwalter().await;
    // Only just got a confirmation mail (signup, then unsubscribed): within 15 minutes
    // no second one goes out, so no question „Jetzt geht eine E-Mail raus“.
    let id = e.kontakt("eben@example.test").await;
    sqlx::query("UPDATE contacts SET status = 'unsubscribed' WHERE id = ?")
        .bind(id)
        .execute(e.st.pool())
        .await
        .unwrap();
    *e.now.lock().unwrap() += Duration::minutes(5);
    let r = e
        .post_roh(
            Some(&w),
            "/admin/api/recipients",
            json!({"email": "eben@example.test"}),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    assert_eq!(r.json()["bestaetigung_gesendet"], false, "{}", r.body);
    assert_eq!(r.json()["grund"], "sperrfrist", "{}", r.body);
    assert!(e.sent().await.is_empty(), "keine Mail in der Sperrfrist");
    // After 15 minutes the mail is possible again, and then the interface asks.
    *e.now.lock().unwrap() += Duration::minutes(11);
    mail_frage(
        &e,
        &w,
        "/admin/api/recipients",
        json!({"email": "eben@example.test"}),
    )
    .await;
}

#[tokio::test]
async fn einladen_ohne_mail_fragt_nicht_und_nennt_den_grund() {
    let e = env().await;
    let (_, w) = e.verwalter().await;
    let (id, _) = benutzer::anlegen(
        &e.st,
        "pflege@example.test",
        "Pflege",
        &["Adresspflege"],
        None,
        benutzer::link_ttl(),
        e.t(),
    )
    .await
    .unwrap();
    let vorher = e.sent().await.len();
    let einladung =
        json!({"email": "pflege@example.test", "name": "Pflege", "roles": ["Adresspflege"]});
    // Already belongs to this customer: no confirmation question, the message comes at once, no mail.
    let r = e
        .post_roh(Some(&w), "/admin/api/users", einladung.clone())
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{}", r.body);
    assert!(r.body.contains("schon einen Zugang"), "{}", r.body);
    // Locked: the same.
    benutzer::sperren(&e.st, id, None, e.t()).await.unwrap();
    let r = e.post_roh(Some(&w), "/admin/api/users", einladung).await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{}", r.body);
    assert_eq!(e.sent().await.len(), vorher, "keine Mail");
}

/// Width and height from the IHDR block of a PNG file.
fn png_groesse(b: &[u8]) -> (u32, u32) {
    assert_eq!(&b[..8], b"\x89PNG\r\n\x1a\n", "keine PNG-Datei");
    assert_eq!(&b[12..16], b"IHDR");
    (
        u32::from_be_bytes(b[16..20].try_into().unwrap()),
        u32::from_be_bytes(b[20..24].try_into().unwrap()),
    )
}

/// The newsletter icon (card 385C011C): images and manifest under /admin/icon/, with type and size that browsers
/// expect. Only for the administration and the assistant's login pages, never for the customers' pages.
#[tokio::test]
async fn icon_dateien_mit_typ_und_groesse() {
    let e = env().await;
    for (datei, typ, kante) in [
        ("favicon-16.png", "image/png", 16),
        ("favicon-32.png", "image/png", 32),
        ("apple-touch-icon.png", "image/png", 180),
        ("icon-192.png", "image/png", 192),
        ("icon-512.png", "image/png", 512),
        ("icon-maskable-512.png", "image/png", 512),
    ] {
        let r = e.get(None, &format!("/admin/icon/{datei}")).await;
        assert_eq!(r.status, StatusCode::OK, "{datei}");
        assert_eq!(r.headers["content-type"], typ, "{datei}");
        assert_eq!(png_groesse(&r.bytes), (kante, kante), "{datei}");
        assert!(
            r.headers["cache-control"]
                .to_str()
                .unwrap()
                .contains("max-age"),
            "{datei}"
        );
    }
    // .ico with 16 and 32 px (images as PNG inside): the number of images is in the header.
    let ico = e.get(None, "/admin/icon/favicon.ico").await;
    assert_eq!(ico.status, StatusCode::OK);
    assert!(
        ["image/x-icon", "image/vnd.microsoft.icon"]
            .contains(&ico.headers["content-type"].to_str().unwrap())
    );
    assert_eq!(&ico.bytes[..4], &[0, 0, 1, 0], "kein ICO-Kopf");
    assert_eq!(u16::from_le_bytes([ico.bytes[4], ico.bytes[5]]), 2);
    // The image for the page (login page, header) is a vector image.
    let k = e.get(None, "/admin/icon/kachel.svg").await;
    assert_eq!(k.status, StatusCode::OK);
    assert_eq!(k.headers["content-type"], "image/svg+xml");
    assert!(k.body.contains("<svg"));
    // Unknown stays 404 and does not deliver the interface; no paths upwards.
    for p in [
        "gibtsnicht.png",
        "..%2Findex.html",
        "%2e%2e%2Fverwaltung.html",
    ] {
        let r = e.get(None, &format!("/admin/icon/{p}")).await;
        assert_eq!(r.status, StatusCode::NOT_FOUND, "{p}");
        assert!(!r.body.contains("<div id=\"app\">"), "{p}");
    }
}

#[tokio::test]
async fn manifest_nennt_alle_icons_und_sie_sind_erreichbar() {
    let e = env().await;
    let r = e.get(None, "/admin/icon/manifest.webmanifest").await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(r.headers["content-type"], "application/manifest+json");
    let m = r.json();
    assert_eq!(m["name"], "Newsletter-Verwaltung");
    assert_eq!(m["start_url"], "/admin/");
    assert_eq!(m["scope"], "/admin/");
    let icons = m["icons"].as_array().unwrap();
    let such = |gr: &str, zweck: &str| {
        icons
            .iter()
            .find(|i| i["sizes"] == gr && i["purpose"] == zweck)
            .unwrap_or_else(|| panic!("kein Icon {gr} {zweck}: {icons:?}"))
            .clone()
    };
    for (gr, zweck) in [
        ("192x192", "any"),
        ("512x512", "any"),
        ("512x512", "maskable"),
    ] {
        let i = such(gr, zweck);
        assert_eq!(i["type"], "image/png");
        let src = i["src"].as_str().unwrap();
        assert!(src.starts_with("/admin/icon/"), "{src}");
        let d = e.get(None, src).await;
        assert_eq!(d.status, StatusCode::OK, "{src}");
        let kante: u32 = gr[..gr.find('x').unwrap()].parse().unwrap();
        assert_eq!(png_groesse(&d.bytes), (kante, kante), "{src}");
    }
}

#[tokio::test]
async fn verwaltung_verweist_auf_das_icon_die_kundenseiten_nicht() {
    let e = env().await;
    let v = e.get(None, "/admin").await;
    assert_eq!(v.status, StatusCode::OK);
    // Vite writes empty elements with „ />“.
    let seite = v.body.replace(" />", ">");
    for erwartet in [
        r#"<link rel="icon" type="image/png" sizes="16x16" href="/admin/icon/favicon-16.png">"#,
        r#"<link rel="icon" type="image/png" sizes="32x32" href="/admin/icon/favicon-32.png">"#,
        r#"<link rel="apple-touch-icon" sizes="180x180" href="/admin/icon/apple-touch-icon.png">"#,
        r#"<link rel="manifest" href="/admin/icon/manifest.webmanifest">"#,
    ] {
        assert!(seite.contains(erwartet), "fehlt: {erwartet}");
    }
    // Reader pages belong to the newsletter (cards 326E3BDA, F687B460): their own symbol, never ours.
    for p in ["/subscribe", "/c/gibtsnicht/subscribe"] {
        let r = e.get(None, p).await;
        assert!(!r.body.contains("/admin/icon"), "{p}");
    }
    // The content security policy allows the manifest, otherwise the browser blocks it.
    assert!(
        v.headers["content-security-policy"]
            .to_str()
            .unwrap()
            .contains("manifest-src 'self'")
    );
}

/// Largest distance of a motif pixel from the image centre, as a fraction of the image edge (safe zone: radius 40 %).
/// The
/// tile background is a vertical gradient: a pixel belongs to the motif if it clearly (more than the soft shadow)
/// differs
/// from the pixel at the left edge of the same row.
fn motiv_radius(png: &[u8]) -> f64 {
    let bild = image::load_from_memory(png).unwrap().to_rgba8();
    let (b, h) = bild.dimensions();
    let (mx, my, kante) = (b as f64 / 2.0, h as f64 / 2.0, b as f64);
    let mut weit = 0.0_f64;
    for y in 0..h {
        let grund = *bild.get_pixel(0, y);
        for x in 0..b {
            let p = bild.get_pixel(x, y);
            let abstand: i32 = (0..3).map(|k| (p[k] as i32 - grund[k] as i32).abs()).sum();
            if abstand > 90 {
                let r = ((x as f64 + 0.5 - mx).powi(2) + (y as f64 + 0.5 - my).powi(2)).sqrt();
                weit = weit.max(r / kante);
            }
        }
    }
    weit
}

/// The phone crops maskable icons to a shape (circle): the motif must be in the safe zone (40 % of the image as
/// radius), so the file is not the same as the normal 512 px icon.
#[tokio::test]
async fn maskable_icon_liegt_in_der_sicherzone() {
    let e = env().await;
    let normal = e.get(None, "/admin/icon/icon-512.png").await;
    let maskable = e.get(None, "/admin/icon/icon-maskable-512.png").await;
    assert_eq!(maskable.status, StatusCode::OK);
    assert_ne!(
        normal.bytes, maskable.bytes,
        "maskable ist dieselbe Datei wie das normale Icon"
    );
    let r = motiv_radius(&maskable.bytes);
    assert!(
        r > 0.2 && r <= 0.40,
        "Motiv reicht {:.1} % vom Mittelpunkt, erlaubt sind 40 %",
        r * 100.0
    );
    // The normal icon may be more generous; the test thereby also checks that it finds the motif at all.
    assert!(motiv_radius(&normal.bytes) > 0.40);
}

/// The state `cleaned` is called the same everywhere: „dauerhaft ausgeschlossen“ (not „bereinigt“).
#[tokio::test]
async fn abmelden_bei_ausgeschlossener_adresse_sagt_dauerhaft_ausgeschlossen() {
    let e = env().await;
    let (_, w) = e.verwalter().await;
    let id = e.kontakt("anna@example.test").await;
    sqlx::query("UPDATE contacts SET status = 'cleaned' WHERE id = ?")
        .bind(id)
        .execute(e.st.pool())
        .await
        .unwrap();
    let r = e
        .post(
            Some(&w),
            &format!("/admin/api/recipients/{id}/unsubscribe"),
            json!({}),
        )
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{}", r.body);
    assert!(
        r.body
            .contains("Dieser Empfänger ist dauerhaft ausgeschlossen"),
        "{}",
        r.body
    );
}

#[tokio::test]
async fn unsubscribe_leaves_the_same_state_by_link_and_in_the_admin_ui() {
    let e = env().await;
    let (_, w) = e.verwalter().await;
    let by_link = e.kontakt("link@example.test").await;
    let by_admin = e.kontakt("admin@example.test").await;
    // Both asked to sign up again, the request is still open.
    sqlx::query(
        "UPDATE contacts SET status = 'subscribed', request_at = signup_at, request_ip = '192.0.2.9', \
         request_source = 'test', request_consent_version = '2026-12'",
    )
    .execute(e.st.pool())
    .await
    .unwrap();
    let token: String = sqlx::query_scalar("SELECT unsubscribe_token FROM contacts WHERE id = ?")
        .bind(by_link)
        .fetch_one(e.st.pool())
        .await
        .unwrap();
    let r = e
        .post(None, "/api/unsubscribe", json!({"token": token}))
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    let r = e
        .post(
            Some(&w),
            &format!("/admin/api/recipients/{by_admin}/unsubscribe"),
            json!({}),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    let open_requests: Vec<i64> = sqlx::query_scalar(
        "SELECT CAST((request_at IS NOT NULL) + (request_ip IS NOT NULL) + (request_source IS NOT NULL) \
         + (request_consent_version IS NOT NULL) AS SIGNED) FROM contacts WHERE id IN (?, ?) ORDER BY id",
    )
    .bind(by_link)
    .bind(by_admin)
    .fetch_all(e.st.pool())
    .await
    .unwrap();
    assert_eq!(open_requests, [0, 0]);
}

#[tokio::test]
async fn drafts_reject_images_that_mail_programs_do_not_show() {
    let e = env().await;
    let (_, w) = e.verwalter().await;
    let draft = |src: &str| json!({"betreff": "Neu", "text": "Hallo", "html": format!("<p><img src=\"{src}\"></p>")});
    let r = e
        .post(
            Some(&w),
            "/admin/api/campaigns",
            draft("https://example.test/a.jpg"),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    let id = r.json()["id"].as_u64().unwrap();
    for src in ["data:image/png;base64,AAAA", "http://example.test/a.jpg"] {
        for uri in [
            "/admin/api/campaigns".to_string(),
            format!("/admin/api/campaigns/{id}"),
        ] {
            let r = e.post(Some(&w), &uri, draft(src)).await;
            assert_eq!(
                r.status,
                StatusCode::UNPROCESSABLE_ENTITY,
                "{src}: {}",
                r.body
            );
            assert_eq!(r.json()["feld"], "html", "{}", r.body);
            assert!(
                r.json()["fehler"]
                    .as_str()
                    .unwrap()
                    .contains("Jedes Bild braucht eine Adresse, die mit https:// beginnt")
            );
        }
    }
    let saved: Vec<String> = sqlx::query_scalar("SELECT body_html FROM campaigns")
        .fetch_all(e.st.pool())
        .await
        .unwrap();
    assert_eq!(saved, ["<p><img src=\"https://example.test/a.jpg\"></p>"]);
}

#[tokio::test]
async fn draft_spam_check_reports_hints_for_the_saved_draft() {
    let e = env().await;
    let (_, w) = e.verwalter().await;
    let r = e
        .post(
            Some(&w),
            "/admin/api/campaigns",
            json!({"betreff": "JETZT TERMINE SICHERN!!!", "text": "Hallo",
                   "html": "<p><a href=\"https://shop.example.test/a\">www.example.test</a></p>"}),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    let id = r.json()["id"].as_u64().unwrap();
    let uri = format!("/admin/api/campaigns/{id}/spam-check");
    let r = e.get(Some(&w), &uri).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    let d = r.json();
    assert_eq!(d["verdict"], "review", "{d}");
    assert_eq!(d["label"], "Bitte ansehen · 3 Hinweise", "{d}");
    assert_eq!(d["hints"][0]["level"], "review", "{d}");
    assert_eq!(
        d["hints"][0]["title"],
        "Ein Link zeigt woanders hin, als er sagt"
    );
    // The assessment follows the saved draft.
    let r = e
        .post(
            Some(&w),
            &format!("/admin/api/campaigns/{id}"),
            json!({"betreff": "Sprechzeiten im Januar", "text": "Hallo"}),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    let d = e.get(Some(&w), &uri).await.json();
    assert_eq!(d["verdict"], "clean", "{d}");
    assert_eq!(d["label"], "Unauffällig");
    assert_eq!(
        e.get(Some(&w), "/admin/api/campaigns/999999/spam-check")
            .await
            .status,
        StatusCode::NOT_FOUND
    );
    assert_eq!(e.get(None, &uri).await.status, StatusCode::UNAUTHORIZED);
    let (_, other) = e.mit_rechten("Nurlesen", &["kontakte.lesen"]).await;
    assert_eq!(
        e.get(Some(&other), &uri).await.status,
        StatusCode::FORBIDDEN
    );
}

impl Env {
    /// A visitor's browser (or program) on a page of this origin.
    async fn post_from(&self, origin: &str, uri: &str, v: &Value) -> Resp {
        let b = Request::builder()
            .method("POST")
            .uri(uri)
            .header("content-type", "application/json")
            .header("origin", origin);
        self.send(b, v.to_string()).await
    }

    /// A signup on the system address, with the answer of the protection if given.
    async fn signup(&self, email: &str, token: Option<&str>) -> Resp {
        let mut body = json!({"email": email, "einwilligung": true});
        if let Some(token) = token {
            body["protection"] = json!(token);
        }
        self.post_roh(None, "/api/subscribe", body).await
    }

    /// What the widget does in the browser: fetch the task, compute, hand in the result.
    async fn solve_protection(&self, sitekey: &str) -> String {
        let task = self
            .post_roh(
                None,
                "/protection/v1/challenge",
                json!({"sitekey": sitekey, "action": "signup"}),
            )
            .await;
        assert_eq!(task.status, StatusCode::OK, "{}", task.body);
        let task = task.json();
        let challenge = task["challenge"].as_str().unwrap();
        let bits = task["bits"].as_u64().unwrap() as u32;
        let nonce = (0..)
            .find(|&n| verification::leading_zero_bits(challenge, n) >= bits)
            .unwrap();
        *self.now.lock().unwrap() += Duration::seconds(2);
        let solved = self
            .post_roh(
                None,
                "/protection/v1/solve",
                json!({"challenge": challenge, "nonce": nonce}),
            )
            .await;
        assert_eq!(solved.status, StatusCode::OK, "{}", solved.body);
        solved.json()["token"].as_str().unwrap().to_string()
    }
}

/// Card 4E74AE45: whether the status line of the check shows ("Sicherheitsprüfung abgeschlossen.") is kept for the
/// newsletter and per place it is embedded; the widget asks for it, so no embed code changes.
#[tokio::test]
async fn status_line_for_the_newsletter_and_per_embed() {
    let e = env().await;
    let (_, w) = e.verwalter().await;
    let path = "/admin/api/signup-protection";
    let save = "/admin/api/signup-protection/status-line";
    let tag = newsletter::tags::eingabe("Kurs").unwrap();
    let tag = e.st.tag_anlegen(&tag, None).await.unwrap();
    for name in ["Fußzeile", "Messe"] {
        let way = newsletter::ways::WayInput {
            name: name.into(),
            tag_id: Some(tag),
            ..Default::default()
        };
        e.st.way_create(&way).await.unwrap();
    }
    let footer = e.st.way_find("Fußzeile").await.unwrap();
    let fair = e.st.way_find("Messe").await.unwrap();
    // What the widget on a customer's website is told, from any origin and never from a cache.
    let asked = async |public_id: &str| {
        let r = e
            .get(
                None,
                &format!("/protection/v1/status-line?form={public_id}"),
            )
            .await;
        assert_eq!(r.status, StatusCode::OK, "{}", r.body);
        assert_eq!(r.headers["access-control-allow-origin"], "*");
        assert_eq!(r.headers["cache-control"], "no-store");
        r.json()["visible"].as_bool().unwrap()
    };

    // Hidden unless somebody says otherwise.
    let line = e.get(Some(&w), path).await.json()["status_line"].clone();
    assert_eq!(line["value"], "hidden", "{line}");
    assert_eq!(
        line["signup_page"],
        json!({"value": "default", "effective": "hidden"})
    );
    assert_eq!(
        line["forms"][0],
        json!({"id": footer.id, "name": "Fußzeile", "value": "default", "effective": "hidden"})
    );
    assert!(!asked(&footer.public_id).await);
    assert!(!asked("unknownunknownunknown0").await);

    // For the whole newsletter; one form keeps its own value.
    let r = e
        .post(Some(&w), save, json!({"value": "visible"}))
        .await
        .ok();
    assert_eq!(r["status_line"]["value"], "visible");
    assert!(asked(&footer.public_id).await && asked(&fair.public_id).await);
    e.post(
        Some(&w),
        save,
        json!({"embed": fair.id.to_string(), "value": "hidden"}),
    )
    .await
    .ok();
    assert!(asked(&footer.public_id).await);
    assert!(!asked(&fair.public_id).await);
    // ... and the other way round, back to the newsletter's value with "default".
    e.post(Some(&w), save, json!({"value": "hidden"}))
        .await
        .ok();
    e.post(
        Some(&w),
        save,
        json!({"embed": "Fußzeile", "value": "visible"}),
    )
    .await
    .ok();
    assert!(asked(&footer.public_id).await);
    let r = e
        .post(
            Some(&w),
            save,
            json!({"embed": "Fußzeile", "value": "default"}),
        )
        .await
        .ok();
    assert_eq!(r["status_line"]["forms"][0]["value"], "default");
    assert!(!asked(&footer.public_id).await);

    // The signup page is told with its own settings.
    e.post(
        Some(&w),
        path,
        json!({"enabled": true, "system": true, "forms": false}),
    )
    .await
    .ok();
    let page = e.get(None, "/api/settings").await.json();
    assert_eq!(page["protection"]["status_line"], false, "{page}");
    e.post(
        Some(&w),
        save,
        json!({"embed": "signup_page", "value": "visible"}),
    )
    .await
    .ok();
    let page = e.get(None, "/api/settings").await.json();
    assert_eq!(page["protection"]["status_line"], true, "{page}");
    // Saving the switches of the protection leaves the status line as it is.
    e.post(Some(&w), path, json!({"enabled": false})).await.ok();
    let line = e.get(Some(&w), path).await.json()["status_line"].clone();
    assert_eq!(line["signup_page"]["value"], "visible", "{line}");

    for wrong in [
        json!({"value": "sometimes"}),
        json!({"value": "default"}),
        json!({"embed": "Gibt es nicht", "value": "visible"}),
    ] {
        let r = e.post(Some(&w), save, wrong).await;
        assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.body);
    }
}

#[tokio::test]
async fn signup_protection_per_way_with_statistics() {
    let e = env().await;
    let (_, w) = e.verwalter().await;
    let path = "/admin/api/signup-protection";

    // off: readers see no change
    let off = e.get(Some(&w), path).await.json();
    assert_eq!(off["enabled"], false, "{off}");
    let page = e.get(None, "/api/settings").await.json();
    assert!(page.get("protection").is_none(), "{page}");
    assert_eq!(
        e.signup("eins@example.test", None).await.status,
        StatusCode::OK
    );

    // on for the system address: a signup needs a solved task
    let set = |enabled: bool, system: bool, forms: bool, hosts: Value| json!({"enabled": enabled, "system": system, "domain": true, "forms": forms, "form_hosts": hosts});
    let on = e
        .post(Some(&w), path, set(true, true, false, json!([])))
        .await;
    assert_eq!(on.status, StatusCode::OK, "{}", on.body);
    let page = e.get(None, "/api/settings").await.json();
    let sitekey = page["protection"]["sitekey"].as_str().unwrap().to_string();
    assert_eq!(page["protection"]["script"], "/protection/api.js");
    let refused = e.signup("zwei@example.test", None).await;
    assert_eq!(
        refused.status,
        StatusCode::UNPROCESSABLE_ENTITY,
        "{}",
        refused.body
    );
    assert_eq!(refused.json()["feld"], "protection");
    let token = e.solve_protection(&sitekey).await;
    let passed = e.signup("drei@example.test", Some(&token)).await;
    assert_eq!(passed.status, StatusCode::OK, "{}", passed.body);
    // a token counts once
    let again = e.signup("vier@example.test", Some(&token)).await;
    assert_eq!(again.status, StatusCode::UNPROCESSABLE_ENTITY);

    // forms on a website need its address; nothing is changed then
    let missing = e
        .post(Some(&w), path, set(true, true, true, json!([])))
        .await;
    assert_eq!(
        missing.status,
        StatusCode::UNPROCESSABLE_ENTITY,
        "{}",
        missing.body
    );
    assert!(
        missing.json()["fehler"]
            .as_str()
            .unwrap()
            .contains("Website")
    );
    let wrong = e
        .post(
            Some(&w),
            path,
            set(true, true, true, json!(["https://www.example.test/seite"])),
        )
        .await;
    assert_eq!(
        wrong.status,
        StatusCode::UNPROCESSABLE_ENTITY,
        "{}",
        wrong.body
    );

    // a way switched off: no task, still counted
    let way_off = e
        .post(
            Some(&w),
            path,
            set(true, false, true, json!(["www.example.test"])),
        )
        .await;
    assert_eq!(way_off.status, StatusCode::OK, "{}", way_off.body);
    let page = e.get(None, "/api/settings").await.json();
    assert!(page.get("protection").is_none(), "{page}");
    assert_eq!(
        e.signup("fuenf@example.test", None).await.status,
        StatusCode::OK
    );

    let shown = e.get(Some(&w), path).await.json();
    assert_eq!(shown["enabled"], true);
    assert_eq!(shown["form_hosts"], json!(["www.example.test"]));
    let system = shown["ways"]
        .as_array()
        .unwrap()
        .iter()
        .find(|w| w["way"] == "system")
        .unwrap()
        .clone();
    assert_eq!(system["state"], "off", "{shown}");
    assert_eq!(
        (system["passed"].as_u64(), system["rejected"].as_u64()),
        (Some(2), Some(2)),
        "{shown}"
    );
    assert_eq!(system["days"].as_array().unwrap().len(), 30);
    // no own domain yet: that way cannot be protected
    let domain = shown["ways"]
        .as_array()
        .unwrap()
        .iter()
        .find(|w| w["way"] == "domain")
        .unwrap()
        .clone();
    assert_eq!(domain["state"], "not_set_up", "{shown}");
    let forms = shown["ways"]
        .as_array()
        .unwrap()
        .iter()
        .find(|w| w["way"] == "forms")
        .unwrap()
        .clone();
    assert_eq!(forms["state"], "on", "{shown}");
}

/// Card 29214EA5: many visitors can share one address (mobile network, office). A busy address pays with a
/// harder task, it is never turned away.
#[tokio::test]
async fn signup_protection_slows_a_busy_address_but_never_refuses_it() {
    let e = env().await;
    let (_, w) = e.verwalter().await;
    e.post(
        Some(&w),
        "/admin/api/signup-protection",
        json!({"enabled": true, "system": true, "forms": false}),
    )
    .await
    .ok();
    let page = e.get(None, "/api/settings").await.json();
    let sitekey = page["protection"]["sitekey"].as_str().unwrap().to_string();

    let mut bits = Vec::new();
    for number in 1..=150 {
        let task = e
            .post_roh(
                None,
                "/protection/v1/challenge",
                json!({"sitekey": sitekey, "action": "signup"}),
            )
            .await;
        assert_eq!(task.status, StatusCode::OK, "task {number}: {}", task.body);
        bits.push(task.json()["bits"].as_u64().unwrap());
    }
    assert!(bits[149] > bits[0], "{} then {} bits", bits[0], bits[149]);
}

/// Card 77D0D146: how often someone got a harder task shows per entry, next to accepted and rejected.
#[tokio::test]
async fn signup_protection_counts_harder_tasks_per_entry() {
    let e = env().await;
    let (_, w) = e.verwalter().await;
    let path = "/admin/api/signup-protection";
    let way = |shown: &Value, name: &str| {
        shown["ways"]
            .as_array()
            .unwrap()
            .iter()
            .find(|w| w["way"] == name)
            .unwrap()
            .clone()
    };
    e.post(
        Some(&w),
        path,
        json!({"enabled": true, "system": true, "forms": false, "sensitivity":
            {"system": {"level": "custom", "bits": 10, "seconds": 0.5, "raise_at": 3, "slow_at": 100}}}),
    )
    .await
    .ok();
    let page = e.get(None, "/api/settings").await.json();
    let sitekey = page["protection"]["sitekey"].as_str().unwrap().to_string();
    for _ in 0..5 {
        e.solve_protection(&sitekey).await;
    }
    let shown = e.get(Some(&w), path).await.json();
    assert_eq!(way(&shown, "system")["harder"], 3, "{shown}");
    assert_eq!(way(&shown, "domain")["harder"], 0, "{shown}");
    assert_eq!(way(&shown, "forms")["harder"], 0, "{shown}");
    // A harder task is neither an accepted nor a rejected signup.
    assert_eq!(way(&shown, "system")["passed"], 0, "{shown}");
    assert_eq!(way(&shown, "system")["rejected"], 0, "{shown}");
}

/// Card 77D0D146: the console output of the check is a switch of the newsletter, off unless set; the pages ask for it
/// with the sitekey of their widget.
#[tokio::test]
async fn signup_protection_console_output_is_a_switch_that_is_off() {
    let e = env().await;
    let (_, w) = e.verwalter().await;
    let path = "/admin/api/signup-protection";
    let console = async |sitekey: &str| {
        e.get(None, &format!("/protection/v1/debug?sitekey={sitekey}"))
            .await
            .json()["console"]
            .clone()
    };
    e.post(
        Some(&w),
        path,
        json!({"enabled": true, "system": true, "forms": false}),
    )
    .await
    .ok();
    let page = e.get(None, "/api/settings").await.json();
    let sitekey = page["protection"]["sitekey"].as_str().unwrap().to_string();
    assert_eq!(e.get(Some(&w), path).await.json()["debug_console"], false);
    assert_eq!(console(&sitekey).await, false);
    let saved = e
        .post(
            Some(&w),
            path,
            json!({"enabled": true, "system": true, "forms": false, "debug_console": true}),
        )
        .await
        .ok();
    assert_eq!(saved["debug_console"], true, "{saved}");
    assert_eq!(console(&sitekey).await, true);
    // A save that does not name it keeps it.
    e.post(
        Some(&w),
        path,
        json!({"enabled": true, "system": true, "forms": false}),
    )
    .await
    .ok();
    assert_eq!(console(&sitekey).await, true);
    // Only the newsletter it was set for, and nothing for what does not exist.
    assert_eq!(console("c999-system").await, false);
    assert_eq!(console("nonsense").await, false);
}

/// One recipient with fixed dates (UTC), so the series can be checked against hand-counted values.
async fn series_contact(
    e: &Env,
    email: &str,
    status: &str,
    confirmed: Option<&str>,
    unsubscribed: Option<&str>,
) -> u64 {
    let id = e.kontakt(email).await;
    sqlx::query(
        "UPDATE contacts SET status = ?, confirmed_at = ?, unsubscribed_at = ? WHERE id = ?",
    )
    .bind(status)
    .bind(confirmed)
    .bind(unsubscribed)
    .bind(id)
    .execute(e.st.pool())
    .await
    .unwrap();
    id
}

async fn series_send(e: &Env, subject: &str, approved: &str, deliveries: &[(u64, &str)]) -> u64 {
    let c =
        e.st.create_campaign(subject, "Text", None, e.t())
            .await
            .unwrap();
    sqlx::query("UPDATE campaigns SET status = 'done', approved_at = ? WHERE id = ?")
        .bind(approved)
        .bind(c)
        .execute(e.st.pool())
        .await
        .unwrap();
    for (contact, status) in deliveries {
        sqlx::query("INSERT INTO deliveries (campaign_id, contact_id, status, next_attempt_at, sent_at) VALUES (?, ?, ?, ?, ?)")
            .bind(c)
            .bind(contact)
            .bind(status)
            .bind(approved)
            .bind(approved)
            .execute(e.st.pool())
            .await
            .unwrap();
    }
    c
}

fn series_values(series: &Value, key: &str, field: &str) -> Vec<(String, i64)> {
    series[key]
        .as_array()
        .unwrap_or_else(|| panic!("{key} missing: {series}"))
        .iter()
        .map(|p| {
            (
                p["date"].as_str().unwrap().to_string(),
                p[field].as_i64().unwrap(),
            )
        })
        .collect()
}

/// The clock of `env()` is 2026-12-04 10:00 UTC.
#[tokio::test]
async fn overview_series_counts_hand_checked_values() {
    let e = env().await;
    let (_, w) = e.verwalter().await;
    let a = series_contact(
        &e,
        "a@example.test",
        "subscribed",
        Some("2025-11-10 08:00:00"),
        None,
    )
    .await;
    let b = series_contact(
        &e,
        "b@example.test",
        "subscribed",
        Some("2026-11-20 09:00:00"),
        None,
    )
    .await;
    series_contact(
        &e,
        "c@example.test",
        "unsubscribed",
        Some("2026-11-25 09:00:00"),
        Some("2026-12-02 09:00:00"),
    )
    .await;
    let d = series_contact(
        &e,
        "d@example.test",
        "subscribed",
        Some("2026-12-01 12:00:00"),
        None,
    )
    .await;
    // Never counted: waiting for the confirmation, removed for good, never confirmed before leaving.
    series_contact(&e, "e@example.test", "pending", None, None).await;
    series_contact(
        &e,
        "f@example.test",
        "cleaned",
        Some("2026-10-01 08:00:00"),
        None,
    )
    .await;
    let g = series_contact(
        &e,
        "g@example.test",
        "unsubscribed",
        Some("2026-06-10 08:00:00"),
        Some("2026-07-01 08:00:00"),
    )
    .await;
    series_send(&e, "Juni", "2026-06-01 08:00:00", &[(a, "sent")]).await;
    let x = series_send(
        &e,
        "Dezember",
        "2026-12-01 08:00:00",
        &[(a, "sent"), (b, "sent"), (d, "failed")],
    )
    .await;
    let _ = g;

    // The last point of the subscriber line is the "Angemeldet" number of the overview.
    let overview = e.get(Some(&w), "/admin/api/overview").await.json();
    assert_eq!(overview["angemeldet"], 3);

    let r = e
        .get(Some(&w), "/admin/api/overview/series?range=30d")
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    let s = r.json();
    assert_eq!(s["range"], "30d");
    assert_eq!(s["unit"], "day");
    let subscribers = series_values(&s, "subscribers", "value");
    assert_eq!(subscribers.len(), 30, "{subscribers:?}");
    assert_eq!(subscribers[0], ("2026-11-05".into(), 1));
    assert_eq!(subscribers[29], ("2026-12-04".into(), 3));
    let at = |day: &str| subscribers.iter().find(|(d, _)| d == day).unwrap().1;
    assert_eq!(
        (at("2026-11-19"), at("2026-11-20"), at("2026-11-25")),
        (1, 2, 3)
    );
    assert_eq!(
        (at("2026-12-01"), at("2026-12-02"), at("2026-12-03")),
        (4, 3, 3)
    );
    let signups = series_values(&s, "changes", "signups");
    let unsubscribes = series_values(&s, "changes", "unsubscribes");
    let on = |v: &[(String, i64)], day: &str| v.iter().find(|(d, _)| d == day).unwrap().1;
    assert_eq!(signups.iter().map(|p| p.1).sum::<i64>(), 3);
    assert_eq!(on(&signups, "2026-11-20"), 1);
    assert_eq!(on(&signups, "2026-11-25"), 1);
    assert_eq!(on(&signups, "2026-12-01"), 1);
    assert_eq!(unsubscribes.iter().map(|p| p.1).sum::<i64>(), 1);
    assert_eq!(on(&unsubscribes, "2026-12-02"), 1);
    let sends = s["sends"].as_array().unwrap();
    assert_eq!(sends.len(), 1, "{s}");
    assert_eq!(sends[0]["id"], x);
    assert_eq!(sends[0]["subject"], "Dezember");
    assert_eq!(
        (sends[0]["delivered"].as_i64(), sends[0]["failed"].as_i64()),
        (Some(2), Some(1))
    );

    let s = e
        .get(Some(&w), "/admin/api/overview/series?range=12m")
        .await
        .json();
    assert_eq!(s["unit"], "month");
    let subscribers = series_values(&s, "subscribers", "value");
    let months: Vec<_> = subscribers.iter().map(|p| p.0.as_str()).collect();
    assert_eq!(months.first(), Some(&"2026-01"));
    assert_eq!(months.last(), Some(&"2026-12"));
    assert_eq!(
        subscribers.iter().map(|p| p.1).collect::<Vec<_>>(),
        vec![1, 1, 1, 1, 1, 2, 1, 1, 1, 1, 3, 3]
    );
    let signups = series_values(&s, "changes", "signups");
    let unsubscribes = series_values(&s, "changes", "unsubscribes");
    assert_eq!(
        signups.iter().map(|p| p.1).collect::<Vec<_>>(),
        vec![0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 2, 1]
    );
    assert_eq!(
        unsubscribes.iter().map(|p| p.1).collect::<Vec<_>>(),
        vec![0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1]
    );
    let ids: Vec<_> = s["sends"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| x["subject"].as_str().unwrap())
        .collect();
    assert_eq!(ids, vec!["Juni", "Dezember"], "oldest first");

    // "all" starts with the first month that has data, no invented zeros before it.
    let s = e
        .get(Some(&w), "/admin/api/overview/series?range=all")
        .await
        .json();
    let subscribers = series_values(&s, "subscribers", "value");
    assert_eq!(subscribers.len(), 14, "{subscribers:?}");
    assert_eq!(subscribers[0], ("2025-11".into(), 1));
    assert_eq!(subscribers[13], ("2026-12".into(), 3));

    let bad = e.get(Some(&w), "/admin/api/overview/series?range=7d").await;
    assert_eq!(bad.status, StatusCode::BAD_REQUEST, "{}", bad.body);
    let default = e.get(Some(&w), "/admin/api/overview/series").await.json();
    assert_eq!(default["range"], "30d");
}

#[tokio::test]
async fn overview_series_without_data_and_with_few_data() {
    let e = env().await;
    let (_, w) = e.verwalter().await;
    for range in ["30d", "12m", "all"] {
        let s = e
            .get(
                Some(&w),
                &format!("/admin/api/overview/series?range={range}"),
            )
            .await
            .json();
        assert_eq!(s["subscribers"], json!([]), "{range}: {s}");
        assert_eq!(s["changes"], json!([]), "{range}: {s}");
        assert_eq!(s["sends"], json!([]), "{range}: {s}");
    }
    // Two months of data: only those two months, no zeros before them.
    series_contact(
        &e,
        "a@example.test",
        "subscribed",
        Some("2026-11-03 08:00:00"),
        None,
    )
    .await;
    let s = e
        .get(Some(&w), "/admin/api/overview/series?range=12m")
        .await
        .json();
    let months: Vec<_> = series_values(&s, "subscribers", "value")
        .into_iter()
        .map(|p| p.0)
        .collect();
    assert_eq!(months, vec!["2026-11", "2026-12"]);
    let s = e
        .get(Some(&w), "/admin/api/overview/series?range=30d")
        .await
        .json();
    let days = series_values(&s, "subscribers", "value");
    assert_eq!(
        (days.first().unwrap().0.as_str(), days.len()),
        ("2026-11-05", 30)
    );
}

#[tokio::test]
async fn overview_series_sends_need_the_send_right() {
    let e = env().await;
    e.verwalter().await;
    let (_, readers) = e.mit_rechten("Leser", &["kontakte.lesen"]).await;
    let (_, senders) = e
        .mit_rechten("Sender", &["kontakte.lesen", "versand.lesen"])
        .await;
    let a = series_contact(
        &e,
        "a@example.test",
        "subscribed",
        Some("2026-11-10 08:00:00"),
        None,
    )
    .await;
    series_send(&e, "Dezember", "2026-12-01 08:00:00", &[(a, "sent")]).await;
    let s = e
        .get(Some(&readers), "/admin/api/overview/series?range=12m")
        .await
        .json();
    assert!(s["sends"].is_null(), "{s}");
    assert_eq!(
        series_values(&s, "subscribers", "value").last().unwrap().1,
        1
    );
    let s = e
        .get(Some(&senders), "/admin/api/overview/series?range=12m")
        .await
        .json();
    assert_eq!(s["sends"].as_array().unwrap().len(), 1, "{s}");
    let (_, nobody) = e.mit_rechten("Niemand", &["versand.lesen"]).await;
    assert_eq!(
        e.get(Some(&nobody), "/admin/api/overview/series")
            .await
            .status,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        e.get(None, "/admin/api/overview/series").await.status,
        StatusCode::UNAUTHORIZED
    );
}

/// Images of a pasted mail are at foreign https addresses. The administration shows them in the editor (like the
/// preview), and its own fonts; otherwise its policy stays the same. Public pages keep their stricter policy
/// (tests/api.rs).
#[tokio::test]
async fn administration_shows_images_of_a_pasted_mail() {
    let e = env().await;
    let r = e.get(None, "/admin/drafts/1").await;
    let csp = r.headers["content-security-policy"].to_str().unwrap();
    assert!(csp.contains("img-src 'self' data: https:;"), "{csp}");
    assert_eq!(
        csp.replace(
            "img-src 'self' data: https:; font-src 'self';",
            "img-src 'self' data:;"
        ),
        newsletter::web::CSP,
    );
}

/// The send report names the recipient behind an undeliverable address only to someone who may open that page.
#[tokio::test]
async fn report_links_failed_address_only_with_recipient_right() {
    let e = env().await;
    let (_, admin) = e.verwalter().await;
    let id = e.kontakt("gone@example.test").await;
    let campaign =
        e.st.create_campaign("Betreff", "Text", None, e.t())
            .await
            .unwrap();
    sqlx::query("INSERT INTO deliveries (campaign_id, contact_id, status, next_attempt_at) VALUES (?, ?, 'failed', ?)")
        .bind(campaign)
        .bind(id)
        .bind(e.t().naive_utc())
        .execute(e.st.pool())
        .await
        .unwrap();
    sqlx::query("UPDATE campaigns SET status = 'done' WHERE id = ?")
        .bind(campaign)
        .execute(e.st.pool())
        .await
        .unwrap();
    let uri = format!("/admin/api/campaigns/{campaign}");
    let failed = e.get(Some(&admin), &uri).await.json()["bericht"]["failed"][0].clone();
    assert_eq!(failed["email"], "gone@example.test");
    assert_eq!(failed["recipient_id"], id);
    let (_, reader) = e.mit_rechten("Reader", &["versand.lesen"]).await;
    let failed = e.get(Some(&reader), &uri).await.json()["bericht"]["failed"][0].clone();
    assert_eq!(failed["email"], "gone@example.test");
    assert!(failed.get("recipient_id").is_none(), "{failed}");
}

/// Card 792E646C: the look of the administration belongs to the installation. Only the superadmin changes it; name,
/// color and symbol reach the manifest, the stylesheet and the icons without a sign-in; reset returns to the program's.
#[tokio::test]
async fn admin_look_is_saved_shown_and_reset() {
    let e = env().await;
    let (_, w) = e.verwalter().await;
    let change = json!({"name": "Praxis-Post", "color": "#7a2e6b"});
    // Every right of the newsletter is not enough.
    let (_, editor) = e.mit_rechten("Redaktion", &["kunde.verwalten"]).await;
    let r = e
        .post(Some(&editor), "/admin/api/branding", change.clone())
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "{}", r.body);
    e.post(Some(&w), "/admin/api/branding", change).await.ok();
    let v = e.get(None, "/admin/api/branding").await.ok();
    assert_eq!(v["name"], "Praxis-Post");
    assert_eq!(v["color"], "#7a2e6b");
    let manifest = e.get(None, "/admin/icon/manifest.webmanifest").await;
    assert!(manifest.body.contains("Praxis-Post"), "{}", manifest.body);
    let css = e.get(None, "/admin/theme.css").await.body;
    assert!(css.contains("#7a2e6b"), "{css}");
    // Refused values name their field and change nothing.
    for bad in [
        json!({"name": "a".repeat(41)}),
        json!({"color": "rot"}),
        json!({"symbol": "eA=="}),
    ] {
        let r = e.post(Some(&w), "/admin/api/branding", bad.clone()).await;
        assert_eq!(
            r.status,
            StatusCode::UNPROCESSABLE_ENTITY,
            "{bad}: {}",
            r.body
        );
    }
    assert_eq!(
        e.get(None, "/admin/api/branding").await.ok()["name"],
        "Praxis-Post"
    );
    e.post(Some(&w), "/admin/api/branding", json!({"reset": true}))
        .await
        .ok();
    let v = e.get(None, "/admin/api/branding").await.ok();
    assert!(v["name"].is_null() && v["color"].is_null(), "{v}");
}

/// Card 792E646C: font and dark logo belong to the newsletter; the font reaches its reader pages, wrong values are
/// refused, and leaving a field out keeps it.
#[tokio::test]
async fn newsletter_font_reaches_the_reader_pages() {
    let e = env().await;
    let (_, w) = e.verwalter().await;
    let css = e.get(None, "/theme.css").await.body;
    assert!(!css.contains("Georgia"), "{css}");
    e.post(Some(&w), "/admin/api/settings", json!({"font": "serif"}))
        .await
        .ok();
    assert!(e.get(None, "/theme.css").await.body.contains("Georgia"));
    e.post(Some(&w), "/admin/api/settings", json!({"knopf": "Los"}))
        .await
        .ok();
    let v = e.get(Some(&w), "/admin/api/settings").await.ok();
    assert_eq!(v["kunde"]["font"], "serif", "{v}");
    for bad in [
        json!({"font": "comic"}),
        json!({"logo_dark_media_id": "4711"}),
    ] {
        let r = e.post(Some(&w), "/admin/api/settings", bad.clone()).await;
        assert_eq!(
            r.status,
            StatusCode::UNPROCESSABLE_ENTITY,
            "{bad}: {}",
            r.body
        );
    }
}

/// Card 792E646C: the preview in "Branding" is the real signup page, confirmation mail and symbol with the values as
/// typed; nothing is saved.
#[tokio::test]
async fn branding_preview_shows_unsaved_values_and_stores_nothing() {
    let e = env().await;
    let (_, w) = e.verwalter().await;
    let typed = |view: &str| json!({"view": view, "akzentfarbe": "#7a2e6b", "font": "serif"});
    let preview = |view: &str| e.post(Some(&w), "/admin/api/settings/preview", typed(view));
    let url = preview("page").await.ok()["url"]
        .as_str()
        .unwrap()
        .to_string();
    let page = e.get(Some(&w), &url).await;
    assert_eq!(page.status, StatusCode::OK, "{}", page.body);
    assert!(
        page.body.contains("theme-preview.css?color=%237a2e6b"),
        "{}",
        page.body
    );
    let css = e
        .get(None, "/admin/theme-preview.css?color=%237a2e6b&font=serif")
        .await
        .body;
    assert!(css.contains("#7a2e6b") && css.contains("Georgia"), "{css}");
    let url = preview("mail").await.ok()["url"]
        .as_str()
        .unwrap()
        .to_string();
    let mail = e.get(Some(&w), &url).await.body;
    assert!(
        mail.contains("#7a2e6b") && mail.contains("Georgia"),
        "{mail}"
    );
    let tab = preview("tab").await.ok();
    assert!(
        tab["symbol"]
            .as_str()
            .unwrap()
            .starts_with("data:image/png;base64,"),
        "{tab}"
    );
    let stored = e.get(Some(&w), "/admin/api/settings").await.ok();
    assert_eq!(stored["kunde"]["akzentfarbe"], "#0054a3", "{stored}");
    assert_eq!(stored["kunde"]["font"], "sans", "{stored}");
}

/// Card 3D2D4F65: a reason opens into website, form and step, per day; only host name, form, step, reason and a number
/// are stored.
#[tokio::test]
async fn signup_protection_breaks_rejections_down_by_website_form_and_step() {
    let e = env().await;
    let (_, w) = e.verwalter().await;
    let path = "/admin/api/signup-protection";
    let tag = newsletter::tags::eingabe("Kurs").unwrap();
    let tag = e.st.tag_anlegen(&tag, None).await.unwrap();
    e.post(
        Some(&w),
        path,
        json!({"enabled": true, "forms": true, "system": false, "form_hosts": ["www.example.test"]}),
    )
    .await
    .ok();
    let way = newsletter::ways::WayInput {
        name: "Fußzeile".into(),
        tag_id: Some(tag),
        bot_protection: Some(newsletter::ways::BotProtection::Torwache),
        ..Default::default()
    };
    let id = e.st.way_create(&way).await.unwrap();
    sqlx::query("UPDATE optin_ways SET published = 1 WHERE id = ?")
        .bind(id)
        .execute(e.st.pool())
        .await
        .unwrap();
    let public: String = sqlx::query_scalar("SELECT public_id FROM optin_ways WHERE id = ?")
        .bind(id)
        .fetch_one(e.st.pool())
        .await
        .unwrap();
    let sitekey = format!("c{}-forms", e.st.mandant());
    let task = json!({"sitekey": sitekey, "action": "signup", "form": public});
    let mut again = task.clone();
    again["retry"] = json!(true);
    let foreign = "https://copy.example.test";
    let challenge = "/protection/v1/challenge";
    assert_eq!(
        e.post_from(foreign, challenge, &task).await.status,
        StatusCode::FORBIDDEN
    );
    // The widget's own repetition counts once.
    assert_eq!(
        e.post_from(foreign, challenge, &again).await.status,
        StatusCode::FORBIDDEN
    );
    // Without a web page, and from an address instead of a name.
    let none = json!({"sitekey": sitekey, "action": "signup"});
    e.post_from("null", challenge, &none).await;
    e.post_from("https://198.51.100.9", challenge, &none).await;
    // A program sends the form without a solved task.
    let entry = json!({"email": "bot@example.test", "consent": true});
    let sent = e
        .post_from(foreign, &format!("/api/ways/{public}"), &entry)
        .await;
    assert_eq!(
        sent.status,
        StatusCode::UNPROCESSABLE_ENTITY,
        "{}",
        sent.body
    );

    let rejections = |reason: &str| format!("{path}/rejections?reason={reason}");
    let shown = e.get(Some(&w), &rejections("bad_origin")).await.json();
    assert_eq!(shown["total"], 3, "{shown}");
    let site = site_of(&shown, "copy.example.test");
    assert_eq!(site["count"], 1, "{shown}");
    assert_eq!(site["last_day"], "2026-12-04", "{shown}");
    assert_eq!(site["allowable"], true, "{shown}");
    assert_eq!(site["allowed"], false, "{shown}");
    assert_eq!(
        site["rows"],
        json!([{"form": "Fußzeile", "step": "check", "count": 1}]),
        "{shown}"
    );
    let unnamed = site_of(&shown, "");
    assert_eq!(unnamed["allowable"], false, "{shown}");
    assert_eq!(
        unnamed["rows"][0]["form"], "Formular nicht bekannt (alter Code)",
        "{shown}"
    );
    assert_eq!(site_of(&shown, "*")["allowable"], false, "{shown}");

    // The submission is its own step, with website and form although it carried no token.
    let overview = e.get(Some(&w), path).await.json();
    let forms = overview["ways"]
        .as_array()
        .unwrap()
        .iter()
        .find(|w| w["way"] == "forms")
        .unwrap();
    let submitted = forms["reasons"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["reason"].as_str().unwrap())
        .find(|r| *r != "bad_origin")
        .unwrap()
        .to_string();
    let shown = e.get(Some(&w), &rejections(&submitted)).await.json();
    let site = site_of(&shown, "copy.example.test");
    assert_eq!(
        site["rows"],
        json!([{"form": "Fußzeile", "step": "submit", "count": 1}]),
        "{shown}"
    );
    // Allowing helps only against "not one of your websites".
    assert_eq!(site["allowable"], false, "{shown}");

    // Only for one entry.
    let other = e
        .get(
            Some(&w),
            &format!("{}&way=system", rejections("bad_origin")),
        )
        .await
        .json();
    assert_eq!(other["total"], 0, "{other}");
    assert_eq!(
        e.get(Some(&w), &rejections("nonsense")).await.status,
        StatusCode::UNPROCESSABLE_ENTITY
    );

    // Allowed: the website is one of the newsletter's now.
    e.post(
        Some(&w),
        path,
        json!({"enabled": true, "forms": true, "system": false,
               "form_hosts": ["www.example.test", "copy.example.test"]}),
    )
    .await
    .ok();
    let shown = e.get(Some(&w), &rejections("bad_origin")).await.json();
    let site = site_of(&shown, "copy.example.test");
    assert_eq!(site["allowed"], true, "{shown}");
    assert_eq!(site["allowable"], false, "{shown}");

    // Stored: host name, form, step, reason and a number, never an address of a visitor or of a page.
    let stored: Vec<String> = sqlx::query_scalar(
        "SELECT CAST(CONCAT_WS(' ', integration, hostname, form, step, reason) AS CHAR) FROM signup_guard_rejections",
    )
    .fetch_all(e.st.pool())
    .await
    .unwrap();
    assert!(!stored.is_empty());
    let stored = stored.join("\n");
    for never in ["192.0.2.1", "198.51.100.9", "://", "@"] {
        assert!(!stored.contains(never), "{never} is stored: {stored}");
    }
}

/// Card 3D2D4F65, question B5: at most 20 website names per newsletter and day, the rest together.
#[tokio::test]
async fn signup_protection_keeps_at_most_twenty_websites_a_day() {
    let e = env().await;
    let (_, w) = e.verwalter().await;
    let path = "/admin/api/signup-protection";
    e.post(
        Some(&w),
        path,
        json!({"enabled": true, "forms": true, "system": true, "form_hosts": ["www.example.test"]}),
    )
    .await
    .ok();
    let ask = |way: &str| json!({"sitekey": format!("c{}-{way}", e.st.mandant()), "action": "signup", "form": "made-up"});
    for n in 0..25 {
        let way = if n < 15 { "forms" } else { "system" };
        let origin = format!("https://site{n:02}.example.test");
        e.post_from(&origin, "/protection/v1/challenge", &ask(way))
            .await;
    }
    let shown = e
        .get(Some(&w), &format!("{path}/rejections?reason=bad_origin"))
        .await
        .json();
    let sites = shown["sites"].as_array().unwrap();
    assert_eq!(sites.len(), 21, "{shown}");
    assert_eq!(sites[20]["hostname"], "*", "the rest stands last: {shown}");
    assert_eq!(sites[20]["count"], 5, "{shown}");
    assert_eq!(shown["total"], 25, "{shown}");
    // A form id from outside that no form has is not echoed.
    assert!(!shown.to_string().contains("made-up"), "{shown}");
    assert_eq!(
        site_of(&shown, "site00.example.test")["rows"][0]["form"],
        "Unbekanntes Formular"
    );
}

fn site_of<'a>(shown: &'a Value, hostname: &str) -> &'a Value {
    shown["sites"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["hostname"] == hostname)
        .unwrap_or_else(|| panic!("no website {hostname:?} in {shown}"))
}
