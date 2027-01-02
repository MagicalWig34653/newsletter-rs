//! "Mails an Leser" (card 336C5489) against the running program with MariaDB and Mailpit: the system mail "Neuer
//! Abmelde-Link" and the four confirmation pages are changed like the signup mails, and readers get exactly that.

use super::*;

async fn key_of(app: &App, w: &Verwalter, kind: &str) -> String {
    let (status, v) = app.v_get(w, "signup-mails").await;
    assert_eq!(status, 200, "{v}");
    v["mails"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["kind"] == kind)
        .unwrap_or_else(|| panic!("{kind}: {v}"))["key"]
        .as_str()
        .unwrap()
        .to_string()
}

/// Saves a page with these blocks, opens its preview and publishes it.
async fn publish_page(app: &App, w: &Verwalter, kind: &str, title: &str, blocks: Value) {
    let key = key_of(app, w, kind).await;
    let (status, v) = app
        .v_post(
            w,
            &format!("signup-mails/{key}"),
            json!({"subject": title, "blocks": blocks}),
        )
        .await;
    assert_eq!(status, 200, "{v}");
    assert_eq!(v["state"], "draft", "{v}");
    let (status, v) = app
        .v_post(w, &format!("signup-mails/{key}/test"), json!({}))
        .await;
    assert_eq!(status, 200, "{v}");
    let (status, v) = app
        .v_post(w, &format!("signup-mails/{key}/publish"), json!({}))
        .await;
    assert_eq!(status, 200, "{v}");
    assert_eq!(v["state"], "own", "{v}");
}

#[tokio::test]
async fn reader_pages_are_lists_with_sections_and_default_pages_reach_readers() {
    let app = start().await;
    let chef = app.verwalter(&["Verwaltung"]).await;
    let (_, v) = app.v_get(&chef, "signup-mails").await;
    let kinds: Vec<(&str, &str)> = v["mails"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| (m["kind"].as_str().unwrap(), m["section"].as_str().unwrap()))
        .collect();
    assert_eq!(
        kinds,
        vec![
            ("confirm", "signup"),
            ("welcome", "signup"),
            ("unsubscribe_link", "system"),
            ("already_subscribed", "system"),
            ("page_signup", "pages"),
            ("page_pending", "pages"),
            ("page_confirmed", "pages"),
            ("page_unsubscribed", "pages"),
            ("page_link_expired", "pages"),
            ("page_signed_up", "states"),
            ("page_confirm", "states"),
            ("page_already", "states"),
            ("page_unsub", "states"),
            ("page_unsub_request", "states"),
            ("page_unsub_sent", "states"),
            ("page_unsub_invalid", "states"),
            ("page_closed", "states"),
            ("page_busy", "states"),
            ("page_busy_unsub", "states"),
            ("page_error", "states"),
            ("page_not_found", "states"),
            ("page_tag_confirm", "states"),
            ("page_tag_confirmed", "states"),
            ("page_tag_leave", "states"),
            ("page_tag_left", "states"),
            ("page_tag_invalid", "states"),
            ("invitation", "team"),
            ("access_notice", "team"),
            ("send_report", "team"),
            ("page_form_limit", "states"),
            ("page_form_partial", "states"),
            ("signin_reset", "account"),
            ("signin_recovery", "account"),
            ("signin_code", "account"),
            ("new_device", "account"),
            ("account_locked", "account"),
            ("address_confirm", "account"),
            ("address_changed", "account"),
            ("delete_code", "account"),
            ("sender_probe", "account"),
            ("server_test", "account"),
            ("page_list_gone", "installation"),
            ("page_form_gone", "installation"),
            ("page_form_failed", "installation"),
            ("page_test_mail", "installation"),
        ],
        "{v}"
    );

    // Signup: the page "Bitte bestätigen" comes with the answer.
    let email = unique("pages-default");
    let r = app
        .post_json(
            "/api/subscribe",
            json!({"email": email, "einwilligung": true}),
        )
        .await;
    let v: Value = r.json().await.unwrap();
    assert_eq!(v["page"]["title"], "Bitte prüfen Sie Ihr Postfach", "{v}");
    assert!(
        v["page"]["html"].as_str().unwrap().contains("gilt 7 Tage"),
        "{v}"
    );
    // An unknown confirmation link: the page "Link abgelaufen" with the way back to the signup page.
    let r = app.get("/api/confirm?token=gibtsnicht").await;
    assert_eq!(r.status(), 404);
    let v: Value = r.json().await.unwrap();
    assert_eq!(
        v["page"]["title"], "Dieser Link ist nicht mehr gültig",
        "{v}"
    );
    assert!(
        v["page"]["html"].as_str().unwrap().contains("/subscribe\""),
        "{v}"
    );
}

#[tokio::test]
async fn reader_pages_changed_in_the_editor_are_what_the_next_reader_sees() {
    let app = start().await;
    let chef = app.verwalter(&["Verwaltung"]).await;

    // A page takes no HTML and needs its preview before "publish".
    let key = key_of(&app, &chef, "page_confirmed").await;
    let (status, v) = app
        .v_post(
            &chef,
            &format!("signup-mails/{key}"),
            json!({"subject": "Danke", "html": "<script>alert(1)</script>"}),
        )
        .await;
    assert_eq!(status, 422, "{v}");
    assert_eq!(v["feld"], "html", "{v}");
    let blocks = json!([
        {"type": "heading", "text": "Schön, dass Sie da sind"},
        {"type": "text", "text": "Ab jetzt kommt **{{newsletter}}** zu Ihnen. <b>kein HTML</b>"},
        {"type": "button", "label": "Zur Praxis", "url": "https://praxis.example.test"}
    ]);
    let (status, v) = app
        .v_post(
            &chef,
            &format!("signup-mails/{key}"),
            json!({"subject": "Willkommen an Bord", "blocks": blocks}),
        )
        .await;
    assert_eq!(status, 200, "{v}");
    let (status, v) = app
        .v_post(&chef, &format!("signup-mails/{key}/publish"), json!({}))
        .await;
    assert_eq!(status, 409, "{v}");
    assert!(v["fehler"].as_str().unwrap().contains("Vorschau"), "{v}");
    // The preview is the reader app with the page in it, only for the person who asked for it.
    let (status, v) = app
        .v_post(
            &chef,
            &format!("signup-mails/{key}/preview"),
            json!({"subject": "Willkommen an Bord", "blocks": blocks}),
        )
        .await;
    assert_eq!(status, 200, "{v}");
    let url = v["url"].as_str().unwrap();
    assert!(url.starts_with("/admin/page-preview/"), "{v}");
    assert_eq!(app.get(url).await.status(), 401, "preview without session");
    // The admin shows it in a frame next to the editor: the page may be framed by its own site only.
    let r = app
        .http
        .get(format!("{}{url}", app.base))
        .header("cookie", format!("nl_verwaltung={}", chef.token))
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 200);
    let csp = r.headers()["content-security-policy"]
        .to_str()
        .unwrap()
        .to_string();
    assert!(csp.contains("frame-ancestors 'self'"), "{csp}");
    assert!(!csp.contains("frame-ancestors 'none'"), "{csp}");
    assert!(
        csp.contains("script-src 'self'") && !csp.contains("unsafe-inline"),
        "{csp}"
    );
    let doc = r.text().await.unwrap();
    assert!(doc.contains("newsletter-page-preview"), "{doc}");
    let (status, v) = app
        .v_post(&chef, &format!("signup-mails/{key}/test"), json!({}))
        .await;
    assert_eq!(status, 200, "{v}");
    let (status, v) = app
        .v_post(&chef, &format!("signup-mails/{key}/publish"), json!({}))
        .await;
    assert_eq!(status, 200, "{v}");

    // DoD 1: the next signup sees the new page after the confirmation link.
    let reader = unique("pages-reader");
    let l = app.signup_link(&reader).await;
    let r = app
        .post_json("/api/confirm", json!({"token": token(&l)}))
        .await;
    assert_eq!(r.status(), 200);
    let v: Value = r.json().await.unwrap();
    assert_eq!(v["page"]["title"], "Willkommen an Bord", "{v}");
    let html = v["page"]["html"].as_str().unwrap();
    assert!(
        html.contains("<h2 class=\"page-heading\">Schön, dass Sie da sind</h2>"),
        "{html}"
    );
    assert!(html.contains("<strong>Newsletter</strong>"), "{html}");
    assert!(html.contains("&lt;b&gt;kein HTML&lt;/b&gt;"), "{html}");
    assert!(
        html.contains("href=\"https://praxis.example.test\""),
        "{html}"
    );

    // The other pages: after signing up, after unsubscribing, for an expired link.
    publish_page(
        &app,
        &chef,
        "page_pending",
        "Fast fertig",
        json!([{"type": "text", "text": "Schauen Sie ins Postfach."}]),
    )
    .await;
    publish_page(
        &app,
        &chef,
        "page_unsubscribed",
        "Schade",
        json!([{"type": "text", "text": "[Wieder anmelden]({{signup_link}})"}]),
    )
    .await;
    publish_page(
        &app,
        &chef,
        "page_link_expired",
        "Zu spät",
        json!([{"type": "button", "label": "Neu eintragen", "url": "{{signup_link}}"}]),
    )
    .await;
    let other = unique("pages-other");
    let v: Value = app
        .post_json(
            "/api/subscribe",
            json!({"email": other, "einwilligung": true}),
        )
        .await
        .json()
        .await
        .unwrap();
    assert_eq!(v["page"]["title"], "Fast fertig", "{v}");
    let v: Value = app
        .get("/api/confirm?token=gibtsnicht")
        .await
        .json()
        .await
        .unwrap();
    assert_eq!(v["page"]["title"], "Zu spät", "{v}");
    assert!(
        v["page"]["html"]
            .as_str()
            .unwrap()
            .contains("/subscribe\">Neu eintragen</a>"),
        "{v}"
    );
    let welcome = app
        .mail_text(&app.mail_id(&reader, "Willkommen").await)
        .await;
    let unsubscribe = link(&welcome, "/unsubscribe");
    let r = app
        .post_json("/api/unsubscribe", json!({"token": token(&unsubscribe)}))
        .await;
    assert_eq!(r.status(), 200);
    let v: Value = r.json().await.unwrap();
    assert_eq!(v["page"]["title"], "Schade", "{v}");
    assert!(
        v["page"]["html"]
            .as_str()
            .unwrap()
            .contains(">Wieder anmelden</a>"),
        "{v}"
    );

    // Back to default: readers see the program's page again.
    let (status, v) = app
        .v_post(&chef, &format!("signup-mails/{key}/reset"), json!({}))
        .await;
    assert_eq!(status, 200, "{v}");
    assert_eq!(v["state"], "default", "{v}");
    let l = app.signup_link(&unique("pages-after-reset")).await;
    let v: Value = app
        .post_json("/api/confirm", json!({"token": token(&l)}))
        .await
        .json()
        .await
        .unwrap();
    assert_eq!(v["page"]["title"], "Sie sind angemeldet", "{v}");
}

#[tokio::test]
async fn unsubscribe_link_mail_is_changed_tested_published_and_sent() {
    let app = start().await;
    let chef = app.verwalter(&["Verwaltung"]).await;
    let key = key_of(&app, &chef, "unsubscribe_link").await;

    // The unsubscribe link is required.
    let (status, v) = app
        .v_post(
            &chef,
            &format!("signup-mails/{key}"),
            json!({"subject": "Ihr Abmelde-Link", "text": "Hallo"}),
        )
        .await;
    assert_eq!(status, 422, "{v}");
    assert!(
        v["fehler"].as_str().unwrap().contains("Abmeldelink fehlt"),
        "{v}"
    );

    let subject = format!("Ihr Abmelde-Link {}", &unique("u")[..8]);
    let (status, v) = app
        .v_post(
            &chef,
            &format!("signup-mails/{key}"),
            json!({"subject": subject, "text": "Hier geht es raus:\n{{unsubscribe_link}}\n\nGruß, {{customer}}"}),
        )
        .await;
    assert_eq!(status, 200, "{v}");
    let (status, _) = app
        .v_post(&chef, &format!("signup-mails/{key}/publish"), json!({}))
        .await;
    assert_eq!(status, 409);
    let (status, v) = app
        .v_post(&chef, &format!("signup-mails/{key}/test"), json!({}))
        .await;
    assert_eq!(status, 200, "{v}");
    let test = app
        .mail_text(&app.mail_id(&chef.email, &format!("[Test] {subject}")).await)
        .await;
    assert!(test.contains("/test-mail?token=test"), "{test}");
    let (status, v) = app
        .v_post(&chef, &format!("signup-mails/{key}/publish"), json!({}))
        .await;
    assert_eq!(status, 200, "{v}");

    // A subscribed reader asks for a new link and gets exactly this mail, with a working link.
    let reader = unique("unsub-reader");
    let l = app.signup_link(&reader).await;
    app.post_json("/api/confirm", json!({"token": token(&l)}))
        .await;
    let r = app
        .post_json("/api/unsubscribe-link", json!({"email": reader}))
        .await;
    assert_eq!(r.status(), 200);
    let mail = app
        .mail_text(&app.mail_id(&reader, &subject).await)
        .await
        .replace("\r\n", "\n");
    assert!(mail.starts_with("Hier geht es raus:"), "{mail}");
    assert!(
        mail.contains("Sie erhalten diese E-Mail, weil für diese Adresse ein neuer Abmeldelink"),
        "{mail}"
    );
    let unsubscribe = link(&mail, "/unsubscribe");
    let r = app
        .post_json("/api/unsubscribe", json!({"token": token(&unsubscribe)}))
        .await;
    assert_eq!(r.status(), 200);
}

#[tokio::test]
async fn reader_pages_the_assistant_takes_the_new_kinds() {
    let app = start().await;
    // A test mail of the assistant goes to a named test address only.
    app.pruefadressen(&unique("assistant-tester")).await;
    let mut mcp = app.mcp(&[]);
    let (err, text, list) = mcp.werkzeug("signup_mails", json!({}));
    assert!(!err, "{text}");
    assert_eq!(list["mails"].as_array().unwrap().len(), 45, "{list}");
    assert!(text.contains("Anmeldung bestätigt"), "{text}");

    let (err, text, _) = mcp.werkzeug(
        "signup_mail_save",
        json!({"kind": "page_confirmed", "subject": "Hallo", "html": "<p>x</p>"}),
    );
    assert!(err && text.contains("kein eigenes HTML"), "{text}");
    let (err, text, _) = mcp.werkzeug(
        "signup_mail_save",
        json!({"kind": "page_confirmed", "subject": "Angekommen", "blocks": [{"type": "text", "text": "Danke von {{customer}}."}]}),
    );
    assert!(!err, "{text}");
    let (err, text, _) = mcp.werkzeug("signup_mail_publish", json!({"kind": "page_confirmed"}));
    assert!(err && text.contains("Vorschau"), "{text}");
    let (err, text, _) = mcp.werkzeug("signup_mail_test", json!({"kind": "page_confirmed"}));
    assert!(
        !err && text.contains("Angekommen") && text.contains("Danke von"),
        "{text}"
    );
    let (err, text, _) = mcp.werkzeug("signup_mail_publish", json!({"kind": "page_confirmed"}));
    assert!(!err, "{text}");
    let l = app.signup_link(&unique("mcp-pages")).await;
    let v: Value = app
        .post_json("/api/confirm", json!({"token": token(&l)}))
        .await
        .json()
        .await
        .unwrap();
    assert_eq!(v["page"]["title"], "Angekommen", "{v}");

    let (err, text, _) = mcp.werkzeug("signup_mail_read", json!({"kind": "unsubscribe_link"}));
    assert!(!err && text.contains("{{unsubscribe_link}}"), "{text}");
    let (err, text, _) = mcp.werkzeug("signup_mail_read", json!({"kind": "page_other"}));
    assert!(err && text.contains("page_link_expired"), "{text}");

    // A further state of the reader pages and the notice about an account go the same way (card 7B2A7130).
    for (kind, blocks) in [
        (
            "page_error",
            json!([{"type": "text", "text": "Vom Assistenten: bitte später."}, {"type": "controls", "button": "Noch einmal"}]),
        ),
        (
            "access_notice",
            json!([{"type": "text", "text": "Vom Assistenten: willkommen."}, {"type": "button", "label": "Los", "url": "{{admin_link}}"}]),
        ),
    ] {
        let (err, text, _) = mcp.werkzeug(
            "signup_mail_save",
            json!({"kind": kind, "subject": "Vom Assistenten", "blocks": blocks}),
        );
        assert!(!err, "{kind}: {text}");
        let (err, text, _) = mcp.werkzeug("signup_mail_test", json!({"kind": kind}));
        assert!(!err, "{kind}: {text}");
        let (err, text, _) = mcp.werkzeug("signup_mail_publish", json!({"kind": kind}));
        assert!(!err, "{kind}: {text}");
    }
    let settings: Value = app.get("/api/settings").await.json().await.unwrap();
    assert_eq!(
        settings["texts"]["page_error"]["controls"]["button"], "Noch einmal",
        "{settings}"
    );
}

#[tokio::test]
async fn an_earlier_page_comes_back_with_its_blocks() {
    let app = start().await;
    let chef = app.verwalter(&["Verwaltung"]).await;
    let first = json!([{"type": "text", "text": "Erste Fassung der Seite"}]);
    publish_page(
        &app,
        &chef,
        "page_unsubscribed",
        "Erste Fassung",
        first.clone(),
    )
    .await;
    publish_page(
        &app,
        &chef,
        "page_unsubscribed",
        "Zweite Fassung",
        json!([{"type": "text", "text": "Zweite Fassung der Seite"}]),
    )
    .await;
    let key = key_of(&app, &chef, "page_unsubscribed").await;
    let (_, v) = app.v_get(&chef, &format!("signup-mails/{key}")).await;
    let earlier = v["versions"]
        .as_array()
        .unwrap_or_else(|| panic!("{v}"))
        .iter()
        .find(|x| x["subject"] == "Erste Fassung")
        .unwrap_or_else(|| panic!("{v}"))["id"]
        .as_u64()
        .unwrap();
    let (status, v) = app
        .v_post(
            &chef,
            &format!("signup-mails/{key}/restore"),
            json!({"version": earlier}),
        )
        .await;
    assert_eq!(status, 200, "{v}");
    assert_eq!(v["draft"]["subject"], "Erste Fassung", "{v}");
    // The editor opens it with logo and footer as blocks around its own.
    assert!(
        v["draft"]["blocks"]
            .as_array()
            .unwrap()
            .contains(&json!({"type": "text", "text": first[0]["text"], "align": "left"})),
        "a page is its blocks: {v}"
    );
}

/// The page opens as blocks only (card 7B2A7130): logo, contact and legal lines can be changed, moved and removed, and
/// the signup page's fixed sentences too. A page nobody touched reaches readers as before.
#[tokio::test]
async fn every_line_of_a_page_is_changed_and_untouched_pages_stay() {
    let app = start().await;
    let chef = app.verwalter(&["Verwaltung"]).await;
    let (logo, logo_token) =
        mail_blocks::medium(&app, "logo.png", b"\x89PNG\r\n\x1a\n logo", "Unser Zeichen").await;
    app.ok_post(
        &chef,
        "settings",
        json!({"impressum_url": "https://praxis.example.test/impressum",
               "datenschutz_url": "https://praxis.example.test/datenschutz"}),
    )
    .await;

    // Untouched: no word about blocks of its own, the reader app draws logo and footer.
    let v: Value = app
        .get("/api/confirm?token=gibtsnicht")
        .await
        .json()
        .await
        .unwrap();
    assert!(v["page"]["whole"].is_null(), "{v}");
    let settings: Value = app.get("/api/settings").await.json().await.unwrap();
    assert!(settings["signup"]["whole"].is_null(), "{settings}");

    // The editor opens every page with the parts around it as blocks.
    let key = key_of(&app, &chef, "page_link_expired").await;
    let (_, v) = app.v_get(&chef, &format!("signup-mails/{key}")).await;
    let mut blocks = v["current"]["blocks"].as_array().unwrap().clone();
    let types: Vec<&str> = blocks.iter().map(|b| b["type"].as_str().unwrap()).collect();
    assert_eq!(&types[..2], ["page", "logo"], "{v}");
    assert_eq!(blocks[blocks.len() - 2]["part"], "contact", "{v}");
    assert_eq!(blocks[blocks.len() - 1]["part"], "legal", "{v}");
    assert!(
        v["footer_defaults"]["legal"]
            .as_str()
            .unwrap()
            .contains("[Impressum](https://praxis.example.test/impressum)"),
        "{v}"
    );

    // Another logo, narrower and centred, own words in the footer, the legal line above them.
    let n = blocks.len();
    blocks[1] = json!({"type": "logo", "media": logo, "width": 120, "align": "center", "link": "https://praxis.example.test"});
    blocks[n - 2]["text"] = json!("Beispielpraxis, [anrufen](tel:0301234567)");
    blocks.swap(n - 2, n - 1);
    let body = json!({"subject": "Zu spät", "blocks": blocks});
    let (status, preview) = app
        .v_post(&chef, &format!("signup-mails/{key}/preview"), body)
        .await;
    assert_eq!(status, 200, "{preview}");
    let shown = app
        .http
        .get(format!("{}{}", app.base, preview["url"].as_str().unwrap()))
        .header("cookie", format!("nl_verwaltung={}", chef.token))
        .send()
        .await
        .unwrap()
        .text()
        .await
        .unwrap();
    assert!(shown.contains(&logo_token), "the preview has the logo");
    assert!(shown.contains("tel:0301234567"), "{shown}");
    // The assistant writes the same page.
    let mut mcp = app.mcp(&[]);
    let (err, text, _) = mcp.werkzeug(
        "signup_mail_save",
        json!({"kind": "page_link_expired", "subject": "Zu spät", "blocks": blocks}),
    );
    assert!(!err, "{text}");
    for step in ["test", "publish"] {
        let (status, v) = app
            .v_post(&chef, &format!("signup-mails/{key}/{step}"), json!({}))
            .await;
        assert_eq!(status, 200, "{v}");
    }
    let v: Value = app
        .get("/api/confirm?token=gibtsnicht")
        .await
        .json()
        .await
        .unwrap();
    let top = &v["page"]["whole"]["top"];
    assert!(
        top["logo"]["src"].as_str().unwrap().contains(&logo_token),
        "{v}"
    );
    assert_eq!(top["logo"]["width"], 120, "{v}");
    assert_eq!(top["align"], "center", "{v}");
    let html = v["page"]["html"].as_str().unwrap();
    let (legal, contact) = (
        html.find("praxis.example.test/impressum").expect("imprint"),
        html.find("tel:0301234567").expect("own contact line"),
    );
    assert!(legal < contact, "{html}");
    assert!(html.contains("<address class=\"page-small\">"), "{html}");
    assert!(
        !html.contains("style="),
        "no inline styles on a page: {html}"
    );

    // The sentence about unsubscribing is changed, shown and recorded; the words for several newsletters too.
    let key = key_of(&app, &chef, "page_signup").await;
    let (_, v) = app.v_get(&chef, &format!("signup-mails/{key}")).await;
    let mut blocks = v["current"]["blocks"].as_array().unwrap().clone();
    let form = blocks.iter_mut().find(|b| b["type"] == "form").unwrap();
    form["consent_hint"] = json!("Abmelden geht mit einem Klick in jeder Mail.");
    form["choice_title"] = json!("Was darf es sein?");
    publish_page(&app, &chef, "page_signup", "Newsletter", json!(blocks)).await;
    let settings: Value = app.get("/api/settings").await.json().await.unwrap();
    let signup = &settings["signup"];
    assert_eq!(
        signup["consent_hint"], "Abmelden geht mit einem Klick in jeder Mail.",
        "{settings}"
    );
    assert_eq!(signup["choice_title"], "Was darf es sein?", "{settings}");
    assert!(signup["whole"]["top"].is_object(), "{settings}");
    assert!(
        signup["below"]
            .as_str()
            .unwrap()
            .contains("praxis.example.test/datenschutz"),
        "{settings}"
    );
    let reader = unique("pages-hint");
    let wording = format!(
        "{} {}",
        signup["consent"].as_str().unwrap(),
        signup["consent_hint"].as_str().unwrap()
    );
    let r = app
        .post_json(
            "/api/subscribe",
            json!({"email": reader, "einwilligung": true, "consent_wording": wording}),
        )
        .await;
    assert_eq!(r.status(), 200);
    let recorded: Option<String> = sqlx::query_scalar(
        "SELECT COALESCE(a.request_consent_wording, a.consent_wording) FROM abos a \
         JOIN contacts c ON c.id = a.contact_id WHERE c.email = ?",
    )
    .bind(&reader)
    .fetch_one(app.store.pool())
    .await
    .unwrap();
    assert!(
        recorded
            .unwrap_or_default()
            .contains("Abmelden geht mit einem Klick"),
        "the proof says what the person saw"
    );
}

/// With several newsletters the list of what somebody still gets is a block of the page after unsubscribing.
#[tokio::test]
async fn the_list_of_other_newsletters_is_a_block_of_the_page() {
    let app = start().await;
    let chef = app.verwalter(&["Verwaltung"]).await;
    sqlx::query(
        "INSERT INTO newsletters (mandant_id, kennung, name) VALUES (1, 'rundbrief', 'Rundbrief')",
    )
    .execute(app.store.pool())
    .await
    .unwrap();
    let key = key_of(&app, &chef, "page_unsubscribed").await;
    let (_, v) = app.v_get(&chef, &format!("signup-mails/{key}")).await;
    let mut blocks = v["current"]["blocks"].as_array().unwrap().clone();
    let list = blocks
        .iter_mut()
        .find(|b| b["type"] == "others")
        .unwrap_or_else(|| panic!("no list of other newsletters: {v}"));
    list["title"] = json!("Das kommt weiter:");
    list["button"] = json!("Alles abbestellen");
    list["done"] = json!("Nun kommt nichts mehr.");
    publish_page(&app, &chef, "page_unsubscribed", "Schade", json!(blocks)).await;
    // It belongs to this page only.
    let other = key_of(&app, &chef, "page_pending").await;
    let (status, refused) = app
        .v_post(
            &chef,
            &format!("signup-mails/{other}"),
            json!({"subject": "Fast fertig", "blocks": [{"type": "others"}]}),
        )
        .await;
    assert_eq!(status, 422, "{refused}");

    let l = app.signup_link(&unique("pages-list")).await;
    let r = app
        .post_json("/api/confirm", json!({"token": token(&l)}))
        .await;
    assert_eq!(r.status(), 200);
    let unsubscribe: String = sqlx::query_scalar(
        "SELECT unsubscribe_token FROM abos WHERE status = 'subscribed' ORDER BY id DESC LIMIT 1",
    )
    .fetch_one(app.store.pool())
    .await
    .unwrap();
    let v: Value = app
        .post_json("/api/unsubscribe", json!({"token": unsubscribe}))
        .await
        .json()
        .await
        .unwrap();
    let words = &v["page"]["whole"]["others"];
    assert_eq!(words["title"], "Das kommt weiter:", "{v}");
    assert_eq!(words["button"], "Alles abbestellen", "{v}");
    assert_eq!(words["done"], "Nun kommt nichts mehr.", "{v}");
}

/// Every page with words of its own: (kind, the button text to change, if it has one).
const STATE_PAGES: [(&str, Option<&str>); 17] = [
    ("page_signed_up", None),
    ("page_confirm", Some("Anmeldung bestätigen")),
    ("page_already", None),
    ("page_unsub", Some("Abmelden")),
    ("page_unsub_request", Some("Abmelde-Link senden")),
    ("page_unsub_sent", None),
    ("page_unsub_invalid", Some("Abmelde-Link senden")),
    ("page_closed", None),
    ("page_busy", Some("Zur Anmeldung")),
    ("page_busy_unsub", Some("Zurück zum Formular")),
    ("page_error", Some("Zur Anmeldung")),
    ("page_not_found", Some("Zur Anmeldung")),
    ("page_tag_confirm", Some("Bestätigen")),
    ("page_tag_confirmed", None),
    ("page_tag_leave", Some("Nur diese Mails beenden")),
    ("page_tag_left", None),
    ("page_tag_invalid", None),
];

#[tokio::test]
async fn every_state_of_a_reader_page_takes_own_words() {
    // Card 7B2A7130: no element a reader sees that cannot be changed.
    let app = start().await;
    let chef = app.verwalter(&["Verwaltung"]).await;
    let settings: Value = app.get("/api/settings").await.json().await.unwrap();
    assert!(settings["texts"].is_null(), "{settings}");
    for (kind, button) in STATE_PAGES {
        let key = key_of(&app, &chef, kind).await;
        let (s, v) = app.v_get(&chef, &format!("signup-mails/{key}")).await;
        assert_eq!(s, 200, "{v}");
        assert_eq!(v["section"], "states", "{kind}: {v}");
        assert_eq!(v["state"], "default", "{kind}: {v}");
        let mut blocks = v["current"]["blocks"].as_array().unwrap().clone();
        if let Some(usual) = button {
            let c = blocks
                .iter_mut()
                .find(|b| b["type"] == "controls")
                .unwrap_or_else(|| panic!("{kind}: no controls: {v}"));
            assert_eq!(c["button"], usual, "{kind}");
            c["button"] = json!(format!("Knopf {kind}"));
            // The page that ends tag mails has the button to leave the newsletter, too.
            if kind == "page_tag_leave" {
                assert_eq!(c["second_button"], "Auch vom Newsletter abmelden");
            }
        }
        blocks.insert(
            2,
            json!({"type": "text", "text": format!("Eigene Zeile {kind}")}),
        );
        publish_page(&app, &chef, kind, &format!("Titel {kind}"), json!(blocks)).await;
        let settings: Value = app.get("/api/settings").await.json().await.unwrap();
        let page = &settings["texts"][kind];
        assert_eq!(page["title"], format!("Titel {kind}"), "{kind}: {settings}");
        assert!(
            page.to_string().contains(&format!("Eigene Zeile {kind}")),
            "{page}"
        );
        if button.is_some() {
            assert_eq!(
                page["controls"]["button"],
                format!("Knopf {kind}"),
                "{page}"
            );
        }
    }
    // The controls of a page cannot be removed, and no other page takes them.
    let key = key_of(&app, &chef, "page_unsub").await;
    let (s, e) = app
        .v_post(
            &chef,
            &format!("signup-mails/{key}"),
            json!({"subject": "x", "blocks": [{"type": "text", "text": "nur Text"}]}),
        )
        .await;
    assert_eq!(s, 422, "{e}");
    let key = key_of(&app, &chef, "page_confirmed").await;
    let (s, e) = app
        .v_post(
            &chef,
            &format!("signup-mails/{key}"),
            json!({"subject": "x", "blocks": [{"type": "controls", "button": "Weiter"}]}),
        )
        .await;
    assert_eq!(s, 422, "{e}");
}
