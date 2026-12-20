//! Mails: Inhalte der Bestätigungs- und Willkommens-Mail sowie Versand per SMTP.

use crate::config::SmtpTls;
use crate::mailserver::Mailserver;
use crate::schluessel::Schluessel;
use crate::store::{Contact, confirm_ttl};
use lettre::message::Mailbox;

/// Eine zu versendende Mail (nur Text).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mail {
    pub to: String,
    pub subject: String,
    pub body: String,
    /// Zusätzliche Kopfzeilen, z. B. List-Unsubscribe.
    pub headers: Vec<(String, String)>,
    /// HTML-Fassung; gesetzt ergibt das eine multipart/alternative-Mail.
    pub html: Option<String>,
}

/// Fehler beim Versand: vorübergehend (erneut versuchen) oder endgültig.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SendError {
    Temporary(String),
    Permanent(String),
    /// Der Versand kann erst weiter, wenn jemand etwas ändert (Ziel freigeben, Passwort eintragen). Ein Newsletter
    /// wartet dann ohne Obergrenze und ohne einen Versuch zu verbrauchen. Der Text nennt nur Grund und Weg; was daraus
    /// folgt (Versand wartet, Test-Mail erneut senden), sagt der Aufrufer.
    Wartet(String),
}

impl std::fmt::Display for SendError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SendError::Temporary(e) | SendError::Permanent(e) | SendError::Wartet(e) => {
                f.write_str(e)
            }
        }
    }
}

impl std::error::Error for SendError {}

/// Versendet Mails über einen Mailserver aus der Verwaltung (Absender, Antwort-an und Zugang kommen von dort).
#[async_trait::async_trait]
pub trait Mailer: Send + Sync {
    async fn send(&self, ms: &Mailserver, mail: Mail) -> Result<(), SendError>;
}

/// Text des Abmelde-Links; bei mehreren Newslettern nennt er den, um den es geht.
pub fn abmelde_text(liste: Option<&str>) -> String {
    match liste {
        Some(name) => format!("Von „{name}“ abmelden"),
        None => "Vom Newsletter abmelden".into(),
    }
}

/// Bestätigungs-Mail der Anmeldung. `liste` ist der Name des Newsletters, wenn der Kunde mehrere hat.
pub fn confirm_mail(sender_name: &str, liste: Option<&str>, to: &str, link: &str) -> Mail {
    let (subject, wofuer) = match liste {
        Some(name) => (
            format!("Bitte bestätigen Sie Ihre Anmeldung: {name}"),
            format!("„{name}“ von {sender_name}"),
        ),
        None => (
            "Bitte bestätigen Sie Ihre Newsletter-Anmeldung".into(),
            format!("Newsletter von {sender_name}"),
        ),
    };
    let an = if liste.is_some() { "an" } else { "am" };
    let tage = confirm_ttl().num_days();
    Mail {
        to: to.to_string(),
        subject,
        body: format!(
            "Guten Tag,\n\n\
             vielen Dank für Ihr Interesse {an} {wofuer}.\n\n\
             Bitte bestätigen Sie Ihre Anmeldung über diesen Link:\n\
             {link}\n\n\
             Der Link ist {tage} Tage gültig. Wenn Sie sich nicht angemeldet haben, können Sie diese E-Mail einfach \
             ignorieren. Sie erhalten dann keine weiteren Nachrichten von uns.\n\n\
             Freundliche Grüße\n\
             Ihr Team von {sender_name}\n"
        ),
        headers: vec![],
        html: None,
    }
}

/// Bestätigungs-Mail einer Vormerkung: Betreff und Text des Tags (sonst neutrale Vorschläge), darunter immer
/// die Links zum Bestätigen und Austragen.
pub fn vormerk_mail(
    sender_name: &str,
    to: &str,
    tag: &crate::tags::Tag,
    links: (String, String),
) -> Mail {
    let fuellen = |s: &str| {
        s.replace("{{tag}}", &tag.name)
            .replace("{{kunde}}", sender_name)
    };
    let text = fuellen(tag.mail_text.as_deref().unwrap_or(crate::tags::MAIL_TEXT));
    let (ja, nein) = links;
    Mail {
        to: to.to_string(),
        subject: fuellen(
            tag.mail_betreff
                .as_deref()
                .unwrap_or(crate::tags::MAIL_BETREFF),
        ),
        body: format!("{text}\n\nBestätigen:\n{ja}\n\nAustragen:\n{nein}\n"),
        headers: vec![],
        html: None,
    }
}

/// Willkommens-Mail nach der Bestätigung, mit Abmelde-Link und List-Unsubscribe-Kopfzeilen.
/// `topic` sagt, worüber der Newsletter informiert; leer ergibt einen Satz ohne Zusatz.
pub fn welcome_mail(
    sender_name: &str,
    liste: Option<&str>,
    topic: &str,
    contact: &Contact,
    public_url: &str,
) -> Mail {
    let (link, headers) = crate::links::unsubscribe(
        public_url,
        contact.unsubscribe_token.as_deref().unwrap_or_default(),
    );
    let topic = if topic.is_empty() {
        String::new()
    } else {
        format!(" mit {topic}")
    };
    let (subject, was, abmeldesatz) = match liste {
        Some(name) => (
            format!("Willkommen: {name}"),
            format!("den Newsletter „{name}“"),
            "Sie können sich von diesem Newsletter jederzeit hier abmelden:",
        ),
        None => (
            format!("Willkommen beim Newsletter von {sender_name}"),
            "unseren Newsletter".to_string(),
            "Sie können sich jederzeit hier vom Newsletter abmelden:",
        ),
    };
    Mail {
        to: contact.email.clone(),
        subject,
        body: format!(
            "Guten Tag,\n\n\
             Ihre Anmeldung ist bestätigt. Ab jetzt erhalten Sie {was}{topic}.\n\n\
             {abmeldesatz}\n\
             {link}\n\n\
             Freundliche Grüße\n\
             Ihr Team von {sender_name}\n"
        ),
        headers,
        html: None,
    }
}

/// Info mail when an address that is already confirmed signs up again (the form answers neutrally, as for every
/// signup). `tag` is the tag the new signup added; without it nothing changed. With the unsubscribe link and
/// List-Unsubscribe headers. Default text of the reader system mail „Sie sind schon angemeldet“
/// (docs/konzept/mail-editor-everywhere.md); when it is sent is decided by the signup logic.
pub fn already_subscribed_mail(
    sender_name: &str,
    liste: Option<&str>,
    tag: Option<&str>,
    contact: &Contact,
    public_url: &str,
) -> Mail {
    let (link, headers) = crate::links::unsubscribe(
        public_url,
        contact.unsubscribe_token.as_deref().unwrap_or_default(),
    );
    let (subject, was) = match liste {
        Some(name) => (
            format!("Sie sind schon angemeldet: {name}"),
            format!("den Newsletter „{name}“ von {sender_name}"),
        ),
        None => (
            "Sie sind schon angemeldet".to_string(),
            format!("den Newsletter von {sender_name}"),
        ),
    };
    let neu = match tag {
        Some(t) => format!("Ab jetzt erhalten Sie zusätzlich Informationen zu „{t}“."),
        None => "Es ändert sich nichts, und Sie müssen nichts tun.".to_string(),
    };
    Mail {
        to: contact.email.clone(),
        subject,
        body: format!(
            "Guten Tag,\n\n\
             mit dieser Adresse hat sich gerade jemand für {was} eingetragen. Sie sind schon angemeldet. {neu}\n\n\
             Wenn Sie den Newsletter nicht mehr möchten, können Sie sich hier abmelden:\n\
             {link}\n\n\
             Freundliche Grüße\n\
             Ihr Team von {sender_name}\n"
        ),
        headers,
        html: None,
    }
}

/// Neuer Abmelde-Link auf Anfrage, mit List-Unsubscribe-Kopfzeilen. `abos` (Name, Token) ist nur bei mehreren
/// Newslettern gefüllt: dann je angemeldetem Newsletter ein Link und keine Ein-Klick-Kopfzeilen (welchen auch?).
pub fn unsubscribe_link_mail(
    sender_name: &str,
    contact: &Contact,
    public_url: &str,
    abos: &[(String, String)],
) -> Mail {
    let (link, mut headers) = crate::links::unsubscribe(
        public_url,
        contact.unsubscribe_token.as_deref().unwrap_or_default(),
    );
    let text = if abos.is_empty() {
        format!(
            "Sie haben einen neuen Abmelde-Link für unseren Newsletter angefordert.\n\n\
             Hier können Sie sich abmelden:\n\
             {link}\n\n\
             Wenn Sie den Newsletter weiter erhalten möchten, müssen Sie nichts tun."
        )
    } else {
        headers.clear();
        let links: Vec<String> = abos
            .iter()
            .map(|(name, token)| {
                let link = crate::links::unsubscribe(public_url, token).0;
                format!("{}:\n{link}", abmelde_text(Some(name)))
            })
            .collect();
        format!(
            "Sie haben neue Abmelde-Links angefordert.\n\n{}\n\n\
             Wenn Sie die Newsletter weiter erhalten möchten, müssen Sie nichts tun.",
            links.join("\n\n")
        )
    };
    Mail {
        to: contact.email.clone(),
        subject: "Vom Newsletter abmelden".into(),
        body: format!("Guten Tag,\n\n{text}\n\nFreundliche Grüße\nIhr Team von {sender_name}\n"),
        headers,
        html: None,
    }
}

/// Footer of a campaign mail: why the reader gets it and the link that stops it.
pub struct ReaderFooter {
    pub link: String,
    pub headers: Vec<(String, String)>,
    pub label: String,
    pub reason: String,
}

/// For tag campaigns `token` belongs to the entry for the tag, otherwise to the subscription.
pub fn reader_footer(
    sender_name: &str,
    list: Option<&str>,
    c: &crate::versand::Campaign,
    public_url: &str,
    token: &str,
) -> ReaderFooter {
    if c.tag_id.is_some() {
        let (link, headers) = crate::links::preregistration_unsubscribe(public_url, token);
        ReaderFooter {
            link,
            headers,
            label: "Austragen".into(),
            reason: format!(
                "Sie erhalten diese E-Mail, weil Sie sich bei {sender_name} {} eingetragen haben.",
                c.footer_tags()
            ),
        }
    } else {
        let (link, headers) = crate::links::unsubscribe(public_url, token);
        ReaderFooter {
            link,
            headers,
            label: abmelde_text(list),
            reason: match list {
                Some(name) => format!(
                    "Sie erhalten diese E-Mail, weil Sie „{name}“ von {sender_name} abonniert haben."
                ),
                None => format!(
                    "Sie erhalten diese E-Mail, weil Sie den Newsletter von {sender_name} abonniert haben."
                ),
            },
        }
    }
}

/// Newsletter-Mail an einen Kontakt: Betreff und Texte aus dem Newsletter, dazu eine Fußzeile mit
/// persönlichem Abmelde-Link (Text und HTML) und die List-Unsubscribe-Kopfzeilen.
pub fn campaign_mail(
    sender_name: &str,
    liste: Option<&str>,
    c: &crate::versand::Campaign,
    contact: &Contact,
    public_url: &str,
) -> Mail {
    let ReaderFooter {
        link,
        headers,
        label,
        reason,
    } = reader_footer(
        sender_name,
        liste,
        c,
        public_url,
        contact.unsubscribe_token.as_deref().unwrap_or_default(),
    );
    let body = format!(
        "{}\n\n-- \n{reason}\n{label}: {link}\n",
        c.body_text.trim_end()
    );
    let html = c.body_html.as_deref().map(|h| {
        let fuss = format!(
            "<hr style=\"border:none;border-top:1px solid #cccccc;margin:32px 0 16px\">\
             <p style=\"font-size:13px;color:#666666\">{} <a href=\"{}\">{}</a></p>",
            crate::hilfe::html_escape(&reason),
            crate::hilfe::html_escape(&link),
            crate::hilfe::html_escape(&label)
        );
        match h.to_ascii_lowercase().rfind("</body>") {
            Some(i) => format!("{}{fuss}{}", &h[..i], &h[i..]),
            None => format!("{h}{fuss}"),
        }
    });
    Mail {
        to: contact.email.clone(),
        subject: c.subject.clone(),
        body,
        headers,
        html,
    }
}

/// Kopfzeilen, die der Mailer selbst setzt und die nicht überschrieben werden dürfen.
const RESERVED: [&str; 9] = [
    "from",
    "reply-to",
    "to",
    "subject",
    "date",
    "message-id",
    "mime-version",
    "content-type",
    "content-transfer-encoding",
];

fn has_crlf(s: &str) -> bool {
    s.contains(['\r', '\n'])
}

/// Absender und Antwort-an eines Mailservers.
pub fn absender(ms: &Mailserver) -> Result<(Mailbox, Option<Mailbox>), String> {
    let from: lettre::Address = ms
        .absender_adresse
        .parse()
        .map_err(|e| format!("Absenderadresse: {e}"))?;
    let antwort = match ms.antwort_an.trim() {
        "" => None,
        a => Some(Mailbox::new(
            None,
            a.parse().map_err(|e| format!("Antwort-an: {e}"))?,
        )),
    };
    Ok((Mailbox::new(Some(ms.absender_name.clone()), from), antwort))
}

/// Baut die Mail für den Versand; lehnt Kopfzeilen-Einschleusung ab.
pub fn build(
    from: &Mailbox,
    antwort_an: Option<&Mailbox>,
    mail: &Mail,
) -> Result<lettre::Message, String> {
    use lettre::message::header::{ContentType, HeaderName, HeaderValue};
    if has_crlf(&mail.to) {
        return Err("Empfänger ungültig: Zeilenumbruch in der Adresse".into());
    }
    if has_crlf(&mail.subject) {
        return Err("Zeilenumbruch im Betreff".into());
    }
    let to: lettre::Address = mail
        .to
        .parse()
        .map_err(|e| format!("Empfänger ungültig: {e}"))?;
    let mut b = lettre::Message::builder()
        .from(from.clone())
        .to(Mailbox::new(None, to))
        .subject(mail.subject.clone());
    if let Some(a) = antwort_an {
        b = b.reply_to(a.clone());
    }
    for (k, v) in &mail.headers {
        let valid = !k.is_empty() && k.bytes().all(|c| (33..=126).contains(&c) && c != b':');
        if !valid || RESERVED.contains(&k.to_ascii_lowercase().as_str()) {
            return Err(format!("unzulässige Kopfzeile {k:?}"));
        }
        if has_crlf(v) {
            return Err(format!("Zeilenumbruch in Kopfzeile {k:?}"));
        }
        let name =
            HeaderName::new_from_ascii(k.clone()).map_err(|e| format!("Kopfzeile {k:?}: {e}"))?;
        b = b.raw_header(HeaderValue::new(name, v.clone()));
    }
    match &mail.html {
        Some(html) => b.multipart(lettre::message::MultiPart::alternative_plain_html(
            mail.body.clone(),
            html.clone(),
        )),
        None => b.header(ContentType::TEXT_PLAIN).body(mail.body.clone()),
    }
    .map_err(|e| format!("Mail bauen: {e}"))
}

/// Ersetzt in Tests das System-DNS: Name und Port, Antwort sind die Adressen.
pub type Aufloeser = std::sync::Arc<crate::mailserver::AufloeserFn>;

type Verbindung = (
    String,
    std::net::IpAddr,
    lettre::AsyncSmtpTransport<lettre::Tokio1Executor>,
);

/// Versand über die Mailserver aus der Datenbank. TLS je Mailserver: STARTTLS als Pflicht, implizites TLS oder
/// ausdrücklich Klartext; Anmeldung, wenn ein Benutzer gesetzt ist. Vor jedem Versand wird das Ziel einmal aufgelöst
/// und geprüft (interne Ziele nur nach Freigabe des Betreibers); die Verbindung geht an genau diese Adresse, das
/// Zertifikat wird weiter für den Namen geprüft. Die Verbindung je Mailserver wird wiederverwendet, solange Datensatz
/// und Adresse gleich bleiben.
pub struct SmtpMailer {
    schluessel: Schluessel,
    installation: std::sync::Arc<crate::installation::Installation>,
    aufloeser: Option<Aufloeser>,
    cache: std::sync::Mutex<std::collections::HashMap<u64, Verbindung>>,
}

impl SmtpMailer {
    pub fn new(
        schluessel: Schluessel,
        installation: std::sync::Arc<crate::installation::Installation>,
    ) -> Self {
        SmtpMailer {
            schluessel,
            installation,
            aufloeser: None,
            cache: Default::default(),
        }
    }

    /// Nur für Tests: eigene Auflösung statt System-DNS.
    #[cfg(any(test, feature = "testhilfen"))]
    pub fn mit_aufloeser(mut self, a: Aufloeser) -> Self {
        self.aufloeser = Some(a);
        self
    }

    fn transport(
        &self,
        ms: &Mailserver,
        ip: std::net::IpAddr,
    ) -> Result<lettre::AsyncSmtpTransport<lettre::Tokio1Executor>, String> {
        use lettre::transport::smtp::client::{Tls, TlsParameters};
        // Everything the connection depends on: the check before switching a used server carries the old record's
        // time stamp, so that alone would reuse the old connection.
        let target = format!(
            "{}|{}|{}|{:?}|{}|{:?}",
            ms.updated_at, ms.host, ms.port, ms.tls, ms.benutzer, ms.passwort
        );
        if let Some((stamp, alt, t)) = self.cache.lock().expect("Cache").get(&ms.id)
            && *stamp == target
            && *alt == ip
        {
            return Ok(t.clone());
        }
        // Das Zertifikat gilt dem Namen des Mailservers, die Verbindung geht an die geprüfte Adresse.
        let params = || TlsParameters::new(ms.host.clone()).map_err(|e| format!("TLS: {e}"));
        let tls = match ms.tls {
            SmtpTls::Required => Tls::Required(params()?),
            SmtpTls::Wrapper => Tls::Wrapper(params()?),
            SmtpTls::None => Tls::None,
        };
        let mut b =
            lettre::AsyncSmtpTransport::<lettre::Tokio1Executor>::builder_dangerous(ip.to_string())
                .port(ms.port)
                .tls(tls)
                .timeout(Some(std::time::Duration::from_secs(30)));
        if !ms.benutzer.is_empty() {
            let pw = match &ms.passwort {
                None => {
                    return Err(format!(
                        "Das Passwort für den Mailserver „{}“ fehlt. Bitte unter „Mailserver“ eintragen.",
                        ms.bezeichnung
                    ));
                }
                Some(p) => self
                    .schluessel
                    .entschluesseln(p)
                    .map_err(|e| e.to_string())?,
            };
            b = b.credentials(lettre::transport::smtp::authentication::Credentials::new(
                ms.benutzer.clone(),
                pw,
            ));
        }
        let t = b.build();
        self.cache
            .lock()
            .expect("Cache")
            .insert(ms.id, (target, ip, t.clone()));
        Ok(t)
    }
}

#[async_trait::async_trait]
impl Mailer for SmtpMailer {
    async fn send(&self, ms: &Mailserver, mail: Mail) -> Result<(), SendError> {
        use lettre::AsyncTransport;
        let (from, antwort) = absender(ms).map_err(SendError::Permanent)?;
        let msg = build(&from, antwort.as_ref(), &mail).map_err(SendError::Permanent)?;
        // Gesperrte Ziele und fehlende Passwörter lassen den Versand warten (kein Fehlversuch), damit er nach der
        // Freigabe bzw. dem Eintragen von selbst weiterläuft.
        if !ms.benutzer.is_empty() && ms.passwort.is_none() {
            return Err(SendError::Wartet(format!(
                "Das Passwort für den Mailserver „{}“ fehlt. Bitte unter „Mailserver“ eintragen.",
                ms.bezeichnung
            )));
        }
        let ip = match crate::mailserver::ziel_aufloesen(
            &ms.host,
            ms.port,
            self.installation.interne_ziele(),
            self.aufloeser.as_deref(),
        )
        .await
        {
            Ok(adressen) => adressen[0],
            Err(crate::mailserver::ZielFehler::Intern) => {
                return Err(SendError::Wartet(format!(
                    "Der Mailserver „{}“ liegt im eigenen oder in einem privaten Netz. Der Betreiber muss ihn unter \
                     „Server“ freigeben.",
                    ms.bezeichnung
                )));
            }
            Err(e) => return Err(SendError::Temporary(format!("SMTP: {e}"))),
        };
        let transport = self
            .transport(ms, ip)
            .map_err(|e| SendError::Temporary(format!("SMTP: {e}")))?;
        transport.send(msg).await.map(|_| ()).map_err(|e| {
            // 5xx und unverständliche Antworten: endgültig (ob die Mail raus ist, ist unklar, nicht wiederholen);
            // 4xx, Verbindungs- und sonstige Fehler: vorübergehend.
            if e.is_permanent() || e.is_response() {
                SendError::Permanent(format!("SMTP: {e}"))
            } else {
                SendError::Temporary(format!("SMTP: {e}"))
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn from() -> Mailbox {
        "Beispielpraxis <newsletter@example.test>".parse().unwrap()
    }

    fn raw(m: &Mail) -> String {
        String::from_utf8(build(&from(), None, m).expect("build").formatted()).unwrap()
    }

    #[test]
    fn bestaetigungs_mail() {
        let m = confirm_mail(
            "Praxis am See",
            None,
            "a@example.test",
            "http://x.example.test/bestaetigen?token=t",
        );
        assert_eq!(m.to, "a@example.test");
        assert_eq!(m.subject, "Bitte bestätigen Sie Ihre Newsletter-Anmeldung");
        for s in [
            "Guten Tag",
            "Newsletter von Praxis am See",
            "http://x.example.test/bestaetigen?token=t",
            "7 Tage",
            "Ihr Team von Praxis am See",
        ] {
            assert!(m.body.contains(s), "{s:?} fehlt in\n{}", m.body);
        }
        assert!(m.headers.is_empty());
    }

    /// Der Weg heißt überall gleich („abmelden“): Mail-Fuß, Betreff, Abmeldeseite, Knopf und Ergebnis.
    #[test]
    fn der_abmeldeweg_nutzt_nur_ein_wort() {
        let abos = [("Rezepte".to_string(), "def".to_string())];
        let mut texte = vec![
            (
                "App.svelte",
                include_str!("../frontend/src/App.svelte").to_string(),
            ),
            ("web.rs", include_str!("web.rs").to_string()),
            ("Abmelde-Link im Fuß", abmelde_text(None)),
        ];
        for (liste, abos) in [(None, &[][..]), (Some("Rezepte"), &abos[..])] {
            let url = "https://n.example.test";
            let w = welcome_mail("Beispielpraxis", liste, "", &kontakt(), url);
            let l = unsubscribe_link_mail("Beispielpraxis", &kontakt(), url, abos);
            let a =
                already_subscribed_mail("Beispielpraxis", liste, Some("Kurse"), &kontakt(), url);
            texte.push(("Schon angemeldet", format!("{}\n{}", a.subject, a.body)));
            texte.push(("Willkommen", w.body));
            texte.push(("Abmeldelink-Mail", format!("{}\n{}", l.subject, l.body)));
        }
        for (wo, text) in texte {
            let zeilen: Vec<&str> = text
                .lines()
                .filter(|z| z.to_lowercase().contains("bbestell"))
                .collect();
            assert!(zeilen.is_empty(), "{wo}: {zeilen:#?}");
        }
    }

    #[test]
    fn already_subscribed_says_nothing_changes_or_names_the_new_tag() {
        let url = "https://n.example.test";
        let m = already_subscribed_mail("Beispielpraxis", None, None, &kontakt(), url);
        assert_eq!(m.to, kontakt().email);
        assert_eq!(m.subject, "Sie sind schon angemeldet");
        for s in [
            "Guten Tag",
            "Newsletter von Beispielpraxis",
            "schon angemeldet",
            "müssen nichts tun",
            "https://n.example.test/abmelden?token=",
            "Ihr Team von Beispielpraxis",
        ] {
            assert!(m.body.contains(s), "{s:?} fehlt in\n{}", m.body);
        }
        assert!(!m.body.contains("zusätzlich"), "{}", m.body);
        assert!(
            m.headers.iter().any(|(k, _)| k == "List-Unsubscribe"),
            "{:?}",
            m.headers
        );

        let m = already_subscribed_mail(
            "Beispielpraxis",
            Some("Rezepte"),
            Some("Kochkurse"),
            &kontakt(),
            url,
        );
        assert_eq!(m.subject, "Sie sind schon angemeldet: Rezepte");
        assert!(m.body.contains("„Rezepte“"), "{}", m.body);
        assert!(
            m.body
                .contains("Ab jetzt erhalten Sie zusätzlich Informationen zu „Kochkurse“."),
            "{}",
            m.body
        );
        assert!(!m.body.contains("müssen nichts tun"), "{}", m.body);
    }

    #[test]
    fn willkommens_mail_mit_abmeldung() {
        let c = Contact {
            id: 1,
            mandant_id: 1,
            email: "b@example.test".into(),
            status: "subscribed".into(),
            source: "website".into(),
            consent_text_version: None,
            signup_at: None,
            signup_ip: None,
            confirmed_at: None,
            confirm_ip: None,
            unsubscribed_at: None,
            confirm_expires_at: None,
            unsubscribe_token: Some("abc".into()),
        };
        let m = welcome_mail("Beispielpraxis", None, "", &c, "https://n.example.test");
        assert_eq!(m.to, "b@example.test");
        assert_eq!(m.subject, "Willkommen beim Newsletter von Beispielpraxis");
        assert!(
            m.body.contains("https://n.example.test/abmelden?token=abc"),
            "{}",
            m.body
        );
        assert_eq!(
            m.headers,
            crate::links::unsubscribe("https://n.example.test", "abc").1
        );
    }

    fn kontakt() -> Contact {
        Contact {
            id: 2,
            mandant_id: 1,
            email: "t@example.test".into(),
            status: "subscribed".into(),
            source: "website".into(),
            consent_text_version: None,
            signup_at: None,
            signup_ip: None,
            confirmed_at: None,
            confirm_ip: None,
            unsubscribed_at: None,
            confirm_expires_at: None,
            unsubscribe_token: Some("t".into()),
        }
    }

    #[test]
    fn willkommens_mail_ohne_thema() {
        let m = welcome_mail(
            "Beispielpraxis",
            None,
            "",
            &kontakt(),
            "https://n.example.test",
        );
        assert!(
            m.body
                .contains("Ab jetzt erhalten Sie unseren Newsletter.\n"),
            "{}",
            m.body
        );
        assert!(!m.body.contains(" mit "), "{}", m.body);
    }

    #[test]
    fn willkommens_mail_mit_thema() {
        let m = welcome_mail(
            "Beispielpraxis",
            None,
            "Neuigkeiten aus dem Verein",
            &kontakt(),
            "https://n.example.test",
        );
        assert!(
            m.body.contains(
                "Ab jetzt erhalten Sie unseren Newsletter mit Neuigkeiten aus dem Verein.\n"
            ),
            "{}",
            m.body
        );
        // Das Thema steht nur im Text, nicht im Betreff oder in Kopfzeilen.
        assert!(!m.subject.contains("Verein"));
        assert!(m.headers.iter().all(|(_, v)| !v.contains("Verein")));
    }

    #[test]
    fn nachricht_mit_kopfzeilen() {
        let (_, headers) = crate::links::unsubscribe("https://n.example.test", "tok");
        let r = raw(&Mail {
            to: "c@example.test".into(),
            subject: "Grüße".into(),
            body: "Hallo Welt äöü\n".into(),
            headers,
            html: None,
        });
        assert!(
            r.contains("From: Beispielpraxis <newsletter@example.test>"),
            "{r}"
        );
        assert!(r.contains("To: c@example.test"), "{r}");
        assert!(r.contains("Subject: =?utf-8?"), "{r}");
        assert!(
            r.contains("List-Unsubscribe: <https://n.example.test/abmelden?token=tok>\r\n"),
            "{r}"
        );
        assert!(
            r.contains("List-Unsubscribe-Post: List-Unsubscribe=One-Click\r\n"),
            "{r}"
        );
        assert!(r.contains("Content-Type: text/plain; charset=utf-8"), "{r}");
    }

    #[test]
    fn photos_follow_the_customer_address() {
        let k = kampagne(Some("<img src=\"https://n.example.test/fotos/a.jpg\">"));
        let own = crate::fotos::to_customer_address(
            &k,
            "https://n.example.test",
            "https://news.p.example.test",
        );
        let m = campaign_mail(
            "Beispielpraxis",
            None,
            &own,
            &kontakt(),
            "https://news.p.example.test",
        );
        let html = m.html.unwrap();
        assert!(
            html.contains("https://news.p.example.test/fotos/a.jpg"),
            "{html}"
        );
        assert!(!html.contains("n.example.test/"), "{html}");
        // Without an own address the system address stays (also for /k/… of further customers).
        let same = crate::fotos::to_customer_address(
            &k,
            "https://n.example.test",
            "https://n.example.test/k/verein",
        );
        assert_eq!(same, k);
    }

    fn kampagne(html: Option<&str>) -> crate::versand::Campaign {
        crate::versand::Campaign {
            id: 7,
            mandant_id: 1,
            mailserver_id: Some(1),
            subject: "Neuigkeiten im Dezember".into(),
            body_text: "Hallo,\n\nhier sind unsere Neuigkeiten.".into(),
            body_html: html.map(str::to_string),
            status: "approved".into(),
            created_at: chrono::NaiveDateTime::default(),
            approved_at: None,
            finished_at: None,
            tag_id: None,
            match_all: false,
            tags: vec![],
        }
    }

    #[test]
    fn newsletter_nur_text_mit_fusszeile_und_kopfzeilen() {
        let m = campaign_mail(
            "Beispielpraxis",
            None,
            &kampagne(None),
            &kontakt(),
            "https://n.example.test",
        );
        assert_eq!(m.to, "t@example.test");
        assert_eq!(m.subject, "Neuigkeiten im Dezember");
        assert!(
            m.body
                .starts_with("Hallo,\n\nhier sind unsere Neuigkeiten."),
            "{}",
            m.body
        );
        assert!(
            m.body.contains("https://n.example.test/abmelden?token=t"),
            "{}",
            m.body
        );
        assert!(
            m.body.contains("Newsletter von Beispielpraxis"),
            "{}",
            m.body
        );
        assert!(m.html.is_none());
        assert_eq!(
            m.headers,
            crate::links::unsubscribe("https://n.example.test", "t").1
        );
        let r = raw(&m);
        assert!(r.contains("Content-Type: text/plain; charset=utf-8"), "{r}");
    }

    #[test]
    fn newsletter_mit_html_ist_multipart_alternative() {
        let k = kampagne(Some(
            "<html><body><p>Hallo &amp; willkommen</p></body></html>",
        ));
        let m = campaign_mail(
            "Beispielpraxis",
            None,
            &k,
            &kontakt(),
            "https://n.example.test",
        );
        let html = m.html.as_deref().expect("HTML-Teil");
        assert!(html.contains("<p>Hallo &amp; willkommen</p>"), "{html}");
        assert!(
            html.contains("href=\"https://n.example.test/abmelden?token=t\""),
            "{html}"
        );
        let fuss = html.find("abmelden?token=t").unwrap();
        assert!(
            fuss < html.find("</body>").unwrap(),
            "Fußzeile vor </body>: {html}"
        );
        let r = raw(&m);
        assert!(r.contains("multipart/alternative"), "{r}");
        assert!(r.contains("text/plain"), "{r}");
        assert!(r.contains("text/html"), "{r}");
        assert!(
            r.contains("List-Unsubscribe-Post: List-Unsubscribe=One-Click"),
            "{r}"
        );
    }

    #[test]
    fn newsletter_fusszeile_maskiert_apostroph_im_absender() {
        let k = kampagne(Some("<html><body><p>Hallo</p></body></html>"));
        let m = campaign_mail(
            "Praxis 'Am See'",
            None,
            &k,
            &kontakt(),
            "https://n.example.test",
        );
        let html = m.html.as_deref().expect("HTML-Teil");
        assert!(
            html.contains("Newsletter von Praxis &#39;Am See&#39; abonniert"),
            "{html}"
        );
    }

    #[test]
    fn einschleusung_wird_abgelehnt() {
        let ok = Mail {
            to: "d@example.test".into(),
            subject: "s".into(),
            body: "b".into(),
            headers: vec![],
            html: None,
        };
        let cases = [
            Mail {
                to: "d@example.test\r\nBcc: x@example.test".into(),
                ..ok.clone()
            },
            Mail {
                subject: "a\r\nBcc: x@example.test".into(),
                ..ok.clone()
            },
            Mail {
                headers: vec![("X-A".into(), "v\r\nBcc: x@example.test".into())],
                ..ok.clone()
            },
            Mail {
                headers: vec![("X A:".into(), "v".into())],
                ..ok.clone()
            },
            Mail {
                headers: vec![("From".into(), "x@example.test".into())],
                ..ok.clone()
            },
        ];
        for m in &cases {
            assert!(build(&from(), None, m).is_err(), "akzeptiert: {m:?}");
        }
        build(&from(), None, &ok).unwrap();
        // Ein Umbruch in der Adresse liegt an der Adresse, nicht am System.
        let e = build(&from(), None, &cases[0]).unwrap_err();
        assert!(e.starts_with("Empfänger ungültig"), "{e}");
    }
}
