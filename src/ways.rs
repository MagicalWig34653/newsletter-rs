//! Website opt-in forms. Both integrations share the existing interest list and confirmation template.

use crate::form_html::Part;
use crate::store::{Store, StoreError};
use crate::util::html_escape;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Integration {
    #[default]
    Domain,
    Php,
}

impl Integration {
    fn as_str(self) -> &'static str {
        match self {
            Self::Domain => "domain",
            Self::Php => "php",
        }
    }
}

impl TryFrom<String> for Integration {
    type Error = &'static str;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        match value.as_str() {
            "domain" => Ok(Self::Domain),
            "php" => Ok(Self::Php),
            _ => Err("Invalid opt-in form integration"),
        }
    }
}

/// The one protection against bots a form has.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BotProtection {
    #[default]
    None,
    /// The built-in check (torwache core).
    Torwache,
    /// Cloudflare Turnstile with the form's own keys.
    Turnstile,
}

impl BotProtection {
    pub fn as_str(self) -> &'static str {
        match self {
            BotProtection::None => "none",
            BotProtection::Torwache => "torwache",
            BotProtection::Turnstile => "turnstile",
        }
    }
}

impl TryFrom<String> for BotProtection {
    type Error = &'static str;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        match value.as_str() {
            "none" => Ok(Self::None),
            "torwache" => Ok(Self::Torwache),
            "turnstile" => Ok(Self::Turnstile),
            _ => Err("Invalid bot protection"),
        }
    }
}

/// Where the fields of an HTML form come from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FieldSource {
    /// They stand in the page of the website; a change needs the code set again.
    #[default]
    Website,
    /// The page asks for them (`form_templates`); a change shows at once.
    System,
}

impl FieldSource {
    fn as_str(self) -> &'static str {
        match self {
            Self::Website => "website",
            Self::System => "system",
        }
    }
}

impl TryFrom<String> for FieldSource {
    type Error = &'static str;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        match value.as_str() {
            "website" => Ok(Self::Website),
            "system" => Ok(Self::System),
            _ => Err("Invalid field source"),
        }
    }
}

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
pub struct Way {
    pub id: u64,
    pub public_id: String,
    pub name: String,
    /// `None`: the form signs up for the newsletter and sets no tag.
    pub tag_id: Option<u64>,
    pub tag_name: Option<String>,
    #[sqlx(try_from = "String")]
    pub bot_protection: BotProtection,
    pub turnstile_site_key: Option<String>,
    /// Encrypted secret key of Turnstile; never leaves the server.
    #[serde(skip)]
    pub turnstile_secret_enc: Option<String>,
    /// Whether a secret key is saved (the UI and MCP show only this, never the value).
    pub turnstile_secret_set: bool,
    pub confirmation_mail: bool,
    #[sqlx(try_from = "String")]
    pub integration: Integration,
    pub published: bool,
    pub test_email: Option<String>,
    pub tested: bool,
    /// Own address for the confirmation link of this form; `None`: the customer's address.
    pub link_host: Option<String>,
    /// Own page on the customer's website (PHP library) for the confirmation link; excludes `link_host`.
    pub link_page: Option<String>,
    /// Privacy address of this form (`https://…` or `#anchor`); `None`: the newsletter's address.
    pub privacy_url: Option<String>,
    /// The newsletter's privacy address, read along for [`Way::privacy_link`].
    #[serde(skip)]
    pub newsletter_privacy_url: Option<String>,
    #[sqlx(try_from = "String")]
    pub field_source: FieldSource,
    pub heading: Option<String>,
    /// `None`: [`BUTTON_TEXT`].
    pub button_label: Option<String>,
    /// `None`: the sentence of the program.
    pub consent_text: Option<String>,
    /// When a website first asked for the fields (`FieldSource::System`).
    pub embed_seen_at: Option<chrono::NaiveDateTime>,
    /// The form has its own HTML instead of the newsletter's template.
    pub own_template: bool,
    /// Page of the website where a draft was looked at last.
    #[serde(skip)]
    pub preview_page: Option<String>,
}

impl Way {
    pub fn button_text(&self) -> &str {
        self.button_label.as_deref().unwrap_or(BUTTON_TEXT)
    }

    /// Wording next to the checkbox: the form's own or the program's.
    pub fn consent_sentence(&self) -> &str {
        self.consent_text.as_deref().unwrap_or(CONSENT_TEXT)
    }

    /// Where the privacy link of the embed code leads: the form's own address, else the newsletter's.
    pub fn privacy_link(&self) -> Option<&str> {
        self.privacy_url
            .as_deref()
            .or(self.newsletter_privacy_url.as_deref())
            .map(str::trim)
            .filter(|a| !a.is_empty())
    }

    /// Base of this form's confirmation link if it has its own address (`https://host` or the website page).
    pub fn confirm_base(&self) -> Option<String> {
        self.link_page
            .clone()
            .or_else(|| self.link_host.as_ref().map(|h| format!("https://{h}")))
    }

    pub fn status(&self) -> &'static str {
        if self.published { "published" } else { "test" }
    }
}

/// What the admin UI and MCP may change.
#[derive(Clone, Default)]
pub struct WayInput {
    pub name: String,
    pub tag_id: Option<u64>,
    /// `None`: keep the form's protection (a new form gets the newsletter's default).
    pub bot_protection: Option<BotProtection>,
    /// The former Turnstile switch of older callers; only used without `bot_protection`.
    pub turnstile: Option<bool>,
    pub turnstile_site_key: Option<String>,
    /// New secret key, already encrypted (see [`seal_secret`]); `None` keeps the saved one.
    pub turnstile_secret: Option<String>,
    pub integration: Option<Integration>,
    pub confirmation_mail: Option<bool>,
    /// New privacy address; empty removes it, `None` keeps the saved one.
    pub privacy_url: Option<String>,
    /// `None` keeps it (a new form: fields on the website).
    pub field_source: Option<FieldSource>,
    /// Texts of the form; empty goes back to the program's, `None` keeps the saved one.
    pub heading: Option<String>,
    pub button_label: Option<String>,
    pub consent_text: Option<String>,
}

/// A whole https address, or an anchor on the page of the form (`#name`): the link never runs a script.
pub(crate) fn privacy_address(a: &str) -> bool {
    match a.strip_prefix('#') {
        Some(name) => {
            !name.is_empty()
                && a.chars().count() <= 500
                && !name
                    .chars()
                    .any(|c| c.is_whitespace() || c.is_control() || "#\"'<>".contains(c))
        }
        None => a.to_ascii_lowercase().starts_with("https://") && crate::customer::is_web_url(a),
    }
}

/// Encrypts a pasted secret key for storing; empty input means "unchanged".
pub fn seal_secret(key: &crate::encryption::EncryptionKey, plain: Option<&str>) -> Option<String> {
    plain
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| key.encrypt(s))
}

/// Shown when Turnstile is on and no secret key is saved.
pub const MISSING_SECRET: &str =
    "Für die Sicherheitsprüfung fehlt der Secret Key von Cloudflare Turnstile.";

/// Field and user-facing message of a rejected input.
pub type FieldError = (&'static str, &'static str);

/// Shown when the built-in check is chosen and no website is entered.
pub const MISSING_WEBSITE: &str = "Für die Torwache fehlt die Adresse Ihrer Website. Tragen Sie sie zuerst unter „Schutz vor Bots“ ein.";

/// Without a confirmation mail a form needs a check, and HTML code cannot check a Turnstile answer on its own.
pub const NEEDS_CHECK: &str = "Ohne Bestätigungs-Mail braucht das Formular einen Schutz: Torwache, bei der PHP-Bibliothek auch Cloudflare Turnstile.";

impl WayInput {
    /// The protection this input asks for; `None` keeps what the form has.
    fn chosen(&self, existing: Option<BotProtection>) -> Option<BotProtection> {
        self.bot_protection.or(match self.turnstile {
            Some(true) => Some(BotProtection::Turnstile),
            Some(false) if existing == Some(BotProtection::Turnstile) => Some(BotProtection::None),
            _ => Option::None,
        })
    }

    fn wants_turnstile(&self) -> bool {
        self.bot_protection
            .map_or(self.turnstile == Some(true), |p| {
                p == BotProtection::Turnstile
            })
    }
}

pub fn check(e: &WayInput) -> Result<(), FieldError> {
    let n = e.name.trim();
    if n.is_empty() {
        return Err(("name", "Bitte geben Sie dem Formular einen Namen."));
    }
    if n.chars().count() > 100 {
        return Err(("name", "Der Name darf höchstens 100 Zeichen lang sein."));
    }
    let key = e.turnstile_site_key.as_deref().unwrap_or_default().trim();
    if e.wants_turnstile() && key.is_empty() {
        return Err((
            "turnstile_site_key",
            "Für die Sicherheitsprüfung fehlt der Site Key von Cloudflare Turnstile.",
        ));
    }
    if key.chars().count() > 100
        || key
            .chars()
            .any(|c| c.is_whitespace() || c == '"' || c == '<')
    {
        return Err((
            "turnstile_site_key",
            "Der Site Key sieht nicht richtig aus. Bitte kopieren Sie ihn aus Cloudflare.",
        ));
    }
    let privacy = e.privacy_url.as_deref().unwrap_or_default().trim();
    if !privacy.is_empty() && !privacy_address(privacy) {
        return Err((
            "privacy_url",
            "Bitte geben Sie eine ganze Adresse mit https:// ein oder einen Anker auf derselben Seite, zum Beispiel #datenschutz.",
        ));
    }
    let too_long = |t: &Option<String>, max: usize| {
        t.as_deref().is_some_and(|t| t.trim().chars().count() > max)
    };
    if too_long(&e.heading, 200) {
        return Err((
            "heading",
            "Die Überschrift darf höchstens 200 Zeichen lang sein.",
        ));
    }
    if too_long(&e.button_label, 80) {
        return Err((
            "button_label",
            "Der Knopftext darf höchstens 80 Zeichen lang sein.",
        ));
    }
    if too_long(&e.consent_text, 600) {
        return Err((
            "consent_text",
            "Der Einwilligungstext darf höchstens 600 Zeichen lang sein.",
        ));
    }
    if e.integration == Some(Integration::Php) && e.field_source == Some(FieldSource::System) {
        return Err((
            "field_source",
            "Mit der PHP-Bibliothek stehen die Felder immer auf der Website.",
        ));
    }
    Ok(())
}

// nl-frei: Öffentlicher Weg: the form belongs to the customer, the test entry is looked up by the form and its test address
const TEST_PROOF: &str = "(EXISTS (
    SELECT 1 FROM tag_anmeldungen entry
    WHERE entry.mandant_id = w.mandant_id AND entry.tag_id = w.tag_id
      AND entry.email_norm = w.test_email AND entry.signup_at >= w.test_since
      AND entry.einwilligung_version = CONCAT('weg-', w.public_id)
      AND entry.widerrufen_at IS NULL
      AND (entry.confirmed_at IS NOT NULL OR entry.ohne_bestaetigung = 1)
) OR (w.tag_id IS NULL AND EXISTS (
    SELECT 1 FROM contact_entries entry
    JOIN contacts person ON person.mandant_id = entry.mandant_id AND person.email_norm = entry.email_norm
    JOIN abos subscription ON subscription.contact_id = person.id
    WHERE entry.form_id = w.id AND entry.email_norm = w.test_email AND entry.entered_at >= w.test_since
      AND subscription.status = 'subscribed'
)))";

const COLUMNS: &str = "w.id, w.public_id, w.name, w.tag_id, t.name AS tag_name, w.bot_protection, \
                       w.turnstile_site_key, w.turnstile_secret AS turnstile_secret_enc, \
                       (w.turnstile_secret IS NOT NULL AND w.turnstile_secret <> '') AS turnstile_secret_set, COALESCE(w.confirmation_mail, TRUE) AS confirmation_mail, \
                       w.integration, w.published, w.test_email, w.link_host, w.link_page, w.privacy_url, \
                       (SELECT m.datenschutz_url FROM mandanten m WHERE m.id = w.mandant_id) AS newsletter_privacy_url, \
                       w.field_source, w.heading, w.button_label, w.consent_text, w.embed_seen_at, w.preview_page, \
                       EXISTS (SELECT 1 FROM form_templates own WHERE own.form_id = w.id AND own.in_use \
                               AND own.html IS NOT NULL) AS own_template";

fn conflict(e: sqlx::Error) -> StoreError {
    match e.as_database_error() {
        Some(d) if d.is_unique_violation() => {
            StoreError::State("Ein Formular mit diesem Namen gibt es schon.".into())
        }
        _ => e.into(),
    }
}

/// Random public id: 22 URL-safe characters.
fn new_public_id() -> String {
    crate::links::new_token()[..22].to_string()
}

impl Store {
    pub async fn ways(&self) -> Result<Vec<Way>, StoreError> {
        let q = format!(
            "SELECT {COLUMNS}, {TEST_PROOF} AS tested FROM optin_ways w LEFT JOIN tags t ON t.id = w.tag_id \
             WHERE w.mandant_id = ? ORDER BY w.name"
        );
        Ok(sqlx::query_as(sqlx::AssertSqlSafe(q))
            .bind(self.mandant())
            .fetch_all(self.pool())
            .await?)
    }

    /// The way with this number or name, if it belongs to the customer.
    pub async fn way_find(&self, wanted: &str) -> Result<Way, StoreError> {
        let w = wanted.trim();
        self.ways()
            .await?
            .into_iter()
            .find(|x| x.name == w || x.id.to_string() == w || x.public_id == w)
            .ok_or(StoreError::NotFound)
    }

    async fn way_by_id(&self, id: u64) -> Result<Way, StoreError> {
        self.ways()
            .await?
            .into_iter()
            .find(|way| way.id == id)
            .ok_or(StoreError::NotFound)
    }

    /// Whether the website of `customer` may still submit the form `public_id`, which belongs to another one now.
    pub async fn was_form_customer(
        &self,
        public_id: &str,
        customer: u64,
        now: chrono::DateTime<chrono::Utc>,
    ) -> Result<bool, StoreError> {
        let n: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM former_form_customers WHERE public_id = ? AND customer_id = ? AND valid_until > ?",
        )
        .bind(public_id)
        .bind(customer)
        .bind(crate::store::millis(now))
        .fetch_one(self.pool())
        .await?;
        Ok(n > 0)
    }

    /// Public lookup across customers. The test proof is needed only in administration.
    pub async fn way_public(&self, public_id: &str) -> Result<(u64, Way), StoreError> {
        let q = format!(
            "SELECT w.mandant_id, {COLUMNS}, FALSE AS tested
             FROM optin_ways w LEFT JOIN tags t ON t.id = w.tag_id AND t.mandant_id = w.mandant_id
             WHERE w.public_id = ?"
        );
        let row = sqlx::query(sqlx::AssertSqlSafe(q))
            .bind(public_id)
            .fetch_optional(self.pool())
            .await?
            .ok_or(StoreError::NotFound)?;
        let customer = sqlx::Row::try_get(&row, "mandant_id")?;
        crate::reader_messages::note(customer);
        Ok((customer, sqlx::FromRow::from_row(&row)?))
    }

    async fn own_tag(&self, tag_id: Option<u64>) -> Result<(), StoreError> {
        let Some(tag_id) = tag_id else { return Ok(()) };
        match self.tag(tag_id).await {
            Err(StoreError::NotFound) => Err(StoreError::State("Diesen Tag gibt es nicht.".into())),
            r => r.map(|_| ()),
        }
    }

    /// Rules of the chosen protection that need the database or the stored form.
    async fn check_protection(
        &self,
        e: &WayInput,
        chosen: BotProtection,
        confirmation_mail: bool,
        integration: Integration,
    ) -> Result<(), StoreError> {
        // Only an explicit choice is held to this; signups of older forms are refused when they arrive.
        let allowed = match chosen {
            BotProtection::None => confirmation_mail,
            BotProtection::Turnstile => confirmation_mail || integration == Integration::Php,
            BotProtection::Torwache => true,
        };
        if e.bot_protection.is_some() && !allowed {
            return Err(StoreError::State(NEEDS_CHECK.into()));
        }
        if chosen == BotProtection::Torwache
            && crate::signup_guard::switches(self, self.mandant())
                .await?
                .form_hosts
                .is_empty()
        {
            return Err(StoreError::State(MISSING_WEBSITE.into()));
        }
        Ok(())
    }

    pub async fn way_create(&self, e: &WayInput) -> Result<u64, StoreError> {
        self.own_tag(e.tag_id).await?;
        let chosen = match e.chosen(Option::None) {
            Some(chosen) => chosen,
            Option::None => {
                let s = crate::signup_guard::switches(self, self.mandant()).await?;
                if s.enabled && s.forms {
                    BotProtection::Torwache
                } else {
                    BotProtection::None
                }
            }
        };
        self.check_protection(
            e,
            chosen,
            e.confirmation_mail.unwrap_or(true),
            e.integration.unwrap_or_default(),
        )
        .await?;
        if chosen == BotProtection::Turnstile && e.turnstile_secret.is_none() {
            return Err(StoreError::State(MISSING_SECRET.into()));
        }
        let r = sqlx::query(
            "INSERT INTO optin_ways
             (mandant_id, public_id, name, tag_id, turnstile, bot_protection, turnstile_site_key, turnstile_secret, integration, confirmation_mail, privacy_url,
              field_source, heading, button_label, consent_text, published)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, FALSE)",
        )
        .bind(self.mandant())
        .bind(new_public_id())
        .bind(e.name.trim())
        .bind(e.tag_id)
        .bind(chosen == BotProtection::Turnstile)
        .bind(chosen.as_str())
        .bind(site_key(e))
        .bind(&e.turnstile_secret)
        .bind(e.integration.unwrap_or_default().as_str())
        .bind(e.confirmation_mail.unwrap_or(true))
        .bind(trimmed(&e.privacy_url))
        .bind(e.field_source.unwrap_or_default().as_str())
        .bind(trimmed(&e.heading))
        .bind(trimmed(&e.button_label))
        .bind(own_consent(e))
        .execute(self.pool())
        .await
        .map_err(conflict)?;
        Ok(r.last_insert_id())
    }

    /// Changes name, tag and Turnstile; the public id stays so the embedded code keeps working.
    pub async fn way_update(&self, id: u64, e: &WayInput) -> Result<(), StoreError> {
        self.own_tag(e.tag_id).await?;
        let existing = self.way_by_id(id).await?;
        if existing.integration == Integration::Php && e.field_source == Some(FieldSource::System) {
            return Err(StoreError::State(
                "Mit der PHP-Bibliothek stehen die Felder immer auf der Website.".into(),
            ));
        }
        if e.integration
            .is_some_and(|integration| integration != existing.integration)
        {
            return Err(StoreError::State(
                "Die Anbindung eines bestehenden Formulars kann nicht geändert werden. Legen Sie dafür ein neues Formular an.".into(),
            ));
        }
        let chosen = e
            .chosen(Some(existing.bot_protection))
            .unwrap_or(existing.bot_protection);
        self.check_protection(
            e,
            chosen,
            e.confirmation_mail.unwrap_or(existing.confirmation_mail),
            existing.integration,
        )
        .await?;
        if chosen == BotProtection::Turnstile
            && e.turnstile_secret.is_none()
            && !existing.turnstile_secret_set
        {
            return Err(StoreError::State(MISSING_SECRET.into()));
        }
        let r = sqlx::query(
            "UPDATE optin_ways
             SET test_since = CASE WHEN NOT (tag_id <=> ?) OR bot_protection <> ? OR NOT (turnstile_site_key <=> ?)
                   OR ? OR NOT (confirmation_mail <=> COALESCE(?, confirmation_mail))
                   THEN UTC_TIMESTAMP(3) ELSE test_since END,
                 name = ?, tag_id = ?, turnstile = ?, bot_protection = ?, turnstile_site_key = ?,
                 turnstile_secret = COALESCE(?, turnstile_secret),
                 confirmation_mail = COALESCE(?, confirmation_mail),
                 privacy_url = IF(?, ?, privacy_url),
                 field_source = COALESCE(?, field_source),
                 heading = IF(?, ?, heading),
                 button_label = IF(?, ?, button_label),
                 consent_text = IF(?, ?, consent_text)
             WHERE id = ? AND mandant_id = ?",
        )
        .bind(e.tag_id)
        .bind(chosen.as_str())
        .bind(site_key(e))
        .bind(e.turnstile_secret.is_some())
        .bind(e.confirmation_mail)
        .bind(e.name.trim())
        .bind(e.tag_id)
        .bind(chosen == BotProtection::Turnstile)
        .bind(chosen.as_str())
        .bind(site_key(e))
        .bind(&e.turnstile_secret)
        .bind(e.confirmation_mail)
        .bind(e.privacy_url.is_some())
        .bind(trimmed(&e.privacy_url))
        .bind(e.field_source.map(FieldSource::as_str))
        .bind(e.heading.is_some())
        .bind(trimmed(&e.heading))
        .bind(e.button_label.is_some())
        .bind(trimmed(&e.button_label))
        .bind(e.consent_text.is_some())
        .bind(own_consent(e))
        .bind(id)
        .bind(self.mandant())
        .execute(self.pool())
        .await
        .map_err(conflict)?;
        if r.rows_affected() == 0 {
            // MariaDB counts unchanged rows as unaffected: check that the way exists.
            self.way_by_id(id).await?;
        }
        Ok(())
    }

    pub async fn way_test(
        &self,
        id: u64,
        email: &str,
        now: DateTime<Utc>,
    ) -> Result<(), StoreError> {
        let email = crate::web::normalize_email(email.trim()).ok_or_else(|| {
            StoreError::State("Bitte geben Sie eine gültige Testadresse ein.".into())
        })?;
        let key = crate::store::norm_key(&email);
        let result = sqlx::query(
            "UPDATE optin_ways SET test_since = IF(test_email <=> ?, test_since, ?), test_email = ?
             WHERE id = ? AND mandant_id = ? AND published = FALSE",
        )
        .bind(&key)
        .bind(crate::store::millis(now))
        .bind(&key)
        .bind(id)
        .bind(self.mandant())
        .execute(self.pool())
        .await?;
        if result.rows_affected() == 0 && self.way_by_id(id).await?.published {
            return Err(StoreError::State(
                "Dieses Formular ist bereits für alle frei.".into(),
            ));
        }
        Ok(())
    }

    /// Frees the form for everyone. The test is a voluntary step before (`tested` tells whether it passed).
    pub async fn way_publish(&self, id: u64) -> Result<(), StoreError> {
        let result = sqlx::query(
            "UPDATE optin_ways SET published = TRUE, test_email = NULL, test_since = NULL
             WHERE id = ? AND mandant_id = ? AND published = FALSE",
        )
        .bind(id)
        .bind(self.mandant())
        .execute(self.pool())
        .await?;
        if result.rows_affected() == 0 {
            // Already free counts as done; an unknown id is an error.
            self.way_by_id(id).await?;
        }
        Ok(())
    }

    pub async fn way_delete(&self, id: u64) -> Result<(), StoreError> {
        let r = sqlx::query("DELETE FROM optin_ways WHERE id = ? AND mandant_id = ?")
            .bind(id)
            .bind(self.mandant())
            .execute(self.pool())
            .await?;
        if r.rows_affected() == 0 {
            return Err(StoreError::NotFound);
        }
        Ok(())
    }
}

fn site_key(e: &WayInput) -> Option<String> {
    e.turnstile_site_key
        .as_deref()
        .map(str::trim)
        .filter(|k| !k.is_empty())
        .map(String::from)
}

fn trimmed(text: &Option<String>) -> Option<String> {
    text.as_deref()
        .map(|t| crate::html_read::collapse(t.trim()).trim().to_string())
        .filter(|t| !t.is_empty())
}

/// The sentence of the program is not stored: a later change of it reaches the form.
fn own_consent(e: &WayInput) -> Option<String> {
    trimmed(&e.consent_text).filter(|t| t != CONSENT_TEXT)
}

/// What to do with the embed code, shown above it.
pub fn install_instructions(way: &Way) -> &'static str {
    match (way.integration, way.field_source) {
        (Integration::Php, _) => {
            "Legen Sie im öffentlichen Webordner Ihrer Website die Datei signup.php an. Kopieren Sie den ganzen Ausschnitt ab der ersten Zeile hinein. Legen Sie die PHP-Bibliothek als newsletter-sdk/src neben den Webordner und hinterlegen Sie den Inhalt der Schlüsseldatei als NEWSLETTER_WEBSITE_KEY in der Serverumgebung. Die Datei erzeugen Sie unter „Domains & Website“ bei „Adresse in E-Mails“, Weg „Über Ihre Website“; gibt es schon eine, verwenden Sie diese. Verlinken Sie signup.php von der gewünschten Seite."
        }
        (Integration::Domain, FieldSource::System) => {
            "Öffnen Sie die Zielseite im Website-Editor. Fügen Sie im Seiteninhalt an der gewünschten Stelle einen HTML-Codeblock ein und kopieren Sie die Zeilen hinein, nur dieses eine Mal: Änderungen an Vorlage und Texten erscheinen danach von selbst."
        }
        (Integration::Domain, FieldSource::Website) => {
            "Fügen Sie diesen Code dort ein, wo das Formular erscheinen soll, zum Beispiel als HTML-Codeblock im Website-Editor. Er steht fest auf Ihrer Website: Nach jeder Änderung bitte neu einfügen."
        }
    }
}

/// What else is good to know, shown below the code.
pub fn install_note(public_url: &str, way: &Way, protection: bool) -> String {
    let host = url::Url::parse(public_url)
        .ok()
        .and_then(|u| u.host_str().map(String::from))
        .unwrap_or_default();
    let script = format!(
        "Bei mehreren Formularen auf einer Seite reicht die Skriptzeile einmal. Sperrt Ihre Website fremde Skripte, muss {host} dort einmal freigegeben werden (Skripte und Verbindungen). Bereits eingebaute alte Codes funktionieren weiter."
    );
    let check = match Check::of(way, protection) {
        Check::Off => "",
        Check::Turnstile => "nl-turnstile (Sicherheitsprüfung), ",
        Check::Protection => "nl-check (Sicherheitsprüfung), ",
    };
    let classes = format!(
        "Zum Gestalten tragen die Teile feste Klassen: nl-form (Formular), nl-email (E-Mail-Feld), nl-consent (Einwilligung), {check}nl-submit (Knopf), nl-privacy (Datenschutz-Link, wenn eine Adresse eingetragen ist) und nl-status (Meldung). Fehlermeldungen gestalten Sie über .nl-status[role=alert]. Es wird kein CSS mitgeliefert."
    );
    match (way.integration, way.field_source) {
        (Integration::Php, _) => classes,
        (Integration::Domain, FieldSource::Website) => format!("{script} {classes}"),
        (Integration::Domain, FieldSource::System) => format!(
            "Der Platz für das Formular ist reserviert, die Seite springt nicht. Ohne JavaScript oder ohne Verbindung zum Newslettersystem steht dort ein Hinweis. {script}"
        ),
    }
}

/// Which check a form's embed code carries: none, Cloudflare Turnstile, or the signup protection of this installation
/// (`protection`: it is running for this newsletter's forms). Embed code and instructions follow the same answer.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Check {
    Off,
    Turnstile,
    Protection,
}

impl Check {
    fn of(way: &Way, protection: bool) -> Check {
        if protection && way.bot_protection == BotProtection::Torwache {
            Check::Protection
        } else if way.bot_protection == BotProtection::Turnstile
            && way.turnstile_site_key.is_some()
            && (way.confirmation_mail || way.integration == Integration::Php)
        {
            Check::Turnstile
        } else {
            Check::Off
        }
    }
}

/// Wording next to the checkbox, also stored as the proof: every form signs up for the newsletter, with a tag or
/// without, so every form says so.
pub(crate) const CONSENT_TEXT: &str =
    "Ja, ich möchte den Newsletter erhalten. Ich kann mich jederzeit abmelden.";
pub(crate) const BUTTON_TEXT: &str = "Eintragen";
pub(crate) const EMPTY_EMAIL_TEXT: &str = "Bitte geben Sie Ihre E-Mail-Adresse ein.";
pub(crate) const IMMEDIATE_TEXT: &str = "Danke, Sie sind eingetragen.";
pub(crate) const PENDING_TEXT: &str = "Danke! Bitte schauen Sie in Ihr Postfach.";
/// Room for three lines under the button, so a message never pushes the page (the second value where `lh` is known).
/// The box of the protection's widget shows nothing, from the first moment on: nothing moves when it starts.
const HIDDEN_STYLE: &str = "position:absolute;width:1px;height:1px;overflow:hidden;clip-path:inset(50%);white-space:nowrap";
const LINE_STYLE: &str = "min-height:4.5em;min-height:3lh";
pub(crate) const RETRY_TEXT: &str =
    "Das hat nicht geklappt. Bitte versuchen Sie es später noch einmal.";

/// The checks of the fields, shared by both embed codes.
const FIELD_CHECK: &str = r#"  const status = form.querySelector(".nl-status");
  // One line for every message: an error is an alert, all else a status.
  const say = (text, failed) => {
    status.setAttribute("role", failed ? "alert" : "status");
    status.textContent = text;
  };
  // The script checks the fields itself, so the browser shows no bubble of its own: one message, under the button.
  // Without the script `required` in the HTML keeps working.
  form.noValidate = true;
  let wrong = null;
  let recheck = () => {};
  const mark = (field) => {
    wrong = field;
    field.setAttribute("aria-invalid", "true");
    field.setAttribute("aria-describedby", status.id);
    field.focus();
  };
  const unmark = () => {
    wrong?.removeAttribute("aria-invalid");
    wrong?.removeAttribute("aria-describedby");
    wrong = null;
  };
  const complete = () => {
    unmark();
    const field = [form.elements.email, form.elements.consent].find((f) => !f.checkValidity());
    if (!field) return true;
    // Own words of the newsletter travel with the form (data-nl-…), the usual ones are here.
    const words = form.dataset;
    say(field.type === "checkbox" ? words.nlCheckboxMissing || "Bitte setzen Sie das Häkchen."
      : field.value ? words.nlEmailCheck || "Bitte prüfen Sie Ihre E-Mail-Adresse."
      : words.nlEmailMissing || "Bitte geben Sie Ihre E-Mail-Adresse ein.", true);
    mark(field);
    return false;
  };
  form.addEventListener("input", () => {
    if (!wrong?.checkValidity()) return;
    unmark();
    say("", false);
    recheck();
  });
"#;

/// The link to the privacy page under the consent, outside its label: the sentence sent as proof stays as it is.
fn privacy_line(address: Option<&str>) -> String {
    address.map_or(String::new(), |a| {
        // An anchor opens in the same tab (the website may unfold the text there), a page in a new one.
        let tab = if a.starts_with('#') {
            ""
        } else {
            " target=\"_blank\" rel=\"noopener\""
        };
        format!(
            "\n  <div class=\"nl-privacy\"><a href=\"{}\"{tab}>Datenschutzerklärung</a></div>",
            html_escape(a)
        )
    })
}

fn form_fields(widget: &str, consent_text: &str, way: &Way) -> String {
    let privacy = privacy_line(way.privacy_link());
    let button = html_escape(way.button_text());
    // The e-mail field has no visible label text: a placeholder shows it and `aria-label` names it for screen readers.
    // The consent text stays visible next to its box; the script reads it through the label around the box.
    format!(
        r#"  <input class="nl-email" type="email" name="email" placeholder="Ihre E-Mail" aria-label="E-Mail-Adresse" required autocomplete="email">
  <label class="nl-consent"><input type="checkbox" name="consent" required> {consent_text}</label>{privacy}
  <input type="text" name="website" tabindex="-1" autocomplete="off" aria-hidden="true" hidden style="display:none">{widget}
  <button class="nl-submit" type="submit">{button}</button>"#
    )
}

/// Turnstile runs only once someone uses the form (focus), and `api.js` is loaded once per page however many forms
/// the page has: the loader is shared through `window.nlCheck`. Explicit rendering keeps Cloudflare's script
/// from starting a widget for every form while the page loads.
const LOADER_TEMPLATE: &str = r#"  const loadCheck = () => (window.nlCheck ??= new Promise((resolve, reject) => {
    let tries = 0;
    const done = () => {
      if (__GLOBAL__) return resolve(__GLOBAL__);
      if (++tries > 200) { window.nlCheck = null; return reject(new Error("check")); }
      setTimeout(done, 50);
    };
    if (__GLOBAL__ || [...document.scripts].some((s) => s.src.startsWith(__SRC_BASE__))) return done();
    const script = document.createElement("script");
    script.src = __SRC__;
    if (__API_BASE__) script.dataset.apiBase = __API_BASE__;
    script.async = true;
    script.onload = done;
    // A failed script leaves the document: the next attempt loads it again instead of waiting for it.
    script.onerror = () => { script.remove(); window.nlCheck = null; reject(new Error("check")); };
    document.head.appendChild(script);
  }));
  const box = form.querySelector(__BOX__);
  let widget = null;
  let token = "";
  let waiting = null;
  const start = () => (widget ??= loadCheck().then((ts) => ({
    ts,
    id: ts.render(box, {
      sitekey: box.dataset.sitekey,
      action: box.dataset.action,
      appearance: "interaction-only",
      callback: (value) => { token = value; waiting?.(); },
      "expired-callback": () => { token = ""; },
      "error-callback": () => waiting?.(),
    }),
  })).catch((error) => { widget = null; throw error; }));
  form.addEventListener("focusin", () => start().catch(() => {}), { once: true });
  const getToken = async () => {
    await start();
    if (!token) await new Promise((resolve) => { waiting = resolve; setTimeout(resolve, 20000); });
    return token;
  };
  const resetToken = async () => {
    token = "";
    if (widget) { const { ts, id } = await widget; ts.reset(id); }
  };
  // The own check shows nothing while all is well (screen readers hear it). Its errors go into the one message line
  // under the button, so the page has a single place for messages and the form keeps its height.
  // Screen readers hear one thing from the check: that it is done. Its own live region is silenced (it also says
  // "not sent yet" and "please send again", though the form sends by itself), a region of ours announces the success.
  const checkLine = form.querySelector(".nl-status");
  const checkDone = document.createElement("span");
  checkDone.setAttribute("role", "status");
  box.append(checkDone);
  let mirrored = "";
  const mirrorCheck = () => {
    const note = box.querySelector(".torwache-status");
    if (!note || !checkLine) return;
    const failed = ["retry", "unavailable"].includes(note.dataset.state);
    if (note.getAttribute("aria-live") !== "off") note.setAttribute("aria-live", "off");
    const done = note.dataset.state === "done" ? note.textContent : "";
    if (checkDone.textContent !== done) checkDone.textContent = done;
    // A mistake in a field comes first and keeps the line: never two messages.
    if (wrong) return;
    if (failed && checkLine.textContent !== note.textContent) {
      mirrored = note.textContent;
      checkLine.setAttribute("role", "alert");
      checkLine.textContent = mirrored;
    } else if (!failed && mirrored && checkLine.textContent === mirrored) {
      checkLine.textContent = "";
      mirrored = "";
    }
  };
  recheck = mirrorCheck;
  new MutationObserver(mirrorCheck).observe(box, { subtree: true, childList: true, characterData: true, attributes: true });
"#;

/// Where the script of the check comes from: Cloudflare Turnstile, or the signup protection of this installation.
/// The protection speaks Turnstile's interface; its script also offers it as `window.nlProtection`, so the embed code
/// with the protection names nothing after Turnstile (card 58A2A8A5).
struct CheckScript {
    src: String,
    api_base: Option<String>,
    /// Class of the box the widget renders into.
    class: &'static str,
    /// Global object of the loaded script.
    global: &'static str,
    /// Name of the answer: key in the JSON of the HTML form, form field of the PHP page.
    field: &'static str,
}

fn js_string(value: &str) -> String {
    serde_json::to_string(value)
        .unwrap_or_default()
        .replace('<', "\\u003c")
}

impl CheckScript {
    /// The loader code of a form; every form of a page shares one script through `window.nlCheck`.
    fn loader(&self) -> String {
        loader_code(
            &js_string(self.src.split('?').next().unwrap_or_default()),
            &js_string(&self.src),
            &self.api_base.as_deref().map_or("null".into(), js_string),
            self.class,
            self.global,
        )
    }
}

/// The box of the bot check for fields that come from the newsletter system; the served script starts it.
pub(crate) fn check_box(way: &Way, protection: Option<&str>) -> Option<Part> {
    match (Check::of(way, protection.is_some()), protection) {
        (Check::Protection, Some(key)) => Some(
            Part::element(
                "div",
                &[
                    ("class", "nl-check"),
                    ("data-sitekey", key),
                    ("data-form", &way.public_id),
                    ("data-action", crate::signup_guard::ACTION),
                ],
                vec![],
            )
            .styled(
                &HIDDEN_STYLE
                    .split(';')
                    .filter_map(|d| d.split_once(':'))
                    .collect::<Vec<_>>(),
            ),
        ),
        (Check::Turnstile, _) => way.turnstile_site_key.as_deref().map(|key| {
            Part::element(
                "div",
                &[("class", "nl-turnstile"), ("data-sitekey", key)],
                vec![],
            )
        }),
        _ => None,
    }
}

/// The field no person sees or fills.
pub(crate) fn honeypot() -> Part {
    Part::element(
        "input",
        &[
            ("type", "text"),
            ("name", "website"),
            ("tabindex", "-1"),
            ("autocomplete", "off"),
            ("aria-hidden", "true"),
            ("hidden", ""),
        ],
        vec![],
    )
    .styled(&[("display", "none")])
}

/// A height in `rem`, in halves.
pub type Rem = f64;

/// What the code of a form with fields from the system shows until the form is there.
pub(crate) const LOADING_TEXT: &str =
    "Das Anmeldeformular wird geladen. Erscheint es nicht, laden Sie die Seite bitte neu.";
pub(crate) const SIGNUP_LINK_TEXT: &str = "Zum Newsletter anmelden";

/// Embed code of a form whose fields come from the newsletter system: a place that keeps its height, with a way to
/// sign up in it for readers without the script, and the script line. It never changes again.
/// `signup`: address of the signup page; `None` when it is switched off. `room`: height of the published fields on
/// narrow and on wide screens.
pub fn system_snippet(
    public_url: &str,
    way: &Way,
    signup: Option<&str>,
    (narrow, wide): (Rem, Rem),
) -> String {
    let base = html_escape(public_url.trim_end_matches('/'));
    let inside = match signup {
        Some(url) => format!("<a href=\"{}\">{SIGNUP_LINK_TEXT}</a>", html_escape(url)),
        None => LOADING_TEXT.into(),
    };
    // One declaration for both: below 640 px of page width the middle value is huge, above it is negative.
    let height = if narrow == wide {
        format!("{wide}rem")
    } else {
        format!(
            "clamp({}rem,(640px - 100vw)*999,{}rem)",
            wide.min(narrow),
            wide.max(narrow)
        )
    };
    format!(
        "<div data-newsletter-form=\"{}\" style=\"min-height:{height}\">\n  {inside}</div>\n\
         <script src=\"{base}{FORM_SCRIPT_PATH}\" async></script>",
        html_escape(&way.public_id)
    )
}

/// `protection`: sitekey of the signup protection for forms; it replaces Cloudflare Turnstile in the embed code.
pub fn snippet(public_url: &str, way: &Way, protection: Option<&str>) -> String {
    let base = public_url.trim_end_matches('/');
    let check = match (Check::of(way, protection.is_some()), protection) {
        (Check::Protection, Some(key)) => Some((
            key,
            Some(crate::signup_guard::ACTION),
            CheckScript {
                src: format!("{base}{}?render=explicit", crate::signup_guard::SCRIPT_PATH),
                api_base: Some(format!("{base}{}", crate::signup_guard::API_PATH)),
                class: "nl-check",
                global: crate::signup_guard::SCRIPT_GLOBAL,
                field: "check",
            },
        )),
        (Check::Turnstile, _) => way.turnstile_site_key.as_deref().map(|key| {
            (
                key,
                None,
                CheckScript {
                    src: TURNSTILE_SCRIPT.into(),
                    api_base: None,
                    class: "nl-turnstile",
                    global: "window.turnstile",
                    field: "cf-turnstile-response",
                },
            )
        }),
        _ => None,
    };
    let widget = check.as_ref().map(|(key, action, script)| {
        // The protection's widget shows nothing but errors until the served script learns otherwise from the setting
        // (no data-status here: one set by the website wins over the setting). Turnstile has its own look.
        // `data-form` names the form in the breakdown of rejections (card 3D2D4F65); in the HTML code the served script
        // sets it from `action`, so the identifier stands there once.
        let form = match way.integration {
            Integration::Php => " data-form=\"<?= FORM_ID ?>\"",
            Integration::Domain => "",
        };
        let action = action.map_or(String::new(), |a| {
            format!("{form} data-action=\"{a}\" style=\"{HIDDEN_STYLE}\"")
        });
        // Turnstile's widget adds its own hidden field to the form; the protection's answer goes in a field of ours.
        let field = if way.integration == Integration::Php && script.field == "check" {
            "\n  <input type=\"hidden\" name=\"check\">"
        } else {
            ""
        };
        format!(
            "\n  <div class=\"{}\" data-sitekey=\"{}\"{action}></div>{field}",
            script.class,
            html_escape(key)
        )
    });
    let check = check.map(|(_, _, script)| script);
    match way.integration {
        Integration::Domain => domain_snippet(public_url, way, widget.as_deref()),
        Integration::Php => php_snippet(public_url, way, widget.as_deref(), check.as_ref()),
    }
}

/// Sending a form of the HTML code, shared by the embed code and the served script.
const SUBMIT_TEMPLATE: &str = r#"  form.addEventListener("submit", async (event) => {
    event.preventDefault();
    if (!complete()) return;
    const data = new FormData(form);
    const consent = form.querySelector("[name=consent]");
    say("Einen Moment …", false);
    submit.disabled = true;
    try {
      const entry = {
        email: data.get("email"),
        consent: consent.checked,
        consent_text: consent.parentNode.textContent.trim(),
        website: data.get("website") || "",__TOKEN__
      };
      const response = await fetch(form.action, {
        method: "POST",
        headers: { "Content-Type": "text/plain" },
        body: JSON.stringify(entry),
      });
      const result = await response.json();
      say(response.ok
        ? (result.thanks || (result.immediate ? "__IMMEDIATE__" : "__PENDING__"))
        : (result.message || form.dataset.nlNotSent || "__RETRY__"), !response.ok);
      if (response.ok) form.reset();
      else if (result.field === "email") mark(form.elements.email);
    } catch {
      say(form.dataset.nlNotSent || "__RETRY__", true);
    } finally {__RESET__
      submit.disabled = false;
    }
  });
"#;

/// `token`: entry with the answer of the check; `reset`: a fresh check for the next attempt.
fn submit_handler(token: &str, reset: &str) -> String {
    SUBMIT_TEMPLATE
        .replace("__IMMEDIATE__", IMMEDIATE_TEXT)
        .replace("__PENDING__", PENDING_TEXT)
        .replace("__RETRY__", RETRY_TEXT)
        .replace("__TOKEN__", token)
        .replace("__RESET__", reset)
}

/// Path of the served form script. It carries the contract with the markup of the forms: a change that old markup
/// cannot live with gets a new path, this one stays.
pub const FORM_SCRIPT_PATH: &str = "/embed/v1.js";

const TURNSTILE_SCRIPT: &str =
    "https://challenges.cloudflare.com/turnstile/v0/api.js?render=explicit";

/// The script for every form of a page (card 656D40E8), from the same parts as the embed code. It holds nothing of
/// a form or a newsletter: the identifier is the form's `action`, the check is the box in its markup, and the
/// addresses of the protection follow the script's own.
pub fn form_script() -> String {
    // Cloudflare's widget only: the own protection answers to the same name, and Cloudflare's script never takes a
    // name that is already there. A promise of its own too: older embed codes with the protection share `nlCheck`.
    let turnstile = loader_code(
        &js_string(TURNSTILE_SCRIPT.split('?').next().unwrap_or_default()),
        &js_string(TURNSTILE_SCRIPT),
        "null",
        "nl-turnstile",
        "(window.turnstile === window.nlProtection ? undefined : window.turnstile)",
    )
    .replace("window.nlCheck", "window.nlCheckTurnstile")
    .replace(
        "    const script = document.createElement(\"script\");",
        "    if (window.turnstile && window.turnstile === window.nlProtection) delete window.turnstile;\n    const script = document.createElement(\"script\");",
    );
    let address = |path: &str| format!("`${{base}}{path}`");
    let protection = loader_code(
        &address(crate::signup_guard::SCRIPT_PATH),
        &address(&format!(
            "{}?render=explicit",
            crate::signup_guard::SCRIPT_PATH
        )),
        &address(&format!(
            "{}/",
            crate::signup_guard::API_PATH.trim_end_matches('/')
        )),
        "nl-check",
        crate::signup_guard::SCRIPT_GLOBAL,
    )
    .replace("window.nlCheck", "window.nlCheckProtection");
    let submit = submit_handler(
        "\n        ...(check && { [check.key]: await check.getToken() }),",
        "\n      await check?.resetToken().catch(() => {});",
    )
    // The whole sentence of the label in one line, also when the HTML of the form breaks and nests it.
    .replace(
        "consent.parentNode.textContent.trim()",
        "(consent.closest(\"label\") ?? consent.parentNode).textContent.replace(/\\s+/g, \" \").trim()",
    );
    include_str!("form_script.js")
        .replace("{FIELD_CHECK}", FIELD_CHECK)
        .replace(
            "{FORM_STYLE}",
            &serde_json::json!(crate::form_html::FORM_STYLE).to_string(),
        )
        .replace("{TURNSTILE_LOADER}", &turnstile)
        .replace("{PROTECTION_LOADER}", &protection)
        .replace("{SUBMIT}", &submit)
}

/// The loader of a check; every argument is a JavaScript expression but the class of the box.
fn loader_code(src_base: &str, src: &str, api_base: &str, class: &str, global: &str) -> String {
    LOADER_TEMPLATE
        .replace("__SRC_BASE__", src_base)
        .replace("__SRC__", src)
        .replace("__API_BASE__", api_base)
        .replace("__BOX__", &js_string(&format!(".{class}")))
        .replace("__GLOBAL__", global)
}

/// The fields stand on the website, the script comes from here. The identifier is only in `action`: the script finds its
/// forms itself and gives the message line its id.
fn domain_snippet(public_url: &str, way: &Way, widget: Option<&str>) -> String {
    let base = html_escape(public_url.trim_end_matches('/'));
    let fields = form_fields(
        widget.unwrap_or_default(),
        &html_escape(way.consent_sentence()),
        way,
    );
    format!(
        r#"<form class="nl-form" method="post" action="{base}/api/ways/{}">
{fields}
  <div class="nl-status" role="status" style="{LINE_STYLE}"></div>
</form>
<script src="{base}{FORM_SCRIPT_PATH}" async></script>"#,
        html_escape(&way.public_id)
    )
}

fn php_snippet(
    public_url: &str,
    way: &Way,
    widget: Option<&str>,
    check: Option<&CheckScript>,
) -> String {
    let base_url = public_url.replace('\\', "\\\\").replace('\'', "\\'");
    let form_id = &way.public_id;
    // After a refusal the page loads again: the address and the tick stay, and the field the answer names is marked.
    let fields = form_fields(
        widget.unwrap_or_default(),
        "<?= htmlspecialchars(CONSENT_TEXT, ENT_QUOTES, 'UTF-8') ?>",
        way,
    )
    .replace(
        r#"name="email""#,
        r#"name="email" value="<?= htmlspecialchars($email, ENT_QUOTES, 'UTF-8') ?>"<?= $wrong === 'email' ? ' aria-invalid="true" aria-describedby="nl-' . FORM_ID . '-status"' : '' ?>"#,
    )
    .replace(
        r#"name="consent" required"#,
        r#"name="consent" required<?= $consented ? ' checked' : '' ?>"#,
    );
    let consent = way
        .consent_sentence()
        .replace('\\', "\\\\")
        .replace('\'', "\\'");
    // The form field of the answer (Turnstile's widget fills its own, the script fills `check` for the protection);
    // without a check the form sends none.
    let answer = check.map_or("''".to_string(), |c| format!("$field('{}')", c.field));
    // The form posts as usual once its fields are complete; with a check the script waits for the answer first.
    let (loader, handler) = match check {
        Some(check) if check.field == "check" => (
            check.loader(),
            r#"  const answer = form.querySelector("[name=check]");
  form.addEventListener("submit", async (event) => {
    if (!complete()) return event.preventDefault();
    if (token) { answer.value = token; return; }
    event.preventDefault();
    try { await getToken(); } catch {}
    answer.value = token;
    form.submit();
  });"#,
        ),
        Some(check) => (
            check.loader(),
            r#"  form.addEventListener("submit", async (event) => {
    if (!complete()) return event.preventDefault();
    if (token) return;
    event.preventDefault();
    try { await getToken(); } catch {}
    form.submit();
  });"#,
        ),
        None => (
            String::new(),
            r#"  form.addEventListener("submit", (event) => {
    if (!complete()) event.preventDefault();
  });"#,
        ),
    };
    let script = format!(
        "\n<script>\n(() => {{\n  const form = document.getElementById(\"nl-<?= FORM_ID ?>\");\n{FIELD_CHECK}{loader}{handler}\n}})();\n</script>"
    );
    let title = if way.tag_id.is_some() {
        "Vormerken"
    } else {
        "Newsletter"
    };
    format!(
        r#"<?php
declare(strict_types=1);

require __DIR__ . '/../newsletter-sdk/src/autoload.php';

const FORM_ID = '{form_id}';
const CONSENT_TEXT = '{consent}';
$message = '';
$failed = false;
$email = '';
$consented = false;
$wrong = '';

if ($_SERVER['REQUEST_METHOD'] === 'POST') {{
    $field = static fn(string $name): string => is_string($_POST[$name] ?? null) ? $_POST[$name] : '';
    try {{
        $client = Newsletter\Client::forWebsite('{base_url}', getenv('NEWSLETTER_WEBSITE_KEY') ?: '');
        $result = $client->submitForm(
            FORM_ID,
            $field('email'),
            $field('consent') === 'on',
            CONSENT_TEXT,
            {answer},
            $field('website'),
        );
        $failed = !$result['ok'];
        $message = $result['ok']
            ? ($result['immediate'] ? '{IMMEDIATE_TEXT}' : '{PENDING_TEXT}')
            : $result['message'];
        $wrong = $failed ? (string) ($result['field'] ?? '') : '';
    }} catch (RuntimeException) {{
        $failed = true;
        $message = '{RETRY_TEXT}';
    }}
    if ($failed) {{
        $email = $field('email');
        $consented = $field('consent') === 'on';
    }}
}}
?>
<!doctype html>
<html lang="de">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <meta name="color-scheme" content="light dark">
  <title>{title}</title>
</head>
<body>
<h1>{title}</h1>
<form class="nl-form" id="nl-<?= FORM_ID ?>" method="post">
{fields}
  <div class="nl-status" id="nl-<?= FORM_ID ?>-status" role="<?= $failed ? 'alert' : 'status' ?>" style="{LINE_STYLE}"><?= htmlspecialchars($message, ENT_QUOTES, 'UTF-8') ?></div>
</form>{script}
</body>
</html>"#
    )
}

#[cfg(test)]
mod protection_tests {
    use super::*;

    fn way(integration: Integration, turnstile: bool) -> Way {
        Way {
            id: 1,
            public_id: "abcdefghijklmnopqrstuv".into(),
            name: "Website".into(),
            tag_id: Some(1),
            tag_name: Some("Info".into()),
            bot_protection: if turnstile {
                BotProtection::Turnstile
            } else {
                BotProtection::None
            },
            turnstile_site_key: turnstile.then(|| "cf-key".into()),
            turnstile_secret_enc: None,
            turnstile_secret_set: turnstile,
            confirmation_mail: true,
            integration,
            published: true,
            test_email: None,
            tested: true,
            link_host: None,
            link_page: None,
            privacy_url: None,
            newsletter_privacy_url: None,
            field_source: FieldSource::Website,
            heading: None,
            button_label: None,
            consent_text: None,
            embed_seen_at: None,
            own_template: false,
            preview_page: None,
        }
    }

    /// Card 656D40E8: fields without a form of their own would send nothing, and inside a form of the website the button
    /// would post the address there.
    #[test]
    fn the_script_puts_the_fields_into_a_form_of_their_own() {
        let script = form_script();
        assert!(script.contains("createElement(\"form\")"));
    }

    /// Card 656D40E8, draft A: the identifier stands in one place. The codes of 1.2.0 on websites keep working
    /// (`e2e/fixtures/embed-1.2.0-*`, run in `e2e/form-snippet.mjs`).
    #[test]
    fn the_identifier_stands_once_in_every_code() {
        let url = "https://news.example.test/";
        for integration in [Integration::Domain, Integration::Php] {
            for (w, key) in [
                (way(integration, false), None),
                (way(integration, true), None),
                (torwache(integration), Some("c1-forms")),
            ] {
                let code = snippet(url, &w, key);
                assert_eq!(code.matches(&w.public_id).count(), 1, "{code}");
            }
        }
        let code = snippet(url, &way(Integration::Domain, false), None);
        assert!(
            code.starts_with(
                "<form class=\"nl-form\" method=\"post\" action=\"https://news.example.test/api/ways/abcdefghijklmnopqrstuv\">"
            ),
            "{code}"
        );
        assert!(
            code.ends_with(
                "</form>\n<script src=\"https://news.example.test/embed/v1.js\" async></script>"
            ),
            "{code}"
        );
        assert!(!code.contains(" id=") && !code.contains("fetch("), "{code}");
        let php = snippet(url, &way(Integration::Php, false), None);
        assert!(
            php.contains("\nconst FORM_ID = 'abcdefghijklmnopqrstuv';\n"),
            "{php}"
        );
    }

    /// The code is a copy: what changes later needs a new one. A strict website must let the script in.
    #[test]
    fn instructions_say_what_to_do_on_the_website() {
        let url = "https://news.example.test/";
        let mut w = way(Integration::Domain, false);
        assert!(install_instructions(&w).contains("Nach jeder Änderung bitte neu einfügen"));
        for part in [
            "muss news.example.test dort einmal freigegeben werden",
            "Bereits eingebaute alte Codes funktionieren weiter",
            "nl-form (Formular)",
        ] {
            let text = install_note(url, &w, false);
            assert!(text.contains(part), "{part}: {text}");
        }
        w.field_source = FieldSource::System;
        assert!(install_instructions(&w).contains("nur dieses eine Mal"));
        let text = install_note(url, &w, false);
        assert!(
            text.contains("news.example.test") && !text.contains("nl-form"),
            "{text}"
        );
        let text = install_note(url, &way(Integration::Php, false), false);
        assert!(
            text.contains("nl-form") && !text.contains("Skriptzeile"),
            "{text}"
        );
    }

    #[test]
    fn own_texts_stand_in_the_embed_code_as_text() {
        let url = "https://news.example.test";
        let mut w = way(Integration::Domain, false);
        w.consent_text = Some("Ja, <b>gern</b> & \"jetzt\"".into());
        w.button_label = Some("Los <i>".into());
        let code = snippet(url, &w, None);
        assert!(
            code.contains("Ja, &lt;b&gt;gern&lt;/b&gt; &amp; &quot;jetzt&quot;</label>"),
            "{code}"
        );
        assert!(code.contains(">Los &lt;i&gt;</button>"), "{code}");
        w.integration = Integration::Php;
        w.consent_text = Some("Ja, geht's \\ los'; system('x');".into());
        let php = snippet(url, &w, None);
        assert!(
            php.contains(r"const CONSENT_TEXT = 'Ja, geht\'s \\ los\'; system(\'x\');';"),
            "{php}"
        );
    }

    #[test]
    fn code_for_fields_from_the_system_holds_no_field_and_no_script() {
        let w = way(Integration::Domain, false);
        let code = system_snippet(
            "https://news.example.test/",
            &w,
            Some("https://news.example.test/c/praxis/subscribe"),
            (24.0, 20.5),
        );
        assert_eq!(
            code,
            "<div data-newsletter-form=\"abcdefghijklmnopqrstuv\" style=\"min-height:clamp(20.5rem,(640px - 100vw)*999,24rem)\">\n  \
             <a href=\"https://news.example.test/c/praxis/subscribe\">Zum Newsletter anmelden</a></div>\n\
             <script src=\"https://news.example.test/embed/v1.js\" async></script>"
        );
        let code = system_snippet("https://news.example.test", &w, None, (22.0, 22.0));
        assert!(
            !code.contains("<a ") && code.contains("min-height:22rem\""),
            "{code}"
        );
    }

    fn torwache(integration: Integration) -> Way {
        let mut w = way(integration, false);
        w.bot_protection = BotProtection::Torwache;
        w
    }

    #[test]
    fn the_signup_protection_replaces_turnstile_in_the_embed_code() {
        let url = "https://news.example.test";
        let protected = snippet(url, &torwache(Integration::Domain), Some("c1-forms"));
        assert!(
            protected.contains("data-sitekey=\"c1-forms\""),
            "{protected}"
        );
        // the served script brings the script of the protection, not a script tag of its own
        assert!(!protected.contains("/protection/"), "{protected}");
        assert!(protected.contains("data-action=\"signup\""), "{protected}");
        assert!(
            !protected.contains("challenges.cloudflare.com"),
            "{protected}"
        );
        // without the protection Turnstile stays as configured
        let plain = snippet(url, &way(Integration::Domain, true), None);
        assert!(plain.contains("nl-turnstile") && !plain.contains("nl-check"));
        // the PHP page runs in the reader's browser too; the website's server only hands the answer on
        let php = snippet(url, &torwache(Integration::Php), Some("c1-forms"));
        assert!(php.contains("data-sitekey=\"c1-forms\""), "{php}");
        assert!(
            php.contains("\"https://news.example.test/protection/api.js?render=explicit\"")
                && php.contains("\"https://news.example.test/protection/v1/\"")
                && !php.contains("challenges.cloudflare.com"),
            "{php}"
        );
        assert!(php.contains("$field('check')"), "{php}");
    }

    /// Card 58A2A8A5: the embed code and its instructions carry only the parts of the check that is on.
    #[test]
    fn the_consent_sentence_of_a_tag_form_names_the_newsletter() {
        for integration in [Integration::Domain, Integration::Php] {
            let code = snippet("https://news.example.test", &way(integration, false), None);
            assert!(
                code.contains("Ja, ich möchte den Newsletter erhalten."),
                "{integration:?}: {code}"
            );
            assert!(!code.contains("informiert werden"), "{code}");
        }
    }

    #[test]
    fn embed_code_per_check_state() {
        let url = "https://news.example.test";
        for integration in [Integration::Domain, Integration::Php] {
            // Off: nothing about Turnstile, not even an empty field, a class or a comment.
            let mut off = way(integration, false);
            off.turnstile_site_key = Some("cf-key-left-over".into());
            let code = snippet(url, &off, None);
            let text = install_note(url, &off, false);
            for part in [code.as_str(), &text] {
                let lower = part.to_lowercase();
                assert!(
                    !lower.contains("turnstile") && !lower.contains("cloudflare"),
                    "{integration:?} off: {part}"
                );
                assert!(!part.contains("cf-key-left-over"), "{part}");
                assert!(!part.contains("/protection/") && !part.contains("nl-check"));
            }

            // Turnstile on: Cloudflare's script, the widget with the site key and its class.
            let on = way(integration, true);
            let code = snippet(url, &on, None);
            // The HTML code leaves loading to the served script.
            assert_eq!(
                code.contains("challenges.cloudflare.com/turnstile/v0/api.js"),
                integration == Integration::Php,
                "{code}"
            );
            assert!(
                code.contains(r#"<div class="nl-turnstile" data-sitekey="cf-key">"#),
                "{code}"
            );
            assert!(!code.contains("/protection/") && !code.contains("nl-check"));
            assert!(!code.contains("data-status"), "{code}");
            assert!(install_note(url, &on, false).contains("nl-turnstile (Sicherheitsprüfung)"));

            // Signup protection: only its parts, nothing named after Turnstile or Cloudflare (Lino: "mit Torwache nur
            // Torwache-Teile"), no Cloudflare site key.
            for turnstile in [false, true] {
                let mut w = way(integration, turnstile);
                w.bot_protection = BotProtection::Torwache;
                let code = snippet(url, &w, Some("c1-forms"));
                let text = install_note(url, &w, true);
                assert!(
                    code.contains(r#"<div class="nl-check" data-sitekey="c1-forms""#),
                    "{code}"
                );
                // The check shows nothing but errors; those and every message come into the one line under the button.
                // No data-status of our own: the newsletter's setting decides, an own attribute of the website would win.
                assert!(!code.contains("data-status"), "{code}");
                assert!(code.contains(r#"<div class="nl-status""#), "{code}");
                assert!(!code.contains("<p class=\"nl-status\""), "{code}");
                assert!(code.contains("min-height:"), "{code}");
                match integration {
                    Integration::Domain => assert!(!code.contains("<script>"), "{code}"),
                    Integration::Php => assert!(
                        code.contains(r#"<input type="hidden" name="check">"#)
                            && code.contains("$field('check')"),
                        "{code}"
                    ),
                }
                for part in [code.as_str(), &text] {
                    let lower = part.to_lowercase();
                    assert!(
                        !lower.contains("turnstile")
                            && !lower.contains("cloudflare")
                            && !part.contains("cf-key"),
                        "{integration:?} protection: {part}"
                    );
                }
                assert!(text.contains("nl-check (Sicherheitsprüfung)"), "{text}");
            }
        }
    }
}
