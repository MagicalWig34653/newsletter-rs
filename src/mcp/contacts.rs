use super::{Ergebnis, Server};
use crate::{
    rechte::Umfang,
    removal::{self, ContactRef, DeleteContacts},
    verwaltung::{ContactFilter, contact_page},
};
use serde_json::{Value, json};

impl Server {
    /// Deletes recipients for good (`removal::delete_contacts`), only after the person said yes (`confirm`).
    pub(super) async fn contact_delete(
        &self,
        args: &Value,
        scope: &Umfang,
        user: Option<u64>,
    ) -> Ergebnis {
        let mut ids: Vec<u64> = args["ids"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_u64)
            .collect();
        let emails: Vec<&str> = args["emails"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .collect();
        if ids.len() + emails.len() == 0 || ids.len() + emails.len() > 200 {
            return Err(
                "ids oder emails: 1 bis 200 Empfänger (Nummern und Adressen zeigt contacts)."
                    .into(),
            );
        }
        let mut unknown = 0;
        for email in emails {
            match self.store.contact_by_email(email.trim()).await {
                Ok(c) => ids.push(c.id),
                Err(crate::store::StoreError::NotFound) => unknown += 1,
                Err(e) => return Err(super::assign::message(e)),
            }
        }
        let confirm = args["confirm"].as_bool() == Some(true);
        let block = args["block"].as_bool() == Some(true);
        let d = removal::delete_contacts(
            &self.store,
            DeleteContacts {
                ids: &ids,
                scope,
                block,
                confirm,
                actor: (user, "mcp"),
                now: chrono::Utc::now(),
            },
        )
        .await
        .map_err(super::assign::message)?;
        let missing = d.missing + unknown;
        let names = |list: &[ContactRef]| {
            list.iter()
                .map(|c| c.email.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        };
        let count = |n: usize| format!("{n} Empfänger");
        let mut text = if d.deleted.is_empty() {
            "Nichts zu löschen.".to_string()
        } else if confirm {
            let mut t = format!(
                "{} gelöscht: {}.",
                count(d.deleted.len()),
                names(&d.deleted)
            );
            if d.blocked > 0 {
                t.push_str(&format!(
                    " {} gesperrt: Sie lassen sich nicht wieder importieren oder eintragen.",
                    if d.blocked == 1 {
                        "1 Adresse".to_string()
                    } else {
                        format!("{} Adressen", d.blocked)
                    }
                ));
            }
            t
        } else {
            format!(
                "Noch nichts gelöscht. Endgültig gelöscht würden {}: {}. Weg sind dann Verlauf, Tags und \
                 Einwilligungsnachweis; Berichte behalten nur Zahlen. Frag die Person, ob es dabei bleibt und ob die \
                 Adressen gesperrt werden sollen (block), und rufe dann mit confirm: true auf.",
                count(d.deleted.len()),
                names(&d.deleted)
            )
        };
        if !d.other_newsletters.is_empty() {
            text.push_str(&format!(
                " Bleibt, weil auch bei einem Newsletter ohne dein Recht angemeldet: {}.",
                names(&d.other_newsletters)
            ));
        }
        if !d.in_flight.is_empty() {
            text.push_str(&format!(
                " Bleibt, weil gerade eine Mail an sie unterwegs ist (in ein paar Minuten erneut versuchen): {}.",
                names(&d.in_flight)
            ));
        }
        if missing > 0 {
            text.push_str(&format!(" Nicht gefunden: {missing}."));
        }
        let (deleted, would_delete) = if confirm {
            (json!(d.deleted), json!([]))
        } else {
            (json!([]), json!(d.deleted))
        };
        Ok((
            text,
            json!({"deleted": deleted, "would_delete": would_delete, "blocked": d.blocked,
                   "other_newsletters": d.other_newsletters, "in_flight": d.in_flight, "missing": missing}),
        ))
    }

    pub(super) async fn contacts(
        &self,
        args: &Value,
        scope: &Umfang,
        draft_scope: &Umfang,
    ) -> Ergebnis {
        let filter: ContactFilter = serde_json::from_value(args.clone())
            .map_err(|_| "Bitte die Filterwerte prüfen.".to_string())?;
        let page = contact_page(&self.store, scope, draft_scope, &filter, chrono::Utc::now())
            .await
            .map_err(|error| {
                if error.status() == axum::http::StatusCode::NOT_FOUND {
                    "Diesen Entwurf gibt es nicht."
                } else if error.status().is_client_error() {
                    "Bitte die Filterwerte und den Zeitraum prüfen."
                } else {
                    "Die Empfänger konnten nicht geladen werden."
                }
                .to_string()
            })?;
        let mut lines = vec![format!("{} Treffer · Seite {}", page.total, page.page)];
        if !page.sentence.is_empty() {
            lines.push(page.sentence.clone());
        }
        lines.extend(
            page.contacts
                .iter()
                .filter_map(|row| row["email"].as_str().map(String::from)),
        );
        let contacts: Vec<_> = page
            .contacts
            .iter()
            .map(|row| {
                json!({
                    "id":row["id"], "email":row["email"], "status":row["status"],
                    "source":row["herkunft"], "signed_up_at":row["angemeldet_am"],
                    "confirmed_at":row["bestaetigt_am"], "unsubscribed_at":row["abgemeldet_am"],
                    "undeliverable":row["unzustellbar"], "tags":row["tags"]
                })
            })
            .collect();
        Ok((
            lines.join("\n"),
            json!({"contacts":contacts,"total":page.total,"sentence":page.sentence,"page":page.page,"per_page":page.per_page}),
        ))
    }
}

pub(super) fn tool() -> Value {
    let ids = json!({"type":"array","items":{"type":"integer","minimum":1},"maxItems":100});
    let date = json!({"type":"string","format":"date"});
    json!({
        "name":"contacts","title":"Empfänger filtern",
        "description":"Zählt Treffer und zeigt 50 Adressen je Seite. Tag- und Gruppen-IDs aus tags und groups. Alle tags_all, mindestens ein tags_any, kein tags_none. Zeitraum einschließlich beider Tage (Berlin).",
        "inputSchema":{"type":"object","properties":{
            "newsletter":{"type":"string","description":"Name des Newsletters; nur nötig, wenn es mehrere gibt (siehe newsletters)"},
            "search":{"type":"string"},"campaign":{"type":"integer","minimum":1,"description":"Nummer eines Entwurfs: nur wer ihn bekommt (campaign_part included) oder nicht dabei ist (excluded)"},"campaign_part":{"type":"string","enum":["included","excluded"]},"page":{"type":"integer","minimum":1},
            "tags_all":ids,"tags_any":ids,"tags_none":ids,"groups":ids,
            "statuses":{"type":"array","items":{"type":"string","enum":["subscribed","pending","unsubscribed","cleaned","none","undeliverable"]}},
            "sources":{"type":"array","items":{"type":"string","enum":["form","staff","import"]}},
            "signed_up_from":date,"signed_up_to":date,"deliverable":{"type":"boolean"}
        }},
        "annotations":{"readOnlyHint":true,"destructiveHint":false,"idempotentHint":true,"openWorldHint":false}
    })
}

pub(super) fn delete_tool() -> Value {
    json!({
        "name":"contact_delete","title":"Empfänger löschen",
        "description":"Löscht Empfänger endgültig mit Verlauf, Tags und Einwilligungsnachweis; Berichte behalten nur Zahlen. Ohne confirm passiert nichts: die Antwort nennt die Adressen. Erst nach dem Ja der Person mit confirm=true aufrufen. block=true sperrt die Adressen (nur ein Prüfwert bleibt), damit sie nicht wieder importiert oder eingetragen werden. Wer nur keine Mails mehr will, wird besser abgemeldet.",
        "inputSchema":{"type":"object","properties":{
            "newsletter":{"type":"string","description":"Name des Newsletters; nur nötig, wenn es mehrere gibt (siehe newsletters)"},
            "ids":{"type":"array","items":{"type":"integer","minimum":1},"maxItems":200,"description":"Nummern der Empfänger (contacts)"},
            "emails":{"type":"array","items":{"type":"string"},"maxItems":200,"description":"Adressen der Empfänger"},
            "block":{"type":"boolean","description":"Adressen sperren, damit sie nicht wieder importiert oder eingetragen werden (Standard: nein)"},
            "confirm":{"type":"boolean","description":"Erst nach Zustimmung der Person: endgültig löschen"}
        }},
        "annotations":{"readOnlyHint":false,"destructiveHint":true,"idempotentHint":true,"openWorldHint":false}
    })
}
