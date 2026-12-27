//! Domain check for new addresses (card 103686A2) with the program as a process: every way an address comes in,
//! against a fake DNS.

use super::senders::fake_net;
use super::*;

const TYPO: &str = "mia@gmial.example";
const TYPO_HINT: &str = "Die Domain gmial.example gibt es nicht. Bitte die Schreibweise prüfen.";
const NO_MAIL_HINT: &str = "Die Domain nomail.example nimmt keine E-Mails an.";

async fn dns() -> String {
    fake_net::dns(&[
        ("MX praxis.example", &["10 mx.praxis.example"]),
        ("MX nomail.example", &["0 ."]),
    ])
    .await
    .to_string()
}

async fn with_dns() -> App {
    let dns = dns().await;
    start_with(None, None, &[("NEWSLETTER_DNS_SERVER", &dns)]).await
}

async fn stored(app: &App, email: &str) -> bool {
    app.store.contact_by_email(email).await.is_ok()
}

#[tokio::test]
async fn signup_page_refuses_a_mistyped_domain_and_takes_the_corrected_one() {
    let app = with_dns().await;
    let r = app
        .post_json(
            "/api/subscribe",
            json!({"email": TYPO, "einwilligung": true}),
        )
        .await;
    assert_eq!(r.status(), 422);
    let v: Value = r.json().await.unwrap();
    assert_eq!(v, json!({"fehler": TYPO_HINT, "feld": "email"}));
    assert!(!stored(&app, TYPO).await);
    assert_eq!(app.mail_anzahl(TYPO).await, 0);

    app.subscribe("mia@praxis.example").await;
}

#[tokio::test]
async fn an_opt_in_form_and_the_website_server_refuse_it_too() {
    let dns = fake_net::dns(&[]).await.to_string();
    let key = "website-schluessel-nur-fuer-tests-0123456789";
    let app = start_with(
        None,
        None,
        &[
            ("NEWSLETTER_DNS_SERVER", &dns),
            ("NEWSLETTER_WEBSITE_KEY", key),
        ],
    )
    .await;
    let chef = app.chef().await;
    for (name, integration) in [("Fuss", "domain"), ("Kontakt", "php")] {
        app.ok_post(
            &chef,
            "ways",
            json!({"name": name, "integration": integration}),
        )
        .await;
    }
    sqlx::query("UPDATE optin_ways SET published = TRUE, bot_protection = 'none'")
        .execute(app.store.pool())
        .await
        .unwrap();
    let id = |name: &'static str| {
        sqlx::query_scalar::<_, String>("SELECT public_id FROM optin_ways WHERE name = ?")
            .bind(name)
            .fetch_one(app.store.pool())
    };

    let r = app
        .post_json(
            &format!("/api/ways/{}", id("Fuss").await.unwrap()),
            json!({"email": TYPO, "consent": true}),
        )
        .await;
    assert_eq!(r.status(), 422);
    let v: Value = r.json().await.unwrap();
    assert_eq!(
        (v["message"].as_str(), v["field"].as_str()),
        (Some(TYPO_HINT), Some("email")),
        "{v}"
    );

    for (path, body) in [
        (
            "/api/website/forms",
            json!({"form_id": id("Kontakt").await.unwrap(), "reader_ip": "198.51.100.70",
                   "email": TYPO, "consent": true}),
        ),
        (
            "/api/website/subscribe",
            json!({"reader_ip": "198.51.100.70", "email": TYPO, "consent": true}),
        ),
    ] {
        let body = body.to_string();
        let now = chrono::Utc::now().timestamp();
        let r = app
            .http
            .post(format!("{}{path}", app.base))
            .header("x-newsletter-time", now.to_string())
            .header(
                "x-newsletter-signature",
                newsletter::website::signature(key, now, body.as_bytes()),
            )
            .body(body)
            .send()
            .await
            .unwrap();
        let status = r.status();
        let v: Value = r.json().await.unwrap();
        // Without a Turnstile secret the plain website way already stops at the bot protection: the domain is asked
        // about only after it.
        if path == "/api/website/forms" {
            assert_eq!(status, 422, "{v}");
            assert_eq!(v["message"], TYPO_HINT, "{v}");
        } else {
            assert!(!v.to_string().contains(TYPO_HINT), "{v}");
        }
    }
    assert!(!stored(&app, TYPO).await);
}

#[tokio::test]
async fn administration_refuses_adding_and_changing_to_such_a_domain() {
    let app = with_dns().await;
    let chef = app.chef().await;
    for (email, hint) in [(TYPO, TYPO_HINT), ("mia@nomail.example", NO_MAIL_HINT)] {
        let (s, v) = app
            .v_post(&chef, "recipients", json!({"email": email}))
            .await;
        assert_eq!((s, v), (422, json!({"fehler": hint, "feld": "email"})));
        assert!(!stored(&app, email).await);
        assert_eq!(app.mail_anzahl(email).await, 0);
    }
    let added = app
        .ok_post(&chef, "recipients", json!({"email": "ben@praxis.example"}))
        .await;
    let id = added["id"].as_u64().unwrap();
    let (s, v) = app
        .v_post(
            &chef,
            &format!("recipients/{id}/address"),
            json!({"email": TYPO}),
        )
        .await;
    assert_eq!((s, v), (422, json!({"fehler": TYPO_HINT, "feld": "email"})));
    assert!(stored(&app, "ben@praxis.example").await);
    assert!(!stored(&app, TYPO).await);
}

// The assistant answers on this thread while the fake DNS has to keep running.
#[tokio::test(flavor = "multi_thread")]
async fn assistant_refuses_adding_and_changing_to_such_a_domain() {
    let dns = dns().await;
    let app = start().await;
    // The assistant is a process of its own here and asks the same fake DNS.
    let mut mcp = app.mcp(&[("NEWSLETTER_DNS_SERVER", &dns)]);
    let (err, text, _) = mcp.werkzeug("contact_add", json!({"email": TYPO}));
    assert!(err && text.contains(TYPO_HINT), "{text}");
    assert!(!stored(&app, TYPO).await);
    let (err, text, _) = mcp.werkzeug("contact_add", json!({"email": "ben@praxis.example"}));
    assert!(!err, "{text}");
    let (err, text, _) = mcp.werkzeug(
        "contact_change_address",
        json!({"email": "ben@praxis.example", "new_email": "ben@nomail.example"}),
    );
    assert!(err && text.contains(NO_MAIL_HINT), "{text}");
    assert_eq!(app.mail_anzahl("ben@nomail.example").await, 0);
}

#[tokio::test]
async fn import_preview_lists_the_rows_and_still_takes_them() {
    let app = with_dns().await;
    let chef = app.chef().await;
    let csv = "Email Address,CONFIRM_TIME\nmia@gmial.example,2024-07-01 12:00:00\n\
               ben@praxis.example,2024-07-01 12:00:00\nida@nomail.example,2024-07-01 12:00:00\n";
    for ausfuehren in [false, true] {
        let v = app
            .ok_post(
                &chef,
                "import",
                json!({"dateien": [{"art": "angemeldet", "name": "subscribed.csv", "inhalt": csv}],
                       "ausfuehren": ausfuehren}),
            )
            .await;
        assert_eq!(
            v["domain_doubts"],
            json!([
                {"datei": "subscribed.csv", "zeile": 2, "adresse": "m…@gmial.example",
                 "grund": "Die Domain gmial.example gibt es nicht."},
                {"datei": "subscribed.csv", "zeile": 4, "adresse": "i…@nomail.example",
                 "grund": "Die Domain nomail.example nimmt keine E-Mails an."},
            ]),
            "{v}"
        );
        assert_eq!(v["neu"]["subscribed"], 3, "{v}");
        assert!(
            v["text"].as_str().unwrap().contains("m…@gmial.example"),
            "{v}"
        );
    }
    assert!(stored(&app, TYPO).await);
}
