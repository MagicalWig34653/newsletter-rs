//! "Assign to another customer" and the page per person, for the assistant: the same as in the administration, only
//! for who manages all customers. Locally over stdio (no person) everything is allowed.

use super::{Ergebnis, Server, text};
use crate::assign::{self, Actor, ObjectType, Outcome, Preview, Request};
use crate::mandanten::Mandant;
use crate::people::{self, Action};
use crate::store::{StoreError, norm_key};
use serde_json::{Value, json};
use sqlx::AssertSqlSafe;

pub(super) fn tools() -> Vec<Value> {
    vec![
        json!({
            "name": "people",
            "title": "List people and their customers",
            "description": "All people with access to the administration, per person the customers and groups. Only for \
                            people who manage all customers.",
            "inputSchema": {"type": "object", "properties": {}},
            "annotations": {"readOnlyHint": true, "openWorldHint": false}
        }),
        json!({
            "name": "person_customers",
            "title": "Change a person's customers",
            "description": "Gives a person access to a customer, changes their groups there, removes the customer or \
                            unlocks the access. Removing the last customer blocks the access: only with block: true and \
                            only after the user explicitly confirmed that. A newly added person gets a hint mail. To \
                            move a person to another customer use customer_assign. Only on explicit request.",
            "inputSchema": {"type": "object", "properties": {
                "email": {"type": "string", "description": "Sign-in address of the person (see people)"},
                "action": {"type": "string", "enum": ["add", "groups", "remove", "unlock"]},
                "customer": {"type": "string", "description": "Name of the customer"},
                "groups": {"type": "array", "items": {"type": "string"}, "description": "Group names at the customer"},
                "block": {"type": "boolean", "description": "Last customer only: block the access"}
            }, "required": ["email", "action"]},
            "annotations": {"readOnlyHint": false, "destructiveHint": true, "openWorldHint": true}
        }),
        json!({
            "name": "customer_assign",
            "title": "Assign to another customer",
            "description": "Assigns a person, group, recipients, newsletter, tag, form, campaign, mail server, address \
                            in mails (domain) or website connection to another customer. Without confirmation_code \
                            nothing changes: you get the preview and the code. Show the preview to the user and call \
                            again with the code only after they agreed. Set consent_confirmed only if the user \
                            explicitly confirmed that the consent also holds for the new customer. Name the objects \
                            with ids, or with names plus source_customer.",
            "inputSchema": {"type": "object", "properties": {
                "object_type": {"type": "string", "enum": ["person", "group", "recipient", "newsletter", "tag", "form",
                                "campaign", "mail_server", "domain", "website_connection"]},
                "ids": {"type": "array", "items": {"type": "integer"}},
                "names": {"type": "array", "items": {"type": "string"}, "description": "Instead of ids: e-mail \
                          addresses (person, recipient), names (group, newsletter, tag, form, mail server) or \
                          subjects (campaign) at source_customer"},
                "source_customer": {"type": "string", "description": "Name of the customer that has it now; needed for \
                                    names, domain, website_connection and a person with several customers"},
                "target_customer": {"type": "string", "description": "Name of the new customer"},
                "groups": {"type": "array", "items": {"type": "string"}, "description": "Person only: group names at \
                           the new customer"},
                "include_members": {"type": "boolean", "description": "Group only: members then belong to the new \
                                    customer too"},
                "target_newsletter": {"type": "string", "description": "Recipients and newsletter: name of the \
                                      newsletter at the new customer; default is its first"},
                "consent_confirmed": {"type": "boolean"},
                "confirm_name": {"type": "string", "description": "Whole newsletter only: name of the old customer, as \
                                 the user typed it"},
                "confirmation_code": {"type": "string"}
            }, "required": ["object_type", "target_customer"]},
            "annotations": {"readOnlyHint": false, "destructiveHint": true, "openWorldHint": true}
        }),
    ]
}

pub(super) fn find<'a>(customers: &'a [Mandant], name: &str) -> Result<&'a Mandant, String> {
    let wanted = name.trim().to_lowercase();
    customers
        .iter()
        .find(|m| m.name.to_lowercase() == wanted || m.kennung.as_deref() == Some(wanted.as_str()))
        .ok_or_else(|| {
            let all: Vec<&str> = customers.iter().map(|m| m.name.as_str()).collect();
            format!("Diesen Kunden gibt es nicht. Zur Wahl: {}.", all.join(", "))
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
            "\nNötig: ausdrückliche Bestätigung, dass die Einwilligung beim neuen Kunden gilt.",
        );
    }
    if let Some(name) = &p.confirm_name {
        out.push_str(&format!(
            "\nNötig: der Name „{name}“, von der Person getippt."
        ));
    }
    out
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

    pub(super) async fn people(&self, user: Option<u64>) -> Ergebnis {
        self.only_superadmin(user).await?;
        let ids: Vec<u64> = sqlx::query_scalar("SELECT id FROM users ORDER BY name, id")
            .fetch_all(self.store.pool())
            .await
            .map_err(|e| e.to_string())?;
        let mut data = Vec::new();
        let mut lines = Vec::new();
        for id in ids {
            let p = people::overview(&self.store, id).await.map_err(message)?;
            let member: Vec<_> = p.customers.iter().filter(|k| k.member).collect();
            let names: Vec<String> = member
                .iter()
                .map(|k| format!("{} [{}]", k.name, k.selected.join(", ")))
                .collect();
            let note = match (p.blocked, p.manages_all) {
                (true, _) => ", gesperrt",
                (false, true) => ", verwaltet alle Kunden",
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
                "customers": member.iter().map(|k| json!({"customer": k.name, "groups": k.selected}))
                    .collect::<Vec<_>>(),
            }));
        }
        Ok((lines.join("\n"), json!({"people": data})))
    }

    pub(super) async fn person_customers(&self, a: &Value, user: Option<u64>) -> Ergebnis {
        self.only_superadmin(user).await?;
        let email = text(a, "email")?.trim();
        let id = self.user_by_email(email).await?;
        let customers = crate::mandanten::active(&self.store)
            .await
            .map_err(message)?;
        let customer = || find(&customers, text(a, "customer")?).map(|m| m.id);
        let groups = strings(a, "groups");
        let mut new = None;
        let action = match text(a, "action")? {
            "add" => {
                let customer = customer()?;
                new = Some(customer);
                Action::Add { customer, groups }
            }
            "groups" => Action::Groups {
                customer: customer()?,
                groups,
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
        let answer = match done {
            people::Outcome::Blocked => "Der Zugang ist gesperrt.".to_string(),
            people::Outcome::LastCustomer(t) => {
                return Err(format!(
                    "{t} Frag die Person, ob sie das will, und rufe dann mit block: true erneut auf."
                ));
            }
            people::Outcome::Saved => match new {
                Some(m) => format!("Gespeichert. {}", self.access_hint(m, id).await),
                None => "Gespeichert.".into(),
            },
        };
        Ok((answer, json!({"email": email})))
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
            ObjectType::Group => "SELECT id FROM user_groups WHERE mandant_id = ? AND name = ?",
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
            ObjectType::MailServer => {
                "SELECT id FROM mailserver WHERE mandant_id = ? AND bezeichnung = ?"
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
                [] => return Err(format!("„{name}“ gibt es bei diesem Kunden nicht.")),
                _ => return Err(format!("„{name}“ gibt es mehrfach. Bitte ids angeben.")),
            }
        }
        Ok(ids)
    }

    pub(super) async fn customer_assign(&self, a: &Value, user: Option<u64>) -> Ergebnis {
        self.only_superadmin(user).await?;
        let object_type: ObjectType = serde_json::from_value(a["object_type"].clone())
            .map_err(|_| "Diesen object_type gibt es nicht.".to_string())?;
        let customers = crate::mandanten::active(&self.store)
            .await
            .map_err(message)?;
        let target = find(&customers, text(a, "target_customer")?)?.id;
        let source = match a["source_customer"].as_str() {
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
            let source = source.ok_or("source_customer fehlt")?;
            ids = self
                .ids_of(object_type, source, &strings(a, "names"))
                .await?;
        }
        let mut group_ids = Vec::new();
        for name in strings(a, "groups") {
            let id: u64 =
                sqlx::query_scalar("SELECT id FROM user_groups WHERE mandant_id = ? AND name = ?")
                    .bind(target)
                    .bind(&name)
                    .fetch_optional(self.store.pool())
                    .await
                    .map_err(|e| e.to_string())?
                    .ok_or_else(|| {
                        format!("Die Gruppe „{name}“ gibt es beim neuen Kunden nicht.")
                    })?;
            group_ids.push(id);
        }
        let target_newsletter = match a["target_newsletter"].as_str() {
            Some(name) => Some(
                sqlx::query_scalar("SELECT id FROM newsletters WHERE mandant_id = ? AND name = ?")
                    .bind(target)
                    .bind(name)
                    .fetch_optional(self.store.pool())
                    .await
                    .map_err(|e| e.to_string())?
                    .ok_or("Diesen Newsletter gibt es beim neuen Kunden nicht.")?,
            ),
            None => None,
        };
        let q = Request {
            object_type,
            ids,
            target_customer: target,
            source_customer: source,
            group_ids,
            include_members: a["include_members"] == json!(true),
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
            return "Keine Hinweis-Mail, bei diesem Kunden ist kein Mailserver eingerichtet."
                .into();
        };
        let mail = crate::verwaltung::zugang_mail(
            &ms.absender_name,
            &person.email,
            &self.settings.public_url,
        );
        match self.mailer.send(&ms, mail).await {
            Ok(()) => "Die Person bekommt eine Hinweis-Mail.".into(),
            Err(e) => {
                tracing::warn!("hint mail: {e}");
                "Die Hinweis-Mail ließ sich nicht verschicken.".into()
            }
        }
    }
}
