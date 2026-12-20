//! What the administration and the assistant do with signup mails: list, read, save, test, publish, reset and
//! switch the welcome mail. Both call these functions, so the page and the MCP tools behave the same.

use super::*;
use crate::abos::Newsletter;
use crate::mailer::Mailer;
use crate::tags::Tag;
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
            Error::Field(_, t) | Error::State(t) | Error::Send(t) => write!(f, "{t}"),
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

/// Key of a mail in addresses and tools: `newsletter-<id>-<kind>` or `tag-<id>-confirm`.
pub fn key(scope: Scope, kind: Kind) -> String {
    match scope {
        Scope::Newsletter(id) => format!("newsletter-{id}-{}", kind.key()),
        Scope::Tag(id) => format!("tag-{id}-{}", kind.key()),
    }
}

pub fn parse_key(s: &str) -> Option<(Scope, Kind)> {
    let mut parts = s.splitn(3, '-');
    let (what, id, kind) = (parts.next()?, parts.next()?, parts.next()?);
    let id: u64 = id.parse().ok()?;
    let kind = Kind::parse(kind)?;
    match what {
        "newsletter" => Some((Scope::Newsletter(id), kind)),
        "tag" if kind == Kind::Confirm => Some((Scope::Tag(id), kind)),
        _ => None,
    }
}

/// A mail with everything needed to show and render it.
struct Target {
    scope: Scope,
    kind: Kind,
    customer: Mandant,
    newsletter: Option<Newsletter>,
    tag: Option<Tag>,
    sender: String,
    topic: String,
    row: Option<Row>,
}

impl Target {
    fn default(&self) -> Template {
        let several = self
            .newsletter
            .as_ref()
            .is_some_and(|n| n.liste().is_some());
        default_template(
            self.scope,
            self.kind,
            several,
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

    fn name(&self) -> String {
        match (&self.newsletter, &self.tag) {
            (Some(n), _) => newsletter_name(n),
            (_, Some(t)) => t.name.clone(),
            _ => String::new(),
        }
    }

    /// The draft (or the current mail) filled with sample values, as the test mail shows it.
    fn sample_mail(&self, public_url: &str, to: &str) -> Mail {
        let (values, footer) = sample(
            &self.customer,
            self.kind,
            &self.sender,
            self.newsletter.as_ref(),
            self.tag.as_ref().map(|t| t.name.as_str()),
            &self.topic,
            &self.customer.basis(public_url),
        );
        render(
            &self.draft().unwrap_or_else(|| self.current()),
            &values,
            &footer,
            to,
        )
    }

    fn summary(&self) -> Value {
        json!({
            "key": key(self.scope, self.kind),
            "scope": match self.scope { Scope::Newsletter(_) => "newsletter", Scope::Tag(_) => "tag" },
            "kind": self.kind,
            "label": self.kind.label(),
            "name": self.name(),
            "state": self.state(),
            "enabled": self.enabled(),
            "subject": self.current().subject,
        })
    }

    fn detail(&self, public_url: &str) -> Value {
        let mut v = self.summary();
        let preview = self.sample_mail(public_url, "");
        let row = self.row.as_ref();
        v["current"] = json!(self.current());
        v["draft"] = json!(self.draft());
        v["draft_tested"] = json!(row.is_some_and(Row::draft_tested));
        v["default"] = json!(self.default());
        v["placeholders"] = json!(placeholders(self.scope, self.kind));
        v["fixed_parts"] = json!(fixed_parts(self.scope, self.kind));
        v["published_at"] = json!(row.and_then(|r| r.published_at));
        v["published_by"] = json!(row.and_then(|r| r.published_by.clone()));
        v["preview"] =
            json!({"subject": preview.subject, "text": preview.body, "html": preview.html});
        v
    }
}

async fn target(ctx: &Ctx<'_>, scope: Scope, kind: Kind) -> Result<Target, Error> {
    let customer = ctx.store.kunde().await?;
    let ms = ctx.store.mailserver_standard(ctx.store.mandant()).await?;
    let (newsletter, tag) = match scope {
        Scope::Newsletter(id) => {
            if !ctx.newsletters.contains(&id) {
                return Err(Error::NotFound);
            }
            let n = ctx
                .store
                .newsletter_liste()
                .await?
                .into_iter()
                .find(|n| n.id == id);
            (Some(n.ok_or(Error::NotFound)?), None)
        }
        Scope::Tag(id) if kind == Kind::Confirm => (None, Some(ctx.store.tag(id).await?)),
        Scope::Tag(_) => return Err(Error::NotFound),
    };
    let sender = match (&ms, &newsletter) {
        (Some(ms), Some(n)) => n.absender(ms).absender_name,
        (Some(ms), None) => ms.absender_name.clone(),
        (None, _) => customer.name.clone(),
    };
    let topic = newsletter
        .as_ref()
        .map(|n| n.texte(&customer).topic)
        .unwrap_or_default();
    let row = ctx.store.signup_mail(scope, kind).await?;
    Ok(Target {
        scope,
        kind,
        customer,
        newsletter,
        tag,
        sender,
        topic,
        row,
    })
}

/// All signup mails of the customer the person may change: per newsletter confirmation and welcome, per tag the
/// confirmation.
pub async fn list(ctx: &Ctx<'_>) -> Result<Vec<Value>, Error> {
    let mut out = Vec::new();
    for n in ctx.store.newsletter_liste().await? {
        if !ctx.newsletters.contains(&n.id) {
            continue;
        }
        for kind in [Kind::Confirm, Kind::Welcome] {
            out.push(target(ctx, Scope::Newsletter(n.id), kind).await?.summary());
        }
    }
    for t in ctx.store.tags(&crate::rechte::Umfang::Alle).await? {
        out.push(
            target(ctx, Scope::Tag(t.id), Kind::Confirm)
                .await?
                .summary(),
        );
    }
    Ok(out)
}

/// One mail with current version, draft, default, placeholders, fixed parts and preview.
pub async fn read(ctx: &Ctx<'_>, scope: Scope, kind: Kind) -> Result<Value, Error> {
    Ok(target(ctx, scope, kind).await?.detail(ctx.public_url))
}

/// Saves a change as draft after checking the fixed parts.
pub async fn save(
    ctx: &Ctx<'_>,
    scope: Scope,
    kind: Kind,
    t: Template,
    by: &str,
    now: DateTime<Utc>,
) -> Result<Value, Error> {
    target(ctx, scope, kind).await?;
    let t = Template {
        html: t.html.filter(|h| !h.trim().is_empty()),
        ..t
    };
    validate(scope, kind, &t).map_err(|(f, m)| Error::Field(f, m))?;
    ctx.store.signup_mail_save(scope, kind, &t, by, now).await?;
    read(ctx, scope, kind).await
}

/// Sends the draft (or the current mail) with sample values to `to`, subject "[Test] …"; links lead to the page
/// "Das war eine Test-Mail". Only a test of the draft allows publishing it. Returns the detail and the subject.
pub async fn test(
    ctx: &Ctx<'_>,
    mailer: &dyn Mailer,
    scope: Scope,
    kind: Kind,
    to: &str,
    now: DateTime<Utc>,
) -> Result<(Value, String), Error> {
    let t = target(ctx, scope, kind).await?;
    let Some(ms) = ctx.store.mailserver_standard(ctx.store.mandant()).await? else {
        return Err(Error::NoMailServer);
    };
    let ms = match &t.newsletter {
        Some(n) => n.absender(&ms),
        None => ms,
    };
    let mut mail = t.sample_mail(ctx.public_url, to);
    mail.subject = format!("[Test] {}", mail.subject);
    // A test mail has no unsubscribe headers: there is nothing to unsubscribe from.
    mail.headers.clear();
    let subject = mail.subject.clone();
    mailer
        .send(&ms, mail)
        .await
        .map_err(|e| Error::Send(format!("Test-Mail ging nicht raus: {e:?}")))?;
    if t.draft().is_some() {
        ctx.store.signup_mail_tested(scope, kind, now).await?;
    }
    Ok((read(ctx, scope, kind).await?, subject))
}

pub async fn publish(
    ctx: &Ctx<'_>,
    scope: Scope,
    kind: Kind,
    by: &str,
    now: DateTime<Utc>,
) -> Result<Value, Error> {
    target(ctx, scope, kind).await?;
    ctx.store.signup_mail_publish(scope, kind, by, now).await?;
    read(ctx, scope, kind).await
}

pub async fn reset(
    ctx: &Ctx<'_>,
    scope: Scope,
    kind: Kind,
    now: DateTime<Utc>,
) -> Result<Value, Error> {
    target(ctx, scope, kind).await?;
    ctx.store.signup_mail_reset(scope, kind, now).await?;
    read(ctx, scope, kind).await
}

/// Switches the welcome mail of a newsletter on or off.
pub async fn enable(ctx: &Ctx<'_>, newsletter: u64, on: bool) -> Result<Value, Error> {
    let scope = Scope::Newsletter(newsletter);
    target(ctx, scope, Kind::Welcome).await?;
    ctx.store.signup_mail_enable(newsletter, on).await?;
    read(ctx, scope, Kind::Welcome).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_round_trip_and_tags_have_no_welcome_mail() {
        for (scope, kind) in [
            (Scope::Newsletter(3), Kind::Confirm),
            (Scope::Newsletter(3), Kind::Welcome),
            (Scope::Tag(7), Kind::Confirm),
        ] {
            assert_eq!(parse_key(&key(scope, kind)), Some((scope, kind)));
        }
        assert_eq!(parse_key("tag-7-welcome"), None);
        assert_eq!(parse_key("kunde-1-confirm"), None);
        assert_eq!(parse_key("newsletter-x-confirm"), None);
    }
}
