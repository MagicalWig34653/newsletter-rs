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

async fn page_key(app: &App, w: &Verwalter) -> String {
    let (status, v) = app.v_get(w, "signup-mails").await;
    assert_eq!(status, 200, "{v}");
    let found = v["mails"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["kind"] == "page_signup")
        .unwrap_or_else(|| panic!("no signup page in the list: {v}"));
    assert_eq!(found["section"], "pages", "{found}");
    found["key"].as_str().unwrap().to_string()
}

fn form_block(email_label: &str, consent: &str) -> Value {
    json!({"type": "form", "email_label": email_label, "email_placeholder": "name@example.test",
           "button_label": "Dabei sein", "consent_text": consent})
}

/// Solves the protection task of the signup page the way the widget does (card E2A85267).
async fn solve(app: &App, sitekey: &str) -> String {
    let origin = app.base.clone();
    let post = |path: &str, body: Value| {
        app.http
            .post(format!("{}{path}", app.base))
            .header("origin", &origin)
            .json(&body)
            .send()
    };
    let task: Value = post(
        "/protection/v1/challenge",
        json!({"sitekey": sitekey, "action": "signup"}),
    )
    .await
    .unwrap()
    .json()
    .await
    .unwrap();
    let challenge = task["challenge"]
        .as_str()
        .unwrap_or_else(|| panic!("{task}"))
        .to_string();
    let bits = task["bits"].as_u64().unwrap() as u32;
    let nonce = (0..)
        .find(|&n| verification::leading_zero_bits(&challenge, n) >= bits)
        .unwrap();
    // The protection takes no answer that came back faster than a person could.
    tokio::time::sleep(std::time::Duration::from_secs(4)).await;
    let solved: Value = post(
        "/protection/v1/solve",
        json!({"challenge": challenge, "nonce": nonce}),
    )
    .await
    .unwrap()
    .json()
    .await
    .unwrap();
    solved["token"]
        .as_str()
        .unwrap_or_else(|| panic!("{solved}"))
        .to_string()
}

#[tokio::test]
async fn signup_page_is_edited_published_and_readers_sign_up_on_it_with_proof() {
    let app = start().await;
    let chef = app.verwalter(&["Verwaltung"]).await;
    let key = page_key(&app, &chef).await;
    let path = format!("signup-mails/{key}");

    // The default page has the fixed form block.
    let (_, v) = app.v_get(&chef, &path).await;
    let types: Vec<&str> = v["current"]["blocks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|b| b["type"].as_str().unwrap())
        .collect();
    assert_eq!(types.iter().filter(|t| **t == "form").count(), 1, "{v}");

    // The form can be moved, not removed or doubled.
    let consent = "Ja, {{customer}} darf mir schreiben.";
    for blocks in [
        json!([{"type": "text", "text": "Ohne Formular"}]),
        json!([
            form_block("Adresse", consent),
            form_block("Adresse", consent)
        ]),
        json!([form_block("Adresse", " ")]),
    ] {
        let (status, v) = app
            .v_post(&chef, &path, json!({"subject": "Titel", "blocks": blocks}))
            .await;
        assert_eq!(status, 422, "{v}");
        assert_eq!(v["feld"], "blocks", "{v}");
    }
    // It belongs to this page only.
    let welcome = key.replace("page_signup", "welcome");
    let (status, v) = app
        .v_post(
            &chef,
            &format!("signup-mails/{welcome}"),
            json!({"subject": "Hallo", "blocks": [form_block("Adresse", consent)]}),
        )
        .await;
    assert_eq!(status, 422, "{v}");

    let blocks = json!([
        {"type": "heading", "text": "Schön, dass Sie da sind"},
        form_block("Ihre Adresse", consent),
        {"type": "text", "text": "Unter dem Formular: **kein Spam**."},
    ]);
    let change = json!({"subject": "Post aus der Beispielpraxis", "blocks": blocks});
    let (status, v) = app.v_post(&chef, &path, change.clone()).await;
    assert_eq!(status, 200, "{v}");
    let (status, v) = app.v_post(&chef, &format!("{path}/preview"), change).await;
    assert_eq!(status, 200, "{v}");
    // Nothing reaches readers before "publish".
    assert_eq!(
        reader_settings(&app, "").await["signup"]["title"],
        "Newsletter"
    );
    for step in ["test", "publish"] {
        let (status, v) = app
            .v_post(&chef, &format!("{path}/{step}"), json!({}))
            .await;
        assert_eq!(status, 200, "{v}");
    }

    app.ok_post(&chef, "signup-protection", json!({"enabled": true}))
        .await;
    let s = reader_settings(&app, "").await;
    let page = &s["signup"];
    assert_eq!(page["title"], "Post aus der Beispielpraxis", "{s}");
    assert!(
        page["above"]
            .as_str()
            .unwrap()
            .contains("Schön, dass Sie da sind"),
        "{s}"
    );
    assert!(
        page["below"]
            .as_str()
            .unwrap()
            .contains("<strong>kein Spam</strong>"),
        "{s}"
    );
    assert_eq!(page["email_label"], "Ihre Adresse", "{s}");
    assert_eq!(page["email_placeholder"], "name@example.test", "{s}");
    assert_eq!(page["button"], "Dabei sein", "{s}");
    let shown = page["consent"].as_str().unwrap().to_string();
    assert!(
        shown.starts_with("Ja, ") && shown.ends_with(" darf mir schreiben."),
        "{s}"
    );
    let hint = page["consent_hint"].as_str().unwrap().to_string();
    assert!(
        hint.contains("Abmeldung") && hint.contains("jederzeit"),
        "{s}"
    );
    let wording = format!("{shown} {hint}");
    let sitekey = s["protection"]["sitekey"].as_str().unwrap().to_string();

    let email = unique("own-page");
    let body = |answer: &str, wording: &str| json!({"email": email, "einwilligung": true, "protection": answer, "consent_wording": wording});
    // Without a solved task nobody gets on the list.
    let r = app.post_json("/api/subscribe", body("", &wording)).await;
    assert_eq!(r.status(), 422);
    // A sentence that is no longer the published one: read it again.
    let token_stale = solve(&app, &sitekey).await;
    let r = app
        .post_json("/api/subscribe", body(&token_stale, "Ein älterer Satz."))
        .await;
    assert_eq!(r.status(), 422);
    let v: Value = r.json().await.unwrap();
    assert_eq!(v["feld"], "einwilligung", "{v}");
    assert_eq!(app.mail_anzahl(&email).await, 0);
    let answer = solve(&app, &sitekey).await;
    let r = app
        .post_json("/api/subscribe", body(&answer, &wording))
        .await;
    assert_eq!(r.status(), 200);
    let id = app.mail_id(&email, "Bitte bestätigen Sie").await;
    let confirm = link(&app.mail_text(&id).await, "/confirm");
    let r = app
        .post_json("/api/confirm", json!({"token": token(&confirm)}))
        .await;
    assert_eq!(r.status(), 200);

    // The consent proof holds the sentence this person saw.
    let stored: String = sqlx::query_scalar(
        "SELECT a.consent_wording FROM abos a JOIN contacts c ON c.id = a.contact_id WHERE c.email = ?",
    )
    .bind(&email)
    .fetch_one(app.store.pool())
    .await
    .unwrap();
    assert_eq!(stored, wording);

    // Back to the default; the old settings texts are no second way.
    let (status, v) = app.v_post(&chef, &format!("{path}/reset"), json!({})).await;
    assert_eq!(status, 200, "{v}");
    assert_eq!(
        reader_settings(&app, "").await["signup"]["title"],
        "Newsletter"
    );
    let (_, v) = app.v_get(&chef, "settings").await;
    for gone in ["texte", "consent_text"] {
        assert!(
            v[gone]["ueberschrift"].is_null() && v[gone]["heading"].is_null(),
            "{v}"
        );
    }
    assert!(v["kunde"]["einleitung"].is_null(), "{v}");
}

#[tokio::test]
async fn signup_page_is_changed_by_the_assistant_the_same_way() {
    let app = start().await;
    let mut mcp = app.mcp(&[]);
    let (err, text, d) = mcp.werkzeug("signup_mail_read", json!({"kind": "page_signup"}));
    assert!(!err, "{text}");
    assert!(
        d["current"]["blocks"]
            .as_array()
            .unwrap()
            .iter()
            .any(|b| b["type"] == "form"),
        "{d}"
    );
    let (err, text, _) = mcp.werkzeug(
        "signup_mail_save",
        json!({"kind": "page_signup", "subject": "Vom Assistenten",
               "blocks": [form_block("Adresse", "Ich möchte den Newsletter erhalten.")]}),
    );
    assert!(!err, "{text}");
    for tool in ["signup_mail_test", "signup_mail_publish"] {
        let (err, text, _) = mcp.werkzeug(tool, json!({"kind": "page_signup"}));
        assert!(!err, "{text}");
    }
    let s = reader_settings(&app, "").await;
    assert_eq!(s["signup"]["title"], "Vom Assistenten", "{s}");
    assert_eq!(s["signup"]["button"], "Dabei sein", "{s}");
    // The former settings fields point to the one way.
    let (err, text, _) = mcp.werkzeug("newsletter_settings_save", json!({"heading": "Alt"}));
    assert!(err && text.contains("signup_mail_save"), "{text}");
}
