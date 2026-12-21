//! Spam assessment of a draft from own rules. Nothing is looked up and nothing leaves the server.

use crate::mail_blocks;
use crate::store::{Store, StoreError};
use crate::versand::Campaign;

/// How serious a hint is. `Review` turns the whole assessment into „Bitte ansehen“.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    Review,
    Hint,
}

#[derive(Debug, serde::Serialize)]
pub struct Hint {
    pub level: Level,
    pub title: &'static str,
    pub detail: String,
}

#[derive(Debug, serde::Serialize)]
pub struct Report {
    /// `clean`, `hints` or `review`.
    pub verdict: &'static str,
    /// The verdict in words for people.
    pub label: String,
    pub hints: Vec<Hint>,
}

/// The assessment of a saved newsletter, with the sender of the mail server it would go out through.
pub async fn assess(store: &Store, c: &Campaign) -> Result<Report, StoreError> {
    let sender = store
        .mailserver_fuer(c.mailserver_id)
        .await?
        .map(|m| m.absender_adresse);
    let mut r = check(
        &c.subject,
        &c.body_text,
        c.body_html.as_deref(),
        sender.as_deref(),
    );
    if let Some((blocks, ctx, _)) = store.campaign_block_context(c.id, "").await? {
        r.hints.extend(image_hints(&blocks, &ctx));
        r = report(r.hints);
    }
    Ok(r)
}

/// Hints on the images of a mail built from blocks: a missing description, and embedded images that make the
/// mail heavy.
fn image_hints(blocks: &[mail_blocks::Block], ctx: &mail_blocks::Context) -> Vec<Hint> {
    let mut out = vec![];
    if let Some(m) = mail_blocks::missing_description_message(blocks, ctx) {
        out.push(Hint {
            level: Level::Hint,
            title: "Bild ohne Beschreibung",
            detail: m,
        });
    }
    let bytes = mail_blocks::embedded_bytes(blocks, ctx);
    if bytes >= mail_blocks::EMBED_WARN_BYTES {
        out.push(Hint {
            level: Level::Hint,
            title: "Große eingebettete Bilder",
            detail: format!(
                "Die eingebetteten Bilder sind zusammen {} KB groß. Große Mails landen öfter im Spam und laden \
                 langsam; besser die Bilder über einen Link laden.",
                bytes.div_ceil(1000)
            ),
        });
    }
    out
}

impl Report {
    /// The assessment as running text for the assistant.
    pub fn summary(&self) -> String {
        let mut t = format!("Spam-Einschätzung: {}.", self.label);
        for h in &self.hints {
            t.push_str(&format!("\n- {}: {}", h.title, h.detail));
        }
        t
    }
}

/// Gmail cuts off larger messages, which can hide the unsubscribe link.
const MAX_HTML: usize = 102 * 1024;
/// Fewer visible characters than this next to a picture count as „almost only pictures“.
const MIN_WORDS_NEXT_TO_PICTURES: usize = 200;
const MAX_SUBJECT: usize = 90;
const SHORT_LINKS: &[&str] = &[
    "bit.ly",
    "buff.ly",
    "cutt.ly",
    "goo.gl",
    "is.gd",
    "ow.ly",
    "rebrand.ly",
    "shorturl.at",
    "t.co",
    "t.ly",
    "tinyurl.com",
];
const FREE_PROVIDERS: &[&str] = &[
    "aol.com",
    "arcor.de",
    "freenet.de",
    "gmail.com",
    "gmx.at",
    "gmx.ch",
    "gmx.de",
    "gmx.net",
    "googlemail.com",
    "hotmail.com",
    "hotmail.de",
    "icloud.com",
    "live.com",
    "live.de",
    "mail.de",
    "me.com",
    "online.de",
    "outlook.com",
    "outlook.de",
    "posteo.de",
    "proton.me",
    "protonmail.com",
    "t-online.de",
    "web.de",
    "yahoo.com",
    "yahoo.de",
];
/// Endings that make a word in a link text an address (not „Preisliste.pdf“).
const ENDINGS: &[&str] = &[
    "app", "at", "biz", "ch", "com", "de", "eu", "info", "io", "net", "online", "org", "shop",
    "test",
];
const PROMO_WORDS: &[&str] = &[
    "billig",
    "casino",
    "geld zurück",
    "gewinnen",
    "gewinnspiel",
    "gewonnen",
    "gratis",
    "jetzt zugreifen",
    "kostenlos",
    "kredit",
    "letzte chance",
    "nur heute",
    "schnäppchen",
];

pub fn check(subject: &str, text: &str, html: Option<&str>, sender: Option<&str>) -> Report {
    let html = html.unwrap_or_default();
    let page = read_html(html);
    let mut hints = Vec::new();
    let mut add = |level, title, detail: String| {
        hints.push(Hint {
            level,
            title,
            detail,
        })
    };

    let deceptive: Vec<(String, String)> = page
        .links
        .iter()
        .filter_map(|(href, label)| {
            let target = web_host(href)?;
            let shown = words(label)
                .filter_map(named_host)
                .find(|h| !same_site(h, &target))?;
            Some((shown, target))
        })
        .collect();
    if let Some((shown, target)) = deceptive.first() {
        add(
            Level::Review,
            "Ein Link zeigt woanders hin, als er sagt",
            format!(
                "Im Text steht „{shown}“, der Link führt zu „{target}“. \
                 Postfach-Anbieter werten das als Täuschung.{}",
                more(deceptive.len())
            ),
        );
    }

    let targets: Vec<&str> = page
        .links
        .iter()
        .map(|(href, _)| href.as_str())
        .chain(words(text).filter(|w| w.contains('/')))
        .collect();
    let hidden = distinct(targets.iter().filter_map(|t| hidden_target(t)));
    if let Some(first) = hidden.first() {
        add(
            Level::Review,
            "Ein Kurz-Link oder eine Zahlen-Adresse statt eines Namens",
            format!(
                "Ein Link führt über „{first}“. Wohin er geht, sieht niemand; \
                 Spamfilter sind hier streng.{}",
                more(hidden.len())
            ),
        );
    }

    if let Some(domain) = sender
        .and_then(|s| s.rsplit_once('@'))
        .map(|(_, d)| d.to_lowercase())
        && FREE_PROVIDERS.contains(&domain.as_str())
    {
        add(
            Level::Review,
            "Absender bei einem Gratis-Anbieter",
            format!(
                "Newsletter mit einer Absender-Adresse bei „{domain}“ werden oft abgelehnt. \
                 Besser ist eine Adresse der eigenen Domain (Seite „Mailserver“)."
            ),
        );
    }

    let letters = subject.chars().filter(|c| c.is_alphabetic()).count();
    if letters >= 8 && !subject.chars().any(|c| c.is_lowercase() && c != 'ß') {
        add(
            Level::Hint,
            "Betreff in Großbuchstaben",
            format!("„{subject}“ wirkt wie Werbung."),
        );
    }
    if subject.matches('!').count() >= 2 || subject.matches('?').count() >= 2 {
        add(
            Level::Hint,
            "Viele Ausrufe- oder Fragezeichen im Betreff",
            format!("„{subject}“ wirkt aufdringlich. Ein Zeichen reicht."),
        );
    }
    let length = subject.chars().count();
    if length > MAX_SUBJECT {
        add(
            Level::Hint,
            "Sehr langer Betreff",
            format!("{length} Zeichen. Viele Postfächer zeigen nur den Anfang."),
        );
    }
    let spoken = format!(
        " {} ",
        subject
            .to_lowercase()
            .split(|c: char| !c.is_alphanumeric() && c != '%')
            .filter(|w| !w.is_empty())
            .collect::<Vec<_>>()
            .join(" ")
    );
    let promo: Vec<&str> = PROMO_WORDS
        .iter()
        .copied()
        .chain(["100%", "100 %"])
        .filter(|w| spoken.contains(&format!(" {w} ")))
        .collect();
    if !promo.is_empty() {
        add(
            Level::Hint,
            "Werbewörter im Betreff",
            format!("„{}“ kommt in Spam-Mails häufig vor.", promo.join("“, „")),
        );
    }

    if page.images > 0 && page.visible < MIN_WORDS_NEXT_TO_PICTURES {
        add(
            Level::Hint,
            "Fast nur Bilder, kaum Text",
            "Mails aus Bildern landen öfter im Spam-Ordner.".into(),
        );
    }
    if page.undescribed > 0 {
        let n = page.undescribed;
        add(
            Level::Hint,
            "Bilder ohne Beschreibung",
            format!(
                "{} keine Beschreibung. Wer Bilder ausgeschaltet hat, sieht dort nichts.",
                if n == 1 {
                    "1 Bild hat".to_string()
                } else {
                    format!("{n} Bilder haben")
                }
            ),
        );
    }
    let open = distinct(
        targets
            .iter()
            .copied()
            .filter(|t| t.to_ascii_lowercase().starts_with("http://")),
    );
    if let Some(first) = open.first() {
        add(
            Level::Hint,
            "Link ohne Verschlüsselung",
            format!(
                "„{first}“ beginnt mit http://. Besser ist https://.{}",
                more(open.len())
            ),
        );
    }
    if html.len() > MAX_HTML {
        add(
            Level::Hint,
            "Die HTML-Fassung ist sehr groß",
            format!(
                "{} KB. Gmail schneidet ab 102 KB ab; dann kann der Abmeldelink fehlen.",
                html.len().div_ceil(1024)
            ),
        );
    }

    report(hints)
}

/// The verdict for a list of hints, serious ones first.
fn report(hints: Vec<Hint>) -> Report {
    let count = match hints.len() {
        1 => "1 Hinweis".to_string(),
        n => format!("{n} Hinweise"),
    };
    // Serious hints were added first.
    let (verdict, label) = if hints.iter().any(|h| h.level == Level::Review) {
        ("review", format!("Bitte ansehen · {count}"))
    } else if hints.is_empty() {
        ("clean", "Unauffällig".to_string())
    } else {
        ("hints", count)
    };
    Report {
        verdict,
        label,
        hints,
    }
}

/// Each value once, in the order they appear.
fn distinct<T: std::hash::Hash + Eq + Clone>(values: impl Iterator<Item = T>) -> Vec<T> {
    let mut seen = std::collections::HashSet::new();
    values.filter(|v| seen.insert(v.clone())).collect()
}

fn more(found: usize) -> String {
    match found {
        0 | 1 => String::new(),
        2 => " (1 weiterer Link ebenso)".into(),
        n => format!(" ({} weitere Links ebenso)", n - 1),
    }
}

/// Words and addresses of running text, without surrounding punctuation.
fn words(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| c.is_whitespace() || "<>\"„“”‚‘’»«(){}|,;".contains(c))
        .map(|w| w.trim_matches(['.', ':', '!', '?', '\'', '*', '_']))
        .filter(|w| !w.is_empty())
}

/// Host of a web link; `None` for `mailto:`, `tel:`, anchors and anything unreadable.
fn web_host(link: &str) -> Option<String> {
    let u = url::Url::parse(link.trim()).ok()?;
    matches!(u.scheme(), "http" | "https")
        .then(|| u.host_str().map(str::to_string))
        .flatten()
}

/// The host a word names, if it reads as a web address.
fn named_host(word: &str) -> Option<String> {
    if word.contains("://") {
        return web_host(word);
    }
    let name = word.split(['/', '?', '#']).next()?;
    let labels: Vec<&str> = name.split('.').collect();
    let readable = labels.len() >= 2
        && labels
            .iter()
            .all(|l| !l.is_empty() && l.chars().all(|c| c.is_alphanumeric() || c == '-'));
    let ending = labels.last()?.to_lowercase();
    let address = labels[0].eq_ignore_ascii_case("www") || ENDINGS.contains(&ending.as_str());
    (readable && address)
        .then(|| web_host(&format!("https://{name}")))
        .flatten()
}

fn same_site(a: &str, b: &str) -> bool {
    let bare = |h: &str| {
        h.trim_end_matches('.')
            .trim_start_matches("www.")
            .to_string()
    };
    bare(a) == bare(b)
}

fn is_short_link(word: &str) -> bool {
    word.split_once('/')
        .is_some_and(|(h, _)| SHORT_LINKS.contains(&h.to_lowercase().as_str()))
}

/// The host of a link that hides where it goes: a short link service or a bare IP address.
fn hidden_target(link: &str) -> Option<String> {
    let full = if link.contains("://") {
        link.to_string()
    } else {
        format!("https://{link}")
    };
    if !link.contains("://") && !is_short_link(link) {
        return None;
    }
    let host = web_host(&full)?;
    let ip = host
        .trim_matches(['[', ']'])
        .parse::<std::net::IpAddr>()
        .is_ok();
    (ip || SHORT_LINKS.contains(&host.trim_start_matches("www."))).then_some(host)
}

#[derive(Default)]
struct Page {
    /// Target and visible text of every link.
    links: Vec<(String, String)>,
    images: usize,
    undescribed: usize,
    /// Visible characters, spaces not counted.
    visible: usize,
}

/// A small reader for mail HTML: links, pictures and visible text. It never fails; broken markup ends up as text
/// or is dropped.
fn read_html(html: &str) -> Page {
    let mut page = Page::default();
    let mut rest = html;
    let mut link: Option<(String, String)> = None;
    while !rest.is_empty() {
        let tag_starts = |r: &str| {
            r.starts_with('<')
                && r[1..].starts_with(|c: char| c.is_ascii_alphabetic() || c == '/' || c == '!')
        };
        if !tag_starts(rest) {
            let first = rest.chars().next().map_or(0, char::len_utf8);
            let end = rest[first..].find('<').map_or(rest.len(), |i| i + first);
            let text = decode(&rest[..end]);
            page.visible += text.chars().filter(|c| !c.is_whitespace()).count();
            if let Some((_, label)) = &mut link {
                label.push_str(&text);
            }
            rest = &rest[end..];
            continue;
        }
        if let Some(comment) = rest.strip_prefix("<!--") {
            rest = comment.find("-->").map_or("", |i| &comment[i + 3..]);
            continue;
        }
        let (name, attributes, after) = read_tag(&rest[1..]);
        rest = after;
        let attribute = |wanted: &str| {
            attributes
                .iter()
                .find(|(n, _)| n == wanted)
                .map(|(_, v)| v.as_str())
        };
        match name.as_str() {
            "a" => {
                page.links.extend(link.take());
                link = attribute("href").map(|h| (h.trim().to_string(), String::new()));
            }
            "/a" => page.links.extend(link.take()),
            "img" => {
                page.images += 1;
                if attribute("alt").is_none_or(|a| a.trim().is_empty()) {
                    page.undescribed += 1;
                }
            }
            "style" | "script" | "title" => {
                let end = format!("</{name}");
                // Compared in place: a lowercase copy per element would grow with the square of the size.
                let close = rest
                    .as_bytes()
                    .windows(end.len())
                    .position(|w| w.eq_ignore_ascii_case(end.as_bytes()));
                rest = close.map_or("", |i| &rest[i..]);
            }
            // Words in separate blocks stay separate words in a link label.
            "br" | "div" | "p" | "td" | "/div" | "/p" | "/td" => {
                if let Some((_, label)) = &mut link {
                    label.push(' ');
                }
            }
            _ => {}
        }
    }
    page.links.extend(link);
    page
}

type Attributes = Vec<(String, String)>;

/// Reads one tag after its `<`: name (closing tags keep the `/`), attributes and what follows the `>`.
fn read_tag(s: &str) -> (String, Attributes, &str) {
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

/// The few character references that matter for addresses and texts.
fn decode(s: &str) -> String {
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

#[cfg(test)]
mod tests {
    use super::*;

    const SENDER: Option<&str> = Some("newsletter@beispielpraxis.example.test");

    fn titles(subject: &str, text: &str, html: Option<&str>) -> Vec<&'static str> {
        check(subject, text, html, SENDER)
            .hints
            .iter()
            .map(|h| h.title)
            .collect()
    }

    fn html_titles(html: &str) -> Vec<&'static str> {
        titles("Neues aus der Praxis", "Guten Tag", Some(html))
    }

    #[test]
    fn ordinary_newsletter_is_clean() {
        let long = "Liebe Patientinnen und Patienten, am 2. Januar bleibt die Praxis geschlossen. "
            .repeat(4);
        let html = format!(
            "<html><head><style>a::after {{ content: \"gratis\" }}</style></head><body><p>{long}</p>\
             <p><a href=\"https://www.example.test/termine?a=1&amp;b=2\">www.example.test</a>, \
             <a href=\"https://example.test/x\">hier z.B. Preisliste.pdf</a> \
             <a href=\"mailto:info@example.test\">info@example.test</a></p>\
             <img alt='Unser Team > Empfang' src=\"https://example.test/team.jpg\"></body></html>"
        );
        let r = check(
            "Praxis am 2. Januar geschlossen",
            &long,
            Some(&html),
            SENDER,
        );
        assert_eq!(r.hints.len(), 0, "{:?}", r.hints);
        assert_eq!((r.verdict, r.label.as_str()), ("clean", "Unauffällig"));
    }

    #[test]
    fn link_text_naming_another_address() {
        let r = check(
            "Neues",
            "Guten Tag",
            Some("<a href=\"https://shop.example.test/a\"><b>www.example.test</b></a>"),
            SENDER,
        );
        assert_eq!(r.hints.len(), 1, "{:?}", r.hints);
        assert_eq!(r.hints[0].title, "Ein Link zeigt woanders hin, als er sagt");
        assert_eq!(
            r.hints[0].detail,
            "Im Text steht „www.example.test“, der Link führt zu „shop.example.test“. \
             Postfach-Anbieter werten das als Täuschung."
        );
        assert_eq!(
            (r.verdict, r.label.as_str()),
            ("review", "Bitte ansehen · 1 Hinweis")
        );
        // The same trick with a full address and with user info in front of the real host.
        for html in [
            "<a href='https://other.example.test'>https://www.example.test/termine</a>",
            "<a href=\"https://www.example.test@other.example.test\">www.example.test</a>",
        ] {
            assert_eq!(
                html_titles(html),
                ["Ein Link zeigt woanders hin, als er sagt"],
                "{html}"
            );
        }
    }

    #[test]
    fn short_link_services_and_bare_ip_addresses_in_text_and_html() {
        let t = "Ein Kurz-Link oder eine Zahlen-Adresse statt eines Namens";
        assert_eq!(
            titles("Neues", "Termine: https://bit.ly/abc123.", None),
            [t]
        );
        assert_eq!(
            html_titles("<a href=\"http://192.0.2.7/x\">Termine</a>")[0],
            t
        );
        assert_eq!(titles("Neues", "https://[2001:db8::1]/x", None), [t]);
        let r = check(
            "Neues",
            "https://tinyurl.com/a und https://bit.ly/b",
            None,
            SENDER,
        );
        assert_eq!(r.hints.len(), 1);
        assert!(
            r.hints[0].detail.contains("„tinyurl.com“"),
            "{}",
            r.hints[0].detail
        );
        assert!(
            r.hints[0].detail.contains("1 weiterer"),
            "{}",
            r.hints[0].detail
        );
    }

    #[test]
    fn sender_at_a_free_provider() {
        let r = check("Neues", "Guten Tag", None, Some("praxis@GMX.de"));
        assert_eq!(r.hints[0].title, "Absender bei einem Gratis-Anbieter");
        assert_eq!(r.verdict, "review");
        assert!(check("Neues", "Guten Tag", None, None).hints.is_empty());
    }

    #[test]
    fn subject_rules() {
        assert_eq!(
            titles("JETZT TERMINE SICHERN", "x", None),
            ["Betreff in Großbuchstaben"]
        );
        assert_eq!(
            titles("GRÜßE AUS DER PRAXIS", "x", None),
            ["Betreff in Großbuchstaben"]
        );
        assert!(titles("FSME 2027", "x", None).is_empty());
        assert_eq!(
            titles("Wirklich?? Ja", "x", None),
            ["Viele Ausrufe- oder Fragezeichen im Betreff"]
        );
        assert!(titles("Schon gehört? Toll!", "x", None).is_empty());
        assert_eq!(
            titles(&"Wort ".repeat(20), "x", None),
            ["Sehr langer Betreff"]
        );
        assert_eq!(
            titles("Gratis für Sie", "x", None),
            ["Werbewörter im Betreff"]
        );
        assert_eq!(
            titles("Nur heute: alles neu", "x", None),
            ["Werbewörter im Betreff"]
        );
        assert!(titles("Kreditkarten am Empfang, billigend", "x", None).is_empty());
        let r = check("Gratis!!", "x", None, SENDER);
        assert_eq!((r.verdict, r.label.as_str()), ("hints", "2 Hinweise"));
    }

    #[test]
    fn pictures_without_words_or_description() {
        assert_eq!(
            html_titles("<p>Neu!</p><img src=\"https://example.test/a.jpg\" alt=\"Plakat\">"),
            ["Fast nur Bilder, kaum Text"]
        );
        let words = "Unsere Sprechzeiten im neuen Jahr stehen fest. ".repeat(6);
        for img in [
            "<img src=\"https://example.test/a.jpg\">",
            "<IMG SRC=x ALT=\"  \">",
        ] {
            assert_eq!(
                html_titles(&format!("<p>{words}</p>{img}")),
                ["Bilder ohne Beschreibung"],
                "{img}"
            );
        }
        // Hidden or commented-out content does not count as words, and a commented-out picture is none.
        assert!(html_titles("<!-- <img src=x> --><p>Guten Tag</p>").is_empty());
    }

    #[test]
    fn unencrypted_links_and_oversized_html() {
        assert_eq!(
            titles("Neues", "Siehe http://www.example.test/a", None),
            ["Link ohne Verschlüsselung"]
        );
        let big = format!("<p>{}</p>", "a".repeat(103 * 1024));
        assert_eq!(html_titles(&big), ["Die HTML-Fassung ist sehr groß"]);
    }

    #[test]
    fn serious_hints_come_first() {
        let r = check("GROSSE NEUIGKEITEN", "https://bit.ly/a", None, SENDER);
        assert_eq!(r.hints[0].level, Level::Review);
        assert_eq!(r.label, "Bitte ansehen · 2 Hinweise");
    }

    #[test]
    fn broken_html_does_not_panic() {
        // Size alone must not stall it.
        let many = "<style></style>& ".repeat(20_000);
        check("Neues", "x", Some(&many), SENDER);
        for html in [
            "<",
            "<a href=\"",
            "<img alt='",
            "<!--",
            "<style>",
            "a<ü>ö</",
            "<a href=x>www.example.test",
        ] {
            check("Neues", "ü", Some(html), SENDER);
        }
    }
}
