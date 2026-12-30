//! The filters of the lists (`crate::list_filter`) as tool arguments: tags and roles go by name there.

use crate::list_filter::{self as lists, Data, Filter, List, WRONG};
use crate::permissions::Scope;
use crate::store::Store;
use serde_json::{Map, Value, json};

pub(super) async fn load(store: &Store, list: List, scope: &Scope) -> Result<Data, String> {
    lists::load(store, list, scope, chrono::Utc::now())
        .await
        .map_err(|e| {
            tracing::error!("list filter: {e}");
            "Das hat nicht geklappt. Bitte noch einmal versuchen.".to_string()
        })
}

/// `fields`: argument of the tool and key of the filter.
pub(super) fn filter(
    list: List,
    data: &Data,
    a: &Value,
    fields: &[(&str, &str)],
) -> Result<Filter, String> {
    let mut object = Map::new();
    for (argument, key) in fields {
        let value = &a[*argument];
        if value.is_null() {
            continue;
        }
        let value = match *key {
            "tags" | "roles" => ids_of(data, key, value)?,
            _ => value.clone(),
        };
        object.insert((*key).to_string(), value);
    }
    Filter::from_json(list, &Value::Object(object)).ok_or_else(|| WRONG.to_string())
}

fn ids_of(data: &Data, key: &str, names: &Value) -> Result<Value, String> {
    let names = names.as_array().ok_or_else(|| WRONG.to_string())?;
    let ids: Result<Vec<&str>, String> = names
        .iter()
        .map(|name| {
            let wanted = name.as_str().unwrap_or_default().trim().to_lowercase();
            data.choices
                .get(key)
                .and_then(|choices| choices.iter().find(|c| c.name.to_lowercase() == wanted))
                .map(|c| c.id.as_str())
                .ok_or_else(|| match key {
                    "tags" => format!("Den Tag {name} gibt es nicht (siehe tags)."),
                    _ => format!("Die Rolle {name} gibt es nicht (siehe roles)."),
                })
        })
        .collect();
    Ok(json!(ids?))
}
