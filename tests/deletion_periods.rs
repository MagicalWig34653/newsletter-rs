//! Deletion periods (card 934BA115) against a real MariaDB: off until switched on, then only who is due goes, with
//! every trace. All data is made up.

use chrono::{DateTime, Duration, TimeZone, Utc};
use newsletter::retention::{self, By, Changed, Due};
use newsletter::store::{Store, testdb};

fn now() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 12, 4, 10, 0, 0).unwrap()
}

fn staff() -> By<'static> {
    By {
        user: None,
        name: "Clara Chef",
        channel: "verwaltung",
    }
}

fn text(t: DateTime<Utc>) -> String {
    t.format("%Y-%m-%d %H:%M:%S%.3f").to_string()
}

/// A person with one subscription. `expires`: the confirmation link; `left`: when they unsubscribed.
async fn person(
    st: &Store,
    email: &str,
    status: &str,
    confirmed: bool,
    expires: Option<DateTime<Utc>>,
    left: Option<DateTime<Utc>>,
) -> u64 {
    let confirmed = confirmed.then_some("2020-05-01 08:00:00");
    let id = sqlx::query(
        "INSERT INTO contacts (mandant_id, email, status, source, signup_at, confirmed_at, confirm_expires_at, \
         unsubscribed_at, unsubscribe_token, created_at) VALUES (?, ?, ?, 'website', '2020-05-01', ?, ?, ?, UUID(), '2020-05-01')",
    )
    .bind(st.mandant())
    .bind(email)
    .bind(status)
    .bind(confirmed)
    .bind(expires.map(text))
    .bind(left.map(text))
    .execute(st.pool())
    .await
    .unwrap()
    .last_insert_id();
    sqlx::query(
        "INSERT INTO abos (contact_id, newsletter_id, status, source, signup_at, confirmed_at, confirm_expires_at, \
         unsubscribed_at, unsubscribe_token) SELECT c.id, n.id, IF(c.status = 'cleaned', 'unsubscribed', c.status), \
         c.source, c.signup_at, c.confirmed_at, c.confirm_expires_at, c.unsubscribed_at, UUID() \
         FROM contacts c JOIN newsletters n ON n.mandant_id = c.mandant_id AND n.standard = 1 WHERE c.id = ?",
    )
    .bind(id)
    .execute(st.pool())
    .await
    .unwrap();
    id
}

async fn left_in_list(st: &Store) -> Vec<String> {
    sqlx::query_scalar("SELECT email FROM contacts WHERE mandant_id = ? ORDER BY email")
        .bind(st.mandant())
        .fetch_all(st.pool())
        .await
        .unwrap()
}

/// Who is due, who is not, and the borders between them.
async fn fill(st: &Store) {
    let days = |n: i64| Some(now() - Duration::days(n));
    // Never confirmed: the link expired a while ago, recently, not yet.
    person(st, "due.old@example.test", "pending", false, days(40), None).await;
    person(
        st,
        "due.today@example.test",
        "pending",
        false,
        days(30),
        None,
    )
    .await;
    person(
        st,
        "keep.recent@example.test",
        "pending",
        false,
        days(20),
        None,
    )
    .await;
    person(
        st,
        "keep.open@example.test",
        "pending",
        false,
        days(-3),
        None,
    )
    .await;
    // A confirmation for a tag is one, too.
    let tagged = person(
        st,
        "keep.tagged@example.test",
        "pending",
        false,
        days(40),
        None,
    )
    .await;
    let tag =
        sqlx::query("INSERT INTO tags (mandant_id, kennung, name) VALUES (?, 'kurs', 'Kurs')")
            .bind(st.mandant())
            .execute(st.pool())
            .await
            .unwrap()
            .last_insert_id();
    let entry = "INSERT INTO tag_anmeldungen (mandant_id, tag_id, tag_name, contact_id, email, offen, token, \
                 einwilligung_version, quelle, signup_at, expires_at, confirmed_at) \
                 VALUES (?, ?, 'Kurs', ?, ?, ?, ?, 'v1', 'formular', '2020-05-01', '2020-05-08', ?)";
    // Left the newsletter long ago and asked for a tag lately.
    let left = Some(now() - Duration::days(3000));
    let course = person(
        st,
        "keep.course@example.test",
        "unsubscribed",
        true,
        None,
        left,
    )
    .await;
    for (contact, email, confirmed) in [
        (Some(course), "keep.course@example.test", Some("2026-05-02")),
        (Some(tagged), "keep.tagged@example.test", Some("2020-05-02")),
        // Entered for a tag and never confirmed; this address never became a recipient.
        (None, "due.loose@example.test", None),
    ] {
        sqlx::query(entry)
            .bind(st.mandant())
            .bind(tag)
            .bind(contact)
            .bind(email)
            .bind(confirmed.is_none().then_some(1))
            .bind(newsletter::links::new_token())
            .bind(confirmed)
            .execute(st.pool())
            .await
            .unwrap();
    }
    person(
        st,
        "keep.reader@example.test",
        "subscribed",
        true,
        None,
        None,
    )
    .await;
    // Unsubscribed: three years are over when 2022 is over in Germany.
    let new_year = Utc.with_ymd_and_hms(2022, 12, 31, 23, 0, 0).unwrap();
    let last = Some(new_year - Duration::milliseconds(1));
    person(
        st,
        "due.left@example.test",
        "unsubscribed",
        true,
        None,
        last,
    )
    .await;
    person(
        st,
        "keep.left@example.test",
        "unsubscribed",
        true,
        None,
        Some(new_year),
    )
    .await;
    person(
        st,
        "keep.back@example.test",
        "unsubscribed",
        true,
        days(-3),
        last,
    )
    .await;
    person(
        st,
        "keep.unreachable@example.test",
        "cleaned",
        true,
        None,
        last,
    )
    .await;
}

const KEPT: [&str; 9] = [
    "keep.back@example.test",
    "keep.course@example.test",
    "keep.left@example.test",
    "keep.open@example.test",
    "keep.reader@example.test",
    "keep.recent@example.test",
    "keep.tagged@example.test",
    "keep.unreachable@example.test",
    "other@example.test",
];

#[tokio::test]
async fn only_who_is_due_goes_and_only_after_somebody_switched_it_on() {
    let st = testdb::fresh().await.fuer(1);
    fill(&st).await;
    let everybody = left_in_list(&st).await;
    // After an update: nothing is switched on, so nothing goes, however long the program runs.
    assert_eq!(retention::periods(&st).await.unwrap(), None);
    let later = now() + Duration::days(3);
    assert_eq!(retention::run(&st, later).await.unwrap(), Due::default());
    assert_eq!(left_in_list(&st).await, everybody);

    let due = retention::due(&st, 3, now()).await.unwrap();
    assert_eq!(
        due,
        Due {
            unconfirmed: 3,
            unsubscribed: 1
        }
    );
    // A shorter period reaches more people.
    assert_eq!(retention::due(&st, 2, now()).await.unwrap().unsubscribed, 2);
    // Whoever has seen fewer has not agreed to this.
    assert_eq!(
        retention::set(&st, Some(3), 3, staff(), now())
            .await
            .unwrap(),
        Changed::MoreDue(due)
    );
    assert_eq!(retention::periods(&st).await.unwrap(), None);
    assert_eq!(
        retention::set(&st, Some(3), 4, staff(), now())
            .await
            .unwrap(),
        Changed::Done
    );
    let p = retention::periods(&st).await.unwrap().expect("switched on");
    assert_eq!((p.years, p.set_by.as_deref()), (3, Some("Clara Chef")));
    assert_eq!(p.from, (now() + Duration::days(1)).naive_utc());

    // A day to change one's mind.
    let soon = now() + Duration::hours(23);
    assert_eq!(retention::run(&st, soon).await.unwrap(), Due::default());
    assert_eq!(left_in_list(&st).await, everybody);

    // Somebody else's newsletter without periods stays as it is.
    let second = newsletter::customer::create(&st, "Zweitpraxis", None, now())
        .await
        .unwrap();
    let old = Some(now() - Duration::days(400));
    person(
        &st.fuer(second),
        "other@example.test",
        "pending",
        false,
        old,
        None,
    )
    .await;

    let after = now() + Duration::hours(25);
    assert_eq!(retention::run(&st, after).await.unwrap(), due);
    let all: Vec<String> = sqlx::query_scalar("SELECT email FROM contacts ORDER BY email")
        .fetch_all(st.pool())
        .await
        .unwrap();
    assert_eq!(all, KEPT);
    assert_eq!(retention::run(&st, after).await.unwrap(), Due::default());
    // Every trace of the deleted ones is gone, the log keeps the numbers.
    let loose: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM tag_anmeldungen WHERE email LIKE 'due%'")
            .fetch_one(st.pool())
            .await
            .unwrap();
    assert_eq!(loose, 0);
    let log: Vec<String> =
        sqlx::query_scalar("SELECT details FROM audit_log WHERE action = 'contact.delete_due'")
            .fetch_all(st.pool())
            .await
            .unwrap();
    assert_eq!(
        log,
        ["Nach Ablauf der Frist gelöscht: 3 nie bestätigt, 1 abgemeldet"]
    );
    let blocked: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM blocked_addresses")
        .fetch_one(st.pool())
        .await
        .unwrap();
    assert_eq!(blocked, 0, "who was deleted by period may sign up again");
}

#[tokio::test]
async fn switching_off_stops_it_and_a_change_waits_again() {
    let st = testdb::fresh().await.fuer(1);
    fill(&st).await;
    let everybody = left_in_list(&st).await;
    for years in [0, 11] {
        assert!(
            retention::set(&st, Some(years), 99, staff(), now())
                .await
                .is_err(),
            "{years}"
        );
    }
    retention::set(&st, Some(3), 4, staff(), now())
        .await
        .unwrap();
    // A shorter period the day after: again a day.
    let next = now() + Duration::hours(23);
    retention::set(&st, Some(2), 5, staff(), next)
        .await
        .unwrap();
    let after = now() + Duration::hours(25);
    assert_eq!(retention::run(&st, after).await.unwrap(), Due::default());
    retention::set(&st, None, 0, staff(), after).await.unwrap();
    assert_eq!(retention::periods(&st).await.unwrap(), None);
    let much_later = now() + Duration::days(30);
    assert_eq!(
        retention::run(&st, much_later).await.unwrap(),
        Due::default()
    );
    assert_eq!(left_in_list(&st).await, everybody);
}

/// A new address that was never confirmed goes like one; the person and their address stay.
#[tokio::test]
async fn an_unconfirmed_new_address_goes_and_the_person_stays() {
    let st = testdb::fresh().await.fuer(1);
    let id = person(
        &st,
        "keep.reader@example.test",
        "subscribed",
        true,
        None,
        None,
    )
    .await;
    sqlx::query("UPDATE contacts SET request_email = 'new@example.test', confirm_token = ?, confirm_expires_at = ? WHERE id = ?")
        .bind(newsletter::links::new_token())
        .bind(text(now() - Duration::days(35)))
        .bind(id)
        .execute(st.pool())
        .await
        .unwrap();
    let due = retention::due(&st, 3, now()).await.unwrap();
    assert_eq!(due.unconfirmed, 1);
    retention::set(&st, Some(3), 1, staff(), now())
        .await
        .unwrap();
    retention::run(&st, now() + Duration::days(2))
        .await
        .unwrap();
    let row: (String, Option<String>, Option<String>) =
        sqlx::query_as("SELECT email, request_email, confirm_token FROM contacts WHERE id = ?")
            .bind(id)
            .fetch_one(st.pool())
            .await
            .unwrap();
    assert_eq!(row, ("keep.reader@example.test".into(), None, None));
}

/// What the confirmation mail says about an address nobody confirms is true: only where the periods run, and only to
/// somebody who really goes.
#[tokio::test]
async fn the_confirmation_mail_names_the_period_only_when_it_applies() {
    let st = testdb::fresh().await.fuer(1);
    let soon = Some(now() + Duration::days(7));
    for (email, status, confirmed) in [
        ("new@example.test", "pending", false),
        ("back@example.test", "unsubscribed", true),
        ("reader@example.test", "subscribed", true),
    ] {
        let left = (status == "unsubscribed").then(|| now() - Duration::days(90));
        person(&st, email, status, confirmed, soon, left).await;
    }
    let customer = st.customer().await.unwrap();
    let list = st.newsletter_liste().await.unwrap();
    let body = async |email: &str| {
        let link = "https://n.example.test/confirm?token=t";
        newsletter::signup_mails::newsletter_confirm(
            &st,
            &customer,
            &list[0],
            "Beispielpraxis",
            email,
            link,
        )
        .await
        .body
    };
    let sentence = "Ihre Adresse wird spätestens 30 Tage nach Ablauf des Links gelöscht.";
    let off = body("new@example.test").await;
    assert!(!off.contains("gelöscht"), "{off}");
    retention::set(&st, Some(3), 0, staff(), now())
        .await
        .unwrap();
    let on = body("new@example.test").await;
    assert!(
        on.contains(&format!("Dann tun Sie einfach nichts. {sentence}")),
        "{on}"
    );
    for stays in ["back@example.test", "reader@example.test"] {
        let b = body(stays).await;
        assert!(!b.contains("gelöscht"), "{stays}: {b}");
    }
    retention::set(&st, None, 0, staff(), now()).await.unwrap();
    assert_eq!(body("new@example.test").await, off);
}
