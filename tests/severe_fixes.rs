//! Regressions for the severe findings fixed in 0.26.3, against a real MariaDB.

use chrono::{DateTime, TimeZone, Utc};
use newsletter::encryption::{EncryptionKey, test_key};
use newsletter::installation::Installation;
use newsletter::mailer::{Mail, Mailer, SendError, SmtpMailer};
use newsletter::mailserver::{Mailserver, test_eingabe};
use newsletter::proxy::TrustedProxies;
use newsletter::senders::{DkimMode, Input};
use newsletter::store::{Store, testdb};
use newsletter::tags::{Entry, Vormerkung};
use newsletter::versand::Settings;
use serde_json::{Value, json};
use std::sync::atomic::{AtomicU8, Ordering::SeqCst};
use std::sync::{Arc, Mutex};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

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
    st.mailserver_anlegen(&e, &test_key(), t0()).await.unwrap()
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
    st.sender_create(i, &test_key(), t0()).await.unwrap()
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
        key: test_key(),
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
    st.sender_update(own, &moved, &test_key(), t0())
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
    st.approve_tested_campaign(kept, &code, t0(), None)
        .await
        .unwrap();

    let switched = draft(&st).await;
    let code = st
        .mark_tested(&st.campaign(switched).await.unwrap())
        .await
        .unwrap();
    st.sender_make_default(b).await.unwrap();
    assert!(
        st.approve_tested_campaign(switched, &code, t0(), None)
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
        st.approve_tested_campaign(switched, &code, t0(), None)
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
    st.approve_tested_campaign(d, &code, t0(), None)
        .await
        .unwrap();
}

/// How the fake outgoing server behaves.
const WORKS: u8 = 0;
/// Takes the whole mail and never answers.
const SILENT_AFTER_DATA: u8 = 1;
const REJECTS_LOGIN: u8 = 2;
/// Takes the whole mail and then resets the connection.
const DROPS_AFTER_DATA: u8 = 3;
/// Decides by the recipient: `full…` is refused for now, `gone…` for good, `drop…` gets a reset after the data.
const BY_RECIPIENT: u8 = 4;

/// Fake outgoing server: its port, its behaviour (changeable) and the recipients of every mail it fully received.
async fn fake_smtp(mode: u8) -> (u16, Arc<AtomicU8>, Arc<Mutex<Vec<String>>>) {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let mode = Arc::new(AtomicU8::new(mode));
    let got = Arc::new(Mutex::new(Vec::new()));
    let (behaviour, received) = (mode.clone(), got.clone());
    tokio::spawn(async move {
        loop {
            let (socket, _) = listener.accept().await.unwrap();
            let (behaviour, received) = (behaviour.clone(), received.clone());
            // Closing then sends a reset instead of an orderly end.
            if matches!(behaviour.load(SeqCst), DROPS_AFTER_DATA | BY_RECIPIENT) {
                #[allow(deprecated)]
                socket.set_linger(Some(std::time::Duration::ZERO)).ok();
            }
            tokio::spawn(async move {
                let (read, mut write) = socket.into_split();
                let mut lines = BufReader::new(read).lines();
                let mut to = String::new();
                write.write_all(b"220 fake\r\n").await.ok();
                while let Ok(Some(line)) = lines.next_line().await {
                    let upper = line.to_ascii_uppercase();
                    let answer: &str = if upper.starts_with("EHLO") {
                        "250-fake\r\n250 AUTH PLAIN LOGIN\r\n"
                    } else if upper.starts_with("AUTH") {
                        if behaviour.load(SeqCst) == REJECTS_LOGIN {
                            "535 5.7.8 Authentication credentials invalid\r\n"
                        } else {
                            "235 ok\r\n"
                        }
                    } else if upper.starts_with("RCPT") {
                        to = line.split(['<', '>']).nth(1).unwrap_or("").to_string();
                        let refusing = behaviour.load(SeqCst) == BY_RECIPIENT;
                        if refusing && to.starts_with("full") {
                            "451 4.7.1 try again later\r\n"
                        } else if refusing && to.starts_with("gone") {
                            "550 5.1.1 user unknown\r\n"
                        } else {
                            "250 ok\r\n"
                        }
                    } else if upper.starts_with("DATA") {
                        write.write_all(b"354 go\r\n").await.ok();
                        while let Ok(Some(l)) = lines.next_line().await {
                            if l == "." {
                                break;
                            }
                        }
                        received.lock().unwrap().push(to.clone());
                        if behaviour.load(SeqCst) == SILENT_AFTER_DATA {
                            std::future::pending::<()>().await;
                        }
                        let mode = behaviour.load(SeqCst);
                        if mode == DROPS_AFTER_DATA
                            || (mode == BY_RECIPIENT && to.starts_with("drop"))
                        {
                            return;
                        }
                        "250 queued\r\n"
                    } else if upper.starts_with("QUIT") {
                        "221 bye\r\n"
                    } else {
                        "250 ok\r\n"
                    };
                    if write.write_all(answer.as_bytes()).await.is_err() {
                        return;
                    }
                }
            });
        }
    });
    (port, mode, got)
}

fn smtp_mailer() -> SmtpMailer {
    let i = Installation::neu(false, vec![], TrustedProxies::default());
    i.interne_ziele_erlauben(true);
    SmtpMailer::new(test_key(), i).with_send_timeout(std::time::Duration::from_secs(2))
}

async fn run_at(st: &Store, mailer: &SmtpMailer, minutes: i64) {
    let settings = settings();
    let pass = newsletter::versand::run_once(
        st,
        mailer,
        &settings,
        t0() + chrono::Duration::minutes(minutes),
    );
    tokio::time::timeout(std::time::Duration::from_secs(20), pass)
        .await
        .expect("the send loop hangs")
        .unwrap();
}

#[tokio::test]
async fn a_silent_mail_server_does_not_hold_up_the_send_loop() {
    let (silent, _, silent_got) = fake_smtp(SILENT_AFTER_DATA).await;
    let (working, _, working_got) = fake_smtp(WORKS).await;
    let st = testdb::fresh().await;
    let m = server(&st, silent).await;
    let other = server(&st, working).await;
    sender(
        &st,
        &input("A", "post@a.example.test", m, DkimMode::Provider),
    )
    .await;
    let b = sender(
        &st,
        &input("B", "post@b.example.test", other, DkimMode::Provider),
    )
    .await;
    sqlx::query("INSERT INTO mandanten (id, name, kennung) VALUES (2, 'Beispielverein', 'verein')")
        .execute(st.pool())
        .await
        .unwrap();
    st.migrate().await.unwrap();
    st.assign_sender(2, Some(b)).await.unwrap();
    contact(&st, "eins@example.test").await;
    contact(&st, "zwei@example.test").await;
    let held = draft(&st).await;
    st.approve_campaign(held, t0()).await.unwrap();
    sqlx::query(
        "INSERT INTO contacts (mandant_id, email, status, source, unsubscribe_token) \
         VALUES (2, 'drei@example.test', 'subscribed', 'test', 'token-drei')",
    )
    .execute(st.pool())
    .await
    .unwrap();
    let second = st.fuer(2);
    let free = draft(&second).await;
    second.approve_campaign(free, t0()).await.unwrap();

    let mailer = smtp_mailer();
    run_at(&st, &mailer, 0).await;
    let report = st.report(held).await.unwrap();
    assert_eq!(
        silent_got.lock().unwrap().len(),
        1,
        "one recipient per pause"
    );
    assert_eq!((report.failed.len(), report.pending), (1, 1));
    assert!(
        newsletter::versand::grund_einfach(&report.failed[0].error).contains("unklar"),
        "{}",
        report.failed[0].error
    );
    assert_eq!(*working_got.lock().unwrap(), ["drei@example.test"]);
}

/// Card 043186DB: the mail may well have arrived, so the program must not send it again by itself.
#[tokio::test]
async fn a_connection_reset_after_the_mail_was_handed_over_sends_no_second_mail() {
    let (port, _, got) = fake_smtp(DROPS_AFTER_DATA).await;
    let st = testdb::fresh().await;
    let m = server(&st, port).await;
    sender(
        &st,
        &input("A", "post@a.example.test", m, DkimMode::Provider),
    )
    .await;
    contact(&st, "leser@example.test").await;
    let id = draft(&st).await;
    st.approve_campaign(id, t0()).await.unwrap();

    let mailer = smtp_mailer();
    for minutes in [0, 3, 10, 45, 80] {
        run_at(&st, &mailer, minutes).await;
    }
    assert_eq!(got.lock().unwrap().len(), 1, "no second mail");
    let report = st.report(id).await.unwrap();
    assert_eq!((report.pending, report.failed.len()), (0, 1));
    let reason = newsletter::versand::grund_einfach(&report.failed[0].error);
    assert!(reason.contains("unklar"), "{reason}");
}

/// Card 8F648176: after an outage only the ones the send did not reach get it again.
#[tokio::test]
async fn only_the_unreached_get_a_finished_send_again() {
    use newsletter::versand::{FailureGroup, resend_unreached};
    let (port, mode, got) = fake_smtp(BY_RECIPIENT).await;
    let st = testdb::fresh().await;
    let m = server(&st, port).await;
    sender(
        &st,
        &input("A", "post@a.example.test", m, DkimMode::Provider),
    )
    .await;
    // The order matters: the broken connection pauses the server, so it comes last.
    for n in ["ok", "full", "gone", "drop"] {
        contact(&st, &format!("{n}@example.test")).await;
    }
    let id = draft(&st).await;
    st.approve_campaign(id, t0()).await.unwrap();
    let mailer = smtp_mailer();
    for minutes in [0, 2, 20, 60, 100] {
        run_at(&st, &mailer, minutes).await;
    }
    let groups = |r: &newsletter::versand::Report| {
        let mut g: Vec<(String, FailureGroup)> = r
            .failed
            .iter()
            .map(|f| (f.email.split('@').next().unwrap().to_string(), f.group))
            .collect();
        g.sort_by(|a, b| a.0.cmp(&b.0));
        g
    };
    let report = st.report(id).await.unwrap();
    assert_eq!(report.status, "done");
    assert_eq!(
        groups(&report),
        [
            ("drop".to_string(), FailureGroup::Unclear),
            ("full".to_string(), FailureGroup::NotDelivered),
            ("gone".to_string(), FailureGroup::Dead),
        ]
    );
    let received = |name: &str| {
        let address = format!("{name}@example.test");
        got.lock()
            .unwrap()
            .iter()
            .filter(|a| **a == address)
            .count()
    };

    // The server still does not answer: nothing is queued.
    let closed = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let nobody = closed.local_addr().unwrap().port();
    drop(closed);
    let set_port = |p: u16| {
        sqlx::query(
            "UPDATE mailserver SET port = ?, updated_at = CURRENT_TIMESTAMP(6) WHERE id = ?",
        )
        .bind(p)
        .bind(m)
        .execute(st.pool())
    };
    set_port(nobody).await.unwrap();
    let refused = resend_unreached(
        &st,
        &mailer,
        id,
        false,
        t0() + chrono::Duration::minutes(110),
    )
    .await
    .unwrap_err()
    .to_string();
    assert!(refused.contains("Es wurde nichts gesendet"), "{refused}");
    assert_eq!(st.report(id).await.unwrap().status, "done");
    set_port(port).await.unwrap();

    // Recovered: without the tick only the certainly not delivered one.
    mode.store(WORKS, SeqCst);
    let n = resend_unreached(
        &st,
        &mailer,
        id,
        false,
        t0() + chrono::Duration::minutes(120),
    )
    .await
    .unwrap();
    assert_eq!(n, 1);
    // A second click finds a running send.
    assert!(
        resend_unreached(
            &st,
            &mailer,
            id,
            false,
            t0() + chrono::Duration::minutes(120)
        )
        .await
        .is_err()
    );
    run_at(&st, &mailer, 121).await;
    assert_eq!(
        (
            received("ok"),
            received("full"),
            received("drop"),
            received("gone")
        ),
        (1, 1, 1, 0)
    );
    let report = st.report(id).await.unwrap();
    assert_eq!((report.status.as_str(), report.sent), ("done", 2));

    // With the tick the unclear one too; the dead address never.
    let n = resend_unreached(
        &st,
        &mailer,
        id,
        true,
        t0() + chrono::Duration::minutes(130),
    )
    .await
    .unwrap();
    assert_eq!(n, 1);
    run_at(&st, &mailer, 131).await;
    assert_eq!(
        (received("ok"), received("drop"), received("gone")),
        (1, 2, 0)
    );
    let left = resend_unreached(
        &st,
        &mailer,
        id,
        true,
        t0() + chrono::Duration::minutes(140),
    )
    .await
    .unwrap_err()
    .to_string();
    assert!(left.contains("niemanden"), "{left}");
}

/// Sends from before the reason group was noted: only unmistakable texts count as certainly not delivered.
#[tokio::test]
async fn failures_of_old_sends_are_unclear_unless_the_text_leaves_no_doubt() {
    use newsletter::versand::FailureGroup::{Dead, NotDelivered, Unclear};
    let st = testdb::fresh().await;
    let cases = [
        ("SMTP: transient error (451): 4.7.1 later", NotDelivered),
        ("SMTP: Connection error: Connection refused", NotDelivered),
        ("SMTP: permanent error (550): 5.1.1 unknown", Dead),
        ("SMTP: network error: reset", Unclear),
        ("SMTP: response error: incomplete response", Unclear),
        ("irgendetwas", Unclear),
    ];
    for i in 0..cases.len() {
        contact(&st, &format!("p{i}@example.test")).await;
    }
    let id = draft(&st).await;
    st.approve_campaign(id, t0()).await.unwrap();
    for (i, (text, _)) in cases.iter().enumerate() {
        sqlx::query(
            "UPDATE deliveries d JOIN contacts c ON c.id = d.contact_id SET d.status = 'failed', d.last_error = ? \
             WHERE c.email = ?",
        )
        .bind(text)
        .bind(format!("p{i}@example.test"))
        .execute(st.pool())
        .await
        .unwrap();
    }
    let report = st.report(id).await.unwrap();
    for (f, (text, group)) in report.failed.iter().zip(cases) {
        assert_eq!(f.group, group, "{text}");
    }
    assert_eq!(report.failed.len(), cases.len());
}

#[tokio::test]
async fn a_rejected_login_keeps_the_recipients_waiting() {
    let (port, mode, got) = fake_smtp(REJECTS_LOGIN).await;
    let st = testdb::fresh().await;
    let m = server(&st, port).await;
    sender(
        &st,
        &input("A", "post@a.example.test", m, DkimMode::Provider),
    )
    .await;
    // The administration refuses a login without TLS; the fake server has none.
    sqlx::query("UPDATE mailserver SET benutzer = 'user', passwort = ?")
        .bind(test_key().encrypt("old-password"))
        .execute(st.pool())
        .await
        .unwrap();
    for n in ["a", "b", "c"] {
        contact(&st, &format!("{n}@example.test")).await;
    }
    let id = draft(&st).await;
    st.approve_campaign(id, t0()).await.unwrap();

    let mailer = smtp_mailer();
    for minutes in [0, 3, 10, 45, 80] {
        run_at(&st, &mailer, minutes).await;
    }
    let report = st.report(id).await.unwrap();
    assert_eq!((report.pending, report.failed.len()), (3, 0));
    let reason: String = sqlx::query_scalar("SELECT last_error FROM deliveries LIMIT 1")
        .fetch_one(st.pool())
        .await
        .unwrap();
    assert!(
        reason.starts_with("Wartet: ") && reason.contains("Passwort"),
        "{reason}"
    );

    mode.store(WORKS, SeqCst);
    run_at(&st, &mailer, 90).await;
    assert_eq!(got.lock().unwrap().len(), 3);
}

/// A signed-in person who manages only the first newsletter, and a second newsletter they have no access to.
async fn manager_of_the_first_newsletter(st: &Store) -> u64 {
    sqlx::query("INSERT INTO mandanten (id, name, kennung) VALUES (2, 'Beispielverein', 'verein')")
        .execute(st.pool())
        .await
        .unwrap();
    st.migrate().await.unwrap();
    for query in [
        "INSERT INTO users (id, email, name) VALUES (7, 'kim@example.test', 'Kim Kunde')",
        "INSERT INTO mandant_mitglieder (mandant_id, user_id) VALUES (1, 7)",
        "INSERT INTO access_grants (user_id, role_id, newsletter_id) SELECT 7, id, 1 FROM roles \
         WHERE name = 'Verwaltung'",
    ] {
        sqlx::query(query).execute(st.pool()).await.unwrap();
    }
    7
}

async fn number(st: &Store, query: &'static str) -> i64 {
    sqlx::query_scalar(query)
        .fetch_one(st.pool())
        .await
        .unwrap()
}

/// A named newsletter is never silently replaced by the only one the person may work on.
#[tokio::test]
async fn the_assistant_refuses_a_named_newsletter_it_may_not_work_on() {
    let st = testdb::fresh().await;
    let user = Some(manager_of_the_first_newsletter(&st).await);
    contact(&st, "max@example.test").await;

    for (tool, arguments) in [
        (
            "contact_delete",
            json!({"newsletter": "Beispielverein", "emails": ["max@example.test"], "confirm": true}),
        ),
        (
            "tag_speichern",
            json!({"newsletter": "Beispielverein", "name": "Vereinsfest"}),
        ),
        (
            "newsletter_settings_save",
            json!({"newsletter": "verein", "topic": "Nur für den Verein"}),
        ),
        ("tags", json!({"newsletter": "Gibt es nicht"})),
        ("tags", json!({"newsletter": 999})),
    ] {
        let (failed, text) = call(&st, user, tool, arguments).await;
        assert!(
            failed && text.contains("gibt es für dich nicht"),
            "{tool}: {text}"
        );
    }
    assert_eq!(number(&st, "SELECT COUNT(*) FROM contacts").await, 1);
    assert_eq!(number(&st, "SELECT COUNT(*) FROM tags").await, 0);

    // The own newsletter still works, named by name, or not at all.
    for arguments in [
        json!({"newsletter": "Newsletter 1", "name": "Sommerfest"}),
        json!({"name": "Winterfest"}),
    ] {
        let (failed, text) = call(&st, user, "tag_speichern", arguments).await;
        assert!(!failed, "{text}");
    }
}

/// After a key rotation everything stored encrypted must be readable with the new key alone.
#[tokio::test]
async fn key_rotation_covers_sender_keys_the_ai_key_and_approved_sends() {
    let st = testdb::fresh().await;
    let old = test_key();
    let new = EncryptionKey::from_text("AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=").unwrap();
    let m = server(&st, 1025).await;
    let own = approved_send_of_own_sender(&st, m).await;
    sqlx::query(
        "INSERT INTO einstellungen (name, wert, geaendert_am) VALUES ('claude_api_key', ?, NOW())",
    )
    .bind(old.encrypt("example-api-key"))
    .execute(st.pool())
    .await
    .unwrap();

    newsletter::customer::rotate_key(&st, &old, &new)
        .await
        .unwrap();

    let sender_key = st.sender(own).await.unwrap().dkim_private_key.unwrap();
    assert!(new.decrypt(&sender_key).is_ok(), "sender key");
    let ai_key: String =
        sqlx::query_scalar("SELECT wert FROM einstellungen WHERE name = 'claude_api_key'")
            .fetch_one(st.pool())
            .await
            .unwrap();
    assert_eq!(new.decrypt(&ai_key).unwrap(), "example-api-key");
    let approved: String = sqlx::query_scalar(
        "SELECT JSON_UNQUOTE(JSON_EXTRACT(approved_config, '$.signature.encrypted_key')) FROM campaigns",
    )
    .fetch_one(st.pool())
    .await
    .unwrap();
    assert!(new.decrypt(&approved).is_ok(), "key of the approved send");
}

/// A tag form without its own confirmation mail must still ask whoever left, or never confirmed, by mail: they
/// only come back through the newsletter confirmation.
#[tokio::test]
async fn a_tag_form_without_mail_asks_whoever_left_or_never_confirmed() {
    let st = testdb::fresh().await;
    sqlx::query("INSERT INTO tags (mandant_id, kennung, name) VALUES (1, 'kurs', 'Kurs')")
        .execute(st.pool())
        .await
        .unwrap();
    let mut tag = st.tag_finden("kurs").await.unwrap();
    tag.confirmation_mail = false;
    for (email, status) in [
        ("left@example.test", "unsubscribed"),
        ("open@example.test", "pending"),
        ("noted-then-left@example.test", "ohne"),
        ("new@example.test", ""),
    ] {
        if !status.is_empty() {
            contact(&st, email).await;
            sqlx::query("UPDATE contacts SET status = ? WHERE email = ?")
                .bind(status)
                .bind(email)
                .execute(st.pool())
                .await
                .unwrap();
        }
    }
    let entry = |email: &str| Vormerkung {
        email: email.into(),
        version: "v1".into(),
        text: None,
        quelle: "formular".into(),
        ip: "198.51.100.7".into(),
        now: t0(),
    };
    // Noted by a form like this before, then gone: the old proof must not stand in for the mail.
    st.public_entry(&tag, &entry("noted-then-left@example.test"))
        .await
        .unwrap();
    sqlx::query(
        "UPDATE contacts SET status = 'unsubscribed' WHERE email = 'noted-then-left@example.test'",
    )
    .execute(st.pool())
    .await
    .unwrap();

    for email in [
        "left@example.test",
        "open@example.test",
        "noted-then-left@example.test",
    ] {
        let outcome = st.public_entry(&tag, &entry(email)).await.unwrap();
        assert!(
            matches!(outcome, Entry::Newsletter),
            "{email}: no confirmation mail"
        );
    }
    // A new address is still signed up at once, without a mail.
    let outcome = st
        .public_entry(&tag, &entry("new@example.test"))
        .await
        .unwrap();
    assert!(matches!(outcome, Entry::Nothing), "new address");
    assert_eq!(
        st.contact_by_email("new@example.test")
            .await
            .unwrap()
            .status,
        "subscribed"
    );
}
