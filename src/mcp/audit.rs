//! The assistant's view of the audit log: the same entries and filters as the page "Protokoll".

use super::{Ergebnis, Server, zeit_de};
use crate::audit::{Area, Query};
use crate::permissions::Access;
use serde_json::{Value, json};

impl Server {
    pub(super) async fn audit_log(&self, args: &Value, z: &Access) -> Ergebnis {
        let failed = |e: crate::store::StoreError| {
            tracing::error!("audit log: {e}");
            "Das Protokoll konnte nicht geladen werden.".to_string()
        };
        let mut query: Query = serde_json::from_value(args.clone())
            .map_err(|_| "Bitte die Filterwerte prüfen.".to_string())?;
        let person = query.person.take().filter(|p| !p.trim().is_empty());
        let mut filter = query.filter()?;
        if let Some(person) = person {
            filter.person = Some(
                crate::audit::person_named(&self.store, person.trim())
                    .await
                    .map_err(failed)?
                    .ok_or(
                        "Von dieser Person steht nichts im Protokoll (Name oder Adresse angeben).",
                    )?,
            );
        }
        let page = crate::audit::list(&self.store, &filter, |right| z.has(right))
            .await
            .map_err(failed)?;
        let next_before = page
            .more
            .then(|| page.entries.last().map(|e| e.id))
            .flatten();
        let mut lines: Vec<String> = page
            .entries
            .iter()
            .map(|e| {
                let mut line = format!("{} · {}: {}", zeit_de(e.at.naive_utc()), e.who, e.text);
                if let Some(object) = &e.object {
                    match &object.label {
                        // Recipients are never named; their page is linked.
                        Some(_) if e.object_kind == "Empfänger" => {
                            line.push_str(&format!(" (Empfänger {})", object.id))
                        }
                        Some(label) => line.push_str(&format!(": {label}")),
                        None => line.push_str(&format!(" ({} gelöscht)", e.object_kind)),
                    }
                }
                if !e.details.is_empty() {
                    line.push_str(&format!(" – {}", e.details));
                }
                line
            })
            .collect();
        if lines.is_empty() {
            lines.push("Keine Einträge zu diesem Filter.".into());
        }
        if let Some(before) = next_before {
            lines.push(format!("Weitere Einträge mit before={before}."));
        }
        Ok((
            lines.join("\n"),
            json!({"entries": page.entries, "more": page.more, "total": page.total, "next_before": next_before}),
        ))
    }
}

pub(super) fn tool() -> Value {
    let areas: Vec<&str> = Area::ALL.iter().map(|a| a.key()).collect();
    json!({
        "name": "audit_log",
        "title": "Read the audit log",
        "description": "Who did what and when with one newsletter, newest first: the same entries and filters as \
                        the page \"Protokoll\" in the administration. Contains no addresses of recipients.",
        "inputSchema": {"type": "object", "properties": {
            "newsletter": {"type": "string", "description": "Name of the newsletter (see newsletters)"},
            "person": {"type": "string", "description": "Name or sign-in address of who acted"},
            "area": {"type": "string", "enum": areas},
            "action": {"type": "string", "description": "One action key as returned in entries, e.g. versand.freigeben"},
            "object_type": {"type": "string", "description": "With object_id: only this object, e.g. campaign, tag, form, user, contact, mailserver"},
            "object_id": {"type": "integer"},
            "from": {"type": "string", "description": "First day, YYYY-MM-DD (German time)"},
            "to": {"type": "string", "description": "Last day, YYYY-MM-DD (German time)"},
            "before": {"type": "integer", "description": "next_before of the previous answer, for older entries"},
            "limit": {"type": "integer", "description": "Entries per answer (default 50, at most 200)"}
        }},
        "annotations": {"readOnlyHint": true, "openWorldHint": false}
    })
}
