//! Editing later through the assistant: customer name and settings, rights groups, a sent campaign as new draft.

use super::assign::message;
use super::{Ergebnis, Server, nummer, text};
use crate::link_address::{self, AddressError, MODE_SUBDOMAIN, MODE_SYSTEM, MODE_WEBSITE};
use crate::mandanten::{self, Angaben};
use crate::rechte::Umfang;
use crate::store::StoreError;
use crate::{benutzer, newsletter};
use serde_json::{Value, json};

/// Answer of a change that waits for the person's yes (same pattern as `person_edit`).
fn ask(changes: String, wish: &str, a: &Value) -> Option<Ergebnis> {
    let code = crate::versand::code(&crate::hilfe::sha256_hex(wish.as_bytes()));
    (a["confirmation_code"].as_str() != Some(code.as_str())).then(|| {
        Ok((
            format!(
                "{changes}\nNoch nichts geändert. Zeig der Person das und rufe erst nach ihrem Ja mit \
                 confirmation_code {code} erneut auf."
            ),
            json!({"changed": false, "confirmation_code": code}),
        ))
    })
}

fn address_problem(e: AddressError) -> String {
    match e {
        AddressError::Input { message, .. } => message,
        AddressError::Store(e) => message(e),
    }
}

impl Server {
    pub(super) async fn customer_rename(&self, a: &Value, user: Option<u64>) -> Ergebnis {
        self.only_superadmin(user).await?;
        let old = text(a, "customer")?.trim().to_lowercase();
        let name = text(a, "name")?;
        let customer = mandanten::liste(&self.store)
            .await
            .map_err(message)?
            .into_iter()
            .find(|m| m.name.to_lowercase() == old || m.kennung.as_deref() == Some(old.as_str()))
            .ok_or("Diesen Kunden gibt es nicht (siehe kunden).")?;
        mandanten::umbenennen(
            &self.store,
            customer.id,
            name,
            "mcp",
            user,
            chrono::Utc::now(),
        )
        .await
        .map_err(message)?;
        Ok((
            format!("„{}“ heißt jetzt „{}“.", customer.name, name.trim()),
            json!({"changed": true}),
        ))
    }

    pub(super) async fn customer_settings(&self) -> Ergebnis {
        let k = self.store.kunde().await.map_err(message)?;
        let texts = k.texte();
        let confirmation_mail = newsletter::bestaetigungsmail(&self.store)
            .await
            .map_err(message)?;
        let settings = json!({
            "customer": k.name,
            "accent_color": k.farbe(),
            "heading": texts.heading,
            "intro": texts.intro,
            "button": texts.button,
            "topic": texts.topic,
            "privacy_url": k.datenschutz_url,
            "imprint_url": k.impressum_url,
            "feedback_to": k.rueckmeldung_an,
            "test_addresses": k.pruefadressen,
            "confirmation_mail": confirmation_mail,
            "link_mode": k.link_mode,
            "link_url": k.link_url,
        });
        let lines: Vec<String> = settings
            .as_object()
            .into_iter()
            .flatten()
            .map(|(k, v)| format!("{k}: {}", v.as_str().map_or(v.to_string(), str::to_string)))
            .collect();
        Ok((lines.join("\n"), settings))
    }

    /// Only the named fields change; an empty text goes back to the default. Secrets are not set here.
    pub(super) async fn customer_settings_save(&self, a: &Value, user: Option<u64>) -> Ergebnis {
        let field = |name: &str| a[name].as_str().map(str::to_string);
        let input = Angaben {
            akzentfarbe: field("accent_color"),
            ueberschrift: field("heading"),
            einleitung: field("intro"),
            knopf: field("button"),
            thema: field("topic"),
            datenschutz_url: field("privacy_url"),
            impressum_url: field("imprint_url"),
            rueckmeldung_an: field("feedback_to"),
            pruefadressen: field("test_addresses"),
            bestaetigungsmail: a["confirmation_mail"].as_bool(),
            ..Angaben::default()
        }
        .pruefen()?;
        let mode = a["link_mode"].as_str();
        // Where mails go and where their links point changes only after the person's yes.
        let sensitive: Vec<String> = [
            ("feedback_to", "Rückmeldungen an"),
            ("test_addresses", "Test-Mails an"),
            ("link_mode", "Adresse in E-Mails, Weg"),
            ("link_host", "Eigene Subdomain"),
            ("link_url", "Seite auf der Website"),
        ]
        .into_iter()
        .filter_map(|(name, label)| a[name].as_str().map(|v| format!("{label}: {v}")))
        .collect();
        let customer = self.store.kunde().await.map_err(message)?;
        if !sensitive.is_empty() {
            let changes = format!("{} – {}", customer.name, sensitive.join("; "));
            let wish = format!("{}\n{changes}", customer.id);
            if let Some(answer) = ask(changes, &wish, a) {
                return answer;
            }
        }
        // The address first: it is checked against the network and the one most likely to be refused.
        if let Some(mode) = mode {
            let now = chrono::Utc::now();
            let id = customer.id;
            match mode {
                MODE_SYSTEM => link_address::set_system(&self.store, id).await,
                MODE_SUBDOMAIN => {
                    let host = self
                        .link_checker()
                        .subdomain(id, text(a, "link_host")?)
                        .await
                        .map_err(address_problem)?;
                    link_address::set_subdomain(&self.store, id, &host, now).await
                }
                MODE_WEBSITE => {
                    let url = self
                        .link_checker()
                        .page(id, text(a, "link_url")?)
                        .await
                        .map_err(address_problem)?;
                    link_address::set_website(&self.store, id, &url, now).await
                }
                _ => return Err("link_mode ist system, subdomain oder website.".into()),
            }
            .map_err(message)?;
        }
        mandanten::angaben_setzen_via(
            &self.store,
            &input,
            &self.key,
            "mcp",
            user,
            chrono::Utc::now(),
        )
        .await
        .map_err(message)?;
        Ok((
            format!("Einstellungen von {} gespeichert.", customer.name),
            json!({"changed": true}),
        ))
    }

    pub(super) async fn rights_groups(&self) -> Ergebnis {
        let groups = benutzer::gruppen(&self.store).await.map_err(message)?;
        let lines: Vec<String> = groups
            .iter()
            .map(|g| {
                format!(
                    "{}: {} ({} Mitglieder; Rechte: {})",
                    g.name,
                    g.beschreibung,
                    g.mitglieder,
                    g.rechte.join(", ")
                )
            })
            .collect();
        let all: Vec<&str> = crate::benutzer::RECHTE.iter().map(|r| r.0).collect();
        let groups: Vec<Value> = groups
            .iter()
            .map(|g| {
                json!({"name": g.name, "description": g.beschreibung, "rights": g.rechte,
                       "members": g.mitglieder})
            })
            .collect();
        Ok((lines.join("\n"), json!({"groups": groups, "rights": all})))
    }

    pub(super) async fn rights_group_edit(&self, a: &Value, user: Option<u64>) -> Ergebnis {
        let wanted = text(a, "group")?.trim().to_lowercase();
        let group = benutzer::gruppen(&self.store)
            .await
            .map_err(message)?
            .into_iter()
            .find(|g| g.name.to_lowercase() == wanted)
            .ok_or("Diese Gruppe gibt es nicht (siehe rights_groups).")?;
        let name = a["name"].as_str().unwrap_or(&group.name);
        let description = a["description"].as_str().unwrap_or(&group.beschreibung);
        let rights = match a.get("rights").filter(|v| !v.is_null()) {
            None => None,
            Some(list) => {
                let list = list.as_array().ok_or("rights muss eine Liste sein")?;
                let rights: Option<Vec<&str>> = list.iter().map(Value::as_str).collect();
                Some(rights.ok_or("rights muss eine Liste von Namen sein")?)
            }
        };
        if let Some(rights) = &rights {
            let changes = format!(
                "Gruppe „{}“ – Rechte: {} → {}",
                group.name,
                group.rechte.join(", "),
                rights.join(", ")
            );
            let wish = format!("{}\n{changes}", group.id);
            if let Some(answer) = ask(changes, &wish, a) {
                return answer;
            }
            benutzer::gruppe_setzen(
                &self.store,
                group.id,
                rights,
                None,
                "mcp",
                user,
                chrono::Utc::now(),
            )
            .await
            .map_err(message)?;
        }
        if name != group.name || description != group.beschreibung {
            benutzer::edit_group(
                &self.store,
                group.id,
                name,
                description,
                "mcp",
                user,
                chrono::Utc::now(),
            )
            .await
            .map_err(message)?;
        }
        Ok((
            format!("Gruppe „{}“ gespeichert.", name.trim()),
            json!({"changed": true}),
        ))
    }

    /// Deletes drafts for good, only after the person said yes (`confirm`).
    pub(super) async fn draft_delete(
        &self,
        a: &Value,
        umfang: &Umfang,
        user: Option<u64>,
    ) -> Ergebnis {
        let ids: Vec<u64> = a["ids"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_u64)
            .collect();
        if ids.is_empty() || ids.len() > 200 {
            return Err("ids: 1 bis 200 Nummern von Entwürfen (siehe newsletter_liste).".into());
        }
        let confirm = a["confirm"].as_bool() == Some(true);
        // As with every other tool: a number out of reach, or of another newsletter than the named one, stops all of it.
        for &id in &ids {
            self.versand_pruefen(id, a, umfang).await?;
        }
        let d = self
            .store
            .delete_drafts(&ids, umfang, confirm, (user, "mcp"), chrono::Utc::now())
            .await
            .map_err(|e: StoreError| message(e))?;
        if let Some(why) = d.refusal() {
            return Err(why);
        }
        let names = |list: &[crate::versand::DraftRef]| {
            list.iter()
                .map(|r| format!("Nr. {} „{}“", r.id, r.subject))
                .collect::<Vec<_>>()
                .join(", ")
        };
        let count = match d.drafts.len() {
            1 => "1 Entwurf".to_string(),
            n => format!("{n} Entwürfe"),
        };
        let mut text = if d.drafts.is_empty() {
            "Nichts zu löschen.".to_string()
        } else if confirm {
            format!("{count} gelöscht: {}.", names(&d.drafts))
        } else {
            format!(
                "Noch nichts gelöscht. Endgültig gelöscht würde {count}: {}. Frag die Person und rufe dann mit \
                 confirm: true auf.",
                names(&d.drafts)
            )
        };
        if !d.skipped.is_empty() {
            text.push_str(&format!(
                " Bleibt, weil schon freigegeben oder verschickt: {}.",
                names(&d.skipped)
            ));
        }
        if d.missing > 0 {
            text.push_str(&format!(
                " Nicht gefunden (schon gelöscht oder nicht erreichbar): {}.",
                d.missing
            ));
        }
        let (deleted, would_delete) = if confirm {
            (json!(d.drafts), json!([]))
        } else {
            (json!([]), json!(d.drafts))
        };
        Ok((
            text,
            json!({"deleted": deleted, "would_delete": would_delete, "skipped": d.skipped, "missing": d.missing}),
        ))
    }

    pub(super) async fn draft_copy(&self, a: &Value, umfang: &Umfang) -> Ergebnis {
        let id = nummer(a, "id")?;
        self.versand_pruefen(id, a, umfang).await?;
        self.tag_draft_gate(id, umfang).await?;
        let copy = self
            .store
            .copy_campaign(id, chrono::Utc::now())
            .await
            .map_err(|e: StoreError| message(e))?;
        Ok((
            format!(
                "Inhalt und Empfänger von Newsletter {id} als neuen Entwurf {copy} übernommen. Als Nächstes prüfen, \
                 ändern (entwurf_speichern) und eine Test-Mail senden."
            ),
            json!({"id": copy}),
        ))
    }
}

pub(super) fn tools() -> Vec<Value> {
    let customer = json!({"type": "string", "description": "Name des Kunden (siehe kunden)"});
    let writes = |destructive: bool| json!({"readOnlyHint": false, "destructiveHint": destructive, "openWorldHint": false});
    let reads = json!({"readOnlyHint": true, "openWorldHint": false});
    let code = json!({"type": "string", "description": "Code aus der vorigen Antwort, erst nach dem Ja der Person"});
    let string = |description: &str| json!({"type": "string", "description": description});
    vec![
        json!({"name": "customer_rename", "title": "Kunden umbenennen",
            "description": "Nur für Personen, die alle Kunden verwalten.",
            "inputSchema": {"type": "object", "properties": {
                "customer": customer, "name": string("Neuer Name")
            }, "required": ["customer", "name"]},
            "annotations": writes(false)}),
        json!({"name": "customer_settings", "title": "Einstellungen eines Kunden ansehen",
            "description": "Farbe, Texte der Anmeldeseite, rechtliche Links, Rückmeldungen, Prüfadressen und die Adresse in E-Mails.",
            "inputSchema": {"type": "object", "properties": {"customer": customer}},
            "annotations": reads}),
        json!({"name": "customer_settings_save", "title": "Einstellungen eines Kunden ändern",
            "description": "Nur genannte Felder ändern sich; ein leerer Text stellt die Vorgabe her. Rückmeldungen, \
                            Prüfadressen und die Adresse in E-Mails ändern sich erst nach dem Ja der Person \
                            (confirmation_code). Geheimnisse (Turnstile, Website-Schlüssel) nur in der Verwaltung.",
            "inputSchema": {"type": "object", "properties": {
                "customer": customer,
                "accent_color": string("Farbe, z. B. #0054a3"),
                "heading": string("Überschrift der Anmeldeseite"),
                "intro": string("Einleitung der Anmeldeseite"),
                "button": string("Beschriftung des Knopfs"),
                "topic": string("Thema, das in der Bestätigungs-Mail genannt wird"),
                "privacy_url": string("Link zur Datenschutzerklärung"),
                "imprint_url": string("Link zum Impressum"),
                "feedback_to": string("Adressen für Rückmeldungen, durch Komma getrennt"),
                "test_addresses": string("Prüfadressen für Test-Mails, durch Komma getrennt"),
                "confirmation_mail": {"type": "boolean", "description": "false: Anmeldungen gelten ohne Bestätigungs-Mail"},
                "link_mode": {"type": "string", "enum": ["system", "subdomain", "website"], "description": "Weg der Links in den Mails"},
                "link_host": string("Eigene Subdomain (link_mode subdomain)"),
                "link_url": string("Seite auf der Website (link_mode website)"),
                "confirmation_code": code
            }},
            "annotations": writes(false)}),
        json!({"name": "rights_groups", "title": "Gruppen und Rechte ansehen",
            "description": "Die Gruppen, die Personen Rechte geben (nicht die Adressgruppen, siehe groups).",
            "inputSchema": {"type": "object", "properties": {"customer": customer}},
            "annotations": reads}),
        json!({"name": "rights_group_edit", "title": "Rechtegruppe ändern",
            "description": "Name, Beschreibung oder Rechte einer Gruppe. Rechte erst nach dem Ja der Person \
                            (confirmation_code); niemand vergibt mehr, als er selbst hat.",
            "inputSchema": {"type": "object", "properties": {
                "customer": customer,
                "group": string("Name der Gruppe (siehe rights_groups)"),
                "name": string("Neuer Name"),
                "description": string("Neue Beschreibung"),
                "rights": {"type": "array", "items": {"type": "string"}, "description": "Alle Rechte, die die Gruppe danach hat"},
                "confirmation_code": code
            }, "required": ["group"]},
            "annotations": writes(true)}),
        json!({"name": "draft_copy", "title": "Versand als neuen Entwurf übernehmen",
            "description": "Übernimmt Betreff, Text, HTML und Empfänger eines Newsletters in einen neuen Entwurf; \
                            das Original und sein Bericht bleiben. Verschickt nichts.",
            "inputSchema": {"type": "object", "properties": {
                "customer": customer, "id": {"type": "integer", "description": "Nummer des Newsletters"},
                "newsletter": string("Kennung oder Name des Newsletters; nur nötig, wenn es mehrere gibt")
            }, "required": ["id"]},
            "annotations": writes(false)}),
        json!({"name": "draft_delete", "title": "Entwürfe löschen",
            "description": "Löscht einen oder mehrere Entwürfe endgültig. Freigegebene und verschickte Newsletter \
                            bleiben immer. Ohne confirm passiert nichts: die Antwort nennt die Betreffzeilen; erst \
                            nach dem Ja der Person mit confirm=true aufrufen.",
            "inputSchema": {"type": "object", "properties": {
                "customer": customer,
                "ids": {"type": "array", "items": {"type": "integer"}, "description": "Nummern der Entwürfe (newsletter_liste)"},
                "newsletter": string("Kennung oder Name des Newsletters; nur nötig, wenn es mehrere gibt"),
                "confirm": {"type": "boolean", "description": "Erst nach Zustimmung der Person: endgültig löschen"}
            }, "required": ["ids"]},
            "annotations": writes(true)}),
    ]
}
