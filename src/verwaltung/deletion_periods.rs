//! Deletion periods (card 934BA115): what is switched on, how many addresses are due, and switching them on or off.
//! They reach every recipient of the newsletter, so the right must not be limited to a part of them.

use super::{bestaetigt, contact_delete::RIGHT, fehler, koerper, ok, store_fehler, tor};
use crate::benutzer::Sitzung;
use crate::permissions::Scope;
use crate::retention::{self, By, Changed};
use crate::web::St;
use axum::body::Bytes;
use axum::extract::{Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use serde::Deserialize;
use serde_json::json;

#[derive(Deserialize, Default)]
#[serde(default)]
pub(super) struct Wish {
    years: Option<u8>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Body {
    /// Missing or null: off.
    years: Option<u8>,
    /// How many addresses the page named; never more are agreed to.
    seen: Option<u64>,
}

fn all_recipients(s: &Sitzung) -> Result<(), Response> {
    if s.zugriff.scope(RIGHT) == Scope::All {
        Ok(())
    } else {
        Err(fehler(StatusCode::FORBIDDEN, retention::ALL_RECIPIENTS))
    }
}

/// The periods and how many addresses are due, with `years` for another period than the one switched on.
pub(super) async fn read(State(a): St, h: HeaderMap, Query(q): Query<Wish>) -> Response {
    let s = tor!(a, h, false, Some(RIGHT));
    if let Err(r) = all_recipients(&s) {
        return r;
    }
    match retention::overview(&a.o.store.fuer(s.mandant), q.years, (a.o.clock)()).await {
        Ok(v) => ok(v),
        Err(e) => store_fehler("Read deletion periods", e),
    }
}

pub(super) async fn save(State(a): St, h: HeaderMap, body: Bytes) -> Response {
    let s = tor!(a, h, true, Some(RIGHT));
    if let Err(r) = all_recipients(&s) {
        return r;
    }
    bestaetigt!(
        a,
        s,
        "Sie ändern, wann Adressen von selbst gelöscht werden."
    );
    let b: Body = koerper!(body);
    if b.years
        .is_some_and(|y| !retention::YEARS.contains(&y) || b.seen.is_none())
    {
        return fehler(
            StatusCode::UNPROCESSABLE_ENTITY,
            "Bitte 1 bis 10 Jahre wählen und die Zahl der betroffenen Adressen bestätigen.",
        );
    }
    let (st, now) = (a.o.store.fuer(s.mandant), (a.o.clock)());
    let by = By {
        user: Some(s.benutzer.id),
        name: &s.benutzer.name,
        channel: "web",
    };
    match retention::set(&st, b.years, b.seen.unwrap_or_default(), by, now).await {
        Ok(Changed::MoreDue(due)) => super::api(
            StatusCode::CONFLICT,
            json!({"fehler": "Inzwischen sind mehr Adressen betroffen, als hier standen. Bitte die neue Zahl ansehen und noch \
                              einmal bestätigen.", "due": due}),
        ),
        Ok(Changed::Done) => match retention::overview(&st, None, now).await {
            Ok(v) => ok(v),
            Err(e) => store_fehler("Read deletion periods", e),
        },
        Err(e) => store_fehler("Save deletion periods", e),
    }
}
