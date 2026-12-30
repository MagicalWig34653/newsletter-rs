//! Tiles of the simple overview (card FBC41CA2): every number equals the recipient list its tile opens, and an
//! undeliverable address is not counted a second time under all addresses.

use super::*;

#[tokio::test]
async fn every_overview_tile_matches_the_list_it_opens() {
    let app = start_with(None, None, &[("NEWSLETTER_MCP_HTTP", "an")]).await;
    let chef = app.chef().await;
    let days_ago = |days| (chrono::Utc::now() - chrono::Duration::days(days)).naive_utc();

    // (status, confirmed days ago, unsubscribed days ago)
    let mut ids = vec![];
    for (status, confirmed, left) in [
        ("subscribed", Some(2), None),
        ("subscribed", Some(3), None), // its last send fails: undeliverable
        ("subscribed", Some(90), None),
        ("pending", None, None),
        ("unsubscribed", Some(5), Some(1)),
        ("cleaned", None, None),
        ("ohne", None, None),
    ] {
        let email = unique("tile");
        app.kontakt(&email, status).await;
        let id: u64 = sqlx::query_scalar("SELECT id FROM contacts WHERE email = ?")
            .bind(&email)
            .fetch_one(app.store.pool())
            .await
            .unwrap();
        sqlx::query("UPDATE contacts SET confirmed_at = ?, unsubscribed_at = ? WHERE id = ?")
            .bind(confirmed.map(days_ago))
            .bind(left.map(days_ago))
            .bind(id)
            .execute(app.store.pool())
            .await
            .unwrap();
        ids.push(id);
    }
    let campaign = app
        .store
        .create_campaign("Autumn", "Text", None, chrono::Utc::now())
        .await
        .unwrap();
    sqlx::query("UPDATE campaigns SET status = 'done', approved_at = ? WHERE id = ?")
        .bind(days_ago(1))
        .bind(campaign)
        .execute(app.store.pool())
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO deliveries (campaign_id, contact_id, status, next_attempt_at, sent_at) \
         VALUES (?, ?, 'failed', ?, ?)",
    )
    .bind(campaign)
    .bind(ids[1])
    .bind(days_ago(1))
    .bind(days_ago(1))
    .execute(app.store.pool())
    .await
    .unwrap();

    let (code, overview) = app.v_get(&chef, "overview").await;
    assert_eq!(code, 200, "{overview}");
    let since = overview["new_since"].as_str().expect("new_since");
    for (number, query, expected) in [
        ("angemeldet", "statuses=on_list".to_string(), 3),
        ("new_subscribers_30d", format!("joined_from={since}"), 3),
        ("unbestaetigt", "status=unbestaetigt".to_string(), 1),
        ("abgemeldet", "status=abgemeldet".to_string(), 1),
        ("unzustellbar", "status=unzustellbar".to_string(), 1),
        ("total", String::new(), 7),
    ] {
        assert_eq!(overview[number], expected, "{number}: {overview}");
        let (code, list) = app.v_get(&chef, &format!("recipients?{query}")).await;
        assert_eq!(code, 200, "{number}: {list}");
        assert_eq!(list["gesamt"], overview[number], "{number}: {list}");
    }

    // The assistant gets the same numbers and can open the same lists.
    let assistant = app.assistant_token(&chef.email).await;
    let (error, text, data) = app.tool(&assistant, "overview", json!({})).await;
    assert!(!error, "{text}");
    assert_eq!(data["counts"]["total"], 7, "{data}");
    for (filter, expected) in [
        (json!({"statuses": ["on_list"]}), 3),
        (json!({"joined_from": since}), 3),
    ] {
        let (error, text, data) = app.tool(&assistant, "contacts", filter).await;
        assert!(!error, "{text}");
        assert_eq!(data["total"], expected, "{data}");
    }
}
