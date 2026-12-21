//! Shared recipient selection for HTTP, MCP, CSV and bulk actions.
use super::{UNZUSTELLBAR, fehler, store_fehler};
use crate::{rechte::Umfang, store::Store};
use axum::{http::StatusCode, response::Response};
use chrono::{NaiveDate, TimeZone};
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

#[derive(Deserialize, Default)]
#[serde(default)]
pub(crate) struct ContactFilter {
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
        "subscribed" | "angemeldet" => (
            format!("c.status = 'subscribed' AND NOT ({UNZUSTELLBAR})"),
            "angemeldet",
        ),
        "pending" | "unbestaetigt" => ("c.status = 'pending'".into(), "unbestätigt"),
        "unsubscribed" | "abgemeldet" => ("c.status = 'unsubscribed'".into(), "abgemeldet"),
        "cleaned" | "bereinigt" => ("c.status = 'cleaned'".into(), "dauerhaft ausgeschlossen"),
        "undeliverable" | "unzustellbar" => (UNZUSTELLBAR.into(), "unzustellbar"),
        "none" | "ohne" => ("c.status = 'ohne'".into(), "kein Newsletter"),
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

impl ContactFilter {
    pub(crate) fn with_tag(id: u64) -> Self {
        Self {
            tag: Some(id),
            ..Default::default()
        }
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
                "Gruppe: {}",
                self.groups
                    .iter()
                    .map(|id| names
                        .iter()
                        .find(|r| r.0 == *id)
                        .map_or("gelöschte Gruppe", |r| r.1.as_str()))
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
    scope: &Umfang,
) -> Result<(String, Option<String>), Response> {
    if *scope != Umfang::Alle && (!f.groups.is_empty() || !f.sources.is_empty()) {
        return Err(fehler(
            StatusCode::FORBIDDEN,
            "Für Gruppe und Herkunft brauchen Sie Leserechte für alle Newsletter.",
        ));
    }
    let mut clauses = vec![format!("c.mandant_id = {customer}"), scope.kontakte("c")];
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
    if matches!((f.signed_up_from,f.signed_up_to),(Some(a),Some(b)) if a>b) {
        return Err(invalid());
    }
    for (op, date) in [(">=", f.signed_up_from), ("<", f.signed_up_to)] {
        if let Some(mut day) = date {
            if op == "<" {
                day = day.succ_opt().ok_or_else(invalid)?;
            }
            let midnight = chrono_tz::Europe::Berlin
                .from_local_datetime(&day.and_time(chrono::NaiveTime::MIN))
                .single()
                .ok_or_else(invalid)?
                .naive_utc();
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
