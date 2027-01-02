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
    assert_eq!(app.v_get(&w, &format!("recipients/{i1}")).await.0, 404);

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
            "/api/subscribe",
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
    let (s, v) = app.v_post(&w, "recipients", json!({"email": two})).await;
    assert_eq!(s, 409, "{v}");
    assert_eq!(v["gesperrt"], true, "{v}");
    assert_eq!(v["darf_aufheben"], true, "{v}");
    assert!(gone(&app, &two).await);
    // Lifting the block on purpose adds the address with the normal confirmation mail.
    let (s, v) = app
        .v_post(&w, "recipients", json!({"email": two, "unblock": true}))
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
    let (_, me) = app.v_get(&w, "session").await;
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

#[tokio::test]
async fn a_blocked_address_does_not_come_back_by_changing_an_address() {
    let app = start().await;
    let w = app.verwalter(&["Verwaltung"]).await;
    let blocked = unique("delchblocked");
    let other = unique("delchother");
    app.kontakt(&blocked, "subscribed").await;
    app.kontakt(&other, "subscribed").await;
    let blocked_id = app.contact(&blocked).await.id;
    let other_id = app.contact(&other).await.id;
    app.ok_post(
        &w,
        "contacts/delete",
        json!({"contacts": [blocked_id], "block": true, "confirm": true}),
    )
    .await;

    // Giving another recipient the blocked address: a notice, no mail, nothing changes.
    let path = format!("recipients/{other_id}/address");
    let (s, v) = app.v_post(&w, &path, json!({"email": blocked})).await;
    assert_eq!(s, 409, "{v}");
    assert_eq!(v["gesperrt"], true, "{v}");
    assert_eq!(v["darf_aufheben"], true, "{v}");
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert_eq!(
        app.mail_anzahl(&blocked).await,
        0,
        "no mail to a blocked address"
    );
    let (_, detail) = app.v_get(&w, &format!("recipients/{other_id}")).await;
    assert!(!detail.to_string().contains(&blocked), "{detail}");

    // Someone who may change addresses but not delete cannot lift the block.
    let care = app.verwalter(&["Adresspflege"]).await;
    let (s, v) = app.v_post(&care, &path, json!({"email": blocked})).await;
    assert_eq!(s, 409, "{v}");
    assert_eq!(v["darf_aufheben"], false, "{v}");
    let (s, v) = app
        .v_post(&care, &path, json!({"email": blocked, "unblock": true}))
        .await;
    assert_eq!(s, 403, "{v}");
    assert_eq!(app.mail_anzahl(&blocked).await, 0);

    // Lifting the block on purpose: then the confirmation mail goes out as usual.
    let (s, v) = app
        .v_post(&w, &path, json!({"email": blocked, "unblock": true}))
        .await;
    assert_eq!(s, 200, "{v}");
    app.mail_id(&blocked, "Bitte bestätigen").await;
}

/// The link from the mail of an address change, by the page's button and by the form without JavaScript: the block list
/// of the customer the person belongs to decides, whatever another customer has blocked.
#[tokio::test]
async fn a_confirmed_address_change_counts_the_block_list_of_the_own_customer() {
    let app = start().await;
    let w = app.verwalter(&["Verwaltung"]).await;
    let v = app
        .ok_post(&w, "customers", json!({"name": "Beispielverein"}))
        .await;
    let club = v["id"].as_u64().unwrap();
    let server = app.ms_eingabe("Beispielverein", "verein@example.test", true);
    let (s, v) = app.k_post(&w, club, "mail-servers", server).await;
    assert_eq!(s, 200, "{v}");

    for script in [true, false] {
        for (own_block, old, new) in [
            (true, unique("ownold"), unique("ownnew")),
            (false, unique("otherold"), unique("othernew")),
        ] {
            let case = format!("script: {script}, blocked by the own customer: {own_block}");
            // A confirmed recipient of the second customer.
            let (s, v) = app
                .k_post(&w, club, "recipients", json!({"email": old}))
                .await;
            assert_eq!(s, 200, "{case}: {v}");
            let id = v["id"].as_u64().unwrap();
            let l = app
                .mail_mit_link(
                    &old,
                    "Bitte bestätigen Sie",
                    "/c/beispielverein/confirm",
                    false,
                )
                .await;
            let r = app
                .post_json("/api/confirm", json!({"token": token(&l)}))
                .await;
            assert_eq!(r.status(), 200, "{case}");

            // The change is asked for, and its mail is in the mailbox.
            let path = format!("recipients/{id}/address");
            let (s, v) = app.k_post(&w, club, &path, json!({"email": new})).await;
            assert_eq!(s, 200, "{case}: {v}");
            let l = app
                .mail_mit_link(
                    &new,
                    "Bitte bestätigen Sie",
                    "/c/beispielverein/confirm",
                    false,
                )
                .await;

            // Meanwhile one of the two customers deletes and blocks the new address.
            let customer = if own_block { club } else { 1 };
            let blocked = sqlx::query(
                "INSERT INTO contacts (mandant_id, email, status, source, signup_at) \
                 VALUES (?, ?, 'subscribed', 'website', NOW(3))",
            )
            .bind(customer)
            .bind(&new)
            .execute(app.store.pool())
            .await
            .unwrap()
            .last_insert_id();
            let body = json!({"contacts": [blocked], "block": true, "confirm": true});
            let (s, v) = app.k_post(&w, customer, "contacts/delete", body).await;
            assert_eq!((s, &v["blocked"]), (200, &json!(1)), "{case}: {v}");

            let status = if script {
                app.post_json("/api/confirm", json!({"token": token(&l)}))
                    .await
                    .status()
            } else {
                let url = format!("{}/confirm?token={}", app.base, token(&l));
                app.http.post(url).send().await.unwrap().status()
            };
            assert_eq!(status, if own_block { 404 } else { 200 }, "{case}");
            let now: String = sqlx::query_scalar("SELECT email FROM contacts WHERE id = ?")
                .bind(id)
                .fetch_one(app.store.pool())
                .await
                .unwrap();
            assert_eq!(&now, if own_block { &old } else { &new }, "{case}");
        }
    }
}

/// Recipients whose address starts with `prefix`.
async fn hits(app: &App, prefix: &str) -> i64 {
    sqlx::query_scalar("SELECT COUNT(*) FROM contacts WHERE email LIKE ?")
        .bind(format!("{prefix}%"))
        .fetch_one(app.store.pool())
        .await
        .unwrap()
}

#[tokio::test]
async fn deleting_every_hit_of_a_filter_deletes_no_more_than_confirmed() {
    let app = start().await;
    let w = app.verwalter(&["Verwaltung"]).await;
    let tag = unique("delfilter");
    for i in 0..3 {
        app.kontakt(&format!("{tag}-{i}@example.test"), "subscribed")
            .await;
    }
    let filter = json!({"search": tag});
    // The dialog said 2, but by now 3 match: nothing is deleted.
    let (s, v) = app
        .v_post(
            &w,
            "contacts/delete",
            json!({"filter": filter, "count": 2, "confirm": true}),
        )
        .await;
    assert_eq!(s, 409, "{v}");
    assert_eq!(hits(&app, &tag).await, 3);
    // Without the confirmed number nothing is deleted either.
    let (s, v) = app
        .v_post(
            &w,
            "contacts/delete",
            json!({"filter": filter, "confirm": true}),
        )
        .await;
    assert_eq!(s, 422, "{v}");
    assert_eq!(hits(&app, &tag).await, 3);
    // The number the dialog showed matches: all of them go.
    let v = app
        .ok_post(
            &w,
            "contacts/delete",
            json!({"filter": filter, "count": 3, "confirm": true}),
        )
        .await;
    assert_eq!(v["deleted"], 3, "{v}");
    assert_eq!(hits(&app, &tag).await, 0);
}

/// Card 934BA115: the running program deletes nothing by itself until somebody who has seen the numbers switches the
/// periods on; the page and the assistant say the same.
#[tokio::test]
async fn deletion_periods_over_http_and_assistant_wait_for_a_yes() {
    let app = start().await;
    let w = app.verwalter(&["Verwaltung"]).await;
    let old = unique("longgone");
    app.kontakt(&old, "unsubscribed").await;
    sqlx::query("UPDATE contacts SET unsubscribed_at = '2016-05-01' WHERE email = ?")
        .bind(&old)
        .execute(app.store.pool())
        .await
        .unwrap();
    sqlx::query("UPDATE abos a JOIN contacts c ON c.id = a.contact_id SET a.unsubscribed_at = '2016-05-01' WHERE c.email = ?")
        .bind(&old)
        .execute(app.store.pool())
        .await
        .unwrap();
    let (s, v) = app.v_get(&w, "deletion-periods?years=3").await;
    assert_eq!(s, 200, "{v}");
    assert_eq!(v["periods"], Value::Null, "{v}");
    assert_eq!(v["due"]["unsubscribed"], 1, "{v}");

    let mut mcp = app.mcp(&[]);
    let (err, text, d) = mcp.werkzeug("deletion_periods", json!({}));
    assert!(!err && text.contains("ausgeschaltet"), "{text}");
    assert_eq!(d["due"]["unsubscribed"], 1, "{d}");
    let (err, text, d) = mcp.werkzeug("deletion_periods_save", json!({"years": 3}));
    assert!(!err && text.contains("Noch nichts geändert"), "{text}");
    assert_eq!(d["changed"], false, "{d}");
    // A yes to fewer addresses than are due is none.
    let args = json!({"years": 3, "confirm": true, "seen": 0});
    let (err, text, _) = mcp.werkzeug("deletion_periods_save", args);
    assert!(err, "{text}");
    let (_, v) = app.v_get(&w, "deletion-periods").await;
    assert_eq!(v["periods"], Value::Null, "{v}");
    let args = json!({"years": 3, "confirm": true, "seen": 1});
    let (err, text, d) = mcp.werkzeug("deletion_periods_save", args);
    assert!(!err, "{text}");
    assert_eq!(d["periods"]["years"], 3, "{d}");
    let (_, v) = app.v_get(&w, "deletion-periods").await;
    assert_eq!(v["periods"]["years"], 3, "{v}");
    assert!(!gone(&app, &old).await, "nothing goes on the first day");
    let (err, text, _) = mcp.werkzeug("deletion_periods_save", json!({"off": true}));
    assert!(!err, "{text}");
    let (_, v) = app.v_get(&w, "deletion-periods").await;
    assert_eq!(v["periods"], Value::Null, "{v}");
}

/// The running program deletes by itself what is due once the first day is over, and only that.
#[tokio::test]
async fn due_addresses_go_by_themselves_once_the_first_day_is_over() {
    let url = testdb::fresh_url().await;
    let app = start_with(Some(url.clone()), None, &[]).await;
    let w = app.verwalter(&["Verwaltung"]).await;
    let (old, reader) = (unique("duegone"), unique("duestays"));
    app.kontakt(&old, "unsubscribed").await;
    app.kontakt(&reader, "subscribed").await;
    for table in [
        "UPDATE contacts SET unsubscribed_at = '2016-05-01' WHERE status = 'unsubscribed'",
        "UPDATE abos SET unsubscribed_at = '2016-05-01' WHERE status = 'unsubscribed'",
    ] {
        sqlx::query(table).execute(app.store.pool()).await.unwrap();
    }
    app.ok_post(&w, "deletion-periods", json!({"years": 3, "seen": 1}))
        .await;
    assert!(!gone(&app, &old).await);
    // A day later the program runs again.
    sqlx::query("UPDATE mandanten SET deletion_from = deletion_from - INTERVAL 2 DAY")
        .execute(app.store.pool())
        .await
        .unwrap();
    drop(app);
    let app = start_with(Some(url), None, &[]).await;
    for _ in 0..100 {
        if gone(&app, &old).await {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert!(gone(&app, &old).await);
    assert!(!gone(&app, &reader).await);
}
