//! A small, forgiving reader for mail HTML. It never fails: broken markup ends up as text or is dropped.
//! Used by the spam check (tags one by one) and by converting a pasted mail into blocks (as a tree).

pub type Attributes = Vec<(String, String)>;

/// Named characters besides `&amp;` and friends: Latin-1 and typography, as mail programs write them.
const NAMED: &[(&str, char)] = &[
    ("AElig", '\u{c6}'),
    ("Aacute", '\u{c1}'),
    ("Acirc", '\u{c2}'),
    ("Agrave", '\u{c0}'),
    ("Aring", '\u{c5}'),
    ("Atilde", '\u{c3}'),
    ("Auml", '\u{c4}'),
    ("Ccedil", '\u{c7}'),
    ("Dagger", '\u{2021}'),
    ("ETH", '\u{d0}'),
    ("Eacute", '\u{c9}'),
    ("Ecirc", '\u{ca}'),
    ("Egrave", '\u{c8}'),
    ("Euml", '\u{cb}'),
    ("Iacute", '\u{cd}'),
    ("Icirc", '\u{ce}'),
    ("Igrave", '\u{cc}'),
    ("Iuml", '\u{cf}'),
    ("Ntilde", '\u{d1}'),
    ("OElig", '\u{152}'),
    ("Oacute", '\u{d3}'),
    ("Ocirc", '\u{d4}'),
    ("Ograve", '\u{d2}'),
    ("Oslash", '\u{d8}'),
    ("Otilde", '\u{d5}'),
    ("Ouml", '\u{d6}'),
    ("Prime", '\u{2033}'),
    ("Scaron", '\u{160}'),
    ("THORN", '\u{de}'),
    ("Uacute", '\u{da}'),
    ("Ucirc", '\u{db}'),
    ("Ugrave", '\u{d9}'),
    ("Uuml", '\u{dc}'),
    ("Yacute", '\u{dd}'),
    ("Yuml", '\u{178}'),
    ("aacute", '\u{e1}'),
    ("acirc", '\u{e2}'),
    ("acute", '\u{b4}'),
    ("aelig", '\u{e6}'),
    ("agrave", '\u{e0}'),
    ("aring", '\u{e5}'),
    ("atilde", '\u{e3}'),
    ("auml", '\u{e4}'),
    ("bdquo", '\u{201e}'),
    ("brvbar", '\u{a6}'),
    ("bull", '\u{2022}'),
    ("ccedil", '\u{e7}'),
    ("cedil", '\u{b8}'),
    ("cent", '\u{a2}'),
    ("check", '\u{2713}'),
    ("circ", '\u{2c6}'),
    ("copy", '\u{a9}'),
    ("curren", '\u{a4}'),
    ("dagger", '\u{2020}'),
    ("darr", '\u{2193}'),
    ("deg", '\u{b0}'),
    ("divide", '\u{f7}'),
    ("eacute", '\u{e9}'),
    ("ecirc", '\u{ea}'),
    ("egrave", '\u{e8}'),
    ("emsp", '\u{2003}'),
    ("ensp", '\u{2002}'),
    ("eth", '\u{f0}'),
    ("euml", '\u{eb}'),
    ("euro", '\u{20ac}'),
    ("fnof", '\u{192}'),
    ("frac12", '\u{bd}'),
    ("frac14", '\u{bc}'),
    ("frac34", '\u{be}'),
    ("harr", '\u{2194}'),
    ("hearts", '\u{2665}'),
    ("hellip", '\u{2026}'),
    ("iacute", '\u{ed}'),
    ("icirc", '\u{ee}'),
    ("iexcl", '\u{a1}'),
    ("igrave", '\u{ec}'),
    ("iquest", '\u{bf}'),
    ("iuml", '\u{ef}'),
    ("laquo", '\u{ab}'),
    ("larr", '\u{2190}'),
    ("ldquo", '\u{201c}'),
    ("lrm", '\u{200e}'),
    ("lsaquo", '\u{2039}'),
    ("lsquo", '\u{2018}'),
    ("macr", '\u{af}'),
    ("mdash", '\u{2014}'),
    ("micro", '\u{b5}'),
    ("middot", '\u{b7}'),
    ("minus", '\u{2212}'),
    ("nbsp", '\u{a0}'),
    ("ndash", '\u{2013}'),
    ("not", '\u{ac}'),
    ("ntilde", '\u{f1}'),
    ("oacute", '\u{f3}'),
    ("ocirc", '\u{f4}'),
    ("oelig", '\u{153}'),
    ("ograve", '\u{f2}'),
    ("ordf", '\u{aa}'),
    ("ordm", '\u{ba}'),
    ("oslash", '\u{f8}'),
    ("otilde", '\u{f5}'),
    ("ouml", '\u{f6}'),
    ("para", '\u{b6}'),
    ("permil", '\u{2030}'),
    ("plusmn", '\u{b1}'),
    ("pound", '\u{a3}'),
    ("prime", '\u{2032}'),
    ("raquo", '\u{bb}'),
    ("rarr", '\u{2192}'),
    ("rdquo", '\u{201d}'),
    ("reg", '\u{ae}'),
    ("rlm", '\u{200f}'),
    ("rsaquo", '\u{203a}'),
    ("rsquo", '\u{2019}'),
    ("sbquo", '\u{201a}'),
    ("scaron", '\u{161}'),
    ("sect", '\u{a7}'),
    ("shy", '\u{ad}'),
    ("sup1", '\u{b9}'),
    ("sup2", '\u{b2}'),
    ("sup3", '\u{b3}'),
    ("szlig", '\u{df}'),
    ("thinsp", '\u{2009}'),
    ("thorn", '\u{fe}'),
    ("tilde", '\u{2dc}'),
    ("times", '\u{d7}'),
    ("trade", '\u{2122}'),
    ("uacute", '\u{fa}'),
    ("uarr", '\u{2191}'),
    ("ucirc", '\u{fb}'),
    ("ugrave", '\u{f9}'),
    ("uml", '\u{a8}'),
    ("uuml", '\u{fc}'),
    ("yacute", '\u{fd}'),
    ("yen", '\u{a5}'),
    ("yuml", '\u{ff}'),
    ("zwj", '\u{200d}'),
    ("zwnj", '\u{200c}'),
];

/// Reads one tag after its `<`: name (closing tags keep the `/`), attributes and what follows the `>`.
pub fn read_tag(s: &str) -> (String, Attributes, &str) {
    let space = |c: char| c.is_whitespace();
    let name_end = s
        .char_indices()
        .find(|&(i, c)| space(c) || c == '>' || (c == '/' && i > 0))
        .map_or(s.len(), |(i, _)| i);
    let name = s[..name_end].to_ascii_lowercase();
    let mut rest = &s[name_end..];
    let mut attributes = Vec::new();
    loop {
        rest = rest.trim_start_matches(|c: char| space(c) || c == '/');
        if rest.is_empty() {
            return (name, attributes, rest);
        }
        if let Some(after) = rest.strip_prefix('>') {
            return (name, attributes, after);
        }
        // A stray `=` or quote is part of the attribute name, so every round consumes something.
        let first = rest.chars().next().map_or(0, char::len_utf8);
        let end = rest[first..]
            .find(|c: char| space(c) || c == '=' || c == '>' || c == '/')
            .map_or(rest.len(), |i| i + first);
        let key = rest[..end].to_ascii_lowercase();
        rest = rest[end..].trim_start();
        let mut value = "";
        if let Some(after) = rest.strip_prefix('=') {
            let after = after.trim_start();
            match after.chars().next() {
                Some(q @ ('"' | '\'')) => {
                    let inner = &after[1..];
                    let end = inner.find(q).unwrap_or(inner.len());
                    value = &inner[..end];
                    rest = inner.get(end + 1..).unwrap_or_default();
                }
                _ => {
                    let end = after
                        .find(|c: char| space(c) || c == '>')
                        .unwrap_or(after.len());
                    value = &after[..end];
                    rest = &after[end..];
                }
            }
        }
        attributes.push((key, decode(value)));
    }
}

/// Character references: the basic ones, numeric ones and the names in `NAMED`.
pub fn decode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        // Only the next few bytes: a text full of `&` must not be searched to its end each time.
        let decoded = rest.bytes().take(9).position(|b| b == b';').and_then(|e| {
            let c = match &rest[1..e] {
                "amp" => Some('&'),
                "lt" => Some('<'),
                "gt" => Some('>'),
                "quot" => Some('"'),
                "apos" => Some('\''),
                "nbsp" => Some(' '),
                n if !n.starts_with('#') => NAMED.iter().find(|(k, _)| *k == n).map(|(_, c)| *c),
                n => n
                    .strip_prefix('#')
                    .and_then(|n| match n.strip_prefix(['x', 'X']) {
                        Some(hex) => u32::from_str_radix(hex, 16).ok(),
                        None => n.parse().ok(),
                    })
                    .and_then(char::from_u32),
            };
            c.map(|c| (c, e))
        });
        match decoded {
            Some((c, e)) => {
                out.push(c);
                rest = &rest[e + 1..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

/// One node of the tree. `start..end` is where it stands in the source, so a part can be copied as it was.
#[derive(Debug, Clone, PartialEq)]
pub enum Node {
    Element {
        name: String,
        attributes: Attributes,
        children: Vec<Node>,
        start: usize,
        end: usize,
    },
    /// Text with character references decoded; whitespace is kept as it was.
    Text {
        text: String,
        start: usize,
        end: usize,
    },
}

impl Node {
    pub fn span(&self) -> (usize, usize) {
        match self {
            Node::Element { start, end, .. } | Node::Text { start, end, .. } => (*start, *end),
        }
    }

    /// Element name, empty for text.
    pub fn name(&self) -> &str {
        match self {
            Node::Element { name, .. } => name,
            Node::Text { .. } => "",
        }
    }

    pub fn attribute(&self, wanted: &str) -> Option<&str> {
        match self {
            Node::Element { attributes, .. } => attributes
                .iter()
                .find(|(n, _)| n == wanted)
                .map(|(_, v)| v.as_str()),
            Node::Text { .. } => None,
        }
    }

    pub fn children(&self) -> &[Node] {
        match self {
            Node::Element { children, .. } => children,
            Node::Text { .. } => &[],
        }
    }

    /// Hidden with `display:none` (a preview text, for example).
    pub fn hidden(&self) -> bool {
        self.attribute("style").is_some_and(|s| {
            s.to_ascii_lowercase()
                .replace(char::is_whitespace, "")
                .contains("display:none")
        })
    }
}

/// Elements without content or end tag.
const VOID: &[&str] = &[
    "area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "source", "track",
    "wbr",
];
/// Elements whose content is not markup.
const RAW: &[&str] = &["script", "style", "title", "textarea"];

/// Open elements at most: deeper start tags stay on this level. Everything that walks the tree is recursive, and each
/// end tag is looked for among the open elements, so foreign input without a limit could end the program.
const MAX_OPEN: usize = 256;

/// Reads HTML into a tree. Comments (also Outlook's conditional comments) are left out, end tags without a start
/// are ignored, and what is still open at the end closes there.
pub fn parse(html: &str) -> Vec<Node> {
    struct Open {
        name: String,
        attributes: Attributes,
        children: Vec<Node>,
        start: usize,
    }
    fn close(stack: &mut Vec<Open>, root: &mut Vec<Node>, end: usize) {
        let o = stack.pop().expect("an open element");
        let node = Node::Element {
            name: o.name,
            attributes: o.attributes,
            children: o.children,
            start: o.start,
            end,
        };
        match stack.last_mut() {
            Some(parent) => parent.children.push(node),
            None => root.push(node),
        }
    }
    fn push(stack: &mut [Open], root: &mut Vec<Node>, node: Node) {
        match stack.last_mut() {
            Some(parent) => parent.children.push(node),
            None => root.push(node),
        }
    }
    let mut root = Vec::new();
    let mut stack: Vec<Open> = Vec::new();
    let mut pos = 0;
    while pos < html.len() {
        let rest = &html[pos..];
        let tag_starts = rest.starts_with('<')
            && rest[1..].starts_with(|c: char| c.is_ascii_alphabetic() || c == '/' || c == '!');
        if !tag_starts {
            let first = rest.chars().next().map_or(0, char::len_utf8);
            let end = rest[first..].find('<').map_or(rest.len(), |i| i + first);
            let text = decode(&rest[..end]);
            push(
                &mut stack,
                &mut root,
                Node::Text {
                    text,
                    start: pos,
                    end: pos + end,
                },
            );
            pos += end;
            continue;
        }
        if let Some(comment) = rest.strip_prefix("<!--") {
            pos = comment.find("-->").map_or(html.len(), |i| pos + 4 + i + 3);
            continue;
        }
        if rest.starts_with("<!") {
            // Doctype and the like.
            pos = rest.find('>').map_or(html.len(), |i| pos + i + 1);
            continue;
        }
        let (name, attributes, after) = read_tag(&rest[1..]);
        let tag_end = html.len() - after.len();
        if let Some(closing) = name.strip_prefix('/') {
            if let Some(i) = stack.iter().rposition(|o| o.name == closing) {
                while stack.len() > i + 1 {
                    close(&mut stack, &mut root, pos);
                }
                close(&mut stack, &mut root, tag_end);
            }
            pos = tag_end;
            continue;
        }
        // A new paragraph, list item, row or cell ends the open one of its kind.
        let ends = |open: &str| match name.as_str() {
            "p" => open == "p",
            "li" => open == "li",
            "td" | "th" => open == "td" || open == "th",
            "tr" => open == "tr" || open == "td" || open == "th",
            _ => false,
        };
        while stack.last().is_some_and(|o| ends(&o.name)) {
            close(&mut stack, &mut root, pos);
        }
        if VOID.contains(&name.as_str()) || rest[..tag_end - pos].ends_with("/>") {
            push(
                &mut stack,
                &mut root,
                Node::Element {
                    name,
                    attributes,
                    children: Vec::new(),
                    start: pos,
                    end: tag_end,
                },
            );
            pos = tag_end;
            continue;
        }
        if RAW.contains(&name.as_str()) {
            let end_tag = format!("</{name}");
            let close_at = html.as_bytes()[tag_end..]
                .windows(end_tag.len())
                .position(|w| w.eq_ignore_ascii_case(end_tag.as_bytes()))
                .map_or(html.len(), |i| tag_end + i);
            let end = html[close_at..]
                .find('>')
                .map_or(html.len(), |i| close_at + i + 1);
            let text = html[tag_end..close_at].to_string();
            push(
                &mut stack,
                &mut root,
                Node::Element {
                    name,
                    attributes,
                    children: vec![Node::Text {
                        text,
                        start: tag_end,
                        end: close_at,
                    }],
                    start: pos,
                    end,
                },
            );
            pos = end;
            continue;
        }
        if stack.len() >= MAX_OPEN {
            close(&mut stack, &mut root, pos);
        }
        stack.push(Open {
            name,
            attributes,
            children: Vec::new(),
            start: pos,
        });
        pos = tag_end;
    }
    while !stack.is_empty() {
        close(&mut stack, &mut root, html.len());
    }
    root
}

/// Elements that never show their text.
fn invisible(n: &Node) -> bool {
    matches!(
        n.name(),
        "head" | "script" | "style" | "title" | "template" | "noscript"
    ) || n.hidden()
}

/// Words a reader sees, in order (whitespace collapsed; picture descriptions not counted).
pub fn visible_words(nodes: &[Node]) -> Vec<String> {
    fn walk(n: &Node, out: &mut String) {
        match n {
            Node::Text { text, .. } => out.push_str(text),
            Node::Element { .. } if invisible(n) => {}
            Node::Element { children, .. } => {
                // Separate blocks keep their words apart.
                out.push(' ');
                for c in children {
                    walk(c, out);
                }
                out.push(' ');
            }
        }
    }
    let mut all = String::new();
    for n in nodes {
        walk(n, &mut all);
    }
    all.split_whitespace().map(str::to_string).collect()
}

/// Targets of all visible links, in order.
pub fn link_targets(nodes: &[Node]) -> Vec<String> {
    fn walk(n: &Node, out: &mut Vec<String>) {
        if invisible(n) {
            return;
        }
        if n.name() == "a"
            && let Some(h) = n.attribute("href")
        {
            out.push(h.trim().to_string());
        }
        for c in n.children() {
            walk(c, out);
        }
    }
    let mut out = Vec::new();
    for n in nodes {
        walk(n, &mut out);
    }
    out
}

/// Whitespace runs as one space, as a browser shows them.
pub fn collapse(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut space = false;
    for c in text.chars() {
        if c.is_whitespace() {
            space = true;
        } else {
            if space {
                out.push(' ');
                space = false;
            }
            out.push(c);
        }
    }
    if space {
        out.push(' ');
    }
    out
}

/// Elements that start a new line in the text version.
const LINE: &[&str] = &[
    "p",
    "div",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "li",
    "tr",
    "td",
    "th",
    "table",
    "ul",
    "ol",
    "hr",
    "blockquote",
    "center",
    "section",
];

/// The text version of some HTML: one line per paragraph, cell or list item, links as „label (target)“.
pub fn plain_text(nodes: &[Node]) -> String {
    fn walk(n: &Node, out: &mut String) {
        match n {
            Node::Text { text, .. } => out.push_str(&collapse(text)),
            Node::Element { .. } if invisible(n) => {}
            Node::Element { name, children, .. } => {
                if name == "br" || LINE.contains(&name.as_str()) {
                    out.push('\n');
                }
                let at = out.len();
                for c in children {
                    walk(c, out);
                }
                if name == "a"
                    && let Some(h) = n.attribute("href").map(str::trim)
                    && !h.is_empty()
                    && out[at..].trim() != h
                {
                    out.push_str(&format!(" ({h})"));
                }
                if LINE.contains(&name.as_str()) {
                    out.push('\n');
                }
            }
        }
    }
    let mut out = String::new();
    for n in nodes {
        walk(n, &mut out);
    }
    out.lines()
        .map(|l| l.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|l| !l.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tree_keeps_spans_and_closes_what_is_left_open() {
        let html = "<!doctype html><p>Eins<p>Zwei <b>fett</b><br>drei<!-- weg --></div>";
        let nodes = parse(html);
        assert_eq!(nodes.len(), 2);
        let (s, e) = nodes[0].span();
        assert_eq!(&html[s..e], "<p>Eins");
        assert_eq!(nodes[1].children()[1].name(), "b");
        assert_eq!(visible_words(&nodes), ["Eins", "Zwei", "fett", "drei"]);
    }

    #[test]
    fn hidden_and_raw_parts_have_no_visible_words() {
        let html = "<head><style>p{color:red}</style></head><span style=\"display: none\">Vorschau</span>\
                    <a href=\" https://example.test/a \">A &amp; B</a><a>ohne</a>";
        let nodes = parse(html);
        assert_eq!(visible_words(&nodes), ["A", "&", "B", "ohne"]);
        assert_eq!(link_targets(&nodes), ["https://example.test/a"]);
    }

    #[test]
    fn end_tag_closes_the_nested_ones_and_stray_end_tags_are_ignored() {
        let html = "<table><tr><td>a<td>b</table></span>c";
        let nodes = parse(html);
        assert_eq!(nodes.len(), 2);
        let row = &nodes[0].children()[0];
        assert_eq!(row.children().len(), 2);
        let (s, e) = nodes[0].span();
        assert_eq!(&html[s..e], "<table><tr><td>a<td>b</table>");
    }

    #[test]
    fn plain_text_has_a_line_per_block_and_link_targets() {
        let html = "<table><tr><td>Hallo <b>Welt</b></td></tr><tr><td><a href=\"https://example.test/a\">Seite</a> \
                    und <a href=\"https://example.test/b\">https://example.test/b</a><br>Ende</td></tr></table>";
        assert_eq!(
            plain_text(&parse(html)),
            "Hallo Welt\nSeite (https://example.test/a) und https://example.test/b\nEnde"
        );
    }
}
