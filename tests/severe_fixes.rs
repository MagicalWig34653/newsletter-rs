//! Regressions for the severe findings fixed in 0.26.3, against a real MariaDB.

use chrono::{DateTime, TimeZone, Utc};
use newsletter::installation::Installation;
use newsletter::mailer::{Mail, Mailer, SendError};
use newsletter::mailserver::{Mailserver, test_eingabe};
use newsletter::proxy::TrustedProxies;
use newsletter::schluessel::test_schluessel;
use newsletter::senders::{DkimMode, Input};
use newsletter::store::{Store, testdb};
use newsletter::versand::Settings;
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};

const PUBLIC: &str = "http://news.example.test";

/// Records, per mail, the From address and the domain it would be signed for.
#[derive(Default)]
struct Probe {
    sent: Mutex<Vec<(String, Option<String>)>>,
}

#[async_trait::async_trait]
impl Mailer for Probe {
    async fn send(&self, ms: &Mailserver, _mail: Mail) -> Result<(), SendError> {
        self.sent.lock().unwrap().push((
            ms.absender_adresse.clone(),
            ms.dkim.as_ref().map(|d| d.domain.clone()),
        ));
        Ok(())
    }
}

fn t0() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 12, 3, 10, 0, 0).unwrap()
}

fn settings() -> Settings {
    Settings {
        max_attempts: 4,
        public_url: PUBLIC.into(),
    }
}

async fn server(st: &Store, port: u16) -> u64 {
    let mut e = test_eingabe("Praxis", "127.0.0.1", port, "");
    e.absender_name = String::new();
    st.mailserver_anlegen(&e, &test_schluessel(), t0())
        .await
        .unwrap()
}

fn input(name: &str, address: &str, server: u64, mode: DkimMode) -> Input {
    Input {
        name: name.into(),
        address: address.into(),
        mail_server: server,
        dkim_mode: mode,
        ..Default::default()
    }
}

async fn sender(st: &Store, i: &Input) -> u64 {
    st.sender_create(i, &test_schluessel(), t0()).await.unwrap()
}

fn assistant(st: &Store) -> newsletter::mcp::Server {
    newsletter::mcp::Server {
        store: st.clone(),
        mailer: Arc::new(Probe::default()),
        settings: settings(),
        pruefadressen: vec![],
        rueckmeldung: vec![],
        import_dir: None,
        installation: Installation::neu(false, vec![], TrustedProxies::default()),
        key: test_schluessel(),
    }
}

async fn call(st: &Store, user: Option<u64>, tool: &str, arguments: Value) -> (bool, String) {
    let request = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call",
        "params": {"name": tool, "arguments": arguments}});
    let r = assistant(st)
        .handle_fuer(&request.to_string(), user)
        .await
        .unwrap();
    (
        r["result"]["isError"] == true,
        r["result"]["content"][0]["text"]
            .as_str()
            .unwrap_or_default()
            .to_string(),
    )
}

/// The assistant changes only what it was told to: key, reply-to and signature way of the sender stay.
#[tokio::test]
async fn the_assistant_renaming_a_sender_keeps_key_reply_to_and_dkim_mode() {
    let st = testdb::fresh().await;
    let m = server(&st, 1025).await;
    let mut i = input("A", "post@a.example.test", m, DkimMode::Own);
    i.reply_to = "antwort@a.example.test".into();
    let a = sender(&st, &i).await;
    let before = st.sender(a).await.unwrap();

    for arguments in [
        json!({"id": a, "name": "Neuer Name", "address": "post@a.example.test", "mail_server": m}),
        json!({"id": a, "name": "Neuer Name"}),
    ] {
        let (failed, text) = call(&st, None, "sender_save", arguments).await;
        assert!(!failed, "{text}");
        let after = st.sender(a).await.unwrap();
        assert_eq!(after.name, "Neuer Name");
        assert_eq!(after.address, "post@a.example.test");
        assert_eq!(after.reply_to, "antwort@a.example.test");
        assert_eq!(after.mail_server_id, m);
        assert_eq!(after.dkim_mode, DkimMode::Own);
        assert_eq!(after.dkim_public_key, before.dkim_public_key);
    }
}

async fn contact(st: &Store, email: &str) {
    sqlx::query(
        "INSERT INTO contacts (email, status, source, unsubscribe_token) VALUES (?, 'subscribed', 'test', ?)",
    )
    .bind(email)
    .bind(newsletter::links::new_token())
    .execute(st.pool())
    .await
    .unwrap();
}

async fn draft(st: &Store) -> u64 {
    st.create_campaign("Betreff", "Text", None, t0())
        .await
        .unwrap()
}

async fn send_all(st: &Store) -> Vec<(String, Option<String>)> {
    let p = Probe::default();
    newsletter::versand::run_once(st, &p, &settings(), t0())
        .await
        .unwrap();
    p.sent.into_inner().unwrap()
}

/// Approves a send of the sender `post@own.example.test`, which signs itself.
async fn approved_send_of_own_sender(st: &Store, mail_server: u64) -> u64 {
    let own = sender(
        st,
        &input("Eigen", "post@own.example.test", mail_server, DkimMode::Own),
    )
    .await;
    st.assign_sender(1, Some(own)).await.unwrap();
    contact(st, "leser@example.test").await;
    st.approve_campaign(draft(st).await, t0()).await.unwrap();
    own
}

fn signed_as_own() -> Vec<(String, Option<String>)> {
    vec![(
        "post@own.example.test".into(),
        Some("own.example.test".into()),
    )]
}

#[tokio::test]
async fn approved_send_is_signed_for_its_from_after_the_newsletter_switches_sender() {
    let st = testdb::fresh().await;
    let m = server(&st, 1025).await;
    approved_send_of_own_sender(&st, m).await;
    let other = sender(&st, &input("B", "post@b.example.test", m, DkimMode::Own)).await;
    st.assign_sender(1, Some(other)).await.unwrap();
    assert_eq!(send_all(&st).await, signed_as_own());
}

#[tokio::test]
async fn approved_send_keeps_its_signature_after_the_sender_moves_to_another_server() {
    let st = testdb::fresh().await;
    let m = server(&st, 1025).await;
    sender(
        &st,
        &input("Anbieter", "post@p.example.test", m, DkimMode::Provider),
    )
    .await;
    let own = approved_send_of_own_sender(&st, m).await;
    let elsewhere = server(&st, 2525).await;
    let mut moved = input("Eigen", "post@own.example.test", elsewhere, DkimMode::Own);
    moved.standard = false;
    st.sender_update(own, &moved, &test_schluessel(), t0())
        .await
        .unwrap();
    assert_eq!(send_all(&st).await, signed_as_own());
}

/// Sends approved before this version carry no frozen signature: it is looked up by the frozen From.
#[tokio::test]
async fn send_approved_by_an_older_version_is_signed_for_its_from() {
    let st = testdb::fresh().await;
    let m = server(&st, 1025).await;
    approved_send_of_own_sender(&st, m).await;
    sqlx::query(
        "UPDATE campaigns SET approved_config = JSON_REMOVE(approved_config, '$.signature')",
    )
    .execute(st.pool())
    .await
    .unwrap();
    let other = sender(&st, &input("B", "post@b.example.test", m, DkimMode::Own)).await;
    st.assign_sender(1, Some(other)).await.unwrap();
    assert_eq!(send_all(&st).await, signed_as_own());
}

/// A test mail proves one sender. Another default sender needs a new test, the unchanged one does not.
#[tokio::test]
async fn a_new_default_sender_requires_a_new_test_mail() {
    let st = testdb::fresh().await;
    let m = server(&st, 1025).await;
    let a = sender(
        &st,
        &input("A", "post@a.example.test", m, DkimMode::Provider),
    )
    .await;
    let b = sender(
        &st,
        &input("B", "post@b.example.test", m, DkimMode::Provider),
    )
    .await;
    contact(&st, "leser@example.test").await;

    let kept = draft(&st).await;
    let code = st
        .mark_tested(&st.campaign(kept).await.unwrap())
        .await
        .unwrap();
    st.sender_make_default(a).await.unwrap();
    st.approve_tested_campaign(kept, &code, t0()).await.unwrap();

    let switched = draft(&st).await;
    let code = st
        .mark_tested(&st.campaign(switched).await.unwrap())
        .await
        .unwrap();
    st.sender_make_default(b).await.unwrap();
    assert!(
        st.approve_tested_campaign(switched, &code, t0())
            .await
            .is_err()
    );

    // The same when a newly created sender becomes the default.
    let code = st
        .mark_tested(&st.campaign(switched).await.unwrap())
        .await
        .unwrap();
    let mut new = input("C", "post@c.example.test", m, DkimMode::Provider);
    new.standard = true;
    sender(&st, &new).await;
    assert!(
        st.approve_tested_campaign(switched, &code, t0())
            .await
            .is_err()
    );
}

/// A newsletter with its own choice does not care about the default.
#[tokio::test]
async fn a_new_default_sender_leaves_drafts_with_an_own_choice_tested() {
    let st = testdb::fresh().await;
    let m = server(&st, 1025).await;
    sender(
        &st,
        &input("A", "post@a.example.test", m, DkimMode::Provider),
    )
    .await;
    let b = sender(
        &st,
        &input("B", "post@b.example.test", m, DkimMode::Provider),
    )
    .await;
    let c = sender(
        &st,
        &input("C", "post@c.example.test", m, DkimMode::Provider),
    )
    .await;
    st.assign_sender(1, Some(b)).await.unwrap();
    contact(&st, "leser@example.test").await;
    let d = draft(&st).await;
    let code = st
        .mark_tested(&st.campaign(d).await.unwrap())
        .await
        .unwrap();
    st.sender_make_default(c).await.unwrap();
    st.approve_tested_campaign(d, &code, t0()).await.unwrap();
}
