//! Page "Formulare": opt-in ways per customer (card B21060E7). Same right as tags (`newsletter.verwalten` to
//! change, `kontakte.lesen` to view); the embed code comes with every way.

use super::{koerper, log, ok, store_fehler, tor};
use crate::store::StoreError;
use crate::ways::{FieldError, Way, WayInput};
use crate::web::{St, api};
use axum::body::Bytes;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Deserialize, Default)]
#[serde(default)]
struct Body {
    name: String,
    tag_id: u64,
    turnstile: bool,
    turnstile_site_key: Option<String>,
}

fn input(b: Body) -> Result<WayInput, Response> {
    let e = WayInput {
        name: b.name,
        tag_id: b.tag_id,
        turnstile: b.turnstile,
        turnstile_site_key: b.turnstile_site_key,
    };
    crate::ways::check(&e).map_err(field_error)?;
    Ok(e)
}

fn field_error((field, text): FieldError) -> Response {
    api(
        StatusCode::UNPROCESSABLE_ENTITY,
        json!({"fehler": text, "feld": field}),
    )
}

fn way_error(what: &str, e: StoreError) -> Response {
    match e {
        StoreError::State(t) => {
            let field = if t.contains("Tag") { "tag_id" } else { "name" };
            api(StatusCode::CONFLICT, json!({"fehler": t, "feld": field}))
        }
        e => store_fehler(what, e),
    }
}

/// A way with its embed code, as the UI and MCP show it.
pub(crate) fn way_with_snippet(public_url: &str, w: &Way) -> Value {
    let mut v = json!(w);
    v["snippet"] = json!(crate::ways::snippet(public_url, w));
    v
}

pub(super) async fn list(State(a): St, h: HeaderMap) -> Response {
    let s = tor!(a, h, false, Some("kontakte.lesen"));
    match a.o.store.fuer(s.mandant).ways().await {
        Ok(l) => ok(json!(
            l.iter()
                .map(|w| way_with_snippet(&a.o.public_url, w))
                .collect::<Vec<_>>()
        )),
        Err(e) => store_fehler("Formulare lesen", e),
    }
}

pub(super) async fn create(State(a): St, h: HeaderMap, body: Bytes) -> Response {
    let s = tor!(a, h, true, Some("newsletter.verwalten"));
    let b: Body = koerper!(body);
    let e = match input(b) {
        Ok(e) => e,
        Err(r) => return r,
    };
    match a.o.store.fuer(s.mandant).way_create(&e).await {
        Ok(id) => {
            log(&a, &s, "formular.anlegen", ("formular", Some(id)), &e.name).await;
            ok(json!({"id": id}))
        }
        Err(e) => way_error("Formular anlegen", e),
    }
}

pub(super) async fn update(
    State(a): St,
    h: HeaderMap,
    Path(id): Path<u64>,
    body: Bytes,
) -> Response {
    let s = tor!(a, h, true, Some("newsletter.verwalten"));
    let b: Body = koerper!(body);
    let e = match input(b) {
        Ok(e) => e,
        Err(r) => return r,
    };
    match a.o.store.fuer(s.mandant).way_update(id, &e).await {
        Ok(()) => {
            log(&a, &s, "formular.aendern", ("formular", Some(id)), &e.name).await;
            ok(json!({"id": id}))
        }
        Err(e) => way_error("Formular ändern", e),
    }
}

pub(super) async fn delete(State(a): St, h: HeaderMap, Path(id): Path<u64>) -> Response {
    let s = tor!(a, h, true, Some("newsletter.verwalten"));
    match a.o.store.fuer(s.mandant).way_delete(id).await {
        Ok(()) => {
            log(&a, &s, "formular.loeschen", ("formular", Some(id)), "").await;
            ok(json!({"ergebnis": "geloescht"}))
        }
        Err(e) => way_error("Formular löschen", e),
    }
}
