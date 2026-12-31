//! One filter rule for the lists "Versände", "Personen", "Tags" and "Formulare". The administration, the assistant
//! and the saved views all filter through here, and the sentence that describes a filter is written only here.

use crate::{
    german_time::german_time,
    permissions::Scope,
    store::{Store, StoreError},
};
use chrono::{DateTime, NaiveDate, Utc};
use serde::Serialize;
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum List {
    Sends,
    People,
    Tags,
    Forms,
}

impl List {
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "sends" => Some(List::Sends),
            "people" => Some(List::People),
            "tags" => Some(List::Tags),
            "forms" => Some(List::Forms),
            _ => None,
        }
    }

    /// The right that shows the list in the administration.
    pub fn right(self) -> &'static str {
        match self {
            List::Sends => "versand.lesen",
            List::People => "benutzer.verwalten",
            List::Tags | List::Forms => "kontakte.lesen",
        }
    }

    /// Kinds of filter with a choice of values, in the order the sentence names them.
    fn kinds(self) -> &'static [(&'static str, &'static str)] {
        match self {
            List::Sends => &[("states", "Zustand"), ("tags", "Tag")],
            List::People => &[("states", "Zustand"), ("roles", "Rolle")],
            List::Tags => &[],
            List::Forms => &[("confirmation", "Bestätigungs-Mail")],
        }
    }

    fn has_period(self) -> bool {
        self == List::Sends
    }

    fn search_name(self) -> &'static str {
        match self {
            List::Sends => "Betreff",
            List::People => "Name oder E-Mail-Adresse",
            List::Tags | List::Forms => "Name",
        }
    }
}

/// What a filter can see of one entry.
pub struct Row {
    pub id: u64,
    pub texts: Vec<String>,
    pub values: Vec<(&'static str, String)>,
    pub day: Option<NaiveDate>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Choice {
    pub id: String,
    pub name: String,
}

pub struct Data {
    pub rows: Vec<Row>,
    pub choices: BTreeMap<&'static str, Vec<Choice>>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Filter {
    pub search: String,
    pub picks: BTreeMap<&'static str, BTreeSet<String>>,
    pub from: Option<NaiveDate>,
    pub to: Option<NaiveDate>,
}

pub const WRONG: &str = "Bitte prüfen Sie die Filterwerte und den Zeitraum.";

/// A step out of an empty result: without this restriction there would be `count` entries.
#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct Way {
    pub kind: &'static str,
    pub name: &'static str,
    pub count: usize,
}

impl Filter {
    /// From the address of a page (`states=done,paused`). An unknown key or value is refused.
    pub fn from_pairs<'a>(
        list: List,
        pairs: impl IntoIterator<Item = (&'a str, &'a str)>,
    ) -> Option<Self> {
        let mut object = Map::new();
        for (key, value) in pairs {
            object.insert(key.to_string(), Value::String(value.to_string()));
        }
        Self::from_json(list, &Value::Object(object))
    }

    /// From a saved view or a tool call: lists as arrays or comma separated text.
    pub fn from_json(list: List, input: &Value) -> Option<Self> {
        let mut filter = Filter::default();
        for (key, value) in input.as_object()? {
            if value.is_null() {
                continue;
            }
            if key == "search" {
                filter.search = value.as_str()?.trim().to_string();
            } else if list.has_period() && (key == "from" || key == "to") {
                let text = value.as_str()?.trim();
                let day = if text.is_empty() {
                    None
                } else {
                    Some(NaiveDate::parse_from_str(text, "%Y-%m-%d").ok()?)
                };
                *(if key == "from" {
                    &mut filter.from
                } else {
                    &mut filter.to
                }) = day;
            } else {
                let (kind, _) = list.kinds().iter().find(|(k, _)| k == key)?;
                let values: BTreeSet<String> = match value {
                    Value::Array(items) => items.iter().map(word).collect::<Option<_>>()?,
                    Value::String(text) => text
                        .split(',')
                        .map(str::trim)
                        .filter(|v| !v.is_empty())
                        .map(str::to_string)
                        .collect(),
                    _ => return None,
                };
                if !values.iter().all(|v| allowed(kind, v)) {
                    return None;
                }
                if !values.is_empty() {
                    filter.picks.insert(kind, values);
                }
            }
        }
        if filter.from.zip(filter.to).is_some_and(|(a, b)| a > b) || filter.search.len() > 200 {
            return None;
        }
        Some(filter)
    }

    /// The stored form of a saved view; the same filter always gives the same text.
    pub fn to_json(&self) -> Value {
        let mut object = Map::new();
        if !self.search.is_empty() {
            object.insert("search".into(), json!(self.search));
        }
        for (key, values) in &self.picks {
            object.insert((*key).into(), json!(values));
        }
        if let Some(day) = self.from {
            object.insert("from".into(), json!(day.to_string()));
        }
        if let Some(day) = self.to {
            object.insert("to".into(), json!(day.to_string()));
        }
        Value::Object(object)
    }

    pub fn is_empty(&self) -> bool {
        *self == Filter::default()
    }

    /// Takes tags and roles that no longer exist out of the filter; `true` if there were any.
    pub fn drop_gone(&mut self, data: &Data) -> bool {
        let mut dropped = false;
        self.picks.retain(|kind, values| {
            if let Some(choices) = data.choices.get(kind) {
                let before = values.len();
                values.retain(|v| choices.iter().any(|c| &c.id == v));
                dropped |= values.len() != before;
            }
            !values.is_empty()
        });
        dropped
    }

    pub fn matches(&self, row: &Row) -> bool {
        let needle = self.search.to_lowercase();
        let found =
            needle.is_empty() || row.texts.iter().any(|t| t.to_lowercase().contains(&needle));
        found
            && self.picks.iter().all(|(kind, wanted)| {
                row.values
                    .iter()
                    .any(|(k, v)| k == kind && wanted.contains(v))
            })
            && self
                .from
                .is_none_or(|from| row.day.is_some_and(|d| d >= from))
            && self.to.is_none_or(|to| row.day.is_some_and(|d| d <= to))
    }

    pub fn ids(&self, data: &Data) -> Vec<u64> {
        data.rows
            .iter()
            .filter(|r| self.matches(r))
            .map(|r| r.id)
            .collect()
    }

    /// The filter in words; empty without a filter.
    pub fn sentence(&self, list: List, data: &Data) -> String {
        let day = |d: NaiveDate| d.format("%d.%m.%Y").to_string();
        let mut parts = Vec::new();
        match (self.from, self.to) {
            (Some(a), Some(b)) => parts.push(format!("{} bis {}", day(a), day(b))),
            (Some(a), None) => parts.push(format!("Ab {}", day(a))),
            (None, Some(b)) => parts.push(format!("Bis {}", day(b))),
            (None, None) => {}
        }
        for (kind, noun) in list.kinds() {
            let Some(values) = self.picks.get(kind) else {
                continue;
            };
            let names: Vec<String> = data.choices.get(kind).map_or_else(Vec::new, |choices| {
                choices
                    .iter()
                    .filter(|c| values.contains(&c.id))
                    .map(|c| c.name.clone())
                    .collect()
            });
            if *kind == "confirmation" {
                parts.push(names.join(" oder "));
            } else {
                let quoted: Vec<String> = names.iter().map(|n| format!("„{n}“")).collect();
                parts.push(format!("{noun} {}", quoted.join(" oder ")));
            }
        }
        if !self.search.is_empty() {
            parts.push(format!("{} enthält „{}“", list.search_name(), self.search));
        }
        parts.join(", ")
    }

    /// For an empty result: which single restriction, taken away, brings entries back.
    pub fn ways_out(&self, list: List, data: &Data) -> Vec<Way> {
        if self.is_empty() || data.rows.iter().any(|r| self.matches(r)) {
            return Vec::new();
        }
        let mut candidates: Vec<(&'static str, &'static str, Filter)> = Vec::new();
        for (kind, noun) in list.kinds() {
            if self.picks.contains_key(kind) {
                let mut without = self.clone();
                without.picks.remove(kind);
                candidates.push((kind, noun, without));
            }
        }
        if self.from.is_some() || self.to.is_some() {
            let mut without = self.clone();
            (without.from, without.to) = (None, None);
            candidates.push(("period", "Zeitraum", without));
        }
        if !self.search.is_empty() {
            let mut without = self.clone();
            without.search.clear();
            candidates.push(("search", "Suche", without));
        }
        let mut ways: Vec<Way> = candidates
            .into_iter()
            .map(|(kind, name, without)| Way {
                kind,
                name,
                count: without.ids(data).len(),
            })
            .filter(|w| w.count > 0)
            .collect();
        ways.sort_by_key(|w| std::cmp::Reverse(w.count));
        ways
    }
}

fn word(value: &Value) -> Option<String> {
    match value {
        Value::String(t) => Some(t.trim().to_string()),
        Value::Number(n) => n.as_u64().map(|n| n.to_string()),
        _ => None,
    }
}

fn allowed(kind: &str, value: &str) -> bool {
    match kind {
        "tags" | "roles" => value.parse::<u64>().is_ok(),
        "confirmation" => matches!(value, "yes" | "no"),
        // The states of sends and people; the list decides which of them exist.
        "states" => matches!(
            value,
            "scheduled"
                | "running"
                | "paused"
                | "done"
                | "active"
                | "not_set_up"
                | "blocked"
                | "removed"
        ),
        _ => false,
    }
}

fn choices(pairs: &[(&str, &str)]) -> Vec<Choice> {
    pairs
        .iter()
        .map(|(id, name)| Choice {
            id: (*id).into(),
            name: (*name).into(),
        })
        .collect()
}

/// The entries of a list as the person may see them. `scope` is the reach of the list's right.
pub async fn load(
    store: &Store,
    list: List,
    scope: &Scope,
    now: DateTime<Utc>,
) -> Result<Data, StoreError> {
    let mut data = Data {
        rows: Vec::new(),
        choices: BTreeMap::new(),
    };
    match list {
        List::Sends => {
            data.choices.insert(
                "states",
                choices(&[
                    ("scheduled", "Geplant"),
                    ("running", "Läuft"),
                    ("paused", "Angehalten"),
                    ("done", "Fertig"),
                ]),
            );
            let tags = store.tags(scope).await?;
            data.choices.insert(
                "tags",
                tags.into_iter()
                    .map(|t| Choice {
                        id: t.id.to_string(),
                        name: t.name,
                    })
                    .collect(),
            );
            // The same 200 as the page shows.
            for c in store.list_campaigns(200, scope).await? {
                if c.status == "draft" {
                    continue;
                }
                let state = match c.status.as_str() {
                    "paused" => "paused",
                    "done" => "done",
                    _ if c.planned(now).is_some() => "scheduled",
                    _ => "running",
                };
                let mut values = vec![("states", state.to_string())];
                values.extend(
                    c.tags
                        .iter()
                        .filter(|t| t.bucket != "none")
                        .map(|t| ("tags", t.id.to_string())),
                );
                // A send to one tag has no rows of its own.
                if let Some(tag) = c.tag_id.filter(|t| *t > 0 && c.tags.is_empty()) {
                    values.push(("tags", tag.to_string()));
                }
                // The day the list shows, in German time.
                let day = c
                    .finished_at
                    .or(c.approved_at)
                    .map(|t| german_time(t.and_utc()).date_naive());
                data.rows.push(Row {
                    id: c.id,
                    texts: vec![c.subject],
                    values,
                    day,
                });
            }
        }
        List::People => {
            data.choices.insert(
                "states",
                choices(&[
                    ("active", "Aktiv"),
                    ("not_set_up", "Noch nicht eingerichtet"),
                    ("blocked", "Gesperrt"),
                    ("removed", "Entfernt"),
                ]),
            );
            let roles = crate::benutzer::roles(store).await?;
            for person in crate::benutzer::liste(store).await? {
                let state = if person.removed {
                    "removed"
                } else if person.gesperrt {
                    "blocked"
                } else if !person.eingerichtet {
                    "not_set_up"
                } else {
                    "active"
                };
                let mut values = vec![("states", state.to_string())];
                for role in &roles {
                    let through_group = format!("{} (", role.name);
                    if person.roles.contains(&role.name)
                        || person
                            .group_roles
                            .iter()
                            .any(|g| g.starts_with(&through_group))
                    {
                        values.push(("roles", role.id.to_string()));
                    }
                }
                data.rows.push(Row {
                    id: person.id,
                    texts: vec![person.name, person.email],
                    values,
                    day: None,
                });
            }
            data.choices.insert(
                "roles",
                roles
                    .into_iter()
                    .map(|r| Choice {
                        id: r.id.to_string(),
                        name: r.name,
                    })
                    .collect(),
            );
        }
        List::Tags => {
            for tag in store.tags(scope).await? {
                data.rows.push(Row {
                    id: tag.id,
                    texts: vec![tag.name],
                    values: Vec::new(),
                    day: None,
                });
            }
        }
        List::Forms => {
            data.choices.insert(
                "confirmation",
                choices(&[
                    ("yes", "Mit Bestätigungs-Mail"),
                    ("no", "Ohne Bestätigungs-Mail"),
                ]),
            );
            for way in store.ways().await? {
                let mail = if way.confirmation_mail { "yes" } else { "no" };
                data.rows.push(Row {
                    id: way.id,
                    texts: vec![way.name],
                    values: vec![("confirmation", mail.to_string())],
                    day: None,
                });
            }
        }
    }
    Ok(data)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn data() -> Data {
        let row = |id, subject: &str, state: &str, tag: Option<&str>, day: &str| Row {
            id,
            texts: vec![subject.to_string()],
            values: std::iter::once(("states", state.to_string()))
                .chain(tag.map(|t| ("tags", t.to_string())))
                .collect(),
            day: day.parse().ok(),
        };
        Data {
            rows: vec![
                row(1, "Herbstbrief", "done", None, "2026-10-05"),
                row(2, "Chorprobe", "done", Some("7"), "2026-11-20"),
                row(3, "Winterbrief", "paused", None, "2026-11-25"),
            ],
            choices: BTreeMap::from([
                (
                    "states",
                    choices(&[
                        ("done", "Fertig"),
                        ("running", "Läuft"),
                        ("paused", "Angehalten"),
                    ]),
                ),
                ("tags", choices(&[("7", "Chor")])),
            ]),
        }
    }

    fn filter(value: Value) -> Filter {
        Filter::from_json(List::Sends, &value).unwrap()
    }

    #[test]
    fn kinds_narrow_each_other_and_values_of_one_kind_widen() {
        let data = data();
        assert_eq!(filter(json!({})).ids(&data), [1, 2, 3]);
        assert_eq!(
            filter(json!({"states": "done,paused"})).ids(&data),
            [1, 2, 3]
        );
        assert_eq!(
            filter(json!({"states": ["done"], "from": "2026-11-20", "to": "2026-11-20"}))
                .ids(&data),
            [2]
        );
        assert_eq!(
            filter(json!({"tags": [7], "search": "PROBE"})).ids(&data),
            [2]
        );
    }

    #[test]
    fn the_sentence_names_every_restriction() {
        let data = data();
        assert_eq!(filter(json!({})).sentence(List::Sends, &data), "");
        assert_eq!(
            filter(json!({"from": "2026-11-01", "to": "2026-11-30", "states": ["done", "paused"], "tags": [7], "search": "a"}))
                .sentence(List::Sends, &data),
            "01.11.2026 bis 30.11.2026, Zustand „Fertig“ oder „Angehalten“, Tag „Chor“, Betreff enthält „a“"
        );
    }

    #[test]
    fn an_empty_result_offers_only_steps_that_bring_entries_back() {
        let data = data();
        let ways =
            filter(json!({"states": "running", "search": "brief"})).ways_out(List::Sends, &data);
        assert_eq!(
            ways,
            [Way {
                kind: "states",
                name: "Zustand",
                count: 2
            }]
        );
        assert!(
            filter(json!({"states": "done"}))
                .ways_out(List::Sends, &data)
                .is_empty()
        );
    }

    #[test]
    fn wrong_values_and_foreign_keys_are_refused_and_the_stored_form_is_stable() {
        for wrong in [
            json!({"states": "gone"}),
            json!({"roles": [1]}),
            json!({"from": "gestern"}),
            json!({"from": "2026-12-02", "to": "2026-12-01"}),
            json!({"tags": ["Chor"]}),
        ] {
            assert_eq!(Filter::from_json(List::Sends, &wrong), None, "{wrong}");
        }
        assert_eq!(
            Filter::from_json(List::Tags, &json!({"states": "done"})),
            None
        );
        assert_eq!(
            filter(json!({"states": "paused,done", "search": " a "})).to_json(),
            json!({"search": "a", "states": ["done", "paused"]})
        );
        let mut gone = filter(json!({"tags": [7, 8]}));
        assert!(gone.drop_gone(&data()));
        assert_eq!(gone.to_json(), json!({"tags": ["7"]}));
    }
}
