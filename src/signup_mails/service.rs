//! What the administration and the assistant do with signup mails: list, read, save, test, publish, reset and
//! switch the welcome mail. Both call these functions, so the page and the MCP tools behave the same.

use super::*;
use crate::abos::Newsletter;
use crate::mailer::Mailer;
use serde_json::{Value, json};

/// Why an action did not happen.
#[derive(Debug)]
pub enum Error {
    /// No such mail for this customer, or not one the person may change.
    NotFound,
    /// A field does not fit: field name and sentence for people.
    Field(&'static str, String),
    /// The order of steps does not fit (publish before the test mail, nothing to publish).
    State(String),
    /// Someone else changed the mail since the editor loaded it: sentence for people.
    Conflict(String),
    /// No mail server to send the test mail.
    NoMailServer,
    Send(String),
    Store(StoreError),
}

impl From<StoreError> for Error {
    fn from(e: StoreError) -> Self {
        match e {
            StoreError::NotFound => Error::NotFound,
            StoreError::State(t) => Error::State(t),
            e => Error::Store(e),
        }
    }
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::NotFound => write!(f, "Diese Mail gibt es nicht."),
            Error::Field(_, t) | Error::State(t) | Error::Conflict(t) | Error::Send(t) => {
                write!(f, "{t}")
            }
            Error::NoMailServer => write!(f, "{}", crate::versand::KEIN_MAILSERVER),
            Error::Store(e) => write!(f, "{e}"),
        }
    }
}

/// Who acts, for whom, and which newsletters the person may change.
pub struct Ctx<'a> {
    pub store: &'a Store,
    pub public_url: &'a str,
    /// Newsletter IDs within the person's right.
    pub newsletters: &'a [u64],
}

/// Key of a mail in addresses and tools: `newsletter-<id>-<kind>`.
pub fn key(newsletter: u64, kind: Kind) -> String {
    format!("newsletter-{newsletter}-{}", kind.key())
}

pub fn parse_key(s: &str) -> Option<(u64, Kind)> {
    let rest = s.strip_prefix("newsletter-")?;
    let (id, kind) = rest.split_once('-')?;
    Some((id.parse().ok()?, Kind::parse(kind)?))
}

/// A mail with everything needed to show and render it.
struct Target {
    kind: Kind,
    customer: Mandant,
    newsletter: Newsletter,
    sender: String,
    topic: String,
    row: Option<Row>,
    /// Off: the newsletter's switch "Bestätigungs-Mail" is off, so neither mail goes out.
    sent: bool,
    versions: Vec<Version>,
}

impl Target {
    fn default(&self) -> Template {
        default_template(
            self.kind,
            self.newsletter.liste().is_some(),
            !self.topic.trim().is_empty(),
        )
    }

    fn current(&self) -> Template {
        self.row
            .as_ref()
            .and_then(Row::live)
            .unwrap_or_else(|| self.default())
    }

    fn draft(&self) -> Option<Template> {
        self.row.as_ref().and_then(Row::draft)
    }

    fn state(&self) -> &'static str {
        match &self.row {
            Some(r) if r.draft().is_some() => "draft",
            Some(r) if r.live().is_some() => "own",
            _ => "default",
        }
    }

    fn enabled(&self) -> bool {
        self.row.as_ref().is_none_or(|r| r.enabled)
    }

    /// The draft (or the current mail) filled with sample values, as the test mail shows it.
    fn sample_mail(&self, public_url: &str, to: &str) -> Mail {
        self.sample_of(
            &self.draft().unwrap_or_else(|| self.current()),
            public_url,
            to,
        )
    }

    fn sample_of(&self, t: &Template, public_url: &str, to: &str) -> Mail {
        let (values, footer) = sample(
            &self.customer,
            self.kind,
            &self.sender,
            &self.newsletter,
            &self.topic,
            // The page "Das war eine Test-Mail" lives on the system address only, for every customer.
            public_url,
        );
        render(t, &values, &footer, to)
    }

    /// `subject` is what readers see now (placeholders filled in).
    fn summary(&self, public_url: &str) -> Value {
        json!({
            "key": key(self.newsletter.id, self.kind),
            "scope": "newsletter",
            "newsletter_id": self.newsletter.id,
            "kind": self.kind,
            "label": self.kind.label(),
            "name": newsletter_name(&self.newsletter),
            "state": self.state(),
            "enabled": self.enabled(),
            "sent": self.sent,
            "subject": self.sample_of(&self.current(), public_url, "").subject,
        })
    }

    fn detail(&self, public_url: &str) -> Value {
        let mut v = self.summary(public_url);
        let preview = self.sample_mail(public_url, "");
        let row = self.row.as_ref();
        v["current"] = json!(self.current());
        v["draft"] = json!(self.draft());
        v["draft_tested"] = json!(row.is_some_and(Row::draft_tested));
        v["default"] = json!(self.default());
        v["placeholders"] = json!(placeholders(self.kind));
        v["fixed_parts"] = json!(fixed_parts(self.kind));
        v["published_at"] = json!(row.and_then(|r| r.published_at));
        v["published_by"] = json!(row.and_then(|r| r.published_by.clone()));
        v["preview"] =
            json!({"subject": preview.subject, "text": preview.body, "html": preview.html});
        v["revision"] = json!(row.map(Row::revision).unwrap_or_default());
        v["versions"] = json!(self.versions);
        let legal = crate::mailer::Legal::of(&self.customer);
        let mut missing = vec![];
        if legal.imprint.is_none() {
            missing.push("Impressum");
        }
        if legal.privacy.is_none() {
            missing.push("Datenschutzerklärung");
        }
        v["missing_legal"] = json!(missing);
        v
    }
}

async fn target(ctx: &Ctx<'_>, newsletter: u64, kind: Kind) -> Result<Target, Error> {
    if !ctx.newsletters.contains(&newsletter) {
        return Err(Error::NotFound);
    }
    let newsletter = ctx
        .store
        .newsletter_liste()
        .await?
        .into_iter()
        .find(|n| n.id == newsletter)
        .ok_or(Error::NotFound)?;
    let customer = ctx.store.kunde().await?;
    let sender = match ctx.store.mailserver_standard(ctx.store.mandant()).await? {
        Some(ms) => newsletter.absender(&ms).absender_name,
        None => customer.name.clone(),
    };
    let topic = newsletter.texte(&customer).topic;
    let row = ctx.store.signup_mail(newsletter.id, kind).await?;
    let sent = ctx.store.signup_mails_sent(newsletter.id).await?;
    let versions = ctx.store.signup_mail_versions(newsletter.id, kind).await?;
    Ok(Target {
        kind,
        customer,
        newsletter,
        sender,
        topic,
        row,
        sent,
        versions,
    })
}

/// Confirmation and welcome mail of each newsletter the person may change.
pub async fn list(ctx: &Ctx<'_>) -> Result<Vec<Value>, Error> {
    let mut out = Vec::new();
    for n in ctx.store.newsletter_liste().await? {
        if !ctx.newsletters.contains(&n.id) {
            continue;
        }
        for kind in [Kind::Confirm, Kind::Welcome] {
            out.push(target(ctx, n.id, kind).await?.summary(ctx.public_url));
        }
    }
    Ok(out)
}

/// One mail with current version, draft, default, placeholders, fixed parts and preview.
pub async fn read(ctx: &Ctx<'_>, newsletter: u64, kind: Kind) -> Result<Value, Error> {
    Ok(target(ctx, newsletter, kind).await?.detail(ctx.public_url))
}

/// Unsaved text with sample values and the fixed footer, for the preview while typing; saves nothing. Also returns
/// the sender as "Name <address>" when a mail server is set up.
pub async fn preview(
    ctx: &Ctx<'_>,
    newsletter: u64,
    kind: Kind,
    t: Template,
) -> Result<(Mail, Option<String>), Error> {
    let target = target(ctx, newsletter, kind).await?;
    let sender = ctx
        .store
        .mailserver_standard(ctx.store.mandant())
        .await?
        .map(|ms| {
            let ms = target.newsletter.absender(&ms);
            format!("{} <{}>", ms.absender_name, ms.absender_adresse)
        });
    let t = Template {
        html: t.html.filter(|h| !h.trim().is_empty()),
        ..t
    };
    Ok((target.sample_of(&t, ctx.public_url, ""), sender))
}

/// Saves a change as draft after checking the fixed parts. With `revision` (what the editor loaded) a newer
/// change by someone else is refused instead of overwritten; without it the change is saved anyway ("keep mine").
pub async fn save(
    ctx: &Ctx<'_>,
    newsletter: u64,
    kind: Kind,
    t: Template,
    revision: Option<&str>,
    by: &str,
    now: DateTime<Utc>,
) -> Result<Value, Error> {
    let target = target(ctx, newsletter, kind).await?;
    if let (Some(seen), Some(row)) = (revision, &target.row)
        && seen != row.revision()
    {
        let who = row
            .draft_saved_by
            .as_deref()
            .or(row.published_by.as_deref())
            .map(|w| format!(" ({w})"))
            .unwrap_or_default();
        return Err(Error::Conflict(format!(
            "Diese Mail wurde inzwischen geändert{who}. Laden Sie sie neu, um die neue Fassung zu sehen, oder \
             behalten Sie Ihre Fassung; dann ersetzt sie die andere Änderung."
        )));
    }
    let t = Template {
        html: t.html.filter(|h| !h.trim().is_empty()),
        ..t
    };
    validate(kind, &t).map_err(|(f, m)| Error::Field(f, m))?;
    ctx.store
        .signup_mail_save(newsletter, kind, &t, by, now)
        .await?;
    read(ctx, newsletter, kind).await
}

/// Sends the draft (or the current mail) with sample values to `to`, subject "[Test] …"; links lead to the page
/// "Das war eine Test-Mail". Only a test of the draft allows publishing it. Returns the detail and the subject.
pub async fn test(
    ctx: &Ctx<'_>,
    mailer: &dyn Mailer,
    newsletter: u64,
    kind: Kind,
    to: &str,
    now: DateTime<Utc>,
) -> Result<(Value, String), Error> {
    let t = target(ctx, newsletter, kind).await?;
    let Some(ms) = ctx.store.mailserver_standard(ctx.store.mandant()).await? else {
        return Err(Error::NoMailServer);
    };
    let ms = t.newsletter.absender(&ms);
    let mut mail = t.sample_mail(ctx.public_url, to);
    mail.subject = format!("[Test] {}", mail.subject);
    // A test mail has no unsubscribe headers: there is nothing to unsubscribe from.
    mail.headers.clear();
    let subject = mail.subject.clone();
    mailer
        .send(&ms, mail)
        .await
        .map_err(|e| Error::Send(format!("Die Test-Mail ging nicht raus: {e:?}")))?;
    if t.draft().is_some() {
        ctx.store.signup_mail_tested(newsletter, kind, now).await?;
    }
    Ok((read(ctx, newsletter, kind).await?, subject))
}

pub async fn publish(
    ctx: &Ctx<'_>,
    newsletter: u64,
    kind: Kind,
    by: &str,
    now: DateTime<Utc>,
) -> Result<Value, Error> {
    target(ctx, newsletter, kind).await?;
    ctx.store
        .signup_mail_publish(newsletter, kind, by, now)
        .await?;
    read(ctx, newsletter, kind).await
}

pub async fn reset(
    ctx: &Ctx<'_>,
    newsletter: u64,
    kind: Kind,
    now: DateTime<Utc>,
) -> Result<Value, Error> {
    target(ctx, newsletter, kind).await?;
    ctx.store.signup_mail_reset(newsletter, kind, now).await?;
    read(ctx, newsletter, kind).await
}

/// Puts an earlier version back as an unpublished change; test mail and "publish" as always.
pub async fn restore(
    ctx: &Ctx<'_>,
    newsletter: u64,
    kind: Kind,
    version: u64,
    by: &str,
    now: DateTime<Utc>,
) -> Result<Value, Error> {
    target(ctx, newsletter, kind).await?;
    ctx.store
        .signup_mail_restore(newsletter, kind, version, by, now)
        .await
        .map_err(|e| match e {
            StoreError::NotFound => {
                Error::State("Diese frühere Fassung gibt es nicht mehr.".into())
            }
            e => e.into(),
        })?;
    read(ctx, newsletter, kind).await
}

/// Switches the welcome mail of a newsletter on or off.
pub async fn enable(ctx: &Ctx<'_>, newsletter: u64, on: bool) -> Result<Value, Error> {
    target(ctx, newsletter, Kind::Welcome).await?;
    ctx.store.signup_mail_enable(newsletter, on).await?;
    read(ctx, newsletter, Kind::Welcome).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_round_trip_and_tags_have_none() {
        for kind in [Kind::Confirm, Kind::Welcome] {
            assert_eq!(parse_key(&key(3, kind)), Some((3, kind)));
        }
        assert_eq!(parse_key("tag-7-confirm"), None);
        assert_eq!(parse_key("kunde-1-confirm"), None);
        assert_eq!(parse_key("newsletter-x-confirm"), None);
        assert_eq!(parse_key("newsletter-3-other"), None);
    }
}
