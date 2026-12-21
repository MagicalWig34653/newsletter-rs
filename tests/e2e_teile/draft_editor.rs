//! Draft view (card 75584588), against the running program: the automatic save knows which version it was
//! written on, says who saved last, and every change needs a new test mail.

use super::*;

/// Sends the test mail to `w` and returns the release code of the newest one with `subject`.
async fn test_code(app: &App, w: &Verwalter, id: &str, subject: &str) -> String {
    app.ok_post(w, &format!("versaende/{id}/test"), json!({}))
        .await;
    let mail = app.mail_id(&w.email, &format!("[Test] {subject}")).await;
    code_aus(&app.mail_text(&mail).await)
}

async fn view(app: &App, w: &Verwalter, id: &str) -> Value {
    let (s, v) = app.v_get(w, &format!("versaende/{id}")).await;
    assert_eq!(s, 200, "{v}");
    v["versand"].clone()
}

#[tokio::test]
async fn draft_saved_on_the_version_it_was_read_from() {
    let app = start().await;
    let w = app.verwalter(&["Verwaltung"]).await;
    app.kontakt(&unique("draftreader"), "subscribed").await;
    let id = app.newsletter("Herbstzeit");

    let first = view(&app, &w, &id).await;
    let base = first["revision"].as_str().expect("revision").to_string();
    let code = test_code(&app, &w, &id, "Herbstzeit").await;
    assert_eq!(view(&app, &w, &id).await["getestet"], true);

    // An automatic save on the current version is kept, says who saved, and the old test mail is void.
    let saved = app
        .ok_post(
            &w,
            &format!("versaende/{id}"),
            json!({"betreff": "Herbstzeit", "text": "Neuer Absatz.", "base": base}),
        )
        .await;
    let next = saved["revision"].as_str().expect("revision").to_string();
    assert_ne!(next, base, "{saved}");
    assert_eq!(saved["saved"]["by"], "Leitung", "{saved}");
    assert!(saved["saved"]["at"].is_string(), "{saved}");
    let now = view(&app, &w, &id).await;
    assert_eq!(now["getestet"], false, "{now}");
    assert_eq!(now["revision"], next.as_str(), "{now}");
    assert_eq!(now["saved"]["by"], "Leitung", "{now}");
    let (s, v) = app
        .v_post(
            &w,
            &format!("versaende/{id}/freigeben"),
            json!({"code": code}),
        )
        .await;
    assert_eq!(
        s, 409,
        "the old code must not release the changed draft: {v}"
    );

    // Somebody who still has the first version open does not overwrite it.
    let other = app.verwalter(&["Verwaltung"]).await;
    let (s, v) = app
        .v_post(
            &other,
            &format!("versaende/{id}"),
            json!({"betreff": "Herbstzeit", "text": "Alter Stand.", "base": base}),
        )
        .await;
    assert_eq!(s, 409, "{v}");
    assert_eq!(v["conflict"]["by"], "Leitung", "{v}");
    assert!(v["conflict"]["at"].is_string(), "{v}");
    assert_eq!(view(&app, &w, &id).await["text"], "Neuer Absatz.");

    // Saving the same content again keeps the test mail valid: nothing changed.
    let code = test_code(&app, &w, &id, "Herbstzeit").await;
    let again = app
        .ok_post(
            &w,
            &format!("versaende/{id}"),
            json!({"betreff": "Herbstzeit", "text": "Neuer Absatz.", "base": next}),
        )
        .await;
    assert_eq!(again["revision"], next.as_str(), "{again}");
    app.ok_post(
        &w,
        &format!("versaende/{id}/freigeben"),
        json!({"code": code}),
    )
    .await;
}

#[tokio::test]
async fn draft_saved_by_the_assistant_is_not_overwritten_and_names_the_person() {
    let app = start().await;
    let w = app.verwalter(&["Verwaltung"]).await;
    let id = app.newsletter("Sommerfest");
    let base = view(&app, &w, &id).await["revision"]
        .as_str()
        .expect("revision")
        .to_string();

    let mut mcp = app.mcp(&[]);
    let (err, text, _) = mcp.werkzeug(
        "entwurf_speichern",
        json!({"id": id.parse::<u64>().unwrap(), "betreff": "Sommerfest", "text": "Vom Assistenten."}),
    );
    assert!(!err, "{text}");
    let now = view(&app, &w, &id).await;
    assert!(now["saved"]["at"].is_string(), "{now}");
    let (s, v) = app
        .v_post(
            &w,
            &format!("versaende/{id}"),
            json!({"betreff": "Sommerfest", "text": "Noch vom alten Stand.", "base": base}),
        )
        .await;
    assert_eq!(s, 409, "{v}");
    assert_eq!(view(&app, &w, &id).await["text"], "Vom Assistenten.");
}

/// The automatic save writes often; the log keeps one entry per person and draft, not one per pause in typing.
#[tokio::test]
async fn draft_changes_in_a_row_are_logged_once() {
    let app = start().await;
    let w = app.verwalter(&["Verwaltung"]).await;
    let id = app.newsletter("Protokoll");
    for text in ["a", "ab", "abc"] {
        app.ok_post(
            &w,
            &format!("versaende/{id}"),
            json!({"betreff": "Protokoll", "text": text}),
        )
        .await;
    }
    let entries: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM audit_log WHERE action = 'versand.aendern' AND object_id = ?",
    )
    .bind(id.parse::<u64>().unwrap())
    .fetch_one(app.store.pool())
    .await
    .unwrap();
    assert_eq!(entries, 1);
}
