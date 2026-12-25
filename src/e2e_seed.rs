//! Test set-up of an installation (only in builds with the feature `e2e`, never in the shipped program).
//!
//! The end-to-end tests and the picture scripts need a mail server, a few installation switches and some texts
//! before they start. They set them up the way an operator does it in the administration: through the same functions
//! the pages call, not through environment variables of the program.

use crate::config::Config;
use crate::customer::{self, CustomerSettings};
use crate::encryption::EncryptionKey;
use crate::installation::{Aenderung, Installation};
use crate::mail_blocks::Block;
use crate::mailserver::{Eingabe, MANDANT};
use crate::signup_mails::{Kind, default_template};
use crate::store::{Store, StoreError};
use chrono::{DateTime, Utc};

/// What to set up. Everything is optional; an empty seed changes nothing.
#[derive(Debug, Clone, Default)]
pub struct Seed {
    /// `host:port` of the mail server (plain text, no login). Without it no mail server is created.
    pub smtp: Option<String>,
    /// Encryption of the mail server connection: `none` (default, Mailpit speaks no TLS), `starttls`, `required`.
    pub smtp_tls: Option<String>,
    pub smtp_user: Option<String>,
    pub smtp_pass: Option<String>,
    pub sender_name: Option<String>,
    pub sender_address: Option<String>,
    pub per_minute: Option<u32>,
    pub per_hour: Option<u32>,
    pub per_day: Option<u32>,
    pub report_to: Option<String>,
    pub test_addresses: Option<String>,
    pub mcp_http: bool,
    pub proxies: Option<String>,
    pub photo_sources: Option<String>,
    pub heading: Option<String>,
    pub intro: Option<String>,
    pub button: Option<String>,
    pub topic: Option<String>,
    pub accent: Option<String>,
    pub consent_version: Option<String>,
    pub website_key: Option<String>,
    pub turnstile_secret: Option<String>,
}

impl Seed {
    /// Reads `--flag value` pairs and the switch `--mcp-http`.
    pub fn parse(args: &[String]) -> Result<Seed, String> {
        let mut seed = Seed::default();
        let mut it = args.iter();
        while let Some(flag) = it.next() {
            if flag == "--mcp-http" {
                seed.mcp_http = true;
                continue;
            }
            let value = it
                .next()
                .cloned()
                .ok_or_else(|| format!("{flag}: value missing"))?;
            let number = |v: &str| {
                v.parse::<u32>()
                    .map_err(|_| format!("{flag}: not a number: {v:?}"))
            };
            match flag.as_str() {
                "--smtp" => seed.smtp = Some(value),
                "--smtp-tls" => seed.smtp_tls = Some(value),
                "--smtp-user" => seed.smtp_user = Some(value),
                "--smtp-pass" => seed.smtp_pass = Some(value),
                "--sender-name" => seed.sender_name = Some(value),
                "--sender-address" => seed.sender_address = Some(value),
                "--per-minute" => seed.per_minute = Some(number(&value)?),
                "--per-hour" => seed.per_hour = Some(number(&value)?),
                "--per-day" => seed.per_day = Some(number(&value)?),
                "--report-to" => seed.report_to = Some(value),
                "--test-addresses" => seed.test_addresses = Some(value),
                "--proxies" => seed.proxies = Some(value),
                "--photo-sources" => seed.photo_sources = Some(value),
                "--heading" => seed.heading = Some(value),
                "--intro" => seed.intro = Some(value),
                "--button" => seed.button = Some(value),
                "--topic" => seed.topic = Some(value),
                "--accent" => seed.accent = Some(value),
                "--consent-version" => seed.consent_version = Some(value),
                "--website-key" => seed.website_key = Some(value),
                "--turnstile-secret" => seed.turnstile_secret = Some(value),
                _ => return Err(format!("unknown flag {flag:?}")),
            }
        }
        Ok(seed)
    }

    fn customer_details(&self) -> Option<CustomerSettings> {
        let any = [
            &self.topic,
            &self.accent,
            &self.report_to,
            &self.test_addresses,
            &self.website_key,
            &self.turnstile_secret,
        ]
        .iter()
        .any(|v| v.is_some());
        any.then(|| CustomerSettings {
            thema: self.topic.clone(),
            akzentfarbe: self.accent.clone(),
            rueckmeldung_an: self.report_to.clone(),
            pruefadressen: self.test_addresses.clone(),
            website_schluessel: self.website_key.clone(),
            ..Default::default()
        })
    }

    fn change(&self) -> Option<Aenderung> {
        (self.mcp_http || self.proxies.is_some() || self.photo_sources.is_some()).then(|| {
            Aenderung {
                mcp_http: self.mcp_http.then_some(true),
                proxys: self.proxies.clone(),
                foto_quellen: self.photo_sources.clone(),
                ..Default::default()
            }
        })
    }
}

/// Sets the installation up as the seed says. The database is migrated (the store connects the normal way).
pub async fn apply(
    store: &Store,
    key: &EncryptionKey,
    public_url: &str,
    seed: &Seed,
) -> Result<(), String> {
    // Seeding is test setup, not an action in the administration: leave no audit entries behind.
    let before: i64 =
        sqlx::query_scalar("SELECT CAST(COALESCE(MAX(id), 0) AS SIGNED) FROM audit_log")
            .fetch_one(store.pool())
            .await
            .map_err(|e| format!("audit log: {e}"))?;
    apply_changes(store, key, public_url, seed).await?;
    sqlx::query("DELETE FROM audit_log WHERE id > ?")
        .bind(before)
        .execute(store.pool())
        .await
        .map_err(|e| format!("audit log: {e}"))?;
    Ok(())
}

/// Publishes the signup page of the first customer's standard newsletter with the seeded words.
async fn signup_page(store: &Store, seed: &Seed, now: DateTime<Utc>) -> Result<(), StoreError> {
    let store = store.fuer(MANDANT);
    let Some(newsletter) = store.newsletter_liste().await?.into_iter().next() else {
        return Ok(());
    };
    let kind = Kind::PageSignup;
    let mut page = default_template(kind, false, false);
    if let Some(heading) = &seed.heading {
        page.subject.clone_from(heading);
    }
    for block in page.blocks.iter_mut().flatten() {
        match block {
            Block::Text { text, .. } => {
                if let Some(intro) = &seed.intro {
                    text.clone_from(intro);
                }
            }
            Block::Form { button_label, .. } => {
                if let Some(button) = &seed.button {
                    button_label.clone_from(button);
                }
            }
            _ => {}
        }
    }
    page.text = crate::mail_blocks::render_text(page.blocks.as_deref().unwrap_or_default());
    store
        .signup_mail_save(newsletter.id, kind, &page, "e2e", now)
        .await?;
    store.signup_mail_tested(newsletter.id, kind, now).await?;
    store
        .signup_mail_publish(newsletter.id, kind, "e2e", now)
        .await
}

async fn apply_changes(
    store: &Store,
    key: &EncryptionKey,
    public_url: &str,
    seed: &Seed,
) -> Result<(), String> {
    let now = Utc::now();
    let fail = |what: &str, e: &dyn std::fmt::Display| format!("{what}: {e}");
    if let Some(details) = seed.customer_details() {
        let details = details.validate()?;
        customer::save_settings(store, &details, key, None, now)
            .await
            .map_err(|e| fail("customer details", &e))?;
        // The customer-wide Turnstile secret of the earlier setup is no longer editable in the administration; the
        // forms have their own. Tests that still need the old value set it straight in the table.
        if let Some(secret) = &seed.turnstile_secret {
            sqlx::query("UPDATE mandanten SET turnstile_secret = ? WHERE id = ?")
                .bind(key.encrypt(secret))
                .bind(MANDANT)
                .execute(store.pool())
                .await
                .map_err(|e| fail("turnstile secret", &e))?;
        }
        // Newsletter 1 starts with the values of the customer, like a customer created in the administration.
        sqlx::query(
            "UPDATE newsletters n JOIN mandanten m ON m.id = n.mandant_id SET \
               n.thema = COALESCE(n.thema, m.thema), n.akzentfarbe = COALESCE(n.akzentfarbe, m.akzentfarbe), \
               n.rueckmeldung_an = COALESCE(n.rueckmeldung_an, m.rueckmeldung_an), \
               n.pruefadressen = COALESCE(n.pruefadressen, m.pruefadressen), \
               n.website_schluessel = COALESCE(n.website_schluessel, m.website_schluessel), \
               n.turnstile_secret = COALESCE(n.turnstile_secret, m.turnstile_secret) \
             WHERE n.mandant_id = ? AND n.standard = 1",
        )
        .bind(MANDANT)
        .execute(store.pool())
        .await
        .map_err(|e| fail("newsletter 1", &e))?;
    }
    if seed.heading.is_some() || seed.intro.is_some() || seed.button.is_some() {
        signup_page(store, seed, now)
            .await
            .map_err(|e| fail("signup page", &e))?;
    }
    if let Some(version) = &seed.consent_version {
        sqlx::query(
            "UPDATE newsletters SET einwilligung_version = ? WHERE mandant_id = ? AND standard = 1",
        )
        .bind(version)
        .bind(MANDANT)
        .execute(store.pool())
        .await
        .map_err(|e| fail("consent version", &e))?;
    }
    if let Some(change) = seed.change() {
        let installation = Installation::neu(false, vec![], Default::default());
        installation
            .setzen(store, &change, public_url, None, now)
            .await?;
    }
    if let Some(smtp) = &seed.smtp {
        let (host, port) = smtp
            .rsplit_once(':')
            .and_then(|(h, p)| Some((h, p.parse::<u16>().ok()?)))
            .ok_or_else(|| format!("--smtp expects host:port, got {smtp:?}"))?;
        let server = Eingabe {
            bezeichnung: host.into(),
            host: host.into(),
            port: port.into(),
            tls: seed.smtp_tls.clone().unwrap_or_else(|| "none".into()),
            benutzer: seed.smtp_user.clone().unwrap_or_default(),
            passwort: seed.smtp_pass.clone(),
            absender_name: seed
                .sender_name
                .clone()
                .unwrap_or_else(|| "Beispielpraxis".into()),
            absender_adresse: seed
                .sender_address
                .clone()
                .unwrap_or_else(|| "newsletter@example.test".into()),
            pro_minute: seed.per_minute.unwrap_or(10),
            pro_stunde: seed.per_hour.unwrap_or(60),
            pro_tag: seed.per_day.unwrap_or(500),
            standard: true,
            ..Default::default()
        };
        store
            .mailserver_anlegen(&server, key, now)
            .await
            .map_err(|e| fail("mail server", &e))?;
    }
    Ok(())
}

/// `newsletter e2e-seed [flags]`: the same for the scripts.
pub async fn run(cfg: &Config, args: &[String]) -> Result<(), String> {
    let seed = Seed::parse(args)?;
    let store = Store::connect(&cfg.database_url)
        .await
        .map_err(|e| e.to_string())?;
    apply(&store, &cfg.schluessel, &cfg.public_url, &seed).await
}
