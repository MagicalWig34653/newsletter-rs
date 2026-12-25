//! Groups of addresses. Reading needs to see recipients, changing needs to change addresses of all newsletters.

use super::{fehler, koerper, log, ok, store_fehler, tor};
use crate::benutzer::Sitzung;
use crate::permissions::Scope;
use crate::web::St;
use axum::body::Bytes;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use serde::Deserialize;
use serde_json::json;

const RIGHT: &str = "kontakte.aendern";

#[derive(Deserialize, Default)]
#[serde(default)]
struct Name {
    name: String,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Members {
    contacts: Vec<u64>,
    active: bool,
}

fn all_newsletters(s: &Sitzung) -> Result<(), Response> {
    if s.zugriff.scope(RIGHT) == Scope::All {
        Ok(())
    } else {
        Err(fehler(
            StatusCode::FORBIDDEN,
            "Adressgruppen gelten für alle Newsletter. Dafür fehlt Ihnen das Recht.",
        ))
    }
}

pub(super) async fn list(State(a): St, h: HeaderMap) -> Response {
    let s = tor!(a, h, false, Some("kontakte.lesen"));
    let scope = s.zugriff.scope("kontakte.lesen").contacts_sql("c");
    match a.o.store.fuer(s.mandant).contact_groups(&scope).await {
        Ok(l) => ok(json!(l)),
        Err(e) => store_fehler("Adressgruppen lesen", e),
    }
}

pub(super) async fn create(State(a): St, h: HeaderMap, body: Bytes) -> Response {
    let s = tor!(a, h, true, Some(RIGHT));
    if let Err(r) = all_newsletters(&s) {
        return r;
    }
    let b: Name = koerper!(body);
    match a
        .o
        .store
        .fuer(s.mandant)
        .create_contact_group(&b.name)
        .await
    {
        Ok(id) => {
            log(
                &a,
                &s,
                "contact_group.create",
                ("contact_group", Some(id)),
                &b.name,
            )
            .await;
            ok(json!({"id": id}))
        }
        Err(e) => store_fehler("Adressgruppe anlegen", e),
    }
}

pub(super) async fn rename(
    State(a): St,
    h: HeaderMap,
    Path(id): Path<u64>,
    body: Bytes,
) -> Response {
    let s = tor!(a, h, true, Some(RIGHT));
    if let Err(r) = all_newsletters(&s) {
        return r;
    }
    let b: Name = koerper!(body);
    match a
        .o
        .store
        .fuer(s.mandant)
        .rename_contact_group(id, &b.name)
        .await
    {
        Ok(()) => {
            log(
                &a,
                &s,
                "contact_group.rename",
                ("contact_group", Some(id)),
                &b.name,
            )
            .await;
            ok(json!({"id": id}))
        }
        Err(e) => store_fehler("Adressgruppe umbenennen", e),
    }
}

pub(super) async fn delete(State(a): St, h: HeaderMap, Path(id): Path<u64>) -> Response {
    let s = tor!(a, h, true, Some(RIGHT));
    if let Err(r) = all_newsletters(&s) {
        return r;
    }
    let st = a.o.store.fuer(s.mandant);
    let gone = async {
        let (_, name) = st.contact_group(&id.to_string()).await?;
        st.delete_contact_group(id).await?;
        Ok::<_, crate::store::StoreError>(name)
    };
    match gone.await {
        Ok(name) => {
            log(
                &a,
                &s,
                "contact_group.delete",
                ("contact_group", Some(id)),
                &name,
            )
            .await;
            ok(json!({"id": id}))
        }
        Err(e) => store_fehler("Adressgruppe löschen", e),
    }
}

pub(super) async fn members(
    State(a): St,
    h: HeaderMap,
    Path(id): Path<u64>,
    body: Bytes,
) -> Response {
    let s = tor!(a, h, true, Some(RIGHT));
    if let Err(r) = all_newsletters(&s) {
        return r;
    }
    let b: Members = koerper!(body);
    let st = a.o.store.fuer(s.mandant);
    let change = async {
        let ids = st
            .contacts_in_scope(&b.contacts, &s.zugriff.scope(RIGHT).contacts_sql("c"))
            .await?;
        st.set_group_members(id, &ids, b.active, (a.o.clock)())
            .await
    };
    match change.await {
        Ok(changed) => {
            let details = format!("{changed} Adressen, aufgenommen: {}", b.active);
            log(
                &a,
                &s,
                "contact_group.members",
                ("contact_group", Some(id)),
                &details,
            )
            .await;
            ok(json!({"changed": changed}))
        }
        Err(e) => store_fehler("Adressgruppe ändern", e),
    }
}
