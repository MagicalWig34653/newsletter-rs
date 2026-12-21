//! Deleting recipients from the list and the detail page (card 0DF14C52): one way, `removal::delete_contacts`.

use super::{ContactFilter, assignments::selected, fehler, koerper, ok, store_fehler, tor};
use crate::removal::{self, DeleteContacts};
use crate::web::St;
use axum::body::Bytes;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use serde::Deserialize;
use serde_json::json;

pub(super) const RIGHT: &str = "kontakte.loeschen";

#[derive(Deserialize, Default)]
#[serde(default)]
struct Body {
    contacts: Vec<u64>,
    /// All hits of this filter of the list instead of single ids.
    filter: Option<ContactFilter>,
    block: bool,
    confirm: bool,
}

/// Deletes the ticked recipients (or all hits of the filter) for good, after the dialog said how many.
pub(super) async fn delete(State(a): St, h: HeaderMap, body: Bytes) -> Response {
    let s = tor!(a, h, true, Some(RIGHT));
    let b: Body = koerper!(body);
    if !b.confirm || (b.filter.is_none() && (b.contacts.is_empty() || b.contacts.len() > 1000)) {
        return fehler(
            StatusCode::UNPROCESSABLE_ENTITY,
            "Bitte wählen Sie höchstens 1000 Empfänger und bestätigen Sie das Löschen.",
        );
    }
    let st = a.o.store.fuer(s.mandant);
    let ids = match selected(&st, &s, RIGHT, &b.contacts, b.filter.as_ref()).await {
        Ok(ids) => ids,
        Err(r) => return r,
    };
    // Ticked numbers out of reach count as gone; with a filter only the hits count.
    let asked = if b.filter.is_some() {
        ids.len()
    } else {
        let mut v = b.contacts.clone();
        v.sort_unstable();
        v.dedup();
        v.len()
    };
    let scope = s.zugriff.umfang(RIGHT);
    let deletion = removal::delete_contacts(
        &st,
        DeleteContacts {
            ids: &ids,
            scope: &scope,
            block: b.block,
            confirm: true,
            actor: (Some(s.benutzer.id), "web"),
            now: (a.o.clock)(),
        },
    )
    .await;
    match deletion {
        Ok(d) => ok(json!({
            "deleted": d.deleted.len(),
            "blocked": d.blocked,
            "other_newsletters": d.other_newsletters,
            "in_flight": d.in_flight,
            "missing": d.missing + asked.saturating_sub(ids.len()),
        })),
        Err(e) => store_fehler("Empfänger löschen", e),
    }
}
