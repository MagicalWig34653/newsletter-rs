//! What the administration and the assistant do with signup mails: list, read, save, test, publish, reset and
//! switch the welcome mail. Both call these functions, so the page and the MCP tools behave the same.

use super::*;
use crate::abos::Newsletter;
use crate::mailer::Mailer;
use serde_json::{Value, json};
use std::collections::HashMap;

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

/// What a person or the assistant sends for a mail or page: blocks (from "Gestalten" or "Text ändern") or, for
/// mails only, pasted HTML or plain text.
#[derive(Debug, Clone, Default, serde::Deserialize)]
#[serde(default)]
pub struct Input {
    pub subject: String,
    pub text: String,
    pub html: Option<String>,
    pub blocks: Option<Value>,
    /// The text version is the person's own; otherwise the program writes it from the blocks.
    pub text_manual: bool,
    /// What the editor loaded; with it a newer change by someone else is refused. Empty: save anyway ("keep mine").
    pub revision: Option<String>,
}

/// The one way from `Input` to what is saved, through `mail_blocks::content`. A page has blocks only.
async fn build(store: &Store, kind: Kind, input: Input, accent: &str) -> Result<Template, Error> {
    let html = input.html.filter(|h| !h.trim().is_empty());
    let blocks = input.blocks.filter(|b| !b.is_null());
    if kind.is_page() {
        if html.is_some() {
            return Err(Error::Field(
                "html",
                "Eine Seite hat kein eigenes HTML: Sie läuft auf der Adresse des Newsletters. Bitte mit \
                 „Gestalten“ oder „Text ändern“ bearbeiten."
                    .into(),
            ));
        }
        if blocks.is_none() {
            return Err(Error::Field(
                "blocks",
                "Bitte mindestens einen Baustein einfügen.".into(),
            ));
        }
    }
    // Pages show images from "Medien"; mails to readers carry none but the logo of the confirmation mail.
    let mut ctx = match &blocks {
        Some(b) => {
            let mut list = serde_json::from_value::<Vec<Block>>(b.clone()).unwrap_or_default();
            if !kind.is_page() {
                list.retain(|b| matches!(b, Block::Logo { .. }));
            }
            if list.is_empty() {
                crate::mail_blocks::Context::new(accent)
            } else {
                store.mail_context(&list, "").await?
            }
        }
        None => crate::mail_blocks::Context::new(accent),
    };
    ctx.allow_form = kind == Kind::PageSignup;
    ctx.allow_report = kind == Kind::SendReport;
    ctx.allow_others = kind == Kind::PageUnsubscribed;
    ctx.allow_controls = kind.is_state();
    ctx.allow_frame = true;
    let c = crate::mail_blocks::content(
        blocks.as_ref(),
        &input.text,
        html.as_deref(),
        input.text_manual && !kind.is_page(),
        &ctx,
    )
    .map_err(|e| Error::Field("blocks", e))?;
    let blocks = c
        .blocks
        .as_deref()
        .map(crate::mail_blocks::parse)
        .transpose()
        .map_err(|e| Error::Field("blocks", e))?;
    Ok(Template {
        subject: input.subject,
        text: c.text,
        // A page's HTML is built for the reader frame when it is shown.
        html: if kind.is_page() { None } else { c.html },
        blocks,
    })
}

/// Who acts, for whom, and which newsletters the person may change.
pub struct Ctx<'a> {
    pub store: &'a Store,
    pub public_url: &'a str,
    /// Newsletter IDs within the person's right.
    pub newsletters: &'a [u64],
    /// The texts of the installation instead of the customer's: `store` is then the installation's and
    /// `newsletters` holds its first one.
    pub installation: bool,
}

/// Key of a mail in addresses and tools: `newsletter-<id>-<kind>`.
pub fn key(newsletter: u64, kind: Kind) -> String {
    if kind.is_installation() {
        return format!("installation-{}", kind.key());
    }
    format!("newsletter-{newsletter}-{}", kind.key())
}

pub fn parse_key(s: &str) -> Option<(u64, Kind)> {
    // The installation's texts name no newsletter; `0` stands for the one they are stored at.
    if let Some(kind) = s.strip_prefix("installation-") {
        return Kind::parse(kind)
            .filter(|k| k.is_installation())
            .map(|k| (0, k));
    }
    let rest = s.strip_prefix("newsletter-")?;
    let (id, kind) = rest.split_once('-')?;
    Some((id.parse().ok()?, Kind::parse(kind)?))
}

/// A mail with everything needed to show and render it.
struct Target {
    kind: Kind,
    customer: Customer,
    newsletter: Newsletter,
    sender: String,
    topic: String,
    row: Option<Row>,
    logo: Option<Logo>,
    /// Images that logo blocks of the draft and the current mail name for themselves.
    images: HashMap<u64, Logo>,
    /// Off: the newsletter's switch "Bestätigungs-Mail" is off, so neither mail goes out.
    sent: bool,
    versions: Vec<Version>,
    /// All newsletters by name, for "Neuer Abmelde-Link" when there are several; otherwise empty.
    several: Vec<String>,
    /// What the confirmation mail says about the deletion period; empty where it is off.
    deletion_note: String,
}

impl Target {
    fn default(&self) -> Template {
        let t = default_template(
            self.kind,
            self.newsletter.liste().is_some(),
            !self.topic.trim().is_empty(),
        );
        if self.deletion_note.is_empty() {
            t
        } else {
            super::with_deletion_note(t)
        }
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

    /// The draft (or the current page) as readers would see it, with sample values.
    async fn sample_page(&self, store: &Store, t: &Template, public_url: &str) -> Page {
        let settings = page_settings(store, t, &self.customer).await;
        render_page(t, &self.page_values(public_url), &settings)
    }

    /// The signup page as readers would see it.
    async fn sample_signup(&self, store: &Store, t: &Template, public_url: &str) -> SignupForm {
        let settings = page_settings(store, t, &self.customer).await;
        render_signup(t, &self.page_values(public_url), &settings)
    }

    fn page_values(&self, public_url: &str) -> Values {
        // Like `signup_page`: the contact name stands in for a generic sender there.
        let sender = match self.kind {
            Kind::PageSignup => sender_name(&self.sender, &self.customer.contact()),
            _ => self.sender.clone(),
        };
        sample(
            &self.customer,
            self.kind,
            &sender,
            &self.newsletter,
            &self.topic,
            public_url,
        )
        .0
    }

    /// The draft (or the current mail) filled with sample values, as the test mail shows it.
    fn sample_mail(&self, public_url: &str, to: &str) -> Mail {
        self.sample_of(
            &self.draft().unwrap_or_else(|| self.current()),
            public_url,
            to,
        )
    }

    fn sample_values(&self, public_url: &str) -> (Values, Footer) {
        let (values, footer) = sample(
            &self.customer,
            self.kind,
            &self.sender,
            &self.newsletter,
            &self.topic,
            // The page "Das war eine Test-Mail" lives on the system address only, for every customer.
            public_url,
        );
        let footer = Footer {
            logo: self.logo.clone(),
            images: self.images.clone(),
            ..footer
        };
        let mut values = values;
        values.deletion_note = self.deletion_note.clone();
        // Preview and test mail show the mail of a reader of all newsletters.
        if let Some((_, link)) = values.unsubscribe_links.first().cloned()
            && !self.several.is_empty()
        {
            values.unsubscribe_links = self
                .several
                .iter()
                .map(|name| (name.clone(), link.clone()))
                .collect();
            values.unsubscribe_link = self
                .several
                .iter()
                .map(|name| format!("{}:\n{link}", crate::mailer::abmelde_text(Some(name))))
                .collect::<Vec<_>>()
                .join("\n\n");
        }
        (values, footer)
    }

    /// Logo and footer lines from the settings, for showing them as blocks: a page has no reason line.
    fn settings_lines(&self, public_url: &str) -> Footer {
        if self.kind.is_installation() {
            return Footer {
                images: self.images.clone(),
                ..super::installation::bare_footer()
            };
        }
        if !self.kind.is_page() {
            return self.sample_values(public_url).1;
        }
        Footer {
            logo: self.logo.clone(),
            images: self.images.clone(),
            ..Footer::for_customer(&self.customer)
        }
    }

    fn sample_of(&self, t: &Template, public_url: &str, to: &str) -> Mail {
        let (values, footer) = self.sample_values(public_url);
        if self.kind.is_team() && team::is_usual(self.kind, t) {
            return self.usual_team_mail(&values.confirm_link, to);
        }
        render(t, &values, &footer, self.customer.color(), to)
    }

    /// The mail as it goes out while nobody changed it, with sample values.
    fn usual_team_mail(&self, link: &str, to: &str) -> Mail {
        let accent = self.customer.color();
        if self.kind.is_account() {
            let values = super::installation::sample_values(self.kind, link);
            return super::installation::usual_mail(self.kind, &self.sender, &values, to);
        }
        if self.kind == Kind::Invitation {
            return crate::verwaltung::invitation_mail(&self.sender, accent, to, link);
        }
        if self.kind == Kind::AccessNotice {
            return crate::verwaltung::access_mail(&self.sender, to, link);
        }
        crate::versand::report_mail_of(&self.sender, accent, to, &team::sample_report(link))
    }

    /// A mail as the editor opens it: logo and fixed lines as blocks of their own, its automatic text version filled
    /// in.
    fn opened(&self, t: Template, footer: &Footer) -> Template {
        if self.kind.is_page() {
            return editable_page(&t, self.kind, self.newsletter.liste().is_some());
        }
        let t = if self.kind == Kind::UnsubscribeLink && self.newsletter.liste().is_some() {
            unsubscribe_as_button(t)
        } else {
            t
        };
        let mut t = editable(&t);
        if let Some(blocks) = t.blocks.as_deref().filter(|b| is_whole(b))
            && t.text == crate::mail_blocks::render_text(blocks)
        {
            t.text = whole_text(blocks, &footer.with_link_code(self.kind));
        }
        t
    }

    /// The frame around the blocks: for mails the footer of the sent mail, for pages contact and legal links.
    async fn canvas_frame(&self, store: &Store, public_url: &str) -> CanvasFrame {
        let footer = if self.kind.is_installation() {
            super::installation::bare_footer()
        } else if self.kind.is_page() {
            Footer::for_customer(&self.customer)
        } else {
            sample(
                &self.customer,
                self.kind,
                &self.sender,
                &self.newsletter,
                &self.topic,
                public_url,
            )
            .1
        };
        CanvasFrame {
            logo: if self.kind.is_installation() {
                None
            } else {
                store.newsletter_page_logo(&self.customer).await
            },
            footer: if self.kind.is_page() {
                footer.page_lines(&reader_look(&self.customer))
            } else {
                footer.html_lines()
            },
            font: crate::theme::mail_font(footer.font.as_deref()),
            sender: self.page_values(public_url).customer,
        }
    }

    /// `subject` is what readers see now (placeholders filled in).
    fn summary(&self, public_url: &str) -> Value {
        json!({
            "key": key(self.newsletter.id, self.kind),
            "scope": if self.kind.is_installation() { "installation" } else { "newsletter" },
            "newsletter_id": self.newsletter.id,
            "kind": self.kind,
            "label": self.kind.label(),
            "section": self.kind.section(),
            "is_page": self.kind.is_page(),
            "name": if self.kind.is_installation() {
                "Für die ganze Installation".to_string()
            } else {
                newsletter_name(&self.newsletter)
            },
            "state": self.state(),
            "enabled": self.enabled(),
            // The switch "Bestätigungs-Mail" stops the two signup mails only; system mail and pages stay.
            "sent": self.sent || !matches!(self.kind, Kind::Confirm | Kind::Welcome),
            "subject": self.sample_of(&self.current(), public_url, "").subject,
        })
    }

    async fn detail(&self, store: &Store, public_url: &str) -> Value {
        let mut v = self.summary(public_url);
        let preview = self.sample_mail(public_url, "");
        let row = self.row.as_ref();
        let footer = self.settings_lines(public_url);
        v["current"] = json!(self.opened(self.current(), &footer));
        // Whether the text version of what the editor opens is the person's own or follows the blocks.
        let base = self.draft().unwrap_or_else(|| self.current());
        v["text_manual"] = json!(
            base.blocks
                .as_ref()
                .is_none_or(|b| base.text != crate::mail_blocks::render_text(b))
        );
        v["draft"] = json!(self.draft().map(|t| self.opened(t, &footer)));
        v["draft_tested"] = json!(row.is_some_and(Row::draft_tested));
        v["default"] = json!(self.opened(self.default(), &footer));
        v["placeholders"] = json!(placeholders(self.kind));
        v["fixed_parts"] = json!(fixed_parts(self.kind));
        v["published_at"] = json!(row.and_then(|r| r.published_at));
        v["published_by"] = json!(row.and_then(|r| r.published_by.clone()));
        v["preview"] =
            json!({"subject": preview.subject, "text": preview.body, "html": preview.html});
        v["frame"] = json!(self.canvas_frame(store, public_url).await);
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
        if self.kind.is_team() {
            // Imprint and privacy policy are for readers.
            missing.clear();
        }
        v["missing_legal"] = json!(missing);
        let footer = footer.with_link_code(self.kind);
        // What the lines from the settings say, to start from when one is changed.
        v["footer_defaults"] = json!({
            "reason": footer.part_markup(Part::Reason),
            "contact": footer.part_markup(Part::Contact),
            "legal": footer.part_markup(Part::Legal),
        });
        if !self.kind.is_page() {
            v["footer_link"] = json!(footer_link(self.kind));
            v["several_newsletters"] = json!(!self.several.is_empty());
            // Set in the settings but no longer in this mail: a hint, never a lock.
            let shown = preview.html.as_deref().unwrap_or(&preview.body);
            v["legal_removed"] = json!(
                !self.kind.is_team()
                    && [&legal.imprint, &legal.privacy]
                        .into_iter()
                        .flatten()
                        .any(|url| !shown.contains(url.as_str()))
            );
        }
        if self.kind.is_page() {
            let shown = self.draft().unwrap_or_else(|| self.current());
            let page = self.sample_page(store, &shown, public_url).await;
            let kept = shown.blocks.as_deref().is_none_or(|b| {
                !is_whole(b) || serde_json::to_string(b).is_ok_and(|b| b.contains("\"legal\""))
            });
            v["legal_removed"] =
                json!(!kept && (legal.imprint.is_some() || legal.privacy.is_some()));
            v["preview"] = json!({"subject": page.title, "text": preview.body, "html": null});
        }
        v
    }
}

/// The newsletter under which the texts of the whole installation are kept: the first one of the customer.
pub async fn first_newsletter(store: &Store) -> Result<Option<u64>, StoreError> {
    Ok(store.newsletter_liste().await?.first().map(|n| n.id))
}

async fn target(ctx: &Ctx<'_>, newsletter: u64, kind: Kind) -> Result<Target, Error> {
    if !ctx.newsletters.contains(&newsletter) || kind.is_installation() != ctx.installation {
        return Err(Error::NotFound);
    }
    let all = ctx.store.newsletter_liste().await?;
    if let Some(first) = all.first()
        && !has_mail(first.id, all.len() > 1, newsletter, kind)
    {
        return Err(Error::State(format!(
            "Diese Mail gilt für alle Newsletter und wird bei „{}“ bearbeitet.",
            first.name
        )));
    }
    let several = if kind == Kind::UnsubscribeLink && all.len() > 1 {
        all.iter().map(|n| n.name.clone()).collect()
    } else {
        vec![]
    };
    let newsletter = all
        .into_iter()
        .find(|n| n.id == newsletter)
        .ok_or(Error::NotFound)?;
    let customer = ctx.store.customer().await?;
    let sender = match ctx.store.mailserver_standard(ctx.store.mandant()).await? {
        Some(ms) => newsletter.absender(&ms).absender_name,
        None => customer.name.clone(),
    };
    let topic = newsletter.texte(&customer).topic;
    let row = ctx.store.signup_mail(newsletter.id, kind).await?;
    let sent = ctx.store.signup_mails_sent(newsletter.id).await?;
    let logo = if kind.is_installation() {
        None
    } else {
        ctx.store.newsletter_logo(&customer).await
    };
    let versions = ctx.store.signup_mail_versions(newsletter.id, kind).await?;
    let blocks: Vec<Block> = row
        .iter()
        .flat_map(|r| [r.draft(), r.live()])
        .flatten()
        .filter_map(|t| t.blocks)
        .flatten()
        .collect();
    let images = ctx.store.block_logos(&customer, &blocks).await;
    let deletion_note = match crate::retention::periods(ctx.store).await? {
        Some(_) if kind == Kind::Confirm => crate::retention::note(),
        _ => String::new(),
    };
    Ok(Target {
        deletion_note,
        kind,
        customer,
        newsletter,
        sender,
        topic,
        row,
        logo,
        images,
        sent,
        versions,
        several,
    })
}

/// One request for new unsubscribe links gets one mail for all subscriptions, sent in the version of the first
/// newsletter (`web::unsubscribe_link`): only that one exists.
fn has_mail(first: u64, several: bool, newsletter: u64, kind: Kind) -> bool {
    // With one newsletter nobody can sign up for several.
    if kind == Kind::PagePendingSeveral && !several {
        return false;
    }
    // An invitation leads to all newsletters of the customer, and a state of the reader pages is the same for all.
    !(kind.is_state()
        || kind.is_plain_page()
        || kind.is_installation()
        || matches!(
            kind,
            Kind::UnsubscribeLink | Kind::Invitation | Kind::AccessNotice
        ))
        || newsletter == first
}

/// Every mail and page of each newsletter the person may change.
pub async fn list(ctx: &Ctx<'_>) -> Result<Vec<Value>, Error> {
    let mut out = Vec::new();
    let all = ctx.store.newsletter_liste().await?;
    let first = all.first().map_or(0, |n| n.id);
    let several = all.len() > 1;
    for n in all {
        if !ctx.newsletters.contains(&n.id) {
            continue;
        }
        for kind in Kind::ALL.into_iter().filter(|&k| {
            k.is_installation() == ctx.installation && has_mail(first, several, n.id, k)
        }) {
            out.push(target(ctx, n.id, kind).await?.summary(ctx.public_url));
        }
    }
    Ok(out)
}

/// One mail with current version, draft, default, placeholders, fixed parts and preview.
pub async fn read(ctx: &Ctx<'_>, newsletter: u64, kind: Kind) -> Result<Value, Error> {
    Ok(target(ctx, newsletter, kind)
        .await?
        .detail(ctx.store, ctx.public_url)
        .await)
}

/// Unsaved text with sample values and the fixed footer, for the preview while typing; saves nothing. Also returns
/// the sender as "Name <address>" when a mail server is set up.
pub async fn preview(
    ctx: &Ctx<'_>,
    newsletter: u64,
    kind: Kind,
    input: Input,
) -> Result<(Mail, Option<String>), Error> {
    let mut target = target(ctx, newsletter, kind).await?;
    let t = build(ctx.store, kind, input, target.customer.color()).await?;
    let unsaved = t.blocks.as_deref().unwrap_or_default();
    let images = ctx.store.block_logos(&target.customer, unsaved).await;
    target.images.extend(images);
    let sender = ctx
        .store
        .mailserver_standard(ctx.store.mandant())
        .await?
        .map(|ms| {
            let ms = target.newsletter.absender(&ms);
            format!("{} <{}>", ms.absender_name, ms.absender_adresse)
        });
    Ok((target.sample_of(&t, ctx.public_url, ""), sender))
}

/// A reader mail or page as "Text ändern" frames it (card F029C01E).
pub struct Typing {
    /// Set for a page: its buttons look as the reader gets them.
    pub reader: Option<crate::mail_blocks::ReaderLook>,
    page: bool,
    values: Values,
    footer: Footer,
    accent: String,
    font: &'static str,
    /// For parts of a page that are not typed into.
    fixed: crate::mail_blocks::Context,
}

impl Typing {
    /// The document around blocks: a mail as it goes out; a page only its content, because the editor puts the
    /// reader page's frame around it, as on "Gestalten".
    pub fn blocks(&self, blocks: &[Block], content: &mut dyn FnMut(&Block) -> String) -> String {
        if !self.page {
            return render_for_typing(blocks, &self.values, &self.footer, &self.accent, content);
        }
        // The logo at the top and the footer at the end belong to that frame; what stands between is shown, and typed
        // into unless its words come from "Gestalten" only.
        let first = usize::from(matches!(blocks.first(), Some(Block::Page { .. })));
        let first = first + usize::from(matches!(blocks.get(first), Some(Block::Logo { .. })));
        let last = blocks.len() - crate::mail_blocks::footer_run(blocks);
        let body: String = blocks[first.min(last)..last]
            .iter()
            .map(|b| match b {
                Block::Logo { .. } | Block::Small { .. } | Block::Others { .. } => {
                    crate::mail_blocks::render_part(b, &self.fixed)
                }
                b => content(b),
            })
            .collect();
        format!(
            "<!DOCTYPE html>\n<html lang=\"de\">\n<head>\n<meta charset=\"utf-8\">\n{}</head>\n\
             <body style=\"margin:0;background:#ffffff;color:{INK};font-family:{};font-size:16px;line-height:1.6\">\n\
             <div style=\"display:flow-root\">{body}</div></body>\n</html>\n",
            crate::mail_blocks::narrow_css(&body),
            self.font,
        )
    }

    /// One's own HTML with the footer that goes out below it.
    pub fn own_html(&self, marked: &str) -> String {
        own_html_for_typing(marked, &self.footer)
    }
}

pub async fn typing(
    ctx: &Ctx<'_>,
    newsletter: u64,
    kind: Kind,
    blocks: &[Block],
) -> Result<Typing, Error> {
    let mut target = target(ctx, newsletter, kind).await?;
    let images = ctx.store.block_logos(&target.customer, blocks).await;
    target.images.extend(images);
    let (values, footer) = target.sample_values(ctx.public_url);
    let mut fixed = ctx
        .store
        .mail_context(blocks, "")
        .await
        .unwrap_or_else(|_| crate::mail_blocks::Context::new(target.customer.color()));
    fixed.frame = Some(target.settings_lines(ctx.public_url).frame_values());
    fixed.reader = kind.is_page().then(|| reader_look(&target.customer));
    Ok(Typing {
        reader: kind.is_page().then(|| reader_look(&target.customer)),
        fixed,
        page: kind.is_page(),
        values,
        footer,
        accent: target.customer.color().to_string(),
        font: crate::theme::mail_font(target.customer.font.as_deref()),
    })
}

/// How the buttons of a page look on the canvas of its editor; `None` for a mail.
pub async fn page_look(
    ctx: &Ctx<'_>,
    newsletter: u64,
    kind: Kind,
) -> Result<Option<crate::mail_blocks::ReaderLook>, Error> {
    let target = target(ctx, newsletter, kind).await?;
    Ok(kind.is_page().then(|| reader_look(&target.customer)))
}

/// What the canvas of a mail shows besides its blocks: the lines from the settings as HTML pieces,
/// and the text version with them filled in.
pub async fn canvas_frame(
    ctx: &Ctx<'_>,
    newsletter: u64,
    kind: Kind,
    blocks: &[Block],
) -> Result<(FrameValues, String), Error> {
    let target = target(ctx, newsletter, kind).await?;
    let footer = target.settings_lines(ctx.public_url);
    let written = whole_text(blocks, &footer.with_link_code(kind));
    let mut frame = footer.frame_values();
    if kind.is_page() && frame.logo.is_empty() {
        // Without a logo a page starts with the sender's name.
        frame.logo = format!(
            "<span style=\"font-size:18px;font-weight:bold;color:{}\">{}</span>",
            target.customer.color(),
            crate::util::html_escape(&target.page_values(ctx.public_url).customer)
        );
    }
    Ok((frame, written))
}

/// Branding tried out before it is saved; `None` keeps what is stored.
#[derive(Debug, Default)]
pub struct Look {
    pub accent: Option<String>,
    pub font: Option<String>,
    /// Chosen images; `Some(None)` is "no image".
    pub logo: Option<Option<u64>>,
    pub logo_dark: Option<Option<u64>>,
}

/// What readers get today (published text or default), dressed in `look`: the signup page.
pub async fn branding_page(
    ctx: &Ctx<'_>,
    newsletter: u64,
    look: Look,
) -> Result<(Page, PageFrame), Error> {
    let target = dressed(ctx, newsletter, Kind::PageSignup, look).await?;
    let t = target.current();
    Ok(page_of(ctx, &target, &t).await)
}

/// The confirmation mail dressed in `look`, with sample values.
pub async fn branding_mail(ctx: &Ctx<'_>, newsletter: u64, look: Look) -> Result<Mail, Error> {
    let target = dressed(ctx, newsletter, Kind::Confirm, look).await?;
    Ok(target.sample_of(&target.current(), ctx.public_url, ""))
}

async fn dressed(ctx: &Ctx<'_>, newsletter: u64, kind: Kind, look: Look) -> Result<Target, Error> {
    let mut target = target(ctx, newsletter, kind).await?;
    let c = &mut target.customer;
    if look.accent.is_some() {
        c.akzentfarbe = look.accent;
    }
    if look.font.is_some() {
        c.font = look.font;
    }
    if let Some(id) = look.logo {
        c.logo_media_id = id;
    }
    if let Some(id) = look.logo_dark {
        c.logo_dark_media_id = id;
    }
    target.logo = ctx.store.newsletter_logo(&target.customer).await;
    Ok(target)
}

/// Unsaved page with sample values, for the preview in the reader frame; saves nothing.
pub async fn page_preview(
    ctx: &Ctx<'_>,
    newsletter: u64,
    kind: Kind,
    input: Input,
) -> Result<(Page, PageFrame), Error> {
    let target = target(ctx, newsletter, kind).await?;
    if !kind.is_page() {
        return Err(Error::NotFound);
    }
    let t = build(ctx.store, kind, input, target.customer.color()).await?;
    validate(kind, &t).map_err(|(f, m)| Error::Field(f, m))?;
    Ok(page_of(ctx, &target, &t).await)
}

async fn page_of(ctx: &Ctx<'_>, target: &Target, t: &Template) -> (Page, PageFrame) {
    let signup = match target.kind {
        Kind::PageSignup => Some(target.sample_signup(ctx.store, t, ctx.public_url).await),
        _ => None,
    };
    let frame = PageFrame {
        sender: target.sender.clone(),
        legal: reader_legal_links(&crate::mailer::Legal::of(&target.customer)),
        customer: target.customer.kennung.clone(),
        contact: target.customer.contact(),
        logo: ctx.store.newsletter_page_logo(&target.customer).await,
        signup,
    };
    (
        target.sample_page(ctx.store, t, ctx.public_url).await,
        frame,
    )
}

/// Imprint and privacy policy, in the same order on reader pages and in mails.
fn reader_legal_links(legal: &crate::mailer::Legal) -> Vec<(String, String)> {
    [
        ("Impressum", &legal.imprint),
        ("Datenschutz", &legal.privacy),
    ]
    .into_iter()
    .filter_map(|(l, u)| u.as_ref().map(|u| (l.to_string(), u.clone())))
    .collect()
}

/// What the reader frame shows around a page in the preview.
pub struct PageFrame {
    pub sender: String,
    /// (label, address) of imprint and privacy policy.
    pub legal: Vec<(String, String)>,
    /// The customer's identifier, for its colours.
    pub customer: Option<String>,
    pub contact: Contact,
    pub logo: Option<PageLogo>,
    /// Words and blocks of the signup page; only for that page.
    pub signup: Option<SignupForm>,
}

/// Saves a change as draft after checking the fixed parts. With `revision` (what the editor loaded) a newer
/// change by someone else is refused instead of overwritten; without it the change is saved anyway ("keep mine").
pub async fn save(
    ctx: &Ctx<'_>,
    newsletter: u64,
    kind: Kind,
    input: Input,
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
            "Diese {} wurde inzwischen geändert{who}. Laden Sie sie neu, um die neue Fassung zu sehen, oder \
             behalten Sie Ihre Fassung; dann ersetzt sie die andere Änderung.",
            if kind.is_page() { "Seite" } else { "Mail" }
        )));
    }
    let t = build(ctx.store, kind, input, target.customer.color()).await?;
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
    // A page has no test mail: looking at its preview is the step before "publish".
    if kind.is_page() {
        if t.draft().is_some() {
            ctx.store.signup_mail_tested(newsletter, kind, now).await?;
        }
        let shown = t.draft().unwrap_or_else(|| t.current());
        let title = t.sample_page(ctx.store, &shown, ctx.public_url).await.title;
        return Ok((read(ctx, newsletter, kind).await?, title));
    }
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
    fn page_preview_lists_the_legal_links_like_the_reader_page() {
        let legal = crate::mailer::Legal {
            imprint: Some("https://praxis.example.test/impressum".into()),
            privacy: Some("https://praxis.example.test/datenschutz".into()),
            ..Default::default()
        };
        let names: Vec<String> = reader_legal_links(&legal)
            .into_iter()
            .map(|(l, _)| l)
            .collect();
        assert_eq!(names, ["Impressum", "Datenschutz"]);
    }

    #[test]
    fn keys_round_trip_and_tags_have_none() {
        for kind in Kind::ALL {
            // Texts of the whole installation belong to no newsletter.
            let newsletter = if kind.is_installation() { 0 } else { 3 };
            assert_eq!(parse_key(&key(3, kind)), Some((newsletter, kind)));
        }
        assert_eq!(parse_key("tag-7-confirm"), None);
        assert_eq!(parse_key("kunde-1-confirm"), None);
        assert_eq!(parse_key("newsletter-x-confirm"), None);
        assert_eq!(parse_key("newsletter-3-other"), None);
    }
}
