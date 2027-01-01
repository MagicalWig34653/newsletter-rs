//! Saved views: a filter of a list under a name, for one person or for everyone of the newsletter. The administration
//! and the assistant both come through here, so who sees and who may change a view is decided in one place.

use crate::{
    list_filter::{Data, Filter, List, WRONG},
    permissions::Scope,
    store::Store,
    verwaltung::{ContactFilter, filter_sql},
};
use chrono::{DateTime, Utc};
use serde::Serialize;
use serde_json::Value;
use sqlx::Row;

/// The recipient list; the other lists with views are those of `crate::list_filter`.
pub(crate) const RECIPIENTS: &str = "recipients";
const NAME_MAX_CHARS: usize = 80;
/// Per person: every view is counted each time the menu opens.
const OWN_VIEWS_MAX: i64 = 50;

/// Who acts, for one newsletter.
pub(crate) struct Actor {
    /// `None`: the local assistant of the tests, which has no person.
    pub user: Option<u64>,
    /// Whose recipients the person may see; counts and the filters on offer follow it.
    pub scope: Scope,
    /// Manages the newsletter: may also change shared views of others.
    pub manages: bool,
}

#[derive(Debug)]
pub(crate) enum Error {
    Invalid(&'static str),
    Forbidden(&'static str),
    NotFound,
    Taken,
    Db(sqlx::Error),
}

impl From<sqlx::Error> for Error {
    fn from(e: sqlx::Error) -> Self {
        Error::Db(e)
    }
}

impl Error {
    /// What the person reads.
    pub(crate) fn text(&self) -> &'static str {
        match self {
            Error::Invalid(t) | Error::Forbidden(t) => t,
            Error::NotFound => "Diese Ansicht gibt es nicht.",
            Error::Taken => "Eine Ansicht mit diesem Namen gibt es schon.",
            Error::Db(_) => "Das hat nicht geklappt. Bitte noch einmal versuchen.",
        }
    }
}

#[derive(Serialize)]
pub(crate) struct View {
    pub id: u64,
    pub name: String,
    pub shared: bool,
    /// Saved by the person who reads the list.
    pub mine: bool,
    pub can_change: bool,
    pub filter: Value,
    /// Recipients the view shows right now.
    pub count: i64,
}

#[derive(Serialize)]
pub(crate) struct Views {
    pub views: Vec<View>,
    /// Recipients without any filter.
    pub total: i64,
}

/// `None`: the recipient list.
fn check_list(list: &str) -> Result<Option<List>, Error> {
    if list == RECIPIENTS {
        Ok(None)
    } else {
        List::parse(list)
            .map(Some)
            .ok_or(Error::Invalid("Für diese Liste gibt es keine Ansichten."))
    }
}

/// The right that shows the list, and with it its views.
pub(crate) fn right_of(list: &str) -> &'static str {
    List::parse(list).map_or("kontakte.lesen", List::right)
}

/// The list of a view, only to choose the right a change needs; `changeable` checks who sees it.
pub(crate) async fn list_of(store: &Store, id: u64) -> Result<String, sqlx::Error> {
    let list = sqlx::query_scalar("SELECT `list` FROM saved_views WHERE id = ?")
        .bind(id)
        .fetch_optional(store.pool())
        .await?;
    Ok(list.unwrap_or_else(|| RECIPIENTS.to_string()))
}

async fn load(store: &Store, actor: &Actor, list: List, now: DateTime<Utc>) -> Result<Data, Error> {
    crate::list_filter::load(store, list, &actor.scope, now)
        .await
        .map_err(|e| Error::Db(sqlx::Error::Protocol(e.to_string())))
}

fn check_name(name: &str) -> Result<&str, Error> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > NAME_MAX_CHARS {
        return Err(Error::Invalid(
            "Bitte einen Namen mit höchstens 80 Zeichen angeben.",
        ));
    }
    Ok(name)
}

const EMPTY: &str = "Bitte zuerst einen Filter setzen oder etwas suchen.";

/// The stored form of a filter the person may use.
fn check_filter(store: &Store, actor: &Actor, list: &str, input: &Value) -> Result<String, Error> {
    if let Some(list) = check_list(list)? {
        let filter = Filter::from_json(list, input).ok_or(Error::Invalid(WRONG))?;
        if filter.is_empty() {
            return Err(Error::Invalid(EMPTY));
        }
        return Ok(filter.to_json().to_string());
    }
    let filter = ContactFilter::from_view(input).ok_or(Error::Invalid(
        "Diese Auswahl lässt sich nicht als Ansicht speichern.",
    ))?;
    let view = filter.to_view();
    if view.as_object().is_none_or(serde_json::Map::is_empty) {
        return Err(Error::Invalid(EMPTY));
    }
    filter_sql(&filter, store.mandant(), &actor.scope).map_err(|response| {
        if response.status() == axum::http::StatusCode::FORBIDDEN {
            Error::Forbidden(
                "Für Adressgruppe und Herkunft brauchen Sie Leserechte für alle Newsletter.",
            )
        } else {
            Error::Invalid(WRONG)
        }
    })?;
    let text = view.to_string();
    if text.len() > 20_000 {
        return Err(Error::Invalid(WRONG));
    }
    Ok(text)
}

/// `None`: the person may not use this filter.
async fn count(store: &Store, actor: &Actor, filter: &ContactFilter) -> Result<Option<i64>, Error> {
    let Ok((condition, pattern)) = filter_sql(filter, store.mandant(), &actor.scope) else {
        return Ok(None);
    };
    // nl-frei: filter_sql applies `Scope::contacts_sql` to the count.
    let query = format!("SELECT COUNT(*) FROM contacts c WHERE {condition}");
    let mut query = sqlx::query_scalar::<_, i64>(sqlx::AssertSqlSafe(query));
    if let Some(pattern) = pattern {
        query = query.bind(pattern);
    }
    Ok(Some(query.fetch_one(store.pool()).await?))
}

pub(crate) async fn list(
    store: &Store,
    actor: &Actor,
    list: &str,
    now: DateTime<Utc>,
) -> Result<Views, Error> {
    let kind = check_list(list)?;
    let rows = sqlx::query(
        "SELECT id, name, `filter`, owner_id, shared FROM saved_views \
         WHERE customer_id = ? AND `list` = ? AND (shared OR owner_id <=> ?) ORDER BY name, id",
    )
    .bind(store.mandant())
    .bind(list)
    .bind(actor.user)
    .fetch_all(store.pool())
    .await?;
    let data = match kind {
        Some(kind) => Some((kind, load(store, actor, kind, now).await?)),
        None => None,
    };
    let tags: Vec<u64> = sqlx::query_scalar("SELECT id FROM tags WHERE mandant_id = ?")
        .bind(store.mandant())
        .fetch_all(store.pool())
        .await?;
    let mut views = Vec::new();
    for row in rows {
        let Ok(filter) = serde_json::from_str::<Value>(row.get("filter")) else {
            continue;
        };
        let count = match &data {
            Some((kind, data)) => {
                let Some(mut counted) = Filter::from_json(*kind, &filter) else {
                    continue;
                };
                counted.drop_gone(data);
                counted.ids(data).len() as i64
            }
            None => {
                let Some(mut counted) = ContactFilter::from_view(&filter) else {
                    continue;
                };
                counted.keep_tags(&tags);
                let Some(count) = count(store, actor, &counted).await? else {
                    continue;
                };
                count
            }
        };
        let mine = row.get::<Option<u64>, _>("owner_id") == actor.user;
        views.push(View {
            id: row.get("id"),
            name: row.get("name"),
            shared: row.get("shared"),
            mine,
            can_change: mine || actor.manages,
            filter,
            count,
        });
    }
    let total = match &data {
        Some((_, data)) => data.rows.len() as i64,
        None => count(store, actor, &ContactFilter::default())
            .await?
            .unwrap_or_default(),
    };
    Ok(Views { views, total })
}

/// A name is taken once among the views a person sees, so that the menu never shows it twice.
async fn name_free(
    store: &Store,
    actor: &Actor,
    list: &str,
    name: &str,
    except: u64,
) -> Result<(), Error> {
    let taken: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM saved_views \
         WHERE customer_id = ? AND `list` = ? AND name = ? AND id <> ? AND (shared OR owner_id <=> ?)",
    )
    .bind(store.mandant())
    .bind(list)
    .bind(name)
    .bind(except)
    .bind(actor.user)
    .fetch_one(store.pool())
    .await?;
    if taken == 0 {
        Ok(())
    } else {
        Err(Error::Taken)
    }
}

pub(crate) async fn create(
    store: &Store,
    actor: &Actor,
    list: &str,
    name: &str,
    filter: &Value,
    shared: bool,
    now: DateTime<Utc>,
) -> Result<u64, Error> {
    check_list(list)?;
    let name = check_name(name)?;
    let filter = check_filter(store, actor, list, filter)?;
    name_free(store, actor, list, name, 0).await?;
    let own: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM saved_views WHERE customer_id = ? AND owner_id <=> ?",
    )
    .bind(store.mandant())
    .bind(actor.user)
    .fetch_one(store.pool())
    .await?;
    if own >= OWN_VIEWS_MAX {
        return Err(Error::Invalid(
            "Mehr als 50 Ansichten gehen nicht. Bitte löschen Sie zuerst eine.",
        ));
    }
    let id = sqlx::query(
        "INSERT INTO saved_views (customer_id, `list`, name, `filter`, owner_id, shared, created_at, updated_at) \
         VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(store.mandant())
    .bind(list)
    .bind(name)
    .bind(filter)
    .bind(actor.user)
    .bind(shared)
    .bind(now.naive_utc())
    .bind(now.naive_utc())
    .execute(store.pool())
    .await?
    .last_insert_id();
    Ok(id)
}

struct Stored {
    list: String,
    name: String,
    filter: String,
    shared: bool,
    mine: bool,
}

/// A view the person sees and may change.
async fn changeable(store: &Store, actor: &Actor, id: u64) -> Result<Stored, Error> {
    let row = sqlx::query(
        "SELECT `list`, name, `filter`, owner_id, shared FROM saved_views \
         WHERE id = ? AND customer_id = ? AND (shared OR owner_id <=> ?)",
    )
    .bind(id)
    .bind(store.mandant())
    .bind(actor.user)
    .fetch_optional(store.pool())
    .await?
    .ok_or(Error::NotFound)?;
    let mine = row.get::<Option<u64>, _>("owner_id") == actor.user;
    if !mine && !actor.manages {
        return Err(Error::Forbidden(
            "Diese Ansicht hat jemand anderes gespeichert. Ändern darf sie nur diese Person oder wer den Newsletter verwaltet.",
        ));
    }
    Ok(Stored {
        list: row.get("list"),
        name: row.get("name"),
        filter: row.get("filter"),
        shared: row.get("shared"),
        mine,
    })
}

/// What happened to a view, for the audit log: its name and whether others saw it before or see it now.
pub(crate) struct Changed {
    pub name: String,
    pub shared: bool,
}

pub(crate) struct Change<'a> {
    pub name: Option<&'a str>,
    pub filter: Option<&'a Value>,
    pub shared: Option<bool>,
}

pub(crate) async fn update(
    store: &Store,
    actor: &Actor,
    id: u64,
    change: Change<'_>,
    now: DateTime<Utc>,
) -> Result<Changed, Error> {
    let old = changeable(store, actor, id).await?;
    if change.shared == Some(false) && !old.mine {
        return Err(Error::Forbidden(
            "„Nur für mich“ kann nur wählen, wer die Ansicht gespeichert hat.",
        ));
    }
    let name = match change.name {
        Some(name) => check_name(name)?.to_string(),
        None => old.name,
    };
    let filter = match change.filter {
        Some(filter) => check_filter(store, actor, &old.list, filter)?,
        None => old.filter,
    };
    let shared = change.shared.unwrap_or(old.shared);
    name_free(store, actor, &old.list, &name, id).await?;
    sqlx::query(
        "UPDATE saved_views SET name = ?, `filter` = ?, shared = ?, updated_at = ? WHERE id = ? AND customer_id = ?",
    )
    .bind(&name)
    .bind(filter)
    .bind(shared)
    .bind(now.naive_utc())
    .bind(id)
    .bind(store.mandant())
    .execute(store.pool())
    .await?;
    Ok(Changed {
        name,
        shared: shared || old.shared,
    })
}

pub(crate) async fn delete(store: &Store, actor: &Actor, id: u64) -> Result<Changed, Error> {
    let old = changeable(store, actor, id).await?;
    sqlx::query("DELETE FROM saved_views WHERE id = ? AND customer_id = ?")
        .bind(id)
        .bind(store.mandant())
        .execute(store.pool())
        .await?;
    Ok(Changed {
        name: old.name,
        shared: old.shared,
    })
}
