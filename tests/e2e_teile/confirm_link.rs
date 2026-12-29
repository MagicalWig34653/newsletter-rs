//! The link in the confirmation mail (card 8C22F95F): the page that somebody sees confirms by itself, without
//! JavaScript a button stays, a second opening says "already signed up", and the proof keeps how it was confirmed.

use super::*;

async fn pending_link(app: &App, email: &str) -> String {
    app.signup_link(email).await
}

async fn method(app: &App, email: &str) -> Option<String> {
    sqlx::query_scalar(
        "SELECT a.confirm_method FROM abos a JOIN contacts c ON c.id = a.contact_id WHERE c.email = ?",
    )
    .bind(email)
    .fetch_one(app.store.pool())
    .await
    .unwrap()
}

#[tokio::test]
async fn confirm_link_opened_twice_says_already_signed_up_and_keeps_the_method() {
    let app = start().await;
    let email = unique("twice");
    let tok = token(&pending_link(&app, &email).await);
    let r = app
        .post_json("/api/confirm", json!({"token": tok, "by_link": true}))
        .await;
    assert_eq!(r.status(), 200);
    assert_eq!(method(&app, &email).await.as_deref(), Some("link"));

    let r = app.get(&format!("/api/confirm?token={tok}")).await;
    assert_eq!(r.status(), 200, "a used link is not invalid");
    assert_eq!(r.json::<Value>().await.unwrap()["already"], true);
    let r = app.post_json("/api/confirm", json!({"token": tok})).await;
    assert_eq!(r.status(), 200);
    assert_eq!(method(&app, &email).await.as_deref(), Some("link"));
    assert_eq!(app.get("/api/confirm?token=unknown").await.status(), 404);
}

#[tokio::test]
async fn confirm_link_without_javascript_keeps_a_button() {
    let app = start().await;
    let email = unique("nojs");
    let l = pending_link(&app, &email).await;
    let path = format!("/confirm?token={}", token(&l));
    let page = app.get(&path).await.text().await.unwrap();
    assert!(
        page.contains("<noscript>") && page.contains("method=\"post\""),
        "{page}"
    );
    // Fetching the page confirms nobody.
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
