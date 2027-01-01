//! Templates through the assistant: save a draft as a template, list them, rename, delete, and start a draft from one.

use super::assign::message;
use super::{Ergebnis, Server, nummer, text};
use crate::mail_blocks::opened_blocks;
use crate::mail_templates::Template;
use crate::permissions::Scope;
use crate::store::StoreError;
use serde_json::{Value, json};

fn template_json(t: &Template) -> Value {
    json!({
        "id": t.id,
        "name": t.name,
        "subject": t.subject,
        "newsletter_id": t.newsletter_id,
        "blocks": t.blocks.as_deref().and_then(|b| serde_json::from_str::<Value>(b).ok()),
        "text_manual": t.text_manual,
        "updated_at": t.updated_at.and_utc().to_rfc3339(),
    })
}

impl Server {
    /// Reads a draft or send with its blocks.
    pub(super) async fn draft_read(&self, a: &Value, umfang: &Scope) -> Ergebnis {
        let id = nummer(a, "id")?;
        self.versand_pruefen(id, a, umfang).await?;
        let c = self.store.campaign(id).await.map_err(message)?;
        let (blocks, text_manual) = self.store.campaign_blocks(id).await.map_err(message)?;
        // A mail without blocks lists its places by name for draft_text_replace (also two equal passages).
        let places = match (&blocks, c.body_html.as_deref()) {
            (None, Some(html)) if !html.trim().is_empty() => Value::from(
                crate::text_edit::named_places(html)
                    .into_iter()
                    .map(|p| {
                        let kind = if p.link { "link" } else { "text" };
                        json!({"place": p.name, kind: p.value})
                    })
                    .collect::<Vec<_>>(),
            ),
            _ => Value::Null,
        };
        Ok((
            format!("Newsletter {id} „{}“.", c.subject),
            json!({
                "id": id,
                "betreff": c.subject,
                "text": c.body_text,
                "html": c.body_html,
                "blocks": blocks.and_then(|b| opened_blocks(&b, &c.status)),
                "places": places,
                "text_manual": text_manual,
                "status": c.status,
            }),
        ))
    }

    pub(super) async fn template_save(
        &self,
        a: &Value,
        umfang: &Scope,
        user: Option<u64>,
    ) -> Ergebnis {
        let id = nummer(a, "id")?;
        let name = text(a, "name")?;
        self.versand_pruefen(id, a, umfang).await?;
        self.tag_draft_gate(id, umfang).await?;
        let now = chrono::Utc::now();
        let template = self
            .store
            .template_from_campaign(id, name, now)
            .await
            .map_err(|e: StoreError| message(e))?;
        self.audit("template.save", template, name, user).await;
        Ok((
            format!(
                "Vorlage „{}“ gespeichert (Nr. {template}). Neue Entwürfe daraus legt draft_create_from_template an.",
                name.trim()
            ),
            json!({"id": template}),
        ))
    }

    pub(super) async fn template_list(&self, umfang: &Scope) -> Ergebnis {
        let list = self
            .store
            .templates(umfang)
            .await
            .map_err(|e: StoreError| message(e))?;
        let text = if list.is_empty() {
            "Noch keine Vorlagen. template_save legt eine aus einem Entwurf an.".to_string()
        } else {
            list.iter()
                .map(|t| format!("Nr. {} „{}“", t.id, t.name))
                .collect::<Vec<_>>()
                .join(", ")
        };
        Ok((
            text,
            json!({"templates": list.iter().map(template_json).collect::<Vec<_>>()}),
        ))
    }

    pub(super) async fn template_rename(
        &self,
        a: &Value,
        umfang: &Scope,
        user: Option<u64>,
    ) -> Ergebnis {
        let id = nummer(a, "id")?;
        let name = text(a, "name")?;
        self.store
            .template_rename(id, name, umfang, chrono::Utc::now())
            .await
            .map_err(|e: StoreError| message(e))?;
        self.audit("template.rename", id, name, user).await;
        Ok((
            format!("Vorlage {id} heißt jetzt „{}“.", name.trim()),
            json!({"id": id}),
        ))
    }

    /// Deletes a template for good, only after the person said yes (`confirm`).
    pub(super) async fn template_delete(
        &self,
        a: &Value,
        umfang: &Scope,
        user: Option<u64>,
    ) -> Ergebnis {
        let id = nummer(a, "id")?;
        let t = self
            .store
            .template(id, umfang)
            .await
            .map_err(|e: StoreError| message(e))?;
        if a["confirm"].as_bool() != Some(true) {
            return Ok((
                format!(
                    "Noch nichts gelöscht. Vorlage {id} „{}“ würde endgültig gelöscht; entworfene Mails daraus bleiben. \
                     Frag die Person und rufe dann mit confirm: true auf.",
                    t.name
                ),
                json!({"deleted": false}),
            ));
        }
        self.store
            .template_delete(id, umfang)
            .await
            .map_err(|e: StoreError| message(e))?;
        self.audit("template.delete", id, &t.name, user).await;
        Ok((
            format!("Vorlage {id} „{}“ gelöscht.", t.name),
            json!({"deleted": true}),
        ))
    }

    pub(super) async fn draft_create_from_template(
        &self,
        a: &Value,
        umfang: &Scope,
        user: Option<u64>,
    ) -> Ergebnis {
        let id = nummer(a, "id")?;
        let draft = self
            .store
            .draft_from_template(id, a["betreff"].as_str(), umfang, chrono::Utc::now())
            .await
            .map_err(|e: StoreError| message(e))?;
        if let Err(e) = self
            .store
            .mark_edited(draft, user, chrono::Utc::now())
            .await
        {
            tracing::error!("Record draft change: {e}");
        }
        self.audit("template.use", id, "", user).await;
        Ok((
            format!(
                "Entwurf {draft} aus Vorlage {id} angelegt, ohne Empfängerauswahl. Als Nächstes prüfen, ändern \
                 (entwurf_speichern) und eine Test-Mail senden."
            ),
            json!({"id": draft}),
        ))
    }

    async fn audit(&self, action: &str, template: u64, details: &str, user: Option<u64>) {
        if let Err(e) = crate::benutzer::protokollieren(
            self.store.pool(),
            self.store.mandant(),
            user,
            "mcp",
            action,
            ("template", Some(template)),
            details,
            chrono::Utc::now(),
        )
        .await
        {
            tracing::error!("Write log: {e}");
        }
    }
}

pub(super) fn tools() -> Vec<Value> {
    let id = json!({"type": "integer", "description": "Nummer der Vorlage (aus template_list)"});
    vec![
        json!({"name": "template_save", "title": "Entwurf als Vorlage speichern",
            "description": "Speichert Bausteine (oder HTML) und Text eines Entwurfs als Vorlage des Newsletters, ohne \
                            Empfänger. Verschickt nichts.",
            "inputSchema": {"type": "object", "properties": {
                "id": {"type": "integer", "description": "Nummer des Entwurfs (aus newsletter_liste)"},
                "name": {"type": "string", "description": "Name der Vorlage, im Newsletter einmalig"}
            }, "required": ["id", "name"]},
            "annotations": {"readOnlyHint": false, "destructiveHint": false, "openWorldHint": false}}),
        json!({"name": "template_list", "title": "Vorlagen auflisten",
            "description": "Die Vorlagen des Newsletters mit Namen, Betreff und Bausteinen.",
            "inputSchema": {"type": "object", "properties": {}},
            "annotations": {"readOnlyHint": true, "openWorldHint": false}}),
        json!({"name": "template_rename", "title": "Vorlage umbenennen",
            "description": "Ändert nur den Namen der Vorlage.",
            "inputSchema": {"type": "object", "properties": {
                "id": id, "name": {"type": "string", "description": "Neuer Name"}
            }, "required": ["id", "name"]},
            "annotations": {"readOnlyHint": false, "destructiveHint": false, "idempotentHint": true, "openWorldHint": false}}),
        json!({"name": "template_delete", "title": "Vorlage löschen",
            "description": "Löscht eine Vorlage endgültig; Entwürfe, die daraus entstanden sind, bleiben. Erst nach dem \
                            Ja der Person mit confirm: true.",
            "inputSchema": {"type": "object", "properties": {
                "id": id, "confirm": {"type": "boolean", "description": "true erst nach dem Ja der Person"}
            }, "required": ["id"]},
            "annotations": {"readOnlyHint": false, "destructiveHint": true, "openWorldHint": false}}),
        json!({"name": "draft_create_from_template", "title": "Entwurf aus Vorlage anlegen",
            "description": "Legt einen neuen Entwurf mit den Bausteinen der Vorlage an; ohne betreff gilt der Betreff \
                            der Vorlage, sonst ihr Name. Die Bausteine bleiben änderbar (entwurf_speichern mit id).",
            "inputSchema": {"type": "object", "properties": {
                "id": id, "betreff": {"type": "string", "description": "Optional: Betreff des neuen Entwurfs"}
            }, "required": ["id"]},
            "annotations": {"readOnlyHint": false, "destructiveHint": false, "openWorldHint": false}}),
    ]
}
