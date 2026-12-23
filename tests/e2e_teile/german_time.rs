//! The assistant's answers carry German time, in the text and in the data fields (card 299AC13E).

use super::*;

#[tokio::test]
async fn assistant_data_carries_german_time() {
    let app = start().await;
    let w = app.verwalter(&["Verwaltung"]).await;
    let email = unique("german-time");
    let link = app.signup_link(&email).await;
    let r = app
        .post_json("/api/confirm", json!({"token": token(&link)}))
        .await;
    assert_eq!(r.status(), 200);
    app.ok_post(
        &w,
        "campaigns",
        json!({"betreff": "Nachts", "text": "Text"}),
    )
    .await;
    // Shortly before midnight UTC: in Germany it is the next day already.
    for sql in [
        "UPDATE contacts SET signup_at = '2026-01-15 23:30:00', confirmed_at = '2026-01-15 23:30:00'",
        "UPDATE campaigns SET created_at = '2026-01-15 23:30:00'",
        "UPDATE contact_entries SET entered_at = '2026-01-15 23:30:00'",
    ] {
        sqlx::query(sql).execute(app.store.pool()).await.unwrap();
    }
    let german = "2026-01-16T00:30:00+01:00";

    let mut mcp = app.mcp(&[]);
    let (err, text, list) = mcp.werkzeug("campaign_list", json!({}));
    assert!(!err, "{text}");
    assert!(text.contains("16.01.2026, 00:30 Uhr"), "{text}");
    assert_eq!(list["newsletter"][0]["angelegt"], german, "{list}");

    let (err, text, found) = mcp.werkzeug("contacts", json!({}));
    assert!(!err, "{text}");
    assert_eq!(found["contacts"][0]["signed_up_at"], german, "{found}");
    assert_eq!(found["contacts"][0]["confirmed_at"], german, "{found}");

    let email = found["contacts"][0]["email"].clone();
    let (err, text, one) = mcp.werkzeug("contact", json!({"email": email}));
    assert!(!err, "{text}");
    assert!(text.contains("16.01.2026, 00:30 Uhr"), "{text}");
    assert!(
        one["entries"]
            .as_array()
            .unwrap()
            .iter()
            .any(|h| h["at"] == german),
        "{one}"
    );
}
