//! Import from Mailchimp against a real MariaDB (TEST_DATABASE_URL). All data is invented.

use chrono::{DateTime, NaiveDateTime, TimeZone, Utc};
use chrono_tz::Tz;
use newsletter::import::{self, Art, Bericht, Gelesen, Optionen, TagCount, TagRights};
use newsletter::store::{Contact, SignupInput, Store, testdb};

fn t0() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 12, 3, 10, 0, 0).unwrap()
}

fn ts(s: &str) -> Option<NaiveDateTime> {
    Some(NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M:%S").unwrap())
}

const ANGEMELDET: &str =
    "Email Address,First Name,OPTIN_TIME,OPTIN_IP,CONFIRM_TIME,CONFIRM_IP,TAGS";
const ABGEMELDET: &str =
    "Email Address,OPTIN_TIME,OPTIN_IP,CONFIRM_TIME,CONFIRM_IP,UNSUB_TIME,UNSUB_REASON";
const BEREINIGT: &str = "Email Address,OPTIN_TIME,CONFIRM_TIME,CLEAN_TIME,CLEAN_CAMPAIGN_TITLE";

fn datei(art: Art, kopf: &str, zeilen: &[&str]) -> Gelesen {
    let mut s = format!("{kopf}\n");
    for z in zeilen {
        s.push_str(z);
        s.push('\n');
    }
    import::lesen(art, &format!("{}.csv", art.name()), s.as_bytes(), Tz::UTC).unwrap()
}

fn opt(ausfuehren: bool) -> Optionen {
    Optionen {
        einwilligung_version: "mailchimp-import".into(),
        ohne_bestaetigung_ueberspringen: false,
        ausfuehren,
        umfang: newsletter::permissions::Scope::All,
        ziel: None,
        tags: TagRights::ALL,
    }
}

async fn lauf(st: &Store, d: Vec<Gelesen>) -> Bericht {
    import::importieren(st, d, &opt(true), t0()).await.unwrap()
}

async fn k(st: &Store, email: &str) -> Contact {
    st.contact_by_email(email).await.unwrap()
}

async fn anzahl(st: &Store) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM contacts")
        .fetch_one(st.pool())
        .await
        .unwrap()
}

/// Subscribed through our own form, confirmed at time `bestaetigt`.
async fn formular(st: &Store, email: &str, bestaetigt: Option<DateTime<Utc>>) -> Contact {
    let tok = st
        .signup(&SignupInput {
            email: email.into(),
            source: "website".into(),
            consent_version: "2026-12".into(),
            ip: "198.51.100.1".into(),
            now: bestaetigt.unwrap_or_else(t0) - chrono::Duration::minutes(5),
        })
        .await
        .unwrap()
        .unwrap()
        .0;
    match bestaetigt {
        Some(t) => st.confirm(&tok, t, "198.51.100.2").await.unwrap(),
        None => k(st, email).await,
    }
}

fn n(m: &std::collections::BTreeMap<String, u64>, k: &str) -> u64 {
    m.get(k).copied().unwrap_or(0)
}

fn drei_dateien() -> Vec<Gelesen> {
    vec![
        datei(
            Art::Angemeldet,
            ANGEMELDET,
            &[
                "anna@example.test,Anna,2024-01-02 03:04:05,192.0.2.1,2024-01-02 03:10:00,192.0.2.2,",
                "ohne-bestaetigung@example.test,Ohne,2024-02-01 08:00:00,192.0.2.3,,,",
            ],
        ),
        datei(
            Art::Abgemeldet,
            ABGEMELDET,
            &[
                "bert@example.test,2023-01-01 00:00:00,192.0.2.4,2023-01-01 00:05:00,192.0.2.5,2025-03-04 05:06:07,",
            ],
        ),
        datei(
            Art::Bereinigt,
            BEREINIGT,
            &["clara@example.test,2022-01-01 00:00:00,2022-01-01 00:01:00,2025-06-07 08:09:10,"],
        ),
    ]
}

#[tokio::test]
async fn neue_kontakte_mit_nachweis_und_token() {
    let st = testdb::fresh().await;
    let b = lauf(&st, drei_dateien()).await;
    assert!(b.gespeichert);
    assert_eq!(
        (
            n(&b.neu, "subscribed"),
            n(&b.neu, "unsubscribed"),
            n(&b.neu, "cleaned")
        ),
        (2, 1, 1)
    );
    assert_eq!(b.ohne_bestaetigungszeit, 1);
    assert_eq!((b.unveraendert, b.doppelte), (0, 0));
    let a = k(&st, "anna@example.test").await;
    assert_eq!(a.status, "subscribed");
    assert_eq!(a.source, "mailchimp-import");
    assert_eq!(a.consent_text_version.as_deref(), Some("mailchimp-import"));
    assert_eq!(a.signup_at, ts("2024-01-02 03:04:05"));
    assert_eq!(a.signup_ip.as_deref(), Some("192.0.2.1"));
    assert_eq!(a.confirmed_at, ts("2024-01-02 03:10:00"));
    assert_eq!(a.confirm_ip.as_deref(), Some("192.0.2.2"));
    assert_eq!(a.unsubscribe_token.as_ref().map(String::len), Some(43));
    let o = k(&st, "ohne-bestaetigung@example.test").await;
    assert_eq!((o.status.as_str(), o.confirmed_at), ("subscribed", None));
    let bert = k(&st, "bert@example.test").await;
    assert_eq!(bert.status, "unsubscribed");
    assert_eq!(bert.unsubscribed_at, ts("2025-03-04 05:06:07"));
    assert_eq!(bert.confirmed_at, ts("2023-01-01 00:05:00"));
    let c = k(&st, "clara@example.test").await;
    assert_eq!(c.status, "cleaned");
    assert_eq!(c.unsubscribed_at, ts("2025-06-07 08:09:10"));
    for e in ["anna", "ohne-bestaetigung", "bert", "clara"] {
        let c = k(&st, &format!("{e}@example.test")).await;
        assert!(c.unsubscribe_token.is_some(), "{e}: Abmelde-Token");
        assert_eq!(c.confirm_expires_at, None, "{e}: kein Bestätigungslink");
    }
    let confirm: Option<String> = sqlx::query_scalar("SELECT MAX(confirm_token) FROM contacts")
        .fetch_one(st.pool())
        .await
        .unwrap();
    assert_eq!(confirm, None);
}

#[tokio::test]
async fn ohne_bestaetigung_ueberspringen() {
    let st = testdb::fresh().await;
    let mut o = opt(true);
    o.ohne_bestaetigung_ueberspringen = true;
    let b = import::importieren(&st, drei_dateien(), &o, t0())
        .await
        .unwrap();
    assert_eq!(n(&b.neu, "subscribed"), 1);
    assert_eq!(b.ohne_bestaetigungszeit, 1);
    assert_eq!(b.uebersprungen.len(), 1);
    assert_eq!(b.uebersprungen[0].adresse, "o…@example.test");
    assert_eq!(b.uebersprungen[0].zeile, 3);
    assert!(
        st.contact_by_email("ohne-bestaetigung@example.test")
            .await
            .is_err()
    );
}

#[tokio::test]
async fn doppelte_ueber_dateien_hinweg_inaktiv_gewinnt() {
    let st = testdb::fresh().await;
    let b = lauf(
        &st,
        vec![
            datei(
                Art::Angemeldet,
                ANGEMELDET,
                &[
                    "dora@example.test,D,2024-01-01 00:00:00,,2024-01-01 00:01:00,,",
                    " DORA@example.test ,D,2023-01-01 00:00:00,,2023-01-01 00:01:00,,",
                    "emil@example.test,E,2024-01-01 00:00:00,,2024-01-01 00:01:00,,",
                ],
            ),
            datei(
                Art::Bereinigt,
                BEREINIGT,
                &["Emil@Example.test,,,2025-01-01 00:00:00,"],
            ),
        ],
    )
    .await;
    assert_eq!(b.doppelte, 2);
    assert_eq!((n(&b.neu, "subscribed"), n(&b.neu, "cleaned")), (1, 1));
    assert_eq!(
        k(&st, "dora@example.test").await.signup_at,
        ts("2023-01-01 00:00:00")
    );
    assert_eq!(k(&st, "emil@example.test").await.status, "cleaned");
    assert_eq!(anzahl(&st).await, 2);
}

#[tokio::test]
async fn in_der_datenbank_inaktiv_wird_nie_aktiv() {
    let st = testdb::fresh().await;
    let c = formular(&st, "weg@example.test", Some(t0())).await;
    st.unsubscribe(c.unsubscribe_token.as_deref().unwrap(), t0())
        .await
        .unwrap();
    let vorher = k(&st, "weg@example.test").await;
    sqlx::query(
        "INSERT INTO contacts (email, status, source, unsubscribe_token) VALUES ('kaputt@example.test', 'cleaned', 'test', 'tttttttttttttttttttttttttttttttttttttttttt1')",
    )
    .execute(st.pool())
    .await
    .unwrap();
    let b = lauf(
        &st,
        vec![datei(
            Art::Angemeldet,
            ANGEMELDET,
            &[
                "weg@example.test,W,2027-01-01 00:00:00,,2027-01-01 00:01:00,,",
                "kaputt@example.test,K,2027-01-01 00:00:00,,2027-01-01 00:01:00,,",
            ],
        )],
    )
    .await;
    assert_eq!(b.unveraendert, 2);
    assert!(b.geaendert.is_empty(), "{b:?}");
    assert_eq!(k(&st, "weg@example.test").await, vorher);
    assert_eq!(k(&st, "kaputt@example.test").await.status, "cleaned");
}

#[tokio::test]
async fn aktiv_wird_inaktiv_ausser_nach_abmeldung_neu_bestaetigt() {
    let st = testdb::fresh().await;
    let frueh = Utc.with_ymd_and_hms(2025, 1, 1, 0, 0, 0).unwrap();
    let spaet = Utc.with_ymd_and_hms(2025, 9, 1, 0, 0, 0).unwrap();
    formular(&st, "frueh@example.test", Some(frueh)).await;
    formular(&st, "spaet@example.test", Some(spaet)).await;
    formular(&st, "wartet@example.test", None).await;
    formular(&st, "frueh-bereinigt@example.test", Some(frueh)).await;
    let b = lauf(
        &st,
        vec![
            datei(
                Art::Abgemeldet,
                ABGEMELDET,
                &[
                    "frueh@example.test,,,,,2025-06-01 00:00:00,",
                    "spaet@example.test,,,,,2025-06-01 00:00:00,",
                    "wartet@example.test,,,,,2025-06-01 00:00:00,",
                ],
            ),
            datei(
                Art::Bereinigt,
                BEREINIGT,
                &["frueh-bereinigt@example.test,,,2025-06-01 00:00:00,"],
            ),
        ],
    )
    .await;
    assert_eq!(k(&st, "frueh@example.test").await.status, "unsubscribed");
    assert_eq!(
        k(&st, "frueh@example.test").await.unsubscribed_at,
        ts("2025-06-01 00:00:00")
    );
    assert_eq!(k(&st, "spaet@example.test").await.status, "subscribed");
    assert_eq!(k(&st, "wartet@example.test").await.status, "unsubscribed");
    assert_eq!(
        k(&st, "frueh-bereinigt@example.test").await.status,
        "cleaned"
    );
    assert_eq!(b.aktiv_geblieben, 1);
    assert_eq!(n(&b.geaendert, "subscribed -> unsubscribed"), 1);
    assert_eq!(n(&b.geaendert, "pending -> unsubscribed"), 1);
    assert_eq!(n(&b.geaendert, "subscribed -> cleaned"), 1);
    assert_eq!(b.unveraendert, 1);
    // the waiting contact's confirmation link is invalid
    let w = k(&st, "wartet@example.test").await;
    assert_eq!(w.confirm_expires_at, None);
}

#[tokio::test]
async fn wartend_wird_angemeldet_angemeldet_behaelt_nachweis() {
    let st = testdb::fresh().await;
    formular(&st, "wartet@example.test", None).await;
    let dabei = formular(&st, "dabei@example.test", Some(t0())).await;
    let b = lauf(
        &st,
        vec![datei(
            Art::Angemeldet,
            ANGEMELDET,
            &[
                "wartet@example.test,W,2024-01-01 00:00:00,192.0.2.7,2024-01-01 00:01:00,192.0.2.8,",
                "dabei@example.test,D,2024-01-01 00:00:00,192.0.2.7,2024-01-01 00:01:00,192.0.2.8,",
            ],
        )],
    )
    .await;
    assert_eq!(n(&b.geaendert, "pending -> subscribed"), 1);
    assert_eq!(b.unveraendert, 1);
    let w = k(&st, "wartet@example.test").await;
    assert_eq!(w.status, "subscribed");
    assert_eq!(w.source, "mailchimp-import");
    assert_eq!(w.confirmed_at, ts("2024-01-01 00:01:00"));
    assert_eq!(w.confirm_ip.as_deref(), Some("192.0.2.8"));
    assert_eq!(w.confirm_expires_at, None);
    assert_eq!(k(&st, "dabei@example.test").await, dabei, "Nachweis bleibt");
}

#[tokio::test]
async fn abgemeldet_wird_durch_bereinigt_bereinigt() {
    let st = testdb::fresh().await;
    let c = formular(&st, "weg@example.test", Some(t0())).await;
    st.unsubscribe(c.unsubscribe_token.as_deref().unwrap(), t0())
        .await
        .unwrap();
    let b = lauf(
        &st,
        vec![datei(
            Art::Bereinigt,
            BEREINIGT,
            &["weg@example.test,,,2025-01-01 00:00:00,"],
        )],
    )
    .await;
    assert_eq!(n(&b.geaendert, "unsubscribed -> cleaned"), 1);
    let w = k(&st, "weg@example.test").await;
    assert_eq!(w.status, "cleaned");
    assert_eq!(
        w.unsubscribed_at,
        c.unsubscribed_at.or(ts("2026-12-03 10:00:00"))
    );
}

#[tokio::test]
async fn zweiter_lauf_aendert_nichts() {
    let st = testdb::fresh().await;
    formular(
        &st,
        "spaet@example.test",
        Some(Utc.with_ymd_and_hms(2025, 9, 1, 0, 0, 0).unwrap()),
    )
    .await;
    let mut d = drei_dateien();
    d.push(datei(
        Art::Abgemeldet,
        ABGEMELDET,
        &["spaet@example.test,,,,,2025-06-01 00:00:00,"],
    ));
    lauf(&st, d.clone()).await;
    let vorher: Vec<Contact> = alle(&st).await;
    let b = lauf(&st, d).await;
    assert!(b.neu.values().all(|&v| v == 0), "{b:?}");
    assert!(b.geaendert.is_empty(), "{b:?}");
    assert_eq!(b.unveraendert, 5);
    assert_eq!(alle(&st).await, vorher);
}

async fn alle(st: &Store) -> Vec<Contact> {
    let mut v = vec![];
    let mails: Vec<String> = sqlx::query_scalar("SELECT email FROM contacts ORDER BY id")
        .fetch_all(st.pool())
        .await
        .unwrap();
    for m in mails {
        v.push(k(st, &m).await);
    }
    v
}

#[tokio::test]
async fn trockenlauf_schreibt_nichts_und_zaehlt_gleich() {
    let st = testdb::fresh().await;
    formular(&st, "wartet@example.test", None).await;
    let mut d = drei_dateien();
    d.push(datei(
        Art::Angemeldet,
        ANGEMELDET,
        &["wartet@example.test,W,2024-01-01 00:00:00,,2024-01-01 00:01:00,,"],
    ));
    let vorher = alle(&st).await;
    let mut tr = import::importieren(&st, d.clone(), &opt(false), t0())
        .await
        .unwrap();
    assert!(!tr.gespeichert);
    assert_eq!(alle(&st).await, vorher, "Trockenlauf ändert nichts");
    let echt = lauf(&st, d).await;
    tr.gespeichert = true;
    assert_eq!(tr, echt);
    assert!(tr.text().contains("gespeichert"));
}

#[tokio::test]
async fn bericht_als_text() {
    let st = testdb::fresh().await;
    let b = import::importieren(&st, drei_dateien(), &opt(false), t0())
        .await
        .unwrap();
    let t = b.text();
    assert!(t.contains("Trockenlauf – nichts gespeichert"), "{t}");
    // Administration and assistant show the text too: no switch of the subcommand in it.
    assert!(!t.contains("--"), "{t}");
    assert!(
        t.contains("angemeldet.csv") && t.contains("ohne Bestätigungszeit"),
        "{t}"
    );
    let b = lauf(&st, drei_dateien()).await;
    let t = b.text();
    assert!(
        !t.contains("Trockenlauf") && t.contains("Gespeichert"),
        "{t}"
    );
}

#[tokio::test]
async fn fehler_mitten_im_lauf_speichert_nichts() {
    let st = testdb::fresh().await;
    let mut d = drei_dateien();
    // An address the database rejects (too long), after several valid lines.
    let lang = format!("{}@example.test", "x".repeat(300));
    let z = import::Zeile {
        email: lang,
        ..d[2].zeilen[0].clone()
    };
    d[2].zeilen.push(z);
    assert!(import::importieren(&st, d, &opt(true), t0()).await.is_err());
    assert_eq!(anzahl(&st).await, 0, "alles oder nichts");
}

// ---------------------------------------------------------------- Export as Mailchimp delivers it

const EXPORT_ZIP: &[u8] = include_bytes!("fixtures/mailchimp/audience_export.zip");
const BERLIN: Tz = chrono_tz::Europe::Berlin;

#[test]
fn zip_aus_mailchimp_wird_direkt_gelesen() {
    let e = import::zip_lesen("export.zip", EXPORT_ZIP, BERLIN).unwrap();
    let je: Vec<(Art, u64)> = e.dateien.iter().map(|g| (g.art, g.gelesen)).collect();
    assert_eq!(
        je,
        [
            (Art::Angemeldet, 3),
            (Art::Abgemeldet, 1),
            (Art::Bereinigt, 1)
        ]
    );
    assert_eq!(
        e.dateien[0].datei,
        "subscribed_email_audience_export_0a1b2c3d4e.csv"
    );
    let anna = &e.dateien[0].zeilen[0];
    assert_eq!(anna.email, "zip-anna@example.test");
    assert_eq!(anna.optin_at, ts("2024-07-01 10:00:00"));
    assert_eq!(anna.confirm_ip.as_deref(), Some("192.0.2.32"));
    assert_eq!(e.dateien[1].zeilen[0].inaktiv_at, ts("2025-02-01 09:00:00"));
    assert_eq!(e.dateien[2].zeilen[0].inaktiv_at, ts("2025-05-01 08:00:00"));
    // Never subscribed and SMS data are not imported, but named.
    let aus = e.ausgelassen.join("\n");
    assert_eq!(e.ausgelassen.len(), 2, "{aus}");
    assert!(
        aus.contains("nonsubscribed_email_audience_export_"),
        "{aus}"
    );
    assert!(aus.contains("SMS/"), "{aus}");
}

#[test]
fn zip_unkomprimiert_mit_bom() {
    let daten = include_bytes!("fixtures/mailchimp/audience_export_gespeichert.zip");
    let e = import::zip_lesen("export.zip", daten, BERLIN).unwrap();
    assert_eq!((e.dateien.len(), e.dateien[0].zeilen.len()), (1, 3));
}

const SUBSCRIBED: &str = "subscribed_email_audience_export_0a1b2c3d4e.csv";

/// Patches one byte of a header field of the first entry, in its local and central header.
fn patch_first_entry(local: usize, central: usize, change: impl Fn(&mut u8)) -> Vec<u8> {
    let mut zip = EXPORT_ZIP.to_vec();
    let directory = zip.windows(4).position(|w| w == b"PK\x01\x02").unwrap();
    change(&mut zip[local]);
    change(&mut zip[directory + central]);
    zip
}

#[test]
fn zip_entry_over_50_mb_is_rejected() {
    use std::io::Write;
    let mut w = zip::ZipWriter::new(std::io::Cursor::new(vec![]));
    w.start_file(SUBSCRIBED, zip::write::SimpleFileOptions::default())
        .unwrap();
    w.write_all(&vec![b'a'; 50 * 1024 * 1024 + 1]).unwrap();
    let zip = w.finish().unwrap().into_inner();
    let f = import::zip_lesen("x.zip", &zip, BERLIN).unwrap_err();
    assert_eq!(f, format!("x.zip: {SUBSCRIBED}: größer als 50 MB"));
}

#[test]
fn zip_with_password_is_rejected() {
    let zip = patch_first_entry(6, 8, |flags| *flags |= 1);
    let f = import::zip_lesen("x.zip", &zip, BERLIN).unwrap_err();
    assert_eq!(f, "x.zip: mit Kennwort geschützt");
}

#[test]
fn zip_with_wrong_checksum_is_rejected() {
    let zip = patch_first_entry(14, 16, |crc| *crc ^= 0xff);
    let f = import::zip_lesen("x.zip", &zip, BERLIN).unwrap_err();
    assert_eq!(
        f,
        format!("x.zip: {SUBSCRIBED}: beschädigt (Prüfsumme falsch)")
    );
}

#[test]
fn zip_with_unsupported_method_names_its_number() {
    let zip = patch_first_entry(8, 10, |method| *method = 12);
    let f = import::zip_lesen("x.zip", &zip, BERLIN).unwrap_err();
    assert_eq!(
        f,
        format!("x.zip: {SUBSCRIBED}: Packverfahren 12 nicht unterstützt")
    );
}

/// ADR 20.12.2026: ZIP is read and written by the `zip` crate only.
#[test]
fn cargo_toml_has_no_direct_flate2() {
    let manifest = include_str!("../Cargo.toml");
    assert!(!manifest.lines().any(|l| l.starts_with("flate2")));
}

#[test]
fn zip_fehler_sind_verstaendlich() {
    let f = import::zip_lesen("x.zip", b"Email Address\n", BERLIN).unwrap_err();
    assert!(f.contains("x.zip") && f.contains("kein ZIP"), "{f}");
    let unbekannt = include_bytes!("fixtures/mailchimp/audience_export_unbekannt.zip");
    let f = import::zip_lesen("x.zip", unbekannt, BERLIN).unwrap_err();
    assert!(f.contains("kontakte.csv"), "{f}");
    // Damaged content and a truncated file abort.
    let mut kaputt = EXPORT_ZIP.to_vec();
    kaputt[120] ^= 0xff;
    assert!(import::zip_lesen("x.zip", &kaputt, BERLIN).is_err());
    for n in 0..EXPORT_ZIP.len() {
        assert!(
            import::zip_lesen("x.zip", &EXPORT_ZIP[..n], BERLIN).is_err(),
            "{n}"
        );
    }
}

#[test]
fn datei_im_falschen_feld_wird_abgelehnt() {
    for spalte in ["UNSUB_TIME", "CLEAN_TIME"] {
        let daten = format!("Email Address,{spalte}\nfalsch@example.test,2025-01-01 10:00:00\n");
        let f = import::lesen(Art::Angemeldet, "d.csv", daten.as_bytes(), BERLIN).unwrap_err();
        assert!(f.contains("d.csv") && f.contains(spalte), "{f}");
    }
}

#[test]
fn kopfzeile_deutsch_und_fehlende_pflichtspalte() {
    for name in ["E-Mail-Adresse", "E-Mail Address"] {
        let daten = format!("{name},Vorname\ndeutsch@example.test,D\n");
        let g = import::lesen(Art::Angemeldet, "d.csv", daten.as_bytes(), BERLIN).unwrap();
        assert_eq!(g.zeilen.len(), 1, "{name}");
    }
    let daten = b"Mail;Vorname\nx@example.test;X\n";
    let f = import::lesen(Art::Angemeldet, "d.csv", daten, BERLIN).unwrap_err();
    assert!(
        f.contains("Email Address") && f.contains("Mail;Vorname"),
        "{f}"
    );
    // Without a header line an address is at the top: it does not appear in the message.
    let daten = b"geheim@example.test,X\n";
    let f = import::lesen(Art::Angemeldet, "d.csv", daten, BERLIN).unwrap_err();
    assert!(!f.contains("geheim"), "{f}");
}

// ---------------------------------------------------------------- Tags and more columns

/// The export quotes each tag inside the cell: `"A","B"`.
const WITH_TAGS: &str =
    "Email Address,First Name,MEMBER_RATING,OPTIN_TIME,OPTIN_IP,CONFIRM_TIME,CONFIRM_IP,TAGS";

fn tagged(rows: &[&str]) -> Vec<Gelesen> {
    vec![datei(Art::Angemeldet, WITH_TAGS, rows)]
}

/// (tag name, origin) of a person, by name.
async fn tags_of(st: &Store, email: &str) -> Vec<(String, String)> {
    sqlx::query_as(
        "SELECT t.name, ct.herkunft FROM contact_tags ct JOIN tags t ON t.id = ct.tag_id \
         JOIN contacts c ON c.id = ct.contact_id WHERE c.email_norm = ? ORDER BY t.name",
    )
    .bind(email)
    .fetch_all(st.pool())
    .await
    .unwrap()
}

fn count(b: &Bericht, name: &str) -> TagCount {
    b.tags
        .iter()
        .find(|t| t.name == name)
        .unwrap_or_else(|| panic!("{name}: {b:?}"))
        .clone()
}

async fn table(st: &Store, q: &'static str) -> i64 {
    sqlx::query_scalar(q).fetch_one(st.pool()).await.unwrap()
}

const ROWS: [&str; 3] = [
    r#"a@example.test,Anna,2,2024-01-01 10:00:00,192.0.2.1,2024-01-01 10:01:00,192.0.2.2,"""Kurse"",""Vortrag, abends""""#,
    r#"b@example.test,Bert,,,,,,"""kurse"",""Kurse""""#,
    "c@example.test,,,,,,,",
];

#[tokio::test]
async fn tags_are_counted_in_the_dry_run_and_created_on_import() {
    let st = testdb::fresh().await;
    let dry = import::importieren(&st, tagged(&ROWS), &opt(false), t0())
        .await
        .unwrap();
    let kurse = count(&dry, "Kurse");
    assert_eq!((kurse.people, kurse.added, kurse.created), (2, 2, true));
    assert_eq!(count(&dry, "Vortrag, abends").people, 1);
    assert_eq!(
        table(&st, "SELECT COUNT(*) FROM tags").await,
        0,
        "dry run writes nothing"
    );

    let real = lauf(&st, tagged(&ROWS)).await;
    assert_eq!(real.tags, dry.tags);
    assert_eq!(
        tags_of(&st, "a@example.test").await,
        [
            ("Kurse".to_string(), "import".to_string()),
            ("Vortrag, abends".into(), "import".into())
        ]
    );
    assert_eq!(tags_of(&st, "b@example.test").await.len(), 1);
    // Not entered by the person, so no entry of its own. The tag still filters the subscribers.
    assert_eq!(table(&st, "SELECT COUNT(*) FROM tag_anmeldungen").await, 0);
    let ids: Vec<u64> = sqlx::query_scalar("SELECT id FROM tags")
        .fetch_all(st.pool())
        .await
        .unwrap();
    let audience = st
        .tag_counts(&newsletter::versand::TagSet::legacy(&ids, false), None)
        .await
        .unwrap();
    assert_eq!((audience.recipients, audience.without_proof), (2, 0));
}

#[tokio::test]
async fn columns_are_named_taken_over_or_not() {
    let st = testdb::fresh().await;
    let b = import::importieren(&st, tagged(&ROWS), &opt(false), t0())
        .await
        .unwrap();
    let fields: Vec<(&str, u64)> = b
        .fields
        .iter()
        .map(|f| (f.column.as_str(), f.people))
        .collect();
    assert_eq!(
        fields,
        [
            ("OPTIN_TIME", 1),
            ("OPTIN_IP", 1),
            ("CONFIRM_TIME", 1),
            ("CONFIRM_IP", 1)
        ]
    );
    assert_eq!(b.ignored_columns, ["First Name", "MEMBER_RATING"]);
    let text = b.text();
    for part in ["Kurse (neu): 2", "OPTIN_IP", "First Name, MEMBER_RATING"] {
        assert!(text.contains(part), "{part}: {text}");
    }
}

#[tokio::test]
async fn second_import_adds_tags_and_empty_proof_without_overwriting() {
    let st = testdb::fresh().await;
    lauf(
        &st,
        tagged(&["d@example.test,D,,2024-01-01 10:00:00,,,,Alt"]),
    )
    .await;
    let before = k(&st, "d@example.test").await;
    let rows = [
        "d@example.test,D,,2025-05-05 10:00:00,192.0.2.7,2024-01-01 10:01:00,192.0.2.8,\"Alt,Neu\"",
    ];
    let dry = import::importieren(&st, tagged(&rows), &opt(false), t0())
        .await
        .unwrap();
    assert_eq!(dry.supplemented, 1);
    let b = lauf(&st, tagged(&rows)).await;
    assert_eq!((b.unveraendert, b.supplemented), (1, 1));
    assert_eq!((count(&b, "Alt").added, count(&b, "Neu").added), (0, 1));
    let after = k(&st, "d@example.test").await;
    assert_eq!(after.signup_at, before.signup_at, "existing values stay");
    assert_eq!(after.signup_ip.as_deref(), Some("192.0.2.7"));
    assert_eq!(after.confirm_ip.as_deref(), Some("192.0.2.8"));
    assert_eq!(after.status, "subscribed");
    assert_eq!(after.unsubscribed_at, None);
    let again = lauf(&st, tagged(&rows)).await;
    assert_eq!(again.supplemented, 0);
    assert_eq!(k(&st, "d@example.test").await, after);
}

#[tokio::test]
async fn proof_of_another_origin_is_not_mixed_with_mailchimp() {
    let st = testdb::fresh().await;
    let before = formular(&st, "web@example.test", Some(t0())).await;
    let b = lauf(
        &st,
        tagged(&["web@example.test,W,,2020-01-01 10:00:00,192.0.2.9,,,"]),
    )
    .await;
    assert_eq!(b.supplemented, 0);
    assert_eq!(k(&st, "web@example.test").await, before);
}

#[tokio::test]
async fn unsubscribed_and_withdrawn_get_no_tags() {
    let st = testdb::fresh().await;
    let c = formular(&st, "weg@example.test", Some(t0())).await;
    st.unsubscribe(c.unsubscribe_token.as_deref().unwrap(), t0())
        .await
        .unwrap();
    lauf(&st, tagged(&["r@example.test,R,,,,,,Kurse"])).await;
    // The person entered the tag themselves once and left again (or staff removed it by hand).
    sqlx::query("DELETE FROM contact_tags")
        .execute(st.pool())
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO tag_anmeldungen (mandant_id, tag_id, tag_name, email, token, einwilligung_version, quelle, \
         signup_at, expires_at, confirmed_at, widerrufen_at) SELECT mandant_id, id, name, 'r@example.test', \
         'rrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrr', 'v', 'website', '2025-01-01', '2025-02-01', '2025-01-02', \
         '2025-03-01' FROM tags",
    )
    .execute(st.pool())
    .await
    .unwrap();
    let mut d = tagged(&[
        "r@example.test,R,,,,,,Kurse",
        "weg@example.test,W,,,,,,Kurse",
    ]);
    d.push(datei(
        Art::Abgemeldet,
        "Email Address,TAGS",
        &["x@example.test,Kurse"],
    ));
    let b = lauf(&st, d).await;
    assert_eq!(
        (count(&b, "Kurse").people, count(&b, "Kurse").added),
        (3, 0)
    );
    assert_eq!(table(&st, "SELECT COUNT(*) FROM contact_tags").await, 0);
}

#[tokio::test]
async fn without_the_rights_tags_stay_out_and_the_report_says_so() {
    let st = testdb::fresh().await;
    lauf(&st, tagged(&["e@example.test,E,,,,,,Alt"])).await;
    let mut o = opt(true);
    o.tags = TagRights {
        set: true,
        create: false,
    };
    let b = import::importieren(
        &st,
        tagged(&["f@example.test,F,,,,,,\"Alt,Neu\""]),
        &o,
        t0(),
    )
    .await
    .unwrap();
    assert!(count(&b, "Alt").blocked.is_none());
    assert_eq!(count(&b, "Alt").added, 1);
    assert!(count(&b, "Neu").blocked.is_some());
    assert_eq!(table(&st, "SELECT COUNT(*) FROM tags").await, 1);
    o.tags = TagRights {
        set: false,
        create: false,
    };
    let b = import::importieren(&st, tagged(&["g@example.test,G,,,,,,Alt"]), &o, t0())
        .await
        .unwrap();
    assert!(count(&b, "Alt").blocked.is_some());
    assert_eq!(tags_of(&st, "g@example.test").await, []);
    assert_eq!(
        k(&st, "g@example.test").await.status,
        "subscribed",
        "addresses still come"
    );
}

// ---------------------------------------------------------------- size limits

const MANY_ROWS: &str = "die Datei hat zu viele Zeilen. Ein Import nimmt höchstens 400.000 Zeilen; bitte in kleinere Dateien aufteilen";

fn rows(n: usize) -> String {
    format!("Email Address\n{}", "x\n".repeat(n))
}

fn zip_of(entries: &[(&str, &str)]) -> Vec<u8> {
    use std::io::Write;
    let mut w = zip::ZipWriter::new(std::io::Cursor::new(vec![]));
    for (name, content) in entries {
        w.start_file(*name, zip::write::SimpleFileOptions::default())
            .unwrap();
        w.write_all(content.as_bytes()).unwrap();
    }
    w.finish().unwrap().into_inner()
}

/// Reading is linear: 100,000 rows take a moment even in a debug build.
#[test]
fn many_rows_are_read_quickly_with_their_line_numbers() {
    let csv = rows(100_000);
    let started = std::time::Instant::now();
    let g = import::lesen(Art::Angemeldet, "a.csv", csv.as_bytes(), Tz::UTC).unwrap();
    let took = started.elapsed();
    assert!(took.as_secs() < 5, "{took:?}");
    assert_eq!(g.uebersprungen.last().unwrap().zeile, 100_001);
}

#[test]
fn a_file_with_more_than_400_000_rows_is_rejected() {
    let ok = import::lesen(Art::Angemeldet, "a.csv", rows(400_000).as_bytes(), Tz::UTC).unwrap();
    assert_eq!(ok.gelesen, 400_000);
    let f = import::lesen(Art::Angemeldet, "a.csv", rows(400_001).as_bytes(), Tz::UTC).unwrap_err();
    assert_eq!(f, format!("a.csv: {MANY_ROWS}"));
}

#[test]
fn the_row_limit_counts_all_files_of_one_import() {
    let half = rows(200_001);
    let zip = zip_of(&[(SUBSCRIBED, &half), ("unsubscribed_x.csv", &half)]);
    let f = import::zip_lesen("x.zip", &zip, BERLIN).unwrap_err();
    assert_eq!(f, format!("x.zip: {MANY_ROWS}"));
}

#[test]
fn the_unpacked_size_limit_counts_all_files_in_the_zip() {
    let big = format!("Email Address\n{}\n", "a".repeat(30 * 1024 * 1024));
    let zip = zip_of(&[(SUBSCRIBED, &big), ("unsubscribed_x.csv", &big)]);
    let f = import::zip_lesen("x.zip", &zip, BERLIN).unwrap_err();
    assert_eq!(
        f,
        "x.zip: die Dateien im ZIP sind entpackt zusammen größer als 50 MB; bitte einzeln und in kleineren Teilen importieren"
    );
}

/// Card A4AC80AD: preview and recipient list name a state with the same word.
#[tokio::test]
async fn preview_names_states_like_the_recipient_list() {
    let st = testdb::fresh().await;
    formular(&st, "open@example.test", None).await;
    let text = lauf(
        &st,
        vec![
            datei(
                Art::Angemeldet,
                ANGEMELDET,
                &["open@example.test,O,2024-01-01 00:00:00,,2024-01-01 00:01:00,,"],
            ),
            datei(
                Art::Bereinigt,
                BEREINIGT,
                &["gone@example.test,,,2025-01-01 00:00:00,"],
            ),
        ],
    )
    .await
    .text();
    assert!(text.contains("unbestätigt → angemeldet"), "{text}");
    assert!(text.contains("dauerhaft ausgeschlossen: 1"), "{text}");
}
