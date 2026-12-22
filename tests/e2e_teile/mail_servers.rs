//! One default sender for all newsletters, another one chosen per newsletter, against the running program
//! (cards 9BF35111, CE415332): the operator creates a second server with its first sender once, the assistant
//! chooses that sender, and the automatic mails of that newsletter really go out over it.

use super::*;

#[tokio::test]
async fn ms_assigned_server_sends_the_automatic_mails_of_its_newsletter() {
    let app = start().await;
    let chef = app.verwalter(&["Verwaltung"]).await;
    let smtp = env("E2E_SMTP_ADDR");
    let (host, port) = smtp.rsplit_once(':').unwrap();
    let (s, created) = app
        .v_post(
            &chef,
            "mail-servers",
            json!({"bezeichnung": "Vereins-Postfach", "host": host,
                "port": port.parse::<u16>().unwrap(), "tls": "none", "absender_name": "Beispielpraxis Nord",
                "absender_adresse": "nord@example.test"}),
        )
        .await;
    assert_eq!(s, 200, "{created}");
    // The server's first sender is not the default by itself.
    let (_, l) = app.v_get(&chef, "senders").await;
    assert_eq!(l["assignment"], json!(null), "{l}");
    let sender = l["senders"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["address"] == "nord@example.test")
        .unwrap()["id"]
        .clone();

    let mut mcp = app.mcp(&[]);
    let (err, text, _) = mcp.werkzeug("sender_assign", json!({"id": sender}));
    assert!(!err, "{text}");
    let (_, l) = app.v_get(&chef, "senders").await;
    assert_eq!(l["assignment"], sender, "{l}");

    // The confirmation and the welcome mail go over the assigned server, with its sender.
    let reader = unique("assigned");
    let welcome = app.subscribe(&reader).await;
    let from = app.mail_headers(&welcome).await["From"][0]
        .as_str()
        .unwrap()
        .to_string();
    assert!(from.contains("nord@example.test"), "{from}");

    // While a newsletter sends as it, neither the sender nor its server can be deleted.
    let (err, text, _) = mcp.werkzeug("sender_delete", json!({"id": sender}));
    assert!(err, "{text}");
    let (err, text, _) = mcp.werkzeug("mail_server_delete", json!({"name": "Vereins-Postfach"}));
    assert!(err && text.contains("Absender"), "{text}");
    let (err, text, _) = mcp.werkzeug("sender_assign", json!({"default": true}));
    assert!(!err, "{text}");
    let (err, text, _) = mcp.werkzeug("sender_delete", json!({"id": sender}));
    assert!(!err, "{text}");
    let (err, text, _) = mcp.werkzeug("mail_server_delete", json!({"name": "Vereins-Postfach"}));
    assert!(!err, "{text}");
}
