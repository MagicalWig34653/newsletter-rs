//! "Text ändern" for a mail from blocks (card BDCDE5EA): the places one can type into, in the order of
//! `text_edit::read` on the built mail, and where each stands in its block. A typed change replaces only that
//! stretch of the block's text, so bold, italics, links and lists around it stay.

use super::{Block, Context, Piece, link_ok, pieces_at, render_part};
use crate::text_edit::{self, Change, Changes, blank};
use std::ops::Range;

const GONE: &str = "Der Inhalt hat sich inzwischen geändert. Bitte „Text ändern“ neu öffnen.";
const EMPTIED: &str = "Ganz löschen lässt sich eine Stelle hier nicht. Das geht unter „Gestalten“.";
/// A field the block cannot be without: "Gestalten" refuses it empty as well, so the message names no way there.
const REQUIRED: &str =
    "Diese Stelle darf nicht leer bleiben. Bitte tippen Sie hinein, was dort stehen soll.";
const MARKUP: &str =
    "Diese Eingabe würde die Formatierung verändern (etwa *, [ ] oder ein Strich am Zeilenanfang).";

#[derive(Debug, Clone, Copy, PartialEq)]
enum Kind {
    Plain,
    Bold,
    Italic,
    Label,
}

/// One place of a block: a stretch of its main field (`text` or `label`, or of `text` for a link address).
#[derive(Debug, Clone)]
struct Place {
    kind: Kind,
    listed: bool,
    range: Range<usize>,
}

#[derive(Debug, Default)]
struct Places {
    texts: Vec<Place>,
    links: Vec<Range<usize>>,
}

/// The stretch of `source` without the whitespace around it; `None` when nothing of it shows.
fn visible(source: &str, range: Range<usize>) -> Option<Range<usize>> {
    let part = &source[range.clone()];
    let start = range.start + (part.len() - part.trim_start().len());
    let trimmed = part.trim();
    (!blank(trimmed)).then(|| start..start + trimmed.len())
}

/// The places of one line of markup that starts at byte `at` of `source`.
fn line_places(source: &str, at: usize, line: &str, listed: bool, out: &mut Places) {
    for (piece, start) in pieces_at(line) {
        let start = at + start;
        let (kind, range) = match &piece {
            Piece::Plain(t) => (Kind::Plain, start..start + t.len()),
            Piece::Bold(t) => (Kind::Bold, start + 2..start + 2 + t.len()),
            Piece::Italic(t) => (Kind::Italic, start + 1..start + 1 + t.len()),
            Piece::Link(label, url) => {
                let url_at = start + label.len() + 3;
                out.links.push(url_at..url_at + url.len());
                (Kind::Label, start + 1..start + 1 + label.len())
            }
        };
        if let Some(range) = visible(source, range) {
            out.texts.push(Place {
                kind,
                listed,
                range,
            });
        }
    }
}

/// Paragraphs and lists, as `paragraphs_html` builds them.
fn field_places(text: &str, out: &mut Places) {
    let mut paragraph: Vec<(usize, &str)> = vec![];
    let mut at = 0;
    for raw in text.split('\n').chain([""]) {
        let line = raw.strip_suffix('\r').unwrap_or(raw);
        if !line.is_empty() {
            paragraph.push((at, line));
        } else {
            let list = paragraph
                .iter()
                .all(|(_, l)| l.trim_start().starts_with("- "));
            for (at, line) in paragraph.drain(..) {
                let skip = if list {
                    line.len() - line.trim_start().len() + 2
                } else {
                    0
                };
                line_places(text, at + skip, &line[skip..], list, out);
            }
        }
        at += raw.len() + 1;
    }
}

/// The places of a block other than an HTML piece.
fn block_places(b: &Block, ctx: &Context) -> Places {
    let mut out = Places::default();
    match b {
        Block::Heading { text, .. } => line_places(text, 0, text, false, &mut out),
        Block::Text { text, .. } | Block::Note { text, .. } => field_places(text, &mut out),
        Block::Columns { media, text, .. } if ctx.images.contains_key(media) => {
            field_places(text, &mut out)
        }
        Block::Button { label, url, .. } => {
            out.links.push(0..url.len());
            if let Some(range) = visible(label, 0..label.len()) {
                out.texts.push(Place {
                    kind: Kind::Label,
                    listed: false,
                    range,
                });
            }
        }
        Block::Image { media, link, .. }
            if ctx.images.contains_key(media) && !link.trim().is_empty() =>
        {
            out.links.push(0..link.len())
        }
        // Time and entry of each row are fields of their own.
        Block::Schedule { rows, .. } => {
            for field in rows.iter().flat_map(|r| [&r.time, &r.text]) {
                line_places(field, 0, field, false, &mut out);
            }
        }
        // One place per field that shows; the range is within that field.
        Block::Form {
            email_label,
            email_placeholder,
            button_label,
            consent_text,
            ..
        } => {
            for field in [email_label, email_placeholder, consent_text, button_label] {
                if let Some(range) = visible(field, 0..field.len()) {
                    out.texts.push(Place {
                        kind: Kind::Plain,
                        listed: false,
                        range,
                    });
                }
            }
        }
        _ => {}
    }
    out
}

/// How many texts and links each block has in the built mail.
pub fn place_counts(blocks: &[Block], ctx: &Context) -> Vec<(usize, usize)> {
    blocks
        .iter()
        .map(|b| match b {
            Block::Html { .. } => {
                let p = text_edit::read(&render_part(b, ctx));
                (p.texts.len(), p.links.len())
            }
            _ => {
                let p = block_places(b, ctx);
                (p.texts.len(), p.links.len())
            }
        })
        .collect()
}

/// What a person sees in the places of a block, to tell whether a change kept the formatting.
fn shape(b: &Block, ctx: &Context) -> (Vec<(Kind, bool, String)>, Vec<String>) {
    let p = block_places(b, ctx);
    let (main, links) = fields(b);
    (
        p.texts
            .iter()
            .map(|t| (t.kind, t.listed, main[t.range.clone()].to_string()))
            .collect(),
        p.links
            .iter()
            .map(|r| links[r.clone()].to_string())
            .collect(),
    )
}

/// The field the texts stand in and the field the link addresses stand in.
fn fields(b: &Block) -> (&str, &str) {
    match b {
        Block::Heading { text, .. }
        | Block::Text { text, .. }
        | Block::Note { text, .. }
        | Block::Columns { text, .. } => (text, text),
        Block::Button { label, url, .. } => (label, url),
        Block::Image { link, .. } => ("", link),
        _ => ("", ""),
    }
}

/// The text of a typed change; `None` when nothing differs from `old`.
fn typed(c: &Change, old: &str) -> Result<Option<String>, String> {
    // A line break would start a new line in the mail; the browser types a no-break space for some spaces.
    let mut value = text_edit::clean(&c.value).replace(['\n', '\t'], " ");
    if !old.contains('\u{a0}') {
        value = value.replace('\u{a0}', " ");
    }
    if value == old {
        return Ok(None);
    }
    if blank(value.trim()) {
        return Err(EMPTIED.to_string());
    }
    Ok(Some(value))
}

/// What to say when a place was emptied that its block cannot be without.
fn emptied(message: String, required: bool) -> String {
    if required && message == EMPTIED {
        REQUIRED.to_string()
    } else {
        message
    }
}

/// The signup form: each of its places is a field of its own, held to the same limits as in the block settings.
fn change_form(b: &Block, ctx: &Context, texts: &[Change]) -> Result<Block, String> {
    let mut next = b.clone();
    if let Block::Form {
        email_label,
        email_placeholder,
        button_label,
        consent_text,
        ..
    } = &mut next
    {
        // With each field whether the form needs it: all but the placeholder.
        let mut fields: Vec<(&mut String, bool)> = [
            (email_label, true),
            (email_placeholder, false),
            (consent_text, true),
            (button_label, true),
        ]
        .into_iter()
        .filter(|(f, _)| !blank(f.trim()))
        .collect();
        for c in texts {
            let (field, required) = fields.get_mut(c.index).ok_or(GONE)?;
            let value = typed(c, field.trim()).map_err(|e| emptied(e, *required))?;
            if let Some(value) = value {
                **field = value.trim().to_string();
            }
        }
    }
    let ctx = Context {
        allow_form: true,
        ..ctx.clone()
    };
    super::validate(std::slice::from_ref(&next), &ctx)?;
    Ok(next)
}

/// A schedule: each time and entry is a field of its own.
fn change_schedule(
    b: &Block,
    ctx: &Context,
    texts: &[Change],
    links: &[Change],
) -> Result<Block, String> {
    let mut next = b.clone();
    if let Block::Schedule { rows, .. } = &mut next {
        let (mut text_at, mut link_at) = (0, 0);
        for field in rows.iter_mut().flat_map(|r| [&mut r.time, &mut r.text]) {
            let mut places = Places::default();
            line_places(field, 0, field, false, &mut places);
            // A field is changed like a heading: one line of markup.
            let line = Block::Heading {
                text: field.clone(),
                align: Default::default(),
                look: Default::default(),
            };
            let local = |list: &[Change], from: usize, count: usize| -> Vec<Change> {
                list.iter()
                    .filter(|c| (from..from + count).contains(&c.index))
                    .map(|c| Change {
                        index: c.index - from,
                        value: c.value.clone(),
                    })
                    .collect()
            };
            let t = local(texts, text_at, places.texts.len());
            let l = local(links, link_at, places.links.len());
            text_at += places.texts.len();
            link_at += places.links.len();
            if (!t.is_empty() || !l.is_empty())
                && let Block::Heading { text, .. } = change_block(&line, ctx, &t, &l)?
            {
                *field = text;
            }
        }
        if texts.iter().any(|c| c.index >= text_at) || links.iter().any(|c| c.index >= link_at) {
            return Err(GONE.to_string());
        }
    }
    Ok(next)
}

/// Splices the changes of one block into its fields and checks that only the typed places differ.
fn change_block(
    b: &Block,
    ctx: &Context,
    texts: &[Change],
    links: &[Change],
) -> Result<Block, String> {
    let places = block_places(b, ctx);
    let (main, addresses) = fields(b);
    let (mut expected_texts, mut expected_links) = shape(b, ctx);
    let mut text_edits: Vec<(Range<usize>, String)> = vec![];
    let mut link_edits: Vec<(Range<usize>, String)> = vec![];
    for c in texts {
        let place = places.texts.get(c.index).ok_or(GONE)?;
        let old = &main[place.range.clone()];
        let button = matches!(b, Block::Button { .. });
        let Some(value) = typed(c, old).map_err(|e| emptied(e, button))? else {
            continue;
        };
        expected_texts[c.index].2 = value.trim().to_string();
        text_edits.push((place.range.clone(), value));
    }
    for c in links {
        let range = places.links.get(c.index).ok_or(GONE)?;
        let value = c.value.trim();
        if value == addresses[range.clone()].trim() {
            continue;
        }
        if !link_ok(value) {
            return Err(format!(
                "„{value}“ ist keine Link-Adresse. Sie muss mit https://, http:// oder mailto: beginnen."
            ));
        }
        expected_links[c.index] = value.to_string();
        link_edits.push((range.clone(), value.to_string()));
    }
    let mut next = b.clone();
    match &mut next {
        Block::Heading { text, .. }
        | Block::Text { text, .. }
        | Block::Note { text, .. }
        | Block::Columns { text, .. } => {
            text_edits.append(&mut link_edits);
            splice(text, text_edits);
        }
        Block::Button { label, url, .. } => {
            splice(label, text_edits);
            splice(url, link_edits);
        }
        Block::Image { link, .. } => splice(link, link_edits),
        _ => {}
    }
    if shape(&next, ctx) != (expected_texts, expected_links) {
        return Err(MARKUP.to_string());
    }
    Ok(next)
}

fn splice(field: &mut String, mut edits: Vec<(Range<usize>, String)>) {
    edits.sort_by_key(|(r, _)| std::cmp::Reverse(r.start));
    for (range, value) in edits {
        field.replace_range(range, &value);
    }
}

/// Writes the changes of "Text ändern" (numbered over the whole mail) into the blocks.
pub fn change_places(
    blocks: &[Block],
    ctx: &Context,
    changes: &Changes,
) -> Result<Vec<Block>, String> {
    let local = |list: &[Change], from: usize, count: usize| -> Vec<Change> {
        list.iter()
            .filter(|c| (from..from + count).contains(&c.index))
            .map(|c| Change {
                index: c.index - from,
                value: c.value.clone(),
            })
            .collect()
    };
    let (mut text_at, mut link_at) = (0, 0);
    let mut out = Vec::with_capacity(blocks.len());
    for (b, (texts, links)) in blocks.iter().zip(place_counts(blocks, ctx)) {
        let here = Changes {
            texts: local(&changes.texts, text_at, texts),
            links: local(&changes.links, link_at, links),
        };
        text_at += texts;
        link_at += links;
        out.push(if here.texts.is_empty() && here.links.is_empty() {
            b.clone()
        } else if let Block::Html { html, look } = b {
            Block::Html {
                html: text_edit::apply(html, &here)?,
                look: look.clone(),
            }
        } else if let Block::Schedule { .. } = b {
            change_schedule(b, ctx, &here.texts, &here.links)?
        } else if let Block::Form { .. } = b {
            change_form(b, ctx, &here.texts)?
        } else {
            change_block(b, ctx, &here.texts, &here.links)?
        });
    }
    if changes.texts.iter().any(|c| c.index >= text_at)
        || changes.links.iter().any(|c| c.index >= link_at)
    {
        return Err(GONE.to_string());
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mail_blocks::{Align, ImageRef, render_html};

    fn mail() -> (Vec<Block>, Context) {
        let mut ctx = Context::new("#0054a3");
        ctx.images.insert(
            7,
            ImageRef {
                link: "https://example.test/m/a.jpg".into(),
                token: "a".into(),
                alt: "Praxis".into(),
                width: 600,
                height: 400,
                mime: "image/jpeg".into(),
                bytes: 10,
            },
        );
        let blocks = vec![
            Block::Heading {
                text: "Grippeimpfnug & mehr".into(),
                align: Align::Left, look: Default::default(),},
            Block::Text {
                text: "Hallo,\nimpfen **ohne Termin**, *früh* und nachmitags. **a** **b**\r\n\r\n  \n\n- [Zeiten](https://example.test/z)\n- Impfpass\n\n- kein Punkt\nhier".into(),
                align: Align::Left, look: Default::default(),},
            Block::Image {
                media: 7,
                embed: true,
                link: "https://example.test/bild".into(),
                align: Align::Center, width: Default::default(), look: Default::default(),},
            Block::Html {
                html: "<p>Stück <a href=\"https://example.test/s\">Link</a></p>".into(), look: Default::default(),},
            Block::Columns {
                media: 7,
                embed: false,
                text: "Neben *dem* Bild".into(),
                image_right: true, look: Default::default(),},
            Block::Divider { look: Default::default() },
            Block::Note {
                text: "Hinweis".into(), look: Default::default(),},
            Block::Button {
                label: " Termin buchem ".into(),
                url: "{{confirm_link}}".into(),
                align: Align::Center, fill: Default::default(), radius: Default::default(), padding: Default::default(), look: Default::default(),},
        ];
        (blocks, ctx)
    }

    fn texts(blocks: &[Block], ctx: &Context) -> Vec<String> {
        let html = render_html(blocks, ctx);
        text_edit::read(&html)
            .texts
            .iter()
            .map(|r| text_edit::text_of(&html, r))
            .collect()
    }

    fn change(list: &[(&str, &str)], old: &[String]) -> Changes {
        Changes {
            texts: list
                .iter()
                .map(|(from, to)| Change {
                    index: old.iter().position(|t| t == from).expect(from),
                    value: to.to_string(),
                })
                .collect(),
            links: vec![],
        }
    }

    #[test]
    fn places_match_the_built_mail() {
        let (blocks, ctx) = mail();
        let html = render_html(&blocks, &ctx);
        let read = text_edit::read(&html);
        let counts = place_counts(&blocks, &ctx);
        assert_eq!(counts.iter().map(|c| c.0).sum::<usize>(), read.texts.len());
        assert_eq!(counts.iter().map(|c| c.1).sum::<usize>(), read.links.len());
        // Every place writes back into the stretch it was read from.
        let old = texts(&blocks, &ctx);
        for i in 0..old.len() {
            let changes = Changes {
                texts: vec![Change {
                    index: i,
                    value: format!("Neu {i}"),
                }],
                links: vec![],
            };
            let next = change_places(&blocks, &ctx, &changes).unwrap();
            let mut expected = old.clone();
            expected[i] = format!("Neu {i}");
            assert_eq!(texts(&next, &ctx), expected);
        }
    }

    #[test]
    fn typed_words_keep_the_formatting_around_them() {
        let (blocks, ctx) = mail();
        let old = texts(&blocks, &ctx);
        let mut changes = change(
            &[
                ("Grippeimpfnug & mehr", "Grippeimpfung & <mehr>"),
                ("ohne Termin", "ohne Anmeldung"),
                ("und nachmitags.", "und nachmittags."),
                ("Zeiten", "Alle Zeiten"),
                ("Termin buchem", "Termin buchen"),
            ],
            &old,
        );
        changes.links = vec![Change {
            index: 0,
            value: "https://example.test/neu".into(),
        }];
        let next = change_places(&blocks, &ctx, &changes).unwrap();
        assert!(
            matches!(&next[0], Block::Heading { text, .. } if text == "Grippeimpfung & <mehr>")
        );
        assert!(
            matches!(&next[1], Block::Text { text, .. } if text.starts_with(
            "Hallo,\nimpfen **ohne Anmeldung**, *früh* und nachmittags. **a** **b**"
        ) && text.contains("- [Alle Zeiten](https://example.test/neu)\n- Impfpass"))
        );
        assert!(matches!(&next[7], Block::Button { label, url, .. }
            if label == " Termin buchen " && url == "{{confirm_link}}"));
        assert_eq!(next[2..7], blocks[2..7]);
    }

    #[test]
    fn the_words_of_the_signup_form_change_and_its_fixed_parts_do_not() {
        let (_, mut ctx) = mail();
        ctx.allow_form = true;
        let form = Block::Form {
            email_label: "Ihre E-Mail-Adresse".into(),
            email_placeholder: "name@example.test".into(),
            button_label: "Anmelden".into(),
            consent_text: "Ich möchte den Newsletter erhalten.".into(),
            consent_hint: String::new(),
            choice_title: String::new(),
            choice_more: String::new(),
            choice_hint: String::new(),
        };
        let blocks = vec![
            form.clone(),
            Block::Text {
                text: "Danach".into(),
                align: Align::Left,
                look: Default::default(),
            },
        ];
        let old = texts(&blocks, &ctx);
        assert_eq!(
            old,
            [
                "Ihre E-Mail-Adresse",
                "name@example.test",
                "Ich möchte den Newsletter erhalten.",
                "Anmelden",
                "Danach"
            ]
        );
        let next = change_places(
            &blocks,
            &ctx,
            &change(
                &[("Anmelden", "Jetzt anmelden"), ("Danach", "Später")],
                &old,
            ),
        )
        .unwrap();
        assert!(
            matches!(&next[0], Block::Form { button_label, .. } if button_label == "Jetzt anmelden")
        );
        assert!(matches!(&next[1], Block::Text { text, .. } if text == "Später"));
        // Without a placeholder there is no place for it.
        let mut bare = form.clone();
        if let Block::Form {
            email_placeholder, ..
        } = &mut bare
        {
            email_placeholder.clear();
        }
        assert_eq!(texts(&[bare], &ctx).len(), 3);
        let refused = |to: &str| {
            change_places(&blocks, &ctx, &change(&[("Anmelden", to)], &old)).unwrap_err()
        };
        // Required fields cannot be removed anywhere; the placeholder can, under "Gestalten".
        assert_eq!(refused(" "), REQUIRED);
        let r = change_places(&blocks, &ctx, &change(&[("name@example.test", "")], &old));
        assert_eq!(r.unwrap_err(), EMPTIED);
        assert!(refused(&"a".repeat(41)).contains("höchstens 40 Zeichen"));
    }

    #[test]
    fn markup_typed_or_a_place_emptied_is_refused() {
        let (blocks, ctx) = mail();
        let old = texts(&blocks, &ctx);
        for (from, to) in [
            ("Hallo,", "**Hallo**,"),
            ("ohne Termin", "ohne ** Termin"),
            ("Zeiten", "a](b"),
            // The other line of that paragraph starts with a dash already: both would turn into a list.
            ("hier", "- hier"),
        ] {
            let r = change_places(&blocks, &ctx, &change(&[(from, to)], &old));
            assert_eq!(r.unwrap_err(), MARKUP, "{to}");
        }
        let r = change_places(&blocks, &ctx, &change(&[("früh", "  ")], &old));
        assert_eq!(r.unwrap_err(), EMPTIED);
        let changes = Changes {
            texts: vec![],
            links: vec![Change {
                index: 0,
                value: "javascript:alert(1)".into(),
            }],
        };
        assert!(
            change_places(&blocks, &ctx, &changes)
                .unwrap_err()
                .contains("keine Link-Adresse")
        );
    }
}
