//! Signup protection through the assistant: the same switches and numbers as the settings page.

use super::{Ergebnis, Server};
use crate::signup_guard::{Module, SaveError, Switches};
use serde_json::{Value, json};

fn way_label(way: &str) -> &'static str {
    match way {
        "system" => "Anmeldeseite unter der Systemadresse",
        "domain" => "Anmeldeseite unter Ihrer Domain",
        _ => "Formulare auf Ihrer Website",
    }
}

fn state_label(state: &str) -> &'static str {
    match state {
        "on" => "geschützt",
        "not_set_up" => "noch nicht eingerichtet",
        _ => "aus",
    }
}

/// One line per way: state and numbers of the last 30 days.
fn summary(v: &Value) -> String {
    if v["enabled"] != true {
        return "Der Anmeldeschutz ist aus.".into();
    }
    let lines: Vec<String> = v["ways"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|w| {
            format!(
                "{}: {}, in 30 Tagen {} angenommen, {} abgewiesen",
                way_label(w["way"].as_str().unwrap_or_default()),
                state_label(w["state"].as_str().unwrap_or_default()),
                w["passed"],
                w["rejected"]
            )
        })
        .collect();
    format!("Der Anmeldeschutz ist an.\n{}", lines.join("\n"))
}

impl Server {
    async fn protection(&self) -> Result<std::sync::Arc<Module>, String> {
        Module::of(&self.store, &self.settings.public_url)
            .await
            .map_err(|e| e.to_string())
    }

    pub(super) async fn signup_protection(&self) -> Ergebnis {
        let v = self
            .protection()
            .await?
            .overview(self.store.mandant(), chrono::Utc::now())
            .await
            .map_err(|e| e.to_string())?;
        Ok((summary(&v), v))
    }

    pub(super) async fn signup_protection_save(&self, args: &Value, user: Option<u64>) -> Ergebnis {
        let module = self.protection().await?;
        let customer = self.store.mandant();
        let current = crate::signup_guard::switches(&self.store, customer)
            .await
            .map_err(|e| e.to_string())?;
        // Only the named fields change.
        let mut merged = serde_json::to_value(&current).map_err(|e| e.to_string())?;
        for key in ["enabled", "system", "domain", "forms", "form_hosts"] {
            if let Some(v) = args.get(key) {
                merged[key] = v.clone();
            }
        }
        let input: Switches = serde_json::from_value(merged).map_err(|e| e.to_string())?;
        let now = chrono::Utc::now();
        match module.save(customer, input, (user, "mcp"), now).await {
            Ok(_) => {}
            Err(SaveError::Invalid(t)) => return Err(t),
            Err(SaveError::Store(e)) => return Err(e.to_string()),
        }
        let v = module
            .overview(customer, now)
            .await
            .map_err(|e| e.to_string())?;
        Ok((format!("Gespeichert. {}", summary(&v)), v))
    }
}

pub(super) fn tools() -> Vec<Value> {
    let newsletter = json!({"type": "string", "description": "Name des Newsletters; nur nötig, wenn es mehrere gibt (siehe newsletters)"});
    let switch = |description: &str| json!({"type": "boolean", "description": description});
    vec![
        json!({"name": "signup_protection", "title": "Anmeldeschutz ansehen",
            "description": "Ob der Schutz vor automatischen Anmeldungen an ist, je Weg (Anmeldeseite unter der \
                            Systemadresse, unter der eigenen Domain, Formulare auf der Website) und wie viele \
                            Anmeldungen in den letzten 30 Tagen angenommen und abgewiesen wurden.",
            "inputSchema": {"type": "object", "properties": {"newsletter": newsletter}},
            "annotations": {"readOnlyHint": true, "openWorldHint": false}}),
        json!({"name": "signup_protection_save", "title": "Anmeldeschutz ändern",
            "description": "Schaltet den Schutz vor automatischen Anmeldungen und seine Wege. Nur genannte Felder \
                            ändern sich. Für Formulare braucht es die Adressen der Website; danach den Code der \
                            Formulare neu einfügen (siehe optin_ways).",
            "inputSchema": {"type": "object", "properties": {
                "newsletter": newsletter,
                "enabled": switch("Anmeldeschutz an oder aus"),
                "system": switch("Anmeldeseite unter der Systemadresse"),
                "domain": switch("Anmeldeseite unter der eigenen Domain"),
                "forms": switch("Formulare auf der Website"),
                "form_hosts": {"type": "array", "items": {"type": "string"},
                    "description": "Adressen der Website mit den Formularen, z. B. www.example.org"}
            }},
            "annotations": {"readOnlyHint": false, "destructiveHint": false, "openWorldHint": false}}),
    ]
}
