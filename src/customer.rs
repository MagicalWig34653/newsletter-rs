//! Customers (concept customers, stage 2): create, rename, their own settings (color, texts, feedback,
//! website connection) and the rotation of the key that protects the secrets in the database.

use crate::benutzer::protokollieren;
use crate::config::{MAX_TEXT, Texts};
use crate::encryption::EncryptionKey;
use crate::store::{Store, StoreError, millis};
use chrono::{DateTime, Utc};
use std::collections::HashMap;

/// Accent color when the customer has none set.
pub const DEFAULT_COLOR: &str = "#0054a3";

#[derive(Debug, Clone, Default, sqlx::FromRow)]
pub struct Customer {
    pub id: u64,
    pub name: String,
    /// Part of the addresses (`/c/<kennung>/…`); empty for the first customer. Stays the same on renaming so that
    /// links in sent mails keep working.
    pub kennung: Option<String>,
    pub akzentfarbe: Option<String>,
    pub thema: Option<String>,
    /// Links below the public pages; without an entry there is none.
    pub datenschutz_url: Option<String>,
    pub impressum_url: Option<String>,
    /// Addresses for the feedback after a send, comma-separated.
    pub rueckmeldung_an: Option<String>,
    /// Addresses the assistant sends test mails to, comma-separated.
    pub pruefadressen: Option<String>,
    /// Encrypted (`v1:…`).
    pub website_schluessel: Option<String>,
    /// Encrypted (`v1:…`).
    pub turnstile_secret: Option<String>,
    /// Way of the address in mails: `system`, `subdomain` (see [`crate::link_address`]).
    pub link_mode: String,
    /// Checked base of all reader links (`https://news.…`); `None`: the address of the newsletter system.
    pub link_url: Option<String>,
    /// Off: the signup page answers with a neutral page; links from mails and opt-in forms keep working.
    pub signup_page: bool,
    /// Signing up again without a tag sends the mail "Sie sind bereits angemeldet".
    pub already_subscribed_mail: bool,
    pub contact_name: Option<String>,
    pub contact_street: Option<String>,
    /// Postcode and town.
    pub contact_city: Option<String>,
    pub contact_phone: Option<String>,
    pub contact_email: Option<String>,
    pub contact_website: Option<String>,
    /// The medium shown as logo in system mails and reader pages.
    pub logo_media_id: Option<u64>,
    /// Logo for dark backgrounds; without one the logo sits on a white field there.
    pub logo_dark_media_id: Option<u64>,
    /// Font of reader pages and mails (`sans`, `serif`, `verdana`); `None`: sans-serif.
    pub font: Option<String>,
    /// The medium shown in the browser tab and on the home screen (see [`crate::reader_symbol`]).
    pub symbol_media_id: Option<u64>,
    /// Own title, description and image of the link preview (see [`crate::link_preview`]).
    pub share_title: Option<String>,
    pub share_description: Option<String>,
    pub share_media_id: Option<u64>,
    /// Deactivated since then (see [`crate::customer_lifecycle`]).
    pub archived_at: Option<chrono::NaiveDateTime>,
    pub archived_by: Option<String>,
    /// What the media may take (1 MB = 1,000,000 bytes), see [`crate::media::Storage`].
    pub storage_limit_mb: u32,
}

macro_rules! select_customer {
    ($rest:literal) => {
        concat!(
            "SELECT id, name, kennung, akzentfarbe, thema, rueckmeldung_an, ",
            "pruefadressen, website_schluessel, turnstile_secret, datenschutz_url, impressum_url, link_mode, link_url, signup_page, already_subscribed_mail, ",
            "contact_name, contact_street, contact_city, contact_phone, contact_email, contact_website, logo_media_id, logo_dark_media_id, font, symbol_media_id, ",
            "share_title, share_description, share_media_id, ",
            "archived_at, archived_by, storage_limit_mb FROM mandanten ",
            $rest
        )
    };
}

/// Comma-separated addresses as a list.
pub fn split_addresses(s: &str) -> Vec<String> {
    s.split(',')
        .map(str::trim)
        .filter(|a| !a.is_empty())
        .map(String::from)
        .collect()
}

impl Customer {
    /// Where the public pages of this customer live: the one place every reader link is built from. The checked
    /// customer address if there is one, otherwise the system address (`/c/<kennung>` for further customers).
    pub fn base_url(&self, public_url: &str) -> String {
        if let Some(url) = &self.link_url {
            return url.clone();
        }
        self.system_base_url(public_url)
    }

    /// Base of a confirmation link: the form's own address (`https://host` or a website page) if it has one,
    /// otherwise [`Customer::base_url`].
    pub fn confirm_base_url(&self, public_url: &str, form_base: Option<&str>) -> String {
        match form_base {
            Some(b) => b.to_string(),
            None => self.base_url(public_url),
        }
    }

    /// Where the signup page lives. A website connected by the PHP library only serves the confirm and unsubscribe
    /// links of mails, so its signup page stays on the system address.
    pub fn signup_url(&self, public_url: &str) -> String {
        let base = if self.link_mode == "website" {
            self.system_base_url(public_url)
        } else {
            self.base_url(public_url)
        };
        format!("{}/subscribe", base.trim_end_matches('/'))
    }

    /// The public pages on the system address; they stay valid for links in older mails.
    pub fn system_base_url(&self, public_url: &str) -> String {
        match &self.kennung {
            Some(k) => format!("{public_url}/c/{k}"),
            None => public_url.to_string(),
        }
    }

    /// The customer's own topic, if any.
    pub fn texts(&self) -> Texts {
        Texts {
            topic: self.thema.clone().unwrap_or_default(),
        }
    }

    /// The customer's own color, otherwise the default color.
    pub fn contact(&self) -> Contact {
        Contact {
            name: self.contact_name.clone(),
            street: self.contact_street.clone(),
            city: self.contact_city.clone(),
            phone: self.contact_phone.clone(),
            email: self.contact_email.clone(),
            website: self.contact_website.clone(),
        }
    }

    pub fn color(&self) -> &str {
        self.akzentfarbe.as_deref().unwrap_or(DEFAULT_COLOR)
    }

    pub fn feedback_addresses(&self) -> Vec<String> {
        self.rueckmeldung_an
            .as_deref()
            .map(split_addresses)
            .unwrap_or_default()
    }

    pub fn test_addresses(&self) -> Vec<String> {
        self.pruefadressen
            .as_deref()
            .map(split_addresses)
            .unwrap_or_default()
    }
}

/// Change of a customer's settings. `None`: unchanged; empty: back to the default or removed.
#[derive(Debug, Default, Clone, serde::Deserialize)]
pub struct CustomerSettings {
    pub akzentfarbe: Option<String>,
    pub thema: Option<String>,
    pub datenschutz_url: Option<String>,
    pub impressum_url: Option<String>,
    pub rueckmeldung_an: Option<String>,
    pub pruefadressen: Option<String>,
    pub website_schluessel: Option<String>,
    /// Belongs to the signup form (default newsletter), not to the customer.
    pub bestaetigungsmail: Option<bool>,
    pub signup_page: Option<bool>,
    pub already_subscribed_mail: Option<bool>,
    pub contact_name: Option<String>,
    pub contact_street: Option<String>,
    pub contact_city: Option<String>,
    pub contact_phone: Option<String>,
    pub contact_email: Option<String>,
    pub contact_website: Option<String>,
    /// Id of a medium; empty removes the logo.
    pub logo_media_id: Option<String>,
    /// Id of a medium for dark backgrounds; empty removes it.
    pub logo_dark_media_id: Option<String>,
    /// `sans`, `serif` or `verdana`; empty returns to sans.
    pub font: Option<String>,
    /// Id of a medium; empty returns to the neutral mark.
    pub symbol_media_id: Option<String>,
    /// Link preview; empty goes back to name and logo.
    pub share_title: Option<String>,
    pub share_description: Option<String>,
    pub share_media_id: Option<String>,
}

/// Contact details of a newsletter as readers see them; only what is filled in.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize)]
pub struct Contact {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub street: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub city: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub phone: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub email: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub website: Option<String>,
}

impl Contact {
    pub fn is_empty(&self) -> bool {
        *self == Contact::default()
    }
}

/// Checks and trims the contact fields; the message starts with the field's label.
fn check_contact(a: &mut CustomerSettings) -> Result<(), String> {
    for (field, label, max) in [
        (&mut a.contact_name, "Name oder Einrichtung", 200),
        (&mut a.contact_street, "Straße und Hausnummer", 200),
        (&mut a.contact_city, "PLZ und Ort", 200),
        (&mut a.contact_phone, "Telefon", 40),
        (&mut a.contact_email, "E-Mail", 254),
        (&mut a.contact_website, "Website", MAX_URL_LEN),
    ] {
        let Some(v) = field else { continue };
        *v = v.trim().to_string();
        if v.chars().count() > max || v.chars().any(char::is_control) {
            return Err(format!(
                "{label}: bitte eine Zeile mit höchstens {max} Zeichen."
            ));
        }
    }
    if let Some(v) = &a.contact_phone
        && !v.is_empty()
        && !(v.chars().filter(char::is_ascii_digit).count() >= 3
            && v.chars()
                .all(|c| c.is_ascii_digit() || "+-/(). ".contains(c)))
    {
        return Err("Telefon: bitte eine Telefonnummer, z. B. +49 30 1234567.".into());
    }
    if let Some(v) = &mut a.contact_email
        && !v.is_empty()
    {
        *v = crate::web::normalize_email(v).ok_or("E-Mail: bitte eine gültige E-Mail-Adresse.")?;
    }
    if let Some(v) = &a.contact_website
        && !v.is_empty()
        && !is_web_url(v)
    {
        return Err("Website: bitte die ganze Adresse mit https:// am Anfang.".into());
    }
    for (value, label) in [
        (&mut a.logo_media_id, "Logo"),
        (&mut a.logo_dark_media_id, "Logo"),
        (&mut a.symbol_media_id, "Symbol"),
    ] {
        if let Some(v) = value {
            *v = v.trim().to_string();
            if !v.is_empty() && v.parse::<u64>().is_err() {
                return Err(format!("{label}: bitte ein Bild aus „Medien“ wählen."));
            }
        }
    }
    if let Some(v) = &mut a.font {
        *v = v.trim().to_ascii_lowercase();
        if !v.is_empty() && !crate::theme::FONTS.contains(&v.as_str()) {
            return Err("Schrift: bitte eine der angebotenen Schriften wählen.".into());
        }
    }
    for (value, label, max) in [
        (
            &mut a.share_title,
            "Titel der Link-Vorschau",
            crate::link_preview::MAX_TITLE,
        ),
        (
            &mut a.share_description,
            "Beschreibung der Link-Vorschau",
            crate::link_preview::MAX_DESCRIPTION,
        ),
    ] {
        if let Some(v) = value {
            *v = v.split_whitespace().collect::<Vec<_>>().join(" ");
            if v.chars().count() > max {
                return Err(format!("{label}: höchstens {max} Zeichen."));
            }
        }
    }
    if let Some(v) = &mut a.share_media_id {
        *v = v.trim().to_string();
        if !v.is_empty() && v.parse::<u64>().is_err() {
            return Err("Bild der Link-Vorschau: bitte ein Bild aus „Medien“ wählen.".into());
        }
    }
    Ok(())
}

/// Length of the columns `datenschutz_url` and `impressum_url`.
const MAX_URL_LEN: usize = 500;

/// Full web addresses only: what is stored here is linked publicly (no `javascript:`, no relative path).
pub(crate) fn is_web_url(s: &str) -> bool {
    let lower = s.to_ascii_lowercase();
    (lower.starts_with("https://") || lower.starts_with("http://"))
        && s.chars().count() <= MAX_URL_LEN
        && !s.chars().any(|c| c.is_whitespace() || c.is_control())
        && url::Url::parse(s).is_ok_and(|u| u.host_str().is_some())
}

impl CustomerSettings {
    /// Checks and tidies the input; error text in everyday language.
    pub fn validate(mut self) -> Result<CustomerSettings, String> {
        check_contact(&mut self)?;
        for (field, name, max) in [(&mut self.thema, "Thema", MAX_TEXT)] {
            let Some(v) = field else { continue };
            *v = v.trim().to_string();
            if v.chars().count() > max || v.chars().any(char::is_control) {
                return Err(format!(
                    "{name}: bitte eine Zeile mit höchstens {max} Zeichen."
                ));
            }
        }
        if let Some(f) = &mut self.akzentfarbe {
            *f = f.trim().to_ascii_lowercase();
            let valid = f.is_empty()
                || (f.len() == 7
                    && f.starts_with('#')
                    && f[1..].chars().all(|c| c.is_ascii_hexdigit()));
            if !valid {
                return Err("Akzentfarbe: bitte in der Form #0054a3.".into());
            }
        }
        for (field, name) in [
            (&mut self.datenschutz_url, "Datenschutz"),
            (&mut self.impressum_url, "Impressum"),
        ] {
            let Some(v) = field else { continue };
            *v = v.trim().to_string();
            if !v.is_empty() && !is_web_url(v) {
                return Err(format!(
                    "{name}: bitte die ganze Adresse mit https:// am Anfang, ohne Leerzeichen (höchstens {MAX_URL_LEN} Zeichen)."
                ));
            }
        }
        for field in [&mut self.rueckmeldung_an, &mut self.pruefadressen] {
            let Some(v) = field else { continue };
            let mut valid = Vec::new();
            for a in split_addresses(v) {
                valid.push(
                    crate::web::normalize_email(&a)
                        .ok_or_else(|| format!("Keine gültige E-Mail-Adresse: {a}"))?,
                );
            }
            if valid.len() > 10 {
                return Err("Höchstens zehn Adressen.".into());
            }
            *v = valid.join(", ");
        }
        Ok(self)
    }
}

impl Store {
    /// The customer of this store handle.
    pub async fn customer(&self) -> Result<Customer, StoreError> {
        sqlx::query_as(select_customer!("WHERE id = ?"))
            .bind(self.mandant())
            .fetch_optional(self.pool())
            .await?
            .ok_or(StoreError::NotFound)
    }
}

/// All customers, the first one first.
pub async fn list_all(st: &Store) -> Result<Vec<Customer>, StoreError> {
    Ok(sqlx::query_as(select_customer!("ORDER BY id"))
        .fetch_all(st.pool())
        .await?)
}

/// The customers that are not deactivated: everything a person can choose.
pub async fn active(st: &Store) -> Result<Vec<Customer>, StoreError> {
    let mut customers = list_all(st).await?;
    customers.retain(|m| m.archived_at.is_none());
    Ok(customers)
}

pub async fn by_key(st: &Store, kennung: &str) -> Result<Customer, StoreError> {
    let current: Option<Customer> = sqlx::query_as(select_customer!("WHERE kennung = ?"))
        .bind(kennung)
        .fetch_optional(st.pool())
        .await?;
    if let Some(m) = current {
        return Ok(m);
    }
    sqlx::query_as(select_customer!(
        "WHERE id = (SELECT mandant_id FROM former_customer_slugs WHERE slug = ?)"
    ))
    .bind(kennung)
    .fetch_optional(st.pool())
    .await?
    .ok_or(StoreError::NotFound)
}

/// Former addresses per newsletter, in alphabetical order.
pub async fn former_addresses(st: &Store) -> Result<HashMap<u64, Vec<String>>, StoreError> {
    let rows: Vec<(u64, String)> =
        sqlx::query_as("SELECT mandant_id, slug FROM former_customer_slugs ORDER BY slug")
            .fetch_all(st.pool())
            .await?;
    let mut all: HashMap<u64, Vec<String>> = HashMap::new();
    for (id, slug) in rows {
        all.entry(id).or_default().push(slug);
    }
    Ok(all)
}

/// An address for the public pages that nobody else has or ever had. Locks all newsletters until the transaction
/// ends, so two changes cannot take the same one.
async fn check_address(
    tx: &mut sqlx::Transaction<'_, sqlx::MySql>,
    address: &str,
    except: u64,
) -> Result<(), StoreError> {
    let refuse = |text: &str| Err(StoreError::State(text.into()));
    if address.is_empty() {
        return refuse("Bitte einen Kurznamen eingeben.");
    }
    if !address
        .bytes()
        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
    {
        return refuse("Nur kleine Buchstaben, Ziffern und Bindestriche.");
    }
    if address.len() > 40 {
        return refuse("Höchstens 40 Zeichen.");
    }
    sqlx::query("SELECT id FROM mandanten FOR UPDATE")
        .fetch_all(&mut **tx)
        .await?;
    let taken: i64 = sqlx::query_scalar(
        "SELECT (SELECT COUNT(*) FROM mandanten WHERE kennung = ? AND id <> ?) \
         + (SELECT COUNT(*) FROM former_customer_slugs WHERE slug = ? AND mandant_id <> ?) \
         + (SELECT COUNT(*) FROM deleted_customers WHERE customer_key = ?)",
    )
    .bind(address)
    .bind(except)
    .bind(address)
    .bind(except)
    .bind(address)
    .fetch_one(&mut **tx)
    .await?;
    if taken > 0 {
        return refuse("Diese Adresse ist schon vergeben. Bitte eine andere wählen.");
    }
    // The assistant finds a newsletter by name or address, so another one's name would point to the wrong one.
    let a_name: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM mandanten WHERE LOWER(name) = ? AND id <> ?")
            .bind(address)
            .bind(except)
            .fetch_one(&mut **tx)
            .await?;
    if a_name > 0 {
        return refuse(
            "Dieser Kurzname ist der Name eines anderen Newsletters. Bitte einen anderen wählen.",
        );
    }
    Ok(())
}

/// Which input a refused [`create_with_address`] or [`update`] is about, and why.
pub type InputError = (&'static str, StoreError);

fn name_error(e: impl Into<StoreError>) -> InputError {
    ("name", e.into())
}

fn address_error(e: impl Into<StoreError>) -> InputError {
    ("address", e.into())
}

/// Key derived from the name: lowercase letters, digits and hyphens; `fallback` if nothing remains.
pub(crate) fn key_from(name: &str, fallback: &str) -> String {
    let mut k = String::new();
    for c in name.to_lowercase().chars() {
        match c {
            'ä' => k.push_str("ae"),
            'ö' => k.push_str("oe"),
            'ü' => k.push_str("ue"),
            'ß' => k.push_str("ss"),
            c if c.is_ascii_alphanumeric() => k.push(c),
            _ if !k.is_empty() && !k.ends_with('-') => k.push('-'),
            _ => {}
        }
    }
    k.truncate(36);
    let k = k.trim_end_matches('-');
    if k.is_empty() {
        fallback.into()
    } else {
        k.into()
    }
}

pub(crate) async fn check_name(
    tx: &mut sqlx::Transaction<'_, sqlx::MySql>,
    name: &str,
    except: u64,
) -> Result<String, StoreError> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 100 || name.chars().any(char::is_control) {
        return Err(StoreError::State(
            "Bitte einen Namen (bis 100 Zeichen) eingeben.".into(),
        ));
    }
    let names: Vec<(u64, String)> = sqlx::query_as("SELECT id, name FROM mandanten FOR UPDATE")
        .fetch_all(&mut **tx)
        .await?;
    if names
        .iter()
        .any(|(id, n)| *id != except && n.to_lowercase() == name.to_lowercase())
    {
        return Err(StoreError::State(
            "Einen Newsletter mit diesem Namen gibt es schon.".into(),
        ));
    }
    Ok(name.to_string())
}

/// Creates a newsletter. Roles are the same for every newsletter, so there is nothing to set up for rights.
pub async fn create(
    st: &Store,
    name: &str,
    actor: Option<u64>,
    now: DateTime<Utc>,
) -> Result<u64, StoreError> {
    create_with_address(st, name, None, actor, now)
        .await
        .map_err(|(_, e)| e)
}

/// [`create`] with a chosen address; without one (or an empty one) it follows from the name.
pub async fn create_with_address(
    st: &Store,
    name: &str,
    address: Option<&str>,
    actor: Option<u64>,
    now: DateTime<Utc>,
) -> Result<u64, InputError> {
    let mut tx = st.pool().begin().await.map_err(name_error)?;
    let name = check_name(&mut tx, name, 0).await.map_err(name_error)?;
    let chosen = address.map(str::trim).filter(|a| !a.is_empty());
    if let Some(a) = chosen {
        check_address(&mut tx, a, 0).await.map_err(address_error)?;
    }
    let base_url = key_from(&name, "kunde");
    let mut kennung = chosen.map_or_else(|| base_url.clone(), String::from);
    let mut n = 1;
    while chosen.is_none() {
        // Never a former address or that of a deleted customer: links in old mails must not lead to the new one.
        let hits: i64 = sqlx::query_scalar(
            "SELECT (SELECT COUNT(*) FROM mandanten WHERE kennung = ?) \
             + (SELECT COUNT(*) FROM former_customer_slugs WHERE slug = ?) \
             + (SELECT COUNT(*) FROM deleted_customers WHERE customer_key = ?)",
        )
        .bind(&kennung)
        .bind(&kennung)
        .bind(&kennung)
        .fetch_one(&mut *tx)
        .await
        .map_err(name_error)?;
        if hits == 0 {
            break;
        }
        n += 1;
        kennung = format!("{base_url}-{n}");
    }
    let id = sqlx::query(
        "INSERT INTO mandanten (name, kennung, created_at, env_uebernommen, website_uebernommen) \
         VALUES (?, ?, ?, ?, ?)",
    )
    .bind(&name)
    .bind(&kennung)
    .bind(millis(now))
    .bind(millis(now))
    .bind(millis(now))
    .execute(&mut *tx)
    .await
    .map_err(name_error)?
    .last_insert_id();
    crate::newsletter::newsletter_1_anlegen(&mut tx, id)
        .await
        .map_err(name_error)?;
    protokollieren(
        &mut *tx,
        id,
        actor,
        "web",
        "kunde.anlegen",
        ("mandant", Some(id)),
        &name,
        now,
    )
    .await
    .map_err(name_error)?;
    tx.commit().await.map_err(name_error)?;
    Ok(id)
}

pub async fn rename(
    st: &Store,
    id: u64,
    name: &str,
    way: &str,
    actor: Option<u64>,
    now: DateTime<Utc>,
) -> Result<(), StoreError> {
    update(st, id, name, None, way, actor, now)
        .await
        .map_err(|(_, e)| e)
}

/// Saves the name and, if given, the address of the public pages, both or neither. The address before stays valid.
/// The first newsletter has no address of its own (its pages are at the root) and gets none.
pub async fn update(
    st: &Store,
    id: u64,
    name: &str,
    address: Option<&str>,
    way: &str,
    actor: Option<u64>,
    now: DateTime<Utc>,
) -> Result<(), InputError> {
    let mut tx = st.pool().begin().await.map_err(name_error)?;
    let name = check_name(&mut tx, name, id).await.map_err(name_error)?;
    let row: Option<(String, Option<String>)> =
        sqlx::query_as("SELECT name, kennung FROM mandanten WHERE id = ?")
            .bind(id)
            .fetch_optional(&mut *tx)
            .await
            .map_err(name_error)?;
    let Some((old_name, current)) = row else {
        return Err(name_error(StoreError::NotFound));
    };
    let changed = address
        .map(str::trim)
        .filter(|a| Some(*a) != current.as_deref());
    if let Some(new) = changed {
        let Some(old) = &current else {
            return Err(address_error(StoreError::State(
                "Der erste Newsletter hat keinen Kurznamen in seiner Adresse.".into(),
            )));
        };
        check_address(&mut tx, new, id)
            .await
            .map_err(address_error)?;
        // Going back to a former address takes it off that list.
        sqlx::query("DELETE FROM former_customer_slugs WHERE slug = ?")
            .bind(new)
            .execute(&mut *tx)
            .await
            .map_err(address_error)?;
        sqlx::query("INSERT INTO former_customer_slugs (slug, mandant_id) VALUES (?, ?)")
            .bind(old)
            .bind(id)
            .execute(&mut *tx)
            .await
            .map_err(address_error)?;
        sqlx::query("UPDATE mandanten SET kennung = ? WHERE id = ?")
            .bind(new)
            .bind(id)
            .execute(&mut *tx)
            .await
            .map_err(address_error)?;
        protokollieren(
            &mut *tx,
            id,
            actor,
            way,
            "newsletter.address",
            ("mandant", Some(id)),
            &format!("{old} → {new}"),
            now,
        )
        .await
        .map_err(address_error)?;
    }
    if address.is_none() || name != old_name {
        sqlx::query("UPDATE mandanten SET name = ? WHERE id = ?")
            .bind(&name)
            .bind(id)
            .execute(&mut *tx)
            .await
            .map_err(name_error)?;
        // The one list inside carries the same name; with several, each keeps its own.
        sqlx::query(
            "UPDATE newsletters SET name = ? WHERE mandant_id = ? \
             AND (SELECT COUNT(*) FROM (SELECT id FROM newsletters WHERE mandant_id = ?) AS one) = 1",
        )
        .bind(&name)
        .bind(id)
        .bind(id)
        .execute(&mut *tx)
        .await
        .map_err(name_error)?;
        protokollieren(
            &mut *tx,
            id,
            actor,
            way,
            "kunde.umbenennen",
            ("mandant", Some(id)),
            &name,
            now,
        )
        .await
        .map_err(name_error)?;
    }
    tx.commit().await.map_err(name_error)?;
    Ok(())
}

/// A storage limit a person can enter.
pub fn check_storage_limit(mb: u64) -> Result<u32, String> {
    u32::try_from(mb)
        .ok()
        .filter(|n| (1..=crate::media::MAX_STORAGE_MB).contains(n))
        .ok_or_else(|| "Bitte eine ganze Zahl von 1 bis 1.000.000 (MB) eingeben.".into())
}

/// Sets how much the media of the newsletter may take. Only for who manages all newsletters (the caller checks).
pub async fn set_storage_limit(
    st: &Store,
    id: u64,
    mb: u32,
    way: &str,
    actor: Option<u64>,
    now: DateTime<Utc>,
) -> Result<(), StoreError> {
    let mut tx = st.pool().begin().await?;
    let old: u32 =
        sqlx::query_scalar("SELECT storage_limit_mb FROM mandanten WHERE id = ? FOR UPDATE")
            .bind(id)
            .fetch_optional(&mut *tx)
            .await?
            .ok_or(StoreError::NotFound)?;
    if old != mb {
        sqlx::query("UPDATE mandanten SET storage_limit_mb = ? WHERE id = ?")
            .bind(mb)
            .bind(id)
            .execute(&mut *tx)
            .await?;
        protokollieren(
            &mut *tx,
            id,
            actor,
            way,
            "newsletter.storage_limit",
            ("mandant", Some(id)),
            &format!("{old} MB → {mb} MB"),
            now,
        )
        .await?;
    }
    tx.commit().await?;
    Ok(())
}

/// Saves checked settings ([`CustomerSettings::validate`]) for the customer of the handle; secrets encrypted.
pub async fn save_settings(
    st: &Store,
    a: &CustomerSettings,
    s: &EncryptionKey,
    actor: Option<u64>,
    now: DateTime<Utc>,
) -> Result<(), StoreError> {
    save_settings_via(st, a, s, "web", actor, now).await
}

/// [`save_settings`] with the way of the change for the log (`web`, `mcp`).
pub async fn save_settings_via(
    st: &Store,
    a: &CustomerSettings,
    s: &EncryptionKey,
    way: &str,
    actor: Option<u64>,
    now: DateTime<Utc>,
) -> Result<(), StoreError> {
    let seal = |v: &Option<String>| {
        v.as_ref().map(|x| {
            if x.is_empty() {
                String::new()
            } else {
                s.encrypt(x)
            }
        })
    };
    let columns: [(&str, &str, Option<String>); 20] = [
        ("akzentfarbe", "Farbe", a.akzentfarbe.clone()),
        ("thema", "Thema", a.thema.clone()),
        (
            "datenschutz_url",
            "Datenschutz-Link",
            a.datenschutz_url.clone(),
        ),
        ("impressum_url", "Impressum-Link", a.impressum_url.clone()),
        ("rueckmeldung_an", "Rückmeldung", a.rueckmeldung_an.clone()),
        ("pruefadressen", "Prüfadressen", a.pruefadressen.clone()),
        (
            "website_schluessel",
            "Website-Schlüssel",
            seal(&a.website_schluessel),
        ),
        ("contact_name", "Kontakt: Name", a.contact_name.clone()),
        (
            "contact_street",
            "Kontakt: Straße",
            a.contact_street.clone(),
        ),
        (
            "contact_city",
            "Kontakt: PLZ und Ort",
            a.contact_city.clone(),
        ),
        ("contact_phone", "Kontakt: Telefon", a.contact_phone.clone()),
        ("contact_email", "Kontakt: E-Mail", a.contact_email.clone()),
        (
            "contact_website",
            "Kontakt: Website",
            a.contact_website.clone(),
        ),
        ("logo_media_id", "Logo", a.logo_media_id.clone()),
        (
            "logo_dark_media_id",
            "Logo für dunklen Hintergrund",
            a.logo_dark_media_id.clone(),
        ),
        ("font", "Schrift", a.font.clone()),
        ("share_title", "Link-Vorschau: Titel", a.share_title.clone()),
        (
            "share_description",
            "Link-Vorschau: Beschreibung",
            a.share_description.clone(),
        ),
        (
            "share_media_id",
            "Link-Vorschau: Bild",
            a.share_media_id.clone(),
        ),
        ("symbol_media_id", "Symbol", a.symbol_media_id.clone()),
    ];
    // Only images of this newsletter's own "Medien".
    for (id, label) in [
        (a.logo_media_id.as_deref(), "Logo"),
        (
            a.logo_dark_media_id.as_deref(),
            "Logo für dunklen Hintergrund",
        ),
        (a.share_media_id.as_deref(), "Bild der Link-Vorschau"),
        (a.symbol_media_id.as_deref(), "Symbol"),
    ] {
        let Some(id) = id.filter(|v| !v.is_empty()) else {
            continue;
        };
        let own: Option<u64> = sqlx::query_scalar(
            "SELECT id FROM media WHERE id = ? AND customer_id = ? AND mime LIKE 'image/%'",
        )
        .bind(id)
        .bind(st.mandant())
        .fetch_optional(st.pool())
        .await?;
        if own.is_none() {
            return Err(StoreError::State(format!(
                "{label}: Dieses Bild gibt es unter „Medien“ nicht."
            )));
        }
    }
    let mut tx = st.pool().begin().await?;
    let mut changed_names = Vec::new();
    for (column, name, value) in columns {
        let Some(value) = value else { continue };
        // Whoever maintains the website connection here is never overwritten by the environment again.
        if column == "website_schluessel" {
            sqlx::query(
                "UPDATE mandanten SET website_uebernommen = COALESCE(website_uebernommen, ?) WHERE id = ?",
            )
            .bind(millis(now))
            .bind(st.mandant())
            .execute(&mut *tx)
            .await?;
        }
        let clears = value.is_empty();
        let q = format!("UPDATE mandanten SET {column} = NULLIF(?, '') WHERE id = ?");
        sqlx::query(sqlx::AssertSqlSafe(q))
            .bind(value)
            .bind(st.mandant())
            .execute(&mut *tx)
            .await?;
        // Removing the connection also removes the customer-wide Turnstile secret of the earlier setup; the
        // secret keys of the forms belong to the forms.
        if column == "website_schluessel" && clears {
            sqlx::query("UPDATE mandanten SET turnstile_secret = NULL WHERE id = ?")
                .bind(st.mandant())
                .execute(&mut *tx)
                .await?;
        }
        changed_names.push(name);
    }
    if let Some(on) = a.signup_page {
        sqlx::query("UPDATE mandanten SET signup_page = ? WHERE id = ?")
            .bind(on)
            .bind(st.mandant())
            .execute(&mut *tx)
            .await?;
        changed_names.push(if on {
            "Anmeldeseite eingeschaltet"
        } else {
            "Anmeldeseite ausgeschaltet"
        });
    }
    if let Some(on) = a.already_subscribed_mail {
        sqlx::query("UPDATE mandanten SET already_subscribed_mail = ? WHERE id = ?")
            .bind(on)
            .bind(st.mandant())
            .execute(&mut *tx)
            .await?;
        changed_names.push(if on {
            "Mail „bereits angemeldet“ eingeschaltet"
        } else {
            "Mail „bereits angemeldet“ ausgeschaltet"
        });
    }
    if let Some(on) = a.bestaetigungsmail {
        sqlx::query(
            "UPDATE newsletters SET bestaetigungsmail = ? WHERE mandant_id = ? AND standard = 1",
        )
        .bind(on)
        .bind(st.mandant())
        .execute(&mut *tx)
        .await?;
        changed_names.push(crate::newsletter::mail_wort(on));
    }
    protokollieren(
        &mut *tx,
        st.mandant(),
        actor,
        way,
        "kunde.angaben",
        ("mandant", Some(st.mandant())),
        &format!("Geändert: {}", changed_names.join(", ")),
        now,
    )
    .await?;
    tx.commit().await?;
    Ok(())
}

/// Re-encrypts all secrets of the database from the old to the new key, in one transaction.
/// What is already readable with the new key stays; returns the number of newly encrypted values.
/// If a value matches neither key, the rotation is aborted and nothing changes.
pub async fn rotate_key(
    st: &Store,
    old_key: &EncryptionKey,
    new_key: &EncryptionKey,
) -> Result<u64, StoreError> {
    let mut tx = st.pool().begin().await?;
    let mut n = 0;
    for (table, column) in [
        ("mailserver", "passwort"),
        ("mailserver", "bounce_password"),
        ("mandanten", "website_schluessel"),
        ("mandanten", "turnstile_secret"),
        ("users", "totp_geheimnis"),
        // One website connection per newsletter (copy of “Newsletter 1”, own values later).
        ("newsletters", "website_schluessel"),
        ("newsletters", "turnstile_secret"),
        // The secret key of each form.
        ("optin_ways", "turnstile_secret"),
        // The own DKIM key of each sender.
        ("senders", "dkim_private_key"),
    ] {
        let q = format!(
            "SELECT id, {column} FROM {table} WHERE {column} IS NOT NULL AND {column} <> '' FOR UPDATE"
        );
        let rows: Vec<(u64, String)> = sqlx::query_as(sqlx::AssertSqlSafe(q))
            .fetch_all(&mut *tx)
            .await?;
        for (id, value) in rows {
            if new_key.decrypt(&value).is_ok() {
                continue;
            }
            let clear = old_key.decrypt(&value).map_err(|_| {
                StoreError::State(format!(
                    "{table}.{column} (ID {id}) ist weder mit dem alten noch mit dem neuen Schlüssel lesbar"
                ))
            })?;
            let q = format!("UPDATE {table} SET {column} = ? WHERE id = ?");
            sqlx::query(sqlx::AssertSqlSafe(q))
                .bind(new_key.encrypt(&clear))
                .bind(id)
                .execute(&mut *tx)
                .await?;
            n += 1;
        }
    }
    // The settings have no id; the Claude API key is the one encrypted value among them.
    let ai_key: Option<String> = sqlx::query_scalar(
        "SELECT wert FROM einstellungen WHERE name = 'claude_api_key' AND wert <> '' FOR UPDATE",
    )
    .fetch_optional(&mut *tx)
    .await?;
    if let Some(value) = ai_key.filter(|v| new_key.decrypt(v).is_err()) {
        let plain = old_key.decrypt(&value).map_err(|_| {
            StoreError::State(
                "einstellungen.claude_api_key ist weder mit dem alten noch mit dem neuen Schlüssel lesbar".into(),
            )
        })?;
        sqlx::query("UPDATE einstellungen SET wert = ? WHERE name = 'claude_api_key'")
            .bind(new_key.encrypt(&plain))
            .execute(&mut *tx)
            .await?;
        n += 1;
    }
    // The sender key kept with a release that has not finished yet.
    // nl-frei: Systemlauf: key rotation at program start, no view of a person
    let released: Vec<(u64, String)> = sqlx::query_as(
        "SELECT id, approved_config FROM campaigns WHERE status <> 'done' AND approved_config IS NOT NULL \
         FOR UPDATE",
    )
    .fetch_all(&mut *tx)
    .await?;
    for (id, text) in released {
        let Ok(mut config) = serde_json::from_str::<crate::mailserver::SendConfig>(&text) else {
            continue;
        };
        let Some(signature) = config
            .signature
            .as_mut()
            .filter(|s| !s.encrypted_key.is_empty())
        else {
            continue;
        };
        if new_key.decrypt(&signature.encrypted_key).is_ok() {
            continue;
        }
        let plain = old_key.decrypt(&signature.encrypted_key).map_err(|_| {
            StoreError::State(format!(
                "campaigns.approved_config (ID {id}) ist weder mit dem alten noch mit dem neuen Schlüssel lesbar"
            ))
        })?;
        signature.encrypted_key = new_key.encrypt(&plain);
        // nl-frei: Systemlauf: key rotation at program start, no view of a person
        sqlx::query("UPDATE campaigns SET approved_config = ? WHERE id = ?")
            .bind(serde_json::to_string(&config).unwrap_or_default())
            .bind(id)
            .execute(&mut *tx)
            .await?;
        n += 1;
    }
    tx.commit().await?;
    Ok(n)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_is_fit_for_addresses() {
        assert_eq!(
            key_from("Beispielverein Süd", "kunde"),
            "beispielverein-sued"
        );
        assert_eq!(key_from("  A & B GmbH!  ", "kunde"), "a-b-gmbh");
        assert_eq!(key_from("…", "kunde"), "kunde");
    }
}
