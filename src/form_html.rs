//! The HTML of sign-up forms as people write it (card 656D40E8). It runs on foreign websites, so only what is on the
//! fixed lists below ever leaves the server: elements, attributes and style properties. The result is a tree, not
//! text; the script of the website builds it node by node, so nothing is ever read as markup a second time.
//! Everything that is refused becomes a [`Problem`] with its line; a draft with problems is shown without the refused
//! parts and cannot be published.

use crate::html_read::{self, Node};
use crate::util::html_escape;
use serde::Serialize;
use serde_json::{Value, json};

/// Longest HTML of a form, in characters.
pub const MAX_LEN: usize = 20_000;
/// Longest consent sentence sent with a signup (`web::consent_sentence` refuses more).
const MAX_CONSENT: usize = 1000;
const MAX_DEPTH: usize = 20;
const MAX_NODES: usize = 400;
const MAX_PROBLEMS: usize = 12;

/// Room for three lines under the button, so a message never pushes the page.
pub const LINE_STYLE: &[(&str, &str)] = &[("min-height", "4.5em"), ("min-height", "3lh")];

/// Set on the form element itself, on the website and in the preview: nothing in the form is painted or clickable
/// outside of it, whatever its styles and the classes of the website say. The margin leaves room for a focus ring.
pub const FORM_STYLE: &[(&str, &str)] = &[("contain", "paint"), ("overflow-clip-margin", "8px")];

/// The consent lies above everything else in the form: nothing beside it covers the sentence. Long words in it break, so
/// it never gets wider than the form, also where the website centres its fields.
const CONSENT_STYLE: &[(&str, &str)] = &[
    ("position", "relative"),
    ("z-index", "1"),
    ("overflow-wrap", "anywhere"),
    ("unicode-bidi", "isolate"),
];
/// Around the label: whatever stands before or after it, the sentence starts on a line of its own.
const CONSENT_LINE: &[(&str, &str)] = &[("display", "block")];
/// Spacing (px) on both sides of the consent, all together: more would leave a phone no room for the sentence.
const MAX_CONSENT_ROOM: f64 = 160.0;

/// What a newsletter starts with. No look of its own: the classes are styled by the website.
pub const DEFAULT: &str = r#"<h3 class="nl-heading">{{heading}}</h3>
<input class="nl-email" type="email" name="email" placeholder="Ihre E-Mail">
<label class="nl-consent">
  <input type="checkbox" name="consent">
  {{consent_text}}
</label>
<a class="nl-privacy" href="{{privacy_url}}">Datenschutzerklärung</a>
<button class="nl-submit">{{button_label}}</button>
<div class="nl-status"></div>
"#;

/// The texts of one form; always plain text.
#[derive(Debug, Clone, Default)]
pub struct Values {
    pub heading: String,
    pub button_label: String,
    pub consent_text: String,
    /// `None`: no privacy address, the link is left out.
    pub privacy_url: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Problem {
    /// Line in the HTML; `None` when something is missing.
    pub line: Option<usize>,
    pub text: String,
}

/// One node that may be shown on a website.
#[derive(Debug, Clone, PartialEq)]
pub enum Part {
    Text(String),
    Element {
        name: &'static str,
        attributes: Vec<(String, String)>,
        style: Vec<(String, String)>,
        children: Vec<Part>,
    },
}

impl Part {
    pub fn element(name: &'static str, attributes: &[(&str, &str)], children: Vec<Part>) -> Part {
        Part::Element {
            name,
            attributes: attributes
                .iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect(),
            style: Vec::new(),
            children,
        }
    }

    pub fn styled(mut self, declarations: &[(&str, &str)]) -> Part {
        if let Part::Element { style, .. } = &mut self {
            style.extend(
                declarations
                    .iter()
                    .map(|(k, v)| (k.to_string(), v.to_string())),
            );
        }
        self
    }

    pub fn attribute(&self, wanted: &str) -> Option<&str> {
        match self {
            Part::Element { attributes, .. } => attributes
                .iter()
                .find(|(k, _)| k == wanted)
                .map(|(_, v)| v.as_str()),
            Part::Text(_) => None,
        }
    }

    fn set(&mut self, key: &str, value: &str) {
        if let Part::Element { attributes, .. } = self {
            attributes.retain(|(k, _)| k != key);
            attributes.push((key.to_string(), value.to_string()));
        }
    }

    fn has_class(&self, class: &str) -> bool {
        self.attribute("class")
            .is_some_and(|c| c.split_whitespace().any(|x| x == class))
    }

    /// For the script: text as a string, an element as `[name, attributes, style, children]`.
    pub fn json(&self) -> Value {
        match self {
            Part::Text(t) => json!(t),
            Part::Element {
                name,
                attributes,
                style,
                children,
            } => json!([
                name,
                attributes,
                style,
                children.iter().map(Part::json).collect::<Vec<_>>()
            ]),
        }
    }

    /// As HTML text, for the preview of the administration.
    pub fn html(&self) -> String {
        match self {
            Part::Text(t) => html_escape(t),
            Part::Element {
                name,
                attributes,
                style,
                children,
            } => {
                let mut out = format!("<{name}");
                for (k, v) in attributes {
                    out.push_str(&format!(" {k}=\"{}\"", html_escape(v)));
                }
                if !style.is_empty() {
                    let css: Vec<String> = style.iter().map(|(k, v)| format!("{k}:{v}")).collect();
                    out.push_str(&format!(" style=\"{}\"", html_escape(&css.join(";"))));
                }
                out.push('>');
                if !matches!(*name, "input" | "br" | "hr") {
                    for c in children {
                        out.push_str(&c.html());
                    }
                    out.push_str(&format!("</{name}>"));
                }
                out
            }
        }
    }

    fn text(&self) -> String {
        match self {
            Part::Text(t) => t.clone(),
            Part::Element { children, .. } => children.iter().map(Part::text).collect(),
        }
    }
}

/// The checked HTML of one form.
#[derive(Debug, Clone, Default)]
pub struct Checked {
    pub parts: Vec<Part>,
    pub problems: Vec<Problem>,
}

impl Checked {
    pub fn html(&self) -> String {
        self.parts.iter().map(Part::html).collect()
    }
}

/// Elements people may use; the output only ever carries these names.
const ELEMENTS: &[&str] = &[
    "div", "section", "fieldset", "legend", "p", "span", "h2", "h3", "h4", "h5", "h6", "strong",
    "b", "em", "i", "u", "small", "br", "hr", "ul", "ol", "li", "label", "input", "button", "a",
];

/// Elements that go with everything in them; all other unknown ones only lose their own tag in the preview.
const DROPPED: &[&str] = &[
    "script", "style", "iframe", "frame", "frameset", "object", "embed", "applet", "svg", "math",
    "template", "noscript", "title", "textarea", "select", "option", "video", "audio", "canvas",
    "portal", "head", "link", "meta", "base", "img", "picture", "source",
];

const PLACEHOLDERS: &[&str] = &["heading", "button_label", "consent_text", "privacy_url"];

struct Walk<'a> {
    html: &'a str,
    values: &'a Values,
    problems: Vec<Problem>,
    nodes: usize,
    emails: usize,
    consents: usize,
    /// The box stands in a label that shows the consent text.
    consent_named: bool,
    buttons: usize,
    lines: usize,
    privacy: usize,
    checks: usize,
    /// Spacing around and in the consent, in px.
    consent_room: f64,
    /// Elements without text, and line breaks, in the label of the consent.
    consent_empty: usize,
    consent_breaks: usize,
}

/// Position in the tree that some elements depend on.
#[derive(Clone, Copy, Default)]
struct Place {
    depth: usize,
    /// Directly in a label.
    in_label: bool,
    /// Somewhere in a link, button or label: no other control fits in there.
    in_control: bool,
    /// In an element that browsers show in another size; nested they would shrink a text to nothing.
    sized: bool,
}

/// Checks the HTML and fills in the texts of the form.
pub fn check(html: &str, values: &Values) -> Checked {
    if html.chars().count() > MAX_LEN {
        return Checked {
            parts: Vec::new(),
            problems: vec![Problem {
                line: None,
                text: format!(
                    "Das HTML ist zu lang. Erlaubt sind höchstens {} Zeichen.",
                    thousands(MAX_LEN)
                ),
            }],
        };
    }
    let mut w = Walk {
        html,
        values,
        problems: Vec::new(),
        nodes: 0,
        emails: 0,
        consents: 0,
        consent_named: false,
        buttons: 0,
        lines: 0,
        privacy: 0,
        checks: 0,
        consent_room: 0.0,
        consent_empty: 0,
        consent_breaks: 0,
    };
    let nodes = html_read::parse(html);
    let (parts, _) = w.children(&nodes, Place::default());
    w.missing();
    if braces(&parts) {
        w.problem(
            None,
            "Zwei geschweifte Klammern „{{“ stehen nebeneinander, sobald ein leeres Element dazwischen wegfällt. Bitte \
             löschen Sie eine davon.",
        );
    }
    Checked {
        parts,
        problems: w.problems,
    }
}

/// Whether something that goes without a trace (an empty heading, the unused place of the bot check) leaves two braces
/// side by side: a website whose own framework reads `{{…}}` would evaluate what follows.
fn braces(parts: &[Part]) -> bool {
    let mut open = false;
    for p in parts {
        match p {
            Part::Text(t) => {
                if open && t.starts_with('{') {
                    return true;
                }
                open = t.ends_with('{');
            }
            p if p.has_class("nl-check") => {}
            Part::Element { children, .. } => {
                if braces(children) {
                    return true;
                }
                open = false;
            }
        }
    }
    false
}

fn thousands(n: usize) -> String {
    format!("{}.{:03}", n / 1000, n % 1000)
}

impl Walk<'_> {
    fn problem_at(&mut self, start: usize, text: impl Into<String>) {
        let line = self.html[..start].matches('\n').count() + 1;
        self.problem(Some(line), text);
    }

    fn problem(&mut self, line: Option<usize>, text: impl Into<String>) {
        let p = Problem {
            line,
            text: text.into(),
        };
        if self.problems.len() < MAX_PROBLEMS && !self.problems.contains(&p) {
            self.problems.push(p);
        }
    }

    /// What a form cannot do without.
    fn missing(&mut self) {
        let one = |n: usize, none: &str, many: &str| match n {
            0 => Some(none.to_string()),
            1 => None,
            _ => Some(many.to_string()),
        };
        let found = [
            one(
                self.emails,
                "Es fehlt das E-Mail-Feld: <input type=\"email\" name=\"email\">.",
                "Das E-Mail-Feld (name=\"email\") darf nur einmal vorkommen.",
            ),
            one(
                self.consents,
                "Es fehlt die Einwilligung: <label><input type=\"checkbox\" name=\"consent\"> {{consent_text}}</label>.",
                "Das Kästchen der Einwilligung (name=\"consent\") darf nur einmal vorkommen.",
            ),
            (self.consents == 1 && !self.consent_named).then(|| {
                "Das Kästchen der Einwilligung muss direkt in einem <label> stehen, das auch {{consent_text}} enthält."
                    .to_string()
            }),
            one(
                self.buttons,
                "Es fehlt der Knopf: <button class=\"nl-submit\">{{button_label}}</button>.",
                "Der Knopf (<button>) darf nur einmal vorkommen.",
            ),
            one(
                self.lines,
                "Es fehlt die Meldezeile: <div class=\"nl-status\"></div>.",
                "Die Meldezeile (class=\"nl-status\") darf nur einmal vorkommen.",
            ),
            (self.privacy == 0 && self.values.privacy_url.is_some()).then(|| {
                "Es fehlt der Datenschutz-Link: <a href=\"{{privacy_url}}\">Datenschutzerklärung</a>."
                    .to_string()
            }),
            (self.checks > 1).then(|| {
                "Der Platz der Sicherheitsprüfung (class=\"nl-check\") darf nur einmal vorkommen."
                    .to_string()
            }),
        ];
        for text in found.into_iter().flatten() {
            self.problem(None, text);
        }
    }

    /// The parts of these nodes, and whether an empty placeholder left a gap: an element that only held that goes too.
    fn children(&mut self, nodes: &[Node], place: Place) -> (Vec<Part>, bool) {
        let mut out = Vec::new();
        let mut gap = false;
        let mut nodes = nodes.iter().peekable();
        while let Some(n) = nodes.next() {
            self.nodes += 1;
            if self.nodes > MAX_NODES {
                if self.nodes == MAX_NODES + 1 {
                    self.problem_at(
                        n.span().0,
                        "Das HTML hat zu viele Teile. Bitte vereinfachen Sie es.",
                    );
                }
                break;
            }
            match n {
                Node::Text { text, start, .. } => {
                    // A comment splits a text; in the page its parts stand side by side again.
                    let mut text = text.clone();
                    while let Some(Node::Text { text: more, .. }) =
                        nodes.next_if(|n| matches!(n, Node::Text { .. }))
                    {
                        text.push_str(more);
                    }
                    let (t, empty) = self.fill(&text, *start);
                    gap |= empty;
                    let t = html_read::collapse(&t);
                    if !t.is_empty() {
                        out.push(Part::Text(t));
                    }
                }
                Node::Element { .. } => {
                    let (parts, empty) = self.element(n, place);
                    gap |= empty;
                    out.extend(parts);
                }
            }
        }
        (out, gap)
    }

    /// Replaces the placeholders of a text; also whether one of them had nothing to show.
    fn fill(&mut self, text: &str, start: usize) -> (String, bool) {
        let mut out = String::new();
        let mut empty = false;
        let mut rest = text;
        while let Some(i) = rest.find("{{") {
            out.push_str(&rest[..i]);
            let after = &rest[i + 2..];
            let Some(end) = after.find("}}") else {
                self.problem_at(
                    start,
                    "Ein Platzhalter ist nicht geschlossen: Es fehlt „}}“.",
                );
                return (out, empty);
            };
            let name = after[..end].trim();
            let value = match name {
                "heading" => &self.values.heading,
                "button_label" => &self.values.button_label,
                "consent_text" => &self.values.consent_text,
                "privacy_url" => {
                    self.problem_at(
                        start,
                        "{{privacy_url}} gehört in einen Link: <a href=\"{{privacy_url}}\">.",
                    );
                    ""
                }
                other => {
                    let known: Vec<String> = PLACEHOLDERS
                        .iter()
                        .map(|p| format!("{{{{{p}}}}}"))
                        .collect();
                    self.problem_at(
                        start,
                        format!(
                            "Den Platzhalter {{{{{}}}}} gibt es nicht. Es gibt {}.",
                            short(other),
                            known.join(", ")
                        ),
                    );
                    ""
                }
            };
            empty |= value.trim().is_empty();
            out.push_str(value);
            rest = &after[end + 2..];
        }
        out.push_str(rest);
        (out, empty)
    }

    fn element(&mut self, n: &Node, place: Place) -> (Vec<Part>, bool) {
        let start = n.span().0;
        let inner = Place {
            depth: place.depth + 1,
            in_label: false,
            in_control: place.in_control,
            sized: place.sized,
        };
        if place.depth >= MAX_DEPTH {
            self.problem_at(
                start,
                "Das HTML ist zu tief verschachtelt. Bitte vereinfachen Sie es.",
            );
            return (Vec::new(), false);
        }
        let Some(name) = ELEMENTS.iter().copied().find(|e| *e == n.name()) else {
            self.problem_at(start, refused(n.name()));
            if DROPPED.contains(&n.name()) {
                return (Vec::new(), false);
            }
            return self.children(n.children(), inner);
        };
        let (attributes, style, mut gap) = self.attributes(n, name);
        let mut part = Part::Element {
            name,
            attributes,
            style,
            children: Vec::new(),
        };
        if part.has_class("nl-submit") && name != "button" {
            self.problem_at(
                start,
                "Die Klasse „nl-submit“ gehört an den Knopf (<button>).",
            );
        }
        for (class, what, fits) in [
            (
                "nl-check",
                "Der Platz der Sicherheitsprüfung (class=\"nl-check\") ist ein eigenes leeres <div>.",
                name == "div",
            ),
            (
                "nl-status",
                "Die Meldezeile (class=\"nl-status\") ist ein eigenes leeres Element, zum Beispiel <div>.",
                !matches!(name, "input" | "br" | "hr" | "a" | "button" | "label"),
            ),
        ] {
            // In a label its text would become part of the consent.
            if part.has_class(class) && (!fits || place.in_control) {
                self.problem_at(start, what);
                return (Vec::new(), false);
            }
        }
        match name {
            "input" => return (self.input(n, part, place).into_iter().collect(), false),
            "br" | "hr" => return (vec![part], false),
            _ => {}
        }
        if part.has_class("nl-check") {
            // Where the bot check goes; the system fills it (`with_check`).
            if n.children()
                .iter()
                .any(|c| matches!(c, Node::Element { .. }) || !blank(c))
            {
                self.problem_at(
                    start,
                    "Der Platz der Sicherheitsprüfung (class=\"nl-check\") muss leer sein.",
                );
            }
            self.checks += 1;
            return (
                vec![Part::element("div", &[("class", "nl-check")], vec![])],
                false,
            );
        }
        if part.has_class("nl-status") {
            return (vec![self.message_line(n, part)], false);
        }
        let sized = matches!(name, "small" | "h2" | "h3" | "h4" | "h5" | "h6");
        if sized && place.sized {
            self.problem_at(
                start,
                format!("<{name}> darf nicht in einer Überschrift oder in <small> stehen."),
            );
        }
        let control = matches!(name, "a" | "button" | "label");
        if control && place.in_control {
            self.problem_at(
                start,
                format!("<{name}> darf nicht in einem anderen Bedienelement stehen."),
            );
            return self.children(n.children(), inner);
        }
        match name {
            "a" => {
                if part.attribute("href").is_none() {
                    if !gap {
                        self.problem_at(
                            start,
                            "Ein Link (<a>) braucht eine Adresse: href=\"https://…\".",
                        );
                    }
                    return (Vec::new(), gap);
                }
                if part.attribute("href").is_some_and(|h| h.starts_with('#')) {
                    if let Part::Element { attributes, .. } = &mut part {
                        attributes.retain(|(k, _)| k != "target");
                    }
                } else {
                    part.set("target", "_blank");
                    part.set("rel", "noopener");
                }
            }
            "button" => {
                self.buttons += 1;
                part.set("type", "submit");
                if !part.has_class("nl-submit") {
                    let class = part.attribute("class").unwrap_or_default();
                    let class = format!("{class} nl-submit").trim().to_string();
                    part.set("class", &class);
                }
            }
            _ => {}
        }
        let (consents, named) = (self.consents, self.consent_named);
        let (children, empty) = self.children(
            n.children(),
            Place {
                in_label: name == "label",
                in_control: place.in_control || control,
                sized: place.sized || sized,
                ..inner
            },
        );
        gap |= empty;
        let shown: String = children.iter().map(Part::text).collect();
        if name == "label" && self.consents > consents {
            self.consent_named = named || mentions(n, "consent_text");
            if arranged(&part) || children.iter().any(arranged) {
                self.problem_at(
                    start,
                    "Am <label> der Einwilligung und darin stehen bitte kein style und kein dir. Das Aussehen legen Sie \
                     mit einer Klasse im CSS Ihrer Website fest.",
                );
            }
            for c in &children {
                self.consent_inside(c, start);
            }
            part = part.styled(CONSENT_STYLE);
            if !box_beside_sentence(n) {
                self.problem_at(
                    start,
                    "Im <label> der Einwilligung stehen das Kästchen und {{consent_text}} direkt nebeneinander, vor allem \
                     anderen Text.",
                );
            }
            if shown.trim().chars().count() > MAX_CONSENT {
                self.problem_at(
                    start,
                    format!(
                        "Der Text der Einwilligung ist zu lang (höchstens {MAX_CONSENT} Zeichen)."
                    ),
                );
            }
        }
        if name != "label" && self.consents > consents {
            self.consent_around(&part, start);
            if name == "legend" {
                self.problem_at(
                    start,
                    "Die Einwilligung steht bitte nicht in der <legend>, sondern darunter.",
                );
            }
            if matches!(name, "h2" | "h3" | "h4" | "h5" | "h6") {
                self.problem_at(
                    start,
                    "Die Einwilligung steht bitte nicht in einer Überschrift.",
                );
            }
            // It would grow with its widest content, and the consent with it.
            if name == "fieldset" {
                part = part.styled(&[("min-width", "0")]);
            }
        }
        if name == "button" && shown.trim().is_empty() {
            self.problem_at(start, "Der Knopf braucht eine Beschriftung.");
        }
        let nothing = children
            .iter()
            .all(|c| matches!(c, Part::Text(t) if t.trim().is_empty()));
        if gap && nothing {
            return (Vec::new(), true);
        }
        if let Part::Element { children: c, .. } = &mut part {
            *c = children;
        }
        if name == "label" && self.consents > consents {
            part = Part::element("span", &[], vec![part]).styled(CONSENT_LINE);
        }
        (vec![part], false)
    }

    fn input(&mut self, n: &Node, mut part: Part, place: Place) -> Option<Part> {
        let start = n.span().0;
        let kind = n
            .attribute("type")
            .unwrap_or("text")
            .trim()
            .to_ascii_lowercase();
        match (
            n.attribute("name").unwrap_or_default().trim(),
            kind.as_str(),
        ) {
            ("email", "email" | "text") => {
                self.emails += 1;
                part.set("type", "email");
                part.set("name", "email");
                part.set("required", "");
                part.set("autocomplete", "email");
                if part.attribute("aria-label").is_none() && !place.in_control {
                    part.set("aria-label", "E-Mail-Adresse");
                }
                Some(part)
            }
            ("consent", "checkbox") => {
                self.consents += 1;
                if !place.in_label {
                    self.problem_at(
                        start,
                        "Das Kästchen der Einwilligung muss direkt in einem <label> stehen, das auch {{consent_text}} enthält.",
                    );
                }
                part.set("type", "checkbox");
                part.set("name", "consent");
                part.set("required", "");
                Some(part)
            }
            ("website" | "check", _) | (_, "hidden") => {
                self.problem_at(
                    start,
                    "Versteckte Felder und die Spamfalle setzt das System selbst. Bitte löschen Sie dieses Feld.",
                );
                None
            }
            (_, "submit" | "button" | "image") => {
                self.problem_at(start, "Der Knopf ist ein <button>, kein <input>.");
                None
            }
            _ => {
                self.problem_at(
                    start,
                    "Es gibt nur zwei Felder: name=\"email\" (type=\"email\") und name=\"consent\" (type=\"checkbox\").",
                );
                None
            }
        }
    }

    fn consent_around(&mut self, p: &Part, start: usize) {
        let Part::Element { name, style, .. } = p else {
            return;
        };
        // What these take without any style, generously.
        let own = match *name {
            "ul" | "ol" => 40.0,
            "fieldset" => 48.0,
            _ => 0.0,
        };
        let taken = room(style);
        self.consent_room += own + taken.unwrap_or(0.0);
        if taken.is_none() || p.attribute("dir").is_some() || self.consent_room > MAX_CONSENT_ROOM {
            self.problem_at(
                start,
                format!(
                    "Um die Einwilligung herum sind mit style nur Rahmen, Abstände (links und rechts zusammen höchstens \
                     {MAX_CONSENT_ROOM}px), text-align und max-width ab {MIN_CONSENT_WIDTH}px erlaubt, und kein dir. Alles \
                     andere legen Sie bitte mit einer Klasse im CSS Ihrer Website fest."
                ),
            );
        }
    }

    fn consent_inside(&mut self, p: &Part, start: usize) {
        if let Part::Element { name, children, .. } = p {
            // Everything else has borders, spacing or a size of its own that could take the room of the sentence.
            if !CONSENT_TEXT.contains(name) && p.attribute("name") != Some("consent") {
                self.problem_at(
                    start,
                    "Im <label> der Einwilligung stehen bitte nur das Kästchen und Text (<span>, <strong>, <b>, <em>, \
                     <i>, <u>, <small>, <br>).",
                );
            }
            let empty = p.text().trim().is_empty();
            // Many of them would push the sentence aside or far away from its box.
            if *name == "br" {
                self.consent_breaks += 1;
            } else if empty && *name != "input" {
                self.consent_empty += 1;
            }
            if (*name == "br" && self.consent_breaks == MAX_CONSENT_BREAKS + 1)
                || (*name != "br" && empty && self.consent_empty == 2)
            {
                self.problem_at(
                    start,
                    format!(
                        "Im <label> der Einwilligung stehen höchstens ein leeres Element und {MAX_CONSENT_BREAKS} <br>."
                    ),
                );
            }
            for c in children {
                self.consent_inside(c, start);
            }
        }
    }

    /// The one place for messages. The script fills it, so it starts empty.
    fn message_line(&mut self, n: &Node, mut part: Part) -> Part {
        if n.children().iter().any(|c| !blank(c)) {
            self.problem_at(
                n.span().0,
                "Die Meldezeile (class=\"nl-status\") muss leer sein; das System füllt sie.",
            );
        }
        self.lines += 1;
        part.set("role", "status");
        if let Part::Element { style, .. } = &part
            && !style.iter().any(|(k, _)| k == "min-height")
        {
            part = part.styled(LINE_STYLE);
        }
        part
    }

    /// The allowed attributes and style of an element, and whether its privacy link has no address.
    #[allow(clippy::type_complexity)]
    fn attributes(
        &mut self,
        n: &Node,
        name: &'static str,
    ) -> (Vec<(String, String)>, Vec<(String, String)>, bool) {
        let start = n.span().0;
        let Node::Element { attributes, .. } = n else {
            return (Vec::new(), Vec::new(), false);
        };
        let (mut out, mut style, mut gap) = (Vec::new(), Vec::new(), false);
        for (i, (key, value)) in attributes.iter().enumerate() {
            // A browser takes the first, the script would end with the last.
            if attributes[..i].iter().any(|(k, _)| k == key) {
                self.problem_at(
                    start,
                    format!("„{}“ steht zweimal an <{name}>.", short(key)),
                );
                continue;
            }
            let kept = match key.as_str() {
                "class" => match class(value) {
                    Ok(c) => Some(c),
                    Err(e) => {
                        self.problem_at(start, e);
                        None
                    }
                },
                "style" => {
                    for r in declarations(value) {
                        match r {
                            Ok(d) => style.push(d),
                            Err(e) => self.problem_at(start, e),
                        }
                    }
                    None
                }
                "title" | "aria-label" => Some(self.fill(value, start).0),
                "placeholder" if name == "input" => Some(self.fill(value, start).0),
                "lang"
                    if value.len() <= 20
                        && value.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') =>
                {
                    Some(value.clone())
                }
                "dir" if matches!(value.as_str(), "ltr" | "rtl" | "auto") => Some(value.clone()),
                "aria-live" if matches!(value.as_str(), "polite" | "assertive" | "off") => {
                    Some(value.clone())
                }
                "role" if matches!(value.as_str(), "status" | "group") => Some(value.clone()),
                "href" if name == "a" => match self.address(value, start) {
                    Some(a) if a.is_empty() => {
                        gap = true;
                        None
                    }
                    other => other,
                },
                // The system sets these itself; written out they change nothing.
                "target" | "rel" if name == "a" => None,
                "type" if name == "button" => {
                    if !value.trim().eq_ignore_ascii_case("submit") {
                        self.problem_at(
                            start,
                            "Der Knopf schickt das Formular ab: type=\"submit\" oder ohne type.",
                        );
                    }
                    None
                }
                "type" | "name" | "required" | "autocomplete" if name == "input" => None,
                _ => {
                    self.problem_at(start, refused_attribute(name, key));
                    None
                }
            };
            if let Some(v) = kept {
                out.push((key.clone(), v));
            }
        }
        (out, style, gap)
    }

    /// A link target: the privacy address, a whole https address or an anchor. Empty: no privacy address entered.
    fn address(&mut self, value: &str, start: usize) -> Option<String> {
        let v = value.trim();
        if v.strip_prefix("{{")
            .and_then(|r| r.strip_suffix("}}"))
            .is_some_and(|p| p.trim() == "privacy_url")
        {
            self.privacy += 1;
            return Some(self.values.privacy_url.clone().unwrap_or_default());
        }
        let own_login =
            url::Url::parse(v).is_ok_and(|u| !u.username().is_empty() || u.password().is_some());
        if crate::ways::privacy_address(v) && !own_login {
            return Some(v.to_string());
        }
        self.problem_at(
            start,
            format!(
                "Die Adresse „{}“ ist nicht erlaubt. Links beginnen mit https:// oder #, oder sie sind {{{{privacy_url}}}}.",
                short(v)
            ),
        );
        None
    }
}

const MAX_CONSENT_BREAKS: usize = 5;
/// Elements for text in the label of the consent; HTML allows no boxes there anyway.
const CONSENT_TEXT: &[&str] = &["span", "strong", "b", "em", "i", "u", "small", "br"];
/// `max-width` (px) around the consent; the spacing goes off it.
const MIN_CONSENT_WIDTH: f64 = 320.0;

/// The width (px) this border has on one side, or the widths together; `None` when it is written in a way not known here.
fn border(value: &str) -> Option<f64> {
    if matches!(value, "none" | "0") {
        return Some(0.0);
    }
    let mut rest = value.to_string();
    while let Some(open) = rest.find('(') {
        let name = rest[..open].rfind(' ').map_or(0, |i| i + 1);
        if !matches!(&rest[name..open], "rgb" | "rgba" | "hsl" | "hsla") {
            return None;
        }
        let close = open + rest[open..].find(')')?;
        rest.replace_range(name..=close, " ");
    }
    let mut widths = Vec::new();
    for word in rest.split_ascii_whitespace() {
        if word.starts_with(|c: char| c.is_ascii_digit() || c == '.') {
            widths.push(px(word)?);
        } else if matches!(word, "thin" | "medium" | "thick") {
            widths.push(5.0);
        } else if matches!(word, "inherit" | "initial" | "unset" | "revert")
            || (!word.starts_with('#') && !word.bytes().all(|b| b.is_ascii_alphabetic()))
        {
            // What stands somewhere else is not known here.
            return None;
        }
    }
    // `solid` alone has the usual width.
    Some(if widths.is_empty() {
        5.0
    } else {
        widths.iter().sum()
    })
}

/// A length in px, generously rounded up; `None` for everything else.
fn px(word: &str) -> Option<f64> {
    let end = word
        .find(|c: char| !(c.is_ascii_digit() || c == '.'))
        .unwrap_or(word.len());
    let n: f64 = word[..end].parse().ok()?;
    match &word[end..] {
        "" if n == 0.0 => Some(0.0),
        "px" => Some(n),
        "pt" => Some(n * 1.34),
        // As large as in the largest heading.
        "em" | "rem" => Some(n * 24.0),
        _ => None,
    }
}

/// What this style around the consent takes on the left and the right together, in px; `None` when it has something that is
/// not allowed there. Only what a plain block needs: it is as wide as the form lets it be, whatever stands in it.
fn room(style: &[(String, String)]) -> Option<f64> {
    let mut sum = 0.0;
    for (property, value) in style {
        let value = value.to_ascii_lowercase();
        match property.as_str() {
            "text-align" | "border-color" => {}
            "max-width" => {
                if !value.ends_with("px") || px(&value)? < MIN_CONSENT_WIDTH {
                    return None;
                }
            }
            "border" | "border-style" | "border-width" => sum += 2.0 * border(&value)?,
            "border-left" | "border-right" => sum += border(&value)?,
            // Up and down takes nothing from the sentence, but it must be known all the same.
            "border-top" | "border-bottom" => {
                border(&value)?;
            }
            p if p.starts_with("margin") || p.starts_with("padding") => {
                // No `auto`: where the website makes the form flexible, the element would take its width from its content.
                let n: Vec<f64> = value
                    .split_ascii_whitespace()
                    .map(px)
                    .collect::<Option<_>>()?;
                sum += match (p.split_once('-').map(|(_, side)| side), &n[..]) {
                    (Some("top" | "bottom" | "block"), _) => 0.0,
                    (Some("left" | "right"), [one]) => *one,
                    (Some("inline"), [left, right]) | (None, [_, right, _, left]) => left + right,
                    (Some("inline") | None, [one]) => 2.0 * one,
                    (None, [_, side] | [_, side, _]) => 2.0 * side,
                    _ => return None,
                };
            }
            _ => return None,
        }
    }
    Some(sum)
}

fn blank(n: &Node) -> bool {
    matches!(n, Node::Text { text, .. } if text.trim().is_empty())
}

/// Whether the text in this element carries the placeholder.
fn mentions(n: &Node, placeholder: &str) -> bool {
    match n {
        Node::Text { text, .. } => text.split("{{").skip(1).any(|p| {
            p.split("}}")
                .next()
                .is_some_and(|name| name.trim() == placeholder)
        }),
        Node::Element { children, .. } => children.iter().any(|c| mentions(c, placeholder)),
    }
}

/// Whether the box and the sentence are neighbours in this label and come before any other text: words, or signs nobody
/// sees, could push one away from the other. Only what a browser collapses is no text.
fn box_beside_sentence(label: &Node) -> bool {
    fn walk<'a>(n: &'a Node, out: &mut Vec<&'a str>) {
        const COLLAPSED: [char; 5] = [' ', '\t', '\n', '\r', '\x0c'];
        match n {
            Node::Text { text, .. } => {
                let mut rest = text.trim_matches(COLLAPSED);
                while let Some(i) = rest.find("{{") {
                    if i > 0 {
                        out.push("");
                    }
                    let Some((name, after)) = rest[i + 2..].split_once("}}") else {
                        break;
                    };
                    out.push(name.trim());
                    rest = after.trim_start_matches(COLLAPSED);
                }
                if !rest.is_empty() {
                    out.push("");
                }
            }
            n if n.name() == "input" => out.push("box"),
            Node::Element { children, .. } => children.iter().for_each(|c| walk(c, out)),
        }
    }
    let mut found = Vec::new();
    walk(label, &mut found);
    matches!(
        found[..],
        ["box", "consent_text", ..] | ["consent_text", "box", ..]
    )
}

/// Whether a style or `dir` arranges this element or something in it.
fn arranged(p: &Part) -> bool {
    match p {
        Part::Text(_) => false,
        Part::Element {
            style, children, ..
        } => p.attribute("dir").is_some() || !style.is_empty() || children.iter().any(arranged),
    }
}

/// A piece of the input for a message.
fn short(s: &str) -> String {
    let mut out: String = s.chars().filter(|c| !c.is_control()).take(40).collect();
    if s.chars().count() > 40 {
        out.push('…');
    }
    out
}

fn refused(name: &str) -> String {
    match name {
        "script" | "noscript" => "Skripte sind nicht erlaubt.".into(),
        "style" | "link" => {
            "<style> und <link> sind nicht erlaubt. Gestalten Sie die Klassen im CSS Ihrer Website.".into()
        }
        "iframe" | "frame" | "frameset" | "object" | "embed" | "applet" | "portal" => {
            format!("Eingebettete Seiten (<{name}>) sind nicht erlaubt.")
        }
        "form" => "<form> setzt das System selbst. Bitte nur den Inhalt des Formulars eintragen.".into(),
        "img" | "picture" | "svg" | "video" | "audio" | "canvas" => {
            format!("Bilder und Medien (<{name}>) sind im Formular nicht erlaubt.")
        }
        "textarea" | "select" | "option" => {
            "Es gibt nur zwei Felder: name=\"email\" (type=\"email\") und name=\"consent\" (type=\"checkbox\").".into()
        }
        _ => format!("<{}> ist nicht erlaubt.", short(name)),
    }
}

fn refused_attribute(element: &str, key: &str) -> String {
    let k = short(key);
    if key.starts_with("on") {
        return format!("Ereignisse wie „{k}“ sind nicht erlaubt.");
    }
    match key {
        "action" | "formaction" | "formmethod" | "formtarget" | "formenctype" | "form"
        | "method" => {
            format!("Das Ziel des Formulars setzt das System selbst („{k}“ ist nicht erlaubt).")
        }
        "id" | "for" => format!(
            "„{k}“ ist nicht erlaubt: Ein Formular kann mehrmals auf einer Seite stehen. Bitte nehmen Sie eine Klasse."
        ),
        _ if key.starts_with("data-") => {
            format!(
                "„{k}“ ist nicht erlaubt. Angaben zur Sicherheitsprüfung setzt das System selbst."
            )
        }
        _ => format!("„{k}“ ist bei <{element}> nicht erlaubt."),
    }
}

/// Class names; those the system uses for itself are taken.
fn class(value: &str) -> Result<String, String> {
    let names: Vec<&str> = value.split_whitespace().collect();
    if let Some(taken) = names.iter().find(|n| {
        ["nl-form", "nl-turnstile"]
            .iter()
            .any(|t| n.eq_ignore_ascii_case(t))
    }) {
        return Err(format!("Die Klasse „{taken}“ setzt das System selbst."));
    }
    let plain = |n: &&str| {
        n.len() <= 100
            && n.chars()
                .all(|c| c.is_alphanumeric() || "-_:/.%[]()#,&!@+*=".contains(c))
    };
    if names.len() > 40 || !names.iter().all(plain) {
        return Err(format!("Die Klasse „{}“ ist nicht erlaubt.", short(value)));
    }
    // Pages without a doctype find classes in any case: the names the script looks for exist in one spelling only.
    Ok(names
        .into_iter()
        .map(|n| {
            ["nl-check", "nl-status", "nl-submit"]
                .into_iter()
                .find(|own| n.eq_ignore_ascii_case(own))
                .unwrap_or(n)
        })
        .collect::<Vec<_>>()
        .join(" "))
}

/// Style properties people may use: colours, type, spacing, borders, width and arrangement. Nothing that lifts the
/// form out of its place or loads something. What still reaches over the edge is cut off there (`FORM_STYLE`).
const PROPERTIES: &[&str] = &[
    "color",
    "background",
    "background-color",
    "accent-color",
    "font-family",
    "font-size",
    "font-style",
    "font-weight",
    "line-height",
    "letter-spacing",
    "word-spacing",
    "text-align",
    "text-decoration",
    "text-transform",
    "overflow-wrap",
    "hyphens",
    "list-style-type",
    "margin",
    "margin-top",
    "margin-right",
    "margin-bottom",
    "margin-left",
    "margin-inline",
    "margin-block",
    "padding",
    "padding-top",
    "padding-right",
    "padding-bottom",
    "padding-left",
    "padding-inline",
    "padding-block",
    "border",
    "border-top",
    "border-right",
    "border-bottom",
    "border-left",
    "border-color",
    "border-style",
    "border-width",
    "border-radius",
    "width",
    "min-width",
    "max-width",
    "min-height",
    "box-sizing",
    "display",
    "flex",
    "flex-direction",
    "flex-wrap",
    "flex-flow",
    "flex-grow",
    "flex-shrink",
    "flex-basis",
    "gap",
    "row-gap",
    "column-gap",
    "align-items",
    "align-self",
    "align-content",
    "justify-content",
    "justify-items",
    "justify-self",
    "order",
    "vertical-align",
    "grid-template-columns",
    "grid-column",
];

const DISPLAY: &[&str] = &[
    "block",
    "inline",
    "inline-block",
    "flex",
    "inline-flex",
    "grid",
    "inline-grid",
    "list-item",
];

/// Largest number per unit: enough for every form, too little to push the page away.
const UNITS: &[(&str, f64)] = &[
    ("", 1000.0),
    ("px", 2000.0),
    ("em", 100.0),
    ("rem", 100.0),
    ("lh", 40.0),
    ("rlh", 40.0),
    ("ch", 200.0),
    ("ex", 200.0),
    ("pt", 1500.0),
    ("%", 100.0),
    ("vw", 100.0),
    ("vh", 100.0),
    ("dvh", 100.0),
    ("svh", 100.0),
    ("fr", 100.0),
    ("deg", 360.0),
];

fn declarations(style: &str) -> Vec<Result<(String, String), String>> {
    if style.contains(['\\', '{', '}', '<', '>', '@']) || style.contains("/*") {
        return vec![Err(
            "Diese Stil-Angabe enthält nicht erlaubte Zeichen.".into()
        )];
    }
    style
        .split(';')
        .map(str::trim)
        .filter(|d| !d.is_empty())
        .map(declaration)
        .collect()
}

fn declaration(d: &str) -> Result<(String, String), String> {
    let refused = |why: &str| {
        Err(format!(
            "Die Stil-Angabe „{}“ ist nicht erlaubt{why}. Bitte gestalten Sie das im CSS Ihrer Website.",
            short(d)
        ))
    };
    let Some((property, value)) = d.split_once(':') else {
        return refused("");
    };
    let property = property.trim().to_ascii_lowercase();
    let value = html_read::collapse(value.trim()).trim().to_string();
    if !PROPERTIES.contains(&property.as_str()) || value.is_empty() || value.len() > 200 {
        return refused("");
    }
    let lower = value.to_ascii_lowercase();
    if property == "display" && !DISPLAY.contains(&lower.as_str()) {
        return refused("");
    }
    let quotes = property == "font-family";
    if !lower.chars().all(|c| {
        c.is_alphanumeric() || " .,#%()/-_".contains(c) || (quotes && (c == '"' || c == '\''))
    }) {
        return refused("");
    }
    if quotes {
        // Names only, in closed quotes.
        let closed = ['"', '\'']
            .iter()
            .all(|q| lower.matches(*q).count() % 2 == 0);
        return if closed && !lower.contains('(') {
            Ok((property, value))
        } else {
            refused("")
        };
    }
    // Text one can see through is text one cannot read.
    if property == "color"
        && (lower.contains("transparent")
            || lower.contains('/')
            || lower.matches(',').count() > 2
            || (lower.starts_with('#') && matches!(lower.len(), 5 | 9)))
    {
        return refused(" (keine durchsichtige Schrift)");
    }
    // Functions: colours, and the two of a grid. No url(), calc() or var(): their result is not known here.
    let colour =
        property.contains("color") || property.starts_with("border") || property == "background";
    for (i, _) in lower.match_indices('(') {
        let name = lower[..i]
            .rsplit(|c: char| !(c.is_ascii_alphanumeric() || c == '-'))
            .next()
            .unwrap_or_default();
        let known = match name {
            "rgb" | "rgba" | "hsl" | "hsla" => colour,
            "repeat" | "minmax" => property == "grid-template-columns",
            _ => false,
        };
        if !known {
            return refused("");
        }
    }
    for token in lower
        .split([' ', ',', '(', ')', '/'])
        .filter(|t| !t.is_empty())
    {
        if token.starts_with('#') {
            continue;
        }
        let negative = token.starts_with('-');
        let number = token.trim_start_matches('-');
        if !number.starts_with(|c: char| c.is_ascii_digit() || c == '.') {
            if negative {
                return refused("");
            }
            continue;
        }
        if negative {
            return refused(" (keine negativen Werte)");
        }
        let end = number
            .find(|c: char| !(c.is_ascii_digit() || c == '.'))
            .unwrap_or(number.len());
        let unit = &number[end..];
        let Ok(n) = number[..end].parse::<f64>() else {
            return refused("");
        };
        let Some((_, max)) = UNITS.iter().find(|(u, _)| *u == unit) else {
            return refused("");
        };
        let fits = match property.as_str() {
            // Lines must not run into each other or into what follows.
            "line-height" => match unit {
                "" | "em" | "rem" => (0.8..=10.0).contains(&n),
                "%" => (80.0..=1000.0).contains(&n),
                "px" | "pt" => (8.0..=300.0).contains(&n),
                _ => false,
            },
            "font-size" => match unit {
                "px" | "pt" => (6.0..=200.0).contains(&n),
                "em" | "rem" => (0.4..=12.0).contains(&n),
                "%" => (40.0..=1000.0).contains(&n),
                "vw" => n <= 20.0,
                _ => false,
            },
            // Spacing, not a way to push something out of sight.
            p if p.starts_with("margin") || p.starts_with("padding") => match unit {
                "%" | "vw" => n <= 25.0,
                _ => n <= max / 10.0,
            },
            _ => n <= *max,
        };
        if !fits {
            return refused(" (der Wert ist zu groß oder zu klein)");
        }
    }
    Ok((property, value))
}

// ------------------------------------------------------------------------------------------- height for the placeholder

/// Widths the height is estimated for: the text column of a phone and of a computer.
const NARROW: f64 = 340.0;
const WIDE: f64 = 640.0;
const LINE: f64 = 24.0;
/// A character of ordinary text.
const LETTER: f64 = 7.6;
/// A field or a button with its padding, and the distance most websites keep between the parts of a form.
const CONTROL: f64 = 46.0;
const GAP: f64 = 16.0;
/// The distance browsers put around headings and paragraphs, a little less because some websites take it away.
const MARGIN: f64 = 24.0;
/// In `rem`: more room than any ordinary form needs. Boxes inside boxes could otherwise reserve kilometres.
const TALLEST: f64 = 80.0;

/// How tall the form will be, roughly, in `rem` on narrow and on wide screens: the website keeps that much room free
/// until the fields are there. The look comes from the website, so this can only be an estimate of an ordinary one.
pub fn height(parts: &[Part]) -> (f64, f64) {
    let rem = |width| ((stacked(parts, width) / 16.0 * 2.0).round() / 2.0).min(TALLEST);
    (rem(NARROW), rem(WIDE))
}

/// Parts below each other: texts run on in lines, everything else takes a row of its own.
fn stacked(parts: &[Part], width: f64) -> f64 {
    let mut rows = Vec::new();
    let mut text = 0.0;
    let flush = |text: &mut f64, rows: &mut Vec<f64>| {
        if *text > 0.0 {
            rows.push((*text / width).ceil() * LINE);
        }
        *text = 0.0;
    };
    for p in parts {
        match p {
            Part::Text(t) => text += t.trim().chars().count() as f64 * LETTER,
            Part::Element { name, children, .. } => match *name {
                "span" | "strong" | "b" | "em" | "i" | "u" | "small" if !has_control(children) => {
                    text += p.text().trim().chars().count() as f64 * LETTER;
                }
                // Next to its sentence, not above it.
                "input" if p.attribute("type") == Some("checkbox") => text += 24.0,
                "br" => flush(&mut text, &mut rows),
                _ => {
                    flush(&mut text, &mut rows);
                    let h = row(p, width);
                    if h > 0.0 {
                        rows.push(h);
                    }
                }
            },
        }
    }
    flush(&mut text, &mut rows);
    let gaps = rows.len().saturating_sub(1) as f64 * GAP;
    rows.iter().sum::<f64>() + gaps
}

fn has_control(parts: &[Part]) -> bool {
    parts.iter().any(|p| {
        matches!(p, Part::Element { name, children, .. }
            if matches!(*name, "input" | "button") || has_control(children))
    })
}

fn row(p: &Part, width: f64) -> f64 {
    let Part::Element {
        name,
        style,
        children,
        ..
    } = p
    else {
        return 0.0;
    };
    let is = |key: &str, wanted: &[&str]| {
        style
            .iter()
            .any(|(k, v)| k == key && wanted.iter().any(|w| v.starts_with(w)))
    };
    if is("display", &["none"]) || is("position", &["absolute"]) || p.has_class("nl-check") {
        return 0.0;
    }
    if p.has_class("nl-status") {
        return 3.0 * LINE + if *name == "p" { MARGIN } else { 0.0 };
    }
    let heading = |letter: f64, line: f64| {
        (p.text().chars().count() as f64 * letter / width).ceil() * line + MARGIN
    };
    match *name {
        "input" | "button" => CONTROL,
        "hr" => 1.0,
        "h2" => heading(12.0, 36.0),
        "h3" => heading(10.0, 30.0),
        "p" | "ul" | "ol" | "h4" | "h5" | "h6" if !children.is_empty() => {
            stacked(children, width) + MARGIN
        }
        _ => {
            let beside = is("display", &["flex", "inline-flex"])
                && !is("flex-direction", &["column"])
                && !(width <= NARROW && is("flex-wrap", &["wrap"]))
                || is("display", &["grid"]) && width > NARROW && is("grid-template-columns", &[""]);
            if beside {
                let n = children
                    .iter()
                    .filter(|c| !matches!(c, Part::Text(_)))
                    .count();
                let each = width / n.max(1) as f64;
                children
                    .iter()
                    .map(|c| stacked(std::slice::from_ref(c), each))
                    .fold(0.0, f64::max)
            } else {
                stacked(children, width)
            }
        }
    }
}

/// Puts the box of the bot check at its place (`class="nl-check"`), otherwise right before the button; `None` removes
/// an unused place.
pub fn with_check(parts: Vec<Part>, mut check: Option<Part>) -> Vec<Part> {
    fn place(parts: Vec<Part>, check: &mut Option<Part>) -> Vec<Part> {
        parts
            .into_iter()
            .filter_map(|p| match p {
                p if p.has_class("nl-check") => check.take(),
                Part::Element {
                    name,
                    attributes,
                    style,
                    children,
                } => Some(Part::Element {
                    name,
                    attributes,
                    style,
                    children: place(children, check),
                }),
                text => Some(text),
            })
            .collect()
    }
    fn before_button(parts: Vec<Part>, check: &mut Option<Part>) -> Vec<Part> {
        let mut out = Vec::new();
        for p in parts {
            match p {
                Part::Element { name: "button", .. } => {
                    out.extend(check.take());
                    out.push(p);
                }
                Part::Element {
                    name,
                    attributes,
                    style,
                    children,
                } => out.push(Part::Element {
                    name,
                    attributes,
                    style,
                    children: before_button(children, check),
                }),
                text => out.push(text),
            }
        }
        out
    }
    let parts = place(parts, &mut check);
    before_button(parts, &mut check)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The website keeps room for the form before it is there; what the browser really needs is measured in
    /// `e2e/form-snippet.mjs`.
    #[test]
    fn the_estimated_height_follows_the_fields_and_the_width() {
        let values = Values {
            heading: "Neues aus der Praxis".into(),
            button_label: "Eintragen".into(),
            consent_text: crate::ways::CONSENT_TEXT.into(),
            privacy_url: Some("https://www.example.test/datenschutz".into()),
        };
        let of = |html: &str| height(&check(html, &values).parts);
        let (narrow, wide) = of(DEFAULT);
        assert!(
            narrow > wide && (17.0..24.0).contains(&wide),
            "{narrow} {wide}"
        );
        // More fields need more room, fields beside each other only on narrow screens.
        let more = DEFAULT.replace(
            "<div class=\"nl-status",
            "<p>Kurz</p><div class=\"nl-status",
        );
        assert!(of(&more).0 > narrow && of(&more).1 > wide);
        let row = |style: &str| {
            of(&format!(
                "<div style=\"{style}\"><p>Eins</p><p>Zwei</p><p>Drei</p></div>"
            ))
        };
        let (narrow, wide) = row("display:flex;flex-wrap:wrap");
        assert!(narrow > 2.0 * wide, "{narrow} {wide}");
        assert_eq!(row("display:flex").0, row("display:flex").1);
        assert_eq!(height(&[]), (0.0, 0.0));
    }

    fn values() -> Values {
        Values {
            heading: "Neues aus der Praxis".into(),
            button_label: "Eintragen".into(),
            consent_text: "Ja, ich möchte den Newsletter erhalten.".into(),
            privacy_url: Some("https://www.example.test/datenschutz".into()),
        }
    }

    fn problems(html: &str) -> Vec<Problem> {
        check(html, &values()).problems
    }

    /// The problems of `extra` in an otherwise complete form.
    fn refused_for(extra: &str) -> Vec<String> {
        let c = check(&format!("{DEFAULT}{extra}"), &values());
        c.problems.into_iter().map(|p| p.text).collect()
    }

    #[test]
    fn the_default_is_complete_and_filled_in() {
        let c = check(DEFAULT, &values());
        assert_eq!(c.problems, []);
        let html = c.html();
        assert!(
            html.contains("<h3 class=\"nl-heading\">Neues aus der Praxis</h3>"),
            "{html}"
        );
        assert!(
            html.contains(
                "href=\"https://www.example.test/datenschutz\" target=\"_blank\" rel=\"noopener\""
            ),
            "{html}"
        );
        // The system completes what the fields need.
        assert!(html.contains("type=\"email\" name=\"email\" required=\"\" autocomplete=\"email\" aria-label=\"E-Mail-Adresse\""), "{html}");
        assert!(
            html.contains("type=\"submit\">Eintragen</button>"),
            "{html}"
        );
        assert!(
            html.contains("role=\"status\" style=\"min-height:4.5em;min-height:3lh\"></div>"),
            "{html}"
        );
    }

    #[test]
    fn empty_texts_leave_no_empty_element() {
        let v = Values {
            heading: String::new(),
            privacy_url: None,
            ..values()
        };
        let html = check(
            "<div class=\"top\"><h3>{{heading}}</h3></div>\
             <div class=\"nl-privacy\"><a href=\"{{privacy_url}}\">Datenschutz</a></div><p></p>",
            &v,
        )
        .html();
        assert_eq!(html, "<p></p>");
    }

    #[test]
    fn texts_of_the_form_are_never_markup() {
        let v = Values {
            heading: "<script>alert(1)</script>".into(),
            consent_text: "\"><img src=x onerror=alert(1)> {{heading}}".into(),
            ..values()
        };
        let c = check(DEFAULT, &v);
        assert_eq!(c.problems, []);
        let html = c.html();
        assert!(html.contains("&lt;script&gt;alert(1)"), "{html}");
        assert!(
            !html.contains("<img") && !html.contains("<script"),
            "{html}"
        );
        // A placeholder in a text stays text.
        assert!(html.contains("{{heading}}"), "{html}");
    }

    /// Structure of a real page: a class on a part of the sentence, a fixed second sentence, the check below the button.
    #[test]
    fn a_consent_with_its_own_markup_and_a_place_for_the_check_stays_as_written() {
        let html = "<input class=\"nl-email\" type=\"email\" name=\"email\" placeholder=\"Ihre E-Mail\" aria-label=\"E-Mail-Adresse\" required autocomplete=\"email\">\n\
            <label class=\"nl-consent\"><input type=\"checkbox\" name=\"consent\" required><span class=\"strong\">{{consent_text}}</span>Abmelden geht immer.</label>\n\
            <a href=\"{{privacy_url}}\">Datenschutz</a>\n\
            <button type=\"submit\" class=\"nl-submit\">Eintragen</button>\n\
            <div class=\"nl-check\"></div>\n\
            <p class=\"nl-status\" role=\"status\" aria-live=\"polite\" style=\"min-height:4.5em;min-height:3lh\"></p>";
        let c = check(html, &values());
        assert_eq!(c.problems, []);
        let shown = c.html();
        assert!(shown.contains("<span class=\"strong\">Ja, ich möchte den Newsletter erhalten.</span>Abmelden geht immer.</label>"), "{shown}");
        assert!(
            shown.contains("style=\"min-height:4.5em;min-height:3lh\"></p>"),
            "{shown}"
        );
        let check_box = || {
            Part::element(
                "div",
                &[("class", "nl-check"), ("data-sitekey", "k")],
                vec![],
            )
        };
        let with = |parts| {
            with_check(parts, Some(check_box()))
                .iter()
                .map(Part::html)
                .collect::<String>()
        };
        let at_its_place = with(c.parts);
        assert!(
            at_its_place.find("</button>") < at_its_place.find("data-sitekey"),
            "{at_its_place}"
        );
        // Without a place of its own it goes before the button, and without a check no box stays.
        let default = check(DEFAULT, &values()).parts;
        let before = with(default);
        assert!(
            before.find("data-sitekey") < before.find("<button"),
            "{before}"
        );
        let none = with_check(check(html, &values()).parts, None);
        assert!(!none.iter().any(|p| p.html().contains("nl-check")));
    }

    #[test]
    fn everything_that_could_run_load_or_leave_the_form_is_refused() {
        for (extra, word) in [
            ("<script>alert(1)</script>", "Skripte"),
            ("<SCRIPT SRC=//evil.example.test/x.js></SCRIPT>", "Skripte"),
            ("<scr<script>ipt>alert(1)</script>", "nicht erlaubt"),
            ("<style>*{display:none}</style>", "<style>"),
            (
                "<link rel=stylesheet href=//evil.example.test/x.css>",
                "<link>",
            ),
            (
                "<iframe src=\"https://evil.example.test\"></iframe>",
                "Eingebettete Seiten",
            ),
            ("<object data=\"x\"></object>", "Eingebettete Seiten"),
            ("<embed src=\"x\">", "Eingebettete Seiten"),
            (
                "<svg onload=alert(1)><a href=\"javascript:alert(1)\"></a></svg>",
                "<svg>",
            ),
            (
                "<math><mtext><img src=x onerror=alert(1)></mtext></math>",
                "<math>",
            ),
            ("<img src=\"https://evil.example.test/pixel.gif\">", "<img>"),
            (
                "<form action=\"https://evil.example.test\"></form>",
                "<form>",
            ),
            ("<base href=\"https://evil.example.test\">", "<base>"),
            ("<meta http-equiv=refresh content=0>", "<meta>"),
            ("<template><b>x</b></template>", "<template>"),
            ("<p onclick=\"alert(1)\">x</p>", "onclick"),
            ("<p ONMOUSEOVER=alert(1)>x</p>", "onmouseover"),
            ("<p/onclick=alert(1)>x</p>", "onclick"),
            ("<a href=\"javascript:alert(1)\">x</a>", "javascript:"),
            (
                "<a href=\" JaVaScRiPt&#58;alert(1)\">x</a>",
                "ist nicht erlaubt",
            ),
            (
                "<a href=\"java\tscript:alert(1)\">x</a>",
                "ist nicht erlaubt",
            ),
            ("<a href=\"data:text/html,x\">x</a>", "data:"),
            ("<a href=\"http://www.example.test\">x</a>", "http:"),
            ("<a href=\"//evil.example.test\">x</a>", "//evil"),
            (
                "<a href=\"https://u:p@evil.example.test\">x</a>",
                "ist nicht erlaubt",
            ),
            ("<a href=\"{{heading}}\">x</a>", "ist nicht erlaubt"),
            (
                "<button formaction=\"https://evil.example.test\">x</button>",
                "formaction",
            ),
            (
                "<input type=\"password\" name=\"password\">",
                "nur zwei Felder",
            ),
            (
                "<input type=\"hidden\" name=\"website\">",
                "Versteckte Felder",
            ),
            ("<input type=\"text\" name=\"action\">", "nur zwei Felder"),
            ("<p id=\"location\">x</p>", "„id“"),
            ("<p data-hx-get=\"/x\">x</p>", "data-hx-get"),
            ("<p hidden>x</p>", "hidden"),
            ("<p contenteditable>x</p>", "contenteditable"),
            ("<div class=\"nl-form\">x</div>", "nl-form"),
            ("<div class=\"nl-turnstile\"></div>", "nl-turnstile"),
            ("{{password}}", "{{password}}"),
            ("{{heading", "nicht geschlossen"),
        ] {
            let c = check(&format!("{DEFAULT}{extra}"), &values());
            let texts: Vec<&str> = c.problems.iter().map(|p| p.text.as_str()).collect();
            assert!(texts.iter().any(|t| t.contains(word)), "{extra}: {texts:?}");
            let html = c.html().to_lowercase();
            for never in [
                "<script",
                "<style",
                "<link",
                "<iframe",
                "<object",
                "<embed",
                "<svg",
                "<img",
                "<form",
                "<base",
                "<meta",
                "<template",
                " on",
                "javascript:",
                "data:",
                "//evil",
                "formaction",
                " id=",
                "data-",
                "password\"",
                "hidden",
                "contenteditable",
                "nl-form",
                "nl-turnstile",
            ] {
                assert!(!html.contains(never), "{extra}: {never} in {html}");
            }
        }
    }

    #[test]
    fn only_styles_from_the_list() {
        for ok in [
            "color:#0054a3",
            "background: rgb(0 84 163 / 50%)",
            "border:1px solid rgba(0,0,0,.2)",
            "font-family:\"Source Serif\", serif",
            "display:flex;gap:.5rem",
            "margin:0 auto",
            "width:100%",
            "grid-template-columns:repeat(2, minmax(0, 1fr))",
            "min-height:3lh",
            "line-height:1.4",
        ] {
            let c = check(&format!("{DEFAULT}<p style='{ok}'>x</p>"), &values());
            assert_eq!(c.problems, [], "{ok}");
        }
        for bad in [
            "position:fixed",
            "position:absolute;width:1px",
            "z-index:9",
            "transform:scale(9)",
            "inset:0",
            "top:0",
            "background:url(https://evil.example.test/x)",
            "background-image:url(x)",
            "margin:-10px",
            "margin:0 -1em",
            "margin:calc(0px - 100px)",
            "color:var(--x)",
            "width:9999px",
            "width:300%",
            "width:1e9px",
            "box-shadow:0 0 0 9999px red",
            "outline:9999px solid red",
            "opacity:0",
            "display:none",
            "display:contents",
            "height:0",
            "overflow:hidden",
            "float:left",
            "white-space:nowrap",
            "line-height:0",
            "font-size:900px",
            "font:12px/0 serif",
            "color:red!important",
            "color:\\72 ed",
            "color:red/**/",
            "content:'x'",
            "behavior:url(x)",
            "color",
            "clip-path:inset(50%)",
            "background:expression(alert(1))",
            "animation:x 1s",
            "font-family:'x",
            "color:red}*{color:blue",
        ] {
            let html = format!("{DEFAULT}<p style=\"{bad}\">x</p>");
            let c = check(&html, &values());
            assert!(
                c.problems.iter().any(|p| p.text.contains("Stil-Angabe")),
                "{bad}"
            );
            let shown = c.html();
            let p = &shown[shown.rfind("<p").unwrap()..];
            let first = bad.split(':').next().unwrap();
            if !bad.starts_with("position:absolute") {
                assert_eq!(p, "<p>x</p>", "{bad}");
            }
            assert!(!p.contains(&format!("{first}:")), "{bad}: {p}");
        }
    }

    #[test]
    fn the_message_names_the_line_and_what_is_missing() {
        let p = problems("<p>eins</p>\n\n<p onclick=x>drei</p>\n");
        assert_eq!(p[0].line, Some(3));
        let missing: Vec<&str> = p
            .iter()
            .filter(|p| p.line.is_none())
            .map(|p| p.text.as_str())
            .collect();
        for word in [
            "E-Mail-Feld",
            "Einwilligung",
            "Knopf",
            "Meldezeile",
            "Datenschutz-Link",
        ] {
            assert!(
                missing.iter().any(|t| t.contains(word)),
                "{word}: {missing:?}"
            );
        }
        // Without a privacy address no link is asked for.
        let v = Values {
            privacy_url: None,
            ..values()
        };
        assert!(
            !check("<p>x</p>", &v)
                .problems
                .iter()
                .any(|p| p.text.contains("Datenschutz"))
        );
    }

    #[test]
    fn the_consent_stands_with_its_sentence_in_one_label() {
        for wrong in [
            "<input type=\"checkbox\" name=\"consent\"> {{consent_text}}",
            "<label><span><input type=\"checkbox\" name=\"consent\"></span> {{consent_text}}</label>",
            "<label><input type=\"checkbox\" name=\"consent\"> Ja</label>",
        ] {
            let html = format!(
                "<input type=email name=email>{wrong}<a href=\"{{{{privacy_url}}}}\">D</a><button>ok</button><p class=nl-status></p>"
            );
            let p = problems(&html);
            assert!(
                p.iter().any(|p| p.text.contains("in einem <label>")),
                "{wrong}: {p:?}"
            );
        }
        let long = Values {
            consent_text: "x".repeat(1001),
            ..values()
        };
        assert!(
            check(DEFAULT, &long)
                .problems
                .iter()
                .any(|p| p.text.contains("zu lang"))
        );
        assert!(
            refused_for("<button>noch einer</button>")
                .iter()
                .any(|t| t.contains("nur einmal"))
        );
        assert!(
            refused_for("<div class=\"nl-status\">Hallo</div>")
                .iter()
                .any(|t| t.contains("leer"))
        );
    }

    #[test]
    fn size_and_depth_are_limited() {
        assert!(
            problems(&"x".repeat(MAX_LEN + 1))[0]
                .text
                .contains("zu lang")
        );
        assert!(
            problems(&"<b>".repeat(6000))
                .iter()
                .any(|p| p.text.contains("verschachtelt"))
        );
        assert!(
            problems(&"<br>".repeat(4000))
                .iter()
                .any(|p| p.text.contains("zu viele Teile"))
        );
        assert!(problems(&"<script></script>".repeat(1000)).len() <= MAX_PROBLEMS);
    }

    #[test]
    fn the_tree_for_the_script_holds_names_attributes_style_and_children() {
        let c = check(
            "<p class=\"a\" style=\"color:red\">x <b>y</b></p>",
            &values(),
        );
        assert_eq!(
            c.parts[0].json(),
            json!([
                "p",
                [["class", "a"]],
                [["color", "red"]],
                ["x ", ["b", [], [], ["y"]]]
            ])
        );
    }
}

/// Independent security review of card 656D40E8. Tests named `finding_…` describe what should hold and fail as long as
/// the finding is open; `…` were tried and refused already.
#[cfg(test)]
mod security_review {
    use super::*;

    fn values() -> Values {
        Values {
            heading: "Neues".into(),
            button_label: "Eintragen".into(),
            consent_text: "Ja, ich möchte den Newsletter erhalten.".into(),
            privacy_url: Some("https://www.example.test/datenschutz".into()),
        }
    }

    fn all<'a>(parts: &'a [Part], out: &mut Vec<&'a Part>) {
        for p in parts {
            out.push(p);
            if let Part::Element { children, .. } = p {
                all(children, out);
            }
        }
    }

    /// The place of the bot check is found by its class: a field with it would vanish after it was counted.
    #[test]
    fn names_the_script_looks_for_stay_with_their_element() {
        for field in ["email", "consent"] {
            let html = DEFAULT.replace(
                &format!("name=\"{field}\""),
                &format!("name=\"{field}\" class=\"nl-check\""),
            );
            // The e-mail field of the default has a class already: the first one counts.
            let html = html.replace("<input class=\"nl-email\"", "<input");
            let c = check(&html, &values());
            assert_ne!(c.problems, [], "{field}");
        }
    }

    /// A browser takes the first of two equal attributes, a script that sets both ends with the last.
    #[test]
    fn an_attribute_written_twice_counts_once() {
        let html = format!(
            "<p class=\"x\" class=\"nl-status\"></p><p class=\"y\" class=\"nl-check\">Text</p>{DEFAULT}"
        );
        let c = check(&html, &values());
        let mut l = Vec::new();
        all(&c.parts, &mut l);
        for p in l {
            if let Part::Element { attributes, .. } = p {
                let mut names: Vec<&str> = attributes.iter().map(|(k, _)| k.as_str()).collect();
                names.sort_unstable();
                let n = names.len();
                names.dedup();
                assert_eq!(
                    names.len(),
                    n,
                    "twice in {attributes:?}, problems {:?}",
                    c.problems
                );
            }
        }
    }

    /// The sentence in the privacy link would go with the link when no address is entered: refused, no link in a label.
    #[test]
    fn the_consent_keeps_its_sentence_without_a_privacy_link() {
        let v = Values {
            privacy_url: None,
            ..values()
        };
        let html = "<input type=email name=email><label><input type=checkbox name=consent>\
                    <a href=\"{{privacy_url}}\">{{consent_text}}</a></label><button>ok</button><p class=nl-status></p>";
        let c = check(html, &v);
        assert!(
            !c.problems.is_empty() || c.html().contains(&v.consent_text),
            "publishable without the sentence: {}",
            c.html()
        );
    }

    /// The script writes „Einen Moment …“ into the message line and then reads the label as the sentence of the proof.
    #[test]
    fn the_message_line_stays_out_of_the_consent() {
        let html = DEFAULT
            .replace("<div class=\"nl-status\"></div>", "")
            .replace(
                "{{consent_text}}",
                "{{consent_text}}<span class=\"nl-status\"></span>",
            );
        assert_ne!(check(&html, &values()).problems, []);
    }

    /// The sentence is stored as what the person read.
    #[test]
    fn no_style_hides_the_consent() {
        for style in [
            "color:transparent",
            "color:rgba(0,0,0,0)",
            "color:#fff;background:#fff",
            "color:#0000",
        ] {
            let html = DEFAULT.replace(
                "{{consent_text}}",
                &format!("<span style=\"{style}\">{{{{consent_text}}}}</span>"),
            );
            assert_ne!(check(&html, &values()).problems, [], "{style}");
        }
    }

    const LABEL: &str = "<label class=\"nl-consent\">\n  <input type=\"checkbox\" name=\"consent\">\n  {{consent_text}}\n</label>";

    fn with_label(new: &str) -> String {
        assert!(DEFAULT.contains(LABEL));
        DEFAULT.replace(LABEL, new)
    }

    #[test]
    fn nothing_around_the_consent_hides_it() {
        for (style, allowed) in [
            ("color:#fff", false),
            ("color:white;background:white", false),
            ("font-size:0vw", false),
            ("font-size:6px", false),
            ("letter-spacing:900px", false),
            ("min-width:2000px", false),
            ("width:900px", false),
            ("padding-left:25vw", false),
            ("padding-left:200px;border-left:60px solid", false),
            ("display:flex", false),
            ("display:grid;justify-items:end", false),
            ("display:inline-block", false),
            ("display:inline-flex;flex-direction:column", false),
            (
                "display:flex;flex-direction:column;flex-direction:row",
                false,
            ),
            (
                "max-width:420px;margin:16px 0;padding:24px;border:1px solid #ccc",
                true,
            ),
            ("display:flex;flex-direction:column;gap:12px", false),
        ] {
            let html = with_label(&format!("<div style=\"{style}\">{LABEL}</div>"));
            assert_eq!(
                check(&html, &values()).problems.is_empty(),
                allowed,
                "{style}"
            );
        }
        // Many small steps are one large one, also without any style.
        for (open, close) in [
            ("<div style=\"padding-left:60px\">", "</div>"),
            ("<ul>", "</ul>"),
        ] {
            let html = with_label(&format!("{}{LABEL}{}", open.repeat(8), close.repeat(8)));
            assert_ne!(check(&html, &values()).problems, [], "{open}");
        }
        let small = with_label(&LABEL.replace(
            "{{consent_text}}",
            &format!(
                "{}{{{{consent_text}}}}{}",
                "<small>".repeat(9),
                "</small>".repeat(9)
            ),
        ));
        assert_ne!(check(&small, &values()).problems, []);
        let once = with_label(&format!("<small>{LABEL}</small>"));
        assert_eq!(check(&once, &values()).problems, []);
    }

    /// Pushed over the edge of the form the sentence is cut off; another one could stand there instead.
    #[test]
    fn nothing_in_the_consent_pushes_the_sentence_aside() {
        for (label, spacer) in [
            ("display:flex", "flex:none;width:2000px"),
            ("display:flex", "flex:none;width:100%"),
            ("display:flex", "flex:0 0 2000px"),
            ("display:flex", "margin-right:2000px"),
            (
                "display:flex",
                "flex-grow:900;padding-left:10em;padding-right:10em",
            ),
            ("display:flex;gap:2000px", "font-weight:700"),
            (
                "display:grid;grid-template-columns:2000px 1fr",
                "font-weight:700",
            ),
            (
                "display:flex;gap:8px;align-items:flex-start",
                "flex:none;width:20px",
            ),
        ] {
            let html = with_label(&format!(
                "<label style=\"{label}\"><input type=checkbox name=consent><span style=\"{spacer}\"></span>\
                 <span>{{{{consent_text}}}}</span></label>"
            ));
            assert_ne!(check(&html, &values()).problems, [], "{label} / {spacer}");
        }
        // Words before it could do the same, also ones nobody sees.
        for before in [
            "Ja, ich nehme am Gewinnspiel teil.",
            "\u{2800}",
            "\u{3000}\u{2800}",
        ] {
            let html = with_label(&format!(
                "<label class=row><input type=checkbox name=consent><span>{before}</span>\
                 <span>{{{{consent_text}}}}</span></label>"
            ));
            assert_ne!(check(&html, &values()).problems, [], "{before}");
        }
        let after = LABEL.replace(
            "{{consent_text}}",
            "<b>{{ consent_text }}</b> Abmelden geht immer.",
        );
        assert_eq!(check(&with_label(&after), &values()).problems, []);
        let gaps = with_label(&format!(
            "<label class=row><input type=checkbox name=consent>{}<span>{{{{consent_text}}}}</span></label>",
            "<span></span>".repeat(30)
        ));
        assert_ne!(check(&gaps, &values()).problems, []);
    }

    const OTHER: &str = "Ja, ich nehme am Gewinnspiel teil.";

    /// The sentence comes first in the source, but not on the screen.
    fn out_of_order() -> Vec<(&'static str, String)> {
        let long = format!("{OTHER}{}", "\u{2800}".repeat(300));
        let before = format!("{}{OTHER}", "\u{2800}".repeat(300));
        let input = "<input type=checkbox name=consent>";
        vec![
            (
                "reverse",
                format!(
                    "<label style=\"display:flex;flex-direction:row-reverse;justify-content:flex-end\"><span>{{{{consent_text}}}}</span><span>{long}</span>{input}</label>"
                ),
            ),
            (
                "rtl",
                format!(
                    "<label dir=rtl style=\"display:flex;justify-content:flex-end\"><span>{{{{consent_text}}}}</span><span dir=ltr>{long}</span>{input}</label>"
                ),
            ),
            (
                "endpack",
                format!(
                    "<label style=\"display:flex;justify-content:flex-end\"><span>{{{{consent_text}}}}</span><span>{before}</span>{input}</label>"
                ),
            ),
            (
                "inlineblock",
                format!(
                    "<label style=\"display:inline-block;text-align:right\"><input type=checkbox name=consent style=\"display:block\">{{{{consent_text}}}}<span style=\"display:block;text-align:left\">{long}</span></label>"
                ),
            ),
        ]
    }

    #[test]
    fn the_sentence_stays_where_it_is_in_the_source() {
        for (name, label) in out_of_order() {
            assert_ne!(check(&with_label(&label), &values()).problems, [], "{name}");
        }
    }

    /// A box that is centred or set to the right in a column sticks out to the left when a neighbour makes it too wide.
    #[test]
    fn no_alignment_moves_the_sentence_out_of_the_form() {
        let long = "\u{2800}".repeat(300);
        let input = "<input type=checkbox name=consent>";
        let label = format!("<label>{input} {{{{consent_text}}}} <span>{long}</span></label>");
        for style in [
            "align-items:flex-end",
            "align-items:center",
            "align-content:flex-end",
        ] {
            let around =
                format!("<div style=\"display:flex;flex-direction:column;{style}\">{label}</div>");
            assert_ne!(
                check(&with_label(&around), &values()).problems,
                [],
                "{style}"
            );
            let outer = format!(
                "<div style=\"display:flex;flex-direction:column;{style}\"><div>{label}<p>{long}</p></div></div>"
            );
            assert_ne!(
                check(&with_label(&outer), &values()).problems,
                [],
                "{style}, one more level"
            );
        }
        let itself = label.replace("<label>", "<label style=\"align-self:flex-end\">");
        let column = format!("<div style=\"display:flex;flex-direction:column\">{itself}</div>");
        assert_ne!(
            check(&with_label(&column), &values()).problems,
            [],
            "align-self"
        );
        // The website may centre the form with its own classes: long words break instead of widening the label.
        assert!(
            check(DEFAULT, &values())
                .html()
                .contains("overflow-wrap:anywhere")
        );
    }

    /// What carries the sentence takes its width from the form, never from its content or from a neighbour.
    #[test]
    fn nothing_that_carries_the_sentence_gets_wider_than_the_form() {
        let label = "<label><input type=checkbox name=consent> {{consent_text}}</label>";
        let wide = "<p style=\"width:2000px\">x</p>";
        let styled = |style: &str| label.replace("<label>", &format!("<label style=\"{style}\">"));
        let span = |style: &str| {
            label.replace(
                "{{consent_text}}",
                &format!("<span style=\"{style}\">{{{{consent_text}}}}</span>"),
            )
        };
        for (name, html) in [
            (
                "content width around",
                format!("<div style=\"width:max-content;text-align:right\">{label}{wide}</div>"),
            ),
            ("content width", styled("display:block;width:max-content")),
            ("fit content", styled("display:block;width:fit-content")),
            (
                "wrapping column",
                format!(
                    "<div style=\"display:flex;flex-direction:column;flex-wrap:wrap\">{label}{wide}</div>"
                ),
            ),
            (
                "full width and margin",
                format!("<div style=\"width:100%;margin-left:240px\">{label}</div>"),
            ),
            (
                "content width inside",
                span("display:block;width:max-content"),
            ),
            ("basis inside", span("flex:0 0 max-content")),
            ("growing inside", span("flex:none")),
            ("inline block", styled("display:inline-block")),
            (
                "both sides",
                format!("<div style=\"margin-inline:120px;padding-inline:120px\">{label}</div>"),
            ),
            (
                "both sides, short",
                format!("<div style=\"padding:0 130px\">{label}</div>"),
            ),
            (
                "no width at all",
                format!("<div style=\"max-width:0\">{label}</div>"),
            ),
            (
                "one percent",
                format!("<div style=\"max-width:1%\">{label}</div>"),
            ),
            (
                "legend",
                format!("<fieldset><legend>{label}{wide}</legend></fieldset>"),
            ),
            (
                "em of a heading, in a list",
                format!("<h2 style=\"padding-right:10em\"><ol>{label}</ol></h2>"),
            ),
            (
                "full width",
                format!("<div style=\"width:100%\">{label}</div>"),
            ),
            (
                "fieldset in a line",
                format!("<fieldset style=\"display:inline\">{label}{wide}</fieldset>"),
            ),
        ] {
            assert_ne!(check(&with_label(&html), &values()).problems, [], "{name}");
        }
        // A fieldset is as wide as its widest content, unless told otherwise.
        let c = check(
            &with_label(&format!(
                "<fieldset class=\"box\"><div>{label}</div>{wide}</fieldset>"
            )),
            &values(),
        );
        assert_eq!(c.problems, []);
        assert!(
            c.html()
                .contains("<fieldset class=\"box\" style=\"min-width:0\">"),
            "{}",
            c.html()
        );
        // What people really write stays possible.
        for html in [
            format!("<div style=\"max-width:420px;margin:16px 0;padding:16px 24px;text-align:center\">{label}</div>"),
            "<label class=row><input type=checkbox name=consent><span class=text>{{consent_text}}</span></label>".to_string(),
        ] {
            assert_eq!(check(&with_label(&html), &values()).problems, [], "{html}");
        }
    }

    /// Elements have borders and spacing of their own, without any style.
    #[test]
    fn no_element_takes_the_room_of_the_sentence() {
        let label = "<label><input type=checkbox name=consent>{{consent_text}}</label>";
        let many = |html: &str, n: usize| html.repeat(n);
        let deep = |n: usize, inner: &str| {
            format!(
                "{}{inner}{}",
                "<fieldset>".repeat(n),
                "</fieldset>".repeat(n)
            )
        };
        let row = |before: &str| {
            format!(
                "<label class=row><input type=checkbox name=consent>{before}<span>{{{{consent_text}}}}</span></label>"
            )
        };
        let mut accepted = Vec::new();
        for (name, html) in [
            ("lines in a row", row(&many("<hr>", 385))),
            ("one line", row("<hr>")),
            ("boxes in a row", row(&many("<fieldset></fieldset>", 12))),
            (
                "the e-mail field in a row",
                row("<input type=email name=email>"),
            ),
            (
                "a row inside",
                format!(
                    "<label><input type=checkbox name=consent><span class=row>{}<span>{{{{consent_text}}}}</span></span></label>",
                    many("<hr>", 200)
                ),
            ),
            (
                "box around the text",
                format!(
                    "<label><input type=checkbox name=consent><fieldset>{}{{{{consent_text}}}}</fieldset></label>",
                    deep(16, "")
                ),
            ),
            ("list in the label", row("<ul><li></li></ul>")),
            (
                "boxes and spacing",
                deep(
                    6,
                    &format!("<div style=\"margin-left:200px\">{label}</div>"),
                ),
            ),
            ("boxes", deep(6, label)),
            (
                "borders by name",
                format!(
                    "{}{label}{}",
                    "<div style=\"border:thick solid;padding:0 5px\">".repeat(17),
                    "</div>".repeat(17)
                ),
            ),
            (
                "borders by style",
                format!(
                    "{}{label}{}",
                    "<div style=\"border-style:solid;padding:0 5px\">".repeat(17),
                    "</div>".repeat(17)
                ),
            ),
        ] {
            let mut form = with_label(&html);
            if html.contains("name=email") {
                // It may stand only once.
                form = form.replacen("name=\"email\"", "name=\"other\"", 1);
                let c = check(&form, &values());
                assert!(
                    c.problems.iter().any(|p| p.text.starts_with("Im <label>")),
                    "{:?}",
                    c.problems
                );
            }
            if check(&form, &values()).problems.is_empty() {
                accepted.push(name);
            }
        }
        assert_eq!(accepted, [""; 0]);
        for html in [
            deep(2, label),
            format!("<div style=\"border:1px solid;padding:16px 24px\">{label}</div>"),
            "<label><input type=checkbox name=consent> <span><strong>{{consent_text}}</strong><br><small>Jederzeit kündbar.</small></span></label>".to_string(),
        ] {
            assert_eq!(check(&with_label(&html), &values()).problems, [], "{html}");
        }
    }

    /// Whatever a border is written like, it takes room; and the sentence stands next to its box.
    #[test]
    fn the_sentence_stays_next_to_its_box_and_wide_enough() {
        let label = "<label><input type=checkbox name=consent>{{consent_text}}</label>";
        let around = |style: &str, n: usize| {
            format!(
                "{}{label}{}",
                format!("<div style=\"{style}\">").repeat(n),
                "</div>".repeat(n)
            )
        };
        let row = |between: &str| {
            format!(
                "<label class=row><input type=checkbox name=consent>{between}<span>{{{{consent_text}}}}</span></label>"
            )
        };
        let mut accepted = Vec::new();
        for html in [
            row(&"<span style=\"border:solid rgb(255 255 255)\"></span>".repeat(170)),
            row(&"<span></span>".repeat(20)),
            row(&"<b> </b>".repeat(20)),
            row("<span style=\"border:solid rgb(0 0 0 / 0) 190px\"></span>"),
            around("padding-left:10px;border-left:solid rgb(0 0 0)", 12),
            around("padding-left:10px;border-left:solid hsl(0 0% 100%)", 12),
            // A thick border with a large radius reaches into the box.
            around(
                "border:solid;border-width:0 80px;border-radius:0 0 2000px 2000px",
                1,
            ),
            around("border-radius:2000px", 1),
            around("border-left:inherit", 1),
            around("border:unset", 1),
            around("border-style:initial", 1),
            around("border-width:revert", 1),
            around("padding:0 30px 0 131px", 1),
            around("padding-inline:80px 81px", 1),
            around("border-left:+200px solid", 1),
            around("border-left:calc(100px + 100px) solid", 1),
            around("border-left:1e3px solid", 1),
            around("border-left:min(500px,900px) solid", 1),
            around("box-sizing:border-box;max-width:200px;padding:0 60px", 1),
            around("padding:0 100px", 1),
            format!(
                "<label><input type=checkbox name=consent>{}{{{{consent_text}}}}</label>",
                "<br>".repeat(30)
            ),
            format!("<h6>{label}</h6>"),
            format!("<h2><div>{label}</div></h2>"),
        ] {
            if check(&with_label(&html), &values()).problems.is_empty() {
                accepted.push(html);
            }
        }
        assert_eq!(accepted, [""; 0]);
        for html in [
            row("<span class=\"mark\"></span>"),
            around("border:1px solid rgb(0 0 0 / 20%);padding:16px 24px", 1),
            // Up and down takes nothing from the sentence.
            around("margin:100px 20px 100px 40px;padding:80px 20px", 1),
            around(
                "padding-block:90px;margin-bottom:90px;border-top:20px solid",
                1,
            ),
            around(
                "border:0;border-left:3px solid #0054a3;padding-left:12px",
                1,
            ),
            "<label><input type=checkbox name=consent><br>{{consent_text}}<br>Jederzeit.</label>"
                .to_string(),
        ] {
            assert_eq!(check(&with_label(&html), &values()).problems, [], "{html}");
        }
    }

    /// The label of the consent carries no style at all, and what is around it is a plain block.
    #[test]
    fn nothing_arranges_the_consent() {
        const LONG: &str = "<p style=\"width:2000px\">x</p>";
        let label = "<label><input type=checkbox name=consent>{{consent_text}}</label>";
        let mut accepted = Vec::new();
        for html in [
            format!("<div style=\"display:flex;flex-direction:column\"><div style=\"margin:0 auto\">{LONG}{label}</div></div>"),
            "<label style=\"max-width:8.4em\"><input type=checkbox name=consent>{{consent_text}}</label>".to_string(),
            "<label style=\"display:flex\"><input type=checkbox name=consent>{{consent_text}}</label>".to_string(),
            "<label><input type=checkbox name=consent style=\"margin-right:auto\">{{consent_text}}</label>".to_string(),
            "<label><input type=checkbox name=consent><span style=\"padding:1px\">{{consent_text}}</span></label>".to_string(),
            "<label dir=rtl><input type=checkbox name=consent>{{consent_text}}</label>".to_string(),
            "<label><input type=checkbox name=consent><b dir=rtl>{{consent_text}}</b></label>".to_string(),
            format!("<div dir=rtl>{label}</div>"),
            format!("<div style=\"max-width:300px\">{label}</div>"),
            format!("<div style=\"max-width:420px;margin:0 auto\">{label}</div>"),
            format!("<div style=\"max-width:20em\">{label}</div>"),
            format!("<label>{{{{consent_text}}}}{}<input type=checkbox name=consent></label>", "\u{2800}".repeat(900)),
            "<label>{{consent_text}} Mehr dazu. <input type=checkbox name=consent></label>".to_string(),
            "<label><input type=checkbox name=consent>&#x202e;{{consent_text}}</label>".to_string(),
        ] {
            if check(&with_label(&html), &values()).problems.is_empty() {
                accepted.push(html);
            }
        }
        assert_eq!(accepted, [""; 0]);
        for html in [
            format!("<div style=\"max-width:420px;margin:16px 0;padding:16px 24px;border:1px solid #ccc;text-align:center\">{label}</div>"),
            "<label class=\"nl-consent\">{{consent_text}} <input type=checkbox name=consent></label>".to_string(),
            "<label><input type=checkbox name=consent><span class=\"mark\"></span> <span>{{consent_text}}</span> <small>Mehr dazu.</small></label>".to_string(),
        ] {
            assert_eq!(check(&with_label(&html), &values()).problems, [], "{html}");
        }
    }

    /// Whatever stands before or after it: the sentence starts on a line of its own, in its own direction.
    #[test]
    fn the_consent_has_its_own_line() {
        for (before, after) in [
            (
                "<span style=\"display:inline-block;min-height:2000px\"></span>",
                "",
            ),
            ("<span>&#x202e;</span>", "<b>x</b>"),
            ("", ""),
        ] {
            let html = check(
                &with_label(&format!("<p>{before}{LABEL}{after}</p>")),
                &values(),
            )
            .html();
            assert!(html.contains("<span style=\"display:block\"><label class=\"nl-consent\" style=\"position:relative;z-index:1;overflow-wrap:anywhere;unicode-bidi:isolate\">"), "{html}");
            assert!(html.contains("</label></span>"), "{html}");
        }
    }

    /// Nothing in the form can be laid over the sentence: the system puts the consent on top.
    #[test]
    fn the_consent_lies_on_top() {
        let html = check(DEFAULT, &values()).html();
        assert!(
            html.contains("<label class=\"nl-consent\" style=\"position:relative;z-index:1;overflow-wrap:anywhere;unicode-bidi:isolate\">"),
            "{html}"
        );
    }

    /// What vanishes without a message leaves its neighbours side by side.
    #[test]
    fn an_element_that_vanishes_hides_no_foreign_placeholder() {
        let v = Values {
            heading: String::new(),
            ..values()
        };
        for between in ["<b>{{heading}}</b>", "<div class=\"nl-check\"></div>"] {
            let html = format!("{DEFAULT}<div>{{{between}{{1+1}}}}</div>");
            assert_ne!(check(&html, &v).problems, [], "{between}");
        }
    }

    /// A comment splits the braces into two texts, which stand side by side again in the page: a website whose own
    /// framework reads `{{…}}` gets an expression the check was meant to refuse.
    #[test]
    fn a_comment_hides_no_foreign_placeholder() {
        let c = check(&format!("{DEFAULT}<p>{{<!-- -->{{1+1}}}}</p>"), &values());
        assert!(!c.problems.is_empty(), "{}", c.html());
    }

    /// In a page without a doctype classes match in any case.
    #[test]
    fn reserved_classes_are_refused_in_any_case() {
        for class in ["NL-FORM", "Nl-Turnstile"] {
            let c = check(
                &format!("{DEFAULT}<div class=\"{class}\"></div>"),
                &values(),
            );
            assert_ne!(c.problems, [], "{class}");
        }
    }

    /// `mentions` walks what the depth limit cut off; a draft of the allowed length is enough (`form_template_save`).
    /// Runs in a child process: an overflow is an abort and ends the whole program.
    #[test]
    fn deep_nesting_in_the_consent_label_is_only_refused() {
        const CHILD: &str = "NEWSLETTER_REVIEW_DEEP_LABEL";
        if std::env::var_os(CHILD).is_some() {
            let html = format!(
                "<label><input type=checkbox name=consent>{}",
                "<b>".repeat(6600)
            );
            assert!(html.len() <= MAX_LEN);
            assert!(!check(&html, &values()).problems.is_empty());
            return;
        }
        let out = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "form_html::security_review::deep_nesting_in_the_consent_label_is_only_refused",
            ])
            .env(CHILD, "1")
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
    }

    fn assert_clean(parts: &[Part], from: &str) {
        let mut l = Vec::new();
        all(parts, &mut l);
        for p in l {
            let Part::Element {
                name,
                attributes,
                style,
                ..
            } = p
            else {
                continue;
            };
            assert!(ELEMENTS.contains(name), "{name}: {from}");
            for (k, v) in attributes {
                assert!(
                    [
                        "class",
                        "title",
                        "aria-label",
                        "placeholder",
                        "lang",
                        "dir",
                        "aria-live",
                        "role",
                        "href",
                        "target",
                        "rel",
                        "type",
                        "name",
                        "required",
                        "autocomplete"
                    ]
                    .contains(&k.as_str()),
                    "{k}: {from}"
                );
                if k == "href" {
                    assert!(
                        v.starts_with('#') || v.to_ascii_lowercase().starts_with("https://"),
                        "{v}: {from}"
                    );
                }
                if k == "name" {
                    assert!(v == "email" || v == "consent", "{v}: {from}");
                }
            }
            for (k, v) in style {
                assert!(
                    PROPERTIES.contains(&k.as_str())
                        || CONSENT_STYLE.contains(&(k.as_str(), v.as_str())),
                    "{k}: {from}"
                );
                assert!(
                    !v.contains([';', '\\', '{', '<', '!', '@']) && !v.contains("url"),
                    "{k}:{v}: {from}"
                );
            }
        }
    }

    /// More ways to smuggle something past the reader; whatever comes out is only what the lists allow.
    #[test]
    fn differences_between_browsers_and_the_reader_carry_nothing_out() {
        for extra in [
            "<svg><style><img src=x onerror=alert(1)></style></svg>",
            "<math><mi><mglyph><style><!--</style><img title=\"--&gt;&lt;img src=x onerror=alert(1)&gt;\">",
            "<svg></p><style><a id=\"</style><img src=1 onerror=alert(1)>\">",
            "<noscript><p title=\"</noscript><img src=x onerror=alert(1)>\">",
            "<template><script>alert(1)</script></template><template shadowrootmode=open><b>x</b></template>",
            "<!--><script>alert(1)</script>-->",
            "<!--!><img src=x onerror=alert(1)>--!><p>x</p>",
            "<![CDATA[<script>alert(1)</script>]]>",
            "<?xml version=1?><script>alert(1)</script>",
            "<textarea></textarea><script>alert(1)</script>",
            "<title><a href=\"</title><script>alert(1)</script>\">",
            "<xmp><script>alert(1)</script></xmp><plaintext><img src=x onerror=alert(1)>",
            "<select><option><script>alert(1)</script></select>",
            "<scr\0ipt>alert(1)</scr\0ipt><a hr\0ef=\"javascript:alert(1)\">x</a>",
            "<\u{17f}cript>alert(1)</\u{17f}cript><lin\u{212a} rel=stylesheet href=x>",
            "<p \u{a0}onclick=alert(1)>x</p><p\u{0c}onclick=alert(1)>x</p><p\u{0b}onclick=alert(1)>x</p>",
            "<p x=\"\"onclick=alert(1)>x</p><p \"onclick=alert(1)>x</p><p =onclick=alert(1)>x</p>",
            "<a href=\"&#106;avascript&colon;alert(1)\">x</a><a href=\"&#x6A&#x61vascript:alert(1)\">x</a>",
            "<a href=\"\u{1}javascript:alert(1)\">x</a><a href=\"vbscript:x\">x</a><a href=\"blob:https://x/y\">x</a>",
            "<a href=\"https:evil.example.test\">x</a><a href=\"\\\\evil.example.test\">x</a><a href=\"/x\">x</a>",
            "<a href=\"https://www.example.test\\@evil.example.test/\">x</a><a href=\"https://\">x</a>",
            "<a xlink:href=\"javascript:alert(1)\" ping=\"https://evil.example.test\" download>x</a>",
            "<a href=\"https://x.example.test\" href=\"javascript:alert(1)\">x</a>",
            "<a href=\"{{privacy_url}}javascript:\">x</a><a href=\"{{consent_text}}\">x</a>",
            "<input type=email name=email formaction=https://evil.example.test list=x pattern=(a+)+ autofocus>",
            "<input name=EMAIL type=email><input name=\"email[]\" type=email><input type=file name=email>",
            "<button type=reset>x</button><button name=action value=x form=other>x</button>",
            "<fieldset disabled><legend accesskey=x tabindex=1>x</legend></fieldset>",
            "<p style=\"background:u\\72l(https://evil.example.test)\">x</p><p style=\"width:1px;}*{color:red\">x</p>",
            "<p style=\"margin:0 \u{2212}5px\">x</p><p style=\"margin:-.5px;padding:-0px;margin:0/-5px\">x</p>",
            "<p style=\"background:image-set('x' 1x);background:src(x);background:element(#x);width:env(x)\">x</p>",
            "<p style=\"font-family:url(x);font-family:x;position:fixed;--x:1;background-color:attr(title)\">x</p>",
            "<p style=\"display:none;display:contents;display:inline-table;display:run-in;display:inherit\">x</p>",
            "<p slot=x is=x part=x popover popovertarget=x inert nonce=x srcdoc=x background=x>x</p>",
        ] {
            let c = check(&format!("{DEFAULT}{extra}"), &values());
            // Comments and the like go without a message; a browser may end them earlier than the reader.
            assert!(!c.problems.is_empty() || extra.starts_with("<!"), "{extra}");
            assert_clean(&c.parts, extra);
            let html = c.html();
            assert!(
                !html.contains("<script") && !html.contains("<img") && !html.contains("<svg"),
                "{extra}: {html}"
            );
        }
    }

    /// Hostile texts of a form in every position a placeholder may have.
    #[test]
    fn hostile_texts_stay_text_in_every_position() {
        let hostile = "\"'><script>alert(1)</script><!--</style>{{privacy_url}}&lt;\0";
        let v = Values {
            heading: hostile.into(),
            button_label: hostile.into(),
            consent_text: hostile.into(),
            privacy_url: values().privacy_url,
        };
        let c = check(
            &DEFAULT.replace(
                "<div class=\"nl-status\">",
                "<p title=\"{{heading}}\" aria-label='{{consent_text}}'>{{heading}}</p><div class=\"nl-status\">",
            ),
            &v,
        );
        assert_eq!(c.problems, []);
        assert_clean(&c.parts, hostile);
        assert_eq!(c.html().matches('<').count(), c.html().matches('>').count());
        assert!(
            !c.html().contains("<script") && !c.html().contains("<!--"),
            "{}",
            c.html()
        );
        // No text becomes a class, a style or an address.
        for spot in ["class", "style", "href", "lang", "role"] {
            let c = check(&format!("{DEFAULT}<a {spot}=\"{{{{heading}}}}\">x</a>"), &v);
            assert!(!c.problems.is_empty(), "{spot}");
        }
    }

    /// Pieces put together at random (fixed seed): never a panic, never anything outside the lists, never slow.
    #[test]
    fn random_markup_never_gets_past_the_lists() {
        const PIECES: &[&str] = &[
            "<",
            ">",
            "/",
            "=",
            "\"",
            "'",
            "<!--",
            "-->",
            "<p",
            "<a ",
            "href=",
            "https://x.example.test",
            "javascript:x",
            " onclick=x",
            "<script>",
            "</script>",
            "<style>",
            "</style>",
            "<label>",
            "</label>",
            "<input ",
            "type=checkbox",
            " name=consent",
            " name=email",
            " class=\"nl-check\"",
            " class='nl-status'",
            "{{",
            "}}",
            "consent_text",
            "&#",
            "&lt;",
            ";",
            "\0",
            "ä",
            "\u{2028}",
            " ",
            "\n",
            " style=\"",
            "margin:",
            "-1px",
            "url(",
            "<svg>",
            "<div>",
            "</div>",
            "<button>",
        ];
        let started = std::time::Instant::now();
        let mut seed: u64 = 0x656d_40e8;
        for _ in 0..4000 {
            let mut html = String::new();
            for _ in 0..40 {
                seed ^= seed << 13;
                seed ^= seed >> 7;
                seed ^= seed << 17;
                html.push_str(PIECES[usize::try_from(seed % PIECES.len() as u64).unwrap()]);
            }
            let c = check(&html, &values());
            assert_clean(&c.parts, &html);
        }
        // The slowest inputs of the allowed length: many refused attributes and styles after many lines.
        for html in [
            format!("{}<p {}>", "\n".repeat(9000), "a ".repeat(5000)),
            format!("{}<p style=\"{}\">", "\n".repeat(9000), "a;".repeat(5000)),
            format!("{}{}", "<b>".repeat(3300), "</c>".repeat(2400)),
            "&".repeat(MAX_LEN),
            "{{".repeat(MAX_LEN / 2),
        ] {
            let t = std::time::Instant::now();
            check(&html, &values());
            assert!(
                t.elapsed().as_secs() < 5,
                "{:?}: {}",
                t.elapsed(),
                &html[html.len() - 20..]
            );
        }
        assert!(started.elapsed().as_secs() < 60, "{:?}", started.elapsed());
    }
}
