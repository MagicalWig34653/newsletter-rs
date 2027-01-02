//! The audit log (card D39D6B66): the catalog of every action with the sentence people read, and the filtered,
//! paged read used by the administration and the assistant. Rows are written by `benutzer::protokollieren`;
//! details never contain addresses of recipients when read here.

use crate::german_time::midnight_utc;
use crate::store::{Store, StoreError};
use chrono::{DateTime, NaiveDate, NaiveDateTime, Utc};
use serde::Serialize;
use sqlx::{MySql, QueryBuilder, Row};

/// Entries per page if the caller does not ask for less.
pub const PAGE: u32 = 50;
const MAX_PAGE: u32 = 200;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Area {
    Recipients,
    Tags,
    Forms,
    Drafts,
    MailServers,
    Website,
    People,
    Settings,
    Customers,
    Logins,
}

impl Area {
    pub const ALL: [Area; 10] = [
        Area::Recipients,
        Area::Tags,
        Area::Forms,
        Area::Drafts,
        Area::MailServers,
        Area::Website,
        Area::People,
        Area::Settings,
        Area::Customers,
        Area::Logins,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Area::Recipients => "recipients",
            Area::Tags => "tags",
            Area::Forms => "forms",
            Area::Drafts => "drafts",
            Area::MailServers => "mail_servers",
            Area::Website => "website",
            Area::People => "people",
            Area::Settings => "settings",
            Area::Customers => "newsletters",
            Area::Logins => "logins",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Area::Recipients => "Empfänger",
            Area::Tags => "Tags und Adressgruppen",
            Area::Forms => "Formulare",
            Area::Drafts => "Entwürfe und Versände",
            Area::MailServers => "Mailserver",
            Area::Website => "Domains und Website",
            Area::People => "Personen und Rechte",
            Area::Settings => "Einstellungen",
            Area::Customers => "Newsletter",
            Area::Logins => "Anmeldungen",
        }
    }
}

/// Every action that is written, with the sentence the log shows. A new action needs a line here: writing one
/// that is missing fails in debug builds and in the source test below.
pub const ACTIONS: &[(&str, Area, &str)] = &[
    ("kontakt.anlegen", Area::Recipients, "Empfänger hinzugefügt"),
    ("kontakt.abmelden", Area::Recipients, "Empfänger abgemeldet"),
    (
        "kontakt.aendern",
        Area::Recipients,
        "Neue Adresse eingetragen",
    ),
    (
        "kontakt.aendern_verwerfen",
        Area::Recipients,
        "Neue Adresse verworfen",
    ),
    ("kontakt.export", Area::Recipients, "Empfänger exportiert"),
    ("contact.delete", Area::Recipients, "Empfänger gelöscht"),
    (
        "contact.delete_due",
        Area::Recipients,
        "Empfänger nach Frist gelöscht",
    ),
    (
        "contact.unblock",
        Area::Recipients,
        "Sperre einer gelöschten Adresse aufgehoben",
    ),
    (
        "contact.note",
        Area::Recipients,
        "Notiz zu einem Empfänger gespeichert",
    ),
    (
        "kontakt.tag_setzen",
        Area::Recipients,
        "Tag bei Empfänger gesetzt",
    ),
    (
        "kontakt.tag_entfernen",
        Area::Recipients,
        "Tag bei Empfänger entfernt",
    ),
    (
        "kontakt.tag_ohne_bestaetigung",
        Area::Recipients,
        "Ohne Bestätigung zugeordnet",
    ),
    (
        "kontakt.tag_bestaetigung_angefordert",
        Area::Recipients,
        "Bestätigungs-Mail für Zuordnung angefordert",
    ),
    (
        "kontakt.wieder_anmelden_bestaetigung",
        Area::Recipients,
        "Bestätigungs-Mail zum Wiederanmelden angefordert",
    ),
    (
        "kontakt.wieder_anmelden_ohne_bestaetigung",
        Area::Recipients,
        "Ohne Bestätigung wieder angemeldet",
    ),
    ("import.ausfuehren", Area::Recipients, "Import ausgeführt"),
    ("tag.anlegen", Area::Tags, "Tag angelegt"),
    ("tag.aendern", Area::Tags, "Tag geändert"),
    ("tag.loeschen", Area::Tags, "Tag gelöscht"),
    ("contact_group.create", Area::Tags, "Adressgruppe angelegt"),
    ("contact_group.rename", Area::Tags, "Adressgruppe umbenannt"),
    ("contact_group.delete", Area::Tags, "Adressgruppe gelöscht"),
    (
        "contact_group.members",
        Area::Tags,
        "Mitglieder einer Adressgruppe geändert",
    ),
    ("form.create", Area::Forms, "Formular angelegt"),
    ("form.update", Area::Forms, "Formular geändert"),
    ("form.test", Area::Forms, "Formular getestet"),
    ("form.publish", Area::Forms, "Formular veröffentlicht"),
    ("form.delete", Area::Forms, "Formular gelöscht"),
    (
        "form_template.draft",
        Area::Forms,
        "Formular-HTML: Entwurf begonnen",
    ),
    (
        "form_template.discard",
        Area::Forms,
        "Formular-HTML: Entwurf verworfen",
    ),
    (
        "form_template.publish",
        Area::Forms,
        "Formular-HTML veröffentlicht",
    ),
    (
        "form_template.restore",
        Area::Forms,
        "Formular-HTML: frühere Version als Entwurf geholt",
    ),
    (
        "form_template.use_newsletter",
        Area::Forms,
        "Formular nutzt wieder die Vorlage",
    ),
    (
        "form_template.link",
        Area::Forms,
        "Formular-HTML: Vorschau-Link für die Website erstellt",
    ),
    (
        "form_template.look",
        Area::Forms,
        "Aussehen der Website für die Vorschau geladen",
    ),
    ("versand.anlegen", Area::Drafts, "Entwurf angelegt"),
    ("campaign.delete", Area::Drafts, "Entwurf gelöscht"),
    ("versand.aendern", Area::Drafts, "Entwurf geändert"),
    (
        "versand.version_restore",
        Area::Drafts,
        "Frühere Fassung zurückgeholt",
    ),
    (
        "campaign.copy",
        Area::Drafts,
        "Versand als Entwurf übernommen",
    ),
    // Only shared views are logged: a private one is nobody else's business.
    (
        "saved_view.create",
        Area::Recipients,
        "Ansicht für alle gespeichert",
    ),
    (
        "saved_view.update",
        Area::Recipients,
        "Geteilte Ansicht geändert",
    ),
    (
        "saved_view.delete",
        Area::Recipients,
        "Geteilte Ansicht gelöscht",
    ),
    ("template.save", Area::Drafts, "Vorlage gespeichert"),
    ("template.rename", Area::Drafts, "Vorlage umbenannt"),
    ("template.delete", Area::Drafts, "Vorlage gelöscht"),
    ("template.use", Area::Drafts, "Entwurf aus Vorlage angelegt"),
    (
        "versand.mailserver",
        Area::Drafts,
        "Mailserver eines Entwurfs gewählt",
    ),
    ("versand.test", Area::Drafts, "Test-Mail verschickt"),
    ("versand.freigeben", Area::Drafts, "Versand freigegeben"),
    ("versand.anhalten", Area::Drafts, "Versand angehalten"),
    ("campaign.schedule", Area::Drafts, "Versand geplant"),
    ("campaign.reschedule", Area::Drafts, "Versandzeit geändert"),
    ("campaign.cancel", Area::Drafts, "Planung abgebrochen"),
    ("versand.fortsetzen", Area::Drafts, "Versand fortgesetzt"),
    (
        "campaign.resend",
        Area::Drafts,
        "Nicht Erreichte noch einmal angeschrieben",
    ),
    (
        "mailserver.anlegen",
        Area::MailServers,
        "Mailserver angelegt",
    ),
    (
        "mailserver.aendern",
        Area::MailServers,
        "Mailserver geändert",
    ),
    (
        "mailserver.loeschen",
        Area::MailServers,
        "Mailserver gelöscht",
    ),
    (
        "mailserver.standard",
        Area::MailServers,
        "Mailserver als Standard gewählt",
    ),
    (
        "mailserver.assign",
        Area::MailServers,
        "Mailserver des Newsletters gewählt",
    ),
    ("mailserver.check", Area::MailServers, "Verbindung geprüft"),
    (
        "mailserver.bounces",
        Area::MailServers,
        "Abholen der Rückläufer geändert",
    ),
    (
        "mailserver.test",
        Area::MailServers,
        "Test-Mail über den Mailserver",
    ),
    ("sender.create", Area::MailServers, "Absender angelegt"),
    ("sender.update", Area::MailServers, "Absender geändert"),
    ("sender.delete", Area::MailServers, "Absender gelöscht"),
    (
        "sender.default",
        Area::MailServers,
        "Absender als Standard gewählt",
    ),
    (
        "sender.assign",
        Area::MailServers,
        "Absender des Newsletters gewählt",
    ),
    ("sender.check", Area::MailServers, "DNS-Einträge geprüft"),
    ("domain.add", Area::Website, "Domain hinzugefügt"),
    ("domain.check", Area::Website, "Domain geprüft"),
    ("domain.remove", Area::Website, "Domain entfernt"),
    (
        "sender.test",
        Area::MailServers,
        "Test-Mail eines Absenders verschickt",
    ),
    (
        "sender.signature_check",
        Area::MailServers,
        "Unterschrift einer angekommenen Mail geprüft",
    ),
    (
        "adresse_in_mails",
        Area::Website,
        "Adresse in E-Mails geändert",
    ),
    (
        "adresse_formular",
        Area::Website,
        "Adresse eines Formulars geändert",
    ),
    (
        "form.link_address",
        Area::Website,
        "Adresse eines Formulars geändert",
    ),
    (
        "adresse_entfernt",
        Area::Website,
        "Adresse in E-Mails entfernt",
    ),
    ("benutzer.anlegen", Area::People, "Person angelegt"),
    ("benutzer.sperren", Area::People, "Person gesperrt"),
    ("benutzer.entsperren", Area::People, "Person entsperrt"),
    (
        "benutzer.kunde_hinzu",
        Area::People,
        "Newsletter hinzugefügt",
    ),
    (
        "benutzer.kunde_entfernt",
        Area::People,
        "Newsletter entfernt",
    ),
    ("benutzer.gruppen", Area::People, "Rollen geändert"),
    (
        "benutzer.einrichten",
        Area::People,
        "Passkey über Link eingerichtet",
    ),
    ("benutzer.link", Area::People, "Einladung geschickt"),
    (
        "benutzer.link_shown",
        Area::People,
        "Link zum Weitergeben angezeigt",
    ),
    (
        "benutzer.reset",
        Area::People,
        "Zugang zurücksetzen angestoßen",
    ),
    ("benutzer.passwort", Area::People, "Passwort geändert"),
    (
        "benutzer.zweistufig",
        Area::People,
        "Zweite Stufe zum Passwort geändert",
    ),
    ("user.rename", Area::People, "Name geändert"),
    (
        "user.statistics_level",
        Area::People,
        "Statistiken geändert",
    ),
    ("user.email", Area::People, "Anmelde-Adresse geändert"),
    (
        "user.sign_out",
        Area::People,
        "Von allen Geräten abgemeldet",
    ),
    (
        "user.manages_all",
        Area::People,
        "Recht für alle Newsletter geändert",
    ),
    ("konto.name", Area::People, "Eigenen Namen geändert"),
    (
        "konto.adresse",
        Area::People,
        "Eigene Anmelde-Adresse geändert",
    ),
    ("passkey.anlegen", Area::People, "Passkey angelegt"),
    ("passkey.umbenennen", Area::People, "Passkey umbenannt"),
    ("passkey.entfernen", Area::People, "Passkey entfernt"),
    ("role.create", Area::People, "Rolle angelegt"),
    ("role.rights", Area::People, "Rechte einer Rolle geändert"),
    (
        "role.edit",
        Area::People,
        "Rolle umbenannt oder beschrieben",
    ),
    ("role.delete", Area::People, "Rolle gelöscht"),
    // Rights groups before the roles: entries of the past.
    ("gruppe.anlegen", Area::People, "Gruppe angelegt"),
    (
        "gruppe.rechte",
        Area::People,
        "Rechte einer Gruppe geändert",
    ),
    (
        "gruppe.newsletter",
        Area::People,
        "Newsletter einer Gruppe geändert",
    ),
    (
        "group.edit",
        Area::People,
        "Gruppe umbenannt oder beschrieben",
    ),
    ("newsletter.aendern", Area::Settings, "Newsletter geändert"),
    (
        "deletion_periods.set",
        Area::Settings,
        "Löschfristen geändert",
    ),
    ("newsletter.delete", Area::Settings, "Newsletter gelöscht"),
    (
        "newsletter.storage_limit",
        Area::Customers,
        "Speichergrenze geändert",
    ),
    (
        "signup_mail.save",
        Area::Settings,
        "Mail oder Seite an Leser gespeichert",
    ),
    (
        "signup_mail.test",
        Area::Settings,
        "Mail oder Seite an Leser geprüft",
    ),
    (
        "signup_mail.publish",
        Area::Settings,
        "Mail oder Seite an Leser übernommen",
    ),
    (
        "signup_mail.reset",
        Area::Settings,
        "Mail oder Seite an Leser auf Standard zurückgesetzt",
    ),
    (
        "signup_mail.restore",
        Area::Settings,
        "Frühere Fassung einer Anmelde-Mail zurückgeholt",
    ),
    (
        "reader_message.save",
        Area::Settings,
        "Meldung im Formular geändert",
    ),
    (
        "signup_mail.enabled",
        Area::Settings,
        "Willkommens-Mail geschaltet",
    ),
    ("media.upload", Area::Drafts, "Datei hochgeladen"),
    ("media.replace", Area::Drafts, "Datei ersetzt"),
    (
        "media.restore",
        Area::Drafts,
        "Frühere Fassung zurückgeholt",
    ),
    ("media.delete", Area::Drafts, "Datei gelöscht"),
    ("media.alt_text", Area::Drafts, "Bildbeschreibung geändert"),
    ("customer.archive", Area::Settings, "Newsletter stillgelegt"),
    (
        "customer.restore",
        Area::Settings,
        "Newsletter wieder eingeschaltet",
    ),
    ("customer.delete", Area::Settings, "Newsletter gelöscht"),
    (
        "kunde.angaben",
        Area::Settings,
        "Angaben zum Newsletter geändert",
    ),
    (
        "signup_protection.save",
        Area::Settings,
        "Anmeldeschutz geändert",
    ),
    (
        "installation.einstellungen",
        Area::Settings,
        "Server-Einstellungen geändert",
    ),
    ("anmeldung.erfolg", Area::Logins, "Angemeldet"),
    (
        "anmeldung.fehlgeschlagen",
        Area::Logins,
        "Anmeldung fehlgeschlagen",
    ),
    ("anmeldung.abgemeldet", Area::Logins, "Abgemeldet"),
    (
        "anmeldung.sitzung_beendet",
        Area::Logins,
        "Ein Gerät abgemeldet",
    ),
    (
        "anmeldung.andere_beendet",
        Area::Logins,
        "Alle anderen Geräte und Assistenten abgemeldet",
    ),
    ("kunde.anlegen", Area::Customers, "Newsletter angelegt"),
    ("kunde.umbenennen", Area::Customers, "Newsletter umbenannt"),
    (
        "newsletter.address",
        Area::Customers,
        "Adresse der Anmeldeseite geändert",
    ),
    (
        "newsletter_group.create",
        Area::Customers,
        "Newsletter-Gruppe angelegt",
    ),
    (
        "newsletter_group.rename",
        Area::Customers,
        "Newsletter-Gruppe umbenannt",
    ),
    (
        "newsletter_group.delete",
        Area::Customers,
        "Newsletter-Gruppe gelöscht",
    ),
    (
        "newsletter_group.assign",
        Area::Customers,
        "Gruppe eines Newsletters geändert",
    ),
    (
        "assigned_in",
        Area::Customers,
        "Von einem anderen Newsletter zugewiesen",
    ),
    (
        "assigned_out",
        Area::Customers,
        "Einem anderen Newsletter zugewiesen",
    ),
];

fn lookup(action: &str) -> Option<(Area, &'static str)> {
    ACTIONS
        .iter()
        .find(|(key, ..)| *key == action)
        .map(|&(_, area, text)| (area, text))
}

pub fn known(action: &str) -> bool {
    lookup(action).is_some()
}

/// The sentence for an action; rows of a newer version than this one stay readable.
pub fn sentence(action: &str) -> &'static str {
    lookup(action).map_or("Änderung", |(_, text)| text)
}

/// What narrows the log down. Every field is optional.
#[derive(Debug, Default, Clone)]
pub struct Filter {
    /// Person who acted; `Some(0)`: nobody (server, command line).
    pub person: Option<u64>,
    pub area: Option<Area>,
    pub action: Option<String>,
    /// Kind and id of one object.
    pub object: Option<(String, u64)>,
    pub from: Option<NaiveDate>,
    pub to: Option<NaiveDate>,
    /// Only entries older than this one ("load more").
    pub before: Option<u64>,
    pub limit: Option<u32>,
}

/// The filter as it arrives, from the address of the page or the arguments of the assistant.
#[derive(Debug, Default, serde::Deserialize)]
#[serde(default)]
pub struct Query {
    /// Id on the page (`0`: nobody), name or address for the assistant.
    pub person: Option<String>,
    pub area: Option<String>,
    pub action: Option<String>,
    pub object_type: Option<String>,
    pub object_id: Option<u64>,
    pub from: Option<String>,
    pub to: Option<String>,
    pub before: Option<u64>,
    pub limit: Option<u32>,
    /// Customer for a download (a link cannot send the header of the customer switch).
    pub kunde: Option<u64>,
}

impl Query {
    /// The checked filter, without the person (page and assistant name people differently). The error is the
    /// sentence for the person.
    pub fn filter(self) -> Result<Filter, String> {
        let set = |v: Option<String>| v.filter(|v| !v.is_empty());
        let area = match set(self.area) {
            Some(key) => Some(
                Area::ALL
                    .into_iter()
                    .find(|a| a.key() == key)
                    .ok_or("Diesen Bereich gibt es nicht.")?,
            ),
            None => None,
        };
        let day = |v: Option<String>| {
            set(v)
                .map(|v| {
                    NaiveDate::parse_from_str(&v, "%Y-%m-%d")
                        .map_err(|_| "Bitte ein Datum in der Form 2026-12-31 angeben.".to_string())
                })
                .transpose()
        };
        let (from, to) = (day(self.from)?, day(self.to)?);
        if matches!((from, to), (Some(a), Some(b)) if a > b) {
            return Err("Das Enddatum liegt vor dem Anfangsdatum.".into());
        }
        Ok(Filter {
            person: None,
            area,
            action: set(self.action),
            object: set(self.object_type).zip(self.object_id),
            from,
            to,
            before: self.before,
            limit: self.limit,
        })
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Object {
    #[serde(rename = "type")]
    pub kind: String,
    pub id: u64,
    /// Name, subject or, for recipients, only the words for the link. `None` if it is gone.
    pub label: Option<String>,
    pub deleted: bool,
    /// Path inside the administration; `None` without the right to see it or if it is gone.
    pub link: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Entry {
    pub id: u64,
    pub at: DateTime<Utc>,
    /// Full line, for example "Mia Muster über den Assistenten".
    pub who: String,
    /// The person alone.
    pub name: String,
    pub via_assistant: bool,
    pub user_id: Option<u64>,
    pub action: String,
    pub text: String,
    pub area: &'static str,
    /// What kind of thing it is, in words.
    pub object_kind: &'static str,
    pub object: Option<Object>,
    pub details: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct Page {
    pub entries: Vec<Entry>,
    pub more: bool,
    /// All entries matching the filter, not only this page.
    pub total: i64,
}

/// One kind of object, under the names used by the writers.
fn kind(object_type: &str) -> &str {
    match object_type {
        "person" => "user",
        "recipient" => "contact",
        "mail_server" => "mailserver",
        other => other,
    }
}

pub fn object_kind(object_type: &str) -> &'static str {
    match kind(object_type) {
        "contact" => "Empfänger",
        "campaign" => "Versand",
        "user" => "Person",
        "group" => "Gruppe",
        "role" => "Rolle",
        "tag" => "Tag",
        "form" => "Formular",
        "contact_group" => "Adressgruppe",
        "mailserver" => "Mailserver",
        "sender" => "Absender",
        "media" => "Bild",
        "template" => "Vorlage",
        "mandant" => "Newsletter",
        "newsletter" => "Newsletter",
        "passkey" => "Passkey",
        _ => "",
    }
}

/// Name of the object, only while it belongs to the customer of the entry.
// nl-frei: audit log: customer right `benutzer.verwalten`, of campaigns only subject and draft state
const LABEL: &str = "CASE a.object_type \
    WHEN 'user' THEN (SELECT COALESCE(NULLIF(name, ''), email) FROM users WHERE id = a.object_id) \
    WHEN 'group' THEN (SELECT name FROM user_groups WHERE id = a.object_id AND mandant_id = a.mandant_id) \
    WHEN 'role' THEN (SELECT name FROM roles WHERE id = a.object_id) \
    WHEN 'campaign' THEN (SELECT subject FROM campaigns WHERE id = a.object_id AND mandant_id = a.mandant_id) \
    WHEN 'contact' THEN (SELECT '' FROM contacts WHERE id = a.object_id AND mandant_id = a.mandant_id) \
    WHEN 'tag' THEN (SELECT name FROM tags WHERE id = a.object_id AND mandant_id = a.mandant_id) \
    WHEN 'form' THEN (SELECT name FROM optin_ways WHERE id = a.object_id AND mandant_id = a.mandant_id) \
    WHEN 'contact_group' THEN (SELECT name FROM contact_groups WHERE id = a.object_id AND mandant_id = a.mandant_id) \
    WHEN 'mailserver' THEN (SELECT label FROM customer_mailservers WHERE id = a.object_id AND customer_id = a.mandant_id) \
    WHEN 'sender' THEN (SELECT name FROM customer_senders WHERE id = a.object_id AND customer_id = a.mandant_id) \
    WHEN 'template' THEN (SELECT name FROM mail_templates WHERE id = a.object_id AND mandant_id = a.mandant_id) \
    WHEN 'media' THEN (SELECT filename FROM media WHERE id = a.object_id AND customer_id = a.mandant_id) \
    WHEN 'newsletter' THEN (SELECT name FROM newsletters WHERE id = a.object_id AND mandant_id = a.mandant_id) \
    WHEN 'mandant' THEN (SELECT name FROM mandanten WHERE id = a.object_id AND id = a.mandant_id) \
    END";

/// The link to an object and the right needed to follow it.
fn target(kind: &str, id: u64, draft: bool) -> Option<(String, &'static str)> {
    Some(match kind {
        "user" => (format!("/people/person/{id}"), "benutzer.verwalten"),
        "role" => ("/people/roles".into(), "gruppen.verwalten"),
        "campaign" if draft => (format!("/drafts/{id}"), "versand.lesen"),
        "campaign" => (format!("/campaigns/{id}"), "versand.lesen"),
        "contact" => (format!("/recipients/{id}"), "kontakte.lesen"),
        "tag" => ("/tags".into(), "kontakte.lesen"),
        "form" => ("/forms".into(), "kontakte.lesen"),
        "contact_group" => (format!("/recipients?groups={id}"), "kontakte.lesen"),
        "mailserver" => ("/mail-servers".into(), "mailserver.verwalten"),
        "sender" => (format!("/senders/{id}"), "mailserver.verwalten"),
        "media" => (format!("/media/{id}"), "versand.lesen"),
        "template" => ("/templates".into(), "versand.lesen"),
        "newsletter" | "mandant" => ("/settings".into(), "einstellungen.lesen"),
        _ => return None,
    })
}

/// Sentence and details of one row in words for people.
pub fn words(action: &str, object_type: &str, details: &str) -> (String, String) {
    // „Entfernen“ hit the last customer of the person: that blocks the access, the membership stays.
    // Entries written before the rename say "Kunde".
    if let Some(customer) = details
        .strip_prefix("Letzter Newsletter entfernt: ")
        .or_else(|| details.strip_prefix("Letzter Kunde entfernt: ")) // old-wording: stored entries
        && action == "benutzer.sperren"
    {
        return (
            "Beim letzten Newsletter entfernt, Zugang gesperrt".into(),
            format!("Newsletter: {customer}"),
        );
    }
    (
        sentence(action).into(),
        readable(action, object_type, details),
    )
}

/// Stored details in words for people: no addresses of recipients, no internal keys, nothing twice.
fn readable(action: &str, object_type: &str, details: &str) -> String {
    let mut text = details.to_string();
    if kind(object_type) == "contact" {
        // "how: Tag „Kurs“, address": the sentence already says how, the address belongs to the recipient page.
        for how in [
            "ohne Bestätigung zugeordnet: ",
            "Bestätigungs-Mail angefordert: ",
        ] {
            if let Some(rest) = text.strip_prefix(how) {
                text = rest.to_string();
            }
        }
        text = text
            .split(", ")
            .filter(|part| !part.contains('@'))
            .collect::<Vec<_>>()
            .join(", ");
    }
    match action {
        "contact_group.members" => text
            .replace(", aufgenommen: true", " hinzugefügt")
            .replace(", aufgenommen: false", " herausgenommen"),
        "adresse_in_mails" => match text.split_once(' ') {
            Some(("system", _)) => "Adresse des Newsletter-Systems".into(),
            Some((_, host)) if !host.is_empty() => host.to_string(),
            _ if text.trim() == "system" => "Adresse des Newsletter-Systems".into(),
            _ => String::new(),
        },
        "form.link_address" => text.replace("customer default", "Standard des Newsletters"),
        "mailserver.test" if text == "fehlgeschlagen" => "nicht zugestellt".into(),
        "reader_message.save" => {
            crate::reader_messages::by_key(&text).map_or_else(String::new, |m| m.label.to_string())
        }
        a if a.starts_with("signup_mail.") => {
            // Details are "<newsletter key>-<kind>[: an|aus]", e.g. "newsletter-3-page_confirmed".
            // "installation-<kind>" for the texts of the whole installation. No kind contains a "-".
            let (key, state) = text.split_once(": ").unwrap_or((text.as_str(), ""));
            let kind = key
                .rsplit('-')
                .next()
                .and_then(crate::signup_mails::Kind::parse);
            let mail = match kind {
                Some(k) if k.is_page() => format!("Seite „{}“", k.label()),
                Some(k) => k.label().to_string(),
                None => "Mail an Leser".to_string(),
            };
            match state {
                "an" => format!("{mail} eingeschaltet"),
                "aus" => format!("{mail} ausgeschaltet"),
                _ => mail,
            }
        }
        _ => text,
    }
}

fn conditions(q: &mut QueryBuilder<MySql>, mandant: u64, f: &Filter) {
    q.push(" WHERE a.mandant_id = ").push_bind(mandant);
    match f.person {
        Some(0) => {
            q.push(" AND a.user_id IS NULL");
        }
        Some(id) => {
            q.push(" AND a.user_id = ").push_bind(id);
        }
        None => {}
    }
    if let Some(area) = f.area {
        q.push(" AND a.action IN (");
        let mut list = q.separated(", ");
        for (key, ..) in ACTIONS.iter().filter(|(_, a, _)| *a == area) {
            list.push_bind(*key);
        }
        q.push(")");
    }
    if let Some(action) = &f.action {
        q.push(" AND a.action = ").push_bind(action.clone());
    }
    if let Some((object_type, id)) = &f.object {
        q.push(" AND a.object_type = ")
            .push_bind(object_type.clone())
            .push(" AND a.object_id = ")
            .push_bind(*id);
    }
    if let Some(at) = f.from.and_then(midnight_utc) {
        q.push(" AND a.at >= ").push_bind(at);
    }
    if let Some(at) = f.to.and_then(|d| d.succ_opt()).and_then(midnight_utc) {
        q.push(" AND a.at < ").push_bind(at);
    }
}

/// One page of the log of the customer, newest first. `may` answers whether the viewer has a right, for links.
pub async fn list(st: &Store, f: &Filter, may: impl Fn(&str) -> bool) -> Result<Page, StoreError> {
    // nl-frei: audit log: customer right `benutzer.verwalten`, of campaigns only the subject
    let mut count = QueryBuilder::<MySql>::new("SELECT COUNT(*) FROM audit_log a");
    conditions(&mut count, st.mandant(), f);
    let total: i64 = count.build_query_scalar().fetch_one(st.pool()).await?;

    let limit = f.limit.unwrap_or(PAGE).clamp(1, MAX_PAGE);
    let mut q = QueryBuilder::<MySql>::new(
        "SELECT a.id, a.at, a.user_id, COALESCE(NULLIF(u.name, ''), u.email), a.actor, a.action, a.object_type, \
         a.object_id, a.details, ",
    );
    // nl-frei: audit log: customer right `benutzer.verwalten`, of campaigns only subject and draft state
    q.push(LABEL).push(
        ", (SELECT status = 'draft' FROM campaigns WHERE a.object_type = 'campaign' AND id = a.object_id), \
         EXISTS (SELECT 1 FROM newsletter_members k WHERE k.user_id = a.object_id AND k.newsletter_id = a.mandant_id) \
         FROM audit_log a LEFT JOIN users u ON u.id = a.user_id",
    );
    conditions(&mut q, st.mandant(), f);
    if let Some(before) = f.before {
        q.push(" AND a.id < ").push_bind(before);
    }
    q.push(" ORDER BY a.id DESC LIMIT ").push_bind(limit + 1);
    let mut rows = q.build().fetch_all(st.pool()).await?;
    let more = rows.len() > limit as usize;
    rows.truncate(limit as usize);

    let entries = rows
        .iter()
        .map(|r| {
            let user_id: Option<u64> = r.get(2);
            let actor: String = r.get(4);
            let action: String = r.get(5);
            let object_type: String = r.get(6);
            let object_id: Option<u64> = r.get(7);
            let details: String = r.get(8);
            let label: Option<String> = r.get(9);
            let draft = r.get::<Option<i64>, _>(10) == Some(1);
            let member = r.get::<i64, _>(11) == 1;
            let (name, via_assistant) = who(r.get(3), &actor);
            let object_kind = if draft && object_type == "campaign" {
                "Entwurf"
            } else {
                object_kind(&object_type)
            };
            // What was assigned stands in the details; the object now belongs to the other customer.
            let object = object_id
                .filter(|_| !object_kind.is_empty() && object_kind != "Passkey")
                .filter(|_| !action.starts_with("assigned_"))
                .map(|id| {
                    let kind = kind(&object_type);
                    let link = label
                        .as_ref()
                        .filter(|_| kind != "user" || member)
                        .and_then(|_| target(kind, id, draft))
                        .filter(|(_, right)| may(right))
                        .map(|(path, _)| path);
                    Object {
                        kind: object_type.clone(),
                        id,
                        deleted: label.is_none(),
                        label: label.map(|l| {
                            if kind == "contact" {
                                "Empfänger ansehen".into()
                            } else {
                                l
                            }
                        }),
                        link,
                    }
                });
            let (text, details) = words(&action, &object_type, &details);
            Entry {
                id: r.get(0),
                at: r.get::<NaiveDateTime, _>(1).and_utc(),
                who: if via_assistant && user_id.is_some() {
                    format!("{name} über den Assistenten")
                } else {
                    name.clone()
                },
                name,
                via_assistant: via_assistant && user_id.is_some(),
                user_id,
                text,
                area: lookup(&action).map_or("", |(a, _)| a.label()),
                object_kind,
                object,
                details,
                action,
            }
        })
        .collect();
    Ok(Page {
        entries,
        more,
        total,
    })
}

/// How long entries are kept (card 2B753129): two years.
pub const RETENTION_DAYS: i64 = 730;

/// Deletes the entries older than the retention of every customer; the run is system wide, so it names no customer.
pub async fn purge(pool: &sqlx::MySqlPool, now: DateTime<Utc>) -> Result<u64, StoreError> {
    let before = (now - chrono::Duration::days(RETENTION_DAYS)).naive_utc();
    let mut deleted = 0;
    loop {
        // nl-frei: system run: audit log of all customers, older than the retention
        let n = sqlx::query("DELETE FROM audit_log WHERE at < ? LIMIT 5000")
            .bind(before)
            .execute(pool)
            .await?
            .rows_affected();
        deleted += n;
        if n < 5000 {
            return Ok(deleted);
        }
    }
}

/// Most rows a CSV holds; the page asks for a narrower filter beyond it.
pub const MAX_EXPORT: usize = 50_000;

/// Every entry of the filter, newest first, for the CSV. `limit` and `before` of the filter are ignored.
pub async fn all(
    st: &Store,
    f: &Filter,
    may: impl Fn(&str) -> bool,
) -> Result<Vec<Entry>, StoreError> {
    let mut f = f.clone();
    f.limit = Some(MAX_PAGE);
    f.before = None;
    let mut out = Vec::new();
    loop {
        let page = list(st, &f, &may).await?;
        f.before = page.entries.last().map(|e| e.id);
        out.extend(page.entries);
        if !page.more || out.len() >= MAX_EXPORT {
            return Ok(out);
        }
    }
}

/// Who acted, also without a signed-in person; the flag says it went through the assistant.
pub fn who(name: Option<String>, actor: &str) -> (String, bool) {
    let assistant = actor == "mcp";
    let name = name.unwrap_or_else(|| {
        match actor {
            "cli" => "Server (Befehlszeile)",
            "mcp" => "Assistent",
            // A failed attempt: nobody is signed in, the row belongs to the person whose account it was.
            "visitor" => "Nicht angemeldet",
            _ => "System",
        }
        .into()
    });
    (name, assistant)
}

#[derive(Debug, Clone, Serialize)]
pub struct Person {
    /// `0`: entries without a signed-in person.
    pub id: u64,
    pub name: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct Choice {
    pub key: &'static str,
    pub label: &'static str,
}

/// What can be filtered for: only what occurs in the log of this customer.
#[derive(Debug, Clone, Serialize)]
pub struct Choices {
    pub people: Vec<Person>,
    pub areas: Vec<Choice>,
    pub actions: Vec<Choice>,
}

pub async fn choices(st: &Store) -> Result<Choices, StoreError> {
    let rows: Vec<(Option<u64>, Option<String>)> = sqlx::query_as(
        "SELECT DISTINCT a.user_id, COALESCE(NULLIF(u.name, ''), u.email) FROM audit_log a \
         LEFT JOIN users u ON u.id = a.user_id WHERE a.mandant_id = ? ORDER BY a.user_id IS NULL, 2",
    )
    .bind(st.mandant())
    .fetch_all(st.pool())
    .await?;
    let written: Vec<String> =
        sqlx::query_scalar("SELECT DISTINCT action FROM audit_log WHERE mandant_id = ?")
            .bind(st.mandant())
            .fetch_all(st.pool())
            .await?;
    let used: Vec<_> = ACTIONS
        .iter()
        .filter(|(key, ..)| written.iter().any(|w| w == key))
        .collect();
    Ok(Choices {
        people: rows
            .into_iter()
            .map(|(id, name)| Person {
                id: id.unwrap_or(0),
                name: name.unwrap_or_else(|| "Server und System".into()),
            })
            .collect(),
        areas: Area::ALL
            .into_iter()
            .filter(|area| used.iter().any(|(_, a, _)| a == area))
            .map(|a| Choice {
                key: a.key(),
                label: a.label(),
            })
            .collect(),
        actions: used
            .iter()
            .map(|&&(key, _, label)| Choice { key, label })
            .collect(),
    })
}

/// Who the assistant means by a name or sign-in address: only people who occur in this customer's log.
pub async fn person_named(st: &Store, named: &str) -> Result<Option<u64>, StoreError> {
    let ids: Vec<u64> = sqlx::query_scalar(
        "SELECT DISTINCT u.id FROM audit_log a JOIN users u ON u.id = a.user_id \
         WHERE a.mandant_id = ? AND (LOWER(u.name) = LOWER(?) OR LOWER(u.email) = LOWER(?))",
    )
    .bind(st.mandant())
    .bind(named)
    .bind(named)
    .fetch_all(st.pool())
    .await?;
    Ok(ids.first().copied().filter(|_| ids.len() == 1))
}

/// The name of one filtered object, for example "Versand „Herbstfest“".
pub async fn object_label(st: &Store, object_type: &str, id: u64) -> Result<String, StoreError> {
    // nl-frei: audit log: customer right `benutzer.verwalten`, of campaigns only subject and draft state
    let q = format!(
        "SELECT {LABEL}, (SELECT status = 'draft' FROM campaigns \
           WHERE a.object_type = 'campaign' AND id = a.object_id AND mandant_id = a.mandant_id) \
         FROM (SELECT ? AS object_type, ? AS object_id, ? AS mandant_id) a"
    );
    let (name, draft): (Option<String>, Option<i64>) = sqlx::query_as(sqlx::AssertSqlSafe(q))
        .bind(kind(object_type))
        .bind(id)
        .bind(st.mandant())
        .fetch_one(st.pool())
        .await?;
    let what = if draft == Some(1) {
        "Entwurf"
    } else {
        object_kind(object_type)
    };
    Ok(match name {
        Some(n) if !n.is_empty() => format!("{what} „{n}“"),
        _ => format!("{what} Nr. {id}"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sources(dir: &std::path::Path, all: &mut String) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                sources(&path, all);
            } else if path.extension().is_some_and(|e| e == "rs") && !path.ends_with("audit.rs") {
                all.push_str(&std::fs::read_to_string(&path).unwrap());
            }
        }
    }

    #[test]
    fn every_action_written_in_the_sources_is_in_the_catalog() {
        let mut all = String::new();
        sources(
            &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
            &mut all,
        );
        let prefixes: Vec<&str> = ACTIONS
            .iter()
            .filter_map(|(key, ..)| key.split_once('.').map(|(p, _)| p))
            .collect();
        let missing: Vec<&str> = all
            .split('"')
            .filter(|s| {
                s.split_once('.').is_some_and(|(p, rest)| {
                    prefixes.contains(&p)
                        && !rest.is_empty()
                        && rest.chars().all(|c| c.is_ascii_lowercase() || c == '_')
                })
            })
            .filter(|s| !crate::benutzer::RECHTE.iter().any(|(r, _)| r == s))
            .filter(|s| !known(s) && *s != "newsletter.php")
            .collect();
        assert!(missing.is_empty(), "missing in the catalog: {missing:?}");
    }

    #[test]
    fn signup_mail_details_name_the_mail_not_its_key() {
        assert!(
            known("signup_mail.save")
                && known("signup_mail.restore")
                && known("signup_mail.publish")
                && known("signup_mail.enabled")
        );
        assert_eq!(
            readable("signup_mail.save", "newsletter", "newsletter-3-confirm"),
            "Bestätigungs-Mail"
        );
        assert_eq!(
            readable(
                "signup_mail.enabled",
                "newsletter",
                "newsletter-3-welcome: aus"
            ),
            "Willkommens-Mail ausgeschaltet"
        );
        // The system mail and the pages of "Mails an Leser" (card 336C5489) are named, not taken for the confirmation mail.
        assert_eq!(
            readable(
                "signup_mail.publish",
                "newsletter",
                "newsletter-3-page_confirmed"
            ),
            "Seite „Anmeldung bestätigt“"
        );
        assert_eq!(
            readable(
                "signup_mail.save",
                "newsletter",
                "newsletter-12-unsubscribe_link"
            ),
            "Neuer Abmelde-Link"
        );
        // Texts of the whole installation and messages of the forms are named too.
        assert_eq!(
            readable(
                "signup_mail.publish",
                "newsletter",
                "installation-signin_reset"
            ),
            crate::signup_mails::Kind::parse("signin_reset")
                .unwrap()
                .label()
        );
        assert_eq!(
            readable("reader_message.save", "newsletter", "invalid_email"),
            crate::reader_messages::by_key("invalid_email")
                .unwrap()
                .label
        );
    }

    #[test]
    fn details_name_no_recipient_address_and_no_internal_keys() {
        assert_eq!(
            readable(
                "kontakt.tag_ohne_bestaetigung",
                "contact",
                "ohne Bestätigung zugeordnet: Tag „Kurs“, ok@example.test"
            ),
            "Tag „Kurs“"
        );
        assert_eq!(
            readable(
                "contact_group.members",
                "contact_group",
                "3 Adressen, aufgenommen: false"
            ),
            "3 Adressen herausgenommen"
        );
        assert_eq!(
            readable("adresse_in_mails", "mandant", "system "),
            "Adresse des Newsletter-Systems"
        );
        assert_eq!(
            readable("adresse_in_mails", "mandant", "subdomain news.example.test"),
            "news.example.test"
        );
    }

    #[test]
    fn day_filter_uses_german_midnight() {
        let q = Query {
            from: Some("2026-12-20".into()),
            to: Some("2026-12-19".into()),
            ..Default::default()
        };
        assert!(q.filter().is_err());
        let day = NaiveDate::from_ymd_opt(2026, 7, 1).unwrap();
        assert_eq!(
            midnight_utc(day).unwrap().to_string(),
            "2026-06-30 22:00:00"
        );
    }
}
