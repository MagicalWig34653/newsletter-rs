//! The other states of the reader pages (card 7B2A7130): confirming, unsubscribing, errors and pre-registration.
//! Readers see the words of the reader app until somebody publishes a page; from then on its blocks. Buttons, fields
//! and sentences that depend on the situation live in one block, `Block::Controls`. All exist once per customer, at
//! its first newsletter.

use super::*;

/// The words of a `Controls` block as the page starts with them; `None`: the page has no such part.
#[derive(Default)]
struct Words {
    waiting: Option<&'static str>,
    prompt: Option<String>,
    email_label: Option<&'static str>,
    button: Option<&'static str>,
    alternative: Option<&'static str>,
    second_button: Option<&'static str>,
}

fn controls(w: Words) -> Block {
    Block::Controls {
        waiting: w.waiting.map(String::from),
        prompt: w.prompt,
        email_label: w.email_label.map(String::from),
        button: w.button.map(String::from),
        alternative: w.alternative.map(String::from),
        second_button: w.second_button.map(String::from),
    }
}

fn note(text: &str) -> Block {
    Block::Note {
        text: text.into(),
        look: Default::default(),
    }
}

/// The page as readers know it, every line a block. `several`: with more than one newsletter it is named.
pub(super) fn default_template(kind: Kind, several: bool, has_topic: bool) -> Template {
    let named = if several {
        "für den Newsletter „{{newsletter}}“ "
    } else {
        ""
    };
    let link_request = || {
        controls(Words {
            email_label: Some("Ihre E-Mail-Adresse"),
            button: Some("Abmelde-Link senden"),
            ..Words::default()
        })
    };
    let close = || note("Sie können diese Seite schließen.");
    match kind {
        Kind::PagePendingSeveral => pending_several(),
        Kind::PageSignedUp => page(
            "Vielen Dank!",
            vec![
                text_block(&format!(
                    "Ihre Anmeldung ist eingegangen. Ab jetzt erhalten Sie unseren Newsletter{}.",
                    if has_topic { " mit {{topic}}" } else { "" }
                )),
                note(
                    "Haben Sie sich früher abgemeldet? Dann haben wir Ihnen eine E-Mail geschickt; erst der Klick \
                     darin meldet Sie wieder an. Abmelden können Sie sich jederzeit über den Link in jeder E-Mail.",
                ),
            ],
        ),
        Kind::PageConfirm => page(
            "Anmeldung bestätigen",
            vec![controls(Words {
                waiting: None,
                prompt: Some(format!(
                    "Bitte bestätigen Sie Ihre Anmeldung {named}mit dem Knopf."
                )),
                button: Some("Anmeldung bestätigen"),
                ..Words::default()
            })],
        )
        .with_waiting(&format!(
            "Einen Moment, Ihre Anmeldung {named}wird bestätigt …"
        )),
        Kind::PageAlready => page(
            "Sie sind schon angemeldet",
            vec![text_block(
                "Alles ist bereits bestätigt. Sie müssen nichts weiter tun.",
            )],
        ),
        Kind::PageUnsubscribe => page(
            "Vom Newsletter abmelden",
            vec![
                text_block(if several {
                    "Möchten Sie den Newsletter „{{newsletter}}“ nicht mehr erhalten? Dann klicken Sie bitte auf \
                     den Knopf."
                } else {
                    "Möchten Sie den Newsletter von {{customer}} nicht mehr erhalten? Dann klicken Sie bitte auf \
                     den Knopf."
                }),
                controls(Words {
                    button: Some("Abmelden"),
                    ..Words::default()
                }),
            ],
        ),
        Kind::PageUnsubscribeRequest => page(
            "Vom Newsletter abmelden",
            vec![
                text_block(
                    "Geben Sie Ihre E-Mail-Adresse ein, dann schicken wir Ihnen einen Abmelde-Link.",
                ),
                link_request(),
            ],
        ),
        Kind::PageUnsubscribeRequested => page(
            "Bitte prüfen Sie Ihr Postfach",
            vec![
                text_block(
                    "Wenn diese Adresse für unseren Newsletter angemeldet ist, haben wir Ihnen eine E-Mail mit \
                     einem Abmelde-Link geschickt. Bitte klicken Sie auf den Link darin.",
                ),
                note("Keine E-Mail bekommen? Bitte schauen Sie auch im Spam-Ordner nach."),
            ],
        ),
        Kind::PageUnsubscribeInvalid => page(
            "Dieser Link ist nicht mehr gültig",
            vec![
                text_block("Wir können diesen Abmelde-Link leider nicht zuordnen."),
                text_block(
                    "Geben Sie Ihre E-Mail-Adresse ein, dann schicken wir Ihnen einen neuen Abmelde-Link.",
                ),
                link_request(),
            ],
        ),
        Kind::PageClosed => page(
            "Zurzeit keine Anmeldung",
            vec![text_block("Hier ist gerade keine Anmeldung möglich.")],
        ),
        Kind::PageBusy => page(
            "Einen Moment bitte",
            vec![controls(Words {
                prompt: Some(
                    "Von Ihrem Internetanschluss kamen gerade sehr viele Anmeldungen. Bitte versuchen Sie es in \
                     einer Minute erneut."
                        .into(),
                ),
                alternative: Some(
                    "Zurzeit gehen zu viele Anmeldungen ein. Ihre Adresse wurde noch nicht eingetragen. Bitte \
                     versuchen Sie es in einer Stunde erneut.",
                ),
                button: Some("Zur Anmeldung"),
                ..Words::default()
            })],
        ),
        Kind::PageBusyUnsubscribe => page(
            "Einen Moment bitte",
            vec![controls(Words {
                prompt: Some(
                    "Von Ihrem Internetanschluss kamen gerade sehr viele Anfragen. Bitte versuchen Sie es in einer \
                     Minute erneut."
                        .into(),
                ),
                alternative: Some(
                    "Zurzeit gehen zu viele Anfragen ein. Bitte versuchen Sie es in einer Stunde erneut.",
                ),
                button: Some("Zurück zum Formular"),
                ..Words::default()
            })],
        ),
        Kind::PageError => page(
            "Das hat leider nicht geklappt",
            vec![
                text_block(
                    "Gerade gibt es eine Störung bei uns. Bitte versuchen Sie es später noch einmal.",
                ),
                controls(Words {
                    button: Some("Zur Anmeldung"),
                    ..Words::default()
                }),
            ],
        ),
        Kind::PageNotFound => page(
            "Seite nicht gefunden",
            vec![controls(Words {
                prompt: Some(
                    "Diese Seite gibt es leider nicht. Bitte prüfen Sie die Adresse oder melden Sie sich hier für \
                     unseren Newsletter an."
                        .into(),
                ),
                alternative: Some(
                    "Diese Seite gibt es leider nicht. Bitte prüfen Sie die Adresse.",
                ),
                button: Some("Zur Anmeldung"),
                ..Words::default()
            })],
        ),
        Kind::PageTagConfirm => page(
            "Eintrag bestätigen",
            vec![
                text_block("{{tag}}"),
                controls(Words {
                    prompt: Some("Bitte bestätigen Sie Ihren Eintrag mit dem Knopf.".into()),
                    button: Some("Bestätigen"),
                    ..Words::default()
                }),
            ],
        )
        .with_waiting("Einen Moment, Ihr Eintrag wird bestätigt …"),
        Kind::PageTagConfirmed => page("Ihr Eintrag ist bestätigt.", vec![close()]),
        Kind::PageTagLeave => page(
            "Nur diese Mails beenden",
            vec![
                text_block("Zu „{{tag}}“ bekommen Sie dann keine Mails mehr."),
                controls(Words {
                    prompt: Some("Ihr Newsletter-Abo bleibt bestehen.".into()),
                    button: Some("Nur diese Mails beenden"),
                    second_button: Some("Auch vom Newsletter abmelden"),
                    ..Words::default()
                }),
            ],
        ),
        Kind::PageTagLeft => page("Diese Mails sind beendet", vec![close()]),
        Kind::PageTagInvalid => page(
            "Dieser Link ist nicht mehr gültig.",
            vec![controls(Words {
                prompt: Some("Bitte tragen Sie sich auf der Website noch einmal ein.".into()),
                alternative: Some(
                    "Wenn Sie keine Mails mehr möchten, antworten Sie auf die Mail, die Sie bekommen haben.",
                ),
                ..Words::default()
            })],
        ),
        _ => unreachable!("{kind:?} has its default elsewhere"),
    }
}

impl Template {
    /// The sentence shown while the page confirms by itself.
    fn with_waiting(mut self, sentence: &str) -> Template {
        for b in self.blocks.iter_mut().flatten() {
            if let Block::Controls { waiting, .. } = b {
                *waiting = Some(sentence.into());
            }
        }
        self.text = crate::mail_blocks::render_text(self.blocks.as_deref().unwrap_or_default());
        self
    }
}

/// The published pages of these kinds as readers get them, by kind. `{{newsletter}}` and `{{tag}}` stay for the
/// reader app to fill in: only it knows which link was opened.
pub async fn own_pages(
    store: &Store,
    p: &PageInput<'_>,
) -> serde_json::Map<String, serde_json::Value> {
    let mut out = serde_json::Map::new();
    let Some(first) = store
        .newsletter_liste()
        .await
        .ok()
        .and_then(|l| l.into_iter().next())
    else {
        return out;
    };
    let topic = first.texte(p.customer).topic;
    for kind in Kind::ALL.into_iter().filter(|k| k.is_state()) {
        // A page that cannot be read is no reason to show none: the reader app has its own words.
        let Some(t) = store
            .signup_mail(first.id, kind)
            .await
            .inspect_err(|e| tracing::error!("Read reader page: {e}"))
            .ok()
            .flatten()
            .and_then(|row| row.live())
        else {
            continue;
        };
        let values = Values {
            customer: p.sender.into(),
            newsletter: "{{newsletter}}".into(),
            tag: "{{tag}}".into(),
            topic: topic.clone(),
            signup_link: p.signup_url.to_string(),
            ..Values::default()
        };
        let mut page = serde_json::json!(render_page(
            &t,
            &values,
            &page_settings(store, &t, p.customer).await
        ));
        page["newsletter"] = serde_json::json!(newsletter_name(&first));
        out.insert(kind.key().to_string(), page);
    }
    out
}
