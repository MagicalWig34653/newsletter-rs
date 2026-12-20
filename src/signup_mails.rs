//! Signup mails (card DD603CB1, concept `docs/konzept/signup-mails.md`): the confirmation and welcome mail of a
//! newsletter and the confirmation mail of a tag. One function builds preview, test mail and the real mail, so what
//! the administration shows is what readers get. Texts are templates with placeholders; the confirmation link, the
//! unsubscribe or "Austragen" link, imprint and privacy policy are fixed parts the program adds or demands.
//!
//! A change is saved as a draft first. Readers get it only after a test mail of exactly that draft and "publish";
//! "back to default" removes the own version. Earlier published versions stay in `signup_mail_versions`.

use crate::abos::Newsletter;
use crate::hilfe::html_escape;
use crate::mailer::Mail;
use crate::mandanten::Mandant;
use crate::store::{Store, StoreError, confirm_ttl};
use chrono::{DateTime, NaiveDateTime, Utc};
use serde::Serialize;

pub mod service;

/// Which mail.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Confirm,
    Welcome,
}

impl Kind {
    pub fn key(self) -> &'static str {
        match self {
            Kind::Confirm => "confirm",
            Kind::Welcome => "welcome",
        }
    }

    pub fn parse(s: &str) -> Option<Kind> {
        match s {
            "confirm" => Some(Kind::Confirm),
            "welcome" => Some(Kind::Welcome),
            _ => None,
        }
    }

    /// Name of the mail for people.
    pub fn label(self) -> &'static str {
        match self {
            Kind::Confirm => "Bestätigungs-Mail",
            Kind::Welcome => "Willkommens-Mail",
        }
    }
}

/// For whom the mail is: a newsletter or a tag. There is no customer level (card 0FA3476B turns customers into
/// newsletters) and no default for all tags.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    Newsletter(u64),
    Tag(u64),
}

impl Scope {
    fn key(self, kind: Kind) -> String {
        match self {
            Scope::Newsletter(id) => format!("newsletter:{id}:{}", kind.key()),
            Scope::Tag(id) => format!("tag:{id}:{}", kind.key()),
        }
    }
}

/// Subject, text and optional HTML of a mail, with placeholders.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Template {
    pub subject: String,
    pub text: String,
    pub html: Option<String>,
}

/// A placeholder: how it is written, its name for people and whether the mail needs it.
#[derive(Debug, Clone, Copy, Serialize)]
pub struct Placeholder {
    pub code: &'static str,
    pub label: &'static str,
    pub required: bool,
}

const CUSTOMER: Placeholder = Placeholder {
    code: "{{customer}}",
    label: "Absender",
    required: false,
};
const NEWSLETTER: Placeholder = Placeholder {
    code: "{{newsletter}}",
    label: "Newsletter",
    required: false,
};
const TAG: Placeholder = Placeholder {
    code: "{{tag}}",
    label: "Tag",
    required: false,
};
const VALID_DAYS: Placeholder = Placeholder {
    code: "{{valid_days}}",
    label: "Gültigkeit",
    required: false,
};
const TOPIC: Placeholder = Placeholder {
    code: "{{topic}}",
    label: "Thema",
    required: false,
};
const CONFIRM_LINK: Placeholder = Placeholder {
    code: "{{confirm_link}}",
    label: "Bestätigungslink",
    required: true,
};

/// The placeholders a mail knows.
pub fn placeholders(scope: Scope, kind: Kind) -> Vec<Placeholder> {
    match (scope, kind) {
        (Scope::Newsletter(_), Kind::Confirm) => {
            vec![CUSTOMER, NEWSLETTER, VALID_DAYS, CONFIRM_LINK]
        }
        (Scope::Newsletter(_), Kind::Welcome) => vec![CUSTOMER, NEWSLETTER, TOPIC],
        (Scope::Tag(_), _) => vec![CUSTOMER, TAG, VALID_DAYS, CONFIRM_LINK],
    }
}

/// The fixed parts in words, for the administration and the assistant.
pub fn fixed_parts(scope: Scope, kind: Kind) -> &'static str {
    match (scope, kind) {
        (Scope::Newsletter(_), Kind::Confirm) => {
            "Bestätigungslink (Platzhalter Pflicht), Impressum und Datenschutz im Fuß"
        }
        (Scope::Newsletter(_), Kind::Welcome) => "Abmeldelink, Impressum und Datenschutz im Fuß",
        (Scope::Tag(_), _) => {
            "Bestätigungslink (Platzhalter Pflicht), Austragen-Link, Impressum und Datenschutz im Fuß"
        }
    }
}

const MAX_SUBJECT: usize = 200;
const MAX_TEXT: usize = 20_000;
const MAX_HTML: usize = 500_000;

/// Checks a template before it is saved: lengths, only known placeholders, required ones present, no line break in
/// the subject. The message says what to do.
pub fn validate(scope: Scope, kind: Kind, t: &Template) -> Result<(), (&'static str, String)> {
    let known = placeholders(scope, kind);
    let allowed = known.iter().map(|p| p.code).collect::<Vec<_>>().join(", ");
    if t.subject.trim().is_empty() {
        return Err(("subject", "Der Betreff fehlt.".into()));
    }
    if t.subject.chars().count() > MAX_SUBJECT {
        return Err((
            "subject",
            format!("Der Betreff darf höchstens {MAX_SUBJECT} Zeichen haben."),
        ));
    }
    if t.subject.contains(['\r', '\n']) {
        return Err(("subject", "Der Betreff muss in eine Zeile passen.".into()));
    }
    if t.subject.contains(CONFIRM_LINK.code) {
        return Err((
            "subject",
            "Der Bestätigungslink gehört in den Text, nicht in den Betreff.".into(),
        ));
    }
    if t.text.trim().is_empty() {
        return Err(("text", "Der Text fehlt.".into()));
    }
    if t.text.chars().count() > MAX_TEXT {
        return Err((
            "text",
            format!("Der Text darf höchstens {MAX_TEXT} Zeichen haben."),
        ));
    }
    if t.html.as_deref().is_some_and(|h| h.len() > MAX_HTML) {
        return Err(("html", "Das HTML ist zu groß (höchstens 500 KB).".into()));
    }
    let fields = [
        ("subject", Some(t.subject.as_str())),
        ("text", Some(t.text.as_str())),
        ("html", t.html.as_deref()),
    ];
    for (field, value) in fields {
        let Some(value) = value else { continue };
        for code in codes(value) {
            if !known.iter().any(|p| p.code == code) {
                return Err((
                    field,
                    format!("Unbekannter Platzhalter {code}. In dieser Mail gibt es: {allowed}."),
                ));
            }
        }
    }
    for p in known.iter().filter(|p| p.required) {
        if !t.text.contains(p.code) {
            return Err((
                "text",
                format!(
                    "Der {} fehlt im Text. Ohne ihn kann niemand bestätigen. Schreiben Sie {} an die Stelle, an der \
                     der Link stehen soll.",
                    p.label, p.code
                ),
            ));
        }
        if let Some(html) = t.html.as_deref()
            && !html.contains(p.code)
        {
            return Err((
                "html",
                format!(
                    "Der {} fehlt im HTML. Ohne ihn kann niemand bestätigen. Fügen Sie {} in einen Link ein, zum \
                     Beispiel <a href=\"{}\">Anmeldung bestätigen</a>.",
                    p.label, p.code, p.code
                ),
            ));
        }
    }
    Ok(())
}

/// All `{{…}}` in a text.
fn codes(s: &str) -> Vec<String> {
    let mut out = vec![];
    let mut rest = s;
    while let Some(start) = rest.find("{{") {
        let after = &rest[start..];
        match after.find("}}") {
            Some(end) => {
                out.push(after[..end + 2].to_string());
                rest = &after[end + 2..];
            }
            None => {
                out.push(after.chars().take(20).collect());
                break;
            }
        }
    }
    out
}

/// The program's default: the wording readers got before the mails were editable.
pub fn default_template(scope: Scope, kind: Kind, several: bool, has_topic: bool) -> Template {
    match (scope, kind) {
        (Scope::Newsletter(_), Kind::Confirm) => {
            let (subject, interest) = if several {
                (
                    "Bitte bestätigen Sie Ihre Anmeldung: {{newsletter}}",
                    "an „{{newsletter}}“ von {{customer}}",
                )
            } else {
                (
                    "Bitte bestätigen Sie Ihre Newsletter-Anmeldung",
                    "am Newsletter von {{customer}}",
                )
            };
            Template {
                subject: subject.into(),
                text: format!(
                    "Guten Tag,\n\n\
                     vielen Dank für Ihr Interesse {interest}.\n\n\
                     Bitte bestätigen Sie Ihre Anmeldung über diesen Link:\n\
                     {{{{confirm_link}}}}\n\n\
                     Der Link ist {{{{valid_days}}}} gültig. Wenn Sie sich nicht angemeldet haben, können Sie diese \
                     E-Mail einfach ignorieren. Sie erhalten dann keine weiteren Nachrichten von uns.\n\n\
                     Freundliche Grüße\n\
                     Ihr Team von {{{{customer}}}}"
                ),
                html: None,
            }
        }
        (Scope::Newsletter(_), Kind::Welcome) => {
            let (subject, what) = if several {
                ("Willkommen: {{newsletter}}", "den Newsletter „{{newsletter}}“")
            } else {
                ("Willkommen beim Newsletter von {{customer}}", "unseren Newsletter")
            };
            let topic = if has_topic { " mit {{topic}}" } else { "" };
            Template {
                subject: subject.into(),
                text: format!(
                    "Guten Tag,\n\n\
                     Ihre Anmeldung ist bestätigt. Ab jetzt erhalten Sie {what}{topic}.\n\n\
                     Freundliche Grüße\n\
                     Ihr Team von {{{{customer}}}}"
                ),
                html: None,
            }
        }
        (Scope::Tag(_), _) => Template {
            subject: "Bitte bestätigen: {{tag}}".into(),
            text: "Bitte bestätigen Sie Ihren Eintrag „{{tag}}“. Wenn Sie das nicht waren, müssen Sie nichts tun.\n\n\
                   Bestätigen:\n{{confirm_link}}"
                .into(),
            html: None,
        },
    }
}

/// The fixed footer: why the mail comes, the unsubscribe or "Austragen" link where there is one, imprint and
/// privacy policy of the customer.
#[derive(Debug, Clone, Default)]
pub struct Footer {
    pub reason: String,
    pub link: Option<(String, String)>,
    pub imprint: Option<String>,
    pub privacy: Option<String>,
    pub headers: Vec<(String, String)>,
}

impl Footer {
    /// Imprint and privacy policy of the customer.
    pub fn for_customer(customer: &Mandant) -> Footer {
        let legal = crate::mailer::Legal::of(customer);
        Footer {
            imprint: legal.imprint,
            privacy: legal.privacy,
            ..Footer::default()
        }
    }

    fn text(&self) -> String {
        let mut lines = vec![self.reason.clone()];
        if let Some((label, url)) = &self.link {
            lines.push(format!("{label}: {url}"));
        }
        if let Some(u) = &self.imprint {
            lines.push(format!("Impressum: {u}"));
        }
        if let Some(u) = &self.privacy {
            lines.push(format!("Datenschutz: {u}"));
        }
        format!("\n\n-- \n{}\n", lines.join("\n"))
    }

    fn html(&self) -> String {
        let mut links = vec![];
        if let Some((label, url)) = &self.link {
            links.push((label.as_str(), url.as_str()));
        }
        if let Some(u) = &self.imprint {
            links.push(("Impressum", u));
        }
        if let Some(u) = &self.privacy {
            links.push(("Datenschutz", u));
        }
        let links = links
            .iter()
            .map(|(l, u)| format!("<a href=\"{}\">{}</a>", html_escape(u), html_escape(l)))
            .collect::<Vec<_>>()
            .join(" · ");
        format!(
            "<hr style=\"border:none;border-top:1px solid #cccccc;margin:32px 0 16px\">\
             <p style=\"font-size:13px;color:#666666\">{} {links}</p>",
            html_escape(&self.reason)
        )
    }
}

/// Values for the placeholders.
#[derive(Debug, Clone, Default)]
pub struct Values {
    pub customer: String,
    pub newsletter: String,
    pub tag: String,
    pub topic: String,
    pub confirm_link: String,
}

fn valid_days() -> String {
    match confirm_ttl().num_days() {
        1 => "1 Tag".into(),
        n => format!("{n} Tage"),
    }
}

fn fill(s: &str, v: &Values, escape: bool) -> String {
    let e = |x: &str| {
        if escape {
            html_escape(x)
        } else {
            x.to_string()
        }
    };
    s.replace(CUSTOMER.code, &e(&v.customer))
        .replace(NEWSLETTER.code, &e(&v.newsletter))
        .replace(TAG.code, &e(&v.tag))
        .replace(TOPIC.code, &e(&v.topic))
        .replace(VALID_DAYS.code, &e(&valid_days()))
        .replace(CONFIRM_LINK.code, &e(&v.confirm_link))
}

/// The mail as it goes out: placeholders filled, the fixed footer under text and HTML.
pub fn render(t: &Template, v: &Values, footer: &Footer, to: &str) -> Mail {
    let body = format!("{}{}", fill(&t.text, v, false).trim_end(), footer.text());
    let html = t.html.as_deref().map(|h| {
        let h = fill(h, v, true);
        let foot = footer.html();
        match h.to_ascii_lowercase().rfind("</body>") {
            Some(i) => format!("{}{foot}{}", &h[..i], &h[i..]),
            None => format!("{h}{foot}"),
        }
    });
    Mail {
        to: to.to_string(),
        subject: fill(&t.subject, v, false),
        body,
        headers: footer.headers.clone(),
        html,
    }
}

/// Name of a newsletter in a mail: with only one, the internal default name „Newsletter 1“ never shows.
pub fn newsletter_name(n: &Newsletter) -> String {
    match n.liste() {
        Some(name) => name.to_string(),
        None if n.name == "Newsletter 1" => "Newsletter".into(),
        None => n.name.clone(),
    }
}

/// One stored row.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct Row {
    pub id: u64,
    pub enabled: bool,
    pub subject: Option<String>,
    pub body_text: Option<String>,
    pub body_html: Option<String>,
    pub published_at: Option<NaiveDateTime>,
    pub published_by: Option<String>,
    pub draft_subject: Option<String>,
    pub draft_text: Option<String>,
    pub draft_html: Option<String>,
    pub draft_saved_at: Option<NaiveDateTime>,
    pub draft_saved_by: Option<String>,
    pub draft_tested_at: Option<NaiveDateTime>,
}

impl Row {
    /// The published own version, if there is one.
    pub fn live(&self) -> Option<Template> {
        Some(Template {
            subject: self.subject.clone()?,
            text: self.body_text.clone()?,
            html: self.body_html.clone(),
        })
    }

    /// The unpublished change, if there is one.
    pub fn draft(&self) -> Option<Template> {
        Some(Template {
            subject: self.draft_subject.clone()?,
            text: self.draft_text.clone()?,
            html: self.draft_html.clone(),
        })
    }

    /// Has the current draft had its test mail?
    pub fn draft_tested(&self) -> bool {
        match (self.draft_saved_at, self.draft_tested_at) {
            (Some(saved), Some(tested)) => tested >= saved,
            _ => false,
        }
    }
}

const COLUMNS: &str = "id, enabled, subject, body_text, body_html, published_at, published_by, draft_subject, \
                       draft_text, draft_html, draft_saved_at, draft_saved_by, draft_tested_at";

fn ms(t: DateTime<Utc>) -> NaiveDateTime {
    crate::store::millis(t)
}

impl Store {
    /// The stored row of a mail of this customer.
    pub async fn signup_mail(&self, scope: Scope, kind: Kind) -> Result<Option<Row>, StoreError> {
        let q =
            format!("SELECT {COLUMNS} FROM signup_mails WHERE scope_key = ? AND mandant_id = ?");
        Ok(sqlx::query_as(sqlx::AssertSqlSafe(q))
            .bind(scope.key(kind))
            .bind(self.mandant())
            .fetch_optional(self.pool())
            .await?)
    }

    /// Creates the row if it does not exist yet (without own texts: the default applies).
    async fn signup_mail_row(&self, scope: Scope, kind: Kind) -> Result<(), StoreError> {
        let (newsletter, tag) = match scope {
            Scope::Newsletter(id) => (Some(id), None),
            Scope::Tag(id) => (None, Some(id)),
        };
        sqlx::query(
            "INSERT IGNORE INTO signup_mails (mandant_id, scope_key, newsletter_id, tag_id, kind) \
             VALUES (?, ?, ?, ?, ?)",
        )
        .bind(self.mandant())
        .bind(scope.key(kind))
        .bind(newsletter)
        .bind(tag)
        .bind(kind.key())
        .execute(self.pool())
        .await?;
        Ok(())
    }

    /// Saves a change as draft; readers keep the published version until "publish".
    pub async fn signup_mail_save(
        &self,
        scope: Scope,
        kind: Kind,
        t: &Template,
        by: &str,
        now: DateTime<Utc>,
    ) -> Result<(), StoreError> {
        self.signup_mail_row(scope, kind).await?;
        sqlx::query(
            "UPDATE signup_mails SET draft_subject = ?, draft_text = ?, draft_html = ?, draft_saved_at = ?, \
             draft_saved_by = ?, draft_tested_at = NULL WHERE scope_key = ? AND mandant_id = ?",
        )
        .bind(&t.subject)
        .bind(&t.text)
        .bind(&t.html)
        .bind(ms(now))
        .bind(by)
        .bind(scope.key(kind))
        .bind(self.mandant())
        .execute(self.pool())
        .await?;
        Ok(())
    }

    /// Notes that the current draft had its test mail.
    pub async fn signup_mail_tested(
        &self,
        scope: Scope,
        kind: Kind,
        now: DateTime<Utc>,
    ) -> Result<(), StoreError> {
        sqlx::query(
            "UPDATE signup_mails SET draft_tested_at = ? WHERE scope_key = ? AND mandant_id = ? \
             AND draft_saved_at IS NOT NULL",
        )
        .bind(ms(now))
        .bind(scope.key(kind))
        .bind(self.mandant())
        .execute(self.pool())
        .await?;
        Ok(())
    }

    /// Makes the tested draft the mail readers get; the previous own version goes to the versions.
    pub async fn signup_mail_publish(
        &self,
        scope: Scope,
        kind: Kind,
        by: &str,
        now: DateTime<Utc>,
    ) -> Result<(), StoreError> {
        let row = self.signup_mail(scope, kind).await?;
        let Some(row) = row.filter(|r| r.draft().is_some()) else {
            return Err(StoreError::State(
                "Es gibt keine Änderung zum Übernehmen.".into(),
            ));
        };
        if !row.draft_tested() {
            return Err(StoreError::State(
                "Erst eine Test-Mail mit diesem Stand schicken, dann übernehmen.".into(),
            ));
        }
        let mut tx = self.pool().begin().await?;
        keep_version(&mut tx, &row, now).await?;
        sqlx::query(
            "UPDATE signup_mails SET subject = draft_subject, body_text = draft_text, body_html = draft_html, \
             published_at = ?, published_by = ?, draft_subject = NULL, draft_text = NULL, draft_html = NULL, \
             draft_saved_at = NULL, draft_saved_by = NULL, draft_tested_at = NULL WHERE id = ?",
        )
        .bind(ms(now))
        .bind(by)
        .bind(row.id)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(())
    }

    /// Back to the program's default: own version and draft go, the own version stays among the versions.
    pub async fn signup_mail_reset(
        &self,
        scope: Scope,
        kind: Kind,
        now: DateTime<Utc>,
    ) -> Result<(), StoreError> {
        let Some(row) = self.signup_mail(scope, kind).await? else {
            return Ok(());
        };
        let mut tx = self.pool().begin().await?;
        keep_version(&mut tx, &row, now).await?;
        sqlx::query(
            "UPDATE signup_mails SET subject = NULL, body_text = NULL, body_html = NULL, published_at = NULL, \
             published_by = NULL, draft_subject = NULL, draft_text = NULL, draft_html = NULL, \
             draft_saved_at = NULL, draft_saved_by = NULL, draft_tested_at = NULL WHERE id = ?",
        )
        .bind(row.id)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(())
    }

    /// Switches the welcome mail of a newsletter on or off; applies at once.
    pub async fn signup_mail_enable(&self, newsletter: u64, on: bool) -> Result<(), StoreError> {
        let scope = Scope::Newsletter(newsletter);
        self.signup_mail_row(scope, Kind::Welcome).await?;
        sqlx::query("UPDATE signup_mails SET enabled = ? WHERE scope_key = ? AND mandant_id = ?")
            .bind(on)
            .bind(scope.key(Kind::Welcome))
            .bind(self.mandant())
            .execute(self.pool())
            .await?;
        Ok(())
    }

    /// The mail readers get now: the own published version, otherwise the default; `None` if switched off.
    pub async fn signup_mail_live(
        &self,
        scope: Scope,
        kind: Kind,
        default: impl FnOnce() -> Template,
    ) -> Option<Template> {
        match self.signup_mail(scope, kind).await {
            Ok(Some(row)) if !row.enabled => None,
            Ok(Some(row)) => Some(row.live().unwrap_or_else(default)),
            Ok(None) => Some(default()),
            // The reader is waiting for the mail: rather the default than none.
            Err(e) => {
                tracing::error!("Anmelde-Mail lesen: {e}");
                Some(default())
            }
        }
    }
}

/// Keeps the published own version (if any) before it is replaced; at most 30 per mail.
async fn keep_version(
    tx: &mut sqlx::Transaction<'_, sqlx::MySql>,
    row: &Row,
    now: DateTime<Utc>,
) -> Result<(), StoreError> {
    let Some(live) = row.live() else {
        return Ok(());
    };
    sqlx::query(
        "INSERT INTO signup_mail_versions (signup_mail_id, subject, body_text, body_html, published_at, \
         published_by, replaced_at) VALUES (?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(row.id)
    .bind(&live.subject)
    .bind(&live.text)
    .bind(&live.html)
    .bind(row.published_at)
    .bind(&row.published_by)
    .bind(ms(now))
    .execute(&mut **tx)
    .await?;
    sqlx::query(
        "DELETE FROM signup_mail_versions WHERE signup_mail_id = ? AND id NOT IN (SELECT id FROM (SELECT id FROM \
         signup_mail_versions WHERE signup_mail_id = ? ORDER BY replaced_at DESC, id DESC LIMIT 30) AS keep)",
    )
    .bind(row.id)
    .bind(row.id)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

// ------------------------------------------------------------------------------------------------- mails to send

/// The confirmation mail of a newsletter subscription.
pub async fn newsletter_confirm(
    store: &Store,
    customer: &Mandant,
    n: &Newsletter,
    sender: &str,
    to: &str,
    link: &str,
) -> Mail {
    let scope = Scope::Newsletter(n.id);
    let several = n.liste().is_some();
    let t = store
        .signup_mail_live(scope, Kind::Confirm, || {
            default_template(scope, Kind::Confirm, several, false)
        })
        .await
        .unwrap_or_else(|| default_template(scope, Kind::Confirm, several, false));
    let values = Values {
        customer: sender.into(),
        newsletter: newsletter_name(n),
        confirm_link: link.into(),
        ..Values::default()
    };
    render(&t, &values, &confirm_footer(customer, sender, None), to)
}

fn confirm_footer(customer: &Mandant, sender: &str, tag: Option<&str>) -> Footer {
    Footer {
        reason: match tag {
            Some(tag) => format!(
                "Sie erhalten diese E-Mail, weil diese Adresse bei {sender} für „{tag}“ eingetragen wurde."
            ),
            None => format!(
                "Sie erhalten diese E-Mail, weil diese Adresse für den Newsletter von {sender} eingetragen wurde."
            ),
        },
        ..Footer::for_customer(customer)
    }
}

/// The welcome mail after a confirmation; `None` when it is switched off for this newsletter.
pub async fn newsletter_welcome(
    store: &Store,
    customer: &Mandant,
    n: &Newsletter,
    sender: &str,
    topic: &str,
    contact: &crate::store::Contact,
    public_url: &str,
) -> Option<Mail> {
    let scope = Scope::Newsletter(n.id);
    let several = n.liste().is_some();
    let has_topic = !topic.trim().is_empty();
    let t = store
        .signup_mail_live(scope, Kind::Welcome, || {
            default_template(scope, Kind::Welcome, several, has_topic)
        })
        .await?;
    let (link, headers) = crate::links::unsubscribe(
        public_url,
        contact.unsubscribe_token.as_deref().unwrap_or_default(),
    );
    let values = Values {
        customer: sender.into(),
        newsletter: newsletter_name(n),
        topic: topic.into(),
        ..Values::default()
    };
    Some(render(
        &t,
        &values,
        &welcome_footer(customer, sender, n.liste(), link, headers),
        &contact.email,
    ))
}

fn welcome_footer(
    customer: &Mandant,
    sender: &str,
    list: Option<&str>,
    link: String,
    headers: Vec<(String, String)>,
) -> Footer {
    Footer {
        reason: match list {
            Some(name) => {
                format!(
                    "Sie erhalten diese E-Mail, weil Sie „{name}“ von {sender} abonniert haben."
                )
            }
            None => format!(
                "Sie erhalten diese E-Mail, weil Sie den Newsletter von {sender} abonniert haben."
            ),
        },
        link: Some((crate::mailer::abmelde_text(list), link)),
        headers,
        ..Footer::for_customer(customer)
    }
}

/// The confirmation mail of an entry for a tag; `links` are (confirm, "Austragen").
pub async fn tag_confirm(
    store: &Store,
    customer: &Mandant,
    tag: &crate::tags::Tag,
    sender: &str,
    to: &str,
    links: (String, String),
) -> Mail {
    let scope = Scope::Tag(tag.id);
    let t = store
        .signup_mail_live(scope, Kind::Confirm, || {
            default_template(scope, Kind::Confirm, false, false)
        })
        .await
        .unwrap_or_else(|| default_template(scope, Kind::Confirm, false, false));
    let (confirm, leave) = links;
    let values = Values {
        customer: sender.into(),
        tag: tag.name.clone(),
        confirm_link: confirm,
        ..Values::default()
    };
    let footer = Footer {
        link: Some(("Austragen".into(), leave)),
        ..confirm_footer(customer, sender, Some(&tag.name))
    };
    render(&t, &values, &footer, to)
}

// ------------------------------------------------------------------------------------------------- administration

/// Answer to an old client that still sends mail texts with a tag.
pub const MOVED: &str = "Die Bestätigungs-Mail eines Tags ändern Sie jetzt unter „Anmelde-Mails“: dort mit Test-Mail \
                         und Übernehmen.";

/// Where all links of a test mail lead.
pub const TEST_PAGE: &str = "/test-mail";

/// The page behind the links of a test mail: nothing happened, nobody was signed up.
pub async fn test_page() -> axum::response::Html<&'static str> {
    axum::response::Html(
        "<!doctype html><html lang=\"de\"><head><meta charset=\"utf-8\">\
         <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\
         <meta name=\"robots\" content=\"noindex\"><title>Test-Mail</title><style>\
         :root{color-scheme:light dark;font-family:system-ui,-apple-system,\"Segoe UI\",sans-serif}\
         body{margin:0;padding:3rem 1rem;background:#f6f7f9;color:#1d2329}\
         main{max-width:32rem;margin:0 auto;padding:1.5rem;border-radius:12px;background:#fff;\
         box-shadow:0 1px 3px rgb(0 0 0/.12)}h1{font-size:1.4rem;margin:0 0 .75rem}p{line-height:1.5;margin:.5rem 0}\
         @media (prefers-color-scheme:dark){body{background:#15181c;color:#e6e8eb}main{background:#1f2328}}\
         </style></head><body><main><h1>Das war eine Test-Mail</h1>\
         <p>Dieser Link funktioniert nur in der echten Mail. Hier ist nichts passiert: niemand wurde angemeldet, \
         bestätigt oder abgemeldet.</p><p>Sie können dieses Fenster schließen.</p></main></body></html>",
    )
}

/// Values and footer for the preview and the test mail: real names, links to the page "Das war eine Test-Mail".
/// With `tag` it is the tag's confirmation mail, otherwise the newsletter's mail of `kind`.
pub fn sample(
    customer: &Mandant,
    kind: Kind,
    sender: &str,
    newsletter: Option<&Newsletter>,
    tag: Option<&str>,
    topic: &str,
    public_url: &str,
) -> (Values, Footer) {
    let test = format!("{}{TEST_PAGE}?token=test", public_url.trim_end_matches('/'));
    let values = Values {
        customer: sender.into(),
        newsletter: newsletter.map(newsletter_name).unwrap_or_default(),
        tag: tag.unwrap_or_default().into(),
        topic: topic.into(),
        confirm_link: test.clone(),
    };
    let footer = match (tag, kind) {
        (None, Kind::Confirm) => confirm_footer(customer, sender, None),
        (None, Kind::Welcome) => welcome_footer(
            customer,
            sender,
            newsletter.and_then(Newsletter::liste),
            test,
            vec![],
        ),
        (Some(_), _) => Footer {
            link: Some(("Austragen".into(), test)),
            ..confirm_footer(customer, sender, tag)
        },
    };
    (values, footer)
}

#[cfg(test)]
mod tests {
    use super::*;

    const N: Scope = Scope::Newsletter(1);

    fn values() -> Values {
        Values {
            customer: "Beispielpraxis".into(),
            newsletter: "Patienteninfo".into(),
            tag: "Shop".into(),
            topic: "Neuigkeiten".into(),
            confirm_link: "https://n.example.test/bestaetigen?t=abc".into(),
        }
    }

    #[test]
    fn defaults_are_valid_and_keep_the_old_wording() {
        for (scope, kind) in [
            (N, Kind::Confirm),
            (N, Kind::Welcome),
            (Scope::Tag(2), Kind::Confirm),
        ] {
            for several in [false, true] {
                let t = default_template(scope, kind, several, true);
                validate(scope, kind, &t).unwrap_or_else(|e| panic!("{scope:?} {kind:?}: {e:?}"));
            }
        }
        let m = render(
            &default_template(N, Kind::Confirm, false, false),
            &values(),
            &Footer::default(),
            "a@example.test",
        );
        assert_eq!(m.subject, "Bitte bestätigen Sie Ihre Newsletter-Anmeldung");
        assert!(
            m.body
                .contains("Interesse am Newsletter von Beispielpraxis."),
            "{}",
            m.body
        );
        assert!(m.body.contains("Der Link ist 7 Tage gültig."), "{}", m.body);
        assert!(
            m.body.contains("https://n.example.test/bestaetigen?t=abc"),
            "{}",
            m.body
        );
    }

    #[test]
    fn required_link_and_unknown_placeholders_are_refused() {
        let t = |text: &str, html: Option<&str>| Template {
            subject: "Bitte bestätigen".into(),
            text: text.into(),
            html: html.map(str::to_string),
        };
        let (field, msg) = validate(N, Kind::Confirm, &t("Hallo", None)).unwrap_err();
        assert_eq!(field, "text");
        assert!(msg.contains("{{confirm_link}}"), "{msg}");
        let (field, msg) = validate(
            N,
            Kind::Confirm,
            &t("Link: {{confirm_link}}", Some("<p>ohne</p>")),
        )
        .unwrap_err();
        assert_eq!(field, "html");
        assert!(msg.contains("<a href=\"{{confirm_link}}\">"), "{msg}");
        let (_, msg) =
            validate(N, Kind::Confirm, &t("{{name}} {{confirm_link}}", None)).unwrap_err();
        assert!(msg.contains("Unbekannter Platzhalter {{name}}"), "{msg}");
        // The welcome mail has no confirmation link, and the topic only exists there.
        assert!(validate(N, Kind::Welcome, &t("Hallo {{topic}}", None)).is_ok());
        assert!(validate(N, Kind::Welcome, &t("{{confirm_link}}", None)).is_err());
        assert!(validate(N, Kind::Confirm, &t("{{topic}} {{confirm_link}}", None)).is_err());
    }

    #[test]
    fn footer_is_always_added_and_html_values_are_escaped() {
        let footer = Footer {
            reason: "Darum.".into(),
            link: Some(("Austragen".into(), "https://n.example.test/raus".into())),
            imprint: Some("https://praxis.example.test/impressum".into()),
            privacy: None,
            headers: vec![],
        };
        let t = Template {
            subject: "Hallo {{customer}}".into(),
            text: "Text".into(),
            html: Some("<html><body><p>{{customer}}</p></body></html>".into()),
        };
        let v = Values {
            customer: "A & B".into(),
            ..values()
        };
        let m = render(&t, &v, &footer, "a@example.test");
        assert_eq!(m.subject, "Hallo A & B");
        assert!(m.body.ends_with("-- \nDarum.\nAustragen: https://n.example.test/raus\nImpressum: https://praxis.example.test/impressum\n"), "{}", m.body);
        let html = m.html.unwrap();
        assert!(html.contains("<p>A &amp; B</p>"), "{html}");
        assert!(html.contains("Impressum</a></p></body></html>"), "{html}");
    }
}
