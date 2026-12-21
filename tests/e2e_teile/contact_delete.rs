//! Deleting recipients (card 0DF14C52) against the running program: one and several over HTTP, the block against
//! adding the address again, the right, and the assistant.

use super::*;

async fn gone(app: &App, email: &str) -> bool {
    app.store.contact_by_email(email).await.is_err()
}

#[tokio::test]
async fn contact_delete_over_http_one_and_several_with_block() {
    let app = start().await;
    let w = app.verwalter(&["Verwaltung"]).await;
    let one = unique("delone");
    let two = unique("deltwo");
    let three = unique("delthree");
    let stays = unique("delstays");
    for email in [&one, &two, &three, &stays] {
        app.kontakt(email, "subscribed").await;
    }
    let id = |email: &String| {
        let app = &app;
        let email = email.clone();
        async move { app.contact(&email).await.id }
    };
    let (i1, i2, i3) = (id(&one).await, id(&two).await, id(&three).await);

    // Without confirmation nothing happens.
    let (s, v) = app
        .v_post(&w, "contacts/delete", json!({"contacts": [i1]}))
        .await;
    assert_eq!(s, 422, "{v}");
    assert!(!gone(&app, &one).await);

    // One, from the detail page.
    let v = app
        .ok_post(
            &w,
            "contacts/delete",
            json!({"contacts": [i1], "confirm": true}),
        )
        .await;
    assert_eq!(v["deleted"], 1, "{v}");
    assert_eq!(v["blocked"], 0, "{v}");
    assert!(gone(&app, &one).await);
    assert_eq!(app.v_get(&w, &format!("empfaenger/{i1}")).await.0, 404);

    // Several ticked in the list, with block.
    let v = app
        .ok_post(
            &w,
            "contacts/delete",
            json!({"contacts": [i2, i3, i1], "block": true, "confirm": true}),
        )
        .await;
    assert_eq!(v["deleted"], 2, "{v}");
    assert_eq!(v["blocked"], 2, "{v}");
    assert_eq!(v["missing"], 1, "{v}");
    assert!(gone(&app, &two).await && gone(&app, &three).await);
    assert!(!gone(&app, &stays).await);

    // The audit log names the count, never the address.
    let (_, log) = app.v_get(&w, "audit-log").await;
    let text = log.to_string();
    assert!(
        text.contains("2 Empfänger gelöscht, 2 Adressen gesperrt"),
        "{text}"
    );
    assert!(!text.contains(&two), "{text}");

    // A blocked address can neither sign up on the website nor be added without lifting the block.
    let before = app.mail_anzahl(&two).await;
    let r = app
        .post_json(
            "/api/anmelden",
            json!({"email": two, "einwilligung": true, "quelle": "e2e"}),
        )
        .await;
    assert_eq!(r.status(), 200);
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert_eq!(
        app.mail_anzahl(&two).await,
        before,
        "no mail to a blocked address"
    );
    assert!(gone(&app, &two).await);
    let (s, v) = app.v_post(&w, "empfaenger", json!({"email": two})).await;
    assert_eq!(s, 409, "{v}");
    assert_eq!(v["gesperrt"], true, "{v}");
    assert_eq!(v["darf_aufheben"], true, "{v}");
    assert!(gone(&app, &two).await);
    // Lifting the block on purpose adds the address with the normal confirmation mail.
    let (s, v) = app
        .v_post(&w, "empfaenger", json!({"email": two, "unblock": true}))
        .await;
    assert_eq!(s, 200, "{v}");
    assert!(!gone(&app, &two).await);
    // The one deleted without block may come back by signing up.
    app.subscribe(&one).await;
    assert!(!gone(&app, &one).await);
}

#[tokio::test]
async fn contact_delete_needs_its_own_right() {
    let app = start().await;
    let email = unique("delright");
    app.kontakt(&email, "subscribed").await;
    let id = app.contact(&email).await.id;
    // "Adresspflege" may add, change and unsubscribe, but not delete.
    let w = app.verwalter(&["Adresspflege"]).await;
    let (s, v) = app
        .v_post(
            &w,
            "contacts/delete",
            json!({"contacts": [id], "confirm": true}),
        )
        .await;
    assert_eq!(s, 403, "{v}");
    assert!(!gone(&app, &email).await);
    let (_, me) = app.v_get(&w, "sitzung").await;
    assert!(
        !me["rechte"]
            .as_array()
            .is_some_and(|r| r.iter().any(|r| r == "kontakte.loeschen")),
        "{me}"
    );
}

#[tokio::test]
async fn contact_delete_by_the_assistant_waits_for_confirmation() {
    let app = start().await;
    let a = unique("mcpdela");
    let b = unique("mcpdelb");
    app.kontakt(&a, "subscribed").await;
    app.kontakt(&b, "subscribed").await;
    let id_a = app.contact(&a).await.id;
    let mut mcp = app.mcp(&[]);

    let (err, text, d) = mcp.werkzeug("contact_delete", json!({"ids": [id_a], "emails": [b]}));
    assert!(!err, "{text}");
    assert!(
        text.starts_with("Noch nichts gelöscht") && text.contains(&a) && text.contains(&b),
        "{text}"
    );
    assert_eq!(d["would_delete"].as_array().map(Vec::len), Some(2), "{d}");
    assert!(!gone(&app, &a).await);

    let (err, text, d) = mcp.werkzeug(
        "contact_delete",
        json!({"ids": [id_a], "emails": [b, "nobody@example.test"], "block": true, "confirm": true}),
    );
    assert!(!err, "{text}");
    assert!(
        text.starts_with("2 Empfänger gelöscht") && text.contains("2 Adressen gesperrt"),
        "{text}"
    );
    assert_eq!(d["missing"], 1, "{d}");
    assert!(gone(&app, &a).await && gone(&app, &b).await);
    let mut c = app.store.pool().acquire().await.unwrap();
    assert!(
        newsletter::removal::is_blocked(&mut c, 1, &a)
            .await
            .unwrap()
    );
}
