//! Mails: building and sending per SMTP. The signup mails themselves live in `signup_mails`.

use crate::config::SmtpTls;
use crate::encryption::EncryptionKey;
use crate::mailserver::Mailserver;
use crate::store::Contact;
use lettre::message::Mailbox;

/// A mail to be sent (text only).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mail {
    pub to: String,
    pub subject: String,
    pub body: String,
    /// Additional headers, e.g. List-Unsubscribe.
    pub headers: Vec<(String, String)>,
    /// HTML version; if set, the result is a multipart/alternative mail.
    pub html: Option<String>,
    /// Images sent inside the mail, referenced in the HTML as `cid:` (multipart/related).
    pub inline: Vec<InlineImage>,
}

/// An image inside the mail (image block "einbetten").
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InlineImage {
    /// Content-ID without angle brackets, as in `cid:` of the HTML.
    pub cid: String,
    pub mime: String,
    pub data: Vec<u8>,
}

/// Error while sending: temporary (try again) or permanent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SendError {
    Temporary(String),
    Permanent(String),
    /// Sending can only continue once someone changes something (approve the target, enter the password). A newsletter
    /// then waits without an upper limit and without using up an attempt. The text only names reason and remedy; what
    /// follows from it (send waits, send the test mail again) is said by the caller.
    Wartet(String),
    /// The server stopped answering: whether it took the mail is unknown, so it is not sent again, and nothing
    /// else should be handed to this server for a while.
    NoAnswer(String),
    /// The server answered unintelligibly: whether it took the mail is unknown, so it is not sent again.
    Unclear(String),
}

impl std::fmt::Display for SendError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SendError::Temporary(e)
            | SendError::Permanent(e)
            | SendError::Wartet(e)
            | SendError::NoAnswer(e)
            | SendError::Unclear(e) => f.write_str(e),
        }
    }
}

impl std::error::Error for SendError {}

/// Sends mails over a mail server from the administration (sender, reply-to and access come from there).
#[async_trait::async_trait]
pub trait Mailer: Send + Sync {
    async fn send(&self, ms: &Mailserver, mail: Mail) -> Result<(), SendError>;

    /// Whether the mail server can be reached and accepts the sign-in right now; nothing is sent.
    async fn check(&self, _ms: &Mailserver) -> Result<(), SendError> {
        Ok(())
    }
}

/// Text of the unsubscribe link; with several newsletters it names the one concerned.
pub fn abmelde_text(liste: Option<&str>) -> String {
    match liste {
        Some(name) => format!("Von „{name}“ abmelden"),
        None => "Vom Newsletter abmelden".into(),
    }
}

/// Imprint and privacy policy of the customer: in the fixed footer of every reader mail (Lino 20.12.2026, answer 3
/// of the signup mail concept).
#[derive(Debug, Clone, Default)]
pub struct Legal {
    pub imprint: Option<String>,
    pub privacy: Option<String>,
    /// Address, phone, e-mail and website, for a footer that shows them.
    pub contact: crate::customer::Contact,
}

impl Legal {
    pub fn of(customer: &crate::customer::Customer) -> Legal {
        let url = |u: &Option<String>| {
            u.as_deref()
                .map(str::trim)
                .filter(|u| !u.is_empty())
                .map(str::to_string)
        };
        Legal {
            imprint: url(&customer.impressum_url),
            privacy: url(&customer.datenschutz_url),
            contact: customer.contact(),
        }
    }

    /// (label, address) of each link that is set.
    pub fn links(&self) -> Vec<(&'static str, &str)> {
        [("Impressum", &self.imprint), ("Datenschutz", &self.privacy)]
            .into_iter()
            .filter_map(|(l, u)| u.as_deref().map(|u| (l, u)))
            .collect()
    }
}

/// Footer of a campaign mail: why the reader gets it and the links that stop it.
pub struct ReaderFooter {
    /// Only in a mail to a tag: label and link that end this tag and keep the newsletter.
    pub only_tag: Option<(String, String)>,
    pub link: String,
    pub headers: Vec<(String, String)>,
    pub label: String,
    pub reason: String,
}

/// For tag campaigns `token` belongs to the entry for the tag, otherwise to the subscription. The link of the
/// newsletter and the button of the mail program end the newsletter, with a tag's token also the tag.
pub fn reader_footer(
    sender_name: &str,
    list: Option<&str>,
    c: &crate::versand::Campaign,
    public_url: &str,
    token: &str,
) -> ReaderFooter {
    let (link, headers) = crate::links::unsubscribe(public_url, token);
    if c.tag_id.is_some() {
        let only = crate::links::preregistration_unsubscribe(public_url, token);
        ReaderFooter {
            only_tag: Some((c.end_tags_label(), only)),
            link,
            headers,
            label: abmelde_text(list),
            reason: format!(
                "Sie erhalten diese E-Mail, weil Sie sich {} {} eingetragen haben.",
                crate::signup_mails::after_bei(sender_name),
                c.footer_tags()
            ),
        }
    } else {
        ReaderFooter {
            only_tag: None,
            link,
            headers,
            label: abmelde_text(list),
            reason: match list {
                Some(name) => format!(
                    "Sie erhalten diese E-Mail, weil Sie „{name}“ {} abonniert haben.",
                    crate::signup_mails::after_von(sender_name)
                ),
                None => format!(
                    "Sie erhalten diese E-Mail, weil Sie den Newsletter {} abonniert haben.",
                    crate::signup_mails::after_von(sender_name)
                ),
            },
        }
    }
}

impl ReaderFooter {
    /// The words of the lines from the settings, as HTML, as text and as markup for changing them.
    pub fn lines(&self, legal: &Legal) -> crate::signup_mails::Footer {
        crate::signup_mails::Footer {
            reason: self.reason.clone(),
            only_tag: self.only_tag.clone(),
            link: Some((self.label.clone(), self.link.clone())),
            imprint: legal.imprint.clone(),
            privacy: legal.privacy.clone(),
            contact: legal.contact.clone(),
            ..Default::default()
        }
    }
}

/// Start of the footer below a newsletter: its own surface and link colour, because what is above is the person's
/// design, maybe a dark one.
pub const FOOTER_OPEN: &str = "<style>.nl-footer a{color:#1d4ed8}</style>\
     <hr style=\"max-width:600px;border:none;border-top:1px solid #cccccc;margin:32px auto 0\">\
     <div class=\"nl-footer\" style=\"max-width:600px;margin:0 auto;padding:16px 12px 24px;background:#ffffff;\
     font-family:Arial,Helvetica,sans-serif;font-size:13px;color:#5f6670\">";

/// Fills the codes of a newsletter's own footer (`mail_blocks::footer`). Returns whether the line from the settings that
/// says why the mail comes, any unsubscribe link and the legal lines are in it.
fn fill_own_footer(
    s: &str,
    html: bool,
    link: &str,
    line: impl Fn(crate::mail_blocks::Part) -> String,
) -> (String, bool, bool, bool) {
    use crate::mail_blocks::{Part, UNSUBSCRIBE_CODE, code_of};
    let has_reason = s.contains(code_of(Part::Reason));
    let has_link = has_reason || s.contains(UNSUBSCRIBE_CODE);
    let has_legal = s.contains(code_of(Part::Legal));
    let mut out = s.replace(UNSUBSCRIBE_CODE, link);
    for part in [Part::Reason, Part::Contact, Part::Legal] {
        let code = code_of(part);
        let words = line(part);
        // Nothing in the settings: the line goes with its paragraph.
        while words.is_empty()
            && let Some(at) = out.find(code)
        {
            let (from, to) = if html {
                let from = out[..at].rfind("<p").unwrap_or(at);
                let to = out[at..]
                    .find("</p>")
                    .map_or(at + code.len(), |e| at + e + 4);
                (from, to)
            } else {
                let to = at + code.len();
                (at, to + usize::from(out[to..].starts_with('\n')))
            };
            out.replace_range(from..to, "");
        }
        out = out.replace(code, &words);
    }
    (out, has_reason, has_link, has_legal)
}

/// Newsletter mail to a contact: subject and texts from the newsletter with its own footer, or the usual one with a
/// personal unsubscribe link below (text and HTML), and the List-Unsubscribe headers. Nobody gets a mail without the
/// link: an own footer that lost it gets the usual lines as well.
pub fn campaign_mail(
    sender_name: &str,
    liste: Option<&str>,
    c: &crate::versand::Campaign,
    contact: &Contact,
    public_url: &str,
    legal: &Legal,
) -> Mail {
    let footer = reader_footer(
        sender_name,
        liste,
        c,
        public_url,
        contact.unsubscribe_token.as_deref().unwrap_or_default(),
    );
    let lines = footer.lines(legal);
    let ReaderFooter {
        only_tag,
        link,
        headers,
        label,
        reason,
    } = footer;
    let (own_text, text_reason, text_link, text_legal) =
        fill_own_footer(&c.body_text, false, &link, |p| {
            lines.part_text(p).unwrap_or_default()
        });
    let legal_text: String = legal
        .links()
        .iter()
        .map(|(l, u)| format!("{l}: {u}\n"))
        .collect();
    let only_text = only_tag
        .as_ref()
        .map(|(label, link)| format!("{label}: {link}\n"))
        .unwrap_or_default();
    let body = match (text_link, only_text.is_empty() || text_reason) {
        (true, true) => own_text,
        // Own words with the way out of the newsletter: the one out of the tag comes below them.
        (true, false) => format!("{}\n\n{only_text}", own_text.trim_end()),
        (false, _) => format!(
            "{}\n\n-- \n{reason}\n{only_text}{label}: {link}\n{}",
            own_text.trim_end(),
            if text_legal { "" } else { &legal_text }
        ),
    };
    let html = c.body_html.as_deref().map(|h| {
        let (h, has_reason, has_link, has_legal) =
            fill_own_footer(h, true, &crate::util::html_escape(&link), |p| lines.newsletter_html(p));
        if has_link && (only_tag.is_none() || has_reason) {
            return h;
        }
        let legal_html: String = legal
            .links()
            .iter()
            .filter(|_| !has_legal)
            .map(|(l, u)| {
                format!(
                    " · <a href=\"{}\">{}</a>",
                    crate::util::html_escape(u),
                    crate::util::html_escape(l)
                )
            })
            .collect();
        let only_html = only_tag
            .as_ref()
            .map(|(label, link)| {
                format!(
                    "<a href=\"{}\">{}</a>",
                    crate::util::html_escape(link),
                    crate::util::html_escape(label)
                )
            })
            .unwrap_or_default();
        let words = if has_link {
            // Own words with the way out of the newsletter: only the one out of the tag is missing.
            only_html
        } else {
            let only = only_html + if only_tag.is_some() { " · " } else { "" };
            format!(
                "{} {only}<a href=\"{}\">{}</a>{legal_html}",
                crate::util::html_escape(&reason),
                crate::util::html_escape(&link),
                crate::util::html_escape(&label)
            )
        };
        let fuss = format!(
            // Its own surface and link colour: what is below it is the person's design, maybe a dark one.
            "<style>.nl-footer a{{color:#1d4ed8}}</style>\
             <hr style=\"max-width:600px;border:none;border-top:1px solid #cccccc;margin:32px auto 0\">\
             <p class=\"nl-footer\" style=\"max-width:600px;margin:0 auto;padding:16px 12px 24px;background:#ffffff;font-family:Arial,Helvetica,sans-serif;font-size:13px;color:#5f6670\">{words}</p>"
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
        inline: vec![],
    }
}

/// Headers the mailer sets itself and that must not be overwritten.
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

/// Sender and reply-to of a mail server.
pub fn absender(ms: &Mailserver) -> Result<(Mailbox, Option<Mailbox>), String> {
    // An umlaut domain goes out in its ASCII form: servers without SMTPUTF8 and DKIM need that.
    let from: lettre::Address = crate::senders::ascii_address(&ms.absender_adresse)
        .parse()
        .map_err(|e| format!("Absenderadresse: {e}"))?;
    let antwort = match ms.antwort_an.trim() {
        "" => None,
        a => Some(Mailbox::new(
            None,
            crate::senders::ascii_address(a)
                .parse()
                .map_err(|e| format!("Antwort-an: {e}"))?,
        )),
    };
    Ok((Mailbox::new(Some(ms.absender_name.clone()), from), antwort))
}

/// Builds the mail for sending; rejects header injection.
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
        // The mark of a delivery is its Message-ID too: every bounce names that one.
        if k == crate::bounces::MARK_HEADER {
            b = b.message_id(Some(format!("<{v}@{}>", from.email.domain())));
        }
    }
    use lettre::message::{Attachment, MultiPart, SinglePart};
    match &mail.html {
        Some(html) if !mail.inline.is_empty() => {
            // Embedded images: text | (HTML + images); the HTML refers to them by `cid:`.
            let mut related = MultiPart::related().singlepart(SinglePart::html(html.clone()));
            for img in &mail.inline {
                let mime = ContentType::parse(&img.mime)
                    .map_err(|e| format!("Bildtyp {:?}: {e}", img.mime))?;
                related = related.singlepart(
                    Attachment::new_inline(img.cid.clone()).body(img.data.clone(), mime),
                );
            }
            b.multipart(
                MultiPart::alternative()
                    .singlepart(SinglePart::plain(mail.body.clone()))
                    .multipart(related),
            )
        }
        Some(html) => b.multipart(MultiPart::alternative_plain_html(
            mail.body.clone(),
            html.clone(),
        )),
        None => b.header(ContentType::TEXT_PLAIN).body(mail.body.clone()),
    }
    .map_err(|e| format!("Mail bauen: {e}"))
}

/// Replaces the system DNS in tests: name and port, the answer is the addresses.
pub type Aufloeser = std::sync::Arc<crate::mailserver::AufloeserFn>;

type Verbindung = (
    String,
    std::net::IpAddr,
    lettre::AsyncSmtpTransport<lettre::Tokio1Executor>,
);

/// How long a published DKIM entry is taken as still there.
const PUBLISHED_FOR: std::time::Duration = std::time::Duration::from_secs(300);

/// How long handing over one mail may take in all. `lettre`'s own timeout only bounds the connection setup, not the
/// waiting for answers.
const SEND_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(120);

/// Sending over the mail servers from the database. TLS per mail server: STARTTLS mandatory, implicit TLS or explicitly
/// plain text; authentication if a user is set. Before every send the target is resolved once and checked (internal
/// targets only after the operator's approval); the connection goes to exactly this address, the certificate is still
/// checked against the name. The connection per mail server is reused as long as record and address stay the same.
pub struct SmtpMailer {
    schluessel: EncryptionKey,
    installation: std::sync::Arc<crate::installation::Installation>,
    aufloeser: Option<Aufloeser>,
    send_timeout: std::time::Duration,
    cache: std::sync::Mutex<std::collections::HashMap<u64, Verbindung>>,
    published: std::sync::Mutex<std::collections::HashMap<String, std::time::Instant>>,
}

impl SmtpMailer {
    pub fn new(
        schluessel: EncryptionKey,
        installation: std::sync::Arc<crate::installation::Installation>,
    ) -> Self {
        SmtpMailer {
            schluessel,
            installation,
            aufloeser: None,
            send_timeout: SEND_TIMEOUT,
            cache: Default::default(),
            published: Default::default(),
        }
    }

    /// Tests only: own resolution instead of system DNS.
    #[cfg(any(test, feature = "testhilfen"))]
    pub fn mit_aufloeser(mut self, a: Aufloeser) -> Self {
        self.aufloeser = Some(a);
        self
    }

    /// Only for tests: how long one mail may take, instead of [`SEND_TIMEOUT`].
    #[cfg(any(test, feature = "testhilfen"))]
    pub fn with_send_timeout(mut self, limit: std::time::Duration) -> Self {
        self.send_timeout = limit;
        self
    }

    /// The envelope sender instead of „From“, only while the sender's DKIM entry is published. A confirmed entry is
    /// remembered for a few minutes, so a large send asks the DNS once.
    async fn return_path(&self, ms: &Mailserver) -> Option<lettre::Address> {
        let account = crate::senders::return_address(ms)?;
        let signing = ms.dkim.as_ref()?;
        let name = format!(
            "{}|{}|{}",
            signing.selector, signing.domain, signing.encrypted_key
        );
        let known = self
            .published
            .lock()
            .expect("Cache")
            .get(&name)
            .is_some_and(|at| at.elapsed() < PUBLISHED_FOR);
        if !known {
            let dns = self.installation.check_dns_server();
            if !crate::senders::key_published(dns, signing, &self.schluessel).await {
                return None;
            }
            self.published
                .lock()
                .expect("Cache")
                .insert(name, std::time::Instant::now());
        }
        Some(account)
    }

    /// The connection to this mail server: address checked, password present.
    async fn connect_target(
        &self,
        ms: &Mailserver,
    ) -> Result<lettre::AsyncSmtpTransport<lettre::Tokio1Executor>, SendError> {
        // Blocked targets and missing passwords make the send wait (no failed attempt), so that it continues by itself
        // after the approval or once the password is entered.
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
        self.transport(ms, ip)
            .map_err(|e| SendError::Temporary(format!("SMTP: {e}")))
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
        // The certificate applies to the name of the mail server, the connection goes to the checked address.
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
                Some(p) => self.schluessel.decrypt(p).map_err(|e| e.to_string())?,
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
        // A mail that cannot be built says something about the address only if the address is the reason.
        let unbuilt: fn(String) -> SendError = if mail.to.parse::<lettre::Address>().is_ok() {
            SendError::Temporary
        } else {
            SendError::Permanent
        };
        let (from, antwort) = absender(ms).map_err(unbuilt)?;
        let mut msg = build(&from, antwort.as_ref(), &mail).map_err(unbuilt)?;
        // A sender that signs itself: a key that cannot be read stops the mail rather than sending it unsigned.
        crate::senders::sign(&mut msg, ms, &self.schluessel).map_err(SendError::Wartet)?;
        let transport = self.connect_target(ms).await?;
        // Another envelope sender than „From“ (card A4F0A6C5): bounces go to the mail server's mailbox.
        let return_path = self.return_path(ms).await;
        let hand_over = async {
            match return_path {
                Some(account) => {
                    let envelope =
                        lettre::address::Envelope::new(Some(account), msg.envelope().to().to_vec())
                            .expect("one recipient");
                    transport.send_raw(&envelope, &msg.formatted()).await
                }
                None => transport.send(msg.clone()).await,
            }
        };
        let Ok(answer) = tokio::time::timeout(self.send_timeout, hand_over).await else {
            self.cache.lock().expect("Cache").remove(&ms.id);
            return Err(SendError::NoAnswer(
                "SMTP: Versand unterbrochen, keine Antwort vom Mailserver; Zustellung unklar, nicht erneut \
                 gesendet"
                    .into(),
            ));
        };
        answer.map(|_| ()).map_err(|e| send_error(ms, &e))
    }

    async fn check(&self, ms: &Mailserver) -> Result<(), SendError> {
        let transport = self.connect_target(ms).await?;
        match tokio::time::timeout(self.send_timeout, transport.test_connection()).await {
            Ok(Ok(true)) => Ok(()),
            Ok(Ok(false)) => Err(SendError::Temporary("SMTP: connection test failed".into())),
            Ok(Err(e)) => Err(send_error(ms, &e)),
            Err(_) => Err(SendError::Temporary("SMTP: no answer".into())),
        }
    }
}

/// What a failed hand-over means for the mail: certainly not taken (temporary or permanent), unknown, or waiting.
fn send_error(ms: &Mailserver, e: &lettre::transport::smtp::Error) -> SendError {
    // A refused login says nothing about the recipient: the send waits for the password.
    let code = e.status().map(|c| c.to_string());
    if matches!(code.as_deref(), Some("530" | "534" | "535" | "538")) {
        return SendError::Wartet(format!(
            "Der Mailserver „{}“ hat die Anmeldung abgelehnt. Bitte unter „Mailserver“ Benutzername und \
             Passwort prüfen.",
            ms.bezeichnung
        ));
    }
    if e.is_permanent() {
        SendError::Permanent(format!("SMTP: {e}"))
    } else if e.is_response() {
        SendError::Unclear(format!("SMTP: {e}"))
    } else if e.status().is_none() && e.to_string().starts_with("network error") {
        // The connection broke while talking: the mail may already have been taken (card 043186DB). lettre offers no
        // other way to tell this from a connection that never came up.
        SendError::NoAnswer(format!(
            "SMTP: Versand unterbrochen, Verbindung abgebrochen; Zustellung unklar, nicht erneut gesendet ({e})"
        ))
    } else {
        SendError::Temporary(format!("SMTP: {e}"))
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

    /// The way has the same name everywhere („abmelden“): mail footer, subject, unsubscribe page, button and result.
    #[test]
    fn der_abmeldeweg_nutzt_nur_ein_wort() {
        let mut texte = vec![
            (
                "App.svelte",
                include_str!("../frontend/src/App.svelte").to_string(),
            ),
            ("web.rs", include_str!("web.rs").to_string()),
            ("Abmelde-Link im Fuß", abmelde_text(None)),
        ];
        for liste in [None, Some("Rezepte")] {
            let url = "https://n.example.test";
            let w = crate::signup_mails::render(
                &crate::signup_mails::default_template(
                    crate::signup_mails::Kind::Welcome,
                    liste.is_some(),
                    false,
                ),
                &crate::signup_mails::Values::default(),
                &crate::signup_mails::Footer {
                    link: Some((abmelde_text(liste), format!("{url}/unsubscribe?token=t"))),
                    ..Default::default()
                },
                "#0054a3",
                "t@example.test",
            );
            let l = crate::signup_mails::default_template(
                crate::signup_mails::Kind::UnsubscribeLink,
                liste.is_some(),
                false,
            );
            let l = crate::signup_mails::render(
                &l,
                &crate::signup_mails::Values::default(),
                &crate::signup_mails::Footer::default(),
                "#0054a3",
                "t@example.test",
            );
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
    fn nachricht_mit_kopfzeilen() {
        let (_, headers) = crate::links::unsubscribe("https://n.example.test", "tok");
        let r = raw(&Mail {
            to: "c@example.test".into(),
            subject: "Grüße".into(),
            body: "Hallo Welt äöü\n".into(),
            headers,
            html: None,
            inline: vec![],
        });
        assert!(
            r.contains("From: Beispielpraxis <newsletter@example.test>"),
            "{r}"
        );
        assert!(r.contains("To: c@example.test"), "{r}");
        assert!(r.contains("Subject: =?utf-8?"), "{r}");
        assert!(
            r.contains("List-Unsubscribe: <https://n.example.test/unsubscribe?token=tok>\r\n"),
            "{r}"
        );
        assert!(
            r.contains("List-Unsubscribe-Post: List-Unsubscribe=One-Click\r\n"),
            "{r}"
        );
        assert!(r.contains("Content-Type: text/plain; charset=utf-8"), "{r}");
    }

    /// The footer can be read under a dark mail too: it brings its own surface and link colour.
    #[test]
    fn newsletter_footer_brings_its_own_surface_and_link_colour() {
        let m = campaign_mail(
            "Beispielpraxis",
            None,
            &kampagne(Some(
                "<html><body style=\"background:#0f172a\"><p>Hallo</p></body></html>",
            )),
            &kontakt(),
            "https://n.example.test",
            &Legal::default(),
        );
        let html = m.html.unwrap();
        let footer = &html[html.find("class=\"nl-footer\"").expect(&html)..];
        assert!(footer.contains("background:#ffffff"), "{footer}");
        assert!(html.contains(".nl-footer a{color:#1d4ed8}"), "{html}");
    }

    /// Imprint and privacy policy stand in the fixed footer of the newsletter too, in text and HTML.
    #[test]
    fn newsletter_footer_names_imprint_and_privacy() {
        let legal = Legal {
            imprint: Some("https://www.example.test/impressum".into()),
            privacy: Some("https://www.example.test/datenschutz".into()),
            ..Default::default()
        };
        let m = campaign_mail(
            "Beispielpraxis",
            None,
            &kampagne(Some("<html><body><p>Hallo</p></body></html>")),
            &kontakt(),
            "https://n.example.test",
            &legal,
        );
        assert!(
            m.body
                .ends_with("Impressum: https://www.example.test/impressum\nDatenschutz: https://www.example.test/datenschutz\n"),
            "{}",
            m.body
        );
        let html = m.html.unwrap();
        assert!(
            html.contains("<a href=\"https://www.example.test/impressum\">Impressum</a>"),
            "{html}"
        );
        // Without the customer's addresses the footer stays as it was.
        let plain = campaign_mail(
            "Beispielpraxis",
            None,
            &kampagne(None),
            &kontakt(),
            "https://n.example.test",
            &Legal::default(),
        );
        assert!(!plain.body.contains("Impressum"), "{}", plain.body);
    }

    /// A mail to a tag names both ways out, whoever wrote its footer: the line from the settings has the two links, and
    /// under words of one's own the link that ends only the tag comes by itself.
    #[test]
    fn a_tag_mail_with_its_own_footer_keeps_both_links() {
        let all = "https://n.example.test/unsubscribe?token=t";
        let only = "https://n.example.test/preregistration/unsubscribe?token=t";
        let mail = |html: &str, text: &str, tag: bool| {
            let mut c = kampagne(Some(html));
            c.body_text = text.into();
            if tag {
                c.set_tags(vec![crate::versand::CampaignTag {
                    id: 3,
                    name: Some("Kurse".into()),
                    bucket: "any".into(),
                }]);
            }
            let m = campaign_mail(
                "Beispielpraxis",
                None,
                &c,
                &kontakt(),
                "https://n.example.test",
                &Legal::default(),
            );
            (m.html.unwrap(), m.body)
        };
        for (html, text) in [
            ("<p>Hallo</p>", "Hallo"),
            (
                "<p>Hallo</p><p>{{footer_reason}}</p>",
                "Hallo\n\n{{footer_reason}}",
            ),
            (
                "<p>Hallo</p><p><a href=\"{{unsubscribe_link}}\">Genug</a></p>",
                "Hallo\n\nGenug: {{unsubscribe_link}}",
            ),
        ] {
            let (h, t) = mail(html, text, true);
            for m in [&h, &t] {
                assert_eq!(m.matches(all).count(), 1, "{m}");
                assert_eq!(m.matches(only).count(), 1, "{m}");
                assert_eq!(m.matches("Nur „Kurse“ beenden").count(), 1, "{m}");
                assert!(!m.contains("{{"), "{m}");
            }
            let (h, t) = mail(html, text, false);
            for m in [&h, &t] {
                assert_eq!(m.matches(all).count(), 1, "{m}");
                assert!(!m.contains("beenden"), "{m}");
            }
        }
    }

    #[test]
    fn photos_follow_the_customer_address() {
        let k = kampagne(Some("<img src=\"https://n.example.test/photos/a.jpg\">"));
        let own = crate::media::to_customer_address(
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
            &Legal::default(),
        );
        let html = m.html.unwrap();
        assert!(
            html.contains("https://news.p.example.test/photos/a.jpg"),
            "{html}"
        );
        assert!(!html.contains("n.example.test/"), "{html}");
        // Without an own address the system address stays (also for /c/… of further customers).
        let same = crate::media::to_customer_address(
            &k,
            "https://n.example.test",
            "https://n.example.test/c/verein",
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
            scheduled_at: None,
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
            &Legal::default(),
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
            m.body
                .contains("https://n.example.test/unsubscribe?token=t"),
            "{}",
            m.body
        );
        assert!(
            m.body.contains("Newsletter von der Beispielpraxis"),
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
    fn embedded_images_make_a_related_part() {
        let m = Mail {
            to: "a@example.test".into(),
            subject: "Bild".into(),
            body: "Text".into(),
            headers: vec![],
            html: Some("<p><img src=\"cid:media-tok@newsletter\" alt=\"Logo\"></p>".into()),
            inline: vec![InlineImage {
                cid: "media-tok@newsletter".into(),
                mime: "image/png".into(),
                data: vec![137, 80, 78, 71],
            }],
        };
        let r = raw(&m);
        assert!(r.contains("multipart/alternative"), "{r}");
        assert!(r.contains("multipart/related"), "{r}");
        assert!(r.contains("Content-ID: <media-tok@newsletter>"), "{r}");
        assert!(r.contains("Content-Disposition: inline"), "{r}");
        assert!(r.contains("Content-Type: image/png"), "{r}");
        // Without embedded images nothing changes.
        let plain = raw(&Mail {
            inline: vec![],
            ..m
        });
        assert!(!plain.contains("multipart/related"), "{plain}");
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
            &Legal::default(),
        );
        let html = m.html.as_deref().expect("HTML-Teil");
        assert!(html.contains("<p>Hallo &amp; willkommen</p>"), "{html}");
        // The footer has the mail's sans-serif type and stands under the 600 px mail, not at the left edge.
        assert!(
            html.contains(
                "<p class=\"nl-footer\" style=\"max-width:600px;margin:0 auto;padding:16px 12px 24px;background:#ffffff;font-family:Arial,Helvetica,sans-serif;font-size:13px;color:#5f6670\">"
            ),
            "{html}"
        );
        assert!(
            html.contains("href=\"https://n.example.test/unsubscribe?token=t\""),
            "{html}"
        );
        let fuss = html.find("unsubscribe?token=t").unwrap();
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
            &Legal::default(),
        );
        let html = m.html.as_deref().expect("HTML-Teil");
        assert!(
            html.contains("Newsletter von der Praxis &#39;Am See&#39; abonniert"),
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
            inline: vec![],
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
        // A line break in the address is a matter of the address, not of the system.
        let e = build(&from(), None, &cases[0]).unwrap_err();
        assert!(e.starts_with("Empfänger ungültig"), "{e}");
    }
}
