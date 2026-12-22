//! Protection against automated signups, built on the torwache core (crate `verification`, card C613767C).
//!
//! Every customer switches it on in the settings and then per way in: the signup page on the system address, the
//! signup page on the customer's own domain and the forms on the customer's website. Each way of each customer is
//! one integration of the core (`c<id>-<way>`); the core decides, counts and sums, this module only keeps its rows
//! in the database and builds the settings from the customer's switches. Numbers only, never an address.

use std::collections::BTreeMap;
use std::net::IpAddr;
use std::sync::Arc;

use chrono::{DateTime, Utc};
use hmac::{Hmac, KeyInit, Mac};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::Sha256;
use verification::settings::{self, ConfigFile};
use verification::{
    BrowserAnswer, Count, Guard, Reason, Resolution, Settings, SigningKey, StatisticsQuery,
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
}

impl Way {
    pub const ALL: [Way; 3] = [Way::System, Way::Domain, Way::Forms];

    pub fn key(self) -> &'static str {
        match self {
            Way::System => "system",
            Way::Domain => "domain",
            Way::Forms => "forms",
        }
    }

    /// Name of this way in the core: one per customer and way.
    pub fn integration(self, customer: u64) -> String {
        format!("c{customer}-{}", self.key())
    }
}

/// What a customer has switched on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Switches {
    pub enabled: bool,
    pub system: bool,
    pub domain: bool,
    pub forms: bool,
    /// The websites the forms are on.
    pub form_hosts: Vec<String>,
}

impl Default for Switches {
    fn default() -> Self {
        Switches {
            enabled: false,
            system: true,
            domain: true,
            forms: true,
            form_hosts: Vec::new(),
        }
    }
}

impl Switches {
    fn way(&self, way: Way) -> bool {
        match way {
            Way::System => self.system,
            Way::Domain => self.domain,
            Way::Forms => self.forms,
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
    pub fn checked(mut self) -> Result<Self, String> {
        let mut hosts = Vec::new();
        for h in &self.form_hosts {
            let h = normalize_form_host(h)?;
            if !hosts.contains(&h) {
                hosts.push(h);
            }
        }
        if hosts.len() > 20 {
            return Err("Bitte höchstens 20 Websites eintragen.".into());
        }
        if self.enabled && self.forms && hosts.is_empty() {
            return Err(
                "Für den Schutz der Formulare fehlt die Adresse Ihrer Website, zum Beispiel www.ihre-praxis.de. \
                 Oder schalten Sie den Schutz für Formulare aus."
                    .into(),
            );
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
        }
    }
}

/// The switches of one customer; without a row nothing is switched on.
pub async fn switches(st: &Store, customer: u64) -> Result<Switches, StoreError> {
    let row: Option<Row> = sqlx::query_as(
        "SELECT mandant_id, enabled, system_on, domain_on, forms_on, form_hosts \
         FROM signup_guard_settings WHERE mandant_id = ?",
    )
    .bind(customer)
    .fetch_optional(st.pool())
    .await?;
    Ok(row.map(Switches::from).unwrap_or_default())
}

/// What the audit log says about a save: the switch and the ways that are on, without website addresses.
fn audit_details(s: &Switches) -> String {
    if !s.enabled {
        return "Schutz aus".into();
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
        "Schutz an, kein Weg eingeschaltet".into()
    } else {
        format!("Schutz an: {}", ways.join(", "))
    }
}

async fn save_switches(
    st: &Store,
    customer: u64,
    s: &Switches,
    now: DateTime<Utc>,
) -> Result<(), StoreError> {
    sqlx::query(
        "INSERT INTO signup_guard_settings (mandant_id, enabled, system_on, domain_on, forms_on, form_hosts, updated_at) \
         VALUES (?, ?, ?, ?, ?, ?, ?) ON DUPLICATE KEY UPDATE enabled = VALUES(enabled), system_on = VALUES(system_on), \
         domain_on = VALUES(domain_on), forms_on = VALUES(forms_on), form_hosts = VALUES(form_hosts), \
         updated_at = VALUES(updated_at)",
    )
    .bind(customer)
    .bind(s.enabled)
    .bind(s.system)
    .bind(s.domain)
    .bind(s.forms)
    .bind(s.form_hosts.join("\n"))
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

/// One per installation, shared by the pages and MCP (it hangs on the [`Store`]).
pub struct Module {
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
                    guard: Guard::new(signing, empty, &[], Box::new(rows)),
                    st: st.fuer(crate::mailserver::MANDANT),
                    secret_key: key,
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

    /// Builds the core's settings from every customer's switches. A way without an address it could be on (no own
    /// domain, no website) is left out: there is nothing to protect.
    pub async fn reload(&self) -> Result<(), StoreError> {
        let rows: Vec<Row> = sqlx::query_as(
            "SELECT mandant_id, enabled, system_on, domain_on, forms_on, form_hosts \
             FROM signup_guard_settings WHERE enabled = 1",
        )
        .fetch_all(self.st.pool())
        .await?;
        let mut integrations = serde_json::Map::new();
        for row in rows {
            let customer = row.mandant_id;
            let s = Switches::from(row);
            for way in Way::ALL {
                let hosts = match way {
                    Way::System => vec![self.system_host.clone()],
                    Way::Domain => crate::link_address::hosts(&self.st, customer).await?,
                    Way::Forms => s.form_hosts.clone(),
                };
                if hosts.is_empty() {
                    continue;
                }
                let name = way.integration(customer);
                integrations.insert(
                    name.clone(),
                    json!({
                        "sitekey": name,
                        "hosts": hosts,
                        "active": if s.way(way) { "on" } else { "off" },
                    }),
                );
            }
        }
        let file: ConfigFile = serde_json::from_value(json!({ "integration": integrations }))
            .map_err(|e| StoreError::State(e.to_string()))?;
        let resolved =
            settings::resolve_all(&file, &[]).map_err(|e| StoreError::State(e.to_string()))?;
        let settings = Settings::new(resolved, |name, _| Ok(self.secret(name).into_bytes()))
            .map_err(StoreError::State)?;
        self.guard.replace(settings);
        Ok(())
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
        let checked = input.checked().map_err(SaveError::Invalid)?;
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
        now: DateTime<Utc>,
    ) -> Verdict {
        let name = way.integration(customer);
        if self.state(customer, way).is_none() {
            return Verdict::NotProtected;
        }
        let secret = self.secret(&name);
        let token = token.trim().to_string();
        let now = ms(now);
        match self
            .blocking(move |g| g.verify(&secret, &token, ACTION, now))
            .await
        {
            Ok(confirmation) if confirmation.checked => Verdict::Passed,
            Ok(_) => Verdict::NotProtected,
            Err(Reason::Unavailable) => Verdict::Unavailable,
            Err(_) => Verdict::Rejected,
        }
    }

    pub fn challenge(
        &self,
        body: &[u8],
        origin: Option<&str>,
        ip: IpAddr,
        now: DateTime<Utc>,
    ) -> BrowserAnswer {
        self.guard.browser_challenge(body, origin, ip, ms(now))
    }

    pub fn solve(&self, body: &[u8], ip: IpAddr, now: DateTime<Utc>) -> BrowserAnswer {
        self.guard.browser_solve(body, ip, ms(now))
    }

    /// May a page on this `Origin` read the answers (forms on a customer's website)?
    pub fn allowed_origin(&self, origin: &str) -> bool {
        self.guard.allowed_origin(origin)
    }

    /// Switches, the state of each way and its numbers of the last [`DAYS`] days, for the settings page and MCP.
    pub async fn overview(
        self: &Arc<Self>,
        customer: u64,
        now: DateTime<Utc>,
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
        let ways: Vec<Value> = Way::ALL
            .iter()
            .map(|&way| {
                let state = match (switches.enabled, self.state(customer, way)) {
                    (_, Some(true)) => "on",
                    (_, Some(false)) => "off",
                    (true, None) if way == Way::Domain && !has_domain => "not_set_up",
                    (true, None) if way == Way::Forms && switches.form_hosts.is_empty() => {
                        "not_set_up"
                    }
                    _ => "off",
                };
                let shown = numbers.integrations.get(&way.integration(customer));
                let per_day: BTreeMap<u64, (u64, u64)> = shown
                    .map(|s| {
                        s.series
                            .iter()
                            .map(|slot| (slot.time, (slot.passed, slot.rejected)))
                            .collect()
                    })
                    .unwrap_or_default();
                let days: Vec<Value> = (0..DAYS)
                    .map(|i| {
                        let day = first_day + i * verification::DAY_MS;
                        let (passed, rejected) = per_day.get(&day).copied().unwrap_or_default();
                        let date = DateTime::<Utc>::from_timestamp_millis(signed(day))
                            .map(|d| d.format("%Y-%m-%d").to_string())
                            .unwrap_or_default();
                        json!({"day": date, "passed": passed, "rejected": rejected})
                    })
                    .collect();
                json!({
                    "way": way.key(),
                    "state": state,
                    "passed": shown.map_or(0, |s| s.passed),
                    "rejected": shown.map_or(0, |s| s.rejected),
                    "days": days,
                })
            })
            .collect();
        Ok(json!({
            "enabled": switches.enabled,
            "system": switches.system,
            "domain": switches.domain,
            "forms": switches.forms,
            "form_hosts": switches.form_hosts,
            "has_domain": has_domain,
            "ways": ways,
            "status_line": crate::status_line::overview(&self.st.fuer(customer)).await?,
        }))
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
    Store(StoreError),
}

impl From<StoreError> for SaveError {
    fn from(e: StoreError) -> Self {
        SaveError::Store(e)
    }
}
