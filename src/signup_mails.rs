//! Signup mails (card DD603CB1, concept `docs/konzept/signup-mails.md`): the confirmation and welcome mail of each
//! newsletter. Tags have no mail of their own (Lino 20.12., question 8; card 2C527233); `tag_confirm` only serves
//! entries that were still waiting when that changed. One function builds preview, test mail and the real mail, so what
//! the administration shows is what readers get. Texts are templates with placeholders; the confirmation link, the
//! unsubscribe or "Austragen" link, imprint and privacy policy are fixed parts the program adds or demands.
//!
//! A change is saved as a draft first. Readers get it only after a test mail of exactly that draft and "publish";
//! "back to default" removes the own version. Earlier published versions stay in `signup_mail_versions`.

use crate::abos::Newsletter;
use crate::customer::{Contact, Customer};
use crate::mail_blocks::{Block, FrameValues, INK, Part};
use crate::mail_blocks::{TopLogo, top_logo};
use crate::mailer::Mail;
use crate::store::{Store, StoreError, confirm_ttl};
use crate::util::html_escape;
use chrono::{DateTime, NaiveDateTime, Utc};
use serde::Serialize;
use std::collections::HashMap;

pub mod installation;
pub mod team;
pub use installation::account_mail;
pub use team::TeamValues;
pub mod service;
pub mod states;
pub use states::own_pages;

/// Which mail or page (card 336C5489 added the system mail and the confirmation pages, "Mails an Leser").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Confirm,
    Welcome,
    /// "Neuer Abmelde-Link": the mail a reader asks for on the unsubscribe page.
    UnsubscribeLink,
    /// "Schon angemeldet": a confirmed subscriber signs up again, maybe with a new tag.
    AlreadySubscribed,
    /// The signup page itself (card E2A85267): blocks above and below the form, which is a block of its own.
    PageSignup,
    /// Page after signing up: please confirm in the mail.
    PagePending,
    /// Page after the confirmation link.
    PageConfirmed,
    /// Page after unsubscribing.
    PageUnsubscribed,
    /// Page for a confirmation link that expired or is unknown.
    PageLinkExpired,
    /// The other states of the reader pages (`states`).
    PagePendingSeveral,
    PageSignedUp,
    PageConfirm,
    PageAlready,
    PageUnsubscribe,
    PageUnsubscribeRequest,
    PageUnsubscribeRequested,
    PageUnsubscribeInvalid,
    PageClosed,
    PageBusy,
    PageBusyUnsubscribe,
    PageError,
    PageNotFound,
    PageTagConfirm,
    PageTagConfirmed,
    PageTagLeave,
    PageTagLeft,
    PageTagInvalid,
    /// Notice to a person who already has an account and now gets access to this customer too.
    AccessNotice,
    /// Invitation of a person to the administration; one for all newsletters of a customer.
    Invitation,
    /// Report to the people of a newsletter after sending.
    SendReport,
    /// Mails about sign-in and accounts (`installation`): one for the whole installation.
    SignInReset,
    SignInRecovery,
    SignInCode,
    NewDevice,
    AccountLocked,
    AddressConfirm,
    AddressChanged,
    DeleteCode,
    SenderProbe,
    ServerTest,
    /// Pages of the installation (`installation`): behind links of a deleted newsletter or of a test mail, and
    /// answers to a form without JavaScript where no newsletter can be told.
    PageListGone,
    PageFormGone,
    PageFormFailed,
    PageTestMail,
    /// Answers to a form sent without JavaScript; once per customer.
    PageFormLimit,
    PageFormPartial,
}

/// Written out as its key, so lists, MCP and the database name a kind alike.
impl Serialize for Kind {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.key())
    }
}

impl Kind {
    /// Every kind, in the order of the page "Mails an Leser".
    pub const ALL: [Kind; 46] = [
        Kind::Confirm,
        Kind::Welcome,
        Kind::UnsubscribeLink,
        Kind::AlreadySubscribed,
        Kind::PageSignup,
        Kind::PagePending,
        Kind::PageConfirmed,
        Kind::PageUnsubscribed,
        Kind::PageLinkExpired,
        Kind::PagePendingSeveral,
        Kind::PageSignedUp,
        Kind::PageConfirm,
        Kind::PageAlready,
        Kind::PageUnsubscribe,
        Kind::PageUnsubscribeRequest,
        Kind::PageUnsubscribeRequested,
        Kind::PageUnsubscribeInvalid,
        Kind::PageClosed,
        Kind::PageBusy,
        Kind::PageBusyUnsubscribe,
        Kind::PageError,
        Kind::PageNotFound,
        Kind::PageTagConfirm,
        Kind::PageTagConfirmed,
        Kind::PageTagLeave,
        Kind::PageTagLeft,
        Kind::PageTagInvalid,
        Kind::Invitation,
        Kind::AccessNotice,
        Kind::SendReport,
        Kind::PageFormLimit,
        Kind::PageFormPartial,
        Kind::SignInReset,
        Kind::SignInRecovery,
        Kind::SignInCode,
        Kind::NewDevice,
        Kind::AccountLocked,
        Kind::AddressConfirm,
        Kind::AddressChanged,
        Kind::DeleteCode,
        Kind::SenderProbe,
        Kind::ServerTest,
        Kind::PageListGone,
        Kind::PageFormGone,
        Kind::PageFormFailed,
        Kind::PageTestMail,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Kind::Confirm => "confirm",
            Kind::Welcome => "welcome",
            Kind::UnsubscribeLink => "unsubscribe_link",
            Kind::AlreadySubscribed => "already_subscribed",
            Kind::PageSignup => "page_signup",
            Kind::PagePending => "page_pending",
            Kind::PageConfirmed => "page_confirmed",
            Kind::PageUnsubscribed => "page_unsubscribed",
            Kind::PageLinkExpired => "page_link_expired",
            Kind::PagePendingSeveral => "page_pending_all",
            Kind::PageSignedUp => "page_signed_up",
            Kind::PageConfirm => "page_confirm",
            Kind::PageAlready => "page_already",
            Kind::PageUnsubscribe => "page_unsub",
            Kind::PageUnsubscribeRequest => "page_unsub_request",
            Kind::PageUnsubscribeRequested => "page_unsub_sent",
            Kind::PageUnsubscribeInvalid => "page_unsub_invalid",
            Kind::PageClosed => "page_closed",
            Kind::PageBusy => "page_busy",
            Kind::PageBusyUnsubscribe => "page_busy_unsub",
            Kind::PageError => "page_error",
            Kind::PageNotFound => "page_not_found",
            Kind::PageTagConfirm => "page_tag_confirm",
            Kind::PageTagConfirmed => "page_tag_confirmed",
            Kind::PageTagLeave => "page_tag_leave",
            Kind::PageTagLeft => "page_tag_left",
            Kind::PageTagInvalid => "page_tag_invalid",
            Kind::AccessNotice => "access_notice",
            Kind::Invitation => "invitation",
            Kind::SendReport => "send_report",
            Kind::SignInReset => "signin_reset",
            Kind::SignInRecovery => "signin_recovery",
            Kind::SignInCode => "signin_code",
            Kind::NewDevice => "new_device",
            Kind::AccountLocked => "account_locked",
            Kind::AddressConfirm => "address_confirm",
            Kind::AddressChanged => "address_changed",
            Kind::DeleteCode => "delete_code",
            Kind::SenderProbe => "sender_probe",
            Kind::ServerTest => "server_test",
            Kind::PageListGone => "page_list_gone",
            Kind::PageFormGone => "page_form_gone",
            Kind::PageFormFailed => "page_form_failed",
            Kind::PageTestMail => "page_test_mail",
            Kind::PageFormLimit => "page_form_limit",
            Kind::PageFormPartial => "page_form_partial",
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
            Kind::PageSignup => "Anmeldeseite",
            Kind::PagePending => "Bitte bestätigen",
            Kind::PageConfirmed => "Anmeldung bestätigt",
            Kind::PageUnsubscribed => "Abgemeldet",
            Kind::PageLinkExpired => "Link abgelaufen",
            Kind::PagePendingSeveral => "Bitte bestätigen (mehrere Newsletter)",
            Kind::PageSignedUp => "Sofort angemeldet",
            Kind::PageConfirm => "Anmeldung bestätigen",
            Kind::PageAlready => "Bereits angemeldet",
            Kind::PageUnsubscribe => "Abmelden",
            Kind::PageUnsubscribeRequest => "Abmelde-Link anfordern",
            Kind::PageUnsubscribeRequested => "Abmelde-Link unterwegs",
            Kind::PageUnsubscribeInvalid => "Abmelde-Link ungültig",
            Kind::PageClosed => "Keine Anmeldung möglich",
            Kind::PageBusy => "Zu viele Anmeldungen",
            Kind::PageBusyUnsubscribe => "Zu viele Abmelde-Anfragen",
            Kind::PageError => "Störung",
            Kind::PageNotFound => "Seite nicht gefunden",
            Kind::PageTagConfirm => "Vormerkung bestätigen",
            Kind::PageTagConfirmed => "Vormerkung bestätigt",
            Kind::PageTagLeave => "Vormerkung austragen",
            Kind::PageTagLeft => "Vormerkung ausgetragen",
            Kind::PageTagInvalid => "Vormerk-Link ungültig",
            Kind::AccessNotice => "Hinweis bei vorhandenem Konto",
            Kind::Invitation => "Einladung",
            Kind::SendReport => "Versandbericht",
            Kind::SignInReset => "Zugang zurücksetzen",
            Kind::SignInRecovery => "Passwort vergessen",
            Kind::SignInCode => "Anmelde-Code",
            Kind::NewDevice => "Neue Anmeldung",
            Kind::AccountLocked => "Anmeldung gesperrt",
            Kind::AddressConfirm => "Neue Anmelde-Adresse bestätigen",
            Kind::AddressChanged => "Anmelde-Adresse geändert",
            Kind::DeleteCode => "Code zum Löschen",
            Kind::SenderProbe => "Test-Mail eines Absenders",
            Kind::ServerTest => "Test-Mail eines Mailservers",
            Kind::PageListGone => "Newsletter gibt es nicht mehr",
            Kind::PageFormGone => "Formular gibt es nicht mehr",
            Kind::PageFormFailed => "Formular: Störung",
            Kind::PageTestMail => "Link aus einer Test-Mail",
            Kind::PageFormLimit => "Formular: zu viele Versuche",
            Kind::PageFormPartial => "Formular: nicht angekommen",
        }
    }

    /// A page readers see in the browser (no HTML of its own, "Vorschau" instead of a test mail).
    pub fn is_page(self) -> bool {
        matches!(
            self,
            Kind::PageSignup
                | Kind::PagePending
                | Kind::PageConfirmed
                | Kind::PageUnsubscribed
                | Kind::PageLinkExpired
                | Kind::PageListGone
                | Kind::PageFormGone
                | Kind::PageFormFailed
                | Kind::PageTestMail
        ) || self.is_state()
            || self.is_plain_page()
    }

    /// A page that exists once per customer and stands for one state of the reader app (`states`).
    pub fn is_state(self) -> bool {
        matches!(
            self,
            Kind::PagePendingSeveral
                | Kind::PageSignedUp
                | Kind::PageConfirm
                | Kind::PageAlready
                | Kind::PageUnsubscribe
                | Kind::PageUnsubscribeRequest
                | Kind::PageUnsubscribeRequested
                | Kind::PageUnsubscribeInvalid
                | Kind::PageClosed
                | Kind::PageBusy
                | Kind::PageBusyUnsubscribe
                | Kind::PageError
                | Kind::PageNotFound
                | Kind::PageTagConfirm
                | Kind::PageTagConfirmed
                | Kind::PageTagLeave
                | Kind::PageTagLeft
                | Kind::PageTagInvalid
        )
    }

    /// Belongs to no newsletter: one version for the whole installation, edited by who manages all newsletters.
    pub fn is_installation(self) -> bool {
        self.is_account()
            || matches!(
                self,
                Kind::PageListGone | Kind::PageFormGone | Kind::PageFormFailed | Kind::PageTestMail
            )
    }

    /// A mail about sign-in and accounts (`installation`).
    pub fn is_account(self) -> bool {
        matches!(
            self,
            Kind::SignInReset
                | Kind::SignInRecovery
                | Kind::SignInCode
                | Kind::NewDevice
                | Kind::AccountLocked
                | Kind::AddressConfirm
                | Kind::AddressChanged
                | Kind::DeleteCode
                | Kind::SenderProbe
                | Kind::ServerTest
        )
    }

    /// A page only the server shows, never the reader app.
    pub fn is_plain_page(self) -> bool {
        matches!(
            self,
            Kind::PageListGone
                | Kind::PageFormGone
                | Kind::PageFormFailed
                | Kind::PageTestMail
                | Kind::PageFormLimit
                | Kind::PageFormPartial
        )
    }

    /// A mail to people who work with the newsletter, not to readers (`team`).
    pub fn is_team(self) -> bool {
        matches!(
            self,
            Kind::Invitation | Kind::SendReport | Kind::AccessNotice
        ) || self.is_account()
    }

    /// Section of the page "Mails an Leser": signup, system, pages or team.
    pub fn section(self) -> &'static str {
        match self {
            Kind::Confirm | Kind::Welcome => "signup",
            Kind::UnsubscribeLink | Kind::AlreadySubscribed => "system",
            Kind::Invitation | Kind::SendReport | Kind::AccessNotice => "team",
            k if k.is_account() => "account",
            k if k.is_installation() => "installation",
            k if k.is_state() || k.is_plain_page() => "states",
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
const DELETION_NOTE: Placeholder = Placeholder {
    code: "{{deletion_note}}",
    label: "Löschhinweis",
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
        Kind::Confirm => vec![
            CUSTOMER,
            NEWSLETTER,
            VALID_DAYS,
            DELETION_NOTE,
            CONFIRM_LINK,
        ],
        Kind::Welcome => vec![CUSTOMER, NEWSLETTER, TOPIC, UNSUBSCRIBE_LINK],
        Kind::UnsubscribeLink => vec![CUSTOMER, NEWSLETTER, UNSUBSCRIBE_LINK],
        Kind::AlreadySubscribed => vec![CUSTOMER, NEWSLETTER, TOPIC, UNSUBSCRIBE_LINK],
        Kind::PageSignup => vec![CUSTOMER, NEWSLETTER, TOPIC],
        Kind::PagePending => vec![CUSTOMER, NEWSLETTER, VALID_DAYS],
        Kind::PageConfirmed => vec![CUSTOMER, NEWSLETTER, TOPIC],
        Kind::PageUnsubscribed => vec![CUSTOMER, NEWSLETTER, SIGNUP_LINK],
        Kind::PageLinkExpired => vec![CUSTOMER, NEWSLETTER, VALID_DAYS, SIGNUP_LINK],
        Kind::Invitation => vec![CUSTOMER, team::SETUP_LINK, team::VALID_FOR],
        Kind::AccessNotice => vec![CUSTOMER, team::ADMIN_LINK],
        Kind::PageTagConfirm | Kind::PageTagLeave => vec![CUSTOMER, TAG],
        Kind::PageTagConfirmed | Kind::PageTagLeft | Kind::PageTagInvalid => vec![CUSTOMER],
        Kind::PageSignedUp => vec![CUSTOMER, NEWSLETTER, TOPIC],
        Kind::PagePendingSeveral => vec![CUSTOMER, VALID_DAYS],
        k if k.is_account() => installation::placeholders(k),
        Kind::PageFormPartial => vec![CUSTOMER, NEWSLETTER, SIGNUP_LINK],
        Kind::SendReport => vec![
            CUSTOMER,
            team::CAMPAIGN,
            team::SENT,
            team::SKIPPED,
            team::FAILED,
            team::UNREACHABLE,
            team::REPORT_LINK,
        ],
        _ => vec![CUSTOMER, NEWSLETTER],
    }
}

/// The fixed parts in words, for the administration and the assistant.
pub fn fixed_parts(kind: Kind) -> &'static str {
    match kind {
        Kind::Confirm => "Bestätigungslink (Platzhalter Pflicht)",
        Kind::Invitation => "Einrichtungslink (Platzhalter Pflicht)",
        Kind::AccessNotice => "Link zur Verwaltung (Platzhalter Pflicht)",
        Kind::Welcome => "Abmeldelink, Kontaktdaten, Impressum und Datenschutz im Fuß",
        Kind::UnsubscribeLink => {
            "Abmeldelink (Platzhalter Pflicht), Kontaktdaten, Impressum und Datenschutz im Fuß"
        }
        Kind::AlreadySubscribed => "Abmeldelink, Kontaktdaten, Impressum und Datenschutz im Fuß",
        Kind::PageSignup => {
            "Anmeldeformular (alle Texte änderbar, verschiebbar, nicht löschbar) mit Sicherheitsprüfung"
        }
        _ => "",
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
        if t.blocks
            .as_ref()
            .is_none_or(|b| b.iter().all(|b| matches!(b, Block::Page { .. })))
        {
            return Err(("blocks", "Bitte mindestens einen Baustein einfügen.".into()));
        }
    }
    let forms = t.blocks.as_deref().map_or(0, |b| {
        b.iter().filter(|b| matches!(b, Block::Form { .. })).count()
    });
    if kind == Kind::PageSignup && forms != 1 {
        return Err((
            "blocks",
            "Die Anmeldeseite braucht genau ein Anmeldeformular.".into(),
        ));
    }
    if kind.is_state() {
        let parts = |blocks: Option<&[Block]>| -> Vec<(bool, bool, bool)> {
            blocks
                .unwrap_or_default()
                .iter()
                .filter_map(|b| match b {
                    Block::Controls {
                        email_label,
                        button,
                        second_button,
                        ..
                    } => Some((
                        email_label.is_some(),
                        button.is_some(),
                        second_button.is_some(),
                    )),
                    _ => None,
                })
                .collect()
        };
        let usual = default_template(kind, false, false);
        if parts(t.blocks.as_deref()) != parts(usual.blocks.as_deref()) {
            return Err((
                "blocks",
                "Die Knöpfe und Felder dieser Seite gehören dazu: Sie lassen sich verschieben und beschriften, \
                 aber nicht entfernen oder ersetzen."
                    .into(),
            ));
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
    for p in known
        .iter()
        .filter(|p| p.required && footer_link(kind) != Some(p.code))
    {
        let (why, example) = if p.code == UNSUBSCRIBE_LINK.code {
            ("Ohne ihn kann sich niemand abmelden.", "Abmelden")
        } else if p.code == team::ADMIN_LINK.code {
            ("Ohne ihn findet niemand zur Verwaltung.", "Zur Verwaltung")
        } else if p.code == team::SETUP_LINK.code {
            (
                "Ohne ihn kann sich niemand anmelden.",
                "Anmeldung einrichten",
            )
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
        // The HTML of a mail of blocks is checked below, on the mail as it goes out.
        if let Some(html) = t.html.as_deref()
            && !t.blocks.as_deref().is_some_and(is_whole)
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
    // A mail of blocks only goes out as built from them: every link has to be in that, in HTML and in text.
    if let Some(blocks) = t.blocks.as_deref().filter(|b| is_whole(b)) {
        let v = Values {
            confirm_link: CONFIRM_LINK.code.into(),
            unsubscribe_link: UNSUBSCRIBE_LINK.code.into(),
            ..Default::default()
        };
        let footer = Footer {
            link: footer_link(kind).map(|code| ("Abmelden".into(), code.into())),
            ..Footer::default()
        };
        let (html, _) = whole_html(blocks, &v, &footer, "#000000", &mut as_sent);
        let text = render(t, &v, &footer, "#000000", "").body;
        for p in known.iter().filter(|p| p.required) {
            let why = if p.code == UNSUBSCRIBE_LINK.code {
                "Ohne ihn kann sich niemand abmelden."
            } else if p.code == team::ADMIN_LINK.code {
                "Ohne ihn findet niemand zur Verwaltung."
            } else if p.code == team::SETUP_LINK.code {
                "Ohne ihn kann sich niemand anmelden."
            } else if p.code == installation::CODE.code {
                "Ohne ihn kann niemand den Code eingeben."
            } else if p.code == installation::ADDRESS_LINK.code {
                "Ohne ihn lässt sich die Adresse nicht bestätigen."
            } else {
                "Ohne ihn kann niemand bestätigen."
            };
            if !html.contains(p.code) {
                return Err((
                    "blocks",
                    format!(
                        "Der {} fehlt in der Mail. {why} Fügen Sie ihn als Link eines Knopfs oder in eine Zeile ein.",
                        p.label
                    ),
                ));
            }
            if !text.contains(p.code) {
                return Err((
                    "text",
                    format!("Der {} fehlt in der Textfassung. {why}", p.label),
                ));
            }
        }
    }
    Ok(())
}

/// The link the footer of this mail brings by itself; a footer line of one's own has to keep it somewhere.
pub fn footer_link(kind: Kind) -> Option<&'static str> {
    matches!(kind, Kind::Welcome | Kind::AlreadySubscribed).then_some(UNSUBSCRIBE_LINK.code)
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

/// The sentence after which the confirmation mail says when the address goes.
const DO_NOTHING: &str = "Dann tun Sie einfach nichts.";

/// The default confirmation mail of a newsletter with deletion periods: it says when the address goes. As a
/// placeholder, so that an own text made from it says nothing once the periods are switched off.
pub(crate) fn with_deletion_note(mut t: Template) -> Template {
    let note = format!("{DO_NOTHING} {}", DELETION_NOTE.code);
    for b in t.blocks.iter_mut().flatten() {
        if let Block::Text { text, .. } = b {
            *text = text.replace(DO_NOTHING, &note);
        }
    }
    t.text = t.text.replace(DO_NOTHING, &note);
    t
}

/// The program's default: one bold line with the point, one or two short sentences, one button, then the note.
pub fn default_template(kind: Kind, several: bool, has_topic: bool) -> Template {
    let topic = if has_topic { " mit {{topic}}" } else { "" };
    let what = if several {
        "„{{newsletter}}“"
    } else {
        "unseren Newsletter"
    };
    if kind.is_state() {
        return states::default_template(kind, several, has_topic);
    }
    match kind {
        Kind::Invitation | Kind::SendReport | Kind::AccessNotice => team::default_template(kind),
        k if k.is_account() => installation::mail_template(k),
        k if k.is_plain_page() => installation::page_template(k),
        Kind::Confirm => mail(
            if several {
                "Bitte bestätigen Sie Ihre Anmeldung: {{newsletter}}"
            } else {
                "Bitte bestätigen Sie Ihre Newsletter-Anmeldung"
            },
            vec![
                heading_block("Fast geschafft!"),
                text_block(&format!(
                    "Ein Klick, und Sie erhalten {} von {{{{customer}}}}.",
                    if several {
                        "„{{newsletter}}“"
                    } else {
                        "den Newsletter"
                    }
                )),
                button_block("Anmeldung bestätigen", CONFIRM_LINK.code),
                text_block(
                    "Der Link gilt {{valid_days}}. Nicht angemeldet? Dann tun Sie einfach nichts.",
                ),
            ],
        ),
        Kind::Welcome => mail(
            if several {
                "Willkommen: {{newsletter}}"
            } else {
                "Willkommen beim Newsletter von {{customer}}"
            },
            vec![
                heading_block("Schön, dass Sie dabei sind!"),
                text_block(&format!(
                    "Ihre Anmeldung ist bestätigt. Ab jetzt erhalten Sie {what}{topic}."
                )),
            ],
        ),
        // With several newsletters `{{unsubscribe_link}}` becomes one button per subscribed newsletter.
        Kind::UnsubscribeLink => mail(
            "Vom Newsletter abmelden",
            vec![
                heading_block("Ihr Abmeldelink"),
                text_block("Mit einem Klick melden Sie sich ab."),
                if several {
                    text_block(UNSUBSCRIBE_LINK.code)
                } else {
                    button_block("Abmelden", UNSUBSCRIBE_LINK.code)
                },
                text_block("Sie möchten weiterlesen? Dann tun Sie einfach nichts."),
            ],
        ),
        // `{{topic}}` is the display name of the tag the person has just been added to.
        Kind::AlreadySubscribed => mail(
            "Sie sind bereits angemeldet",
            vec![
                heading_block("Alles gut, Sie sind dabei!"),
                text_block(&if has_topic {
                    "Sie sind bereits angemeldet und erhalten jetzt zusätzlich Informationen zu {{topic}}."
                        .to_string()
                } else if several {
                    format!("Sie sind bereits angemeldet. Für {what} müssen Sie nichts weiter tun.")
                } else {
                    "Sie sind bereits angemeldet. Sie müssen nichts weiter tun.".to_string()
                }),
                text_block("Nicht selbst eingetragen? Dann ignorieren Sie diese E-Mail einfach."),
            ],
        ),
        Kind::PageSignup => page(
            "Newsletter",
            vec![
                text_block(
                    "Möchten Sie Neuigkeiten von uns per E-Mail erhalten? Dann tragen Sie sich hier ein.",
                ),
                Block::Form {
                    email_label: "Ihre E-Mail-Adresse".into(),
                    email_placeholder: String::new(),
                    button_label: "Anmelden".into(),
                    consent_text: "Ich möchte den Newsletter von {{customer}} per E-Mail erhalten.".into(),
                    consent_hint: String::new(),
                    choice_title: String::new(),
                    choice_more: String::new(),
                    choice_hint: String::new(),
                },
            ],
        ),
        Kind::PagePending => page(
            "Bitte prüfen Sie Ihr Postfach",
            vec![
                text_block(&format!(
                    "Bestätigen Sie Ihre Anmeldung mit dem Link in unserer E-Mail. Dann erhalten Sie {what}."
                )),
                Block::Note {
                    text: "Nichts angekommen? Schauen Sie im Spam-Ordner nach. Der Link gilt {{valid_days}}. \
                           Wer schon angemeldet ist, muss nichts weiter tun."
                        .into(), look: Default::default(),},
            ],
        ),
        Kind::PageConfirmed => page(
            "Sie sind angemeldet",
            vec![
                text_block(&format!(
                    "Schön, dass Sie dabei sind! Ab jetzt erhalten Sie {what}{topic}."
                )),
                Block::Note {
                    text: "Abmelden geht jederzeit über den Link in jeder E-Mail.".into(), look: Default::default(),},
            ],
        ),
        Kind::PageUnsubscribed => page(
            "Sie sind abgemeldet",
            vec![
                text_block(if several {
                    "Von „{{newsletter}}“ bekommen Sie keine E-Mails mehr."
                } else {
                    "Sie erhalten keinen Newsletter mehr von uns."
                }),
                text_block("Doch wieder dabei sein? [Neu anmelden]({{signup_link}})"),
            ],
        ),
        Kind::PageLinkExpired => page(
            "Dieser Link ist nicht mehr gültig",
            vec![
                text_block("Schon bestätigt? Dann ist alles erledigt."),
                text_block(
                    "Sonst ist der Link abgelaufen (er gilt {{valid_days}}) oder durch eine neuere E-Mail \
                     ersetzt. Melden Sie sich einfach noch einmal an.",
                ),
                button_block("Zur Anmeldung", SIGNUP_LINK.code),
            ],
        ),
        _ => states::default_template(kind, several, has_topic),
    }
}

/// A mail template: blocks, their HTML and their text.
fn mail(subject: &str, blocks: Vec<Block>) -> Template {
    Template {
        subject: subject.into(),
        text: crate::mail_blocks::render_text(&blocks),
        html: Some(crate::mail_blocks::render_html(
            &blocks,
            &crate::mail_blocks::Context::new(crate::customer::DEFAULT_COLOR),
        )),
        blocks: Some(blocks),
    }
}

fn heading_block(text: &str) -> Block {
    Block::Heading {
        text: text.into(),
        align: crate::mail_blocks::Align::Left,
        look: Default::default(),
    }
}

fn button_block(label: &str, url: &str) -> Block {
    Block::Button {
        label: label.into(),
        url: url.into(),
        align: crate::mail_blocks::Align::Left,
        fill: Default::default(),
        radius: Default::default(),
        padding: Default::default(),
        look: Default::default(),
    }
}

fn text_block(text: &str) -> Block {
    Block::Text {
        text: text.into(),
        align: crate::mail_blocks::Align::Left,
        look: Default::default(),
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
                       {{valid_days}} gültig. Für Newsletter, für die Sie schon angemeldet sind, müssen Sie \
                       nichts weiter tun."
                    .into(), look: Default::default(),},
        ],
    )
}

/// A page as readers get it: heading and HTML for the reader frame, placeholders filled.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Page {
    pub title: String,
    pub html: String,
    /// Set when the blocks are the whole page: the reader app then adds no logo and no footer of its own.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub whole: Option<WholePage>,
    /// The words of the buttons and fields of a state page; the reader app puts them after `html`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub controls: Option<ControlWords>,
    /// The HTML below them.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub after: String,
}

/// See `Block::Controls`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct ControlWords {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub waiting: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub prompt: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub email_label: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub button: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub alternative: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub second_button: Option<String>,
}

/// What a page of blocks only has around and between its HTML.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct WholePage {
    /// The logo above the title, while its block stands first.
    pub top: Option<PageTop>,
    /// The list of other newsletters and the HTML below it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub others: Option<OtherNewsletters>,
    pub after: String,
}

/// Without a logo the sender's name stands there, as on every page.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct PageTop {
    pub logo: Option<PageLogo>,
    pub align: Option<crate::mail_blocks::Align>,
    pub link: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct OtherNewsletters {
    pub title: String,
    pub button: String,
    pub done: String,
}

/// The settings behind the logo and footer blocks of a page.
#[derive(Debug, Clone, Default)]
pub struct PageSettings {
    pub ctx: crate::mail_blocks::Context,
    pub logo: Option<PageLogo>,
}

/// Splits a page of blocks only: what stands above its title, and the rest. `None`: the usual frame goes around.
fn whole_page<'a>(blocks: &'a [Block], p: &PageSettings) -> Option<(WholePage, &'a [Block])> {
    if !is_whole(blocks) {
        return None;
    }
    let rest = match blocks {
        [Block::Page { .. }, rest @ ..] => rest,
        all => all,
    };
    let Some((
        Block::Logo {
            media,
            width,
            align,
            link,
            ..
        },
        below,
    )) = rest.split_first()
    else {
        return Some((WholePage::default(), rest));
    };
    let own = p.ctx.images.get(media).map(|r| PageLogo {
        src: r.link.clone(),
        alt: r.alt.clone(),
        width: r.width,
        height: r.height,
        dark_src: None,
    });
    let logo = own.or_else(|| p.logo.clone()).map(|mut logo| {
        (logo.width, logo.height) = crate::mail_blocks::logo_box((logo.width, logo.height), *width);
        logo
    });
    let top = PageTop {
        logo,
        align: *align,
        link: link.trim().to_string(),
    };
    Some((
        WholePage {
            top: Some(top),
            ..Default::default()
        },
        below,
    ))
}

pub fn render_page(t: &Template, v: &Values, p: &PageSettings) -> Page {
    let html = |b: &[Block]| fill(&crate::mail_blocks::render_page(b, &p.ctx), v, true);
    let title = fill(&t.subject, v, false);
    let blocks = t.blocks.as_deref().unwrap_or_default();
    let (whole, rest) = match whole_page(blocks, p) {
        Some((whole, rest)) => (Some(whole), rest),
        None => (None, blocks),
    };
    if let Some(at) = rest
        .iter()
        .position(|b| matches!(b, Block::Controls { .. }))
        && let Block::Controls {
            waiting,
            prompt,
            email_label,
            button,
            alternative,
            second_button,
        } = &rest[at]
    {
        let word = |w: &Option<String>| w.as_ref().map(|w| fill(w.trim(), v, false));
        return Page {
            title,
            html: html(&rest[..at]),
            controls: Some(ControlWords {
                waiting: word(waiting),
                prompt: word(prompt),
                email_label: word(email_label),
                button: word(button),
                alternative: word(alternative),
                second_button: word(second_button),
            }),
            after: html(&rest[at + 1..]),
            whole,
        };
    }
    let Some(mut whole) = whole else {
        return Page {
            title,
            html: html(blocks),
            whole: None,
            controls: None,
            after: String::new(),
        };
    };
    let at = rest.iter().position(|b| matches!(b, Block::Others { .. }));
    let (above, below) = rest.split_at(at.unwrap_or(rest.len()));
    if let Some(Block::Others {
        title,
        button,
        done,
    }) = below.first()
    {
        let words = |own: &str, usual| fill(crate::mail_blocks::or_usual(own, usual), v, false);
        let [t, b, d] = crate::mail_blocks::OTHERS_WORDS;
        whole.others = Some(OtherNewsletters {
            title: words(title, t),
            button: words(button, b),
            done: words(done, d),
        });
        whole.after = html(&below[1..]);
    }
    Page {
        title,
        html: html(above),
        whole: Some(whole),
        controls: None,
        after: String::new(),
    }
}

/// The signup page as readers get it: heading, the HTML above and below the form and the words of the form.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SignupForm {
    pub title: String,
    pub above: String,
    pub below: String,
    pub email_label: String,
    pub email_placeholder: String,
    pub button: String,
    pub consent: String,
    pub consent_hint: String,
    /// Own words around the choice of several newsletters; the page has its usual ones.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub choice_title: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub choice_more: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub choice_hint: String,
    /// See `Page::whole`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub whole: Option<WholePage>,
}

impl SignupForm {
    /// The sentence next to the box, as it is recorded with every consent.
    pub fn consent_wording(&self) -> String {
        format!("{} {}", self.consent, self.consent_hint)
    }
}

pub fn render_signup(t: &Template, v: &Values, p: &PageSettings) -> SignupForm {
    let all = t.blocks.as_deref().unwrap_or_default();
    let (whole, blocks) = match whole_page(all, p) {
        Some((whole, rest)) => (Some(whole), rest),
        None => (None, all),
    };
    let at = blocks.iter().position(|b| matches!(b, Block::Form { .. }));
    let (above, rest) = blocks.split_at(at.unwrap_or(blocks.len()));
    let Some(Block::Form {
        email_label,
        email_placeholder,
        button_label,
        consent_text,
        consent_hint,
        choice_title,
        choice_more,
        choice_hint,
    }) = rest.first()
    else {
        // A saved page always has its form (`validate`).
        return render_signup(&default_template(Kind::PageSignup, false, false), v, p);
    };
    let html = |b: &[Block]| fill(&crate::mail_blocks::render_page(b, &p.ctx), v, true);
    SignupForm {
        whole,
        choice_title: fill(choice_title.trim(), v, false),
        choice_more: fill(choice_more.trim(), v, false),
        choice_hint: fill(choice_hint.trim(), v, false),
        title: fill(&t.subject, v, false),
        above: html(above),
        below: html(&rest[1..]),
        email_label: fill(email_label, v, false),
        email_placeholder: fill(email_placeholder, v, false),
        button: fill(button_label, v, false),
        consent: fill(consent_text, v, false),
        consent_hint: fill(
            crate::mail_blocks::or_usual(consent_hint, crate::mail_blocks::CONSENT_HINT),
            v,
            false,
        ),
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

/// The logo of a newsletter as it stands at the top of its mails: the image itself and its shown size.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Logo {
    pub token: String,
    /// Public path of the image, for showing it in the administration.
    pub path: String,
    pub mime: String,
    pub alt: String,
    pub data: Vec<u8>,
    pub width: u32,
    pub height: u32,
    /// Shown instead where the reader's program is dark.
    pub dark: Option<Box<Logo>>,
}

/// The logo as the reader pages show it: same size rules, loaded from its public path.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PageLogo {
    pub src: String,
    pub alt: String,
    pub width: u32,
    pub height: u32,
    /// Path of the logo for dark backgrounds, shown in the same box.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dark_src: Option<String>,
}

/// Room for the logo; wide ones are limited by the width, tall ones by the height.
pub(crate) const LOGO_MAX: (u32, u32) = (180, 72);

/// Shown size of a logo in pixels: fitted into [`LOGO_MAX`], never enlarged.
pub fn logo_size(width: u32, height: u32) -> (u32, u32) {
    let (w, h) = (f64::from(width.max(1)), f64::from(height.max(1)));
    let factor = (f64::from(LOGO_MAX.0) / w)
        .min(f64::from(LOGO_MAX.1) / h)
        .min(1.0);
    (
        ((w * factor).round() as u32).max(1),
        ((h * factor).round() as u32).max(1),
    )
}

/// A sender that only says "Newsletter" (the preset) or nothing: the contact name stands in, so a mail never
/// reads "Newsletter von Newsletter".
fn generic_sender(sender: &str) -> bool {
    let s = sender.trim();
    s.is_empty() || s.eq_ignore_ascii_case("newsletter")
}

/// The `tel:` address of a phone number. "+49 (0)30" is written for people; the zero is not dialled after "+49".
fn dial(phone: &str) -> String {
    let phone = match phone.trim_start().starts_with('+') {
        true => phone.replace("(0)", ""),
        false => phone.to_string(),
    };
    let digits: String = phone
        .chars()
        .filter(|c| c.is_ascii_digit() || *c == '+')
        .collect();
    format!("tel:{digits}")
}

fn sender_name(sender: &str, contact: &Contact) -> String {
    match &contact.name {
        Some(name) if generic_sender(sender) => name.clone(),
        _ => sender.to_string(),
    }
}

#[derive(Clone, Copy)]
enum Gender {
    Feminine,
    MasculineOrNeuter,
}

/// The gender of a sender name, read from its first word ("Praxisklinik am …"). Only nouns that are certain are
/// listed; every other name (a brand, a person, one that brings its own article) stays without an article.
fn gender(name: &str) -> Option<Gender> {
    const FEMININE: [&str; 12] = [
        "praxis",
        "klinik",
        "apotheke",
        "schule",
        "kanzlei",
        "gemeinschaft",
        "gesellschaft",
        "genossenschaft",
        "stiftung",
        "agentur",
        "werkstatt",
        "akademie",
    ];
    const MASCULINE_OR_NEUTER: [&str; 3] = ["verein", "zentrum", "institut"];
    let first = name.split_whitespace().next()?.to_lowercase();
    let ends = |nouns: &[&str]| nouns.iter().any(|n| first.ends_with(n));
    if ends(&FEMININE) {
        Some(Gender::Feminine)
    } else if ends(&MASCULINE_OR_NEUTER) {
        Some(Gender::MasculineOrNeuter)
    } else {
        None
    }
}

/// "von der Beispielpraxis", "vom Beispielverein", "von Muster GmbH".
pub(crate) fn after_von(name: &str) -> String {
    match gender(name) {
        Some(Gender::Feminine) => format!("von der {name}"),
        Some(Gender::MasculineOrNeuter) => format!("vom {name}"),
        None => format!("von {name}"),
    }
}

/// "bei der Beispielpraxis", "beim Beispielverein", "bei Muster GmbH".
pub(crate) fn after_bei(name: &str) -> String {
    match gender(name) {
        Some(Gender::Feminine) => format!("bei der {name}"),
        Some(Gender::MasculineOrNeuter) => format!("beim {name}"),
        None => format!("bei {name}"),
    }
}

/// "den Newsletter von X", or "unseren Newsletter" without a telling sender name.
fn newsletter_of(sender: &str) -> String {
    if generic_sender(sender) {
        "unseren Newsletter".into()
    } else {
        format!("den Newsletter {}", after_von(sender))
    }
}

/// The fixed footer: why the mail comes, the unsubscribe or "Austragen" link where there is one, the contact
/// details, imprint and privacy policy of the newsletter. The logo belongs to the same frame.
#[derive(Debug, Clone, Default)]
pub struct Footer {
    pub reason: String,
    /// Under a mail to a tag: the link that ends only the tag. The mailer writes it, so it is never part of words that
    /// are offered for changing.
    pub only_tag: Option<(String, String)>,
    pub link: Option<(String, String)>,
    pub imprint: Option<String>,
    pub privacy: Option<String>,
    pub contact: Contact,
    pub logo: Option<Logo>,
    /// Font choice of the newsletter.
    pub font: Option<String>,
    /// Images "Medien" holds for `Logo` blocks with a picture of their own.
    pub images: std::collections::HashMap<u64, Logo>,
    pub headers: Vec<(String, String)>,
    /// Own HTML and own text go out without a footer below them.
    pub nothing_below: bool,
}

impl Footer {
    /// Contact details, imprint and privacy policy of the newsletter.
    pub fn for_customer(customer: &Customer) -> Footer {
        let legal = crate::mailer::Legal::of(customer);
        Footer {
            imprint: legal.imprint,
            privacy: legal.privacy,
            contact: customer.contact(),
            font: customer.font.clone(),
            ..Footer::default()
        }
    }

    /// The footer as the editor writes it out: the placeholder instead of the link, so that the address of a
    /// test mail never ends up in words that are saved.
    pub fn with_link_code(&self, kind: Kind) -> Footer {
        let mut f = self.clone();
        if let (Some((_, url)), Some(code)) = (f.link.as_mut(), footer_link(kind)) {
            *url = code.into();
        }
        f
    }

    fn legal(&self) -> impl Iterator<Item = (&'static str, &str)> {
        [("Impressum", &self.imprint), ("Datenschutz", &self.privacy)]
            .into_iter()
            .filter_map(|(l, u)| u.as_deref().map(|u| (l, u)))
    }

    fn text(&self) -> String {
        if self.nothing_below {
            return "\n".into();
        }
        let mut lines = vec![self.reason.clone()];
        if let Some((label, url)) = &self.link {
            lines.push(format!("{label}: {url}"));
        }
        lines.extend(self.part_text(Part::Contact));
        lines.extend(self.part_text(Part::Legal));
        format!("\n\n-- \n{}\n", lines.join("\n"))
    }

    /// The plain words of a footer part, `None` if the settings hold nothing for it.
    pub(crate) fn part_text(&self, part: Part) -> Option<String> {
        let c = &self.contact;
        let lines: Vec<String> = match part {
            Part::Reason => std::iter::once(self.reason.clone())
                .chain(
                    self.only_tag
                        .iter()
                        .chain(&self.link)
                        .map(|(label, url)| format!("{label}: {url}")),
                )
                .collect(),
            Part::Contact => [&c.name, &c.street, &c.city]
                .into_iter()
                .flatten()
                .cloned()
                .chain(c.phone.iter().map(|p| format!("Telefon: {p}")))
                .chain(c.email.iter().map(|e| format!("E-Mail: {e}")))
                .chain(c.website.iter().cloned())
                .collect(),
            Part::Legal => self.legal().map(|(l, u)| format!("{l}: {u}")).collect(),
            Part::LinkFallback => vec![],
        };
        Some(lines.join("\n")).filter(|t| !t.is_empty())
    }

    /// The same words as markup, as the editor offers them for changing.
    pub fn part_markup(&self, part: Part) -> String {
        let c = &self.contact;
        match part {
            Part::Reason => match &self.link {
                Some((label, url)) => format!("{} [{label}]({url})", self.reason),
                None => self.reason.clone(),
            },
            Part::Contact => [&c.name, &c.street, &c.city]
                .into_iter()
                .flatten()
                .cloned()
                .chain(
                    c.phone
                        .iter()
                        .map(|p| format!("Telefon: [{p}]({})", dial(p))),
                )
                .chain(c.email.iter().map(|e| format!("E-Mail: [{e}](mailto:{e})")))
                .chain(c.website.iter().map(|w| {
                    format!(
                        "[{}]({w})",
                        w.trim_start_matches("https://").trim_end_matches('/')
                    )
                }))
                .collect::<Vec<_>>()
                .join("\n"),
            Part::Legal => self
                .legal()
                .map(|(l, u)| format!("[{l}]({u})"))
                .collect::<Vec<_>>()
                .join(" · "),
            Part::LinkFallback => String::new(),
        }
    }

    /// A footer part as HTML, empty if the settings hold nothing for it.
    pub(crate) fn part_html(&self, part: Part) -> String {
        let a = |href: &str, label: &str| {
            format!(
                "<a href=\"{}\" style=\"color:inherit;text-decoration:underline\">{}</a>",
                html_escape(href),
                html_escape(label)
            )
        };
        let c = &self.contact;
        match part {
            Part::Reason => {
                let reason = html_escape(&self.reason);
                let links: Vec<String> = self
                    .only_tag
                    .iter()
                    .chain(&self.link)
                    .map(|(label, url)| a(url, label))
                    .collect();
                format!("{reason} {}", links.join(" · "))
                    .trim_end()
                    .to_string()
            }
            Part::Contact => {
                let mut address: Vec<String> = [&c.name, &c.street, &c.city]
                    .into_iter()
                    .flatten()
                    .map(|l| html_escape(l))
                    .collect();
                if let Some(p) = &c.phone {
                    address.push(format!("Telefon: {}", a(&dial(p), p)));
                }
                if let Some(e) = &c.email {
                    address.push(format!("E-Mail: {}", a(&format!("mailto:{e}"), e)));
                }
                if let Some(w) = &c.website {
                    address.push(a(w, w.trim_start_matches("https://").trim_end_matches('/')));
                }
                address.join("<br>")
            }
            Part::Legal => self
                .legal()
                .map(|(l, u)| a(u, l))
                .collect::<Vec<_>>()
                .join(" · "),
            Part::LinkFallback => String::new(),
        }
    }

    /// A footer part under a newsletter: links in the colour of that footer, as under every newsletter.
    pub(crate) fn newsletter_html(&self, part: Part) -> String {
        self.part_html(part)
            .replace(" style=\"color:inherit;text-decoration:underline\"", "")
    }

    /// The lines of a newsletter's footer for the canvas of its editor.
    pub fn newsletter_values(&self) -> FrameValues {
        FrameValues {
            logo: String::new(),
            reason: self.newsletter_html(Part::Reason),
            contact: self.newsletter_html(Part::Contact),
            legal: self.newsletter_html(Part::Legal),
        }
    }

    /// The usual footer of a newsletter written out, for a mail of pasted HTML whose footer is to be changed: every
    /// line in plain words, the unsubscribe link as its code. HTML and text.
    pub fn newsletter_written_out(&self) -> (String, String) {
        let footer = Footer {
            only_tag: None,
            ..self.clone()
        };
        let html: String = [Part::Reason, Part::Legal]
            .into_iter()
            .map(|p| footer.newsletter_html(p))
            .filter(|l| !l.is_empty())
            .map(|l| format!("<p style=\"margin:0 0 12px\">{l}</p>\n"))
            .collect();
        let text: Vec<String> = [Part::Reason, Part::Legal]
            .into_iter()
            .filter_map(|p| footer.part_text(p))
            .collect();
        (
            format!("{}{html}</div>\n", crate::mailer::FOOTER_OPEN),
            format!("\n\n-- \n{}\n", text.join("\n")),
        )
    }

    /// The footer's lines as HTML paragraphs, without a frame.
    fn html_lines(&self) -> String {
        [Part::Reason, Part::Contact, Part::Legal]
            .into_iter()
            .map(|p| self.part_html(p))
            .filter(|p| !p.is_empty())
            .map(|p| format!("<p style=\"margin:0 0 12px\">{p}</p>"))
            .collect()
    }

    /// The footer of a reader page as `frontend/src/App.svelte` draws it (light view), for the editor's frame.
    pub fn page_lines(&self, look: &crate::mail_blocks::ReaderLook) -> String {
        let link = |href: &str, label: &str, extra: &str| {
            format!(
                "<a href=\"{}\" style=\"{extra}color:{};text-decoration:underline;text-decoration-thickness:1px;\
                 text-underline-offset:0.18em\">{}</a>",
                html_escape(href),
                look.fill,
                html_escape(label)
            )
        };
        let words = format!(
            "font-family:{};font-size:14px;line-height:20px;color:#4d5761;overflow-wrap:break-word",
            html_escape(look.font)
        );
        let c = &self.contact;
        let mut address: Vec<String> = [&c.name, &c.street, &c.city]
            .into_iter()
            .flatten()
            .map(|l| html_escape(l))
            .collect();
        if let Some(p) = &c.phone {
            address.push(format!("Telefon: {}", link(&dial(p), p, "")));
        }
        if let Some(e) = &c.email {
            address.push(format!("E-Mail: {}", link(&format!("mailto:{e}"), e, "")));
        }
        if let Some(w) = &c.website {
            let shown = w.trim_start_matches("https://").trim_end_matches('/');
            address.push(link(w, shown, ""));
        }
        let mut out = String::new();
        if !address.is_empty() {
            let lines: String = address
                .iter()
                .map(|l| format!("<span style=\"display:block\">{l}</span>"))
                .collect();
            out.push_str(&format!(
                "<address style=\"margin:0 0 8px;font-style:normal;{words}\">{lines}</address>"
            ));
        }
        let legal: String = self
            .legal()
            .map(|(l, u)| link(u, l, "display:inline-block;padding:4px 0;"))
            .collect();
        if !legal.is_empty() {
            out.push_str(&format!(
                "<nav style=\"display:flex;flex-wrap:wrap;column-gap:24px;row-gap:4px;margin:0;padding:0;{words}\">\
                 {legal}</nav>"
            ));
        }
        out
    }

    /// The logo and the footer lines for showing blocks one by one in the editor.
    pub fn frame_values(&self) -> FrameValues {
        let logo = self.logo.as_ref().map_or_else(String::new, |l| {
            format!(
                "<img src=\"{}\" alt=\"{}\" width=\"{}\" style=\"max-width:100%;height:auto;border:0\">",
                html_escape(&l.path),
                html_escape(&l.alt),
                l.width
            )
        });
        FrameValues {
            logo,
            reason: self.part_html(Part::Reason),
            contact: self.part_html(Part::Contact),
            legal: self.part_html(Part::Legal),
        }
    }

    /// The footer under a mail that brings its own HTML. It brings its own background, light and dark: the
    /// surface below it is the person's design and unknown here.
    fn html(&self) -> String {
        if self.nothing_below {
            return String::new();
        }
        format!(
            "<style>@media (prefers-color-scheme: dark){{.nl-own-footer{{background:#1d242b!important;\
             color:#b6bec8!important}}}}</style><div class=\"nl-own-footer\" style=\"max-width:600px;margin:0 auto;\
             padding:24px 32px;background:#ffffff;color:#5f6670;font-family:{font};font-size:13px;line-height:1.6\">\
             {}</div>",
            self.html_lines(),
            font = crate::theme::mail_font(self.font.as_deref()),
        )
    }
}

/// What the reader pages of this customer draw their button and links with.
pub fn reader_look(customer: &Customer) -> crate::mail_blocks::ReaderLook {
    let [fill, _, on_fill] = crate::theme::palette(customer.color()).light;
    crate::mail_blocks::ReaderLook {
        fill,
        on_fill,
        font: crate::theme::reader_font(customer.font.as_deref()),
    }
}

/// The fixed frame around one's own blocks, so that the canvas of the editor shows what goes out.
#[derive(Debug, Clone, Serialize)]
pub struct CanvasFrame {
    pub logo: Option<PageLogo>,
    /// The footer's paragraphs, as under the finished mail.
    pub footer: String,
    /// Font stack of the newsletter.
    pub font: &'static str,
    /// Stands at the top of a page without a logo.
    pub sender: String,
}

/// Values for the placeholders.
#[derive(Debug, Clone, Default)]
pub struct Values {
    pub customer: String,
    pub newsletter: String,
    pub tag: String,
    pub topic: String,
    /// When an address goes that nobody confirms; empty without deletion periods.
    pub deletion_note: String,
    pub confirm_link: String,
    pub unsubscribe_link: String,
    /// (newsletter name, address) per subscribed newsletter; only with several, each then gets its own button.
    pub unsubscribe_links: Vec<(String, String)>,
    pub signup_link: String,
    /// Of the mails to people who work with the newsletter.
    pub team: TeamValues,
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
    let s = if generic_sender(&v.customer) {
        s.replace("Newsletter von {{customer}}", "Newsletter")
    } else {
        s.to_string()
    };
    // "von {{customer}}" in a text also takes the article.
    let s = s
        .replace(
            &format!("von {}", CUSTOMER.code),
            &e(&after_von(&v.customer)),
        )
        .replace(
            &format!("bei {}", CUSTOMER.code),
            &e(&after_bei(&v.customer)),
        );
    let s = s
        .replace(CUSTOMER.code, &e(&v.customer))
        .replace(NEWSLETTER.code, &e(&v.newsletter))
        .replace(TAG.code, &e(&v.tag))
        .replace(TOPIC.code, &e(&v.topic))
        .replace(VALID_DAYS.code, &e(&valid_days()))
        // Without a period the space before it goes, too.
        .replace(
            &format!(" {}", DELETION_NOTE.code),
            &if v.deletion_note.is_empty() {
                String::new()
            } else {
                format!(" {}", e(&v.deletion_note))
            },
        )
        .replace(DELETION_NOTE.code, &e(&v.deletion_note))
        .replace(CONFIRM_LINK.code, &e(&v.confirm_link))
        .replace(UNSUBSCRIBE_LINK.code, &e(&v.unsubscribe_link))
        .replace(SIGNUP_LINK.code, &e(&v.signup_link));
    v.team.fill(&s, escape)
}

/// How a content block stands in a mail: rendered when it goes out, left as a slot for "Text ändern".
type PartHtml<'a> = dyn FnMut(&Block, &crate::mail_blocks::Context) -> String + 'a;

fn as_sent(b: &Block, ctx: &crate::mail_blocks::Context) -> String {
    crate::mail_blocks::render_part(b, ctx)
}

/// A button followed by its address for programs that show no button.
fn with_address(shown: String, url: &str) -> String {
    let url = if url.starts_with("{{") {
        url.to_string()
    } else {
        html_escape(url)
    };
    format!(
        "{}<p class=\"nl-small\" style=\"margin:0 0 16px;font-size:13px;color:#5f6670;word-break:break-all\">\
         Falls der Knopf nicht geht: <a class=\"nl-link\" href=\"{url}\" style=\"color:inherit\">{url}</a></p>\n",
        shown
    )
}

/// Whether the block is the place of the unsubscribe link and the person has several newsletters.
fn lists_newsletters(b: &Block, v: &Values) -> bool {
    !v.unsubscribe_links.is_empty()
        && matches!(b, Block::Button { url: c, .. } | Block::Text { text: c, .. }
            if c.trim() == UNSUBSCRIBE_LINK.code)
}

/// One button per subscribed newsletter.
fn newsletter_buttons(
    v: &Values,
    ctx: &crate::mail_blocks::Context,
    part: &mut PartHtml,
) -> String {
    v.unsubscribe_links
        .iter()
        .map(|(name, url)| {
            let label = crate::mailer::abmelde_text(Some(name));
            with_address(part(&button_block(&label, url), ctx), url)
        })
        .collect()
}

fn is_unsubscribe_button(b: &Block) -> bool {
    matches!(b, Block::Button { url, .. } if url.trim() == UNSUBSCRIBE_LINK.code)
}

/// The label of one newsletter's button: `{{newsletter}}` names it, a label without it gets the name added.
fn label_for(label: &str, name: &str) -> String {
    if label.contains(NEWSLETTER.code) {
        label.replace(NEWSLETTER.code, name)
    } else {
        format!("{} – {name}", label.trim())
    }
}

/// With several newsletters the unsubscribe button and its help line stand once per newsletter, built from the
/// blocks of the mail, so what one changes there arrives for each.
fn per_newsletter(blocks: &[Block], links: &[(String, String)]) -> Vec<Block> {
    let helps = |b: &Block| {
        matches!(
            b,
            Block::Small {
                part: Some(Part::LinkFallback),
                ..
            }
        ) && crate::mail_blocks::fallback_url(blocks, b) == Some(UNSUBSCRIBE_LINK.code)
    };
    // The help line of one newsletter; `alone` when it does not stand right below that newsletter's button.
    let help = |b: &Block, name: &str, url: &str, alone: bool| {
        let mut b = b.clone();
        if let Block::Small { text, .. } = &mut b {
            if !text.trim().is_empty() {
                *text = text
                    .replace(UNSUBSCRIBE_LINK.code, url)
                    .replace(NEWSLETTER.code, name);
            } else if alone {
                *text = format!("Falls der Knopf nicht geht: [{url}]({url})");
            }
        }
        b
    };
    let mut out = vec![];
    let mut i = 0;
    while i < blocks.len() {
        let b = &blocks[i];
        i += 1;
        if is_unsubscribe_button(b) {
            let line = blocks.get(i).filter(|b| helps(b));
            for (name, url) in links {
                let mut button = b.clone();
                if let Block::Button { label, url: to, .. } = &mut button {
                    *label = label_for(label, name);
                    *to = url.clone();
                }
                out.push(button);
                out.extend(line.map(|l| help(l, name, url, false)));
            }
            i += usize::from(line.is_some());
        } else if helps(b) {
            out.extend(links.iter().map(|(name, url)| help(b, name, url, true)));
        } else {
            out.push(b.clone());
        }
    }
    out
}

/// With several newsletters "Neuer Abmelde-Link" opens with its link as a button, whose label names the newsletter;
/// unchanged it goes out as the standard list of buttons does.
pub fn unsubscribe_as_button(t: Template) -> Template {
    let Some(blocks) = t.blocks.as_deref().filter(|b| !is_whole(b)) else {
        return t;
    };
    let new: Vec<Block> = blocks
        .iter()
        .map(|b| match b {
            Block::Text { text, .. } if text.trim() == UNSUBSCRIBE_LINK.code => button_block(
                &crate::mailer::abmelde_text(Some(NEWSLETTER.code)),
                UNSUBSCRIBE_LINK.code,
            ),
            b => b.clone(),
        })
        .collect();
    let text = if t.text == crate::mail_blocks::render_text(blocks) {
        crate::mail_blocks::render_text(&new)
    } else {
        t.text.clone()
    };
    Template {
        text,
        blocks: Some(new),
        ..t
    }
}

/// The blocks of a system mail; every button is followed by its address for programs that show no button.
fn system_body(
    blocks: &[Block],
    v: &Values,
    accent: &str,
    font: Option<&str>,
    part: &mut PartHtml,
) -> String {
    let mut ctx = crate::mail_blocks::Context::new(accent);
    ctx.font = font.map(String::from);
    blocks
        .iter()
        .map(|b| {
            if lists_newsletters(b, v) {
                newsletter_buttons(v, &ctx, part)
            } else {
                match b {
                    Block::Button { url, .. } => with_address(part(b, &ctx), url.trim()),
                    _ => part(b, &ctx),
                }
            }
        })
        .collect()
}

/// The frame every system mail shares, light and dark: logo flush at the top edge and half its width from the
/// left, the blocks, then the footer. Text and footer are inset like on the reader pages (48 px, on a phone
/// 24 px). One font family, no rule lines.
pub(crate) fn system_frame(body: &str, footer: &Footer, accent: &str) -> String {
    let logo = footer.logo.as_ref().map_or(String::new(), |l| {
        let align = crate::mail_blocks::Align::Left;
        logo_row(
            &top_logo(l.width, 600, align),
            align,
            &logo_images(l, None, "display:block"),
        )
    });
    frame(
        &logo,
        body,
        &footer.html_lines(),
        footer,
        accent,
        &Paper::default(),
    )
}

/// The images of a logo, `width` pixels wide instead of its usual size.
fn logo_images(l: &Logo, width: Option<u16>, display: &str) -> String {
    let (w, h) = match width {
        Some(w) => (
            u32::from(w),
            (u64::from(l.height) * u64::from(w) / u64::from(l.width.max(1))) as u32,
        ),
        None => (l.width, l.height),
    };
    let img = |l: &Logo, class: &str, style: &str| {
        format!(
            "<img class=\"{class}\" src=\"cid:media-{}@newsletter\" alt=\"{}\" width=\"{w}\" height=\"{h}\" \
             style=\"{style};width:{w}px;height:{h}px;border:0\">",
            l.token,
            html_escape(&l.alt),
        )
    };
    // With a logo of its own for dark, a mail program that knows dark mode swaps the two; others keep the first.
    match &l.dark {
        Some(d) => format!(
            "{}{}",
            img(l, "nl-logo-light", display),
            img(d, "nl-logo-dark", "display:none;mso-hide:all")
        ),
        None => img(l, "nl-logo", display),
    }
}

/// The place of a logo at the top: the first row of the card, flush at its upper edge; on the left or right half its
/// width from that edge.
fn logo_row(place: &TopLogo, align: crate::mail_blocks::Align, images: &str) -> String {
    use crate::mail_blocks::Align;
    let inset = place.inset;
    let class = place
        .class
        .map_or_else(String::new, |c| format!("class=\"{c}\" "));
    let cell = match align {
        Align::Left => format!("<td {class}style=\"padding:0 0 0 {inset}px;"),
        Align::Center => format!("<td {class}align=\"center\" style=\"padding:0;"),
        Align::Right => format!("<td {class}align=\"right\" style=\"padding:0 {inset}px 0 0;"),
    };
    format!("<tr>{cell}font-size:0;line-height:0\">{images}</td></tr>")
}

/// The rules a narrow screen needs for this logo; empty for one that fits as it is, so such mails stay as they were.
fn logo_narrow_css(place: &TopLogo) -> String {
    let TopLogo {
        width,
        inset,
        class,
    } = *place;
    match class {
        Some("nl-logo-wide") => {
            // From the window on in which the card can no longer hold logo and inset.
            let below = (width + inset + 23).max(480);
            format!(
                "<style>@media (max-width:{below}px){{.nl-logo-wide{{padding-left:24px!important;\
                 padding-right:24px!important}}.nl-logo-wide img{{width:100%!important;max-width:{width}px!important;\
                 height:auto!important}}}}</style>\n"
            )
        }
        Some(_) => format!(
            "<style>@media (max-width:480px){{.nl-logo-right{{padding-right:{}px!important}}}}</style>\n",
            crate::mail_blocks::PHONE_RIGHT_INSET
        ),
        None => String::new(),
    }
}

/// How the card looks; without a value as system mails always did.
#[derive(Default)]
struct Paper {
    background: Option<String>,
    card: crate::mail_blocks::Frame,
    width: Option<u16>,
    look: crate::mail_blocks::Look,
}

fn frame(
    logo: &str,
    body: &str,
    foot: &str,
    footer: &Footer,
    accent: &str,
    paper: &Paper,
) -> String {
    let dark = crate::theme::palette(accent).dark;
    let font = paper.look.font.map_or_else(
        || crate::theme::mail_font(footer.font.as_deref()),
        crate::mail_blocks::Font::stack,
    );
    let around_dark = if paper.background.is_some() {
        ""
    } else {
        ".nl-page{background:#12171c!important}"
    };
    // A card or words of an own colour keep it where the reader's program is dark.
    let card_dark = if paper.card.background.is_some() || paper.look.color.is_some() {
        ""
    } else {
        ".nl-card{background:#1d242b!important}.nl-text,.nl-text h1{color:#e9ecf0!important}\
         .nl-small{color:#b6bec8!important}"
    };
    let background = paper.background.as_deref().unwrap_or("#f4f4f5");
    let card = paper.card.background.as_deref().unwrap_or("#ffffff");
    let edge = paper.card.border.as_ref().map_or_else(String::new, |b| {
        format!(";{};border-collapse:separate", b.css())
    });
    let radius = paper.card.radius.unwrap_or(8);
    let width = paper.width.unwrap_or(600);
    let around = paper.card.space.map_or_else(
        || "24px 12px".to_string(),
        |s| format!("{s}px {}px", s.min(12)),
    );
    let (text_padding, foot_padding) = match paper.card.padding {
        Some([t, r, b, l]) => (
            format!("{t}px {r}px 8px {l}px"),
            format!("8px {r}px {b}px {l}px"),
        ),
        None => ("32px 48px 8px".into(), "8px 48px 20px".into()),
    };
    let size = paper.look.size.unwrap_or(16);
    let line = f64::from(paper.look.line_height.unwrap_or(160)) / 100.0;
    let ink = paper.look.color.as_deref().unwrap_or(INK);
    format!(
        "<!DOCTYPE html>\n<html lang=\"de\">\n<head>\n<meta charset=\"utf-8\">\n\
         <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n\
         <meta name=\"color-scheme\" content=\"light dark\">\n\
         <meta name=\"supported-color-schemes\" content=\"light dark\">\n\
         <style>@media (prefers-color-scheme: dark){{{around_dark}{card_dark}.nl-text a{{color:{link}!important}}\
         .nl-text .nl-small a,.nl-footer a{{color:inherit!important}}\
         .nl-text td[bgcolor]{{background:{link}!important}}.nl-text td[bgcolor] a{{color:{on}!important}}\
         .nl-logo{{background:#ffffff}}.nl-logo-light{{display:none!important}}.nl-logo-dark{{display:block!important}}}}\
         @media (max-width:480px){{.nl-text,.nl-footer{{padding-left:24px!important;padding-right:24px!important}}}}</style>\n</head>\n\
         <body class=\"nl-page\" style=\"margin:0;padding:0;background:{background}\">\n\
         <table class=\"nl-page\" role=\"presentation\" width=\"100%\" cellpadding=\"0\" cellspacing=\"0\" border=\"0\" \
         style=\"background:{background}\"><tr><td align=\"center\" style=\"padding:{around}\">\n\
         <table class=\"nl-card\" role=\"presentation\" width=\"{width}\" cellpadding=\"0\" cellspacing=\"0\" border=\"0\" \
         style=\"width:100%;max-width:{width}px;background:{card}{edge};border-radius:{radius}px\">{logo}\
         <tr><td class=\"nl-text\" style=\"padding:{text_padding};font-family:{font};font-size:{size}px;line-height:{line};\
         color:{ink};text-align:left\">\n{body}</td></tr>\
         <tr><td class=\"nl-small nl-footer\" style=\"padding:{foot_padding};font-family:{font};font-size:13px;\
         line-height:1.6;color:#5f6670;text-align:left\">{foot}</td></tr></table>\n\
         </td></tr></table>\n</body>\n</html>\n",
        link = dark[0],
        on = dark[2],
    )
}

/// Whether the blocks are the whole mail, so that the program adds neither logo nor footer (card C8BCAEE4).
pub fn is_whole(blocks: &[Block]) -> bool {
    blocks.iter().any(|b| {
        matches!(
            b,
            Block::Page { whole: true, .. } | Block::Logo { .. } | Block::Small { .. }
        )
    })
}

/// The confirmation mail as the editor opens it: the logo and every fixed line stand as blocks of their own, so
/// that each can be changed, moved and removed. It goes out exactly as before. Mails with their own HTML or plain
/// text only stay as they are.
pub fn editable(t: &Template) -> Template {
    let Some(blocks) = &t.blocks else {
        return t.clone();
    };
    if is_whole(blocks) {
        return t.clone();
    }
    let small = |part| Block::Small {
        text: String::new(),
        part: Some(part),
        look: Default::default(),
    };
    let mut out = vec![
        Block::Page {
            background: None,
            card: Default::default(),
            width: None,
            look: Default::default(),
            whole: true,
        },
        Block::Logo {
            media: 0,
            width: None,
            align: None,
            link: String::new(),
            look: Default::default(),
        },
    ];
    // An earlier "Aussehen der Mail" never reached this mail; it stays without effect.
    for b in blocks.iter().filter(|b| !matches!(b, Block::Page { .. })) {
        out.push(b.clone());
        if matches!(b, Block::Button { .. }) {
            out.push(small(Part::LinkFallback));
        }
    }
    out.extend([Part::Reason, Part::Contact, Part::Legal].map(small));
    let text = if t.text == crate::mail_blocks::render_text(blocks) {
        crate::mail_blocks::render_text(&out)
    } else {
        t.text.clone()
    };
    Template {
        subject: t.subject.clone(),
        text,
        html: Some(crate::mail_blocks::render_html(
            &out,
            &crate::mail_blocks::Context::new(crate::customer::DEFAULT_COLOR),
        )),
        blocks: Some(out),
    }
}

/// A page as the editor opens it: logo, contact and legal lines as blocks, and after unsubscribing the list of other
/// newsletters where there are several. Readers see the page as before.
pub fn editable_page(t: &Template, kind: Kind, several: bool) -> Template {
    let blocks = t.blocks.as_deref().unwrap_or_default();
    if is_whole(blocks) {
        return t.clone();
    }
    // The same way around as a mail, without the parts only mails have.
    let mut out = editable(t).blocks.unwrap_or_default();
    out.retain(|b| {
        !matches!(
            b,
            Block::Small {
                part: Some(Part::Reason | Part::LinkFallback),
                ..
            }
        )
    });
    if kind == Kind::PageUnsubscribed && several {
        out.insert(
            out.len() - 2,
            Block::Others {
                title: String::new(),
                button: String::new(),
                done: String::new(),
            },
        );
    }
    Template {
        subject: t.subject.clone(),
        text: crate::mail_blocks::render_text(&out),
        html: None,
        blocks: Some(out),
    }
}

/// The text version of a whole mail as the program writes it, with the lines from the settings filled in.
pub fn whole_text(blocks: &[Block], footer: &Footer) -> String {
    crate::mail_blocks::render_text_with(blocks, &|p| footer.part_text(p))
}

/// HTML and inline images of a mail whose blocks are the whole of it: the same frame, built from the blocks.
fn whole_html(
    blocks: &[Block],
    v: &Values,
    footer: &Footer,
    accent: &str,
    part: &mut PartHtml,
) -> (String, Vec<crate::mailer::InlineImage>) {
    let mut paper = Paper::default();
    if let Some(Block::Page {
        background,
        card,
        width,
        look,
        ..
    }) = blocks.first()
    {
        paper = Paper {
            background: background.clone(),
            card: card.clone(),
            width: *width,
            look: look.clone(),
        };
    }
    let mut ctx = crate::mail_blocks::Context::new(accent);
    ctx.font = footer.font.clone();
    let expanded;
    let blocks = if v.unsubscribe_links.is_empty() {
        blocks
    } else {
        expanded = per_newsletter(blocks, &v.unsubscribe_links);
        expanded.as_slice()
    };
    let shown: Vec<&Block> = blocks
        .iter()
        .filter(|b| !matches!(b, Block::Page { .. }))
        .collect();
    let footer_from = shown.len() - crate::mail_blocks::footer_run(blocks).min(shown.len());
    let mut inline: Vec<crate::mailer::InlineImage> = vec![];
    let (mut top, mut body, mut foot) = (String::new(), String::new(), String::new());
    let mut top_css = String::new();
    for (i, b) in shown.iter().enumerate() {
        match b {
            Block::Logo {
                media,
                width,
                align,
                link,
                look,
            } => {
                let logo = match media {
                    0 => footer.logo.as_ref(),
                    id => footer.images.get(id),
                };
                let Some(l) = logo else { continue };
                for image in std::iter::once(l).chain(l.dark.as_deref()) {
                    let cid = format!("media-{}@newsletter", image.token);
                    if inline.iter().all(|x| x.cid != cid) {
                        inline.push(crate::mailer::InlineImage {
                            cid,
                            mime: image.mime.clone(),
                            data: image.data.clone(),
                        });
                    }
                }
                use crate::mail_blocks::Align;
                // At the top it always stands in the bleed; the alignment only moves it sideways (card EC0B2887).
                let flush = i == 0;
                // At the top it is never wider than the card.
                let place = top_logo(
                    width.map_or(l.width, u32::from),
                    paper.width.map_or(600, u32::from),
                    align.unwrap_or_default(),
                );
                let mut images = logo_images(
                    l,
                    width.map(|w| if flush { place.width as u16 } else { w }),
                    match (flush, align.unwrap_or_default()) {
                        (false, _) => "display:inline-block",
                        // Margins, not `text-align`: the logo for dark is shown as a block too.
                        (true, Align::Left) => "display:block",
                        (true, Align::Center) => "display:block;margin:0 auto",
                        (true, Align::Right) => "display:block;margin:0 0 0 auto",
                    },
                );
                if !link.trim().is_empty() {
                    images = format!("<a href=\"{}\">{images}</a>", html_escape(link.trim()));
                }
                if flush {
                    top = logo_row(&place, align.unwrap_or_default(), &images);
                    top_css = logo_narrow_css(&place);
                } else {
                    let a = match align.unwrap_or_default() {
                        Align::Left => "left",
                        Align::Center => "center",
                        Align::Right => "right",
                    };
                    let space = look.space.unwrap_or(16);
                    body.push_str(&format!(
                        "<p style=\"margin:0 0 {space}px;text-align:{a};font-size:0;line-height:0\">{images}</p>\n"
                    ));
                }
            }
            // The buttons per newsletter already bring their addresses.
            Block::Small {
                text,
                part: Some(Part::LinkFallback),
                ..
            } if text.trim().is_empty() && i > 0 && lists_newsletters(shown[i - 1], v) => {}
            Block::Small { text, part, look } => {
                let button = crate::mail_blocks::fallback_url(blocks, b);
                let inner = match (text.trim(), part) {
                    ("", Some(Part::LinkFallback)) if button.is_some() => {
                        let url = button.unwrap_or_default();
                        let url = if url.starts_with("{{") {
                            url.to_string()
                        } else {
                            html_escape(url)
                        };
                        format!(
                            "Falls der Knopf nicht geht: <a class=\"nl-link\" href=\"{url}\" style=\"color:inherit\">{url}</a>"
                        )
                    }
                    ("", Some(p)) => footer.part_html(*p),
                    ("", None) => String::new(),
                    (t, _) => crate::mail_blocks::small_lines(t, "inherit"),
                };
                if inner.is_empty() {
                    continue;
                }
                let words = look.words_css();
                if i >= footer_from {
                    let style = look.space.unwrap_or(12);
                    foot.push_str(&format!(
                        "<p style=\"margin:0 0 {style}px{words}\">{inner}</p>"
                    ));
                } else {
                    let space = look.space.unwrap_or(16);
                    body.push_str(&format!(
                        "<p class=\"nl-small\" style=\"margin:0 0 {space}px;font-size:13px;color:#5f6670;\
                         word-break:break-all{words}\">{inner}</p>\n"
                    ));
                }
            }
            b if lists_newsletters(b, v) => body.push_str(&newsletter_buttons(v, &ctx, part)),
            b => {
                body.push_str(&part(b, &ctx));
            }
        }
    }
    let body = fill(&body, v, true);
    let foot = fill(&foot, v, true);
    let mut html = frame(&top, &body, &foot, footer, accent, &paper);
    let narrow = crate::mail_blocks::narrow_css(&body) + &top_css;
    if !narrow.is_empty() {
        html = html.replacen("</head>", &format!("{narrow}</head>"), 1);
    }
    (fill(&html, v, true), inline)
}

/// The mail as it goes out: placeholders filled, the fixed footer under text and HTML. A mail built from blocks
/// (every default) gets the shared frame in the accent colour; own HTML keeps its frame and gets the footer.
pub fn render(t: &Template, v: &Values, footer: &Footer, accent: &str, to: &str) -> Mail {
    let mut v = v.clone();
    v.customer = sender_name(&v.customer, &footer.contact);
    let applied = v.team.applied(t);
    let t = applied.as_ref().unwrap_or(t);
    let whole = t.blocks.as_deref().filter(|b| is_whole(b));
    // With several newsletters the text version lists each link under the label of the button.
    let mut listed = None;
    if let Some(blocks) = whole.filter(|_| !v.unsubscribe_links.is_empty())
        && let Some(Block::Button { label, .. }) = blocks.iter().find(|b| is_unsubscribe_button(b))
    {
        v.unsubscribe_link = v
            .unsubscribe_links
            .iter()
            .map(|(name, url)| format!("{}:\n{url}", label_for(label, name)))
            .collect::<Vec<_>>()
            .join("\n\n");
        let without_label = |b: &Block| {
            if is_unsubscribe_button(b) {
                text_block(UNSUBSCRIBE_LINK.code)
            } else {
                b.clone()
            }
        };
        listed = Some(blocks.iter().map(without_label).collect::<Vec<_>>());
    }
    let body = match whole {
        // The person's own text version stays as written; otherwise the settings fill in the lines.
        Some(b) if t.text == crate::mail_blocks::render_text(b) => fill(
            &whole_text(listed.as_deref().unwrap_or(b), footer),
            &v,
            false,
        ),
        // Own text: the lines at the foot of the mail come below it, unless it brings its own.
        Some(b) => {
            let own = fill(&t.text, &v, false);
            let foot = &b[b.len() - crate::mail_blocks::footer_run(b)..];
            if foot.is_empty() || own.contains("\n-- \n") {
                own
            } else {
                format!(
                    "{}{}",
                    own.trim_end(),
                    fill(&whole_text(foot, footer), &v, false)
                )
            }
        }
        None => format!("{}{}", fill(&t.text, &v, false).trim_end(), footer.text()),
    };
    let mut inline = vec![];
    let html = match (&t.blocks, &t.html) {
        _ if whole.is_some() => {
            let (html, images) =
                whole_html(whole.unwrap_or_default(), &v, footer, accent, &mut as_sent);
            inline = images;
            Some(html)
        }
        (Some(blocks), _) => {
            let body = fill(
                &system_body(blocks, &v, accent, footer.font.as_deref(), &mut as_sent),
                &v,
                true,
            );
            let dark = footer.logo.iter().filter_map(|l| l.dark.as_deref());
            inline.extend(
                footer
                    .logo
                    .iter()
                    .chain(dark)
                    .map(|l| crate::mailer::InlineImage {
                        cid: format!("media-{}@newsletter", l.token),
                        mime: l.mime.clone(),
                        data: l.data.clone(),
                    }),
            );
            Some(system_frame(&body, footer, accent))
        }
        (None, Some(h)) => Some(with_footer(&fill(h, &v, true), &footer.html())),
        (None, None) => None,
    };
    Mail {
        to: to.to_string(),
        subject: fill(&t.subject, &v, false),
        body,
        headers: footer.headers.clone(),
        html,
        inline,
    }
}

/// One's own HTML with the footer the sending puts below it.
fn with_footer(html: &str, foot: &str) -> String {
    match html.to_ascii_lowercase().rfind("</body>") {
        Some(i) => format!("{}{foot}{}", &html[..i], &html[i..]),
        None => format!("{html}{foot}"),
    }
}

/// The editor stays light in a dark browser, like the canvas of "Gestalten".
fn keep_light(html: &str) -> String {
    html.replace("@media (prefers-color-scheme: dark)", "@media not all")
}

/// Logo and footer load by their link: a page has no mail parts.
fn linked_logos(mut html: String, footer: &Footer) -> String {
    let logos = footer.logo.iter().chain(footer.images.values());
    for l in logos.flat_map(|l| std::iter::once(l).chain(l.dark.as_deref())) {
        html = html.replace(&format!("cid:media-{}@newsletter", l.token), &l.path);
    }
    html
}

/// The mail for "Text ändern" (card F029C01E), built by the functions that build the one that goes out, so logo and
/// footer are the ones that arrive. `content` marks the blocks one types into; logo and footer are not among them.
pub fn render_for_typing(
    blocks: &[Block],
    v: &Values,
    footer: &Footer,
    accent: &str,
    content: &mut dyn FnMut(&Block) -> String,
) -> String {
    let mut v = v.clone();
    v.customer = sender_name(&v.customer, &footer.contact);
    // Slots first: the placeholders of the typed texts stay as they are, those around them are filled.
    let mut typed = vec![];
    let mut slot = |b: &Block, _: &crate::mail_blocks::Context| {
        typed.push(content(b));
        format!("<!--typed-{}-->", typed.len() - 1)
    };
    let mut html = if is_whole(blocks) {
        v.unsubscribe_links.clear();
        whole_html(blocks, &v, footer, accent, &mut slot).0
    } else {
        let body = system_body(blocks, &v, accent, footer.font.as_deref(), &mut slot);
        system_frame(&fill(&body, &v, true), footer, accent)
    };
    html = linked_logos(keep_light(&html), footer);
    let narrow = crate::mail_blocks::narrow_css(&typed.concat());
    html = html.replacen("</head>", &format!("{narrow}</head>"), 1);
    for (i, t) in typed.iter().enumerate() {
        html = html.replacen(&format!("<!--typed-{i}-->"), t, 1);
    }
    html
}

/// One's own HTML for "Text ändern": `marked` with the footer below it, which is not part of the stored HTML.
pub fn own_html_for_typing(marked: &str, footer: &Footer) -> String {
    with_footer(marked, &keep_light(&footer.html()))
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
    /// The newsletter's logo for its reader pages, if one is chosen.
    pub async fn newsletter_page_logo(&self, customer: &Customer) -> Option<PageLogo> {
        let medium = self.medium(customer.logo_media_id?).await.ok()?;
        let (width, height) = logo_size(medium.width, medium.height);
        let dark_src = match customer.logo_dark_media_id {
            Some(id) => self
                .medium(id)
                .await
                .ok()
                .map(|m| crate::media::path(&m.token, &m.filename)),
            None => None,
        };
        Some(PageLogo {
            src: crate::media::path(&medium.token, &medium.filename),
            alt: match medium.alt_text.trim() {
                "" => customer.name.clone(),
                alt => alt.to_string(),
            },
            width,
            height,
            dark_src,
        })
    }

    /// The newsletter's logo with its bytes, if one is chosen. A mail without it rather than none.
    pub async fn newsletter_logo(&self, customer: &Customer) -> Option<Logo> {
        let mut logo = self.logo_of(customer, customer.logo_media_id?).await?;
        if let Some(id) = customer.logo_dark_media_id {
            logo.dark = self.logo_of(customer, id).await.map(Box::new);
        }
        Some(logo)
    }

    /// The images that logo blocks name for themselves; one that is gone is left out.
    pub async fn block_logos(&self, customer: &Customer, blocks: &[Block]) -> HashMap<u64, Logo> {
        let mut out = HashMap::new();
        for b in blocks {
            if let Block::Logo { media, .. } = b
                && *media != 0
                && let Some(logo) = self.logo_of(customer, *media).await
            {
                out.insert(*media, logo);
            }
        }
        out
    }

    async fn logo_of(&self, customer: &Customer, id: u64) -> Option<Logo> {
        let medium = self.medium(id).await.ok()?;
        match self.public_medium(&medium.token).await {
            Ok(Some((mime, data))) => {
                let (width, height) = logo_size(medium.width, medium.height);
                let alt = match medium.alt_text.trim() {
                    "" => customer.name.clone(),
                    alt => alt.to_string(),
                };
                Some(Logo {
                    path: crate::media::path(&medium.token, &medium.filename),
                    token: medium.token,
                    mime,
                    alt,
                    data,
                    width,
                    height,
                    dark: None,
                })
            }
            Ok(None) => None,
            Err(e) => {
                tracing::error!("read newsletter logo: {e}");
                None
            }
        }
    }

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
                tracing::error!("Read signup mail: {e}");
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
    customer: &Customer,
    n: &Newsletter,
    sender: &str,
    to: &str,
    link: &str,
) -> Mail {
    let several = n.liste().is_some();
    let note = crate::retention::note_for(&store.fuer(customer.id), to).await;
    let default = || {
        let t = default_template(Kind::Confirm, several, false);
        match note {
            Some(_) => with_deletion_note(t),
            None => t,
        }
    };
    let t = store
        .signup_mail_live(n.id, Kind::Confirm, default)
        .await
        .unwrap_or_else(default);
    let values = Values {
        deletion_note: note.clone().unwrap_or_default(),
        customer: sender.into(),
        newsletter: newsletter_name(n),
        confirm_link: link.into(),
        ..Values::default()
    };
    let footer = Footer {
        logo: store.newsletter_logo(customer).await,
        images: store
            .block_logos(customer, t.blocks.as_deref().unwrap_or_default())
            .await,
        ..confirm_footer(customer, sender, None)
    };
    render(&t, &values, &footer, customer.color(), to)
}

fn confirm_footer(customer: &Customer, sender: &str, tag: Option<&str>) -> Footer {
    let sender = sender_name(sender, &customer.contact());
    let at = if generic_sender(&sender) {
        String::new()
    } else {
        format!(" {}", after_bei(&sender))
    };
    Footer {
        reason: match tag {
            Some(tag) => format!(
                "Sie erhalten diese E-Mail, weil diese Adresse{at} für „{tag}“ eingetragen wurde."
            ),
            None => format!(
                "Sie erhalten diese E-Mail, weil diese Adresse für {} eingetragen wurde.",
                newsletter_of(&sender)
            ),
        },
        ..Footer::for_customer(customer)
    }
}

/// The welcome mail after a confirmation; `None` when it is switched off for this newsletter.
pub async fn newsletter_welcome(
    store: &Store,
    customer: &Customer,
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
        unsubscribe_link: link.clone(),
        ..Values::default()
    };
    let footer = Footer {
        logo: store.newsletter_logo(customer).await,
        images: store
            .block_logos(customer, t.blocks.as_deref().unwrap_or_default())
            .await,
        ..welcome_footer(customer, sender, n.liste(), link, headers)
    };
    Some(render(
        &t,
        &values,
        &footer,
        customer.color(),
        &contact.email,
    ))
}

fn welcome_footer(
    customer: &Customer,
    sender: &str,
    list: Option<&str>,
    link: String,
    headers: Vec<(String, String)>,
) -> Footer {
    let sender = sender_name(sender, &customer.contact());
    let from = if generic_sender(&sender) {
        String::new()
    } else {
        format!(" {}", after_von(&sender))
    };
    Footer {
        reason: match list {
            Some(name) => {
                format!("Sie erhalten diese E-Mail, weil Sie „{name}“{from} abonniert haben.")
            }
            None => format!(
                "Sie erhalten diese E-Mail, weil Sie {} abonniert haben.",
                newsletter_of(&sender)
            ),
        },
        link: Some((crate::mailer::abmelde_text(list), link)),
        headers,
        ..Footer::for_customer(customer)
    }
}

/// The info mail to a confirmed subscriber who signed up again; `tag` is the display name when the form
/// brought a new one.
pub async fn already_subscribed(
    store: &Store,
    customer: &Customer,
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
        unsubscribe_link: link.clone(),
        ..Values::default()
    };
    let footer = Footer {
        logo: store.newsletter_logo(customer).await,
        images: store
            .block_logos(customer, t.blocks.as_deref().unwrap_or_default())
            .await,
        ..welcome_footer(customer, sender, n.liste(), link, headers)
    };
    render(&t, &values, &footer, customer.color(), &contact.email)
}

/// The confirmation mail of an entry for a tag, always the standard text; `links` are (confirm, "Austragen").
pub async fn tag_confirm(
    store: &Store,
    customer: &Customer,
    tag: &crate::tags::Tag,
    sender: &str,
    to: &str,
    links: (String, String),
) -> Mail {
    let mut t = tag_template();
    let note = crate::retention::note_for(&store.fuer(customer.id), to).await;
    if let Some(note) = &note {
        t.text = t.text.replace(
            "müssen Sie nichts tun.",
            &format!("müssen Sie nichts tun. {note}"),
        );
    }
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
    render(&t, &values, &footer, customer.color(), to)
}

fn unsubscribe_link_footer(customer: &Customer, sender: &str) -> Footer {
    let sender = sender_name(sender, &customer.contact());
    let at = if generic_sender(&sender) {
        String::new()
    } else {
        format!(" {}", after_bei(&sender))
    };
    Footer {
        reason: format!(
            "Sie erhalten diese E-Mail, weil für diese Adresse ein neuer Abmeldelink{at} angefordert wurde."
        ),
        ..Footer::for_customer(customer)
    }
}

/// The mail "Neuer Abmelde-Link". With one newsletter it carries the one-click headers; `abos` (name, token) is
/// only filled with several: then `{{unsubscribe_link}}` lists one link per subscribed newsletter, and the text of
/// the customer's first newsletter applies.
pub async fn unsubscribe_link_mail(
    store: &Store,
    customer: &Customer,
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
    let mut unsubscribe_links = vec![];
    let (link, headers) = if abos.is_empty() {
        (link, headers)
    } else {
        let links: Vec<String> = abos
            .iter()
            .map(|(name, token)| {
                let link = crate::links::unsubscribe(public_url, token).0;
                let label = crate::mailer::abmelde_text(Some(name));
                unsubscribe_links.push((name.clone(), link.clone()));
                format!("{label}:\n{link}")
            })
            .collect();
        // Which newsletter one click would leave is unclear: no one-click headers.
        (links.join("\n\n"), vec![])
    };
    let values = Values {
        customer: sender.into(),
        newsletter: newsletter_name(n),
        unsubscribe_link: link,
        unsubscribe_links,
        ..Values::default()
    };
    let footer = Footer {
        logo: store.newsletter_logo(customer).await,
        images: store
            .block_logos(customer, t.blocks.as_deref().unwrap_or_default())
            .await,
        headers,
        ..unsubscribe_link_footer(customer, sender)
    };
    render(&t, &values, &footer, customer.color(), &contact.email)
}

/// What a reader page needs besides its text: the newsletter (`None`: the customer's first one) and the values.
pub struct PageInput<'a> {
    pub customer: &'a Customer,
    pub newsletter: Option<&'a Newsletter>,
    pub sender: &'a str,
    /// The newsletter's signup page (`Mandant::signup_url`), for the link back to it.
    pub signup_url: &'a str,
    /// Name of the tag a preregistration page is about; empty elsewhere.
    pub tag: &'a str,
}

/// The newsletter's own published version of a page, otherwise the default, with its placeholder values.
async fn live_page(store: &Store, kind: Kind, p: &PageInput<'_>) -> (Template, Values) {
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
    let topic = n.map_or_else(|| p.customer.texts().topic, |n| n.texte(p.customer).topic);
    let default = || default_template(kind, several, !topic.trim().is_empty());
    let t = match n {
        Some(n) => store
            .signup_mail_live(n.id, kind, default)
            .await
            .unwrap_or_else(default),
        None => default(),
    };
    let values = Values {
        // On the signup page the contact name stands in for a sender that only says "Newsletter".
        customer: match kind {
            Kind::PageSignup => sender_name(p.sender, &p.customer.contact()),
            _ => p.sender.into(),
        },
        newsletter: n.map(newsletter_name).unwrap_or_default(),
        topic: topic.clone(),
        signup_link: p.signup_url.to_string(),
        ..Values::default()
    };
    (t, values)
}

/// Colour, images, logo and footer of a page. Images load from the address the page is on.
pub(crate) async fn page_settings(
    store: &Store,
    t: &Template,
    customer: &Customer,
) -> PageSettings {
    let blocks = t.blocks.as_deref().unwrap_or_default();
    let mut ctx = store
        .mail_context(blocks, "")
        .await
        .unwrap_or_else(|_| crate::mail_blocks::Context::new(customer.color()));
    if !is_whole(blocks) {
        return PageSettings { ctx, logo: None };
    }
    let logo = store.newsletter_page_logo(customer).await;
    let footer = Footer::for_customer(customer);
    ctx.frame = Some(FrameValues {
        logo: logo.as_ref().map_or_else(String::new, |l| {
            crate::mail_blocks::page_logo_html(&l.src, &l.alt, (l.width, l.height), None)
        }),
        reason: String::new(),
        contact: crate::mail_blocks::page_small(&footer.part_markup(Part::Contact)),
        legal: crate::mail_blocks::page_small(&footer.part_markup(Part::Legal)),
    });
    PageSettings { ctx, logo }
}

fn without_signup_link(t: &mut Template) {
    if let Some(blocks) = t.blocks.as_mut() {
        blocks.retain(|b| {
            !serde_json::to_string(b).is_ok_and(|json| json.contains(SIGNUP_LINK.code))
        });
    }
}

/// A confirmation page as readers get it now.
pub async fn reader_page(store: &Store, kind: Kind, p: &PageInput<'_>) -> Page {
    let (mut t, values) = live_page(store, kind, p).await;
    // No signup page, no way back to it: blocks that link there are left out.
    if !p.customer.signup_page {
        without_signup_link(&mut t);
    }
    render_page(&t, &values, &page_settings(store, &t, p.customer).await)
}

/// The signup page as readers get it now.
pub async fn signup_page(store: &Store, p: &PageInput<'_>) -> SignupForm {
    let (t, values) = live_page(store, Kind::PageSignup, p).await;
    render_signup(&t, &values, &page_settings(store, &t, p.customer).await)
}

/// The page after signing up for several newsletters at once: the customer's own where published.
pub async fn reader_page_several(store: &Store, p: &PageInput<'_>) -> Page {
    let (t, values) = live_page(store, Kind::PagePendingSeveral, p).await;
    // As delivered it carries no logo or footer of its own: the reader app's frame goes around.
    let settings = if t == pending_several() {
        PageSettings::default()
    } else {
        page_settings(store, &t, p.customer).await
    };
    render_page(&t, &values, &settings)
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
    customer: &Customer,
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
        tag: "Vortragsreihe".into(),
        confirm_link: test.clone(),
        ..Values::default()
    };
    let values = Values {
        unsubscribe_link: test.clone(),
        unsubscribe_links: match newsletter.liste() {
            Some(name) if kind == Kind::UnsubscribeLink => {
                vec![(name.to_string(), test.clone())]
            }
            _ => vec![],
        },
        signup_link: test.clone(),
        team: match kind {
            Kind::Invitation => TeamValues::invitation(&test, "48 Stunden"),
            Kind::SendReport => TeamValues::report(&team::sample_report(&test)),
            Kind::AccessNotice => TeamValues::access(&test),
            k if k.is_account() => TeamValues::of(installation::sample_values(k, &test)),
            _ => TeamValues::default(),
        },
        ..values
    };
    let footer = match kind {
        Kind::Confirm => confirm_footer(customer, sender, None),
        Kind::Welcome => welcome_footer(customer, sender, newsletter.liste(), test, vec![]),
        Kind::UnsubscribeLink => unsubscribe_link_footer(customer, sender),
        Kind::AlreadySubscribed => {
            welcome_footer(customer, sender, newsletter.liste(), test, vec![])
        }
        Kind::Invitation | Kind::SendReport | Kind::AccessNotice => team::footer(customer),
        k if k.is_account() => installation::bare_footer(),
        // Pages bring their frame in the reader app; they have no mail footer.
        _ => Footer::default(),
    };
    (values, footer)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn phone_link_drops_the_national_zero_after_a_country_code() {
        assert_eq!(dial("+49 (0)30 1234567"), "tel:+49301234567");
        assert_eq!(dial("(030) 123-45 67"), "tel:0301234567");
    }

    fn values() -> Values {
        Values {
            customer: "Beispielpraxis".into(),
            newsletter: "Patienteninfo".into(),
            tag: "Shop".into(),
            topic: "Neuigkeiten".into(),
            confirm_link: "https://n.example.test/confirm?t=abc".into(),
            ..Values::default()
        }
    }

    #[test]
    fn defaults_are_valid_and_say_the_point() {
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
            "#0054a3",
            "a@example.test",
        );
        assert_eq!(m.subject, "Bitte bestätigen Sie Ihre Newsletter-Anmeldung");
        assert!(
            m.body.contains("Newsletter von der Beispielpraxis."),
            "{}",
            m.body
        );
        assert!(m.body.contains("Der Link gilt 7 Tage."), "{}", m.body);
        assert!(
            m.body.contains("https://n.example.test/confirm?t=abc"),
            "{}",
            m.body
        );
    }

    /// Card 13A8087A: no rule under the logo in any of the four system mails as they are shipped.
    #[test]
    fn default_system_mails_draw_no_line_under_the_logo() {
        let footer = Footer {
            logo: Some(Logo {
                token: "t".into(),
                path: String::new(),
                mime: "image/png".into(),
                data: Vec::new(),
                alt: "Beispielpraxis".into(),
                width: 72,
                height: 72,
                dark: None,
            }),
            ..Footer::default()
        };
        for kind in [
            Kind::Confirm,
            Kind::Welcome,
            Kind::UnsubscribeLink,
            Kind::AlreadySubscribed,
        ] {
            let t = default_template(kind, false, true);
            let html = render(&t, &values(), &footer, "#0054a3", "a@example.test")
                .html
                .expect("html mail");
            for rule in ["<hr", "border-top", "border-bottom"] {
                assert!(!html.contains(rule), "{kind:?} draws {rule}: {html}");
            }
        }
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
            msg.contains("Absender, Newsletter, Gültigkeit, Löschhinweis, Bestätigungslink"),
            "{msg}"
        );
        assert_eq!(msg.matches("{{").count(), 1, "{msg}");
        // The welcome mail has no confirmation link, and the topic only exists there.
        assert!(validate(Kind::Welcome, &t("Hallo {{topic}}", None)).is_ok());
        assert!(validate(Kind::Welcome, &t("{{confirm_link}}", None)).is_err());
        assert!(validate(Kind::Confirm, &t("{{topic}} {{confirm_link}}", None)).is_err());
    }

    /// Card C8BCAEE4: everything the frame adds to the confirmation mail becomes blocks of the mail.
    fn full_footer() -> Footer {
        let logo = |token: &str| Logo {
            token: token.into(),
            path: String::new(),
            mime: "image/png".into(),
            data: vec![1],
            alt: "Beispielpraxis".into(),
            width: 120,
            height: 40,
            dark: None,
        };
        Footer {
            reason: "Sie erhalten diese E-Mail, weil diese Adresse eingetragen wurde.".into(),
            imprint: Some("https://praxis.example.test/impressum".into()),
            privacy: Some("https://praxis.example.test/datenschutz".into()),
            contact: Contact {
                name: Some("Beispielpraxis".into()),
                street: Some("Musterweg 1".into()),
                city: Some("12345 Musterstadt".into()),
                phone: Some("+49 (0)30 1234567".into()),
                email: Some("info@praxis.example.test".into()),
                website: Some("https://praxis.example.test/".into()),
            },
            logo: Some(Logo {
                dark: Some(Box::new(logo("dark"))),
                ..logo("light")
            }),
            ..Footer::default()
        }
    }

    fn sent(t: &Template, footer: &Footer) -> Mail {
        render(t, &values(), footer, "#0054a3", "a@example.test")
    }

    #[test]
    fn the_editable_confirmation_mail_goes_out_exactly_as_before() {
        let footer = full_footer();
        let mut own = default_template(Kind::Confirm, true, false);
        own.text = "Mein eigener Text: {{confirm_link}}\n".into();
        for t in [default_template(Kind::Confirm, false, false), own] {
            let open = editable(&t);
            let blocks = open.blocks.as_ref().expect("blocks");
            assert!(
                matches!(blocks[0], Block::Page { whole: true, .. }),
                "{blocks:?}"
            );
            assert!(matches!(blocks[1], Block::Logo { .. }), "{blocks:?}");
            for part in [Part::LinkFallback, Part::Reason, Part::Contact, Part::Legal] {
                assert!(
                    blocks
                        .iter()
                        .any(|b| matches!(b, Block::Small { part: Some(p), .. } if *p == part)),
                    "{part:?} missing: {blocks:?}"
                );
            }
            let (before, after) = (sent(&t, &footer), sent(&open, &footer));
            assert_eq!(after.html, before.html);
            assert_eq!(after.body, before.body);
            assert_eq!(after.inline.len(), before.inline.len());
            // Opening it twice changes nothing.
            assert_eq!(editable(&open), open);
        }
    }

    /// Card 7B2A7130: welcome mail, new unsubscribe link (one and several newsletters) and "already subscribed"
    /// open with every part as a block and go out byte for byte as before.
    #[test]
    fn the_editable_other_mails_go_out_exactly_as_before() {
        for kind in [
            Kind::Welcome,
            Kind::UnsubscribeLink,
            Kind::AlreadySubscribed,
        ] {
            for several in [false, true] {
                let mut footer = full_footer();
                let mut v = values();
                v.unsubscribe_link = "https://n.example.test/unsubscribe?token=u".into();
                if kind == Kind::UnsubscribeLink {
                    if several {
                        v.unsubscribe_links = vec![
                            ("Rezepte".into(), v.unsubscribe_link.clone()),
                            ("Kurse".into(), v.unsubscribe_link.clone()),
                        ];
                        // As the sending fills it: the list of all of them.
                        let url = v.unsubscribe_link.clone();
                        v.unsubscribe_link = format!(
                            "Von „Rezepte“ abmelden:\n{url}\n\nVon „Kurse“ abmelden:\n{url}"
                        );
                    }
                } else {
                    footer.link = Some(("Abmelden".into(), v.unsubscribe_link.clone()));
                }
                let t = default_template(kind, several, true);
                let open = editable(&unsubscribe_as_button(t.clone()));
                assert!(
                    is_whole(open.blocks.as_deref().expect("blocks")),
                    "{kind:?}"
                );
                let send = |t: &Template| render(t, &v, &footer, "#0054a3", "a@example.test");
                let (before, after) = (send(&t), send(&open));
                assert_eq!(after.html, before.html, "{kind:?} {several}");
                assert_eq!(after.body, before.body, "{kind:?} {several}");
                assert_eq!(after.inline.len(), before.inline.len(), "{kind:?}");
                validate(kind, &open).unwrap_or_else(|e| panic!("{kind:?}: {e:?}"));
            }
        }
    }

    /// Several newsletters: label and help line of the buttons are those of the blocks, in HTML and text.
    #[test]
    fn several_newsletters_take_button_label_and_help_line_from_the_blocks() {
        let links = [
            ("A", "https://n.example.test/u?t=a_b_c"),
            ("B", "https://n.example.test/u?t=d_e_f"),
        ];
        let v = Values {
            unsubscribe_links: links.map(|(n, u)| (n.to_string(), u.to_string())).to_vec(),
            ..values()
        };
        let open = editable(&default_template(Kind::UnsubscribeLink, false, false));
        let with = |label: &str, help: &str, help_first: bool| {
            let mut blocks = open.blocks.clone().expect("blocks");
            let at = blocks
                .iter()
                .position(|b| matches!(b, Block::Button { .. }))
                .expect("button");
            let Block::Button { label: l, .. } = &mut blocks[at] else {
                unreachable!()
            };
            *l = label.into();
            let Block::Small { text, .. } = &mut blocks[at + 1] else {
                panic!("help line")
            };
            *text = help.into();
            if help_first {
                let line = blocks.remove(at + 1);
                blocks.insert(at - 1, line);
            }
            let mut t = open.clone();
            t.text = crate::mail_blocks::render_text(&blocks);
            t.blocks = Some(blocks);
            render(&t, &v, &Footer::default(), "#0054a3", "a@example.test")
        };
        let m = with(
            "Raus aus {{newsletter}}",
            "Oder hier: {{unsubscribe_link}}",
            false,
        );
        let html = m.html.unwrap();
        for (name, url) in links {
            assert!(html.contains(&format!("Raus aus {name}</a>")), "{html}");
            assert!(html.contains(&format!("Oder hier: {url}")), "{html}");
            assert!(
                m.body.contains(&format!("Raus aus {name}:\n{url}")),
                "{}",
                m.body
            );
        }
        assert!(
            !html.contains("Falls der Knopf") && !html.contains("{{"),
            "{html}"
        );
        // Without the placeholder the name is added; a removed or moved help line is not replaced by a fixed one.
        let m = with("Abmelden", "", false);
        let html = m.html.unwrap();
        assert!(html.contains("Abmelden – B</a>"), "{html}");
        assert_eq!(
            html.matches("Falls der Knopf nicht geht").count(),
            2,
            "{html}"
        );
        let html = with("Abmelden", "", true).html.unwrap();
        for (_, url) in links {
            assert_eq!(html.matches(&format!(">{url}</a>")).count(), 1, "{html}");
        }
        let mut t = open.clone();
        t.blocks.as_mut().unwrap().retain(|b| {
            !matches!(
                b,
                Block::Small {
                    part: Some(Part::LinkFallback),
                    ..
                }
            )
        });
        t.text = crate::mail_blocks::render_text(t.blocks.as_deref().unwrap());
        let html = render(&t, &v, &Footer::default(), "#0054a3", "a@example.test")
            .html
            .unwrap();
        assert!(!html.contains("Falls der Knopf"), "{html}");
    }

    #[test]
    fn every_frame_part_of_the_confirmation_mail_can_be_changed_moved_and_removed() {
        let footer = full_footer();
        let open = editable(&default_template(Kind::Confirm, false, false));
        let with = |change: &dyn Fn(&mut Vec<Block>)| {
            let mut blocks = open.blocks.clone().expect("blocks");
            change(&mut blocks);
            let mut t = open.clone();
            t.text = crate::mail_blocks::render_text(&blocks);
            t.blocks = Some(blocks);
            sent(&t, &footer)
        };
        let is = |part: Part| move |b: &Block| matches!(b, Block::Small { part: Some(p), .. } if *p == part);

        let no_logo = with(&|b| b.retain(|b| !matches!(b, Block::Logo { .. })));
        assert!(!no_logo.html.as_ref().unwrap().contains("<img"));
        assert!(no_logo.inline.is_empty());

        // The legal line removed: gone in HTML and text.
        let no_legal = with(&|b| b.retain(|b| !is(Part::Legal)(b)));
        assert!(!no_legal.html.as_ref().unwrap().contains("impressum"));
        assert!(!no_legal.body.contains("impressum"), "{}", no_legal.body);
        assert!(no_legal.body.contains("Musterweg 1"), "{}", no_legal.body);

        // Own words instead of the settings, in both versions.
        let own = with(&|b| {
            for x in b.iter_mut() {
                if let Block::Small {
                    part: Some(Part::Contact),
                    text,
                    ..
                } = x
                {
                    *text = "Praxis am Park".into();
                }
            }
        });
        assert!(own.html.as_ref().unwrap().contains("Praxis am Park"));
        assert!(!own.html.as_ref().unwrap().contains("Musterweg"));
        assert!(own.body.contains("Praxis am Park") && !own.body.contains("Musterweg"));

        // Moved above the button: it stands there.
        let moved = with(&|b| {
            let at = b.iter().position(is(Part::Reason)).unwrap();
            let reason = b.remove(at);
            b.insert(2, reason);
        });
        let html = moved.html.unwrap();
        assert!(html.find("weil diese Adresse").unwrap() < html.find("Fast geschafft").unwrap());

        // Background, card colour and width.
        let painted = with(&|b| {
            b[0] = Block::Page {
                background: Some("#112233".into()),
                card: crate::mail_blocks::Frame {
                    background: Some("#fff4d6".into()),
                    ..Default::default()
                },
                width: Some(480),
                look: Default::default(),
                whole: true,
            };
        });
        let html = painted.html.unwrap();
        assert!(html.contains("background:#112233"), "{html}");
        assert!(html.contains("background:#fff4d6"), "{html}");
        assert!(html.contains("max-width:480px"), "{html}");
    }

    #[test]
    fn the_help_line_goes_out_wherever_it_stands_as_long_as_there_is_a_button() {
        let footer = full_footer();
        let open = editable(&default_template(Kind::Confirm, false, false));
        let mut blocks = open.blocks.clone().expect("blocks");
        let at = blocks
            .iter()
            .position(|b| {
                matches!(
                    b,
                    Block::Small {
                        part: Some(Part::LinkFallback),
                        ..
                    }
                )
            })
            .unwrap();
        let line = blocks.remove(at);
        blocks.insert(1, line);
        let mut t = open.clone();
        t.text = crate::mail_blocks::render_text(&blocks);
        t.blocks = Some(blocks.clone());
        let html = sent(&t, &footer).html.unwrap();
        assert!(html.contains("Falls der Knopf nicht geht"), "{html}");

        // Without any button there is nothing to help with: not sent, and the editor says so.
        blocks.retain(|b| !matches!(b, Block::Button { .. }));
        let parts =
            crate::mail_blocks::canvas_parts(&blocks, &crate::mail_blocks::Context::new("#0054a3"));
        assert!(
            parts[1].contains("nur, wenn die Mail einen Knopf hat"),
            "{}",
            parts[1]
        );
    }

    #[test]
    fn own_text_does_not_save_a_confirmation_mail_whose_html_lost_the_link() {
        let open = editable(&default_template(Kind::Confirm, false, false));
        assert!(validate(Kind::Confirm, &open).is_ok());
        let mut t = open.clone();
        t.text = "Selbst geschrieben: {{confirm_link}}".into();
        assert!(validate(Kind::Confirm, &t).is_ok());
        t.blocks
            .as_mut()
            .unwrap()
            .retain(|b| !matches!(b, Block::Button { .. }));
        t.html = None;
        let (field, message) = validate(Kind::Confirm, &t).unwrap_err();
        assert_eq!(field, "blocks", "{message}");
        assert!(message.contains("Bestätigungslink"), "{message}");
    }

    #[test]
    fn footer_under_own_html_brings_its_own_background_light_and_dark() {
        let t = Template {
            subject: "Hallo".into(),
            text: "Text".into(),
            html: Some("<html><body style=\"background:#12171c\">x</body></html>".into()),
            blocks: None,
        };
        let footer = Footer {
            reason: "Darum.".into(),
            ..Footer::default()
        };
        let html = render(&t, &values(), &footer, "#0054a3", "a@example.test")
            .html
            .unwrap();
        // Readable on any surface of the person's own design: never only a text colour.
        assert!(html.contains("background:#ffffff;color:#5f6670"), "{html}");
        assert!(
            html.contains("prefers-color-scheme: dark")
                && html.contains(
                    ".nl-own-footer{background:#1d242b!important;color:#b6bec8!important}"
                ),
            "{html}"
        );
    }

    #[test]
    fn footer_is_always_added_and_html_values_are_escaped() {
        let footer = Footer {
            reason: "Darum.".into(),
            link: Some(("Austragen".into(), "https://n.example.test/raus".into())),
            imprint: Some("https://praxis.example.test/impressum".into()),
            privacy: None,
            headers: vec![],
            ..Footer::default()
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
        let m = render(&t, &v, &footer, "#0054a3", "a@example.test");
        assert_eq!(m.subject, "Hallo A & B");
        assert!(m.body.ends_with("-- \nDarum.\nAustragen: https://n.example.test/raus\nImpressum: https://praxis.example.test/impressum\n"), "{}", m.body);
        let html = m.html.unwrap();
        assert!(html.contains("<p>A &amp; B</p>"), "{html}");
        assert!(
            html.contains("Impressum</a></p></div></body></html>"),
            "{html}"
        );
    }

    #[test]
    fn logo_fits_wide_and_tall_without_growing() {
        assert_eq!(logo_size(160, 64), (160, 64));
        assert_eq!(logo_size(320, 128), (180, 72));
        assert_eq!(logo_size(900, 128), (180, 26));
        assert_eq!(logo_size(200, 300), (48, 72));
        assert_eq!(logo_size(40, 40), (40, 40));
    }

    #[test]
    fn sender_names_get_their_article_after_von_and_bei() {
        for (name, von, bei) in [
            (
                "Beispielpraxis",
                "von der Beispielpraxis",
                "bei der Beispielpraxis",
            ),
            (
                "Praxisklinik am Beispielweg",
                "von der Praxisklinik am Beispielweg",
                "bei der Praxisklinik am Beispielweg",
            ),
            (
                "Verein am Beispielweg",
                "vom Verein am Beispielweg",
                "beim Verein am Beispielweg",
            ),
            (
                "Beispielzentrum",
                "vom Beispielzentrum",
                "beim Beispielzentrum",
            ),
            // Unknown words and names that bring their article stay as they are.
            ("Muster GmbH", "von Muster GmbH", "bei Muster GmbH"),
            ("Die Praxis", "von Die Praxis", "bei Die Praxis"),
        ] {
            assert_eq!(after_von(name), von);
            assert_eq!(after_bei(name), bei);
        }
    }

    #[test]
    fn waiting_pages_never_promise_that_members_get_no_mail() {
        for t in [
            default_template(Kind::PagePending, false, false),
            pending_several(),
        ] {
            assert!(!t.text.contains("keine weitere E-Mail"), "{}", t.text);
            assert!(t.text.contains("nichts weiter tun"), "{}", t.text);
        }
    }

    #[test]
    fn a_generic_sender_never_reads_newsletter_von_newsletter() {
        let customer = Customer {
            contact_name: Some("Beispielpraxis".into()),
            ..Customer::default()
        };
        for (customer, expected) in [
            (customer, "Newsletter von der Beispielpraxis"),
            (Customer::default(), "unseren Newsletter abonniert"),
        ] {
            let footer = welcome_footer(&customer, "Newsletter", None, "u".into(), vec![]);
            let m = render(
                &default_template(Kind::Welcome, false, false),
                &Values {
                    customer: "Newsletter".into(),
                    ..Values::default()
                },
                &footer,
                "#0054a3",
                "a@example.test",
            );
            assert!(m.body.contains(expected), "{}", m.body);
            let all = format!("{} {} {:?}", m.subject, m.body, m.html);
            assert!(!all.contains("Newsletter von Newsletter"), "{all}");
        }
    }

    #[test]
    fn several_newsletters_get_one_button_each() {
        let links = vec![
            ("A".to_string(), "https://n.example.test/a".to_string()),
            ("B".to_string(), "https://n.example.test/b".to_string()),
        ];
        let m = render(
            &default_template(Kind::UnsubscribeLink, true, false),
            &Values {
                unsubscribe_link: "Von A abmelden:\nhttps://n.example.test/a".into(),
                unsubscribe_links: links,
                ..values()
            },
            &Footer::default(),
            "#0054a3",
            "a@example.test",
        );
        let html = m.html.unwrap();
        for part in [
            "Von „A“ abmelden</a>",
            "Von „B“ abmelden</a>",
            "href=\"https://n.example.test/b\"",
        ] {
            assert!(html.contains(part), "{part}: {html}");
        }
        assert!(!html.contains("{{"), "{html}");
    }

    #[test]
    fn every_kind_round_trips_and_pages_are_marked() {
        // Card 336C5489: the system mail "Neuer Abmelde-Link" and four confirmation pages join the signup mails.
        for kind in Kind::ALL {
            assert_eq!(Kind::parse(kind.key()), Some(kind));
            assert!(kind.key().len() <= 20, "{kind:?} fits the column");
        }
        let pages: Vec<Kind> = Kind::ALL
            .into_iter()
            .filter(|k| k.is_page() && !k.is_state() && !k.is_plain_page())
            .collect();
        assert_eq!(
            pages,
            vec![
                Kind::PageSignup,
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
        let p = render_page(&t, &v, &PageSettings::default());
        assert_eq!(p.title, "Sie sind angemeldet");
        assert!(p.html.contains("„A &amp; B“"), "{}", p.html);
        assert!(p.html.contains("mit Neuigkeiten"), "{}", p.html);
        assert!(!p.html.contains("{{"), "{}", p.html);
        // The expired link leads back to the signup page.
        let t = default_template(Kind::PageLinkExpired, false, false);
        let v = Values {
            signup_link: "https://n.example.test/subscribe".into(),
            ..values()
        };
        let p = render_page(&t, &v, &PageSettings::default());
        assert!(
            p.html.contains("href=\"https://n.example.test/subscribe\""),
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
                unsubscribe_link: "https://n.example.test/unsubscribe?token=x".into(),
                ..values()
            },
            &Footer::default(),
            "#0054a3",
            "a@example.test",
        );
        assert_eq!(m.subject, "Vom Newsletter abmelden");
        assert!(
            m.body
                .contains("https://n.example.test/unsubscribe?token=x"),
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
