//! Look of the administration through the assistant: the same function as „Aussehen der Verwaltung“ in the settings.

use super::{Ergebnis, Server};
use crate::admin_branding::{self, Change};
use serde_json::{Value, json};

impl Server {
    pub(super) async fn admin_appearance(&self, user: Option<u64>) -> Ergebnis {
        self.only_superadmin(user).await?;
        let look = admin_branding::load(&self.store)
            .await
            .map_err(|e| e.to_string())?;
        let own = "Vorgabe des Programms";
        let chosen = |b: bool| if b { "eigenes Bild" } else { own };
        let text = format!(
            "Aussehen der Verwaltung (für alle Newsletter): Name {}, Farbe {}, Logo {}, Symbol {}.",
            look.name.as_deref().unwrap_or(own),
            look.color.as_deref().unwrap_or(own),
            chosen(look.has_logo),
            chosen(look.has_symbol),
        );
        Ok((text, json!(look)))
    }

    pub(super) async fn admin_appearance_save(&self, a: &Value, user: Option<u64>) -> Ergebnis {
        self.only_superadmin(user).await?;
        let change: Change = serde_json::from_value(a.clone())
            .map_err(|_| "Die Angaben für admin_appearance_save sind ungültig.".to_string())?;
        // An image from "Medien" comes from one newsletter; the look itself belongs to none.
        let chosen = if change.logo_media_id.is_some() || change.symbol_media_id.is_some() {
            let newsletter = a["newsletter"].as_str();
            Some(self.fuer_kunden(user, "media_list", newsletter).await?.0)
        } else {
            None
        };
        let media = chosen.as_ref().map_or(&self.store, |s| &s.store);
        let now = chrono::Utc::now();
        admin_branding::save(&self.store, media, &change, "mcp", user, now)
            .await
            .map_err(|e| e.to_string())?;
        self.admin_appearance(user).await
    }
}

pub(super) fn tools() -> Vec<Value> {
    vec![
        json!({"name": "admin_appearance", "title": "Aussehen der Verwaltung ansehen",
            "description": "Name, Farbe, Logo und Symbol der Verwaltung; gilt für die ganze Installation. Nur mit dem Recht für Servereinstellungen.",
            "inputSchema": {"type": "object", "properties": {}},
            "annotations": {"readOnlyHint": true, "openWorldHint": false}}),
        json!({"name": "admin_appearance_save", "title": "Aussehen der Verwaltung ändern",
            "description": "Ändert Name, Farbe, Logo oder Symbol der Verwaltung, ihrer Anmeldeseite und der App auf dem Handy \
                (nicht das Aussehen der Newsletter, dafür newsletter_settings_save). Nur genannte Felder ändern sich, ein \
                leerer Text stellt die Vorgabe her. Nur mit dem Recht für Servereinstellungen.",
            "inputSchema": {"type": "object", "properties": {
                "name": {"type": "string", "description": "Name, höchstens 40 Zeichen"},
                "color": {"type": "string", "description": "Akzentfarbe, z. B. #7a2e6b"},
                "logo": {"type": "string", "description": "Bilddatei als Base64"},
                "symbol": {"type": "string", "description": "Quadratische Bilddatei ab 180 Pixel als Base64"},
                "logo_media_id": {"type": "integer", "description": "Statt logo: Nummer eines Bildes aus media_list; gespeichert wird eine Kopie"},
                "symbol_media_id": {"type": "integer", "description": "Statt symbol: Nummer eines quadratischen Bildes ab 180 Pixel aus media_list; gespeichert wird eine Kopie"},
                "newsletter": {"type": "string", "description": "Name des Newsletters, aus dessen „Medien“ das Bild stammt; nur nötig, wenn es mehrere gibt (siehe newsletters)"},
                "reset": {"type": "boolean", "description": "true: alles zurück auf die Vorgabe des Programms"}
            }},
            "annotations": {"readOnlyHint": false, "destructiveHint": false, "openWorldHint": false}}),
    ]
}
