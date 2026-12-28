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

/// Mails that name little or no look of their own.
const PLAIN: [(&str, &str); 3] = [
    (
        "11-mailchimp-klassisch",
        include_str!("fixtures/mail_convert/mailchimp-practice.html"),
    ),
    (
        "12-mailchimp-neu",
        include_str!("fixtures/mail_convert/mailchimp-new-builder.html"),
    ),
    (
        "13-ohne-schrift",
        "<table width=\"100%\" bgcolor=\"#eef2ff\"><tr><td align=\"center\"><table width=\"600\" bgcolor=\"#ffffff\"><tr>\
         <td style=\"padding:24px\"><h1 style=\"color:#1e3a8a\">Tag der offenen Tür</h1><p>Kommen Sie \
         <a href=\"https://beispielpraxis.example.test/tag\">gern vorbei</a>.</p></td></tr></table></td></tr></table>",
    ),
];

/// With `LOOKS_OUT=<dir>`: writes each mail there before (`before/`) and after converting, for the pictures
/// (`scripts/compare-looks.mjs`).
#[test]
fn write_the_converted_mails_for_pictures() {
    let Ok(dir) = std::env::var("LOOKS_OUT") else {
        return;
    };
    std::fs::create_dir_all(format!("{dir}/before")).unwrap();
    for (name, html) in LOOKS.into_iter().chain(PLAIN) {
        let (_, after, _) = converted(html);
        std::fs::write(format!("{dir}/before/{name}.html"), html).unwrap();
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

fn page_of(html: &str) -> serde_json::Value {
    let (c, _, _) = converted(html);
    let json = serde_json::to_value(&c.blocks).unwrap();
    assert_eq!(json[0]["type"], "page", "{json:#}");
    json[0].clone()
}

/// A mail that says nothing about font or surface looks the way a mail program shows it: serif words on white, blue
/// links, tight lines. It does not get the usual house look.
#[test]
fn a_mail_without_own_font_or_surface_keeps_the_looks_of_a_browser() {
    let mailchimp = include_str!("fixtures/mail_convert/mailchimp-practice.html");
    let fragment =
        "<h1>Sommerfest</h1><p>Kommen Sie <a href=\"https://example.test/fest\">vorbei</a>.</p>";
    for html in [mailchimp, fragment] {
        let (_, after, _) = converted(html);
        for part in [
            "font-family:'Times New Roman',Times,serif",
            "line-height:1.15",
            "color:#0000ee",
            "background:#ffffff",
            "padding:8px 8px",
        ] {
            assert!(after.contains(part), "{part} missing\n{after}");
        }
        for part in ["#f4f4f5", "border-radius:8px", "color:#1f2937"] {
            assert!(!after.contains(part), "{part} added\n{after}");
        }
    }
}

/// The space around the card is the one of the source, not always the house one.
#[test]
fn the_space_around_the_card_stays() {
    let invite = "<table width=\"100%\" bgcolor=\"#eef2ff\"><tr><td align=\"center\">\
        <table width=\"600\" bgcolor=\"#ffffff\"><tr><td style=\"padding:24px\"><h1>Tag der offenen Tür</h1>\
        </td></tr></table></td></tr></table>";
    let (_, after, _) = converted(invite);
    assert!(after.contains("padding:8px 8px"), "{after}");
    let (_, after, _) = converted(LOOKS[0].1);
    assert!(after.contains("padding:24px 12px"), "{after}");
}

fn luminance(colour: &str) -> f64 {
    let part = |i: usize| {
        let v = f64::from(u8::from_str_radix(&colour[i..i + 2], 16).unwrap()) / 255.0;
        if v <= 0.03928 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * part(1) + 0.7152 * part(3) + 0.0722 * part(5)
}

/// The link colour of the whole mail is what a link added later gets: never the white of a button on white.
#[test]
fn the_link_colour_of_the_mail_can_be_read_on_its_card() {
    for (name, html) in LOOKS {
        let page = page_of(html);
        let link = page["look"]["link_color"].as_str().expect(name);
        let paper = page["card"]["background"].as_str().unwrap_or("#ffffff");
        let (a, b) = (luminance(link), luminance(paper));
        let contrast = (a.max(b) + 0.05) / (a.min(b) + 0.05);
        assert!(contrast >= 3.0, "{name}: {link} on {paper}");
    }
}

/// What the mail says for narrow screens about the space inside a box stays.
#[test]
fn the_padding_for_phones_stays() {
    let (_, after, _) = converted(LOOKS[7].1);
    assert!(after.contains("@media (max-width:480px)"), "{after}");
    assert!(
        after.contains("padding:16px 16px 16px 16px!important"),
        "{after}"
    );
    for (name, html) in LOOKS {
        if name != "08-klassen" {
            assert!(!converted(html).1.contains("@media"), "{name}");
        }
    }
}

/// `cellspacing` is space around the cells; the builder of Mailchimp lays its whole mail out with it.
#[test]
fn the_space_between_cells_stays() {
    let html = "<table width=\"600\" cellpadding=\"0\" cellspacing=\"24\"><tr><td><p>Erstens</p></td></tr>\
        <tr><td><p>Zweitens</p></td></tr></table>";
    let (_, after, _) = converted(html);
    assert!(after.contains("padding:24px 24px 24px 24px"), "{after}");
    assert!(after.contains("padding:0px 24px 24px 24px"), "{after}");
}

/// The space a cell keeps around a line drawn inside it stays.
#[test]
fn the_space_around_a_line_stays() {
    let html = "<table width=\"600\"><tr><td><p>Oben</p></td></tr><tr><td style=\"padding:30px 20px\">\
        <table width=\"100%\"><tr><td style=\"border-top:2px solid #000000\"></td></tr></table></td></tr>\
        <tr><td><p>Unten</p></td></tr></table>";
    let (c, _, _) = converted(html);
    let json = serde_json::to_value(&c.blocks).unwrap();
    let blocks = json.as_array().unwrap();
    assert_eq!(blocks[2]["type"], "divider", "{json:#}");
    assert_eq!(blocks[2]["look"]["space"], 30, "{json:#}");
    assert!(blocks[1]["look"]["space"].as_u64() >= Some(30), "{json:#}");
    let inset = blocks[2]["look"]["frames"]
        .as_array()
        .and_then(|f| f.last());
    assert_eq!(
        inset.map(|f| f["padding"].clone()),
        Some(serde_json::json!([0, 20, 0, 20])),
        "{json:#}"
    );
}
