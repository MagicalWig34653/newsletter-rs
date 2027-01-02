//! Card 7B2A7130: the texts that belong to no newsletter (mails about sign-in and accounts, the pages behind links that
//! lead nowhere) and the answer pages of forms sent without JavaScript. The installation ones are stored at the
//! newsletter the installation was set up with and edited in one place. Until somebody publishes a change each goes
//! out or shows exactly as the program has always written it.

use super::*;
use crate::mailer::Mail;

pub const PERSON: Placeholder = Placeholder {
    code: "{{person}}",
    label: "Name der Person",
    required: false,
};
pub const CODE: Placeholder = Placeholder {
    code: "{{code}}",
    label: "Code",
    required: true,
};
pub const ADDRESS_LINK: Placeholder = Placeholder {
    code: "{{address_link}}",
    label: "Bestätigungslink",
    required: true,
};
pub const NEW_ADDRESS: Placeholder = Placeholder {
    code: "{{new_address}}",
    label: "Neue Adresse",
    required: false,
};
pub const TIME: Placeholder = Placeholder {
    code: "{{time}}",
    label: "Zeitpunkt",
    required: false,
};
pub const DEVICE: Placeholder = Placeholder {
    code: "{{device}}",
    label: "Art der Anmeldung",
    required: false,
};
pub const LIST_NAME: Placeholder = Placeholder {
    code: "{{list_name}}",
    label: "Name des Newsletters",
    required: false,
};
pub const SENDER_ADDRESS: Placeholder = Placeholder {
    code: "{{sender_address}}",
    label: "Absender-Adresse",
    required: false,
};
pub const SERVER: Placeholder = Placeholder {
    code: "{{server}}",
    label: "Name des Mailservers",
    required: false,
};

const IGNORE: &str = "Wenn Sie nichts angefordert haben, können Sie diese E-Mail ignorieren; Ihre Anmeldung bleibt \
                      dann, wie sie ist.";

/// Subject and text of a mail as the program writes it.
fn usual_words(kind: Kind) -> (&'static str, String) {
    let link_mail = |subject, intro: &str| {
        (
            subject,
            format!(
                "Guten Tag,\n\n{intro}\n{{{{setup_link}}}}\n\nDer Link ist {{{{valid_for}}}} gültig und nur einmal \
                 verwendbar. {IGNORE}\n\nFreundliche Grüße\n{{{{customer}}}}\n"
            ),
        )
    };
    match kind {
        Kind::SignInReset => link_mail(
            "Neuer Zugangslink für die Newsletter-Verwaltung von {{customer}}",
            "die Verwaltung setzt Ihren Zugang zurück. Über diesen Link richten Sie ein neues Passwort oder einen \
             neuen Passkey ein. Bis dahin gilt der alte Zugang, danach nicht mehr:",
        ),
        Kind::SignInRecovery => link_mail(
            "Zugang zur Newsletter-Verwaltung von {{customer}}",
            "Sie (oder jemand mit Ihrer Adresse) haben „Passwort vergessen“ gewählt oder keinen Passkey zur \
             Hand. Über diesen Link richten Sie die Anmeldung neu ein:",
        ),
        Kind::SignInCode => (
            "Ihr Anmelde-Code ({{customer}})",
            "Guten Tag,\n\nIhr Anmelde-Code: {{code}}\n\nDer Code gilt 10 Minuten und nur für die Anmeldung, die \
             Sie gerade begonnen haben.\n\nWenn Sie sich nicht gerade anmelden, kennt jemand Ihr Passwort. Wählen \
             Sie dann auf der Anmeldeseite „Passwort vergessen“.\n\nFreundliche Grüße\n{{customer}}\n"
                .into(),
        ),
        Kind::NewDevice => (
            "Neue Anmeldung in der Newsletter-Verwaltung ({{customer}})",
            "Guten Tag,\n\nam {{time}} hat sich jemand auf einem neuen Gerät ({{device}}) mit Ihrem Zugang \
             angemeldet.\n\nWaren Sie das, ist nichts zu tun. Wenn nicht, wählen Sie auf der Anmeldeseite \
             „Passwort vergessen“: Ein neues Passwort beendet alle Anmeldungen.\n\nFreundliche \
             Grüße\n{{customer}}\n"
                .into(),
        ),
        Kind::AccountLocked => (
            "Anmeldung gesperrt: {{person}} ({{customer}})",
            "Guten Tag,\n\nfür den Zugang von {{person}} zur Newsletter-Verwaltung gab es sehr viele gescheiterte \
             Anmeldungen. Die Anmeldung ist deshalb für 60 Minuten gesperrt.\n\nDie Sperre endet von selbst. Wenn \
             {{person}} dringend hinein muss, hilft „Link per E-Mail anfordern“ auf der Anmeldeseite. Ist ein \
             Gerät verloren gegangen, sperren Sie den Zugang in der Verwaltung.\n\nFreundliche \
             Grüße\n{{customer}}\n"
                .into(),
        ),
        Kind::AddressConfirm => (
            "Bitte bestätigen: Ihre neue Anmelde-Adresse ({{customer}})",
            "Guten Tag {{person}},\n\nfür Ihren Zugang zur Newsletter-Verwaltung soll künftig diese Adresse gelten. \
             Bitte bestätigen Sie das über diesen Link:\n{{address_link}}\n\nDer Link ist 60 Minuten gültig und \
             nur einmal verwendbar. Bis dahin bleibt alles beim Alten. Wenn Sie nichts geändert haben, können Sie \
             diese E-Mail ignorieren.\n\nFreundliche Grüße\n{{customer}}\n"
                .into(),
        ),
        Kind::AddressChanged => (
            "Ihre Anmelde-Adresse wurde geändert ({{customer}})",
            "Guten Tag,\n\nfür Ihren Zugang zur Newsletter-Verwaltung gilt ab jetzt die Adresse \
             {{new_address}}.\n\nWenn Sie das nicht waren, melden Sie sich bitte sofort bei Ihrer \
             Verwaltung.\n\nFreundliche Grüße\n{{customer}}\n"
                .into(),
        ),
        Kind::DeleteCode => (
            "Code zum endgültigen Löschen",
            "Guten Tag,\n\nder Assistent soll den Newsletter „{{list_name}}“ endgültig löschen. Das lässt sich \
             nicht rückgängig machen.\n\nCode: {{code}}\n\nNennen Sie den Code nur, wenn Sie das wirklich \
             wollen. Er gilt 30 Minuten.\n"
                .into(),
        ),
        Kind::SenderProbe => (
            "Test-Mail von „{{customer}}“",
            "Guten Tag,\n\ndiese Test-Mail prüft die Unterschrift des Absenders {{customer}} \
             <{{sender_address}}>.\n\nSo geht es weiter: Wählen Sie bei dieser Mail „Original anzeigen“ (heißt \
             auch „Nachrichtenquelle“ oder „Original herunterladen“) und speichern Sie sie als Datei oder \
             kopieren Sie den ganzen Text. Geben Sie ihn in der Verwaltung unter „Absender“ zur Prüfung \
             zurück.\n"
                .into(),
        ),
        Kind::ServerTest => (
            "Test-Mail über „{{server}}“",
            "Guten Tag,\n\ndiese Test-Mail kommt über den Mailserver „{{server}}“.\nAbsender: {{customer}} \
             <{{sender_address}}>\n\nIst sie angekommen, ist der Mailserver richtig eingerichtet.\n"
                .into(),
        ),
        _ => ("", String::new()),
    }
}

/// What the editor opens: the words of the usual mail, every paragraph a block.
pub(super) fn mail_template(kind: Kind) -> Template {
    let (subject, body) = usual_words(kind);
    let mut blocks = vec![Block::Page {
        background: None,
        card: Default::default(),
        width: None,
        look: Default::default(),
        whole: true,
    }];
    blocks.extend(body.trim_end().split("\n\n").map(text_block));
    mail(subject, blocks)
}

pub(super) fn placeholders(kind: Kind) -> Vec<Placeholder> {
    let mut out = vec![CUSTOMER];
    out.extend(match kind {
        Kind::SignInReset | Kind::SignInRecovery => vec![team::SETUP_LINK, team::VALID_FOR],
        Kind::SignInCode => vec![CODE],
        Kind::NewDevice => vec![TIME, DEVICE],
        Kind::AccountLocked => vec![PERSON],
        Kind::AddressConfirm => vec![PERSON, ADDRESS_LINK],
        Kind::AddressChanged => vec![NEW_ADDRESS],
        Kind::DeleteCode => vec![CODE, LIST_NAME],
        Kind::SenderProbe => vec![SENDER_ADDRESS],
        Kind::ServerTest => vec![SERVER, SENDER_ADDRESS],
        _ => vec![],
    });
    out
}

/// Example values for preview and test mail.
pub(super) fn sample_values(kind: Kind, link: &str) -> Vec<(&'static str, String)> {
    placeholders(kind)
        .iter()
        .filter(|p| p.code != CUSTOMER.code)
        .map(|p| {
            let v = match p.code {
                c if c == team::SETUP_LINK.code || c == ADDRESS_LINK.code => link,
                c if c == team::VALID_FOR.code => "48 Stunden",
                c if c == CODE.code => "123456",
                c if c == PERSON.code => "Kim Beispiel",
                c if c == NEW_ADDRESS.code => "neu@example.test",
                c if c == TIME.code => "02.01.2027 um 09:30 Uhr",
                c if c == DEVICE.code => "Passkey",
                c if c == LIST_NAME.code => "Beispiel-Neuigkeiten",
                c if c == SENDER_ADDRESS.code => "post@example.test",
                c if c == SERVER.code => "Beispiel-Mailserver",
                _ => "",
            };
            (p.code, v.to_string())
        })
        .collect()
}

/// The mail as the program writes it, values filled in.
pub(super) fn usual_mail(
    kind: Kind,
    sender: &str,
    values: &[(&'static str, String)],
    to: &str,
) -> Mail {
    let (subject, body) = usual_words(kind);
    let team = TeamValues::of(values.to_vec());
    let fill = |s: &str| team.fill(&s.replace(CUSTOMER.code, sender), false);
    Mail {
        to: to.to_string(),
        subject: fill(subject),
        body: fill(&body),
        headers: vec![],
        html: None,
        inline: vec![],
    }
}

/// A mail about an account or the installation: the published own words, otherwise the usual ones.
pub async fn account_mail(
    store: &Store,
    kind: Kind,
    sender: &str,
    values: Vec<(&'static str, String)>,
    to: &str,
) -> Mail {
    let store = store.fuer(crate::mailserver::MANDANT);
    match own(&store, kind).await {
        Some((t, customer)) => {
            let footer = Footer {
                images: store
                    .block_logos(&customer, t.blocks.as_deref().unwrap_or_default())
                    .await,
                ..bare_footer()
            };
            let values = Values {
                customer: sender.into(),
                team: TeamValues::of(values),
                ..Values::default()
            };
            let mut mail = render(&t, &values, &footer, customer.color(), to);
            // The link stands in the words here, not behind a button: on a phone it wraps instead of pushing the mail
            // wider than the screen.
            mail.html = mail.html.map(wrap_long_words);
            mail
        }
        None => usual_mail(kind, sender, &values, to),
    }
}

fn wrap_long_words(html: String) -> String {
    html.replacen(
        "style=\"margin:0;padding:0;",
        "style=\"word-break:break-word;margin:0;padding:0;",
        1,
    )
}

/// Nothing of any newsletter around an installation text: no contact or legal lines, no logo by itself.
pub(super) fn bare_footer() -> Footer {
    Footer {
        nothing_below: true,
        ..Footer::default()
    }
}

/// The published own version of an installation text, with the newsletter it is stored at. A text that cannot be read
/// is no reason to send or show nothing.
async fn own(store: &Store, kind: Kind) -> Option<(Template, Customer)> {
    let newsletter = store.newsletter_liste().await.ok()?.first()?.id;
    let row = store
        .signup_mail(newsletter, kind)
        .await
        .inspect_err(|e| tracing::error!("Read installation text: {e}"))
        .ok()??;
    let t = row.live().filter(|t| !is_usual(kind, t))?;
    Some((t, store.customer().await.ok()?))
}

/// Whether the mail says the same as the usual one, so that this goes out.
pub(super) fn is_usual(kind: Kind, t: &Template) -> bool {
    let usual = mail_template(kind);
    t.subject == usual.subject && t.blocks == usual.blocks && t.text == usual.text
}

/// The pages of the installation and the answers to forms sent without JavaScript, as the editor opens them.
pub(super) fn page_template(kind: Kind) -> Template {
    let signup = || button_block("Zur Anmeldeseite", SIGNUP_LINK.code);
    match kind {
        Kind::PageListGone => page(
            "Diese Liste gibt es nicht mehr, Sie bekommen keine Mails mehr.",
            vec![text_block(
                "Den Newsletter, aus dem dieser Link stammt, gibt es nicht mehr. Sie müssen nichts tun.",
            )],
        ),
        Kind::PageFormGone => page(
            "Dieses Formular gibt es nicht mehr",
            vec![text_block(
                "Ihre Anmeldung ist nicht angekommen, es wurde nichts gespeichert.",
            )],
        ),
        Kind::PageFormFailed => page(
            "Das hat gerade nicht geklappt",
            vec![text_block(
                "Ihre Anmeldung ist nicht angekommen, es wurde nichts gespeichert. Bitte versuchen Sie es später \
                 noch einmal.",
            )],
        ),
        Kind::PageTestMail => page(
            "Das war eine Test-Mail",
            vec![
                text_block(
                    "Dieser Link funktioniert nur in der echten Mail. Hier ist nichts passiert: niemand wurde \
                     angemeldet, bestätigt oder abgemeldet.",
                ),
                text_block("Sie können dieses Fenster schließen."),
            ],
        ),
        Kind::PageFormLimit => page(
            "Das waren zu viele Versuche",
            vec![text_block(
                "Ihre Anmeldung ist nicht angekommen, es wurde nichts gespeichert. Bitte warten Sie kurz.",
            )],
        ),
        _ => page(
            "Ihre Anmeldung ist noch nicht angekommen",
            vec![
                text_block(
                    "Ein Teil des Formulars konnte nicht geladen werden, deshalb wurde nichts gespeichert. Bitte \
                     gehen Sie zurück, laden Sie die Seite neu und versuchen Sie es noch einmal.",
                ),
                signup(),
            ],
        ),
    }
}

/// The words of a page for a request without JavaScript, once somebody published own ones; `None`: nobody changed it,
/// the server answers as it always has. `p.customer` is the newsletter the request belongs to; a page of the
/// installation ignores it. A state page is stored once per customer, whatever newsletter it names.
pub async fn published_page(store: &Store, kind: Kind, p: &PageInput<'_>) -> Option<Page> {
    let store = store.fuer(if kind.is_installation() {
        crate::mailserver::MANDANT
    } else {
        p.customer.id
    });
    let first = store.newsletter_liste().await.ok()?.into_iter().next()?;
    let several = p.newsletter.unwrap_or(&first);
    let stored = if kind.is_state() || kind.is_plain_page() || kind.is_installation() {
        first.id
    } else {
        several.id
    };
    let mut t = store
        .signup_mail(stored, kind)
        .await
        .inspect_err(|e| tracing::error!("Read page: {e}"))
        .ok()??
        .live()?;
    let values = Values {
        customer: p.sender.into(),
        newsletter: newsletter_name(several),
        tag: p.tag.into(),
        topic: several.texte(p.customer).topic,
        signup_link: p.signup_url.to_string(),
        ..Values::default()
    };
    if !p.customer.signup_page || kind.is_installation() {
        without_signup_link(&mut t);
    }
    let settings = if kind.is_installation() {
        let blocks = t.blocks.as_deref().unwrap_or_default();
        PageSettings {
            ctx: store.mail_context(blocks, "").await.ok()?,
            logo: None,
        }
    } else {
        page_settings(&store, &t, p.customer).await
    };
    Some(render_page(&t, &values, &settings))
}

const STYLE: &str = "html{color-scheme:light dark}\
    body{margin:0;min-height:100vh;display:grid;place-items:center;padding:1.5rem;box-sizing:border-box;\
    font:16px/1.5 system-ui,-apple-system,'Segoe UI',Roboto,sans-serif;background:#f6f7f9;color:#1b1f24}\
    main{box-sizing:border-box;max-width:30rem;width:100%;background:#fff;border:1px solid #d9dde3;\
    border-radius:.75rem;padding:1.75rem;overflow-wrap:break-word}\
    h1{font-size:1.4rem;line-height:1.25;margin:0 0 .75rem}h2{font-size:1.2rem;margin:0 0 .75rem}\
    p{margin:0 0 .75rem}main>:last-child{margin-bottom:0}a{color:var(--accent)}img{max-width:100%;height:auto}\
    .page-center{text-align:center}.page-right{text-align:right}.page-small{font-size:.875rem;color:#59616c;\
    font-style:normal}.page-note{margin:0 0 .75rem;padding:.875rem 1rem;border-left:4px solid var(--accent);\
    border-radius:4px;background:#f6f7f9}.page-note>:last-child{margin-bottom:0}\
    .page-actions{margin:1.25rem 0 .75rem}.page-button,button{display:inline-flex;align-items:center;\
    justify-content:center;box-sizing:border-box;width:100%;min-height:54px;padding:.75rem 1.5rem;border:0;\
    border-radius:8px;background:var(--accent);color:#fff;font:600 1.0625rem/1.375 system-ui,sans-serif;\
    text-align:center;text-decoration:none;cursor:pointer}a.page-button{color:#fff}\
    .page-divider{border:0;border-top:1px solid #d9dde3;margin:1.25rem 0}.page-spacer-small{height:.5rem}\
    .page-spacer-medium{height:1.5rem}.page-spacer-large{height:3rem}\
    .page-columns{display:grid;grid-template-columns:repeat(auto-fit,minmax(12rem,1fr));gap:1.5rem}\
    @media(prefers-color-scheme:dark){body{background:#14171b;color:#e8eaed}\
    main{background:#1d2126;border-color:#343a42}a{color:#7db4f0}.page-small{color:#a6aeb8}\
    .page-note{background:#14171b}}";

/// A page without script, styled like the reader pages: calm, centred, light or dark by the visitor's setting. `main`
/// is HTML the program built (escaped).
pub fn document(title: &str, main: &str, accent: &str) -> String {
    let accent = crate::theme::palette(accent).light[0].clone();
    let title = crate::util::html_escape(title);
    format!(
        "<!doctype html><html lang=\"de\"><head><meta charset=\"utf-8\">\
         <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\
         <meta name=\"color-scheme\" content=\"light dark\"><title>{title}</title>\
         <style>:root{{--accent:{accent}}}{STYLE}</style></head><body><main>{main}</main></body></html>"
    )
}

/// The parts of a page of blocks as the body of [`document`]; `form` stands where the page has its buttons.
pub fn page_body(page: &Page, sender: &str, form: &str) -> String {
    let esc = crate::util::html_escape;
    let mut out = String::new();
    if let Some(top) = page.whole.as_ref().and_then(|w| w.top.as_ref()) {
        match &top.logo {
            Some(l) => out.push_str(&format!(
                "<p class=\"page-figure\">{}</p>",
                crate::mail_blocks::page_logo_html(&l.src, &l.alt, (l.width, l.height), None)
            )),
            None => out.push_str(&format!("<p><strong>{}</strong></p>", esc(sender))),
        }
    }
    out.push_str(&format!("<h1>{}</h1>", esc(&page.title)));
    out.push_str(&page.html);
    out.push_str(form);
    out.push_str(&page.after);
    if let Some(w) = &page.whole {
        out.push_str(&w.after);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_link_in_an_edited_account_mail_wraps() {
        let t = mail_template(Kind::SignInRecovery);
        let mail = render(
            &t,
            &Values::default(),
            &bare_footer(),
            "#0054a3",
            "a@example.test",
        );
        let html = wrap_long_words(mail.html.unwrap_or_default());
        let body = &html[html.find("<body").unwrap_or_default()..];
        let tag = body.split('>').next().unwrap_or_default();
        assert!(tag.contains("word-break:break-word"), "{tag}");
    }
}
