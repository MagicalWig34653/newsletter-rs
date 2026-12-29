//! A signup through a form with a tag also signs up for the newsletter (card C4B59ABC): also for somebody who still
//! holds the tag with its proof but no longer has the newsletter. The confirmation mail stays mandatory.

use super::*;

#[tokio::test]
async fn tag_form_signup_subscribes_a_person_who_only_kept_the_tag() {
    let app = start_with(None, None, &[("NEWSLETTER_SEND_PER_MINUTE", "0")]).await;
    let mut mcp = app.mcp(&[]);
    let (err, text, _) = mcp.werkzeug("tag_speichern", json!({"name": "Shop"}));
    assert!(!err, "{text}");
    let (err, text, way) = mcp.werkzeug(
        "optin_way_save",
        json!({"name": "Shop", "tag": "Shop", "integration": "domain"}),
    );
    assert!(!err, "{text}");
    let action = format!(
        "{}/api/ways/{}",
        app.base,
        way["public_id"].as_str().unwrap()
    );
    let email = unique("tag-only");
    let (err, text, _) = mcp.werkzeug("optin_way_test", json!({"way": "Shop", "email": email}));
    assert!(!err, "{text}");
    let subject = "Bitte bestätigen Sie Ihre Newsletter-Anmeldung";
    let sign_up_and_confirm = async || {
        let before = app.mail_anzahl(&email).await;
        let r = app
            .http
            .post(&action)
            .header("content-type", "text/plain")
            .body(json!({"email": email, "consent": true}).to_string())
            .send()
            .await
            .unwrap();
        assert_eq!(r.status(), 200);
        for _ in 0..100 {
            if app.mail_anzahl(&email).await > before {
                break;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        assert!(
            app.mail_anzahl(&email).await > before,
            "no confirmation mail after the signup through the form"
        );
        let id = app.mail_id(&email, subject).await;
        let l = link(&app.mail_text(&id).await, "/confirm");
        // As the page behind the link does it: it runs the bot protection and sends the confirmation itself.
        let tok = token(&l);
        let page: Value = app
            .get(&format!("/api/confirm?token={tok}"))
            .await
            .json()
            .await
            .unwrap();
        let sitekey = page["check"]["sitekey"].as_str().unwrap();
        let answer = crate::confirm_link::solved(&app, &app.base, sitekey).await;
        let r = app
            .post_json("/api/confirm", json!({"token": tok, "protection": answer}))
            .await;
        assert_eq!(r.status(), 200);
    };
    sign_up_and_confirm().await;
    assert_eq!(app.contact(&email).await.status, "subscribed");

    // Staff take the newsletter away as set by mistake: the tag and its proof stay.
    let (err, text, _) = mcp.werkzeug(
        "tag_setzen",
        json!({"email": email, "newsletter_tag": true, "aktiv": false, "reason": "wrong"}),
    );
    assert!(!err, "{text}");
    assert_eq!(app.contact(&email).await.status, "ohne");
    // One confirmation mail per address in 15 minutes: the first one is long ago.
    sqlx::query("DELETE FROM notify_log")
        .execute(app.store.pool())
        .await
        .unwrap();

    sign_up_and_confirm().await;
    assert_eq!(app.contact(&email).await.status, "subscribed");
}
