//! Tools for tags and prospect list (concept Interessentenliste §8). In addition to the assistant's right, each needs
//! the same right as in the administration.

use super::{Ergebnis, Server, text};
use crate::assignments::{Actor, Confirmation, Reason, Target};
use crate::link_address::AddressError;
use crate::list_filter::List;
use crate::permissions::{Access, Scope};
use crate::store::StoreError;
use crate::tags::Tag;
use crate::verwaltung::{ContactFilter, csv_text, filter_sql};
use serde_json::{Value, json};

const SEITE: u32 = 100;

const KEIN_RECHT: &str = "Dafür fehlt dir das Recht.";

const REASON_MISSING: &str = "Der Grund fehlt: Will die Person den Newsletter nicht mehr (reason: unwanted), \
                              oder wurde er falsch zugeordnet (reason: wrong)?";

/// The scope in which the person may do both: the assistant's right and that of the administration.
pub(super) fn umfang(z: &Access, assistent: &str, recht: &str) -> Result<Scope, String> {
    if z.has(assistent) && z.has(recht) {
        Ok(z.scope(assistent).intersect(&z.scope(recht)))
    } else {
        Err(KEIN_RECHT.into())
    }
}

/// A `tag_setzen` call that does nothing but unsubscribe from the newsletter.
pub(super) fn unsubscribes(a: &Value) -> bool {
    a["newsletter_tag"].as_bool() == Some(true)
        && a["aktiv"].as_bool() == Some(false)
        && a["reason"].as_str() == Some("unwanted")
        && a["all"].as_bool() != Some(true)
}

/// A `tag_setzen` call that removes the newsletter without saying why: which right it needs is still open.
pub(super) fn lacks_reason(a: &Value) -> bool {
    a["newsletter_tag"].as_bool() == Some(true)
        && a["aktiv"].as_bool() == Some(false)
        && !matches!(a["reason"].as_str(), Some("wrong" | "unwanted"))
}

pub(super) fn fehler(e: StoreError) -> String {
    match e {
        StoreError::NotFound => "Diesen Tag gibt es nicht (siehe tags).".into(),
        e => e.to_string(),
    }
}

/// What the assistant says after removing the newsletter: who, which newsletter and what follows from it.
fn newsletter_removed_answer(
    emails: &[String],
    name: &str,
    reason: Reason,
    all: bool,
    unknown: &[String],
) -> String {
    let (was, gets) = if emails.len() == 1 {
        ("wurde", "bekommt")
    } else {
        ("wurden", "bekommen")
    };
    // „Newsletter“ stands for the only list that has no name of its own.
    let newsletter = if name == "Newsletter" {
        "Newsletter".to_string()
    } else {
        format!("Newsletter „{name}“")
    };
    let emails = emails.join(", ");
    let mut answer = match reason {
        Reason::Unwanted => {
            format!("{emails} {was} vom {newsletter} abgemeldet und {gets} ihn nicht mehr.")
        }
        Reason::Wrong => format!(
            "{emails} {was} als falsch zugeordnet vom {newsletter} entfernt und {gets} ihn nicht."
        ),
    };
    // Only an unsubscribe ends the other tags.
    if all && reason == Reason::Unwanted {
        answer.push_str(" Auch alle anderen Tags sind entfernt.");
    }
    if !unknown.is_empty() {
        answer = format!("{answer}\nNicht in der Liste: {}", unknown.join(", "));
    }
    answer
}

fn personen(n: i64) -> String {
    format!("{n} {}", if n == 1 { "Person" } else { "Personen" })
}

impl Server {
    pub(super) async fn protokoll(
        &self,
        user: Option<u64>,
        aktion: &str,
        objekt: (&str, u64),
        details: &str,
    ) {
        if let Err(e) = crate::benutzer::protokollieren(
            self.store.pool(),
            self.store.mandant(),
            user,
            "mcp",
            aktion,
            (objekt.0, Some(objekt.1)),
            details,
            chrono::Utc::now(),
        )
        .await
        {
            tracing::error!("Write audit log: {e}");
        }
    }

    /// The tag for the argument `tag` (identifier or name) with the number of people in scope.
    pub(super) async fn tag_wahl(&self, a: &Value, u: &Scope) -> Result<Tag, String> {
        let gesucht = self
            .store
            .tag_finden(text(a, "tag")?)
            .await
            .map_err(fehler)?;
        let alle = self.store.tags(u).await.map_err(fehler)?;
        alle.into_iter()
            .find(|t| t.id == gesucht.id)
            .ok_or_else(|| fehler(StoreError::NotFound))
    }

    pub(super) async fn tags_liste(&self, a: &Value, z: &Access) -> Ergebnis {
        let u = umfang(z, "assistent.lesen", "kontakte.lesen")?;
        let data = super::list_filter::load(&self.store, List::Tags, &u).await?;
        let filter = super::list_filter::filter(List::Tags, &data, a, &[("search", "search")])?;
        let wanted = filter.ids(&data);
        let mut l = self.store.tags(&u).await.map_err(fehler)?;
        l.retain(|t| wanted.contains(&t.id));
        let zeilen: Vec<String> = l
            .iter()
            .map(|t| format!("{} ({}): {}", t.name, t.kennung, personen(t.anzahl)))
            .collect();
        let daten: Vec<Value> = l
            .iter()
            .map(|t| json!({"id":t.id,"name": t.name, "kennung": t.kennung, "anzahl": t.anzahl}))
            .collect();
        let meldung = if zeilen.is_empty() {
            "Noch keine Tags.".into()
        } else {
            zeilen.join("\n")
        };
        let sentence = filter.sentence(List::Tags, &data);
        Ok((meldung, json!({"tags": daten, "sentence": sentence})))
    }

    /// The addresses named by `email` or `addresses` that are visible in the scope, and the ones that are not.
    pub(super) async fn address_ids(
        &self,
        a: &Value,
        u: &Scope,
    ) -> Result<(Vec<u64>, Vec<String>), String> {
        let mut wanted: Vec<&str> = match a["addresses"].as_array() {
            Some(l) => l.iter().filter_map(Value::as_str).collect(),
            None => vec![text(a, "email")?],
        };
        wanted.retain(|e| !e.trim().is_empty());
        let (mut ids, mut unknown) = (Vec::new(), Vec::new());
        for address in wanted {
            let id = match self.store.contact_by_email(address.trim()).await {
                Ok(c) => crate::permissions::contact_in_scope(&self.store, c.id, u)
                    .await
                    .map_err(fehler)?
                    .then_some(c.id),
                Err(StoreError::NotFound) => None,
                Err(e) => return Err(fehler(e)),
            };
            match id {
                Some(id) => ids.push(id),
                None => unknown.push(address.trim().to_string()),
            }
        }
        if ids.is_empty() {
            return Err(
                "Diese Adresse steht nicht in der Liste. Neue Adressen legt dieses Werkzeug nicht an."
                    .into(),
            );
        }
        Ok((ids, unknown))
    }

    /// Plain tags need the right for all newsletters, the newsletter tag the right for that newsletter.
    pub(super) async fn target_allowed(&self, target: Target, u: &Scope) -> Result<(), String> {
        let allowed = match target {
            Target::Tag(_) => *u == Scope::All,
            Target::Newsletter => self
                .store
                .newsletter_target()
                .await
                .map_err(fehler)?
                .is_some_and(|(id, _)| u.includes(id)),
        };
        if allowed {
            Ok(())
        } else {
            Err(KEIN_RECHT.into())
        }
    }

    pub(super) async fn tag_setzen(&self, a: &Value, z: &Access, user: Option<u64>) -> Ergebnis {
        // Whoever may unsubscribe or change hears that the reason is missing, not that a right is.
        if lacks_reason(a) {
            umfang(z, "assistent.versenden", "kontakte.abmelden")
                .or_else(|_| umfang(z, "assistent.versenden", "kontakte.aendern"))?;
            return Err(REASON_MISSING.into());
        }
        // Unsubscribing alone needs only the right to unsubscribe, as in the administration.
        let right = if unsubscribes(a) {
            "kontakte.abmelden"
        } else {
            "kontakte.aendern"
        };
        let u = umfang(z, "assistent.versenden", right)?;
        let aktiv = a["aktiv"]
            .as_bool()
            .ok_or("aktiv (true oder false) fehlt")?;
        let (target, key) = if a["newsletter_tag"].as_bool() == Some(true) {
            (Target::Newsletter, "newsletter".to_string())
        } else {
            let tag = self.tag_wahl(a, &Scope::All).await?;
            (Target::Tag(tag.id), tag.kennung)
        };
        self.target_allowed(target, &u).await?;
        let (ids, unknown) = self.address_ids(a, &u).await?;
        let actor = Actor {
            user,
            channel: "assistent",
        };
        let now = chrono::Utc::now();
        let mut data = json!({"tag": key, "aktiv": aktiv, "unknown": &unknown});

        if !aktiv {
            let reason = match a["reason"].as_str() {
                Some("wrong") => Reason::Wrong,
                Some("unwanted") => Reason::Unwanted,
                None if target != Target::Newsletter => Reason::Wrong,
                _ => return Err(REASON_MISSING.into()),
            };
            if target == Target::Newsletter && reason == Reason::Unwanted {
                let may = umfang(z, "assistent.versenden", "kontakte.abmelden")?;
                self.target_allowed(target, &may).await?;
            }
            let all = a["all"].as_bool() == Some(true);
            let mut lines = Vec::new();
            for id in &ids {
                lines.push(
                    self.store
                        .unassign(target, reason, all, *id, actor, now)
                        .await
                        .map_err(fehler)?,
                );
            }
            data["removed"] = json!(ids.len());
            data["executed"] = json!(true);
            if target == Target::Newsletter {
                let mut emails = Vec::new();
                for id in &ids {
                    // nl-frei: `address_ids` kept only ids in scope of `kontakte.abmelden` or `kontakte.aendern`
                    let email: String = sqlx::query_scalar(
                        "SELECT email FROM contacts WHERE id = ? AND mandant_id = ?",
                    )
                    .bind(id)
                    .bind(self.store.mandant())
                    .fetch_one(self.store.pool())
                    .await
                    .map_err(|e| e.to_string())?;
                    emails.push(email);
                }
                let answer = newsletter_removed_answer(&emails, &lines[0], reason, all, &unknown);
                return Ok((answer, data));
            }
            return Ok((lines.join("\n"), data));
        }

        let is_tag = matches!(target, Target::Tag(_));
        let confirmation = match a["confirmation"].as_str() {
            // A tag is never confirmed by mail: it applies at once. Only the newsletter asks the person.
            None if is_tag => Confirmation::None,
            None | Some("email") if !is_tag => Confirmation::Email,
            Some("none") => Confirmation::None,
            Some("email") => return Err(crate::assignments::TAG_WITHOUT_MAIL.into()),
            _ => return Err("confirmation ist email oder none".into()),
        };
        // Mails leave the house only after the person has seen how many.
        let dry_run = confirmation == Confirmation::Email && a["confirm"].as_bool() != Some(true);
        let o = self
            .store
            .assign(target, confirmation, &ids, actor, dry_run, now)
            .await
            .map_err(fehler)?;
        let mails = if confirmation == Confirmation::Email {
            if dry_run { o.eligible } else { o.queued }
        } else {
            0
        };
        data["executed"] = json!(!dry_run);
        data["mails"] = json!(mails);
        data["assigned"] = json!(o.assigned);
        data["skipped"] = json!(o.skipped);
        let mut message = if dry_run {
            format!(
                "Noch nichts passiert. Für „{}“ gehen {mails} Bestätigungs-Mails raus. Frag die Person und rufe dann mit confirm: true auf.",
                o.name
            )
        } else if confirmation == Confirmation::Email {
            format!(
                "{mails} Bestätigungs-Mails für „{}“ sind eingeplant. Der Tag gilt erst nach dem Klick.",
                o.name
            )
        } else {
            format!(
                "„{}“ ohne Bestätigung bei {} zugeordnet, ohne Mail. Das steht im Protokoll.",
                o.name,
                personen(o.assigned as i64)
            )
        };
        let skipped = o.skipped.text();
        if !skipped.is_empty() {
            message = format!("{message}\nÜbersprungen: {skipped}");
        }
        Ok((message, data))
    }

    pub(super) async fn tag_speichern(&self, a: &Value, z: &Access, user: Option<u64>) -> Ergebnis {
        umfang(z, "assistent.versenden", "newsletter.verwalten")?;
        let alt = match a["tag"].as_str().map(str::trim).filter(|t| !t.is_empty()) {
            Some(_) => Some(self.tag_wahl(a, &Scope::All).await?),
            None => None,
        };
        if !a["mail_betreff"].is_null() || !a["mail_text"].is_null() {
            return Err(
                "Tags haben keine eigenen Mail-Texte mehr; Einträge bekommen die Standard-Bestätigung. \
                 Bestätigungs- und Willkommens-Mail je Newsletter ändert signup_mail_save."
                    .into(),
            );
        }
        let e = crate::tags::eingabe(text(a, "name")?).map_err(|(_, t)| t.to_string())?;
        let (id, aktion) = match &alt {
            Some(t) => {
                self.store.tag_aendern(t.id, &e).await.map_err(fehler)?;
                (t.id, "tag.aendern")
            }
            None => (
                self.store.tag_anlegen(&e, None).await.map_err(fehler)?,
                "tag.anlegen",
            ),
        };
        self.protokoll(user, aktion, ("tag", id), &e.name).await;
        let t = self.store.tag(id).await.map_err(fehler)?;
        Ok((
            format!("Tag „{}“ gespeichert. Kennung: {}.", t.name, t.kennung),
            json!({"name": t.name, "kennung": t.kennung}),
        ))
    }

    pub(super) async fn tag_loeschen(&self, a: &Value, z: &Access, user: Option<u64>) -> Ergebnis {
        umfang(z, "assistent.versenden", "newsletter.verwalten")?;
        let tag = self.tag_wahl(a, &Scope::All).await?;
        let daten = json!({"tag": tag.kennung, "anzahl": tag.anzahl});
        if a["bestaetigt"].as_bool() != Some(true) {
            return Ok((
                format!(
                    "Tag „{}“ bei {} entfernen und löschen? Die Adressen selbst bleiben. Die Website kann danach \
                     niemanden mehr dafür eintragen. Erst nach der Zustimmung der Person mit bestaetigt=true aufrufen.",
                    tag.name,
                    personen(tag.anzahl)
                ),
                daten,
            ));
        }
        self.store.tag_loeschen(tag.id).await.map_err(fehler)?;
        self.protokoll(user, "tag.loeschen", ("tag", tag.id), &tag.name)
            .await;
        Ok((format!("Tag „{}“ gelöscht.", tag.name), daten))
    }

    pub(super) async fn interessenten(&self, a: &Value, z: &Access, user: Option<u64>) -> Ergebnis {
        let mut u = umfang(z, "assistent.lesen", "kontakte.lesen")?;
        let format = a["format"].as_str().unwrap_or("anzahl");
        if !["anzahl", "liste", "csv"].contains(&format) {
            return Err("format ist anzahl, liste oder csv.".into());
        }
        if format == "csv" {
            u = u.intersect(&umfang(z, "assistent.lesen", "kontakte.export")?);
        }
        let tag = self.tag_wahl(a, &u).await?;
        let daten = json!({"tag": tag.kennung, "anzahl": tag.anzahl});
        let meldung = format!("{} mit dem Tag „{}“.", personen(tag.anzahl), tag.name);
        if format == "anzahl" {
            return Ok((meldung, daten));
        }
        let filter = ContactFilter::with_tag(tag.id);
        let (wo, _) = filter_sql(&filter, self.store.mandant(), &u)
            .map_err(|_| "Filter ungültig".to_string())?;
        let mut daten = daten;
        if format == "csv" {
            let (csv, zeilen) = csv_text(&self.store, &wo, None, Some(tag.id))
                .await
                .map_err(fehler)?;
            self.protokoll(
                user,
                "kontakt.export",
                ("tag", tag.id),
                &format!("{zeilen} Zeilen"),
            )
            .await;
            daten["csv"] = json!(csv);
            return Ok((format!("{meldung}\n{csv}"), daten));
        }
        let seite = u32::try_from(a["seite"].as_u64().unwrap_or(1))
            .unwrap_or(1)
            .max(1);
        // `wo` holds the newsletter and the scope.
        let q = format!(
            "SELECT c.email, c.status FROM contacts c WHERE {wo} ORDER BY c.id DESC LIMIT ? OFFSET ?"
        );
        let l: Vec<(String, String)> = sqlx::query_as(sqlx::AssertSqlSafe(q))
            .bind(SEITE)
            .bind((seite - 1).saturating_mul(SEITE))
            .fetch_all(self.store.pool())
            .await
            .map_err(|e| e.to_string())?;
        let status = |s: &str| match s {
            "subscribed" => "angemeldet",
            "pending" => "unbestätigt",
            "unsubscribed" => "abgemeldet",
            "cleaned" => "dauerhaft ausgeschlossen",
            _ => "kein newsletter",
        };
        let zeilen: Vec<String> = l
            .iter()
            .map(|(e, s)| format!("{e} ({})", status(s)))
            .collect();
        daten["seite"] = json!(seite);
        daten["interessenten"] = l
            .iter()
            .map(|(e, s)| json!({"email": e, "status": s}))
            .collect();
        Ok((format!("{meldung}\n{}", zeilen.join("\n")), daten))
    }
}

/// Opt-in ways (card B21060E7): same rights as tags.
impl Server {
    pub(super) async fn optin_ways(&self, a: &Value, z: &Access) -> Ergebnis {
        let u = umfang(z, "assistent.lesen", "kontakte.lesen")?;
        let data_for_filter = super::list_filter::load(&self.store, List::Forms, &u).await?;
        let mut args = a.clone();
        if let Some(mail) = a["confirmation_mail"].as_bool() {
            args["confirmation_mail"] = json!([if mail { "yes" } else { "no" }]);
        }
        let fields = [("search", "search"), ("confirmation_mail", "confirmation")];
        let filter = super::list_filter::filter(List::Forms, &data_for_filter, &args, &fields)?;
        let wanted = filter.ids(&data_for_filter);
        let mut l = self.store.ways().await.map_err(|e| e.to_string())?;
        l.retain(|w| wanted.contains(&w.id));
        let context = crate::verwaltung::code_context(&self.store, &self.settings.public_url)
            .await
            .map_err(|e| e.to_string())?;
        let lines: Vec<String> = l
            .iter()
            .map(|w| {
                let ts = match w.bot_protection {
                    crate::ways::BotProtection::None => ", ohne Bot-Schutz",
                    crate::ways::BotProtection::Torwache => ", mit Torwache",
                    crate::ways::BotProtection::Turnstile => ", mit Turnstile",
                };
                let status = if w.published {
                    "für alle frei"
                } else {
                    "Test"
                };
                let address = match (&w.link_host, &w.link_page) {
                    (Some(host), _) => format!("Eigene Domain (DNS): {host}"),
                    (None, Some(page)) => format!("Über Ihre Website: {page}"),
                    (None, None) => "Standard des Newsletters".into(),
                };
                let effect = match &w.tag_name {
                    Some(tag) => format!("setzt Tag „{tag}“"),
                    None => "Newsletter-Anmeldung ohne Tag".into(),
                };
                let privacy = match w.privacy_link() {
                    Some(link) => format!("Datenschutz-Link: {link}"),
                    None => "ohne Datenschutz-Link (Adresse am Formular oder in den Einstellungen eintragen und den Code neu einsetzen)".into(),
                };
                format!(
                    "{}: {status}, {effect}{ts}, Adresse für Bestätigungen: {address}, {privacy}",
                    w.name
                )
            })
            .collect();
        let data: Vec<Value> = l
            .iter()
            .map(|w| crate::verwaltung::way_with_snippet(&context, w))
            .collect();
        let msg = if lines.is_empty() {
            "Noch keine Formulare.".into()
        } else {
            lines.join("\n")
        };
        let sentence = filter.sentence(List::Forms, &data_for_filter);
        Ok((msg, json!({"ways": data, "sentence": sentence})))
    }

    pub(super) async fn optin_way_save(
        &self,
        a: &Value,
        z: &Access,
        user: Option<u64>,
    ) -> Ergebnis {
        umfang(z, "assistent.versenden", "newsletter.verwalten")?;
        let not_found = |e: StoreError| match e {
            StoreError::NotFound => "Dieses Formular gibt es nicht (siehe optin_ways).".to_string(),
            e => e.to_string(),
        };
        let old = match a["way"].as_str().map(str::trim).filter(|t| !t.is_empty()) {
            Some(w) => Some(self.store.way_find(w).await.map_err(not_found)?),
            None => None,
        };
        // Without `tag` a change keeps the form's tag; an empty one removes it.
        let tag_id = match a.get("tag") {
            None => old.as_ref().and_then(|w| w.tag_id),
            Some(t) if t.as_str().is_none_or(|t| t.trim().is_empty()) => None,
            Some(_) => Some(self.tag_wahl(a, &Scope::All).await?.id),
        };
        let e = crate::ways::WayInput {
            name: text(a, "name")?.to_string(),
            tag_id,
            integration: serde_json::from_value(a["integration"].clone())
                .map_err(|_| "Bitte wählen Sie `php` oder `domain`.".to_string())?,
            confirmation_mail: super::wahrheit(a, "confirmation_mail")?,
            bot_protection: match a.get("bot_protection") {
                Some(v) => Some(serde_json::from_value(v.clone()).map_err(|_| {
                    "Bitte wählen Sie für `bot_protection` `none`, `torwache` oder `turnstile`."
                        .to_string()
                })?),
                None => None,
            },
            turnstile: super::wahrheit(a, "turnstile")?,
            turnstile_site_key: a["turnstile_site_key"]
                .as_str()
                .map(String::from)
                .or_else(|| old.as_ref().and_then(|w| w.turnstile_site_key.clone())),
            turnstile_secret: crate::ways::seal_secret(
                &self.key,
                a["turnstile_secret_key"].as_str(),
            ),
            privacy_url: a["privacy_url"].as_str().map(String::from),
            field_source: match a.get("field_source") {
                Some(v) => Some(serde_json::from_value(v.clone()).map_err(|_| {
                    "Bitte wählen Sie für `field_source` `system` oder `website`.".to_string()
                })?),
                None => None,
            },
            heading: a["heading"].as_str().map(String::from),
            button_label: a["button_label"].as_str().map(String::from),
            consent_text: a["consent_text"].as_str().map(String::from),
        };
        crate::ways::check(&e).map_err(|(_, t)| t.to_string())?;
        let (id, action) = match &old {
            Some(w) => {
                self.store.way_update(w.id, &e).await.map_err(not_found)?;
                (w.id, "form.update")
            }
            None => (
                self.store.way_create(&e).await.map_err(not_found)?,
                "form.create",
            ),
        };
        crate::signup_guard::forms_changed(&self.store, &self.settings.public_url).await;
        self.protokoll(user, action, ("form", id), &e.name).await;
        if super::wahrheit(a, "publish")? == Some(true) {
            self.store
                .way_publish(id)
                .await
                .map_err(|e| e.to_string())?;
            self.protokoll(user, "form.publish", ("form", id), "").await;
        }
        let w = self
            .store
            .ways()
            .await
            .map_err(|e| e.to_string())?
            .into_iter()
            .find(|w| w.id == id)
            .ok_or("Formular nicht gefunden")?;
        let context = crate::verwaltung::code_context(&self.store, &self.settings.public_url)
            .await
            .map_err(|e| e.to_string())?;
        let data = crate::verwaltung::way_with_snippet(&context, &w);
        let privacy = if w.privacy_link().is_some() {
            ""
        } else {
            " Der Code ist ohne Datenschutz-Link: Tragen Sie privacy_url am Formular oder in den Einstellungen des Newsletters ein und setzen Sie den Code neu ein."
        };
        Ok((
            format!(
                "Formular „{}“ gespeichert. {}{privacy} {}\n\n{}\n\n{}",
                w.name,
                match &w.tag_name {
                    Some(tag) => format!("Es meldet zum Newsletter an und setzt den Tag „{tag}“."),
                    None => "Es meldet zum Newsletter an, ohne Tag.".into(),
                },
                crate::ways::install_instructions(&w),
                data["snippet"].as_str().unwrap_or_default(),
                data["install_note"].as_str().unwrap_or_default()
            ),
            data,
        ))
    }

    pub(super) async fn optin_way_test(
        &self,
        args: &Value,
        access: &Access,
        user: Option<u64>,
    ) -> Ergebnis {
        umfang(access, "assistent.versenden", "newsletter.verwalten")?;
        let way = self
            .store
            .way_find(text(args, "way")?)
            .await
            .map_err(|error| error.to_string())?;
        self.store
            .way_test(way.id, text(args, "email")?, chrono::Utc::now())
            .await
            .map_err(|error| error.to_string())?;
        self.protokoll(user, "form.test", ("form", way.id), "")
            .await;
        Ok((
            "Tragen Sie die Testadresse auf der Website ein. Wenn eine Mail kommt, bestätigen Sie den Eintrag darin.".into(),
            json!({"status": "test"}),
        ))
    }

    pub(super) async fn optin_way_publish(
        &self,
        args: &Value,
        access: &Access,
        user: Option<u64>,
    ) -> Ergebnis {
        umfang(access, "assistent.versenden", "newsletter.verwalten")?;
        let way = self
            .store
            .way_find(text(args, "way")?)
            .await
            .map_err(|error| error.to_string())?;
        self.store
            .way_publish(way.id)
            .await
            .map_err(|error| error.to_string())?;
        self.protokoll(user, "form.publish", ("form", way.id), "")
            .await;
        Ok((
            format!("„{}“ ist für alle frei.", way.name),
            json!({"status": "published"}),
        ))
    }

    /// Address of the confirmation link of one form; same check as in the administration.
    pub(super) async fn optin_way_link_address(
        &self,
        args: &Value,
        access: &Access,
        user: Option<u64>,
    ) -> Ergebnis {
        umfang(access, "assistent.versenden", "kunde.verwalten")?;
        let way = self
            .store
            .way_find(text(args, "way")?)
            .await
            .map_err(|_| "Dieses Formular gibt es nicht (siehe optin_ways).".to_string())?;
        let (host, page) = self
            .link_checker()
            .form_address(
                self.store.mandant(),
                way.id,
                text(args, "mode")?,
                args["host"].as_str().unwrap_or_default(),
                args["url"].as_str().unwrap_or_default(),
                chrono::Utc::now(),
            )
            .await
            .map_err(|error| match error {
                AddressError::Input { message, .. } => message,
                AddressError::Store(error) => error.to_string(),
            })?;
        let address = host.as_deref().or(page.as_deref());
        self.protokoll(
            user,
            "form.link_address",
            ("form", way.id),
            address.unwrap_or("newsletter default"),
        )
        .await;
        Ok((
            match address {
                Some(a) => format!("„{}“ bestätigt jetzt über {a}.", way.name),
                None => format!("„{}“ nutzt wieder die Adresse des Newsletters.", way.name),
            },
            json!({"link_host": host, "link_page": page}),
        ))
    }

    pub(super) async fn optin_way_delete(
        &self,
        a: &Value,
        z: &Access,
        user: Option<u64>,
    ) -> Ergebnis {
        umfang(z, "assistent.versenden", "newsletter.verwalten")?;
        let w = self
            .store
            .way_find(text(a, "way")?)
            .await
            .map_err(|_| "Dieses Formular gibt es nicht (siehe optin_ways).".to_string())?;
        self.store
            .way_delete(w.id)
            .await
            .map_err(|e| e.to_string())?;
        self.protokoll(user, "form.delete", ("form", w.id), &w.name)
            .await;
        Ok((
            format!("Formular „{}“ gelöscht. Der Tag bleibt.", w.name),
            json!({"deleted": w.name}),
        ))
    }
}

pub(super) fn werkzeuge() -> Vec<Value> {
    let tag = json!({"type": "string", "description": "Kennung oder Name des Tags (siehe tags)"});
    let lesend = json!({"readOnlyHint": true, "openWorldHint": false});
    let aendernd = |weg: bool| json!({"readOnlyHint": false, "destructiveHint": weg, "idempotentHint": true, "openWorldHint": false});
    vec![
        json!({"name": "optin_ways", "title": "Formulare auflisten",
            "description": "Die Anmeldeformulare für Websites (Opt-in-Wege) mit Tag, Turnstile, Datenschutz-Link und dem Code zum Einbauen. Filter wie in der Liste „Formulare“; sentence nennt ihn in Worten.",
            "inputSchema": {"type": "object", "properties": {
                "search": {"type": "string", "description": "Teil des Namens"},
                "confirmation_mail": {"type": "boolean", "description": "true: nur mit Bestätigungs-Mail, false: nur ohne"}
            }},
            "annotations": lesend}),
        json!({"name": "optin_way_save", "title": "Formular anlegen oder ändern",
            "description": "Legt ein Anmeldeformular an (ohne way) oder ändert es. Ohne tag meldet es zum Newsletter an; \
                            mit tag meldet es ebenfalls zum Newsletter an, und wer bestätigt, bekommt dazu den Tag. Die Bestätigungs-Mail ist je Formular einstellbar. Ihr Text ist fest. \
                            Neue Formulare starten im Test (nur die Testadresse trägt sich ein); mit publish=true sind sie gleich für alle frei.",
            "inputSchema": {"type": "object", "properties": {
                "way": {"type": "string", "description": "Name des Formulars, das geändert wird (siehe optin_ways)"},
                "name": {"type": "string", "description": "Name (höchstens 100 Zeichen)"},
                "tag": tag.clone(),
                "integration": {"type": "string", "enum": ["domain", "php"], "description": "HTML-Code zum Einfügen (domain) oder PHP-Bibliothek (php). Beim Anlegen wählbar."},
                "confirmation_mail": {"type": "boolean", "description": "Bestätigungs-Mail für dieses Formular verwenden (Vorgabe an)"},
                "publish": {"type": "boolean", "description": "true: das Formular gleich für alle freischalten, ohne Test (Vorgabe: bleibt im Test, bis optin_way_publish)"},
                "bot_protection": {"type": "string", "enum": ["none", "torwache", "turnstile"], "description": "Genau ein Schutz vor Bots für dieses Formular: keiner, die eingebaute Torwache oder Cloudflare Turnstile. Weggelassen = unverändert. Für torwache braucht es die Adresse der Website (signup_protection_save, form_hosts)"},
                "turnstile_site_key": {"type": "string", "description": "Site Key des Turnstile-Widgets (Cloudflare: Turnstile → Widget → Site Key); nötig bei bot_protection turnstile"},
                "turnstile_secret_key": {"type": "string", "description": "Secret Key des Turnstile-Widgets (Cloudflare: Turnstile → Widget → Secret Key); gehört zu diesem Formular, wird verschlüsselt gespeichert und nie angezeigt. Leer oder weggelassen = unverändert; nötig bei bot_protection turnstile, wenn noch keiner gespeichert ist"},
                "privacy_url": {"type": "string", "description": "Datenschutz-Adresse dieses Formulars: https://… oder ein Anker auf der Seite des Formulars wie #datenschutz. Leer = Adresse aus den Einstellungen des Newsletters; weggelassen = unverändert. Nach einer Änderung den Code neu auf der Website einsetzen (bei field_source system nicht nötig)."},
                "field_source": {"type": "string", "enum": ["system", "website"], "description": "Nur bei domain. system: Die Website bekommt einmal zwei Zeilen Code; Felder, HTML-Vorlage (form_template) und Texte kommen vom Newslettersystem, Änderungen erscheinen sofort. website (Vorgabe): Der ganze Code steht auf der Website und muss nach jeder Änderung neu eingesetzt werden. Ein Wechsel wirkt erst, wenn der neue Code eingesetzt ist; der alte läuft bis dahin weiter."},
                "heading": {"type": "string", "description": "Überschrift, ersetzt {{heading}} (höchstens 200 Zeichen; leer = keine)"},
                "button_label": {"type": "string", "description": "Knopftext, ersetzt {{button_label}} (höchstens 80 Zeichen; leer = „Eintragen“)"},
                "consent_text": {"type": "string", "description": "Einwilligungstext, ersetzt {{consent_text}} und wird mit jeder Anmeldung gespeichert (höchstens 600 Zeichen; leer = Standardsatz)"}
            }, "required": ["name"]},
            "annotations": aendernd(false)}),
        json!({"name": "optin_way_test", "title": "Testadresse fürs Formular zulassen",
            "description": "Vor der Freischaltung nimmt das Formular nur diese Adresse an. Der Test läuft auf der Website und setzt den Tag wie im späteren Betrieb.",
            "inputSchema": {"type": "object", "properties": {
                "way": {"type": "string", "description": "Name oder Nummer des Formulars"},
                "email": {"type": "string", "description": "Eigene, frische Testadresse"}
            }, "required": ["way", "email"]}, "annotations": aendernd(false)}),
        json!({"name": "optin_way_publish", "title": "Formular für alle freischalten",
            "description": "Schaltet ein Formular für alle frei, mit oder ohne vorherigen Test (optin_way_test). Danach nimmt es Eintragungen von allen an. Der eingebundene Code bleibt gleich.",
            "inputSchema": {"type": "object", "properties": {
                "way": {"type": "string", "description": "Name oder Nummer des Formulars"}
            }, "required": ["way"]}, "annotations": aendernd(false)}),
        json!({"name": "optin_way_link_address", "title": "Adresse für Bestätigungen setzen",
            "description": "Legt fest, über welche Adresse der Bestätigungs-Link eines Formulars läuft (lesen: optin_ways). \
                            Die Adresse wird geprüft und nur gespeichert, wenn die Prüfung gelingt.",
            "inputSchema": {"type": "object", "properties": {
                "way": {"type": "string", "description": "Name oder Nummer des Formulars"},
                "mode": {"type": "string", "enum": ["default", "subdomain", "website"],
                    "description": "default: Adresse des Newsletters; subdomain: Eigene Domain (DNS), braucht host; website: Über Ihre Website, braucht url"},
                "host": {"type": "string", "description": "Eigene Domain, z. B. news.ihre-praxis.de"},
                "url": {"type": "string", "description": "Seite auf der Website, z. B. https://www.ihre-praxis.de/newsletter.php"}
            }, "required": ["way", "mode"]},
            "annotations": aendernd(false)}),
        json!({"name": "optin_way_delete", "title": "Formular löschen",
            "description": "Löscht ein Anmeldeformular; eingebaute Codes nehmen danach nichts mehr an. Tag und Einträge bleiben.",
            "inputSchema": {"type": "object", "properties": {
                "way": {"type": "string", "description": "Name des Formulars (siehe optin_ways)"}
            }, "required": ["way"]},
            "annotations": aendernd(true)}),
        json!({"name": "tags", "title": "Tags auflisten",
            "description": "Die Tags (Merkmale an Adressen) mit Name, Kennung (für die Website) und Zahl der Personen.",
            "inputSchema": {"type": "object", "properties": {"search": {"type": "string", "description": "Teil des Namens"}}},
            "annotations": lesend}),
        json!({"name": "tag_setzen", "title": "Tag zuordnen oder entfernen",
            "description": "Ordnet vorhandenen Adressen einen Tag oder den Newsletter zu (aktiv=true) oder entfernt ihn. \
                            Legt nie Adressen an. Ein Tag gilt sofort und löst nie eine Mail aus. Nur der \
                            Newsletter selbst (newsletter_tag) wird bestätigt: mit confirmation=email bekommt jede Person \
                            eine Bestätigungs-Mail; ohne confirm=true nennt die Antwort nur die Zahl der Mails. \
                            confirmation=none verschickt nichts, gilt sofort und wird protokolliert: nur auf ausdrücklichen \
                            Wunsch, wenn die Zustimmung schon vorliegt. Abgemeldete bleiben immer außen vor.",
            "inputSchema": {"type": "object", "properties": {
                "email": {"type": "string", "description": "Eine Adresse, die schon in der Liste steht"},
                "addresses": {"type": "array", "items": {"type": "string"}, "description": "Mehrere Adressen statt email"},
                "tag": tag,
                "newsletter_tag": {"type": "boolean", "description": "true statt tag: der Newsletter selbst"},
                "aktiv": {"type": "boolean", "description": "true zuordnen, false entfernen"},
                "confirmation": {"type": "string", "enum": ["email", "none"], "description": "Vorgabe email für den Newsletter, none für einen Tag (ein Tag hat keine Bestätigungs-Mail)"},
                "confirm": {"type": "boolean", "description": "Erst nach Zustimmung der Person: Mails wirklich senden"},
                "reason": {"type": "string", "enum": ["wrong", "unwanted"], "description": "Beim Entfernen des Newsletters: wrong = falsch gesetzt, unwanted = will ihn nicht mehr (Abmeldung)"},
                "all": {"type": "boolean", "description": "Bei unwanted: auch alle anderen Tags entfernen"}
            }, "required": ["aktiv"]},
            "annotations": aendernd(false)}),
        json!({"name": "tag_speichern", "title": "Tag anlegen oder ändern",
            "description": "Legt einen Tag an (ohne tag) oder ändert den Namen. Ob eine Bestätigungs-Mail nötig ist, legen Newsletter und Formular fest, nie der Tag. \
                            Personen tragen sich über ein Formular mit diesem Tag ein (optin_way_save).",
            "inputSchema": {"type": "object", "properties": {
                "tag": tag, "name": {"type": "string", "description": "Name (höchstens 100 Zeichen)"}
            }, "required": ["name"]},
            "annotations": aendernd(false)}),
        json!({"name": "tag_loeschen", "title": "Tag löschen",
            "description": "Ohne bestaetigt=true nur die Rückfrage mit der Zahl der Personen; mit bestaetigt=true wird \
                            der Tag gelöscht. Die Adressen bleiben.",
            "inputSchema": {"type": "object", "properties": {
                "tag": tag, "bestaetigt": {"type": "boolean"}
            }, "required": ["tag"]},
            "annotations": aendernd(true)}),
        json!({"name": "interessenten", "title": "Personen mit einem Tag",
            "description": "Wer einen Tag hat: als Anzahl, Liste (100 je Seite) oder CSV.",
            "inputSchema": {"type": "object", "properties": {
                "tag": tag, "format": {"type": "string", "enum": ["anzahl", "liste", "csv"]},
                "seite": {"type": "integer", "description": "Seite der Liste, ab 1"}
            }, "required": ["tag"]},
            "annotations": lesend}),
    ]
}
