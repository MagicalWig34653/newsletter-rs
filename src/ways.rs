//! Opt-in ways (card B21060E7): a form per purpose that any website can embed. The embed code posts straight to
//! `/api/ways/<public_id>`; the entry runs through the interest list's double opt-in and sets the way's tag. The
//! confirmation mail follows the tag's switch (card 07198739), so there is exactly one switch per tag.

use crate::store::{Store, StoreError};
use serde::Serialize;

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
}

/// What the admin UI and MCP may change.
#[derive(Debug, Clone, Default)]
pub struct WayInput {
    pub name: String,
    pub tag_id: u64,
    pub turnstile: bool,
    pub turnstile_site_key: Option<String>,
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

const COLUMNS: &str = "w.id, w.public_id, w.name, w.tag_id, t.name AS tag_name, w.turnstile, \
                       w.turnstile_site_key, t.bestaetigungsmail AS confirmation_mail";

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
            "SELECT {COLUMNS} FROM optin_ways w JOIN tags t ON t.id = w.tag_id \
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

    /// Public lookup across customers; the public id is the only key the website knows.
    pub async fn way_public(&self, public_id: &str) -> Result<(u64, Way), StoreError> {
        let row: Option<(u64,)> =
            sqlx::query_as("SELECT mandant_id FROM optin_ways WHERE public_id = ?")
                .bind(public_id)
                .fetch_optional(self.pool())
                .await?;
        let Some((mandant,)) = row else {
            return Err(StoreError::NotFound);
        };
        let q = format!(
            "SELECT {COLUMNS} FROM optin_ways w JOIN tags t ON t.id = w.tag_id WHERE w.public_id = ?"
        );
        let way: Way = sqlx::query_as(sqlx::AssertSqlSafe(q))
            .bind(public_id)
            .fetch_one(self.pool())
            .await?;
        Ok((mandant, way))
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
            "INSERT INTO optin_ways (mandant_id, public_id, name, tag_id, turnstile, turnstile_site_key) \
             VALUES (?, ?, ?, ?, ?, ?)",
        )
        .bind(self.mandant())
        .bind(new_public_id())
        .bind(e.name.trim())
        .bind(e.tag_id)
        .bind(e.turnstile)
        .bind(site_key(e))
        .execute(self.pool())
        .await
        .map_err(conflict)?;
        Ok(r.last_insert_id())
    }

    /// Changes name, tag and Turnstile; the public id stays so the embedded code keeps working.
    pub async fn way_update(&self, id: u64, e: &WayInput) -> Result<(), StoreError> {
        self.own_tag(e.tag_id).await?;
        let r = sqlx::query(
            "UPDATE optin_ways SET name = ?, tag_id = ?, turnstile = ?, turnstile_site_key = ? \
             WHERE id = ? AND mandant_id = ?",
        )
        .bind(e.name.trim())
        .bind(e.tag_id)
        .bind(e.turnstile)
        .bind(site_key(e))
        .bind(id)
        .bind(self.mandant())
        .execute(self.pool())
        .await
        .map_err(conflict)?;
        if r.rows_affected() == 0 {
            // MariaDB counts unchanged rows as unaffected: check that the way exists.
            self.ways()
                .await?
                .iter()
                .find(|w| w.id == id)
                .ok_or(StoreError::NotFound)?;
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

fn html_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Embed code for the website: a form with e-mail, consent and an invisible honeypot, plus a few lines of script
/// that send it and show the answer in place. The body is `text/plain`, so browsers need no CORS preflight.
pub fn snippet(public_url: &str, w: &Way) -> String {
    let action = format!(
        "{}/api/ways/{}",
        public_url.trim_end_matches('/'),
        w.public_id
    );
    let id = format!("nl-{}", w.public_id);
    let (widget, script) = match (&w.turnstile, &w.turnstile_site_key) {
        (true, Some(key)) => (
            format!(
                "\n  <div class=\"cf-turnstile\" data-sitekey=\"{}\"></div>",
                html_escape(key)
            ),
            "\n<script src=\"https://challenges.cloudflare.com/turnstile/v0/api.js\" async defer></script>",
        ),
        _ => (String::new(), ""),
    };
    format!(
        r#"<form id="{id}" action="{action}" method="post">
  <label>E-Mail-Adresse <input type="email" name="email" required autocomplete="email"></label>
  <label><input type="checkbox" name="consent" required> Ja, ich möchte informiert werden. Ich kann mich jederzeit austragen.</label>
  <input type="text" name="website" tabindex="-1" autocomplete="off" hidden>{widget}
  <button type="submit">Eintragen</button>
  <p role="status" aria-live="polite"></p>
</form>{script}
<script>
(function () {{
  var f = document.getElementById("{id}"), out = f.querySelector("[role=status]");
  f.addEventListener("submit", function (ev) {{
    ev.preventDefault();
    var d = new FormData(f), c = f.querySelector("[name=consent]");
    var body = {{ email: d.get("email"), consent: c.checked, consent_text: c.parentNode.textContent.trim(),
      website: d.get("website") || "", turnstile: d.get("cf-turnstile-response") || "" }};
    out.textContent = "Einen Moment …";
    fetch(f.action, {{ method: "POST", headers: {{ "Content-Type": "text/plain" }}, body: JSON.stringify(body) }})
      .then(function (r) {{ return r.json().then(function (j) {{ return [r.ok, j]; }}); }})
      .then(function (x) {{
        if (!x[0]) {{ out.textContent = x[1].fehler || "Das hat nicht geklappt. Bitte versuchen Sie es später noch einmal."; return; }}
        f.reset();
        out.textContent = x[1].sofort ? "Danke, Sie sind eingetragen."
          : "Fast geschafft: Bitte bestätigen Sie Ihre Adresse über den Link in der E-Mail, die wir Ihnen gerade geschickt haben.";
      }})
      .catch(function () {{ out.textContent = "Das hat nicht geklappt. Bitte versuchen Sie es später noch einmal."; }});
  }});
}})();
</script>"#
    )
}
