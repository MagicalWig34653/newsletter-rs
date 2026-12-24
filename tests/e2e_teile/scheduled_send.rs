//! Scheduled send (card 5DF8E4E1): plan, change and cancel in the administration and through the assistant,
//! the program as a process against MariaDB and Mailpit.

use super::*;
use chrono::{DateTime, Duration as ChronoDuration, Utc};

async fn readers(app: &App, tag: &str, count: usize) -> Vec<String> {
    let mut all = vec![];
    for i in 0..count {
        let email = unique(&format!("{tag}{i}"));
        app.kontakt(&email, "subscribed").await;
        all.push(email);
    }
    all
}

/// Test mail to a fresh address, the code from it.
async fn tested_code(app: &App, id: &str) -> String {
    let checker = unique("schedulecheck");
    app.cli(&["test", id, &checker]);
    let mail = app.mail_id(&checker, "[Test]").await;
    code_aus(&app.mail_text(&mail).await)
}

fn in_(seconds: i64) -> String {
    (Utc::now() + ChronoDuration::seconds(seconds)).to_rfc3339()
}

async fn count(app: &App, sql: &str, id: &str) -> i64 {
    sqlx::query_scalar(sqlx::AssertSqlSafe(sql.to_string()))
        .bind(id.parse::<u64>().unwrap())
        .fetch_one(app.store.pool())
        .await
        .unwrap()
}

/// The earliest and latest time a delivery is due.
async fn due(app: &App, id: &str) -> (DateTime<Utc>, DateTime<Utc>) {
    let (first, last): (chrono::NaiveDateTime, chrono::NaiveDateTime) = sqlx::query_as(
        "SELECT MIN(next_attempt_at), MAX(next_attempt_at) FROM deliveries WHERE campaign_id = ?",
    )
    .bind(id.parse::<u64>().unwrap())
    .fetch_one(app.store.pool())
    .await
    .unwrap();
    (first.and_utc(), last.and_utc())
}

#[tokio::test]
async fn scheduled_send_goes_out_by_itself_at_the_chosen_time() {
    let app = start().await;
    let w = app.verwalter(&["Verwaltung"]).await;
    let all = readers(&app, "plan", 2).await;
    let id = app.newsletter("Öffnungszeiten");
    let code = tested_code(&app, &id).await;

    // A time that has passed is refused and nothing is released.
    let (s, j) = app
        .v_post(
            &w,
            &format!("campaigns/{id}/release"),
            json!({"code": code, "send_at": in_(-60)}),
        )
        .await;
    assert_eq!(s, 409, "{j}");
    assert!(j.to_string().contains("schon vorbei"), "{j}");

    let at = Utc::now() + ChronoDuration::seconds(8);
    let j = app
        .ok_post(
            &w,
            &format!("campaigns/{id}/release"),
            json!({"code": code, "send_at": at.to_rfc3339()}),
        )
        .await;
    assert_eq!(j["sendungen"], 2, "{j}");
    assert!(j["scheduled_at"].is_string(), "{j}");

    let (_, one) = app.v_get(&w, &format!("campaigns/{id}")).await;
    assert!(one["versand"]["scheduled_at"].is_string(), "{one}");
    assert!(
        one["versand"]["zustand"]
            .as_str()
            .unwrap()
            .starts_with("geplant für "),
        "{one}"
    );
    app.wait_for_delivery_pass().await;
    for email in &all {
        assert_eq!(app.mails_an(email).await.len(), 0, "too early: {email}");
    }

    app.warte_auf_bericht(&id, |b| b["status"] == "done").await;
    for email in &all {
        assert_eq!(app.mails_an(email).await.len(), 1, "{email}");
    }
    assert_eq!(
        count(
            &app,
            "SELECT COUNT(*) FROM deliveries d JOIN campaigns c ON c.id = d.campaign_id \
             WHERE c.id = ? AND d.sent_at < c.scheduled_at",
            &id
        )
        .await,
        0
    );
}

#[tokio::test]
async fn scheduled_send_is_rescheduled_cancelled_and_sent_now() {
    let app = start().await;
    let w = app.verwalter(&["Verwaltung"]).await;
    let all = readers(&app, "change", 2).await;
    let id = app.newsletter("Sommerfest");
    let code = tested_code(&app, &id).await;
    app.ok_post(
        &w,
        &format!("campaigns/{id}/release"),
        json!({"code": code, "send_at": in_(3600)}),
    )
    .await;

    // Another time.
    let later = Utc::now() + ChronoDuration::hours(2);
    app.ok_post(
        &w,
        &format!("campaigns/{id}/schedule"),
        json!({"send_at": later.to_rfc3339()}),
    )
    .await;
    let (first, last) = due(&app, &id).await;
    assert_eq!(first.timestamp(), later.timestamp());
    assert_eq!(last.timestamp(), later.timestamp());
    let (s, j) = app
        .v_post(
            &w,
            &format!("campaigns/{id}/schedule"),
            json!({"send_at": in_(-60)}),
        )
        .await;
    assert_eq!(s, 409, "{j}");

    // Cancelled: a draft again, nothing queued, the old code is void.
    app.ok_post(&w, &format!("campaigns/{id}/cancel"), json!({}))
        .await;
    let (_, one) = app.v_get(&w, &format!("campaigns/{id}")).await;
    assert_eq!(one["versand"]["status"], "draft", "{one}");
    assert!(one["versand"]["scheduled_at"].is_null(), "{one}");
    assert_eq!(
        count(
            &app,
            "SELECT COUNT(*) FROM deliveries WHERE campaign_id = ?",
            &id
        )
        .await,
        0
    );
    let (s, j) = app
        .v_post(
            &w,
            &format!("campaigns/{id}/release"),
            json!({"code": code}),
        )
        .await;
    assert_eq!(s, 409, "old code: {j}");
    app.wait_for_delivery_pass().await;
    assert_eq!(app.mails_an(&all[0]).await.len(), 0);

    // Planned again, then sent now.
    let code = tested_code(&app, &id).await;
    app.ok_post(
        &w,
        &format!("campaigns/{id}/release"),
        json!({"code": code, "send_at": in_(3600)}),
    )
    .await;
    app.ok_post(
        &w,
        &format!("campaigns/{id}/schedule"),
        json!({"send_at": null}),
    )
    .await;
    app.warte_auf_bericht(&id, |b| b["status"] == "done").await;
    for email in &all {
        assert_eq!(app.mails_an(email).await.len(), 1, "{email}");
    }

    // Finished sends are neither moved nor cancelled.
    for (path, body) in [
        ("schedule", json!({"send_at": in_(3600)})),
        ("cancel", json!({})),
    ] {
        let (s, j) = app
            .v_post(&w, &format!("campaigns/{id}/{path}"), body)
            .await;
        assert_eq!(s, 409, "{path}: {j}");
        assert!(j.to_string().contains("schon abgeschlossen"), "{path}: {j}");
    }

    let actions: Vec<String> = sqlx::query_scalar(
        "SELECT action FROM audit_log WHERE object_type = 'campaign' AND object_id = ? ORDER BY id",
    )
    .bind(id.parse::<u64>().unwrap())
    .fetch_all(app.store.pool())
    .await
    .unwrap();
    for wanted in [
        "campaign.schedule",
        "campaign.reschedule",
        "campaign.cancel",
    ] {
        assert!(actions.iter().any(|a| a == wanted), "{wanted}: {actions:?}");
    }
}

#[tokio::test]
async fn scheduled_send_needs_the_release_right() {
    let app = start().await;
    newsletter::benutzer::create_role(
        &app.store,
        "Redaktion",
        "Newsletter schreiben",
        &["versand.lesen", "versand.bearbeiten"],
        "web",
        None,
        Utc::now(),
    )
    .await
    .unwrap();
    let w = app.verwalter(&["Redaktion"]).await;
    for path in ["schedule", "cancel"] {
        let (s, j) = app
            .v_post(&w, &format!("campaigns/1/{path}"), json!({}))
            .await;
        assert_eq!(s, 403, "{path}: {j}");
    }
}

#[tokio::test]
async fn scheduled_send_through_the_assistant_in_german_time() {
    let app = start().await;
    let all = readers(&app, "assistant", 2).await;
    let id = app.newsletter("Praxisurlaub");
    let number: u64 = id.parse().unwrap();
    let code = tested_code(&app, &id).await;
    let mut mcp = app.mcp(&[]);

    // Without an offset the time is German time: 1 July 08:00 is 06:00 UTC.
    let year = Utc::now().format("%Y").to_string().parse::<i32>().unwrap() + 1;
    let (error, text, data) = mcp.werkzeug(
        "freigeben",
        json!({"id": number, "freigabe_code": code, "send_at": format!("{year}-07-01T08:00")}),
    );
    assert!(!error, "{text}");
    assert!(
        text.contains(&format!("01.07.{year} um 08:00 Uhr")),
        "{text}"
    );
    assert!(
        data["scheduled_at"]
            .as_str()
            .unwrap()
            .contains("08:00:00+02:00"),
        "{data}"
    );
    assert_eq!(
        due(&app, &id).await.0.to_rfc3339(),
        format!("{year}-07-01T06:00:00+00:00")
    );

    let (_, text, _) = mcp.werkzeug("campaign_list", json!({}));
    assert!(text.contains("geplant für"), "{text}");
    let (_, text, data) = mcp.werkzeug("bericht", json!({"id": number}));
    assert!(text.contains("geplant für"), "{text}");
    assert!(data["scheduled_at"].is_string(), "{data}");

    let (error, text, _) = mcp.werkzeug(
        "send_reschedule",
        json!({"id": number, "send_at": format!("{year}-07-02T10:00")}),
    );
    assert!(!error, "{text}");
    assert!(
        text.contains(&format!("02.07.{year} um 10:00 Uhr")),
        "{text}"
    );

    let (error, text, _) = mcp.werkzeug("send_cancel", json!({"id": number}));
    assert!(!error, "{text}");
    assert!(text.contains("nichts verschickt"), "{text}");
    let (error, text, _) = mcp.werkzeug("send_cancel", json!({"id": number}));
    assert!(error, "{text}");

    // Planned once more; who leaves before the time gets nothing.
    let code = tested_code(&app, &id).await;
    let (error, text, _) = mcp.werkzeug(
        "freigeben",
        json!({"id": number, "freigabe_code": code, "send_at": in_(6)}),
    );
    assert!(!error, "{text}");
    sqlx::query("UPDATE contacts SET status = 'unsubscribed' WHERE email = ?")
        .bind(&all[1])
        .execute(app.store.pool())
        .await
        .unwrap();
    app.warte_auf_bericht(&id, |b| b["status"] == "done").await;
    assert_eq!(app.mails_an(&all[0]).await.len(), 1);
    assert_eq!(app.mails_an(&all[1]).await.len(), 0);

    let (error, text, _) = mcp.werkzeug("send_reschedule", json!({"id": number, "send_at": null}));
    assert!(error && text.contains("schon abgeschlossen"), "{text}");
}
