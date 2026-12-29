//! Newsletter groups for the assistant: the same as in the administration, only for the operator (who manages all
//! newsletters). Locally over stdio (no person) everything is allowed.

use super::assign::{find, message};
use super::customers::ask;
use super::{Ergebnis, Server, text};
use crate::customer;
use crate::newsletter_groups::{self, Group};
use serde_json::{Value, json};

pub(super) fn tools() -> Vec<Value> {
    let group =
        json!({"type": "string", "description": "Name of the group (see newsletter_groups)"});
    vec![
        json!({
            "name": "newsletter_groups",
            "title": "List newsletter groups",
            "description": "The groups the operator sorted the newsletters into, and the newsletters in each. A newsletter \
                            is in at most one group. Only for people who manage all newsletters.",
            "inputSchema": {"type": "object", "properties": {}},
            "annotations": {"readOnlyHint": true, "openWorldHint": false}
        }),
        json!({
            "name": "newsletter_group_save",
            "title": "Create or rename a newsletter group",
            "description": "Creates a group with this name, or, with new_name, renames the group. Only for people who \
                            manage all newsletters. Only on explicit request.",
            "inputSchema": {"type": "object", "properties": {
                "name": {"type": "string", "description": "Name of the group (created if there is none yet)"},
                "new_name": {"type": "string", "description": "New name; renames the group"}
            }, "required": ["name"]},
            "annotations": {"readOnlyHint": false, "destructiveHint": false, "openWorldHint": false}
        }),
        json!({
            "name": "newsletter_group_assign",
            "title": "Put a newsletter into a group",
            "description": "Puts a newsletter into a group, or without group takes it out of its group. This changes who \
                            may see its addresses: everyone with a role for the group gets access, and leaving a group \
                            ends it. The answer names these people. Only for people who manage all newsletters. Only on \
                            explicit request.",
            "inputSchema": {"type": "object", "properties": {
                "newsletter": {"type": "string", "description": "Name of the newsletter (see newsletters)"},
                "group": {"type": "string", "description": "Name of the group; leave out to take the newsletter out of its group"}
            }, "required": ["newsletter"]},
            "annotations": {"readOnlyHint": false, "destructiveHint": false, "openWorldHint": false}
        }),
        json!({
            "name": "newsletter_group_delete",
            "title": "Delete a newsletter group",
            "description": "Deletes the group. Its newsletters stay, only without a group. The first call changes nothing \
                            and names the newsletters in it; call again with the confirmation_code after the person said yes.",
            "inputSchema": {"type": "object", "properties": {
                "group": group,
                "confirmation_code": {"type": "string", "description": "From the first answer, after the person said yes"}
            }, "required": ["group"]},
            "annotations": {"readOnlyHint": false, "destructiveHint": true, "openWorldHint": false}
        }),
    ]
}

pub(super) fn find_group<'a>(groups: &'a [Group], name: &str) -> Result<&'a Group, String> {
    let wanted = name.trim().to_lowercase();
    groups
        .iter()
        .find(|g| g.name.to_lowercase() == wanted)
        .ok_or_else(|| {
            let all: Vec<&str> = groups.iter().map(|g| g.name.as_str()).collect();
            format!(
                "Diese Gruppe gibt es nicht. Zur Wahl: {}.",
                if all.is_empty() {
                    "keine".into()
                } else {
                    all.join(", ")
                }
            )
        })
}

impl Server {
    pub(super) async fn newsletter_groups(&self, user: Option<u64>) -> Ergebnis {
        self.only_superadmin(user).await?;
        let groups = newsletter_groups::list(&self.store)
            .await
            .map_err(message)?;
        let of = newsletter_groups::of_newsletters(&self.store)
            .await
            .map_err(message)?;
        let all = customer::list_all(&self.store).await.map_err(message)?;
        let mut lines = Vec::new();
        let mut data = Vec::new();
        for g in &groups {
            let names: Vec<&str> = all
                .iter()
                .filter(|m| of.get(&m.id).is_some_and(|(id, _)| *id == g.id))
                .map(|m| m.name.as_str())
                .collect();
            lines.push(format!(
                "{}: {}",
                g.name,
                if names.is_empty() {
                    "noch kein Newsletter".into()
                } else {
                    names.join(", ")
                }
            ));
            data.push(json!({"name": g.name, "newsletters": names}));
        }
        let without: Vec<&str> = all
            .iter()
            .filter(|m| !of.contains_key(&m.id))
            .map(|m| m.name.as_str())
            .collect();
        if !without.is_empty() {
            lines.push(format!("Ohne Gruppe: {}", without.join(", ")));
        }
        if groups.is_empty() {
            lines.insert(0, "Es gibt noch keine Gruppe.".into());
        }
        Ok((
            lines.join("\n"),
            json!({"groups": data, "without_group": without}),
        ))
    }

    pub(super) async fn newsletter_group_save(&self, a: &Value, user: Option<u64>) -> Ergebnis {
        self.only_superadmin(user).await?;
        let name = text(a, "name")?;
        let now = chrono::Utc::now();
        let groups = newsletter_groups::list(&self.store)
            .await
            .map_err(message)?;
        if let Some(new_name) = a["new_name"].as_str() {
            let g = find_group(&groups, name)?;
            newsletter_groups::rename(&self.store, g.id, new_name, "mcp", user, now)
                .await
                .map_err(message)?;
            return Ok((
                format!("Die Gruppe „{}“ heißt jetzt „{}“.", g.name, new_name.trim()),
                json!({"changed": true}),
            ));
        }
        let id = newsletter_groups::create(&self.store, name, "mcp", user, now)
            .await
            .map_err(message)?;
        Ok((
            format!("Die Gruppe „{}“ ist angelegt.", name.trim()),
            json!({"changed": true, "id": id}),
        ))
    }

    pub(super) async fn newsletter_group_assign(&self, a: &Value, user: Option<u64>) -> Ergebnis {
        self.only_superadmin(user).await?;
        let all = customer::list_all(&self.store).await.map_err(message)?;
        let newsletter = find(&all, text(a, "newsletter")?)?;
        let group = match a["group"].as_str().filter(|g| !g.trim().is_empty()) {
            Some(name) => {
                let groups = newsletter_groups::list(&self.store)
                    .await
                    .map_err(message)?;
                Some(find_group(&groups, name)?.clone())
            }
            None => None,
        };
        let change = newsletter_groups::access_change(
            &self.store,
            newsletter.id,
            group.as_ref().map(|g| g.id),
        )
        .await
        .map_err(message)?;
        newsletter_groups::assign(
            &self.store,
            newsletter.id,
            group.as_ref().map(|g| g.id),
            "mcp",
            user,
            chrono::Utc::now(),
        )
        .await
        .map_err(message)?;
        let mut answer = match &group {
            Some(g) => format!(
                "„{}“ ist jetzt in der Gruppe „{}“.",
                newsletter.name, g.name
            ),
            None => format!("„{}“ ist in keiner Gruppe mehr.", newsletter.name),
        };
        if !change.gain.is_empty() {
            answer.push_str(&format!(
                " Zugriff haben jetzt auch: {}.",
                change.gain.join("; ")
            ));
        }
        if !change.lose.is_empty() {
            answer.push_str(&format!(
                " Keinen Zugriff mehr haben: {}.",
                change.lose.join("; ")
            ));
        }
        Ok((
            answer,
            json!({"changed": true, "gain": change.gain, "lose": change.lose}),
        ))
    }

    pub(super) async fn newsletter_group_delete(&self, a: &Value, user: Option<u64>) -> Ergebnis {
        self.only_superadmin(user).await?;
        let groups = newsletter_groups::list(&self.store)
            .await
            .map_err(message)?;
        let g = find_group(&groups, text(a, "group")?)?;
        let names = newsletter_groups::members(&self.store, g.id)
            .await
            .map_err(message)?;
        let who = if names.is_empty() {
            "Kein Newsletter ist drin.".to_string()
        } else {
            format!(
                "Die Newsletter {} bleiben, nur ohne Gruppe.",
                names.join(", ")
            )
        };
        let who = if g.people.is_empty() {
            who
        } else {
            format!(
                "{who} Die Rollen für diese Gruppe verlieren: {}.",
                g.people.join(", ")
            )
        };
        if let Some(asked) = ask(
            format!("Die Gruppe „{}“ wird gelöscht. {who}", g.name),
            &format!("newsletter_group_delete {}", g.id),
            a,
        ) {
            return asked;
        }
        newsletter_groups::delete(&self.store, g.id, "mcp", user, chrono::Utc::now())
            .await
            .map_err(message)?;
        Ok((
            format!("Die Gruppe „{}“ ist gelöscht. {who}", g.name),
            json!({"changed": true, "newsletters": names}),
        ))
    }
}
