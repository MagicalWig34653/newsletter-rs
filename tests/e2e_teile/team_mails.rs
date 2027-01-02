//! Invitation and report after sending (card 7B2A7130) against the running program: unchanged they go out as the
//! program has always written them, a published change is what the test mail and the next real mail show.

use super::*;

async fn detail(app: &App, w: &Verwalter, kind: &str) -> (String, Value) {
    let (s, v) = app.v_get(w, "signup-mails").await;
    assert_eq!(s, 200, "{v}");
    let mails = v["mails"].as_array().unwrap();
    let found: Vec<_> = mails.iter().filter(|m| m["kind"] == kind).collect();
    assert_eq!(found.len(), 1, "{kind}: {v}");
    assert_eq!(found[0]["section"], "team", "{v}");
    let key = found[0]["key"].as_str().unwrap().to_string();
    let (s, v) = app.v_get(w, &format!("signup-mails/{key}")).await;
    assert_eq!(s, 200, "{v}");
    (key, v)
}

/// Links and numbers differ between sample and real mail; everything else has to be the same.
fn without_values(html: &str, values: &[(&str, &str)]) -> String {
    let links = regex_links(html);
    let mut out = html.replace("\r\n", "\n");
    for l in links {
        out = out.replace(&l, "LINK");
    }
    for (a, b) in values {
        out = out.replace(a, b);
    }
    out
}

fn regex_links(s: &str) -> Vec<String> {
    let mut links: Vec<String> = s
        .match_indices("http")
        .map(|(i, _)| {
            s[i..]
                .split(['"', '<', ' ', '\n', '\r'])
                .next()
                .unwrap()
                .to_string()
        })
        .collect();
    links.sort_by_key(|l| std::cmp::Reverse(l.len()));
    links
}

#[tokio::test]
async fn the_invitation_is_changed_line_by_line_and_goes_out_like_that() {
    let app = start().await;
    let chef = app.chef().await;
    let (key, v) = detail(&app, &chef, "invitation").await;
    assert_eq!(v["state"], "default", "{v}");
    assert_eq!(v["missing_legal"], json!([]), "{v}");

    // Nobody changed it: the mail is the usual one, and the preview shows the same.
    let (id, email) = app.member("Mia Muster").await;
    app.ok_post(&chef, &format!("users/{id}/link"), json!({}))
        .await;
    let usual = "Ihr Zugang zur Newsletter-Verwaltung";
    let id = app.mail_id(&email, usual).await;
    let html = app.mail_html(&id).await;
    assert_eq!(
        without_values(&html, &[]),
        without_values(v["preview"]["html"].as_str().unwrap(), &[])
    );
    assert!(html.contains("Ihr Zugang ist angelegt"), "{html}");

    // Saving it unchanged changes nothing either.
    let mut body = json!({
        "subject": v["current"]["subject"], "text": v["current"]["text"], "blocks": v["current"]["blocks"],
    });
    app.ok_post(&chef, &format!("signup-mails/{key}"), body.clone())
        .await;
    let (_, saved) = detail(&app, &chef, "invitation").await;
    assert_eq!(saved["preview"]["html"], v["preview"]["html"]);

    // Without the setup link nobody could sign in.
    let mut blocks = v["current"]["blocks"].as_array().unwrap().clone();
    let button = blocks.iter().position(|b| b["type"] == "button").unwrap();
    let mut lost = blocks.clone();
    lost.remove(button);
    let (s, e) = app
        .v_post(
            &chef,
            &format!("signup-mails/{key}"),
            json!({"subject": "x", "text": "", "blocks": lost}),
        )
        .await;
    assert_eq!(s, 422, "{e}");
    assert!(
        e["fehler"].as_str().unwrap().contains("Einrichtungslink"),
        "{e}"
    );

    // Every line is a block: a logo at the top, own words in all of them.
    for b in blocks.iter_mut() {
        if b["type"] == "heading" {
            b["text"] = json!("Willkommen im Team");
        }
        if b["type"] == "small" && b["part"] == "link_fallback" {
            b["text"] = json!("Knopf ohne Funktion? Diese Adresse kopieren: {{setup_link}}");
        }
    }
    blocks[1] = json!({"type": "small", "text": "Post von {{customer}}"});
    blocks.push(json!({"type": "small", "text": "Fragen? Telefon 030 000000"}));
    let subject = format!("Willkommen {}", &unique("w")[..8]);
    body = json!({"subject": subject, "text": "", "blocks": blocks});
    app.ok_post(&chef, &format!("signup-mails/{key}"), body)
        .await;
    app.ok_post(&chef, &format!("signup-mails/{key}/test"), json!({}))
        .await;
    let test = app.mail_id(&chef.email, &format!("[Test] {subject}")).await;
    let test_html = app.mail_html(&test).await;
    let (_, v) = detail(&app, &chef, "invitation").await;
    let preview = v["preview"]["html"].as_str().unwrap().to_string();
    app.ok_post(&chef, &format!("signup-mails/{key}/publish"), json!({}))
        .await;

    let (id, email) = app.member("Kim Beispiel").await;
    app.ok_post(&chef, &format!("users/{id}/link"), json!({}))
        .await;
    let id = app.mail_id(&email, &subject).await;
    let html = app.mail_html(&id).await;
    for words in [
        "Willkommen im Team",
        "Knopf ohne Funktion?",
        "Post von",
        "Telefon 030 000000",
        "48 Stunden gültig",
    ] {
        assert!(html.contains(words), "{words}: {html}");
        assert!(test_html.contains(words), "test: {words}");
    }
    assert!(!html.contains("Ihr Zugang ist angelegt") && !html.contains("{{"));
    assert_eq!(without_values(&html, &[]), without_values(&preview, &[]));
    // The link really sets up the sign-in, and the text version has it as well.
    let text = app.mail_text(&id).await;
    let setup = link(&text, "/admin/setup");
    assert!(html.contains(&token(&setup)), "{html}");
    assert!(text.contains("Telefon 030 000000"), "{text}");
}

#[tokio::test]
async fn the_send_report_is_changed_line_by_line_and_goes_out_like_that() {
    let to = unique("report");
    let app = start_with(
        None,
        None,
        &[
            ("NEWSLETTER_SEND_PER_MINUTE", "0"),
            ("NEWSLETTER_REPORT_TO", &to),
        ],
    )
    .await;
    let chef = app.chef().await;
    app.kontakt(&unique("reader"), "subscribed").await;
    let (key, v) = detail(&app, &chef, "send_report").await;
    let mut blocks = v["current"]["blocks"].as_array().unwrap().clone();
    let types: Vec<_> = blocks.iter().map(|b| b["type"].as_str().unwrap()).collect();
    assert!(
        types.contains(&"send_numbers") && types.contains(&"unreachable"),
        "{types:?}"
    );

    let first = format!("Bericht {}", &unique("b")[..8]);
    app.freigeben(&app.newsletter(&first)).await;
    let id = app
        .mail_id(&to, &format!("Versand abgeschlossen: {first}"))
        .await;
    let html = app.mail_html(&id).await;
    assert!(html.contains("ist fertig verschickt"), "{html}");

    for b in blocks.iter_mut() {
        match b["type"].as_str().unwrap() {
            "heading" => b["text"] = json!("Fertig!"),
            "send_numbers" => b["sent"] = json!("Zugestellt"),
            "unreachable" => b["title"] = json!("Bitte prüfen"),
            _ => {}
        }
    }
    let last = blocks.len() - 1;
    blocks[last] =
        json!({"type": "small", "text": "Automatisch verschickt, bitte nicht antworten."});
    let own = json!({"subject": "Raus ist: {{campaign}}", "text": "", "blocks": blocks});
    app.ok_post(&chef, &format!("signup-mails/{key}"), own)
        .await;
    app.ok_post(&chef, &format!("signup-mails/{key}/test"), json!({}))
        .await;
    let test = app.mail_id(&chef.email, "[Test] Raus ist:").await;
    let test = app.mail_html(&test).await;
    assert!(
        test.contains("Bitte prüfen") && test.contains("person@example.test"),
        "{test}"
    );
    app.ok_post(&chef, &format!("signup-mails/{key}/publish"), json!({}))
        .await;

    let second = format!("Bericht {}", &unique("c")[..8]);
    let cid = app.newsletter(&second);
    app.freigeben(&cid).await;
    let id = app.mail_id(&to, &format!("Raus ist: {second}")).await;
    let (html, text) = (app.mail_html(&id).await, app.mail_text(&id).await);
    for words in ["Fertig!", "Zugestellt", "bitte nicht antworten"] {
        assert!(html.contains(words), "{words}: {html}");
        assert!(text.contains(words), "{words}: {text}");
    }
    assert!(html.contains(&format!("/admin/campaigns/{cid}?newsletter=1")));
    // Everybody was reached: no empty list.
    assert!(!html.contains("Bitte prüfen") && !text.contains("Bitte prüfen"));
    assert!(!html.contains("Diese Rückmeldung kommt automatisch") && !html.contains("{{"));
}

#[tokio::test]
async fn the_assistant_changes_team_mails_too() {
    let app = start().await;
    let mut mcp = app.mcp(&[]);
    let (err, text, v) = mcp.werkzeug("signup_mail_read", json!({"kind": "send_report"}));
    assert!(!err && text.contains("{{campaign}}"), "{text}");
    assert!(v["current"]["blocks"].is_array(), "{v}");
    let (err, text, _) = mcp.werkzeug(
        "signup_mail_save",
        json!({"kind": "invitation", "subject": "Hallo", "blocks": [{"type": "text", "text": "Ohne Link"}]}),
    );
    assert!(err && text.contains("Einrichtungslink"), "{text}");
    let (err, text, _) = mcp.werkzeug(
        "signup_mail_save",
        json!({"kind": "invitation", "subject": "Hallo", "blocks": [
            {"type": "text", "text": "Willkommen"}, {"type": "button", "label": "Los", "url": "{{setup_link}}"},
        ]}),
    );
    assert!(!err, "{text}");
    // The numbers of a send belong to its report only.
    let (err, text, _) = mcp.werkzeug(
        "signup_mail_save",
        json!({"kind": "welcome", "subject": "Hallo", "blocks": [{"type": "send_numbers"}]}),
    );
    assert!(err && text.contains("Versandbericht"), "{text}");
}

#[tokio::test]
async fn the_notice_about_an_existing_account_is_changed_and_goes_out_like_that() {
    // Card 7B2A7130: people who already have an account get a notice instead of a setup link.
    let app = start().await;
    let chef = app.chef().await;
    let (key, v) = detail(&app, &chef, "access_notice").await;
    assert_eq!(v["state"], "default", "{v}");
    assert!(
        v["preview"]["text"]
            .as_str()
            .unwrap()
            .contains("Sie haben jetzt auch Zugang"),
        "{v}"
    );
    // Unchanged, the editor shows exactly what goes out: a plain text mail, no heading, no button.
    let mut blocks = v["current"]["blocks"].as_array().unwrap().clone();
    let types: Vec<_> = blocks.iter().map(|b| b["type"].as_str().unwrap()).collect();
    assert!(
        types.iter().all(|t| *t == "page" || *t == "text"),
        "{types:?}"
    );
    let words = |s: &str| {
        s.split_whitespace()
            .map(str::to_string)
            .collect::<Vec<_>>()
    };
    let sent = words(v["preview"]["text"].as_str().unwrap());
    let shown: Vec<_> = blocks
        .iter()
        .filter_map(|b| b["text"].as_str())
        .flat_map(words)
        .collect();
    assert_eq!(shown.len(), sent.len(), "{shown:?} {sent:?}");
    for (shown, sent) in shown.iter().zip(&sent) {
        // A placeholder stands where the sent mail has its value.
        assert!(shown == sent || shown.contains("{{"), "{shown} {sent}");
    }
    let first = blocks.iter().position(|b| b["type"] == "text").unwrap();
    blocks[first]["text"] = json!("Hallo, ein weiterer Zugang wartet auf Sie.\n{{admin_link}}");
    let subject = format!("Neuer Zugang {}", &unique("n")[..8]);
    app.ok_post(
        &chef,
        &format!("signup-mails/{key}"),
        json!({"subject": subject, "text": "", "blocks": blocks}),
    )
    .await;
    app.ok_post(&chef, &format!("signup-mails/{key}/test"), json!({}))
        .await;
    let test = app.mail_id(&chef.email, &format!("[Test] {subject}")).await;
    assert!(
        app.mail_html(&test)
            .await
            .contains("ein weiterer Zugang wartet")
    );
    app.ok_post(&chef, &format!("signup-mails/{key}/publish"), json!({}))
        .await;

    // A person who belongs to a second customer already gets the notice.
    let email = unique("known");
    let other = app
        .ok_post(&chef, "customers", json!({"name": unique("Kunde")}))
        .await["id"]
        .as_u64()
        .unwrap();
    let person = json!({"name": "Mia Muster", "email": email, "roles": ["Adresspflege"]});
    let mut there = person.clone();
    there["send_mail"] = json!(false);
    let (s, v) = app.k_post(&chef, other, "users", there).await;
    assert_eq!(s, 200, "{v}");
    let v = app.ok_post(&chef, "users", person).await;
    assert_eq!(v["vorhanden"], true, "{v}");
    let id = app.mail_id(&email, &subject).await;
    let html = app.mail_html(&id).await;
    assert!(html.contains("ein weiterer Zugang wartet"), "{html}");
    assert!(html.contains("/admin"), "{html}");
}
