//! One person for the assistant: what the page per person shows and changes in the administration. Like the other
//! person tools only for who manages all newsletters. Locally over stdio (no person) everything is allowed.

use super::assign::message;
use super::{Ergebnis, Server, text};
use crate::benutzer::{self, einladung_ttl, konto_mandant};
use crate::people::{self, Page};
use crate::verwaltung::{LinkArt, address_changed_mail, link_mail};
use serde_json::{Value, json};

pub(super) fn tools() -> Vec<Value> {
    vec![
        json!({
            "name": "person",
            "title": "Show a person",
            "description": "Everything about one person with access to the administration: state, newsletters and \
                            groups, sign-in, devices and the latest changes. Only for people who manage all \
                            newsletters.",
            "inputSchema": {"type": "object", "properties": {
                "email": {"type": "string", "description": "Sign-in address of the person (see people)"}
            }, "required": ["email"]},
            "annotations": {"readOnlyHint": true, "openWorldHint": false}
        }),
        json!({
            "name": "person_edit",
            "title": "Edit a person",
            "description": "Changes a person's name, sign-in address or the right to manage all newsletters, in every \
                            state. A new address or that right needs confirmation_code: without it nothing changes, \
                            you get the code; show the user what will change and call again only after they agreed. \
                            Who already signs in hears about a new address at the old one. Newsletters and groups: \
                            person_newsletters. Only on explicit request.",
            "inputSchema": {"type": "object", "properties": {
                "email": {"type": "string", "description": "Sign-in address of the person now"},
                "name": {"type": "string"},
                "new_email": {"type": "string"},
                "manages_all": {"type": "boolean", "description": "May manage all newsletters"},
                "confirmation_code": {"type": "string"}
            }, "required": ["email"]},
            "annotations": {"readOnlyHint": false, "destructiveHint": true, "openWorldHint": true}
        }),
        json!({
            "name": "person_access",
            "title": "Lock, sign out or invite a person",
            "description": "Locks the access, signs the person out on all devices (sessions, remembered devices, \
                            assistants) or mails them a new setup link. Unlock with person_newsletters. Only on \
                            explicit request.",
            "inputSchema": {"type": "object", "properties": {
                "email": {"type": "string", "description": "Sign-in address of the person"},
                "action": {"type": "string", "enum": ["lock", "sign_out_everywhere", "send_setup_link"]}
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
        (_, _, false) => "Einladung offen",
        _ => "aktiv",
    };
    let customers: Vec<String> = p
        .customers
        .iter()
        .filter(|k| k.member)
        .map(|k| format!("{} [{}]", k.name, k.selected.join(", ")))
        .collect();
    let mut out = format!(
        "{} ({}), {state}{}\nNewsletter: {}",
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
    pub(super) async fn person(&self, a: &Value, user: Option<u64>) -> Ergebnis {
        self.only_superadmin(user).await?;
        let id = self.user_by_email(text(a, "email")?).await?;
        let page = people::page(&self.store, id, user, chrono::Utc::now())
            .await
            .map_err(message)?;
        Ok((summary(&page), json!(page)))
    }

    pub(super) async fn person_edit(&self, a: &Value, user: Option<u64>) -> Ergebnis {
        self.only_superadmin(user).await?;
        let id = self.user_by_email(text(a, "email")?).await?;
        let now = chrono::Utc::now();
        let before = benutzer::benutzer(&self.store, id).await.map_err(message)?;
        let name = a["name"].as_str().filter(|n| n.trim() != before.name);
        let new_email = a["new_email"].as_str();
        let manages_all = a["manages_all"]
            .as_bool()
            .filter(|on| *on != before.superadmin);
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
        if changes.is_empty() {
            return Err("Es gibt nichts zu ändern.".into());
        }
        let changes = changes.join("\n");
        if new_email.is_some() || manages_all.is_some() {
            let wish = format!(
                "{id}\n{}\n{}\n{changes}",
                before.email, before.superadmin as u8
            );
            let code = crate::versand::code(&crate::hilfe::sha256_hex(wish.as_bytes()));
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

    pub(super) async fn person_access(&self, a: &Value, user: Option<u64>) -> Ergebnis {
        self.only_superadmin(user).await?;
        let email = text(a, "email")?.trim();
        let id = self.user_by_email(email).await?;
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
            "send_setup_link" => {
                let customer = konto_mandant(self.store.pool(), id)
                    .await
                    .map_err(message)?;
                let ms = self
                    .store
                    .mailserver_standard(customer)
                    .await
                    .map_err(|e| e.to_string())?
                    .ok_or("Es ist kein Mailserver eingerichtet.")?;
                let (person, token) = benutzer::link_neu(&st, id, user, "mcp", now)
                    .await
                    .map_err(message)?;
                let link = crate::links::einrichten_link(&self.settings.public_url, &token);
                let mail = link_mail(&ms.absender_name, &person.email, &link, LinkArt::Erneut);
                self.mailer
                    .send(&ms, mail)
                    .await
                    .map_err(|e| format!("Die Mail ließ sich nicht verschicken: {e}"))?;
                format!(
                    "Der Einrichtungslink ist verschickt und {} Stunden gültig.",
                    einladung_ttl().num_hours()
                )
            }
            _ => return Err("Diese Aktion gibt es nicht.".into()),
        };
        Ok((answer, json!({"email": email})))
    }
}
