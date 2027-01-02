//! Confirmation mails and what became of them (card 82918C5C). Every one goes out with its own random mark, so that
//! a bounce (see [`crate::bounces`]) finds it again, like a refusal of the mail server does. Whether an address counts
//! as undeliverable is derived from these rows: the latest mail to the address that is stored now decides, and a
//! later confirmation lifts it.

use chrono::{DateTime, NaiveDateTime, Utc};

use crate::mailer::{Mail, Mailer, SendError};
use crate::mailserver::Mailserver;
use crate::store::{Store, millis, norm_key};

const MAILBOX_MISSING: &str = "Dieses Postfach gibt es nicht";
const DOMAIN_MISSING: &str = "Diese Domain gibt es nicht";
const REFUSED: &str = "Der Mailserver des Empfängers hat die Mail abgelehnt";

/// SQL condition on `contacts c`: the latest confirmation mail to the address failed for good and nobody has
/// confirmed since. Subscribers are judged by their newsletters instead: they keep receiving them.
macro_rules! undeliverable_sql {
    () => {
        "(c.status <> 'subscribed' AND EXISTS (SELECT 1 FROM confirmation_mails m WHERE m.contact_id = c.id \
         AND m.email_norm = c.email_norm AND m.failed_at IS NOT NULL \
         AND m.failed_at >= COALESCE(c.confirmed_at, m.failed_at) AND NOT EXISTS (SELECT 1 FROM confirmation_mails n \
         WHERE n.contact_id = m.contact_id AND n.email_norm = m.email_norm AND n.sent_at > m.sent_at \
         AND n.failed_at IS NULL)))"
    };
}
pub(crate) use undeliverable_sql;

/// Why a confirmation mail did not arrive for good, from a bounce or the answer of the mail server in the wording of
/// the send errors (`permanent error (550): 5.1.1 …`). `None`: not final (delay, full mailbox) or nothing that is
/// said about the address.
pub fn reason(detail: &str) -> Option<&'static str> {
    let r = detail.to_ascii_lowercase();
    let has = |words: &[&str]| words.iter().any(|w| r.contains(w));
    // The status code right after „permanent error (550): “; numbers further on may be IP addresses.
    let code = r
        .split_once("permanent error (")
        .map(|(_, rest)| rest.split_whitespace().nth(1).unwrap_or_default())?;
    if code == "5.2.2"
        || has(&[
            "(552)",
            "mailbox full",
            "quota",
            "insufficient storage",
            // About our own sender, not about the reader.
            "sender address rejected",
        ])
    {
        return None;
    }
    if matches!(code, "5.1.2" | "5.1.10" | "5.4.4")
        || has(&[
            "domain not found",
            "host not found",
            "host or domain name not found",
            "domain does not exist",
            "no mx",
        ])
    {
        Some(DOMAIN_MISSING)
    } else if matches!(code, "5.1.1" | "5.1.0")
        || has(&[
            "user unknown",
            "unknown user",
            "user not found",
            "no such user",
            "does not exist",
            "invalid recipient",
            "postfach unbekannt",
        ])
    {
        Some(MAILBOX_MISSING)
    } else {
        Some(REFUSED)
    }
}

/// A refusal at once only says something about the address if it names it: any other 5xx answer of our own mail
/// server (relaying, policy, spam filter) may hit every address. The answer to the person and what is stored both
/// go by this.
pub(crate) fn refusal(error: &str) -> Option<&'static str> {
    reason(error).filter(|r| names_the_address(r))
}

/// Mailbox or domain is missing: checking the spelling helps.
fn names_the_address(reason: &str) -> bool {
    matches!(reason, MAILBOX_MISSING | DOMAIN_MISSING)
}

/// Sends a confirmation mail for `contact` with a mark of its own and notes a final refusal.
pub(crate) async fn send(
    store: &Store,
    mailer: &dyn Mailer,
    ms: &Mailserver,
    mut mail: Mail,
    contact: u64,
    now: DateTime<Utc>,
) -> Result<(), SendError> {
    let mark = crate::util::hex(&rand::random::<[u8; 16]>());
    // Noted before the hand-over: the bounce may be read before the mail server has answered.
    let noted = sqlx::query(
        "INSERT INTO confirmation_mails (mark, contact_id, mail_server_id, email_norm, sent_at, subject, mail_text) \
         VALUES (?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(&mark)
    .bind(contact)
    .bind(ms.id)
    .bind(norm_key(&mail.to))
    .bind(millis(now))
    .bind(mail.subject.chars().take(500).collect::<String>())
    .bind(without_secrets(&mail.body))
    .execute(store.pool())
    .await;
    match noted {
        Ok(_) => mail
            .headers
            .push((crate::bounces::MARK_HEADER.to_string(), mark.clone())),
        // The mail matters more than finding its bounce again.
        Err(e) => tracing::error!("Note confirmation mail: {e}"),
    }
    let result = mailer.send(ms, mail).await;
    let noted = match &result {
        Ok(()) | Err(SendError::NoAnswer(_) | SendError::Unclear(_)) => return result,
        Err(SendError::Permanent(e)) if refusal(e).is_some() => {
            failed(store, &mark, ms.id, e, now).await
        }
        // Never went out: what was known before stays.
        Err(_) => sqlx::query("DELETE FROM confirmation_mails WHERE mark = ?")
            .bind(&mark)
            .execute(store.pool())
            .await
            .map(|_| ()),
    };
    if let Err(e) = noted {
        tracing::error!("Note confirmation mail: {e}");
    }
    result
}

/// Notes that the mail with this mark did not arrive, if it went out over this mail server and the reason is final.
pub(crate) async fn failed(
    store: &Store,
    mark: &str,
    server: u64,
    detail: &str,
    now: DateTime<Utc>,
) -> Result<(), sqlx::Error> {
    if reason(detail).is_none() {
        return Ok(());
    }
    // nl-frei: Systemlauf: the mark names exactly one mail.
    sqlx::query(
        "UPDATE confirmation_mails SET failed_at = ?, failure_detail = ? \
         WHERE mark = ? AND mail_server_id = ? AND failed_at IS NULL",
    )
    .bind(millis(now))
    .bind(detail.chars().take(500).collect::<String>())
    .bind(mark)
    .bind(server)
    .execute(store.pool())
    .await?;
    Ok(())
}

/// A failed confirmation mail that still says something about the address.
#[derive(Debug, Clone, serde::Serialize)]
pub struct Failure {
    pub reason: &'static str,
    /// Whether the reason names mailbox or domain, so that the spelling may be wrong.
    pub address_named: bool,
    pub at: NaiveDateTime,
}

/// Why the person counts as undeliverable after a confirmation mail, if they do.
pub(crate) async fn of_person(store: &Store, contact: u64) -> Result<Option<Failure>, sqlx::Error> {
    // nl-frei: the caller has passed `kontakt_gate` or the right `kontakte.lesen`
    let email: Option<String> = sqlx::query_scalar(concat!(
        "SELECT c.email FROM contacts c WHERE c.id = ? AND ",
        undeliverable_sql!()
    ))
    .bind(contact)
    .fetch_optional(store.pool())
    .await?;
    match email {
        Some(email) => failure(store, contact, &email).await,
        None => Ok(None),
    }
}

/// The failure of the latest confirmation mail of `contact` to `email`, if that mail failed.
pub(crate) async fn failure(
    store: &Store,
    contact: u64,
    email: &str,
) -> Result<Option<Failure>, sqlx::Error> {
    // nl-frei: the caller has checked the access to the person
    let latest: Option<(Option<NaiveDateTime>, Option<String>)> = sqlx::query_as(
        "SELECT failed_at, failure_detail FROM confirmation_mails WHERE contact_id = ? AND email_norm = ? \
         ORDER BY sent_at DESC, failed_at IS NULL DESC LIMIT 1",
    )
    .bind(contact)
    .bind(norm_key(email))
    .fetch_optional(store.pool())
    .await?;
    Ok(latest.and_then(|(at, detail)| {
        let reason = reason(&detail?)?;
        Some(Failure {
            reason,
            address_named: names_the_address(reason),
            at: at?,
        })
    }))
}

/// A confirmation mail as it went out; the secret of its links is left out.
#[derive(Debug, Clone, serde::Serialize, sqlx::FromRow)]
pub struct SentMail {
    pub at: NaiveDateTime,
    pub subject: String,
    pub text: String,
}

/// The confirmation mails to this person, latest first. Mails from before their text was kept are left out.
pub async fn sent(store: &Store, contact: u64) -> Result<Vec<SentMail>, sqlx::Error> {
    // nl-frei: the caller has passed `kontakt_gate` or the right `kontakte.lesen`
    sqlx::query_as(
        "SELECT sent_at AS at, subject, mail_text AS text FROM confirmation_mails \
         WHERE contact_id = ? AND subject IS NOT NULL AND mail_text IS NOT NULL ORDER BY sent_at DESC LIMIT 10",
    )
    .bind(contact)
    .fetch_all(store.pool())
    .await
}

/// The text without the tokens of its links: whoever reads the proof must not be able to confirm with it.
fn without_secrets(text: &str) -> String {
    const TOKEN: &str = "token=";
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(i) = rest.find(TOKEN) {
        let (before, after) = rest.split_at(i + TOKEN.len());
        out.push_str(before);
        out.push('…');
        rest = after.trim_start_matches(|c: char| {
            c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | '%')
        });
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::{DOMAIN_MISSING, MAILBOX_MISSING, REFUSED, reason, refusal, without_secrets};

    #[test]
    fn the_kept_text_has_no_secret() {
        assert_eq!(
            without_secrets(
                "Ja:\nhttps://x.example.test/confirm?token=aB-_9.7\n\nNein: https://x.example.test/u?token=q&a=1"
            ),
            "Ja:\nhttps://x.example.test/confirm?token=…\n\nNein: https://x.example.test/u?token=…&a=1"
        );
    }

    #[test]
    fn final_failures_are_named_in_plain_words() {
        for (detail, expected) in [
            (
                "permanent error (550): 5.1.1 smtp; 550 user unknown",
                Some(MAILBOX_MISSING),
            ),
            (
                "SMTP: permanent error (550): 5.1.1 <x>: Recipient address rejected: User unknown",
                Some(MAILBOX_MISSING),
            ),
            (
                "permanent error (550): 5.4.4 X-Postfix; Host or domain name not found",
                Some(DOMAIN_MISSING),
            ),
            (
                "SMTP: permanent error (550): 5.1.2 Recipient address rejected: Domain not found",
                Some(DOMAIN_MISSING),
            ),
            (
                "permanent error (550): 5.7.1 message looks like spam",
                Some(REFUSED),
            ),
            ("permanent error (550): 5.2.2 smtp; 552 mailbox full", None),
            ("transient error (451): 4.4.7 delivery time expired", None),
            ("SMTP: Connection error: refused", None),
            (
                "SMTP: permanent error (550): 5.1.8 Sender address rejected: Domain not found",
                None,
            ),
        ] {
            assert_eq!(reason(detail), expected, "{detail}");
        }
    }

    #[test]
    fn a_refusal_at_once_only_counts_when_it_names_the_address() {
        assert_eq!(
            refusal("SMTP: permanent error (550): 5.1.1 Postfach unbekannt"),
            Some(MAILBOX_MISSING)
        );
        assert_eq!(
            refusal("SMTP: permanent error (554): 5.7.1 Relay access denied"),
            None
        );
        // An IP address is no status code.
        assert_eq!(
            refusal("SMTP: permanent error (554): 5.7.1 client host [5.1.2.3] blocked"),
            None
        );
    }
}
