//! Mails: Inhalte der Bestätigungs- und Willkommens-Mail sowie Versand per SMTP.

use crate::config::Smtp;
use crate::store::Contact;
use lettre::message::Mailbox;

/// Eine zu versendende Mail (nur Text).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mail {
    pub to: String,
    pub subject: String,
    pub body: String,
    /// Zusätzliche Kopfzeilen, z. B. List-Unsubscribe.
    pub headers: Vec<(String, String)>,
}

/// Versendet Mails.
#[async_trait::async_trait]
pub trait Mailer: Send + Sync {
    async fn send(&self, mail: Mail) -> Result<(), String>;
}

/// Bestätigungs-Mail der Anmeldung.
pub fn confirm_mail(sender_name: &str, to: &str, link: &str) -> Mail {
    Mail {
        to: to.to_string(),
        subject: "Bitte bestätigen Sie Ihre Newsletter-Anmeldung".into(),
        body: format!(
            "Guten Tag,\n\n\
             vielen Dank für Ihr Interesse am Newsletter von {sender_name}.\n\n\
             Bitte bestätigen Sie Ihre Anmeldung über diesen Link:\n\
             {link}\n\n\
             Der Link ist 7 Tage gültig. Wenn Sie sich nicht angemeldet haben, können Sie diese E-Mail einfach \
             ignorieren. Sie erhalten dann keine weiteren Nachrichten von uns.\n\n\
             Freundliche Grüße\n\
             Ihr Team von {sender_name}\n"
        ),
        headers: vec![],
    }
}

/// Willkommens-Mail nach der Bestätigung, mit Abmelde-Link und List-Unsubscribe-Kopfzeilen.
/// `topic` sagt, worüber der Newsletter informiert; leer ergibt einen Satz ohne Zusatz.
pub fn welcome_mail(sender_name: &str, topic: &str, contact: &Contact, public_url: &str) -> Mail {
    let (link, headers) = crate::links::unsubscribe(
        public_url,
        contact.unsubscribe_token.as_deref().unwrap_or_default(),
    );
    let topic = if topic.is_empty() {
        String::new()
    } else {
        format!(" mit {topic}")
    };
    Mail {
        to: contact.email.clone(),
        subject: format!("Willkommen beim Newsletter von {sender_name}"),
        body: format!(
            "Guten Tag,\n\n\
             Ihre Anmeldung ist bestätigt. Ab jetzt erhalten Sie unseren Newsletter{topic}.\n\n\
             Sie können den Newsletter jederzeit hier abbestellen:\n\
             {link}\n\n\
             Freundliche Grüße\n\
             Ihr Team von {sender_name}\n"
        ),
        headers,
    }
}

/// Neuer Abmelde-Link auf Anfrage, mit List-Unsubscribe-Kopfzeilen.
pub fn unsubscribe_link_mail(sender_name: &str, contact: &Contact, public_url: &str) -> Mail {
    let (link, headers) = crate::links::unsubscribe(
        public_url,
        contact.unsubscribe_token.as_deref().unwrap_or_default(),
    );
    Mail {
        to: contact.email.clone(),
        subject: "Newsletter abbestellen".into(),
        body: format!(
            "Guten Tag,\n\n\
             Sie haben einen neuen Link zum Abbestellen unseres Newsletters angefordert.\n\n\
             Hier können Sie den Newsletter abbestellen:\n\
             {link}\n\n\
             Wenn Sie den Newsletter weiter erhalten möchten, müssen Sie nichts tun.\n\n\
             Freundliche Grüße\n\
             Ihr Team von {sender_name}\n"
        ),
        headers,
    }
}

/// Kopfzeilen, die der Mailer selbst setzt und die nicht überschrieben werden dürfen.
const RESERVED: [&str; 8] = [
    "from",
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

/// Baut die Mail für den Versand; lehnt Kopfzeilen-Einschleusung ab.
pub fn build(from: &Mailbox, mail: &Mail) -> Result<lettre::Message, String> {
    use lettre::message::header::{ContentType, HeaderName, HeaderValue};
    if has_crlf(&mail.to) || has_crlf(&mail.subject) {
        return Err("Zeilenumbruch in Empfänger oder Betreff".into());
    }
    let to: lettre::Address = mail
        .to
        .parse()
        .map_err(|e| format!("Empfänger ungültig: {e}"))?;
    let mut b = lettre::Message::builder()
        .from(from.clone())
        .to(Mailbox::new(None, to))
        .subject(mail.subject.clone())
        .header(ContentType::TEXT_PLAIN);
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
    b.body(mail.body.clone())
        .map_err(|e| format!("Mail bauen: {e}"))
}

/// Versand über einen SMTP-Server (STARTTLS, wenn angeboten; Anmeldung, wenn Benutzer gesetzt).
pub struct SmtpMailer {
    from: Mailbox,
    transport: lettre::AsyncSmtpTransport<lettre::Tokio1Executor>,
}

impl SmtpMailer {
    pub fn new(cfg: &Smtp, sender_name: &str) -> Result<Self, String> {
        use lettre::transport::smtp::client::{Tls, TlsParameters};
        let addr: lettre::Address = cfg.from.parse().map_err(|e| format!("SMTP_FROM: {e}"))?;
        let tls = TlsParameters::new(cfg.host.clone()).map_err(|e| format!("TLS: {e}"))?;
        let mut b =
            lettre::AsyncSmtpTransport::<lettre::Tokio1Executor>::builder_dangerous(&cfg.host)
                .port(cfg.port)
                .tls(Tls::Opportunistic(tls))
                .timeout(Some(std::time::Duration::from_secs(30)));
        if !cfg.user.is_empty() {
            b = b.credentials(lettre::transport::smtp::authentication::Credentials::new(
                cfg.user.clone(),
                cfg.pass.clone(),
            ));
        }
        Ok(SmtpMailer {
            from: Mailbox::new(Some(sender_name.to_string()), addr),
            transport: b.build(),
        })
    }
}

#[async_trait::async_trait]
impl Mailer for SmtpMailer {
    async fn send(&self, mail: Mail) -> Result<(), String> {
        use lettre::AsyncTransport;
        let msg = build(&self.from, &mail)?;
        self.transport
            .send(msg)
            .await
            .map(|_| ())
            .map_err(|e| format!("SMTP: {e}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn from() -> Mailbox {
        "Beispielpraxis <newsletter@example.test>".parse().unwrap()
    }

    fn raw(m: &Mail) -> String {
        String::from_utf8(build(&from(), m).expect("build").formatted()).unwrap()
    }

    #[test]
    fn bestaetigungs_mail() {
        let m = confirm_mail(
            "Praxis am See",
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

    #[test]
    fn willkommens_mail_mit_abmeldung() {
        let c = Contact {
            id: 1,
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
        let m = welcome_mail("Beispielpraxis", "", &c, "https://n.example.test");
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
        let m = welcome_mail("Beispielpraxis", "", &kontakt(), "https://n.example.test");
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
    fn einschleusung_wird_abgelehnt() {
        let ok = Mail {
            to: "d@example.test".into(),
            subject: "s".into(),
            body: "b".into(),
            headers: vec![],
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
        for m in cases {
            assert!(build(&from(), &m).is_err(), "akzeptiert: {m:?}");
        }
        build(&from(), &ok).unwrap();
    }
}
