//! Shared mail servers against the running program (card E452AA2C): the operator creates one once, releases it with
//! a sender of the customer, the assistant makes it the default and automatic mails really go out over it.

use super::*;

#[tokio::test]
async fn ms_shared_server_sends_automatic_mails_with_the_customers_sender() {
    let app = start().await;
    let chef = app.verwalter(&["Verwaltung"]).await;
    let smtp = env("E2E_SMTP_ADDR");
    let (host, port) = smtp.rsplit_once(':').unwrap();
    let (s, created) = app
        .v_post(
            &chef,
            "mailserver",
            json!({"global": true, "bezeichnung": "Versand-Postfach", "host": host,
                "port": port.parse::<u16>().unwrap(), "tls": "none", "absender_name": "Beispielpraxis",
                "absender_adresse": "versand@example.test",
                "customers": [{"customer_id": 1, "released": true, "sender_name": "Beispielpraxis Nord",
                    "sender_address": "nord@example.test", "reply_to": ""}]}),
        )
        .await;
    assert_eq!(s, 200, "{created}");

    let mut mcp = app.mcp(&[]);
    let (err, text, _) = mcp.werkzeug("mail_server_default", json!({"name": "Versand-Postfach"}));
    assert!(!err, "{text}");

    // The confirmation and the welcome mail use the shared server's release for this customer.
    let reader = unique("shared");
    let welcome = app.subscribe(&reader).await;
    let from = app.mail_headers(&welcome).await["From"][0]
        .as_str()
        .unwrap()
        .to_string();
    assert!(from.contains("nord@example.test"), "{from}");

    // While it is the default it cannot be deleted.
    let (err, text, _) = mcp.werkzeug("mail_server_delete", json!({"name": "Versand-Postfach"}));
    assert!(err && text.contains("Standard"), "{text}");
}
