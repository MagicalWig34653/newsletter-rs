//! Deletion periods through the assistant: the same numbers and the same yes as on the page.

use super::{Ergebnis, Server};
use crate::permissions::Scope;
use crate::retention::{self, By, Changed, Due};
use serde_json::{Value, json};

fn all_recipients(u: &Scope) -> Result<(), String> {
    if *u == Scope::All {
        Ok(())
    } else {
        Err(retention::ALL_RECIPIENTS.into())
    }
}

fn numbers(d: Due) -> String {
    format!(
        "{} nie bestätigte und {} abgemeldete Adressen",
        d.unconfirmed, d.unsubscribed
    )
}

/// The period the call names: a number of years, or `None` for off.
fn wish(a: &Value) -> Result<Option<u8>, String> {
    if a["off"].as_bool() == Some(true) {
        return Ok(None);
    }
    a["years"]
        .as_u64()
        .and_then(|y| u8::try_from(y).ok())
        .filter(|y| retention::YEARS.contains(y))
        .map(Some)
        .ok_or_else(|| "years: 1 bis 10 Jahre, oder off=true zum Ausschalten.".into())
}

impl Server {
    pub(super) async fn deletion_periods(&self, a: &Value, u: &Scope) -> Ergebnis {
        all_recipients(u)?;
        let now = chrono::Utc::now();
        let years = a["years"].as_u64().and_then(|y| u8::try_from(y).ok());
        let v = retention::overview(&self.store, years, now)
            .await
            .map_err(super::assign::message)?;
        let periods = retention::periods(&self.store)
            .await
            .map_err(super::assign::message)?;
        let state = match periods {
            Some(p) => format!(
                "Automatisches Löschen ist eingeschaltet: nie Bestätigte spätestens {} Tage nach Ablauf des Links, \
                 Abgemeldete am Ende des {}. Jahres nach der Abmeldung, frühestens ab {}.",
                retention::UNCONFIRMED_DAYS,
                p.years,
                crate::german_time::german_moment(p.from.and_utc())
            ),
            None => "Automatisches Löschen ist ausgeschaltet: Es wird nichts von selbst gelöscht."
                .into(),
        };
        let text = format!(
            "{state}\nBei {} Jahren wären heute betroffen: {} nie bestätigte und {} abgemeldete Adressen.",
            v["years"], v["due"]["unconfirmed"], v["due"]["unsubscribed"]
        );
        Ok((text, v))
    }

    pub(super) async fn deletion_periods_save(
        &self,
        a: &Value,
        u: &Scope,
        user: Option<u64>,
    ) -> Ergebnis {
        all_recipients(u)?;
        let now = chrono::Utc::now();
        let years = wish(a)?;
        let due = match years {
            Some(y) => retention::due(&self.store, y, now)
                .await
                .map_err(super::assign::message)?,
            None => Due::default(),
        };
        if let Some(y) = years
            && a["confirm"].as_bool() != Some(true)
        {
            return Ok((
                format!(
                    "Nie Bestätigte gehen spätestens {} Tage nach Ablauf des Links, Abgemeldete am Ende des {y}. Jahres nach der \
                     Abmeldung. Heute betroffen: {}; gelöscht wird frühestens in einem Tag.\nNoch nichts geändert. Zeig der \
                     Person die Zahlen und rufe erst nach ihrem Ja mit confirm=true und seen={} erneut auf.",
                    retention::UNCONFIRMED_DAYS,
                    numbers(due),
                    due.total()
                ),
                json!({"changed": false, "due": due}),
            ));
        }
        let seen = a["seen"].as_u64().unwrap_or_default();
        let name = self.actor_name(user).await;
        let by = By {
            user,
            name: &name,
            channel: "mcp",
        };
        match retention::set(&self.store, years, seen, by, now)
            .await
            .map_err(super::assign::message)?
        {
            Changed::MoreDue(d) => Err(format!(
                "Betroffen sind {}, mehr als bestätigt (seen={seen}). Nichts geändert: Nenn der Person die neue Zahl.",
                numbers(d)
            )),
            Changed::Done => {
                let v = retention::overview(&self.store, None, now)
                    .await
                    .map_err(super::assign::message)?;
                let text = match years {
                    Some(_) => format!(
                        "Eingeschaltet. Heute betroffen: {}. Gelöscht wird frühestens in einem Tag.",
                        numbers(due)
                    ),
                    None => "Ausgeschaltet. Es wird nichts mehr von selbst gelöscht.".into(),
                };
                Ok((text, v))
            }
        }
    }

    /// The name shown beside the change.
    async fn actor_name(&self, user: Option<u64>) -> String {
        // nl-frei: the name of the acting person only
        let name = sqlx::query_scalar::<_, String>("SELECT name FROM users WHERE id = ?")
            .bind(user)
            .fetch_optional(self.store.pool())
            .await;
        name.ok().flatten().unwrap_or_else(|| "Assistent".into())
    }
}

pub(super) fn tools() -> Vec<Value> {
    let newsletter = json!({"type": "string", "description": "Name des Newsletters; nur nötig, wenn es mehrere gibt (siehe newsletters)"});
    let years = |description: &str| json!({"type": "integer", "minimum": 1, "maximum": 10, "description": description});
    vec![
        json!({"name": "deletion_periods", "title": "Löschfristen ansehen",
            "description": "Zeigt, ob Adressen nach einer Frist von selbst gelöscht werden (nie bestätigte und vor langem abgemeldete) und wie viele heute betroffen wären.",
            "inputSchema": {"type": "object", "properties": {
                "newsletter": newsletter,
                "years": years("Mit dieser Frist für Abgemeldete zählen statt mit der eingestellten")
            }},
            "annotations": {"readOnlyHint": true, "openWorldHint": false}}),
        json!({"name": "deletion_periods_save", "title": "Löschfristen ein- oder ausschalten",
            "description": "Schaltet das automatische Löschen ein oder aus. Ohne confirm passiert nichts: die Antwort nennt, wie viele Adressen betroffen sind. Erst nach dem Ja der Person mit confirm=true und seen (die genannte Zahl) aufrufen. Gelöscht wird frühestens einen Tag danach, endgültig und mit Verlauf und Nachweis.",
            "inputSchema": {"type": "object", "properties": {
                "newsletter": newsletter,
                "years": years("Abgemeldete gehen am Ende dieses Jahres nach der Abmeldung (Vorschlag: 3)"),
                "off": {"type": "boolean", "description": "true: ausschalten"},
                "confirm": {"type": "boolean", "description": "Erst nach Zustimmung der Person"},
                "seen": {"type": "integer", "minimum": 0, "description": "Zahl der betroffenen Adressen, der die Person zugestimmt hat"}
            }},
            "annotations": {"readOnlyHint": false, "destructiveHint": true, "idempotentHint": true, "openWorldHint": false}}),
    ]
}
