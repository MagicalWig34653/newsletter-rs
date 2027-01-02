//! The texts that used to be fixed (card 7B2A7130) against the running program: mails about the sign-in, pages without
//! JavaScript and the messages of the forms. Unchanged they read as before, a change is what readers get.

use super::*;

const FORM: &str = "application/x-www-form-urlencoded";

/// Saves a change of a mail or page, tries it and publishes it.
async fn publish(app: &App, w: &Verwalter, key: &str, title: &str, line: &str) {
    let (s, v) = app.v_get(w, &format!("signup-mails/{key}")).await;
    assert_eq!(s, 200, "{key}: {v}");
    let mut blocks = v["current"]["blocks"].as_array().unwrap().clone();
    blocks.push(json!({"type": "small", "text": line}));
    let body = json!({"subject": title, "text": "", "blocks": blocks});
    app.ok_post(w, &format!("signup-mails/{key}"), body).await;
    app.ok_post(w, &format!("signup-mails/{key}/test"), json!({}))
        .await;
    app.ok_post(w, &format!("signup-mails/{key}/publish"), json!({}))
        .await;
}

/// The key of a text that stands once for the installation or once for all newsletters.
async fn key_of(app: &App, w: &Verwalter, kind: &str) -> String {
    let (s, v) = app.v_get(w, "signup-mails").await;
    assert_eq!(s, 200, "{v}");
    let found: Vec<_> = v["mails"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|m| m["kind"] == kind)
        .collect();
    assert_eq!(found.len(), 1, "{kind}: {v}");
    found[0]["key"].as_str().unwrap().to_string()
}

async fn body_of(r: reqwest::Response) -> (u16, String) {
    (r.status().as_u16(), r.text().await.unwrap())
}

/// A button pressed without JavaScript.
async fn press(app: &App, path: &str) -> (u16, String) {
    let r = app
        .http
        .post(format!("{}{path}", app.base))
        .header("content-type", FORM)
        .body("")
        .send()
        .await
        .unwrap();
    body_of(r).await
}

async fn recovery_mail(app: &App, w: &Verwalter, subject: &str) -> String {
    app.ok_post(w, "request-link", json!({"email": w.email}))
        .await;
    let id = app.mail_id(&w.email, subject).await;
    app.mail_text(&id).await.replace("\r\n", "\n")
}

#[tokio::test]
async fn a_sign_in_mail_reads_as_before_until_it_is_changed() {
    let app = start().await;
    let chef = app.chef().await;
    let usual = recovery_mail(&app, &chef, "Zugang zur Newsletter-Verwaltung von ").await;
    assert!(
        usual.starts_with(
            "Guten Tag,\n\nSie (oder jemand mit Ihrer Adresse) haben „Passwort vergessen“"
        ),
        "{usual}"
    );
    assert!(usual.contains("Der Link ist 60 Minuten gültig"), "{usual}");

    let key = key_of(&app, &chef, "signin_recovery").await;
    assert_eq!(key, "installation-signin_recovery");
    // Without the link nobody could sign in.
    let (s, e) = app
        .v_post(
            &chef,
            &format!("signup-mails/{key}"),
            json!({"subject": "x", "text": "", "blocks": [{"type": "text", "html": "<p>ohne Link</p>"}]}),
        )
        .await;
    assert_eq!(s, 422, "{e}");

    publish(
        &app,
        &chef,
        &key,
        "Ihr neuer Zugang",
        "Fragen? Telefon 030 000000",
    )
    .await;
    let test = app.mail_id(&chef.email, "[Test] Ihr neuer Zugang").await;
    assert!(app.mail_text(&test).await.contains("Telefon 030 000000"));
    let changed = recovery_mail(&app, &chef, "Ihr neuer Zugang").await;
    assert!(changed.contains("Fragen? Telefon 030 000000"), "{changed}");
    assert!(!link(&changed, "/admin/setup").is_empty(), "{changed}");
    assert!(!changed.contains("{{"), "{changed}");

    // Only who manages the whole installation reads or changes these texts.
    sqlx::query("UPDATE users SET superadmin = 0 WHERE email = ?")
        .bind(&chef.email)
        .execute(app.store.pool())
        .await
        .unwrap();
    let (s, v) = app.v_get(&chef, &format!("signup-mails/{key}")).await;
    assert_eq!(s, 403, "{v}");
    let (s, v) = app.v_get(&chef, "signup-mails").await;
    assert_eq!(s, 200, "{v}");
    assert!(!v.to_string().contains("installation-"), "{v}");
}

#[tokio::test]
async fn pages_without_script_show_the_changed_words() {
    let app = start().await;
    let chef = app.chef().await;

    // Unchanged they read as before.
    let first = app.signup_link(&unique("ohne-skript")).await;
    let (s, page) = press(&app, &format!("/confirm?token={}", token(&first))).await;
    assert_eq!(s, 200, "{page}");
    assert!(page.contains("<h1>Sie sind angemeldet</h1>"), "{page}");
    let (s, page) = press(&app, "/api/ways/abcdefghijklmnopqrstuv").await;
    assert_eq!(s, 404, "{page}");
    assert!(
        page.contains("Dieses Formular gibt es nicht mehr"),
        "{page}"
    );
    let (_, page) = body_of(app.get("/test-mail?token=test").await).await;
    assert!(page.contains("Das war eine Test-Mail"), "{page}");

    for (kind, title) in [
        ("page_confirm", "Noch ein Klick, dann sind Sie dabei"),
        ("page_confirmed", "Schön, dass Sie dabei sind"),
        ("page_already", "Sie stehen schon auf unserer Liste"),
        ("page_unsubscribed", "Schade, auf Wiedersehen"),
        ("page_form_gone", "Dieses Formular ist umgezogen"),
        ("page_test_mail", "Nur eine Probe"),
    ] {
        let key = key_of(&app, &chef, kind).await;
        publish(&app, &chef, &key, title, "Ihre Beispielpraxis").await;
    }

    let email = unique("ohne-skript");
    let l = app.signup_link(&email).await;
    let (_, page) = body_of(app.get(&format!("/confirm?token={}", token(&l))).await).await;
    assert!(
        page.contains("<noscript>") && page.contains("Noch ein Klick"),
        "{page}"
    );
    assert!(page.contains("<form method=\"post\">"), "{page}");
    let (s, page) = press(&app, &format!("/confirm?token={}", token(&l))).await;
    assert_eq!(s, 200, "{page}");
    assert!(
        page.contains("Schön, dass Sie dabei sind") && page.contains("Ihre Beispielpraxis"),
        "{page}"
    );
    let (_, page) = press(&app, &format!("/confirm?token={}", token(&l))).await;
    assert!(
        page.contains("Sie stehen schon auf unserer Liste"),
        "{page}"
    );

    // One-click unsubscribe of the mail program.
    let welcome = app.mail_id(&email, "Willkommen").await;
    let unsubscribe = link(&app.mail_text(&welcome).await, "/unsubscribe");
    let (s, page) = press(&app, &format!("/unsubscribe?token={}", token(&unsubscribe))).await;
    assert_eq!(s, 200, "{page}");
    assert!(page.contains("Schade, auf Wiedersehen"), "{page}");

    let (s, page) = press(&app, "/api/ways/abcdefghijklmnopqrstuv").await;
    assert_eq!(s, 404, "{page}");
    assert!(page.contains("Dieses Formular ist umgezogen"), "{page}");
    let (_, page) = body_of(app.get("/test-mail?token=test").await).await;
    assert!(page.contains("Nur eine Probe"), "{page}");
}

async fn subscribe_badly(app: &App) -> Value {
    let r = app
        .post_json(
            "/api/subscribe",
            json!({"email": "keine-adresse", "einwilligung": true}),
        )
        .await;
    assert_eq!(r.status(), 422);
    r.json().await.unwrap()
}

#[tokio::test]
async fn the_messages_of_the_forms_are_changed_in_the_administration() {
    let app = start().await;
    let chef = app.chef().await;
    let usual = "Bitte geben Sie eine gültige E-Mail-Adresse ein, zum Beispiel name@example.org.";
    assert_eq!(subscribe_badly(&app).await["fehler"], usual);

    let way = app
        .ok_post(
            &chef,
            "ways",
            json!({"name": "Fuss", "integration": "domain"}),
        )
        .await;
    let (s, list) = app.v_get(&chef, "ways").await;
    assert_eq!(s, 200, "{list}");
    assert!(!list.to_string().contains("data-nl-"), "{way} {list}");

    let (s, v) = app.v_get(&chef, "reader-messages").await;
    assert_eq!(s, 200, "{v}");
    let all = v["messages"].as_array().unwrap();
    assert!(all.iter().all(|m| m["text"].is_null()), "{v}");
    for (key, text) in [
        ("invalid_email", "Diese Adresse kennen wir so nicht."),
        ("email_missing", "Ohne \"Adresse\" geht es nicht."),
    ] {
        app.ok_post(
            &chef,
            &format!("reader-messages/{key}"),
            json!({"text": text}),
        )
        .await;
    }
    let (s, e) = app
        .v_post(
            &chef,
            "reader-messages/invalid_email",
            json!({"text": "<b>"}),
        )
        .await;
    assert_eq!(s, 422, "{e}");

    let answer = subscribe_badly(&app).await;
    assert_eq!(
        answer["fehler"], "Diese Adresse kennen wir so nicht.",
        "{answer}"
    );
    // The signup page and the form code carry the words they show by themselves.
    let settings: Value = app.get("/api/settings").await.json().await.unwrap();
    assert_eq!(
        settings["messages"],
        json!({"email_missing": "Ohne \"Adresse\" geht es nicht."})
    );
    let (_, list) = app.v_get(&chef, "ways").await;
    assert!(
        list[0]["snippet"]
            .as_str()
            .unwrap()
            .contains("data-nl-email-missing=\"Ohne &quot;Adresse&quot; geht es nicht.\""),
        "{list}"
    );

    // With several newsletters: nothing ticked.
    app.ok_post(
        &chef,
        "reader-messages/newsletter_missing",
        json!({"text": "Bitte kreuzen Sie etwas an."}),
    )
    .await;
    let r = app
        .post_json(
            "/api/subscribe",
            json!({"email": unique("none"), "einwilligung": true, "newsletters": []}),
        )
        .await;
    assert_eq!(r.status(), 422);
    assert_eq!(
        r.json::<Value>().await.unwrap()["fehler"],
        "Bitte kreuzen Sie etwas an."
    );

    // Empty: the program's words again.
    app.ok_post(&chef, "reader-messages/invalid_email", json!({"text": ""}))
        .await;
    assert_eq!(subscribe_badly(&app).await["fehler"], usual);
}

#[tokio::test]
async fn the_assistant_changes_messages_and_installation_texts() {
    let app = start().await;
    let tester = unique("fixed-tester");
    app.pruefadressen(&tester).await;
    let mut mcp = app.mcp(&[]);

    let (err, text, v) = mcp.werkzeug("reader_messages", json!({}));
    assert!(
        !err && v["messages"].as_array().unwrap().len() > 10,
        "{text}"
    );
    let (err, text, _) = mcp.werkzeug(
        "reader_message_save",
        json!({"key": "invalid_email", "text": "So erreicht Sie keine Post."}),
    );
    assert!(!err, "{text}");
    assert_eq!(
        subscribe_badly(&app).await["fehler"],
        "So erreicht Sie keine Post."
    );

    let (err, text, v) = mcp.werkzeug("signup_mail_read", json!({"kind": "page_test_mail"}));
    assert!(!err, "{text}");
    let blocks = v["current"]["blocks"].clone();
    let (err, text, _) = mcp.werkzeug(
        "signup_mail_save",
        json!({"kind": "page_test_mail", "subject": "Probe vom Assistenten", "blocks": blocks}),
    );
    assert!(!err, "{text}");
    for tool in ["signup_mail_test", "signup_mail_publish"] {
        let (err, text, _) = mcp.werkzeug(tool, json!({"kind": "page_test_mail"}));
        assert!(!err, "{tool}: {text}");
    }
    let (_, page) = body_of(app.get("/test-mail?token=test").await).await;
    assert!(page.contains("Probe vom Assistenten"), "{page}");

    let (err, text, list) = mcp.werkzeug("signup_mails", json!({}));
    assert!(!err, "{text}");
    assert!(
        list.to_string().contains("installation-signin_code"),
        "{list}"
    );
}
