//! Bounces with a foreign sender domain (card A4F0A6C5): the envelope sender is the mail server's mailbox only when
//! the sender domain's DKIM entry matches, From stays, and the program reads the bounce from that mailbox (IMAP,
//! read only) and names it in the report of the send.

use super::senders::{dkim_check, fake_net};
use super::*;

#[path = "../fake_imap/mod.rs"]
mod fake_imap;

const MAILBOX: &str = "versand@konto.example.test";

struct Setup {
    app: App,
    chef: Verwalter,
    dns: fake_net::Table,
    imap: fake_imap::Shared,
    imap_port: u16,
    server: u64,
    sender: u64,
}

/// A mail server on Mailpit with a sender of the domain `fremd.example.test` that signs itself; nothing is
/// published in DNS yet.
async fn setup() -> Setup {
    let dns = fake_net::Table::default();
    let dns_address = fake_net::dns_from(dns.clone()).await.to_string();
    let (imap_port, imap) = fake_imap::start().await;
    let app = start_with(
        None,
        None,
        &[
            ("NEWSLETTER_DNS_SERVER", &dns_address),
            ("NEWSLETTER_BOUNCE_POLL_MS", "200"),
        ],
    )
    .await;
    let chef = app.verwalter(&["Verwaltung"]).await;
    let (s, server) = app
        .v_post(
            &chef,
            "mail-servers",
            app.ms_eingabe("Postausgang", "alt@konto.example.test", false),
        )
        .await;
    assert_eq!(s, 200, "{server}");
    let server = server["id"].as_u64().unwrap();
    let (s, created) = app
        .v_post(
            &chef,
            "senders",
            json!({"name": "Beispielpraxis", "address": "post@fremd.example.test", "mail_server": server,
                "dkim_mode": "own"}),
        )
        .await;
    assert_eq!(s, 200, "{created}");
    let sender = created["id"].as_u64().unwrap();
    let (s, r) = app
        .v_post(&chef, "senders/assignment", json!({"sender": sender}))
        .await;
    assert_eq!(s, 200, "{r}");
    Setup {
        app,
        chef,
        dns,
        imap,
        imap_port,
        server,
        sender,
    }
}

impl Setup {
    fn mailbox_input(&self, password: &str) -> Value {
        json!({"host": "127.0.0.1", "port": self.imap_port, "tls": "none", "username": MAILBOX,
            "password": password})
    }

    async fn set_mailbox(&self) {
        let (s, r) = self
            .app
            .v_post(
                &self.chef,
                &format!("mail-servers/{}/bounces", self.server),
                self.mailbox_input(fake_imap::PASSWORD),
            )
            .await;
        assert_eq!(s, 200, "{r}");
    }

    /// Publishes the program's own DKIM entry at the sender domain and returns its value.
    async fn publish_dkim(&self) -> String {
        let record = self.dkim_record().await["entry"]["value"]
            .as_str()
            .unwrap()
            .to_string();
        self.dns.lock().unwrap().insert(
            format!("TXT nl{}._domainkey.fremd.example.test", self.sender),
            vec![record.clone()],
        );
        record
    }

    async fn records(&self) -> Value {
        let (s, r) = self
            .app
            .v_post(
                &self.chef,
                &format!("senders/{}/check", self.sender),
                json!({}),
            )
            .await;
        assert_eq!(s, 200, "{r}");
        r["records"].clone()
    }

    async fn dkim_record(&self) -> Value {
        record(&self.records().await, "dkim")
    }

    /// Sends a newsletter to one new reader and returns (campaign, reader, the mail in Mailpit).
    async fn send_one(&self) -> (String, String, Value) {
        let reader = unique("bounce-reader");
        self.app.kontakt(&reader, "subscribed").await;
        let subject = format!("Nachrichten {reader}");
        let id = self.app.newsletter(&subject);
        self.app.freigeben(&id).await;
        self.app
            .warte_auf_bericht(&id, |b| b["status"] == "done")
            .await;
        let mail = self.app.mail_id(&reader, &subject).await;
        let message: Value = self
            .app
            .http
            .get(format!("{}/api/v1/message/{mail}", self.app.mailpit))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        (id, reader, message)
    }

    async fn raw(&self, message: &Value) -> String {
        let id = message["ID"].as_str().unwrap();
        self.app
            .http
            .get(format!("{}/api/v1/message/{id}/raw", self.app.mailpit))
            .send()
            .await
            .unwrap()
            .text()
            .await
            .unwrap()
    }

    async fn report(&self, campaign: &str) -> Value {
        let (s, r) = self
            .app
            .v_get(&self.chef, &format!("campaigns/{campaign}"))
            .await;
        assert_eq!(s, 200, "{r}");
        r["bericht"].clone()
    }
}

fn record(records: &Value, id: &str) -> Value {
    records
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["id"] == id)
        .unwrap()
        .clone()
}

/// The delivery status notification (RFC 3464) a receiving server sends for `original`.
fn bounce(reader: &str, original: &str) -> String {
    dsn(
        reader,
        original,
        "failed",
        "5.1.1",
        "550 5.1.1 user unknown",
    )
}

fn dsn(reader: &str, original: &str, action: &str, status: &str, diagnostic: &str) -> String {
    let headers = original.split("\r\n\r\n").next().unwrap();
    format!(
        "From: MAILER-DAEMON@mx.example.test\r\nTo: {MAILBOX}\r\n\
         Subject: Undelivered Mail Returned to Sender\r\nMIME-Version: 1.0\r\n\
         Content-Type: multipart/report; report-type=delivery-status; boundary=\"grenze\"\r\n\r\n\
         --grenze\r\nContent-Type: text/plain\r\n\r\nYour message could not be delivered.\r\n\
         --grenze\r\nContent-Type: message/delivery-status\r\n\r\n\
         Reporting-MTA: dns; mx.example.test\r\n\r\n\
         Final-Recipient: rfc822; {reader}\r\nAction: {action}\r\nStatus: {status}\r\n\
         Diagnostic-Code: smtp; {diagnostic}\r\n\r\n\
         --grenze\r\nContent-Type: text/rfc822-headers\r\n\r\n{headers}\r\n\r\n--grenze--\r\n"
    )
}

impl Setup {
    /// The newest confirmation mail to `to`: its mark and its raw source.
    async fn confirmation(&self, to: &str) -> (String, String) {
        let id = self.app.mail_id(to, "Bitte bestätigen").await;
        let headers = self.app.mail_headers(&id).await;
        let mark = headers["X-Newsletter-Delivery"][0]
            .as_str()
            .unwrap_or_else(|| panic!("confirmation mail without mark: {headers}"))
            .to_string();
        assert!(
            mark.len() == 32 && mark.chars().all(|c| c.is_ascii_hexdigit()),
            "{mark}"
        );
        let raw = self.raw(&json!({"ID": id})).await;
        (mark, raw)
    }

    async fn contact_page(&self, email: &str) -> Value {
        let id = self.app.contact(email).await.id;
        let (s, r) = self
            .app
            .v_get(&self.chef, &format!("recipients/{id}"))
            .await;
        assert_eq!(s, 200, "{r}");
        r["kontakt"].clone()
    }

    async fn list(&self, status: &str) -> String {
        let (s, r) = self
            .app
            .v_get(&self.chef, &format!("recipients?statuses={status}"))
            .await;
        assert_eq!(s, 200, "{r}");
        r["empfaenger"].to_string()
    }

    fn deliver(&self, report: String) {
        self.imap
            .lock()
            .unwrap()
            .mails
            .push(("INBOX".into(), report));
    }

    async fn wait_undeliverable(&self, email: &str) -> Value {
        for _ in 0..100 {
            let page = self.contact_page(email).await;
            if page["unzustellbar"] == true {
                return page;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        panic!("{email} never became undeliverable");
    }
}

/// Card 82918C5C: a returned confirmation mail marks the address, whichever way the mail was asked for.
#[tokio::test(flavor = "multi_thread")]
async fn bn_returned_confirmation_mail_marks_the_address() {
    let t = setup().await;
    t.set_mailbox().await;
    let [gone, domain, delayed, full, bystander] =
        ["gone", "nodomain", "delayed", "full", "bystander"].map(unique);

    // Public form and added by hand.
    for email in [&gone, &delayed, &full, &bystander] {
        let r = t
            .app
            .post_json(
                "/api/subscribe",
                json!({"email": email, "einwilligung": true}),
            )
            .await;
        assert_eq!(r.status(), 200);
    }
    let (s, added) = t
        .app
        .v_post(&t.chef, "recipients", json!({"email": domain}))
        .await;
    assert_eq!(s, 200, "{added}");
    // Signed up again after unsubscribing, and a new address for a subscriber.
    let [left, reader, moved] = ["left", "reader", "moved"].map(unique);
    t.app.kontakt(&left, "unsubscribed").await;
    t.app.kontakt(&reader, "subscribed").await;
    let left_id = t.app.contact(&left).await.id;
    let (s, r) = t
        .app
        .v_post(
            &t.chef,
            "resubscribe",
            json!({"contacts": [left_id], "confirmation": "email", "requested": true}),
        )
        .await;
    assert_eq!(s, 200, "{r}");
    let reader_id = t.app.contact(&reader).await.id;
    let (s, r) = t
        .app
        .v_post(
            &t.chef,
            &format!("recipients/{reader_id}/address"),
            json!({"email": moved}),
        )
        .await;
    assert_eq!(s, 200, "{r}");

    let mut mails = std::collections::HashMap::new();
    for email in [&gone, &domain, &delayed, &full, &bystander, &left, &moved] {
        mails.insert(email.clone(), t.confirmation(email).await);
    }
    let marks: std::collections::HashSet<_> = mails.values().map(|(m, _)| m.clone()).collect();
    assert_eq!(marks.len(), mails.len(), "every mail has its own mark");

    let raw = |email: &String| mails[email].1.clone();
    t.deliver(dsn(
        &delayed,
        &raw(&delayed),
        "delayed",
        "4.4.1",
        "451 4.4.1 try later",
    ));
    t.deliver(dsn(
        &delayed,
        &raw(&delayed),
        "failed",
        "4.4.7",
        "451 4.4.7 expired",
    ));
    t.deliver(dsn(
        &full,
        &raw(&full),
        "failed",
        "5.2.2",
        "552 5.2.2 mailbox full",
    ));
    // An unknown mark, although the report names a real address.
    t.deliver(bounce(
        &bystander,
        "X-Newsletter-Delivery: 0123456789abcdef0123456789abcdef",
    ));
    t.deliver(dsn(
        &domain,
        &raw(&domain),
        "failed",
        "5.4.4",
        "X-Postfix; Host or domain name not found. Name service error",
    ));
    t.deliver(bounce(&moved, &raw(&moved)));
    t.deliver(bounce(&left, &raw(&left)));
    t.deliver(bounce(&gone, &raw(&gone)));

    let page = t.wait_undeliverable(&gone).await;
    assert_eq!(page["status"], "pending", "{page}");
    assert_eq!(
        page["undeliverable_reason"], "Dieses Postfach gibt es nicht",
        "{page}"
    );
    assert!(page["undeliverable_since"].is_string(), "{page}");
    let page = t.contact_page(&domain).await;
    assert_eq!(
        page["undeliverable_reason"], "Diese Domain gibt es nicht",
        "{page}"
    );
    assert_eq!(t.contact_page(&left).await["unzustellbar"], true);
    for email in [&delayed, &full, &bystander] {
        let page = t.contact_page(email).await;
        assert_eq!(page["unzustellbar"], false, "{page}");
        assert_eq!(page["status"], "pending", "{page}");
    }
    // The subscriber keeps receiving; only the new address failed.
    let page = t.contact_page(&reader).await;
    assert_eq!(page["unzustellbar"], false, "{page}");
    assert_eq!(
        page["new_address_failure"]["reason"], "Dieses Postfach gibt es nicht",
        "{page}"
    );

    // Filter, overview and the assistant say the same.
    let undeliverable = t.list("undeliverable").await;
    let pending = t.list("pending").await;
    for email in [&gone, &domain] {
        assert!(undeliverable.contains(email.as_str()), "{undeliverable}");
        assert!(!pending.contains(email.as_str()), "{pending}");
    }
    assert!(pending.contains(&delayed) && !undeliverable.contains(&delayed));
    let (_, o) = t.app.v_get(&t.chef, "overview").await;
    assert_eq!(o["unzustellbar"], 3, "{o}");
    assert_eq!(o["unbestaetigt"], 3, "{o}");
    let mut mcp = t.app.mcp(&[]);
    let (failed, text, d) = mcp.werkzeug("contacts", json!({"statuses": ["undeliverable"]}));
    assert!(
        !failed && text.contains(&gone) && text.contains(&domain),
        "{text}"
    );
    assert_eq!(d["total"], 3, "{d}");
    let (failed, text, d) = mcp.werkzeug("contact", json!({"email": domain}));
    assert!(
        !failed && text.contains("unzustellbar: Diese Domain gibt es nicht"),
        "{text}"
    );
    assert_eq!(
        d["undeliverable_reason"], "Diese Domain gibt es nicht",
        "{d}"
    );

    // The page in a real browser, with `UNDELIVERABLE_BROWSER` (scripts/e2e.sh and `make undeliverable-images`).
    if std::env::var_os("UNDELIVERABLE_BROWSER").is_some() {
        for sql in [
            "INSERT INTO roles (name) VALUES ('Nur ansehen')",
            "INSERT INTO role_rights (role_id, `right`) \
             SELECT id, 'kontakte.lesen' FROM roles WHERE name = 'Nur ansehen'",
        ] {
            sqlx::query(sql).execute(t.app.store.pool()).await.unwrap();
        }
        let reader_only = t.app.verwalter(&["Nur ansehen"]).await;
        let mut ids = vec![];
        for email in [&gone, &domain, &reader, &left] {
            ids.push(t.app.contact(email).await.id.to_string());
        }
        undeliverable_browser(
            &t.app,
            &t.chef,
            "returned",
            &[
                ("GONE_ID", &ids[0]),
                ("DOMAIN_ID", &ids[1]),
                ("CHANGED_ID", &ids[2]),
                ("LEFT_ID", &ids[3]),
                ("READONLY_SESSION", &reader_only.token),
            ],
        )
        .await;
    }

    // No newsletter goes to them.
    let subject = format!("Nachrichten {reader}");
    let id = t.app.newsletter(&subject);
    t.app.freigeben(&id).await;
    t.app
        .warte_auf_bericht(&id, |b| b["status"] == "done")
        .await;
    t.app.mail_id(&reader, &subject).await;
    let sent: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM deliveries d JOIN contacts c ON c.id = d.contact_id WHERE c.email IN (?, ?, ?)",
    )
    .bind(&gone)
    .bind(&domain)
    .bind(&left)
    .fetch_one(t.app.store.pool())
    .await
    .unwrap();
    assert_eq!(sent, 0);

    // Sending again (after the pause between two mails) clears the state, with a new mark.
    sqlx::query("DELETE FROM notify_log")
        .execute(t.app.store.pool())
        .await
        .unwrap();
    t.app.mails_loeschen(&[&gone]).await;
    if std::env::var_os("UNDELIVERABLE_BROWSER").is_some() {
        let id = t.app.contact(&gone).await.id.to_string();
        undeliverable_browser(&t.app, &t.chef, "resent", &[("GONE_ID", &id)]).await;
    } else {
        let (s, r) = t
            .app
            .v_post(&t.chef, "recipients", json!({"email": gone}))
            .await;
        assert_eq!((s, &r["bestaetigung_gesendet"]), (200, &json!(true)), "{r}");
    }
    let (mark, _) = t.confirmation(&gone).await;
    assert!(!marks.contains(&mark));
    assert_eq!(t.contact_page(&gone).await["unzustellbar"], false);

    // Whoever confirms after all is no longer undeliverable.
    let mail = t.app.mail_id(&domain, "Bitte bestätigen").await;
    let link = link(&t.app.mail_text(&mail).await, "/confirm");
    let r = t
        .app
        .post_json("/api/confirm", json!({"token": token(&link)}))
        .await;
    assert_eq!(r.status(), 200);
    let page = t.contact_page(&domain).await;
    assert_eq!(
        (&page["status"], &page["unzustellbar"]),
        (&json!("subscribed"), &json!(false)),
        "{page}"
    );
}

/// Card 82918C5C: a confirmation mail the mail server refuses at once looks like a returned one, and the public form
/// answers as for any other address.
#[tokio::test(flavor = "multi_thread")]
async fn bn_refused_confirmation_mail_marks_the_address_and_the_form_tells_nothing() {
    let smtp = teils_ablehnender_smtp().await;
    let app = start_with(None, Some(smtp), &[]).await;
    let chef = app.verwalter(&["Verwaltung"]).await;
    let [fine, public, by_hand, assistant] =
        ["fine", "unbekannt-a", "unbekannt-b", "unbekannt-c"].map(unique);
    let mut answers = vec![];
    for email in [&fine, &public] {
        let r = app
            .post_json(
                "/api/subscribe",
                json!({"email": email, "einwilligung": true}),
            )
            .await;
        answers.push((r.status(), r.text().await.unwrap()));
    }
    assert_eq!(answers[0], answers[1]);

    let (s, r) = app
        .v_post(&chef, "recipients", json!({"email": by_hand}))
        .await;
    assert_eq!(s, 200, "{r}");
    assert_eq!(r["grund"], "unzustellbar", "{r}");
    assert_eq!(r["reason"], "Dieses Postfach gibt es nicht", "{r}");

    let mut mcp = app.mcp(&[]);
    let (failed, text, _) = mcp.werkzeug("contact_add", json!({"email": assistant}));
    assert!(
        failed && text.contains("Dieses Postfach gibt es nicht"),
        "{text}"
    );

    for email in [&public, &by_hand, &assistant] {
        let mut page = Value::Null;
        for _ in 0..100 {
            let id = app.contact(email).await.id;
            page = app.v_get(&chef, &format!("recipients/{id}")).await.1["kontakt"].clone();
            if page["unzustellbar"] == true {
                break;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        assert_eq!(page["unzustellbar"], true, "{email}: {page}");
        assert_eq!(page["status"], "pending", "{page}");
        assert_eq!(
            page["undeliverable_reason"], "Dieses Postfach gibt es nicht",
            "{page}"
        );
    }

    if std::env::var_os("UNDELIVERABLE_BROWSER").is_some() {
        sqlx::query("DELETE FROM notify_log")
            .execute(app.store.pool())
            .await
            .unwrap();
        let id = app.contact(&by_hand).await.id.to_string();
        undeliverable_browser(&app, &chef, "refused", &[("GONE_ID", &id)]).await;
    }
}

/// Card 82918C5C: a refusal that names neither mailbox nor domain (relaying, policy) says nothing about the address.
/// The answer, the page and what is stored agree: the mail could not be sent.
#[tokio::test(flavor = "multi_thread")]
async fn bn_general_refusal_is_a_failed_send_not_an_undeliverable_address() {
    let smtp = teils_ablehnender_smtp().await;
    let app = start_with(None, Some(smtp), &[]).await;
    let chef = app.verwalter(&["Verwaltung"]).await;
    let [by_hand, assistant, reader, moved] =
        ["relayed-a", "relayed-b", "reader", "relayed-c"].map(unique);

    let (s, r) = app
        .v_post(&chef, "recipients", json!({"email": by_hand}))
        .await;
    assert_eq!(s, 200, "{r}");
    assert_eq!(r["grund"], "versand_fehlgeschlagen", "{r}");

    let mut mcp = app.mcp(&[]);
    let (failed, text, _) = mcp.werkzeug("contact_add", json!({"email": assistant}));
    assert!(failed && text.contains("nicht verschicken"), "{text}");

    app.kontakt(&reader, "subscribed").await;
    let reader_id = app.contact(&reader).await.id;
    let (s, r) = app
        .v_post(
            &chef,
            &format!("recipients/{reader_id}/address"),
            json!({"email": moved}),
        )
        .await;
    assert_eq!(s, 200, "{r}");
    assert_eq!(r["ergebnis"], "versand_fehlgeschlagen", "{r}");

    for email in [&by_hand, &assistant, &reader] {
        let id = app.contact(email).await.id;
        let page = app.v_get(&chef, &format!("recipients/{id}")).await.1["kontakt"].clone();
        assert_eq!(page["unzustellbar"], false, "{page}");
        assert_eq!(page["new_address_failure"], Value::Null, "{page}");
    }

    if std::env::var_os("UNDELIVERABLE_BROWSER").is_some() {
        let shown = unique("shown");
        app.kontakt(&shown, "subscribed").await;
        let id = app.contact(&shown).await.id.to_string();
        undeliverable_browser(&app, &chef, "general", &[("READER_ID", &id)]).await;
    }
}

/// Runs e2e/undeliverable.mjs on the state a test has prepared.
async fn undeliverable_browser(app: &App, staff: &Verwalter, mode: &str, vars: &[(&str, &str)]) {
    // The page talks to mail servers that run as tasks of this test: they need the thread while the browser runs.
    let mut node = Command::new("node");
    node.arg(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/e2e/undeliverable.mjs"
    ))
    .env("BASE", &app.base)
    .env("SESSION", &staff.token)
    .env("MODE", mode)
    .envs(vars.iter().copied());
    let status = tokio::task::spawn_blocking(move || node.status())
        .await
        .unwrap()
        .expect("node");
    assert!(status.success(), "browser test");
}

/// The waiting subscriptions of one address with the token of their confirmation link.
async fn waiting_tokens(app: &App, email: &str) -> Vec<(u64, Option<String>)> {
    sqlx::query_as(
        "SELECT a.newsletter_id, a.confirm_token FROM abos a JOIN contacts c ON c.id = a.contact_id \
         WHERE c.email = ? ORDER BY a.newsletter_id",
    )
    .bind(email)
    .fetch_all(app.store.pool())
    .await
    .unwrap()
}

async fn pause_over(app: &App) {
    // Also past the three seconds in which the same confirmed send counts as a double click.
    tokio::time::sleep(std::time::Duration::from_millis(3100)).await;
    sqlx::query("DELETE FROM notify_log")
        .execute(app.store.pool())
        .await
        .unwrap();
}

/// Card FA47360C: every address that waits for its confirmation can be invited again, also when no mail came back.
#[tokio::test(flavor = "multi_thread")]
async fn bn_resend_to_a_waiting_address() {
    let app = start().await;
    let chef = app.verwalter(&["Verwaltung"]).await;
    let browser = std::env::var_os("UNDELIVERABLE_BROWSER").is_some();
    let [waiting, confirmed, left, both, mixed] =
        ["waiting", "confirmed", "left", "both", "mixed"].map(unique);
    let (s, r) = app
        .v_post(&chef, "recipients", json!({"email": waiting}))
        .await;
    assert_eq!(s, 200, "{r}");
    app.kontakt(&confirmed, "subscribed").await;
    app.kontakt(&left, "unsubscribed").await;
    let mut ids = vec![];
    for email in [&waiting, &confirmed, &left] {
        ids.push(app.contact(email).await.id.to_string());
    }

    // Right after the first mail the pause holds.
    if browser {
        undeliverable_browser(
            &app,
            &chef,
            "waiting",
            &[
                ("WAITING_ID", &ids[0]),
                ("CONFIRMED_ID", &ids[1]),
                ("LEFT_ID", &ids[2]),
            ],
        )
        .await;
        assert_eq!(app.mail_count(&waiting).await, 1);
    }
    pause_over(&app).await;
    let before = waiting_tokens(&app, &waiting).await;
    if browser {
        undeliverable_browser(&app, &chef, "waiting-sent", &[("WAITING_ID", &ids[0])]).await;
    } else {
        let (s, r) = app
            .v_post(&chef, "recipients", json!({"email": waiting}))
            .await;
        assert_eq!((s, &r["bestaetigung_gesendet"]), (200, &json!(true)), "{r}");
    }
    assert_eq!(app.mail_count(&waiting).await, 2);
    assert_ne!(waiting_tokens(&app, &waiting).await, before);
    let (_, page) = app.v_get(&chef, &format!("recipients/{}", ids[0])).await;
    assert_eq!(
        page["kontakt"]["resend_newsletters"]
            .as_array()
            .map(Vec::len),
        Some(1),
        "{page}"
    );

    // The assistant does the same with `contact_add`.
    pause_over(&app).await;
    let mut mcp = app.mcp(&[]);
    let (failed, text, d) = mcp.werkzeug("contact_add", json!({"email": waiting}));
    assert!(!failed && d["confirmation_sent"] == true, "{text}");
    assert_eq!(app.mail_count(&waiting).await, 3);

    // Several newsletters: the mail goes to the one that waits, and with two the person chooses.
    let second = sqlx::query(
        "INSERT INTO newsletters (mandant_id, kennung, name) VALUES (1, 'zweiter', 'Zweiter Newsletter')",
    )
    .execute(app.store.pool())
    .await
    .unwrap()
    .last_insert_id();
    let chef = app.verwalter(&["Verwaltung"]).await;
    let first: u64 = sqlx::query_scalar("SELECT id FROM newsletters WHERE standard = 1")
        .fetch_one(app.store.pool())
        .await
        .unwrap();
    for email in [&both, &mixed] {
        let (s, r) = app
            .v_post(
                &chef,
                "recipients",
                json!({"email": email, "newsletter": first}),
            )
            .await;
        assert_eq!(s, 200, "{r}");
        // Signed up for the second one on the website as well, and not confirmed either.
        sqlx::query(
            "INSERT INTO abos (contact_id, newsletter_id, status, signup_at) \
             SELECT id, ?, 'pending', UTC_TIMESTAMP(3) FROM contacts WHERE email = ?",
        )
        .bind(second)
        .bind(email)
        .execute(app.store.pool())
        .await
        .unwrap();
    }
    // `mixed` confirmed the first newsletter only.
    sqlx::query(
        "UPDATE abos a JOIN contacts c ON c.id = a.contact_id \
         SET a.status = 'subscribed', a.confirmed_at = UTC_TIMESTAMP(3), a.confirm_token = NULL \
         WHERE c.email = ? AND a.newsletter_id = ?",
    )
    .bind(&mixed)
    .bind(first)
    .execute(app.store.pool())
    .await
    .unwrap();
    sqlx::query("UPDATE contacts SET status = 'subscribed' WHERE email = ?")
        .bind(&mixed)
        .execute(app.store.pool())
        .await
        .unwrap();
    pause_over(&app).await;
    let both_before = waiting_tokens(&app, &both).await;
    let mixed_before = waiting_tokens(&app, &mixed).await;
    let both_id = app.contact(&both).await.id.to_string();
    let mixed_id = app.contact(&mixed).await.id.to_string();
    let (_, page) = app.v_get(&chef, &format!("recipients/{mixed_id}")).await;
    assert_eq!(
        page["kontakt"]["resend_newsletters"],
        json!([{"id": second, "name": "Zweiter Newsletter"}]),
        "{page}"
    );
    if browser {
        undeliverable_browser(
            &app,
            &chef,
            "waiting-several",
            &[("BOTH_ID", &both_id), ("MIXED_ID", &mixed_id)],
        )
        .await;
    } else {
        for email in [&both, &mixed] {
            let (s, r) = app
                .v_post(
                    &chef,
                    "recipients",
                    json!({"email": email, "newsletter": second}),
                )
                .await;
            assert_eq!((s, &r["bestaetigung_gesendet"]), (200, &json!(true)), "{r}");
        }
    }
    // Only the second newsletter got a new link.
    for (email, before) in [(&both, both_before), (&mixed, mixed_before)] {
        let after = waiting_tokens(&app, email).await;
        assert_eq!(after[0], before[0], "{email}");
        assert_ne!(after[1], before[1], "{email}");
    }
}

// Several threads: the command line blocks its thread while the fake DNS has to answer.
#[tokio::test(flavor = "multi_thread")]
async fn bn_return_address_needs_the_matching_dkim_entry() {
    let t = setup().await;
    t.set_mailbox().await;

    // Nothing published: the return address stays the sender address, and SPF of the sender domain is required.
    let (_, _, mail) = t.send_one().await;
    assert_eq!(mail["ReturnPath"], "post@fremd.example.test", "{mail}");
    assert_eq!(record(&t.records().await, "spf")["optional"], false);

    // Somebody else's key under our selector: still the sender address.
    t.dns.lock().unwrap().insert(
        format!("TXT nl{}._domainkey.fremd.example.test", t.sender),
        vec!["v=DKIM1; k=rsa; p=AAAA".into()],
    );
    let (_, _, mail) = t.send_one().await;
    assert_eq!(mail["ReturnPath"], "post@fremd.example.test", "{mail}");

    // Our key published: the envelope belongs to the mail server's mailbox, From stays, DKIM is valid.
    let key = t.publish_dkim().await;
    let (_, _, mail) = t.send_one().await;
    assert_eq!(mail["ReturnPath"], MAILBOX, "{mail}");
    assert_eq!(mail["From"]["Address"], "post@fremd.example.test", "{mail}");
    let raw = t.raw(&mail).await;
    assert!(raw.contains("d=fremd.example.test"), "{raw}");
    dkim_check::verify(raw.as_bytes(), &key)
        .await
        .unwrap_or_else(|e| panic!("{e}\n{raw}"));

    // And the sender domain needs no SPF entry any more.
    let spf = record(&t.records().await, "spf");
    assert_eq!(spf["optional"], true, "{spf}");
    assert_eq!(spf["status"], "skipped", "{spf}");
    assert!(spf["message"].as_str().unwrap().contains(MAILBOX), "{spf}");
}

#[tokio::test(flavor = "multi_thread")]
async fn bn_bounce_from_the_mailbox_shows_in_the_report_and_only_reads() {
    let t = setup().await;
    t.publish_dkim().await;
    t.set_mailbox().await;
    let (campaign, reader, mail) = t.send_one().await;
    let raw = t.raw(&mail).await;
    assert_eq!(t.report(&campaign).await["sent"], 1);

    // Ordinary mail and a forged report with an unknown mark change nothing; the real one, in the junk folder, does.
    let forged = bounce(
        &reader,
        "Message-ID: <0123456789abcdef0123456789abcdef@example.test>",
    );
    {
        let mut mailbox = t.imap.lock().unwrap();
        let ordinary = "From: jemand@example.test\r\nSubject: Frage\r\nContent-Type: text/plain\r\n\r\nHallo\r\n";
        mailbox.mails.push(("INBOX".into(), ordinary.into()));
        mailbox.mails.push(("INBOX".into(), forged));
        mailbox.mails.push(("Unerwuenscht".into(), ordinary.into()));
        mailbox
            .mails
            .push(("Unerwuenscht".into(), bounce(&reader, &raw)));
    }
    let mut report = Value::Null;
    for _ in 0..100 {
        report = t.report(&campaign).await;
        if !report["failed"].as_array().unwrap().is_empty() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert_eq!(report["failed"][0]["email"], reader.as_str(), "{report}");
    assert!(
        report["failed"][0]["grund"]
            .as_str()
            .unwrap()
            .starts_with("Postfach gibt es nicht"),
        "{report}"
    );
    assert_eq!(report["failed"].as_array().unwrap().len(), 1, "{report}");
    assert_eq!(report["sent"], 0, "{report}");

    // The list of sends and the recipients count it as not delivered too.
    let (s, list) = t
        .app
        .v_get(&t.chef, "recipients?status=undeliverable")
        .await;
    assert_eq!(s, 200, "{list}");
    assert!(list.to_string().contains(&reader), "{list}");

    // The assistant sees the state of the mailbox; it is set up in the administration only.
    let (failed, text, _) = t.app.mcp(&[]).werkzeug("mail_servers", json!({}));
    assert!(
        !failed && text.contains("Rückläufer werden abgeholt"),
        "{text}"
    );

    let commands = t.imap.lock().unwrap().commands.clone();
    assert!(
        commands.iter().any(|c| c.starts_with("EXAMINE")),
        "{commands:?}"
    );
    for c in &commands {
        let c = c.to_ascii_uppercase();
        for writing in [
            "SELECT", "STORE", "EXPUNGE", "DELETE", "COPY", "MOVE", "APPEND",
        ] {
            assert!(!c.split_whitespace().any(|w| w == writing), "{c}");
        }
        assert!(!c.contains("FETCH") || c.contains("BODY.PEEK"), "{c}");
    }
    // The ordinary mail (UID 1 of both folders) was only looked at by its headers.
    assert!(
        !commands
            .iter()
            .any(|c| c.starts_with("UID FETCH 1 ") && c.contains("BODY.PEEK[]")),
        "{commands:?}"
    );
}

#[tokio::test]
async fn bn_mailbox_is_checked_before_it_is_saved_and_only_by_the_operator() {
    let t = setup().await;
    let path = format!("mail-servers/{}/bounces", t.server);
    let (s, r) = t
        .app
        .v_post(&t.chef, &path, t.mailbox_input("falsch"))
        .await;
    assert_eq!(s, 409, "{r}");
    t.set_mailbox().await;
    let (_, l) = t.app.v_get(&t.chef, "mail-servers").await;
    let server = l["mailserver"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["id"] == t.server)
        .unwrap()
        .clone();
    assert_eq!(server["bounces"]["username"], MAILBOX, "{server}");
    assert_eq!(server["bounces"]["password_saved"], true, "{server}");
    assert!(!l.to_string().contains(fake_imap::PASSWORD), "{l}");

    // A new target never gets the stored password.
    let (s, r) = t
        .app
        .v_post(
            &t.chef,
            &path,
            json!({"host": "localhost", "port": t.imap_port, "tls": "none", "username": MAILBOX,
                "password": ""}),
        )
        .await;
    assert_eq!(s, 409, "{r}");

    let other = t.app.verwalter(&["Adresspflege"]).await;
    assert_eq!(
        t.app
            .v_post(&other, &path, t.mailbox_input(fake_imap::PASSWORD))
            .await
            .0,
        403
    );
    // An empty address switches the reading off.
    let (s, r) = t.app.v_post(&t.chef, &path, json!({"host": ""})).await;
    assert_eq!(s, 200, "{r}");
    let (_, l) = t.app.v_get(&t.chef, "mail-servers").await;
    assert!(!l.to_string().contains(MAILBOX), "{l}");
}
