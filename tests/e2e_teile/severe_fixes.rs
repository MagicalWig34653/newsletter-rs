//! The whole way of 0.26.3 against the running program, MariaDB and Mailpit: the assistant renames a sender with its
//! own key, a released send keeps sender and signature although the newsletter switches sender meanwhile, and a new
//! default sender asks for a new test mail.

use super::senders::dkim_check;
use super::*;

/// A sender with its own key on a new Mailpit mail server: id, mail server and the DNS value the program shows.
async fn own_sender(app: &App, chef: &Verwalter, address: &str) -> (Value, Value, String) {
    let smtp = env("E2E_SMTP_ADDR");
    let (host, port) = smtp.rsplit_once(':').unwrap();
    let server = app
        .ok_post(
            chef,
            "mail-servers",
            json!({"bezeichnung": unique("Postausgang"), "host": host,
                "port": port.parse::<u16>().unwrap(), "tls": "none"}),
        )
        .await["id"]
        .clone();
    let id = app
        .ok_post(
            chef,
            "senders",
            json!({"name": "Beispielpraxis", "address": address, "mail_server": server,
                "dkim_mode": "own"}),
        )
        .await["id"]
        .clone();
    let checked = app
        .ok_post(chef, &format!("senders/{id}/check"), json!({}))
        .await;
    let record = checked["records"]
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["id"] == "dkim")
        .and_then(|x| x["entry"]["value"].as_str())
        .unwrap()
        .to_string();
    (id, server, record)
}

/// A draft with a test mail; returns its number and the release code from that mail.
async fn tested_draft(app: &App, chef: &Verwalter, subject: &str) -> (u64, String) {
    let id = app
        .ok_post(
            chef,
            "campaigns",
            json!({"betreff": subject, "text": "Guten Tag"}),
        )
        .await["id"]
        .as_u64()
        .unwrap();
    app.ok_post(chef, &format!("campaigns/{id}/test"), json!({}))
        .await;
    let mail = app.mail_id(&chef.email, &format!("[Test] {subject}")).await;
    (id, code_aus(&app.mail_text(&mail).await))
}

#[tokio::test]
async fn sf_released_send_goes_out_signed_as_it_was_tested() {
    // The first instance sends nothing by itself after its start: the release waits while the sender changes.
    let app = start_with(None, None, &[("NEWSLETTER_SEND_POLL_MS", "3600000")]).await;
    let chef = app.verwalter(&["Verwaltung"]).await;
    let (first, server, record) = own_sender(&app, &chef, "praxis@example.test").await;
    let (other, _, _) = own_sender(&app, &chef, "verein@other.example.test").await;
    app.ok_post(&chef, "senders/assignment", json!({"sender": first}))
        .await;

    // The assistant renames the sender: key and reply-to stay.
    let mut mcp = app.mcp(&[]);
    let (err, text, _) = mcp.werkzeug(
        "sender_save",
        json!({"id": first, "name": "Beispielpraxis am Markt", "address": "praxis@example.test",
            "mail_server": server}),
    );
    assert!(!err, "{text}");
    let after = app.v_get(&chef, &format!("senders/{first}")).await.1;
    assert_eq!(after["dkim_mode"], "own", "{after}");

    let reader = unique("reader");
    app.kontakt(&reader, "subscribed").await;
    let (id, code) = tested_draft(&app, &chef, "Freigegeben").await;
    let (err, text, _) = mcp.werkzeug("freigeben", json!({"id": id, "freigabe_code": code}));
    assert!(!err, "{text}");
    app.ok_post(&chef, "senders/assignment", json!({"sender": other}))
        .await;

    let port = free_port();
    let _worker = Proc(
        program(&app.db, &app.base)
            .env("NEWSLETTER_LISTEN", format!("127.0.0.1:{port}"))
            .env("NEWSLETTER_SEND_POLL_MS", "100")
            .stdout(Stdio::null())
            .spawn()
            .expect("start the sending instance"),
    );
    let mail = app.mail_id(&reader, "Freigegeben").await;
    let raw = app
        .http
        .get(format!("{}/api/v1/message/{mail}/raw", app.mailpit))
        .send()
        .await
        .unwrap()
        .bytes()
        .await
        .unwrap();
    let text = String::from_utf8_lossy(&raw);
    assert!(text.contains("<praxis@example.test>"), "{text}");
    dkim_check::verify(&raw, &record)
        .await
        .unwrap_or_else(|e| panic!("{e}\n{text}"));

    // Another default sender: the tested draft of a newsletter without own choice needs a new test mail.
    app.ok_post(&chef, "senders/assignment", json!({"sender": null}))
        .await;
    app.ok_post(&chef, &format!("senders/{first}/default"), json!({}))
        .await;
    let (draft, code) = tested_draft(&app, &chef, "Neuer Standard").await;
    app.ok_post(&chef, &format!("senders/{other}/default"), json!({}))
        .await;
    let (err, text, _) = mcp.werkzeug("freigeben", json!({"id": draft, "freigabe_code": code}));
    assert!(err, "released with the code of the old sender: {text}");
}
