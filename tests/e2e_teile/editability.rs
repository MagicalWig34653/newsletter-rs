//! Everything stays editable later (card D3F4F627), against the running program: per object create, change the
//! state, then edit.

use super::*;

/// Contacts who confirmed the subscription.
async fn subscribers(app: &App, tag: &str, count: usize) -> Vec<String> {
    let mut all = vec![];
    for i in 0..count {
        let email = unique(&format!("{tag}{i}"));
        app.kontakt(&email, "subscribed").await;
        all.push(email);
    }
    all
}

/// Subjects of the mails that arrived at `to`.
async fn subjects(app: &App, to: &str) -> Vec<String> {
    app.mails_an(to)
        .await
        .iter()
        .map(|m| m["Subject"].as_str().unwrap_or_default().to_string())
        .collect()
}

async fn lift_limit(app: &App) {
    sqlx::query("UPDATE mailserver SET pro_minute = 0")
        .execute(app.store.pool())
        .await
        .unwrap();
}

#[tokio::test]
async fn editability_paused_campaign_is_corrected_tested_and_resumed() {
    let app = start_with(None, None, &[("NEWSLETTER_SEND_PER_MINUTE", "1")]).await;
    let w = app.verwalter(&["Verwaltung"]).await;
    let all = subscribers(&app, "paused", 3).await;
    let id = app.newsletter("Herbstangebot");
    app.freigeben(&id).await;
    app.warte_auf_bericht(&id, |b| b["sent"] == 1).await;
    app.ok_post(&w, &format!("versaende/{id}/anhalten"), json!({}))
        .await;
    lift_limit(&app).await;

    let change = json!({"betreff": "Herbstangebot, korrigiert", "text": "Neuer Termin: Freitag."});
    app.ok_post(&w, &format!("versaende/{id}"), change).await;
    // The new version was never tested: it must not go out.
    let (s, v) = app
        .v_post(&w, &format!("versaende/{id}/fortsetzen"), json!({}))
        .await;
    assert_eq!(s, 409, "{v}");

    app.ok_post(&w, &format!("versaende/{id}/test"), json!({}))
        .await;
    let mail = app
        .mail_id(&w.email, "[Test] Herbstangebot, korrigiert")
        .await;
    let code = code_aus(&app.mail_text(&mail).await);
    let wrong = if code == "000000" { "000001" } else { "000000" };
    let (s, v) = app
        .v_post(
            &w,
            &format!("versaende/{id}/fortsetzen"),
            json!({"code": wrong}),
        )
        .await;
    assert_eq!(s, 409, "{v}");
    app.ok_post(
        &w,
        &format!("versaende/{id}/fortsetzen"),
        json!({"code": code}),
    )
    .await;
    app.warte_auf_bericht(&id, |b| b["status"] == "done").await;

    let mut old = 0;
    let mut new = 0;
    for email in &all {
        match subjects(&app, email).await.as_slice() {
            [s] if s == "Herbstangebot" => old += 1,
            [s] if s == "Herbstangebot, korrigiert" => new += 1,
            other => panic!("{email}: {other:?}"),
        }
    }
    assert_eq!((old, new), (1, 2));
    // The report says that the text changed on the way and how many already had the mail.
    let (s, v) = app.v_get(&w, &format!("versaende/{id}")).await;
    assert_eq!(s, 200, "{v}");
    assert!(v["bericht"]["changed_at"].is_string(), "{v}");
    assert_eq!(v["bericht"]["sent_before_change"], 1, "{v}");
}

#[tokio::test]
async fn editability_sent_campaign_becomes_a_new_draft() {
    let app = start().await;
    let w = app.verwalter(&["Verwaltung"]).await;
    subscribers(&app, "sent", 1).await;
    let id = app.newsletter("Sommerpause");
    app.freigeben(&id).await;
    app.warte_auf_bericht(&id, |b| b["status"] == "done").await;

    let v = app
        .ok_post(&w, &format!("versaende/{id}/copy"), json!({}))
        .await;
    let copy = v["id"].as_u64().unwrap_or_else(|| panic!("{v}"));
    app.ok_post(
        &w,
        &format!("versaende/{copy}"),
        json!({"betreff": "Winterpause", "text": "Bis bald."}),
    )
    .await;
    let (_, draft) = app.v_get(&w, &format!("versaende/{copy}")).await;
    assert_eq!(draft["versand"]["status"], "draft", "{draft}");
    assert_eq!(draft["versand"]["betreff"], "Winterpause", "{draft}");
    let (_, sent) = app.v_get(&w, &format!("versaende/{id}")).await;
    assert_eq!(sent["versand"]["status"], "done", "{sent}");
    assert_eq!(sent["versand"]["betreff"], "Sommerpause", "{sent}");
}

#[tokio::test]
async fn editability_rights_group_with_members_is_renamed() {
    let app = start().await;
    let chef = app.chef().await;
    let v = app
        .ok_post(
            &chef,
            "gruppen",
            json!({"name": "Aushilfen", "beschreibung": "Im Sommer", "rechte": ["kontakte.lesen"]}),
        )
        .await;
    let id = v["id"].as_u64().unwrap_or_else(|| panic!("{v}"));
    let email = unique("aushilfe");
    newsletter::benutzer::anlegen(
        &app.store,
        &email,
        "Ari Aushilfe",
        &["Aushilfen"],
        None,
        newsletter::benutzer::einladung_ttl(),
        chrono::Utc::now(),
    )
    .await
    .unwrap();

    app.ok_post(
        &chef,
        &format!("gruppen/{id}"),
        json!({"name": "Vertretung", "beschreibung": "Das ganze Jahr"}),
    )
    .await;
    let (_, v) = app.v_get(&chef, "gruppen").await;
    let group = v["gruppen"]
        .as_array()
        .unwrap()
        .iter()
        .find(|g| g["id"] == id)
        .unwrap_or_else(|| panic!("{v}"));
    assert_eq!(group["name"], "Vertretung", "{group}");
    assert_eq!(group["beschreibung"], "Das ganze Jahr", "{group}");
    assert_eq!(group["mitglieder"], 1, "{group}");
    // A name another group has is refused.
    let (s, v) = app
        .v_post(
            &chef,
            &format!("gruppen/{id}"),
            json!({"name": "Verwaltung", "beschreibung": ""}),
        )
        .await;
    assert_eq!(s, 409, "{v}");

    // The same through the assistant, rights only after the person's yes.
    let mut mcp = app.mcp(&[]);
    let (err, text, d) = mcp.werkzeug("rights_groups", json!({}));
    assert!(!err && d.to_string().contains("Vertretung"), "{text}");
    let mut args = json!({"group": "Vertretung", "name": "Springer", "rights": ["versand.lesen"]});
    let (err, text, d) = mcp.werkzeug("rights_group_edit", args.clone());
    assert!(!err && d["changed"] == false, "{text}");
    args["confirmation_code"] = d["confirmation_code"].clone();
    let (err, text, d) = mcp.werkzeug("rights_group_edit", args);
    assert!(!err && d["changed"] == true, "{text}");
    let (_, v) = app.v_get(&chef, "gruppen").await;
    let group = v["gruppen"]
        .as_array()
        .unwrap()
        .iter()
        .find(|g| g["id"] == id)
        .unwrap();
    assert_eq!(group["name"], "Springer", "{group}");
    assert_eq!(group["rechte"], json!(["versand.lesen"]), "{group}");
    assert_eq!(group["beschreibung"], "Das ganze Jahr", "{group}");
}

#[tokio::test]
async fn editability_customer_name_and_settings_through_the_assistant() {
    let app = start().await;
    let chef = app.chef().await;
    let v = app
        .ok_post(&chef, "mandanten", json!({"name": "Praxis Nord"}))
        .await;
    let id = v["id"].as_u64().unwrap_or_else(|| panic!("{v}"));
    let mut mcp = app.mcp(&[]);
    let (err, text, _) = mcp.werkzeug(
        "newsletter_rename",
        json!({"customer": "Praxis Nord", "name": "Praxis Süd"}),
    );
    assert!(!err, "{text}");
    let (err, text, d) = mcp.werkzeug(
        "newsletter_settings_save",
        json!({"customer": "Praxis Süd", "heading": "Neues aus dem Süden", "accent_color": "#0054a3"}),
    );
    assert!(!err && d["changed"] == true, "{text}");
    // Where reports and test mails go changes only after the person's yes.
    let mut args = json!({"customer": "Praxis Süd", "feedback_to": "bericht@example.test"});
    let (err, text, d) = mcp.werkzeug("newsletter_settings_save", args.clone());
    assert!(!err && d["changed"] == false, "{text}");
    args["confirmation_code"] = d["confirmation_code"].clone();
    let (err, text, d) = mcp.werkzeug("newsletter_settings_save", args);
    assert!(!err && d["changed"] == true, "{text}");

    let (err, text, d) = mcp.werkzeug("newsletter_settings", json!({"customer": "Praxis Süd"}));
    assert!(!err, "{text}");
    assert_eq!(d["heading"], "Neues aus dem Süden", "{d}");
    assert_eq!(d["accent_color"], "#0054a3", "{d}");
    // What was not named stays.
    assert_eq!(d["feedback_to"], "bericht@example.test", "{d}");
    assert!(d.get("turnstile_secret").is_none(), "{d}");
    let k = newsletter::mandanten::liste(&app.store).await.unwrap();
    let k = k.iter().find(|m| m.id == id).unwrap();
    assert_eq!(k.name, "Praxis Süd");
}

/// Objects that could already be edited in every state: create, change the state, edit (the proof for the table).
#[tokio::test]
async fn editability_tag_form_recipient_and_mail_server_stay_editable() {
    let app = start().await;
    let chef = app.chef().await;

    // Tag and form: the tag has a published form, the form is published.
    let v = app.ok_post(&chef, "tags", json!({"name": "Kurs"})).await;
    let tag = v["id"].as_u64().unwrap_or_else(|| panic!("{v}"));
    let v = app
        .ok_post(
            &chef,
            "ways",
            json!({"name": "Kursanmeldung", "tag_id": tag, "integration": "domain"}),
        )
        .await;
    let way = v["id"].as_u64().unwrap_or_else(|| panic!("{v}"));
    app.exec("UPDATE optin_ways SET published = TRUE WHERE id = ?", way)
        .await;
    app.ok_post(
        &chef,
        &format!("ways/{way}"),
        json!({"name": "Anmeldung Herbstkurs", "tag_id": tag}),
    )
    .await;
    app.ok_post(
        &chef,
        &format!("tags/{tag}"),
        json!({"name": "Herbstkurs", "mail_betreff": "Bitte bestätigen", "mail_text": "Ein Klick genügt."}),
    )
    .await;
    let (_, v) = app.v_get(&chef, "ways").await;
    assert!(v.to_string().contains("Anmeldung Herbstkurs"), "{v}");

    // Recipient: before and after the confirmation a new address can be set.
    for status in ["pending", "subscribed"] {
        let email = unique(status);
        app.kontakt(&email, status).await;
        let id = app.contact(&email).await.id;
        let next = unique("neu");
        app.ok_post(
            &chef,
            &format!("empfaenger/{id}/adresse"),
            json!({"email": next}),
        )
        .await;
        let (_, v) = app.v_get(&chef, &format!("empfaenger/{id}")).await;
        assert!(v.to_string().contains(&next), "{status}: {v}");
    }

    // Mail server: the default server that already sent mail can still be edited.
    let (_, v) = app.v_get(&chef, "mailserver").await;
    let server = v["mailserver"][0].clone();
    let id = server["id"].as_u64().unwrap_or_else(|| panic!("{v}"));
    let mut body = server.clone();
    body["bezeichnung"] = json!("Postfach der Praxis");
    app.ok_post(&chef, &format!("mailserver/{id}"), body).await;
    let (_, v) = app.v_get(&chef, "mailserver").await;
    assert_eq!(
        v["mailserver"][0]["bezeichnung"], "Postfach der Praxis",
        "{v}"
    );
}
