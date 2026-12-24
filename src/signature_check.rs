//! Does the own signature of a sender arrive intact (card F3B00450)? A person hands back a test mail as it arrived;
//! the signature is checked against the entry published at the domain by a foreign verifier (mail-auth), as a
//! receiving server does it. Nothing of the mail is stored.

use std::{borrow::Borrow, hash::Hash, net::SocketAddr, time::Instant};

use mail_auth::{
    AuthenticatedMessage, DkimResult, DnsCache, MessageAuthenticator, NoCache, Parameters,
    ResolverCache, TxtRecord, dkim::DomainKey, dns::TxtRecordParser,
};
use serde::Serialize;

use crate::senders::{DkimMode, Sender, ascii_domain, own_selector};

/// Longest mail that is read; a test mail is a few kilobytes.
const LIMIT: usize = 1_000_000;

/// The answer in plain words.
#[derive(Debug, Serialize)]
pub struct Verdict {
    pub valid: bool,
    /// Neither way: the domain could not be asked.
    pub undecided: bool,
    pub message: String,
}

fn invalid(message: impl Into<String>) -> Verdict {
    Verdict {
        valid: false,
        undecided: false,
        message: message.into(),
    }
}

/// Line ends as sent: pasted or saved text often has lost the CR, and may start with empty lines.
fn normalized(mail: &str) -> String {
    mail.trim_start_matches(['\u{feff}', '\r', '\n', ' ', '\t'])
        .replace("\r\n", "\n")
        .replace('\n', "\r\n")
}

/// Whether one of the signature fields names this domain and selector.
fn has_own_signature(head: &str, domain: &str, selector: &str) -> bool {
    let unfolded = head.replace("\r\n ", " ").replace("\r\n\t", " ");
    unfolded.split("\r\n").any(|line| {
        let Some((name, value)) = line.split_once(':') else {
            return false;
        };
        let tag = |wanted: &str| {
            value
                .split(';')
                .filter_map(|t| t.split_once('='))
                .find(|(k, _)| k.trim() == wanted)
                .map(|(_, v)| v.trim())
        };
        name.eq_ignore_ascii_case("DKIM-Signature")
            && tag("d").is_some_and(|d| d.eq_ignore_ascii_case(domain))
            && tag("s") == Some(selector)
    })
}

/// The public key of an entry, without the whitespace some providers add.
fn key_of(record: &str) -> Option<String> {
    record.split(';').find_map(|t| {
        let (k, v) = t.split_once('=')?;
        (k.trim() == "p").then(|| v.split_whitespace().collect())
    })
}

/// Checks the mail `text` that a sender with its own key is said to have sent.
pub async fn check(dns_server: Option<SocketAddr>, sender: &Sender, text: &str) -> Verdict {
    let (domain, selector) = (sender.domain(), own_selector(sender.id));
    let Some(public_key) = sender
        .dkim_public_key
        .as_deref()
        .filter(|_| sender.dkim_mode == DkimMode::Own)
    else {
        return invalid(
            "Bei diesem Absender unterschreibt der Mail-Anbieter, nicht das Newslettersystem.",
        );
    };
    if text.len() > LIMIT {
        return invalid(
            "Die Mail ist zu groß. Bitte die Test-Mail nehmen, die diese Seite verschickt hat.",
        );
    }
    let mail = normalized(text);
    let head = mail.split_once("\r\n\r\n").map(|(head, _)| head);
    let Some(head) = head.filter(|h| {
        h.split("\r\n")
            .any(|l| l.to_ascii_lowercase().starts_with("from:"))
    }) else {
        return invalid(
            "Das ist keine vollständige Mail. Bitte das Original der Test-Mail wählen oder einfügen, mit den \
             Angaben ganz oben.",
        );
    };
    // The signature and the DNS question carry the ASCII form; the messages name the domain as typed.
    let signed_domain = ascii_domain(&domain);
    if !has_own_signature(head, &signed_domain, &selector) {
        return invalid(
            "In dieser Mail steckt keine Unterschrift dieses Absenders. Bitte das Original der Test-Mail nehmen, \
             die diese Seite verschickt hat.",
        );
    }

    let name = format!("{selector}._domainkey.{signed_domain}");
    let Some(records) = crate::mail_check::txt_records(dns_server, &name).await else {
        return Verdict {
            valid: false,
            undecided: true,
            message: format!(
                "{domain} ließ sich gerade nicht abfragen. Bitte in ein paar Minuten noch einmal prüfen."
            ),
        };
    };
    let published: Vec<&String> = records.iter().filter(|r| key_of(r).is_some()).collect();
    let Some(record) = published
        .iter()
        .find(|r| key_of(r).as_deref() == Some(public_key))
    else {
        return invalid(if published.is_empty() {
            format!(
                "Der Schlüssel steht noch nicht bei {domain}. Tragen Sie den DKIM-Eintrag oben ein; bis er \
                 sichtbar ist, können einige Stunden vergehen."
            )
        } else {
            format!(
                "Bei {domain} steht unter diesem Namen ein anderer Schlüssel. Ersetzen Sie ihn durch den Wert \
                 beim DKIM-Eintrag oben."
            )
        });
    };

    match verify(mail.as_bytes(), record, &signed_domain, &selector).await {
        Some(DkimResult::Pass) => Verdict {
            valid: true,
            undecided: false,
            message: "Die Unterschrift ist gültig. Die Mail ist so angekommen, wie das Newslettersystem sie \
                      unterschrieben hat."
                .into(),
        },
        // The library names this error only in its debug output (the type is not public).
        Some(DkimResult::Neutral(e)) if format!("{e:?}").contains("BodyHashMismatch") => invalid(
            "Die Unterschrift ist ungültig: Der Inhalt der Mail wurde unterwegs verändert, zum Beispiel durch \
             eine angehängte Fußzeile des Mail-Anbieters. Wurde Text eingefügt, bitte die Mail als Datei wählen.",
        ),
        _ => invalid(
            "Die Unterschrift ist ungültig: Betreff, Absender oder andere Angaben wurden unterwegs verändert. \
             Wurde Text eingefügt, bitte die Mail als Datei wählen.",
        ),
    }
}

/// The result for the sender's signature, with the published entry answering the DNS question.
async fn verify(mail: &[u8], record: &str, domain: &str, selector: &str) -> Option<DkimResult> {
    let key = DomainKey::parse(record.as_bytes()).ok()?;
    let dns = Dns(TxtRecord::from(key));
    let message = AuthenticatedMessage::parse(mail)?;
    // No question leaves through this resolver: every lookup is answered by `dns`.
    let resolver = MessageAuthenticator::new_cloudflare().ok()?;
    resolver
        .verify_dkim(Parameters::new(&message).with_cache(&dns))
        .await
        .iter()
        .find(|o| {
            o.signature()
                .is_some_and(|s| s.d.eq_ignore_ascii_case(domain) && s.s == selector)
        })
        .map(|o| o.result().clone())
}

/// Answers every TXT lookup with the one record.
struct Dns(TxtRecord);

impl ResolverCache<Box<str>, TxtRecord> for Dns {
    fn get<Q>(&self, _: &Q) -> Option<TxtRecord>
    where
        Box<str>: Borrow<Q>,
        Q: Hash + Eq + ?Sized,
    {
        Some(self.0.clone())
    }
    fn remove<Q>(&self, _: &Q) -> Option<TxtRecord>
    where
        Box<str>: Borrow<Q>,
        Q: Hash + Eq + ?Sized,
    {
        None
    }
    fn insert(&self, _: Box<str>, _: TxtRecord, _: Instant) {}
}

impl DnsCache for Dns {
    type Txt = Dns;
    type Mx = NoCache;
    type Ipv4 = NoCache;
    type Ipv6 = NoCache;
    type Ptr = NoCache;
    fn txt(&self) -> Option<&Dns> {
        Some(self)
    }
    fn mx(&self) -> Option<&NoCache> {
        None
    }
    fn ipv4(&self) -> Option<&NoCache> {
        None
    }
    fn ipv6(&self) -> Option<&NoCache> {
        None
    }
    fn ptr(&self) -> Option<&NoCache> {
        None
    }
}
