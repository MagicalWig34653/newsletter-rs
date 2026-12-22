//! Senders with both DKIM ways against the running program, MariaDB and Mailpit (card CE415332): with its own key
//! the program signs every mail and shows exactly that key as the DNS entry; with the provider's key it only checks.

use super::*;

#[path = "../gemeinsam/dkim_check.rs"]
mod dkim_check;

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

/// The bytes Mailpit received over SMTP.
async fn raw_mail(app: &App, id: &str) -> Vec<u8> {
    let r = app
        .http
        .get(format!("{}/api/v1/message/{id}/raw", app.mailpit))
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 200);
    r.bytes().await.unwrap().to_vec()
}

/// After the real SMTP way a foreign verifier accepts the signature: welcome mail, and a designed mail with indented
/// lines, a long line and an embedded image (card 5F2552BF).
#[tokio::test]
async fn sd_own_key_signature_passes_a_foreign_verifier_after_smtp() {
    let app = start().await;
    let chef = app.verwalter(&["Verwaltung"]).await;
    let id = sender_on_mailpit(&app, &chef, "geprueft@example.test", "own", "").await;
    let (s, r) = app
        .v_post(&chef, &format!("senders/{id}/check"), json!({}))
        .await;
    assert_eq!(s, 200, "{r}");
    let record = r["records"]
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["id"] == "dkim")
        .and_then(|x| x["entry"]["value"].as_str())
        .unwrap()
        .to_string();

    let welcome = app.subscribe(&unique("verified")).await;
    let raw = raw_mail(&app, &welcome).await;
    dkim_check::verify(&raw, &record)
        .await
        .unwrap_or_else(|e| panic!("{e}\n{}", String::from_utf8_lossy(&raw)));

    app.kontakt(&unique("dkimreader"), "subscribed").await;
    let image = b"\x89PNG\r\n\x1a\n picture inside the mail".to_vec();
    let (media, _) = super::mail_blocks::medium(&app, "praxis.png", &image, "Praxis").await;
    let campaign = app
        .ok_post(
            &chef,
            "campaigns",
            json!({"betreff": "Unterschrift", "text": "", "blocks": [
                {"type": "heading", "text": "Grüße"},
                {"type": "text", "text": format!("{}\n\n- eins\n- zwei", "Ein langer Satz. ".repeat(80))},
                {"type": "image", "media": media, "embed": true}
            ]}),
        )
        .await["id"]
        .as_u64()
        .unwrap();
    app.ok_post(&chef, &format!("campaigns/{campaign}/test"), json!({}))
        .await;
    let mail = app.mail_id(&chef.email, "[Test] Unterschrift").await;
    let raw = raw_mail(&app, &mail).await;
    let text = String::from_utf8_lossy(&raw);
    assert!(text.contains("\r\n boundary="), "{text}");
    assert!(text.contains("\r\n "), "{text}");
    dkim_check::verify(&raw, &record)
        .await
        .unwrap_or_else(|e| panic!("{e}\n{text}"));
}

/// The probe of the page „Absender“ (card F3B00450): a test mail really goes out over this sender, and the mail
/// that arrived, handed back, gets a plain verdict on its signature.
#[tokio::test]
async fn sd_probe_mail_says_whether_the_own_signature_arrives_valid() {
    let app = start().await;
    let chef = app.verwalter(&["Verwaltung"]).await;
    let id = sender_on_mailpit(&app, &chef, "probe@example.test", "own", "").await;
    let (s, r) = app
        .v_post(&chef, &format!("senders/{id}/check"), json!({}))
        .await;
    assert_eq!(s, 200, "{r}");

    let (s, r) = app
        .v_post(&chef, &format!("senders/{id}/test"), json!({}))
        .await;
    assert_eq!(s, 200, "{r}");
    let to = r["an"].as_str().unwrap().to_string();
    let mail = app.mail_id(&to, "Test-Mail von").await;
    let raw = String::from_utf8(raw_mail(&app, &mail).await).unwrap();
    assert!(raw.contains("probe@example.test"), "{raw}");
    assert!(raw.contains(&format!("s=nl{id}")), "{raw}");

    // The test server has no DNS for the domain: the published key is missing, said in plain words.
    let path = format!("senders/{id}/signature");
    let check = |mail: String| app.v_post(&chef, &path, json!({"mail": mail}));
    let (s, r) = check(raw.clone()).await;
    assert_eq!(s, 200, "{r}");
    assert_eq!(r["valid"], false, "{r}");
    assert!(r["message"].as_str().unwrap().contains("noch nicht"), "{r}");

    // Something that is no mail at all.
    let (s, r) = check("Guten Tag".into()).await;
    assert_eq!(s, 200, "{r}");
    assert_eq!(r["valid"], false, "{r}");
    assert!(r["message"].as_str().unwrap().contains("Original"), "{r}");
}
