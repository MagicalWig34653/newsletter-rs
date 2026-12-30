//! HTML of the sign-up forms (card 656D40E8) against a real MariaDB: template of a newsletter and own HTML of a form
//! from the draft to the website, versions, the own right, the assistant, and what is refused.

#[path = "gemeinsam/aufbau.rs"]
mod aufbau;
use aufbau::{MemMailer, datenbank, options, rp};

use axum::Router;
use axum::body::Body;
use axum::extract::ConnectInfo;
use axum::http::{Request, StatusCode};
use chrono::{DateTime, Duration, TimeZone, Utc};
use http_body_util::BodyExt;
use newsletter::benutzer::{self, EDIT_FORM_HTML, RECHTE};
use newsletter::installation::Installation;
use newsletter::passkey::testgeraet;
use newsletter::proxy::TrustedProxies;
use newsletter::store::Store;
use newsletter::web::{Options, router};
use serde_json::{Value, json};
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use tower::ServiceExt;

const PUBLIC: &str = "http://news.example.test";
const DENIED: &str = "Dafür fehlt dir das Recht.";

struct Env {
    app: Router,
    st: Store,
    now: Arc<Mutex<DateTime<Utc>>>,
    mcp: Arc<newsletter::mcp::Server>,
}

struct Resp {
    status: StatusCode,
    body: String,
}

impl Resp {
    fn json(&self) -> Value {
        serde_json::from_str(&self.body).unwrap_or_else(|e| panic!("no JSON ({e}): {}", self.body))
    }
    fn ok(&self) -> Value {
        assert_eq!(self.status, StatusCode::OK, "{}", self.body);
        self.json()
    }
}

struct Person {
    id: u64,
    token: String,
    csrf: String,
}

async fn env() -> Env {
    let st = datenbank("newsletter@example.test").await;
    let now = Arc::new(Mutex::new(
        Utc.with_ymd_and_hms(2026, 12, 29, 10, 0, 0).unwrap(),
    ));
    let n = now.clone();
    let installation = Installation::neu(false, vec![], TrustedProxies::default());
    let o = options(&st, Arc::new(MemMailer::default()), PUBLIC, installation);
    let mcp = o.mcp.clone();
    let app = router(Options {
        clock: Arc::new(move || *n.lock().unwrap()),
        passkey: Some(rp(PUBLIC)),
        ..o
    });
    Env { app, st, now, mcp }
}

impl Env {
    fn t(&self) -> DateTime<Utc> {
        *self.now.lock().unwrap()
    }

    fn later(&self, d: Duration) {
        *self.now.lock().unwrap() += d;
    }

    async fn send(&self, mut r: Request<Body>) -> Resp {
        r.extensions_mut()
            .insert(ConnectInfo(SocketAddr::from(([192, 0, 2, 1], 40000))));
        let res = self.app.clone().oneshot(r).await.unwrap();
        let status = res.status();
        let bytes = res.into_body().collect().await.unwrap().to_bytes();
        Resp {
            status,
            body: String::from_utf8_lossy(&bytes).into_owned(),
        }
    }

    async fn get(&self, p: &Person, uri: &str) -> Resp {
        let b = Request::builder()
            .uri(uri)
            .header("cookie", format!("nl_verwaltung={}", p.token));
        self.send(b.body(Body::empty()).unwrap()).await
    }

    async fn post(&self, p: &Person, uri: &str, v: Value) -> Resp {
        let b = Request::builder()
            .method("POST")
            .uri(uri)
            .header("content-type", "application/json")
            .header("origin", PUBLIC)
            .header("cookie", format!("nl_verwaltung={}", p.token))
            .header("x-csrf-token", &p.csrf);
        self.send(b.body(Body::from(v.to_string())).unwrap()).await
    }

    /// What a website gets for a form; `origin` like a browser on another website sends it.
    async fn website(&self, public_id: &str) -> Resp {
        let b = Request::builder()
            .uri(format!("/embed/forms/{public_id}"))
            .header("origin", "https://www.example.test");
        self.send(b.body(Body::empty()).unwrap()).await
    }

    /// Publishing and going back name the state the person saw, as the editor does.
    async fn agree(&self, p: &Person, url: &str, step: &str) -> Resp {
        let seen = self.get(p, url).await.ok()["revision"].clone();
        self.post(p, &format!("{url}/{step}"), json!({"revision": seen}))
            .await
    }

    /// The same for the assistant: first the question, then the answer with its revision.
    async fn agree_in_chat(
        &self,
        p: &Person,
        tool: &str,
        mut args: Value,
    ) -> (bool, Value, String) {
        let (_, state, _) = self
            .tool(p, "form_template", json!({"way": args["way"]}))
            .await;
        args["confirm"] = json!(true);
        args["revision"] = state["revision"].clone();
        self.tool(p, tool, args).await
    }

    async fn session(&self, id: u64) -> Person {
        let (token, csrf) = benutzer::sitzung_anlegen(&self.st, id, "192.0.2.1", self.t())
            .await
            .unwrap();
        Person { id, token, csrf }
    }

    async fn admin(&self) -> Person {
        let (id, _) = testgeraet::person(
            &self.st,
            &rp(PUBLIC),
            "chef@example.test",
            "Chef",
            &["Verwaltung"],
            self.t(),
        )
        .await;
        self.session(id).await
    }

    async fn with_rights(&self, name: &str, rights: &[&str]) -> Person {
        benutzer::create_role(&self.st, name, "", rights, "web", None, self.t())
            .await
            .unwrap();
        let (id, _) = benutzer::anlegen(
            &self.st,
            &format!("{}@example.test", name.to_lowercase()),
            name,
            &[name],
            None,
            benutzer::link_ttl(),
            self.t(),
        )
        .await
        .unwrap();
        self.session(id).await
    }

    async fn form(&self, p: &Person, v: Value) -> Value {
        self.post(p, "/admin/api/ways", v).await.ok();
        let all = self.get(p, "/admin/api/ways").await.ok();
        all.as_array()
            .unwrap()
            .iter()
            .max_by_key(|w| w["id"].as_u64())
            .unwrap()
            .clone()
    }

    async fn tool(&self, p: &Person, tool: &str, args: Value) -> (bool, Value, String) {
        let msg = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call",
                         "params": {"name": tool, "arguments": args}});
        let a = self
            .mcp
            .handle_fuer(&msg.to_string(), Some(p.id))
            .await
            .unwrap();
        let r = &a["result"];
        (
            r["isError"] == json!(true),
            r["structuredContent"].clone(),
            r["content"][0]["text"].as_str().unwrap_or_default().into(),
        )
    }

    async fn log(&self) -> Vec<String> {
        sqlx::query_scalar(
            "SELECT action FROM audit_log WHERE action LIKE 'form_template.%' ORDER BY id",
        )
        .fetch_all(self.st.pool())
        .await
        .unwrap()
    }
}

/// A complete form with its own markup in the consent; `mark` is a class to recognise it by.
fn html(mark: &str) -> String {
    format!(
        "<h3>{{{{heading}}}}</h3>\n<div class=\"row {mark}\">\n  <label class=\"nl-field\">E-Mail-Adresse\n    \
         <input type=\"email\" name=\"email\" class=\"nl-email\"></label>\n</div>\n\
         <label class=\"nl-consent\"><input type=\"checkbox\" name=\"consent\"><span class=\"box\"></span>\n  \
         <span class=\"text\">{{{{consent_text}}}}</span></label>\n\
         <p><a href=\"{{{{privacy_url}}}}\">Datenschutz</a></p>\n\
         <button type=\"submit\" class=\"nl-submit\">{{{{button_label}}}}</button>\n<p class=\"nl-status\"></p>"
    )
}

fn system_form(name: &str) -> Value {
    json!({"name": name, "integration": "domain", "field_source": "system", "heading": "Neues aus der Praxis",
           "button_label": "Dabei sein", "consent_text": "Ja, schickt mir <Post>.",
           "privacy_url": "https://www.example.test/datenschutz"})
}

/// The whole way: the draft stays inside, publishing changes the website, and nothing on the website is touched.
#[tokio::test]
async fn a_published_template_reaches_the_website_without_a_new_code() {
    let e = env().await;
    let p = e.admin().await;
    let way = e.form(&p, system_form("Startseite")).await;
    let id = way["id"].as_u64().unwrap();
    let public_id = way["public_id"].as_str().unwrap();
    let code = way["snippet"].as_str().unwrap().to_string();
    assert!(
        code.contains("/embed/v1.js") && !code.contains("<input"),
        "{code}"
    );
    assert_eq!(way["embed_seen_at"], Value::Null);

    // The template the program brings along, with the texts of the form as text.
    let shipped = e.website(public_id).await.ok()["parts"].to_string();
    for part in [
        "Neues aus der Praxis",
        "Dabei sein",
        "Ja, schickt mir <Post>.",
        "https://www.example.test/datenschutz",
    ] {
        assert!(shipped.contains(part), "{part}: {shipped}");
    }
    let state = e.get(&p, "/admin/api/form-templates/newsletter").await.ok();
    assert_eq!(state["published"], false);
    assert_eq!(
        state["forms"][0]["effect"], "changes",
        "the website asked once: {state}"
    );

    let r = e
        .post(&p, "/admin/api/form-templates/newsletter", json!({}))
        .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.body);
    // As long as the rules allow, more than an ordinary request.
    let long = format!("{}{}", html("long"), "ä".repeat(19_000));
    e.post(
        &p,
        "/admin/api/form-templates/newsletter",
        json!({"html": long}),
    )
    .await
    .ok();

    // A draft, also one with mistakes, changes nothing outside; it cannot be published.
    let url = "/admin/api/form-templates/newsletter";
    let v = e
        .post(&p, url, json!({"html": "<p onclick=\"x()\">halb"}))
        .await
        .ok();
    assert_eq!(v["has_draft"], true);
    assert_eq!(v["html"], "<p onclick=\"x()\">halb", "kept as typed");
    let r = e.agree(&p, url, "publish").await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.body);
    assert_eq!(r.json()["field"], "html");
    assert!(!r.json()["problems"].as_array().unwrap().is_empty());
    assert_eq!(
        e.website(public_id).await.ok()["parts"].to_string(),
        shipped
    );

    e.later(Duration::minutes(1));
    let v = e.post(&p, url, json!({"html": html("one")})).await.ok();
    assert_eq!(v["problems"], json!([]), "{v}");
    assert_eq!(
        e.website(public_id).await.ok()["parts"].to_string(),
        shipped
    );
    e.post(
        &p,
        &format!("{url}/publish"),
        json!({"revision": v["revision"]}),
    )
    .await
    .ok();
    let first = e.website(public_id).await.ok()["parts"].to_string();
    assert!(
        first.contains("row one") && first.contains("Dabei sein"),
        "{first}"
    );
    let again = e.get(&p, "/admin/api/ways").await.ok();
    // But for the room it keeps free, which follows the template.
    let same = |code: &str| {
        let (before, after) = code.split_once(" style=\"").unwrap();
        format!("{before}{}", after.split_once('"').unwrap().1)
    };
    assert_eq!(
        same(again[0]["snippet"].as_str().unwrap()),
        same(&code),
        "the code on the website stays the same"
    );

    // The own HTML of a form: only this form changes, then it goes back.
    let other = e.form(&p, system_form("Fußzeile")).await;
    let own = format!("/admin/api/form-templates/{id}");
    let v = e.get(&p, &own).await.ok();
    assert_eq!(v["html"], html("one"), "it starts with the template");
    e.post(&p, &own, json!({"html": html("two")})).await.ok();
    let v = e.agree(&p, &own, "publish").await.ok();
    assert_eq!(v["own_in_use"], true);
    assert!(e.website(public_id).await.body.contains("row two"));
    assert!(
        e.website(other["public_id"].as_str().unwrap())
            .await
            .body
            .contains("row one")
    );
    let v = e.agree(&p, &own, "use-newsletter").await.ok();
    assert_eq!(v["own_in_use"], false);
    assert!(e.website(public_id).await.body.contains("row one"));

    assert_eq!(
        e.log().await,
        [
            "form_template.draft",
            "form_template.publish",
            "form_template.draft",
            "form_template.publish",
            "form_template.use_newsletter"
        ],
        "one line per step, not per pause while typing"
    );
}

#[tokio::test]
async fn form_template_versions_come_back_as_a_draft_and_drafts_can_be_dropped() {
    let e = env().await;
    let p = e.admin().await;
    let way = e.form(&p, system_form("Startseite")).await;
    let public_id = way["public_id"].as_str().unwrap();
    let url = "/admin/api/form-templates/newsletter";
    for mark in ["one", "two"] {
        e.later(Duration::minutes(1));
        e.post(&p, url, json!({"html": html(mark)})).await.ok();
        e.agree(&p, url, "publish").await.ok();
    }
    let v = e.get(&p, url).await.ok();
    let versions = v["versions"].as_array().unwrap();
    assert_eq!(versions.len(), 2, "{v}");
    assert_eq!(versions[0]["published_by"], "Chef");
    assert_eq!(
        versions[1]["published_at"],
        Value::Null,
        "the shipped template"
    );
    e.later(Duration::minutes(1));
    let v = e
        .post(
            &p,
            &format!("{url}/restore"),
            json!({"version": versions[0]["id"]}),
        )
        .await
        .ok();
    assert_eq!(v["html"], html("one"));
    assert!(
        e.website(public_id).await.body.contains("row two"),
        "still what was published"
    );
    let v = e.post(&p, &format!("{url}/discard"), json!({})).await.ok();
    assert_eq!(
        (&v["has_draft"], &v["html"]),
        (&json!(false), &json!(html("two")))
    );
    let r = e.post(&p, &format!("{url}/discard"), json!({})).await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{}", r.body);
    let r = e
        .post(&p, &format!("{url}/restore"), json!({"version": 999_999}))
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{}", r.body);
    let log = e.log().await;
    assert_eq!(
        log[log.len() - 2..],
        ["form_template.restore", "form_template.discard"]
    );

    // Two people at once: the second one is told instead of overwriting the first.
    let seen = e.get(&p, url).await.ok()["revision"].clone();
    e.later(Duration::minutes(1));
    e.post(&p, url, json!({"html": html("mine"), "revision": seen}))
        .await
        .ok();
    for (step, body) in [
        ("", json!({"html": html("yours"), "revision": seen})),
        ("/publish", json!({"revision": seen})),
        ("/discard", json!({"revision": seen})),
    ] {
        let r = e.post(&p, &format!("{url}{step}"), body).await;
        assert_eq!(r.status, StatusCode::CONFLICT, "{step} {}", r.body);
        assert_eq!(r.json()["conflict"], true, "{step}");
    }
    assert_eq!(e.get(&p, url).await.ok()["html"], html("mine"));
}

/// Everything that could run, load or lead away is refused by the server, whoever asks, and never reaches a website.
#[tokio::test]
async fn hostile_form_html_is_refused_by_the_server_everywhere() {
    let e = env().await;
    let p = e.admin().await;
    let way = e.form(&p, system_form("Startseite")).await;
    let public_id = way["public_id"].as_str().unwrap();
    let before = e.website(public_id).await.body;
    let url = "/admin/api/form-templates/newsletter";
    for bad in [
        "<script>alert(1)</script>",
        "<img src=\"x\" onerror=\"alert(1)\">",
        "<p onclick=\"alert(1)\">x</p>",
        "<a href=\"javascript:alert(1)\">x</a>",
        "<a href=\"&#106;avascript:alert(1)\">x</a>",
        "<iframe src=\"https://other.example.test\"></iframe>",
        "<object data=\"https://other.example.test\"></object>",
        "<form action=\"https://other.example.test\"></form>",
        "<button formaction=\"https://other.example.test\">x</button>",
        "<style>@import 'https://other.example.test'</style>",
        "<p style=\"background:url(http://169.254.169.254/)\">x</p>",
        "<svg><script>alert(1)</script></svg>",
    ] {
        let whole = format!("{}{bad}", html("bad"));
        e.post(&p, url, json!({"html": whole})).await.ok();
        let r = e.agree(&p, url, "publish").await;
        assert_eq!(
            r.status,
            StatusCode::UNPROCESSABLE_ENTITY,
            "{bad}: {}",
            r.body
        );
        let (err, _, text) = e
            .agree_in_chat(&p, "form_template_publish", json!({}))
            .await;
        assert!(
            err && text.starts_with("Nicht veröffentlichbar"),
            "{bad}: {text}"
        );
        // Not even straight into the table: delivery checks again and shows the next one that is fine.
        sqlx::query("UPDATE form_templates SET html = draft_html, published_at = NOW(3)")
            .execute(e.st.pool())
            .await
            .unwrap();
        assert_eq!(e.website(public_id).await.body, before, "{bad}");
        sqlx::query("UPDATE form_templates SET html = NULL, published_at = NULL")
            .execute(e.st.pool())
            .await
            .unwrap();
        // The preview shows what is allowed of it, as a page without scripts.
        let v = e
            .post(&p, &format!("{url}/preview"), json!({"html": whole}))
            .await
            .ok();
        assert!(!v["problems"].as_array().unwrap().is_empty(), "{bad}");
        let page = e.get(&p, v["url"].as_str().unwrap()).await;
        assert_eq!(page.status, StatusCode::OK);
        for word in ["<script", "alert(1)", "other.example.test", "169.254"] {
            assert!(!page.body.contains(word), "{bad}: {word} in {}", page.body);
        }
    }
}

#[tokio::test]
async fn website_look_is_never_read_from_internal_or_foreign_addresses() {
    let e = env().await;
    let p = e.admin().await;
    let (err, _, text) = e
        .tool(
            &p,
            "signup_protection_save",
            json!({"enabled": true, "forms": true, "form_hosts": ["www.example.test"]}),
        )
        .await;
    assert!(!err, "{text}");
    for url in [
        "",
        "http://127.0.0.1/",
        "https://127.0.0.1/",
        "https://[::1]/",
        "https://localhost/",
        "https://169.254.169.254/latest/meta-data/",
        "https://192.168.1.1/",
        "https://other.example.test/",
        "http://www.example.test/",
        "https://user:pw@www.example.test/",
        "https://www.example.test:8443/",
        "file:///etc/passwd",
    ] {
        // Not the limit of requests per minute is meant here.
        e.later(Duration::minutes(1));
        let r = e
            .post(&p, "/admin/api/form-look", json!({"url": url}))
            .await;
        assert_eq!(
            r.status,
            StatusCode::UNPROCESSABLE_ENTITY,
            "{url}: {}",
            r.body
        );
        assert_eq!(r.json()["field"], "url", "{url}");
        let (err, _, _) = e.tool(&p, "form_template_look", json!({"url": url})).await;
        assert!(err, "{url}");
    }
    assert!(e.log().await.is_empty());
    let v = e.get(&p, "/admin/api/form-templates/newsletter").await.ok();
    assert_eq!(v["look"], Value::Null);
}

/// Who manages forms but does not have the right for the HTML can look and preview, and change nothing: neither in
/// the administration nor through the assistant.
#[tokio::test]
async fn changing_form_html_needs_its_own_right() {
    let e = env().await;
    let admin = e.admin().await;
    let way = e.form(&admin, system_form("Startseite")).await;
    let id = way["id"].as_u64().unwrap();
    let all_but: Vec<&str> = RECHTE
        .iter()
        .map(|(r, _)| *r)
        .filter(|r| *r != EDIT_FORM_HTML)
        .collect();
    let p = e.with_rights("Redaktion", &all_but).await;
    for target in ["newsletter".to_string(), id.to_string()] {
        let url = format!("/admin/api/form-templates/{target}");
        e.get(&p, &url).await.ok();
        e.post(&p, &format!("{url}/preview"), json!({"html": html("x")}))
            .await
            .ok();
        for step in ["", "/publish", "/discard", "/restore", "/use-newsletter"] {
            let r = e
                .post(
                    &p,
                    &format!("{url}{step}"),
                    json!({"html": html("x"), "version": 1}),
                )
                .await;
            assert_eq!(r.status, StatusCode::FORBIDDEN, "{url}{step}: {}", r.body);
            assert_eq!(r.json()["recht"], EDIT_FORM_HTML);
        }
    }
    let r = e
        .post(
            &p,
            "/admin/api/form-look",
            json!({"url": "https://www.example.test/"}),
        )
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "{}", r.body);
    let (err, _, text) = e.tool(&p, "form_template", json!({})).await;
    assert!(!err, "{text}");
    for (tool, args) in [
        ("form_template_save", json!({"html": html("x")})),
        ("form_template_discard", json!({})),
        ("form_template_publish", json!({"confirm": true})),
        ("form_template_restore", json!({"version": 1})),
        (
            "form_template_use_newsletter",
            json!({"way": "Startseite", "confirm": true}),
        ),
        (
            "form_template_look",
            json!({"url": "https://www.example.test/"}),
        ),
    ] {
        let (err, _, text) = e.tool(&p, tool, args).await;
        assert!(err && text == DENIED, "{tool}: {text}");
    }
    assert!(e.log().await.is_empty());
    let kept: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM form_templates WHERE html IS NOT NULL OR draft_html IS NOT NULL",
    )
    .fetch_one(e.st.pool())
    .await
    .unwrap();
    assert_eq!(kept, 0);
}

/// The assistant does the same steps; what reaches websites only after the person agreed.
#[tokio::test]
async fn the_assistant_publishes_form_html_only_after_asking() {
    let e = env().await;
    let p = e.admin().await;
    let way = e.form(&p, system_form("Startseite")).await;
    let public_id = way["public_id"].as_str().unwrap();
    e.website(public_id).await.ok();
    let (err, v, text) = e
        .tool(&p, "form_template_save", json!({"html": html("chat")}))
        .await;
    assert!(!err && v["has_draft"] == true, "{text}");
    let (err, _, text) = e.tool(&p, "form_template_publish", json!({})).await;
    assert!(
        err && text.contains("Noch nichts veröffentlicht") && text.contains("„Startseite“"),
        "{text}"
    );
    assert!(!e.website(public_id).await.body.contains("row chat"));
    let (err, _, text) = e
        .agree_in_chat(&p, "form_template_publish", json!({}))
        .await;
    assert!(!err, "{text}");
    assert!(e.website(public_id).await.body.contains("row chat"));

    e.tool(
        &p,
        "form_template_save",
        json!({"way": "Startseite", "html": html("own")}),
    )
    .await;
    let (err, _, text) = e
        .agree_in_chat(&p, "form_template_publish", json!({"way": "Startseite"}))
        .await;
    assert!(!err, "{text}");
    assert!(e.website(public_id).await.body.contains("row own"));
    let (err, _, text) = e
        .tool(
            &p,
            "form_template_use_newsletter",
            json!({"way": "Startseite"}),
        )
        .await;
    assert!(err && text.contains("confirm=true"), "{text}");
    assert!(e.website(public_id).await.body.contains("row own"));
    let (err, _, text) = e
        .agree_in_chat(
            &p,
            "form_template_use_newsletter",
            json!({"way": "Startseite"}),
        )
        .await;
    assert!(!err, "{text}");
    assert!(e.website(public_id).await.body.contains("row chat"));
    let by: Vec<String> = sqlx::query_scalar("SELECT DISTINCT published_by FROM form_templates")
        .fetch_all(e.st.pool())
        .await
        .unwrap();
    assert_eq!(by, ["Chef (Assistent)"]);

    // The person agreed to what they saw: nobody else's change goes out with it.
    let (_, v, _) = e
        .tool(&p, "form_template_save", json!({"html": html("agreed")}))
        .await;
    let other = e
        .with_rights("Kollegin", &["kontakte.lesen", EDIT_FORM_HTML])
        .await;
    e.later(Duration::minutes(1));
    e.post(
        &other,
        "/admin/api/form-templates/newsletter",
        json!({"html": html("changed")}),
    )
    .await
    .ok();
    for args in [
        json!({"confirm": true}),
        json!({"confirm": true, "revision": v["revision"]}),
    ] {
        let (err, _, text) = e.tool(&p, "form_template_publish", args).await;
        assert!(err, "{text}");
    }
    assert!(!e.website(public_id).await.body.contains("row changed"));
    let drafts = e.log().await;
    assert_eq!(
        drafts[drafts.len() - 2..],
        ["form_template.draft", "form_template.draft"],
        "whoever takes a draft over is named too"
    );
}

/// Forms from before keep their fields on the website and their code; forms of another newsletter are out of reach.
#[tokio::test]
async fn other_forms_are_left_alone() {
    let e = env().await;
    let p = e.admin().await;
    let old = e
        .form(&p, json!({"name": "Alt", "integration": "domain"}))
        .await;
    let php = e
        .form(&p, json!({"name": "PHP", "integration": "php"}))
        .await;
    assert_eq!(old["field_source"], "website");
    let code = old["snippet"].as_str().unwrap();
    assert!(
        code.contains("<input") && !code.contains("data-newsletter-form"),
        "{code}"
    );
    e.post(
        &p,
        "/admin/api/form-templates/newsletter",
        json!({"html": html("new")}),
    )
    .await
    .ok();
    e.agree(&p, "/admin/api/form-templates/newsletter", "publish")
        .await
        .ok();
    let now = e.get(&p, "/admin/api/ways").await.ok();
    for (before, now) in [&old, &php].iter().zip(now.as_array().unwrap()) {
        assert_eq!(before["snippet"], now["snippet"]);
    }
    let r = e
        .get(&p, &format!("/admin/api/form-templates/{}", php["id"]))
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{}", r.body);
    for id in [php["public_id"].as_str().unwrap(), "gibt-es-nicht"] {
        let r = e.website(id).await;
        assert_eq!(r.status, StatusCode::NOT_FOUND, "{id}: {}", r.body);
        assert!(!r.body.contains("<input"));
    }

    // The form belongs to another newsletter now: not to be read or changed from here.
    sqlx::query("INSERT INTO mandanten (id, kennung, name) VALUES (2, 'zweite', 'Zweite Praxis')")
        .execute(e.st.pool())
        .await
        .unwrap();
    sqlx::query("UPDATE optin_ways SET mandant_id = 2 WHERE id = ?")
        .bind(old["id"].as_u64())
        .execute(e.st.pool())
        .await
        .unwrap();
    let url = format!("/admin/api/form-templates/{}", old["id"]);
    assert_eq!(e.get(&p, &url).await.status, StatusCode::NOT_FOUND);
    for step in [
        "",
        "/preview",
        "/publish",
        "/discard",
        "/restore",
        "/use-newsletter",
    ] {
        let r = e
            .post(&p, &format!("{url}{step}"), json!({"html": html("x")}))
            .await;
        assert_eq!(r.status, StatusCode::NOT_FOUND, "{step}: {}", r.body);
    }
}

// ---------------------------------------------------------------------- from the independent security review

const TEMPLATE: &str = "/admin/api/form-templates/newsletter";

/// Ten a minute per person, no matter which way.
#[tokio::test]
async fn administration_and_assistant_share_the_limit_for_looks() {
    let e = env().await;
    let p = e.admin().await;
    // An address of this machine: refused before anything is connected or looked up.
    let (err, _, text) = e
        .tool(
            &p,
            "signup_protection_save",
            json!({"enabled": true, "forms": true, "form_hosts": ["127.0.0.1"]}),
        )
        .await;
    assert!(!err, "{text}");
    let url = json!({"url": "https://127.0.0.1/"});
    let mut admin = Vec::new();
    for _ in 0..12 {
        admin.push(
            e.post(&p, "/admin/api/form-look", url.clone())
                .await
                .status
                .as_u16(),
        );
    }
    assert_eq!(admin[9..], [422, 429, 429]);
    let mut last = String::new();
    for _ in 0..30 {
        (_, _, last) = e.tool(&p, "form_template_look", url.clone()).await;
    }
    assert!(last.contains("oft hintereinander"), "call 30: {last}");
}

/// Without the right, without a fresh passkey, without the state seen, from another newsletter or another website.
#[tokio::test]
async fn nobody_else_gets_anything_onto_the_website() {
    let e = env().await;
    let admin = e.admin().await;
    let way = e.form(&admin, system_form("Startseite")).await;
    let public_id = way["public_id"].as_str().unwrap();
    let before = e.website(public_id).await.body;
    let state = e
        .post(&admin, TEMPLATE, json!({"html": html("draft")}))
        .await
        .ok();
    let publish = format!("{TEMPLATE}/publish");

    let all_but: Vec<&str> = RECHTE
        .iter()
        .map(|(r, _)| *r)
        .filter(|r| *r != EDIT_FORM_HTML)
        .collect();
    let forms = e.with_rights("Formulare", &all_but).await;
    let reader = e
        .with_rights("Leserin", &["kontakte.lesen", "assistent.lesen"])
        .await;
    let chat = e
        .with_rights(
            "Chat",
            &["assistent.lesen", "assistent.versenden", "forms.edit_html"],
        )
        .await;
    for p in [&forms, &reader] {
        for args in [
            json!({"confirm": true, "revision": state["revision"]}),
            json!({"confirm": true, "revision": state["revision"], "newsletter": "newsletter"}),
            json!({"confirm": true, "revision": state["revision"], "way": way["id"].to_string()}),
        ] {
            let (err, _, text) = e.tool(p, "form_template_publish", args).await;
            assert!(err, "{text}");
        }
        let r = e
            .post(p, &publish, json!({"revision": state["revision"]}))
            .await;
        assert_eq!(r.status, StatusCode::FORBIDDEN, "{}", r.body);
    }
    // The right to edit alone does not show the state (reading is a right of its own).
    assert_eq!(e.get(&chat, TEMPLATE).await.status, StatusCode::FORBIDDEN);
    assert!(e.tool(&chat, "form_template", json!({})).await.0);

    // The editor themself: without the state, with an old one, without a fresh passkey.
    for body in [
        json!({}),
        json!({"revision": ""}),
        json!({"revision": "-.-.1"}),
        json!({"revision": null}),
    ] {
        let r = e.post(&admin, &publish, body.clone()).await;
        assert_eq!(r.status, StatusCode::CONFLICT, "{body}: {}", r.body);
        let mut args = body.clone();
        args["confirm"] = json!(true);
        assert!(
            e.tool(&admin, "form_template_publish", args).await.0,
            "{body}"
        );
    }
    e.later(Duration::minutes(6));
    let r = e
        .post(&admin, &publish, json!({"revision": state["revision"]}))
        .await;
    assert_eq!(
        (r.status, r.json()["fehler"].clone()),
        (StatusCode::FORBIDDEN, json!("bestaetigung"))
    );

    // Requests of another website, without the token, as a form, for another newsletter.
    for (header, value, status) in [
        ("origin", "https://evil.example.test", 403),
        ("x-csrf-token", "x", 403),
        ("content-type", "text/plain", 415),
        ("x-mandant", "2", 403),
        ("cookie", "nl_verwaltung=x", 401),
    ] {
        let mut r = Request::builder()
            .method("POST")
            .uri(TEMPLATE)
            .header("content-type", "application/json")
            .header("origin", PUBLIC)
            .header("cookie", format!("nl_verwaltung={}", admin.token))
            .header("x-csrf-token", &admin.csrf)
            .body(Body::from(json!({"html": "x"}).to_string()))
            .unwrap();
        r.headers_mut().insert(header, value.parse().unwrap());
        assert_eq!(e.send(r).await.status.as_u16(), status, "{header}");
    }

    // A preview belongs to the person who asked for it, and carries the policy.
    let v = e
        .post(
            &admin,
            &format!("{TEMPLATE}/preview"),
            json!({"html": html("x")}),
        )
        .await
        .ok();
    let url = v["url"].as_str().unwrap();
    e.get(&admin, url).await;
    assert_eq!(e.get(&reader, url).await.status, StatusCode::NOT_FOUND);
    assert_eq!(e.website(public_id).await.body, before);

    // Who manages forms sets the texts: they stay text.
    let (err, _, text) = e
        .tool(&forms, "optin_way_save", json!({"way": "Startseite", "name": "Startseite", "integration": "domain",
              "heading": "<img src=x onerror=alert(1)>", "button_label": "\"><script>", "privacy_url": "javascript:alert(1)"}))
        .await;
    assert!(err, "{text}");
    let (err, _, text) = e
        .tool(
            &forms,
            "optin_way_save",
            json!({"way": "Startseite", "name": "Startseite", "integration": "domain",
              "heading": "<img src=x onerror=alert(1)>", "button_label": "\"><script>"}),
        )
        .await;
    assert!(!err, "{text}");
    let shown = e.website(public_id).await.ok();
    let heading = &shown["parts"][0];
    assert_eq!(
        (heading[0].clone(), heading[3].clone()),
        (json!("h3"), json!(["<img src=x onerror=alert(1)>"]))
    );
}

/// A draft of the full length, as deep as it gets: stored, shown, refused, and the program is still there.
#[tokio::test]
async fn a_deep_draft_is_only_a_mistake() {
    let e = env().await;
    let p = e.admin().await;
    let deep = format!(
        "<label><input type=checkbox name=consent>{}",
        "<b>".repeat(6600)
    );
    let (err, v, text) = e
        .tool(&p, "form_template_save", json!({"html": deep}))
        .await;
    assert!(
        !err && !v["problems"].as_array().unwrap().is_empty(),
        "{text}"
    );
    e.get(&p, TEMPLATE).await.ok();
    e.post(&p, &format!("{TEMPLATE}/preview"), json!({"html": deep}))
        .await
        .ok();
    assert_eq!(
        e.agree(&p, TEMPLATE, "publish").await.status,
        StatusCode::UNPROCESSABLE_ENTITY
    );
}

// ---------------------------------------------------------------------- the draft on the real page, by a link

const PAGE: &str = "https://www.example.test/newsletter?ref=1&nl-preview=old#top";

impl Env {
    async fn allow_website(&self, p: &Person) {
        let (err, _, text) = self
            .tool(
                p,
                "signup_protection_save",
                json!({"enabled": true, "forms": true, "form_hosts": ["www.example.test"]}),
            )
            .await;
        assert!(!err, "{text}");
    }

    /// What the page gets when it was opened with a preview link.
    async fn website_with(&self, public_id: &str, token: &str) -> Value {
        let b = Request::builder()
            .uri(format!("/embed/forms/{public_id}?preview={token}"))
            .header("origin", "https://www.example.test");
        self.send(b.body(Body::empty()).unwrap()).await.ok()
    }

    async fn link(&self, p: &Person, target: &str, body: Value) -> Resp {
        let url = format!("/admin/api/form-templates/{target}/preview-link");
        self.post(p, &url, body).await
    }
}

fn token_of(link: &Value) -> String {
    let url = url::Url::parse(link["url"].as_str().unwrap()).unwrap();
    let tokens: Vec<String> = url
        .query_pairs()
        .filter(|(k, _)| k == "nl-preview")
        .map(|(_, v)| v.into_owned())
        .collect();
    assert_eq!(tokens.len(), 1, "{url}");
    tokens[0].clone()
}

/// Whoever opens the link sees the draft for an hour; everybody else keeps seeing what is published.
#[tokio::test]
async fn a_preview_link_shows_the_draft_only_to_whoever_opens_it_and_expires() {
    let e = env().await;
    let p = e.admin().await;
    e.allow_website(&p).await;
    let way = e.form(&p, system_form("Startseite")).await;
    let id = way["id"].as_u64().unwrap();
    let public_id = way["public_id"].as_str().unwrap();
    e.website(public_id).await.ok();
    e.post(&p, TEMPLATE, json!({"html": html("draft")}))
        .await
        .ok();

    let r = e
        .link(&p, "newsletter", json!({"form": id, "url": PAGE}))
        .await;
    let v = r.ok();
    let url = v["url"].as_str().unwrap();
    assert!(
        url.starts_with("https://www.example.test/newsletter?ref=1&nl-preview="),
        "{url}"
    );
    assert_eq!(v["expires_at"], "2026-12-29T11:00:00", "{v}");
    assert_eq!(e.log().await, ["form_template.draft", "form_template.link"]);
    let token = token_of(&v);
    assert!(token.len() >= 43, "{token}");
    let kept: Vec<String> = sqlx::query_scalar("SELECT token_hash FROM form_preview_links")
        .fetch_all(e.st.pool())
        .await
        .unwrap();
    assert!(
        kept.len() == 1 && !kept[0].contains(&token),
        "only a fingerprint is stored"
    );

    let shown = e.website_with(public_id, &token).await;
    assert!(shown["parts"].to_string().contains("row draft"), "{shown}");
    assert_eq!(
        shown["preview"],
        json!({"state": "draft", "until": "2026-12-29T11:00:00Z"})
    );
    // Visitors, and whoever guesses.
    let visitor = e.website(public_id).await.ok();
    assert!(!visitor["parts"].to_string().contains("row draft"));
    assert_eq!(visitor.get("preview"), None, "{visitor}");
    for wrong in ["", "x", "%00", kept[0].as_str()] {
        let v = e.website_with(public_id, wrong).await;
        assert_eq!(v["parts"], visitor["parts"], "{wrong}");
        assert_eq!(v["preview"], json!({"state": "expired"}), "{wrong}");
    }

    // It follows the draft; one with mistakes is not shown, and after publishing there is none.
    e.later(Duration::minutes(10));
    e.post(&p, TEMPLATE, json!({"html": html("later")}))
        .await
        .ok();
    let v = e.website_with(public_id, &token).await;
    assert!(v["parts"].to_string().contains("row later"));
    e.post(&p, TEMPLATE, json!({"html": "<p>halb"})).await.ok();
    let v = e.website_with(public_id, &token).await;
    assert_eq!(v["parts"], visitor["parts"]);
    assert_eq!(v["preview"], json!({"state": "invalid"}));
    let r = e.link(&p, "newsletter", json!({"form": id})).await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{}", r.body);

    e.post(&p, TEMPLATE, json!({"html": html("last")}))
        .await
        .ok();
    // The page is known from last time.
    let again = e.link(&p, "newsletter", json!({"form": id})).await.ok();
    assert!(
        again["url"]
            .as_str()
            .unwrap()
            .starts_with("https://www.example.test/newsletter?ref=1&"),
        "{again}"
    );
    let state = e.get(&p, TEMPLATE).await.ok();
    assert_eq!(
        state["forms"][0]["page"],
        "https://www.example.test/newsletter?ref=1"
    );
    // An hour after the first one: only the later link still works, not a minute more.
    e.later(Duration::minutes(50));
    let v = e.website_with(public_id, &token).await;
    assert_eq!(v["parts"], visitor["parts"]);
    assert_eq!(v["preview"], json!({"state": "expired"}));
    let second = token_of(&again);
    let v = e.website_with(public_id, &second).await;
    assert_eq!(v["preview"]["state"], "draft");

    let p = e.session(p.id).await;
    e.agree(&p, TEMPLATE, "publish").await.ok();
    let v = e.website_with(public_id, &second).await;
    assert_eq!(v["parts"], e.website(public_id).await.ok()["parts"]);
    assert_eq!(v["preview"], json!({"state": "no_draft"}));
    // Making a new one clears away what is over.
    e.post(&p, TEMPLATE, json!({"html": html("next")}))
        .await
        .ok();
    e.later(Duration::minutes(11));
    e.link(&p, "newsletter", json!({"form": id})).await.ok();
    let n: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM form_preview_links")
        .fetch_one(e.st.pool())
        .await
        .unwrap();
    assert_eq!(n, 1);
}

/// A preview sends nothing: the parts carry no bot check, and signing up knows no preview.
#[tokio::test]
async fn a_link_reaches_only_the_forms_it_was_made_for() {
    let e = env().await;
    let p = e.admin().await;
    e.allow_website(&p).await;
    let mut ids = Vec::new();
    for name in ["Startseite", "Fußzeile", "Kurs"] {
        let mut f = system_form(name);
        f["bot_protection"] = json!("torwache");
        let w = e.form(&p, f).await;
        e.website(w["public_id"].as_str().unwrap()).await.ok();
        ids.push((
            w["id"].as_u64().unwrap(),
            w["public_id"].as_str().unwrap().to_string(),
        ));
    }
    let own = format!("/admin/api/form-templates/{}", ids[2].0);
    e.post(&p, &own, json!({"html": html("published-own")}))
        .await
        .ok();
    e.agree(&p, &own, "publish").await.ok();
    e.later(Duration::minutes(1));
    e.post(&p, &own, json!({"html": html("own-draft")}))
        .await
        .ok();
    e.post(&p, TEMPLATE, json!({"html": html("draft")}))
        .await
        .ok();

    let v = e
        .link(&p, "newsletter", json!({"form": ids[0].0, "url": PAGE}))
        .await
        .ok();
    let all = token_of(&v);
    let v = e
        .link(&p, &ids[2].0.to_string(), json!({"url": PAGE}))
        .await
        .ok();
    let one = token_of(&v);
    for (token, form, state, mark) in [
        (&all, 0, "draft", "row draft"),
        (&all, 1, "draft", "row draft"),
        (&all, 2, "other", "row published-own"),
        (&one, 2, "draft", "row own-draft"),
        (&one, 0, "other", "nl-heading"),
    ] {
        let v = e.website_with(&ids[form].1, token).await;
        assert_eq!(v["preview"]["state"], state, "{form}: {v}");
        let parts = v["parts"].to_string();
        assert!(parts.contains(mark), "{form}: {parts}");
        assert_eq!(parts.contains("nl-check"), state != "draft", "{parts}");
    }

    // A form of another newsletter gives nothing away.
    sqlx::query("INSERT INTO mandanten (id, kennung, name) VALUES (2, 'zweite', 'Zweite Praxis')")
        .execute(e.st.pool())
        .await
        .unwrap();
    sqlx::query("UPDATE optin_ways SET mandant_id = 2 WHERE id = ?")
        .bind(ids[1].0)
        .execute(e.st.pool())
        .await
        .unwrap();
    let v = e.website_with(&ids[1].1, &all).await;
    assert_eq!(v["preview"]["state"], "other", "{v}");
    assert!(!v["parts"].to_string().contains("row draft"));
    let r = e
        .link(&p, "newsletter", json!({"form": ids[1].0, "url": PAGE}))
        .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND, "{}", r.body);
    let r = e
        .link(&p, &ids[1].0.to_string(), json!({"url": PAGE}))
        .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND, "{}", r.body);
    // Who made it is gone: the link goes too.
    sqlx::query("DELETE FROM users WHERE id = ?")
        .bind(p.id)
        .execute(e.st.pool())
        .await
        .unwrap();
    let v = e.website_with(&ids[0].1, &all).await;
    assert_eq!(v["preview"], json!({"state": "expired"}));
}

/// Where a link cannot work the answer says why, and nothing is made.
#[tokio::test]
async fn a_preview_link_is_refused_where_it_cannot_work() {
    let e = env().await;
    let p = e.admin().await;
    let new = e.form(&p, system_form("Startseite")).await;
    let old = e
        .form(&p, json!({"name": "Alt", "integration": "domain"}))
        .await;
    let own = e.form(&p, system_form("Kurs")).await;
    let public_id = new["public_id"].as_str().unwrap();
    e.post(&p, TEMPLATE, json!({"html": html("draft")}))
        .await
        .ok();
    let refused = async |target: &str, body: Value, status: StatusCode, text: &str| {
        let r = e.link(&p, target, body.clone()).await;
        assert_eq!(r.status, status, "{body}: {}", r.body);
        let said = r.json()["fehler"].as_str().unwrap().to_string();
        assert!(said.contains(text), "{body}: {said}");
        r.json()
    };
    let ask = |w: &Value, url: &str| json!({"form": w["id"], "url": url});
    let (conflict, wrong) = (StatusCode::CONFLICT, StatusCode::UNPROCESSABLE_ENTITY);
    // The code is not on the website yet, or holds the fields itself.
    refused("newsletter", ask(&new, PAGE), conflict, "neuen Code").await;
    refused("newsletter", ask(&old, PAGE), conflict, "neuen Code").await;
    refused("newsletter", json!({}), conflict, "Formular").await;
    e.website(public_id).await.ok();
    // Only pages of the websites that are entered.
    refused("newsletter", ask(&new, PAGE), wrong, "keine Website").await;
    e.allow_website(&p).await;
    let v = refused("newsletter", ask(&new, ""), wrong, "Adresse").await;
    assert_eq!(v["field"], "url");
    for bad in [
        "https://other.example.test/",
        "http://www.example.test/",
        "https://user:pw@www.example.test/",
        "https://www.example.test:8443/",
        "javascript:alert(1)",
    ] {
        refused("newsletter", ask(&new, bad), wrong, "").await;
    }
    // No draft; own HTML that the template does not reach.
    refused(
        &new["id"].to_string(),
        json!({"url": PAGE}),
        conflict,
        "keinen Entwurf",
    )
    .await;
    e.website(own["public_id"].as_str().unwrap()).await.ok();
    let url = format!("/admin/api/form-templates/{}", own["id"]);
    e.post(&p, &url, json!({"html": html("own")})).await.ok();
    e.agree(&p, &url, "publish").await.ok();
    refused("newsletter", ask(&own, PAGE), conflict, "eigene Vorlage").await;
    let n: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM form_preview_links")
        .fetch_one(e.st.pool())
        .await
        .unwrap();
    assert_eq!(n, 0);
}

/// Looking is enough for the link, in the administration and through the assistant; without that right there is none.
#[tokio::test]
async fn a_preview_link_needs_the_right_to_look() {
    let e = env().await;
    let admin = e.admin().await;
    e.allow_website(&admin).await;
    let way = e.form(&admin, system_form("Startseite")).await;
    let public_id = way["public_id"].as_str().unwrap();
    e.website(public_id).await.ok();
    e.post(&admin, TEMPLATE, json!({"html": html("draft")}))
        .await
        .ok();
    let body = json!({"form": way["id"], "url": PAGE});
    let reader = e
        .with_rights(
            "Leserin",
            &["kontakte.lesen", "assistent.lesen", "assistent.versenden"],
        )
        .await;
    let other = e
        .with_rights("Texte", &["versand.lesen", "assistent.versenden"])
        .await;
    let v = e.link(&reader, "newsletter", body.clone()).await.ok();
    let shown = e.website_with(public_id, &token_of(&v)).await;
    assert_eq!(shown["preview"]["state"], "draft");
    let r = e.link(&other, "newsletter", body).await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "{}", r.body);

    let args = json!({"form": "Startseite", "url": PAGE});
    let (err, v, text) = e
        .tool(&reader, "form_template_preview_link", args.clone())
        .await;
    assert!(
        !err && text.contains(v["url"].as_str().unwrap()) && text.contains("1 Stunde"),
        "{text}"
    );
    let shown = e.website_with(public_id, &token_of(&v)).await;
    assert_eq!(shown["preview"]["state"], "draft");
    let (err, _, text) = e.tool(&other, "form_template_preview_link", args).await;
    assert!(err && text == DENIED, "{text}");
    assert_eq!(
        e.log().await[1..],
        ["form_template.link", "form_template.link"]
    );
}

// ------------------------------------------------------------------------------------- security review of the link
mod security_review_link {
    use super::*;

    /// A website with the form, and a draft.
    async fn ready() -> (Env, Person, Value) {
        let e = env().await;
        let p = e.admin().await;
        e.allow_website(&p).await;
        let way = e.form(&p, system_form("Startseite")).await;
        e.website(way["public_id"].as_str().unwrap()).await.ok();
        e.post(&p, TEMPLATE, json!({"html": html("draft")}))
            .await
            .ok();
        (e, p, way)
    }

    async fn links(e: &Env) -> i64 {
        sqlx::query_scalar("SELECT COUNT(*) FROM form_preview_links")
            .fetch_one(e.st.pool())
            .await
            .unwrap()
    }

    /// Umlauts grow to six characters each in the stored address.
    #[tokio::test]
    async fn a_long_page_address_is_refused_and_leaves_no_link() {
        let (e, p, way) = ready().await;
        let url = format!("https://www.example.test/{}", "ä".repeat(200));
        let r = e
            .link(&p, "newsletter", json!({"form": way["id"], "url": url}))
            .await;
        assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.body);
        assert_eq!(links(&e).await, 0);
    }

    /// Whoever is locked, or may no longer look, takes their links along.
    #[tokio::test]
    async fn a_link_ends_with_the_access_of_who_made_it() {
        for ending in [
            "UPDATE users SET disabled_at = NOW(3), removed_at = NOW(3) WHERE id = ?",
            "DELETE FROM access_grants WHERE user_id = ?",
        ] {
            let (e, _p, way) = ready().await;
            let id = way["public_id"].as_str().unwrap();
            let reader = e.with_rights("Leserin", &["kontakte.lesen"]).await;
            let body = json!({"form": way["id"], "url": PAGE});
            let v = e.link(&reader, "newsletter", body).await.ok();
            let shown = e.website_with(id, &token_of(&v)).await;
            assert_eq!(shown["preview"]["state"], "draft");
            sqlx::query(ending)
                .bind(reader.id)
                .execute(e.st.pool())
                .await
                .unwrap();
            assert_ne!(e.get(&reader, TEMPLATE).await.status, StatusCode::OK);
            let shown = e.website_with(id, &token_of(&v)).await;
            assert_eq!(shown["preview"], json!({"state": "expired"}), "{ending}");
        }
    }

    /// Ten links per person, also with many requests at once; the newest one works.
    #[tokio::test]
    async fn a_person_has_few_links_and_the_oldest_ends_first() {
        let (e, p, way) = ready().await;
        let body = json!({"form": way["id"], "url": PAGE});
        let all =
            futures_util::future::join_all((0..60).map(|_| e.link(&p, "newsletter", body.clone())))
                .await;
        for r in &all {
            assert_eq!(r.status, StatusCode::OK, "{}", r.body);
        }
        assert_eq!(links(&e).await, 10);
        let v = e.link(&p, "newsletter", body).await.ok();
        assert_eq!(links(&e).await, 10);
        let shown = e
            .website_with(way["public_id"].as_str().unwrap(), &token_of(&v))
            .await;
        assert_eq!(shown["preview"]["state"], "draft");
    }

    /// Whoever may only look neither uses up the links of others nor chooses the page they open next.
    #[tokio::test]
    async fn a_reader_does_not_get_in_the_way_of_others() {
        let (e, p, way) = ready().await;
        let reader = e.with_rights("Leserin", &["kontakte.lesen"]).await;
        let id = &way["id"];
        let first = e
            .link(&p, "newsletter", json!({"form": id, "url": PAGE}))
            .await
            .ok();
        let other = "https://www.example.test/redirect?to=//foreign.example.test";
        for _ in 0..12 {
            e.link(&reader, "newsletter", json!({"form": id, "url": other}))
                .await
                .ok();
        }
        assert_eq!(
            e.get(&p, TEMPLATE).await.ok()["forms"][0]["page"],
            "https://www.example.test/newsletter?ref=1"
        );
        let shown = e
            .website_with(way["public_id"].as_str().unwrap(), &token_of(&first))
            .await;
        assert_eq!(shown["preview"]["state"], "draft");
        // The audit log names form and page, not what else stood in the address.
        let details: Vec<String> = sqlx::query_scalar(
            "SELECT CAST(details AS CHAR) FROM audit_log WHERE action = 'form_template.link' ORDER BY id",
        )
        .fetch_all(e.st.pool())
        .await
        .unwrap();
        assert!(
            details[1].contains("Startseite, www.example.test/redirect"),
            "{details:?}"
        );
        assert!(!details.concat().contains('?'), "{details:?}");
    }

    #[tokio::test]
    async fn hostile_tokens_change_nothing() {
        let (e, _p, way) = ready().await;
        let id = way["public_id"].as_str().unwrap();
        let plain = e.website(id).await.ok();
        for t in [
            "a".repeat(60000),
            "%FF%FE".into(),
            "a&preview=b".into(),
            "%27%20OR%201%3D1--%20".into(),
            "%F0%9F%98%80".into(),
        ] {
            let v = e.website_with(id, &t).await;
            assert_eq!(v["parts"], plain["parts"]);
            assert_eq!(v["preview"]["state"], "expired");
        }
    }

    /// Boxes beside each other, many deep: the code reserves the room of a form, not kilometres.
    #[tokio::test]
    async fn the_reserved_room_has_an_end() {
        let e = env().await;
        let p = e.admin().await;
        let way = e.form(&p, system_form("Startseite")).await;
        let open = format!("<div style=\"display:flex\">{}", "<i></i>".repeat(9));
        let deep = format!("{}{}x{}", html("x"), open.repeat(18), "</div>".repeat(18));
        e.post(&p, TEMPLATE, json!({"html": deep})).await.ok();
        e.agree(&p, TEMPLATE, "publish").await.ok();
        let all = e.get(&p, "/admin/api/ways").await.ok();
        let code = all
            .as_array()
            .unwrap()
            .iter()
            .find(|w| w["id"] == way["id"])
            .unwrap()["snippet"]
            .as_str()
            .unwrap()
            .to_string();
        assert!(code.contains("min-height:80rem"), "{code}");
    }
}
