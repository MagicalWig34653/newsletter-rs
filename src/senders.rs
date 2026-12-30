//! Senders next to the mail servers (card CE415332): name, address, reply-to, the mail server they go out over and
//! how they are signed (DKIM). A newsletter chooses a sender; one is the default of all. The DNS entries of a
//! sender's domain come with a live check per entry ([`crate::mail_check::sender_records`]).

use crate::encryption::EncryptionKey;
use crate::mailserver::{Mailserver, adresse_ok, name_mit_adresse};
use crate::store::{Store, StoreError};
use chrono::{DateTime, NaiveDateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::Row;

/// How mails of a sender are signed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum DkimMode {
    /// The program signs with its own key per sender.
    Own,
    /// The mail provider signs; the program only checks its key.
    #[default]
    Provider,
}

impl DkimMode {
    fn of(s: &str) -> DkimMode {
        if s == "own" {
            DkimMode::Own
        } else {
            DkimMode::Provider
        }
    }
    fn text(self) -> &'static str {
        match self {
            DkimMode::Own => "own",
            DkimMode::Provider => "provider",
        }
    }
}

/// State of the DNS entries after the last check.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum DnsState {
    Ready,
    Incomplete,
    Unchecked,
}

#[derive(Clone, PartialEq, Eq)]
pub struct Sender {
    pub id: u64,
    pub name: String,
    pub address: String,
    pub reply_to: String,
    pub mail_server_id: u64,
    pub mail_server_label: String,
    pub dkim_mode: DkimMode,
    pub dkim_selector: Option<String>,
    /// Encrypted PKCS#1 PEM; only with [`DkimMode::Own`].
    pub dkim_private_key: Option<String>,
    pub dkim_public_key: Option<String>,
    pub is_default: bool,
    pub dns_state: DnsState,
    /// Records that are absent, wrong, or need review (the existing status for other clients).
    pub dns_missing: Vec<String>,
    /// Records that are present but could not be confirmed from here (row „offen“): may still be right.
    pub dns_unconfirmed: Vec<String>,
    /// Advisory findings among dns_missing, for the administration.
    pub(crate) dns_warnings: Vec<String>,
    pub dns_checked_at: Option<NaiveDateTime>,
}

impl std::fmt::Debug for Sender {
    // The private key never goes into a log, not even encrypted.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Sender")
            .field("id", &self.id)
            .field("address", &self.address)
            .field("mail_server_id", &self.mail_server_id)
            .field("dkim_mode", &self.dkim_mode)
            .finish()
    }
}

/// The part after the @, lower case, without a trailing dot.
pub fn domain_of(address: &str) -> String {
    address
        .trim()
        .rsplit_once('@')
        .map(|(_, d)| d.trim_end_matches('.').to_ascii_lowercase())
        .unwrap_or_default()
}

/// An internationalized domain in its ASCII form (`xn--…`), as mail headers, DKIM and DNS need it; anything else
/// stays as it is. Stored and shown is what the person typed.
pub fn ascii_domain(domain: &str) -> String {
    match url::Host::parse(domain) {
        Ok(url::Host::Domain(d)) if !domain.is_ascii() => d,
        _ => domain.to_string(),
    }
}

/// The address with its domain in ASCII form (see [`ascii_domain`]).
pub fn ascii_address(address: &str) -> String {
    match address.rsplit_once('@') {
        Some((local, domain)) => format!("{local}@{}", ascii_domain(domain)),
        None => address.to_string(),
    }
}

/// The selector of the program's own key: `nl<number of the sender>`.
pub fn own_selector(id: u64) -> String {
    format!("nl{id}")
}

impl Sender {
    pub fn domain(&self) -> String {
        domain_of(&self.address)
    }

    /// The selector that is checked: our own, or the provider's (`None`: the usual names).
    pub fn selector(&self) -> Option<String> {
        match self.dkim_mode {
            DkimMode::Own => Some(own_selector(self.id)),
            DkimMode::Provider => self.dkim_selector.clone(),
        }
    }

    pub fn json(
        &self,
        used_here: bool,
        in_use: u64,
        assigned_to: Option<Vec<String>>,
    ) -> serde_json::Value {
        let mut v = serde_json::json!({
            "id": self.id,
            "name": self.name,
            "address": self.address,
            "domain": self.domain(),
            "reply_to": self.reply_to,
            "mail_server": {"id": self.mail_server_id, "bezeichnung": self.mail_server_label},
            "dkim_mode": self.dkim_mode,
            "dkim_selector": self.selector(),
            "standard": self.is_default,
            "used_here": used_here,
            "in_use": in_use,
            "status": self.status_json(),
        });
        if let Some(a) = assigned_to {
            v["assigned_to"] = serde_json::json!(a);
        }
        v
    }

    pub fn status_json(&self) -> serde_json::Value {
        serde_json::json!({
            "state": self.dns_state,
            "missing": self.dns_missing,
            "unconfirmed": self.dns_unconfirmed,
            "checked_at": self.dns_checked_at.map(|t| t.and_utc().to_rfc3339()),
        })
    }

    /// One sentence for the send warning; `None` when the domain is ready.
    pub fn warning(&self) -> Option<String> {
        match self.dns_state {
            DnsState::Ready => None,
            DnsState::Incomplete => {
                let mut parts = vec![];
                if !self.dns_missing.is_empty() {
                    parts.push(format!(
                        "Bei {} fehlt noch: {}. Mails kommen dann seltener an.",
                        self.domain(),
                        self.dns_missing.join(", ")
                    ));
                }
                if !self.dns_unconfirmed.is_empty() {
                    parts.push(format!(
                        "Nicht bestätigt: {}. Das kann trotzdem stimmen; die Kopfzeilen einer Test-Mail zeigen es \
                         (zum Beispiel „spf=pass“).",
                        self.dns_unconfirmed.join(", ")
                    ));
                }
                parts.push("Die Einträge stehen unter „Domains & Website“.".into());
                Some(parts.join(" "))
            }
            DnsState::Unchecked => Some(format!(
                "Die DNS-Einträge von {} sind noch nicht geprüft. Unter „Domains & Website“ steht, was einzutragen ist.",
                self.domain()
            )),
        }
    }
}

/// Input to create or change a sender.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Input {
    pub name: String,
    pub address: String,
    pub reply_to: String,
    pub mail_server: u64,
    pub dkim_mode: DkimMode,
    pub dkim_selector: String,
    /// On creation: becomes the default of all (the first sender always does).
    pub standard: bool,
}

fn invalid(t: &str) -> StoreError {
    StoreError::State(t.to_string())
}

impl Input {
    /// Checks and cleans the input; messages in plain words.
    pub fn check(&self) -> Result<Input, StoreError> {
        self.check_field().map_err(|(_, t)| invalid(&t))
    }

    /// Like [`Input::check`], with the form field the message belongs to.
    pub fn check_field(&self) -> Result<Input, (&'static str, String)> {
        let invalid = |field: &'static str, t: &str| (field, t.to_string());
        let mut e = self.clone();
        e.name = e.name.trim().to_string();
        e.address = e.address.trim().to_string();
        e.reply_to = e.reply_to.trim().to_string();
        if e.name.is_empty() {
            return Err(invalid(
                "name",
                "Bitte den Namen eingeben, der im Postfach erscheinen soll, z. B. „Praxis Muster“.",
            ));
        }
        if e.name.chars().count() > 200 || e.name.chars().any(char::is_control) {
            return Err(invalid(
                "name",
                "Bitte einen Namen mit höchstens 200 Zeichen eingeben.",
            ));
        }
        if name_mit_adresse(&e.name) {
            return Err(invalid(
                "name",
                "In den Namen gehört nur der Name, zum Beispiel „Praxis Muster“: keine E-Mail-Adresse und keine \
                 Zeichen < >. Die Adresse steht im Feld „E-Mail-Adresse“.",
            ));
        }
        if !adresse_ok(&e.address) || !domain_of(&e.address).contains('.') {
            return Err(invalid(
                "address",
                "Die E-Mail-Adresse ist nicht gültig, zum Beispiel newsletter@praxis.example.",
            ));
        }
        if !e.reply_to.is_empty() && !adresse_ok(&e.reply_to) {
            return Err(invalid(
                "reply_to",
                "„Antworten gehen an“ ist keine gültige E-Mail-Adresse (oder leer lassen).",
            ));
        }
        if e.mail_server == 0 {
            return Err(invalid("mail_server", "Bitte einen Mailserver auswählen."));
        }
        e.dkim_selector = match crate::mail_check::selector(&e.dkim_selector) {
            Ok(s) => s.unwrap_or_default(),
            Err(t) => return Err(invalid("dkim_selector", t)),
        };
        Ok(e)
    }
}

/// A new RSA 2048 key: (PKCS#1 PEM of the private key, base64 of the public key as DNS wants it).
pub fn generate_key() -> Result<(String, String), StoreError> {
    use base64::Engine;
    use rsa::pkcs1::EncodeRsaPrivateKey;
    use rsa::pkcs8::EncodePublicKey;
    // 2048 bits keep the DNS value short enough for every provider's form.
    let key = rsa::PrivateKey::new(&mut getrandom::SysRng, 2048)
        .map_err(|e| StoreError::State(format!("Schlüssel: {e}")))?;
    let pem = key
        .to_pkcs1_pem(rsa::pkcs8::LineEnding::LF)
        .map_err(|e| StoreError::State(format!("Schlüssel: {e}")))?
        .to_string();
    let public = key
        .to_public_key()
        .to_public_key_der()
        .map_err(|e| StoreError::State(format!("Schlüssel: {e}")))?;
    Ok((
        pem,
        base64::engine::general_purpose::STANDARD.encode(public.as_bytes()),
    ))
}

/// The DNS value of the program's own key.
pub fn dkim_value(public_key: &str) -> String {
    format!("v=DKIM1; k=rsa; p={public_key}")
}

/// What the mailer needs to sign: selector, domain and the encrypted key.
#[derive(Clone, PartialEq, Eq)]
pub struct Signing {
    pub selector: String,
    pub domain: String,
    pub encrypted_key: String,
}

impl std::fmt::Debug for Signing {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Signing")
            .field("selector", &self.selector)
            .field("domain", &self.domain)
            .finish()
    }
}

/// Shown to the user when a sender should sign itself but has no key or selector.
const INCOMPLETE: &str = "Die Unterschrift dieses Absenders ist unvollständig. Öffnen Sie unter „Absender“ diesen \
    Absender, speichern Sie ihn und prüfen Sie danach den DNS-Eintrag.";

/// Signs a message when the sender signs itself; a key that cannot be read is an error (the mail would go out
/// unsigned without anybody noticing).
pub fn sign(msg: &mut lettre::Message, ms: &Mailserver, key: &EncryptionKey) -> Result<(), String> {
    let Some(s) = &ms.dkim else { return Ok(()) };
    if s.selector.is_empty() || s.encrypted_key.is_empty() {
        return Err(INCOMPLETE.into());
    }
    let pem = key
        .decrypt(&s.encrypted_key)
        .map_err(|e| format!("DKIM-Schlüssel: {e}"))?;
    let value = dkim::signature(
        &msg.formatted(),
        &pem,
        &ascii_domain(&s.domain),
        &s.selector,
        chrono::Utc::now().timestamp(),
    )?;
    msg.headers_mut()
        .insert_raw(lettre::message::header::HeaderValue::new(
            lettre::message::header::HeaderName::new_from_ascii_str("DKIM-Signature"),
            value,
        ));
    Ok(())
}

/// DKIM signing (RFC 6376) with relaxed/relaxed canonicalization and RSA-SHA256; the RSA operation is ring's.
mod dkim {
    use base64::Engine;
    use sha2::Digest;

    /// Header fields signed when present, in this order.
    const SIGNED: [&str; 8] = [
        "From",
        "To",
        "Subject",
        "Date",
        "Message-ID",
        "Reply-To",
        "List-Unsubscribe",
        "List-Unsubscribe-Post",
    ];

    /// One header field: name and raw value (folding kept).
    fn fields(head: &str) -> Vec<(&str, String)> {
        let mut out: Vec<(&str, String)> = vec![];
        for line in head.split("\r\n") {
            if line.starts_with([' ', '\t']) {
                if let Some(last) = out.last_mut() {
                    last.1.push_str("\r\n");
                    last.1.push_str(line);
                }
            } else if let Some((name, value)) = line.split_once(':') {
                out.push((name, value.to_string()));
            }
        }
        out
    }

    /// Relaxed header canonicalization: lower-case name, unfolded, whitespace runs to one space, trimmed.
    fn relaxed_header(name: &str, value: &str) -> String {
        let value = value.replace("\r\n", "");
        let value: Vec<&str> = value.split([' ', '\t']).filter(|w| !w.is_empty()).collect();
        format!("{}:{}", name.trim().to_ascii_lowercase(), value.join(" "))
    }

    /// Relaxed body canonicalization (RFC 6376 §3.4.4): whitespace runs to one space (also at the start of a line),
    /// none at line ends, no empty lines at the end.
    fn relaxed_body(body: &str) -> String {
        let mut lines: Vec<String> = body
            .split("\r\n")
            .map(|l| {
                let l = l.trim_end_matches([' ', '\t']);
                let mut words: Vec<&str> = l.split([' ', '\t']).filter(|w| !w.is_empty()).collect();
                if l.starts_with([' ', '\t']) {
                    words.insert(0, "");
                }
                words.join(" ")
            })
            .collect();
        while lines.last().is_some_and(String::is_empty) {
            lines.pop();
        }
        if lines.is_empty() {
            String::new()
        } else {
            format!("{}\r\n", lines.join("\r\n"))
        }
    }

    /// The private key as DER: PKCS#1 PEM to bytes.
    fn der(pem: &str) -> Result<Vec<u8>, String> {
        let b64: String = pem
            .lines()
            .filter(|l| !l.starts_with("-----"))
            .collect::<String>();
        base64::engine::general_purpose::STANDARD
            .decode(b64.trim())
            .map_err(|_| "DKIM-Schlüssel nicht lesbar.".to_string())
    }

    /// The value of the DKIM-Signature field for the formatted message.
    pub fn signature(
        message: &[u8],
        pem: &str,
        domain: &str,
        selector: &str,
        now: i64,
    ) -> Result<String, String> {
        let b64 = base64::engine::general_purpose::STANDARD;
        let text = String::from_utf8_lossy(message);
        let (head, body) = text.split_once("\r\n\r\n").unwrap_or((&text, ""));
        let bh = b64.encode(sha2::Sha256::digest(relaxed_body(body).as_bytes()));
        let all = fields(head);
        let mut used = vec![false; all.len()];
        let mut names = vec![];
        let mut data = String::new();
        for name in SIGNED {
            // Bottom-up, as the receiver looks them up.
            if let Some(i) = (0..all.len())
                .rev()
                .find(|&i| !used[i] && all[i].0.trim().eq_ignore_ascii_case(name))
            {
                used[i] = true;
                names.push(name.to_ascii_lowercase());
                data += &relaxed_header(all[i].0, &all[i].1);
                data += "\r\n";
            }
        }
        let unsigned = format!(
            "v=1; a=rsa-sha256; c=relaxed/relaxed; d={domain}; s={selector}; t={now}; h={}; bh={bh}; b=",
            names.join(":")
        );
        data += &relaxed_header("DKIM-Signature", &unsigned);
        let pair = ring::signature::RsaKeyPair::from_der(&der(pem)?)
            .map_err(|_| "DKIM-Schlüssel nicht lesbar.".to_string())?;
        let mut sig = vec![0; pair.public().modulus_len()];
        pair.sign(
            &ring::signature::RSA_PKCS1_SHA256,
            &ring::rand::SystemRandom::new(),
            data.as_bytes(),
            &mut sig,
        )
        .map_err(|_| "DKIM: Unterschrift fehlgeschlagen.".to_string())?;
        Ok(format!("{unsigned}{}", b64.encode(sig)))
    }

    #[cfg(test)]
    mod rfc {
        /// The example of RFC 6376 §3.4.5 (relaxed), and whitespace at the start of body lines.
        #[test]
        fn canonicalization_follows_rfc_6376() {
            assert_eq!(super::relaxed_header("A", " X"), "a:X");
            assert_eq!(super::relaxed_header("B ", " Y\t\r\n\tZ  "), "b:Y Z");
            assert_eq!(
                super::relaxed_body(" C \r\nD \t E\r\n\r\n\r\n"),
                " C\r\nD E\r\n"
            );
            assert_eq!(super::relaxed_body("\t\t <p>\r\n   \r\n"), " <p>\r\n");
            assert_eq!(super::relaxed_body("\r\n  \r\n"), "");
        }
    }
}

/// The mailbox of the mail server that may take over as return address (card A4F0A6C5): the account of the bounce
/// mailbox, else the sending account, if it is an address of another domain than the sender's. Only for a sender
/// that signs itself; whether its entry is published is checked separately ([`key_published`]).
pub fn return_address(ms: &Mailserver) -> Option<lettre::Address> {
    ms.dkim.as_ref()?;
    let account = [ms.bounce_username.as_deref(), Some(ms.benutzer.as_str())]
        .into_iter()
        .flatten()
        .find_map(|a| {
            a.trim()
                .parse::<lettre::Address>()
                .ok()
                .filter(|a| a.domain().contains('.'))
        })?;
    (!account
        .domain()
        .eq_ignore_ascii_case(&ascii_domain(&domain_of(&ms.absender_adresse))))
    .then_some(account)
}

/// Whether the DNS entry of the signature is published with exactly the key that signs. Only then does the mail
/// pass DMARC without the sender domain being the envelope domain. An unreadable key or silent DNS: no.
pub async fn key_published(
    dns_server: Option<std::net::SocketAddr>,
    signing: &Signing,
    key: &EncryptionKey,
) -> bool {
    use base64::Engine;
    use rsa::pkcs1::DecodeRsaPrivateKey;
    use rsa::pkcs8::EncodePublicKey;
    let Some(public) = key
        .decrypt(&signing.encrypted_key)
        .ok()
        .and_then(|pem| rsa::PrivateKey::from_pkcs1_pem(&pem).ok())
        .and_then(|k| k.to_public_key().to_public_key_der().ok())
        .map(|der| base64::engine::general_purpose::STANDARD.encode(der.as_bytes()))
    else {
        return false;
    };
    let name = format!("{}._domainkey.{}", signing.selector, signing.domain);
    crate::mail_check::txt_records(dns_server, &name)
        .await
        .is_some_and(|records| {
            records.iter().any(|r| {
                r.split(';').any(|tag| {
                    tag.trim()
                        .strip_prefix("p=")
                        .is_some_and(|p| p.split_whitespace().collect::<String>() == public)
                })
            })
        })
}

/// The server a sender goes out over, sending as exactly this sender (not the server's first one).
pub fn outgoing(mut server: Mailserver, sender: &Sender) -> Mailserver {
    server.absender_name = sender.name.clone();
    server.absender_adresse = sender.address.clone();
    server.antwort_an = sender.reply_to.clone();
    server.dkim = match (&sender.dkim_mode, &sender.dkim_private_key) {
        (DkimMode::Own, Some(key)) => Some(Signing {
            selector: own_selector(sender.id),
            domain: sender.domain(),
            encrypted_key: key.clone(),
        }),
        _ => None,
    };
    server
}

/// The test mail of the page „Absender“: its original is handed back to check the signature.
pub fn probe_mail(sender: &Sender, to: &str) -> crate::mailer::Mail {
    crate::mailer::Mail {
        to: to.to_string(),
        subject: format!("Test-Mail von „{}“", sender.name),
        body: format!(
            "Guten Tag,\n\ndiese Test-Mail prüft die Unterschrift des Absenders {} <{}>.\n\n\
             So geht es weiter: Wählen Sie bei dieser Mail „Original anzeigen“ (heißt auch „Nachrichtenquelle“ \
             oder „Original herunterladen“) und speichern Sie sie als Datei oder kopieren Sie den ganzen Text. Geben Sie ihn in der Verwaltung unter „Absender“ zur Prüfung \
             zurück.\n",
            sender.name, sender.address
        ),
        headers: vec![],
        html: None,
        inline: vec![],
    }
}

/// The DNS check of a sender: the records and the resulting state, stored for lists and the send warning.
pub async fn check_dns(
    store: &Store,
    installation: &crate::installation::Installation,
    sender: &Sender,
    now: DateTime<Utc>,
    show_access: bool,
) -> Result<(crate::mail_check::Domain, Sender), StoreError> {
    let server = store.installation_server(sender.mail_server_id).await?;
    let domain = sender.domain();
    let public = sender.dkim_public_key.clone().unwrap_or_default();
    let selector = sender.selector();
    let check = match sender.dkim_mode {
        DkimMode::Own => crate::mail_check::DkimCheck::Own {
            selector: selector.as_deref().unwrap_or_default(),
            public_key: &public,
        },
        DkimMode::Provider => crate::mail_check::DkimCheck::Provider {
            selector: selector.as_deref(),
        },
    };
    let report_to = if sender.reply_to.is_empty() {
        &sender.address
    } else {
        &sender.reply_to
    };
    let mut records = crate::mail_check::sender_records(
        installation,
        &server,
        &domain,
        check,
        report_to,
        show_access,
    )
    .await;
    let outgoing = outgoing(server.clone(), sender);
    if let Some(account) = return_address(&outgoing) {
        let signed = records
            .iter()
            .any(|r| r.id == "dkim" && r.status == crate::mail_check::Status::Ok);
        for r in &mut records {
            match r.id {
                "spf" if signed => {
                    r.optional = true;
                    if r.status != crate::mail_check::Status::Ok {
                        r.status = crate::mail_check::Status::Skipped;
                    }
                    r.message = format!(
                        "Nicht nötig: Rückläufer gehen an das Postfach des Mailservers ({account}), die \
                         Unterschrift genügt."
                    );
                }
                "dkim" if !signed => r.message.push_str(&format!(
                    " Erst wenn er stimmt, gehen Rückläufer an das Postfach des Mailservers ({account})."
                )),
                _ => {}
            }
        }
    }
    let open = |unknown: bool| -> Vec<String> {
        records
            .iter()
            .filter(|r| !r.optional && r.status != crate::mail_check::Status::Ok)
            .filter(|r| (r.status == crate::mail_check::Status::Unknown) == unknown)
            .map(|r| r.id.to_ascii_uppercase())
            .collect()
    };
    let (missing, unconfirmed) = (open(false), open(true));
    let warnings: Vec<_> = records
        .iter()
        .filter(|r| !r.optional && r.status == crate::mail_check::Status::Warning)
        .map(|r| r.id.to_ascii_uppercase())
        .collect();
    let state = if missing.is_empty() && unconfirmed.is_empty() {
        DnsState::Ready
    } else {
        DnsState::Incomplete
    };
    store
        .save_dns_result(sender.id, state, &missing, &unconfirmed, &warnings, now)
        .await?;
    let sender = store.sender(sender.id).await?;
    Ok((crate::mail_check::Domain { domain, records }, sender))
}

const SELECT: &str = "SELECT s.id, s.name, s.address, s.reply_to, s.mail_server_id, m.bezeichnung AS label, \
     s.dkim_mode, s.dkim_selector, s.dkim_private_key, s.dkim_public_key, s.is_default, s.dns_state, \
     s.dns_missing, s.dns_warnings, s.dns_checked_at FROM senders s JOIN mailserver m ON m.id = s.mail_server_id";

fn row(r: &sqlx::mysql::MySqlRow) -> Result<Sender, StoreError> {
    let state: String = r.try_get("dns_state")?;
    let missing: String = r.try_get("dns_missing")?;
    let warnings: String = r.try_get("dns_warnings")?;
    Ok(Sender {
        id: r.try_get("id")?,
        name: r.try_get("name")?,
        address: r.try_get("address")?,
        reply_to: r.try_get("reply_to")?,
        mail_server_id: r.try_get("mail_server_id")?,
        mail_server_label: r.try_get("label")?,
        dkim_mode: DkimMode::of(&r.try_get::<String, _>("dkim_mode")?),
        dkim_selector: r.try_get("dkim_selector")?,
        dkim_private_key: r.try_get("dkim_private_key")?,
        dkim_public_key: r.try_get("dkim_public_key")?,
        is_default: r.try_get::<Option<i8>, _>("is_default")?.is_some(),
        dns_state: match state.as_str() {
            "ready" => DnsState::Ready,
            "incomplete" => DnsState::Incomplete,
            _ => DnsState::Unchecked,
        },
        // Stored in one column: not confirmed ones carry a leading „?“.
        dns_missing: missing
            .split(", ")
            .filter(|s| !s.is_empty() && !s.starts_with('?'))
            .map(str::to_string)
            .collect(),
        dns_unconfirmed: missing
            .split(", ")
            .filter_map(|s| s.strip_prefix('?'))
            .map(str::to_string)
            .collect(),
        dns_warnings: warnings
            .split(", ")
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .collect(),
        dns_checked_at: r.try_get("dns_checked_at")?,
    })
}

fn time(now: DateTime<Utc>) -> NaiveDateTime {
    now.naive_utc()
}

impl Store {
    /// All senders, the default first.
    pub async fn senders(&self) -> Result<Vec<Sender>, StoreError> {
        let q = format!("{SELECT} ORDER BY s.is_default IS NULL, s.name, s.id");
        sqlx::query(sqlx::AssertSqlSafe(q))
            .fetch_all(self.pool())
            .await?
            .iter()
            .map(row)
            .collect()
    }

    /// What is missing at the domain of the sender a send goes out as; `None` when all is set up.
    pub async fn campaign_sender_warning(
        &self,
        campaign: u64,
    ) -> Result<Option<String>, StoreError> {
        // nl-frei: callers gate the campaign first (`versand_gate`, `versand_pruefen`); only its sender id is read
        let id: Option<Option<u64>> = sqlx::query_scalar(
            "SELECT cm.sender_id FROM campaigns c \
             JOIN customer_mailservers cm ON cm.id = c.mailserver_id AND cm.customer_id = c.mandant_id \
             WHERE c.id = ? AND c.mandant_id = ?",
        )
        .bind(campaign)
        .bind(self.mandant())
        .fetch_optional(self.pool())
        .await?;
        match id.flatten() {
            Some(id) => Ok(self.sender(id).await?.warning()),
            None => Ok(None),
        }
    }

    pub async fn sender(&self, id: u64) -> Result<Sender, StoreError> {
        let q = format!("{SELECT} WHERE s.id = ?");
        match sqlx::query(sqlx::AssertSqlSafe(q))
            .bind(id)
            .fetch_optional(self.pool())
            .await?
        {
            Some(r) => row(&r),
            None => Err(StoreError::NotFound),
        }
    }

    /// The sender a customer sends with (its choice, else the default of all); `None` without any sender.
    pub async fn sender_of(&self, customer: u64) -> Result<Option<Sender>, StoreError> {
        let id: Option<u64> =
            sqlx::query_scalar("SELECT id FROM customer_senders WHERE customer_id = ?")
                .bind(customer)
                .fetch_optional(self.pool())
                .await?;
        match id {
            Some(id) => Ok(Some(self.sender(id).await?)),
            None => Ok(None),
        }
    }

    /// Takes over a mail server chosen with the previous version after a rollback (see migration 0085), so that
    /// `sender_id` again names what really sends. Runs at every `migrate`.
    pub(crate) async fn adopt_previous_server_choice(&self) -> Result<(), StoreError> {
        // nl-frei: Systemlauf: every newsletter's choice
        sqlx::query(
            "UPDATE mandanten k SET \
             k.sender_id = (SELECT MIN(x.id) FROM senders x WHERE x.mail_server_id = k.default_global_mailserver_id), \
             k.server_choice_seen = k.default_global_mailserver_id \
             WHERE NOT (k.default_global_mailserver_id <=> k.server_choice_seen)",
        )
        .execute(self.pool())
        .await?;
        Ok(())
    }

    /// The customer's own choice; `None` = it follows the default of all.
    pub async fn sender_assignment(&self, customer: u64) -> Result<Option<u64>, StoreError> {
        Ok(sqlx::query_scalar(
            "SELECT IF(s.is_default = 1, NULL, m.sender_id) FROM mandanten m \
                 LEFT JOIN senders s ON s.id = m.sender_id WHERE m.id = ?",
        )
        .bind(customer)
        .fetch_optional(self.pool())
        .await?
        .flatten())
    }

    /// The newsletters that chose this sender, by name.
    pub async fn sender_assigned_to(&self, id: u64) -> Result<Vec<String>, StoreError> {
        Ok(
            sqlx::query_scalar("SELECT name FROM mandanten WHERE sender_id = ? ORDER BY name, id")
                .bind(id)
                .fetch_all(self.pool())
                .await?,
        )
    }

    /// Unfinished sends that go out with this sender: those of the newsletters it is the sender of.
    pub async fn sender_in_use(&self, id: u64) -> Result<u64, StoreError> {
        // nl-frei: customer level (`mailserver.verwalten`, operator): counts sends per sender
        let n: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM campaigns c JOIN customer_senders s ON s.customer_id = c.mandant_id \
             WHERE s.id = ? AND c.status NOT IN ('done', 'draft') AND c.mailserver_id = s.mail_server_id",
        )
        .bind(id)
        .fetch_one(self.pool())
        .await?;
        Ok(n as u64)
    }

    /// The signature of the sender with this address, preferably on this mail server: for sends approved before
    /// the signature was kept with them.
    pub(crate) async fn signature_of_address(
        &self,
        address: &str,
        mail_server: u64,
    ) -> Result<Option<crate::mailserver::FrozenSignature>, StoreError> {
        let row: Option<(String, Option<String>, Option<String>)> = sqlx::query_as(
            "SELECT dkim_mode, dkim_selector, dkim_private_key FROM senders WHERE address = ? \
             ORDER BY mail_server_id = ? DESC, id LIMIT 1",
        )
        .bind(address)
        .bind(mail_server)
        .fetch_optional(self.pool())
        .await?;
        Ok(
            row.map(|(mode, selector, key)| crate::mailserver::FrozenSignature {
                own: mode == "own",
                selector: selector.unwrap_or_default(),
                encrypted_key: key.unwrap_or_default(),
            }),
        )
    }

    /// Creates a sender; the first one, or one created with `standard`, is the default of all. With
    /// [`DkimMode::Own`] a key is made and stored encrypted.
    pub async fn sender_create(
        &self,
        input: &Input,
        key: &EncryptionKey,
        now: DateTime<Utc>,
    ) -> Result<u64, StoreError> {
        let e = input.check()?;
        self.installation_server(e.mail_server).await?;
        let mut tx = self.pool().begin().await?;
        let default: Option<u64> =
            sqlx::query_scalar("SELECT id FROM senders WHERE is_default = 1 FOR UPDATE")
                .fetch_optional(&mut *tx)
                .await?;
        let id = sqlx::query(
            "INSERT INTO senders (name, address, reply_to, mail_server_id, dkim_mode, dkim_selector, created_at, \
             updated_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(&e.name)
        .bind(&e.address)
        .bind(&e.reply_to)
        .bind(e.mail_server)
        .bind(e.dkim_mode.text())
        .bind((e.dkim_mode == DkimMode::Provider && !e.dkim_selector.is_empty()).then_some(&e.dkim_selector))
        .bind(time(now))
        .bind(time(now))
        .execute(&mut *tx)
        .await?
        .last_insert_id();
        if e.dkim_mode == DkimMode::Own {
            store_new_key(&mut tx, id, key).await?;
        }
        if e.standard || default.is_none() {
            sqlx::query("UPDATE senders SET is_default = NULL WHERE is_default = 1")
                .execute(&mut *tx)
                .await?;
            sqlx::query("UPDATE senders SET is_default = 1 WHERE id = ?")
                .bind(id)
                .execute(&mut *tx)
                .await?;
        }
        tx.commit().await?;
        if e.standard && default.is_some() {
            self.drafts_follow(None).await?;
            self.default_drafts_need_test().await?;
        }
        Ok(id)
    }

    /// Changes a sender. Switching to the provider's key deletes the own key; switching back makes a new one.
    /// Changing the address or mail server leaves the DNS state unchecked.
    pub async fn sender_update(
        &self,
        id: u64,
        input: &Input,
        key: &EncryptionKey,
        now: DateTime<Utc>,
    ) -> Result<(), StoreError> {
        let e = input.check()?;
        let old = self.sender(id).await?;
        self.installation_server(e.mail_server).await?;
        let mut tx = self.pool().begin().await?;
        let recheck = domain_of(&e.address) != old.domain()
            || e.mail_server != old.mail_server_id
            || e.dkim_mode != old.dkim_mode
            || (e.dkim_mode == DkimMode::Provider
                && e.dkim_selector != old.dkim_selector.clone().unwrap_or_default())
            || (e.dkim_mode == DkimMode::Own && old.dkim_private_key.is_none());
        sqlx::query(
            "UPDATE senders SET name = ?, address = ?, reply_to = ?, mail_server_id = ?, dkim_mode = ?, \
             dkim_selector = ?, updated_at = ?, dns_state = IF(?, 'unchecked', dns_state), \
             dns_missing = IF(?, '', dns_missing), dns_warnings = IF(?, '', dns_warnings) WHERE id = ?",
        )
        .bind(&e.name)
        .bind(&e.address)
        .bind(&e.reply_to)
        .bind(e.mail_server)
        .bind(e.dkim_mode.text())
        // With its own key the selector is the program's: it stays through every change.
        .bind(match e.dkim_mode {
            DkimMode::Own => Some(own_selector(id)),
            DkimMode::Provider => Some(e.dkim_selector.clone()).filter(|s| !s.is_empty()),
        })
        .bind(time(now))
        .bind(recheck)
        .bind(recheck)
        .bind(recheck)
        .bind(id)
        .execute(&mut *tx)
        .await?;
        match e.dkim_mode {
            // Also heals a sender that should sign itself but has no key.
            DkimMode::Own if old.dkim_private_key.is_none() => {
                store_new_key(&mut tx, id, key).await?
            }
            DkimMode::Provider if old.dkim_mode == DkimMode::Own => {
                sqlx::query("UPDATE senders SET dkim_private_key = NULL, dkim_public_key = NULL WHERE id = ?")
                    .bind(id)
                    .execute(&mut *tx)
                    .await?;
            }
            _ => {}
        }
        // Newsletters on this sender move with it, also in the column the previous version reads.
        sqlx::query(
            "UPDATE mandanten SET default_global_mailserver_id = ?, server_choice_seen = ? \
             WHERE sender_id = ? AND default_global_mailserver_id <=> server_choice_seen",
        )
        .bind(e.mail_server)
        .bind(e.mail_server)
        .bind(id)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        if e.mail_server != old.mail_server_id {
            self.drafts_follow(Some(id)).await?;
        }
        if (&e.name, &e.address, &e.reply_to) != (&old.name, &old.address, &old.reply_to)
            || e.dkim_mode != old.dkim_mode
        {
            // nl-frei: Systemlauf: the sender changed, every draft sent with it needs a new test mail
            sqlx::query(
                "UPDATE campaigns c JOIN customer_senders s ON s.customer_id = c.mandant_id \
                 SET c.tested_hash = NULL WHERE c.status = 'draft' AND s.id = ?",
            )
            .bind(id)
            .execute(self.pool())
            .await?;
        }
        Ok(())
    }

    /// Makes a sender the default of all; drafts of newsletters without a choice follow it.
    pub async fn sender_make_default(&self, id: u64) -> Result<Sender, StoreError> {
        let s = self.sender(id).await?;
        let mut tx = self.pool().begin().await?;
        // Choosing the default means following it: no newsletter keeps a choice that points at the default,
        // neither the former one (stored by older versions) nor the new one.
        sqlx::query(
            "UPDATE mandanten m JOIN senders s ON s.id = m.sender_id SET m.sender_id = NULL, \
             m.default_global_mailserver_id = NULL, m.server_choice_seen = NULL \
             WHERE s.is_default = 1 OR s.id = ?",
        )
        .bind(id)
        .execute(&mut *tx)
        .await?;
        sqlx::query("UPDATE senders SET is_default = NULL WHERE is_default = 1")
            .execute(&mut *tx)
            .await?;
        sqlx::query("UPDATE senders SET is_default = 1 WHERE id = ?")
            .bind(id)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        self.drafts_follow(None).await?;
        if !s.is_default {
            self.default_drafts_need_test().await?;
        }
        Ok(s)
    }

    /// Chooses the sender of a newsletter; `None` or the default of all = follow the default. Its drafts follow
    /// (they then need a new test mail); approved sends keep what was tested.
    pub async fn assign_sender(
        &self,
        customer: u64,
        sender: Option<u64>,
    ) -> Result<Option<Sender>, StoreError> {
        let chosen = match sender {
            Some(id) => Some(self.sender(id).await?),
            None => None,
        };
        let choice = chosen.as_ref().filter(|s| !s.is_default).map(|s| s.id);
        // The server too, for a rollback to the previous version (see migration 0085).
        let server = chosen
            .as_ref()
            .filter(|s| !s.is_default)
            .map(|s| s.mail_server_id);
        let n = sqlx::query(
            "UPDATE mandanten SET sender_id = ?, default_global_mailserver_id = ?, server_choice_seen = ? \
             WHERE id = ?",
        )
            .bind(choice)
            .bind(server)
            .bind(server)
            .bind(customer)
            .execute(self.pool())
            .await?
            .rows_affected();
        if n == 0
            && !sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM mandanten WHERE id = ?")
                .bind(customer)
                .fetch_one(self.pool())
                .await?
                .is_positive()
        {
            return Err(StoreError::NotFound);
        }
        self.customer_drafts_follow(customer).await?;
        self.sender_of(customer).await
    }

    /// Deletes a sender nobody needs: not the default, not chosen by a newsletter, no unfinished send.
    pub async fn sender_delete(&self, id: u64) -> Result<Sender, StoreError> {
        let s = self.sender(id).await?;
        if s.is_default {
            return Err(StoreError::State(
                "Das ist der Standard. Bitte zuerst einen anderen Absender zum Standard machen."
                    .into(),
            ));
        }
        let used = self.sender_assigned_to(id).await?;
        if !used.is_empty() {
            return Err(StoreError::State(format!(
                "Noch ausgewählt bei: {}. Dort bitte zuerst einen anderen Absender wählen.",
                used.join(", ")
            )));
        }
        if self.sender_in_use(id).await? > 0 {
            return Err(StoreError::State(
                "Ein Versand mit diesem Absender ist noch nicht fertig.".into(),
            ));
        }
        sqlx::query("DELETE FROM senders WHERE id = ?")
            .bind(id)
            .execute(self.pool())
            .await?;
        Ok(s)
    }

    /// Stores the result of a DNS check.
    pub async fn save_dns_state(
        &self,
        id: u64,
        state: DnsState,
        missing: &[String],
        unconfirmed: &[String],
        now: DateTime<Utc>,
    ) -> Result<(), StoreError> {
        self.save_dns_result(id, state, missing, unconfirmed, &[], now)
            .await
    }

    async fn save_dns_result(
        &self,
        id: u64,
        state: DnsState,
        missing: &[String],
        unconfirmed: &[String],
        warnings: &[String],
        now: DateTime<Utc>,
    ) -> Result<(), StoreError> {
        let state = match state {
            DnsState::Ready => "ready",
            DnsState::Incomplete => "incomplete",
            DnsState::Unchecked => "unchecked",
        };
        sqlx::query(
            "UPDATE senders SET dns_state = ?, dns_missing = ?, dns_warnings = ?, dns_checked_at = ? WHERE id = ?",
        )
        .bind(state)
        .bind(
            missing
                .iter()
                .cloned()
                .chain(unconfirmed.iter().map(|u| format!("?{u}")))
                .collect::<Vec<_>>()
                .join(", "),
        )
        .bind(warnings.join(", "))
        .bind(time(now))
        .bind(id)
        .execute(self.pool())
        .await?;
        Ok(())
    }

    /// Drafts follow the mail server of their newsletter's sender (all newsletters, or those of one sender).
    async fn drafts_follow(&self, sender: Option<u64>) -> Result<(), StoreError> {
        // nl-frei: Systemlauf: the default or a sender's server changed, drafts move along
        sqlx::query(
            "UPDATE campaigns c JOIN customer_senders s ON s.customer_id = c.mandant_id \
             SET c.mailserver_id = s.mail_server_id, c.tested_hash = IF(c.mailserver_id <=> s.mail_server_id, \
             c.tested_hash, NULL) WHERE c.status = 'draft' AND (? IS NULL OR s.id = ?)",
        )
        .bind(sender)
        .bind(sender)
        .execute(self.pool())
        .await?;
        Ok(())
    }

    /// Another default sender: drafts of newsletters without an own choice now go out as somebody else, so their
    /// test mail proves nothing any more.
    async fn default_drafts_need_test(&self) -> Result<(), StoreError> {
        // nl-frei: Systemlauf: the default sender changed
        sqlx::query(
            "UPDATE campaigns c JOIN mandanten k ON k.id = c.mandant_id SET c.tested_hash = NULL \
             WHERE c.status = 'draft' AND k.sender_id IS NULL",
        )
        .execute(self.pool())
        .await?;
        Ok(())
    }

    async fn customer_drafts_follow(&self, customer: u64) -> Result<(), StoreError> {
        // nl-frei: customer level (`mailserver.verwalten`): the customer's drafts follow its sender
        sqlx::query(
            "UPDATE campaigns c JOIN customer_senders s ON s.customer_id = c.mandant_id \
             SET c.mailserver_id = s.mail_server_id, c.tested_hash = NULL \
             WHERE c.mandant_id = ? AND c.status = 'draft'",
        )
        .bind(customer)
        .execute(self.pool())
        .await?;
        Ok(())
    }
}

async fn store_new_key(
    tx: &mut sqlx::Transaction<'_, sqlx::MySql>,
    id: u64,
    key: &EncryptionKey,
) -> Result<(), StoreError> {
    let (pem, public) = generate_key()?;
    sqlx::query("UPDATE senders SET dkim_private_key = ?, dkim_public_key = ?, dkim_selector = ? WHERE id = ?")
        .bind(key.encrypt(&pem))
        .bind(public)
        .bind(own_selector(id))
        .bind(id)
        .execute(&mut **tx)
        .await?;
    Ok(())
}

/// The foreign DKIM verifier the tests share with the end-to-end suite.
#[cfg(test)]
#[path = "../tests/gemeinsam/dkim_check.rs"]
mod dkim_check;

#[cfg(test)]
mod tests {
    use super::{dkim_check::verify, *};

    #[test]
    fn domain_is_read_from_the_address() {
        assert_eq!(
            domain_of("Post@Verein.Example.Test."),
            "verein.example.test"
        );
        assert_eq!(domain_of("kein-at"), "");
    }

    #[test]
    fn input_rejects_an_address_in_the_name_and_a_bad_address() {
        let ok = Input {
            name: "Beispielpraxis".into(),
            address: "post@praxis.example.test".into(),
            mail_server: 1,
            ..Default::default()
        };
        assert!(ok.check().is_ok());
        let named = Input {
            name: "Praxis <post@praxis.example.test>".into(),
            ..ok.clone()
        };
        assert!(named.check().is_err());
        let bad = Input {
            address: "post@".into(),
            ..ok.clone()
        };
        assert!(bad.check().is_err());
        let no_server = Input {
            mail_server: 0,
            ..ok
        };
        assert!(no_server.check().is_err());
    }

    fn incomplete(missing: &[&str], unconfirmed: &[&str]) -> Sender {
        Sender {
            id: 1,
            name: "Beispielpraxis".into(),
            address: "post@praxis.example.test".into(),
            reply_to: String::new(),
            mail_server_id: 1,
            mail_server_label: "Postausgang".into(),
            dkim_mode: DkimMode::Provider,
            dkim_selector: None,
            dkim_private_key: None,
            dkim_public_key: None,
            is_default: false,
            dns_state: DnsState::Incomplete,
            dns_missing: missing.iter().map(|s| (*s).to_string()).collect(),
            dns_unconfirmed: unconfirmed.iter().map(|s| (*s).to_string()).collect(),
            dns_warnings: vec![],
            dns_checked_at: None,
        }
    }

    #[test]
    fn the_warning_tells_missing_from_not_confirmed() {
        let w = incomplete(&["DMARC"], &["SPF"]).warning().unwrap();
        assert!(w.contains("fehlt noch: DMARC."), "{w}");
        assert!(w.contains("Nicht bestätigt: SPF"), "{w}");
        assert!(!w.contains("fehlt noch: SPF"), "{w}");
        let w = incomplete(&[], &["SPF"]).warning().unwrap();
        assert!(!w.contains("fehlt"), "{w}");
        assert!(w.contains("Das kann trotzdem stimmen"), "{w}");
    }

    fn signed_mail(body: &str) -> (String, String) {
        signed(body, None, vec![])
    }

    /// The finished mail as it goes to the mail server, and the DNS value of its key.
    fn signed(
        body: &str,
        html: Option<&str>,
        inline: Vec<crate::mailer::InlineImage>,
    ) -> (String, String) {
        signed_as("post@verein.example.test", body, html, inline)
    }

    fn signed_as(
        address: &str,
        body: &str,
        html: Option<&str>,
        inline: Vec<crate::mailer::InlineImage>,
    ) -> (String, String) {
        let (pem, public) = generate_key().expect("key");
        let k = crate::encryption::test_key();
        let mut ms = crate::mailserver::test_mailserver();
        ms.absender_adresse = address.into();
        ms.dkim = Some(Signing {
            selector: "nl7".into(),
            domain: domain_of(address),
            encrypted_key: k.encrypt(&pem),
        });
        let (from, _) = crate::mailer::absender(&ms).expect("from");
        let mail = crate::mailer::Mail {
            to: "leser@example.test".into(),
            subject: "Hallo   aus dem\tVerein".into(),
            body: body.into(),
            headers: vec![(
                "List-Unsubscribe".into(),
                "<https://news.example.test/abmelden?t=1>".into(),
            )],
            html: html.map(str::to_string),
            inline,
        };
        let mut msg = crate::mailer::build(&from, None, &mail).expect("build");
        sign(&mut msg, &ms, &k).expect("sign");
        let raw = String::from_utf8(msg.formatted()).expect("utf8");
        // A bare line feed would be rewritten on the way and break the body hash.
        assert!(!raw.replace("\r\n", "").contains('\n'), "{raw}");
        (raw, dkim_value(&public))
    }

    async fn check(raw: &str, record: &str) {
        verify(raw.as_bytes(), record)
            .await
            .unwrap_or_else(|e| panic!("{e}\n{raw}"));
    }

    #[tokio::test]
    async fn own_key_signs_a_mail_that_verifies_with_the_published_key() {
        let (raw, record) = signed_mail("Text  mit   Leerzeichen \r\n\r\nZweite Zeile\r\n\r\n\r\n");
        let unfolded = raw.replace("\r\n ", " ");
        assert!(
            unfolded.contains(
                "DKIM-Signature: v=1; a=rsa-sha256; c=relaxed/relaxed; d=verein.example.test; s=nl7;"
            ),
            "{raw}"
        );
        assert!(record.starts_with("v=DKIM1; k=rsa; p=MII"));
        check(&raw, &record).await;
    }

    #[tokio::test]
    async fn an_umlaut_domain_gets_a_valid_own_signature() {
        let (raw, record) = signed_as("post@Prüfung.example.test", "Hallo\r\n", None, vec![]);
        let unfolded = raw.replace("\r\n ", " ");
        assert!(unfolded.contains("d=xn--prfung-4ya.example.test;"), "{raw}");
        assert!(
            unfolded.contains("post@xn--prfung-4ya.example.test"),
            "{raw}"
        );
        assert!(raw.is_ascii(), "{raw}");
        check(&raw, &record).await;
    }

    #[tokio::test]
    async fn indented_lines_verify() {
        let (raw, record) = signed_mail("Liste:\r\n  - eins\r\n\t\t- zwei  \r\n   \r\nEnde\r\n");
        check(&raw, &record).await;
    }

    #[tokio::test]
    async fn indented_html_with_long_lines_verifies() {
        let long = "Ein langer Satz ohne Umbruch. ".repeat(40);
        let html = format!(
            "<html>\n  <body>\n    <table>\n      <tr><td>Grüße aus der Praxis</td></tr>\n    </table>\n    <p>{long}</p>\n  </body>\n</html>\n"
        );
        let (raw, record) = signed(&format!("  {long}\r\n"), Some(&html), vec![]);
        check(&raw, &record).await;
    }

    #[tokio::test]
    async fn embedded_image_verifies() {
        let image = crate::mailer::InlineImage {
            cid: "media-1@newsletter".into(),
            mime: "image/png".into(),
            data: (0..=255u8).cycle().take(5000).collect(),
        };
        let (raw, record) = signed(
            "Text\r\n",
            Some("<p>Bild</p>\n  <img src=\"cid:media-1@newsletter\">"),
            vec![image],
        );
        // The folded boundary line of multipart/related is itself an indented body line.
        assert!(raw.contains("\r\n boundary="), "{raw}");
        check(&raw, &record).await;
    }

    #[tokio::test]
    async fn a_changed_mail_no_longer_verifies() {
        let (raw, record) = signed_mail("Original\r\n");
        for changed in [
            raw.replace("Subject: Hallo", "Subject: Hallo!"),
            raw.replace("Original", "Geaendert"),
            raw.replace("Original", " Original"),
        ] {
            assert!(
                verify(changed.as_bytes(), &record).await.is_err(),
                "{changed}"
            );
        }
        // A second, unrelated key does not verify it either.
        let (_, other) = generate_key().expect("key");
        assert!(verify(raw.as_bytes(), &dkim_value(&other)).await.is_err());
    }
}
