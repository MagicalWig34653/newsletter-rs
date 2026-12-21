//! A person without an invitation mail, and resetting an access (card A47DE3A2), against the running program.

use super::anmeldung::{Browser, browser};
use super::*;

const FIRST: &str = "Blauer-Kranich-am-Teich-7";
const SECOND: &str = "Gruene-Wiese-hinterm-Haus-9";

/// Uses a setup link to set a password; returns the status and the answer.
async fn set_password(app: &App, ip: &str, token: &str, password: &str) -> (u16, Value) {
    let r = browser(app, ip)
        .post(
            "einrichten/passwort",
            json!({"token": token, "passwort": password}),
        )
        .await;
    (r.status, r.v)
}

/// Whether the password is still accepted (a new device then asks for the mail code, which is also "accepted").
async fn password_accepted(app: &App, ip: &str, email: &str, password: &str) -> bool {
    let mut b: Browser = browser(app, ip);
    b.anmelden(email, password).await.status == 200
}

async fn link_of(app: &App, link: &str) -> Value {
    let r = browser(app, "10.20.0.99")
        .get(&format!("einrichten?token={}", token(link)))
        .await;
    assert_eq!(r.status, 200, "{}", r.v);
    r.v
}

async fn start_app() -> App {
    start_with(None, None, &[("NEWSLETTER_TRUSTED_PROXIES", "127.0.0.1")]).await
}

async fn person_id(app: &App, email: &str) -> u64 {
    sqlx::query_scalar("SELECT id FROM users WHERE email = ?")
        .bind(email)
        .fetch_one(app.store.pool())
        .await
        .unwrap()
}

#[tokio::test]
async fn access_person_without_mail_gets_a_link_to_hand_over() {
    let app = start_app().await;
    let chef = app.chef().await;
    let email = unique("handover");

    // No mail goes out, so nothing has to be confirmed; the link comes back once.
    let (s, v) = app
        .v_post_roh(
            &chef,
            "benutzer",
            json!({"name": "Mia Muster", "email": email, "gruppen": ["Adresspflege"], "send_mail": false}),
        )
        .await;
    assert_eq!(s, 200, "{v}");
    let first = v["link"].as_str().expect("link").to_string();
    assert!(first.contains("/verwaltung/einrichten?token="), "{first}");
    let id = person_id(&app, &email).await;
    let (_, page) = app.v_get(&chef, &format!("people/{id}")).await;
    assert_eq!(page["person"]["set_up"], false, "{page}");

    // Lost it: the page shows a new one.
    let (s, v) = app
        .v_post(&chef, &format!("people/{id}/setup-link"), json!({}))
        .await;
    assert_eq!(s, 200, "{v}");
    assert_eq!(v["valid_hours"], 48, "{v}");
    let again = v["link"].as_str().expect("link").to_string();
    assert_ne!(again, first);
    assert_eq!(link_of(&app, &again).await["replaces_access"], false);
    // The rule: one change, one row in the log.
    let shown: (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM audit_log WHERE action = 'benutzer.link_shown' AND object_id = ?",
    )
    .bind(id)
    .fetch_one(app.store.pool())
    .await
    .unwrap();
    assert_eq!(shown.0, 1, "one row for the link shown");

    tokio::time::sleep(Duration::from_millis(500)).await;
    assert_eq!(app.mail_count(&email).await, 0, "no mail");

    let (s, v) = set_password(&app, "10.20.0.1", &token(&again), FIRST).await;
    assert_eq!(s, 200, "{v}");
    // Once set up, nobody else gets a link into this account.
    let (s, v) = app
        .v_post(&chef, &format!("people/{id}/setup-link"), json!({}))
        .await;
    assert_eq!(s, 409, "{v}");
    assert!(v.get("link").is_none(), "{v}");
}

#[tokio::test]
async fn access_link_to_hand_over_has_limits() {
    let app = start_app().await;
    let chef = app.chef().await;
    let admin = app.verwalter(&["Verwaltung"]).await;
    let setup_link = async |w: &Verwalter, email: &str| {
        let id = person_id(&app, email).await;
        app.v_post(w, &format!("people/{id}/setup-link"), json!({}))
            .await
    };

    // With one customer every administration may edit every account, but not take over one that may do more.
    let boss = unique("boss");
    let v = app
        .ok_post(
            &chef,
            "benutzer",
            json!({"name": "Bo", "email": boss, "gruppen": ["Verwaltung"], "send_mail": false}),
        )
        .await;
    assert!(v["link"].is_string(), "{v}");
    let id = person_id(&app, &boss).await;
    app.ok_post(
        &chef,
        &format!("people/{id}/manages-all"),
        json!({"on": true}),
    )
    .await;
    let (s, v) = setup_link(&admin, &boss).await;
    assert!(s >= 400 && v.get("link").is_none(), "{s} {v}");

    // Not for yourself, not for a locked person.
    let (s, v) = setup_link(&admin, &admin.email).await;
    assert!(s >= 400 && v.get("link").is_none(), "{s} {v}");
    let locked = unique("locked");
    app.ok_post(
        &chef,
        "benutzer",
        json!({"name": "Lo", "email": locked, "gruppen": ["Adresspflege"], "send_mail": false}),
    )
    .await;
    let id = person_id(&app, &locked).await;
    app.ok_post(&chef, &format!("benutzer/{id}/sperren"), json!({}))
        .await;
    let (s, v) = setup_link(&chef, &locked).await;
    assert!(s >= 400 && v.get("link").is_none(), "{s} {v}");
}

#[tokio::test]
async fn access_reset_replaces_password_and_passkeys_only_when_used() {
    let app = start_app().await;
    let chef = app.chef().await;
    let email = unique("reset");
    let v = app
        .ok_post(
            &chef,
            "benutzer",
            json!({"name": "Rika", "email": email, "gruppen": ["Adresspflege"], "send_mail": false}),
        )
        .await;
    let (s, v) = set_password(
        &app,
        "10.21.0.1",
        &token(v["link"].as_str().expect("link")),
        FIRST,
    )
    .await;
    assert_eq!(s, 200, "{v}");
    let id = person_id(&app, &email).await;
    sqlx::query(
        "INSERT INTO passkeys (user_id, credential_id, public_key, name, created_at) \
         VALUES (?, 'old-passkey', 'x', 'Altes Handy', NOW(3))",
    )
    .bind(id)
    .execute(app.store.pool())
    .await
    .unwrap();

    // A mail goes out, so the server asks first.
    let (s, v) = app
        .v_post_roh(&chef, &format!("benutzer/{id}/link"), json!({}))
        .await;
    assert_eq!(s, 428, "{v}");
    app.ok_post(&chef, &format!("benutzer/{id}/link"), json!({}))
        .await;
    let link = app
        .mail_mit_link(&email, "Neuer Zugangslink", "/verwaltung/einrichten", false)
        .await;
    assert!(
        password_accepted(&app, "10.21.0.2", &email, FIRST).await,
        "old access holds until the link is used"
    );
    assert_eq!(link_of(&app, &link).await["replaces_access"], true);

    let (s, v) = set_password(&app, "10.21.0.3", &token(&link), SECOND).await;
    assert_eq!(s, 200, "{v}");
    assert!(!password_accepted(&app, "10.21.0.4", &email, FIRST).await);
    assert!(password_accepted(&app, "10.21.0.5", &email, SECOND).await);
    let passkeys: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM passkeys WHERE user_id = ?")
        .bind(id)
        .fetch_one(app.store.pool())
        .await
        .unwrap();
    assert_eq!(passkeys, 0, "old passkeys are gone");
}

#[tokio::test]
async fn access_mail_that_does_not_go_out_is_said() {
    // Nothing listens on port 1: every mail fails.
    let app = start_with(
        None,
        Some("127.0.0.1:1".into()),
        &[("NEWSLETTER_TRUSTED_PROXIES", "127.0.0.1")],
    )
    .await;
    let chef = app.chef().await;
    let email = unique("nomail");
    let v = app
        .ok_post(
            &chef,
            "benutzer",
            json!({"name": "Nico", "email": email, "gruppen": ["Adresspflege"]}),
        )
        .await;
    assert_eq!(v["mail_sent"], false, "{v}");
    assert!(v.get("link").is_none(), "{v}");
    let id = person_id(&app, &email).await;
    let (s, v) = app
        .v_post(&chef, &format!("benutzer/{id}/link"), json!({}))
        .await;
    assert_eq!(s, 502, "{v}");
    assert_eq!(
        v["fehler"], "Die E-Mail konnte nicht verschickt werden. Bitte den Mailserver prüfen.",
        "{v}"
    );
}

#[tokio::test]
async fn access_assistant_creates_and_resets_but_never_shows_the_link() {
    let app = start_app().await;
    let mut mcp = app.mcp(&[]);
    let email = unique("assistant");

    let (err, text, d) = mcp.werkzeug(
        "person_create",
        json!({"email": email, "name": "Ada", "newsletter": "Standard", "groups": ["Adresspflege"],
               "send_invitation": false}),
    );
    assert!(!err, "{text}");
    assert!(
        !format!("{text}{d}").contains("token="),
        "the link never goes through the chat: {text} {d}"
    );
    assert_eq!(app.mail_count(&email).await, 0, "no mail");

    // Nothing to reset yet; the invitation can follow.
    let (err, text, _) = mcp.werkzeug(
        "person_access",
        json!({"email": email, "action": "reset_access"}),
    );
    assert!(err, "{text}");
    let (err, text, _) = mcp.werkzeug(
        "person_access",
        json!({"email": email, "action": "send_setup_link"}),
    );
    assert!(!err, "{text}");
    let invite = app
        .mail_mit_link(&email, "Ihr Zugang", "/verwaltung/einrichten", false)
        .await;
    let (s, v) = set_password(&app, "10.22.0.1", &token(&invite), FIRST).await;
    assert_eq!(s, 200, "{v}");

    let (err, text, _) = mcp.werkzeug(
        "person_access",
        json!({"email": email, "action": "send_setup_link"}),
    );
    assert!(err && text.contains("reset_access"), "{text}");
    let (err, text, d) = mcp.werkzeug(
        "person_access",
        json!({"email": email, "action": "reset_access"}),
    );
    assert!(!err, "{text}");
    assert!(!format!("{text}{d}").contains("token="), "{text} {d}");
    app.mail_mit_link(&email, "Neuer Zugangslink", "/verwaltung/einrichten", false)
        .await;
}
