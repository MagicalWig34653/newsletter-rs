//! Rückfrage vor jeder Mail, die eine Aktion der Verwaltung auslöst (Karte C7D02F07).
//!
//! Der erste Klick (ohne Kopfzeile `X-Mail-Bestaetigt: ja`) bewirkt nichts: Die Antwort ist `428` mit den
//! Angaben zur Mail (an wen, Betreff, Absender, Gültigkeit), die Oberfläche zeigt sie in einem gemeinsamen
//! Dialog. Erst „Ja, senden“ schickt dieselbe Anfrage mit der Kopfzeile noch einmal. Ein doppelter Klick
//! führt trotzdem nur einmal aus: Dieselbe Aktion derselben Person gilt drei Sekunden lang als erledigt.
//!
//! Nicht betroffen sind Mails ohne Aktion in der Verwaltung (Anmeldung auf der Website, Abmelde-Link,
//! Kontosperre, Versandbericht) und der selbst angeforderte Link auf der Anmeldeseite.

use crate::mailserver::Mailserver;
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Kopfzeile, mit der die Oberfläche nach „Ja, senden“ die Rückfrage beantwortet.
pub const KOPF: &str = "x-mail-bestaetigt";

/// So lange gilt dieselbe Aktion nach einem Klick als erledigt (Doppelklick, doppelt abgeschickte Anfrage).
const EINMAL: Duration = Duration::from_secs(3);

/// Was die Rückfrage über die Mail sagt.
pub struct MailFrage {
    /// Art der Mail in zwei Worten („Einladung“, „Test-Mail“), für Überschrift und Text.
    pub was: &'static str,
    /// Ein Satz, was in der Mail steht und wozu sie dient.
    pub inhalt: String,
    pub an: String,
    pub betreff: String,
    /// „Name <adresse>“ des Mailservers, über den die Mail geht.
    pub absender: String,
    /// Wie lange der Link in der Mail gilt; ohne Link `None`.
    pub gueltig: Option<String>,
    /// Zusatz, etwa was später noch passiert oder was sich bis zur Bestätigung nicht ändert.
    pub hinweis: Option<String>,
    /// Beschriftung des Knopfs, der die Mail auslöst.
    pub knopf: &'static str,
}

impl MailFrage {
    pub fn absender_von(ms: &Mailserver) -> String {
        format!("{} <{}>", ms.absender_name, ms.absender_adresse)
    }

    fn antwort(&self) -> Response {
        (
            StatusCode::PRECONDITION_REQUIRED,
            [("cache-control", "no-store")],
            axum::Json(json!({
                "fehler": "mail_bestaetigung",
                "mail": {
                    "was": self.was, "inhalt": self.inhalt, "an": self.an, "betreff": self.betreff,
                    "absender": self.absender, "gueltig": self.gueltig, "hinweis": self.hinweis,
                    "knopf": self.knopf,
                },
            })),
        )
            .into_response()
    }
}

/// Aktionen, die gerade ausgeführt wurden oder laufen, je Person, Kunde, Art und Ziel.
#[derive(Default)]
pub struct Klicks(Arc<Mutex<HashMap<String, Instant>>>);

/// Hält die Aktion fest, solange sie läuft; `fertig` behält sie für die Doppelklick-Frist,
/// ohne `fertig` (Fehler, frühes Ende) wird sie wieder freigegeben.
pub struct Klick {
    karte: Arc<Mutex<HashMap<String, Instant>>>,
    schluessel: String,
    behalten: bool,
}

impl Klick {
    pub fn fertig(mut self) {
        self.behalten = true;
    }
}

impl Drop for Klick {
    fn drop(&mut self) {
        if !self.behalten {
            let mut k = self.karte.lock().unwrap_or_else(|e| e.into_inner());
            k.remove(&self.schluessel);
        }
    }
}

impl Klicks {
    /// Hat die Person die Rückfrage beantwortet? Sonst `Err` mit der Rückfrage (`428`). Wurde dieselbe
    /// Aktion eben schon ausgeführt, `Err` mit einer guten Antwort, ohne etwas zu tun.
    pub fn pruefen(
        &self,
        h: &HeaderMap,
        person: u64,
        mandant: u64,
        aktion: &str,
        ziel: &str,
        frage: impl FnOnce() -> MailFrage,
    ) -> Result<Klick, Response> {
        let bestaetigt = h
            .get(KOPF)
            .and_then(|v| v.to_str().ok())
            .is_some_and(|v| v == "ja");
        if !bestaetigt {
            return Err(frage().antwort());
        }
        let schluessel = format!("{person}:{mandant}:{aktion}:{ziel}");
        let jetzt = Instant::now();
        let mut k = self.0.lock().unwrap_or_else(|e| e.into_inner());
        k.retain(|_, t| jetzt.duration_since(*t) < EINMAL);
        if k.contains_key(&schluessel) {
            let doppelt: Value = json!({"ergebnis": "schon_gesendet", "doppelt": true});
            return Err((StatusCode::OK, axum::Json(doppelt)).into_response());
        }
        k.insert(schluessel.clone(), jetzt);
        Ok(Klick {
            karte: self.0.clone(),
            schluessel,
            behalten: false,
        })
    }
}
