//! `contact_add` and `contact_change_address`: the assistant takes the same way as the administration, always with a
//! confirmation mail.

use super::*;

/// The link of the confirmation mail to `to`.
async fn confirm_link(app: &App, to: &str) -> String {
    let id = app.mail_id(to, "Bitte bestätigen").await;
    link(&app.mail_text(&id).await, "/confirm")
}

/// Clicks the confirmation link of the mail, as the reader does.
async fn click(app: &App, link: &str) {
    let r = app
        .post_json("/api/confirm", json!({"token": token(link)}))
        .await;
    assert_eq!(r.status(), 200);
}

#[tokio::test]
async fn assistant_adds_and_changes_an_address_with_exactly_one_confirmation_mail() {
    let app = start().await;
    let mut mcp = app.mcp(&[]);
    let first = unique("mcpadd");
    let second = unique("mcpnew");

    let (err, text, d) = mcp.werkzeug("contact_add", json!({"email": first}));
    assert!(!err, "{text}");
    assert!(text.contains("Bestätigungs-Mail"), "{text}");
    assert_eq!(d["confirmation_sent"], true, "{d}");
    let link_first = confirm_link(&app, &first).await;
    assert_eq!(app.mail_anzahl(&first).await, 1);
    assert_eq!(app.contact(&first).await.status, "pending");

    // Right again: inside the cooldown nothing more is sent.
    let (err, text, d) = mcp.werkzeug("contact_add", json!({"email": first}));
    assert!(!err, "{text}");
    assert_eq!(d["confirmation_sent"], false, "{d}");
    assert_eq!(app.mail_anzahl(&first).await, 1);

    click(&app, &link_first).await;
    assert_eq!(app.contact(&first).await.status, "subscribed");
    let (err, text, d) = mcp.werkzeug("contact_add", json!({"email": first}));
    assert!(!err, "{text}");
    assert_eq!(d["confirmation_sent"], false, "{d}");

    // Change: one mail to the new address; the old one stays until the click.
    let (err, text, d) = mcp.werkzeug(
        "contact_change_address",
        json!({"email": first, "new_email": second}),
    );
    assert!(!err, "{text}");
    assert_eq!(d["confirmation_sent"], true, "{d}");
    assert!(text.contains(&first) && text.contains(&second), "{text}");
    let link_second = confirm_link(&app, &second).await;
    assert_eq!(app.mail_anzahl(&second).await, 1);
    assert_eq!(app.contact(&first).await.status, "subscribed");
    assert!(app.store.contact_by_email(&second).await.is_err());
    click(&app, &link_second).await;
    assert_eq!(app.contact(&second).await.status, "subscribed");

    // Deleted and blocked: nothing without the explicit unblock.
    let (err, text, _) = mcp.werkzeug(
        "contact_delete",
        json!({"emails": [second], "block": true, "confirm": true}),
    );
    assert!(!err, "{text}");
    app.mails_loeschen(&[&second]).await;
    let (err, text, _) = mcp.werkzeug("contact_add", json!({"email": second}));
    assert!(err && text.contains("gesperrt"), "{text}");
    assert_eq!(app.mail_anzahl(&second).await, 0);
    let (err, text, d) = mcp.werkzeug("contact_add", json!({"email": second, "unblock": true}));
    assert!(!err && d["confirmation_sent"] == true, "{text}");
    app.mail_id(&second, "Bitte bestätigen").await;
    assert_eq!(app.contact(&second).await.status, "pending");

    // Unknown and invalid addresses send nothing.
    let stranger = unique("mcpnobody");
    for args in [
        json!({"email": stranger, "new_email": unique("mcpother")}),
        json!({"email": second, "new_email": "not-an-address"}),
    ] {
        let (err, text, _) = mcp.werkzeug("contact_change_address", args);
        assert!(err, "{text}");
    }
    let (err, text, _) = mcp.werkzeug("contact_add", json!({"email": "not-an-address"}));
    assert!(err, "{text}");
}

#[tokio::test]
async fn assistant_does_not_add_or_change_without_the_right_or_in_another_newsletter() {
    let app = start_with(None, None, &[("NEWSLETTER_MCP_HTTP", "an")]).await;
    let chef = app.verwalter(&["Verwaltung"]).await;
    app.ok_post(&chef, "customers", json!({"name": "Verein Nord"}))
        .await;

    // Reads recipients and may use the chat, but may neither add nor change.
    newsletter::benutzer::create_role(
        &app.store,
        "Nur ansehen",
        "",
        &["kontakte.lesen", "assistent.lesen", "assistent.versenden"],
        "web",
        None,
        chrono::Utc::now(),
    )
    .await
    .unwrap();
    let reader = app.verwalter(&["Nur ansehen"]).await;
    let reader_token = app.assistant_token(&reader.email).await;
    let staff = app.verwalter(&["Verwaltung"]).await;
    sqlx::query("UPDATE users SET superadmin = 0 WHERE email = ?")
        .bind(&staff.email)
        .execute(app.store.pool())
        .await
        .unwrap();
    let staff_token = app.assistant_token(&staff.email).await;

    let known = unique("mcpknown");
    app.kontakt(&known, "subscribed").await;
    let new = unique("mcpdenied");
    for (name, args) in [
        ("contact_add", json!({"email": new})),
        (
            "contact_change_address",
            json!({"email": known, "new_email": new}),
        ),
    ] {
        let (err, text, _) = app.tool(&reader_token, name, args.clone()).await;
        assert!(err && text.contains("Recht"), "{name}: {text}");
        // A newsletter the person has no role for.
        let mut foreign = args;
        foreign["newsletter"] = json!("Verein Nord");
        let (err, text, _) = app.tool(&staff_token, name, foreign).await;
        assert!(err, "{name}: {text}");
    }
    assert!(app.store.contact_by_email(&new).await.is_err());
    assert_eq!(app.mail_anzahl(&new).await, 0);
    let in_other: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM contacts WHERE mandant_id <> 1")
        .fetch_one(app.store.pool())
        .await
        .unwrap();
    assert_eq!(in_other, 0);
    let pending: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM contacts WHERE request_email IS NOT NULL")
            .fetch_one(app.store.pool())
            .await
            .unwrap();
    assert_eq!(pending, 0);

    // With the right it works over the same endpoint.
    let (err, text, _) = app
        .tool(&staff_token, "contact_add", json!({"email": new}))
        .await;
    assert!(!err, "{text}");
    app.mail_id(&new, "Bitte bestätigen").await;
    let entry: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM audit_log WHERE action = 'kontakt.anlegen' AND actor = 'mcp'",
    )
    .fetch_one(app.store.pool())
    .await
    .unwrap();
    assert_eq!(entry, 1);
}
