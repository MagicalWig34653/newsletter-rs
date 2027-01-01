use super::{Ergebnis, Server};
use crate::{overview_layout as layout, permissions::Access};
use serde_json::{Value, json};

impl Server {
    /// The own arrangement of the overview of the signed-in person: read it, set it or go back to the standard.
    pub(super) async fn overview_layout(
        &self,
        args: &Value,
        rights: &Access,
        user: Option<u64>,
    ) -> Ergebnis {
        let user = user.ok_or("Die eigene Anordnung gibt es nur für eine angemeldete Person.")?;
        let failed = |_| "Die Anordnung konnte nicht gelesen oder gespeichert werden.".to_string();
        let answer = if args["reset"] == true {
            layout::reset(&self.store, user, rights)
                .await
                .map_err(failed)?
        } else if args["tiles"].is_null() {
            layout::read(&self.store, user, rights)
                .await
                .map_err(failed)?
        } else {
            let tiles = layout::parse(rights, &args["tiles"])?;
            layout::save(&self.store, user, rights, tiles)
                .await
                .map_err(failed)?
        };
        let shown: Vec<String> = answer["tiles"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|t| {
                format!(
                    "{} ({})",
                    t["id"].as_str().unwrap_or_default(),
                    t["size"].as_str().unwrap_or_default()
                )
            })
            .collect();
        let text = format!(
            "Übersicht ({}): {}. Warnungen stehen immer oben.",
            if answer["customized"] == true {
                "angepasst"
            } else {
                "Standard"
            },
            if shown.is_empty() {
                "keine Kacheln".to_string()
            } else {
                shown.join(", ")
            }
        );
        Ok((text, answer))
    }
}

pub(super) fn tool() -> Value {
    json!({
        "name": "overview_layout",
        "title": "Eigene Übersicht anordnen",
        "description": "Liest oder ändert, welche Kacheln die angemeldete Person in ihrer Übersicht sieht, in welcher Reihenfolge und Größe (s = 1, m = 2, l = 4 von 4 Spalten). Ohne tiles und reset wird nur gelesen; die Antwort nennt unter catalog alle Kacheln, die es für die Person gibt, mit erlaubten Größen. tiles ersetzt die ganze Anordnung in der angegebenen Reihenfolge. Gilt nur für die eigene Person und diesen Newsletter. Warnungen sind keine Kacheln und bleiben immer oben. Die Kachel started_draft („Angefangen“ mit „Weiterschreiben“) steht ohne Änderung ganz oben und ist nur zu sehen, wenn ein Entwurf angefangen ist.",
        "inputSchema": {"type": "object", "properties": {
            "newsletter": {"type": "string", "description": "Name des Newsletters (siehe newsletters)"},
            "tiles": {"type": "array", "items": {"type": "object", "properties": {
                "id": {"type": "string"}, "size": {"type": "string", "enum": ["s", "m", "l"]}
            }, "required": ["id", "size"]}},
            "reset": {"type": "boolean", "description": "true = zurück zum Standard"}
        }},
        "annotations": {"readOnlyHint": false, "destructiveHint": false, "idempotentHint": true, "openWorldHint": false}
    })
}
