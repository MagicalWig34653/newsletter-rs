//! Kunden (Mandanten, Konzept Mandanten Stufe 2): anlegen, umbenennen, eigene Angaben (Farbe, Texte,
//! Rückmeldung, Website-Anbindung) und der Wechsel des Schlüssels, mit dem Geheimnisse in der Datenbank liegen.

use crate::benutzer::protokollieren;
use crate::config::{MAX_BUTTON, MAX_INTRO, MAX_TEXT, Texts};
use crate::schluessel::Schluessel;
use crate::store::{Store, StoreError, millis};
use chrono::{DateTime, Utc};
use std::collections::HashMap;

/// Akzentfarbe, wenn beim Kunden nichts eingetragen ist.
pub const STANDARD_FARBE: &str = "#0054a3";

#[derive(Debug, Clone, Default, sqlx::FromRow)]
pub struct Mandant {
    pub id: u64,
    pub name: String,
    /// Teil der Adressen (`/c/<kennung>/…`); beim ersten Kunden leer. Bleibt beim Umbenennen gleich, damit
    /// Links in verschickten Mails weiter gelten.
    pub kennung: Option<String>,
    pub akzentfarbe: Option<String>,
    pub ueberschrift: Option<String>,
    pub einleitung: Option<String>,
    pub knopf: Option<String>,
    pub thema: Option<String>,
    /// Links unter den öffentlichen Seiten; ohne Eintrag steht dort keiner.
    pub datenschutz_url: Option<String>,
    pub impressum_url: Option<String>,
    /// Adressen für die Rückmeldung nach einem Versand, durch Komma getrennt.
    pub rueckmeldung_an: Option<String>,
    /// Adressen, an die der Assistent Test-Mails schickt, durch Komma getrennt.
    pub pruefadressen: Option<String>,
    /// Verschlüsselt (`v1:…`).
    pub website_schluessel: Option<String>,
    /// Verschlüsselt (`v1:…`).
    pub turnstile_secret: Option<String>,
    /// Way of the address in mails: `system`, `subdomain` (see [`crate::link_address`]).
    pub link_mode: String,
    /// Checked base of all reader links (`https://news.…`); `None`: the address of the newsletter system.
    pub link_url: Option<String>,
    /// Off: the signup page answers with a neutral page; links from mails and opt-in forms keep working.
    pub signup_page: bool,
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
}

macro_rules! select_mandant {
    ($rest:literal) => {
        concat!(
            "SELECT id, name, kennung, akzentfarbe, ueberschrift, einleitung, knopf, thema, rueckmeldung_an, ",
            "pruefadressen, website_schluessel, turnstile_secret, datenschutz_url, impressum_url, link_mode, link_url, signup_page, ",
            "contact_name, contact_street, contact_city, contact_phone, contact_email, contact_website, logo_media_id, logo_dark_media_id, font, symbol_media_id, ",
            "share_title, share_description, share_media_id, ",
            "archived_at, archived_by FROM mandanten ",
            $rest
        )
    };
}

/// Kommagetrennte Adressen als Liste.
pub fn adressen(s: &str) -> Vec<String> {
    s.split(',')
        .map(str::trim)
        .filter(|a| !a.is_empty())
        .map(String::from)
        .collect()
}

impl Mandant {
    /// Where the public pages of this customer live: the one place every reader link is built from. The checked
    /// customer address if there is one, otherwise the system address (`/c/<kennung>` for further customers).
    pub fn basis(&self, public_url: &str) -> String {
        if let Some(url) = &self.link_url {
            return url.clone();
        }
        self.system_basis(public_url)
    }

    /// Base of a confirmation link: the form's own address (`https://host` or a website page) if it has one,
    /// otherwise [`Mandant::basis`].
    pub fn confirm_basis(&self, public_url: &str, form_base: Option<&str>) -> String {
        match form_base {
            Some(b) => b.to_string(),
            None => self.basis(public_url),
        }
    }

    /// Where the signup page lives. A website connected by the PHP library only serves the confirm and unsubscribe
    /// links of mails, so its signup page stays on the system address.
    pub fn signup_url(&self, public_url: &str) -> String {
        let base = if self.link_mode == "website" {
            self.system_basis(public_url)
        } else {
            self.basis(public_url)
        };
        format!("{}/subscribe", base.trim_end_matches('/'))
    }

    /// The public pages on the system address; they stay valid for links in older mails.
    pub fn system_basis(&self, public_url: &str) -> String {
        match &self.kennung {
            Some(k) => format!("{public_url}/c/{k}"),
            None => public_url.to_string(),
        }
    }

    /// Texte der Anmeldeseite: eigene Angaben, sonst die Standardtexte des Programms.
    pub fn texte(&self) -> Texts {
        let mut t = Texts::default();
        for (feld, eigen) in [
            (&mut t.heading, &self.ueberschrift),
            (&mut t.intro, &self.einleitung),
            (&mut t.button, &self.knopf),
            (&mut t.topic, &self.thema),
        ] {
            if let Some(e) = eigen {
                feld.clone_from(e);
            }
        }
        t
    }

    /// Akzentfarbe: eigene Angabe, sonst die Standardfarbe.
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

    pub fn farbe(&self) -> &str {
        self.akzentfarbe.as_deref().unwrap_or(STANDARD_FARBE)
    }

    pub fn rueckmeldung(&self) -> Vec<String> {
        self.rueckmeldung_an
            .as_deref()
            .map(adressen)
            .unwrap_or_default()
    }

    pub fn pruefadressen(&self) -> Vec<String> {
        self.pruefadressen
            .as_deref()
            .map(adressen)
            .unwrap_or_default()
    }
}

/// Änderung der Angaben eines Kunden. `None`: bleibt; leer: zurück zur Vorgabe bzw. entfernen.
#[derive(Debug, Default, Clone, serde::Deserialize)]
pub struct Angaben {
    pub akzentfarbe: Option<String>,
    pub ueberschrift: Option<String>,
    pub einleitung: Option<String>,
    pub knopf: Option<String>,
    pub thema: Option<String>,
    pub datenschutz_url: Option<String>,
    pub impressum_url: Option<String>,
    pub rueckmeldung_an: Option<String>,
    pub pruefadressen: Option<String>,
    pub website_schluessel: Option<String>,
    /// Gehört zum Anmeldeformular (Standard-Newsletter), nicht zum Kunden.
    pub bestaetigungsmail: Option<bool>,
    pub signup_page: Option<bool>,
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
fn check_contact(a: &mut Angaben) -> Result<(), String> {
    for (field, label, max) in [
        (&mut a.contact_name, "Name oder Einrichtung", 200),
        (&mut a.contact_street, "Straße und Hausnummer", 200),
        (&mut a.contact_city, "PLZ und Ort", 200),
        (&mut a.contact_phone, "Telefon", 40),
        (&mut a.contact_email, "E-Mail", 254),
        (&mut a.contact_website, "Website", MAX_ADRESSE),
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
        && !webadresse(v)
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

/// Länge der Spalten `datenschutz_url` und `impressum_url`.
const MAX_ADRESSE: usize = 500;

/// Nur ganze Web-Adressen: was hier steht, wird öffentlich verlinkt (kein `javascript:`, kein relativer Pfad).
pub(crate) fn webadresse(s: &str) -> bool {
    let klein = s.to_ascii_lowercase();
    (klein.starts_with("https://") || klein.starts_with("http://"))
        && s.chars().count() <= MAX_ADRESSE
        && !s.chars().any(|c| c.is_whitespace() || c.is_control())
        && url::Url::parse(s).is_ok_and(|u| u.host_str().is_some())
}

impl Angaben {
    /// Prüft und glättet die Eingaben; Fehlertext in Alltagssprache.
    pub fn pruefen(mut self) -> Result<Angaben, String> {
        check_contact(&mut self)?;
        for (feld, name, max) in [
            (&mut self.ueberschrift, "Überschrift", MAX_TEXT),
            (&mut self.knopf, "Beschriftung des Knopfs", MAX_BUTTON),
            (&mut self.thema, "Thema", MAX_TEXT),
        ] {
            let Some(v) = feld else { continue };
            *v = v.trim().to_string();
            if v.chars().count() > max || v.chars().any(char::is_control) {
                return Err(format!(
                    "{name}: bitte eine Zeile mit höchstens {max} Zeichen."
                ));
            }
        }
        if let Some(v) = &mut self.einleitung {
            // Browsers send line breaks as CRLF.
            *v = v.replace("\r\n", "\n").trim().to_string();
            if v.chars().count() > MAX_INTRO || v.chars().any(|c| c.is_control() && c != '\n') {
                return Err(format!(
                    "Einleitung: bitte höchstens {MAX_INTRO} Zeichen ohne Steuerzeichen."
                ));
            }
        }
        if let Some(f) = &mut self.akzentfarbe {
            *f = f.trim().to_ascii_lowercase();
            let gut = f.is_empty()
                || (f.len() == 7
                    && f.starts_with('#')
                    && f[1..].chars().all(|c| c.is_ascii_hexdigit()));
            if !gut {
                return Err("Akzentfarbe: bitte in der Form #0054a3.".into());
            }
        }
        for (feld, name) in [
            (&mut self.datenschutz_url, "Datenschutz"),
            (&mut self.impressum_url, "Impressum"),
        ] {
            let Some(v) = feld else { continue };
            *v = v.trim().to_string();
            if !v.is_empty() && !webadresse(v) {
                return Err(format!(
                    "{name}: bitte die ganze Adresse mit https:// am Anfang, ohne Leerzeichen (höchstens {MAX_ADRESSE} Zeichen)."
                ));
            }
        }
        for feld in [&mut self.rueckmeldung_an, &mut self.pruefadressen] {
            let Some(v) = feld else { continue };
            let mut gut = Vec::new();
            for a in adressen(v) {
                gut.push(
                    crate::web::normalize_email(&a)
                        .ok_or_else(|| format!("Keine gültige E-Mail-Adresse: {a}"))?,
                );
            }
            if gut.len() > 10 {
                return Err("Höchstens zehn Adressen.".into());
            }
            *v = gut.join(", ");
        }
        Ok(self)
    }
}

impl Store {
    /// Der Kunde dieses Zugriffs.
    pub async fn kunde(&self) -> Result<Mandant, StoreError> {
        sqlx::query_as(select_mandant!("WHERE id = ?"))
            .bind(self.mandant())
            .fetch_optional(self.pool())
            .await?
            .ok_or(StoreError::NotFound)
    }
}

/// Alle Kunden, der erste zuerst.
pub async fn liste(st: &Store) -> Result<Vec<Mandant>, StoreError> {
    Ok(sqlx::query_as(select_mandant!("ORDER BY id"))
        .fetch_all(st.pool())
        .await?)
}

/// The customers that are not deactivated: everything a person can choose.
pub async fn active(st: &Store) -> Result<Vec<Mandant>, StoreError> {
    let mut customers = liste(st).await?;
    customers.retain(|m| m.archived_at.is_none());
    Ok(customers)
}

pub async fn je_kennung(st: &Store, kennung: &str) -> Result<Mandant, StoreError> {
    let current: Option<Mandant> = sqlx::query_as(select_mandant!("WHERE kennung = ?"))
        .bind(kennung)
        .fetch_optional(st.pool())
        .await?;
    if let Some(m) = current {
        return Ok(m);
    }
    sqlx::query_as(select_mandant!(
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

/// Which input a refused [`anlegen_with_address`] or [`update`] is about, and why.
pub type InputError = (&'static str, StoreError);

fn name_error(e: impl Into<StoreError>) -> InputError {
    ("name", e.into())
}

fn address_error(e: impl Into<StoreError>) -> InputError {
    ("address", e.into())
}

/// Kennung aus dem Namen: Kleinbuchstaben, Ziffern und Bindestriche; `leer`, wenn nichts übrig bleibt.
pub(crate) fn kennung_aus(name: &str, leer: &str) -> String {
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
    if k.is_empty() { leer.into() } else { k.into() }
}

pub(crate) async fn name_pruefen(
    tx: &mut sqlx::Transaction<'_, sqlx::MySql>,
    name: &str,
    ausser: u64,
) -> Result<String, StoreError> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 100 || name.chars().any(char::is_control) {
        return Err(StoreError::State(
            "Bitte einen Namen (bis 100 Zeichen) eingeben.".into(),
        ));
    }
    let namen: Vec<(u64, String)> = sqlx::query_as("SELECT id, name FROM mandanten FOR UPDATE")
        .fetch_all(&mut **tx)
        .await?;
    if namen
        .iter()
        .any(|(id, n)| *id != ausser && n.to_lowercase() == name.to_lowercase())
    {
        return Err(StoreError::State(
            "Einen Newsletter mit diesem Namen gibt es schon.".into(),
        ));
    }
    Ok(name.to_string())
}

/// Creates a newsletter. Roles are the same for every newsletter, so there is nothing to set up for rights.
pub async fn anlegen(
    st: &Store,
    name: &str,
    von: Option<u64>,
    now: DateTime<Utc>,
) -> Result<u64, StoreError> {
    anlegen_with_address(st, name, None, von, now)
        .await
        .map_err(|(_, e)| e)
}

/// [`anlegen`] with a chosen address; without one (or an empty one) it follows from the name.
pub async fn anlegen_with_address(
    st: &Store,
    name: &str,
    address: Option<&str>,
    von: Option<u64>,
    now: DateTime<Utc>,
) -> Result<u64, InputError> {
    let mut tx = st.pool().begin().await.map_err(name_error)?;
    let name = name_pruefen(&mut tx, name, 0).await.map_err(name_error)?;
    let chosen = address.map(str::trim).filter(|a| !a.is_empty());
    if let Some(a) = chosen {
        check_address(&mut tx, a, 0).await.map_err(address_error)?;
    }
    let basis = kennung_aus(&name, "kunde");
    let mut kennung = chosen.map_or_else(|| basis.clone(), String::from);
    let mut n = 1;
    while chosen.is_none() {
        // Never a former address or that of a deleted customer: links in old mails must not lead to the new one.
        let da: i64 = sqlx::query_scalar(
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
        if da == 0 {
            break;
        }
        n += 1;
        kennung = format!("{basis}-{n}");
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
        von,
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

pub async fn umbenennen(
    st: &Store,
    id: u64,
    name: &str,
    way: &str,
    von: Option<u64>,
    now: DateTime<Utc>,
) -> Result<(), StoreError> {
    update(st, id, name, None, way, von, now)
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
    von: Option<u64>,
    now: DateTime<Utc>,
) -> Result<(), InputError> {
    let mut tx = st.pool().begin().await.map_err(name_error)?;
    let name = name_pruefen(&mut tx, name, id).await.map_err(name_error)?;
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
            von,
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
            von,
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

/// Speichert geprüfte Angaben ([`Angaben::pruefen`]) beim Kunden des Zugriffs; Geheimnisse verschlüsselt.
pub async fn angaben_setzen(
    st: &Store,
    a: &Angaben,
    s: &Schluessel,
    von: Option<u64>,
    now: DateTime<Utc>,
) -> Result<(), StoreError> {
    angaben_setzen_via(st, a, s, "web", von, now).await
}

/// [`angaben_setzen`] with the way of the change for the log (`web`, `mcp`).
pub async fn angaben_setzen_via(
    st: &Store,
    a: &Angaben,
    s: &Schluessel,
    way: &str,
    von: Option<u64>,
    now: DateTime<Utc>,
) -> Result<(), StoreError> {
    let geheim = |v: &Option<String>| {
        v.as_ref().map(|x| {
            if x.is_empty() {
                String::new()
            } else {
                s.verschluesseln(x)
            }
        })
    };
    let spalten: [(&str, &str, Option<String>); 23] = [
        ("akzentfarbe", "Farbe", a.akzentfarbe.clone()),
        ("ueberschrift", "Überschrift", a.ueberschrift.clone()),
        ("einleitung", "Einleitung", a.einleitung.clone()),
        ("knopf", "Knopf", a.knopf.clone()),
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
            geheim(&a.website_schluessel),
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
        let own: Option<u64> =
            sqlx::query_scalar("SELECT id FROM media WHERE id = ? AND customer_id = ?")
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
    let mut geaendert = Vec::new();
    for (spalte, name, wert) in spalten {
        let Some(wert) = wert else { continue };
        // Wer die Website-Anbindung hier pflegt, den überschreibt die Umgebung nie mehr.
        if spalte == "website_schluessel" {
            sqlx::query(
                "UPDATE mandanten SET website_uebernommen = COALESCE(website_uebernommen, ?) WHERE id = ?",
            )
            .bind(millis(now))
            .bind(st.mandant())
            .execute(&mut *tx)
            .await?;
        }
        let clears = wert.is_empty();
        let q = format!("UPDATE mandanten SET {spalte} = NULLIF(?, '') WHERE id = ?");
        sqlx::query(sqlx::AssertSqlSafe(q))
            .bind(wert)
            .bind(st.mandant())
            .execute(&mut *tx)
            .await?;
        // Removing the connection also removes the customer-wide Turnstile secret of the earlier setup; the
        // secret keys of the forms belong to the forms.
        if spalte == "website_schluessel" && clears {
            sqlx::query("UPDATE mandanten SET turnstile_secret = NULL WHERE id = ?")
                .bind(st.mandant())
                .execute(&mut *tx)
                .await?;
        }
        geaendert.push(name);
    }
    if let Some(on) = a.signup_page {
        sqlx::query("UPDATE mandanten SET signup_page = ? WHERE id = ?")
            .bind(on)
            .bind(st.mandant())
            .execute(&mut *tx)
            .await?;
        geaendert.push(if on {
            "Anmeldeseite eingeschaltet"
        } else {
            "Anmeldeseite ausgeschaltet"
        });
    }
    if let Some(an) = a.bestaetigungsmail {
        sqlx::query(
            "UPDATE newsletters SET bestaetigungsmail = ? WHERE mandant_id = ? AND standard = 1",
        )
        .bind(an)
        .bind(st.mandant())
        .execute(&mut *tx)
        .await?;
        geaendert.push(crate::newsletter::mail_wort(an));
    }
    protokollieren(
        &mut *tx,
        st.mandant(),
        von,
        way,
        "kunde.angaben",
        ("mandant", Some(st.mandant())),
        &format!("Geändert: {}", geaendert.join(", ")),
        now,
    )
    .await?;
    tx.commit().await?;
    Ok(())
}

/// Verschlüsselt alle Geheimnisse der Datenbank vom alten auf den neuen Schlüssel um, in einer Transaktion.
/// Was schon mit dem neuen Schlüssel lesbar ist, bleibt; liefert die Zahl der neu verschlüsselten Werte.
/// Passt ein Wert zu keinem der beiden, bricht der Wechsel ab und nichts ändert sich.
pub async fn schluessel_wechseln(
    st: &Store,
    alt: &Schluessel,
    neu: &Schluessel,
) -> Result<u64, StoreError> {
    let mut tx = st.pool().begin().await?;
    let mut n = 0;
    for (tabelle, spalte) in [
        ("mailserver", "passwort"),
        ("mailserver", "bounce_password"),
        ("mandanten", "website_schluessel"),
        ("mandanten", "turnstile_secret"),
        ("users", "totp_geheimnis"),
        // Je Newsletter eine eigene Website-Anbindung (Kopie von „Newsletter 1“, später eigene Werte).
        ("newsletters", "website_schluessel"),
        ("newsletters", "turnstile_secret"),
        // The secret key of each form.
        ("optin_ways", "turnstile_secret"),
        // The own DKIM key of each sender.
        ("senders", "dkim_private_key"),
    ] {
        let q = format!(
            "SELECT id, {spalte} FROM {tabelle} WHERE {spalte} IS NOT NULL AND {spalte} <> '' FOR UPDATE"
        );
        let zeilen: Vec<(u64, String)> = sqlx::query_as(sqlx::AssertSqlSafe(q))
            .fetch_all(&mut *tx)
            .await?;
        for (id, wert) in zeilen {
            if neu.entschluesseln(&wert).is_ok() {
                continue;
            }
            let klar = alt.entschluesseln(&wert).map_err(|_| {
                StoreError::State(format!(
                    "{tabelle}.{spalte} (ID {id}) ist weder mit dem alten noch mit dem neuen Schlüssel lesbar"
                ))
            })?;
            let q = format!("UPDATE {tabelle} SET {spalte} = ? WHERE id = ?");
            sqlx::query(sqlx::AssertSqlSafe(q))
                .bind(neu.verschluesseln(&klar))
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
    if let Some(value) = ai_key.filter(|v| neu.entschluesseln(v).is_err()) {
        let plain = alt.entschluesseln(&value).map_err(|_| {
            StoreError::State(
                "einstellungen.claude_api_key ist weder mit dem alten noch mit dem neuen Schlüssel lesbar".into(),
            )
        })?;
        sqlx::query("UPDATE einstellungen SET wert = ? WHERE name = 'claude_api_key'")
            .bind(neu.verschluesseln(&plain))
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
        if neu.entschluesseln(&signature.encrypted_key).is_ok() {
            continue;
        }
        let plain = alt.entschluesseln(&signature.encrypted_key).map_err(|_| {
            StoreError::State(format!(
                "campaigns.approved_config (ID {id}) ist weder mit dem alten noch mit dem neuen Schlüssel lesbar"
            ))
        })?;
        signature.encrypted_key = neu.verschluesseln(&plain);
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
    fn kennung_ist_adresstauglich() {
        assert_eq!(
            kennung_aus("Beispielverein Süd", "kunde"),
            "beispielverein-sued"
        );
        assert_eq!(kennung_aus("  A & B GmbH!  ", "kunde"), "a-b-gmbh");
        assert_eq!(kennung_aus("…", "kunde"), "kunde");
    }
}
