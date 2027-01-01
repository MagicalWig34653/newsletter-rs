//! "Text ändern" (card 51A9F673), against the running program: a pasted mail from another program keeps its HTML
//! byte for byte, only the changed text and link reach the test mail in Mailpit, typed markup arrives as text.

use super::*;

/// A mail as another program writes it: table layout, styles, a comment for Outlook, entities.
const FOREIGN: &str = "<!DOCTYPE html>\n<html><head><style>td{font-family:Verdana}</style></head>\n\
<body><!--[if mso]><table><tr><td><![endif]-->\n<table role=\"presentation\" width=\"600\"><tr>\
<td style=\"padding:24px;color:#1f2937\">\n    <h1 style=\"margin:0\">Sprechstunde im Winter</h1>\n    \
<p>Liebe Patientinnen &amp; Patienten,\n    ab Montag gelten neue Zeiten.</p>\n    \
<p><a href=\"https://example.test/zeiten?jahr=2027&amp;ort=1\" style=\"color:#0054a3\">Alle Zeiten</a></p>\n\
</td></tr></table><!--[if mso]></td></tr></table><![endif]--></body></html>";

async fn mail_html(app: &App, to: &str, subject: &str) -> String {
    let id = app.mail_id(to, subject).await;
    let m: Value = app
        .http
        .get(format!("{}/api/v1/message/{id}", app.mailpit))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    // The mail transport ends lines with CRLF; nothing else differs.
    m["HTML"].as_str().unwrap().replace("\r\n", "\n")
}

#[tokio::test]
async fn text_edit_in_the_administration_changes_only_the_typed_text() {
    let app = start().await;
    let w = app.verwalter(&["Verwaltung"]).await;
    let subject = format!("Winter {}", unique("te"));
    let id = app.newsletter(&subject);
    let saved = app
        .ok_post(
            &w,
            &format!("campaigns/{id}"),
            json!({"betreff": subject, "text": "Ab Montag gelten neue Zeiten.", "html": FOREIGN}),
        )
        .await;
    let base = saved["revision"].as_str().unwrap().to_string();

    // The places to type into, and the marked mail for the frame.
    let places = app
        .ok_post(&w, "campaigns/text-edit", json!({"html": FOREIGN}))
        .await;
    assert_eq!(
        places["texts"],
        json!([
            "Sprechstunde im Winter",
            "Liebe Patientinnen & Patienten,\n    ab Montag gelten neue Zeiten.",
            "Alle Zeiten"
        ]),
        "{places}"
    );
    assert_eq!(
        places["links"],
        json!(["https://example.test/zeiten?jahr=2027&ort=1"])
    );
    let url = places["url"].as_str().expect("url");
    let r = app
        .http
        .get(format!("{}{url}", app.base))
        .header("cookie", format!("nl_verwaltung={}", w.token))
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 200);
    let csp = r.headers()["content-security-policy"]
        .to_str()
        .unwrap()
        .to_string();
    assert!(csp.contains("default-src 'none'"), "{csp}");
    assert!(!csp.contains("script-src"), "no scripts at all: {csp}");
    let doc = r.text().await.unwrap();
    assert!(
        doc.contains(
            "<span data-edit-text=\"0\" contenteditable=\"true\">Sprechstunde im Winter</span>"
        ),
        "{doc}"
    );
    // Only the person who asked sees it.
    let other = app.verwalter(&["Verwaltung"]).await;
    let r = app
        .http
        .get(format!("{}{url}", app.base))
        .header("cookie", format!("nl_verwaltung={}", other.token))
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 404);
    // An ordinary preview is never served as editable.
    let (_, preview) = app
        .v_post(
            &w,
            "campaigns/preview",
            json!({"id": id.parse::<u64>().unwrap(), "betreff": subject, "text": "x"}),
        )
        .await;
    let token = preview["url"].as_str().unwrap().rsplit('/').next().unwrap();
    let r = app
        .http
        .get(format!("{}/admin/text-edit/{token}", app.base))
        .header("cookie", format!("nl_verwaltung={}", w.token))
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 404);

    // Typing changes one text and the link; markup typed in arrives as text.
    let changed = app
        .ok_post(
            &w,
            "campaigns/text-edit/apply",
            json!({
                "html": FOREIGN,
                "text": "Ab Montag gelten neue Zeiten.",
                "texts": [{"index": 1, "value": "Liebe Patientinnen & Patienten,\n    ab Dienstag gelten <b>neue</b> Zeiten."}],
                "links": [{"index": 0, "value": "https://example.test/winter"}],
                "text_sync": [{"index": 1,
                               "old": "Liebe Patientinnen & Patienten,\n    ab Montag gelten neue Zeiten.",
                               "new": "Liebe Patientinnen & Patienten,\n    ab Dienstag gelten <b>neue</b> Zeiten."}],
            }),
        )
        .await;
    let expected = FOREIGN
        .replace(
            "ab Montag gelten neue Zeiten.",
            "ab Dienstag gelten &lt;b&gt;neue&lt;/b&gt; Zeiten.",
        )
        .replace(
            "https://example.test/zeiten?jahr=2027&amp;ort=1",
            "https://example.test/winter",
        );
    assert_eq!(changed["html"], expected.as_str(), "{changed}");
    // The text version is not the same passage word for word here: it stays and the answer says so.
    assert_eq!(changed["text"], "Ab Montag gelten neue Zeiten.");
    assert_eq!(changed["text_unchanged"], json!([1]), "{changed}");

    // A passage the text version does contain follows there.
    let follows = app
        .ok_post(
            &w,
            "campaigns/text-edit/apply",
            json!({
                "html": FOREIGN,
                "text": "Ab Montag gelten neue Zeiten.",
                "texts": [{"index": 1, "value": "ab Montag gelten die Winterzeiten."}],
                "text_sync": [{"index": 1, "old": "gelten neue Zeiten", "new": "gelten die Winterzeiten"}],
            }),
        )
        .await;
    assert_eq!(
        follows["text"], "Ab Montag gelten die Winterzeiten.",
        "{follows}"
    );
    assert_eq!(follows["text_unchanged"], json!([]), "{follows}");

    // A script address is refused with a message for people.
    let (s, v) = app
        .v_post(
            &w,
            "campaigns/text-edit/apply",
            json!({"html": FOREIGN, "text": "", "links": [{"index": 0, "value": "javascript:alert(1)"}]}),
        )
        .await;
    assert_eq!(s, 422, "{v}");
    assert!(
        v["fehler"].as_str().unwrap().contains("keine Link-Adresse"),
        "{v}"
    );

    // Saved like any change, then the test mail shows the new text and the rest of the mail as it was.
    app.ok_post(
        &w,
        &format!("campaigns/{id}"),
        json!({"betreff": subject, "text": changed["text"], "html": changed["html"], "base": base}),
    )
    .await;
    app.ok_post(&w, &format!("campaigns/{id}/test"), json!({}))
        .await;
    let html = mail_html(&app, &w.email, &format!("[Test] {subject}")).await;
    let body = &expected[expected.find("<!--[if mso]><table>").unwrap()
        ..expected.find("<!--[if mso]></td>").unwrap()];
    assert!(html.contains(body), "{html}");
    assert!(html.contains("ab Dienstag gelten &lt;b&gt;neue&lt;/b&gt; Zeiten."));
}

#[tokio::test]
async fn text_edit_needs_the_right_to_edit() {
    let app = start().await;
    let reader = app.verwalter(&["Adresspflege"]).await;
    let (s, _) = app
        .v_post(&reader, "campaigns/text-edit", json!({"html": FOREIGN}))
        .await;
    assert_eq!(s, 403);
    let (s, _) = app
        .v_post(
            &reader,
            "campaigns/text-edit/apply",
            json!({"html": FOREIGN, "text": "", "texts": []}),
        )
        .await;
    assert_eq!(s, 403);
}

#[tokio::test]
async fn assistant_replaces_a_passage_and_the_test_mail_shows_it() {
    let app = start().await;
    let checker = unique("tepruefer");
    app.pruefadressen(&checker).await;
    let mut mcp = app.mcp(&[("NEWSLETTER_MCP_TEST_ADDRESSES", checker.as_str())]);
    let subject = format!("Winter {}", unique("tm"));
    let (err, text, d) = mcp.werkzeug(
        "entwurf_speichern",
        json!({"betreff": subject, "text": "Ab Montag gelten neue Zeiten.", "html": FOREIGN}),
    );
    assert!(!err, "{text}");
    let id = d["id"].as_u64().unwrap();

    // Ambiguous and missing passages are refused, the draft stays.
    let (err, text, _) = mcp.werkzeug(
        "draft_text_replace",
        json!({"id": id, "old": "Zeiten", "new": "Stunden"}),
    );
    assert!(err && text.contains("2-mal"), "{text}");
    let (err, text, _) = mcp.werkzeug(
        "draft_text_replace",
        json!({"id": id, "old": "Freitag", "new": "Samstag"}),
    );
    assert!(err && text.contains("nicht"), "{text}");

    // Words across a line break of the HTML count as one passage; the text version follows where it matches.
    let (err, text, data) = mcp.werkzeug(
        "draft_text_replace",
        json!({"id": id, "old": "Patienten, ab Montag", "new": "Patienten, ab <Dienstag>"}),
    );
    assert!(!err, "{text}");
    assert_eq!(data["text_changed"], false, "{data}");
    let (err, text, data) = mcp.werkzeug(
        "draft_text_replace",
        json!({"id": id, "old": "gelten neue Zeiten", "new": "gelten die Winterzeiten"}),
    );
    assert!(!err, "{text}");
    assert_eq!(data["text_changed"], true, "{data}");

    let c = app.store.campaign(id).await.unwrap();
    assert_eq!(
        c.body_html.as_deref().unwrap(),
        FOREIGN.replace(
            "Patienten,\n    ab Montag gelten neue Zeiten.",
            "Patienten, ab &lt;Dienstag&gt; gelten die Winterzeiten."
        )
    );
    assert_eq!(c.body_text, "Ab Montag gelten die Winterzeiten.");
    // The assistant reads the changed draft back with draft_read (from the mail editor, card 7B5355B7).
    let (err, text, read) = mcp.werkzeug("draft_read", json!({"id": id}));
    assert!(!err, "{text}");
    assert_eq!(read["html"], c.body_html.as_deref().unwrap(), "{read}");
    assert_eq!(read["text"], "Ab Montag gelten die Winterzeiten.", "{read}");

    // A mail from blocks is built from them again before it goes out: its texts change in the blocks.
    let (err, text, d) = mcp.werkzeug(
        "entwurf_speichern",
        json!({"betreff": "Bausteine", "blocks": [{"type": "heading", "text": "Sprechstunde im Winter"}]}),
    );
    assert!(!err, "{text}");
    let (err, text, _) = mcp.werkzeug(
        "draft_text_replace",
        json!({"id": d["id"], "old": "Winter", "new": "Sommer"}),
    );
    assert!(err && text.contains("Bausteinen"), "{text}");

    let (err, text, _) = mcp.werkzeug("test_mail_senden", json!({"id": id}));
    assert!(!err, "{text}");
    let html = mail_html(&app, &checker, &format!("[Test] {subject}")).await;
    assert!(
        html.contains("Patienten, ab &lt;Dienstag&gt; gelten die Winterzeiten."),
        "{html}"
    );
    assert!(
        html.contains("<td style=\"padding:24px;color:#1f2937\">"),
        "{html}"
    );
}

/// Two equal passages: draft_read lists each place with its own name, and draft_text_replace changes exactly the
/// named one (review of card 51A9F673: "draft_read (Textstellen mit Kennung)").
#[tokio::test]
async fn assistant_changes_one_of_two_equal_places_by_its_name() {
    const TWICE: &str = "<html><body><table><tr><td style=\"padding:16px\">\n\
<p>Grippeimpfung ab Oktober.</p>\n<p><a href=\"https://example.test/grippe\">Mehr erfahren</a></p>\n\
<p>Neue Sprechzeiten im Winter.</p>\n<p><a href=\"https://example.test/zeiten\">Mehr erfahren</a></p>\n\
</td></tr></table></body></html>";
    let app = start().await;
    let checker = unique("teplatz");
    app.pruefadressen(&checker).await;
    let mut mcp = app.mcp(&[("NEWSLETTER_MCP_TEST_ADDRESSES", checker.as_str())]);
    let subject = format!("Herbst {}", unique("tp"));
    let (err, text, d) = mcp.werkzeug(
        "entwurf_speichern",
        json!({"betreff": subject, "text": "Grippeimpfung ab Oktober.", "html": TWICE}),
    );
    assert!(!err, "{text}");
    let id = d["id"].as_u64().unwrap();

    // By its words the passage is ambiguous.
    let (err, text, _) = mcp.werkzeug(
        "draft_text_replace",
        json!({"id": id, "old": "Mehr erfahren", "new": "Zu den Sprechzeiten"}),
    );
    assert!(err && text.contains("2-mal"), "{text}");

    // draft_read names every place: texts and link targets in the order of the mail.
    let (err, text, read) = mcp.werkzeug("draft_read", json!({"id": id}));
    assert!(!err, "{text}");
    let places = read["places"]
        .as_array()
        .unwrap_or_else(|| panic!("{read}"));
    let named: Vec<(&str, &str)> = places
        .iter()
        .map(|p| {
            let value = p["text"].as_str().or(p["link"].as_str()).unwrap();
            (p["place"].as_str().unwrap(), value)
        })
        .collect();
    assert_eq!(
        named,
        [
            ("t0", "Grippeimpfung ab Oktober."),
            ("t1", "Mehr erfahren"),
            ("t2", "Neue Sprechzeiten im Winter."),
            ("t3", "Mehr erfahren"),
            ("l0", "https://example.test/grippe"),
            ("l1", "https://example.test/zeiten"),
        ],
        "{read}"
    );

    // The second "Mehr erfahren" and its link change by name; the first stays.
    let (err, text, _) = mcp.werkzeug(
        "draft_text_replace",
        json!({"id": id, "place": "t3", "new": "Zu den <Sprechzeiten>"}),
    );
    assert!(!err, "{text}");
    let (err, text, _) = mcp.werkzeug(
        "draft_text_replace",
        json!({"id": id, "place": "l1", "new": "https://example.test/winter"}),
    );
    assert!(!err, "{text}");
    // A bad link and an unknown place are refused.
    let (err, text, _) = mcp.werkzeug(
        "draft_text_replace",
        json!({"id": id, "place": "l0", "new": "javascript:alert(1)"}),
    );
    assert!(err, "{text}");
    let (err, text, _) = mcp.werkzeug(
        "draft_text_replace",
        json!({"id": id, "place": "t9", "new": "x"}),
    );
    assert!(err && text.contains("t9"), "{text}");

    let wanted = TWICE.replace(
        "zeiten\">Mehr erfahren",
        "winter\">Zu den &lt;Sprechzeiten&gt;",
    );
    let c = app.store.campaign(id).await.unwrap();
    assert_eq!(c.body_html.as_deref().unwrap(), wanted);

    let (err, text, _) = mcp.werkzeug("test_mail_senden", json!({"id": id}));
    assert!(!err, "{text}");
    let html = mail_html(&app, &checker, &format!("[Test] {subject}")).await;
    assert!(
        html.contains("<a href=\"https://example.test/grippe\">Mehr erfahren</a>"),
        "{html}"
    );
    assert!(
        html.contains("<a href=\"https://example.test/winter\">Zu den &lt;Sprechzeiten&gt;</a>"),
        "{html}"
    );
}

/// The logo row and the footer cell of a system mail, image sources blanked (a mail embeds, the browser links).
fn logo_and_footer(html: &str) -> (String, String) {
    let cut = |from: &str, to: &str| {
        let a = html.find(from).unwrap_or_else(|| panic!("{from}: {html}"));
        let b = a + html[a..].find(to).unwrap_or_else(|| panic!("{to}: {html}")) + to.len();
        let mut out = String::new();
        let mut rest = &html[a..b];
        while let Some(i) = rest.find("src=\"") {
            out.push_str(&rest[..i + 5]);
            rest = &rest[i + 5..];
            rest = &rest[rest.find('"').unwrap()..];
        }
        out + rest
    };
    (
        cut("<tr><td style=\"padding:0 0 0 ", "</td></tr>"),
        cut("<td class=\"nl-small nl-footer\"", "</td></tr></table>"),
    )
}

/// The document "Text ändern" frames, and what it offers to type into.
async fn framed(app: &App, w: &Verwalter, body: Value) -> (String, Value) {
    let opened = app.ok_post(w, "campaigns/text-edit", body).await;
    let r = app
        .http
        .get(format!("{}{}", app.base, opened["url"].as_str().unwrap()))
        .header("cookie", format!("nl_verwaltung={}", w.token))
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 200);
    // What a browser gets has no Windows line ends; the mail transport adds them.
    (r.text().await.unwrap(), opened)
}

async fn test_mail(app: &App, w: &Verwalter, key: &str, subject: &str) -> String {
    let (status, v) = app
        .v_post(w, &format!("signup-mails/{key}/test"), json!({}))
        .await;
    assert_eq!(status, 200, "{v}");
    mail_html(app, &w.email, &format!("[Test] {subject}")).await
}

/// Card F029C01E: "Text ändern" shows each reader mail with the logo and footer it arrives with, and typing and
/// saving put neither into the mail a second time.
#[tokio::test]
async fn text_edit_shows_reader_mails_with_their_logo_and_footer() {
    use base64::Engine;
    let app = start().await;
    let chef = app.verwalter(&["Verwaltung"]).await;
    let mut png = std::io::Cursor::new(Vec::new());
    image::RgbaImage::from_pixel(160, 64, image::Rgba([0, 84, 163, 255]))
        .write_to(&mut png, image::ImageFormat::Png)
        .unwrap();
    let data = base64::engine::general_purpose::STANDARD.encode(png.into_inner());
    let logo = app
        .ok_post(
            &chef,
            "media",
            json!({"filename": "logo.png", "data": data, "alt_text": "Logo Beispielpraxis"}),
        )
        .await;
    let logo = logo["medium"]["id"]
        .as_u64()
        .or_else(|| logo["id"].as_u64())
        .unwrap();
    app.ok_post(
        &chef,
        "settings",
        json!({"logo_media_id": logo.to_string(), "contact_name": "Beispielpraxis am Markt",
               "contact_street": "Musterweg 1", "impressum_url": "https://praxis.example.test/impressum"}),
    )
    .await;
    let (_, list) = app.v_get(&chef, "signup-mails").await;
    let key = |kind: &str| {
        list["mails"]
            .as_array()
            .unwrap()
            .iter()
            .find(|m| m["kind"] == kind)
            .unwrap_or_else(|| panic!("{kind}: {list}"))["key"]
            .as_str()
            .unwrap()
            .to_string()
    };

    for kind in [
        "confirm",
        "welcome",
        "unsubscribe_link",
        "already_subscribed",
    ] {
        let key = key(kind);
        let (_, detail) = app.v_get(&chef, &format!("signup-mails/{key}")).await;
        let blocks = detail["current"]["blocks"].clone();
        let (doc, opened) = framed(&app, &chef, json!({"blocks": blocks, "mail": key})).await;
        assert_eq!(doc.matches("<img ").count(), 1, "{kind}: {doc}");
        assert!(!doc.contains("cid:"), "{kind}: {doc}");
        assert!(doc.contains("src=\"/media/"), "{kind}: {doc}");
        assert_eq!(doc.matches("Musterweg 1").count(), 1, "{kind}: {doc}");
        assert!(!doc.contains("prefers-color-scheme: dark"), "{kind}: {doc}");

        // Typing into the heading and saving: the blocks stay as many as they were.
        let typed = format!("{} Bis bald.", opened["texts"][0].as_str().unwrap());
        let applied = app
            .ok_post(
                &chef,
                "campaigns/text-edit/apply",
                json!({"blocks": blocks, "text": detail["current"]["text"], "mail": key,
                       "texts": [{"index": 0, "value": typed}]}),
            )
            .await;
        assert_eq!(
            applied["blocks"].as_array().unwrap().len(),
            blocks.as_array().unwrap().len(),
            "{kind}: {applied}"
        );
        // The footer stays a line from the settings: never written into the blocks, once in the text version.
        assert!(
            !applied["blocks"].to_string().contains("Musterweg 1"),
            "{kind}: {applied}"
        );
        assert_eq!(
            applied["text"]
                .as_str()
                .unwrap()
                .matches("Musterweg 1")
                .count(),
            1,
            "{kind}: {applied}"
        );
        let subject = format!("{kind} {}", unique("s"));
        app.ok_post(
            &chef,
            &format!("signup-mails/{key}"),
            json!({"subject": subject, "text": applied["text"], "html": null, "blocks": applied["blocks"],
                   "text_manual": false, "revision": detail["revision"]}),
        )
        .await;
        let sent = test_mail(&app, &chef, &key, &subject).await;
        assert!(sent.contains("Bis bald."), "{kind}: {sent}");
        assert_eq!(sent.matches("<img ").count(), 1, "{kind}: {sent}");
        assert_eq!(sent.matches("Musterweg 1").count(), 1, "{kind}: {sent}");
        // Logo and footer in "Text ändern" are those of the sent mail, up to where the image comes from.
        let (doc, _) = framed(
            &app,
            &chef,
            json!({"blocks": applied["blocks"], "mail": key}),
        )
        .await;
        let without_token = |s: String| s.replace("/test-mail?token=test", "/x");
        let (a, b) = logo_and_footer(&doc);
        let (c, d) = logo_and_footer(&sent);
        assert_eq!(a, c, "{kind} logo");
        assert_eq!(without_token(b), without_token(d), "{kind} footer");
    }

    // One's own HTML brings no logo; the footer the sending puts below it shows, and stays out of the stored HTML.
    let key = key("welcome");
    let (_, detail) = app.v_get(&chef, &format!("signup-mails/{key}")).await;
    let body = json!({"html": FOREIGN, "reader_mail": true, "mail": key});
    let (doc, opened) = framed(&app, &chef, body).await;
    assert_eq!(doc.matches("Musterweg 1").count(), 1, "{doc}");
    assert_eq!(doc.matches("<img ").count(), 0, "{doc}");
    assert_eq!(opened["texts"].as_array().unwrap().len(), 3, "{opened}");
    let applied = app
        .ok_post(
            &chef,
            "campaigns/text-edit/apply",
            json!({"html": FOREIGN, "reader_mail": true, "mail": key, "text": "Neue Zeiten.",
                   "texts": [{"index": 0, "value": "Sprechstunde im Sommer"}]}),
        )
        .await;
    assert!(
        !applied["html"].as_str().unwrap().contains("Musterweg"),
        "{applied}"
    );
    let subject = format!("eigen {}", unique("s"));
    app.ok_post(
        &chef,
        &format!("signup-mails/{key}"),
        json!({"subject": subject, "text": "Neue Zeiten.", "html": applied["html"], "blocks": null,
               "text_manual": true, "revision": detail["revision"]}),
    )
    .await;
    let sent = test_mail(&app, &chef, &key, &subject).await;
    assert!(sent.contains("Sprechstunde im Sommer"), "{sent}");
    assert_eq!(sent.matches("Musterweg 1").count(), 1, "{sent}");

    // A page: its content only, the frame around it is the one of "Gestalten" (checked in the browser).
    let key = list["mails"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["kind"] == "page_signup")
        .unwrap()["key"]
        .as_str()
        .unwrap()
        .to_string();
    let (_, detail) = app.v_get(&chef, &format!("signup-mails/{key}")).await;
    assert!(detail["frame"]["logo"].is_object(), "{detail}");
    let (doc, _) = framed(
        &app,
        &chef,
        json!({"blocks": detail["current"]["blocks"], "mail": key}),
    )
    .await;
    assert!(
        !doc.contains("<table role=\"presentation\" width=\"100%\""),
        "{doc}"
    );
    assert!(doc.contains("data-edit-text=\"0\""), "{doc}");
    // Footer and button come as the reader page draws them, not as a mail does (card E52C9CD7).
    assert!(doc.contains("class=\"reader-button\""), "{doc}");
    let footer = detail["frame"]["footer"].as_str().unwrap();
    assert!(footer.starts_with("<address "), "{footer}");
    assert!(footer.contains("<nav "), "{footer}");

    // Another newsletter's mail is not shown.
    let (status, _) = app
        .v_post(
            &chef,
            "campaigns/text-edit",
            json!({"blocks": [], "mail": "newsletter-999999-welcome"}),
        )
        .await;
    assert_eq!(status, 404);
}
