//! The link in the confirmation mail (card 8C22F95F): the page confirms by itself once the bot protection passed, a
//! fetch alone confirms nobody, a button stays for whoever the check does not serve, a second opening says "already
//! signed up", and the proof keeps how it was confirmed.

use super::*;

async fn method(app: &App, email: &str) -> Option<String> {
    sqlx::query_scalar(
        "SELECT a.confirm_method FROM abos a JOIN contacts c ON c.id = a.contact_id WHERE c.email = ?",
    )
    .bind(email)
    .fetch_one(app.store.pool())
    .await
    .unwrap()
}

/// What the page behind the link learns about the link.
async fn opened(app: &App, tok: &str) -> Value {
    let r = app.get(&format!("/api/confirm?token={tok}")).await;
    assert_eq!(r.status(), 200);
    r.json().await.unwrap()
}

async fn widget(app: &App, origin: &str, path: &str, body: Value) -> reqwest::Response {
    app.http
        .post(format!("{}{path}", app.base))
        .header("origin", origin)
        .json(&body)
        .send()
        .await
        .unwrap()
}

/// Solves the task of the bot protection as the widget on a page of `origin` does.
pub(crate) async fn solved(app: &App, origin: &str, sitekey: &str) -> String {
    let r = widget(
        app,
        origin,
        "/protection/v1/challenge",
        json!({"sitekey": sitekey, "action": "signup"}),
    )
    .await;
    assert_eq!(r.status(), 200);
    let task: Value = r.json().await.unwrap();
    let challenge = task["challenge"].as_str().unwrap().to_string();
    let bits = task["bits"].as_u64().unwrap() as u32;
    let nonce = (0..)
        .find(|&n| verification::leading_zero_bits(&challenge, n) >= bits)
        .unwrap();
    let wait = task["min_age_ms"].as_u64().unwrap_or_default() + 100;
    tokio::time::sleep(std::time::Duration::from_millis(wait)).await;
    let r = widget(
        app,
        origin,
        "/protection/v1/solve",
        json!({"challenge": challenge, "nonce": nonce}),
    )
    .await;
    let solved: Value = r.json().await.unwrap();
    solved["token"].as_str().unwrap().to_string()
}

fn sitekey(opened: &Value) -> String {
    opened["check"]["sitekey"].as_str().unwrap().to_string()
}

#[tokio::test]
async fn confirm_link_is_confirmed_by_the_passed_check_and_twice_says_already() {
    let app = start().await;
    let email = unique("check");
    let tok = token(&app.signup_link(&email).await);

    // Fetching the page and what it asks confirms nobody.
    let first = opened(&app, &tok).await;
    opened(&app, &tok).await;
    assert_eq!(app.contact(&email).await.status, "pending");

    // Nobody switched the bot protection on: the confirmation page has it anyway.
    let answer = solved(&app, &app.base, &sitekey(&first)).await;
    let r = app
        .post_json("/api/confirm", json!({"token": tok, "protection": answer}))
        .await;
    assert_eq!(r.status(), 200);
    assert_eq!(app.contact(&email).await.status, "subscribed");
    assert_eq!(method(&app, &email).await.as_deref(), Some("check"));

    assert_eq!(opened(&app, &tok).await["already"], true);
    let r = app.post_json("/api/confirm", json!({"token": tok})).await;
    assert_eq!(r.status(), 200, "a used link is not invalid");
    assert_eq!(
        r.json::<Value>().await.unwrap()["ergebnis"],
        "schon-bestaetigt"
    );
    assert_eq!(method(&app, &email).await.as_deref(), Some("check"));
    assert_eq!(app.get("/api/confirm?token=unknown").await.status(), 404);
}

#[tokio::test]
async fn confirm_link_refuses_an_automatic_confirmation_without_a_valid_check() {
    let app = start().await;
    let email = unique("refused");
    let tok = token(&app.signup_link(&email).await);
    let page = opened(&app, &tok).await;

    let r = app
        .post_json(
            "/api/confirm",
            json!({"token": tok, "protection": "made-up"}),
        )
        .await;
    assert_eq!(r.status(), 422);
    assert_eq!(app.contact(&email).await.status, "pending");

    // A browser that says it is driven by a program gets no task; the page then keeps its button.
    let r = widget(
        &app,
        &app.base,
        "/protection/v1/challenge",
        json!({"sitekey": sitekey(&page), "action": "signup", "automation": true}),
    )
    .await;
    assert_eq!(r.status(), 403);

    // The button works without the check, and the proof says so.
    let r = app.post_json("/api/confirm", json!({"token": tok})).await;
    assert_eq!(r.status(), 200);
    assert_eq!(method(&app, &email).await.as_deref(), Some("button"));
}

#[tokio::test]
async fn confirm_link_without_javascript_keeps_a_button() {
    let app = start().await;
    let email = unique("nojs");
    let l = app.signup_link(&email).await;
    let path = format!("/confirm?token={}", token(&l));
    let page = app.get(&path).await.text().await.unwrap();
    assert!(
        page.contains("<noscript>") && page.contains("method=\"post\""),
        "{page}"
    );
    assert_eq!(app.contact(&email).await.status, "pending");

    let url = format!("{}{path}", app.base);
    let r = app.http.post(&url).send().await.unwrap();
    assert_eq!(r.status(), 200);
    assert!(r.text().await.unwrap().contains("Sie sind angemeldet"));
    assert_eq!(app.contact(&email).await.status, "subscribed");
    assert_eq!(method(&app, &email).await.as_deref(), Some("button"));

    let r = app.http.post(&url).send().await.unwrap();
    assert_eq!(r.status(), 200);
    assert!(r.text().await.unwrap().contains("schon angemeldet"));
}

#[tokio::test]
async fn confirm_link_on_the_customers_own_domain_runs_the_check_there() {
    let app = start().await;
    let email = unique("domain");
    let tok = token(&app.signup_link(&email).await);
    sqlx::query(
        "INSERT INTO customer_hosts (host, mandant_id, created_at) \
         SELECT 'news.example.test', mandant_id, NOW(3) FROM contacts WHERE email = ?",
    )
    .bind(&email)
    .execute(app.store.pool())
    .await
    .unwrap();
    // The check reads new domains every ten seconds.
    tokio::time::sleep(std::time::Duration::from_secs(11)).await;
    let page = opened(&app, &tok).await;
    let answer = solved(&app, "https://news.example.test", &sitekey(&page)).await;
    let r = app
        .post_json("/api/confirm", json!({"token": tok, "protection": answer}))
        .await;
    assert_eq!(r.status(), 200);
    assert_eq!(method(&app, &email).await.as_deref(), Some("check"));
}

/// A changed address uses the same page behind its link: it confirms by itself too. It has no subscription of its
/// own, so no way is recorded and a second opening calls the link invalid.
#[tokio::test]
async fn confirm_link_of_a_changed_address_confirms_by_itself_too() {
    let app = start().await;
    let old = unique("before");
    let new = unique("after");
    let first = token(&app.signup_link(&old).await);
    let r = app.post_json("/api/confirm", json!({"token": first})).await;
    assert_eq!(r.status(), 200);
    let mut mcp = app.mcp(&[]);
    let (err, text, _) = mcp.werkzeug(
        "contact_change_address",
        json!({"email": old, "new_email": new}),
    );
    assert!(!err, "{text}");
    let id = app.mail_id(&new, "Bitte bestätigen").await;
    let tok = token(&link(&app.mail_text(&id).await, "/confirm"));
    let page = opened(&app, &tok).await;
    let answer = solved(&app, &app.base, &sitekey(&page)).await;
    let r = app
        .post_json("/api/confirm", json!({"token": tok, "protection": answer}))
        .await;
    assert_eq!(r.status(), 200);
    assert_eq!(app.contact(&new).await.status, "subscribed");
    assert_eq!(
        app.get(&format!("/api/confirm?token={tok}")).await.status(),
        404
    );
}
