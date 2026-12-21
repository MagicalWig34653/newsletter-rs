//! Einstellungen der ganzen Installation (nur Superadmin): öffentlicher Assistenten-Zugang (`/mcp`), erlaubte
//! Foto-Quellen und zusätzliche Proxys. Sie standen früher in der Umgebung (`NEWSLETTER_MCP_HTTP`,
//! `NEWSLETTER_FOTO_QUELLEN`, `NEWSLETTER_TRUSTED_PROXIES`); beim ersten Start nach dem Update werden sie einmal
//! übernommen (`uebernehmen`), danach gilt nur noch die Verwaltung. Eine Änderung wirkt ohne Neustart: in der
//! Replik, die sie speichert, sofort, in weiteren Repliken nach höchstens `NACHLESEN` (`laufend_lesen`).

use crate::benutzer::protokollieren;
use crate::mailserver::MANDANT;
use crate::proxy::TrustedProxies;
use crate::store::{Store, StoreError, millis};
use chrono::{DateTime, Utc};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, RwLock};

const MCP_HTTP: &str = "mcp_http";
const FOTO_QUELLEN: &str = "foto_quellen";
const PROXYS: &str = "proxys_zusatz";
const INTERNE_MAILSERVER: &str = "interne_mailserver";
const UEBERNOMMEN: &str = "env_uebernommen";
/// Abstand, in dem jede Replik die Einstellungen neu liest.
const NACHLESEN: std::time::Duration = std::time::Duration::from_secs(2);

/// Die Werte der Umgebung, die einmalig übernommen werden.
#[derive(Debug, Clone, Default)]
pub struct EnvInstallation {
    pub mcp_http: bool,
    pub foto_quellen: Vec<String>,
    /// Kommagetrennte Adressen und Netze (`NEWSLETTER_TRUSTED_PROXIES`).
    pub proxys: String,
}

/// Änderung aus der Verwaltung. `None`: bleibt; leerer Text: Liste leeren.
#[derive(Debug, Clone, Default, serde::Deserialize)]
pub struct Aenderung {
    /// In der Oberfläche „Assistenten-Zugang“.
    #[serde(alias = "assistent_http")]
    pub mcp_http: Option<bool>,
    pub foto_quellen: Option<String>,
    pub proxys: Option<String>,
    /// In der Oberfläche „Mailserver im eigenen Netz“: erlaubt Mailserver-Ziele im eigenen Rechner und in privaten
    /// Netzen (eigenes Relay des Betreibers).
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

/// Stand der Einstellungen im Speicher des laufenden Prozesses.
#[derive(Debug, Default)]
pub struct Installation {
    mcp_http: AtomicBool,
    /// Freigabe des Betreibers (Seite „Server“): Mailserver-Ziele im eigenen Rechner und in privaten Netzen.
    interne_ziele: AtomicBool,
    /// Testhaken des E2E-Baus (`NEWSLETTER_MAILSERVER_INTERN`), unabhängig von der Datenbank.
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
    /// Zusätze zu den automatisch erkannten privaten Netzen.
    zusatz: RwLock<TrustedProxies>,
}

impl Installation {
    /// Für Tests und den Start ohne Datenbankwerte.
    pub fn neu(mcp_http: bool, foto_quellen: Vec<String>, zusatz: TrustedProxies) -> Arc<Self> {
        Arc::new(Installation {
            mcp_http: AtomicBool::new(mcp_http),
            interne_ziele: AtomicBool::new(false),
            interne_ziele_test: AtomicBool::new(false),
            link_check_local: RwLock::new(None),
            dns_server: RwLock::new(None),
            smtp_test_root: RwLock::new(None),
            claude_api: RwLock::new(crate::ai_assist::Endpoint::default()),
            foto_quellen: RwLock::new(foto_quellen),
            zusatz: RwLock::new(zusatz),
        })
    }

    pub async fn laden(st: &Store) -> Result<Arc<Self>, StoreError> {
        let i = Self::neu(false, vec![], TrustedProxies::default());
        i.neu_lesen(st).await?;
        Ok(i)
    }

    /// Liest den Stand aus der Datenbank (nach dem Start und nach der verspäteten Übernahme im Swarm).
    pub async fn neu_lesen(&self, st: &Store) -> Result<(), StoreError> {
        let rows: Vec<(String, String)> = sqlx::query_as("SELECT name, wert FROM einstellungen")
            .fetch_all(st.pool())
            .await?;
        let wert = |n: &str| rows.iter().find(|(k, _)| k == n).map(|(_, v)| v.as_str());
        // Was in der Datenbank steht, wurde beim Speichern geprüft; ein kaputter Wert schaltet nur ab.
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

    /// Liest den Stand laufend neu, damit Änderungen aus anderen Repliken ankommen. Ein Fehler (Datenbank weg,
    /// Schema noch nicht da) wird einmal gemeldet; bis dahin gilt der letzte Stand.
    pub fn laufend_lesen(self: Arc<Self>, st: Store) {
        tokio::spawn(async move {
            let mut gemeldet = false;
            loop {
                tokio::time::sleep(NACHLESEN).await;
                match self.neu_lesen(&st).await {
                    Ok(()) => gemeldet = false,
                    Err(e) if !gemeldet => {
                        tracing::warn!("Einstellungen der Installation nachlesen: {e}");
                        gemeldet = true;
                    }
                    Err(_) => {}
                }
            }
        });
    }

    /// Testhaken: schaltet interne Mailserver-Ziele frei (`NEWSLETTER_MAILSERVER_INTERN=an`, nur im E2E-Bau).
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

    /// Sind Mailserver-Ziele im eigenen Rechner und in privaten Netzen erlaubt? Nur nach Freigabe des Betreibers.
    pub fn interne_ziele(&self) -> bool {
        self.interne_ziele.load(Ordering::Relaxed)
            || self.interne_ziele_test.load(Ordering::Relaxed)
    }

    /// Die Freigabe des Betreibers allein (ohne Testhaken), wie sie die Seite „Server“ zeigt.
    pub fn interne_ziele_freigegeben(&self) -> bool {
        self.interne_ziele.load(Ordering::Relaxed)
    }

    pub fn mcp_http(&self) -> bool {
        self.mcp_http.load(Ordering::Relaxed)
    }

    pub fn foto_quellen(&self) -> Vec<String> {
        self.foto_quellen.read().expect("Sperre").clone()
    }

    /// Proxys, deren `X-Forwarded-For` zählt: private Netze und die Zusätze.
    pub fn proxys(&self) -> TrustedProxies {
        TrustedProxies::automatisch(self.zusatz.read().expect("Sperre").clone())
    }

    /// Die Zusätze als Text, wie sie in der Verwaltung stehen.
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

    /// Prüft und speichert die Änderung und übernimmt sie sofort im Speicher. Fehlertext in Alltagssprache;
    /// bei einem Fehler ändert sich nichts. `public_url` ist die Adresse der Installation (der öffentliche
    /// Zugang geht über Tokens und Passwörter und braucht deshalb https).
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

/// Der öffentliche Zugang braucht eine https-Adresse (lokal reicht http) ohne Pfad.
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

/// Übernimmt die Werte der Umgebung einmalig; auch ohne Werte wird der Marker gesetzt. `true`: übernommen.
pub async fn uebernehmen(
    st: &Store,
    env: &EnvInstallation,
    now: DateTime<Utc>,
) -> Result<bool, StoreError> {
    let mut tx = st.pool().begin().await?;
    let schon: Option<String> =
        sqlx::query_scalar("SELECT wert FROM einstellungen WHERE name = ? FOR UPDATE")
            .bind(UEBERNOMMEN)
            .fetch_optional(&mut *tx)
            .await?;
    if schon.is_some() {
        return Ok(false);
    }
    let mut werte = vec![(UEBERNOMMEN, now.to_rfc3339())];
    if env.mcp_http {
        werte.push((MCP_HTTP, "an".into()));
    }
    if !env.foto_quellen.is_empty() {
        werte.push((FOTO_QUELLEN, env.foto_quellen.join(", ")));
    }
    let zusatz = TrustedProxies::parse(&env.proxys)
        .unwrap_or_default()
        .ohne_automatische();
    if !zusatz.0.is_empty() {
        let text = zusatz
            .0
            .iter()
            .map(|n| n.to_string())
            .collect::<Vec<_>>()
            .join(", ");
        werte.push((PROXYS, text));
    }
    for (name, wert) in werte {
        sqlx::query("INSERT INTO einstellungen (name, wert, geaendert_am) VALUES (?, ?, ?)")
            .bind(name)
            .bind(wert)
            .bind(millis(now))
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    Ok(true)
}
