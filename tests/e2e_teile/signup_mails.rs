//! Signup mails editable per newsletter (card DD603CB1), against the running program with MariaDB and Mailpit: change, test mail,
//! publish, and the next signup gets exactly that version; the fixed parts cannot be removed.

use super::*;

/// Key of the newsletter's mail of this kind in the list.
async fn newsletter_key(app: &App, w: &Verwalter, kind: &str) -> String {
    let (status, v) = app.v_get(w, "signup-mails").await;
    assert_eq!(status, 200, "{v}");
    v["mails"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["scope"] == "newsletter" && m["kind"] == kind)
        .unwrap_or_else(|| panic!("{v}"))["key"]
        .as_str()
        .unwrap()
        .to_string()
}

/// Signs up and confirms, without waiting for a welcome mail.
async fn confirm(app: &App, email: &str) {
    let l = app.signup_link(email).await;
    let r = app
        .post_json("/api/confirm", json!({"token": token(&l)}))
        .await;
    assert_eq!(r.status(), 200);
}

#[tokio::test]
async fn signup_mails_confirm_mail_is_changed_tested_published_and_sent() {
    let app = start().await;
    let chef = app.verwalter(&["Verwaltung"]).await;
    let key = newsletter_key(&app, &chef, "confirm").await;

    // The fixed confirmation link cannot be removed, unknown placeholders are refused.
    let (status, v) = app
        .v_post(
            &chef,
            &format!("signup-mails/{key}"),
            json!({"subject": "Fast geschafft", "text": "Danke!"}),
        )
        .await;
    assert_eq!(status, 422, "{v}");
    assert_eq!(v["feld"], "text", "{v}");
    // The message names the link in words, not as a code.
    let msg = v["fehler"].as_str().unwrap();
    assert!(msg.contains("Bestätigungslink"), "{v}");
    assert!(!msg.contains("{{"), "{v}");
    let (status, v) = app
        .v_post(
            &chef,
            &format!("signup-mails/{key}"),
            json!({"subject": "Hallo", "text": "{{confirm_link}}", "html": "<p>ohne Link</p>"}),
        )
        .await;
    assert_eq!(status, 422, "{v}");
    assert_eq!(v["feld"], "html", "{v}");

    // The preview shows unsaved text with the fixed footer, without saving anything.
    let (status, v) = app
        .v_post(
            &chef,
            &format!("signup-mails/{key}/preview"),
            json!({"subject": "Vorab {{newsletter}}", "text": "Hallo {{customer}}\n{{confirm_link}}",
                   "html": "<html><body><p>Hallo</p><a href=\"{{confirm_link}}\">Ja</a></body></html>"}),
        )
        .await;
    assert_eq!(status, 200, "{v}");
    assert_eq!(v["betreff"], "Vorab Newsletter", "{v}");
    let text = v["text"].as_str().unwrap();
    assert!(text.contains("/test-mail?token=test"), "{v}");
    assert!(text.contains("\n-- \nSie erhalten diese E-Mail"), "{v}");
    assert_eq!(v["hat_html"], true, "{v}");
    let (_, detail) = app.v_get(&chef, &format!("signup-mails/{key}")).await;
    assert_eq!(
        detail["state"], "default",
        "the preview saves nothing: {detail}"
    );

    let subject = format!("Fast geschafft {}", &unique("s")[..8]);
    let text = "Hallo,\n\nein Klick fehlt noch für {{newsletter}} von {{customer}}:\n{{confirm_link}}\n\nGültig: {{valid_days}}.";
    let (status, v) = app
        .v_post(
            &chef,
            &format!("signup-mails/{key}"),
            json!({"subject": subject, "text": text}),
        )
        .await;
    assert_eq!(status, 200, "{v}");
    assert_eq!(v["state"], "draft", "{v}");

    // Publishing needs a test mail of exactly this version; until then readers get the old one.
    let (status, v) = app
        .v_post(&chef, &format!("signup-mails/{key}/publish"), json!({}))
        .await;
    assert_eq!(status, 409, "{v}");
    let early = unique("early");
    app.post_json(
        "/api/subscribe",
        json!({"email": early, "einwilligung": true}),
    )
    .await;
    app.mail_id(&early, "Bitte bestätigen Sie").await;

    // The test mail goes to the person and its links register nobody.
    let (status, v) = app
        .v_post(&chef, &format!("signup-mails/{key}/test"), json!({}))
        .await;
    assert_eq!(status, 200, "{v}");
    let test = app
        .mail_text(&app.mail_id(&chef.email, &format!("[Test] {subject}")).await)
        .await;
    assert!(test.contains("Gültig: 7 Tage."), "{test}");
    let test_link = link(&test, "/test-mail");
    let page = app.http.get(&test_link).send().await.unwrap();
    assert_eq!(page.status(), 200);
    assert!(page.text().await.unwrap().contains("Test-Mail"));

    let (status, v) = app
        .v_post(&chef, &format!("signup-mails/{key}/publish"), json!({}))
        .await;
    assert_eq!(status, 200, "{v}");
    assert_eq!(v["state"], "own", "{v}");

    // The next signup gets the published version, with the fixed footer, and its link confirms.
    let reader = unique("reader");
    app.post_json(
        "/api/subscribe",
        json!({"email": reader, "einwilligung": true}),
    )
    .await;
    let mail = app
        .mail_text(&app.mail_id(&reader, &subject).await)
        .await
        .replace("\r\n", "\n");
    assert!(
        mail.contains("ein Klick fehlt noch für Newsletter von"),
        "{mail}"
    );
    assert!(
        mail.contains("\n-- \nSie erhalten diese E-Mail, weil diese Adresse"),
        "{mail}"
    );
    let r = app
        .post_json(
            "/api/confirm",
            json!({"token": token(&link(&mail, "/confirm"))}),
        )
        .await;
    assert_eq!(r.status(), 200);
    assert_eq!(app.contact(&reader).await.status, "subscribed");

    // Back to the default: the next signup gets the program's wording again.
    let (status, v) = app
        .v_post(&chef, &format!("signup-mails/{key}/reset"), json!({}))
        .await;
    assert_eq!(status, 200, "{v}");
    assert_eq!(v["state"], "default", "{v}");
    let later = unique("later");
    app.post_json(
        "/api/subscribe",
        json!({"email": later, "einwilligung": true}),
    )
    .await;
    app.mail_id(&later, "Bitte bestätigen Sie").await;
}

#[tokio::test]
async fn signup_mails_welcome_mail_is_changed_and_can_be_switched_off() {
    let app = start().await;
    let chef = app.verwalter(&["Verwaltung"]).await;
    let key = newsletter_key(&app, &chef, "welcome").await;
    let subject = format!("Schön, dass Sie da sind {}", &unique("w")[..8]);
    app.ok_post(
        &chef,
        &format!("signup-mails/{key}"),
        json!({"subject": subject, "text": "Willkommen bei {{customer}}!",
               "html": "<html><body><p>Willkommen bei {{customer}}!</p></body></html>"}),
    )
    .await;
    app.ok_post(&chef, &format!("signup-mails/{key}/test"), json!({}))
        .await;
    app.ok_post(&chef, &format!("signup-mails/{key}/publish"), json!({}))
        .await;

    let reader = unique("welcome");
    confirm(&app, &reader).await;
    let mail = app.mail_text(&app.mail_id(&reader, &subject).await).await;
    // The unsubscribe link is a fixed part, even though the text does not mention it.
    let unsubscribe = link(&mail, "/unsubscribe");
    assert!(!unsubscribe.is_empty(), "{mail}");

    let (status, v) = app
        .v_post(
            &chef,
            &format!("signup-mails/{key}/enabled"),
            json!({"enabled": false}),
        )
        .await;
    assert_eq!(status, 200, "{v}");
    assert_eq!(v["enabled"], false, "{v}");
    let quiet = unique("quiet");
    confirm(&app, &quiet).await;
    app.wait_for_outbox().await;
    tokio::time::sleep(Duration::from_secs(2)).await;
    assert_eq!(
        app.mail_anzahl(&quiet).await,
        1,
        "only the confirmation mail"
    );
}

#[tokio::test]
async fn signup_mails_tags_have_no_own_texts_and_keep_the_standard_mail() {
    // Lino 20.12. (question 8): signup mails only per newsletter, no own texts per tag.
    let app = start().await;
    let chef = app.verwalter(&["Verwaltung"]).await;
    let (status, v) = app
        .v_post(
            &chef,
            "tags",
            json!({"name": "Herbstkurs", "mail_betreff": "Alt", "mail_text": "Alt"}),
        )
        .await;
    assert_eq!(status, 422, "{v}");
    assert!(
        v["fehler"].as_str().unwrap().contains("keine eigenen"),
        "{v}"
    );
    let tag = app
        .ok_post(&chef, "tags", json!({"name": "Herbstkurs"}))
        .await["id"]
        .as_u64()
        .unwrap();
    let (status, v) = app
        .v_get(&chef, &format!("signup-mails/tag-{tag}-confirm"))
        .await;
    assert_eq!(status, 404, "{v}");
    let (_, list) = app.v_get(&chef, "signup-mails").await;
    assert!(
        list["mails"]
            .as_array()
            .unwrap()
            .iter()
            .all(|m| m["scope"] == "newsletter"),
        "{list}"
    );

    // An opt-in way of this tag sends the newsletter's confirmation with the fixed footer; the tag has no mail.
    let way = app
        .ok_post(
            &chef,
            "ways",
            json!({"name": "Kursanmeldung", "tag_id": tag, "integration": "domain"}),
        )
        .await;
    let id = way["id"].as_u64().unwrap();
    app.exec("UPDATE optin_ways SET published = TRUE WHERE id = ?", id)
        .await;
    let (_, list) = app.v_get(&chef, "ways").await;
    let public_id = list
        .as_array()
        .and_then(|w| w.iter().find(|w| w["id"] == id))
        .and_then(|w| w["public_id"].as_str())
        .unwrap_or_else(|| panic!("{list}"))
        .to_string();
    let reader = unique("kurs");
    let r = app
        .post_json(
            &format!("/api/ways/{public_id}"),
            json!({"email": reader, "consent": true}),
        )
        .await;
    assert_eq!(r.status(), 200);
    let mail = app
        .mail_text(
            &app.mail_id(&reader, "Bitte bestätigen Sie Ihre Newsletter-Anmeldung")
                .await,
        )
        .await
        .replace("\r\n", "\n");
    assert!(mail.contains("\n-- \nSie erhalten diese E-Mail"), "{mail}");
    assert!(!link(&mail, "/confirm").is_empty(), "{mail}");
    assert!(!mail.contains("/preregistration/"), "{mail}");
}

#[tokio::test]
async fn signup_mails_assistant_changes_tests_publishes_and_resets() {
    let app = start().await;
    let tester = unique("signup-tester");
    app.pruefadressen(&tester).await;
    let mut mcp = app.mcp(&[]);
    let (err, text, list) = mcp.werkzeug("signup_mails", json!({}));
    assert!(!err, "{text}");
    assert!(
        list["mails"]
            .as_array()
            .unwrap()
            .iter()
            .any(|m| m["kind"] == "welcome"),
        "{list}"
    );

    // The tag tool no longer writes mail texts.
    let (err, text, _) = mcp.werkzeug(
        "tag_speichern",
        json!({"name": "Laden", "mail_betreff": "Alt"}),
    );
    assert!(err && text.contains("keine eigenen"), "{text}");
    let (err, text, _) = mcp.werkzeug("tag_speichern", json!({"name": "Laden"}));
    assert!(!err, "{text}");
    let (err, text, _) = mcp.werkzeug("signup_mail_read", json!({"tag": "Laden"}));
    assert!(
        err && text.contains("je Newsletter"),
        "tags have no signup mail: {text}"
    );

    let subject = format!("Bitte bestätigen {}", &tester[..8]);
    let (err, text, _) = mcp.werkzeug(
        "signup_mail_save",
        json!({"kind": "confirm", "subject": subject, "text": "Ohne Link"}),
    );
    assert!(err && text.contains("Bestätigungslink"), "{text}");
    let (err, text, _) = mcp.werkzeug(
        "signup_mail_save",
        json!({"kind": "confirm", "subject": subject, "text": "Bitte hier klicken:\n{{confirm_link}}"}),
    );
    assert!(!err, "{text}");
    let (err, text, _) = mcp.werkzeug("signup_mail_publish", json!({"kind": "confirm"}));
    assert!(err && text.contains("Test-Mail"), "{text}");
    let (err, text, _) = mcp.werkzeug("signup_mail_test", json!({"kind": "confirm"}));
    assert!(!err, "{text}");
    app.mail_id(&tester, &format!("[Test] {subject}")).await;
    let (err, text, _) = mcp.werkzeug("signup_mail_publish", json!({"kind": "confirm"}));
    assert!(!err, "{text}");
    let (err, text, mail) = mcp.werkzeug("signup_mail_read", json!({"kind": "confirm"}));
    assert!(!err, "{text}");
    assert_eq!(mail["state"], "own", "{mail}");

    let reader = unique("mcp-reader");
    app.post_json(
        "/api/subscribe",
        json!({"email": reader, "einwilligung": true}),
    )
    .await;
    assert!(
        app.mail_text(&app.mail_id(&reader, &subject).await)
            .await
            .starts_with("Bitte hier klicken:")
    );

    let (err, text, _) = mcp.werkzeug("signup_mail_reset", json!({"kind": "confirm"}));
    assert!(
        err && text.contains("confirm"),
        "reset needs confirm: {text}"
    );
    let (err, text, mail) = mcp.werkzeug(
        "signup_mail_reset",
        json!({"kind": "confirm", "confirm": true}),
    );
    assert!(!err, "{text}");
    assert_eq!(mail["state"], "default", "{mail}");

    // The own text stays among the earlier versions and comes back as a change to test and publish.
    // Kept shortly before midnight UTC: in Germany it is the next day already.
    sqlx::query("UPDATE signup_mail_versions SET published_at = '2026-01-15 23:30:00', replaced_at = '2026-01-15 23:30:00'")
        .execute(app.store.pool())
        .await
        .unwrap();
    let (err, text, mail) = mcp.werkzeug("signup_mail_read", json!({"kind": "confirm"}));
    assert!(!err, "{text}");
    assert!(text.contains("Frühere Fassungen"), "{text}");
    assert!(
        text.contains("(übernommen 16.01.2026, 00:30 Uhr, ersetzt 16.01.2026, 00:30 Uhr)"),
        "{text}"
    );
    assert_eq!(
        mail["versions"][0]["published_at"], "2026-01-16T00:30:00+01:00",
        "{mail}"
    );
    let version = mail["versions"][0]["id"]
        .as_u64()
        .unwrap_or_else(|| panic!("{mail}"));
    let (err, text, mail) = mcp.werkzeug(
        "signup_mail_restore",
        json!({"kind": "confirm", "version": version}),
    );
    assert!(!err, "{text}");
    assert_eq!(mail["state"], "draft", "{mail}");
    assert_eq!(mail["draft"]["subject"], subject, "{mail}");
    let (err, text, _) = mcp.werkzeug(
        "signup_mail_restore",
        json!({"kind": "confirm", "version": 999_999_999u64}),
    );
    assert!(err, "unknown version: {text}");

    let (err, text, mail) = mcp.werkzeug("signup_mail_welcome", json!({"enabled": false}));
    assert!(!err, "{text}");
    assert_eq!(mail["enabled"], false, "{mail}");
}

#[tokio::test]
async fn signup_mails_earlier_versions_come_back_and_concurrent_changes_are_noticed() {
    let app = start().await;
    let chef = app.verwalter(&["Verwaltung"]).await;
    let key = newsletter_key(&app, &chef, "confirm").await;
    let save = |subject: &str, revision: Option<&Value>| {
        let mut b = json!({"subject": subject, "text": "Bitte klicken:\n{{confirm_link}}"});
        if let Some(r) = revision {
            b["revision"] = r.clone();
        }
        b
    };
    let publish = async |subject: &str| {
        let (_, v) = app.v_get(&chef, &format!("signup-mails/{key}")).await;
        let (status, v) = app
            .v_post(
                &chef,
                &format!("signup-mails/{key}"),
                save(subject, Some(&v["revision"])),
            )
            .await;
        assert_eq!(status, 200, "{v}");
        for step in ["test", "publish"] {
            let (status, v) = app
                .v_post(&chef, &format!("signup-mails/{key}/{step}"), json!({}))
                .await;
            assert_eq!(status, 200, "{step}: {v}");
        }
    };
    let first = format!("Erste Fassung {}", &unique("v")[..8]);
    let second = format!("Zweite Fassung {}", &unique("v")[..8]);
    publish(&first).await;
    publish(&second).await;

    // "Publish" keeps the previous own text, "back to default" the current one; nothing is lost.
    let (status, v) = app
        .v_post(&chef, &format!("signup-mails/{key}/reset"), json!({}))
        .await;
    assert_eq!(status, 200, "{v}");
    assert_eq!(v["state"], "default", "{v}");
    let versions = v["versions"].as_array().unwrap_or_else(|| panic!("{v}"));
    let subjects: Vec<&str> = versions
        .iter()
        .map(|x| x["subject"].as_str().unwrap())
        .collect();
    assert_eq!(subjects, [second.as_str(), first.as_str()], "{v}");
    assert!(
        versions[0]["text"]
            .as_str()
            .unwrap()
            .contains("Bitte klicken"),
        "{v}"
    );
    assert!(versions[0]["published_at"].is_string(), "{v}");

    // Restoring puts the version into the editor as a change; readers keep the default until test and publish.
    let id = versions[1]["id"].as_u64().unwrap();
    let (status, v) = app
        .v_post(
            &chef,
            &format!("signup-mails/{key}/restore"),
            json!({"version": id}),
        )
        .await;
    assert_eq!(status, 200, "{v}");
    assert_eq!(v["state"], "draft", "{v}");
    assert_eq!(v["draft"]["subject"], first, "{v}");
    assert_eq!(v["draft_tested"], false, "{v}");
    let (status, v) = app
        .v_post(
            &chef,
            &format!("signup-mails/{key}/restore"),
            json!({"version": 999_999_999u64}),
        )
        .await;
    assert_eq!(status, 409, "{v}");
    assert!(
        v["fehler"].as_str().unwrap().contains("gibt es nicht mehr"),
        "{v}"
    );

    // Two people on the same mail: the later save with the old state is refused with who changed it.
    let (_, seen) = app.v_get(&chef, &format!("signup-mails/{key}")).await;
    let other = app.verwalter(&["Verwaltung"]).await;
    let (status, v) = app
        .v_post(
            &other,
            &format!("signup-mails/{key}"),
            save("Von der Kollegin", Some(&seen["revision"])),
        )
        .await;
    assert_eq!(status, 200, "{v}");
    let (status, v) = app
        .v_post(
            &chef,
            &format!("signup-mails/{key}"),
            save("Meine Fassung", Some(&seen["revision"])),
        )
        .await;
    assert_eq!(status, 409, "{v}");
    assert_eq!(v["conflict"], true, "{v}");
    assert!(v["fehler"].as_str().unwrap().contains("inzwischen"), "{v}");
    // "Keep mine" saves without the check.
    let (status, v) = app
        .v_post(
            &chef,
            &format!("signup-mails/{key}"),
            save("Meine Fassung", None),
        )
        .await;
    assert_eq!(status, 200, "{v}");
    assert_eq!(v["draft"]["subject"], "Meine Fassung", "{v}");
}

#[tokio::test]
async fn signup_mails_say_when_the_imprint_is_missing_or_the_mail_is_switched_off() {
    let app = start().await;
    let chef = app.verwalter(&["Verwaltung"]).await;
    let key = newsletter_key(&app, &chef, "confirm").await;

    let (status, v) = app
        .v_post(
            &chef,
            "settings",
            json!({"impressum_url": "", "datenschutz_url": ""}),
        )
        .await;
    assert_eq!(status, 200, "{v}");
    let (_, v) = app.v_get(&chef, &format!("signup-mails/{key}")).await;
    assert_eq!(
        v["missing_legal"],
        json!(["Impressum", "Datenschutzerklärung"]),
        "{v}"
    );
    assert_eq!(v["sent"], true, "{v}");

    let (status, v) = app
        .v_post(
            &chef,
            "settings",
            json!({"impressum_url": "https://praxis.example.test/impressum", "datenschutz_url": ""}),
        )
        .await;
    assert_eq!(status, 200, "{v}");
    let mut mcp = app.mcp(&[]);
    let mut args = json!({"bestaetigungsmail": false});
    let (err, text, confirmation) = mcp.werkzeug("newsletter_aendern", args.clone());
    assert!(!err && confirmation["changed"] == false, "{text}");
    args["confirmation_code"] = confirmation["confirmation_code"].clone();
    let (err, text, _) = mcp.werkzeug("newsletter_aendern", args);
    assert!(!err, "{text}");
    let (_, v) = app.v_get(&chef, &format!("signup-mails/{key}")).await;
    assert_eq!(v["missing_legal"], json!(["Datenschutzerklärung"]), "{v}");
    assert_eq!(v["sent"], false, "{v}");
    let (_, list) = app.v_get(&chef, "signup-mails").await;
    assert!(
        list["mails"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|m| m["kind"] == "confirm" || m["kind"] == "welcome")
            .all(|m| m["sent"] == false),
        "the welcome mail does not go out either: {list}"
    );
    // System mail and pages are not affected by the switch.
    assert!(
        list["mails"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|m| m["kind"] != "confirm" && m["kind"] != "welcome")
            .all(|m| m["sent"] == true),
        "{list}"
    );
    let (err, text, _) = mcp.werkzeug("signup_mail_read", json!({"kind": "confirm"}));
    assert!(!err, "{text}");
    assert!(text.contains("geht gerade nicht raus"), "{text}");
    assert!(text.contains("Im Fuß fehlt Datenschutzerklärung"), "{text}");

    // The switch in the settings leads to the text of this mail.
    let (status, v) = app.v_get(&chef, "settings").await;
    assert_eq!(status, 200, "{v}");
    assert_eq!(v["confirm_mail"], key, "{v}");
}

#[tokio::test]
async fn signup_mails_contact_details_are_saved_in_settings_and_by_the_assistant() {
    let app = start().await;
    let chef = app.verwalter(&["Verwaltung"]).await;
    let public = || async {
        app.get("/api/settings")
            .await
            .json::<serde_json::Value>()
            .await
            .unwrap()
    };
    assert!(
        public().await.get("contact").is_none(),
        "nothing entered yet"
    );

    let (status, v) = app
        .v_post(
            &chef,
            "settings",
            json!({"contact_name": "  Beispielpraxis am Markt ", "contact_street": "Musterweg 1",
                   "contact_city": "12345 Musterstadt", "contact_phone": "+49 30 1234567",
                   "contact_email": " Praxis@Example.test ", "contact_website": "https://praxis.example.test"}),
        )
        .await;
    assert_eq!(status, 200, "{v}");
    let (_, v) = app.v_get(&chef, "settings").await;
    assert_eq!(
        v["eigene"]["contact_name"], "Beispielpraxis am Markt",
        "{v}"
    );
    assert_eq!(v["kunde"]["contact"]["phone"], "+49 30 1234567", "{v}");
    let contact = public().await["contact"].clone();
    assert_eq!(contact["street"], "Musterweg 1", "{contact}");
    assert_eq!(contact["email"], "Praxis@example.test", "{contact}");

    for (field, value, named) in [
        ("contact_email", "praxis", "E-Mail:"),
        ("contact_website", "javascript:alert(1)", "Website:"),
        ("contact_phone", "+49\n30", "Telefon"),
        ("contact_phone", "no number", "Telefon"),
        ("contact_street", "a\nb", "Straße"),
    ] {
        let (status, v) = app.v_post(&chef, "settings", json!({field: value})).await;
        assert_eq!(status, 422, "{field} {value}: {v}");
        assert!(v["fehler"].as_str().unwrap().starts_with(named), "{v}");
    }
    assert_eq!(public().await["contact"]["street"], "Musterweg 1");

    // The assistant sees and changes the same fields.
    let mut mcp = app.mcp(&[]);
    let (err, text, data) = mcp.werkzeug("newsletter_settings", json!({}));
    assert!(!err, "{text}");
    assert_eq!(data["contact_city"], "12345 Musterstadt", "{data}");
    let (err, text, _) = mcp.werkzeug(
        "newsletter_settings_save",
        json!({"contact_phone": "", "contact_city": "54321 Beispielstadt"}),
    );
    assert!(!err, "{text}");
    let contact = public().await["contact"].clone();
    assert!(contact.get("phone").is_none(), "{contact}");
    assert_eq!(contact["city"], "54321 Beispielstadt", "{contact}");
}

/// A small PNG as base64 upload; returns the medium's id.
async fn upload_logo(app: &App, chef: &Verwalter) -> u64 {
    use base64::Engine;
    let mut png = std::io::Cursor::new(Vec::new());
    image::RgbaImage::from_pixel(160, 64, image::Rgba([0, 84, 163, 255]))
        .write_to(&mut png, image::ImageFormat::Png)
        .unwrap();
    let data = base64::engine::general_purpose::STANDARD.encode(png.into_inner());
    let (status, v) = app
        .v_post(
            chef,
            "media",
            json!({"filename": "logo.png", "data": data, "alt_text": "Logo Beispielpraxis"}),
        )
        .await;
    assert_eq!(status, 200, "{v}");
    v["medium"]["id"]
        .as_u64()
        .or_else(|| v["id"].as_u64())
        .unwrap_or_else(|| panic!("{v}"))
}

#[tokio::test]
async fn signup_mails_logo_is_chosen_from_media_and_counts_as_a_use() {
    let app = start().await;
    let chef = app.verwalter(&["Verwaltung"]).await;
    let id = upload_logo(&app, &chef).await;

    let (status, v) = app
        .v_post(&chef, "settings", json!({"logo_media_id": "999999"}))
        .await;
    assert!(status == 409 || status == 422, "{status} {v}");

    let (status, v) = app
        .v_post(&chef, "settings", json!({"logo_media_id": id.to_string()}))
        .await;
    assert_eq!(status, 200, "{v}");
    let (_, v) = app.v_get(&chef, "settings").await;
    assert_eq!(v["eigene"]["logo_media_id"], id, "{v}");
    assert_eq!(v["logo_choices"][0]["id"], id, "{v}");

    // Deleting the logo from "Medien" asks first and says why.
    let (_, detail) = app.v_get(&chef, &format!("media/{id}")).await;
    assert_eq!(detail["logo"], true, "{detail}");
    let (status, v) = app
        .v_post(&chef, &format!("media/{id}/delete"), json!({}))
        .await;
    assert_eq!(status, 409, "{v}");
    assert_eq!(v["confirm_needed"], true, "{v}");

    let mut mcp = app.mcp(&[]);
    let (err, text, data) = mcp.werkzeug("newsletter_settings", json!({}));
    assert!(!err, "{text}");
    assert_eq!(data["logo_media_id"], id, "{data}");
    let (err, text, _) = mcp.werkzeug("newsletter_settings_save", json!({"logo_media_id": ""}));
    assert!(!err, "{text}");
    let (_, v) = app.v_get(&chef, "settings").await;
    assert!(v["eigene"]["logo_media_id"].is_null(), "{v}");
}

async fn received(app: &App, id: &str) -> serde_json::Value {
    app.http
        .get(format!("{}/api/v1/message/{id}", app.mailpit))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap()
}

/// The frame every system mail shares: logo flush at the top, half a logo width from the left, contact details,
/// legal links, no rule line.
fn assert_frame(mail: &serde_json::Value, what: &str) {
    let html = mail["HTML"].as_str().unwrap();
    let text = mail["Text"].as_str().unwrap();
    assert!(!html.contains("<hr"), "{what}: {html}");
    // The 160×64 logo is shown at 160×64: 80 px from the left, nothing above it.
    assert!(html.contains("padding:0 0 0 80px"), "{what}: {html}");
    assert!(
        html.contains("width=\"160\" height=\"64\""),
        "{what}: {html}"
    );
    assert!(html.contains("src=\"cid:media-"), "{what}: {html}");
    assert_eq!(
        mail["Inline"].as_array().map(Vec::len),
        Some(1),
        "{what}: {mail}"
    );
    assert!(html.contains("<h1"), "{what}: {html}");
    // Text, button and footer are inset like on the reader pages: 48 px, on a phone 24 px.
    for part in [
        "padding:32px 48px 8px",
        "padding:8px 48px 20px",
        "@media (max-width:480px){.nl-text,.nl-footer{padding-left:24px!important;padding-right:24px!important}}",
    ] {
        assert!(html.contains(part), "{what} {part}: {html}");
    }
    assert!(!text.contains("von Beispielpraxis"), "{what}: {text}");
    assert!(!text.contains("bei Beispielpraxis"), "{what}: {text}");
    for part in [
        "Beispielpraxis am Markt",
        "Musterweg 1",
        "12345 Musterstadt",
        "href=\"tel:+49301234567\"",
        "href=\"mailto:praxis@example.test\"",
        "https://praxis.example.test/impressum",
    ] {
        assert!(html.contains(part), "{what} {part}: {html}");
    }
    for part in [
        "Musterweg 1",
        "Telefon: +49 30 1234567",
        "E-Mail: praxis@example.test",
    ] {
        assert!(text.contains(part), "{what} {part}: {text}");
    }
}

#[tokio::test]
async fn signup_mails_system_mails_share_logo_frame_and_contact_footer() {
    let app = start().await;
    let chef = app.verwalter(&["Verwaltung"]).await;
    let id = upload_logo(&app, &chef).await;
    let (status, v) = app
        .v_post(
            &chef,
            "settings",
            json!({"logo_media_id": id.to_string(), "contact_name": "Beispielpraxis am Markt",
                   "contact_street": "Musterweg 1", "contact_city": "12345 Musterstadt",
                   "contact_phone": "+49 30 1234567", "contact_email": "praxis@example.test",
                   "impressum_url": "https://praxis.example.test/impressum"}),
        )
        .await;
    assert_eq!(status, 200, "{v}");
    let reader = unique("frame");

    let link_url = app.signup_link(&reader).await;
    let confirm_id = app.mail_id(&reader, "Bitte bestätigen Sie").await;
    let confirm_mail = received(&app, &confirm_id).await;
    assert_frame(&confirm_mail, "confirm");
    let html = confirm_mail["HTML"].as_str().unwrap();
    assert!(html.contains("Fast geschafft!"), "{html}");
    assert!(html.contains("Falls der Knopf nicht geht"), "{html}");
    assert!(html.contains("von der Beispielpraxis"), "{html}");
    let text = confirm_mail["Text"].as_str().unwrap();
    assert!(
        text.contains("Nicht angemeldet? Dann tun Sie einfach nichts."),
        "{text}"
    );

    let r = app
        .post_json("/api/confirm", json!({"token": token(&link_url)}))
        .await;
    assert_eq!(r.status(), 200);
    let welcome = app.mail_id(&reader, "Willkommen").await;
    assert_frame(&received(&app, &welcome).await, "welcome");

    let r = app
        .post_json("/api/unsubscribe-link", json!({"email": reader}))
        .await;
    assert_eq!(r.status(), 200);
    let unsubscribe = app.mail_id(&reader, "Vom Newsletter abmelden").await;
    let unsubscribe = received(&app, &unsubscribe).await;
    assert_frame(&unsubscribe, "unsubscribe link");
    assert!(
        unsubscribe["HTML"]
            .as_str()
            .unwrap()
            .contains("Abmelden</a>")
    );

    // "Already subscribed": its test mail is the same frame and wording.
    let key = newsletter_key(&app, &chef, "already_subscribed").await;
    let (status, v) = app
        .v_post(&chef, &format!("signup-mails/{key}/test"), json!({}))
        .await;
    assert_eq!(status, 200, "{v}");
    let test = app
        .mail_id(&chef.email, "[Test] Sie sind bereits angemeldet")
        .await;
    let test = received(&app, &test).await;
    assert_frame(&test, "already subscribed");

    // The pages get the logo and the contact details.
    let public: serde_json::Value = app.get("/api/settings").await.json().await.unwrap();
    assert!(
        public["logo"]["src"]
            .as_str()
            .unwrap()
            .starts_with("/media/"),
        "{public}"
    );
    assert_eq!(public["logo"]["width"], 160, "{public}");
    assert_eq!(public["logo"]["alt"], "Logo Beispielpraxis", "{public}");
    assert_eq!(
        public["contact"]["name"], "Beispielpraxis am Markt",
        "{public}"
    );
    // The preview in the editor shows the embedded logo by its link.
    let key = newsletter_key(&app, &chef, "confirm").await;
    let (_, detail) = app.v_get(&chef, &format!("signup-mails/{key}")).await;
    let (status, v) = app
        .v_post(
            &chef,
            &format!("signup-mails/{key}/preview"),
            detail["current"].clone(),
        )
        .await;
    assert_eq!(status, 200, "{v}");
    let shown = app
        .http
        .get(format!("{}{}", app.base, v["url"].as_str().unwrap()))
        .header("cookie", format!("nl_verwaltung={}", chef.token))
        .send()
        .await
        .unwrap()
        .text()
        .await
        .unwrap();
    assert!(!shown.contains("cid:media-"), "{shown}");
}

/// Card E81257AE, the whole way with program, database and mail server: a subscriber who enters the signup page or a
/// form without tag again gets "Sie sind bereits angemeldet" once a day, and none while the switch is off.
#[tokio::test]
async fn signup_mails_known_subscriber_without_a_tag_gets_the_info_mail_unless_switched_off() {
    // Every request comes from a reader of its own, so the limit of requests per address stays out of the way.
    let app = start_with(None, None, &[("NEWSLETTER_TRUSTED_PROXIES", "127.0.0.1")]).await;
    let readers = std::sync::atomic::AtomicU8::new(1);
    let post = |path: String, body: Value| {
        let n = readers.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let request = app
            .http
            .post(format!("{}{path}", app.base))
            .header("x-forwarded-for", format!("198.51.100.{n}"))
            .json(&body);
        async move {
            let r = request.send().await.unwrap();
            assert_eq!(r.status(), 200);
            r.json::<Value>().await.unwrap()
        }
    };
    let chef = app.verwalter(&["Verwaltung"]).await;
    let email = unique("known");
    app.subscribe(&email).await;
    let answer = |email: String| {
        post(
            "/api/subscribe".into(),
            json!({"email": email, "einwilligung": true}),
        )
    };
    let new_day = || async {
        sqlx::query("DELETE FROM notify_log")
            .execute(app.store.pool())
            .await
            .unwrap();
    };

    let before = app.mails_an(&email).await.len();
    assert_eq!(answer(email.clone()).await, answer(unique("new")).await);
    let id = app.mail_id(&email, "Sie sind bereits angemeldet").await;
    let text = app.mail_text(&id).await;
    assert!(text.contains("Sie sind bereits angemeldet"), "{text}");
    assert!(!text.contains("/confirm?token="), "{text}");

    // The same from a form without tag, a day later.
    let (status, way) = app.v_post(&chef, "ways", json!({"name": "Footer"})).await;
    assert_eq!(status, 200, "{way}");
    sqlx::query("UPDATE optin_ways SET published = 1")
        .execute(app.store.pool())
        .await
        .unwrap();
    let public_id: String = sqlx::query_scalar("SELECT public_id FROM optin_ways LIMIT 1")
        .fetch_one(app.store.pool())
        .await
        .unwrap();
    let through_form = |email: String| {
        post(
            format!("/api/ways/{public_id}"),
            json!({"email": email, "consent": true}),
        )
    };
    new_day().await;
    assert_eq!(
        through_form(email.clone()).await,
        through_form(unique("new-form")).await
    );
    // Sent in the background: wait for the second info mail.
    for _ in 0..600 {
        if app.mails_an(&email).await.len() == before + 2 {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    assert_eq!(app.mails_an(&email).await.len(), before + 2);

    // Switched off in the administration: the same answer, no mail.
    let (status, v) = app
        .v_post(&chef, "settings", json!({"already_subscribed_mail": false}))
        .await;
    assert_eq!(status, 200, "{v}");
    let (_, settings) = app.v_get(&chef, "settings").await;
    assert_eq!(settings["kunde"]["already_subscribed_mail"], false);
    new_day().await;
    let other = unique("after");
    assert_eq!(answer(email.clone()).await, answer(other.clone()).await);
    through_form(email.clone()).await;
    // Once the mail to the other address is there, the outbox has passed this point.
    app.mail_id(&other, "Bitte bestätigen Sie").await;
    tokio::time::sleep(std::time::Duration::from_secs(1)).await;
    assert_eq!(app.mails_an(&email).await.len(), before + 2);
}

/// A mail with its personal link blanked: the confirmation link, or in a test mail the page "Das war eine
/// Test-Mail".
fn without_link(html: &str) -> String {
    let html = html.replace("/test-mail?token=", "/confirm?token=");
    let mut parts = html.split("/confirm?token=");
    let mut out = parts.next().unwrap_or_default().to_string();
    for p in parts {
        out.push_str("/confirm?token=");
        out.push_str(
            p.trim_start_matches(|c: char| c.is_ascii_alphanumeric() || "-_.".contains(c)),
        );
    }
    out
}

#[tokio::test]
async fn signup_mails_every_part_of_the_confirmation_mail_is_changed_and_goes_out_as_shown() {
    let app = start().await;
    let chef = app.verwalter(&["Verwaltung"]).await;
    let key = newsletter_key(&app, &chef, "confirm").await;
    let settings_logo = upload_logo(&app, &chef).await;
    app.ok_post(
        &chef,
        "settings",
        json!({"logo_media_id": settings_logo.to_string()}),
    )
    .await;

    // The editor opens the mail with the logo and every fixed line as blocks of their own.
    let (status, detail) = app.v_get(&chef, &format!("signup-mails/{key}")).await;
    assert_eq!(status, 200, "{detail}");
    let blocks = detail["current"]["blocks"].as_array().unwrap().clone();
    assert_eq!(blocks[0]["whole"], true, "{detail}");
    assert_eq!(blocks[1]["type"], "logo", "{detail}");
    let parts: Vec<&str> = blocks.iter().filter_map(|b| b["part"].as_str()).collect();
    assert_eq!(
        parts,
        ["link_fallback", "reason", "contact", "legal"],
        "{detail}"
    );
    let reason = detail["footer_defaults"]["reason"].as_str().unwrap();
    assert!(reason.starts_with("Sie erhalten diese E-Mail"), "{detail}");

    // One's own text version does not excuse a mail whose HTML has lost the confirmation link (assistant).
    let without_button: Vec<&Value> = blocks.iter().filter(|b| b["type"] != "button").collect();
    let mut mcp = app.mcp(&[]);
    let (err, text, _) = mcp.werkzeug(
        "signup_mail_save",
        json!({"kind": "confirm", "subject": "Ohne Knopf", "text": "{{confirm_link}}", "blocks": without_button}),
    );
    assert!(err && text.contains("fehlt in der Mail"), "{text}");

    // "Text ändern" types in the body; logo and fixed lines stay where they are.
    let (status, opened) = app
        .v_post(&chef, "campaigns/text-edit", json!({"blocks": blocks}))
        .await;
    assert_eq!(status, 200, "{opened}");
    let typed = format!("{} Bis gleich.", opened["texts"][1].as_str().unwrap());
    let (status, applied) = app
        .v_post(
            &chef,
            "campaigns/text-edit/apply",
            json!({"blocks": blocks, "text": "", "texts": [{"index": 1, "value": typed}]}),
        )
        .await;
    assert_eq!(status, 200, "{applied}");
    let after = applied["blocks"].as_array().unwrap();
    assert_eq!(after.len(), blocks.len(), "{applied}");
    assert_eq!(after[1]["type"], "logo", "{applied}");
    assert!(
        applied["blocks"].to_string().contains("Bis gleich."),
        "{applied}"
    );

    // Own image as logo, moved below the salutation; the reason rewritten; the contact line removed.
    let other = upload_logo(&app, &chef).await;
    let mut changed = blocks.clone();
    let mut logo = changed.remove(1);
    logo["media"] = json!(other);
    logo["width"] = json!(120);
    logo["align"] = json!("center");
    changed.insert(2, logo);
    for b in &mut changed {
        if b["part"] == "reason" {
            b["text"] = json!("Diese Zeile haben wir selbst geschrieben.");
        }
    }
    changed.retain(|b| b["part"] != "contact");
    let subject = format!("Alles neu {}", &unique("s")[..8]);

    // The canvas of the editor shows the lines from the settings.
    let (status, canvas) = app
        .v_post(
            &chef,
            "mail-blocks/render",
            json!({"blocks": blocks, "mail": key}),
        )
        .await;
    assert_eq!(status, 200, "{canvas}");
    assert_eq!(canvas["error"], Value::Null, "{canvas}");
    assert!(
        canvas["parts"]
            .to_string()
            .contains("Sie erhalten diese E-Mail"),
        "{canvas}"
    );

    let (status, v) = app
        .v_post(
            &chef,
            &format!("signup-mails/{key}"),
            json!({"subject": subject, "text": "", "blocks": changed}),
        )
        .await;
    assert_eq!(status, 200, "{v}");
    let shown = v["preview"]["html"].as_str().unwrap().to_string();
    assert!(
        shown.contains("Diese Zeile haben wir selbst geschrieben."),
        "{shown}"
    );
    assert!(!shown.contains("Sie erhalten diese E-Mail"), "{shown}");
    app.ok_post(&chef, &format!("signup-mails/{key}/test"), json!({}))
        .await;
    let id = app.mail_id(&chef.email, &format!("[Test] {subject}")).await;
    let test = app.mail_html(&id).await;
    assert!(
        test.contains("Diese Zeile haben wir selbst geschrieben."),
        "{test}"
    );
    assert!(test.contains("width=\"120\""), "{test}");
    assert!(!test.contains("Sie erhalten diese E-Mail"), "{test}");
    app.ok_post(&chef, &format!("signup-mails/{key}/publish"), json!({}))
        .await;

    // The next signup gets exactly the mail that was tested, apart from its own link.
    let reader = unique("parts");
    app.post_json(
        "/api/subscribe",
        json!({"email": reader, "einwilligung": true}),
    )
    .await;
    let id = app.mail_id(&reader, &subject).await;
    let sent = app.mail_html(&id).await;
    assert_eq!(without_link(&sent), without_link(&test));
    assert!(
        sent.contains("Diese Zeile haben wir selbst geschrieben."),
        "{sent}"
    );
    let text = app.mail_text(&id).await.replace("\r\n", "\n");
    assert!(
        text.contains("\n-- \nDiese Zeile haben wir selbst geschrieben."),
        "{text}"
    );
    assert!(text.contains("/confirm?token="), "{text}");
}

/// Card EC0B2887: a logo at the top stays flush at the upper edge whatever is changed about it; the alignment only
/// moves it sideways, half its width from the edge on the left and on the right.
#[tokio::test]
async fn signup_mails_logo_at_the_top_stays_in_the_bleed_with_every_setting() {
    let app = start().await;
    let chef = app.verwalter(&["Verwaltung"]).await;
    let key = newsletter_key(&app, &chef, "confirm").await;
    let logo = upload_logo(&app, &chef).await;
    app.ok_post(
        &chef,
        "settings",
        json!({"logo_media_id": logo.to_string()}),
    )
    .await;
    let own = upload_logo(&app, &chef).await;
    let (_, detail) = app.v_get(&chef, &format!("signup-mails/{key}")).await;
    let untouched = detail["current"]["blocks"].clone();
    let shown = async |blocks: &Value| {
        let mut current = detail["current"].clone();
        current["blocks"] = blocks.clone();
        current["html"] = Value::Null;
        let v = app
            .ok_post(&chef, &format!("signup-mails/{key}/preview"), current)
            .await;
        app.http
            .get(format!("{}{}", app.base, v["url"].as_str().unwrap()))
            .header("cookie", format!("nl_verwaltung={}", chef.token))
            .send()
            .await
            .unwrap()
            .text()
            .await
            .unwrap()
    };
    // Everything between the card's start and its words: the logo's row, if it stands in the bleed.
    let row = |html: &str| {
        let words = html.find("<tr><td class=\"nl-text\"").unwrap();
        let card = html[..words].rfind("border-radius:8px\">").unwrap();
        html[card + "border-radius:8px\">".len()..words].to_string()
    };
    let before = shown(&untouched).await;
    for align in [None, Some("left"), Some("center"), Some("right")] {
        for width in [None, Some(72)] {
            for media in [None, Some(own)] {
                for link in [None, Some("https://praxis.example.test/")] {
                    let mut blocks = untouched.clone();
                    let b = &mut blocks[1];
                    assert_eq!(b["type"], "logo");
                    if let Some(v) = align {
                        b["align"] = json!(v);
                    }
                    if let Some(v) = width {
                        b["width"] = json!(v);
                    }
                    if let Some(v) = media {
                        b["media"] = json!(v);
                    }
                    if let Some(v) = link {
                        b["link"] = json!(v);
                    }
                    let what = format!("{align:?} {width:?} {media:?} {link:?}");
                    let row = row(&shown(&blocks).await);
                    let w = width.unwrap_or(160);
                    let start = match align {
                        Some("center") => "<tr><td align=\"center\" style=\"padding:0;".to_string(),
                        // On a phone "Rechts" moves closer to the edge (class), else it lands left of "Links".
                        Some("right") => format!(
                            "<tr><td class=\"nl-logo-right\" align=\"right\" style=\"padding:0 {}px 0 0;",
                            w / 2
                        ),
                        _ => format!("<tr><td style=\"padding:0 0 0 {}px;", w / 2),
                    };
                    assert!(row.starts_with(&start), "{what}: {row}");
                    assert!(row.contains(&format!("width=\"{w}\"")), "{what}: {row}");
                    assert_eq!(row.contains("<a href="), link.is_some(), "{what}: {row}");
                }
            }
        }
    }
    // Any width one may choose stays inside the card: never wider than it, the inset only as far as there is room,
    // and on a phone the picture shrinks with the screen.
    // "Rechts" keeps at most a quarter of the free room, so that it stands right of "Mittig" also with a large logo.
    for (w, left_inset, right_inset) in [
        (181, 90, 90),
        (300, 150, 75),
        (400, 200, 50),
        (500, 100, 25),
        (600, 0, 0),
    ] {
        for align in ["left", "center", "right"] {
            let mut blocks = untouched.clone();
            blocks[1]["width"] = json!(w);
            blocks[1]["align"] = json!(align);
            let html = shown(&blocks).await;
            let row = row(&html);
            let padding = match align {
                "left" => format!("padding:0 0 0 {left_inset}px;"),
                "right" => format!("padding:0 {right_inset}px 0 0;"),
                _ => "padding:0;".to_string(),
            };
            assert!(row.contains("class=\"nl-logo-wide\""), "{w} {align}: {row}");
            assert!(row.contains(&padding), "{w} {align}: {row}");
            assert!(
                row.contains(&format!("width=\"{w}\"")),
                "{w} {align}: {row}"
            );
            assert!(
                html.contains(&format!("width:100%!important;max-width:{w}px")),
                "{w} {align}: {html}"
            );
        }
    }
    // An untouched mail carries none of the phone rules.
    assert!(!before.contains("nl-logo-right") && !before.contains("nl-logo-wide"));
    // "Links" is where an untouched logo stands.
    let mut left = untouched.clone();
    left[1]["align"] = json!("left");
    assert_eq!(shown(&left).await, before);
}

/// The rewritten reason line; it keeps the mail's own link where there is one.
fn own_reason(link: Option<&str>) -> String {
    match link {
        Some(code) => format!("Diese Zeile haben wir selbst geschrieben. [Hier abmelden]({code})"),
        None => "Diese Zeile haben wir selbst geschrieben.".into(),
    }
}

/// Card 7B2A7130: welcome mail, new unsubscribe link and "already subscribed" are edited like the confirmation
/// mail: logo, footer and every fixed line.
#[tokio::test]
async fn signup_mails_every_part_of_the_other_mails_is_changed_and_goes_out_as_shown() {
    let app = start().await;
    let chef = app.verwalter(&["Verwaltung"]).await;
    let mut mcp = app.mcp(&[]);
    let settings_logo = upload_logo(&app, &chef).await;
    app.ok_post(
        &chef,
        "settings",
        json!({"logo_media_id": settings_logo.to_string()}),
    )
    .await;

    let other_logo = upload_logo(&app, &chef).await;
    // Kind and the link its footer brings. A mail for the entry of a tag is not sent any more.
    let mails = [
        ("welcome", Some("{{unsubscribe_link}}")),
        ("unsubscribe_link", None),
        ("already_subscribed", Some("{{unsubscribe_link}}")),
    ];
    let reader = unique("others");
    app.subscribe(&reader).await;
    for (kind, footer_link) in mails {
        let key = newsletter_key(&app, &chef, kind).await;
        let (status, detail) = app.v_get(&chef, &format!("signup-mails/{key}")).await;
        assert_eq!(status, 200, "{kind}: {detail}");
        let blocks = detail["current"]["blocks"].as_array().unwrap().clone();
        assert_eq!(blocks[0]["whole"], true, "{kind}: {detail}");
        assert_eq!(blocks[1]["type"], "logo", "{kind}: {detail}");
        for part in ["reason", "contact", "legal"] {
            assert!(
                blocks.iter().any(|b| b["part"] == part),
                "{kind} {part}: {detail}"
            );
        }
        if let Some(code) = footer_link {
            assert!(
                detail["footer_defaults"]["reason"]
                    .as_str()
                    .unwrap()
                    .contains(code),
                "{kind}: {detail}"
            );
        }
        // The lines of the editor's text version carry no test link that could end up in a sent mail.
        assert!(
            !detail["current"].to_string().contains("/test-mail"),
            "{kind}: {detail}"
        );

        // A missing link is named before anything is applied.
        let mut without = blocks.clone();
        match footer_link {
            Some(_) => without
                .iter_mut()
                .filter(|b| b["part"] == "reason")
                .for_each(|b| b["text"] = json!(own_reason(None))),
            None => without.retain(|b| b["type"] != "button"),
        }
        let (status, v) = app
            .v_post(
                &chef,
                &format!("signup-mails/{key}"),
                json!({"subject": "Ohne Link", "text": "", "blocks": without}),
            )
            .await;
        assert_eq!(status, 422, "{kind}: {v}");
        assert!(
            v["fehler"].as_str().unwrap().contains("Abmeldelink"),
            "{kind}: {v}"
        );

        // Own logo, own reason line, contact line removed.
        let mut changed = blocks.clone();
        changed[1]["media"] = json!(other_logo);
        changed[1]["width"] = json!(120);
        for b in &mut changed {
            if b["part"] == "reason" {
                b["text"] = json!(own_reason(footer_link));
            }
        }
        changed.retain(|b| b["part"] != "contact");
        let subject = format!("Neu {kind} {}", &unique("s")[..8]);
        let (status, v) = app
            .v_post(
                &chef,
                &format!("signup-mails/{key}"),
                json!({"subject": subject, "text": "", "blocks": changed}),
            )
            .await;
        assert_eq!(status, 200, "{kind}: {v}");
        let shown = v["preview"]["html"].as_str().unwrap().to_string();
        app.ok_post(&chef, &format!("signup-mails/{key}/test"), json!({}))
            .await;
        let id = app.mail_id(&chef.email, &format!("[Test] {subject}")).await;
        let test = app.mail_html(&id).await;
        let test_text = app.mail_text(&id).await;
        app.ok_post(&chef, &format!("signup-mails/{key}/publish"), json!({}))
            .await;

        // Set off the real mail.
        let to = match kind {
            "welcome" => {
                let to = unique("new-reader");
                confirm(&app, &to).await;
                to
            }
            "unsubscribe_link" => {
                let r = app
                    .post_json("/api/unsubscribe-link", json!({"email": reader}))
                    .await;
                assert_eq!(r.status(), 200);
                reader.clone()
            }
            _ => {
                let r = app
                    .post_json(
                        "/api/subscribe",
                        json!({"email": reader, "einwilligung": true}),
                    )
                    .await;
                assert_eq!(r.status(), 200);
                reader.clone()
            }
        };
        let id = app.mail_id(&to, &subject).await;
        let sent = app.mail_html(&id).await;
        let text = app.mail_text(&id).await;
        for (what, html, words) in [
            ("preview", &shown, None),
            ("test", &test, Some(&test_text)),
            ("sent", &sent, Some(&text)),
        ] {
            assert!(
                html.contains("Diese Zeile haben wir selbst geschrieben."),
                "{kind} {what}: {html}"
            );
            assert!(
                !html.contains("Sie erhalten diese E-Mail"),
                "{kind} {what}: {html}"
            );
            assert!(html.contains("width=\"120\""), "{kind} {what}: {html}");
            assert!(!html.contains("{{"), "{kind} {what}: {html}");
            if let Some(words) = words {
                assert!(
                    words.contains("Diese Zeile haben wir selbst geschrieben."),
                    "{kind} {what}: {words}"
                );
                assert!(
                    !words.contains("Sie erhalten diese E-Mail"),
                    "{kind} {what}: {words}"
                );
                assert!(!words.contains("{{"), "{kind} {what}: {words}");
            }
        }
        // The link in the real mail is the person's own, not the one of the test mail.
        assert!(!sent.contains("/test-mail"), "{kind}: {sent}");
        assert!(!text.contains("/test-mail"), "{kind}: {text}");
        assert!(sent.contains("/unsubscribe?token="), "{kind}: {sent}");
        assert!(text.contains("/unsubscribe?token="), "{kind}: {text}");

        // The assistant sees and changes the same blocks.
        let (err, text, mail) = mcp.werkzeug("signup_mail_read", json!({"kind": kind}));
        assert!(!err, "{text}");
        assert_eq!(mail["current"]["blocks"][1]["type"], "logo", "{mail}");
        let mut again = mail["current"]["blocks"].as_array().unwrap().clone();
        again.retain(|b| b["part"] != "legal");
        let (err, text, mail) = mcp.werkzeug(
            "signup_mail_save",
            json!({"kind": kind, "subject": subject, "blocks": again}),
        );
        assert!(!err, "{kind}: {text}");
        assert_eq!(mail["state"], "draft", "{mail}");
    }
}

/// Card EC0B2887: saved alignment and width give the same logo cell in the preview, in "Text ändern", in the test mail
/// and in the mail the next reader gets. ("Gestalten" is measured against the preview in e2e/signup-mails.mjs.)
#[tokio::test]
async fn signup_mails_logo_cell_is_the_same_everywhere_after_saving() {
    let app = start().await;
    let chef = app.verwalter(&["Verwaltung"]).await;
    let key = newsletter_key(&app, &chef, "confirm").await;
    let logo = upload_logo(&app, &chef).await;
    app.ok_post(
        &chef,
        "settings",
        json!({"logo_media_id": logo.to_string()}),
    )
    .await;
    // The cell around the first picture, without where the picture is loaded from.
    let cell = |html: &str| {
        let html = html.replace("\r\n", "").replace('\n', "");
        let img = html.find("<img ").unwrap();
        let start = html[..img].rfind("<td").unwrap();
        let end = img + html[img..].find('>').unwrap();
        let mut out = html[start..=end].to_string();
        let src = out.find("src=\"").unwrap();
        let close = src + 5 + out[src + 5..].find('"').unwrap();
        out.replace_range(src..=close, "");
        out
    };
    for (align, width) in [
        ("left", 160_u64),
        ("center", 300),
        ("right", 160),
        ("right", 300),
        ("right", 600),
    ] {
        let what = format!("{align} {width}");
        let (_, detail) = app.v_get(&chef, &format!("signup-mails/{key}")).await;
        let mut blocks = detail["current"]["blocks"].clone();
        blocks[1]["align"] = json!(align);
        blocks[1]["width"] = json!(width);
        let subject = unique("logo");
        let mut current = detail["current"].clone();
        current["subject"] = json!(subject);
        current["blocks"] = blocks;
        current["html"] = Value::Null;
        current["text_manual"] = json!(false);
        current["revision"] = detail["revision"].clone();
        let saved = app
            .ok_post(&chef, &format!("signup-mails/{key}"), current)
            .await;
        let preview = cell(saved["preview"]["html"].as_str().unwrap());

        // Loaded again, the settings are still there (the usual value is not written out).
        let (_, reloaded) = app.v_get(&chef, &format!("signup-mails/{key}")).await;
        let stored = &reloaded["draft"]["blocks"];
        let logo = &stored[1];
        assert_eq!(
            logo["align"].as_str().unwrap_or("left"),
            align,
            "{what}: {logo}"
        );
        assert_eq!(
            logo["width"].as_u64().unwrap_or(160),
            width,
            "{what}: {logo}"
        );

        let opened = app
            .ok_post(
                &chef,
                "campaigns/text-edit",
                json!({"blocks": stored, "mail": key}),
            )
            .await;
        let edit = app
            .http
            .get(format!("{}{}", app.base, opened["url"].as_str().unwrap()))
            .header("cookie", format!("nl_verwaltung={}", chef.token))
            .send()
            .await
            .unwrap()
            .text()
            .await
            .unwrap();
        assert_eq!(cell(&edit), preview, "{what}: \"Text ändern\"");

        app.ok_post(&chef, &format!("signup-mails/{key}/test"), json!({}))
            .await;
        let id = app.mail_id(&chef.email, &format!("[Test] {subject}")).await;
        assert_eq!(
            cell(&app.mail_html(&id).await),
            preview,
            "{what}: test mail"
        );

        app.ok_post(&chef, &format!("signup-mails/{key}/publish"), json!({}))
            .await;
        let reader = unique("logo");
        app.post_json(
            "/api/subscribe",
            json!({"email": reader, "einwilligung": true}),
        )
        .await;
        let id = app.mail_id(&reader, &subject).await;
        assert_eq!(
            cell(&app.mail_html(&id).await),
            preview,
            "{what}: sent mail"
        );
    }
}

/// With several newsletters the mail lists one button per subscription. Label and help line are still those of the
/// blocks, and preview and test mail show the same as the sent mail (card 7B2A7130).
#[tokio::test]
async fn signup_mails_edited_unsubscribe_button_stands_once_per_newsletter() {
    let app = start().await;
    let chef = app.verwalter(&["Verwaltung"]).await;
    let second = sqlx::query(
        "INSERT INTO newsletters (mandant_id, kennung, name) VALUES (1, 'kurse', 'Kurse')",
    )
    .execute(app.store.pool())
    .await
    .unwrap()
    .last_insert_id();
    let reader = unique("several");
    confirm(&app, &reader).await;
    sqlx::query(
        "INSERT INTO abos (contact_id, newsletter_id, status, unsubscribe_token) \
         SELECT id, ?, 'subscribed', ? FROM contacts WHERE email = ?",
    )
    .bind(second)
    .bind("k".repeat(43))
    .bind(&reader)
    .execute(app.store.pool())
    .await
    .unwrap();

    let key = newsletter_key(&app, &chef, "unsubscribe_link").await;
    let (status, detail) = app.v_get(&chef, &format!("signup-mails/{key}")).await;
    assert_eq!(status, 200, "{detail}");
    assert_eq!(detail["several_newsletters"], true, "{detail}");
    let mut blocks = detail["current"]["blocks"].as_array().unwrap().clone();
    let at = blocks
        .iter()
        .position(|b| b["type"] == "button")
        .unwrap_or_else(|| panic!("no button to change: {detail}"));
    assert!(
        blocks[at]["label"]
            .as_str()
            .unwrap()
            .contains("{{newsletter}}"),
        "{detail}"
    );
    assert_eq!(blocks[at + 1]["part"], "link_fallback", "{detail}");
    blocks[at]["label"] = json!("Raus aus {{newsletter}}");
    blocks[at + 1]["text"] = json!("Oder hier: {{unsubscribe_link}}");
    let subject = format!("Mehrere {}", &unique("s")[..8]);
    let (status, v) = app
        .v_post(
            &chef,
            &format!("signup-mails/{key}"),
            json!({"subject": subject, "text": "", "blocks": blocks}),
        )
        .await;
    assert_eq!(status, 200, "{v}");
    let shown = v["preview"]["html"].as_str().unwrap().to_string();
    app.ok_post(&chef, &format!("signup-mails/{key}/test"), json!({}))
        .await;
    let id = app.mail_id(&chef.email, &format!("[Test] {subject}")).await;
    let test = app.mail_html(&id).await;
    let test_text = app.mail_text(&id).await;
    app.ok_post(&chef, &format!("signup-mails/{key}/publish"), json!({}))
        .await;
    let r = app
        .post_json("/api/unsubscribe-link", json!({"email": reader}))
        .await;
    assert_eq!(r.status(), 200);
    let id = app.mail_id(&reader, &subject).await;
    let sent = app.mail_html(&id).await;
    let text = app.mail_text(&id).await;

    for (what, html) in [("preview", &shown), ("test", &test), ("sent", &sent)] {
        assert_eq!(html.matches("Raus aus ").count(), 2, "{what}: {html}");
        assert!(html.contains("Raus aus Kurse</a>"), "{what}: {html}");
        assert_eq!(html.matches("Oder hier: ").count(), 2, "{what}: {html}");
        assert!(
            !html.contains("Falls der Knopf nicht geht") && !html.contains("{{"),
            "{what}: {html}"
        );
    }
    for (what, text) in [("test", &test_text), ("sent", &text)] {
        assert_eq!(text.matches("Raus aus ").count(), 2, "{what}: {text}");
        assert!(text.contains("Raus aus Kurse:"), "{what}: {text}");
    }
    assert!(sent.contains(&"k".repeat(43)), "{sent}");
}

/// One request gives one mail for all newsletters, sent in the version of the first one. So only that one is offered
/// and can be changed, and it reaches a reader of the second newsletter only (card 7B2A7130).
#[tokio::test]
async fn signup_mails_unsubscribe_link_is_offered_once_for_all_newsletters() {
    let app = start().await;
    let chef = app.verwalter(&["Verwaltung"]).await;
    let first_key = newsletter_key(&app, &chef, "unsubscribe_link").await;
    let second = sqlx::query(
        "INSERT INTO newsletters (mandant_id, kennung, name) VALUES (1, 'kurse', 'Kurse')",
    )
    .execute(app.store.pool())
    .await
    .unwrap()
    .last_insert_id();
    let second_key = format!("newsletter-{second}-unsubscribe_link");

    let (status, list) = app.v_get(&chef, "signup-mails").await;
    assert_eq!(status, 200, "{list}");
    let keys: Vec<&str> = list["mails"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|m| m["kind"] == "unsubscribe_link")
        .map(|m| m["key"].as_str().unwrap())
        .collect();
    assert_eq!(keys, [first_key.as_str()], "{list}");
    let (status, v) = app
        .v_get(&chef, &format!("signup-mails/{second_key}"))
        .await;
    assert_eq!(status, 409, "{v}");
    let (status, v) = app
        .v_post(
            &chef,
            &format!("signup-mails/{second_key}"),
            json!({"subject": "Nie verschickt", "text": "{{unsubscribe_link}}"}),
        )
        .await;
    assert_eq!(status, 409, "{v}");
    assert!(v.to_string().contains("alle Newsletter"), "{v}");

    let reader = unique("second-only");
    confirm(&app, &reader).await;
    sqlx::query(
        "UPDATE abos a JOIN contacts c ON c.id = a.contact_id SET a.newsletter_id = ?, a.unsubscribe_token = ? \
         WHERE c.email = ?",
    )
    .bind(second)
    .bind("k".repeat(43))
    .bind(&reader)
    .execute(app.store.pool())
    .await
    .unwrap();
    let subject = format!("Einmal {}", &unique("s")[..8]);
    let (status, v) = app
        .v_post(
            &chef,
            &format!("signup-mails/{first_key}"),
            json!({"subject": subject, "text": "Hier abmelden:\n\n{{unsubscribe_link}}"}),
        )
        .await;
    assert_eq!(status, 200, "{v}");
    app.ok_post(&chef, &format!("signup-mails/{first_key}/test"), json!({}))
        .await;
    app.ok_post(
        &chef,
        &format!("signup-mails/{first_key}/publish"),
        json!({}),
    )
    .await;
    let r = app
        .post_json("/api/unsubscribe-link", json!({"email": reader}))
        .await;
    assert_eq!(r.status(), 200);
    let id = app.mail_id(&reader, &subject).await;
    let text = app.mail_text(&id).await;
    assert!(
        text.contains("Hier abmelden:") && text.contains(&"k".repeat(43)),
        "{text}"
    );
}
