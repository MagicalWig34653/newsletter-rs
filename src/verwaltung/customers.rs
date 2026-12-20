//! Page "Kunden": deactivate ("Stilllegen"), switch on again and delete a newsletter (customer). Only who manages all customers.

use super::{BESTAETIGUNG_EXPORT, bestaetigt, koerper, ok, store_fehler, superadmin};
use crate::customer_lifecycle as lifecycle;
use crate::web::{St, api};
use axum::body::Bytes;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use serde::Deserialize;
use serde_json::json;

#[derive(Deserialize, Default)]
#[serde(default)]
struct Confirm {
    name: String,
}

pub(super) async fn archive(State(a): St, h: HeaderMap, Path(id): Path<u64>) -> Response {
    let s = match superadmin(&a, &h, true).await {
        Ok(s) => s,
        Err(r) => return r,
    };
    bestaetigt!(a, s, "Sie legen einen Newsletter still.");
    let now = (a.o.clock)();
    match lifecycle::archive(&a.o.store, id, "web", Some(s.benutzer.id), now).await {
        Ok(name) => ok(json!({"name": name})),
        Err(e) => store_fehler("Deactivate customer", e),
    }
}

pub(super) async fn restore(State(a): St, h: HeaderMap, Path(id): Path<u64>) -> Response {
    let s = match superadmin(&a, &h, true).await {
        Ok(s) => s,
        Err(r) => return r,
    };
    bestaetigt!(a, s, "Sie schalten einen Newsletter wieder ein.");
    let now = (a.o.clock)();
    match lifecycle::restore(&a.o.store, id, "web", Some(s.benutzer.id), now).await {
        Ok(name) => ok(json!({"name": name})),
        Err(e) => store_fehler("Restore customer", e),
    }
}

pub(super) async fn deletion(State(a): St, h: HeaderMap, Path(id): Path<u64>) -> Response {
    if let Err(r) = superadmin(&a, &h, false).await {
        return r;
    }
    match lifecycle::deletion(&a.o.store, id).await {
        Ok(d) => ok(json!(d)),
        Err(e) => store_fehler("Read deletion preview", e),
    }
}

pub(super) async fn delete(
    State(a): St,
    h: HeaderMap,
    Path(id): Path<u64>,
    body: Bytes,
) -> Response {
    let s = match superadmin(&a, &h, true).await {
        Ok(s) => s,
        Err(r) => return r,
    };
    bestaetigt!(a, s, "Sie löschen einen Newsletter endgültig.");
    let b: Confirm = koerper!(body);
    // The page shows this case in its own dialog, so it needs a code.
    match lifecycle::deletion(&a.o.store, id).await {
        Ok(d) if d.mails_in_flight > 0 => {
            return api(
                StatusCode::CONFLICT,
                json!({"fehler": "Ein paar Mails sind noch unterwegs.", "code": lifecycle::MAILS_IN_FLIGHT}),
            );
        }
        Ok(_) => {}
        Err(e) => return store_fehler("Read deletion preview", e),
    }
    let now = (a.o.clock)();
    match lifecycle::delete(&a.o.store, id, &b.name, "web", Some(s.benutzer.id), now).await {
        Ok(d) => {
            ok(json!({"name": d.name, "recipients": d.recipients, "persons": d.persons.len()}))
        }
        Err(e) => store_fehler("Delete customer", e),
    }
}

pub(super) async fn consent_proofs(State(a): St, h: HeaderMap, Path(id): Path<u64>) -> Response {
    let s = match superadmin(&a, &h, false).await {
        Ok(s) => s,
        Err(r) => return r,
    };
    if let Err(r) = bestaetigt(&a, &s, BESTAETIGUNG_EXPORT) {
        return r;
    }
    let csv = match lifecycle::consent_proofs_csv(&a.o.store, id).await {
        Ok(csv) => csv,
        Err(e) => return store_fehler("Export consent proofs", e),
    };
    let mut r = csv.into_response();
    let headers = r.headers_mut();
    headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/csv; charset=utf-8"),
    );
    headers.insert(
        header::CONTENT_DISPOSITION,
        HeaderValue::from_static("attachment; filename=\"einwilligungs-nachweise.csv\""),
    );
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    r
}
