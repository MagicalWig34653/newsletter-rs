//! Checks one mail server without sending a message: the SMTP conversation step by step (card 535C313E). The DNS
//! records of a sender's domain are checked per sender (card CE415332, [`sender_records`]). The administration and
//! the assistant show the same reports.

use crate::config::SmtpTls;
use crate::encryption::EncryptionKey;
use crate::installation::Installation;
use crate::mailserver::{Mailserver, ziel_aufloesen};
use futures_util::future::BoxFuture;
use hickory_resolver::config::{ConnectionConfig, NameServerConfig, ResolverConfig};
use hickory_resolver::net::runtime::TokioRuntimeProvider;
use hickory_resolver::proto::rr::{RData, RecordType};
use hickory_resolver::{Resolver, TokioResolver};
use lettre::transport::smtp::authentication::{Credentials, DEFAULT_MECHANISMS};
use lettre::transport::smtp::client::{AsyncSmtpConnection, Certificate, TlsParameters};
use lettre::transport::smtp::commands::{Mail, Rset};
use lettre::transport::smtp::extension::ClientId;
use serde::Serialize;
use std::net::{IpAddr, SocketAddr};
use std::time::{Duration, Instant};

/// Longest wait for one step.
const STEP_TIMEOUT: Duration = Duration::from_secs(15);

const STEPS: [(&str, &str); 5] = [
    ("resolve", "Servername auflösen"),
    ("connect", "Verbindung aufbauen"),
    ("encryption", "Verschlüsselung"),
    ("login", "Anmeldung"),
    ("sender", "Absender prüfen"),
];

/// Names under which large mail providers publish their DKIM keys; tried when no selector is given.
const COMMON_SELECTORS: [&str; 10] = [
    "default",
    "selector1",
    "selector2",
    "google",
    "mail",
    "dkim",
    "s1",
    "s2",
    "k1",
    "key1",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Ok,
    Warning,
    Failed,
    Missing,
    Unknown,
    Skipped,
}

#[derive(Debug, Serialize)]
pub struct Problem {
    pub message: String,
    pub advice: String,
}

#[derive(Debug, Serialize)]
pub struct Step {
    pub id: &'static str,
    pub title: &'static str,
    pub status: Status,
    pub duration_ms: u64,
    pub details: Vec<String>,
    pub problem: Option<Problem>,
}

/// What to enter at the domain.
#[derive(Debug, Serialize)]
pub struct Entry {
    #[serde(rename = "type")]
    pub kind: &'static str,
    pub name: String,
    /// `None` if only the mail provider knows the value.
    pub value: Option<String>,
    pub hint: Option<&'static str>,
}

#[derive(Debug, Serialize)]
pub struct Record {
    pub id: &'static str,
    pub title: &'static str,
    pub status: Status,
    pub message: String,
    pub found: Vec<String>,
    pub entry: Option<Entry>,
    /// Not needed for sending (MX: only for replies).
    pub optional: bool,
    /// The name an entry was found under, where there is nothing to enter any more (DKIM of a mail provider).
    #[serde(skip)]
    pub found_at: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct Domain {
    pub domain: String,
    pub records: Vec<Record>,
}

#[derive(Debug, Serialize)]
pub struct Report {
    /// No step of the connection failed.
    pub ok: bool,
    pub duration_ms: u64,
    pub steps: Vec<Step>,
}

/// Checks a selector entered by a person; empty means none.
pub fn selector(input: &str) -> Result<Option<String>, &'static str> {
    let s = input.trim().trim_end_matches('.').to_ascii_lowercase();
    if s.is_empty() {
        return Ok(None);
    }
    if s.len() > 63
        || !s
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c))
    {
        return Err("Der DKIM-Selector besteht nur aus Buchstaben, Ziffern, Punkt, - und _.");
    }
    Ok(Some(s))
}

/// Checks the connection. `show_access`: host, port, address and user name may appear in the report; without it they
/// stay hidden.
pub async fn check(
    server: &Mailserver,
    key: &EncryptionKey,
    installation: &Installation,
    show_access: bool,
) -> Report {
    let started = Instant::now();
    let mut steps = connection(server, key, installation, show_access).await;
    if !show_access {
        leave_to_operator(&mut steps);
    }
    Report {
        ok: steps.iter().all(|s| s.status != Status::Failed),
        duration_ms: millis(started),
        steps,
    }
}

fn millis(since: Instant) -> u64 {
    u64::try_from(since.elapsed().as_millis()).unwrap_or(u64::MAX)
}

/// The steps so far; whatever follows a failure is reported as not tried.
struct Run {
    steps: Vec<Step>,
    started: Instant,
}

impl Run {
    fn push(&mut self, status: Status, details: Vec<String>, problem: Option<Problem>) {
        let (id, title) = STEPS[self.steps.len()];
        self.steps.push(Step {
            id,
            title,
            status,
            duration_ms: millis(self.started),
            details,
            problem,
        });
        self.started = Instant::now();
    }

    fn ok(&mut self, details: Vec<String>) {
        self.push(Status::Ok, details, None);
    }

    fn skip(&mut self, why: &str) {
        self.push(Status::Skipped, vec![why.to_string()], None);
    }

    fn fail(mut self, message: impl Into<String>, advice: &str) -> Vec<Step> {
        self.push(
            Status::Failed,
            vec![],
            Some(Problem {
                message: message.into(),
                advice: advice.to_string(),
            }),
        );
        self.rest()
    }

    fn rest(mut self) -> Vec<Step> {
        while self.steps.len() < STEPS.len() {
            self.push(Status::Skipped, vec!["Nicht geprüft.".into()], None);
            if let Some(step) = self.steps.last_mut() {
                step.duration_ms = 0;
            }
        }
        self.steps
    }
}

/// Runs one network operation with the step limit; `false` covers errors and timeouts alike.
async fn within<T, E>(work: impl std::future::Future<Output = Result<T, E>>) -> Option<T> {
    tokio::time::timeout(STEP_TIMEOUT, work).await.ok()?.ok()
}

const UNREACHABLE: &str = "Unter dieser Adresse und diesem Port antwortet kein Mailserver.";
const UNREACHABLE_ADVICE: &str = "Server-Adresse, Port und Verschlüsselung mit den Angaben des Mail-Anbieters \
     vergleichen. Üblich sind Port 587 mit STARTTLS und Port 465 mit TLS.";
const TLS_FAILED: &str = "Die verschlüsselte Verbindung kam nicht zustande.";
const TLS_ADVICE: &str = "Prüfen, ob Verschlüsselung und Port zusammenpassen und ob die Server-Adresse genau so \
     lautet, wie der Mail-Anbieter sie nennt. Das Zertifikat des Servers gilt nur für diesen Namen.";

/// A customer of a shared server has no „Bearbeiten“ and sees no access data: the operator has to fix it.
fn leave_to_operator(steps: &mut [Step]) {
    for step in steps {
        // The sender is the customer's own matter and its text names no access data.
        if step.id != "sender"
            && let Some(problem) = step.problem.as_mut()
        {
            problem.advice = OPERATOR_ADVICE.to_string();
        }
    }
}

const OPERATOR_ADVICE: &str =
    "Diesen Mailserver verwaltet der Betreiber. Bitte melden Sie ihm diese Meldung.";

async fn connection(
    server: &Mailserver,
    key: &EncryptionKey,
    installation: &Installation,
    show_access: bool,
) -> Vec<Step> {
    let mut run = Run {
        steps: Vec::new(),
        started: Instant::now(),
    };
    let shown = |text: String| if show_access { vec![text] } else { vec![] };

    // Same resolution and guard as for sending: the connection goes to the checked address.
    let ip: IpAddr = match ziel_aufloesen(
        &server.host,
        server.port,
        installation.interne_ziele(),
        None,
    )
    .await
    {
        Ok(addresses) => addresses[0],
        Err(e) => {
            return run.fail(
                e.to_string(),
                "Die Server-Adresse beim Mail-Anbieter nachsehen und unter „Bearbeiten“ eintragen.",
            );
        }
    };
    run.ok(shown(format!("{} → {ip}", server.host)));

    let mut tls = TlsParameters::builder(server.host.clone());
    if let Some(pem) = installation.check_test_root()
        && let Ok(root) = Certificate::from_pem(&pem)
    {
        tls = tls.add_root_certificate(root);
    }
    let tls = match tls.build_rustls() {
        Ok(t) => t,
        Err(_) => return run.fail(TLS_FAILED, TLS_ADVICE),
    };
    let hello = ClientId::default();
    let address = SocketAddr::new(ip, server.port);
    let open = |tls: Option<TlsParameters>| {
        AsyncSmtpConnection::connect_tokio1(address, Some(STEP_TIMEOUT), &hello, tls, None)
    };

    let mut smtp = if server.tls == SmtpTls::Wrapper {
        // TLS from the first byte: check the port first, so that an unreachable server is not reported as a TLS fault.
        if within(tokio::net::TcpStream::connect(address))
            .await
            .is_none()
        {
            return run.fail(UNREACHABLE, UNREACHABLE_ADVICE);
        }
        run.ok(shown(format!("Port {} ist offen.", server.port)));
        let Some(smtp) = within(open(Some(tls))).await else {
            return run.fail(TLS_FAILED, TLS_ADVICE);
        };
        run.ok(vec!["TLS von Anfang an, das Zertifikat ist gültig.".into()]);
        smtp
    } else {
        let Some(mut smtp) = within(open(None)).await else {
            return run.fail(UNREACHABLE, UNREACHABLE_ADVICE);
        };
        run.ok(shown(format!("Port {} antwortet.", server.port)));
        if server.tls == SmtpTls::Required {
            if !smtp.can_starttls() {
                return run.fail(
                    "Der Mailserver bietet keine Verschlüsselung (STARTTLS) an.",
                    TLS_ADVICE,
                );
            }
            if within(smtp.starttls(tls, &hello)).await.is_none() {
                return run.fail(TLS_FAILED, TLS_ADVICE);
            }
            run.ok(vec!["STARTTLS, das Zertifikat ist gültig.".into()]);
        } else {
            run.skip("Keine Verschlüsselung eingestellt. Das eignet sich nur für Testserver.");
        }
        smtp
    };

    if server.benutzer.is_empty() {
        run.skip("Ohne Anmeldung eingetragen.");
    } else {
        let password = server.passwort.as_ref().and_then(|p| key.decrypt(p).ok());
        let Some(password) = password else {
            return run.fail(
                "Für diesen Mailserver ist kein lesbares Passwort gespeichert.",
                "Unter „Bearbeiten“ das Passwort neu eintragen.",
            );
        };
        let credentials = Credentials::new(server.benutzer.clone(), password);
        if within(smtp.auth(DEFAULT_MECHANISMS, &credentials))
            .await
            .is_none()
        {
            return run.fail(
                "Der Mailserver hat die Anmeldung abgelehnt.",
                "Benutzername und Passwort prüfen. Manche Anbieter verlangen ein eigenes App-Passwort.",
            );
        }
        run.ok(if show_access {
            vec![format!("Angemeldet als {}.", server.benutzer)]
        } else {
            vec!["Die Anmeldung wurde angenommen.".into()]
        });
    }

    // A new server has no sender yet: nothing to announce, and the connection itself is fine.
    if server.absender_adresse.trim().is_empty() {
        run.skip(
            "Noch kein Absender nutzt diesen Mailserver. Unter „Absender“ einen anlegen, dann prüft der Test auch \
             dessen Adresse.",
        );
        let _ = within(smtp.quit()).await;
        return run.steps;
    }
    // Only the sender is announced and taken back: no recipient, no content, nothing is sent.
    let sender = server.absender_adresse.parse().ok();
    let accepted = sender.is_some()
        && within(smtp.command(Mail::new(sender, vec![])))
            .await
            .is_some();
    if !accepted {
        let steps = run.fail(
            format!(
                "Der Mailserver lehnt die Absenderadresse {} ab.",
                server.absender_adresse
            ),
            "Die Absenderadresse muss meist zum angemeldeten Postfach gehören. Beim Mail-Anbieter nachsehen, welche \
             Adressen erlaubt sind.",
        );
        let _ = within(smtp.quit()).await;
        return steps;
    }
    run.ok(vec![format!(
        "{} wird als Absender angenommen. Es wurde keine Nachricht gesendet.",
        server.absender_adresse
    )]);
    let _ = within(smtp.command(Rset)).await;
    let _ = within(smtp.quit()).await;
    run.steps
}

/// TXT, MX and address lookups; `Err` means "could not ask", an empty list "there is nothing".
struct Lookup(Option<TokioResolver>);

impl Lookup {
    fn new(server: Option<SocketAddr>) -> Self {
        let builder = match server {
            Some(address) => {
                let mut udp = ConnectionConfig::udp();
                udp.port = address.port();
                let name_server = NameServerConfig::new(address.ip(), true, vec![udp]);
                Ok(Resolver::builder_with_config(
                    ResolverConfig::from_name_servers(vec![name_server]),
                    TokioRuntimeProvider::default(),
                ))
            }
            None => Resolver::builder_tokio(),
        };
        Lookup(builder.ok().and_then(|mut b| {
            let options = b.options_mut();
            options.timeout = Duration::from_secs(3);
            options.attempts = 2;
            // Somebody who just corrected an entry checks again: no answers from before.
            options.cache_size = 0;
            b.build().ok()
        }))
    }

    async fn ask(&self, name: &str, kind: RecordType) -> Result<Vec<String>, ()> {
        let resolver = self.0.as_ref().ok_or(())?;
        match resolver.lookup(format!("{name}."), kind).await {
            Ok(found) => Ok(found
                .answers()
                .iter()
                .filter_map(|record| match &record.data {
                    RData::TXT(txt) => {
                        Some(String::from_utf8_lossy(&txt.txt_data.concat()).into_owned())
                    }
                    RData::A(a) => Some(a.0.to_string()),
                    RData::AAAA(a) => Some(a.0.to_string()),
                    RData::CNAME(c) if kind == RecordType::CNAME => {
                        Some(c.0.to_utf8().trim_end_matches('.').to_string())
                    }
                    RData::MX(mx) => Some(format!(
                        "{} {}",
                        mx.preference,
                        mx.exchange.to_utf8().trim_end_matches('.')
                    )),
                    _ => None,
                })
                .collect()),
            Err(e) if e.is_no_records_found() => Ok(vec![]),
            Err(_) => Err(()),
        }
    }

    /// Counter-check: a name that cannot exist (`.test` is reserved, RFC 6761) must come back empty. A name service that answers it, or
    /// does not answer at all, proves nothing, neither "found" nor "missing".
    async fn trustworthy(&self) -> bool {
        // Hex only: a label must not end in a hyphen or hold an underscore. Not `.invalid`: the resolver library
        // answers that itself without asking the name service.
        let probe = format!("newsletter-probe-{:016x}.test", rand::random::<u64>());
        self.ask(&probe, RecordType::A)
            .await
            .is_ok_and(|found| found.is_empty())
    }

    /// The addresses of a name; `Err` only if neither kind could be asked.
    async fn addresses(&self, name: &str) -> Result<Vec<String>, ()> {
        let (v4, v6) = tokio::join!(
            self.ask(name, RecordType::A),
            self.ask(name, RecordType::AAAA)
        );
        match (v4, v6) {
            (Err(()), Err(())) => Err(()),
            (a, b) => Ok(a
                .unwrap_or_default()
                .into_iter()
                .chain(b.unwrap_or_default())
                .collect()),
        }
    }

    async fn txt(&self, name: &str, starts: &str) -> Result<Vec<String>, ()> {
        let mut all = self.ask(name, RecordType::TXT).await?;
        all.retain(|r| r.to_ascii_lowercase().starts_with(starts));
        Ok(all)
    }
}

/// The TXT entries under a name, asked like the DNS check asks; `None` means "could not ask".
pub async fn txt_records(server: Option<SocketAddr>, name: &str) -> Option<Vec<String>> {
    Lookup::new(server).ask(name, RecordType::TXT).await.ok()
}

fn record(
    id: &'static str,
    title: &'static str,
    status: Status,
    message: impl Into<String>,
    found: Vec<String>,
    entry: Option<Entry>,
) -> Record {
    Record {
        id,
        title,
        status,
        message: message.into(),
        found,
        entry,
        optional: false,
        found_at: None,
    }
}

const NOT_ASKED: &str =
    "Die Domain ließ sich gerade nicht abfragen. Bitte in ein paar Minuten noch einmal prüfen.";

impl Record {
    /// The name service gave no usable answer: the entry is not checked, whatever its state was before.
    pub fn unanswered(&self) -> bool {
        self.message == NOT_ASKED
    }

    fn not_asked(mut self) -> Self {
        self.status = Status::Unknown;
        self.message = NOT_ASKED.into();
        self.found = vec![];
        self
    }
}

/// How a sender's DKIM is checked.
pub enum DkimCheck<'a> {
    /// The program signs: is exactly this public key (base64) published under the selector?
    Own {
        selector: &'a str,
        public_key: &'a str,
    },
    /// The provider signs: is there any key under the selector (or the usual names)?
    Provider { selector: Option<&'a str> },
}

/// What SPF has to allow for a known provider, by the name of its outgoing server.
const KNOWN_SPF: [(&str, &str); 14] = [
    ("office365.com", "include:spf.protection.outlook.com"),
    ("outlook.com", "include:spf.protection.outlook.com"),
    ("gmail.com", "include:_spf.google.com"),
    ("googlemail.com", "include:_spf.google.com"),
    ("ionos.de", "include:_spf-eu.ionos.com"),
    ("ionos.com", "include:_spf-eu.ionos.com"),
    ("strato.de", "include:smtp.strato.de"),
    ("kasserver.com", "include:spf.kasserver.com"),
    ("your-server.de", "include:spf.your-server.de"),
    ("mailbox.org", "include:mailbox.org"),
    ("sendgrid.net", "include:sendgrid.net"),
    ("mailjet.com", "include:spf.mailjet.com"),
    ("brevo.com", "include:spf.brevo.com"),
    ("amazonaws.com", "include:amazonses.com"),
];

/// The SPF term for the outgoing server `host`: `ip4:`/`ip6:` for an address, the provider's `include:` if known,
/// else `a:<host>`.
pub fn spf_term(host: &str) -> String {
    let host = host.trim_end_matches('.').to_ascii_lowercase();
    match host
        .trim_start_matches('[')
        .trim_end_matches(']')
        .parse::<IpAddr>()
    {
        Ok(IpAddr::V4(ip)) => return format!("ip4:{ip}"),
        Ok(IpAddr::V6(ip)) => return format!("ip6:{ip}"),
        Err(_) => {}
    }
    KNOWN_SPF
        .iter()
        .find(|(suffix, _)| host == *suffix || host.ends_with(&format!(".{suffix}")))
        .map_or_else(|| format!("a:{host}"), |(_, term)| (*term).to_string())
}

/// SPF terms are case-insensitive, and `all` without a qualifier means `+all`.
fn lets_everybody_send(term: &str) -> bool {
    term.eq_ignore_ascii_case("+all") || term.eq_ignore_ascii_case("all")
}

/// The SPF record to enter: the present one with the term added before its end, or a new one.
pub fn spf_value(present: Option<&str>, term: &str) -> String {
    let Some(present) = present else {
        return format!("v=spf1 {term} ~all");
    };
    let words: Vec<&str> = present.split_whitespace().collect();
    // „+all“ lets everybody send: the offered value ends with „~all“ instead. What follows it never applied.
    if let Some(at) = words.iter().position(|w| lets_everybody_send(w)) {
        let mut out = words[..at].to_vec();
        if !out.iter().any(|w| w.eq_ignore_ascii_case(term)) {
            out.push(term);
        }
        out.push("~all");
        return out.join(" ");
    }
    if words.iter().any(|w| w.eq_ignore_ascii_case(term)) {
        return present.to_string();
    }
    let end = words
        .iter()
        .position(|w| {
            matches!(
                w.trim_start_matches(['+', '-', '~', '?'])
                    .to_ascii_lowercase()
                    .as_str(),
                "all"
            ) || w.to_ascii_lowercase().starts_with("redirect=")
        })
        .unwrap_or(words.len());
    let mut out: Vec<String> = words.iter().map(|w| (*w).to_string()).collect();
    out.insert(end.max(1), term.to_string());
    out.join(" ")
}

/// The DNS entries of a sender's domain, each with the value to copy and a live check (card CE415332).
pub async fn sender_records(
    installation: &Installation,
    server: &Mailserver,
    domain: &str,
    dkim_check: DkimCheck<'_>,
    report_to: &str,
    show_access: bool,
) -> Vec<Record> {
    let outgoing = ziel_aufloesen(
        &server.host,
        server.port,
        installation.interne_ziele(),
        None,
    )
    .await
    .unwrap_or_default();
    let dns = Lookup::new(installation.check_dns_server());
    let (mut spf, dkim, mut dmarc, mut mx) = tokio::join!(
        spf(&dns, domain, &outgoing),
        async {
            match dkim_check {
                DkimCheck::Own {
                    selector,
                    public_key,
                } => own_dkim(&dns, domain, selector, public_key).await,
                DkimCheck::Provider { selector } => dkim(&dns, domain, selector).await,
            }
        },
        dmarc(&dns, domain),
        mx(&dns, domain)
    );
    let term = spf_term(&server.host);
    let present = (spf.found.len() == 1).then(|| spf.found[0].clone());
    spf.entry = Some(Entry {
        kind: "TXT",
        name: domain.to_string(),
        // A record that already allows the server stays as it is. The server's own address is access data:
        // only the operator sees a value made from it.
        value: match (spf.status, present.as_deref()) {
            (Status::Ok, Some(p)) => Some(p.to_string()),
            _ if !show_access && !term.starts_with("include:") => None,
            (_, p) => Some(spf_value(p, &term)),
        },
        hint: match (spf.status, present.is_some()) {
            (Status::Ok, _) => None,
            _ if !show_access && !term.starts_with("include:") => {
                Some("Den Wert für diesen Eintrag nennt der Betreiber der Installation.")
            }
            (_, true) => {
                Some("Den vorhandenen Eintrag durch diesen Wert ersetzen, keinen zweiten anlegen.")
            }
            (_, false) => Some("Je Domain nur ein SPF-Eintrag."),
        },
    });
    if spf.status == Status::Ok {
        spf.message = format!(
            "Der Eintrag erlaubt den Mailserver „{}“.",
            server.bezeichnung
        );
    }
    let dmarc_value = format!("v=DMARC1; p=none; rua=mailto:{report_to}");
    dmarc.entry = Some(Entry {
        kind: "TXT",
        name: format!("_dmarc.{domain}"),
        value: Some(dmarc.found.first().cloned().filter(|_| dmarc.status == Status::Ok).unwrap_or(dmarc_value)),
        hint: (dmarc.status != Status::Ok).then_some(
            "Mit p=none ändert sich an der Zustellung nichts. An die Adresse nach rua= schicken Postfach-Anbieter \
             Sammelberichte (technische Mails); sie lässt sich im Wert ändern.",
        ),
    });
    mx.optional = true;
    let records = vec![spf, dkim, dmarc, mx];
    if dns.trustworthy().await {
        records
    } else {
        records.into_iter().map(Record::not_asked).collect()
    }
}

/// The DNS entries of a domain that is prepared for a sender that does not exist yet and without any mail server.
pub async fn prepared_sender_records(server: Option<SocketAddr>, domain: &str) -> Vec<Record> {
    let dns = Lookup::new(server);
    let (spf, dkim, dmarc, mut mx) = tokio::join!(
        spf(&dns, domain, &[]),
        dkim(&dns, domain, None),
        dmarc(&dns, domain),
        mx(&dns, domain)
    );
    mx.optional = true;
    let records = vec![spf, dkim, dmarc, mx];
    if dns.trustworthy().await {
        records
    } else {
        records.into_iter().map(Record::not_asked).collect()
    }
}

/// Does `host` lead to this newsletter system (`system`: its own host name or address)? Needed for the address in
/// mails: a CNAME to it, or any record that ends at the same addresses.
pub async fn link_record(server: Option<SocketAddr>, host: &str, system: &str) -> Record {
    const TITLE: &str = "Adresse in E-Mails";
    let system = system.trim_start_matches('[').trim_end_matches(']');
    let kind = match system.parse::<IpAddr>() {
        Ok(IpAddr::V4(_)) => "A",
        Ok(IpAddr::V6(_)) => "AAAA",
        Err(_) => "CNAME",
    };
    let entry = Entry {
        kind,
        name: host.to_string(),
        value: Some(system.to_string()),
        hint: Some(
            "Danach braucht die Adresse noch ein Zertifikat beim Server (macht der Betreiber).",
        ),
    };
    let dns = Lookup::new(server);
    let done = |status, message: String, found| {
        record("cname", TITLE, status, message, found, Some(entry))
    };
    if !dns.trustworthy().await {
        return done(Status::Unknown, NOT_ASKED.into(), vec![]);
    }
    let Ok(alias) = dns.ask(host, RecordType::CNAME).await else {
        return done(Status::Unknown, NOT_ASKED.into(), vec![]);
    };
    if alias.iter().any(|a| a.eq_ignore_ascii_case(system)) {
        return done(
            Status::Ok,
            "Die Adresse zeigt auf das Newsletter-System.".into(),
            alias,
        );
    }
    let Ok(here) = dns.addresses(host).await else {
        return done(Status::Unknown, NOT_ASKED.into(), vec![]);
    };
    let there = match system.parse::<IpAddr>() {
        Ok(ip) => vec![ip.to_string()],
        Err(_) => dns.addresses(system).await.unwrap_or_default(),
    };
    if here.iter().any(|a| there.contains(a)) {
        return done(
            Status::Ok,
            "Die Adresse zeigt auf den Server des Newsletter-Systems.".into(),
            here,
        );
    }
    let found = if alias.is_empty() { here } else { alias };
    if found.is_empty() {
        done(Status::Missing, "Der Eintrag fehlt noch.".into(), found)
    } else if there.is_empty() && found.iter().all(|f| f.parse::<IpAddr>().is_ok()) {
        done(
            Status::Unknown,
            "Die Adresse hat einen Eintrag. Ob er zum Newsletter-System führt, lässt sich von hier nicht sagen.".into(),
            found,
        )
    } else {
        done(
            Status::Failed,
            "Die Adresse zeigt woandershin. Bitte den Eintrag durch den Wert hier ersetzen.".into(),
            found,
        )
    }
}

/// A website needs no entry of its own; this only says whether its name is known at all.
pub async fn website_record(server: Option<SocketAddr>, host: &str) -> Record {
    const TITLE: &str = "Website";
    let dns = Lookup::new(server);
    let entry = Entry {
        kind: "A",
        name: host.to_string(),
        value: None,
        hint: Some(
            "Diesen Eintrag legt der Anbieter Ihrer Website an. Für das Newsletter-System ist nichts weiter nötig.",
        ),
    };
    let done = |status, message: &str, found| {
        record("website", TITLE, status, message, found, Some(entry))
    };
    if !dns.trustworthy().await {
        return done(Status::Unknown, NOT_ASKED, vec![]);
    }
    let (alias, addresses) = tokio::join!(dns.ask(host, RecordType::CNAME), dns.addresses(host));
    let (Ok(alias), Ok(addresses)) = (alias, addresses) else {
        return done(Status::Unknown, NOT_ASKED, vec![]);
    };
    let found: Vec<String> = alias.into_iter().chain(addresses).collect();
    if found.is_empty() {
        done(
            Status::Missing,
            "Unter diesem Namen ist keine Website zu finden.",
            found,
        )
    } else {
        done(
            Status::Ok,
            "Die Website ist unter diesem Namen zu finden.",
            found,
        )
    }
}

/// Is exactly our key published under `selector`?
async fn own_dkim(dns: &Lookup, domain: &str, selector: &str, public_key: &str) -> Record {
    const TITLE: &str = "DKIM: digitale Unterschrift";
    let name = format!("{selector}._domainkey.{domain}");
    let entry = Entry {
        kind: "TXT",
        name: name.clone(),
        value: Some(crate::senders::dkim_value(public_key)),
        hint: Some(
            "Manche Anbieter teilen lange Werte selbst in mehrere Stücke; den Wert trotzdem ganz einfügen.",
        ),
    };
    let published = match dkim_key(dns, &name).await {
        Ok(p) => p,
        Err(()) => {
            return record(
                "dkim",
                TITLE,
                Status::Unknown,
                NOT_ASKED,
                vec![],
                Some(entry),
            );
        }
    };
    let key_of = |r: &str| {
        r.split(';')
            .find_map(|t| {
                t.trim()
                    .strip_prefix("p=")
                    .map(|k| k.split_whitespace().collect::<String>())
            })
            .unwrap_or_default()
    };
    match published {
        None => record(
            "dkim",
            TITLE,
            Status::Missing,
            format!(
                "Unter {name} steht noch kein Schlüssel. Ohne ihn kann kein Empfänger die Unterschrift prüfen, und Mails landen öfter im Spam."
            ),
            vec![],
            Some(entry),
        ),
        Some(found) if key_of(&found) == public_key => record(
            "dkim",
            TITLE,
            Status::Ok,
            "Der Schlüssel des Newslettersystems steht bei der Domain. Mails werden damit unterschrieben.",
            vec![found],
            Some(entry),
        ),
        Some(found) => record(
            "dkim",
            TITLE,
            Status::Failed,
            format!(
                "Unter {name} steht ein anderer Schlüssel. Bitte den Wert durch den unten ersetzen."
            ),
            vec![found],
            Some(entry),
        ),
    }
}

/// Terms that need a lookup; receivers give up after ten (RFC 7208, 4.6.4).
const SPF_LOOKUPS: u8 = 10;

/// Whether `record` lets `ip` send for `domain`, read as a receiver would but without a message: macros, `exists` and
/// `ptr` cannot be judged here. `true` only when the record provably names the address.
fn spf_passes<'a>(
    dns: &'a Lookup,
    domain: &'a str,
    record: &'a str,
    ip: IpAddr,
    left: &'a mut u8,
) -> BoxFuture<'a, bool> {
    Box::pin(async move {
        let mut redirect = None;
        for term in record.split_whitespace().skip(1) {
            let term = term.to_ascii_lowercase();
            if let Some(target) = term.strip_prefix("redirect=") {
                redirect = Some(target.to_string());
                continue;
            }
            if term.contains('=') {
                continue;
            }
            let (pass, mechanism) = match term.as_bytes().first() {
                Some(b'+') => (true, &term[1..]),
                Some(b'-' | b'~' | b'?') => (false, &term[1..]),
                _ => (true, term.as_str()),
            };
            match spf_matches(dns, domain, mechanism, ip, left).await {
                Some(true) => return pass,
                Some(false) => {}
                // Unknown whether it applies: that only matters if it would reject.
                None if pass => {}
                None => return false,
            }
        }
        match redirect {
            Some(target) => spf_include(dns, &target, ip, left).await.unwrap_or(false),
            None => false,
        }
    })
}

/// Reads the record of another domain (`include`, `redirect`); `None` if that is not possible.
async fn spf_include(dns: &Lookup, domain: &str, ip: IpAddr, left: &mut u8) -> Option<bool> {
    *left = left.checked_sub(1)?;
    match dns.txt(domain, "v=spf1").await.ok()?.as_slice() {
        [one] => Some(spf_passes(dns, domain, one, ip, left).await),
        _ => None,
    }
}

/// Whether one mechanism applies to `ip`; `None` if that cannot be told from here.
async fn spf_matches(
    dns: &Lookup,
    domain: &str,
    mechanism: &str,
    ip: IpAddr,
    left: &mut u8,
) -> Option<bool> {
    let split = mechanism.find([':', '/']).unwrap_or(mechanism.len());
    let (name, argument) = mechanism.split_at(split);
    let argument = argument.strip_prefix(':').unwrap_or(argument);
    if argument.contains('%') {
        return None;
    }
    match name {
        "all" => Some(true),
        "ip4" | "ip6" => {
            let (network, length) = match argument.split_once('/') {
                Some((network, length)) => (network, Some(length)),
                None => (argument, None),
            };
            in_network(ip, network.parse().ok()?, length)
        }
        "include" => spf_include(dns, argument, ip, left).await,
        "a" | "mx" => {
            *left = left.checked_sub(1)?;
            // `a:host/24//64`: the length for IPv4 after one slash, for IPv6 after two.
            let (rest, six) = match argument.split_once("//") {
                Some((rest, six)) => (rest, Some(six)),
                None => (argument, None),
            };
            let (host, four) = match rest.split_once('/') {
                Some((host, four)) => (host, Some(four)),
                None => (rest, None),
            };
            let host = if host.is_empty() { domain } else { host };
            let hosts = if name == "a" {
                vec![host.to_string()]
            } else {
                let found = dns.ask(host, RecordType::MX).await.ok()?;
                found
                    .iter()
                    .filter_map(|mx| mx.split_once(' ').map(|(_, host)| host.to_string()))
                    .take(usize::from(SPF_LOOKUPS))
                    .collect()
            };
            let (kind, length) = match ip {
                IpAddr::V4(_) => (RecordType::A, four),
                IpAddr::V6(_) => (RecordType::AAAA, six),
            };
            for host in hosts {
                for address in dns.ask(&host, kind).await.ok()? {
                    if in_network(ip, address.parse().ok()?, length)? {
                        return Some(true);
                    }
                }
            }
            Some(false)
        }
        _ => None,
    }
}

fn in_network(ip: IpAddr, network: IpAddr, length: Option<&str>) -> Option<bool> {
    let (ip, network, bits) = match (ip, network) {
        (IpAddr::V4(a), IpAddr::V4(b)) => (u128::from(u32::from(a)), u128::from(u32::from(b)), 32),
        (IpAddr::V6(a), IpAddr::V6(b)) => (u128::from(a), u128::from(b), 128),
        _ => return Some(false),
    };
    let length: u32 = match length {
        Some(l) => l.parse().ok().filter(|l| *l <= bits)?,
        None => bits,
    };
    Some(length == 0 || ip >> (bits - length) == network >> (bits - length))
}

/// No term could ever let anybody send: only rejections.
fn allows_nobody(record: &str) -> bool {
    let mut terms = record.split_whitespace().skip(1).peekable();
    terms.peek().is_some()
        && terms.all(|t| t.starts_with(['-', '~']) || t.to_ascii_lowercase().starts_with("exp="))
}

async fn spf(dns: &Lookup, domain: &str, outgoing: &[IpAddr]) -> Record {
    const TITLE: &str = "SPF: wer für die Domain senden darf";
    let entry = |hint| Entry {
        kind: "TXT",
        name: domain.to_string(),
        value: None,
        hint: Some(hint),
    };
    const NEW: &str = "Den Wert nennt der Mail-Anbieter (Stichwort „SPF“). Er beginnt mit v=spf1. Je Domain nur ein solcher Eintrag.";
    const EXTEND: &str = "Die Angabe des Mail-Anbieters (Stichwort „SPF“, meist include:…) gehört in den vorhandenen \
         Eintrag vor dessen Schluss (meist „~all“), nicht in einen zweiten. Betreiben Sie den Mailserver selbst, \
         genügt „a:“ mit seinem Servernamen.";
    let found = match dns.txt(domain, "v=spf1").await {
        Ok(f) => f,
        Err(()) => return record("spf", TITLE, Status::Unknown, NOT_ASKED, vec![], None),
    };
    let (status, message, entry) = match found.as_slice() {
        [] => (
            Status::Missing,
            "Kein SPF-Eintrag. Empfänger können nicht prüfen, ob der Mailserver für diese Domain senden darf.",
            Some(entry(NEW)),
        ),
        [one] if one.split_whitespace().any(lets_everybody_send) => (
            Status::Warning,
            "Der Eintrag erlaubt jedem Server, für diese Domain zu senden. Am Ende „+all“ durch „~all“ ersetzen.",
            Some(entry(EXTEND)),
        ),
        [one] if allows_nobody(one) => (
            Status::Failed,
            "Der Eintrag erlaubt keinem Server, für diese Domain zu senden. Mails mit dieser Absenderadresse werden \
             abgewiesen oder landen im Spam.",
            Some(entry(EXTEND)),
        ),
        [one] => {
            let mut allowed = false;
            for ip in outgoing {
                let mut left = SPF_LOOKUPS;
                if spf_passes(dns, domain, one, *ip, &mut left).await {
                    allowed = true;
                    break;
                }
            }
            if allowed {
                (
                    Status::Ok,
                    "Der Eintrag erlaubt die Adresse des Mailservers.",
                    None,
                )
            } else {
                (
                    Status::Unknown,
                    "Ein Eintrag ist da, aber er erlaubt die Adresse des Mailservers nicht ausdrücklich. Das kann \
                     trotzdem stimmen, denn viele Anbieter verschicken über andere Adressen. Gewissheit gibt eine \
                     Test-Mail: In ihren Kopfzeilen steht dann „spf=pass“.",
                    Some(entry(EXTEND)),
                )
            }
        }
        _ => (
            Status::Warning,
            "Mehrere SPF-Einträge. Erlaubt ist nur einer, sonst werten Empfänger das als Fehler. Bitte zu einem \
             zusammenfassen.",
            Some(entry(NEW)),
        ),
    };
    record("spf", TITLE, status, message, found, entry)
}

/// The public key published under `name`, if there is a usable one (`p=` not empty).
async fn dkim_key(dns: &Lookup, name: &str) -> Result<Option<String>, ()> {
    let all = dns.ask(name, RecordType::TXT).await?;
    Ok(all.into_iter().find(|r| {
        r.split(';')
            .any(|tag| tag.trim().strip_prefix("p=").is_some_and(|k| !k.is_empty()))
    }))
}

async fn dkim(dns: &Lookup, domain: &str, selector: Option<&str>) -> Record {
    const TITLE: &str = "DKIM: digitale Unterschrift";
    const HINT: &str = "Namen und Wert nennt der Mail-Anbieter (Stichwort „DKIM“). Manche verlangen statt TXT die Art \
         „CNAME“, also einen Verweis auf einen anderen Namen.";
    let entry = |selector: &str| Entry {
        kind: "TXT",
        name: format!("{selector}._domainkey.{domain}"),
        value: None,
        hint: Some(HINT),
    };
    let mut asked = false;
    let names: Vec<&str> = match selector {
        Some(s) => vec![s],
        None => COMMON_SELECTORS.to_vec(),
    };
    let lookups = names.iter().map(|s| async move {
        let name = format!("{s}._domainkey.{domain}");
        (name.clone(), dkim_key(dns, &name).await)
    });
    for (name, key) in futures_util::future::join_all(lookups).await {
        match key {
            Ok(Some(key)) => {
                let mut found = record(
                    "dkim",
                    TITLE,
                    Status::Ok,
                    format!("Schlüssel gefunden unter {name}."),
                    vec![key],
                    None,
                );
                found.found_at = Some(name);
                return found;
            }
            Ok(None) => asked = true,
            Err(()) => {}
        }
    }
    if !asked {
        // With the provider's selector the name to enter is known even when DNS did not answer.
        return record(
            "dkim",
            TITLE,
            Status::Unknown,
            NOT_ASKED,
            vec![],
            selector.map(entry),
        );
    }
    match selector {
        Some(s) => record(
            "dkim",
            TITLE,
            Status::Missing,
            format!("Unter {s}._domainkey.{domain} steht kein Schlüssel."),
            vec![],
            Some(entry(s)),
        ),
        // No entry without the selector: its name would be a placeholder nobody can enter.
        None => record(
            "dkim",
            TITLE,
            Status::Unknown,
            "Unter den üblichen Namen wurde kein Schlüssel gefunden. Es kann trotzdem einen geben: Der Mail-Anbieter \
             nennt Namen und Wert des Eintrags (Stichwort „DKIM“). Der erste Teil des Namens ist der „Selector“: ihn \
             unten eintragen und noch einmal prüfen.",
            vec![],
            None,
        ),
    }
}

async fn dmarc(dns: &Lookup, domain: &str) -> Record {
    const TITLE: &str = "DMARC: Umgang mit ungeprüften Mails";
    // A subdomain without its own entry inherits the one of the domain above.
    let mut at = domain;
    let (found, from) = loop {
        match dns.txt(&format!("_dmarc.{at}"), "v=dmarc1").await {
            Err(()) => return record("dmarc", TITLE, Status::Unknown, NOT_ASKED, vec![], None),
            Ok(f) if !f.is_empty() => break (f, at),
            Ok(_) => match at.split_once('.') {
                Some((_, parent)) if parent.contains('.') => at = parent,
                _ => break (vec![], at),
            },
        }
    };
    let entry = Entry {
        kind: "TXT",
        name: format!("_dmarc.{domain}"),
        value: Some("v=DMARC1; p=none".into()),
        hint: Some(
            "Mit p=none ändert sich an der Zustellung nichts; strenger geht später, wenn alles stimmt.",
        ),
    };
    match found.len() {
        0 => record(
            "dmarc",
            TITLE,
            Status::Missing,
            "Kein DMARC-Eintrag. Große Postfach-Anbieter verlangen ihn für Newsletter.",
            found,
            Some(entry),
        ),
        1 => {
            let message = if from == domain {
                "DMARC-Eintrag vorhanden.".to_string()
            } else {
                format!("DMARC-Eintrag vorhanden, er gilt von {from} aus mit.")
            };
            record("dmarc", TITLE, Status::Ok, message, found, None)
        }
        _ => record(
            "dmarc",
            TITLE,
            Status::Warning,
            "Mehrere DMARC-Einträge. Empfänger ignorieren dann alle; bitte nur einen behalten.",
            found,
            None,
        ),
    }
}

async fn mx(dns: &Lookup, domain: &str) -> Record {
    const TITLE: &str = "MX: Empfang von Antworten";
    let mut found = match dns.ask(domain, RecordType::MX).await {
        Ok(f) => f,
        Err(()) => return record("mx", TITLE, Status::Unknown, NOT_ASKED, vec![], None),
    };
    // "0 ." declares that the domain takes no mail.
    found.retain(|r| r.split_once(' ').is_some_and(|(_, host)| !host.is_empty()));
    if found.is_empty() {
        return record(
            "mx",
            TITLE,
            Status::Missing,
            "Die Domain nimmt keine Mails an: Antworten auf den Newsletter kämen nicht an.",
            found,
            Some(Entry {
                kind: "MX",
                name: domain.to_string(),
                value: None,
                hint: Some("Den Wert nennt der Anbieter des Postfachs (Stichwort „MX“)."),
            }),
        );
    }
    found.sort_by_key(|r| r.split_once(' ').and_then(|(p, _)| p.parse::<u16>().ok()));
    record(
        "mx",
        TITLE,
        Status::Ok,
        "Die Domain kann Antworten empfangen.",
        found,
        None,
    )
}

fn word(s: Status) -> &'static str {
    match s {
        Status::Ok => "in Ordnung",
        Status::Warning => "prüfen",
        Status::Failed => "falsch",
        Status::Missing => "fehlt",
        Status::Unknown => "offen",
        Status::Skipped => "übersprungen",
    }
}

impl Domain {
    /// The DNS entries as plain text for the assistant.
    pub fn text(&self) -> String {
        let mut out = format!("DNS-Einträge von {}:\n", self.domain);
        for r in &self.records {
            out.push_str(&format!(
                "- {}: {}{}. {}",
                r.title,
                if r.optional && r.status == Status::Skipped {
                    "nicht nötig"
                } else {
                    word(r.status)
                },
                if r.optional && r.status != Status::Skipped {
                    " (freiwillig)"
                } else {
                    ""
                },
                r.message
            ));
            for f in &r.found {
                out.push_str(&format!(" Jetzt bei der Domain: {f}"));
            }
            if let Some(e) = &r.entry {
                out.push_str(&format!(" Eintrag: {} {}", e.kind, e.name));
                if let Some(v) = &e.value {
                    out.push_str(&format!(" = {v}"));
                }
                if let Some(h) = e.hint {
                    out.push_str(&format!(" ({h})"));
                }
            }
            out.push('\n');
        }
        out
    }
}

impl Report {
    /// The same report as plain text for the assistant.
    pub fn text(&self, name: &str) -> String {
        let word = |s: Status| match s {
            Status::Ok => "in Ordnung",
            Status::Warning => "prüfen",
            Status::Failed => "fehlgeschlagen",
            Status::Missing => "fehlt",
            Status::Unknown => "offen",
            Status::Skipped => "übersprungen",
        };
        let mut out = format!(
            "„{name}“: Verbindung {}.\n",
            if self.ok {
                "in Ordnung"
            } else {
                "fehlgeschlagen"
            }
        );
        for s in &self.steps {
            out.push_str(&format!("- {}: {}", s.title, word(s.status)));
            for d in &s.details {
                out.push_str(&format!(". {d}"));
            }
            if let Some(p) = &s.problem {
                out.push_str(&format!(". {} {}", p.message, p.advice));
            }
            out.push('\n');
        }
        out
    }
}

#[cfg(test)]
mod spf_tests {
    use super::{spf_term, spf_value};

    #[test]
    fn the_offered_spf_value_never_lets_everybody_send() {
        for present in ["v=spf1 +all", "v=spf1 all", "v=spf1 +ALL mx"] {
            assert_eq!(
                spf_value(Some(present), "a:mail.example.test"),
                "v=spf1 a:mail.example.test ~all",
                "{present}"
            );
        }
        assert_eq!(
            spf_value(
                Some("v=spf1 a:mail.example.test +all"),
                "a:mail.example.test"
            ),
            "v=spf1 a:mail.example.test ~all"
        );
    }

    #[test]
    fn known_providers_get_their_include_others_the_host() {
        assert_eq!(
            spf_term("smtp.office365.com"),
            "include:spf.protection.outlook.com"
        );
        assert_eq!(spf_term("mail.example.test"), "a:mail.example.test");
    }

    #[test]
    fn a_server_entered_as_ip_address_gets_ip4_or_ip6() {
        assert_eq!(spf_term("192.0.2.10"), "ip4:192.0.2.10");
        assert_eq!(spf_term("2001:db8::25"), "ip6:2001:db8::25");
        assert_eq!(spf_term("[2001:db8::25]"), "ip6:2001:db8::25");
    }

    #[test]
    fn a_present_record_is_extended_before_its_end_never_doubled() {
        assert_eq!(
            spf_value(None, "a:mail.example.test"),
            "v=spf1 a:mail.example.test ~all"
        );
        assert_eq!(
            spf_value(Some("v=spf1 mx -all"), "a:mail.example.test"),
            "v=spf1 mx a:mail.example.test -all"
        );
        assert_eq!(
            spf_value(
                Some("v=spf1 a:mail.example.test ~all"),
                "a:mail.example.test"
            ),
            "v=spf1 a:mail.example.test ~all"
        );
        assert_eq!(
            spf_value(
                Some("v=spf1 redirect=_spf.example.test"),
                "a:x.example.test"
            ),
            "v=spf1 a:x.example.test redirect=_spf.example.test"
        );
    }
}
