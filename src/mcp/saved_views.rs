//! Saved views of the lists for the assistant, with the rights of the administration (`crate::saved_views`).

use super::{Ergebnis, Server, nummer, text};
use crate::permissions::{Access, Scope};
use crate::saved_views::{self as views, Actor, Change, Changed, Error};
use serde_json::{Value, json};

fn actor(scope: &Scope, z: &Access, user: Option<u64>) -> Actor {
    Actor {
        user,
        scope: scope.clone(),
        manages: z.has("kunde.verwalten"),
    }
}

fn refused(e: Error) -> String {
    if let Error::Db(e) = &e {
        tracing::error!("saved views: {e}");
    }
    e.text().to_string()
}

/// The list the call names; without one the recipient list.
fn list_of(a: &Value) -> &str {
    a["list"].as_str().unwrap_or(views::RECIPIENTS)
}

fn only(a: &Value, allowed: &[&str]) -> Result<(), String> {
    match a.as_object().and_then(|o| {
        o.keys()
            .find(|k| !allowed.contains(&k.as_str()) && *k != "newsletter")
    }) {
        Some(field) => Err(format!(
            "Unbekanntes Feld „{field}“. Die Filterwerte gehören in `filter`."
        )),
        None => Ok(()),
    }
}

impl Server {
    pub(super) async fn saved_views_list(
        &self,
        a: &Value,
        scope: &Scope,
        z: &Access,
        user: Option<u64>,
    ) -> Ergebnis {
        only(a, &["list"])?;
        let list = list_of(a);
        let found = views::list(
            &self.store,
            &actor(scope, z, user),
            list,
            chrono::Utc::now(),
        )
        .await
        .map_err(refused)?;
        let all = if list == views::RECIPIENTS {
            "Alle Empfänger"
        } else {
            "Alle Einträge"
        };
        let mut lines = vec![format!("{all}: {}", found.total)];
        lines.extend(found.views.iter().map(|v| {
            let whom = if v.shared {
                "für alle"
            } else {
                "nur für mich"
            };
            format!("{} · {}: {} ({whom})", v.id, v.name, v.count)
        }));
        Ok((lines.join("\n"), json!(found)))
    }

    pub(super) async fn saved_view_create(
        &self,
        a: &Value,
        scope: &Scope,
        z: &Access,
        user: Option<u64>,
    ) -> Ergebnis {
        only(a, &["list", "name", "filter", "shared"])?;
        let name = text(a, "name")?;
        let shared = a["shared"].as_bool().unwrap_or_default();
        let id = views::create(
            &self.store,
            &actor(scope, z, user),
            list_of(a),
            name,
            &a["filter"],
            shared,
            chrono::Utc::now(),
        )
        .await
        .map_err(refused)?;
        if shared {
            self.protokoll(user, "saved_view.create", ("saved_view", id), name.trim())
                .await;
        }
        Ok((
            format!("Ansicht „{}“ gespeichert.", name.trim()),
            json!({"id": id}),
        ))
    }

    async fn record_view(&self, user: Option<u64>, action: &str, id: u64, done: &Changed) {
        if done.shared {
            self.protokoll(user, action, ("saved_view", id), &done.name)
                .await;
        }
    }

    pub(super) async fn saved_view_update(
        &self,
        a: &Value,
        scope: &Scope,
        z: &Access,
        user: Option<u64>,
    ) -> Ergebnis {
        only(a, &["id", "name", "filter", "shared"])?;
        let id = nummer(a, "id")?;
        let change = Change {
            name: a["name"].as_str(),
            filter: a.get("filter").filter(|v| !v.is_null()),
            shared: a["shared"].as_bool(),
        };
        let done = views::update(
            &self.store,
            &actor(scope, z, user),
            id,
            change,
            chrono::Utc::now(),
        )
        .await
        .map_err(refused)?;
        self.record_view(user, "saved_view.update", id, &done).await;
        Ok((
            format!("Ansicht „{}“ gespeichert.", done.name),
            json!({"id": id}),
        ))
    }

    pub(super) async fn saved_view_delete(
        &self,
        a: &Value,
        scope: &Scope,
        z: &Access,
        user: Option<u64>,
    ) -> Ergebnis {
        only(a, &["id"])?;
        let id = nummer(a, "id")?;
        let done = views::delete(&self.store, &actor(scope, z, user), id)
            .await
            .map_err(refused)?;
        self.record_view(user, "saved_view.delete", id, &done).await;
        Ok((
            format!("Ansicht „{}“ gelöscht. Die Einträge bleiben.", done.name),
            json!({"id": id}),
        ))
    }
}

pub(super) fn tools() -> Vec<Value> {
    let newsletter =
        json!({"type":"string","description":"Name des Newsletters (siehe newsletters)"});
    let id = json!({"type":"integer","description":"Nummer der Ansicht (siehe saved_views_list)"});
    let name = json!({"type":"string","description":"Name der Ansicht, höchstens 80 Zeichen"});
    let shared = json!({"type":"boolean","description":"true: für alle dieses Newsletters, sonst nur für dich"});
    let list = json!({"type":"string","enum":["recipients","sends","people","tags","forms"],
        "description":"Liste: Empfänger (Vorgabe), Versände, Personen, Tags oder Formulare"});
    let filter = json!({
        "type":"object",
        "description":"Mindestens ein Feld. recipients: wie bei contacts. sends: search, states (scheduled, running, paused, done), tags (Nummern), from, to. people: search, states (active, not_set_up, blocked, removed), roles (Nummern). tags: search. forms: search, confirmation (yes, no).",
        "properties": {
            "search": {"type":"string"},
            "statuses": {"type":"array","items":{"type":"string","enum":["on_list","subscribed","pending","unsubscribed","cleaned","none","undeliverable"]}},
            "tags_all": {"type":"array","items":{"type":"integer"}},
            "tags_any": {"type":"array","items":{"type":"integer"}},
            "tags_none": {"type":"array","items":{"type":"integer"}},
            "groups": {"type":"array","items":{"type":"integer"}},
            "sources": {"type":"array","items":{"type":"string","enum":["form","staff","import"]}},
            "signed_up_from": {"type":"string","description":"JJJJ-MM-TT"},
            "signed_up_to": {"type":"string","description":"JJJJ-MM-TT"},
            "joined_from": {"type":"string","description":"JJJJ-MM-TT"},
            "states": {"type":"array","items":{"type":"string"}},
            "tags": {"type":"array","items":{"type":"integer"}},
            "roles": {"type":"array","items":{"type":"integer"}},
            "confirmation": {"type":"array","items":{"type":"string","enum":["yes","no"]}},
            "from": {"type":"string","description":"JJJJ-MM-TT"},
            "to": {"type":"string","description":"JJJJ-MM-TT"},
            "deliverable": {"type":"boolean"}
        }
    });
    let write = |destructive: bool| json!({"readOnlyHint":false,"destructiveHint":destructive,"idempotentHint":false,"openWorldHint":false});
    vec![
        json!({
            "name":"saved_views_list","title":"Gespeicherte Ansichten auflisten",
            "description":"Die gespeicherten Ansichten einer Liste, die du siehst (deine und die für alle), mit Filter und aktueller Trefferzahl.",
            "inputSchema":{"type":"object","properties":{"newsletter":newsletter.clone(),"list":list.clone()}},
            "annotations":{"readOnlyHint":true,"destructiveHint":false,"idempotentHint":true,"openWorldHint":false}
        }),
        json!({
            "name":"saved_view_create","title":"Ansicht speichern",
            "description":"Speichert einen Filter einer Liste unter einem Namen.",
            "inputSchema":{"type":"object","properties":{"newsletter":newsletter.clone(),"list":list,"name":name.clone(),"filter":filter.clone(),"shared":shared.clone()},"required":["name","filter"]},
            "annotations":write(false)
        }),
        json!({
            "name":"saved_view_update","title":"Ansicht ändern",
            "description":"Benennt eine Ansicht um, ersetzt ihren Filter oder stellt „für alle“ um. Ändern darf, wer sie gespeichert hat oder den Newsletter verwaltet.",
            "inputSchema":{"type":"object","properties":{"newsletter":newsletter.clone(),"id":id.clone(),"name":name,"filter":filter,"shared":shared},"required":["id"]},
            "annotations":write(true)
        }),
        json!({
            "name":"saved_view_delete","title":"Ansicht löschen",
            "description":"Löscht eine gespeicherte Ansicht; die Einträge bleiben. Vorher die Person fragen.",
            "inputSchema":{"type":"object","properties":{"newsletter":newsletter,"id":id},"required":["id"]},
            "annotations":write(true)
        }),
    ]
}
