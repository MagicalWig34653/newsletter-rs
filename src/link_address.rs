//! Address in mails per customer (card 9BE7E000, concept `docs/konzept/kundendomain.md`).
//!
//! Every reader link is built from [`crate::customer::Mandant::basis`]; this module stores which address that is
//! and maps incoming hosts to customers. Ways: `system` (address of the newsletter system, as before),
//! `subdomain` (own subdomain of the customer, way B), `website` (PHP page on the customer's website, way A).

use crate::customer::Customer;
use crate::store::{Store, StoreError};
use chrono::{DateTime, Utc};

pub const MODE_SYSTEM: &str = "system";
/// Only for one form: the customer's address again.
pub const MODE_DEFAULT: &str = "default";
pub const MODE_SUBDOMAIN: &str = "subdomain";
pub const MODE_WEBSITE: &str = "website";

/// Path the check calls on the entered address; answered on every host (the address is not saved yet).
pub const CHECK_PATH: &str = "/.well-known/newsletter-link-check";

/// The customer a host belongs to.
#[derive(Debug, Clone)]
pub struct CustomerHost {
    pub mandant: u64,
    /// Path segment of the customer on the system address (`/c/<kennung>`); `None` for the first customer.
    pub kennung: Option<String>,
    pub host: String,
}

/// Result of looking up a host.
#[derive(Debug, Clone)]
pub enum HostMatch {
    /// The host belongs to a customer.
    Customer(CustomerHost),
    /// Unknown host while at least one customer address exists.
    Unknown,
    /// No customer has an address yet: everything stays as before.
    NoneConfigured,
}

/// Host without port, lowercase (`Host` header or `X-Forwarded-Host`).
pub fn host_only(value: &str) -> String {
    let v = value.trim().to_ascii_lowercase();
    if let Some(rest) = v.strip_prefix('[') {
        // IPv6 literal: "[::1]:8080"
        return rest.split(']').next().unwrap_or_default().to_string();
    }
    v.split(':')
        .next()
        .unwrap_or_default()
        .trim_end_matches('.')
        .to_string()
}

/// Checks and normalizes an entered subdomain (`https://News.Example.test/` → `news.example.test`).
pub fn normalize_host(input: &str, system_host: &str) -> Result<String, String> {
    const HELP: &str = "Bitte nur die Adresse eintragen, zum Beispiel news.ihre-praxis.de.";
    let mut h = input.trim().to_ascii_lowercase();
    for scheme in ["https://", "http://"] {
        if let Some(rest) = h.strip_prefix(scheme) {
            h = rest.to_string();
        }
    }
    let h = h.trim_end_matches('/').trim_end_matches('.').to_string();
    if h.is_empty() {
        return Err(format!("Die Adresse fehlt. {HELP}"));
    }
    if h.contains(['/', '?', '#', ':', '@']) {
        return Err(format!(
            "Die Adresse darf keinen Pfad und keinen Port enthalten. {HELP}"
        ));
    }
    if h.parse::<std::net::IpAddr>().is_ok() {
        return Err(format!("Eine IP-Adresse geht hier nicht. {HELP}"));
    }
    let labels: Vec<&str> = h.split('.').collect();
    let label_ok = |l: &&str| {
        !l.is_empty()
            && l.len() <= 63
            && !l.starts_with('-')
            && !l.ends_with('-')
            && l.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
    };
    if h.len() > 253 || labels.len() < 3 || !labels.iter().all(label_ok) {
        return Err(format!(
            "Das ist keine gültige eigene Domain. Sie braucht einen eigenen Teil vor der Domain. {HELP}"
        ));
    }
    if h == system_host {
        return Err(
            "Das ist die Adresse des Newsletter-Systems selbst. Bitte eine Adresse Ihrer eigenen \
                    Domain eintragen."
                .into(),
        );
    }
    Ok(h)
}

/// Checks an entered page on the customer's website (way A): `https://…/newsletter.php` without parameters.
/// `allow_http` only with the E2E test hook.
pub fn normalize_page_url(input: &str, allow_http: bool) -> Result<String, String> {
    const HELP: &str = "Bitte die vollständige Adresse der Seite eintragen, zum Beispiel https://www.ihre-praxis.de/newsletter.php.";
    let u = url::Url::parse(input.trim())
        .map_err(|_| format!("Das ist keine gültige Adresse. {HELP}"))?;
    let scheme_ok = u.scheme() == "https" || (allow_http && u.scheme() == "http");
    if !scheme_ok || u.host_str().is_none() {
        return Err(format!("Die Adresse muss mit https:// beginnen. {HELP}"));
    }
    if !u.username().is_empty() || u.query().is_some() || u.fragment().is_some() {
        return Err(format!(
            "Die Adresse darf keine Parameter enthalten. {HELP}"
        ));
    }
    if !u.path().ends_with(".php") {
        return Err(format!(
            "Die Adresse muss auf die PHP-Seite zeigen (endet auf .php). {HELP}"
        ));
    }
    Ok(u.to_string())
}

/// Saves a checked page on the customer's website as the address in mails.
pub async fn set_website(
    st: &Store,
    mandant: u64,
    url: &str,
    now: DateTime<Utc>,
) -> Result<(), StoreError> {
    sqlx::query(
        "UPDATE mandanten SET link_mode = 'website', link_url = ?, link_checked_at = ? WHERE id = ?",
    )
    .bind(url)
    .bind(now)
    .bind(mandant)
    .execute(st.pool())
    .await?;
    Ok(())
}

/// Answer the page on the website gives to a check challenge (HMAC-SHA256 with the website key, hex).
pub fn website_check_answer(website_key: &str, challenge: &str) -> String {
    use hmac::{KeyInit, Mac};
    let mut m = hmac::Hmac::<sha2::Sha256>::new_from_slice(website_key.as_bytes())
        .expect("HMAC takes any key length");
    m.update(b"link-check\n");
    m.update(challenge.as_bytes());
    crate::util::hex(&m.finalize().into_bytes())
}

/// Calls the page on the customer's website and checks that it answers with the customer's website key.
pub async fn check_website(
    url: &str,
    website_key: &str,
    target: &CheckTarget,
) -> Result<(), String> {
    let challenge = crate::links::new_token();
    let expected = website_check_answer(website_key, &challenge);
    let full = format!("{url}?action=check&c={challenge}");
    let request = match target {
        CheckTarget::Local(_) => client(None).get(&full),
        CheckTarget::Public { internal_allowed } => {
            let parsed = url::Url::parse(url).map_err(|e| e.to_string())?;
            let host = parsed.host_str().unwrap_or_default().to_string();
            let addrs = crate::mailserver::ziel_aufloesen(&host, 443, *internal_allowed, None)
                .await
                .map_err(|_| {
                    format!("Die Adresse {host} lässt sich nicht erreichen. Bitte die Adresse der Seite prüfen.")
                })?;
            client(Some((&host, std::net::SocketAddr::new(addrs[0], 443)))).get(&full)
        }
    };
    let response = request.send().await.map_err(|_| {
        format!("Die Seite {url} antwortet nicht. Bitte prüfen, ob newsletter.php hochgeladen ist und die Adresse stimmt.")
    })?;
    let status = response.status();
    let body = response.text().await.unwrap_or_default();
    if status.is_success() && body.trim() == expected {
        return Ok(());
    }
    if status == reqwest::StatusCode::NOT_FOUND {
        return Err(format!(
            "Unter {url} gibt es keine Seite. Bitte den Upload und die Adresse ansehen."
        ));
    }
    Err("Die Seite antwortet, aber der Schlüssel passt nicht. Bitte den Pfad zur Schlüsseldatei in newsletter.php \
         ansehen oder eine neue Schlüsseldatei erzeugen."
        .into())
}

/// Which customer a host belongs to.
pub async fn lookup(st: &Store, host: &str) -> Result<HostMatch, StoreError> {
    let row: Option<(u64, Option<String>)> = sqlx::query_as(
        "SELECT h.mandant_id, m.kennung FROM customer_hosts h JOIN mandanten m ON m.id = h.mandant_id \
         WHERE h.host = ?",
    )
    .bind(host)
    .fetch_optional(st.pool())
    .await?;
    if let Some((mandant, kennung)) = row {
        return Ok(HostMatch::Customer(CustomerHost {
            mandant,
            kennung,
            host: host.to_string(),
        }));
    }
    let any: Option<u64> = sqlx::query_scalar("SELECT mandant_id FROM customer_hosts LIMIT 1")
        .fetch_optional(st.pool())
        .await?;
    Ok(if any.is_some() {
        HostMatch::Unknown
    } else {
        HostMatch::NoneConfigured
    })
}

/// Hosts of a customer, the current one first.
pub async fn hosts(st: &Store, mandant: u64) -> Result<Vec<String>, StoreError> {
    Ok(sqlx::query_scalar(
        "SELECT h.host FROM customer_hosts h JOIN mandanten m ON m.id = h.mandant_id WHERE h.mandant_id = ? \
         AND NOT EXISTS (SELECT 1 FROM optin_ways w WHERE w.mandant_id = h.mandant_id AND w.link_host = h.host) \
         ORDER BY (m.link_url = CONCAT('https://', h.host)) DESC, h.created_at DESC",
    )
    .bind(mandant)
    .fetch_all(st.pool())
    .await?)
}

/// Adds a host to the customer's hosts unless it is already there. Refused if it belongs to another customer.
async fn claim_host(
    tx: &mut sqlx::Transaction<'_, sqlx::MySql>,
    customer: u64,
    host: &str,
    now: DateTime<Utc>,
) -> Result<(), StoreError> {
    let owner: Option<u64> =
        sqlx::query_scalar("SELECT mandant_id FROM customer_hosts WHERE host = ? FOR UPDATE")
            .bind(host)
            .fetch_optional(&mut **tx)
            .await?;
    match owner {
        Some(m) if m != customer => {
            return Err(StoreError::State(
                "Diese Adresse gehört schon zu einem anderen Newsletter.".into(),
            ));
        }
        Some(_) => {}
        None => {
            sqlx::query(
                "INSERT INTO customer_hosts (host, mandant_id, created_at) VALUES (?, ?, ?)",
            )
            .bind(host)
            .bind(customer)
            .bind(now)
            .execute(&mut **tx)
            .await?;
        }
    }
    Ok(())
}

/// Saves a checked subdomain as the address in mails. Refused if the host belongs to another customer.
pub async fn set_subdomain(
    st: &Store,
    mandant: u64,
    host: &str,
    now: DateTime<Utc>,
) -> Result<(), StoreError> {
    let mut tx = st.pool().begin().await?;
    claim_host(&mut tx, mandant, host, now).await?;
    sqlx::query(
        "UPDATE mandanten SET link_mode = 'subdomain', link_url = ?, link_checked_at = ? WHERE id = ?",
    )
    .bind(format!("https://{host}"))
    .bind(now)
    .bind(mandant)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(())
}

/// Why an entered address was not saved. `field` names the input (`link_host` or `link_page`).
#[derive(Debug)]
pub enum AddressError {
    Input {
        field: &'static str,
        message: String,
    },
    Store(StoreError),
}

impl From<StoreError> for AddressError {
    fn from(e: StoreError) -> Self {
        AddressError::Store(e)
    }
}

/// What a check of an entered address needs.
pub struct Checker<'a> {
    pub store: &'a Store,
    pub key: &'a crate::encryption::EncryptionKey,
    pub target: CheckTarget,
    pub public_url: &'a str,
}

impl Checker<'_> {
    /// Normalizes an own subdomain and checks that it is free and reaches this program.
    pub async fn subdomain(&self, customer: u64, input: &str) -> Result<String, AddressError> {
        let wrong = |message: String| AddressError::Input {
            field: "link_host",
            message,
        };
        let host = normalize_host(input, &crate::host_routing::system_host(self.public_url))
            .map_err(wrong)?;
        // An address of another customer is refused before the check (the check would pass on it).
        if let HostMatch::Customer(c) = lookup(self.store, &host).await?
            && c.mandant != customer
        {
            return Err(wrong(
                "Diese Adresse gehört schon zu einem anderen Newsletter.".into(),
            ));
        }
        check_subdomain(&host, self.key, &self.target)
            .await
            .map_err(wrong)?;
        Ok(host)
    }

    /// Normalizes a page on the customer's website and checks that it answers with the customer's website key.
    pub async fn page(&self, customer: u64, input: &str) -> Result<String, AddressError> {
        let wrong = |message: String| AddressError::Input {
            field: "link_page",
            message,
        };
        let local = matches!(self.target, CheckTarget::Local(_));
        let url = normalize_page_url(input, local).map_err(wrong)?;
        let k = self.store.fuer(customer).customer().await?;
        let Some(key) = k
            .website_schluessel
            .as_deref()
            .and_then(|v| self.key.decrypt(v).ok())
        else {
            return Err(wrong(
                "Es gibt noch keinen Schlüssel für die Website. Bitte zuerst die Schlüsseldatei erzeugen.".into(),
            ));
        };
        check_website(&url, &key, &self.target)
            .await
            .map_err(wrong)?;
        Ok(url)
    }

    /// Checks the customer's saved address the way it was set up (`link_mode`), with the same answer as when it
    /// was saved in the administration. The system address needs no check.
    pub async fn saved(&self, customer: &Customer) -> Result<(), AddressError> {
        let url = customer.link_url.as_deref().unwrap_or_default();
        match customer.link_mode.as_str() {
            MODE_WEBSITE => self.page(customer.id, url).await?,
            MODE_SUBDOMAIN => self.subdomain(customer.id, url).await?,
            _ => return Ok(()),
        };
        Ok(())
    }

    /// Checks and saves the address of one form. `mode`: `default` (the customer's address), `subdomain` (`host`)
    /// or `website` (`url`). Returns the saved host and page.
    pub async fn form_address(
        &self,
        customer: u64,
        way: u64,
        mode: &str,
        host: &str,
        url: &str,
        now: DateTime<Utc>,
    ) -> Result<(Option<String>, Option<String>), AddressError> {
        let (host, page) = match mode {
            MODE_DEFAULT => (None, None),
            MODE_SUBDOMAIN => (Some(self.subdomain(customer, host).await?), None),
            MODE_WEBSITE => (None, Some(self.page(customer, url).await?)),
            _ => {
                return Err(AddressError::Store(StoreError::State(
                    "Bitte einen Weg wählen.".into(),
                )));
            }
        };
        set_form_address(
            self.store,
            customer,
            way,
            host.as_deref(),
            page.as_deref(),
            now,
        )
        .await?;
        Ok((host, page))
    }
}

/// Own address for the confirmation link of one opt-in form: a subdomain (`host`, way B) or a page on the customer's
/// website (`page`, way A); both `None`: the customer's address again. A new host is added to the customer's hosts;
/// one of another customer is refused.
pub async fn set_form_address(
    st: &Store,
    mandant: u64,
    way: u64,
    host: Option<&str>,
    page: Option<&str>,
    now: DateTime<Utc>,
) -> Result<(), StoreError> {
    let mut tx = st.pool().begin().await?;
    if let Some(host) = host {
        claim_host(&mut tx, mandant, host, now).await?;
    }
    let r = sqlx::query(
        "UPDATE optin_ways SET link_host = ?, link_page = ? WHERE id = ? AND mandant_id = ?",
    )
    .bind(host)
    .bind(page)
    .bind(way)
    .bind(mandant)
    .execute(&mut *tx)
    .await?;
    if r.rows_affected() == 0 {
        let exists: Option<u64> =
            sqlx::query_scalar("SELECT id FROM optin_ways WHERE id = ? AND mandant_id = ?")
                .bind(way)
                .bind(mandant)
                .fetch_optional(&mut *tx)
                .await?;
        if exists.is_none() {
            return Err(StoreError::NotFound);
        }
    }
    tx.commit().await?;
    Ok(())
}

/// Back to the address of the newsletter system. Earlier hosts stay with the customer (old mails).
pub async fn set_system(st: &Store, mandant: u64) -> Result<(), StoreError> {
    sqlx::query(
        "UPDATE mandanten SET link_mode = 'system', link_url = NULL, link_checked_at = NULL WHERE id = ?",
    )
    .bind(mandant)
    .execute(st.pool())
    .await?;
    Ok(())
}

/// Removes an earlier host that is not the current address; links of old mails on it stop working.
pub async fn remove_host(st: &Store, mandant: u64, host: &str) -> Result<(), StoreError> {
    let r = sqlx::query(
        "DELETE h FROM customer_hosts h JOIN mandanten m ON m.id = h.mandant_id \
         WHERE h.host = ? AND h.mandant_id = ? AND NOT (m.link_url <=> CONCAT('https://', h.host)) \
         AND NOT EXISTS (SELECT 1 FROM optin_ways w WHERE w.mandant_id = h.mandant_id AND w.link_host = h.host)",
    )
    .bind(host)
    .bind(mandant)
    .execute(st.pool())
    .await?;
    if r.rows_affected() == 0 {
        return Err(StoreError::NotFound);
    }
    Ok(())
}

/// The customer a reader token (confirm, unsubscribe, tag signup) belongs to.
pub async fn token_customer(st: &Store, token: &str) -> Result<Option<u64>, StoreError> {
    // A link from a mail to several tags also names the campaign.
    let (token, _) = crate::tags::split_link(token);
    if token.is_empty() {
        return Ok(None);
    }
    // nl-frei: Öffentlicher Weg (reader link without a session; only the customer of the token is read)
    Ok(sqlx::query_scalar(
        "SELECT mandant_id FROM contacts WHERE confirm_token = ? OR unsubscribe_token = ? \
         UNION ALL SELECT c.mandant_id FROM abos a JOIN contacts c ON c.id = a.contact_id \
           WHERE a.confirm_token = ? OR a.unsubscribe_token = ? \
         UNION ALL SELECT mandant_id FROM tag_anmeldungen WHERE token = ? \
         UNION ALL SELECT c.mandant_id FROM abos a JOIN contacts c ON c.id = a.contact_id WHERE a.used_confirm_token = ? \
         UNION ALL SELECT c.mandant_id FROM former_link_tokens f JOIN contacts c ON c.id = f.contact_id \
           WHERE f.token = ? LIMIT 1",
    )
    .bind(token)
    .bind(token)
    .bind(token)
    .bind(token)
    .bind(token)
    .bind(token)
    .bind(token)
    .fetch_optional(st.pool())
    .await?)
}

/// Whether something was ever assigned between the two customers (directly or through others): then reader links of
/// the one are valid on the addresses of the other.
pub async fn same_link_group(st: &Store, a: u64, b: u64) -> Result<bool, StoreError> {
    if a == b {
        return Ok(true);
    }
    let groups: i64 = sqlx::query_scalar(
        "SELECT COUNT(DISTINCT COALESCE(link_group, id)) FROM mandanten WHERE id IN (?, ?)",
    )
    .bind(a)
    .bind(b)
    .fetch_one(st.pool())
    .await?;
    Ok(groups == 1)
}

/// Answer of this installation to a check challenge (HMAC with the encryption key).
pub fn check_answer(key: &crate::encryption::EncryptionKey, challenge: &str) -> String {
    key.mac("link-check", challenge)
}

/// Where the check connects: normally the entered address via https; with the E2E test hook the program's own
/// listening address (the `Host` header still names the entered address).
#[derive(Debug, Clone)]
pub enum CheckTarget {
    Public { internal_allowed: bool },
    Local(String),
}

fn client(resolve: Option<(&str, std::net::SocketAddr)>) -> reqwest::Client {
    let mut b = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(std::time::Duration::from_secs(10))
        .user_agent("newsletter-link-check");
    if let Some((host, addr)) = resolve {
        b = b.resolve(host, addr);
    }
    b.build().expect("HTTP client")
}

/// Calls the entered subdomain and checks that this installation answers there. Error texts in plain words.
pub async fn check_subdomain(
    host: &str,
    key: &crate::encryption::EncryptionKey,
    target: &CheckTarget,
) -> Result<(), String> {
    let challenge = crate::links::new_token();
    let expected = check_answer(key, &challenge);
    let request = match target {
        CheckTarget::Local(listen) => client(None)
            .get(format!("http://{listen}{CHECK_PATH}?c={challenge}"))
            .header(reqwest::header::HOST, host),
        CheckTarget::Public { internal_allowed } => {
            let addrs = crate::mailserver::ziel_aufloesen(host, 443, *internal_allowed, None)
                .await
                .map_err(|e| match e {
                    crate::mailserver::ZielFehler::NichtGefunden => format!(
                        "Die Adresse {host} ist im DNS noch nicht zu finden. Bitte den DNS-Eintrag anlegen \
                         (das dauert manchmal bis zu einer Stunde) und dann noch einmal prüfen."
                    ),
                    crate::mailserver::ZielFehler::Intern => format!(
                        "Die Adresse {host} zeigt auf ein privates Netz. Bitte den DNS-Eintrag auf die öffentliche \
                         Adresse des Servers setzen."
                    ),
                })?;
            client(Some((host, std::net::SocketAddr::new(addrs[0], 443))))
                .get(format!("https://{host}{CHECK_PATH}?c={challenge}"))
        }
    };
    let response = request.send().await.map_err(|e| {
        if e.is_timeout() || e.is_connect() {
            format!(
                "Unter {host} antwortet kein Server. Bitte den DNS-Eintrag prüfen. Stimmt er, muss die Adresse noch \
                 freigeschaltet werden: Das macht, wer den Server betreut (Reverse-Proxy)."
            )
        } else {
            format!(
                "Unter {host} gibt es noch keine sichere Verbindung (https). Wer den Server betreut, muss das \
                 Zertifikat für diese Adresse einrichten."
            )
        }
    })?;
    let status = response.status();
    let body = response.text().await.unwrap_or_default();
    if status.is_success() && body.trim() == expected {
        return Ok(());
    }
    Err(format!(
        "Unter {host} antwortet ein Server, aber nicht dieses Newsletter-System. Wer den Server betreut, muss \
         {host} auf den Newsletter leiten (Reverse-Proxy, mit dem ursprünglichen Host)."
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn host_only_strips_port_and_case() {
        assert_eq!(host_only("News.Example.test:443"), "news.example.test");
        assert_eq!(host_only("127.0.0.1:8080"), "127.0.0.1");
        assert_eq!(host_only("[::1]:8080"), "::1");
        assert_eq!(host_only("example.test."), "example.test");
    }

    #[test]
    fn normalize_accepts_subdomains_only() {
        assert_eq!(
            normalize_host(" https://News.Beispiel.example.test/ ", "nl.example.test").unwrap(),
            "news.beispiel.example.test"
        );
        for bad in [
            "",
            "127.0.0.1",
            "example.test",
            "news.example.test:8443",
            "news.example.test/pfad",
            "nicht gültig.example.test",
            "-x.example.test",
            "nl.example.test",
        ] {
            assert!(normalize_host(bad, "nl.example.test").is_err(), "{bad}");
        }
    }

    /// Whoever sets up the address reads this: it says who has to act, the technical word only beside it.
    #[tokio::test]
    async fn a_failed_check_says_who_has_to_act() {
        let key = crate::encryption::test_key();
        // Nothing listens on port 1.
        let target = CheckTarget::Local("127.0.0.1:1".into());
        let text = check_subdomain("news.example.test", &key, &target)
            .await
            .unwrap_err();
        assert!(text.contains("wer den Server betreut"), "{text}");
        assert!(!text.contains("im Reverse-Proxy"), "{text}");
    }
}
