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
            ("page_pending", "pages"),
            ("page_confirmed", "pages"),
            ("page_unsubscribed", "pages"),
            ("page_link_expired", "pages"),
        ],
        "{v}"
    );

    // Signup: the page "Bitte bestätigen" comes with the answer.
    let email = unique("pages-default");
    let r = app
        .post_json(
            "/api/anmelden",
            json!({"email": email, "einwilligung": true}),
        )
        .await;
    let v: Value = r.json().await.unwrap();
    assert_eq!(v["page"]["title"], "Bitte prüfen Sie Ihr Postfach", "{v}");
    assert!(
        v["page"]["html"]
            .as_str()
            .unwrap()
            .contains("7 Tage gültig"),
        "{v}"
    );
    // An unknown confirmation link: the page "Link abgelaufen" with the way back to the signup page.
    let r = app.get("/api/bestaetigen?token=gibtsnicht").await;
    assert_eq!(r.status(), 404);
    let v: Value = r.json().await.unwrap();
    assert_eq!(
        v["page"]["title"], "Dieser Link ist nicht mehr gültig",
        "{v}"
    );
    assert!(
        v["page"]["html"].as_str().unwrap().contains("/anmelden\""),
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
    assert!(url.starts_with("/verwaltung/page-preview/"), "{v}");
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
        .post_json("/api/bestaetigen", json!({"token": token(&l)}))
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
            "/api/anmelden",
            json!({"email": other, "einwilligung": true}),
        )
        .await
        .json()
        .await
        .unwrap();
    assert_eq!(v["page"]["title"], "Fast fertig", "{v}");
    let v: Value = app
        .get("/api/bestaetigen?token=gibtsnicht")
        .await
        .json()
        .await
        .unwrap();
    assert_eq!(v["page"]["title"], "Zu spät", "{v}");
    assert!(
        v["page"]["html"]
            .as_str()
            .unwrap()
            .contains("/anmelden\">Neu eintragen</a>"),
        "{v}"
    );
    let welcome = app
        .mail_text(&app.mail_id(&reader, "Willkommen").await)
        .await;
    let unsubscribe = link(&welcome, "/abmelden");
    let r = app
        .post_json("/api/abmelden", json!({"token": token(&unsubscribe)}))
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
        .post_json("/api/bestaetigen", json!({"token": token(&l)}))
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
    app.post_json("/api/bestaetigen", json!({"token": token(&l)}))
        .await;
    let r = app
        .post_json("/api/abmeldelink", json!({"email": reader}))
        .await;
    assert_eq!(r.status(), 200);
    let mail = app
        .mail_text(&app.mail_id(&reader, &subject).await)
        .await
        .replace("\r\n", "\n");
    assert!(mail.starts_with("Hier geht es raus:"), "{mail}");
    assert!(
        mail.contains("Sie erhalten diese E-Mail, weil für diese Adresse ein neuer Abmelde-Link"),
        "{mail}"
    );
    let unsubscribe = link(&mail, "/abmelden");
    let r = app
        .post_json("/api/abmelden", json!({"token": token(&unsubscribe)}))
        .await;
    assert_eq!(r.status(), 200);
}

#[tokio::test]
async fn reader_pages_the_assistant_takes_the_new_kinds() {
    let app = start().await;
    let mut mcp = app.mcp(&[]);
    let (err, text, list) = mcp.werkzeug("signup_mails", json!({}));
    assert!(!err, "{text}");
    assert_eq!(list["mails"].as_array().unwrap().len(), 8, "{list}");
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
        .post_json("/api/bestaetigen", json!({"token": token(&l)}))
        .await
        .json()
        .await
        .unwrap();
    assert_eq!(v["page"]["title"], "Angekommen", "{v}");

    let (err, text, _) = mcp.werkzeug("signup_mail_read", json!({"kind": "unsubscribe_link"}));
    assert!(!err && text.contains("{{unsubscribe_link}}"), "{text}");
    let (err, text, _) = mcp.werkzeug("signup_mail_read", json!({"kind": "page_other"}));
    assert!(err && text.contains("page_link_expired"), "{text}");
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
    assert_eq!(
        v["draft"]["blocks"][0]["text"], first[0]["text"],
        "a page is its blocks: {v}"
    );
}
