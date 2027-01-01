//! Domain cards on „Domains & Website“ (card 3E4351D2, concept `docs/konzept/domains-and-website.md`): every domain a
//! newsletter uses or prepares, with the DNS entries to enter and whether they are there. What uses a domain is not
//! stored, it follows from the sender, the address in mails and the forms; the table holds what was added by hand
//! and the last result. All DNS questions are those of [`crate::mail_check`], there is no second check.

use crate::installation::Installation;
use crate::link_address::{MODE_SUBDOMAIN, MODE_WEBSITE};
use crate::mail_check::{self, DkimCheck, Record, Status};
use crate::senders::{Sender, ascii_domain, domain_of};
use crate::store::{Store, StoreError};
use chrono::{DateTime, Duration, NaiveDateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::Arc;

/// Domains added by hand per newsletter; more would only be a way to make the server ask arbitrary names.
const MAX_ADDED: i64 = 50;
/// A domain is checked again after this time.
const DAILY: Duration = Duration::hours(24);
/// How often the background task looks for domains that are due.
pub const INTERVAL: std::time::Duration = std::time::Duration::from_secs(600);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Purpose {
    Sender,
    Links,
    Website,
}

/// State of one entry at the last check.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    Found,
    Missing,
    /// Something else is there than what is needed.
    Wrong,
    /// Present, but with a problem the person should look at.
    Warning,
    /// Cannot be confirmed from here; may still be right.
    Open,
    /// The name service gave no usable answer.
    Unchecked,
    NotNeeded,
}

impl State {
    fn word(self) -> &'static str {
        match self {
            State::Found => "gefunden",
            State::Missing => "fehlt",
            State::Wrong => "falsch",
            State::Warning => "bitte prüfen",
            State::Open => "nicht bestätigt",
            State::Unchecked => "nicht geprüft",
            State::NotNeeded => "nicht nötig",
        }
    }
}

/// One DNS entry of a card, as stored and as shown.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Entry {
    pub id: String,
    pub title: String,
    #[serde(rename = "type")]
    pub kind: String,
    /// The name to enter.
    pub host: String,
    /// `None` if only the provider knows the value (or only the operator may see it).
    pub value: Option<String>,
    /// The signature entry does not exist yet: the key is made when a sender of this domain is added.
    #[serde(default)]
    pub needs_sender: bool,
    pub hint: Option<String>,
    pub message: String,
    pub found: Vec<String>,
    /// Not needed for sending (MX: only for replies).
    pub optional: bool,
    pub state: State,
    /// Only with `unchecked`: what the last answered check said.
    pub last_state: Option<State>,
    pub last_at: Option<DateTime<Utc>>,
    /// The value is made from the mail server's address, which only the operator sees.
    #[serde(default)]
    restricted: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum CardState {
    Ok,
    Missing,
    Open,
    Unchecked,
}

#[derive(Debug, Clone, Serialize)]
pub struct Card {
    pub name: String,
    pub purposes: Vec<Purpose>,
    /// What uses the domain, in words; empty: it can be removed.
    pub uses: Vec<String>,
    pub removable: bool,
    pub state: CardState,
    /// Entries that are missing or wrong.
    pub problems: usize,
    /// A purpose was added since the last check: its entry is not there yet.
    pub stale: bool,
    pub checked_at: Option<DateTime<Utc>>,
    /// The last check in which every question was answered.
    pub succeeded_at: Option<DateTime<Utc>>,
    pub entries: Vec<Entry>,
}

/// Why a domain was not added or removed.
#[derive(Debug)]
pub enum DomainError {
    /// A wrong entry; `field` is `domain` or `purposes`.
    Input {
        field: &'static str,
        message: String,
    },
    Store(StoreError),
}

impl From<StoreError> for DomainError {
    fn from(e: StoreError) -> Self {
        DomainError::Store(e)
    }
}

impl From<sqlx::Error> for DomainError {
    fn from(e: sqlx::Error) -> Self {
        DomainError::Store(e.into())
    }
}

/// What a check needs besides the database.
pub struct Context<'a> {
    pub installation: &'a Installation,
    pub public_url: &'a str,
    /// Values made from a mail server's address are shown to the operator only.
    pub show_access: bool,
}

/// An entered domain: lower case, without scheme, slash or trailing dot; umlauts stay as typed.
pub fn normalize(input: &str) -> Result<String, String> {
    const HELP: &str = "Bitte nur die Domain eintragen, zum Beispiel ihre-praxis.de.";
    let mut d = input.trim().to_lowercase();
    for scheme in ["https://", "http://"] {
        if let Some(rest) = d.strip_prefix(scheme) {
            d = rest.to_string();
        }
    }
    let d = d.trim_end_matches('/').trim_end_matches('.').to_string();
    if d.is_empty() {
        return Err(format!("Die Domain fehlt. {HELP}"));
    }
    if d.contains(['/', '?', '#', ':', '@', '%']) || d.chars().any(char::is_whitespace) {
        return Err(format!("Das ist keine Domain. {HELP}"));
    }
    let ascii = ascii_domain(&d);
    let labels: Vec<&str> = ascii.split('.').collect();
    let label_ok = |l: &&str| {
        !l.is_empty()
            && l.len() <= 63
            && !l.starts_with('-')
            && !l.ends_with('-')
            && l.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
    };
    if ascii.len() > 253
        || labels.len() < 2
        || !labels.iter().all(label_ok)
        || labels
            .last()
            .is_some_and(|l| l.chars().all(|c| c.is_ascii_digit()))
    {
        return Err(format!("Das ist keine gültige Domain. {HELP}"));
    }
    Ok(d)
}

/// What the newsletter uses a domain for.
struct Used {
    name: String,
    purposes: Vec<Purpose>,
    labels: Vec<String>,
}

fn add_use(all: &mut BTreeMap<String, Used>, domain: &str, purpose: Purpose, label: String) {
    // Test and local addresses (`localhost`, an IP address) are no domains.
    let Ok(name) = normalize(domain) else { return };
    let used = all.entry(ascii_domain(&name)).or_insert_with(|| Used {
        name,
        purposes: vec![],
        labels: vec![],
    });
    if !used.purposes.contains(&purpose) {
        used.purposes.push(purpose);
    }
    if !used.labels.contains(&label) {
        used.labels.push(label);
    }
}

fn host_of(url: &str) -> Option<String> {
    url::Url::parse(url).ok()?.host_str().map(String::from)
}

/// Everything of the store's newsletter that uses a domain, by its ASCII form.
async fn uses(st: &Store) -> Result<BTreeMap<String, Used>, StoreError> {
    let mut all = BTreeMap::new();
    if let Some(s) = st.sender_of(st.mandant()).await? {
        add_use(
            &mut all,
            &domain_of(&s.address),
            Purpose::Sender,
            format!("Absender {}", s.address),
        );
    }
    let customer = st.customer().await?;
    let url = customer.link_url.as_deref().unwrap_or_default();
    let mut current = None;
    match customer.link_mode.as_str() {
        MODE_SUBDOMAIN => {
            if let Some(h) = host_of(url) {
                add_use(
                    &mut all,
                    &h,
                    Purpose::Links,
                    "Adresse in E-Mails (auch für Medien)".into(),
                );
                current = Some(h);
            }
        }
        MODE_WEBSITE => {
            if let Some(h) = host_of(url) {
                add_use(
                    &mut all,
                    &h,
                    Purpose::Website,
                    "Adresse in E-Mails (Seite auf Ihrer Website)".into(),
                );
            }
        }
        _ => {}
    }
    for way in st.ways().await? {
        let label = format!("Formular „{}“", way.name);
        if let Some(h) = &way.link_host {
            add_use(&mut all, h, Purpose::Links, label.clone());
        }
        if let Some(h) = way.link_page.as_deref().and_then(host_of) {
            add_use(&mut all, &h, Purpose::Website, label);
        }
    }
    // Earlier addresses in mails: their links still arrive here until they are removed in „Adresse in E-Mails“.
    for host in crate::link_address::hosts(st, st.mandant()).await? {
        if current.as_deref() != Some(host.as_str()) {
            add_use(
                &mut all,
                &host,
                Purpose::Links,
                "Links in früheren E-Mails".into(),
            );
        }
    }
    Ok(all)
}

#[derive(sqlx::FromRow)]
struct Row {
    name_ascii: String,
    name: String,
    for_sender: bool,
    for_links: bool,
    for_website: bool,
    checked_at: Option<NaiveDateTime>,
    succeeded_at: Option<NaiveDateTime>,
    results: Option<String>,
}

impl Row {
    fn purposes(&self) -> Vec<Purpose> {
        [
            (self.for_sender, Purpose::Sender),
            (self.for_links, Purpose::Links),
            (self.for_website, Purpose::Website),
        ]
        .into_iter()
        .filter_map(|(on, p)| on.then_some(p))
        .collect()
    }

    fn entries(&self) -> Vec<Entry> {
        self.results
            .as_deref()
            .and_then(|r| serde_json::from_str(r).ok())
            .unwrap_or_default()
    }
}

async fn rows(st: &Store) -> Result<Vec<Row>, StoreError> {
    Ok(sqlx::query_as(
        "SELECT name_ascii, name, for_sender, for_links, for_website, checked_at, succeeded_at, results \
         FROM domains WHERE customer_id = ?",
    )
    .bind(st.mandant())
    .fetch_all(st.pool())
    .await?)
}

/// The entry ids a purpose needs; with a link address the website needs no line of its own.
fn expected(purposes: &[Purpose]) -> Vec<&'static str> {
    let mut ids = Vec::new();
    if purposes.contains(&Purpose::Sender) {
        ids.extend(["spf", "dkim", "dmarc", "mx"]);
    }
    if purposes.contains(&Purpose::Links) {
        ids.push("cname");
    } else if purposes.contains(&Purpose::Website) {
        ids.push("website");
    }
    ids
}

fn card(row: Option<&Row>, used: Option<&Used>, show_access: bool) -> Option<Card> {
    let mut purposes = row.map(Row::purposes).unwrap_or_default();
    purposes.extend(used.into_iter().flat_map(|u| u.purposes.iter().copied()));
    purposes.sort();
    purposes.dedup();
    // A row that only kept a result of a use that is gone is no domain of this newsletter any more.
    if purposes.is_empty() {
        return None;
    }
    let name = row
        .map(|r| r.name.clone())
        .or_else(|| used.map(|u| u.name.clone()))?;
    let wanted = expected(&purposes);
    let mut entries: Vec<Entry> = row.map(Row::entries).unwrap_or_default();
    entries.retain(|e| wanted.contains(&e.id.as_str()));
    let checked_at = row.and_then(|r| r.checked_at);
    let stale = checked_at.is_some() && wanted.iter().any(|w| entries.iter().all(|e| e.id != *w));
    if !show_access {
        for e in entries
            .iter_mut()
            .filter(|e| e.restricted && e.state != State::Found)
        {
            e.value = None;
            e.hint =
                Some("Den Wert für diesen Eintrag nennt der Betreiber der Installation.".into());
        }
    }
    let needed = || entries.iter().filter(|e| !e.optional);
    let problems = needed()
        .filter(|e| matches!(e.state, State::Missing | State::Wrong | State::Warning))
        .count();
    let state = if problems > 0 {
        CardState::Missing
    } else if stale || entries.is_empty() || needed().any(|e| e.state == State::Unchecked) {
        CardState::Unchecked
    } else if needed().any(|e| e.state == State::Open) {
        CardState::Open
    } else {
        CardState::Ok
    };
    let labels = used.map(|u| u.labels.clone()).unwrap_or_default();
    Some(Card {
        name,
        purposes,
        removable: labels.is_empty(),
        uses: labels,
        state,
        problems,
        stale,
        checked_at: checked_at.map(|t| t.and_utc()),
        succeeded_at: row.and_then(|r| r.succeeded_at).map(|t| t.and_utc()),
        entries,
    })
}

/// The domains of the store's newsletter, used ones first, then by name.
pub async fn cards(st: &Store, show_access: bool) -> Result<Vec<Card>, StoreError> {
    let uses = uses(st).await?;
    let rows = rows(st).await?;
    let mut names: Vec<&str> = uses.keys().map(String::as_str).collect();
    names.extend(
        rows.iter()
            .map(|r| r.name_ascii.as_str())
            .filter(|n| !uses.contains_key(*n)),
    );
    let mut cards: Vec<Card> = names
        .into_iter()
        .filter_map(|n| {
            card(
                rows.iter().find(|r| r.name_ascii == n),
                uses.get(n),
                show_access,
            )
        })
        .collect();
    cards.sort_by(|a, b| (a.removable, &a.name).cmp(&(b.removable, &b.name)));
    Ok(cards)
}

/// The card of one domain of this newsletter; `NotFound` for any other name.
async fn find(st: &Store, name: &str, show_access: bool) -> Result<Card, StoreError> {
    let wanted = ascii_domain(&normalize(name).map_err(|_| StoreError::NotFound)?);
    cards(st, show_access)
        .await?
        .into_iter()
        .find(|c| ascii_domain(&c.name) == wanted)
        .ok_or(StoreError::NotFound)
}

/// Adds a domain to prepare it and checks it right away, so that its entries are there.
pub async fn add(
    st: &Store,
    cx: &Context<'_>,
    input: &str,
    purposes: &[String],
    now: DateTime<Utc>,
) -> Result<Card, DomainError> {
    let wrong = |field, message: String| DomainError::Input { field, message };
    let name = normalize(input).map_err(|m| wrong("domain", m))?;
    let mut chosen = Vec::new();
    for p in purposes {
        chosen.push(match p.as_str() {
            "sender" => Purpose::Sender,
            "links" => Purpose::Links,
            "website" => Purpose::Website,
            _ => {
                return Err(wrong(
                    "purposes",
                    "Wofür: sender (Absender), links (Adresse in E-Mails) oder website.".into(),
                ));
            }
        });
    }
    if chosen.is_empty() {
        return Err(wrong(
            "purposes",
            "Bitte wählen, wofür die Domain gedacht ist.".into(),
        ));
    }
    let ascii = ascii_domain(&name);
    if chosen.contains(&Purpose::Links) {
        if ascii.split('.').count() < 3 {
            return Err(wrong(
                "domain",
                "Für die Adresse in E-Mails braucht es einen eigenen Teil vor der Domain, zum Beispiel \
                 news.ihre-praxis.de."
                    .into(),
            ));
        }
        if ascii == crate::host_routing::system_host(cx.public_url) {
            return Err(wrong(
                "domain",
                "Das ist die Adresse des Newsletter-Systems selbst.".into(),
            ));
        }
    }
    if find(st, &name, false).await.is_ok() {
        return Err(wrong(
            "domain",
            "Diese Domain steht schon in der Liste.".into(),
        ));
    }
    let added: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM domains WHERE customer_id = ? AND (for_sender OR for_links OR for_website)",
    )
    .bind(st.mandant())
    .fetch_one(st.pool())
    .await?;
    if added >= MAX_ADDED {
        return Err(wrong(
            "domain",
            format!(
                "Mehr als {MAX_ADDED} Domains gehen nicht. Bitte eine nicht genutzte entfernen."
            ),
        ));
    }
    sqlx::query(
        "INSERT INTO domains (customer_id, name_ascii, name, for_sender, for_links, for_website) \
         VALUES (?, ?, ?, ?, ?, ?) ON DUPLICATE KEY UPDATE name = VALUES(name), \
         for_sender = VALUES(for_sender), for_links = VALUES(for_links), for_website = VALUES(for_website)",
    )
    .bind(st.mandant())
    .bind(&ascii)
    .bind(&name)
    .bind(chosen.contains(&Purpose::Sender))
    .bind(chosen.contains(&Purpose::Links))
    .bind(chosen.contains(&Purpose::Website))
    .execute(st.pool())
    .await?;
    Ok(check(st, cx, &name, now).await?)
}

/// Takes a domain out of the list, only here, nothing at its provider. Refused while something uses it.
pub async fn remove(st: &Store, name: &str) -> Result<String, StoreError> {
    let card = find(st, name, false).await?;
    if !card.removable {
        return Err(StoreError::State(format!(
            "{} wird noch genutzt: {}. Erst dort ändern, dann lässt sie sich entfernen.",
            card.name,
            card.uses.join(", ")
        )));
    }
    sqlx::query("DELETE FROM domains WHERE customer_id = ? AND name_ascii = ?")
        .bind(st.mandant())
        .bind(ascii_domain(&card.name))
        .execute(st.pool())
        .await?;
    Ok(card.name)
}

/// Checks one domain of this newsletter now and stores the result.
pub async fn check(
    st: &Store,
    cx: &Context<'_>,
    name: &str,
    now: DateTime<Utc>,
) -> Result<Card, StoreError> {
    let card = find(st, name, cx.show_access).await?;
    let ascii = ascii_domain(&card.name);
    let dns = cx.installation.check_dns_server();
    let mut entries = Vec::new();
    if card.purposes.contains(&Purpose::Sender) {
        entries.extend(sender_entries(st, cx, &ascii, now).await?);
    }
    if card.purposes.contains(&Purpose::Links) {
        let system = crate::host_routing::system_host(cx.public_url);
        let record = mail_check::link_record(dns, &ascii, &system).await;
        let mut e = entry(record, &ascii);
        if card.purposes.contains(&Purpose::Sender) && e.kind == "CNAME" {
            e.hint = Some(
                "Neben einem CNAME lässt ein Name keine anderen Einträge zu. Für Absender und Links zugleich \
                 stattdessen einen A-Eintrag auf den Server setzen."
                    .into(),
            );
        }
        entries.push(e);
    } else if card.purposes.contains(&Purpose::Website) {
        entries.push(entry(mail_check::website_record(dns, &ascii).await, &ascii));
    }

    // What could not be asked keeps the last answer beside it, clearly as the earlier one.
    let before: Vec<Entry> = rows(st)
        .await?
        .iter()
        .find(|r| r.name_ascii == ascii)
        .map(Row::entries)
        .unwrap_or_default();
    let succeeded = card.succeeded_at;
    for e in entries.iter_mut().filter(|e| e.state == State::Unchecked) {
        if let Some(old) = before.iter().find(|o| o.id == e.id && o.host == e.host) {
            (e.last_state, e.last_at) = match old.state {
                State::Unchecked => (old.last_state, old.last_at),
                s => (Some(s), succeeded.or(card.checked_at)),
            };
        }
    }
    let at = stamp(now);
    let answered = entries.iter().all(|e| e.state != State::Unchecked);
    let results = serde_json::to_string(&entries)
        .map_err(|e| StoreError::State(format!("Ergebnis nicht speicherbar: {e}")))?;
    sqlx::query(
        "INSERT INTO domains (customer_id, name_ascii, name, checked_at, succeeded_at, results) \
         VALUES (?, ?, ?, ?, ?, ?) ON DUPLICATE KEY UPDATE checked_at = VALUES(checked_at), \
         succeeded_at = COALESCE(VALUES(succeeded_at), succeeded_at), results = VALUES(results)",
    )
    .bind(st.mandant())
    .bind(&ascii)
    .bind(&card.name)
    .bind(at)
    .bind(answered.then_some(at))
    .bind(results)
    .execute(st.pool())
    .await?;
    find(st, name, cx.show_access).await
}

fn stamp(now: DateTime<Utc>) -> NaiveDateTime {
    // The database keeps milliseconds: what is compared later must be what was stored.
    DateTime::from_timestamp_millis(now.timestamp_millis())
        .unwrap_or(now)
        .naive_utc()
}

/// The entries for sending from the domain: of the sender that uses it (the page „Absender“ runs the same check),
/// else of the newsletter's mail server.
async fn sender_entries(
    st: &Store,
    cx: &Context<'_>,
    domain: &str,
    now: DateTime<Utc>,
) -> Result<Vec<Entry>, StoreError> {
    let same = |s: &Sender| ascii_domain(&s.domain()) == domain;
    let own = st.sender_of(st.mandant()).await?;
    let sender = match own.clone().filter(|s| same(s)) {
        Some(s) => Some(s),
        None => st.senders().await?.into_iter().find(same),
    };
    let records = match &sender {
        Some(first) => {
            let mut entries = checked_entries(st, cx, first, domain, now).await?;
            // The card is the only list of DNS entries: it also names what another sender of this domain needs,
            // above all the key that one signs with.
            for other in st.senders().await? {
                if same(&other) && other.id != first.id {
                    for e in checked_entries(st, cx, &other, domain, now).await? {
                        add_other_sender_entry(&mut entries, e, &other.address);
                    }
                }
            }
            return Ok(entries);
        }
        None => match own {
            Some(s) => {
                let server = st.installation_server(s.mail_server_id).await?;
                let term = mail_check::spf_term(&server.host);
                let report_to = format!("postmaster@{domain}");
                let records = mail_check::sender_records(
                    cx.installation,
                    &server,
                    domain,
                    DkimCheck::Provider { selector: None },
                    &report_to,
                    true,
                )
                .await;
                return Ok(records
                    .into_iter()
                    .map(|mut r| {
                        // Without a mailbox of this domain there is nowhere to send the reports to.
                        if r.id == "dmarc"
                            && r.status != Status::Ok
                            && let Some(e) = &mut r.entry
                        {
                            e.value = Some("v=DMARC1; p=none".into());
                            e.hint = Some("Mit p=none ändert sich an der Zustellung nichts.");
                        }
                        entry_of_sender(r, &term, domain)
                    })
                    .map(without_sender)
                    .collect());
            }
            None => {
                mail_check::prepared_sender_records(cx.installation.check_dns_server(), domain)
                    .await
            }
        },
    };
    Ok(records
        .into_iter()
        .map(|r| without_sender(entry_of_sender(r, "include:", domain)))
        .collect())
}

/// No sender uses the domain yet: a missing key is not something the mail provider can name.
fn without_sender(mut e: Entry) -> Entry {
    if e.id == "dkim" && e.value.is_none() && !matches!(e.state, State::Found | State::Unchecked) {
        e.needs_sender = true;
        e.message = "Den Unterschrift-Eintrag erzeugt der Newsletter, sobald ein Absender mit dieser Domain \
                     angelegt ist. Signiert stattdessen Ihr Mail-Anbieter, wählen Sie das beim Absender; dann \
                     nennt der Anbieter Namen und Wert."
            .into();
    }
    e
}

async fn checked_entries(
    st: &Store,
    cx: &Context<'_>,
    sender: &Sender,
    domain: &str,
    now: DateTime<Utc>,
) -> Result<Vec<Entry>, StoreError> {
    let server = st.installation_server(sender.mail_server_id).await?;
    let term = mail_check::spf_term(&server.host);
    let (report, _) = crate::senders::check_dns(st, cx.installation, sender, now, true).await?;
    Ok(report
        .records
        .into_iter()
        .map(|r| entry_of_sender(r, &term, domain))
        .collect())
}

/// Every DKIM name gets its own line. There is one SPF, DMARC and MX line per domain: another sender's replaces it
/// only when that sender still needs something there.
fn add_other_sender_entry(entries: &mut Vec<Entry>, mut entry: Entry, address: &str) {
    let open = |e: &Entry| {
        !e.optional && matches!(e.state, State::Missing | State::Wrong | State::Warning)
    };
    if entry.id == "dkim" {
        if !entries
            .iter()
            .any(|e| e.id == "dkim" && e.host == entry.host)
        {
            entry.title = format!("{} für {address}", entry.title);
            let after = entries.iter().rposition(|e| e.id == "dkim");
            entries.insert(after.map_or(entries.len(), |i| i + 1), entry);
        }
    } else if let Some(listed) = entries.iter_mut().find(|e| e.id == entry.id)
        && !open(listed)
        && open(&entry)
    {
        *listed = entry;
    }
}

fn entry_of_sender(mut record: Record, spf_term: &str, domain: &str) -> Entry {
    let restricted =
        record.id == "spf" && record.status != Status::Ok && !spf_term.starts_with("include:");
    // Without the provider's selector there is no name to enter yet; the line still has to say so.
    if record.id == "dkim" && record.entry.is_none() && record.status != Status::Ok {
        let message = if record.unanswered() {
            record.message.clone()
        } else {
            "Unter den üblichen Namen steht kein Schlüssel. Namen und Wert nennt der Mail-Anbieter; steht ein \
             Absender mit dieser Domain unter „Absender“, wird genau sein Eintrag geprüft."
                .into()
        };
        record.message = message;
        let mut e = entry(record, &format!("<selector>._domainkey.{domain}"));
        e.restricted = restricted;
        return e;
    }
    let fallback = match record.id {
        "dmarc" => format!("_dmarc.{domain}"),
        "dkim" => record
            .found_at
            .clone()
            .unwrap_or_else(|| format!("<selector>._domainkey.{domain}")),
        _ => domain.to_string(),
    };
    let mut e = entry(record, &fallback);
    e.restricted = restricted;
    e
}

fn entry(record: Record, host: &str) -> Entry {
    let state = if record.unanswered() {
        State::Unchecked
    } else {
        match record.status {
            Status::Ok => State::Found,
            Status::Missing => State::Missing,
            Status::Failed => State::Wrong,
            Status::Warning => State::Warning,
            Status::Unknown => State::Open,
            Status::Skipped => State::NotNeeded,
        }
    };
    let kind = match record.id {
        "mx" => "MX",
        "cname" => "CNAME",
        "website" => "A",
        _ => "TXT",
    };
    let (kind, host, value, hint) = match &record.entry {
        Some(e) => (
            e.kind.to_string(),
            e.name.clone(),
            e.value.clone(),
            e.hint.map(String::from),
        ),
        None => (kind.to_string(), host.to_string(), None, None),
    };
    // Without an answer nothing is known about what is there: a value made without it could replace a good entry.
    let (value, hint) = if state == State::Unchecked && matches!(record.id, "spf" | "dmarc" | "mx")
    {
        (None, None)
    } else {
        (value, hint)
    };
    // What is already right needs no value to copy that differs from what is there.
    let value = value.or_else(|| (state == State::Found).then(|| record.found.first().cloned())?);
    Entry {
        id: record.id.into(),
        title: record.title.into(),
        kind,
        host,
        value,
        needs_sender: false,
        hint,
        message: record.message,
        found: record.found,
        optional: record.optional,
        state,
        last_state: None,
        last_at: None,
        restricted: false,
    }
}

/// Nothing is open but keys that are made with a sender.
fn waits_for_sender(card: &Card) -> bool {
    card.entries
        .iter()
        .all(|e| e.optional || e.state != State::Open || e.needs_sender)
}

/// The card as plain text for the assistant.
pub fn text(card: &Card) -> String {
    let state = match card.state {
        CardState::Ok => "eingerichtet".to_string(),
        CardState::Missing if card.problems == 1 => "1 Eintrag fehlt oder ist falsch".into(),
        CardState::Missing => format!("{} Einträge fehlen oder sind falsch", card.problems),
        CardState::Open if waits_for_sender(card) => "wartet auf Absender".into(),
        CardState::Open => "nicht bestätigt".into(),
        CardState::Unchecked => "nicht geprüft".into(),
    };
    let mut out = format!(
        "{}: {state}. {}",
        card.name,
        if card.uses.is_empty() {
            "Wird noch nicht genutzt.".to_string()
        } else {
            format!("Genutzt für: {}.", card.uses.join(", "))
        }
    );
    for e in &card.entries {
        out.push_str(&format!(
            "\n- {} {} {}: {}",
            e.kind,
            e.host,
            e.value
                .as_deref()
                .map(|v| format!("= {v}"))
                .unwrap_or_default(),
            if e.needs_sender {
                "folgt später"
            } else {
                e.state.word()
            }
        ));
        if e.optional {
            out.push_str(" (freiwillig)");
        }
        if let Some(last) = e.last_state {
            out.push_str(&format!(", zuletzt {}", last.word()));
        }
        out.push_str(&format!(". {}", e.message));
        for f in &e.found {
            if Some(f) != e.value.as_ref() {
                out.push_str(&format!(" Jetzt bei der Domain: {f}"));
            }
        }
        if let Some(h) = &e.hint {
            out.push_str(&format!(" ({h})"));
        }
    }
    out
}

/// Sentences for the overview: used domains with an entry missing or wrong, from the last checks.
pub async fn warnings(st: &Store) -> Result<Vec<String>, StoreError> {
    Ok(cards(st, false)
        .await?
        .iter()
        .filter(|c| !c.uses.is_empty() && c.state == CardState::Missing)
        .map(|c| {
            if c.problems == 1 {
                format!(
                    "Bei der Domain {} fehlt ein DNS-Eintrag oder er ist falsch.",
                    c.name
                )
            } else {
                format!(
                    "Bei der Domain {} fehlen {} DNS-Einträge oder sind falsch.",
                    c.name, c.problems
                )
            }
        })
        .collect())
}

/// The daily check: every domain of every active newsletter that was not checked for a day.
pub async fn run_once(
    store: &Store,
    installation: &Installation,
    public_url: &str,
    now: DateTime<Utc>,
) -> Result<(), StoreError> {
    let customers: Vec<u64> =
        sqlx::query_scalar("SELECT id FROM mandanten WHERE archived_at IS NULL ORDER BY id")
            .fetch_all(store.pool())
            .await?;
    let cx = Context {
        installation,
        public_url,
        show_access: true,
    };
    for customer in customers {
        let st = store.fuer(customer);
        for card in cards(&st, true).await? {
            let due = card.stale || card.checked_at.is_none_or(|at| at <= now - DAILY);
            if due && let Err(e) = check(&st, &cx, &card.name, now).await {
                tracing::warn!("domain check: {e}");
            }
        }
    }
    Ok(())
}

/// Runs the daily check in the background, on its own so that a slow name service never holds up sending.
pub fn spawn(
    store: Store,
    installation: Arc<Installation>,
    public_url: String,
    interval: std::time::Duration,
) {
    tokio::spawn(async move {
        loop {
            if let Err(e) = run_once(&store, &installation, &public_url, Utc::now()).await {
                tracing::error!("domain check: {e}");
            }
            tokio::time::sleep(interval).await;
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_takes_domains_and_nothing_else() {
        assert_eq!(
            normalize(" https://Beispiel.example.test/ ").unwrap(),
            "beispiel.example.test"
        );
        assert_eq!(
            normalize("prüfung.example.test.").unwrap(),
            "prüfung.example.test"
        );
        for bad in [
            "",
            "localhost",
            "127.0.0.1",
            "a b.example.test",
            "user@example.test",
            "example.test:443",
            "example.test/pfad",
            "-a.example.test",
        ] {
            assert!(normalize(bad).is_err(), "{bad}");
        }
    }
}
