//! The footer under a newsletter is part of the mail (card 7B2A7130), against the running program: preview, test mail
//! and sent mail show the same changed lines, a draft nobody touched goes out as before, and nobody gets a mail without
//! the unsubscribe link.

use super::*;

async fn draft(app: &App, w: &Verwalter, id: u64) -> Value {
    let (s, v) = app.v_get(w, &format!("campaigns/{id}")).await;
    assert_eq!(s, 200, "{v}");
    v["versand"].clone()
}

async fn html_of(app: &App, id: &str) -> String {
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

async fn preview(app: &App, w: &Verwalter, body: Value) -> String {
    let (s, v) = app.v_post(w, "campaigns/preview", body).await;
    assert_eq!(s, 200, "{v}");
    app.http
        .get(format!("{}{}", app.base, v["url"].as_str().unwrap()))
        .header("cookie", format!("nl_verwaltung={}", w.token))
        .send()
        .await
        .unwrap()
        .text()
        .await
        .unwrap()
}

/// Test mail, release, and the mail one reader gets: (test HTML, test text, sent HTML, sent text).
async fn sent(
    app: &App,
    w: &Verwalter,
    id: u64,
    subject: &str,
    reader: &str,
) -> (String, String, String, String) {
    app.ok_post(w, &format!("campaigns/{id}/test"), json!({}))
        .await;
    let test = app.mail_id(&w.email, &format!("[Test] {subject}")).await;
    let test_text = app.mail_text(&test).await;
    app.ok_post(
        w,
        &format!("campaigns/{id}/release"),
        json!({"code": code_aus(&test_text)}),
    )
    .await;
    let mail = app.mail_id(reader, subject).await;
    (
        html_of(app, &test).await,
        test_text,
        html_of(app, &mail).await,
        app.mail_text(&mail).await,
    )
}

async fn create(app: &App, w: &Verwalter, body: Value) -> u64 {
    app.ok_post(w, "campaigns", body).await["id"]
        .as_u64()
        .expect("id")
}

#[tokio::test]
async fn an_untouched_draft_shows_its_footer_and_goes_out_as_before() {
    let app = start().await;
    let w = app.verwalter(&["Verwaltung"]).await;
    let reader = unique("footerusual");
    app.kontakt(&reader, "subscribed").await;
    let words = json!([{"type": "text", "text": "Hallo zusammen"}]);
    let id = create(
        &app,
        &w,
        json!({"betreff": "Wie immer", "text": "", "blocks": words}),
    )
    .await;

    // The editor opens the draft with the two lines every newsletter has.
    let d = draft(&app, &w, id).await;
    let blocks = d["blocks"].as_array().expect("blocks").clone();
    assert_eq!(blocks.len(), 3, "{d}");
    assert_eq!(blocks[1]["part"], "reason", "{d}");
    assert_eq!(blocks[2]["part"], "legal", "{d}");
    // Saved without a change to them: nothing about the stored mail changes.
    app.ok_post(
        &w,
        &format!("campaigns/{id}"),
        json!({"betreff": "Wie immer", "text": "", "blocks": blocks}),
    )
    .await;
    let again = draft(&app, &w, id).await;
    assert_eq!(again["html"], d["html"]);
    assert_eq!(again["text"], d["text"]);
    assert!(!again["html"].as_str().unwrap().contains("{{"), "{again}");

    let (_, _, html, text) = sent(&app, &w, id, "Wie immer", &reader).await;
    // The footer as the mailer has always written it: below everything the draft holds, one line, one link.
    let stored = d["html"].as_str().unwrap();
    let html = html.replace("\r\n", "\n");
    let body = &stored[..stored.rfind("</body>").unwrap_or(stored.len())];
    let footer = html.strip_prefix(body).expect("the draft first");
    assert!(
        footer.starts_with(
            "<style>.nl-footer a{color:#1d4ed8}</style><hr style=\"max-width:600px;border:none;"
        ),
        "{footer}"
    );
    assert!(footer.contains("<p class=\"nl-footer\""), "{footer}");
    assert!(footer.contains("Sie erhalten diese E-Mail"), "{footer}");
    assert_eq!(footer.matches("/unsubscribe?token=").count(), 1, "{footer}");
    assert_eq!(text.matches("/unsubscribe?token=").count(), 1, "{text}");
}

#[tokio::test]
async fn changed_footer_lines_are_the_same_in_preview_test_and_sent_mail() {
    let app = start().await;
    let w = app.verwalter(&["Verwaltung"]).await;
    let reader = unique("footerown");
    app.kontakt(&reader, "subscribed").await;
    app.ok_post(
        &w,
        "settings",
        json!({"impressum_url": "https://praxis.example.test/impressum"}),
    )
    .await;
    let blocks = json!([
        {"type": "text", "text": "Hallo zusammen"},
        {"type": "small", "part": "reason",
         "text": "Sie lesen den Brief der Beispielpraxis. [Nicht mehr lesen]({{unsubscribe_link}})", "align": "center"},
        {"type": "small", "part": "legal", "text": ""}
    ]);
    // The same through the assistant.
    let mut mcp = app.mcp(&[]);
    let (err, text, data) = mcp.werkzeug(
        "entwurf_speichern",
        json!({"betreff": "Eigene Zeile", "blocks": blocks}),
    );
    assert!(!err, "{text}");
    let id = data["id"].as_u64().expect("id");
    let (err, text, read) = mcp.werkzeug("draft_read", json!({"id": id}));
    assert!(!err, "{text}");
    assert_eq!(read["blocks"][1]["part"], "reason", "{read}");

    let shown = preview(
        &app,
        &w,
        json!({"id": id, "betreff": "Eigene Zeile", "text": "", "blocks": blocks}),
    )
    .await;
    let (test, test_text, html, plain) = sent(&app, &w, id, "Eigene Zeile", &reader).await;
    for (what, mail) in [("preview", &shown), ("test", &test), ("sent", &html)] {
        assert!(
            mail.contains("Sie lesen den Brief der Beispielpraxis."),
            "{what}: {mail}"
        );
        assert!(mail.contains(">Nicht mehr lesen</a>"), "{what}: {mail}");
        assert!(
            mail.contains("https://praxis.example.test/impressum"),
            "{what}: {mail}"
        );
        assert!(
            !mail.contains("Sie erhalten diese E-Mail"),
            "{what}, the usual line is gone: {mail}"
        );
        assert!(!mail.contains("{{"), "{what}, no code left: {mail}");
    }
    for (what, mail) in [("test", &test_text), ("sent", &plain)] {
        assert!(
            mail.contains("Sie lesen den Brief der Beispielpraxis."),
            "{what}: {mail}"
        );
        assert!(!mail.contains("{{"), "{what}: {mail}");
    }
    // The link in the sent mail is the reader's own and works.
    let at = html.find("/unsubscribe?token=").expect("own link");
    let link: String = html[at..]
        .chars()
        .take_while(|c| *c != '"' && *c != '&')
        .collect();
    assert!(plain.contains(&link), "{plain}");
    let r = app
        .http
        .get(format!("{}{link}", app.base))
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 200);
    assert!(
        !test.contains("/unsubscribe?token="),
        "a test mail unsubscribes nobody: {test}"
    );
}

#[tokio::test]
async fn own_html_brings_its_footer_and_a_lost_link_comes_back() {
    let app = start().await;
    let w = app.verwalter(&["Verwaltung"]).await;
    let reader = unique("footerhtml");
    app.kontakt(&reader, "subscribed").await;

    let (s, footer) = app.v_get(&w, "mail-blocks/footer").await;
    assert_eq!(s, 200, "{footer}");
    let written = footer["html"].as_str().expect("html");
    assert!(written.contains("{{unsubscribe_link}}"), "{footer}");
    assert!(
        footer["text"]
            .as_str()
            .unwrap()
            .contains("{{unsubscribe_link}}"),
        "{footer}"
    );

    // Own HTML with the written-out footer, one sentence changed.
    let own = format!(
        "<p>Eigenes HTML</p>{}",
        written.replace("Sie erhalten diese E-Mail", "Diese Post kommt")
    );
    assert!(own.contains("Diese Post kommt"), "{written}");
    let body = json!({"betreff": "Eigenes HTML", "text": "Eigenes HTML\n\nAbmelden: {{unsubscribe_link}}", "html": own});
    let id = create(&app, &w, body.clone()).await;
    let mut p = body.clone();
    p["id"] = json!(id);
    let shown = preview(&app, &w, p).await;
    let (test, _, html, plain) = sent(&app, &w, id, "Eigenes HTML", &reader).await;
    for (what, mail) in [("preview", &shown), ("test", &test), ("sent", &html)] {
        assert!(mail.contains("Diese Post kommt"), "{what}: {mail}");
        assert!(
            !mail.contains("Sie erhalten diese E-Mail"),
            "{what}: {mail}"
        );
        assert!(!mail.contains("{{"), "{what}: {mail}");
    }
    assert_eq!(html.matches("/unsubscribe?token=").count(), 1, "{html}");
    assert_eq!(plain.matches("/unsubscribe?token=").count(), 1, "{plain}");

    // An own footer that lost the link: the usual line is there as well.
    let id = create(
        &app,
        &w,
        json!({"betreff": "Ohne Link", "text": "", "blocks": [
            {"type": "text", "text": "Hallo"},
            {"type": "small", "part": "reason", "text": "Nur ein Satz ohne Link."}
        ]}),
    )
    .await;
    let (_, _, html, plain) = sent(&app, &w, id, "Ohne Link", &reader).await;
    assert!(html.contains("Nur ein Satz ohne Link."), "{html}");
    assert_eq!(html.matches("/unsubscribe?token=").count(), 1, "{html}");
    assert_eq!(plain.matches("/unsubscribe?token=").count(), 1, "{plain}");
}
