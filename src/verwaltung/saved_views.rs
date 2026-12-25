//! Saved views in the administration: whoever may see recipients has them.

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

const RIGHT: &str = "kontakte.lesen";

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

fn actor(s: &Sitzung) -> Actor {
    Actor {
        user: Some(s.benutzer.id),
        scope: s.zugriff.umfang(RIGHT),
        manages: s.zugriff.hat("kunde.verwalten"),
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
    let s = tor!(a, h, false, Some(RIGHT));
    match views::list(&a.o.store.fuer(s.mandant), &actor(&s), &q.list).await {
        Ok(found) => ok(json!(found)),
        Err(e) => refused(e),
    }
}

pub(super) async fn create(State(a): St, h: HeaderMap, body: Bytes) -> Response {
    let s = tor!(a, h, true, Some(RIGHT));
    let b: Body = koerper!(body);
    let name = b.name.unwrap_or_default();
    let shared = b.shared.unwrap_or_default();
    match views::create(
        &a.o.store.fuer(s.mandant),
        &actor(&s),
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
    let s = tor!(a, h, true, Some(RIGHT));
    let b: Body = koerper!(body);
    let change = Change {
        name: b.name.as_deref(),
        filter: b.filter.as_ref(),
        shared: b.shared,
    };
    match views::update(
        &a.o.store.fuer(s.mandant),
        &actor(&s),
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
    let s = tor!(a, h, true, Some(RIGHT));
    match views::delete(&a.o.store.fuer(s.mandant), &actor(&s), id).await {
        Ok(done) => {
            record(&a, &s, "saved_view.delete", id, done).await;
            ok(json!({"ok": true}))
        }
        Err(e) => refused(e),
    }
}
