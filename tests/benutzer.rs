//! Benutzer, Gruppen, Rechte, Sitzungen, Einrichtungslinks und Passkeys gegen eine echte MariaDB.
//! Das Gerät ist der virtuelle Authenticator `newsletter::passkey::testgeraet`.

#[path = "gemeinsam/aufbau.rs"]
mod aufbau;

use chrono::{DateTime, Duration, TimeZone, Utc};
use newsletter::benutzer::{self, RECHTE};
use newsletter::passkey::{self, Fehler, testgeraet};
use newsletter::store::{Store, StoreError, testdb};
use serde_json::Value;

fn t0() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 12, 4, 9, 0, 0).unwrap()
}

/// Benutzer ohne Passkey (Einladung offen).
async fn person(st: &Store, email: &str, name: &str, gruppen: &[&str]) -> u64 {
    benutzer::anlegen(st, email, name, gruppen, None, benutzer::link_ttl(), t0())
        .await
        .unwrap()
        .0
}

fn abgelehnt<T: std::fmt::Debug>(r: Result<T, Fehler>) -> String {
    match r {
        Err(Fehler::Abgelehnt(g)) => g,
        other => panic!("erwartet Ablehnung, bekam {other:?}"),
    }
}

#[tokio::test]
async fn standardgruppen_und_feste_rechte() {
    let st = testdb::fresh().await;
    let g = benutzer::roles(&st).await.unwrap();
    let namen: Vec<_> = g.iter().map(|g| g.name.as_str()).collect();
    assert_eq!(namen, ["Adresspflege", "Verwaltung"]);
    let verwaltung = g.iter().find(|g| g.name == "Verwaltung").unwrap();
    // Verwaltung hat alle Rechte der festen Liste.
    let alle: Vec<_> = RECHTE.iter().map(|(r, _)| r.to_string()).collect();
    let mut v = verwaltung.rights.clone();
    v.sort();
    let mut a = alle.clone();
    a.sort();
    assert_eq!(v, a);
    let pflege = g.iter().find(|g| g.name == "Adresspflege").unwrap();
    assert!(pflege.rights.contains(&"kontakte.lesen".to_string()));
    assert!(!pflege.rights.contains(&"benutzer.verwalten".to_string()));
    assert!(!pflege.rights.contains(&"versand.freigeben".to_string()));
    // Rechte für den Assistenten (OAuth-Scopes) stehen in der festen Liste.
    assert!(alle.contains(&"assistent.lesen".to_string()));
    assert!(alle.contains(&"assistent.versenden".to_string()));
}

#[tokio::test]
async fn passkey_anmelden_rechte_und_sperre() {
    let st = testdb::fresh().await;
    let rp = aufbau::rp("https://news.example.test");
    let (id, mut chef) =
        testgeraet::person(&st, &rp, "chef@example.test", "Chef", &["Verwaltung"], t0()).await;
    let (pflege, mut pg) = testgeraet::person(
        &st,
        &rp,
        "pflege@example.test",
        "Pflege",
        &["Adresspflege"],
        t0(),
    )
    .await;
    assert!(benutzer::benutzer(&st, id).await.unwrap().eingerichtet);
    assert_eq!(
        testgeraet::anmelden(&st, &rp, &mut chef, t0())
            .await
            .unwrap(),
        id
    );
    assert_eq!(
        testgeraet::anmelden(&st, &rp, &mut pg, t0()).await.unwrap(),
        pflege
    );
    let r = benutzer::rechte(&st, pflege).await.unwrap();
    assert!(r.contains(&"kontakte.lesen".to_string()));
    assert!(!r.contains(&"benutzer.verwalten".to_string()));

    benutzer::sperren(&st, pflege, Some(id), t0())
        .await
        .unwrap();
    assert!(!benutzer::aktiv(&st, pflege).await.unwrap());
    assert!(
        benutzer::rechte(&st, pflege).await.unwrap().is_empty(),
        "gesperrt: keine Rechte"
    );
    abgelehnt(testgeraet::anmelden(&st, &rp, &mut pg, t0()).await);
    // Ein unbekanntes Gerät kommt nicht hinein.
    let mut fremd = testgeraet::Geraet::neu(&rp.origin);
    let o = passkey::registrierung_beginnen(&st, &rp, id, None, t0())
        .await
        .unwrap();
    fremd.erzeugen(&o);
    abgelehnt(testgeraet::anmelden(&st, &rp, &mut fremd, t0()).await);
}

/// Die fünf Regeln aus thermoctl: Challenge nur vom Server, immer verbraucht, an ihren Zweck gebunden,
/// RP-ID und Ursprung aus der Konfiguration, zurückfallender Zähler endet die Anmeldung.
#[tokio::test]
async fn anmeldung_prueft_challenge_ursprung_signatur_und_zaehler() {
    let st = testdb::fresh().await;
    let rp = aufbau::rp("https://news.example.test");
    let (id, mut g) =
        testgeraet::person(&st, &rp, "chef@example.test", "Chef", &["Verwaltung"], t0()).await;

    // Selbst ausgedachte Challenge.
    let mut o = passkey::anmeldung_beginnen(&st, &rp, t0()).await.unwrap();
    o["challenge"] = Value::from("AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA");
    let c = g.holen(&o);
    abgelehnt(passkey::anmeldung_pruefen(&st, &rp, &c, t0()).await);

    // Einmal verwendbar.
    let o = passkey::anmeldung_beginnen(&st, &rp, t0()).await.unwrap();
    let c = g.holen(&o);
    assert_eq!(
        passkey::anmeldung_pruefen(&st, &rp, &c, t0())
            .await
            .unwrap(),
        id
    );
    abgelehnt(passkey::anmeldung_pruefen(&st, &rp, &c, t0()).await);

    // Abgelaufen nach 5 Minuten.
    let o = passkey::anmeldung_beginnen(&st, &rp, t0()).await.unwrap();
    let c = g.holen(&o);
    abgelehnt(passkey::anmeldung_pruefen(&st, &rp, &c, t0() + Duration::minutes(6)).await);

    // Fremder Ursprung: abgelehnt, und die Challenge ist danach verbraucht.
    let o = passkey::anmeldung_beginnen(&st, &rp, t0()).await.unwrap();
    g.origin = "https://boese.example.test".into();
    let c = g.holen(&o);
    abgelehnt(passkey::anmeldung_pruefen(&st, &rp, &c, t0()).await);
    g.origin = rp.origin.clone();
    let c = g.holen(&o);
    abgelehnt(passkey::anmeldung_pruefen(&st, &rp, &c, t0()).await);

    // Andere RP-ID (Phishing-Seite mit eigenem Namen).
    let mut o = passkey::anmeldung_beginnen(&st, &rp, t0()).await.unwrap();
    o["rpId"] = Value::from("boese.example.test");
    let c = g.holen(&o);
    abgelehnt(passkey::anmeldung_pruefen(&st, &rp, &c, t0()).await);

    // Challenge einer Registrierung taugt nicht zur Anmeldung.
    let o = passkey::registrierung_beginnen(&st, &rp, id, None, t0())
        .await
        .unwrap();
    let c = g.holen(&serde_json::json!({"challenge": o["challenge"], "rpId": rp.id}));
    abgelehnt(passkey::anmeldung_pruefen(&st, &rp, &c, t0()).await);

    // Falsche Signatur.
    let o = passkey::anmeldung_beginnen(&st, &rp, t0()).await.unwrap();
    let mut c = g.holen(&o);
    let mut sig = c["response"]["signature"].as_str().unwrap().to_string();
    sig.replace_range(10..12, if &sig[10..12] == "AA" { "BB" } else { "AA" });
    c["response"]["signature"] = Value::from(sig);
    abgelehnt(passkey::anmeldung_pruefen(&st, &rp, &c, t0()).await);

    // Geklonter Schlüssel: Zähler fällt zurück.
    assert!(testgeraet::anmelden(&st, &rp, &mut g, t0()).await.is_ok());
    g.schluessel[0].zaehler = 1;
    let grund = abgelehnt(testgeraet::anmelden(&st, &rp, &mut g, t0()).await);
    assert!(grund.contains("Zähler"), "{grund}");
}

#[tokio::test]
async fn einrichtungslink_einmal_gueltig_und_beendet_sitzungen() {
    let st = testdb::fresh().await;
    let rp = aufbau::rp("https://news.example.test");
    let (id, mut g) =
        testgeraet::person(&st, &rp, "r@example.test", "R", &["Verwaltung"], t0()).await;
    let (sitzung, _) = benutzer::sitzung_anlegen(&st, id, "192.0.2.1", t0())
        .await
        .unwrap();
    assert!(
        benutzer::link_anfordern(&st, "niemand@example.test", "192.0.2.1", t0())
            .await
            .unwrap()
            .is_none()
    );
    let (b, token) = benutzer::link_anfordern(&st, "R@example.test", "192.0.2.1", t0())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(b.id, id);
    // Abgelaufen nach 60 Minuten.
    assert!(matches!(
        benutzer::link_pruefen(&st, &token, t0() + Duration::minutes(61)).await,
        Err(StoreError::Expired)
    ));
    // Neues Gerät über den Link: weiterer Passkey, alte Sitzungen enden, alter Passkey bleibt.
    let mut neu = testgeraet::Geraet::neu(&rp.origin);
    testgeraet::einrichten(&st, &rp, &mut neu, &token, t0() + Duration::minutes(59)).await;
    assert!(
        benutzer::sitzung(&st, &sitzung, t0() + Duration::minutes(59))
            .await
            .unwrap()
            .is_none()
    );
    assert_eq!(passkey::liste(&st, id).await.unwrap().len(), 2);
    assert_eq!(
        testgeraet::anmelden(&st, &rp, &mut neu, t0())
            .await
            .unwrap(),
        id
    );
    assert_eq!(
        testgeraet::anmelden(&st, &rp, &mut g, t0()).await.unwrap(),
        id
    );
    // Einmal verwendbar.
    assert!(matches!(
        benutzer::link_pruefen(&st, &token, t0()).await,
        Err(StoreError::NotFound)
    ));
    // Challenge eines Links passt nicht zu einem anderen Link oder ohne Link.
    let (_, t2) = benutzer::link_anfordern(&st, "r@example.test", "192.0.2.1", t0())
        .await
        .unwrap()
        .unwrap();
    let (l2, _) = benutzer::link_pruefen(&st, &t2, t0()).await.unwrap();
    let o = passkey::registrierung_beginnen(&st, &rp, id, Some(l2), t0())
        .await
        .unwrap();
    let c = neu.erzeugen(&o);
    abgelehnt(passkey::registrierung_pruefen(&st, &rp, id, None, &c, t0()).await);
    // Gesperrt: Link gilt nicht mehr.
    person(&st, "chef@example.test", "Chef", &["Verwaltung"]).await;
    benutzer::sperren(&st, id, None, t0()).await.unwrap();
    assert!(benutzer::link_pruefen(&st, &t2, t0()).await.is_err());
}

#[tokio::test]
async fn neuer_benutzer_richtet_passkey_ueber_einladung_ein() {
    let st = testdb::fresh().await;
    let rp = aufbau::rp("https://news.example.test");
    let chef = person(&st, "chef@example.test", "Chef", &["Verwaltung"]).await;
    let (id, token) = benutzer::anlegen(
        &st,
        "neu@example.test",
        "Neu",
        &["Adresspflege"],
        Some(chef),
        benutzer::einladung_ttl(),
        t0(),
    )
    .await
    .unwrap();
    let token = token.expect("neues Konto bekommt einen Link");
    let b = benutzer::benutzer(&st, id).await.unwrap();
    assert!(!b.eingerichtet, "Einladung offen");
    // Einladung gilt 48 Stunden.
    assert!(
        benutzer::link_pruefen(&st, &token, t0() + Duration::hours(47))
            .await
            .is_ok()
    );
    let mut g = testgeraet::Geraet::neu(&rp.origin);
    testgeraet::einrichten(&st, &rp, &mut g, &token, t0()).await;
    assert!(benutzer::benutzer(&st, id).await.unwrap().eingerichtet);
    assert_eq!(
        testgeraet::anmelden(&st, &rp, &mut g, t0()).await.unwrap(),
        id
    );
    // Doppelte Adresse.
    let e = benutzer::anlegen(
        &st,
        "NEU@example.test",
        "X",
        &[],
        Some(chef),
        benutzer::einladung_ttl(),
        t0(),
    )
    .await
    .unwrap_err();
    assert!(matches!(e, StoreError::State(_)));
    // Protokoll ohne Adressen.
    let log = newsletter::audit::list(&st, &Default::default(), |_| true)
        .await
        .unwrap()
        .entries;
    assert!(
        log.iter()
            .any(|z| z.action == "benutzer.anlegen" && z.user_id == Some(chef))
    );
    assert!(
        log.iter()
            .any(|z| z.action == "benutzer.einrichten" && z.user_id == Some(id))
    );
    assert!(log.iter().all(|z| !z.details.contains("@")));
}

#[tokio::test]
async fn mehrere_passkeys_letzter_bleibt() {
    let st = testdb::fresh().await;
    let rp = aufbau::rp("https://news.example.test");
    let (id, mut g) =
        testgeraet::person(&st, &rp, "chef@example.test", "Chef", &["Verwaltung"], t0()).await;
    let (andere, _) =
        testgeraet::person(&st, &rp, "b@example.test", "B", &["Verwaltung"], t0()).await;
    // Zweiter Passkey aus der Sitzung (ohne Link).
    let o = passkey::registrierung_beginnen(&st, &rp, id, None, t0())
        .await
        .unwrap();
    assert_eq!(o["excludeCredentials"].as_array().unwrap().len(), 1);
    assert_eq!(o["authenticatorSelection"]["userVerification"], "required");
    let c = g.erzeugen(&o);
    let neu = passkey::registrierung_pruefen(&st, &rp, id, None, &c, t0())
        .await
        .unwrap();
    let zweiter = passkey::hinzufuegen(&st, &neu, "  Handy  ", t0())
        .await
        .unwrap();
    // Derselbe Passkey nicht zweimal.
    assert!(matches!(
        passkey::hinzufuegen(&st, &neu, "nochmal", t0()).await,
        Err(StoreError::State(_))
    ));
    let l = passkey::liste(&st, id).await.unwrap();
    assert_eq!(
        l.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(),
        ["Testgerät", "Handy"]
    );
    assert_eq!(
        testgeraet::anmelden(&st, &rp, &mut g, t0()).await.unwrap(),
        id
    );
    // Umbenennen: Länge geprüft, fremde Passkeys unerreichbar.
    passkey::umbenennen(&st, id, zweiter, "Handy privat", t0())
        .await
        .unwrap();
    assert!(matches!(
        passkey::umbenennen(&st, id, zweiter, &"x".repeat(65), t0()).await,
        Err(StoreError::State(_))
    ));
    assert!(matches!(
        passkey::umbenennen(&st, andere, zweiter, "meins", t0()).await,
        Err(StoreError::NotFound)
    ));
    assert!(matches!(
        passkey::entfernen(&st, andere, zweiter, t0()).await,
        Err(StoreError::NotFound)
    ));
    // Entfernen geht, bis einer übrig ist.
    let erster = l[0].id;
    passkey::entfernen(&st, id, erster, t0()).await.unwrap();
    match passkey::entfernen(&st, id, zweiter, t0()).await {
        Err(StoreError::State(t)) => assert_eq!(t, passkey::LETZTER),
        other => panic!("letzter Passkey: {other:?}"),
    }
    assert_eq!(passkey::liste(&st, id).await.unwrap().len(), 1);
    // Der entfernte Passkey meldet nicht mehr an, der verbliebene schon.
    let o = passkey::anmeldung_beginnen(&st, &rp, t0()).await.unwrap();
    let c = g.holen_mit(0, &o);
    abgelehnt(passkey::anmeldung_pruefen(&st, &rp, &c, t0()).await);
    assert_eq!(
        testgeraet::anmelden(&st, &rp, &mut g, t0()).await.unwrap(),
        id
    );
}

#[tokio::test]
async fn ohne_gruppe_keine_rechte() {
    let st = testdb::fresh().await;
    let id = person(&st, "leer@example.test", "Leer", &[]).await;
    assert!(benutzer::rechte(&st, id).await.unwrap().is_empty());
}

#[tokio::test]
async fn letzter_verwalter_nicht_sperrbar() {
    let st = testdb::fresh().await;
    let a = person(&st, "a@example.test", "A", &["Verwaltung"]).await;
    let e = benutzer::sperren(&st, a, Some(a), t0()).await.unwrap_err();
    assert!(matches!(e, StoreError::State(_)), "{e}");
    assert!(benutzer::aktiv(&st, a).await.unwrap());
    // Auch nicht, indem man ihm die letzte Gruppe mit benutzer.verwalten wegnimmt.
    let e = benutzer::set_person_roles(&st, a, &[], Some(a), t0())
        .await
        .unwrap_err();
    assert!(matches!(e, StoreError::State(_)), "{e}");
    // Auch nicht, indem man der Gruppe das Recht nimmt.
    let gid = benutzer::roles(&st)
        .await
        .unwrap()
        .into_iter()
        .find(|g| g.name == "Verwaltung")
        .unwrap()
        .id;
    let e = benutzer::set_role_rights(&st, gid, &["kontakte.lesen"], "web", Some(a), t0())
        .await
        .unwrap_err();
    assert!(matches!(e, StoreError::State(_)), "{e}");

    let b = person(&st, "b@example.test", "B", &["Verwaltung"]).await;
    // The superadmin may do more than anyone else: only a superadmin can lock them.
    let e = benutzer::sperren(&st, a, Some(b), t0()).await.unwrap_err();
    assert!(matches!(e, StoreError::Forbidden(_)), "{e}");
    benutzer::sperren(&st, a, None, t0()).await.unwrap();
    assert!(!benutzer::aktiv(&st, a).await.unwrap());
    let e = benutzer::sperren(&st, b, Some(b), t0()).await.unwrap_err();
    assert!(matches!(e, StoreError::State(_)));
    // Ohne handelnde Person (z. B. Kommandozeile) greift die Regel „letzter Verwalter“.
    let e = benutzer::sperren(&st, b, None, t0()).await.unwrap_err();
    assert!(
        matches!(&e, StoreError::State(t) if t.contains("niemanden mehr")),
        "{e}"
    );
    assert!(benutzer::aktiv(&st, b).await.unwrap());
}

#[tokio::test]
async fn selbst_sperren_auch_mit_zwei_verwaltern_abgelehnt() {
    let st = testdb::fresh().await;
    let a = person(&st, "a@example.test", "A", &["Verwaltung"]).await;
    let b = person(&st, "b@example.test", "B", &["Verwaltung"]).await;
    assert_eq!(benutzer::verwalter_ids(&st).await.unwrap(), [a, b]);
    let e = benutzer::sperren(&st, a, Some(a), t0()).await.unwrap_err();
    assert!(
        matches!(&e, StoreError::State(t) if t.contains("selbst")),
        "{e}"
    );
    assert!(benutzer::aktiv(&st, a).await.unwrap());
}

#[tokio::test]
async fn protokoll_nennt_namen_statt_nummern() {
    let st = testdb::fresh().await;
    let a = person(&st, "a@example.test", "Anna Admin", &["Verwaltung"]).await;
    benutzer::anlegen(
        &st,
        "p@example.test",
        "Paula Pflege",
        &["Adresspflege"],
        Some(a),
        benutzer::link_ttl(),
        t0(),
    )
    .await
    .unwrap();
    benutzer::create_role(&st, "Empfang", "", &[], "web", Some(a), t0())
        .await
        .unwrap();
    let z = newsletter::audit::list(&st, &Default::default(), |_| true)
        .await
        .unwrap()
        .entries;
    let objekt = |action: &str| {
        z.iter()
            .find(|z| z.action == action)
            .and_then(|z| z.object.as_ref()?.label.clone())
    };
    assert_eq!(objekt("benutzer.anlegen").as_deref(), Some("Paula Pflege"));
    assert_eq!(objekt("role.create").as_deref(), Some("Empfang"));
}

#[tokio::test]
async fn unbekanntes_recht_abgelehnt() {
    let st = testdb::fresh().await;
    let e = benutzer::create_role(&st, "Test", "", &["alles.duerfen"], "web", None, t0())
        .await
        .unwrap_err();
    assert!(matches!(e, StoreError::State(_)));
}

#[tokio::test]
async fn sitzung_laeuft_ab_und_endet() {
    let st = testdb::fresh().await;
    let id = person(&st, "s@example.test", "S", &["Verwaltung"]).await;
    let (token, csrf) = benutzer::sitzung_anlegen(&st, id, "192.0.2.1", t0())
        .await
        .unwrap();
    let s = benutzer::sitzung(&st, &token, t0() + Duration::minutes(5))
        .await
        .unwrap()
        .expect("gültig");
    assert_eq!(s.benutzer.id, id);
    assert_eq!(s.csrf, csrf);
    assert!(s.rechte.contains(&"benutzer.verwalten".to_string()));
    // Leerlauf: 8 Stunden nach der letzten Nutzung (hier um 0:05) ist Schluss; 7 Std 59 Min danach noch nicht.
    let zuletzt = t0() + Duration::minutes(5);
    assert!(
        benutzer::sitzung(
            &st,
            &token,
            zuletzt + Duration::hours(7) + Duration::minutes(59)
        )
        .await
        .unwrap()
        .is_some(),
        "nach 7 Std 59 Min ohne Nutzung noch angemeldet"
    );
    // Die Nutzung eben hat den Leerlauf verlängert; ab jetzt 8 Stunden und 1 Minute Pause.
    let zuletzt = zuletzt + Duration::hours(7) + Duration::minutes(59);
    assert!(
        benutzer::sitzung(
            &st,
            &token,
            zuletzt + Duration::hours(8) + Duration::minutes(1)
        )
        .await
        .unwrap()
        .is_none(),
        "nach 8 Std 1 Min ohne Nutzung abgemeldet"
    );

    let (token, _) = benutzer::sitzung_anlegen(&st, id, "192.0.2.1", t0())
        .await
        .unwrap();
    // Höchstdauer 24 Stunden, auch bei ständiger Nutzung (alle 4 Stunden).
    let mut t = t0();
    while t < t0() + Duration::hours(24) - Duration::hours(4) {
        t += Duration::hours(4);
        assert!(
            benutzer::sitzung(&st, &token, t).await.unwrap().is_some(),
            "{t}"
        );
    }
    assert!(
        benutzer::sitzung(
            &st,
            &token,
            t0() + Duration::hours(24) + Duration::minutes(1)
        )
        .await
        .unwrap()
        .is_none(),
        "nach 24 Stunden muss man sich neu anmelden"
    );

    let (token, _) = benutzer::sitzung_anlegen(&st, id, "192.0.2.1", t0())
        .await
        .unwrap();
    benutzer::sitzung_beenden(&st, &token).await.unwrap();
    assert!(
        benutzer::sitzung(&st, &token, t0())
            .await
            .unwrap()
            .is_none()
    );
    assert!(benutzer::sitzung(&st, "", t0()).await.unwrap().is_none());
}

#[tokio::test]
async fn sitzungsliste_und_aufraeumen_folgen_den_neuen_zeiten() {
    let st = testdb::fresh().await;
    let id = person(&st, "liste@example.test", "L", &["Verwaltung"]).await;
    let (alt, _) = benutzer::sitzung_anlegen(&st, id, "192.0.2.1", t0())
        .await
        .unwrap();
    let (neu, _) = benutzer::sitzung_anlegen(&st, id, "192.0.2.2", t0() + Duration::hours(1))
        .await
        .unwrap();
    let aktuell = benutzer::sitzung(&st, &neu, t0() + Duration::hours(1))
        .await
        .unwrap()
        .unwrap()
        .id;
    // Nach 7 Std 59 Min ohne Nutzung stehen beide in der Liste, nach 8 Std 1 Min nur die zuletzt benutzte.
    let liste = |t| benutzer::angemeldete_geraete(&st, id, aktuell, t);
    assert_eq!(
        liste(t0() + Duration::hours(7) + Duration::minutes(59))
            .await
            .unwrap()
            .len(),
        2
    );
    assert_eq!(
        liste(t0() + Duration::hours(8) + Duration::minutes(1))
            .await
            .unwrap()
            .len(),
        1,
        "die seit 8 Stunden ungenutzte Sitzung ist nicht mehr angemeldet"
    );
    // Eine neue Anmeldung räumt Sitzungen auf, die nur im Leerlauf abgelaufen sind (nicht erst nach 24 Stunden).
    let n = |st: &Store| {
        let pool = st.pool().clone();
        async move {
            sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM sessions WHERE user_id = ?")
                .bind(id)
                .fetch_one(&pool)
                .await
                .unwrap()
        }
    };
    assert_eq!(n(&st).await, 2);
    benutzer::sitzung_anlegen(&st, id, "192.0.2.3", t0() + Duration::hours(10))
        .await
        .unwrap();
    assert_eq!(
        n(&st).await,
        1,
        "beide alten Sitzungen sind im Leerlauf abgelaufen und weg, die neue bleibt"
    );
    assert!(
        benutzer::sitzung(&st, &alt, t0() + Duration::hours(10))
            .await
            .unwrap()
            .is_none()
    );
}

#[tokio::test]
async fn gesperrte_person_ist_trotz_langer_sitzung_sofort_draussen() {
    let st = testdb::fresh().await;
    let chef = person(&st, "chef.s@example.test", "C", &["Verwaltung"]).await;
    let id = person(&st, "gesperrt.s@example.test", "G", &["Verwaltung"]).await;
    let (token, _) = benutzer::sitzung_anlegen(&st, id, "192.0.2.1", t0())
        .await
        .unwrap();
    assert!(
        benutzer::sitzung(&st, &token, t0() + Duration::hours(6))
            .await
            .unwrap()
            .is_some()
    );
    benutzer::sperren(&st, id, Some(chef), t0() + Duration::hours(6))
        .await
        .unwrap();
    assert!(
        benutzer::sitzung(
            &st,
            &token,
            t0() + Duration::hours(6) + Duration::seconds(1)
        )
        .await
        .unwrap()
        .is_none(),
        "Sperren beendet die Sitzung sofort, auch nach Stunden"
    );
}

/// Ein neuer Passkey über den Link ist eine Wiederherstellung: verbundene Assistenten und ältere Links fallen weg.
#[tokio::test]
async fn neuer_passkey_per_link_trennt_assistenten_und_alte_links() {
    let st = testdb::fresh().await;
    let rp = aufbau::rp("https://news.example.test");
    let (id, mut g) =
        testgeraet::person(&st, &rp, "chef@example.test", "Chef", &["Verwaltung"], t0()).await;
    sqlx::query("INSERT INTO oauth_clients (id, name, redirect_uris, created_at) VALUES ('c', 'c', '[]', NOW(3))")
        .execute(st.pool())
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO oauth_tokens (token_hash, kind, family_id, client_id, user_id, resource, scope, created_at, expires_at) \
         VALUES (?, 'refresh', ?, 'c', ?, 'r', 's', NOW(3), NOW(3) + INTERVAL 1 DAY)",
    )
    .bind("a".repeat(64))
    .bind("f".repeat(43))
    .bind(id)
    .execute(st.pool())
    .await
    .unwrap();
    let link = || async {
        benutzer::link_anfordern(&st, "chef@example.test", "10.0.0.1", t0())
            .await
            .unwrap()
            .expect("Link")
            .1
    };
    let alt = link().await;
    let neu = link().await;
    testgeraet::einrichten(&st, &rp, &mut g, &neu, t0()).await;
    let offen: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM oauth_tokens WHERE revoked_at IS NULL")
            .fetch_one(st.pool())
            .await
            .unwrap();
    assert_eq!(offen, 0, "Assistent getrennt");
    assert!(benutzer::link_pruefen(&st, &alt, t0()).await.is_err());
}

/// Sitzungen enden nur über `benutzer::sitzungen_loeschen`: kein zweites `DELETE` unter `src/`.
#[test]
fn sitzungen_loescht_nur_eine_stelle() {
    fn lesen(ordner: &std::path::Path, treffer: &mut Vec<(String, String)>) {
        for eintrag in std::fs::read_dir(ordner).unwrap() {
            let pfad = eintrag.unwrap().path();
            if pfad.is_dir() {
                lesen(&pfad, treffer);
                continue;
            }
            let text = std::fs::read_to_string(&pfad).unwrap_or_default();
            // Die zuletzt begonnene Funktion vor jedem Treffer.
            let mut funktion = String::new();
            for zeile in text.lines() {
                if let Some((_, nach)) = zeile.split_once("fn ") {
                    funktion = nach.split(['(', '<']).next().unwrap().to_string();
                }
                if zeile.contains("DELETE FROM sessions") {
                    let datei = pfad.file_name().unwrap().to_string_lossy();
                    treffer.push((datei.into_owned(), funktion.clone()));
                }
            }
        }
    }
    let mut treffer = Vec::new();
    lesen(
        &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
        &mut treffer,
    );
    assert!(!treffer.is_empty());
    for t in &treffer {
        assert_eq!(
            t,
            &("benutzer.rs".to_string(), "sitzungen_loeschen".to_string()),
            "alle Treffer: {treffer:?}"
        );
    }
}

/// Jeder Anlass löscht die Zeile wirklich; dass die Sitzung nur nicht mehr gilt, genügt nicht.
#[tokio::test]
async fn beendete_sitzungen_stehen_nicht_mehr_in_der_tabelle() {
    let st = testdb::fresh().await;
    let a = person(&st, "a@example.test", "A", &["Verwaltung"]).await;
    let b = person(&st, "b@example.test", "B", &["Verwaltung"]).await;
    let anmelden = async |id| {
        benutzer::sitzung_anlegen(&st, id, "192.0.2.1", t0())
            .await
            .unwrap()
            .0
    };
    let zeilen = async |id: u64| -> i64 {
        sqlx::query_scalar("SELECT COUNT(*) FROM sessions WHERE user_id = ?")
            .bind(id)
            .fetch_one(st.pool())
            .await
            .unwrap()
    };
    let sql = async |abfrage: &'static str, id: u64| {
        sqlx::query(abfrage)
            .bind(id)
            .execute(st.pool())
            .await
            .unwrap();
    };

    // Beim Lesen abgelaufen.
    let token = anmelden(b).await;
    let spaeter = t0() + Duration::hours(9);
    assert!(
        benutzer::sitzung(&st, &token, spaeter)
            .await
            .unwrap()
            .is_none()
    );
    assert_eq!(zeilen(b).await, 0, "abgelaufen");

    // Neues Passwort: nur die genannte Sitzung bleibt.
    anmelden(b).await;
    anmelden(b).await;
    let behalten: u64 = sqlx::query_scalar("SELECT MAX(id) FROM sessions")
        .fetch_one(st.pool())
        .await
        .unwrap();
    let mut tx = st.pool().begin().await.unwrap();
    newsletter::anmeldung::passwort_speichern(&mut tx, b, None, Some(behalten))
        .await
        .unwrap();
    tx.commit().await.unwrap();
    assert_eq!(zeilen(b).await, 1, "neues Passwort");

    // Zweite Stufe vom Server aus abgeschaltet.
    benutzer::zweite_stufe_vom_server_aus(&st, b, t0())
        .await
        .unwrap();
    assert_eq!(zeilen(b).await, 0, "zweite Stufe aus");

    // A refused lock ends nobody's sessions.
    sql("UPDATE users SET superadmin = (id = ?)", a).await;
    anmelden(a).await;
    anmelden(b).await;
    assert!(benutzer::sperren(&st, a, Some(b), t0()).await.is_err());
    assert_eq!((zeilen(a).await, zeilen(b).await), (1, 1));
    benutzer::sperren(&st, b, Some(a), t0()).await.unwrap();
    assert_eq!(zeilen(b).await, 0, "gesperrt");
}

/// Sperren trennt auch die verbundenen Assistenten; nach dem Entsperren gelten sie nicht wieder.
#[tokio::test]
async fn sperren_widerruft_assistenten_zugang() {
    let st = testdb::fresh().await;
    let chef = person(&st, "chef.t@example.test", "C", &["Verwaltung"]).await;
    let id = person(&st, "assi.t@example.test", "A", &["Verwaltung"]).await;
    sqlx::query("INSERT INTO oauth_clients (id, name, redirect_uris, created_at) VALUES ('c', 'c', '[]', NOW(3))")
        .execute(st.pool())
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO oauth_tokens (token_hash, kind, family_id, client_id, user_id, resource, scope, created_at, expires_at) \
         VALUES (?, 'refresh', ?, 'c', ?, 'r', 's', NOW(3), NOW(3) + INTERVAL 1 DAY)",
    )
    .bind("b".repeat(64))
    .bind("g".repeat(43))
    .bind(id)
    .execute(st.pool())
    .await
    .unwrap();
    benutzer::sperren(&st, id, Some(chef), t0()).await.unwrap();
    let offen: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM oauth_tokens WHERE revoked_at IS NULL")
            .fetch_one(st.pool())
            .await
            .unwrap();
    assert_eq!(offen, 0, "Assistent getrennt");
}

/// Reading a page must not wait for a write (card 360BE715): "last used" is stored once a minute, so several requests of
/// one person do not queue up at the same row of the database.
#[tokio::test]
async fn session_reads_do_not_wait_for_each_other() {
    let st = testdb::fresh().await;
    let id = person(&st, "anna@example.test", "Anna", &["Verwaltung"]).await;
    let (token, _) = benutzer::sitzung_anlegen(&st, id, "192.0.2.1", t0())
        .await
        .unwrap();

    // Another request holds the row of the session.
    let mut other = st.pool().begin().await.unwrap();
    sqlx::query("SELECT id FROM sessions WHERE user_id = ? FOR UPDATE")
        .bind(id)
        .fetch_all(&mut *other)
        .await
        .unwrap();
    let read = benutzer::sitzung(&st, &token, t0() + Duration::seconds(59));
    let s = tokio::time::timeout(std::time::Duration::from_secs(5), read)
        .await
        .expect("reading the session waits for another request");
    assert!(s.unwrap().is_some());
    other.rollback().await.unwrap();

    // After a minute the time is stored: from here on the eight hours count.
    let used = t0() + Duration::minutes(1);
    benutzer::sitzung(&st, &token, used).await.unwrap().unwrap();
    let later = used + benutzer::sitzung_leerlauf();
    assert!(
        benutzer::sitzung(&st, &token, later)
            .await
            .unwrap()
            .is_some()
    );
}

/// A person whose access comes through a newsletter group only, or who has no access at all, is not made a member of
/// the first newsletter at the next start.
#[tokio::test]
async fn removed_newsletter_membership_stays_removed_after_restart() {
    use newsletter::people::{self, Action};
    let st = newsletter::store::testdb::fresh().await;
    let now = chrono::Utc::now();
    for sql in [
        "INSERT INTO mandanten (id, name, kennung) VALUES (2, 'Beispielverein', 'verein'), (3, 'Beispielladen', 'laden')",
        "INSERT INTO users (id, email, name, superadmin) VALUES (90, 'chef@example.test', 'Chef', 1), \
         (91, 'former@example.test', 'Former', 0)",
        "INSERT INTO mandant_mitglieder (mandant_id, user_id) VALUES (1, 90)",
    ] {
        sqlx::query(sql).execute(st.pool()).await.unwrap();
    }
    let invite = chrono::Duration::days(1);
    let (mia, _) = newsletter::benutzer::anlegen(
        &st.fuer(2),
        "mia@example.test",
        "Mia",
        &["Adresspflege"],
        Some(90),
        invite,
        now,
    )
    .await
    .unwrap();
    newsletter::benutzer::anlegen(
        &st.fuer(2),
        "noah@example.test",
        "Noah",
        &["Verwaltung"],
        Some(90),
        invite,
        now,
    )
    .await
    .unwrap();
    let group = newsletter::newsletter_groups::create(&st, "Gruppe", "web", Some(90), now)
        .await
        .unwrap();
    newsletter::newsletter_groups::assign(&st, 3, Some(group), "web", Some(90), now)
        .await
        .unwrap();
    let roles = vec!["Adresspflege".to_string()];
    let through_group = Action::GroupRoles { group, roles };
    people::change(&st, mia, &through_group, Some(90), "web", now)
        .await
        .unwrap();
    let remove = Action::Remove {
        customer: 2,
        block: false,
    };
    people::change(&st, mia, &remove, Some(90), "web", now)
        .await
        .unwrap();

    st.migrate().await.unwrap(); // every start and every update

    let members = |user: u64| {
        let st = &st;
        async move {
            sqlx::query_scalar::<_, u64>(
                "SELECT mandant_id FROM mandant_mitglieder WHERE user_id = ? ORDER BY mandant_id",
            )
            .bind(user)
            .fetch_all(st.pool())
            .await
            .unwrap()
        }
    };
    assert_eq!(members(mia).await, Vec::<u64>::new());
    // No access and not marked as placed: the state migration 0092 leaves for somebody who lost the last access
    // before the update. Nobody is added to a newsletter at a start.
    assert_eq!(members(91).await, Vec::<u64>::new());
    // Marked at this start, so a way back to 0.29.0 does not add the person either.
    let placed: bool = sqlx::query_scalar("SELECT placed FROM users WHERE id = 91")
        .fetch_one(st.pool())
        .await
        .unwrap();
    assert!(placed);
}

/// Whoever loses the last access stays gone after the next start: through a cleared group role, a deleted group, or
/// (managing all newsletters) the removal from the only one.
#[tokio::test]
async fn a_person_without_any_access_left_stays_removed_after_restart() {
    use newsletter::people::{self, Action};
    let st = newsletter::store::testdb::fresh().await;
    let now = chrono::Utc::now();
    let invite = chrono::Duration::days(1);
    for sql in [
        "INSERT INTO mandanten (id, name, kennung) VALUES (2, 'Beispielverein', 'verein'), (3, 'Beispielladen', 'laden')",
        "INSERT INTO users (id, email, name, superadmin) VALUES (90, 'chef@example.test', 'Chef', 1)",
        "INSERT INTO mandant_mitglieder (mandant_id, user_id) VALUES (1, 90)",
    ] {
        sqlx::query(sql).execute(st.pool()).await.unwrap();
    }
    let person = async |email: &str| {
        newsletter::benutzer::anlegen(
            &st.fuer(2),
            email,
            "Mia",
            &["Verwaltung"],
            Some(90),
            invite,
            now,
        )
        .await
        .unwrap()
        .0
    };
    // Stays at newsletter 2 as its manager.
    person("noah@example.test").await;
    let group = async |name: &str| {
        let g = newsletter::newsletter_groups::create(&st, name, "web", Some(90), now)
            .await
            .unwrap();
        newsletter::newsletter_groups::assign(&st, 3, Some(g), "web", Some(90), now)
            .await
            .unwrap();
        g
    };
    let through_group = async |id: u64, group: u64, roles: &[&str]| {
        let roles = roles.iter().map(|r| r.to_string()).collect();
        let action = Action::GroupRoles { group, roles };
        people::change(&st, id, &action, Some(90), "web", now)
            .await
            .unwrap();
    };
    let leave_2 = async |id: u64| {
        let action = Action::Remove {
            customer: 2,
            block: false,
        };
        people::change(&st, id, &action, Some(90), "web", now)
            .await
            .unwrap();
    };

    let cleared = person("cleared@example.test").await;
    let first = group("Erste").await;
    through_group(cleared, first, &["Adresspflege"]).await;
    leave_2(cleared).await;
    through_group(cleared, first, &[]).await;

    let dropped = person("dropped@example.test").await;
    let second = group("Zweite").await;
    through_group(dropped, second, &["Adresspflege"]).await;
    leave_2(dropped).await;
    newsletter::newsletter_groups::delete(&st, second, "web", Some(90), now)
        .await
        .unwrap();

    let manages_all = person("superadmin@example.test").await;
    sqlx::query("UPDATE users SET superadmin = 1 WHERE id = ?")
        .bind(manages_all)
        .execute(st.pool())
        .await
        .unwrap();
    leave_2(manages_all).await;

    let listed = async |id: u64| -> Vec<u64> {
        sqlx::query_scalar("SELECT newsletter_id FROM newsletter_members WHERE user_id = ?")
            .bind(id)
            .fetch_all(st.pool())
            .await
            .unwrap()
    };
    st.migrate().await.unwrap(); // every start and every update
    for (id, how) in [
        (cleared, "group roles cleared"),
        (dropped, "group deleted"),
        (manages_all, "removed, manages all newsletters"),
    ] {
        assert_eq!(listed(id).await, Vec::<u64>::new(), "{how}");
    }
}

/// Somebody who already reappeared (member of the only newsletter, no access): „Entfernen“ there only blocks. Who
/// manages all newsletters takes the person off that list by adding another newsletter and removing the first.
#[tokio::test]
async fn a_reappeared_person_leaves_the_list_through_a_second_newsletter() {
    use newsletter::people::{self, Action, Outcome};
    let st = newsletter::store::testdb::fresh().await;
    let now = chrono::Utc::now();
    for sql in [
        "INSERT INTO mandanten (id, name, kennung) VALUES (2, 'Beispielverein', 'verein')",
        "INSERT INTO users (id, email, name, superadmin) VALUES (90, 'chef@example.test', 'Chef', 1), \
         (91, 'ben@example.test', 'Ben', 0)",
        "INSERT INTO mandant_mitglieder (mandant_id, user_id) VALUES (1, 90), (1, 91)",
    ] {
        sqlx::query(sql).execute(st.pool()).await.unwrap();
    }
    let change = async |action: Action| {
        people::change(&st, 91, &action, Some(90), "web", now)
            .await
            .unwrap()
    };
    let remove = || Action::Remove {
        customer: 1,
        block: false,
    };
    assert!(matches!(change(remove()).await, Outcome::LastCustomer(_)));
    let add = Action::Add {
        customer: 2,
        roles: Vec::new(),
    };
    change(add).await;
    assert!(matches!(change(remove()).await, Outcome::Saved));
    st.migrate().await.unwrap();
    let memberships: Vec<u64> =
        sqlx::query_scalar("SELECT mandant_id FROM mandant_mitglieder WHERE user_id = 91")
            .fetch_all(st.pool())
            .await
            .unwrap();
    assert_eq!(memberships, vec![2]);
}
