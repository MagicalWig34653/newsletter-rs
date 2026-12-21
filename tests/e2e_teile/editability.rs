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

/// The same as above through the assistant: change the text of a paused send, send the test mail, resume with its code.
#[tokio::test]
async fn editability_paused_campaign_is_corrected_and_resumed_through_the_assistant() {
    let app = start_with(None, None, &[("NEWSLETTER_SEND_PER_MINUTE", "1")]).await;
    let all = subscribers(&app, "mcppaused", 3).await;
    let tester = unique("mcptester");
    app.pruefadressen(&tester).await;
    let id = app.newsletter("Herbstangebot");
    app.freigeben(&id).await;
    app.warte_auf_bericht(&id, |b| b["sent"] == 1).await;
    let n: u64 = id.parse().unwrap();
    let mut mcp = app.mcp(&[]);
    let (err, text, _) = mcp.werkzeug("anhalten", json!({"id": n}));
    assert!(!err, "{text}");
    lift_limit(&app).await;

    let change =
        json!({"id": n, "betreff": "Herbstangebot, korrigiert", "text": "Neuer Termin: Freitag."});
    let (err, text, _) = mcp.werkzeug("entwurf_speichern", change);
    assert!(!err && text.contains("Angehaltener Newsletter"), "{text}");
    // The report names the change and says that the resume needs the code of a new test mail.
    let (err, text, d) = mcp.werkzeug("bericht", json!({"id": n}));
    assert!(!err && d["status"] == "paused", "{text}");
    assert!(text.contains("1 hatten die Mail schon davor"), "{text}");
    assert!(text.contains("release_code"), "{text}");
    // The new version was never tested: it must not go out.
    let (err, text, _) = mcp.werkzeug("fortsetzen", json!({"id": n}));
    assert!(err, "{text}");

    let (err, text, _) = mcp.werkzeug("test_mail_senden", json!({"id": n}));
    assert!(!err, "{text}");
    let mail = app
        .mail_id(&tester, "[Test] Herbstangebot, korrigiert")
        .await;
    let code = code_aus(&app.mail_text(&mail).await);
    let wrong = if code == "000000" { "000001" } else { "000000" };
    let (err, text, _) = mcp.werkzeug("fortsetzen", json!({"id": n, "release_code": wrong}));
    assert!(err, "{text}");
    let (_, _, d) = mcp.werkzeug("bericht", json!({"id": n}));
    assert_eq!(d["status"], "paused", "{d}");
    let (err, text, _) = mcp.werkzeug("fortsetzen", json!({"id": n, "release_code": code}));
    assert!(!err && text.contains("läuft weiter"), "{text}");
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
}

/// A sent campaign stays as it was; the assistant takes it over as a new draft, changes it, tests it and sends it.
#[tokio::test]
async fn editability_sent_campaign_becomes_a_new_draft_through_the_assistant() {
    let app = start().await;
    let reader = subscribers(&app, "mcpsent", 1).await.remove(0);
    let tester = unique("mcpcopytester");
    app.pruefadressen(&tester).await;
    let id = app.newsletter("Sommerpause");
    app.freigeben(&id).await;
    app.warte_auf_bericht(&id, |b| b["status"] == "done").await;
    let n: u64 = id.parse().unwrap();
    let mut mcp = app.mcp(&[]);

    let (err, text, d) = mcp.werkzeug("draft_copy", json!({"id": n}));
    assert!(!err, "{text}");
    let copy = d["id"].as_u64().unwrap_or_else(|| panic!("{d}"));
    assert_ne!(copy, n);
    let (err, text, _) = mcp.werkzeug(
        "entwurf_speichern",
        json!({"id": copy, "betreff": "Winterpause", "text": "Bis bald."}),
    );
    assert!(!err, "{text}");
    let (err, text, d) = mcp.werkzeug("bericht", json!({"id": copy}));
    assert!(!err && d["status"] == "draft", "{text}");
    assert!(text.contains("1 angemeldeten Empfänger"), "{text}");
    // The sent one is what it was.
    let sent = app.store.campaign(n).await.unwrap();
    assert_eq!(
        (sent.status.as_str(), sent.subject.as_str()),
        ("done", "Sommerpause")
    );
    let draft = app.store.campaign(copy).await.unwrap();
    assert_eq!(
        (draft.status.as_str(), draft.subject.as_str()),
        ("draft", "Winterpause")
    );

    // The new draft goes out like any other: test mail, code, release.
    let (err, text, _) = mcp.werkzeug("test_mail_senden", json!({"id": copy}));
    assert!(!err, "{text}");
    let mail = app.mail_id(&tester, "[Test] Winterpause").await;
    let code = code_aus(&app.mail_text(&mail).await);
    let (err, text, _) = mcp.werkzeug("freigeben", json!({"id": copy, "freigabe_code": code}));
    assert!(!err, "{text}");
    app.warte_auf_bericht(&copy.to_string(), |b| b["status"] == "done")
        .await;
    let mut got = subjects(&app, &reader).await;
    got.sort();
    assert_eq!(got, ["Sommerpause", "Winterpause"]);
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
        "customer_rename",
        json!({"customer": "Praxis Nord", "name": "Praxis Süd"}),
    );
    assert!(!err, "{text}");
    let (err, text, d) = mcp.werkzeug(
        "customer_settings_save",
        json!({"customer": "Praxis Süd", "heading": "Neues aus dem Süden", "accent_color": "#0054a3"}),
    );
    assert!(!err && d["changed"] == true, "{text}");
    // Where reports and test mails go changes only after the person's yes.
    let mut args = json!({"customer": "Praxis Süd", "feedback_to": "bericht@example.test"});
    let (err, text, d) = mcp.werkzeug("customer_settings_save", args.clone());
    assert!(!err && d["changed"] == false, "{text}");
    args["confirmation_code"] = d["confirmation_code"].clone();
    let (err, text, d) = mcp.werkzeug("customer_settings_save", args);
    assert!(!err && d["changed"] == true, "{text}");

    let (err, text, d) = mcp.werkzeug("customer_settings", json!({"customer": "Praxis Süd"}));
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
