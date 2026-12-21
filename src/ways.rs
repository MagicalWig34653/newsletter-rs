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
    pub tag_id: u64,
    pub tag_name: String,
    pub turnstile: bool,
    pub turnstile_site_key: Option<String>,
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
#[derive(Debug, Clone, Default)]
pub struct WayInput {
    pub name: String,
    pub tag_id: u64,
    pub turnstile: bool,
    pub turnstile_site_key: Option<String>,
    pub integration: Option<Integration>,
    pub confirmation_mail: Option<bool>,
}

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
    if e.tag_id == 0 {
        return Err(("tag_id", "Bitte wählen Sie einen Tag."));
    }
    let key = e.turnstile_site_key.as_deref().unwrap_or_default().trim();
    if e.turnstile && key.is_empty() {
        return Err((
            "turnstile_site_key",
            "Für die Sicherheitsprüfung fehlt der Websiteschlüssel von Cloudflare Turnstile.",
        ));
    }
    if key.chars().count() > 100
        || key
            .chars()
            .any(|c| c.is_whitespace() || c == '"' || c == '<')
    {
        return Err((
            "turnstile_site_key",
            "Der Websiteschlüssel sieht nicht richtig aus. Bitte kopieren Sie ihn aus Cloudflare.",
        ));
    }
    Ok(())
}

const TEST_PROOF: &str = "EXISTS (
    SELECT 1 FROM tag_anmeldungen entry
    WHERE entry.mandant_id = w.mandant_id AND entry.tag_id = w.tag_id
      AND entry.email_norm = w.test_email AND entry.signup_at >= w.test_since
      AND entry.einwilligung_version = CONCAT('weg-', w.public_id)
      AND entry.widerrufen_at IS NULL
      AND (entry.confirmed_at IS NOT NULL OR entry.ohne_bestaetigung = 1)
)";

const COLUMNS: &str = "w.id, w.public_id, w.name, w.tag_id, t.name AS tag_name, w.turnstile, \
                       w.turnstile_site_key, COALESCE(w.confirmation_mail, t.bestaetigungsmail) AS confirmation_mail, \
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
            "SELECT {COLUMNS}, {TEST_PROOF} AS tested FROM optin_ways w JOIN tags t ON t.id = w.tag_id \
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
             FROM optin_ways w JOIN tags t ON t.id = w.tag_id AND t.mandant_id = w.mandant_id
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

    async fn own_tag(&self, tag_id: u64) -> Result<(), StoreError> {
        match self.tag(tag_id).await {
            Err(StoreError::NotFound) => Err(StoreError::State("Diesen Tag gibt es nicht.".into())),
            r => r.map(|_| ()),
        }
    }

    pub async fn way_create(&self, e: &WayInput) -> Result<u64, StoreError> {
        self.own_tag(e.tag_id).await?;
        let r = sqlx::query(
            "INSERT INTO optin_ways
             (mandant_id, public_id, name, tag_id, turnstile, turnstile_site_key, integration, confirmation_mail, published)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, FALSE)",
        )
        .bind(self.mandant())
        .bind(new_public_id())
        .bind(e.name.trim())
        .bind(e.tag_id)
        .bind(e.turnstile)
        .bind(site_key(e))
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
        let r = sqlx::query(
            "UPDATE optin_ways
             SET test_since = CASE WHEN tag_id <> ? OR turnstile <> ? OR NOT (turnstile_site_key <=> ?)
                   OR NOT (confirmation_mail <=> COALESCE(?, confirmation_mail))
                   THEN UTC_TIMESTAMP(3) ELSE test_since END,
                 name = ?, tag_id = ?, turnstile = ?, turnstile_site_key = ?,
                 confirmation_mail = COALESCE(?, confirmation_mail)
             WHERE id = ? AND mandant_id = ?",
        )
        .bind(e.tag_id)
        .bind(e.turnstile)
        .bind(site_key(e))
        .bind(e.confirmation_mail)
        .bind(e.name.trim())
        .bind(e.tag_id)
        .bind(e.turnstile)
        .bind(site_key(e))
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

    pub async fn way_publish(&self, id: u64) -> Result<(), StoreError> {
        let statement = format!(
            "UPDATE optin_ways w SET w.published = TRUE, w.test_email = NULL, w.test_since = NULL
             WHERE w.id = ? AND w.mandant_id = ? AND w.published = FALSE AND {TEST_PROOF}"
        );
        let result = sqlx::query(sqlx::AssertSqlSafe(statement))
            .bind(id)
            .bind(self.mandant())
            .execute(self.pool())
            .await?;
        if result.rows_affected() == 0 && !self.way_by_id(id).await?.published {
            return Err(StoreError::State(
                "Tragen Sie zuerst die Testadresse auf Ihrer Website ein. Wenn eine Mail kommt, bestätigen Sie den Eintrag darin.".into(),
            ));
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
            "Öffnen Sie die Zielseite im Website-Editor. Fügen Sie im Seiteninhalt an der gewünschten Stelle einen HTML-Codeblock ein und kopieren Sie den ganzen Ausschnitt hinein. Bei einer HTML-Datei kommt der Ausschnitt innerhalb von <body> direkt an die Stelle für das Formular."
        }
        Integration::Php => {
            "Legen Sie im öffentlichen Webordner Ihrer Website die Datei signup.php an. Kopieren Sie den ganzen Ausschnitt ab der ersten Zeile hinein. Legen Sie die PHP-Bibliothek als newsletter-sdk/src neben den Webordner und hinterlegen Sie den Inhalt der Schlüsseldatei als NEWSLETTER_WEBSITE_KEY in der Serverumgebung. Die Datei erzeugen Sie unter „Einstellungen“ bei „Adresse in E-Mails“, Weg „Über Ihre Website (SDK)“; gibt es schon eine, verwenden Sie diese. Verlinken Sie signup.php von der gewünschten Seite."
        }
    }
}

const CONSENT_TEXT: &str = "Ja, ich möchte informiert werden. Ich kann mich jederzeit austragen.";
const IMMEDIATE_TEXT: &str = "Danke, Sie sind eingetragen.";
const PENDING_TEXT: &str =
    "Fast geschafft: Bitte bestätigen Sie Ihre Adresse über den Link in der E-Mail.";
const RETRY_TEXT: &str = "Das hat nicht geklappt. Bitte versuchen Sie es später noch einmal.";

fn form_fields(widget: &str, consent_text: &str) -> String {
    format!(
        r#"  <label>E-Mail-Adresse <input type="email" name="email" required autocomplete="email"></label>
  <label><input type="checkbox" name="consent" required> {consent_text}</label>
  <input type="text" name="website" tabindex="-1" autocomplete="off" hidden>{widget}
  <button type="submit">Eintragen</button>"#
    )
}

/// `protection`: sitekey of the signup protection for forms; it replaces Cloudflare Turnstile in the embed code.
pub fn snippet(public_url: &str, way: &Way, protection: Option<&str>) -> String {
    let base = public_url.trim_end_matches('/');
    let own_script = format!(
        "\n<script src=\"{}{}\" data-api-base=\"{}{}\" async defer></script>",
        html_escape(base),
        crate::signup_guard::SCRIPT_PATH,
        html_escape(base),
        crate::signup_guard::API_PATH
    );
    let (widget, script) = match (protection, &way.turnstile, &way.turnstile_site_key) {
        (Some(key), _, _) => (
            format!(
                "\n  <div class=\"cf-turnstile\" data-sitekey=\"{}\" data-action=\"{}\"></div>",
                html_escape(key),
                crate::signup_guard::ACTION
            ),
            own_script.as_str(),
        ),
        (None, true, Some(key)) if way.confirmation_mail || way.integration == Integration::Php => {
            (
                format!(
                    "\n  <div class=\"cf-turnstile\" data-sitekey=\"{}\"></div>",
                    html_escape(key)
                ),
                "\n<script src=\"https://challenges.cloudflare.com/turnstile/v0/api.js\" async defer></script>",
            )
        }
        _ => (String::new(), ""),
    };
    match way.integration {
        Integration::Domain => domain_snippet(public_url, way, &widget, script),
        Integration::Php => php_snippet(public_url, way, &widget, script),
    }
}

fn domain_snippet(public_url: &str, way: &Way, widget: &str, script: &str) -> String {
    let action = format!(
        "{}/api/ways/{}",
        public_url.trim_end_matches('/'),
        way.public_id
    );
    let action = html_escape(&action);
    let id = format!("nl-{}", way.public_id);
    let fields = form_fields(widget, CONSENT_TEXT);
    format!(
        r#"<form id="{id}" action="{action}" method="post">
{fields}
  <p role="status" aria-live="polite"></p>
</form>{script}
<script>
(() => {{
  const form = document.getElementById("{id}");
  const status = form.querySelector("[role=status]");
  const submit = form.querySelector("button");
  form.addEventListener("submit", async (event) => {{
    event.preventDefault();
    const data = new FormData(form);
    const consent = form.querySelector("[name=consent]");
    const entry = {{
      email: data.get("email"),
      consent: consent.checked,
      consent_text: consent.parentNode.textContent.trim(),
      website: data.get("website") || "",
      turnstile: data.get("cf-turnstile-response") || "",
    }};
    status.textContent = "Einen Moment …";
    submit.disabled = true;
    try {{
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
      const widget = form.querySelector(".cf-turnstile");
      if (widget) window.turnstile?.reset(widget);
      submit.disabled = false;
    }}
  }});
}})();
</script>"#
    )
}

fn php_snippet(public_url: &str, way: &Way, widget: &str, script: &str) -> String {
    let base_url = public_url.replace('\\', "\\\\").replace('\'', "\\'");
    let form_id = &way.public_id;
    let fields = form_fields(
        widget,
        "<?= htmlspecialchars(CONSENT_TEXT, ENT_QUOTES, 'UTF-8') ?>",
    );
    format!(
        r#"<?php
declare(strict_types=1);

require __DIR__ . '/../newsletter-sdk/src/autoload.php';

const CONSENT_TEXT = '{CONSENT_TEXT}';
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
  <title>Vormerken</title>
</head>
<body>
<h1>Vormerken</h1>
<form method="post">
{fields}
  <p role="status" aria-live="polite"><?= htmlspecialchars($message, ENT_QUOTES, 'UTF-8') ?></p>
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
            tag_id: 1,
            tag_name: "Info".into(),
            turnstile,
            turnstile_site_key: turnstile.then(|| "cf-key".into()),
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
        assert!(protected.contains("src=\"https://news.example.test/protection/api.js\""));
        assert!(protected.contains("data-api-base=\"https://news.example.test/protection/v1/\""));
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
