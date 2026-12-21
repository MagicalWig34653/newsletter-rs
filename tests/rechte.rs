//! Rechte je Newsletter (Konzept Mehrfach-Newsletter, Abschnitt 5, Stufe E) gegen eine echte MariaDB, Mails im
//! Speicher: Matrix aus Rechten × Newsletter × Personen für Verwaltung (HTTP) und Assistent (MCP), dazu ein
//! Quelltext-Test, der jede Abfrage ohne Newsletter-Filter findet. Nur erfundene Daten (`example.test`).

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
use newsletter::proxy::TrustedProxies;
use newsletter::rechte::{NEWSLETTER_RECHTE, Umfang};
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

/// Eine angemeldete Person.
#[derive(Clone)]
struct Wer {
    id: u64,
    token: String,
    csrf: String,
}

struct Env {
    app: Router,
    st: Store,
    mail: Arc<MemMailer>,
    mcp: Arc<newsletter::mcp::Server>,
    /// Newsletter 1 (Standard) und Newsletter 2.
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
            ..options(&st, mail.clone(), PUBLIC, installation)
        };
        let mcp = o.mcp.clone();
        let app = router(o);
        let n1: u64 = sqlx::query_scalar("SELECT id FROM newsletters WHERE standard = 1")
            .fetch_one(st.pool())
            .await
            .unwrap();
        // Newsletter 2: in Stufe E legt ihn nur der Test an (die Seite „Newsletter“ kommt mit Stufe D).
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
            mail,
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

    /// Gruppe mit allen Newsletter-Rechten, für „alle“ oder eine Auswahl.
    async fn gruppe(&self, name: &str, rechte: &[&str], newsletter: Option<&[u64]>) {
        let scope = newsletter.map(|ids| (false, ids));
        benutzer::create_group_with_scope(&self.st, name, "", rechte, scope, None, Utc::now())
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

    /// Person mit Abo in den genannten Newsletter (SQL: in Stufe E legt noch kein Weg Abos in mehreren Newslettern an).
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

/// Eine Person der Matrix mit dem, was sie laut ihren Gruppen darf.
struct Person {
    wer: Wer,
    name: String,
    /// Newsletter-Recht → Newsletter, für die es gilt.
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

/// Die Welt der Matrix: drei Personen mit Abos, zwei Versände, fünfzehn Personen mit Gruppen.
struct Welt {
    e: Env,
    /// (E-Mail, ID, Newsletter)
    kontakte: Vec<(&'static str, u64, Vec<u64>)>,
    /// (ID, Newsletter)
    versaende: Vec<(u64, u64)>,
    /// Zuerst vier mit allen Rechten (alle, nur1, nur2, beide), dann je Newsletter-Recht eine Person, die genau
    /// dieses Recht für Newsletter 1 hat und alle anderen für Newsletter 2. So fällt auf, wenn eine Route oder ein
    /// Werkzeug den Umfang des falschen Rechts nimmt.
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
    e.gruppe("Alle", NEWSLETTER_RECHTE, None).await;
    e.gruppe("Nur1", NEWSLETTER_RECHTE, Some(&[n1])).await;
    e.gruppe("Nur2", NEWSLETTER_RECHTE, Some(&[n2])).await;
    let mut personen = vec![];
    for (name, gruppen, newsletter) in [
        ("alle", vec!["Alle"], BTreeSet::from([n1, n2])),
        ("nur1", vec!["Nur1"], BTreeSet::from([n1])),
        ("nur2", vec!["Nur2"], BTreeSet::from([n2])),
        ("beide", vec!["Nur1", "Nur2"], BTreeSet::from([n1, n2])),
    ] {
        personen.push(Person {
            wer: e.person(&format!("{name}@example.test"), &gruppen).await,
            name: name.into(),
            rechte: NEWSLETTER_RECHTE
                .iter()
                .map(|r| (*r, newsletter.clone()))
                .collect(),
        });
    }
    for (i, recht) in NEWSLETTER_RECHTE.iter().enumerate() {
        let (eins, rest) = (format!("Eins{i}"), format!("Rest{i}"));
        let andere: Vec<&str> = NEWSLETTER_RECHTE
            .iter()
            .filter(|r| *r != recht)
            .copied()
            .collect();
        e.gruppe(&eins, &[recht], Some(&[n1])).await;
        e.gruppe(&rest, &andere, Some(&[n2])).await;
        personen.push(Person {
            wer: e
                .person(&format!("einzeln{i}@example.test"), &[&eins, &rest])
                .await,
            name: format!("{recht} nur für 1, Rest nur für 2"),
            rechte: NEWSLETTER_RECHTE
                .iter()
                .map(|r| (*r, BTreeSet::from([if r == recht { n1 } else { n2 }])))
                .collect(),
        });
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

/// Der erwartete Status: `200`, sonst genau der genannte Ablehnungs-Status.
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
        // Liste und Übersicht folgen `kontakte.lesen`, der Export folgt `kontakte.export`.
        let erwartet = mit_recht("kontakte.lesen");
        let liste = w.e.get(&p.wer, "/verwaltung/api/empfaenger").await.json();
        let da: BTreeSet<&str> = liste["empfaenger"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| r["email"].as_str().unwrap())
            .collect();
        assert_eq!(da, erwartet, "Liste: {}", p.name);
        assert_eq!(liste["gesamt"], erwartet.len(), "{}", p.name);
        let csv = w.e.get(&p.wer, "/verwaltung/api/empfaenger.csv").await;
        assert_eq!(csv.status, StatusCode::OK, "CSV: {}", p.name);
        let export = mit_recht("kontakte.export");
        for (m, _, _) in &w.kontakte {
            assert_eq!(
                csv.body.contains(m),
                export.contains(m),
                "CSV {m}: {}",
                p.name
            );
        }
        let ueb = w.e.get(&p.wer, "/verwaltung/api/uebersicht").await.json();
        assert_eq!(ueb["angemeldet"], erwartet.len(), "Übersicht: {}", p.name);
        // Einzelansicht: fremde Personen gibt es nicht (404, nicht 403).
        for (m, id, _) in &w.kontakte {
            let r =
                w.e.get(&p.wer, &format!("/verwaltung/api/empfaenger/{id}"))
                    .await;
            assert_eq!(
                r.status,
                soll(erwartet.contains(m), StatusCode::NOT_FOUND),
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
            // Abmelden
            let darf = p.sieht("kontakte.abmelden", n);
            let r =
                w.e.post(
                    &p.wer,
                    &format!("/verwaltung/api/empfaenger/{id}/abmelden"),
                    json!({}),
                )
                .await;
            assert_eq!(
                r.status,
                soll(darf, StatusCode::NOT_FOUND),
                "abmelden {m}: {}",
                p.name
            );
            // Stufe C: abgemeldet werden nur die Abos der erlaubten Newsletter; die Person erst, wenn keines bleibt.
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
            // Adresse ändern: fremde Personen gibt es nicht
            let darf = p.sieht("kontakte.aendern", n);
            let r =
                w.e.post(
                    &p.wer,
                    &format!("/verwaltung/api/empfaenger/{id}/adresse"),
                    json!({"email": format!("neu-{}-{id}@example.test", p.wer.id)}),
                )
                .await;
            assert_eq!(
                r.status,
                soll(darf, StatusCode::NOT_FOUND),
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
    // Ein fremder Ziel-Newsletter ist eine klare Ablehnung mit dem Namen des Rechts.
    let fremd = |recht: &str| json!({"fehler": "newsletter", "recht": recht});
    for p in &w.personen {
        for n in [n1, n2] {
            let r =
                w.e.post(
                    &p.wer,
                    "/verwaltung/api/empfaenger",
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
                    "/verwaltung/api/import",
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
        let liste = w.e.get(&p.wer, "/verwaltung/api/versaende").await.json();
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
    // Je Person und Newsletter ein frischer Entwurf: jede Aktion mit ihrem erwarteten Status.
    for p in &w.personen {
        for n in [n1, n2] {
            let v =
                w.e.st
                    .create_campaign_fuer("Matrix", "Text", None, n, Utc::now())
                    .await
                    .unwrap();
            let url = format!("/verwaltung/api/versaende/{v}");
            let pruefe = |recht: &'static str, weg: &'static str, r: &Resp| {
                assert_eq!(
                    r.status,
                    soll(p.darf(recht, n), StatusCode::NOT_FOUND),
                    "{weg} in Newsletter {n}: {}: {}",
                    p.name,
                    r.body
                );
            };
            let stand = || async { w.e.st.campaign(v).await.unwrap() };

            let r = w.e.get(&p.wer, &url).await;
            pruefe("versand.lesen", "lesen", &r);
            let r =
                w.e.post(
                    &p.wer,
                    "/verwaltung/api/versaende/vorschau",
                    json!({"id": v}),
                )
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
                w.e.post(&p.wer, &format!("{url}/freigeben"), json!({"code": code}))
                    .await;
            pruefe("versand.freigeben", "freigeben", &r);
            if !p.darf("versand.freigeben", n) {
                assert_eq!(stand().await.status, "draft", "{}", p.name);
                w.e.st
                    .approve_tested_campaign(v, &code, Utc::now())
                    .await
                    .unwrap();
            }
            let r =
                w.e.post(&p.wer, &format!("{url}/anhalten"), json!({}))
                    .await;
            pruefe("versand.freigeben", "anhalten", &r);
            if !p.darf("versand.freigeben", n) {
                assert_eq!(stand().await.status, "approved", "{}", p.name);
                w.e.st.pause_campaign(v).await.unwrap();
            }
            assert_eq!(stand().await.status, "paused", "{}", p.name);
            let r =
                w.e.post(&p.wer, &format!("{url}/fortsetzen"), json!({}))
                    .await;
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
async fn freigabe_ueber_http_geht_nur_mit_umfang() {
    let w = welt().await;
    let (v1, _) = w.versaende[0];
    let [_, nur1, nur2, ..] = &w.personen[..] else {
        panic!()
    };
    let url = format!("/verwaltung/api/versaende/{v1}");
    let r = w.e.post(&nur1.wer, &format!("{url}/test"), json!({})).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    assert_eq!(r.json()["empfaenger_bei_freigabe"], 2, "a und c");
    let code = {
        let mails = w.e.mail.sent.lock().unwrap();
        let (_, nach) = mails
            .last()
            .expect("Test-Mail")
            .body
            .split_once("Freigabe-Code: ")
            .expect("Code in der Test-Mail");
        nach.split_whitespace().next().unwrap().to_string()
    };
    let sendungen = || async {
        sqlx::query_scalar::<_, String>(
            "SELECT c.email FROM deliveries d JOIN contacts c ON c.id = d.contact_id WHERE d.campaign_id = ? ORDER BY c.email",
        )
        .bind(v1)
        .fetch_all(w.e.st.pool())
        .await
        .unwrap()
    };
    // Auch mit dem richtigen Code gibt es den Versand für Newsletter 2 allein nicht.
    let r =
        w.e.post(
            &nur2.wer,
            &format!("{url}/freigeben"),
            json!({"code": code}),
        )
        .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND, "{}", r.body);
    assert!(sendungen().await.is_empty());
    let r =
        w.e.post(
            &nur1.wer,
            &format!("{url}/freigeben"),
            json!({"code": code}),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    assert_eq!(r.json()["sendungen"], 2, "{}", r.body);
    assert_eq!(sendungen().await, ["a@example.test", "c@example.test"]);
}

#[tokio::test]
async fn versand_anlegen_nur_fuer_erlaubte_newsletter() {
    let w = welt().await;
    let (n1, n2) = (w.e.n1, w.e.n2);
    let [alle, nur1, nur2, beide, ..] = &w.personen[..] else {
        panic!()
    };
    let (alle, nur1, nur2, beide) = (&alle.wer, &nur1.wer, &nur2.wer, &beide.wer);
    let entwurf = |nl: Option<u64>| {
        let mut v = json!({"betreff": "Neu", "text": "Hallo"});
        if let Some(n) = nl {
            v["newsletter"] = json!(n);
        }
        v
    };
    let ziel = |id: u64| {
        let st = w.e.st.clone();
        async move {
            sqlx::query_scalar::<_, u64>("SELECT newsletter_id FROM campaigns WHERE id = ?")
                .bind(id)
                .fetch_one(st.pool())
                .await
                .unwrap()
        }
    };
    // Ohne Angabe: der Standard, sonst der einzige erlaubte.
    for (p, soll) in [(alle, n1), (nur1, n1), (nur2, n2), (beide, n1)] {
        let r =
            w.e.post(p, "/verwaltung/api/versaende", entwurf(None))
                .await;
        assert_eq!(r.status, StatusCode::OK, "{}", r.body);
        assert_eq!(ziel(r.json()["id"].as_u64().unwrap()).await, soll);
    }
    // Mit Angabe: nur erlaubte.
    let r =
        w.e.post(nur1, "/verwaltung/api/versaende", entwurf(Some(n2)))
            .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "{}", r.body);
    let r =
        w.e.post(nur2, "/verwaltung/api/versaende", entwurf(Some(n1)))
            .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "{}", r.body);
    let r =
        w.e.post(beide, "/verwaltung/api/versaende", entwurf(Some(n2)))
            .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    assert_eq!(ziel(r.json()["id"].as_u64().unwrap()).await, n2);
    // Einen Newsletter eines anderen Kunden gibt es nicht.
    let r =
        w.e.post(alle, "/verwaltung/api/versaende", entwurf(Some(999_999)))
            .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "{}", r.body);
}

#[tokio::test]
async fn rechte_gelten_je_gruppe_und_vereinigen_sich() {
    let e = Env::neu().await;
    let (n1, n2) = (e.n1, e.n2);
    e.kontakt("a@example.test", &[n1]).await;
    e.kontakt("b@example.test", &[n2]).await;
    let v1 =
        e.st.create_campaign_fuer("Eins", "T", None, n1, Utc::now())
            .await
            .unwrap();
    let v2 =
        e.st.create_campaign_fuer("Zwei", "T", None, n2, Utc::now())
            .await
            .unwrap();
    // Empfänger nur bei Newsletter 1, Versände nur bei Newsletter 2.
    e.gruppe("Lesen1", &["kontakte.lesen"], Some(&[n1])).await;
    e.gruppe("Versand2", &["versand.lesen"], Some(&[n2])).await;
    let p = e.person("mix@example.test", &["Lesen1", "Versand2"]).await;
    let liste = e.get(&p, "/verwaltung/api/empfaenger").await.json();
    assert_eq!(liste["gesamt"], 1);
    assert_eq!(liste["empfaenger"][0]["email"], "a@example.test");
    let versaende = e.get(&p, "/verwaltung/api/versaende").await.json();
    let ids: Vec<u64> = versaende["versaende"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v["id"].as_u64().unwrap())
        .collect();
    assert_eq!(ids, vec![v2]);
    assert_eq!(
        e.get(&p, &format!("/verwaltung/api/versaende/{v1}"))
            .await
            .status,
        StatusCode::NOT_FOUND
    );
    // Ohne das Recht gar nicht (403).
    assert_eq!(
        e.post(
            &p,
            "/verwaltung/api/versaende",
            json!({"betreff": "x", "text": "y"})
        )
        .await
        .status,
        StatusCode::FORBIDDEN
    );
    // Dieselbe Gruppe mit „alle Newsletter“ sieht beides; später angelegte Newsletter gehören dazu.
    let gruppen = benutzer::gruppen(&e.st).await.unwrap();
    let lesen1 = gruppen.iter().find(|g| g.name == "Lesen1").unwrap();
    assert!(!lesen1.alle_newsletter);
    assert_eq!(lesen1.newsletter, vec![n1]);
    let rights: Vec<&str> = lesen1.rechte.iter().map(String::as_str).collect();
    let all = Some((true, &[][..]));
    benutzer::gruppe_setzen(&e.st, lesen1.id, &rights, all, "web", None, Utc::now())
        .await
        .unwrap();
    assert_eq!(
        e.get(&p, "/verwaltung/api/empfaenger").await.json()["gesamt"],
        2
    );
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
            .approve_tested_campaign(v1, &code, Utc::now())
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

#[tokio::test]
async fn import_fasst_fremde_newsletter_nicht_an() {
    let w = welt().await;
    let nur1 = &w.personen[1].wer;
    // b@ gehört nur zu Newsletter 2: die Person mit Rechten für Newsletter 1 darf ihn nicht abmelden.
    let r = w
        .e
        .post(
            nur1,
            "/verwaltung/api/import",
            json!({"ausfuehren": true, "dateien": [{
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
    // In einen fremden Newsletter importieren gibt es nicht.
    let r = w
        .e
        .post(
            nur1,
            "/verwaltung/api/import",
            json!({"newsletter": w.e.n2, "dateien": [{"art": "angemeldet", "name": "x.csv", "inhalt": "Email Address\n"}]}),
        )
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "{}", r.body);
}

/// Abos einer Person (Newsletter-IDs), nach ID sortiert.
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
    // Die Person mit Recht für alle Newsletter wählt Newsletter 1: b@ gehört nur zu Newsletter 2 und bleibt.
    let alle = &w.personen[0].wer;
    let r = w
        .e
        .post(
            alle,
            "/verwaltung/api/import",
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
    // Eine neue Adresse bekommt ihr Abo nur im gewählten Newsletter.
    let r =
        w.e.post(
            alle,
            "/verwaltung/api/import",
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
    // b@ gehört nur zu Newsletter 2: in Newsletter 1 bleibt die Person unberührt, die Antwort nennt keine ID.
    let r =
        w.e.post(
            alle,
            "/verwaltung/api/empfaenger",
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
    // Eine neue Adresse bekommt ihr Abo nur im gewählten Newsletter.
    let r =
        w.e.post(
            alle,
            "/verwaltung/api/empfaenger",
            json!({"email": "neu@example.test", "newsletter": n2}),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    assert_eq!(abos_von(&w.e.st, "neu@example.test").await, vec![n2]);
}

#[tokio::test]
async fn gruppen_api_setzt_und_zeigt_die_newsletter() {
    let w = welt().await;
    let (n1, n2) = (w.e.n1, w.e.n2);
    // Wer Gruppen verwaltet, braucht kein Newsletter-Recht: Kundenrecht.
    // Handing out newsletter rights needs those rights as well.
    let mut chief = NEWSLETTER_RECHTE.to_vec();
    chief.push("gruppen.verwalten");
    w.e.gruppe("Chefs", &chief, None).await;
    let chef = w.e.person("chef@example.test", &["Chefs"]).await;
    let l = w.e.get(&chef, "/verwaltung/api/gruppen").await.json();
    let namen: Vec<&str> = l["newsletter"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| n["name"].as_str().unwrap())
        .collect();
    assert_eq!(namen.len(), 2, "{l}");
    let nur1 = l["gruppen"]
        .as_array()
        .unwrap()
        .iter()
        .find(|g| g["name"] == "Nur1")
        .unwrap();
    assert_eq!(nur1["alle_newsletter"], false);
    assert_eq!(nur1["newsletter"], json!([n1]));
    // Anlegen mit Auswahl
    let r = w.e.post(&chef, "/verwaltung/api/gruppen", json!({"name": "Neu2", "rechte": ["kontakte.lesen"], "newsletter": {"alle": false, "ids": [n2]}})).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    let id = r.json()["id"].as_u64().unwrap();
    // Ändern: Rechte und Auswahl zusammen; eine eigene Route nur für die Auswahl gibt es nicht.
    let rechte_url = format!("/verwaltung/api/gruppen/{id}/rechte");
    let r =
        w.e.post(
            &chef,
            &format!("/verwaltung/api/gruppen/{id}/newsletter"),
            json!({"alle": true}),
        )
        .await;
    assert_eq!(r.status, StatusCode::METHOD_NOT_ALLOWED, "{}", r.body);
    let r =
        w.e.post(
            &chef,
            &rechte_url,
            json!({"rechte": ["kontakte.lesen"], "newsletter": {"alle": false, "ids": [n1, n2]}}),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    let g = benutzer::gruppen(&w.e.st)
        .await
        .unwrap()
        .into_iter()
        .find(|g| g.id == id)
        .unwrap();
    assert_eq!(g.newsletter, vec![n1, n2]);
    // Eine Auswahl braucht einen Newsletter dieses Kunden; beim Anlegen entsteht sonst gar keine Gruppe.
    for body in [
        json!({"alle": false, "ids": []}),
        json!({"alle": false, "ids": [999_999]}),
    ] {
        let r =
            w.e.post(
                &chef,
                &rechte_url,
                json!({"rechte": ["kontakte.lesen"], "newsletter": body}),
            )
            .await;
        assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.body);
        let r =
            w.e.post(
                &chef,
                "/verwaltung/api/gruppen",
                json!({"name": "Halb", "rechte": ["kontakte.lesen"], "newsletter": body}),
            )
            .await;
        assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.body);
        assert!(
            !benutzer::gruppen(&w.e.st)
                .await
                .unwrap()
                .iter()
                .any(|g| g.name == "Halb"),
            "group created although its newsletters were rejected"
        );
    }
    // Rechte und Auswahl gehen in einer Anfrage und gelten ganz oder gar nicht.
    let newsletter_zeilen = || async {
        let filter = newsletter::audit::Filter {
            object: Some(("group".into(), id)),
            action: Some("gruppe.newsletter".into()),
            ..Default::default()
        };
        newsletter::audit::list(&w.e.st, &filter, |_| true)
            .await
            .unwrap()
            .total
    };
    let vorher = newsletter_zeilen().await;
    let r =
        w.e.post(&chef, &rechte_url, json!({"rechte": ["kontakte.lesen", "kontakte.export"], "newsletter": {"alle": false, "ids": [n2]}}))
            .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    let g = benutzer::gruppen(&w.e.st)
        .await
        .unwrap()
        .into_iter()
        .find(|g| g.id == id)
        .unwrap();
    assert_eq!(g.newsletter, vec![n2]);
    assert!(g.rechte.iter().any(|r| r == "kontakte.export"));
    // Das Protokoll hält die neue Auswahl fest (wie die eigene Route früher): eine Zeile mehr.
    assert_eq!(
        newsletter_zeilen().await,
        vorher + 1,
        "keine Protokollzeile für die Newsletter-Auswahl"
    );
    // Scheitert die Auswahl, bleibt auch das Recht ungespeichert (kein Zwischenstand mit Recht für alle).
    let r =
        w.e.post(&chef, &rechte_url, json!({"rechte": ["kontakte.lesen", "versand.lesen"], "newsletter": {"alle": false, "ids": []}}))
            .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.body);
    let g = benutzer::gruppen(&w.e.st)
        .await
        .unwrap()
        .into_iter()
        .find(|g| g.id == id)
        .unwrap();
    assert!(
        !g.rechte.iter().any(|r| r == "versand.lesen"),
        "{:?}",
        g.rechte
    );
    assert!(g.rechte.iter().any(|r| r == "kontakte.export"));
    assert_eq!(g.newsletter, vec![n2]);
    // Ohne das Recht kein Zugriff.
    let nur1 = &w.personen[1].wer;
    let r =
        w.e.post(
            nur1,
            &rechte_url,
            json!({"rechte": [], "newsletter": {"alle": true}}),
        )
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
}

/// Media belong to the customer, but what a newsletter shows is changed only by who may edit that newsletter.
#[tokio::test]
async fn media_in_a_newsletter_of_others_cannot_be_changed() {
    let w = welt().await;
    let e = &w.e;
    let [_, nur1, nur2, ..] = &w.personen[..] else {
        panic!("Personen")
    };
    let mut png = std::io::Cursor::new(Vec::new());
    image::DynamicImage::new_rgb8(4, 4)
        .write_to(&mut png, image::ImageFormat::Png)
        .unwrap();
    let m =
        e.st.add_medium("logo.png", png.into_inner(), "Logo", Utc::now())
            .await
            .unwrap();
    let text = format!("https://news.example.test/media/{}/{}", m.token, m.filename);
    e.st.create_campaign_fuer("Mit Bild", &text, None, e.n1, Utc::now())
        .await
        .unwrap();

    let url = format!("/verwaltung/api/media/{}", m.id);
    let r = e.get(&nur2.wer, &url).await;
    assert_eq!(r.status, StatusCode::OK);
    let other = json!({"data": "", "confirm": true});
    for action in ["replace", "restore", "delete"] {
        let r = e
            .post(&nur2.wer, &format!("{url}/{action}"), other.clone())
            .await;
        assert_eq!(r.status, StatusCode::FORBIDDEN, "{action}");
    }
    assert!(e.st.medium(m.id).await.is_ok());
    let r = e
        .post(
            &nur1.wer,
            &format!("{url}/delete"),
            json!({"confirm": true}),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK);
}

// ------------------------------------------------------------------------------------------ Assistent (MCP)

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

#[tokio::test]
async fn assistent_arbeitet_nur_in_erlaubten_newslettern() {
    let w = welt().await;
    let (n1, n2) = (w.e.n1, w.e.n2);
    let (v1, _) = w.versaende[0];
    let (v2, _) = w.versaende[1];
    let [alle, nur1, nur2, beide, ..] = &w.personen[..] else {
        panic!()
    };
    let (alle, nur1, nur2, beide) = (&alle.wer, &nur1.wer, &nur2.wer, &beide.wer);
    let e = &w.e;
    // Liste: nur die eigenen Versände
    let (f, t) = werkzeug(e, nur1, "campaign_list", json!({})).await;
    assert!(!f && t.contains("Eins") && !t.contains("Zwei"), "{t}");
    let (f, t) = werkzeug(e, nur2, "campaign_list", json!({})).await;
    assert!(!f && t.contains("Zwei") && !t.contains("Eins"), "{t}");
    let (f, t) = werkzeug(e, alle, "campaign_list", json!({})).await;
    assert!(!f && t.contains("Eins") && t.contains("Zwei"), "{t}");
    let (f, t) = werkzeug(e, alle, "campaign_list", json!({"newsletter": "zweiter"})).await;
    assert!(!f && t.contains("Zwei") && !t.contains("Eins"), "{t}");
    // Fremde Newsletter lehnt jedes Werkzeug ab
    let nur_eins = e.zur_wahl(n1).await;
    for (name, args) in [
        ("bericht", json!({"id": v2})),
        ("check_draft", json!({"id": v2})),
        ("test_mail_senden", json!({"id": v2})),
        ("freigeben", json!({"id": v2, "freigabe_code": "000000"})),
        (
            "draft_delete",
            json!({"ids": [v2], "id": v2, "confirm": true}),
        ),
        ("anhalten", json!({"id": v2})),
        ("fortsetzen", json!({"id": v2})),
        (
            "entwurf_speichern",
            json!({"id": v2, "betreff": "x", "text": "y"}),
        ),
        (
            "entwurf_speichern",
            json!({"newsletter": "zweiter", "betreff": "x", "text": "y"}),
        ),
        ("campaign_list", json!({"newsletter": n2})),
        (
            "import_mailchimp",
            json!({"newsletter": "zweiter", "angemeldet": "x.csv"}),
        ),
    ] {
        // Mit `id` gibt es den Versand nicht, mit genanntem Newsletter gibt es den Newsletter nicht.
        let soll = if args["id"].is_null() {
            nur_eins.clone()
        } else {
            nicht_da(v2)
        };
        let (f, t) = werkzeug(e, nur1, name, args).await;
        assert_eq!((f, t), (true, soll), "{name} für Newsletter 2 durch nur1");
    }
    let (f, t) = werkzeug(e, nur2, "bericht", json!({"id": v1})).await;
    assert_eq!((f, t), (true, nicht_da(v1)));
    // Eigene Newsletter gehen
    let (f, t) = werkzeug(e, nur1, "bericht", json!({"id": v1})).await;
    assert!(!f, "{t}");
    // Nennt ein Aufruf mit `id` einen Newsletter, muss der Versand dazu gehören: auch wer beide darf, bekommt
    // den Versand 1 nicht über „zweiter“ (der Parameter wirkt, er wird nicht still übergangen).
    for (name, args) in [
        ("bericht", json!({"id": v1, "newsletter": "zweiter"})),
        (
            "test_mail_senden",
            json!({"id": v1, "newsletter": "zweiter"}),
        ),
        (
            "freigeben",
            json!({"id": v1, "newsletter": "zweiter", "freigabe_code": "000000"}),
        ),
        ("anhalten", json!({"id": v1, "newsletter": "zweiter"})),
        ("fortsetzen", json!({"id": v1, "newsletter": "zweiter"})),
        (
            "draft_delete",
            json!({"ids": [v1], "id": v1, "newsletter": "zweiter", "confirm": true}),
        ),
        (
            "entwurf_speichern",
            json!({"id": v1, "newsletter": "zweiter", "betreff": "x", "text": "y"}),
        ),
    ] {
        let (f, t) = werkzeug(e, beide, name, args).await;
        let soll = format!(
            "Der Versand {v1} gehört zu einem anderen Newsletter als dem genannten. Lass den Parameter weg oder nimm den passenden."
        );
        assert_eq!((f, t), (true, soll), "{name}");
    }
    let (f, t) = werkzeug(e, beide, "bericht", json!({"id": v1, "newsletter": n1})).await;
    assert!(!f, "{t}");
    let (f, t) = werkzeug(e, nur1, "bericht", json!({"id": v1, "newsletter": n2})).await;
    assert_eq!((f, t), (true, nur_eins));
    // Eigene Newsletter gehen
    let (f, t) = werkzeug(e, nur1, "bericht", json!({"id": v1})).await;
    assert!(!f, "{t}");
    // Entwurf: ohne Angabe der einzige erlaubte, mit Angabe der gewählte
    let (f, t) = werkzeug(
        e,
        nur2,
        "entwurf_speichern",
        json!({"betreff": "Aus Zwei", "text": "T"}),
    )
    .await;
    assert!(!f, "{t}");
    let (f, _) = werkzeug(
        e,
        beide,
        "entwurf_speichern",
        json!({"newsletter": "zweiter", "betreff": "Auch Zwei", "text": "T"}),
    )
    .await;
    assert!(!f);
    let zahl = |betreff: &'static str| {
        let st = e.st.clone();
        async move {
            sqlx::query_scalar::<_, u64>("SELECT newsletter_id FROM campaigns WHERE subject = ?")
                .bind(betreff)
                .fetch_one(st.pool())
                .await
                .unwrap()
        }
    };
    assert_eq!(zahl("Aus Zwei").await, n2);
    assert_eq!(zahl("Auch Zwei").await, n2);
    // Mit Zugang zu mehreren Newslettern und Standard erlaubt: der Standard.
    let (f, _) = werkzeug(
        e,
        beide,
        "entwurf_speichern",
        json!({"betreff": "Standard", "text": "T"}),
    )
    .await;
    assert!(!f);
    assert_eq!(zahl("Standard").await, n1);
    // Das Werkzeug kunden nennt die Newsletter.
    let (f, t) = werkzeug(e, nur1, "newsletters", json!({})).await;
    assert!(!f && !t.contains("Zweiter Newsletter"), "{t}");
    let (f, t) = werkzeug(e, alle, "newsletters", json!({})).await;
    assert!(
        !f && t.contains("Zweiter Newsletter") && t.contains("zweiter"),
        "{t}"
    );
    // Die Werkzeugliste kennt den Parameter.
    let l = e
        .mcp
        .handle(&json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"}).to_string())
        .await
        .unwrap();
    for t in l["result"]["tools"].as_array().unwrap() {
        let name = t["name"].as_str().unwrap();
        // Tags, Interessenten und Formulare gehören zum Kunden, nicht zu einem Newsletter.
        if matches!(
            name,
            "newsletters" | "foto_uebernehmen" | "contacts" | "overview" | "contact_delete" | "interessenten"
                | "newsletter_link_check"
                | "media_list" | "media_get" | "media_upload" | "media_update" | "media_replace"
                | "media_restore_previous" | "media_delete"
                // Across customers, only for who manages all of them.
                | "people" | "person_newsletters" | "assign_to_newsletter"
                | "person" | "person_edit" | "person_access" | "person_create"
                // One address with its history and note: the id already belongs to a customer.
                | "contact" | "contact_note_save"
                // Belong to the customer, not to one newsletter.
                | "newsletter_rename" | "newsletter_settings" | "newsletter_settings_save"
                | "signup_protection" | "signup_protection_save"
                | "newsletter_create" | "newsletter_archive" | "newsletter_restore"
                | "newsletter_delete" | "newsletter_consent_proofs"
                | "rights_groups" | "rights_group_edit" | "audit_log"
                // Templates belong to the customer; the scope filter picks the newsletters.
                | "draft_create_from_template"
        ) || name.starts_with("mail_server")
            || name.starts_with("sender")
            || name.starts_with("template_")
            || name.starts_with("tag")
            || name.starts_with("group")
            || name.starts_with("newsletter_group")
            || name.starts_with("optin")
        {
            continue;
        }
        assert!(
            t["inputSchema"]["properties"]["newsletter"].is_object(),
            "{name} ohne Parameter newsletter"
        );
    }
}

fn nicht_da(id: u64) -> String {
    format!("Newsletter {id} gibt es nicht. Die vorhandenen zeigt das Werkzeug campaign_list.")
}

impl Env {
    /// Die Meldung für einen fremden Newsletter, wenn die Person nur `newsletter` zur Wahl hat.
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
    // Jedes Werkzeug braucht das Chat-Recht und das Recht derselben Aktion in der Verwaltung.
    let may = |p: &Person, chat: &str, ui: &str, n: u64| p.darf(chat, n) && p.darf(ui, n);
    // Die Liste folgt `assistent.lesen` und `versand.lesen` (vor den Entwürfen unten, sie zeigt nur die letzten 20).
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
            // Antwort: erlaubt beginnt sie mit `gut`; sonst gibt es den Versand nicht, und wer die Aktion bei
            // keinem Newsletter hat, bekommt „kein Recht“.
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
                e.st.approve_tested_campaign(v, &code, Utc::now())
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

            // Neuer Entwurf und Import nennen den Ziel-Newsletter.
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

// ------------------------------------------------------------- newsletter.bearbeiten und newsletter.verwalten

async fn name_und_kennung(e: &Env, n: u64) -> (String, String) {
    sqlx::query_as("SELECT name, kennung FROM newsletters WHERE id = ?")
        .bind(n)
        .fetch_one(e.st.pool())
        .await
        .unwrap()
}

/// Recht × Newsletter × Person, Verwaltung und Assistent: den Namen ändert nur `newsletter.bearbeiten` für diesen
/// Newsletter, die Kennung nur das Kundenrecht `newsletter.verwalten`. Ohne Recht bleibt alles, wie es war.
#[tokio::test]
async fn matrix_newsletter_aendern_je_newsletter_und_person() {
    let mut w = welt().await;
    let (n1, n2) = (w.e.n1, w.e.n2);
    // Dazu Personen mit dem Kundenrecht: Die Auswahl der Gruppe (nur Newsletter 1) schränkt es nicht ein.
    w.e.gruppe("Verwalten", &["newsletter.verwalten"], Some(&[n1]))
        .await;
    w.e.gruppe("Chat", &["assistent.versenden"], None).await;
    let mut personen: Vec<(Person, bool)> = vec![];
    for p in w.personen.drain(..) {
        personen.push((p, false));
    }
    for (name, gruppen) in [
        ("verwalten", vec!["Verwalten"]),
        ("verwalten-chat", vec!["Verwalten", "Chat"]),
    ] {
        let mut rechte: BTreeMap<&'static str, BTreeSet<u64>> = NEWSLETTER_RECHTE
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
            let irgendwo = !p.rechte["newsletter.bearbeiten"].is_empty();
            let sonst = if irgendwo {
                StatusCode::NOT_FOUND
            } else {
                StatusCode::FORBIDDEN
            };

            // Verwaltung: Name.
            let vorher = name_und_kennung(e, n).await;
            let neu = format!("Name {lauf}");
            let r = e
                .post(
                    &p.wer,
                    &format!("/verwaltung/api/newsletter/{n}/name"),
                    json!({"name": neu}),
                )
                .await;
            assert_eq!(r.status, soll(darf, sonst), "Name {n}: {wer}: {}", r.body);
            let soll_name = if darf { neu } else { vorher.0.clone() };
            assert_eq!(
                name_und_kennung(e, n).await,
                (soll_name, vorher.1.clone()),
                "Name {n}: {wer}"
            );

            // Verwaltung: Kennung.
            let vorher = name_und_kennung(e, n).await;
            let neu = format!("kennung-{lauf}");
            let r = e
                .post(
                    &p.wer,
                    &format!("/verwaltung/api/newsletter/{n}/kennung"),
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

            // Assistent: zusätzlich braucht er sein Recht für den Newsletter (beim Namen) bzw. überhaupt.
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
    e.gruppe(
        "Beides",
        &[
            "newsletter.bearbeiten",
            "newsletter.verwalten",
            "assistent.versenden",
        ],
        None,
    )
    .await;
    let wer = e.person("beides@example.test", &["Beides"]).await;
    let name_url = format!("/verwaltung/api/newsletter/{n1}/name");
    let kennung_url = format!("/verwaltung/api/newsletter/{n1}/kennung");
    let vorher = name_und_kennung(e, n1).await;
    let zweiter = name_und_kennung(e, n2).await;
    // Leer, zu lang, Zeilenumbruch, und doppelt: Der Assistent findet Newsletter über Name oder Kennung.
    let lang = "x".repeat(201);
    for name in [
        "",
        "   ",
        lang.as_str(),
        "a\nb",
        zweiter.0.as_str(),
        zweiter.1.as_str(),
    ] {
        let r = e.post(&wer, &name_url, json!({"name": name})).await;
        assert_eq!(
            r.status,
            StatusCode::UNPROCESSABLE_ENTITY,
            "Name {name:?}: {}",
            r.body
        );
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
    // Beides zugleich: Scheitert eines, bleibt auch das andere.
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
    // Ein Newsletter eines anderen Kunden ist nicht da.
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
    for (pfad, body) in [
        ("name", json!({"name": "Gekapert"})),
        ("kennung", json!({"kennung": "gekapert"})),
    ] {
        let r = e
            .post(
                &wer,
                &format!("/verwaltung/api/newsletter/{fremd}/{pfad}"),
                body,
            )
            .await;
        assert_eq!(r.status, StatusCode::NOT_FOUND, "{pfad}: {}", r.body);
    }
    assert_eq!(
        name_und_kennung(e, fremd).await,
        ("Fremd".to_string(), "fremd".to_string())
    );
    // Die Änderung steht im Protokoll.
    let r = e
        .post(&wer, &name_url, json!({"name": "  Rezepte  "}))
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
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

/// Konzept Abschnitt 5: Die Gruppen, die es schon gibt, bekommen die neuen Rechte.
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

// -------------------------------------------------------------------------------- keine Abfrage ohne Filter

/// Jedes Recht ist entweder ein Newsletter-Recht (gilt je Newsletter) oder ein Kundenrecht (gilt für den ganzen
/// Kunden). Ein neues Recht muss hier eingeordnet werden, sonst fällt dieser Test durch.
const KUNDENRECHTE: &[&str] = &[
    "newsletter.verwalten",
    "benutzer.verwalten",
    "gruppen.verwalten",
    "mailserver.verwalten",
    "einstellungen.lesen",
    "kunde.verwalten",
];

#[test]
fn jedes_recht_ist_eingeordnet() {
    for (r, _) in RECHTE {
        assert!(
            NEWSLETTER_RECHTE.contains(r) ^ KUNDENRECHTE.contains(r),
            "Recht {r} ist weder Newsletter- noch Kundenrecht (oder beides)"
        );
    }
    for r in NEWSLETTER_RECHTE.iter().chain(KUNDENRECHTE) {
        assert!(RECHTE.iter().any(|(x, _)| x == r), "{r} fehlt in RECHTE");
    }
}

fn ist_kommentar(zeile: &str) -> bool {
    zeile.trim_start().starts_with("//")
}

/// Wörter (klein) und Satzzeichen mit ihrer Zeile; Leerraum, Zeilenfortsetzung, `\n` und Backticks trennen nur.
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

/// Steht an Stelle `i` eine Tabelle mit Abonnentendaten hinter FROM, JOIN, UPDATE, INTO oder in einer Komma-Liste?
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

/// Prüfungen, die ein Freigabe-Kommentar nennen darf (dazu die Namen der Rechte).
const PRUEFUNGEN: &[&str] = &[
    "kontakt_gate",
    "versand_gate",
    "versand_pruefen",
    "ziel_pruefen",
    "ziel_newsletter",
    "newsletter_waehlen",
    "list_campaigns",
    "Umfang::kontakte",
    "Umfang::versaende",
    // Assigning to another customer: only who manages all customers gets that far.
    "superadmin_gate",
];

/// `nl-frei:` gilt nur mit benannter Prüfung: eine aus [`PRUEFUNGEN`] oder ein Recht in Backticks. Wo gar keine
/// Person fragt, beginnt der Grund mit „Systemlauf“ oder „Öffentlicher Weg“.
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

/// Zeilennummern (1-basiert) der Abfragen ohne Filter in einer Quelldatei.
fn abfragen_ohne_filter(text: &str) -> Vec<usize> {
    let text = ohne_testmodule(text);
    let zeilen: Vec<&str> = text.lines().collect();
    // Eine Anweisung endet an einer Zeile mit `;`, `{` oder `}` am Ende (Kommentarzeilen zählen nicht).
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
            // Von der Zeile nach dem Ende der vorigen Anweisung (samt Kommentar davor) bis zum eigenen Ende.
            let von = (0..h).rev().find(|&j| ende(j)).map_or(0, |j| j + 1);
            let bis = (h..zeilen.len()).find(|&j| ende(j)).unwrap_or(h);
            let anweisung = &zeilen[von..=bis];
            // `{wo}` baut `filter_sql`, das den Umfang einsetzt.
            let gefiltert = anweisung.iter().filter(|z| !ist_kommentar(z)).any(|z| {
                z.contains(".kontakte(") || z.contains(".versaende(") || z.contains("{wo}")
            });
            (!gefiltert && !freigabe_benannt(&anweisung.join("\n"))).then_some(h + 1)
        })
        .collect();
    fehlt.dedup();
    fehlt
}

/// Die Abfragen auf Personen, Versände, Abos und Sendungen: Jede nimmt ihren Filter aus dem `Umfang` oder trägt
/// `// nl-frei: <Prüfung>` (der Versand ist schon geprüft, Systemlauf, öffentlicher Weg).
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

/// Belegt, dass die Regel fehlschlagen kann: jede Schreibweise einer ungefilterten Abfrage wird gefunden.
#[test]
fn regel_findet_ungefilterte_abfragen() {
    let funktion =
        |rumpf: &str| format!("async fn f(st: &Store, umfang: &Umfang) {{\n{rumpf}\n}}\n");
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
            funktion("    sqlx::query(q).bind(umfang.kontakte(\"c\")).fetch_all(p).await;\n    let q = \"SELECT email FROM contacts\";"),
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
        funktion("    let q = format!(\"SELECT email FROM contacts c WHERE {}\", umfang.kontakte(\"c\"));"),
        funktion("    // nl-frei: `versand_gate` hat den Versand geprüft\n    sqlx::query(\"SELECT 1 FROM campaigns\").fetch_all(p).await;"),
        funktion("    // nl-frei: Systemlauf, keine Person\n    sqlx::query(\"SELECT 1 FROM deliveries\").fetch_all(p).await;"),
        funktion("    // nl-frei: Kundenrecht `mailserver.verwalten`\n    let n = sqlx::query(\n        \"SELECT 1 FROM campaigns\",\n    )\n    .fetch_all(p)\n    .await;"),
        "// SELECT email FROM contacts\n#[cfg(test)]\nmod tests {\n    const Q: &str = \"SELECT 1 FROM abos\";\n}\n".to_string(),
    ] {
        assert_eq!(abfragen_ohne_filter(&gut), Vec::<usize>::new(), "{gut}");
    }
}

/// Der Rumpf eines Werkzeugs (alles nach der Signatur) reicht den Umfang an eine Prüfung oder Abfrage weiter.
/// Die Signatur zählt nicht mit: `umfang: &Umfang` steht dort immer.
fn rumpf_reicht_umfang_weiter(werkzeug: &str) -> bool {
    let (_, rumpf) = werkzeug.split_once("{\n").unwrap_or(("", ""));
    rumpf.contains("umfang")
}

/// Belegt, dass die Prüfung fehlschlagen kann: ein Werkzeug mit dem Umfang in der Signatur, aber ohne Weitergabe.
#[test]
fn werkzeug_ohne_weitergabe_des_umfangs_faellt_durch() {
    let kaputt = "async fn bericht(&self, a: &Value, umfang: &Umfang) -> Ergebnis {\n        let id = nummer(a, \"id\")?;\n        self.store.report(id).await\n    }";
    assert!(!rumpf_reicht_umfang_weiter(kaputt));
    let gut = "async fn bericht(&self, a: &Value, umfang: &Umfang) -> Ergebnis {\n        self.versand_pruefen(id, a, umfang).await?;\n    }";
    assert!(rumpf_reicht_umfang_weiter(gut));
}

/// Jede Route mit einem Newsletter-Recht und jedes Werkzeug des Assistenten fragt den `Umfang`.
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
        let recht = NEWSLETTER_RECHTE
            .iter()
            .find(|r| rumpf.contains(&format!("Some(\"{r}\")")));
        if recht.is_none() {
            continue;
        }
        geprueft += 1;
        if !(rumpf.contains("umfang(")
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
            kopf.contains("Umfang"),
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
    assert_eq!(Umfang::Alle.kontakte("c"), "TRUE");
    assert_eq!(Umfang::Auswahl(BTreeSet::new()).versaende("k"), "FALSE");
    assert!(
        Umfang::Auswahl(BTreeSet::from([3, 5]))
            .versaende("k")
            .contains("IN (3, 5)")
    );
    assert!(
        Umfang::Auswahl(BTreeSet::from([3]))
            .kontakte("c")
            .contains("nl_a.newsletter_id IN (3)")
    );
}

#[tokio::test]
async fn bestehende_gruppen_sehen_alle_newsletter() {
    // Die Gruppen aus den Migrationen („Verwaltung“, „Adresspflege“) gelten für alle Newsletter, auch für später
    // angelegte (Konzept 5).
    let e = Env::neu().await;
    let gruppen = benutzer::gruppen(&e.st).await.unwrap();
    assert!(!gruppen.is_empty());
    for g in &gruppen {
        assert!(g.alle_newsletter, "{} sieht nicht alle Newsletter", g.name);
        assert!(g.newsletter.is_empty());
    }
    let _ = &e.mail;
}

/// A right without a page says where to change the thing and what that needs: only the identifier is left, the name
/// is changed under "Einstellungen".
#[test]
fn newsletter_rights_name_the_chat_only_where_there_is_no_page() {
    let identifier = benutzer::recht_name("newsletter.verwalten");
    assert!(
        identifier.contains("im Chat") && identifier.contains("Chat-Recht"),
        "{identifier}"
    );
    assert_eq!(
        benutzer::recht_name("newsletter.bearbeiten"),
        "Name eines Newsletters ändern"
    );
}

// ------------------------------------------------------------------------- Limits for granting and removing

/// Rights per group of the limit matrix: (name, rights, newsletters; `None` = all, also later ones).
type LimitGroup = (&'static str, Vec<&'static str>, Option<Vec<u64>>);

fn limit_groups(n1: u64, n2: u64) -> Vec<LimitGroup> {
    let manage = vec![
        "benutzer.verwalten",
        "gruppen.verwalten",
        "kontakte.lesen",
        "versand.lesen",
    ];
    vec![
        ("Full", RECHTE.iter().map(|(r, _)| *r).collect(), None),
        ("Lead", manage.clone(), None),
        ("LeadOne", manage, Some(vec![n1])),
        ("ReadAll", vec!["kontakte.lesen"], None),
        ("ReadOne", vec!["kontakte.lesen"], Some(vec![n1])),
        ("ReadTwo", vec!["kontakte.lesen"], Some(vec![n2])),
        ("Settings", vec!["einstellungen.lesen"], None),
    ]
}

/// Which groups an actor of a group may hand out, change and take away (written out, not computed).
const LIMITS: &[(&str, &[&str])] = &[
    (
        "Full",
        &[
            "Full", "Lead", "LeadOne", "ReadAll", "ReadOne", "ReadTwo", "Settings",
        ],
    ),
    (
        "Lead",
        &["Lead", "LeadOne", "ReadAll", "ReadOne", "ReadTwo"],
    ),
    ("LeadOne", &["LeadOne", "ReadOne"]),
];

type LimitRow = (u64, Vec<&'static str>, Option<Vec<u64>>);

struct Limits {
    e: Env,
    /// name → (id, rights, newsletters)
    groups: BTreeMap<&'static str, LimitRow>,
    actors: Vec<(&'static str, Wer, &'static [&'static str])>,
}

async fn limits() -> Limits {
    let e = Env::neu().await;
    let mut groups = BTreeMap::new();
    for (name, rights, scope) in limit_groups(e.n1, e.n2) {
        e.gruppe(name, &rights, scope.as_deref()).await;
        let id: u64 = sqlx::query_scalar("SELECT id FROM user_groups WHERE name = ?")
            .bind(name)
            .fetch_one(e.st.pool())
            .await
            .unwrap();
        groups.insert(name, (id, rights, scope));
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
            "SELECT g.name FROM user_group_members m JOIN user_groups g ON g.id = m.group_id \
             WHERE m.user_id = ? ORDER BY g.name",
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
        for (name, (gid, rights, scope)) in &l.groups {
            let allowed = may.contains(name);
            let label = format!("{actor} -> {name}");
            n += 1;
            // Invite with this group.
            let r = e
                .post(
                    who,
                    "/verwaltung/api/benutzer",
                    json!({"email": format!("new{n}@example.test"), "name": "New", "gruppen": [name]}),
                )
                .await;
            assert_eq!(r.status, expected(allowed), "invite {label}: {}", r.body);
            // Give the group to a person with less, then to the actor themself.
            let target = e
                .person(&format!("target{n}@example.test"), &["ReadOne"])
                .await;
            let url = format!("/verwaltung/api/benutzer/{}/gruppen", target.id);
            let r = e.post(who, &url, json!({"gruppen": [name]})).await;
            assert_eq!(r.status, expected(allowed), "give {label}: {}", r.body);
            if !allowed {
                assert_eq!(e.groups_of(target.id).await, ["ReadOne"], "{label}");
                let url = format!("/verwaltung/api/benutzer/{}/gruppen", who.id);
                let r = e.post(who, &url, json!({"gruppen": [actor, name]})).await;
                assert_eq!(r.status, StatusCode::FORBIDDEN, "self {label}: {}", r.body);
                assert_eq!(e.groups_of(who.id).await, [*actor], "{label}");
            }
            // Touch a person who holds this group: change, lock, unlock, new link, remove.
            let holder = e.person(&format!("holder{n}@example.test"), &[name]).await;
            let base = format!("/verwaltung/api/benutzer/{}", holder.id);
            let r = e
                .post(
                    who,
                    &format!("{base}/gruppen"),
                    json!({"gruppen": ["ReadOne"]}),
                )
                .await;
            assert_eq!(r.status, expected(allowed), "take {label}: {}", r.body);
            let holder = e.person(&format!("other{n}@example.test"), &[name]).await;
            let base = format!("/verwaltung/api/benutzer/{}", holder.id);
            let r = e.post(who, &format!("{base}/link"), json!({})).await;
            assert_eq!(r.status, expected(allowed), "link {label}: {}", r.body);
            let r = e.post(who, &format!("{base}/sperren"), json!({})).await;
            assert_eq!(r.status, expected(allowed), "lock {label}: {}", r.body);
            assert_eq!(e.is_disabled(holder.id).await, allowed, "{label}");
            // A locked person keeps their rights: unlocking them needs the same.
            if !allowed {
                benutzer::sperren(&e.st, holder.id, None, Utc::now())
                    .await
                    .unwrap();
            }
            let r = e.post(who, &format!("{base}/entsperren"), json!({})).await;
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

            // A new group with these rights, and editing the existing one.
            let choice = match scope {
                None => json!({"alle": true}),
                Some(ids) => json!({"alle": false, "ids": ids}),
            };
            let r = e
                .post(
                    who,
                    "/verwaltung/api/gruppen",
                    json!({"name": format!("Copy{n}"), "rechte": rights, "newsletter": choice}),
                )
                .await;
            assert_eq!(r.status, expected(allowed), "create {label}: {}", r.body);
            let r = e
                .post(
                    who,
                    &format!("/verwaltung/api/gruppen/{gid}/rechte"),
                    json!({"rechte": rights, "newsletter": choice}),
                )
                .await;
            assert_eq!(r.status, expected(allowed), "edit {label}: {}", r.body);
        }
    }
}

#[tokio::test]
async fn editing_a_group_cannot_widen_it_beyond_the_actor() {
    let l = limits().await;
    let e = &l.e;
    let (_, lead_one, _) = &l.actors[2];
    let url = format!("/verwaltung/api/gruppen/{}/rechte", l.groups["ReadOne"].0);
    for body in [
        // Another right, then more newsletters.
        json!({"rechte": ["kontakte.lesen", "kontakte.export"], "newsletter": {"alle": false, "ids": [e.n1]}}),
        json!({"rechte": ["kontakte.lesen"], "newsletter": {"alle": true}}),
        json!({"rechte": ["kontakte.lesen"], "newsletter": {"alle": false, "ids": [e.n1, e.n2]}}),
    ] {
        let r = e.post(lead_one, &url, body.clone()).await;
        assert_eq!(r.status, StatusCode::FORBIDDEN, "{body}: {}", r.body);
    }
    let g = benutzer::gruppen(&e.st)
        .await
        .unwrap()
        .into_iter()
        .find(|g| g.name == "ReadOne")
        .unwrap();
    assert_eq!(g.rechte, ["kontakte.lesen"]);
    assert_eq!((g.alle_newsletter, g.newsletter), (false, vec![e.n1]));
}

#[tokio::test]
async fn removing_is_its_own_action_and_keeps_other_customers() {
    let l = limits().await;
    let e = &l.e;
    let (_, lead, _) = &l.actors[1];
    let target = e.person("away@example.test", &["ReadOne"]).await;
    let base = format!("/verwaltung/api/benutzer/{}", target.id);
    // Saving no group is no hidden way of removing.
    let r = e
        .post(lead, &format!("{base}/gruppen"), json!({"gruppen": []}))
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{}", r.body);
    let r = e
        .post(
            lead,
            "/verwaltung/api/benutzer",
            json!({"email": "none@example.test", "name": "N", "gruppen": []}),
        )
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{}", r.body);
    // Nobody removes themself.
    let r = e
        .post(
            lead,
            &format!("/verwaltung/api/benutzer/{}/remove", lead.id),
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
    let alone = e.person("alone@example.test", &["ReadOne"]).await;
    let r = e
        .post(
            lead,
            &format!("/verwaltung/api/benutzer/{}/remove", alone.id),
            json!({}),
        )
        .await;
    assert_eq!(r.json(), json!({"ergebnis": "entfernt"}), "{}", r.body);
    assert!(e.is_disabled(alone.id).await);
    // The list tells "removed" from "locked"; only a removed person has nothing left to remove.
    let state = async |id: u64| {
        let v = e.get(lead, "/verwaltung/api/benutzer").await.json();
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
                "/verwaltung/api/benutzer",
                json!({"email": email, "name": "Again", "gruppen": ["ReadOne"]}),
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
    let paused = e.person("paused@example.test", &["ReadOne"]).await;
    let base = format!("/verwaltung/api/benutzer/{}", paused.id);
    let r = e.post(lead, &format!("{base}/sperren"), json!({})).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    assert_eq!(state(paused.id).await, (json!(false), json!(true)));
    let r = e.post(lead, &format!("{base}/remove"), json!({})).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    assert_eq!(state(paused.id).await, (json!(true), json!(false)));
    // Unlocking and locking again is a lock, not a removal.
    for action in ["entsperren", "sperren"] {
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
    let (_, lead_one, _) = &l.actors[2];
    let v = e.get(lead_one, "/verwaltung/api/benutzer").await.json();
    // Every group that cannot be handed out says why; the others are not listed.
    let locked = v["locked_groups"].as_object().unwrap();
    assert!(
        !locked.contains_key("LeadOne") && !locked.contains_key("ReadOne"),
        "{v}"
    );
    let admins = locked["Verwaltung"].as_str().unwrap();
    assert!(
        admins.starts_with("Nicht änderbar, weil ") && admins.contains("weitere"),
        "{admins}"
    );
    for b in v["benutzer"].as_array().unwrap() {
        let own = b["email"] == "actor-leadone@example.test";
        assert_eq!(b["changeable"], own, "{b}");
        assert_eq!(b["removable"], false, "{b}");
    }
    let v = e.get(lead_one, "/verwaltung/api/gruppen").await.json();
    for g in v["gruppen"].as_array().unwrap() {
        let may = g["name"] == "LeadOne" || g["name"] == "ReadOne";
        assert_eq!(g["changeable"], may, "{g}");
        assert_eq!(g["locked_reason"].is_string(), !may, "{g}");
    }
    assert_eq!(
        v["own_rights"]["kontakte.lesen"],
        json!({"alle": false, "ids": [e.n1]}),
        "{v}"
    );
    assert_eq!(
        v["own_rights"]["gruppen.verwalten"],
        json!({"alle": true, "ids": []}),
        "{v}"
    );
    assert!(v["own_rights"].get("kontakte.export").is_none(), "{v}");
}

// ---------------------------------------------------------------- Chat never more than the administration

/// Every tool and the right the same action needs in the administration (`None`: only lists the choices).
const CHAT_RIGHTS: &[(&str, &str, Option<&str>)] = &[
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
    ("contacts", "assistent.lesen", Some("kontakte.lesen")),
    ("overview", "assistent.lesen", Some("kontakte.lesen")),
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
    (
        "sender_dns",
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
    ("sender_save", "assistent.versenden", None),
    ("sender_default", "assistent.versenden", None),
    ("sender_delete", "assistent.versenden", None),
    ("mail_server_save", "assistent.versenden", None),
    ("mail_server_delete", "assistent.versenden", None),
    // Only who manages all customers; checked by the superadmin gate.
    ("newsletter_rename", "assistent.versenden", None),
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
        "signup_protection_save",
        "assistent.versenden",
        Some("kunde.verwalten"),
    ),
    (
        "rights_groups",
        "assistent.lesen",
        Some("gruppen.verwalten"),
    ),
    (
        "rights_group_edit",
        "assistent.versenden",
        Some("gruppen.verwalten"),
    ),
    (
        "draft_copy",
        "assistent.versenden",
        Some("versand.bearbeiten"),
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
    e.gruppe("Operator", &all, None).await;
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
            e.gruppe(&name, &rights, None).await;
            let w = e.person(&format!("{name}@example.test"), &[&name]).await;
            let args = json!({"id": 999, "newsletter": e.n1});
            let (failed, text) = werkzeug(&e, &w, tool, args).await;
            assert_eq!(text == DENIED, !may, "{tool} {label} {ui}: {failed} {text}");
        }
    }
}

#[test]
fn chat_right_to_write_promises_no_more_than_the_other_boxes() {
    assert_eq!(
        benutzer::recht_name("assistent.versenden"),
        "Im Chat arbeiten, soweit die anderen Häkchen es erlauben"
    );
}
