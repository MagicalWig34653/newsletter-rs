//! Mails to people who work with the newsletter (card 7B2A7130): the invitation to the administration and the report
//! after sending. They are edited like the mails to readers. Until somebody publishes a change they go out exactly as
//! the program has always written them (`admin_mail`, `verwaltung::link_mail`, `versand::report_mail`).

use super::*;
use crate::mail_blocks::or_usual;

pub const SETUP_LINK: Placeholder = Placeholder {
    code: "{{setup_link}}",
    label: "Einrichtungslink",
    required: true,
};
pub(super) const ADMIN_LINK: Placeholder = Placeholder {
    code: "{{admin_link}}",
    label: "Link zur Verwaltung",
    required: true,
};
pub const VALID_FOR: Placeholder = Placeholder {
    code: "{{valid_for}}",
    label: "Gültigkeit",
    required: false,
};
pub(super) const CAMPAIGN: Placeholder = Placeholder {
    code: "{{campaign}}",
    label: "Betreff des Newsletters",
    required: false,
};
pub(super) const SENT: Placeholder = Placeholder {
    code: "{{sent}}",
    label: "Gesendet",
    required: false,
};
pub(super) const SKIPPED: Placeholder = Placeholder {
    code: "{{skipped}}",
    label: "Übersprungen",
    required: false,
};
pub(super) const FAILED: Placeholder = Placeholder {
    code: "{{failed}}",
    label: "Nicht erreichbar",
    required: false,
};
pub(super) const UNREACHABLE: Placeholder = Placeholder {
    code: "{{unreachable}}",
    label: "Liste der Adressen",
    required: false,
};
pub(super) const REPORT_LINK: Placeholder = Placeholder {
    code: "{{report_link}}",
    label: "Link zum Bericht",
    required: false,
};

/// Values only these mails know, by placeholder. `advice` is what the program recommends about the addresses.
#[derive(Debug, Clone, Default)]
pub struct TeamValues {
    values: Vec<(&'static str, String)>,
    advice: Option<String>,
}

impl TeamValues {
    pub(super) fn of(values: Vec<(&'static str, String)>) -> TeamValues {
        TeamValues {
            values,
            advice: None,
        }
    }

    pub fn invitation(link: &str, valid_for: &str) -> TeamValues {
        TeamValues {
            values: vec![
                (SETUP_LINK.code, link.into()),
                (VALID_FOR.code, valid_for.into()),
            ],
            advice: None,
        }
    }

    pub fn access(link: &str) -> TeamValues {
        TeamValues {
            values: vec![(ADMIN_LINK.code, link.into())],
            advice: None,
        }
    }

    pub fn report(r: &crate::admin_mail::Report<'_>) -> TeamValues {
        let mut lines: Vec<String> = r
            .failed
            .iter()
            .map(|(address, reason)| format!("{address}: {reason}"))
            .collect();
        if r.failed_deleted > 0 {
            lines.push(crate::versand::deleted_note(
                r.failed_deleted,
                r.failed.len(),
            ));
        }
        TeamValues {
            values: vec![
                (CAMPAIGN.code, r.subject.into()),
                (SENT.code, r.sent.clone()),
                (SKIPPED.code, r.skipped.to_string()),
                (
                    FAILED.code,
                    (r.failed.len() as u64 + r.failed_deleted).to_string(),
                ),
                (UNREACHABLE.code, lines.join("\n")),
                (REPORT_LINK.code, r.link.into()),
            ],
            advice: r.hint.map(String::from),
        }
    }

    /// Fills in all values in one pass: a subject that looks like a placeholder stays a subject.
    pub(super) fn fill(&self, s: &str, escape: bool) -> String {
        if self.values.is_empty() {
            return s.to_string();
        }
        let mut out = String::new();
        let mut rest = s;
        while let Some(at) = rest.find("{{") {
            out.push_str(&rest[..at]);
            rest = &rest[at..];
            match self.values.iter().find(|(code, _)| rest.starts_with(code)) {
                Some((code, value)) => {
                    // A brace of a value never opens a placeholder for the next pass.
                    if escape {
                        out.push_str(
                            &html_escape(value)
                                .replace('\n', "<br>")
                                .replace("{{", "&#123;&#123;"),
                        );
                    } else {
                        out.push_str(value);
                    }
                    rest = &rest[code.len()..];
                }
                None => {
                    out.push_str("{{");
                    rest = &rest[2..];
                }
            }
        }
        out + rest
    }

    /// The mail with its list of addresses: gone when everybody was reached, with the program's advice below it
    /// unless the person wrote their own.
    pub(super) fn applied(&self, t: &Template) -> Option<Template> {
        let blocks = t.blocks.as_deref().filter(|_| !self.values.is_empty())?;
        let nobody = self
            .values
            .iter()
            .any(|(code, v)| *code == UNREACHABLE.code && v.is_empty());
        let new: Vec<Block> = blocks
            .iter()
            .filter(|b| !(nobody && matches!(b, Block::Unreachable { .. })))
            .cloned()
            .map(|b| match (b, &self.advice) {
                (Block::Unreachable { title, hint }, Some(advice)) => Block::Unreachable {
                    title,
                    hint: or_usual(&hint, advice).to_string(),
                },
                (b, _) => b,
            })
            .collect();
        let text = if t.text == crate::mail_blocks::render_text(blocks) {
            crate::mail_blocks::render_text(&new)
        } else {
            t.text.clone()
        };
        Some(Template {
            text,
            blocks: Some(new),
            ..t.clone()
        })
    }
}

fn small(text: &str, part: Option<Part>) -> Block {
    Block::Small {
        text: text.into(),
        part,
        look: Default::default(),
    }
}

/// What the editor opens: the words of the usual mail, every line a block.
pub(super) fn default_template(kind: Kind) -> Template {
    let whole = Block::Page {
        background: None,
        card: Default::default(),
        width: None,
        look: Default::default(),
        whole: true,
    };
    let help = || small("", Some(Part::LinkFallback));
    if kind == Kind::Invitation {
        return mail(
            "Ihr Zugang zur Newsletter-Verwaltung von {{customer}}",
            vec![
                whole,
                small("**{{customer}}**", None),
                heading_block("Ihr Zugang ist angelegt"),
                text_block(
                    "Guten Tag,\n\nfür Sie wurde ein Zugang zur Newsletter-Verwaltung angelegt. Über den Knopf \
                     wählen Sie, wie Sie sich künftig anmelden: mit einem Passwort oder mit einem Passkey \
                     (Fingerabdruck, Gesichtserkennung oder Geräte-PIN).",
                ),
                button_block("Anmeldung einrichten", SETUP_LINK.code),
                text_block("Der Link ist **{{valid_for}} gültig** und nur einmal verwendbar."),
                help(),
                text_block(crate::admin_mail::INVITATION_UNEXPECTED),
                text_block("Freundliche Grüße\n{{customer}}"),
            ],
        );
    }
    if kind == Kind::AccessNotice {
        // The usual notice is a plain text mail (`access_mail`), so the editor shows only its lines.
        return mail(
            "Ihr Zugang zur Newsletter-Verwaltung von {{customer}}",
            vec![
                whole,
                text_block(
                    "Guten Tag,\n\nSie haben jetzt auch Zugang zum Newsletter von {{customer}}. Sie melden sich \
                     wie gewohnt an und wählen oben den Newsletter:\n{{admin_link}}",
                ),
                text_block(
                    "Noch keine Anmeldung eingerichtet? Dann auf der Anmeldeseite „Passwort vergessen“ wählen.",
                ),
                text_block("Freundliche Grüße\n{{customer}}"),
            ],
        );
    }
    mail(
        "Versand abgeschlossen: {{campaign}}",
        vec![
            whole,
            small("**{{customer}}**", None),
            heading_block("Versand abgeschlossen"),
            text_block("Guten Tag,\n\nder Newsletter „{{campaign}}“ ist fertig verschickt."),
            Block::SendNumbers {
                sent: String::new(),
                skipped: String::new(),
                failed: String::new(),
            },
            Block::Unreachable {
                title: String::new(),
                hint: String::new(),
            },
            button_block("Bericht ansehen", REPORT_LINK.code),
            help(),
            small(
                "Diese Rückmeldung kommt automatisch vom Newsletter-System von {{customer}}.",
                None,
            ),
        ],
    )
}

/// An example report for preview and test mail.
pub(super) fn sample_report(link: &str) -> crate::admin_mail::Report<'_> {
    crate::admin_mail::Report {
        subject: "Neues im Januar",
        sent: "118 von 120".into(),
        skipped: 1,
        failed: vec![("person@example.test", "Postfach ist voll.")],
        failed_deleted: 0,
        hint: None,
        link,
    }
}

/// Whether the mail says the same as the usual one, so that this goes out.
pub(super) fn is_usual(kind: Kind, t: &Template) -> bool {
    let usual = default_template(kind);
    t.subject == usual.subject && t.blocks == usual.blocks && t.text == usual.text
}

/// The published own version of such a mail for one recipient; `None`: nobody changed it, the usual mail goes out.
/// `newsletter`: the one the mail belongs to; without one the customer's first.
pub async fn own_mail(
    store: &Store,
    kind: Kind,
    newsletter: Option<u64>,
    sender: &str,
    values: TeamValues,
    to: &str,
) -> Option<Mail> {
    let newsletter = match newsletter {
        Some(n) => n,
        None => store.newsletter_liste().await.ok()?.first()?.id,
    };
    // A mail that cannot be read is no reason to send none.
    let row = store
        .signup_mail(newsletter, kind)
        .await
        .inspect_err(|e| tracing::error!("Read team mail: {e}"))
        .ok()??;
    let t = row.live().filter(|t| !is_usual(kind, t))?;
    let customer = store.customer().await.ok()?;
    let footer = Footer {
        logo: store.newsletter_logo(&customer).await,
        images: store
            .block_logos(&customer, t.blocks.as_deref().unwrap_or_default())
            .await,
        ..footer(&customer)
    };
    let values = Values {
        customer: sender.into(),
        team: values,
        ..Values::default()
    };
    Some(render(&t, &values, &footer, customer.color(), to))
}

/// The settings behind contact and legal lines somebody adds; nothing comes below the mail by itself.
pub(super) fn footer(customer: &Customer) -> Footer {
    Footer {
        nothing_below: true,
        ..Footer::for_customer(customer)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn values(failed: Vec<(&str, &str)>) -> TeamValues {
        TeamValues::report(&crate::admin_mail::Report {
            subject: "{{customer}} & <Co>",
            sent: "1 von 2".into(),
            skipped: 0,
            failed,
            failed_deleted: 0,
            hint: Some("Bitte die Adressen prüfen."),
            link: "https://n.example.test/admin/campaigns/1",
        })
    }

    fn sent(t: &Template, team: TeamValues) -> Mail {
        let v = Values {
            customer: "Beispielpraxis".into(),
            team,
            ..Values::default()
        };
        render(
            t,
            &v,
            &Footer {
                nothing_below: true,
                ..Default::default()
            },
            "#0054a3",
            "a@example.test",
        )
    }

    #[test]
    fn report_shows_numbers_and_addresses_and_no_empty_list() {
        let t = default_template(Kind::SendReport);
        validate(Kind::SendReport, &t).unwrap();
        let m = sent(&t, values(vec![("x@example.test", "Postfach ist voll.")]));
        let html = m.html.unwrap();
        for words in [
            "x@example.test: Postfach ist voll.",
            "Bitte die Adressen prüfen.",
            "1 von 2",
        ] {
            assert!(
                html.contains(words) && m.body.contains(words),
                "{words}: {html}\n{}",
                m.body
            );
        }
        // The subject of a campaign is text, whatever it looks like.
        assert!(m.subject.contains("{{customer}} & <Co>"), "{}", m.subject);
        assert!(
            html.contains("&#123;&#123;customer}} &amp; &lt;Co&gt;"),
            "{html}"
        );
        let m = sent(&t, values(vec![]));
        assert!(!m.html.unwrap().contains("Nicht erreichbare Adressen"));
        assert!(!m.body.contains("Nicht erreichbare Adressen") && !m.body.contains("{{unreach"));
    }

    #[test]
    fn invitation_needs_its_link() {
        let mut t = default_template(Kind::Invitation);
        validate(Kind::Invitation, &t).unwrap();
        assert!(is_usual(Kind::Invitation, &t));
        let m = sent(
            &t,
            TeamValues::invitation("https://n.example.test/s?token=a", "48 Stunden"),
        );
        let html = m.html.unwrap();
        assert!(
            html.contains("href=\"https://n.example.test/s?token=a\""),
            "{html}"
        );
        assert!(html.contains("48 Stunden gültig"), "{html}");
        assert!(!html.contains("{{") && !m.body.contains("{{"), "{}", m.body);
        let blocks = t.blocks.as_mut().unwrap();
        blocks.retain(|b| !matches!(b, Block::Button { .. }));
        t.text = crate::mail_blocks::render_text(blocks);
        let (_, why) = validate(Kind::Invitation, &t).unwrap_err();
        assert!(
            why.contains("Einrichtungslink") && why.contains("anmelden"),
            "{why}"
        );
    }
}
