//! Converting a pasted mail into blocks through the assistant: a dry run first, saved only with `execute`.

use super::{Ergebnis, Server, meldung, nummer};
use crate::mail_convert::{ConvertError, Mode, summary};
use crate::rechte::Umfang;
use serde_json::{Value, json};

impl Server {
    pub(super) async fn draft_convert_blocks(&self, a: &Value, umfang: &Umfang) -> Ergebnis {
        let id = nummer(a, "id")?;
        self.versand_pruefen(id, a, umfang).await?;
        let execute = a["execute"].as_bool().unwrap_or(false);
        if execute {
            self.tag_draft_gate(id, umfang).await?;
        }
        let mode = if execute {
            Mode::Save(None)
        } else {
            Mode::Preview
        };
        let c = match self.store.convert_campaign(id, mode).await {
            Ok(c) => c,
            Err(ConvertError::Refused(text)) => return Err(text),
            Err(ConvertError::Changed) => {
                return Err("Der Entwurf wurde inzwischen geändert.".into());
            }
            Err(ConvertError::Store(e)) => return Err(meldung(e, id)),
        };
        let found = summary(&c.conversion.found);
        let text = if c.saved {
            format!(
                "Entwurf {id} besteht jetzt aus Bausteinen. {found} Betreff und Textfassung sind unverändert. \
                 Als Nächstes eine Test-Mail senden."
            )
        } else {
            format!(
                "Probelauf: nichts gespeichert. {found} Zeig der Person die Bausteine; erst nach ihrem Ja mit \
                 execute: true erneut aufrufen."
            )
        };
        let mut data = c.json();
        // The assistant reads the blocks; both mails in full would only fill the answer.
        if let Some(o) = data.as_object_mut() {
            o.remove("before");
            o.remove("after");
            o.remove("revision");
        }
        Ok((text, data))
    }
}

pub(super) fn tools() -> Vec<Value> {
    vec![json!({
        "name": "draft_convert_blocks",
        "title": "Eingefügte Mail in Bausteine umwandeln",
        "description": "Wandelt das HTML eines Entwurfs (z. B. aus Mailchimp kopiert) in Bausteine um: Überschriften, \
                        Texte, Bilder aus „Medien“, Knöpfe und Trennlinien werden erkannt, alles andere bleibt als \
                        HTML-Stück, wie es war. Texte und Links bleiben gleich. Ohne execute ein Probelauf, der nichts \
                        speichert; execute: true erst nach dem Ja der Person. Betreff und Textfassung ändern sich nicht.",
        "inputSchema": {"type": "object", "properties": {
            "id": {"type": "integer", "description": "Nummer des Entwurfs"},
            "execute": {"type": "boolean", "description": "true = umwandeln und speichern; weglassen = Probelauf"},
            "newsletter": {"type": "string", "description": "Kennung oder Name des Newsletters; nur nötig, wenn es mehrere gibt"}
        }, "required": ["id"]},
        "annotations": {"readOnlyHint": false, "destructiveHint": false, "openWorldHint": false}
    })]
}
