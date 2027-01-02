//! Rights per newsletter (multiple newsletters concept, section 5, stage E) against a real MariaDB, mails in
//! memory: matrix of rights × newsletters × people for administration (HTTP) and assistant (MCP), plus a
//! source test that finds every query without a newsletter filter. Invented data only (`example.test`).

#[path = "gemeinsam/quellen.rs"]
mod quellen;
use quellen::{alle_quellen, ohne_testmodule, quelle};
#[path = "gemeinsam/aufbau.rs"]
mod aufbau;
use aufbau::{MemMailer, datenbank, options, rp};

use axum::Router;
use axum::body::Body;
use axum::extract::ConnectInfo;
use axum::http::{Request, StatusCode};
use chrono::Utc;
use http_body_util::BodyExt;
use newsletter::benutzer::{self, RECHTE};
use newsletter::installation::Installation;
use newsletter::permissions::{NEWSLETTER_RIGHTS, Scope};
use newsletter::proxy::TrustedProxies;
use newsletter::store::Store;
use newsletter::web::{Options, router};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::net::SocketAddr;
use std::sync::Arc;
use tower::ServiceExt;

const PUBLIC: &str = "http://news.example.test";

struct Resp {
    status: StatusCode,
    body: String,
}

impl Resp {
    fn json(&self) -> Value {
        serde_json::from_str(&self.body)
            .unwrap_or_else(|e| panic!("kein JSON ({e}): {} {}", self.status, self.body))
    }
}

/// A logged-in person.
#[derive(Clone)]
struct Wer {
    id: u64,
    token: String,
    csrf: String,
}

struct Env {
    app: Router,
    st: Store,
    mcp: Arc<newsletter::mcp::Server>,
    /// Newsletter 1 (default) and newsletter 2.
    n1: u64,
    n2: u64,
}

impl Env {
    async fn neu() -> Env {
        let st = datenbank("praxis@example.test").await;
        let mail = Arc::new(MemMailer::default());
        let installation = Installation::neu(false, vec![], TrustedProxies::default());
        let o = Options {
            passkey: Some(rp(PUBLIC)),
            turnstile_url: "http://127.0.0.1:9/".into(),
            ..options(&st, mail, PUBLIC, installation)
        };
        let mcp = o.mcp.clone();
        let app = router(o);
        let n1: u64 = sqlx::query_scalar("SELECT id FROM newsletters WHERE standard = 1")
            .fetch_one(st.pool())
            .await
            .unwrap();
        // Newsletter 2: in stage E only the test creates it (the page „Newsletter“ comes with stage D).
        let n2 = sqlx::query(
            "INSERT INTO newsletters (mandant_id, kennung, name) VALUES (1, 'zweiter', 'Zweiter Newsletter')",
        )
        .execute(st.pool())
        .await
        .unwrap()
        .last_insert_id();
        Env {
            app,
            st,
            mcp,
            n1,
            n2,
        }
    }

    async fn anfrage(&self, w: &Wer, methode: &str, uri: &str, body: Option<Value>) -> Resp {
        let mut b = Request::builder()
            .method(methode)
            .uri(uri)
            .header("host", "news.example.test")
            .header("cookie", format!("nl_verwaltung={}", w.token))
            .header("x-csrf-token", &w.csrf)
            .header("x-mail-bestaetigt", "ja");
        let inhalt = match body {
            Some(v) => {
                b = b
                    .header("content-type", "application/json")
                    .header("origin", PUBLIC);
                v.to_string()
            }
            None => String::new(),
        };
        let mut r = b.body(Body::from(inhalt)).unwrap();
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

    async fn get(&self, w: &Wer, uri: &str) -> Resp {
        self.anfrage(w, "GET", uri, None).await
    }

    async fn post(&self, w: &Wer, uri: &str, v: Value) -> Resp {
        self.anfrage(w, "POST", uri, Some(v)).await
    }

    /// A role with exactly these rights.
    async fn role(&self, name: &str, rights: &[&str]) {
        benutzer::create_role(&self.st, name, "", rights, "web", None, Utc::now())
            .await
            .unwrap();
    }

    async fn person(&self, email: &str, gruppen: &[&str]) -> Wer {
        let (id, _) = benutzer::anlegen(
            &self.st,
            email,
            "Beispielperson",
            gruppen,
            None,
            benutzer::link_ttl(),
            Utc::now(),
        )
        .await
        .unwrap();
        let (token, csrf) = benutzer::sitzung_anlegen(&self.st, id, "192.0.2.1", Utc::now())
            .await
            .unwrap();
        Wer { id, token, csrf }
    }

    /// Person subscribed to the named newsletters (SQL: in stage E no way creates subscriptions in several newsletters
    /// yet).
    async fn kontakt(&self, email: &str, newsletter: &[u64]) -> u64 {
        let id = sqlx::query(
            "INSERT INTO contacts (email, status, source, unsubscribe_token) VALUES (?, 'subscribed', 'test', ?)",
        )
        .bind(email)
        .bind(newsletter::links::new_token())
        .execute(self.st.pool())
        .await
        .unwrap()
        .last_insert_id();
        for n in newsletter {
            sqlx::query(
                "INSERT INTO abos (contact_id, newsletter_id, status) VALUES (?, ?, 'subscribed')",
            )
            .bind(id)
            .bind(n)
            .execute(self.st.pool())
            .await
            .unwrap();
        }
        id
    }
}

/// A person of the matrix with what they may do according to their groups.
struct Person {
    wer: Wer,
    name: String,
    /// Newsletter right → newsletters it applies to.
    rechte: BTreeMap<&'static str, BTreeSet<u64>>,
}

impl Person {
    fn darf(&self, recht: &str, newsletter: u64) -> bool {
        self.rechte[recht].contains(&newsletter)
    }

    fn sieht(&self, recht: &str, newsletter: &[u64]) -> bool {
        newsletter.iter().any(|n| self.darf(recht, *n))
    }
}

/// The world of the matrix: three people with subscriptions, two sends, fifteen people with groups.
struct Welt {
    e: Env,
    /// (e-mail, ID, newsletter)
    kontakte: Vec<(&'static str, u64, Vec<u64>)>,
    /// (ID, newsletter)
    versaende: Vec<(u64, u64)>,
    /// One with all rights, then per right one person with exactly this right and one with all others. So a route
    /// or a tool that asks for the wrong right shows.
    personen: Vec<Person>,
}

async fn welt() -> Welt {
    let e = Env::neu().await;
    let (n1, n2) = (e.n1, e.n2);
    let a = e.kontakt("a@example.test", &[n1]).await;
    let b = e.kontakt("b@example.test", &[n2]).await;
    let c = e.kontakt("c@example.test", &[n1, n2]).await;
    let v1 =
        e.st.create_campaign_fuer("Eins", "Text", None, n1, Utc::now())
            .await
            .unwrap();
    let v2 =
        e.st.create_campaign_fuer("Zwei", "Text", None, n2, Utc::now())
            .await
            .unwrap();
    e.role("Alle", NEWSLETTER_RIGHTS).await;
    let both = BTreeSet::from([n1, n2]);
    let mut personen = vec![Person {
        wer: e.person("alle@example.test", &["Alle"]).await,
        name: "alle".into(),
        rechte: NEWSLETTER_RIGHTS
            .iter()
            .map(|r| (*r, both.clone()))
            .collect(),
    }];
    for (i, recht) in NEWSLETTER_RIGHTS.iter().enumerate() {
        let others: Vec<&str> = NEWSLETTER_RIGHTS
            .iter()
            .filter(|r| *r != recht)
            .copied()
            .collect();
        for (role, rights) in [
            (format!("Only{i}"), vec![*recht]),
            (format!("Rest{i}"), others),
        ] {
            e.role(&role, &rights).await;
            personen.push(Person {
                wer: e
                    .person(&format!("{}@example.test", role.to_lowercase()), &[&role])
                    .await,
                name: format!("{role} ({recht})"),
                rechte: NEWSLETTER_RIGHTS
                    .iter()
                    .map(|r| {
                        let has = rights.contains(r);
                        (*r, if has { both.clone() } else { BTreeSet::new() })
                    })
                    .collect(),
            });
        }
    }
    Welt {
        kontakte: vec![
            ("a@example.test", a, vec![n1]),
            ("b@example.test", b, vec![n2]),
            ("c@example.test", c, vec![n1, n2]),
        ],
        versaende: vec![(v1, n1), (v2, n2)],
        personen,
        e,
    }
}

/// The expected status: `200`, otherwise exactly the named rejection status.
fn soll(darf: bool, sonst: StatusCode) -> StatusCode {
    if darf { StatusCode::OK } else { sonst }
}

impl Env {
    async fn abo_status(&self, contact: u64, newsletter: u64) -> String {
        sqlx::query_scalar("SELECT status FROM abos WHERE contact_id = ? AND newsletter_id = ?")
            .bind(contact)
            .bind(newsletter)
            .fetch_one(self.st.pool())
            .await
            .unwrap()
    }

    async fn kontakt_status(&self, id: u64) -> String {
        sqlx::query_scalar("SELECT status FROM contacts WHERE id = ?")
            .bind(id)
            .fetch_one(self.st.pool())
            .await
            .unwrap()
    }
}

#[tokio::test]
async fn matrix_empfaenger_je_newsletter_und_person() {
    let w = welt().await;
    for p in &w.personen {
        let mit_recht = |recht: &str| -> BTreeSet<&str> {
            w.kontakte
                .iter()
                .filter(|(_, _, n)| p.sieht(recht, n))
                .map(|(m, _, _)| *m)
                .collect()
        };
        if !p.darf("kontakte.lesen", w.e.n1) {
            for url in ["/admin/api/recipients", "/admin/api/overview"] {
                let r = w.e.get(&p.wer, url).await;
                assert_eq!(r.status, StatusCode::FORBIDDEN, "{url}: {}", p.name);
            }
            continue;
        }
        // List and overview follow `kontakte.lesen`, the export follows `kontakte.export`.
        let erwartet = mit_recht("kontakte.lesen");
        let liste = w.e.get(&p.wer, "/admin/api/recipients").await.json();
        let da: BTreeSet<&str> = liste["empfaenger"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| r["email"].as_str().unwrap())
            .collect();
        assert_eq!(da, erwartet, "Liste: {}", p.name);
        assert_eq!(liste["gesamt"], erwartet.len(), "{}", p.name);
        let csv = w.e.get(&p.wer, "/admin/api/recipients.csv").await;
        let may_export = p.darf("kontakte.export", w.e.n1);
        assert_eq!(
            csv.status,
            soll(may_export, StatusCode::FORBIDDEN),
            "CSV: {}",
            p.name
        );
        let export = mit_recht("kontakte.export");
        for (m, _, _) in &w.kontakte {
            assert_eq!(
                csv.body.contains(m),
                export.contains(m),
                "CSV {m}: {}",
                p.name
            );
        }
        let ueb = w.e.get(&p.wer, "/admin/api/overview").await.json();
        assert_eq!(ueb["angemeldet"], erwartet.len(), "Übersicht: {}", p.name);
        // Single view: foreign people do not exist (404, not 403).
        for (m, id, _) in &w.kontakte {
            let r =
                w.e.get(&p.wer, &format!("/admin/api/recipients/{id}"))
                    .await;
            assert_eq!(
                r.status,
                soll(erwartet.contains(m), StatusCode::FORBIDDEN),
                "Einzelansicht {m}: {}",
                p.name
            );
        }
    }
}

#[tokio::test]
async fn matrix_aktionen_an_empfaengern_nur_in_erlaubten_newslettern() {
    let w = welt().await;
    for p in &w.personen {
        for (m, id, n) in &w.kontakte {
            // Unsubscribe
            let darf = p.sieht("kontakte.abmelden", n);
            let r =
                w.e.post(
                    &p.wer,
                    &format!("/admin/api/recipients/{id}/unsubscribe"),
                    json!({}),
                )
                .await;
            assert_eq!(
                r.status,
                soll(darf, StatusCode::FORBIDDEN),
                "abmelden {m}: {}",
                p.name
            );
            // Stage C: only the subscriptions of the allowed newsletters are unsubscribed; the person only when none
            // remains.
            for nl in n {
                let soll = if p.darf("kontakte.abmelden", *nl) {
                    "unsubscribed"
                } else {
                    "subscribed"
                };
                assert_eq!(
                    w.e.abo_status(*id, *nl).await,
                    soll,
                    "Abo {m}/{nl}: {}",
                    p.name
                );
            }
            let alle = n.iter().all(|nl| p.darf("kontakte.abmelden", *nl));
            let status = if alle { "unsubscribed" } else { "subscribed" };
            assert_eq!(w.e.kontakt_status(*id).await, status, "{m}: {}", p.name);
            for q in [
                "UPDATE contacts SET status = 'subscribed' WHERE id = ?",
                "UPDATE abos SET status = 'subscribed' WHERE contact_id = ?",
            ] {
                sqlx::query(q)
                    .bind(id)
                    .execute(w.e.st.pool())
                    .await
                    .unwrap();
            }
            // Change address: foreign people do not exist
            let darf = p.sieht("kontakte.aendern", n);
            let r =
                w.e.post(
                    &p.wer,
                    &format!("/admin/api/recipients/{id}/address"),
                    json!({"email": format!("neu-{}-{id}@example.test", p.wer.id)}),
                )
                .await;
            assert_eq!(
                r.status,
                soll(darf, StatusCode::FORBIDDEN),
                "adresse {m}: {}: {}",
                p.name,
                r.body
            );
            sqlx::query(
                "UPDATE contacts SET request_email = NULL, confirm_token = NULL WHERE id = ?",
            )
            .bind(id)
            .execute(w.e.st.pool())
            .await
            .unwrap();
        }
    }
}

#[tokio::test]
async fn matrix_anlegen_und_import_je_newsletter_und_person() {
    let w = welt().await;
    let (n1, n2) = (w.e.n1, w.e.n2);
    // A foreign target newsletter is a clear rejection with the name of the right.
    let fremd = |recht: &str| json!({"fehler": "recht", "recht": recht});
    for p in &w.personen {
        for n in [n1, n2] {
            let r =
                w.e.post(
                    &p.wer,
                    "/admin/api/recipients",
                    json!({"email": format!("anlegen-{}-{n}@example.test", p.wer.id), "newsletter": n}),
                )
                .await;
            let darf = p.darf("kontakte.anlegen", n);
            assert_eq!(
                r.status,
                soll(darf, StatusCode::FORBIDDEN),
                "anlegen in {n}: {}: {}",
                p.name,
                r.body
            );
            if !darf {
                assert_eq!(r.json(), fremd("kontakte.anlegen"), "{}", p.name);
            }
            let r = w
                .e
                .post(
                    &p.wer,
                    "/admin/api/import",
                    json!({"newsletter": n, "ausfuehren": false, "dateien": [
                        {"art": "angemeldet", "name": "x.csv", "inhalt": "Email Address\nimport@example.test\n"}]}),
                )
                .await;
            let darf = p.darf("import.ausfuehren", n);
            assert_eq!(
                r.status,
                soll(darf, StatusCode::FORBIDDEN),
                "Import in {n}: {}: {}",
                p.name,
                r.body
            );
            if !darf {
                assert_eq!(r.json(), fremd("import.ausfuehren"), "{}", p.name);
            }
        }
    }
}

#[tokio::test]
async fn matrix_versaende_je_newsletter_und_person() {
    let w = welt().await;
    let (n1, n2) = (w.e.n1, w.e.n2);
    for p in &w.personen {
        if !p.darf("versand.lesen", n1) {
            let r = w.e.get(&p.wer, "/admin/api/campaigns").await;
            assert_eq!(r.status, StatusCode::FORBIDDEN, "{}", p.name);
            continue;
        }
        let liste = w.e.get(&p.wer, "/admin/api/campaigns").await.json();
        let da: BTreeSet<u64> = liste["versaende"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v["id"].as_u64().unwrap())
            .collect();
        let erwartet: BTreeSet<u64> = w
            .versaende
            .iter()
            .filter(|(_, n)| p.darf("versand.lesen", *n))
            .map(|(v, _)| *v)
            .collect();
        assert_eq!(da, erwartet, "Versände: {}", p.name);
    }
    // A fresh draft per person and newsletter: every action with its expected status.
    for p in &w.personen {
        for n in [n1, n2] {
            let v =
                w.e.st
                    .create_campaign_fuer("Matrix", "Text", None, n, Utc::now())
                    .await
                    .unwrap();
            let url = format!("/admin/api/campaigns/{v}");
            let pruefe = |recht: &'static str, weg: &'static str, r: &Resp| {
                assert_eq!(
                    r.status,
                    soll(p.darf(recht, n), StatusCode::FORBIDDEN),
                    "{weg} in Newsletter {n}: {}: {}",
                    p.name,
                    r.body
                );
            };
            let stand = || async { w.e.st.campaign(v).await.unwrap() };

            let r = w.e.get(&p.wer, &url).await;
            pruefe("versand.lesen", "lesen", &r);
            let r =
                w.e.post(&p.wer, "/admin/api/campaigns/preview", json!({"id": v}))
                    .await;
            pruefe("versand.lesen", "vorschau", &r);
            let r =
                w.e.post(&p.wer, &url, json!({"betreff": "Neu", "text": "Neu"}))
                    .await;
            pruefe("versand.bearbeiten", "ändern", &r);
            let betreff = if p.darf("versand.bearbeiten", n) {
                "Neu"
            } else {
                "Matrix"
            };
            assert_eq!(stand().await.subject, betreff, "{}", p.name);
            let r = w.e.post(&p.wer, &format!("{url}/test"), json!({})).await;
            pruefe("versand.bearbeiten", "test", &r);

            let code = w.e.st.mark_tested(&stand().await).await.unwrap();
            let r =
                w.e.post(&p.wer, &format!("{url}/release"), json!({"code": code}))
                    .await;
            pruefe("versand.freigeben", "freigeben", &r);
            if !p.darf("versand.freigeben", n) {
                assert_eq!(stand().await.status, "draft", "{}", p.name);
                w.e.st
                    .approve_tested_campaign(v, &code, Utc::now(), None)
                    .await
                    .unwrap();
            }
            let r = w.e.post(&p.wer, &format!("{url}/pause"), json!({})).await;
            pruefe("versand.freigeben", "anhalten", &r);
            if !p.darf("versand.freigeben", n) {
                assert_eq!(stand().await.status, "approved", "{}", p.name);
                w.e.st.pause_campaign(v).await.unwrap();
            }
            assert_eq!(stand().await.status, "paused", "{}", p.name);
            let r = w.e.post(&p.wer, &format!("{url}/resume"), json!({})).await;
            pruefe("versand.freigeben", "fortsetzen", &r);
            let danach = if p.darf("versand.freigeben", n) {
                "sending"
            } else {
                "paused"
            };
            assert_eq!(stand().await.status, danach, "{}", p.name);
        }
    }
}

#[tokio::test]
async fn roles_of_a_person_add_up() {
    let e = Env::neu().await;
    e.role("Reading", &["kontakte.lesen"]).await;
    e.role("Sending", &["versand.lesen"]).await;
    let one = e.person("one@example.test", &["Reading"]).await;
    let both = e.person("both@example.test", &["Reading", "Sending"]).await;
    assert_eq!(
        e.get(&one, "/admin/api/recipients").await.status,
        StatusCode::OK
    );
    assert_eq!(
        e.get(&one, "/admin/api/campaigns").await.status,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        e.get(&both, "/admin/api/recipients").await.status,
        StatusCode::OK
    );
    assert_eq!(
        e.get(&both, "/admin/api/campaigns").await.status,
        StatusCode::OK
    );
}

#[tokio::test]
async fn roles_gate_senders_like_mail_servers() {
    let e = Env::neu().await;
    e.role("Servers", &["mailserver.verwalten"]).await;
    e.role("Reading", &["kontakte.lesen"]).await;
    let servers = e.person("servers@example.test", &["Servers"]).await;
    let reading = e.person("reading@example.test", &["Reading"]).await;
    let url = "/admin/api/senders";
    assert_eq!(e.get(&servers, url).await.status, StatusCode::OK);
    assert_eq!(e.get(&reading, url).await.status, StatusCode::FORBIDDEN);
    // The right of a role never creates a sender: senders belong to the installation, like mail servers.
    let r = e.post(&servers, url, json!({})).await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "{}", r.body);
}

#[tokio::test]
async fn freigabe_geht_nur_an_die_abos_des_newsletters() {
    let w = welt().await;
    let (v1, _) = w.versaende[0];
    assert_eq!(w.e.st.count_empfaenger(v1).await.unwrap(), 2, "a und c");
    let c = w.e.st.campaign(v1).await.unwrap();
    let code = w.e.st.mark_tested(&c).await.unwrap();
    let n =
        w.e.st
            .approve_tested_campaign(v1, &code, Utc::now(), None)
            .await
            .unwrap();
    assert_eq!(n, 2);
    let an: Vec<String> = sqlx::query_scalar(
        "SELECT c.email FROM deliveries d JOIN contacts c ON c.id = d.contact_id WHERE d.campaign_id = ? ORDER BY c.email",
    )
    .bind(v1)
    .fetch_all(w.e.st.pool())
    .await
    .unwrap();
    assert_eq!(an, vec!["a@example.test", "c@example.test"]);
}

/// Subscriptions of a person (newsletter IDs), sorted by ID.
async fn abos_von(st: &Store, email: &str) -> Vec<u64> {
    sqlx::query_scalar(
        "SELECT a.newsletter_id FROM abos a JOIN contacts c ON c.id = a.contact_id \
         WHERE c.email = ? ORDER BY a.newsletter_id",
    )
    .bind(email)
    .fetch_all(st.pool())
    .await
    .unwrap()
}

#[tokio::test]
async fn import_wirkt_nur_auf_den_gewaehlten_newsletter() {
    let w = welt().await;
    let (n1, n2) = (w.e.n1, w.e.n2);
    // The person with the right for all newsletters chooses newsletter 1: b@ belongs only to newsletter 2 and stays.
    let alle = &w.personen[0].wer;
    let r = w
        .e
        .post(
            alle,
            "/admin/api/import",
            json!({"ausfuehren": true, "newsletter": n1, "dateien": [{
                "art": "abgemeldet", "name": "weg.csv",
                "inhalt": "Email Address,UNSUB_TIME\nb@example.test,2026-12-01 10:00:00\na@example.test,2026-12-01 10:00:00\n"}]}),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    assert_eq!(r.json()["fremd"], 1, "{}", r.body);
    let status = |m: &'static str| {
        let st = w.e.st.clone();
        async move {
            sqlx::query_scalar::<_, String>("SELECT status FROM contacts WHERE email = ?")
                .bind(m)
                .fetch_one(st.pool())
                .await
                .unwrap()
        }
    };
    assert_eq!(status("b@example.test").await, "subscribed");
    assert_eq!(status("a@example.test").await, "unsubscribed");
    // A new address gets its subscription only in the chosen newsletter.
    let r =
        w.e.post(
            alle,
            "/admin/api/import",
            json!({"ausfuehren": true, "newsletter": n2, "dateien": [{
                "art": "angemeldet", "name": "neu.csv",
                "inhalt": "Email Address,CONFIRM_TIME\nneu@example.test,2026-12-01 10:00:00\n"}]}),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    assert_eq!(abos_von(&w.e.st, "neu@example.test").await, vec![n2]);
}

#[tokio::test]
async fn empfaenger_hinzufuegen_wirkt_nur_auf_den_gewaehlten_newsletter() {
    let w = welt().await;
    let (n1, n2) = (w.e.n1, w.e.n2);
    let alle = &w.personen[0].wer;
    // b@ belongs only to newsletter 2: in newsletter 1 the person stays untouched, the answer names no ID.
    let r =
        w.e.post(
            alle,
            "/admin/api/recipients",
            json!({"email": "b@example.test", "newsletter": n1}),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    assert!(r.json()["id"].is_null(), "{}", r.body);
    assert_eq!(r.json()["bestaetigung_gesendet"], false, "{}", r.body);
    let angefragt: Option<i64> =
        sqlx::query_scalar("SELECT request_at FROM contacts WHERE email = 'b@example.test'")
            .fetch_one(w.e.st.pool())
            .await
            .unwrap();
    assert_eq!(angefragt, None);
    assert_eq!(abos_von(&w.e.st, "b@example.test").await, vec![n2]);
    // A new address gets its subscription only in the chosen newsletter.
    let r =
        w.e.post(
            alle,
            "/admin/api/recipients",
            json!({"email": "neu@example.test", "newsletter": n2}),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    assert_eq!(abos_von(&w.e.st, "neu@example.test").await, vec![n2]);
}

#[tokio::test]
async fn role_api_creates_shows_changes_and_deletes() {
    let e = Env::neu().await;
    e.role(
        "Chefs",
        &["gruppen.verwalten", "benutzer.verwalten", "kontakte.lesen"],
    )
    .await;
    let chef = e.person("chef@example.test", &["Chefs"]).await;
    let created = e
        .post(
            &chef,
            "/admin/api/roles",
            json!({"name": "Desk", "description": "Looks things up", "rights": ["kontakte.lesen"]}),
        )
        .await;
    assert_eq!(created.status, StatusCode::OK, "{}", created.body);
    let id = created.json()["id"].as_u64().unwrap();
    let find = async || {
        let v = e.get(&chef, "/admin/api/roles").await.json();
        v["roles"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["id"] == id)
            .cloned()
    };
    let desk = find().await.unwrap();
    assert_eq!(desk["rights"], json!(["kontakte.lesen"]));
    assert_eq!(
        (&desk["members"], &desk["changeable"]),
        (&json!(0), &json!(true))
    );
    let url = format!("/admin/api/roles/{id}");
    let r = e
        .post(
            &chef,
            &url,
            json!({"name": "Front desk", "description": "x"}),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    assert_eq!(find().await.unwrap()["name"], "Front desk");
    // A role somebody holds stays.
    e.person("desk@example.test", &["Front desk"]).await;
    let r = e.post(&chef, &format!("{url}/delete"), json!({})).await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{}", r.body);
    assert!(find().await.is_some());
    sqlx::query("DELETE FROM access_grants WHERE role_id = ?")
        .bind(id)
        .execute(e.st.pool())
        .await
        .unwrap();
    let r = e.post(&chef, &format!("{url}/delete"), json!({})).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    assert!(find().await.is_none());
}

// ------------------------------------------------------------------------------------------ Assistant (MCP)

async fn werkzeug(e: &Env, user: &Wer, name: &str, args: Value) -> (bool, String) {
    let anfrage = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call",
                         "params": {"name": name, "arguments": args}});
    let r = e
        .mcp
        .handle_fuer(&anfrage.to_string(), Some(user.id))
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

/// Card 8F648176: the report offers the same over the administration interface and over MCP, both only with the right to
/// release, and MCP sends nothing before the number was confirmed.
#[tokio::test]
async fn resend_unreached_is_the_same_in_the_ui_and_over_mcp() {
    let e = Env::neu().await;
    for address in [
        "full@example.test",
        "drop@example.test",
        "gone@example.test",
    ] {
        e.kontakt(address, &[e.n1]).await;
    }
    e.role(
        "Sender",
        &[
            "versand.lesen",
            "versand.freigeben",
            "assistent.lesen",
            "assistent.versenden",
        ],
    )
    .await;
    e.role(
        "Reader",
        &["versand.lesen", "assistent.lesen", "assistent.versenden"],
    )
    .await;
    let sender = e.person("sender@example.test", &["Sender"]).await;
    let reader = e.person("reader@example.test", &["Reader"]).await;
    let id =
        e.st.create_campaign("Neuigkeiten", "Hallo", None, Utc::now())
            .await
            .unwrap();
    e.st.approve_campaign(id, Utc::now()).await.unwrap();
    for (address, group) in [
        ("full", "not_delivered"),
        ("drop", "unclear"),
        ("gone", "dead"),
    ] {
        sqlx::query(
            "UPDATE deliveries d JOIN contacts c ON c.id = d.contact_id SET d.status = 'failed', \
             d.failure_group = ?, d.last_error = 'x' WHERE c.email = ?",
        )
        .bind(group)
        .bind(format!("{address}@example.test"))
        .execute(e.st.pool())
        .await
        .unwrap();
    }
    sqlx::query("UPDATE campaigns SET status = 'done' WHERE id = ?")
        .bind(id)
        .execute(e.st.pool())
        .await
        .unwrap();
    let json_of = |body: &str| serde_json::from_str::<Value>(body).unwrap();

    let page = json_of(
        &e.get(&sender, &format!("/admin/api/campaigns/{id}"))
            .await
            .body,
    );
    assert_eq!(
        page["resend"],
        json!({"allowed": true, "not_delivered": 1, "unclear_count": 1, "unclear": ["drop@example.test"]})
    );
    let page = json_of(
        &e.get(&reader, &format!("/admin/api/campaigns/{id}"))
            .await
            .body,
    );
    assert_eq!(page["resend"]["allowed"], false);
    assert_eq!(page["resend"]["unclear"], json!([]));
    let uri = format!("/admin/api/campaigns/{id}/resend");
    assert_eq!(
        e.post(&reader, &uri, json!({})).await.status,
        StatusCode::FORBIDDEN
    );
    let (refused, _) = werkzeug(&e, &reader, "send_unreached", json!({"id": id})).await;
    assert!(refused);

    // The question first: nothing is sent, the unclear address is named with the warning.
    let (failed, text) = werkzeug(&e, &sender, "send_unreached", json!({"id": id})).await;
    assert!(!failed, "{text}");
    assert!(
        text.contains("Noch nichts gesendet") && text.contains("confirm=1"),
        "{text}"
    );
    assert!(
        text.contains("drop@example.test") && text.contains("zweites Mal"),
        "{text}"
    );
    let (failed, text) = werkzeug(
        &e,
        &sender,
        "send_unreached",
        json!({"id": id, "include_unclear": true, "confirm": 1}),
    )
    .await;
    assert!(failed && text.contains("Nichts gesendet"), "{text}");
    assert_eq!(e.st.report(id).await.unwrap().pending, 0);

    let (failed, text) = werkzeug(
        &e,
        &sender,
        "send_unreached",
        json!({"id": id, "confirm": 1}),
    )
    .await;
    assert!(!failed, "{text}");
    let report = e.st.report(id).await.unwrap();
    assert_eq!(
        (report.status.as_str(), report.pending, report.failed.len()),
        ("sending", 1, 2)
    );
    // A second request, here over the administration interface, finds a running send.
    assert_eq!(
        e.post(&sender, &uri, json!({})).await.status,
        StatusCode::CONFLICT
    );

    sqlx::query(
        "UPDATE deliveries SET status = 'sent' WHERE campaign_id = ? AND status = 'pending'",
    )
    .bind(id)
    .execute(e.st.pool())
    .await
    .unwrap();
    sqlx::query("UPDATE campaigns SET status = 'done' WHERE id = ?")
        .bind(id)
        .execute(e.st.pool())
        .await
        .unwrap();
    // Only unclear ones left: without the tick there is nobody, with it one.
    assert_eq!(
        e.post(&sender, &uri, json!({})).await.status,
        StatusCode::CONFLICT
    );
    let r = e
        .post(&sender, &uri, json!({"include_unclear": true}))
        .await;
    assert_eq!(
        (r.status, json_of(&r.body)),
        (StatusCode::OK, json!({"recipients": 1}))
    );
    let logged: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM audit_log WHERE action = 'campaign.resend'")
            .fetch_one(e.st.pool())
            .await
            .unwrap();
    assert_eq!(logged, 1, "the accepted request over the interface");
}

fn nicht_da(id: u64) -> String {
    format!("Newsletter {id} gibt es nicht. Die vorhandenen zeigt das Werkzeug campaign_list.")
}

impl Env {
    /// The message for a foreign newsletter when the person only has `newsletter` to choose.
    async fn zur_wahl(&self, newsletter: u64) -> String {
        let (name, kennung): (String, String) =
            sqlx::query_as("SELECT name, kennung FROM newsletters WHERE id = ?")
                .bind(newsletter)
                .fetch_one(self.st.pool())
                .await
                .unwrap();
        format!("Diesen Newsletter gibt es für dich nicht. Zur Wahl: {name} ({kennung}).")
    }
}

#[tokio::test]
async fn matrix_assistent_je_newsletter_und_person() {
    let w = welt().await;
    let (n1, n2) = (w.e.n1, w.e.n2);
    let e = &w.e;
    sqlx::query("UPDATE mandanten SET pruefadressen = 'pruefung@example.test' WHERE id = 1")
        .execute(e.st.pool())
        .await
        .unwrap();
    const DENIED: &str = "Dafür fehlt dir das Recht.";
    // Every tool needs the chat right and the right of the same action in the administration.
    let may = |p: &Person, chat: &str, ui: &str, n: u64| p.darf(chat, n) && p.darf(ui, n);
    // The list follows `assistent.lesen` and `versand.lesen` (before the drafts below, it shows only the last 20).
    for p in &w.personen {
        let (f, t) = werkzeug(e, &p.wer, "campaign_list", json!({})).await;
        let any = [n1, n2]
            .iter()
            .any(|n| may(p, "assistent.lesen", "versand.lesen", *n));
        assert_eq!(f, !any, "{}: {t}", p.name);
        for (betreff, n) in [("„Eins“", n1), ("„Zwei“", n2)] {
            let darf = may(p, "assistent.lesen", "versand.lesen", n);
            assert_eq!(
                t.contains(betreff),
                darf,
                "Liste {betreff}: {}: {t}",
                p.name
            );
        }
    }
    for p in &w.personen {
        for n in [n1, n2] {
            let andere = if n == n1 { n2 } else { n1 };
            let v =
                e.st.create_campaign_fuer("Matrix", "Text", None, n, Utc::now())
                    .await
                    .unwrap();
            // Answer: if allowed it starts with `gut`; otherwise the send does not exist, and whoever has the action at
            // no newsletter gets „kein Recht“.
            let pruefe = |ui: &str, weg: &str, (f, t): (bool, String), gut: String| {
                let chat = if ui == "versand.lesen" {
                    "assistent.lesen"
                } else {
                    "assistent.versenden"
                };
                if may(p, chat, ui, n) {
                    assert!(!f && t.starts_with(&gut), "{weg} in {n}: {}: {t}", p.name);
                } else {
                    let soll = if may(p, chat, ui, andere) {
                        nicht_da(v)
                    } else {
                        DENIED.into()
                    };
                    assert_eq!((f, t), (true, soll), "{weg} in {n}: {}", p.name);
                }
            };
            let status = || async { e.st.campaign(v).await.unwrap().status };
            let r = werkzeug(e, &p.wer, "bericht", json!({"id": v})).await;
            pruefe("versand.lesen", "bericht", r, format!("Newsletter {v}: "));
            let senden = "assistent.versenden";
            let (write, release) = ("versand.bearbeiten", "versand.freigeben");
            let r = werkzeug(
                e,
                &p.wer,
                "entwurf_speichern",
                json!({"id": v, "betreff": "Neu", "text": "T"}),
            )
            .await;
            pruefe(write, "entwurf", r, format!("Entwurf {v} gespeichert."));
            let r = werkzeug(e, &p.wer, "test_mail_senden", json!({"id": v})).await;
            pruefe(write, "test", r, "Test-Mail „[Test] ".into());

            let code =
                e.st.mark_tested(&e.st.campaign(v).await.unwrap())
                    .await
                    .unwrap();
            let args = json!({"id": v, "freigabe_code": code});
            let r = werkzeug(e, &p.wer, "freigeben", args).await;
            pruefe(
                release,
                "freigeben",
                r,
                format!("Newsletter {v} freigegeben für "),
            );
            if !may(p, senden, release, n) {
                assert_eq!(status().await, "draft");
                e.st.approve_tested_campaign(v, &code, Utc::now(), None)
                    .await
                    .unwrap();
            }
            let r = werkzeug(e, &p.wer, "anhalten", json!({"id": v})).await;
            pruefe(
                release,
                "anhalten",
                r,
                format!("Versand von Newsletter {v} angehalten."),
            );
            if !may(p, senden, release, n) {
                assert_eq!(status().await, "approved");
                e.st.pause_campaign(v).await.unwrap();
            }
            let r = werkzeug(e, &p.wer, "fortsetzen", json!({"id": v})).await;
            pruefe(
                release,
                "fortsetzen",
                r,
                format!("Versand von Newsletter {v} läuft weiter."),
            );

            // New draft and import name the target newsletter.
            let args = json!({"newsletter": n, "betreff": "Neu", "text": "T"});
            let (f, t) = werkzeug(e, &p.wer, "entwurf_speichern", args).await;
            if may(p, senden, write, n) {
                assert!(!f && t.starts_with("Entwurf "), "{}: {t}", p.name);
            } else if may(p, senden, write, andere) {
                assert_eq!((f, t), (true, e.zur_wahl(andere).await), "{}", p.name);
            } else {
                assert_eq!((f, t), (true, DENIED.into()), "{}", p.name);
            }
            let args = json!({"newsletter": n, "angemeldet": "x.csv"});
            let (f, t) = werkzeug(e, &p.wer, "import_mailchimp", args).await;
            let soll = if may(p, senden, "import.ausfuehren", n) {
                "Import über den Assistenten ist nicht eingerichtet (der Import-Ordner ist auf dem Server nicht eingehängt).".into()
            } else if may(p, senden, "import.ausfuehren", andere) {
                e.zur_wahl(andere).await
            } else {
                DENIED.into()
            };
            assert_eq!((f, t), (true, soll), "Import in {n}: {}", p.name);
        }
    }
}

// ------------------------------------------------------------- newsletter.bearbeiten and newsletter.verwalten

async fn name_und_kennung(e: &Env, n: u64) -> (String, String) {
    sqlx::query_as("SELECT name, kennung FROM newsletters WHERE id = ?")
        .bind(n)
        .fetch_one(e.st.pool())
        .await
        .unwrap()
}

/// Right × newsletter × person, administration and assistant: only `newsletter.bearbeiten` for this newsletter
/// changes the name, only the customer right `newsletter.verwalten` the slug. Without the right all stays as it was.
#[tokio::test]
async fn matrix_newsletter_aendern_je_newsletter_und_person() {
    let mut w = welt().await;
    let (n1, n2) = (w.e.n1, w.e.n2);
    // Plus people with the right that renames: it is one right of the whole newsletter.
    w.e.role("Verwalten", &["newsletter.verwalten"]).await;
    w.e.role("Chat", &["assistent.versenden"]).await;
    let mut personen: Vec<(Person, bool)> = vec![];
    for p in w.personen.drain(..) {
        personen.push((p, false));
    }
    for (name, gruppen) in [
        ("verwalten", vec!["Verwalten"]),
        ("verwalten-chat", vec!["Verwalten", "Chat"]),
    ] {
        let mut rechte: BTreeMap<&'static str, BTreeSet<u64>> = NEWSLETTER_RIGHTS
            .iter()
            .map(|r| (*r, BTreeSet::new()))
            .collect();
        if gruppen.contains(&"Chat") {
            rechte.insert("assistent.versenden", BTreeSet::from([n1, n2]));
        }
        let wer = w.e.person(&format!("{name}@example.test"), &gruppen).await;
        personen.push((
            Person {
                wer,
                name: name.into(),
                rechte,
            },
            true,
        ));
    }
    let e = &w.e;
    let mut lauf = 0;
    for (p, verwaltet) in &personen {
        for n in [n1, n2] {
            lauf += 1;
            let wer = &p.name;
            let darf = p.darf("newsletter.bearbeiten", n);

            // Administration: slug.
            let vorher = name_und_kennung(e, n).await;
            let neu = format!("kennung-{lauf}");
            let r = e
                .post(
                    &p.wer,
                    &format!("/admin/api/newsletter/{n}/slug"),
                    json!({"kennung": neu}),
                )
                .await;
            assert_eq!(
                r.status,
                soll(*verwaltet, StatusCode::FORBIDDEN),
                "Kennung {n}: {wer}: {}",
                r.body
            );
            let soll_kennung = if *verwaltet { neu } else { vorher.1.clone() };
            assert_eq!(
                name_und_kennung(e, n).await,
                (vorher.0.clone(), soll_kennung),
                "Kennung {n}: {wer}"
            );

            // Assistant: it additionally needs its right for the newsletter (for the name) or at all.
            let vorher = name_und_kennung(e, n).await;
            let neu = format!("Chat {lauf}");
            let (f, t) = werkzeug(
                e,
                &p.wer,
                "newsletter_aendern",
                json!({"newsletter": n, "name": neu}),
            )
            .await;
            let chat = darf && p.darf("assistent.versenden", n);
            assert_eq!(!f, chat, "MCP Name {n}: {wer}: {t}");
            if !chat {
                assert!(
                    t.starts_with("Diesen Newsletter gibt es für dich nicht")
                        || t == "Dafür fehlt dir das Recht.",
                    "MCP Name {n}: {wer}: {t}"
                );
            }
            let soll_name = if chat { neu } else { vorher.0.clone() };
            assert_eq!(
                name_und_kennung(e, n).await.0,
                soll_name,
                "MCP Name {n}: {wer}"
            );

            let vorher = name_und_kennung(e, n).await;
            let neu = format!("chat-{lauf}");
            let (f, t) = werkzeug(
                e,
                &p.wer,
                "newsletter_aendern",
                json!({"newsletter": n, "kennung": neu}),
            )
            .await;
            let chat = *verwaltet && p.darf("assistent.versenden", n);
            assert_eq!(!f, chat, "MCP Kennung {n}: {wer}: {t}");
            let soll_kennung = if chat { neu } else { vorher.1.clone() };
            assert_eq!(
                name_und_kennung(e, n).await.1,
                soll_kennung,
                "MCP Kennung {n}: {wer}"
            );
        }
    }
}

#[tokio::test]
async fn newsletter_aendern_prueft_eingaben_und_kunde() {
    let w = welt().await;
    let (n1, n2) = (w.e.n1, w.e.n2);
    let e = &w.e;
    e.role(
        "Beides",
        &[
            "newsletter.bearbeiten",
            "newsletter.verwalten",
            "assistent.versenden",
        ],
    )
    .await;
    let wer = e.person("beides@example.test", &["Beides"]).await;
    let kennung_url = format!("/admin/api/newsletter/{n1}/slug");
    let vorher = name_und_kennung(e, n1).await;
    let zweiter = name_und_kennung(e, n2).await;
    // Empty, too long, line break, and duplicate: the assistant finds newsletters by name or slug.
    let lang = "x".repeat(201);
    for name in [
        "",
        "   ",
        lang.as_str(),
        "a\nb",
        zweiter.0.as_str(),
        zweiter.1.as_str(),
    ] {
        let args = json!({"newsletter": n1, "name": name});
        let (f, t) = werkzeug(e, &wer, "newsletter_aendern", args).await;
        assert!(f, "Name {name:?}: {t}");
    }
    let lang = "x".repeat(41);
    for kennung in [
        "",
        "Mit Leerzeichen",
        "Groß",
        "-vorn",
        "a/b",
        lang.as_str(),
        zweiter.1.as_str(),
    ] {
        let r = e
            .post(&wer, &kennung_url, json!({"kennung": kennung}))
            .await;
        assert_eq!(
            r.status,
            StatusCode::UNPROCESSABLE_ENTITY,
            "Kennung {kennung:?}: {}",
            r.body
        );
    }
    assert_eq!(name_und_kennung(e, n1).await, vorher);
    // Both at once: if one fails, the other stays too.
    let (f, t) = werkzeug(
        e,
        &wer,
        "newsletter_aendern",
        json!({"newsletter": n1, "name": "Neu", "kennung": "a/b"}),
    )
    .await;
    assert!(f, "{t}");
    assert_eq!(name_und_kennung(e, n1).await, vorher);
    let (f, t) = werkzeug(e, &wer, "newsletter_aendern", json!({"newsletter": n1})).await;
    assert!(f, "{t}");
    // A newsletter of another customer is not there.
    let k2 = sqlx::query("INSERT INTO mandanten (name, kennung) VALUES ('Zweiter Kunde', 'zwei')")
        .execute(e.st.pool())
        .await
        .unwrap()
        .last_insert_id();
    let fremd = sqlx::query(
        "INSERT INTO newsletters (mandant_id, kennung, name) VALUES (?, 'fremd', 'Fremd')",
    )
    .bind(k2)
    .execute(e.st.pool())
    .await
    .unwrap()
    .last_insert_id();
    for (pfad, body) in [("slug", json!({"kennung": "gekapert"}))] {
        let r = e
            .post(&wer, &format!("/admin/api/newsletter/{fremd}/{pfad}"), body)
            .await;
        assert_eq!(r.status, StatusCode::NOT_FOUND, "{pfad}: {}", r.body);
    }
    assert_eq!(
        name_und_kennung(e, fremd).await,
        ("Fremd".to_string(), "fremd".to_string())
    );
    // The change is in the log.
    let args = json!({"newsletter": n1, "name": "  Rezepte  "});
    let (f, t) = werkzeug(e, &wer, "newsletter_aendern", args).await;
    assert!(!f, "{t}");
    assert_eq!(name_und_kennung(e, n1).await.0, "Rezepte");
    let zeilen: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM audit_log WHERE action = 'newsletter.aendern' AND object_id = ?",
    )
    .bind(n1)
    .fetch_one(e.st.pool())
    .await
    .unwrap();
    assert_eq!(zeilen, 1);
}

/// Concept section 5: the groups that already exist get the new rights.
#[tokio::test]
async fn bestehende_gruppen_bekommen_die_neuen_rechte() {
    let e = Env::neu().await;
    let mut ist: Vec<(String, String)> = sqlx::query_as(
        "SELECT g.name, r.`right` FROM user_group_rights r JOIN user_groups g ON g.id = r.group_id \
         WHERE g.mandant_id = 1 AND r.`right` LIKE 'newsletter.%'",
    )
    .fetch_all(e.st.pool())
    .await
    .unwrap();
    ist.sort();
    let soll = [
        ("Adresspflege", "newsletter.bearbeiten"),
        ("Verwaltung", "newsletter.bearbeiten"),
        ("Verwaltung", "newsletter.verwalten"),
    ];
    assert_eq!(ist, soll.map(|(g, r)| (g.to_string(), r.to_string())));
}

// -------------------------------------------------------------------------------- no query without a filter

/// Every right is either a newsletter right (applies per newsletter) or a customer right (applies to the whole
/// customer). A new right must be classified here, otherwise this test fails.
const KUNDENRECHTE: &[&str] = &[
    "newsletter.verwalten",
    "benutzer.verwalten",
    "gruppen.verwalten",
    "mailserver.verwalten",
    "einstellungen.lesen",
    "kunde.verwalten",
    "contacts.resubscribe_unconfirmed",
    "forms.edit_html",
];

#[test]
fn jedes_recht_ist_eingeordnet() {
    for (r, _) in RECHTE {
        assert!(
            NEWSLETTER_RIGHTS.contains(r) ^ KUNDENRECHTE.contains(r),
            "Recht {r} ist weder Newsletter- noch Kundenrecht (oder beides)"
        );
    }
    for r in NEWSLETTER_RIGHTS.iter().chain(KUNDENRECHTE) {
        assert!(RECHTE.iter().any(|(x, _)| x == r), "{r} fehlt in RECHTE");
    }
}

fn ist_kommentar(zeile: &str) -> bool {
    zeile.trim_start().starts_with("//")
}

/// Words (lower case) and punctuation with their line; whitespace, line continuation, `\n` and backticks only separate.
fn zerlegen(zeilen: &[&str]) -> Vec<(usize, String)> {
    let mut aus = vec![];
    for (i, z) in zeilen.iter().enumerate() {
        if ist_kommentar(z) {
            continue;
        }
        let z = z.replace("\\n", " ").replace("\\t", " ");
        let mut wort = String::new();
        for c in z.chars().chain([' ']) {
            if c.is_alphanumeric() || c == '_' {
                wort.extend(c.to_lowercase());
                continue;
            }
            if !wort.is_empty() {
                aus.push((i, std::mem::take(&mut wort)));
            }
            if !(c.is_whitespace() || c == '\\' || c == '`') {
                aus.push((i, c.to_string()));
            }
        }
    }
    aus
}

/// Is there a table with subscriber data at position `i` after FROM, JOIN, UPDATE, INTO or in a comma list?
fn ist_tabellenzugriff(w: &[(usize, String)], i: usize) -> bool {
    if !["contacts", "abos", "campaigns", "deliveries"].contains(&w[i].1.as_str()) || i == 0 {
        return false;
    }
    match w[i - 1].1.as_str() {
        "from" | "join" | "update" | "into" => true,
        "," => w[..i - 1]
            .iter()
            .rev()
            .take(8)
            .map(|(_, x)| x.as_str())
            .take_while(|x| {
                (*x == "," || x.chars().all(|c| c.is_alphanumeric() || c == '_'))
                    && !["select", "where", "by", "set", "values"].contains(x)
            })
            .any(|x| x == "from"),
        _ => false,
    }
}

/// Checks an approval comment may name (besides the names of the rights).
const PRUEFUNGEN: &[&str] = &[
    "kontakt_gate",
    "versand_gate",
    "versand_pruefen",
    "ziel_pruefen",
    "target_newsletter",
    "newsletter_waehlen",
    "list_campaigns",
    "Scope::contacts_sql",
    "Scope::campaigns_sql",
    // Assigning to another customer: only who manages all customers gets that far.
    "superadmin_gate",
];

/// `nl-frei:` counts only with a named check: one of [`PRUEFUNGEN`] or a right in backticks. Where no person
/// asks at all, the reason begins with „Systemlauf“ or „Öffentlicher Weg“.
fn freigabe_benannt(text: &str) -> bool {
    text.split("nl-frei:").skip(1).any(|grund| {
        let grund = grund.trim_start();
        let kommentar = grund.lines().next().unwrap_or_default();
        grund.starts_with("Systemlauf")
            || grund.starts_with("Öffentlicher Weg")
            || kommentar
                .split('`')
                .skip(1)
                .step_by(2)
                .any(|name| PRUEFUNGEN.contains(&name) || RECHTE.iter().any(|(r, _)| *r == name))
    })
}

/// Line numbers (1-based) of the queries without a filter in a source file.
fn abfragen_ohne_filter(text: &str) -> Vec<usize> {
    let text = ohne_testmodule(text);
    let zeilen: Vec<&str> = text.lines().collect();
    // A statement ends at a line with `;`, `{` or `}` at the end (comment lines do not count).
    let ende = |j: usize| {
        let code = zeilen[j]
            .split(" // ")
            .next()
            .unwrap_or_default()
            .trim_end();
        !ist_kommentar(zeilen[j]) && code.ends_with([';', '{', '}'])
    };
    let woerter = zerlegen(&zeilen);
    let mut fehlt: Vec<usize> = (0..woerter.len())
        .filter(|&i| ist_tabellenzugriff(&woerter, i))
        .filter_map(|i| {
            let h = woerter[i].0;
            // From the line after the end of the previous statement (with the comment before it) up to its own end.
            let von = (0..h).rev().find(|&j| ende(j)).map_or(0, |j| j + 1);
            let bis = (h..zeilen.len()).find(|&j| ende(j)).unwrap_or(h);
            let anweisung = &zeilen[von..=bis];
            // `{wo}` is built by `filter_sql`, which inserts the scope.
            let gefiltert = anweisung.iter().filter(|z| !ist_kommentar(z)).any(|z| {
                z.contains(".contacts_sql(") || z.contains(".campaigns_sql(") || z.contains("{wo}")
            });
            (!gefiltert && !freigabe_benannt(&anweisung.join("\n"))).then_some(h + 1)
        })
        .collect();
    fehlt.dedup();
    fehlt
}

/// The queries on people, sends, subscriptions and deliveries: each takes its filter from the `Umfang` or carries
/// `// nl-frei: <Prüfung>` (the send is already checked, system run, public way).
#[test]
fn keine_abfrage_ohne_newsletter_filter() {
    let mut fehlt = vec![];
    for datei in alle_quellen() {
        let text = quelle(&datei);
        let zeilen: Vec<&str> = text.lines().collect();
        for n in abfragen_ohne_filter(&text) {
            fehlt.push(format!("{datei}:{n}: {}", zeilen[n - 1].trim()));
        }
    }
    assert!(
        fehlt.is_empty(),
        "Abfragen ohne Newsletter-Filter (Umfang) und ohne `// nl-frei: <Prüfung>`:\n{}",
        fehlt.join("\n")
    );
}

/// Proves that the rule can fail: every spelling of an unfiltered query is found.
#[test]
fn regel_findet_ungefilterte_abfragen() {
    let funktion =
        |rumpf: &str| format!("async fn f(st: &Store, umfang: &Scope) {{\n{rumpf}\n}}\n");
    let durchgerutscht: Vec<&str> = [
        (
            "Kleinschreibung",
            funktion("    sqlx::query(\"select email from contacts\").fetch_all(p).await;"),
        ),
        (
            "Zeilenumbruch",
            funktion("    sqlx::query(\n        \"SELECT email FROM \\\n         contacts\",\n    )\n    .fetch_all(p)\n    .await;"),
        ),
        (
            "Backticks",
            funktion("    sqlx::query(\"SELECT email FROM `contacts`\").fetch_all(p).await;"),
        ),
        (
            "Komma-Verbund",
            funktion("    sqlx::query(\"SELECT 1 FROM mandanten m, contacts c\").fetch_all(p).await;"),
        ),
        (
            "Abfrage hinter einem Testmodul",
            format!(
                "use x;\n#[cfg(test)]\nmod tests {{\n    fn a() {{}}\n}}\n{}",
                funktion("    sqlx::query(\"SELECT email FROM contacts\").fetch_all(p).await;")
            ),
        ),
        (
            "Wort Umfang ohne Filter",
            funktion("    // Umfang egal\n    sqlx::query(\"SELECT email FROM contacts\").bind(umfang_id).fetch_all(p).await;"),
        ),
        (
            "Freigabe ohne benannte Prüfung",
            funktion("    // nl-frei: ist schon geprüft\n    sqlx::query(\"SELECT email FROM contacts\").fetch_all(p).await;"),
        ),
        (
            "Freigabe der Abfrage davor",
            funktion("    // nl-frei: `versand_gate`\n    sqlx::query(\"SELECT 1 FROM campaigns\").fetch_all(p).await;\n    let x = 1;\n    sqlx::query(\"SELECT email FROM contacts\").fetch_all(p).await;"),
        ),
        (
            "Abfrage ohne sqlx::query nach einer gefilterten",
            funktion("    sqlx::query(q).bind(umfang.contacts_sql(\"c\")).fetch_all(p).await;\n    let q = \"SELECT email FROM contacts\";"),
        ),
    ]
    .into_iter()
    .filter(|(_, text)| abfragen_ohne_filter(text).is_empty())
    .map(|(name, _)| name)
    .collect();
    assert!(
        durchgerutscht.is_empty(),
        "nicht gefunden: {durchgerutscht:?}"
    );

    for gut in [
        funktion("    let q = format!(\"SELECT email FROM contacts c WHERE {}\", umfang.contacts_sql(\"c\"));"),
        funktion("    // nl-frei: `versand_gate` hat den Versand geprüft\n    sqlx::query(\"SELECT 1 FROM campaigns\").fetch_all(p).await;"),
        funktion("    // nl-frei: Systemlauf, keine Person\n    sqlx::query(\"SELECT 1 FROM deliveries\").fetch_all(p).await;"),
        funktion("    // nl-frei: Kundenrecht `mailserver.verwalten`\n    let n = sqlx::query(\n        \"SELECT 1 FROM campaigns\",\n    )\n    .fetch_all(p)\n    .await;"),
        "// SELECT email FROM contacts\n#[cfg(test)]\nmod tests {\n    const Q: &str = \"SELECT 1 FROM abos\";\n}\n".to_string(),
    ] {
        assert_eq!(abfragen_ohne_filter(&gut), Vec::<usize>::new(), "{gut}");
    }
}

/// The body of a tool (everything after the signature) passes the scope on to a check or query.
/// The signature does not count: `umfang: &Scope` is always there.
fn rumpf_reicht_umfang_weiter(werkzeug: &str) -> bool {
    let (_, rumpf) = werkzeug.split_once("{\n").unwrap_or(("", ""));
    rumpf.contains("umfang")
}

/// Proves that the check can fail: a tool with the scope in the signature but without passing it on.
#[test]
fn werkzeug_ohne_weitergabe_des_umfangs_faellt_durch() {
    let kaputt = "async fn bericht(&self, a: &Value, umfang: &Scope) -> Ergebnis {\n        let id = nummer(a, \"id\")?;\n        self.store.report(id).await\n    }";
    assert!(!rumpf_reicht_umfang_weiter(kaputt));
    let gut = "async fn bericht(&self, a: &Value, umfang: &Scope) -> Ergebnis {\n        self.versand_pruefen(id, a, umfang).await?;\n    }";
    assert!(rumpf_reicht_umfang_weiter(gut));
}

/// Every route with a newsletter right and every tool of the assistant asks the `Umfang`.
#[test]
fn jede_route_und_jedes_werkzeug_nutzt_den_umfang() {
    let text: String = alle_quellen()
        .iter()
        .filter(|d| *d == "verwaltung.rs" || d.starts_with("verwaltung/"))
        .map(|d| ohne_testmodule(&quelle(d)))
        .collect::<Vec<_>>()
        .join("\n");
    let teile: Vec<&str> = text.split("\nasync fn ").skip(1).collect();
    let mut ohne = vec![];
    let mut geprueft = 0;
    for t in teile {
        let name = t.split('(').next().unwrap_or_default();
        let rumpf = t.split("\n}\n").next().unwrap_or(t);
        let recht = NEWSLETTER_RIGHTS
            .iter()
            .find(|r| rumpf.contains(&format!("Some(\"{r}\")")));
        if recht.is_none() {
            continue;
        }
        geprueft += 1;
        if !(rumpf.contains("scope(")
            || rumpf.contains("filter_sql(")
            || rumpf.contains("_gate(")
            || rumpf.contains("ziel_pruefen(")
            || freigabe_benannt(rumpf))
        {
            ohne.push(name.to_string());
        }
    }
    assert!(
        geprueft >= 15,
        "nur {geprueft} Routen mit Newsletter-Recht gefunden"
    );
    assert!(
        ohne.is_empty(),
        "Routen mit Newsletter-Recht ohne Umfang: {ohne:?}"
    );

    let mcp = quelle("mcp.rs");
    for name in [
        "entwurf",
        "test_mail",
        "freigeben",
        "steuern",
        "bericht",
        "liste",
        "import",
    ] {
        let (_, rest) = mcp
            .split_once(&format!("async fn {name}("))
            .unwrap_or_else(|| panic!("{name}"));
        let werkzeug = rest.split("\n    async fn ").next().unwrap_or(rest);
        let (kopf, _) = werkzeug.split_once("{\n").expect("Rumpf");
        assert!(
            kopf.contains("Scope"),
            "Werkzeug {name} bekommt keinen Umfang"
        );
        assert!(
            rumpf_reicht_umfang_weiter(werkzeug),
            "Werkzeug {name} nutzt den Umfang nicht"
        );
    }
}

#[test]
fn umfang_filter_ist_sql() {
    assert_eq!(Scope::All.contacts_sql("c"), "TRUE");
    assert_eq!(Scope::Only(BTreeSet::new()).campaigns_sql("k"), "FALSE");
    assert!(
        Scope::Only(BTreeSet::from([3, 5]))
            .campaigns_sql("k")
            .contains("IN (3, 5)")
    );
    assert!(
        Scope::Only(BTreeSet::from([3]))
            .contacts_sql("c")
            .contains("nl_a.newsletter_id IN (3)")
    );
}

/// A right without a page says where to change the thing and what that needs: both names of a list are changed in the
/// chat; the name of the newsletter itself is changed on the page "Newsletter".
#[test]
fn newsletter_rights_name_the_chat_only_where_there_is_no_page() {
    for right in ["newsletter.verwalten", "newsletter.bearbeiten"] {
        let label = benutzer::recht_name(right);
        assert!(
            label.contains("im Chat") && label.contains("Chat-Recht"),
            "{label}"
        );
    }
}

// ------------------------------------------------------------------------- Limits for granting and removing

/// Rights per role of the limit matrix.
fn limit_roles() -> Vec<(&'static str, Vec<&'static str>)> {
    vec![
        ("Full", RECHTE.iter().map(|(r, _)| *r).collect()),
        (
            "Lead",
            vec![
                "benutzer.verwalten",
                "gruppen.verwalten",
                "kontakte.lesen",
                "versand.lesen",
            ],
        ),
        (
            "LeadLess",
            vec!["benutzer.verwalten", "gruppen.verwalten", "kontakte.lesen"],
        ),
        ("ReadContacts", vec!["kontakte.lesen"]),
        ("ReadDrafts", vec!["versand.lesen"]),
        ("Settings", vec!["einstellungen.lesen"]),
    ]
}

/// Which roles an actor with a role may hand out, change and take away (written out, not computed).
const LIMITS: &[(&str, &[&str])] = &[
    (
        "Full",
        &[
            "Full",
            "Lead",
            "LeadLess",
            "ReadContacts",
            "ReadDrafts",
            "Settings",
        ],
    ),
    ("Lead", &["Lead", "LeadLess", "ReadContacts", "ReadDrafts"]),
    ("LeadLess", &["LeadLess", "ReadContacts"]),
];

type LimitRow = (u64, Vec<&'static str>);

struct Limits {
    e: Env,
    /// name → (id, rights)
    groups: BTreeMap<&'static str, LimitRow>,
    actors: Vec<(&'static str, Wer, &'static [&'static str])>,
}

async fn limits() -> Limits {
    let e = Env::neu().await;
    let mut groups = BTreeMap::new();
    for (name, rights) in limit_roles() {
        e.role(name, &rights).await;
        let id: u64 = sqlx::query_scalar("SELECT id FROM roles WHERE name = ?")
            .bind(name)
            .fetch_one(e.st.pool())
            .await
            .unwrap();
        groups.insert(name, (id, rights));
    }
    let mut actors = vec![];
    for (group, may) in LIMITS {
        let w = e
            .person(
                &format!("actor-{}@example.test", group.to_lowercase()),
                &[group],
            )
            .await;
        actors.push((*group, w, *may));
    }
    Limits { e, groups, actors }
}

impl Env {
    async fn groups_of(&self, id: u64) -> Vec<String> {
        sqlx::query_scalar(
            "SELECT r.name FROM access_grants a JOIN roles r ON r.id = a.role_id \
             WHERE a.user_id = ? ORDER BY r.name",
        )
        .bind(id)
        .fetch_all(self.st.pool())
        .await
        .unwrap()
    }

    async fn is_disabled(&self, id: u64) -> bool {
        sqlx::query_scalar::<_, i64>("SELECT disabled_at IS NOT NULL FROM users WHERE id = ?")
            .bind(id)
            .fetch_one(self.st.pool())
            .await
            .unwrap()
            != 0
    }
}

fn expected(allowed: bool) -> StatusCode {
    soll(allowed, StatusCode::FORBIDDEN)
}

#[tokio::test]
async fn matrix_nobody_grants_or_changes_more_than_they_may() {
    let l = limits().await;
    let e = &l.e;
    let mut n = 0;
    for (actor, who, may) in &l.actors {
        for (name, (gid, rights)) in &l.groups {
            let allowed = may.contains(name);
            let label = format!("{actor} -> {name}");
            n += 1;
            // Invite with this group.
            let r = e
                .post(
                    who,
                    "/admin/api/users",
                    json!({"email": format!("new{n}@example.test"), "name": "New", "roles": [name]}),
                )
                .await;
            assert_eq!(r.status, expected(allowed), "invite {label}: {}", r.body);
            // Give the group to a person with less, then to the actor themself.
            let target = e
                .person(&format!("target{n}@example.test"), &["ReadContacts"])
                .await;
            let url = format!("/admin/api/users/{}/roles", target.id);
            let r = e.post(who, &url, json!({"roles": [name]})).await;
            assert_eq!(r.status, expected(allowed), "give {label}: {}", r.body);
            if !allowed {
                assert_eq!(e.groups_of(target.id).await, ["ReadContacts"], "{label}");
                let url = format!("/admin/api/users/{}/roles", who.id);
                let r = e.post(who, &url, json!({"roles": [actor, name]})).await;
                assert_eq!(r.status, StatusCode::FORBIDDEN, "self {label}: {}", r.body);
                assert_eq!(e.groups_of(who.id).await, [*actor], "{label}");
            }
            // Touch a person who holds this group: change, lock, unlock, new link, remove.
            let holder = e.person(&format!("holder{n}@example.test"), &[name]).await;
            let base = format!("/admin/api/users/{}", holder.id);
            let r = e
                .post(
                    who,
                    &format!("{base}/roles"),
                    json!({"roles": ["ReadContacts"]}),
                )
                .await;
            assert_eq!(r.status, expected(allowed), "take {label}: {}", r.body);
            let holder = e.person(&format!("other{n}@example.test"), &[name]).await;
            let base = format!("/admin/api/users/{}", holder.id);
            let r = e.post(who, &format!("{base}/link"), json!({})).await;
            assert_eq!(r.status, expected(allowed), "link {label}: {}", r.body);
            let r = e.post(who, &format!("{base}/block"), json!({})).await;
            assert_eq!(r.status, expected(allowed), "lock {label}: {}", r.body);
            assert_eq!(e.is_disabled(holder.id).await, allowed, "{label}");
            // A locked person keeps their rights: unlocking them needs the same.
            if !allowed {
                benutzer::sperren(&e.st, holder.id, None, Utc::now())
                    .await
                    .unwrap();
            }
            let r = e.post(who, &format!("{base}/unblock"), json!({})).await;
            assert_eq!(r.status, expected(allowed), "unlock {label}: {}", r.body);
            if !allowed {
                benutzer::entsperren(&e.st, holder.id, None, Utc::now())
                    .await
                    .unwrap();
            }
            let r = e.post(who, &format!("{base}/remove"), json!({})).await;
            assert_eq!(r.status, expected(allowed), "remove {label}: {}", r.body);
            // The only customer: removing locks the access, the assignment stays for unlocking.
            assert_eq!(e.is_disabled(holder.id).await, allowed, "remove {label}");

            // A new role with these rights, and editing the existing one.
            let r = e
                .post(
                    who,
                    "/admin/api/roles",
                    json!({"name": format!("Copy{n}"), "rights": rights}),
                )
                .await;
            assert_eq!(r.status, expected(allowed), "create {label}: {}", r.body);
            let r = e
                .post(
                    who,
                    &format!("/admin/api/roles/{gid}/rights"),
                    json!({"rights": rights}),
                )
                .await;
            assert_eq!(r.status, expected(allowed), "edit {label}: {}", r.body);
        }
    }
}

#[tokio::test]
async fn editing_a_role_cannot_widen_it_beyond_the_actor() {
    let l = limits().await;
    let e = &l.e;
    let (_, lead_less, _) = &l.actors[2];
    let url = format!("/admin/api/roles/{}/rights", l.groups["ReadContacts"].0);
    for body in [
        json!({"rights": ["kontakte.lesen", "kontakte.export"]}),
        json!({"rights": ["kontakte.lesen", "versand.lesen"]}),
    ] {
        let r = e.post(lead_less, &url, body.clone()).await;
        assert_eq!(r.status, StatusCode::FORBIDDEN, "{body}: {}", r.body);
    }
    let role = benutzer::roles(&e.st)
        .await
        .unwrap()
        .into_iter()
        .find(|r| r.name == "ReadContacts")
        .unwrap();
    assert_eq!(role.rights, ["kontakte.lesen"]);
}

#[tokio::test]
async fn removing_is_its_own_action_and_keeps_other_customers() {
    let l = limits().await;
    let e = &l.e;
    let (_, lead, _) = &l.actors[1];
    let target = e.person("away@example.test", &["ReadContacts"]).await;
    let base = format!("/admin/api/users/{}", target.id);
    // Saving no group is no hidden way of removing.
    let r = e
        .post(lead, &format!("{base}/roles"), json!({"roles": []}))
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{}", r.body);
    let r = e
        .post(
            lead,
            "/admin/api/users",
            json!({"email": "none@example.test", "name": "N", "roles": []}),
        )
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{}", r.body);
    // Nobody removes themself.
    let r = e
        .post(
            lead,
            &format!("/admin/api/users/{}/remove", lead.id),
            json!({}),
        )
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{}", r.body);
    // Without the right to manage people: nothing.
    let r = e.post(&target, &format!("{base}/remove"), json!({})).await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "{}", r.body);
    // Member of a second customer: only the membership here ends, and the answer does not tell.
    let other =
        sqlx::query("INSERT INTO mandanten (name, kennung) VALUES ('Zweitkunde', 'zweitkunde')")
            .execute(e.st.pool())
            .await
            .unwrap()
            .last_insert_id();
    sqlx::query("INSERT INTO mandant_mitglieder (mandant_id, user_id) VALUES (?, ?)")
        .bind(other)
        .bind(target.id)
        .execute(e.st.pool())
        .await
        .unwrap();
    let r = e.post(lead, &format!("{base}/remove"), json!({})).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    assert_eq!(r.json(), json!({"ergebnis": "entfernt"}));
    assert!(!e.is_disabled(target.id).await);
    assert!(e.groups_of(target.id).await.is_empty());
    let left: Vec<u64> =
        sqlx::query_scalar("SELECT mandant_id FROM mandant_mitglieder WHERE user_id = ?")
            .bind(target.id)
            .fetch_all(e.st.pool())
            .await
            .unwrap();
    assert_eq!(left, [other]);
    // Gone here, so there is nothing left to remove.
    let r = e.post(lead, &format!("{base}/remove"), json!({})).await;
    assert_eq!(r.status, StatusCode::NOT_FOUND, "{}", r.body);
    // Only customer: the access is locked with the same answer.
    let alone = e.person("alone@example.test", &["ReadContacts"]).await;
    let r = e
        .post(
            lead,
            &format!("/admin/api/users/{}/remove", alone.id),
            json!({}),
        )
        .await;
    assert_eq!(r.json(), json!({"ergebnis": "entfernt"}), "{}", r.body);
    assert!(e.is_disabled(alone.id).await);
    // The list tells "removed" from "locked"; only a removed person has nothing left to remove.
    let state = async |id: u64| {
        let v = e.get(lead, "/admin/api/users").await.json();
        let all = v["benutzer"].as_array().unwrap();
        let b = all.iter().find(|b| b["id"] == id).unwrap();
        (b["removed"].clone(), b["removable"].clone())
    };
    assert_eq!(state(alone.id).await, (json!(true), json!(false)));
    // Inviting the address again names the state and the way back, not "already has access".
    let invite = async |email: &str| {
        let r = e
            .post(
                lead,
                "/admin/api/users",
                json!({"email": email, "name": "Again", "roles": ["ReadContacts"]}),
            )
            .await;
        assert_eq!(r.status, StatusCode::CONFLICT, "{}", r.body);
        r.body
    };
    let again = invite("alone@example.test").await;
    assert!(
        again.contains("wurde entfernt") && again.contains("„Entsperren“"),
        "{again}"
    );
    let paused = e.person("paused@example.test", &["ReadContacts"]).await;
    let base = format!("/admin/api/users/{}", paused.id);
    let r = e.post(lead, &format!("{base}/block"), json!({})).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    assert_eq!(state(paused.id).await, (json!(false), json!(true)));
    let r = e.post(lead, &format!("{base}/remove"), json!({})).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    assert_eq!(state(paused.id).await, (json!(true), json!(false)));
    // Unlocking and locking again is a lock, not a removal.
    for action in ["unblock", "block"] {
        let r = e.post(lead, &format!("{base}/{action}"), json!({})).await;
        assert_eq!(r.status, StatusCode::OK, "{action}: {}", r.body);
    }
    assert_eq!(state(paused.id).await, (json!(false), json!(true)));
    let again = invite("paused@example.test").await;
    assert!(
        again.contains("ist gesperrt") && again.contains("„Entsperren“"),
        "{again}"
    );
}

#[tokio::test]
async fn lists_say_what_the_person_may_change() {
    let l = limits().await;
    let e = &l.e;
    let (_, lead_less, _) = &l.actors[2];
    let v = e.get(lead_less, "/admin/api/users").await.json();
    // Every group that cannot be handed out says why; the others are not listed.
    let locked = v["locked_roles"].as_object().unwrap();
    assert!(
        !locked.contains_key("LeadLess") && !locked.contains_key("ReadContacts"),
        "{v}"
    );
    let admins = locked["Verwaltung"].as_str().unwrap();
    assert!(
        admins.starts_with("Nicht änderbar, weil ") && admins.contains("weitere"),
        "{admins}"
    );
    for b in v["benutzer"].as_array().unwrap() {
        let own = b["email"] == "actor-leadless@example.test";
        assert_eq!(b["changeable"], own, "{b}");
        assert_eq!(b["removable"], false, "{b}");
    }
    let v = e.get(lead_less, "/admin/api/roles").await.json();
    for g in v["roles"].as_array().unwrap() {
        let may = g["name"] == "LeadLess" || g["name"] == "ReadContacts";
        assert_eq!(g["changeable"], may, "{g}");
        assert_eq!(g["locked_reason"].is_string(), !may, "{g}");
    }
    let own: Vec<&str> = v["own_rights"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(Value::as_str)
        .collect();
    assert_eq!(
        own,
        ["benutzer.verwalten", "gruppen.verwalten", "kontakte.lesen"],
        "{v}"
    );
}

// ---------------------------------------------------------------- Chat never more than the administration

/// Every tool and the right the same action needs in the administration (`None`: only lists the choices).
const CHAT_RIGHTS: &[(&str, &str, Option<&str>)] = &[
    (
        "send_reschedule",
        "assistent.versenden",
        Some("versand.freigeben"),
    ),
    (
        "send_cancel",
        "assistent.versenden",
        Some("versand.freigeben"),
    ),
    ("bericht", "assistent.lesen", Some("versand.lesen")),
    ("campaign_list", "assistent.lesen", Some("versand.lesen")),
    ("newsletters", "assistent.lesen", None),
    ("check_draft", "assistent.lesen", Some("versand.lesen")),
    ("draft_versions", "assistent.lesen", Some("versand.lesen")),
    (
        "draft_version_restore",
        "assistent.versenden",
        Some("versand.bearbeiten"),
    ),
    // Only who manages all customers; checked by the superadmin gate (`tests/assign.rs`).
    ("people", "assistent.lesen", None),
    ("person_newsletters", "assistent.versenden", None),
    ("person", "assistent.lesen", None),
    ("person_edit", "assistent.versenden", None),
    ("person_access", "assistent.versenden", None),
    ("person_create", "assistent.versenden", None),
    ("assign_to_newsletter", "assistent.versenden", None),
    ("tags", "assistent.lesen", Some("kontakte.lesen")),
    ("interessenten", "assistent.lesen", Some("kontakte.lesen")),
    ("optin_ways", "assistent.lesen", Some("kontakte.lesen")),
    (
        "newsletter_link_check",
        "assistent.lesen",
        Some("einstellungen.lesen"),
    ),
    (
        "entwurf_speichern",
        "assistent.versenden",
        Some("versand.bearbeiten"),
    ),
    (
        "test_mail_senden",
        "assistent.versenden",
        Some("versand.bearbeiten"),
    ),
    (
        "freigeben",
        "assistent.versenden",
        Some("versand.freigeben"),
    ),
    ("anhalten", "assistent.versenden", Some("versand.freigeben")),
    (
        "send_unreached",
        "assistent.versenden",
        Some("versand.freigeben"),
    ),
    (
        "fortsetzen",
        "assistent.versenden",
        Some("versand.freigeben"),
    ),
    (
        "import_mailchimp",
        "assistent.versenden",
        Some("import.ausfuehren"),
    ),
    (
        "foto_uebernehmen",
        "assistent.versenden",
        Some("versand.bearbeiten"),
    ),
    // Name; identifier and confirmation mail need `newsletter.verwalten` (`matrix_newsletter_aendern_…`).
    ("newsletter_aendern", "assistent.versenden", None),
    (
        "tag_setzen",
        "assistent.versenden",
        Some("kontakte.aendern"),
    ),
    (
        "tag_speichern",
        "assistent.versenden",
        Some("newsletter.verwalten"),
    ),
    (
        "tag_loeschen",
        "assistent.versenden",
        Some("newsletter.verwalten"),
    ),
    (
        "optin_way_save",
        "assistent.versenden",
        Some("newsletter.verwalten"),
    ),
    (
        "optin_way_delete",
        "assistent.versenden",
        Some("newsletter.verwalten"),
    ),
    (
        "optin_way_test",
        "assistent.versenden",
        Some("newsletter.verwalten"),
    ),
    (
        "optin_way_publish",
        "assistent.versenden",
        Some("newsletter.verwalten"),
    ),
    ("form_template", "assistent.lesen", Some("kontakte.lesen")),
    (
        "form_template_save",
        "assistent.versenden",
        Some("forms.edit_html"),
    ),
    (
        "form_template_discard",
        "assistent.versenden",
        Some("forms.edit_html"),
    ),
    (
        "form_template_publish",
        "assistent.versenden",
        Some("forms.edit_html"),
    ),
    (
        "form_template_restore",
        "assistent.versenden",
        Some("forms.edit_html"),
    ),
    (
        "form_template_use_newsletter",
        "assistent.versenden",
        Some("forms.edit_html"),
    ),
    (
        "form_template_look",
        "assistent.versenden",
        Some("forms.edit_html"),
    ),
    (
        "form_template_preview_link",
        "assistent.versenden",
        Some("kontakte.lesen"),
    ),
    ("contacts", "assistent.lesen", Some("kontakte.lesen")),
    ("overview", "assistent.lesen", Some("kontakte.lesen")),
    (
        "overview_layout",
        "assistent.versenden",
        Some("kontakte.lesen"),
    ),
    ("contact", "assistent.lesen", Some("kontakte.lesen")),
    (
        "contact_note_save",
        "assistent.versenden",
        Some("kontakte.aendern"),
    ),
    ("groups", "assistent.lesen", Some("kontakte.lesen")),
    (
        "group_save",
        "assistent.versenden",
        Some("kontakte.aendern"),
    ),
    (
        "group_members",
        "assistent.versenden",
        Some("kontakte.aendern"),
    ),
    (
        "group_delete",
        "assistent.versenden",
        Some("kontakte.aendern"),
    ),
    (
        "optin_way_link_address",
        "assistent.versenden",
        Some("kunde.verwalten"),
    ),
    (
        "link_address_set",
        "assistent.versenden",
        Some("kunde.verwalten"),
    ),
    (
        "mail_servers",
        "assistent.lesen",
        Some("mailserver.verwalten"),
    ),
    (
        "mail_server_check",
        "assistent.lesen",
        Some("mailserver.verwalten"),
    ),
    ("senders", "assistent.lesen", Some("mailserver.verwalten")),
    ("domains", "assistent.lesen", Some("mailserver.verwalten")),
    (
        "domain_check",
        "assistent.versenden",
        Some("mailserver.verwalten"),
    ),
    (
        "domain_add",
        "assistent.versenden",
        Some("mailserver.verwalten"),
    ),
    (
        "domain_remove",
        "assistent.versenden",
        Some("mailserver.verwalten"),
    ),
    (
        "sender_dns",
        "assistent.versenden",
        Some("mailserver.verwalten"),
    ),
    (
        "sender_test",
        "assistent.versenden",
        Some("mailserver.verwalten"),
    ),
    (
        "sender_signature_check",
        "assistent.versenden",
        Some("mailserver.verwalten"),
    ),
    (
        "sender_assign",
        "assistent.versenden",
        Some("mailserver.verwalten"),
    ),
    (
        "mail_server_test",
        "assistent.versenden",
        Some("mailserver.verwalten"),
    ),
    ("audit_log", "assistent.lesen", Some("benutzer.verwalten")),
    // Mail servers belong to the installation: only the operator manages them, superadmin gate (`tests/mandanten.rs`).
    ("mail_server_save", "assistent.versenden", None),
    ("mail_server_delete", "assistent.versenden", None),
    ("sender_save", "assistent.versenden", None),
    ("sender_default", "assistent.versenden", None),
    ("sender_delete", "assistent.versenden", None),
    // Only who manages all customers; checked by the superadmin gate.
    // Look of the administration: the installation's, checked by the superadmin gate.
    ("admin_appearance", "assistent.lesen", None),
    ("admin_appearance_save", "assistent.versenden", None),
    ("newsletter_rename", "assistent.versenden", None),
    ("newsletter_address_set", "assistent.versenden", None),
    ("newsletter_groups", "assistent.lesen", None),
    ("newsletter_group_save", "assistent.versenden", None),
    ("newsletter_group_assign", "assistent.versenden", None),
    ("newsletter_group_delete", "assistent.versenden", None),
    // Only who manages all newsletters (`superadmin_gate`); the right of the chat is only the entrance.
    ("newsletter_create", "assistent.versenden", None),
    ("newsletter_archive", "assistent.versenden", None),
    ("newsletter_restore", "assistent.versenden", None),
    ("newsletter_delete", "assistent.versenden", None),
    ("newsletter_consent_proofs", "assistent.lesen", None),
    (
        "newsletter_settings",
        "assistent.lesen",
        Some("einstellungen.lesen"),
    ),
    (
        "newsletter_settings_save",
        "assistent.versenden",
        Some("kunde.verwalten"),
    ),
    (
        "signup_protection",
        "assistent.lesen",
        Some("einstellungen.lesen"),
    ),
    (
        "signup_protection_rejections",
        "assistent.lesen",
        Some("einstellungen.lesen"),
    ),
    (
        "status_line_save",
        "assistent.versenden",
        Some("kunde.verwalten"),
    ),
    (
        "signup_protection_save",
        "assistent.versenden",
        Some("kunde.verwalten"),
    ),
    ("roles", "assistent.lesen", Some("gruppen.verwalten")),
    (
        "role_save",
        "assistent.versenden",
        Some("gruppen.verwalten"),
    ),
    (
        "role_delete",
        "assistent.versenden",
        Some("gruppen.verwalten"),
    ),
    (
        "draft_copy",
        "assistent.versenden",
        Some("versand.bearbeiten"),
    ),
    (
        "reader_messages",
        "assistent.lesen",
        Some("newsletter.verwalten"),
    ),
    (
        "reader_message_save",
        "assistent.versenden",
        Some("newsletter.verwalten"),
    ),
    (
        "signup_mails",
        "assistent.lesen",
        Some("newsletter.verwalten"),
    ),
    (
        "signup_mail_read",
        "assistent.lesen",
        Some("newsletter.verwalten"),
    ),
    (
        "signup_mail_save",
        "assistent.versenden",
        Some("newsletter.verwalten"),
    ),
    (
        "signup_mail_test",
        "assistent.versenden",
        Some("newsletter.verwalten"),
    ),
    (
        "signup_mail_publish",
        "assistent.versenden",
        Some("newsletter.verwalten"),
    ),
    (
        "signup_mail_reset",
        "assistent.versenden",
        Some("newsletter.verwalten"),
    ),
    (
        "signup_mail_restore",
        "assistent.versenden",
        Some("newsletter.verwalten"),
    ),
    (
        "signup_mail_welcome",
        "assistent.versenden",
        Some("newsletter.verwalten"),
    ),
    (
        "draft_text_replace",
        "assistent.versenden",
        Some("versand.bearbeiten"),
    ),
    ("media_list", "assistent.lesen", Some("versand.lesen")),
    ("media_get", "assistent.lesen", Some("versand.lesen")),
    (
        "media_upload",
        "assistent.versenden",
        Some("versand.bearbeiten"),
    ),
    (
        "media_update",
        "assistent.versenden",
        Some("versand.bearbeiten"),
    ),
    (
        "media_replace",
        "assistent.versenden",
        Some("versand.bearbeiten"),
    ),
    (
        "media_restore_previous",
        "assistent.versenden",
        Some("versand.bearbeiten"),
    ),
    (
        "media_delete",
        "assistent.versenden",
        Some("versand.bearbeiten"),
    ),
    (
        "draft_convert_blocks",
        "assistent.versenden",
        Some("versand.bearbeiten"),
    ),
    (
        "draft_delete",
        "assistent.versenden",
        Some("versand.bearbeiten"),
    ),
    ("draft_read", "assistent.lesen", Some("versand.lesen")),
    ("template_list", "assistent.lesen", Some("versand.lesen")),
    (
        "template_save",
        "assistent.versenden",
        Some("versand.bearbeiten"),
    ),
    (
        "template_rename",
        "assistent.versenden",
        Some("versand.bearbeiten"),
    ),
    (
        "template_delete",
        "assistent.versenden",
        Some("versand.bearbeiten"),
    ),
    (
        "draft_create_from_template",
        "assistent.versenden",
        Some("versand.bearbeiten"),
    ),
    (
        "contact_delete",
        "assistent.versenden",
        Some("kontakte.loeschen"),
    ),
    (
        "deletion_periods",
        "assistent.lesen",
        Some("kontakte.loeschen"),
    ),
    (
        "deletion_periods_save",
        "assistent.versenden",
        Some("kontakte.loeschen"),
    ),
    (
        "contact_resubscribe",
        "assistent.versenden",
        Some("kontakte.aendern"),
    ),
    (
        "contact_add",
        "assistent.versenden",
        Some("kontakte.anlegen"),
    ),
    (
        "contact_change_address",
        "assistent.versenden",
        Some("kontakte.aendern"),
    ),
    (
        "ai_assist",
        "assistent.versenden",
        Some("versand.bearbeiten"),
    ),
    (
        "saved_views_list",
        "assistent.lesen",
        Some("kontakte.lesen"),
    ),
    (
        "saved_view_create",
        "assistent.versenden",
        Some("kontakte.lesen"),
    ),
    (
        "saved_view_update",
        "assistent.versenden",
        Some("kontakte.lesen"),
    ),
    (
        "saved_view_delete",
        "assistent.versenden",
        Some("kontakte.lesen"),
    ),
];

#[tokio::test]
async fn matrix_every_tool_needs_the_right_of_the_administration() {
    const DENIED: &str = "Dafür fehlt dir das Recht.";
    let e = Env::neu().await;
    // The list of the test must cover every tool the assistant offers.
    let r = e
        .mcp
        .handle_fuer(r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#, None)
        .await
        .unwrap();
    let offered: BTreeSet<&str> = r["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["name"].as_str().unwrap())
        .collect();
    let listed: BTreeSet<&str> = CHAT_RIGHTS.iter().map(|(t, _, _)| *t).collect();
    assert_eq!(offered, listed);
    let all: Vec<&str> = RECHTE.iter().map(|(r, _)| *r).collect();
    // The first account set up at the server manages all customers: not one of the people under test.
    e.role("Operator", &all).await;
    e.person("operator@example.test", &["Operator"]).await;
    for (i, (tool, chat, ui)) in CHAT_RIGHTS.iter().enumerate() {
        let Some(ui) = ui else { continue };
        // Everything except the right of the administration: refused. Only chat and that right: through.
        for (label, rights, may) in [
            (
                "without",
                all.iter().filter(|r| *r != ui).copied().collect(),
                false,
            ),
            ("with", vec![*chat, *ui], true),
        ] {
            let (name, rights): (String, Vec<&str>) = (format!("{label}{i}"), rights);
            e.role(&name, &rights).await;
            let w = e.person(&format!("{name}@example.test"), &[&name]).await;
            let args = json!({"id": 999, "newsletter": e.n1});
            let (failed, text) = werkzeug(&e, &w, tool, args).await;
            assert_eq!(text == DENIED, !may, "{tool} {label} {ui}: {failed} {text}");
        }
    }
}

/// Whoever works for more than one newsletter has to say which one: every tool that works on a single newsletter
/// takes `newsletter`, as the refusal „Für welchen Newsletter?“ asks for it.
#[tokio::test]
async fn every_tool_of_a_newsletter_takes_newsletter() {
    /// Tools of the installation, of people and of roles: none of them works on one chosen newsletter.
    const WITHOUT_NEWSLETTER: &[&str] = &[
        "admin_appearance",
        "admin_appearance_save",
        "mail_server_delete",
        "mail_server_save",
        "newsletter_create",
        "newsletter_group_delete",
        "newsletter_group_save",
        "newsletter_groups",
        "newsletters",
        "people",
        "person",
        "person_access",
        "person_edit",
        "role_delete",
        "role_save",
        "roles",
        "sender_default",
        "sender_delete",
        "sender_save",
        "assign_to_newsletter",
    ];
    let e = Env::neu().await;
    let r = e
        .mcp
        .handle_fuer(r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#, None)
        .await
        .unwrap();
    let missing: Vec<&str> = r["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|t| t["inputSchema"]["properties"]["newsletter"].is_null())
        .map(|t| t["name"].as_str().unwrap())
        .filter(|name| !WITHOUT_NEWSLETTER.contains(name))
        .collect();
    assert_eq!(missing, Vec::<&str>::new());
}

#[test]
fn chat_right_to_write_promises_no_more_than_the_other_boxes() {
    assert_eq!(
        benutzer::recht_name("assistent.versenden"),
        "Im Chat arbeiten, soweit die anderen Häkchen es erlauben"
    );
}

/// Who may unsubscribe in the administration may do it through the assistant too, and nothing more.
#[tokio::test]
async fn assistant_unsubscribes_with_the_unsubscribe_right_alone() {
    let e = Env::neu().await;
    e.role(
        "Abmelden",
        &[
            "kontakte.lesen",
            "kontakte.abmelden",
            "assistent.lesen",
            "assistent.versenden",
        ],
    )
    .await;
    let p = e.person("ab@example.test", &["Abmelden"]).await;
    // `newsletter_tag` means the newsletter only where there is exactly one list.
    sqlx::query("DELETE FROM newsletters WHERE standard IS NULL OR standard <> 1")
        .execute(e.st.pool())
        .await
        .unwrap();
    let list: u64 = sqlx::query_scalar("SELECT id FROM newsletters WHERE standard = 1")
        .fetch_one(e.st.pool())
        .await
        .unwrap();
    let id = e.kontakt("eins@example.test", &[list]).await;
    let args = |extra: Value| {
        let mut a = json!({"newsletter_tag": true, "aktiv": false, "reason": "unwanted", "email": "eins@example.test"});
        a.as_object_mut()
            .unwrap()
            .extend(extra.as_object().unwrap().clone());
        a
    };
    // Removing all tags on the way, or marking it as a mistake, is more than unsubscribing.
    for more in [json!({"all": true}), json!({"reason": "wrong"})] {
        let (failed, text) = werkzeug(&e, &p, "tag_setzen", args(more)).await;
        assert!(failed && text.contains("Recht"), "{text}");
    }
    sqlx::query("UPDATE newsletters SET name = 'Praxisbrief' WHERE id = ?")
        .bind(list)
        .execute(e.st.pool())
        .await
        .unwrap();
    let (failed, text) = werkzeug(&e, &p, "tag_setzen", args(json!({}))).await;
    assert!(!failed, "{text}");
    assert_eq!(
        text,
        "eins@example.test wurde vom Newsletter „Praxisbrief“ abgemeldet und bekommt ihn nicht mehr."
    );
    let status: String = sqlx::query_scalar("SELECT status FROM contacts WHERE id = ?")
        .bind(id)
        .fetch_one(e.st.pool())
        .await
        .unwrap();
    assert_eq!(status, "unsubscribed");
}

/// Without a reason the assistant says what is missing, not that a right is missing; the rights stay as they are.
#[tokio::test]
async fn assistant_reports_a_missing_reason_and_keeps_the_rights() {
    const DENIED: &str = "Dafür fehlt dir das Recht.";
    let e = Env::neu().await;
    let chat = ["kontakte.lesen", "assistent.lesen", "assistent.versenden"];
    e.role("Abmelden", &[&chat[..], &["kontakte.abmelden"]].concat())
        .await;
    e.role("Nur Lesen", &chat).await;
    let may = e.person("ab@example.test", &["Abmelden"]).await;
    let may_not = e.person("lesen@example.test", &["Nur Lesen"]).await;
    sqlx::query("DELETE FROM newsletters WHERE standard IS NULL OR standard <> 1")
        .execute(e.st.pool())
        .await
        .unwrap();
    let list: u64 = sqlx::query_scalar("SELECT id FROM newsletters WHERE standard = 1")
        .fetch_one(e.st.pool())
        .await
        .unwrap();
    let id = e.kontakt("eins@example.test", &[list]).await;
    let args = json!({"newsletter_tag": true, "aktiv": false, "email": "eins@example.test"});

    let (failed, text) = werkzeug(&e, &may, "tag_setzen", args.clone()).await;
    assert!(failed && text.starts_with("Der Grund fehlt"), "{text}");
    // Whoever may neither unsubscribe nor change still learns nothing but that.
    let (failed, text) = werkzeug(&e, &may_not, "tag_setzen", args.clone()).await;
    assert!(failed && text == DENIED, "{text}");
    // Giving the reason „wrong“ still needs the right to change.
    let mut wrong = args;
    wrong["reason"] = json!("wrong");
    let (failed, text) = werkzeug(&e, &may, "tag_setzen", wrong).await;
    assert!(failed && text == DENIED, "{text}");
    let status: String = sqlx::query_scalar("SELECT status FROM contacts WHERE id = ?")
        .bind(id)
        .fetch_one(e.st.pool())
        .await
        .unwrap();
    assert_eq!(status, "subscribed");
}

/// A role save that is refused for its name leaves the rights as they were.
#[tokio::test]
async fn refused_role_save_changes_nothing() {
    let e = Env::neu().await;
    e.role("Alpha", &["kontakte.lesen"]).await;
    e.role("Beta", &["versand.lesen"]).await;
    e.role(
        "Chefs",
        &[
            "gruppen.verwalten",
            "kontakte.lesen",
            "kontakte.loeschen",
            "assistent.lesen",
            "assistent.versenden",
        ],
    )
    .await;
    let p = e.person("chef2@example.test", &["Chefs"]).await;
    sqlx::query("UPDATE users SET superadmin = 1 WHERE id = ?")
        .bind(p.id)
        .execute(e.st.pool())
        .await
        .unwrap();
    let mut args =
        json!({"role": "Alpha", "name": "Beta", "rights": ["kontakte.lesen", "kontakte.loeschen"]});
    let (_, question) = werkzeug(&e, &p, "role_save", args.clone()).await;
    let code = question
        .split("confirmation_code ")
        .nth(1)
        .and_then(|t| t.split_whitespace().next())
        .map(|t| {
            t.trim_matches(|c: char| !c.is_ascii_alphanumeric())
                .to_string()
        });
    args["confirmation_code"] = json!(code.unwrap_or_else(|| panic!("no code: {question}")));
    let (failed, text) = werkzeug(&e, &p, "role_save", args).await;
    assert!(failed, "{text}");
    let rights: Vec<String> = sqlx::query_scalar(
        "SELECT r.`right` FROM role_rights r JOIN roles o ON o.id = r.role_id WHERE o.name = 'Alpha' ORDER BY 1",
    )
    .fetch_all(e.st.pool())
    .await
    .unwrap();
    assert_eq!(rights, ["kontakte.lesen"]);
    // The question names the new name too, not only the rights.
    assert!(question.contains("Neuer Name: „Beta“"), "{question}");
}

/// Who manages people at one newsletter does so in the administration and in the assistant, with the same limits.
#[tokio::test]
async fn assistant_manages_people_of_the_own_newsletter_only() {
    let e = Env::neu().await;
    let n2 = second_newsletter(&e).await;
    let (first, _) = newsletter_name(&e, 1).await;
    let own_only = format!("Diesen Newsletter gibt es für dich nicht. Zur Wahl: {first}.");
    e.role(
        "Personenpflege",
        &[
            "benutzer.verwalten",
            "versand.lesen",
            "assistent.lesen",
            "assistent.versenden",
        ],
    )
    .await;
    e.role("Leser", &["versand.lesen"]).await;
    e.role("Kontaktpflege", &["kontakte.loeschen"]).await;
    let chief = e.person("chief@example.test", &["Leser"]).await;
    let manager = e.person("manager@example.test", &["Personenpflege"]).await;
    sqlx::query("UPDATE users SET superadmin = 1 WHERE id = ?")
        .bind(chief.id)
        .execute(e.st.pool())
        .await
        .unwrap();
    // Without an actor somebody who manages people also manages all newsletters; this person does not.
    sqlx::query("UPDATE users SET superadmin = 0 WHERE id = ?")
        .bind(manager.id)
        .execute(e.st.pool())
        .await
        .unwrap();
    let own = e.person("own@example.test", &["Leser"]).await;
    let reader = e.person("reader@example.test", &["Leser"]).await;
    e.person("stronger@example.test", &["Kontaktpflege"]).await;
    let other = e.st.fuer(n2);
    let (foreign, _) = benutzer::anlegen(
        &other,
        "foreign@example.test",
        "Beispielperson",
        &["Leser"],
        None,
        benutzer::link_ttl(),
        Utc::now(),
    )
    .await
    .unwrap();
    let both = e.person("both@example.test", &["Leser"]).await;
    sqlx::query("INSERT INTO mandant_mitglieder (user_id, mandant_id) VALUES (?, ?)")
        .bind(both.id)
        .bind(n2)
        .execute(e.st.pool())
        .await
        .unwrap();
    let state = async |id: u64| {
        let p = benutzer::benutzer(&e.st, id).await.unwrap();
        (p.name, p.email, p.gesperrt, p.superadmin)
    };
    let foreign_before = state(foreign).await;

    let (f, t) = werkzeug(&e, &manager, "people", json!({})).await;
    assert!(!f && t.contains("own@example.test"), "{t}");
    assert!(!t.contains("foreign@example.test"), "{t}");
    assert!(!t.contains("Verein Nord"), "{t}");
    let (f, t) = werkzeug(
        &e,
        &manager,
        "person",
        json!({"email": "both@example.test"}),
    )
    .await;
    assert!(!f && !t.contains("Verein Nord"), "{t}");

    // The filters of the list run over the own newsletter only.
    for args in [
        json!({"search": "example.test"}),
        json!({"roles": ["Leser"]}),
        json!({"states": ["active", "not_set_up"]}),
    ] {
        let (f, t) = werkzeug(&e, &manager, "people", args.clone()).await;
        assert!(!f && t.contains("own@example.test"), "{args}: {t}");
        assert!(!t.contains("foreign@example.test"), "{args}: {t}");
        assert!(!t.contains("Verein Nord"), "{args}: {t}");
    }

    // A person of another newsletter does not exist: the same answer as for an unknown address.
    let (_, unknown) = werkzeug(
        &e,
        &manager,
        "person",
        json!({"email": "nobody@example.test"}),
    )
    .await;
    for (tool, args) in [
        ("person", json!({})),
        ("person_edit", json!({"name": "Anders"})),
        ("person_edit", json!({"statistics_level": "simple"})),
        ("person_access", json!({"action": "lock"})),
        ("person_access", json!({"action": "send_setup_link"})),
        (
            "person_newsletters",
            json!({"action": "roles", "roles": []}),
        ),
        ("person_newsletters", json!({"action": "unlock"})),
    ] {
        let mut args = args;
        args["email"] = json!("foreign@example.test");
        let (f, t) = werkzeug(&e, &manager, tool, args).await;
        assert!(f && t == unknown, "{tool}: {t}");
    }
    for (tool, args) in [
        ("people", json!({})),
        ("person", json!({"email": "foreign@example.test"})),
        (
            "person_access",
            json!({"email": "foreign@example.test", "action": "lock"}),
        ),
        (
            "person_create",
            json!({"email": "new@example.test", "name": "Neu", "roles": ["Leser"], "send_invitation": false}),
        ),
        (
            "person_newsletters",
            json!({"email": "own@example.test", "action": "add", "roles": ["Leser"]}),
        ),
    ] {
        let mut args = args;
        args["newsletter"] = json!("Verein Nord");
        let (f, t) = werkzeug(&e, &manager, tool, args).await;
        assert!(f && t == own_only, "{tool} at the other newsletter: {t}");
    }
    assert_eq!(state(foreign).await, foreign_before);

    // Not more than in the administration: no newsletters or groups, no higher role, nothing for all newsletters.
    for (tool, args) in [
        (
            "person_newsletters",
            json!({"email": "own@example.test", "action": "add", "roles": []}),
        ),
        (
            "person_newsletters",
            json!({"email": "own@example.test", "action": "group_roles", "group": "x", "roles": []}),
        ),
        (
            "person_newsletters",
            json!({"email": "own@example.test", "action": "roles", "roles": ["Kontaktpflege"]}),
        ),
        (
            "person_create",
            json!({"email": "new@example.test", "name": "Neu", "roles": ["Kontaktpflege"], "send_invitation": false}),
        ),
        (
            "person_edit",
            json!({"email": "own@example.test", "manages_all": true}),
        ),
        (
            "person_edit",
            json!({"email": "both@example.test", "name": "Anders"}),
        ),
        (
            "person_edit",
            json!({"email": "both@example.test", "statistics_level": "simple"}),
        ),
        (
            "person_edit",
            json!({"email": "stronger@example.test", "statistics_level": "simple"}),
        ),
        (
            "person_access",
            json!({"email": "both@example.test", "action": "lock"}),
        ),
        (
            "person_access",
            json!({"email": "chief@example.test", "action": "lock"}),
        ),
        (
            "person_access",
            json!({"email": "stronger@example.test", "action": "lock"}),
        ),
        (
            "person_access",
            json!({"email": "stronger@example.test", "action": "sign_out_everywhere"}),
        ),
        (
            "person_access",
            json!({"email": "stronger@example.test", "action": "send_setup_link"}),
        ),
        (
            "person_access",
            json!({"email": "stronger@example.test", "action": "reset_access"}),
        ),
    ] {
        let (f, t) = werkzeug(&e, &manager, tool, args.clone()).await;
        assert!(f, "{tool} {args}: {t}");
    }
    // Nobody takes somebody of another newsletter over by creating them here.
    let (f, t) = werkzeug(
        &e,
        &manager,
        "person_create",
        json!({"email": "foreign@example.test", "name": "Neu", "roles": ["Leser"], "send_invitation": false}),
    )
    .await;
    assert!(f, "{t}");
    let theirs: Vec<u64> =
        sqlx::query_scalar("SELECT newsletter_id FROM newsletter_members WHERE user_id = ?")
            .bind(foreign)
            .fetch_all(e.st.pool())
            .await
            .unwrap();
    assert_eq!(theirs, [n2]);
    assert!(!state(own.id).await.3);
    assert!(!state(chief.id).await.2 && state(chief.id).await.3);
    assert!(!state(both.id).await.2);

    // Allowed, as in the administration.
    for (tool, args) in [
        (
            "person_create",
            json!({"email": "new@example.test", "name": "Neu", "roles": ["Leser"], "send_invitation": false}),
        ),
        (
            "person_edit",
            json!({"email": "own@example.test", "name": "Eigene Person"}),
        ),
        (
            "person_edit",
            json!({"email": "own@example.test", "statistics_level": "simple"}),
        ),
        (
            "person_access",
            json!({"email": "own@example.test", "action": "sign_out_everywhere"}),
        ),
        (
            "person_access",
            json!({"email": "own@example.test", "action": "lock"}),
        ),
        (
            "person_newsletters",
            json!({"email": "own@example.test", "action": "unlock"}),
        ),
        (
            "person_newsletters",
            json!({"email": "own@example.test", "action": "roles", "roles": ["Leser"]}),
        ),
        (
            "person_newsletters",
            json!({"email": "both@example.test", "action": "remove", "newsletter": "standard"}),
        ),
    ] {
        let (f, t) = werkzeug(&e, &manager, tool, args.clone()).await;
        assert!(!f, "{tool} {args}: {t}");
    }
    assert_eq!(state(own.id).await.0, "Eigene Person");
    let left: Vec<u64> =
        sqlx::query_scalar("SELECT newsletter_id FROM newsletter_members WHERE user_id = ?")
            .bind(both.id)
            .fetch_all(e.st.pool())
            .await
            .unwrap();
    assert_eq!(left, [n2]);

    // Without the right to manage people nothing of this is there.
    let (f, t) = werkzeug(&e, &reader, "people", json!({})).await;
    assert!(f && !t.contains("@example.test"), "{t}");
}

/// Removing somebody from their last newsletter blocks the access. Who manages people only there is asked first and
/// told afterwards, as in the administration.
#[tokio::test]
async fn assistant_blocks_on_the_last_newsletter_only_when_confirmed() {
    let e = Env::neu().await;
    let n2 = second_newsletter(&e).await;
    e.role(
        "Personenpflege",
        &["benutzer.verwalten", "versand.lesen", "assistent.versenden"],
    )
    .await;
    e.role("Leser", &["versand.lesen"]).await;
    e.role("Kontaktpflege", &["kontakte.loeschen"]).await;
    let manager = e.person("manager@example.test", &["Personenpflege"]).await;
    sqlx::query("UPDATE users SET superadmin = 0 WHERE id = ?")
        .bind(manager.id)
        .execute(e.st.pool())
        .await
        .unwrap();
    let own = e.person("own@example.test", &["Leser"]).await;
    let stronger = e.person("stronger@example.test", &["Kontaktpflege"]).await;
    let both = e.person("both@example.test", &["Leser"]).await;
    sqlx::query("INSERT INTO mandant_mitglieder (user_id, mandant_id) VALUES (?, ?)")
        .bind(both.id)
        .bind(n2)
        .execute(e.st.pool())
        .await
        .unwrap();
    let access = async |id: u64| -> (bool, bool, Vec<u64>) {
        let (blocked, removed) = sqlx::query_as(
            "SELECT disabled_at IS NOT NULL, removed_at IS NOT NULL FROM users WHERE id = ?",
        )
        .bind(id)
        .fetch_one(e.st.pool())
        .await
        .unwrap();
        let newsletters = sqlx::query_scalar(
            "SELECT newsletter_id FROM newsletter_members WHERE user_id = ? ORDER BY newsletter_id",
        )
        .bind(id)
        .fetch_all(e.st.pool())
        .await
        .unwrap();
        (blocked, removed, newsletters)
    };

    // Without the confirmation nothing happens, and the answer names the consequence. Only `true` confirms.
    for block in [json!(null), json!(false), json!("true")] {
        let args = json!({"email": "own@example.test", "action": "remove", "block": block});
        let (f, t) = werkzeug(&e, &manager, "person_newsletters", args).await;
        assert!(f, "{block}: {t}");
        for part in ["letzte Newsletter", "sperrt den Zugang", "block: true"] {
            assert!(t.contains(part), "{block}: {t}");
        }
        assert_eq!(access(own.id).await, (false, false, vec![1]), "{block}");
    }

    // Who may not be removed at all is refused for that reason, not asked for a confirmation.
    for (email, id) in [
        ("stronger@example.test", stronger.id),
        ("manager@example.test", manager.id),
    ] {
        let args = json!({"email": email, "action": "remove"});
        let (f, t) = werkzeug(&e, &manager, "person_newsletters", args).await;
        assert!(f && !t.contains("block: true"), "{email}: {t}");
        assert_eq!(access(id).await, (false, false, vec![1]), "{email}");
    }

    // Confirmed: blocked, and the answer says so.
    let args = json!({"email": "own@example.test", "action": "remove", "block": true});
    let (f, t) = werkzeug(&e, &manager, "person_newsletters", args).await;
    assert!(!f && t.contains("Der Zugang ist gesperrt"), "{t}");
    assert_eq!(access(own.id).await, (true, true, vec![1]));
    let args = json!({"email": "own@example.test", "action": "unlock"});
    let (f, t) = werkzeug(&e, &manager, "person_newsletters", args).await;
    assert!(!f, "{t}");
    assert_eq!(access(own.id).await, (false, false, vec![1]));

    // Somebody with another newsletter keeps the access: nothing to confirm, no word of a block.
    let args = json!({"email": "both@example.test", "action": "remove"});
    let (f, t) = werkzeug(&e, &manager, "person_newsletters", args).await;
    assert!(!f && !t.contains("gesperrt"), "{t}");
    assert_eq!(access(both.id).await, (false, false, vec![n2]));
}

/// Tags and contacts of another newsletter cannot be used to tag or to re-subscribe.
#[tokio::test]
async fn tagging_and_resubscribing_stay_inside_the_own_newsletter() {
    let e = Env::neu().await;
    let n2 = second_newsletter(&e).await;
    let list: u64 = sqlx::query_scalar("SELECT id FROM newsletters WHERE mandant_id = ?")
        .bind(n2)
        .fetch_one(e.st.pool())
        .await
        .unwrap();
    e.role(
        "Pflege",
        &[
            "kontakte.lesen",
            "kontakte.aendern",
            "kontakte.anlegen",
            "contacts.resubscribe_unconfirmed",
        ],
    )
    .await;
    let person = e.person("pflege@example.test", &["Pflege"]).await;
    let own = e.kontakt("own@example.test", &[e.n1]).await;
    let foreign = e.kontakt("foreign@example.test", &[list]).await;
    for sql in [
        "UPDATE contacts SET mandant_id = ? WHERE id = ?",
        "UPDATE abos SET status = 'unsubscribed' WHERE ? > 0 AND contact_id = ?",
    ] {
        sqlx::query(sql)
            .bind(n2)
            .bind(foreign)
            .execute(e.st.pool())
            .await
            .unwrap();
    }
    let tag = async |newsletter: u64, name: &str| -> u64 {
        let input = newsletter::tags::eingabe(name).expect("tag name");
        e.st.fuer(newsletter)
            .tag_anlegen(&input, None)
            .await
            .unwrap()
    };
    let own_tag = tag(1, "Eigenes Tag").await;
    let foreign_tag = tag(n2, "Fremdes Tag").await;
    let rows = async || -> Vec<(u64, String)> {
        sqlx::query_as(
            "SELECT newsletter_id, status FROM abos WHERE contact_id = ? ORDER BY newsletter_id",
        )
        .bind(foreign)
        .fetch_all(e.st.pool())
        .await
        .unwrap()
    };
    let tagged = async || -> i64 {
        sqlx::query_scalar("SELECT COUNT(*) FROM contact_tags WHERE contact_id = ? OR tag_id = ?")
            .bind(foreign)
            .bind(foreign_tag)
            .fetch_one(e.st.pool())
            .await
            .unwrap()
    };
    let before = rows().await;

    // A foreign id gets the very answer of an id that does not exist, and nothing of the other newsletter changes.
    const MISSING: u64 = 999_999;
    let answers = async |url: &str, contacts: Vec<u64>, target: Value| {
        let body = json!({"target": target, "confirmation": "none", "contacts": contacts});
        let r = e.post(&person, url, body).await;
        assert!(
            !r.body.contains("foreign@example.test") && !r.body.contains("Fremdes Tag"),
            "{url}: {}",
            r.body
        );
        assert_eq!(rows().await, before, "{url}: {}", r.body);
        assert_eq!(tagged().await, 0, "{url}: {}", r.body);
        (r.status, r.body)
    };
    let newsletter = || json!({"newsletter": true});
    let by_tag = |id: u64| json!({"tag_id": id});
    for url in [
        "/admin/api/tag-assignments/preview",
        "/admin/api/tag-assignments",
        "/admin/api/resubscribe/preview",
        "/admin/api/resubscribe",
    ] {
        for target in [newsletter(), by_tag(own_tag)] {
            assert_eq!(
                answers(url, vec![foreign], target.clone()).await,
                answers(url, vec![MISSING], target).await,
                "{url}"
            );
        }
        if url.contains("tag-assignments") {
            assert_eq!(
                answers(url, vec![own], by_tag(foreign_tag)).await,
                answers(url, vec![own], by_tag(MISSING)).await,
                "{url}"
            );
        }
    }
    // The same requests with own ids are accepted and count the address, so the above is about the foreign ids.
    for url in [
        "/admin/api/tag-assignments/preview",
        "/admin/api/resubscribe/preview",
    ] {
        let target = by_tag(own_tag);
        let (status, mine) = answers(url, vec![own, foreign], target.clone()).await;
        assert_eq!(status, StatusCode::OK, "{url}: {mine}");
        assert_ne!(
            mine,
            answers(url, vec![MISSING], target.clone()).await.1,
            "{url}"
        );
        assert_eq!(mine, answers(url, vec![own], target).await.1, "{url}");
    }
}

async fn second_newsletter(e: &Env) -> u64 {
    newsletter::customer::create(&e.st, "Verein Nord", None, Utc::now())
        .await
        .unwrap()
}

async fn newsletter_name(e: &Env, id: u64) -> (String, String) {
    let (name, key): (String, Option<String>) =
        sqlx::query_as("SELECT name, kennung FROM mandanten WHERE id = ?")
            .bind(id)
            .fetch_one(e.st.pool())
            .await
            .unwrap();
    (name, key.unwrap_or_default())
}
