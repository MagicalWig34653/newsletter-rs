//! "Assign to another customer" and the page per person (card 8466046A, docs/konzept/assign.md) against a real
//! MariaDB: preview, execution, permissions, audit log, old links, and the same through the assistant.

#[path = "gemeinsam/aufbau.rs"]
mod aufbau;
use aufbau::{MemMailer, datenbank, options, rp};

use axum::Router;
use axum::body::Body;
use axum::extract::ConnectInfo;
use axum::http::{Request, StatusCode};
use chrono::Utc;
use http_body_util::BodyExt;
use newsletter::benutzer;
use newsletter::installation::Installation;
use newsletter::mailserver::MANDANT as FIRST;
use newsletter::proxy::TrustedProxies;
use newsletter::store::Store;
use newsletter::web::{Options, router};
use serde_json::{Value, json};
use std::net::SocketAddr;
use std::sync::Arc;
use tower::ServiceExt;

const PUBLIC: &str = "http://news.example.test";

struct Env {
    app: Router,
    st: Store,
    mcp: Arc<newsletter::mcp::Server>,
    /// Second and third customer; the first one is [`FIRST`].
    north: u64,
    south: u64,
}

#[derive(Debug)]
struct Resp {
    status: StatusCode,
    body: String,
}

impl Resp {
    fn json(&self) -> Value {
        serde_json::from_str(&self.body)
            .unwrap_or_else(|e| panic!("no JSON ({e}): {} {}", self.status, self.body))
    }
    fn ok(&self) -> Value {
        assert_eq!(self.status, StatusCode::OK, "{}", self.body);
        self.json()
    }
}

#[derive(Clone)]
struct Who {
    token: String,
    csrf: String,
}

async fn env() -> Env {
    let st = datenbank("newsletter@example.test").await;
    let mail = Arc::new(MemMailer::default());
    let north = newsletter::mandanten::anlegen(&st, "Beispielverein Nord", None, Utc::now())
        .await
        .unwrap();
    let south = newsletter::mandanten::anlegen(&st, "Beispielladen Süd", None, Utc::now())
        .await
        .unwrap();
    newsletter::newsletter::abgleichen(&st).await.unwrap();
    let installation = Installation::neu(false, vec![], TrustedProxies::default());
    let o = options(&st, mail.clone(), PUBLIC, installation);
    let mcp = o.mcp.clone();
    let app = router(Options {
        passkey: Some(rp(PUBLIC)),
        ..o
    });
    Env {
        app,
        st,
        mcp,
        north,
        south,
    }
}

impl Env {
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

    async fn get(&self, w: &Who, uri: &str) -> Resp {
        let r = Request::builder()
            .uri(uri)
            .header("cookie", format!("nl_verwaltung={}", w.token));
        self.send(r.body(Body::empty()).unwrap()).await
    }

    async fn post(&self, w: &Who, uri: &str, v: Value) -> Resp {
        let r = Request::builder()
            .method("POST")
            .uri(uri)
            .header("content-type", "application/json")
            .header("origin", PUBLIC)
            .header("x-mail-bestaetigt", "ja")
            .header("x-csrf-token", &w.csrf)
            .header("cookie", format!("nl_verwaltung={}", w.token));
        self.send(r.body(Body::from(v.to_string())).unwrap()).await
    }

    /// Like `post`, with another customer chosen.
    async fn post_at(&self, w: &Who, customer: u64, uri: &str, v: Value) -> Resp {
        let r = Request::builder()
            .method("POST")
            .uri(uri)
            .header("content-type", "application/json")
            .header("origin", PUBLIC)
            .header("x-mandant", customer)
            .header("x-csrf-token", &w.csrf)
            .header("cookie", format!("nl_verwaltung={}", w.token));
        self.send(r.body(Body::from(v.to_string())).unwrap()).await
    }

    async fn preview(&self, w: &Who, v: &Value) -> Value {
        self.post(w, "/verwaltung/api/assign/preview", v.clone())
            .await
            .ok()
    }

    async fn apply(&self, w: &Who, v: &Value, code: &Value) -> Resp {
        let mut v = v.clone();
        v["code"] = code.clone();
        self.post(w, "/verwaltung/api/assign", v).await
    }

    /// Preview, then assign with its code; both must succeed.
    async fn assign(&self, w: &Who, v: Value) -> Value {
        let p = self.preview(w, &v).await;
        assert_eq!(p["blocked"], json!([]), "{p}");
        self.apply(w, &v, &p["code"]).await.ok();
        p
    }

    async fn user(&self, customer: u64, name: &str, groups: &[&str]) -> u64 {
        let email = format!("{}@example.test", name.to_lowercase());
        benutzer::anlegen(
            &self.st.fuer(customer),
            &email,
            name,
            groups,
            None,
            benutzer::link_ttl(),
            Utc::now(),
        )
        .await
        .unwrap()
        .0
    }

    async fn session(&self, id: u64) -> Who {
        let (token, csrf) = benutzer::sitzung_anlegen(&self.st, id, "192.0.2.1", Utc::now())
            .await
            .unwrap();
        Who { token, csrf }
    }

    /// Superadmin "Chef" (the first person), member of the first customer.
    async fn chef(&self) -> Who {
        let id = self.user(FIRST, "Chef", &["Verwaltung"]).await;
        self.session(id).await
    }

    async fn run(&self, sql: &str) -> u64 {
        sqlx::query(sqlx::AssertSqlSafe(sql.to_string()))
            .execute(self.st.pool())
            .await
            .unwrap_or_else(|e| panic!("{sql}: {e}"))
            .last_insert_id()
    }

    async fn number(&self, sql: &str) -> i64 {
        sqlx::query_scalar(sqlx::AssertSqlSafe(sql.to_string()))
            .fetch_one(self.st.pool())
            .await
            .unwrap_or_else(|e| panic!("{sql}: {e}"))
    }

    async fn text(&self, sql: &str) -> String {
        sqlx::query_scalar::<_, Option<String>>(sqlx::AssertSqlSafe(sql.to_string()))
            .fetch_optional(self.st.pool())
            .await
            .unwrap_or_else(|e| panic!("{sql}: {e}"))
            .flatten()
            .unwrap_or_default()
    }

    /// A contact with its subscription in the customer's newsletter; `status` also `ohne` (pre-registered only).
    async fn contact(&self, customer: u64, email: &str, status: &str) -> u64 {
        let token = newsletter::links::new_token();
        let id = self
            .run(&format!(
                "INSERT INTO contacts (mandant_id, email, status, source, unsubscribe_token, consent_text_version) \
                 VALUES ({customer}, '{email}', '{status}', 'test', '{token}', 'v-{customer}')"
            ))
            .await;
        let mut c = self.st.pool().acquire().await.unwrap();
        newsletter::newsletter::abo_abgleichen(&mut c, id)
            .await
            .unwrap();
        id
    }

    async fn tag(&self, customer: u64, name: &str, slug: &str) -> u64 {
        self.run(&format!(
            "INSERT INTO tags (mandant_id, kennung, name) VALUES ({customer}, '{slug}', '{name}')"
        ))
        .await
    }

    async fn tagged(&self, contact: u64, tag: u64) {
        self.run(&format!(
            "INSERT INTO contact_tags (contact_id, tag_id, seit, herkunft) VALUES ({contact}, {tag}, NOW(3), 'formular')"
        ))
        .await;
    }

    async fn campaign(&self, customer: u64, subject: &str, status: &str) -> u64 {
        self.run(&format!(
            "INSERT INTO campaigns (mandant_id, newsletter_id, subject, body_text, status) VALUES ({customer}, \
             (SELECT id FROM newsletters WHERE mandant_id = {customer} AND standard = 1), '{subject}', 'x', '{status}')"
        ))
        .await
    }

    async fn delivery(&self, campaign: u64, contact: u64) {
        self.run(&format!(
            "INSERT INTO deliveries (campaign_id, contact_id, status, next_attempt_at) \
             VALUES ({campaign}, {contact}, 'sent', NOW(3))"
        ))
        .await;
    }

    async fn owner(&self, table: &str, id: u64) -> u64 {
        self.number(&format!(
            "SELECT CAST(mandant_id AS SIGNED) FROM {table} WHERE id = {id}"
        ))
        .await as u64
    }

    /// Audit entries of the assignment: (customer, way, action).
    async fn audit(&self) -> Vec<(u64, String, String)> {
        sqlx::query_as(
            "SELECT mandant_id, actor, action FROM audit_log WHERE action LIKE 'assigned%' ORDER BY id",
        )
        .fetch_all(self.st.pool())
        .await
        .unwrap()
    }

    async fn mcp(&self, user: Option<u64>, tool: &str, args: Value) -> (bool, Value, String) {
        let msg = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call",
                         "params": {"name": tool, "arguments": args}});
        let a = self.mcp.handle_fuer(&msg.to_string(), user).await.unwrap();
        let r = &a["result"];
        (
            r["isError"] == json!(true),
            r["structuredContent"].clone(),
            r["content"][0]["text"].as_str().unwrap_or_default().into(),
        )
    }

    /// Status of the public unsubscribe check for a link token on a host (system address: `news.example.test`).
    async fn unsubscribe_link(&self, host: &str, token: &str) -> StatusCode {
        let r = Request::builder()
            .uri(format!("/api/abmelden?token={token}"))
            .header("host", host);
        self.send(r.body(Body::empty()).unwrap()).await.status
    }

    async fn token_of(&self, contact: u64) -> String {
        self.text(&format!(
            "SELECT unsubscribe_token FROM abos WHERE contact_id = {contact}"
        ))
        .await
    }
}

fn request(object_type: &str, ids: &[u64], target: u64) -> Value {
    json!({"object_type": object_type, "ids": ids, "target_customer": target})
}

fn lines(p: &Value, key: &str) -> String {
    p[key]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(Value::as_str)
                .collect::<Vec<_>>()
                .join(" | ")
        })
        .unwrap_or_default()
}

#[tokio::test]
async fn person_is_assigned_with_groups_of_the_target() {
    let e = env().await;
    let w = e.chef().await;
    let mia = e.user(e.north, "Mia", &["Adresspflege"]).await;
    let group = e
        .number(&format!(
            "SELECT CAST(id AS SIGNED) FROM user_groups WHERE mandant_id = {} AND name = 'Verwaltung'",
            e.south
        ))
        .await;
    let mut r = request("person", &[mia], e.south);
    r["source_customer"] = json!(e.north);
    // Without a group of the target the person could do nothing there.
    let p = e.preview(&w, &r).await;
    assert!(lines(&p, "blocked").contains("Gruppe"), "{p}");
    r["group_ids"] = json!([group]);
    let p = e.assign(&w, r).await;
    assert!(lines(&p, "moves").contains("Mia"), "{p}");
    assert!(lines(&p, "changes").contains("Adresspflege"), "{p}");
    assert!(lines(&p, "warnings").contains("Gruppen"), "{p}");
    let member = e
        .number(&format!(
            "SELECT CAST(mandant_id AS SIGNED) FROM mandant_mitglieder WHERE user_id = {mia}"
        ))
        .await;
    assert_eq!(member as u64, e.south);
    assert_eq!(
        e.audit().await,
        vec![
            (e.north, "web".into(), "assigned_out".into()),
            (e.south, "web".into(), "assigned_in".into())
        ]
    );
}

#[tokio::test]
async fn only_who_manages_all_customers_may_assign() {
    let e = env().await;
    e.chef().await;
    let admin = e.user(e.north, "Nora", &["Verwaltung"]).await;
    let w = e.session(admin).await;
    let c = e.contact(e.north, "a@example.test", "subscribed").await;
    let mut r = request("recipient", &[c], e.south);
    r["consent_confirmed"] = json!(true);
    for uri in ["/verwaltung/api/assign/preview", "/verwaltung/api/assign"] {
        let a = e.post(&w, uri, r.clone()).await;
        assert_eq!(a.status, StatusCode::FORBIDDEN, "{}", a.body);
    }
    for uri in ["/verwaltung/api/assign/targets", "/verwaltung/api/people/1"] {
        let expected = if uri.ends_with("targets") {
            StatusCode::FORBIDDEN
        } else {
            // The page exists for a customer's administration, but only for its own members.
            StatusCode::NOT_FOUND
        };
        assert_eq!(e.get(&w, uri).await.status, expected, "{uri}");
    }
    let a = e
        .post(
            &w,
            "/verwaltung/api/people/1/customers",
            json!({"action": "unlock"}),
        )
        .await;
    assert_eq!(a.status, StatusCode::FORBIDDEN);
    let args =
        json!({"object_type": "recipient", "ids": [c], "target_customer": "Beispielladen Süd"});
    for (tool, args) in [
        ("assign_to_newsletter", args),
        ("people", json!({})),
        (
            "person_newsletters",
            json!({"action": "unlock", "email": "nora@example.test"}),
        ),
    ] {
        let (failed, _, text) = e.mcp(Some(admin), tool, args).await;
        assert!(failed && text.contains("alle Newsletter"), "{tool}: {text}");
    }
    assert_eq!(e.owner("contacts", c).await, e.north);
    assert!(e.audit().await.is_empty());
}

#[tokio::test]
async fn recipients_move_merge_and_keep_their_links() {
    let e = env().await;
    let w = e.chef().await;
    let moved = e.contact(e.north, "moved@example.test", "subscribed").await;
    let dissolved = e
        .contact(e.north, "both@example.test", "unsubscribed")
        .await;
    let kept = e.contact(e.south, "both@example.test", "subscribed").await;
    let tag = e.tag(e.north, "Kurs", "kurs").await;
    e.tagged(moved, tag).await;
    let done = e.campaign(e.north, "Alt", "done").await;
    e.delivery(done, moved).await;
    let (moved_token, old_token) = (e.token_of(moved).await, e.token_of(dissolved).await);

    let mut r = request("recipient", &[moved, dissolved], e.south);
    let p = e.preview(&w, &r).await;
    assert_eq!(p["needs_consent"], true, "{p}");
    assert!(lines(&p, "existing").contains("both@example.test"), "{p}");
    assert!(lines(&p, "warnings").contains("trennen"), "{p}");
    // Without the confirmed consent nothing happens.
    let a = e.apply(&w, &r, &p["code"]).await;
    assert_eq!(a.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", a.body);
    r["consent_confirmed"] = json!(true);

    // Something changed since the preview: nothing happens, the new preview comes back.
    e.tagged(dissolved, tag).await;
    let a = e.apply(&w, &r, &p["code"]).await;
    assert_eq!(a.status, StatusCode::CONFLICT, "{}", a.body);
    assert_ne!(a.json()["preview"]["code"], p["code"]);
    assert_eq!(e.owner("contacts", moved).await, e.north);

    e.assign(&w, r).await;
    assert_eq!(e.owner("contacts", moved).await, e.south);
    let at_south = format!(
        "SELECT COUNT(*) FROM abos a JOIN newsletters n ON n.id = a.newsletter_id \
         WHERE a.contact_id = {moved} AND n.mandant_id = {}",
        e.south
    );
    assert_eq!(e.number(&at_south).await, 1);
    assert_eq!(
        e.text(&format!(
            "SELECT t.name FROM contact_tags ct JOIN tags t ON t.id = ct.tag_id \
             WHERE ct.contact_id = {moved} AND t.mandant_id = {}",
            e.south
        ))
        .await,
        "Kurs"
    );
    // Unsubscribed stays unsubscribed, both proofs stay.
    assert_eq!(
        e.text(&format!("SELECT status FROM contacts WHERE id = {kept}"))
            .await,
        "unsubscribed"
    );
    assert_eq!(
        e.number(&format!(
            "SELECT COUNT(*) FROM contacts WHERE id = {dissolved}"
        ))
        .await,
        0
    );
    let proof = e
        .text(&format!(
            "SELECT record FROM merged_consents WHERE contact_id = {kept}"
        ))
        .await;
    assert!(proof.contains(&format!("v-{}", e.north)), "{proof}");
    // The old report keeps its number without the address.
    assert_eq!(
        e.number(&format!(
            "SELECT COUNT(*) FROM deliveries WHERE campaign_id = {done} AND contact_id IS NULL"
        ))
        .await,
        1
    );
    for token in [&moved_token, &old_token] {
        assert_eq!(
            e.unsubscribe_link("news.example.test", token).await,
            StatusCode::OK
        );
    }
}

/// Contact groups belong to the old customer; a confirmation mail that is still waiting goes along.
#[tokio::test]
async fn a_moved_recipient_leaves_contact_groups_and_keeps_the_waiting_mail() {
    let e = env().await;
    let w = e.chef().await;
    let moved = e.contact(e.north, "moved@example.test", "subscribed").await;
    let dissolved = e.contact(e.north, "both@example.test", "subscribed").await;
    let kept = e.contact(e.south, "both@example.test", "subscribed").await;
    let tag = e.tag(e.north, "Kurs", "kurs").await;
    let group = sqlx::query("INSERT INTO contact_groups (mandant_id, name) VALUES (?, 'Kursraum')")
        .bind(e.north)
        .execute(e.st.pool())
        .await
        .unwrap()
        .last_insert_id();
    for c in [moved, dissolved] {
        sqlx::query("INSERT INTO contact_group_members (group_id, contact_id, added_at) VALUES (?, ?, NOW(3))")
            .bind(group)
            .bind(c)
            .execute(e.st.pool())
            .await
            .unwrap();
        sqlx::query(
            "INSERT INTO confirmation_queue (mandant_id, contact_id, tag_id, token, next_attempt_at) \
             VALUES (?, ?, ?, ?, NOW(3))",
        )
        .bind(e.north)
        .bind(c)
        .bind(tag)
        .bind(format!("{c:0>43}"))
        .execute(e.st.pool())
        .await
        .unwrap();
        // The open request the waiting mail belongs to; no tag yet.
        sqlx::query(
            "INSERT INTO tag_anmeldungen (mandant_id, tag_id, tag_name, email, token, einwilligung_version, \
             quelle, signup_at, expires_at, contact_id) SELECT ?, ?, 'Kurs', email, ?, 'staff', 'web', NOW(3), NOW(3), id \
             FROM contacts WHERE id = ?",
        )
        .bind(e.north)
        .bind(tag)
        .bind(format!("{c:0>43}"))
        .bind(c)
        .execute(e.st.pool())
        .await
        .unwrap();
    }

    let mut r = request("recipient", &[moved, dissolved], e.south);
    r["consent_confirmed"] = json!(true);
    e.assign(&w, r).await;

    assert_eq!(
        e.number("SELECT COUNT(*) FROM contact_group_members").await,
        0
    );
    for c in [moved, kept] {
        assert_eq!(
            e.number(&format!(
                "SELECT COUNT(*) FROM confirmation_queue q JOIN tags t ON t.id = q.tag_id \
                 WHERE q.contact_id = {c} AND q.mandant_id = {s} AND t.mandant_id = {s}",
                s = e.south
            ))
            .await,
            1
        );
    }
}

#[tokio::test]
async fn a_released_send_blocks_its_recipients() {
    let e = env().await;
    let w = e.chef().await;
    let c = e.contact(e.north, "a@example.test", "subscribed").await;
    let campaign = e.campaign(e.north, "Heute", "approved").await;
    e.delivery(campaign, c).await;
    let mut r = request("recipient", &[c], e.south);
    r["consent_confirmed"] = json!(true);
    let p = e.preview(&w, &r).await;
    assert!(lines(&p, "blocked").contains("Heute"), "{p}");
    let a = e.apply(&w, &r, &p["code"]).await;
    assert_eq!(a.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", a.body);
    assert_eq!(e.owner("contacts", c).await, e.north);
}

/// Old unsubscribe links on the old customer's own address stay valid after further moves (both rows of the table in
/// docs/konzept/assign.md).
#[tokio::test]
async fn old_links_survive_repeated_assignments() {
    for via_domain in [false, true] {
        let e = env().await;
        let w = e.chef().await;
        e.run(&format!(
            "UPDATE mandanten SET link_mode = 'subdomain', link_url = 'https://post.example.test' WHERE id = {}",
            e.north
        ))
        .await;
        e.run(&format!(
            "INSERT INTO customer_hosts (host, mandant_id) VALUES ('post.example.test', {})",
            e.north
        ))
        .await;
        let c = e.contact(e.north, "a@example.test", "subscribed").await;
        let other = e.contact(FIRST, "b@example.test", "subscribed").await;
        let (token, foreign) = (e.token_of(c).await, e.token_of(other).await);
        let mut r = request("recipient", &[c], e.south);
        r["consent_confirmed"] = json!(true);
        e.assign(&w, r).await;
        if via_domain {
            e.assign(&w, request("domain", &[e.north], FIRST)).await;
        } else {
            let mut r = request("recipient", &[c], FIRST);
            r["consent_confirmed"] = json!(true);
            e.assign(&w, r).await;
        }
        assert_eq!(
            e.unsubscribe_link("post.example.test", &token).await,
            StatusCode::OK,
            "via_domain {via_domain}"
        );
        // A customer outside the group stays foreign on this address.
        if !via_domain {
            let c4 = newsletter::mandanten::anlegen(&e.st, "Vierter", None, Utc::now())
                .await
                .unwrap();
            newsletter::newsletter::abgleichen(&e.st).await.unwrap();
            let x = e.contact(c4, "x@example.test", "subscribed").await;
            let x = e.token_of(x).await;
            assert_eq!(
                e.unsubscribe_link("post.example.test", &x).await,
                StatusCode::NOT_FOUND
            );
            assert_eq!(
                e.unsubscribe_link("post.example.test", &foreign).await,
                StatusCode::OK
            );
        }
    }
}

#[tokio::test]
async fn group_moves_with_new_name_and_optionally_its_members() {
    let e = env().await;
    let w = e.chef().await;
    let mia = e.user(e.north, "Mia", &["Adresspflege"]).await;
    e.user(e.north, "Nora", &["Verwaltung"]).await;
    let group = e
        .number(&format!(
            "SELECT CAST(id AS SIGNED) FROM user_groups WHERE mandant_id = {} AND name = 'Adresspflege'",
            e.north
        ))
        .await as u64;
    let mut r = request("group", &[group], e.south);
    r["include_members"] = json!(true);
    let p = e.assign(&w, r).await;
    assert!(lines(&p, "existing").contains("Adresspflege (2)"), "{p}");
    assert_eq!(e.owner("user_groups", group).await, e.south);
    assert_eq!(
        e.number(&format!(
            "SELECT COUNT(*) FROM mandant_mitglieder WHERE user_id = {mia} AND mandant_id = {}",
            e.south
        ))
        .await,
        1
    );
}

#[tokio::test]
async fn tag_takes_entries_and_is_blocked_while_a_draft_uses_it() {
    let e = env().await;
    let w = e.chef().await;
    let tag = e.tag(e.north, "Kurs", "kurs").await;
    e.tag(e.south, "Anderes", "kurs").await;
    let only = e.contact(e.north, "only@example.test", "ohne").await;
    let also = e.contact(e.north, "also@example.test", "subscribed").await;
    e.tagged(only, tag).await;
    e.tagged(also, tag).await;
    let draft = e.campaign(e.north, "Entwurf Kurs", "draft").await;
    e.run(&format!(
        "UPDATE campaigns SET tag_id = {tag} WHERE id = {draft}"
    ))
    .await;
    let mut r = request("tag", &[tag], e.south);
    r["consent_confirmed"] = json!(true);
    let p = e.preview(&w, &r).await;
    assert!(lines(&p, "blocked").contains("Entwurf Kurs"), "{p}");

    e.run(&format!(
        "UPDATE campaigns SET status = 'done' WHERE id = {draft}"
    ))
    .await;
    let p = e.assign(&w, r).await;
    assert!(lines(&p, "changes").contains("kurs-2"), "{p}");
    assert_eq!(e.owner("tags", tag).await, e.south);
    // Only tagged: the address moves. Also subscribed: it stays and gets a second entry at the target.
    assert_eq!(e.owner("contacts", only).await, e.south);
    assert_eq!(e.owner("contacts", also).await, e.north);
    let tagged = e
        .number(&format!(
            "SELECT COUNT(*) FROM contact_tags ct JOIN contacts c ON c.id = ct.contact_id \
             WHERE ct.tag_id = {tag} AND c.mandant_id = {}",
            e.south
        ))
        .await;
    assert_eq!(tagged, 2);
    assert_eq!(
        e.text(&format!(
            "SELECT tag_names FROM campaigns WHERE id = {draft}"
        ))
        .await,
        "Kurs"
    );
}

#[tokio::test]
async fn form_moves_and_the_old_website_may_submit_for_30_days() {
    let e = env().await;
    let w = e.chef().await;
    let key = "example-website-key-0123456789abcdef";
    let secret = newsletter::schluessel::test_schluessel().verschluesseln(key);
    e.run(&format!(
        "UPDATE mandanten SET website_schluessel = '{secret}' WHERE id = {}",
        e.north
    ))
    .await;
    let tag = e.tag(e.north, "Shop", "shop").await;
    let insert = |c: u64, t: u64, id: &str| {
        format!(
            "INSERT INTO optin_ways (mandant_id, public_id, name, tag_id, integration, confirmation_mail) \
             VALUES ({c}, '{id}', 'Website', {t}, 'php', 0)"
        )
    };
    let public_id = "AAAAAAAAAAAAAAAAAAAAAA";
    let way = e.run(&insert(e.north, tag, public_id)).await;
    let other = e.tag(e.south, "Post", "post").await;
    e.run(&insert(e.south, other, "BBBBBBBBBBBBBBBBBBBBBB"))
        .await;
    let p = e.assign(&w, request("form", &[way], e.south)).await;
    assert!(lines(&p, "existing").contains("Website (2)"), "{p}");
    assert_eq!(e.owner("optin_ways", way).await, e.south);
    assert_eq!(e.owner("tags", tag).await, e.south);

    let body = json!({"form_id": public_id, "email": "new@example.test", "consent": true,
                      "reader_ip": "198.51.100.7"})
    .to_string();
    let now = Utc::now().timestamp();
    let signed = Request::builder()
        .method("POST")
        .uri("/api/website/forms")
        .header("x-newsletter-time", now.to_string())
        .header(
            "x-newsletter-signature",
            newsletter::website::signatur(key, now, body.as_bytes()),
        )
        .body(Body::from(body))
        .unwrap();
    let a = e.send(signed).await;
    assert_eq!(a.status, StatusCode::OK, "{}", a.body);
    assert_eq!(
        e.number(&format!(
            "SELECT COUNT(*) FROM contacts WHERE mandant_id = {} AND email = 'new@example.test'",
            e.south
        ))
        .await,
        1
    );
    let days = e
        .number("SELECT CAST(TIMESTAMPDIFF(DAY, NOW(), valid_until) AS SIGNED) FROM former_form_customers")
        .await;
    assert!((29..=30).contains(&days), "{days}");
}

#[tokio::test]
async fn campaigns_move_with_photos_and_numbers() {
    let e = env().await;
    let w = e.chef().await;
    let c = e.contact(e.north, "a@example.test", "subscribed").await;
    let tag = e.tag(e.north, "Kurs", "kurs").await;
    let photo = "p".repeat(43);
    e.run(&format!(
        "INSERT INTO media (customer_id, token, filename, mime, width, height, original_bytes, data, created_at) \
         VALUES ({}, '{photo}', 'foto.jpg', 'image/jpeg', 1, 1, 1, 'x', NOW(3))",
        e.north
    ))
    .await;
    let done = e.campaign(e.north, "Fertig", "done").await;
    e.run(&format!(
        "UPDATE campaigns SET body_html = '<img src=\"/fotos/{photo}.jpg\">' WHERE id = {done}"
    ))
    .await;
    e.delivery(done, c).await;
    let draft = e.campaign(e.north, "Offen", "draft").await;
    e.run(&format!(
        "UPDATE campaigns SET tag_id = {tag} WHERE id = {draft}"
    ))
    .await;
    // The target lacks the draft's tag: without it the draft would go to everyone.
    let p = e.preview(&w, &request("campaign", &[draft], e.south)).await;
    assert!(lines(&p, "blocked").contains("Kurs"), "{p}");
    let other = e.tag(e.south, "Kurs", "kurs").await;
    // One of something is said in the singular.
    let p = e
        .preview(&w, &request("campaign", &[draft, done], e.south))
        .await;
    let moves = lines(&p, "moves");
    assert!(moves.contains("1 Entwurf mit seinen Fotos."), "{moves}");
    assert!(moves.contains("1 Versand mit Zahlen und Fotos."), "{moves}");
    e.assign(&w, request("campaign", &[draft, done], e.south))
        .await;
    for id in [draft, done] {
        assert_eq!(e.owner("campaigns", id).await, e.south);
    }
    assert_eq!(
        e.number(&format!(
            "SELECT CAST(tag_id AS SIGNED) FROM campaigns WHERE id = {draft}"
        ))
        .await as u64,
        other
    );
    assert_eq!(
        e.number(&format!(
            "SELECT CAST(customer_id AS SIGNED) FROM media WHERE token = '{photo}'"
        ))
        .await as u64,
        e.south
    );
    assert_eq!(
        e.number(&format!(
            "SELECT COUNT(*) FROM deliveries WHERE campaign_id = {done} AND contact_id IS NULL"
        ))
        .await,
        1
    );
    let running = e.campaign(e.north, "Läuft", "sending").await;
    let p = e
        .preview(&w, &request("campaign", &[running], e.south))
        .await;
    assert!(!lines(&p, "blocked").is_empty(), "{p}");
}

#[tokio::test]
async fn mail_server_domain_and_website_connection() {
    let e = env().await;
    let w = e.chef().await;
    let server = |c: u64, standard: &str| {
        format!(
            "INSERT INTO mailserver (mandant_id, bezeichnung, host, port, tls, absender_name, absender_adresse, \
             standard) VALUES ({c}, 'Post', 'smtp.example.test', 587, 'required', 'Beispielpraxis', \
             'post@example.test', {standard})"
        )
    };
    let own = e.run(&server(e.north, "1")).await;
    e.run(&server(e.south, "1")).await;
    let draft = e.campaign(e.north, "Offen", "draft").await;
    e.run(&format!(
        "UPDATE campaigns SET mailserver_id = {own} WHERE id = {draft}"
    ))
    .await;
    let p = e.assign(&w, request("mail_server", &[own], e.south)).await;
    assert!(lines(&p, "existing").contains("Post (2)"), "{p}");
    assert_eq!(e.owner("mailserver", own).await, e.south);
    assert_eq!(
        e.number(&format!(
            "SELECT COUNT(*) FROM campaigns WHERE id = {draft} AND mailserver_id IS NULL"
        ))
        .await,
        1
    );
    // The standard server of the first customer sends the sign-in mails.
    let first = e
        .number("SELECT CAST(id AS SIGNED) FROM mailserver WHERE mandant_id = 1 AND standard = 1")
        .await as u64;
    let p = e
        .preview(&w, &request("mail_server", &[first], e.south))
        .await;
    assert!(lines(&p, "blocked").contains("Anmelde"), "{p}");

    e.run(&format!(
        "UPDATE mandanten SET link_mode = 'subdomain', link_url = 'https://post.example.test', \
         website_schluessel = 'v1:a:b:c', turnstile_secret = 'v1:d:e:f' WHERE id = {}",
        e.north
    ))
    .await;
    e.run(&format!(
        "INSERT INTO customer_hosts (host, mandant_id) VALUES ('post.example.test', {})",
        e.north
    ))
    .await;
    e.assign(&w, request("domain", &[e.north], e.south)).await;
    let url = |c: u64| format!("SELECT link_url FROM mandanten WHERE id = {c}");
    assert_eq!(e.text(&url(e.south)).await, "https://post.example.test");
    assert_eq!(e.text(&url(e.north)).await, "");
    assert_eq!(
        e.number(
            "SELECT CAST(mandant_id AS SIGNED) FROM customer_hosts WHERE host = 'post.example.test'"
        )
        .await as u64,
        e.south
    );
    e.assign(&w, request("website_connection", &[e.north], e.south))
        .await;
    let key = |c: u64| format!("SELECT website_schluessel FROM mandanten WHERE id = {c}");
    assert_eq!(e.text(&key(e.south)).await, "v1:a:b:c");
    assert_eq!(e.text(&key(e.north)).await, "");
}

#[tokio::test]
async fn newsletter_takes_everything_into_the_newsletter_of_the_target() {
    let e = env().await;
    let w = e.chef().await;
    let c = e.contact(e.north, "a@example.test", "subscribed").await;
    let tag = e.tag(e.north, "Kurs", "kurs").await;
    e.tagged(c, tag).await;
    let way = e
        .run(&format!(
            "INSERT INTO optin_ways (mandant_id, public_id, name, tag_id) \
             VALUES ({}, 'CCCCCCCCCCCCCCCCCCCCCC', 'Form', {tag})",
            e.north
        ))
        .await;
    let draft = e.campaign(e.north, "Offen", "draft").await;
    e.run(&format!(
        "UPDATE campaigns SET tag_id = {tag} WHERE id = {draft}"
    ))
    .await;
    let done = e.campaign(e.north, "Fertig", "done").await;
    e.delivery(done, c).await;
    let list = e
        .number(&format!(
            "SELECT CAST(id AS SIGNED) FROM newsletters WHERE mandant_id = {}",
            e.north
        ))
        .await as u64;
    let mut r = request("newsletter", &[list], e.south);
    r["consent_confirmed"] = json!(true);
    let p = e.preview(&w, &r).await;
    assert_eq!(p["confirm_name"], "Beispielverein Nord", "{p}");
    let a = e.apply(&w, &r, &p["code"]).await;
    assert_eq!(a.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", a.body);
    r["confirm_name"] = json!("Beispielverein Nord");
    e.assign(&w, r).await;
    for (table, id) in [
        ("contacts", c),
        ("tags", tag),
        ("optin_ways", way),
        ("campaigns", draft),
        ("campaigns", done),
    ] {
        assert_eq!(e.owner(table, id).await, e.south, "{table} {id}");
    }
    // The old customer keeps an empty newsletter.
    let left = format!(
        "SELECT COUNT(*) FROM abos a JOIN newsletters n ON n.id = a.newsletter_id WHERE n.id = {list}"
    );
    assert_eq!(e.number(&left).await, 0);
    assert_eq!(e.owner("newsletters", list).await, e.north);
}

#[tokio::test]
async fn assistant_previews_first_and_assigns_with_the_code() {
    let e = env().await;
    let c = e.contact(e.north, "a@example.test", "subscribed").await;
    let mut args = json!({"object_type": "recipient", "ids": [c], "target_customer": "Beispielladen Süd",
                          "consent_confirmed": true});
    let (failed, d, text) = e.mcp(None, "assign_to_newsletter", args.clone()).await;
    assert!(!failed, "{text}");
    assert_eq!(e.owner("contacts", c).await, e.north);
    args["confirmation_code"] = json!("000000");
    let (failed, _, text) = e.mcp(None, "assign_to_newsletter", args.clone()).await;
    assert!(failed, "{text}");
    args["confirmation_code"] = d["confirmation_code"].clone();
    let (failed, _, text) = e.mcp(None, "assign_to_newsletter", args).await;
    assert!(!failed, "{text}");
    assert_eq!(e.owner("contacts", c).await, e.south);
    assert_eq!(e.audit().await[0].1, "mcp");
}

#[tokio::test]
async fn person_page_adds_removes_and_locks_on_the_last_customer() {
    let e = env().await;
    let w = e.chef().await;
    let mia = e.user(e.north, "Mia", &["Adresspflege"]).await;
    let uri = format!("/verwaltung/api/people/{mia}/customers");
    let page = format!("/verwaltung/api/people/{mia}");
    e.post(
        &w,
        &uri,
        json!({"action": "add", "customer": e.south, "groups": ["Adresspflege"]}),
    )
    .await
    .ok();
    let p = e.get(&w, &page).await.ok();
    let member: Vec<_> = p["customers"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|c| c["member"] == true)
        .collect();
    assert_eq!(member.len(), 2, "{p}");
    e.post(&w, &uri, json!({"action": "remove", "customer": e.south}))
        .await
        .ok();
    let last = json!({"action": "remove", "customer": e.north});
    let a = e.post(&w, &uri, last.clone()).await;
    assert_eq!(a.status, StatusCode::CONFLICT, "{}", a.body);
    let mut yes = last;
    yes["block"] = json!(true);
    e.post(&w, &uri, yes).await.ok();
    let p = e.get(&w, &page).await.ok();
    assert_eq!(p["person"]["blocked"], true, "{p}");
    // Blocked: nothing can be assigned until unlocked.
    let mut r = request("person", &[mia], e.south);
    r["source_customer"] = json!(e.north);
    assert!(!lines(&e.preview(&w, &r).await, "blocked").is_empty());
    e.post(&w, &uri, json!({"action": "unlock"})).await.ok();
    let (failed, d, text) = e.mcp(None, "people", json!({})).await;
    assert!(
        !failed && d["people"].as_array().unwrap().len() == 2,
        "{text}"
    );
    let args = json!({"action": "add", "email": "mia@example.test", "customer": "Beispielladen Süd",
                      "groups": ["Adresspflege"]});
    let (failed, _, text) = e.mcp(None, "person_newsletters", args).await;
    assert!(!failed, "{text}");
}

#[tokio::test]
async fn audit_log_says_in_words_what_was_assigned() {
    let e = env().await;
    let chef = e.chef().await;
    let tag = e.tag(FIRST, "Kurs", "kurs").await;
    let first = e.contact(FIRST, "one@example.test", "subscribed").await;
    let second = e.contact(FIRST, "two@example.test", "subscribed").await;
    e.assign(
        &chef,
        json!({"object_type": "tag", "ids": [tag], "target_customer": e.north}),
    )
    .await;
    e.assign(
        &chef,
        json!({"object_type": "recipient", "ids": [first, second], "target_customer": e.north,
               "consent_confirmed": true}),
    )
    .await;
    let old = e.st.fuer(FIRST).kunde().await.unwrap().name;
    let entry = async |customer: u64, kind: &str| {
        e.text(&format!(
            "SELECT details FROM audit_log WHERE mandant_id = {customer} AND object_type = '{kind}' \
             AND action LIKE 'assigned%'"
        ))
        .await
    };
    assert_eq!(
        entry(FIRST, "tag").await,
        format!("Tag „Kurs“; neuer Newsletter: Beispielverein Nord; Nr. {tag}")
    );
    assert_eq!(
        entry(e.north, "tag").await,
        format!("Tag „Kurs“; bisheriger Newsletter: {old}; Nr. {tag}")
    );
    assert_eq!(
        entry(FIRST, "recipient").await,
        format!("2 Empfänger; neuer Newsletter: Beispielverein Nord; Nr. {first}, {second}")
    );
}

#[tokio::test]
async fn blocked_person_page_names_the_reason() {
    let e = env().await;
    let chef = e.chef().await;
    let mia = e.user(FIRST, "Mia", &["Verwaltung"]).await;
    let old = e.st.fuer(FIRST).kunde().await.unwrap().name;
    let uri = format!("/verwaltung/api/people/{mia}");
    assert_eq!(
        e.get(&chef, &uri).await.ok()["person"]["block"],
        Value::Null
    );
    e.post(
        &chef,
        &format!("{uri}/customers"),
        json!({"action": "remove", "customer": FIRST, "block": true}),
    )
    .await
    .ok();
    let block = e.get(&chef, &uri).await.ok()["person"]["block"].clone();
    assert_eq!(
        block["reason"],
        format!("Letzter Newsletter entfernt: {old}")
    );
    assert_eq!(block["by"], "Chef");
    assert!(block["at"].is_string(), "{block}");
}

/// A customer's administration opens the same page for its own members: only its customer on it, and nothing
/// that reaches beyond it (card 325F6B9C).
#[tokio::test]
async fn customer_admin_edits_members_only_within_the_customer() {
    let e = env().await;
    let chef = e.chef().await;
    let admin_id = e.user(e.north, "Nora", &["Verwaltung"]).await;
    let admin = e.session(admin_id).await;
    let own = e.user(e.north, "Paul", &["Verwaltung"]).await;
    let other = e.user(e.south, "Sven", &["Verwaltung"]).await;
    let both = e.user(e.north, "Bea", &["Verwaltung"]).await;
    let uri = |id: u64, tail: &str| format!("/verwaltung/api/people/{id}{tail}");
    e.post(
        &chef,
        &uri(both, "/customers"),
        json!({"action": "add", "customer": e.south, "groups": ["Verwaltung"]}),
    )
    .await
    .ok();

    // Own member: page with this customer only; every account action works.
    let page = e.get(&admin, &uri(own, "")).await.ok();
    assert_eq!(page["customers"].as_array().unwrap().len(), 1, "{page}");
    assert_eq!(page["may"]["account"], Value::Null, "{page}");
    assert_eq!(page["may"]["remove"], true, "{page}");
    assert_eq!(page["may"]["manages_all"], false, "{page}");
    e.post(&admin, &uri(own, "/name"), json!({"name": "Paula"}))
        .await
        .ok();
    let paul = e.session(own).await;
    e.post(&admin, &uri(own, "/sign-out"), json!({})).await.ok();
    assert_eq!(
        e.get(&paul, "/verwaltung/api/konto/sitzungen").await.status,
        StatusCode::UNAUTHORIZED
    );

    // Someone who is not a member does not exist.
    for r in [
        e.get(&admin, &uri(other, "")).await,
        e.post(&admin, &uri(other, "/name"), json!({"name": "X"}))
            .await,
        e.post(
            &admin,
            &uri(other, "/email"),
            json!({"email": "x@example.test"}),
        )
        .await,
        e.post(&admin, &uri(other, "/sign-out"), json!({})).await,
    ] {
        assert_eq!(r.status, StatusCode::NOT_FOUND, "{}", r.body);
    }

    // Also with access elsewhere: visible, but the account stays untouched and closed, and it does
    // not say who created it (that can be someone of the other customer).
    e.run(&format!(
        "UPDATE users SET created_by = {other} WHERE id IN ({both}, {own})"
    ))
    .await;
    assert_eq!(
        e.get(&admin, &uri(own, "")).await.ok()["created_by"],
        "Sven"
    );
    let page = e.get(&admin, &uri(both, "")).await.ok();
    assert_eq!(page["created_by"], Value::Null, "{page}");
    assert_eq!(page["customers"].as_array().unwrap().len(), 1, "{page}");
    assert!(page["may"]["account"].is_string(), "{page}");
    assert_eq!(page["devices"]["sessions"], json!([]), "{page}");
    assert_eq!(page["sign_in"]["passkeys"], json!([]), "{page}");
    for (tail, body) in [
        ("/name", json!({"name": "X"})),
        ("/email", json!({"email": "x@example.test"})),
        ("/sign-out", json!({})),
        ("/manages-all", json!({"on": true})),
    ] {
        let r = e.post(&admin, &uri(both, tail), body).await;
        assert!(!r.status.is_success(), "{tail}: {} {}", r.status, r.body);
    }
    assert_eq!(
        e.text(&format!("SELECT name FROM users WHERE id = {both}"))
            .await,
        "Bea"
    );

    // The own page is read only; the account is changed under "Mein Konto".
    let page = e.get(&admin, &uri(admin_id, "")).await.ok();
    assert_eq!(page["own"], true, "{page}");
    assert!(page["may"]["account"].is_string(), "{page}");
    for (tail, body) in [("/name", json!({"name": "X"})), ("/sign-out", json!({}))] {
        let r = e.post(&admin, &uri(admin_id, tail), body).await;
        assert!(!r.status.is_success(), "{tail}: {}", r.body);
    }
}

/// Who manages all customers reaches people of every customer, whichever one is chosen, and can hand the
/// right on; a password without a second step is not enough for it.
#[tokio::test]
async fn manages_all_reaches_every_customer_and_can_be_handed_on() {
    let e = env().await;
    let chef = e.chef().await;
    let sven = e.user(e.south, "Sven", &["Verwaltung"]).await;
    let uri = format!("/verwaltung/api/people/{sven}");

    // Sven is only at the third customer; chosen is the first. The page names the customer to lock at.
    e.user(e.south, "Sina", &["Verwaltung"]).await;
    let page = e.get(&chef, &uri).await.ok();
    assert_eq!(page["account_customer"], e.south, "{page}");
    e.post_at(
        &chef,
        e.south,
        &format!("/verwaltung/api/benutzer/{sven}/sperren"),
        json!({}),
    )
    .await
    .ok();
    assert_eq!(e.get(&chef, &uri).await.ok()["person"]["blocked"], true);
    // Name and address can be changed from anywhere.
    e.post(&chef, &format!("{uri}/name"), json!({"name": "Sven S."}))
        .await
        .ok();
    e.post_at(
        &chef,
        e.south,
        &format!("/verwaltung/api/benutzer/{sven}/entsperren"),
        json!({}),
    )
    .await
    .ok();
    assert_eq!(
        e.number(&format!(
            "SELECT COUNT(*) FROM audit_log WHERE object_id = {sven} AND action LIKE 'benutzer.%sperren' \
             AND mandant_id = {}",
            e.south
        ))
        .await,
        2
    );

    e.run(&format!(
        "UPDATE users SET passwort_hash = 'x' WHERE id = {sven}"
    ))
    .await;
    let r = e
        .post(&chef, &format!("{uri}/manages-all"), json!({"on": true}))
        .await;
    assert!(r.body.contains("zweite Stufe"), "{} {}", r.status, r.body);
    e.run(&format!(
        "UPDATE users SET passwort_hash = NULL WHERE id = {sven}"
    ))
    .await;
    e.post(&chef, &format!("{uri}/manages-all"), json!({"on": true}))
        .await
        .ok();
    assert_eq!(e.get(&chef, &uri).await.ok()["person"]["manages_all"], true);
    e.post(&chef, &format!("{uri}/manages-all"), json!({"on": false}))
        .await
        .ok();
    assert_eq!(
        e.get(&chef, &uri).await.ok()["person"]["manages_all"],
        false
    );
}
