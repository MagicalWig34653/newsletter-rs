//! Findings about sending and senders (card 250EDFA8) against the running program, MariaDB and Mailpit.

use super::senders::fake_net;
use super::*;
use newsletter::senders::DnsState;

async fn release(app: &App, subject: &str) -> u64 {
    let now = chrono::Utc::now();
    let id = app
        .store
        .create_campaign(subject, "Text", None, now)
        .await
        .unwrap();
    app.store.approve_campaign(id, now).await.unwrap();
    id
}

async fn finished(app: &App, id: u64) -> newsletter::versand::Report {
    for _ in 0..600 {
        let r = app.store.report(id).await.unwrap();
        if r.status == "done" {
            return r;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    panic!("send {id} never finished");
}

async fn run_sql(app: &App, query: &str, id: u64) {
    sqlx::query(sqlx::AssertSqlSafe(query.to_string()))
        .bind(id)
        .execute(app.store.pool())
        .await
        .unwrap();
}

#[tokio::test]
async fn sf_every_mail_of_a_send_has_its_own_send_time() {
    let app = start().await;
    for _ in 0..3 {
        app.kontakt(&unique("time"), "subscribed").await;
    }
    let id = release(&app, "Send times").await;
    finished(&app, id).await;
    let times: i64 =
        sqlx::query_scalar("SELECT COUNT(DISTINCT sent_at) FROM deliveries WHERE campaign_id = ?")
            .bind(id)
            .fetch_one(app.store.pool())
            .await
            .unwrap();
    assert_eq!(times, 3);
}

/// A failed address deleted afterwards stays in the numbers, and a paused send without open mails finishes by itself
/// with its report mail.
#[tokio::test]
async fn sf_report_adds_up_and_a_paused_send_with_nothing_left_finishes() {
    let report_to = unique("report");
    let app = start_with(None, None, &[("NEWSLETTER_REPORT_TO", &report_to)]).await;
    let chef = app.verwalter(&["Verwaltung"]).await;
    let gone = unique("gone");
    app.kontakt(&gone, "subscribed").await;
    app.kontakt(&unique("stays"), "subscribed").await;
    let id = release(&app, "Adds up").await;
    finished(&app, id).await;

    // As after a pause during the last mail: paused, nothing open. One address was refused by its server.
    run_sql(
        &app,
        "UPDATE campaigns SET status = 'paused' WHERE id = ?",
        id,
    )
    .await;
    let gone_id = app.contact(&gone).await.id;
    run_sql(
        &app,
        "UPDATE deliveries SET status = 'failed', sent_at = NULL, last_error = '550 user unknown' \
         WHERE contact_id = ?",
        gone_id,
    )
    .await;
    finished(&app, id).await;

    let (s, r) = app
        .v_post(
            &chef,
            "contacts/delete",
            json!({"contacts": [gone_id], "block": false, "confirm": true}),
        )
        .await;
    assert_eq!(s, 200, "{r}");
    let (s, r) = app.v_get(&chef, &format!("campaigns/{id}")).await;
    assert_eq!(s, 200, "{r}");
    let report = &r["bericht"];
    assert_eq!(report["total"], 2, "{r}");
    assert_eq!(report["sent"], 1, "{r}");
    assert_eq!(report["failed"].as_array().unwrap().len(), 0, "{r}");
    assert_eq!(report["failed_deleted"], 1, "{r}");
    let mut mcp = app.mcp(&[]);
    let (err, text, _) = mcp.werkzeug("bericht", json!({"id": id}));
    assert!(!err, "{text}");
    assert!(text.contains("wurde inzwischen gelöscht"), "{text}");
}

#[tokio::test]
async fn sf_dns_state_and_sender_choice_follow_every_change() {
    let app = start().await;
    let chef = app.verwalter(&["Verwaltung"]).await;
    let smtp = env("E2E_SMTP_ADDR");
    let (host, port) = smtp.rsplit_once(':').unwrap();
    let port: u16 = port.parse().unwrap();
    let mut server =
        json!({"bezeichnung": unique("Postausgang"), "host": host, "port": port, "tls": "none"});
    let (s, r) = app.v_post(&chef, "mail-servers", server.clone()).await;
    assert_eq!(s, 200, "{r}");
    let server_id = r["id"].as_u64().unwrap();
    let mut sender = json!({"name": "Beispielpraxis", "address": "post@dns.example.test",
        "mail_server": server_id, "dkim_mode": "provider", "dkim_selector": "first"});
    let (s, r) = app.v_post(&chef, "senders", sender.clone()).await;
    assert_eq!(s, 200, "{r}");
    let id = r["id"].as_u64().unwrap();
    let ready = async || {
        app.store
            .save_dns_state(id, DnsState::Ready, &[], &[], chrono::Utc::now())
            .await
            .unwrap();
    };
    let state =
        async || app.v_get(&chef, &format!("senders/{id}")).await.1["status"]["state"].clone();

    ready().await;
    assert_eq!(state().await, "ready");
    sender["dkim_selector"] = json!("second");
    let (s, r) = app.v_post(&chef, &format!("senders/{id}"), sender).await;
    assert_eq!(s, 200, "{r}");
    assert_eq!(state().await, "unchecked");

    ready().await;
    // The same Mailpit under another name.
    server["host"] = json!("localhost");
    let (s, r) = app
        .v_post(&chef, &format!("mail-servers/{server_id}"), server)
        .await;
    assert_eq!(s, 200, "{r}");
    assert_eq!(state().await, "unchecked");

    // The chosen sender becomes the default: the newsletter follows the default, and the page says so.
    let (s, r) = app
        .v_post(&chef, "senders/assignment", json!({"sender": id}))
        .await;
    assert_eq!(s, 200, "{r}");
    let (s, r) = app
        .v_post(&chef, &format!("senders/{id}/default"), json!({}))
        .await;
    assert_eq!(s, 200, "{r}");
    let (s, r) = app.v_get(&chef, "senders").await;
    assert_eq!(s, 200, "{r}");
    assert!(r["assignment"].is_null(), "{r}");
}

#[tokio::test]
async fn sf_refused_server_creation_and_spf_value_with_plus_all() {
    let table = fake_net::Table::default();
    let dns = fake_net::dns_from(table.clone()).await.to_string();
    table.lock().unwrap().insert(
        "TXT spf.example.test".into(),
        vec!["v=spf1 +ALL".to_string()],
    );
    let app = start_with(None, None, &[("NEWSLETTER_DNS_SERVER", &dns)]).await;
    let chef = app.verwalter(&["Verwaltung"]).await;

    let servers = async || app.v_get(&chef, "mail-servers").await.1;
    let before = servers().await;
    let mut mcp = app.mcp(&[]);
    let smtp = env("E2E_SMTP_ADDR");
    let (host, port) = smtp.rsplit_once(':').unwrap();
    let (err, text, _) = mcp.werkzeug(
        "mail_server_save",
        json!({"label": "Half", "host": host, "port": port.parse::<u16>().unwrap(), "tls": "none",
            "sender_name": "Beispielpraxis", "sender_address": "post@localhost"}),
    );
    let refusal = "Die E-Mail-Adresse ist nicht gültig, zum Beispiel newsletter@praxis.example.";
    assert!(err && text.contains(refusal), "{text}");
    assert_eq!(servers().await, before, "{text}");

    // The administration refuses the forgotten dot for a mail server as it does for a sender (card DE47F28B).
    let (s, r) = app
        .v_post(
            &chef,
            "mail-servers",
            json!({"bezeichnung": unique("Postausgang"), "host": host,
                "port": port.parse::<u16>().unwrap(), "tls": "none",
                "absender_name": "Beispielpraxis", "absender_adresse": "info@praxisde"}),
        )
        .await;
    assert_ne!(s, 200, "{r}");
    assert!(r.to_string().contains(refusal), "{r}");
    assert_eq!(servers().await, before, "{r}");

    let (s, r) = app
        .v_post(
            &chef,
            "mail-servers",
            json!({"bezeichnung": unique("Postausgang"), "host": host,
                "port": port.parse::<u16>().unwrap(), "tls": "none"}),
        )
        .await;
    assert_eq!(s, 200, "{r}");
    // „Antworten gehen an“ of a sender goes through the same check: replies to a forgotten dot are lost.
    let (status, refused) = app
        .v_post(
            &chef,
            "senders",
            json!({"name": "Beispielpraxis", "address": "post@spf.example.test", "reply_to": "info@praxisde",
                "mail_server": r["id"], "dkim_mode": "provider"}),
        )
        .await;
    assert_ne!(status, 200, "{refused}");
    assert!(
        refused.to_string().contains("Antworten gehen an"),
        "{refused}"
    );
    let (s, created) = app
        .v_post(
            &chef,
            "senders",
            json!({"name": "Beispielpraxis", "address": "post@spf.example.test",
                "mail_server": r["id"], "dkim_mode": "provider"}),
        )
        .await;
    assert_eq!(s, 200, "{created}");
    let (s, r) = app
        .v_post(
            &chef,
            &format!("senders/{}/check", created["id"]),
            json!({}),
        )
        .await;
    assert_eq!(s, 200, "{r}");
    let spf = r["records"]
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["id"] == "spf")
        .unwrap();
    let value = spf["entry"]["value"].as_str().unwrap();
    assert!(
        value.ends_with(" ~all") && !value.to_ascii_lowercase().contains("+all"),
        "{value}"
    );
}
