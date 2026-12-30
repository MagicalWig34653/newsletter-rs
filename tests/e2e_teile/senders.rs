//! Senders with both DKIM ways against the running program, MariaDB and Mailpit (card CE415332): with its own key
//! the program signs every mail and shows exactly that key as the DNS entry; with the provider's key it only checks.

use super::*;

#[path = "../gemeinsam/dkim_check.rs"]
pub(super) mod dkim_check;

#[path = "../fake_net/mod.rs"]
#[allow(dead_code)]
pub(super) mod fake_net;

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
    let status = data["status"].as_object().unwrap();
    assert_eq!(status.len(), 4, "MCP status fields");
    for field in ["checked_at", "missing", "state", "unconfirmed"] {
        assert!(
            status.contains_key(field),
            "Missing MCP status field {field}"
        );
    }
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

/// A sender with an umlaut domain (card 0808F5D1): the mail goes out with the ASCII form, and both a foreign
/// verifier and the page „Absender“ accept its signature.
#[tokio::test(flavor = "multi_thread")]
async fn sd_umlaut_domain_sender_signature_is_valid() {
    let table = fake_net::Table::default();
    let dns = fake_net::dns_from(table.clone()).await.to_string();
    let app = start_with(None, None, &[("NEWSLETTER_DNS_SERVER", &dns)]).await;
    let chef = app.verwalter(&["Verwaltung"]).await;
    let id = sender_on_mailpit(&app, &chef, "post@prüfung.example.test", "own", "").await;
    let record = own_record(&app, &chef, &id).await;
    table.lock().unwrap().insert(
        format!("TXT nl{id}._domainkey.xn--prfung-4ya.example.test"),
        vec![record.clone()],
    );
    assert_eq!(own_record(&app, &chef, &id).await, record);

    let (s, r) = app
        .v_post(&chef, &format!("senders/{id}/test"), json!({}))
        .await;
    assert_eq!(s, 200, "{r}");
    assert_eq!(r["result"], "sent", "{r}");
    let mail = app
        .mail_id(r["to"].as_str().unwrap(), "Test-Mail von")
        .await;
    let raw = String::from_utf8(raw_mail(&app, &mail).await).unwrap();
    let unfolded = raw.replace("\r\n ", " ");
    assert!(unfolded.contains("d=xn--prfung-4ya.example.test;"), "{raw}");
    assert!(
        unfolded.contains("post@xn--prfung-4ya.example.test"),
        "{raw}"
    );
    assert_eq!(dkim_check::verify(raw.as_bytes(), &record).await, Ok(()));
    let (s, r) = app
        .v_post(
            &chef,
            &format!("senders/{id}/signature"),
            json!({"mail": raw}),
        )
        .await;
    assert_eq!(s, 200, "{r}");
    assert_eq!(r["valid"], true, "{r}");
}

/// The bytes Mailpit received over SMTP.
pub(super) async fn raw_mail(app: &App, id: &str) -> Vec<u8> {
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

/// The probe of the page „Absender“ (card F3B00450): a test mail really goes out over this sender, and the mail
/// that arrived, handed back, gets a plain verdict on its signature.
// Several threads: the MCP client blocks its thread while the fake DNS has to answer.
#[tokio::test(flavor = "multi_thread")]
async fn sd_probe_mail_says_whether_the_own_signature_arrives_valid() {
    let table = fake_net::Table::default();
    let dns = fake_net::dns_from(table.clone()).await.to_string();
    let app = start_with(
        None,
        None,
        &[
            ("NEWSLETTER_DNS_SERVER", &dns),
            ("NEWSLETTER_MCP_TEST_ADDRESSES", "pruefung@example.test"),
        ],
    )
    .await;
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
    assert_eq!(r["result"], "sent", "{r}");
    let to = r["to"].as_str().unwrap().to_string();
    // A second click right after it sends nothing again; the page has to say so instead of naming a recipient.
    let (s, again) = app
        .v_post(&chef, &format!("senders/{id}/test"), json!({}))
        .await;
    assert_eq!(s, 200, "{again}");
    assert_eq!(again["doppelt"], true, "{again}");
    let mail = app.mail_id(&to, "Test-Mail von").await;
    let raw = String::from_utf8(raw_mail(&app, &mail).await).unwrap();
    assert!(raw.contains("probe@example.test"), "{raw}");
    assert!(raw.contains(&format!("s=nl{id}")), "{raw}");

    // Nothing is published at the domain yet, said in plain words.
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

    // The entry the page asks for is published: the arrived mail passes, as a foreign verifier agrees.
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
    let publish = |value: &str| {
        table.lock().unwrap().insert(
            format!("TXT nl{id}._domainkey.example.test"),
            vec![value.to_string()],
        );
    };
    publish(&record);
    assert_eq!(dkim_check::verify(raw.as_bytes(), &record).await, Ok(()));
    let (s, r) = check(raw.clone()).await;
    assert_eq!(s, 200, "{r}");
    assert_eq!(r["valid"], true, "{r}");
    // Pasted text loses its CR; that must not matter.
    let (_, r) = check(format!("\n{}", raw.replace("\r\n", "\n"))).await;
    assert_eq!(r["valid"], true, "{r}");

    // Changed on the way.
    let (_, r) = check(format!("{raw}Angehängte Werbung\r\n")).await;
    assert_eq!(r["valid"], false, "{r}");
    assert!(r["message"].as_str().unwrap().contains("Inhalt"), "{r}");
    let (_, r) = check(raw.replacen("Subject: ", "Subject: [Extern] ", 1)).await;
    assert_eq!(r["valid"], false, "{r}");
    assert!(r["message"].as_str().unwrap().contains("Betreff"), "{r}");

    // A mail of somebody else, and another key at the domain.
    let other = raw.replace(&format!("s=nl{id};"), "s=andere;");
    let (_, r) = check(other).await;
    assert_eq!(r["valid"], false, "{r}");
    assert!(
        r["message"]
            .as_str()
            .unwrap()
            .contains("keine Unterschrift"),
        "{r}"
    );
    publish("v=DKIM1; k=rsa; p=MIIBIjANBg");
    let (_, r) = check(raw.clone()).await;
    assert_eq!(r["valid"], false, "{r}");
    assert!(
        r["message"].as_str().unwrap().contains("anderer Schlüssel"),
        "{r}"
    );

    // The assistant has the same two steps.
    let mut mcp = app.mcp(&[("NEWSLETTER_DNS_SERVER", &dns)]);
    publish(&record);
    let (err, text, data) = mcp.werkzeug("sender_test", json!({"id": id}));
    assert!(!err, "{text}");
    assert_eq!(data["to"], "pruefung@example.test", "{data}");
    app.mail_id("pruefung@example.test", "Test-Mail von").await;
    let (err, text, data) = mcp.werkzeug("sender_signature_check", json!({"id": id, "mail": raw}));
    assert!(!err, "{text}");
    assert_eq!(data["valid"], true, "{data}");
}
