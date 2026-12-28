//! Converting keeps the look (card 1D3EA1A9): ten sample mails with different designs become blocks that carry
//! their colours, fonts, boxes and columns, and no word or link is ever lost.

use newsletter::html_read::{link_targets, parse, visible_words};
use newsletter::mail_blocks::{
    Context, canvas_parts, canvas_rows, render_html, render_text, validate,
};
use newsletter::mail_convert::{Conversion, convert};
use std::collections::BTreeSet;

const LOOKS: [(&str, &str); 10] = [
    (
        "01-kopfzeile",
        include_str!("fixtures/mail_convert/looks/01-kopfzeile.html"),
    ),
    (
        "02-gutschein",
        include_str!("fixtures/mail_convert/looks/02-gutschein.html"),
    ),
    (
        "03-brief",
        include_str!("fixtures/mail_convert/looks/03-brief.html"),
    ),
    (
        "04-zwei-karten",
        include_str!("fixtures/mail_convert/looks/04-zwei-karten.html"),
    ),
    (
        "05-zeitplan",
        include_str!("fixtures/mail_convert/looks/05-zeitplan.html"),
    ),
    (
        "06-dunkel",
        include_str!("fixtures/mail_convert/looks/06-dunkel.html"),
    ),
    (
        "07-rahmen",
        include_str!("fixtures/mail_convert/looks/07-rahmen.html"),
    ),
    (
        "08-klassen",
        include_str!("fixtures/mail_convert/looks/08-klassen.html"),
    ),
    (
        "09-drei-spalten",
        include_str!("fixtures/mail_convert/looks/09-drei-spalten.html"),
    ),
    (
        "10-einladung",
        include_str!("fixtures/mail_convert/looks/10-einladung.html"),
    ),
];

fn converted(html: &str) -> (Conversion, String, Context) {
    let ctx = Context::new("#0054a3");
    let c = convert(html, &ctx).unwrap();
    validate(&c.blocks, &ctx).unwrap();
    let after = render_html(&c.blocks, &ctx);
    (c, after, ctx)
}

/// Every `#rrggbb` written in the source.
fn colours(html: &str) -> BTreeSet<String> {
    html.match_indices('#')
        .filter_map(|(i, _)| html.get(i + 1..i + 7))
        .filter(|c| c.bytes().all(|b| b.is_ascii_hexdigit()))
        .map(|c| format!("#{}", c.to_ascii_lowercase()))
        .collect()
}

#[test]
fn text_and_links_are_never_lost() {
    for (name, html) in LOOKS {
        let (c, after, _) = converted(html);
        let (before, after) = (parse(html), parse(&after));
        assert_eq!(visible_words(&after), visible_words(&before), "{name}");
        assert_eq!(link_targets(&after), link_targets(&before), "{name}");
        let text = render_text(&c.blocks);
        for link in link_targets(&before) {
            assert!(text.contains(&link), "{name}: {link} missing in the text");
        }
    }
}

#[test]
fn every_colour_of_the_mail_stays() {
    for (name, html) in LOOKS {
        let (_, after, _) = converted(html);
        let missing: Vec<_> = colours(html)
            .difference(&colours(&after))
            .cloned()
            .collect();
        assert!(missing.is_empty(), "{name}: colours lost: {missing:?}");
    }
}

#[test]
fn fonts_borders_and_corners_stay() {
    let expected: [(&str, &[&str]); 7] = [
        (
            "02-gutschein",
            &[
                "3px dashed #ea580c",
                "border-radius:12px",
                "font-size:40px",
                "uppercase",
            ],
        ),
        (
            "03-brief",
            &[
                "Georgia",
                "border-left:4px solid #b45309",
                "text-align:right",
                "italic",
            ],
        ),
        (
            "04-zwei-karten",
            &[
                "Verdana",
                "width=\"50%\"",
                "border-radius:10px",
                "1px solid #99f6e4",
            ],
        ),
        ("06-dunkel", &["border-radius:16px", "font-size:32px"]),
        (
            "07-rahmen",
            &[
                "Trebuchet",
                "3px solid #a78bfa",
                "border-radius:20px",
                "border-radius:30px",
            ],
        ),
        ("09-drei-spalten", &["width=\"33%\"", "2px solid #86efac"]),
        ("10-einladung", &["Tahoma", "line-height:1.7"]),
    ];
    for (name, parts) in expected {
        let html = LOOKS.iter().find(|(n, _)| *n == name).unwrap().1;
        let (_, after, _) = converted(html);
        for part in parts {
            assert!(after.contains(part), "{name}: {part} missing\n{after}");
        }
    }
}

#[test]
fn the_mail_becomes_blocks_not_pieces_of_the_old_html() {
    for (name, html) in LOOKS {
        let (c, _, _) = converted(html);
        // Only the foreign picture of the invitation stays an HTML piece.
        let allowed = usize::from(name == "10-einladung");
        assert_eq!(c.found.pieces, allowed, "{name}: {:#?}", c.blocks);
    }
}

#[test]
fn a_schedule_table_becomes_a_schedule_block() {
    let (c, _, _) = converted(LOOKS[4].1);
    let json = serde_json::to_value(&c.blocks).unwrap();
    let schedule = json
        .as_array()
        .unwrap()
        .iter()
        .find(|b| b["type"] == "schedule")
        .expect("a schedule block");
    assert_eq!(schedule["rows"].as_array().unwrap().len(), 4);
    assert_eq!(schedule["rows"][1]["time"], "09:30 Uhr");
}

/// With `LOOKS_OUT=<dir>`: writes each converted mail there, for the pictures (`make convert-images`).
#[test]
fn write_the_converted_mails_for_pictures() {
    let Ok(dir) = std::env::var("LOOKS_OUT") else {
        return;
    };
    std::fs::create_dir_all(&dir).unwrap();
    for (name, html) in LOOKS {
        let (_, after, _) = converted(html);
        std::fs::write(format!("{dir}/{name}.html"), after).unwrap();
    }
}

/// The editor draws one block at a time: a box around several columns belongs to the row, not to each block.
#[test]
fn a_box_around_columns_is_drawn_once_in_the_editor() {
    let (c, _, ctx) = converted(LOOKS[8].1);
    let parts = canvas_parts(&c.blocks, &ctx);
    for (b, part) in c.blocks.iter().zip(&parts) {
        if b.look().is_some_and(|l| l.column.is_some()) {
            assert!(!part.contains("#dcfce7"), "{part}");
        }
    }
    let rows = canvas_rows(&c.blocks);
    let boxes: Vec<&String> = rows
        .iter()
        .flatten()
        .filter(|css| css.contains("#dcfce7"))
        .collect();
    assert_eq!(boxes.len(), 1, "{rows:?}");
}
