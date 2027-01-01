//! HTML of the sign-up forms (card 656D40E8): one template per newsletter, a form may have its own. The page
//! „Formulare“, the MCP tools and the websites all go through here. What people type is kept as typed; it is checked
//! (`form_html`) every time it is shown, published or delivered.

use crate::form_html::{self, Checked, Part, Problem, Values};
use crate::form_look::{Around, Look};
use crate::store::{Store, StoreError};
use crate::util::html_escape;
use crate::ways::{FieldSource, Integration, Way};
use chrono::{DateTime, NaiveDateTime, Utc};
use serde::Serialize;
use serde_json::{Value, json};

mod preview_link;
pub use preview_link::{Link, Preview as LinkedPreview, Wanted, linked};

/// Published versions that are shown for going back. All of them stay stored until the form is deleted: they prove what people saw when they agreed.
const VERSIONS: u32 = 30;

/// Why an action did not happen; the sentences are for people.
#[derive(Debug)]
pub enum Error {
    NotFound,
    /// The HTML cannot be published like this.
    Invalid(Vec<Problem>),
    /// The order of steps does not fit.
    State(String),
    /// Someone else changed it since the editor loaded it.
    Conflict,
    Input(String),
    Store(StoreError),
}

pub const CONFLICT: &str = "Jemand anderes hat dieses HTML inzwischen geändert. Laden Sie den neuen Stand; Ihr Text \
                            bleibt bis dahin im Feld stehen.";

impl From<StoreError> for Error {
    fn from(e: StoreError) -> Self {
        match e {
            StoreError::NotFound => Error::NotFound,
            e => Error::Store(e),
        }
    }
}

impl From<sqlx::Error> for Error {
    fn from(e: sqlx::Error) -> Self {
        Error::Store(e.into())
    }
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::NotFound => write!(f, "Dieses Formular gibt es nicht."),
            Error::Invalid(p) => write!(f, "Nicht veröffentlichbar: {}", sentences(p)),
            Error::State(t) | Error::Input(t) => write!(f, "{t}"),
            Error::Conflict => write!(f, "{CONFLICT}"),
            Error::Store(e) => write!(f, "{e}"),
        }
    }
}

/// The problems as one text, each with its line.
pub fn sentences(problems: &[Problem]) -> String {
    problems
        .iter()
        .map(|p| match p.line {
            Some(n) => format!("Zeile {n}: {}", p.text),
            None => p.text.clone(),
        })
        .collect::<Vec<_>>()
        .join(" ")
}

#[derive(Debug, Clone, sqlx::FromRow)]
struct Row {
    id: u64,
    in_use: bool,
    html: Option<String>,
    published_at: Option<NaiveDateTime>,
    published_by: Option<String>,
    draft_html: Option<String>,
    draft_saved_at: Option<NaiveDateTime>,
    draft_saved_by: Option<String>,
}

const COLUMNS: &str = "t.id, t.in_use, t.html, t.published_at, t.published_by, t.draft_html, t.draft_saved_at, \
                       t.draft_saved_by";

fn revision(row: Option<&Row>) -> String {
    let stamp = |t: Option<NaiveDateTime>| {
        t.map_or("-".into(), |t| t.and_utc().timestamp_millis().to_string())
    };
    match row {
        Some(r) => format!(
            "{}.{}.{}",
            stamp(r.draft_saved_at),
            stamp(r.published_at),
            u8::from(r.in_use)
        ),
        None => String::new(),
    }
}

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
pub struct Version {
    pub id: u64,
    #[serde(skip)]
    pub html: String,
    pub published_at: Option<NaiveDateTime>,
    pub published_by: Option<String>,
}

/// The texts of a form, with the ones of the program where nothing is entered.
pub fn values_of(way: &Way) -> Values {
    Values {
        heading: way.heading.clone().unwrap_or_default(),
        button_label: way.button_text().to_string(),
        consent_text: way.consent_sentence().to_string(),
        privacy_url: way.privacy_link().map(String::from),
    }
}

/// For a newsletter without a form yet.
fn sample_values(privacy_url: Option<String>) -> Values {
    Values {
        heading: "Ihre Überschrift".into(),
        button_label: crate::ways::BUTTON_TEXT.into(),
        consent_text: crate::ways::CONSENT_TEXT.into(),
        privacy_url,
    }
}

/// What publishing the newsletter's template means for a form.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Effect {
    /// It uses the template, and its website asks for it.
    Changes,
    /// It uses the template, but the new code is not on the website yet.
    NotEmbedded,
    /// Its fields stand on the website.
    OnWebsite,
    OwnTemplate,
}

fn effect(way: &Way) -> Effect {
    if way.integration == Integration::Php || way.field_source == FieldSource::Website {
        Effect::OnWebsite
    } else if way.own_template {
        Effect::OwnTemplate
    } else if way.embed_seen_at.is_none() {
        Effect::NotEmbedded
    } else {
        Effect::Changes
    }
}

/// `embedded`: the code on the website can show a draft; `page`: where the last preview link led.
fn form_state(w: &Way) -> Value {
    json!({
        "id": w.id,
        "name": w.name,
        "effect": effect(w),
        "embedded": preview_link::embedded(w),
        "page": w.preview_page,
    })
}

/// Everything of one newsletter's templates: `form` is `None` for the newsletter's template itself.
pub struct Templates<'a> {
    pub store: &'a Store,
}

impl Templates<'_> {
    async fn way(&self, id: u64) -> Result<Way, Error> {
        let w = self.store.ways().await?.into_iter().find(|w| w.id == id);
        match w {
            Some(w) if w.integration == Integration::Php => Err(Error::State(
                "Dieses Formular läuft über die PHP-Bibliothek: Sein HTML steht in der PHP-Seite Ihrer Website."
                    .into(),
            )),
            Some(w) => Ok(w),
            None => Err(Error::NotFound),
        }
    }

    async fn row<'e>(
        &self,
        db: impl sqlx::Executor<'e, Database = sqlx::MySql>,
        form: Option<u64>,
        lock: bool,
    ) -> Result<Option<Row>, sqlx::Error> {
        let lock = if lock { " FOR UPDATE" } else { "" };
        match form {
            None => {
                sqlx::query_as(sqlx::AssertSqlSafe(format!(
                    "SELECT {COLUMNS} FROM form_templates t WHERE t.mandant_id = ?{lock}"
                )))
                .bind(self.store.mandant())
                .fetch_optional(db)
                .await
            }
            Some(id) => {
                sqlx::query_as(sqlx::AssertSqlSafe(format!(
                    "SELECT {COLUMNS} FROM form_templates t JOIN optin_ways w ON w.id = t.form_id \
                     WHERE t.form_id = ? AND w.mandant_id = ?{lock}"
                )))
                .bind(id)
                .bind(self.store.mandant())
                .fetch_optional(db)
                .await
            }
        }
    }

    /// The template of the newsletter as websites get it.
    async fn newsletter_html(&self) -> Result<String, Error> {
        Ok(self
            .row(self.store.pool(), None, false)
            .await?
            .and_then(|r| r.html)
            .unwrap_or_else(|| form_html::DEFAULT.to_string()))
    }

    /// Values the HTML is checked with: for the newsletter's template a privacy link is asked for as soon as one
    /// form has an address, and every form's own sentence must fit.
    async fn check_all(&self, form: Option<&Way>, html: &str) -> Result<Vec<Problem>, Error> {
        if let Some(w) = form {
            return Ok(form_html::check(html, &values_of(w)).problems);
        }
        let ways = self.store.ways().await?;
        let mut all: Vec<Values> = ways
            .iter()
            .filter(|w| matches!(effect(w), Effect::Changes | Effect::NotEmbedded))
            .map(values_of)
            .collect();
        if all.is_empty() {
            all.push(sample_values(self.newsletter_privacy().await?));
        }
        let mut problems: Vec<Problem> = Vec::new();
        for v in &all {
            for p in form_html::check(html, v).problems {
                if !problems.contains(&p) {
                    problems.push(p);
                }
            }
        }
        Ok(problems)
    }

    async fn newsletter_privacy(&self) -> Result<Option<String>, Error> {
        Ok(self
            .store
            .customer()
            .await?
            .datenschutz_url
            .filter(|u| !u.trim().is_empty()))
    }

    /// What the editor shows.
    pub async fn read(&self, form: Option<u64>) -> Result<Value, Error> {
        let way = match form {
            Some(id) => Some(self.way(id).await?),
            None => None,
        };
        let row = self.row(self.store.pool(), form, false).await?;
        let start = match (&way, row.as_ref().and_then(|r| r.html.clone())) {
            (_, Some(html)) => html,
            (Some(_), None) => self.newsletter_html().await?,
            (None, None) => form_html::DEFAULT.to_string(),
        };
        let draft = row.as_ref().and_then(|r| r.draft_html.clone());
        let html = draft.clone().unwrap_or(start);
        let problems = self.check_all(way.as_ref(), &html).await?;
        let versions: Vec<Version> = match &row {
            Some(r) => {
                sqlx::query_as(
                    "SELECT id, html, published_at, published_by FROM form_template_versions WHERE template_id = ? \
                     ORDER BY replaced_at DESC, id DESC LIMIT ?",
                )
                .bind(r.id)
                .bind(VERSIONS)
                .fetch_all(self.store.pool())
                .await?
            }
            None => Vec::new(),
        };
        let forms: Vec<Value> = self
            .store
            .ways()
            .await?
            .iter()
            .filter(|w| w.integration == Integration::Domain)
            .map(form_state)
            .collect();
        let hosts = crate::signup_guard::switches(self.store, self.store.mandant())
            .await?
            .form_hosts;
        Ok(json!({
            "form": way.as_ref().map(form_state),
            "html": html,
            "has_draft": draft.is_some(),
            "draft_saved_at": row.as_ref().and_then(|r| r.draft_saved_at),
            "draft_saved_by": row.as_ref().and_then(|r| r.draft_saved_by.clone()),
            "published_at": row.as_ref().and_then(|r| r.published_at),
            "published_by": row.as_ref().and_then(|r| r.published_by.clone()),
            "published": row.as_ref().is_some_and(|r| r.html.is_some()),
            "own_in_use": way.is_some() && row.as_ref().is_some_and(|r| r.in_use && r.html.is_some()),
            "revision": revision(row.as_ref()),
            "problems": problems,
            "versions": versions,
            "forms": forms,
            "look": self.look().await?.map(|l| look_state(&l)),
            "hosts": hosts,
        }))
    }

    async fn locked(
        &self,
        tx: &mut sqlx::Transaction<'_, sqlx::MySql>,
        form: Option<u64>,
        seen: Option<&str>,
    ) -> Result<Row, Error> {
        // The row is made once and then locked, so two people cannot start a draft side by side.
        match form {
            None => {
                sqlx::query(
                    "INSERT IGNORE INTO form_templates (mandant_id, in_use) VALUES (?, TRUE)",
                )
                .bind(self.store.mandant())
                .execute(&mut **tx)
                .await?;
            }
            Some(id) => {
                sqlx::query("INSERT IGNORE INTO form_templates (form_id) VALUES (?)")
                    .bind(id)
                    .execute(&mut **tx)
                    .await?;
            }
        }
        let row = self
            .row(&mut **tx, form, true)
            .await?
            .ok_or(Error::NotFound)?;
        let untouched =
            row.draft_saved_at.is_none() && row.published_at.is_none() && row.html.is_none();
        match seen {
            Some(seen) if seen != revision(Some(&row)) && !(seen.is_empty() && untouched) => {
                Err(Error::Conflict)
            }
            _ => Ok(row),
        }
    }

    async fn write_draft(
        &self,
        tx: &mut sqlx::Transaction<'_, sqlx::MySql>,
        row: &Row,
        html: Option<&str>,
        by: &str,
        now: DateTime<Utc>,
    ) -> Result<(), Error> {
        // Later than the last one in any case: the time is part of the revision.
        let at = next_moment(now, row.draft_saved_at);
        sqlx::query(
            "UPDATE form_templates SET draft_html = ?, draft_saved_at = IF(? IS NULL, NULL, ?), \
             draft_saved_by = IF(? IS NULL, NULL, ?) WHERE id = ?",
        )
        .bind(html)
        .bind(html)
        .bind(at)
        .bind(html)
        .bind(by)
        .bind(row.id)
        .execute(&mut **tx)
        .await?;
        Ok(())
    }

    /// Keeps what was typed, also while it has mistakes. Returns whether this person started or took over the draft.
    pub async fn save_draft(
        &self,
        form: Option<u64>,
        html: &str,
        seen: Option<&str>,
        by: &str,
        now: DateTime<Utc>,
    ) -> Result<bool, Error> {
        if html.chars().count() > form_html::MAX_LEN {
            return Err(Error::Invalid(
                form_html::check(html, &Values::default()).problems,
            ));
        }
        if let Some(id) = form {
            self.way(id).await?;
        }
        let mut tx = self.store.pool().begin().await?;
        let row = self.locked(&mut tx, form, seen).await?;
        self.write_draft(&mut tx, &row, Some(html), by, now).await?;
        tx.commit().await?;
        Ok(row.draft_html.is_none() || row.draft_saved_by.as_deref() != Some(by))
    }

    pub async fn discard_draft(&self, form: Option<u64>, seen: Option<&str>) -> Result<(), Error> {
        if let Some(id) = form {
            self.way(id).await?;
        }
        let mut tx = self.store.pool().begin().await?;
        let row = self.locked(&mut tx, form, seen).await?;
        if row.draft_html.is_none() {
            return Err(Error::State("Es gibt keinen Entwurf.".into()));
        }
        self.write_draft(&mut tx, &row, None, "", Utc::now())
            .await?;
        tx.commit().await?;
        Ok(())
    }

    /// The draft goes to the websites; a form switches to its own HTML with it. `seen` is the state the person agreed to.
    pub async fn publish(
        &self,
        form: Option<u64>,
        seen: &str,
        by: &str,
        now: DateTime<Utc>,
    ) -> Result<(), Error> {
        let way = match form {
            Some(id) => Some(self.way(id).await?),
            None => None,
        };
        let mut tx = self.store.pool().begin().await?;
        let row = self.locked(&mut tx, form, Some(seen)).await?;
        // Without a draft a form may still go back to the own HTML it had.
        let again = way.is_some() && !row.in_use;
        let html = match (&row.draft_html, &row.html) {
            (Some(draft), _) => draft.clone(),
            (None, Some(html)) if again => html.clone(),
            _ => {
                return Err(Error::State(
                    "Es gibt nichts zu veröffentlichen: Der Entwurf ist unverändert.".into(),
                ));
            }
        };
        let problems = self.check_all(way.as_ref(), &html).await?;
        if !problems.is_empty() {
            return Err(Error::Invalid(problems));
        }
        if row.html.as_deref() != Some(html.as_str()) {
            let previous = match (&row.html, form) {
                (Some(old), _) => {
                    Some((old.as_str(), row.published_at, row.published_by.as_deref()))
                }
                (None, None) => Some((form_html::DEFAULT, None, None)),
                (None, Some(_)) => None,
            };
            if let Some((old, at, who)) = previous {
                keep_version(&mut tx, row.id, old, at, who, now).await?;
            }
        }
        sqlx::query(
            "UPDATE form_templates SET html = ?, published_at = ?, published_by = ?, in_use = TRUE, \
             draft_html = NULL, draft_saved_at = NULL, draft_saved_by = NULL WHERE id = ?",
        )
        .bind(&html)
        .bind(next_moment(now, row.published_at))
        .bind(by)
        .bind(row.id)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(())
    }

    /// An earlier version becomes the draft; the websites keep what they have.
    pub async fn restore(
        &self,
        form: Option<u64>,
        version: u64,
        seen: Option<&str>,
        by: &str,
        now: DateTime<Utc>,
    ) -> Result<(), Error> {
        if let Some(id) = form {
            self.way(id).await?;
        }
        let mut tx = self.store.pool().begin().await?;
        let row = self.locked(&mut tx, form, seen).await?;
        let html: Option<String> = sqlx::query_scalar(
            "SELECT html FROM form_template_versions WHERE id = ? AND template_id = ?",
        )
        .bind(version)
        .bind(row.id)
        .fetch_optional(&mut *tx)
        .await?;
        let html = html.ok_or_else(|| Error::State("Diese Version gibt es nicht mehr.".into()))?;
        self.write_draft(&mut tx, &row, Some(&html), by, now)
            .await?;
        tx.commit().await?;
        Ok(())
    }

    /// The form uses the newsletter's template again; its own HTML stays stored.
    pub async fn use_newsletter_template(&self, form: u64, seen: &str) -> Result<(), Error> {
        self.way(form).await?;
        let mut tx = self.store.pool().begin().await?;
        let row = self.locked(&mut tx, Some(form), Some(seen)).await?;
        if !row.in_use {
            return Err(Error::State(
                "Dieses Formular nutzt schon die Vorlage des Newsletters.".into(),
            ));
        }
        sqlx::query("UPDATE form_templates SET in_use = FALSE WHERE id = ?")
            .bind(row.id)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(())
    }

    // ------------------------------------------------------------------------------------------- look and preview

    pub async fn look(&self) -> Result<Option<Look>, Error> {
        let row: Option<(String, String, String, String)> = sqlx::query_as(
            "SELECT page_url, css, around, missing FROM form_looks WHERE mandant_id = ?",
        )
        .bind(self.store.mandant())
        .fetch_optional(self.store.pool())
        .await?;
        Ok(row.map(|(page_url, css, around, missing)| Look {
            page_url,
            css,
            around: serde_json::from_str(&around).unwrap_or_default(),
            missing: serde_json::from_str(&missing).unwrap_or_default(),
        }))
    }

    /// Reads the styles of a page and keeps them for the preview; an earlier look stays when it does not work.
    pub async fn load_look(
        &self,
        address: &str,
        local: bool,
        now: DateTime<Utc>,
    ) -> Result<Value, Error> {
        let hosts = crate::signup_guard::switches(self.store, self.store.mandant())
            .await?
            .form_hosts;
        let rules = crate::form_look::Rules {
            hosts: &hosts,
            local,
            resolver: None,
        };
        let look = crate::form_look::load(address, &rules)
            .await
            .map_err(Error::Input)?;
        sqlx::query(
            "REPLACE INTO form_looks (mandant_id, page_url, css, around, missing, loaded_at) VALUES (?, ?, ?, ?, ?, ?)",
        )
        .bind(self.store.mandant())
        .bind(&look.page_url)
        .bind(&look.css)
        .bind(json!(look.around).to_string())
        .bind(json!(look.missing).to_string())
        .bind(crate::store::millis(now))
        .execute(self.store.pool())
        .await?;
        Ok(look_state(&look))
    }

    /// The form as readers would see it, from HTML that is not saved. It sends nothing: no script, no target.
    pub async fn preview(
        &self,
        form: Option<u64>,
        html: &str,
        state: PreviewState,
        look: Option<&Look>,
    ) -> Result<Preview, Error> {
        let values = match form {
            Some(id) => values_of(&self.way(id).await?),
            None => sample_values(self.newsletter_privacy().await?),
        };
        let checked = form_html::check(html, &values);
        Ok(Preview {
            document: document(&checked, state, look),
            problems: checked.problems,
        })
    }
}

fn next_moment(now: DateTime<Utc>, last: Option<NaiveDateTime>) -> NaiveDateTime {
    let now = crate::store::millis(now);
    match last {
        Some(l) if l >= now => l + chrono::Duration::milliseconds(1),
        _ => now,
    }
}

async fn keep_version(
    tx: &mut sqlx::Transaction<'_, sqlx::MySql>,
    template: u64,
    html: &str,
    at: Option<NaiveDateTime>,
    by: Option<&str>,
    now: DateTime<Utc>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO form_template_versions (template_id, html, published_at, published_by, replaced_at) \
         VALUES (?, ?, ?, ?, ?)",
    )
    .bind(template)
    .bind(html)
    .bind(at)
    .bind(by)
    .bind(crate::store::millis(now))
    .execute(&mut **tx)
    .await?;
    Ok(())
}

fn look_state(l: &Look) -> Value {
    let host = url::Url::parse(&l.page_url)
        .ok()
        .and_then(|u| u.host_str().map(String::from))
        .unwrap_or_default();
    json!({"page_url": l.page_url, "host": host, "missing": l.missing})
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PreviewState {
    #[default]
    Empty,
    Error,
    Sent,
}

pub struct Preview {
    pub document: String,
    pub problems: Vec<Problem>,
}

/// Marks a stored preview as one of these; only such a document is served to the preview's frame.
pub const PREVIEW_MARKER: &str = "<!doctype html><!--form-preview-->";

/// Layout of the elements around the form is not wanted in the preview (a closed menu would hide it), only what
/// their rules give the form.
const AROUND_STYLE: &str = "display:block!important;visibility:visible!important;opacity:1!important;\
    position:static!important;transform:none!important;overflow:visible!important;width:auto!important;\
    min-width:0!important;max-width:none!important;height:auto!important;min-height:0!important;\
    max-height:none!important;margin:0!important;padding:0!important;float:none!important;animation:none!important";

fn document(checked: &Checked, state: PreviewState, look: Option<&Look>) -> String {
    let parts = shown_in(checked.parts.clone(), state);
    let mut inner = format!(
        "<form class=\"nl-form\" style=\"{}\">{}</form>",
        form_html::FORM_STYLE
            .iter()
            .map(|(k, v)| format!("{k}:{v}"))
            .collect::<Vec<_>>()
            .join(";"),
        form_html::with_check(parts, None)
            .iter()
            .map(Part::html)
            .collect::<String>()
    );
    let tag = |a: Option<&Around>, style: &str| {
        a.map_or(String::new(), |a| {
            let mut t = String::new();
            if !a.class.is_empty() {
                t.push_str(&format!(" class=\"{}\"", html_escape(&a.class)));
            }
            if !a.id.is_empty() {
                t.push_str(&format!(" id=\"{}\"", html_escape(&a.id)));
            }
            if !style.is_empty() {
                t.push_str(&format!(" style=\"{style}\""));
            }
            t
        })
    };
    let around: &[Around] = look.map_or(&[], |l| &l.around);
    let named = |n: &str| around.iter().find(|a| a.name == n);
    for a in around
        .iter()
        .rev()
        .filter(|a| a.name != "html" && a.name != "body")
    {
        inner = format!("<{0}{1}>{inner}</{0}>", a.name, tag(Some(a), AROUND_STYLE));
    }
    // Without the website's styles only what makes the form readable.
    let css = look.map_or(
        "body{font:16px/1.5 system-ui,sans-serif;color:#1b1f24}",
        |l| l.css.as_str(),
    );
    // Pictures and fonts come only from the website itself.
    let source = look
        .and_then(|l| url::Url::parse(&l.page_url).ok())
        .map(|u| u.origin().ascii_serialization())
        .unwrap_or_default();
    format!(
        "{PREVIEW_MARKER}<html lang=\"de\"{html}><head><meta charset=\"utf-8\">\
         <meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none'; style-src 'unsafe-inline'; \
         img-src data: {source}; font-src data: {source}; form-action 'none'; base-uri 'none'\">\
         <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\"><title>Vorschau</title>\
         <style>{css}</style>\
         <style>html,body{{height:auto!important;min-height:0!important;overflow:visible!important;\
         position:static!important;display:block!important;opacity:1!important;visibility:visible!important}}\
         body{{margin:0!important;padding:16px!important}}</style>\
         </head><body{body}>{inner}</body></html>",
        html = tag(named("html"), ""),
        body = tag(named("body"), ""),
    )
}

/// The form in one of its three states, as the script on the website leaves it.
fn shown_in(parts: Vec<Part>, state: PreviewState) -> Vec<Part> {
    let message = match state {
        PreviewState::Empty => return parts,
        PreviewState::Error => ("alert", crate::ways::EMPTY_EMAIL_TEXT),
        PreviewState::Sent => ("status", crate::ways::PENDING_TEXT),
    };
    parts
        .into_iter()
        .map(|p| match p {
            Part::Element {
                name,
                mut attributes,
                style,
                children,
            } => {
                let is = |k: &str, v: &str| {
                    attributes
                        .iter()
                        .any(|(a, b)| a == k && b.split_whitespace().any(|x| x == v))
                };
                if is("class", "nl-status") {
                    attributes.retain(|(k, _)| k != "role");
                    attributes.push(("role".into(), message.0.into()));
                    return Part::Element {
                        name,
                        attributes,
                        style,
                        children: vec![Part::Text(message.1.into())],
                    };
                }
                if state == PreviewState::Error && name == "input" && is("name", "email") {
                    attributes.push(("aria-invalid".into(), "true".into()));
                }
                Part::Element {
                    name,
                    attributes,
                    style,
                    children: shown_in(children, state),
                }
            }
            text => text,
        })
        .collect()
}

// ------------------------------------------------------------------------------------------------ for the websites

/// The published fields of a form for the script on the website. HTML that no longer passes the check (a rule became
/// stricter) is not shown in parts: the next one steps in, at the end the template of the program.
pub async fn published(
    store: &Store,
    public_url: &str,
    way: &Way,
) -> Result<Vec<Part>, StoreError> {
    let parts = fields(store, way).await?;
    let protection = crate::signup_guard::forms_sitekey(store, public_url, store.mandant()).await;
    let mut parts =
        form_html::with_check(parts, crate::ways::check_box(way, protection.as_deref()));
    parts.push(crate::ways::honeypot());
    Ok(parts)
}

/// The published fields without what the system adds.
async fn fields(store: &Store, way: &Way) -> Result<Vec<Part>, StoreError> {
    let own: Vec<(bool, Option<String>)> = sqlx::query_as(
        "SELECT t.form_id IS NOT NULL, t.html FROM form_templates t \
         WHERE (t.form_id = ? AND t.in_use) OR t.mandant_id = ? ORDER BY t.form_id IS NULL",
    )
    .bind(way.id)
    .bind(store.mandant())
    .fetch_all(store.pool())
    .await?;
    let values = values_of(way);
    Ok(own
        .into_iter()
        .filter_map(|(_, html)| html)
        .map(|html| form_html::check(&html, &values))
        .find(|c| c.problems.is_empty())
        .unwrap_or_else(|| form_html::check(form_html::DEFAULT, &values))
        .parts)
}

/// Room the website keeps for the form (`form_html::height`), for its embed code.
pub async fn height(store: &Store, way: &Way) -> Result<(f64, f64), StoreError> {
    Ok(form_html::height(&fields(store, way).await?))
}

/// Remembers that a website asks for this form: from now on changes show there.
pub async fn seen(store: &Store, way: &Way, now: DateTime<Utc>) -> Result<(), StoreError> {
    if way.embed_seen_at.is_none() {
        sqlx::query(
            "UPDATE optin_ways SET embed_seen_at = ? WHERE id = ? AND embed_seen_at IS NULL",
        )
        .bind(crate::store::millis(now))
        .bind(way.id)
        .execute(store.pool())
        .await?;
    }
    Ok(())
}

/// From the independent security review of card 656D40E8.
#[cfg(test)]
mod security_review {
    use super::*;

    /// Class, id and names of the elements of a foreign page stand in our own origin.
    #[test]
    fn elements_of_the_website_cannot_leave_their_attributes() {
        let hostile = "\"><script>alert(1)</script><a x='";
        let look = Look {
            page_url: "https://www.example.test/".into(),
            css: ".a{color:red}".into(),
            around: ["html", "body", "footer"]
                .map(|n| Around {
                    name: n.into(),
                    class: hostile.into(),
                    id: hostile.into(),
                })
                .into(),
            missing: Vec::new(),
        };
        let checked = form_html::check(form_html::DEFAULT, &sample_values(None));
        for state in [PreviewState::Empty, PreviewState::Error, PreviewState::Sent] {
            let d = document(&checked, state, Some(&look));
            assert!(!d.contains("<script") && !d.contains("<a x"), "{d}");
            // The policy stands before the first byte of the website.
            assert!(
                d.find("Content-Security-Policy") < d.find(".a{color:red}"),
                "{d}"
            );
            assert!(
                d.contains("default-src 'none'") && d.contains("form-action 'none'"),
                "{d}"
            );
        }
    }
}
