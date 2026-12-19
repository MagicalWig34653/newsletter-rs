//! Person nachträglich anderen Kunden zuordnen (Karte 8466046A) gegen eine echte MariaDB, Mails im Speicher:
//! Übersicht je Person, Kunde hinzufügen, entfernen, verschieben, letzter Kunde sperrt den Zugang, Rechte,
//! Protokoll und dieselben Werkzeuge im Assistenten.

#[path = "gemeinsam/aufbau.rs"]
mod aufbau;
use aufbau::{MemMailer, datenbank, options, rp};

use axum::Router;
use axum::body::Body;
use axum::extract::ConnectInfo;
use axum::http::{Request, StatusCode};
use chrono::Utc;
use http_body_util::BodyExt;
use newsletter::benutzer;
use newsletter::installation::Installation;
use newsletter::mailer::Mail;
use newsletter::mailserver::MANDANT;
use newsletter::proxy::TrustedProxies;
use newsletter::store::Store;
use newsletter::web::{Options, router};
use serde_json::{Value, json};
use std::net::SocketAddr;
use std::sync::Arc;
use tower::ServiceExt;

const PUBLIC: &str = "http://news.example.test";

struct Env {
    app: Router,
    st: Store,
    mail: Arc<MemMailer>,
    mcp: Arc<newsletter::mcp::Server>,
    /// Zweiter Kunde (ohne Mailserver); der erste ist [`MANDANT`].
    nord: u64,
}

#[derive(Debug)]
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
    fn fehler(&self, status: StatusCode) -> String {
        assert_eq!(self.status, status, "{}", self.body);
        self.json()["fehler"].as_str().unwrap_or_default().into()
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
    let nord = newsletter::mandanten::anlegen(&st, "Beispielverein Nord", None, Utc::now())
        .await
        .unwrap();
    let installation = Installation::neu(false, vec![], TrustedProxies::default());
    let o = options(&st, mail.clone(), PUBLIC, installation);
    let mcp = o.mcp.clone();
    let app = router(Options {
        passkey: Some(rp(PUBLIC)),
        ..o
    });
    Env {
        app,
        st,
        mail,
        mcp,
        nord,
    }
}

impl Env {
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

    async fn post_mit(&self, w: &Wer, uri: &str, v: Value, mail_ok: bool, csrf: bool) -> Resp {
        let mut b = Request::builder()
            .method("POST")
            .uri(uri)
            .header("content-type", "application/json")
            .header("origin", PUBLIC)
            .header("cookie", format!("nl_verwaltung={}", w.token));
        if mail_ok {
            b = b.header("x-mail-bestaetigt", "ja");
        }
        if csrf {
            b = b.header("x-csrf-token", &w.csrf);
        }
        self.send(b.body(Body::from(v.to_string())).unwrap()).await
    }

    async fn aendern(&self, w: &Wer, person: u64, v: Value) -> Resp {
        let uri = format!("/verwaltung/api/personen/{person}/kunden");
        self.post_mit(w, &uri, v, true, true).await
    }

    async fn person(&self, w: &Wer, id: u64) -> Value {
        self.get(Some(w), &format!("/verwaltung/api/personen/{id}"))
            .await
            .ok()
    }

    async fn sitzung(&self, id: u64) -> Wer {
        let (token, csrf) = benutzer::sitzung_anlegen(&self.st, id, "192.0.2.1", Utc::now())
            .await
            .unwrap();
        Wer { id, token, csrf }
    }

    async fn anlegen(&self, mandant: u64, name: &str, gruppen: &[&str]) -> u64 {
        let email = format!("{}@example.test", name.to_lowercase());
        benutzer::anlegen(
            &self.st.fuer(mandant),
            &email,
            name,
            gruppen,
            None,
            benutzer::link_ttl(),
            Utc::now(),
        )
        .await
        .unwrap()
        .0
    }

    /// Superadmin „Chef“ (erste Person vom Server), Mitglied beim ersten Kunden.
    async fn chef(&self) -> Wer {
        let id = self.anlegen(MANDANT, "Chef", &["Verwaltung"]).await;
        assert!(benutzer::ist_superadmin(&self.st, id).await.unwrap());
        self.sitzung(id).await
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

    /// Protokoll der Person: (Kunde, Weg, Aktion, Details).
    async fn protokoll(&self, person: u64) -> Vec<(u64, String, String, String)> {
        sqlx::query_as(
            "SELECT mandant_id, actor, action, details FROM audit_log \
             WHERE object_type = 'user' AND object_id = ? ORDER BY id",
        )
        .bind(person)
        .fetch_all(self.st.pool())
        .await
        .unwrap()
    }

    /// Mitgliedschaften als (Kunde, Gruppen).
    async fn zugaenge(&self, person: u64) -> Vec<(u64, String)> {
        sqlx::query_as(
            "SELECT k.mandant_id, COALESCE(GROUP_CONCAT(g.name ORDER BY g.name), '') \
             FROM mandant_mitglieder k \
             LEFT JOIN user_groups g ON g.mandant_id = k.mandant_id AND EXISTS \
               (SELECT 1 FROM user_group_members m WHERE m.group_id = g.id AND m.user_id = k.user_id) \
             WHERE k.user_id = ? GROUP BY k.mandant_id ORDER BY k.mandant_id",
        )
        .bind(person)
        .fetch_all(self.st.pool())
        .await
        .unwrap()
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

fn z(mandant: u64, gruppen: &str) -> (u64, String) {
    (mandant, gruppen.to_string())
}

#[tokio::test]
async fn uebersicht_zeigt_alle_kunden_und_gruppen() {
    let e = env().await;
    let w = e.chef().await;
    let mia = e.anlegen(e.nord, "Mia", &["Adresspflege"]).await;
    let v = e.person(&w, mia).await;
    assert_eq!(v["person"]["name"], "Mia");
    assert_eq!(v["person"]["email"], "mia@example.test");
    assert_eq!(v["person"]["gesperrt"], false);
    assert_eq!(v["person"]["superadmin"], false);
    let k = v["kunden"].as_array().unwrap();
    assert_eq!(k.len(), 2, "{v}");
    assert_eq!(k[0]["id"], MANDANT);
    assert_eq!(k[0]["mitglied"], false);
    assert_eq!(k[0]["gewaehlt"], json!([]));
    assert_eq!(k[1]["name"], "Beispielverein Nord");
    assert_eq!(k[1]["mitglied"], true);
    assert_eq!(k[1]["gruppen"], json!(["Adresspflege", "Verwaltung"]));
    assert_eq!(k[1]["gewaehlt"], json!(["Adresspflege"]));
    e.get(Some(&w), "/verwaltung/api/personen/999999")
        .await
        .fehler(StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn nur_superadmins_mit_csrf_und_bestaetigung() {
    let e = env().await;
    let w = e.chef().await;
    let vera = e.anlegen(MANDANT, "Vera", &["Verwaltung"]).await;
    let mia = e.anlegen(MANDANT, "Mia", &["Adresspflege"]).await;
    let v = e.sitzung(vera).await;
    let uri = format!("/verwaltung/api/personen/{mia}");
    let add = json!({"aktion": "hinzufuegen", "kunde": e.nord, "gruppen": []});
    e.get(None, &uri).await.fehler(StatusCode::UNAUTHORIZED);
    assert_eq!(
        e.get(Some(&v), &uri).await.fehler(StatusCode::FORBIDDEN),
        "recht"
    );
    assert_eq!(
        e.aendern(&v, mia, add.clone())
            .await
            .fehler(StatusCode::FORBIDDEN),
        "recht"
    );
    let r = e
        .post_mit(&w, &format!("{uri}/kunden"), add.clone(), true, false)
        .await;
    assert_eq!(r.fehler(StatusCode::FORBIDDEN), "csrf");
    // Passkey-Prüfung älter als 5 Minuten: erst noch einmal bestätigen.
    sqlx::query("UPDATE sessions SET confirmed_at = NULL WHERE user_id = ?")
        .bind(w.id)
        .execute(e.st.pool())
        .await
        .unwrap();
    assert_eq!(
        e.aendern(&w, mia, add).await.fehler(StatusCode::FORBIDDEN),
        "bestaetigung"
    );
    assert_eq!(e.zugaenge(mia).await, vec![z(MANDANT, "Adresspflege")]);
}

#[tokio::test]
async fn hinzufuegen_mit_gruppen_mail_und_protokoll() {
    let e = env().await;
    let w = e.chef().await;
    let mia = e.anlegen(e.nord, "Mia", &["Adresspflege"]).await;
    // Erster Klick ohne Bestätigung der Mail: nichts passiert, die Rückfrage nennt die Mail.
    let uri = format!("/verwaltung/api/personen/{mia}/kunden");
    let add = json!({"aktion": "hinzufuegen", "kunde": MANDANT, "gruppen": ["Verwaltung"]});
    let r = e.post_mit(&w, &uri, add.clone(), false, true).await;
    assert_eq!(r.status, StatusCode::PRECONDITION_REQUIRED, "{}", r.body);
    assert_eq!(r.json()["mail"]["an"], "mia@example.test");
    assert_eq!(e.zugaenge(mia).await, vec![z(e.nord, "Adresspflege")]);

    let r = e.aendern(&w, mia, add.clone()).await.ok();
    assert_eq!(r, json!({"ergebnis": "gespeichert", "mail": true}));
    assert_eq!(
        e.zugaenge(mia).await,
        vec![z(MANDANT, "Verwaltung"), z(e.nord, "Adresspflege")]
    );
    let m = e.sent().await;
    assert_eq!(m.len(), 1);
    assert_eq!(m[0].to, "mia@example.test");
    assert!(!m[0].body.contains("token="), "{}", m[0].body);
    assert_eq!(
        e.protokoll(mia).await.last().unwrap(),
        &(
            MANDANT,
            "web".into(),
            "benutzer.kunde_hinzu".into(),
            "Kunde: Standard; Gruppen: Verwaltung".into()
        )
    );

    // Doppelklick: kein Fehler, keine zweite Mail. Ein späterer Versuch ohne Mail-Bestätigung sagt, warum nicht.
    assert_eq!(e.aendern(&w, mia, add.clone()).await.ok()["doppelt"], true);
    assert_eq!(e.sent().await.len(), 1);
    assert_eq!(
        e.post_mit(&w, &uri, add, false, true)
            .await
            .fehler(StatusCode::CONFLICT),
        "Mia hat schon Zugang bei „Standard“."
    );
    e.aendern(&w, mia, json!({"aktion": "hinzufuegen", "kunde": 999999}))
        .await
        .fehler(StatusCode::NOT_FOUND);
    e.aendern(
        &w,
        999999,
        json!({"aktion": "hinzufuegen", "kunde": e.nord}),
    )
    .await
    .fehler(StatusCode::NOT_FOUND);
    // Unbekannte Gruppe: nichts halb angelegt.
    let tom = e.anlegen(MANDANT, "Tom", &[]).await;
    e.aendern(
        &w,
        tom,
        json!({"aktion": "hinzufuegen", "kunde": e.nord, "gruppen": ["Gibt es nicht"]}),
    )
    .await
    .fehler(StatusCode::CONFLICT);
    assert_eq!(e.zugaenge(tom).await, vec![z(MANDANT, "")]);
    // Ein Kunde ohne Mailserver: Zugang trotzdem, nur ohne Hinweis-Mail.
    let r = e
        .aendern(&w, tom, json!({"aktion": "hinzufuegen", "kunde": e.nord}))
        .await
        .ok();
    assert_eq!(r, json!({"ergebnis": "gespeichert", "mail": false}));
}

#[tokio::test]
async fn gruppen_entfernen_und_verschieben() {
    let e = env().await;
    let w = e.chef().await;
    let mia = e.anlegen(e.nord, "Mia", &["Adresspflege"]).await;

    e.aendern(
        &w,
        mia,
        json!({"aktion": "gruppen", "kunde": e.nord, "gruppen": ["Verwaltung"]}),
    )
    .await
    .ok();
    assert_eq!(e.zugaenge(mia).await, vec![z(e.nord, "Verwaltung")]);
    assert_eq!(e.protokoll(mia).await.last().unwrap().2, "benutzer.gruppen");
    assert_eq!(
        e.aendern(
            &w,
            mia,
            json!({"aktion": "gruppen", "kunde": e.nord, "gruppen": []})
        )
        .await
        .fehler(StatusCode::CONFLICT),
        "Bitte mindestens eine Gruppe wählen oder den Kunden entfernen."
    );

    // Die einzige Person, die dort Benutzer verwaltet, bleibt: weder verschieben noch entfernen.
    let weg = json!({"aktion": "verschieben", "kunde": e.nord, "nach": MANDANT, "gruppen": ["Adresspflege"]});
    assert!(
        e.aendern(&w, mia, weg.clone())
            .await
            .fehler(StatusCode::CONFLICT)
            .contains("niemanden mehr")
    );
    assert_eq!(e.zugaenge(mia).await, vec![z(e.nord, "Verwaltung")]);

    e.anlegen(e.nord, "Nora", &["Verwaltung"]).await;
    let r = e.aendern(&w, mia, weg).await.ok();
    assert_eq!(r, json!({"ergebnis": "gespeichert", "mail": true}));
    assert_eq!(e.zugaenge(mia).await, vec![z(MANDANT, "Adresspflege")]);
    let p = e.protokoll(mia).await;
    assert_eq!(
        &p[p.len() - 2..],
        &[
            (
                MANDANT,
                "web".into(),
                "benutzer.kunde_hinzu".into(),
                "Kunde: Standard; Gruppen: Adresspflege".into()
            ),
            (
                e.nord,
                "web".into(),
                "benutzer.kunde_entfernt".into(),
                "Kunde: Beispielverein Nord".into()
            ),
        ]
    );
    // Die Person ist noch angemeldet und sieht nur noch den neuen Kunden.
    let s = e.sitzung(mia).await;
    let v = e.get(Some(&s), "/verwaltung/api/sitzung").await.ok();
    assert_eq!(v["mandanten"], json!([{"id": MANDANT, "name": "Standard"}]));

    e.aendern(
        &w,
        mia,
        json!({"aktion": "hinzufuegen", "kunde": e.nord, "gruppen": []}),
    )
    .await
    .ok();
    assert_eq!(
        e.aendern(
            &w,
            mia,
            json!({"aktion": "verschieben", "kunde": MANDANT, "nach": e.nord})
        )
        .await
        .fehler(StatusCode::CONFLICT),
        "Mia hat schon Zugang bei „Beispielverein Nord“."
    );
    let r = e
        .aendern(&w, mia, json!({"aktion": "entfernen", "kunde": e.nord}))
        .await
        .ok();
    assert_eq!(r, json!({"ergebnis": "gespeichert", "mail": false}));
    assert_eq!(e.zugaenge(mia).await, vec![z(MANDANT, "Adresspflege")]);
    assert_eq!(
        e.protokoll(mia).await.last().unwrap().2,
        "benutzer.kunde_entfernt"
    );
    // Nicht (mehr) Mitglied: nichts zu entfernen.
    e.aendern(&w, mia, json!({"aktion": "entfernen", "kunde": e.nord}))
        .await
        .fehler(StatusCode::CONFLICT);
}

#[tokio::test]
async fn letzten_kunden_entfernen_sperrt_den_zugang() {
    let e = env().await;
    let w = e.chef().await;
    let mia = e.anlegen(MANDANT, "Mia", &["Adresspflege"]).await;
    let s = e.sitzung(mia).await;
    let weg = json!({"aktion": "entfernen", "kunde": MANDANT});

    let r = e.aendern(&w, mia, weg.clone()).await;
    assert_eq!(
        r.fehler(StatusCode::CONFLICT),
        "Das ist der letzte Kunde von Mia. Ihn zu entfernen sperrt den Zugang."
    );
    assert_eq!(r.json()["letzter_kunde"], true);
    e.get(Some(&s), "/verwaltung/api/sitzung").await.ok();

    let r = e
        .aendern(
            &w,
            mia,
            json!({"aktion": "entfernen", "kunde": MANDANT, "sperren": true}),
        )
        .await
        .ok();
    assert_eq!(r, json!({"ergebnis": "gesperrt", "mail": false}));
    e.get(Some(&s), "/verwaltung/api/sitzung")
        .await
        .fehler(StatusCode::UNAUTHORIZED);
    // Die Zuordnung bleibt, damit Entsperren den alten Stand zurückbringt.
    assert_eq!(e.zugaenge(mia).await, vec![z(MANDANT, "Adresspflege")]);
    assert_eq!(e.person(&w, mia).await["person"]["gesperrt"], true);
    assert_eq!(
        e.protokoll(mia).await.last().unwrap(),
        &(
            MANDANT,
            "web".into(),
            "benutzer.sperren".into(),
            "Letzter Kunde entfernt: Standard".into()
        )
    );

    e.aendern(&w, mia, json!({"aktion": "entsperren"}))
        .await
        .ok();
    assert_eq!(e.person(&w, mia).await["person"]["gesperrt"], false);
    assert_eq!(
        e.protokoll(mia).await.last().unwrap().2,
        "benutzer.entsperren"
    );

    // Sich selbst sperrt niemand aus.
    let r = e
        .aendern(
            &w,
            w.id,
            json!({"aktion": "entfernen", "kunde": MANDANT, "sperren": true}),
        )
        .await;
    assert!(r.fehler(StatusCode::CONFLICT).contains("Sich selbst"));
    assert_eq!(e.person(&w, w.id).await["person"]["gesperrt"], false);
}

#[tokio::test]
async fn assistent_ordnet_personen_zu() {
    let e = env().await;
    let w = e.chef().await;
    let mia = e.anlegen(MANDANT, "Mia", &["Adresspflege"]).await;
    let vera = e.anlegen(MANDANT, "Vera", &["Verwaltung"]).await;
    let chef = Some(w.id);
    let mail = "mia@example.test";

    // Nur wer alle Kunden verwaltet.
    for (werkzeug, args) in [
        ("personen", json!({})),
        (
            "person_kunde",
            json!({"email": mail, "aktion": "hinzufuegen", "kunde": "Beispielverein Nord"}),
        ),
    ] {
        let (err, _, text) = e.mcp(Some(vera), werkzeug, args).await;
        assert!(
            err && text.contains("alle Kunden verwaltet"),
            "{werkzeug}: {text}"
        );
    }

    let (err, d, text) = e.mcp(chef, "personen", json!({})).await;
    assert!(!err, "{text}");
    assert_eq!(
        d["personen"][1],
        json!({"email": mail, "name": "Mia", "gesperrt": false, "alle_kunden": false,
               "kunden": [{"kunde": "Standard", "gruppen": ["Adresspflege"]}]}),
        "{d}"
    );
    assert!(
        text.contains("Mia (mia@example.test): Standard [Adresspflege]"),
        "{text}"
    );

    let (err, _, text) = e
        .mcp(
            chef,
            "person_kunde",
            json!({"email": mail, "aktion": "verschieben", "kunde": "Standard",
                   "nach": "beispielverein-nord", "gruppen": ["Verwaltung"]}),
        )
        .await;
    assert!(!err, "{text}");
    assert_eq!(e.zugaenge(mia).await, vec![z(e.nord, "Verwaltung")]);
    assert!(e.protokoll(mia).await.iter().any(|p| p.1 == "mcp"));

    let weg = json!({"email": mail, "aktion": "entfernen", "kunde": "Beispielverein Nord"});
    // Der letzte Kunde: erst nachfragen. (Mia ist dort die einzige Verwaltung, darum eine zweite dazu.)
    e.anlegen(e.nord, "Nora", &["Verwaltung"]).await;
    let (err, _, text) = e.mcp(chef, "person_kunde", weg.clone()).await;
    assert!(
        err && text.contains("sperrt den Zugang") && text.contains("sperren: true"),
        "{text}"
    );
    let mut ja = weg;
    ja["sperren"] = json!(true);
    let (err, _, text) = e.mcp(chef, "person_kunde", ja).await;
    assert!(!err && text.contains("gesperrt"), "{text}");
    assert_eq!(
        e.protokoll(mia).await.last().unwrap(),
        &(
            e.nord,
            "mcp".into(),
            "benutzer.sperren".into(),
            "Letzter Kunde entfernt: Beispielverein Nord".into()
        )
    );
    let (err, _, text) = e
        .mcp(
            chef,
            "person_kunde",
            json!({"email": mail, "aktion": "entsperren"}),
        )
        .await;
    assert!(!err, "{text}");

    let (err, _, text) = e
        .mcp(
            chef,
            "person_kunde",
            json!({"email": "niemand@example.test", "aktion": "entsperren"}),
        )
        .await;
    assert!(err && text.contains("Diese Person gibt es nicht"), "{text}");
    let (err, _, text) = e
        .mcp(
            chef,
            "person_kunde",
            json!({"email": mail, "aktion": "hinzufuegen", "kunde": "Unbekannt"}),
        )
        .await;
    assert!(err && text.contains("Zur Wahl"), "{text}");
}
