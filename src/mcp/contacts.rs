use super::tags::{fehler as tag_error, umfang};
use super::{Ergebnis, Server};
use crate::{
    entries::NOTE_MAX_CHARS,
    rechte::{Umfang, Zugriff},
    verwaltung::{ContactFilter, contact_page},
};
use serde_json::{Value, json};

impl Server {
    /// One address with its note, its tags and every way it came in.
    pub(super) async fn contact(&self, args: &Value, scope: &Umfang) -> Ergebnis {
        let (ids, _) = self.address_ids(args, scope).await?;
        let id = ids[0];
        let person = crate::store::contact_by_id(self.store.pool(), id)
            .await
            .map_err(tag_error)?;
        let note = self.store.note_of(id).await.map_err(tag_error)?;
        let entries = self
            .store
            .entries_of(id, &person.email)
            .await
            .map_err(tag_error)?;
        let tags = self.store.tags_von(&[id]).await.map_err(tag_error)?;
        let tags: Vec<Value> = tags.get(&id).cloned().unwrap_or_default();
        let tag_names: Vec<&str> = tags.iter().filter_map(|t| t["name"].as_str()).collect();
        let mut lines = vec![format!("{} · {}", person.email, person.status)];
        lines.push(if tag_names.is_empty() {
            "Tags: keine".to_string()
        } else {
            format!("Tags: {}", tag_names.join(", "))
        });
        lines.push(if note.is_empty() {
            "Notiz: keine".to_string()
        } else {
            format!("Notiz: {note}")
        });
        lines.extend(
            entries
                .iter()
                .map(|e| format!("{} · {}", e.at.format("%d.%m.%Y %H:%M"), e.text)),
        );
        let history: Vec<Value> = entries
            .iter()
            .map(|e| json!({"at": e.at, "text": e.text}))
            .collect();
        Ok((
            lines.join("\n"),
            json!({"id": id, "email": person.email, "status": person.status, "tags": tag_names, "note": note, "entries": history}),
        ))
    }

    /// Saves or removes the note of one address.
    pub(super) async fn contact_note_save(
        &self,
        args: &Value,
        z: &Zugriff,
        user: Option<u64>,
    ) -> Ergebnis {
        let scope = umfang(z, "assistent.versenden", "kontakte.aendern")?;
        let note = args["note"]
            .as_str()
            .ok_or("note fehlt (leer entfernt die Notiz)")?;
        if note.chars().count() > NOTE_MAX_CHARS {
            return Err(format!(
                "Die Notiz ist zu lang (höchstens {NOTE_MAX_CHARS} Zeichen)."
            ));
        }
        let (ids, _) = self
            .address_ids(&json!({"email": args["email"]}), &scope)
            .await?;
        self.store.set_note(ids[0], note).await.map_err(tag_error)?;
        self.protokoll(user, "kontakt.notiz", ("contact", ids[0]), "")
            .await;
        Ok((
            if note.trim().is_empty() {
                "Notiz entfernt.".to_string()
            } else {
                "Notiz gespeichert.".to_string()
            },
            json!({"id": ids[0], "note": note.trim()}),
        ))
    }

    pub(super) async fn contacts(&self, args: &Value, scope: &Umfang) -> Ergebnis {
        let filter: ContactFilter = serde_json::from_value(args.clone())
            .map_err(|_| "Bitte die Filterwerte prüfen.".to_string())?;
        let page = contact_page(&self.store, scope, &filter, chrono::Utc::now())
            .await
            .map_err(|error| {
                if error.status().is_client_error() {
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

pub(super) fn note_tools() -> Vec<Value> {
    let email = json!({"type":"string","description":"Eine Adresse, die schon in der Liste steht"});
    let customer = json!({"type":"string","description":"Name des Kunden (siehe kunden)"});
    vec![
        json!({
            "name":"contact","title":"Eine Adresse ansehen",
            "description":"Zeigt eine Adresse mit Status, Tags, Notiz und allen Wegen, auf denen sie eingetragen wurde (Formular, Anmeldeseite, Import, von Hand).",
            "inputSchema":{"type":"object","properties":{"customer":customer.clone(),"email":email.clone()},"required":["email"]},
            "annotations":{"readOnlyHint":true,"destructiveHint":false,"idempotentHint":true,"openWorldHint":false}
        }),
        json!({
            "name":"contact_note_save","title":"Notiz zu einer Adresse speichern",
            "description":"Speichert die Notiz zu einer Adresse, die schon in der Liste steht; sie ersetzt die bisherige, leer entfernt sie. Nur intern, die Person sieht sie nie. Höchstens 2000 Zeichen.",
            "inputSchema":{"type":"object","properties":{"customer":customer,"email":email,"note":{"type":"string"}},"required":["email","note"]},
            "annotations":{"readOnlyHint":false,"destructiveHint":false,"idempotentHint":true,"openWorldHint":false}
        }),
    ]
}

pub(super) fn tool() -> Value {
    let ids = json!({"type":"array","items":{"type":"integer","minimum":1},"maxItems":100});
    let date = json!({"type":"string","format":"date"});
    json!({
        "name":"contacts","title":"Empfänger filtern",
        "description":"Zählt Treffer und zeigt 50 Adressen je Seite. Tag- und Gruppen-IDs aus tags und groups. Alle tags_all, mindestens ein tags_any, kein tags_none. Zeitraum einschließlich beider Tage (Berlin).",
        "inputSchema":{"type":"object","properties":{
            "customer":{"type":"string","description":"Name des Kunden (siehe kunden)"},
            "search":{"type":"string"},"page":{"type":"integer","minimum":1},
            "tags_all":ids,"tags_any":ids,"tags_none":ids,"groups":ids,
            "statuses":{"type":"array","items":{"type":"string","enum":["subscribed","pending","unsubscribed","cleaned","none","undeliverable"]}},
            "sources":{"type":"array","items":{"type":"string","enum":["form","staff","import"]}},
            "signed_up_from":date,"signed_up_to":date,"deliverable":{"type":"boolean"}
        }},
        "annotations":{"readOnlyHint":true,"destructiveHint":false,"idempotentHint":true,"openWorldHint":false}
    })
}
