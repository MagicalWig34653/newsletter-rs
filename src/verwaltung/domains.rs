//! Domain cards under "Domains & Website" (card 3E4351D2): list, check now, add and remove. Right
//! `mailserver.verwalten`, as for the DNS entries on the page "Absender".

use super::{fehler, koerper, log, ok, store_fehler, tor};
use crate::domains::{self, Context, DomainError};
use crate::store::StoreError;
use crate::web::{App, St, api};
use axum::body::Bytes;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use serde::Deserialize;
use serde_json::json;

#[derive(Deserialize, Default)]
#[serde(default)]
struct Body {
    domain: String,
    purposes: Vec<String>,
}

fn context(a: &App, show_access: bool) -> Context<'_> {
    Context {
        installation: &a.o.installation,
        public_url: &a.o.public_url,
        show_access,
    }
}

fn refused(what: &str, e: StoreError) -> Response {
    match e {
        StoreError::NotFound => fehler(
            StatusCode::NOT_FOUND,
            "Diese Domain steht nicht in der Liste.",
        ),
        StoreError::State(t) => fehler(StatusCode::UNPROCESSABLE_ENTITY, &t),
        e => store_fehler(what, e),
    }
}

pub(super) async fn list(State(a): St, h: HeaderMap) -> Response {
    let s = tor!(a, h, false, Some("mailserver.verwalten"));
    match domains::cards(&a.o.store.fuer(s.mandant), s.benutzer.superadmin).await {
        Ok(cards) => ok(json!({"domains": cards})),
        Err(e) => store_fehler("Read domains", e),
    }
}

pub(super) async fn add(State(a): St, h: HeaderMap, body: Bytes) -> Response {
    let s = tor!(a, h, true, Some("mailserver.verwalten"));
    let b: Body = koerper!(body);
    let result = domains::add(
        &a.o.store.fuer(s.mandant),
        &context(&a, s.benutzer.superadmin),
        &b.domain,
        &b.purposes,
        (a.o.clock)(),
    )
    .await;
    match result {
        Ok(card) => {
            log(&a, &s, "domain.add", ("domain", None), &card.name).await;
            ok(json!({"domain": card}))
        }
        Err(DomainError::Input { field, message }) => api(
            StatusCode::UNPROCESSABLE_ENTITY,
            json!({"fehler": message, "feld": field}),
        ),
        Err(DomainError::Store(e)) => refused("Add domain", e),
    }
}

pub(super) async fn check(State(a): St, h: HeaderMap, body: Bytes) -> Response {
    let s = tor!(a, h, true, Some("mailserver.verwalten"));
    let b: Body = koerper!(body);
    let result = domains::check(
        &a.o.store.fuer(s.mandant),
        &context(&a, s.benutzer.superadmin),
        &b.domain,
        (a.o.clock)(),
    )
    .await;
    match result {
        Ok(card) => {
            log(&a, &s, "domain.check", ("domain", None), &card.name).await;
            ok(json!({"domain": card}))
        }
        Err(e) => refused("Check domain", e),
    }
}

pub(super) async fn remove(State(a): St, h: HeaderMap, body: Bytes) -> Response {
    let s = tor!(a, h, true, Some("mailserver.verwalten"));
    let b: Body = koerper!(body);
    match domains::remove(&a.o.store.fuer(s.mandant), &b.domain).await {
        Ok(name) => {
            log(&a, &s, "domain.remove", ("domain", None), &name).await;
            ok(json!({"ergebnis": "entfernt"}))
        }
        Err(e) => refused("Remove domain", e),
    }
}
