//! Deactivating and deleting a customer (card 2599BBF6) against the running program: administration, public
//! pages and assistant.

use super::*;

const WEBSITE_KEY: &str = "second-customer-key-0123456789abcdef";

/// A second customer with its own mail server, website key and Turnstile secret.
async fn second_customer(app: &App, chef: &Verwalter, name: &str) -> (u64, String) {
    let id = app.ok_post(chef, "customers", json!({"name": name})).await["id"]
        .as_u64()
        .unwrap();
    let (s, v) = app
        .k_post(
            chef,
            id,
            "mail-servers",
            app.ms_eingabe(name, "club@example.test", true),
        )
        .await;
    assert_eq!(s, 200, "{v}");
    app.store_website_key(id, WEBSITE_KEY).await;
    app.store_turnstile_secret(id, "turnstile-geheim").await;
    let key: String = sqlx::query_scalar("SELECT kennung FROM mandanten WHERE id = ?")
        .bind(id)
        .fetch_one(app.store.pool())
        .await
        .unwrap();
    (id, key)
}

/// Sign-up on the customer's own page, returns the confirmation link.
async fn sign_up(app: &App, key: &str, email: &str) -> String {
    let r = app
        .post_json(
            "/api/subscribe",
            json!({"email": email, "einwilligung": true, "kunde": key}),
        )
        .await;
    assert_eq!(r.status(), 200);
    let path = format!("/c/{key}/confirm");
    app.mail_mit_link(email, "Bitte bestätigen Sie", &path, false)
        .await
}

/// Confirmed recipient of the customer, returns the unsubscribe link of the welcome mail.
async fn subscriber(app: &App, key: &str, email: &str) -> String {
    let confirm = sign_up(app, key, email).await;
    let r = app
        .post_json("/api/confirm", json!({"token": token(&confirm)}))
        .await;
    assert_eq!(r.status(), 200);
    let path = format!("/c/{key}/unsubscribe");
    app.mail_mit_link(email, "Willkommen", &path, false).await
}

/// A released send that still has a mail to deliver (far in the future, so nothing goes out by itself).
async fn open_campaign(app: &App, customer: u64, email: &str) -> u64 {
    let pool = app.store.pool();
    let id = sqlx::query(
        "INSERT INTO campaigns (mandant_id, subject, body_text, status, approved_at) \
         VALUES (?, 'Herbstfest', 'Hallo', 'draft', CURRENT_TIMESTAMP(3))",
    )
    .bind(customer)
    .execute(pool)
    .await
    .unwrap()
    .last_insert_id();
    sqlx::query(
        "INSERT INTO deliveries (campaign_id, contact_id, next_attempt_at) \
         SELECT ?, id, '2099-01-01' FROM contacts WHERE email = ? AND mandant_id = ?",
    )
    .bind(id)
    .bind(email)
    .bind(customer)
    .execute(pool)
    .await
    .unwrap();
    // Approve only now: the worker closes an approved campaign that has no open delivery yet.
    sqlx::query("UPDATE campaigns SET status = 'approved' WHERE id = ?")
        .bind(id)
        .execute(pool)
        .await
        .unwrap();
    id
}

async fn text_of(app: &App, sql: &'static str, id: u64) -> String {
    sqlx::query_scalar(sql)
        .bind(id)
        .fetch_one(app.store.pool())
        .await
        .unwrap()
}

async fn count(app: &App, sql: &'static str, id: u64) -> i64 {
    sqlx::query_scalar(sql)
        .bind(id)
        .fetch_one(app.store.pool())
        .await
        .unwrap()
}

/// Every table that names a customer, with the number of rows of `customer` (all must be gone after deleting).
async fn leftovers(app: &App, customer: u64) -> Vec<String> {
    let columns: Vec<(String, String)> = sqlx::query_as(
        "SELECT CONVERT(TABLE_NAME USING utf8mb4), CONVERT(COLUMN_NAME USING utf8mb4) \
         FROM information_schema.COLUMNS \
         WHERE TABLE_SCHEMA = DATABASE() AND COLUMN_NAME IN ('mandant_id', 'customer_id')",
    )
    .fetch_all(app.store.pool())
    .await
    .unwrap();
    assert!(columns.len() > 8, "{columns:?}");
    let mut left = vec![];
    for (table, column) in columns {
        let n: i64 = sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
            "SELECT COUNT(*) FROM `{table}` WHERE `{column}` = ?"
        )))
        .bind(customer)
        .fetch_one(app.store.pool())
        .await
        .unwrap();
        if n > 0 {
            left.push(format!("{table}.{column}: {n}"));
        }
    }
    left
}

#[tokio::test]
async fn customer_lifecycle_archive_stops_everything_but_unsubscribing() {
    let (turnstile, _) = turnstile_attrappe().await;
    let app = start_with(
        None,
        None,
        &[
            ("NEWSLETTER_TURNSTILE_VERIFY_URL", &turnstile),
            ("NEWSLETTER_TURNSTILE_SECRET", "turnstile-geheim"),
            (
                "NEWSLETTER_WEBSITE_KEY",
                "first-customer-key-0123456789abcdef",
            ),
        ],
    )
    .await;
    let chef = app.chef().await;
    let (id, key) = second_customer(&app, &chef, "Beispielverein West").await;
    let reader = unique("stays");
    let unsubscribe = subscriber(&app, &key, &reader).await;
    let pending = unique("pending");
    let confirm = sign_up(&app, &key, &pending).await;
    let campaign = open_campaign(&app, id, &reader).await;
    let (s, tag) = app.k_post(&chef, id, "tags", json!({"name": "Kurs"})).await;
    assert_eq!(s, 200, "{tag}");
    let (s, way) = app
        .k_post(
            &chef,
            id,
            "ways",
            json!({"name": "Kursanmeldung", "tag_id": tag["id"], "integration": "domain"}),
        )
        .await;
    assert_eq!(s, 200, "{way}");
    let public_id: String = sqlx::query_scalar("SELECT public_id FROM optin_ways WHERE id = ?")
        .bind(way["id"].as_u64().unwrap())
        .fetch_one(app.store.pool())
        .await
        .unwrap();
    sqlx::query("UPDATE optin_ways SET published = TRUE WHERE public_id = ?")
        .bind(&public_id)
        .execute(app.store.pool())
        .await
        .unwrap();
    // A person of this customer only, signed in.
    let now = chrono::Utc::now();
    let (member_id, _) = newsletter::benutzer::anlegen(
        &app.store.fuer(id),
        &unique("member"),
        "Mitglied",
        &["Verwaltung"],
        None,
        newsletter::benutzer::einladung_ttl(),
        now,
    )
    .await
    .unwrap();
    let (session, csrf) =
        newsletter::benutzer::sitzung_anlegen(&app.store, member_id, "127.0.0.1", now)
            .await
            .unwrap();
    let member = Verwalter {
        email: String::new(),
        token: session,
        csrf,
    };
    assert_eq!(app.website_anmelden(&unique("web"), WEBSITE_KEY).await, 200);

    // Only who manages all customers, and never the first customer.
    let (s, v) = app
        .v_post(&member, &format!("customers/{id}/archive"), json!({}))
        .await;
    assert_eq!(s, 403, "{v}");
    let (s, v) = app.v_post(&chef, "customers/1/archive", json!({})).await;
    assert_eq!(s, 409, "{v}");

    app.ok_post(&chef, &format!("customers/{id}/archive"), json!({}))
        .await;
    let (s, list) = app.v_get(&chef, "customers").await;
    assert_eq!(s, 200, "{list}");
    let row = list["mandanten"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["id"] == id)
        .unwrap();
    assert!(row["archived_at"].is_string(), "{row}");
    assert_eq!(row["archived_by"], "Leitung", "{row}");

    // Running and released sends are stopped.
    assert_eq!(
        text_of(&app, "SELECT status FROM campaigns WHERE id = ?", campaign).await,
        "paused"
    );

    // No sign-up on any path, and nothing new is stored.
    let contacts = "SELECT COUNT(*) FROM contacts WHERE mandant_id = ?";
    let before = count(&app, contacts, id).await;
    let late = unique("late");
    let r = app
        .post_json(
            "/api/subscribe",
            json!({"email": late, "einwilligung": true, "kunde": key}),
        )
        .await;
    assert_eq!(r.status(), 503);
    let r = app
        .post_json("/api/confirm", json!({"token": token(&confirm)}))
        .await;
    assert_eq!(r.status(), 503);
    assert_eq!(app.status_von(&pending, id).await, "pending");
    assert_eq!(app.website_anmelden(&late, WEBSITE_KEY).await, 503);
    let r = app
        .post_json(
            &format!("/api/ways/{public_id}"),
            json!({"email": late, "consent": true}),
        )
        .await;
    assert_eq!(r.status(), 503);
    assert_eq!(count(&app, contacts, id).await, before);
    let settings: Value = app
        .get(&format!("/api/settings?kunde={key}"))
        .await
        .json()
        .await
        .unwrap();
    assert_eq!(settings["paused"], true, "{settings}");

    // Unsubscribe links in old mails keep working.
    let path = unsubscribe.trim_start_matches(&app.base).to_string();
    assert_eq!(app.get(&path).await.status(), 200, "{path}");
    let r = app
        .post_json("/api/unsubscribe", json!({"token": token(&unsubscribe)}))
        .await;
    assert_eq!(r.status(), 200);
    assert_eq!(app.status_von(&reader, id).await, "unsubscribed");

    // The person of the customer sees nothing of it any more, and not another customer either.
    let (s, session) = app.v_get(&member, "session").await;
    assert_eq!(s, 200, "{session}");
    assert_eq!(session["mandanten"], json!([]), "{session}");
    assert_eq!(
        session["paused"],
        json!(["Beispielverein West"]),
        "{session}"
    );
    let (s, v) = app.v_get(&member, "recipients").await;
    assert_eq!(s, 403, "{v}");
    let (s, v) = app.k_post(&chef, id, "tags", json!({"name": "Neu"})).await;
    assert_eq!(s, 403, "nobody works in a deactivated customer: {v}");

    // Back on: sign-up works, the stopped send stays stopped until a person resumes it.
    app.ok_post(&chef, &format!("customers/{id}/restore"), json!({}))
        .await;
    let r = app
        .post_json("/api/confirm", json!({"token": token(&confirm)}))
        .await;
    assert_eq!(r.status(), 200);
    assert_eq!(app.status_von(&pending, id).await, "subscribed");
    assert_eq!(
        text_of(&app, "SELECT status FROM campaigns WHERE id = ?", campaign).await,
        "paused"
    );
    let (s, session) = app.v_get(&member, "session").await;
    assert_eq!(s, 200, "{session}");
    assert_eq!(session["mandant"]["id"], id, "{session}");
}

#[tokio::test]
async fn customer_lifecycle_delete_removes_exactly_this_customer() {
    let app = start().await;
    let chef = app.chef().await;
    let (id, key) = second_customer(&app, &chef, "Beispielverein Ost").await;
    let other = unique("other");
    app.subscribe(&other).await;
    let reader = unique("gone");
    let unsubscribe = subscriber(&app, &key, &reader).await;
    // Moved to the first customer before the deletion: stays, and the old link keeps working.
    let moved = unique("moved");
    let moved_link = subscriber(&app, &key, &moved).await;
    let moved_id: u64 = sqlx::query_scalar("SELECT id FROM contacts WHERE email = ?")
        .bind(&moved)
        .fetch_one(app.store.pool())
        .await
        .unwrap();
    let mut request = json!({"object_type": "recipient", "ids": [moved_id], "target_customer": 1,
        "consent_confirmed": true});
    let preview = app
        .k_post(&chef, id, "assign/preview", request.clone())
        .await
        .1;
    request["code"] = preview["code"].clone();
    let (s, v) = app.k_post(&chef, id, "assign", request).await;
    assert_eq!(s, 200, "{preview} {v}");
    let campaign = open_campaign(&app, id, &reader).await;
    let host = "news.club.example.test";
    sqlx::query("INSERT INTO customer_hosts (host, mandant_id) VALUES (?, ?)")
        .bind(host)
        .bind(id)
        .execute(app.store.pool())
        .await
        .unwrap();

    // One person exists only here, one also belongs to the first customer.
    let now = chrono::Utc::now();
    let only_here = unique("onlyhere");
    let both = unique("both");
    for (store, email, name) in [
        (app.store.fuer(id), &only_here, "Tom Test"),
        (app.store.fuer(id), &both, "Ida Idee"),
        (app.store.fuer(1), &both, "Ida Idee"),
    ] {
        newsletter::benutzer::anlegen(
            &store,
            email,
            name,
            &["Verwaltung"],
            None,
            newsletter::benutzer::einladung_ttl(),
            now,
        )
        .await
        .unwrap();
    }

    let delete = format!("customers/{id}/delete");
    let name = json!({"name": "Beispielverein Ost"});
    // Deleting works straight from an active newsletter: the preview names what goes, no deactivating first.
    let (s, preview) = app.v_get(&chef, &format!("customers/{id}/deletion")).await;
    assert_eq!(s, 200, "{preview}");
    assert_eq!(preview["name"], "Beispielverein Ost", "{preview}");
    assert_eq!(preview["recipients"], 1, "{preview}");
    assert_eq!(preview["campaigns"], 1, "{preview}");
    assert_eq!(preview["persons"], json!(["Tom Test"]), "{preview}");
    assert_eq!(preview["mails_in_flight"], 0, "{preview}");

    let proofs = app
        .http
        .get(format!(
            "{}/admin/api/customers/{id}/consent-proofs.csv",
            app.base
        ))
        .header("cookie", format!("nl_verwaltung={}", chef.token))
        .send()
        .await
        .unwrap();
    assert_eq!(proofs.status(), 200);
    assert!(
        proofs.headers()["content-disposition"]
            .to_str()
            .unwrap()
            .contains("attachment")
    );
    let csv = proofs.text().await.unwrap();
    let line = csv
        .lines()
        .find(|l| l.contains(&reader))
        .unwrap_or_else(|| panic!("{csv}"));
    let (ip, version): (String, String) = sqlx::query_as(
        "SELECT CAST(a.signup_ip AS CHAR), CAST(a.consent_text_version AS CHAR) FROM abos a \
         JOIN contacts c ON c.id = a.contact_id WHERE c.email = ?",
    )
    .bind(&reader)
    .fetch_one(app.store.pool())
    .await
    .unwrap();
    assert!(line.contains(&ip) && line.contains(&version), "{line}");
    assert!(!csv.contains(&other) && !csv.contains(&moved), "{csv}");

    // The name must match, and a mail on its way blocks the deletion.
    let (s, v) = app
        .v_post(&chef, &delete, json!({"name": "beispielverein ost"}))
        .await;
    assert_eq!(s, 409, "{v}");
    sqlx::query(
        "UPDATE deliveries SET status = 'sending', locked_at = UTC_TIMESTAMP(3) WHERE campaign_id = ?",
    )
    .bind(campaign)
    .execute(app.store.pool())
    .await
    .unwrap();
    let (s, v) = app.v_post(&chef, &delete, name.clone()).await;
    assert_eq!(s, 409, "{v}");
    assert_eq!(v["code"], "mails_in_flight", "{v}");
    sqlx::query("UPDATE deliveries SET status = 'pending', locked_at = NULL WHERE campaign_id = ?")
        .bind(campaign)
        .execute(app.store.pool())
        .await
        .unwrap();

    let done = app.ok_post(&chef, &delete, name).await;
    assert_eq!(done["recipients"], 1, "{done}");
    assert_eq!(done["persons"], 1, "{done}");

    assert_eq!(leftovers(&app, id).await, Vec::<String>::new());
    assert_eq!(
        count(&app, "SELECT COUNT(*) FROM mandanten WHERE id = ?", id).await,
        0
    );
    assert_eq!(
        count(
            &app,
            "SELECT COUNT(*) FROM campaigns WHERE id = ?",
            campaign
        )
        .await,
        0
    );
    assert_eq!(app.status_von(&other, 1).await, "subscribed");
    assert_eq!(app.status_von(&moved, 1).await, "subscribed");
    let users = "SELECT CAST(COUNT(*) AS SIGNED) FROM users WHERE email = ?";
    for (email, n) in [(&only_here, 0), (&both, 1), (&chef.email, 1)] {
        let found: i64 = sqlx::query_scalar(users)
            .bind(email)
            .fetch_one(app.store.pool())
            .await
            .unwrap();
        assert_eq!(found, n, "{email}");
    }
    // One line stays in the record of the first customer.
    let record: String = sqlx::query_scalar(
        "SELECT CAST(CONCAT_WS(' ', mandant_id, details) AS CHAR) FROM audit_log WHERE action = 'customer.delete'",
    )
    .fetch_one(app.store.pool())
    .await
    .unwrap();
    assert!(
        record.starts_with("1 ")
            && record.contains("Beispielverein Ost")
            && !record.contains(&reader),
        "{record}"
    );

    // The old unsubscribe link says that no mails come any more, also as one-click from the mail program.
    let path = unsubscribe.trim_start_matches(&app.base).to_string();
    let r = app.get(&path).await;
    assert_eq!(r.status(), 200, "{path}");
    let page = r.text().await.unwrap();
    assert!(
        page.contains("Diese Liste gibt es nicht mehr, Sie bekommen keine Mails mehr"),
        "{page}"
    );
    let r = app
        .http
        .post(unsubscribe.replace("/unsubscribe?", "/api/unsubscribe/one-click?"))
        .form(&[("List-Unsubscribe", "One-Click")])
        .send()
        .await
        .unwrap();
    assert!(r.status() == 200 || r.status() == 404, "{}", r.status());
    // One click with a token that is gone too: the key in the path still says why.
    let r = app
        .http
        .post(format!("{}/c/{key}/unsubscribe?token=gone", app.base))
        .form(&[("List-Unsubscribe", "One-Click")])
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 200);
    assert!(
        r.text()
            .await
            .unwrap()
            .contains("Diese Liste gibt es nicht mehr")
    );
    assert_eq!(app.get(&format!("/c/{key}/subscribe")).await.status(), 404);
    // Also on the customer's own address.
    let on_host = unsubscribe
        .trim_start_matches(&app.base)
        .replace(&format!("/c/{key}"), "");
    let r = app
        .http
        .get(format!("{}{on_host}", app.base))
        .header("host", host)
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 200);
    assert!(
        r.text()
            .await
            .unwrap()
            .contains("Diese Liste gibt es nicht mehr, Sie bekommen keine Mails mehr")
    );
    // The link of the moved recipient still unsubscribes.
    let r = app
        .post_json("/api/unsubscribe", json!({"token": token(&moved_link)}))
        .await;
    assert_eq!(r.status(), 200);
    assert_eq!(app.status_von(&moved, 1).await, "unsubscribed");
    let path = moved_link.trim_start_matches(&app.base).to_string();
    let r = app.get(&path).await;
    assert!(
        !r.text()
            .await
            .unwrap()
            .contains("Diese Liste gibt es nicht mehr, Sie bekommen keine Mails mehr")
    );

    // A new customer of the same name does not take over the old address.
    let again = app
        .ok_post(&chef, "customers", json!({"name": "Beispielverein Ost"}))
        .await["id"]
        .as_u64()
        .unwrap();
    let new_key = text_of(&app, "SELECT kennung FROM mandanten WHERE id = ?", again).await;
    assert_ne!(new_key, key);
}

#[tokio::test]
async fn customer_lifecycle_assistant_deletes_only_with_the_mailed_code() {
    let app = start().await;
    // Over stdio there is no signed-in person: the code goes to the test address.
    let person = unique("assistant");
    app.pruefadressen(&person).await;
    let mut mcp = app.mcp(&[]);
    let (err, text, d) = mcp.werkzeug("newsletter_create", json!({"name": "Beispielverein Süd"}));
    assert!(!err, "{text}");
    let id = d["id"].as_u64().unwrap();
    // Deactivating asks first.
    let mut args = json!({"newsletter": "Beispielverein Süd"});
    let (err, text, d) = mcp.werkzeug("newsletter_archive", args.clone());
    assert!(!err && d["changed"] == false, "{text}");
    args["confirmation_code"] = d["confirmation_code"].clone();
    let (err, text, d) = mcp.werkzeug("newsletter_archive", args.clone());
    assert!(!err && d["changed"] == true, "{text}");
    let (err, text, d) = mcp.werkzeug("newsletters", json!({}));
    assert!(
        !err && text.contains("Stillgelegt: Beispielverein Süd"),
        "{text} {d}"
    );
    let (err, text, _) = mcp.werkzeug(
        "newsletter_restore",
        json!({"newsletter": "Beispielverein Süd"}),
    );
    assert!(!err, "{text}");
    // Active again: deleting works from here, no deactivating needed.
    let (err, text, d) = mcp.werkzeug(
        "newsletter_consent_proofs",
        json!({"newsletter": "Beispielverein Süd"}),
    );
    assert!(!err, "{text}");
    assert!(d["csv"].as_str().unwrap().starts_with("E-Mail"), "{d}");

    // First call: only the preview, the code goes to the person by mail and is not in the answer.
    let (err, text, d) = mcp.werkzeug(
        "newsletter_delete",
        json!({"newsletter": "Beispielverein Süd"}),
    );
    assert!(!err, "{text}");
    assert_eq!(d["deleted"], false, "{d}");
    let mail = app.mail_id(&person, "Code zum endgültigen Löschen").await;
    let body = app.mail_text(&mail).await;
    assert!(body.contains("Beispielverein Süd"), "{body}");
    let i = body.find("Code: ").unwrap() + "Code: ".len();
    let code: String = body[i..].chars().take_while(char::is_ascii_digit).collect();
    assert_eq!(code.len(), 6, "{body}");
    assert!(
        !text.contains(&code) && !d.to_string().contains(&code),
        "{text} {d}"
    );

    let wrong = if code == "000000" { "000001" } else { "000000" };
    let (err, text, _) = mcp.werkzeug(
        "newsletter_delete",
        json!({"newsletter": "Beispielverein Süd", "code": wrong}),
    );
    assert!(err, "{text}");
    assert_eq!(
        count(&app, "SELECT COUNT(*) FROM mandanten WHERE id = ?", id).await,
        1
    );
    let (err, text, d) = mcp.werkzeug(
        "newsletter_delete",
        json!({"newsletter": "Beispielverein Süd", "code": code}),
    );
    assert!(!err, "{text}");
    assert_eq!(d["deleted"], true, "{d}");
    assert_eq!(
        count(&app, "SELECT COUNT(*) FROM mandanten WHERE id = ?", id).await,
        0
    );
}
