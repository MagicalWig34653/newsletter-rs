//! Rechte je Newsletter (Konzept Mehrfach-Newsletter, Abschnitt 5, Stufe E) gegen eine echte MariaDB, Mails im
//! Speicher: Matrix aus Rechten × Newsletter × Personen für Verwaltung (HTTP) und Assistent (MCP), dazu ein
//! Quelltext-Test, der jede Abfrage ohne Newsletter-Filter findet. Nur erfundene Daten (`example.test`).

use axum::Router;
use axum::body::Body;
use axum::extract::ConnectInfo;
use axum::http::{Request, StatusCode};
use chrono::Utc;
use http_body_util::BodyExt;
use newsletter::benutzer::{self, RECHTE};
use newsletter::installation::Installation;
use newsletter::mailer::{Mail, Mailer, SendError};
use newsletter::mailserver::{Mailserver, test_eingabe};
use newsletter::passkey::Rp;
use newsletter::proxy::TrustedProxies;
use newsletter::rechte::{NEWSLETTER_RECHTE, Umfang};
use newsletter::schluessel::test_schluessel;
use newsletter::store::{self, Store};
use newsletter::versand::Settings;
use newsletter::web::{Options, router};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use tower::ServiceExt;

const PUBLIC: &str = "http://news.example.test";

#[derive(Default)]
struct MemMailer {
    sent: Mutex<Vec<Mail>>,
}

#[async_trait::async_trait]
impl Mailer for MemMailer {
    async fn send(&self, _ms: &Mailserver, mail: Mail) -> Result<(), SendError> {
        self.sent.lock().unwrap().push(mail);
        Ok(())
    }
}

fn settings() -> Settings {
    Settings {
        max_attempts: 3,
        public_url: PUBLIC.into(),
    }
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

fn rp() -> Rp {
    Rp {
        id: "news.example.test".into(),
        origin: PUBLIC.into(),
        name: "Beispielpraxis Newsletter".into(),
    }
}

impl Env {
    async fn neu() -> Env {
        let st = store::testdb::fresh().await;
        st.mailserver_anlegen(
            1,
            &test_eingabe("Praxis", "127.0.0.1", 1025, "praxis@example.test"),
            &test_schluessel(),
            Utc::now(),
        )
        .await
        .unwrap();
        let mail = Arc::new(MemMailer::default());
        let installation = Installation::neu(false, vec![], TrustedProxies::default());
        let mcp = newsletter::mcp::Server::fuer_test(
            st.clone(),
            mail.clone(),
            settings(),
            installation.clone(),
        );
        let app = router(Options {
            store: st.clone(),
            mailer: mail.clone(),
            public_url: PUBLIC.into(),
            schluessel: test_schluessel(),
            installation,
            signup_limit: 1000,
            mail_limit_per_hour: 1000,
            clock: Arc::new(Utc::now),
            versand: settings(),
            mcp: mcp.clone(),
            passkey: Some(rp()),
            turnstile_url: "http://127.0.0.1:9/".into(),
        });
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
        let id = benutzer::gruppe_anlegen(&self.st, name, "", rechte, None, Utc::now())
            .await
            .unwrap();
        if let Some(ids) = newsletter {
            benutzer::gruppe_newsletter_setzen(&self.st, id, false, ids, None, Utc::now())
                .await
                .unwrap();
        }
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

/// Die Welt der Matrix: drei Personen mit Abos, zwei Versände, fünf Personen mit Gruppen.
struct Welt {
    e: Env,
    /// (E-Mail, ID, Newsletter)
    kontakte: Vec<(&'static str, u64, Vec<u64>)>,
    /// (ID, Newsletter)
    versaende: Vec<(u64, u64)>,
    /// (Person, Newsletter, für die jedes Newsletter-Recht gilt)
    personen: Vec<(Wer, BTreeSet<u64>)>,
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
    let alle = e.person("alle@example.test", &["Alle"]).await;
    let nur1 = e.person("nur1@example.test", &["Nur1"]).await;
    let nur2 = e.person("nur2@example.test", &["Nur2"]).await;
    let beide = e.person("beide@example.test", &["Nur1", "Nur2"]).await;
    let personen = vec![
        (alle, BTreeSet::from([n1, n2])),
        (nur1, BTreeSet::from([n1])),
        (nur2, BTreeSet::from([n2])),
        (beide, BTreeSet::from([n1, n2])),
    ];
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

fn sieht(erlaubt: &BTreeSet<u64>, newsletter: &[u64]) -> bool {
    newsletter.iter().any(|n| erlaubt.contains(n))
}

#[tokio::test]
async fn matrix_empfaenger_je_newsletter_und_person() {
    let w = welt().await;
    for (p, erlaubt) in &w.personen {
        // Liste, Export und Übersicht zeigen nur Personen mit Abo in einem erlaubten Newsletter.
        let erwartet: BTreeSet<&str> = w
            .kontakte
            .iter()
            .filter(|(_, _, n)| sieht(erlaubt, n))
            .map(|(m, _, _)| *m)
            .collect();
        let liste = w.e.get(p, "/verwaltung/api/empfaenger").await.json();
        let da: BTreeSet<&str> = liste["empfaenger"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| r["email"].as_str().unwrap())
            .collect();
        assert_eq!(da, erwartet, "Liste von {}", p.id);
        assert_eq!(liste["gesamt"], erwartet.len());
        let csv = w.e.get(p, "/verwaltung/api/empfaenger.csv").await.body;
        for (m, _, n) in &w.kontakte {
            assert_eq!(csv.contains(m), sieht(erlaubt, n), "CSV {m} für {}", p.id);
        }
        let ueb = w.e.get(p, "/verwaltung/api/uebersicht").await.json();
        assert_eq!(ueb["angemeldet"], erwartet.len(), "Übersicht von {}", p.id);
        // Einzelansicht: fremde Personen gibt es nicht (404, nicht 403).
        for (m, id, n) in &w.kontakte {
            let r =
                w.e.get(p, &format!("/verwaltung/api/empfaenger/{id}"))
                    .await;
            let soll = if sieht(erlaubt, n) {
                StatusCode::OK
            } else {
                StatusCode::NOT_FOUND
            };
            assert_eq!(r.status, soll, "Einzelansicht {m} für {}", p.id);
        }
    }
}

#[tokio::test]
async fn matrix_aktionen_an_empfaengern_nur_in_erlaubten_newslettern() {
    let w = welt().await;
    for (p, erlaubt) in &w.personen {
        for (m, id, n) in &w.kontakte {
            // Abmelden
            let r =
                w.e.post(
                    p,
                    &format!("/verwaltung/api/empfaenger/{id}/abmelden"),
                    json!({}),
                )
                .await;
            let status: String = sqlx::query_scalar("SELECT status FROM contacts WHERE id = ?")
                .bind(id)
                .fetch_one(w.e.st.pool())
                .await
                .unwrap();
            if sieht(erlaubt, n) {
                assert_eq!(r.status, StatusCode::OK, "abmelden {m} durch {}", p.id);
                assert_eq!(status, "unsubscribed");
                sqlx::query("UPDATE contacts SET status = 'subscribed' WHERE id = ?")
                    .bind(id)
                    .execute(w.e.st.pool())
                    .await
                    .unwrap();
            } else {
                assert_eq!(
                    r.status,
                    StatusCode::NOT_FOUND,
                    "abmelden {m} durch {}",
                    p.id
                );
                assert_eq!(status, "subscribed", "{m} blieb unberührt");
            }
            // Adresse ändern: fremde Personen gibt es nicht
            let r =
                w.e.post(
                    p,
                    &format!("/verwaltung/api/empfaenger/{id}/adresse"),
                    json!({"email": format!("neu-{id}@example.test")}),
                )
                .await;
            assert_eq!(
                r.status == StatusCode::NOT_FOUND,
                !sieht(erlaubt, n),
                "adresse {m} durch {}: {}",
                p.id,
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
async fn matrix_versaende_je_newsletter_und_person() {
    let w = welt().await;
    for (p, erlaubt) in &w.personen {
        let liste = w.e.get(p, "/verwaltung/api/versaende").await.json();
        let da: BTreeSet<u64> = liste["versaende"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v["id"].as_u64().unwrap())
            .collect();
        let erwartet: BTreeSet<u64> = w
            .versaende
            .iter()
            .filter(|(_, n)| erlaubt.contains(n))
            .map(|(v, _)| *v)
            .collect();
        assert_eq!(da, erwartet, "Versände von {}", p.id);
        for (v, n) in &w.versaende {
            let darf = erlaubt.contains(n);
            let nicht_da = |r: &Resp| r.status == StatusCode::NOT_FOUND;
            let r = w.e.get(p, &format!("/verwaltung/api/versaende/{v}")).await;
            assert_eq!(!nicht_da(&r), darf, "lesen {v} durch {}", p.id);
            let r =
                w.e.post(
                    p,
                    &format!("/verwaltung/api/versaende/{v}"),
                    json!({"betreff": "Neu", "text": "Neu"}),
                )
                .await;
            assert_eq!(!nicht_da(&r), darf, "ändern {v} durch {}", p.id);
            for weg in ["anhalten", "fortsetzen", "freigeben"] {
                let r =
                    w.e.post(
                        p,
                        &format!("/verwaltung/api/versaende/{v}/{weg}"),
                        json!({"code": "000000"}),
                    )
                    .await;
                assert_eq!(!nicht_da(&r), darf, "{weg} {v} durch {}", p.id);
            }
            let r =
                w.e.post(p, &format!("/verwaltung/api/versaende/{v}/test"), json!({}))
                    .await;
            assert_eq!(!nicht_da(&r), darf, "test {v} durch {}", p.id);
            let r =
                w.e.post(
                    p,
                    &format!("/verwaltung/api/versaende/{v}/mailserver"),
                    json!({"mailserver": 1}),
                )
                .await;
            assert_eq!(!nicht_da(&r), darf, "mailserver {v} durch {}", p.id);
        }
    }
}

#[tokio::test]
async fn versand_anlegen_nur_fuer_erlaubte_newsletter() {
    let w = welt().await;
    let (n1, n2) = (w.e.n1, w.e.n2);
    let [(alle, _), (nur1, _), (nur2, _), (beide, _)] = &w.personen[..] else {
        panic!()
    };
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
    benutzer::gruppe_newsletter_setzen(&e.st, lesen1.id, true, &[], None, Utc::now())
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
    let (nur1, _) = &w.personen[1];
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

#[tokio::test]
async fn gruppen_api_setzt_und_zeigt_die_newsletter() {
    let w = welt().await;
    let (n1, n2) = (w.e.n1, w.e.n2);
    // Wer Gruppen verwaltet, braucht kein Newsletter-Recht: Kundenrecht.
    w.e.gruppe("Chefs", &["gruppen.verwalten"], None).await;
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
    // Ändern
    let r =
        w.e.post(
            &chef,
            &format!("/verwaltung/api/gruppen/{id}/newsletter"),
            json!({"alle": false, "ids": [n1, n2]}),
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
    // Eine Auswahl braucht einen Newsletter dieses Kunden.
    for body in [
        json!({"alle": false, "ids": []}),
        json!({"alle": false, "ids": [999_999]}),
    ] {
        let r =
            w.e.post(
                &chef,
                &format!("/verwaltung/api/gruppen/{id}/newsletter"),
                body,
            )
            .await;
        assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.body);
    }
    // Rechte und Auswahl gehen in einer Anfrage und gelten ganz oder gar nicht.
    let rechte_url = format!("/verwaltung/api/gruppen/{id}/rechte");
    let newsletter_zeilen = || async {
        benutzer::protokoll(&w.e.st, 200)
            .await
            .unwrap()
            .into_iter()
            .filter(|z| z.action == "gruppe.newsletter" && z.object_id == Some(id))
            .count()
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
    let (nur1, _) = &w.personen[1];
    let r =
        w.e.post(
            nur1,
            &format!("/verwaltung/api/gruppen/{id}/newsletter"),
            json!({"alle": true}),
        )
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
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
    let [(alle, _), (nur1, _), (nur2, _), (beide, _)] = &w.personen[..] else {
        panic!()
    };
    let e = &w.e;
    // Liste: nur die eigenen Versände
    let (f, t) = werkzeug(e, nur1, "newsletter_liste", json!({})).await;
    assert!(!f && t.contains("Eins") && !t.contains("Zwei"), "{t}");
    let (f, t) = werkzeug(e, nur2, "newsletter_liste", json!({})).await;
    assert!(!f && t.contains("Zwei") && !t.contains("Eins"), "{t}");
    let (f, t) = werkzeug(e, alle, "newsletter_liste", json!({})).await;
    assert!(!f && t.contains("Eins") && t.contains("Zwei"), "{t}");
    let (f, t) = werkzeug(
        e,
        alle,
        "newsletter_liste",
        json!({"newsletter": "zweiter"}),
    )
    .await;
    assert!(!f && t.contains("Zwei") && !t.contains("Eins"), "{t}");
    // Fremde Newsletter lehnt jedes Werkzeug ab
    let fremd = |t: &str| {
        t.contains("nicht gefunden") || t.contains("gibt es nicht") || t.contains("für dich nicht")
    };
    for (name, args) in [
        ("bericht", json!({"id": v2})),
        ("test_mail_senden", json!({"id": v2})),
        ("freigeben", json!({"id": v2, "freigabe_code": "000000"})),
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
        ("newsletter_liste", json!({"newsletter": n2})),
        (
            "import_mailchimp",
            json!({"newsletter": "zweiter", "angemeldet": "x.csv"}),
        ),
    ] {
        let (f, t) = werkzeug(e, nur1, name, args).await;
        assert!(f && fremd(&t), "{name} für Newsletter 2 durch nur1: {t}");
    }
    let (f, t) = werkzeug(e, nur2, "bericht", json!({"id": v1})).await;
    assert!(f && fremd(&t), "{t}");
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
            "entwurf_speichern",
            json!({"id": v1, "newsletter": "zweiter", "betreff": "x", "text": "y"}),
        ),
    ] {
        let (f, t) = werkzeug(e, beide, name, args).await;
        assert!(f && t.contains("anderen Newsletter"), "{name}: {t}");
    }
    let (f, t) = werkzeug(e, beide, "bericht", json!({"id": v1, "newsletter": n1})).await;
    assert!(!f, "{t}");
    let (f, t) = werkzeug(e, nur1, "bericht", json!({"id": v1, "newsletter": n2})).await;
    assert!(f && t.contains("für dich nicht"), "{t}");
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
    let (f, t) = werkzeug(e, nur1, "kunden", json!({})).await;
    assert!(!f && !t.contains("Zweiter Newsletter"), "{t}");
    let (f, t) = werkzeug(e, alle, "kunden", json!({})).await;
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
        if matches!(name, "kunden" | "foto_uebernehmen") {
            continue;
        }
        assert!(
            t["inputSchema"]["properties"]["newsletter"].is_object(),
            "{name} ohne Parameter newsletter"
        );
    }
}

// -------------------------------------------------------------------------------- keine Abfrage ohne Filter

/// Jedes Recht ist entweder ein Newsletter-Recht (gilt je Newsletter) oder ein Kundenrecht (gilt für den ganzen
/// Kunden). Ein neues Recht muss hier eingeordnet werden, sonst fällt dieser Test durch.
const KUNDENRECHTE: &[&str] = &[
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

/// Jede Quelldatei unter `src/`: eine neue Datei mit Abfragen fällt dem Scan sofort auf.
fn alle_quellen() -> Vec<String> {
    let mut d: Vec<String> = std::fs::read_dir(format!("{}/src", env!("CARGO_MANIFEST_DIR")))
        .unwrap()
        .filter_map(|e| e.ok()?.file_name().into_string().ok())
        .filter(|n| n.ends_with(".rs"))
        .collect();
    d.sort();
    d
}

fn quelle(datei: &str) -> String {
    std::fs::read_to_string(format!("{}/src/{datei}", env!("CARGO_MANIFEST_DIR"))).unwrap()
}

/// Die Abfragen auf Personen, Versände, Abos und Sendungen in den Dateien, die Rechte durchsetzen: Jede nimmt ihren
/// Filter aus dem `Umfang` oder trägt `// nl-frei: <Grund>` (der Versand ist schon geprüft, Kundenebene, Systemlauf).
#[test]
fn keine_abfrage_ohne_newsletter_filter() {
    let tabellen = ["contacts", "abos", "campaigns", "deliveries"];
    let mut fehlt = vec![];
    for datei in alle_quellen() {
        let datei = datei.as_str();
        let text = quelle(datei);
        // Der Testteil am Ende einer Datei legt Testdaten an und ist kein Abfragepfad.
        let text = text
            .split("\n#[cfg(test)]")
            .next()
            .unwrap_or_default()
            .to_string();
        let zeilen: Vec<&str> = text.lines().collect();
        for (i, z) in zeilen.iter().enumerate() {
            let trifft = ["FROM", "JOIN", "UPDATE", "INTO"].iter().any(|k| {
                tabellen.iter().any(|t| {
                    z.contains(&format!("{k} {t} "))
                        || z.contains(&format!("{k} {t}\""))
                        || z.ends_with(&format!("{k} {t}"))
                })
            });
            if !trifft || z.trim_start().starts_with("//") {
                continue;
            }
            // Die Anweisung: ab der Zeile mit `sqlx::query` davor bis zum `.await` danach.
            let von = (0..=i)
                .rev()
                .find(|&j| zeilen[j].contains("sqlx::query") || zeilen[j].starts_with("const "))
                .unwrap_or(i);
            let bis = (i..zeilen.len())
                .find(|&j| zeilen[j].contains(".await") || zeilen[j].trim_end().ends_with("\";"))
                .unwrap_or(i);
            let anweisung = zeilen[von..=bis].join("\n").to_lowercase();
            let davor = zeilen[von.saturating_sub(3)..von].join("\n");
            // `{wo}` baut `filter_sql`, das den Umfang einsetzt.
            if !(anweisung.contains("umfang")
                || anweisung.contains("{wo}")
                || anweisung.contains("nl-frei:")
                || davor.contains("nl-frei:"))
            {
                fehlt.push(format!("{datei}:{}: {}", i + 1, z.trim()));
            }
        }
    }
    assert!(
        fehlt.is_empty(),
        "Abfragen ohne Newsletter-Filter (Umfang) und ohne `// nl-frei: Grund`:\n{}",
        fehlt.join("\n")
    );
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
    let text = quelle("verwaltung.rs");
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
            || rumpf.contains("nl-frei:"))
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
        let start = mcp
            .find(&format!("async fn {name}("))
            .unwrap_or_else(|| panic!("{name}"));
        let rest = &mcp[start..];
        let ende = rest[10..]
            .find("\n    async fn ")
            .map_or(rest.len(), |e| e + 10);
        let werkzeug = &rest[..ende];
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
