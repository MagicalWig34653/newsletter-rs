//! A prompt before every mail that an action in the administration triggers (card C7D02F07).
//!
//! The first click (without the header `X-Mail-Bestaetigt: ja`) does nothing: the response is `428` with the
//! details of the mail (recipient, subject, sender, validity), which the UI shows in one shared dialog. Only
//! „Ja, senden“ sends the same request again with the header. A double click still runs the action only once:
//! the same action of the same person counts as done while it is running and for three seconds afterwards.
//!
//! Not affected are mails without an action in the administration (signup on the website, unsubscribe link,
//! account lock, send report) and the self-requested link on the login page.

use crate::mailserver::Mailserver;
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// Header with which the UI answers the prompt after „Ja, senden“.
pub const HEADER: &str = "x-mail-bestaetigt";

/// How long the same action counts as done after a click (double click, request sent twice).
const ONCE_WINDOW: Duration = Duration::from_secs(3);

/// What the prompt says about the mail.
pub struct MailPrompt {
    /// Kind of mail in one or two words („Einladung“, „Test-Mail“), for heading and text.
    pub kind: &'static str,
    /// One sentence on what the mail contains and what it is for.
    pub content: String,
    pub to: String,
    pub subject: String,
    /// „Name <address>“ of the mail server the mail goes through.
    pub sender: String,
    /// How long the link in the mail is valid; `None` without a link.
    pub valid_for: Option<String>,
    /// Addition, e.g. what happens later or what stays unchanged until confirmation.
    pub note: Option<String>,
    /// Label of the button that triggers the mail.
    pub button: &'static str,
}

impl MailPrompt {
    pub fn sender_of(ms: &Mailserver) -> String {
        format!("{} <{}>", ms.absender_name, ms.absender_adresse)
    }

    fn response(&self) -> Response {
        (
            StatusCode::PRECONDITION_REQUIRED,
            [("cache-control", "no-store")],
            axum::Json(json!({
                "fehler": "mail_bestaetigung",
                "mail": {
                    "was": self.kind, "inhalt": self.content, "an": self.to, "betreff": self.subject,
                    "absender": self.sender, "gueltig": self.valid_for, "hinweis": self.note,
                    "knopf": self.button,
                },
            })),
        )
            .into_response()
    }
}

/// Actions that are running (`None`) or have just finished, per person, customer, kind and target.
#[derive(Default)]
pub struct Clicks(Arc<Mutex<HashMap<String, Option<Instant>>>>);

/// Holds the action while it runs; `done` keeps it for the double-click window,
/// without `done` (error, early return) it is released again.
pub struct Click {
    map: Arc<Mutex<HashMap<String, Option<Instant>>>>,
    key: String,
    keep: bool,
}

impl Click {
    pub fn done(mut self) {
        self.keep = true;
        let mut k = self.map.lock().unwrap_or_else(|e| e.into_inner());
        k.insert(self.key.clone(), Some(Instant::now()));
    }
}

impl Drop for Click {
    fn drop(&mut self) {
        if !self.keep {
            let mut k = self.map.lock().unwrap_or_else(|e| e.into_inner());
            k.remove(&self.key);
        }
    }
}

impl Clicks {
    /// Has the person answered the prompt? If not, `Err` with the prompt (`428`). If the same action has
    /// just been run, `Err` with a success response, without doing anything.
    pub fn check(
        &self,
        h: &HeaderMap,
        person: u64,
        customer: u64,
        action: &str,
        target: &str,
        prompt: impl FnOnce() -> MailPrompt,
    ) -> Result<Click, Response> {
        if !confirmed(h) {
            return Err(prompt().response());
        }
        let key = action_key(person, customer, action, target);
        let mut k = self.pending();
        if k.contains_key(&key) {
            return Err(already_sent());
        }
        k.insert(key.clone(), None);
        Ok(Click {
            map: self.0.clone(),
            key,
            keep: false,
        })
    }

    /// For the branch without a mail: if the same confirmed action has only just changed the situation (double
    /// click, the second request already reads the new state), the response is „already sent“ instead of an
    /// error. Call only after reading the situation: the first request holds its click before changing anything.
    pub fn repeated(
        &self,
        h: &HeaderMap,
        person: u64,
        customer: u64,
        action: &str,
        target: &str,
    ) -> Option<Response> {
        let key = action_key(person, customer, action, target);
        (confirmed(h) && self.pending().contains_key(&key)).then(already_sent)
    }

    /// Running actions and those of the last three seconds; older ones are dropped.
    fn pending(&self) -> MutexGuard<'_, HashMap<String, Option<Instant>>> {
        let mut k = self.0.lock().unwrap_or_else(|e| e.into_inner());
        k.retain(|_, done| done.is_none_or(|t| t.elapsed() < ONCE_WINDOW));
        k
    }
}

fn confirmed(h: &HeaderMap) -> bool {
    h.get(HEADER)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| v == "ja")
}

fn action_key(person: u64, customer: u64, action: &str, target: &str) -> String {
    format!("{person}:{customer}:{action}:{target}")
}

fn already_sent() -> Response {
    let repeated: Value = json!({"ergebnis": "schon_gesendet", "doppelt": true});
    (StatusCode::OK, axum::Json(repeated)).into_response()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An action that takes longer than the window (slow mail server) stays locked against the second click,
    /// and the window counts from its end.
    #[test]
    fn running_action_stays_locked_past_the_window() {
        let clicks = Clicks::default();
        let mut yes = HeaderMap::new();
        yes.insert(HEADER, "ja".parse().unwrap());
        let click = || clicks.check(&yes, 1, 1, "send-test", "1", || unreachable!("confirmed"));
        let Ok(first) = click() else {
            panic!("the first click runs");
        };
        std::thread::sleep(ONCE_WINDOW + Duration::from_millis(100));
        assert!(click().is_err(), "still running");
        first.done();
        assert!(click().is_err(), "just finished");
    }
}
