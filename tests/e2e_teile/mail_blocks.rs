//! Mail builder (card 7B5355B7), against the running program: the same blocks from the admin UI and from the
//! assistant give byte-identical HTML and the same text version; the test mail in Mailpit shows them with the fixed
//! footer and its unsubscribe link.

use super::*;

fn sample_blocks() -> Value {
    json!([
        {"type": "heading", "text": "Neues aus der Beispielpraxis"},
        {"type": "text", "text": "Liebe Leserinnen und Leser,\n**neu** sind die [Abendtermine](https://example.test/termine).\n\n- Montag\n- Donnerstag"},
        {"type": "button", "label": "Termin buchen", "url": "https://example.test/buchen", "align": "center"},
        {"type": "note", "text": "Am 24. Dezember geschlossen."},
        {"type": "divider"},
        {"type": "spacer", "size": "small"}
    ])
}

async fn draft(app: &App, w: &Verwalter, id: u64) -> Value {
    let (s, v) = app.v_get(w, &format!("campaigns/{id}")).await;
    assert_eq!(s, 200, "{v}");
    v["versand"].clone()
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

#[tokio::test]
async fn same_blocks_from_ui_and_assistant_give_the_same_mail() {
    let app = start().await;
    let w = app.verwalter(&["Verwaltung"]).await;
    app.kontakt(&unique("blockreader"), "subscribed").await;

    // Admin UI: a new draft from blocks only; HTML and text come from the program.
    let ui = app
        .ok_post(
            &w,
            "campaigns",
            json!({"betreff": "Bausteine", "text": "", "blocks": sample_blocks()}),
        )
        .await["id"]
        .as_u64()
        .expect("id");
    // Assistant: the same blocks.
    let mut mcp = app.mcp(&[]);
    let (err, text, data) = mcp.werkzeug(
        "entwurf_speichern",
        json!({"betreff": "Bausteine", "blocks": sample_blocks()}),
    );
    assert!(!err, "{text}");
    let assistant = data["id"].as_u64().expect("id");

    let a = draft(&app, &w, ui).await;
    let b = draft(&app, &w, assistant).await;
    let html = a["html"].as_str().expect("html");
    assert_eq!(a["html"], b["html"], "byte-identical HTML");
    assert_eq!(a["text"], b["text"]);
    assert_eq!(a["blocks"], b["blocks"]);
    assert_eq!(a["text_manual"], false);
    assert!(
        html.contains(">Neues aus der Beispielpraxis</h1>"),
        "{html}"
    );
    assert!(html.contains(">Termin buchen</a>"), "{html}");
    assert!(
        a["text"]
            .as_str()
            .unwrap()
            .contains("Termin buchen: https://example.test/buchen"),
        "{a}"
    );

    // The assistant reads the blocks back.
    let (err, text, data) = mcp.werkzeug("draft_read", json!({"id": assistant}));
    assert!(!err, "{text}");
    assert_eq!(data["blocks"], a["blocks"], "{data}");

    // The test mail shows the blocks and always ends with the unsubscribe link.
    app.ok_post(&w, &format!("campaigns/{ui}/test"), json!({}))
        .await;
    let mail = app.mail_id(&w.email, "[Test] Bausteine").await;
    let sent = mail_html(&app, &mail).await;
    assert!(
        sent.contains(">Neues aus der Beispielpraxis</h1>"),
        "{sent}"
    );
    assert!(
        sent.contains("href=\"https://example.test/buchen\""),
        "{sent}"
    );
    assert!(
        sent.contains("abmelden"),
        "footer with unsubscribe link: {sent}"
    );
    let plain = app.mail_text(&mail).await;
    assert!(
        plain.contains("Termin buchen: https://example.test/buchen"),
        "{plain}"
    );
    assert!(plain.contains("abmelden"), "{plain}");

    // Own text version: stays as written while the blocks change.
    let mut changed = sample_blocks();
    changed[0]["text"] = json!("Neue Überschrift");
    app.ok_post(
        &w,
        &format!("campaigns/{ui}"),
        json!({"betreff": "Bausteine", "text": "Eigene Textfassung.", "text_manual": true, "blocks": changed}),
    )
    .await;
    let now = draft(&app, &w, ui).await;
    assert_eq!(now["text"], "Eigene Textfassung.");
    assert_eq!(now["text_manual"], true);
    assert!(
        now["html"]
            .as_str()
            .unwrap()
            .contains(">Neue Überschrift</h1>")
    );

    // Pasted HTML replaces the blocks: they are gone, the HTML is kept as given.
    app.ok_post(
        &w,
        &format!("campaigns/{ui}"),
        json!({"betreff": "Bausteine", "text": "Text", "html": "<p>Eingefügt</p>", "blocks": null}),
    )
    .await;
    let now = draft(&app, &w, ui).await;
    assert!(now["blocks"].is_null(), "{now}");
    assert_eq!(now["html"], "<p>Eingefügt</p>");

    // A broken link is refused in both ways, with the block named.
    let bad = json!([{"type": "button", "label": "Los", "url": "javascript:alert(1)"}]);
    let (s, v) = app
        .v_post(
            &w,
            &format!("campaigns/{ui}"),
            json!({"betreff": "Bausteine", "text": "", "blocks": bad}),
        )
        .await;
    assert_eq!(s, 422, "{v}");
    assert!(
        v["fehler"]
            .as_str()
            .unwrap()
            .starts_with("Baustein 1 (Knopf)"),
        "{v}"
    );
    let (err, text, _) = mcp.werkzeug(
        "entwurf_speichern",
        json!({"id": assistant, "betreff": "Bausteine", "blocks": bad}),
    );
    assert!(err, "{text}");
    assert!(text.contains("Baustein 1 (Knopf)"), "{text}");
}

/// A medium of customer 1 written straight into "Medien"; returns its id and token.
pub(super) async fn medium(app: &App, filename: &str, data: &[u8], alt: &str) -> (u64, String) {
    let token = newsletter::links::new_token();
    let r = sqlx::query(
        "INSERT INTO media (customer_id, token, filename, mime, width, height, bytes, original_bytes, alt_text, \
         data, created_at) VALUES (1, ?, ?, 'image/png', 800, 400, ?, ?, ?, ?, UTC_TIMESTAMP(3))",
    )
    .bind(&token)
    .bind(filename)
    .bind(data.len() as u32)
    .bind(data.len() as u32)
    .bind(alt)
    .bind(data)
    .execute(app.store.pool())
    .await
    .unwrap();
    (r.last_insert_id(), token)
}

#[tokio::test]
async fn image_blocks_by_link_or_embedded() {
    let app = start().await;
    let w = app.verwalter(&["Verwaltung"]).await;
    app.kontakt(&unique("imagereader"), "subscribed").await;
    let small = b"\x89PNG\r\n\x1a\n small picture".to_vec();
    let (linked, linked_token) = medium(&app, "praxis.png", &small, "Blick in die Praxis").await;
    let (big, big_token) = medium(&app, "gross.png", &vec![7u8; 310_000], "").await;

    let blocks = json!([
        {"type": "heading", "text": "Bilder"},
        {"type": "image", "media": linked, "embed": false, "link": "https://example.test/praxis"},
        {"type": "image", "media": big, "embed": true}
    ]);
    let id = app
        .ok_post(
            &w,
            "campaigns",
            json!({"betreff": "Bilder", "text": "", "blocks": blocks}),
        )
        .await["id"]
        .as_u64()
        .unwrap();

    // Without a description the test mail is refused and names the block.
    let (s, v) = app
        .v_post(&w, &format!("campaigns/{id}/test"), json!({}))
        .await;
    assert_eq!(s, 409, "{v}");
    let msg = v["fehler"].as_str().unwrap_or_default();
    assert!(
        msg.contains("Baustein 3") && msg.contains("Beschreibung"),
        "{v}"
    );
    let mut mcp = app.mcp(&[]);
    let (err, text, _) = mcp.werkzeug("check_draft", json!({"id": id}));
    assert!(!err, "{text}");
    assert!(text.contains("Beschreibung"), "{text}");
    // Large embedded images: a hint in the spam check, never a block.
    assert!(text.contains("eingebettet"), "{text}");
    let (s, spam) = app.v_get(&w, &format!("campaigns/{id}/spam-check")).await;
    assert_eq!(s, 200);
    assert!(spam.to_string().contains("eingebettet"), "{spam}");

    // With a description the mail goes out: the first image by its link, the second as a part of the mail.
    sqlx::query("UPDATE media SET alt_text = 'Großes Bild' WHERE id = ?")
        .bind(big)
        .execute(app.store.pool())
        .await
        .unwrap();
    app.ok_post(&w, &format!("campaigns/{id}/test"), json!({}))
        .await;
    let mail = app.mail_id(&w.email, "[Test] Bilder").await;
    let html = mail_html(&app, &mail).await;
    assert!(
        html.contains(&format!("/media/{linked_token}/praxis.png")),
        "linked image: {html}"
    );
    assert!(html.contains("alt=\"Blick in die Praxis\""), "{html}");
    assert!(
        html.contains("alt=\"Großes Bild\""),
        "description added under Medien after saving: {html}"
    );
    assert!(
        html.contains("href=\"https://example.test/praxis\""),
        "{html}"
    );
    assert!(
        html.contains(&format!("cid:media-{big_token}@newsletter")),
        "{html}"
    );
    let m: Value = app
        .http
        .get(format!("{}/api/v1/message/{mail}", app.mailpit))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let inline = m["Inline"].as_array().cloned().unwrap_or_default();
    assert_eq!(inline.len(), 1, "one embedded part: {m}");
    assert_eq!(
        inline[0]["ContentID"],
        format!("media-{big_token}@newsletter")
    );
    assert_eq!(inline[0]["Size"], 310_000);

    // The assistant builds the same mail.
    let (err, text, data) = mcp.werkzeug(
        "entwurf_speichern",
        json!({"betreff": "Bilder", "blocks": blocks}),
    );
    assert!(!err, "{text}");
    let a = draft(&app, &w, id).await;
    let b = draft(&app, &w, data["id"].as_u64().unwrap()).await;
    assert_eq!(a["html"], b["html"]);
}

/// "Zwei Spalten (Bild und Text)": an image from "Medien" beside a text, the same from the UI and the assistant.
#[tokio::test]
async fn two_columns_image_and_text() {
    let app = start().await;
    let w = app.verwalter(&["Verwaltung"]).await;
    app.kontakt(&unique("columnsreader"), "subscribed").await;
    let picture = b"\x89PNG\r\n\x1a\n garden picture".to_vec();
    let (garden, garden_token) = medium(&app, "garten.png", &picture, "").await;
    let blocks = json!([
        {"type": "columns", "media": garden, "embed": true,
         "text": "**Neu:** der Garten hinter der Praxis.\n\n- Bänke im Schatten", "image_right": false}
    ]);
    let id = app
        .ok_post(
            &w,
            "campaigns",
            json!({"betreff": "Spalten", "text": "", "blocks": blocks}),
        )
        .await["id"]
        .as_u64()
        .expect("id");

    // The image needs a description before the test mail goes out, as in an image block.
    let (s, v) = app
        .v_post(&w, &format!("campaigns/{id}/test"), json!({}))
        .await;
    assert_eq!(s, 409, "{v}");
    assert!(
        v["fehler"]
            .as_str()
            .unwrap_or_default()
            .contains("Baustein 1"),
        "{v}"
    );
    sqlx::query("UPDATE media SET alt_text = 'Der Garten' WHERE id = ?")
        .bind(garden)
        .execute(app.store.pool())
        .await
        .unwrap();
    // Saved again, the mail carries the description.
    app.ok_post(
        &w,
        &format!("campaigns/{id}"),
        json!({"betreff": "Spalten", "text": "", "blocks": blocks}),
    )
    .await;

    // The assistant builds the same mail.
    let mut mcp = app.mcp(&[]);
    let (err, text, data) = mcp.werkzeug(
        "entwurf_speichern",
        json!({"betreff": "Spalten", "blocks": blocks}),
    );
    assert!(!err, "{text}");
    let a = draft(&app, &w, id).await;
    let b = draft(&app, &w, data["id"].as_u64().expect("id")).await;
    assert_eq!(a["html"], b["html"], "byte-identical HTML");
    assert_eq!(a["text"], b["text"]);
    let html = a["html"].as_str().expect("html");
    let image = html.find("alt=\"Der Garten\"").expect("image");
    let words = html.find("der Garten hinter der Praxis").expect("text");
    assert!(image < words, "image left, text right: {html}");
    assert_eq!(
        html.matches("width=\"50%\"").count(),
        2,
        "two columns: {html}"
    );
    assert!(
        a["text"]
            .as_str()
            .unwrap()
            .contains("der Garten hinter der Praxis"),
        "{a}"
    );

    // The test mail carries the image as a part of the mail, beside the text.
    app.ok_post(&w, &format!("campaigns/{id}/test"), json!({}))
        .await;
    let mail = app.mail_id(&w.email, "[Test] Spalten").await;
    let sent = mail_html(&app, &mail).await;
    assert!(
        sent.contains(&format!("cid:media-{garden_token}@newsletter")),
        "{sent}"
    );
    assert!(sent.contains("<strong>Neu:</strong>"), "{sent}");

    // Image on the right: the text comes first.
    let mut right = blocks.clone();
    right[0]["image_right"] = json!(true);
    app.ok_post(
        &w,
        &format!("campaigns/{id}"),
        json!({"betreff": "Spalten", "text": "", "blocks": right}),
    )
    .await;
    let now = draft(&app, &w, id).await;
    let html = now["html"].as_str().expect("html");
    assert!(
        html.find("der Garten hinter der Praxis").unwrap()
            < html.find("alt=\"Der Garten\"").unwrap(),
        "{html}"
    );
}

#[tokio::test]
async fn earlier_versions_come_back_in_the_ui_and_for_the_assistant() {
    let app = start().await;
    let w = app.verwalter(&["Verwaltung"]).await;
    let id = app
        .ok_post(
            &w,
            "campaigns",
            json!({"betreff": "Fassungen", "text": "", "blocks": sample_blocks()}),
        )
        .await["id"]
        .as_u64()
        .unwrap();
    let created = draft(&app, &w, id).await["blocks"].clone();
    // The first change keeps the draft as it was created.
    let mut changed = sample_blocks();
    changed[0]["text"] = json!("Zweite Überschrift");
    app.ok_post(
        &w,
        &format!("campaigns/{id}"),
        json!({"betreff": "Fassungen", "text": "", "blocks": changed}),
    )
    .await;
    let second = draft(&app, &w, id).await["blocks"].clone();
    // Blocks turned into HTML within the 2 minutes: the blocks are kept anyway.
    app.ok_post(
        &w,
        &format!("campaigns/{id}"),
        json!({"betreff": "Fassungen", "text": "Text", "html": "<p>Eingefügt</p>", "blocks": null}),
    )
    .await;
    let (s, v) = app.v_get(&w, &format!("campaigns/{id}/versions")).await;
    assert_eq!(s, 200, "{v}");
    let versions = v["versions"].as_array().unwrap();
    assert_eq!(versions.len(), 2, "{v}");
    assert_eq!(versions[0]["kind"], "blocks");
    assert_eq!(versions[0]["edited_by"], "Leitung");

    // Back from the administration: the blocks with the second heading.
    let newest = versions[0]["id"].as_u64().unwrap();
    // One version with its content, for the preview and the comparison before restoring it.
    let (s, one) = app
        .v_get(&w, &format!("campaigns/{id}/versions/{newest}"))
        .await;
    assert_eq!(s, 200, "{one}");
    assert_eq!(one["subject"], "Fassungen");
    assert!(
        one["text"].as_str().unwrap().contains("Zweite Überschrift"),
        "{one}"
    );
    assert!(
        one["html"]
            .as_str()
            .unwrap()
            .contains(">Zweite Überschrift</h1>"),
        "{one}"
    );
    let (s, _) = app
        .v_get(&w, &format!("campaigns/{id}/versions/999999"))
        .await;
    assert_eq!(s, 404);
    app.ok_post(
        &w,
        &format!("campaigns/{id}/versions/restore"),
        json!({"version": newest}),
    )
    .await;
    let now = draft(&app, &w, id).await;
    assert_eq!(now["blocks"], second, "{now}");
    // The rule: one change, one row in the log.
    let logged: (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM audit_log WHERE action = 'versand.version_restore' AND object_id = ?",
    )
    .bind(id)
    .fetch_one(app.store.pool())
    .await
    .unwrap();
    assert_eq!(logged.0, 1, "one row for the restored version");
    assert!(
        now["html"]
            .as_str()
            .unwrap()
            .contains(">Zweite Überschrift</h1>")
    );
    // Kept shortly before midnight UTC: in Germany it is the next day already.
    sqlx::query(
        "UPDATE campaign_versions SET edited_at = '2026-01-15 23:30:00' WHERE campaign_id = ?",
    )
    .bind(id)
    .execute(app.store.pool())
    .await
    .unwrap();
    // The pasted HTML is an earlier version now.
    let (_, v) = app.v_get(&w, &format!("campaigns/{id}/versions")).await;
    assert_eq!(v["versions"][0]["kind"], "html", "{v}");

    // The assistant sees the same list and brings back the first version.
    let mut mcp = app.mcp(&[]);
    let (err, text, data) = mcp.werkzeug("draft_versions", json!({"id": id}));
    assert!(!err, "{text}");
    assert!(text.contains("16.01.2026, 00:30 Uhr"), "{text}");
    assert!(text.contains("deutsche Zeit"), "{text}");
    assert!(!text.contains("UTC"), "{text}");
    // The same list as in the UI; the times carry the German offset, so nobody reads them as local UTC.
    let mut expected = v["versions"].clone();
    for version in expected.as_array_mut().unwrap() {
        version["edited_at"] = json!("2026-01-16T00:30:00+01:00");
    }
    assert_eq!(data["versions"], expected);
    let (err, text, one) = mcp.werkzeug("draft_versions", json!({"id": id, "version": newest}));
    assert!(!err, "{text}");
    assert!(
        one["version"]["html"]
            .as_str()
            .unwrap()
            .contains(">Zweite Überschrift</h1>"),
        "{one}"
    );
    let oldest = v["versions"].as_array().unwrap().last().unwrap()["id"]
        .as_u64()
        .unwrap();
    let (err, text, _) = mcp.werkzeug(
        "draft_version_restore",
        json!({"id": id, "version": oldest}),
    );
    assert!(!err, "{text}");
    let (_, _, read) = mcp.werkzeug("draft_read", json!({"id": id}));
    assert_eq!(read["blocks"], created, "{read}");
    // A version of another draft is refused in both ways.
    let other = app
        .ok_post(&w, "campaigns", json!({"betreff": "Andere", "text": "x"}))
        .await["id"]
        .as_u64()
        .unwrap();
    let (s, _) = app
        .v_post(
            &w,
            &format!("campaigns/{other}/versions/restore"),
            json!({"version": oldest}),
        )
        .await;
    assert_eq!(s, 404);
    let (err, text, _) = mcp.werkzeug(
        "draft_version_restore",
        json!({"id": other, "version": oldest}),
    );
    assert!(err && text.contains("gehört nicht zu Entwurf"), "{text}");
}
