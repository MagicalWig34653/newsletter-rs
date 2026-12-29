//! Templates (card 40418E4C), against the running program: a draft saved as a template gives new drafts whose test
//! mail shows the same blocks, over the administration and over the assistant; rename, delete, rights.

use super::*;

fn sample_blocks() -> Value {
    json!([
        {"type": "heading", "text": "Neues aus der Beispielpraxis"},
        {"type": "text", "text": "Liebe Leserinnen und Leser,\n**neu** sind die [Abendtermine](https://example.test/termine)."},
        {"type": "button", "label": "Termin buchen", "url": "https://example.test/buchen", "align": "center"},
        {"type": "note", "text": "Am 24. Dezember geschlossen."}
    ])
}

async fn mail_html(app: &App, id: &str) -> String {
    let m: Value = app
        .http
        .get(format!("{}/api/v1/message/{id}", app.mailpit))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    m["HTML"].as_str().unwrap_or_default().to_string()
}

/// A test mail starts with a box holding the release code, which is different for every draft; the rest is the mail.
fn without_code_box(html: &str) -> String {
    let start = html
        .find("<div style=\"border:2px solid #b45309")
        .expect("box with the release code");
    let end = start + html[start..].find("</div>").expect("end of the box") + "</div>".len();
    format!("{}{}", &html[..start], &html[end..])
}

async fn draft(app: &App, w: &Verwalter, id: u64) -> Value {
    let (s, v) = app.v_get(w, &format!("campaigns/{id}")).await;
    assert_eq!(s, 200, "{v}");
    v["versand"].clone()
}

async fn templates(app: &App, w: &Verwalter) -> Vec<Value> {
    let (s, v) = app.v_get(w, "templates").await;
    assert_eq!(s, 200, "{v}");
    v["templates"].as_array().cloned().unwrap_or_default()
}

async fn logged(app: &App) -> Vec<String> {
    sqlx::query_scalar("SELECT action FROM audit_log WHERE action LIKE 'template.%' ORDER BY id")
        .fetch_all(app.store.pool())
        .await
        .unwrap()
}

#[tokio::test]
async fn template_from_a_draft_gives_new_drafts_with_the_same_mail() {
    let app = start().await;
    let w = app.verwalter(&["Verwaltung"]).await;
    let other = app.verwalter(&["Verwaltung"]).await;

    let original = app
        .ok_post(
            &w,
            "campaigns",
            json!({"betreff": "Monatsbrief", "blocks": sample_blocks()}),
        )
        .await["id"]
        .as_u64()
        .expect("id");
    app.ok_post(&w, &format!("campaigns/{original}/test"), json!({}))
        .await;
    let first = mail_html(&app, &app.mail_id(&w.email, "[Test] Monatsbrief").await).await;
    assert!(first.contains(">Termin buchen</a>"), "{first}");

    // Save as a template; the name is unique within the newsletter.
    let id = app
        .ok_post(
            &w,
            "templates",
            json!({"campaign": original, "name": "Monatsbrief"}),
        )
        .await["id"]
        .as_u64()
        .expect("template id");
    let (s, v) = app
        .v_post(
            &w,
            "templates",
            json!({"campaign": original, "name": "Monatsbrief"}),
        )
        .await;
    assert_eq!(s, 409, "{v}");
    assert!(
        v["fehler"].as_str().unwrap().contains("schon eine Vorlage"),
        "{v}"
    );
    let (s, v) = app
        .v_post(&w, "templates", json!({"campaign": original, "name": "  "}))
        .await;
    assert_eq!(s, 409, "{v}");

    let list = templates(&app, &w).await;
    assert_eq!(list.len(), 1, "{list:?}");
    assert_eq!(list[0]["name"], "Monatsbrief");
    assert_eq!(list[0]["subject"], "Monatsbrief");
    assert_eq!(list[0]["blocks"], true);
    assert_eq!(list[0]["editable"], true);

    // The small picture of the list is the template's mail.
    let r = app
        .http
        .get(format!("{}/admin/api/templates/{id}/preview", app.base))
        .header("cookie", format!("nl_verwaltung={}", w.token))
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 200);
    assert!(
        r.headers()["content-security-policy"]
            .to_str()
            .unwrap()
            .contains("default-src 'none'")
    );
    assert!(
        r.text()
            .await
            .unwrap()
            .contains("Neues aus der Beispielpraxis")
    );

    // A new draft from it: same blocks, same HTML, no audience; the test mail is the same mail.
    let copy = app
        .ok_post(&w, &format!("templates/{id}/draft"), json!({}))
        .await["id"]
        .as_u64()
        .expect("draft id");
    assert_ne!(copy, original);
    let a = draft(&app, &w, original).await;
    let b = draft(&app, &w, copy).await;
    assert_eq!(b["betreff"], "Monatsbrief");
    assert_eq!(a["blocks"], b["blocks"]);
    assert_eq!(a["html"], b["html"], "byte-identical HTML");
    assert_eq!(a["text"], b["text"]);
    assert_eq!(b["text_manual"], false);
    assert_eq!(b["tags"], json!([]));
    app.ok_post(&other, &format!("campaigns/{copy}/test"), json!({}))
        .await;
    let second = mail_html(&app, &app.mail_id(&other.email, "[Test] Monatsbrief").await).await;
    assert_eq!(without_code_box(&first), without_code_box(&second));

    // The blocks of the new draft stay editable and the template stays as it was.
    let mut changed = sample_blocks();
    changed[0]["text"] = json!("Neue Überschrift");
    app.ok_post(
        &w,
        &format!("campaigns/{copy}"),
        json!({"betreff": "Anderer Betreff", "blocks": changed}),
    )
    .await;
    let again = app
        .ok_post(
            &w,
            &format!("templates/{id}/draft"),
            json!({"subject": "Mit eigenem Betreff"}),
        )
        .await["id"]
        .as_u64()
        .unwrap();
    let c = draft(&app, &w, again).await;
    assert_eq!(c["betreff"], "Mit eigenem Betreff");
    assert_eq!(c["blocks"], a["blocks"]);

    // Rename: another name is taken, an empty one is refused.
    app.ok_post(
        &w,
        &format!("templates/{id}"),
        json!({"name": "Quartalsbrief"}),
    )
    .await;
    assert_eq!(templates(&app, &w).await[0]["name"], "Quartalsbrief");
    let second_template = app
        .ok_post(&w, "templates", json!({"campaign": copy, "name": "Zweite"}))
        .await["id"]
        .as_u64()
        .unwrap();
    let (s, v) = app
        .v_post(
            &w,
            &format!("templates/{second_template}"),
            json!({"name": "Quartalsbrief"}),
        )
        .await;
    assert_eq!(s, 409, "{v}");

    // Delete: the drafts made from it stay.
    app.ok_post(&w, &format!("templates/{id}/delete"), json!({}))
        .await;
    assert_eq!(templates(&app, &w).await.len(), 1);
    assert_eq!(app.v_get(&w, &format!("campaigns/{copy}")).await.0, 200);
    let (s, _) = app
        .v_post(&w, &format!("templates/{id}/draft"), json!({}))
        .await;
    assert_eq!(s, 404);
    assert_eq!(
        logged(&app).await,
        [
            "template.save",
            "template.use",
            "template.use",
            "template.rename",
            "template.save",
            "template.delete"
        ],
        "{:?}",
        logged(&app).await
    );
}

#[tokio::test]
async fn template_of_pasted_html_keeps_html_and_text() {
    let app = start().await;
    let w = app.verwalter(&["Verwaltung"]).await;
    let id = app
        .ok_post(
            &w,
            "campaigns",
            json!({"betreff": "Eingefügt", "text": "Nur Text zum Lesen.", "html": "<p>Eingefügt</p>"}),
        )
        .await["id"]
        .as_u64()
        .unwrap();
    let t = app
        .ok_post(
            &w,
            "templates",
            json!({"campaign": id, "name": "Eingefügt"}),
        )
        .await["id"]
        .as_u64()
        .unwrap();
    assert_eq!(templates(&app, &w).await[0]["blocks"], false);
    let copy = app
        .ok_post(&w, &format!("templates/{t}/draft"), json!({}))
        .await["id"]
        .as_u64()
        .unwrap();
    let d = draft(&app, &w, copy).await;
    assert_eq!(d["html"], "<p>Eingefügt</p>");
    assert_eq!(d["text"], "Nur Text zum Lesen.");
    assert!(d["blocks"].is_null(), "{d}");
}

#[tokio::test]
async fn templates_need_the_right_to_edit_drafts() {
    let app = start().await;
    let w = app.verwalter(&["Verwaltung"]).await;
    let id = app
        .ok_post(
            &w,
            "campaigns",
            json!({"betreff": "Vorlage", "blocks": sample_blocks()}),
        )
        .await["id"]
        .as_u64()
        .unwrap();
    let t = app
        .ok_post(&w, "templates", json!({"campaign": id, "name": "Vorlage"}))
        .await["id"]
        .as_u64()
        .unwrap();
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

    // Reading is allowed, everything that changes is not.
    let list = templates(&app, &reader).await;
    assert_eq!(list.len(), 1);
    assert_eq!(list[0]["editable"], false);
    for (path, body) in [
        (
            "templates".to_string(),
            json!({"campaign": id, "name": "Neu"}),
        ),
        (format!("templates/{t}"), json!({"name": "Umbenannt"})),
        (format!("templates/{t}/delete"), json!({})),
        (format!("templates/{t}/draft"), json!({})),
    ] {
        let (s, v) = app.v_post(&reader, &path, body).await;
        assert!(s == 403 || s == 404, "{path}: {s} {v}");
        assert_ne!(s, 200, "{path}");
    }
    assert_eq!(templates(&app, &w).await[0]["name"], "Vorlage");
}

#[tokio::test]
async fn assistant_saves_a_template_and_starts_a_draft_with_the_same_test_mail() {
    let app = start().await;
    let tester = unique("templatetester");
    let tester_two = unique("templatetwo");
    app.pruefadressen(&format!("{tester}, {tester_two}")).await;
    let mut mcp = app.mcp(&[]);

    // Whoever has several newsletters names one; a client only sends what the tool declares.
    let tools = mcp.anfrage("tools/list", json!({}));
    for name in [
        "template_save",
        "template_list",
        "template_rename",
        "template_delete",
        "draft_create_from_template",
    ] {
        let tool = tools["result"]["tools"]
            .as_array()
            .expect("tools")
            .iter()
            .find(|t| t["name"] == name)
            .unwrap_or_else(|| panic!("{name}"));
        assert_eq!(
            tool["inputSchema"]["properties"]["newsletter"]["type"], "string",
            "{tool}"
        );
    }

    let (err, text, data) = mcp.werkzeug(
        "entwurf_speichern",
        json!({"betreff": "Monatsbrief KI", "blocks": sample_blocks()}),
    );
    assert!(!err, "{text}");
    let original = data["id"].as_u64().expect("id");
    let (err, text, _) = mcp.werkzeug("test_mail_senden", json!({"id": original}));
    assert!(!err, "{text}");
    let first = mail_html(&app, &app.mail_id(&tester, "[Test] Monatsbrief KI").await).await;

    let (err, text, data) = mcp.werkzeug(
        "template_save",
        json!({"id": original, "name": "Monatsbrief KI"}),
    );
    assert!(!err, "{text}");
    let template = data["id"].as_u64().expect("template id");
    let (err, text, _) = mcp.werkzeug(
        "template_save",
        json!({"id": original, "name": "Monatsbrief KI"}),
    );
    assert!(err && text.contains("schon eine Vorlage"), "{text}");

    let (err, text, data) = mcp.werkzeug("template_list", json!({}));
    assert!(!err, "{text}");
    assert_eq!(data["templates"][0]["id"], template, "{data}");
    let (_, _, saved) = mcp.werkzeug("draft_read", json!({"id": original}));
    assert_eq!(data["templates"][0]["blocks"], saved["blocks"], "{data}");

    let (err, text, data) = mcp.werkzeug("draft_create_from_template", json!({"id": template}));
    assert!(!err, "{text}");
    let copy = data["id"].as_u64().expect("draft id");
    let (err, text, read) = mcp.werkzeug("draft_read", json!({"id": copy}));
    assert!(!err, "{text}");
    assert_eq!(read["blocks"], saved["blocks"], "{read}");
    assert_eq!(read["betreff"], "Monatsbrief KI");

    // The new draft's test mail goes to the second address and shows the same mail.
    let (err, text, _) = mcp.werkzeug(
        "test_mail_senden",
        json!({"id": copy, "adresse": tester_two}),
    );
    assert!(!err, "{text}");
    let second = mail_html(
        &app,
        &app.mail_id(&tester_two, "[Test] Monatsbrief KI").await,
    )
    .await;
    assert_eq!(
        without_code_box(&first),
        without_code_box(&second),
        "same blocks, same mail"
    );

    // Renaming and deleting; deleting waits for the yes.
    let (err, text, _) = mcp.werkzeug("template_rename", json!({"id": template, "name": "Brief"}));
    assert!(!err, "{text}");
    let (err, text, data) = mcp.werkzeug("template_delete", json!({"id": template}));
    assert!(!err && data["deleted"] == false, "{text}");
    let (_, _, data) = mcp.werkzeug("template_list", json!({}));
    assert_eq!(data["templates"][0]["name"], "Brief", "{data}");
    let (err, text, data) =
        mcp.werkzeug("template_delete", json!({"id": template, "confirm": true}));
    assert!(!err && data["deleted"] == true, "{text}");
    let (_, _, data) = mcp.werkzeug("template_list", json!({}));
    assert_eq!(data["templates"], json!([]), "{data}");
    let (err, text, _) = mcp.werkzeug("draft_create_from_template", json!({"id": template}));
    assert!(err, "{text}");
}
