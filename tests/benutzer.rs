//! Benutzer, Gruppen, Rechte, Sitzungen und Passwort-Reset gegen eine echte MariaDB.

use chrono::{DateTime, Duration, TimeZone, Utc};
use newsletter::benutzer::{self, RECHTE};
use newsletter::store::{StoreError, testdb};

fn t0() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 12, 4, 9, 0, 0).unwrap()
}

const PW: &str = "richtig-langes-passwort";

#[tokio::test]
async fn standardgruppen_und_feste_rechte() {
    let st = testdb::fresh().await;
    let g = benutzer::gruppen(&st).await.unwrap();
    let namen: Vec<_> = g.iter().map(|g| g.name.as_str()).collect();
    assert_eq!(namen, ["Adresspflege", "Verwaltung"]);
    let verwaltung = g.iter().find(|g| g.name == "Verwaltung").unwrap();
    // Verwaltung hat alle Rechte der festen Liste.
    let alle: Vec<_> = RECHTE.iter().map(|(r, _)| r.to_string()).collect();
    let mut v = verwaltung.rechte.clone();
    v.sort();
    let mut a = alle.clone();
    a.sort();
    assert_eq!(v, a);
    let pflege = g.iter().find(|g| g.name == "Adresspflege").unwrap();
    assert!(pflege.rechte.contains(&"kontakte.lesen".to_string()));
    assert!(!pflege.rechte.contains(&"benutzer.verwalten".to_string()));
    assert!(!pflege.rechte.contains(&"versand.freigeben".to_string()));
    // Rechte für den Assistenten (OAuth-Scopes) stehen in der festen Liste.
    assert!(alle.contains(&"assistent.lesen".to_string()));
    assert!(alle.contains(&"assistent.versenden".to_string()));
}

#[tokio::test]
async fn passwort_pruefen_rechte_und_sperre() {
    let st = testdb::fresh().await;
    let id = benutzer::anlegen_mit_passwort(&st, "chef@example.test", "Chef", PW, &["Verwaltung"])
        .await
        .unwrap();
    let pflege =
        benutzer::anlegen_mit_passwort(&st, "pflege@example.test", "Pflege", PW, &["Adresspflege"])
            .await
            .unwrap();
    let b = benutzer::pruefe_passwort(&st, "Chef@Example.test", PW)
        .await
        .unwrap()
        .expect("richtiges Passwort");
    assert_eq!(b.id, id);
    assert!(
        benutzer::pruefe_passwort(&st, "chef@example.test", "falsch-falsch-falsch")
            .await
            .unwrap()
            .is_none()
    );
    assert!(
        benutzer::pruefe_passwort(&st, "niemand@example.test", PW)
            .await
            .unwrap()
            .is_none()
    );
    let r = benutzer::rechte(&st, pflege).await.unwrap();
    assert!(r.contains(&"kontakte.lesen".to_string()));
    assert!(!r.contains(&"benutzer.verwalten".to_string()));
    assert!(benutzer::aktiv(&st, pflege).await.unwrap());

    benutzer::sperren(&st, pflege, Some(id), t0())
        .await
        .unwrap();
    assert!(!benutzer::aktiv(&st, pflege).await.unwrap());
    assert!(
        benutzer::rechte(&st, pflege).await.unwrap().is_empty(),
        "gesperrt: keine Rechte"
    );
    assert!(
        benutzer::pruefe_passwort(&st, "pflege@example.test", PW)
            .await
            .unwrap()
            .is_none()
    );
}

#[tokio::test]
async fn ohne_gruppe_keine_rechte() {
    let st = testdb::fresh().await;
    let id = benutzer::anlegen_mit_passwort(&st, "leer@example.test", "Leer", PW, &[])
        .await
        .unwrap();
    assert!(benutzer::rechte(&st, id).await.unwrap().is_empty());
}

#[tokio::test]
async fn letzter_verwalter_nicht_sperrbar() {
    let st = testdb::fresh().await;
    let a = benutzer::anlegen_mit_passwort(&st, "a@example.test", "A", PW, &["Verwaltung"])
        .await
        .unwrap();
    let e = benutzer::sperren(&st, a, Some(a), t0()).await.unwrap_err();
    assert!(matches!(e, StoreError::State(_)), "{e}");
    assert!(benutzer::aktiv(&st, a).await.unwrap());
    // Auch nicht, indem man ihm die letzte Gruppe mit benutzer.verwalten wegnimmt.
    let e = benutzer::gruppen_setzen(&st, a, &[], Some(a), t0())
        .await
        .unwrap_err();
    assert!(matches!(e, StoreError::State(_)), "{e}");
    // Auch nicht, indem man der Gruppe das Recht nimmt.
    let gid = benutzer::gruppen(&st)
        .await
        .unwrap()
        .into_iter()
        .find(|g| g.name == "Verwaltung")
        .unwrap()
        .id;
    let e = benutzer::gruppe_rechte_setzen(&st, gid, &["kontakte.lesen"], Some(a), t0())
        .await
        .unwrap_err();
    assert!(matches!(e, StoreError::State(_)), "{e}");

    let b = benutzer::anlegen_mit_passwort(&st, "b@example.test", "B", PW, &["Verwaltung"])
        .await
        .unwrap();
    benutzer::sperren(&st, a, Some(b), t0()).await.unwrap();
    assert!(!benutzer::aktiv(&st, a).await.unwrap());
    let e = benutzer::sperren(&st, b, Some(b), t0()).await.unwrap_err();
    assert!(matches!(e, StoreError::State(_)));
}

#[tokio::test]
async fn unbekanntes_recht_abgelehnt() {
    let st = testdb::fresh().await;
    let e = benutzer::gruppe_anlegen(&st, "Test", "", &["alles.duerfen"], None, t0())
        .await
        .unwrap_err();
    assert!(matches!(e, StoreError::State(_)));
}

#[tokio::test]
async fn sitzung_laeuft_ab_und_endet() {
    let st = testdb::fresh().await;
    let id = benutzer::anlegen_mit_passwort(&st, "s@example.test", "S", PW, &["Verwaltung"])
        .await
        .unwrap();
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
    // Leerlauf: 30 Minuten nach der letzten Nutzung ist Schluss (hier: 5 + 31).
    assert!(
        benutzer::sitzung(&st, &token, t0() + Duration::minutes(36))
            .await
            .unwrap()
            .is_none()
    );

    let (token, _) = benutzer::sitzung_anlegen(&st, id, "192.0.2.1", t0())
        .await
        .unwrap();
    // Höchstdauer 12 Stunden, auch bei ständiger Nutzung.
    let mut t = t0();
    while t < t0() + Duration::hours(12) - Duration::minutes(20) {
        t += Duration::minutes(20);
        assert!(benutzer::sitzung(&st, &token, t).await.unwrap().is_some());
    }
    assert!(
        benutzer::sitzung(
            &st,
            &token,
            t0() + Duration::hours(12) + Duration::minutes(1)
        )
        .await
        .unwrap()
        .is_none()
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
async fn reset_link_einmal_60_minuten_und_beendet_sitzungen() {
    let st = testdb::fresh().await;
    let id = benutzer::anlegen_mit_passwort(&st, "r@example.test", "R", PW, &["Verwaltung"])
        .await
        .unwrap();
    let (sitzung, _) = benutzer::sitzung_anlegen(&st, id, "192.0.2.1", t0())
        .await
        .unwrap();
    assert!(
        benutzer::reset_anfordern(&st, "niemand@example.test", "192.0.2.1", t0())
            .await
            .unwrap()
            .is_none()
    );
    let (b, token) = benutzer::reset_anfordern(&st, "R@example.test", "192.0.2.1", t0())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(b.id, id);
    // Zu kurzes Passwort.
    let e = benutzer::reset_einloesen(&st, &token, "kurz", t0())
        .await
        .unwrap_err();
    assert!(matches!(e, StoreError::State(_)));
    // Abgelaufen nach 60 Minuten.
    let e = benutzer::reset_einloesen(
        &st,
        &token,
        "neues-langes-passwort",
        t0() + Duration::minutes(61),
    )
    .await
    .unwrap_err();
    assert!(matches!(e, StoreError::Expired));
    let (_, token) = benutzer::reset_anfordern(&st, "r@example.test", "192.0.2.1", t0())
        .await
        .unwrap()
        .unwrap();
    benutzer::reset_einloesen(
        &st,
        &token,
        "neues-langes-passwort",
        t0() + Duration::minutes(59),
    )
    .await
    .unwrap();
    assert!(
        benutzer::sitzung(&st, &sitzung, t0() + Duration::minutes(59))
            .await
            .unwrap()
            .is_none()
    );
    assert!(
        benutzer::pruefe_passwort(&st, "r@example.test", "neues-langes-passwort")
            .await
            .unwrap()
            .is_some()
    );
    // Einmal verwendbar.
    let e = benutzer::reset_einloesen(
        &st,
        &token,
        "noch-ein-passwort-1",
        t0() + Duration::minutes(59),
    )
    .await
    .unwrap_err();
    assert!(matches!(e, StoreError::NotFound));
}

#[tokio::test]
async fn neuer_benutzer_ohne_passwort_bekommt_link() {
    let st = testdb::fresh().await;
    let chef =
        benutzer::anlegen_mit_passwort(&st, "chef@example.test", "Chef", PW, &["Verwaltung"])
            .await
            .unwrap();
    let (id, token) = benutzer::anlegen(
        &st,
        "neu@example.test",
        "Neu",
        &["Adresspflege"],
        Some(chef),
        t0(),
    )
    .await
    .unwrap();
    assert!(
        benutzer::pruefe_passwort(&st, "neu@example.test", "")
            .await
            .unwrap()
            .is_none()
    );
    benutzer::reset_einloesen(&st, &token, "mein-eigenes-passwort", t0())
        .await
        .unwrap();
    let b = benutzer::pruefe_passwort(&st, "neu@example.test", "mein-eigenes-passwort")
        .await
        .unwrap()
        .unwrap();
    assert_eq!(b.id, id);
    // Doppelte Adresse.
    let e = benutzer::anlegen(&st, "NEU@example.test", "X", &[], Some(chef), t0())
        .await
        .unwrap_err();
    assert!(matches!(e, StoreError::State(_)));
    // Protokoll ohne Adressen.
    let log = benutzer::protokoll(&st, 50).await.unwrap();
    assert!(
        log.iter()
            .any(|z| z.action == "benutzer.anlegen" && z.user_id == Some(chef))
    );
    assert!(log.iter().all(|z| !z.details.contains("@")));
}
