//! AI help through the assistant: the same function as the button in the mail editor. The answer is only a
//! proposal; nothing is saved, the person decides and the assistant saves it with `entwurf_speichern`.

use super::{Ergebnis, Server};
use crate::ai_assist::{Request, Suggestion, suggest};
use serde_json::{Value, json};

impl Server {
    pub(super) async fn ai_assist(&self, a: &Value, user: Option<u64>) -> Ergebnis {
        let mut request: Request = serde_json::from_value(a.clone())
            .map_err(|_| "Die Angaben für ai_assist sind ungültig.".to_string())?;
        request.public_url = self.settings.public_url.clone();
        let s: Suggestion = suggest(
            &self.store,
            &self.key,
            &self.installation.claude_endpoint(),
            user.unwrap_or(0),
            chrono::Utc::now(),
            &request,
        )
        .await
        .map_err(|e| e.text())?;
        let what = match s.kind {
            "blocks" => "Bausteine für die Mail",
            "text" => "ein neuer Text",
            _ => "neues HTML",
        };
        Ok((
            format!(
                "Vorschlag der KI-Hilfe: {what} (heute {} von {} Vorschlägen genutzt). Noch nichts gespeichert: \
                 zeige der Person den Vorschlag und speichere ihn erst nach ihrem Ja mit entwurf_speichern. \
                 Die Test-Mail und die Freigabe bleiben wie sonst.",
                s.used, s.limit
            ),
            s.json(),
        ))
    }
}

pub(super) fn tools() -> Vec<Value> {
    vec![
        json!({"name": "ai_assist", "title": "KI-Hilfe für den Mail-Text",
        "description": "Fragt Claude nach einem Vorschlag für den Inhalt einer Mail; speichert nichts. action \
            \"generate\": Bausteine aus einer Beschreibung (instruction; optional blocks oder html als aktueller \
            Stand). action \"rewrite\": einen Ausschnitt umschreiben (style: rewrite, shorten oder improve; \
            input: der Ausschnitt; format: text oder html; instruction: optionaler Wunsch). action \"repair\": \
            HTML mailtauglich machen (html). action \"convert\": eine eingefügte Mail (html) in Bausteine umwandeln, \
            die gleich aussehen; die Antwort sind geprüfte Bausteine mit denselben Wörtern und Links, nie neues \
            HTML. Nur wenn die Person das verlangt: der Inhalt der Mail geht dabei an Claude. Geht nur der Inhalt des Entwurfs an Claude, nie Empfänger. Ohne \
            Schlüssel in den Einstellungen („Server“) gibt es eine Fehlermeldung; pro Person und Tag gibt es ein \
            Limit.",
        "inputSchema": {"type": "object", "properties": {
            "action": {"type": "string", "enum": ["generate", "rewrite", "repair", "convert"]},
            "instruction": {"type": "string", "description": "generate: was die Mail sagen soll; rewrite: optionaler Wunsch"},
            "style": {"type": "string", "enum": ["rewrite", "shorten", "improve"], "description": "nur rewrite"},
            "input": {"type": "string", "description": "nur rewrite: der Ausschnitt"},
            "format": {"type": "string", "enum": ["text", "html"], "description": "nur rewrite: Art des Ausschnitts"},
            "blocks": {"type": "array", "description": "nur generate: die Bausteine der Mail, wie sie jetzt sind", "items": {"type": "object"}},
            "html": {"type": "string", "description": "generate: aktuelles HTML; repair: das HTML; convert: die eingefügte Mail"},
            "newsletter": {"type": "string", "description": "Name of the newsletter (only if there are several)"}
        }, "required": ["action"]},
        "annotations": {"readOnlyHint": false, "destructiveHint": false, "openWorldHint": true}}),
    ]
}
