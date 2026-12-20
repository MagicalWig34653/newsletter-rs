//! Checks one mail server without sending a message: the SMTP conversation step by step and the DNS records of the
//! sender domain (card 535C313E). The administration and the assistant show the same report.

use crate::config::SmtpTls;
use crate::installation::Installation;
use crate::mailserver::{Mailserver, ziel_aufloesen};
use crate::schluessel::Schluessel;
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
    pub dns: Domain,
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

/// Runs both checks. `show_access`: host, port, address and user name may appear in the report; without it (customers
/// on a shared server) they stay hidden.
pub async fn check(
    server: &Mailserver,
    key: &Schluessel,
    installation: &Installation,
    show_access: bool,
    selector: Option<&str>,
) -> Report {
    let started = Instant::now();
    let domain = server
        .absender_adresse
        .rsplit('@')
        .next()
        .unwrap_or_default()
        .trim_end_matches('.')
        .to_ascii_lowercase();
    let (mut steps, records) = tokio::join!(
        connection(server, key, installation, show_access),
        records(installation.check_dns_server(), &domain, selector),
    );
    if !show_access {
        leave_to_operator(&mut steps);
    }
    Report {
        ok: steps.iter().all(|s| s.status != Status::Failed),
        duration_ms: millis(started),
        steps,
        dns: Domain { domain, records },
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
    key: &Schluessel,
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
        let password = server
            .passwort
            .as_ref()
            .and_then(|p| key.entschluesseln(p).ok());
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

/// TXT and MX lookups; `Err` means "could not ask", an empty list "there is nothing".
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

    async fn txt(&self, name: &str, starts: &str) -> Result<Vec<String>, ()> {
        let mut all = self.ask(name, RecordType::TXT).await?;
        all.retain(|r| r.to_ascii_lowercase().starts_with(starts));
        Ok(all)
    }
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
    }
}

const NOT_ASKED: &str =
    "Die Domain ließ sich gerade nicht abfragen. Bitte in ein paar Minuten noch einmal prüfen.";

async fn records(server: Option<SocketAddr>, domain: &str, selector: Option<&str>) -> Vec<Record> {
    let dns = Lookup::new(server);
    let (spf, dkim, dmarc, mx) = tokio::join!(
        spf(&dns, domain),
        dkim(&dns, domain, selector),
        dmarc(&dns, domain),
        mx(&dns, domain)
    );
    vec![spf, dkim, dmarc, mx]
}

async fn spf(dns: &Lookup, domain: &str) -> Record {
    const TITLE: &str = "SPF: wer für die Domain senden darf";
    let entry = || Entry {
        kind: "TXT",
        name: domain.to_string(),
        value: None,
        hint: Some(
            "Den Wert nennt der Mail-Anbieter (Stichwort „SPF“). Er beginnt mit v=spf1. Je Domain nur ein solcher \
             Eintrag.",
        ),
    };
    let found = match dns.txt(domain, "v=spf1").await {
        Ok(f) => f,
        Err(()) => return record("spf", TITLE, Status::Unknown, NOT_ASKED, vec![], None),
    };
    let (status, message, entry) = match found.as_slice() {
        [] => (
            Status::Missing,
            "Kein SPF-Eintrag. Empfänger können nicht prüfen, ob der Mailserver für diese Domain senden darf.",
            Some(entry()),
        ),
        [one] if one.split_whitespace().any(|w| w == "+all" || w == "all") => (
            Status::Warning,
            "Der Eintrag erlaubt jedem Server, für diese Domain zu senden. Am Ende „+all“ durch „~all“ ersetzen.",
            Some(entry()),
        ),
        [_] => (
            Status::Ok,
            "SPF-Eintrag vorhanden. Ob er den Mailserver erlaubt, mit der Vorgabe des Mail-Anbieters vergleichen.",
            None,
        ),
        _ => (
            Status::Warning,
            "Mehrere SPF-Einträge. Erlaubt ist nur einer, sonst werten Empfänger das als Fehler. Bitte zu einem \
             zusammenfassen.",
            Some(entry()),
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
    const HINT: &str = "Namen und Wert nennt der Mail-Anbieter (Stichwort „DKIM“). Manche verlangen statt TXT einen \
         CNAME-Eintrag.";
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
                return record(
                    "dkim",
                    TITLE,
                    Status::Ok,
                    format!("Schlüssel gefunden unter {name}."),
                    vec![key],
                    None,
                );
            }
            Ok(None) => asked = true,
            Err(()) => {}
        }
    }
    if !asked {
        return record("dkim", TITLE, Status::Unknown, NOT_ASKED, vec![], None);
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
        None => record(
            "dkim",
            TITLE,
            Status::Unknown,
            "Unter den üblichen Namen wurde kein Schlüssel gefunden. Es kann trotzdem einen geben: den Selector des \
             Mail-Anbieters eintragen und noch einmal prüfen.",
            vec![],
            Some(entry("<selector>")),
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
        out.push_str(&format!("DNS-Einträge von {}:\n", self.dns.domain));
        for r in &self.dns.records {
            out.push_str(&format!("- {}: {}. {}", r.title, word(r.status), r.message));
            for f in &r.found {
                out.push_str(&format!(" Vorhanden: {f}"));
            }
            if let Some(e) = &r.entry {
                out.push_str(&format!(" Einzutragen: {} {}", e.kind, e.name));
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
