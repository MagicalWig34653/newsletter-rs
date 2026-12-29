//! Converting a pasted mail into blocks (card 06C0B994), against the running program: the administration gets
//! before and after without saving ("Übernehmen" puts the blocks into the editor, which saves them like any
//! change); the assistant has a dry run and saves with `execute`. The test mail in Mailpit shows the same words
//! and links as the pasted mail.

use super::*;
use newsletter::html_read::{link_targets, parse, visible_words};

const MAILCHIMP: &str = include_str!("../fixtures/mail_convert/mailchimp-practice.html");
const NEW_BUILDER: &str = include_str!("../fixtures/mail_convert/mailchimp-new-builder.html");

async fn html_of(app: &App, w: &Verwalter, id: u64) -> Value {
    let (s, v) = app.v_get(w, &format!("campaigns/{id}")).await;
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
    app.ok_post(w, &format!("campaigns/{id}/test"), json!({}))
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
async fn administration_shows_before_and_after_and_saves_nothing() {
    let app = start().await;
    let w = app.verwalter(&["Verwaltung"]).await;
    let id = app
        .ok_post(
            &w,
            "campaigns",
            json!({"betreff": "Neuigkeiten Vergleich", "text": "Neuigkeiten", "html": MAILCHIMP}),
        )
        .await["id"]
        .as_u64()
        .expect("id");

    // The editor sends the HTML it has; the answer is the blocks and the mail built from them.
    let preview = app
        .ok_post(&w, "mail-blocks/convert", json!({"html": MAILCHIMP}))
        .await;
    assert_eq!(preview["found"]["headings"], 1, "{preview}");
    assert_eq!(preview["found"]["buttons"], 1, "{preview}");
    assert_eq!(preview["found"]["pieces"], 3, "{preview}");
    assert_eq!(
        preview["summary"],
        "Erkannt: 1 Überschrift, 3 Texte, 1 Knopf, 1 Trennlinie. 3 HTML-Stücke bleiben, wie sie waren."
    );
    // "Aussehen der Mail" and the nine blocks of its content.
    assert_eq!(preview["blocks"].as_array().unwrap().len(), 10);
    let after = preview["html"].as_str().expect("html");
    assert!(after.contains(">Termin online buchen</a>"), "{after}");
    same_words_and_links(MAILCHIMP, after);
    assert_eq!(html_of(&app, &w, id).await, MAILCHIMP, "nothing saved");

    // Nothing recognisable: a message for people.
    let (s, v) = app
        .v_post(
            &w,
            "mail-blocks/convert",
            json!({"html": "<img src=\"https://bilder.example.test/anzeige.png\" alt=\"Anzeige\">"}),
        )
        .await;
    assert_eq!(s, 422, "{v}");
    assert!(
        v["fehler"].as_str().unwrap().contains("sicher zu erkennen"),
        "{v}"
    );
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
            "campaigns",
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
    // The pasted mail stays among the earlier versions and comes back from there.
    let (err, text, versions) = mcp.werkzeug("draft_versions", json!({"id": id}));
    assert!(!err, "{text}");
    assert_eq!(versions["versions"][0]["kind"], "html", "{versions}");

    let sent = test_mail_html(&app, &w, id, subject).await;
    same_words_and_links(NEW_BUILDER, &sent);

    let (err, text, _) = mcp.werkzeug("draft_convert_blocks", json!({"id": id}));
    assert!(err, "{text}");
    assert!(text.contains("schon aus Bausteinen"), "{text}");
}

#[tokio::test]
async fn a_picture_from_media_becomes_an_image_block() {
    use base64::Engine;
    let app = start().await;
    let w = app.verwalter(&["Verwaltung"]).await;
    let mut png = std::io::Cursor::new(vec![]);
    image::DynamicImage::from(image::RgbImage::from_pixel(
        600,
        300,
        image::Rgb([0, 84, 163]),
    ))
    .write_to(&mut png, image::ImageFormat::Png)
    .unwrap();
    let data = base64::engine::general_purpose::STANDARD.encode(png.into_inner());
    let (s, m) = app
        .k_post(
            &w,
            1,
            "media",
            json!({"filename": "wartezimmer.png", "data": data, "alt_text": "Unser Wartezimmer"}),
        )
        .await;
    assert_eq!(s, 200, "{m}");
    let link = m["link"].as_str().expect("link");
    let pasted =
        format!("<h1>Neues Wartezimmer</h1><img src=\"{link}\" alt=\"Unser Wartezimmer\">");

    let preview = app
        .ok_post(&w, "mail-blocks/convert", json!({"html": pasted}))
        .await;
    assert_eq!(preview["found"]["images"], 1, "{preview}");
    assert_eq!(preview["blocks"][2]["type"], "image", "{preview}");
    assert!(
        preview["html"].as_str().unwrap().contains(link),
        "{preview}"
    );

    // The assistant takes the same way.
    let id = app
        .ok_post(
            &w,
            "campaigns",
            json!({"betreff": "Wartezimmer", "text": "Neues Wartezimmer", "html": pasted}),
        )
        .await["id"]
        .as_u64()
        .expect("id");
    let (err, text, data) = app
        .mcp(&[])
        .werkzeug("draft_convert_blocks", json!({"id": id}));
    assert!(!err, "{text}");
    assert_eq!(data["found"]["images"], 1, "{data}");
}

/// The dialog asks for both previews at once, so the database may pick one of them as a deadlock victim. The request
/// still has to answer. The deadlock is forced here: another transaction holds the second row and then wants the first.
#[tokio::test]
async fn a_preview_survives_a_database_deadlock() {
    let app = start().await;
    let w = app.verwalter(&["Verwaltung"]).await;
    let ask = |html: &'static str| {
        app.v_post(
            &w,
            "campaigns/preview",
            json!({"id": null, "betreff": "", "text": "", "html": html}),
        )
    };
    for html in ["<p>first</p>", "<p>second</p>"] {
        let (status, body) = ask(html).await;
        assert_eq!(status, 200, "{body}");
    }
    let pool = app.store.pool();
    let rows: Vec<u64> = sqlx::query_scalar("SELECT folge FROM vorschauen ORDER BY folge")
        .fetch_all(pool)
        .await
        .unwrap();
    let mut other = pool.begin().await.unwrap();
    // The database gives up on the transaction that changed less: this one changes many rows.
    for n in 0..200 {
        sqlx::query("INSERT INTO vorschauen (token, user_id, html, expires_at) SELECT CONCAT('weight', ?), user_id, '', expires_at FROM vorschauen WHERE folge = ?")
            .bind(n)
            .bind(rows[1])
            .execute(&mut *other)
            .await
            .unwrap();
    }
    sqlx::query("UPDATE vorschauen SET html = 'held' WHERE folge = ?")
        .bind(rows[1])
        .execute(&mut *other)
        .await
        .unwrap();
    let ((status, body), ()) = tokio::join!(ask("<p>third</p>"), async {
        // By now the server holds the first row and waits for the second.
        tokio::time::sleep(std::time::Duration::from_secs(1)).await;
        sqlx::query("UPDATE vorschauen SET html = 'wanted' WHERE folge = ?")
            .bind(rows[0])
            .execute(&mut *other)
            .await
            .unwrap();
        other.rollback().await.unwrap();
    });
    assert_eq!(status, 200, "{body}");
}
