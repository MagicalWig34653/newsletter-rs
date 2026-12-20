//! "Assign to another customer" and the page per person, both only for who manages all customers. What happens is
//! decided by [`crate::assign`] and [`crate::people`].

use super::*;
use crate::assign::{self, Actor, ObjectType, Outcome, Request};
use crate::people::{self, Action};

fn actor(s: &Sitzung) -> Actor {
    Actor {
        user: Some(s.benutzer.id),
        way: "web",
    }
}

fn request(body: &Bytes) -> Result<Request, Response> {
    serde_json::from_slice(body)
        .map_err(|_| fehler(StatusCode::BAD_REQUEST, "Die Anfrage ist ungültig."))
}

pub(super) async fn targets(State(a): St, h: HeaderMap) -> Response {
    if let Err(r) = superadmin(&a, &h, false).await {
        return r;
    }
    match assign::targets(&a.o.store).await {
        Ok(t) => ok(json!({"customers": t})),
        Err(e) => store_fehler("Ziele lesen", e),
    }
}

pub(super) async fn preview(State(a): St, h: HeaderMap, body: Bytes) -> Response {
    let s = match superadmin(&a, &h, true).await {
        Ok(s) => s,
        Err(r) => return r,
    };
    let q = match request(&body) {
        Ok(q) => q,
        Err(r) => return r,
    };
    match assign::preview(&a.o.store, &q, actor(&s), (a.o.clock)()).await {
        Ok(p) => ok(json!(p)),
        Err(e) => store_fehler("Vorschau zum Zuweisen", e),
    }
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Code {
    code: String,
}

pub(super) async fn apply(State(a): St, h: HeaderMap, body: Bytes) -> Response {
    let s = match superadmin(&a, &h, true).await {
        Ok(s) => s,
        Err(r) => return r,
    };
    bestaetigt!(a, s, "Sie weisen etwas einem anderen Kunden zu.");
    let q = match request(&body) {
        Ok(q) => q,
        Err(r) => return r,
    };
    let code = koerper!(body);
    let Code { code } = code;
    match assign::assign(&a.o.store, &q, &code, actor(&s), (a.o.clock)()).await {
        Ok(Outcome::Done(p)) => {
            // The preview announced the hint mail to a person who is new at the target.
            if q.object_type == ObjectType::Person && p.existing.is_empty() {
                hint(&a, q.target_customer, q.ids[0]).await;
            }
            ok(json!(p))
        }
        Ok(Outcome::Changed(p)) => api(
            StatusCode::CONFLICT,
            json!({"fehler": "Inzwischen hat sich etwas geändert. Bitte prüfen Sie die neue Vorschau.", "preview": p}),
        ),
        Ok(Outcome::Refused(text, p)) => api(
            StatusCode::UNPROCESSABLE_ENTITY,
            json!({"fehler": text, "preview": p}),
        ),
        Err(e) => store_fehler("Zuweisen", e),
    }
}

/// Hint mail to a person who now belongs to `customer`; without a mail server there, none goes out.
async fn hint(a: &App, customer: u64, id: u64) {
    let Ok(person) = benutzer::benutzer(&a.o.store, id).await else {
        return;
    };
    match a.o.store.mailserver_standard(customer).await {
        Ok(Some(ms)) if !person.gesperrt => {
            let mail = zugang_mail(&ms.absender_name, &person.email, &a.o.public_url);
            a.outbox.send("Einladung", ms, mail);
        }
        Ok(_) => {}
        Err(e) => tracing::error!("Mailserver lesen: {e}"),
    }
}

pub(super) async fn person(State(a): St, h: HeaderMap, Path(id): Path<u64>) -> Response {
    let s = match superadmin(&a, &h, false).await {
        Ok(s) => s,
        Err(r) => return r,
    };
    match people::overview(&a.o.store, id).await {
        Ok(p) => ok(json!({"person": p, "customers": p.customers, "own": s.benutzer.id == p.id})),
        Err(e) => store_fehler("Person lesen", e),
    }
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Wish {
    action: String,
    customer: u64,
    groups: Vec<String>,
    block: bool,
}

pub(super) async fn person_change(
    State(a): St,
    h: HeaderMap,
    Path(id): Path<u64>,
    body: Bytes,
) -> Response {
    let s = match superadmin(&a, &h, true).await {
        Ok(s) => s,
        Err(r) => return r,
    };
    bestaetigt!(
        a,
        s,
        "Sie ändern, bei welchen Kunden eine Person Zugang hat."
    );
    let w: Wish = koerper!(body);
    let (customer, groups) = (w.customer, w.groups);
    let action = match w.action.as_str() {
        "add" => Action::Add { customer, groups },
        "groups" => Action::Groups { customer, groups },
        "remove" => Action::Remove {
            customer,
            block: w.block,
        },
        "unlock" => Action::Unlock,
        _ => return fehler(StatusCode::BAD_REQUEST, "Die Anfrage ist ungültig."),
    };
    // As when connecting an account: who newly gets access is told by mail, after asking.
    let mut mail = None;
    if let Action::Add { customer, .. } = &action {
        let p = match people::overview(&a.o.store, id).await {
            Ok(p) => p,
            Err(e) => return store_fehler("Person lesen", e),
        };
        let target = format!("{id}:{customer}");
        let new = p
            .customers
            .iter()
            .find(|k| k.id == *customer && !k.member && !p.blocked);
        match new {
            Some(k) => {
                let ms = match a.o.store.mailserver_standard(k.id).await {
                    Ok(ms) => ms,
                    Err(e) => return failure("Mailserver lesen", e),
                };
                if let Some(ms) = ms {
                    let click = mail_frage!(
                        a,
                        s,
                        h,
                        "kunde",
                        target,
                        MailFrage {
                            was: "Hinweis",
                            inhalt: format!(
                                "Ein Hinweis, dass die Person jetzt auch bei {} Zugang hat.",
                                k.name
                            ),
                            an: p.email.clone(),
                            betreff: zugang_betreff(&ms.absender_name),
                            absender: MailFrage::absender_von(&ms),
                            gueltig: None,
                            hinweis: Some("Kein neuer Link; angemeldet wird wie bisher.".into()),
                            knopf: "Speichern und E-Mail senden",
                        }
                    );
                    let m = zugang_mail(&ms.absender_name, &p.email, &a.o.public_url);
                    mail = Some((click, ms, m));
                }
            }
            None => {
                if let Some(r) =
                    a.mail_klicks
                        .doppelt(&h, s.benutzer.id, s.mandant, "kunde", &target)
                {
                    return r;
                }
            }
        }
    }
    match people::change(
        &a.o.store,
        id,
        &action,
        Some(s.benutzer.id),
        "web",
        (a.o.clock)(),
    )
    .await
    {
        Ok(people::Outcome::Saved) => {
            let sent = mail.is_some();
            if let Some((click, ms, m)) = mail {
                click.fertig();
                a.outbox.send("Einladung", ms, m);
            }
            ok(json!({"result": "saved", "mail": sent}))
        }
        Ok(people::Outcome::Blocked) => ok(json!({"result": "blocked", "mail": false})),
        Ok(people::Outcome::LastCustomer(t)) => api(
            StatusCode::CONFLICT,
            json!({"fehler": t, "last_customer": true}),
        ),
        Err(e) => store_fehler("Kunden der Person ändern", e),
    }
}
