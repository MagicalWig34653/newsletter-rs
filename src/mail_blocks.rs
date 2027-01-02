//! Mail blocks: the one place that turns a list of blocks into mail HTML and its plain text version.
//!
//! The admin UI and the assistant (MCP) both send blocks; only this module builds HTML from them, so the same
//! blocks always give byte-identical HTML. The HTML uses tables and inline styles so that Outlook, Gmail and
//! Apple Mail show it alike. A newsletter draft may carry its footer as blocks too (`Small` lines); without them the
//! mailer appends the usual footer with the unsubscribe link.

use serde::{Deserialize, Serialize};

mod footer;
mod look;
mod places;
pub use footer::{
    UNSUBSCRIBE_CODE, code_of, draft_content, draft_text, has_own_footer, opened_blocks,
    unsubscribe_link_missing, with_default_footer, without_default_footer,
};
pub(crate) use look::narrow_css;
pub use look::{Border, Font, Frame, LineStyle, Look, MAX_COLUMNS, MAX_FRAMES, Sides};
pub use places::{change_places, place_counts};

/// Most blocks one mail may have.
pub const MAX_BLOCKS: usize = 200;
/// Longest text of one block, in characters.
pub const MAX_TEXT: usize = 20_000;
/// Longest link or button label, in characters.
const MAX_SHORT: usize = 2_000;
/// Longest HTML piece, in bytes (a whole pasted mail fits).
pub const MAX_HTML: usize = 500_000;
/// Most rows of one schedule.
pub const MAX_ROWS: usize = 50;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Align {
    #[default]
    Left,
    Center,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SpacerSize {
    Small,
    #[default]
    Medium,
    Large,
}

/// What a `Small` line stands for. Without own words it is taken from the settings of the newsletter; a removed block
/// is gone from the mail.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Part {
    /// Why the mail comes.
    Reason,
    /// Sender address, phone, e-mail and website.
    Contact,
    /// Imprint and privacy policy.
    Legal,
    /// "Falls der Knopf nicht geht: …" with the address of the button above.
    LinkFallback,
}

impl Part {
    /// The lines at the end of the mail, below the content.
    pub fn is_footer(self) -> bool {
        matches!(self, Part::Reason | Part::Contact | Part::Legal)
    }
}

/// One block of a mail. `text` fields take a small markup: `**bold**`, `*italic*`, `[label](https://…)`, lines
/// starting with `- ` form a list, an empty line starts a new paragraph.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Block {
    Heading {
        text: String,
        #[serde(default)]
        align: Align,
        #[serde(default, skip_serializing_if = "Look::is_plain")]
        look: Look,
    },
    Text {
        text: String,
        #[serde(default)]
        align: Align,
        #[serde(default, skip_serializing_if = "Look::is_plain")]
        look: Look,
    },
    Button {
        label: String,
        url: String,
        #[serde(default)]
        align: Align,
        /// Colour of the button; the accent colour without one. `look.color` colours its words.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        fill: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        radius: Option<u8>,
        /// Space inside the button: top and bottom, left and right.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        padding: Option<[u8; 2]>,
        #[serde(default, skip_serializing_if = "Look::is_plain")]
        look: Look,
    },
    Note {
        text: String,
        #[serde(default, skip_serializing_if = "Look::is_plain")]
        look: Look,
    },
    Divider {
        #[serde(default, skip_serializing_if = "Look::is_plain")]
        look: Look,
    },
    Spacer {
        #[serde(default)]
        size: SpacerSize,
        #[serde(default, skip_serializing_if = "Look::is_plain")]
        look: Look,
    },
    /// An image from "Medien": loaded over its link (default) or sent inside the mail (`embed`).
    Image {
        media: u64,
        #[serde(default)]
        embed: bool,
        /// Optional page the image opens.
        #[serde(default)]
        link: String,
        #[serde(default)]
        align: Align,
        /// Shown width in pixels; as wide as the mail allows without one.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        width: Option<u16>,
        #[serde(default, skip_serializing_if = "Look::is_plain")]
        look: Look,
    },
    /// "Zwei Spalten": an image from "Medien" beside a text; the image is on the left unless `image_right`.
    Columns {
        media: u64,
        #[serde(default)]
        embed: bool,
        text: String,
        #[serde(default)]
        image_right: bool,
        #[serde(default, skip_serializing_if = "Look::is_plain")]
        look: Look,
    },
    /// A part of a pasted mail kept as it was, because converting found no block for it for sure.
    Html {
        html: String,
        #[serde(default, skip_serializing_if = "Look::is_plain")]
        look: Look,
    },
    /// "Zeitplan": one line per time.
    Schedule {
        rows: Vec<Row>,
        /// Colour of the times; the text colour without one.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        time_color: Option<String>,
        /// Colour of the lines between the rows.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        line_color: Option<String>,
        /// Space inside each cell: top and bottom, left and right.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        padding: Option<[u8; 2]>,
        /// Width of the column with the times in pixels.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        time_width: Option<u16>,
        #[serde(default, skip_serializing_if = "Look::is_plain")]
        look: Look,
    },
    /// "Aussehen der Mail": background, the white card and the words of the whole mail; at most one, first.
    Page {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        background: Option<String>,
        #[serde(default)]
        card: Frame,
        /// Width of the card in pixels; 600 without a value.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        width: Option<u16>,
        #[serde(default, skip_serializing_if = "Look::is_plain")]
        look: Look,
        /// The blocks are the whole mail: the program adds no logo and no footer of its own (card C8BCAEE4).
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        whole: bool,
    },
    /// The logo at the top of the confirmation mail. Without a `media` it is the newsletter's logo from the settings.
    Logo {
        #[serde(default)]
        media: u64,
        /// Shown width in pixels; the usual logo size without one.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        width: Option<u16>,
        /// Without one the logo stands flush at the top edge, as mails always had it.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        align: Option<Align>,
        #[serde(default)]
        link: String,
        #[serde(default, skip_serializing_if = "Look::is_plain")]
        look: Look,
    },
    /// A small grey line: the footer lines of the confirmation mail and own ones beside them.
    Small {
        /// Own words (the small markup); empty: from the settings of the newsletter, see `part`.
        #[serde(default)]
        text: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        part: Option<Part>,
        #[serde(default, skip_serializing_if = "Look::is_plain")]
        look: Look,
    },
    /// The signup form (card E2A85267): only on the signup page, exactly once. It can be moved, not removed; its
    /// words are the person's. The later four are empty until somebody changes them (`FormWords`).
    Form {
        email_label: String,
        #[serde(default)]
        email_placeholder: String,
        button_label: String,
        consent_text: String,
        /// How to unsubscribe, behind the consent and part of the recorded wording.
        #[serde(default, skip_serializing_if = "String::is_empty")]
        consent_hint: String,
        /// With several newsletters: the question above the list, the button for the others, the note below.
        #[serde(default, skip_serializing_if = "String::is_empty")]
        choice_title: String,
        #[serde(default, skip_serializing_if = "String::is_empty")]
        choice_more: String,
        #[serde(default, skip_serializing_if = "String::is_empty")]
        choice_hint: String,
    },
    /// The numbers of a finished send, only in its report; empty labels are the usual ones.
    SendNumbers {
        #[serde(default, skip_serializing_if = "String::is_empty")]
        sent: String,
        #[serde(default, skip_serializing_if = "String::is_empty")]
        skipped: String,
        #[serde(default, skip_serializing_if = "String::is_empty")]
        failed: String,
    },
    /// The addresses a send did not reach, only in its report. Without a `hint` the program gives its own advice.
    Unreachable {
        #[serde(default, skip_serializing_if = "String::is_empty")]
        title: String,
        #[serde(default, skip_serializing_if = "String::is_empty")]
        hint: String,
    },
    /// The buttons, fields and conditional sentences of a state of the reader pages (`signup_mails::states`).
    /// A part that is not there is absent; `button` and `email_label` cannot be emptied.
    Controls {
        /// Shown while the page confirms by itself.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        waiting: Option<String>,
        /// Beside the button, or the sentence of the usual case.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        prompt: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        email_label: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        button: Option<String>,
        /// The sentence of the other case: too many requests altogether, no signup page, an unsubscribe link.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        alternative: Option<String>,
        /// A second button below the first: leaving the newsletter, too.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        second_button: Option<String>,
    },
    /// The other newsletters somebody still gets, on the page after unsubscribing; empty words are the usual ones.
    Others {
        #[serde(default, skip_serializing_if = "String::is_empty")]
        title: String,
        #[serde(default, skip_serializing_if = "String::is_empty")]
        button: String,
        /// Said once the button was pressed.
        #[serde(default, skip_serializing_if = "String::is_empty")]
        done: String,
    },
}

/// One line of a schedule. `text` takes the small markup of a text line.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Row {
    #[serde(default)]
    pub time: String,
    pub text: String,
}

/// The usual words of an `Others` block: title, button, and what the page says afterwards.
pub const OTHERS_WORDS: [&str; 3] = [
    "Sie erhalten noch:",
    "Auch von allen anderen Newslettern abmelden",
    "Sie sind jetzt auch von allen anderen Newslettern abgemeldet.",
];

/// The usual labels of `SendNumbers` and the title of `Unreachable`.
pub const NUMBER_LABELS: [&str; 3] = [
    "Gesendet",
    "Übersprungen (inzwischen abgemeldet)",
    "Nicht erreichbar",
];
pub const UNREACHABLE_TITLE: &str = "Nicht erreichbare Adressen";
const NUMBER_CODES: [&str; 3] = ["{{sent}}", "{{skipped}}", "{{failed}}"];

/// One's own words, or the usual ones.
pub fn or_usual<'a>(own: &'a str, usual: &'a str) -> &'a str {
    match own.trim() {
        "" => usual,
        own => own,
    }
}

/// Shown behind the consent sentence unless the form says it in other words, and part of the recorded wording:
/// without such a hint no consent.
pub const CONSENT_HINT: &str = "Die Abmeldung ist jederzeit über den Link in jeder E-Mail möglich.";

/// What the program knows of an image from "Medien" when it builds a mail.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImageRef {
    /// Link on the system address; sending rewrites it to the customer's address.
    pub link: String,
    pub token: String,
    pub alt: String,
    pub width: u32,
    pub height: u32,
    pub mime: String,
    pub bytes: u64,
}

impl ImageRef {
    /// Content-ID of the image when it is sent inside the mail; holds the token, so "Medien" finds the use.
    pub fn cid(&self) -> String {
        format!("media-{}@newsletter", self.token)
    }
}

/// Everything a mail is built with besides its blocks: the accent colour and the images of "Medien".
#[derive(Debug, Clone, Default)]
pub struct Context {
    pub accent: String,
    /// Font choice of the newsletter; `None`: the font mails always had.
    pub font: Option<String>,
    pub images: std::collections::HashMap<u64, ImageRef>,
    /// Set for the signup page only: everywhere else a `Block::Form` is refused.
    pub allow_form: bool,
    /// Set for the page after unsubscribing only: everywhere else a `Block::Others` is refused.
    pub allow_others: bool,
    /// Set for the state pages only: everywhere else a `Block::Controls` is refused.
    pub allow_controls: bool,
    /// Set for the report after sending only: numbers and unreachable addresses.
    pub allow_report: bool,
    /// Set for the mails and pages under "Mails an Leser" only: everywhere else `Block::Logo` is refused.
    pub allow_frame: bool,
    /// What the settings put into `Logo` and `Small` blocks without own words, for showing them one by one.
    pub frame: Option<FrameValues>,
    /// Set while the editor shows a page to readers: its buttons look as the page draws them, not as a mail does.
    pub reader: Option<ReaderLook>,
}

/// What the reader pages draw their button with (light view; the editor's canvas is always light).
#[derive(Debug, Clone)]
pub struct ReaderLook {
    pub fill: String,
    pub on_fill: String,
    pub font: &'static str,
}

impl ReaderLook {
    /// `.page-small` in `app.css`, its links in the colour of the page.
    fn small(&self, inner: &str) -> String {
        format!(
            "<div class=\"reader-small\" style=\"margin:0 0 12px;font-family:{};font-size:14px;line-height:20px;\
             color:#4d5761;overflow-wrap:break-word\">{}</div>\n",
            crate::util::html_escape(self.font),
            inner.replace("color:inherit", &format!("color:{}", self.fill)),
        )
    }

    /// The button of `frontend/src/App.svelte` and `.page-button` in `app.css`. `wide`: the button of the signup
    /// form, as wide as the field above it; other buttons are only that wide where the card is narrow (phone).
    fn button(&self, tag: &str, attrs: &str, label: &str, wide: bool) -> String {
        let width = if wide {
            "width:100%"
        } else {
            // The editor says "100%" in its phone view.
            "min-width:var(--reader-button-min,14rem)"
        };
        format!(
            "<{tag} class=\"reader-button\"{attrs} style=\"display:inline-flex;align-items:center;\
             justify-content:center;box-sizing:border-box;{width};min-height:54px;padding:12px 24px;\
             border:1px solid transparent;border-radius:8px;background:{};color:{};font-family:{};\
             font-size:17px;font-weight:600;line-height:1.375;text-align:center;text-decoration:none\">{label}</{tag}>",
            self.fill,
            self.on_fill,
            crate::util::html_escape(self.font),
        )
    }
}

/// The logo and the footer lines of a newsletter as ready HTML.
#[derive(Debug, Clone, Default)]
pub struct FrameValues {
    pub logo: String,
    pub reason: String,
    pub contact: String,
    pub legal: String,
}

impl Context {
    pub fn new(accent: &str) -> Context {
        Context {
            accent: accent.to_string(),
            font: None,
            images: Default::default(),
            allow_form: false,
            allow_others: false,
            allow_controls: false,
            allow_report: false,
            allow_frame: false,
            frame: None,
            reader: None,
        }
    }

    fn font(&self) -> &'static str {
        crate::theme::mail_font(self.font.as_deref())
    }

    fn color(&self) -> String {
        crate::theme::palette(&self.accent).light[0].clone()
    }
}

/// Embedded images above this size in one mail get a warning (spam check).
pub const EMBED_WARN_BYTES: u64 = 300 * 1000;

/// Media ids of all image blocks.
pub fn media_ids(blocks: &[Block]) -> Vec<u64> {
    let mut ids: Vec<u64> = blocks
        .iter()
        .filter_map(|b| match b {
            Block::Image { media, .. } | Block::Columns { media, .. } => Some(*media),
            Block::Logo { media, .. } if *media != 0 => Some(*media),
            _ => None,
        })
        .collect();
    ids.sort_unstable();
    ids.dedup();
    ids
}

/// The images sent inside the mail, each once.
pub fn embedded<'a>(blocks: &[Block], ctx: &'a Context) -> Vec<&'a ImageRef> {
    let mut ids: Vec<u64> = blocks
        .iter()
        .filter_map(|b| match b {
            Block::Image {
                media, embed: true, ..
            }
            | Block::Columns {
                media, embed: true, ..
            } => Some(*media),
            _ => None,
        })
        .collect();
    ids.sort_unstable();
    ids.dedup();
    ids.iter().filter_map(|id| ctx.images.get(id)).collect()
}

/// Bytes of the images sent inside the mail.
pub fn embedded_bytes(blocks: &[Block], ctx: &Context) -> u64 {
    embedded(blocks, ctx).iter().map(|i| i.bytes).sum()
}

/// Image blocks whose image has no description yet (counted from 1); the test mail waits for them.
pub fn images_without_description(blocks: &[Block], ctx: &Context) -> Vec<usize> {
    blocks
        .iter()
        .enumerate()
        .filter_map(|(i, b)| match b {
            Block::Image { media, .. } | Block::Columns { media, .. } => ctx
                .images
                .get(media)
                .filter(|r| r.alt.trim().is_empty())
                .map(|_| i + 1),
            _ => None,
        })
        .collect()
}

/// Why the test mail cannot go out yet: an image without a description, or `None`.
pub fn missing_description_message(blocks: &[Block], ctx: &Context) -> Option<String> {
    let missing = images_without_description(blocks, ctx);
    let names = match missing.as_slice() {
        [] => return None,
        [one] => format!("Das Bild in Baustein {one} hat"),
        many => format!(
            "Die Bilder in den Bausteinen {} haben",
            many.iter()
                .map(usize::to_string)
                .collect::<Vec<_>>()
                .join(", ")
        ),
    };
    Some(format!(
        "{names} noch keine Beschreibung. Bitte beim Bild eine Beschreibung eingeben: Sie steht da, wo das Bild \
         nicht angezeigt wird, und wird vorgelesen. Dann geht die Test-Mail raus."
    ))
}

impl Block {
    /// Name of the block as the UI shows it.
    pub fn label(&self) -> &'static str {
        match self {
            Block::Heading { .. } => "Überschrift",
            Block::Text { .. } => "Text",
            Block::Button { .. } => "Knopf",
            Block::Note { .. } => "Hinweis-Kasten",
            Block::Divider { .. } => "Trennlinie",
            Block::Spacer { .. } => "Abstand",
            Block::Image { .. } => "Bild",
            Block::Columns { .. } => "Zwei Spalten",
            Block::Html { .. } => "HTML-Stück",
            Block::Schedule { .. } => "Zeitplan",
            Block::Page { .. } => "Aussehen der Mail",
            Block::Form { .. } => "Anmeldeformular",
            Block::Others { .. } => "Weitere Newsletter",
            Block::Controls { .. } => "Knöpfe und Felder",
            Block::SendNumbers { .. } => "Zahlen des Versands",
            Block::Unreachable { .. } => "Nicht erreichbare Adressen",
            Block::Logo { .. } => "Logo",
            Block::Small { part, .. } => match part {
                Some(Part::Reason) => "Grund der Mail",
                Some(Part::Contact) => "Kontakt",
                Some(Part::Legal) => "Impressum und Datenschutz",
                Some(Part::LinkFallback) => "Hilfe zum Knopf",
                None => "Kleine Zeile",
            },
        }
    }

    pub fn look(&self) -> Option<&Look> {
        match self {
            Block::Heading { look, .. }
            | Block::Text { look, .. }
            | Block::Button { look, .. }
            | Block::Note { look, .. }
            | Block::Divider { look }
            | Block::Spacer { look, .. }
            | Block::Image { look, .. }
            | Block::Columns { look, .. }
            | Block::Html { look, .. }
            | Block::Schedule { look, .. }
            | Block::Page { look, .. }
            | Block::Logo { look, .. }
            | Block::Small { look, .. } => Some(look),
            Block::Form { .. }
            | Block::Controls { .. }
            | Block::Others { .. }
            | Block::SendNumbers { .. }
            | Block::Unreachable { .. } => None,
        }
    }

    pub fn look_mut(&mut self) -> Option<&mut Look> {
        match self {
            Block::Heading { look, .. }
            | Block::Text { look, .. }
            | Block::Button { look, .. }
            | Block::Note { look, .. }
            | Block::Divider { look }
            | Block::Spacer { look, .. }
            | Block::Image { look, .. }
            | Block::Columns { look, .. }
            | Block::Html { look, .. }
            | Block::Schedule { look, .. }
            | Block::Page { look, .. }
            | Block::Logo { look, .. }
            | Block::Small { look, .. } => Some(look),
            Block::Form { .. }
            | Block::Controls { .. }
            | Block::Others { .. }
            | Block::SendNumbers { .. }
            | Block::Unreachable { .. } => None,
        }
    }
}

/// Parses blocks from JSON, with a message for people on error.
pub fn parse(json: &str) -> Result<Vec<Block>, String> {
    serde_json::from_str(json).map_err(|e| format!("Die Bausteine sind nicht lesbar: {e}"))
}

/// Checks blocks before they are saved. The message names the block (counted from 1).
pub fn validate(blocks: &[Block], ctx: &Context) -> Result<(), String> {
    if blocks.len() > MAX_BLOCKS {
        return Err(format!("Höchstens {MAX_BLOCKS} Bausteine je Mail."));
    }
    for (i, b) in blocks.iter().enumerate() {
        let fail = |msg: &str| Err(format!("Baustein {} ({}): {msg}", i + 1, b.label()));
        if let Some(Err(e)) = b.look().map(Look::check) {
            return fail(&e);
        }
        match b {
            Block::Schedule {
                rows,
                time_color,
                line_color,
                time_width,
                ..
            } => {
                for c in [time_color, line_color].into_iter().flatten() {
                    if let Err(e) = look::check_color(c) {
                        return fail(&e);
                    }
                }
                if time_width.is_some_and(|w| !(40..=400).contains(&w)) {
                    return fail("Die Zeitspalte ist 40 bis 400 Pixel breit.");
                }
                if rows.is_empty() || rows.len() > MAX_ROWS {
                    return fail(&format!("Ein Zeitplan hat 1 bis {MAX_ROWS} Zeilen."));
                }
                for row in rows {
                    if row.text.trim().is_empty() {
                        return fail("Bitte in jeder Zeile etwas eintragen.");
                    }
                    if row.text.chars().count() > MAX_SHORT || row.time.chars().count() > MAX_SHORT
                    {
                        return fail(&format!("Höchstens {MAX_SHORT} Zeichen je Zeile."));
                    }
                    for (_, url) in links(&row.time).into_iter().chain(links(&row.text)) {
                        if !link_ok(&url) {
                            return fail(&format!(
                                "Der Link „{url}“ muss mit https://, http:// oder mailto: beginnen."
                            ));
                        }
                    }
                }
            }
            Block::Page {
                background,
                card,
                width,
                ..
            } => {
                if i != 0 {
                    return fail("„Aussehen der Mail“ gibt es nur einmal, ganz oben.");
                }
                if let Some(Err(e)) = background.as_deref().map(look::check_color) {
                    return fail(&e);
                }
                if let Err(e) = look::check_frame(card) {
                    return fail(&e);
                }
                if width.is_some_and(|w| !(320..=900).contains(&w)) {
                    return fail("Die Breite muss zwischen 320 und 900 Pixel liegen.");
                }
            }
            Block::Heading { text, .. } | Block::Text { text, .. } | Block::Note { text, .. } => {
                if text.trim().is_empty() {
                    return fail("Bitte einen Text eintragen.");
                }
                if text.chars().count() > MAX_TEXT {
                    return fail(&format!("Höchstens {MAX_TEXT} Zeichen."));
                }
                for (_, url) in links(text) {
                    if !link_ok(&url) {
                        return fail(&format!(
                            "Der Link „{url}“ muss mit https://, http:// oder mailto: beginnen."
                        ));
                    }
                }
            }
            Block::Button {
                label, url, fill, ..
            } => {
                if let Some(Err(e)) = fill.as_deref().map(look::check_color) {
                    return fail(&e);
                }
                if label.trim().is_empty() {
                    return fail("Bitte eine Beschriftung eintragen.");
                }
                if label.chars().count() > MAX_SHORT || url.chars().count() > MAX_SHORT {
                    return fail(&format!("Höchstens {MAX_SHORT} Zeichen."));
                }
                if !link_ok(url.trim()) {
                    return fail("Der Link muss mit https://, http:// oder mailto: beginnen.");
                }
            }
            Block::Image { media, link, .. } => {
                if *media == 0 {
                    return fail("Bitte ein Bild wählen.");
                }
                if !ctx.images.contains_key(media) {
                    return fail(
                        "Dieses Bild gibt es unter „Medien“ nicht (mehr). Bitte ein Bild wählen.",
                    );
                }
                if !link.trim().is_empty() && !link_ok(link.trim()) {
                    return fail("Der Link muss mit https://, http:// oder mailto: beginnen.");
                }
            }
            Block::Columns { media, text, .. } => {
                if *media == 0 {
                    return fail("Bitte ein Bild wählen.");
                }
                if !ctx.images.contains_key(media) {
                    return fail(
                        "Dieses Bild gibt es unter „Medien“ nicht (mehr). Bitte ein Bild wählen.",
                    );
                }
                if text.trim().is_empty() {
                    return fail("Bitte einen Text eintragen.");
                }
                if text.chars().count() > MAX_TEXT {
                    return fail(&format!("Höchstens {MAX_TEXT} Zeichen."));
                }
                for (_, url) in links(text) {
                    if !link_ok(&url) {
                        return fail(&format!(
                            "Der Link „{url}“ muss mit https://, http:// oder mailto: beginnen."
                        ));
                    }
                }
            }
            Block::Html { html, .. } => {
                if html.trim().is_empty() {
                    return fail("Das HTML-Stück ist leer.");
                }
                if html.len() > MAX_HTML {
                    return fail(&format!("Höchstens {} KB HTML.", MAX_HTML / 1000));
                }
            }
            Block::Divider { .. } | Block::Spacer { .. } => {}
            Block::Logo {
                media, width, link, ..
            } => {
                if !ctx.allow_frame {
                    return fail(
                        "Das Logo als Baustein gibt es nur unter „Mails an Leser“; im Newsletter bitte ein Bild einfügen.",
                    );
                }
                if *media != 0 && !ctx.images.contains_key(media) {
                    return fail(
                        "Dieses Bild gibt es unter „Medien“ nicht (mehr). Bitte ein Bild wählen.",
                    );
                }
                if width.is_some_and(|w| !(16..=600).contains(&w)) {
                    return fail("Das Logo ist 16 bis 600 Pixel breit.");
                }
                if !link.trim().is_empty() && !link_ok(link.trim()) {
                    return fail("Der Link muss mit https://, http:// oder mailto: beginnen.");
                }
            }
            Block::Small { text, part, .. } => {
                if part.is_none() && text.trim().is_empty() {
                    return fail("Bitte einen Text eintragen.");
                }
                if text.chars().count() > MAX_SHORT {
                    return fail(&format!("Höchstens {MAX_SHORT} Zeichen."));
                }
                for (_, url) in links(text) {
                    if !link_ok(&url) {
                        return fail(&format!(
                            "Der Link „{url}“ muss mit https://, http:// oder mailto: beginnen."
                        ));
                    }
                }
            }
            Block::Form {
                email_label,
                email_placeholder,
                button_label,
                consent_text,
                consent_hint,
                choice_title,
                choice_more,
                choice_hint,
            } => {
                if !ctx.allow_form {
                    return fail("Das Anmeldeformular gibt es nur auf der Anmeldeseite.");
                }
                // `name` starts a sentence, `object` follows „Bitte … eintragen“.
                for (value, name, object, max, required) in [
                    (
                        email_label,
                        "Die Beschriftung des E-Mail-Felds",
                        "die Beschriftung des E-Mail-Felds",
                        100,
                        true,
                    ),
                    (email_placeholder, "Der Platzhalter", "", 100, false),
                    (
                        button_label,
                        "Die Knopfbeschriftung",
                        "die Knopfbeschriftung",
                        40,
                        true,
                    ),
                    (
                        consent_text,
                        "Der Einwilligungstext",
                        "den Einwilligungstext",
                        500,
                        true,
                    ),
                    (consent_hint, "Der Hinweis zur Abmeldung", "", 300, false),
                    (choice_title, "Die Frage über der Auswahl", "", 200, false),
                    (
                        choice_more,
                        "Der Knopf für weitere Newsletter",
                        "",
                        60,
                        false,
                    ),
                    (choice_hint, "Der Hinweis unter der Auswahl", "", 500, false),
                ] {
                    if required && value.trim().is_empty() {
                        return fail(&format!("Bitte {object} eintragen."));
                    }
                    if value.chars().count() > max || value.contains(['\r', '\n']) {
                        return fail(&format!(
                            "{name} darf höchstens {max} Zeichen in einer Zeile haben."
                        ));
                    }
                }
            }
            Block::SendNumbers { .. } | Block::Unreachable { .. } => {
                if !ctx.allow_report {
                    return fail(
                        "Zahlen und Adressen eines Versands gibt es nur im Versandbericht.",
                    );
                }
                let words: [&String; 3] = match b {
                    Block::SendNumbers {
                        sent,
                        skipped,
                        failed,
                    } => [sent, skipped, failed],
                    Block::Unreachable { title, hint } => [title, hint, hint],
                    _ => continue,
                };
                if words
                    .iter()
                    .any(|w| w.chars().count() > 500 || w.contains(['\r', '\n']))
                {
                    return fail("Höchstens 500 Zeichen in einer Zeile.");
                }
            }
            Block::Controls {
                waiting,
                prompt,
                email_label,
                button,
                alternative,
                second_button,
            } => {
                if !ctx.allow_controls {
                    return fail("Diese Knöpfe und Felder gibt es nur auf ihrer Seite.");
                }
                for (value, what, max, required) in [
                    (waiting, "Der Satz beim Warten", 300, false),
                    (prompt, "Der Satz", 500, false),
                    (email_label, "Die Beschriftung des E-Mail-Felds", 100, true),
                    (button, "Die Knopfbeschriftung", 60, true),
                    (alternative, "Der Satz für den anderen Fall", 500, false),
                    (
                        second_button,
                        "Die Beschriftung des zweiten Knopfs",
                        60,
                        true,
                    ),
                ] {
                    let Some(value) = value else { continue };
                    if required && value.trim().is_empty() {
                        return fail(&format!("{what} fehlt."));
                    }
                    if value.chars().count() > max || value.contains(['\r', '\n']) {
                        return fail(&format!(
                            "{what} darf höchstens {max} Zeichen in einer Zeile haben."
                        ));
                    }
                }
            }
            Block::Others {
                title,
                button,
                done,
            } => {
                if !ctx.allow_others {
                    return fail(
                        "Die Liste weiterer Newsletter gibt es nur auf der Seite „Abgemeldet“.",
                    );
                }
                if blocks[..i]
                    .iter()
                    .any(|b| matches!(b, Block::Others { .. }))
                {
                    return fail("Die Liste weiterer Newsletter steht schon auf der Seite.");
                }
                for (value, max) in [(title, 200), (button, 60), (done, 300)] {
                    if value.chars().count() > max || value.contains(['\r', '\n']) {
                        return fail(&format!("Höchstens {max} Zeichen in einer Zeile."));
                    }
                }
            }
        }
    }
    Ok(())
}

/// A link target is a web or mail address, or one placeholder like `{{confirm_link}}` that the program fills in.
fn link_ok(url: &str) -> bool {
    let lower = url.to_ascii_lowercase();
    let placeholder = url.starts_with("{{")
        && url.ends_with("}}")
        && url[2..url.len() - 2]
            .chars()
            .all(|c| c.is_ascii_lowercase() || c == '_');
    placeholder
        || ((lower.starts_with("https://") || lower.starts_with("http://")) && url.len() > 8)
        || (lower.starts_with("mailto:") && url.len() > 7)
        // Phone numbers of the contact lines.
        || (lower.starts_with("tel:") && url.len() > 4)
}

/// Font stack of every mail.
pub(crate) const FONT: &str = "Arial,Helvetica,sans-serif";
/// Text colour on the white card.
pub(crate) const INK: &str = "#1f2937";

/// What "Aussehen der Mail" says; the values mails always had without it.
#[derive(Default)]
struct Page<'a> {
    background: Option<&'a str>,
    card: Frame,
    width: Option<u16>,
    look: Look,
    whole: bool,
}

fn page_of(blocks: &[Block]) -> Page<'_> {
    blocks
        .iter()
        .find_map(|b| match b {
            Block::Page {
                background,
                card,
                width,
                look,
                whole,
            } => Some(Page {
                background: background.as_deref(),
                card: card.clone(),
                width: *width,
                look: look.clone(),
                whole: *whole,
            }),
            _ => None,
        })
        .unwrap_or_default()
}

/// Builds the mail HTML: a whole document with the blocks on a white card, colours from the accent colour.
pub fn render_html(blocks: &[Block], ctx: &Context) -> String {
    let page = page_of(blocks);
    let mut shown: Vec<&Block> = blocks
        .iter()
        .filter(|b| !matches!(b, Block::Page { .. }))
        .collect();
    // A newsletter's own footer stands below the card, where the mailer puts the usual one. What differs per reader is
    // a code that the mailer fills in.
    let with_codes;
    let (ctx, below) = if page.whole {
        (ctx, String::new())
    } else {
        let run = footer_run(blocks);
        let lines = shown.split_off(shown.len() - run);
        with_codes = Context {
            frame: Some(footer::codes()),
            ..ctx.clone()
        };
        (&with_codes, footer::below_card(&lines))
    };
    let mut body = render_group(&shown, ctx, &page, 0, false);
    // The help line names the address of its button, like the sent mail; without a button it is left out.
    for b in &shown {
        if let Block::Small {
            text,
            part: Some(Part::LinkFallback),
            ..
        } = b
            && text.trim().is_empty()
        {
            let line = fallback_url(blocks, b).map_or_else(String::new, |url| {
                format!(
                    "Falls der Knopf nicht geht: {}",
                    crate::util::html_escape(url)
                )
            });
            body = body.replacen("Falls der Knopf nicht geht: {{confirm_link}}", &line, 1);
        }
    }
    let width = page.width.unwrap_or(600);
    let (bg, paper, words) = page_css(&page, ctx);
    // The space around the card: the house one, unless "Aussehen der Mail" says another.
    let around = page.card.space.map_or_else(
        || "24px 12px".to_string(),
        |s| format!("{s}px {}px", s.min(12)),
    );
    let (card_class, narrow) = match page.card.narrow {
        Some(p) => {
            let class = look::narrow_class(p, [false; 4]);
            let attr = format!(" class=\"{class}\"");
            (attr.clone(), narrow_css(&format!("{attr}{body}")))
        }
        None => (String::new(), narrow_css(&body)),
    };
    format!(
        "<!DOCTYPE html>\n<html lang=\"de\">\n<head>\n<meta charset=\"utf-8\">\n\
         <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n\
         <meta name=\"color-scheme\" content=\"light\">\n{narrow}</head>\n\
         <body style=\"margin:0;padding:0;background:{bg}\">\n\
         <table role=\"presentation\" width=\"100%\" cellpadding=\"0\" cellspacing=\"0\" border=\"0\" \
         style=\"background:{bg}\"><tr><td align=\"center\" style=\"padding:{around}\">\n\
         <table role=\"presentation\" width=\"{width}\" cellpadding=\"0\" cellspacing=\"0\" border=\"0\" \
         style=\"width:100%;max-width:{width}px;{paper}\">\
         <tr><td{card_class} style=\"{words}\">\n\
         {body}</td></tr></table>\n</td></tr></table>\n{below}</body>\n</html>\n"
    )
}

fn look_of(b: &Block) -> Option<&Look> {
    b.look()
}

/// Blocks at one level of boxes: neighbours with the same box share it, neighbours with a column number stand side
/// by side. The order of the words is always the order of the blocks.
fn render_group(
    blocks: &[&Block],
    ctx: &Context,
    page: &Page,
    depth: usize,
    in_column: bool,
) -> String {
    let plain = Look::default();
    let look = |i: usize| look_of(blocks[i]).unwrap_or(&plain);
    // Whether the box at this depth of a block is one around rows, not inside one column.
    let outer = |l: &Look| l.column.is_none() || in_column || depth < usize::from(l.row_frames);
    let mut out = String::new();
    let mut i = 0;
    while i < blocks.len() {
        let l = look(i);
        let mut j = i + 1;
        if let Some(frame) = l.frames.get(depth).filter(|_| outer(l)) {
            while j < blocks.len()
                && look(j)
                    .frames
                    .get(depth)
                    .is_some_and(|f| !f.split && f.same_as(frame))
                && outer(look(j))
            {
                j += 1;
            }
            out.push_str(&frame.around(&render_group(
                &blocks[i..j],
                ctx,
                page,
                depth + 1,
                in_column,
            )));
        } else if l.column.is_some() && !in_column {
            let around = usize::from(l.row_frames).min(l.frames.len());
            while j < blocks.len() {
                let next = look(j);
                if next.split
                    || next.column.is_none()
                    || next.column < look(j - 1).column
                    || next.row_frames != l.row_frames
                    || next.frames.len() < around
                    || !next.frames[..around]
                        .iter()
                        .zip(&l.frames[..around])
                        .all(|(a, b)| !a.split && a.same_as(b))
                {
                    break;
                }
                j += 1;
            }
            out.push_str(&row_html(&blocks[i..j], ctx, page, depth));
        } else {
            out.push_str(&block_html(blocks[i], ctx, page));
        }
        i = j;
    }
    out
}

/// One row of columns.
fn row_html(blocks: &[&Block], ctx: &Context, page: &Page, depth: usize) -> String {
    let plain = Look::default();
    let look = |b: &Block| b.look().cloned().unwrap_or_else(|| plain.clone());
    let mut cells: Vec<&[&Block]> = Vec::new();
    let mut start = 0;
    for i in 1..=blocks.len() {
        if i == blocks.len() || look(blocks[i]).column != look(blocks[start]).column {
            cells.push(&blocks[start..i]);
            start = i;
        }
    }
    let gap = look(blocks[0]).gap.unwrap_or(8);
    let equal = 100 / cells.len().max(1);
    let tds: String = cells
        .iter()
        .map(|cell| {
            let width = look(cell[0]).column_width.map_or(equal, usize::from);
            format!(
                "<td width=\"{width}%\" valign=\"top\" style=\"padding:0 {gap}px\">\n{}</td>",
                render_group(cell, ctx, page, depth, true)
            )
        })
        .collect();
    format!(
        "<table role=\"presentation\" cellpadding=\"0\" cellspacing=\"0\" border=\"0\" width=\"100%\"><tr>{tds}</tr></table>\n"
    )
}

/// The blocks with every image loading over its link: what a page of the administration can show.
pub fn linked(blocks: &[Block]) -> Vec<Block> {
    let mut out = blocks.to_vec();
    for b in &mut out {
        if let Block::Image { embed, .. } | Block::Columns { embed, .. } = b {
            *embed = false;
        }
    }
    out
}

/// The HTML of one block, as it stands in the mail, with its boxes.
pub fn render_part(b: &Block, ctx: &Context) -> String {
    let frames = b.look().map(|l| l.frames.as_slice()).unwrap_or_default();
    frames
        .iter()
        .rev()
        .fold(block_html(b, ctx, &Page::default()), |inner, f| {
            f.around(&inner)
        })
}

/// Whether two neighbouring blocks stand in the same box at this depth.
fn share_box(a: &Look, b: &Look, depth: usize) -> bool {
    let same = (0..=depth).all(|d| {
        a.frames
            .get(d)
            .zip(b.frames.get(d))
            .is_some_and(|(x, y)| x.same_as(y))
    });
    let around = usize::from(a.row_frames.max(b.row_frames));
    same && !b.frames[depth].split && (depth < around || a.column == b.column)
}

/// The address "Falls der Knopf nicht geht" names for the line `line`: that of the button above it, else of the
/// first button of the mail; `None` if the mail has no button.
pub fn fallback_url<'a>(blocks: &'a [Block], line: &Block) -> Option<&'a str> {
    let at = blocks.iter().position(|b| std::ptr::eq(b, line))?;
    let url = |b: &'a Block| match b {
        Block::Button { url, .. } => Some(url.trim()).filter(|u| !u.is_empty()),
        _ => None,
    };
    blocks[..at]
        .iter()
        .rev()
        .find_map(url)
        .or_else(|| blocks[at..].iter().find_map(url))
}

/// Each block for the canvas of the editor: in its boxes, without the edges where a neighbour shares the box, so
/// that one box looks like one box. Boxes around a row of columns are left to the row (`canvas_rows`).
pub fn canvas_parts(blocks: &[Block], ctx: &Context) -> Vec<String> {
    let page = page_of(blocks);
    let plain = Look::default();
    blocks
        .iter()
        .enumerate()
        .map(|(i, b)| {
            let look = b.look().unwrap_or(&plain);
            let prev = i.checked_sub(1).and_then(|p| blocks[p].look());
            let next = blocks.get(i + 1).and_then(Block::look);
            let around = look.column.map_or(0, |_| usize::from(look.row_frames));
            let mut html = block_html(b, ctx, &page);
            // The help line names the address the sent mail names, or says why it will not be sent.
            if let Block::Small {
                text,
                part: Some(Part::LinkFallback),
                ..
            } = b
                && text.trim().is_empty()
            {
                match fallback_url(blocks, b) {
                    None => {
                        html = empty_note(
                            "Hilfe zum Knopf: erscheint nur, wenn die Mail einen Knopf hat",
                        )
                    }
                    Some("{{confirm_link}}") => {}
                    Some(url) => {
                        html = html.replace("{{confirm_link}}", &crate::util::html_escape(url))
                    }
                }
            }
            // A logo at the very top stands where the sent mail has it: flush at the upper edge.
            if let Block::Logo { align, .. } = b
                && blocks[..i].iter().all(|x| matches!(x, Block::Page { .. }))
            {
                html = flush_logo(&html, blocks, align.unwrap_or_default());
            }
            for (depth, frame) in look.frames.iter().enumerate().skip(around).rev() {
                let open = [
                    prev.is_some_and(|p| share_box(p, look, depth)),
                    false,
                    next.is_some_and(|n| share_box(look, n, depth)),
                    false,
                ];
                html = frame.around_open(&html, open);
            }
            html
        })
        .collect()
}

/// Right inset of a logo at the top on a phone; with half its width it would stand left of "Links" there.
pub(crate) const PHONE_RIGHT_INSET: u32 = 16;

/// Where a logo at the top of a card stands, the same for the finished mail and the canvas of the editor.
pub(crate) struct TopLogo {
    /// Never wider than the card.
    pub width: u32,
    /// Half its width from the left or right edge, as far as the card has room.
    pub inset: u32,
    /// Picks the rule for narrow screens; without one the logo fits as it is.
    pub class: Option<&'static str>,
}

pub(crate) fn top_logo(width: u32, card: u32, align: Align) -> TopLogo {
    let width = width.min(card);
    let inset = match align {
        Align::Left => (width / 2).min(card - width),
        Align::Center => 0,
        // At most a quarter of the free room: with half its width a large logo would stand in the middle.
        Align::Right => (width / 2).min((card - width) / 4),
    };
    // Wider than a logo usually gets: it has to shrink with a narrow screen.
    let class = if width > crate::signup_mails::LOGO_MAX.0 {
        Some("nl-logo-wide")
    } else {
        (matches!(align, Align::Right) && inset > PHONE_RIGHT_INSET).then_some("nl-logo-right")
    };
    TopLogo {
        width,
        inset,
        class,
    }
}

/// The canvas form of the logo row of a finished mail: out of the card's side padding (the editor drops the top one).
/// `--reader-side` is the inset the editor gives a narrow card, as the mail does on a phone.
fn flush_logo(html: &str, blocks: &[Block], align: Align) -> String {
    let number = |attribute: &str| {
        html.split_once(attribute)
            .and_then(|(_, rest)| rest.split_once('"'))
            .and_then(|(w, _)| w.parse::<u32>().ok())
    };
    // The newsletter's logo in a chosen width keeps its own `width` attribute behind that one.
    let width = number(" data-width=\"").or_else(|| number(" width=\""));
    // The link around the image belongs to it.
    let start = html.find("<a ").into_iter().chain(html.find("<img ")).min();
    let (Some(width), Some(start)) = (width, start) else {
        return html.to_string();
    };
    let Some(image) = html[start..].strip_suffix("</p>\n") else {
        return html.to_string();
    };
    let page = page_of(blocks);
    let [t, r, _, l] = page.card.padding.unwrap_or([32, 48, 20, 48]);
    let margin = format!(
        "0 calc(-1 * var(--reader-side, {r}px)) {t}px calc(-1 * var(--reader-side, {l}px))"
    );
    let place = top_logo(width, page.width.map_or(600, u32::from), align);
    let inset = place.inset;
    let side = match align {
        Align::Left => format!("padding-left:{inset}px;"),
        Align::Center => String::new(),
        Align::Right => format!("padding-right:{inset}px;"),
    };
    let class = place.class.map_or_else(String::new, |c| format!(" {c}"));
    format!(
        "<p class=\"nl-logo{class}\" style=\"margin:{margin};{side}text-align:{};font-size:0;line-height:0\">{image}</p>\n",
        align_css(align)
    )
}

/// For the first block of each row of columns: the CSS of the boxes around the whole row, outermost first. Empty for
/// every other block. A row is what the canvas of the editor shows side by side.
pub fn canvas_rows(blocks: &[Block]) -> Vec<Vec<String>> {
    let mut rows = vec![Vec::new(); blocks.len()];
    let column = |i: usize| blocks.get(i).and_then(Block::look).and_then(|l| l.column);
    let mut i = 0;
    while i < blocks.len() {
        let Some((first, mut last_column)) = blocks[i].look().and_then(|l| Some((l, l.column?)))
        else {
            i += 1;
            continue;
        };
        let mut j = i + 1;
        while column(j).is_some_and(|c| c >= last_column)
            && !blocks[j].look().is_some_and(|l| l.split)
        {
            last_column = column(j).unwrap_or(last_column);
            j += 1;
        }
        let prev = i.checked_sub(1).and_then(|p| blocks[p].look());
        let last = blocks[j - 1].look().unwrap_or(first);
        let next = blocks.get(j).and_then(Block::look);
        rows[i] = first
            .frames
            .iter()
            .enumerate()
            .take(usize::from(first.row_frames))
            .map(|(depth, frame)| {
                frame.canvas_css([
                    prev.is_some_and(|p| share_box(p, first, depth)),
                    false,
                    next.is_some_and(|n| share_box(last, n, depth)),
                    false,
                ])
            })
            .collect();
        i = j;
    }
    rows
}

/// A hint on the canvas for a line that has nothing to show yet; it never goes into a mail.
fn empty_note(text: &str) -> String {
    format!(
        "<span style=\"color:#6b7280\">{}</span>",
        crate::util::html_escape(text)
    )
}

/// The words of a `Small` block: its lines below each other, with the small markup.
pub(crate) fn small_lines(text: &str, accent: &str) -> String {
    text.trim()
        .lines()
        .map(|l| inline_html(l, accent))
        .collect::<Vec<_>>()
        .join("<br>")
}

/// The look of the whole mail for the canvas of the editor: the colour around the card, the style of the card and
/// its width. `None` without a "Aussehen der Mail" block: the canvas then shows its usual white card.
pub fn canvas_page(blocks: &[Block], ctx: &Context) -> Option<serde_json::Value> {
    blocks
        .iter()
        .any(|b| matches!(b, Block::Page { .. }))
        .then(|| {
            let page = page_of(blocks);
            let (background, paper, words) = page_css(&page, ctx);
            serde_json::json!({
                "background": format!("background:{background}"),
                "card": format!("{paper};{words}"),
                "width": page.width.unwrap_or(600),
            })
        })
}

/// The CSS of the whole mail: the colour around the card, the card, and the cell with the words.
fn page_css(page: &Page, ctx: &Context) -> (String, String, String) {
    let card = &page.card;
    let paper = card.background.as_deref().unwrap_or("#ffffff");
    let edge = card.border.as_ref().map_or_else(String::new, |b| {
        format!(";{};border-collapse:separate", b.css())
    });
    let [top, right, bottom, left] = card.padding.unwrap_or(if page.whole {
        [32, 48, 20, 48]
    } else {
        [32, 32, 16, 32]
    });
    let padding = if right == left {
        format!("{top}px {right}px {bottom}px")
    } else {
        format!("{top}px {right}px {bottom}px {left}px")
    };
    let font = page.look.font.map_or_else(|| ctx.font(), Font::stack);
    let size = page.look.size.unwrap_or(16);
    let line = f64::from(page.look.line_height.unwrap_or(160)) / 100.0;
    let ink = page.look.color.as_deref().unwrap_or(INK);
    (
        page.background.unwrap_or("#f4f4f5").to_string(),
        format!(
            "background:{paper}{edge};border-radius:{}px",
            card.radius.unwrap_or(8)
        ),
        format!(
            "padding:{padding};font-family:{font};font-size:{size}px;line-height:{line};color:{ink}"
        ),
    )
}

fn align_css(a: Align) -> &'static str {
    match a {
        Align::Left => "left",
        Align::Center => "center",
        Align::Right => "right",
    }
}

fn block_html(b: &Block, ctx: &Context, page: &Page) -> String {
    let plain = Look::default();
    let look = b.look().unwrap_or(&plain);
    let accent = &look
        .link_color
        .clone()
        .or_else(|| page.look.link_color.clone())
        .unwrap_or_else(|| ctx.color());
    let font = look
        .font
        .or(page.look.font)
        .map_or_else(|| ctx.font(), Font::stack);
    let ink = look
        .color
        .as_deref()
        .or(page.look.color.as_deref())
        .unwrap_or(INK);
    let space = look.space.unwrap_or(16);
    match b {
        Block::Heading { text, align, .. } => {
            let mut extra = String::new();
            if let Some(b) = look.bold {
                extra.push_str(if b { "" } else { ";font-weight:normal" });
            }
            if look.italic == Some(true) {
                extra.push_str(";font-style:italic");
            }
            if look.uppercase == Some(true) {
                extra.push_str(";text-transform:uppercase");
            }
            format!(
                "<h1 style=\"margin:0 0 {space}px;font-family:{font};font-size:{}px;line-height:{};color:{ink};\
                 text-align:{}{extra}\">{}</h1>\n",
                look.size.unwrap_or(26),
                f64::from(look.line_height.unwrap_or(130)) / 100.0,
                align_css(*align),
                inline_html(text, accent)
            )
        }
        Block::Text { text, align, .. } => paragraphs_html(
            text,
            accent,
            &format!("text-align:{}{}", align_css(*align), look.words_css()),
            space,
        ),
        Block::Button {
            label,
            url,
            align,
            fill,
            radius,
            padding,
            ..
        } => {
            if let Some(reader) = &ctx.reader {
                let side = if *align == Align::Left {
                    "left"
                } else {
                    "center"
                };
                let href = format!(" href=\"{}\"", crate::util::html_escape(url.trim()));
                let label = crate::util::html_escape(label.trim());
                return format!(
                    "<p style=\"margin:28px 0 20px;text-align:{side}\">{}</p>\n",
                    reader.button("a", &href, &label, false)
                );
            }
            let paint = fill.clone().unwrap_or_else(|| ctx.color());
            let radius = radius.unwrap_or(6);
            let [y, x] = padding.unwrap_or([12, 24]);
            let weight = if look.bold == Some(false) {
                "normal"
            } else {
                "bold"
            };
            let upper = if look.uppercase == Some(true) {
                ";text-transform:uppercase"
            } else {
                ""
            };
            format!(
                "<table role=\"presentation\" cellpadding=\"0\" cellspacing=\"0\" border=\"0\" width=\"100%\" \
                 style=\"margin:0 0 {space}px\"><tr><td align=\"{a}\">\
                 <table role=\"presentation\" cellpadding=\"0\" cellspacing=\"0\" border=\"0\"><tr>\
                 <td bgcolor=\"{paint}\" style=\"border-radius:{radius}px;background:{paint}\">\
                 <a href=\"{}\" style=\"display:inline-block;padding:{y}px {x}px;font-family:{font};font-size:{}px;\
                 font-weight:{weight};color:{};text-decoration:none;border-radius:{radius}px{upper}\">{}</a>\
                 </td></tr></table></td></tr></table>\n",
                crate::util::html_escape(url.trim()),
                look.size.unwrap_or(16),
                look.color.as_deref().unwrap_or("#ffffff"),
                crate::util::html_escape(label.trim()),
                a = align_css(*align),
            )
        }
        Block::Note { text, .. } => format!(
            "<table role=\"presentation\" cellpadding=\"0\" cellspacing=\"0\" border=\"0\" width=\"100%\" \
             style=\"margin:0 0 {space}px\"><tr><td style=\"padding:16px 20px 0;background:#f3f4f6;\
             border-left:4px solid {accent};border-radius:4px{}\">\n{}</td></tr></table>\n",
            look.words_css(),
            paragraphs_html(text, accent, "", 16)
        ),
        Block::Divider { .. } => format!(
            "<hr style=\"border:none;border-top:1px solid {};margin:{m}px 0 {}px\">\n",
            look.color.as_deref().unwrap_or("#d1d5db"),
            look.space.unwrap_or(24),
            m = if look.space.is_some() { 0 } else { 24 },
        ),
        Block::Spacer { size, .. } => {
            let px = match size {
                SpacerSize::Small => 8,
                SpacerSize::Medium => 24,
                SpacerSize::Large => 48,
            };
            format!("<div style=\"height:{px}px;line-height:{px}px;font-size:1px\">&#8203;</div>\n")
        }
        Block::Schedule {
            rows,
            time_color,
            line_color,
            padding,
            time_width,
            ..
        } => {
            let [first, second] = match padding {
                Some([y, x]) => [format!("{y}px {x}px"), format!("{y}px {x}px")],
                None => ["8px 12px 8px 0".into(), "8px 0".into()],
            };
            let width = time_width.unwrap_or(130);
            let line = line_color.as_deref().unwrap_or("#e5e7eb");
            let words = look.words_css();
            let time = time_color
                .as_ref()
                .map_or_else(String::new, |c| format!(";color:{c}"));
            let weight = if look.bold == Some(false) {
                "normal"
            } else {
                "bold"
            };
            let trs: String = rows
                .iter()
                .map(|r| {
                    format!(
                        "<tr><td width=\"{width}\" style=\"padding:{first};border-bottom:1px solid \
                         {line}{words};font-weight:{weight}{time}\">{}</td><td style=\"padding:{second};\
                         border-bottom:1px solid {line}{words}\">{}</td></tr>\n",
                        inline_html(&r.time, accent),
                        inline_html(&r.text, accent)
                    )
                })
                .collect();
            format!(
                "<table role=\"presentation\" cellpadding=\"0\" cellspacing=\"0\" border=\"0\" width=\"100%\" \
                 style=\"margin:0 0 {space}px\">\n{trs}</table>\n"
            )
        }
        // The look of the whole mail is built by `render_html`.
        Block::Page { .. } => String::new(),
        Block::Logo {
            media,
            width,
            align,
            ..
        } => {
            let align = align_css(align.unwrap_or_default());
            let inner = match ctx.images.get(media) {
                Some(r) => {
                    // Without a chosen width the size the mail fits it into.
                    let w = width.map_or_else(
                        || crate::signup_mails::logo_size(r.width, r.height).0,
                        u32::from,
                    );
                    format!(
                        "<img src=\"{}\" alt=\"{}\" width=\"{w}\" style=\"max-width:100%;height:auto;border:0\">",
                        crate::util::html_escape(&r.link),
                        crate::util::html_escape(&r.alt)
                    )
                }
                None => ctx
                    .frame
                    .as_ref()
                    .map(|f| f.logo.clone())
                    .unwrap_or_default(),
            };
            let inner = match (inner.is_empty(), width) {
                (true, _) => empty_note("Logo: noch keines in den Einstellungen"),
                // The newsletter's logo in the chosen width.
                (false, Some(w)) if *media == 0 => inner.replacen(
                    "<img ",
                    &format!("<img data-width=\"{w}\" style=\"width:{w}px;height:auto\" "),
                    1,
                ),
                (false, _) => inner,
            };
            format!(
                "<p class=\"nl-logo\" style=\"margin:0 0 {space}px;text-align:{align}\">{inner}</p>\n"
            )
        }
        Block::Small { text, part, .. } => {
            let inner = if text.trim().is_empty() {
                let frame = ctx.frame.as_ref();
                let value = match part {
                    Some(Part::Reason) => frame.map(|f| f.reason.clone()),
                    Some(Part::Contact) => frame.map(|f| f.contact.clone()),
                    Some(Part::Legal) => frame.map(|f| f.legal.clone()),
                    Some(Part::LinkFallback) => {
                        Some("Falls der Knopf nicht geht: {{confirm_link}}".into())
                    }
                    None => None,
                };
                value.filter(|v| !v.is_empty()).unwrap_or_else(|| {
                    empty_note(&format!("{}: noch nichts eingetragen", b.label()))
                })
            } else {
                small_lines(text, "inherit")
            };
            if let Some(reader) = &ctx.reader {
                return reader.small(&inner);
            }
            format!(
                "<p style=\"margin:0 0 {space}px;font-size:13px;color:#5f6670{}\">{inner}</p>\n",
                look.words_css()
            )
        }
        Block::Image {
            media,
            embed,
            link,
            align,
            width,
            ..
        } => {
            let Some(r) = ctx.images.get(media) else {
                return String::new();
            };
            let src = if *embed {
                format!("cid:{}", r.cid())
            } else {
                crate::util::html_escape(&r.link)
            };
            // At most the inner width of the mail; on a phone as wide as the screen.
            let w = width.map_or(r.width.clamp(1, 536), |w| u32::from(w).clamp(1, 900));
            let h = (u64::from(r.height) * u64::from(w) / u64::from(r.width.max(1))) as u32;
            let img = format!(
                "<img src=\"{src}\" alt=\"{}\" width=\"{w}\" height=\"{h}\" \
                 style=\"display:inline-block;width:100%;max-width:{w}px;height:auto;border:0\">",
                crate::util::html_escape(&r.alt)
            );
            let inner = match link.trim() {
                "" => img,
                l => format!("<a href=\"{}\">{img}</a>", crate::util::html_escape(l)),
            };
            format!(
                "<table role=\"presentation\" cellpadding=\"0\" cellspacing=\"0\" border=\"0\" width=\"100%\" \
                 style=\"margin:0 0 {space}px\"><tr><td align=\"{}\">{inner}</td></tr></table>\n",
                align_css(*align)
            )
        }
        Block::Columns {
            media,
            embed,
            text,
            image_right,
            ..
        } => {
            let Some(r) = ctx.images.get(media) else {
                return String::new();
            };
            let src = if *embed {
                format!("cid:{}", r.cid())
            } else {
                crate::util::html_escape(&r.link)
            };
            // Half the inner width of the mail, less the gap between the columns.
            let w = r.width.clamp(1, 256);
            let h = (u64::from(r.height) * u64::from(w) / u64::from(r.width.max(1))) as u32;
            let image = format!(
                "<td width=\"50%\" valign=\"top\" style=\"padding:0 12px 0 0\">\
                 <img src=\"{src}\" alt=\"{}\" width=\"{w}\" height=\"{h}\" \
                 style=\"display:block;width:100%;max-width:{w}px;height:auto;border:0\"></td>",
                crate::util::html_escape(&r.alt)
            );
            let words = format!(
                "<td width=\"50%\" valign=\"top\" style=\"padding:0 0 0 12px\">\n{}</td>",
                paragraphs_html(text, accent, look.words_css().trim_start_matches(';'), 16)
            );
            let (first, second) = if *image_right {
                (words, image)
            } else {
                (image, words)
            };
            format!(
                "<table role=\"presentation\" cellpadding=\"0\" cellspacing=\"0\" border=\"0\" width=\"100%\" \
                 style=\"margin:0 0 {space}px\"><tr>{first}{second}</tr></table>\n"
            )
        }
        Block::Html { html, .. } => format!("{}\n", html.trim()),
        // Never in a mail (`validate` refuses it): this is the form as the editor shows it.
        Block::Form {
            email_label,
            email_placeholder,
            button_label,
            consent_text,
            consent_hint,
            ..
        } => {
            use crate::util::html_escape as esc;
            let text = format!("margin:0 0 8px;font-family:{FONT};font-size:15px;color:{INK}");
            let button = match &ctx.reader {
                Some(reader) => format!(
                    "<p style=\"margin:28px 0 0\">{}</p>",
                    reader.button("span", "", &esc(button_label), true)
                ),
                None => format!(
                    "<p style=\"margin:12px 0 0\"><span style=\"display:inline-block;padding:12px 24px;\
                     border-radius:6px;background:{accent};font-family:{FONT};font-size:16px;font-weight:bold;\
                     color:#ffffff\">{}</span></p>",
                    esc(button_label)
                ),
            };
            format!(
                "<div style=\"margin:0 0 16px\"><p style=\"{text};font-weight:bold\">{}</p>\
                 <p style=\"margin:0 0 12px;padding:10px 12px;border:1px solid #9ca3af;border-radius:6px;\
                 font-family:{FONT};font-size:15px;color:#6b7280\">{}<span>&#8203;</span></p>\
                 <p style=\"{text}\"><span data-text-fixed>&#9744;</span> {} \
                 <span data-text-fixed>{}</span></p>\
                 {button}</div>\n",
                esc(email_label),
                esc(email_placeholder),
                esc(consent_text),
                esc(or_usual(consent_hint, CONSENT_HINT)),
            )
        }
        Block::SendNumbers {
            sent,
            skipped,
            failed,
        } => {
            let rows: String = [sent, skipped, failed]
                .into_iter()
                .zip(NUMBER_LABELS)
                .zip(NUMBER_CODES)
                .map(|((own, usual), code)| {
                    format!(
                        "<tr><td style=\"padding:10px 12px 10px 0;border-bottom:1px solid #b8bec6\">{}</td>\
                         <td align=\"right\" style=\"padding:10px 0;border-bottom:1px solid #b8bec6;font-size:20px;\
                         font-weight:bold;white-space:nowrap\">{code}</td></tr>",
                        crate::util::html_escape(or_usual(own, usual))
                    )
                })
                .collect();
            format!(
                "<div data-text-fixed><table width=\"100%\" cellpadding=\"0\" cellspacing=\"0\" border=\"0\" \
                 style=\"margin:0 0 20px\">{rows}</table></div>\n"
            )
        }
        Block::Unreachable { title, hint } => {
            use crate::util::html_escape as esc;
            let hint = match hint.trim() {
                "" => String::new(),
                h => format!("<p style=\"margin:0 0 16px\">{}</p>\n", esc(h)),
            };
            format!(
                "<div data-text-fixed><p style=\"margin:0 0 16px\"><strong>{}</strong></p>\n\
                 <p style=\"margin:0 0 16px;word-break:break-word\">{{{{unreachable}}}}</p>\n{hint}</div>\n",
                esc(or_usual(title, UNREACHABLE_TITLE))
            )
        }
        // Never in a mail either: every part as the editor shows it, the sentences that depend on the case one
        // below the other.
        Block::Controls {
            waiting,
            prompt,
            email_label,
            button,
            alternative,
            second_button,
        } => {
            use crate::util::html_escape as esc;
            let line = format!("margin:0 0 12px;font-family:{FONT};font-size:15px;color:{INK}");
            let sentence = |what: &str, s: &Option<String>| {
                s.as_deref().filter(|s| !s.trim().is_empty()).map_or_else(String::new, |s| {
                    let heading = match what {
                        "" => String::new(),
                        what => format!(
                            "<span data-text-fixed style=\"color:#5f6670;font-size:13px\">{what}</span><br>"
                        ),
                    };
                    format!("<p style=\"{line}\">{heading}{}</p>", esc(s))
                })
            };
            let field = email_label.as_deref().map_or_else(String::new, |l| {
                format!(
                    "<p style=\"{line};font-weight:bold\">{}</p><p style=\"margin:0 0 12px;padding:10px 12px;\
                     border:1px solid #9ca3af;border-radius:6px\">&#8203;</p>",
                    esc(l)
                )
            });
            let button = button.as_deref().map_or_else(String::new, |b| match &ctx.reader {
                Some(reader) => format!(
                    "<p style=\"margin:16px 0 0\">{}</p>",
                    reader.button("span", "", &esc(b), true)
                ),
                None => format!(
                    "<p style=\"margin:12px 0 0\"><span style=\"display:inline-block;padding:12px 24px;\
                     border-radius:6px;background:{accent};font-weight:bold;color:#ffffff\">{}</span></p>",
                    esc(b)
                ),
            });
            let second = second_button.as_deref().map_or_else(String::new, |b| {
                format!(
                    "<p style=\"margin:12px 0 0\"><span style=\"display:inline-block;padding:10px 22px;\
                     border-radius:6px;border:1px solid #9ca3af;font-weight:bold\">{}</span></p>",
                    esc(b)
                )
            });
            format!(
                "<div style=\"margin:0 0 16px\">{}{}{field}{button}{second}{}</div>\n",
                sentence("Während der Bestätigung:", waiting),
                // A heading only where the sentence is one of several cases.
                sentence(
                    match (alternative, second_button, waiting) {
                        (Some(_), _, _) => "Meistens:",
                        (_, Some(_), _) => "Nur wer den Newsletter abonniert hat:",
                        (_, _, Some(_)) => "Danach:",
                        _ => "",
                    },
                    prompt,
                ),
                sentence("Im anderen Fall:", alternative),
            )
        }
        // Never in a mail either: the list as the editor shows it, with an example.
        Block::Others { title, button, .. } => {
            use crate::util::html_escape as esc;
            format!(
                "<div style=\"margin:0 0 16px;padding:16px;border:1px solid #d1d5db;border-radius:8px\" data-text-fixed>\
                 <p style=\"margin:0 0 8px;font-weight:bold\">{}</p>\
                 <p style=\"margin:0 0 16px;color:#5f6670\">Name eines weiteren Newsletters</p>\
                 <p style=\"margin:0\"><span style=\"display:inline-block;padding:12px 24px;border-radius:6px;\
                 background:{accent};font-weight:bold;color:#ffffff\">{}</span></p></div>\n",
                esc(or_usual(title, OTHERS_WORDS[0])),
                esc(or_usual(button, OTHERS_WORDS[1])),
            )
        }
    }
}

/// Paragraphs and lists of a text field; `space` is the space below the last one.
fn paragraphs_html(text: &str, accent: &str, extra: &str, space: u8) -> String {
    let mut out = String::new();
    let sep = if extra.is_empty() { "" } else { ";" };
    let paragraphs = split_paragraphs(text);
    for (i, para) in paragraphs.iter().enumerate() {
        let below = if i + 1 == paragraphs.len() { space } else { 16 };
        let lines: Vec<&str> = para.lines().collect();
        if lines.iter().all(|l| l.trim_start().starts_with("- ")) {
            out.push_str(&format!(
                "<ul style=\"margin:0 0 {below}px;padding-left:24px{sep}{extra}\">\n"
            ));
            for l in lines {
                out.push_str(&format!(
                    "<li style=\"margin:0 0 4px\">{}</li>\n",
                    inline_html(&l.trim_start()[2..], accent)
                ));
            }
            out.push_str("</ul>\n");
        } else {
            let html: Vec<String> = lines.iter().map(|l| inline_html(l, accent)).collect();
            out.push_str(&format!(
                "<p style=\"margin:0 0 {below}px{sep}{extra}\">{}</p>\n",
                html.join("<br>\n")
            ));
        }
    }
    out
}

fn split_paragraphs(text: &str) -> Vec<String> {
    let normalized = text.replace("\r\n", "\n");
    normalized
        .split("\n\n")
        .map(|p| p.trim_matches('\n').to_string())
        .filter(|p| !p.trim().is_empty())
        .collect()
}

/// Inline pieces of a line.
#[derive(Debug, PartialEq)]
enum Piece {
    Plain(String),
    Bold(String),
    Italic(String),
    Link(String, String),
}

/// Emphasis needs text that neither starts nor ends with a space, so `2 * 3 * 4` stays text.
fn tight(s: &str) -> bool {
    !s.is_empty() && !s.starts_with(char::is_whitespace) && !s.ends_with(char::is_whitespace)
}

/// Splits a line into plain text, `**bold**`, `*italic*` and `[label](url)`. Markers without an end stay text.
fn pieces(line: &str) -> Vec<Piece> {
    pieces_at(line).into_iter().map(|(p, _)| p).collect()
}

/// Like `pieces`, each with the byte of the line its source starts at.
fn pieces_at(line: &str) -> Vec<(Piece, usize)> {
    let mut out = Vec::new();
    let mut plain = String::new();
    let mut plain_at = 0;
    let mut rest = line;
    while let Some(c) = rest.chars().next() {
        let found = if let Some(after) = rest.strip_prefix("**") {
            after
                .find("**")
                .filter(|&e| tight(&after[..e]))
                .map(|e| (Piece::Bold(after[..e].to_string()), 4 + e))
        } else if let Some(after) = rest.strip_prefix('*') {
            after
                .find('*')
                .filter(|&e| tight(&after[..e]))
                .map(|e| (Piece::Italic(after[..e].to_string()), 2 + e))
        } else if c == '[' {
            rest.find("](").and_then(|m| {
                rest[m + 2..].find(')').map(|e| {
                    (
                        Piece::Link(rest[1..m].to_string(), rest[m + 2..m + 2 + e].to_string()),
                        m + 3 + e,
                    )
                })
            })
        } else {
            None
        };
        match found {
            Some((piece, used)) => {
                if !plain.is_empty() {
                    out.push((Piece::Plain(std::mem::take(&mut plain)), plain_at));
                }
                out.push((piece, line.len() - rest.len()));
                rest = &rest[used..];
            }
            None => {
                if plain.is_empty() {
                    plain_at = line.len() - rest.len();
                }
                plain.push(c);
                rest = &rest[c.len_utf8()..];
            }
        }
    }
    if !plain.is_empty() {
        out.push((Piece::Plain(plain), plain_at));
    }
    out
}

/// All links in a text field, as (label, url).
fn links(text: &str) -> Vec<(String, String)> {
    text.lines()
        .flat_map(pieces)
        .filter_map(|p| match p {
            Piece::Link(l, u) => Some((l, u)),
            _ => None,
        })
        .collect()
}

fn inline_html(line: &str, accent: &str) -> String {
    use crate::util::html_escape as esc;
    pieces(line)
        .into_iter()
        .map(|p| match p {
            Piece::Plain(t) => esc(&t),
            Piece::Bold(t) => format!("<strong>{}</strong>", esc(&t)),
            Piece::Italic(t) => format!("<em>{}</em>", esc(&t)),
            Piece::Link(l, u) => format!(
                "<a href=\"{}\" style=\"color:{accent};text-decoration:underline\">{}</a>",
                esc(u.trim()),
                esc(&l)
            ),
        })
        .collect()
}

fn inline_text(line: &str) -> String {
    pieces(line)
        .into_iter()
        .map(|p| match p {
            Piece::Plain(t) | Piece::Bold(t) | Piece::Italic(t) => t,
            Piece::Link(l, u) if l.trim() == u.trim() => u.trim().to_string(),
            Piece::Link(l, u) => format!("{l} ({})", u.trim()),
        })
        .collect()
}

/// Builds a reader page (card 336C5489): the same blocks in the frame of the reader pages, which brings heading,
/// sender, colours and the links to imprint and privacy policy. Pages run under a policy without inline styles, so
/// the HTML carries classes only (styled in `frontend/src/app.css`); images always load over their link.
pub fn render_page(blocks: &[Block], ctx: &Context) -> String {
    use crate::util::html_escape as esc;
    let center = |a: Align| match a {
        Align::Left => "",
        Align::Center => " page-center",
        Align::Right => " page-center",
    };
    let mut out = String::new();
    for b in blocks {
        let part = match b {
            Block::Heading { text, align, .. } => format!(
                "<h2 class=\"page-heading{}\">{}</h2>\n",
                center(*align),
                page_inline(text)
            ),
            Block::Text { text, align, .. } => page_paragraphs(text, center(*align)),
            Block::Button {
                label, url, align, ..
            } => format!(
                "<p class=\"page-actions{}\"><a class=\"page-button\" href=\"{}\">{}</a></p>\n",
                center(*align),
                esc(url.trim()),
                esc(label.trim())
            ),
            Block::Note { text, .. } => format!(
                "<div class=\"page-note\">{}</div>\n",
                page_paragraphs(text, "").trim_end()
            ),
            // The reader app builds the real form at this place.
            Block::Form { .. }
            | Block::Controls { .. }
            | Block::Others { .. }
            | Block::SendNumbers { .. }
            | Block::Unreachable { .. } => continue,
            Block::Divider { .. } => "<hr class=\"page-divider\">\n".to_string(),
            Block::Page { .. } => continue,
            Block::Logo {
                media,
                width,
                align,
                link,
                ..
            } => {
                let inner = match ctx.images.get(media) {
                    Some(r) => page_logo_html(&r.link, &r.alt, (r.width, r.height), *width),
                    None => ctx
                        .frame
                        .as_ref()
                        .map(|f| f.logo.clone())
                        .unwrap_or_default(),
                };
                if inner.is_empty() {
                    continue;
                }
                let inner = match link.trim() {
                    "" => inner,
                    l => format!("<a href=\"{}\">{inner}</a>", esc(l)),
                };
                format!(
                    "<p class=\"page-figure{}\">{inner}</p>\n",
                    match align {
                        Some(Align::Right) => " page-right",
                        Some(Align::Center) => " page-center",
                        _ => "",
                    }
                )
            }
            Block::Small { text, part, .. } => {
                let words = if text.trim().is_empty() {
                    let frame = ctx.frame.as_ref();
                    match part {
                        Some(Part::Contact) => frame.map(|f| f.contact.clone()),
                        Some(Part::Legal) => frame.map(|f| f.legal.clone()),
                        _ => None,
                    }
                    .unwrap_or_default()
                } else {
                    page_small(text)
                };
                if words.is_empty() {
                    continue;
                }
                // The lines keep what they are for a screen reader, as on a page nobody changed.
                let (open, close) = match part {
                    Some(Part::Contact) => ("address", "address"),
                    Some(Part::Legal) => ("nav aria-label=\"Rechtliches\"", "nav"),
                    _ => ("p", "p"),
                };
                format!("<{open} class=\"page-small\">{words}</{close}>\n")
            }
            Block::Schedule { rows, .. } => rows
                .iter()
                .map(|r| {
                    format!(
                        "<p class=\"page-text\"><strong>{}</strong> {}</p>\n",
                        page_inline(&r.time),
                        page_inline(&r.text)
                    )
                })
                .collect(),
            Block::Spacer { size, .. } => {
                let size = match size {
                    SpacerSize::Small => "small",
                    SpacerSize::Medium => "medium",
                    SpacerSize::Large => "large",
                };
                format!("<div class=\"page-spacer-{size}\" aria-hidden=\"true\"></div>\n")
            }
            Block::Image {
                media, link, align, ..
            } => {
                let Some(r) = ctx.images.get(media) else {
                    continue;
                };
                let img = format!(
                    "<img class=\"page-image\" src=\"{}\" alt=\"{}\" width=\"{}\" height=\"{}\">",
                    esc(&r.link),
                    esc(&r.alt),
                    r.width,
                    r.height
                );
                let inner = match link.trim() {
                    "" => img,
                    l => format!("<a href=\"{}\">{img}</a>", esc(l)),
                };
                format!("<p class=\"page-figure{}\">{inner}</p>\n", center(*align))
            }
            Block::Columns {
                media,
                text,
                image_right,
                ..
            } => {
                let Some(r) = ctx.images.get(media) else {
                    continue;
                };
                let img = format!(
                    "<p class=\"page-figure\"><img class=\"page-image\" src=\"{}\" alt=\"{}\" width=\"{}\" \
                     height=\"{}\"></p>",
                    esc(&r.link),
                    esc(&r.alt),
                    r.width,
                    r.height
                );
                let words = page_paragraphs(text, "");
                let (first, second) = if *image_right {
                    (words, img)
                } else {
                    (img, words)
                };
                format!("<div class=\"page-columns\">{first}{second}</div>\n")
            }
            // A piece of a pasted mail: on a page only its visible words, never its markup (the page allows no
            // inline styles, and a public page takes no foreign HTML).
            Block::Html { html, .. } => {
                crate::html_read::plain_text(&crate::html_read::parse(html))
                    .split("\n\n")
                    .map(str::trim)
                    .filter(|p| !p.is_empty())
                    .map(|p| {
                        let lines: Vec<String> = p.lines().map(|l| esc(l.trim())).collect();
                        format!("<p class=\"page-text\">{}</p>\n", lines.join("<br>\n"))
                    })
                    .collect()
            }
        };
        out.push_str(&part);
    }
    out
}

/// A logo on a page: `size` is that of the file, `width` the chosen one.
pub(crate) fn page_logo_html(src: &str, alt: &str, size: (u32, u32), width: Option<u16>) -> String {
    use crate::util::html_escape as esc;
    let (w, h) = logo_box(size, width);
    format!(
        "<img class=\"page-image\" src=\"{}\" alt=\"{}\" width=\"{w}\" height=\"{h}\">",
        esc(src),
        esc(alt)
    )
}

/// Shown size of a logo: the chosen width, otherwise fitted like every logo.
pub(crate) fn logo_box((w, h): (u32, u32), width: Option<u16>) -> (u32, u32) {
    match width {
        Some(chosen) => {
            let chosen = u32::from(chosen);
            let high = u64::from(h) * u64::from(chosen) / u64::from(w.max(1));
            (chosen, (high as u32).max(1))
        }
        None => crate::signup_mails::logo_size(w, h),
    }
}

/// The lines of a small text on a page. Web links open beside the page, so that what was typed there stays.
pub(crate) fn page_small(text: &str) -> String {
    text.trim()
        .lines()
        .map(page_inline)
        .collect::<Vec<_>>()
        .join("<br>\n")
        .replace(
            "<a class=\"page-link\" href=\"http",
            "<a class=\"page-link\" target=\"_blank\" rel=\"noopener\" href=\"http",
        )
}

fn page_paragraphs(text: &str, extra: &str) -> String {
    let mut out = String::new();
    for para in split_paragraphs(text) {
        let lines: Vec<&str> = para.lines().collect();
        if lines.iter().all(|l| l.trim_start().starts_with("- ")) {
            out.push_str(&format!("<ul class=\"page-list{extra}\">\n"));
            for l in lines {
                out.push_str(&format!("<li>{}</li>\n", page_inline(&l.trim_start()[2..])));
            }
            out.push_str("</ul>\n");
        } else {
            let html: Vec<String> = lines.iter().map(|l| page_inline(l)).collect();
            out.push_str(&format!(
                "<p class=\"page-text{extra}\">{}</p>\n",
                html.join("<br>\n")
            ));
        }
    }
    out
}

fn page_inline(line: &str) -> String {
    use crate::util::html_escape as esc;
    // "E-Mail" never breaks at its hyphen on a narrow screen.
    let nobreak = |t: String| t.replace("E-Mail", "<span class=\"page-nobreak\">E-Mail</span>");
    pieces(line)
        .into_iter()
        .map(|p| match p {
            Piece::Plain(t) => nobreak(esc(&t)),
            Piece::Bold(t) => format!("<strong>{}</strong>", esc(&t)),
            Piece::Italic(t) => format!("<em>{}</em>", esc(&t)),
            Piece::Link(l, u) => format!(
                "<a class=\"page-link\" href=\"{}\">{}</a>",
                esc(u.trim()),
                esc(&l)
            ),
        })
        .collect()
}

/// The plain text version of the blocks, for mail programs without HTML.
pub fn render_text(blocks: &[Block]) -> String {
    render_text_with(blocks, &|_| None)
}

/// Number of footer lines at the end of the blocks: they stand below the content, after the usual "-- " line.
pub fn footer_run(blocks: &[Block]) -> usize {
    blocks
        .iter()
        .rev()
        .take_while(|b| matches!(b, Block::Small { part: Some(p), .. } if p.is_footer()))
        .count()
}

/// Like `render_text`, with `from_settings` giving the words of a `Small` block without own words.
pub fn render_text_with(
    blocks: &[Block],
    from_settings: &dyn Fn(Part) -> Option<String>,
) -> String {
    let (body, footer) = blocks.split_at(blocks.len() - footer_run(blocks));
    let mut text = text_parts(body, from_settings).join("\n\n");
    let footer = text_parts(footer, from_settings);
    if !footer.is_empty() {
        text = format!("{}\n\n-- \n{}", text.trim_end(), footer.join("\n"));
    }
    text.push('\n');
    text
}

fn text_parts(blocks: &[Block], from_settings: &dyn Fn(Part) -> Option<String>) -> Vec<String> {
    blocks
        .iter()
        .filter_map(|b| match b {
            Block::Logo { link, .. } if !link.trim().is_empty() => {
                Some(format!("[Logo]: {}", link.trim()))
            }
            Block::Logo { .. } => None,
            // The text version names the button's address itself.
            Block::Small {
                part: Some(Part::LinkFallback),
                ..
            } => None,
            Block::Small { text, part, .. } if text.trim().is_empty() => {
                part.and_then(from_settings).filter(|t| !t.is_empty())
            }
            Block::Small { text, .. } => Some(
                text.trim()
                    .lines()
                    .map(inline_text)
                    .collect::<Vec<_>>()
                    .join("\n"),
            ),
            Block::Heading { text, .. } => Some(inline_text(text.trim())),
            Block::Text { text, .. } | Block::Note { text, .. } | Block::Columns { text, .. } => {
                Some(
                    split_paragraphs(text)
                        .iter()
                        .map(|p| p.lines().map(inline_text).collect::<Vec<_>>().join("\n"))
                        .collect::<Vec<_>>()
                        .join("\n\n"),
                )
            }
            Block::Button { label, url, .. } => Some(format!("{}: {}", label.trim(), url.trim())),
            Block::Divider { .. } => Some("----------".to_string()),
            Block::Page { .. } => None,
            Block::Schedule { rows, .. } => Some(
                rows.iter()
                    .map(|r| {
                        format!("{} {}", inline_text(&r.time), inline_text(&r.text))
                            .trim()
                            .to_string()
                    })
                    .collect::<Vec<_>>()
                    .join("\n"),
            ),
            Block::Spacer { .. } => None,
            Block::Image { link, .. } if !link.trim().is_empty() => {
                Some(format!("[Bild]: {}", link.trim()))
            }
            Block::Image { .. } => None,
            Block::Html { html, .. } => {
                Some(crate::html_read::plain_text(&crate::html_read::parse(html)))
                    .filter(|t| !t.is_empty())
            }
            Block::Form {
                email_label,
                button_label,
                consent_text,
                consent_hint,
                ..
            } => Some(format!(
                "[Anmeldeformular]\n{}\n[ ] {} {}\n[{}]",
                email_label.trim(),
                consent_text.trim(),
                or_usual(consent_hint, CONSENT_HINT),
                button_label.trim()
            )),
            Block::SendNumbers {
                sent,
                skipped,
                failed,
            } => Some(
                [sent, skipped, failed]
                    .into_iter()
                    .zip(NUMBER_LABELS)
                    .zip(NUMBER_CODES)
                    .map(|((own, usual), code)| format!("{}: {code}", or_usual(own, usual)))
                    .collect::<Vec<_>>()
                    .join("\n"),
            ),
            Block::Unreachable { title, hint } => Some(
                format!(
                    "{}\n{{{{unreachable}}}}\n\n{}",
                    or_usual(title, UNREACHABLE_TITLE),
                    hint.trim()
                )
                .trim_end()
                .to_string(),
            ),
            Block::Controls {
                waiting,
                prompt,
                email_label,
                button,
                alternative,
                second_button,
            } => Some(
                [waiting, prompt, alternative, email_label]
                    .into_iter()
                    .flatten()
                    .map(|s| s.trim().to_string())
                    .chain(
                        button
                            .iter()
                            .chain(second_button)
                            .map(|b| format!("[{}]", b.trim())),
                    )
                    .collect::<Vec<_>>()
                    .join("\n"),
            ),
            Block::Others { title, button, .. } => Some(format!(
                "[Weitere Newsletter]\n{}\n[{}]",
                or_usual(title, OTHERS_WORDS[0]),
                or_usual(button, OTHERS_WORDS[1])
            )),
        })
        .collect()
}

/// Content of a mail as it is saved: the HTML and text that go out, and the blocks they came from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Content {
    pub html: Option<String>,
    pub text: String,
    /// The blocks as JSON, `None` for pasted HTML or text only.
    pub blocks: Option<String>,
    pub text_manual: bool,
}

/// The one way from what a person or the assistant sends to what is saved. With blocks the program builds HTML
/// and (unless `text_manual`) the text; without, HTML and text stay as given.
pub fn content(
    blocks: Option<&serde_json::Value>,
    text: &str,
    html: Option<&str>,
    text_manual: bool,
    ctx: &Context,
) -> Result<Content, String> {
    let Some(value) = blocks.filter(|v| !v.is_null()) else {
        return Ok(Content {
            html: html.map(str::to_string),
            text: text.to_string(),
            blocks: None,
            text_manual: true,
        });
    };
    let list: Vec<Block> = serde_json::from_value(value.clone())
        .map_err(|e| format!("Die Bausteine sind nicht lesbar: {e}"))?;
    if list.is_empty() {
        return Err("Bitte mindestens einen Baustein einfügen.".into());
    }
    validate(&list, ctx)?;
    // Mails to readers and pages have a frame of their own rules; everything else is a newsletter draft.
    let draft = !ctx.allow_frame && !ctx.allow_form;
    let list = if draft {
        without_default_footer(list)
    } else {
        list
    };
    if list.is_empty() {
        return Err("Bitte mindestens einen Baustein einfügen.".into());
    }
    let text = if text_manual {
        if text.trim().is_empty() {
            return Err(
                "Bitte eine Textfassung schreiben oder sie automatisch entstehen lassen.".into(),
            );
        }
        text.to_string()
    } else {
        render_text(&list)
    };
    let (html, text) = if draft {
        draft_content(&list, ctx, text_manual.then_some(text.as_str()))
    } else {
        (render_html(&list, ctx), text)
    };
    Ok(Content {
        html: Some(html),
        text,
        blocks: Some(serde_json::to_string(&list).expect("blocks serialize")),
        text_manual,
    })
}

/// Tokens of the images a mail HTML embeds (`cid:media-<token>@newsletter`), each once.
pub fn embedded_tokens(html: &str) -> Vec<String> {
    let mut out: Vec<String> = html
        .split("cid:media-")
        .skip(1)
        .filter_map(|rest| rest.split_once("@newsletter").map(|(t, _)| t))
        .filter(|t| {
            !t.is_empty()
                && t.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        })
        .map(str::to_string)
        .collect();
    out.sort();
    out.dedup();
    out
}

/// The mail for looking at it in the browser: embedded images (`cid:`) load by their link instead, as a page has
/// no mail parts. Sending keeps them embedded.
pub async fn embedded_as_links(
    pool: &sqlx::MySqlPool,
    customer: u64,
    public_url: &str,
    html: &str,
) -> Result<String, sqlx::Error> {
    let mut out = html.to_string();
    for token in embedded_tokens(html) {
        // nl-frei: preview of a campaign the caller checked against the scope; only its customer's media
        let filename: Option<String> =
            sqlx::query_scalar("SELECT filename FROM media WHERE customer_id = ? AND token = ?")
                .bind(customer)
                .bind(&token)
                .fetch_optional(pool)
                .await?;
        if let Some(f) = filename {
            out = out.replace(
                &format!("cid:media-{token}@newsletter"),
                &crate::media::link(public_url, &token, &f),
            );
        }
    }
    Ok(out)
}

/// The images a mail of `customer` embeds, read from "Medien" for sending. An image deleted since is left out.
pub async fn inline_images(
    pool: &sqlx::MySqlPool,
    customer: u64,
    html: Option<&str>,
) -> Result<Vec<crate::mailer::InlineImage>, sqlx::Error> {
    use crate::media::storage::{DatabaseStorage, MediaStorage, Slot};
    let mut conn = pool.acquire().await?;
    let mut out = vec![];
    for token in embedded_tokens(html.unwrap_or_default()) {
        // nl-frei: system run and test mail: the campaign was checked by the caller; only its customer's media
        let row: Option<(u64, String)> =
            sqlx::query_as("SELECT id, mime FROM media WHERE customer_id = ? AND token = ?")
                .bind(customer)
                .bind(&token)
                .fetch_optional(&mut *conn)
                .await?;
        let Some((id, mime)) = row else { continue };
        // Only pictures travel inside a mail; a PDF is never attached.
        if !mime.starts_with("image/") {
            continue;
        }
        // The bytes come from the storage of "Medien", wherever it keeps them.
        if let Some(data) = DatabaseStorage.read(&mut conn, id, Slot::Current).await? {
            out.push(crate::mailer::InlineImage {
                cid: format!("media-{token}@newsletter"),
                mime,
                data,
            });
        }
    }
    Ok(out)
}

impl crate::store::Store {
    /// What the blocks of this customer are built with: accent colour and the images the blocks use.
    pub async fn mail_context(
        &self,
        blocks: &[Block],
        public_url: &str,
    ) -> Result<Context, crate::store::StoreError> {
        let customer = self.customer().await?;
        let mut ctx = Context::new(customer.color());
        ctx.font = customer.font;
        for id in media_ids(blocks) {
            // An image deleted from "Medien" is missing here; `validate` names the block.
            let Ok(m) = self.medium(id).await else {
                continue;
            };
            // A PDF is linked, never shown or embedded.
            if m.mime == crate::media::PDF {
                continue;
            }
            ctx.images.insert(
                id,
                ImageRef {
                    link: crate::media::link(public_url, &m.token, &m.filename),
                    token: m.token,
                    alt: m.alt_text,
                    width: m.width,
                    height: m.height,
                    mime: m.mime,
                    bytes: u64::try_from(m.bytes).unwrap_or_default(),
                },
            );
        }
        Ok(ctx)
    }

    /// The blocks of a campaign with their context and whether its text is the person's own; `None` for a mail
    /// without blocks.
    pub async fn campaign_block_context(
        &self,
        id: u64,
        public_url: &str,
    ) -> Result<Option<(Vec<Block>, Context, bool)>, crate::store::StoreError> {
        let (json, text_manual) = self.campaign_blocks(id).await?;
        let Some(json) = json else {
            return Ok(None);
        };
        let Ok(blocks) = parse(&json) else {
            return Ok(None);
        };
        let ctx = self.mail_context(&blocks, public_url).await?;
        Ok(Some((blocks, ctx, text_manual)))
    }

    /// Blocks of a campaign (JSON) and whether its text is the person's own.
    pub async fn campaign_blocks(
        &self,
        id: u64,
    ) -> Result<(Option<String>, bool), crate::store::StoreError> {
        // nl-frei: campaign level: the caller checked the campaign against the scope (`versand_gate`, `versand_pruefen`)
        let row: Option<(Option<String>, bool)> = sqlx::query_as(
            "SELECT blocks, text_manual FROM campaigns WHERE id = ? AND mandant_id = ?",
        )
        .bind(id)
        .bind(self.mandant())
        .fetch_optional(self.pool())
        .await?;
        row.ok_or(crate::store::StoreError::NotFound)
    }

    /// Stores the blocks next to the HTML built from them; called right after saving subject, text and HTML.
    pub async fn set_campaign_blocks(
        &self,
        id: u64,
        blocks: Option<&str>,
        text_manual: bool,
    ) -> Result<(), crate::store::StoreError> {
        // nl-frei: campaign level: the caller checked the campaign against the scope (`versand_gate`, `versand_pruefen`)
        sqlx::query(
            "UPDATE campaigns SET blocks = ?, text_manual = ? \
             WHERE id = ? AND mandant_id = ? AND status IN ('draft', 'paused')",
        )
        .bind(blocks)
        .bind(text_manual)
        .bind(id)
        .bind(self.mandant())
        .execute(self.pool())
        .await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<Block> {
        parse(
            r#"[
            {"type":"heading","text":"Neues aus der Beispielpraxis"},
            {"type":"text","text":"Hallo,\n**neu** ist *alles*: [Termine](https://example.test/t).\n\n- eins\n- zwei"},
            {"type":"button","label":"Termin buchen","url":"https://example.test/b","align":"center"},
            {"type":"note","text":"Am 24. geschlossen."},
            {"type":"divider"},
            {"type":"spacer","size":"large"}
        ]"#,
        )
        .unwrap()
    }

    #[test]
    fn looks_take_only_colours_and_bounded_values() {
        let c = Context::new("#0054a3");
        let check = |json: &str| {
            let blocks: Vec<Block> = serde_json::from_str(json).unwrap();
            validate(&blocks, &c)
        };
        let text = |look: &str| format!(r#"[{{"type":"text","text":"a","look":{look}}}]"#);
        assert!(
            check(&text(
                r##"{"color":"#123456","frames":[{"background":"#ffffff"}],"column":1}"##
            ))
            .is_ok()
        );
        // Nothing that could leave the style attribute.
        assert!(check(&text(r##"{"color":"red\" onclick=\"x"}"##)).is_err());
        assert!(
            check(&text(
                r##"{"frames":[{"background":"url(https://example.test/x)"}]}"##
            ))
            .is_err()
        );
        assert!(check(&text(r#"{"column":5}"#)).is_err());
        assert!(check(&text(r#"{"frames":[{},{},{},{}]}"#)).is_err());
        let row =
            r#"{"type":"schedule","rows":[{"time":"9 Uhr","text":"Start"}],"time_width":900}"#;
        assert!(check(&format!("[{row}]")).is_err());
        // The look of the whole mail stands once, at the start.
        assert!(check(r#"[{"type":"page"},{"type":"text","text":"a"}]"#).is_ok());
        assert!(check(r#"[{"type":"text","text":"a"},{"type":"page"}]"#).is_err());
    }

    #[test]
    fn signup_form_errors_are_correct_german() {
        let ctx = Context {
            allow_form: true,
            ..Context::new("#0054a3")
        };
        let error = |email: &str, button: &str, consent: &str| {
            validate(
                &[Block::Form {
                    email_label: email.into(),
                    email_placeholder: String::new(),
                    button_label: button.into(),
                    consent_text: consent.into(),
                    consent_hint: String::new(),
                    choice_title: String::new(),
                    choice_more: String::new(),
                    choice_hint: String::new(),
                }],
                &ctx,
            )
            .unwrap_err()
        };
        assert!(
            error("", "b", "c").ends_with("Bitte die Beschriftung des E-Mail-Felds eintragen.")
        );
        assert!(error("a", "", "c").ends_with("Bitte die Knopfbeschriftung eintragen."));
        assert!(error("a", "b", "").ends_with("Bitte den Einwilligungstext eintragen."));
        assert!(
            error("a", "b", &"x".repeat(501)).ends_with(
                "Der Einwilligungstext darf höchstens 500 Zeichen in einer Zeile haben."
            )
        );
    }

    #[test]
    fn parse_reads_all_kinds_with_defaults() {
        let b = sample();
        assert_eq!(b.len(), 6);
        assert_eq!(
            b[0],
            Block::Heading {
                text: "Neues aus der Beispielpraxis".into(),
                align: Align::Left,
                look: Default::default(),
            }
        );
        assert_eq!(
            b[5],
            Block::Spacer {
                size: SpacerSize::Large,
                look: Default::default(),
            }
        );
        assert!(parse(r#"[{"type":"video"}]"#).is_err());
    }

    #[test]
    fn html_is_a_table_document_with_accent_and_escaping() {
        let mut b = sample();
        b.push(Block::Text {
            text: "<script>alert('x')</script> & co".into(),
            align: Align::Center,
            look: Default::default(),
        });
        let html = render_html(&b, &Context::new("#0054a3"));
        assert!(html.starts_with("<!DOCTYPE html>"));
        assert!(html.contains("</body>"));
        assert!(html.contains("max-width:600px"));
        assert!(html.contains(">Neues aus der Beispielpraxis</h1>"));
        assert!(html.contains("<strong>neu</strong> ist <em>alles</em>"));
        assert!(html.contains("<a href=\"https://example.test/t\""));
        assert!(html.contains("<li style=\"margin:0 0 4px\">eins</li>"));
        assert!(html.contains("bgcolor=\"#0054a3\""));
        assert!(html.contains(">Termin buchen</a>"));
        assert!(html.contains("height:48px"));
        assert!(html.contains("&lt;script&gt;alert(&#39;x&#39;)&lt;/script&gt; &amp; co"));
        assert!(!html.contains("<script>"));
        assert!(html.contains("text-align:center\">&lt;script"));
    }

    #[test]
    fn html_piece_goes_out_as_it_was_and_gives_its_text() {
        let piece = Block::Html {
            html: "<table><tr><td>Unser <b>Team</b></td><td><a href=\"https://example.test/t\">Seite</a></td></tr></table>"
                .into(), look: Default::default(),};
        let html = render_html(std::slice::from_ref(&piece), &Context::default());
        assert!(html.contains(
            "<td>Unser <b>Team</b></td><td><a href=\"https://example.test/t\">Seite</a></td>"
        ));
        assert_eq!(
            render_text(&[
                piece.clone(),
                Block::Divider {
                    look: Default::default()
                }
            ]),
            "Unser Team\nSeite (https://example.test/t)\n\n----------\n"
        );
        assert!(validate(&[piece], &Context::default()).is_ok());
        let e = validate(
            &[Block::Html {
                html: " ".into(),
                look: Default::default(),
            }],
            &Context::default(),
        )
        .unwrap_err();
        assert_eq!(e, "Baustein 1 (HTML-Stück): Das HTML-Stück ist leer.");
        assert!(parse(r#"[{"type":"html","html":"<p>x</p>"}]"#).is_ok());
    }

    #[test]
    fn html_is_stable_for_same_blocks() {
        assert_eq!(
            render_html(&sample(), &Context::new("#0054a3")),
            render_html(&sample(), &Context::new("#0054a3"))
        );
        assert_ne!(
            render_html(&sample(), &Context::new("#0054a3")),
            render_html(&sample(), &Context::new("#aa3300"))
        );
    }

    #[test]
    fn text_version_follows_the_blocks() {
        assert_eq!(
            render_text(&sample()),
            "Neues aus der Beispielpraxis\n\n\
             Hallo,\nneu ist alles: Termine (https://example.test/t).\n\n- eins\n- zwei\n\n\
             Termin buchen: https://example.test/b\n\n\
             Am 24. geschlossen.\n\n\
             ----------\n"
        );
    }

    #[test]
    fn validate_rejects_bad_links_and_empty_text() {
        assert!(validate(&sample(), &Context::default()).is_ok());
        let e = validate(
            &[Block::Button {
                label: "Los".into(),
                url: "javascript:alert(1)".into(),
                align: Align::Left,
                fill: Default::default(),
                radius: Default::default(),
                padding: Default::default(),
                look: Default::default(),
            }],
            &Context::default(),
        )
        .unwrap_err();
        assert!(e.starts_with("Baustein 1 (Knopf):"), "{e}");
        let e = validate(
            &[
                Block::Divider {
                    look: Default::default(),
                },
                Block::Text {
                    text: "[hier](javascript:x)".into(),
                    align: Align::Left,
                    look: Default::default(),
                },
            ],
            &Context::default(),
        )
        .unwrap_err();
        assert!(e.starts_with("Baustein 2 (Text):"), "{e}");
        assert!(
            validate(
                &[Block::Heading {
                    text: "  ".into(),
                    align: Align::Left,
                    look: Default::default(),
                }],
                &Context::default()
            )
            .is_err()
        );
        assert!(
            validate(
                &[Block::Button {
                    label: "Bestätigen".into(),
                    url: "{{confirm_link}}".into(),
                    align: Align::Center,
                    fill: Default::default(),
                    radius: Default::default(),
                    padding: Default::default(),
                    look: Default::default(),
                }],
                &Context::default()
            )
            .is_ok()
        );
    }

    #[test]
    fn unfinished_markers_stay_text() {
        assert_eq!(
            pieces("2 * 3 = 6 and [x] **"),
            vec![Piece::Plain("2 * 3 = 6 and [x] **".into())]
        );
    }

    #[test]
    fn content_builds_html_and_text_from_blocks_or_keeps_pasted_html() {
        let blocks = serde_json::json!([{"type": "heading", "text": "Hallo"}]);
        let c = content(Some(&blocks), "", None, false, &Context::new("#0054a3")).unwrap();
        let list = parse(&blocks.to_string()).unwrap();
        assert_eq!(
            c.html.as_deref(),
            Some(render_html(&list, &Context::new("#0054a3")).as_str())
        );
        assert_eq!(c.text, "Hallo\n");
        assert_eq!(
            c.blocks.as_deref(),
            Some(r#"[{"type":"heading","text":"Hallo","align":"left"}]"#)
        );
        assert!(!c.text_manual);
        // Own text version stays.
        let c = content(
            Some(&blocks),
            "Eigener Text",
            None,
            true,
            &Context::new("#0054a3"),
        )
        .unwrap();
        assert_eq!(c.text, "Eigener Text");
        assert!(content(Some(&blocks), " ", None, true, &Context::new("#0054a3")).is_err());
        // Pasted HTML: as given, no blocks.
        let c = content(None, "T", Some("<p>x</p>"), false, &Context::new("#0054a3")).unwrap();
        assert_eq!(
            (c.html.as_deref(), c.blocks, c.text_manual),
            (Some("<p>x</p>"), None, true)
        );
        assert!(
            content(
                Some(&serde_json::json!([])),
                "",
                None,
                false,
                &Context::new("#0054a3")
            )
            .is_err()
        );
    }

    fn with_images() -> Context {
        let mut ctx = Context::new("#0054a3");
        let r = |token: &str, alt: &str, bytes: u64| ImageRef {
            link: format!("https://news.example.test/media/{token}/bild.jpg"),
            token: token.into(),
            alt: alt.into(),
            width: 1200,
            height: 600,
            mime: "image/jpeg".into(),
            bytes,
        };
        ctx.images.insert(1, r("tok1", "Praxis \"innen\"", 120_000));
        ctx.images.insert(2, r("tok2", "", 200_000));
        ctx
    }

    #[test]
    fn image_over_link_or_embedded_with_description() {
        let ctx = with_images();
        let blocks = parse(
            r#"[{"type":"image","media":1,"link":"https://example.test/praxis"},
                {"type":"image","media":2,"embed":true,"align":"center"},
                {"type":"image","media":2,"embed":true}]"#,
        )
        .unwrap();
        assert!(validate(&blocks, &ctx).is_ok());
        let html = render_html(&blocks, &ctx);
        assert!(
            html.contains("<a href=\"https://example.test/praxis\"><img src=\"https://news.example.test/media/tok1/bild.jpg\" alt=\"Praxis &quot;innen&quot;\" width=\"536\" height=\"268\""),
            "{html}"
        );
        assert!(
            html.contains("<img src=\"cid:media-tok2@newsletter\" alt=\"\""),
            "{html}"
        );
        // The same embedded image goes into the mail once.
        assert_eq!(embedded(&blocks, &ctx).len(), 1);
        assert_eq!(embedded_bytes(&blocks, &ctx), 200_000);
        assert_eq!(images_without_description(&blocks, &ctx), vec![2, 3]);
        assert_eq!(media_ids(&blocks), vec![1, 2]);
        assert_eq!(
            render_text(&blocks),
            "[Bild]: https://example.test/praxis\n"
        );
        let e = validate(&parse(r#"[{"type":"image","media":9}]"#).unwrap(), &ctx).unwrap_err();
        assert!(e.starts_with("Baustein 1 (Bild):"), "{e}");
    }

    #[test]
    fn page_html_uses_classes_only_and_escapes() {
        // Reader pages (card 336C5489) run under a policy without inline styles: classes only, no tables.
        let blocks = parse(
            r#"[{"type":"heading","text":"Willkommen <b>"},
                {"type":"text","text":"Hallo **Sie**, [neu anmelden]({{signup_link}}).\n\n- eins\n- zwei","align":"center"},
                {"type":"button","label":"Zur Anmeldung","url":"{{signup_link}}"},
                {"type":"note","text":"Spam-Ordner?"},
                {"type":"divider"},
                {"type":"spacer","size":"small"}]"#,
        )
        .unwrap();
        let html = render_page(&blocks, &Context::new("#0054a3"));
        assert!(!html.contains("style="), "{html}");
        assert!(!html.contains("<table"), "{html}");
        assert!(
            html.contains("<h2 class=\"page-heading\">Willkommen &lt;b&gt;</h2>"),
            "{html}"
        );
        assert!(
            html.contains("<p class=\"page-text page-center\">Hallo <strong>Sie</strong>, <a class=\"page-link\" href=\"{{signup_link}}\">neu anmelden</a>.</p>"),
            "{html}"
        );
        assert!(
            html.contains("<ul class=\"page-list page-center\">"),
            "{html}"
        );
        assert!(
            html.contains("<p class=\"page-actions\"><a class=\"page-button\" href=\"{{signup_link}}\">Zur Anmeldung</a></p>"),
            "{html}"
        );
        assert!(
            html.contains("<div class=\"page-note\"><p class=\"page-text\">Spam-Ordner?</p></div>"),
            "{html}"
        );
        assert!(html.contains("<hr class=\"page-divider\">"), "{html}");
        assert!(
            html.contains("<div class=\"page-spacer-small\" aria-hidden=\"true\"></div>"),
            "{html}"
        );
    }

    #[test]
    fn page_shows_an_html_piece_as_its_text_only() {
        let blocks = vec![Block::Html {
            html: "<table><tr><td style=\"color:red\">Hallo <b>Welt</b> &amp; Co</td></tr></table><script>alert(1)</script>"
                .into(), look: Default::default(),}];
        let html = render_page(&blocks, &Context::new("#0054a3"));
        assert!(
            html.contains("<p class=\"page-text\">Hallo Welt &amp; Co</p>"),
            "{html}"
        );
        for bad in ["style=", "<table", "<script", "alert"] {
            assert!(!html.contains(bad), "{bad}: {html}");
        }
    }

    #[test]
    fn page_images_load_over_their_link_even_when_embedded_in_mails() {
        let ctx = with_images();
        let html = render_page(
            &parse(r#"[{"type":"image","media":2,"embed":true,"link":"https://example.test/x"}]"#)
                .unwrap(),
            &ctx,
        );
        assert!(
            html.contains("<a href=\"https://example.test/x\"><img class=\"page-image\" src=\"https://news.example.test/media/tok2/"),
            "{html}"
        );
        assert!(!html.contains("cid:"), "{html}");
    }
}
