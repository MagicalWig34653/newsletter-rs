//! Converting a pasted mail (HTML from Mailchimp or another program) into blocks. The usual parts become blocks
//! (heading, text, image from "Medien", button, divider); what is not recognised for sure stays an HTML piece, as
//! it was. Every block is checked against its source: same words, same links, else it stays an HTML piece. Nothing
//! is saved here; the caller shows the result next to the mail and saves it only when the person takes it.

use crate::html_read::{Node, collapse, link_targets, parse, visible_words};
use crate::mail_blocks::{
    self, Align, Block, Context, Frame, Look, MAX_BLOCKS, MAX_COLUMNS, MAX_FRAMES, MAX_ROWS,
    MAX_TEXT, Row, render_html, render_part, validate,
};
use crate::store::{Store, StoreError};
use css::{Sheet, Style};
use serde::Serialize;

mod css;

/// What was recognised, for "3 Überschriften, 5 Texte …".
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Found {
    pub headings: usize,
    pub texts: usize,
    pub images: usize,
    pub buttons: usize,
    pub dividers: usize,
    pub pieces: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Conversion {
    pub blocks: Vec<Block>,
    pub found: Found,
}

/// Turns mail HTML into blocks. Fails with a message for people when there is nothing to convert.
pub fn convert(html: &str, ctx: &Context) -> Result<Conversion, String> {
    let nodes = parse(html);
    if visible_words(&nodes).is_empty() && !has(&nodes, &|n| n.name() == "img") {
        return Err("Die Mail ist leer; es gibt nichts umzuwandeln.".into());
    }
    let blocks = walk(html, &nodes, ctx);
    let found = count(&blocks);
    let nothing = Found {
        pieces: found.pieces,
        ..Found::default()
    };
    // The whole mail must show the same words and links in the same order; else it stays as it is.
    if found == nothing || !same_content(html, &blocks, ctx) {
        return Err(
            "In dieser Mail ist keine Überschrift, kein Text, kein Bild und kein Knopf sicher zu \
                    erkennen. Sie bleibt, wie sie ist."
                .into(),
        );
    }
    if blocks.len() > MAX_BLOCKS {
        return Err(format!(
            "Die Mail hat mehr als {MAX_BLOCKS} Bereiche und lässt sich nicht umwandeln."
        ));
    }
    Ok(Conversion { blocks, found })
}

/// The blocks of a mail by fixed rules.
fn walk(html: &str, nodes: &[Node], ctx: &Context) -> Vec<Block> {
    let mut w = Walker {
        src: html,
        ctx,
        sheet: Sheet::read(nodes),
        page: Ink::default(),
        link: BROWSER_LINK.into(),
        width: 600.0,
        frames: Vec::new(),
        fresh: Vec::new(),
        column: None,
        out: Vec::new(),
    };
    w.document(nodes);
    merge(w.out)
}

/// What the block types cannot express: the pictures of "Medien" and the pieces that stay as they are. A conversion
/// by Claude may only take them over unchanged.
pub fn pieces(html: &str, ctx: &Context) -> Vec<Block> {
    walk(html, &parse(html), ctx)
        .into_iter()
        .filter(|b| matches!(b, Block::Image { .. } | Block::Html { .. }))
        .collect()
}

/// Whether the mail built from the blocks shows the same words and links, in the same order.
pub fn same_content(html: &str, blocks: &[Block], ctx: &Context) -> bool {
    let (before, after) = (parse(html), parse(&render_html(blocks, ctx)));
    visible_words(&after) == visible_words(&before) && link_targets(&after) == link_targets(&before)
}

/// Whether a node or one below it matches.
fn has(nodes: &[Node], test: &dyn Fn(&Node) -> bool) -> bool {
    nodes.iter().any(|n| test(n) || has(n.children(), test))
}

/// Elements that stand inside a line of text.
const INLINE: &[&str] = &[
    "a", "abbr", "b", "br", "cite", "code", "del", "em", "font", "i", "ins", "label", "mark", "q",
    "s", "small", "span", "strike", "strong", "sub", "sup", "time", "u", "o:p",
];
/// Elements never shown.
const SKIP: &[&str] = &[
    "head", "style", "script", "title", "meta", "link", "noscript", "template", "base",
];
/// Elements whose meaning a block would lose; they stay as they are.
const KEEP: &[&str] = &[
    "ol",
    "blockquote",
    "pre",
    "form",
    "input",
    "button",
    "select",
    "textarea",
    "video",
    "audio",
    "iframe",
    "object",
    "embed",
    "svg",
    "canvas",
    "picture",
    "map",
    "dl",
];

fn is_inline(n: &Node) -> bool {
    match n {
        Node::Text { .. } => true,
        Node::Element { name, children, .. } => {
            INLINE.contains(&name.as_str()) && !n.hidden() && children.iter().all(is_inline)
        }
    }
}

fn has_content(n: &Node) -> bool {
    !visible_words(std::slice::from_ref(n)).is_empty()
        || has(std::slice::from_ref(n), &|c| {
            c.name() == "img" || (c.name() == "a" && c.attribute("href").is_some())
        })
}

/// The one link of an element whose only visible content is that link's text (no picture).
fn only_link(n: &Node) -> Option<&Node> {
    fn links<'a>(n: &'a Node, out: &mut Vec<&'a Node>) {
        if n.hidden() {
            return;
        }
        if n.name() == "a" {
            out.push(n);
        } else {
            n.children().iter().for_each(|c| links(c, out));
        }
    }
    let mut found = Vec::new();
    links(n, &mut found);
    let [a] = found[..] else { return None };
    let all = visible_words(std::slice::from_ref(n));
    (!all.is_empty()
        && all == visible_words(std::slice::from_ref(a))
        && !has(std::slice::from_ref(n), &|c| c.name() == "img"))
    .then_some(a)
}

/// What browsers and mail programs do when a mail says nothing.
const BROWSER_INK: &str = "#000000";
const BROWSER_LINE: u16 = 115;
const BROWSER_LINK: &str = "#0000ee";
const BROWSER_MARGIN: u8 = 8;
/// The space around the card of a mail built from blocks.
const HOUSE_SPACE: u8 = 24;
/// The widest card there is: for a mail without one, which fills the window.
const FULL_WIDTH: u16 = 900;

/// Text values an element inherits from the ones around it.
#[derive(Debug, Clone, PartialEq)]
struct Ink {
    font: Option<mail_blocks::Font>,
    size: f32,
    color: Option<String>,
    /// Line height in percent.
    line: Option<u16>,
    bold: bool,
    italic: bool,
    upper: bool,
    align: Align,
}

impl Default for Ink {
    fn default() -> Ink {
        Ink {
            // What a mail program shows when the mail says nothing: serif words in black, lines close together.
            font: Some(mail_blocks::Font::Times),
            size: 16.0,
            color: Some(BROWSER_INK.into()),
            line: Some(BROWSER_LINE),
            bold: false,
            italic: false,
            upper: false,
            align: Align::Left,
        }
    }
}

/// The values of an element with style `s` inside `from`.
fn inherit(from: &Ink, name: &str, s: &Style) -> Ink {
    let mut ink = from.clone();
    match name {
        "h1" => ink.size = from.size * 2.0,
        "h2" => ink.size = from.size * 1.5,
        "h3" => ink.size = from.size * 1.17,
        "small" => ink.size = from.size * 0.83,
        _ => {}
    }
    if matches!(
        name,
        "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "th" | "strong" | "b"
    ) {
        ink.bold = true;
    }
    if matches!(name, "em" | "i") {
        ink.italic = true;
    }
    if name == "center" {
        ink.align = Align::Center;
    }
    // A table starts on the left again, whatever the cell around it says.
    if name == "table" {
        ink.align = Align::Left;
    }
    let get = |k: &str| s.get(k).map(String::as_str);
    if let Some(f) = get("font-family").and_then(css::font) {
        ink.font = Some(f);
    }
    if let Some(v) = get("font-size").and_then(|v| css::px(v, from.size)) {
        ink.size = v;
    }
    if let Some(c) = get("color").and_then(css::color) {
        ink.color = Some(c);
    }
    if let Some(v) = get("line-height") {
        let v = v.trim();
        ink.line = v
            .parse::<f32>()
            .ok()
            .map(|n| n * 100.0)
            .or_else(|| v.strip_suffix('%').and_then(|p| p.parse().ok()))
            .or_else(|| css::px(v, ink.size).map(|p| p / ink.size * 100.0))
            .map(|p| p.round().clamp(80.0, 300.0) as u16)
            .or(ink.line);
    }
    match get("font-weight").map(str::to_ascii_lowercase).as_deref() {
        Some("bold" | "bolder" | "600" | "700" | "800" | "900") => ink.bold = true,
        Some("normal" | "lighter" | "100" | "200" | "300" | "400" | "500") => ink.bold = false,
        _ => {}
    }
    match get("font-style").map(str::to_ascii_lowercase).as_deref() {
        Some("italic" | "oblique") => ink.italic = true,
        Some("normal") => ink.italic = false,
        _ => {}
    }
    match get("text-transform")
        .map(str::to_ascii_lowercase)
        .as_deref()
    {
        Some("uppercase") => ink.upper = true,
        Some("none") => ink.upper = false,
        _ => {}
    }
    match get("text-align").map(str::to_ascii_lowercase).as_deref() {
        Some(v) if v.contains("center") => ink.align = Align::Center,
        Some(v) if v.contains("right") => ink.align = Align::Right,
        Some("left" | "start" | "justify") => ink.align = Align::Left,
        _ => {}
    }
    ink
}

/// Space below an element in pixels: its margin, or what browsers add to paragraphs, headings and lists.
fn space_below(name: &str, s: &Style, size: f32) -> u8 {
    let default = match name {
        "p" | "ul" => size,
        "h1" => size * 0.67,
        "h2" => size * 0.83,
        "h3" => size,
        _ => 0.0,
    };
    s.get("margin-bottom")
        .and_then(|v| css::px(v, size))
        .unwrap_or(default)
        .round()
        .clamp(0.0, 255.0) as u8
}

fn length(s: &Style, key: &str, base: f32) -> f32 {
    s.get(key).and_then(|v| css::px(v, base)).unwrap_or(0.0)
}

fn byte(v: f32) -> u8 {
    v.round().clamp(0.0, 255.0) as u8
}

/// Padding (top, right, bottom, left), with the `cellpadding` of the table around a cell.
fn padding(n: &Node, s: &Style, ancestors: &[&Node], size: f32) -> [u8; 4] {
    let cell = matches!(n.name(), "td" | "th")
        .then(|| {
            ancestors
                .iter()
                .rev()
                .find(|a| a.name() == "table")
                .and_then(|t| t.attribute("cellpadding"))
                .and_then(|v| v.parse::<f32>().ok())
        })
        .flatten()
        .unwrap_or(0.0);
    let [top, right, bottom, left] = ["top", "right", "bottom", "left"].map(|side| {
        s.get(&format!("padding-{side}"))
            .and_then(|v| css::px(v, size))
            .map_or(byte(cell), byte)
    });
    let [above, around] = spacing(n, ancestors);
    [
        top.saturating_add(above),
        right.saturating_add(around),
        bottom.saturating_add(around),
        left.saturating_add(around),
    ]
}

/// The space `cellspacing` keeps around the only cell of a row: above it (only in the first row, else the row before
/// has it below) and on the other sides.
fn spacing(n: &Node, ancestors: &[&Node]) -> [u8; 2] {
    let none = [0, 0];
    if !matches!(n.name(), "td" | "th") {
        return none;
    }
    let cells = |row: &Node| {
        row.children()
            .iter()
            .filter(|c| matches!(c.name(), "td" | "th"))
            .count()
    };
    let Some(row) = ancestors
        .last()
        .filter(|r| r.name() == "tr" && cells(r) == 1)
    else {
        return none;
    };
    let Some(table) = ancestors.iter().rev().find(|a| a.name() == "table") else {
        return none;
    };
    let Some(space) = table
        .attribute("cellspacing")
        .and_then(|v| v.parse::<f32>().ok())
        .map(byte)
    else {
        return none;
    };
    fn first_row(n: &Node) -> Option<&Node> {
        n.children().iter().find_map(|c| match c.name() {
            "tr" => Some(c),
            "tbody" | "thead" => first_row(c),
            _ => None,
        })
    }
    let first = first_row(table).is_some_and(|f| std::ptr::eq(f, *row));
    [if first { space } else { 0 }, space]
}

/// The box an element draws; `None` when it draws none.
fn frame_of(n: &Node, s: &Style, ancestors: &[&Node], size: f32) -> Option<Frame> {
    if matches!(
        n.name(),
        "body" | "html" | "tbody" | "thead" | "tfoot" | "tr"
    ) {
        return None;
    }
    let background = s.get("background-color").and_then(|v| css::color(v));
    let border = css::border(s);
    let radius = s
        .get("border-radius")
        .and_then(|v| v.split_whitespace().next())
        .and_then(|v| css::px(v, size))
        .map(byte)
        .filter(|r| *r > 0);
    let pad = padding(n, s, ancestors, size);
    if background.is_none() && border.is_none() && pad == [0; 4] {
        return None;
    }
    Some(Frame {
        narrow: None,
        background,
        border,
        radius,
        padding: (pad != [0; 4]).then_some(pad),
        split: false,
        space: Some(byte(length(s, "margin-bottom", size))),
    })
}

struct Walker<'a> {
    src: &'a str,
    ctx: &'a Context,
    sheet: Sheet,
    /// The words of the whole mail: the look of the white card.
    page: Ink,
    /// The link colour of the whole mail.
    link: String,
    /// Width of the card in pixels.
    width: f32,
    /// Boxes around what is read now.
    frames: Vec<Frame>,
    /// Depths whose box has not got its first block yet.
    fresh: Vec<usize>,
    /// Column number, its width, gap and boxes around the row.
    column: Option<(u8, Option<u8>, u8)>,
    out: Vec<Block>,
}

/// An element on the way down: its ancestors, its style and the values of its words.
struct At<'n> {
    up: Vec<&'n Node>,
    ink: Ink,
}

impl<'n> At<'n> {
    fn below(&self, n: &'n Node, ink: Ink) -> At<'n> {
        let mut up = self.up.clone();
        up.push(n);
        At { up, ink }
    }
}

/// The contrast of two `#rrggbb` colours (WCAG), 1 for equal ones.
fn contrast(a: &str, b: &str) -> f32 {
    fn luminance(c: &str) -> f32 {
        [(1, 0.2126), (3, 0.7152), (5, 0.0722)]
            .iter()
            .map(|(i, weight)| {
                let v = c
                    .get(*i..i + 2)
                    .and_then(|h| u8::from_str_radix(h, 16).ok())
                    .map_or(0.0, |v| f32::from(v) / 255.0);
                weight
                    * if v <= 0.03928 {
                        v / 12.92
                    } else {
                        ((v + 0.055) / 1.055).powf(2.4)
                    }
            })
            .sum()
    }
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// A link styled as a button: own background or padding, a button class, or a coloured cell around it.
fn button_look(style: &Style, class: &str, coloured_around: bool) -> bool {
    class.contains("button")
        || class.contains("btn")
        || style.contains_key("background-color")
        || (style.contains_key("padding-top")
            && style
                .get("display")
                .is_some_and(|d| d.contains("inline-block")))
        || coloured_around
}

/// The elements from `n` down to `target`, without `target`.
fn path<'n>(n: &'n Node, target: &Node, out: &mut Vec<&'n Node>) -> bool {
    if std::ptr::eq(n, target) {
        return true;
    }
    for c in n.children() {
        if path(c, target, out) {
            out.insert(0, n);
            return true;
        }
    }
    false
}

impl Walker<'_> {
    /// Finds the white card of the mail (the first element of about mail width), takes its look for the whole mail
    /// and reads what is in it.
    fn document(&mut self, nodes: &[Node]) {
        let top = At {
            up: Vec::new(),
            ink: Ink::default(),
        };
        let body = find(nodes, "body");
        let body_style = body.map(|b| self.sheet.style(b, &[])).unwrap_or_default();
        // The space browsers keep around a page.
        let margin = body_style
            .get("margin-top")
            .and_then(|v| css::px(v, 16.0))
            .map_or(BROWSER_MARGIN, byte);
        let mut hidden = Vec::new();
        let Some((card, at, background)) = self.card(nodes, &top, None, &mut hidden) else {
            return self.bare(nodes, body, &body_style, margin);
        };
        let style = self.sheet.style(card, &at.up);
        let ink = inherit(&at.ink, card.name(), &style);
        let frame = frame_of(card, &style, &at.up, ink.size).unwrap_or_default();
        self.width = card_width(&style).unwrap_or(600.0);
        self.page = ink.clone();
        let paper = frame.background.clone().unwrap_or_else(|| "#ffffff".into());
        let text = ink.color.clone().unwrap_or_else(|| BROWSER_INK.into());
        self.link = self.page_link(card, &at, &paper, &text);
        // The space above the card: the body's and that of the cells around it.
        let around = at.up.iter().enumerate().fold(margin, |sum, (i, n)| {
            if !matches!(n.name(), "td" | "th" | "div" | "center") {
                return sum;
            }
            let s = self.sheet.style(n, &at.up[..i]);
            sum.saturating_add(padding(n, &s, &at.up[..i], ink.size)[0])
        });
        let narrow = self.narrow_padding(card, &style, &at.up, ink.size);
        self.out.push(Block::Page {
            background,
            card: Frame {
                padding: Some(frame.padding.unwrap_or([0; 4])),
                radius: Some(frame.radius.unwrap_or(0)),
                space: Some(around).filter(|s| *s != HOUSE_SPACE),
                background: frame.background,
                border: frame.border,
                split: false,
                narrow,
            },
            width: Some(self.width.round() as u16).filter(|w| *w != 600),
            look: self.page_look(&ink),
            whole: false,
        });
        // Text nobody sees next to the card (the preview line of the inbox) stays with the mail.
        for n in hidden {
            self.keep(n, &top);
        }
        let inside = at.below(card, ink);
        self.container(card.children(), &inside);
    }

    fn page_look(&self, ink: &Ink) -> Look {
        Look {
            font: ink.font,
            size: Some(byte(ink.size).clamp(8, 72)).filter(|s| *s != 16),
            color: ink.color.clone(),
            link_color: Some(self.link.clone()),
            line_height: ink.line,
            ..Look::default()
        }
    }

    /// A mail without a card: its words fill the window on the colour of its body, the way it is shown as it is.
    fn bare<'n>(&mut self, nodes: &'n [Node], body: Option<&'n Node>, style: &Style, margin: u8) {
        let mut at = At {
            up: Vec::new(),
            ink: Ink::default(),
        };
        if let Some(body) = body {
            at = At {
                up: vec![body],
                ink: inherit(&at.ink, "body", style),
            };
        }
        let content = body.map_or(nodes, Node::children);
        let paper = style
            .get("background-color")
            .and_then(|v| css::color(v))
            .unwrap_or_else(|| "#ffffff".into());
        let text = at.ink.color.clone().unwrap_or_else(|| BROWSER_INK.into());
        self.width = f32::from(FULL_WIDTH);
        self.page = at.ink.clone();
        self.link = match body {
            Some(body) => {
                let top = At {
                    up: Vec::new(),
                    ink: Ink::default(),
                };
                self.page_link(body, &top, &paper, &text)
            }
            None => content
                .iter()
                .map(|n| {
                    let top = At {
                        up: Vec::new(),
                        ink: Ink::default(),
                    };
                    self.page_link(n, &top, &paper, &text)
                })
                .find(|c| c != BROWSER_LINK)
                .unwrap_or_else(|| BROWSER_LINK.into()),
        };
        self.out.push(Block::Page {
            background: Some(paper.clone()),
            card: Frame {
                padding: Some(body.map_or([0; 4], |b| padding(b, style, &[], at.ink.size))),
                radius: Some(0),
                space: Some(margin),
                background: Some(paper),
                ..Frame::default()
            },
            width: Some(FULL_WIDTH),
            look: self.page_look(&at.ink),
            whole: false,
        });
        self.container(content, &at);
    }

    /// The padding of `n` on a narrow screen, when the mail says another one there.
    fn narrow_padding(&self, n: &Node, s: &Style, up: &[&Node], size: f32) -> Option<[u8; 4]> {
        let narrow = self.sheet.narrow_style(n, up, s)?;
        Some(padding(n, &narrow, up, size)).filter(|p| *p != padding(n, s, up, size))
    }

    /// The link colour of the whole mail, which a link added later gets: that of its first link in the text, never
    /// one that cannot be read on the card (such as the white words of a button).
    fn page_link<'n>(&self, card: &'n Node, at: &At<'n>, paper: &str, ink: &str) -> String {
        fn links<'n>(n: &'n Node, up: Vec<&'n Node>, out: &mut Vec<(&'n Node, Vec<&'n Node>)>) {
            if n.name() == "a" && n.attribute("href").is_some() {
                out.push((n, up));
                return;
            }
            for c in n.children() {
                let mut way = up.clone();
                way.push(n);
                links(c, way, out);
            }
        }
        let mut found = Vec::new();
        links(card, at.up.clone(), &mut found);
        found
            .iter()
            .filter_map(|(a, up)| {
                let style = self.sheet.style(a, up);
                let class = a.attribute("class").unwrap_or_default();
                (!button_look(&style, class, false)).then(|| {
                    style
                        .get("color")
                        .and_then(|c| css::color(c))
                        .unwrap_or_else(|| BROWSER_LINK.into())
                })
            })
            .chain([BROWSER_LINK.to_string()])
            .find(|c| contrast(c, paper) >= 3.0)
            .unwrap_or_else(|| ink.to_string())
    }

    /// The first element with a width between 320 and 900 px, and the background seen on the way to it. Only along
    /// elements that are the only content of their parent, so nothing outside the card is left behind.
    fn card<'n>(
        &self,
        nodes: &'n [Node],
        at: &At<'n>,
        background: Option<String>,
        hidden: &mut Vec<&'n Node>,
    ) -> Option<(&'n Node, At<'n>, Option<String>)> {
        hidden.extend(
            nodes
                .iter()
                .filter(|n| !SKIP.contains(&n.name()) && n.hidden() && !n.children().is_empty()),
        );
        let mut content = nodes
            .iter()
            .filter(|n| !SKIP.contains(&n.name()) && !n.hidden() && has_content(n));
        let n = content.next()?;
        if content.next().is_some() || matches!(n, Node::Text { .. }) {
            return None;
        }
        let style = self.sheet.style(n, &at.up);
        if card_width(&style).is_some() {
            let at = At {
                up: at.up.clone(),
                ink: at.ink.clone(),
            };
            return Some((n, at, background));
        }
        let background = style
            .get("background-color")
            .and_then(|v| css::color(v))
            .or(background);
        let below = at.below(n, inherit(&at.ink, n.name(), &style));
        self.card(n.children(), &below, background, hidden)
    }

    fn container<'n>(&mut self, nodes: &'n [Node], at: &At<'n>) {
        let mut run: Vec<&Node> = Vec::new();
        for n in nodes {
            if is_inline(n) && n.name() != "img" {
                run.push(n);
                continue;
            }
            self.flush(&mut run, at);
            self.element(n, at);
        }
        self.flush(&mut run, at);
    }

    /// A run of text and inline elements: a button, a text, or kept as it was.
    fn flush<'n>(&mut self, run: &mut Vec<&'n Node>, at: &At<'n>) {
        let nodes: Vec<&Node> = std::mem::take(run);
        let first = nodes.iter().position(|n| has_content(n));
        let last = nodes.iter().rposition(|n| has_content(n));
        let (Some(first), Some(last)) = (first, last) else {
            return;
        };
        let nodes = &nodes[first..=last];
        if let [a] = nodes
            && a.name() == "a"
            && only_link(a).is_some()
            && self.button_like(a, a, at)
        {
            return self.button(a, a, at);
        }
        let span = (nodes[0].span().0, nodes[nodes.len() - 1].span().1);
        let block = self.words(nodes, at).map(|(text, ink, link)| Block::Text {
            text,
            align: ink.align,
            look: self.look(&ink, link, 0, TEXT),
        });
        self.take_or_keep(block, span, "", at);
    }

    /// The markup of inline nodes with the one look all their words have; `None` when they do not have one.
    fn words<'n>(&self, nodes: &[&'n Node], at: &At<'n>) -> Option<(String, Ink, Option<String>)> {
        let text = inline_lines(nodes)?;
        let mut inks: Vec<Ink> = Vec::new();
        let mut links: Vec<Option<String>> = Vec::new();
        for n in nodes {
            self.collect(n, at, false, &mut inks, &mut links);
        }
        links.dedup();
        if links.len() > 1 {
            return None;
        }
        // Words that are all bold or italic carry it as their look; a part of them does so by its markup.
        let mut ink = inks.first().cloned().unwrap_or_else(|| at.ink.clone());
        let plain = |i: &Ink| Ink {
            bold: false,
            italic: false,
            ..i.clone()
        };
        if inks.iter().any(|i| plain(i) != plain(&ink)) {
            return None;
        }
        ink.bold = !inks.is_empty() && inks.iter().all(|i| i.bold);
        ink.italic = !inks.is_empty() && inks.iter().all(|i| i.italic);
        ink.align = at.ink.align;
        // Bold set by style on only a part has no markup.
        if !ink.bold && inks.iter().any(|i| i.bold) && !text.contains("**") {
            return None;
        }
        Some((text, ink, links.pop().flatten()))
    }

    /// The values of each stretch of words outside links, and the colour of each link.
    fn collect<'n>(
        &self,
        n: &'n Node,
        at: &At<'n>,
        link: bool,
        inks: &mut Vec<Ink>,
        links: &mut Vec<Option<String>>,
    ) {
        match n {
            Node::Text { text, .. } => {
                // The words of a link take the link colour.
                if !link && !text.trim().is_empty() {
                    inks.push(at.ink.clone());
                }
            }
            Node::Element { name, children, .. } => {
                let style = self.sheet.style(n, &at.up);
                let ink = inherit(&at.ink, name, &style);
                let mut link = link;
                if name == "a" && n.attribute("href").is_some() {
                    links.push(Some(
                        style
                            .get("color")
                            .and_then(|c| css::color(c))
                            .unwrap_or_else(|| BROWSER_LINK.into()),
                    ));
                    link = true;
                }
                let below = at.below(n, ink);
                for c in children {
                    self.collect(c, &below, link, inks, links);
                }
            }
        }
    }

    /// Only what differs from what the block shows anyway.
    fn look(&self, ink: &Ink, link: Option<String>, space: u8, kind: Kind) -> Look {
        let page = &self.page;
        let size = byte(ink.size).clamp(8, 72);
        let usual_size = match kind.size {
            Some(s) => s,
            None => byte(page.size),
        };
        let line = ink.line.unwrap_or(BROWSER_LINE);
        let usual_line = kind
            .line
            .unwrap_or_else(|| page.line.unwrap_or(BROWSER_LINE));
        Look {
            font: ink.font.filter(|f| Some(*f) != page.font),
            size: (size != usual_size).then_some(size),
            color: ink.color.clone().filter(|c| Some(c) != page.color.as_ref()),
            link_color: link.filter(|c| *c != self.link),
            line_height: (line != usual_line).then_some(line),
            bold: (ink.bold != kind.bold).then_some(ink.bold),
            italic: ink.italic.then_some(true),
            uppercase: ink.upper.then_some(true),
            space: (space != 16).then_some(space),
            ..Look::default()
        }
    }

    fn element<'n>(&mut self, n: &'n Node, at: &At<'n>) {
        let Node::Element { name, children, .. } = n else {
            return;
        };
        if SKIP.contains(&name.as_str()) {
            return;
        }
        let style = self.sheet.style(n, &at.up);
        let ink = inherit(&at.ink, name, &style);
        if n.hidden() || KEEP.contains(&name.as_str()) {
            return self.keep(n, at);
        }
        let space = space_below(name, &style, ink.size);
        let margin_top = byte(length(&style, "margin-top", ink.size));
        if margin_top > 0 {
            // First in its box the margin adds to the box's padding, else to the space after what came before.
            let first = self
                .fresh
                .last()
                .is_some_and(|d| d + 1 == self.frames.len());
            match self.frames.last_mut().filter(|_| first) {
                Some(f) => {
                    let p = f.padding.get_or_insert([0; 4]);
                    p[0] = p[0].saturating_add(margin_top);
                }
                None => self.space_before(margin_top),
            }
        }
        let inside = at.below(n, ink.clone());
        match name.as_str() {
            "hr" => {
                let color = css::border(&style).map(|b| b.color);
                return self.push(Block::Divider {
                    look: Look {
                        color,
                        space: Some(byte(length(&style, "margin-bottom", ink.size))),
                        ..Look::default()
                    },
                });
            }
            "img" => return self.image(n, n, None, at),
            _ => {}
        }
        if !has_content(n) {
            return self.empty(n, &style, &ink, at);
        }
        // A box around it: everything read inside stands in the box. A paragraph or heading keeps its space below
        // on the box.
        let leaf = matches!(
            name.as_str(),
            "p" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "ul"
        );
        if let Some(a) = only_link(n)
            && self.button_like(n, a, at)
        {
            let mut down = Vec::new();
            path(n, a, &mut down);
            // A coloured element further down is the button itself; this one only stands around it.
            let deeper = down
                .iter()
                .skip(1)
                .copied()
                // The link's own colour is the button when this is the element right around it.
                .chain((down.len() > 1).then_some(a))
                .any(|x| self.sheet.style(x, &[]).contains_key("background-color"));
            if !deeper {
                return self.button(n, a, at);
            }
        }
        if let Some(img) = only_image(n)
            && frame_of(n, &style, &at.up, ink.size).is_none()
        {
            let link = enclosing_link(n, img);
            return self.image(n, img, link, at);
        }
        if name == "table" && self.schedule(n, &style, &inside) {
            return;
        }
        let mut boxed = style.clone();
        // A list is indented by its own block already.
        if name == "ul" {
            boxed.remove("padding-left");
        }
        let framed = frame_of(n, &boxed, &at.up, ink.size).map(|mut f| {
            f.narrow = self.narrow_padding(n, &boxed, &at.up, ink.size);
            f
        });
        let before = self.out.len();
        let pushed = match framed {
            Some(mut f) if self.frames.len() < MAX_FRAMES => {
                if leaf {
                    f.space = Some(space);
                }
                self.fresh.push(self.frames.len());
                self.frames.push(f);
                true
            }
            _ => false,
        };
        let inner_space = if pushed && leaf { 0 } else { space };
        match name.as_str() {
            "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
                let nodes: Vec<&Node> = children.iter().collect();
                let block = self
                    .words(&nodes, &inside)
                    .map(|(text, ink, link)| Block::Heading {
                        text,
                        align: ink.align,
                        look: self.look(&ink, link, inner_space, HEADING),
                    });
                self.take_or_keep(block, n.span(), name, &inside);
            }
            "p" | "div" | "td" | "th" | "span" | "font" | "center"
                if children.iter().all(is_inline) =>
            {
                let nodes: Vec<&Node> = children.iter().collect();
                let block = self
                    .words(&nodes, &inside)
                    .map(|(text, ink, link)| Block::Text {
                        text,
                        align: ink.align,
                        look: self.look(&ink, link, if pushed { 0 } else { inner_space }, TEXT),
                    });
                self.take_or_keep(block, n.span(), name, &inside);
            }
            "ul" => {
                let link = find(children, "a")
                    .and_then(|a| self.sheet.style(a, &inside.up).get("color").cloned())
                    .and_then(|c| css::color(&c));
                let block = list(n).map(|text| Block::Text {
                    text,
                    align: ink.align,
                    look: self.look(&ink, link, inner_space, TEXT),
                });
                self.take_or_keep(block, n.span(), name, &inside);
            }
            "tr" if children.iter().filter(|c| has_content(c)).count() > 1 => {
                self.row(n, &inside);
            }
            _ => self.container(children, &inside),
        }
        if pushed {
            self.frames.pop();
            self.fresh.retain(|d| *d < self.frames.len());
        } else if name == "table" && self.out.len() > before {
            self.space_before(byte(length(&style, "margin-bottom", ink.size)));
        }
    }

    /// Nothing to read inside: a line drawn with a border, or a gap of a given height.
    fn empty(&mut self, n: &Node, style: &Style, ink: &Ink, at: &At) {
        let mut line = None;
        // The colour of the first line found and the space the elements around it keep (top, right, bottom, left).
        fn lines<'n>(
            w: &Walker,
            n: &'n Node,
            up: &mut Vec<&'n Node>,
            size: f32,
            space: [u8; 4],
            out: &mut Option<(String, [u8; 4])>,
        ) {
            let s = w.sheet.style(n, up);
            let own = padding(n, &s, up, size);
            let space = std::array::from_fn(|i| space[i].saturating_add(own[i]));
            if let Some(b) = css::border(&s)
                && matches!(
                    b.sides,
                    mail_blocks::Sides::Top | mail_blocks::Sides::Bottom
                )
            {
                out.get_or_insert((b.color, space));
            }
            up.push(n);
            for c in n.children() {
                lines(w, c, up, size, space, out);
            }
            up.pop();
        }
        lines(self, n, &mut at.up.clone(), ink.size, [0; 4], &mut line);
        let Some((color, [top, right, bottom, left])) = line else {
            return;
        };
        if top > 0 {
            self.space_before(top);
        }
        let below = bottom.saturating_add(byte(length(style, "margin-bottom", ink.size)));
        // A line does not reach further to the sides than what stood around it: a box with that space.
        let inset = (right > 0 || left > 0) && self.frames.len() < MAX_FRAMES;
        if inset {
            self.fresh.push(self.frames.len());
            self.frames.push(Frame {
                padding: Some([0, right, 0, left]),
                space: Some(0),
                ..Frame::default()
            });
        }
        self.push(Block::Divider {
            look: Look {
                color: Some(color),
                space: Some(below.max(8)),
                ..Look::default()
            },
        });
        if inset {
            self.frames.pop();
            self.fresh.retain(|d| *d < self.frames.len());
        }
    }

    /// Widens the space below what was read last to at least `px`: below its box when that box is closed by now,
    /// else below the block.
    fn space_before(&mut self, px: u8) {
        let depth = self.frames.len();
        let Some(look) = self.out.last_mut().and_then(Block::look_mut) else {
            return;
        };
        let Some(closed) = look.frames.get(depth).cloned() else {
            if look.space.unwrap_or(16) < px {
                look.space = Some(px);
            }
            return;
        };
        if closed.space.unwrap_or(16) >= px {
            return;
        }
        // Every block in that box carries it.
        for look in self.out.iter_mut().rev().map_while(Block::look_mut) {
            let Some(f) = look.frames.get_mut(depth).filter(|f| f.same_as(&closed)) else {
                break;
            };
            f.space = Some(px);
            if f.split {
                break;
            }
        }
    }

    /// Cells side by side become columns; inside a column they stay as they are.
    fn row<'n>(&mut self, n: &'n Node, at: &At<'n>) {
        let cells: Vec<&Node> = n
            .children()
            .iter()
            .filter(|c| matches!(c.name(), "td" | "th"))
            .collect();
        if self.column.is_some() || !(2..=usize::from(MAX_COLUMNS)).contains(&cells.len()) {
            return self.keep(n, at);
        }
        let around = self.frames.len() as u8;
        for (i, cell) in cells.iter().enumerate() {
            let style = self.sheet.style(cell, &at.up);
            let width = style.get("width").and_then(|w| {
                if w.ends_with('%') {
                    css::px(w, 100.0)
                } else {
                    css::px(w, 16.0).map(|px| px / self.width * 100.0)
                }
            });
            let column = (i as u8 + 1, width.map(|w| byte(w).clamp(1, 100)), around);
            self.column = Some(column);
            let before = self.out.len();
            if has_content(cell) {
                self.element(cell, at);
            }
            if self.out.len() == before {
                self.push(Block::Spacer {
                    size: mail_blocks::SpacerSize::Small,
                    look: Look::default(),
                });
            }
        }
        self.column = None;
    }

    /// A table of times and entries becomes a "Zeitplan".
    fn schedule<'n>(&mut self, n: &'n Node, style: &Style, at: &At<'n>) -> bool {
        if frame_of(n, style, &at.up[..at.up.len() - 1], at.ink.size).is_some() {
            return false;
        }
        let mut rows = Vec::new();
        fn collect<'n>(n: &'n Node, up: Vec<&'n Node>, out: &mut Vec<(&'n Node, Vec<&'n Node>)>) {
            for c in n.children() {
                match c.name() {
                    "tr" => {
                        let mut way = up.clone();
                        way.push(n);
                        out.push((c, way));
                    }
                    "tbody" | "thead" | "tfoot" => {
                        let mut way = up.clone();
                        way.push(n);
                        collect(c, way, out);
                    }
                    _ => {}
                }
            }
        }
        collect(n, at.up[..at.up.len() - 1].to_vec(), &mut rows);
        if !(2..=MAX_ROWS).contains(&rows.len()) {
            return false;
        }
        let mut lines = Vec::new();
        let mut looks: Option<(Ink, Ink, Option<String>)> = None;
        let mut line_color = None;
        let mut measure = None;
        for (tr, mut up) in rows {
            up.push(tr);
            let cells: Vec<&Node> = tr
                .children()
                .iter()
                .filter(|c| matches!(c.name(), "td" | "th"))
                .collect();
            let [time, text] = cells[..] else {
                return false;
            };
            let read = |cell: &'n Node| {
                let s = self.sheet.style(cell, &up);
                let ink = inherit(&at.ink, cell.name(), &s);
                let mut way = up.clone();
                way.push(cell);
                let nodes: Vec<&Node> = cell.children().iter().collect();
                if !nodes.iter().all(|c| is_inline(c)) {
                    return None;
                }
                let words = self.words(&nodes, &At { up: way, ink })?;
                Some((words, css::border(&s).map(|b| b.color)))
            };
            let (Some((time, line)), Some((text, _))) = (read(time), read(text)) else {
                return false;
            };
            if !looks_like_time(&time.0) || time.0.contains('\n') || text.0.contains('\n') {
                return false;
            }
            line_color = line_color.or(line);
            measure.get_or_insert_with(|| {
                let cell = cells[0];
                let s = self.sheet.style(cell, &up);
                let p = padding(cell, &s, &up, at.ink.size);
                let width = s
                    .get("width")
                    .map(String::as_str)
                    .or_else(|| cell.attribute("width"))
                    .filter(|w| !w.ends_with('%'))
                    .and_then(|w| w.trim().parse().ok().or_else(|| css::px(w, 16.0)))
                    .map(|w| w.round() as u16)
                    .filter(|w| (40..=400).contains(w));
                (Some([p[0], p[1]]).filter(|p| *p != [0, 0]), width)
            });
            looks.get_or_insert((time.1, text.1, text.2));
            lines.push(Row {
                time: time.0,
                text: text.0,
            });
        }
        let Some((time, text, link)) = looks else {
            return false;
        };
        let space = space_below("table", style, text.size);
        let mut look = self.look(&text, link, space, TEXT);
        look.bold = None;
        let (padding, time_width) = measure.unwrap_or_default();
        let block = Block::Schedule {
            rows: lines,
            padding,
            time_width,
            time_color: time.color.filter(|c| Some(c) != text.color.as_ref()),
            line_color,
            look,
        };
        let before = self.out.len();
        self.take_or_keep(Some(block), n.span(), "table", at);
        self.out.len() > before
    }

    /// Whether the only link of `n` looks like a button.
    fn button_like<'n>(&self, n: &'n Node, a: &'n Node, at: &At<'n>) -> bool {
        let mut down = Vec::new();
        path(n, a, &mut down);
        let mut up = at.up.clone();
        let mut coloured = false;
        for x in &down {
            coloured |= self.sheet.style(x, &up).contains_key("background-color");
            up.push(x);
        }
        let style = self.sheet.style(a, &up);
        let class = a
            .attribute("class")
            .unwrap_or_default()
            .to_ascii_lowercase();
        button_look(&style, &class, coloured)
    }

    fn button<'n>(&mut self, n: &'n Node, a: &'n Node, at: &At<'n>) {
        let mut down = Vec::new();
        path(n, a, &mut down);
        down.push(a);
        let mut up = at.up.clone();
        let mut ink = at.ink.clone();
        let (mut fill, mut radius, mut pad, mut align) = (None, None, None, at.ink.align);
        let mut space = 0;
        let mut top = 0;
        for x in &down {
            let s = self.sheet.style(x, &up);
            ink = inherit(&ink, x.name(), &s);
            fill = s
                .get("background-color")
                .and_then(|c| css::color(c))
                .or(fill);
            radius = s
                .get("border-radius")
                .and_then(|v| css::px(v, ink.size))
                .map(byte)
                .or(radius);
            let p = padding(x, &s, &up, ink.size);
            if p != [0; 4] {
                pad = Some([p[0], p[1]]);
            }
            // Where the button stands: the cell's alignment or a centred table.
            let centred = x
                .attribute("align")
                .is_some_and(|v| v.eq_ignore_ascii_case("center"))
                || s.get("margin-left").is_some_and(|m| m == "auto");
            if centred {
                align = Align::Center;
            } else if s.contains_key("text-align") {
                align = inherit(&ink, "", &s).align;
            }
            space = space.max(space_below(x.name(), &s, ink.size));
            top = top.max(byte(length(&s, "margin-top", ink.size)));
            up.push(x);
        }
        let table = at
            .up
            .iter()
            .chain(&down)
            .rev()
            .find(|x| x.name() == "table");
        if let Some(table) = table {
            match table.attribute("align") {
                Some(v) if v.eq_ignore_ascii_case("center") => align = Align::Center,
                Some(_) => {}
                None if self
                    .sheet
                    .style(table, &[])
                    .get("margin-left")
                    .is_some_and(|m| m == "auto") =>
                {
                    align = Align::Center;
                }
                None => {}
            }
        }
        if top > 0 {
            self.space_before(top);
        }
        let label = visible_words(std::slice::from_ref(a)).join(" ");
        let url = a.attribute("href").unwrap_or_default().trim().to_string();
        let size = byte(ink.size).clamp(8, 72);
        let block = Block::Button {
            label,
            url,
            align,
            fill: fill.or_else(|| Some("#ffffff".into())),
            radius: Some(radius.unwrap_or(0)),
            padding: pad.or(Some([0, 0])),
            look: Look {
                font: ink.font.filter(|f| Some(*f) != self.page.font),
                size: (size != 16).then_some(size),
                color: ink.color.clone().or_else(|| Some("#0000ee".into())),
                bold: (!ink.bold).then_some(false),
                uppercase: ink.upper.then_some(true),
                space: (space != 16).then_some(space),
                ..Look::default()
            },
        };
        self.take_or_keep(Some(block), n.span(), n.name(), at);
    }

    fn image<'n>(&mut self, n: &'n Node, img: &'n Node, link: Option<String>, at: &At<'n>) {
        let src = img.attribute("src").unwrap_or_default().trim();
        let media = self
            .ctx
            .images
            .iter()
            .filter(|(_, r)| src == r.link || (!r.token.is_empty() && src.contains(&r.token)))
            .map(|(id, _)| *id)
            .min();
        let mut down = Vec::new();
        path(n, img, &mut down);
        let mut up = at.up.clone();
        up.extend(down);
        let style = self.sheet.style(img, &up);
        let centred = up[at.up.len()..].iter().chain([&img]).any(|x| {
            x.attribute("align")
                .is_some_and(|v| v.eq_ignore_ascii_case("center"))
                || self
                    .sheet
                    .style(x, &[])
                    .get("text-align")
                    .is_some_and(|v| v == "center")
        });
        let block = media.map(|media| Block::Image {
            media,
            embed: src.starts_with("cid:"),
            link: link.unwrap_or_default(),
            align: if centred { Align::Center } else { at.ink.align },
            width: style
                .get("width")
                .filter(|w| !w.ends_with('%'))
                .and_then(|w| css::px(w, 16.0))
                .map(|w| w.round().clamp(1.0, 900.0) as u16),
            look: Look {
                space: Some(space_below("img", &style, at.ink.size)),
                ..Look::default()
            },
        });
        self.take_or_keep(block, n.span(), n.name(), at);
    }

    /// Adds a block with the boxes and the column around it.
    fn push(&mut self, mut block: Block) {
        if let Some(look) = block.look_mut() {
            look.frames = self.frames.clone();
            if let Some((column, width, around)) = self.column {
                look.column = Some(column);
                look.column_width = width;
                look.row_frames = around;
                look.gap = Some(0);
            }
            // A new box of the same looks as the one before must not melt into it.
            let before = self.out.last().and_then(Block::look);
            for depth in std::mem::take(&mut self.fresh) {
                if let Some(f) = look.frames.get_mut(depth)
                    && before
                        .and_then(|b| b.frames.get(depth))
                        .is_some_and(|b| b.same_as(f))
                {
                    f.split = true;
                }
            }
        }
        self.out.push(block);
    }

    /// Takes the block when it shows the same words and links as its source and is a valid block; else the
    /// source stays as it was.
    fn take_or_keep(&mut self, block: Option<Block>, span: (usize, usize), name: &str, at: &At) {
        let source = parse(&self.src[span.0..span.1]);
        if let Some(b) = block
            && validate(std::slice::from_ref(&b), self.ctx).is_ok()
        {
            let made = parse(&render_part(&b, self.ctx));
            if visible_words(&made) == visible_words(&source)
                && link_targets(&made) == link_targets(&source)
            {
                return self.push(b);
            }
        }
        self.keep_span(span, name, at);
    }

    fn keep(&mut self, n: &Node, at: &At) {
        self.keep_span(n.span(), n.name(), at);
    }

    /// Keeps a part of the source as an HTML piece that stands on its own in the mail, with the text values it had.
    fn keep_span(&mut self, (start, end): (usize, usize), name: &str, at: &At) {
        let src = self.src[start..end].trim();
        let table = "<table role=\"presentation\" width=\"100%\" cellpadding=\"0\" cellspacing=\"0\" border=\"0\">";
        let inner = match name {
            "td" | "th" => format!("{table}<tr>{src}</tr></table>"),
            "tr" | "tbody" | "thead" | "tfoot" => format!("{table}{src}</table>"),
            "li" => format!("<ul>{src}</ul>"),
            _ => src.to_string(),
        };
        let ink = &at.ink;
        let mut css = String::new();
        if ink.align == Align::Center {
            css.push_str("text-align:center;");
        }
        if ink.align == Align::Right {
            css.push_str("text-align:right;");
        }
        if ink.size != self.page.size {
            css.push_str(&format!("font-size:{}px;", byte(ink.size)));
        }
        if ink.color != self.page.color
            && let Some(c) = &ink.color
        {
            css.push_str(&format!("color:{c};"));
        }
        // Bare text and inline elements need an element around them.
        let html = if !css.is_empty() {
            format!("<div style=\"{}\">{inner}</div>", css.trim_end_matches(';'))
        } else if name.is_empty() {
            format!("<div>{inner}</div>")
        } else {
            inner
        };
        self.push(Block::Html {
            html,
            look: Look {
                space: Some(0),
                ..Look::default()
            },
        });
    }
}

/// What a kind of block shows without any look: size and line height of its own, and whether it is bold.
#[derive(Clone, Copy)]
struct Kind {
    size: Option<u8>,
    line: Option<u16>,
    bold: bool,
}

const TEXT: Kind = Kind {
    size: None,
    line: None,
    bold: false,
};
const HEADING: Kind = Kind {
    size: Some(26),
    line: Some(130),
    bold: true,
};

/// "09:30 Uhr", "8 - 12 Uhr", "Mo bis Fr": what stands in the left column of a schedule.
fn looks_like_time(s: &str) -> bool {
    let t = s.replace("**", "");
    let t = t.trim();
    t.chars().count() <= 30
        && (t.starts_with(|c: char| c.is_ascii_digit()) && (t.contains(':') || t.contains("Uhr"))
            || ["Mo", "Di", "Mi", "Do", "Fr", "Sa", "So"].iter().any(|d| {
                t.strip_prefix(d).is_some_and(|r| {
                    r.is_empty()
                        || r.starts_with(['.', ' ', ',', '-', '–'])
                        || r.starts_with("ntag")
                        || r.starts_with("enstag")
                        || r.starts_with("ttwoch")
                        || r.starts_with("nnerstag")
                        || r.starts_with("eitag")
                        || r.starts_with("mstag")
                        || r.starts_with("nnabend")
                })
            }))
}

/// Width of an element that can be the card of a mail.
fn card_width(s: &Style) -> Option<f32> {
    ["max-width", "width"]
        .iter()
        .filter_map(|k| s.get(*k))
        .filter(|v| !v.ends_with('%'))
        .filter_map(|v| css::px(v, 16.0))
        .find(|w| (320.0..=900.0).contains(w))
}

/// The first element with this name.
fn find<'n>(nodes: &'n [Node], name: &str) -> Option<&'n Node> {
    nodes.iter().find_map(|n| {
        if n.name() == name {
            Some(n)
        } else {
            find(n.children(), name)
        }
    })
}

/// The picture of an element whose only visible content is one picture (maybe inside a link).
fn only_image(n: &Node) -> Option<&Node> {
    fn imgs<'a>(n: &'a Node, out: &mut Vec<&'a Node>) {
        if n.name() == "img" {
            out.push(n);
        }
        n.children().iter().for_each(|c| imgs(c, out));
    }
    let mut found = Vec::new();
    imgs(n, &mut found);
    let [img] = found[..] else { return None };
    let links = link_targets(std::slice::from_ref(n));
    (visible_words(std::slice::from_ref(n)).is_empty() && links.len() <= 1).then_some(img)
}

/// Target of the link around a picture.
fn enclosing_link(n: &Node, img: &Node) -> Option<String> {
    if n.name() == "a" && has(n.children(), &|c| std::ptr::eq(c, img)) {
        return n.attribute("href").map(|h| h.trim().to_string());
    }
    n.children().iter().find_map(|c| enclosing_link(c, img))
}

/// Text markup of inline nodes: `**bold**`, `*italic*`, `[label](url)`, a line per `<br>`, an empty line between
/// paragraphs. `None` when something in it has no markup (a picture, a hidden part, an unknown character name).
fn inline_lines(nodes: &[&Node]) -> Option<String> {
    let mut raw = String::new();
    for n in nodes {
        inline(n, &mut raw)?;
    }
    let mut out: Vec<String> = Vec::new();
    let mut blank = false;
    for line in raw.split('\n') {
        let line = collapse(line).trim().to_string();
        if line.is_empty() {
            blank = !out.is_empty();
            continue;
        }
        if blank {
            out.push(String::new());
            blank = false;
        }
        out.push(line);
    }
    let text = out.join("\n");
    (!text.trim().is_empty()).then_some(text)
}

fn inline(n: &Node, out: &mut String) -> Option<()> {
    match n {
        Node::Text { text, .. } => {
            if unknown_entity(text) {
                return None;
            }
            out.push_str(&collapse(text));
        }
        Node::Element { .. } if n.hidden() => return None,
        Node::Element { name, children, .. } => match name.as_str() {
            "br" => out.push('\n'),
            "strong" | "b" | "em" | "i" => {
                let mark = if matches!(name.as_str(), "strong" | "b") {
                    "**"
                } else {
                    "*"
                };
                let mut inner = String::new();
                for c in children {
                    inline(c, &mut inner)?;
                }
                let core = inner.trim();
                if core.is_empty() {
                    out.push_str(&inner);
                } else {
                    let lead = &inner[..inner.len() - inner.trim_start().len()];
                    let tail = &inner[inner.trim_end().len()..];
                    out.push_str(&format!("{lead}{mark}{core}{mark}{tail}"));
                }
            }
            "a" => {
                if has(children, &|c| !is_inline(c)) {
                    return None;
                }
                let label = visible_words(children).join(" ");
                match n.attribute("href").map(str::trim).filter(|h| !h.is_empty()) {
                    Some(href) if !label.is_empty() => out.push_str(&format!("[{label}]({href})")),
                    Some(_) => return None,
                    None => out.push_str(&label),
                }
            }
            other if INLINE.contains(&other) => {
                for c in children {
                    inline(c, out)?;
                }
            }
            _ => return None,
        },
    }
    Some(())
}

/// A character name like `&foo;` the reader did not know: the text would show differently after converting.
fn unknown_entity(text: &str) -> bool {
    text.match_indices('&').any(|(i, _)| {
        let rest = &text[i + 1..];
        let name_len = rest
            .find(|c: char| !c.is_ascii_alphanumeric() && c != '#')
            .unwrap_or(rest.len());
        name_len > 0 && rest[name_len..].starts_with(';')
    })
}

/// A list without nesting: one `- ` line per item.
fn list(n: &Node) -> Option<String> {
    let mut lines = Vec::new();
    for li in n.children() {
        match li {
            Node::Text { text, .. } if text.trim().is_empty() => {}
            Node::Element { name, children, .. } if name == "li" => {
                let line = inline_lines(&children.iter().collect::<Vec<_>>())?;
                if line.contains('\n') {
                    return None;
                }
                lines.push(format!("- {line}"));
            }
            _ => return None,
        }
    }
    (!lines.is_empty()).then(|| lines.join("\n"))
}

/// Neighbouring pieces with the same look become one piece, neighbouring paragraphs with the same look one text.
fn merge(blocks: Vec<Block>) -> Vec<Block> {
    let same = |a: &Look, b: &Look| {
        !b.frames.iter().any(|f| f.split)
            && !b.split
            && Look {
                space: None,
                frames: a
                    .frames
                    .iter()
                    .map(|f| Frame {
                        split: false,
                        ..f.clone()
                    })
                    .collect(),
                ..a.clone()
            } == Look {
                space: None,
                ..b.clone()
            }
    };
    let mut out: Vec<Block> = Vec::new();
    for b in blocks {
        match (out.last_mut(), b) {
            (
                Some(Block::Html { html, look }),
                Block::Html {
                    html: next,
                    look: l,
                },
            ) if same(look, &l) => {
                html.push('\n');
                html.push_str(&next);
                look.space = l.space;
            }
            (
                Some(Block::Text { text, align, look }),
                Block::Text {
                    text: next,
                    align: a,
                    look: l,
                },
            ) if *align == a
                && same(look, &l)
                // Inside one text paragraphs stand 16 px apart.
                && look.space.is_none()
                && text.chars().count() + next.chars().count() + 2 <= MAX_TEXT =>
            {
                text.push_str("\n\n");
                text.push_str(&next);
                look.space = l.space;
            }
            (_, b) => out.push(b),
        }
    }
    out
}

pub fn count(blocks: &[Block]) -> Found {
    let mut f = Found::default();
    for b in blocks {
        match b {
            Block::Heading { .. } => f.headings += 1,
            Block::Text { .. } | Block::Note { .. } | Block::Schedule { .. } => f.texts += 1,
            Block::Image { .. } | Block::Columns { .. } => f.images += 1,
            Block::Button { .. } => f.buttons += 1,
            Block::Divider { .. } => f.dividers += 1,
            Block::Html { .. } => f.pieces += 1,
            Block::Spacer { .. }
            | Block::Form { .. }
            | Block::Controls { .. }
            | Block::Others { .. }
            | Block::SendNumbers { .. }
            | Block::Unreachable { .. }
            | Block::Page { .. }
            | Block::Logo { .. }
            | Block::Small { .. } => {}
        }
    }
    f
}

/// "Erkannt: 1 Überschrift, 2 Texte, 1 Knopf. 2 HTML-Stücke bleiben, wie sie waren."
pub fn summary(f: &Found) -> String {
    let part = |n: usize, one: &str, many: &str| match n {
        0 => None,
        1 => Some(format!("1 {one}")),
        n => Some(format!("{n} {many}")),
    };
    let found: Vec<String> = [
        part(f.headings, "Überschrift", "Überschriften"),
        part(f.texts, "Text", "Texte"),
        part(f.images, "Bild", "Bilder"),
        part(f.buttons, "Knopf", "Knöpfe"),
        part(f.dividers, "Trennlinie", "Trennlinien"),
    ]
    .into_iter()
    .flatten()
    .collect();
    let kept = match f.pieces {
        0 => "Nichts bleibt als HTML-Stück.".to_string(),
        1 => "1 HTML-Stück bleibt, wie es war.".to_string(),
        n => format!("{n} HTML-Stücke bleiben, wie sie waren."),
    };
    format!("Erkannt: {}. {kept}", found.join(", "))
}

/// The answer for the administration and the assistant: blocks, what was found, and the mail built from them.
pub fn answer(conversion: &Conversion, ctx: &Context) -> serde_json::Value {
    serde_json::json!({
        "blocks": conversion.blocks,
        "found": conversion.found,
        "summary": summary(&conversion.found),
        "html": render_html(&conversion.blocks, ctx),
    })
}

pub enum ConvertError {
    Store(StoreError),
    /// Nothing to convert; the message is for people.
    Refused(String),
}

impl From<StoreError> for ConvertError {
    fn from(e: StoreError) -> Self {
        ConvertError::Store(e)
    }
}

impl Store {
    /// The context a customer's mail is converted with.
    pub async fn convert_context(
        &self,
        html: &str,
        public_url: &str,
    ) -> Result<Context, StoreError> {
        // The pictures of "Medien" the mail shows, found by their unguessable token.
        let media: Vec<(u64, String)> =
            sqlx::query_as("SELECT id, token FROM media WHERE customer_id = ?")
                .bind(self.mandant())
                .fetch_all(self.pool())
                .await?;
        let shown: Vec<Block> = media
            .into_iter()
            .filter(|(_, token)| html.contains(token.as_str()))
            .map(|(media, _)| Block::Image {
                media,
                embed: false,
                link: String::new(),
                align: Align::Left,
                width: Default::default(),
                look: Default::default(),
            })
            .collect();
        self.mail_context(&shown, public_url).await
    }

    /// Converts the HTML of a draft (for the assistant). Saving keeps the pasted mail as an earlier version, keeps
    /// subject and text version and replaces the HTML with the one built from the blocks.
    pub async fn convert_campaign(
        &self,
        id: u64,
        save: bool,
        public_url: &str,
    ) -> Result<(Conversion, Context), ConvertError> {
        let c = self.campaign(id).await?;
        if c.status != "draft" && c.status != "paused" {
            return Err(ConvertError::Refused(
                "Umwandeln geht nur bei Entwürfen und angehaltenen Newslettern.".into(),
            ));
        }
        if self.campaign_blocks(id).await?.0.is_some() {
            return Err(ConvertError::Refused(
                "Dieser Entwurf besteht schon aus Bausteinen.".into(),
            ));
        }
        let Some(html) = c.body_html.as_deref().filter(|h| !h.trim().is_empty()) else {
            return Err(ConvertError::Refused(
                "Dieser Entwurf hat kein HTML, nur Text; es gibt nichts umzuwandeln.".into(),
            ));
        };
        let ctx = self.convert_context(html, public_url).await?;
        let conversion = convert(html, &ctx).map_err(ConvertError::Refused)?;
        if save {
            let blocks = serde_json::to_string(&conversion.blocks).expect("blocks serialize");
            let after = render_html(&conversion.blocks, &ctx);
            // The pasted mail stays among the earlier versions.
            self.keep_version(
                id,
                crate::draft_versions::Reason::Convert,
                chrono::Utc::now(),
            )
            .await?;
            self.update_campaign(id, &c.subject, &c.body_text, Some(&after))
                .await?;
            self.set_campaign_blocks(id, Some(&blocks), true).await?;
        }
        Ok((conversion, ctx))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mail_blocks::ImageRef;

    const MAILCHIMP: &str = include_str!("../tests/fixtures/mail_convert/mailchimp-practice.html");

    fn ctx() -> Context {
        let mut c = Context::new("#0054a3");
        c.images.insert(
            7,
            ImageRef {
                link: "https://newsletter.example.test/media/bild-vom-wartezimmer.jpg".into(),
                token: "bild-vom-wartezimmer".into(),
                alt: "Wartezimmer der Beispielpraxis".into(),
                width: 1200,
                height: 800,
                mime: "image/jpeg".into(),
                bytes: 120_000,
            },
        );
        c
    }

    /// What was read, without "Aussehen der Mail" which every converted mail starts with.
    fn read(html: &str, c: &Context) -> Conversion {
        let mut conv = convert(html, c).unwrap();
        assert!(
            matches!(conv.blocks[0], Block::Page { .. }),
            "{:?}",
            conv.blocks
        );
        conv.blocks.remove(0);
        conv
    }

    fn kinds(blocks: &[Block]) -> Vec<&'static str> {
        blocks.iter().map(Block::label).collect()
    }

    /// A block without its looks: what it says and where it leads.
    fn bare(b: &Block) -> Block {
        let mut b = b.clone();
        if let Some(look) = b.look_mut() {
            *look = Look::default();
        }
        if let Block::Button {
            fill,
            radius,
            padding,
            ..
        } = &mut b
        {
            (*fill, *radius, *padding) = (None, None, None);
        }
        b
    }

    /// The mail a reader gets shows the same words and links as the pasted one.
    fn same_words_and_links(before: &str, blocks: &[Block], c: &Context) {
        let after = render_html(blocks, c);
        let (b, a) = (parse(before), parse(&after));
        assert_eq!(visible_words(&a), visible_words(&b));
        assert_eq!(link_targets(&a), link_targets(&b));
    }

    #[test]
    fn mailchimp_mail_becomes_heading_text_divider_button_and_pieces() {
        let c = ctx();
        let conv = read(MAILCHIMP, &c);
        assert_eq!(
            kinds(&conv.blocks),
            [
                "HTML-Stück",
                "Überschrift",
                "Text",
                "Text",
                "Trennlinie",
                "Knopf",
                "HTML-Stück",
                "Text",
                "HTML-Stück"
            ]
        );
        assert_eq!(
            bare(&conv.blocks[1]),
            Block::Heading {
                text: "Neuigkeiten aus der Beispielpraxis".into(),
                align: Align::Left,
                look: Default::default(),
            }
        );
        assert_eq!(
            bare(&conv.blocks[2]),
            Block::Text {
                text: "Liebe Patientinnen und Patienten,\nzwischen den Jahren sind wir für Sie da. Die \
                       **Sprechzeiten** finden Sie [auf unserer Seite](https://beispielpraxis.example.test/zeiten)."
                    .into(),
                align: Align::Left, look: Default::default(),}
        );
        assert_eq!(
            bare(&conv.blocks[3]),
            Block::Text {
                text: "- Mo bis Mi: 8 bis 12 Uhr\n- Do: geschlossen\n\nHerzliche Grüße\n*Ihr Praxisteam*"
                    .into(),
                align: Align::Left, look: Default::default(),}
        );
        assert_eq!(
            bare(&conv.blocks[5]),
            Block::Button {
                label: "Termin online buchen".into(),
                url: "https://beispielpraxis.example.test/termin".into(),
                align: Align::Center,
                fill: Default::default(),
                radius: Default::default(),
                padding: Default::default(),
                look: Default::default(),
            }
        );
        // The hidden preview text and the logo stay as they were, in one piece.
        let Block::Html { html, .. } = &conv.blocks[0] else {
            panic!()
        };
        assert!(html.contains("mcnPreviewText"));
        assert!(
            html.contains("src=\"https://mcusercontent.example.test/beispielpraxis/logo.png\"")
        );
        // The foreign picture next to text (its caption is a block beside it) and the footer with Mailchimp's own
        // links stay HTML.
        let Block::Html { html, .. } = &conv.blocks[6] else {
            panic!()
        };
        assert!(html.contains("wartezimmer.jpg"));
        assert_eq!(conv.blocks[7].look().unwrap().column, Some(2));
        let Block::Html { html, .. } = &conv.blocks[8] else {
            panic!()
        };
        assert!(html.contains("*|UNSUB|*"));
        assert_eq!(
            conv.found,
            Found {
                headings: 1,
                texts: 3,
                images: 0,
                buttons: 1,
                dividers: 1,
                pieces: 3
            }
        );
        same_words_and_links(MAILCHIMP, &conv.blocks, &c);
        assert!(crate::mail_blocks::validate(&conv.blocks, &c).is_ok());
    }

    #[test]
    fn image_from_medien_becomes_an_image_block_with_its_link() {
        let c = ctx();
        let html = "<body><table><tr><td align=\"center\">\
                    <a href=\"https://beispielpraxis.example.test/rundgang\">\
                    <img src=\"https://news.beispielpraxis.example.test/media/bild-vom-wartezimmer.jpg\" alt=\"x\"></a>\
                    </td></tr></table><p>Bis bald!</p></body>";
        let conv = read(html, &c);
        assert_eq!(
            bare(&conv.blocks[0]),
            Block::Image {
                media: 7,
                embed: false,
                link: "https://beispielpraxis.example.test/rundgang".into(),
                align: Align::Center,
                width: Default::default(),
                look: Default::default(),
            }
        );
        assert_eq!(conv.found.images, 1);
        same_words_and_links(html, &conv.blocks, &c);
    }

    #[test]
    fn text_that_would_read_as_markup_stays_as_it_was() {
        let c = ctx();
        let html = "<p>Rabatt: 5 * 3 *netto* und [Info](https://example.test/x)</p><p>Normal</p>";
        let conv = read(html, &c);
        assert_eq!(kinds(&conv.blocks), ["HTML-Stück", "Text"]);
        same_words_and_links(html, &conv.blocks, &c);
    }

    #[test]
    fn centred_text_and_unknown_entities() {
        let c = ctx();
        let html = "<div style=\"text-align: center\"><h2>Hallo</h2><p>Gr&uuml;&szlig;e &ndash; Team</p></div>\
                    <p>Seltsam &foo; bleibt</p>";
        let conv = read(html, &c);
        assert_eq!(
            [bare(&conv.blocks[0]), bare(&conv.blocks[1])],
            [
                Block::Heading {
                    text: "Hallo".into(),
                    align: Align::Center,
                    look: Default::default(),
                },
                Block::Text {
                    text: "Grüße – Team".into(),
                    align: Align::Center,
                    look: Default::default(),
                }
            ]
        );
        assert_eq!(kinds(&conv.blocks)[2], "HTML-Stück");
    }

    #[test]
    fn new_mailchimp_builder_keeps_columns_and_recognises_the_rest() {
        let c = ctx();
        let html = include_str!("../tests/fixtures/mail_convert/mailchimp-new-builder.html");
        let conv = read(html, &c);
        assert_eq!(
            kinds(&conv.blocks),
            [
                "HTML-Stück",
                "Überschrift",
                "Text",
                "Text",
                "HTML-Stück",
                "Trennlinie",
                "Knopf",
                "Text",
                "Text",
                "Text",
                "Text"
            ]
        );
        assert_eq!(
            bare(&conv.blocks[6]),
            Block::Button {
                label: "Impftermin buchen".into(),
                url: "https://beispielpraxis.example.test/impfung".into(),
                align: Align::Center,
                fill: Default::default(),
                radius: Default::default(),
                padding: Default::default(),
                look: Default::default(),
            }
        );
        let columns: Vec<_> = conv.blocks[7..9]
            .iter()
            .map(|b| b.look().unwrap().column)
            .collect();
        assert_eq!(columns, [Some(1), Some(2)]);
        let Block::Text { align, .. } = &conv.blocks[10] else {
            panic!()
        };
        assert_eq!(*align, Align::Center);
        // The preview line of the inbox stays.
        assert!(render_html(&conv.blocks, &c).contains("ein neues Gesicht im Team"));
        same_words_and_links(html, &conv.blocks, &c);
    }

    #[test]
    fn summary_names_what_was_found() {
        let f = Found {
            headings: 1,
            texts: 2,
            buttons: 1,
            pieces: 1,
            ..Found::default()
        };
        assert_eq!(
            summary(&f),
            "Erkannt: 1 Überschrift, 2 Texte, 1 Knopf. 1 HTML-Stück bleibt, wie es war."
        );
    }

    #[test]
    fn nothing_to_convert_is_an_error() {
        assert!(convert("", &ctx()).is_err());
        assert!(
            convert(
                "<html><head><title>x</title></head><body> </body></html>",
                &ctx()
            )
            .is_err()
        );
    }
}
