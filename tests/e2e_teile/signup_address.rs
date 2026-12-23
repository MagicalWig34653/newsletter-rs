//! Changing the address of a newsletter's signup page (card 088F4FEA), against the running program with MariaDB
//! and Mailpit: former addresses keep working for good, and the page stays reachable on the own domain.

use super::*;

const HOST: &str = "news.beispielverein.example.test";

fn no_redirect() -> reqwest::Client {
    reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .unwrap()
}

impl App {
    async fn listed(&self, w: &Verwalter, id: u64) -> Value {
        let (s, v) = self.v_get(w, "customers").await;
        assert_eq!(s, 200, "{v}");
        v["mandanten"]
            .as_array()
            .unwrap()
            .iter()
            .find(|m| m["id"] == id)
            .unwrap()
            .clone()
    }

    async fn save_newsletter(
        &self,
        w: &Verwalter,
        id: u64,
        name: &str,
        address: &str,
    ) -> (u16, Value) {
        self.v_post(
            w,
            &format!("customers/{id}"),
            json!({"name": name, "address": address}),
        )
        .await
    }

    async fn contact_of(&self, newsletter: u64, email: &str) -> String {
        self.store
            .fuer(newsletter)
            .contact_by_email(email)
            .await
            .unwrap()
            .status
    }

    async fn status_on(&self, host: &str, path: &str) -> u16 {
        no_redirect()
            .get(format!("{}{path}", self.base))
            .header("host", host)
            .send()
            .await
            .unwrap()
            .status()
            .as_u16()
    }
}

#[tokio::test]
async fn signup_address_changes_and_former_addresses_keep_working() {
    let app = start_with(
        None,
        None,
        &[
            ("NEWSLETTER_LINK_CHECK_LOCAL", "on"),
            ("NEWSLETTER_TRUSTED_PROXIES", "127.0.0.1"),
        ],
    )
    .await;
    let chef = app.verwalter(&["Verwaltung"]).await;
    let (s, a) = app
        .v_post(&chef, "customers", json!({"name": "Beispielverein"}))
        .await;
    assert_eq!(s, 200, "{a}");
    let id = a["id"].as_u64().unwrap();
    let (s, a) = app
        .k_post(
            &chef,
            id,
            "mail-servers",
            app.ms_eingabe("Beispielverein", "verein@example.test", true),
        )
        .await;
    assert_eq!(s, 200, "{a}");

    // A mail that is already out before the change.
    let early = unique("early");
    let r = app
        .post_json(
            "/api/subscribe",
            json!({"email": early, "einwilligung": true, "kunde": "beispielverein"}),
        )
        .await;
    assert_eq!(r.status(), 200);
    let early_link = link(
        &app.mail_text(&app.mail_id(&early, "Bitte bestätigen Sie").await)
            .await,
        "/c/beispielverein/confirm",
    );

    let (s, a) = app
        .save_newsletter(&chef, id, "Beispielverein", "verein-sued")
        .await;
    assert_eq!(s, 200, "{a}");
    let m = app.listed(&chef, id).await;
    assert_eq!(m["kennung"], "verein-sued", "{m}");
    assert_eq!(
        m["anmeldeseite"],
        format!("{}/c/verein-sued/subscribe", app.base)
    );
    assert_eq!(m["former_addresses"], json!(["beispielverein"]));
    assert_eq!(
        app.get("/c/verein-sued/subscribe").await.status(),
        200,
        "new address"
    );

    // Opening a former address leads to the current one, the token unchanged.
    let r = no_redirect().get(&early_link).send().await.unwrap();
    assert_eq!(r.status(), 307);
    assert_eq!(
        r.headers()["location"],
        format!("/c/verein-sued/confirm?token={}", token(&early_link))
    );
    let r = app
        .post_json("/api/confirm", json!({"token": token(&early_link)}))
        .await;
    assert_eq!(r.status(), 200);
    assert_eq!(app.contact_of(id, &early).await, "subscribed");

    // One click of a mail program on the former address: served directly, not redirected.
    let welcome = app.mail_id(&early, "Willkommen").await;
    let header = app.mail_headers(&welcome).await["List-Unsubscribe"][0]
        .as_str()
        .unwrap()
        .trim_matches(['<', '>'])
        .to_string();
    let former = header.replace("/c/verein-sued/", "/c/beispielverein/");
    let r = no_redirect()
        .post(&former)
        .header("content-type", "application/x-www-form-urlencoded")
        .body("List-Unsubscribe=One-Click")
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 200, "{former}");
    assert_eq!(app.contact_of(id, &early).await, "unsubscribed");

    // A page of an old tab still names the former address; new mails carry the new one.
    let late = unique("late");
    let r = app
        .post_json(
            "/api/subscribe",
            json!({"email": late, "einwilligung": true, "kunde": "beispielverein"}),
        )
        .await;
    assert_eq!(r.status(), 200);
    link(
        &app.mail_text(&app.mail_id(&late, "Bitte bestätigen Sie").await)
            .await,
        "/c/verein-sued/confirm",
    );

    // Own domain: the signup page is reached there, and the change of the address leaves it as it is.
    let (s, a) = app
        .k_post(
            &chef,
            id,
            "link-address",
            json!({"mode": "subdomain", "host": HOST}),
        )
        .await;
    assert_eq!(s, 200, "{a}");
    let own = format!("https://{HOST}/subscribe");
    assert_eq!(app.listed(&chef, id).await["anmeldeseite"], own);
    let (s, a) = app
        .save_newsletter(&chef, id, "Beispielverein", "beispielverein")
        .await;
    assert_eq!(s, 200, "back to a former one: {a}");
    let m = app.listed(&chef, id).await;
    assert_eq!(m["anmeldeseite"], own, "{m}");
    assert_eq!(m["former_addresses"], json!(["verein-sued"]));
    assert_eq!(app.status_on(HOST, "/subscribe").await, 200);
}

#[tokio::test]
async fn signup_address_is_checked_and_never_handed_to_another_newsletter() {
    let app = start().await;
    let chef = app.verwalter(&["Verwaltung"]).await;
    let create = async |body: Value| app.v_post(&chef, "customers", body).await;
    let (s, a) = create(json!({"name": "Beispielverein", "address": "verein-sued"})).await;
    assert_eq!(s, 200, "chosen when creating: {a}");
    let first = a["id"].as_u64().unwrap();
    assert_eq!(app.listed(&chef, first).await["kennung"], "verein-sued");
    let (s, a) = app
        .save_newsletter(&chef, first, "Beispielverein", "verein-neu")
        .await;
    assert_eq!(s, 200, "{a}");
    let (s, a) = create(json!({"name": "Zweite Praxis"})).await;
    assert_eq!(s, 200, "{a}");
    let second = a["id"].as_u64().unwrap();

    for (address, part) in [
        ("", "Bitte einen Kurznamen eingeben."),
        (
            "Verein Süd",
            "Nur kleine Buchstaben, Ziffern und Bindestriche.",
        ),
        (&*"a".repeat(41), "Höchstens 40 Zeichen."),
        ("verein-neu", "schon vergeben"),
        ("verein-sued", "schon vergeben"),
        ("beispielverein", "Name eines anderen Newsletters"),
    ] {
        let (s, a) = app
            .save_newsletter(&chef, second, "Zweite Praxis neu", address)
            .await;
        assert_eq!(s, 409, "{address}: {a}");
        assert_eq!(a["field"], "address", "{a}");
        assert!(a["text"].as_str().unwrap().contains(part), "{address}: {a}");
        let (s, a) = create(json!({"name": "Dritte", "address": address})).await;
        // An empty field when creating means: take it from the name.
        assert!(address.is_empty() || s == 409, "create {address}: {a}");
        if address.is_empty() {
            let third = a["id"].as_u64().unwrap();
            app.ok_post(&chef, &format!("customers/{third}/archive"), json!({}))
                .await;
            app.ok_post(
                &chef,
                &format!("customers/{third}/delete"),
                json!({"name": "Dritte"}),
            )
            .await;
        }
    }
    // Nothing of a refused change is saved, the name neither.
    let m = app.listed(&chef, second).await;
    assert_eq!(m["name"], "Zweite Praxis", "{m}");
    assert_eq!(m["kennung"], "zweite-praxis", "{m}");

    // Connected by the website library, the page on the website only serves the links of mails.
    sqlx::query("UPDATE mandanten SET link_mode = 'website', link_url = ? WHERE id = ?")
        .bind("https://www.example.test/newsletter.php")
        .bind(second)
        .execute(app.store.pool())
        .await
        .unwrap();
    assert_eq!(
        app.listed(&chef, second).await["anmeldeseite"],
        format!("{}/c/zweite-praxis/subscribe", app.base)
    );

    // Who does not manage all newsletters keeps renaming, the address is not theirs to change.
    let member = app.verwalter(&["Verwaltung"]).await;
    let (s, a) = app
        .save_newsletter(&member, 1, "Beispielpraxis", "praxis")
        .await;
    assert_eq!(s, 403, "{a}");

    // The first newsletter has no addition in its address and gets none.
    let (s, a) = app
        .save_newsletter(&chef, 1, "Beispielpraxis", "praxis")
        .await;
    assert_eq!(s, 409, "{a}");
    assert_eq!(a["field"], "address", "{a}");

    // A newsletter named like a former address gets another one by itself.
    let (s, a) = create(json!({"name": "Verein Sued"})).await;
    assert_eq!(s, 200, "{a}");
    let auto = a["id"].as_u64().unwrap();
    assert_eq!(app.listed(&chef, auto).await["kennung"], "verein-sued-2");

    // After deleting, its addresses stay blocked.
    app.ok_post(&chef, &format!("customers/{first}/archive"), json!({}))
        .await;
    app.ok_post(
        &chef,
        &format!("customers/{first}/delete"),
        json!({"name": "Beispielverein"}),
    )
    .await;
    for address in ["verein-sued", "verein-neu"] {
        let (s, a) = app
            .save_newsletter(&chef, second, "Zweite Praxis", address)
            .await;
        assert_eq!(s, 409, "{address}: {a}");
    }
}

#[tokio::test]
async fn signup_address_by_assistant() {
    let app = start().await;
    let chef = app.verwalter(&["Verwaltung"]).await;
    let (s, a) = app
        .v_post(&chef, "customers", json!({"name": "Beispielverein"}))
        .await;
    assert_eq!(s, 200, "{a}");
    let id = a["id"].as_u64().unwrap();
    let mut mcp = app.mcp(&[]);
    let (err, text, d) = mcp.werkzeug(
        "newsletter_address_set",
        json!({"newsletter": "Beispielverein", "address": "verein-sued"}),
    );
    assert!(!err, "{text}");
    assert!(text.contains("/c/verein-sued/subscribe"), "{text}");
    assert_eq!(d["changed"], true, "{d}");
    assert_eq!(app.listed(&chef, id).await["kennung"], "verein-sued");
    let (err, text, _) = mcp.werkzeug(
        "newsletter_address_set",
        json!({"newsletter": "Beispielverein", "address": "Verein Süd"}),
    );
    assert!(err && text.contains("Nur kleine Buchstaben"), "{text}");
    let (err, text, _) = mcp.werkzeug(
        "newsletter_create",
        json!({"name": "Zweite Praxis", "address": "praxis-zwei"}),
    );
    assert!(!err, "{text}");
    assert!(text.contains("/c/praxis-zwei/subscribe"), "{text}");
}
