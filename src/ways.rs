//! Website opt-in forms. Both integrations share the existing interest list and confirmation template.

use crate::hilfe::html_escape;
use crate::store::{Store, StoreError};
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

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
pub struct Way {
    pub id: u64,
    pub public_id: String,
    pub name: String,
    /// `None`: the form signs up for the newsletter and sets no tag.
    pub tag_id: Option<u64>,
    pub tag_name: Option<String>,
    pub turnstile: bool,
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
}

impl Way {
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
    pub turnstile: bool,
    pub turnstile_site_key: Option<String>,
    /// New secret key, already encrypted (see [`seal_secret`]); `None` keeps the saved one.
    pub turnstile_secret: Option<String>,
    pub integration: Option<Integration>,
    pub confirmation_mail: Option<bool>,
}

/// Encrypts a pasted secret key for storing; empty input means "unchanged".
pub fn seal_secret(key: &crate::schluessel::Schluessel, plain: Option<&str>) -> Option<String> {
    plain
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| key.verschluesseln(s))
}

/// Shown when Turnstile is on and no secret key is saved.
pub const MISSING_SECRET: &str =
    "Für die Sicherheitsprüfung fehlt der Secret Key von Cloudflare Turnstile.";

/// Field and user-facing message of a rejected input.
pub type FieldError = (&'static str, &'static str);

pub fn check(e: &WayInput) -> Result<(), FieldError> {
    let n = e.name.trim();
    if n.is_empty() {
        return Err(("name", "Bitte geben Sie dem Formular einen Namen."));
    }
    if n.chars().count() > 100 {
        return Err(("name", "Der Name darf höchstens 100 Zeichen lang sein."));
    }
    let key = e.turnstile_site_key.as_deref().unwrap_or_default().trim();
    if e.turnstile && key.is_empty() {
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

const COLUMNS: &str = "w.id, w.public_id, w.name, w.tag_id, t.name AS tag_name, w.turnstile, \
                       w.turnstile_site_key, w.turnstile_secret AS turnstile_secret_enc, \
                       (w.turnstile_secret IS NOT NULL AND w.turnstile_secret <> '') AS turnstile_secret_set, COALESCE(w.confirmation_mail, t.bestaetigungsmail, TRUE) AS confirmation_mail, \
                       w.integration, w.published, w.test_email, w.link_host, w.link_page";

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
        Ok((customer, sqlx::FromRow::from_row(&row)?))
    }

    async fn own_tag(&self, tag_id: Option<u64>) -> Result<(), StoreError> {
        let Some(tag_id) = tag_id else { return Ok(()) };
        match self.tag(tag_id).await {
            Err(StoreError::NotFound) => Err(StoreError::State("Diesen Tag gibt es nicht.".into())),
            r => r.map(|_| ()),
        }
    }

    pub async fn way_create(&self, e: &WayInput) -> Result<u64, StoreError> {
        self.own_tag(e.tag_id).await?;
        if e.turnstile && e.turnstile_secret.is_none() {
            return Err(StoreError::State(MISSING_SECRET.into()));
        }
        let r = sqlx::query(
            "INSERT INTO optin_ways
             (mandant_id, public_id, name, tag_id, turnstile, turnstile_site_key, turnstile_secret, integration, confirmation_mail, published)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, FALSE)",
        )
        .bind(self.mandant())
        .bind(new_public_id())
        .bind(e.name.trim())
        .bind(e.tag_id)
        .bind(e.turnstile)
        .bind(site_key(e))
        .bind(&e.turnstile_secret)
        .bind(e.integration.unwrap_or_default().as_str())
        .bind(e.confirmation_mail.unwrap_or(true))
        .execute(self.pool())
        .await
        .map_err(conflict)?;
        Ok(r.last_insert_id())
    }

    /// Changes name, tag and Turnstile; the public id stays so the embedded code keeps working.
    pub async fn way_update(&self, id: u64, e: &WayInput) -> Result<(), StoreError> {
        self.own_tag(e.tag_id).await?;
        let existing = self.way_by_id(id).await?;
        if e.integration
            .is_some_and(|integration| integration != existing.integration)
        {
            return Err(StoreError::State(
                "Die Anbindung eines bestehenden Formulars kann nicht geändert werden. Legen Sie dafür ein neues Formular an.".into(),
            ));
        }
        if e.turnstile && e.turnstile_secret.is_none() && !existing.turnstile_secret_set {
            return Err(StoreError::State(MISSING_SECRET.into()));
        }
        let r = sqlx::query(
            "UPDATE optin_ways
             SET test_since = CASE WHEN NOT (tag_id <=> ?) OR turnstile <> ? OR NOT (turnstile_site_key <=> ?)
                   OR ? OR NOT (confirmation_mail <=> COALESCE(?, confirmation_mail))
                   THEN UTC_TIMESTAMP(3) ELSE test_since END,
                 name = ?, tag_id = ?, turnstile = ?, turnstile_site_key = ?,
                 turnstile_secret = COALESCE(?, turnstile_secret),
                 confirmation_mail = COALESCE(?, confirmation_mail)
             WHERE id = ? AND mandant_id = ?",
        )
        .bind(e.tag_id)
        .bind(e.turnstile)
        .bind(site_key(e))
        .bind(e.turnstile_secret.is_some())
        .bind(e.confirmation_mail)
        .bind(e.name.trim())
        .bind(e.tag_id)
        .bind(e.turnstile)
        .bind(site_key(e))
        .bind(&e.turnstile_secret)
        .bind(e.confirmation_mail)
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

pub fn install_instructions(integration: Integration) -> &'static str {
    match integration {
        Integration::Domain => {
            "Öffnen Sie die Zielseite im Website-Editor. Fügen Sie im Seiteninhalt an der gewünschten Stelle einen HTML-Codeblock ein und kopieren Sie den ganzen Ausschnitt hinein. Bei einer HTML-Datei kommt der Ausschnitt innerhalb von <body> direkt an die Stelle für das Formular. Zum Gestalten tragen die Teile feste Klassen: nl-form (Formular), nl-email (E-Mail-Feld), nl-consent (Einwilligung), nl-turnstile (Sicherheitsprüfung), nl-submit (Knopf) und nl-status (Meldung). Es wird kein CSS mitgeliefert."
        }
        Integration::Php => {
            "Legen Sie im öffentlichen Webordner Ihrer Website die Datei signup.php an. Kopieren Sie den ganzen Ausschnitt ab der ersten Zeile hinein. Legen Sie die PHP-Bibliothek als newsletter-sdk/src neben den Webordner und hinterlegen Sie den Inhalt der Schlüsseldatei als NEWSLETTER_WEBSITE_KEY in der Serverumgebung. Die Datei erzeugen Sie unter „Einstellungen“ bei „Adresse in E-Mails“, Weg „Über Ihre Website (SDK)“; gibt es schon eine, verwenden Sie diese. Verlinken Sie signup.php von der gewünschten Seite. Zum Gestalten tragen die Teile feste Klassen: nl-form (Formular), nl-email (E-Mail-Feld), nl-consent (Einwilligung), nl-turnstile (Sicherheitsprüfung), nl-submit (Knopf) und nl-status (Meldung). Es wird kein CSS mitgeliefert."
        }
    }
}

const CONSENT_TEXT: &str = "Ja, ich möchte informiert werden. Ich kann mich jederzeit austragen.";
const NEWSLETTER_CONSENT_TEXT: &str =
    "Ja, ich möchte den Newsletter erhalten. Ich kann mich jederzeit abmelden.";

/// Wording next to the checkbox: a form without tag asks for the newsletter itself.
fn consent_text(way: &Way) -> &'static str {
    match way.tag_id {
        Some(_) => CONSENT_TEXT,
        None => NEWSLETTER_CONSENT_TEXT,
    }
}
const IMMEDIATE_TEXT: &str = "Danke, Sie sind eingetragen.";
const PENDING_TEXT: &str = "Danke! Bitte schauen Sie in Ihr Postfach.";
const RETRY_TEXT: &str = "Das hat nicht geklappt. Bitte versuchen Sie es später noch einmal.";

fn form_fields(widget: &str, consent_text: &str) -> String {
    // The e-mail field has no visible label text: a placeholder shows it and `aria-label` names it for screen readers.
    // The consent text stays visible next to its box; the script reads it through the label around the box.
    format!(
        r#"  <input class="nl-email" type="email" name="email" placeholder="E-Mail-Adresse" aria-label="E-Mail-Adresse" required autocomplete="email">
  <label class="nl-consent"><input type="checkbox" name="consent" required> {consent_text}</label>
  <input type="text" name="website" tabindex="-1" autocomplete="off" aria-hidden="true" hidden style="display:none">{widget}
  <button class="nl-submit" type="submit">Eintragen</button>"#
    )
}

/// Turnstile runs only once someone uses the form (focus), and `api.js` is loaded once per page however many forms
/// the page has: the loader is shared through `window.nlTurnstile`. Explicit rendering keeps Cloudflare's script
/// from starting a widget for every form while the page loads.
const LOADER_TEMPLATE: &str = r#"  const loadTurnstile = () => (window.nlTurnstile ??= new Promise((resolve, reject) => {
    let tries = 0;
    const done = () => {
      if (window.turnstile) return resolve(window.turnstile);
      if (++tries > 200) { window.nlTurnstile = null; return reject(new Error("turnstile")); }
      setTimeout(done, 50);
    };
    if (window.turnstile || [...document.scripts].some((s) => s.src.startsWith(__SRC_BASE__))) return done();
    const script = document.createElement("script");
    script.src = __SRC__;
    if (__API_BASE__) script.dataset.apiBase = __API_BASE__;
    script.async = true;
    script.onload = done;
    script.onerror = () => { window.nlTurnstile = null; reject(new Error("turnstile")); };
    document.head.appendChild(script);
  }));
  const box = form.querySelector(".nl-turnstile");
  let widget = null;
  let token = "";
  let waiting = null;
  const start = () => (widget ??= loadTurnstile().then((ts) => ({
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
"#;

/// Where the script of the check comes from: Cloudflare Turnstile, or the signup protection of this installation
/// (it speaks the same `turnstile` interface).
struct CheckScript {
    src: String,
    api_base: Option<String>,
}

fn js_string(value: &str) -> String {
    serde_json::to_string(value)
        .unwrap_or_default()
        .replace('<', "\\u003c")
}

impl CheckScript {
    /// The loader code of a form; every form of a page shares one script through `window.nlTurnstile`.
    fn loader(&self) -> String {
        let base = self.src.split('?').next().unwrap_or_default();
        LOADER_TEMPLATE
            .replace("__SRC_BASE__", &js_string(base))
            .replace("__SRC__", &js_string(&self.src))
            .replace(
                "__API_BASE__",
                &self.api_base.as_deref().map_or("null".into(), js_string),
            )
    }
}

/// `protection`: sitekey of the signup protection for forms; it replaces Cloudflare Turnstile in the embed code.
pub fn snippet(public_url: &str, way: &Way, protection: Option<&str>) -> String {
    let base = public_url.trim_end_matches('/');
    let widget = |key: &str, action: Option<&str>| {
        let action = action.map_or(String::new(), |a| format!(" data-action=\"{a}\""));
        format!(
            "\n  <div class=\"nl-turnstile\" data-sitekey=\"{}\"{action}></div>",
            html_escape(key)
        )
    };
    let (widget, check) = match (protection, way.turnstile, way.turnstile_site_key.as_deref()) {
        (Some(key), _, _) => (
            Some(widget(key, Some(crate::signup_guard::ACTION))),
            Some(CheckScript {
                src: format!("{base}{}?render=explicit", crate::signup_guard::SCRIPT_PATH),
                api_base: Some(format!("{base}{}", crate::signup_guard::API_PATH)),
            }),
        ),
        (None, true, Some(key)) if way.confirmation_mail || way.integration == Integration::Php => {
            (
                Some(widget(key, None)),
                Some(CheckScript {
                    src: "https://challenges.cloudflare.com/turnstile/v0/api.js?render=explicit"
                        .into(),
                    api_base: None,
                }),
            )
        }
        _ => (None, None),
    };
    match way.integration {
        Integration::Domain => domain_snippet(public_url, way, widget.as_deref(), check.as_ref()),
        Integration::Php => php_snippet(public_url, way, widget.as_deref(), check.as_ref()),
    }
}

fn domain_snippet(
    public_url: &str,
    way: &Way,
    widget: Option<&str>,
    check: Option<&CheckScript>,
) -> String {
    let action = format!(
        "{}/api/ways/{}",
        public_url.trim_end_matches('/'),
        way.public_id
    );
    let action = html_escape(&action);
    let id = format!("nl-{}", way.public_id);
    let fields = form_fields(widget.unwrap_or_default(), consent_text(way));
    let (loader, token, reset) = match check {
        Some(check) => (
            check.loader(),
            "await getToken()",
            "await resetToken().catch(() => {});",
        ),
        None => (String::new(), "\"\"", ""),
    };
    format!(
        r#"<form class="nl-form" id="{id}" action="{action}" method="post">
{fields}
  <p class="nl-status" role="status" aria-live="polite"></p>
</form>
<script>
(() => {{
  const form = document.getElementById("{id}");
  const status = form.querySelector("[role=status]");
  const submit = form.querySelector("button");
{loader}  form.addEventListener("submit", async (event) => {{
    event.preventDefault();
    const data = new FormData(form);
    const consent = form.querySelector("[name=consent]");
    status.textContent = "Einen Moment …";
    submit.disabled = true;
    try {{
      const entry = {{
        email: data.get("email"),
        consent: consent.checked,
        consent_text: consent.parentNode.textContent.trim(),
        website: data.get("website") || "",
        turnstile: {token},
      }};
      const response = await fetch(form.action, {{
        method: "POST",
        headers: {{ "Content-Type": "text/plain" }},
        body: JSON.stringify(entry),
      }});
      const result = await response.json();
      status.textContent = response.ok
        ? (result.immediate ? "{IMMEDIATE_TEXT}" : "{PENDING_TEXT}")
        : (result.message || "{RETRY_TEXT}");
      if (response.ok) form.reset();
    }} catch {{
      status.textContent = "{RETRY_TEXT}";
    }} finally {{
      {reset}
      submit.disabled = false;
    }}
  }});
}})();
</script>"#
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
    let fields = form_fields(
        widget.unwrap_or_default(),
        "<?= htmlspecialchars(CONSENT_TEXT, ENT_QUOTES, 'UTF-8') ?>",
    );
    let consent = consent_text(way);
    // The form posts as usual; with Turnstile a short script waits for the answer before it sends.
    let script = match check {
        Some(check) => format!(
            "\n<script>\n(() => {{\n  const form = document.getElementById(\"nl-{form_id}\");\n{}  form.addEventListener(\"submit\", async (event) => {{\n    if (token) return;\n    event.preventDefault();\n    try {{ await getToken(); }} catch {{}}\n    form.submit();\n  }});\n}})();\n</script>",
            check.loader()
        ),
        None => String::new(),
    };
    let title = if way.tag_id.is_some() {
        "Vormerken"
    } else {
        "Newsletter"
    };
    format!(
        r#"<?php
declare(strict_types=1);

require __DIR__ . '/../newsletter-sdk/src/autoload.php';

const CONSENT_TEXT = '{consent}';
$message = '';

if ($_SERVER['REQUEST_METHOD'] === 'POST') {{
    $field = static fn(string $name): string => is_string($_POST[$name] ?? null) ? $_POST[$name] : '';
    try {{
        $client = Newsletter\Client::forWebsite('{base_url}', getenv('NEWSLETTER_WEBSITE_KEY') ?: '');
        $result = $client->submitForm(
            '{form_id}',
            $field('email'),
            $field('consent') === 'on',
            CONSENT_TEXT,
            $field('cf-turnstile-response'),
            $field('website'),
        );
        $message = $result['ok']
            ? ($result['immediate'] ? '{IMMEDIATE_TEXT}' : '{PENDING_TEXT}')
            : $result['message'];
    }} catch (RuntimeException) {{
        $message = '{RETRY_TEXT}';
    }}
}}
?>
<!doctype html>
<html lang="de">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <title>{title}</title>
</head>
<body>
<h1>{title}</h1>
<form class="nl-form" id="nl-{form_id}" method="post">
{fields}
  <p class="nl-status" role="status" aria-live="polite"><?= htmlspecialchars($message, ENT_QUOTES, 'UTF-8') ?></p>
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
            turnstile,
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
        }
    }

    #[test]
    fn the_signup_protection_replaces_turnstile_in_the_embed_code() {
        let url = "https://news.example.test";
        let protected = snippet(url, &way(Integration::Domain, true), Some("c1-forms"));
        assert!(
            protected.contains("data-sitekey=\"c1-forms\""),
            "{protected}"
        );
        // one shared loader per page brings the script of the protection, not a script tag of its own
        assert!(
            protected.contains("\"https://news.example.test/protection/api.js?render=explicit\"")
        );
        assert!(protected.contains("\"https://news.example.test/protection/v1/\""));
        assert!(protected.contains("data-action=\"signup\""), "{protected}");
        assert!(
            !protected.contains("challenges.cloudflare.com"),
            "{protected}"
        );
        // without the protection Turnstile stays as configured
        let plain = snippet(url, &way(Integration::Domain, true), None);
        assert!(plain.contains("challenges.cloudflare.com") && !plain.contains("/protection/"));
        // the PHP page runs in the reader's browser too; the website's server only hands the answer on
        let php = snippet(url, &way(Integration::Php, true), Some("c1-forms"));
        assert!(php.contains("data-sitekey=\"c1-forms\""), "{php}");
        assert!(
            php.contains("/protection/api.js") && !php.contains("challenges.cloudflare.com"),
            "{php}"
        );
        assert!(php.contains("$field('cf-turnstile-response')"), "{php}");
    }
}
