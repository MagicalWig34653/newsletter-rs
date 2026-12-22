//! Senders with both DKIM ways against the running program, MariaDB and Mailpit (card CE415332): with its own key
//! the program signs every mail and shows exactly that key as the DNS entry; with the provider's key it only checks.

use super::*;

/// Creates a sender on the Mailpit server over the administration and lets this newsletter send as it.
async fn sender_on_mailpit(
    app: &App,
    chef: &Verwalter,
    address: &str,
    dkim: &str,
    selector: &str,
) -> Value {
    let smtp = env("E2E_SMTP_ADDR");
    let (host, port) = smtp.rsplit_once(':').unwrap();
    let (s, server) = app
        .v_post(
            chef,
            "mail-servers",
            json!({"bezeichnung": unique("Postausgang"), "host": host,
                "port": port.parse::<u16>().unwrap(), "tls": "none"}),
        )
        .await;
    assert_eq!(s, 200, "{server}");
    let (s, created) = app
        .v_post(
            chef,
            "senders",
            json!({"name": "Beispielpraxis", "address": address, "mail_server": server["id"],
                "dkim_mode": dkim, "dkim_selector": selector}),
        )
        .await;
    assert_eq!(s, 200, "{created}");
    let (s, r) = app
        .v_post(chef, "senders/assignment", json!({"sender": created["id"]}))
        .await;
    assert_eq!(s, 200, "{r}");
    created["id"].clone()
}

#[tokio::test]
async fn sd_own_key_signs_every_mail_and_names_exactly_its_entry() {
    let app = start().await;
    let chef = app.verwalter(&["Verwaltung"]).await;
    let id = sender_on_mailpit(&app, &chef, "signiert@example.test", "own", "").await;

    // The DNS entry is the program's own key under nl<id>.
    let (s, r) = app
        .v_post(&chef, &format!("senders/{id}/check"), json!({}))
        .await;
    assert_eq!(s, 200, "{r}");
    let dkim = r["records"]
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["id"] == "dkim")
        .unwrap()
        .clone();
    assert_eq!(
        dkim["entry"]["name"],
        format!("nl{id}._domainkey.example.test"),
        "{dkim}"
    );
    let value = dkim["entry"]["value"].as_str().unwrap();
    assert!(value.starts_with("v=DKIM1; k=rsa; p=MII"), "{value}");
    assert!(!r.to_string().contains("PRIVATE"), "{r}");

    // A real mail in Mailpit carries the signature with this domain and selector.
    let welcome = app.subscribe(&unique("signed")).await;
    let h = app.mail_headers(&welcome).await;
    let sig = h["Dkim-Signature"]
        .get(0)
        .or_else(|| h["DKIM-Signature"].get(0))
        .and_then(Value::as_str)
        .unwrap_or_else(|| panic!("no DKIM-Signature: {h}"))
        .to_string();
    assert!(sig.contains("d=example.test"), "{sig}");
    assert!(sig.contains(&format!("s=nl{id}")), "{sig}");
    assert!(sig.contains("a=rsa-sha256"), "{sig}");
}

#[tokio::test]
async fn sd_provider_key_is_only_checked_never_signed() {
    let app = start().await;
    let chef = app.verwalter(&["Verwaltung"]).await;
    let id = sender_on_mailpit(&app, &chef, "anbieter@example.test", "provider", "s1").await;

    // The check looks under the provider's selector; the program has no key to show.
    let mut mcp = app.mcp(&[]);
    let (err, text, data) = mcp.werkzeug("sender_dns", json!({"id": id}));
    assert!(!err, "{text}");
    let dkim = data["records"]
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["id"] == "dkim")
        .unwrap()
        .clone();
    assert_eq!(
        dkim["entry"]["name"], "s1._domainkey.example.test",
        "{dkim}"
    );
    assert!(dkim["entry"]["value"].is_null(), "{dkim}");

    // Mails go out unsigned by the program: the provider signs on its own servers.
    let welcome = app.subscribe(&unique("unsigned")).await;
    let h = app.mail_headers(&welcome).await;
    assert!(
        h.get("Dkim-Signature").is_none() && h.get("DKIM-Signature").is_none(),
        "{h}"
    );
}
