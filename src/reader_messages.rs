//! The messages a reader gets from the forms and the bot check, in the words of the newsletter (card 7B2A7130).
//!
//! The handlers answer with the program's words from [`ALL`]; [`layer`] puts the newsletter's own words in their place,
//! so no answer can be forgotten. Which newsletter it is says whoever resolves it during the request ([`note`]). Words
//! that a form shows by itself, without an answer, travel with the form ([`Own::text`]).

use crate::store::{Store, StoreError};
use crate::web::St;
use axum::body::Body;
use axum::extract::{Request, State};
use axum::http::header;
use axum::middleware::Next;
use axum::response::Response;
use chrono::{DateTime, Utc};
use serde_json::{Value, json};
use std::cell::Cell;
use std::collections::HashMap;

pub const MAX_LENGTH: usize = 500;

/// One message: its key, when a reader sees it and the program's own words. `{{domain}}` stands for the domain of the
/// address that was typed.
pub struct Message {
    pub key: &'static str,
    pub label: &'static str,
    pub usual: &'static str,
    /// The form shows it by itself; on websites with copied code the code has to be copied again after a change.
    pub in_form: bool,
}

const fn server(key: &'static str, label: &'static str, usual: &'static str) -> Message {
    Message {
        key,
        label,
        usual,
        in_form: false,
    }
}

const fn form(key: &'static str, label: &'static str, usual: &'static str) -> Message {
    Message {
        key,
        label,
        usual,
        in_form: true,
    }
}

const DOMAIN: &str = "{{domain}}";

pub const ALL: [Message; 27] = [
    form(
        "email_missing",
        "Das Feld für die E-Mail-Adresse ist leer",
        "Bitte geben Sie Ihre E-Mail-Adresse ein.",
    ),
    form(
        "email_check",
        "Die Adresse sieht im Feld nicht richtig aus",
        "Bitte prüfen Sie Ihre E-Mail-Adresse.",
    ),
    form(
        "checkbox_missing",
        "Das Häkchen fehlt",
        "Bitte setzen Sie das Häkchen.",
    ),
    form(
        "not_sent",
        "Das Absenden hat nicht geklappt",
        "Das hat nicht geklappt. Bitte versuchen Sie es später noch einmal.",
    ),
    form(
        "thanks_pending",
        "Abgeschickt, die Bestätigungs-Mail ist unterwegs",
        "Danke! Bitte schauen Sie in Ihr Postfach.",
    ),
    form(
        "thanks_immediate",
        "Abgeschickt und sofort eingetragen",
        "Danke, Sie sind eingetragen.",
    ),
    form(
        "code_loading",
        "Im Website-Code, bis das Formular da ist",
        crate::ways::LOADING_TEXT,
    ),
    form(
        "code_signup_link",
        "Im Website-Code, Link zur Anmeldeseite",
        crate::ways::SIGNUP_LINK_TEXT,
    ),
    server(
        "invalid_email",
        "Die Adresse ist keine gültige E-Mail-Adresse",
        "Bitte geben Sie eine gültige E-Mail-Adresse ein, zum Beispiel name@example.org.",
    ),
    server(
        "domain_unknown",
        "Die Domain der Adresse gibt es nicht",
        "Die Domain {{domain}} gibt es nicht. Bitte die Schreibweise prüfen.",
    ),
    server(
        "domain_no_mail",
        "Die Domain der Adresse nimmt keine Mails an",
        "Die Domain {{domain}} nimmt keine E-Mails an.",
    ),
    server(
        "newsletter_missing",
        "Kein Newsletter angekreuzt",
        "Bitte wählen Sie mindestens einen Newsletter.",
    ),
    server(
        "newsletter_unavailable",
        "Der Newsletter steht nicht mehr zur Wahl",
        "Dieser Newsletter steht nicht zur Auswahl. Bitte laden Sie die Seite neu.",
    ),
    server(
        "consent_missing",
        "Anmeldung ohne Häkchen",
        "Bitte bestätigen Sie mit dem Häkchen, dass Sie den Newsletter erhalten möchten.",
    ),
    server(
        "consent_missing_tag",
        "Vormerkung ohne Häkchen",
        "Bitte bestätigen Sie die Einwilligung mit dem Häkchen.",
    ),
    server(
        "consent_changed",
        "Der Einwilligungstext wurde inzwischen geändert",
        "Der Text zur Einwilligung wurde gerade geändert. Bitte laden Sie die Seite neu.",
    ),
    server(
        "try_again",
        "Die Eingabe ließ sich nicht annehmen",
        "Bitte versuchen Sie es noch einmal.",
    ),
    server(
        "protection_reload",
        "Bot-Prüfung nicht bestanden, Seite neu laden",
        "Die Sicherheitsprüfung hat nicht geklappt. Bitte laden Sie die Seite neu und versuchen Sie es noch einmal.",
    ),
    server(
        "protection_retry",
        "Bot-Prüfung nicht bestanden, noch einmal versuchen",
        "Die Sicherheitsprüfung hat nicht geklappt. Bitte versuchen Sie es noch einmal.",
    ),
    server(
        "too_many_requests",
        "Zu viele Anfragen von einem Anschluss",
        "Zu viele Anfragen. Bitte warten Sie kurz.",
    ),
    server(
        "too_many_attempts",
        "Zu viele Versuche am Formular",
        "Zu viele Versuche. Bitte warten Sie kurz.",
    ),
    server(
        "mails_exhausted",
        "Zu viele Anmeldungen in einer Stunde",
        "Zurzeit gehen zu viele Anmeldungen ein. Bitte versuchen Sie es in einer Stunde noch einmal.",
    ),
    server(
        "signup_down",
        "Anmelden geht wegen einer Störung nicht",
        "Die Anmeldung ist gerade nicht möglich. Bitte versuchen Sie es später noch einmal.",
    ),
    server(
        "preregister_down",
        "Vormerken geht wegen einer Störung nicht",
        "Das Vormerken ist gerade nicht möglich. Bitte versuchen Sie es später noch einmal.",
    ),
    server(
        "paused",
        "Die Anmeldung ist zurzeit angehalten",
        "Eine Anmeldung ist zurzeit nicht möglich. Bitte versuchen Sie es später noch einmal.",
    ),
    server(
        "form_unavailable",
        "Das Formular ist abgeschaltet",
        "Dieses Formular ist nicht verfügbar.",
    ),
    server(
        "form_in_test",
        "Das Formular ist noch im Test",
        "Dieses Formular ist noch im Test. Eine Anmeldung für alle ist noch nicht möglich.",
    ),
];

pub fn by_key(key: &str) -> Option<&'static Message> {
    ALL.iter().find(|m| m.key == key)
}

/// The newsletter's own words, by key. Empty: nothing was changed.
#[derive(Debug, Clone, Default)]
pub struct Own(HashMap<String, String>);

impl Own {
    /// The own words for `key`, if somebody wrote some.
    pub fn changed(&self, key: &str) -> Option<&str> {
        self.0.get(key).map(String::as_str)
    }

    /// What a reader gets for `key`.
    pub fn text<'a>(&'a self, key: &str) -> &'a str {
        self.changed(key)
            .unwrap_or_else(|| by_key(key).map_or("", |m| m.usual))
    }

    /// `said` is a message of the program: the own words for it.
    fn replacement(&self, said: &str) -> Option<String> {
        // The lines of the website code are no answers; a button may well carry the same words.
        ALL.iter()
            .filter(|m| !m.key.starts_with("code_"))
            .find_map(|m| {
                let own = self.changed(m.key)?;
                match m.usual.split_once(DOMAIN) {
                    None => (said == m.usual).then(|| own.to_string()),
                    Some((before, after)) => said
                        .strip_prefix(before)?
                        .strip_suffix(after)
                        .map(|domain| own.replace(DOMAIN, domain)),
                }
            })
    }

    /// Puts the own words into every text of an answer. An accepted entry also carries the thanks for the form.
    pub fn apply(&self, answer: &mut Value) {
        if self.0.is_empty() {
            return;
        }
        if answer["ok"] == true
            && let Some(immediate) = answer["immediate"].as_bool()
        {
            let key = if immediate {
                "thanks_immediate"
            } else {
                "thanks_pending"
            };
            if let Some(own) = self.changed(key) {
                answer["thanks"] = json!(own);
            }
        }
        self.walk(answer);
    }

    fn walk(&self, v: &mut Value) {
        match v {
            Value::String(s) => {
                if let Some(own) = self.replacement(s) {
                    *s = own;
                } else if s.contains("<form ") {
                    *s = self.mark_forms(s);
                }
            }
            Value::Array(l) => l.iter_mut().for_each(|x| self.walk(x)),
            Value::Object(o) => o.values_mut().for_each(|x| self.walk(x)),
            _ => {}
        }
    }

    /// The attributes a form carries for the words it shows by itself.
    fn attributes(&self) -> String {
        [
            ("email_missing", "data-nl-email-missing"),
            ("email_check", "data-nl-email-check"),
            ("checkbox_missing", "data-nl-checkbox-missing"),
            ("not_sent", "data-nl-not-sent"),
        ]
        .iter()
        .filter_map(|(key, name)| {
            let own = crate::util::html_escape(self.changed(key)?);
            Some(format!(" {name}=\"{own}\""))
        })
        .collect()
    }

    /// Gives every form in `html` the own words it shows by itself.
    fn mark_forms(&self, html: &str) -> String {
        const FORM: &str = "<form class=\"nl-form\"";
        let attributes = self.attributes();
        if attributes.is_empty() {
            return html.to_string();
        }
        html.replace(FORM, &format!("{FORM}{attributes}"))
    }

    /// The embed code of a form with the own words in it. The code on a website is a copy: after a change of these
    /// words it has to be copied again.
    pub fn in_code(&self, code: &str) -> String {
        let mut code = self.mark_forms(code);
        // The lines a form with fields from the system shows until it has loaded.
        for (key, before, after) in [("code_loading", "", ""), ("code_signup_link", ">", "</a>")] {
            if let (Some(own), Some(m)) = (self.changed(key), by_key(key)) {
                let own = crate::util::html_escape(own);
                let usual = format!("{before}{}{after}", m.usual);
                code = code.replace(&usual, &format!("{before}{own}{after}"));
            }
        }
        // The PHP code answers by itself.
        if code.starts_with("<?php") {
            use crate::ways::{IMMEDIATE_TEXT, PENDING_TEXT, RETRY_TEXT};
            for (key, usual) in [
                ("thanks_immediate", IMMEDIATE_TEXT),
                ("thanks_pending", PENDING_TEXT),
                ("not_sent", RETRY_TEXT),
            ] {
                if let Some(own) = self.changed(key) {
                    let own = own.replace('\\', "\\\\").replace('\'', "\\'");
                    code = code.replace(&format!("'{usual}'"), &format!("'{own}'"));
                }
            }
        }
        code
    }

    /// The own words of the form's messages, for the reader app and the forms.
    pub fn in_form(&self) -> HashMap<&'static str, &str> {
        ALL.iter()
            .filter(|m| m.in_form)
            .filter_map(|m| Some((m.key, self.changed(m.key)?)))
            .collect()
    }
}

impl Store {
    /// The own words of this customer.
    pub async fn reader_messages(&self) -> Result<Own, StoreError> {
        let rows: Vec<(String, String)> =
            sqlx::query_as("SELECT msg_key, text FROM reader_messages WHERE mandant_id = ?")
                .bind(self.mandant())
                .fetch_all(self.pool())
                .await?;
        Ok(Own(rows.into_iter().collect()))
    }

    /// Stores own words; empty or the program's words remove them.
    pub async fn save_reader_message(
        &self,
        key: &str,
        text: &str,
        by: &str,
        now: DateTime<Utc>,
    ) -> Result<(), StoreError> {
        let message = by_key(key).ok_or(StoreError::NotFound)?;
        let text = text.trim();
        if text.chars().count() > MAX_LENGTH {
            return Err(StoreError::State(format!(
                "Die Meldung darf höchstens {MAX_LENGTH} Zeichen lang sein."
            )));
        }
        if text.contains(['<', '>', '\n']) {
            return Err(StoreError::State(
                "Die Meldung ist eine Zeile Text, ohne < und >.".into(),
            ));
        }
        if text.is_empty() || text == message.usual {
            sqlx::query("DELETE FROM reader_messages WHERE mandant_id = ? AND msg_key = ?")
                .bind(self.mandant())
                .bind(key)
                .execute(self.pool())
                .await?;
        } else {
            sqlx::query(
                "INSERT INTO reader_messages (mandant_id, msg_key, text, updated_at, updated_by) \
                 VALUES (?, ?, ?, ?, ?) ON DUPLICATE KEY UPDATE text = VALUES(text), \
                 updated_at = VALUES(updated_at), updated_by = VALUES(updated_by)",
            )
            .bind(self.mandant())
            .bind(key)
            .bind(text)
            .bind(now.naive_utc())
            .bind(by)
            .execute(self.pool())
            .await?;
        }
        Ok(())
    }

    /// Every message with the program's words and the own ones, for the administration and the assistant.
    pub async fn reader_message_list(&self) -> Result<Vec<Value>, StoreError> {
        let own = self.reader_messages().await?;
        Ok(ALL
            .iter()
            .map(|m| {
                json!({"key": m.key, "label": m.label, "usual": m.usual, "text": own.changed(m.key),
                    "in_form": m.in_form})
            })
            .collect())
    }
}

tokio::task_local! {
    /// The customer the current request turned out to belong to.
    static CUSTOMER: Cell<Option<u64>>;
}

/// Says which customer the current request belongs to.
pub fn note(customer: u64) {
    let _ = CUSTOMER.try_with(|c| c.set(Some(customer)));
}

/// The customer named by the address alone, for answers that are given before anything was resolved.
async fn from_address(store: &Store, path: &str, query: Option<&str>) -> Option<u64> {
    if let Some(id) = path
        .strip_prefix("/api/ways/")
        .and_then(|p| p.split('/').next())
    {
        return Some(store.way_public(id).await.ok()?.0);
    }
    let token = query?.split('&').find_map(|p| p.strip_prefix("token="))?;
    crate::link_address::token_customer(store, token)
        .await
        .ok()?
}

/// Puts the newsletter's own words into the JSON answers to readers.
pub(crate) async fn layer(State(a): St, req: Request, next: Next) -> Response {
    let path = req.uri().path().to_string();
    let query = req.uri().query().map(str::to_string);
    if ["/admin", "/mcp", "/oauth"]
        .iter()
        .any(|p| path.starts_with(p))
    {
        return next.run(req).await;
    }
    let host = req
        .extensions()
        .get::<crate::link_address::CustomerHost>()
        .map(|c| c.mandant);
    let (response, noted) = CUSTOMER
        .scope(Cell::new(None), async {
            let r = next.run(req).await;
            (r, CUSTOMER.with(Cell::get))
        })
        .await;
    let is_json = response
        .headers()
        .get(header::CONTENT_TYPE)
        .is_some_and(|t| t.as_bytes().starts_with(b"application/json"));
    if !is_json {
        return response;
    }
    let customer = match noted.or(host) {
        Some(id) => id,
        None => from_address(&a.o.store, &path, query.as_deref())
            .await
            .unwrap_or(crate::mailserver::MANDANT),
    };
    let own = match a.o.store.fuer(customer).reader_messages().await {
        Ok(own) if !own.0.is_empty() => own,
        Ok(_) => return response,
        Err(e) => {
            tracing::error!("Read own messages: {e}");
            return response;
        }
    };
    let (mut parts, body) = response.into_parts();
    let Ok(bytes) = axum::body::to_bytes(body, 1 << 20).await else {
        return Response::from_parts(parts, Body::empty());
    };
    let Ok(mut answer) = serde_json::from_slice::<Value>(&bytes) else {
        return Response::from_parts(parts, Body::from(bytes));
    };
    own.apply(&mut answer);
    parts.headers.remove(header::CONTENT_LENGTH);
    Response::from_parts(parts, Body::from(answer.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn choosing_a_newsletter_and_the_lines_of_the_website_code_are_changed_too() {
        let own = Own(HashMap::from([
            (
                "newsletter_missing".into(),
                "Bitte kreuzen Sie etwas an.".into(),
            ),
            ("code_loading".into(), "Moment <bitte>".into()),
            ("code_signup_link".into(), "Hier eintragen".into()),
        ]));
        let mut answer = json!({"fehler": "Bitte wählen Sie mindestens einen Newsletter."});
        own.apply(&mut answer);
        assert_eq!(answer["fehler"], "Bitte kreuzen Sie etwas an.");
        let code = own.in_code("<a href=\"x\">Zum Newsletter anmelden</a>");
        assert_eq!(code, "<a href=\"x\">Hier eintragen</a>");
        let code = own.in_code(
            "<p>Das Anmeldeformular wird geladen. Erscheint es nicht, laden Sie die Seite bitte neu.</p>",
        );
        assert_eq!(code, "<p>Moment &lt;bitte&gt;</p>");
        // The line of the code is not a message of an answer: a button with the same words stays.
        let mut answer = json!({"button": "Zum Newsletter anmelden"});
        own.apply(&mut answer);
        assert_eq!(answer["button"], "Zum Newsletter anmelden");
    }

    #[test]
    fn own_words_replace_the_usual_ones_also_around_a_domain() {
        let own = Own(HashMap::from([
            ("domain_unknown".into(), "{{domain}}? Gibt es nicht.".into()),
            ("thanks_pending".into(), "Fast geschafft.".into()),
        ]));
        let mut answer = json!({"message": "Die Domain example.test gibt es nicht. Bitte die Schreibweise prüfen.",
            "field": "email"});
        own.apply(&mut answer);
        assert_eq!(answer["message"], "example.test? Gibt es nicht.");
        let mut answer = json!({"ok": true, "immediate": false, "ergebnis": "danke"});
        own.apply(&mut answer);
        assert_eq!(answer["thanks"], "Fast geschafft.");
        assert_eq!(answer["ergebnis"], "danke");
    }

    #[test]
    fn keys_are_unique() {
        let keys: std::collections::HashSet<_> = ALL.iter().map(|m| m.key).collect();
        assert_eq!(keys.len(), ALL.len());
    }
}
