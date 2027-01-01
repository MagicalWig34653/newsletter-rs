//! Domain check for new addresses (card 103686A2) against a fake DNS: no test asks the internet.

#[path = "fake_net/mod.rs"]
#[allow(dead_code)]
mod fake_net;

use newsletter::domain_check::DomainCheck;
use std::time::{Duration, Instant};

async fn check(table: &[(&str, &[&str])]) -> DomainCheck {
    let check = DomainCheck::default();
    check.use_server(fake_net::dns(table).await);
    check
}

async fn refusal(check: &DomainCheck, address: &str) -> Option<String> {
    let normal = newsletter::web::normalize_email(address).expect("address");
    check.refusal(&normal, address).await
}

#[tokio::test]
async fn a_domain_that_does_not_exist_is_refused() {
    let check = check(&[]).await;
    assert_eq!(
        refusal(&check, "mia@gmial.example").await.as_deref(),
        Some("Die Domain gmial.example gibt es nicht. Bitte die Schreibweise prüfen.")
    );
}

#[tokio::test]
async fn null_mx_takes_no_mail() {
    // RFC 7505, even though the domain has a web server.
    let check = check(&[
        ("MX nomail.example", &["0 ."]),
        ("A nomail.example", &["192.0.2.1"]),
    ])
    .await;
    assert_eq!(
        refusal(&check, "mia@nomail.example").await.as_deref(),
        Some("Die Domain nomail.example nimmt keine E-Mails an.")
    );
}

#[tokio::test]
async fn neither_mail_server_nor_address_takes_no_mail() {
    let check = check(&[("TXT bare.example", &["x"])]).await;
    assert_eq!(
        refusal(&check, "mia@bare.example").await.as_deref(),
        Some("Die Domain bare.example nimmt keine E-Mails an.")
    );
}

#[tokio::test]
async fn an_address_record_is_enough() {
    let check = check(&[
        ("A four.example", &["192.0.2.1"]),
        ("AAAA six.example", &["2001:db8::1"]),
    ])
    .await;
    assert_eq!(refusal(&check, "mia@four.example").await, None);
    assert_eq!(refusal(&check, "mia@six.example").await, None);
}

#[tokio::test]
async fn a_mail_server_is_accepted() {
    let check = check(&[("MX praxis.example", &["10 mx.praxis.example"])]).await;
    assert_eq!(refusal(&check, "mia@praxis.example").await, None);
    assert_eq!(refusal(&check, "mia@Praxis.Example").await, None);
}

#[tokio::test]
async fn no_answer_accepts_within_two_seconds() {
    let check = check(&[("SILENT slow.example", &[])]).await;
    let started = Instant::now();
    assert_eq!(refusal(&check, "mia@slow.example").await, None);
    assert!(
        started.elapsed() < Duration::from_millis(2600),
        "{:?}",
        started.elapsed()
    );
}

#[tokio::test]
async fn a_server_failure_accepts() {
    let check = check(&[("FAIL broken.example", &[])]).await;
    assert_eq!(refusal(&check, "mia@broken.example").await, None);
}

#[tokio::test]
async fn an_umlaut_domain_is_asked_in_ascii_and_shown_as_typed() {
    let check = check(&[("MX xn--mller-kva.example", &["10 mx.example"])]).await;
    assert_eq!(refusal(&check, "mia@müller.example").await, None);
    assert_eq!(
        refusal(&check, "mia@mülller.example").await.as_deref(),
        Some("Die Domain mülller.example gibt es nicht. Bitte die Schreibweise prüfen.")
    );
}

#[tokio::test]
async fn reserved_test_names_are_never_asked_about() {
    let check = check(&[]).await;
    assert_eq!(refusal(&check, "mia@example.test").await, None);
}

#[tokio::test]
async fn without_a_start_nothing_is_asked() {
    let check = DomainCheck::default();
    assert_eq!(refusal(&check, "mia@gmial.example").await, None);
}
