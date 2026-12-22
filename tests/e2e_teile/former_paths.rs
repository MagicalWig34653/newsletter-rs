//! Former German paths (card E6D09A52) against the running program with MariaDB and Mailpit: links of mails that
//! are already out, the one-click POST of mail programs and a session from before keep working.

use super::*;

/// The link as a mail from before the paths became English carries it.
fn former(link: &str, english: &str, german: &str) -> String {
    assert!(link.contains(english), "{link}");
    link.replace(english, german)
}

#[tokio::test]
async fn links_of_old_mails_confirm_and_unsubscribe() {
    let app = start().await;
    let email = unique("former-link");
    let confirm = former(&app.signup_link(&email).await, "/confirm", "/bestaetigen");

    // The reader opens the old link and lands on the English page, the token unchanged.
    // A browser follows the redirect (the helper's client does not).
    let page = reqwest::get(&confirm).await.unwrap();
    assert_eq!(page.status(), 200);
    assert_eq!(page.url().path(), "/confirm");
    assert_eq!(
        page.url().query(),
        Some(format!("token={}", token(&confirm)).as_str())
    );
    // A page of an old tab posts to the former API.
    let r = app
        .post_json("/api/bestaetigen", json!({"token": token(&confirm)}))
        .await;
    assert_eq!(r.status(), 200);
    assert_eq!(app.contact(&email).await.status, "subscribed");

    let id = app.mail_id(&email, "Willkommen").await;
    let header = app.mail_headers(&id).await["List-Unsubscribe"][0]
        .as_str()
        .unwrap()
        .trim_matches(['<', '>'])
        .to_string();
    let unsubscribe = former(&header, "/unsubscribe", "/abmelden");
    // One click in the mail program: a plain POST, served directly and not redirected.
    let client = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .unwrap();
    let r = client
        .post(&unsubscribe)
        .header("content-type", "application/x-www-form-urlencoded")
        .body("List-Unsubscribe=One-Click")
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 200);
    assert_eq!(app.contact(&email).await.status, "unsubscribed");
}

#[tokio::test]
async fn a_session_from_before_moves_to_the_english_path() {
    let app = start().await;
    let chef = app.verwalter(&["Verwaltung"]).await;
    let client = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .unwrap();
    let open = |cookie: String| {
        client
            .get(format!("{}/verwaltung/empfaenger", app.base))
            .header("cookie", cookie)
            .send()
    };
    let r = open(format!("nl_verwaltung={}", chef.token)).await.unwrap();
    assert_eq!(r.status(), 307);
    assert_eq!(r.headers()["location"], "/admin/recipients");
    let cookies: Vec<&str> = r
        .headers()
        .get_all("set-cookie")
        .iter()
        .map(|v| v.to_str().unwrap())
        .collect();
    assert!(
        cookies
            .iter()
            .any(|c| c.starts_with(&format!("nl_verwaltung={};", chef.token))
                && c.contains("Path=/admin;")),
        "{cookies:?}"
    );
    assert!(
        cookies
            .iter()
            .any(|c| c.contains("Path=/verwaltung;") && c.contains("Max-Age=0")),
        "{cookies:?}"
    );
    // A dead session is not handed on, the old cookie goes.
    let r = open("nl_verwaltung=weg".into()).await.unwrap();
    let cookies: Vec<_> = r.headers().get_all("set-cookie").iter().collect();
    assert_eq!(cookies.len(), 1, "{cookies:?}");
}

/// `/admin` opened directly: the browser does not send the old cookie there, so the page asks the former path.
#[tokio::test]
async fn a_page_under_the_english_path_can_fetch_a_session_from_before() {
    let app = start().await;
    let chef = app.verwalter(&["Verwaltung"]).await;
    let r = app
        .http
        .get(format!("{}/verwaltung/move-session", app.base))
        .header("cookie", format!("nl_verwaltung={}", chef.token))
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 204);
    let cookies: Vec<&str> = r
        .headers()
        .get_all("set-cookie")
        .iter()
        .map(|v| v.to_str().unwrap())
        .collect();
    assert!(
        cookies
            .iter()
            .any(|c| c.starts_with(&format!("nl_verwaltung={};", chef.token))
                && c.contains("Path=/admin;")),
        "{cookies:?}"
    );
}
