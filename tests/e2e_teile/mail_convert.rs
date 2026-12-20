//! Converting a pasted mail into blocks (card 06C0B994), against the running program: the administration shows
//! before and after and saves only on "Übernehmen"; the assistant has the same with a dry run. The test mail in
//! Mailpit shows the same words and links as the pasted mail.

use super::*;
use newsletter::html_read::{link_targets, parse, visible_words};

const MAILCHIMP: &str = include_str!("../fixtures/mail_convert/mailchimp-practice.html");
const NEW_BUILDER: &str = include_str!("../fixtures/mail_convert/mailchimp-new-builder.html");

async fn html_of(app: &App, w: &Verwalter, id: u64) -> Value {
    let (s, v) = app.v_get(w, &format!("versaende/{id}")).await;
    assert_eq!(s, 200, "{v}");
    v["versand"]["html"].clone()
}

/// The words and links of the pasted mail stand in the sent one in the same order (the footer comes after).
fn same_words_and_links(pasted: &str, sent: &str) {
    let (p, s) = (parse(pasted), parse(sent));
    let words = visible_words(&p);
    let sent_words = visible_words(&s);
    assert!(
        sent_words
            .windows(words.len())
            .any(|w| w == words.as_slice()),
        "words differ:\npasted {words:?}\nsent {sent_words:?}"
    );
    let links = link_targets(&p);
    let sent_links = link_targets(&s);
    assert_eq!(sent_links[..links.len()], links[..], "{sent_links:?}");
}

async fn test_mail_html(app: &App, w: &Verwalter, id: u64, subject: &str) -> String {
    app.ok_post(w, &format!("versaende/{id}/test"), json!({}))
        .await;
    let mail = app.mail_id(&w.email, &format!("[Test] {subject}")).await;
    let m: Value = app
        .http
        .get(format!("{}/api/v1/message/{mail}", app.mailpit))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    m["HTML"].as_str().unwrap_or_default().to_string()
}

#[tokio::test]
async fn pasted_mail_becomes_blocks_only_when_taken() {
    let app = start().await;
    let w = app.verwalter(&["Verwaltung"]).await;
    app.kontakt(&unique("convertreader"), "subscribed").await;
    let subject = "Neuigkeiten Umwandeln";
    let id = app
        .ok_post(
            &w,
            "versaende",
            json!({"betreff": subject, "text": "Neuigkeiten aus der Beispielpraxis", "html": MAILCHIMP}),
        )
        .await["id"]
        .as_u64()
        .expect("id");
    let uri = format!("versaende/{id}/convert-blocks");

    // Before and after: recognised parts, the rest kept; nothing saved yet.
    let preview = app.ok_post(&w, &uri, json!({})).await;
    assert_eq!(preview["found"]["headings"], 1, "{preview}");
    assert_eq!(preview["found"]["buttons"], 1, "{preview}");
    assert_eq!(preview["found"]["pieces"], 2, "{preview}");
    assert_eq!(
        preview["summary"],
        "Erkannt: 1 Überschrift, 1 Text, 1 Knopf, 1 Trennlinie. 2 HTML-Stücke bleiben, wie sie waren."
    );
    assert_eq!(preview["before"], MAILCHIMP);
    let after = preview["after"].as_str().expect("after");
    assert!(after.contains(">Termin online buchen</a>"), "{after}");
    assert_eq!(preview["blocks"].as_array().unwrap().len(), 6);
    assert_eq!(
        html_of(&app, &w, id).await,
        MAILCHIMP,
        "unchanged until taken"
    );

    // Taking an older state is refused: someone changed the draft in between.
    let (s, v) = app
        .v_post(&w, &uri, json!({"execute": true, "revision": "older"}))
        .await;
    assert_eq!(s, 409, "{v}");
    assert_eq!(html_of(&app, &w, id).await, MAILCHIMP);

    // Taking it saves exactly what was shown.
    let taken = app
        .ok_post(
            &w,
            &uri,
            json!({"execute": true, "revision": preview["revision"]}),
        )
        .await;
    assert_eq!(taken["saved"], true, "{taken}");
    assert_eq!(html_of(&app, &w, id).await, preview["after"]);

    // The test mail shows the same words and links as the pasted mail.
    let sent = test_mail_html(&app, &w, id, subject).await;
    same_words_and_links(MAILCHIMP, &sent);
    assert!(sent.contains("abmelden"), "own footer: {sent}");

    // A second time there is nothing to convert.
    let (s, v) = app.v_post(&w, &uri, json!({})).await;
    assert_eq!(s, 422, "{v}");
    assert_eq!(v["fehler"], "Dieser Entwurf besteht schon aus Bausteinen.");

    // Without the right to edit, no conversion.
    let reader = app.verwalter(&["Adresspflege"]).await;
    let (s, _) = app.v_post(&reader, &uri, json!({})).await;
    assert!(s == 403 || s == 404, "{s}");
}

#[tokio::test]
async fn assistant_converts_with_a_dry_run_first() {
    let app = start().await;
    let w = app.verwalter(&["Verwaltung"]).await;
    app.kontakt(&unique("convertmcp"), "subscribed").await;
    let subject = "Dezember Umwandeln";
    let id = app
        .ok_post(
            &w,
            "versaende",
            json!({"betreff": subject, "text": "Dezember in der Beispielpraxis", "html": NEW_BUILDER}),
        )
        .await["id"]
        .as_u64()
        .expect("id");
    let mut mcp = app.mcp(&[]);

    let (err, text, data) = mcp.werkzeug("draft_convert_blocks", json!({"id": id}));
    assert!(!err, "{text}");
    assert!(text.starts_with("Probelauf: nichts gespeichert."), "{text}");
    assert!(text.contains("1 Knopf"), "{text}");
    assert_eq!(data["saved"], false, "{data}");
    assert_eq!(data["found"]["buttons"], 1, "{data}");
    assert!(data["blocks"].is_array(), "{data}");
    assert_eq!(html_of(&app, &w, id).await, NEW_BUILDER);

    let (err, text, data) =
        mcp.werkzeug("draft_convert_blocks", json!({"id": id, "execute": true}));
    assert!(!err, "{text}");
    assert_eq!(data["saved"], true, "{data}");
    assert!(
        text.contains("Als Nächstes eine Test-Mail senden"),
        "{text}"
    );
    let saved = html_of(&app, &w, id).await;
    assert_ne!(saved, NEW_BUILDER);

    let sent = test_mail_html(&app, &w, id, subject).await;
    same_words_and_links(NEW_BUILDER, &sent);

    let (err, text, _) = mcp.werkzeug("draft_convert_blocks", json!({"id": id}));
    assert!(err, "{text}");
    assert!(text.contains("schon aus Bausteinen"), "{text}");
}
