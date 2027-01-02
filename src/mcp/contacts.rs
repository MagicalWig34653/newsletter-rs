use super::tags::{fehler as tag_error, umfang};
use super::{Ergebnis, Server, zeit_de};
use crate::status_words::{status_word, word};
use crate::{
    abos::{AddPlan, Newsletter, NoMail},
    customer::Customer,
    entries::NOTE_MAX_CHARS,
    mailserver::Mailserver,
    permissions::{Access, Scope},
    removal::{self, ContactRef, DeleteContacts},
    verwaltung::{ContactFilter, contact_page},
    web::{ADD_MAIL_FAILED, CHANGE_MAIL_FAILED, MailRecord, NotSent},
};
use serde_json::{Value, json};

/// Lifting the block of a deleted address needs the chat right and the right to delete recipients.
fn may_delete(z: &Access) -> Scope {
    z.scope("assistent.versenden")
        .intersect(&z.scope("kontakte.loeschen"))
}

fn valid_address(args: &Value, field: &str) -> Result<String, String> {
    args[field]
        .as_str()
        .and_then(|e| crate::web::normalize_email(e.trim()))
        .ok_or_else(|| {
            format!("{field}: bitte eine gültige E-Mail-Adresse, zum Beispiel name@example.org.")
        })
}

impl Server {
    /// One address with its note, its tags and every way it came in.
    pub(super) async fn contact(&self, args: &Value, scope: &Scope) -> Ergebnis {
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
        let state = status_word(&person.status).unwrap_or(&person.status);
        let mut lines = vec![format!("{} · {state}", person.email)];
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
        let failure = crate::confirmation_mails::of_person(&self.store, id)
            .await
            .map_err(|e| e.to_string())?;
        if let Some(f) = &failure {
            lines.push(format!("unzustellbar: {} ({})", f.reason, zeit_de(f.at)));
        }
        // nl-frei: `address_ids` found the person within `kontakte.lesen`
        let new_address: Option<String> = sqlx::query_scalar(
            "SELECT request_email FROM contacts WHERE id = ? AND mandant_id = ?",
        )
        .bind(id)
        .bind(self.store.mandant())
        .fetch_one(self.store.pool())
        .await
        .map_err(|e| e.to_string())?;
        let confirmation_mails = crate::confirmation_mails::sent(&self.store, id)
            .await
            .map_err(|e| e.to_string())?;
        let new_address_failure = match &new_address {
            Some(new) => crate::confirmation_mails::failure(&self.store, id, new)
                .await
                .map_err(|e| e.to_string())?,
            None => None,
        };
        if let (Some(new), Some(f)) = (&new_address, &new_address_failure) {
            lines.push(format!("Neue Adresse {new} unzustellbar: {}", f.reason));
        }
        let several = self
            .store
            .newsletter_liste()
            .await
            .map_err(tag_error)?
            .len()
            > 1;
        let records = self
            .store
            .subscription_records(id, scope)
            .await
            .map_err(tag_error)?;
        let subscriptions: Vec<_> = records
            .iter()
            .filter(|x| several && x.current == 1)
            .collect();
        let wording = records
            .iter()
            .filter(|x| x.current == 1)
            .find_map(|x| x.consent_wording.clone());
        if let Some(w) = &wording {
            lines.push(format!("Zugestimmt zu: {w}"));
        }
        let consent_note = records
            .iter()
            .find(|x| x.current == 1)
            .and_then(|x| x.consent_note());
        if wording.is_none()
            && let Some(note) = consent_note
        {
            lines.push(format!("Einwilligung: {note}"));
        }
        for x in &subscriptions {
            let state = status_word(&x.status).unwrap_or_else(|| word("none"));
            let since = x.unsubscribed_at.or(x.confirmed_at).or(x.signed_up_at);
            let since = since.map_or_else(String::new, |t| format!(" ({})", zeit_de(t)));
            lines.push(format!("{}: {state}{since}", x.newsletter));
        }
        let subscriptions: Vec<Value> = subscriptions
            .iter()
            .map(|x| {
                json!({"newsletter": x.newsletter, "status": x.status, "signed_up_at": x.signed_up_at,
                       "confirmed_at": x.confirmed_at, "confirmed_by": x.confirm_method, "unsubscribed_at": x.unsubscribed_at,
                       "consent_wording": x.consent_wording, "consent_note": x.consent_note()})
            })
            .collect();
        lines.extend(
            entries
                .iter()
                .map(|e| format!("{} · {}", zeit_de(e.at), e.text)),
        );
        let history: Vec<Value> = entries
            .iter()
            .map(|e| json!({"at": e.at, "text": e.text}))
            .collect();
        Ok((
            lines.join("\n"),
            json!({"id": id, "email": person.email, "status": person.status, "tags": tag_names, "note": note, "entries": history, "subscriptions": subscriptions, "consent_wording": wording, "consent_note": consent_note, "confirmation_mails": confirmation_mails,
                "undeliverable_reason": failure.map(|f| f.reason), "new_address_failure": new_address_failure}),
        ))
    }

    /// Saves or removes the note of one address.
    pub(super) async fn contact_note_save(
        &self,
        args: &Value,
        z: &Access,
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
        scope: &Scope,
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
        z: &crate::permissions::Access,
        user: Option<u64>,
    ) -> Ergebnis {
        use crate::assignments::{Actor, Confirmation};
        if args["requested_by_person"].as_bool() != Some(true) {
            return Err("Frag zuerst nach: Haben diese Personen darum gebeten, wieder angemeldet zu werden? Ohne diese Bitte kann schon die Mail unerlaubte Werbung sein. Erst nach dem Ja mit requested_by_person=true aufrufen.".into());
        }
        if args["addresses"]
            .as_array()
            .is_some_and(|l| l.len() > RESUBSCRIBE_LIMIT)
        {
            return Err(format!(
                "Höchstens {RESUBSCRIBE_LIMIT} Adressen auf einmal, und nur Personen, die selbst darum gebeten haben."
            ));
        }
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
            if !z.has(crate::benutzer::RESUBSCRIBE_UNCONFIRMED) {
                return Err("Ohne Bestätigung anmelden darf diese Person nicht. Nimm die Bestätigungs-Mail.".into());
            }
            scope = scope.intersect(&z.scope("assistent.versenden"));
        }
        let lists = self
            .store
            .newsletter_liste()
            .await
            .map_err(|e| e.to_string())?;
        if !lists.iter().any(|l| scope.includes(l.id)) {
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

    /// Adds an address like „Empfänger hinzufügen“ in the administration: always the normal signup with a
    /// confirmation mail.
    pub(super) async fn contact_add(
        &self,
        args: &Value,
        scope: &Scope,
        z: &Access,
        user: Option<u64>,
    ) -> Ergebnis {
        let email = valid_address(args, "email")?;
        self.domain_takes_mail(&email, &args["email"]).await?;
        let list = self.newsletter_waehlen(scope, args).await?;
        let newsletter = self.store.newsletter(list).await.map_err(tag_error)?;
        let ms = newsletter.absender(&self.standard_mail_server().await?);
        let lift = self
            .block_check(&email, args, may_delete(z).includes(list))
            .await?;
        let now = chrono::Utc::now();
        let (status, no_mail) = match self
            .store
            .plan_add_recipient(&newsletter, &email, now)
            .await
            .map_err(tag_error)?
        {
            AddPlan::Elsewhere => {
                return Ok((
                    format!(
                        "{email} steht schon in der Liste. Es wurde nichts geändert und keine Mail verschickt."
                    ),
                    json!({"id": null, "confirmation_sent": false}),
                ));
            }
            AddPlan::Proceed { status, no_mail } => (status, no_mail),
        };
        if lift {
            self.lift_block(&email, user).await?;
        }
        // Read before the change: nothing is left without a mail if this fails.
        let customer = self.store.customer().await.map_err(tag_error)?;
        // No visitor address: the assistant is not the reader.
        let added = self
            .store
            .add_recipient(&newsletter, &email, String::new(), status.is_none(), now)
            .await
            .map_err(tag_error)?;
        let sent = added.token.is_some();
        if let Some(token) = &added.token {
            let record = self.mail_record(user, "kontakt.anlegen", added.id, ADD_MAIL_FAILED);
            self.send_confirmation(record, &customer, &newsletter, ms, &added.email, token)
                .await?;
        } else {
            let detail = match no_mail {
                Some(reason) => reason.log_detail(),
                None => "hinzugefügt, keine Bestätigungs-Mail verschickt",
            };
            self.protokoll(user, "kontakt.anlegen", ("contact", added.id), detail)
                .await;
        }
        let text = match no_mail {
            _ if sent => format!(
                "{email} eingetragen. Die Bestätigungs-Mail ist raus; angemeldet ist die Adresse erst nach dem \
                 Klick auf den Link."
            ),
            Some(NoMail::Subscribed) => {
                format!("{email} ist schon angemeldet und bestätigt. Es geht keine Mail raus.")
            }
            Some(NoMail::Cooldown) => format!(
                "{email} steht schon in der Liste. Jetzt geht keine Bestätigungs-Mail raus: zwischen zwei Versuchen \
                 liegen mindestens 15 Minuten, je Adresse höchstens 5 Versuche in 24 Stunden."
            ),
            None => format!("{email} eingetragen, es ging keine Bestätigungs-Mail raus."),
        };
        Ok((text, json!({"id": added.id, "confirmation_sent": sent})))
    }

    /// Changes the address like „Adresse ändern“ in the administration: the new address confirms by mail.
    pub(super) async fn contact_change_address(
        &self,
        args: &Value,
        scope: &Scope,
        z: &Access,
        user: Option<u64>,
    ) -> Ergebnis {
        let new = valid_address(args, "new_email")?;
        // A named newsletter the person has no role for is refused, never silently swapped for their own.
        if args["newsletter"]
            .as_str()
            .is_some_and(|n| !n.trim().is_empty())
        {
            self.newsletter_waehlen(scope, args).await?;
        }
        let (ids, _) = self
            .address_ids(&json!({"email": args["email"]}), scope)
            .await?;
        let id = ids[0];
        let old = crate::store::contact_by_id(self.store.pool(), id)
            .await
            .map_err(tag_error)?
            .email;
        // Naming the current address discards a pending change; that works whatever DNS says.
        if crate::store::norm_key(&new) != crate::store::norm_key(&old) {
            self.domain_takes_mail(&new, &args["new_email"]).await?;
        }
        let ms = self.standard_mail_server().await?;
        let may_lift = crate::permissions::contact_in_scope(&self.store, id, &may_delete(z))
            .await
            .map_err(tag_error)?;
        let lift = self.block_check(&new, args, may_lift).await?;
        let customer = self.store.customer().await.map_err(tag_error)?;
        // A changed address belongs to no newsletter; the standard newsletter's confirmation mail applies.
        let standard = self
            .store
            .newsletter_liste()
            .await
            .map_err(tag_error)?
            .into_iter()
            .next()
            .ok_or("kein Newsletter")?;
        if lift {
            self.lift_block(&new, user).await?;
        }
        let token = self
            .store
            .adresse_aendern(id, &new, chrono::Utc::now())
            .await
            .map_err(tag_error)?;
        let Some(token) = token else {
            self.protokoll(user, "kontakt.aendern_verwerfen", ("contact", id), "")
                .await;
            return Ok((
                format!("Der offene Wechsel ist verworfen, {old} bleibt. Es geht keine Mail raus."),
                json!({"id": id, "confirmation_sent": false}),
            ));
        };
        let record = self.mail_record(user, "kontakt.aendern", id, CHANGE_MAIL_FAILED);
        self.send_confirmation(record, &customer, &standard, ms, &new, &token)
            .await?;
        // A confirmed address stays in use until the click; a never confirmed one is replaced at once.
        let note = if self.store.contact_by_email(&old).await.is_ok() {
            format!("Bis zum Klick auf den Link geht der Newsletter weiter an {old}.")
        } else {
            format!(
                "{old} war {} und ist ersetzt; Newsletter gehen erst nach dem Klick an {new}.",
                word("pending")
            )
        };
        Ok((
            format!("Bestätigungs-Mail an {new} verschickt. {note}"),
            json!({"id": id, "confirmation_sent": true}),
        ))
    }

    async fn domain_takes_mail(&self, email: &str, typed: &Value) -> Result<(), String> {
        let typed = typed.as_str().unwrap_or(email);
        match self.installation.address_check.refusal(email, typed).await {
            Some(message) => Err(message),
            None => Ok(()),
        }
    }

    async fn standard_mail_server(&self) -> Result<Mailserver, String> {
        self.store
            .mailserver_standard(self.store.mandant())
            .await
            .map_err(|e| e.to_string())?
            .ok_or_else(|| crate::versand::KEIN_MAILSERVER.to_string())
    }

    /// A deleted and blocked address comes back only with `unblock` and the right to delete recipients. `true`: the
    /// block is to be lifted.
    async fn block_check(&self, email: &str, args: &Value, may_lift: bool) -> Result<bool, String> {
        let mut c = self
            .store
            .pool()
            .acquire()
            .await
            .map_err(|e| e.to_string())?;
        if !removal::is_blocked(&mut c, self.store.mandant(), email)
            .await
            .map_err(|e| e.to_string())?
        {
            return Ok(false);
        }
        if args["unblock"].as_bool() != Some(true) {
            return Err(format!(
                "{email} wurde gelöscht und gesperrt, damit sie nicht wieder eingetragen wird. Nur wenn die Person \
                 die Sperre ausdrücklich aufheben will, noch einmal mit unblock: true aufrufen."
            ));
        }
        if !may_lift {
            return Err("Die Sperre aufheben darf nur, wer Empfänger löschen darf.".into());
        }
        Ok(true)
    }

    async fn lift_block(&self, email: &str, user: Option<u64>) -> Result<(), String> {
        removal::unblock(&self.store, email, (user, "mcp"), chrono::Utc::now())
            .await
            .map(drop)
            .map_err(|e| e.to_string())
    }

    fn mail_record(
        &self,
        user: Option<u64>,
        action: &'static str,
        contact: u64,
        failed: &'static str,
    ) -> MailRecord {
        MailRecord {
            store: self.store.clone(),
            user,
            channel: "mcp",
            action,
            contact,
            failed,
            now: chrono::Utc::now(),
        }
    }

    async fn send_confirmation(
        &self,
        record: MailRecord,
        customer: &Customer,
        newsletter: &Newsletter,
        ms: Mailserver,
        email: &str,
        token: &str,
    ) -> Result<(), String> {
        let link = crate::links::confirm_link(&customer.base_url(&self.settings.public_url), token);
        let mail = crate::signup_mails::newsletter_confirm(
            &self.store,
            customer,
            newsletter,
            &ms.absender_name,
            email,
            &link,
        )
        .await;
        match record.send(self.mailer.clone(), ms, mail).await {
            Ok(()) => Ok(()),
            Err(NotSent {
                reason: Some(reason),
            }) => Err(format!(
                "Die Adresse ist gespeichert, aber unzustellbar: {reason}. Bitte mit der Person die Adresse klären \
                 und mit contact_change_address ändern."
            )),
            Err(_) => Err(
                "Die Adresse ist gespeichert, aber die Bestätigungs-Mail ließ sich nicht verschicken. Versuch es in \
                 15 Minuten noch einmal."
                    .to_string(),
            ),
        }
    }

    pub(super) async fn contacts(
        &self,
        args: &Value,
        scope: &Scope,
        draft_scope: &Scope,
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
            "description":"Zeigt eine Adresse mit Status, Tags, Notiz und allen Wegen, auf denen sie eingetragen wurde (Formular, Anmeldeseite, Import, von Hand), und den Grund, wenn ihre Bestätigungs-Mail nicht ankam (unzustellbar).",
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
            "statuses":{"type":"array","items":{"type":"string","enum":["on_list","subscribed","pending","unsubscribed","cleaned","none","undeliverable"]}},
            "sources":{"type":"array","items":{"type":"string","enum":["form","staff","import"]}},
            "signed_up_from":date,"signed_up_to":date,"joined_from":date,"deliverable":{"type":"boolean"}
        }},
        "annotations":{"readOnlyHint":true,"destructiveHint":false,"idempotentHint":true,"openWorldHint":false}
    })
}

/// People who asked to come back are few; a long list is a sign that nobody asked.
const RESUBSCRIBE_LIMIT: usize = 20;

pub(super) fn resubscribe_tool() -> Value {
    json!({
        "name":"contact_resubscribe","title":"Abgemeldete Adressen wieder anmelden",
        "description":"Meldet Adressen wieder an, die sich abgemeldet haben. Standard: jede Adresse bekommt eine Bestätigungs-Mail und ist erst nach dem Klick darauf wieder angemeldet. confirmation=none meldet sofort an, ohne Mail: nur mit dem Recht dafür und nur, wenn die Einwilligung der Person schon vorliegt (steht im Protokoll). Dauerhaft nicht erreichbare Adressen und Adressen, die nicht in der Liste stehen (auch gelöschte), werden nie angemeldet. Nur für Personen, die selbst darum gebeten haben: vorher nachfragen und erst nach dem Ja requested_by_person=true setzen.",
        "inputSchema":{"type":"object","properties":{
            "newsletter":{"type":"string","description":"Name des Newsletters; nur nötig, wenn es mehrere gibt (siehe newsletters)"},
            "addresses":{"type":"array","items":{"type":"string"},"maxItems":RESUBSCRIBE_LIMIT,"description":"Adressen der Personen, die darum gebeten haben"},
            "email":{"type":"string","description":"Eine Adresse statt addresses"},
            "requested_by_person":{"type":"boolean","description":"true nur, wenn die Person, für die du arbeitest, bestätigt hat, dass jede dieser Personen um die Wiederanmeldung gebeten hat; steht mit Namen und Datum im Protokoll"},
            "confirmation":{"type":"string","enum":["email","none"],"description":"email (Standard): Bestätigungs-Mail; none: ohne Bestätigung, nur mit Recht"}
        },"required":["requested_by_person"]},
        "annotations":{"readOnlyHint":false,"destructiveHint":false,"idempotentHint":true,"openWorldHint":false}
    })
}

pub(super) fn address_tools() -> Vec<Value> {
    let newsletter = json!({"type":"string","description":"Name des Newsletters; nur nötig, wenn es mehrere gibt (siehe newsletters)"});
    let unblock = json!({"type":"boolean","description":"Nur wenn die Adresse gelöscht und gesperrt ist und die Person die Sperre ausdrücklich aufheben will"});
    vec![
        json!({
            "name":"contact_add","title":"Empfänger hinzufügen",
            "description":"Trägt eine Adresse ein, wie „Empfänger hinzufügen“ in der Verwaltung: Sie bekommt immer eine Bestätigungs-Mail und ist erst nach dem Klick darauf angemeldet; ohne Bestätigung geht es nicht. Schon Bestätigte bekommen keine Mail. Wartet eine Adresse noch auf die Bestätigung, schickt derselbe Aufruf die Bestätigungs-Mail erneut (höchstens alle 15 Minuten, 5 in 24 Stunden; bei mehreren Newslettern den nennen, auf den sie wartet). Nur auf ausdrücklichen Wunsch und nur mit einer Adresse, die die Person selbst nennt.",
            "inputSchema":{"type":"object","properties":{"newsletter":newsletter.clone(),"email":{"type":"string","description":"Neue oder unbestätigte Adresse"},"unblock":unblock.clone()},"required":["email"]},
            "annotations":{"readOnlyHint":false,"destructiveHint":false,"idempotentHint":true,"openWorldHint":true}
        }),
        json!({
            "name":"contact_change_address","title":"Adresse eines Empfängers ändern",
            "description":"Ändert die Adresse eines Empfängers, wie „Adresse ändern“ in der Verwaltung: Die neue Adresse bekommt eine Bestätigungs-Mail. Eine bestätigte Adresse bleibt bis zum Klick in Gebrauch, eine nie bestätigte wird sofort ersetzt. Nur auf ausdrücklichen Wunsch und nur mit Adressen, die die Person selbst nennt.",
            "inputSchema":{"type":"object","properties":{"newsletter":newsletter,"email":{"type":"string","description":"Bisherige Adresse, schon in der Liste"},"new_email":{"type":"string","description":"Neue Adresse"},"unblock":unblock},"required":["email","new_email"]},
            "annotations":{"readOnlyHint":false,"destructiveHint":true,"idempotentHint":false,"openWorldHint":true}
        }),
    ]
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
