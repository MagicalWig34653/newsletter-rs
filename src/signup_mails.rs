//! Signup mails (card DD603CB1, concept `docs/konzept/signup-mails.md`): the confirmation and welcome mail of each
//! newsletter. Tags have no own texts (Lino 20.12., question 8); their confirmation mail is the fixed standard
//! text built by `tag_confirm`. One function builds preview, test mail and the real mail, so what
//! the administration shows is what readers get. Texts are templates with placeholders; the confirmation link, the
//! unsubscribe or "Austragen" link, imprint and privacy policy are fixed parts the program adds or demands.
//!
//! A change is saved as a draft first. Readers get it only after a test mail of exactly that draft and "publish";
//! "back to default" removes the own version. Earlier published versions stay in `signup_mail_versions`.

use crate::abos::Newsletter;
use crate::hilfe::html_escape;
use crate::mail_blocks::Block;
use crate::mailer::Mail;
use crate::mandanten::Mandant;
use crate::store::{Store, StoreError, confirm_ttl};
use chrono::{DateTime, NaiveDateTime, Utc};
use serde::Serialize;

pub mod service;

/// Which mail or page (card 336C5489 added the system mail and the confirmation pages, "Mails an Leser").
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Confirm,
    Welcome,
    /// "Neuer Abmelde-Link": the mail a reader asks for on the unsubscribe page.
    UnsubscribeLink,
    /// "Schon angemeldet": a confirmed subscriber enters a form again, maybe with a new tag.
    AlreadySubscribed,
    /// Page after signing up: please confirm in the mail.
    PagePending,
    /// Page after the confirmation link.
    PageConfirmed,
    /// Page after unsubscribing.
    PageUnsubscribed,
    /// Page for a confirmation link that expired or is unknown.
    PageLinkExpired,
}

impl Kind {
    /// Every kind, in the order of the page "Mails an Leser".
    pub const ALL: [Kind; 8] = [
        Kind::Confirm,
        Kind::Welcome,
        Kind::UnsubscribeLink,
        Kind::AlreadySubscribed,
        Kind::PagePending,
        Kind::PageConfirmed,
        Kind::PageUnsubscribed,
        Kind::PageLinkExpired,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Kind::Confirm => "confirm",
            Kind::Welcome => "welcome",
            Kind::UnsubscribeLink => "unsubscribe_link",
            Kind::AlreadySubscribed => "already_subscribed",
            Kind::PagePending => "page_pending",
            Kind::PageConfirmed => "page_confirmed",
            Kind::PageUnsubscribed => "page_unsubscribed",
            Kind::PageLinkExpired => "page_link_expired",
        }
    }

    pub fn parse(s: &str) -> Option<Kind> {
        Kind::ALL.into_iter().find(|k| k.key() == s)
    }

    /// Name of the mail or page for people.
    pub fn label(self) -> &'static str {
        match self {
            Kind::Confirm => "Bestätigungs-Mail",
            Kind::Welcome => "Willkommens-Mail",
            Kind::UnsubscribeLink => "Neuer Abmelde-Link",
            Kind::AlreadySubscribed => "Schon angemeldet",
            Kind::PagePending => "Bitte bestätigen",
            Kind::PageConfirmed => "Anmeldung bestätigt",
            Kind::PageUnsubscribed => "Abgemeldet",
            Kind::PageLinkExpired => "Link abgelaufen",
        }
    }

    /// A page readers see in the browser (no HTML of its own, "Vorschau" instead of a test mail).
    pub fn is_page(self) -> bool {
        matches!(
            self,
            Kind::PagePending
                | Kind::PageConfirmed
                | Kind::PageUnsubscribed
                | Kind::PageLinkExpired
        )
    }

    /// Section of the page "Mails an Leser": signup, system or pages.
    pub fn section(self) -> &'static str {
        match self {
            Kind::Confirm | Kind::Welcome => "signup",
            Kind::UnsubscribeLink | Kind::AlreadySubscribed => "system",
            _ => "pages",
        }
    }
}

/// Subject, text and optional HTML of a mail, with placeholders. `blocks` are the editor's blocks the HTML (and,
/// unless written by hand, the text) was built from. A page has blocks only: `subject` is its heading.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Template {
    pub subject: String,
    pub text: String,
    pub html: Option<String>,
    pub blocks: Option<Vec<Block>>,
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
const UNSUBSCRIBE_LINK: Placeholder = Placeholder {
    code: "{{unsubscribe_link}}",
    label: "Abmeldelink",
    required: true,
};
const SIGNUP_LINK: Placeholder = Placeholder {
    code: "{{signup_link}}",
    label: "Link zur Anmeldung",
    required: false,
};

/// The placeholders a mail or page knows.
pub fn placeholders(kind: Kind) -> Vec<Placeholder> {
    match kind {
        Kind::Confirm => vec![CUSTOMER, NEWSLETTER, VALID_DAYS, CONFIRM_LINK],
        Kind::Welcome => vec![CUSTOMER, NEWSLETTER, TOPIC],
        Kind::UnsubscribeLink => vec![CUSTOMER, NEWSLETTER, UNSUBSCRIBE_LINK],
        Kind::AlreadySubscribed => vec![CUSTOMER, NEWSLETTER, TOPIC],
        Kind::PagePending => vec![CUSTOMER, NEWSLETTER, VALID_DAYS],
        Kind::PageConfirmed => vec![CUSTOMER, NEWSLETTER, TOPIC],
        Kind::PageUnsubscribed => vec![CUSTOMER, NEWSLETTER, SIGNUP_LINK],
        Kind::PageLinkExpired => vec![CUSTOMER, NEWSLETTER, VALID_DAYS, SIGNUP_LINK],
    }
}

/// The fixed parts in words, for the administration and the assistant.
pub fn fixed_parts(kind: Kind) -> &'static str {
    match kind {
        Kind::Confirm => "Bestätigungslink (Platzhalter Pflicht), Impressum und Datenschutz im Fuß",
        Kind::Welcome => "Abmeldelink, Impressum und Datenschutz im Fuß",
        Kind::UnsubscribeLink => {
            "Abmeldelink (Platzhalter Pflicht), Impressum und Datenschutz im Fuß"
        }
        Kind::AlreadySubscribed => "Abmeldelink, Impressum und Datenschutz im Fuß",
        Kind::PageUnsubscribed => {
            "Rahmen mit Absender und Akzentfarbe, Liste weiterer Newsletter mit „Auch von allen anderen \
             abmelden“, Links zu Impressum und Datenschutz"
        }
        _ => "Rahmen mit Absender und Akzentfarbe, Links zu Impressum und Datenschutz",
    }
}

const MAX_SUBJECT: usize = 200;
const MAX_TEXT: usize = 20_000;
const MAX_HTML: usize = 500_000;

/// Checks a template before it is saved: lengths, only known placeholders, required ones present, no line break in
/// the subject. The message says what to do.
pub fn validate(kind: Kind, t: &Template) -> Result<(), (&'static str, String)> {
    let known = placeholders(kind);
    let allowed = known.iter().map(|p| p.label).collect::<Vec<_>>().join(", ");
    let (title, where_) = if kind.is_page() {
        ("Der Titel", "Seite")
    } else {
        ("Der Betreff", "Mail")
    };
    if t.subject.trim().is_empty() {
        return Err(("subject", format!("{title} fehlt.")));
    }
    if t.subject.chars().count() > MAX_SUBJECT {
        return Err((
            "subject",
            format!("{title} darf höchstens {MAX_SUBJECT} Zeichen haben."),
        ));
    }
    if t.subject.contains(['\r', '\n']) {
        return Err(("subject", format!("{title} muss in eine Zeile passen.")));
    }
    if kind.is_page() {
        if t.html.is_some() {
            return Err((
                "html",
                "Eine Seite hat kein eigenes HTML: Sie läuft auf der Adresse des Newsletters. Bitte mit \
                 „Gestalten“ oder „Text ändern“ bearbeiten."
                    .into(),
            ));
        }
        if t.blocks.as_ref().is_none_or(|b| b.is_empty()) {
            return Err(("blocks", "Bitte mindestens einen Baustein einfügen.".into()));
        }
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
    let blocks = t
        .blocks
        .as_ref()
        .map(|b| serde_json::to_string(b).expect("blocks serialize"));
    let fields = [
        ("subject", Some(t.subject.as_str())),
        ("text", Some(t.text.as_str())),
        ("html", t.html.as_deref()),
        ("blocks", blocks.as_deref()),
    ];
    for (field, value) in fields {
        let Some(value) = value else { continue };
        for code in codes(value) {
            if !known.iter().any(|p| p.code == code) {
                return Err((
                    field,
                    format!(
                        "Den Platzhalter „{code}“ kennt diese {where_} nicht. Möglich sind: {allowed}. Unter \
                         „Platzhalter“ kopiert ein Klick jeden richtig geschrieben."
                    ),
                ));
            }
        }
    }
    for p in known.iter().filter(|p| p.required) {
        let (why, example) = if p.code == UNSUBSCRIBE_LINK.code {
            ("Ohne ihn kann sich niemand abmelden.", "Abmelden")
        } else {
            ("Ohne ihn kann niemand bestätigen.", "Anmeldung bestätigen")
        };
        if !t.text.contains(p.code) {
            return Err((
                "text",
                format!(
                    "Der {} fehlt im Text. {why} Kopieren Sie ihn unter „Platzhalter“ mit „{}“ und fügen Sie ihn \
                     dort ein, wo der Link stehen soll.",
                    p.label, p.label
                ),
            ));
        }
        if let Some(html) = t.html.as_deref()
            && !html.contains(p.code)
        {
            return Err((
                "html",
                format!(
                    "Der {} fehlt im HTML. {why} Fügen Sie {} in einen Link ein, zum Beispiel \
                     <a href=\"{}\">{example}</a>.",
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
pub fn default_template(kind: Kind, several: bool, has_topic: bool) -> Template {
    match kind {
        Kind::Confirm => {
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
                blocks: None,
            }
        }
        Kind::Welcome => {
            let (subject, what) = if several {
                (
                    "Willkommen: {{newsletter}}",
                    "den Newsletter „{{newsletter}}“",
                )
            } else {
                (
                    "Willkommen beim Newsletter von {{customer}}",
                    "unseren Newsletter",
                )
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
                blocks: None,
            }
        }
        Kind::UnsubscribeLink => {
            // With several newsletters `{{unsubscribe_link}}` becomes one link per subscribed newsletter.
            let text = if several {
                "Guten Tag,\n\n\
                 Sie haben neue Abmelde-Links angefordert.\n\n\
                 {{unsubscribe_link}}\n\n\
                 Wenn Sie die Newsletter weiter erhalten möchten, müssen Sie nichts tun.\n\n\
                 Freundliche Grüße\n\
                 Ihr Team von {{customer}}"
            } else {
                "Guten Tag,\n\n\
                 Sie haben einen neuen Abmelde-Link für unseren Newsletter angefordert.\n\n\
                 Hier können Sie sich abmelden:\n\
                 {{unsubscribe_link}}\n\n\
                 Wenn Sie den Newsletter weiter erhalten möchten, müssen Sie nichts tun.\n\n\
                 Freundliche Grüße\n\
                 Ihr Team von {{customer}}"
            };
            Template {
                subject: "Vom Newsletter abmelden".into(),
                text: text.into(),
                html: None,
                blocks: None,
            }
        }
        Kind::AlreadySubscribed => {
            // `{{topic}}` is the display name of the tag the person has just been added to.
            let extra = if has_topic {
                " und erhalten jetzt zusätzlich Informationen zu {{topic}}"
            } else {
                ""
            };
            let what = if several {
                "für „{{newsletter}}“"
            } else {
                "für unseren Newsletter"
            };
            Template {
                subject: "Sie sind bereits angemeldet".into(),
                text: format!(
                    "Guten Tag,\n\n\
                     Sie sind bereits angemeldet{extra}. Sie müssen nichts weiter tun.\n\n\
                     Ihre Adresse ist {what} eingetragen. Wenn Sie sich nicht selbst eingetragen haben, können Sie \
                     diese E-Mail ignorieren.\n\n\
                     Freundliche Grüße\n\
                     Ihr Team von {{{{customer}}}}"
                ),
                html: None,
                blocks: None,
            }
        }
        Kind::PagePending => {
            let what = if several {
                "den Newsletter „{{newsletter}}“"
            } else {
                "unseren Newsletter"
            };
            page(
                "Bitte prüfen Sie Ihr Postfach",
                vec![
                    text_block(&format!(
                        "Vielen Dank für Ihr Interesse! Wir haben Ihnen eine E-Mail geschickt. Bitte klicken Sie auf \
                         den Link darin, um Ihre Anmeldung zu bestätigen. Erst dann erhalten Sie {what}."
                    )),
                    Block::Note {
                        text: "Keine E-Mail bekommen? Bitte schauen Sie auch im Spam-Ordner nach. Der Link ist \
                               {{valid_days}} gültig. Wenn Sie schon angemeldet sind, schicken wir Ihnen keine \
                               weitere E-Mail."
                            .into(),
                    },
                ],
            )
        }
        Kind::PageConfirmed => {
            let what = if several {
                "den Newsletter „{{newsletter}}“"
            } else {
                "unseren Newsletter"
            };
            let topic = if has_topic { " mit {{topic}}" } else { "" };
            page(
                "Sie sind angemeldet",
                vec![
                    text_block(&format!(
                        "Vielen Dank! Ab jetzt erhalten Sie {what}{topic}."
                    )),
                    Block::Note {
                        text: "Abmelden können Sie sich jederzeit über den Link in jeder E-Mail."
                            .into(),
                    },
                ],
            )
        }
        Kind::PageUnsubscribed => {
            let (gone, again) = if several {
                (
                    "Von „{{newsletter}}“ bekommen Sie keine E-Mails mehr.",
                    "Möchten Sie später wieder E-Mails von uns erhalten?",
                )
            } else {
                (
                    "Sie erhalten ab jetzt keinen Newsletter mehr von uns.",
                    "Möchten Sie den Newsletter später wieder erhalten?",
                )
            };
            page(
                "Sie sind abgemeldet",
                vec![
                    text_block(gone),
                    text_block(&format!(
                        "{again} Dann können Sie sich jederzeit [neu anmelden]({{{{signup_link}}}})."
                    )),
                ],
            )
        }
        Kind::PageLinkExpired => page(
            "Dieser Link ist nicht mehr gültig",
            vec![
                text_block(
                    "Haben Sie Ihre Anmeldung bereits bestätigt? Dann ist alles erledigt und Sie müssen nichts \
                     weiter tun.",
                ),
                text_block(
                    "Ansonsten ist der Link abgelaufen (er gilt {{valid_days}}) oder wurde durch eine neuere E-Mail \
                     ersetzt. Sie können sich einfach noch einmal anmelden.",
                ),
                Block::Button {
                    label: "Zur Anmeldung".into(),
                    url: SIGNUP_LINK.code.into(),
                    align: crate::mail_blocks::Align::Left,
                },
            ],
        ),
    }
}

fn text_block(text: &str) -> Block {
    Block::Text {
        text: text.into(),
        align: crate::mail_blocks::Align::Left,
    }
}

/// A page template: heading and blocks; its text is what the blocks say, for the assistant.
fn page(title: &str, blocks: Vec<Block>) -> Template {
    Template {
        subject: title.into(),
        text: crate::mail_blocks::render_text(&blocks),
        html: None,
        blocks: Some(blocks),
    }
}

/// The page after signing up for several newsletters at once: fixed, as no single newsletter's page fits.
pub fn pending_several() -> Template {
    page(
        "Bitte prüfen Sie Ihr Postfach",
        vec![
            text_block(
                "Vielen Dank für Ihr Interesse! Wir schicken Ihnen je gewähltem Newsletter eine eigene E-Mail. \
                 Bitte klicken Sie in jeder auf den Link, um die Anmeldung zu bestätigen.",
            ),
            Block::Note {
                text: "Keine E-Mail bekommen? Bitte schauen Sie auch im Spam-Ordner nach. Die Links sind \
                       {{valid_days}} gültig. Für Newsletter, für die Sie schon angemeldet sind, schicken wir Ihnen \
                       keine weitere E-Mail."
                    .into(),
            },
        ],
    )
}

/// A page as readers get it: heading and HTML for the reader frame, placeholders filled.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Page {
    pub title: String,
    pub html: String,
}

pub fn render_page(t: &Template, v: &Values, ctx: &crate::mail_blocks::Context) -> Page {
    let html = crate::mail_blocks::render_page(t.blocks.as_deref().unwrap_or_default(), ctx);
    Page {
        title: fill(&t.subject, v, false),
        html: fill(&html, v, true),
    }
}

/// The confirmation mail of a tag entry: fixed, not editable.
fn tag_template() -> Template {
    Template {
        subject: "Bitte bestätigen: {{tag}}".into(),
        text: "Bitte bestätigen Sie Ihren Eintrag „{{tag}}“. Wenn Sie das nicht waren, müssen Sie nichts tun.\n\n\
               Bestätigen:\n{{confirm_link}}"
            .into(),
        html: None,
        blocks: None,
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
            "<hr style=\"max-width:600px;border:none;border-top:1px solid #cccccc;margin:32px auto 16px\">\
             <p style=\"max-width:600px;margin:0 auto;padding:0 12px 24px;font-family:Arial,Helvetica,sans-serif;font-size:13px;color:#666666\">{} {links}</p>",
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
    pub unsubscribe_link: String,
    pub signup_link: String,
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
        .replace(UNSUBSCRIBE_LINK.code, &e(&v.unsubscribe_link))
        .replace(SIGNUP_LINK.code, &e(&v.signup_link))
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
        inline: vec![],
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

/// Stored blocks as JSON, not as a string of JSON: the version history previews them.
fn parsed_blocks<S: serde::Serializer>(blocks: &Option<String>, s: S) -> Result<S::Ok, S::Error> {
    blocks
        .as_deref()
        .and_then(|b| serde_json::from_str::<serde_json::Value>(b).ok())
        .serialize(s)
}

/// An earlier version of a mail. `published_at` is empty for a change that was never published; `published_by` is
/// then who saved it.
#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
pub struct Version {
    pub id: u64,
    pub subject: String,
    #[serde(rename = "text")]
    pub body_text: String,
    #[serde(rename = "html")]
    pub body_html: Option<String>,
    /// The blocks (JSON) of a mail or page built in the editor; a page is nothing without them.
    #[serde(serialize_with = "parsed_blocks")]
    pub blocks: Option<String>,
    pub published_at: Option<NaiveDateTime>,
    pub published_by: Option<String>,
    pub replaced_at: NaiveDateTime,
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
    pub blocks: Option<String>,
    pub draft_blocks: Option<String>,
}

/// Stored blocks; unreadable ones count as none (the HTML stays what readers get).
fn blocks_of(json: &Option<String>) -> Option<Vec<Block>> {
    json.as_deref()
        .and_then(|j| crate::mail_blocks::parse(j).ok())
}

fn blocks_json(t: &Template) -> Option<String> {
    t.blocks
        .as_ref()
        .map(|b| serde_json::to_string(b).expect("blocks serialize"))
}

impl Row {
    /// The published own version, if there is one.
    pub fn live(&self) -> Option<Template> {
        Some(Template {
            subject: self.subject.clone()?,
            text: self.body_text.clone()?,
            html: self.body_html.clone(),
            blocks: blocks_of(&self.blocks),
        })
    }

    /// The unpublished change, if there is one.
    pub fn draft(&self) -> Option<Template> {
        Some(Template {
            subject: self.draft_subject.clone()?,
            text: self.draft_text.clone()?,
            html: self.draft_html.clone(),
            blocks: blocks_of(&self.draft_blocks),
        })
    }

    /// Changes whenever someone saves, publishes, resets or restores; the editor sends back the one it loaded so a
    /// save over somebody else's newer change is noticed.
    pub fn revision(&self) -> String {
        let stamp = |t: Option<NaiveDateTime>| {
            t.map_or("-".into(), |t| t.and_utc().timestamp_millis().to_string())
        };
        format!(
            "{}.{}",
            stamp(self.draft_saved_at),
            stamp(self.published_at)
        )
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
                       draft_text, draft_html, draft_saved_at, draft_saved_by, draft_tested_at, blocks, draft_blocks";

fn ms(t: DateTime<Utc>) -> NaiveDateTime {
    crate::store::millis(t)
}

impl Store {
    /// The stored row of a mail of this customer.
    pub async fn signup_mail(
        &self,
        newsletter: u64,
        kind: Kind,
    ) -> Result<Option<Row>, StoreError> {
        let q = format!(
            "SELECT {COLUMNS} FROM signup_mails WHERE newsletter_id = ? AND kind = ? AND mandant_id = ?"
        );
        Ok(sqlx::query_as(sqlx::AssertSqlSafe(q))
            .bind(newsletter)
            .bind(kind.key())
            .bind(self.mandant())
            .fetch_optional(self.pool())
            .await?)
    }

    /// Creates the row if it does not exist yet (without own texts: the default applies).
    async fn signup_mail_row(&self, newsletter: u64, kind: Kind) -> Result<(), StoreError> {
        sqlx::query(
            "INSERT IGNORE INTO signup_mails (mandant_id, newsletter_id, kind) VALUES (?, ?, ?)",
        )
        .bind(self.mandant())
        .bind(newsletter)
        .bind(kind.key())
        .execute(self.pool())
        .await?;
        Ok(())
    }

    /// Saves a change as draft; readers keep the published version until "publish".
    pub async fn signup_mail_save(
        &self,
        newsletter: u64,
        kind: Kind,
        t: &Template,
        by: &str,
        now: DateTime<Utc>,
    ) -> Result<(), StoreError> {
        self.signup_mail_row(newsletter, kind).await?;
        sqlx::query(
            "UPDATE signup_mails SET draft_subject = ?, draft_text = ?, draft_html = ?, draft_blocks = ?, \
             draft_saved_at = ?, draft_saved_by = ?, draft_tested_at = NULL \
             WHERE newsletter_id = ? AND kind = ? AND mandant_id = ?",
        )
        .bind(&t.subject)
        .bind(&t.text)
        .bind(&t.html)
        .bind(blocks_json(t))
        .bind(ms(now))
        .bind(by)
        .bind(newsletter)
        .bind(kind.key())
        .bind(self.mandant())
        .execute(self.pool())
        .await?;
        Ok(())
    }

    /// Notes that the current draft had its test mail.
    pub async fn signup_mail_tested(
        &self,
        newsletter: u64,
        kind: Kind,
        now: DateTime<Utc>,
    ) -> Result<(), StoreError> {
        sqlx::query(
            "UPDATE signup_mails SET draft_tested_at = ? WHERE newsletter_id = ? AND kind = ? AND mandant_id = ? \
             AND draft_saved_at IS NOT NULL",
        )
        .bind(ms(now))
        .bind(newsletter)
        .bind(kind.key())
        .bind(self.mandant())
        .execute(self.pool())
        .await?;
        Ok(())
    }

    /// Makes the tested draft the mail readers get; the previous own version goes to the versions.
    pub async fn signup_mail_publish(
        &self,
        newsletter: u64,
        kind: Kind,
        by: &str,
        now: DateTime<Utc>,
    ) -> Result<(), StoreError> {
        let row = self.signup_mail(newsletter, kind).await?;
        let Some(row) = row.filter(|r| r.draft().is_some()) else {
            return Err(StoreError::State(
                "Es gibt keine Änderung zum Übernehmen.".into(),
            ));
        };
        if !row.draft_tested() {
            return Err(StoreError::State(if kind.is_page() {
                "Erst die Vorschau mit diesem Stand ansehen, dann übernehmen.".into()
            } else {
                "Erst eine Test-Mail mit diesem Stand schicken, dann übernehmen.".into()
            }));
        }
        let mut tx = self.pool().begin().await?;
        keep_version(&mut tx, &row, now).await?;
        sqlx::query(
            "UPDATE signup_mails SET subject = draft_subject, body_text = draft_text, body_html = draft_html, \
             blocks = draft_blocks, published_at = ?, published_by = ?, draft_subject = NULL, draft_text = NULL, \
             draft_html = NULL, draft_blocks = NULL, draft_saved_at = NULL, draft_saved_by = NULL, \
             draft_tested_at = NULL WHERE id = ?",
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
        newsletter: u64,
        kind: Kind,
        now: DateTime<Utc>,
    ) -> Result<(), StoreError> {
        let Some(row) = self.signup_mail(newsletter, kind).await? else {
            return Ok(());
        };
        let mut tx = self.pool().begin().await?;
        keep_draft(&mut tx, &row, now).await?;
        keep_version(&mut tx, &row, now).await?;
        sqlx::query(
            "UPDATE signup_mails SET subject = NULL, body_text = NULL, body_html = NULL, blocks = NULL, \
             published_at = NULL, published_by = NULL, draft_subject = NULL, draft_text = NULL, draft_html = NULL, \
             draft_blocks = NULL, draft_saved_at = NULL, draft_saved_by = NULL, draft_tested_at = NULL WHERE id = ?",
        )
        .bind(row.id)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(())
    }

    /// Earlier versions of a mail, newest first (at most 30).
    pub async fn signup_mail_versions(
        &self,
        newsletter: u64,
        kind: Kind,
    ) -> Result<Vec<Version>, StoreError> {
        Ok(sqlx::query_as(
            "SELECT v.id, v.subject, v.body_text, v.body_html, v.blocks, v.published_at, v.published_by, v.replaced_at \
             FROM signup_mail_versions v JOIN signup_mails m ON m.id = v.signup_mail_id \
             WHERE m.newsletter_id = ? AND m.kind = ? AND m.mandant_id = ? ORDER BY v.replaced_at DESC, v.id DESC",
        )
        .bind(newsletter)
        .bind(kind.key())
        .bind(self.mandant())
        .fetch_all(self.pool())
        .await?)
    }

    /// Puts an earlier version back into the editor as an unpublished change; readers keep what they get until test
    /// mail and "publish". An open change goes to the versions first, so nothing is lost.
    pub async fn signup_mail_restore(
        &self,
        newsletter: u64,
        kind: Kind,
        version: u64,
        by: &str,
        now: DateTime<Utc>,
    ) -> Result<(), StoreError> {
        let v = self
            .signup_mail_versions(newsletter, kind)
            .await?
            .into_iter()
            .find(|v| v.id == version)
            .ok_or(StoreError::NotFound)?;
        let row = self
            .signup_mail(newsletter, kind)
            .await?
            .ok_or(StoreError::NotFound)?;
        let mut tx = self.pool().begin().await?;
        keep_draft(&mut tx, &row, now).await?;
        sqlx::query(
            "UPDATE signup_mails SET draft_subject = ?, draft_text = ?, draft_html = ?, draft_blocks = ?, draft_saved_at = ?, \
             draft_saved_by = ?, draft_tested_at = NULL WHERE id = ?",
        )
        .bind(&v.subject)
        .bind(&v.body_text)
        .bind(&v.body_html)
        .bind(&v.blocks)
        .bind(ms(now))
        .bind(by)
        .bind(row.id)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(())
    }

    /// Whether the newsletter sends confirmation mails at all (switch "Bestätigungs-Mail" in the settings). Without
    /// it signups count at once and neither the confirmation nor the welcome mail goes out.
    pub async fn signup_mails_sent(&self, newsletter: u64) -> Result<bool, StoreError> {
        let v: Option<bool> = sqlx::query_scalar(
            "SELECT bestaetigungsmail FROM newsletters WHERE id = ? AND mandant_id = ?",
        )
        .bind(newsletter)
        .bind(self.mandant())
        .fetch_optional(self.pool())
        .await?;
        Ok(v.unwrap_or(true))
    }

    /// Switches the welcome mail of a newsletter on or off; applies at once.
    pub async fn signup_mail_enable(&self, newsletter: u64, on: bool) -> Result<(), StoreError> {
        self.signup_mail_row(newsletter, Kind::Welcome).await?;
        sqlx::query("UPDATE signup_mails SET enabled = ? WHERE newsletter_id = ? AND kind = ? AND mandant_id = ?")
            .bind(on)
            .bind(newsletter)
            .bind(Kind::Welcome.key())
            .bind(self.mandant())
            .execute(self.pool())
            .await?;
        Ok(())
    }

    /// The mail readers get now: the own published version, otherwise the default; `None` if switched off.
    pub async fn signup_mail_live(
        &self,
        newsletter: u64,
        kind: Kind,
        default: impl FnOnce() -> Template,
    ) -> Option<Template> {
        match self.signup_mail(newsletter, kind).await {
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
    insert_version(
        tx,
        row.id,
        &live,
        row.published_at,
        row.published_by.as_deref(),
        now,
    )
    .await
}

/// Keeps an unpublished change before it is dropped ("back to default", "restore"), unless it equals the published
/// text. It has no publication date: the page shows it as "nicht übernommene Änderung".
async fn keep_draft(
    tx: &mut sqlx::Transaction<'_, sqlx::MySql>,
    row: &Row,
    now: DateTime<Utc>,
) -> Result<(), StoreError> {
    match row.draft() {
        Some(d) if Some(&d) != row.live().as_ref() => {
            insert_version(tx, row.id, &d, None, row.draft_saved_by.as_deref(), now).await
        }
        _ => Ok(()),
    }
}

async fn insert_version(
    tx: &mut sqlx::Transaction<'_, sqlx::MySql>,
    mail: u64,
    t: &Template,
    published_at: Option<NaiveDateTime>,
    by: Option<&str>,
    now: DateTime<Utc>,
) -> Result<(), StoreError> {
    sqlx::query(
        "INSERT INTO signup_mail_versions (signup_mail_id, subject, body_text, body_html, blocks, published_at, \
         published_by, replaced_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(mail)
    .bind(&t.subject)
    .bind(&t.text)
    .bind(&t.html)
    .bind(blocks_json(t))
    .bind(published_at)
    .bind(by)
    .bind(ms(now))
    .execute(&mut **tx)
    .await?;
    sqlx::query(
        "DELETE FROM signup_mail_versions WHERE signup_mail_id = ? AND id NOT IN (SELECT id FROM (SELECT id FROM \
         signup_mail_versions WHERE signup_mail_id = ? ORDER BY replaced_at DESC, id DESC LIMIT 30) AS keep)",
    )
    .bind(mail)
    .bind(mail)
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
    let several = n.liste().is_some();
    let t = store
        .signup_mail_live(n.id, Kind::Confirm, || {
            default_template(Kind::Confirm, several, false)
        })
        .await
        .unwrap_or_else(|| default_template(Kind::Confirm, several, false));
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
    let several = n.liste().is_some();
    let has_topic = !topic.trim().is_empty();
    let t = store
        .signup_mail_live(n.id, Kind::Welcome, || {
            default_template(Kind::Welcome, several, has_topic)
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

/// The info mail to a confirmed subscriber who entered a form again; `tag` is the display name when the form
/// brought a new one.
pub async fn already_subscribed(
    store: &Store,
    customer: &Mandant,
    n: &Newsletter,
    sender: &str,
    tag: Option<&str>,
    contact: &crate::store::Contact,
    public_url: &str,
) -> Mail {
    let several = n.liste().is_some();
    let t = store
        .signup_mail_live(n.id, Kind::AlreadySubscribed, || {
            default_template(Kind::AlreadySubscribed, several, tag.is_some())
        })
        .await
        .unwrap_or_else(|| default_template(Kind::AlreadySubscribed, several, tag.is_some()));
    let (link, headers) = crate::links::unsubscribe(
        public_url,
        contact.unsubscribe_token.as_deref().unwrap_or_default(),
    );
    let values = Values {
        customer: sender.into(),
        newsletter: newsletter_name(n),
        topic: tag.unwrap_or_default().into(),
        ..Values::default()
    };
    render(
        &t,
        &values,
        &welcome_footer(customer, sender, n.liste(), link, headers),
        &contact.email,
    )
}

/// The confirmation mail of an entry for a tag, always the standard text; `links` are (confirm, "Austragen").
pub fn tag_confirm(
    customer: &Mandant,
    tag: &crate::tags::Tag,
    sender: &str,
    to: &str,
    links: (String, String),
) -> Mail {
    let t = tag_template();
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

fn unsubscribe_link_footer(customer: &Mandant, sender: &str) -> Footer {
    Footer {
        reason: format!(
            "Sie erhalten diese E-Mail, weil für diese Adresse ein neuer Abmelde-Link bei {sender} angefordert wurde."
        ),
        ..Footer::for_customer(customer)
    }
}

/// The mail "Neuer Abmelde-Link". With one newsletter it carries the one-click headers; `abos` (name, token) is
/// only filled with several: then `{{unsubscribe_link}}` lists one link per subscribed newsletter, and the text of
/// the customer's first newsletter applies.
pub async fn unsubscribe_link_mail(
    store: &Store,
    customer: &Mandant,
    n: &Newsletter,
    sender: &str,
    contact: &crate::store::Contact,
    public_url: &str,
    abos: &[(String, String)],
) -> Mail {
    let several = n.liste().is_some();
    let t = store
        .signup_mail_live(n.id, Kind::UnsubscribeLink, || {
            default_template(Kind::UnsubscribeLink, several, false)
        })
        .await
        .unwrap_or_else(|| default_template(Kind::UnsubscribeLink, several, false));
    let (link, headers) = crate::links::unsubscribe(
        public_url,
        contact.unsubscribe_token.as_deref().unwrap_or_default(),
    );
    let (link, headers) = if abos.is_empty() {
        (link, headers)
    } else {
        let links: Vec<String> = abos
            .iter()
            .map(|(name, token)| {
                let link = crate::links::unsubscribe(public_url, token).0;
                format!("{}:\n{link}", crate::mailer::abmelde_text(Some(name)))
            })
            .collect();
        // Which newsletter one click would leave is unclear: no one-click headers.
        (links.join("\n\n"), vec![])
    };
    let values = Values {
        customer: sender.into(),
        newsletter: newsletter_name(n),
        unsubscribe_link: link,
        ..Values::default()
    };
    let footer = Footer {
        headers,
        ..unsubscribe_link_footer(customer, sender)
    };
    render(&t, &values, &footer, &contact.email)
}

/// What a reader page needs besides its text: the newsletter (`None`: the customer's first one) and the values.
pub struct PageInput<'a> {
    pub customer: &'a Mandant,
    pub newsletter: Option<&'a Newsletter>,
    pub sender: &'a str,
    /// Address of the customer's pages (`Mandant::basis`), for the link back to the signup page.
    pub base: &'a str,
}

/// A confirmation page as readers get it now: the newsletter's own published version, otherwise the default.
pub async fn reader_page(store: &Store, kind: Kind, p: &PageInput<'_>) -> Page {
    let first;
    let n = match p.newsletter {
        Some(n) => Some(n),
        None => {
            first = store
                .newsletter_liste()
                .await
                .ok()
                .and_then(|l| l.into_iter().next());
            first.as_ref()
        }
    };
    let several = n.is_some_and(|n| n.liste().is_some());
    let topic = n.map_or_else(|| p.customer.texte().topic, |n| n.texte(p.customer).topic);
    let default = || default_template(kind, several, !topic.trim().is_empty());
    let t = match n {
        Some(n) => store
            .signup_mail_live(n.id, kind, default)
            .await
            .unwrap_or_else(default),
        None => default(),
    };
    // No signup page, no way back to it: blocks that link there are left out.
    let mut t = t;
    if !p.customer.signup_page
        && let Some(blocks) = t.blocks.as_mut()
    {
        blocks.retain(|b| {
            !serde_json::to_string(b).is_ok_and(|json| json.contains(SIGNUP_LINK.code))
        });
    }
    let values = Values {
        customer: p.sender.into(),
        newsletter: n.map(newsletter_name).unwrap_or_default(),
        topic: topic.clone(),
        signup_link: format!("{}/anmelden", p.base.trim_end_matches('/')),
        ..Values::default()
    };
    render_page(
        &t,
        &values,
        &crate::mail_blocks::Context::new(p.customer.farbe()),
    )
}

/// The page after signing up for several newsletters at once (fixed text).
pub fn reader_page_several(p: &PageInput<'_>) -> Page {
    let values = Values {
        customer: p.sender.into(),
        ..Values::default()
    };
    render_page(
        &pending_several(),
        &values,
        &crate::mail_blocks::Context::new(p.customer.farbe()),
    )
}

// ------------------------------------------------------------------------------------------------- administration

/// Answer to an old client that still sends mail texts with a tag.
pub const MOVED: &str = "Tags haben keine eigenen Mail-Texte mehr; Einträge bekommen die Standard-Bestätigung. \
                         Bestätigungs- und Willkommens-Mail ändern Sie je Newsletter unter „Mails an Leser“.";

/// Where all links of a test mail lead.
pub const TEST_PAGE: &str = "/test-mail";

/// The page behind the links of a test mail: nothing happened, nobody was signed up.
pub async fn test_page() -> axum::response::Html<&'static str> {
    axum::response::Html(
        "<!doctype html><html lang=\"de\"><head><meta charset=\"utf-8\">\
         <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\
         <meta name=\"robots\" content=\"noindex\"><title>Test-Mail</title>\
         <link rel=\"stylesheet\" href=\"/test-mail.css\"></head><body><main><h1>Das war eine Test-Mail</h1>\
         <p>Dieser Link funktioniert nur in der echten Mail. Hier ist nichts passiert: niemand wurde angemeldet, \
         bestätigt oder abgemeldet.</p><p>Sie können dieses Fenster schließen.</p></main></body></html>",
    )
}

/// Style of the test page (the content security policy allows no inline styles).
pub async fn test_page_css() -> impl axum::response::IntoResponse {
    (
        [(axum::http::header::CONTENT_TYPE, "text/css; charset=utf-8")],
        ":root{color-scheme:light dark;font-family:system-ui,-apple-system,\"Segoe UI\",sans-serif}\
         body{margin:0;padding:3rem 1rem;background:#f6f7f9;color:#1d2329}\
         main{max-width:32rem;margin:0 auto;padding:1.5rem;border-radius:12px;background:#fff;\
         box-shadow:0 1px 3px rgb(0 0 0/.12)}h1{font-size:1.4rem;margin:0 0 .75rem}p{line-height:1.5;margin:.5rem 0}\
         @media (prefers-color-scheme:dark){body{background:#15181c;color:#e6e8eb}main{background:#1f2328}}",
    )
}

/// Values and footer for the preview and the test mail: real names, links to the page "Das war eine Test-Mail".
pub fn sample(
    customer: &Mandant,
    kind: Kind,
    sender: &str,
    newsletter: &Newsletter,
    topic: &str,
    public_url: &str,
) -> (Values, Footer) {
    let test = format!("{}{TEST_PAGE}?token=test", public_url.trim_end_matches('/'));
    let values = Values {
        customer: sender.into(),
        newsletter: newsletter_name(newsletter),
        topic: topic.into(),
        confirm_link: test.clone(),
        ..Values::default()
    };
    let values = Values {
        unsubscribe_link: test.clone(),
        signup_link: test.clone(),
        ..values
    };
    let footer = match kind {
        Kind::Confirm => confirm_footer(customer, sender, None),
        Kind::Welcome => welcome_footer(customer, sender, newsletter.liste(), test, vec![]),
        Kind::UnsubscribeLink => unsubscribe_link_footer(customer, sender),
        Kind::AlreadySubscribed => {
            welcome_footer(customer, sender, newsletter.liste(), test, vec![])
        }
        // Pages bring their frame in the reader app; they have no mail footer.
        _ => Footer::default(),
    };
    (values, footer)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn values() -> Values {
        Values {
            customer: "Beispielpraxis".into(),
            newsletter: "Patienteninfo".into(),
            tag: "Shop".into(),
            topic: "Neuigkeiten".into(),
            confirm_link: "https://n.example.test/bestaetigen?t=abc".into(),
            ..Values::default()
        }
    }

    #[test]
    fn defaults_are_valid_and_keep_the_old_wording() {
        for kind in [Kind::Confirm, Kind::Welcome] {
            for several in [false, true] {
                let t = default_template(kind, several, true);
                validate(kind, &t).unwrap_or_else(|e| panic!("{kind:?}: {e:?}"));
            }
        }
        let m = render(
            &default_template(Kind::Confirm, false, false),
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
            blocks: None,
        };
        let (field, msg) = validate(Kind::Confirm, &t("Hallo", None)).unwrap_err();
        assert_eq!(field, "text");
        // In words for people: the button "Bestätigungslink" puts it in.
        assert!(msg.contains("Bestätigungslink"), "{msg}");
        assert!(!msg.contains("{{"), "{msg}");
        let (field, msg) = validate(
            Kind::Confirm,
            &t("Link: {{confirm_link}}", Some("<p>ohne</p>")),
        )
        .unwrap_err();
        assert_eq!(field, "html");
        assert!(msg.contains("<a href=\"{{confirm_link}}\">"), "{msg}");
        let (_, msg) = validate(Kind::Confirm, &t("{{name}} {{confirm_link}}", None)).unwrap_err();
        // Quotes what was typed, lists the others by name.
        assert!(msg.contains("„{{name}}“"), "{msg}");
        assert!(
            msg.contains("Absender, Newsletter, Gültigkeit, Bestätigungslink"),
            "{msg}"
        );
        assert_eq!(msg.matches("{{").count(), 1, "{msg}");
        // The welcome mail has no confirmation link, and the topic only exists there.
        assert!(validate(Kind::Welcome, &t("Hallo {{topic}}", None)).is_ok());
        assert!(validate(Kind::Welcome, &t("{{confirm_link}}", None)).is_err());
        assert!(validate(Kind::Confirm, &t("{{topic}} {{confirm_link}}", None)).is_err());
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
            blocks: None,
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

    #[test]
    fn every_kind_round_trips_and_pages_are_marked() {
        // Card 336C5489: the system mail "Neuer Abmelde-Link" and four confirmation pages join the signup mails.
        for kind in Kind::ALL {
            assert_eq!(Kind::parse(kind.key()), Some(kind));
            assert!(kind.key().len() <= 20, "{kind:?} fits the column");
        }
        let pages: Vec<Kind> = Kind::ALL.into_iter().filter(|k| k.is_page()).collect();
        assert_eq!(
            pages,
            vec![
                Kind::PagePending,
                Kind::PageConfirmed,
                Kind::PageUnsubscribed,
                Kind::PageLinkExpired
            ]
        );
        assert_eq!(Kind::PageConfirmed.label(), "Anmeldung bestätigt");
        assert_eq!(Kind::UnsubscribeLink.label(), "Neuer Abmelde-Link");
        assert_eq!(Kind::UnsubscribeLink.section(), "system");
        assert_eq!(Kind::Welcome.section(), "signup");
        assert_eq!(Kind::PagePending.section(), "pages");
    }

    #[test]
    fn page_defaults_are_blocks_without_html_and_valid() {
        for kind in Kind::ALL.into_iter().filter(|k| k.is_page()) {
            for several in [false, true] {
                let t = default_template(kind, several, true);
                assert!(t.html.is_none(), "{kind:?}");
                assert!(t.blocks.as_ref().is_some_and(|b| !b.is_empty()), "{kind:?}");
                validate(kind, &t).unwrap_or_else(|e| panic!("{kind:?}: {e:?}"));
            }
        }
        // A page takes no HTML of its own: it runs on the newsletter's address.
        let mut t = default_template(Kind::PageConfirmed, false, false);
        t.html = Some("<script>alert(1)</script>".into());
        assert_eq!(validate(Kind::PageConfirmed, &t).unwrap_err().0, "html");
        // Nor a page without blocks.
        let mut t = default_template(Kind::PageConfirmed, false, false);
        t.blocks = None;
        assert_eq!(validate(Kind::PageConfirmed, &t).unwrap_err().0, "blocks");
    }

    #[test]
    fn page_is_rendered_with_placeholders_escaped() {
        let t = default_template(Kind::PageConfirmed, true, true);
        let v = Values {
            newsletter: "A & B".into(),
            ..values()
        };
        let p = render_page(&t, &v, &crate::mail_blocks::Context::new("#0054a3"));
        assert_eq!(p.title, "Sie sind angemeldet");
        assert!(p.html.contains("„A &amp; B“"), "{}", p.html);
        assert!(p.html.contains("mit Neuigkeiten"), "{}", p.html);
        assert!(!p.html.contains("{{"), "{}", p.html);
        // The expired link leads back to the signup page.
        let t = default_template(Kind::PageLinkExpired, false, false);
        let v = Values {
            signup_link: "https://n.example.test/anmelden".into(),
            ..values()
        };
        let p = render_page(&t, &v, &crate::mail_blocks::Context::new("#0054a3"));
        assert!(
            p.html.contains("href=\"https://n.example.test/anmelden\""),
            "{}",
            p.html
        );
        assert!(p.html.contains("7 Tage"), "{}", p.html);
    }

    #[test]
    fn unsubscribe_link_mail_needs_its_link() {
        let t = default_template(Kind::UnsubscribeLink, false, false);
        validate(Kind::UnsubscribeLink, &t).unwrap();
        let m = render(
            &t,
            &Values {
                unsubscribe_link: "https://n.example.test/abmelden?token=x".into(),
                ..values()
            },
            &Footer::default(),
            "a@example.test",
        );
        assert_eq!(m.subject, "Vom Newsletter abmelden");
        assert!(
            m.body.contains("https://n.example.test/abmelden?token=x"),
            "{}",
            m.body
        );
        let broken = Template {
            text: "Hallo".into(),
            ..t
        };
        let (field, msg) = validate(Kind::UnsubscribeLink, &broken).unwrap_err();
        assert_eq!(field, "text");
        assert!(
            msg.contains("Abmeldelink") && msg.contains("niemand abmelden"),
            "{msg}"
        );
    }
}
