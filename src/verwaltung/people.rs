//! The page per person and every change made there. The limits and what happens are decided by
//! [`crate::people`].

use super::*;
use crate::benutzer::StatisticsLevel;
use crate::people::{self, Action};

/// Hint mail to a person who now belongs to `customer`; without a mail server there, none goes out.
pub(super) async fn hint(a: &App, customer: u64, id: u64) {
    let Ok(person) = benutzer::benutzer(&a.o.store, id).await else {
        return;
    };
    match a.o.store.mailserver_standard(customer).await {
        Ok(Some(ms)) if !person.gesperrt => {
            let st = a.o.store.fuer(customer);
            let mail = zugang_mail(&st, &ms.absender_name, &person.email, &a.o.public_url).await;
            a.outbox.send("Invitation", ms, mail);
        }
        Ok(_) => {}
        Err(e) => tracing::error!("Read mail server: {e}"),
    }
}

pub(super) async fn person(State(a): St, h: HeaderMap, Path(id): Path<u64>) -> Response {
    let s = tor!(a, h, false, Some("benutzer.verwalten"));
    let st = a.o.store.fuer(s.mandant);
    match people::page(&st, id, Some(s.benutzer.id), (a.o.clock)()).await {
        Ok(p) => ok(json!(p)),
        Err(e) => store_fehler("Read person", e),
    }
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Name {
    name: String,
}

pub(super) async fn name(State(a): St, h: HeaderMap, Path(id): Path<u64>, body: Bytes) -> Response {
    let s = tor!(a, h, true, Some("benutzer.verwalten"));
    bestaetigt!(a, s, "Sie ändern den Namen einer Person.");
    let w: Name = koerper!(body);
    let st = a.o.store.fuer(s.mandant);
    let by = Some(s.benutzer.id);
    match people::rename(&st, id, &w.name, by, "web", (a.o.clock)()).await {
        Ok(()) => ok(json!({"result": "saved"})),
        Err(e) => store_fehler("Change name of person", e),
    }
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Address {
    email: String,
}

/// Who already signs in hears about the new address at the old one, after asking.
pub(super) async fn email(
    State(a): St,
    h: HeaderMap,
    Path(id): Path<u64>,
    body: Bytes,
) -> Response {
    let s = tor!(a, h, true, Some("benutzer.verwalten"));
    bestaetigt!(a, s, "Sie ändern die Anmelde-Adresse einer Person.");
    let w: Address = koerper!(body);
    let st = a.o.store.fuer(s.mandant);
    let by = Some(s.benutzer.id);
    let target = format!("{id}:{}", w.email.trim());
    let (person, new) = match people::check_email(&st, id, &w.email, by).await {
        Ok(x) => x,
        Err(e) => {
            // Second click after the first one already saved the address.
            if let Some(r) =
                a.mail_clicks
                    .repeated(&h, s.benutzer.id, s.mandant, "adresse", &target)
            {
                return r;
            }
            return store_fehler("Change sign-in address", e);
        }
    };
    let mut mail = None;
    if person.set_up
        && !person.blocked
        && let Some(ms) = konto_mailserver(&a, id).await
    {
        let prompt_subject =
            crate::verwaltung::address_changed_subject(&a.o.store, &ms.absender_name).await;
        let click = mail_prompt!(
            a,
            s,
            h,
            "adresse",
            target,
            MailPrompt {
                kind: "Hinweis",
                content: format!("Ein Hinweis an die bisherige Adresse, dass ab jetzt {new} gilt."),
                to: person.email.clone(),
                subject: prompt_subject,
                sender: MailPrompt::sender_of(&ms),
                valid_for: None,
                note: None,
                button: "Speichern und E-Mail senden",
            }
        );
        mail = Some((click, ms));
    }
    match people::set_email(&st, id, &new, by, "web", (a.o.clock)()).await {
        Ok(before) => {
            let sent = mail.is_some();
            if let Some((click, ms)) = mail {
                click.done();
                let m =
                    address_changed_mail(&a.o.store, &ms.absender_name, &before.email, &new).await;
                a.outbox.send("Notice to the old sign-in address", ms, m);
            }
            ok(json!({"result": "saved", "mail": sent}))
        }
        Err(e) => store_fehler("Change sign-in address", e),
    }
}

#[derive(Deserialize)]
struct Level {
    level: StatisticsLevel,
}

pub(super) async fn statistics_level(
    State(a): St,
    h: HeaderMap,
    Path(id): Path<u64>,
    body: Bytes,
) -> Response {
    let s = tor!(a, h, true, Some("benutzer.verwalten"));
    let Ok(w) = serde_json::from_slice::<Level>(&body) else {
        return fehler(
            StatusCode::BAD_REQUEST,
            "Bitte „Einfach“ oder „Einfach und ausführlich“ wählen.",
        );
    };
    let st = a.o.store.fuer(s.mandant);
    let by = Some(s.benutzer.id);
    match people::set_statistics_level(&st, id, w.level, by, "web", (a.o.clock)()).await {
        Ok(()) => ok(json!({"result": "saved"})),
        Err(e) => store_fehler("save the statistics level", e),
    }
}

pub(super) async fn sign_out(State(a): St, h: HeaderMap, Path(id): Path<u64>) -> Response {
    let s = tor!(a, h, true, Some("benutzer.verwalten"));
    bestaetigt!(a, s, "Sie melden eine Person von allen Geräten ab.");
    let st = a.o.store.fuer(s.mandant);
    match people::sign_out(&st, id, Some(s.benutzer.id), "web", (a.o.clock)()).await {
        Ok(()) => ok(json!({"result": "signed_out"})),
        Err(e) => store_fehler("Unsubscribe person", e),
    }
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Switch {
    on: bool,
}

pub(super) async fn manages_all(
    State(a): St,
    h: HeaderMap,
    Path(id): Path<u64>,
    body: Bytes,
) -> Response {
    let s = match superadmin(&a, &h, true).await {
        Ok(s) => s,
        Err(r) => return r,
    };
    bestaetigt!(a, s, "Sie ändern, wer alle Newsletter verwaltet.");
    let w: Switch = koerper!(body);
    let st = a.o.store.fuer(s.mandant);
    let by = Some(s.benutzer.id);
    match people::set_manages_all(&st, id, w.on, by, "web", (a.o.clock)()).await {
        Ok(()) => ok(json!({"result": "saved"})),
        Err(e) => store_fehler("change right for all newsletters", e),
    }
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Wish {
    action: String,
    customer: u64,
    group: u64,
    roles: Vec<String>,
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
        "Sie ändern, bei welchen Newslettern eine Person Zugang hat."
    );
    let w: Wish = koerper!(body);
    let (customer, roles) = (w.customer, w.roles);
    let action = match w.action.as_str() {
        "add" => Action::Add { customer, roles },
        "roles" => Action::Roles { customer, roles },
        "remove" => Action::Remove {
            customer,
            block: w.block,
        },
        "group_roles" => Action::GroupRoles {
            group: w.group,
            roles,
        },
        "unlock" => Action::Unlock,
        _ => return fehler(StatusCode::BAD_REQUEST, "Die Anfrage ist ungültig."),
    };
    // As when connecting an account: who newly gets access is told by mail, after asking.
    let mut mail = None;
    if let Action::Add { customer, .. } = &action {
        let p = match people::overview(&a.o.store, id).await {
            Ok(p) => p,
            Err(e) => return store_fehler("Read person", e),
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
                    Err(e) => return failure("Read mail server", e),
                };
                if let Some(ms) = ms {
                    let click = mail_prompt!(
                        a,
                        s,
                        h,
                        "kunde",
                        target,
                        MailPrompt {
                            kind: "Hinweis",
                            content: format!(
                                "Ein Hinweis, dass die Person jetzt auch bei {} Zugang hat.",
                                k.name
                            ),
                            to: p.email.clone(),
                            subject: zugang_betreff(&ms.absender_name),
                            sender: MailPrompt::sender_of(&ms),
                            valid_for: None,
                            note: Some("Kein neuer Link; angemeldet wird wie bisher.".into()),
                            button: "Speichern und E-Mail senden",
                        }
                    );
                    let st = a.o.store.fuer(k.id);
                    let m = zugang_mail(&st, &ms.absender_name, &p.email, &a.o.public_url).await;
                    mail = Some((click, ms, m));
                }
            }
            None => {
                if let Some(r) =
                    a.mail_clicks
                        .repeated(&h, s.benutzer.id, s.mandant, "kunde", &target)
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
                click.done();
                a.outbox.send("Invitation", ms, m);
            }
            ok(json!({"result": "saved", "mail": sent}))
        }
        Ok(people::Outcome::Blocked) => ok(json!({"result": "blocked", "mail": false})),
        Ok(people::Outcome::LastCustomer(t)) => api(
            StatusCode::CONFLICT,
            json!({"fehler": t, "last_customer": true}),
        ),
        Err(e) => store_fehler("change newsletters of person", e),
    }
}
