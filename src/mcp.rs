//! Operation by the assistant: an MCP server (Model Context Protocol).
//!
//! In production the assistant reaches it publicly under `/mcp` (Streamable HTTP, protected with OAuth, see
//! `crate::oauth`). `newsletter mcp` speaks the same tools over stdio (JSON-RPC 2.0, one message per line) and is only
//! meant for local tests now: whoever may start the program with the database credentials has access there. Protection
//! against unwanted sending:
//! - Test mails only to registered check addresses (`NEWSLETTER_MCP_TEST_ADDRESSES`).
//! - Approval only with the random code that is only in the last test mail (the assistant does not get it), and only if
//!   the content has not changed since; a second approval is an error, so is an empty list. After five wrong codes the
//!   code no longer counts; only a new test mail brings a new one.
//! - Photos only as an https link in the HTML (no embedded images). Photos from the chat are taken by `media_upload`
//!   (alias `foto_uebernehmen`) only from registered sources (setting „Erlaubte Quellen“, see `crate::media`).
//! - Import only from a registered folder (`NEWSLETTER_MCP_IMPORT_DIR`) and only after a dry run: it is only stored
//!   with the code of exactly this dry run.

use crate::benutzer::{StatisticsLevel, statistics_level};
use crate::customer::Customer;
use crate::german_time::german_time;
use crate::import::{self, Art, Optionen};
use crate::link_address::{AddressError, Checker};
use crate::list_filter::List;
use crate::mailer::Mailer;
use crate::mailserver::MANDANT;
use crate::permissions::{Access, Scope};
use crate::store::Store;
use crate::versand;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Protocol versions this server understands; the first is the preferred one.
const VERSIONEN: [&str; 3] = ["2025-06-18", "2025-03-26", "2024-11-05"];

const ANLEITUNG: &str = "Newsletter verschicken: \
1. entwurf_speichern (Betreff, Text, optional HTML oder Bausteine; draft_read liest einen Entwurf); einzelne \
Textstellen in einem vorhandenen Entwurf ändert draft_text_replace, ohne das übrige HTML anzufassen. Fotos stehen im HTML als <img src=\"https://…\">. \
Schickt die Person ein Foto im Chat, gib media_upload den Download-Link dieses Anhangs und als alt_text einen \
Satz, was zu sehen ist; das zurückgegebene html setzt du an die passende Stelle des HTML-Teils. Schon \
hochgeladene Bilder zeigt media_list (html je Bild über media_get); media_replace, media_delete und die übrigen \
media_-Werkzeuge pflegen sie, mit confirm nur nach Rückfrage. \
Lässt sich das Foto nicht übernehmen, sag der Person den Grund aus der Antwort; sonst geht auch ein Link auf ein \
öffentlich erreichbares Bild (z. B. aus der Mediathek der Website), oder du lässt das Foto weg und sagst es ihr. \
Soll er nur an die Personen eines Tags gehen (z. B. alle, die sich für die Shop-Eröffnung eingetragen haben), \
gib bei entwurf_speichern tags an (Namen zeigt tags), bei mehreren dazu tag_match: \"any\" (oder: mindestens \
 einer) oder \"all\" (und: alle). Für „A und (B oder C), aber nicht D“ nimm statt dessen tags_all [A], tags_any [B, C] \
und tags_none [D]. Ein Tag ist ein Empfängerfilter: Die Mail bekommt, wer den Newsletter abonniert hat \
und den Tag trägt (gleich ob importiert, von Hand gesetzt oder selbst eingetragen); ohne Abo bekommt sie niemand. \
Die Antwort nennt die Zahl und wie viele den Tag haben, ohne die Mail zu bekommen. \
2. test_mail_senden; ohne Adresse geht sie an die eingetragene Prüfadresse, frag die Person nicht danach. Die Antwort nennt die Zahl der Empfänger; sag sie der \
Person. Nennt die Antwort eine Spam-Einschätzung mit Hinweisen, gib sie in einfachen Worten weiter; sie sperrt \
nichts. Oben in der Test-Mail steht ein Code, den nur die Person sieht. \
3. freigeben erst, wenn die Person die Test-Mail gesehen hat, ausdrücklich den Versand an alle genannten Empfänger verlangt \
und dir den Code aus der Test-Mail nennt. Jede Änderung braucht eine neue Test-Mail und damit \
einen neuen Code. \
Nennt die Person eine Wunschzeit, gib sie bei freigeben als send_at an (deutsche Zeit); send_reschedule ändert sie, \
send_cancel bricht die Planung ab. \
4. Der Versand läuft in Portionen im Hintergrund, je nach Zahl der Empfänger Minuten bis Stunden; nenn \
keine Dauer, den Stand zeigt bericht; anhalten und fortsetzen steuern ihn. Bereits verschickte \
Mails lassen sich nicht zurückholen. \
Gibt es mehrere Newsletter, gib bei jedem Werkzeug newsletter an (die Namen zeigt newsletters); frag die Person, \
für welchen Newsletter es gehen soll, und rate nie. Die Person sieht und ändert nur die Newsletter, für die sie \
eine Rolle hat. \
5. bericht zeigt, wie viele Mails raus sind und welche Adressen nicht erreichbar waren. Ob nach dem \
Versand eine Rückmeldung per Mail kommt, sagt die Antwort von freigeben. Ohne Nummer hilft campaign_list. \
Nicht erreichbare Adressen nennst du mit Grund; steht im bericht ein Hinweis „Was tun?“, gib ihn weiter. Will die Person eine Adresse eintragen, nimm contact_add; hat sich die Adresse eines Empfängers geändert, \
contact_change_address. Beides nur auf ausdrücklichen Wunsch und nur mit Adressen, die die Person selbst nennt. Immer \
geht eine Bestätigungs-Mail raus: angemeldet bzw. umgestellt ist erst nach dem Klick auf den Link; sag der Person das. \
Ohne Bestätigung trägst du niemanden ein. Sonst kommen Leser über die Anmeldung auf der Website dazu (außer der \
einmaligen Übernahme aus Mailchimp über import_mailchimp). Schlag keinen anderen Weg vor und nenn keine Quellen \
oder Listen, die du nicht aus den Werkzeugen kennst. \
Tags sind Merkmale an Adressen (z. B. wer sich für etwas vorgemerkt hat): tags zeigt sie, \
interessenten die Personen dazu, tag_setzen, tag_speichern und tag_loeschen ändern sie nur auf ausdrücklichen \
Wunsch; einen Tag zu setzen meldet niemanden für den Newsletter an. Ein Formular mit Tag meldet zum Newsletter an \
und setzt dann den Tag. \
contact_resubscribe meldet Adressen wieder an, die sich abgemeldet haben, nur wenn sie selbst darum gebeten haben (vorher nachfragen): standardmäßig mit \
Bestätigungs-Mail (erst der Klick meldet an); ohne Bestätigung nur, wenn die Einwilligung der Person vorliegt. \
contact_delete löscht Empfänger endgültig samt Verlauf und Einwilligungsnachweis, nur auf ausdrücklichen Wunsch: \
erst ohne confirm aufrufen, der Person die Adressen nennen und fragen, ob sie gesperrt werden sollen. Wer nur keine \
Mails mehr bekommen soll, wird besser abgemeldet (Verwaltung oder Abmelde-Link): dann bleibt der Nachweis. \
Import aus Mailchimp: erst import_mailchimp ohne ausfuehren_code (Probelauf), Ergebnis der Person \
zeigen, nach ihrer Zustimmung mit dem ausfuehren_code des Probelaufs wiederholen.";

/// The MCP server with everything the tools need.
pub struct Server {
    pub store: Store,
    pub mailer: Arc<dyn Mailer>,
    pub settings: versand::Settings,
    /// Allowed recipients of test mails of the newsletter (lower case); the server per newsletter (`fuer`) sets them.
    pub pruefadressen: Vec<String>,
    /// Recipients of the feedback after a send (the newsletter's); `fuer` sets them.
    pub rueckmeldung: Vec<String>,
    /// Folder that may be imported from.
    pub import_dir: Option<PathBuf>,
    /// Photo sources of the installation (administration, without restart; empty = off).
    pub installation: Arc<crate::installation::Installation>,
    /// Encryption key of the installation; proves the answer when checking a customer address.
    pub key: crate::encryption::EncryptionKey,
}

impl Server {
    /// A server without own addresses and folder, for tests of the HTTP ways.
    #[cfg(any(test, feature = "testhilfen"))]
    pub fn fuer_test(
        store: Store,
        mailer: Arc<dyn Mailer>,
        settings: versand::Settings,
        installation: Arc<crate::installation::Installation>,
    ) -> Arc<Server> {
        Arc::new(Server {
            store,
            mailer,
            settings,
            pruefadressen: Vec::new(),
            rueckmeldung: Vec::new(),
            import_dir: None,
            installation,
            key: crate::encryption::test_key(),
        })
    }
}

/// Tool names of the previous version, accepted for one more version.
fn current_tool(name: &str) -> &str {
    match name {
        "kunden" => "newsletters",
        "newsletter_liste" => "campaign_list",
        "customer_rename" => "newsletter_rename",
        "customer_settings" => "newsletter_settings",
        "customer_settings_save" => "newsletter_settings_save",
        "customer_link_check" => "newsletter_link_check",
        "person_customers" => "person_newsletters",
        "customer_assign" => "assign_to_newsletter",
        "customer_create" => "newsletter_create",
        "customer_archive" => "newsletter_archive",
        "customer_restore" => "newsletter_restore",
        "customer_consent_proofs" => "newsletter_consent_proofs",
        "customer_delete" => "newsletter_delete",
        n => n,
    }
}

/// Parameter names of the previous version, accepted for one more version: `customer` of the tools that name a
/// second newsletter.
fn current_args(tool: &str, args: &Value) -> Value {
    fn rename(v: &mut Value, old: &str, new: &str) {
        if v.get(new).is_none_or(Value::is_null)
            && let Some(x) = v.get(old).cloned()
        {
            v[new] = x;
        }
    }
    let mut args = args.clone();
    match tool {
        "person_newsletters"
        | "newsletter_rename"
        | "newsletter_address_set"
        | "person_create"
        | "newsletter_archive"
        | "newsletter_restore"
        | "newsletter_consent_proofs"
        | "newsletter_delete" => rename(&mut args, "customer", "newsletter"),
        "assign_to_newsletter" => {
            // `target_newsletter` used to name the list inside the target.
            if args.get("target_customer").is_some() {
                rename(&mut args, "target_newsletter", "target_list");
            }
            rename(&mut args, "source_customer", "source_newsletter");
            rename(&mut args, "target_customer", "target_newsletter");
        }
        _ => {}
    }
    args
}

/// OAuth scope a tool needs at the HTTP endpoint (`None` = unknown tool).
pub fn scope(werkzeug: &str) -> Option<&'static str> {
    match current_tool(werkzeug) {
        "bericht"
        | "check_draft"
        | "draft_versions"
        | "campaign_list"
        | "newsletters"
        | "newsletter_groups"
        | "tags"
        | "groups"
        | "contacts"
        | "saved_views_list"
        | "overview"
        | "contact"
        | "people"
        | "person"
        | "newsletter_settings"
        | "deletion_periods"
        | "admin_appearance"
        | "signup_protection"
        | "signup_protection_rejections"
        | "roles"
        | "interessenten"
        | "optin_ways"
        | "form_template"
        | "newsletter_link_check"
        | "mail_servers"
        | "mail_server_check"
        | "senders"
        | "domains"
        | "media_list"
        | "media_get"
        | "audit_log"
        | "signup_mails"
        | "reader_messages"
        | "signup_mail_read"
        | "draft_read"
        | "template_list" => Some("assistent.lesen"),
        // Calls a paid outside API and uses up the daily limit: only with the right to send.
        "ai_assist"
        | "entwurf_speichern"
        | "overview_layout"
        | "draft_text_replace"
        | "test_mail_senden"
        | "freigeben"
        | "send_reschedule"
        | "send_cancel"
        | "anhalten"
        | "fortsetzen"
        | "send_unreached"
        | "import_mailchimp"
        | "foto_uebernehmen"
        | "media_upload"
        | "media_update"
        | "media_replace"
        | "media_restore_previous"
        | "media_delete"
        | "newsletter_aendern"
        | "tag_setzen"
        | "contact_note_save"
        | "tag_speichern"
        | "tag_loeschen"
        | "group_save"
        | "group_members"
        | "group_delete"
        | "optin_way_save"
        | "optin_way_delete"
        | "optin_way_test"
        | "optin_way_publish"
        | "optin_way_link_address"
        | "form_template_save"
        | "form_template_discard"
        | "form_template_publish"
        | "form_template_restore"
        | "form_template_use_newsletter"
        | "form_template_look"
        | "form_template_preview_link"
        | "person_newsletters"
        | "person_edit"
        | "person_access"
        | "person_create"
        | "assign_to_newsletter"
        | "newsletter_rename"
        | "newsletter_address_set"
        | "newsletter_create"
        | "newsletter_archive"
        | "newsletter_restore"
        | "newsletter_consent_proofs"
        | "newsletter_delete"
        | "newsletter_group_save"
        | "newsletter_group_assign"
        | "newsletter_group_delete"
        | "newsletter_settings_save"
        | "link_address_set"
        | "admin_appearance_save"
        | "signup_protection_save"
        | "status_line_save"
        | "role_save"
        | "role_delete"
        | "saved_view_create"
        | "saved_view_update"
        | "saved_view_delete"
        | "draft_copy"
        | "draft_version_restore"
        | "draft_convert_blocks"
        | "draft_delete"
        | "template_save"
        | "template_rename"
        | "template_delete"
        | "draft_create_from_template"
        | "contact_delete"
        | "deletion_periods_save"
        | "contact_resubscribe"
        | "contact_add"
        | "contact_change_address"
        | "mail_server_test"
        | "mail_server_save"
        | "mail_server_delete"
        | "domain_check"
        | "domain_add"
        | "domain_remove"
        | "sender_dns"
        | "sender_test"
        | "sender_signature_check"
        | "sender_assign"
        | "sender_save"
        | "sender_default"
        | "sender_delete"
        | "signup_mail_save"
        | "signup_mail_test"
        | "signup_mail_publish"
        | "signup_mail_reset"
        | "signup_mail_restore"
        | "signup_mail_welcome"
        | "reader_message_save" => Some("assistent.versenden"),
        _ => None,
    }
}

/// The right the same action needs in the administration. The chat right alone is never enough: every tool needs
/// both (`newsletter_aendern` decides by field in `aendern`, `kunden` only lists the choices;
/// `assign_to_newsletter` is for who manages all customers, who has every right).
fn admin_right(tool: &str) -> Option<&'static str> {
    match tool {
        "bericht" | "campaign_list" | "check_draft" | "media_list" | "media_get" | "draft_read"
        | "draft_versions" | "template_list" => Some("versand.lesen"),
        "contacts" | "contact" | "overview" | "overview_layout" | "tags" | "groups"
        | "interessenten" | "optin_ways" | "form_template" | "saved_views_list"
        | "saved_view_create" | "saved_view_update" | "saved_view_delete" => Some("kontakte.lesen"),
        "newsletter_link_check"
        | "newsletter_settings"
        | "signup_protection"
        | "signup_protection_rejections" => Some("einstellungen.lesen"),
        "entwurf_speichern"
        | "draft_text_replace"
        | "test_mail_senden"
        | "foto_uebernehmen"
        | "media_upload"
        | "media_update"
        | "media_replace"
        | "media_restore_previous"
        | "media_delete"
        | "draft_copy"
        | "draft_version_restore"
        | "draft_convert_blocks"
        | "draft_delete"
        | "template_save"
        | "template_rename"
        | "template_delete"
        | "draft_create_from_template"
        | "ai_assist" => Some("versand.bearbeiten"),
        "roles" | "role_save" | "role_delete" => Some("gruppen.verwalten"),
        "audit_log" | "people" | "person" | "person_edit" | "person_create" | "person_access"
        | "person_newsletters" => Some("benutzer.verwalten"),
        "newsletter_settings_save"
        | "link_address_set"
        | "signup_protection_save"
        | "status_line_save" => Some("kunde.verwalten"),
        "freigeben" | "send_reschedule" | "send_cancel" | "anhalten" | "fortsetzen"
        | "send_unreached" => Some("versand.freigeben"),
        "import_mailchimp" => Some("import.ausfuehren"),
        "tag_setzen"
        | "contact_resubscribe"
        | "contact_note_save"
        | "group_save"
        | "group_members"
        | "group_delete"
        | "contact_change_address" => Some("kontakte.aendern"),
        "contact_add" => Some("kontakte.anlegen"),
        // Not a tool of its own: `tag_setzen` when it only unsubscribes, see `right_name`.
        "contact_unsubscribe" => Some("kontakte.abmelden"),
        "contact_delete" | "deletion_periods" | "deletion_periods_save" => {
            Some("kontakte.loeschen")
        }
        "tag_speichern" | "tag_loeschen" | "optin_way_save" | "optin_way_delete"
        | "optin_way_test" | "optin_way_publish" => Some("newsletter.verwalten"),
        t if t.starts_with("signup_mail") || t.starts_with("reader_message") => {
            Some("newsletter.verwalten")
        }
        // It shows what whoever may look sees anyway, and changes nothing for visitors.
        "form_template_preview_link" => Some("kontakte.lesen"),
        t if t.starts_with("form_template_") => Some(crate::benutzer::EDIT_FORM_HTML),
        "optin_way_link_address" => Some("kunde.verwalten"),
        "mail_servers"
        | "mail_server_check"
        | "mail_server_test"
        | "senders"
        | "sender_dns"
        | "sender_test"
        | "sender_signature_check"
        | "sender_assign"
        | "domains"
        | "domain_check"
        | "domain_add"
        | "domain_remove" => Some("mailserver.verwalten"),
        _ => None,
    }
}

/// The newsletters for which the person may use the tool: chat right and administration right together.
fn tool_scope(z: &Access, tool: &str) -> Scope {
    let (tool, list_right) = view_tool(tool);
    scope_with(z, tool, list_right.or(admin_right(tool)))
}

fn scope_with(z: &Access, tool: &str, admin: Option<&str>) -> Scope {
    let chat = z.scope(scope(tool).unwrap_or("assistent.lesen"));
    match admin {
        Some(right) => chat.intersect(&z.scope(right)),
        None => chat,
    }
}

/// A saved view of another list than the recipients needs the right of that list, not the one of the tool.
fn view_tool(tool: &str) -> (&str, Option<&'static str>) {
    match tool.split_once(':') {
        Some((tool, list)) => (tool, Some(crate::saved_views::right_of(list))),
        None => (tool, None),
    }
}

fn may_use(z: &Access, tool: &str) -> bool {
    let (tool, list_right) = view_tool(tool);
    let admin = list_right.or(admin_right(tool));
    z.has(scope(tool).unwrap_or("assistent.lesen"))
        && admin.is_none_or(|r| z.has(r))
        && scope_with(z, tool, admin) != Scope::Only(Default::default())
}

/// The name whose right a call needs; differs from the tool only for unsubscribing through `tag_setzen`.
fn right_name<'a>(tool: &'a str, args: &Value) -> &'a str {
    if tool == "tag_setzen" && tags::unsubscribes(args) {
        "contact_unsubscribe"
    } else {
        tool
    }
}

/// Reads a list of addresses (comma separated), lower-cased.
pub fn adressliste(liste: &str) -> Vec<String> {
    liste
        .split(',')
        .map(|a| a.trim().to_lowercase())
        .filter(|a| !a.is_empty())
        .collect()
}

mod admin_branding;
mod ai_assist;
mod assign;
mod audit;
mod contacts;
mod convert;
mod customers;
mod deletion_periods;
mod domains;
mod form_templates;
mod groups;
mod list_filter;
mod mail_servers;
mod media;
mod newsletter_groups;
mod overview;
mod overview_layout;
mod people;
mod saved_views;
mod senders;
mod signup_mails;
mod signup_protection;
mod tags;
mod templates;

/// Way of the address in mails as the assistant names it.
fn link_mode(m: &Customer) -> &str {
    if m.link_mode.is_empty() {
        crate::link_address::MODE_SYSTEM
    } else {
        &m.link_mode
    }
}

type Ergebnis = Result<(String, Value), String>;

/// Shown before the assistant switches the confirmation mail off.
const MAIL_OFF_WARNING: &str = "Bestätigungs-Mail abschalten: Anmeldungen gelten sofort. \
     Schalten Sie für die Anmeldeseite unter „Schutz vor Bots“ die Sicherheitsprüfung ein. \
     Ohne bestandene Prüfung werden Anmeldungen abgewiesen.";

impl Server {
    /// Reads JSON-RPC lines from `ein` and writes the answers to `aus` until `ein` ends.
    pub async fn run<R, W>(&self, ein: R, mut aus: W) -> std::io::Result<()>
    where
        R: tokio::io::AsyncBufRead + Unpin,
        W: tokio::io::AsyncWrite + Unpin,
    {
        use tokio::io::{AsyncBufReadExt, AsyncWriteExt};
        let mut zeilen = ein.lines();
        while let Some(z) = zeilen.next_line().await? {
            if z.trim().is_empty() {
                continue;
            }
            if let Some(antwort) = self.handle(&z).await {
                aus.write_all(antwort.to_string().as_bytes()).await?;
                aus.write_all(b"\n").await?;
                aus.flush().await?;
            }
        }
        Ok(())
    }

    /// Handles a message over stdio (without a signed-in person).
    pub async fn handle(&self, zeile: &str) -> Option<Value> {
        self.handle_fuer(zeile, None).await
    }

    /// The newsletters `user` may use this tool for; without a person (stdio) all.
    async fn erlaubte(&self, user: Option<u64>, werkzeug: &str) -> Result<Vec<Customer>, String> {
        let db = |e: crate::store::StoreError| e.to_string();
        let alle = crate::customer::active(&self.store).await.map_err(db)?;
        let Some(user) = user else {
            return Ok(alle);
        };
        let mut erlaubt = Vec::new();
        for (id, _) in crate::benutzer::mandanten_von(&self.store, user)
            .await
            .map_err(db)?
        {
            let z = crate::permissions::access(&self.store.fuer(id), user)
                .await
                .map_err(db)?;
            if may_use(&z, werkzeug) {
                erlaubt.extend(alle.iter().find(|m| m.id == id).cloned());
            }
        }
        Ok(erlaubt)
    }

    /// The same server, limited to the chosen newsletter: its data, test addresses and feedback.
    async fn fuer_kunden(
        &self,
        user: Option<u64>,
        werkzeug: &str,
        wunsch: Option<&str>,
    ) -> Result<(Server, Access), String> {
        let erlaubt = self.erlaubte(user, werkzeug).await?;
        let namen = || {
            let n: Vec<&str> = erlaubt.iter().map(|m| m.name.as_str()).collect();
            n.join(", ")
        };
        let wunsch = wunsch
            .map(|w| w.trim().to_lowercase())
            .filter(|w| !w.is_empty());
        let m = match &wunsch {
            Some(w) => erlaubt
                .iter()
                .find(|m| m.name.to_lowercase() == *w || m.kennung.as_deref() == Some(w.as_str()))
                .ok_or_else(|| {
                    format!(
                        "Diesen Newsletter gibt es für dich nicht. Zur Wahl: {}.",
                        namen()
                    )
                })?,
            // Without a name: in the local test the first newsletter, otherwise only when there is nothing to choose.
            None => match (user, erlaubt.as_slice()) {
                (None, _) => erlaubt
                    .iter()
                    .find(|m| m.id == MANDANT)
                    .ok_or("kein Newsletter")?,
                (Some(_), [einer]) => einer,
                (Some(_), []) => return Err("Dafür fehlt dir das Recht.".into()),
                _ => {
                    return Err(format!(
                        "Für welchen Newsletter? Frag die Person und gib newsletter an. Zur Wahl: {}.",
                        namen()
                    ));
                }
            },
        };
        let store = self.store.fuer(m.id);
        // Without a person (stdio, local tests) everything counts; otherwise the person's rights at this newsletter.
        let zugriff = match user {
            None => Access::all(),
            Some(u) => crate::permissions::access(&store, u)
                .await
                .map_err(|e| e.to_string())?,
        };
        let server = Server {
            store,
            mailer: self.mailer.clone(),
            settings: self.settings.clone(),
            pruefadressen: m
                .test_addresses()
                .iter()
                .map(|a| a.to_lowercase())
                .collect(),
            rueckmeldung: m.feedback_addresses(),
            import_dir: self.import_dir.clone(),
            installation: self.installation.clone(),
            key: self.key.clone(),
        };
        Ok((server, zugriff))
    }

    /// The newsletter a tool works for: the named one (identifier, name or number), otherwise the standard one or the
    /// only allowed one. A newsletter outside the scope does not exist for the person.
    async fn newsletter_waehlen(&self, umfang: &Scope, a: &Value) -> Result<u64, String> {
        let db = |e: crate::store::StoreError| e.to_string();
        let erlaubt = crate::permissions::newsletters_in_scope(&self.store, umfang)
            .await
            .map_err(db)?;
        let zur_wahl = || {
            let n: Vec<String> = erlaubt
                .iter()
                .map(|(_, kennung, name)| format!("{name} ({kennung})"))
                .collect();
            n.join(", ")
        };
        let wunsch = match &a["newsletter"] {
            Value::Null => None,
            Value::String(t) if t.trim().is_empty() => None,
            v => Some(v.clone()),
        };
        let Some(w) = wunsch else {
            return crate::permissions::target_newsletter(&self.store, umfang, None)
                .await
                .map_err(db)?
                .ok_or_else(|| {
                    if erlaubt.is_empty() {
                        "Dafür fehlt dir das Recht.".to_string()
                    } else {
                        format!(
                            "Für welchen Newsletter? Frag die Person und gib newsletter an. Zur Wahl: {}.",
                            zur_wahl()
                        )
                    }
                });
        };
        let text = w.as_str().map(|t| t.trim().to_lowercase());
        erlaubt
            .iter()
            .find(|(id, kennung, name)| {
                w.as_u64() == Some(*id)
                    || text
                        .as_deref()
                        .is_some_and(|t| t == kennung.to_lowercase() || t == name.to_lowercase())
            })
            .map(|(id, _, _)| *id)
            .ok_or_else(|| {
                format!(
                    "Diesen Newsletter gibt es für dich nicht. Zur Wahl: {}.",
                    zur_wahl()
                )
            })
    }

    /// The send `id` belongs in the scope, otherwise it does not exist for the person. If the call additionally names
    /// `newsletter`, the send must belong to exactly this newsletter; a foreign newsletter is rejected.
    async fn versand_pruefen(&self, id: u64, a: &Value, umfang: &Scope) -> Result<(), String> {
        match crate::permissions::campaign_in_scope(&self.store, id, umfang).await {
            Ok(true) => {}
            Ok(false) => return Err(nicht_da(id)),
            Err(e) => return Err(e.to_string()),
        }
        let genannt = match &a["newsletter"] {
            Value::Null => false,
            Value::String(t) => !t.trim().is_empty(),
            _ => true,
        };
        if genannt {
            let wunsch = self.newsletter_waehlen(umfang, a).await?;
            // nl-frei: checked above against `Scope::campaigns_sql`, only the newsletter of the send is read
            let tatsaechlich: Option<u64> = sqlx::query_scalar(
                "SELECT newsletter_id FROM campaigns WHERE id = ? AND mandant_id = ?",
            )
            .bind(id)
            .bind(self.store.mandant())
            .fetch_one(self.store.pool())
            .await
            .map_err(|e| e.to_string())?;
            if tatsaechlich != Some(wunsch) {
                return Err(format!(
                    "Der Versand {id} gehört zu einem anderen Newsletter als dem genannten. Lass den Parameter weg oder nimm den passenden."
                ));
            }
        }
        Ok(())
    }

    async fn kunden(&self, user: Option<u64>) -> Ergebnis {
        let erlaubt = self.erlaubte(user, "newsletters").await?;
        let namen: Vec<String> = erlaubt.iter().map(|m| m.name.clone()).collect();
        // Per newsletter the lists inside that the person may see (assistent.lesen).
        let mut je_kunde = serde_json::Map::new();
        let mut text = format!(
            "Newsletter, für die du arbeiten kannst: {}.",
            namen.join(", ")
        );
        let mut mehrere = false;
        // The numbers of the newsletter page, for who manages all newsletters.
        if self.only_superadmin(user).await.is_ok() {
            for m in &erlaubt {
                let (subscribers, people) = crate::newsletter_groups::counts(&self.store, m.id)
                    .await
                    .map_err(|e| e.to_string())?;
                text.push_str(&format!(
                    " {}: {subscribers} angemeldet, Zugriff: {people} {}.",
                    m.name,
                    if people == 1 { "Person" } else { "Personen" }
                ));
            }
        }
        for m in &erlaubt {
            let st = self.store.fuer(m.id);
            let umfang = match user {
                None => Scope::All,
                Some(u) => crate::permissions::access(&st, u)
                    .await
                    .map_err(|e| e.to_string())?
                    .scope("assistent.lesen"),
            };
            let n = crate::permissions::newsletters_in_scope(&st, &umfang)
                .await
                .map_err(|e| e.to_string())?;
            if n.len() > 1 {
                mehrere = true;
                let l: Vec<String> = n.iter().map(|(_, k, nm)| format!("{nm} ({k})")).collect();
                text.push_str(&format!(" {}: mehrere Listen {}.", m.name, l.join(", ")));
            }
            je_kunde.insert(
                m.name.clone(),
                json!(
                    n.iter()
                        .map(|(_, k, nm)| json!({"kennung": k, "name": nm}))
                        .collect::<Vec<_>>()
                ),
            );
        }
        if mehrere {
            text.push_str(" Bei mehreren Listen nenne eine davon als newsletter.");
        }
        // Who manages all customers also learns which ones are deactivated (restore, delete).
        let mut archived = Vec::new();
        if self.only_superadmin(user).await.is_ok() {
            let all = crate::customer::list_all(&self.store)
                .await
                .map_err(|e| e.to_string())?;
            archived.extend(
                all.into_iter()
                    .filter(|m| m.archived_at.is_some())
                    .map(|m| m.name),
            );
        }
        if !archived.is_empty() {
            text.push_str(&format!(" Stillgelegt: {}.", archived.join(", ")));
        }
        let mut adressen = serde_json::Map::new();
        for m in &erlaubt {
            let url = m.base_url(&self.settings.public_url);
            text.push_str(&format!(" Adresse in E-Mails von {}: {url}.", m.name));
            adressen.insert(m.name.clone(), json!({"mode": link_mode(m), "url": url}));
        }
        Ok((
            text,
            json!({"newsletters": namen, "lists": je_kunde, "link_address": adressen, "archived": archived}),
        ))
    }

    /// Checks whether the address in mails of the customer works; `link_address_set` changes it.
    async fn newsletter_link_check(&self) -> Ergebnis {
        let m = self.store.customer().await.map_err(|e| e.to_string())?;
        let url = m.base_url(&self.settings.public_url);
        let mode = link_mode(&m);
        if mode == crate::link_address::MODE_SYSTEM {
            return Ok((
                format!(
                    "{} verschickt Links über die Adresse des Newsletter-Systems ({url}). Eine eigene Adresse \
                     richtet link_address_set ein (in der Verwaltung: „Domains & Website“).",
                    m.name
                ),
                json!({"mode": mode, "url": url, "ok": true}),
            ));
        }
        match self.link_checker().saved(&m).await {
            Ok(()) => Ok((
                format!("Die Adresse {url} von {} funktioniert.", m.name),
                json!({"mode": mode, "url": url, "ok": true}),
            )),
            Err(AddressError::Input { message, .. }) => Ok((
                format!(
                    "Die Adresse {url} von {} funktioniert gerade nicht: {message}",
                    m.name
                ),
                json!({"mode": mode, "url": url, "ok": false, "problem": message}),
            )),
            Err(AddressError::Store(e)) => Err(e.to_string()),
        }
    }

    /// The same address check as in the administration.
    fn link_checker(&self) -> Checker<'_> {
        Checker {
            store: &self.store,
            key: &self.key,
            target: self.installation.link_check_target(),
            public_url: &self.settings.public_url,
        }
    }

    async fn werkzeug(&self, user: Option<u64>, name: &str, args: &Value) -> Ergebnis {
        let name = current_tool(name);
        let args = &current_args(name, args);
        match name {
            "newsletters" => return self.kunden(user).await,
            // Who manages all customers reaches everyone and needs no newsletter. Everybody else goes on below: the
            // people of one newsletter, with the right to manage them there.
            "people" | "person" | "person_edit" | "person_access" | "person_create"
            | "person_newsletters"
                if self.only_superadmin(user).await.is_ok() =>
            {
                return self.person_tool(name, args, user).await;
            }
            "assign_to_newsletter" => return self.assign_to_newsletter(args, user).await,
            "newsletter_rename" => return self.newsletter_rename(args, user).await,
            "newsletter_address_set" => return self.newsletter_address_set(args, user).await,
            "newsletter_create" => return self.newsletter_create(args, user).await,
            "newsletter_archive" => return self.newsletter_archive(args, user).await,
            "newsletter_restore" => return self.newsletter_restore(args, user).await,
            "newsletter_consent_proofs" => return self.newsletter_consent_proofs(args, user).await,
            "newsletter_delete" => return self.newsletter_delete(args, user).await,
            "newsletter_groups" => return self.newsletter_groups(user).await,
            "newsletter_group_save" => return self.newsletter_group_save(args, user).await,
            "newsletter_group_assign" => return self.newsletter_group_assign(args, user).await,
            "newsletter_group_delete" => return self.newsletter_group_delete(args, user).await,
            // Mail servers belong to the installation: no newsletter selection, superadmins only.
            // The look of the administration belongs to the installation: superadmins only.
            "admin_appearance" => return self.admin_appearance(user).await,
            "admin_appearance_save" => return self.admin_appearance_save(args, user).await,
            "mail_server_save" => return self.mail_server_save(args, user).await,
            "mail_server_delete" => return self.mail_server_delete(args, user).await,
            "sender_save" => return self.sender_save(args, user).await,
            "sender_default" => return self.sender_default(args, user).await,
            "sender_delete" => return self.sender_delete(args, user).await,
            _ => {}
        }
        if scope(name).is_none() || name == "contact_unsubscribe" {
            return Err(format!("unbekanntes Werkzeug {name:?}"));
        }
        // Whose right the call needs: unsubscribing needs what the button in the administration needs.
        // A saved view needs the right of its list; by id the view itself says which list that is.
        let view = match name {
            "saved_views_list" | "saved_view_create" => Some(format!(
                "{name}:{}",
                args["list"]
                    .as_str()
                    .unwrap_or(crate::saved_views::RECIPIENTS)
            )),
            "saved_view_update" | "saved_view_delete" => {
                let list =
                    crate::saved_views::list_of(&self.store, args["id"].as_u64().unwrap_or(0))
                        .await
                        .map_err(|e| {
                            tracing::error!("saved views: {e}");
                            "Das hat nicht geklappt. Bitte noch einmal versuchen.".to_string()
                        })?;
                Some(format!("{name}:{list}"))
            }
            _ => None,
        };
        let mut right = view.as_deref().unwrap_or_else(|| right_name(name, args));
        // A removal without a reason from someone who may only unsubscribe: let it through to hear what is missing.
        if name == "tag_setzen"
            && tags::lacks_reason(args)
            && self.erlaubte(user, name).await?.is_empty()
        {
            right = "contact_unsubscribe";
        }
        // Which newsletter the tool works for: `newsletter` names it (the earlier `kunde` and `customer` still do).
        let mut args = args.clone();
        let mut named = args["kunde"]
            .as_str()
            .or(args["customer"].as_str())
            .map(str::to_string);
        if let (None, Some(wanted)) = (&named, args["newsletter"].as_str()) {
            let wanted = wanted.trim().to_lowercase();
            named = self
                .erlaubte(user, right)
                .await?
                .into_iter()
                .find(|m| {
                    m.name.to_lowercase() == wanted || m.kennung.as_deref() == Some(wanted.as_str())
                })
                .map(|m| m.name);
        }
        let customer = named.as_deref();
        let (s, z) = self.fuer_kunden(user, right, customer).await?;
        // A named newsletter must be the one the tool now works for, or a list inside it. It is never silently
        // replaced by the only newsletter the person may work on.
        let wanted = match &args["newsletter"] {
            Value::Null => None,
            Value::String(t) if t.trim().is_empty() => None,
            v => Some(v.clone()),
        };
        if let Some(wanted) = wanted {
            let id = wanted.as_u64();
            let text = wanted.as_str().map(|t| t.trim().to_lowercase());
            let is = |name: &str, key: Option<&str>| {
                text.as_deref().is_some_and(|t| {
                    t == name.to_lowercase() || key.is_some_and(|k| t == k.to_lowercase())
                })
            };
            let lists = s
                .store
                .newsletter_liste()
                .await
                .map_err(|e| e.to_string())?;
            if !lists
                .iter()
                .any(|l| id == Some(l.id) || is(&l.name, Some(&l.kennung)))
            {
                // The whole newsletter named: the tool itself must not take it for a list.
                let allowed = self.erlaubte(user, right).await?;
                if !allowed
                    .iter()
                    .any(|m| m.id == s.store.mandant() && is(&m.name, m.kennung.as_deref()))
                {
                    let names: Vec<&str> = allowed.iter().map(|m| m.name.as_str()).collect();
                    return Err(format!(
                        "Diesen Newsletter gibt es für dich nicht. Zur Wahl: {}.",
                        names.join(", ")
                    ));
                }
                args.as_object_mut().map(|o| o.remove("newsletter"));
            }
        }
        let args = &args;
        if !may_use(&z, right) {
            return Err("Dafür fehlt dir das Recht.".into());
        }
        // For which newsletters the tool applies for this person.
        let u = tool_scope(&z, right);
        match name {
            "audit_log" => s.audit_log(args, &z).await,
            "newsletter_settings" => s.newsletter_settings().await,
            "newsletter_settings_save" => s.newsletter_settings_save(args, user).await,
            "link_address_set" => s.link_address_set(args).await,
            "signup_protection" => s.signup_protection(user).await,
            "signup_protection_rejections" => s.signup_protection_rejections(args, user).await,
            "signup_protection_save" => s.signup_protection_save(args, user).await,
            "status_line_save" => s.status_line_save(args, user).await,
            "people" | "person" | "person_edit" | "person_access" | "person_create"
            | "person_newsletters" => s.person_tool(name, args, user).await,
            "roles" => s.roles().await,
            "role_save" => s.role_save(args, user).await,
            "role_delete" => s.role_delete(args, user).await,
            "draft_copy" => s.draft_copy(args, &u).await,
            "draft_convert_blocks" => s.draft_convert_blocks(args, &u).await,
            "draft_delete" => s.draft_delete(args, &u, user).await,
            "draft_read" => s.draft_read(args, &u).await,
            "ai_assist" => s.ai_assist(args, user).await,
            "template_save" => s.template_save(args, &u, user).await,
            "template_list" => s.template_list(&u).await,
            "template_rename" => s.template_rename(args, &u, user).await,
            "template_delete" => s.template_delete(args, &u, user).await,
            "draft_create_from_template" => s.draft_create_from_template(args, &u, user).await,
            "entwurf_speichern" => s.entwurf(args, &u, user).await,
            "draft_text_replace" => s.draft_text_replace(args, &u, user).await,
            "test_mail_senden" => s.test_mail(args, &u).await,
            "freigeben" => s.freigeben(args, &u).await,
            "send_reschedule" => s.reschedule(args, &u).await,
            "send_cancel" => s.cancel_planned(args, &u).await,
            "anhalten" => s.steuern(args, true, &u).await,
            "fortsetzen" => s.steuern(args, false, &u).await,
            "send_unreached" => s.send_unreached(args, &u).await,
            "bericht" => s.bericht(args, &u, user).await,
            "check_draft" => s.check_draft(args, &u, &z).await,
            "draft_versions" => s.draft_versions(args, &u).await,
            "draft_version_restore" => s.draft_version_restore(args, &u, user).await,
            "campaign_list" => s.liste(args, &u).await,
            "import_mailchimp" => s.import(args, &u, &z).await,
            "foto_uebernehmen" => s.foto(args, user).await,
            "media_list" => s.media_list().await,
            "media_get" => s.media_get(args, &z).await,
            "media_upload" => s.media_upload(args, user).await,
            "media_update" => s.media_update(args, &z, user).await,
            "media_replace" => s.media_replace(args, &z, user).await,
            "media_restore_previous" => s.media_restore(args, &z, user).await,
            "media_delete" => s.media_delete(args, &z, user).await,
            "newsletter_aendern" => s.aendern(args, &z, user).await,
            "tags" => s.tags_liste(args, &z).await,
            "tag_setzen" => s.tag_setzen(args, &z, user).await,
            "contacts" => s.contacts(args, &u, &tool_scope(&z, "check_draft")).await,
            "saved_views_list" => s.saved_views_list(args, &u, &z, user).await,
            "saved_view_create" => s.saved_view_create(args, &u, &z, user).await,
            "saved_view_update" => s.saved_view_update(args, &u, &z, user).await,
            "saved_view_delete" => s.saved_view_delete(args, &u, &z, user).await,
            "overview" => s.overview(args, &u, &z, user).await,
            "overview_layout" => s.overview_layout(args, &z, user).await,
            "contact" => s.contact(args, &u).await,
            "contact_note_save" => s.contact_note_save(args, &z, user).await,
            "contact_delete" => s.contact_delete(args, &u, user).await,
            "deletion_periods" => s.deletion_periods(args, &u).await,
            "deletion_periods_save" => s.deletion_periods_save(args, &u, user).await,
            "contact_resubscribe" => s.contact_resubscribe(args, &z, user).await,
            "contact_add" => s.contact_add(args, &u, &z, user).await,
            "contact_change_address" => s.contact_change_address(args, &u, &z, user).await,
            "groups" => s.groups(&z).await,
            "group_save" => s.group_save(args, &z, user).await,
            "group_members" => s.group_members(args, &z, user).await,
            "group_delete" => s.group_delete(args, &z, user).await,
            "tag_speichern" => s.tag_speichern(args, &z, user).await,
            "tag_loeschen" => s.tag_loeschen(args, &z, user).await,
            "interessenten" => s.interessenten(args, &z, user).await,
            "optin_ways" => s.optin_ways(args, &z).await,
            "newsletter_link_check" => s.newsletter_link_check().await,
            "mail_servers" => s.mail_servers(user).await,
            "mail_server_check" => s.mail_server_check(args, user).await,
            "domains" => s.domains(user).await,
            "domain_check" => s.domain_check(args, user).await,
            "domain_add" => s.domain_add(args, user).await,
            "domain_remove" => s.domain_remove(args, user).await,
            "senders" => s.senders().await,
            "sender_dns" => s.sender_dns(args, user).await,
            "sender_test" => s.sender_test(args, user).await,
            "sender_signature_check" => s.sender_signature_check(args, user).await,
            "sender_assign" => s.sender_assign(args, user).await,
            "mail_server_test" => s.mail_server_test(args, user).await,
            "optin_way_save" => s.optin_way_save(args, &z, user).await,
            "optin_way_delete" => s.optin_way_delete(args, &z, user).await,
            "optin_way_test" => s.optin_way_test(args, &z, user).await,
            "optin_way_publish" => s.optin_way_publish(args, &z, user).await,
            "optin_way_link_address" => s.optin_way_link_address(args, &z, user).await,
            "form_template" => s.form_template(args, &z).await,
            "form_template_save" => s.form_template_save(args, &z, user).await,
            "form_template_discard" => s.form_template_discard(args, &z, user).await,
            "form_template_publish" => s.form_template_publish(args, &z, user).await,
            "form_template_restore" => s.form_template_restore(args, &z, user).await,
            "form_template_use_newsletter" => s.form_template_use_newsletter(args, &z, user).await,
            "form_template_look" => s.form_template_look(args, &z, user).await,
            "form_template_preview_link" => s.form_template_preview_link(args, &z, user).await,
            "signup_mails" => s.signup_mails(args, &u, user).await,
            "reader_messages" => s.reader_messages().await,
            "reader_message_save" => s.reader_message_save(args, user).await,
            "signup_mail_read" => s.signup_mail_read(args, &u, user).await,
            "signup_mail_save" => s.signup_mail_save(args, &u, user).await,
            "signup_mail_test" => s.signup_mail_test(args, &u, user).await,
            "signup_mail_publish" => s.signup_mail_publish(args, &u, user).await,
            "signup_mail_reset" => s.signup_mail_reset(args, &u, user).await,
            "signup_mail_restore" => s.signup_mail_restore(args, &u, user).await,
            "signup_mail_welcome" => s.signup_mail_welcome(args, &u, user).await,
            _ => Err(format!("unbekanntes Werkzeug {name:?}")),
        }
    }

    /// Handles a message of the person `user`; notifications (without `id`) get no answer.
    pub async fn handle_fuer(&self, zeile: &str, user: Option<u64>) -> Option<Value> {
        let msg: Value = match serde_json::from_str(zeile) {
            Ok(v) => v,
            Err(e) => return Some(fehler(Value::Null, -32700, &format!("kein JSON: {e}"))),
        };
        let id = msg.get("id").cloned()?;
        let params = msg.get("params").cloned().unwrap_or(json!({}));
        let antwort = |result: Value| json!({"jsonrpc": "2.0", "id": id, "result": result});
        Some(match msg["method"].as_str().unwrap_or_default() {
            "initialize" => {
                let gewuenscht = params["protocolVersion"].as_str().unwrap_or_default();
                let version = VERSIONEN
                    .iter()
                    .find(|v| **v == gewuenscht)
                    .unwrap_or(&VERSIONEN[0]);
                antwort(json!({
                    "protocolVersion": version,
                    "capabilities": {"tools": {}},
                    "serverInfo": {"name": "newsletter", "version": env!("CARGO_PKG_VERSION")},
                    "instructions": ANLEITUNG,
                }))
            }
            "ping" => antwort(json!({})),
            "tools/list" => antwort(json!({"tools": werkzeuge()})),
            "tools/call" => {
                let name = params["name"].as_str().unwrap_or_default();
                let args = params.get("arguments").cloned().unwrap_or(json!({}));
                let r = self.werkzeug(user, name, &args).await;
                antwort(match r {
                    Ok((text, mut daten)) => {
                        // Some clients pass only the structured answer on to the model; the message with the next step
                        // therefore belongs there, too.
                        german_stamps(&mut daten);
                        if let Some(o) = daten.as_object_mut() {
                            o.insert("meldung".into(), json!(text));
                        }
                        json!({
                            "content": [{"type": "text", "text": text}],
                            "structuredContent": daten,
                        })
                    }
                    Err(e) => json!({"content": [{"type": "text", "text": e}], "isError": true}),
                })
            }
            m => fehler(id, -32601, &format!("unbekannte Methode {m:?}")),
        })
    }

    /// Name (`newsletter.bearbeiten`) and identifier (`newsletter.verwalten`) of a newsletter. As for sending, the
    /// assistant also needs its right `assistent.versenden` for this newsletter.
    async fn aendern(&self, a: &Value, z: &Access, user: Option<u64>) -> Ergebnis {
        let feld = |f: &str| match &a[f] {
            Value::Null => Ok(None),
            Value::String(t) => Ok(Some(t.as_str())),
            _ => Err(format!("{f} muss ein Text sein")),
        };
        let (name, kennung) = (feld("name")?, feld("kennung")?);
        let mail = wahrheit(a, "bestaetigungsmail")?;
        if name.is_none() && kennung.is_none() && mail.is_none() {
            return Err("Gib name, kennung oder bestaetigungsmail an.".into());
        }
        let mut umfang = z.scope("assistent.versenden");
        for (gefragt, recht) in [
            (name.is_some(), "newsletter.bearbeiten"),
            (kennung.is_some() || mail.is_some(), "newsletter.verwalten"),
        ] {
            if gefragt {
                if !z.has(recht) {
                    return Err("Dafür fehlt dir das Recht.".into());
                }
                umfang = umfang.intersect(&z.scope(recht));
            }
        }
        let id = self.newsletter_waehlen(&umfang, a).await?;
        if mail == Some(false)
            && let Some(answer) = customers::ask(
                MAIL_OFF_WARNING.into(),
                &format!("newsletter {id}\n{MAIL_OFF_WARNING}"),
                a,
            )
        {
            return answer;
        }
        crate::newsletter::aendern(
            &self.store,
            id,
            name,
            kennung,
            mail,
            user,
            "mcp",
            chrono::Utc::now(),
        )
        .await
        .map_err(|e| e.to_string())?;
        let mut daten = json!({"id": id});
        let mut meldung = "Gespeichert.".to_string();
        if let Some(an) = mail {
            daten["bestaetigungsmail"] = json!(an);
            meldung.push_str(if an {
                " Anmeldungen brauchen wieder den Klick in der Bestätigungs-Mail."
            } else {
                " Anmeldungen über das Formular gelten ab sofort ohne Bestätigungs-Mail."
            });
        }
        Ok((meldung, daten))
    }

    async fn entwurf(&self, a: &Value, umfang: &Scope, user: Option<u64>) -> Ergebnis {
        let betreff = text(a, "betreff")?;
        let blocks = a.get("blocks").filter(|v| !v.is_null());
        let text_manual = a["text_manual"].as_bool().unwrap_or(false);
        let given = match blocks {
            // With blocks the text version follows them unless the assistant writes its own.
            Some(_) if !text_manual => a["text"].as_str().unwrap_or_default(),
            _ => text(a, "text")?,
        };
        if let Some(h) = a["html"].as_str() {
            if blocks.is_some() {
                return Err("Bitte entweder blocks oder html angeben, nicht beides.".into());
            }
            fotos_pruefen(h, &self.settings.public_url)?;
        }
        let content = match blocks {
            Some(value) => {
                let list: Vec<crate::mail_blocks::Block> = serde_json::from_value(value.clone())
                    .map_err(|e| format!("Die Bausteine sind nicht lesbar: {e}"))?;
                let ctx = self
                    .store
                    .mail_context(&list, &self.settings.public_url)
                    .await
                    .map_err(|e| e.to_string())?;
                crate::mail_blocks::content(Some(value), given, None, text_manual, &ctx)?
            }
            None => crate::mail_blocks::content(
                None,
                given,
                a["html"].as_str(),
                true,
                &Default::default(),
            )?,
        };
        let inhalt = content.text.as_str();
        let html = content.html.as_deref();
        // Audience: missing = unchanged, [] = all subscribers, otherwise names or identifiers of tags.
        if !a["tag"].is_null() {
            return Err(
                "Das Feld heißt tags und ist eine Liste, bei mehreren Tags mit tag_match.".into(),
            );
        }
        // Names or identifiers of one list; a tag that does not exist is named in the refusal.
        let resolve = async |field: &str| -> Result<Option<Vec<u64>>, String> {
            let Some(list) = a.get(field).filter(|v| !v.is_null()) else {
                return Ok(None);
            };
            let list = list
                .as_array()
                .ok_or(format!("{field} muss eine Liste sein"))?;
            let mut ids = vec![];
            for t in list {
                let t = t.as_str().map(str::trim).unwrap_or_default();
                tag_send_allowed(umfang)?;
                let found = self.store.tag_finden(t).await;
                ids.push(
                    found
                        .map_err(|_| format!("Den Tag „{t}“ gibt es nicht."))?
                        .id,
                );
            }
            Ok(Some(ids))
        };
        let (tags, all, any, none) = (
            resolve("tags").await?,
            resolve("tags_all").await?,
            resolve("tags_any").await?,
            resolve("tags_none").await?,
        );
        let choice = versand::TagSet::from_request(
            tags.as_deref(),
            a["tag_match"].as_str(),
            [all.as_deref(), any.as_deref(), none.as_deref()],
        )?;
        let mut paused = false;
        let id = match a.get("id").filter(|v| !v.is_null()) {
            Some(v) => {
                let id = v.as_u64().ok_or("id muss eine Zahl sein")?;
                self.versand_pruefen(id, a, umfang).await?;
                self.tag_draft_gate(id, umfang).await?;
                paused = self
                    .store
                    .campaign(id)
                    .await
                    .map_err(|e| meldung(e, id))?
                    .status
                    == "paused";
                if paused && choice.is_some() {
                    return Err("Beim angehaltenen Versand bleiben die Empfänger; nur betreff, text und html ändern.".into());
                }
                self.store
                    .keep_version(
                        id,
                        crate::draft_versions::Reason::Save {
                            by: user,
                            has_blocks: content.blocks.is_some(),
                        },
                        chrono::Utc::now(),
                    )
                    .await
                    .map_err(|e| meldung(e, id))?;
                self.store
                    .update_campaign(id, betreff, inhalt, html)
                    .await
                    .map_err(|e| meldung(e, id))?;
                self.store
                    .set_campaign_blocks(id, content.blocks.as_deref(), content.text_manual)
                    .await
                    .map_err(|e| meldung(e, id))?;
                id
            }
            None => {
                let newsletter = self.newsletter_waehlen(umfang, a).await?;
                let id = self
                    .store
                    .create_campaign_fuer(betreff, inhalt, html, newsletter, chrono::Utc::now())
                    .await
                    .map_err(|e| e.to_string())?;
                self.store
                    .set_campaign_blocks(id, content.blocks.as_deref(), content.text_manual)
                    .await
                    .map_err(|e| meldung(e, id))?;
                id
            }
        };
        self.store
            .set_campaign_blocks(id, content.blocks.as_deref(), content.text_manual)
            .await
            .map_err(|e| meldung(e, id))?;
        if let Some(set) = &choice {
            self.store
                .set_campaign_tags(id, set)
                .await
                .map_err(|e| meldung(e, id))?;
        }
        // The draft view shows who changed it last; the change itself is stored either way.
        if let Err(e) = self.store.mark_edited(id, user, chrono::Utc::now()).await {
            tracing::error!("Record draft change: {e}");
        }
        let c = self.store.campaign(id).await.map_err(|e| meldung(e, id))?;
        let audience = match c.tag_id {
            Some(_) => format!(" Er geht nur an {}.", self.audience_text(&c).await?),
            None => String::new(),
        };
        let message = if paused {
            format!(
                "Angehaltener Newsletter {id} geändert. Vor dem Fortsetzen eine Test-Mail senden; fortsetzen braucht \
                 ihren Code."
            )
        } else {
            format!("Entwurf {id} gespeichert.{audience} Als Nächstes eine Test-Mail senden.")
        };
        Ok((
            message,
            json!({"id": id, "tags_all": bucket_names(&c, "all"), "tags_any": bucket_names(&c, "any"),
                   "tags_none": bucket_names(&c, "none")}),
        ))
    }

    /// "Text ändern" for the assistant: one passage, named by its words, in any HTML; the rest stays as it is.
    async fn draft_text_replace(&self, a: &Value, umfang: &Scope, user: Option<u64>) -> Ergebnis {
        let id = nummer(a, "id")?;
        let place = a["place"].as_str().map(str::trim).filter(|p| !p.is_empty());
        let old = match place {
            Some(_) => "",
            None => text(a, "old").map_err(
                |_| "old oder place fehlt (die Stelle nach Wortlaut oder nach Name aus draft_read)",
            )?,
        };
        let new = a["new"]
            .as_str()
            .ok_or("new fehlt (der neue Wortlaut, leer zum Löschen)")?;
        self.versand_pruefen(id, a, umfang).await?;
        self.tag_draft_gate(id, umfang).await?;
        let c = self.store.campaign(id).await.map_err(|e| meldung(e, id))?;
        // A mail from blocks is built again from them before it goes out: its texts change in the blocks.
        let (blocks, _) = self
            .store
            .campaign_blocks(id)
            .await
            .map_err(|e| meldung(e, id))?;
        if blocks.is_some() {
            return Err(format!(
                "Entwurf {id} ist aus Bausteinen gebaut; Texte darin ändert entwurf_speichern mit blocks \
                 (die Bausteine zeigt draft_read)."
            ));
        }
        let html = c
            .body_html
            .as_deref()
            .filter(|h| !h.trim().is_empty())
            .ok_or_else(|| {
                format!("Entwurf {id} hat keine HTML-Fassung; den Text ändert entwurf_speichern.")
            })?;
        let (html, old) = match place {
            Some(name) => {
                let (html, former) = crate::text_edit::replace_named(html, name, new)?;
                (html, former.value)
            }
            None => (crate::text_edit::replace(html, old, new)?, old.to_string()),
        };
        let old = old.as_str();
        let plain = crate::text_edit::replace_in_text(&c.body_text, old, new);
        let text_changed = plain.is_some();
        let plain = plain.unwrap_or(c.body_text.clone());
        self.store
            .update_campaign(id, &c.subject, &plain, Some(&html))
            .await
            .map_err(|e| meldung(e, id))?;
        if let Err(e) = self.store.mark_edited(id, user, chrono::Utc::now()).await {
            tracing::error!("Record draft change: {e}");
        }
        let version = if text_changed {
            "Die Textfassung ist mitgeändert."
        } else {
            "In der Textfassung steht die Stelle nicht wörtlich; sie ist unverändert (bei Bedarf mit entwurf_speichern anpassen)."
        };
        Ok((
            format!(
                "Entwurf {id}: „{}“ ersetzt durch „{}“. Sonst ist die Mail unverändert. {version} Als Nächstes eine \
                 Test-Mail senden.",
                old.trim(),
                new.trim()
            ),
            json!({"id": id, "text_changed": text_changed}),
        ))
    }

    async fn tag_draft_gate(&self, id: u64, umfang: &Scope) -> Result<(), String> {
        let c = self.store.campaign(id).await.map_err(|e| meldung(e, id))?;
        match c.tag_id {
            Some(_) => tag_send_allowed(umfang),
            None => Ok(()),
        }
    }

    /// Who would get this draft now, in words.
    async fn audience_text(&self, c: &versand::Campaign) -> Result<String, String> {
        let n = self.store.audience(c).await.map_err(|e| e.to_string())?;
        let mut t = versand::audience_phrase(c, n.recipients);
        if let Some(more) = versand::without_proof_phrase(c, n.without_proof) {
            t.push_str(&format!(". {}", more.trim_end_matches('.')));
        }
        Ok(t)
    }

    async fn test_mail(&self, a: &Value, umfang: &Scope) -> Ergebnis {
        let id = nummer(a, "id")?;
        self.versand_pruefen(id, a, umfang).await?;
        self.tag_draft_gate(id, umfang).await?;
        if self.pruefadressen.is_empty() {
            return Err(
                "Keine Prüfadresse eingetragen (in der Verwaltung unter Einstellungen).".into(),
            );
        }
        // Without a value the first registered check address: the assistant does not know it and should not have to ask
        // the person for it.
        let adresse = match a.get("adresse").and_then(Value::as_str).map(str::trim) {
            Some(x) if !x.is_empty() => x,
            _ => self.pruefadressen[0].as_str(),
        };
        if !self.pruefadressen.contains(&adresse.to_lowercase()) {
            return Err(format!(
                "{adresse} ist keine eingetragene Prüfadresse. Test-Mails gehen nur an: {}",
                self.pruefadressen.join(", ")
            ));
        }
        let (c, n) = versand::send_test(
            versand::CodeEntry::Chat,
            &self.store,
            &*self.mailer,
            &self.settings,
            id,
            adresse,
        )
        .await
        .map_err(|e| {
            if e == "nicht gefunden" {
                nicht_da(id)
            } else {
                e
            }
        })?;
        let folge = match (n, c.tag_id) {
            (0, None) => "Achtung: Es gibt noch keine angemeldeten Kontakte; freigeben geht erst, wenn es welche gibt."
                .to_string(),
            (0, Some(_)) => format!(
                "Achtung: Niemand hat sich selbst für {} eingetragen; freigeben geht erst, wenn das jemand tut.",
                c.entry_tags()
            ),
            _ => format!(
                "Bei Freigabe geht der Newsletter an {}.",
                versand::audience_phrase(&c, n)
            ),
        };
        // The mail is out already: a failed assessment only leaves the hints out.
        let assessment = crate::spam_check::assess(&self.store, &c).await.ok();
        let hints = assessment
            .as_ref()
            .map(|r| format!("\n\n{}", r.summary()))
            .unwrap_or_default();
        let warning = self.store.campaign_sender_warning(id).await.ok().flatten();
        let sender = warning
            .as_ref()
            .map(|w| format!("\n\nAbsender: {w} Versenden geht trotzdem; sag es der Person."))
            .unwrap_or_default();
        Ok((
            format!(
                "Test-Mail „[Test] {}“ an {adresse} verschickt. {folge} Oben in der Test-Mail steht der \
                 Code. Freigeben erst, wenn die Person die Test-Mail gesehen hat, den Versand an \
                 alle ausdrücklich verlangt und dir den Code nennt.{hints}{sender}",
                c.subject
            ),
            json!({"id": id, "betreff": c.subject, "an": adresse, "empfaenger": n, "spam_check": assessment, "sender_warning": warning}),
        ))
    }

    async fn draft_versions(&self, a: &Value, umfang: &Scope) -> Ergebnis {
        let id = nummer(a, "id")?;
        self.versand_pruefen(id, a, umfang).await?;
        if a.get("version").is_some_and(|v| !v.is_null()) {
            let version = nummer(a, "version")?;
            let v = self
                .store
                .draft_version(id, version)
                .await
                .map_err(|e| match e {
                    crate::store::StoreError::NotFound => format!(
                        "Fassung {version} gehört nicht zu Entwurf {id} oder ist nicht mehr da (draft_versions nennt die vorhandenen)."
                    ),
                    e => meldung(e, id),
                })?;
            let text = format!("Fassung {version}: {}\n\n{}", v.subject, v.text);
            return Ok((text, json!({"version": v})));
        }
        let v = self
            .store
            .draft_versions(id)
            .await
            .map_err(|e| meldung(e, id))?;
        let lines: Vec<String> = v
            .iter()
            .map(|v| {
                let when = v
                    .edited_at
                    .map(zeit_de)
                    .unwrap_or_else(|| "ohne Zeit".into());
                let by = v.edited_by.as_deref().unwrap_or("Assistent oder Programm");
                format!(
                    "- Fassung {}: {when}, {by}, „{}“: {}",
                    v.id, v.subject, v.excerpt
                )
            })
            .collect();
        let text = if lines.is_empty() {
            format!("Entwurf {id} hat noch keine früheren Fassungen.")
        } else {
            format!(
                "Frühere Fassungen von Entwurf {id} (neueste zuerst, deutsche Zeit):\n{}",
                lines.join("\n")
            )
        };
        Ok((text, json!({"id": id, "versions": v})))
    }

    async fn draft_version_restore(
        &self,
        a: &Value,
        umfang: &Scope,
        user: Option<u64>,
    ) -> Ergebnis {
        let id = nummer(a, "id")?;
        let version = nummer(a, "version")?;
        self.versand_pruefen(id, a, umfang).await?;
        self.tag_draft_gate(id, umfang).await?;
        self.store
            .restore_version(id, version, chrono::Utc::now())
            .await
            .map_err(|e| match e {
                crate::store::StoreError::NotFound => format!(
                    "Fassung {version} gehört nicht zu Entwurf {id} oder ist nicht mehr da (draft_versions nennt die vorhandenen)."
                ),
                e => meldung(e, id),
            })?;
        if let Err(e) = self.store.mark_edited(id, user, chrono::Utc::now()).await {
            tracing::error!("Record draft change: {e}");
        }
        Ok((
            format!(
                "Fassung {version} ist wieder der Inhalt von Entwurf {id}. Der Stand davor liegt als frühere Fassung \
                 bereit. Vor der Freigabe braucht es eine neue Test-Mail."
            ),
            json!({"id": id, "version": version}),
        ))
    }

    async fn check_draft(&self, a: &Value, umfang: &Scope, z: &Access) -> Ergebnis {
        let id = nummer(a, "id")?;
        self.versand_pruefen(id, a, umfang).await?;
        let c = self.store.campaign(id).await.map_err(|e| meldung(e, id))?;
        let r = crate::spam_check::assess(&self.store, &c)
            .await
            .map_err(|e| meldung(e, id))?;
        let n = self.store.audience(&c).await.map_err(|e| e.to_string())?;
        let mut audience = format!("Geht an {}.", versand::audience_phrase(&c, n.recipients));
        for e in &n.excluded {
            audience.push_str(&format!("\nNicht dabei: {} {}", e.count, e.label));
        }
        // A few addresses as a sample, only for who may read people.
        let sample = if may_use(z, "contacts") {
            let scope = tool_scope(z, "contacts").contacts_sql("c");
            self.store
                .audience_sample(&c, &scope, 5)
                .await
                .map_err(|e| e.to_string())?
        } else {
            vec![]
        };
        let mut data = json!(r);
        data["audience"] = json!({
            "recipients": n.recipients, "excluded": n.excluded, "sample": sample,
        });
        Ok((
            format!(
                "{audience}\n{}\nNur eine Warnung: Freigeben geht trotzdem, und sie ist keine Garantie, dass eine Mail ankommt.",
                r.summary()
            ),
            data,
        ))
    }

    async fn freigeben(&self, a: &Value, umfang: &Scope) -> Ergebnis {
        let id = nummer(a, "id")?;
        self.versand_pruefen(id, a, umfang).await?;
        let code = text(a, "freigabe_code")?;
        self.tag_draft_gate(id, umfang).await?;
        let send_at = send_time(a)?;
        let n = self
            .store
            .approve_tested_campaign(id, code, chrono::Utc::now(), send_at)
            .await
            .map_err(|e| meldung(e, id))?;
        let c = self.store.campaign(id).await.map_err(|e| meldung(e, id))?;
        let audience = versand::audience_phrase(&c, n);
        let danach = if self.rueckmeldung.is_empty() {
            "Eine Rückmeldung per Mail ist nicht eingerichtet; ob alles raus ist, zeigt bericht."
                .to_string()
        } else {
            format!(
                "Ist alles verschickt, kommt automatisch eine Rückmeldung per Mail an {}.",
                self.rueckmeldung.join(", ")
            )
        };
        let warning = self.store.campaign_sender_warning(id).await.ok().flatten();
        let sender = warning
            .as_ref()
            .map(|w| format!("\n\nAbsender: {w}"))
            .unwrap_or_default();
        let how = match send_at {
            Some(at) => format!(
                "Der Versand ist geplant für {}. Bis dahin ändert send_reschedule die Zeit, send_cancel bricht ab.",
                crate::german_time::german_moment(at)
            ),
            None => "Der Versand läuft in Portionen im Hintergrund; den Stand zeigt das Werkzeug bericht, \
                     anhalten stoppt den Rest."
                .into(),
        };
        Ok((
            format!("Newsletter {id} freigegeben für {audience}. {how} {danach}{sender}"),
            json!({"id": id, "empfaenger": n, "sender_warning": warning, "scheduled_at": send_at}),
        ))
    }

    async fn reschedule(&self, a: &Value, umfang: &Scope) -> Ergebnis {
        let id = nummer(a, "id")?;
        self.versand_pruefen(id, a, umfang).await?;
        self.tag_draft_gate(id, umfang).await?;
        // Required, so that a forgotten field never sends at once: `null` says "now" on purpose.
        if a.get("send_at").is_none() {
            return Err("send_at fehlt: die neue Zeit, oder null für sofort.".into());
        }
        let send_at = send_time(a)?;
        self.store
            .reschedule_send(id, send_at, chrono::Utc::now())
            .await
            .map_err(|e| meldung(e, id))?;
        let text = match send_at {
            Some(at) => format!(
                "Newsletter {id} ist jetzt geplant für {}.",
                crate::german_time::german_moment(at)
            ),
            None => format!("Der Versand von Newsletter {id} beginnt jetzt."),
        };
        Ok((text, json!({"id": id, "scheduled_at": send_at})))
    }

    async fn cancel_planned(&self, a: &Value, umfang: &Scope) -> Ergebnis {
        let id = nummer(a, "id")?;
        self.versand_pruefen(id, a, umfang).await?;
        self.tag_draft_gate(id, umfang).await?;
        self.store
            .cancel_send(id, chrono::Utc::now())
            .await
            .map_err(|e| meldung(e, id))?;
        Ok((
            format!(
                "Planung abgebrochen, nichts verschickt. Newsletter {id} ist wieder ein Entwurf; \
                 zum Freigeben braucht es eine neue Test-Mail."
            ),
            json!({"id": id}),
        ))
    }

    async fn steuern(&self, a: &Value, anhalten: bool, umfang: &Scope) -> Ergebnis {
        let id = nummer(a, "id")?;
        self.versand_pruefen(id, a, umfang).await?;
        let r = if anhalten {
            self.store.pause_campaign(id).await
        } else {
            self.store
                .resume_campaign(id, a["release_code"].as_str())
                .await
        };
        r.map_err(|e| meldung(e, id))?;
        let text = if anhalten {
            format!(
                "Versand von Newsletter {id} angehalten. Bereits verschickte Mails bleiben verschickt; \
                 der Rest wartet, bis fortsetzen aufgerufen wird."
            )
        } else {
            format!("Versand von Newsletter {id} läuft weiter.")
        };
        Ok((text, json!({"id": id, "angehalten": anhalten})))
    }

    /// Like the button in the report of a finished send: without `confirm` it only says whom it would reach.
    async fn send_unreached(&self, a: &Value, umfang: &Scope) -> Ergebnis {
        use crate::versand::FailureGroup::{Dead, NotDelivered, Unclear};
        let id = nummer(a, "id")?;
        self.versand_pruefen(id, a, umfang).await?;
        self.tag_draft_gate(id, umfang).await?;
        let r = self.store.report(id).await.map_err(|e| meldung(e, id))?;
        let include_unclear = a["include_unclear"].as_bool().unwrap_or(false);
        let (not_delivered, unclear, dead) = (
            r.failed_in(NotDelivered),
            r.failed_in(Unclear),
            r.failed_in(Dead),
        );
        let recipients = not_delivered.len() + if include_unclear { unclear.len() } else { 0 };
        let Some(confirm) = a["confirm"].as_u64() else {
            if r.status != "done" {
                return Err(format!("Newsletter {id} ist noch nicht fertig gesendet."));
            }
            let mut t = format!(
                "Noch nichts gesendet. Newsletter {id}: sicher nicht angekommen {}, unklar {}, Adresse \
                 funktioniert nicht {} (wird nie noch einmal angeschrieben).",
                not_delivered.len(),
                unclear.len(),
                dead.len()
            );
            if !unclear.is_empty() {
                t.push_str(&format!(
                    "\nUnklar: {}. Diese Personen haben die Mail vielleicht schon; mit include_unclear=true \
                     bekommen sie sie dann ein zweites Mal.",
                    unclear.join(", ")
                ));
            }
            t.push_str(&format!(
                "\nDie Person fragen, ob an {recipients} gesendet werden soll, erst nach ihrem Ja mit \
                 confirm={recipients} erneut aufrufen. Wer sich inzwischen abgemeldet hat, wird übersprungen."
            ));
            let data = json!({"id": id, "not_delivered": not_delivered, "unclear": unclear, "dead": dead,
                              "recipients": recipients, "sent": false});
            return Ok((t, data));
        };
        if r.status == "done" && confirm != recipients as u64 {
            return Err(format!(
                "Es wären jetzt {recipients} Empfänger, bestätigt sind {confirm}. Nichts gesendet; bitte noch \
                 einmal fragen."
            ));
        }
        let n = crate::versand::resend_unreached(
            &self.store,
            &*self.mailer,
            id,
            include_unclear,
            chrono::Utc::now(),
        )
        .await
        .map_err(|e| meldung(e, id))?;
        Ok((
            format!("Newsletter {id} geht noch einmal an {n} Empfänger."),
            json!({"id": id, "recipients": n, "sent": true}),
        ))
    }

    async fn bericht(&self, a: &Value, umfang: &Scope, user: Option<u64>) -> Ergebnis {
        let id = nummer(a, "id")?;
        self.versand_pruefen(id, a, umfang).await?;
        let r = self.store.report(id).await.map_err(|e| meldung(e, id))?;
        let c = self.store.campaign(id).await.map_err(|e| meldung(e, id))?;
        let now = chrono::Utc::now();
        let level = statistics_level(&self.store, user)
            .await
            .map_err(|e| e.to_string())?;
        if level == StatisticsLevel::Simple && r.status != "draft" {
            let unsubscribed = self
                .store
                .unsubscribed_after(id)
                .await
                .map_err(|e| meldung(e, id))?;
            return Ok(simple_report(&r, &c, unsubscribed, now));
        }
        let mut t = format!("Newsletter {id}: {}. {}", c.state_phrase(now), zahlen(&r));
        if r.status == "draft" {
            t.push_str(&format!(
                " Bei Freigabe jetzt an {}.",
                self.audience_text(&c).await?
            ));
        } else if c.tag_id.is_some() {
            t.push_str(&format!(" Empfänger: {}.", c.tags_label()));
        }
        if let Some(at) = r.changed_at {
            t.push_str(&format!(
                " Text am {} geändert; {} hatten die Mail schon davor.",
                zeit_de(at),
                r.sent_before_change
            ));
            if r.release_pending {
                t.push_str(" Zum Fortsetzen erst eine neue Test-Mail senden; fortsetzen braucht ihren Code (release_code).");
            }
        }
        for f in &r.failed {
            t.push_str(&format!(
                "\n- {}: {}",
                f.email,
                crate::versand::grund_einfach(&f.error)
            ));
        }
        if r.failed_deleted > 0 {
            t.push_str(&format!(
                "\n{}",
                crate::versand::deleted_note(r.failed_deleted, r.failed.len())
            ));
        }
        if r.status == "done"
            && r.failed
                .iter()
                .any(|f| f.group != crate::versand::FailureGroup::Dead)
        {
            t.push_str("\nEinige wurden nicht erreicht: send_unreached kann ihnen die Mail noch einmal schicken.");
        }
        // What the person can do with addresses: the same hint as in the report mail.
        if let Some(h) = crate::versand::hinweis_adressen(&r.failed) {
            t.push_str(&format!("\n{h}"));
        }
        // Give the assistant only the simple reason, never the raw text of the mail server.
        let mut v = serde_json::to_value(&r).map_err(|e| e.to_string())?;
        v["scheduled_at"] = json!(c.planned(now));
        v["tags"] = tag_names(&c);
        v["tag_match"] = tag_match(&c);
        v["failed"] = r
            .failed
            .iter()
            .map(|f| json!({"email": f.email, "grund": crate::versand::grund_einfach(&f.error), "group": f.group}))
            .collect();
        Ok((t, v))
    }

    async fn liste(&self, a: &Value, umfang: &Scope) -> Ergebnis {
        // With `newsletter` only its issues, otherwise all the person may see.
        let eng = if a["newsletter"].is_null() {
            umfang.clone()
        } else {
            Scope::Only([self.newsletter_waehlen(umfang, a).await?].into())
        };
        let mut t = String::from("Die letzten Newsletter, neueste zuerst:");
        let mut v = vec![];
        // With a filter: the released sends it shows, as the list "Versände" does.
        let data = list_filter::load(&self.store, List::Sends, &eng).await?;
        let filter = list_filter::filter(
            List::Sends,
            &data,
            a,
            &[
                ("search", "search"),
                ("states", "states"),
                ("tags", "tags"),
                ("sent_from", "from"),
                ("sent_to", "to"),
            ],
        )?;
        let sentence = filter.sentence(List::Sends, &data);
        let wanted = (!filter.is_empty()).then(|| filter.ids(&data));
        if !sentence.is_empty() {
            t = format!("Versände mit diesem Filter ({sentence}), neueste zuerst:");
        }
        let (limit, shown) = if wanted.is_some() {
            (200, 50)
        } else {
            (20, 20)
        };
        for c in self
            .store
            .list_campaigns(limit, &eng)
            .await
            .map_err(|e| e.to_string())?
            .into_iter()
            .filter(|c| wanted.as_ref().is_none_or(|ids| ids.contains(&c.id)))
            .take(shown)
        {
            let r = self.store.report(c.id).await.map_err(|e| e.to_string())?;
            t.push_str(&format!(
                "\n- Nr. {}: „{}“ – {}, angelegt {}. {}",
                c.id,
                c.subject,
                c.state_phrase(chrono::Utc::now()),
                zeit_de(c.created_at),
                zahlen(&r)
            ));
            if c.tag_id.is_some() {
                t.push_str(&format!(" Nur an {}.", c.tags_label()));
            }
            let mut entry = json!({"tags": tag_names(&c), "tag_match": tag_match(&c),
                                   "id": c.id, "betreff": c.subject, "status": c.status,
                                   "angelegt": c.created_at.to_string(), "gesendet": r.sent, "gesamt": r.total,
                                   "pause_note": r.pause_note});
            if c.status == "draft" {
                let state = self
                    .store
                    .draft_state(&c)
                    .await
                    .map_err(|e| e.to_string())?;
                t.push_str(&format!(
                    " {} Empfänger, {}, geändert {}{}.",
                    state.recipients,
                    if state.tested {
                        "Test-Mail verschickt"
                    } else {
                        "noch nicht getestet"
                    },
                    zeit_de(state.changed_at),
                    state
                        .changed_by
                        .as_ref()
                        .map(|by| format!(" von {by}"))
                        .unwrap_or_default()
                ));
                entry["recipients"] = json!(state.recipients);
                entry["tested"] = json!(state.tested);
                entry["changed_at"] = json!(state.changed_at);
                entry["changed_by"] = json!(state.changed_by);
            }
            v.push(entry);
        }
        if v.is_empty() {
            t = if sentence.is_empty() {
                "Es gibt noch keinen Newsletter.".into()
            } else {
                format!("Kein Versand passt zu diesem Filter ({sentence}).")
            };
        }
        Ok((t, json!({"newsletter": v, "sentence": sentence})))
    }

    async fn import(&self, a: &Value, umfang: &Scope, z: &Access) -> Ergebnis {
        // The person must be allowed to import into the target; addresses of other newsletters stay untouched.
        let ziel = self.newsletter_waehlen(umfang, a).await?;
        // The folder is on the server and belongs to the first newsletter.
        if self.store.mandant() != MANDANT {
            return Err(
                "Aus dem Server-Ordner wird nur für den ersten Newsletter importiert. Für diesen \
                        Newsletter bitte in der Verwaltung unter Empfänger importieren."
                    .into(),
            );
        }
        let ordner = self.import_dir.as_ref().ok_or(
            "Import über den Assistenten ist nicht eingerichtet (der Import-Ordner ist auf dem Server nicht eingehängt).",
        )?;
        let tz = match a["zeitzone"].as_str() {
            None => import::DEFAULT_TIMEZONE,
            Some(name) => name
                .parse()
                .map_err(|_| format!("unbekannte Zeitzone {name:?}"))?,
        };
        let tz_name = tz.name();
        let ohne = match a["ohne_bestaetigung"].as_str().unwrap_or("uebernehmen") {
            "uebernehmen" => false,
            "ueberspringen" => true,
            v => {
                return Err(format!(
                    "ohne_bestaetigung: uebernehmen oder ueberspringen, nicht {v:?}"
                ));
            }
        };
        let mut gelesen = vec![];
        let mut fingerabdruck = format!("{tz_name}\n{ohne}\nnewsletter:{ziel}\n");
        for (feld, art) in [
            ("angemeldet", Art::Angemeldet),
            ("abgemeldet", Art::Abgemeldet),
            ("bereinigt", Art::Bereinigt),
        ] {
            let Some(name) = a[feld].as_str() else {
                continue;
            };
            let pfad = im_ordner(ordner, name)?;
            let daten = std::fs::read(&pfad).map_err(|e| format!("{name}: {e}"))?;
            fingerabdruck.push_str(&format!(
                "{feld}:{name}:{}\n",
                crate::util::sha256_hex(&daten)
            ));
            gelesen.push(import::lesen(art, name, &daten, tz)?);
            import::check_row_total(name, &gelesen)?;
        }
        if gelesen.is_empty() {
            return Err(
                "mindestens eine Datei nötig (angemeldet, abgemeldet oder bereinigt)".into(),
            );
        }
        let code = versand::code(&crate::util::sha256_hex(fingerabdruck.as_bytes()));
        let ausfuehren = match a["ausfuehren_code"].as_str() {
            None => false,
            Some(c) if c.trim() == code => true,
            Some(_) => {
                return Err(
                    "Der ausfuehren_code passt nicht zu einem Probelauf mit genau diesen \
                            Dateien und Einstellungen. Erst den Probelauf wiederholen."
                        .into(),
                );
            }
        };
        let opt = Optionen {
            einwilligung_version: import::SOURCE.into(),
            ohne_bestaetigung_ueberspringen: ohne,
            ausfuehren,
            umfang: umfang.clone(),
            ziel: Some(ziel),
            tags: import::TagRights::of(z),
        };
        let (doubts, unchecked) =
            import::domain_doubts(&self.installation.address_check, &gelesen).await;
        let mut b = import::importieren(&self.store, gelesen, &opt, chrono::Utc::now())
            .await
            .map_err(|e| e.to_string())?;
        b.domain_doubts = doubts;
        b.domains_unchecked = unchecked;
        let mut text = b.text();
        let mut daten = serde_json::to_value(&b).map_err(|e| e.to_string())?;
        if !ausfuehren {
            text.push_str(&format!(
                "\nZum Speichern nach Zustimmung der Person erneut aufrufen mit ausfuehren_code {code}."
            ));
            daten["ausfuehren_code"] = json!(code);
        }
        Ok((text, daten))
    }
}

/// Path of a file that is safely inside the folder (no absolute paths, no `..` out of it).
fn im_ordner(ordner: &Path, name: &str) -> Result<PathBuf, String> {
    let basis = ordner
        .canonicalize()
        .map_err(|e| format!("Import-Ordner: {e}"))?;
    let pfad = basis
        .join(name)
        .canonicalize()
        .map_err(|e| format!("{name}: {e}"))?;
    if !pfad.starts_with(&basis) || !pfad.is_file() {
        return Err(format!("{name}: nur Dateien im Import-Ordner sind erlaubt"));
    }
    Ok(pfad)
}

/// Time from the database (UTC) in German time, as the person expects it.
fn zeit_de(utc: chrono::NaiveDateTime) -> String {
    german_time(utc.and_utc())
        .format("%d.%m.%Y, %H:%M Uhr")
        .to_string()
}

/// `send_at` of a call: absent or null = now.
fn send_time(a: &Value) -> Result<Option<chrono::DateTime<chrono::Utc>>, String> {
    match &a["send_at"] {
        Value::Null => Ok(None),
        v => v
            .as_str()
            .and_then(crate::german_time::parse_send_time)
            .map(Some)
            .ok_or_else(|| {
                v.as_str()
                    .and_then(crate::german_time::skipped_send_time)
                    .unwrap_or_else(|| "send_at ist keine Zeit; Beispiel: 2026-12-28T08:00.".into())
            }),
    }
}

/// The assistant may read the data instead of the text, where a time without an offset passes for German time:
/// every timestamp field of an answer goes out on the German clock, with its offset. Only fields named like a
/// time are touched, so that a subject or a note that looks like one stays as written.
fn german_stamps(value: &mut Value) {
    match value {
        Value::Array(rows) => rows.iter_mut().for_each(german_stamps),
        Value::Object(fields) => {
            for (key, v) in fields {
                let time = key.ends_with("_at")
                    || key.ends_with("_until")
                    || [
                        "at",
                        "angelegt",
                        "zuletzt",
                        "bis",
                        "letzte_anmeldung",
                        "bestaetigt",
                        "last_seen",
                    ]
                    .contains(&key.as_str());
                match v.as_str().filter(|_| time).and_then(utc_stamp) {
                    Some(at) => *v = json!(german_time(at).to_rfc3339()),
                    None => german_stamps(v),
                }
            }
        }
        _ => {}
    }
}

/// A timestamp as answers carry it: with offset, or without one as stored (UTC).
fn utc_stamp(s: &str) -> Option<chrono::DateTime<chrono::Utc>> {
    if let Ok(at) = chrono::DateTime::parse_from_rfc3339(s) {
        return Some(at.to_utc());
    }
    s.replacen(' ', "T", 1)
        .parse::<chrono::NaiveDateTime>()
        .ok()
        .map(|at| at.and_utc())
}

/// Numbers of a report in one sentence.
fn zahlen(r: &versand::Report) -> String {
    let pause = r
        .pause_note
        .map(|n| format!(" Angehalten: {n}"))
        .unwrap_or_default();
    if r.total == 0 {
        return "Noch nichts verschickt.".into();
    }
    format!(
        "Gesendet: {} von {}, wartend {}, übersprungen (inzwischen abgemeldet) {}, nicht erreichbar {}.{pause}",
        r.sent,
        r.total,
        r.pending,
        r.skipped,
        r.failed_count()
    )
}

/// The simple statistics: how many the newsletter reached, in sentences; never which addresses failed or why.
/// Warnings that need someone stay.
fn simple_report(
    r: &versand::Report,
    c: &versand::Campaign,
    unsubscribed: u64,
    now: chrono::DateTime<chrono::Utc>,
) -> (String, Value) {
    let failed = r.failed_count();
    let mut t = format!("Newsletter {}: {}.", c.id, c.state_phrase(now));
    if r.sent == 1 {
        t.push_str(" 1 Person hat den Newsletter bekommen.");
    } else {
        t.push_str(&format!(
            " {} Personen haben den Newsletter bekommen.",
            r.sent
        ));
    }
    if r.pending > 0 {
        t.push_str(&format!(" Noch offen: {}.", r.pending));
    }
    // A broken connection leaves open whether the mail arrived; that is said, not counted as missed.
    let unclear = r.failed_in(versand::FailureGroup::Unclear).len() as u64;
    let missed = failed - unclear;
    let noun = |n: u64| if n == 1 { "Adresse" } else { "Adressen" };
    if missed > 0 {
        t.push_str(&format!(" Bei {missed} {} kam er nicht an", noun(missed)));
        if unclear > 0 {
            t.push_str(&format!(", bei {unclear} ist das unklar"));
        }
        t.push('.');
    } else if unclear > 0 {
        t.push_str(&format!(
            " Bei {unclear} {} ist unklar, ob er ankam.",
            noun(unclear)
        ));
    }
    if unsubscribed == 1 {
        t.push_str(" 1 Person hat sich danach abgemeldet.");
    } else if unsubscribed > 1 {
        t.push_str(&format!(
            " {unsubscribed} Personen haben sich danach abgemeldet."
        ));
    }
    if let Some(note) = &r.pause_note {
        t.push_str(&format!(" Angehalten: {note}"));
    }
    if let Some(outage) = &r.outage {
        t.push_str(&format!(" Der Versand stockt. {outage}"));
    }
    if let Some(waiting) = &r.wartet {
        t.push_str(&format!(" Der Versand wartet. {waiting}"));
    }
    if r.release_pending {
        t.push_str(" Zum Fortsetzen erst eine neue Test-Mail senden.");
    }
    let data = json!({
        "level": StatisticsLevel::Simple.key(), "status": r.status, "total": r.total, "sent": r.sent,
        "pending": r.pending, "skipped": r.skipped, "failed_count": failed, "unsubscribed": unsubscribed,
        "scheduled_at": c.planned(now), "tags": tag_names(c), "tag_match": tag_match(c),
    });
    (t, data)
}

fn nicht_da(id: u64) -> String {
    format!("Newsletter {id} gibt es nicht. Die vorhandenen zeigt das Werkzeug campaign_list.")
}

/// Error text of the database layer with an understandable „nicht gefunden“.
fn meldung(e: crate::store::StoreError, id: u64) -> String {
    match e {
        crate::store::StoreError::NotFound => nicht_da(id),
        e => e.to_string(),
    }
}

/// The shared image rule with the hint for the assistant.
fn fotos_pruefen(html: &str, public_url: &str) -> Result<(), String> {
    if crate::media::images_allowed(html, public_url) {
        return Ok(());
    }
    Err(format!(
        "{} Ein Foto aus dem Chat übernimmt foto_uebernehmen; sonst bitte um einen Link oder lass das Foto weg.",
        crate::media::IMAGE_RULE_MESSAGE
    ))
}

fn fehler(id: Value, code: i64, text: &str) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": text}})
}

fn wahrheit(a: &Value, feld: &str) -> Result<Option<bool>, String> {
    match &a[feld] {
        Value::Null => Ok(None),
        Value::Bool(b) => Ok(Some(*b)),
        _ => Err(format!("{feld} muss true oder false sein")),
    }
}

fn text<'a>(a: &'a Value, feld: &str) -> Result<&'a str, String> {
    a[feld].as_str().ok_or_else(|| format!("{feld} fehlt"))
}

fn nummer(a: &Value, feld: &str) -> Result<u64, String> {
    a[feld]
        .as_u64()
        .ok_or_else(|| format!("{feld} fehlt oder ist keine Zahl"))
}

fn tag_names(c: &versand::Campaign) -> Value {
    c.tags
        .iter()
        .map(|t| json!(t.name.as_deref().unwrap_or("(gelöscht)")))
        .collect()
}

fn tag_match(c: &versand::Campaign) -> Value {
    let set = c.tag_set();
    match c.tag_id {
        None => Value::Null,
        Some(_) if set.all.len() > 1 && set.is_plain() => json!("all"),
        Some(_) => json!("any"),
    }
}

/// The names of the tags in one bucket of the draft.
fn bucket_names(c: &versand::Campaign, bucket: &str) -> Vec<String> {
    c.tags
        .iter()
        .filter(|t| t.bucket == bucket)
        .map(|t| t.name.clone().unwrap_or_else(|| "(gelöscht)".into()))
        .collect()
}

/// Tags belong to the whole newsletter: sending to one needs the right for all newsletters.
fn tag_send_allowed(umfang: &Scope) -> Result<(), String> {
    if *umfang == Scope::All {
        Ok(())
    } else {
        Err("An einen Tag senden darf nur, wer dieses Recht für alle Newsletter hat.".into())
    }
}

/// Tool descriptions for `tools/list`.
fn werkzeuge() -> Value {
    let id = json!({"type": "integer", "description": "Nummer des Versands (aus campaign_list)"});
    let newsletter = json!({"type": "string", "description": "Name des Newsletters; nur nötig, wenn es mehrere gibt (siehe newsletters)"});
    let mut liste = json!([
        {
            "name": "entwurf_speichern",
            "title": "Entwurf speichern",
            "description": "Legt einen Entwurf an (ohne id) oder ändert ihn (mit id), auch Betreff und Text \
                            eines angehaltenen Versands. Verschickt nichts. \
                            Nach jeder Änderung ist eine neue Test-Mail nötig.",
            "inputSchema": {"type": "object", "properties": {
                "id": id,
                "betreff": {"type": "string", "description": "Betreff, eine Zeile"},
                "text": {"type": "string", "description": "Inhalt als Text; die Abmelde-Fußzeile kommt automatisch dazu, außer der Text enthält {{unsubscribe_link}}: dann gilt die eigene"},
                "html": {"type": "string", "description": "Optional: Inhalt als HTML. Fotos nur als <img src=\"https://…\"> auf ein öffentlich erreichbares Bild oder das html aus foto_uebernehmen. Nicht zusammen mit blocks"},
                "blocks": {"type": "array", "description": "Optional statt html: Bausteine wie im Baukasten der Verwaltung; das Programm baut daraus dasselbe HTML und die Textfassung. Je Baustein ein Objekt mit type: heading {text, align?}, text {text, align?} (Text mit **fett**, *kursiv*, [Link](https://…), Zeilen mit \"- \" als Liste, Leerzeile = Absatz), button {label, url, align?}, note {text}, divider, spacer {size?: small|medium|large}, image {media (Nummer aus „Medien“), embed? (true = in die Mail einbetten), link?, align?}, columns {media, embed?, text, image_right? (true = Bild rechts)} = zwei Spalten mit Bild und Text. align: left|center", "items": {"type": "object"}},
                "text_manual": {"type": "boolean", "description": "Nur mit blocks: true = text ist die eigene Textfassung; sonst entsteht sie aus den Bausteinen und text wird nicht gebraucht"},
                "tags": {"type": "array", "items": {"type": "string"}, "description": "Optional: Namen oder Kennungen von Tags (siehe tags). Dann geht der Newsletter nur an Abonnenten mit diesen Tags (gleich woher der Tag stammt). Leere Liste = wieder an alle Abonnenten; weglassen = unverändert"},
                "tag_match": {"type": "string", "enum": ["any", "all"], "description": "Nötig bei mehreren Tags: any = oder (mindestens einer der Tags), all = und (alle Tags). Die Person fragen, nicht raten"},
                "tags_all": {"type": "array", "items": {"type": "string"}, "description": "Statt tags und tag_match: Tags, die jede Person haben muss (Fach „Muss alle haben“)"},
                "tags_any": {"type": "array", "items": {"type": "string"}, "description": "Statt tags und tag_match: Tags, von denen jede Person mindestens einen haben muss (Fach „Muss mindestens einen haben“)"},
                "tags_none": {"type": "array", "items": {"type": "string"}, "description": "Statt tags und tag_match: Tags, die keine Person haben darf (Fach „Darf keinen haben“). Nur dieses Fach gefüllt = alle Abonnenten ohne diese Tags. Ein Tag steht in höchstens einem Fach"}
            }, "required": ["betreff"]},
            "annotations": {"readOnlyHint": false, "destructiveHint": false, "openWorldHint": false}
        },
        {
            "name": "draft_versions",
            "title": "Frühere Fassungen",
            "description": "Listet frühere Fassungen eines Entwurfs (neueste zuerst): Nummer, Zeit, wer gespeichert hat, \
                            Betreff und Textanfang. Mit version zusätzlich Betreff, Text und HTML dieser Fassung. Ändert \
                            nichts. Zurückholen mit draft_version_restore.",
            "inputSchema": {"type": "object", "properties": {"id": id, "version": {"type": "integer", "description": "Nummer der Fassung, deren Inhalt gelesen wird"}}, "required": ["id"]},
            "annotations": {"readOnlyHint": true, "openWorldHint": false}
        },
        {
            "name": "draft_version_restore",
            "title": "Frühere Fassung zurückholen",
            "description": "Macht eine frühere Fassung (Nummer aus draft_versions) wieder zum Inhalt des Entwurfs: Betreff, \
                            Text, HTML oder Bausteine. Der Stand davor bleibt als frühere Fassung erhalten. Danach ist \
                            eine neue Test-Mail nötig.",
            "inputSchema": {"type": "object", "properties": {
                "id": id,
                "version": {"type": "integer", "description": "Nummer der Fassung aus draft_versions"}
            }, "required": ["id", "version"]},
            "annotations": {"readOnlyHint": false, "destructiveHint": false, "openWorldHint": false}
        },
        {
            "name": "draft_text_replace",
            "title": "Textstelle im Entwurf ändern",
            "description": "Ändert eine Stelle im HTML des Entwurfs wie „Text ändern“ in der Verwaltung, auch in HTML aus \
                            einem anderen Programm: nur Text oder ein Link-Ziel, Aufbau und Gestaltung bleiben Zeichen für \
                            Zeichen. Leerzeichen und Zeilenumbrüche zählen als ein Leerzeichen. Die Stelle muss genau \
                            einmal vorkommen und darf nicht über Hervorhebungen oder Links hinweggehen; sonst wird \
                            abgelehnt. Steht derselbe Wortlaut mehrmals da, die Stelle stattdessen mit place nennen \
                            (Name aus draft_read, z. B. t3 für einen Text oder l1 für ein Link-Ziel). Die Textfassung ändert sich mit, wenn die Stelle dort wörtlich steht. \
                            Danach ist eine neue Test-Mail nötig.",
            "inputSchema": {"type": "object", "properties": {
                "id": id,
                "old": {"type": "string", "description": "Bisheriger Wortlaut, so lang wie nötig, damit er nur einmal vorkommt"},
                "place": {"type": "string", "description": "Statt old: Name der Stelle aus draft_read (places), z. B. t3 oder l1"},
                "new": {"type": "string", "description": "Neuer Wortlaut als reiner Text (HTML-Zeichen erscheinen als Text); leer löscht die Stelle"}
            }, "required": ["id", "new"]},
            "annotations": {"readOnlyHint": false, "destructiveHint": false, "openWorldHint": false}
        },
        {
            "name": "draft_read",
            "title": "Entwurf lesen",
            "description": "Liefert Betreff, Text, HTML und die Bausteine (blocks, sonst null) eines Entwurfs oder Versands. \
                            Bei HTML ohne Bausteine stehen in places alle änderbaren Stellen mit Namen (t0, t1, … für \
                            Texte, l0, … für Link-Ziele); draft_text_replace ändert eine davon mit place.",
            "inputSchema": {"type": "object", "properties": {"id": id}, "required": ["id"]},
            "annotations": {"readOnlyHint": true, "openWorldHint": false}
        },
        {
            "name": "test_mail_senden",
            "title": "Test-Mail senden",
            "description": "Schickt den Entwurf oder den angehaltenen Versand als Test-Mail an eine eingetragene Prüfadresse und nennt die Zahl \
                            der Empfänger bei Freigabe. Oben in der Test-Mail steht der Code dieser Fassung \
                            (nur dort). Geht nie an Abonnenten.",
            "inputSchema": {"type": "object", "properties": {
                "id": id,
                "adresse": {"type": "string", "description": "Eingetragene Prüfadresse; weglassen, dann geht die Test-Mail an die erste eingetragene"}
            }, "required": ["id"]},
            "annotations": {"readOnlyHint": false, "destructiveHint": false, "openWorldHint": true}
        },
        {
            "name": "freigeben",
            "title": "Newsletter an alle freigeben",
            "description": "Verschickt den Newsletter an ALLE Empfänger des Entwurfs (alle angemeldeten Kontakte oder, wenn ein \
                            Tag gewählt ist, nur dessen Personen), in Portionen im Hintergrund. \
                            Bereits verschickte Mails lassen sich nicht zurückholen; den Rest kann anhalten stoppen. \
                            Nur aufrufen, wenn die Person die Test-Mail gesehen, den Versand an alle ausdrücklich \
                            verlangt und den Code aus der Test-Mail genannt hat.",
            "inputSchema": {"type": "object", "properties": {
                "id": id,
                "freigabe_code": {"type": "string", "description": "Code, den die Person aus der letzten Test-Mail nennt"},
                "send_at": {"type": "string", "description": "Wunschzeit, z. B. 2026-12-28T08:00 (ohne Versatz: deutsche Zeit). Weglassen = sofort."}
            }, "required": ["id", "freigabe_code"]},
            "annotations": {"readOnlyHint": false, "destructiveHint": true, "idempotentHint": false, "openWorldHint": true}
        },
        {
            "name": "send_reschedule",
            "title": "Versandzeit ändern",
            "description": "Ändert die Zeit eines geplanten, noch nicht begonnenen Versands; send_at null verschickt sofort an alle. \
                            Nur auf ausdrücklichen Wunsch der Person.",
            "inputSchema": {"type": "object", "properties": {"id": id,
                "send_at": {"type": ["string", "null"], "description": "Neue Zeit, z. B. 2026-12-28T10:00 (ohne Versatz: deutsche Zeit), oder null = jetzt"}
            }, "required": ["id", "send_at"]},
            "annotations": {"readOnlyHint": false, "destructiveHint": true, "idempotentHint": true, "openWorldHint": true}
        },
        {
            "name": "send_cancel",
            "title": "Geplanten Versand abbrechen",
            "description": "Bricht einen geplanten, noch nicht begonnenen Versand ab: nichts wird verschickt, der Newsletter ist wieder ein Entwurf.",
            "inputSchema": {"type": "object", "properties": {"id": id}, "required": ["id"]},
            "annotations": {"readOnlyHint": false, "destructiveHint": false, "idempotentHint": false, "openWorldHint": false}
        },
        {
            "name": "anhalten",
            "title": "Versand anhalten",
            "description": "Hält den laufenden Versand eines freigegebenen Newsletters an. Bereits verschickte Mails \
                            bleiben verschickt, der Rest wartet bis fortsetzen.",
            "inputSchema": {"type": "object", "properties": {"id": id}, "required": ["id"]},
            "annotations": {"readOnlyHint": false, "destructiveHint": false, "idempotentHint": true, "openWorldHint": false}
        },
        {
            "name": "fortsetzen",
            "title": "Versand fortsetzen",
            "description": "Setzt einen angehaltenen Versand fort; es gehen dann wieder Mails an die übrigen Empfänger. Wurde \
                            der Text während der Pause geändert, ist vorher eine neue Test-Mail nötig und hier der \
                            Code aus dieser Mail; nur die Person nennt ihn.",
            "inputSchema": {"type": "object", "properties": {"id": id,
                "release_code": {"type": "string", "description": "Code aus der Test-Mail, nur nach einer Textänderung während der Pause"}
            }, "required": ["id"]},
            "annotations": {"readOnlyHint": false, "destructiveHint": true, "idempotentHint": true, "openWorldHint": true}
        },
        {
            "name": "send_unreached",
            "title": "An die nicht Erreichten noch einmal senden",
            "description": "Sendet einen fertig gesendeten Newsletter noch einmal, nur an die nicht Erreichten (nach \
                            einem Ausfall des Mailservers). Ohne confirm wird nichts gesendet, sondern gezeigt, wen es \
                            träfe. Die Person fragen und erst nach ihrem Ja mit confirm aufrufen. Unklare (Mail \
                            vielleicht schon angekommen) nur mit include_unclear, wenn die Person das ausdrücklich \
                            will. Nicht funktionierende Adressen nie.",
            "inputSchema": {"type": "object", "properties": {"id": id,
                "include_unclear": {"type": "boolean", "description": "Auch die Unklaren anschreiben (mögliche Doppelmail)"},
                "confirm": {"type": "integer", "description": "Zahl der Empfänger aus dem Aufruf ohne confirm, nach dem Ja der Person"}
            }, "required": ["id"]},
            "annotations": {"readOnlyHint": false, "destructiveHint": true, "idempotentHint": false, "openWorldHint": true}
        },
        {
            "name": "campaign_list",
            "title": "Newsletter auflisten",
            "description": "Die letzten 20 Newsletter mit Nummer, Betreff, Zustand und Versandzahlen, neueste zuerst. \
                            Bei Entwürfen auch Tags, Zahl der Empfänger, ob die Test-Mail zu diesem Stand verschickt ist, \
                            wann und von wem zuletzt geändert. Hilft, wenn die Nummer nicht bekannt ist. \
                            Mit Filter (wie in der Liste „Versände“): nur \
                            freigegebene Versände, höchstens 50; sentence nennt den Filter in Worten.",
            "inputSchema": {"type": "object", "properties": {
                "search": {"type": "string", "description": "Teil des Betreffs"},
                "states": {"type": "array", "items": {"type": "string", "enum": ["scheduled", "running", "paused", "done"]},
                    "description": "geplant, läuft, angehalten, fertig"},
                "tags": {"type": "array", "items": {"type": "string"}, "description": "Namen von Tags (siehe tags)"},
                "sent_from": {"type": "string", "description": "JJJJ-MM-TT, Versanddatum ab diesem Tag"},
                "sent_to": {"type": "string", "description": "JJJJ-MM-TT, Versanddatum bis zu diesem Tag"}
            }},
            "annotations": {"readOnlyHint": true, "openWorldHint": false}
        },
        {
            "name": "bericht",
            "title": "Versandbericht",
            "description": "Stand des Versands: gesendet, wartend, übersprungen und nicht erreichbare Adressen mit Grund; \
                            bei einem Entwurf die Zahl der Empfänger bei Freigabe. Personen mit den Statistiken „Einfach“ \
                            bekommen Zahlen in Sätzen, ohne Adressen und Gründe.",
            "inputSchema": {"type": "object", "properties": {"id": id}, "required": ["id"]},
            "annotations": {"readOnlyHint": true, "openWorldHint": false}
        },
        {
            "name": "check_draft",
            "title": "Entwurf prüfen: Empfänger und Spam-Einschätzung",
            "description": "Nennt, an wie viele Adressen der gespeicherte Entwurf bei Freigabe geht (dieselbe Zahl wie beim \
                            Versand), wer nicht dabei ist und warum, und bei Leserecht für Empfänger eine kleine \
                            Stichprobe (audience). Prüft den Entwurf außerdem mit eigenen Regeln im Programm auf Merkmale, die nach \
                            Werbemüll aussehen (Links, Betreff, Bilder, Absender), und nennt je Hinweis die Stelle. \
                            Verschickt nichts, ruft keine Links auf und gibt nichts an fremde Dienste.",
            "inputSchema": {"type": "object", "properties": {"id": id}, "required": ["id"]},
            "annotations": {"readOnlyHint": true, "openWorldHint": false}
        },
        {
            "name": "foto_uebernehmen",
            "title": "Foto aus dem Chat übernehmen",
            "description": "Übernimmt ein Foto, das die Person im Chat geschickt hat, für den Newsletter: lädt es über \
                            den Download-Link des Anhangs, dreht und verkleinert es auf Mailbreite, entfernt \
                            Aufnahmeort und Gerätedaten und liefert ein fertiges <img> (html) für entwurf_speichern. \
                            Verschickt nichts.",
            "inputSchema": {"type": "object", "properties": {
                "link": {"type": "string", "description": "Download-Link des Fotos aus dem Chat (Anhang)"},
                "beschreibung": {"type": "string", "description": "Ein Satz, was auf dem Foto zu sehen ist (Alternativtext, höchstens 300 Zeichen)"}
            }, "required": ["link", "beschreibung"]},
            "annotations": {"readOnlyHint": false, "destructiveHint": false, "idempotentHint": false, "openWorldHint": true}
        },
        {
            "name": "import_mailchimp",
            "title": "Kontakte aus Mailchimp importieren",
            "description": "Gleicht Mailchimp-Exportdateien aus dem Import-Ordner mit den Kontakten ab, \
                            samt Tags (Spalte TAGS; sie zählen beim Versand an Tags). Ohne \
                            ausfuehren_code ein Probelauf (speichert nichts) mit Bericht und Code. Speichern nur \
                            nach Zustimmung der Person mit dem Code des Probelaufs. Verschickt nie Mails.",
            "inputSchema": {"type": "object", "properties": {
                "angemeldet": {"type": "string", "description": "Dateiname der Angemeldeten im Import-Ordner"},
                "abgemeldet": {"type": "string", "description": "Dateiname der Abgemeldeten"},
                "bereinigt": {"type": "string", "description": "Dateiname der Bereinigten"},
                "zeitzone": {"type": "string", "description": "Zeitzone der Zeitangaben, z. B. Europe/Berlin (Standard Europe/Berlin)"},
                "ohne_bestaetigung": {"type": "string", "enum": ["uebernehmen", "ueberspringen"],
                                      "description": "Angemeldete ohne Bestätigungszeit (Standard uebernehmen)"},
                "ausfuehren_code": {"type": "string", "description": "Code aus dem Probelauf; nur dann wird gespeichert"}
            }},
            "annotations": {"readOnlyHint": false, "destructiveHint": false, "idempotentHint": true, "openWorldHint": false}
        },
        {
            "name": "newsletter_aendern",
            "title": "Newsletter ändern: Name, Kennung, Bestätigungs-Mail",
            "description": "Ändert den Namen oder die Kennung (Kurzname in Adressen und im Chat) eines Newsletters \
                            oder ob sein Anmeldeformular eine Bestätigungs-Mail verschickt. Nur auf ausdrücklichen Wunsch \
                            der Person.",
            "inputSchema": {"type": "object", "properties": {
                "name": {"type": "string", "description": "Neuer Name (höchstens 200 Zeichen)"},
                "kennung": {"type": "string", "description": "Neue Kennung: Kleinbuchstaben, Ziffern, Bindestriche (höchstens 40)"},
                "bestaetigungsmail": {"type": "boolean", "description": "true (Vorgabe): Neue Anmeldungen bestätigen per Klick in einer Mail. false: sie gelten sofort, ohne Mail; Abgemeldete bekommen weiterhin die Bestätigungs-Mail"},
                "confirmation_code": {"type": "string", "description": "Code aus der Rückfrage, erst nach dem Ja der Person (nur beim Abschalten der Bestätigungs-Mail)"}
            }},
            "annotations": {"readOnlyHint": false, "destructiveHint": false, "idempotentHint": true, "openWorldHint": false}
        }
    ]);
    for w in liste.as_array_mut().into_iter().flatten() {
        w["inputSchema"]["properties"]["newsletter"] = newsletter.clone();
    }
    if let Some(l) = liste.as_array_mut() {
        for mut w in tags::werkzeuge().into_iter().chain(groups::tools()) {
            w["inputSchema"]["properties"]["newsletter"] = newsletter.clone();
            l.push(w);
        }
        l.push(contacts::tool());
        l.extend(saved_views::tools());
        l.push(overview::tool());
        l.push(overview_layout::tool());
        l.extend(contacts::note_tools());
        l.push(contacts::delete_tool());
        l.extend(deletion_periods::tools());
        l.push(contacts::resubscribe_tool());
        l.extend(contacts::address_tools());
        l.push(audit::tool());
        l.extend(media::tools());
        l.extend(assign::tools());
        l.extend(people::tools());
        l.extend(customers::tools());
        l.extend(convert::tools());
        l.extend(newsletter_groups::tools());
        for mut w in templates::tools() {
            w["inputSchema"]["properties"]["newsletter"] = newsletter.clone();
            l.push(w);
        }
        l.extend(ai_assist::tools());
        l.extend(signup_protection::tools());
        l.extend(mail_servers::tools());
        l.extend(admin_branding::tools());
        l.extend(senders::tools());
        l.extend(domains::tools());
        l.extend(signup_mails::tools());
        l.extend(form_templates::tools());
        l.push(json!({
            "name": "newsletter_link_check",
            "title": "Adresse in E-Mails prüfen",
            "description": "Prüft, ob die Adresse, über die die Links in den Mails eines Newsletters laufen, gerade funktioniert. Die Adresse eines Formulars ändert optin_way_link_address, die des Newsletters link_address_set.",
            "inputSchema": {"type": "object", "properties": {
                "newsletter": newsletter
            }},
            "annotations": {"readOnlyHint": true, "openWorldHint": true}
        }));
        l.push(json!({
            "name": "newsletters",
            "title": "Newsletter auflisten",
            "description": "Für welche Newsletter (Absender mit eigenen Empfängern, Mailserver und Anmeldeseite) du arbeiten kannst.",
            "inputSchema": {"type": "object", "properties": {}},
            "annotations": {"readOnlyHint": true, "openWorldHint": false}
        }));
    }
    liste
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_instructions_tell_the_truth_about_tags() {
        // A tag is a filter on subscribers, and a signup through a form with a tag is a subscription.
        assert!(!super::ANLEITUNG.contains("ohne Abo selbst"));
        assert!(super::ANLEITUNG.contains("Ein Formular mit Tag meldet zum Newsletter an"));
    }

    #[test]
    fn zeit_in_deutscher_zeit_mit_sommer_und_winterzeit() {
        let t = |s| chrono::NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M").unwrap();
        assert_eq!(
            super::zeit_de(t("2026-12-03 22:02")),
            "03.12.2026, 23:02 Uhr"
        );
        assert_eq!(
            super::zeit_de(t("2026-07-01 10:00")),
            "01.07.2026, 12:00 Uhr"
        );
    }
}
