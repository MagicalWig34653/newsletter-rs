//! HTML version of the mails to people with access to the administration: one shared layout on top of the
//! frame of the system mails (table layout, light and dark, nothing loaded from outside). The text version
//! is written by the caller and says the same.

use crate::mail_blocks::{Align, Block, Context, render_part};
use crate::signup_mails::{Footer, system_frame};
use crate::util::html_escape;

const INK: &str = "#1f2328";

/// Closing note of the invitation, the same in the text and the HTML version.
pub const INVITATION_UNEXPECTED: &str = "Sie haben nicht mit dieser Einladung gerechnet? Dann können Sie die \
E-Mail ignorieren; ohne Ihr Zutun wird keine Anmeldung eingerichtet.";

fn paragraph(html: &str) -> String {
    format!("<p style=\"margin:0 0 16px\">{html}</p>\n")
}

/// Sender with a short accent bar, then the heading.
fn head(sender: &str, title: &str, ctx: &Context) -> String {
    let color = crate::theme::palette(&ctx.accent).light[0].clone();
    format!(
        "<table role=\"presentation\" cellpadding=\"0\" cellspacing=\"0\" border=\"0\" style=\"margin:0 0 12px\"><tr>\
         <td bgcolor=\"{color}\" width=\"48\" height=\"5\" style=\"width:48px;height:5px;font-size:0;line-height:0;\
         background:{color};border-radius:3px\">&nbsp;</td></tr></table>\n\
         <p class=\"nl-small\" style=\"margin:0 0 20px;font-size:14px;font-weight:bold;color:#5f6670\">{}</p>\n\
         <h1 style=\"margin:0 0 16px;font-size:24px;line-height:1.3;color:{INK}\">{}</h1>\n",
        html_escape(sender),
        html_escape(title)
    )
}

fn button(label: &str, url: &str, ctx: &Context) -> String {
    render_part(
        &Block::Button {
            label: label.to_string(),
            url: url.to_string(),
            align: Align::Left,
            fill: None,
            radius: None,
            padding: None,
            look: Default::default(),
        },
        ctx,
    )
}

/// The address under the button, for programs that show no button.
fn link_to_copy(url: &str) -> String {
    let url = html_escape(url);
    format!(
        "<p class=\"nl-small\" style=\"margin:0 0 16px;font-size:13px;color:#5f6670\">\
         Falls der Knopf nicht geht, diese Adresse in den Browser kopieren:<br>\
         <a href=\"{url}\" style=\"color:inherit;word-break:break-all\">{url}</a></p>\n"
    )
}

/// `closing` is the last line of the text version where it has one.
fn frame(closing: String, body: &str, accent: &str) -> String {
    let footer = Footer {
        reason: closing,
        ..Footer::default()
    };
    system_frame(body, &footer, accent)
}

/// Invitation: short text, button, how long the link works, the link to copy.
pub fn invitation(sender: &str, accent: &str, link: &str, valid: &str) -> String {
    let ctx = Context::new(accent);
    let body = [
        head(sender, "Ihr Zugang ist angelegt", &ctx),
        paragraph("Guten Tag,"),
        paragraph(
            "für Sie wurde ein Zugang zur Newsletter-Verwaltung angelegt. Über den Knopf wählen Sie, wie Sie \
             sich künftig anmelden: mit einem Passwort oder mit einem Passkey (Fingerabdruck, \
             Gesichtserkennung oder Geräte-PIN).",
        ),
        button("Anmeldung einrichten", link, &ctx),
        paragraph(&format!(
            "Der Link ist <strong>{valid} gültig</strong> und nur einmal verwendbar."
        )),
        link_to_copy(link),
        paragraph(
            INVITATION_UNEXPECTED,
        ),
        paragraph(&format!("Freundliche Grüße<br>{}", html_escape(sender))),
    ]
    .concat();
    frame(String::new(), &body, accent)
}

/// What the report mail says.
pub struct Report<'a> {
    pub subject: &'a str,
    pub sent: String,
    pub skipped: u64,
    /// (address, reason)
    pub failed: Vec<(&'a str, &'a str)>,
    /// Failed recipients deleted since, not listed.
    pub failed_deleted: u64,
    pub hint: Option<&'a str>,
    pub link: &'a str,
}

/// Report after a campaign: table of numbers, unreachable addresses, button to the full report.
pub fn report(sender: &str, accent: &str, r: &Report<'_>) -> String {
    let ctx = Context::new(accent);
    let row = |label: &str, value: &str| {
        format!(
            "<tr><td style=\"padding:10px 12px 10px 0;border-bottom:1px solid #b8bec6\">{label}</td>\
             <td align=\"right\" style=\"padding:10px 0;border-bottom:1px solid #b8bec6;font-size:20px;\
             font-weight:bold;white-space:nowrap\">{}</td></tr>",
            html_escape(value)
        )
    };
    let mut body = head(sender, "Versand abgeschlossen", &ctx);
    body.push_str(&paragraph("Guten Tag,"));
    body.push_str(&paragraph(&format!(
        "der Newsletter „<strong>{}</strong>“ ist fertig verschickt.",
        html_escape(r.subject)
    )));
    body.push_str(&format!(
        "<table width=\"100%\" cellpadding=\"0\" cellspacing=\"0\" border=\"0\" style=\"margin:0 0 20px\">{}{}{}</table>\n",
        row("Gesendet", &r.sent),
        row("Übersprungen (inzwischen abgemeldet)", &r.skipped.to_string()),
        row(
            "Nicht erreichbar",
            &(r.failed.len() as u64 + r.failed_deleted).to_string()
        ),
    ));
    if !r.failed.is_empty() {
        body.push_str(&paragraph("<strong>Nicht erreichbare Adressen</strong>"));
        for (address, reason) in &r.failed {
            body.push_str(&paragraph(&format!(
                "<span style=\"word-break:break-all;font-weight:bold\">{}</span><br>{}",
                html_escape(address),
                html_escape(reason)
            )));
        }
    }
    if r.failed_deleted > 0 {
        body.push_str(&paragraph(&crate::versand::deleted_note(
            r.failed_deleted,
            r.failed.len(),
        )));
    }
    if let Some(h) = r.hint {
        body.push_str(&paragraph(&html_escape(h)));
    }
    body.push_str(&button("Bericht ansehen", r.link, &ctx));
    body.push_str(&link_to_copy(r.link));
    let closing =
        format!("Diese Rückmeldung kommt automatisch vom Newsletter-System von {sender}.");
    frame(closing, &body, accent)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_and_subjects_are_escaped_and_nothing_is_loaded() {
        let sender = "Praxis <O'Neil>";
        let invite = invitation(
            sender,
            "#ffee00",
            "https://example.test/x?token=a",
            "48 Stunden",
        );
        let report = report(
            sender,
            "#ffee00",
            &Report {
                subject: "<b>Neu</b>",
                sent: "1 von 2".into(),
                skipped: 0,
                failed_deleted: 0,
                failed: vec![("<x>@example.test", "Postfach ist voll.")],
                hint: None,
                link: "https://example.test/admin/campaigns/1?newsletter=1",
            },
        );
        for html in [&invite, &report] {
            assert!(html.contains("Praxis &lt;O&#39;Neil&gt;"), "{html}");
            assert!(!html.contains("<O'") && !html.contains("<img") && !html.contains("url("));
            // A very light accent is darkened so that the white button label stays readable.
            assert!(!html.contains("bgcolor=\"#ffee00\""), "{html}");
        }
        assert!(report.contains("&lt;b&gt;Neu") && report.contains("&lt;x&gt;@example.test"));
    }
}
