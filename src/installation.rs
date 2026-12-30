//! Settings of the whole installation (superadmin only): public assistant access (`/mcp`), allowed photo sources and
//! additional proxies. They exist only in the administration (page „Server“). A change takes effect without a restart:
//! immediately in the replica that stores it, in other replicas after at most `NACHLESEN` (`laufend_lesen`).

use crate::benutzer::protokollieren;
use crate::mailserver::MANDANT;
use crate::proxy::TrustedProxies;
use crate::store::{Store, StoreError, millis};
use chrono::{DateTime, Utc};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, RwLock};

const MCP_HTTP: &str = "mcp_http";
const FOTO_QUELLEN: &str = "foto_quellen";
const PROXYS: &str = "proxys_zusatz";
const INTERNE_MAILSERVER: &str = "interne_mailserver";
/// Interval at which every replica rereads the settings.
const NACHLESEN: std::time::Duration = std::time::Duration::from_secs(2);

/// Change from the administration. `None`: stays; empty text: clear the list.
#[derive(Debug, Clone, Default, serde::Deserialize)]
pub struct Aenderung {
    /// In the UI „Assistenten-Zugang“.
    #[serde(alias = "assistent_http")]
    pub mcp_http: Option<bool>,
    pub foto_quellen: Option<String>,
    pub proxys: Option<String>,
    /// In the UI „Mailserver im eigenen Netz“: allows mail server targets on the own machine and in private networks
    /// (the operator's own relay).
    pub interne_mailserver: Option<bool>,
}

impl Aenderung {
    pub fn is_empty(&self) -> bool {
        self.mcp_http.is_none()
            && self.foto_quellen.is_none()
            && self.proxys.is_none()
            && self.interne_mailserver.is_none()
    }
}

/// State of the settings in the memory of the running process.
#[derive(Debug, Default)]
pub struct Installation {
    /// Whether the domain of a new address can take mail (card 103686A2); off until a start turns it on.
    pub address_check: crate::domain_check::DomainCheck,
    mcp_http: AtomicBool,
    /// The operator's approval (page „Server“): mail server targets on the own machine and in private networks.
    interne_ziele: AtomicBool,
    /// Test hook of the E2E build (`NEWSLETTER_MAILSERVER_INTERN`), independent of the database.
    interne_ziele_test: AtomicBool,
    /// Test hook of the E2E build (`NEWSLETTER_LINK_CHECK_LOCAL`): the check of a customer address connects to
    /// this listening address instead of the entered one.
    link_check_local: RwLock<Option<String>>,
    /// Test hook of the E2E build (`NEWSLETTER_DNS_SERVER`): the mail server check asks this DNS server.
    dns_server: RwLock<Option<std::net::SocketAddr>>,
    /// Test hook of the E2E build (`NEWSLETTER_SMTP_TEST_ROOT`): one more trusted root for the connection check.
    smtp_test_root: RwLock<Option<Vec<u8>>>,
    /// Where the AI help calls the Claude API; test hooks of the E2E build (`NEWSLETTER_CLAUDE_API_URL`,
    /// `NEWSLETTER_CLAUDE_TIMEOUT_MS`) change it.
    claude_api: RwLock<crate::ai_assist::Endpoint>,
    foto_quellen: RwLock<Vec<String>>,
    /// Additions to the automatically detected private networks.
    zusatz: RwLock<TrustedProxies>,
    /// How often each person (0: the assistant on this machine) loaded the look of a website since when.
    look_requests: Mutex<HashMap<u64, (DateTime<Utc>, u32)>>,
}

/// Requests for the look of a website per person and minute, administration and assistant together.
const LOOKS_PER_MINUTE: u32 = 10;

impl Installation {
    /// For tests and for startup without database values.
    pub fn neu(mcp_http: bool, foto_quellen: Vec<String>, zusatz: TrustedProxies) -> Arc<Self> {
        Arc::new(Installation {
            address_check: Default::default(),
            mcp_http: AtomicBool::new(mcp_http),
            interne_ziele: AtomicBool::new(false),
            interne_ziele_test: AtomicBool::new(false),
            link_check_local: RwLock::new(None),
            dns_server: RwLock::new(None),
            smtp_test_root: RwLock::new(None),
            claude_api: RwLock::new(crate::ai_assist::Endpoint::default()),
            foto_quellen: RwLock::new(foto_quellen),
            zusatz: RwLock::new(zusatz),
            look_requests: Mutex::default(),
        })
    }

    /// Counts a request for the look of a website; false when this person asked too often.
    pub fn may_load_look(&self, person: Option<u64>, now: DateTime<Utc>) -> bool {
        let mut seen = self.look_requests.lock().unwrap_or_else(|e| e.into_inner());
        seen.retain(|_, (start, _)| (now - *start).abs() < chrono::Duration::minutes(1));
        let (_, n) = seen.entry(person.unwrap_or(0)).or_insert((now, 0));
        *n += 1;
        *n <= LOOKS_PER_MINUTE
    }

    pub async fn laden(st: &Store) -> Result<Arc<Self>, StoreError> {
        let i = Self::neu(false, vec![], TrustedProxies::default());
        i.neu_lesen(st).await?;
        Ok(i)
    }

    /// Reads the state from the database (after startup, in Swarm as soon as the schema exists).
    pub async fn neu_lesen(&self, st: &Store) -> Result<(), StoreError> {
        let rows: Vec<(String, String)> = sqlx::query_as("SELECT name, wert FROM einstellungen")
            .fetch_all(st.pool())
            .await?;
        let wert = |n: &str| rows.iter().find(|(k, _)| k == n).map(|(_, v)| v.as_str());
        // What is in the database was checked when stored; a broken value only switches off.
        let quellen = crate::media::sources(wert(FOTO_QUELLEN).unwrap_or("")).unwrap_or_default();
        let zusatz = TrustedProxies::parse(wert(PROXYS).unwrap_or("")).unwrap_or_default();
        self.mcp_http
            .store(wert(MCP_HTTP) == Some("an"), Ordering::Relaxed);
        self.interne_ziele
            .store(wert(INTERNE_MAILSERVER) == Some("an"), Ordering::Relaxed);
        *self.foto_quellen.write().expect("Sperre") = quellen;
        *self.zusatz.write().expect("Sperre") = zusatz;
        Ok(())
    }

    /// Rereads the state continuously, so that changes from other replicas arrive. An error (database gone, schema not
    /// there yet) is reported once; until then the last state applies.
    pub fn laufend_lesen(self: Arc<Self>, st: Store) {
        tokio::spawn(async move {
            let mut gemeldet = false;
            loop {
                tokio::time::sleep(NACHLESEN).await;
                match self.neu_lesen(&st).await {
                    Ok(()) => gemeldet = false,
                    Err(e) if !gemeldet => {
                        tracing::warn!("Reload installation settings: {e}");
                        gemeldet = true;
                    }
                    Err(_) => {}
                }
            }
        });
    }

    /// Test hook: enables internal mail server targets (`NEWSLETTER_MAILSERVER_INTERN=an`, E2E build only).
    pub fn interne_ziele_erlauben(&self, an: bool) {
        self.interne_ziele_test.store(an, Ordering::Relaxed);
    }

    /// Test hook: check customer addresses against the program's own listening address (E2E build only).
    pub fn link_check_local(&self, listen: Option<String>) {
        *self.link_check_local.write().expect("Sperre") = listen;
    }

    pub fn dns_server(&self, address: Option<std::net::SocketAddr>) {
        *self.dns_server.write().expect("lock") = address;
    }

    pub fn smtp_test_root(&self, pem: Option<Vec<u8>>) {
        *self.smtp_test_root.write().expect("lock") = pem;
    }

    /// Test hooks: another address and time limit for the Claude API (E2E build only).
    pub fn claude_api(&self, url: Option<String>, timeout_ms: Option<u64>) {
        let mut e = crate::ai_assist::Endpoint::default();
        if let Some(u) = url {
            e.base = u;
        }
        if let Some(ms) = timeout_ms {
            e.timeout = std::time::Duration::from_millis(ms);
        }
        *self.claude_api.write().expect("lock") = e;
    }

    pub fn claude_endpoint(&self) -> crate::ai_assist::Endpoint {
        self.claude_api.read().expect("lock").clone()
    }

    /// Where the mail server check looks up DNS records; `None` is the system's resolver.
    pub fn check_dns_server(&self) -> Option<std::net::SocketAddr> {
        *self.dns_server.read().expect("lock")
    }

    pub fn check_test_root(&self) -> Option<Vec<u8>> {
        self.smtp_test_root.read().expect("lock").clone()
    }

    /// Where the check of a customer address connects.
    pub fn link_check_target(&self) -> crate::link_address::CheckTarget {
        match self.link_check_local.read().expect("Sperre").clone() {
            Some(listen) => crate::link_address::CheckTarget::Local(listen),
            None => crate::link_address::CheckTarget::Public {
                internal_allowed: self.interne_ziele(),
            },
        }
    }

    /// Are mail server targets on the own machine and in private networks allowed? Only after the operator's approval.
    pub fn interne_ziele(&self) -> bool {
        self.interne_ziele.load(Ordering::Relaxed)
            || self.interne_ziele_test.load(Ordering::Relaxed)
    }

    /// The operator's approval alone (without the test hook), as the page „Server“ shows it.
    pub fn interne_ziele_freigegeben(&self) -> bool {
        self.interne_ziele.load(Ordering::Relaxed)
    }

    pub fn mcp_http(&self) -> bool {
        self.mcp_http.load(Ordering::Relaxed)
    }

    pub fn foto_quellen(&self) -> Vec<String> {
        self.foto_quellen.read().expect("Sperre").clone()
    }

    /// Proxies whose `X-Forwarded-For` counts: private networks and the additions.
    pub fn proxys(&self) -> TrustedProxies {
        TrustedProxies::automatic(self.zusatz.read().expect("Sperre").clone())
    }

    /// The additions as text, as they appear in the administration.
    pub fn proxys_zusatz_text(&self) -> String {
        self.zusatz
            .read()
            .expect("Sperre")
            .0
            .iter()
            .map(|n| n.to_string())
            .collect::<Vec<_>>()
            .join(", ")
    }

    /// Checks and stores the change and applies it in memory immediately. Error text in everyday language; on error
    /// nothing changes. `public_url` is the address of the installation (public access works with tokens and passwords
    /// and therefore needs https).
    pub async fn setzen(
        &self,
        st: &Store,
        a: &Aenderung,
        public_url: &str,
        von: Option<u64>,
        now: DateTime<Utc>,
    ) -> Result<(), String> {
        if a.mcp_http == Some(true) {
            mcp_adresse_pruefen(public_url)?;
        }
        let quellen = match &a.foto_quellen {
            Some(t) => Some(crate::media::sources(t)?),
            None => None,
        };
        let proxys = match &a.proxys {
            Some(t) => Some(
                TrustedProxies::parse(t)
                    .map_err(|_| format!("Proxy-Adressen: ungültiger Eintrag in {t:?} (erwartet IP-Adresse oder Netz wie 10.0.0.0/8, durch Komma getrennt)"))?,
            ),
            None => None,
        };
        let db = |e: sqlx::Error| format!("Datenbank: {e}");
        let mut tx = st.pool().begin().await.map_err(db)?;
        let mut geaendert = Vec::new();
        let mut schreiben = Vec::new();
        if let Some(an) = a.mcp_http {
            schreiben.push((MCP_HTTP, if an { "an" } else { "aus" }.to_string()));
            geaendert.push("Assistenten-Zugang");
        }
        if let Some(an) = a.interne_mailserver {
            schreiben.push((
                INTERNE_MAILSERVER,
                if an { "an" } else { "aus" }.to_string(),
            ));
            geaendert.push("Mailserver im eigenen Netz");
        }
        if let Some(q) = &quellen {
            schreiben.push((FOTO_QUELLEN, q.join(", ")));
            geaendert.push("Foto-Quellen");
        }
        if let Some(p) = &proxys {
            let text =
                p.0.iter()
                    .map(|n| n.to_string())
                    .collect::<Vec<_>>()
                    .join(", ");
            schreiben.push((PROXYS, text));
            geaendert.push("Proxys");
        }
        for (name, wert) in &schreiben {
            sqlx::query(
                "INSERT INTO einstellungen (name, wert, geaendert_am) VALUES (?, ?, ?) \
                 ON DUPLICATE KEY UPDATE wert = VALUES(wert), geaendert_am = VALUES(geaendert_am)",
            )
            .bind(name)
            .bind(wert)
            .bind(millis(now))
            .execute(&mut *tx)
            .await
            .map_err(db)?;
        }
        if !geaendert.is_empty() {
            protokollieren(
                &mut *tx,
                MANDANT,
                von,
                "web",
                "installation.einstellungen",
                ("installation", None),
                &format!("Geändert: {}", geaendert.join(", ")),
                now,
            )
            .await
            .map_err(|e| e.to_string())?;
        }
        tx.commit().await.map_err(db)?;
        if let Some(an) = a.mcp_http {
            self.mcp_http.store(an, Ordering::Relaxed);
        }
        if let Some(an) = a.interne_mailserver {
            self.interne_ziele.store(an, Ordering::Relaxed);
        }
        if let Some(q) = quellen {
            *self.foto_quellen.write().expect("Sperre") = q;
        }
        if let Some(p) = proxys {
            *self.zusatz.write().expect("Sperre") = p;
        }
        Ok(())
    }
}

/// Public access needs an https address (http is enough locally) without a path.
pub fn mcp_adresse_pruefen(public_url: &str) -> Result<(), String> {
    let u = url::Url::parse(public_url).map_err(|_| format!("Adresse ungültig: {public_url:?}"))?;
    let lokal = matches!(
        u.host(),
        Some(url::Host::Domain("localhost"))
            | Some(url::Host::Ipv4(std::net::Ipv4Addr::LOCALHOST))
            | Some(url::Host::Ipv6(std::net::Ipv6Addr::LOCALHOST))
    );
    if u.scheme() != "https" && !lokal {
        return Err(format!(
            "Der öffentliche Zugang braucht eine https-Adresse; die Adresse der Installation ist {public_url}"
        ));
    }
    if u.path() != "/" || u.query().is_some() {
        return Err(format!(
            "Der öffentliche Zugang braucht eine Adresse ohne Pfad; die Adresse der Installation ist {public_url}"
        ));
    }
    Ok(())
}
