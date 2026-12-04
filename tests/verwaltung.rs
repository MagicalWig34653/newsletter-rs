//! HTTP-Schnittstelle der Verwalter-Oberfläche gegen eine echte MariaDB, Mails im Speicher:
//! Anmeldung, genau ein Recht je Route, CSRF, Sitzungsablauf, letzter Verwalter und die Abläufe.

use axum::Router;
use axum::body::Body;
use axum::extract::ConnectInfo;
use axum::http::{HeaderMap, Request, StatusCode};
use chrono::{DateTime, Duration, TimeZone, Utc};
use http_body_util::BodyExt;
use newsletter::benutzer::{self, RECHTE};
use newsletter::config::Texts;
use newsletter::mailer::{Mail, Mailer, SendError};
use newsletter::proxy::TrustedProxies;
use newsletter::store::{self, SignupInput, Store};
use newsletter::versand::{Limits, Settings};
use newsletter::web::{Options, router};
use serde_json::{Value, json};
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use tower::ServiceExt;

const PUBLIC: &str = "http://news.example.test";
const PW: &str = "richtig-langes-passwort";

#[derive(Default)]
struct MemMailer {
    sent: Mutex<Vec<Mail>>,
}

#[async_trait::async_trait]
impl Mailer for MemMailer {
    async fn send(&self, mail: Mail) -> Result<(), SendError> {
        self.sent.lock().unwrap().push(mail);
        Ok(())
    }
}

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

/// Angemeldet: Cookie-Token und CSRF-Token.
#[derive(Clone)]
struct Wer {
    token: String,
    csrf: String,
}

async fn env() -> Env {
    let st = store::testdb::fresh().await;
    let mail = Arc::new(MemMailer::default());
    let now = Arc::new(Mutex::new(
        Utc.with_ymd_and_hms(2026, 12, 4, 10, 0, 0).unwrap(),
    ));
    let n = now.clone();
    let app = router(Options {
        store: st.clone(),
        mailer: mail.clone(),
        public_url: PUBLIC.into(),
        consent_version: "2026-12".into(),
        sender_name: "Beispielpraxis".into(),
        accent_color: "#0054a3".into(),
        texts: Texts::default(),
        trusted_proxies: TrustedProxies::parse("").unwrap(),
        signup_limit: 1000,
        mail_limit_per_hour: 1000,
        clock: Arc::new(move || *n.lock().unwrap()),
        versand: Settings {
            limits: Limits {
                per_minute: 50,
                per_hour: 500,
                per_day: 2000,
            },
            max_attempts: 3,
            public_url: PUBLIC.into(),
            sender_name: "Beispielpraxis".into(),
            report_to: vec![],
        },
        mcp: None,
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
        }
    }

    async fn get(&self, w: Option<&Wer>, uri: &str) -> Resp {
        let mut b = Request::builder().method("GET").uri(uri);
        if let Some(w) = w {
            b = b.header("cookie", format!("nl_verwaltung={}", w.token));
        }
        self.send(b, String::new()).await
    }

    async fn post(&self, w: Option<&Wer>, uri: &str, v: Value) -> Resp {
        let mut b = Request::builder()
            .method("POST")
            .uri(uri)
            .header("content-type", "application/json")
            .header("origin", PUBLIC);
        if let Some(w) = w {
            b = b
                .header("cookie", format!("nl_verwaltung={}", w.token))
                .header("x-csrf-token", &w.csrf);
        }
        self.send(b, v.to_string()).await
    }

    /// Benutzer mit genau diesen Rechten (eigene Gruppe), angemeldet ohne Passwort-Prüfung.
    async fn mit_rechten(&self, name: &str, rechte: &[&str]) -> (u64, Wer) {
        benutzer::gruppe_anlegen(&self.st, name, "", rechte, None, self.t())
            .await
            .unwrap();
        let (id, _) = benutzer::anlegen(
            &self.st,
            &format!("{}@example.test", name.to_lowercase()),
            name,
            &[name],
            None,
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
        let id = benutzer::anlegen_mit_passwort(
            &self.st,
            "chef@example.test",
            "Chef",
            PW,
            &["Verwaltung"],
        )
        .await
        .unwrap();
        let (token, csrf) = benutzer::sitzung_anlegen(&self.st, id, "192.0.2.1", self.t())
            .await
            .unwrap();
        (id, Wer { token, csrf })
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
}

#[tokio::test]
async fn anmelden_setzt_sicheres_cookie_und_gleiche_antwort_bei_fehlern() {
    let e = env().await;
    e.verwalter().await;
    let r = e
        .post(
            None,
            "/verwaltung/api/anmelden",
            json!({"email": "chef@example.test", "passwort": PW}),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    let c = r
        .headers
        .get("set-cookie")
        .unwrap()
        .to_str()
        .unwrap()
        .to_string();
    assert!(c.starts_with("nl_verwaltung="), "{c}");
    for teil in ["HttpOnly", "SameSite=Strict", "Path=/verwaltung"] {
        assert!(c.contains(teil), "{teil} fehlt: {c}");
    }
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
    assert!(j["benutzer"].get("password_hash").is_none());

    let falsch = e
        .post(
            None,
            "/verwaltung/api/anmelden",
            json!({"email": "chef@example.test", "passwort": "falsch-falsch-1"}),
        )
        .await;
    let unbekannt = e
        .post(
            None,
            "/verwaltung/api/anmelden",
            json!({"email": "wer@example.test", "passwort": PW}),
        )
        .await;
    assert_eq!(falsch.status, StatusCode::UNAUTHORIZED);
    assert_eq!(falsch.body, unbekannt.body);
    assert_eq!(unbekannt.status, StatusCode::UNAUTHORIZED);
    assert!(falsch.headers.get("set-cookie").is_none());
}

#[tokio::test]
async fn ohne_sitzung_401_und_sitzung_laeuft_ab() {
    let e = env().await;
    assert_eq!(
        e.get(None, "/verwaltung/api/uebersicht").await.status,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        e.get(None, "/verwaltung/api/sitzung").await.status,
        StatusCode::UNAUTHORIZED
    );
    let (_, w) = e.verwalter().await;
    assert_eq!(
        e.get(Some(&w), "/verwaltung/api/sitzung").await.status,
        StatusCode::OK
    );
    *e.now.lock().unwrap() += Duration::minutes(31);
    let r = e.get(Some(&w), "/verwaltung/api/uebersicht").await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
    assert_eq!(r.json()["fehler"], "sitzung");
    // Abmelden beendet die Sitzung.
    let (_, w) = {
        let id = benutzer::pruefe_passwort(&e.st, "chef@example.test", PW)
            .await
            .unwrap()
            .unwrap()
            .id;
        let (token, csrf) = benutzer::sitzung_anlegen(&e.st, id, "192.0.2.1", e.t())
            .await
            .unwrap();
        (id, Wer { token, csrf })
    };
    assert_eq!(
        e.post(Some(&w), "/verwaltung/api/abmelden", json!({}))
            .await
            .status,
        StatusCode::OK
    );
    assert_eq!(
        e.get(Some(&w), "/verwaltung/api/sitzung").await.status,
        StatusCode::UNAUTHORIZED
    );
}

/// Jede Route verlangt genau ein Recht: ohne dieses Recht `403` (auch mit allen anderen), mit nur
/// diesem Recht nicht `403`.
#[tokio::test]
async fn jede_route_genau_ein_recht() {
    let e = env().await;
    let (chef, _) = e.verwalter().await;
    let k = e.kontakt("leser@example.test").await;
    let c =
        e.st.create_campaign("Betreff", "Text", None, e.t())
            .await
            .unwrap();
    let gid = benutzer::gruppen(&e.st).await.unwrap()[0].id;
    let routen: Vec<(&str, String, &str)> = vec![
        ("GET", "/verwaltung/api/uebersicht".into(), "kontakte.lesen"),
        ("GET", "/verwaltung/api/empfaenger".into(), "kontakte.lesen"),
        (
            "GET",
            format!("/verwaltung/api/empfaenger/{k}"),
            "kontakte.lesen",
        ),
        (
            "POST",
            "/verwaltung/api/empfaenger".into(),
            "kontakte.anlegen",
        ),
        (
            "POST",
            format!("/verwaltung/api/empfaenger/{k}/abmelden"),
            "kontakte.abmelden",
        ),
        (
            "GET",
            "/verwaltung/api/empfaenger.csv".into(),
            "kontakte.export",
        ),
        ("GET", "/verwaltung/api/versaende".into(), "versand.lesen"),
        (
            "GET",
            format!("/verwaltung/api/versaende/{c}"),
            "versand.lesen",
        ),
        (
            "POST",
            "/verwaltung/api/versaende".into(),
            "versand.bearbeiten",
        ),
        (
            "POST",
            format!("/verwaltung/api/versaende/{c}"),
            "versand.bearbeiten",
        ),
        (
            "POST",
            format!("/verwaltung/api/versaende/{c}/test"),
            "versand.bearbeiten",
        ),
        (
            "POST",
            format!("/verwaltung/api/versaende/{c}/freigeben"),
            "versand.freigeben",
        ),
        (
            "POST",
            format!("/verwaltung/api/versaende/{c}/anhalten"),
            "versand.freigeben",
        ),
        (
            "POST",
            format!("/verwaltung/api/versaende/{c}/fortsetzen"),
            "versand.freigeben",
        ),
        ("POST", "/verwaltung/api/import".into(), "import.ausfuehren"),
        (
            "GET",
            "/verwaltung/api/benutzer".into(),
            "benutzer.verwalten",
        ),
        (
            "POST",
            "/verwaltung/api/benutzer".into(),
            "benutzer.verwalten",
        ),
        (
            "POST",
            format!("/verwaltung/api/benutzer/{chef}/sperren"),
            "benutzer.verwalten",
        ),
        (
            "POST",
            format!("/verwaltung/api/benutzer/{chef}/entsperren"),
            "benutzer.verwalten",
        ),
        (
            "POST",
            format!("/verwaltung/api/benutzer/{chef}/gruppen"),
            "benutzer.verwalten",
        ),
        (
            "GET",
            "/verwaltung/api/protokoll".into(),
            "benutzer.verwalten",
        ),
        ("GET", "/verwaltung/api/gruppen".into(), "gruppen.verwalten"),
        (
            "POST",
            "/verwaltung/api/gruppen".into(),
            "gruppen.verwalten",
        ),
        (
            "POST",
            format!("/verwaltung/api/gruppen/{gid}/rechte"),
            "gruppen.verwalten",
        ),
        (
            "GET",
            "/verwaltung/api/einstellungen".into(),
            "einstellungen.lesen",
        ),
    ];
    for (i, (m, pfad, recht)) in routen.iter().enumerate() {
        let andere: Vec<&str> = RECHTE
            .iter()
            .map(|(r, _)| *r)
            .filter(|r| r != recht)
            .collect();
        let (_, ohne) = e.mit_rechten(&format!("Ohne{i}"), &andere).await;
        let (_, nur) = e.mit_rechten(&format!("Nur{i}"), &[recht]).await;
        let e = &e;
        let r = |w: Wer| async move {
            if *m == "GET" {
                e.get(Some(&w), pfad).await
            } else {
                e.post(Some(&w), pfad, json!({})).await
            }
        };
        let a = r(ohne).await;
        assert_eq!(
            a.status,
            StatusCode::FORBIDDEN,
            "{m} {pfad} ohne {recht}: {}",
            a.body
        );
        assert_eq!(a.json()["fehler"], "recht");
        assert_eq!(a.json()["recht"], *recht);
        let b = r(nur).await;
        assert!(
            b.status != StatusCode::FORBIDDEN && b.status != StatusCode::UNAUTHORIZED,
            "{m} {pfad} mit {recht}: {} {}",
            b.status,
            b.body
        );
    }
}

#[tokio::test]
async fn csrf_schutz_aendert_nichts() {
    let e = env().await;
    let (_, w) = e.verwalter().await;
    let k = e.kontakt("leser@example.test").await;
    let uri = format!("/verwaltung/api/empfaenger/{k}/abmelden");
    // Ohne Token.
    let b = Request::builder()
        .method("POST")
        .uri(&uri)
        .header("content-type", "application/json")
        .header("origin", PUBLIC)
        .header("cookie", format!("nl_verwaltung={}", w.token));
    let r = e.send(b, "{}".into()).await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    assert_eq!(r.json()["fehler"], "csrf");
    // Falsches Token.
    let mut w2 = w.clone();
    w2.csrf = "falsch".into();
    assert_eq!(
        e.post(Some(&w2), &uri, json!({})).await.status,
        StatusCode::FORBIDDEN
    );
    // Fremder Ursprung.
    let b = Request::builder()
        .method("POST")
        .uri(&uri)
        .header("content-type", "application/json")
        .header("origin", "https://boese.example.test")
        .header("cookie", format!("nl_verwaltung={}", w.token))
        .header("x-csrf-token", &w.csrf);
    assert_eq!(e.send(b, "{}".into()).await.status, StatusCode::FORBIDDEN);
    // Kein JSON.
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
    // Mit allem: wirkt.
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
            &format!("/verwaltung/api/benutzer/{chef}/sperren"),
            json!({}),
        )
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{}", r.body);
    assert!(
        r.json()["fehler"]
            .as_str()
            .unwrap()
            .contains("niemanden mehr")
    );
    let r = e
        .post(
            Some(&w),
            &format!("/verwaltung/api/benutzer/{chef}/gruppen"),
            json!({"gruppen": ["Adresspflege"]}),
        )
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT);
    assert!(benutzer::aktiv(&e.st, chef).await.unwrap());
    assert_eq!(
        e.get(Some(&w), "/verwaltung/api/sitzung").await.status,
        StatusCode::OK
    );
}

#[tokio::test]
async fn benutzer_einladen_link_setzen_und_sperren() {
    let e = env().await;
    let (_, w) = e.verwalter().await;
    let r = e
        .post(
            Some(&w),
            "/verwaltung/api/benutzer",
            json!({"email": "pflege@example.test", "name": "Pflege", "gruppen": ["Adresspflege"]}),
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
    let link = m
        .body
        .lines()
        .find(|l| l.contains("/verwaltung/passwort?token="))
        .unwrap()
        .trim()
        .to_string();
    assert!(link.starts_with(PUBLIC));
    let token = link.split("token=").nth(1).unwrap();
    assert_eq!(
        e.get(None, &format!("/verwaltung/api/passwort?token={token}"))
            .await
            .status,
        StatusCode::OK
    );
    let r = e
        .post(
            None,
            "/verwaltung/api/passwort",
            json!({"token": token, "passwort": "kurz"}),
        )
        .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    let r = e
        .post(
            None,
            "/verwaltung/api/passwort",
            json!({"token": token, "passwort": "pflege-passwort-123"}),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    assert!(
        benutzer::pruefe_passwort(&e.st, "pflege@example.test", "pflege-passwort-123")
            .await
            .unwrap()
            .is_some()
    );

    let r = e
        .post(
            Some(&w),
            &format!("/verwaltung/api/benutzer/{id}/sperren"),
            json!({}),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK);
    assert!(!benutzer::aktiv(&e.st, id).await.unwrap());
    let l = e.get(Some(&w), "/verwaltung/api/benutzer").await.json();
    let p = l["benutzer"]
        .as_array()
        .unwrap()
        .iter()
        .find(|b| b["id"] == id)
        .unwrap()
        .clone();
    assert_eq!(p["gesperrt"], true);
    assert!(
        l["gruppen"]
            .as_array()
            .unwrap()
            .iter()
            .any(|g| g == "Adresspflege")
    );
    let log = e.get(Some(&w), "/verwaltung/api/protokoll").await.json();
    assert!(
        log["zeilen"]
            .as_array()
            .unwrap()
            .iter()
            .any(|z| z["action"] == "benutzer.sperren")
    );
}

#[tokio::test]
async fn passwort_vergessen_antwortet_immer_gleich() {
    let e = env().await;
    e.verwalter().await;
    let a = e
        .post(
            None,
            "/verwaltung/api/passwort-vergessen",
            json!({"email": "chef@example.test"}),
        )
        .await;
    let b = e
        .post(
            None,
            "/verwaltung/api/passwort-vergessen",
            json!({"email": "wer@example.test"}),
        )
        .await;
    assert_eq!(a.status, StatusCode::OK);
    assert_eq!((a.status, a.body), (b.status, b.body));
    let m = e.sent().await;
    assert_eq!(m.len(), 1);
    assert_eq!(m[0].to, "chef@example.test");
    assert!(m[0].body.contains("60 Minuten"));
}

#[tokio::test]
async fn empfaenger_anlegen_schickt_bestaetigung_und_bleibt_unbestaetigt() {
    let e = env().await;
    let (_, w) = e.verwalter().await;
    let r = e
        .post(
            Some(&w),
            "/verwaltung/api/empfaenger",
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
            "/verwaltung/api/empfaenger",
            json!({"email": "kein-at"}),
        )
        .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    let log = e.get(Some(&w), "/verwaltung/api/protokoll").await.json();
    assert!(
        log["zeilen"]
            .as_array()
            .unwrap()
            .iter()
            .any(|z| z["action"] == "kontakt.anlegen")
    );
}

#[tokio::test]
async fn empfaenger_suche_filter_einzelansicht_export() {
    let e = env().await;
    let (_, w) = e.verwalter().await;
    let a = e.kontakt("anna@example.test").await;
    e.kontakt("bert@example.test").await;
    e.post(
        Some(&w),
        &format!("/verwaltung/api/empfaenger/{a}/abmelden"),
        json!({}),
    )
    .await;
    let l = e
        .get(Some(&w), "/verwaltung/api/empfaenger?status=abgemeldet")
        .await
        .json();
    let liste = l["empfaenger"].as_array().unwrap();
    assert_eq!(liste.len(), 1);
    assert_eq!(liste[0]["email"], "anna@example.test");
    assert_eq!(l["gesamt"], 1);
    let l = e
        .get(Some(&w), "/verwaltung/api/empfaenger?suche=BERT")
        .await
        .json();
    assert_eq!(l["empfaenger"].as_array().unwrap().len(), 1);
    let l = e
        .get(Some(&w), "/verwaltung/api/empfaenger?status=unbestaetigt")
        .await
        .json();
    assert_eq!(l["empfaenger"][0]["email"], "bert@example.test");
    let d = e
        .get(Some(&w), &format!("/verwaltung/api/empfaenger/{a}"))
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
    let csv = e
        .get(Some(&w), "/verwaltung/api/empfaenger.csv?status=alle")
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
        e.get(Some(&w), "/verwaltung/api/empfaenger/999999")
            .await
            .status,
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
            "/verwaltung/api/versaende",
            json!({"betreff": "Neuigkeiten", "text": "Hallo"}),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    let id = r.json()["id"].as_u64().unwrap();
    let r = e
        .post(
            Some(&w),
            &format!("/verwaltung/api/versaende/{id}"),
            json!({"betreff": "Neuigkeiten im Dezember", "text": "Hallo zusammen"}),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    // Freigabe ohne Test geht nicht.
    let r = e
        .post(
            Some(&w),
            &format!("/verwaltung/api/versaende/{id}/freigeben"),
            json!({"code": "000000"}),
        )
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{}", r.body);
    // Test-Mail geht an die eigene Adresse, nicht an eine angegebene.
    let r = e
        .post(
            Some(&w),
            &format!("/verwaltung/api/versaende/{id}/test"),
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
            &format!("/verwaltung/api/versaende/{id}/freigeben"),
            json!({"code": code}),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    let r = e
        .post(
            Some(&w),
            &format!("/verwaltung/api/versaende/{id}/anhalten"),
            json!({}),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    let d = e
        .get(Some(&w), &format!("/verwaltung/api/versaende/{id}"))
        .await
        .json();
    assert_eq!(d["versand"]["status"], "paused");
    assert_eq!(d["versand"]["betreff"], "Neuigkeiten im Dezember");
    assert!(d["bericht"]["total"].is_number());
    let l = e.get(Some(&w), "/verwaltung/api/versaende").await.json();
    assert_eq!(l["versaende"][0]["id"], id);
    let log = e.get(Some(&w), "/verwaltung/api/protokoll").await.json();
    let z = log["zeilen"].as_array().unwrap();
    assert!(z.iter().any(|z| z["action"] == "versand.freigeben"));
    assert!(z.iter().any(|z| z["action"] == "versand.anhalten"));
}

#[tokio::test]
async fn uebersicht_und_einstellungen_ohne_secrets() {
    let e = env().await;
    let (_, w) = e.verwalter().await;
    e.kontakt("anna@example.test").await;
    let u = e.get(Some(&w), "/verwaltung/api/uebersicht").await.json();
    assert_eq!(u["unbestaetigt"], 1);
    assert_eq!(u["angemeldet"], 0);
    assert!(u["warnungen"].is_array());
    let s = e.get(Some(&w), "/verwaltung/api/einstellungen").await;
    let j = s.json();
    assert_eq!(j["absender"], "Beispielpraxis");
    assert_eq!(j["grenzen"]["pro_stunde"], 500);
    assert_eq!(j["texte"]["knopf"], "Anmelden");
    for verboten in ["passw", "smtp", "mysql", "database"] {
        assert!(
            !s.body.to_lowercase().contains(verboten),
            "{verboten} in {}",
            s.body
        );
    }
}

#[tokio::test]
async fn import_probelauf_speichert_nichts() {
    let e = env().await;
    let (_, w) = e.verwalter().await;
    let csv = std::fs::read_to_string("tests/fixtures/mailchimp/angemeldet.csv").unwrap();
    let body = json!({"dateien": [{"art": "angemeldet", "name": "angemeldet.csv", "inhalt": csv}], "zeitzone": "Europe/Berlin"});
    let r = e
        .post(Some(&w), "/verwaltung/api/import", body.clone())
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    assert_eq!(r.json()["gespeichert"], false);
    let n: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM contacts")
        .fetch_one(e.st.pool())
        .await
        .unwrap();
    assert_eq!(n, 0);
    let mut b = body;
    b["ausfuehren"] = json!(true);
    let r = e.post(Some(&w), "/verwaltung/api/import", b).await;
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
    for p in [
        "/verwaltung",
        "/verwaltung/empfaenger",
        "/verwaltung/passwort",
    ] {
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
        e.get(None, "/verwaltung/api/gibtsnicht").await.status,
        StatusCode::NOT_FOUND
    );
    // Darstellung vor dem ersten Zeichnen: eigenes Skript (keine eingebetteten Skripte erlaubt).
    let t = e.get(None, "/verwaltung/thema.js").await;
    assert_eq!(t.status, StatusCode::OK);
    assert!(
        t.headers["content-type"]
            .to_str()
            .unwrap()
            .starts_with("text/javascript")
    );
    assert!(t.body.contains("classList.toggle('dark'"));
}

#[tokio::test]
async fn anmelden_gedrosselt() {
    let e = env().await;
    e.verwalter().await;
    let falsch = json!({"email": "chef@example.test", "passwort": "falsch-falsch-falsch"});
    for _ in 0..10 {
        let r = e
            .post(None, "/verwaltung/api/anmelden", falsch.clone())
            .await;
        assert_eq!(r.status, StatusCode::UNAUTHORIZED);
    }
    // Der elfte Versuch in derselben Minute wird abgewiesen, auch mit richtigem Passwort.
    let r = e
        .post(
            None,
            "/verwaltung/api/anmelden",
            json!({"email": "chef@example.test", "passwort": "richtig-langes-passwort"}),
        )
        .await;
    assert_eq!(r.status, StatusCode::TOO_MANY_REQUESTS, "{}", r.body);
}
