//! The footer of a newsletter as blocks (card 7B2A7130). A draft opens with the usual two lines, why the mail comes and
//! imprint with privacy policy; they are stored only once somebody changed them, so a draft nobody touched goes out as
//! before. What is only known when a mail goes to one reader stands in the stored mail as a code (`{{…}}`) that
//! `mailer::campaign_mail` fills in. A mail whose own footer has lost the unsubscribe link gets the usual one as well.

use super::*;

/// The personal unsubscribe link in blocks, HTML and text of a newsletter.
pub const UNSUBSCRIBE_CODE: &str = "{{unsubscribe_link}}";

/// The code of a footer line that takes its words from the settings.
pub const fn code_of(part: Part) -> &'static str {
    match part {
        Part::Reason => "{{footer_reason}}",
        Part::Contact => "{{footer_contact}}",
        Part::Legal => "{{footer_legal}}",
        Part::LinkFallback => "",
    }
}

pub(super) fn codes() -> FrameValues {
    FrameValues {
        logo: String::new(),
        reason: code_of(Part::Reason).into(),
        contact: code_of(Part::Contact).into(),
        legal: code_of(Part::Legal).into(),
    }
}

fn line(part: Part) -> Block {
    Block::Small {
        text: String::new(),
        part: Some(part),
        look: Default::default(),
    }
}

/// The lines every newsletter has without a footer of its own.
fn usual() -> [Block; 2] {
    [line(Part::Reason), line(Part::Legal)]
}

fn is_line(b: &Block) -> bool {
    matches!(b, Block::Small { part: Some(p), .. } if p.is_footer())
}

fn names_link(blocks: &[Block]) -> bool {
    serde_json::to_string(blocks).is_ok_and(|json| json.contains(UNSUBSCRIBE_CODE))
}

/// Whether the blocks bring a footer: one of its lines, or the unsubscribe link anywhere in the mail.
pub fn has_own_footer(blocks: &[Block]) -> bool {
    blocks.iter().any(is_line) || names_link(blocks)
}

/// An own footer without the way to unsubscribe; the mailer then adds the usual lines.
pub fn unsubscribe_link_missing(blocks: &[Block]) -> bool {
    let from_settings = |b: &Block| matches!(b, Block::Small { text, part: Some(Part::Reason), .. } if text.trim().is_empty());
    has_own_footer(blocks) && !blocks.iter().any(from_settings) && !names_link(blocks)
}

/// A draft as the editor and the assistant open it.
pub fn with_default_footer(mut blocks: Vec<Block>) -> Vec<Block> {
    if !blocks.is_empty() && !has_own_footer(&blocks) {
        blocks.extend(usual());
    }
    blocks
}

/// The stored blocks of a newsletter as JSON for the editor and the assistant: one that can still be changed shows its
/// footer lines too.
pub fn opened_blocks(json: &str, status: &str) -> Option<serde_json::Value> {
    if !matches!(status, "draft" | "paused") {
        return serde_json::from_str(json).ok();
    }
    match parse(json) {
        Ok(blocks) => serde_json::to_value(with_default_footer(blocks)).ok(),
        Err(_) => serde_json::from_str(json).ok(),
    }
}

/// A draft as it is stored: the usual footer, unchanged, is no footer of its own.
pub fn without_default_footer(mut blocks: Vec<Block>) -> Vec<Block> {
    let usual = usual();
    if blocks.ends_with(&usual) {
        let rest = blocks.len() - usual.len();
        if !has_own_footer(&blocks[..rest]) {
            blocks.truncate(rest);
        }
    }
    blocks
}

/// The text version of a draft, with the codes for what differs per reader.
pub fn draft_text(blocks: &[Block]) -> String {
    render_text_with(blocks, &|p| Some(code_of(p).to_string()))
}

/// HTML and text of a draft as they are stored; `own_text` is a text version the person wrote. It gets the lines of
/// an own footer below it unless it already names the way to unsubscribe.
pub fn draft_content(blocks: &[Block], ctx: &Context, own_text: Option<&str>) -> (String, String) {
    let text = match own_text {
        None => draft_text(blocks),
        Some(t) => {
            let names = t.contains(UNSUBSCRIBE_CODE) || t.contains(code_of(Part::Reason));
            let lines: Vec<Block> = blocks.iter().filter(|b| is_line(b)).cloned().collect();
            if names || lines.is_empty() {
                t.to_string()
            } else {
                format!("{}{}", t.trim_end(), draft_text(&lines))
            }
        }
    };
    (render_html(blocks, ctx), text)
}

/// The lines below the white card, on the same surface as the usual footer.
pub(super) fn below_card(lines: &[&Block]) -> String {
    let shown: String = lines
        .iter()
        .filter_map(|b| match b {
            Block::Small { text, part, look } => {
                let inner = if text.trim().is_empty() {
                    code_of((*part)?).to_string()
                } else {
                    small_lines(text, look.link_color.as_deref().unwrap_or("#1d4ed8"))
                };
                Some(format!(
                    "<p style=\"margin:0 0 {}px{}\">{inner}</p>\n",
                    look.space.unwrap_or(12),
                    look.words_css()
                ))
            }
            _ => None,
        })
        .collect();
    if shown.is_empty() {
        return shown;
    }
    format!("{}{shown}</div>\n", crate::mailer::FOOTER_OPEN)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(t: &str) -> Block {
        serde_json::from_value(serde_json::json!({"type": "text", "text": t})).unwrap()
    }

    #[test]
    fn an_untouched_footer_is_not_stored() {
        let plain = vec![text("Hallo")];
        let opened = with_default_footer(plain.clone());
        assert_eq!(opened.len(), 3);
        assert_eq!(without_default_footer(opened.clone()), plain);
        let ctx = Context::new("#0054a3");
        let value = serde_json::to_value(&opened).unwrap();
        let c = content(Some(&value), "", None, false, &ctx).unwrap();
        assert_eq!(c.html.unwrap(), render_html(&plain, &ctx));
        assert_eq!(c.text, "Hallo\n");
        assert_eq!(c.blocks, Some(serde_json::to_string(&plain).unwrap()));
    }

    #[test]
    fn a_changed_line_and_the_moved_link_are_stored() {
        let ctx = Context::new("#0054a3");
        let mut blocks = with_default_footer(vec![text("Hallo")]);
        blocks[1] = Block::Small {
            text: format!("Keine Lust mehr? [Abbestellen]({UNSUBSCRIBE_CODE})"),
            part: Some(Part::Reason),
            look: Default::default(),
        };
        let (html, plain) = draft_content(&blocks, &ctx, None);
        assert!(html.contains(&format!("href=\"{UNSUBSCRIBE_CODE}\"")));
        assert!(html.contains("{{footer_legal}}"));
        assert!(html.find("</table>\n<style>").unwrap() < html.find("Keine Lust").unwrap());
        assert_eq!(
            plain,
            format!(
                "Hallo\n\n-- \nKeine Lust mehr? Abbestellen ({UNSUBSCRIBE_CODE})\n{{{{footer_legal}}}}\n"
            )
        );
        assert!(!unsubscribe_link_missing(&blocks));
        // The link may stand anywhere; without it the editor says so.
        blocks.remove(1);
        assert!(unsubscribe_link_missing(&blocks));
        blocks[0] = text(&format!("Hallo [Tschüss]({UNSUBSCRIBE_CODE})"));
        assert!(!unsubscribe_link_missing(&blocks));
        // An own text version takes the lines along, once.
        let (_, own) = draft_content(&blocks[..1], &ctx, Some("Eigener Text"));
        assert_eq!(own, "Eigener Text");
        let opened = with_default_footer(vec![text("Hallo")]);
        let (_, own) = draft_content(&opened, &ctx, Some("Eigener Text"));
        assert_eq!(
            own,
            "Eigener Text\n\n-- \n{{footer_reason}}\n{{footer_legal}}\n"
        );
        assert_eq!(draft_content(&opened, &ctx, Some(&own)).1, own);
    }
}
