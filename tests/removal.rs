//! The store's deletion path for a customer and for one newsletter (card 2599BBF6, groundwork: no page and no
//! assistant tool calls it yet). Everything that hangs on it goes, in the order of the foreign keys, nothing else.

use chrono::Utc;
use newsletter::removal;
use newsletter::store::{Store, StoreError, testdb};
use std::sync::atomic::{AtomicU64, Ordering};

/// Runs a statement with the given numbers as parameters and returns the new ID.
async fn run(st: &Store, sql: &'static str, ids: &[u64]) -> u64 {
    let mut q = sqlx::query(sql);
    for id in ids {
        q = q.bind(id);
    }
    q.execute(st.pool()).await.unwrap().last_insert_id()
}

async fn count(st: &Store, sql: &'static str, id: u64) -> i64 {
    sqlx::query_scalar(sql)
        .bind(id)
        .fetch_one(st.pool())
        .await
        .unwrap()
}

async fn standard_newsletter(st: &Store, customer: u64) -> u64 {
    sqlx::query_scalar("SELECT id FROM newsletters WHERE mandant_id = ? AND standard = 1")
        .bind(customer)
        .fetch_one(st.pool())
        .await
        .unwrap()
}

/// A recipient who subscribed to the newsletter, and a sent campaign of it with one delivery.
async fn recipient_and_campaign(st: &Store, customer: u64, newsletter: u64) -> (u64, u64) {
    static READERS: AtomicU64 = AtomicU64::new(1);
    let n = READERS.fetch_add(1, Ordering::Relaxed);
    let contact = sqlx::query(
        "INSERT INTO contacts (mandant_id, email, status, source, unsubscribe_token) VALUES (?, ?, 'subscribed', \
         'test', ?)",
    )
    .bind(customer)
    .bind(format!("reader-{n}@example.test"))
    .bind(newsletter::links::new_token())
    .execute(st.pool())
    .await
    .unwrap()
    .last_insert_id();
    run(
        st,
        "INSERT INTO abos (contact_id, newsletter_id, status) VALUES (?, ?, 'subscribed')",
        &[contact, newsletter],
    )
    .await;
    let campaign = run(
        st,
        "INSERT INTO campaigns (mandant_id, newsletter_id, subject, body_text, status) \
         VALUES (?, ?, 'News', 'Hello', 'done')",
        &[customer, newsletter],
    )
    .await;
    run(
        st,
        "INSERT INTO deliveries (campaign_id, contact_id, status, next_attempt_at) \
         VALUES (?, ?, 'sent', CURRENT_TIMESTAMP(3))",
        &[campaign, contact],
    )
    .await;
    (contact, campaign)
}

async fn person(st: &Store, customer: u64, email: &str) -> u64 {
    newsletter::benutzer::anlegen(
        &st.fuer(customer),
        email,
        email,
        &["Verwaltung"],
        None,
        newsletter::benutzer::einladung_ttl(),
        Utc::now(),
    )
    .await
    .unwrap()
    .0
}

/// Rows of the customer left in any table that names one.
async fn leftovers(st: &Store, customer: u64) -> Vec<String> {
    let columns: Vec<(String, String)> = sqlx::query_as(
        "SELECT CONVERT(TABLE_NAME USING utf8mb4), CONVERT(COLUMN_NAME USING utf8mb4) \
         FROM information_schema.COLUMNS \
         WHERE TABLE_SCHEMA = DATABASE() AND COLUMN_NAME IN ('mandant_id', 'customer_id')",
    )
    .fetch_all(st.pool())
    .await
    .unwrap();
    assert!(columns.len() > 8, "{columns:?}");
    let mut left = vec![];
    for (table, column) in columns {
        let n: i64 = sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
            "SELECT COUNT(*) FROM `{table}` WHERE `{column}` = ?"
        )))
        .bind(customer)
        .fetch_one(st.pool())
        .await
        .unwrap();
        if n > 0 {
            left.push(format!("{table}.{column}: {n}"));
        }
    }
    left
}

fn refused<T: std::fmt::Debug>(r: Result<T, StoreError>, part: &str) {
    match r {
        Err(StoreError::State(t)) if t.contains(part) => {}
        other => panic!("expected a refusal with {part:?}, got {other:?}"),
    }
}

#[tokio::test]
async fn deleting_a_newsletter_removes_its_sends_and_subscriptions_only() {
    let st = testdb::fresh().await;
    let standard = standard_newsletter(&st, 1).await;
    let second = run(
        &st,
        "INSERT INTO newsletters (mandant_id, kennung, name) VALUES (1, 'second', 'Second')",
        &[],
    )
    .await;
    let (_, keep) = recipient_and_campaign(&st, 1, standard).await;
    let (contact, gone) = recipient_and_campaign(&st, 1, second).await;
    let now = Utc::now();

    refused(
        removal::delete_newsletter(&st, standard, "web", None, now).await,
        "erste Newsletter",
    );
    assert!(matches!(
        removal::delete_newsletter(&st.fuer(2), second, "web", None, now).await,
        Err(StoreError::NotFound)
    ));
    run(
        &st,
        "UPDATE deliveries SET status = 'sending' WHERE campaign_id = ?",
        &[gone],
    )
    .await;
    refused(
        removal::delete_newsletter(&st, second, "web", None, now).await,
        "unterwegs",
    );
    run(
        &st,
        "UPDATE deliveries SET status = 'sent' WHERE campaign_id = ?",
        &[gone],
    )
    .await;

    removal::delete_newsletter(&st, second, "web", None, now)
        .await
        .unwrap();
    for (sql, id, n) in [
        ("SELECT COUNT(*) FROM newsletters WHERE id = ?", second, 0),
        ("SELECT COUNT(*) FROM campaigns WHERE id = ?", gone, 0),
        (
            "SELECT COUNT(*) FROM deliveries WHERE campaign_id = ?",
            gone,
            0,
        ),
        (
            "SELECT COUNT(*) FROM abos WHERE newsletter_id = ?",
            second,
            0,
        ),
        // The person stays: whether they belong anywhere else is not decided here.
        ("SELECT COUNT(*) FROM contacts WHERE id = ?", contact, 1),
        ("SELECT COUNT(*) FROM campaigns WHERE id = ?", keep, 1),
        (
            "SELECT COUNT(*) FROM abos WHERE newsletter_id = ?",
            standard,
            1,
        ),
    ] {
        assert_eq!(count(&st, sql, id).await, n, "{sql} {id}");
    }
}

#[tokio::test]
async fn deleting_a_customer_removes_exactly_this_customer() {
    let st = testdb::fresh().await;
    let now = Utc::now();
    // Somebody who manages all customers comes first, like after setting up the server.
    let chef = person(&st, 1, "chef@example.test").await;
    let other = newsletter::mandanten::anlegen(&st, "Beispielverein", None, now)
        .await
        .unwrap();
    let first_nl = standard_newsletter(&st, 1).await;
    let nl = standard_newsletter(&st, other).await;
    let (first_contact, first_campaign) = recipient_and_campaign(&st, 1, first_nl).await;
    let (contact, campaign) = recipient_and_campaign(&st, other, nl).await;
    // Assigned from the first customer to the other one earlier: the old report keeps its line.
    let (moved, old_report) = recipient_and_campaign(&st, 1, first_nl).await;
    run(&st, "DELETE FROM abos WHERE contact_id = ?", &[moved]).await;
    run(
        &st,
        "UPDATE contacts SET mandant_id = ? WHERE id = ?",
        &[other, moved],
    )
    .await;

    let tag = run(
        &st,
        "INSERT INTO tags (mandant_id, kennung, name) VALUES (?, 'course', 'Kurs')",
        &[other],
    )
    .await;
    run(
        &st,
        "INSERT INTO contact_tags (contact_id, tag_id, seit, herkunft) VALUES (?, ?, CURRENT_TIMESTAMP(3), 'verwaltung')",
        &[contact, tag],
    )
    .await;
    run(
        &st,
        "INSERT INTO optin_ways (mandant_id, public_id, name, tag_id) VALUES (?, 'abcdefghijklmnopqrstuv', 'Form', ?)",
        &[other, tag],
    )
    .await;
    let group = run(
        &st,
        "INSERT INTO contact_groups (mandant_id, name) VALUES (?, 'Stamm')",
        &[other],
    )
    .await;
    run(
        &st,
        "INSERT INTO contact_group_members (group_id, contact_id, added_at) VALUES (?, ?, CURRENT_TIMESTAMP(3))",
        &[group, contact],
    )
    .await;
    run(
        &st,
        "INSERT INTO customer_hosts (host, mandant_id) VALUES ('news.example.test', ?)",
        &[other],
    )
    .await;
    // Two photos of the customer; one is also shown by a send of the first customer.
    for token in ["own-photo", "shared-photo"] {
        sqlx::query(
            "INSERT INTO fotos (mandant_id, token, breite, hoehe, daten, created_at) VALUES (?, ?, 1, 1, 'x', ?)",
        )
        .bind(other)
        .bind(token)
        .bind(now.naive_utc())
        .execute(st.pool())
        .await
        .unwrap();
    }
    // The same for media: one of them is shown by a send of the first customer, one has fetch counts.
    for token in ["own-media", "shared-media"] {
        sqlx::query(
            "INSERT INTO media (customer_id, token, filename, mime, width, height, original_bytes, data, created_at) \
             VALUES (?, ?, 'a.jpg', 'image/jpeg', 1, 1, 1, 'x', ?)",
        )
        .bind(other)
        .bind(token)
        .bind(now.naive_utc())
        .execute(st.pool())
        .await
        .unwrap();
    }
    run(
        &st,
        "INSERT INTO media_fetches (media_id, day, fetches, last_at) \
         SELECT id, CURRENT_DATE, 3, CURRENT_TIMESTAMP(3) FROM media WHERE token = 'own-media'",
        &[],
    )
    .await;
    run(
        &st,
        "UPDATE campaigns SET body_html = '<img src=\"/fotos/shared-photo.jpg\"><img src=\"/media/shared-media/a.jpg\">' \
         WHERE id = ?",
        &[first_campaign],
    )
    .await;
    let only_here = person(&st, other, "only@example.test").await;
    let both = person(&st, other, "both@example.test").await;
    person(&st, 1, "both@example.test").await;

    refused(
        removal::delete_customer(&st, 1, "web", Some(chef), now).await,
        "erste Newsletter",
    );
    run(
        &st,
        "UPDATE deliveries SET status = 'sending' WHERE campaign_id = ?",
        &[campaign],
    )
    .await;
    refused(
        removal::delete_customer(&st, other, "web", Some(chef), now).await,
        "unterwegs",
    );
    assert_eq!(
        count(
            &st,
            "SELECT COUNT(*) FROM contacts WHERE mandant_id = ?",
            other
        )
        .await,
        2,
        "all or nothing"
    );
    run(
        &st,
        "UPDATE deliveries SET status = 'sent' WHERE campaign_id = ?",
        &[campaign],
    )
    .await;

    let done = removal::delete_customer(&st, other, "web", Some(chef), now)
        .await
        .unwrap();
    assert_eq!(
        (done.name.as_str(), done.recipients, done.persons),
        ("Beispielverein", 2, 1)
    );
    assert_eq!(leftovers(&st, other).await, Vec::<String>::new());
    for (sql, id, n) in [
        ("SELECT COUNT(*) FROM mandanten WHERE id = ?", other, 0),
        ("SELECT COUNT(*) FROM campaigns WHERE id = ?", campaign, 0),
        ("SELECT COUNT(*) FROM users WHERE id = ?", only_here, 0),
        ("SELECT COUNT(*) FROM users WHERE id = ?", both, 1),
        ("SELECT COUNT(*) FROM users WHERE id = ?", chef, 1),
        (
            "SELECT COUNT(*) FROM contacts WHERE id = ?",
            first_contact,
            1,
        ),
        (
            "SELECT COUNT(*) FROM deliveries WHERE campaign_id = ?",
            old_report,
            1,
        ),
        (
            "SELECT COUNT(*) FROM audit_log WHERE action = 'customer.delete' AND mandant_id = ?",
            1,
            1,
        ),
    ] {
        assert_eq!(count(&st, sql, id).await, n, "{sql} {id}");
    }
    let photos: Vec<(String, u64)> =
        sqlx::query_as("SELECT CAST(token AS CHAR), mandant_id FROM fotos ORDER BY token")
            .fetch_all(st.pool())
            .await
            .unwrap();
    assert_eq!(photos, vec![("shared-photo".to_string(), 1)]);
    let media: Vec<(String, u64)> =
        sqlx::query_as("SELECT CAST(token AS CHAR), customer_id FROM media ORDER BY token")
            .fetch_all(st.pool())
            .await
            .unwrap();
    assert_eq!(media, vec![("shared-media".to_string(), 1)]);
    // The fetch counts of a deleted medium go with it.
    assert_eq!(
        count(
            &st,
            "SELECT COUNT(*) FROM media_fetches WHERE fetches = ?",
            3
        )
        .await,
        0
    );
}
