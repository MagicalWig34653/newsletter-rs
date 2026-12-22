//! Deleting drafts, one or several (card 706E4407), against the running program: over HTTP and the assistant.

use super::*;

async fn draft(app: &App, w: &Verwalter, subject: &str) -> u64 {
    let v = app
        .ok_post(
            w,
            "campaigns",
            json!({"betreff": subject, "text": "Hallo."}),
        )
        .await;
    v["id"].as_u64().unwrap_or_else(|| panic!("{v}"))
}

/// A campaign that was released and went out.
async fn sent(app: &App, subject: &str) -> u64 {
    app.kontakt(&unique("deletereader"), "subscribed").await;
    let id = app.newsletter(subject);
    app.freigeben(&id).await;
    app.warte_auf_bericht(&id, |b| b["status"] == "done").await;
    id.parse().unwrap()
}

async fn status(app: &App, w: &Verwalter, id: u64) -> u16 {
    app.v_get(w, &format!("campaigns/{id}")).await.0
}

/// Subjects of the deleted drafts in the audit log, oldest first.
async fn logged(app: &App) -> Vec<(String, String)> {
    sqlx::query_as(
        "SELECT actor, details FROM audit_log WHERE action = 'campaign.delete' ORDER BY id",
    )
    .fetch_all(app.store.pool())
    .await
    .unwrap()
}

#[tokio::test]
async fn draft_delete_over_http_removes_only_unreleased_drafts_after_confirmation() {
    let app = start().await;
    let w = app.verwalter(&["Verwaltung"]).await;
    let gone = sent(&app, "Verschickt").await;
    let a = draft(&app, &w, "Erster").await;
    let b = draft(&app, &w, "Zweiter").await;
    let kept = draft(&app, &w, "Bleibt").await;

    // Without confirmation nothing happens.
    let (s, v) = app
        .v_post(&w, "drafts/delete", json!({"ids": [a, b]}))
        .await;
    assert_eq!(s, 422, "{v}");
    assert_eq!(status(&app, &w, a).await, 200);
    assert!(logged(&app).await.is_empty());

    let v = app
        .ok_post(
            &w,
            "drafts/delete",
            json!({"ids": [a, b, gone, b, 999999], "confirm": true}),
        )
        .await;
    assert_eq!(
        v["deleted"],
        json!([{"id": a, "subject": "Erster"}, {"id": b, "subject": "Zweiter"}]),
        "{v}"
    );
    assert_eq!(
        v["skipped"],
        json!([{"id": gone, "subject": "Verschickt"}]),
        "{v}"
    );
    assert_eq!(v["missing"], 1, "{v}");
    assert_eq!(status(&app, &w, a).await, 404);
    assert_eq!(status(&app, &w, b).await, 404);
    assert_eq!(status(&app, &w, gone).await, 200);
    assert_eq!(status(&app, &w, kept).await, 200);
    assert_eq!(
        logged(&app).await,
        vec![
            ("web".to_string(), "„Erster“".to_string()),
            ("web".to_string(), "„Zweiter“".to_string())
        ]
    );
}

#[tokio::test]
async fn draft_delete_needs_the_right_to_edit_the_draft() {
    let app = start().await;
    let w = app.verwalter(&["Verwaltung"]).await;
    let id = draft(&app, &w, "Nur lesen").await;
    newsletter::benutzer::create_role(
        &app.store,
        "Lesende",
        "",
        &["versand.lesen"],
        "web",
        None,
        chrono::Utc::now(),
    )
    .await
    .unwrap();
    let reader = app.verwalter(&["Lesende"]).await;

    let (s, v) = app
        .v_post(
            &reader,
            "drafts/delete",
            json!({"ids": [id], "confirm": true}),
        )
        .await;
    assert_eq!(s, 403, "{v}");
    assert_eq!(status(&app, &w, id).await, 200);
    // The list says per draft whether this person may delete it.
    let (_, list) = app.v_get(&reader, "campaigns").await;
    assert_eq!(list["versaende"][0]["editable"], false, "{list}");
    let (_, list) = app.v_get(&w, "campaigns").await;
    assert_eq!(list["versaende"][0]["editable"], true, "{list}");
}

#[tokio::test]
async fn draft_delete_by_the_assistant_waits_for_confirmation() {
    let app = start().await;
    let w = app.verwalter(&["Verwaltung"]).await;
    let gone = sent(&app, "Schon raus").await;
    let a = draft(&app, &w, "Herbst").await;
    let b = draft(&app, &w, "Winter").await;
    let mut mcp = app.mcp(&[]);

    let (err, text, d) = mcp.werkzeug("draft_delete", json!({"ids": [a, b, gone]}));
    assert!(!err, "{text}");
    assert!(
        text.contains("Noch nichts gelöscht")
            && text.contains("„Herbst“")
            && text.contains("„Winter“"),
        "{text}"
    );
    assert_eq!(d["deleted"], json!([]), "{d}");
    assert_eq!(status(&app, &w, a).await, 200);

    let (err, text, d) = mcp.werkzeug(
        "draft_delete",
        json!({"ids": [a, b, gone], "confirm": true}),
    );
    assert!(!err, "{text}");
    assert!(
        text.starts_with("2 Entwürfe gelöscht") && text.contains("„Schon raus“"),
        "{text}"
    );
    assert_eq!(d["deleted"].as_array().map(Vec::len), Some(2), "{d}");
    assert_eq!(status(&app, &w, a).await, 404);
    assert_eq!(status(&app, &w, b).await, 404);
    assert_eq!(status(&app, &w, gone).await, 200);
    assert_eq!(
        logged(&app).await,
        vec![
            ("mcp".to_string(), "„Herbst“".to_string()),
            ("mcp".to_string(), "„Winter“".to_string())
        ]
    );
}
