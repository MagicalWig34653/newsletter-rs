//! Mehrfach-Newsletter Stufe B (Konzept `docs/konzept/mehrfach-newsletter.md`, Abschnitte 2 und 3): Tabellen
//! `newsletters` und `abos`, Übernahme des Bestands als „Newsletter 1“, Prüfzahlen, Spiegel, Rückweg.
//! Echte MariaDB (`TEST_DATABASE_URL`), Datenbank im Stand von Migration 0020 mit erfundenen Altdaten.

use chrono::{TimeZone, Utc};
use newsletter::newsletter::{self as nl, EnvWerte};
use newsletter::store::{SignupInput, Store, testdb};
use sqlx::mysql::{MySqlPool, MySqlPoolOptions};

/// Datenbank im Stand von 0020 (so, wie sie vor dem Update auf dem Server steht), mit Altdaten.
async fn alte_datenbank() -> (String, MySqlPool) {
    let url = testdb::fresh_url().await;
    let pool = MySqlPoolOptions::new()
        .max_connections(4)
        .connect(&url)
        .await
        .unwrap();
    sqlx::migrate!("./migrations")
        .run_to(20, &pool)
        .await
        .expect("Migrationen bis 0020");
    altdaten(&pool).await;
    (url, pool)
}

async fn ausfuehren(pool: &MySqlPool, sql: &str) {
    sqlx::raw_sql(sqlx::AssertSqlSafe(sql.to_string()))
        .execute(pool)
        .await
        .unwrap_or_else(|e| panic!("{e}: {sql}"));
}

/// Zwei Kunden, Empfänger in allen Zuständen mit Tokens und Nachweisen, Versände mit Sendungen.
async fn altdaten(pool: &MySqlPool) {
    ausfuehren(
        pool,
        "UPDATE mandanten SET ueberschrift = 'Neues aus der Beispielpraxis', akzentfarbe = '#0054a3', \
           pruefadressen = 'pruefer@example.test' WHERE id = 1;
         INSERT INTO mandanten (id, name, kennung) VALUES (2, 'Zweiter Kunde', 'zweiter');
         INSERT INTO contacts (id, mandant_id, email, status, source, consent_text_version, signup_at, signup_ip,
             confirmed_at, confirm_ip, unsubscribed_at, confirm_token, confirm_expires_at, unsubscribe_token,
             request_at, request_ip, request_source, request_consent_version, request_email) VALUES
          (1, 1, 'a@example.test', 'subscribed', 'website', '2026-12', '2026-11-01 10:00:00.123', '192.0.2.1',
             '2026-11-01 10:05:00.456', '192.0.2.2', NULL, NULL, NULL, 'U1111111111111111111111111111111111111111aa',
             NULL, NULL, NULL, NULL, NULL),
          (2, 1, 'b@example.test', 'pending', 'import', '2026-12', '2026-12-01 08:00:00', '192.0.2.3',
             NULL, NULL, NULL, 'C2222222222222222222222222222222222222222aa', '2026-12-08 08:00:00',
             'U2222222222222222222222222222222222222222aa', '2026-12-01 08:00:00', '192.0.2.3', 'import', '2026-12', NULL),
          (3, 1, 'c@example.test', 'unsubscribed', 'website', '2026-12', '2026-10-01 10:00:00', '192.0.2.4',
             '2026-10-01 10:05:00', '192.0.2.5', '2026-11-20 09:00:00', NULL, NULL,
             'U3333333333333333333333333333333333333333aa', NULL, NULL, NULL, NULL, NULL),
          (4, 1, 'd@example.test', 'cleaned', 'import', NULL, '2024-07-01 12:00:00', NULL,
             '2024-07-01 12:05:00', NULL, '2025-01-05 00:00:00', NULL, NULL,
             'U4444444444444444444444444444444444444444aa', NULL, NULL, NULL, NULL, NULL),
          (5, 1, 'e@example.test', 'subscribed', 'website', '2026-11', '2026-09-01 10:00:00', '192.0.2.6',
             '2026-09-01 10:05:00', '192.0.2.7', NULL, 'C5555555555555555555555555555555555555555aa',
             '2026-12-09 10:00:00', 'U5555555555555555555555555555555555555555aa',
             NULL, NULL, NULL, NULL, 'e-neu@example.test'),
          (6, 2, 'a@example.test', 'subscribed', 'website', '2026-12', '2026-11-02 10:00:00', '192.0.2.8',
             '2026-11-02 10:05:00', '192.0.2.9', NULL, NULL, NULL, 'U6666666666666666666666666666666666666666aa',
             NULL, NULL, NULL, NULL, NULL);
         INSERT INTO campaigns (id, mandant_id, subject, body_text, status) VALUES
          (1, 1, 'Rundbrief eins', 'Text', 'done'), (2, 1, 'Entwurf', 'Text', 'draft'), (3, 2, 'Rundbrief Kunde 2', 'Text', 'done');
         INSERT INTO deliveries (campaign_id, contact_id, status, next_attempt_at, sent_at) VALUES
          (1, 1, 'sent', '2026-12-01 09:00:00', '2026-12-01 09:00:05'), (3, 6, 'sent', '2026-12-02 09:00:00', '2026-12-02 09:00:05');",
    )
    .await;
}

type NlZeile = (u64, u64, String, String, Option<u8>, Option<String>);
type WerteZeile = (
    String,
    String,
    String,
    String,
    String,
    String,
    Option<String>,
);
type Zeile = (String, Option<String>, Option<String>, Option<String>);

#[tokio::test]
async fn migration_uebernimmt_den_bestand_verlustfrei_als_newsletter_1() {
    let (url, pool) = alte_datenbank().await;
    let vorher: Vec<(u64, String)> = sqlx::query_as(
        "SELECT id, CONCAT_WS('|', mandant_id, email, status, source) FROM contacts ORDER BY id",
    )
    .fetch_all(&pool)
    .await
    .unwrap();

    let st = Store::connect(&url)
        .await
        .expect("Update auf den neuen Stand");

    // Je Kunde genau ein Newsletter „Newsletter 1“, der Standard, öffentlich, mit den Texten des Kunden.
    let nls: Vec<NlZeile> = sqlx::query_as(
        "SELECT id, mandant_id, kennung, name, standard, ueberschrift FROM newsletters ORDER BY mandant_id",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(nls.len(), 2, "{nls:?}");
    for (n, kunde) in nls.iter().zip([1u64, 2]) {
        assert_eq!(
            (n.1, n.2.as_str(), n.3.as_str(), n.4),
            (kunde, "newsletter-1", "Newsletter 1", Some(1))
        );
    }
    assert_eq!(nls[0].5.as_deref(), Some("Neues aus der Beispielpraxis"));
    assert_eq!(nls[1].5, None);

    // Prüfzahlen: Abos = Kontakte je Kunde, nichts verändert.
    assert_eq!(
        sqlx::query_as::<_, (u64, String)>(
            "SELECT id, CONCAT_WS('|', mandant_id, email, status, source) FROM contacts ORDER BY id"
        )
        .fetch_all(&pool)
        .await
        .unwrap(),
        vorher
    );
    let abos: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM abos")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(abos, 6);
    let p = nl::pruefen(&st).await.unwrap();
    assert!(p.abweichungen.is_empty(), "{:?}", p.abweichungen);
    assert!(
        p.zeilen.iter().any(|z| z.contains("Newsletter 1:")
            && z.contains("5 Kontakte")
            && z.contains("5 Abos")),
        "{:?}",
        p.zeilen
    );

    // Jede Spalte der Person kommt unverändert im Abo an, auch Tokens, IPs und die offene Anfrage; „bereinigt“
    // bleibt an der Person und steht im Abo als abgemeldet.
    let gleich: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM contacts c JOIN abos a ON a.contact_id = c.id JOIN newsletters n ON n.id = a.newsletter_id \
         WHERE n.mandant_id = c.mandant_id AND a.source = c.source AND a.consent_text_version <=> c.consent_text_version \
           AND a.signup_at <=> c.signup_at AND a.signup_ip <=> c.signup_ip AND a.confirmed_at <=> c.confirmed_at \
           AND a.confirm_ip <=> c.confirm_ip AND a.unsubscribed_at <=> c.unsubscribed_at \
           AND a.confirm_token <=> c.confirm_token AND a.confirm_expires_at <=> c.confirm_expires_at \
           AND a.unsubscribe_token <=> c.unsubscribe_token AND a.request_at <=> c.request_at \
           AND a.request_ip <=> c.request_ip AND a.request_source <=> c.request_source \
           AND a.request_consent_version <=> c.request_consent_version \
           AND a.status = IF(c.status = 'cleaned', 'unsubscribed', c.status)",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(gleich, 6);
    let milli: Option<String> =
        sqlx::query_scalar("SELECT DATE_FORMAT(signup_at, '%f') FROM abos WHERE contact_id = 1")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(milli.as_deref(), Some("123000"), "Millisekunden bleiben");

    // Jede Ausgabe gehört zu Newsletter 1 ihres Kunden; Gruppen gelten für alle Newsletter.
    let ohne: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM campaigns k LEFT JOIN newsletters n ON n.id = k.newsletter_id AND n.mandant_id = k.mandant_id \
         WHERE n.id IS NULL",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(ohne, 0);
    let nicht_alle: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM user_groups WHERE alle_newsletter <> 1")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(nicht_alle, 0);

    // Ein zweites Mal ändert nichts (Neustart, erneutes Update).
    let st2 = Store::connect(&url).await.unwrap();
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM abos")
            .fetch_one(&pool)
            .await
            .unwrap(),
        6
    );
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM newsletters")
            .fetch_one(&pool)
            .await
            .unwrap(),
        2
    );
    assert!(nl::pruefen(&st2).await.unwrap().abweichungen.is_empty());
}

#[tokio::test]
async fn pruefzahlen_melden_jede_abweichung_und_migrate_bricht_dann_ab() {
    let (url, pool) = alte_datenbank().await;
    let st = Store::connect(&url).await.unwrap();
    assert!(nl::pruefen(&st).await.unwrap().abweichungen.is_empty());

    // Abo fehlt, Status weicht ab, Token weicht ab, Ausgabe ohne Newsletter.
    ausfuehren(&pool, "DELETE FROM abos WHERE contact_id = 3").await;
    ausfuehren(
        &pool,
        "UPDATE abos SET status = 'pending' WHERE contact_id = 1",
    )
    .await;
    ausfuehren(&pool, "UPDATE abos SET unsubscribe_token = 'Uxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx' WHERE contact_id = 5").await;
    ausfuehren(
        &pool,
        "UPDATE campaigns SET newsletter_id = NULL WHERE id = 1",
    )
    .await;
    let p = nl::pruefen(&st).await.unwrap();
    let alle = p.abweichungen.join("\n");
    for erwartet in ["Newsletter 1:", "Abos", "Status", "Abmelde", "Versand 1"] {
        assert!(alle.contains(erwartet), "{erwartet} fehlt in:\n{alle}");
    }
    // Der Abgleich im Migrationsjob heilt das (contacts bleibt die Quelle), die Prüfung danach ist grün.
    st.migrate().await.expect("Abgleich heilt");
    assert!(nl::pruefen(&st).await.unwrap().abweichungen.is_empty());
}

#[tokio::test]
async fn rueckweg_und_erneutes_update_ziehen_nach() {
    let (url, pool) = alte_datenbank().await;
    let st = Store::connect(&url).await.unwrap();
    // Das vorige Abbild kennt abos nicht: neue Person, neuer Kunde, neue Ausgabe, abgemeldete Person.
    ausfuehren(
        &pool,
        "INSERT INTO contacts (id, mandant_id, email, status, source, unsubscribe_token) VALUES
           (10, 1, 'rueck@example.test', 'subscribed', 'website', 'U1010101010101010101010101010101010101010aa');
         UPDATE contacts SET status = 'unsubscribed', unsubscribed_at = '2026-12-09 10:00:00' WHERE id = 1;
         INSERT INTO mandanten (id, name, kennung) VALUES (3, 'Dritter Kunde', 'dritter');
         INSERT INTO contacts (id, mandant_id, email, status, source, unsubscribe_token) VALUES
           (11, 3, 'rueck@example.test', 'subscribed', 'website', 'U1111111111111111111111111111111111111111bb');
         INSERT INTO campaigns (id, mandant_id, subject, body_text, status) VALUES (10, 1, 'Nach Rückweg', 'Text', 'draft');",
    )
    .await;
    st.migrate().await.expect("erneutes Update");
    let p = nl::pruefen(&st).await.unwrap();
    assert!(p.abweichungen.is_empty(), "{:?}", p.abweichungen);
    // Jeder Kontakt hat sein Abo beim Newsletter seines eigenen Kunden, auch dieselbe Adresse bei zwei Kunden.
    let abos: Vec<(u64, u64, String)> = sqlx::query_as(
        "SELECT a.contact_id, n.mandant_id, a.status FROM abos a JOIN newsletters n ON n.id = a.newsletter_id \
         WHERE a.contact_id IN (1, 10, 11) ORDER BY a.contact_id",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(
        abos,
        [
            (1, 1, "unsubscribed".to_string()),
            (10, 1, "subscribed".to_string()),
            (11, 3, "subscribed".to_string()),
        ]
    );
    let kunde3: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM newsletters WHERE mandant_id = 3 AND name = 'Newsletter 1'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(kunde3, 1);
}

fn eingabe(email: &str) -> SignupInput {
    SignupInput {
        email: email.into(),
        source: "website".into(),
        consent_version: "2026-12".into(),
        ip: "192.0.2.50".into(),
        now: Utc.with_ymd_and_hms(2026, 12, 10, 10, 0, 0).unwrap(),
    }
}

async fn abo_von(pool: &MySqlPool, email: &str) -> Zeile {
    sqlx::query_as(
        "SELECT a.status, a.confirm_token, a.unsubscribe_token, CAST(a.confirmed_at AS CHAR) FROM abos a \
         JOIN contacts c ON c.id = a.contact_id WHERE c.email = ?",
    )
    .bind(email)
    .fetch_one(pool)
    .await
    .unwrap_or_else(|e| panic!("kein Abo für {email}: {e}"))
}

async fn kontakt_von(pool: &MySqlPool, email: &str) -> Zeile {
    sqlx::query_as("SELECT status, confirm_token, unsubscribe_token, CAST(confirmed_at AS CHAR) FROM contacts WHERE email = ?")
        .bind(email)
        .fetch_one(pool)
        .await
        .unwrap()
}

/// Spiegel: Anmeldung, Bestätigung und Abmeldung laufen weiter über die Person; das Abo folgt in derselben Änderung.
#[tokio::test]
async fn anmeldung_bestaetigung_und_abmeldung_landen_im_abo() {
    let st = testdb::fresh().await;
    let pool = st.pool().clone();
    let (token, _) = st
        .signup(&eingabe("neu@example.test"))
        .await
        .unwrap()
        .unwrap();
    let a = abo_von(&pool, "neu@example.test").await;
    assert_eq!(a.0, "pending");
    assert_eq!(
        a.1.as_deref(),
        Some(token.as_str()),
        "Bestätigungslink gilt je Abo"
    );

    let t1 = Utc.with_ymd_and_hms(2026, 12, 10, 11, 0, 0).unwrap();
    st.confirm(&token, t1, "192.0.2.51").await.unwrap();
    let a = abo_von(&pool, "neu@example.test").await;
    assert_eq!((a.0.as_str(), a.1.as_deref()), ("subscribed", None));
    assert_eq!(a, kontakt_von(&pool, "neu@example.test").await);

    let u = a.2.clone().unwrap();
    st.unsubscribe(&u, t1).await.unwrap();
    let a = abo_von(&pool, "neu@example.test").await;
    assert_eq!(a.0, "unsubscribed");
    assert_eq!(
        a.2.as_deref(),
        Some(u.as_str()),
        "Abmeldelink bleibt gleich"
    );
    assert!(nl::pruefen(&st).await.unwrap().abweichungen.is_empty());

    // Erneute Anmeldung nach der Abmeldung: offene Anfrage im Abo, Status bleibt bis zur Bestätigung.
    let spaeter = SignupInput {
        now: t1 + chrono::Duration::hours(1),
        ..eingabe("neu@example.test")
    };
    let (t2, _) = st.signup(&spaeter).await.unwrap().unwrap();
    let a = abo_von(&pool, "neu@example.test").await;
    assert_eq!(
        (a.0.as_str(), a.1.as_deref()),
        ("unsubscribed", Some(t2.as_str()))
    );
    let req: Option<String> = sqlx::query_scalar("SELECT a.request_ip FROM abos a JOIN contacts c ON c.id = a.contact_id WHERE c.email = 'neu@example.test'")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(req.as_deref(), Some("192.0.2.50"));
    assert!(nl::pruefen(&st).await.unwrap().abweichungen.is_empty());
}

#[tokio::test]
async fn neuer_kunde_bekommt_newsletter_1() {
    let st = testdb::fresh().await;
    let id = newsletter::mandanten::anlegen(&st, "Dritter Kunde", None, Utc::now())
        .await
        .unwrap();
    let (n, kennung, standard): (String, String, Option<u8>) =
        sqlx::query_as("SELECT name, kennung, standard FROM newsletters WHERE mandant_id = ?")
            .bind(id)
            .fetch_one(st.pool())
            .await
            .unwrap();
    assert_eq!(
        (n.as_str(), kennung.as_str(), standard),
        ("Newsletter 1", "newsletter-1", Some(1))
    );
    let gruppen: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM user_groups WHERE mandant_id = ? AND alle_newsletter = 1",
    )
    .bind(id)
    .fetch_one(st.pool())
    .await
    .unwrap();
    assert!(gruppen >= 1);
}

#[tokio::test]
async fn neue_ausgabe_gehoert_zu_newsletter_1_des_kunden() {
    let st = testdb::fresh().await;
    let pool = st.pool().clone();
    let id = st
        .create_campaign("Betreff", "Text", None, Utc::now())
        .await
        .unwrap();
    let ok: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM campaigns k JOIN newsletters n ON n.id = k.newsletter_id \
         WHERE k.id = ? AND n.mandant_id = k.mandant_id AND n.standard = 1",
    )
    .bind(id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(ok, 1);
}

#[tokio::test]
async fn werte_aus_der_umgebung_gehen_einmal_in_newsletter_1() {
    let st = testdb::fresh().await;
    let env = EnvWerte {
        ueberschrift: "Aus der Umgebung".into(),
        einleitung: "Einleitung aus der Umgebung".into(),
        knopf: "Anmelden".into(),
        thema: "Neuigkeiten".into(),
        akzentfarbe: "#0054a3".into(),
        einwilligung_version: "2026-12".into(),
        rueckmeldung_an: vec!["bericht@example.test".into()],
        pruefadressen: vec!["pruefer@example.test".into()],
    };
    let jetzt = Utc.with_ymd_and_hms(2026, 12, 10, 12, 0, 0).unwrap();
    assert!(nl::env_uebernehmen(&st, &env, jetzt).await.unwrap());
    let z: WerteZeile = sqlx::query_as(
        "SELECT ueberschrift, einleitung, knopf, thema, akzentfarbe, einwilligung_version, pruefadressen \
         FROM newsletters WHERE mandant_id = 1 AND standard = 1",
    )
    .fetch_one(st.pool())
    .await
    .unwrap();
    assert_eq!(z.0, "Aus der Umgebung");
    assert_eq!((z.4.as_str(), z.5.as_str()), ("#0054a3", "2026-12"));
    assert_eq!(z.6.as_deref(), Some("pruefer@example.test"));
    // Zweiter Start mit anderer Umgebung: nichts ändert sich mehr.
    let anders = EnvWerte {
        ueberschrift: "Andere".into(),
        ..env
    };
    assert!(!nl::env_uebernehmen(&st, &anders, jetzt).await.unwrap());
    let u: String = sqlx::query_scalar("SELECT ueberschrift FROM newsletters WHERE mandant_id = 1")
        .fetch_one(st.pool())
        .await
        .unwrap();
    assert_eq!(u, "Aus der Umgebung");
}
