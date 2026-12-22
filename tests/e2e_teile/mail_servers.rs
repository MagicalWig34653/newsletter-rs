//! One default mail server for all newsletters, another one assigned per newsletter, against the running program
//! (card 9BF35111): the operator creates a second server once, the assistant assigns it, and the automatic mails of
//! that newsletter really go out over it.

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
    // A second server is not the default by itself.
    let (_, l) = app.v_get(&chef, "mail-servers").await;
    assert_eq!(l["assignment"], json!(null), "{l}");

    let mut mcp = app.mcp(&[]);
    let (err, text, _) = mcp.werkzeug("mail_server_assign", json!({"name": "Vereins-Postfach"}));
    assert!(!err, "{text}");
    let (_, l) = app.v_get(&chef, "mail-servers").await;
    assert_eq!(l["assignment"], created["id"], "{l}");

    // The confirmation and the welcome mail go over the assigned server, with its sender.
    let reader = unique("assigned");
    let welcome = app.subscribe(&reader).await;
    let from = app.mail_headers(&welcome).await["From"][0]
        .as_str()
        .unwrap()
        .to_string();
    assert!(from.contains("nord@example.test"), "{from}");

    // While it is assigned it cannot be deleted; the default neither.
    let (err, text, _) = mcp.werkzeug("mail_server_delete", json!({"name": "Vereins-Postfach"}));
    assert!(err && text.contains("Benutzung"), "{text}");
    let (err, text, _) = mcp.werkzeug("mail_server_assign", json!({"default": true}));
    assert!(!err, "{text}");
    let (err, text, _) = mcp.werkzeug("mail_server_delete", json!({"name": "Vereins-Postfach"}));
    assert!(!err, "{text}");
}
