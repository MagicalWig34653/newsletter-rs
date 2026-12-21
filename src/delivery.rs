//! Why a mail did not arrive, in plain words, and what to do about it (page "Zustellung", card FBE7AD78, package 1).
//!
//! One classification for every source of an error text: the sending program stores the answer of the outgoing mail
//! server ("SMTP: permanent error (550): 5.1.1 …"), and a bounce mail will carry the bare text ("550 5.1.1 …").
//! Both go through [`classify`]. Nothing is guessed: "spam" is a reason only where the mail server names it.

use crate::store::{Store, StoreError};
use serde::Serialize;

/// How many addresses one reason lists; the rest is only counted ("and 37 more").
pub const ADDRESSES_PER_GROUP: usize = 200;

/// What the stored error of one delivery means, finer than what the person sees (see [`Group`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reason {
    MailboxMissing,
    AddressMalformed,
    DomainUnknown,
    MailboxFull,
    /// The mail server's answer names spam.
    Spam,
    /// Refused only temporarily, on every attempt.
    Temporary,
    /// Refused for good, and the answer does not say why in a way this program knows.
    Unrecognized,
    OutgoingUnreachable,
    /// The mail could not be built (`mailer::build`).
    CannotBuild,
    /// The outgoing client failed without an answer of a server.
    Internal,
    /// The program stopped between locking and the result.
    Interrupted,
    /// The outgoing server answered, but not in a way anyone can read.
    Unintelligible,
}

/// What the page shows: one heading and one next step per group.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Group {
    MailboxMissing,
    AddressMalformed,
    DomainUnknown,
    MailboxFull,
    Spam,
    Temporary,
    Unrecognized,
    OurSide,
    Unclear,
}

/// The next step for an address that does not exist (also used in the feedback mail and for the assistant).
pub const TODO_ADDRESS: &str = "Die Person meldet sich mit der richtigen Adresse auf der Website neu an. \
Von Hand ändern lässt sich die Adresse nicht.";
const TODO_NEXT_TIME: &str = "Nichts. Der nächste Newsletter versucht es wieder.";

impl Group {
    /// In the order of the page.
    pub const ALL: [Group; 9] = [
        Group::MailboxMissing,
        Group::AddressMalformed,
        Group::DomainUnknown,
        Group::MailboxFull,
        Group::Spam,
        Group::Temporary,
        Group::Unrecognized,
        Group::OurSide,
        Group::Unclear,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Group::MailboxMissing => "mailbox_missing",
            Group::AddressMalformed => "address_malformed",
            Group::DomainUnknown => "domain_unknown",
            Group::MailboxFull => "mailbox_full",
            Group::Spam => "spam",
            Group::Temporary => "temporary",
            Group::Unrecognized => "unrecognized",
            Group::OurSide => "our_side",
            Group::Unclear => "unclear",
        }
    }

    pub fn heading(self) -> &'static str {
        match self {
            Group::MailboxMissing => "Postfach gibt es nicht",
            Group::AddressMalformed => "Adresse falsch geschrieben",
            Group::DomainUnknown => "Domain unbekannt",
            Group::MailboxFull => "Postfach ist voll",
            Group::Spam => "Als Spam abgelehnt",
            Group::Temporary => "Nur vorübergehend abgelehnt",
            Group::Unrecognized => "Abgelehnt, Grund nicht erkannt",
            Group::OurSide => "Fehler auf unserer Seite",
            Group::Unclear => "Unklar",
        }
    }

    /// "Was tun?" for the people who run the newsletter.
    pub fn todo(self) -> &'static str {
        match self {
            Group::MailboxMissing | Group::AddressMalformed | Group::DomainUnknown => TODO_ADDRESS,
            Group::MailboxFull | Group::Temporary => TODO_NEXT_TIME,
            Group::Spam => "Die technische Betreuung informieren.",
            Group::Unrecognized => {
                "Bei einzelnen Adressen nichts. Bei vielen die technische Betreuung informieren."
            }
            Group::OurSide => {
                "Die technische Betreuung informieren; an den Adressen liegt es nicht."
            }
            Group::Unclear => {
                "Nicht noch einmal schicken. Ist die Mail wichtig, bei der Person nachfragen."
            }
        }
    }
}

impl Reason {
    pub fn group(self) -> Group {
        match self {
            Reason::MailboxMissing => Group::MailboxMissing,
            Reason::AddressMalformed => Group::AddressMalformed,
            Reason::DomainUnknown => Group::DomainUnknown,
            Reason::MailboxFull => Group::MailboxFull,
            Reason::Spam => Group::Spam,
            Reason::Temporary => Group::Temporary,
            Reason::Unrecognized => Group::Unrecognized,
            Reason::OutgoingUnreachable | Reason::CannotBuild | Reason::Internal => Group::OurSide,
            Reason::Interrupted | Reason::Unintelligible => Group::Unclear,
        }
    }

    /// One sentence for a single address (feedback mail, report for the assistant, history of a person); no server
    /// codes, no raw text of the mail server.
    pub fn plain(self) -> &'static str {
        match self {
            Reason::MailboxMissing => {
                "Postfach gibt es nicht (Adresse vermutlich veraltet oder vertippt)."
            }
            Reason::AddressMalformed => {
                "Die Adresse ist falsch geschrieben (zum Beispiel fehlt das @ oder es steht ein Leerzeichen \
                 darin) und lässt sich so nicht verschicken."
            }
            Reason::DomainUnknown => "Die Adresse gibt es nicht (unbekannter Mailanbieter).",
            Reason::MailboxFull => "Postfach ist voll.",
            Reason::Spam => {
                "Der Mailserver des Empfängers hat die Mail als Spam abgelehnt. Passiert das bei vielen \
                 Adressen, bitte die technische Betreuung informieren."
            }
            Reason::Temporary => {
                "Der Mailserver des Empfängers hat die Mail mehrmals nur vorübergehend abgelehnt; sie ist nicht \
                 angekommen. Beim nächsten Newsletter wird die Adresse wieder versucht."
            }
            Reason::Unrecognized => {
                "Der Mailserver des Empfängers hat die Mail abgelehnt; der Grund ließ sich nicht erkennen. \
                 Passiert das bei vielen Adressen, bitte die technische Betreuung informieren."
            }
            Reason::OutgoingUnreachable => {
                "Der Mailserver für den Versand war nicht erreichbar, die Mail ist nicht rausgegangen. Das liegt \
                 nicht an der Adresse; bitte die technische Betreuung informieren."
            }
            Reason::CannotBuild => {
                "Die Mail ließ sich nicht erstellen. Das liegt nicht an der Adresse, sondern am \
                 Newsletter-System; bitte die technische Betreuung informieren."
            }
            Reason::Internal => {
                "Die Mail ließ sich nicht übergeben. Das liegt nicht an der Adresse, sondern am \
                 Newsletter-System; bitte die technische Betreuung informieren."
            }
            Reason::Interrupted => {
                "Versand wurde unterbrochen; ob die Mail angekommen ist, ist unklar. Sie wird nicht noch einmal \
                 geschickt."
            }
            Reason::Unintelligible => {
                "Der Mailserver für den Versand hat unverständlich geantwortet; ob die Mail rausgegangen ist, ist \
                 unklar. Sie wird nicht noch einmal geschickt. Das liegt nicht an der Adresse; bitte die \
                 technische Betreuung informieren."
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Reply {
    Permanent,
    Transient,
}

/// Enhanced status codes ("5.1.1") in `text`, as they stand; only classes 4 and 5.
fn statuses(text: &str) -> Vec<String> {
    let bytes = text.as_bytes();
    let mut found = vec![];
    let mut i = 0;
    while i < bytes.len() {
        let starts_here = matches!(bytes[i], b'4' | b'5')
            && (i == 0 || !(bytes[i - 1].is_ascii_alphanumeric() || bytes[i - 1] == b'.'));
        if starts_here {
            let mut j = i + 1;
            let mut parts = 1;
            while j < bytes.len() && bytes[j] == b'.' && parts < 3 {
                let digits = bytes[j + 1..]
                    .iter()
                    .take_while(|b| b.is_ascii_digit())
                    .count();
                if digits == 0 || digits > 3 {
                    break;
                }
                j += 1 + digits;
                parts += 1;
            }
            let more = j + 1 < bytes.len() && bytes[j] == b'.' && bytes[j + 1].is_ascii_digit();
            let after_ok = j >= bytes.len() || !bytes[j].is_ascii_alphanumeric();
            if parts == 3 && !more && after_ok {
                found.push(text[i..j].to_string());
                i = j;
                continue;
            }
        }
        i += 1;
    }
    found
}

/// Whether `text` is the answer of a mail server, and if so which kind: with the prefix of the sending program
/// ("permanent error (550): …"), as a bare reply ("550 5.1.1 …") or by its status code alone ("4.4.7 …").
fn reply(text: &str, statuses: &[String]) -> Option<Reply> {
    if text.contains("permanent error (") {
        return Some(Reply::Permanent);
    }
    if text.contains("transient error (") {
        return Some(Reply::Transient);
    }
    if let Some(s) = statuses.first() {
        return Some(if s.starts_with('5') {
            Reply::Permanent
        } else {
            Reply::Transient
        });
    }
    let digits: Vec<u8> = text.bytes().take(3).collect();
    let code = digits.len() == 3
        && digits.iter().all(u8::is_ascii_digit)
        && text
            .as_bytes()
            .get(3)
            .is_none_or(|b| matches!(b, b' ' | b'-'));
    match (code, digits.first()) {
        (true, Some(b'5')) => Some(Reply::Permanent),
        (true, Some(b'4')) => Some(Reply::Transient),
        _ => None,
    }
}

/// The text without words that are an address (`a@b`) or a host name (a dot and a letter, as in
/// `mx.example.test`). Status codes such as `5.7.1` have no letter and stay.
fn without_addresses_and_hosts(text: &str) -> String {
    text.split_whitespace()
        .filter(|word| {
            let core = word
                .trim_matches(|c: char| "<>()[],;:'\"".contains(c))
                .trim_end_matches('.');
            !(core.contains('@') || (core.contains('.') && core.chars().any(char::is_alphabetic)))
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Classifies the stored error of one delivery (or the text of a bounce).
pub fn classify(raw: &str) -> Reason {
    let r = raw.to_lowercase();
    let has = |words: &[&str]| words.iter().any(|w| r.contains(w));
    if r.contains("versand unterbrochen") {
        return Reason::Interrupted;
    }
    if r.starts_with("empfänger ungültig") {
        return Reason::AddressMalformed;
    }
    let status = statuses(&r);
    let status_is = |wanted: &[&str]| status.iter().any(|s| wanted.contains(&s.as_str()));
    let Some(kind) = reply(&r, &status) else {
        return if !r.starts_with("smtp:") {
            // Error while building the mail (`mailer::build`): the system, not the recipient.
            Reason::CannotBuild
        } else if r.contains("response error") {
            Reason::Unintelligible
        } else if has(&[
            "connection error",
            "network error",
            "tls",
            "timed out",
            "timeout",
        ]) {
            Reason::OutgoingUnreachable
        } else {
            Reason::Internal
        };
    };
    // Spam only where the server names it, and that is checked first. Addresses and host names are
    // left out: "<spamfrei@example.test>: user unknown" or "(antispam-gw3.example.test)" name no spam.
    let prose = without_addresses_and_hosts(&r);
    if ["spam", "unsolicited", "junk"]
        .iter()
        .any(|w| prose.contains(w))
    {
        Reason::Spam
    } else if status_is(&["5.2.2", "4.2.2"])
        || has(&[
            "mailbox full",
            "mailbox is full",
            "over quota",
            "insufficient storage",
        ])
        || (r.contains("(552)") && status.is_empty())
    {
        Reason::MailboxFull
    } else if status_is(&["5.1.2", "5.4.4"])
        || has(&[
            "domain not found",
            "host or domain name not found",
            "host not found",
            "no mx",
        ])
    {
        Reason::DomainUnknown
    } else if kind == Reply::Transient {
        Reason::Temporary
    } else if status.iter().any(|s| s.starts_with("5.1."))
        || has(&[
            "user unknown",
            "unknown user",
            "no such user",
            "no such mailbox",
            "mailbox not found",
            "invalid recipient",
            "postfach unbekannt",
        ])
    {
        // "Mailbox unavailable" and "recipient address rejected" alone are too vague: they count only with 5.1.x.
        Reason::MailboxMissing
    } else {
        Reason::Unrecognized
    }
}

/// Whether nobody knows if the mail left (see [`Group::Unclear`]).
pub fn is_unclear(error: &str) -> bool {
    classify(error).group() == Group::Unclear
}

/// One reason with its count and (the first) addresses.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ReasonGroup {
    #[serde(serialize_with = "serialize_key", rename = "key")]
    pub group: Group,
    pub heading: &'static str,
    pub todo: &'static str,
    pub count: u64,
    pub addresses: Vec<String>,
    /// How many addresses are not listed.
    pub more: u64,
}

fn serialize_key<S: serde::Serializer>(g: &Group, s: S) -> Result<S::Ok, S::Error> {
    s.serialize_str(g.key())
}

/// What happened to the mails of one send; every delivery counts exactly once.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Default)]
pub struct Summary {
    pub total: u64,
    /// The outgoing mail server accepted the mail. That is all the program knows.
    pub handed_over: u64,
    /// Refused or not deliverable, by a reason of the groups below (not the unclear ones).
    pub not_arrived: u64,
    /// Nobody knows whether these mails left.
    pub unclear: u64,
    pub skipped: u64,
    /// Still waiting or being sent.
    pub pending: u64,
    pub groups: Vec<ReasonGroup>,
}

impl Store {
    /// The summary of send `campaign_id`. The caller has checked the send against the person's scope.
    pub async fn delivery_summary(&self, campaign_id: u64) -> Result<Summary, StoreError> {
        use futures_util::TryStreamExt;
        let mut s = Summary::default();
        // nl-frei: the caller has checked the send (`versand_gate`, `versand_pruefen`)
        let counts: Vec<(String, i64)> = sqlx::query_as(
            "SELECT status, COUNT(*) FROM deliveries WHERE campaign_id = ? GROUP BY status",
        )
        .bind(campaign_id)
        .fetch_all(self.pool())
        .await?;
        for (status, n) in counts {
            let n = n as u64;
            s.total += n;
            match status.as_str() {
                "sent" => s.handed_over += n,
                "skipped" => s.skipped += n,
                "pending" | "sending" => s.pending += n,
                _ => {}
            }
        }
        let mut groups: Vec<ReasonGroup> = Group::ALL
            .iter()
            .map(|g| ReasonGroup {
                group: *g,
                heading: g.heading(),
                todo: g.todo(),
                count: 0,
                addresses: vec![],
                more: 0,
            })
            .collect();
        // nl-frei: the caller has checked the send (`versand_gate`, `versand_pruefen`)
        let mut rows = sqlx::query_as::<_, (Option<String>, Option<String>)>(
            "SELECT c.email, d.last_error FROM deliveries d LEFT JOIN contacts c ON c.id = d.contact_id \
             WHERE d.campaign_id = ? AND d.status = 'failed' ORDER BY d.id",
        )
        .bind(campaign_id)
        .fetch(self.pool());
        // Streamed: a send that failed for thousands of addresses keeps only the first addresses of each group.
        while let Some((email, error)) = rows.try_next().await? {
            let group = classify(&error.unwrap_or_default()).group();
            let slot = groups
                .iter_mut()
                .find(|g| g.group == group)
                .expect("every group is in ALL");
            slot.count += 1;
            if let Some(email) = email {
                if slot.addresses.len() < ADDRESSES_PER_GROUP {
                    slot.addresses.push(email);
                } else {
                    slot.more += 1;
                }
            }
        }
        groups.retain(|g| g.count > 0);
        for g in &groups {
            if g.group == Group::Unclear {
                s.unclear += g.count;
            } else {
                s.not_arrived += g.count;
            }
        }
        s.groups = groups;
        s.total = s.handed_over + s.not_arrived + s.unclear + s.skipped + s.pending;
        Ok(s)
    }
}
