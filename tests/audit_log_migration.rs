//! Migration 0106: older entries of the audit log lose the addresses of recipients, reports the texts about people who
//! are gone. Real MariaDB (`TEST_DATABASE_URL`), database at the state before with invented data.

use newsletter::store::{Store, testdb};
use sqlx::mysql::MySqlPoolOptions;

const BEFORE: &str = "
INSERT INTO contacts (id, mandant_id, email, status) VALUES (7, 1, 'anna@example.test', 'subscribed');
INSERT INTO campaigns (id, mandant_id, subject, body_text, status) VALUES (1, 1, 'Herbst', 'Hallo', 'done');
INSERT INTO deliveries (id, campaign_id, contact_id, status, next_attempt_at, last_error, bounce_detail, tracking_id) VALUES
  (1, 1, NULL, 'failed', NOW(3), NULL, '550 bert@example.test unknown', 'aaaa'),
  (2, 1, 7, 'failed', NOW(3), NULL, '550 anna@example.test unknown', 'bbbb');
INSERT INTO audit_log (id, mandant_id, at, actor, action, object_type, object_id, details) VALUES
  (1, 1, NOW(3), 'web', 'kontakt.tag_ohne_bestaetigung', 'contact', 7, 'ohne Bestätigung zugeordnet: Tag „Kurs, Teil 2“, anna@example.test'),
  (2, 1, NOW(3), 'web', 'kontakt.wieder_anmelden_bestaetigung', 'contact', NULL, 'angefordert: Newsletter „Post“ (abgemeldet seit 20.12.2026), Bert.B+x@example.test'),
  (3, 1, NOW(3), 'web', 'kontakt.aendern', 'contact', NULL, 'von bert@example.test auf neu@example.test geändert'),
  (4, 1, NOW(3), 'web', 'kontakt.tag_setzen', 'contact', 7, 'Tag „A, B“'),
  (5, 1, NOW(3), 'web', 'sender.create', 'sender', 1, 'info@example.test');
";

#[tokio::test]
async fn older_entries_lose_the_addresses_and_nothing_else() {
    let url = testdb::fresh_url().await;
    let pool = MySqlPoolOptions::new()
        .max_connections(4)
        .connect(&url)
        .await
        .unwrap();
    sqlx::migrate!("./migrations")
        .run_to(105, &pool)
        .await
        .expect("migrations up to 0105");
    sqlx::raw_sql(sqlx::AssertSqlSafe(BEFORE.to_string()))
        .execute(&pool)
        .await
        .unwrap();

    Store::connect(&url).await.expect("update to the new state");

    let details: Vec<String> = sqlx::query_scalar("SELECT details FROM audit_log ORDER BY id")
        .fetch_all(&pool)
        .await
        .unwrap();
    assert_eq!(
        details,
        [
            "ohne Bestätigung zugeordnet: Tag „Kurs, Teil 2“",
            "angefordert: Newsletter „Post“ (abgemeldet seit 20.12.2026)",
            "von (Adresse entfernt) auf (Adresse entfernt) geändert",
            "Tag „A, B“",
            // The address of a sender is no recipient.
            "info@example.test",
        ]
    );
    let bounces: Vec<(Option<String>, Option<String>)> =
        sqlx::query_as("SELECT bounce_detail, tracking_id FROM deliveries ORDER BY id")
            .fetch_all(&pool)
            .await
            .unwrap();
    assert_eq!(bounces[0], (None, None));
    assert!(bounces[1].0.is_some() && bounces[1].1.is_some());
}
