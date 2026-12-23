//! Senders with both DKIM ways against the running program, MariaDB and Mailpit (card CE415332): with its own key
//! the program signs every mail and shows exactly that key as the DNS entry; with the provider's key it only checks.

use super::*;

#[path = "../gemeinsam/dkim_check.rs"]
pub(super) mod dkim_check;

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

/// The DNS value the program shows for this sender's own key.
async fn own_record(app: &App, chef: &Verwalter, id: &Value) -> String {
    let (s, r) = app
        .v_post(chef, &format!("senders/{id}/check"), json!({}))
        .await;
    assert_eq!(s, 200, "{r}");
    r["records"]
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["id"] == "dkim")
        .and_then(|x| x["entry"]["value"].as_str())
        .unwrap()
        .to_string()
}

/// Changing name, address or reply address of a sender with its own key keeps it signing with that key (card
/// 5F2552BF: the selector was dropped and the mails went out unsigned).
#[tokio::test]
async fn sd_changed_sender_with_own_key_keeps_signing() {
    let app = start().await;
    let chef = app.verwalter(&["Verwaltung"]).await;
    let id = sender_on_mailpit(&app, &chef, "umbenannt@example.test", "own", "").await;
    let record = own_record(&app, &chef, &id).await;
    let detail = app.v_get(&chef, &format!("senders/{id}")).await.1;
    let (s, r) = app
        .v_post(
            &chef,
            &format!("senders/{id}"),
            json!({"name": "Beispielpraxis am Markt", "address": "neu@example.test",
                "reply_to": "antwort@example.test", "mail_server": detail["mail_server"]["id"],
                "dkim_mode": "own"}),
        )
        .await;
    assert_eq!(s, 200, "{r}");
    assert_eq!(own_record(&app, &chef, &id).await, record);

    let welcome = app.subscribe(&unique("renamed")).await;
    let raw = raw_mail(&app, &welcome).await;
    dkim_check::verify(&raw, &record)
        .await
        .unwrap_or_else(|e| panic!("{e}\n{}", String::from_utf8_lossy(&raw)));
}

/// A sender that should sign itself but cannot never sends unsigned: the mail waits and says why.
#[tokio::test]
async fn sd_own_key_without_selector_sends_nothing() {
    let app = start().await;
    let chef = app.verwalter(&["Verwaltung"]).await;
    let id = sender_on_mailpit(&app, &chef, "unvollstaendig@example.test", "own", "").await;
    sqlx::query("UPDATE senders SET dkim_selector = NULL WHERE id = ?")
        .bind(id.as_u64().unwrap())
        .execute(app.store.pool())
        .await
        .unwrap();

    let campaign = app
        .ok_post(
            &chef,
            "campaigns",
            json!({"betreff": "Ohne Unterschrift", "text": "Hallo"}),
        )
        .await["id"]
        .as_u64()
        .unwrap();
    let (s, r) = app
        .v_post(&chef, &format!("campaigns/{campaign}/test"), json!({}))
        .await;
    assert_ne!(s, 200, "{r}");
    let text = r.to_string();
    assert!(
        text.contains("Unterschrift dieses Absenders ist unvollständig"),
        "{text}"
    );
    assert!(app.mails_an(&chef.email).await.iter().all(|m| {
        !m["Subject"]
            .as_str()
            .unwrap_or_default()
            .contains("Ohne Unterschrift")
    }));

    // What the message asks for works: saving the sender brings the signature back.
    let detail = app.v_get(&chef, &format!("senders/{id}")).await.1;
    let (s, r) = app
        .v_post(
            &chef,
            &format!("senders/{id}"),
            json!({"name": "Beispielpraxis", "address": "unvollstaendig@example.test",
                "mail_server": detail["mail_server"]["id"], "dkim_mode": "own"}),
        )
        .await;
    assert_eq!(s, 200, "{r}");
    app.ok_post(&chef, &format!("campaigns/{campaign}/test"), json!({}))
        .await;
}
