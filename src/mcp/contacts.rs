use super::{Ergebnis, Server};
use crate::{
    rechte::Umfang,
    verwaltung::{ContactFilter, contact_page},
};
use serde_json::{Value, json};

impl Server {
    pub(super) async fn contacts(
        &self,
        args: &Value,
        scope: &Umfang,
        draft_scope: &Umfang,
    ) -> Ergebnis {
        let filter: ContactFilter = serde_json::from_value(args.clone())
            .map_err(|_| "Bitte die Filterwerte prüfen.".to_string())?;
        let page = contact_page(&self.store, scope, draft_scope, &filter, chrono::Utc::now())
            .await
            .map_err(|error| {
                if error.status() == axum::http::StatusCode::NOT_FOUND {
                    "Diesen Entwurf gibt es nicht."
                } else if error.status().is_client_error() {
                    "Bitte die Filterwerte und den Zeitraum prüfen."
                } else {
                    "Die Empfänger konnten nicht geladen werden."
                }
                .to_string()
            })?;
        let mut lines = vec![format!("{} Treffer · Seite {}", page.total, page.page)];
        if !page.sentence.is_empty() {
            lines.push(page.sentence.clone());
        }
        lines.extend(
            page.contacts
                .iter()
                .filter_map(|row| row["email"].as_str().map(String::from)),
        );
        let contacts: Vec<_> = page
            .contacts
            .iter()
            .map(|row| {
                json!({
                    "id":row["id"], "email":row["email"], "status":row["status"],
                    "source":row["herkunft"], "signed_up_at":row["angemeldet_am"],
                    "confirmed_at":row["bestaetigt_am"], "unsubscribed_at":row["abgemeldet_am"],
                    "undeliverable":row["unzustellbar"], "tags":row["tags"]
                })
            })
            .collect();
        Ok((
            lines.join("\n"),
            json!({"contacts":contacts,"total":page.total,"sentence":page.sentence,"page":page.page,"per_page":page.per_page}),
        ))
    }
}

pub(super) fn tool() -> Value {
    let ids = json!({"type":"array","items":{"type":"integer","minimum":1},"maxItems":100});
    let date = json!({"type":"string","format":"date"});
    json!({
        "name":"contacts","title":"Empfänger filtern",
        "description":"Zählt Treffer und zeigt 50 Adressen je Seite. Tag- und Gruppen-IDs aus tags und groups. Alle tags_all, mindestens ein tags_any, kein tags_none. Zeitraum einschließlich beider Tage (Berlin).",
        "inputSchema":{"type":"object","properties":{
            "customer":{"type":"string","description":"Name des Kunden (siehe kunden)"},
            "search":{"type":"string"},"campaign":{"type":"integer","minimum":1,"description":"Nummer eines Entwurfs: nur wer ihn bekommt (campaign_part included) oder nicht dabei ist (excluded)"},"campaign_part":{"type":"string","enum":["included","excluded"]},"page":{"type":"integer","minimum":1},
            "tags_all":ids,"tags_any":ids,"tags_none":ids,"groups":ids,
            "statuses":{"type":"array","items":{"type":"string","enum":["subscribed","pending","unsubscribed","cleaned","none","undeliverable"]}},
            "sources":{"type":"array","items":{"type":"string","enum":["form","staff","import"]}},
            "signed_up_from":date,"signed_up_to":date,"deliverable":{"type":"boolean"}
        }},
        "annotations":{"readOnlyHint":true,"destructiveHint":false,"idempotentHint":true,"openWorldHint":false}
    })
}
