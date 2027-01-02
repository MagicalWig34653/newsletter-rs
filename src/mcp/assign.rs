//! "Assign to another newsletter" and the page per person, for the assistant: the same as in the administration, only
//! for who manages all newsletters. Locally over stdio (no person) everything is allowed.

use super::{Ergebnis, Server, text};
use crate::assign::{self, Actor, ObjectType, Outcome, Preview, Request};
use crate::customer::Customer;
use crate::list_filter::List;
use crate::people::{self, Action};
use crate::permissions::Scope;
use crate::store::{StoreError, norm_key};
use serde_json::{Value, json};
use sqlx::AssertSqlSafe;

pub(super) fn tools() -> Vec<Value> {
    vec![
        json!({
            "name": "people",
            "title": "List people and their newsletters",
            "description": "All people with access to the administration, per person the newsletters and roles. Who manages \
                            people at one newsletter gets the people and roles of that one. \
                            Filters as in the list \"Personen\" (with newsletter: only that one); sentence says the filter \
                            in words.",
                        "inputSchema": {"type": "object", "properties": {
                "search": {"type": "string", "description": "Part of name or e-mail address"},
                "states": {"type": "array", "items": {"type": "string", "enum": ["active", "not_set_up", "blocked", "removed"]}},
                "roles": {"type": "array", "items": {"type": "string"}, "description": "Role names (see roles)"},
                "newsletter": {"type": "string", "description": "Name of the newsletter; for a filter, and for who manages people at more than one but not all"}
            }},
            "annotations": {"readOnlyHint": true, "openWorldHint": false}
        }),
        json!({
            "name": "person_newsletters",
            "title": "Change a person's newsletters",
            "description": "Gives a person access to a newsletter, changes their roles there, removes the newsletter or \
                            unlocks the access; group_roles sets their roles for all newsletters of a newsletter \
                            group, also ones added later (empty roles take it away). Removing the last newsletter blocks the access: only with block: true and \
                            only after the user explicitly confirmed that; without it nothing changes and the answer names the consequence. A newly added person gets a hint mail. To \
                            move a person to another newsletter use assign_to_newsletter. Who manages people at one newsletter \
                            may use roles, remove and unlock there. Only on explicit request.",
            "inputSchema": {"type": "object", "properties": {
                "email": {"type": "string", "description": "Sign-in address of the person (see people)"},
                "action": {"type": "string", "enum": ["add", "roles", "group_roles", "remove", "unlock"]},
                "newsletter": {"type": "string", "description": "Name of the newsletter"},
                "group": {"type": "string", "description": "group_roles only: name of the newsletter group (see newsletter_groups)"},
                "roles": {"type": "array", "items": {"type": "string"}, "description": "Role names at the newsletter or group (see roles)"},
                "block": {"type": "boolean", "description": "Last newsletter only: block the access"}
            }, "required": ["email", "action"]},
            "annotations": {"readOnlyHint": false, "destructiveHint": true, "openWorldHint": true}
        }),
        json!({
            "name": "assign_to_newsletter",
            "title": "Assign to another newsletter",
            "description": "Assigns a person, recipients, newsletter, tag, form, campaign, address \
                            in mails (domain) or website connection to another newsletter. Without confirmation_code \
                            nothing changes: you get the preview and the code. Show the preview to the user and call \
                            again with the code only after they agreed. Set consent_confirmed only if the user \
                            explicitly confirmed that the consent also holds for the new newsletter. Name the objects \
                            with ids, or with names plus source_newsletter.",
            "inputSchema": {"type": "object", "properties": {
                "object_type": {"type": "string", "enum": ["person", "recipient", "newsletter", "tag", "form",
                                "campaign", "domain", "website_connection"]},
                "ids": {"type": "array", "items": {"type": "integer"}},
                "names": {"type": "array", "items": {"type": "string"}, "description": "Instead of ids: e-mail \
                          addresses (person, recipient), names (newsletter, tag, form) or \
                          subjects (campaign) at source_newsletter"},
                "source_newsletter": {"type": "string", "description": "Name of the newsletter that has it now; needed for \
                                    names, domain, website_connection and a person with several newsletters"},
                "target_newsletter": {"type": "string", "description": "Name of the new newsletter"},
                "roles": {"type": "array", "items": {"type": "string"}, "description": "Person only: role names at \
                          the new newsletter"},
                "target_list": {"type": "string", "description": "Recipients and list: name of the list inside the \
                                      new newsletter; default is its first"},
                "consent_confirmed": {"type": "boolean"},
                "confirm_name": {"type": "string", "description": "Whole list only: name of the old newsletter, as \
                                 the user typed it"},
                "confirmation_code": {"type": "string"}
            }, "required": ["object_type", "target_newsletter"]},
            "annotations": {"readOnlyHint": false, "destructiveHint": true, "openWorldHint": true}
        }),
    ]
}

pub(super) fn find<'a>(customers: &'a [Customer], name: &str) -> Result<&'a Customer, String> {
    let wanted = name.trim().to_lowercase();
    customers
        .iter()
        .find(|m| m.name.to_lowercase() == wanted || m.kennung.as_deref() == Some(wanted.as_str()))
        .ok_or_else(|| {
            let all: Vec<&str> = customers.iter().map(|m| m.name.as_str()).collect();
            format!(
                "Diesen Newsletter gibt es nicht. Zur Wahl: {}.",
                all.join(", ")
            )
        })
}

pub(super) fn strings(a: &Value, field: &str) -> Vec<String> {
    a[field]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|v| v.as_str().map(String::from))
        .collect()
}

pub(super) fn message(e: StoreError) -> String {
    match e {
        StoreError::NotFound => "Nicht gefunden.".into(),
        e => e.to_string(),
    }
}

/// The preview as text for the user.
fn summary(p: &Preview) -> String {
    let mut out = format!("Von „{}“ zu „{}“.", p.source, p.target);
    for (title, lines) in [
        ("Geht gerade nicht", &p.blocked),
        ("Das geht mit", &p.moves),
        ("Das ändert sich", &p.changes),
        ("Schon vorhanden", &p.existing),
        ("Nicht rückgängig zu machen", &p.warnings),
    ] {
        if !lines.is_empty() {
            out.push_str(&format!("\n{title}:\n- {}", lines.join("\n- ")));
        }
    }
    if p.needs_consent {
        out.push_str(
            "\nNötig: ausdrückliche Bestätigung, dass die Einwilligung beim neuen Newsletter gilt.",
        );
    }
    if let Some(name) = &p.confirm_name {
        out.push_str(&format!(
            "\nNötig: der Name „{name}“, von der Person getippt."
        ));
    }
    out
}

/// Answer to a change of somebody's newsletters; removing the last one without `block` is refused.
fn outcome_text(done: people::Outcome, email: &str) -> Result<String, String> {
    match done {
        people::Outcome::Saved => Ok("Gespeichert.".into()),
        people::Outcome::Blocked => Ok(format!(
            "Das war der letzte Newsletter von {email}. Der Zugang ist gesperrt, eine Anmeldung ist nicht mehr \
             möglich. Entsperren geht jederzeit mit action: unlock."
        )),
        people::Outcome::LastCustomer(t) => Err(format!(
            "{t} Noch nichts geändert. Frag erst nach, ob das so gewollt ist, und rufe dann mit block: true \
             erneut auf."
        )),
    }
}

impl Server {
    pub(super) async fn only_superadmin(&self, user: Option<u64>) -> Result<(), String> {
        assign::superadmin_gate(&self.store, user)
            .await
            .map_err(message)
    }

    pub(super) async fn user_by_email(&self, email: &str) -> Result<u64, String> {
        sqlx::query_scalar("SELECT id FROM users WHERE email_norm = ?")
            .bind(norm_key(email.trim()))
            .fetch_optional(self.store.pool())
            .await
            .map_err(|e| e.to_string())?
            .ok_or_else(|| "Diese Person gibt es nicht (siehe people).".into())
    }

    pub(super) async fn people(&self, a: &Value, user: Option<u64>) -> Ergebnis {
        let limit = self.people_limit(user).await;
        let mut ids: Vec<u64> = match limit {
            // The list of the administration.
            Some(_) => crate::benutzer::liste(&self.store)
                .await
                .map_err(message)?
                .into_iter()
                .map(|b| b.id)
                .collect(),
            None => sqlx::query_scalar("SELECT id FROM users ORDER BY name, id")
                .fetch_all(self.store.pool())
                .await
                .map_err(|e| e.to_string())?,
        };
        // The list "Personen" shows one newsletter; here the same rule runs over each and unites the hits.
        let mut sentence = String::new();
        if ["search", "states", "roles"]
            .iter()
            .any(|k| !a[*k].is_null())
        {
            let customers = crate::customer::active(&self.store)
                .await
                .map_err(message)?;
            let customers: Vec<u64> = match (limit, a["newsletter"].as_str()) {
                // The call was let through for this one; a named other one was already refused.
                (Some(own), _) => vec![own],
                (None, Some(name)) => vec![find(&customers, name).map(|m| m.id)?],
                (None, None) => customers.iter().map(|m| m.id).collect(),
            };
            let fields = [
                ("search", "search"),
                ("states", "states"),
                ("roles", "roles"),
            ];
            let mut wanted = std::collections::HashSet::new();
            for customer in customers {
                let store = self.store.fuer(customer);
                let data = super::list_filter::load(&store, List::People, &Scope::All).await?;
                let filter = super::list_filter::filter(List::People, &data, a, &fields)?;
                sentence = filter.sentence(List::People, &data);
                wanted.extend(filter.ids(&data));
            }
            ids.retain(|id| wanted.contains(id));
        }
        let mut data = Vec::new();
        let mut lines = Vec::new();
        for id in ids {
            let p = people::overview(&self.store, id).await.map_err(message)?;
            let member: Vec<_> = p
                .customers
                .iter()
                .filter(|k| k.member && limit.is_none_or(|own| k.id == own))
                .collect();
            let names: Vec<String> = member
                .iter()
                .map(|k| {
                    let mut roles = k.selected.clone();
                    roles.extend(k.via_group.iter().cloned());
                    let roles = if roles.is_empty() {
                        "keine Rolle".to_string()
                    } else {
                        roles.join(", ")
                    };
                    format!("{} [{roles}]", k.name)
                })
                .collect();
            let note = match (p.blocked, p.manages_all) {
                (true, _) => ", gesperrt",
                (false, true) => ", verwaltet alle Newsletter",
                _ => "",
            };
            lines.push(format!(
                "{} ({}){note}: {}",
                p.name,
                p.email,
                names.join(", ")
            ));
            data.push(json!({
                "id": p.id, "email": p.email, "name": p.name, "blocked": p.blocked, "manages_all": p.manages_all,
                "newsletters": member.iter().map(|k| json!({"newsletter": k.name, "roles": k.selected,
                        "group_roles": k.via_group}))
                    .collect::<Vec<_>>(),
            }));
        }
        let mut answer = json!({"people": data, "sentence": sentence});
        if limit.is_some() {
            // What the administration offers when roles are chosen.
            let roles: Vec<String> = crate::benutzer::roles(&self.store)
                .await
                .map_err(message)?
                .into_iter()
                .map(|r| r.name)
                .collect();
            lines.push(format!("Rollen: {}", roles.join(", ")));
            answer["roles"] = json!(roles);
        }
        Ok((lines.join("\n"), answer))
    }

    pub(super) async fn person_newsletters(&self, a: &Value, user: Option<u64>) -> Ergebnis {
        let email = text(a, "email")?.trim();
        if self.people_limit(user).await.is_some() {
            return self.own_person_newsletter(a, email, user).await;
        }
        let id = self.user_by_email(email).await?;
        let customers = crate::customer::active(&self.store)
            .await
            .map_err(message)?;
        let customer = || find(&customers, text(a, "newsletter")?).map(|m| m.id);
        let roles = strings(a, "roles");
        let mut new = None;
        let action = match text(a, "action")? {
            "add" => {
                let customer = customer()?;
                new = Some(customer);
                Action::Add { customer, roles }
            }
            "group_roles" => {
                let groups = crate::newsletter_groups::list(&self.store)
                    .await
                    .map_err(message)?;
                Action::GroupRoles {
                    group: super::newsletter_groups::find_group(&groups, text(a, "group")?)?.id,
                    roles,
                }
            }
            "roles" => Action::Roles {
                customer: customer()?,
                roles,
            },
            "remove" => Action::Remove {
                customer: customer()?,
                block: a["block"] == json!(true),
            },
            "unlock" => Action::Unlock,
            _ => return Err("Diese Aktion gibt es nicht.".into()),
        };
        let now = chrono::Utc::now();
        let done = people::change(&self.store, id, &action, user, "mcp", now)
            .await
            .map_err(message)?;
        let mut answer = outcome_text(done, email)?;
        if let Some(m) = new {
            answer = format!("{answer} {}", self.access_hint(m, id).await);
        }
        Ok((answer, json!({"email": email})))
    }

    /// Who manages people at one newsletter: what the buttons of the administration do there, and no more.
    async fn own_person_newsletter(&self, a: &Value, email: &str, user: Option<u64>) -> Ergebnis {
        let id = self.person_id(email, Some(self.store.mandant())).await?;
        let now = chrono::Utc::now();
        let done = match text(a, "action")? {
            "roles" => {
                let roles = strings(a, "roles");
                let roles: Vec<&str> = roles.iter().map(String::as_str).collect();
                crate::benutzer::set_person_roles_as(&self.store, id, &roles, user, "mcp", now)
                    .await
                    .map(|()| people::Outcome::Saved)
            }
            "remove" => {
                let block = a["block"] == json!(true);
                crate::benutzer::remove_from_customer(&self.store, id, block, user, "mcp", now)
                    .await
            }
            "unlock" => crate::benutzer::entsperren_als(&self.store, id, user, "mcp", now)
                .await
                .map(|()| people::Outcome::Saved),
            "add" | "group_roles" => {
                return Err(self.only_superadmin(user).await.err().unwrap_or_default());
            }
            _ => return Err("Diese Aktion gibt es nicht.".into()),
        }
        .map_err(message)?;
        Ok((outcome_text(done, email)?, json!({"email": email})))
    }

    /// Ids of the objects named by `names` at the customer `source`.
    async fn ids_of(
        &self,
        object_type: ObjectType,
        source: u64,
        names: &[String],
    ) -> Result<Vec<u64>, String> {
        let query = match object_type {
            ObjectType::Person => {
                let mut ids = Vec::new();
                for name in names {
                    ids.push(self.user_by_email(name).await?);
                }
                return Ok(ids);
            }
            ObjectType::Recipient => {
                // nl-frei: `superadmin_gate`
                "SELECT id FROM contacts WHERE mandant_id = ? AND email_norm = LOWER(?)"
            }
            ObjectType::Newsletter => {
                "SELECT id FROM newsletters WHERE mandant_id = ? AND name = ?"
            }
            ObjectType::Tag => "SELECT id FROM tags WHERE mandant_id = ? AND name = ?",
            ObjectType::Form => "SELECT id FROM optin_ways WHERE mandant_id = ? AND name = ?",
            ObjectType::Campaign => {
                // nl-frei: `superadmin_gate`
                "SELECT id FROM campaigns WHERE mandant_id = ? AND subject = ?"
            }
            ObjectType::Domain | ObjectType::WebsiteConnection => return Ok(vec![source]),
        };
        let mut ids = Vec::new();
        for name in names {
            let found: Vec<u64> = sqlx::query_scalar(AssertSqlSafe(query))
                .bind(source)
                .bind(name.trim())
                .fetch_all(self.store.pool())
                .await
                .map_err(|e| e.to_string())?;
            match found[..] {
                [id] => ids.push(id),
                [] => return Err(format!("„{name}“ gibt es bei diesem Newsletter nicht.")),
                _ => return Err(format!("„{name}“ gibt es mehrfach. Bitte ids angeben.")),
            }
        }
        Ok(ids)
    }

    pub(super) async fn assign_to_newsletter(&self, a: &Value, user: Option<u64>) -> Ergebnis {
        self.only_superadmin(user).await?;
        let object_type: ObjectType = serde_json::from_value(a["object_type"].clone())
            .map_err(|_| "Diesen object_type gibt es nicht.".to_string())?;
        let customers = crate::customer::active(&self.store)
            .await
            .map_err(message)?;
        let target = find(&customers, text(a, "target_newsletter")?)?.id;
        let source = match a["source_newsletter"].as_str() {
            Some(name) => Some(find(&customers, name)?.id),
            None => None,
        };
        let mut ids: Vec<u64> = a["ids"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_u64)
            .collect();
        if ids.is_empty() {
            let source = source.ok_or("source_newsletter fehlt")?;
            ids = self
                .ids_of(object_type, source, &strings(a, "names"))
                .await?;
        }
        let mut role_ids = Vec::new();
        for name in strings(a, "roles") {
            let id: u64 = sqlx::query_scalar("SELECT id FROM roles WHERE name = ?")
                .bind(&name)
                .fetch_optional(self.store.pool())
                .await
                .map_err(|e| e.to_string())?
                .ok_or_else(|| format!("Die Rolle „{name}“ gibt es nicht (siehe roles)."))?;
            role_ids.push(id);
        }
        let target_newsletter = match a["target_list"].as_str() {
            Some(name) => Some(
                sqlx::query_scalar("SELECT id FROM newsletters WHERE mandant_id = ? AND name = ?")
                    .bind(target)
                    .bind(name)
                    .fetch_optional(self.store.pool())
                    .await
                    .map_err(|e| e.to_string())?
                    .ok_or("Diese Liste gibt es beim neuen Newsletter nicht.")?,
            ),
            None => None,
        };
        let q = Request {
            object_type,
            ids,
            target_customer: target,
            source_customer: source,
            role_ids,
            target_newsletter,
            consent_confirmed: a["consent_confirmed"] == json!(true),
            confirm_name: a["confirm_name"].as_str().unwrap_or_default().into(),
        };
        let by = Actor { user, way: "mcp" };
        let now = chrono::Utc::now();
        let data = |p: &Preview, done: bool| {
            let mut v = json!(p);
            v["confirmation_code"] = json!(p.code);
            v["assigned"] = json!(done);
            v
        };
        let Some(code) = a["confirmation_code"].as_str() else {
            let p = assign::preview(&self.store, &q, by, now)
                .await
                .map_err(message)?;
            let next = if p.blocked.is_empty() {
                format!(
                    "Noch nichts geändert. Zeig der Person diese Vorschau und rufe erst nach ihrem Ja mit \
                     confirmation_code {} erneut auf.",
                    p.code
                )
            } else {
                "Noch nichts geändert.".into()
            };
            return Ok((format!("{}\n{next}", summary(&p)), data(&p, false)));
        };
        match assign::assign(&self.store, &q, code, by, now)
            .await
            .map_err(message)?
        {
            Outcome::Done(p) => {
                let mut answer = format!("Zugewiesen.\n{}", summary(&p));
                if object_type == ObjectType::Person && p.existing.is_empty() {
                    answer.push_str(&format!("\n{}", self.access_hint(target, q.ids[0]).await));
                }
                Ok((answer, data(&p, true)))
            }
            Outcome::Changed(p) => Err(format!(
                "Der confirmation_code passt nicht (mehr). Neue Vorschau, Code {}:\n{}",
                p.code,
                summary(&p)
            )),
            Outcome::Refused(why, _) => Err(why),
        }
    }

    /// Hint mail to a person who newly has access at `customer`; says what happened.
    async fn access_hint(&self, customer: u64, id: u64) -> String {
        let person = match crate::benutzer::benutzer(&self.store, id).await {
            Ok(p) if !p.gesperrt => p,
            _ => return "Keine Hinweis-Mail, der Zugang ist gesperrt.".into(),
        };
        let Ok(Some(ms)) = self.store.mailserver_standard(customer).await else {
            return "Keine Hinweis-Mail, bei diesem Newsletter ist kein Mailserver eingerichtet."
                .into();
        };
        let mail = crate::verwaltung::zugang_mail(
            &self.store.fuer(customer),
            &ms.absender_name,
            &person.email,
            &self.settings.public_url,
        )
        .await;
        match self.mailer.send(&ms, mail).await {
            Ok(()) => "Die Person bekommt eine Hinweis-Mail.".into(),
            Err(e) => {
                tracing::warn!("hint mail: {e}");
                "Die Hinweis-Mail ließ sich nicht verschicken.".into()
            }
        }
    }
}
