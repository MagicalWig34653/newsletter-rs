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
    let headers = original.split("\r\n\r\n").next().unwrap();
    format!(
        "From: MAILER-DAEMON@mx.example.test\r\nTo: {MAILBOX}\r\n\
         Subject: Undelivered Mail Returned to Sender\r\nMIME-Version: 1.0\r\n\
         Content-Type: multipart/report; report-type=delivery-status; boundary=\"grenze\"\r\n\r\n\
         --grenze\r\nContent-Type: text/plain\r\n\r\nYour message could not be delivered.\r\n\
         --grenze\r\nContent-Type: message/delivery-status\r\n\r\n\
         Reporting-MTA: dns; mx.example.test\r\n\r\n\
         Final-Recipient: rfc822; {reader}\r\nAction: failed\r\nStatus: 5.1.1\r\n\
         Diagnostic-Code: smtp; 550 5.1.1 user unknown\r\n\r\n\
         --grenze\r\nContent-Type: text/rfc822-headers\r\n\r\n{headers}\r\n\r\n--grenze--\r\n"
    )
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
