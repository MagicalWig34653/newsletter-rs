//! Saved views in the administration: whoever may see a list has its views.

use super::{failure, fehler, koerper, log, ok, tor};
use crate::benutzer::Sitzung;
use crate::saved_views::{self as views, Actor, Change, Changed, Error};
use crate::web::St;
use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Deserialize, Default)]
#[serde(default)]
pub(super) struct Which {
    list: String,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Body {
    list: String,
    name: Option<String>,
    filter: Option<Value>,
    shared: Option<bool>,
}

fn actor(s: &Sitzung, list: &str) -> Actor {
    Actor {
        user: Some(s.benutzer.id),
        scope: s.zugriff.scope(views::right_of(list)),
        manages: s.zugriff.has("kunde.verwalten"),
    }
}

fn refused(e: Error) -> Response {
    let status = match &e {
        Error::Invalid(_) => StatusCode::BAD_REQUEST,
        Error::Forbidden(_) => StatusCode::FORBIDDEN,
        Error::NotFound => StatusCode::NOT_FOUND,
        Error::Taken => StatusCode::CONFLICT,
        Error::Db(_) => StatusCode::INTERNAL_SERVER_ERROR,
    };
    match e {
        Error::Db(e) => failure("saved views", e),
        e => fehler(status, e.text()),
    }
}

pub(super) async fn list(State(a): St, h: HeaderMap, Query(q): Query<Which>) -> Response {
    let s = tor!(a, h, false, Some(views::right_of(&q.list)));
    let store = a.o.store.fuer(s.mandant);
    match views::list(&store, &actor(&s, &q.list), &q.list, (a.o.clock)()).await {
        Ok(found) => ok(json!(found)),
        Err(e) => refused(e),
    }
}

pub(super) async fn create(State(a): St, h: HeaderMap, body: Bytes) -> Response {
    // The right depends on the list the body names.
    let b: Result<Body, _> = super::koerper(&body);
    let list = b.as_ref().map_or("", |b| b.list.as_str());
    let s = tor!(a, h, true, Some(views::right_of(list)));
    let b = match b {
        Ok(b) => b,
        Err(r) => return r,
    };
    let name = b.name.unwrap_or_default();
    let shared = b.shared.unwrap_or_default();
    match views::create(
        &a.o.store.fuer(s.mandant),
        &actor(&s, &b.list),
        &b.list,
        &name,
        &b.filter.unwrap_or_default(),
        shared,
        (a.o.clock)(),
    )
    .await
    {
        Ok(id) => {
            if shared {
                log(
                    &a,
                    &s,
                    "saved_view.create",
                    ("saved_view", Some(id)),
                    name.trim(),
                )
                .await;
            }
            ok(json!({"id": id}))
        }
        Err(e) => refused(e),
    }
}

async fn record(a: &crate::web::App, s: &Sitzung, action: &str, id: u64, done: Changed) {
    if done.shared {
        log(a, s, action, ("saved_view", Some(id)), &done.name).await;
    }
}

pub(super) async fn update(
    State(a): St,
    h: HeaderMap,
    Path(id): Path<u64>,
    body: Bytes,
) -> Response {
    let list = match views::list_of(&a.o.store, id).await {
        Ok(list) => list,
        Err(e) => return failure("saved views", e),
    };
    let s = tor!(a, h, true, Some(views::right_of(&list)));
    let b: Body = koerper!(body);
    let change = Change {
        name: b.name.as_deref(),
        filter: b.filter.as_ref(),
        shared: b.shared,
    };
    match views::update(
        &a.o.store.fuer(s.mandant),
        &actor(&s, &list),
        id,
        change,
        (a.o.clock)(),
    )
    .await
    {
        Ok(done) => {
            record(&a, &s, "saved_view.update", id, done).await;
            ok(json!({"ok": true}))
        }
        Err(e) => refused(e),
    }
}

pub(super) async fn delete(State(a): St, h: HeaderMap, Path(id): Path<u64>) -> Response {
    let list = match views::list_of(&a.o.store, id).await {
        Ok(list) => list,
        Err(e) => return failure("saved views", e),
    };
    let s = tor!(a, h, true, Some(views::right_of(&list)));
    match views::delete(&a.o.store.fuer(s.mandant), &actor(&s, &list), id).await {
        Ok(done) => {
            record(&a, &s, "saved_view.delete", id, done).await;
            ok(json!({"ok": true}))
        }
        Err(e) => refused(e),
    }
}
