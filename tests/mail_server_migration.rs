//! Migration 0057 (card 9BF35111): every mail server belongs to the installation, exactly one is the default, a
//! customer that sent over another server keeps it as its assignment. Nothing may send differently afterwards.
//! Real MariaDB (`TEST_DATABASE_URL`), database at migration 0056 with invented data.

use newsletter::store::{Store, testdb};
use sqlx::mysql::MySqlPoolOptions;

const BEFORE: &str = "
INSERT INTO mandanten (id, name, kennung) VALUES (2, 'Beispielverein', 'verein'), (3, 'Beispielladen', 'laden'),
    (4, 'Ohne Server', 'ohne');
INSERT INTO mailserver (id, mandant_id, bezeichnung, host, port, tls, benutzer, passwort, absender_name,
    absender_adresse, antwort_an, pro_minute, pro_stunde, pro_tag, standard, all_customers) VALUES
  (11, 1, 'Praxis', 'smtp.example.test', 587, 'required', 'praxis', 'verschluesselt-1', 'Beispielpraxis',
      'praxis@example.test', '', 10, 60, 500, 1, 0),
  (12, 2, 'Verein', 'smtp.example.test', 587, 'required', 'verein', 'verschluesselt-2', 'Beispielverein',
      'verein@example.test', '', 10, 60, 500, 1, 0),
  (13, 2, 'Verein alt', 'alt.example.test', 587, 'required', 'alt', 'verschluesselt-3', 'Beispielverein',
      'alt@example.test', '', 10, 60, 500, NULL, 0),
  (14, NULL, 'Sammelpost', 'relay.example.test', 587, 'required', 'relay', 'verschluesselt-4', 'Beispiel Versand',
      'versand@example.test', '', 0, 0, 0, NULL, 0);
INSERT INTO mailserver_customers (mailserver_id, customer_id, released, sender_name, sender_address, reply_to) VALUES
  (14, 3, 1, 'Beispielladen', 'laden@example.test', NULL);
UPDATE mandanten SET default_global_mailserver_id = 14 WHERE id = 3;
INSERT INTO campaigns (id, mandant_id, subject, body_text, status, mailserver_id) VALUES
  (21, 2, 'Entwurf Verein', 'Hallo', 'draft', 13),
  (22, 3, 'Entwurf Laden', 'Hallo', 'draft', 14),
  (23, 3, 'Fertig Laden', 'Hallo', 'done', 14);
";

#[tokio::test]
async fn every_customer_sends_as_before_over_one_default_and_assignments() {
    let url = testdb::fresh_url().await;
    let pool = MySqlPoolOptions::new()
        .max_connections(4)
        .connect(&url)
        .await
        .unwrap();
    sqlx::migrate!("./migrations")
        .run_to(56, &pool)
        .await
        .expect("migrations up to 0048");
    sqlx::raw_sql(sqlx::AssertSqlSafe(BEFORE.to_string()))
        .execute(&pool)
        .await
        .unwrap();
    let before: Vec<(u64, u64, String, String, String)> = sqlx::query_as(
        "SELECT customer_id, id, host, username, sender_address FROM customer_mailservers WHERE is_default \
         ORDER BY customer_id",
    )
    .fetch_all(&pool)
    .await
    .unwrap();

    Store::connect(&url).await.expect("update to the new state");

    // All servers belong to the installation; exactly one default, the one customer 1 sent over.
    let owned: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM mailserver WHERE mandant_id IS NOT NULL")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(owned, 0);
    let defaults: Vec<u64> = sqlx::query_scalar("SELECT id FROM mailserver WHERE standard = 1")
        .fetch_all(&pool)
        .await
        .unwrap();
    assert_eq!(defaults, [11]);

    // Every customer sends over the same access with the same sender as before; the one without a server gets the
    // default.
    let after: Vec<(u64, u64, String, String, String)> = sqlx::query_as(
        "SELECT customer_id, id, host, username, sender_address FROM customer_mailservers WHERE is_default \
         ORDER BY customer_id",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(after.len(), 4, "{after:?}");
    for (old, new) in before.iter().zip(&after) {
        assert_eq!(
            (old.0, &old.2, &old.3, &old.4),
            (new.0, &new.2, &new.3, &new.4),
            "{after:?}"
        );
    }
    assert_eq!(after[0].1, 11);
    assert_eq!(after[1].1, 12);
    assert_eq!(
        after[3],
        (
            4,
            11,
            "smtp.example.test".into(),
            "praxis".into(),
            "praxis@example.test".into()
        )
    );

    // The own sender of customer 3 on the shared server became a server of its own with the same access.
    let copy = after[2].1;
    assert_ne!(copy, 14);
    let (label, password, sender_name): (String, String, String) =
        sqlx::query_as("SELECT bezeichnung, passwort, absender_name FROM mailserver WHERE id = ?")
            .bind(copy)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(
        (label.as_str(), password.as_str(), sender_name.as_str()),
        (
            "Sammelpost – Beispielladen",
            "verschluesselt-4",
            "Beispielladen"
        )
    );
    let assigned: Vec<(u64, Option<u64>)> =
        sqlx::query_as("SELECT id, default_global_mailserver_id FROM mandanten ORDER BY id")
            .fetch_all(&pool)
            .await
            .unwrap();
    assert_eq!(
        assigned,
        [(1, None), (2, Some(12)), (3, Some(copy)), (4, None)]
    );

    // Open drafts keep their server (with the customer's sender); a finished send keeps its report.
    let drafts: Vec<(u64, Option<u64>)> =
        sqlx::query_as("SELECT id, mailserver_id FROM campaigns ORDER BY id")
            .fetch_all(&pool)
            .await
            .unwrap();
    assert_eq!(drafts, [(21, Some(13)), (22, Some(copy)), (23, Some(14))]);
    // Every server is visible to every customer.
    let visible: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM customer_mailservers WHERE customer_id = 4")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(visible, 5);
}

/// State of releases v0.23.0 and v0.24.0 (both schema 0071) with data: the sender migration keeps every sender, the default and the
/// choice per newsletter.
const BEFORE_SENDERS: &str = "
INSERT INTO mandanten (id, name, kennung) VALUES (2, 'Beispielverein', 'verein'), (3, 'Beispielladen', 'laden');
INSERT INTO mailserver (id, mandant_id, bezeichnung, host, port, tls, benutzer, passwort, absender_name,
    absender_adresse, antwort_an, pro_minute, pro_stunde, pro_tag, standard, all_customers) VALUES
  (11, NULL, 'Praxis', 'smtp.example.test', 587, 'required', 'praxis', 'encrypted-1', 'Beispielpraxis',
      'praxis@example.test', 'antwort@example.test', 10, 60, 500, 1, 0),
  (14, NULL, 'Relay', 'relay.example.test', 587, 'required', 'relay', 'encrypted-4', 'Beispiel Versand',
      'versand@example.test', '', 0, 0, 0, NULL, 0);
UPDATE mandanten SET default_global_mailserver_id = 14 WHERE id = 3;
";

#[tokio::test]
async fn update_from_v0_23_and_v0_24_keeps_senders_default_and_choice_per_newsletter() {
    let url = testdb::fresh_url().await;
    let pool = MySqlPoolOptions::new()
        .max_connections(4)
        .connect(&url)
        .await
        .unwrap();
    sqlx::migrate!("./migrations")
        .run_to(71, &pool)
        .await
        .expect("migrations of v0.24.0");
    sqlx::raw_sql(sqlx::AssertSqlSafe(BEFORE_SENDERS.to_string()))
        .execute(&pool)
        .await
        .unwrap();
    let chosen = "SELECT customer_id, id, sender_name, sender_address, reply_to FROM customer_mailservers \
                  WHERE is_default ORDER BY customer_id";
    type Row = (u64, u64, String, String, String);
    let before: Vec<Row> = sqlx::query_as(chosen).fetch_all(&pool).await.unwrap();

    Store::connect(&url).await.expect("update to the new state");

    let after: Vec<Row> = sqlx::query_as(chosen).fetch_all(&pool).await.unwrap();
    assert_eq!(after, before);
    assert_eq!(after.iter().map(|r| r.1).collect::<Vec<_>>(), [11, 11, 14]);
    let senders: Vec<(String, String, u64, Option<i8>)> = sqlx::query_as(
        "SELECT name, address, mail_server_id, is_default FROM senders ORDER BY mail_server_id",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(
        senders,
        [
            (
                "Beispielpraxis".into(),
                "praxis@example.test".into(),
                11,
                Some(1)
            ),
            (
                "Beispiel Versand".into(),
                "versand@example.test".into(),
                14,
                None
            ),
        ]
    );
}

/// State before the senders (migration 0073): newsletter 2 has chosen the second mail server.
async fn updated_with_an_old_choice() -> Store {
    let url = testdb::fresh_url().await;
    let pool = MySqlPoolOptions::new()
        .max_connections(2)
        .connect(&url)
        .await
        .unwrap();
    sqlx::migrate!("./migrations")
        .run_to(72, &pool)
        .await
        .expect("migrations before the senders");
    sqlx::raw_sql(
        "INSERT INTO mandanten (id, name, kennung) VALUES (2, 'Beispielverein', 'verein');
         INSERT INTO mailserver (id, mandant_id, bezeichnung, host, port, tls, benutzer, passwort, absender_name,
             absender_adresse, antwort_an, pro_minute, pro_stunde, pro_tag, standard) VALUES
           (11, NULL, 'Hauptpost', 'a.example.test', 587, 'required', 'a', 'x', 'Beispielpraxis',
               'praxis@example.test', '', 0, 0, 0, 1),
           (12, NULL, 'Alte Post', 'b.example.test', 587, 'required', 'b', 'x', 'Beispielverein',
               'verein@example.test', '', 0, 0, 0, NULL);
         UPDATE mandanten SET default_global_mailserver_id = 12 WHERE id = 2;",
    )
    .execute(&pool)
    .await
    .unwrap();
    Store::connect(&url).await.expect("update to the new state")
}

/// The server a newsletter sends over, as this and the previous version read it.
async fn server_of(st: &Store, newsletter: u64) -> u64 {
    sqlx::query_scalar("SELECT id FROM customer_mailservers WHERE customer_id = ? AND is_default")
        .bind(newsletter)
        .fetch_one(st.pool())
        .await
        .unwrap()
}

/// The statement with which v0.24.0 stores the choice of a mail server.
async fn previous_version_chooses(st: &Store, newsletter: u64, server: Option<u64>) {
    sqlx::query("UPDATE mandanten SET default_global_mailserver_id = ? WHERE id = ?")
        .bind(server)
        .bind(newsletter)
        .execute(st.pool())
        .await
        .unwrap();
}

async fn sender_on(st: &Store, server: u64) -> u64 {
    sqlx::query_scalar("SELECT id FROM senders WHERE mail_server_id = ?")
        .bind(server)
        .fetch_one(st.pool())
        .await
        .unwrap()
}

#[tokio::test]
async fn old_mail_server_can_be_deleted_after_update() {
    let st = updated_with_an_old_choice().await;
    // Everything the administration offers: back to the default sender, then delete the old sender.
    st.assign_sender(2, None).await.unwrap();
    st.sender_delete(sender_on(&st, 12).await).await.unwrap();
    st.mailserver_loeschen(12).await.unwrap();
    assert_eq!(server_of(&st, 2).await, 11);
}

#[tokio::test]
async fn previous_version_choice_of_mail_server_takes_effect_after_rollback() {
    let st = updated_with_an_old_choice().await;
    previous_version_chooses(&st, 2, Some(11)).await;
    assert_eq!(server_of(&st, 2).await, 11);
    previous_version_chooses(&st, 2, Some(12)).await;
    assert_eq!(server_of(&st, 2).await, 12);
    // Making the chosen sender the default ends the choice, also for a later rollback.
    st.sender_make_default(sender_on(&st, 12).await)
        .await
        .unwrap();
    st.sender_make_default(sender_on(&st, 11).await)
        .await
        .unwrap();
    assert_eq!(server_of(&st, 2).await, 11);
    previous_version_chooses(&st, 2, Some(12)).await;
    assert_eq!(server_of(&st, 2).await, 12);
    previous_version_chooses(&st, 2, None).await;
    assert_eq!(server_of(&st, 2).await, 11);

    // The next update takes the choice over, so the administration shows what really sends.
    previous_version_chooses(&st, 2, Some(12)).await;
    st.migrate().await.unwrap();
    assert_eq!(server_of(&st, 2).await, 12);
    assert_eq!(
        st.sender_assignment(2).await.unwrap(),
        Some(sender_on(&st, 12).await)
    );

    // After the next update the choice made here counts again, and a rollback sees it.
    st.assign_sender(2, Some(sender_on(&st, 12).await))
        .await
        .unwrap();
    assert_eq!(server_of(&st, 2).await, 12);
    previous_version_chooses(&st, 2, Some(11)).await;
    assert_eq!(server_of(&st, 2).await, 11);
    st.assign_sender(2, None).await.unwrap();
    previous_version_chooses(&st, 2, Some(12)).await;
    assert_eq!(server_of(&st, 2).await, 12);
}
