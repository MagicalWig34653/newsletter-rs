//! Mehrere Kunden in einer Verwaltung (Konzept Mandanten, Stufe 2) gegen eine echte MariaDB, Mails im
//! Speicher: Kunden anlegen und umschalten, Trennung der Daten, Verwalter je Kunde, eigene Anmeldeseite mit
//! Texten, Farbe und Website-Schlüssel, Assistent und Schlüsselwechsel.

#[path = "gemeinsam/aufbau.rs"]
mod aufbau;
use aufbau::{datenbank, options, rp, settings};
mod fake_net;

use axum::Router;
use axum::body::Body;
use axum::extract::ConnectInfo;
use axum::http::{Request, StatusCode};
use chrono::Utc;
use http_body_util::BodyExt;
use newsletter::benutzer;
use newsletter::installation::Installation;
use newsletter::mailer::{Mail, Mailer, SendError};
use newsletter::mailserver::{Mailserver, test_eingabe};
use newsletter::passkey::testgeraet;
use newsletter::proxy::TrustedProxies;
use newsletter::schluessel::{Schluessel, test_schluessel};
use newsletter::store::{self, Store};
use newsletter::versand;
use newsletter::web::{Options, router};
use serde_json::{Value, json};
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use tower::ServiceExt;

const PUBLIC: &str = "http://news.example.test";

/// Merkt sich Absenderadresse und Mail.
#[derive(Default)]
struct MemMailer {
    sent: Mutex<Vec<(String, Mail)>>,
    /// Sending over this host fails like an unreachable server.
    down: Mutex<Option<String>>,
}

#[async_trait::async_trait]
impl Mailer for MemMailer {
    async fn send(&self, ms: &Mailserver, mail: Mail) -> Result<(), SendError> {
        if self.down.lock().unwrap().as_deref() == Some(ms.host.as_str()) {
            return Err(SendError::Temporary("smtp: connection error".into()));
        }
        self.sent
            .lock()
            .unwrap()
            .push((ms.absender_adresse.clone(), mail));
        Ok(())
    }
}

/// Attrappe der Turnstile-Prüfung: besteht immer.
async fn turnstile_immer_gut() -> String {
    let app = Router::new().route(
        "/",
        axum::routing::post(|| async { axum::Json(json!({"success": true})) }),
    );
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}/", l.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(l, app).await.unwrap() });
    url
}

struct Env {
    app: Router,
    st: Store,
    mail: Arc<MemMailer>,
    installation: Arc<Installation>,
}

struct Resp {
    status: StatusCode,
    body: String,
}

impl Resp {
    fn json(&self) -> Value {
        serde_json::from_str(&self.body)
            .unwrap_or_else(|e| panic!("kein JSON ({e}): {} {}", self.status, self.body))
    }
    fn ok(&self) -> Value {
        assert_eq!(self.status, StatusCode::OK, "{}", self.body);
        self.json()
    }
}

/// Angemeldet, mit gewähltem Kunden (Kopf `X-Mandant`).
#[derive(Clone)]
struct Wer {
    id: u64,
    token: String,
    csrf: String,
    mandant: Option<u64>,
}

impl Wer {
    fn bei(&self, mandant: u64) -> Wer {
        Wer {
            mandant: Some(mandant),
            ..self.clone()
        }
    }
}

async fn env() -> Env {
    let st = datenbank("praxis@example.test").await;
    let mail = Arc::new(MemMailer::default());
    let installation = Installation::neu(false, vec![], TrustedProxies::default());
    // Die Testmailserver liegen auf 127.0.0.1.
    installation.interne_ziele_erlauben(true);
    let app = router(Options {
        passkey: Some(rp(PUBLIC)),
        turnstile_url: turnstile_immer_gut().await,
        ..options(&st, mail.clone(), PUBLIC, installation.clone())
    });
    Env {
        app,
        st,
        mail,
        installation,
    }
}

impl Env {
    async fn send(&self, b: axum::http::request::Builder, body: String) -> Resp {
        let mut r = b
            .header("host", "news.example.test")
            .body(Body::from(body))
            .unwrap();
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

    fn kopf(b: axum::http::request::Builder, w: Option<&Wer>) -> axum::http::request::Builder {
        let Some(w) = w else { return b };
        let b = b
            .header("cookie", format!("nl_verwaltung={}", w.token))
            .header("x-csrf-token", &w.csrf);
        match w.mandant {
            Some(m) => b.header("x-mandant", m.to_string()),
            None => b,
        }
    }

    async fn get(&self, w: Option<&Wer>, uri: &str) -> Resp {
        let b = Request::builder().method("GET").uri(uri);
        self.send(Self::kopf(b, w), String::new()).await
    }

    async fn post(&self, w: Option<&Wer>, uri: &str, v: Value) -> Resp {
        let b = Request::builder()
            .method("POST")
            .uri(uri)
            .header("content-type", "application/json")
            .header("origin", PUBLIC)
            .header("x-mail-bestaetigt", "ja");
        self.send(Self::kopf(b, w), v.to_string()).await
    }

    /// Erster Klick, noch ohne die Bestätigung der Mail.
    async fn post_roh(&self, w: Option<&Wer>, uri: &str, v: Value) -> Resp {
        let b = Request::builder()
            .method("POST")
            .uri(uri)
            .header("content-type", "application/json")
            .header("origin", PUBLIC);
        self.send(Self::kopf(b, w), v.to_string()).await
    }

    async fn sitzung(&self, id: u64) -> Wer {
        let (token, csrf) = benutzer::sitzung_anlegen(&self.st, id, "192.0.2.1", Utc::now())
            .await
            .unwrap();
        Wer {
            id,
            token,
            csrf,
            mandant: None,
        }
    }

    /// Erster Verwalter wie nach der Einrichtung: Gruppe „Verwaltung“ und Superadmin.
    async fn chef(&self) -> Wer {
        let (id, _) = testgeraet::person(
            &self.st,
            &rp(PUBLIC),
            "chef@example.test",
            "Chef",
            &["Verwaltung"],
            Utc::now(),
        )
        .await;
        sqlx::query("UPDATE users SET superadmin = 1 WHERE id = ?")
            .bind(id)
            .execute(self.st.pool())
            .await
            .unwrap();
        self.sitzung(id).await
    }

    /// Legt über die Oberfläche einen Kunden an.
    async fn kunde(&self, chef: &Wer, name: &str) -> u64 {
        self.post(Some(chef), "/admin/api/customers", json!({"name": name}))
            .await
            .ok()["id"]
            .as_u64()
            .expect("id")
    }

    /// Creates a mail server over the UI and assigns it to the chosen customer.
    /// The sender created along with a mail server (card CE415332); `null` and unknown ids stay as they are.
    async fn sender_for(&self, server: impl Into<Value>) -> Value {
        let v = server.into();
        let Some(id) = v.as_u64() else {
            return Value::Null;
        };
        self.st
            .senders()
            .await
            .unwrap()
            .into_iter()
            .find(|s| s.mail_server_id == id)
            .map_or(v, |s| json!(s.id))
    }

    async fn mailserver(&self, w: &Wer, absender: &str, name: &str) -> u64 {
        let id = self
            .post(
                Some(w),
                "/admin/api/mail-servers",
                json!({"bezeichnung": format!("Post {name}"), "host": "127.0.0.1", "port": 1025,
                       "tls": "none", "absender_name": name, "absender_adresse": absender,
                       "pro_minute": 0, "pro_stunde": 0, "pro_tag": 0}),
            )
            .await
            .ok()["id"]
            .as_u64()
            .unwrap();
        let sender = self.sender_for(id).await;
        self.post(
            Some(w),
            "/admin/api/senders/assignment",
            json!({"sender": sender}),
        )
        .await
        .ok();
        id
    }

    /// Wartet auf eine Mail an `an` und liefert Absender und Mail (die letzte).
    async fn mail_an(&self, an: &str) -> (String, Mail) {
        for _ in 0..200 {
            if let Some(m) = self
                .mail
                .sent
                .lock()
                .unwrap()
                .iter()
                .rev()
                .find(|(_, m)| m.to == an)
            {
                return (m.0.clone(), m.1.clone());
            }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
        panic!("keine Mail an {an}");
    }
}

fn namen(v: &Value, liste: &str, feld: &str) -> Vec<String> {
    v[liste]
        .as_array()
        .unwrap_or_else(|| panic!("{liste} fehlt: {v}"))
        .iter()
        .map(|x| x[feld].as_str().unwrap_or_default().to_string())
        .collect()
}

/// Token hinter `…{pfad}?token=` im Mailtext.
fn token(text: &str, pfad: &str) -> String {
    let marke = format!("{pfad}?token=");
    let i = text
        .find(&marke)
        .unwrap_or_else(|| panic!("kein {marke} in:\n{text}"));
    text[i + marke.len()..]
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
        .collect()
}

#[tokio::test]
async fn superadmin_legt_kunden_an_benennt_um_und_andere_duerfen_das_nicht() {
    let e = env().await;
    let chef = e.chef().await;
    let s = e.get(Some(&chef), "/admin/api/session").await.ok();
    assert_eq!(s["superadmin"], true, "{s}");
    assert_eq!(s["mandant"]["id"], 1);

    let id = e.kunde(&chef, "Beispielverein Süd").await;
    let l = e.get(Some(&chef), "/admin/api/customers").await.ok();
    assert_eq!(
        namen(&l, "mandanten", "name"),
        ["Standard", "Beispielverein Süd"]
    );
    assert_eq!(l["mandanten"][1]["kennung"], "beispielverein-sued");
    assert_eq!(
        l["mandanten"][1]["anmeldeseite"],
        format!("{PUBLIC}/c/beispielverein-sued/subscribe")
    );

    e.post(
        Some(&chef),
        &format!("/admin/api/customers/{id}"),
        json!({"name": "Beispielverein"}),
    )
    .await
    .ok();
    let s = e.get(Some(&chef.bei(id)), "/admin/api/session").await.ok();
    assert_eq!(s["mandant"]["name"], "Beispielverein", "{s}");
    // Der Seitenkopf nimmt den Kundennamen; die Sitzung nennt keinen Absender mehr.
    assert!(s.get("absender").is_none(), "{s}");
    assert_eq!(
        namen(&s, "mandanten", "name"),
        ["Standard", "Beispielverein"]
    );
    // Roles are the same for every newsletter, so the new one has them right away.
    let g = e.get(Some(&chef.bei(id)), "/admin/api/roles").await.ok();
    assert_eq!(namen(&g, "roles", "name"), ["Adresspflege", "Verwaltung"]);

    // Doppelte Namen und leere Namen werden abgelehnt.
    for name in ["Beispielverein", "  "] {
        let r = e
            .post(Some(&chef), "/admin/api/customers", json!({"name": name}))
            .await;
        assert_eq!(r.status, StatusCode::CONFLICT, "{name:?}: {}", r.body);
    }

    // Ohne Superadmin: weder auflisten noch anlegen, und kein fremder Kunde.
    let (uid, _) = benutzer::anlegen(
        &e.st,
        "mitarbeit@example.test",
        "Mitarbeit",
        &["Verwaltung"],
        None,
        benutzer::link_ttl(),
        Utc::now(),
    )
    .await
    .unwrap();
    let u = e.sitzung(uid).await;
    assert_eq!(
        e.post(Some(&u), "/admin/api/customers", json!({"name": "X"}))
            .await
            .status,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        e.get(Some(&u.bei(id)), "/admin/api/session").await.status,
        StatusCode::FORBIDDEN
    );
}

/// `newsletter.bearbeiten` renames in the UI too, not only in the chat: the page „Newsletter“ lists and renames the
/// newsletters the person holds the right for, and nothing else (card AB3A585F, finding B3).
#[tokio::test]
async fn right_to_edit_renames_own_newsletters_only() {
    let e = env().await;
    let chef = e.chef().await;
    let other = e.kunde(&chef, "Beispielverein").await;
    for (role, rights) in [
        ("Rename", &["newsletter.bearbeiten"][..]),
        ("Read", &["kontakte.lesen"][..]),
    ] {
        benutzer::create_role(&e.st, role, "", rights, "web", None, Utc::now())
            .await
            .unwrap();
    }
    let mut people = vec![];
    for (email, role) in [
        ("rename@example.test", "Rename"),
        ("read@example.test", "Read"),
    ] {
        let (id, _) = benutzer::anlegen(
            &e.st,
            email,
            "Beispielperson",
            &[role],
            None,
            benutzer::link_ttl(),
            Utc::now(),
        )
        .await
        .unwrap();
        people.push(e.sitzung(id).await);
    }
    let (editor, reader) = (&people[0], &people[1]);

    let l = e.get(Some(editor), "/admin/api/customers").await.ok();
    assert_eq!(namen(&l, "mandanten", "name"), ["Standard"]);
    e.post(
        Some(editor),
        "/admin/api/customers/1",
        json!({"name": "Beispielpraxis"}),
    )
    .await
    .ok();
    let s = e.get(Some(editor), "/admin/api/session").await.ok();
    assert_eq!(s["mandant"]["name"], "Beispielpraxis", "{s}");

    let foreign = format!("/admin/api/customers/{other}");
    let denied = [
        e.post(Some(editor), &foreign, json!({"name": "Fremd"}))
            .await,
        e.get(Some(reader), "/admin/api/customers").await,
        e.post(
            Some(reader),
            "/admin/api/customers/1",
            json!({"name": "Fremd"}),
        )
        .await,
        e.get(Some(editor), "/admin/api/newsletter-groups").await,
    ];
    for r in denied {
        assert_eq!(r.status, StatusCode::FORBIDDEN, "{}", r.body);
    }
    let l = e.get(Some(&chef), "/admin/api/customers").await.ok();
    assert_eq!(
        namen(&l, "mandanten", "name"),
        ["Beispielpraxis", "Beispielverein"]
    );
}

#[tokio::test]
async fn daten_der_kunden_sind_getrennt() {
    let e = env().await;
    let chef = e.chef().await;
    let m2 = e.kunde(&chef, "Beispielverein").await;
    let zwei = chef.bei(m2);
    let ms_verein = e
        .mailserver(&zwei, "verein@example.test", "Beispielverein")
        .await;

    // Kunde 1 hat zusätzlich einen eigenen Kontakt, den der Verein nie sehen darf.
    let nur_praxis = e
        .post(
            Some(&chef),
            "/admin/api/recipients",
            json!({"email": "nur-praxis@example.test"}),
        )
        .await
        .ok()["id"]
        .clone();
    // Dieselbe Adresse bei beiden Kunden.
    let gleich = json!({"email": "doppelt@example.test"});
    let k1 = e
        .post(Some(&chef), "/admin/api/recipients", gleich.clone())
        .await
        .ok()["id"]
        .clone();
    let k2 = e
        .post(Some(&zwei), "/admin/api/recipients", gleich)
        .await
        .ok()["id"]
        .clone();
    assert_ne!(k1, k2);
    let l = e.get(Some(&zwei), "/admin/api/recipients").await.ok();
    assert_eq!(l["gesamt"], 1);
    assert_eq!(l["empfaenger"][0]["id"], k2);
    // Empfänger des anderen Kunden weder lesen noch ändern: Adresse bleibt, wie sie war.
    assert_eq!(
        e.post(
            Some(&zwei),
            &format!("/admin/api/recipients/{nur_praxis}/address"),
            json!({"email": "uebernommen@example.test"})
        )
        .await
        .status,
        StatusCode::NOT_FOUND
    );
    let p = e
        .get(Some(&chef), &format!("/admin/api/recipients/{nur_praxis}"))
        .await
        .ok();
    assert!(p.to_string().contains("nur-praxis@example.test"), "{p}");
    assert!(!p.to_string().contains("uebernommen@example.test"), "{p}");
    assert_eq!(
        e.get(Some(&zwei), &format!("/admin/api/recipients/{k1}"))
            .await
            .status,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        e.post(
            Some(&zwei),
            &format!("/admin/api/recipients/{k1}/unsubscribe"),
            json!({})
        )
        .await
        .status,
        StatusCode::NOT_FOUND
    );
    // CSV-Link ohne Kopf, mit ?kunde=
    let csv = e
        .get(
            Some(&chef),
            &format!("/admin/api/recipients.csv?kunde={m2}"),
        )
        .await;
    assert_eq!(csv.body.lines().count(), 2, "{}", csv.body);
    assert!(csv.body.contains("doppelt@example.test"), "{}", csv.body);
    assert!(
        !csv.body.contains("nur-praxis@example.test"),
        "{}",
        csv.body
    );
    let csv1 = e
        .get(Some(&chef), "/admin/api/recipients.csv?kunde=1")
        .await;
    assert_eq!(csv1.body.lines().count(), 3, "{}", csv1.body);
    assert!(
        csv1.body.contains("nur-praxis@example.test"),
        "{}",
        csv1.body
    );

    // Newsletter des einen Kunden gibt es beim anderen nicht.
    let v1 = e
        .post(
            Some(&chef),
            "/admin/api/campaigns",
            json!({"betreff": "Nur Praxis", "text": "Hallo"}),
        )
        .await
        .ok()["id"]
        .clone();
    let v = e.get(Some(&zwei), "/admin/api/campaigns").await.ok();
    assert_eq!(v["versaende"].as_array().unwrap().len(), 0);
    for (pfad, body) in [
        ("", json!({"betreff": "Übernommen", "text": "x"})),
        ("/test", json!({})),
        ("/release", json!({"code": "000000"})),
        ("/pause", json!({})),
        ("/resume", json!({})),
    ] {
        let r = e
            .post(
                Some(&zwei),
                &format!("/admin/api/campaigns/{v1}{pfad}"),
                body,
            )
            .await;
        assert_eq!(r.status, StatusCode::NOT_FOUND, "{pfad}: {}", r.body);
    }
    assert_eq!(
        e.get(Some(&zwei), &format!("/admin/api/campaigns/{v1}"))
            .await
            .status,
        StatusCode::NOT_FOUND
    );
    let u = e.get(Some(&zwei), "/admin/api/overview").await.ok();
    assert_eq!(u["unbestaetigt"], 1);

    // Mailserver gehören der ganzen Installation (Karte 9BF35111): Der Verein versendet über den ihm zugewiesenen,
    // ein Entwurf hat keine eigene Wahl, und die Zuweisung des einen Newsletters gilt nicht für den anderen.
    let v2 = e
        .post(
            Some(&zwei),
            "/admin/api/campaigns",
            json!({"betreff": "Nur Verein", "text": "Hallo"}),
        )
        .await
        .ok()["id"]
        .as_u64()
        .unwrap();
    let gewaehlt: Option<u64> =
        sqlx::query_scalar("SELECT mailserver_id FROM campaigns WHERE id = ?")
            .bind(v2)
            .fetch_one(e.st.pool())
            .await
            .unwrap();
    assert_eq!(
        gewaehlt,
        Some(ms_verein),
        "Entwurf nicht über den zugewiesenen"
    );
    let r = e
        .post(
            Some(&zwei),
            &format!("/admin/api/campaigns/{v2}/mail-servers"),
            json!({"sender": e.sender_for(1).await}),
        )
        .await;
    assert!(!r.status.is_success(), "Wahl im Entwurf: {}", r.body);
    let l = e.get(Some(&zwei), SENDERS).await.ok();
    assert_eq!(l["assignment"], e.sender_for(ms_verein).await, "{l}");
    let l = e.get(Some(&chef), SENDERS).await.ok();
    assert_eq!(l["assignment"], json!(null), "{l}");

    // Accounts and audit log
    // Konten des anderen Kunden: sperren, entsperren, Link und Gruppen führen ins Leere, nichts ändert sich.
    let konto = e
        .post(
            Some(&chef),
            "/admin/api/users",
            json!({"email": "praxiskonto@example.test", "name": "Praxiskonto", "roles": ["Verwaltung"]}),
        )
        .await
        .ok()["id"]
        .as_u64()
        .unwrap();
    for (pfad, body) in [
        ("block", json!({})),
        ("unblock", json!({})),
        ("link", json!({})),
        ("roles", json!({"roles": []})),
    ] {
        let r = e
            .post(
                Some(&zwei),
                &format!("/admin/api/users/{konto}/{pfad}"),
                body,
            )
            .await;
        assert_eq!(r.status, StatusCode::NOT_FOUND, "{pfad}: {}", r.body);
    }
    let l = e.get(Some(&chef), "/admin/api/users").await.ok();
    let zeile = l["benutzer"]
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["id"] == konto)
        .expect("Konto beim ersten Kunden")
        .clone();
    assert_eq!(zeile["roles"], json!(["Verwaltung"]), "{zeile}");
    assert_eq!(zeile["gesperrt"], false, "{zeile}");
    let p = e.get(Some(&zwei), "/admin/api/audit-log").await.ok();
    assert!(!p.to_string().contains("Nur Praxis"), "{p}");

    // Import landet beim gewählten Kunden.
    e.post(
        Some(&zwei),
        "/admin/api/import",
        json!({"dateien": [{"art": "angemeldet", "name": "a.csv",
            "inhalt": "\"Email Address\",CONFIRM_TIME\nimport@example.test,2025-01-01 10:00:00\n"}],
            "ausfuehren": true}),
    )
    .await
    .ok();
    let l = e.get(Some(&zwei), "/admin/api/recipients").await.ok();
    assert_eq!(l["gesamt"], 2, "{l}");
    let l = e.get(Some(&chef), "/admin/api/recipients").await.ok();
    assert_eq!(l["gesamt"], 2, "{l}");
}

#[tokio::test]
async fn versand_nur_an_empfaenger_des_kunden_mit_dessen_absender_und_links() {
    let e = env().await;
    let chef = e.chef().await;
    let m2 = e.kunde(&chef, "Beispielverein").await;
    let zwei = chef.bei(m2);
    e.mailserver(&zwei, "verein@example.test", "Beispielverein")
        .await;
    // Mailserver gibt es nicht kundenübergreifend; je ein bestätigter Empfänger.
    for (m, wer) in [(1u64, "praxis-leser"), (m2, "verein-leser")] {
        sqlx::query(
            "INSERT INTO contacts (mandant_id, email, status, source, unsubscribe_token) VALUES (?, ?, 'subscribed', 'test', ?)",
        )
        .bind(m)
        .bind(format!("{wer}@example.test"))
        .bind(format!("tok-{wer}"))
        .execute(e.st.pool())
        .await
        .unwrap();
    }
    // Beide Kunden haben eine eigene Rückmeldungsadresse; der Bericht geht nur an die des Versandkunden.
    for (kunde, adresse) in [
        (1u64, "rueckmeldung@example.test"),
        (m2, "verein-bericht@example.test"),
    ] {
        newsletter::mandanten::angaben_setzen(
            &e.st.fuer(kunde),
            &newsletter::mandanten::Angaben {
                rueckmeldung_an: Some(adresse.into()),
                ..Default::default()
            },
            &test_schluessel(),
            None,
            Utc::now(),
        )
        .await
        .unwrap();
    }
    let v = e
        .post(
            Some(&zwei),
            "/admin/api/campaigns",
            json!({"betreff": "Vereinsnachricht", "text": "Hallo"}),
        )
        .await
        .ok()["id"]
        .clone();
    let r = e
        .post(
            Some(&zwei),
            &format!("/admin/api/campaigns/{v}/test"),
            json!({}),
        )
        .await
        .ok();
    // The sender's domain is not checked yet: the test mail says so, sending still works (card CE415332).
    assert!(
        r["sender_warning"]
            .as_str()
            .is_some_and(|w| w.contains("example.test") && w.contains("Absender")),
        "{r}"
    );
    let (_, test) = e.mail_an("chef@example.test").await;
    let code: String = test
        .body
        .split("Freigabe-Code: ")
        .nth(1)
        .unwrap()
        .chars()
        .take(6)
        .collect();
    let n = e
        .post(
            Some(&zwei),
            &format!("/admin/api/campaigns/{v}/release"),
            json!({"code": code}),
        )
        .await
        .ok();
    assert_eq!(n["sendungen"], 1);
    assert!(n["sender_warning"].is_string(), "{n}");
    versand::run_once(&e.st, e.mail.as_ref(), &settings(PUBLIC), Utc::now())
        .await
        .unwrap();
    let (von, m) = e.mail_an("verein-leser@example.test").await;
    assert_eq!(von, "verein@example.test");
    assert!(
        m.body
            .contains(&format!("{PUBLIC}/c/beispielverein/unsubscribe?token=")),
        "{}",
        m.body
    );
    let alle = e.mail.sent.lock().unwrap();
    assert!(
        alle.iter()
            .all(|(_, m)| m.to != "praxis-leser@example.test"),
        "Empfänger des anderen Kunden angeschrieben"
    );
    // Die Rückmeldung gehört dem Kunden des Versands (positiv), die des ersten Kunden bleibt still.
    assert!(
        alle.iter()
            .any(|(_, m)| m.to == "verein-bericht@example.test"),
        "keine Rückmeldung an den Kunden des Versands"
    );
    assert!(
        alle.iter()
            .all(|(_, m)| m.to != "rueckmeldung@example.test"),
        "Bericht an den falschen Kunden"
    );
}

/// Rückfrage vor der Einladung, wenn die Adresse schon ein Konto hat: nur der Hinweis, kein Link. Wer nicht alle
/// Kunden verwaltet, erfährt aus der Rückfrage nichts über Konten anderer Kunden (wie bisher erst die Antwort).
#[tokio::test]
async fn einladen_bestehendes_konto_nennt_nur_den_hinweis() {
    let e = env().await;
    let chef = e.chef().await;
    let m2 = e.kunde(&chef, "Beispielverein").await;
    let zwei = chef.bei(m2);
    e.mailserver(&zwei, "verein@example.test", "Beispielverein")
        .await;
    let id = e
        .post(
            Some(&zwei),
            "/admin/api/users",
            json!({"email": "vorstand@example.test", "name": "Vorstand", "roles": ["Verwaltung"]}),
        )
        .await
        .ok()["id"]
        .as_u64()
        .unwrap();
    let v = e.sitzung(id).await;
    benutzer::anlegen(
        &e.st,
        "beide@example.test",
        "Beide",
        &["Adresspflege"],
        None,
        benutzer::link_ttl(),
        Utc::now(),
    )
    .await
    .unwrap();
    let einladung =
        json!({"email": "beide@example.test", "name": "Egal", "roles": ["Adresspflege"]});
    let vorher = e.mail.sent.lock().unwrap().len();

    let r = e
        .post_roh(Some(&zwei), "/admin/api/users", einladung.clone())
        .await;
    assert_eq!(r.status.as_u16(), 428, "{}", r.body);
    let m = &r.json()["mail"];
    assert_eq!(m["an"], "beide@example.test");
    assert!(m["gueltig"].is_null(), "kein neuer Link: {m}");
    assert!(
        m["hinweis"]
            .as_str()
            .unwrap()
            .contains("Hinweis auf den weiteren Zugang"),
        "{m}"
    );

    let r = e.post_roh(Some(&v), "/admin/api/users", einladung).await;
    // Wer nicht alle Kunden verwaltet, darf das Konto nicht verbinden: keine Rückfrage, die eine Mail
    // ankündigt, sondern gleich die Meldung des Servers (sie nannte das Konto auch vorher erst nach dem „Ja“).
    assert_eq!(r.status.as_u16(), 409, "{}", r.body);
    assert!(r.body.contains("anderen Newsletter"), "{}", r.body);
    assert_eq!(e.mail.sent.lock().unwrap().len(), vorher, "keine Mail");
}

#[tokio::test]
async fn verwalter_je_kunde_einladen() {
    let e = env().await;
    let chef = e.chef().await;
    let m2 = e.kunde(&chef, "Beispielverein").await;
    let zwei = chef.bei(m2);
    e.mailserver(&zwei, "verein@example.test", "Beispielverein")
        .await;
    let id = e
        .post(
            Some(&zwei),
            "/admin/api/users",
            json!({"email": "vorstand@example.test", "name": "Vorstand", "roles": ["Verwaltung"]}),
        )
        .await
        .ok()["id"]
        .as_u64()
        .unwrap();
    let (von, m) = e.mail_an("vorstand@example.test").await;
    assert_eq!(von, "verein@example.test");
    assert!(m.body.contains("/admin/setup?token="));

    let v = e.sitzung(id).await;
    let s = e.get(Some(&v), "/admin/api/session").await.ok();
    assert_eq!(s["superadmin"], false);
    assert_eq!(s["mandant"]["id"], m2, "ohne Angabe der eigene Kunde: {s}");
    assert_eq!(namen(&s, "mandanten", "name"), ["Beispielverein"]);
    assert!(
        s["rechte"]
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r == "benutzer.verwalten"),
        "{s}"
    );
    assert_eq!(
        e.get(Some(&v.bei(1)), "/admin/api/recipients").await.status,
        StatusCode::FORBIDDEN
    );
    // Sieht nur die Personen des eigenen Kunden (der Superadmin ist nicht Mitglied).
    let l = e.get(Some(&v), "/admin/api/users").await.ok();
    assert_eq!(namen(&l, "benutzer", "email"), ["vorstand@example.test"]);
    assert_eq!(
        e.post(
            Some(&v),
            &format!("/admin/api/users/{}/block", chef.id),
            json!({})
        )
        .await
        .status,
        StatusCode::NOT_FOUND
    );

    // Jemand vom ersten Kunden bekommt zusätzlich Zugang beim zweiten.
    let (erst, _) = benutzer::anlegen(
        &e.st,
        "beide@example.test",
        "Beide",
        &["Adresspflege"],
        None,
        benutzer::link_ttl(),
        Utc::now(),
    )
    .await
    .unwrap();
    // Verbinden darf nur, wer alle Kunden verwaltet: sonst käme ein Kunde an Konten eines anderen.
    let einladung =
        json!({"email": "beide@example.test", "name": "Egal", "roles": ["Adresspflege"]});
    let r = e
        .post(Some(&v), "/admin/api/users", einladung.clone())
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{}", r.body);
    let r = e
        .post(Some(&chef.bei(m2)), "/admin/api/users", einladung)
        .await
        .ok();
    assert_eq!(r["id"], erst);
    e.mail_an("beide@example.test").await;
    let b = e.sitzung(erst).await;
    let s = e.get(Some(&b), "/admin/api/session").await.ok();
    assert_eq!(
        namen(&s, "mandanten", "name"),
        ["Standard", "Beispielverein"]
    );
    // Ein Verwalter eines Kunden darf diese Person nicht überall sperren, wohl aber hier entrechten.
    let r = e
        .post(
            Some(&v),
            &format!("/admin/api/users/{erst}/block"),
            json!({}),
        )
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{}", r.body);
    let l = e.get(Some(&v), "/admin/api/users").await.ok();
    let zeile = l["benutzer"]
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["id"] == erst)
        .unwrap()
        .clone();
    assert_eq!(zeile["sperrbar"], false, "{zeile}");
    e.post(
        Some(&v),
        &format!("/admin/api/users/{erst}/remove"),
        json!({}),
    )
    .await
    .ok();
    // Beim ersten Kunden bleibt die Gruppe.
    let l = e.get(Some(&chef), "/admin/api/users").await.ok();
    let zeile = l["benutzer"]
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["id"] == erst)
        .unwrap()
        .clone();
    assert_eq!(zeile["roles"], json!(["Adresspflege"]));
}

/// Karte 92CD8770: Adressen je Kunde; öffentlich nur, was eingetragen ist.
async fn datenschutz_und_impressum(e: &Env, zwei: &Wer) {
    let ziel = "/admin/api/settings";
    let oeffentlich = "/api/settings?kunde=beispielverein";
    let adresse = "https://verein.example.test/datenschutz";
    let s = e.get(None, oeffentlich).await.ok();
    assert_eq!(s["datenschutz_url"], Value::Null, "{s}");
    assert_eq!(s["impressum_url"], Value::Null, "{s}");
    e.post(
        Some(zwei),
        ziel,
        json!({"datenschutz_url": format!("  {adresse} "), "impressum_url": "http://verein.example.test/impressum?a=1&b=2"}),
    )
    .await
    .ok();
    let s = e.get(None, oeffentlich).await.ok();
    assert_eq!(s["datenschutz_url"], adresse, "{s}");
    assert_eq!(
        s["impressum_url"],
        "http://verein.example.test/impressum?a=1&b=2"
    );
    // Der andere Kunde bleibt ohne.
    let eins = e.get(None, "/api/settings").await.ok();
    assert_eq!(eins["datenschutz_url"], Value::Null, "{eins}");
    let v = e.get(Some(zwei), ziel).await.ok();
    assert_eq!(v["eigene"]["datenschutz_url"], adresse, "{v}");
    assert_eq!(v["kunde"]["datenschutz_url"], adresse, "{v}");

    let lang = format!("https://verein.example.test/{}", "a".repeat(500));
    for wert in [
        "javascript:alert(1)",
        "data:text/html,x",
        "mailto:info@verein.example.test",
        "//verein.example.test/datenschutz",
        "verein.example.test/datenschutz",
        "https://",
        "https:verein.example.test",
        "https://verein.example.test/mit leerzeichen",
        "https://verein.example.test/zwei\nzeilen",
        lang.as_str(),
    ] {
        for feld in ["datenschutz_url", "impressum_url"] {
            let r = e.post(Some(zwei), ziel, json!({feld: wert})).await;
            assert_eq!(
                r.status,
                StatusCode::UNPROCESSABLE_ENTITY,
                "{feld} {wert}: {}",
                r.body
            );
        }
    }
    assert_eq!(
        e.get(None, oeffentlich).await.ok()["datenschutz_url"],
        adresse
    );
    // Weglassen heißt „bleibt“, leer heißt „entfernen“.
    e.post(Some(zwei), ziel, json!({"datenschutz_url": ""}))
        .await
        .ok();
    let s = e.get(None, oeffentlich).await.ok();
    assert_eq!(s["datenschutz_url"], Value::Null, "{s}");
    assert_eq!(
        s["impressum_url"],
        "http://verein.example.test/impressum?a=1&b=2"
    );
}

#[tokio::test]
async fn anmeldeseite_texte_farbe_und_website_schluessel_je_kunde() {
    let e = env().await;
    let chef = e.chef().await;
    let m2 = e.kunde(&chef, "Beispielverein").await;
    let zwei = chef.bei(m2);
    e.mailserver(&zwei, "verein@example.test", "Beispielverein")
        .await;
    let schluessel = "v".repeat(40);
    newsletter::mandanten::angaben_setzen(
        &e.st.fuer(m2),
        &newsletter::mandanten::Angaben {
            website_schluessel: Some(schluessel.clone()),
            ..Default::default()
        },
        &test_schluessel(),
        None,
        Utc::now(),
    )
    .await
    .unwrap();
    e.post(
        Some(&zwei),
        "/admin/api/settings",
        json!({"akzentfarbe": "#aa3300", "thema": "Neues aus dem Verein"}),
    )
    .await
    .ok();
    let r = e.get(Some(&zwei), "/admin/api/settings").await;
    let v = r.ok();
    assert_eq!(v["kunde"]["akzentfarbe"], "#aa3300", "{v}");
    assert_eq!(v["kunde"]["website"], true);
    assert!(!r.body.contains(&schluessel), "Geheimnis in der Antwort");
    let gespeichert: String =
        sqlx::query_scalar("SELECT website_schluessel FROM mandanten WHERE id = ?")
            .bind(m2)
            .fetch_one(e.st.pool())
            .await
            .unwrap();
    assert!(gespeichert.starts_with("v1:"), "{gespeichert}");

    // Ungültiges wird abgelehnt.
    for (feld, wert) in [
        ("akzentfarbe", "rot"),
        ("website_schluessel", &"t".repeat(40)),
        ("thema", "Zeile\nzwei"),
    ] {
        let r = e
            .post(Some(&zwei), "/admin/api/settings", json!({feld: wert}))
            .await;
        assert_eq!(
            r.status,
            StatusCode::UNPROCESSABLE_ENTITY,
            "{feld}: {}",
            r.body
        );
    }

    // Öffentliche Seite je Kunde
    let s = e.get(None, "/api/settings?kunde=beispielverein").await.ok();
    assert_eq!(s["absender"], "Beispielverein");
    assert_eq!(s["thema"], "Neues aus dem Verein");
    let eins = e.get(None, "/api/settings").await.ok();
    assert_eq!(eins["thema"], "");
    datenschutz_und_impressum(&e, &zwei).await;
    assert_eq!(eins["absender"], "Beispielpraxis");
    let seite = e.get(None, "/c/beispielverein/subscribe").await;
    assert_eq!(seite.status, StatusCode::OK);
    assert!(
        seite.body.contains("/c/beispielverein/theme.css"),
        "{}",
        seite.body
    );
    let css = e.get(None, "/c/beispielverein/theme.css").await.body;
    assert!(css.contains("#aa3300"), "{css}");
    assert!(!e.get(None, "/theme.css").await.body.contains("#aa3300"));
    assert_eq!(
        e.get(None, "/c/gibtsnicht/subscribe").await.status,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        e.get(None, "/api/settings?kunde=gibtsnicht").await.status,
        StatusCode::NOT_FOUND
    );

    // Anmeldung über die Seite: Kontakt beim Kunden, Links mit seinem Pfad, Willkommen mit seinem Thema.
    e.post(
        None,
        "/api/subscribe",
        json!({"email": "mitglied@example.test", "einwilligung": true, "kunde": "beispielverein"}),
    )
    .await
    .ok();
    let (von, m) = e.mail_an("mitglied@example.test").await;
    assert_eq!(von, "verein@example.test");
    assert!(
        m.body
            .contains(&format!("{PUBLIC}/c/beispielverein/confirm?token=")),
        "{}",
        m.body
    );
    let r = e
        .post(
            None,
            "/api/confirm",
            json!({"token": token(&m.body, "/confirm")}),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    let (von, w) = e.mail_an("mitglied@example.test").await;
    assert_eq!(von, "verein@example.test");
    assert!(w.body.contains("Neues aus dem Verein"), "{}", w.body);
    assert!(w.body.contains("/c/beispielverein/unsubscribe?token="));
    let m_id: u64 = sqlx::query_scalar("SELECT mandant_id FROM contacts WHERE email = ?")
        .bind("mitglied@example.test")
        .fetch_one(e.st.pool())
        .await
        .unwrap();
    assert_eq!(m_id, m2);

    // The customer-wide Turnstile secret of the earlier setup (not editable any more; forms have their own).
    sqlx::query("UPDATE mandanten SET turnstile_secret = ? WHERE id = ?")
        .bind(test_schluessel().verschluesseln("geheim-verein"))
        .bind(m2)
        .execute(e.st.pool())
        .await
        .unwrap();
    // Website-Server: der Schlüssel bestimmt den Kunden.
    let body =
        json!({"email": "web@example.test", "einwilligung": true, "leser_ip": "198.51.100.4",
                      "turnstile": "antwort"})
        .to_string();
    let zeit = Utc::now().timestamp();
    let b = Request::builder()
        .method("POST")
        .uri("/api/website/anmelden")
        .header("content-type", "application/json")
        .header("x-newsletter-zeit", zeit.to_string())
        .header(
            "x-newsletter-signatur",
            newsletter::website::signatur(&schluessel, zeit, body.as_bytes()),
        );
    let r = e.send(b, body).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    let (von, _) = e.mail_an("web@example.test").await;
    assert_eq!(von, "verein@example.test");

    // Falsche Signatur (fremder Schlüssel, geänderter Inhalt, veraltete Zeit): abgelehnt, nirgends ein Kontakt.
    let fremd = "w".repeat(40);
    let neu = json!({"email": "falsch@example.test", "einwilligung": true,
                     "leser_ip": "198.51.100.5", "turnstile": "antwort"})
    .to_string();
    let jetzt = Utc::now().timestamp();
    let signiert = |key: &str, zeit: i64, signiert_body: &str| {
        Request::builder()
            .method("POST")
            .uri("/api/website/anmelden")
            .header("content-type", "application/json")
            .header("x-newsletter-zeit", jetzt.to_string())
            .header(
                "x-newsletter-signatur",
                newsletter::website::signatur(key, zeit, signiert_body.as_bytes()),
            )
    };
    let geaendert = neu.replace("falsch@", "anders@");
    for (name, b) in [
        ("fremder Schlüssel", signiert(&fremd, jetzt, &neu)),
        (
            "geänderter Inhalt",
            signiert(&schluessel, jetzt, &geaendert),
        ),
        ("andere Zeit", signiert(&schluessel, jetzt - 3600, &neu)),
    ] {
        let r = e.send(b, neu.clone()).await;
        assert!(
            r.status.is_client_error(),
            "{name}: {} {}",
            r.status,
            r.body
        );
    }
    let n: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM contacts WHERE email LIKE '%falsch@%' OR email LIKE '%anders@%'",
    )
    .fetch_one(e.st.pool())
    .await
    .unwrap();
    assert_eq!(n, 0, "Anmeldung mit falscher Signatur angelegt");

    // Dieselbe Adresse beim ersten Kunden: der Abmeldelink des Vereins trifft nur den Kontakt des Vereins.
    e.post(
        None,
        "/api/subscribe",
        json!({"email": "mitglied@example.test", "einwilligung": true}),
    )
    .await
    .ok();
    let zeilen: Vec<(u64, String, String)> = sqlx::query_as(
        "SELECT mandant_id, status, unsubscribe_token FROM contacts WHERE email = 'mitglied@example.test' ORDER BY mandant_id",
    )
    .fetch_all(e.st.pool())
    .await
    .unwrap();
    assert_eq!(zeilen.len(), 2, "{zeilen:?}");
    assert_eq!((zeilen[0].0, zeilen[1].0), (1, m2));
    let r = e
        .send(
            Request::builder().method("POST").uri(format!(
                "/c/beispielverein/unsubscribe?token={}",
                zeilen[1].2
            )),
            String::new(),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    let danach: Vec<(u64, String)> = sqlx::query_as(
        "SELECT mandant_id, status FROM contacts WHERE email = 'mitglied@example.test' ORDER BY mandant_id",
    )
    .fetch_all(e.st.pool())
    .await
    .unwrap();
    assert_eq!(danach[1].1, "unsubscribed", "{danach:?}");
    assert_eq!(
        danach[0].1, zeilen[0].1,
        "Kontakt des ersten Kunden verändert: {danach:?}"
    );
    assert_ne!(danach[0].1, "unsubscribed");

    // Nur wer den Kunden verwalten darf, ändert seine Seite.
    let (uid, _) = benutzer::anlegen(
        &e.st,
        "leser@example.test",
        "Leser",
        &["Adresspflege"],
        None,
        benutzer::link_ttl(),
        Utc::now(),
    )
    .await
    .unwrap();
    let u = e.sitzung(uid).await;
    assert_eq!(
        e.post(Some(&u), "/admin/api/settings", json!({"thema": "x"}))
            .await
            .status,
        StatusCode::FORBIDDEN
    );
}

/// Ein Werkzeugaufruf als dieser Benutzer: (Fehler?, Text).
async fn werkzeug(
    s: &newsletter::mcp::Server,
    user: Option<u64>,
    name: &str,
    args: Value,
) -> (bool, String) {
    let anfrage = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call",
                         "params": {"name": name, "arguments": args}});
    let r = s
        .handle_fuer(&anfrage.to_string(), user)
        .await
        .expect("Antwort");
    (
        r["result"]["isError"] == true,
        r["result"]["content"][0]["text"]
            .as_str()
            .unwrap_or_default()
            .to_string(),
    )
}

#[tokio::test]
async fn the_newsletter_has_one_name_whichever_way_it_is_changed() {
    let e = env().await;
    let chef = e.chef().await;
    let id = e.kunde(&chef, "Beispielverein").await;
    let names = || async {
        let unit: String = sqlx::query_scalar("SELECT name FROM mandanten WHERE id = ?")
            .bind(id)
            .fetch_one(e.st.pool())
            .await
            .unwrap();
        let (list_id, list): (u64, String) =
            sqlx::query_as("SELECT id, name FROM newsletters WHERE mandant_id = ?")
                .bind(id)
                .fetch_one(e.st.pool())
                .await
                .unwrap();
        (unit, list_id, list)
    };
    // Renamed by the operator: the one list inside follows.
    e.post(
        Some(&chef),
        &format!("/admin/api/customers/{id}"),
        json!({"name": "Verein Nord"}),
    )
    .await
    .ok();
    let (unit, _, list) = names().await;
    assert_eq!(
        (unit.as_str(), list.as_str()),
        ("Verein Nord", "Verein Nord")
    );
    // A name another newsletter has changes nothing.
    let r = e
        .post(
            Some(&chef),
            &format!("/admin/api/customers/{id}"),
            json!({"name": "Standard"}),
        )
        .await;
    assert!(!r.status.is_success(), "{}", r.body);
    let (unit, _, list) = names().await;
    assert_eq!(
        (unit.as_str(), list.as_str()),
        ("Verein Nord", "Verein Nord")
    );
}

#[tokio::test]
async fn assistant_says_newsletter_and_takes_the_old_names_for_one_version() {
    let e = env().await;
    let chef = e.chef().await;
    let second = e.kunde(&chef, "Beispielverein").await;
    let s = newsletter::mcp::Server {
        store: e.st.clone(),
        mailer: e.mail.clone(),
        settings: settings(PUBLIC),
        pruefadressen: vec![],
        rueckmeldung: vec![],
        import_dir: None,
        installation: Installation::neu(false, vec![], TrustedProxies::default()),
        key: newsletter::schluessel::test_schluessel(),
    };
    let user = Some(chef.id);

    // Nothing the assistant is offered speaks of customers: no tool, parameter or description.
    let r = s
        .handle_fuer(r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#, user)
        .await
        .unwrap();
    for tool in r["result"]["tools"].as_array().unwrap() {
        let text = tool.to_string().to_lowercase();
        assert!(
            !text.contains("kunde") && !text.contains("customer"),
            "{text}"
        );
    }

    let (f, t) = werkzeug(&s, user, "newsletters", json!({})).await;
    assert!(
        !f && t.contains("Standard") && t.contains("Beispielverein"),
        "{t}"
    );

    // `newsletter` names the whole newsletter.
    let (f, t) = werkzeug(
        &s,
        user,
        "entwurf_speichern",
        json!({"newsletter": "Beispielverein", "betreff": "Vom Verein", "text": "Hallo"}),
    )
    .await;
    assert!(!f, "{t}");
    let owner: u64 =
        sqlx::query_scalar("SELECT mandant_id FROM campaigns WHERE subject = 'Vom Verein'")
            .fetch_one(e.st.pool())
            .await
            .unwrap();
    assert_eq!(owner, second);
    for (tool, args, listed) in [
        (
            "campaign_list",
            json!({"newsletter": "Beispielverein"}),
            true,
        ),
        ("campaign_list", json!({"newsletter": "Standard"}), false),
        // The previous names.
        ("newsletter_liste", json!({"kunde": "Beispielverein"}), true),
    ] {
        let (f, t) = werkzeug(&s, user, tool, args.clone()).await;
        assert!(
            !f && t.contains("Vom Verein") == listed,
            "{tool} {args}: {t}"
        );
    }
    for (tool, args) in [
        (
            "newsletter_settings",
            json!({"newsletter": "Beispielverein"}),
        ),
        ("customer_settings", json!({"customer": "Beispielverein"})),
        ("kunden", json!({})),
        (
            "person_customers",
            json!({"email": "chef@example.test", "action": "nichts"}),
        ),
    ] {
        let (_, t) = werkzeug(&s, user, tool, args.clone()).await;
        assert!(!t.contains("unbekanntes Werkzeug"), "{tool} {args}: {t}");
    }
    let (f, t) = werkzeug(
        &s,
        user,
        "campaign_list",
        json!({"newsletter": "Gibtsnicht"}),
    )
    .await;
    assert!(f && t.contains("Beispielverein"), "{t}");
}

#[tokio::test]
async fn assistent_arbeitet_je_kunde() {
    let e = env().await;
    let chef = e.chef().await;
    let m2 = e.kunde(&chef, "Beispielverein").await;
    let zwei = chef.bei(m2);
    e.mailserver(&zwei, "verein@example.test", "Beispielverein")
        .await;
    let s = newsletter::mcp::Server {
        store: e.st.clone(),
        mailer: e.mail.clone(),
        settings: settings(PUBLIC),
        pruefadressen: vec![],
        rueckmeldung: vec![],
        import_dir: Some(std::env::temp_dir()),
        installation: Installation::neu(false, vec![], TrustedProxies::default()),
        key: newsletter::schluessel::test_schluessel(),
    };
    sqlx::query("UPDATE mandanten SET pruefadressen = 'pruefung@example.test' WHERE id = 1")
        .execute(e.st.pool())
        .await
        .unwrap();
    let chef_id = Some(chef.id);
    // Mehrere Kunden: ohne Angabe fragt der Assistent nach.
    let (f, t) = werkzeug(&s, chef_id, "campaign_list", json!({})).await;
    assert!(f && t.contains("Beispielverein"), "{t}");
    let (f, t) = werkzeug(&s, chef_id, "newsletters", json!({})).await;
    assert!(
        !f && t.contains("Standard") && t.contains("Beispielverein"),
        "{t}"
    );
    let (f, t) = werkzeug(
        &s,
        chef_id,
        "entwurf_speichern",
        json!({"kunde": "Beispielverein", "betreff": "Vom Verein", "text": "Hallo"}),
    )
    .await;
    assert!(!f, "{t}");
    let (_, t) = werkzeug(&s, chef_id, "campaign_list", json!({"kunde": "Standard"})).await;
    assert!(!t.contains("Vom Verein"), "{t}");
    let (_, t) = werkzeug(
        &s,
        chef_id,
        "campaign_list",
        json!({"kunde": "beispielverein"}),
    )
    .await;
    assert!(t.contains("Vom Verein"), "{t}");
    // Ohne eigene Prüfadresse beim zweiten Kunden geht keine Test-Mail an die des ersten.
    let (f, t) = werkzeug(
        &s,
        chef_id,
        "test_mail_senden",
        json!({"kunde": "Beispielverein", "id": 1}),
    )
    .await;
    assert!(f && !t.contains("pruefung@example.test"), "{t}");
    e.post(
        Some(&zwei),
        "/admin/api/settings",
        json!({"pruefadressen": "vorstand@example.test"}),
    )
    .await
    .ok();
    let (f, t) = werkzeug(
        &s,
        chef_id,
        "test_mail_senden",
        json!({"kunde": "Beispielverein", "id": 1}),
    )
    .await;
    assert!(!f, "{t}");
    let (von, _) = e.mail_an("vorstand@example.test").await;
    assert_eq!(von, "verein@example.test");
    // Import aus dem Server-Ordner gehört dem ersten Kunden.
    let (f, t) = werkzeug(
        &s,
        chef_id,
        "import_mailchimp",
        json!({"kunde": "Beispielverein", "angemeldet": "x.csv"}),
    )
    .await;
    assert!(f && t.contains("Verwaltung"), "{t}");

    // Wer nur bei einem Kunden ist, muss nichts angeben und sieht den anderen nicht.
    let (uid, _) = benutzer::anlegen(
        &e.st,
        "nur-praxis@example.test",
        "Nur Praxis",
        &["Verwaltung"],
        None,
        benutzer::link_ttl(),
        Utc::now(),
    )
    .await
    .unwrap();
    let (f, t) = werkzeug(&s, Some(uid), "campaign_list", json!({})).await;
    assert!(!f && !t.contains("Vom Verein"), "{t}");
    let (f, t) = werkzeug(
        &s,
        Some(uid),
        "campaign_list",
        json!({"kunde": "Beispielverein"}),
    )
    .await;
    assert!(f && !t.contains("Vom Verein"), "{t}");

    // Der Versand des Vereins ist für den ersten Kunden unerreichbar: auch mit gültiger ID und gültigem Code.
    let verein_id: u64 =
        sqlx::query_scalar("SELECT id FROM campaigns WHERE subject = 'Vom Verein'")
            .fetch_one(e.st.pool())
            .await
            .unwrap();
    let aufrufe = [
        ("bericht", json!({"id": verein_id})),
        ("test_mail_senden", json!({"id": verein_id})),
        (
            "freigeben",
            json!({"id": verein_id, "freigabe_code": "000000"}),
        ),
        ("anhalten", json!({"id": verein_id})),
        ("fortsetzen", json!({"id": verein_id})),
        (
            "entwurf_speichern",
            json!({"id": verein_id, "betreff": "Übernommen", "text": "x"}),
        ),
    ];
    for (wer, kunde) in [(uid, None), (chef.id, Some("Standard"))] {
        for (name, args) in &aufrufe {
            let mut a = args.clone();
            if let Some(k) = kunde {
                a["kunde"] = json!(k);
            }
            let (f, t) = werkzeug(&s, Some(wer), name, a).await;
            assert!(f && t.contains("gibt es nicht"), "{wer} {name}: {t}");
        }
    }
    let (betreff, status): (String, String) =
        sqlx::query_as("SELECT subject, status FROM campaigns WHERE id = ?")
            .bind(verein_id)
            .fetch_one(e.st.pool())
            .await
            .unwrap();
    assert_eq!((betreff.as_str(), status.as_str()), ("Vom Verein", "draft"));
    // Positiv: dieselben Aufrufe beim richtigen Kunden finden den Versand.
    let (f, t) = werkzeug(
        &s,
        Some(chef.id),
        "bericht",
        json!({"kunde": "Beispielverein", "id": verein_id}),
    )
    .await;
    assert!(!f, "{t}");
}

#[tokio::test]
async fn schluesselwechsel_verschluesselt_alles_neu() {
    let st = store::testdb::fresh().await;
    let alt = test_schluessel();
    let neu = Schluessel::aus_text("AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=").unwrap();
    let mut eingabe = test_eingabe("Post", "smtp.example.test", 587, "a@example.test");
    eingabe.tls = "required".into();
    eingabe.benutzer = "a@example.test".into();
    eingabe.passwort = Some("kennwort-123".into());
    let id = st
        .mailserver_anlegen(&eingabe, &alt, Utc::now())
        .await
        .unwrap();
    sqlx::query("UPDATE mandanten SET website_schluessel = ?, turnstile_secret = ? WHERE id = 1")
        .bind(alt.verschluesseln("web-key"))
        .bind(alt.verschluesseln("turn-key"))
        .execute(st.pool())
        .await
        .unwrap();
    // Die Website-Anbindung je Newsletter (Kopie von „Newsletter 1“ und später eigene Werte je Newsletter).
    sqlx::query(
        "UPDATE newsletters SET website_schluessel = ?, turnstile_secret = ? WHERE mandant_id = 1",
    )
    .bind(alt.verschluesseln("nl-web-key"))
    .bind(alt.verschluesseln("nl-turn-key"))
    .execute(st.pool())
    .await
    .unwrap();
    // Das Geheimnis einer Authenticator-App (zweite Stufe).
    sqlx::query("INSERT INTO users (email, name, created_at, totp_geheimnis) VALUES ('t@example.test', 'T', NOW(), ?)")
        .bind(alt.verschluesseln("totp-geheim"))
        .execute(st.pool())
        .await
        .unwrap();
    // The secret key of a form.
    sqlx::query(
        "INSERT INTO optin_ways (mandant_id, public_id, name, turnstile, turnstile_site_key, turnstile_secret)
         VALUES (1, 'AAAAAAAAAAAAAAAAAAAAAA', 'Shop', 1, '0x4AAAA-beispiel', ?)",
    )
    .bind(alt.verschluesseln("form-turn-key"))
    .execute(st.pool())
    .await
    .unwrap();
    let n = newsletter::mandanten::schluessel_wechseln(&st, &alt, &neu)
        .await
        .unwrap();
    assert_eq!(n, 7);
    let form_secret: String =
        sqlx::query_scalar("SELECT turnstile_secret FROM optin_ways WHERE name = 'Shop'")
            .fetch_one(st.pool())
            .await
            .unwrap();
    assert_eq!(neu.entschluesseln(&form_secret).unwrap(), "form-turn-key");
    let (nw, nt): (String, String) = sqlx::query_as(
        "SELECT website_schluessel, turnstile_secret FROM newsletters WHERE mandant_id = 1",
    )
    .fetch_one(st.pool())
    .await
    .unwrap();
    assert_eq!(neu.entschluesseln(&nw).unwrap(), "nl-web-key");
    assert_eq!(neu.entschluesseln(&nt).unwrap(), "nl-turn-key");
    let totp: String =
        sqlx::query_scalar("SELECT totp_geheimnis FROM users WHERE email = 't@example.test'")
            .fetch_one(st.pool())
            .await
            .unwrap();
    assert_eq!(neu.entschluesseln(&totp).unwrap(), "totp-geheim");
    let m = st.mailserver(id).await.unwrap();
    assert_eq!(
        neu.entschluesseln(m.passwort.as_deref().unwrap()).unwrap(),
        "kennwort-123"
    );
    let (w, t): (String, String) =
        sqlx::query_as("SELECT website_schluessel, turnstile_secret FROM mandanten WHERE id = 1")
            .fetch_one(st.pool())
            .await
            .unwrap();
    assert_eq!(neu.entschluesseln(&w).unwrap(), "web-key");
    assert_eq!(neu.entschluesseln(&t).unwrap(), "turn-key");
    // Zweiter Lauf ändert nichts.
    assert_eq!(
        newsletter::mandanten::schluessel_wechseln(&st, &alt, &neu)
            .await
            .unwrap(),
        0
    );
}

#[tokio::test]
async fn only_a_superadmin_touches_a_superadmin_even_with_one_customer() {
    let st = store::testdb::fresh().await;
    let person = |email: &'static str| {
        let st = st.clone();
        async move {
            benutzer::anlegen(
                &st,
                email,
                "P",
                &["Verwaltung"],
                None,
                benutzer::link_ttl(),
                Utc::now(),
            )
            .await
            .unwrap()
            .0
        }
    };
    let a = person("a@example.test").await;
    let b = person("b@example.test").await;
    assert!(benutzer::ist_superadmin(&st, a).await.unwrap());
    assert!(!benutzer::ist_superadmin(&st, b).await.unwrap());
    assert!(
        benutzer::sperren(&st, a, Some(b), Utc::now())
            .await
            .is_err()
    );
    assert!(benutzer::aktiv(&st, a).await.unwrap());
    assert!(!benutzer::ist_superadmin(&st, b).await.unwrap());
}

#[tokio::test]
async fn schalter_der_installation_nur_fuer_superadmin_mit_protokoll() {
    let e = env().await;
    // Ohne Anmeldung kein Zugriff.
    let r = e.get(None, "/admin/api/installation").await;
    assert_ne!(r.status, StatusCode::OK);
    let chef = e.chef().await;
    let i = e.get(Some(&chef), "/admin/api/installation").await.ok();
    assert_eq!(i["assistent_http"], false, "{i}");
    assert_eq!(i["foto_quellen"], "");
    assert_eq!(i["proxys"], "");
    assert_eq!(i["adresse"], PUBLIC);
    // Der öffentliche Zugang braucht https; die Testinstallation läuft auf http.
    let r = e
        .post(
            Some(&chef),
            "/admin/api/installation",
            json!({"assistent_http": true}),
        )
        .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST, "{}", r.body);
    assert!(r.body.contains("https"), "{}", r.body);
    let r = e
        .post(
            Some(&chef),
            "/admin/api/installation",
            json!({"foto_quellen": "https://chat.example.test", "proxys": "203.0.113.7"}),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    let i = e.get(Some(&chef), "/admin/api/installation").await.ok();
    assert_eq!(i["foto_quellen"], "https://chat.example.test");
    assert_eq!(i["proxys"], "203.0.113.7");
    // Auch ein angemeldeter Verwalter mit allen Rechten, der nicht alle Kunden verwaltet, kommt nicht heran.
    let (uid, _) = benutzer::anlegen(
        &e.st,
        "verwalter@example.test",
        "Verwalter",
        &["Verwaltung"],
        None,
        benutzer::link_ttl(),
        Utc::now(),
    )
    .await
    .unwrap();
    let v = e.sitzung(uid).await;
    assert_eq!(
        e.get(Some(&v), "/admin/api/session").await.ok()["superadmin"],
        false
    );
    let r = e.get(Some(&v), "/admin/api/installation").await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "{}", r.body);
    let r = e
        .post(
            Some(&v),
            "/admin/api/installation",
            json!({"foto_quellen": "https://fremd.example.test", "proxys": "203.0.113.99"}),
        )
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "{}", r.body);
    let i = e.get(Some(&chef), "/admin/api/installation").await.ok();
    assert_eq!(i["foto_quellen"], "https://chat.example.test", "{i}");
    assert_eq!(i["proxys"], "203.0.113.7", "{i}");
    let protokoll: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM audit_log WHERE action = 'installation.einstellungen'",
    )
    .fetch_one(e.st.pool())
    .await
    .unwrap();
    assert_eq!(protokoll, 1);
}

/// Gespeichertes Passwort gilt nur für das Ziel, für das es eingegeben wurde: Ändern sich Server, Port,
/// Benutzer oder fällt die Verschlüsselung weg, ohne dass ein neues Passwort kommt, wird es verworfen.
#[tokio::test]
async fn mailserver_passwort_gilt_nur_fuer_das_eingegebene_ziel() {
    let st = store::testdb::fresh().await;
    let s = test_schluessel();
    let basis = || {
        let mut e = test_eingabe("Post", "smtp.example.test", 587, "a@example.test");
        e.tls = "required".into();
        e.benutzer = "konto@example.test".into();
        e.passwort = Some("kennwort-123".into());
        e
    };
    let id = st
        .mailserver_anlegen(&basis(), &s, Utc::now())
        .await
        .unwrap();
    let gespeichert = |st: &Store| {
        let st = st.clone();
        async move { st.mailserver(id).await.unwrap().passwort }
    };
    let urspruenglich = gespeichert(&st).await.expect("Passwort gespeichert");

    // Bleibt: nur Bezeichnung, Absender und Grenzen ändern sich; leeres Passwortfeld.
    let mut e = basis();
    e.passwort = Some(String::new());
    e.bezeichnung = "Post neu".into();
    e.pro_tag = 7;
    st.mailserver_aendern(id, &e, &s, Utc::now()).await.unwrap();
    assert_eq!(
        gespeichert(&st).await.as_deref(),
        Some(urspruenglich.as_str())
    );

    // Entfällt: anderer Server, anderer Port, anderer Benutzer, Verschlüsselung aus – je ohne neues Passwort.
    type Aender = fn(&mut newsletter::mailserver::Eingabe);
    let faelle: [(&str, Aender); 4] = [
        ("Server", |e| e.host = "fremd.example.test".into()),
        ("Port", |e| e.port = 2525),
        ("Benutzer", |e| e.benutzer = "anderes@example.test".into()),
        ("Verschlüsselung", |e| {
            e.tls = "none".into();
            e.benutzer = String::new();
        }),
    ];
    for (was, f) in faelle {
        let id2 = st
            .mailserver_anlegen(&basis(), &s, Utc::now())
            .await
            .unwrap();
        let mut e = basis();
        e.passwort = Some(String::new());
        f(&mut e);
        st.mailserver_aendern(id2, &e, &s, Utc::now())
            .await
            .unwrap();
        let m = st.mailserver(id2).await.unwrap();
        assert!(m.passwort.is_none(), "{was}: Passwort blieb stehen");
        if !m.benutzer.is_empty() {
            assert!(m.passwort_fehlt(), "{was}: Status müsste „fehlt“ sein");
        }
    }

    // Neues Passwort zusammen mit dem neuen Ziel gilt.
    let mut e = basis();
    e.host = "neu.example.test".into();
    e.passwort = Some("neues-kennwort".into());
    st.mailserver_aendern(id, &e, &s, Utc::now()).await.unwrap();
    let m = st.mailserver(id).await.unwrap();
    assert_eq!(
        s.entschluesseln(m.passwort.as_deref().unwrap()).unwrap(),
        "neues-kennwort"
    );

    // Benutzer entfernen löscht das Passwort.
    let mut e = basis();
    e.host = "neu.example.test".into();
    e.benutzer = String::new();
    e.tls = "none".into();
    st.mailserver_aendern(id, &e, &s, Utc::now()).await.unwrap();
    assert!(gespeichert(&st).await.is_none());
}

#[tokio::test]
async fn vorschau_gehoert_dem_kunden_mit_dessen_absender_und_link() {
    let e = env().await;
    let chef = e.chef().await;
    let m2 = e.kunde(&chef, "Beispielverein").await;
    let zwei = chef.bei(m2);
    e.mailserver(&zwei, "verein@example.test", "Beispielverein")
        .await;
    let v1 = e
        .post(
            Some(&chef),
            "/admin/api/campaigns",
            json!({"betreff": "Nur Praxis", "text": "Hallo", "html": "<p>Nur Praxis</p>"}),
        )
        .await
        .ok()["id"]
        .clone();
    let v2 = e
        .post(
            Some(&zwei),
            "/admin/api/campaigns",
            json!({"betreff": "Nur Verein", "text": "Hallo", "html": "<p>Nur Verein</p>"}),
        )
        .await
        .ok()["id"]
        .clone();
    // Der andere Kunde ist für die Vorschau nicht da.
    let r = e
        .post(
            Some(&zwei),
            "/admin/api/campaigns/preview",
            json!({"id": v1}),
        )
        .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND, "{}", r.body);
    assert!(!r.body.contains("Nur Praxis"));
    // Eigener Newsletter: Absender und Abmelde-Link des Kunden, Platzhalter statt echtem Token.
    let v = e
        .post(
            Some(&zwei),
            "/admin/api/campaigns/preview",
            json!({"id": v2}),
        )
        .await
        .ok();
    assert!(
        v["absender"]
            .as_str()
            .unwrap()
            .contains("verein@example.test")
    );
    let seite = e.get(Some(&zwei), v["url"].as_str().unwrap()).await;
    assert_eq!(seite.status, StatusCode::OK);
    assert!(
        seite.body.contains(&format!(
            "{PUBLIC}/c/beispielverein/unsubscribe?token=vorschau"
        )),
        "{}",
        seite.body
    );
    assert!(seite.body.contains("Nur Verein"));
    // Der Link gehört der anfragenden Person, nicht dem Kunden: eine zweite Person bekommt nichts.
    let (id, _) = benutzer::anlegen(
        &e.st,
        "zweite@example.test",
        "Zweite",
        &["Verwaltung"],
        None,
        benutzer::link_ttl(),
        Utc::now(),
    )
    .await
    .unwrap();
    let zweite = e.sitzung(id).await;
    assert_eq!(
        e.get(Some(&zweite), v["url"].as_str().unwrap())
            .await
            .status,
        StatusCode::NOT_FOUND
    );
}

#[tokio::test]
async fn migrate_zieht_mitgliedschaft_fuer_benutzer_aus_dem_rueckweg_nach() {
    let e = env().await;
    let chef = e.chef().await;
    let zweiter = e.kunde(&chef, "Zweite Praxis").await;
    let neu = |email: &'static str| {
        sqlx::query("INSERT INTO users (email, name) VALUES (?, 'Test')").bind(email)
    };
    // Wie das Abbild vor der Kundentrennung: Person ohne Zeile in mandant_mitglieder.
    let alt = neu("rueckweg@example.test")
        .execute(e.st.pool())
        .await
        .unwrap()
        .last_insert_id();
    // Wer schon zu einem Kunden gehört, bleibt genau dort.
    let nur_zweiter = neu("zweite@example.test")
        .execute(e.st.pool())
        .await
        .unwrap()
        .last_insert_id();
    sqlx::query("INSERT INTO mandant_mitglieder (mandant_id, user_id) VALUES (?, ?)")
        .bind(zweiter)
        .bind(nur_zweiter)
        .execute(e.st.pool())
        .await
        .unwrap();

    e.st.migrate().await.unwrap();
    e.st.migrate().await.unwrap();

    let kunden = |id: u64| {
        sqlx::query_scalar::<_, u64>(
            "SELECT mandant_id FROM mandant_mitglieder WHERE user_id = ? ORDER BY mandant_id",
        )
        .bind(id)
        .fetch_all(e.st.pool())
    };
    assert_eq!(kunden(alt).await.unwrap(), vec![1]);
    assert_eq!(kunden(nur_zweiter).await.unwrap(), vec![zweiter]);
}

// ---------------------------------------------------------------- One default mail server, another per newsletter
// Card 9BF35111 (Lino 20.12. 22:04): every server belongs to the installation, exactly one is the default, a newsletter
// (today: customer) may be assigned another one.

const SERVERS: &str = "/admin/api/mail-servers";
const ASSIGNMENT: &str = "/admin/api/senders/assignment";
const SENDERS: &str = "/admin/api/senders";

fn server_body(extra: Value) -> Value {
    let mut v = json!({"bezeichnung": "Sammelpost", "host": "127.0.0.1", "port": 2525, "tls": "required",
        "benutzer": "relay-konto", "passwort": "geheim-4711", "absender_name": "Beispiel Versand",
        "absender_adresse": "versand@example.test", "pro_minute": 0, "pro_stunde": 0, "pro_tag": 0});
    v.as_object_mut()
        .unwrap()
        .extend(extra.as_object().unwrap().clone());
    v
}

fn entry(list: &Value, label: &str) -> Value {
    list["mailserver"]
        .as_array()
        .unwrap_or_else(|| panic!("mailserver missing: {list}"))
        .iter()
        .find(|m| m["bezeichnung"] == label)
        .cloned()
        .unwrap_or(Value::Null)
}

/// Administrator of exactly one customer: all rights there, not the operator.
async fn customer_admin(e: &Env, customer: u64) -> Wer {
    let (id, _) = testgeraet::person(
        &e.st,
        &rp(PUBLIC),
        "kunde@example.test",
        "Kim Kunde",
        &[],
        Utc::now(),
    )
    .await;
    sqlx::query(
        "INSERT INTO access_grants (user_id, role_id, newsletter_id) \
         SELECT ?, id, ? FROM roles WHERE name = 'Verwaltung'",
    )
    .bind(id)
    .bind(customer)
    .execute(e.st.pool())
    .await
    .unwrap();
    sqlx::query("INSERT IGNORE INTO mandant_mitglieder (mandant_id, user_id) VALUES (?, ?)")
        .bind(customer)
        .bind(id)
        .execute(e.st.pool())
        .await
        .unwrap();
    e.sitzung(id).await.bei(customer)
}

async fn new_draft(e: &Env, who: &Wer, subject: &str) -> Value {
    e.post(
        Some(who),
        "/admin/api/campaigns",
        json!({"betreff": subject, "text": "Hallo"}),
    )
    .await
    .ok()["id"]
        .clone()
}

async fn draft_server(e: &Env, who: &Wer, id: &Value) -> Value {
    e.get(Some(who), &format!("/admin/api/campaigns/{id}"))
        .await
        .ok()["versand"]["mailserver"]["id"]
        .clone()
}

#[tokio::test]
async fn one_default_for_all_and_another_server_per_newsletter() {
    let e = env().await;
    let chef = e.chef().await;
    let two = e.kunde(&chef, "Beispielverein").await;
    let three = e.kunde(&chef, "Beispielladen").await;
    let first = entry(&e.get(Some(&chef.bei(1)), SERVERS).await.ok(), "Praxis")["id"].clone();
    let id = e
        .post(Some(&chef), SERVERS, server_body(json!({})))
        .await
        .ok()["id"]
        .as_u64()
        .unwrap();

    // Every newsletter sees every server, the first one stays the default of all.
    for customer in [1u64, two, three] {
        let list = e.get(Some(&chef.bei(customer)), SERVERS).await.ok();
        assert_eq!(entry(&list, "Praxis")["standard"], true, "{list}");
        assert_eq!(entry(&list, "Praxis")["used_here"], true, "{list}");
        assert_eq!(entry(&list, "Sammelpost")["standard"], false, "{list}");
        let senders = e.get(Some(&chef.bei(customer)), SENDERS).await.ok();
        assert_eq!(senders["assignment"], Value::Null, "{senders}");
        for gone in ["global", "all_customers", "customers", "global_servers"] {
            assert!(
                !list.to_string().contains(&format!("\"{gone}\"")),
                "{gone}: {list}"
            );
        }
    }

    // An open draft follows the newsletter to its new server; other newsletters stay on the default.
    let two_w = chef.bei(two);
    let open = new_draft(&e, &two_w, "Vorher angelegt").await;
    assert_eq!(draft_server(&e, &two_w, &open).await, first);
    e.post(
        Some(&two_w),
        ASSIGNMENT,
        json!({"sender": e.sender_for(id).await}),
    )
    .await
    .ok();
    let list = e.get(Some(&two_w), SERVERS).await.ok();
    let senders = e.get(Some(&two_w), SENDERS).await.ok();
    assert_eq!(senders["assignment"], e.sender_for(id).await, "{senders}");
    assert_eq!(entry(&list, "Sammelpost")["used_here"], true, "{list}");
    assert_eq!(entry(&list, "Praxis")["used_here"], false, "{list}");
    assert_eq!(draft_server(&e, &two_w, &open).await, id);
    let v = new_draft(&e, &two_w, "Vereinsnachricht").await;
    assert_eq!(draft_server(&e, &two_w, &v).await, id);
    let w = new_draft(&e, &chef.bei(three), "Ladennachricht").await;
    assert_eq!(draft_server(&e, &chef.bei(three), &w).await, first);
    // The operator sees who uses which server.
    let list = e.get(Some(&chef.bei(1)), SERVERS).await.ok();
    assert_eq!(
        entry(&list, "Sammelpost")["assigned_to"],
        json!(["Beispielverein"]),
        "{list}"
    );

    // A new default reaches every newsletter without its own assignment; only one default exists.
    let sender = e.sender_for(id).await;
    e.post(
        Some(&chef),
        &format!("{SENDERS}/{sender}/default"),
        json!({}),
    )
    .await
    .ok();
    let list = e.get(Some(&chef.bei(three)), SERVERS).await.ok();
    let defaults = list["mailserver"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|m| m["standard"] == true)
        .count();
    assert_eq!(defaults, 1, "{list}");
    assert_eq!(entry(&list, "Sammelpost")["standard"], true, "{list}");
    let w = new_draft(&e, &chef.bei(three), "Neue Ladennachricht").await;
    assert_eq!(draft_server(&e, &chef.bei(three), &w).await, id);

    // Assigning the default again means: follow the default.
    e.post(
        Some(&chef.bei(two)),
        ASSIGNMENT,
        json!({"sender": e.sender_for(first.clone()).await}),
    )
    .await
    .ok();
    e.post(
        Some(&chef.bei(two)),
        ASSIGNMENT,
        json!({"sender": Value::Null}),
    )
    .await
    .ok();
    let list = e.get(Some(&chef.bei(two)), SERVERS).await.ok();
    let senders = e.get(Some(&chef.bei(two)), SENDERS).await.ok();
    assert_eq!(senders["assignment"], Value::Null, "{senders}");
    assert_eq!(entry(&list, "Sammelpost")["used_here"], true, "{list}");

    // There is no draft-level choice any more: the server is chosen once, per newsletter.
    let r = e
        .post(
            Some(&two_w),
            &format!("/admin/api/campaigns/{v}/mail-servers"),
            json!({"mailserver": first}),
        )
        .await;
    assert!(r.status.is_client_error(), "{}", r.body);
}

#[tokio::test]
async fn only_the_operator_manages_servers_and_others_never_see_access_data() {
    let e = env().await;
    let chef = e.chef().await;
    let two = e.kunde(&chef, "Beispielverein").await;
    let admin = customer_admin(&e, two).await;
    let r = e.post(Some(&admin), SERVERS, server_body(json!({}))).await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "{}", r.body);
    let id = e
        .post(Some(&chef), SERVERS, server_body(json!({})))
        .await
        .ok()["id"]
        .as_u64()
        .unwrap();
    let r = e.get(Some(&admin), SERVERS).await;
    let list = r.ok();
    assert_eq!(list["operator"], false, "{list}");
    assert_eq!(
        entry(&list, "Sammelpost")["absender_adresse"],
        "versand@example.test"
    );
    for secret in ["relay-konto", "geheim-4711", "127.0.0.1", "2525"] {
        assert!(!r.body.contains(secret), "{secret} visible: {}", r.body);
    }
    let sender = e.sender_for(id).await;
    for path in [
        format!("{SERVERS}/{id}"),
        format!("{SERVERS}/{id}/delete"),
        format!("{SENDERS}/{sender}/default"),
        format!("{SENDERS}/{sender}/delete"),
        format!("{SENDERS}/{sender}"),
    ] {
        let r = e.post(Some(&admin), &path, server_body(json!({}))).await;
        assert_eq!(r.status, StatusCode::FORBIDDEN, "{path}: {}", r.body);
    }
    // Choosing the server of the own newsletter and sending a test mail over it is allowed.
    e.post(
        Some(&admin),
        ASSIGNMENT,
        json!({"sender": e.sender_for(id).await}),
    )
    .await
    .ok();
    e.post(Some(&admin), &format!("{SERVERS}/{id}/test"), json!({}))
        .await
        .ok();
    assert_eq!(
        e.mail_an("kunde@example.test").await.0,
        "versand@example.test"
    );
    let r = e
        .post(
            Some(&admin),
            ASSIGNMENT,
            json!({"sender": e.sender_for(999_999).await}),
        )
        .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND, "{}", r.body);
    // The operator sees the details, but never the password.
    let r = e.get(Some(&chef), SERVERS).await;
    let list = r.ok();
    assert_eq!(list["operator"], true, "{list}");
    let m = entry(&list, "Sammelpost");
    assert_eq!(m["host"], "127.0.0.1", "{m}");
    assert_eq!(m["passwort_gespeichert"], true);
    assert!(!r.body.contains("geheim-4711"));
}

#[tokio::test]
async fn a_server_with_senders_cannot_be_deleted() {
    let e = env().await;
    let chef = e.chef().await;
    let two = e.kunde(&chef, "Beispielverein").await;
    let id = e
        .post(Some(&chef), SERVERS, server_body(json!({})))
        .await
        .ok()["id"]
        .as_u64()
        .unwrap();
    let sender = e.sender_for(id).await;
    e.post(Some(&chef.bei(two)), ASSIGNMENT, json!({"sender": sender}))
        .await
        .ok();
    // A server senders go out over: the message names them.
    let r = e
        .post(Some(&chef), &format!("{SERVERS}/{id}/delete"), json!({}))
        .await;
    assert!(r.status.is_client_error(), "{}", r.body);
    assert!(r.body.contains("versand@example.test"), "{}", r.body);
    // A sender a newsletter chose, and the default, cannot be deleted either.
    let r = e
        .post(
            Some(&chef),
            &format!("{SENDERS}/{sender}/delete"),
            json!({}),
        )
        .await;
    assert!(r.status.is_client_error(), "{}", r.body);
    assert!(r.body.contains("Beispielverein"), "{}", r.body);
    let default = e.get(Some(&chef), SENDERS).await.ok()["senders"][0]["id"].clone();
    let r = e
        .post(
            Some(&chef),
            &format!("{SENDERS}/{default}/delete"),
            json!({}),
        )
        .await;
    assert!(r.body.contains("Standard"), "{}", r.body);
    e.post(Some(&chef.bei(two)), ASSIGNMENT, json!({"sender": null}))
        .await
        .ok();
    e.post(
        Some(&chef),
        &format!("{SENDERS}/{sender}/delete"),
        json!({}),
    )
    .await
    .ok();
    e.post(Some(&chef), &format!("{SERVERS}/{id}/delete"), json!({}))
        .await
        .ok();
    let list = e.get(Some(&chef), SERVERS).await.ok();
    assert_eq!(entry(&list, "Sammelpost"), Value::Null, "{list}");
}

#[tokio::test]
async fn the_assistant_has_the_same_ways_and_rights() {
    let e = env().await;
    let chef = e.chef().await;
    let two = e.kunde(&chef, "Beispielverein").await;
    let admin = customer_admin(&e, two).await;
    let s = newsletter::mcp::Server {
        store: e.st.clone(),
        mailer: e.mail.clone(),
        settings: settings(PUBLIC),
        pruefadressen: vec![],
        rueckmeldung: vec![],
        import_dir: None,
        installation: {
            let i = Installation::neu(false, vec![], TrustedProxies::default());
            i.interne_ziele_erlauben(true);
            i
        },
        key: test_schluessel(),
    };
    let boss = Some(chef.id);
    let fields = json!({"label": "Sammelpost", "host": "127.0.0.1", "port": 2525, "tls": "required",
        "sender_name": "Beispiel Versand", "sender_address": "versand@example.test"});
    let (failed, text) = werkzeug(&s, Some(admin.id), "mail_server_save", fields.clone()).await;
    assert!(failed, "{text}");
    let (failed, text) = werkzeug(&s, boss, "mail_server_save", fields).await;
    assert!(!failed, "{text}");
    // The shared/own distinction is gone, also as a tool.
    let (failed, text) =
        werkzeug(&s, boss, "mail_server_share", json!({"name": "Sammelpost"})).await;
    assert!(failed, "{text}");
    let (failed, text) = werkzeug(
        &s,
        Some(admin.id),
        "sender_assign",
        json!({"address": "versand@example.test"}),
    )
    .await;
    assert!(!failed, "{text}");
    // The mail server is no longer chosen directly.
    let (failed, text) = werkzeug(
        &s,
        Some(admin.id),
        "mail_server_assign",
        json!({"name": "Sammelpost"}),
    )
    .await;
    assert!(failed, "{text}");
    let (failed, text) = werkzeug(&s, Some(admin.id), "mail_servers", json!({})).await;
    assert!(!failed, "{text}");
    assert!(text.contains("Sammelpost"), "{text}");
    assert!(
        !text.contains("127.0.0.1") && !text.contains("2525"),
        "{text}"
    );
    let v = new_draft(&e, &admin, "Vereinsnachricht").await;
    assert_eq!(
        draft_server(&e, &admin, &v).await,
        entry(&e.get(Some(&chef), SERVERS).await.ok(), "Sammelpost")["id"]
    );
    // The default of all is the operator's.
    let (failed, text) = werkzeug(
        &s,
        Some(admin.id),
        "sender_default",
        json!({"address": "versand@example.test"}),
    )
    .await;
    assert!(failed, "{text}");
    let (failed, text) = werkzeug(
        &s,
        boss,
        "sender_default",
        json!({"address": "versand@example.test"}),
    )
    .await;
    assert!(!failed, "{text}");
    let (_, text) = werkzeug(
        &s,
        boss,
        "mail_servers",
        json!({"customer": "Beispielverein"}),
    )
    .await;
    assert!(
        text.contains("127.0.0.1"),
        "operator sees the target: {text}"
    );
    let (failed, text) = werkzeug(
        &s,
        Some(admin.id),
        "sender_assign",
        json!({"default": true}),
    )
    .await;
    assert!(!failed, "{text}");
    let (failed, text) = werkzeug(
        &s,
        boss,
        "mail_server_delete",
        json!({"name": "Sammelpost"}),
    )
    .await;
    assert!(failed && text.contains("versand@example.test"), "{text}");
    let (failed, text) = werkzeug(
        &s,
        boss,
        "sender_delete",
        json!({"address": "versand@example.test"}),
    )
    .await;
    assert!(failed && text.contains("Standard"), "{text}");
}

/// A server assigned to a second customer, with one released campaign of theirs.
async fn used_server(e: &Env, chef: &Wer) -> (u64, Wer, Value) {
    let two = e.kunde(chef, "Beispielverein").await;
    let who = chef.bei(two);
    let id = e
        .post(Some(chef), SERVERS, server_body(json!({})))
        .await
        .ok()["id"]
        .as_u64()
        .unwrap();
    e.post(
        Some(&who),
        ASSIGNMENT,
        json!({"sender": e.sender_for(id).await}),
    )
    .await
    .ok();
    sqlx::query(
        "INSERT INTO contacts (mandant_id, email, status, source, unsubscribe_token) \
         VALUES (?, 'leser@example.test', 'subscribed', 'test', 'tok-leser')",
    )
    .bind(two)
    .execute(e.st.pool())
    .await
    .unwrap();
    let v = new_draft(e, &who, "Vereinsnachricht").await;
    let campaign = format!("/admin/api/campaigns/{v}");
    e.post(Some(&who), &format!("{campaign}/test"), json!({}))
        .await
        .ok();
    let (_, test) = e.mail_an("chef@example.test").await;
    let code: String = test
        .body
        .split("Freigabe-Code: ")
        .nth(1)
        .unwrap()
        .chars()
        .take(6)
        .collect();
    e.post(
        Some(&who),
        &format!("{campaign}/release"),
        json!({"code": code}),
    )
    .await
    .ok();
    (id, who, v)
}

async fn run_sending(e: &Env) {
    versand::run_once(&e.st, e.mail.as_ref(), &settings(PUBLIC), Utc::now())
        .await
        .unwrap();
}

#[tokio::test]
async fn a_used_server_is_switched_only_after_a_test_mail_over_the_new_settings() {
    let e = env().await;
    let chef = e.chef().await;
    let (id, _, _) = used_server(&e, &chef).await;
    let path = format!("{SERVERS}/{id}");
    *e.mail.down.lock().unwrap() = Some("127.0.0.2".into());
    let r = e
        .post(
            Some(&chef),
            &path,
            server_body(json!({"host": "127.0.0.2"})),
        )
        .await;
    assert!(!r.status.is_success(), "{}", r.body);
    assert!(r.body.contains("Nicht gespeichert"), "{}", r.body);
    let list = e.get(Some(&chef), SERVERS).await.ok();
    assert_eq!(entry(&list, "Sammelpost")["host"], "127.0.0.1");
    let saved = e
        .post(
            Some(&chef),
            &path,
            server_body(json!({"host": "127.0.0.3"})),
        )
        .await
        .ok();
    assert_eq!(saved["test_sent_to"], "chef@example.test", "{saved}");
    let list = e.get(Some(&chef), SERVERS).await.ok();
    assert_eq!(entry(&list, "Sammelpost")["host"], "127.0.0.3");
}

#[tokio::test]
async fn an_approved_send_keeps_its_sender_and_the_report_keeps_the_server_name() {
    let e = env().await;
    let chef = e.chef().await;
    let (id, who, v) = used_server(&e, &chef).await;
    e.post(
        Some(&chef),
        &format!("{SERVERS}/{id}"),
        server_body(json!({"bezeichnung": "Neuer Name", "passwort": "",
            "absender_adresse": "neu@example.test"})),
    )
    .await
    .ok();
    run_sending(&e).await;
    assert_eq!(
        e.mail_an("leser@example.test").await.0,
        "versand@example.test"
    );
    let got = e
        .get(Some(&who), &format!("/admin/api/campaigns/{v}"))
        .await
        .ok();
    assert_eq!(got["versand"]["status"], "done", "{got}");
    assert_eq!(
        got["versand"]["mailserver"]["bezeichnung"], "Sammelpost",
        "{got}"
    );
}

#[tokio::test]
async fn a_changed_outgoing_server_pauses_approved_sends_until_they_are_resumed() {
    let e = env().await;
    let chef = e.chef().await;
    let (id, who, v) = used_server(&e, &chef).await;
    e.post(
        Some(&chef),
        &format!("{SERVERS}/{id}"),
        server_body(json!({"host": "127.0.0.3"})),
    )
    .await
    .ok();
    let campaign = format!("/admin/api/campaigns/{v}");
    let got = e.get(Some(&who), &campaign).await.ok();
    assert_eq!(got["versand"]["status"], "paused", "{got}");
    assert_eq!(got["versand"]["pause_reason"], "mail_server_changed");
    let s = newsletter::mcp::Server {
        store: e.st.clone(),
        mailer: e.mail.clone(),
        settings: settings(PUBLIC),
        pruefadressen: vec![],
        rueckmeldung: vec![],
        import_dir: None,
        installation: Installation::neu(false, vec![], TrustedProxies::default()),
        key: newsletter::schluessel::test_schluessel(),
    };
    for (tool, args) in [
        ("bericht", json!({"id": v, "kunde": "Beispielverein"})),
        ("campaign_list", json!({"kunde": "Beispielverein"})),
    ] {
        let (failed, text) = werkzeug(&s, Some(chef.id), tool, args).await;
        assert!(!failed, "{tool}: {text}");
        assert!(
            text.contains("Der Betreiber hat den Mailserver umgestellt"),
            "{tool}: {text}"
        );
    }
    e.post(Some(&who), &format!("{campaign}/resume"), json!({}))
        .await
        .ok();
    run_sending(&e).await;
    e.mail_an("leser@example.test").await;
}

#[tokio::test]
async fn an_outage_of_the_chosen_server_names_the_affected_send_and_the_reason() {
    let e = env().await;
    let chef = e.chef().await;
    let (_, who, v) = used_server(&e, &chef).await;
    *e.mail.down.lock().unwrap() = Some("127.0.0.1".into());
    run_sending(&e).await;
    let got = e
        .get(Some(&who), &format!("/admin/api/campaigns/{v}"))
        .await
        .ok();
    let reason = got["bericht"]["outage"].as_str().unwrap_or_default();
    assert!(
        reason.starts_with("Der Mailserver für den Versand"),
        "{got}"
    );
    let overview = e.get(Some(&who), "/admin/api/overview").await.ok();
    let text = overview["warnungen"].to_string();
    assert!(
        text.contains("Vereinsnachricht") && text.contains("Sammelpost"),
        "{overview}"
    );
}

// ---------------------------------------------------------------- Connection and DNS check of a mail server (535C313E)

fn check_server(port: u16) -> Value {
    json!({"bezeichnung": "Post", "host": "127.0.0.1", "port": port, "tls": "none", "benutzer": "",
        "absender_name": "Beispielpraxis", "absender_adresse": "post@example.test",
        "pro_minute": 0, "pro_stunde": 0, "pro_tag": 0})
}

/// Sets the DKIM way of the sender created along with `server` (as the operator) and checks its DNS entries.
async fn sender_check(e: &Env, chef: &Wer, who: &Wer, server: u64, dkim: Value) -> Resp {
    let sender = e.sender_for(server).await;
    if !dkim.is_null() {
        let mut body = json!({"name": "Beispielpraxis", "address": "post@example.test", "mail_server": server});
        body.as_object_mut()
            .unwrap()
            .extend(dkim.as_object().unwrap().clone());
        let r = e
            .post(Some(chef), &format!("{SENDERS}/{sender}"), body)
            .await;
        if !r.status.is_success() {
            return r;
        }
    }
    e.post(Some(who), &format!("{SENDERS}/{sender}/check"), json!({}))
        .await
}

fn part(report: &Value, list: &str, id: &str) -> Value {
    let list = if list == "records" {
        &report["records"]
    } else {
        &report["steps"]
    };
    list.as_array()
        .unwrap_or_else(|| panic!("no list: {report}"))
        .iter()
        .find(|x| x["id"] == id)
        .cloned()
        .unwrap_or_else(|| panic!("{id} missing: {report}"))
}

#[tokio::test]
async fn the_check_shows_every_step_and_dns_record_without_sending() {
    let e = env().await;
    let chef = e.chef().await;
    let dns = fake_net::dns(&[
        (
            "TXT example.test",
            &["some-verification=1", "v=spf1 mx -all"],
        ),
        ("MX example.test", &["10 mx.example.test"]),
        (
            "TXT post._domainkey.example.test",
            &["v=DKIM1; k=rsa; p=MIIBIjANBg"],
        ),
    ])
    .await;
    e.installation.dns_server(Some(dns));
    let (port, commands) = fake_net::smtp(false).await;
    let id = e
        .post(Some(&chef.bei(1)), SERVERS, check_server(port))
        .await
        .ok()["id"]
        .as_u64()
        .unwrap();
    let path = format!("{SERVERS}/{id}/check");

    let r = e.post(Some(&chef.bei(1)), &path, json!({})).await.ok();
    assert_eq!(r["ok"], true, "{r}");
    let ids: Vec<&str> = r["steps"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["id"].as_str().unwrap())
        .collect();
    assert_eq!(ids, ["resolve", "connect", "encryption", "login", "sender"]);
    assert_eq!(part(&r, "steps", "encryption")["status"], "skipped");
    assert_eq!(part(&r, "steps", "login")["status"], "skipped");
    assert_eq!(part(&r, "steps", "sender")["status"], "ok");
    let sent = commands.lock().unwrap().join("\n").to_uppercase();
    assert!(sent.contains("MAIL FROM:<POST@EXAMPLE.TEST>"), "{sent}");
    assert!(
        !sent.contains("RCPT") && !sent.contains("DATA"),
        "a check must not send: {sent}"
    );

    assert!(
        r.get("dns").is_none(),
        "the DNS entries are the sender's: {r}"
    );

    // The DNS entries of the sender's domain, each with the value to copy (card CE415332).
    let w = chef.bei(1);
    let r = sender_check(&e, &chef, &w, id, Value::Null).await.ok();
    assert_eq!(r["domain"], "example.test");
    // The record does not name the server: present, but not proven to allow it.
    let spf = part(&r, "records", "spf");
    assert_eq!(spf["status"], "unknown", "{r}");
    // A server entered by its IP address gets ip4:, which the check itself accepts (not a:<IP>).
    assert_eq!(spf["entry"]["value"], "v=spf1 mx ip4:127.0.0.1 -all", "{r}");
    assert_eq!(part(&r, "records", "mx")["status"], "ok", "{r}");
    assert_eq!(part(&r, "records", "mx")["optional"], true, "{r}");
    let dmarc = part(&r, "records", "dmarc");
    assert_eq!(dmarc["status"], "missing", "{r}");
    assert_eq!(dmarc["entry"]["type"], "TXT");
    assert_eq!(dmarc["entry"]["name"], "_dmarc.example.test");
    assert_eq!(
        dmarc["entry"]["value"],
        "v=DMARC1; p=none; rua=mailto:post@example.test"
    );
    // Without the selector the provider's key cannot be found: unknown, not reported as missing.
    assert_eq!(part(&r, "records", "dkim")["status"], "unknown", "{r}");
    // No name that could not be entered anywhere.
    assert!(part(&r, "records", "dkim")["entry"].is_null(), "{r}");
    assert!(!r.to_string().contains("<selector>"), "{r}");
    assert_eq!(r["status"]["state"], "incomplete", "{r}");
    // Only what is really absent counts as missing; a row that says "offen" (may still be right) is listed as
    // not confirmed, so the summary and the send warning never contradict the row.
    assert_eq!(r["status"]["missing"], json!(["DMARC"]), "{r}");
    assert_eq!(r["status"]["unconfirmed"], json!(["SPF", "DKIM"]), "{r}");
    // The list shows the stored state without asking the DNS again.
    let list = e.get(Some(&w), SENDERS).await.ok();
    let mine = list["senders"]
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["address"] == "post@example.test")
        .cloned()
        .unwrap();
    assert_eq!(mine["status"]["state"], "incomplete", "{list}");
    assert_eq!(
        mine["status"]["unconfirmed"],
        json!(["SPF", "DKIM"]),
        "{list}"
    );

    let provider = |selector: &str| json!({"dkim_mode": "provider", "dkim_selector": selector});
    let r = sender_check(&e, &chef, &w, id, provider("post")).await.ok();
    assert_eq!(part(&r, "records", "dkim")["status"], "ok", "{r}");
    let r = sender_check(&e, &chef, &w, id, provider("weg")).await.ok();
    assert_eq!(part(&r, "records", "dkim")["status"], "missing", "{r}");
    let r = sender_check(&e, &chef, &w, id, provider("a b")).await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.body);
}

#[tokio::test]
async fn a_form_error_names_its_field() {
    let e = env().await;
    let chef = e.chef().await;
    let (port, _) = fake_net::smtp(false).await;
    let server = e
        .post(Some(&chef.bei(1)), SERVERS, check_server(port))
        .await
        .ok()["id"]
        .as_u64()
        .unwrap();
    let good = json!({"name": "Beispielverein", "address": "post@verein.example.test", "mail_server": server});
    for (change, field) in [
        (json!({"name": ""}), "name"),
        (json!({"name": "Verein <post@verein.example.test>"}), "name"),
        (json!({"address": "post@"}), "address"),
        (json!({"reply_to": "kein-at"}), "reply_to"),
        (json!({"mail_server": 0}), "mail_server"),
        (
            json!({"dkim_mode": "provider", "dkim_selector": "a b"}),
            "dkim_selector",
        ),
    ] {
        let mut body = good.clone();
        body.as_object_mut()
            .unwrap()
            .extend(change.as_object().unwrap().clone());
        let r = e.post(Some(&chef), SENDERS, body).await;
        assert_eq!(
            r.status,
            StatusCode::UNPROCESSABLE_ENTITY,
            "{change}: {}",
            r.body
        );
        assert_eq!(r.json()["feld"], field, "{change}: {}", r.body);
    }
}

#[tokio::test]
async fn an_own_key_shows_its_entry_and_only_exactly_that_key_is_right() {
    let e = env().await;
    let chef = e.chef().await;
    let (port, _) = fake_net::smtp(false).await;
    let server = e
        .post(Some(&chef.bei(1)), SERVERS, check_server(port))
        .await
        .ok()["id"]
        .as_u64()
        .unwrap();
    let created = e
        .post(
            Some(&chef),
            SENDERS,
            json!({"name": "Beispielverein", "address": "post@verein.example.test", "mail_server": server,
                   "dkim_mode": "own"}),
        )
        .await
        .ok();
    let sender = created["id"].as_u64().unwrap();
    let check = format!("{SENDERS}/{sender}/check");
    e.installation.dns_server(Some(fake_net::dns(&[]).await));
    let r = e.post(Some(&chef.bei(1)), &check, json!({})).await.ok();
    let dkim = part(&r, "records", "dkim");
    assert_eq!(dkim["status"], "missing", "{r}");
    let name = format!("nl{sender}._domainkey.verein.example.test");
    assert_eq!(dkim["entry"]["name"], name, "{r}");
    let value = dkim["entry"]["value"].as_str().unwrap().to_string();
    assert!(value.starts_with("v=DKIM1; k=rsa; p=MII"), "{value}");
    // The private key never leaves the program.
    assert!(!r.to_string().contains("PRIVATE"), "{r}");
    let detail = e.get(Some(&chef), &format!("{SENDERS}/{sender}")).await;
    assert!(
        !detail.body.contains("PRIVATE") && !detail.body.contains("private"),
        "{}",
        detail.body
    );

    // Everything published: the domain is ready.
    let txt_name = format!("TXT {name}");
    let own = [value.as_str()];
    let all: Vec<(&str, &[&str])> = vec![
        ("TXT verein.example.test", &["v=spf1 ip4:127.0.0.1 -all"]),
        ("TXT _dmarc.verein.example.test", &["v=DMARC1; p=none"]),
        (txt_name.as_str(), &own),
    ];
    e.installation.dns_server(Some(fake_net::dns(&all).await));
    let r = e.post(Some(&chef.bei(1)), &check, json!({})).await.ok();
    assert_eq!(part(&r, "records", "dkim")["status"], "ok", "{r}");
    assert_eq!(r["status"]["state"], "ready", "{r}");
    assert_eq!(r["status"]["missing"], json!([]), "{r}");

    // Another key under our name is wrong, not „in Ordnung“.
    let other = "v=DKIM1; k=rsa; p=MIIBIjANBgkqhkiG9w0BAQEFAAOCAQ8AMIIBCgKCAQEAother";
    let other = [other];
    let wrong: Vec<(&str, &[&str])> = vec![(txt_name.as_str(), &other)];
    e.installation.dns_server(Some(fake_net::dns(&wrong).await));
    let r = e.post(Some(&chef.bei(1)), &check, json!({})).await.ok();
    assert_eq!(part(&r, "records", "dkim")["status"], "failed", "{r}");

    // Switching to the provider's key deletes the own key; switching back makes a new one.
    let body = |mode: &str| {
        json!({"name": "Beispielverein", "address": "post@verein.example.test",
        "mail_server": server, "dkim_mode": mode})
    };
    e.post(
        Some(&chef),
        &format!("{SENDERS}/{sender}"),
        body("provider"),
    )
    .await
    .ok();
    let key: Option<String> =
        sqlx::query_scalar("SELECT dkim_private_key FROM senders WHERE id = ?")
            .bind(sender)
            .fetch_one(e.st.pool())
            .await
            .unwrap();
    assert!(key.is_none());
    e.post(Some(&chef), &format!("{SENDERS}/{sender}"), body("own"))
        .await
        .ok();
    let r = e.post(Some(&chef.bei(1)), &check, json!({})).await.ok();
    assert_ne!(
        part(&r, "records", "dkim")["entry"]["value"],
        value.as_str(),
        "{r}"
    );
}

/// Rows left behind by the earlier update (own key, no selector) sign again after the update.
#[tokio::test]
async fn an_own_key_without_selector_gets_it_back_by_migration() {
    let e = env().await;
    for (id, mode, key) in [
        (901_u64, "own", Some("sealed")),
        (902, "own", None),
        (903, "provider", None),
    ] {
        sqlx::query(
            "INSERT INTO senders (id, name, address, reply_to, mail_server_id, dkim_mode, dkim_private_key, \
             created_at, updated_at) VALUES (?, 'Beispielpraxis', CONCAT(?, '@example.test'), '', 1, ?, ?, NOW(), NOW())",
        )
        .bind(id)
        .bind(id)
        .bind(mode)
        .bind(key)
        .execute(e.st.pool())
        .await
        .unwrap();
    }
    sqlx::raw_sql(include_str!("../migrations/0077_own_dkim_selector.sql"))
        .execute(e.st.pool())
        .await
        .unwrap();
    let rows: Vec<Option<String>> =
        sqlx::query_scalar("SELECT dkim_selector FROM senders WHERE id >= 901 ORDER BY id")
            .fetch_all(e.st.pool())
            .await
            .unwrap();
    assert_eq!(rows, [Some("nl901".to_string()), None, None]);
}

#[tokio::test]
async fn spf_is_only_ok_when_the_record_names_the_mail_server() {
    let e = env().await;
    let chef = e.chef().await;
    let (port, _) = fake_net::smtp(false).await;
    let id = e
        .post(Some(&chef.bei(1)), SERVERS, check_server(port))
        .await
        .ok()["id"]
        .as_u64()
        .unwrap();
    let w = chef.bei(1);
    let others: &[(&str, &[&str])] = &[
        ("MX example.test", &["10 mx.example.test"]),
        ("A mx.example.test", &["127.0.0.1"]),
        ("A out.example.test", &["127.0.0.1"]),
        ("TXT here.example.test", &["v=spf1 ip4:127.0.0.0/8 -all"]),
        ("TXT there.example.test", &["v=spf1 ip4:192.0.2.0/24 -all"]),
    ];
    for (record, status) in [
        ("v=spf1 ip4:127.0.0.1 ~all", "ok"),
        ("v=spf1 ip4:127.0.0.0/8 -all", "ok"),
        ("v=spf1 a:out.example.test -all", "ok"),
        ("v=spf1 mx -all", "ok"),
        ("v=spf1 include:here.example.test -all", "ok"),
        ("v=spf1 redirect=here.example.test", "ok"),
        ("v=spf1 -all", "failed"),
        ("v=spf1 ~all", "failed"),
        ("v=spf1 ip4:192.0.2.1 -all", "unknown"),
        ("v=spf1 include:there.example.test -all", "unknown"),
        ("v=spf1 -ip4:127.0.0.1 ip4:127.0.0.0/8 -all", "unknown"),
        (
            "v=spf1 -exists:%{i}.example.test ip4:127.0.0.1 -all",
            "unknown",
        ),
        ("v=spf1 include:example.test -all", "unknown"),
        ("v=spf1 ?all", "unknown"),
        ("v=spf1 +all", "warning"),
        ("v=spf1 +ALL", "warning"),
    ] {
        let value: &[&str] = &[record];
        let mut table = vec![("TXT example.test", value)];
        table.extend_from_slice(others);
        e.installation.dns_server(Some(fake_net::dns(&table).await));
        let r = sender_check(&e, &chef, &w, id, Value::Null).await.ok();
        let spf = part(&r, "records", "spf");
        assert_eq!(spf["status"], status, "{record}: {spf}");
        // Every row says what to enter: the present record, with the server added if it is not named.
        let value = spf["entry"]["value"].as_str().unwrap();
        assert!(value.starts_with("v=spf1"), "{record}: {spf}");
        assert_eq!(
            value == record,
            status == "ok" || record.split_whitespace().any(|t| t == "ip4:127.0.0.1"),
            "{record}: {spf}"
        );
        // An undecided record is described truthfully, also when it excludes the address on purpose.
        if status == "unknown" {
            let message = spf["message"].as_str().unwrap();
            assert!(
                message.contains("erlaubt die Adresse des Mailservers nicht ausdrücklich"),
                "{record}: {message}"
            );
            assert!(
                !message.contains("nennt dessen Adresse nicht"),
                "{record}: {message}"
            );
        }
        // Entering exactly the value shown makes the row green.
        if status != "ok" {
            let shown: &[&str] = &[value];
            let mut table = vec![("TXT example.test", shown)];
            table.extend_from_slice(others);
            e.installation.dns_server(Some(fake_net::dns(&table).await));
            let again = sender_check(&e, &chef, &w, id, Value::Null).await.ok();
            let spf = part(&again, "records", "spf");
            if record.contains('%') || record.contains("-ip4:127.0.0.1") || record.contains("+all")
            {
                continue;
            }
            assert_eq!(spf["status"], "ok", "{record} -> {value}: {spf}");
        }
    }
}

#[tokio::test]
async fn the_check_names_the_failing_step_and_the_wrong_records() {
    let e = env().await;
    let chef = e.chef().await;
    e.installation.dns_server(Some(
        fake_net::dns(&[(
            "TXT example.test",
            &["v=spf1 mx -all", "v=spf1 include:other.example.test ~all"],
        )])
        .await,
    ));
    let (port, _) = fake_net::smtp(true).await;
    let id = e
        .post(Some(&chef.bei(1)), SERVERS, check_server(port))
        .await
        .ok()["id"]
        .as_u64()
        .unwrap();
    let path = format!("{SERVERS}/{id}/check");
    let r = e.post(Some(&chef.bei(1)), &path, json!({})).await.ok();
    assert_eq!(r["ok"], false, "{r}");
    let sender = part(&r, "steps", "sender");
    assert_eq!(sender["status"], "failed", "{r}");
    assert!(sender["problem"]["advice"].as_str().unwrap().len() > 10);
    let w = chef.bei(1);
    let r = sender_check(&e, &chef, &w, id, Value::Null).await.ok();
    assert_eq!(part(&r, "records", "spf")["status"], "warning", "{r}");
    assert_eq!(part(&r, "records", "mx")["status"], "missing", "{r}");

    // Nothing listens on the port any more: the connection fails, the rest is not tried.
    let closed = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = closed.local_addr().unwrap().port();
    drop(closed);
    let mut body = check_server(port);
    body["bezeichnung"] = json!("Zu");
    let id = e.post(Some(&chef.bei(1)), SERVERS, body).await.ok()["id"]
        .as_u64()
        .unwrap();
    let r = e
        .post(
            Some(&chef.bei(1)),
            &format!("{SERVERS}/{id}/check"),
            json!({}),
        )
        .await
        .ok();
    assert_eq!(part(&r, "steps", "connect")["status"], "failed", "{r}");
    assert_eq!(part(&r, "steps", "sender")["status"], "skipped", "{r}");

    // A DNS server that does not answer: unknown, not "missing".
    let silent = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
    e.installation
        .dns_server(Some(silent.local_addr().unwrap()));
    let r = sender_check(&e, &chef, &w, id, Value::Null).await.ok();
    for record in r["records"].as_array().unwrap() {
        assert_eq!(record["status"], "unknown", "{r}");
    }
}

#[tokio::test]
async fn newsletter_admins_check_servers_without_seeing_access_data() {
    let e = env().await;
    let chef = e.chef().await;
    let two = e.kunde(&chef, "Beispielverein").await;
    e.installation.dns_server(Some(
        fake_net::dns(&[("TXT example.test", &["v=spf1 -all"])]).await,
    ));
    let (port, _) = fake_net::smtp(false).await;
    let id = e
        .post(Some(&chef.bei(1)), SERVERS, check_server(port))
        .await
        .ok()["id"]
        .as_u64()
        .unwrap();
    let path = format!("{SERVERS}/{id}/check");

    let admin = customer_admin(&e, two).await;
    let r = e.post(Some(&admin), &path, json!({})).await.ok();
    assert_eq!(r["ok"], true, "{r}");
    let text = r.to_string();
    assert!(
        !text.contains("127.0.0.1") && !text.contains(&port.to_string()),
        "access data shown: {text}"
    );
    let r = e.post(Some(&chef.bei(1)), &path, json!({})).await.ok();
    assert!(r.to_string().contains("127.0.0.1"), "{r}");

    // A failure is the operator's to fix: the customer has no „Bearbeiten“ and learns no access data.
    let mut body = check_server(1);
    body["bezeichnung"] = json!("Unreachable");
    let broken = e.post(Some(&chef.bei(1)), SERVERS, body).await.ok()["id"]
        .as_u64()
        .unwrap();
    let broken = format!("{SERVERS}/{broken}/check");
    let r = e.post(Some(&admin), &broken, json!({})).await.ok();
    let step = part(&r, "steps", "connect");
    assert_eq!(step["status"], "failed", "{r}");
    assert!(
        step["problem"]["advice"]
            .as_str()
            .unwrap()
            .contains("Betreiber"),
        "{r}"
    );
    let text = r.to_string();
    assert!(
        !text.contains("127.0.0.1") && !text.contains("Bearbeiten"),
        "{text}"
    );
    let r = e.post(Some(&chef.bei(1)), &broken, json!({})).await.ok();
    assert!(
        part(&r, "steps", "connect")["problem"]["advice"]
            .as_str()
            .unwrap()
            .contains("Server-Adresse"),
        "{r}"
    );

    // The assistant gets the same report as text.
    let s = newsletter::mcp::Server {
        store: e.st.clone(),
        mailer: e.mail.clone(),
        settings: settings(PUBLIC),
        pruefadressen: vec![],
        rueckmeldung: vec![],
        import_dir: None,
        installation: e.installation.clone(),
        key: test_schluessel(),
    };
    let (failed, text) = werkzeug(
        &s,
        Some(admin.id),
        "mail_server_check",
        json!({"name": "Post"}),
    )
    .await;
    assert!(!failed, "{text}");
    assert!(text.contains("Anmeldung"), "{text}");
    assert!(!text.contains("127.0.0.1"), "access data shown: {text}");
    let (failed, text) = werkzeug(
        &s,
        Some(admin.id),
        "sender_dns",
        json!({"id": e.sender_for(id).await}),
    )
    .await;
    assert!(!failed, "{text}");
    for part in [
        "SPF",
        "erlaubt keinem Server",
        "DKIM",
        "DMARC",
        "v=DMARC1; p=none; rua=mailto:post@example.test",
    ] {
        assert!(text.contains(part), "{part} missing: {text}");
    }
    assert!(!text.contains("127.0.0.1"), "access data shown: {text}");
}

#[tokio::test]
async fn the_operator_groups_newsletters_and_the_switcher_shows_the_groups() {
    let e = env().await;
    let chef = e.chef().await;
    let south = e.kunde(&chef, "Beispielverein Süd").await;
    let north = e.kunde(&chef, "Beispielverein Nord").await;
    let api = "/admin/api";

    // No group yet: every newsletter stands alone.
    let l = e.get(Some(&chef), &format!("{api}/customers")).await.ok();
    assert!(l["mandanten"][0]["group"].is_null(), "{l}");
    assert_eq!(
        e.get(Some(&chef), &format!("{api}/newsletter-groups"))
            .await
            .ok()["groups"],
        json!([])
    );

    // Create a group; names are unique and never empty.
    let g = e
        .post(
            Some(&chef),
            &format!("{api}/newsletter-groups"),
            json!({"name": "Vereine"}),
        )
        .await
        .ok()["id"]
        .as_u64()
        .unwrap();
    for name in ["vereine", "  "] {
        let r = e
            .post(
                Some(&chef),
                &format!("{api}/newsletter-groups"),
                json!({"name": name}),
            )
            .await;
        assert_eq!(r.status, StatusCode::CONFLICT, "{}", r.body);
    }
    let r = e
        .post(
            Some(&chef),
            &format!("{api}/newsletter-groups"),
            json!({"name": "vereine"}),
        )
        .await;
    assert!(
        r.json()["fehler"].as_str().unwrap().contains("Gruppe"),
        "{}",
        r.body
    );

    // Put two newsletters into it; the lists and the switcher name the group.
    for id in [south, north] {
        e.post(
            Some(&chef),
            &format!("{api}/customers/{id}/group"),
            json!({"group": g}),
        )
        .await
        .ok();
    }
    let l = e.get(Some(&chef), &format!("{api}/customers")).await.ok();
    assert_eq!(l["mandanten"][0]["group"], Value::Null, "{l}");
    assert_eq!(l["mandanten"][1]["group"]["name"], "Vereine", "{l}");
    let gl = e
        .get(Some(&chef), &format!("{api}/newsletter-groups"))
        .await
        .ok();
    assert_eq!(gl["groups"][0]["name"], "Vereine");
    assert_eq!(gl["groups"][0]["newsletters"], 2, "{gl}");
    let s = e.get(Some(&chef), &format!("{api}/session")).await.ok();
    assert_eq!(s["mandanten"][1]["group"], "Vereine", "{s}");
    assert_eq!(s["mandanten"][0]["group"], Value::Null, "{s}");

    // Rename: the newsletters keep their group.
    e.post(
        Some(&chef),
        &format!("{api}/newsletter-groups/{g}"),
        json!({"name": "Mitgliedsvereine"}),
    )
    .await
    .ok();
    let l = e.get(Some(&chef), &format!("{api}/customers")).await.ok();
    assert_eq!(l["mandanten"][2]["group"]["name"], "Mitgliedsvereine");

    // Taking one out of the group leaves the other in.
    e.post(
        Some(&chef),
        &format!("{api}/customers/{north}/group"),
        json!({"group": null}),
    )
    .await
    .ok();
    let gl = e
        .get(Some(&chef), &format!("{api}/newsletter-groups"))
        .await
        .ok();
    assert_eq!(gl["groups"][0]["newsletters"], 1, "{gl}");

    // Deleting a group never deletes a newsletter; the answer names who was in it.
    let r = e
        .post(
            Some(&chef),
            &format!("{api}/newsletter-groups/{g}/delete"),
            json!({}),
        )
        .await
        .ok();
    assert_eq!(r["newsletters"], json!(["Beispielverein Süd"]), "{r}");
    let l = e.get(Some(&chef), &format!("{api}/customers")).await.ok();
    assert_eq!(
        namen(&l, "mandanten", "name"),
        ["Standard", "Beispielverein Süd", "Beispielverein Nord"]
    );
    assert!(l["mandanten"][1]["group"].is_null(), "{l}");
    let log = e.get(Some(&chef), &format!("{api}/audit-log")).await.ok();
    assert!(log.to_string().contains("newsletter_group.create"), "{log}");
}

#[tokio::test]
async fn only_the_operator_manages_newsletter_groups() {
    let e = env().await;
    let chef = e.chef().await;
    let (id, _) = testgeraet::person(
        &e.st,
        &rp(PUBLIC),
        "mia@example.test",
        "Mia",
        &["Verwaltung"],
        Utc::now(),
    )
    .await;
    let mia = e.sitzung(id).await;
    let api = "/admin/api";
    let g = e
        .post(
            Some(&chef),
            &format!("{api}/newsletter-groups"),
            json!({"name": "Vereine"}),
        )
        .await
        .ok()["id"]
        .as_u64()
        .unwrap();
    assert_eq!(
        e.get(Some(&mia), &format!("{api}/newsletter-groups"))
            .await
            .status,
        StatusCode::FORBIDDEN
    );
    for (uri, body) in [
        (format!("{api}/newsletter-groups"), json!({"name": "Neu"})),
        (
            format!("{api}/newsletter-groups/{g}"),
            json!({"name": "Neu"}),
        ),
        (format!("{api}/newsletter-groups/{g}/delete"), json!({})),
        (format!("{api}/customers/1/group"), json!({"group": g})),
    ] {
        let r = e.post(Some(&mia), &uri, body).await;
        assert_eq!(r.status, StatusCode::FORBIDDEN, "{uri} {}", r.body);
    }
}

#[tokio::test]
async fn the_assistant_manages_newsletter_groups_and_asks_before_deleting() {
    let e = env().await;
    let chef = e.chef().await;
    let second = e.kunde(&chef, "Beispielverein").await;
    let s = newsletter::mcp::Server {
        store: e.st.clone(),
        mailer: e.mail.clone(),
        settings: settings(PUBLIC),
        pruefadressen: vec![],
        rueckmeldung: vec![],
        import_dir: None,
        installation: Installation::neu(false, vec![], TrustedProxies::default()),
        key: newsletter::schluessel::test_schluessel(),
    };
    let user = Some(chef.id);

    let (f, t) = werkzeug(
        &s,
        user,
        "newsletter_group_save",
        json!({"name": "Vereine"}),
    )
    .await;
    assert!(!f, "{t}");
    let (f, t) = werkzeug(
        &s,
        user,
        "newsletter_group_assign",
        json!({"newsletter": "Beispielverein", "group": "Vereine"}),
    )
    .await;
    assert!(!f && t.contains("Vereine"), "{t}");
    let (f, t) = werkzeug(&s, user, "newsletter_groups", json!({})).await;
    assert!(
        !f && t.contains("Vereine") && t.contains("Beispielverein"),
        "{t}"
    );
    let in_group: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM mandanten WHERE id = ? AND newsletter_group_id IS NOT NULL",
    )
    .bind(second)
    .fetch_one(e.st.pool())
    .await
    .unwrap();
    assert_eq!(in_group, 1);

    // Rename through the same tool.
    let (f, t) = werkzeug(
        &s,
        user,
        "newsletter_group_save",
        json!({"name": "Vereine", "new_name": "Mitgliedsvereine"}),
    )
    .await;
    assert!(!f, "{t}");

    // Deleting asks first and names the affected newsletters; the answer to the code deletes.
    let (f, t) = werkzeug(
        &s,
        user,
        "newsletter_group_delete",
        json!({"group": "Mitgliedsvereine"}),
    )
    .await;
    assert!(
        !f && t.contains("Beispielverein") && t.contains("Noch nichts geändert"),
        "{t}"
    );
    let code = t
        .split("confirmation_code ")
        .nth(1)
        .unwrap()
        .split_whitespace()
        .next()
        .unwrap()
        .to_string();
    let still: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM newsletter_groups")
        .fetch_one(e.st.pool())
        .await
        .unwrap();
    assert_eq!(still, 1, "nothing deleted before the yes");
    let (f, t) = werkzeug(
        &s,
        user,
        "newsletter_group_delete",
        json!({"group": "Mitgliedsvereine", "confirmation_code": code}),
    )
    .await;
    assert!(!f, "{t}");
    let left: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM mandanten")
        .fetch_one(e.st.pool())
        .await
        .unwrap();
    assert_eq!(left, 2, "the newsletters stay");
}

/// A server without a sender has no address to send from: its test mail says what to do instead of failing
/// somewhere inside (card CE415332).
#[tokio::test]
async fn the_check_of_a_server_without_sender_passes_and_points_to_senders() {
    // Card 535C313E, acceptance f-ad93cfa7 B1: a new server has no sender yet; its connection is fine, so the
    // check must not report a rejected sender address that was never asked.
    let e = env().await;
    let chef = e.chef().await;
    let (port, commands) = fake_net::smtp(false).await;
    let id = e
        .post(
            Some(&chef),
            SERVERS,
            json!({"bezeichnung": "Leer", "host": "127.0.0.1", "port": port, "tls": "none", "benutzer": "",
                "pro_minute": 0, "pro_stunde": 0, "pro_tag": 0}),
        )
        .await
        .ok()["id"]
        .as_u64()
        .unwrap();
    let r = e
        .post(Some(&chef), &format!("{SERVERS}/{id}/check"), json!({}))
        .await
        .ok();
    assert_eq!(r["ok"], true, "{r}");
    let sender = part(&r, "steps", "sender");
    assert_eq!(sender["status"], "skipped", "{r}");
    assert!(sender["problem"].is_null(), "{r}");
    assert!(sender["details"].to_string().contains("„Absender“"), "{r}");
    assert!(!r.to_string().contains("lehnt"), "{r}");
    let sent = commands.lock().unwrap().join("\n").to_uppercase();
    assert!(!sent.contains("MAIL FROM"), "nothing to announce: {sent}");

    // The assistant gets the same result.
    let s = newsletter::mcp::Server {
        store: e.st.clone(),
        mailer: e.mail.clone(),
        settings: settings(PUBLIC),
        pruefadressen: vec![],
        rueckmeldung: vec![],
        import_dir: None,
        installation: e.installation.clone(),
        key: test_schluessel(),
    };
    let (failed, text) = werkzeug(
        &s,
        Some(chef.id),
        "mail_server_check",
        json!({"name": "Leer"}),
    )
    .await;
    assert!(!failed, "{text}");
    assert!(
        !text.contains("lehnt") && !text.contains("fehlgeschlagen"),
        "{text}"
    );
    assert!(text.contains("„Absender“"), "{text}");
}

#[tokio::test]
async fn a_server_without_sender_names_the_missing_sender_for_its_test_mail() {
    let e = env().await;
    let chef = e.chef().await;
    let id = e
        .post(
            Some(&chef),
            SERVERS,
            json!({"bezeichnung": "Leer", "host": "192.0.2.25", "port": 587, "tls": "none", "benutzer": "",
                "pro_minute": 0, "pro_stunde": 0, "pro_tag": 0}),
        )
        .await
        .ok()["id"]
        .as_u64()
        .unwrap();
    let r = e
        .post(Some(&chef), &format!("{SERVERS}/{id}/test"), json!({}))
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{}", r.body);
    assert!(r.body.contains("noch keinen Absender"), "{}", r.body);
}

/// Card 7CEE93AC: logo and symbol of the administration can come from "Medien". The administration keeps its own copy,
/// and only an image of the chosen newsletter is taken.
#[tokio::test]
async fn admin_look_takes_a_copy_of_an_image_from_media() {
    let e = env().await;
    let chef = e.chef().await;
    let second = e.kunde(&chef, "Beispielverein").await;
    let png = |w, h| {
        let mut out = std::io::Cursor::new(Vec::new());
        image::DynamicImage::new_rgb8(w, h)
            .write_to(&mut out, image::ImageFormat::Png)
            .unwrap();
        out.into_inner()
    };
    let add = async |mandant, name: &str, bytes| {
        let st = e.st.fuer(mandant);
        st.add_medium(name, bytes, "", Utc::now()).await.unwrap().id
    };
    let first = e.st.mandant();
    let logo = add(first, "logo.png", png(300, 100)).await;
    let symbol = add(first, "symbol.png", png(200, 200)).await;
    let wide = add(first, "wide.png", png(400, 200)).await;
    let foreign = add(second, "foreign.png", png(200, 200)).await;
    const API: &str = "/admin/api/branding";

    let change = json!({"logo_media_id": logo, "symbol_media_id": symbol});
    e.post(Some(&chef), API, change).await.ok();
    for bad in [
        json!({"logo_media_id": foreign}),
        json!({"symbol_media_id": foreign}),
        json!({"logo_media_id": 999_999}),
        json!({"symbol_media_id": wide}),
        json!({"logo_media_id": logo, "logo": ""}),
    ] {
        let r = e.post(Some(&chef), API, bad.clone()).await;
        assert_eq!(
            r.status,
            StatusCode::UNPROCESSABLE_ENTITY,
            "{bad}: {}",
            r.body
        );
    }

    // Deleting the image in "Medien" leaves the copy.
    let st = e.st.fuer(first);
    sqlx::query("DELETE FROM media WHERE customer_id = ?")
        .bind(st.mandant())
        .execute(st.pool())
        .await
        .unwrap();
    let v = e.get(None, API).await.ok();
    assert_eq!(
        (&v["has_logo"], &v["has_symbol"]),
        (&json!(true), &json!(true))
    );
    for picture in ["logo", "symbol"] {
        let r = e.get(None, &format!("/admin/branding/{picture}")).await;
        assert_eq!(r.status, StatusCode::OK, "{picture}");
    }

    // The assistant offers the same, with the newsletter the image belongs to.
    let s = newsletter::mcp::Server {
        store: e.st.clone(),
        mailer: e.mail.clone(),
        settings: settings(PUBLIC),
        pruefadressen: vec![],
        rueckmeldung: vec![],
        import_dir: None,
        installation: Installation::neu(false, vec![], TrustedProxies::default()),
        key: newsletter::schluessel::test_schluessel(),
    };
    let user = Some(chef.id);
    let save = "admin_appearance_save";
    let args = json!({"logo_media_id": foreign, "newsletter": "Standard"});
    let (failed, text) = werkzeug(&s, user, save, args).await;
    assert!(failed && text.starts_with("Logo:"), "{text}");
    let args = json!({"logo_media_id": foreign});
    let (failed, text) = werkzeug(&s, user, save, args).await;
    assert!(failed && text.contains("Für welchen Newsletter"), "{text}");
    let args = json!({"symbol_media_id": foreign, "newsletter": "Beispielverein"});
    let (failed, text) = werkzeug(&s, user, save, args).await;
    assert!(!failed, "{text}");
}
