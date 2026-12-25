//! Converting a pasted mail (HTML from Mailchimp or another program) into blocks. The usual parts become blocks
//! (heading, text, image from "Medien", button, divider); what is not recognised for sure stays an HTML piece, as
//! it was. Every block is checked against its source: same words, same links, else it stays an HTML piece. Nothing
//! is saved here; the caller shows the result next to the mail and saves it only when the person takes it.

use crate::html_read::{Node, collapse, link_targets, parse, visible_words};
use crate::mail_blocks::{
    Align, Block, Context, MAX_BLOCKS, MAX_TEXT, render_html, render_part, validate,
};
use crate::store::{Store, StoreError};
use serde::Serialize;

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
    let body = find_body(&nodes).unwrap_or(&nodes);
    let mut w = Walker {
        src: html,
        ctx,
        out: Vec::new(),
    };
    w.container(body, Align::Left);
    let blocks = merge(w.out);
    let found = count(&blocks);
    if found
        == (Found {
            pieces: found.pieces,
            ..Found::default()
        })
    {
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

fn find_body(nodes: &[Node]) -> Option<&[Node]> {
    nodes.iter().find_map(|n| match n {
        Node::Element { name, children, .. } if name == "body" => Some(children.as_slice()),
        Node::Element { children, .. } => find_body(children),
        Node::Text { .. } => None,
    })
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

fn style_of(n: &Node) -> String {
    n.attribute("style")
        .unwrap_or_default()
        .to_ascii_lowercase()
        .replace(char::is_whitespace, "")
}

/// Alignment set on this element, if any (`align` of a table places the table, not its text).
fn align_of(n: &Node) -> Option<Align> {
    let style = style_of(n);
    if style.contains("text-align:center") {
        return Some(Align::Center);
    }
    if style.contains("text-align:left") || style.contains("text-align:right") {
        return Some(Align::Left);
    }
    if n.name() == "table" {
        return None;
    }
    match n.attribute("align").map(str::to_ascii_lowercase).as_deref() {
        Some("center") => Some(Align::Center),
        Some("left" | "right") => Some(Align::Left),
        _ => None,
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

/// A link styled as a button: own background or padding, a button class, or a coloured cell around it.
fn button_look(n: &Node, a: &Node) -> bool {
    let class = a
        .attribute("class")
        .unwrap_or_default()
        .to_ascii_lowercase();
    let style = style_of(a);
    let coloured =
        |c: &Node| c.attribute("bgcolor").is_some() || style_of(c).contains("background");
    class.contains("button")
        || class.contains("btn")
        || style.contains("background")
        || (style.contains("padding") && style.contains("display:inline-block"))
        || coloured(n)
        || has(n.children(), &|c| {
            coloured(c) && has(std::slice::from_ref(c), &|x| std::ptr::eq(x, a))
        })
}

/// Alignment on the way from an element down to one of its descendants.
fn align_towards(n: &Node, target: &Node, inherited: Align) -> Align {
    fn path<'a>(n: &'a Node, target: &Node, out: &mut Vec<&'a Node>) -> bool {
        if std::ptr::eq(n, target) {
            return true;
        }
        for c in n.children() {
            if path(c, target, out) {
                out.push(n);
                return true;
            }
        }
        false
    }
    let mut way = Vec::new();
    path(n, target, &mut way);
    // `way` runs from the target's parent up to `n`; the nearest setting wins.
    way.iter().find_map(|x| align_of(x)).unwrap_or(inherited)
}

struct Walker<'a> {
    src: &'a str,
    ctx: &'a Context,
    out: Vec<Block>,
}

impl Walker<'_> {
    fn container(&mut self, nodes: &[Node], align: Align) {
        let mut run: Vec<&Node> = Vec::new();
        for n in nodes {
            if is_inline(n) && n.name() != "img" {
                run.push(n);
                continue;
            }
            self.flush(&mut run, align);
            self.element(n, align);
        }
        self.flush(&mut run, align);
    }

    /// A run of text and inline elements: a button, a text, or kept as it was.
    fn flush(&mut self, run: &mut Vec<&Node>, align: Align) {
        let nodes: Vec<&Node> = std::mem::take(run);
        let first = nodes.iter().position(|n| has_content(n));
        let last = nodes.iter().rposition(|n| has_content(n));
        let (Some(first), Some(last)) = (first, last) else {
            return;
        };
        let nodes = &nodes[first..=last];
        if let [a] = nodes
            && a.name() == "a"
            && let Some(link) = only_link(a)
            && button_look(a, link)
        {
            return self.button(a, link, align);
        }
        let text = inline_lines(nodes);
        let block = text.map(|text| Block::Text { text, align });
        let span = (nodes[0].span().0, nodes[nodes.len() - 1].span().1);
        self.take_or_keep(block, span, None, align);
    }

    fn element(&mut self, n: &Node, inherited: Align) {
        let Node::Element { name, children, .. } = n else {
            return;
        };
        if SKIP.contains(&name.as_str()) {
            return;
        }
        if n.hidden() || KEEP.contains(&name.as_str()) {
            return self.keep(n, inherited);
        }
        // Mail programs start each table on the left again, whatever the cell around it says.
        let inherited = if name == "table" {
            Align::Left
        } else {
            inherited
        };
        let align = align_of(n).unwrap_or(inherited);
        match name.as_str() {
            "hr" => return self.out.push(Block::Divider),
            "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
                let block = inline_lines(&children.iter().collect::<Vec<_>>())
                    .map(|text| Block::Heading { text, align });
                return self.take_or_keep(block, n.span(), Some(n), align);
            }
            "p" if children.iter().all(is_inline) => {
                let block = inline_lines(&children.iter().collect::<Vec<_>>())
                    .map(|text| Block::Text { text, align });
                return self.take_or_keep(block, n.span(), Some(n), align);
            }
            "ul" => {
                let block = list(n).map(|text| Block::Text { text, align });
                return self.take_or_keep(block, n.span(), Some(n), align);
            }
            "img" => return self.image(n, n, None, align),
            _ => {}
        }
        if !has_content(n) {
            // Empty: a spacer, or a line drawn with a border.
            if has(std::slice::from_ref(n), &|c| {
                let s = style_of(c);
                ["border-top", "border-bottom"].iter().any(|side| {
                    s.contains(side)
                        && ![":0", ":none", "-width:0", "-style:none"]
                            .iter()
                            .any(|off| s.contains(&format!("{side}{off}")))
                })
            }) {
                self.out.push(Block::Divider);
            }
            return;
        }
        if let Some(img) = only_image(n) {
            let link = enclosing_link(n, img);
            return self.image(n, img, link, align_towards(n, img, align));
        }
        if let Some(a) = only_link(n)
            && button_look(n, a)
        {
            return self.button(n, a, align_towards(n, a, align));
        }
        if name == "tr" && children.iter().filter(|c| has_content(c)).count() > 1 {
            // Columns side by side: no block for that yet.
            return self.keep(n, align);
        }
        self.container(children, align);
    }

    fn button(&mut self, n: &Node, a: &Node, align: Align) {
        let label = visible_words(std::slice::from_ref(a)).join(" ");
        let url = a.attribute("href").unwrap_or_default().trim().to_string();
        let block = Block::Button { label, url, align };
        self.take_or_keep(Some(block), n.span(), Some(n), align);
    }

    fn image(&mut self, n: &Node, img: &Node, link: Option<String>, align: Align) {
        let src = img.attribute("src").unwrap_or_default().trim();
        let media = self
            .ctx
            .images
            .iter()
            .filter(|(_, r)| src == r.link || (!r.token.is_empty() && src.contains(&r.token)))
            .map(|(id, _)| *id)
            .min();
        let block = media.map(|media| Block::Image {
            media,
            embed: src.starts_with("cid:"),
            link: link.unwrap_or_default(),
            align,
        });
        self.take_or_keep(block, n.span(), Some(n), align);
    }

    /// Takes the block when it shows the same words and links as its source and is a valid block; else the
    /// source stays as it was.
    fn take_or_keep(
        &mut self,
        block: Option<Block>,
        span: (usize, usize),
        node: Option<&Node>,
        align: Align,
    ) {
        let source = parse(&self.src[span.0..span.1]);
        if let Some(b) = block
            && validate(std::slice::from_ref(&b), self.ctx).is_ok()
        {
            let made = parse(&render_part(&b, self.ctx));
            if visible_words(&made) == visible_words(&source)
                && link_targets(&made) == link_targets(&source)
            {
                return self.out.push(b);
            }
        }
        match node {
            Some(n) => self.keep(n, align),
            None => self.keep_span(span, "", align),
        }
    }

    fn keep(&mut self, n: &Node, align: Align) {
        self.keep_span(n.span(), n.name(), align);
    }

    /// Keeps a part of the source as an HTML piece that stands on its own in the mail.
    fn keep_span(&mut self, (start, end): (usize, usize), name: &str, align: Align) {
        let src = self.src[start..end].trim();
        let table = "<table role=\"presentation\" width=\"100%\" cellpadding=\"0\" cellspacing=\"0\" border=\"0\">";
        let html = match name {
            "td" | "th" => format!("{table}<tr>{src}</tr></table>"),
            "tr" | "tbody" | "thead" | "tfoot" => format!("{table}{src}</table>"),
            "li" => format!("<ul>{src}</ul>"),
            "img" | "a" | "" if align == Align::Center => {
                format!("<div style=\"text-align:center\">{src}</div>")
            }
            "" => format!("<div>{src}</div>"),
            _ => src.to_string(),
        };
        self.out.push(Block::Html { html });
    }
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

/// Neighbouring pieces become one piece, neighbouring texts with the same alignment one text.
fn merge(blocks: Vec<Block>) -> Vec<Block> {
    let mut out: Vec<Block> = Vec::new();
    for b in blocks {
        match (out.last_mut(), b) {
            (Some(Block::Html { html }), Block::Html { html: next }) => {
                html.push('\n');
                html.push_str(&next);
            }
            (
                Some(Block::Text { text, align }),
                Block::Text {
                    text: next,
                    align: a,
                },
            ) if *align == a && text.chars().count() + next.chars().count() + 2 <= MAX_TEXT => {
                text.push_str("\n\n");
                text.push_str(&next);
            }
            (_, b) => out.push(b),
        }
    }
    out
}

fn count(blocks: &[Block]) -> Found {
    let mut f = Found::default();
    for b in blocks {
        match b {
            Block::Heading { .. } => f.headings += 1,
            Block::Text { .. } | Block::Note { .. } => f.texts += 1,
            Block::Image { .. } | Block::Columns { .. } => f.images += 1,
            Block::Button { .. } => f.buttons += 1,
            Block::Divider => f.dividers += 1,
            Block::Html { .. } => f.pieces += 1,
            Block::Spacer { .. } | Block::Form { .. } => {}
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

    fn kinds(blocks: &[Block]) -> Vec<&'static str> {
        blocks.iter().map(Block::label).collect()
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
        let conv = convert(MAILCHIMP, &c).unwrap();
        assert_eq!(
            kinds(&conv.blocks),
            [
                "HTML-Stück",
                "Überschrift",
                "Text",
                "Trennlinie",
                "Knopf",
                "HTML-Stück"
            ]
        );
        assert_eq!(
            conv.blocks[1],
            Block::Heading {
                text: "Neuigkeiten aus der Beispielpraxis".into(),
                align: Align::Left
            }
        );
        assert_eq!(
            conv.blocks[2],
            Block::Text {
                text: "Liebe Patientinnen und Patienten,\nzwischen den Jahren sind wir für Sie da. Die \
                       **Sprechzeiten** finden Sie [auf unserer Seite](https://beispielpraxis.example.test/zeiten).\
                       \n\n- Mo bis Mi: 8 bis 12 Uhr\n- Do: geschlossen\n\nHerzliche Grüße\n*Ihr Praxisteam*"
                    .into(),
                align: Align::Left
            }
        );
        assert_eq!(
            conv.blocks[4],
            Block::Button {
                label: "Termin online buchen".into(),
                url: "https://beispielpraxis.example.test/termin".into(),
                align: Align::Center
            }
        );
        // The hidden preview text and the logo stay as they were, in one piece.
        let Block::Html { html } = &conv.blocks[0] else {
            panic!()
        };
        assert!(html.contains("mcnPreviewText"));
        assert!(
            html.contains("src=\"https://mcusercontent.example.test/beispielpraxis/logo.png\"")
        );
        // Image next to text and the footer with Mailchimp's own links stay HTML.
        let Block::Html { html } = &conv.blocks[5] else {
            panic!()
        };
        assert!(html.contains("wartezimmer.jpg"));
        assert!(html.contains("*|UNSUB|*"));
        assert_eq!(
            conv.found,
            Found {
                headings: 1,
                texts: 1,
                images: 0,
                buttons: 1,
                dividers: 1,
                pieces: 2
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
        let conv = convert(html, &c).unwrap();
        assert_eq!(
            conv.blocks[0],
            Block::Image {
                media: 7,
                embed: false,
                link: "https://beispielpraxis.example.test/rundgang".into(),
                align: Align::Center
            }
        );
        assert_eq!(conv.found.images, 1);
        same_words_and_links(html, &conv.blocks, &c);
    }

    #[test]
    fn text_that_would_read_as_markup_stays_as_it_was() {
        let c = ctx();
        let html = "<p>Rabatt: 5 * 3 *netto* und [Info](https://example.test/x)</p><p>Normal</p>";
        let conv = convert(html, &c).unwrap();
        assert_eq!(kinds(&conv.blocks), ["HTML-Stück", "Text"]);
        same_words_and_links(html, &conv.blocks, &c);
    }

    #[test]
    fn centred_text_and_unknown_entities() {
        let c = ctx();
        let html = "<div style=\"text-align: center\"><h2>Hallo</h2><p>Gr&uuml;&szlig;e &ndash; Team</p></div>\
                    <p>Seltsam &foo; bleibt</p>";
        let conv = convert(html, &c).unwrap();
        assert_eq!(
            conv.blocks[..2],
            [
                Block::Heading {
                    text: "Hallo".into(),
                    align: Align::Center
                },
                Block::Text {
                    text: "Grüße – Team".into(),
                    align: Align::Center
                }
            ]
        );
        assert_eq!(kinds(&conv.blocks)[2], "HTML-Stück");
    }

    #[test]
    fn new_mailchimp_builder_keeps_columns_and_recognises_the_rest() {
        let c = ctx();
        let html = include_str!("../tests/fixtures/mail_convert/mailchimp-new-builder.html");
        let conv = convert(html, &c).unwrap();
        assert_eq!(
            kinds(&conv.blocks),
            [
                "HTML-Stück",
                "Überschrift",
                "Text",
                "HTML-Stück",
                "Trennlinie",
                "Knopf",
                "HTML-Stück",
                "Text"
            ]
        );
        assert_eq!(
            conv.blocks[2],
            Block::Text {
                text: "Grippeimpfungen sind noch bis zum 23. Dezember möglich. Bitte bringen Sie Ihren \
                       Impfpass mit.\n\nFragen? Schreiben Sie an \
                       [praxis@beispielpraxis.example.test](mailto:praxis@beispielpraxis.example.test)."
                    .into(),
                align: Align::Left
            }
        );
        assert_eq!(
            conv.blocks[5],
            Block::Button {
                label: "Impftermin buchen".into(),
                url: "https://beispielpraxis.example.test/impfung".into(),
                align: Align::Center
            }
        );
        let Block::Text { align, .. } = &conv.blocks[7] else {
            panic!()
        };
        assert_eq!(*align, Align::Center);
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
