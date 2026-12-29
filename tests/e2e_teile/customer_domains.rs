//! Customer link addresses, way B (own subdomain per customer; card 9BE7E000): mail links only point to the
//! customer's address, the app maps the host to the customer, unknown hosts get 404, old links keep working.

use super::*;

const PRAXIS_HOST: &str = "news.beispielpraxis.example.test";
const VEREIN_HOST: &str = "news.beispielverein.example.test";

impl App {
    /// Request against the running program, but with the given `Host` header (as the reverse proxy passes it on).
    async fn on_host(
        &self,
        host: &str,
        method: reqwest::Method,
        path: &str,
    ) -> reqwest::RequestBuilder {
        self.http
            .request(method, format!("{}{path}", self.base))
            .header("host", host)
    }

    async fn host_get(&self, host: &str, path: &str) -> reqwest::Response {
        self.on_host(host, reqwest::Method::GET, path)
            .await
            .send()
            .await
            .unwrap()
    }

    async fn host_post_json(&self, host: &str, path: &str, v: Value) -> reqwest::Response {
        self.on_host(host, reqwest::Method::POST, path)
            .await
            .json(&v)
            .send()
            .await
            .unwrap()
    }

    pub(super) async fn customer_get(
        &self,
        w: &Verwalter,
        customer: u64,
        path: &str,
    ) -> (u16, Value) {
        let r = self
            .http
            .get(format!("{}/admin/api/{path}", self.base))
            .header("cookie", format!("nl_verwaltung={}", w.token))
            .header("x-mandant", customer.to_string())
            .send()
            .await
            .unwrap();
        let s = r.status().as_u16();
        (s, r.json().await.unwrap_or(Value::Null))
    }

    async fn zahl_offen(&self, token: &str) -> i64 {
        sqlx::query_scalar("SELECT COUNT(*) FROM tag_anmeldungen WHERE token = ? AND offen = 1")
            .bind(token)
            .fetch_one(self.store.pool())
            .await
            .unwrap()
    }

    async fn mail_raw(&self, id: &str) -> String {
        self.http
            .get(format!("{}/api/v1/message/{id}/raw", self.mailpit))
            .send()
            .await
            .unwrap()
            .text()
            .await
            .unwrap()
    }
}

/// The address of the newsletter system must not appear anywhere in a mail to readers.
async fn without_system_address(app: &App, id: &str) {
    let raw = app.mail_raw(id).await;
    let system = app.base.trim_start_matches("http://");
    assert!(!raw.contains(system), "system address in mail:\n{raw}");
    assert!(!raw.contains("/c/"), "customer path in mail:\n{raw}");
}

#[tokio::test]
async fn cd_two_customers_with_own_addresses() {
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
    let verein = a["id"].as_u64().unwrap();
    let (s, a) = app
        .k_post(
            &chef,
            verein,
            "mail-servers",
            app.ms_eingabe("Beispielverein", "verein@example.test", true),
        )
        .await;
    assert_eq!(s, 200, "{a}");

    // A link sent before the setup (system address with /c/…) has to keep working afterwards.
    let early = unique("frueh");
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

    // As long as nobody has a customer address, every host works as before.
    assert_eq!(
        app.host_get("irgendwas.example.test", "/subscribe")
            .await
            .status(),
        200
    );

    // Setup: check and save. Invalid inputs and a host of another customer are refused.
    for bad in ["", "127.0.0.1", "news.example.test:8443", "nicht gültig"] {
        let (s, a) = app
            .k_post(
                &chef,
                1,
                "link-address",
                json!({"mode": "subdomain", "host": bad}),
            )
            .await;
        assert_eq!(s, 422, "{bad}: {a}");
    }
    let (s, a) = app
        .k_post(
            &chef,
            1,
            "link-address",
            json!({"mode": "subdomain", "host": format!("https://{}/", PRAXIS_HOST.to_uppercase())}),
        )
        .await;
    assert_eq!(s, 200, "{a}");
    assert_eq!(a["link_address"]["host"], PRAXIS_HOST, "{a}");
    let (s, a) = app
        .k_post(
            &chef,
            verein,
            "link-address",
            json!({"mode": "subdomain", "host": PRAXIS_HOST}),
        )
        .await;
    assert_eq!(s, 422, "{a}");
    let (s, a) = app
        .k_post(
            &chef,
            verein,
            "link-address",
            json!({"mode": "subdomain", "host": VEREIN_HOST}),
        )
        .await;
    assert_eq!(s, 200, "{a}");

    // Settings and the customer list show the address.
    let (s, e) = app.customer_get(&chef, verein, "settings").await;
    assert_eq!(s, 200, "{e}");
    assert_eq!(e["link_address"]["mode"], "subdomain", "{e}");
    assert_eq!(e["link_address"]["host"], VEREIN_HOST, "{e}");
    assert_eq!(
        e["kunde"]["anmeldeseite"],
        format!("https://{VEREIN_HOST}/subscribe"),
        "{e}"
    );

    // Signup on the customer's own address: the contact belongs to that customer, the link uses the address.
    let member = unique("mitglied");
    let page = app.host_get(VEREIN_HOST, "/subscribe").await;
    assert_eq!(page.status(), 200);
    let html = page.text().await.unwrap();
    assert!(
        html.contains("beispielverein"),
        "customer marker missing:\n{html}"
    );
    let r = app
        .host_post_json(
            VEREIN_HOST,
            "/api/subscribe",
            json!({"email": member, "einwilligung": true}),
        )
        .await;
    assert_eq!(r.status(), 200);
    assert_eq!(app.customer_of(&member).await, verein);
    let id = app.mail_id(&member, "Bitte bestätigen Sie").await;
    without_system_address(&app, &id).await;
    let l = link(&app.mail_text(&id).await, "/confirm");
    assert!(
        l.starts_with(&format!("https://{VEREIN_HOST}/confirm?token=")),
        "{l}"
    );
    // The link from the mail, opened and confirmed on the customer's address.
    let path = l.trim_start_matches(&format!("https://{VEREIN_HOST}"));
    assert_eq!(app.host_get(VEREIN_HOST, path).await.status(), 200);
    let r = app
        .host_post_json(VEREIN_HOST, "/api/confirm", json!({"token": token(&l)}))
        .await;
    assert_eq!(r.status(), 200);
    assert_eq!(app.status_von(&member, verein).await, "subscribed");

    // Welcome mail: one-click unsubscribe of the mail programs on the customer's address.
    let id = app.mail_id(&member, "Willkommen").await;
    without_system_address(&app, &id).await;
    let h = app.mail_headers(&id).await;
    let lu = h["List-Unsubscribe"][0]
        .as_str()
        .unwrap()
        .trim_matches(['<', '>'])
        .to_string();
    assert!(
        lu.starts_with(&format!("https://{VEREIN_HOST}/unsubscribe?token=")),
        "{lu}"
    );
    let r = app
        .on_host(
            VEREIN_HOST,
            reqwest::Method::POST,
            lu.trim_start_matches(&format!("https://{VEREIN_HOST}")),
        )
        .await
        .header("content-type", "application/x-www-form-urlencoded")
        .body("List-Unsubscribe=One-Click")
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 200);
    let body = r.text().await.unwrap();
    assert!(!body.contains("/c/"), "{body}");
    assert_eq!(app.status_von(&member, verein).await, "unsubscribed");

    // The first customer on its own address.
    let patient = unique("patient");
    let r = app
        .host_post_json(
            PRAXIS_HOST,
            "/api/subscribe",
            json!({"email": patient, "einwilligung": true}),
        )
        .await;
    assert_eq!(r.status(), 200);
    assert_eq!(app.customer_of(&patient).await, 1);
    let id = app.mail_id(&patient, "Bitte bestätigen Sie").await;
    without_system_address(&app, &id).await;
    let l = link(&app.mail_text(&id).await, "/confirm");
    assert!(
        l.starts_with(&format!("https://{PRAXIS_HOST}/confirm?token=")),
        "{l}"
    );
    // A token only counts on its own customer's address (or the system address).
    let r = app
        .host_post_json(VEREIN_HOST, "/api/confirm", json!({"token": token(&l)}))
        .await;
    assert_eq!(r.status(), 404);
    assert_eq!(app.status_von(&patient, 1).await, "pending");
    let mut mcp = app.mcp(&[]);
    let (f, t, _) = mcp.werkzeug("tag_speichern", json!({"name": "Kurse"}));
    assert!(!f, "{t}");
    // Without JavaScript the button posts to the page: a link counts only on its own customer's address there too.
    let entry = "praxisEntryWaitingForItsConfirmation01";
    sqlx::query(
        "INSERT INTO tag_anmeldungen (mandant_id, tag_id, tag_name, email, offen, token, einwilligung_version, \
         einwilligung_text, quelle, signup_at, signup_ip, expires_at) \
         SELECT mandant_id, id, name, 'entry@example.test', 1, ?, '1', 'x', 'e2e', NOW(3), '192.0.2.1', \
         NOW(3) + INTERVAL 1 DAY FROM tags WHERE mandant_id = 1 LIMIT 1",
    )
    .bind(entry)
    .execute(app.store.pool())
    .await
    .unwrap();
    for path in [
        format!("/confirm?token={}", token(&l)),
        format!("/preregistration/confirm?token={entry}"),
    ] {
        let r = app
            .on_host(VEREIN_HOST, reqwest::Method::POST, &path)
            .await
            .send()
            .await
            .unwrap();
        assert_eq!(r.status(), 404, "{path}");
        let body = r.text().await.unwrap();
        assert!(
            body.contains("Dieser Link ist nicht mehr gültig") && body.contains("<h1"),
            "{path}: {body}"
        );
    }
    assert_eq!(app.contact(&patient).await.status, "pending");
    assert_eq!(app.zahl_offen(entry).await, 1);

    let r = app
        .host_post_json(PRAXIS_HOST, "/api/confirm", json!({"token": token(&l)}))
        .await;
    assert_eq!(r.status(), 200);

    // Forms: one with its own address for the confirmation link, one with the customer's default.
    let mut forms = Vec::new();
    for name in ["Kursseite", "Startseite"] {
        let (f, t, w) = mcp.werkzeug(
            "optin_way_save",
            json!({"name": name, "tag": "Kurse", "integration": "domain"}),
        );
        assert!(!f, "{t}");
        let email = unique("kurs");
        let (f, t, _) = mcp.werkzeug("optin_way_test", json!({"way": name, "email": email}));
        assert!(!f, "{t}");
        forms.push((w, email));
    }
    let own = "anmeldung.beispielpraxis.example.test";
    let path = format!("ways/{}/link-address", forms[0].0["id"]);
    let (s, a) = app
        .k_post(
            &chef,
            1,
            &path,
            json!({"mode": "subdomain", "host": VEREIN_HOST}),
        )
        .await;
    assert_eq!(s, 422, "host of another customer: {a}");
    let (s, a) = app
        .k_post(&chef, 1, &path, json!({"mode": "subdomain", "host": own}))
        .await;
    assert_eq!(s, 200, "{a}");
    for ((w, email), confirm_host) in forms.iter().zip([own, PRAXIS_HOST]) {
        let r = app
            .post_json(
                &format!("/api/ways/{}", w["public_id"].as_str().unwrap()),
                json!({"email": email, "consent": true}),
            )
            .await;
        assert_eq!(r.status(), 200);
        let id = app.mail_id(email, "Bitte bestätigen").await;
        without_system_address(&app, &id).await;
        let text = app.mail_text(&id).await;
        // A tag has no confirmation of its own: the one mail is the newsletter's, on the form's address.
        let confirm = link(&text, "/confirm");
        assert!(
            confirm.starts_with(&format!("https://{confirm_host}/confirm?token=")),
            "{confirm}"
        );
        let r = app
            .host_post_json(
                confirm_host,
                "/api/confirm",
                json!({"token": token(&confirm)}),
            )
            .await;
        assert_eq!(r.status(), 200, "{confirm_host}");
    }
    // The form's address belongs to the customer and serves its pages.
    assert_eq!(app.host_get(own, "/subscribe").await.status(), 200);
    drop(mcp);

    // On a customer address only the public pages exist; administration, MCP and website API are 404.
    for p in [
        "/admin",
        "/admin/api/session",
        "/mcp",
        "/api/website/anmelden",
        "/c/beispielverein/subscribe",
    ] {
        assert_eq!(app.host_get(VEREIN_HOST, p).await.status(), 404, "{p}");
    }
    let r = app.host_get(VEREIN_HOST, "/").await;
    assert_eq!(r.status(), 303);
    assert_eq!(r.headers()["location"], "/subscribe");

    // Unknown host: 404 without names or links; health checks stay open.
    let r = app.host_get("fremd.example.test", "/subscribe").await;
    assert_eq!(r.status(), 404);
    let body = r.text().await.unwrap();
    assert!(
        !body.contains("Beispiel") && !body.contains("href"),
        "{body}"
    );
    assert_eq!(
        app.host_get("fremd.example.test", "/health").await.status(),
        200
    );
    assert_eq!(
        app.host_get("fremd.example.test", "/ready").await.status(),
        200
    );

    // The system address works as before, including the old link with /c/….
    assert_eq!(app.get("/subscribe").await.status(), 200);
    assert_eq!(app.get("/c/beispielverein/subscribe").await.status(), 200);
    let r = app
        .post_json("/api/confirm", json!({"token": token(&early_link)}))
        .await;
    assert_eq!(r.status(), 200);
    assert_eq!(app.status_von(&early, verein).await, "subscribed");

    // Back to the system address: new mails use it again; the subdomain keeps working for old links.
    let (s, a) = app
        .k_post(&chef, verein, "link-address", json!({"mode": "system"}))
        .await;
    assert_eq!(s, 200, "{a}");
    let again = unique("zurueck");
    // Another reader (the signup limit counts per IP and minute).
    let r = app
        .http
        .post(format!("{}/api/subscribe", app.base))
        .header("x-forwarded-for", "198.51.100.40")
        .json(&json!({"email": again, "einwilligung": true, "kunde": "beispielverein"}))
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 200);
    link(
        &app.mail_text(&app.mail_id(&again, "Bitte bestätigen Sie").await)
            .await,
        "/c/beispielverein/confirm",
    );
    assert_eq!(app.host_get(VEREIN_HOST, "/subscribe").await.status(), 200);

    // The assistant names the address and can check it.
    let mut m = app.mcp(&[
        ("NEWSLETTER_LINK_CHECK_LOCAL", "on"),
        ("NEWSLETTER_LISTEN", app.base.trim_start_matches("http://")),
    ]);
    let (f, t, _) = m.werkzeug("newsletters", json!({}));
    assert!(!f && t.contains(PRAXIS_HOST), "{t}");
    let (failed, message, result) =
        m.werkzeug("newsletter_link_check", json!({"customer": "Standard"}));
    assert!(!failed, "{message}");
    assert_eq!(result["mode"], "subdomain", "{message}");
    assert_eq!(result["ok"], true, "{message}");
    let (failed, message, result) = m.werkzeug(
        "newsletter_link_check",
        json!({"customer": "Beispielverein"}),
    );
    assert!(!failed, "{message}");
    assert_eq!(result["mode"], "system", "{message}");

    let (failed, message, legacy) =
        m.werkzeug("newsletter_link_check", json!({"kunde": "Beispielverein"}));
    assert!(!failed, "{message}");
    assert_eq!(legacy, result, "{message}");
}

impl App {
    /// Signed call of the page on the customer's website (way A) to the newsletter system.
    async fn website_link(&self, key: &str, body: Value) -> (u16, Value) {
        let body = body.to_string();
        let time = chrono::Utc::now().timestamp();
        let r = self
            .http
            .post(format!("{}/api/website/link", self.base))
            .header("content-type", "application/json")
            .header("x-newsletter-zeit", time.to_string())
            .header(
                "x-newsletter-signatur",
                newsletter::website::signature(key, time, body.as_bytes()),
            )
            .body(body)
            .send()
            .await
            .unwrap();
        let s = r.status().as_u16();
        (s, r.json().await.unwrap_or(Value::Null))
    }
}

#[tokio::test]
async fn cd_way_a_page_on_the_website_confirms_and_unsubscribes() {
    const KEY: &str = "praxis-website-schluessel-0123456789abcdef";
    const KEY_VEREIN: &str = "verein-website-schluessel-0123456789abcdef";
    let app = start_with(
        None,
        None,
        &[
            ("NEWSLETTER_WEBSITE_KEY", KEY),
            ("NEWSLETTER_TURNSTILE_SECRET", "turnstile-geheim"),
        ],
    )
    .await;
    let chef = app.verwalter(&["Verwaltung"]).await;
    let (s, a) = app
        .v_post(&chef, "customers", json!({"name": "Beispielverein"}))
        .await;
    assert_eq!(s, 200, "{a}");
    let verein = a["id"].as_u64().unwrap();
    app.store_website_key(verein, KEY_VEREIN).await;
    app.store_turnstile_secret(verein, "turnstile-geheim").await;

    let reader = unique("seite");
    let l = app.signup_link(&reader).await;
    let tok = token(&l);
    let call = |action: &str, run: bool| json!({"action": action, "token": tok, "reader_ip": "198.51.100.80", "run": run});

    // Wrong key: refused. Token of another customer: unknown on that customer's page.
    let (s, _) = app
        .website_link(
            "falscher-schluessel-0123456789abcdef0123",
            call("confirm", true),
        )
        .await;
    assert_eq!(s, 401);
    let (s, a) = app.website_link(KEY_VEREIN, call("confirm", true)).await;
    assert_eq!((s, a["result"].as_str()), (404, Some("invalid")), "{a}");

    // Opening the page only checks (mail scanners open links), the button confirms.
    let (s, a) = app.website_link(KEY, call("confirm", false)).await;
    assert_eq!((s, a["result"].as_str()), (200, Some("valid")), "{a}");
    assert_eq!(app.contact(&reader).await.status, "pending");
    let (s, a) = app.website_link(KEY, call("confirm", true)).await;
    assert_eq!((s, a["result"].as_str()), (200, Some("confirmed")), "{a}");
    let c = app.contact(&reader).await;
    assert_eq!(c.status, "subscribed");
    assert_eq!(c.confirm_ip.as_deref(), Some("198.51.100.80"));
    app.mail_id(&reader, "Willkommen").await;

    // Unsubscribe with the token from the welcome mail.
    let unsub = c.unsubscribe_token.clone().unwrap();
    let body = json!({"action": "unsubscribe", "token": unsub, "reader_ip": "198.51.100.80", "run": false});
    let (s, a) = app.website_link(KEY, body.clone()).await;
    assert_eq!((s, a["result"].as_str()), (200, Some("valid")), "{a}");
    let mut run = body;
    run["run"] = json!(true);
    let (s, a) = app.website_link(KEY, run).await;
    assert_eq!(
        (s, a["result"].as_str()),
        (200, Some("unsubscribed")),
        "{a}"
    );
    assert_eq!(app.contact(&reader).await.status, "unsubscribed");

    // Unknown action and unknown token.
    let (s, _) = app
        .website_link(KEY, json!({"action": "loeschen", "token": "x"}))
        .await;
    assert_eq!(s, 422);
    let (s, a) = app
        .website_link(
            KEY,
            json!({"action": "unsubscribe", "token": "gibtsnicht", "run": true}),
        )
        .await;
    assert_eq!((s, a["result"].as_str()), (404, Some("invalid")), "{a}");
}

/// The website key has one source, the generated key file; saving the settings afterwards must work without Turnstile.
#[tokio::test]
async fn cd_website_key_comes_only_from_the_key_file_and_settings_stay_saveable() {
    let app = start_with(None, None, &[]).await;
    let chef = app.verwalter(&["Verwaltung"]).await;
    let (s, a) = app.k_post(&chef, 1, "link-address/key", json!({})).await;
    assert_eq!(s, 200, "{a}");
    let key = a["key"].as_str().unwrap().to_string();
    let (s, a) = app
        .k_post(&chef, 1, "settings", json!({"thema": "Neues Thema"}))
        .await;
    assert_eq!(s, 200, "{a}");

    let taken: Option<chrono::NaiveDateTime> =
        sqlx::query_scalar("SELECT website_uebernommen FROM mandanten WHERE id = 1")
            .fetch_one(app.store.pool())
            .await
            .unwrap();
    assert!(
        taken.is_some(),
        "the environment must never overwrite a generated key"
    );
    let logged: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM audit_log WHERE action = 'kunde.angaben' AND details LIKE '%Website-Schlüssel%'",
    )
    .fetch_one(app.store.pool())
    .await
    .unwrap();
    assert_eq!(logged, 1);

    // A typed key is not accepted any more; the generated one stays in place.
    let (s, a) = app
        .k_post(
            &chef,
            1,
            "settings",
            json!({"website_schluessel": "typed-key-0123456789abcdef0123456789"}),
        )
        .await;
    assert_eq!(s, 422, "{a}");
    let (s, a) = app
        .website_link(
            &key,
            json!({"action": "unsubscribe", "token": "gibtsnicht"}),
        )
        .await;
    assert_eq!((s, a["result"].as_str()), (404, Some("invalid")), "{a}");

    // Removing the connection stays possible.
    let (s, a) = app
        .k_post(&chef, 1, "settings", json!({"website_schluessel": ""}))
        .await;
    assert_eq!(s, 200, "{a}");
    let (s, _) = app
        .website_link(&key, json!({"action": "unsubscribe", "token": "x"}))
        .await;
    assert_eq!(s, 404);
}

/// The example page of the SDK served by PHP's built-in server, as on the customer's website.
struct PhpSite {
    /// Declared first: it ends before the server it watches.
    _watcher: Proc,
    _child: Proc,
    url: String,
    _dir: std::path::PathBuf,
}

async fn php_site(system_url: &str, key: &str) -> PhpSite {
    let dir = testdb::temp_dir().join(unique("website-a"));
    let public = dir.join("public");
    std::fs::create_dir_all(&public).unwrap();
    std::fs::copy(
        concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/sdk/php/examples/newsletter.php"
        ),
        public.join("newsletter.php"),
    )
    .unwrap();
    std::os::unix::fs::symlink(
        concat!(env!("CARGO_MANIFEST_DIR"), "/sdk/php"),
        public.join("newsletter-sdk"),
    )
    .unwrap();
    let key_file = dir.join("newsletter-key.txt");
    std::fs::write(&key_file, key).unwrap();
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&key_file, std::fs::Permissions::from_mode(0o600)).unwrap();
    let port = free_port();
    let child = Proc(
        Command::new("php")
            .args(["-S", &format!("127.0.0.1:{port}"), "-t"])
            .arg(&public)
            .env("NEWSLETTER_SYSTEM_URL", system_url)
            .env("NEWSLETTER_KEY_FILE", &key_file)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("php -S"),
    );
    // PHP knows nothing about this process: a watcher ends it when the test run is killed.
    let watcher = Proc(
        Command::new("sh")
            .args([
                "-c",
                "while kill -0 $2 2>/dev/null; do kill -0 $1 2>/dev/null || kill $2; sleep 1; done",
                "sh",
                &std::process::id().to_string(),
                &child.0.id().to_string(),
            ])
            .spawn()
            .expect("watcher for php -S"),
    );
    let url = format!("http://127.0.0.1:{port}/newsletter.php");
    for _ in 0..100 {
        if reqwest::get(format!("{url}?action=check&c=x"))
            .await
            .is_ok()
        {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    PhpSite {
        _watcher: watcher,
        _child: child,
        url,
        _dir: dir,
    }
}

#[tokio::test]
async fn cd_way_a_links_from_the_mail_on_the_website_page() {
    const KEY: &str = "praxis-website-schluessel-0123456789abcdef";
    let app = start_with(
        None,
        None,
        &[
            ("NEWSLETTER_WEBSITE_KEY", KEY),
            ("NEWSLETTER_TURNSTILE_SECRET", "t"),
            ("NEWSLETTER_LINK_CHECK_LOCAL", "on"),
        ],
    )
    .await;
    let site = php_site(&app.base, KEY).await;
    // The check answer proves that page and key belong together.
    let answer = app
        .http
        .get(format!("{}?action=check&c=abc", site.url))
        .send()
        .await
        .unwrap();
    assert_eq!(answer.status(), 200);
    assert_eq!(answer.headers()["referrer-policy"], "no-referrer");
    // Setup in the administration: a wrong key fails the check, the right one passes.
    let chef = app.verwalter(&["Verwaltung"]).await;
    let (s, a) = app
        .k_post(
            &chef,
            1,
            "link-address",
            json!({"mode": "website", "url": "https://www.example.test/seite"}),
        )
        .await;
    assert_eq!(s, 422, "not a .php page: {a}");
    let other = php_site(&app.base, "anderer-schluessel-0123456789abcdef01234").await;
    let (s, a) = app
        .k_post(
            &chef,
            1,
            "link-address",
            json!({"mode": "website", "url": other.url}),
        )
        .await;
    assert_eq!(s, 422, "{a}");
    assert!(a["error"].as_str().unwrap().contains("Schlüssel"), "{a}");
    let (s, a) = app
        .k_post(
            &chef,
            1,
            "link-address",
            json!({"mode": "website", "url": site.url}),
        )
        .await;
    assert_eq!(s, 200, "{a}");
    assert_eq!(a["link_address"]["mode"], "website", "{a}");
    assert_eq!(a["link_address"]["url"], site.url, "{a}");

    let reader = unique("website-a");
    let r = app
        .post_json(
            "/api/subscribe",
            json!({"email": reader, "einwilligung": true}),
        )
        .await;
    assert_eq!(r.status(), 200);
    let id = app.mail_id(&reader, "Bitte bestätigen Sie").await;
    let text = app.mail_text(&id).await;
    let start = text.find(&site.url).expect("link to the website page");
    let l = text[start..].split_whitespace().next().unwrap().to_string();
    assert!(
        l.starts_with(&format!("{}?action=confirm&token=", site.url)),
        "{l}"
    );
    without_system_address(&app, &id).await;
    // Opening confirms nobody: the page gets the bot protection and keeps the button for whoever cannot run it.
    let page = app.http.get(&l).send().await.unwrap().text().await.unwrap();
    assert!(
        page.contains("Anmeldung bestätigen") && page.contains("method=\"post\""),
        "{page}"
    );
    assert_eq!(app.contact(&reader).await.status, "pending");
    let check = page
        .split("data-check=\"")
        .nth(1)
        .and_then(|rest| rest.split('"').next())
        .expect("check on the website page")
        .replace("&quot;", "\"");
    let check: Value = serde_json::from_str(&check).unwrap();
    // The website runs on this machine under the same host name as the system address.
    let sitekey = check["sitekey"].as_str().unwrap();
    let answer = crate::confirm_link::solved(&app, &app.base, sitekey).await;
    let r = app
        .http
        .post(&site.url)
        .form(&[
            ("action", "confirm"),
            ("token", &token(&l)),
            ("protection", &answer),
        ])
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 200);
    assert!(
        r.text()
            .await
            .unwrap()
            .contains("Ihre Anmeldung ist bestätigt")
    );
    assert_eq!(app.contact(&reader).await.status, "subscribed");
    let again = app.http.get(&l).send().await.unwrap().text().await.unwrap();
    assert!(again.contains("Sie sind schon angemeldet"), "{again}");

    // One-click unsubscribe of the mail programs on the website page.
    let id = app.mail_id(&reader, "Willkommen").await;
    without_system_address(&app, &id).await;
    let h = app.mail_headers(&id).await;
    let lu = h["List-Unsubscribe"][0]
        .as_str()
        .unwrap()
        .trim_matches(['<', '>'])
        .to_string();
    assert!(
        lu.starts_with(&format!("{}?action=unsubscribe&token=", site.url)),
        "{lu}"
    );
    let r = app
        .http
        .post(&lu)
        .header("content-type", "application/x-www-form-urlencoded")
        .body("List-Unsubscribe=One-Click")
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 200);
    assert!(r.text().await.unwrap().contains("Sie sind abgemeldet"));
    assert_eq!(app.contact(&reader).await.status, "unsubscribed");

    // A new key file: only after an explicit yes, because the old key stops working at once.
    let (s, a) = app.k_post(&chef, 1, "link-address/key", json!({})).await;
    assert_eq!(s, 409, "{a}");
    let (s, a) = app
        .k_post(&chef, 1, "link-address/key", json!({"replace": true}))
        .await;
    assert_eq!(s, 200, "{a}");
    let new_key = a["key"].as_str().unwrap().to_string();
    assert!(new_key.len() >= 32, "{a}");
    assert_eq!(a["file_name"], "newsletter-key.txt");
    let (s, a) = app
        .k_post(
            &chef,
            1,
            "link-address",
            json!({"mode": "website", "url": site.url}),
        )
        .await;
    assert_eq!(s, 422, "old key on the page: {a}");
    let renewed = php_site(&app.base, &new_key).await;
    let (s, a) = app
        .k_post(
            &chef,
            1,
            "link-address",
            json!({"mode": "website", "url": renewed.url}),
        )
        .await;
    assert_eq!(s, 200, "{a}");
}

#[tokio::test]
async fn cd_assistant_checks_the_website_page() {
    const KEY: &str = "praxis-website-schluessel-0123456789abcdef";
    let app = start_with(
        None,
        None,
        &[
            ("NEWSLETTER_WEBSITE_KEY", KEY),
            ("NEWSLETTER_TURNSTILE_SECRET", "t"),
            ("NEWSLETTER_LINK_CHECK_LOCAL", "on"),
        ],
    )
    .await;
    let site = php_site(&app.base, KEY).await;
    let chef = app.verwalter(&["Verwaltung"]).await;
    let body = json!({"mode": "website", "url": site.url});
    let (s, a) = app.k_post(&chef, 1, "link-address", body.clone()).await;
    assert_eq!(s, 200, "{a}");

    // The test hook is needed by the assistant too (it runs as its own process).
    let mut m = app.mcp(&[
        ("NEWSLETTER_LINK_CHECK_LOCAL", "on"),
        ("NEWSLETTER_LISTEN", app.base.trim_start_matches("http://")),
    ]);
    let check = json!({});
    let (failed, message, result) = m.werkzeug("newsletter_link_check", check.clone());
    assert!(!failed && message.contains("funktioniert."), "{message}");
    assert_eq!(result["mode"], "website", "{message}");
    assert_eq!(result["ok"], true, "{message}");

    // A new key file that is not uploaded yet: the page still answers with the old key.
    let (s, a) = app
        .k_post(&chef, 1, "link-address/key", json!({"replace": true}))
        .await;
    assert_eq!(s, 200, "{a}");
    let (s, admin) = app.k_post(&chef, 1, "link-address", body).await;
    assert_eq!(s, 422, "{admin}");
    let (failed, message, result) = m.werkzeug("newsletter_link_check", check);
    assert!(!failed, "{message}");
    assert_eq!(result["ok"], false, "{message}");
    assert!(message.contains("Schlüssel passt nicht"), "{message}");
    // The same answer as in the administration.
    assert_eq!(result["problem"], admin["error"], "{message}");
}

#[tokio::test]
async fn cd_form_confirms_on_the_website_page() {
    const KEY: &str = "praxis-website-schluessel-0123456789abcdef";
    let app = start_with(
        None,
        None,
        &[
            ("NEWSLETTER_WEBSITE_KEY", KEY),
            ("NEWSLETTER_TURNSTILE_SECRET", "t"),
            ("NEWSLETTER_LINK_CHECK_LOCAL", "on"),
        ],
    )
    .await;
    let site = php_site(&app.base, KEY).await;
    let other = php_site(&app.base, "anderer-schluessel-0123456789abcdef01234").await;
    let chef = app.verwalter(&["Verwaltung"]).await;
    let mut mcp = app.mcp(&[]);
    let (f, t, _) = mcp.werkzeug("tag_speichern", json!({"name": "Kurse"}));
    assert!(!f, "{t}");
    let (f, t, way) = mcp.werkzeug(
        "optin_way_save",
        json!({"name": "Kursseite", "tag": "Kurse", "integration": "domain"}),
    );
    assert!(!f, "{t}");
    let path = format!("ways/{}/link-address", way["id"]);
    // Only a page that answers with the website key counts.
    let (s, a) = app
        .k_post(
            &chef,
            1,
            &path,
            json!({"mode": "website", "url": other.url}),
        )
        .await;
    assert_eq!(s, 422, "{a}");
    let (s, a) = app
        .k_post(&chef, 1, &path, json!({"mode": "unknown"}))
        .await;
    assert_eq!(s, 422, "{a}");
    let (s, a) = app
        .k_post(&chef, 1, &path, json!({"mode": "website", "url": site.url}))
        .await;
    assert_eq!(s, 200, "{a}");
    assert_eq!(a["link_page"], site.url, "{a}");
    let (s, list) = app.customer_get(&chef, 1, "ways").await;
    assert_eq!(s, 200);
    assert_eq!(list[0]["link_page"], site.url, "{list}");
    assert!(list[0]["link_host"].is_null(), "{list}");

    let email = unique("kurs-seite");
    let (f, t, _) = mcp.werkzeug(
        "optin_way_test",
        json!({"way": "Kursseite", "email": email}),
    );
    assert!(!f, "{t}");
    let r = app
        .post_json(
            &format!("/api/ways/{}", way["public_id"].as_str().unwrap()),
            json!({"email": email, "consent": true}),
        )
        .await;
    assert_eq!(r.status(), 200);
    let id = app.mail_id(&email, "Bitte bestätigen").await;
    let confirm = link_on(&app.mail_text(&id).await, &site.url);
    assert!(
        confirm.starts_with(&format!("{}?action=confirm&token=", site.url)),
        "{confirm}"
    );

    // Back to the customer's address.
    let (s, a) = app
        .k_post(&chef, 1, &path, json!({"mode": "default"}))
        .await;
    assert_eq!(s, 200, "{a}");
    let (_, list) = app.customer_get(&chef, 1, "ways").await;
    assert!(list[0]["link_page"].is_null(), "{list}");
    // The customer's default is readable on the forms page.
    let (s, state) = app.customer_get(&chef, 1, "link-address").await;
    assert_eq!(s, 200, "{state}");
    assert_eq!(state["mode"], "system", "{state}");
}

fn link_on(text: &str, base: &str) -> String {
    let start = text.find(base).expect("link to the page");
    text[start..].split_whitespace().next().unwrap().to_string()
}

#[tokio::test]
async fn cd_way_a_page_serves_photos_of_its_customer() {
    const KEY: &str = "praxis-website-schluessel-0123456789abcdef";
    let app = start_with(
        None,
        None,
        &[
            ("NEWSLETTER_WEBSITE_KEY", KEY),
            ("NEWSLETTER_TURNSTILE_SECRET", "t"),
        ],
    )
    .await;
    let site = php_site(&app.base, KEY).await;
    let token = "B".repeat(43);
    let jpeg = b"\xff\xd8\xff\xe0 not a real photo \xff\xd9".to_vec();
    sqlx::query(
        "INSERT INTO media (customer_id, token, filename, mime, width, height, original_bytes, data, created_at) \
         VALUES (1, ?, 'foto.jpg', 'image/jpeg', 1, 1, 1, ?, UTC_TIMESTAMP(3))",
    )
    .bind(&token)
    .bind(&jpeg)
    .execute(app.store.pool())
    .await
    .unwrap();
    let r = app
        .http
        .get(format!("{}?action=photo&id={token}", site.url))
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 200);
    assert_eq!(r.headers()["content-type"], "image/jpeg");
    assert_eq!(r.bytes().await.unwrap().to_vec(), jpeg);
    // The page of the website counts as a fetch of the medium.
    let fetched: i64 = sqlx::query_scalar(
        "SELECT CAST(COALESCE(SUM(f.fetches), 0) AS SIGNED) FROM media_fetches f JOIN media m ON m.id = f.media_id WHERE m.token = ?",
    )
    .bind(&token)
    .fetch_one(app.store.pool())
    .await
    .unwrap();
    assert_eq!(fetched, 1);
    for id in ["C".repeat(43), "kurz".to_string()] {
        let r = app
            .http
            .get(format!("{}?action=photo&id={id}", site.url))
            .send()
            .await
            .unwrap();
        assert_eq!(r.status(), 404, "{id}");
    }
    // A PDF arrives as a document with a name of its own, byte for byte.
    let pdf = example_pdf("Flyer");
    sqlx::query("UPDATE media SET mime = 'application/pdf', data = ? WHERE token = ?")
        .bind(&pdf)
        .bind(&token)
        .execute(app.store.pool())
        .await
        .unwrap();
    let r = app
        .http
        .get(format!("{}?action=photo&id={token}", site.url))
        .send()
        .await
        .unwrap();
    assert_eq!(r.headers()["content-type"], "application/pdf");
    assert_eq!(
        r.headers()["content-disposition"],
        "inline; filename=\"document.pdf\""
    );
    assert_eq!(r.bytes().await.unwrap().to_vec(), pdf);
    // Other file types keep their content type, under `photo` (mails) and `media`.
    sqlx::query("UPDATE media SET mime = 'image/png', data = ? WHERE token = ?")
        .bind(b"\x89PNG\r\n\x1a\n not a real image".to_vec())
        .bind(&token)
        .execute(app.store.pool())
        .await
        .unwrap();
    for action in ["photo", "media"] {
        let r = app
            .http
            .get(format!("{}?action={action}&id={token}", site.url))
            .send()
            .await
            .unwrap();
        assert_eq!(r.status(), 200, "{action}");
        assert_eq!(r.headers()["content-type"], "image/png", "{action}");
    }
}

#[tokio::test]
async fn cd_website_files_can_be_downloaded_in_the_administration() {
    let app = start().await;
    let chef = app.verwalter(&["Verwaltung"]).await;
    let r = app
        .http
        .get(format!("{}/admin/api/website-files", app.base))
        .header("cookie", format!("nl_verwaltung={}", chef.token))
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 200);
    assert_eq!(r.headers()["content-type"], "application/zip");
    assert!(
        r.headers()["content-disposition"]
            .to_str()
            .unwrap()
            .contains("newsletter-website.zip")
    );
    let bytes = r.bytes().await.unwrap();
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    let names: Vec<String> = zip.file_names().map(|n| n.unwrap().to_string()).collect();
    for wanted in [
        "newsletter.php",
        "newsletter-sdk/src/autoload.php",
        "newsletter-sdk/src/LinkPage.php",
        "newsletter-sdk/LICENSE",
    ] {
        assert!(names.iter().any(|n| n == wanted), "{wanted} in {names:?}");
    }
    // The page in the archive is the one the SDK documents: it requires the folder next to it.
    let mut page = String::new();
    std::io::Read::read_to_string(&mut zip.by_name("newsletter.php").unwrap(), &mut page).unwrap();
    assert!(page.contains("newsletter-sdk/src/autoload.php"), "{page}");
    // The guide in the archive names only what the shipped library knows: English field names, existing classes.
    let mut guide = String::new();
    std::io::Read::read_to_string(
        &mut zip.by_name("newsletter-sdk/README.md").unwrap(),
        &mut guide,
    )
    .unwrap();
    for stale in [
        "'einwilligung'",
        "email, einwilligung",
        "PLATZHALTER",
        "ausserhalb",
    ] {
        assert!(!guide.contains(stale), "{stale} in the guide");
    }
    for word in guide.split(|c: char| !c.is_ascii_alphanumeric()) {
        if word.ends_with("Exception") && word != "Exception" {
            let file = format!("newsletter-sdk/src/Exception/{word}.php");
            assert!(names.contains(&file), "{word} does not exist");
        }
    }
    // Only for people who may read the settings.
    let r = app
        .http
        .get(format!("{}/admin/api/website-files", app.base))
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 401);
}

const TAKEN: &str = "Diese Adresse gehört schon zu einem anderen Newsletter.";

/// Program with a second customer who owns `VEREIN_HOST`.
async fn start_with_taken_host() -> (App, Verwalter) {
    let app = start_with(None, None, &[("NEWSLETTER_LINK_CHECK_LOCAL", "on")]).await;
    let chef = app.verwalter(&["Verwaltung"]).await;
    let (s, a) = app
        .v_post(&chef, "customers", json!({"name": "Beispielverein"}))
        .await;
    assert_eq!(s, 200, "{a}");
    let (s, a) = app
        .k_post(
            &chef,
            a["id"].as_u64().unwrap(),
            "link-address",
            json!({"mode": "subdomain", "host": VEREIN_HOST}),
        )
        .await;
    assert_eq!(s, 200, "{a}");
    (app, chef)
}

#[tokio::test]
async fn cd_customer_address_of_another_customer_is_refused() {
    let (app, chef) = start_with_taken_host().await;
    let (s, a) = app
        .k_post(
            &chef,
            1,
            "link-address",
            json!({"mode": "subdomain", "host": VEREIN_HOST}),
        )
        .await;
    assert_eq!((s, a["error"].as_str()), (422, Some(TAKEN)), "{a}");
    let (_, e) = app.customer_get(&chef, 1, "settings").await;
    assert_eq!(e["link_address"]["mode"], "system", "{e}");
}

#[tokio::test]
async fn cd_form_address_of_another_customer_is_refused() {
    let (app, chef) = start_with_taken_host().await;
    let mut mcp = app.mcp(&[]);
    let (f, t, _) = mcp.werkzeug("tag_speichern", json!({"name": "Kurse"}));
    assert!(!f, "{t}");
    let (f, t, way) = mcp.werkzeug(
        "optin_way_save",
        json!({"name": "Kursseite", "tag": "Kurse", "integration": "domain"}),
    );
    assert!(!f, "{t}");
    let (s, a) = app
        .k_post(
            &chef,
            1,
            &format!("ways/{}/link-address", way["id"]),
            json!({"mode": "subdomain", "host": VEREIN_HOST}),
        )
        .await;
    assert_eq!((s, a["error"].as_str()), (422, Some(TAKEN)), "{a}");
    let (_, list) = app.customer_get(&chef, 1, "ways").await;
    assert!(list[0]["link_host"].is_null(), "{list}");
}

/// The assistant reads and sets the address of one form, with the same checks as the administration.
#[tokio::test]
async fn cd_mcp_reads_and_sets_form_address() {
    const KEY: &str = "praxis-website-schluessel-0123456789abcdef";
    let app = start_with(
        None,
        None,
        &[
            ("NEWSLETTER_WEBSITE_KEY", KEY),
            ("NEWSLETTER_TURNSTILE_SECRET", "t"),
            ("NEWSLETTER_LINK_CHECK_LOCAL", "on"),
        ],
    )
    .await;
    let site = php_site(&app.base, KEY).await;
    // The check of an own domain connects to the running program instead of the entered name.
    let listen = app.base.trim_start_matches("http://").to_string();
    let link_check = [
        ("NEWSLETTER_LINK_CHECK_LOCAL", "on"),
        ("NEWSLETTER_LISTEN", listen.as_str()),
    ];
    let mut mcp = app.mcp(&link_check);
    let (f, t, _) = mcp.werkzeug("tag_speichern", json!({"name": "Kurse"}));
    assert!(!f, "{t}");
    let (f, t, _) = mcp.werkzeug(
        "optin_way_save",
        json!({"name": "Kursseite", "tag": "Kurse", "integration": "domain"}),
    );
    assert!(!f, "{t}");

    let set = "optin_way_link_address";
    let host = "anmeldung.beispielpraxis.example.test";
    let (f, t, d) = mcp.werkzeug(
        set,
        json!({"way": "Kursseite", "mode": "subdomain", "host": host}),
    );
    assert!(!f, "{t}");
    assert_eq!(d["link_host"], host, "{d}");
    let (f, t, d) = mcp.werkzeug("optin_ways", json!({}));
    assert!(!f && t.contains(host), "{t}");
    assert_eq!(d["ways"][0]["link_host"], host, "{d}");

    let (f, t, d) = mcp.werkzeug(
        set,
        json!({"way": "Kursseite", "mode": "website", "url": site.url}),
    );
    assert!(!f, "{t}");
    assert_eq!(d["link_page"], site.url, "{d}");
    assert!(d["link_host"].is_null(), "{d}");
    let (_, t, _) = mcp.werkzeug("optin_ways", json!({}));
    assert!(t.contains(&site.url), "{t}");

    // A failed check says why and changes nothing.
    let (f, t, _) = mcp.werkzeug(
        set,
        json!({"way": "Kursseite", "mode": "website", "url": "https://www.example.test/seite"}),
    );
    assert!(f && t.contains(".php"), "{t}");
    let (_, _, d) = mcp.werkzeug("optin_ways", json!({}));
    assert_eq!(d["ways"][0]["link_page"], site.url, "{d}");

    let (f, t, d) = mcp.werkzeug(set, json!({"way": "Kursseite", "mode": "default"}));
    assert!(!f, "{t}");
    assert!(d["link_page"].is_null() && d["link_host"].is_null(), "{d}");
}

/// The address in mails of a newsletter has one tool, `link_address_set` (card 5F17216F): the choice moved out of
/// the settings in the administration and for the assistant alike, and works on the links in mails as before.
#[tokio::test]
async fn cd_mcp_link_address_set_changes_links_in_mails() {
    let app = start_with(None, None, &[("NEWSLETTER_LINK_CHECK_LOCAL", "on")]).await;
    let listen = app.base.trim_start_matches("http://").to_string();
    let mut mcp = app.mcp(&[
        ("NEWSLETTER_LINK_CHECK_LOCAL", "on"),
        ("NEWSLETTER_LISTEN", listen.as_str()),
    ]);
    let set = "link_address_set";

    // The settings tool no longer changes the address and says where it went.
    let (f, t, _) = mcp.werkzeug("newsletter_settings_save", json!({"link_mode": "system"}));
    assert!(f && t.contains(set), "{t}");

    // Only after the person's yes.
    let mut args = json!({"mode": "subdomain", "host": PRAXIS_HOST});
    let (f, t, d) = mcp.werkzeug(set, args.clone());
    assert!(!f && d["changed"] == false, "{t}");
    args["confirmation_code"] = d["confirmation_code"].clone();
    let (f, t, d) = mcp.werkzeug(set, args);
    assert!(!f && d["changed"] == true, "{t}");
    assert_eq!(d["url"], format!("https://{PRAXIS_HOST}"), "{d}");

    let member = unique("adresse");
    let r = app
        .post_json(
            "/api/subscribe",
            json!({"email": member, "einwilligung": true}),
        )
        .await;
    assert_eq!(r.status(), 200);
    let id = app.mail_id(&member, "Bitte bestätigen Sie").await;
    let l = link(&app.mail_text(&id).await, "/confirm");
    assert!(l.starts_with(&format!("https://{PRAXIS_HOST}/")), "{l}");

    // A failed check says why and changes nothing.
    let mut bad = json!({"mode": "website", "url": "https://www.example.test/seite"});
    let (_, _, d) = mcp.werkzeug(set, bad.clone());
    bad["confirmation_code"] = d["confirmation_code"].clone();
    let (f, t, _) = mcp.werkzeug(set, bad);
    assert!(f && t.contains(".php"), "{t}");
    let (f, t, d) = mcp.werkzeug("newsletter_settings", json!({}));
    assert!(!f && d["link_mode"] == "subdomain", "{t} {d}");

    let mut back = json!({"mode": "system"});
    let (_, _, d) = mcp.werkzeug(set, back.clone());
    back["confirmation_code"] = d["confirmation_code"].clone();
    let (f, t, d) = mcp.werkzeug(set, back);
    assert!(!f && d["changed"] == true, "{t}");
}

impl App {
    /// Signed call as a freshly downloaded page sends it: English header names.
    pub(crate) async fn website_call(&self, path: &str, key: &str, body: Value) -> (u16, Value) {
        let body = body.to_string();
        let time = chrono::Utc::now().timestamp();
        let r = self
            .http
            .post(format!("{}/api/website/{path}", self.base))
            .header("content-type", "application/json")
            .header("x-newsletter-time", time.to_string())
            .header(
                "x-newsletter-signature",
                newsletter::website::signature(key, time, body.as_bytes()),
            )
            .body(body)
            .send()
            .await
            .unwrap();
        let s = r.status().as_u16();
        (s, r.json().await.unwrap_or(Value::Null))
    }
}

/// The website way speaks English: headers, paths, request and answer fields. The address API too.
#[tokio::test]
async fn cd_website_way_speaks_english() {
    const KEY: &str = "praxis-website-schluessel-0123456789abcdef";
    let app = start_with(
        None,
        None,
        &[
            ("NEWSLETTER_WEBSITE_KEY", KEY),
            ("NEWSLETTER_TURNSTILE_SECRET", "t"),
        ],
    )
    .await;
    let (s, a) = app
        .website_call(
            "subscribe",
            "falscher-schluessel-0123456789abcdef0123",
            json!({}),
        )
        .await;
    assert_eq!((s, a["error"].as_str()), (401, Some("signature")), "{a}");
    let entry = json!({"email": "kein-adresse", "consent": true, "reader_ip": "198.51.100.90",
        "turnstile": "x", "source": "website"});
    let (s, a) = app.website_call("subscribe", KEY, entry).await;
    assert_eq!((s, a["field"].as_str()), (422, Some("email")), "{a}");
    assert!(a["error"].is_string() && a["fehler"].is_null(), "{a}");
    let entry = json!({"email": unique("en"), "consent": false, "reader_ip": "198.51.100.91",
        "turnstile": "x"});
    let (s, a) = app.website_call("subscribe", KEY, entry).await;
    assert_eq!((s, a["field"].as_str()), (422, Some("consent")), "{a}");
    let (s, a) = app
        .website_call(
            "preregister",
            KEY,
            json!({"email": unique("en"), "consent": true, "reader_ip": "kaputt", "tag": "x"}),
        )
        .await;
    assert_eq!((s, a["error"].as_str()), (400, Some("reader_ip")), "{a}");
    let entry = json!({"email": unique("en-honeypot"), "consent": true,
        "reader_ip": "198.51.100.92", "website": "bot"});
    let (s, a) = app.website_call("subscribe", KEY, entry).await;
    assert_eq!((s, a["result"].as_str()), (200, Some("accepted")), "{a}");
    assert!(a["ergebnis"].is_null(), "{a}");

    // The address API of the administration.
    let chef = app.verwalter(&["Verwaltung"]).await;
    let (s, a) = app
        .k_post(
            &chef,
            1,
            "link-address",
            json!({"mode": "subdomain", "host": "127.0.0.1"}),
        )
        .await;
    assert_eq!((s, a["field"].as_str()), (422, Some("link_host")), "{a}");
    assert!(a["error"].is_string() && a["fehler"].is_null(), "{a}");
    let (s, a) = app
        .k_post(
            &chef,
            1,
            "ways/999999/link-address",
            json!({"mode": "website", "url": "x"}),
        )
        .await;
    assert_eq!((s, a["field"].as_str()), (422, Some("link_page")), "{a}");
    assert!(a["error"].is_string() && a["fehler"].is_null(), "{a}");
}

/// Whole way A with a photo: the mail points to the website page for links, photo and headers, the photo comes
/// through the PHP page, and the address of the newsletter system is nowhere in the mail.
#[tokio::test(flavor = "multi_thread")]
async fn cd_way_a_mail_with_photo_shows_only_the_website() {
    const KEY: &str = "praxis-website-schluessel-0123456789abcdef";
    let app = start_with(
        None,
        None,
        &[
            ("NEWSLETTER_WEBSITE_KEY", KEY),
            ("NEWSLETTER_TURNSTILE_SECRET", "t"),
            ("NEWSLETTER_LINK_CHECK_LOCAL", "on"),
        ],
    )
    .await;
    let site = php_site(&app.base, KEY).await;
    let chef = app.verwalter(&["Verwaltung"]).await;
    let (s, a) = app
        .k_post(
            &chef,
            1,
            "link-address",
            json!({"mode": "website", "url": site.url}),
        )
        .await;
    assert_eq!(s, 200, "{a}");

    let storage = chat_ablage().await;
    app.foto_quellen(&storage).await;
    let tester = unique("foto-weg-a");
    app.pruefadressen(&tester).await;
    let reader = unique("foto-leser");
    app.kontakt(&reader, "subscribed").await;
    let mut mcp = app.mcp(&[]);
    let (f, t, photo) = mcp.werkzeug(
        "foto_uebernehmen",
        json!({"link": format!("{storage}/anhang/foto.jpg"), "beschreibung": "Wartezimmer"}),
    );
    assert!(!f, "{t}");
    let stored = photo["url"].as_str().unwrap().to_string();
    let subject = format!("Foto {}", &tester[4..20]);
    let (f, t, draft) = mcp.werkzeug(
        "entwurf_speichern",
        json!({"betreff": subject, "text": format!("Bild: {stored}"),
               "html": format!("<p>Neu.</p>{}", photo["html"].as_str().unwrap())}),
    );
    assert!(!f, "{t}");
    let (f, t, _) = mcp.werkzeug("test_mail_senden", json!({"id": draft["id"]}));
    assert!(!f, "{t}");

    // The real send carries the unsubscribe headers; the test mail only gives the release code.
    let test = app.mail_id(&tester, &format!("[Test] {subject}")).await;
    let code = code_aus(&app.mail_text(&test).await);
    without_system_address(&app, &test).await;
    let (f, t, _) = mcp.werkzeug(
        "freigeben",
        json!({"id": draft["id"], "freigabe_code": code}),
    );
    assert!(!f, "{t}");

    let id = app.mail_id(&reader, &subject).await;
    let message: Value = app
        .http
        .get(format!("{}/api/v1/message/{id}", app.mailpit))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let html = message["HTML"].as_str().unwrap().to_string();
    let text = message["Text"].as_str().unwrap().to_string();
    let headers = app.mail_headers(&id).await.to_string();
    // Decoded parts as well as the raw mail: quoted-printable may split an address across lines.
    let system = app.base.trim_start_matches("http://");
    for part in [&html, &text, &headers] {
        assert!(!part.contains(system), "system address in mail:\n{part}");
        assert!(!part.contains("/c/"), "customer path in mail:\n{part}");
    }
    without_system_address(&app, &id).await;
    assert!(
        headers.contains(&format!("{}?action=unsubscribe", site.url)),
        "{headers}"
    );
    assert!(text.contains(&format!("{}?action=", site.url)), "{text}");
    let prefix = format!("src=\"{}?action=photo&amp;id=", site.url);
    let start = html.find(&prefix).expect("photo through the website page") + "src=\"".len();
    let src = html[start..]
        .split('"')
        .next()
        .unwrap()
        .replace("&amp;", "&");

    let shown = app.http.get(&src).send().await.unwrap();
    assert_eq!(shown.status(), 200);
    assert_eq!(shown.headers()["content-type"], "image/jpeg");
    let original = app
        .http
        .get(&stored)
        .send()
        .await
        .unwrap()
        .bytes()
        .await
        .unwrap();
    assert_eq!(shown.bytes().await.unwrap(), original);
}
