//! Protection against automated signups, built on the torwache core (crate `verification`, card C613767C).
//!
//! Every customer switches it on in the settings and then per way in: the signup page on the system address, the
//! signup page on the customer's own domain and the forms on the customer's website. Each way of each customer is
//! one integration of the core (`c<id>-<way>`); the core decides, counts and sums, this module only keeps its rows
//! in the database and builds the settings from the customer's switches. Numbers only, never an address.

use crate::benutzer::StatisticsLevel;
use crate::{signup_lists, signup_rejections};
use std::collections::{BTreeMap, BTreeSet};
use std::net::IpAddr;
use std::sync::Arc;

use chrono::{DateTime, Utc};
use hmac::{Hmac, KeyInit, Mac};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::Sha256;
use verification::settings::{self, ConfigFile};
use verification::settings::{IpList, Mode, Network};
use verification::{
    BrowserAnswer, Count, Guard, Reason, RejectedCount, RejectionQuery, RejectionStep, Resolution,
    Settings, SigningKey, StatisticsQuery, Submission,
};

use crate::store::{Store, StoreError};

/// The action the widget names and the check expects.
pub const ACTION: &str = "signup";
/// Where the pages load the widget and where it asks (also on a customer's domain).
pub const SCRIPT_PATH: &str = "/protection/api.js";
/// Global object under which the served script also offers its interface; the embed code of forms uses it, so it
/// names nothing after Turnstile (card 58A2A8A5).
pub const SCRIPT_GLOBAL: &str = "window.nlProtection";
pub const API_PATH: &str = "/protection/v1/";
/// Days shown in the statistics.
pub const DAYS: u64 = 30;
const KEY_SETTING: &str = "signup_guard_key";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Way {
    /// The signup page on the system address.
    System,
    /// The signup page on the customer's own domain.
    Domain,
    /// Forms on the customer's website (embed code).
    Forms,
    /// The pages behind a confirmation link (card 8C22F95F): always on, independent of the switches, and not one of
    /// the ways a customer sets up or sees in the statistics.
    Confirm,
}

impl Way {
    pub const ALL: [Way; 3] = [Way::System, Way::Domain, Way::Forms];

    pub fn key(self) -> &'static str {
        match self {
            Way::System => "system",
            Way::Domain => "domain",
            Way::Forms => "forms",
            Way::Confirm => "confirm",
        }
    }

    /// Name of this way in the core: one per customer and way.
    pub fn integration(self, customer: u64) -> String {
        format!("c{customer}-{}", self.key())
    }
}

/// Customer and way of a sitekey ([`Way::integration`]).
fn of_sitekey(sitekey: &str) -> Option<(u64, Way)> {
    let (customer, key) = sitekey.strip_prefix('c')?.split_once('-')?;
    let way = Way::ALL
        .into_iter()
        .chain([Way::Confirm])
        .find(|w| w.key() == key)?;
    Some((customer.parse().ok()?, way))
}

/// A task asked for on a confirmation page by a browser that says it is driven by a program (`navigator.webdriver`,
/// headless Chromium): mail scanners run such browsers, and nobody is locked out, the page keeps its button. The core
/// alone would only make the task harder.
fn automated_confirmation(body: &[u8]) -> Option<(u64, Way)> {
    let request = serde_json::from_slice::<Value>(body).ok()?;
    if request["automation"] != true {
        return None;
    }
    of_sitekey(request["sitekey"].as_str()?).filter(|(_, way)| *way == Way::Confirm)
}

/// How strict the check of one way is.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(tag = "level", rename_all = "lowercase", deny_unknown_fields)]
pub enum Sensitivity {
    Relaxed,
    #[default]
    Normal,
    Strict,
    Custom {
        bits: u8,
        /// Shortest time between opening the form and sending it.
        seconds: f64,
        /// Attempts of one address in five minutes from which the task gets harder, and from which it gets far harder; nobody is refused.
        raise_at: u32,
        slow_at: u32,
    },
}

impl Sensitivity {
    /// The core's settings of this level; the normal level is the core's own.
    fn settings(self) -> Value {
        let (bits, seconds, raise_at, slow_at) = match self {
            Sensitivity::Normal => return json!({}),
            Sensitivity::Relaxed => (14, 1.0, 80, 256),
            Sensitivity::Strict => (18, 3.0, 15, 40),
            Sensitivity::Custom {
                bits,
                seconds,
                raise_at,
                slow_at,
            } => (bits, seconds, raise_at, slow_at),
        };
        json!({
            "pow": {"bits": bits},
            "min_age": {"seconds": seconds},
            "rate": {"raise_at": raise_at, "slow_at": slow_at},
        })
    }

    fn check(self) -> Result<(), (&'static str, String)> {
        let Sensitivity::Custom {
            bits,
            seconds,
            raise_at,
            slow_at,
        } = self
        else {
            return Ok(());
        };
        if !(10..=22).contains(&bits) {
            return Err((
                "bits",
                "Die Rechenaufgabe muss zwischen 10 und 22 liegen.".into(),
            ));
        }
        if !(0.5..=5.0).contains(&seconds) {
            return Err((
                "seconds",
                "Die Mindestzeit muss zwischen 0,5 und 5 Sekunden liegen.".into(),
            ));
        }
        if !(1..=100_000).contains(&raise_at) {
            return Err((
                "raise_at",
                "Die Zahl der Versuche muss zwischen 1 und 100000 liegen.".into(),
            ));
        }
        if !(1..=100_000).contains(&slow_at) {
            return Err((
                "slow_at",
                "Die Zahl der Versuche muss zwischen 1 und 100000 liegen.".into(),
            ));
        }
        if slow_at < raise_at {
            return Err((
                "slow_at",
                "„Deutlich schwerer ab“ muss mindestens so groß sein wie „Schwerer ab“.".into(),
            ));
        }
        Ok(())
    }
}

/// One address or network (`198.51.100.0/24`) as entered; the message is for the person.
fn normalize_network(input: &str) -> Result<String, String> {
    let entry = input.trim();
    let (address, prefix) = match entry.split_once('/') {
        Some((a, p)) => (a, Some(p)),
        None => (entry, None),
    };
    let valid = address.parse::<IpAddr>().ok().is_some_and(|ip| {
        prefix.is_none_or(|p| {
            p.parse::<u8>()
                .is_ok_and(|p| p <= if ip.is_ipv4() { 32 } else { 128 } && p >= 8)
        })
    });
    if valid {
        Ok(entry.to_string())
    } else {
        Err(format!(
            "„{entry}“ ist keine Adresse und kein Netz. Beispiel: 198.51.100.7 oder 198.51.100.0/24."
        ))
    }
}

/// One list of addresses and networks as entered, checked; blank lines fall away.
fn networks(
    field: &str,
    entries: Option<Vec<String>>,
    what: &str,
) -> Result<Option<Vec<String>>, (String, String)> {
    let Some(entries) = entries else {
        return Ok(None);
    };
    let entries = entries
        .iter()
        .filter(|e| !e.trim().is_empty())
        .map(|e| normalize_network(e))
        .collect::<Result<Vec<_>, _>>()
        .map_err(|m| (field.to_string(), m))?;
    if entries.len() > 50 {
        return Err((
            field.into(),
            format!("Bitte höchstens 50 {what} eintragen."),
        ));
    }
    Ok(Some(entries))
}

/// What a customer has switched on.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Switches {
    pub enabled: bool,
    pub system: bool,
    pub domain: bool,
    /// Signups the customer's website sends without naming a form (PHP library).
    pub forms: bool,
    /// The websites the forms are on.
    pub form_hosts: Vec<String>,
    /// Sensitivity per way (`system`, `domain`, `forms`); a way that is not named keeps its level.
    pub sensitivity: BTreeMap<String, Sensitivity>,
    /// Addresses and networks that are never slowed down; `None` keeps the saved ones.
    pub exempt_ips: Option<Vec<String>>,
    /// Addresses and networks nothing is accepted from; `None` keeps the saved ones.
    pub blocked_ips: Option<Vec<String>>,
    /// Public lists (`tor`, `spamhaus_drop`, `datacenter`) whose addresses get a harder task; `None` keeps them.
    pub public_lists: Option<Vec<String>>,
    /// Every step of the check is logged in the visitor's browser console; `None` keeps the saved value.
    pub debug_console: Option<bool>,
}

impl Default for Switches {
    fn default() -> Self {
        Switches {
            enabled: false,
            system: true,
            domain: true,
            forms: true,
            form_hosts: Vec::new(),
            sensitivity: BTreeMap::new(),
            exempt_ips: None,
            blocked_ips: None,
            public_lists: None,
            debug_console: None,
        }
    }
}

impl Switches {
    fn way(&self, way: Way) -> bool {
        match way {
            Way::System => self.system,
            Way::Domain => self.domain,
            Way::Forms => self.forms,
            Way::Confirm => true,
        }
    }
}

/// A website address as entered: only the host, lower case. User-facing message otherwise.
pub fn normalize_form_host(input: &str) -> Result<String, String> {
    const HELP: &str =
        "Bitte nur die Adresse der Website eintragen, zum Beispiel www.ihre-praxis.de.";
    let mut host = input.trim().to_ascii_lowercase();
    for scheme in ["https://", "http://"] {
        if let Some(rest) = host.strip_prefix(scheme) {
            host = rest.to_string();
        }
    }
    let host = host.trim_end_matches('/').trim_end_matches('.').to_string();
    if host.is_empty() {
        return Err(format!("Eine Adresse ist leer. {HELP}"));
    }
    if host.contains(['/', '?', '#', ':', '@', ' ']) {
        return Err(format!(
            "„{host}“ enthält mehr als die Adresse (etwa einen Pfad oder Port). {HELP}"
        ));
    }
    let label = |l: &str| {
        !l.is_empty()
            && l.len() <= 63
            && !l.starts_with('-')
            && !l.ends_with('-')
            && l.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
    };
    let local = host == "localhost" || host.parse::<IpAddr>().is_ok();
    if !local && (host.len() > 253 || !host.contains('.') || !host.split('.').all(label)) {
        return Err(format!("„{host}“ ist keine gültige Adresse. {HELP}"));
    }
    Ok(host)
}

impl Switches {
    /// Checks the input as the settings page and MCP send it; the message is for the person.
    pub fn checked(mut self) -> Result<Self, (String, String)> {
        let mut hosts = Vec::new();
        for h in &self.form_hosts {
            let h = normalize_form_host(h).map_err(|m| ("form_hosts".to_string(), m))?;
            if !hosts.contains(&h) {
                hosts.push(h);
            }
        }
        if hosts.len() > 20 {
            return Err((
                "form_hosts".into(),
                "Bitte höchstens 20 Websites eintragen.".into(),
            ));
        }
        for (way, level) in &self.sensitivity {
            if !Way::ALL.iter().any(|w| w.key() == way) {
                return Err((
                    "sensitivity".into(),
                    format!("Den Weg „{way}“ gibt es nicht."),
                ));
            }
            level
                .check()
                .map_err(|(f, m)| (format!("sensitivity.{way}.{f}"), m))?;
        }
        self.exempt_ips = networks("exempt_ips", self.exempt_ips.take(), "Ausnahmen")?;
        self.blocked_ips = networks("blocked_ips", self.blocked_ips.take(), "gesperrte Adressen")?;
        if let Some(lists) = &self.public_lists {
            for name in lists {
                if !signup_lists::ALL
                    .iter()
                    .any(|l| signup_lists::key(*l) == name)
                {
                    return Err((
                        "public_lists".into(),
                        format!("Die Liste „{name}“ gibt es nicht."),
                    ));
                }
            }
        }
        if self.enabled && self.forms && hosts.is_empty() {
            return Err((
                "form_hosts".into(),
                "Für den Schutz der Formulare fehlt die Adresse Ihrer Website, zum Beispiel www.ihre-praxis.de. \
                 Oder wählen Sie bei den Formularen einen anderen Schutz als die Torwache."
                    .into(),
            ));
        }
        self.form_hosts = hosts;
        Ok(self)
    }
}

#[derive(sqlx::FromRow)]
struct Row {
    mandant_id: u64,
    enabled: bool,
    system_on: bool,
    domain_on: bool,
    forms_on: bool,
    form_hosts: String,
    sensitivity: String,
    exempt_ips: String,
    blocked_ips: String,
    public_lists: String,
    debug_console: bool,
}

/// The columns of [`Row`], selected `FROM signup_guard_settings`.
const COLUMNS: &str = "mandant_id, enabled, system_on, domain_on, forms_on, form_hosts, sensitivity, exempt_ips, blocked_ips, \
     public_lists, debug_console";

/// The lines of a stored list.
fn entries(stored: &str) -> Vec<String> {
    stored
        .lines()
        .filter(|l| !l.is_empty())
        .map(String::from)
        .collect()
}

impl From<Row> for Switches {
    fn from(r: Row) -> Self {
        Switches {
            enabled: r.enabled,
            system: r.system_on,
            domain: r.domain_on,
            forms: r.forms_on,
            form_hosts: r
                .form_hosts
                .lines()
                .filter(|l| !l.is_empty())
                .map(String::from)
                .collect(),
            sensitivity: serde_json::from_str(&r.sensitivity).unwrap_or_default(),
            exempt_ips: Some(entries(&r.exempt_ips)),
            blocked_ips: Some(entries(&r.blocked_ips)),
            public_lists: Some(entries(&r.public_lists)),
            debug_console: Some(r.debug_console),
        }
    }
}

/// The switches of one customer; without a row nothing is switched on.
pub async fn switches(st: &Store, customer: u64) -> Result<Switches, StoreError> {
    let row: Option<Row> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT {COLUMNS} FROM signup_guard_settings WHERE mandant_id = ?"
    )))
    .bind(customer)
    .fetch_optional(st.pool())
    .await?;
    Ok(row.map(Switches::from).unwrap_or_default())
}

/// What the audit log says about a save: the switch and the ways that are on, without website addresses.
fn audit_details(s: &Switches) -> String {
    let console = if s.debug_console == Some(true) {
        ", Konsolen-Ausgabe an"
    } else {
        ""
    };
    if !s.enabled {
        return format!("Schutz aus{console}");
    }
    let ways: Vec<&str> = [
        (s.system, "Systemadresse"),
        (s.domain, "eigene Domain"),
        (s.forms, "Formulare"),
    ]
    .into_iter()
    .filter_map(|(on, name)| on.then_some(name))
    .collect();
    if ways.is_empty() {
        format!("Schutz an, kein Weg eingeschaltet{console}")
    } else {
        format!("Schutz an: {}{console}", ways.join(", "))
    }
}

async fn save_switches(
    st: &Store,
    customer: u64,
    s: &Switches,
    now: DateTime<Utc>,
) -> Result<(), StoreError> {
    sqlx::query(
        "INSERT INTO signup_guard_settings (mandant_id, enabled, system_on, domain_on, forms_on, form_hosts, \
         sensitivity, exempt_ips, blocked_ips, public_lists, debug_console, updated_at) \
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?) ON DUPLICATE KEY UPDATE enabled = VALUES(enabled), \
         system_on = VALUES(system_on), domain_on = VALUES(domain_on), forms_on = VALUES(forms_on), \
         form_hosts = VALUES(form_hosts), sensitivity = VALUES(sensitivity), exempt_ips = VALUES(exempt_ips), \
         blocked_ips = VALUES(blocked_ips), public_lists = VALUES(public_lists), \
         debug_console = VALUES(debug_console), updated_at = VALUES(updated_at)",
    )
    .bind(customer)
    .bind(s.enabled)
    .bind(s.system)
    .bind(s.domain)
    .bind(s.forms)
    .bind(s.form_hosts.join("\n"))
    .bind(serde_json::to_string(&s.sensitivity).unwrap_or_default())
    .bind(s.exempt_ips.clone().unwrap_or_default().join("\n"))
    .bind(s.blocked_ips.clone().unwrap_or_default().join("\n"))
    .bind(s.public_lists.clone().unwrap_or_default().join("\n"))
    .bind(s.debug_console.unwrap_or_default())
    .bind(now)
    .execute(st.pool())
    .await?;
    Ok(())
}

/// The database as the core's store. The core calls it synchronously, so every call of the guard that reaches the
/// store runs on a blocking thread ([`Module::blocking`]) and waits there for the database.
struct Rows {
    st: Store,
    handle: tokio::runtime::Handle,
}

fn signed(v: u64) -> i64 {
    i64::try_from(v).unwrap_or(i64::MAX)
}

impl verification::Store for Rows {
    fn consume(
        &self,
        id: &str,
        _challenge_ms: u64,
        until_ms: u64,
        _now_ms: u64,
    ) -> Result<(), Reason> {
        // No task can be older than this table: the signing key is created together with it.
        let insert = sqlx::query("INSERT INTO signup_guard_used (id, until_ms) VALUES (?, ?)")
            .bind(id)
            .bind(signed(until_ms))
            .execute(self.st.pool());
        match self.handle.block_on(insert) {
            Ok(_) => Ok(()),
            Err(sqlx::Error::Database(e)) if e.is_unique_violation() => Err(Reason::Used),
            Err(e) => {
                tracing::error!("Signup protection: store used task: {e}");
                Err(Reason::Unavailable)
            }
        }
    }

    fn add(&self, counts: &[Count]) -> Result<(), String> {
        self.handle.block_on(async {
            let mut tx = self.st.pool().begin().await.map_err(|e| e.to_string())?;
            for c in counts {
                sqlx::query(
                    "INSERT INTO signup_guard_counts (resolution, time_ms, integration, name, count) \
                     VALUES (?, ?, ?, ?, ?) ON DUPLICATE KEY UPDATE count = count + VALUES(count)",
                )
                .bind(c.resolution.key())
                .bind(signed(c.time_ms))
                .bind(&c.integration)
                .bind(&c.name)
                .bind(signed(c.count))
                .execute(&mut *tx)
                .await
                .map_err(|e| e.to_string())?;
            }
            tx.commit().await.map_err(|e| e.to_string())
        })
    }

    fn counts(
        &self,
        resolution: Resolution,
        from_ms: u64,
        to_ms: u64,
    ) -> Result<Vec<Count>, String> {
        let rows: Vec<(String, String, i64, i64)> = self
            .handle
            .block_on(
                sqlx::query_as(
                    "SELECT integration, name, CAST(time_ms AS SIGNED), CAST(count AS SIGNED) \
                     FROM signup_guard_counts WHERE resolution = ? AND time_ms >= ? AND time_ms < ?",
                )
                .bind(resolution.key())
                .bind(signed(from_ms))
                .bind(signed(to_ms))
                .fetch_all(self.st.pool()),
            )
            .map_err(|e| e.to_string())?;
        Ok(rows
            .into_iter()
            .map(|(integration, name, time_ms, count)| Count {
                integration,
                name,
                resolution,
                time_ms: u64::try_from(time_ms).unwrap_or_default(),
                count: u64::try_from(count).unwrap_or_default(),
            })
            .collect())
    }

    fn forget_counts(&self, resolution: Resolution, before_ms: u64) -> Result<(), String> {
        self.handle
            .block_on(
                sqlx::query("DELETE FROM signup_guard_counts WHERE resolution = ? AND time_ms < ?")
                    .bind(resolution.key())
                    .bind(signed(before_ms))
                    .execute(self.st.pool()),
            )
            .map(drop)
            .map_err(|e| e.to_string())
    }

    fn add_rejections(&self, rows: &[RejectedCount]) -> Result<(), String> {
        self.handle
            .block_on(signup_rejections::add(&self.st, rows))
            .map_err(|e| e.to_string())
    }

    fn rejections(&self, from_ms: u64, to_ms: u64) -> Result<Vec<RejectedCount>, String> {
        self.handle
            .block_on(signup_rejections::read(&self.st, from_ms, to_ms))
            .map_err(|e| e.to_string())
    }

    fn forget_rejections(&self, before_ms: u64) -> Result<(), String> {
        self.handle
            .block_on(signup_rejections::forget(&self.st, before_ms))
            .map_err(|e| e.to_string())
    }
}

/// The result of the check when a signup arrives.
#[derive(Debug, PartialEq, Eq)]
pub enum Verdict {
    /// The customer has not switched the protection on (or this way cannot have it): nothing was checked.
    NotProtected,
    Passed,
    Rejected,
    /// The database did not answer: no verdict.
    Unavailable,
}

/// Said to who has the simple statistics and asks where rejections happened.
pub const DETAILED_ONLY: &str = "Für Ihren Zugang ist die einfache Statistik eingestellt. Welche Websites und Formulare \
     es waren, sieht, wer auch die ausführliche hat.";

/// One per installation, shared by the pages and MCP (it hangs on the [`Store`]).
pub struct Module {
    /// When each public list is fetched again, in milliseconds.
    next_fetch: std::sync::Mutex<BTreeMap<&'static str, u64>>,
    /// Public lists whose last download or take-over failed.
    failed_lists: std::sync::Mutex<BTreeSet<&'static str>>,
    guard: Guard,
    st: Store,
    /// Derives the secret of each way; never leaves the program.
    secret_key: Vec<u8>,
    system_host: String,
}

fn ms(t: DateTime<Utc>) -> u64 {
    u64::try_from(t.timestamp_millis()).unwrap_or_default()
}

/// The signing key of the installation: created once, kept in the installation's settings.
async fn signing_key(st: &Store) -> Result<Vec<u8>, StoreError> {
    let fresh: [u8; 32] = rand::random();
    let hex: String = fresh.iter().map(|b| format!("{b:02x}")).collect();
    sqlx::query("INSERT IGNORE INTO einstellungen (name, wert) VALUES (?, ?)")
        .bind(KEY_SETTING)
        .bind(&hex)
        .execute(st.pool())
        .await?;
    let kept: String = sqlx::query_scalar("SELECT wert FROM einstellungen WHERE name = ?")
        .bind(KEY_SETTING)
        .fetch_one(st.pool())
        .await?;
    (0..kept.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(kept.get(i..i + 2).unwrap_or("zz"), 16))
        .collect::<Result<Vec<u8>, _>>()
        .map_err(|_| StoreError::State("Der Schlüssel des Anmeldeschutzes ist beschädigt.".into()))
}

impl Module {
    /// The module of this installation, started on first use.
    pub async fn of(st: &Store, public_url: &str) -> Result<Arc<Module>, StoreError> {
        st.signup_guard_cell()
            .get_or_try_init(|| async {
                let key = signing_key(st).await?;
                let signing = SigningKey::new(&key).ok_or_else(|| {
                    StoreError::State("Der Schlüssel des Anmeldeschutzes ist zu kurz.".into())
                })?;
                let rows = Rows {
                    st: st.fuer(crate::mailserver::MANDANT),
                    handle: tokio::runtime::Handle::current(),
                };
                let empty = Settings::new(BTreeMap::new(), |_, _| Ok(Vec::new()))
                    .map_err(StoreError::State)?;
                let module = Arc::new(Module {
                    guard: Guard::new(signing, empty, &signup_lists::ALL, Box::new(rows)),
                    st: st.fuer(crate::mailserver::MANDANT),
                    secret_key: key,
                    next_fetch: std::sync::Mutex::default(),
                    failed_lists: std::sync::Mutex::default(),
                    system_host: crate::host_routing::system_host(public_url),
                });
                module.reload().await?;
                module.clone().maintain();
                Ok(module)
            })
            .await
            .cloned()
    }

    /// Every ten seconds: other replicas' changes, numbers to the database, old numbers and used tasks away.
    fn maintain(self: Arc<Self>) {
        let weak = Arc::downgrade(&self);
        tokio::spawn(async move {
            let mut tick = tokio::time::interval(std::time::Duration::from_secs(10));
            tick.tick().await;
            loop {
                tick.tick().await;
                let Some(module) = weak.upgrade() else { return };
                if let Err(e) = module.reload().await {
                    tracing::error!("Signup protection: read settings: {e}");
                }
                module.fetch_lists().await;
                let now = ms(Utc::now());
                let done = module
                    .blocking(move |g| g.flush().and_then(|()| g.prune(now)))
                    .await;
                if let Err(e) = done {
                    tracing::error!("Signup protection: store numbers: {e}");
                }
                let gone = sqlx::query("DELETE FROM signup_guard_used WHERE until_ms < ?")
                    .bind(signed(now))
                    .execute(module.st.pool())
                    .await;
                if let Err(e) = gone {
                    tracing::error!("Signup protection: forget used tasks: {e}");
                }
            }
        });
    }

    /// Fetches the public lists that are switched on and due: daily, after a failure again in an hour.
    async fn fetch_lists(self: &Arc<Self>) {
        let settings = self.guard.settings();
        for list in signup_lists::ALL {
            let wanted = settings.integrations().values().any(|i| {
                let signal = match list {
                    IpList::Tor => i.tor,
                    IpList::SpamhausDrop => i.spamhaus_drop,
                    IpList::Datacenter => i.datacenter,
                };
                signal.mode.value == Mode::Raise
            });
            let now = ms(Utc::now());
            let due = self
                .next_fetch
                .lock()
                .expect("fetch times")
                .get(signup_lists::key(list))
                .is_none_or(|next| now >= *next);
            if !wanted || !due {
                continue;
            }
            let taken = match signup_lists::fetch(list).await {
                Ok(files) => self.take_list(list, &files, now),
                Err(e) => {
                    self.note_list(list, false);
                    Err(e)
                }
            };
            let hours = match taken {
                Ok(entries) => {
                    tracing::info!("IP list {}: {entries} entries", signup_lists::key(list));
                    24
                }
                Err(e) => {
                    tracing::error!("IP list {}: not updated: {e}", signup_lists::key(list));
                    1
                }
            };
            self.next_fetch
                .lock()
                .expect("fetch times")
                .insert(signup_lists::key(list), now + hours * 3_600_000);
        }
    }

    /// Hands a downloaded list to the core, which checks it; the number of entries.
    pub fn take_list(&self, list: IpList, files: &[String], now_ms: u64) -> Result<usize, String> {
        let taken = self.guard.update_list(list, files, now_ms);
        self.note_list(list, taken.is_ok());
        taken.map_err(|e| e.to_string())
    }

    fn note_list(&self, list: IpList, ok: bool) {
        let mut failed = self.failed_lists.lock().expect("failed lists");
        if ok {
            failed.remove(signup_lists::key(list));
        } else {
            failed.insert(signup_lists::key(list));
        }
    }

    /// Runs a call of the guard that may reach the database.
    async fn blocking<T: Send + 'static>(
        self: &Arc<Self>,
        f: impl FnOnce(&Guard) -> T + Send + 'static,
    ) -> T {
        let module = self.clone();
        tokio::task::spawn_blocking(move || f(&module.guard))
            .await
            .expect("signup protection thread")
    }

    fn secret(&self, integration: &str) -> String {
        let mut mac = <Hmac<Sha256> as KeyInit>::new_from_slice(&self.secret_key)
            .expect("HMAC takes any key");
        mac.update(b"secret:");
        mac.update(integration.as_bytes());
        mac.finalize()
            .into_bytes()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect()
    }

    /// Builds the core's settings from every customer's switches and forms. A way without an address it could be on
    /// (no own domain, no website) is left out: there is nothing to protect.
    pub async fn reload(&self) -> Result<(), StoreError> {
        // nl-frei: one set of settings for the whole installation; each integration carries its customer
        let with_forms: Vec<u64> = sqlx::query_scalar(
            "SELECT DISTINCT mandant_id FROM optin_ways WHERE bot_protection = 'torwache'",
        )
        .fetch_all(self.st.pool())
        .await?;
        let rows: Vec<Row> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "SELECT {COLUMNS} FROM signup_guard_settings"
        )))
        .fetch_all(self.st.pool())
        .await?;
        let mut integrations = serde_json::Map::new();
        for row in rows {
            let customer = row.mandant_id;
            let s = Switches::from(row);
            let form_protected = with_forms.contains(&customer);
            if !s.enabled && !form_protected {
                continue;
            }
            for way in Way::ALL {
                let hosts = match way {
                    Way::System => vec![self.system_host.clone()],
                    Way::Domain => crate::link_address::hosts(&self.st, customer).await?,
                    Way::Forms => s.form_hosts.clone(),
                    Way::Confirm => continue,
                };
                if hosts.is_empty() {
                    continue;
                }
                let on = (s.enabled && s.way(way)) || (way == Way::Forms && form_protected);
                let name = way.integration(customer);
                let mut integration = s
                    .sensitivity
                    .get(way.key())
                    .copied()
                    .unwrap_or_default()
                    .settings();
                integration["sitekey"] = json!(name);
                integration["hosts"] = json!(hosts);
                integration["active"] = json!(if on { "on" } else { "off" });
                integration["exempt_ips"] = json!(s.exempt_ips.clone().unwrap_or_default());
                let chosen = s.public_lists.clone().unwrap_or_default();
                for list in signup_lists::ALL {
                    let name = signup_lists::key(list);
                    let mode = if chosen.iter().any(|c| c == name) {
                        "raise"
                    } else {
                        "off"
                    };
                    integration["ip_lists"][name] = json!(mode);
                }
                integrations.insert(name, integration);
            }
        }
        self.add_confirm_pages(&mut integrations).await?;
        let file: ConfigFile = serde_json::from_value(json!({ "integration": integrations }))
            .map_err(|e| StoreError::State(e.to_string()))?;
        let resolved = settings::resolve_all(&file, &signup_lists::ALL)
            .map_err(|e| StoreError::State(e.to_string()))?;
        let settings = Settings::new(resolved, |name, _| Ok(self.secret(name).into_bytes()))
            .map_err(StoreError::State)?;
        self.guard.replace(settings);
        Ok(())
    }

    /// The confirmation pages of every customer: on the system address, on the customer's own domains and on the
    /// pages of the customer's website that take reader links.
    async fn add_confirm_pages(
        &self,
        integrations: &mut serde_json::Map<String, Value>,
    ) -> Result<(), StoreError> {
        // nl-frei: the whole installation; each integration carries its customer
        let rows: Vec<(u64, Option<String>)> = sqlx::query_as(
            "SELECT m.id, h.host FROM mandanten m LEFT JOIN customer_hosts h ON h.mandant_id = m.id \
             UNION SELECT id, link_url FROM mandanten WHERE link_mode = 'website' \
             UNION SELECT mandant_id, link_page FROM optin_ways WHERE link_page IS NOT NULL",
        )
        .fetch_all(self.st.pool())
        .await?;
        let mut hosts: BTreeMap<u64, BTreeSet<String>> = BTreeMap::new();
        for (customer, address) in rows {
            let own = hosts
                .entry(customer)
                .or_insert_with(|| BTreeSet::from([self.system_host.clone()]));
            let Some(address) = address else { continue };
            // A host name as it is, or the host of a page address.
            match url::Url::parse(&address) {
                Ok(u) => own.extend(u.host_str().map(String::from)),
                Err(_) => {
                    own.insert(address);
                }
            }
        }
        for (customer, hosts) in hosts {
            let name = Way::Confirm.integration(customer);
            integrations.insert(
                name.clone(),
                json!({"sitekey": name, "hosts": hosts, "active": "on"}),
            );
        }
        Ok(())
    }

    /// The sitekey of the confirmation pages; a customer added a moment ago is read in at once.
    pub async fn confirm_sitekey(&self, customer: u64) -> Result<Option<String>, StoreError> {
        if self.sitekey(customer, Way::Confirm).is_none() {
            self.reload().await?;
        }
        Ok(self.sitekey(customer, Way::Confirm))
    }

    /// Changes a customer's switches and puts them in force at once.
    /// `by`: the person who saves and the way (`web`, `mcp`) for the audit log.
    pub async fn save(
        &self,
        customer: u64,
        input: Switches,
        by: (Option<u64>, &str),
        now: DateTime<Utc>,
    ) -> Result<Switches, SaveError> {
        let mut checked = input
            .checked()
            .map_err(|(field, message)| SaveError::Field(field, message))?;
        let saved = switches(&self.st, customer).await?;
        for (way, level) in saved.sensitivity {
            checked.sensitivity.entry(way).or_insert(level);
        }
        checked.exempt_ips = checked.exempt_ips.or(saved.exempt_ips);
        checked.blocked_ips = checked.blocked_ips.or(saved.blocked_ips);
        checked.public_lists = checked.public_lists.or(saved.public_lists);
        checked.debug_console = checked.debug_console.or(saved.debug_console);
        // nl-ok: scoped by customer
        let needs_website: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM optin_ways WHERE mandant_id = ? AND bot_protection = 'torwache'",
        )
        .bind(customer)
        .fetch_one(self.st.pool())
        .await
        .map_err(StoreError::from)?;
        if needs_website > 0 && checked.form_hosts.is_empty() {
            return Err(SaveError::Field(
                "form_hosts".into(),
                "Mindestens ein Formular nutzt die Torwache. Dafür braucht es die Adresse Ihrer Website.".into(),
            ));
        }
        save_switches(&self.st, customer, &checked, now).await?;
        crate::benutzer::protokollieren(
            self.st.pool(),
            customer,
            by.0,
            by.1,
            "signup_protection.save",
            ("mandant", Some(customer)),
            &audit_details(&checked),
            now,
        )
        .await?;
        self.reload().await?;
        Ok(checked)
    }

    /// Counts the answer of one Turnstile check of a form, next to the core's numbers (`c<id>-turnstile`).
    pub async fn count_turnstile(
        &self,
        customer: u64,
        passed: bool,
        from: Submission<'_>,
        now: DateTime<Utc>,
    ) {
        let name = if passed { "passed" } else { "turnstile" };
        self.count_own(customer, "turnstile", name, now).await;
        if !passed {
            self.place_own(customer, "turnstile", name, from, now).await;
        }
    }

    /// Where one of this program's own rejections happened (the core only knows its own).
    async fn place_own(
        &self,
        customer: u64,
        way: &str,
        reason: &str,
        from: Submission<'_>,
        now: DateTime<Utc>,
    ) {
        let row = RejectedCount {
            integration: format!("c{customer}-{way}"),
            day: Resolution::Day.slot(ms(now)),
            hostname: signup_rejections::host_of_origin(from.origin),
            form: from.form.unwrap_or_default().to_string(),
            step: RejectionStep::Submit,
            reason: reason.to_string(),
            count: 1,
        };
        if let Err(e) = signup_rejections::add(&self.st, &[row]).await {
            tracing::error!("Signup protection: count {reason} by website: {e}");
        }
    }

    /// Counts an entry that nothing checked (`c<id>-unprotected`).
    pub async fn count_unprotected(&self, customer: u64, now: DateTime<Utc>) {
        self.count_own(customer, "unprotected", "passed", now).await;
    }

    async fn count_own(&self, customer: u64, way: &str, name: &str, now: DateTime<Utc>) {
        let added = sqlx::query(
            "INSERT INTO signup_guard_counts (resolution, time_ms, integration, name, count) \
             VALUES ('day', ?, ?, ?, 1) ON DUPLICATE KEY UPDATE count = count + 1",
        )
        .bind(signed(Resolution::Day.slot(ms(now))))
        .bind(format!("c{customer}-{way}"))
        .bind(name)
        .execute(self.st.pool())
        .await;
        if let Err(e) = added {
            tracing::error!("Signup protection: count {way}: {e}");
        }
    }

    /// The numbers written by [`Self::count_own`], per day.
    async fn own_days(
        &self,
        customer: u64,
        way: &str,
        first_day: u64,
    ) -> Result<BTreeMap<u64, Numbers>, StoreError> {
        let rows: Vec<(i64, String, i64)> = sqlx::query_as(
            "SELECT CAST(time_ms AS SIGNED), name, CAST(count AS SIGNED) FROM signup_guard_counts \
             WHERE resolution = 'day' AND integration = ? AND time_ms >= ?",
        )
        .bind(format!("c{customer}-{way}"))
        .bind(signed(first_day))
        .fetch_all(self.st.pool())
        .await?;
        let mut days: BTreeMap<u64, Numbers> = BTreeMap::new();
        for (time, name, count) in rows {
            let day = days
                .entry(u64::try_from(time).unwrap_or_default())
                .or_default();
            let count = u64::try_from(count).unwrap_or_default();
            if name == "passed" {
                day.passed += count;
            } else {
                day.rejected += count;
                day.reasons.insert(name, count);
            }
        }
        Ok(days)
    }

    fn state(&self, customer: u64, way: Way) -> Option<bool> {
        let settings = self.guard.settings();
        settings
            .integrations()
            .get(&way.integration(customer))
            .map(|i| i.active.value)
    }

    /// The sitekey a page gives the widget; `None` if this way does not ask for a task.
    pub fn sitekey(&self, customer: u64, way: Way) -> Option<String> {
        (self.state(customer, way) == Some(true)).then(|| way.integration(customer))
    }

    /// Checks the answer of the widget when a signup arrives. A way that is switched off passes without a task and
    /// is counted as such.
    pub async fn check(
        self: &Arc<Self>,
        customer: u64,
        way: Way,
        token: &str,
        ip: &str,
        from: Submission<'_>,
        now: DateTime<Utc>,
    ) -> Verdict {
        let name = way.integration(customer);
        if self.state(customer, way).is_none() {
            return Verdict::NotProtected;
        }
        match self.blocked(customer, ip).await {
            Ok(false) => {}
            Ok(true) => {
                if self.state(customer, way) == Some(true) {
                    self.count_own(customer, way.key(), "blocked", now).await;
                    self.place_own(customer, way.key(), "blocked", from, now)
                        .await;
                    return Verdict::Rejected;
                }
            }
            Err(e) => {
                tracing::error!("Signup protection: read the block list: {e}");
                return Verdict::Unavailable;
            }
        }
        let secret = self.secret(&name);
        let token = token.trim().to_string();
        let now = ms(now);
        let origin = from.origin.map(String::from);
        let form = from.form.map(String::from);
        match self
            .blocking(move |g| {
                let from = Submission {
                    origin: origin.as_deref(),
                    form: form.as_deref(),
                };
                g.verify_from(&secret, &token, ACTION, from, now)
            })
            .await
        {
            Ok(confirmation) if confirmation.checked => Verdict::Passed,
            Ok(_) => Verdict::NotProtected,
            Err(Reason::Unavailable) => Verdict::Unavailable,
            Err(_) => Verdict::Rejected,
        }
    }

    async fn blocked(&self, customer: u64, ip: &str) -> Result<bool, StoreError> {
        let list = switches(&self.st, customer).await?.blocked_ips;
        let Ok(ip) = ip.parse::<IpAddr>() else {
            return Ok(false);
        };
        Ok(list
            .unwrap_or_default()
            .iter()
            .any(|entry| Network::parse(entry).is_some_and(|net| net.contains(ip))))
    }

    /// The task for the widget; a task harder than the level of its way is counted for the overview.
    pub async fn challenge(
        &self,
        body: &[u8],
        origin: Option<&str>,
        ip: IpAddr,
        now: DateTime<Utc>,
    ) -> BrowserAnswer {
        if let Some((customer, way)) = automated_confirmation(body) {
            self.count_own(customer, way.key(), "automation", now).await;
            return BrowserAnswer {
                status: 403,
                body: json!({"reason": "automation"}).to_string(),
            };
        }
        let answer = self.guard.browser_challenge(body, origin, ip, ms(now));
        if let Some((customer, way)) = self.harder(body, &answer) {
            self.count_own(customer, way.key(), "harder", now).await;
        }
        answer
    }

    /// Whose task this is, if it carries a surcharge on top of the way's own difficulty.
    fn harder(&self, body: &[u8], answer: &BrowserAnswer) -> Option<(u64, Way)> {
        let json = |b: &[u8]| serde_json::from_slice::<Value>(b).ok();
        let bits = json(answer.body.as_bytes())?["bits"].as_u64()?;
        let request = json(body)?;
        let sitekey = request["sitekey"].as_str()?;
        let settings = self.guard.settings();
        let base = settings.integrations().get(sitekey)?.pow_bits.value;
        (bits > u64::from(base)).then(|| of_sitekey(sitekey))?
    }

    /// Does the newsletter behind this sitekey want the steps in the browser console?
    pub async fn debug_console(&self, sitekey: &str) -> Result<bool, StoreError> {
        let Some((customer, _)) = of_sitekey(sitekey) else {
            return Ok(false);
        };
        Ok(switches(&self.st, customer).await?.debug_console == Some(true))
    }

    pub fn solve(&self, body: &[u8], ip: IpAddr, now: DateTime<Utc>) -> BrowserAnswer {
        self.guard.browser_solve(body, ip, ms(now))
    }

    /// May a page on this `Origin` read the answers (forms on a customer's website)?
    pub fn allowed_origin(&self, origin: &str) -> bool {
        self.guard.allowed_origin(origin)
    }

    /// Where visitors were turned away in the last [`DAYS`] days, per reason ([`signup_rejections::view`]); only one
    /// way (`system`, `domain`, `forms`, `turnstile`) if `way` names it.
    pub async fn rejections(
        self: &Arc<Self>,
        customer: u64,
        way: Option<&str>,
        now: DateTime<Utc>,
    ) -> Result<BTreeMap<String, Value>, StoreError> {
        let now_ms = ms(now);
        let query = RejectionQuery {
            from: Some(Resolution::Day.slot(now_ms) - (DAYS - 1) * verification::DAY_MS),
            ..RejectionQuery::default()
        };
        let mut rows = self
            .blocking(move |g| g.rejections(&query, now_ms))
            .await
            .map_err(|e| StoreError::State(e.to_string()))?
            .rows;
        let prefix = format!("c{customer}-");
        // The confirmation pages are no signup way; their refusals do not appear in the statistics.
        rows.retain(|r| !r.integration.ends_with("-confirm"));
        rows.retain(|r| {
            r.integration
                .strip_prefix(&prefix)
                .is_some_and(|own| way.is_none_or(|w| w == own))
        });
        let names = signup_rejections::form_names(&self.st, customer).await?;
        let hosts = switches(&self.st, customer).await?.form_hosts;
        Ok(signup_rejections::view(&rows, &names, &hosts))
    }

    /// Switches, the state of each way and its numbers of the last [`DAYS`] days, for the settings page and MCP.
    /// Both levels get `totals`, whether anything protects (`protected`) and whether a form runs without protection
    /// (`unprotected_forms`); with [`StatisticsLevel::Simple`] there is no split by way or form (`ways` is empty).
    pub async fn overview(
        self: &Arc<Self>,
        customer: u64,
        now: DateTime<Utc>,
        level: StatisticsLevel,
    ) -> Result<Value, StoreError> {
        let switches = switches(&self.st, customer).await?;
        let now_ms = ms(now);
        let first_day = Resolution::Day.slot(now_ms) - (DAYS - 1) * verification::DAY_MS;
        let query = StatisticsQuery {
            from: Some(first_day),
            resolution: Some(Resolution::Day),
            ..StatisticsQuery::default()
        };
        let numbers = self
            .blocking(move |g| g.statistics(&query, now_ms))
            .await
            .map_err(|e| StoreError::State(e.to_string()))?;
        let has_domain = !crate::link_address::hosts(&self.st, customer)
            .await?
            .is_empty();
        // The newsletter's former Turnstile key still checks signups without a form while the built-in check is off.
        let own_key: Option<String> =
            sqlx::query_scalar("SELECT turnstile_secret FROM mandanten WHERE id = ?")
                .bind(customer)
                .fetch_one(self.st.pool())
                .await?;
        // Which protection the forms of this newsletter use.
        let chosen: Vec<String> =
            sqlx::query_scalar("SELECT bot_protection FROM optin_ways WHERE mandant_id = ?")
                .bind(customer)
                .fetch_all(self.st.pool())
                .await?;
        let uses = |protection: &str| chosen.iter().any(|c| c == protection);
        let day_of = |i: u64| first_day + i * verification::DAY_MS;
        let mut ways: Vec<Value> = Way::ALL
            .iter()
            .map(|&way| {
                let state = match self.state(customer, way) {
                    Some(true) => "on",
                    Some(false) => "off",
                    None if way == Way::Domain && !has_domain => "not_set_up",
                    None if switches.enabled
                        && way == Way::Forms
                        && switches.form_hosts.is_empty() =>
                    {
                        "not_set_up"
                    }
                    None => "off",
                };
                let shown = numbers.integrations.get(&way.integration(customer));
                let mut days: BTreeMap<u64, Numbers> = BTreeMap::new();
                for slot in shown.map(|s| s.series.as_slice()).unwrap_or_default() {
                    let reasons = slot
                        .counts
                        .iter()
                        .filter(|(name, _)| REASONS.contains(&name.as_str()))
                        .map(|(name, n)| (name.clone(), *n))
                        .collect();
                    // The block list is this program's own reason; the core does not count it as rejected.
                    let blocked = slot.counts.get("blocked").copied().unwrap_or_default();
                    days.insert(
                        slot.time,
                        Numbers {
                            passed: slot.passed,
                            rejected: slot.rejected + blocked,
                            harder: slot.counts.get("harder").copied().unwrap_or_default(),
                            reasons,
                        },
                    );
                }
                entry(way.key(), state, (0..DAYS).map(day_of), &days)
            })
            .collect();
        let days = self.own_days(customer, "turnstile", first_day).await?;
        let turnstile = if uses("turnstile") { "on" } else { "off" };
        ways.push(entry("turnstile", turnstile, (0..DAYS).map(day_of), &days));
        // Only there when something is open: a form without protection, or such entries in the last 30 days.
        let days = self.own_days(customer, "unprotected", first_day).await?;
        if uses("none") || !days.is_empty() {
            ways.push(entry(
                "unprotected",
                "unprotected",
                (0..DAYS).map(day_of),
                &days,
            ));
        }
        let levels: BTreeMap<&str, Sensitivity> = Way::ALL
            .iter()
            .map(|w| {
                let level = switches.sensitivity.get(w.key()).copied();
                (w.key(), level.unwrap_or_default())
            })
            .collect();
        let mut answer = json!({
            "enabled": switches.enabled,
            "system": switches.system,
            "domain": switches.domain,
            "forms": switches.forms,
            "form_hosts": switches.form_hosts,
            "has_domain": has_domain,
            "sensitivity": levels,
            "exempt_ips": switches.exempt_ips.unwrap_or_default(),
            "blocked_ips": switches.blocked_ips.unwrap_or_default(),
            "public_lists": switches.public_lists.unwrap_or_default(),
            "debug_console": switches.debug_console.unwrap_or_default(),
            "lists_loaded": signup_lists::ALL
                .into_iter()
                .filter(|l| self.guard.fetched_ms(*l).is_some())
                .map(signup_lists::key)
                .collect::<Vec<_>>(),
            // Only those without a working copy: an older one stays in effect.
            "lists_failed": signup_lists::ALL
                .into_iter()
                .filter(|l| self.guard.fetched_ms(*l).is_none())
                .map(signup_lists::key)
                .filter(|k| self.failed_lists.lock().expect("failed lists").contains(k))
                .collect::<Vec<_>>(),
            "own_turnstile_key": own_key.is_some_and(|k| !k.is_empty()),
            "ways": ways,
            "status_line": crate::status_line::overview(&self.st.fuer(customer)).await?,
        });
        // The few facts the simple view says in sentences, for both levels.
        let total = |key: &str| -> u64 { ways.iter().filter_map(|way| way[key].as_u64()).sum() };
        // Attempts from websites that are not on the list: they did not arrive.
        let foreign: u64 = ways
            .iter()
            .filter_map(|way| way["reasons"].as_array())
            .flatten()
            .filter(|r| r["reason"] == "bad_origin")
            .filter_map(|r| r["count"].as_u64())
            .sum();
        answer["level"] = json!(level.key());
        answer["totals"] = json!({"passed": total("passed"), "rejected": total("rejected"),
                                  "foreign_website": foreign});
        answer["protected"] = json!(ways.iter().any(|way| way["state"] == "on"));
        answer["unprotected_forms"] = json!(uses("none"));
        if level == StatisticsLevel::Simple {
            answer["ways"] = json!([]);
        }
        Ok(answer)
    }
}

/// Whether `reason` is one a rejection can have, `turnstile` included.
pub fn is_reason(reason: &str) -> bool {
    reason == "turnstile" || REASONS.contains(&reason)
}

/// Count names of the core that say why something was turned away.
const REASONS: [&str; 12] = [
    "blocked",
    "rate_limited",
    "bad_origin",
    "expired",
    "used",
    "bad_signature",
    "wrong_action",
    "bad_secret",
    "before_start",
    "too_early",
    "bad_solution",
    "unavailable",
];

/// The numbers of one day of one entry.
#[derive(Default)]
struct Numbers {
    passed: u64,
    rejected: u64,
    harder: u64,
    reasons: BTreeMap<String, u64>,
}

fn most_common(reasons: &BTreeMap<String, u64>) -> Vec<(&String, &u64)> {
    let mut list: Vec<_> = reasons.iter().collect();
    list.sort_by(|a, b| b.1.cmp(a.1).then(a.0.cmp(b.0)));
    list
}

/// One entry of the overview: totals, the reasons (most common first) and every day.
fn entry(
    way: &str,
    state: &str,
    all_days: impl Iterator<Item = u64>,
    numbers: &BTreeMap<u64, Numbers>,
) -> Value {
    let (mut passed, mut rejected, mut harder) = (0, 0, 0);
    let mut totals: BTreeMap<String, u64> = BTreeMap::new();
    let days: Vec<Value> = all_days
        .map(|day| {
            let n = numbers.get(&day);
            let (p, r) = n.map_or((0, 0), |n| (n.passed, n.rejected));
            passed += p;
            rejected += r;
            harder += n.map_or(0, |n| n.harder);
            for (reason, count) in n.into_iter().flat_map(|n| &n.reasons) {
                *totals.entry(reason.clone()).or_default() += count;
            }
            let date = DateTime::<Utc>::from_timestamp_millis(signed(day))
                .map(|d| d.format("%Y-%m-%d").to_string())
                .unwrap_or_default();
            let top = n.and_then(|n| most_common(&n.reasons).first().map(|(k, _)| (*k).clone()));
            json!({"day": date, "passed": p, "rejected": r, "top_reason": top})
        })
        .collect();
    let reasons: Vec<Value> = most_common(&totals)
        .into_iter()
        .map(|(reason, count)| json!({"reason": reason, "count": count}))
        .collect();
    json!({"way": way, "state": state, "passed": passed, "rejected": rejected, "harder": harder, "reasons": reasons, "days": days})
}

/// Puts a form's changed protection in force at once; other replicas follow within seconds.
pub async fn forms_changed(st: &Store, public_url: &str) {
    let done = match Module::of(st, public_url).await {
        Ok(module) => module.reload().await,
        Err(e) => Err(e),
    };
    if let Err(e) = done {
        tracing::error!("Signup protection: {e}");
    }
}

/// The sitekey for the embed code of a customer's forms, if their protection is on; a failure only leaves it out.
pub async fn forms_sitekey(st: &Store, public_url: &str, customer: u64) -> Option<String> {
    match Module::of(st, public_url).await {
        Ok(module) => module.sitekey(customer, Way::Forms),
        Err(e) => {
            tracing::error!("Signup protection: {e}");
            None
        }
    }
}

#[derive(Debug)]
pub enum SaveError {
    /// The input is wrong; the message is for the person.
    Invalid(String),
    /// The same with the field the message belongs to.
    Field(String, String),
    Store(StoreError),
}

impl From<StoreError> for SaveError {
    fn from(e: StoreError) -> Self {
        SaveError::Store(e)
    }
}
