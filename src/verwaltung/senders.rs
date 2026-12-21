//! Senders in the administration (card CE415332): list, create, change, delete, default of all, the choice per
//! newsletter and the DNS entries with a live check. Rights as for mail servers: reading, the choice per newsletter
//! and the check need `mailserver.verwalten`; creating, changing, deleting and the default only whoever manages all
//! newsletters.

use super::*;
use crate::senders::Input;

fn sender_error(what: &str, e: StoreError) -> Response {
    match e {
        StoreError::State(t) => fehler(StatusCode::UNPROCESSABLE_ENTITY, &t),
        e => store_fehler(what, e),
    }
}

pub(super) async fn list(State(a): St, h: HeaderMap) -> Response {
    let s = tor!(a, h, false, Some("mailserver.verwalten"));
    let operator = s.benutzer.superadmin;
    let read = async {
        let mine = a.o.store.sender_of(s.mandant).await?.map(|x| x.id);
        let mut list = Vec::new();
        for x in a.o.store.senders().await? {
            let assigned = if operator {
                Some(a.o.store.sender_assigned_to(x.id).await?)
            } else {
                None
            };
            list.push(x.json(
                Some(x.id) == mine,
                a.o.store.sender_in_use(x.id).await?,
                assigned,
            ));
        }
        let servers: Vec<Value> = a
            .o
            .store
            .mailserver_liste(s.mandant)
            .await?
            .iter()
            .map(|m| json!({"id": m.id, "bezeichnung": m.bezeichnung, "standard": m.default_for_all}))
            .collect();
        let assignment = a.o.store.sender_assignment(s.mandant).await?;
        Ok::<_, StoreError>(
            json!({"senders": list, "mail_servers": servers, "assignment": assignment, "operator": operator}),
        )
    };
    match read.await {
        Ok(v) => ok(v),
        Err(e) => failure("Absender lesen", e),
    }
}

pub(super) async fn detail(State(a): St, h: HeaderMap, Path(id): Path<u64>) -> Response {
    let s = tor!(a, h, false, Some("mailserver.verwalten"));
    let mine =
        a.o.store
            .sender_of(s.mandant)
            .await
            .ok()
            .flatten()
            .map(|x| x.id);
    match a.o.store.sender(id).await {
        Ok(x) => ok(x.json(
            Some(x.id) == mine,
            a.o.store.sender_in_use(id).await.unwrap_or(0),
            None,
        )),
        Err(e) => store_fehler("Absender lesen", e),
    }
}

pub(super) async fn create(State(a): St, h: HeaderMap, body: Bytes) -> Response {
    let s = tor!(a, h, true, Some("mailserver.verwalten"));
    if let Some(r) = operator_only(&s) {
        return r;
    }
    bestaetigt!(a, s, "Sie legen einen Absender an.");
    let b: Input = koerper!(body);
    if let Err((field, text)) = b.check_field() {
        return api(
            StatusCode::UNPROCESSABLE_ENTITY,
            json!({"fehler": text, "feld": field}),
        );
    }
    match a
        .o
        .store
        .sender_create(&b, &a.o.schluessel, (a.o.clock)())
        .await
    {
        Ok(id) => {
            log(
                &a,
                &s,
                "sender.create",
                ("sender", Some(id)),
                b.address.trim(),
            )
            .await;
            ok(json!({"ergebnis": "angelegt", "id": id}))
        }
        Err(e) => sender_error("Absender anlegen", e),
    }
}

pub(super) async fn update(
    State(a): St,
    h: HeaderMap,
    Path(id): Path<u64>,
    body: Bytes,
) -> Response {
    let s = tor!(a, h, true, Some("mailserver.verwalten"));
    if let Some(r) = operator_only(&s) {
        return r;
    }
    bestaetigt!(a, s, "Sie ändern einen Absender.");
    let b: Input = koerper!(body);
    if let Err((field, text)) = b.check_field() {
        return api(
            StatusCode::UNPROCESSABLE_ENTITY,
            json!({"fehler": text, "feld": field}),
        );
    }
    match a
        .o
        .store
        .sender_update(id, &b, &a.o.schluessel, (a.o.clock)())
        .await
    {
        Ok(()) => {
            log(
                &a,
                &s,
                "sender.update",
                ("sender", Some(id)),
                b.address.trim(),
            )
            .await;
            ok(json!({"ergebnis": "gespeichert"}))
        }
        Err(e) => sender_error("Absender ändern", e),
    }
}

pub(super) async fn delete(State(a): St, h: HeaderMap, Path(id): Path<u64>) -> Response {
    let s = tor!(a, h, true, Some("mailserver.verwalten"));
    if let Some(r) = operator_only(&s) {
        return r;
    }
    bestaetigt!(a, s, "Sie löschen einen Absender.");
    match a.o.store.sender_delete(id).await {
        Ok(x) => {
            log(&a, &s, "sender.delete", ("sender", Some(id)), &x.address).await;
            ok(json!({"ergebnis": "geloescht"}))
        }
        // Still in use: a conflict, like a mail server that senders still use.
        Err(StoreError::State(t)) => fehler(StatusCode::CONFLICT, &t),
        Err(e) => store_fehler("Absender löschen", e),
    }
}

pub(super) async fn make_default(State(a): St, h: HeaderMap, Path(id): Path<u64>) -> Response {
    let s = tor!(a, h, true, Some("mailserver.verwalten"));
    if let Some(r) = operator_only(&s) {
        return r;
    }
    bestaetigt!(a, s, "Sie wechseln den Standard-Absender.");
    match a.o.store.sender_make_default(id).await {
        Ok(x) => {
            log(&a, &s, "sender.default", ("sender", Some(id)), &x.address).await;
            ok(json!({"ergebnis": "standard"}))
        }
        Err(e) => sender_error("Standard-Absender festlegen", e),
    }
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct AssignmentInput {
    /// `None` = follow the default of all.
    sender: Option<u64>,
}

/// The sender the chosen newsletter sends with.
pub(super) async fn assign(State(a): St, h: HeaderMap, body: Bytes) -> Response {
    let s = tor!(a, h, true, Some("mailserver.verwalten"));
    bestaetigt!(a, s, "Sie wählen den Absender für diesen Newsletter.");
    let b: AssignmentInput = koerper!(body);
    match a.o.store.assign_sender(s.mandant, b.sender).await {
        Ok(x) => {
            log(
                &a,
                &s,
                "sender.assign",
                ("sender", b.sender),
                x.as_ref().map_or("", |x| x.address.as_str()),
            )
            .await;
            ok(json!({"ergebnis": "gespeichert"}))
        }
        Err(e) => sender_error("Absender wählen", e),
    }
}

/// The DNS entries of the sender's domain, checked now.
pub(super) async fn check(State(a): St, h: HeaderMap, Path(id): Path<u64>) -> Response {
    let s = tor!(a, h, true, Some("mailserver.verwalten"));
    let sender = match a.o.store.sender(id).await {
        Ok(x) => x,
        Err(e) => return store_fehler("Absender lesen", e),
    };
    match crate::senders::check_dns(
        &a.o.store,
        &a.o.installation,
        &sender,
        (a.o.clock)(),
        s.benutzer.superadmin,
    )
    .await
    {
        Ok((domain, now)) => {
            log(&a, &s, "sender.check", ("sender", Some(id)), "").await;
            ok(
                json!({"domain": domain.domain, "records": domain.records, "status": now.status_json()}),
            )
        }
        Err(e) => store_fehler("DNS prüfen", e),
    }
}
