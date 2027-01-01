//! Findings about sending and senders (card 250EDFA8): each test states the right behaviour. Real MariaDB
//! (TEST_DATABASE_URL), mails in memory.

use chrono::{DateTime, Duration, TimeZone, Utc};
use newsletter::encryption::test_key;
use newsletter::mailer::{Mail, Mailer, SendError};
use newsletter::mailserver::{Eingabe, Mailserver, test_eingabe};
use newsletter::senders::{DkimMode, DnsState, Input};
use newsletter::store::{Store, testdb};
use newsletter::versand::{self, Settings};

/// Takes `delay_ms` per mail, fails for addresses starting with "gone", pauses `pause` while sending.
#[derive(Default)]
struct Fake {
    delay_ms: u64,
    pause: Option<(Store, u64)>,
}

#[async_trait::async_trait]
impl Mailer for Fake {
    async fn send(&self, _: &Mailserver, mail: Mail) -> Result<(), SendError> {
        if let Some((st, id)) = &self.pause {
            // The report mail after the send goes out when the campaign can no longer be paused.
            let _ = st.pause_campaign(*id).await;
        }
        tokio::time::sleep(std::time::Duration::from_millis(self.delay_ms)).await;
        if mail.to.starts_with("gone") {
            return Err(SendError::Permanent("550 5.1.1 user unknown".into()));
        }
        Ok(())
    }
}

fn t0() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 12, 3, 10, 0, 0).unwrap()
}

fn settings() -> Settings {
    Settings {
        max_attempts: 4,
        public_url: "http://news.example.test".into(),
    }
}

async fn fresh() -> Store {
    let st = testdb::fresh().await;
    let mut e = test_eingabe("Praxis", "127.0.0.1", 1025, "newsletter@example.test");
    e.standard = true;
    st.mailserver_anlegen(&e, &test_key(), t0()).await.unwrap();
    st
}

async fn contact(st: &Store, email: &str) -> u64 {
    sqlx::query(
        "INSERT INTO contacts (email, status, source, unsubscribe_token) VALUES (?, 'subscribed', 'test', ?)",
    )
    .bind(email)
    .bind(newsletter::links::new_token())
    .execute(st.pool())
    .await
    .unwrap()
    .last_insert_id()
}

async fn released(st: &Store) -> u64 {
    let id = st
        .create_campaign("December", "Hello", None, t0())
        .await
        .unwrap();
    st.approve_campaign(id, t0()).await.unwrap();
    id
}

/// How long after `start` the last value of `column` in `table` lies, in milliseconds.
async fn last_after(st: &Store, table: &str, column: &str, start: DateTime<Utc>) -> i64 {
    let last: chrono::NaiveDateTime = sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
        "SELECT MAX({column}) FROM {table}"
    )))
    .fetch_one(st.pool())
    .await
    .unwrap();
    (last - start.naive_utc()).num_milliseconds()
}

/// The send time of a mail is when it went out: the limits per minute and hour count on it.
#[tokio::test]
async fn send_time_is_the_time_of_sending() {
    let st = fresh().await;
    for n in ["a", "b", "c"] {
        contact(&st, &format!("{n}@example.test")).await;
    }
    released(&st).await;
    let mailer = Fake {
        delay_ms: 600,
        ..Default::default()
    };
    versand::run_once(&st, &mailer, &settings(), t0())
        .await
        .unwrap();
    let late = last_after(&st, "deliveries", "sent_at", t0()).await;
    assert!(
        late >= 1100,
        "third mail recorded {late} ms after the start"
    );
}

/// The same for confirmation mails, which count against the same limits.
#[tokio::test]
async fn confirmation_send_time_is_the_time_of_sending() {
    let st = fresh().await;
    for n in ["a", "b", "c"] {
        let token = format!("{n:0>43}");
        let id = contact(&st, &format!("{n}@example.test")).await;
        sqlx::query("UPDATE contacts SET status = 'pending', confirm_token = ? WHERE id = ?")
            .bind(&token)
            .bind(id)
            .execute(st.pool())
            .await
            .unwrap();
        sqlx::query(
            "REPLACE INTO abos (contact_id, newsletter_id, status, confirm_token) VALUES (?, 1, 'pending', ?)",
        )
        .bind(id)
        .bind(&token)
        .execute(st.pool())
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO confirmation_queue (mandant_id, contact_id, tag_id, token, next_attempt_at) \
             VALUES (1, ?, 0, ?, ?)",
        )
        .bind(id)
        .bind(&token)
        .bind(t0().naive_utc())
        .execute(st.pool())
        .await
        .unwrap();
    }
    let mailer = Fake {
        delay_ms: 600,
        ..Default::default()
    };
    versand::run_once(&st, &mailer, &settings(), t0())
        .await
        .unwrap();
    let late = last_after(&st, "confirmation_queue", "sent_at", t0()).await;
    assert!(
        late >= 1100,
        "third mail recorded {late} ms after the start"
    );
}

/// Paused while the last mail is on its way: everything is out, so the send is finished.
#[tokio::test]
async fn pause_during_the_last_mail_still_finishes() {
    let st = fresh().await;
    contact(&st, "a@example.test").await;
    let id = released(&st).await;
    let mailer = Fake {
        pause: Some((st.clone(), id)),
        ..Default::default()
    };
    versand::run_once(&st, &mailer, &settings(), t0())
        .await
        .unwrap();
    let r = st.report(id).await.unwrap();
    assert_eq!((r.status.as_str(), r.sent, r.pending), ("done", 1, 0));
}

/// A send paused with mails still open stays paused.
#[tokio::test]
async fn pause_with_mails_left_stays_paused() {
    let st = fresh().await;
    contact(&st, "a@example.test").await;
    contact(&st, "b@example.test").await;
    let id = released(&st).await;
    let mailer = Fake {
        pause: Some((st.clone(), id)),
        ..Default::default()
    };
    versand::run_once(&st, &mailer, &settings(), t0())
        .await
        .unwrap();
    let r = st.report(id).await.unwrap();
    assert_eq!((r.status.as_str(), r.sent, r.pending), ("paused", 1, 1));
}

/// A failed address that was deleted afterwards still counts as failed: the numbers add up.
#[tokio::test]
async fn report_still_adds_up_after_deleting_a_failed_recipient() {
    let st = fresh().await;
    let gone = contact(&st, "gone@example.test").await;
    contact(&st, "a@example.test").await;
    let id = released(&st).await;
    versand::run_once(&st, &Fake::default(), &settings(), t0())
        .await
        .unwrap();
    newsletter::removal::delete_contacts(
        &st,
        newsletter::removal::DeleteContacts {
            ids: &[gone],
            scope: &newsletter::permissions::Scope::All,
            block: false,
            confirm: true,
            actor: (None, "web"),
            now: t0(),
        },
    )
    .await
    .unwrap();
    let r = st.report(id).await.unwrap();
    assert_eq!((r.total, r.sent, r.failed.len()), (2, 1, 0));
    assert_eq!((r.failed_deleted, r.failed_count()), (1, 1));
    let mail = versand::report_mail(
        "Beispielpraxis",
        "#0054a3",
        "http://news.example.test",
        "chef@example.test",
        &st.campaign(id).await.unwrap(),
        &r,
    );
    assert!(mail.body.contains("Nicht erreichbar: 1\n"), "{}", mail.body);
    // Nothing is listed, so the note must not speak of a further address.
    assert!(
        mail.body
            .contains("Eine nicht erreichbare Adresse wurde inzwischen gelöscht."),
        "{}",
        mail.body
    );
}

async fn server(st: &Store) -> u64 {
    let mut e = test_eingabe("Praxis", "127.0.0.1", 1025, "");
    e.absender_name = String::new();
    st.mailserver_anlegen(&e, &test_key(), t0()).await.unwrap()
}

fn input(address: &str, server: u64) -> Input {
    Input {
        name: "Beispielpraxis".into(),
        address: address.into(),
        mail_server: server,
        dkim_mode: DkimMode::Provider,
        ..Default::default()
    }
}

async fn ready_sender(st: &Store, i: &Input) -> u64 {
    let id = st.sender_create(i, &test_key(), t0()).await.unwrap();
    st.save_dns_state(id, DnsState::Ready, &[], &[], t0())
        .await
        .unwrap();
    id
}

async fn dns_state(st: &Store, id: u64) -> DnsState {
    st.sender(id).await.unwrap().dns_state
}

#[tokio::test]
async fn a_changed_selector_resets_the_dns_state() {
    let st = testdb::fresh().await;
    let m = server(&st).await;
    let mut i = input("post@a.example.test", m);
    i.dkim_selector = "selector1".into();
    let a = ready_sender(&st, &i).await;
    st.sender_update(a, &i, &test_key(), t0()).await.unwrap();
    assert_eq!(dns_state(&st, a).await, DnsState::Ready, "nothing changed");
    i.dkim_selector = "typo".into();
    st.sender_update(a, &i, &test_key(), t0()).await.unwrap();
    assert_eq!(dns_state(&st, a).await, DnsState::Unchecked);
}

#[tokio::test]
async fn a_changed_mail_server_host_resets_the_dns_state() {
    let st = testdb::fresh().await;
    let m = server(&st).await;
    let a = ready_sender(&st, &input("post@a.example.test", m)).await;
    let mut e = Eingabe::of(&st.installation_server(m).await.unwrap());
    e.absender_adresse = String::new();
    e.absender_name = String::new();
    e.bezeichnung = "Renamed".into();
    st.mailserver_aendern(m, &e, &test_key(), t0())
        .await
        .unwrap();
    assert_eq!(dns_state(&st, a).await, DnsState::Ready, "same host");
    e.host = "smtp.other.example.test".into();
    st.mailserver_aendern(m, &e, &test_key(), t0())
        .await
        .unwrap();
    assert_eq!(dns_state(&st, a).await, DnsState::Unchecked);
}

#[tokio::test]
async fn a_refused_mail_server_creation_leaves_no_server() {
    let st = testdb::fresh().await;
    // Both checks accept the same addresses, so only the database can still refuse the sender.
    sqlx::query("ALTER TABLE senders ADD CONSTRAINT refuse_all CHECK (address = '')")
        .execute(st.pool())
        .await
        .unwrap();
    let e = test_eingabe("Praxis", "127.0.0.1", 1025, "post@example.test");
    st.mailserver_anlegen(&e, &test_key(), t0())
        .await
        .expect_err("the sender cannot be stored");
    let left: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM mailserver")
        .fetch_one(st.pool())
        .await
        .unwrap();
    assert_eq!(left, 0);
}

/// Choosing the default means following it, also when the chosen sender becomes the default later.
#[tokio::test]
async fn the_stored_choice_never_points_at_the_default_sender() {
    let st = testdb::fresh().await;
    let m = server(&st).await;
    let a = st
        .sender_create(&input("post@a.example.test", m), &test_key(), t0())
        .await
        .unwrap();
    let b = st
        .sender_create(&input("post@b.example.test", m), &test_key(), t0())
        .await
        .unwrap();
    st.assign_sender(1, Some(b)).await.unwrap();
    st.sender_make_default(b).await.unwrap();
    assert_eq!(st.sender_assignment(1).await.unwrap(), None);
    st.sender_make_default(a).await.unwrap();
    assert_eq!(st.sender_of(1).await.unwrap().unwrap().id, a);

    // A choice stored by an older version that points at the default reads as "follow the default".
    sqlx::query("UPDATE mandanten SET sender_id = ? WHERE id = 1")
        .bind(a)
        .execute(st.pool())
        .await
        .unwrap();
    assert_eq!(st.sender_assignment(1).await.unwrap(), None);
    st.sender_make_default(b).await.unwrap();
    assert_eq!(st.sender_of(1).await.unwrap().unwrap().id, b);
}

/// Time passes between rounds as well: the retry pause counts from the failed attempt.
#[tokio::test]
async fn a_retry_waits_from_the_attempt_not_from_the_start_of_the_round() {
    struct SlowThenBusy;
    #[async_trait::async_trait]
    impl Mailer for SlowThenBusy {
        async fn send(&self, _: &Mailserver, _: Mail) -> Result<(), SendError> {
            tokio::time::sleep(std::time::Duration::from_millis(600)).await;
            Err(SendError::Temporary("451 try later".into()))
        }
    }
    let st = fresh().await;
    contact(&st, "a@example.test").await;
    released(&st).await;
    versand::run_once(&st, &SlowThenBusy, &settings(), t0())
        .await
        .unwrap();
    let next = last_after(&st, "deliveries", "next_attempt_at", t0()).await;
    let pause = Duration::minutes(1).num_milliseconds();
    assert!(
        next >= pause + 500,
        "next attempt {next} ms after the start"
    );
}
