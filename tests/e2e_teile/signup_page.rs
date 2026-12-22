//! Signup page per newsletter (card AB3A585F) against the running program with MariaDB and Mailpit: each newsletter has
//! its own texts and colour, its page can be switched off (neutral page, links from mails keep working), and `/` leads
//! to the sign-in.

use super::*;

async fn page(app: &App, path: &str) -> (u16, String) {
    let r = app.get(path).await;
    (r.status().as_u16(), r.text().await.unwrap())
}

async fn reader_settings(app: &App, key: &str) -> Value {
    app.get(&format!("/api/settings?kunde={key}"))
        .await
        .json()
        .await
        .unwrap()
}

#[tokio::test]
async fn signup_page_root_leads_to_the_sign_in() {
    let app = start().await;
    let client = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .unwrap();
    let r = client.get(format!("{}/", app.base)).send().await.unwrap();
    assert_eq!(r.status(), 303);
    assert_eq!(r.headers()["location"], "/admin");
}

#[tokio::test]
async fn signup_page_texts_and_switch_apply_per_newsletter() {
    let app = start().await;
    let chef = app.chef().await;
    app.ok_post(&chef, "customers", json!({"name": "Beispielverein"}))
        .await;
    let key: String =
        sqlx::query_scalar("SELECT kennung FROM mandanten WHERE name = 'Beispielverein'")
            .fetch_one(app.store.pool())
            .await
            .unwrap();
    let mut mcp = app.mcp(&[]);
    let (err, text, d) = mcp.werkzeug(
        "newsletter_settings_save",
        json!({"newsletter": "Beispielverein", "heading": "Neues aus dem Verein", "accent_color": "#a0005a"}),
    );
    assert!(!err && d["changed"] == true, "{text}");

    // Each newsletter has its own page, texts and colour.
    assert_eq!(
        reader_settings(&app, &key).await["ueberschrift"],
        "Neues aus dem Verein"
    );
    assert_ne!(
        reader_settings(&app, "").await["ueberschrift"],
        "Neues aus dem Verein"
    );
    let (_, css) = page(&app, &format!("/c/{key}/theme.css")).await;
    assert!(css.contains("#a0005a"), "{css}");
    let (_, css) = page(&app, "/theme.css").await;
    assert!(!css.contains("#a0005a"), "{css}");

    // Signed up before the switch: the links from the mails keep working afterwards.
    let confirmed = unique("off-confirmed");
    app.subscribe(&confirmed).await;
    let pending = unique("off-pending");
    let confirm = app.signup_link(&pending).await;
    let unsubscribe_token: String = sqlx::query_scalar(
        "SELECT a.unsubscribe_token FROM abos a JOIN contacts c ON c.id = a.contact_id WHERE c.email = ?",
    )
    .bind(&confirmed)
    .fetch_one(app.store.pool())
    .await
    .unwrap();

    app.ok_post(&chef, "settings", json!({"signup_page": false}))
        .await;
    let (_, v) = app.v_get(&chef, "settings").await;
    assert_eq!(v["kunde"]["signup_page"], false, "{v}");

    // A neutral page: status 404, no form, no name of the newsletter.
    let (status, html) = page(&app, "/subscribe").await;
    assert_eq!(status, 404);
    assert!(html.contains("Diese Seite gibt es nicht"), "{html}");
    assert!(
        !html.contains("<script") && !html.contains("<form"),
        "{html}"
    );
    // Styled like the other reader pages (own style block, light and dark), not the bare browser default.
    assert!(
        html.contains("<style>") && html.contains("prefers-color-scheme:dark"),
        "{html}"
    );
    assert_eq!(page(&app, "/subscribe/newsletter-1").await.0, 404);
    let email = unique("off-new");
    let r = app
        .post_json(
            "/api/subscribe",
            json!({"email": email, "einwilligung": true}),
        )
        .await;
    assert_eq!(r.status(), 404);
    assert_eq!(app.mail_anzahl(&email).await, 0);
    // The other newsletter keeps its page.
    assert_eq!(page(&app, &format!("/c/{key}/subscribe")).await.0, 200);

    // Confirm and unsubscribe work as before, and no page offers the signup any more.
    assert_eq!(reader_settings(&app, "").await["signup_page"], false);
    assert_eq!(page(&app, "/confirm?token=x").await.0, 200);
    let v: Value = app
        .post_json("/api/confirm", json!({"token": token(&confirm)}))
        .await
        .json()
        .await
        .unwrap();
    assert_eq!(v["ergebnis"], "bestaetigt", "{v}");
    let v: Value = app
        .post_json("/api/unsubscribe", json!({"token": unsubscribe_token}))
        .await
        .json()
        .await
        .unwrap();
    assert_eq!(v["ergebnis"], "abgemeldet", "{v}");
    let html = v["page"]["html"].as_str().unwrap();
    assert!(!html.contains("/subscribe"), "{html}");
    let r = app
        .http
        .post(format!(
            "{}/unsubscribe?token={unsubscribe_token}",
            app.base
        ))
        .header("content-type", "application/x-www-form-urlencoded")
        .body("List-Unsubscribe=One-Click")
        .send()
        .await
        .unwrap();
    let html = r.text().await.unwrap();
    assert!(!html.contains("/subscribe"), "{html}");

    // The assistant switches it on again, only after the person's yes.
    let mut args = json!({"newsletter": "Beispielpraxis", "signup_page": true});
    let (_, v) = app.v_get(&chef, "settings").await;
    args["newsletter"] = v["kunde"]["name"].clone();
    let (err, text, d) = mcp.werkzeug("newsletter_settings_save", args.clone());
    assert!(!err && d["changed"] == false, "{text}");
    args["confirmation_code"] = d["confirmation_code"].clone();
    let (err, text, d) = mcp.werkzeug("newsletter_settings_save", args);
    assert!(!err && d["changed"] == true, "{text}");
    assert_eq!(page(&app, "/subscribe").await.0, 200);

    // Another newsletter switched off while the first is on: its key in the path decides.
    let id: u64 = sqlx::query_scalar("SELECT id FROM mandanten WHERE kennung = ?")
        .bind(&key)
        .fetch_one(app.store.pool())
        .await
        .unwrap();
    let (s, v) = app
        .k_post(&chef, id, "settings", json!({"signup_page": false}))
        .await;
    assert_eq!(s, 200, "{v}");
    let r = app
        .http
        .post(format!("{}/c/{key}/unsubscribe?token=x", app.base))
        .header("content-type", "application/x-www-form-urlencoded")
        .body("List-Unsubscribe=One-Click")
        .send()
        .await
        .unwrap();
    let html = r.text().await.unwrap();
    assert!(!html.contains("/subscribe"), "{html}");
}

#[tokio::test]
async fn signup_page_intro_takes_paragraphs_and_the_consent_sentence_is_readable() {
    let app = start().await;
    let chef = app.chef().await;

    // Up to 1000 characters with paragraphs; browsers send CRLF.
    let intro = format!("{}\r\n\r\n{}", "a".repeat(600), "b".repeat(398));
    app.ok_post(&chef, "settings", json!({"einleitung": intro}))
        .await;
    assert_eq!(
        reader_settings(&app, "").await["einleitung"],
        intro.replace("\r\n", "\n")
    );
    let (status, v) = app
        .v_post(&chef, "settings", json!({"einleitung": "a".repeat(1001)}))
        .await;
    assert_eq!(status, 422, "{v}");
    assert!(v.to_string().contains("höchstens 1000 Zeichen"), "{v}");

    // The sentence next to the checkbox, read-only, in the administration and for the assistant.
    let (_, v) = app.v_get(&chef, "settings").await;
    let sentence = v["consent_text"].as_str().unwrap_or_default().to_string();
    assert!(
        sentence.starts_with("Ich möchte den Newsletter von ")
            && sentence.ends_with("über den Link in jeder E-Mail möglich."),
        "{v}"
    );
    let mut mcp = app.mcp(&[]);
    let (err, text, d) = mcp.werkzeug("newsletter_settings", json!({}));
    assert!(!err, "{text}");
    assert_eq!(d["consent_text"], sentence, "{text}");
}
