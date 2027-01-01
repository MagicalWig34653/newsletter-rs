//! Shared recipient selection for HTTP, MCP, CSV and bulk actions.
use super::overview::{EVER, SINCE};
use super::{UNZUSTELLBAR, fehler, store_fehler};
use crate::status_words::word;
use crate::{permissions::Scope, store::Store};
use axum::{http::StatusCode, response::Response};
use chrono::NaiveDate;
use serde::{Deserialize, Deserializer, de::Error};
use std::str::FromStr;

// URL parameters use comma-separated values, JSON clients send arrays.
fn list<'de, D: Deserializer<'de>, T: Deserialize<'de> + FromStr>(
    d: D,
) -> Result<Vec<T>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Input<T> {
        Csv(String),
        Values(Vec<T>),
    }
    let values = match Input::deserialize(d)? {
        Input::Values(values) => values,
        Input::Csv(csv) => csv
            .split(',')
            .map(|s| {
                s.parse()
                    .map_err(|_| D::Error::custom("invalid filter value"))
            })
            .collect::<Result<_, _>>()?,
    };
    if values.len() > 100 {
        return Err(D::Error::custom("too many filter values"));
    }
    Ok(values)
}

// The draft of the send column arrives as a number in the address and as text in a JSON body.
fn number<'de, D: Deserializer<'de>>(d: D) -> Result<Option<u64>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Input {
        Number(u64),
        Text(String),
    }
    match Option::<Input>::deserialize(d)? {
        None => Ok(None),
        Some(Input::Number(n)) => Ok(Some(n)),
        Some(Input::Text(t)) if t.is_empty() => Ok(None),
        Some(Input::Text(t)) => t.parse().map(Some).map_err(D::Error::custom),
    }
}

#[derive(Deserialize, Default, Clone)]
#[serde(default)]
pub(crate) struct ContactFilter {
    /// Number of a draft: only people it goes to (`campaign_part` `included`) or who are left out (`excluded`).
    #[serde(deserialize_with = "number")]
    campaign: Option<u64>,
    campaign_part: String,
    /// The condition for `campaign`, set by [`ContactFilter::with_campaign`].
    #[serde(skip)]
    campaign_sql: Option<String>,
    #[serde(alias = "suche")]
    search: String,
    status: String,
    #[serde(deserialize_with = "list")]
    statuses: Vec<String>,
    pub(crate) tag: Option<u64>,
    #[serde(deserialize_with = "list")]
    tags_all: Vec<u64>,
    #[serde(deserialize_with = "list")]
    tags_any: Vec<u64>,
    #[serde(deserialize_with = "list")]
    tags_none: Vec<u64>,
    #[serde(deserialize_with = "list")]
    groups: Vec<u64>,
    #[serde(deserialize_with = "list")]
    sources: Vec<String>,
    signed_up_from: Option<NaiveDate>,
    signed_up_to: Option<NaiveDate>,
    /// First day (UTC) of "new since", counted like the overview does.
    joined_from: Option<NaiveDate>,
    deliverable: Option<bool>,
    #[serde(alias = "seite")]
    pub(super) page: u32,
    pub(super) kunde: Option<u64>,
}

fn invalid() -> Response {
    fehler(
        StatusCode::BAD_REQUEST,
        "Bitte prüfen Sie die Filterwerte und den Zeitraum.",
    )
}

fn status_rule(value: &str) -> Result<(String, &'static str), Response> {
    Ok(match value {
        // Like the overview tile: also those whose last mail did not arrive.
        "on_list" => (
            "c.status = 'subscribed'".into(),
            "angemeldet, auch unzustellbar",
        ),
        "subscribed" | "angemeldet" => (
            format!("c.status = 'subscribed' AND NOT ({UNZUSTELLBAR})"),
            word("subscribed"),
        ),
        "pending" | "unbestaetigt" => (
            format!("c.status = 'pending' AND NOT ({UNZUSTELLBAR})"),
            word("pending"),
        ),
        "unsubscribed" | "abgemeldet" => ("c.status = 'unsubscribed'".into(), word("unsubscribed")),
        "cleaned" | "bereinigt" => ("c.status = 'cleaned'".into(), word("cleaned")),
        "undeliverable" | "unzustellbar" => (UNZUSTELLBAR.into(), word("undeliverable")),
        "none" | "ohne" => ("c.status = 'ohne'".into(), word("none")),
        _ => return Err(invalid()),
    })
}
fn source_rule(value: &str) -> Result<(&'static str, &'static str), Response> {
    Ok(match value {
        "form" => ("c.source = 'website'", "Anmeldeseite"),
        "staff" => (
            "c.source IN ('mitarbeiter','staff_unconfirmed')",
            "Verwaltung",
        ),
        "import" => ("c.source = 'mailchimp-import'", "Import"),
        _ => return Err(invalid()),
    })
}
fn numbers(ids: &[u64]) -> String {
    ids.iter().map(u64::to_string).collect::<Vec<_>>().join(",")
}

/// What a saved view may remember. Not the draft of the send column: that belongs to one draft, not to the list.
const VIEW_KEYS: [&str; 11] = [
    "search",
    "statuses",
    "tags_all",
    "tags_any",
    "tags_none",
    "groups",
    "sources",
    "signed_up_from",
    "signed_up_to",
    "joined_from",
    "deliverable",
];

impl ContactFilter {
    /// The filter of a saved view, from the fields of the administration or of the assistant. `None`: unknown field
    /// or unreadable value.
    pub(crate) fn from_view(input: &serde_json::Value) -> Option<Self> {
        let fields = input.as_object()?;
        if fields.keys().any(|k| !VIEW_KEYS.contains(&k.as_str())) {
            return None;
        }
        serde_json::from_value(input.clone()).ok()
    }

    /// The same filter in the one form that is stored: values sorted and once each, empty fields left out.
    pub(crate) fn to_view(&self) -> serde_json::Value {
        use serde_json::{Value, json};
        fn set<T: Ord + Clone + serde::Serialize>(values: &[T]) -> Value {
            let mut values = values.to_vec();
            values.sort();
            values.dedup();
            json!(values)
        }
        let fields = [
            ("search", json!(self.search.trim())),
            ("statuses", set(&self.statuses)),
            ("tags_all", set(&self.tags_all)),
            ("tags_any", set(&self.tags_any)),
            ("tags_none", set(&self.tags_none)),
            ("groups", set(&self.groups)),
            ("sources", set(&self.sources)),
            ("signed_up_from", json!(self.signed_up_from)),
            ("signed_up_to", json!(self.signed_up_to)),
            ("joined_from", json!(self.joined_from)),
            ("deliverable", json!(self.deliverable)),
        ];
        Value::Object(
            fields
                .into_iter()
                .filter(|(_, v)| {
                    !(v.is_null() || v == "" || v.as_array().is_some_and(Vec::is_empty))
                })
                .map(|(k, v)| (k.to_string(), v))
                .collect(),
        )
    }

    /// Leaves out tags that are deleted by now, as the page does when it opens such a view.
    pub(crate) fn keep_tags(&mut self, known: &[u64]) {
        for bucket in [&mut self.tags_all, &mut self.tags_any, &mut self.tags_none] {
            bucket.retain(|id| known.contains(id));
        }
    }

    pub(crate) fn with_tag(id: u64) -> Self {
        Self {
            tag: Some(id),
            ..Default::default()
        }
    }
    /// Looks up the draft named by `campaign`. It must be one the person may read (`versand_scope`); a draft that does
    /// not exist or is not theirs is "not found".
    pub(crate) async fn with_campaign(
        &self,
        store: &Store,
        versand_scope: &Scope,
    ) -> Result<Self, Response> {
        let mut filter = self.clone();
        let Some(id) = self.campaign else {
            return Ok(filter);
        };
        let excluded = match self.campaign_part.as_str() {
            "" | "included" => false,
            "excluded" => true,
            _ => return Err(invalid()),
        };
        let not_found = || fehler(StatusCode::NOT_FOUND, "Nicht gefunden.");
        if !crate::permissions::campaign_in_scope(store, id, versand_scope)
            .await
            .map_err(|e| super::failure("check draft", e))?
        {
            return Err(not_found());
        }
        let campaign = store.campaign(id).await.map_err(|_| not_found())?;
        filter.campaign_sql = Some(crate::versand::audience_filter(&campaign, excluded));
        Ok(filter)
    }

    pub(super) fn export_tag(&self) -> Option<u64> {
        match self.tags_all.as_slice() {
            [id] if self.tag.is_none() => Some(*id),
            _ => self.tag,
        }
    }

    fn statuses(&self) -> impl Iterator<Item = &str> {
        self.statuses
            .iter()
            .map(String::as_str)
            .chain((!matches!(self.status.as_str(), "" | "alle")).then_some(self.status.as_str()))
    }
    fn all(&self) -> impl Iterator<Item = u64> + '_ {
        self.tags_all.iter().copied().chain(self.tag)
    }

    pub(super) async fn sentence(&self, store: &Store) -> Result<String, Response> {
        let mut parts = Vec::new();
        if !self.search.trim().is_empty() {
            parts.push(format!("Adresse enthält „{}“", self.search.trim()));
        }
        if let Some(id) = self.campaign {
            parts.push(if self.campaign_part == "excluded" {
                format!("Nicht dabei bei Entwurf {id}")
            } else {
                format!("Bekommt Entwurf {id}")
            });
        }
        let statuses = self
            .statuses()
            .map(|s| status_rule(s).map(|r| r.1))
            .collect::<Result<Vec<_>, _>>()?;
        if !statuses.is_empty() {
            parts.push(format!("Status: {}", statuses.join(" oder ")));
        }
        let ids = self
            .all()
            .chain(self.tags_any.iter().copied())
            .chain(self.tags_none.iter().copied())
            .collect::<Vec<_>>();
        if !ids.is_empty() {
            let query = format!(
                "SELECT id,name FROM tags WHERE mandant_id = ? AND id IN ({})",
                numbers(&ids)
            );
            let names = sqlx::query_as::<_, (u64, String)>(sqlx::AssertSqlSafe(query))
                .bind(store.mandant())
                .fetch_all(store.pool())
                .await
                .map_err(|e| super::failure("load filter tags", e))?;
            let name = |id: u64| {
                names
                    .iter()
                    .find(|r| r.0 == id)
                    .map_or("gelöschter Tag", |r| r.1.as_str())
            };
            let mut required = self.all().map(name).collect::<Vec<_>>().join(" und ");
            if !self.tags_any.is_empty() {
                let any = self
                    .tags_any
                    .iter()
                    .copied()
                    .map(name)
                    .collect::<Vec<_>>()
                    .join(" oder ");
                if required.is_empty() {
                    required = any;
                } else if self.tags_any.len() > 1 {
                    required.push_str(&format!(" und ({any})"));
                } else {
                    required.push_str(&format!(" und {any}"));
                }
            }
            if !self.tags_none.is_empty() {
                if !required.is_empty() {
                    required.push_str(", ");
                }
                required.push_str("ohne ");
                required.push_str(
                    &self
                        .tags_none
                        .iter()
                        .copied()
                        .map(name)
                        .collect::<Vec<_>>()
                        .join(" und "),
                );
            }
            parts.push(format!("Tags: {required}"));
        }
        if !self.groups.is_empty() {
            let names = sqlx::query_as::<_, (u64, String)>(
                "SELECT id,name FROM contact_groups WHERE mandant_id = ?",
            )
            .bind(store.mandant())
            .fetch_all(store.pool())
            .await
            .map_err(|e| store_fehler("load filter groups", e.into()))?;
            parts.push(format!(
                "Adressgruppe: {}",
                self.groups
                    .iter()
                    .map(|id| names
                        .iter()
                        .find(|r| r.0 == *id)
                        .map_or("gelöschte Adressgruppe", |r| r.1.as_str()))
                    .collect::<Vec<_>>()
                    .join(" oder ")
            ));
        }
        if !self.sources.is_empty() {
            parts.push(format!(
                "Herkunft: {}",
                self.sources
                    .iter()
                    .map(|s| source_rule(s).map(|r| r.1))
                    .collect::<Result<Vec<_>, _>>()?
                    .join(" oder ")
            ));
        }
        for (prefix, date) in [("ab", self.signed_up_from), ("bis", self.signed_up_to)] {
            if let Some(date) = date {
                parts.push(format!("eingetragen {prefix} {}", date.format("%d.%m.%Y")));
            }
        }
        if let Some(date) = self.joined_from {
            parts.push(format!("dazugekommen ab {}", date.format("%d.%m.%Y")));
        }
        if let Some(yes) = self.deliverable {
            parts.push(
                if yes {
                    "Zustellbarkeit: zustellbar"
                } else {
                    "Zustellbarkeit: unzustellbar"
                }
                .into(),
            );
        }
        Ok(parts.join(" · "))
    }
}

pub(crate) fn filter_sql(
    f: &ContactFilter,
    customer: u64,
    scope: &Scope,
) -> Result<(String, Option<String>), Response> {
    if *scope != Scope::All && (!f.groups.is_empty() || !f.sources.is_empty()) {
        return Err(fehler(
            StatusCode::FORBIDDEN,
            "Für Adressgruppe und Herkunft brauchen Sie Leserechte für alle Newsletter.",
        ));
    }
    let mut clauses = vec![
        format!("c.mandant_id = {customer}"),
        scope.contacts_sql("c"),
    ];
    if f.campaign.is_some() {
        // Looked up and checked by `with_campaign`; without it the filter is not usable.
        clauses.push(f.campaign_sql.clone().ok_or_else(invalid)?);
    }
    let statuses = f
        .statuses()
        .map(|s| status_rule(s).map(|r| r.0))
        .collect::<Result<Vec<_>, _>>()?;
    if !statuses.is_empty() {
        clauses.push(format!("({})", statuses.join(" OR ")));
    }
    if !f.sources.is_empty() {
        let sources = f
            .sources
            .iter()
            .map(|s| source_rule(s).map(|r| r.0))
            .collect::<Result<Vec<_>, _>>()?;
        clauses.push(format!("({})", sources.join(" OR ")));
    }
    if let Some(yes) = f.deliverable {
        clauses.push(format!("{}({UNZUSTELLBAR})", if yes { "NOT " } else { "" }));
    }
    if let Some(day) = f.joined_from {
        clauses.push(format!(
            "{EVER} AND {SINCE} >= '{} 00:00:00'",
            day.format("%Y-%m-%d")
        ));
    }
    if matches!((f.signed_up_from,f.signed_up_to),(Some(a),Some(b)) if a>b) {
        return Err(invalid());
    }
    for (op, date) in [(">=", f.signed_up_from), ("<", f.signed_up_to)] {
        if let Some(mut day) = date {
            if op == "<" {
                day = day.succ_opt().ok_or_else(invalid)?;
            }
            let midnight = crate::german_time::midnight_utc(day).ok_or_else(invalid)?;
            clauses.push(format!(
                "c.signup_at {op} '{}'",
                midnight.format("%Y-%m-%d %H:%M:%S")
            ));
        }
    }
    let has = |ids: &[u64]| {
        format!(
            "EXISTS (SELECT 1 FROM contact_tags ct JOIN tags t ON t.id=ct.tag_id WHERE ct.contact_id=c.id AND t.mandant_id={customer} AND t.id IN ({}))",
            numbers(ids)
        )
    };
    for id in f.all() {
        clauses.push(has(&[id]));
    }
    if !f.tags_any.is_empty() {
        clauses.push(has(&f.tags_any));
    }
    if !f.tags_none.is_empty() {
        clauses.push(format!("NOT {}", has(&f.tags_none)));
    }
    if !f.groups.is_empty() {
        clauses.push(format!("EXISTS (SELECT 1 FROM contact_group_members m JOIN contact_groups g ON g.id=m.group_id WHERE m.contact_id=c.id AND g.mandant_id={customer} AND g.id IN ({}))",numbers(&f.groups)));
    }
    let search = f.search.trim().to_ascii_lowercase();
    let pattern = (!search.is_empty()).then(|| {
        clauses.push("c.email_norm LIKE ? ESCAPE '!'".into());
        let escaped = search
            .replace('!', "!!")
            .replace('%', "!%")
            .replace('_', "!_");
        format!("%{escaped}%")
    });
    Ok((clauses.join(" AND "), pattern))
}
