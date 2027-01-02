//! Editing later through the assistant: newsletter name and settings, rights groups, a sent campaign as new draft.

use super::assign::message;
use super::{Ergebnis, Server, nummer, text};
use crate::customer::{self, CustomerSettings};
use crate::customer_lifecycle as lifecycle;
use crate::link_address::{self, AddressError, MODE_SUBDOMAIN, MODE_SYSTEM, MODE_WEBSITE};
use crate::mailserver::MANDANT;
use crate::permissions::Scope;
use crate::store::StoreError;
use crate::{benutzer, newsletter};
use serde_json::{Value, json};

/// Answer of a change that waits for the person's yes (same pattern as `person_edit`).
pub(super) fn ask(changes: String, wish: &str, a: &Value) -> Option<Ergebnis> {
    let code = crate::versand::code(&crate::util::sha256_hex(wish.as_bytes()));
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
    /// The newsletter by name or address key, also a deactivated one.
    async fn newsletter_named(&self, wish: &str) -> Result<customer::Customer, String> {
        let wish = wish.trim().to_lowercase();
        customer::list_all(&self.store)
            .await
            .map_err(message)?
            .into_iter()
            .find(|m| m.name.to_lowercase() == wish || m.kennung.as_deref() == Some(wish.as_str()))
            .ok_or_else(|| "Diesen Newsletter gibt es nicht (siehe newsletters).".into())
    }

    pub(super) async fn newsletter_create(&self, a: &Value, user: Option<u64>) -> Ergebnis {
        self.only_superadmin(user).await?;
        let name = text(a, "name")?;
        let address = a.get("address").and_then(Value::as_str);
        let id =
            customer::create_with_address(&self.store, name, address, user, chrono::Utc::now())
                .await
                .map_err(|(_, e)| message(e))?;
        newsletter::abgleichen(&self.store).await.map_err(message)?;
        let url = self.signup_url(id).await?;
        Ok((
            format!(
                "Newsletter „{}“ angelegt, Anmeldeseite: {url}. Als Nächstes: Mailserver und Personen.",
                name.trim()
            ),
            json!({"changed": true, "id": id}),
        ))
    }

    pub(super) async fn newsletter_archive(&self, a: &Value, user: Option<u64>) -> Ergebnis {
        self.only_superadmin(user).await?;
        let customer = self.newsletter_named(text(a, "newsletter")?).await?;
        if let Some(answer) = ask(
            format!(
                "„{}“ stilllegen: keine neuen Anmeldungen, keine Versände (auch geplante nicht), dort kann \
                 niemand mehr etwas ansehen oder ändern. Abmelde-Links gehen weiter. Jederzeit wieder \
                 einschaltbar.",
                customer.name
            ),
            &format!("newsletter_archive:{}", customer.id),
            a,
        ) {
            return answer;
        }
        lifecycle::archive(&self.store, customer.id, "mcp", user, chrono::Utc::now())
            .await
            .map_err(message)?;
        Ok((
            format!(
                "„{}“ ist stillgelegt. Anmeldungen und Versände sind aus, Abmelde-Links gehen weiter.",
                customer.name
            ),
            json!({"changed": true}),
        ))
    }

    pub(super) async fn newsletter_restore(&self, a: &Value, user: Option<u64>) -> Ergebnis {
        self.only_superadmin(user).await?;
        let customer = self.newsletter_named(text(a, "newsletter")?).await?;
        lifecycle::restore(&self.store, customer.id, "mcp", user, chrono::Utc::now())
            .await
            .map_err(message)?;
        Ok((
            format!(
                "„{}“ ist wieder eingeschaltet. Angehaltene Versände bitte von Hand fortsetzen.",
                customer.name
            ),
            json!({"changed": true}),
        ))
    }

    pub(super) async fn newsletter_consent_proofs(&self, a: &Value, user: Option<u64>) -> Ergebnis {
        self.only_superadmin(user).await?;
        let customer = self.newsletter_named(text(a, "newsletter")?).await?;
        let csv = lifecycle::consent_proofs_csv(&self.store, customer.id)
            .await
            .map_err(message)?;
        Ok((
            format!(
                "Einwilligungs-Nachweise von „{}“ ({} Zeilen):\n{csv}",
                customer.name,
                csv.lines().count().saturating_sub(1)
            ),
            json!({"csv": csv}),
        ))
    }

    /// Without `code`: preview, and a code goes to the person by email. With the code: deletes.
    pub(super) async fn newsletter_delete(&self, a: &Value, user: Option<u64>) -> Ergebnis {
        self.only_superadmin(user).await?;
        let customer = self.newsletter_named(text(a, "newsletter")?).await?;
        let preview = lifecycle::deletion(&self.store, customer.id)
            .await
            .map_err(message)?;
        let now = chrono::Utc::now();
        let Some(code) = a["code"].as_str() else {
            let to = self
                .send_delete_code(&preview.name, customer.id, user)
                .await?;
            let persons = if preview.persons.is_empty() {
                String::new()
            } else {
                format!(
                    " Personen, die es nur hier gibt: {}.",
                    preview.persons.join(", ")
                )
            };
            return Ok((
                format!(
                    "„{}“ endgültig löschen (nicht rückgängig zu machen): {} Empfänger samt \
                     Einwilligungs-Nachweisen, {} Versände, dazu Fotos, Formulare, Tags, Mailserver und \
                     Website-Schlüssel.{persons} Vorher die Nachweise sichern (newsletter_consent_proofs). \
                     Noch nichts gelöscht: Ein Code ging per E-Mail an {to}. Frag die Person danach und rufe \
                     erst dann mit code erneut auf.",
                    preview.name, preview.recipients, preview.campaigns
                ),
                json!({"deleted": false, "preview": preview}),
            ));
        };
        lifecycle::check_delete_code(&self.store, customer.id, user, code, now)
            .await
            .map_err(message)?;
        let done = lifecycle::delete(&self.store, customer.id, &preview.name, "mcp", user, now)
            .await
            .map_err(message)?;
        Ok((
            format!(
                "„{}“ wurde gelöscht: {} Empfänger und {} Personen wurden entfernt.",
                done.name,
                done.recipients,
                done.persons.len()
            ),
            json!({"deleted": true}),
        ))
    }

    /// Mails a new deletion code to the signed-in person; over stdio (local tests) to the first test address of the
    /// first customer. Returns the address.
    async fn send_delete_code(
        &self,
        name: &str,
        id: u64,
        user: Option<u64>,
    ) -> Result<String, String> {
        let first = self.store.fuer(MANDANT);
        let to: String = match user {
            Some(user) => sqlx::query_scalar("SELECT email FROM users WHERE id = ?")
                .bind(user)
                .fetch_one(self.store.pool())
                .await
                .map_err(|e| e.to_string())?,
            None => first
                .customer()
                .await
                .map_err(message)?
                .test_addresses()
                .into_iter()
                .next()
                .ok_or("Keine Prüfadresse eingetragen (in der Verwaltung unter Einstellungen).")?,
        };
        let server = first
            .mailserver_standard(MANDANT)
            .await
            .map_err(message)?
            .ok_or(crate::versand::KEIN_MAILSERVER)?;
        let code = lifecycle::new_delete_code(&self.store, id, user, chrono::Utc::now())
            .await
            .map_err(message)?;
        let mail = crate::mailer::Mail {
            to: to.clone(),
            subject: "Code zum endgültigen Löschen".into(),
            body: format!(
                "Guten Tag,\n\nder Assistent soll den Newsletter „{name}“ endgültig löschen. Das lässt sich nicht \
                 rückgängig machen.\n\nCode: {code}\n\nNennen Sie den Code nur, wenn Sie das wirklich wollen. \
                 Er gilt 30 Minuten.\n"
            ),
            headers: vec![],
            html: None,
            inline: vec![],
        };
        self.mailer
            .send(&server, mail)
            .await
            .map_err(|_| "Die E-Mail mit dem Code ging nicht raus. Bitte den Mailserver prüfen.")?;
        Ok(to)
    }

    pub(super) async fn newsletter_rename(&self, a: &Value, user: Option<u64>) -> Ergebnis {
        self.only_superadmin(user).await?;
        let name = text(a, "name")?;
        let customer = self.newsletter_named(text(a, "newsletter")?).await?;
        customer::rename(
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

    async fn signup_url(&self, id: u64) -> Result<String, String> {
        let m = self.store.fuer(id).customer().await.map_err(message)?;
        Ok(m.signup_url(&self.settings.public_url))
    }

    /// Changes the address of the signup page; the ones before stay valid.
    pub(super) async fn newsletter_address_set(&self, a: &Value, user: Option<u64>) -> Ergebnis {
        self.only_superadmin(user).await?;
        let address = text(a, "address")?;
        let customer = self.newsletter_named(text(a, "newsletter")?).await?;
        customer::update(
            &self.store,
            customer.id,
            &customer.name,
            Some(address),
            "mcp",
            user,
            chrono::Utc::now(),
        )
        .await
        .map_err(|(_, e)| message(e))?;
        let url = self.signup_url(customer.id).await?;
        Ok((
            format!(
                "Anmeldeseite von „{}“: {url}. Links in bereits verschickten Mails gelten weiter.",
                customer.name
            ),
            json!({"changed": true, "url": url}),
        ))
    }

    pub(super) async fn newsletter_settings(&self) -> Ergebnis {
        let k = self.store.customer().await.map_err(message)?;
        let texts = k.texts();
        let confirmation_mail = newsletter::bestaetigungsmail(&self.store)
            .await
            .map_err(message)?;
        let settings = json!({
            "newsletter": k.name,
            "accent_color": k.color(),
            "consent_version": newsletter::einwilligung_version(&self.store).await.map_err(message)?,
            "topic": texts.topic,
            "privacy_url": k.datenschutz_url,
            "imprint_url": k.impressum_url,
            "contact_name": k.contact_name,
            "contact_street": k.contact_street,
            "contact_city": k.contact_city,
            "contact_phone": k.contact_phone,
            "contact_email": k.contact_email,
            "contact_website": k.contact_website,
            "logo_media_id": k.logo_media_id,
            "logo_dark_media_id": k.logo_dark_media_id,
            "font": k.font.as_deref().unwrap_or("sans"),
            "symbol_media_id": k.symbol_media_id,
            "share_title": k.share_title,
            "share_description": k.share_description,
            "share_media_id": k.share_media_id,
            "link_preview": crate::link_preview::of(
                &self.store,
                &k,
                &self.settings.public_url,
                &crate::web::sender_name(&self.store, k.id).await,
                false,
            )
            .await,
            "feedback_to": k.rueckmeldung_an,
            "test_addresses": k.pruefadressen,
            "confirmation_mail": confirmation_mail,
            "signup_page": k.signup_page,
            "already_subscribed_mail": k.already_subscribed_mail,
            "link_mode": k.link_mode,
            "link_url": k.link_url,
            "storage_limit_mb": k.storage_limit_mb,
            "storage_used_bytes": self.store.media_bytes().await.map_err(|e| e.to_string())?,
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
    pub(super) async fn newsletter_settings_save(&self, a: &Value, user: Option<u64>) -> Ergebnis {
        // Refused, not ignored: an assistant must not believe the signup page changed.
        if ["heading", "intro", "button"]
            .iter()
            .any(|f| !a[*f].is_null())
        {
            return Err(
                "Die Texte der Anmeldeseite stehen jetzt in der Seite selbst: signup_mail_read, \
                        signup_mail_save und signup_mail_publish mit kind \"page_signup\"."
                    .into(),
            );
        }
        if ["link_mode", "link_host", "link_url"]
            .iter()
            .any(|f| !a[*f].is_null())
        {
            return Err("Die Adresse in E-Mails ändert link_address_set.".into());
        }
        // Only who manages all newsletters; refused before anything changes.
        let storage_limit = match &a["storage_limit_mb"] {
            Value::Null => None,
            v => {
                self.only_superadmin(user).await?;
                Some(customer::check_storage_limit(
                    v.as_u64().unwrap_or_default(),
                )?)
            }
        };
        let field = |name: &str| a[name].as_str().map(str::to_string);
        let input = CustomerSettings {
            akzentfarbe: field("accent_color"),
            thema: field("topic"),
            datenschutz_url: field("privacy_url"),
            impressum_url: field("imprint_url"),
            contact_name: field("contact_name"),
            contact_street: field("contact_street"),
            contact_city: field("contact_city"),
            contact_phone: field("contact_phone"),
            contact_email: field("contact_email"),
            contact_website: field("contact_website"),
            logo_media_id: a["logo_media_id"]
                .as_u64()
                .map(|id| id.to_string())
                .or_else(|| field("logo_media_id")),
            logo_dark_media_id: a["logo_dark_media_id"]
                .as_u64()
                .map(|id| id.to_string())
                .or_else(|| field("logo_dark_media_id")),
            font: field("font"),
            symbol_media_id: a["symbol_media_id"]
                .as_u64()
                .map(|id| id.to_string())
                .or_else(|| field("symbol_media_id")),
            share_title: field("share_title"),
            share_description: field("share_description"),
            share_media_id: a["share_media_id"]
                .as_u64()
                .map(|id| id.to_string())
                .or_else(|| field("share_media_id")),
            rueckmeldung_an: field("feedback_to"),
            pruefadressen: field("test_addresses"),
            bestaetigungsmail: a["confirmation_mail"].as_bool(),
            signup_page: a["signup_page"].as_bool(),
            already_subscribed_mail: a["already_subscribed_mail"].as_bool(),
            ..CustomerSettings::default()
        }
        .validate()?;
        // Where mails go and where their links point changes only after the person's yes.
        let sensitive: Vec<String> = [
            ("feedback_to", "Rückmeldungen an"),
            ("test_addresses", "Test-Mails an"),
        ]
        .into_iter()
        .filter_map(|(name, label)| a[name].as_str().map(|v| format!("{label}: {v}")))
        .chain(
            a["signup_page"]
                .as_bool()
                .map(|on| format!("Anmeldeseite: {}", if on { "an" } else { "aus" })),
        )
        .collect();
        let mut sensitive = sensitive;
        if input.bestaetigungsmail == Some(false) {
            sensitive.push(super::MAIL_OFF_WARNING.into());
        }
        let customer = self.store.customer().await.map_err(message)?;
        if !sensitive.is_empty() {
            let changes = format!("{} – {}", customer.name, sensitive.join("; "));
            let wish = format!("{}\n{changes}", customer.id);
            if let Some(answer) = ask(changes, &wish, a) {
                return answer;
            }
        }
        customer::save_settings_via(
            &self.store,
            &input,
            &self.key,
            "mcp",
            user,
            chrono::Utc::now(),
        )
        .await
        .map_err(message)?;
        if let Some(mb) = storage_limit {
            customer::set_storage_limit(
                &self.store,
                customer.id,
                mb,
                "mcp",
                user,
                chrono::Utc::now(),
            )
            .await
            .map_err(message)?;
        }
        Ok((
            format!("Einstellungen von {} gespeichert.", customer.name),
            json!({"changed": true}),
        ))
    }

    /// The address the links in mails of a newsletter use: the one way to set it, after the person's yes.
    pub(super) async fn link_address_set(&self, a: &Value) -> Ergebnis {
        let mode = text(a, "mode")?;
        let (entry, shown) = match mode {
            MODE_SYSTEM => ("", "Adresse des Newsletter-Systems".to_string()),
            MODE_SUBDOMAIN => {
                let host = text(a, "host")?;
                (host, format!("eigene Domain {host}"))
            }
            MODE_WEBSITE => {
                let url = text(a, "url")?;
                (url, format!("Seite auf der Website {url}"))
            }
            _ => return Err("mode ist system, subdomain oder website.".into()),
        };
        let customer = self.store.customer().await.map_err(message)?;
        let changes = format!("{} – Adresse in E-Mails: {shown}", customer.name);
        let wish = format!("{}\n{changes}", customer.id);
        if let Some(answer) = ask(changes, &wish, a) {
            return answer;
        }
        let now = chrono::Utc::now();
        let id = customer.id;
        match mode {
            MODE_SUBDOMAIN => {
                let host = self
                    .link_checker()
                    .subdomain(id, entry)
                    .await
                    .map_err(address_problem)?;
                link_address::set_subdomain(&self.store, id, &host, now).await
            }
            MODE_WEBSITE => {
                let url = self
                    .link_checker()
                    .page(id, entry)
                    .await
                    .map_err(address_problem)?;
                link_address::set_website(&self.store, id, &url, now).await
            }
            _ => link_address::set_system(&self.store, id).await,
        }
        .map_err(message)?;
        let customer = self.store.customer().await.map_err(message)?;
        let url = customer.base_url(&self.settings.public_url);
        Ok((
            format!("Adresse in E-Mails von {}: {url}.", customer.name),
            json!({"changed": true, "url": url}),
        ))
    }

    pub(super) async fn roles(&self) -> Ergebnis {
        let roles = benutzer::roles(&self.store).await.map_err(message)?;
        let lines: Vec<String> = roles
            .iter()
            .map(|r| {
                format!(
                    "{}: {} ({} {}; Rechte: {})",
                    r.name,
                    r.description,
                    r.members,
                    if r.members == 1 { "Person" } else { "Personen" },
                    r.rights.join(", ")
                )
            })
            .collect();
        let all: Vec<&str> = crate::benutzer::RECHTE.iter().map(|r| r.0).collect();
        let data: Vec<Value> = roles
            .iter()
            .map(|r| {
                json!({"name": r.name, "description": r.description, "rights": r.rights,
                       "people": r.members})
            })
            .collect();
        Ok((lines.join("\n"), json!({"roles": data, "rights": all})))
    }

    async fn role_named(&self, name: &str) -> Result<benutzer::Role, String> {
        let wanted = name.trim().to_lowercase();
        benutzer::roles(&self.store)
            .await
            .map_err(message)?
            .into_iter()
            .find(|r| r.name.to_lowercase() == wanted)
            .ok_or_else(|| "Diese Rolle gibt es nicht (siehe roles).".to_string())
    }

    pub(super) async fn role_save(&self, a: &Value, user: Option<u64>) -> Ergebnis {
        let rights = match a.get("rights").filter(|v| !v.is_null()) {
            None => None,
            Some(list) => {
                let list = list.as_array().ok_or("rights muss eine Liste sein")?;
                let rights: Option<Vec<&str>> = list.iter().map(Value::as_str).collect();
                Some(rights.ok_or("rights muss eine Liste von Namen sein")?)
            }
        };
        let now = chrono::Utc::now();
        let Some(wanted) = a["role"].as_str() else {
            let name = text(a, "name")?.trim();
            let rights = rights.ok_or("rights fehlt")?;
            let changes = format!("Neue Rolle „{name}“ – Rechte: {}", rights.join(", "));
            if let Some(answer) = ask(changes.clone(), &changes, a) {
                return answer;
            }
            let description = a["description"].as_str().unwrap_or_default();
            benutzer::create_role(&self.store, name, description, &rights, "mcp", user, now)
                .await
                .map_err(message)?;
            return Ok((
                format!("Rolle „{name}“ angelegt."),
                json!({"changed": true}),
            ));
        };
        let role = self.role_named(wanted).await?;
        let name = a["name"].as_str().unwrap_or(&role.name);
        let description = a["description"].as_str().unwrap_or(&role.description);
        let renamed = name != role.name || description != role.description;
        if let Some(rights) = &rights {
            let mut changes = format!(
                "Rolle „{}“ – Rechte: {} → {}. Gilt sofort überall, wo die Rolle vergeben ist.",
                role.name,
                role.rights.join(", "),
                rights.join(", ")
            );
            if name != role.name {
                changes.push_str(&format!(" Neuer Name: „{}“.", name.trim()));
            }
            if description != role.description {
                changes.push_str(&format!(" Neue Beschreibung: „{}“.", description.trim()));
            }
            let wish = format!("{}\n{changes}", role.id);
            if let Some(answer) = ask(changes, &wish, a) {
                return answer;
            }
        }
        if rights.is_some() || renamed {
            benutzer::change_role(
                &self.store,
                role.id,
                rights.as_deref(),
                renamed.then_some((name, description)),
                "mcp",
                user,
                now,
            )
            .await
            .map_err(message)?;
        }
        Ok((
            format!("Rolle „{}“ gespeichert.", name.trim()),
            json!({"changed": true}),
        ))
    }

    pub(super) async fn role_delete(&self, a: &Value, user: Option<u64>) -> Ergebnis {
        let role = self.role_named(text(a, "role")?).await?;
        let changes = format!("Rolle „{}“ löschen.", role.name);
        let wish = format!("delete {}", role.id);
        if let Some(answer) = ask(changes, &wish, a) {
            return answer;
        }
        benutzer::delete_role(&self.store, role.id, "mcp", user, chrono::Utc::now())
            .await
            .map_err(message)?;
        Ok((
            format!("Rolle „{}“ gelöscht.", role.name),
            json!({"changed": true}),
        ))
    }

    /// Deletes drafts for good, only after the person said yes (`confirm`).
    pub(super) async fn draft_delete(
        &self,
        a: &Value,
        umfang: &Scope,
        user: Option<u64>,
    ) -> Ergebnis {
        let ids: Vec<u64> = a["ids"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_u64)
            .collect();
        if ids.is_empty() || ids.len() > 200 {
            return Err("ids: 1 bis 200 Nummern von Entwürfen (siehe campaign_list).".into());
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

    pub(super) async fn draft_copy(&self, a: &Value, umfang: &Scope) -> Ergebnis {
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
                "Inhalt und Empfänger von Versand {id} als neuen Entwurf {copy} übernommen. Als Nächstes prüfen, \
                 ändern (entwurf_speichern) und eine Test-Mail senden."
            ),
            json!({"id": copy}),
        ))
    }
}

pub(super) fn tools() -> Vec<Value> {
    let newsletter = json!({"type": "string", "description": "Name des Newsletters; nur nötig, wenn es mehrere gibt (siehe newsletters)"});
    let writes = |destructive: bool| json!({"readOnlyHint": false, "destructiveHint": destructive, "openWorldHint": false});
    let reads = json!({"readOnlyHint": true, "openWorldHint": false});
    let code = json!({"type": "string", "description": "Code aus der vorigen Antwort, erst nach dem Ja der Person"});
    let string = |description: &str| json!({"type": "string", "description": description});
    vec![
        json!({"name": "newsletter_rename", "title": "Newsletter umbenennen",
            "description": "Nur für Personen, die alle Newsletter verwalten.",
            "inputSchema": {"type": "object", "properties": {
                "newsletter": newsletter, "name": string("Neuer Name")
            }, "required": ["newsletter", "name"]},
            "annotations": writes(false)}),
        json!({"name": "newsletter_address_set", "title": "Adresse der Anmeldeseite ändern",
            "description": "Ändert den Kurznamen in der Adresse der Anmeldeseite (…/c/<kurzname>/subscribe). Frühere \
                            Adressen und Links in verschickten Mails bleiben gültig. Eine eigene Domain richtet man in \
                            der Verwaltung unter Einstellungen ein. Nur für Personen, die alle Newsletter verwalten.",
            "inputSchema": {"type": "object", "properties": {
                "newsletter": newsletter,
                "address": string("Neuer Kurzname: kleine Buchstaben, Ziffern und Bindestriche, höchstens 40 Zeichen")
            }, "required": ["newsletter", "address"]},
            "annotations": writes(false)}),
        json!({"name": "newsletter_create", "title": "Newsletter anlegen",
            "description": "Nur für Personen, die alle Newsletter verwalten.",
            "inputSchema": {"type": "object", "properties": {"name": string("Name des Newsletters"),
                "address": string("Kurzname in der Adresse der Anmeldeseite; ohne Angabe aus dem Namen")}, "required": ["name"]},
            "annotations": writes(false)}),
        json!({"name": "newsletter_archive", "title": "Newsletter stilllegen",
            "description": "Keine Anmeldungen und Versände mehr, umkehrbar; alle Daten bleiben. Erst nach dem Ja der \
                            Person (confirmation_code). Nur für Personen, die alle Newsletter verwalten.",
            "inputSchema": {"type": "object", "properties": {"newsletter": newsletter, "confirmation_code": code},
                "required": ["newsletter"]},
            "annotations": writes(true)}),
        json!({"name": "newsletter_restore", "title": "Newsletter wieder einschalten",
            "description": "Schaltet einen stillgelegten Newsletter wieder ein. Nur für Personen, die alle Newsletter \
                            verwalten.",
            "inputSchema": {"type": "object", "properties": {"newsletter": newsletter}, "required": ["newsletter"]},
            "annotations": writes(false)}),
        json!({"name": "newsletter_consent_proofs", "title": "Einwilligungs-Nachweise eines Newsletters",
            "description": "Alle Nachweise als CSV (mit IP-Adressen), zum Sichern vor dem Löschen. Nur für Personen, \
                            die alle Newsletter verwalten.",
            "inputSchema": {"type": "object", "properties": {"newsletter": newsletter}, "required": ["newsletter"]},
            "annotations": reads}),
        json!({"name": "newsletter_delete", "title": "Newsletter endgültig löschen",
            "description": "Löscht einen Newsletter mit allem, nicht rückgängig zu machen (auch ohne vorheriges Stilllegen). Erst ohne code \
                            aufrufen: zeigt, was gelöscht wird, und schickt der Person einen Code per E-Mail. Nur \
                            für Personen, die alle Newsletter verwalten.",
            "inputSchema": {"type": "object", "properties": {"newsletter": newsletter,
                "code": string("Code aus der E-Mail an die Person")}, "required": ["newsletter"]},
            "annotations": writes(true)}),
        json!({"name": "newsletter_settings", "title": "Einstellungen eines Newsletters ansehen",
            "description": "Ob die Anmeldeseite an ist, Farbe, Thema, rechtliche Links, Kontaktdaten, Logo (hell und dunkel), Schrift, Link-Vorschau, Rückmeldungen, Prüfadressen und die Adresse in E-Mails. Die Anmeldeseite selbst: signup_mail_read mit kind page_signup.",
            "inputSchema": {"type": "object", "properties": {"newsletter": newsletter}},
            "annotations": reads}),
        json!({"name": "newsletter_settings_save", "title": "Einstellungen eines Newsletters ändern",
            "description": "Nur genannte Felder ändern sich; ein leerer Text stellt die Vorgabe her. Anmeldeseite an/aus, \
                            Rückmeldungen und Prüfadressen ändern sich erst nach dem Ja der Person \
                            (confirmation_code). Die Adresse in E-Mails ändert link_address_set. Den Website-Schlüssel gibt es nur in der Verwaltung; Site Key und Secret Key von \
                            Cloudflare Turnstile gehören zum Formular (optin_way_save).",
            "inputSchema": {"type": "object", "properties": {
                "newsletter": newsletter,
                "accent_color": string("Farbe, z. B. #0054a3"),
                "topic": string("Thema, das in der Bestätigungs-Mail genannt wird"),
                "privacy_url": string("Link zur Datenschutzerklärung"),
                "imprint_url": string("Link zum Impressum"),
                "contact_name": string("Kontaktdaten im Fuß der Systemmails und Leserseiten: Name oder Einrichtung"),
                "contact_street": string("Kontaktdaten: Straße und Hausnummer"),
                "contact_city": string("Kontaktdaten: PLZ und Ort"),
                "contact_phone": string("Kontaktdaten: Telefon"),
                "contact_email": string("Kontaktdaten: E-Mail"),
                "contact_website": string("Kontaktdaten: Website mit https://"),
                "logo_media_id": string("Logo der Systemmails und Leserseiten: Nummer eines Bildes aus den Medien; leer entfernt es"),
                "logo_dark_media_id": string("Logo für dunklen Hintergrund: Nummer eines Bildes aus den Medien; leer entfernt es"),
                "font": {"type": "string", "enum": ["sans", "serif", "verdana", ""], "description": "Schrift der Leserseiten und Mails; leer: ohne Serifen"},
                "symbol_media_id": string("Symbol der Leserseiten (Browser-Tab, Home-Bildschirm): Nummer eines möglichst quadratischen Bildes aus den Medien (hochladen mit media_upload); leer zeigt den Anfangsbuchstaben auf der Akzentfarbe"),
                "share_title": string("Titel der Link-Vorschau (Messenger, soziale Netze), bis 100 Zeichen; leer: Name des Newsletters"),
                "share_description": string("Beschreibung der Link-Vorschau, bis 200 Zeichen; leer: keine"),
                "share_media_id": string("Bild der Link-Vorschau: Nummer eines Bildes aus den Medien, am besten 1200×630; leer: das Logo"),
                "feedback_to": string("Adressen für Rückmeldungen, durch Komma getrennt"),
                "test_addresses": string("Prüfadressen für Test-Mails, durch Komma getrennt"),
                "confirmation_mail": {"type": "boolean", "description": "false: Anmeldungen gelten ohne Bestätigungs-Mail"},
                "signup_page": {"type": "boolean", "description": "false: keine Anmeldeseite (neutrale Seite); Opt-in-Formulare, Bestätigungs- und Abmelde-Links bleiben. Erst nach dem Ja der Person"},
                "already_subscribed_mail": {"type": "boolean", "description": "true (Vorgabe): Wer schon angemeldet ist und sich über Anmeldeseite, Website oder ein Formular ohne Tag erneut einträgt, bekommt die Mail „Sie sind bereits angemeldet“ (höchstens eine je Adresse und 24 Stunden). false: keine Mail. Formulare mit Tag schicken sie immer"},
                "storage_limit_mb": {"type": "integer", "minimum": 1, "description": "Speichergrenze für Bilder und PDFs in MB (Vorgabe 500). Nur für Personen, die alle Newsletter verwalten"},
                "confirmation_code": code
            }},
            "annotations": writes(false)}),
        json!({"name": "link_address_set", "title": "Adresse in E-Mails setzen",
            "description": "Über welche Adresse die Links zum Bestätigen und Abmelden in den Mails eines Newsletters laufen: \
                            system (Adresse des Newsletter-Systems), subdomain (eigene Domain mit CNAME) oder website (Seite \
                            auf der eigenen Website, PHP). Wird vor dem Speichern geprüft; erst nach dem Ja der Person \
                            (confirmation_code). In der Verwaltung: „Domains & Website“.",
            "inputSchema": {"type": "object", "properties": {
                "newsletter": newsletter,
                "mode": {"type": "string", "enum": ["system", "subdomain", "website"]},
                "host": string("Eigene Domain (mode subdomain)"),
                "url": string("Seite auf der Website (mode website)"),
                "confirmation_code": code
            }, "required": ["mode"]},
            "annotations": writes(false)}),
        json!({"name": "roles", "title": "Rollen ansehen",
            "description": "Die Rollen mit ihren Rechten. Eine Person bekommt eine Rolle je Newsletter (nicht die \
                            Adressgruppen, siehe groups).",
            "inputSchema": {"type": "object", "properties": {}},
            "annotations": reads}),
        json!({"name": "role_save", "title": "Rolle anlegen oder ändern",
            "description": "Ohne role entsteht eine neue Rolle (name und rights). Neue Rolle und Rechte erst nach dem \
                            Ja der Person (confirmation_code); niemand vergibt mehr, als er selbst hat.",
            "inputSchema": {"type": "object", "properties": {
                "role": string("Name der bestehenden Rolle (siehe roles)"),
                "name": string("Name (neu oder neuer Name)"),
                "description": string("Beschreibung"),
                "rights": {"type": "array", "items": {"type": "string"}, "description": "Alle Rechte, die die Rolle danach hat"},
                "confirmation_code": code
            }},
            "annotations": writes(true)}),
        json!({"name": "role_delete", "title": "Rolle löschen",
            "description": "Löscht eine Rolle, die niemand hat. Erst nach dem Ja der Person (confirmation_code).",
            "inputSchema": {"type": "object", "properties": {
                "role": string("Name der Rolle (siehe roles)"),
                "confirmation_code": code
            }, "required": ["role"]},
            "annotations": writes(true)}),
        json!({"name": "draft_copy", "title": "Versand als neuen Entwurf übernehmen",
            "description": "Übernimmt Betreff, Text, HTML und Empfänger eines Versands in einen neuen Entwurf; \
                            das Original und sein Bericht bleiben. Verschickt nichts.",
            "inputSchema": {"type": "object", "properties": {
                "newsletter": newsletter, "id": {"type": "integer", "description": "Nummer des Versands"}
            }, "required": ["id"]},
            "annotations": writes(false)}),
        json!({"name": "draft_delete", "title": "Entwürfe löschen",
            "description": "Löscht einen oder mehrere Entwürfe endgültig. Freigegebene und verschickte Newsletter \
                            bleiben immer. Ohne confirm passiert nichts: die Antwort nennt die Betreffzeilen; erst \
                            nach dem Ja der Person mit confirm=true aufrufen.",
            "inputSchema": {"type": "object", "properties": {
                "newsletter": newsletter,
                "ids": {"type": "array", "items": {"type": "integer"}, "description": "Nummern der Entwürfe (campaign_list)"},
                "confirm": {"type": "boolean", "description": "Erst nach Zustimmung der Person: endgültig löschen"}
            }, "required": ["ids"]},
            "annotations": writes(true)}),
    ]
}
