//! Senders in the administration (card CE415332): list, create, change, delete, default of all, the choice per
//! newsletter and the DNS entries with a live check. Rights as for mail servers: reading, the choice per newsletter
//! and the check need `mailserver.verwalten`; creating, changing, deleting and the default only whoever manages all
//! newsletters.

use super::*;
use crate::senders::{Input, Sender};

fn sender_error(what: &str, e: StoreError) -> Response {
    match e {
        StoreError::State(t) => fehler(StatusCode::UNPROCESSABLE_ENTITY, &t),
        e => store_fehler(what, e),
    }
}

fn sender_json(
    sender: &Sender,
    used_here: bool,
    in_use: u64,
    assigned_to: Option<Vec<String>>,
) -> Value {
    let mut entry = sender.json(used_here, in_use, assigned_to);
    entry["status"]["warnings"] = json!(sender.dns_warnings);
    entry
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
            list.push(sender_json(
                &x,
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
        Err(e) => failure("Read sender", e),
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
        Ok(x) => ok(sender_json(
            &x,
            Some(x.id) == mine,
            a.o.store.sender_in_use(id).await.unwrap_or(0),
            None,
        )),
        Err(e) => store_fehler("Read sender", e),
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
        Err(e) => store_fehler("Delete sender", e),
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
        Err(e) => return store_fehler("Read sender", e),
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
            let mut status = now.status_json();
            status["warnings"] = json!(now.dns_warnings);
            ok(json!({"domain": domain.domain, "records": domain.records, "status": status}))
        }
        Err(e) => store_fehler("Check DNS", e),
    }
}

/// A test mail as this sender to the signed-in person, to check its signature afterwards (card F3B00450).
pub(super) async fn test(State(a): St, h: HeaderMap, Path(id): Path<u64>) -> Response {
    let s = tor!(a, h, true, Some("mailserver.verwalten"));
    let sender = match a.o.store.sender(id).await {
        Ok(x) => x,
        Err(e) => return store_fehler("Read sender", e),
    };
    let server = match a.o.store.installation_server(sender.mail_server_id).await {
        Ok(m) => crate::senders::outgoing(m, &sender),
        Err(e) => return store_fehler("Read mail server", e),
    };
    let recipient = s.benutzer.email.clone();
    let mail = crate::senders::probe_mail(&a.o.store, &sender, &recipient).await;
    let click = mail_prompt!(
        a,
        s,
        h,
        "sender-test",
        format!("{id}:{}:{}", server.host, sender.address),
        MailPrompt {
            kind: "Test-Mail",
            content: "Eine Probe, ob die Unterschrift dieses Absenders gültig ankommt. Sie geht nur an Sie.".into(),
            to: recipient.clone(),
            subject: mail.subject.clone(),
            sender: MailPrompt::sender_of(&server),
            valid_for: None,
            note: None,
            button: "Test-Mail senden",
        }
    );
    if let Err(e) = a.o.ziel_pruefen(&server.host, server.port.into()).await {
        return mailserver_fehler("Test mail", e);
    }
    match a.o.mailer.send(&server, mail).await {
        Ok(()) => {
            click.done();
            log(&a, &s, "sender.test", ("sender", Some(id)), "").await;
            ok(json!({"result": "sent", "to": recipient}))
        }
        Err(e) => {
            tracing::warn!("Test mail of sender {id}: {e}");
            log(
                &a,
                &s,
                "sender.test",
                ("sender", Some(id)),
                "fehlgeschlagen",
            )
            .await;
            fehler(
                StatusCode::BAD_GATEWAY,
                &crate::mailserver::fehler_einfach(&e.to_string()),
            )
        }
    }
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct SignatureInput {
    /// The arrived test mail with all its header lines.
    mail: String,
}

/// Whether the own signature of the sender in the handed back mail is valid.
pub(super) async fn signature(
    State(a): St,
    h: HeaderMap,
    Path(id): Path<u64>,
    body: Bytes,
) -> Response {
    let s = tor!(a, h, true, Some("mailserver.verwalten"));
    let b: SignatureInput = koerper!(body);
    let sender = match a.o.store.sender(id).await {
        Ok(x) => x,
        Err(e) => return store_fehler("Read sender", e),
    };
    let verdict =
        crate::signature_check::check(a.o.installation.check_dns_server(), &sender, &b.mail).await;
    let result = if verdict.valid {
        "gültig"
    } else {
        "nicht gültig"
    };
    log(
        &a,
        &s,
        "sender.signature_check",
        ("sender", Some(id)),
        result,
    )
    .await;
    ok(json!(verdict))
}
