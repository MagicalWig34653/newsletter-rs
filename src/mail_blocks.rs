//! Mail blocks: the one place that turns a list of blocks into mail HTML and its plain text version.
//!
//! The admin UI and the assistant (MCP) both send blocks; only this module builds HTML from them, so the same
//! blocks always give byte-identical HTML. The HTML uses tables and inline styles so that Outlook, Gmail and
//! Apple Mail show it alike. The fixed footer with the unsubscribe link is not part of it: the mailer appends it
//! to every reader mail.

use serde::{Deserialize, Serialize};

/// Most blocks one mail may have.
pub const MAX_BLOCKS: usize = 200;
/// Longest text of one block, in characters.
pub const MAX_TEXT: usize = 20_000;
/// Longest link or button label, in characters.
const MAX_SHORT: usize = 2_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Align {
    #[default]
    Left,
    Center,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SpacerSize {
    Small,
    #[default]
    Medium,
    Large,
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
    },
    Text {
        text: String,
        #[serde(default)]
        align: Align,
    },
    Button {
        label: String,
        url: String,
        #[serde(default)]
        align: Align,
    },
    Note {
        text: String,
    },
    Divider,
    Spacer {
        #[serde(default)]
        size: SpacerSize,
    },
}

impl Block {
    /// Name of the block as the UI shows it.
    pub fn label(&self) -> &'static str {
        match self {
            Block::Heading { .. } => "Überschrift",
            Block::Text { .. } => "Text",
            Block::Button { .. } => "Knopf",
            Block::Note { .. } => "Hinweis-Kasten",
            Block::Divider => "Trennlinie",
            Block::Spacer { .. } => "Abstand",
        }
    }
}

/// Parses blocks from JSON, with a message for people on error.
pub fn parse(json: &str) -> Result<Vec<Block>, String> {
    serde_json::from_str(json).map_err(|e| format!("Die Bausteine sind nicht lesbar: {e}"))
}

/// Checks blocks before they are saved. The message names the block (counted from 1).
pub fn validate(blocks: &[Block]) -> Result<(), String> {
    if blocks.len() > MAX_BLOCKS {
        return Err(format!("Höchstens {MAX_BLOCKS} Bausteine je Mail."));
    }
    for (i, b) in blocks.iter().enumerate() {
        let fail = |msg: &str| Err(format!("Baustein {} ({}): {msg}", i + 1, b.label()));
        match b {
            Block::Heading { text, .. } | Block::Text { text, .. } | Block::Note { text } => {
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
            Block::Button { label, url, .. } => {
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
            Block::Divider | Block::Spacer { .. } => {}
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
}

/// Font stack of every mail.
const FONT: &str = "Arial,Helvetica,sans-serif";
/// Text colour on the white card.
const INK: &str = "#1f2937";

/// Builds the mail HTML: a whole document with the blocks on a white card, colours from the accent colour.
pub fn render_html(blocks: &[Block], accent: &str) -> String {
    let accent = crate::theme::palette(accent).light[0].clone();
    let mut body = String::new();
    for b in blocks {
        body.push_str(&block_html(b, &accent));
    }
    format!(
        "<!DOCTYPE html>\n<html lang=\"de\">\n<head>\n<meta charset=\"utf-8\">\n\
         <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n\
         <meta name=\"color-scheme\" content=\"light\">\n</head>\n\
         <body style=\"margin:0;padding:0;background:#f4f4f5\">\n\
         <table role=\"presentation\" width=\"100%\" cellpadding=\"0\" cellspacing=\"0\" border=\"0\" \
         style=\"background:#f4f4f5\"><tr><td align=\"center\" style=\"padding:24px 12px\">\n\
         <table role=\"presentation\" width=\"600\" cellpadding=\"0\" cellspacing=\"0\" border=\"0\" \
         style=\"width:100%;max-width:600px;background:#ffffff;border-radius:8px\">\
         <tr><td style=\"padding:32px 32px 16px;font-family:{FONT};font-size:16px;line-height:1.6;color:{INK}\">\n\
         {body}</td></tr></table>\n</td></tr></table>\n</body>\n</html>\n"
    )
}

/// The HTML of one block with the colours of `accent`, as it stands in the mail.
pub fn render_part(b: &Block, accent: &str) -> String {
    block_html(b, &crate::theme::palette(accent).light[0])
}

fn align_css(a: Align) -> &'static str {
    match a {
        Align::Left => "left",
        Align::Center => "center",
    }
}

fn block_html(b: &Block, accent: &str) -> String {
    match b {
        Block::Heading { text, align } => format!(
            "<h1 style=\"margin:0 0 16px;font-family:{FONT};font-size:26px;line-height:1.3;color:{INK};\
             text-align:{}\">{}</h1>\n",
            align_css(*align),
            inline_html(text, accent)
        ),
        Block::Text { text, align } => {
            paragraphs_html(text, accent, &format!("text-align:{}", align_css(*align)))
        }
        Block::Button { label, url, align } => format!(
            "<table role=\"presentation\" cellpadding=\"0\" cellspacing=\"0\" border=\"0\" width=\"100%\" \
             style=\"margin:0 0 16px\"><tr><td align=\"{a}\">\
             <table role=\"presentation\" cellpadding=\"0\" cellspacing=\"0\" border=\"0\"><tr>\
             <td bgcolor=\"{accent}\" style=\"border-radius:6px;background:{accent}\">\
             <a href=\"{}\" style=\"display:inline-block;padding:12px 24px;font-family:{FONT};font-size:16px;\
             font-weight:bold;color:#ffffff;text-decoration:none;border-radius:6px\">{}</a>\
             </td></tr></table></td></tr></table>\n",
            crate::hilfe::html_escape(url.trim()),
            crate::hilfe::html_escape(label.trim()),
            a = align_css(*align),
        ),
        Block::Note { text } => format!(
            "<table role=\"presentation\" cellpadding=\"0\" cellspacing=\"0\" border=\"0\" width=\"100%\" \
             style=\"margin:0 0 16px\"><tr><td style=\"padding:16px 20px 0;background:#f3f4f6;\
             border-left:4px solid {accent};border-radius:4px\">\n{}</td></tr></table>\n",
            paragraphs_html(text, accent, "")
        ),
        Block::Divider => {
            "<hr style=\"border:none;border-top:1px solid #d1d5db;margin:24px 0\">\n".to_string()
        }
        Block::Spacer { size } => {
            let px = match size {
                SpacerSize::Small => 8,
                SpacerSize::Medium => 24,
                SpacerSize::Large => 48,
            };
            format!("<div style=\"height:{px}px;line-height:{px}px;font-size:1px\">&#8203;</div>\n")
        }
    }
}

/// Paragraphs and lists of a text field.
fn paragraphs_html(text: &str, accent: &str, extra: &str) -> String {
    let mut out = String::new();
    let sep = if extra.is_empty() { "" } else { ";" };
    for para in split_paragraphs(text) {
        let lines: Vec<&str> = para.lines().collect();
        if lines.iter().all(|l| l.trim_start().starts_with("- ")) {
            out.push_str(&format!(
                "<ul style=\"margin:0 0 16px;padding-left:24px{sep}{extra}\">\n"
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
                "<p style=\"margin:0 0 16px{sep}{extra}\">{}</p>\n",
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
    let mut out = Vec::new();
    let mut plain = String::new();
    let mut rest = line;
    while let Some(c) = rest.chars().next() {
        let found = if rest.starts_with("**") {
            rest[2..]
                .find("**")
                .filter(|&e| tight(&rest[2..2 + e]))
                .map(|e| (Piece::Bold(rest[2..2 + e].to_string()), 4 + e))
        } else if c == '*' {
            rest[1..]
                .find('*')
                .filter(|&e| tight(&rest[1..1 + e]))
                .map(|e| (Piece::Italic(rest[1..1 + e].to_string()), 2 + e))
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
                    out.push(Piece::Plain(std::mem::take(&mut plain)));
                }
                out.push(piece);
                rest = &rest[used..];
            }
            None => {
                plain.push(c);
                rest = &rest[c.len_utf8()..];
            }
        }
    }
    if !plain.is_empty() {
        out.push(Piece::Plain(plain));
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
    use crate::hilfe::html_escape as esc;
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

/// The plain text version of the blocks, for mail programs without HTML.
pub fn render_text(blocks: &[Block]) -> String {
    let parts: Vec<String> = blocks
        .iter()
        .filter_map(|b| match b {
            Block::Heading { text, .. } => Some(inline_text(text.trim())),
            Block::Text { text, .. } | Block::Note { text } => Some(
                split_paragraphs(text)
                    .iter()
                    .map(|p| p.lines().map(inline_text).collect::<Vec<_>>().join("\n"))
                    .collect::<Vec<_>>()
                    .join("\n\n"),
            ),
            Block::Button { label, url, .. } => Some(format!("{}: {}", label.trim(), url.trim())),
            Block::Divider => Some("----------".to_string()),
            Block::Spacer { .. } => None,
        })
        .collect();
    let mut text = parts.join("\n\n");
    text.push('\n');
    text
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
    accent: &str,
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
    validate(&list)?;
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
    Ok(Content {
        html: Some(render_html(&list, accent)),
        text,
        blocks: Some(serde_json::to_string(&list).expect("blocks serialize")),
        text_manual,
    })
}

impl crate::store::Store {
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
    fn parse_reads_all_kinds_with_defaults() {
        let b = sample();
        assert_eq!(b.len(), 6);
        assert_eq!(
            b[0],
            Block::Heading {
                text: "Neues aus der Beispielpraxis".into(),
                align: Align::Left
            }
        );
        assert_eq!(
            b[5],
            Block::Spacer {
                size: SpacerSize::Large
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
        });
        let html = render_html(&b, "#0054a3");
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
    fn html_is_stable_for_same_blocks() {
        assert_eq!(
            render_html(&sample(), "#0054a3"),
            render_html(&sample(), "#0054a3")
        );
        assert_ne!(
            render_html(&sample(), "#0054a3"),
            render_html(&sample(), "#aa3300")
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
        assert!(validate(&sample()).is_ok());
        let e = validate(&[Block::Button {
            label: "Los".into(),
            url: "javascript:alert(1)".into(),
            align: Align::Left,
        }])
        .unwrap_err();
        assert!(e.starts_with("Baustein 1 (Knopf):"), "{e}");
        let e = validate(&[
            Block::Divider,
            Block::Text {
                text: "[hier](javascript:x)".into(),
                align: Align::Left,
            },
        ])
        .unwrap_err();
        assert!(e.starts_with("Baustein 2 (Text):"), "{e}");
        assert!(
            validate(&[Block::Heading {
                text: "  ".into(),
                align: Align::Left
            }])
            .is_err()
        );
        assert!(
            validate(&[Block::Button {
                label: "Bestätigen".into(),
                url: "{{confirm_link}}".into(),
                align: Align::Center
            }])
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
        let c = content(Some(&blocks), "", None, false, "#0054a3").unwrap();
        let list = parse(&blocks.to_string()).unwrap();
        assert_eq!(
            c.html.as_deref(),
            Some(render_html(&list, "#0054a3").as_str())
        );
        assert_eq!(c.text, "Hallo\n");
        assert_eq!(
            c.blocks.as_deref(),
            Some(r#"[{"type":"heading","text":"Hallo","align":"left"}]"#)
        );
        assert!(!c.text_manual);
        // Own text version stays.
        let c = content(Some(&blocks), "Eigener Text", None, true, "#0054a3").unwrap();
        assert_eq!(c.text, "Eigener Text");
        assert!(content(Some(&blocks), " ", None, true, "#0054a3").is_err());
        // Pasted HTML: as given, no blocks.
        let c = content(None, "T", Some("<p>x</p>"), false, "#0054a3").unwrap();
        assert_eq!(
            (c.html.as_deref(), c.blocks, c.text_manual),
            (Some("<p>x</p>"), None, true)
        );
        assert!(content(Some(&serde_json::json!([])), "", None, false, "#0054a3").is_err());
    }
}
