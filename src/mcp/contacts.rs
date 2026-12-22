use super::tags::{fehler as tag_error, umfang};
use super::{Ergebnis, Server};
use crate::{
    entries::NOTE_MAX_CHARS,
    rechte::{Umfang, Zugriff},
    removal::{self, ContactRef, DeleteContacts},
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
        self.protokoll(user, "contact.note", ("contact", ids[0]), "")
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

    /// Subscribes addresses that unsubscribed again: by default with a confirmation mail (only the click subscribes),
    /// without one only for who has the right. Undeliverable and unknown (deleted) addresses never.
    pub(super) async fn contact_resubscribe(
        &self,
        args: &Value,
        z: &crate::rechte::Zugriff,
        user: Option<u64>,
    ) -> Ergebnis {
        use crate::assignments::{Actor, Confirmation};
        let confirmation = match args["confirmation"].as_str() {
            None | Some("email") => Confirmation::Email,
            Some("none") => Confirmation::None,
            _ => {
                return Err(
                    "confirmation: email (Vorgabe, mit Bestätigungs-Mail) oder none.".into(),
                );
            }
        };
        let mut scope = super::tags::umfang(z, "assistent.versenden", "kontakte.aendern")?;
        if confirmation == Confirmation::None {
            if !z.hat(crate::benutzer::RESUBSCRIBE_UNCONFIRMED) {
                return Err("Ohne Bestätigung anmelden darf diese Person nicht. Nimm die Bestätigungs-Mail.".into());
            }
            scope = scope.schnitt(&z.umfang("assistent.versenden"));
        }
        let lists = self
            .store
            .newsletter_liste()
            .await
            .map_err(|e| e.to_string())?;
        if !lists.iter().any(|l| scope.enthaelt(l.id)) {
            return Err("Dafür fehlt dir das Recht für diesen Newsletter.".into());
        }
        let (ids, unknown) = self.address_ids(args, &scope).await?;
        let actor = Actor {
            user,
            channel: "assistent",
        };
        let o = self
            .store
            .resubscribe(confirmation, &ids, &scope, actor, false, chrono::Utc::now())
            .await
            .map_err(|e| e.to_string())?;
        let mut text = if confirmation == Confirmation::Email {
            format!(
                "{} Bestätigungs-Mail(s) werden verschickt. Erst nach dem Klick auf den Link bekommen die Personen wieder Newsletter.",
                o.queued
            )
        } else {
            format!(
                "{} Adresse(n) ohne Bestätigung wieder angemeldet; die Einwilligung muss schon vorliegen, der Vorgang steht im Protokoll.",
                o.assigned
            )
        };
        if !o.skipped.text().is_empty() {
            text.push_str(&format!(" Übersprungen: {}.", o.skipped.text()));
        }
        if !unknown.is_empty() {
            text.push_str(&format!(" Nicht in der Liste: {}.", unknown.join(", ")));
        }
        Ok((
            text,
            json!({"queued": o.queued, "assigned": o.assigned, "skipped": o.skipped, "unknown": unknown}),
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

pub(super) fn note_tools() -> Vec<Value> {
    let email = json!({"type":"string","description":"Eine Adresse, die schon in der Liste steht"});
    let customer =
        json!({"type":"string","description":"Name des Newsletters (siehe newsletters)"});
    vec![
        json!({
            "name":"contact","title":"Eine Adresse ansehen",
            "description":"Zeigt eine Adresse mit Status, Tags, Notiz und allen Wegen, auf denen sie eingetragen wurde (Formular, Anmeldeseite, Import, von Hand).",
            "inputSchema":{"type":"object","properties":{"newsletter":customer.clone(),"email":email.clone()},"required":["email"]},
            "annotations":{"readOnlyHint":true,"destructiveHint":false,"idempotentHint":true,"openWorldHint":false}
        }),
        json!({
            "name":"contact_note_save","title":"Notiz zu einer Adresse speichern",
            "description":"Speichert die Notiz zu einer Adresse, die schon in der Liste steht; sie ersetzt die bisherige, leer entfernt sie. Nur intern, die Person sieht sie nie. Höchstens 2000 Zeichen.",
            "inputSchema":{"type":"object","properties":{"newsletter":customer,"email":email,"note":{"type":"string"}},"required":["email","note"]},
            "annotations":{"readOnlyHint":false,"destructiveHint":false,"idempotentHint":true,"openWorldHint":false}
        }),
    ]
}

pub(super) fn tool() -> Value {
    let ids = json!({"type":"array","items":{"type":"integer","minimum":1},"maxItems":100});
    let date = json!({"type":"string","format":"date"});
    json!({
        "name":"contacts","title":"Empfänger filtern",
        "description":"Zählt Treffer und zeigt 50 Adressen je Seite. Tag- und Adressgruppen-IDs aus tags und groups. Alle tags_all, mindestens ein tags_any, kein tags_none. Zeitraum einschließlich beider Tage (Berlin).",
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

pub(super) fn resubscribe_tool() -> Value {
    json!({
        "name":"contact_resubscribe","title":"Abgemeldete Adressen wieder anmelden",
        "description":"Meldet Adressen wieder an, die sich abgemeldet haben. Standard: jede Adresse bekommt eine Bestätigungs-Mail und ist erst nach dem Klick darauf wieder angemeldet. confirmation=none meldet sofort an, ohne Mail: nur mit dem Recht dafür und nur, wenn die Einwilligung der Person schon vorliegt (steht im Protokoll). Dauerhaft nicht erreichbare Adressen und Adressen, die nicht in der Liste stehen (auch gelöschte), werden nie angemeldet. Nur auf ausdrücklichen Wunsch.",
        "inputSchema":{"type":"object","properties":{
            "newsletter":{"type":"string","description":"Name des Newsletters; nur nötig, wenn es mehrere gibt (siehe newsletters)"},
            "addresses":{"type":"array","items":{"type":"string"},"maxItems":200,"description":"Adressen der Empfänger"},
            "email":{"type":"string","description":"Eine Adresse statt addresses"},
            "confirmation":{"type":"string","enum":["email","none"],"description":"email (Standard): Bestätigungs-Mail; none: ohne Bestätigung, nur mit Recht"}
        }},
        "annotations":{"readOnlyHint":false,"destructiveHint":false,"idempotentHint":true,"openWorldHint":false}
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
