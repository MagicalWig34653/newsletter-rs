//! Deleting recipients (card 0DF14C52) against a real MariaDB: every personal trace goes, reports keep anonymous
//! numbers, and a blocked address cannot come back by signup, import or preregistration. All data is made up.

use chrono::Utc;
use chrono_tz::Tz;
use newsletter::import::{self, Art, Optionen, TagRights};
use newsletter::permissions::Scope;
use newsletter::removal::{self, ContactDeletion, ContactRef, DeleteContacts};
use newsletter::store::{SignupInput, Store, testdb};

async fn run(st: &Store, sql: &'static str, ids: &[u64]) -> u64 {
    let mut q = sqlx::query(sql);
    for id in ids {
        q = q.bind(id);
    }
    q.execute(st.pool()).await.unwrap().last_insert_id()
}

async fn standard_newsletter(st: &Store) -> u64 {
    sqlx::query_scalar("SELECT id FROM newsletters WHERE mandant_id = 1 AND standard = 1")
        .fetch_one(st.pool())
        .await
        .unwrap()
}

fn input(email: &str) -> SignupInput {
    SignupInput {
        email: email.into(),
        source: "website".into(),
        consent_version: "v1".into(),
        ip: "198.51.100.7".into(),
        now: Utc::now(),
    }
}

/// Signs up over the public way; the contact id.
async fn signed_up(st: &Store, email: &str) -> u64 {
    st.signup(&input(email))
        .await
        .unwrap()
        .expect("confirmation token");
    st.contact_by_email(email).await.unwrap().id
}

async fn delete(
    st: &Store,
    ids: &[u64],
    scope: &Scope,
    block: bool,
    confirm: bool,
) -> ContactDeletion {
    removal::delete_contacts(
        st,
        DeleteContacts {
            ids,
            scope,
            block,
            confirm,
            actor: (None, "web"),
            now: Utc::now(),
        },
    )
    .await
    .unwrap()
}

/// Every place the database still knows this person: rows that point at the id, and any text column that contains
/// the address (in any case).
async fn traces(st: &Store, id: u64, email: &str) -> Vec<String> {
    let columns: Vec<(String, String, String)> = sqlx::query_as(
        "SELECT CONVERT(TABLE_NAME USING utf8mb4), CONVERT(COLUMN_NAME USING utf8mb4), CONVERT(DATA_TYPE USING utf8mb4) \
         FROM information_schema.COLUMNS WHERE TABLE_SCHEMA = DATABASE() AND TABLE_NAME <> '_sqlx_migrations'",
    )
    .fetch_all(st.pool())
    .await
    .unwrap();
    let mut found = vec![];
    for (table, column, kind) in columns {
        let text = matches!(
            kind.as_str(),
            "varchar" | "char" | "text" | "mediumtext" | "longtext" | "tinytext"
        );
        let sql = if column == "contact_id" {
            format!("SELECT COUNT(*) FROM `{table}` WHERE `{column}` = ?")
        } else if text {
            format!(
                "SELECT COUNT(*) FROM `{table}` WHERE LOWER(CONVERT(`{column}` USING utf8mb4)) LIKE CONCAT('%', ?, '%')"
            )
        } else {
            continue;
        };
        let q = sqlx::query_scalar::<_, i64>(sqlx::AssertSqlSafe(sql));
        let q = if column == "contact_id" {
            q.bind(id.to_string())
        } else {
            q.bind(email.to_lowercase())
        };
        let n = q.fetch_one(st.pool()).await.unwrap();
        if n > 0 {
            found.push(format!("{table}.{column}: {n}"));
        }
    }
    found
}

/// A recipient with everything the system keeps about a person: subscription, tag, open preregistration, address
/// change, a delivery with an error that names the address, and entries in the audit log.
async fn full_recipient(st: &Store, email: &str, campaign: u64, tag: u64) -> u64 {
    let id = signed_up(st, email).await;
    run(
        st,
        "INSERT INTO contact_tags (contact_id, tag_id, seit, herkunft) VALUES (?, ?, NOW(3), 'verwaltung')",
        &[id, tag],
    )
    .await;
    sqlx::query(
        "INSERT INTO email_changes (contact_id, at, old_email, new_email) VALUES (?, NOW(3), ?, ?)",
    )
    .bind(id)
    .bind(format!("old-{email}"))
    .bind(email)
    .execute(st.pool())
    .await
    .unwrap();
    // An entry of the address before it was a contact (no cascade reaches it).
    sqlx::query(
        "INSERT INTO contact_entries (mandant_id, contact_id, email_norm, way, entered_at) \
         VALUES (1, NULL, ?, 'form', NOW(3))",
    )
    .bind(email.to_lowercase())
    .execute(st.pool())
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO tag_anmeldungen (mandant_id, tag_id, tag_name, email, offen, token, einwilligung_version, \
         quelle, signup_at, expires_at) VALUES (1, ?, 'Konzerte', ?, 1, ?, 'v1', 'formular', NOW(3), NOW(3))",
    )
    .bind(tag)
    .bind(email.to_uppercase())
    .bind(newsletter::links::new_token())
    .execute(st.pool())
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO deliveries (campaign_id, contact_id, status, next_attempt_at, last_error, sent_at, bounced_at, \
         bounce_detail, tracking_id) VALUES (?, ?, 'failed', NOW(3), ?, NOW(3), NOW(3), ?, MD5(?))",
    )
    .bind(campaign)
    .bind(id)
    .bind(format!("550 mailbox {email} unknown"))
    .bind(format!("smtp; 550 5.1.1 <{email}> unknown"))
    .bind(email)
    .execute(st.pool())
    .await
    .unwrap();
    // An entry of the address the person had before.
    sqlx::query(
        "INSERT INTO contact_entries (mandant_id, contact_id, email_norm, way, entered_at) \
         VALUES (1, NULL, LOWER(?), 'form', NOW(3))",
    )
    .bind(format!("old-{email}"))
    .execute(st.pool())
    .await
    .unwrap();
    // The way entries were written before: the address at the end of the details.
    for (action, details) in [
        ("kontakt.abmelden", String::new()),
        (
            "kontakt.tag_ohne_bestaetigung",
            format!("ohne Bestätigung zugeordnet: Tag „Konzerte“, {email}"),
        ),
        (
            "kontakt.wieder_anmelden_bestaetigung",
            format!("Bestätigungs-Mail angefordert: Newsletter „Post“, old-{email}"),
        ),
    ] {
        newsletter::benutzer::protokollieren(
            st.pool(),
            1,
            None,
            "web",
            action,
            ("contact", Some(id)),
            &details,
            Utc::now(),
        )
        .await
        .unwrap();
    }
    id
}

#[tokio::test]
async fn deleting_a_recipient_leaves_no_personal_trace_and_reports_keep_their_numbers() {
    let st = testdb::fresh().await;
    let standard = standard_newsletter(&st).await;
    let campaign = run(
        &st,
        "INSERT INTO campaigns (mandant_id, newsletter_id, subject, body_text, status) \
         VALUES (1, ?, 'Herbst', 'Hallo', 'done')",
        &[standard],
    )
    .await;
    let tag = run(
        &st,
        "INSERT INTO tags (mandant_id, kennung, name) VALUES (1, 'konzerte', 'Konzerte')",
        &[],
    )
    .await;
    let gone = full_recipient(&st, "Anna.Gone@example.test", campaign, tag).await;
    let kept = full_recipient(&st, "bert.kept@example.test", campaign, tag).await;
    assert!(!traces(&st, gone, "anna.gone@example.test").await.is_empty());

    // Without confirmation nothing changes; the answer names who would go.
    let d = delete(&st, &[gone], &Scope::All, false, false).await;
    assert_eq!(
        d.deleted,
        vec![ContactRef {
            id: gone,
            email: "Anna.Gone@example.test".into()
        }]
    );
    assert!(st.contact_by_email("Anna.Gone@example.test").await.is_ok());

    let d = delete(&st, &[gone, gone, 999_999], &Scope::All, false, true).await;
    assert_eq!(d.deleted.len(), 1, "{d:?}");
    assert_eq!(d.missing, 1, "{d:?}");
    assert_eq!(d.blocked, 0);
    assert_eq!(
        traces(&st, gone, "anna.gone@example.test").await,
        Vec::<String>::new()
    );
    // The other recipient keeps everything.
    assert!(
        traces(&st, kept, "bert.kept@example.test").await.len() >= 5,
        "{:?}",
        traces(&st, kept, "bert.kept@example.test").await
    );
    // The report still counts two deliveries, one of them without a person.
    let rows: Vec<(Option<u64>, Option<String>)> = sqlx::query_as(
        "SELECT contact_id, last_error FROM deliveries WHERE campaign_id = ? ORDER BY contact_id IS NULL",
    )
    .bind(campaign)
    .fetch_all(st.pool())
    .await
    .unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].0, Some(kept));
    assert_eq!(rows[1], (None, None));
    // The audit log says how many, never who; older entries lose their link to the person.
    let (details, object): (String, Option<u64>) =
        sqlx::query_as("SELECT details, object_id FROM audit_log WHERE action = 'contact.delete'")
            .fetch_one(st.pool())
            .await
            .unwrap();
    assert_eq!(details, "1 Empfänger gelöscht");
    assert_eq!(object, None);
    let linked: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM audit_log WHERE object_type = 'contact' AND object_id = ?",
    )
    .bind(gone)
    .fetch_one(st.pool())
    .await
    .unwrap();
    assert_eq!(linked, 0);
    // What was done stays readable, and no late bounce finds the mail again.
    let details: Vec<String> = sqlx::query_scalar(
        "SELECT details FROM audit_log WHERE object_id IS NULL AND action LIKE 'kontakt.%' AND details <> '' ORDER BY id",
    )
    .fetch_all(st.pool())
    .await
    .unwrap();
    assert_eq!(
        details,
        [
            "ohne Bestätigung zugeordnet: Tag „Konzerte“, (gelöschte Adresse)",
            "Bestätigungs-Mail angefordert: Newsletter „Post“, (gelöschte Adresse)"
        ]
    );
    let marked: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM deliveries WHERE contact_id IS NULL AND (tracking_id IS NOT NULL OR bounce_detail IS NOT NULL)",
    )
    .fetch_one(st.pool())
    .await
    .unwrap();
    assert_eq!(marked, 0);
}

/// An address the person gave up may belong to somebody else by now: their rows stay.
#[tokio::test]
async fn deleting_keeps_the_rows_of_whoever_has_the_former_address_now() {
    let st = testdb::fresh().await;
    let gone = signed_up(&st, "new@example.test").await;
    let other = signed_up(&st, "shared@example.test").await;
    sqlx::query(
        "INSERT INTO email_changes (contact_id, at, old_email, new_email) \
         VALUES (?, NOW(3), 'shared@example.test', 'new@example.test')",
    )
    .bind(gone)
    .execute(st.pool())
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO contact_entries (mandant_id, contact_id, email_norm, way, entered_at) \
         VALUES (1, NULL, 'shared@example.test', 'form', NOW(3))",
    )
    .execute(st.pool())
    .await
    .unwrap();
    let before = traces(&st, other, "shared@example.test").await.len();
    let d = delete(&st, &[gone], &Scope::All, false, true).await;
    assert_eq!(d.deleted.len(), 1);
    let kept: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM contact_entries WHERE email_norm = 'shared@example.test' AND contact_id IS NULL",
    )
    .fetch_one(st.pool())
    .await
    .unwrap();
    assert_eq!(kept, 1);
    // Only the change noted for the deleted person is gone.
    assert_eq!(
        traces(&st, other, "shared@example.test").await.len(),
        before - 1
    );
}

/// Setting a tag and signing up again say in the log what happened, never to which address.
#[tokio::test]
async fn the_log_never_names_the_address_of_a_recipient() {
    use newsletter::assignments::{Actor, Confirmation, Target};
    let st = testdb::fresh().await;
    let (token, _) = st
        .signup(&input("erna@example.test"))
        .await
        .unwrap()
        .unwrap();
    let id = st.confirm(&token, Utc::now(), "").await.unwrap().id;
    let tag = run(
        &st,
        "INSERT INTO tags (mandant_id, kennung, name) VALUES (1, 'kurs', 'Kurs, Teil 2')",
        &[],
    )
    .await;
    let actor = || Actor {
        user: None,
        channel: "verwaltung",
    };
    st.assign(
        Target::Tag(tag),
        Confirmation::None,
        &[id],
        actor(),
        false,
        Utc::now(),
    )
    .await
    .unwrap();
    st.abmelden_im_umfang(id, &Scope::All, Utc::now())
        .await
        .unwrap();
    let later = Utc::now() + chrono::Duration::hours(1);
    let o = st
        .resubscribe(
            Confirmation::Email,
            &[id],
            &Scope::All,
            actor(),
            false,
            later,
        )
        .await
        .unwrap();
    assert_eq!(o.queued, 1, "{o:?}");
    let details: Vec<String> = sqlx::query_scalar(
        "SELECT details FROM audit_log WHERE object_type = 'contact' ORDER BY id",
    )
    .fetch_all(st.pool())
    .await
    .unwrap();
    assert_eq!(
        details[0],
        "ohne Bestätigung zugeordnet: Tag „Kurs, Teil 2“"
    );
    assert!(details.len() >= 2);
    assert!(details.iter().all(|d| !d.contains('@')), "{details:?}");
}

#[tokio::test]
async fn a_blocked_address_comes_back_neither_by_signup_nor_import_nor_preregistration() {
    let st = testdb::fresh().await;
    let id = signed_up(&st, "carla@example.test").await;
    let free = signed_up(&st, "dirk@example.test").await;

    let d = delete(&st, &[id], &Scope::All, true, true).await;
    assert_eq!(d.blocked, 1);
    delete(&st, &[free], &Scope::All, false, true).await;
    let hashes: Vec<String> = sqlx::query_scalar("SELECT address_hash FROM blocked_addresses")
        .fetch_all(st.pool())
        .await
        .unwrap();
    assert_eq!(hashes.len(), 1);
    assert_eq!(hashes[0].len(), 64);
    assert_eq!(
        traces(&st, id, "carla@example.test").await,
        Vec::<String>::new()
    );
    let mut c = st.pool().acquire().await.unwrap();
    assert!(
        removal::is_blocked(&mut c, 1, " CARLA@example.test")
            .await
            .unwrap()
    );
    assert!(
        !removal::is_blocked(&mut c, 2, "carla@example.test")
            .await
            .unwrap()
    );
    drop(c);

    // Signup: no mail, no entry, and the answer is the same as for anyone else.
    assert!(
        st.signup(&input("Carla@Example.test"))
            .await
            .unwrap()
            .is_none()
    );
    assert!(st.contact_by_email("carla@example.test").await.is_err());
    // Without the block the address may sign up again.
    assert!(
        st.signup(&input("dirk@example.test"))
            .await
            .unwrap()
            .is_some()
    );

    // Import: skipped with a reason.
    let file = import::lesen(
        Art::Angemeldet,
        "subscribed.csv",
        b"Email Address,OPTIN_TIME,CONFIRM_TIME\ncarla@example.test,2026-01-02 10:00:00,2026-01-02 10:05:00\n\
          erik@example.test,2026-01-02 10:00:00,2026-01-02 10:05:00\n",
        Tz::UTC,
    )
    .unwrap();
    let options = Optionen {
        einwilligung_version: "import".into(),
        ohne_bestaetigung_ueberspringen: false,
        ausfuehren: true,
        umfang: Scope::All,
        ziel: None,
        tags: TagRights::ALL,
    };
    let report = import::importieren(&st, vec![file], &options, Utc::now())
        .await
        .unwrap();
    assert!(st.contact_by_email("carla@example.test").await.is_err());
    assert!(st.contact_by_email("erik@example.test").await.is_ok());
    assert!(
        report
            .uebersprungen
            .iter()
            .any(|h| h.grund.contains("gesperrt")),
        "{:?}",
        report.uebersprungen
    );

    // Preregistration for a tag without confirmation mail: nothing happens.
    let tag_id = st
        .tag_anlegen(
            &newsletter::tags::TagEingabe {
                name: "Konzerte".into(),
            },
            None,
        )
        .await
        .unwrap();
    let tag = st.tag(tag_id).await.unwrap();
    let r = st
        .public_entry(
            &tag,
            &newsletter::tags::Vormerkung {
                email: "carla@example.test".into(),
                version: "v1".into(),
                text: None,
                quelle: "formular".into(),
                ip: "198.51.100.8".into(),
                now: Utc::now(),
            },
        )
        .await
        .unwrap();
    assert!(matches!(r, newsletter::tags::Entry::Nothing));
    assert!(st.contact_by_email("carla@example.test").await.is_err());
    let pending: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM tag_anmeldungen")
        .fetch_one(st.pool())
        .await
        .unwrap();
    assert_eq!(pending, 0);

    // Lifting the block is a deliberate step; after it the address may sign up again.
    assert!(
        removal::unblock(&st, "carla@example.test", (None, "web"), Utc::now())
            .await
            .unwrap()
    );
    assert!(
        st.signup(&input("carla@example.test"))
            .await
            .unwrap()
            .is_some()
    );
}

#[tokio::test]
async fn a_recipient_of_a_newsletter_without_the_right_stays() {
    let st = testdb::fresh().await;
    let standard = standard_newsletter(&st).await;
    let second = run(
        &st,
        "INSERT INTO newsletters (mandant_id, kennung, name) VALUES (1, 'second', 'Second')",
        &[],
    )
    .await;
    let both = signed_up(&st, "both@example.test").await;
    run(
        &st,
        "INSERT INTO abos (contact_id, newsletter_id, status) VALUES (?, ?, 'subscribed')",
        &[both, second],
    )
    .await;
    let only = signed_up(&st, "only@example.test").await;
    let mine = Scope::Only([standard].into());

    let d = delete(&st, &[both, only], &mine, false, true).await;
    assert_eq!(
        d.deleted.iter().map(|c| c.id).collect::<Vec<_>>(),
        vec![only]
    );
    assert_eq!(
        d.other_newsletters.iter().map(|c| c.id).collect::<Vec<_>>(),
        vec![both]
    );
    assert!(st.contact_by_email("both@example.test").await.is_ok());

    // Another customer's recipient is out of reach.
    let d = delete(&st.fuer(2), &[both], &Scope::All, false, true).await;
    assert_eq!(d.missing, 1);
    assert!(st.contact_by_email("both@example.test").await.is_ok());

    // A mail on its way to the mail server: the recipient stays until it is out.
    let campaign = run(
        &st,
        "INSERT INTO campaigns (mandant_id, newsletter_id, subject, body_text, status) \
         VALUES (1, ?, 'Jetzt', 'Hallo', 'sending')",
        &[standard],
    )
    .await;
    run(
        &st,
        "INSERT INTO deliveries (campaign_id, contact_id, status, next_attempt_at, locked_at) \
         VALUES (?, ?, 'sending', NOW(3), NOW(3))",
        &[campaign, both],
    )
    .await;
    let d = delete(&st, &[both], &Scope::All, false, true).await;
    assert_eq!(
        d.in_flight.iter().map(|c| c.id).collect::<Vec<_>>(),
        vec![both]
    );
    assert!(st.contact_by_email("both@example.test").await.is_ok());
}

#[tokio::test]
async fn pending_deliveries_of_a_deleted_recipient_go_with_them() {
    let st = testdb::fresh().await;
    let standard = standard_newsletter(&st).await;
    let id = signed_up(&st, "pending@example.test").await;
    let campaign = run(
        &st,
        "INSERT INTO campaigns (mandant_id, newsletter_id, subject, body_text, status) \
         VALUES (1, ?, 'Bald', 'Hallo', 'paused')",
        &[standard],
    )
    .await;
    run(
        &st,
        "INSERT INTO deliveries (campaign_id, contact_id, status, next_attempt_at) VALUES (?, ?, 'pending', NOW(3))",
        &[campaign, id],
    )
    .await;
    delete(&st, &[id], &Scope::All, false, true).await;
    let left: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM deliveries WHERE campaign_id = ?")
        .bind(campaign)
        .fetch_one(st.pool())
        .await
        .unwrap();
    assert_eq!(left, 0, "a mail that never left is no report number");
}

#[tokio::test]
async fn an_address_change_is_not_confirmed_when_the_new_address_was_blocked_meanwhile() {
    let st = testdb::fresh().await;
    let token = st
        .signup(&input("emil@example.test"))
        .await
        .unwrap()
        .expect("confirmation token")
        .0;
    let id = st
        .confirm_abo(
            &token,
            Utc::now(),
            "198.51.100.7",
            newsletter::abos::ConfirmedBy::Button,
        )
        .await
        .unwrap()
        .0
        .id;
    // A member asks for a new address; before the link is clicked, that address is deleted elsewhere and blocked.
    let change = st
        .adresse_aendern(id, "frida@example.test", Utc::now())
        .await
        .unwrap()
        .expect("confirmation token for the new address");
    let other = signed_up(&st, "frida@example.test").await;
    assert_eq!(
        delete(&st, &[other], &Scope::All, true, true).await.blocked,
        1
    );
    // The link no longer brings the blocked address in.
    assert!(
        st.confirm_abo(
            &change,
            Utc::now(),
            "198.51.100.7",
            newsletter::abos::ConfirmedBy::Button
        )
        .await
        .is_err()
    );
    assert_eq!(
        st.contact_by_email("emil@example.test").await.unwrap().id,
        id
    );
    assert!(st.contact_by_email("frida@example.test").await.is_err());
}

/// A confirmed recipient of this customer with an open change to `new`; the id and the token of the link.
async fn open_change(st: &Store, old: &str, new: &str) -> (u64, String) {
    let id = signed_up(st, old).await;
    for sql in [
        "UPDATE contacts SET status = 'subscribed', confirm_token = NULL WHERE id = ?",
        "UPDATE abos SET status = 'subscribed', confirm_token = NULL WHERE contact_id = ?",
    ] {
        run(st, sql, &[id]).await;
    }
    let token = st
        .adresse_aendern(id, new, Utc::now())
        .await
        .unwrap()
        .expect("confirmation token for the new address");
    (id, token)
}

/// Two customers; the public confirmation link works on a store without a chosen customer.
async fn two_customers() -> (Store, Store) {
    let st = testdb::fresh().await;
    for sql in [
        "INSERT INTO mandanten (id, name, kennung) VALUES (2, 'Beispielverein', 'verein')",
        "INSERT INTO newsletters (mandant_id, kennung, name, standard) VALUES (2, 'verein', 'Beispielverein', 1)",
    ] {
        run(&st, sql, &[]).await;
    }
    let second = st.fuer(2);
    (st, second)
}

async fn confirm_link(st: &Store, token: &str) -> Result<u64, newsletter::store::StoreError> {
    let by = newsletter::abos::ConfirmedBy::Button;
    st.confirm_abo(token, Utc::now(), "198.51.100.7", by)
        .await
        .map(|(c, _)| c.id)
}

#[tokio::test]
async fn an_address_change_at_the_second_customer_respects_its_own_block() {
    let (st, second) = two_customers().await;
    let (id, token) = open_change(&second, "emil@example.test", "frida@example.test").await;
    let other = signed_up(&second, "frida@example.test").await;
    let d = delete(&second, &[other], &Scope::All, true, true).await;
    assert_eq!(d.blocked, 1);

    let r = confirm_link(&st, &token).await;
    assert!(
        matches!(r, Err(newsletter::store::StoreError::NotFound)),
        "{r:?}"
    );
    let kept = second.contact_by_email("emil@example.test").await.unwrap();
    assert_eq!(kept.id, id);
    assert!(second.contact_by_email("frida@example.test").await.is_err());
}

#[tokio::test]
async fn an_address_change_at_the_second_customer_ignores_the_block_of_the_first() {
    let (st, second) = two_customers().await;
    let other = signed_up(&st, "frida@example.test").await;
    let d = delete(&st, &[other], &Scope::All, true, true).await;
    assert_eq!(d.blocked, 1);
    let (id, token) = open_change(&second, "emil@example.test", "frida@example.test").await;

    assert_eq!(confirm_link(&st, &token).await.unwrap(), id);
    let changed = second.contact_by_email("frida@example.test").await.unwrap();
    assert_eq!(changed.id, id);
    // The block of the first customer stays in force there.
    let mut c = st.pool().acquire().await.unwrap();
    assert!(
        removal::is_blocked(&mut c, 1, "frida@example.test")
            .await
            .unwrap()
    );
    assert!(st.contact_by_email("frida@example.test").await.is_err());
}
