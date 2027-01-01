//! People for the assistant: what the administration shows and changes. Who manages all newsletters reaches everyone;
//! who manages people at one newsletter reaches the people of that one, with the checks of the administration.
//! Locally over stdio (no person) everything is allowed.

use super::assign::{find, message, strings};
use super::{Ergebnis, Server, text};
use crate::benutzer::{self, StatisticsLevel, einladung_ttl, konto_mandant};
use crate::people::{self, Page};
use crate::verwaltung::{LinkArt, accent_of, address_changed_mail, link_mail, zugang_mail};
use serde_json::{Value, json};

pub(super) fn tools() -> Vec<Value> {
    let newsletter = json!({"type": "string",
        "description": "Name of the newsletter, for who manages people at more than one but not all"});
    vec![
        json!({
            "name": "person",
            "title": "Show a person",
            "description": "Everything about one person with access to the administration: state, newsletters and \
                            groups, sign-in, devices and the latest changes. Who manages people at one newsletter \
                            sees its people only.",
            "inputSchema": {"type": "object", "properties": {
                "email": {"type": "string", "description": "Sign-in address of the person (see people)"},
                "newsletter": newsletter
            }, "required": ["email"]},
            "annotations": {"readOnlyHint": true, "openWorldHint": false}
        }),
        json!({
            "name": "person_edit",
            "title": "Edit a person",
            "description": "Changes a person's name, sign-in address, statistics level or the right to manage all \
                            newsletters, in every state. A new address or that right needs confirmation_code: without it nothing changes, \
                            you get the code; show the user what will change and call again only after they agreed. \
                            Who already signs in hears about a new address at the old one. Newsletters and groups: \
                            person_newsletters. Only on explicit request.",
            "inputSchema": {"type": "object", "properties": {
                "email": {"type": "string", "description": "Sign-in address of the person now"},
                "name": {"type": "string"},
                "new_email": {"type": "string"},
                "manages_all": {"type": "boolean", "description": "May manage all newsletters"},
                "newsletter": newsletter,
                "statistics_level": {"type": "string", "enum": ["simple", "detailed"],
                    "description": "Statistics the person gets: simple (a few totals) or detailed (also the course over time, days and reasons)"},
                "confirmation_code": {"type": "string"}
            }, "required": ["email"]},
            "annotations": {"readOnlyHint": false, "destructiveHint": true, "openWorldHint": true}
        }),
        json!({
            "name": "person_create",
            "title": "Create a person",
            "description": "Creates a person with access to a newsletter and, unless send_invitation is false, mails \
                            them the invitation. Without the mail the link to pass on is only shown in the \
                            administration, on the person's page, never here. An address that already has an access \
                            is added to the newsletter. Only on explicit request.",
            "inputSchema": {"type": "object", "properties": {
                "email": {"type": "string", "description": "Sign-in address of the new person"},
                "name": {"type": "string"},
                "newsletter": {"type": "string", "description": "Name of the newsletter"},
                "roles": {"type": "array", "items": {"type": "string"}, "description": "Role names at the newsletter (see roles)"},
                "send_invitation": {"type": "boolean", "description": "Mail the invitation (default true)"}
            }, "required": ["email", "name", "newsletter", "roles"]},
            "annotations": {"readOnlyHint": false, "destructiveHint": false, "openWorldHint": true}
        }),
        json!({
            "name": "person_access",
            "title": "Lock, sign out, invite or reset a person",
            "description": "Locks the access, signs the person out on all devices (sessions, remembered devices, \
                            assistants), mails the invitation again (send_setup_link, only while the access was never \
                            set up) or resets the access (reset_access: a link by mail; once used, the old password \
                            and passkeys are gone). Unlock with person_newsletters. Only on explicit request.",
            "inputSchema": {"type": "object", "properties": {
                "email": {"type": "string", "description": "Sign-in address of the person"},
                "action": {"type": "string", "enum": ["lock", "sign_out_everywhere", "send_setup_link", "reset_access"]},
                "newsletter": newsletter
            }, "required": ["email", "action"]},
            "annotations": {"readOnlyHint": false, "destructiveHint": true, "openWorldHint": true}
        }),
    ]
}

fn summary(p: &Page) -> String {
    let person = &p.person;
    let state = match (person.removed, person.blocked, person.set_up) {
        (true, ..) => "entfernt",
        (_, true, _) => "gesperrt",
        (_, _, false) => "noch nicht eingerichtet",
        _ => "aktiv",
    };
    let statistics = person.statistics_level.label();
    let customers: Vec<String> = p
        .customers
        .iter()
        .filter(|k| k.member)
        .map(|k| format!("{} [{}]", k.name, k.selected.join(", ")))
        .collect();
    let mut out = format!(
        "{} ({}), {state}{}\nStatistiken: {statistics}\nNewsletter: {}",
        person.name,
        person.email,
        if person.manages_all {
            ", verwaltet alle Newsletter"
        } else {
            ""
        },
        customers.join(", ")
    );
    out.push_str(&format!(
        "\nAngemeldet auf {} Geräten, {} gemerkte Geräte, Assistenten: {}",
        p.devices.sessions.len(),
        p.devices.remembered,
        if p.devices.assistants.is_empty() {
            "keine".into()
        } else {
            p.devices.assistants.join(", ")
        }
    ));
    out
}

impl Server {
    pub(super) async fn person_tool(&self, name: &str, a: &Value, user: Option<u64>) -> Ergebnis {
        match name {
            "people" => self.people(a, user).await,
            "person" => self.person(a, user).await,
            "person_edit" => self.person_edit(a, user).await,
            "person_access" => self.person_access(a, user).await,
            "person_create" => self.person_create(a, user).await,
            _ => self.person_newsletters(a, user).await,
        }
    }

    /// `None`: everybody exists for the caller. Otherwise only the people of this newsletter; the tool was let
    /// through for it with the right to manage people there.
    pub(super) async fn people_limit(&self, user: Option<u64>) -> Option<u64> {
        (self.only_superadmin(user).await.is_err()).then(|| self.store.mandant())
    }

    /// The person behind the address. Outside the limit the answer is the one for an unknown address.
    pub(super) async fn person_id(&self, email: &str, limit: Option<u64>) -> Result<u64, String> {
        let id = self.user_by_email(email).await?;
        if let Some(customer) = limit {
            let member = crate::people::memberships(&self.store, id)
                .await
                .map_err(message)?
                .contains(&customer);
            if !member {
                return Err("Diese Person gibt es nicht (siehe people).".into());
            }
        }
        Ok(id)
    }

    pub(super) async fn person(&self, a: &Value, user: Option<u64>) -> Ergebnis {
        let limit = self.people_limit(user).await;
        let id = self.person_id(text(a, "email")?, limit).await?;
        let page = people::page(&self.store, id, user, chrono::Utc::now())
            .await
            .map_err(message)?;
        Ok((summary(&page), json!(page)))
    }

    pub(super) async fn person_edit(&self, a: &Value, user: Option<u64>) -> Ergebnis {
        let limit = self.people_limit(user).await;
        let id = self.person_id(text(a, "email")?, limit).await?;
        if limit.is_some() && a["manages_all"].is_boolean() {
            self.only_superadmin(user).await?;
        }
        let now = chrono::Utc::now();
        let before = benutzer::benutzer(&self.store, id).await.map_err(message)?;
        let name = a["name"].as_str().filter(|n| n.trim() != before.name);
        let new_email = a["new_email"].as_str();
        let manages_all = a["manages_all"]
            .as_bool()
            .filter(|on| *on != before.superadmin);
        let level = match a["statistics_level"].as_str() {
            Some(text) => Some(
                StatisticsLevel::parse(text).ok_or("statistics_level ist simple oder detailed.")?,
            ),
            None => None,
        }
        .filter(|level| *level != before.statistics_level);
        let mut changes = Vec::new();
        if let Some(n) = name {
            changes.push(format!("Name: „{}“ → „{}“", before.name, n.trim()));
        }
        if let Some(e) = new_email {
            people::check_email(&self.store, id, e, user)
                .await
                .map_err(message)?;
            changes.push(format!("Anmelde-Adresse: {} → {}", before.email, e.trim()));
        }
        if let Some(on) = manages_all {
            changes.push(format!(
                "Alle Newsletter verwalten: {}",
                if on { "ja" } else { "nein" }
            ));
        }
        if let Some(l) = level {
            changes.push(format!(
                "Statistiken: {} → {}",
                before.statistics_level.label(),
                l.label()
            ));
        }
        if changes.is_empty() {
            return Err("Es gibt nichts zu ändern.".into());
        }
        let changes = changes.join("\n");
        if new_email.is_some() || manages_all.is_some() {
            let wish = format!(
                "{id}\n{}\n{}\n{changes}",
                before.email, before.superadmin as u8
            );
            let code = crate::versand::code(&crate::util::sha256_hex(wish.as_bytes()));
            if a["confirmation_code"].as_str() != Some(code.as_str()) {
                return Ok((
                    format!(
                        "{changes}\nNoch nichts geändert. Zeig der Person das und rufe erst nach ihrem Ja mit \
                         confirmation_code {code} erneut auf."
                    ),
                    json!({"changed": false, "confirmation_code": code}),
                ));
            }
        }
        // The right first: it is the one most likely to be refused.
        if let Some(on) = manages_all {
            people::set_manages_all(&self.store, id, on, user, "mcp", now)
                .await
                .map_err(message)?;
        }
        if let Some(n) = name {
            people::rename(&self.store, id, n, user, "mcp", now)
                .await
                .map_err(message)?;
        }
        if let Some(l) = level {
            people::set_statistics_level(&self.store, id, l, user, "mcp", now)
                .await
                .map_err(message)?;
        }
        let mut answer = format!("Gespeichert.\n{changes}");
        if let Some(e) = new_email {
            let old = people::set_email(&self.store, id, e, user, "mcp", now)
                .await
                .map_err(message)?;
            if old.set_up && !old.blocked {
                let new = benutzer::benutzer(&self.store, id)
                    .await
                    .map_err(message)?
                    .email;
                answer.push('\n');
                answer.push_str(&self.tell_old_address(id, &old.email, &new).await);
            }
        }
        Ok((answer, json!({"changed": true})))
    }

    async fn tell_old_address(&self, id: u64, old: &str, new: &str) -> String {
        let customer = konto_mandant(self.store.pool(), id)
            .await
            .unwrap_or(crate::mailserver::MANDANT);
        let Ok(Some(ms)) = self.store.mailserver_standard(customer).await else {
            return "Kein Hinweis an die alte Adresse, es ist kein Mailserver eingerichtet.".into();
        };
        let mail = address_changed_mail(&ms.absender_name, old, new);
        match self.mailer.send(&ms, mail).await {
            Ok(()) => "Die alte Adresse bekommt einen Hinweis.".into(),
            Err(e) => {
                tracing::warn!("notice about a changed address: {e}");
                "Der Hinweis an die alte Adresse ließ sich nicht verschicken.".into()
            }
        }
    }

    pub(super) async fn person_create(&self, a: &Value, user: Option<u64>) -> Ergebnis {
        let email = text(a, "email")?.trim();
        let name = text(a, "name")?.trim();
        let (customer, customer_name) = match self.people_limit(user).await {
            // The newsletter the call was let through for; a named other one was already refused.
            Some(_) => {
                let own = self.store.customer().await.map_err(|e| e.to_string())?;
                (own.id, own.name)
            }
            None => {
                let wanted = text(a, "newsletter")?;
                let customers = crate::customer::list_all(&self.store)
                    .await
                    .map_err(message)?;
                let customer = find(&customers, wanted)?;
                (customer.id, customer.name.clone())
            }
        };
        let roles = strings(a, "roles");
        let roles: Vec<&str> = roles.iter().map(String::as_str).collect();
        if roles.is_empty() {
            return Err("Bitte mindestens eine Rolle angeben.".into());
        }
        let invite = a["send_invitation"] != json!(false);
        let ms = if invite {
            Some(
                self.store
                    .mailserver_standard(customer)
                    .await
                    .map_err(|e| e.to_string())?
                    .ok_or("Für diesen Newsletter ist kein Mailserver eingerichtet. Mit send_invitation: false geht es ohne E-Mail.")?,
            )
        } else {
            None
        };
        let st = self.store.fuer(customer);
        if let Some(user) = user {
            benutzer::check_grant(&st, user, &roles)
                .await
                .map_err(message)?;
        }
        let now = chrono::Utc::now();
        let (_, token) = benutzer::anlegen(&st, email, name, &roles, user, einladung_ttl(), now)
            .await
            .map_err(message)?;
        let known = token.is_none();
        let mail_sent = match ms {
            Some(ms) => {
                let public_url = &self.settings.public_url;
                let mail = match &token {
                    Some(t) => link_mail(
                        &ms.absender_name,
                        &accent_of(&st).await,
                        email,
                        &crate::links::setup_link(public_url, t),
                        LinkArt::Einladung,
                    ),
                    None => zugang_mail(&ms.absender_name, email, public_url),
                };
                Some(match self.mailer.send(&ms, mail).await {
                    Ok(()) => true,
                    Err(e) => {
                        tracing::warn!("invitation: {e}");
                        false
                    }
                })
            }
            None => None,
        };
        let answer = match (known, mail_sent) {
            (true, _) => format!(
                "{name} hatte schon einen Zugang und gehört jetzt auch zu {customer_name}. Die Anmeldung bleibt, wie sie ist."
            ),
            (false, Some(true)) => {
                format!("{name} ist angelegt und bekommt eine E-Mail mit dem Link.")
            }
            (false, Some(false)) => format!(
                "{name} ist angelegt, aber die E-Mail ging nicht raus. Später mit person_access send_setup_link nachholen."
            ),
            (false, None) => format!(
                "{name} ist angelegt, ohne E-Mail. Den Link zum Weitergeben zeigt die Verwaltung auf der Seite der Person."
            ),
        };
        Ok((
            answer,
            json!({"email": email, "newsletter": customer_name, "known": known, "mail_sent": mail_sent}),
        ))
    }

    pub(super) async fn person_access(&self, a: &Value, user: Option<u64>) -> Ergebnis {
        let limit = self.people_limit(user).await;
        let email = text(a, "email")?.trim();
        let id = self.person_id(email, limit).await?;
        let st = people::account_store(&self.store, user, id)
            .await
            .map_err(message)?;
        let now = chrono::Utc::now();
        let answer = match text(a, "action")? {
            "lock" => {
                benutzer::sperren_als(&st, id, user, ("mcp", ""), now)
                    .await
                    .map_err(message)?;
                "Der Zugang ist gesperrt.".to_string()
            }
            "sign_out_everywhere" => {
                people::sign_out(&self.store, id, user, "mcp", now)
                    .await
                    .map_err(message)?;
                "Auf allen Geräten abgemeldet.".to_string()
            }
            action @ ("send_setup_link" | "reset_access") => {
                let reset = action == "reset_access";
                let set_up = benutzer::benutzer(&st, id)
                    .await
                    .map_err(message)?
                    .eingerichtet;
                if reset && !set_up {
                    return Err(
                        "Der Zugang ist noch nicht eingerichtet. Zum Einladen: send_setup_link."
                            .into(),
                    );
                }
                if !reset && set_up {
                    return Err(
                        "Der Zugang ist schon eingerichtet. Zum Neueinrichten: reset_access."
                            .into(),
                    );
                }
                // As the administration: no link for somebody who may do more than the caller.
                if let (Some(_), Some(user)) = (limit, user) {
                    benutzer::check_person(&st, user, id)
                        .await
                        .map_err(message)?;
                }
                let customer = match limit {
                    Some(own) => own,
                    None => konto_mandant(self.store.pool(), id)
                        .await
                        .map_err(message)?,
                };
                let ms = self
                    .store
                    .mailserver_standard(customer)
                    .await
                    .map_err(|e| e.to_string())?
                    .ok_or("Es ist kein Mailserver eingerichtet.")?;
                let (person, token) = benutzer::link_neu(&st, id, user, "mcp", now)
                    .await
                    .map_err(message)?;
                let link = crate::links::setup_link(&self.settings.public_url, &token);
                let kind = if reset {
                    LinkArt::Reset
                } else {
                    LinkArt::Einladung
                };
                let accent = accent_of(&st).await;
                let mail = link_mail(&ms.absender_name, &accent, &person.email, &link, kind);
                self.mailer
                    .send(&ms, mail)
                    .await
                    .map_err(|e| format!("Die Mail ließ sich nicht verschicken: {e}"))?;
                format!(
                    "Der Link ist per E-Mail verschickt und {} Stunden gültig.",
                    einladung_ttl().num_hours()
                )
            }
            _ => return Err("Diese Aktion gibt es nicht.".into()),
        };
        Ok((answer, json!({"email": email})))
    }
}
