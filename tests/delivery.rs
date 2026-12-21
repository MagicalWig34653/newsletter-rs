//! Page "Zustellung", package 1 (card FBE7AD78): every delivery counts exactly once, each reason is told apart by
//! status code and diagnosis, "spam" only where the mail server says it, and nothing claims "delivered" that only
//! the outgoing mail server accepted. Real MariaDB (TEST_DATABASE_URL), no mail leaves the process.

use newsletter::delivery::{Group, Reason, classify};
use newsletter::store::{Store, testdb};

/// What the sending program stores in `deliveries.last_error` for a refusal by the outgoing server.
fn permanent(code: u16, status: &str, text: &str) -> String {
    format!("SMTP: permanent error ({code}): {status} {text}")
}

#[test]
fn each_reason_is_told_apart_by_status_and_diagnosis() {
    let table: &[(String, Reason)] = &[
        (
            permanent(550, "5.1.1", "User unknown"),
            Reason::MailboxMissing,
        ),
        (
            permanent(
                550,
                "5.1.1",
                "<a@example.test>: Recipient address rejected: no such user",
            ),
            Reason::MailboxMissing,
        ),
        ("550 Postfach unbekannt".into(), Reason::MailboxMissing),
        (
            permanent(550, "5.1.2", "Host or domain name not found"),
            Reason::DomainUnknown,
        ),
        (
            permanent(550, "5.4.4", "Unable to route"),
            Reason::DomainUnknown,
        ),
        (
            permanent(550, "", "domain not found"),
            Reason::DomainUnknown,
        ),
        (permanent(552, "5.2.2", "Mailbox full"), Reason::MailboxFull),
        (
            permanent(552, "", "Mailbox over quota"),
            Reason::MailboxFull,
        ),
        (
            permanent(554, "5.7.1", "Message rejected as spam"),
            Reason::Spam,
        ),
        (
            permanent(550, "5.7.1", "Blocked: unsolicited bulk mail"),
            Reason::Spam,
        ),
        (
            "SMTP: transient error (451): 4.7.1 Try again later".into(),
            Reason::Temporary,
        ),
        (
            "SMTP: transient error (452): 4.2.0 Greylisted".into(),
            Reason::Temporary,
        ),
        (
            permanent(554, "5.7.1", "Service unavailable"),
            Reason::Unrecognized,
        ),
        (
            permanent(550, "5.7.26", "Authentication required"),
            Reason::Unrecognized,
        ),
        (
            "Empfänger ungültig: invalid email address".into(),
            Reason::AddressMalformed,
        ),
        (
            "Versand unterbrochen (Programm beendet); Zustellung unklar, nicht erneut gesendet"
                .into(),
            Reason::Interrupted,
        ),
        (
            "SMTP: Response error: unexpected end of reply".into(),
            Reason::Unintelligible,
        ),
        (
            "SMTP: Connection error: Connection refused (os error 61)".into(),
            Reason::OutgoingUnreachable,
        ),
        (
            "SMTP: Network error: timed out".into(),
            Reason::OutgoingUnreachable,
        ),
        ("Mail bauen: missing header".into(), Reason::CannotBuild),
        ("SMTP: internal client error".into(), Reason::Internal),
    ];
    for (raw, expected) in table {
        assert_eq!(classify(raw), *expected, "{raw}");
    }
}

/// A bounce mail carries the server's text without the prefix of the sending program; both sources use one mapping.
#[test]
fn a_bare_bounce_text_is_classified_like_the_text_of_the_sending_program() {
    let table = [
        (
            "550 5.1.1 <a@example.test>: user unknown",
            Reason::MailboxMissing,
        ),
        ("5.2.2 mailbox full", Reason::MailboxFull),
        ("550 5.7.1 rejected as spam", Reason::Spam),
        // A status of the 4.x.x class, for example "delivery time expired", is only temporary.
        ("4.4.7 Delivery time expired", Reason::Temporary),
        ("554 5.7.1 Service unavailable", Reason::Unrecognized),
    ];
    for (raw, expected) in table {
        assert_eq!(classify(raw), expected, "{raw}");
    }
}

/// The order: spam named explicitly comes first; "mailbox unavailable" and "recipient address rejected" mean a missing
/// mailbox only with a 5.1.x status, otherwise the reason is not recognised.
#[test]
fn spam_first_and_vague_texts_need_a_status() {
    assert_eq!(
        classify(&permanent(
            550,
            "5.1.1",
            "user unknown, also listed as spam source"
        )),
        Reason::Spam
    );
    assert_eq!(
        classify(&permanent(550, "", "Mailbox unavailable")),
        Reason::Unrecognized
    );
    assert_eq!(
        classify(&permanent(550, "", "Recipient address rejected")),
        Reason::Unrecognized
    );
    assert_eq!(
        classify(&permanent(550, "5.1.1", "Mailbox unavailable")),
        Reason::MailboxMissing
    );
    assert_eq!(
        classify(&permanent(550, "5.1.1", "Recipient address rejected")),
        Reason::MailboxMissing
    );
}

/// "Spam" counts only where the server's own words name it: the word inside an address or a server name is not the
/// server saying the mail is spam (acceptance finding 1).
#[test]
fn spam_in_an_address_or_a_server_name_is_not_the_server_naming_spam() {
    for (status, text) in [
        ("5.1.1", "<spamfrei@example.test>: user unknown"),
        ("5.1.1", "user unknown (antispam-gw3.example.test)"),
        ("5.1.1", "user unknown at junkmail.example.test"),
        ("5.1.1", "<spam.report@example.test> user unknown"),
        ("5.1.1", "unsolicited.example.test says: user unknown"),
    ] {
        let raw = permanent(550, status, text);
        assert_eq!(classify(&raw), Reason::MailboxMissing, "{raw}");
    }
    // A block list is named by its host name; that is not the server calling the mail spam either.
    let raw = permanent(
        554,
        "5.7.1",
        "Client host blocked using zen.spamlist.example.test",
    );
    assert_eq!(classify(&raw), Reason::Unrecognized, "{raw}");
    // The words of the server itself still count, also next to a server name or an address.
    for text in [
        "Message rejected as spam",
        "rejected as spam (antispam-gw3.example.test)",
        "<anna@example.test>: looks like spam.",
        "Unsolicited mail refused",
    ] {
        let raw = permanent(554, "5.7.1", text);
        assert_eq!(classify(&raw), Reason::Spam, "{raw}");
    }
}

/// No reason is guessed: a refusal that names nothing never lands in the spam group, and the sentence for a single
/// address no longer says "for example as unwanted".
#[test]
fn an_unrecognised_refusal_is_never_called_spam() {
    for raw in [
        permanent(554, "5.7.1", "Service unavailable"),
        permanent(550, "", "No."),
        permanent(554, "5.7.0", "Policy violation"),
        permanent(550, "5.7.1", "Blocked by policy"),
    ] {
        let reason = classify(&raw);
        assert_eq!(reason.group(), Group::Unrecognized, "{raw}");
        let text = reason.plain().to_lowercase();
        assert!(
            !text.contains("spam") && !text.contains("unerwünscht"),
            "{text}"
        );
    }
    assert!(Reason::Spam.plain().contains("Spam"));
}

#[test]
fn every_group_has_a_heading_a_key_and_a_next_step() {
    let mut keys = std::collections::BTreeSet::new();
    for g in Group::ALL {
        assert!(!g.heading().is_empty() && !g.todo().is_empty(), "{g:?}");
        assert!(keys.insert(g.key()), "key {} is used twice", g.key());
    }
    // The wording of the concept (docs/konzept/zustellung.md, section 2).
    assert_eq!(Group::MailboxMissing.heading(), "Postfach gibt es nicht");
    assert_eq!(
        Group::Unrecognized.heading(),
        "Abgelehnt, Grund nicht erkannt"
    );
    assert_eq!(Group::OurSide.heading(), "Fehler auf unserer Seite");
    assert!(Group::MailboxFull.todo().starts_with("Nichts."));
    assert!(Group::Temporary.todo().starts_with("Nichts."));
    assert!(
        Group::MailboxMissing
            .todo()
            .contains("auf der Website neu an")
    );
    assert!(Group::Unclear.todo().contains("Nicht noch einmal schicken"));
}

async fn contact(st: &Store, email: &str) -> u64 {
    sqlx::query("INSERT INTO contacts (email, status, source, unsubscribe_token) VALUES (?, 'subscribed', 'test', ?)")
        .bind(email)
        .bind(newsletter::links::new_token())
        .execute(st.pool())
        .await
        .unwrap()
        .last_insert_id()
}

/// A delivery of campaign `campaign` in status `status` with the stored error.
async fn delivery(st: &Store, campaign: u64, email: &str, status: &str, error: Option<&str>) {
    let contact = contact(st, email).await;
    sqlx::query(
        "INSERT INTO deliveries (campaign_id, contact_id, status, attempts, next_attempt_at, last_error, sent_at) \
         VALUES (?, ?, ?, 1, NOW(), ?, IF(? = 'sent', NOW(), NULL))",
    )
    .bind(campaign)
    .bind(contact)
    .bind(status)
    .bind(error)
    .bind(status)
    .execute(st.pool())
    .await
    .unwrap();
}

#[tokio::test]
async fn the_summary_counts_every_delivery_exactly_once_and_groups_by_reason() {
    let st = testdb::fresh().await;
    let id = st
        .create_campaign("Dezember-Brief", "Hallo", None, chrono::Utc::now())
        .await
        .unwrap();
    for i in 0..5 {
        delivery(&st, id, &format!("ok{i}@example.test"), "sent", None).await;
    }
    delivery(
        &st,
        id,
        "anna@example.test",
        "failed",
        Some(&permanent(550, "5.1.1", "User unknown")),
    )
    .await;
    delivery(
        &st,
        id,
        "bernd@example.test",
        "failed",
        Some(&permanent(550, "5.1.2", "domain not found")),
    )
    .await;
    delivery(
        &st,
        id,
        "carla@example.test",
        "failed",
        Some(&permanent(552, "5.2.2", "Mailbox full")),
    )
    .await;
    delivery(
        &st,
        id,
        "dora@example.test",
        "failed",
        Some(&permanent(554, "5.7.1", "Service unavailable")),
    )
    .await;
    delivery(
        &st,
        id,
        "emil@example.test",
        "failed",
        Some("Versand unterbrochen (Programm beendet); Zustellung unklar, nicht erneut gesendet"),
    )
    .await;
    delivery(
        &st,
        id,
        "fritz@example.test",
        "failed",
        Some("SMTP: Connection error: Connection refused"),
    )
    .await;
    delivery(&st, id, "gerda@example.test", "skipped", None).await;
    delivery(&st, id, "hanna@example.test", "pending", None).await;

    let s = st.delivery_summary(id).await.unwrap();
    assert_eq!(s.total, 13);
    assert_eq!(s.handed_over, 5);
    // "Unclear" is its own number: nobody knows whether those mails left.
    assert_eq!(s.unclear, 1);
    assert_eq!(s.not_arrived, 5);
    assert_eq!((s.skipped, s.pending), (1, 1));
    assert_eq!(
        s.handed_over + s.not_arrived + s.unclear + s.skipped + s.pending,
        s.total,
        "each delivery counts exactly once"
    );
    // A group without a hit does not appear; the others in the order of the concept.
    let keys: Vec<&str> = s.groups.iter().map(|g| g.group.key()).collect();
    assert_eq!(
        keys,
        [
            "mailbox_missing",
            "domain_unknown",
            "mailbox_full",
            "unrecognized",
            "our_side",
            "unclear"
        ]
    );
    assert!(
        s.groups
            .iter()
            .all(|g| g.count == g.addresses.len() as u64 && g.more == 0)
    );
    assert_eq!(s.groups[0].addresses, ["anna@example.test"]);
    // Nothing here names spam: no spam group.
    assert!(!keys.contains(&"spam"));
}

#[tokio::test]
async fn a_long_list_of_addresses_is_cut_with_the_rest_counted() {
    let st = testdb::fresh().await;
    let id = st
        .create_campaign("Viele", "Hallo", None, chrono::Utc::now())
        .await
        .unwrap();
    let total = newsletter::delivery::ADDRESSES_PER_GROUP + 7;
    for i in 0..total {
        delivery(
            &st,
            id,
            &format!("weg{i}@example.test"),
            "failed",
            Some(&permanent(550, "5.1.1", "User unknown")),
        )
        .await;
    }
    let s = st.delivery_summary(id).await.unwrap();
    let g = &s.groups[0];
    assert_eq!(g.count, total as u64);
    assert_eq!(g.addresses.len(), newsletter::delivery::ADDRESSES_PER_GROUP);
    assert_eq!(g.more, 7);
}

#[tokio::test]
async fn a_campaign_without_deliveries_has_an_empty_summary() {
    let st = testdb::fresh().await;
    let id = st
        .create_campaign("Neu", "Hallo", None, chrono::Utc::now())
        .await
        .unwrap();
    let s = st.delivery_summary(id).await.unwrap();
    assert_eq!(
        (s.total, s.handed_over, s.not_arrived, s.unclear),
        (0, 0, 0, 0)
    );
    assert!(s.groups.is_empty());
}
