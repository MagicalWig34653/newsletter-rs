//! Tests of newsletter sending against a real MariaDB (TEST_DATABASE_URL), mails in memory.

use chrono::{DateTime, Duration, TimeZone, Utc};
use newsletter::mailer::{Mail, Mailer, SendError};
use newsletter::store::{Store, testdb};
use newsletter::versand::{self, Limits, SendCounts, Settings};
use std::sync::{Arc, Mutex};

const PUBLIC: &str = "http://news.example.test";

type Antwort = fn(&str) -> Result<(), SendError>;

/// Mailer in memory; `antwort` decides the result per recipient.
#[derive(Default)]
struct MemMailer {
    sent: Mutex<Vec<Mail>>,
    antwort: Mutex<Option<Antwort>>,
    /// Mail server per sent mail (number, sender).
    ueber: Mutex<Vec<(u64, String)>>,
}

#[async_trait::async_trait]
impl Mailer for MemMailer {
    async fn send(
        &self,
        ms: &newsletter::mailserver::Mailserver,
        mail: Mail,
    ) -> Result<(), SendError> {
        if let Some(f) = *self.antwort.lock().unwrap() {
            f(&mail.to)?;
        }
        self.ueber
            .lock()
            .unwrap()
            .push((ms.id, ms.absender_adresse.clone()));
        // Short pause so that concurrent runs really overlap.
        tokio::time::sleep(std::time::Duration::from_millis(5)).await;
        self.sent.lock().unwrap().push(mail);
        Ok(())
    }
}

impl MemMailer {
    fn an(&self) -> Vec<String> {
        let mut v: Vec<String> = self
            .sent
            .lock()
            .unwrap()
            .iter()
            .map(|m| m.to.clone())
            .collect();
        v.sort();
        v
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

/// Create a mail server without noticeable limits.
async fn mailserver(st: &Store, bezeichnung: &str, adresse: &str, standard: bool) -> u64 {
    let mut e = newsletter::mailserver::test_eingabe(bezeichnung, "127.0.0.1", 1025, adresse);
    e.standard = standard;
    st.mailserver_anlegen(&e, &newsletter::encryption::test_key(), t0())
        .await
        .unwrap()
}

/// Empty database with a default mail server.
async fn frisch() -> Store {
    let st = testdb::fresh().await;
    mailserver(&st, "Praxis", "newsletter@example.test", true).await;
    st
}

/// Set the limits of a mail server directly (0 = no limit).
async fn grenzen(st: &Store, ms: u64, minute: u32, stunde: u32, tag: u32) {
    sqlx::query("UPDATE mailserver SET pro_minute = ?, pro_stunde = ?, pro_tag = ? WHERE id = ?")
        .bind(minute)
        .bind(stunde)
        .bind(tag)
        .bind(ms)
        .execute(st.pool())
        .await
        .unwrap();
}

async fn standard_id(st: &Store) -> u64 {
    st.mailserver_standard(newsletter::mailserver::MANDANT)
        .await
        .unwrap()
        .unwrap()
        .id
}

fn ohne_grenze() -> Limits {
    Limits {
        per_minute: 0,
        per_hour: 0,
        per_day: 0,
    }
}

/// Creates a contact directly.
async fn kontakt(st: &Store, email: &str, status: &str) -> u64 {
    sqlx::query(
        "INSERT INTO contacts (email, status, source, unsubscribe_token) VALUES (?, ?, 'test', ?)",
    )
    .bind(email)
    .bind(status)
    .bind(newsletter::links::new_token())
    .execute(st.pool())
    .await
    .unwrap()
    .last_insert_id()
}

async fn kontakte(st: &Store, n: usize) -> Vec<String> {
    let mut v = vec![];
    for i in 0..n {
        let e = format!("k{i}@example.test");
        kontakt(st, &e, "subscribed").await;
        v.push(e);
    }
    v
}

async fn neuer_newsletter(st: &Store) -> u64 {
    st.create_campaign(
        "Neuigkeiten",
        "Hallo,\n\nhier sind die Neuigkeiten.",
        None,
        t0(),
    )
    .await
    .unwrap()
}

async fn status_der_sendungen(st: &Store, id: u64) -> Vec<String> {
    sqlx::query_scalar("SELECT status FROM deliveries WHERE campaign_id = ? ORDER BY id")
        .bind(id)
        .fetch_all(st.pool())
        .await
        .unwrap()
}

#[test]
fn drossel_grenzen() {
    let l = Limits {
        per_minute: 2,
        per_hour: 5,
        per_day: 0,
    };
    let c = |minute, hour, day| SendCounts { minute, hour, day };
    assert!(l.allows(&c(0, 0, 0)));
    assert!(l.allows(&c(1, 4, 10_000)), "0 = keine Tagesgrenze");
    assert!(!l.allows(&c(2, 2, 2)), "Minutengrenze");
    assert!(!l.allows(&c(0, 5, 5)), "Stundengrenze");
    assert!(ohne_grenze().allows(&c(1_000_000, 1_000_000, 1_000_000)));
}

#[test]
fn wiederholungsabstaende() {
    assert_eq!(versand::retry_delay(1), Duration::minutes(1));
    assert_eq!(versand::retry_delay(2), Duration::minutes(5));
    assert_eq!(versand::retry_delay(3), Duration::minutes(30));
    assert_eq!(versand::retry_delay(9), Duration::minutes(30));
}

#[tokio::test]
async fn zaehlung_der_sendungen_mit_fester_uhr() {
    let st = frisch().await;
    let k = kontakte(&st, 4).await;
    let id = neuer_newsletter(&st).await;
    st.approve_campaign(id, t0()).await.unwrap();
    // Sent mails at fixed times relative to t0.
    for (email, vor) in k.iter().zip([
        Duration::seconds(30),
        Duration::minutes(10),
        Duration::hours(5),
        Duration::days(2),
    ]) {
        sqlx::query(
            "UPDATE deliveries d JOIN contacts c ON c.id = d.contact_id SET d.status = 'sent', d.sent_at = ? \
             WHERE c.email = ?",
        )
        .bind((t0() - vor).naive_utc())
        .bind(email)
        .execute(st.pool())
        .await
        .unwrap();
    }
    let ms = standard_id(&st).await;
    let c = st.send_counts_je_mailserver(t0()).await.unwrap()[&ms];
    assert_eq!((c.minute, c.hour, c.day), (1, 2, 3));
    let c = st
        .send_counts_je_mailserver(t0() + Duration::minutes(1))
        .await
        .unwrap()[&ms];
    assert_eq!((c.minute, c.hour, c.day), (0, 2, 3));
}

#[tokio::test]
async fn freigabe_ist_idempotent_und_nur_fuer_angemeldete() {
    let st = frisch().await;
    kontakte(&st, 3).await;
    kontakt(&st, "wartend@example.test", "pending").await;
    kontakt(&st, "weg@example.test", "unsubscribed").await;
    let id = neuer_newsletter(&st).await;
    assert_eq!(st.approve_campaign(id, t0()).await.unwrap(), 3);
    assert_eq!(st.approve_campaign(id, t0()).await.unwrap(), 0);
    // A newly subscribed contact does not get in afterwards through a second release either.
    kontakt(&st, "neu@example.test", "subscribed").await;
    assert_eq!(st.approve_campaign(id, t0()).await.unwrap(), 0);
    assert_eq!(status_der_sendungen(&st, id).await.len(), 3);
    assert_eq!(st.campaign(id).await.unwrap().status, "approved");
    assert!(st.campaign(id).await.unwrap().approved_at.is_some());
    let r = st.report(id).await.unwrap();
    assert_eq!((r.total, r.sent, r.pending), (3, 0, 3));
}

#[tokio::test]
async fn eindeutigkeit_verhindert_doppelte_sendung() {
    let st = frisch().await;
    let c = kontakt(&st, "a@example.test", "subscribed").await;
    let id = neuer_newsletter(&st).await;
    st.approve_campaign(id, t0()).await.unwrap();
    let r = sqlx::query(
        "INSERT INTO deliveries (campaign_id, contact_id, status, next_attempt_at) VALUES (?, ?, 'pending', ?)",
    )
    .bind(id)
    .bind(c)
    .bind(t0().naive_utc())
    .execute(st.pool())
    .await;
    assert!(r.is_err(), "zweite Sendung an denselben Kontakt angelegt");
}

#[tokio::test]
async fn entwurf_aendern_nur_vor_der_freigabe() {
    let st = frisch().await;
    let id = neuer_newsletter(&st).await;
    st.update_campaign(id, "Neuer Betreff", "Text", Some("<p>Text</p>"))
        .await
        .unwrap();
    let c = st.campaign(id).await.unwrap();
    assert_eq!(c.subject, "Neuer Betreff");
    assert_eq!(c.body_html.as_deref(), Some("<p>Text</p>"));
    assert_eq!(c.status, "draft");
    kontakte(&st, 1).await;
    st.approve_campaign(id, t0()).await.unwrap();
    assert!(st.update_campaign(id, "x", "y", None).await.is_err());
}

#[tokio::test]
async fn versand_an_alle_angemeldeten_dann_erledigt() {
    let st = frisch().await;
    let k = kontakte(&st, 3).await;
    let id = neuer_newsletter(&st).await;
    st.approve_campaign(id, t0()).await.unwrap();
    let m = MemMailer::default();
    let n = versand::run_once(&st, &m, &settings(), t0()).await.unwrap();
    assert_eq!(n, 3);
    assert_eq!(m.an(), k);
    for mail in m.sent.lock().unwrap().iter() {
        assert_eq!(mail.subject, "Neuigkeiten");
        let lu = &mail
            .headers
            .iter()
            .find(|(h, _)| h == "List-Unsubscribe")
            .unwrap()
            .1;
        let link = lu.trim_matches(['<', '>']);
        assert!(
            mail.body.contains(link),
            "persönlicher Abmelde-Link im Text"
        );
    }
    let c = st.campaign(id).await.unwrap();
    assert_eq!(c.status, "done");
    assert!(c.finished_at.is_some());
    let r = st.report(id).await.unwrap();
    assert_eq!((r.total, r.sent, r.pending, r.failed.len()), (3, 3, 0, 0));
    // Another run sends nothing more.
    assert_eq!(
        versand::run_once(&st, &m, &settings(), t0()).await.unwrap(),
        0
    );
}

#[tokio::test]
async fn abgemeldete_werden_uebersprungen() {
    let st = frisch().await;
    kontakte(&st, 2).await;
    kontakt(&st, "spaeter-weg@example.test", "subscribed").await;
    let id = neuer_newsletter(&st).await;
    st.approve_campaign(id, t0()).await.unwrap();
    sqlx::query(
        "UPDATE contacts SET status = 'unsubscribed' WHERE email = 'spaeter-weg@example.test'",
    )
    .execute(st.pool())
    .await
    .unwrap();
    let m = MemMailer::default();
    versand::run_once(&st, &m, &settings(), t0()).await.unwrap();
    assert_eq!(m.an(), vec!["k0@example.test", "k1@example.test"]);
    let r = st.report(id).await.unwrap();
    assert_eq!((r.total, r.sent, r.skipped, r.pending), (3, 2, 1, 0));
    assert_eq!(st.campaign(id).await.unwrap().status, "done");
}

#[tokio::test]
async fn drosselung_im_durchlauf() {
    let st = frisch().await;
    kontakte(&st, 5).await;
    let id = neuer_newsletter(&st).await;
    st.approve_campaign(id, t0()).await.unwrap();
    let m = MemMailer::default();
    grenzen(&st, standard_id(&st).await, 2, 3, 0).await;
    let s = settings();
    assert_eq!(versand::run_once(&st, &m, &s, t0()).await.unwrap(), 2);
    assert_eq!(
        versand::run_once(&st, &m, &s, t0() + Duration::seconds(59))
            .await
            .unwrap(),
        0
    );
    // New minute, but the hourly limit (3) allows only one more.
    assert_eq!(
        versand::run_once(&st, &m, &s, t0() + Duration::seconds(61))
            .await
            .unwrap(),
        1
    );
    assert_eq!(
        versand::run_once(&st, &m, &s, t0() + Duration::minutes(5))
            .await
            .unwrap(),
        0
    );
    assert_eq!(
        versand::run_once(&st, &m, &s, t0() + Duration::minutes(61))
            .await
            .unwrap(),
        2
    );
    assert_eq!(m.sent.lock().unwrap().len(), 5);
    assert_eq!(st.campaign(id).await.unwrap().status, "done");
}

#[tokio::test]
async fn voruebergehender_fehler_wird_mit_wachsendem_abstand_wiederholt() {
    let st = frisch().await;
    kontakt(&st, "a@example.test", "subscribed").await;
    let id = neuer_newsletter(&st).await;
    st.approve_campaign(id, t0()).await.unwrap();
    let m = MemMailer::default();
    *m.antwort.lock().unwrap() = Some(|_| Err(SendError::Temporary("451 später".into())));
    let mut s = settings();
    s.max_attempts = 3;
    let mut t = t0();
    for (versuch, abstand) in [(1, 1), (2, 5)] {
        assert_eq!(versand::run_once(&st, &m, &s, t).await.unwrap(), 0);
        let (att, next, err): (u32, chrono::NaiveDateTime, Option<String>) = sqlx::query_as(
            "SELECT attempts, next_attempt_at, last_error FROM deliveries WHERE campaign_id = ?",
        )
        .bind(id)
        .fetch_one(st.pool())
        .await
        .unwrap();
        assert_eq!(att, versuch);
        // The pause counts from the attempt, a few milliseconds into the round.
        let next = Utc.from_utc_datetime(&next);
        let pause = next - t - Duration::minutes(abstand);
        assert!(
            pause >= Duration::zero() && pause < Duration::seconds(30),
            "{next}"
        );
        assert!(err.unwrap().contains("451"));
        assert_eq!(status_der_sendungen(&st, id).await, vec!["pending"]);
        // Before the interval has passed nothing happens.
        versand::run_once(&st, &m, &s, next - Duration::seconds(1))
            .await
            .unwrap();
        let att2: u32 = sqlx::query_scalar("SELECT attempts FROM deliveries WHERE campaign_id = ?")
            .bind(id)
            .fetch_one(st.pool())
            .await
            .unwrap();
        assert_eq!(att2, versuch, "zu früh wiederholt");
        t = next;
    }
    // The third and last attempt fails: failed for good.
    versand::run_once(&st, &m, &s, t).await.unwrap();
    assert_eq!(status_der_sendungen(&st, id).await, vec!["failed"]);
    let r = st.report(id).await.unwrap();
    assert_eq!(r.failed.len(), 1);
    assert_eq!(r.failed[0].email, "a@example.test");
    assert!(r.failed[0].error.contains("451"), "{:?}", r.failed);
    assert_eq!(st.campaign(id).await.unwrap().status, "done");
}

#[tokio::test]
async fn endgueltiger_fehler_sofort_fehlgeschlagen() {
    let st = frisch().await;
    kontakt(&st, "abgelehnt@example.test", "subscribed").await;
    kontakt(&st, "ok@example.test", "subscribed").await;
    let id = neuer_newsletter(&st).await;
    st.approve_campaign(id, t0()).await.unwrap();
    let m = MemMailer::default();
    *m.antwort.lock().unwrap() = Some(|to| {
        if to.starts_with("abgelehnt") {
            Err(SendError::Permanent("550 Postfach unbekannt".into()))
        } else {
            Ok(())
        }
    });
    versand::run_once(&st, &m, &settings(), t0()).await.unwrap();
    let r = st.report(id).await.unwrap();
    assert_eq!((r.sent, r.pending), (1, 0));
    assert_eq!(r.failed.len(), 1);
    assert_eq!(r.failed[0].email, "abgelehnt@example.test");
    assert!(r.failed[0].error.contains("550 Postfach unbekannt"));
}

#[tokio::test]
async fn anhalten_und_fortsetzen() {
    let st = frisch().await;
    kontakte(&st, 2).await;
    let id = neuer_newsletter(&st).await;
    st.approve_campaign(id, t0()).await.unwrap();
    st.pause_campaign(id).await.unwrap();
    assert_eq!(st.campaign(id).await.unwrap().status, "paused");
    let m = MemMailer::default();
    let s = settings();
    assert_eq!(versand::run_once(&st, &m, &s, t0()).await.unwrap(), 0);
    assert_eq!(st.campaign(id).await.unwrap().status, "paused");
    st.resume_campaign(id, None).await.unwrap();
    assert_eq!(versand::run_once(&st, &m, &s, t0()).await.unwrap(), 2);
    assert_eq!(st.campaign(id).await.unwrap().status, "done");
    // A draft cannot be paused.
    let e = neuer_newsletter(&st).await;
    assert!(st.pause_campaign(e).await.is_err());
}

#[tokio::test]
async fn anhalten_gleichzeitig_mit_versandbeginn_haelt_wirklich_an() {
    // Sending sets „freigegeben“ to „im Versand“ while pausing is running.
    // Pausing must then not silently go nowhere and still report success.
    let st = frisch().await;
    kontakte(&st, 2).await;
    let id = neuer_newsletter(&st).await;
    st.approve_campaign(id, t0()).await.unwrap();
    let mut tx = st.pool().begin().await.unwrap();
    sqlx::query("SELECT id FROM campaigns WHERE id = ? FOR UPDATE")
        .bind(id)
        .execute(&mut *tx)
        .await
        .unwrap();
    let st2 = st.clone();
    let anhalten = tokio::spawn(async move { st2.pause_campaign(id).await });
    // Only go on once the pause really waits for the lock held here.
    // InnoDB refreshes this view only if nobody has read it for 100 ms, so poll more slowly than that.
    let mut waiting = 0;
    for _ in 0..100 {
        waiting = sqlx::query_scalar::<_, i64>(
            "SELECT COUNT(*) FROM information_schema.innodb_trx t \
             JOIN information_schema.processlist p ON p.id = t.trx_mysql_thread_id \
             WHERE p.db = DATABASE() AND t.trx_state = 'LOCK WAIT'",
        )
        .fetch_one(st.pool())
        .await
        .unwrap();
        if waiting > 0 {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(150)).await;
    }
    assert!(waiting > 0, "pause never waited for the lock");
    sqlx::query("UPDATE campaigns SET status = 'sending' WHERE id = ?")
        .bind(id)
        .execute(&mut *tx)
        .await
        .unwrap();
    tx.commit().await.unwrap();
    let ergebnis = anhalten.await.unwrap();
    let status = st.campaign(id).await.unwrap().status;
    assert!(
        ergebnis.is_ok() && status == "paused",
        "Anhalten meldet {ergebnis:?}, Zustand ist {status}"
    );
}

#[tokio::test]
async fn abgebrochener_versand_wird_nicht_wiederholt() {
    let st = frisch().await;
    kontakte(&st, 2).await;
    let id = neuer_newsletter(&st).await;
    st.approve_campaign(id, t0()).await.unwrap();
    // This is what it looks like when the program crashes after locking but before the result.
    sqlx::query(
        "UPDATE deliveries d JOIN contacts c ON c.id = d.contact_id SET d.status = 'sending', d.locked_at = ?, \
         d.attempts = 1 WHERE c.email = 'k0@example.test'",
    )
    .bind(t0().naive_utc())
    .execute(st.pool())
    .await
    .unwrap();
    let m = MemMailer::default();
    let s = settings();
    versand::run_once(&st, &m, &s, t0()).await.unwrap();
    assert_eq!(m.an(), vec!["k1@example.test"]);
    assert_eq!(
        st.campaign(id).await.unwrap().status,
        "sending",
        "noch nicht erledigt"
    );
    // After the deadline the delivery counts as failed (delivery unclear), without a second mail.
    versand::run_once(&st, &m, &s, t0() + Duration::minutes(11))
        .await
        .unwrap();
    assert_eq!(m.an(), vec!["k1@example.test"]);
    let r = st.report(id).await.unwrap();
    assert_eq!(r.failed.len(), 1);
    assert_eq!(r.failed[0].email, "k0@example.test");
    assert!(r.failed[0].error.contains("unterbrochen"), "{:?}", r.failed);
    assert_eq!(st.campaign(id).await.unwrap().status, "done");
}

#[tokio::test]
async fn zwei_gleichzeitige_durchlaeufe_senden_nicht_doppelt() {
    let st = frisch().await;
    let mut k = kontakte(&st, 12).await;
    k.sort();
    let id = neuer_newsletter(&st).await;
    st.approve_campaign(id, t0()).await.unwrap();
    let m = Arc::new(MemMailer::default());
    let s = settings();
    let (a, b) = tokio::join!(
        versand::run_once(&st, m.as_ref(), &s, t0()),
        versand::run_once(&st, m.as_ref(), &s, t0())
    );
    assert_eq!(a.unwrap() + b.unwrap(), 12);
    assert_eq!(m.an(), k);
}

#[tokio::test]
async fn test_mail_with_one_recipient_uses_the_singular() {
    let st = frisch().await;
    kontakte(&st, 1).await;
    let id = neuer_newsletter(&st).await;
    let m = MemMailer::default();
    versand::send_test(
        versand::CodeEntry::Chat,
        &st,
        &m,
        &settings(),
        id,
        "pruefer@example.test",
    )
    .await
    .unwrap();
    let body = m.sent.lock().unwrap()[0].body.clone();
    assert!(body.contains("an 1 angemeldeten Empfänger."), "{body}");
}

#[tokio::test]
async fn test_mail_nur_an_eine_adresse_ohne_statusaenderung() {
    let st = frisch().await;
    kontakte(&st, 2).await;
    let id = neuer_newsletter(&st).await;
    let m = MemMailer::default();
    versand::send_test(
        versand::CodeEntry::Chat,
        &st,
        &m,
        &settings(),
        id,
        "pruefer@example.test",
    )
    .await
    .unwrap();
    assert_eq!(m.an(), vec!["pruefer@example.test"]);
    let mail = m.sent.lock().unwrap()[0].clone();
    assert!(mail.subject.contains("Neuigkeiten"));
    assert!(mail.body.contains("hier sind die Neuigkeiten"));
    assert_eq!(st.campaign(id).await.unwrap().status, "draft");
    assert!(status_der_sendungen(&st, id).await.is_empty());
    assert!(
        versand::send_test(
            versand::CodeEntry::Chat,
            &st,
            &m,
            &settings(),
            id,
            "keine adresse"
        )
        .await
        .is_err()
    );
}

#[tokio::test]
async fn test_mail_fehlschlag_sagt_was_passiert_ist_und_was_zu_tun_ist() {
    let st = frisch().await;
    let id = neuer_newsletter(&st).await;
    let m = MemMailer::default();
    *m.antwort.lock().unwrap() = Some(|_| Err(SendError::Temporary("Connection refused".into())));
    let e = versand::send_test(
        versand::CodeEntry::Chat,
        &st,
        &m,
        &settings(),
        id,
        "pruefer@example.test",
    )
    .await
    .unwrap_err();
    for teil in [
        "Test-Mail ist nicht rausgegangen",
        "Connection refused",
        "nichts an Empfänger",
        "erneut versuchen",
    ] {
        assert!(e.contains(teil), "{teil} fehlt: {e}");
    }
}

#[tokio::test]
async fn failed_test_mail_leaves_the_tested_state_as_it_was() {
    let st = frisch().await;
    kontakte(&st, 1).await;
    let id = neuer_newsletter(&st).await;
    let m = MemMailer::default();
    let s = settings();
    let send = || {
        versand::send_test(
            versand::CodeEntry::Chat,
            &st,
            &m,
            &s,
            id,
            "pruefer@example.test",
        )
    };
    let fail =
        || *m.antwort.lock().unwrap() = Some(|_| Err(SendError::Temporary("refused.".into())));
    // Nothing went out: the draft does not count as tested.
    fail();
    let e = send().await.unwrap_err();
    assert!(!e.contains(".."), "{e}");
    let e = st
        .approve_tested_campaign(id, "000000", t0(), None)
        .await
        .unwrap_err()
        .to_string();
    assert!(e.contains("noch nicht als Test-Mail verschickt"), "{e}");
    // The code of a mail that did arrive stays valid when a later attempt fails.
    *m.antwort.lock().unwrap() = None;
    send().await.unwrap();
    let code = code_aus(&m.sent.lock().unwrap().last().unwrap().body);
    fail();
    send().await.unwrap_err();
    assert_eq!(
        st.approve_tested_campaign(id, &code, t0(), None)
            .await
            .unwrap(),
        1
    );
}

#[tokio::test]
async fn bereinigte_bekommen_nie_einen_newsletter() {
    let st = frisch().await;
    kontakte(&st, 2).await;
    kontakt(&st, "bereinigt@example.test", "cleaned").await;
    kontakt(&st, "spaeter-bereinigt@example.test", "subscribed").await;
    let id = neuer_newsletter(&st).await;
    assert_eq!(st.approve_campaign(id, t0()).await.unwrap(), 3);
    sqlx::query(
        "UPDATE contacts SET status = 'cleaned' WHERE email = 'spaeter-bereinigt@example.test'",
    )
    .execute(st.pool())
    .await
    .unwrap();
    let m = MemMailer::default();
    versand::run_once(&st, &m, &settings(), t0()).await.unwrap();
    assert_eq!(m.an(), vec!["k0@example.test", "k1@example.test"]);
    let r = st.report(id).await.unwrap();
    assert_eq!((r.total, r.sent, r.skipped, r.pending), (3, 2, 1, 0));
}

#[tokio::test]
async fn freigabe_ohne_angemeldete_wird_abgelehnt_und_bleibt_entwurf() {
    let st = frisch().await;
    kontakt(&st, "weg@example.test", "unsubscribed").await;
    kontakt(&st, "wartend@example.test", "pending").await;
    let id = neuer_newsletter(&st).await;
    let e = st.approve_campaign(id, t0()).await.unwrap_err().to_string();
    assert!(e.contains("keine angemeldeten Kontakte"), "{e}");
    let m = MemMailer::default();
    versand::run_once(&st, &m, &settings(), t0()).await.unwrap();
    assert_eq!(st.campaign(id).await.unwrap().status, "draft");
    assert!(status_der_sendungen(&st, id).await.is_empty());
    // As soon as there are subscribers, releasing the same draft works.
    kontakte(&st, 1).await;
    assert_eq!(st.approve_campaign(id, t0()).await.unwrap(), 1);
}

/// Release code from the text of a test mail.
fn code_aus(text: &str) -> String {
    let i = text.find("Code: ").expect("no code in the test mail") + "Code: ".len();
    text[i..].chars().take_while(char::is_ascii_digit).collect()
}

#[tokio::test]
async fn test_mail_traegt_code_empfaengerzahl_und_keinen_toten_abmeldelink() {
    let st = frisch().await;
    kontakte(&st, 2).await;
    kontakt(&st, "weg@example.test", "unsubscribed").await;
    let id = neuer_newsletter(&st).await;
    let m = MemMailer::default();
    let s = settings();
    let (_, empfaenger) = versand::send_test(
        versand::CodeEntry::Chat,
        &st,
        &m,
        &s,
        id,
        "pruefer@example.test",
    )
    .await
    .unwrap();
    assert_eq!(empfaenger, 2);
    let mail = m.sent.lock().unwrap()[0].clone();
    let code = code_aus(&mail.body);
    assert_eq!(code.len(), 6, "{}", mail.body);
    assert!(
        mail.body.contains("an 2 angemeldete Empfänger"),
        "{}",
        mail.body
    );
    assert!(!mail.body.contains("token=test"), "{}", mail.body);
    assert!(
        mail.body.contains("nur im echten Newsletter"),
        "{}",
        mail.body
    );
    let e = st
        .approve_tested_campaign(id, "000000", t0(), None)
        .await
        .unwrap_err()
        .to_string();
    assert!(e.contains("Der Code passt nicht"), "{e}");
    assert_eq!(
        st.approve_tested_campaign(id, &code, t0(), None)
            .await
            .unwrap(),
        2
    );
}

#[tokio::test]
async fn rueckmeldung_nach_dem_versand_genau_einmal() {
    let st = frisch().await;
    kontakte(&st, 2).await;
    let id = neuer_newsletter(&st).await;
    st.approve_campaign(id, t0()).await.unwrap();
    let m = MemMailer::default();
    sqlx::query("UPDATE mandanten SET rueckmeldung_an = 'bericht@example.test' WHERE id = 1")
        .execute(st.pool())
        .await
        .unwrap();
    let s = settings();
    versand::run_once(&st, &m, &s, t0()).await.unwrap();
    versand::run_once(&st, &m, &s, t0()).await.unwrap();
    let berichte: Vec<Mail> = m
        .sent
        .lock()
        .unwrap()
        .iter()
        .filter(|x| x.to == "bericht@example.test")
        .cloned()
        .collect();
    assert_eq!(berichte.len(), 1, "{berichte:?}");
    assert!(
        berichte[0].subject.contains("Neuigkeiten"),
        "{}",
        berichte[0].subject
    );
    assert!(berichte[0].body.contains("2 von 2"), "{}", berichte[0].body);
    assert!(berichte[0].headers.is_empty());
}

#[tokio::test]
async fn rueckmeldung_nennt_gruende_in_einfacher_sprache_ohne_servercodes() {
    let st = frisch().await;
    let id = neuer_newsletter(&st).await;
    let c = st.campaign(id).await.unwrap();
    let roh = [
        (
            "unbekannt@example.test",
            "SMTP: permanent error (550): 5.1.1 <unbekannt@example.test>: Recipient address rejected: User unknown in virtual mailbox table",
            "Postfach gibt es nicht",
        ),
        (
            "voll@example.test",
            "SMTP: permanent error (552): 5.2.2 Mailbox full",
            "Postfach ist voll",
        ),
        (
            "spaeter@example.test",
            "SMTP: transient error (451): 4.7.1 Try again later",
            "mehrmals abgelehnt",
        ),
        (
            "aus@example.test",
            "SMTP: Connection error: Connection refused (os error 61)",
            "Mailserver für den Versand",
        ),
        (
            "tippfehler@example.test",
            "Empfänger ungültig: invalid email address",
            "falsch geschrieben",
        ),
        (
            "kaputt@example.test",
            "Mail bauen: missing header",
            "Newsletter-System",
        ),
        (
            "umbruch@example.test",
            "Empfänger ungültig: Zeilenumbruch in der Adresse",
            "falsch geschrieben",
        ),
        (
            "antwort@example.test",
            "SMTP: response error: incomplete response",
            "unverständlich",
        ),
        (
            "intern@example.test",
            "SMTP: internal client error: no recipient",
            "Newsletter-System",
        ),
        (
            "spam@example.test",
            "SMTP: permanent error (554): 5.7.1 Message rejected as spam",
            "abgelehnt",
        ),
        (
            "unklar@example.test",
            "Versand unterbrochen (Programm beendet); Zustellung unklar, nicht erneut gesendet",
            "unterbrochen",
        ),
    ];
    let r = versand::Report {
        total: 13,
        sent: 2,
        failed: roh
            .iter()
            .map(|(e, f, _)| versand::FailedDelivery {
                contact_id: 1,
                email: e.to_string(),
                error: f.to_string(),
                group: versand::FailureGroup::Unclear,
            })
            .collect(),
        ..versand::Report::default()
    };
    let mail = versand::report_mail(
        "Beispielpraxis",
        "#0054a3",
        "https://newsletter.example.test",
        "bericht@example.test",
        &c,
        &r,
    );
    for (e, _, grund) in roh {
        let zeile = mail
            .body
            .lines()
            .find(|z| z.contains(e))
            .unwrap_or_else(|| panic!("{e} fehlt:\n{}", mail.body));
        assert!(zeile.contains(grund), "{zeile}");
        // A failure of the mail server or the system is not the recipient's fault.
        if [
            "Mailserver für den Versand",
            "Newsletter-System",
            "unverständlich",
        ]
        .contains(&grund)
        {
            assert!(zeile.contains("nicht an der Adresse"), "{zeile}");
        }
        // Only a real connection failure is called „nicht erreichbar“.
        if grund != "Mailserver für den Versand" {
            assert!(
                !zeile.contains("Mailserver für den Versand war nicht erreichbar"),
                "{zeile}"
            );
        }
    }
    for roh in [
        "SMTP",
        "550",
        "552",
        "451",
        "5.1.1",
        "error",
        "Recipient",
        "rejected",
        "refused",
        "invalid",
        "missing",
        "Connection",
    ] {
        assert!(!mail.body.contains(roh), "„{roh}“ in:\n{}", mail.body);
    }
    // The same information as the assistant's: enter in the administration or sign up on the website.
    assert_eq!(
        mail.body.matches("Anmeldung auf der Website").count(),
        1,
        "{}",
        mail.body
    );
}

#[tokio::test]
async fn freigabe_code_nach_fuenf_fehlversuchen_ungueltig() {
    let st = frisch().await;
    kontakte(&st, 1).await;
    let id = neuer_newsletter(&st).await;
    let m = MemMailer::default();
    let s = settings();
    versand::send_test(
        versand::CodeEntry::Chat,
        &st,
        &m,
        &s,
        id,
        "pruefer@example.test",
    )
    .await
    .unwrap();
    let code = code_aus(&m.sent.lock().unwrap()[0].body);
    let falsch = if code == "000000" { "111111" } else { "000000" };
    for noch in (1..=4).rev() {
        let e = st
            .approve_tested_campaign(id, falsch, t0(), None)
            .await
            .unwrap_err()
            .to_string();
        assert!(
            e.contains("passt nicht") && e.contains(&format!("Noch {noch} ")),
            "{e}"
        );
    }
    let e = st
        .approve_tested_campaign(id, falsch, t0(), None)
        .await
        .unwrap_err()
        .to_string();
    assert!(e.contains("neue Test-Mail"), "{e}");
    // Now even the right code is no longer valid.
    let e = st
        .approve_tested_campaign(id, &code, t0(), None)
        .await
        .unwrap_err()
        .to_string();
    assert!(e.contains("neue Test-Mail"), "{e}");
    assert_eq!(st.campaign(id).await.unwrap().status, "draft");
    // A new test mail brings a new code with fresh attempts.
    versand::send_test(
        versand::CodeEntry::Chat,
        &st,
        &m,
        &s,
        id,
        "pruefer@example.test",
    )
    .await
    .unwrap();
    let neu = code_aus(&m.sent.lock().unwrap()[1].body);
    assert_eq!(
        st.approve_tested_campaign(id, &neu, t0(), None)
            .await
            .unwrap(),
        1
    );
}

#[test]
fn hinweis_zu_adressen_nur_wenn_er_passt() {
    let f = |e: &str| versand::FailedDelivery {
        contact_id: 1,
        email: "x@example.test".into(),
        error: e.into(),
        group: versand::FailureGroup::Dead,
    };
    for roh in [
        "SMTP: permanent error (550): 5.1.1 User unknown",
        "SMTP: permanent error (550): 5.1.2 domain not found",
        "Empfänger ungültig: invalid email address",
    ] {
        assert!(
            versand::hinweis_adressen(&[f(roh)])
                // The administration can add a recipient, the hint must not say otherwise.
                .is_some_and(
                    |h| h.contains("„Empfänger hinzufügen“") && !h.contains("nicht von Hand")
                ),
            "{roh}"
        );
    }
    for roh in [
        "SMTP: permanent error (552): 5.2.2 Mailbox full",
        "SMTP: transient error (451): 4.7.1 Try again later",
        "Versand unterbrochen (Programm beendet); Zustellung unklar, nicht erneut gesendet",
        "SMTP: permanent error (554): 5.7.1 Message rejected as spam",
        "SMTP: Connection error: Connection refused (os error 61)",
        "Mail bauen: missing header",
    ] {
        assert!(versand::hinweis_adressen(&[f(roh)]).is_none(), "{roh}");
    }
    // Refused while handing over: that was the own outgoing server, not the recipient's. A bounce (no „SMTP:“) is the
    // answer of the recipient's server.
    for roh in [
        "SMTP: transient error (451): 4.7.1 Try again later",
        "SMTP: permanent error (554): 5.7.1 Message rejected as spam",
    ] {
        let g = versand::grund_einfach(roh);
        assert!(g.starts_with("Der Mailserver für den Versand"), "{g}");
        assert!(
            !g.contains("Empfänger") && !g.contains("weitere Versuche"),
            "{g}"
        );
        assert!(g.contains("technische Betreuung"), "{g}");
    }
    let g = versand::grund_einfach("permanent error (550): 5.7.1 Message rejected as spam");
    assert!(g.starts_with("Der Mailserver des Empfängers"), "{g}");
}

/// The sender created along with a mail server (card CE415332).
async fn sender_on(st: &Store, server: u64) -> u64 {
    st.senders()
        .await
        .unwrap()
        .into_iter()
        .find(|s| s.mail_server_id == server)
        .expect("sender")
        .id
}

#[tokio::test]
async fn two_mail_servers_the_assigned_one_is_used() {
    let st = frisch().await;
    let standard = standard_id(&st).await;
    let zweiter = mailserver(&st, "Verein", "verein@example.test", false).await;
    kontakte(&st, 2).await;
    // Without assignment: the default; the release records it.
    let a = neuer_newsletter(&st).await;
    assert_eq!(st.campaign(a).await.unwrap().mailserver_id, Some(standard));
    st.approve_campaign(a, t0()).await.unwrap();
    // Assigned: the second one, also for drafts created afterwards.
    st.assign_sender(1, Some(sender_on(&st, zweiter).await))
        .await
        .unwrap();
    let b = neuer_newsletter(&st).await;
    assert_eq!(st.campaign(b).await.unwrap().mailserver_id, Some(zweiter));
    st.approve_campaign(b, t0()).await.unwrap();
    let m = MemMailer::default();
    assert_eq!(
        versand::run_once(&st, &m, &settings(), t0()).await.unwrap(),
        4
    );
    let mut ueber = m.ueber.lock().unwrap().clone();
    ueber.sort();
    let mut erwartet = vec![
        (standard, "newsletter@example.test".to_string()),
        (standard, "newsletter@example.test".to_string()),
        (zweiter, "verein@example.test".to_string()),
        (zweiter, "verein@example.test".to_string()),
    ];
    erwartet.sort();
    assert_eq!(ueber, erwartet, "the approved send keeps its server");
    // Unknown mail server.
    assert!(st.assign_sender(1, Some(999_999)).await.is_err());
}

#[tokio::test]
async fn grenzen_gelten_je_mailserver() {
    let st = frisch().await;
    let standard = standard_id(&st).await;
    let zweiter = mailserver(&st, "Verein", "verein@example.test", false).await;
    grenzen(&st, standard, 1, 0, 0).await;
    grenzen(&st, zweiter, 2, 0, 0).await;
    kontakte(&st, 3).await;
    let a = neuer_newsletter(&st).await;
    st.approve_campaign(a, t0()).await.unwrap();
    st.assign_sender(1, Some(sender_on(&st, zweiter).await))
        .await
        .unwrap();
    let b = neuer_newsletter(&st).await;
    st.approve_campaign(b, t0()).await.unwrap();
    let m = MemMailer::default();
    // One minute: 1 through the default, 2 through the second – neither slows the other.
    assert_eq!(
        versand::run_once(&st, &m, &settings(), t0()).await.unwrap(),
        3
    );
    let mut ids: Vec<u64> = m.ueber.lock().unwrap().iter().map(|(id, _)| *id).collect();
    ids.sort();
    let mut erwartet = vec![standard, zweiter, zweiter];
    erwartet.sort();
    assert_eq!(ids, erwartet);
    let z = st.send_counts_je_mailserver(t0()).await.unwrap();
    assert_eq!(z[&standard].minute, 1);
    assert_eq!(z[&zweiter].minute, 2);
}

/// A send waiting for the operator (blocked target) or the administrator (password) uses no
/// attempts and never fails for good; after the permission it continues by itself.
#[tokio::test]
async fn wartender_versand_bleibt_stehen_und_laeuft_nach_der_freigabe_weiter() {
    let st = frisch().await;
    kontakt(&st, "a@example.test", "subscribed").await;
    kontakt(&st, "b@example.test", "subscribed").await;
    let id = neuer_newsletter(&st).await;
    st.approve_campaign(id, t0()).await.unwrap();
    let m = MemMailer::default();
    *m.antwort.lock().unwrap() = Some(|_| {
        Err(SendError::Wartet(
            "Wartet: Der Mailserver liegt im privaten Netz.".into(),
        ))
    });
    let mut s = settings();
    s.max_attempts = 4;
    // Far longer than the 36 minutes after which four attempts would be used up.
    let mut t = t0();
    for _ in 0..40 {
        assert_eq!(versand::run_once(&st, &m, &s, t).await.unwrap(), 0);
        t += Duration::minutes(5);
    }
    assert_eq!(
        status_der_sendungen(&st, id).await,
        vec!["pending", "pending"]
    );
    let versuche: Vec<u32> =
        sqlx::query_scalar("SELECT attempts FROM deliveries WHERE campaign_id = ?")
            .bind(id)
            .fetch_all(st.pool())
            .await
            .unwrap();
    assert_eq!(versuche, vec![0, 0], "Warten verbraucht keine Versuche");
    let r = st.report(id).await.unwrap();
    assert!(r.failed.is_empty());
    assert_eq!(r.pending, 2);
    assert!(r.wartet.as_deref().unwrap_or("").contains("privaten Netz"));
    assert_ne!(st.campaign(id).await.unwrap().status, "done");
    // Permission: the mailer lets through again, the same send runs to the end.
    *m.antwort.lock().unwrap() = None;
    assert_eq!(versand::run_once(&st, &m, &s, t).await.unwrap(), 2);
    assert_eq!(m.an(), vec!["a@example.test", "b@example.test"]);
    assert_eq!(st.campaign(id).await.unwrap().status, "done");
    assert!(st.report(id).await.unwrap().wartet.is_none());
}

/// A draft's test mail waits for nothing: with a blocked target or a missing password the message states
/// the reason and the way, but promises no send that „continues by itself“.
#[tokio::test]
async fn test_mail_bei_wartegrund_verspricht_kein_weiterlaufen() {
    let st = frisch().await;
    let id = neuer_newsletter(&st).await;
    let m = MemMailer::default();
    *m.antwort.lock().unwrap() = Some(|_| {
        Err(SendError::Wartet(
            "Der Mailserver „Prüfung“ liegt im eigenen oder in einem privaten Netz. Der Betreiber muss ihn unter „Server“ freigeben.".into(),
        ))
    });
    let e = versand::send_test(
        versand::CodeEntry::Chat,
        &st,
        &m,
        &settings(),
        id,
        "pruefer@example.test",
    )
    .await
    .unwrap_err();
    for teil in [
        "Test-Mail ist nicht rausgegangen",
        "privaten Netz",
        "„Server“",
        "nichts an Empfänger",
        "Test-Mail erneut senden",
    ] {
        assert!(e.contains(teil), "{teil} fehlt: {e}");
    }
    for nicht in ["Versand wartet", "von selbst", "In ein paar Minuten"] {
        assert!(!e.contains(nicht), "{nicht} darf nicht stehen: {e}");
    }
}

/// After the permission all waiting deliveries of a newsletter go out within a few seconds, not only the
/// one that ran into the block (the others were only postponed by the waiting pause).
#[tokio::test]
async fn freigabe_weckt_alle_wartenden_sendungen() {
    let st = frisch().await;
    kontakte(&st, 3).await;
    let id = neuer_newsletter(&st).await;
    st.approve_campaign(id, t0()).await.unwrap();
    let m = MemMailer::default();
    *m.antwort.lock().unwrap() = Some(|_| {
        Err(SendError::Wartet(
            "Der Mailserver liegt im privaten Netz.".into(),
        ))
    });
    assert_eq!(
        versand::run_once(&st, &m, &settings(), t0()).await.unwrap(),
        0
    );
    // All three carry the reason, none is due before the waiting pause has passed.
    let gruende: Vec<Option<String>> =
        sqlx::query_scalar("SELECT last_error FROM deliveries WHERE campaign_id = ?")
            .bind(id)
            .fetch_all(st.pool())
            .await
            .unwrap();
    assert!(
        gruende
            .iter()
            .all(|g| g.as_deref().is_some_and(|g| g.starts_with("Wartet: "))),
        "{gruende:?}"
    );
    *m.antwort.lock().unwrap() = None;
    let jetzt = t0() + Duration::seconds(10);
    assert_eq!(
        versand::run_once(&st, &m, &settings(), jetzt)
            .await
            .unwrap(),
        0,
        "zu früh"
    );
    assert_eq!(st.wartende_aller_wecken(jetzt).await.unwrap(), 3);
    assert_eq!(
        versand::run_once(&st, &m, &settings(), jetzt + Duration::seconds(4))
            .await
            .unwrap(),
        3
    );
    assert_eq!(st.campaign(id).await.unwrap().status, "done");
}

/// After the wake-up the report no longer says „Wartet“, even while deliveries are still open: the note
/// on the open deliveries is cleared on wake-up, not only with the last mail.
#[tokio::test]
async fn wecken_nimmt_den_wartet_vermerk_von_allen_offenen_sendungen() {
    let st = frisch().await;
    kontakte(&st, 5).await;
    let id = neuer_newsletter(&st).await;
    st.approve_campaign(id, t0()).await.unwrap();
    let m = MemMailer::default();
    *m.antwort.lock().unwrap() = Some(|_| {
        Err(SendError::Wartet(
            "Der Mailserver liegt im privaten Netz.".into(),
        ))
    });
    versand::run_once(&st, &m, &settings(), t0()).await.unwrap();
    let r = st.report(id).await.unwrap();
    assert!(r.wartet.is_some(), "es wartet: {r:?}");
    assert_eq!(r.pending, 5);

    // Permission: all five are still open, but nothing waits any more.
    let jetzt = t0() + Duration::seconds(10);
    assert_eq!(st.wartende_aller_wecken(jetzt).await.unwrap(), 5);
    let r = st.report(id).await.unwrap();
    assert_eq!(r.pending, 5);
    assert_eq!(r.wartet, None, "Vermerk bleibt stehen: {r:?}");

    // The same for one's own customer (entering the password, switching the mail server).
    *m.antwort.lock().unwrap() = Some(|_| Err(SendError::Wartet("Das Passwort fehlt.".into())));
    versand::run_once(&st, &m, &settings(), jetzt + Duration::seconds(4))
        .await
        .unwrap();
    assert!(st.report(id).await.unwrap().wartet.is_some());
    let spaeter = jetzt + Duration::seconds(20);
    assert_eq!(st.wartende_wecken(spaeter).await.unwrap(), 5);
    assert_eq!(st.report(id).await.unwrap().wartet, None);

    // After the wake-up the send runs to the end; waiting again sets the note again.
    *m.antwort.lock().unwrap() = None;
    assert_eq!(
        versand::run_once(&st, &m, &settings(), spaeter + Duration::seconds(4))
            .await
            .unwrap(),
        5
    );
    assert_eq!(st.campaign(id).await.unwrap().status, "done");
}

/// Neither a server that stays silent nor waking waiting deliveries moves a planned send (card 5DF8E4E1).
#[tokio::test]
async fn scheduled_send_is_not_pulled_forward_and_stays_planned_after_resume() {
    let st = frisch().await;
    kontakte(&st, 2).await;
    let planned = st
        .create_campaign("Geplant", "Text", None, t0())
        .await
        .unwrap();
    let at = t0() + Duration::minutes(5);
    let code = st
        .mark_tested(&st.campaign(planned).await.unwrap())
        .await
        .unwrap();
    st.approve_tested_campaign(planned, &code, t0(), Some(at))
        .await
        .unwrap();
    let now_one = st
        .create_campaign("Jetzt", "Text", None, t0())
        .await
        .unwrap();
    st.approve_campaign(now_one, t0()).await.unwrap();

    let mailer = MemMailer::default();
    *mailer.antwort.lock().unwrap() = Some(|_| Err(SendError::NoAnswer("silent".into())));
    versand::run_once(&st, &mailer, &settings(), t0())
        .await
        .unwrap();
    st.wartende_wecken(t0()).await.unwrap();
    st.wartende_aller_wecken(t0()).await.unwrap();
    let due: Vec<(chrono::NaiveDateTime, Option<String>)> =
        sqlx::query_as("SELECT next_attempt_at, last_error FROM deliveries WHERE campaign_id = ?")
            .bind(planned)
            .fetch_all(st.pool())
            .await
            .unwrap();
    assert_eq!(due.len(), 2);
    for (next, error) in due {
        assert_eq!(next, at.naive_utc());
        assert_eq!(error, None);
    }

    st.pause_campaign(planned).await.unwrap();
    st.resume_campaign(planned, None).await.unwrap();
    assert_eq!(st.campaign(planned).await.unwrap().status, "approved");
}

#[tokio::test]
async fn too_late_names_only_what_is_still_possible() {
    let st = frisch().await;
    kontakte(&st, 2).await;
    let id = st
        .create_campaign("Geplant", "Text", None, t0())
        .await
        .unwrap();
    let at = t0() + Duration::minutes(5);
    let code = st
        .mark_tested(&st.campaign(id).await.unwrap())
        .await
        .unwrap();
    st.approve_tested_campaign(id, &code, t0(), Some(at))
        .await
        .unwrap();

    // Due, still unsent: the rest can be paused.
    let error = st.cancel_send(id, at).await.unwrap_err().to_string();
    assert!(error.contains("Mit „Anhalten“"), "{error}");

    // Paused: there is nothing to pause any more.
    st.pause_campaign(id).await.unwrap();
    let error = st.cancel_send(id, at).await.unwrap_err().to_string();
    assert!(error.contains("angehalten"), "{error}");
    assert!(!error.contains("Anhalten"), "{error}");
    st.resume_campaign(id, None).await.unwrap();

    versand::run_once(&st, &MemMailer::default(), &settings(), at)
        .await
        .unwrap();
    assert_eq!(st.campaign(id).await.unwrap().status, "done");
    for error in [
        st.cancel_send(id, at).await.unwrap_err().to_string(),
        st.reschedule_send(id, None, at)
            .await
            .unwrap_err()
            .to_string(),
    ] {
        assert!(error.contains("schon abgeschlossen"), "{error}");
        assert!(!error.contains("Anhalten"), "{error}");
    }
}
