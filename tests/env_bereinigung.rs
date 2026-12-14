//! `.env`-Bereinigung (Konzept `docs/konzept/mehrfach-newsletter.md`, Abschnitt 8): Was nicht vor dem Start
//! feststehen muss, steht in der Datenbank. Beim ersten Start nach dem Update werden die alten Werte der Umgebung
//! einmal übernommen; danach gilt nur noch die Verwaltung, ohne Neustart. Echte MariaDB (`TEST_DATABASE_URL`).

use chrono::{TimeZone, Utc};
use newsletter::config::Texts;
use newsletter::installation::{self, Aenderung, EnvInstallation, Installation};
use newsletter::mandanten::{self, Angaben};
use newsletter::newsletter::{self as nl, EnvWerte};
use newsletter::proxy::TrustedProxies;
use newsletter::store::testdb;
use std::net::IpAddr;

fn jetzt() -> chrono::DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 12, 11, 9, 0, 0).unwrap()
}

fn env_werte() -> EnvWerte {
    EnvWerte {
        ueberschrift: "Neues aus der Beispielpraxis".into(),
        einleitung: "Einmal im Monat das Wichtigste.".into(),
        knopf: "Dabei sein".into(),
        thema: "Praxis-Neuigkeiten".into(),
        akzentfarbe: "#aa2200".into(),
        einwilligung_version: "2026-11".into(),
        rueckmeldung_an: vec!["bericht@example.test".into()],
        pruefadressen: vec!["pruefer@example.test".into()],
    }
}

fn leere_env() -> EnvWerte {
    EnvWerte {
        ueberschrift: String::new(),
        einleitung: String::new(),
        knopf: String::new(),
        thema: String::new(),
        akzentfarbe: String::new(),
        einwilligung_version: String::new(),
        rueckmeldung_an: vec![],
        pruefadressen: vec![],
    }
}

#[tokio::test]
async fn erster_start_uebernimmt_die_umgebung_in_den_ersten_kunden() {
    let st = testdb::fresh().await;
    assert!(
        nl::env_uebernehmen(&st, &env_werte(), jetzt())
            .await
            .unwrap()
    );
    let k = st.kunde().await.unwrap();
    let t = k.texte();
    assert_eq!(t.heading, "Neues aus der Beispielpraxis");
    assert_eq!(t.intro, "Einmal im Monat das Wichtigste.");
    assert_eq!(t.button, "Dabei sein");
    assert_eq!(t.topic, "Praxis-Neuigkeiten");
    assert_eq!(k.akzentfarbe.as_deref(), Some("#aa2200"));
    assert_eq!(k.rueckmeldung(), vec!["bericht@example.test"]);
    assert_eq!(k.pruefadressen(), vec!["pruefer@example.test"]);
    assert_eq!(nl::einwilligung_version(&st).await.unwrap(), "2026-11");
}

#[tokio::test]
async fn ohne_werte_in_der_umgebung_gelten_die_standardtexte() {
    let st = testdb::fresh().await;
    // Auch ohne Eintrag in der Umgebung ist die Übernahme erledigt (Zeitstempel), die Standardtexte gelten.
    assert!(
        nl::env_uebernehmen(&st, &leere_env(), jetzt())
            .await
            .unwrap()
    );
    let k = st.kunde().await.unwrap();
    let d = Texts::default();
    let t = k.texte();
    assert_eq!(
        (t.heading, t.intro, t.button, t.topic),
        (d.heading, d.intro, d.button, d.topic)
    );
    assert_eq!(k.akzentfarbe, None);
    assert!(k.rueckmeldung().is_empty());
    assert!(k.pruefadressen().is_empty());
    assert_eq!(
        nl::einwilligung_version(&st).await.unwrap(),
        nl::STANDARD_EINWILLIGUNG
    );
    // Ein anderer Kunde bekommt nie etwas aus der Umgebung.
    let zweiter = newsletter::mandanten::anlegen(&st, "Zweiter Kunde", None, jetzt())
        .await
        .unwrap();
    let z = st.fuer(zweiter).kunde().await.unwrap();
    assert_eq!(z.texte().heading, Texts::default().heading);
}

#[tokio::test]
async fn aenderung_in_der_verwaltung_gilt_sofort_und_die_umgebung_nie_wieder() {
    let st = testdb::fresh().await;
    assert!(
        nl::env_uebernehmen(&st, &env_werte(), jetzt())
            .await
            .unwrap()
    );
    let schluessel = newsletter::schluessel::test_schluessel();
    let a = Angaben {
        ueberschrift: Some("Neue Überschrift".into()),
        pruefadressen: Some(String::new()),
        ..Angaben::default()
    };
    mandanten::angaben_setzen(&st, &a, &schluessel, None, jetzt())
        .await
        .unwrap();
    // Ohne Neustart: die nächste Abfrage sieht den neuen Wert; leer = zurück zum Standardtext bzw. keine Adresse.
    let k = st.kunde().await.unwrap();
    assert_eq!(k.texte().heading, "Neue Überschrift");
    assert!(k.pruefadressen().is_empty());
    // Ein späterer Start mit anderer (alter) Umgebung ändert nichts.
    let anders = EnvWerte {
        ueberschrift: "Alt".into(),
        pruefadressen: vec!["alt@example.test".into()],
        ..env_werte()
    };
    assert!(!nl::env_uebernehmen(&st, &anders, jetzt()).await.unwrap());
    let k = st.kunde().await.unwrap();
    assert_eq!(k.texte().heading, "Neue Überschrift");
    assert!(k.pruefadressen().is_empty());
}

#[tokio::test]
async fn update_nach_stufe_b_nimmt_die_werte_aus_newsletter_1_in_den_kunden() {
    // Stand nach Stufe B: Newsletter 1 hat die Werte der Umgebung schon, der erste Kunde fiel bisher dauerhaft
    // auf die Umgebung zurück und trägt selbst nichts. Das Update darf diese Texte nicht verlieren.
    let st = testdb::fresh().await;
    assert!(
        nl::env_uebernehmen(&st, &env_werte(), jetzt())
            .await
            .unwrap()
    );
    sqlx::query(
        "UPDATE mandanten SET angaben_uebernommen = NULL, ueberschrift = NULL, einleitung = NULL, knopf = NULL, \
         thema = NULL, akzentfarbe = NULL, rueckmeldung_an = NULL, pruefadressen = NULL WHERE id = 1",
    )
    .execute(st.pool())
    .await
    .unwrap();
    assert!(
        nl::env_uebernehmen(&st, &leere_env(), jetzt())
            .await
            .unwrap()
    );
    let k = st.kunde().await.unwrap();
    assert_eq!(k.texte().heading, "Neues aus der Beispielpraxis");
    assert_eq!(k.akzentfarbe.as_deref(), Some("#aa2200"));
    assert_eq!(k.pruefadressen(), vec!["pruefer@example.test"]);
}

#[tokio::test]
async fn schalter_der_installation_kommen_einmal_aus_der_umgebung_und_gelten_dann_sofort() {
    let st = testdb::fresh().await;
    let env = EnvInstallation {
        mcp_http: true,
        foto_quellen: vec!["https://chat.example.test".into()],
        proxys: "10.0.0.0/8, 203.0.113.7".into(),
    };
    assert!(installation::uebernehmen(&st, &env, jetzt()).await.unwrap());
    let i = Installation::laden(&st).await.unwrap();
    assert!(i.mcp_http());
    assert_eq!(i.foto_quellen(), vec!["https://chat.example.test"]);
    assert!(
        i.proxys()
            .contains("203.0.113.7".parse::<IpAddr>().unwrap())
    );
    // Private Netze gelten ohnehin automatisch: In der Verwaltung stehen nur die echten Zusätze.
    assert_eq!(i.proxys_zusatz_text(), "203.0.113.7");
    // Zweiter Start mit anderer Umgebung: nichts ändert sich.
    let anders = EnvInstallation {
        mcp_http: false,
        foto_quellen: vec![],
        proxys: String::new(),
    };
    assert!(
        !installation::uebernehmen(&st, &anders, jetzt())
            .await
            .unwrap()
    );
    assert!(Installation::laden(&st).await.unwrap().mcp_http());
    // Änderung in der Verwaltung: wirkt am laufenden Objekt, ohne Neustart, und überlebt ihn.
    let a = Aenderung {
        mcp_http: Some(false),
        foto_quellen: Some("https://chat.example.test, https://zweiter.example.test".into()),
        proxys: Some(String::new()),
        ..Default::default()
    };
    i.setzen(&st, &a, "https://news.example.test", None, jetzt())
        .await
        .unwrap();
    assert!(!i.mcp_http());
    assert_eq!(i.foto_quellen().len(), 2);
    assert!(
        !i.proxys()
            .contains("203.0.113.7".parse::<IpAddr>().unwrap())
    );
    let neu = Installation::laden(&st).await.unwrap();
    assert!(!neu.mcp_http());
    assert_eq!(neu.foto_quellen().len(), 2);
}

#[tokio::test]
async fn schalter_pruefen_eingaben() {
    let st = testdb::fresh().await;
    let i = Installation::laden(&st).await.unwrap();
    let an = Aenderung {
        mcp_http: Some(true),
        ..Aenderung::default()
    };
    // Der öffentliche Zugang geht über Tokens und Passwörter: nur mit https (außer lokal) und ohne Pfad.
    let e = i
        .setzen(&st, &an, "http://news.example.test", None, jetzt())
        .await
        .unwrap_err();
    assert!(e.contains("https"), "{e}");
    assert!(!i.mcp_http());
    let e = i
        .setzen(
            &st,
            &an,
            "https://news.example.test/unterordner",
            None,
            jetzt(),
        )
        .await
        .unwrap_err();
    assert!(e.contains("Pfad"), "{e}");
    i.setzen(&st, &an, "https://news.example.test", None, jetzt())
        .await
        .unwrap();
    assert!(i.mcp_http());
    for schlecht in [
        Aenderung {
            foto_quellen: Some("kein-link".into()),
            ..Aenderung::default()
        },
        Aenderung {
            proxys: Some("kein-netz".into()),
            ..Aenderung::default()
        },
    ] {
        assert!(
            i.setzen(&st, &schlecht, "https://news.example.test", None, jetzt())
                .await
                .is_err()
        );
    }
}

#[test]
fn proxy_netz_wird_automatisch_erkannt() {
    let p = TrustedProxies::automatisch(TrustedProxies::default());
    for privat in [
        "127.0.0.1",
        "10.0.3.4",
        "172.18.0.2",
        "192.168.1.5",
        "::1",
        "fd00::5",
    ] {
        assert!(p.contains(privat.parse().unwrap()), "{privat}");
    }
    for oeffentlich in ["8.8.8.8", "203.0.113.7", "2001:db8::1"] {
        assert!(!p.contains(oeffentlich.parse().unwrap()), "{oeffentlich}");
    }
    // Aus einem privaten Netz gilt X-Forwarded-For, direkt aus dem Internet nicht.
    let leser = p.client_ip("172.18.0.2".parse().unwrap(), ["198.51.100.9"]);
    assert_eq!(leser.to_string(), "198.51.100.9");
    let direkt = p.client_ip("203.0.113.7".parse().unwrap(), ["198.51.100.9"]);
    assert_eq!(direkt.to_string(), "203.0.113.7");
}
