//! "Text ändern": change texts and links right in a mail, for any HTML (also pasted from another program).
//!
//! The mail is read once into editable places: text runs between tags and the `href` of links. Only these byte
//! ranges ever change; tags, styles, comments and whitespace around them stay byte for byte as they were. The
//! administration shows the mail with each place marked (`annotate`) in a frame without scripts and sends back the
//! changed places by number (`apply`); the assistant names a passage by its words (`replace`). Both write through
//! the same escaping, so typed text never becomes markup.

use std::ops::Range;

/// First bytes of a marked mail: the administration serves only such documents as editable.
pub const MARKER: &str = "<!--text-edit-->";

/// The editable places of a mail, as byte ranges into it, in document order.
#[derive(Debug, Default, PartialEq)]
pub struct Places {
    /// Visible text runs, without the whitespace around them.
    pub texts: Vec<Range<usize>>,
    /// Link targets: the value of `href`, without quotes.
    pub links: Vec<Link>,
}

#[derive(Debug, PartialEq)]
pub struct Link {
    /// Where the tag name ends (`<a|`): the mark goes there.
    pub tag: usize,
    pub value: Range<usize>,
    /// Quote around the value; `None` when unquoted.
    pub quote: Option<char>,
}

/// Changed places by number, as the administration sends them.
#[derive(Debug, Default, serde::Deserialize)]
#[serde(default)]
pub struct Changes {
    pub texts: Vec<Change>,
    pub links: Vec<Change>,
}

#[derive(Debug, serde::Deserialize)]
pub struct Change {
    pub index: usize,
    pub value: String,
}

/// Elements whose content is not shown as text of the mail.
const HIDDEN: [&str; 7] = [
    "style", "script", "title", "textarea", "noscript", "template", "xmp",
];

/// Reads the editable places. Never fails: broken markup stays as it is and is simply not editable.
/// An element with `data-text-fixed` holds words of the program (in the signup form): not editable either.
pub fn read(html: &str) -> Places {
    let mut places = Places::default();
    let bytes = html.as_bytes();
    let mut i = 0;
    let mut in_head = false;
    while i < html.len() {
        if !tag_starts(&html[i..]) {
            // The first character may take several bytes (Ü, „).
            let next = i + html[i..].chars().next().map_or(1, char::len_utf8);
            let end = html[next..].find('<').map_or(html.len(), |e| e + next);
            let end = next_tag(html, i, end);
            if !in_head {
                let run = &html[i..end];
                let lead = run.len() - run.trim_start().len();
                let trimmed = run.trim();
                if !blank(&decode(trimmed)) {
                    places.texts.push(i + lead..i + lead + trimmed.len());
                }
            }
            i = end;
            continue;
        }
        if html[i..].starts_with("<!--") {
            i = html[i + 4..]
                .find("-->")
                .map_or(html.len(), |e| i + 4 + e + 3);
            continue;
        }
        if bytes.get(i + 1).is_some_and(|b| *b == b'!' || *b == b'?') {
            i = html[i..].find('>').map_or(html.len(), |e| i + e + 1);
            continue;
        }
        let tag = read_tag(html, i + 1);
        i = tag.end;
        match tag.name.as_str() {
            "head" => in_head = true,
            "/head" | "body" => in_head = false,
            "a" => {
                if let Some((value, quote)) = tag.href {
                    places.links.push(Link {
                        tag: tag.name_end,
                        value,
                        quote,
                    });
                }
            }
            name if (tag.fixed || HIDDEN.contains(&name)) && !tag.self_closing => {
                let close = format!("</{name}");
                i = find_ignore_case(html, i, &close).unwrap_or(html.len());
            }
            _ => {}
        }
    }
    places
}

/// Is `s` the start of a tag, comment or declaration? A lone `<` is text.
fn tag_starts(s: &str) -> bool {
    s.starts_with('<')
        && s[1..].starts_with(|c: char| c.is_ascii_alphabetic() || matches!(c, '/' | '!' | '?'))
}

/// The end of a text run starting at `from`: the first `<` that starts a tag at or after `first`.
fn next_tag(html: &str, from: usize, first: usize) -> usize {
    let mut at = first;
    while at < html.len() && !tag_starts(&html[at..]) {
        at = html[at + 1..].find('<').map_or(html.len(), |e| e + at + 1);
    }
    debug_assert!(at > from);
    at
}

fn find_ignore_case(html: &str, from: usize, needle: &str) -> Option<usize> {
    html.as_bytes()[from..]
        .windows(needle.len())
        .position(|w| w.eq_ignore_ascii_case(needle.as_bytes()))
        .map(|p| from + p)
}

struct Tag {
    /// Lowercase; closing tags keep their `/`.
    name: String,
    name_end: usize,
    href: Option<(Range<usize>, Option<char>)>,
    self_closing: bool,
    /// Has `data-text-fixed`.
    fixed: bool,
    /// Just after the `>`.
    end: usize,
}

/// Reads one tag from just after its `<`.
fn read_tag(html: &str, start: usize) -> Tag {
    let s = &html[start..];
    let name_len = s
        .char_indices()
        .find(|&(i, c)| c.is_whitespace() || c == '>' || (c == '/' && i > 0))
        .map_or(s.len(), |(i, _)| i);
    let mut tag = Tag {
        name: s[..name_len].to_ascii_lowercase(),
        name_end: start + name_len,
        href: None,
        self_closing: false,
        fixed: false,
        end: html.len(),
    };
    let mut at = start + name_len;
    loop {
        let rest = &html[at..];
        let skipped = rest.len() - rest.trim_start_matches(|c: char| c.is_whitespace()).len();
        at += skipped;
        let rest = &html[at..];
        if rest.is_empty() {
            return tag;
        }
        if let Some(after) = rest.strip_prefix("/>") {
            tag.self_closing = true;
            tag.end = html.len() - after.len();
            return tag;
        }
        if rest.starts_with('>') {
            tag.end = at + 1;
            return tag;
        }
        if rest.starts_with('/') {
            at += 1;
            continue;
        }
        // A stray `=` or quote belongs to the name, so every round moves on.
        let first = rest.chars().next().map_or(0, char::len_utf8);
        let key_len = rest[first..]
            .find(|c: char| c.is_whitespace() || matches!(c, '=' | '>' | '/'))
            .map_or(rest.len(), |e| e + first);
        let key = rest[..key_len].to_ascii_lowercase();
        at += key_len;
        tag.fixed |= key == "data-text-fixed";
        let rest = &html[at..];
        let ws = rest.len() - rest.trim_start().len();
        if !html[at + ws..].starts_with('=') {
            continue;
        }
        at += ws + 1;
        let rest = &html[at..];
        at += rest.len() - rest.trim_start().len();
        let rest = &html[at..];
        let (value, quote) = match rest.chars().next() {
            Some(q @ ('"' | '\'')) => {
                let inner = at + 1;
                let end = html[inner..].find(q).map_or(html.len(), |e| inner + e);
                at = (end + 1).min(html.len());
                (inner..end, Some(q))
            }
            _ => {
                let end = rest
                    .find(|c: char| c.is_whitespace() || c == '>')
                    .map_or(html.len(), |e| at + e);
                let value = at..end;
                at = end;
                (value, None)
            }
        };
        if key == "href" && tag.href.is_none() {
            tag.href = Some((value, quote));
        }
    }
}

/// Characters that show nothing: a run of only these is spacing, not text.
pub(crate) fn blank(text: &str) -> bool {
    text.chars().all(|c| {
        c.is_whitespace()
            || matches!(
                c,
                '\u{200b}' | '\u{200c}' | '\u{200d}' | '\u{feff}' | '\u{ad}' | '\u{34f}'
            )
    })
}

/// The mail with every place marked, for the frame in the administration: texts in a `span` the browser lets
/// one type into, links with their number. Everything else is the mail as it is.
pub fn annotate(html: &str) -> String {
    format!("{MARKER}{}", annotate_from(html, 0, 0))
}

/// The same for one piece of a mail, numbered after the `texts` and `links` before it.
pub fn annotate_from(html: &str, texts: usize, links: usize) -> String {
    let places = read(html);
    enum Mark {
        Open(usize),
        Close,
        Link(usize),
    }
    let mut marks: Vec<(usize, Mark)> = vec![];
    for (i, t) in places.texts.iter().enumerate() {
        marks.push((t.start, Mark::Open(texts + i)));
        marks.push((t.end, Mark::Close));
    }
    for (i, l) in places.links.iter().enumerate() {
        marks.push((l.tag, Mark::Link(links + i)));
    }
    // A close and an open at the same byte cannot happen (texts never touch), so sorting by position suffices.
    marks.sort_by_key(|(at, _)| *at);
    let mut out = String::with_capacity(html.len() + marks.len() * 48 + 200);
    let mut at = 0;
    for (pos, mark) in marks {
        out.push_str(&html[at..pos]);
        at = pos;
        match mark {
            Mark::Open(i) => out.push_str(&format!(
                "<span data-edit-text=\"{i}\" contenteditable=\"true\">"
            )),
            Mark::Close => out.push_str("</span>"),
            Mark::Link(i) => out.push_str(&format!(" data-edit-link=\"{i}\"")),
        }
    }
    out.push_str(&html[at..]);
    out
}

/// Message when a change names a place the mail does not have (it was changed meanwhile).
const GONE: &str = "Die Mail hat sich inzwischen geändert. Bitte „Text ändern“ neu öffnen.";

/// Writes the changed places into the mail; everything else stays byte for byte.
pub fn apply(html: &str, changes: &Changes) -> Result<String, String> {
    let places = read(html);
    let mut edits: Vec<(Range<usize>, String)> = vec![];
    for c in &changes.texts {
        let range = places.texts.get(c.index).ok_or(GONE)?;
        edits.push((range.clone(), escape_text(&clean(&c.value), false)));
    }
    for c in &changes.links {
        let link = places.links.get(c.index).ok_or(GONE)?;
        edits.push(link_edit(html, link, &c.value)?);
    }
    splice(html, edits)
}

/// The replacement of a link target; an unquoted value gets quotes so any address fits.
fn link_edit(html: &str, link: &Link, value: &str) -> Result<(Range<usize>, String), String> {
    let value = value.trim();
    if decode(&html[link.value.clone()]).trim() == value {
        return Ok((link.value.clone(), html[link.value.clone()].to_string()));
    }
    check_link(value)?;
    let escaped = escape_attribute(value);
    Ok(match link.quote {
        Some(_) => (link.value.clone(), escaped),
        None => (link.value.clone(), format!("\"{escaped}\"")),
    })
}

/// Only addresses a mail program opens as such.
pub fn check_link(value: &str) -> Result<(), String> {
    let lower = value.to_ascii_lowercase();
    let ok = ["https://", "http://"].iter().any(|p| {
        lower.starts_with(p) && value.len() > p.len() && !value.contains(char::is_whitespace)
    }) || ["mailto:", "tel:"]
        .iter()
        .any(|p| lower.starts_with(p) && value.len() > p.len());
    if ok {
        Ok(())
    } else {
        Err(format!(
            "„{value}“ ist keine Link-Adresse. Bitte eine vollständige Adresse eingeben, zum Beispiel \
             https://example.org oder mailto:info@example.org."
        ))
    }
}

fn splice(html: &str, mut edits: Vec<(Range<usize>, String)>) -> Result<String, String> {
    edits.sort_by_key(|(r, _)| r.start);
    if edits.windows(2).any(|w| w[0].0.end > w[1].0.start) {
        return Err("Dieselbe Stelle wurde zweimal geändert.".into());
    }
    let mut out = String::with_capacity(html.len() + 64);
    let mut at = 0;
    for (range, text) in edits {
        out.push_str(&html[at..range.start]);
        out.push_str(&text);
        at = range.end;
    }
    out.push_str(&html[at..]);
    Ok(out)
}

/// Typed text has no line structure in a mail run; control characters other than line breaks and tabs go.
pub(crate) fn clean(s: &str) -> String {
    s.chars()
        .filter(|c| !c.is_control() || matches!(c, '\n' | '\t'))
        .collect()
}

/// Where the assistant's words were found.
enum Found {
    Text(usize, Range<usize>),
    Link(usize),
}

/// Replaces one passage named by its words, as the assistant does with `draft_text_replace`. Whitespace counts as
/// one space, so a line break in the HTML does not matter. A passage must stand exactly once in one text or one
/// link target; several places are refused.
pub fn replace(html: &str, old: &str, new: &str) -> Result<String, String> {
    let wanted = collapse(old.trim());
    if wanted.is_empty() {
        return Err("Bitte die Stelle angeben, die geändert werden soll (alt).".into());
    }
    let places = read(html);
    let mut found = vec![];
    for (i, range) in places.texts.iter().enumerate() {
        let decoded = decode(&html[range.clone()]);
        let (flat, map) = collapse_with_map(&decoded);
        let mut from = 0;
        while let Some(p) = flat[from..].find(&wanted) {
            let start = map[from + p];
            let end = map[from + p + wanted.len()];
            found.push(Found::Text(i, start..end));
            from += p + wanted.len();
        }
    }
    for (i, link) in places.links.iter().enumerate() {
        found.extend(
            decode(&html[link.value.clone()])
                .match_indices(old.trim())
                .map(|_| Found::Link(i)),
        );
    }
    let place = match found.len() {
        0 => {
            return Err(format!(
                "„{}“ steht so nicht in der Mail. Den Wortlaut zeigt draft_read; eine Stelle darf nicht über \
                 Hervorhebungen oder Links hinweggehen.",
                old.trim()
            ));
        }
        1 => found.remove(0),
        n => {
            return Err(format!(
                "„{}“ steht {n}-mal in der Mail. Bitte mehr vom umgebenden Text angeben, damit die Stelle eindeutig ist.",
                old.trim()
            ));
        }
    };
    let edit = match place {
        Found::Text(i, inner) => {
            let range = places.texts[i].clone();
            let mut decoded = decode(&html[range.clone()]);
            decoded.replace_range(inner, &clean(new));
            (range, escape_text(&decoded, true))
        }
        Found::Link(i) => {
            let link = &places.links[i];
            let value = decode(&html[link.value.clone()]).replacen(old.trim(), new.trim(), 1);
            link_edit(html, link, &value)?
        }
    };
    splice(html, vec![edit])
}

/// Changes the plain-text version along with the mail, if the old text stands there exactly once (whitespace
/// counted as one space). Otherwise the text version stays as it is and `None` says so.
pub fn replace_in_text(plain: &str, old: &str, new: &str) -> Option<String> {
    let wanted = collapse(old.trim());
    if wanted.is_empty() {
        return None;
    }
    let (flat, map) = collapse_with_map(plain);
    let mut hits = flat.match_indices(&wanted);
    let (p, _) = hits.next()?;
    if hits.next().is_some() {
        return None;
    }
    let mut out = plain.to_string();
    out.replace_range(map[p]..map[p + wanted.len()], new.trim());
    Some(out)
}

/// One place of a mail under its name, as the assistant reads it: `t0`, `t1`, … for texts and `l0`, … for link
/// targets, numbered in document order like the marks in the administration.
#[derive(Debug, PartialEq)]
pub struct Named {
    pub name: String,
    pub link: bool,
    /// The text as a reader sees it (whitespace as one space), or the link address.
    pub value: String,
}

/// Every place of a mail under its name.
pub fn named_places(html: &str) -> Vec<Named> {
    let places = read(html);
    let texts = places.texts.iter().enumerate().map(|(i, r)| Named {
        name: format!("t{i}"),
        link: false,
        value: collapse(&text_of(html, r)),
    });
    let links = places.links.iter().enumerate().map(|(i, l)| Named {
        name: format!("l{i}"),
        link: true,
        value: decode(&html[l.value.clone()]).trim().to_string(),
    });
    texts.chain(links).collect()
}

/// Changes the place with this name; returns the mail and the place's former value.
pub fn replace_named(html: &str, name: &str, new: &str) -> Result<(String, Named), String> {
    let unknown =
        || format!("Eine Stelle „{name}“ hat die Mail nicht; die Stellen nennt draft_read.");
    let place = named_places(html)
        .into_iter()
        .find(|p| p.name == name)
        .ok_or_else(unknown)?;
    let index = name[1..].parse().map_err(|_| unknown())?;
    let change = vec![Change {
        index,
        value: new.to_string(),
    }];
    let changes = if place.link {
        Changes {
            links: change,
            ..Default::default()
        }
    } else {
        Changes {
            texts: change,
            ..Default::default()
        }
    };
    Ok((apply(html, &changes)?, place))
}

/// The text of a place as a reader sees it (entities decoded).
pub fn text_of(html: &str, range: &Range<usize>) -> String {
    decode(&html[range.clone()])
}

fn collapse(s: &str) -> String {
    collapse_with_map(s).0
}

/// `s` with every whitespace run as one space, and for each byte of the result (and its end) the byte in `s`.
fn collapse_with_map(s: &str) -> (String, Vec<usize>) {
    let mut flat = String::with_capacity(s.len());
    let mut map = Vec::with_capacity(s.len() + 1);
    let mut chars = s.char_indices().peekable();
    while let Some((i, c)) = chars.next() {
        if c.is_whitespace() {
            while chars.peek().is_some_and(|(_, c)| c.is_whitespace()) {
                chars.next();
            }
            flat.push(' ');
            map.push(i);
        } else {
            flat.push(c);
            map.extend(std::iter::repeat_n(i, c.len_utf8()));
        }
    }
    map.push(s.len());
    (flat, map)
}

/// Text for between tags. `keep_unknown` leaves `&name;` alone that `decode` did not know, so a whole run can be
/// written back without breaking a reference only the browser understands.
fn escape_text(s: &str, keep_unknown: bool) -> String {
    let mut out = String::with_capacity(s.len() + 16);
    for (i, c) in s.char_indices() {
        match c {
            '&' if keep_unknown && unknown_reference(&s[i..]) => out.push('&'),
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '\u{a0}' => out.push_str("&nbsp;"),
            c => out.push(c),
        }
    }
    out
}

fn escape_attribute(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn unknown_reference(s: &str) -> bool {
    let Some(end) = s.bytes().take(34).position(|b| b == b';') else {
        return false;
    };
    let name = &s[1..end];
    !name.is_empty()
        && name.starts_with(|c: char| c.is_ascii_alphabetic())
        && name.chars().all(|c| c.is_ascii_alphanumeric())
        && named(name).is_none()
}

/// Character references in mail text: numbers and the names mail programs write.
pub fn decode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let decoded = rest.bytes().take(34).position(|b| b == b';').and_then(|e| {
            let name = &rest[1..e];
            let c = match name.strip_prefix('#') {
                Some(n) => match n.strip_prefix(['x', 'X']) {
                    Some(hex) => u32::from_str_radix(hex, 16).ok(),
                    None => n.parse().ok(),
                }
                .and_then(char::from_u32),
                None => named(name),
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

fn named(name: &str) -> Option<char> {
    Some(match name {
        "amp" => '&',
        "lt" => '<',
        "gt" => '>',
        "quot" => '"',
        "apos" => '\'',
        "nbsp" => '\u{a0}',
        "shy" => '\u{ad}',
        "zwnj" => '\u{200c}',
        "zwj" => '\u{200d}',
        "auml" => 'ä',
        "ouml" => 'ö',
        "uuml" => 'ü',
        "Auml" => 'Ä',
        "Ouml" => 'Ö',
        "Uuml" => 'Ü',
        "szlig" => 'ß',
        "eacute" => 'é',
        "egrave" => 'è',
        "aacute" => 'á',
        "agrave" => 'à',
        "ccedil" => 'ç',
        "euro" => '€',
        "copy" => '©',
        "reg" => '®',
        "trade" => '™',
        "deg" => '°',
        "middot" => '·',
        "bull" => '•',
        "hellip" => '…',
        "ndash" => '–',
        "mdash" => '—',
        "lsquo" => '‘',
        "rsquo" => '’',
        "sbquo" => '‚',
        "ldquo" => '“',
        "rdquo" => '”',
        "bdquo" => '„',
        "laquo" => '«',
        "raquo" => '»',
        "lsaquo" => '‹',
        "rsaquo" => '›',
        "times" => '×',
        "sect" => '§',
        "para" => '¶',
        "frac12" => '½',
        "rarr" => '→',
        "larr" => '←',
        "thinsp" => '\u{2009}',
        "ensp" => '\u{2002}',
        "emsp" => '\u{2003}',
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const MAIL: &str = "<!DOCTYPE html>\n<html><head><title>Titel</title><style>p{color:red}</style></head>\n\
        <body><!-- [if mso]>Kommentar<![endif] -->\n<table><tr><td>&nbsp;</td><td style=\"padding:8px\">\n  \
        Liebe Leserinnen &amp; Leser,\n  heute neu</td></tr></table>\n<p>Mehr im <a class=x href=\"https://example.test/a?x=1&amp;y=2\">Blog</a>.</p>\n\
        <script>alert(1)</script></body></html>";

    fn texts(html: &str) -> Vec<String> {
        read(html).texts.iter().map(|r| text_of(html, r)).collect()
    }

    #[test]
    fn text_starting_with_an_umlaut_or_a_quote_is_read() {
        assert_eq!(
            texts("<p>Über uns</p><p>„Zitat“</p>ä"),
            ["Über uns", "„Zitat“", "ä"]
        );
    }

    #[test]
    fn reads_visible_texts_and_links_only() {
        assert_eq!(
            texts(MAIL),
            vec![
                "Liebe Leserinnen & Leser,\n  heute neu",
                "Mehr im",
                "Blog",
                "."
            ]
        );
        let p = read(MAIL);
        assert_eq!(p.links.len(), 1);
        assert_eq!(
            &MAIL[p.links[0].value.clone()],
            "https://example.test/a?x=1&amp;y=2"
        );
    }

    #[test]
    fn fragment_without_body_is_text_too() {
        assert_eq!(texts("<p>Hallo</p> a < b"), vec!["Hallo", "a < b"]);
    }

    #[test]
    fn annotate_marks_places_and_keeps_the_rest() {
        let a = annotate(MAIL);
        assert!(a.starts_with(MARKER));
        assert!(a.contains("<span data-edit-text=\"2\" contenteditable=\"true\">Blog</span>"));
        assert!(a.contains("<a data-edit-link=\"0\" class=x href="));
        // Taking the marks out gives the mail back byte for byte.
        let mut plain = a[MARKER.len()..]
            .replace("</span>", "")
            .replace(" data-edit-link=\"0\"", "");
        for i in 0..4 {
            plain = plain.replace(
                &format!("<span data-edit-text=\"{i}\" contenteditable=\"true\">"),
                "",
            );
        }
        assert_eq!(plain, MAIL);
    }

    #[test]
    fn apply_changes_only_the_places_and_escapes_input() {
        let changes = Changes {
            texts: vec![Change {
                index: 2,
                value: "<b>Neu</b> & mehr\u{a0}".into(),
            }],
            links: vec![Change {
                index: 0,
                value: "https://example.test/neu?a=1&b=\"2\"".into(),
            }],
        };
        let out = apply(MAIL, &changes).unwrap();
        let expected = MAIL
            .replace(">Blog<", ">&lt;b&gt;Neu&lt;/b&gt; &amp; mehr&nbsp;<")
            .replace(
                "https://example.test/a?x=1&amp;y=2",
                "https://example.test/neu?a=1&amp;b=&quot;2&quot;",
            );
        assert_eq!(out, expected);
    }

    #[test]
    fn apply_refuses_scripts_in_links_and_unknown_places() {
        let bad = |v: &str| Changes {
            texts: vec![],
            links: vec![Change {
                index: 0,
                value: v.into(),
            }],
        };
        assert!(apply(MAIL, &bad("javascript:alert(1)")).is_err());
        assert!(apply(MAIL, &bad("example.test")).is_err());
        assert!(apply(MAIL, &bad("mailto:info@example.test")).is_ok());
        let gone = Changes {
            texts: vec![Change {
                index: 9,
                value: "x".into(),
            }],
            links: vec![],
        };
        assert_eq!(apply(MAIL, &gone).unwrap_err(), GONE);
    }

    #[test]
    fn unquoted_link_gets_quotes() {
        let html = "<a href=https://example.test/a>x</a>";
        let out = apply(
            html,
            &Changes {
                texts: vec![],
                links: vec![Change {
                    index: 0,
                    value: "https://example.test/b c".replace(' ', "%20"),
                }],
            },
        )
        .unwrap();
        assert_eq!(out, "<a href=\"https://example.test/b%20c\">x</a>");
    }

    #[test]
    fn replace_finds_words_across_line_breaks() {
        let out = replace(MAIL, "Leser, heute neu", "Leser, morgen neu").unwrap();
        assert_eq!(
            out,
            MAIL.replace(
                "Liebe Leserinnen &amp; Leser,\n  heute neu",
                "Liebe Leserinnen &amp; Leser, morgen neu"
            )
        );
    }

    #[test]
    fn replace_refuses_ambiguous_and_missing() {
        let html = "<p>Termin am Montag</p><p>Montag geschlossen</p>";
        assert!(
            replace(html, "Montag", "Dienstag")
                .unwrap_err()
                .contains("2-mal")
        );
        assert!(replace(html, "Freitag", "x").unwrap_err().contains("nicht"));
        assert!(replace(html, "  ", "x").is_err());
        assert_eq!(
            replace(html, "Montag geschlossen", "<i>zu</i>").unwrap(),
            "<p>Termin am Montag</p><p>&lt;i&gt;zu&lt;/i&gt;</p>"
        );
    }

    #[test]
    fn replace_in_link_target() {
        let out = replace(MAIL, "example.test/a?x=1", "example.test/b?x=1").unwrap();
        assert!(out.contains("href=\"https://example.test/b?x=1&amp;y=2\""));
        assert!(replace(MAIL, "https://example.test/a?x=1&y=2", "javascript:x").is_err());
    }

    #[test]
    fn replace_keeps_references_it_does_not_know() {
        let html = "<p>Gr&uuml;&szlig;e &hearts; von uns</p>";
        assert_eq!(
            replace(html, "von uns", "vom Team").unwrap(),
            "<p>Grüße &hearts; vom Team</p>"
        );
    }

    #[test]
    fn text_version_follows_when_unique() {
        assert_eq!(
            replace_in_text("Hallo\nheute neu.\nTschüss", "heute  neu", "morgen neu").unwrap(),
            "Hallo\nmorgen neu.\nTschüss"
        );
        assert!(replace_in_text("neu und neu", "neu", "alt").is_none());
        assert!(replace_in_text("nichts", "neu", "alt").is_none());
    }

    #[test]
    fn named_places_change_one_of_two_equal_texts() {
        let html = "<p><a href=\"https://example.test/a\">Mehr</a></p>\n<p><a href=https://example.test/b>Mehr</a></p>";
        let names: Vec<(String, String)> = named_places(html)
            .into_iter()
            .map(|p| (p.name, p.value))
            .collect();
        assert_eq!(
            names,
            [
                ("t0".into(), "Mehr".into()),
                ("t1".into(), "Mehr".into()),
                ("l0".into(), "https://example.test/a".into()),
                ("l1".into(), "https://example.test/b".into()),
            ]
        );
        let (out, old) = replace_named(html, "t1", "Weiter & <mehr>").unwrap();
        assert_eq!(old.value, "Mehr");
        let (out, _) = replace_named(&out, "l1", "https://example.test/c").unwrap();
        assert_eq!(
            out,
            "<p><a href=\"https://example.test/a\">Mehr</a></p>\n<p><a href=\"https://example.test/c\">Weiter &amp; &lt;mehr&gt;</a></p>"
        );
        assert!(replace_named(html, "l0", "javascript:alert(1)").is_err());
        assert!(replace_named(html, "t2", "x").unwrap_err().contains("t2"));
        assert!(replace_named(html, "t01", "x").is_err());
    }
}
