//! Can the domain of a new address take mail at all? (card 103686A2)
//!
//! MX, otherwise A or AAAA (RFC 5321); a null MX (RFC 7505) says no. Only the domain is asked about, never the single
//! mailbox at somebody else's mail server. In doubt the address is accepted: a check that cannot be answered must never
//! keep a real signup out.

use hickory_resolver::config::{ConnectionConfig, NameServerConfig, ResolveHosts, ResolverConfig};
use hickory_resolver::net::runtime::TokioRuntimeProvider;
use hickory_resolver::proto::rr::{RData, RecordType};
use hickory_resolver::{Resolver, TokioResolver};
use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::{Mutex, PoisonError, RwLock};
use std::time::{Duration, Instant};
use tokio::sync::Semaphore;

/// Longest a person waits for the answer, including the wait for a free slot.
const LIMIT: Duration = Duration::from_secs(2);
/// Domains asked about at the same time, over the whole program.
const SLOTS: usize = 16;
/// Domains remembered; when full the memory starts over.
const REMEMBERED: usize = 5000;

/// What DNS says about a domain.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// Takes mail, or nothing speaks against it.
    Accepts,
    /// No clear answer: accepted, and asked again soon.
    Unclear,
    NoSuchDomain,
    /// Null MX, or neither a mail server nor an address.
    NoMail,
}

impl Verdict {
    pub fn refuses(self) -> bool {
        matches!(self, Verdict::NoSuchDomain | Verdict::NoMail)
    }

    /// How long the answer counts: somebody who just fixed their DNS does not wait long.
    fn kept(self) -> Duration {
        Duration::from_secs(match self {
            Verdict::Accepts => 600,
            Verdict::Unclear => 30,
            Verdict::NoSuchDomain | Verdict::NoMail => 60,
        })
    }

    /// The sentence about `domain`; `None` if nothing speaks against it.
    pub fn sentence(self, domain: &str) -> Option<String> {
        match self {
            Verdict::NoSuchDomain => Some(format!("Die Domain {domain} gibt es nicht.")),
            Verdict::NoMail => Some(format!("Die Domain {domain} nimmt keine E-Mails an.")),
            Verdict::Accepts | Verdict::Unclear => None,
        }
    }
}

/// Asks DNS about the domain of an address before it is stored. Without [`start`](Self::start) or
/// [`use_server`](Self::use_server) it asks nothing and accepts everything.
pub struct DomainCheck {
    resolver: RwLock<Option<TokioResolver>>,
    memory: Mutex<HashMap<String, (Verdict, Instant)>>,
    slots: Semaphore,
}

impl Default for DomainCheck {
    fn default() -> Self {
        DomainCheck {
            resolver: RwLock::new(None),
            memory: Mutex::default(),
            slots: Semaphore::new(SLOTS),
        }
    }
}

impl std::fmt::Debug for DomainCheck {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("DomainCheck")
    }
}

impl DomainCheck {
    /// Turns the check on as the program does at its start: the shipped program asks the system's resolver, the E2E
    /// build only the fake DNS of a test (`NEWSLETTER_DNS_SERVER`) and never the internet.
    pub fn start(&self, test_server: Option<SocketAddr>) {
        if let Some(server) = test_server {
            self.use_server(server);
        } else if !cfg!(feature = "e2e") {
            match Resolver::builder_tokio() {
                Ok(builder) => self.set(builder),
                Err(e) => tracing::warn!("Domain check is off, no system resolver: {e}"),
            }
        }
    }

    /// Whether anything is asked at all.
    pub fn is_on(&self) -> bool {
        self.resolver
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .is_some()
    }

    /// Ask this DNS server.
    pub fn use_server(&self, server: SocketAddr) {
        let mut udp = ConnectionConfig::udp();
        udp.port = server.port();
        let name_server = NameServerConfig::new(server.ip(), true, vec![udp]);
        let mut builder = Resolver::builder_with_config(
            ResolverConfig::from_name_servers(vec![name_server]),
            TokioRuntimeProvider::default(),
        );
        builder.options_mut().use_hosts_file = ResolveHosts::Never;
        self.set(builder);
    }

    fn set(&self, mut builder: hickory_resolver::ResolverBuilder<TokioRuntimeProvider>) {
        let options = builder.options_mut();
        options.timeout = Duration::from_secs(1);
        options.attempts = 2;
        // Answers are remembered here, per domain.
        options.cache_size = 0;
        match builder.build() {
            Ok(resolver) => {
                *self
                    .resolver
                    .write()
                    .unwrap_or_else(PoisonError::into_inner) = Some(resolver);
            }
            Err(e) => tracing::warn!("Domain check is off: {e}"),
        }
    }

    /// The message for the person if the domain of `address` (in normal form) cannot take mail; `typed` is the address
    /// as entered, so that the message shows the domain in the person's spelling.
    pub async fn refusal(&self, address: &str, typed: &str) -> Option<String> {
        let domain = domain_of(address)?;
        let verdict = self.verdict(domain).await;
        let shown = domain_of(typed.trim()).unwrap_or(domain);
        let sentence = verdict.sentence(shown)?;
        Some(match verdict {
            Verdict::NoSuchDomain => format!("{sentence} Bitte die Schreibweise prüfen."),
            _ => sentence,
        })
    }

    /// What DNS says about `domain` (ASCII form).
    pub async fn verdict(&self, domain: &str) -> Verdict {
        let domain = domain.to_ascii_lowercase();
        // Reserved for tests (RFC 6761): never in public DNS, and what test installations use.
        if domain == "test" || domain.ends_with(".test") {
            return Verdict::Accepts;
        }
        let resolver = self
            .resolver
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        let Some(resolver) = resolver else {
            return Verdict::Accepts;
        };
        if let Some((verdict, until)) = self.memory().get(&domain)
            && Instant::now() < *until
        {
            return *verdict;
        }
        let answer = tokio::time::timeout(LIMIT, async {
            let _slot = self.slots.acquire().await.ok()?;
            Some(ask(&resolver, &domain).await)
        })
        .await;
        let verdict = match answer {
            Ok(Some(verdict)) => verdict,
            _ => Verdict::Unclear,
        };
        let mut memory = self.memory();
        if memory.len() >= REMEMBERED {
            memory.clear();
        }
        memory.insert(domain, (verdict, Instant::now() + verdict.kept()));
        verdict
    }

    fn memory(&self) -> std::sync::MutexGuard<'_, HashMap<String, (Verdict, Instant)>> {
        self.memory.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

fn domain_of(address: &str) -> Option<&str> {
    address
        .rsplit_once('@')
        .map(|(_, domain)| domain)
        .filter(|domain| !domain.is_empty())
}

async fn ask(resolver: &TokioResolver, domain: &str) -> Verdict {
    // The trailing dot keeps the search domains of the machine out.
    let name = format!("{domain}.");
    match resolver.lookup(name.clone(), RecordType::MX).await {
        Ok(found) => {
            let mut servers = found
                .answers()
                .iter()
                .filter_map(|record| match &record.data {
                    RData::MX(mx) => Some(mx.exchange.is_root()),
                    _ => None,
                })
                .peekable();
            if servers.peek().is_some() {
                // "0 ." alone: the domain takes no mail (RFC 7505).
                return if servers.all(|root| root) {
                    Verdict::NoMail
                } else {
                    Verdict::Accepts
                };
            }
        }
        Err(e) if e.is_nx_domain() => return Verdict::NoSuchDomain,
        Err(e) if e.is_no_records_found() => {}
        Err(_) => return Verdict::Unclear,
    }
    // Without MX the address of the domain itself takes the mail.
    let (four, six) = tokio::join!(
        resolver.lookup(name.clone(), RecordType::A),
        resolver.lookup(name, RecordType::AAAA)
    );
    let mut none = 0;
    for answer in [four, six] {
        match answer {
            Ok(found)
                if found
                    .answers()
                    .iter()
                    .any(|r| matches!(r.data, RData::A(_) | RData::AAAA(_))) =>
            {
                return Verdict::Accepts;
            }
            Err(e) if e.is_no_records_found() => none += 1,
            _ => {}
        }
    }
    if none == 2 {
        Verdict::NoMail
    } else {
        Verdict::Unclear
    }
}
