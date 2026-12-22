//! Groups of addresses for the assistant; same rules as the administration.

use super::tags::fehler as tag_error;
use super::{Ergebnis, Server, text};
use crate::rechte::{Umfang, Zugriff};
use crate::store::StoreError;
use serde_json::{Value, json};

fn fehler(e: StoreError) -> String {
    match e {
        StoreError::NotFound => "Diese Adressgruppe gibt es nicht (siehe groups).".into(),
        e => tag_error(e),
    }
}

fn all_newsletters(z: &Zugriff) -> Result<(), String> {
    let u = super::tags::umfang(z, "assistent.versenden", "kontakte.aendern")?;
    if u == Umfang::Alle {
        Ok(())
    } else {
        Err("Adressgruppen gelten für alle Newsletter. Dafür fehlt das Recht.".into())
    }
}

impl Server {
    pub(super) async fn groups(&self, z: &Zugriff) -> Ergebnis {
        let u = super::tags::umfang(z, "assistent.lesen", "kontakte.lesen")?;
        let list = self
            .store
            .contact_groups(&u.kontakte("c"))
            .await
            .map_err(fehler)?;
        let lines: Vec<String> = list
            .iter()
            .map(|g| format!("{}: {} Adressen", g.name, g.count))
            .collect();
        let message = if lines.is_empty() {
            "Noch keine Adressgruppe.".to_string()
        } else {
            lines.join("\n")
        };
        Ok((message, json!({"groups": list})))
    }

    pub(super) async fn group_save(&self, a: &Value, z: &Zugriff, user: Option<u64>) -> Ergebnis {
        all_newsletters(z)?;
        let name = text(a, "name")?;
        let (id, action) = match a["group"].as_str() {
            Some(old) => {
                let (id, _) = self.store.contact_group(old).await.map_err(fehler)?;
                self.store
                    .rename_contact_group(id, name)
                    .await
                    .map_err(fehler)?;
                (id, "contact_group.rename")
            }
            None => (
                self.store
                    .create_contact_group(name)
                    .await
                    .map_err(fehler)?,
                "contact_group.create",
            ),
        };
        self.protokoll(user, action, ("contact_group", id), name)
            .await;
        Ok((
            format!("Adressgruppe „{}“ gespeichert.", name.trim()),
            json!({"id": id}),
        ))
    }

    pub(super) async fn group_delete(&self, a: &Value, z: &Zugriff, user: Option<u64>) -> Ergebnis {
        all_newsletters(z)?;
        let (id, name) = self
            .store
            .contact_group(text(a, "group")?)
            .await
            .map_err(fehler)?;
        self.store.delete_contact_group(id).await.map_err(fehler)?;
        self.protokoll(user, "contact_group.delete", ("contact_group", id), &name)
            .await;
        Ok((
            format!("Adressgruppe „{name}“ gelöscht. Die Adressen bleiben."),
            json!({"id": id}),
        ))
    }

    pub(super) async fn group_members(
        &self,
        a: &Value,
        z: &Zugriff,
        user: Option<u64>,
    ) -> Ergebnis {
        all_newsletters(z)?;
        let (id, name) = self
            .store
            .contact_group(text(a, "group")?)
            .await
            .map_err(fehler)?;
        let active = a["active"]
            .as_bool()
            .ok_or("active (true oder false) fehlt")?;
        let u = super::tags::umfang(z, "assistent.versenden", "kontakte.aendern")?;
        let (ids, unknown) = self.address_ids(a, &u).await?;
        let changed = self
            .store
            .set_group_members(id, &ids, active, chrono::Utc::now())
            .await
            .map_err(fehler)?;
        self.protokoll(
            user,
            "contact_group.members",
            ("contact_group", id),
            &format!("{changed} Adressen, aufgenommen: {active}"),
        )
        .await;
        let verb = if active {
            "aufgenommen in"
        } else {
            "entfernt aus"
        };
        Ok((
            format!("{changed} Adressen {verb} „{name}“."),
            json!({"changed": changed, "unknown": unknown}),
        ))
    }
}

pub(super) fn tools() -> Vec<Value> {
    let group = json!({"type": "string", "description": "Name der Adressgruppe (siehe groups)"});
    let writes = |destructive: bool| json!({"readOnlyHint": false, "destructiveHint": destructive, "openWorldHint": false});
    vec![
        json!({"name": "groups", "title": "Adressgruppen auflisten",
            "description": "Adressgruppen ordnen Adressen. Sie ändern nie, wer eine Mail bekommt.",
            "inputSchema": {"type": "object", "properties": {}},
            "annotations": {"readOnlyHint": true, "openWorldHint": false}}),
        json!({"name": "group_save", "title": "Adressgruppe anlegen oder umbenennen",
            "description": "Ohne group neu anlegen, mit group umbenennen.",
            "inputSchema": {"type": "object", "properties": {
                "group": group, "name": {"type": "string"}
            }, "required": ["name"]},
            "annotations": writes(false)}),
        json!({"name": "group_members", "title": "Adressen in eine Adressgruppe aufnehmen oder entfernen",
            "description": "Nimmt vorhandene Adressen auf (active=true) oder entfernt sie. Verschickt nichts.",
            "inputSchema": {"type": "object", "properties": {
                "group": group,
                "addresses": {"type": "array", "items": {"type": "string"}},
                "active": {"type": "boolean"}
            }, "required": ["group", "addresses", "active"]},
            "annotations": writes(false)}),
        json!({"name": "group_delete", "title": "Adressgruppe löschen",
            "description": "Löscht die Adressgruppe; die Adressen bleiben.",
            "inputSchema": {"type": "object", "properties": {"group": group}, "required": ["group"]},
            "annotations": writes(true)}),
    ]
}
