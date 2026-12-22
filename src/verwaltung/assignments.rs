//! Assigning tags to addresses from the recipient list and the detail page: preview, assign, failed mails.

use super::{ContactFilter, fehler, filter_sql, koerper, ok, store_fehler, tor};
use crate::assignments::{Actor, Confirmation, Target};
use crate::benutzer::Sitzung;
use crate::rechte::Umfang;
use crate::store::{Store, StoreError};
use crate::web::{App, St, failure};
use axum::body::Bytes;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use serde::Deserialize;
use serde_json::{Value, json};

const RIGHT: &str = "kontakte.aendern";
use crate::benutzer::RESUBSCRIBE_UNCONFIRMED;

#[derive(Deserialize, Default)]
#[serde(default)]
struct TargetBody {
    tag_id: u64,
    newsletter: bool,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Body {
    target: TargetBody,
    confirmation: String,
    contacts: Vec<u64>,
    /// All hits of this filter of the list instead of single ids.
    filter: Option<ContactFilter>,
}

/// The newsletter tag needs the right for that newsletter, every other tag (and groups) for all newsletters.
pub(super) async fn target_gate(
    a: &App,
    s: &Sitzung,
    target: Target,
    right: &str,
) -> Result<(), Response> {
    let scope = s.zugriff.umfang(right);
    let allowed = match target {
        Target::Tag(_) => scope == Umfang::Alle,
        Target::Newsletter => match a.o.store.fuer(s.mandant).newsletter_target().await {
            Ok(Some((id, _))) => scope.enthaelt(id),
            Ok(None) => false,
            Err(e) => return Err(store_fehler("Newsletter lesen", e)),
        },
    };
    if allowed {
        Ok(())
    } else {
        Err(fehler(
            StatusCode::FORBIDDEN,
            "Dafür fehlt Ihnen das Recht, Adressen dieses Newsletters zu ändern.",
        ))
    }
}

/// The ticked addresses, or all hits of the list's filter, as far as `right` reaches; ids out of reach drop out.
pub(super) async fn selected(
    st: &Store,
    s: &Sitzung,
    right: &str,
    contacts: &[u64],
    filter: Option<&ContactFilter>,
) -> Result<Vec<u64>, Response> {
    let scope = s.zugriff.umfang(right);
    let Some(filter) = filter else {
        return st
            .contacts_in_scope(contacts, &scope.kontakte("c"))
            .await
            .map_err(|e| store_fehler("Empfänger lesen", e));
    };
    let filter = filter
        .with_campaign(st, &s.zugriff.umfang("versand.lesen"))
        .await?;
    let (wo, pattern) = filter_sql(&filter, s.mandant, &scope)?;
    let q = format!("SELECT c.id FROM contacts c WHERE {wo}");
    let mut query = sqlx::query_scalar::<_, u64>(sqlx::AssertSqlSafe(q));
    if let Some(p) = pattern {
        query = query.bind(p);
    }
    query
        .fetch_all(st.pool())
        .await
        .map_err(|e| failure("Empfänger lesen", e))
}

async fn run(a: St, h: HeaderMap, body: Bytes, dry_run: bool) -> Response {
    let State(a) = a;
    let s = tor!(a, h, true, Some(RIGHT));
    let b: Body = koerper!(body);
    let target = match (b.target.newsletter, b.target.tag_id) {
        (true, 0) => Target::Newsletter,
        (false, id) if id != 0 => Target::Tag(id),
        _ => return fehler(StatusCode::UNPROCESSABLE_ENTITY, "Bitte einen Tag wählen."),
    };
    let confirmation = match b.confirmation.as_str() {
        "email" => Confirmation::Email,
        "none" => Confirmation::None,
        _ => {
            return fehler(
                StatusCode::UNPROCESSABLE_ENTITY,
                "Bitte wählen: mit Bestätigungs-Mail oder ohne Bestätigung.",
            );
        }
    };
    if let Err(r) = target_gate(&a, &s, target, RIGHT).await {
        return r;
    }
    if matches!(target, Target::Tag(_)) && confirmation == Confirmation::Email {
        return fehler(
            StatusCode::UNPROCESSABLE_ENTITY,
            crate::assignments::TAG_WITHOUT_MAIL,
        );
    }
    let st = a.o.store.fuer(s.mandant);
    let ids = match selected(&st, &s, RIGHT, &b.contacts, b.filter.as_ref()).await {
        Ok(ids) => ids,
        Err(r) => return r,
    };
    let actor = Actor {
        user: Some(s.benutzer.id),
        channel: "verwaltung",
    };
    let now = (a.o.clock)();
    // Mails leave only after the person saw how many (the dialog sends the header).
    if !dry_run && confirmation == Confirmation::Email && !confirmed_header(&h) {
        return fehler(
            StatusCode::PRECONDITION_REQUIRED,
            "Bitte bestätigen, dass Mails verschickt werden sollen.",
        );
    }
    match st
        .assign(target, confirmation, &ids, actor, dry_run, now)
        .await
    {
        Ok(o) => {
            let mut v = json!(o);
            v["skipped_text"] = o.skipped.text().into();
            ok(v)
        }
        Err(e) => store_fehler("Tag setzen", e),
    }
}

fn confirmed_header(h: &HeaderMap) -> bool {
    h.get("x-mail-bestaetigt")
        .is_some_and(|v| v.as_bytes() == b"ja")
}

/// Resubscribe: only the ticked addresses that unsubscribed; with a mail unless the person may do without.
async fn resubscribe_run(a: St, h: HeaderMap, body: Bytes, dry_run: bool) -> Response {
    let State(a) = a;
    let s = tor!(a, h, true, Some(RIGHT));
    let b: Body = koerper!(body);
    let confirmation = match b.confirmation.as_str() {
        "email" => Confirmation::Email,
        "none" => Confirmation::None,
        _ => {
            return fehler(
                StatusCode::UNPROCESSABLE_ENTITY,
                "Bitte wählen: mit Bestätigungs-Mail oder ohne Bestätigung.",
            );
        }
    };
    if confirmation == Confirmation::None && !s.zugriff.hat(RESUBSCRIBE_UNCONFIRMED) {
        return fehler(
            StatusCode::FORBIDDEN,
            "Ohne Bestätigung dürfen nur Personen mit dem Recht „Abgemeldete Adressen ohne Bestätigung wieder anmelden“. Bitte mit Bestätigungs-Mail anmelden.",
        );
    }
    // Several newsletters per customer are not supported yet; say so instead of claiming a missing right.
    match a.o.store.fuer(s.mandant).newsletter_target().await {
        Ok(Some(_)) => {}
        Ok(None) => {
            return fehler(
                StatusCode::CONFLICT,
                "Wieder anmelden geht noch nicht, weil es mehrere Newsletter gibt. Die Person kann sich über das Formular selbst wieder anmelden.",
            );
        }
        Err(e) => return store_fehler("Newsletter lesen", e),
    }
    if let Err(r) = target_gate(&a, &s, Target::Newsletter, RIGHT).await {
        return r;
    }
    if !dry_run && confirmation == Confirmation::Email && !confirmed_header(&h) {
        return fehler(
            StatusCode::PRECONDITION_REQUIRED,
            "Bitte bestätigen, dass Mails verschickt werden sollen.",
        );
    }
    let st = a.o.store.fuer(s.mandant);
    let ids = match selected(&st, &s, RIGHT, &b.contacts, b.filter.as_ref()).await {
        Ok(ids) => ids,
        Err(r) => return r,
    };
    let actor = Actor {
        user: Some(s.benutzer.id),
        channel: "verwaltung",
    };
    match st
        .resubscribe(confirmation, &ids, actor, dry_run, (a.o.clock)())
        .await
    {
        Ok(o) => {
            let mut v = json!(o);
            v["skipped_text"] = o.skipped.text().into();
            ok(v)
        }
        Err(StoreError::State(t)) => fehler(StatusCode::CONFLICT, &t),
        Err(e) => store_fehler("Wieder anmelden", e),
    }
}

pub(super) async fn resubscribe_preview(a: St, h: HeaderMap, body: Bytes) -> Response {
    resubscribe_run(a, h, body, true).await
}

pub(super) async fn resubscribe(a: St, h: HeaderMap, body: Bytes) -> Response {
    resubscribe_run(a, h, body, false).await
}

pub(super) async fn preview(a: St, h: HeaderMap, body: Bytes) -> Response {
    run(a, h, body, true).await
}

pub(super) async fn assign(a: St, h: HeaderMap, body: Bytes) -> Response {
    run(a, h, body, false).await
}

/// What the caller may assign: the newsletter first, then the tags.
pub(super) async fn targets(State(a): St, h: HeaderMap) -> Response {
    let s = tor!(a, h, false, Some(RIGHT));
    let st = a.o.store.fuer(s.mandant);
    let scope = s.zugriff.umfang(RIGHT);
    let read = async {
        let mut out: Vec<Value> = vec![];
        if let Some((id, name)) = st.newsletter_target().await?
            && scope.enthaelt(id)
        {
            out.push(json!({"newsletter": true, "name": name}));
        }
        if scope == Umfang::Alle {
            for t in st.tags(&scope).await? {
                out.push(json!({"newsletter": false, "tag_id": t.id, "name": t.name}));
            }
        }
        Ok::<_, StoreError>(out)
    };
    match read.await {
        Ok(out) => ok(json!(out)),
        Err(e) => store_fehler("Tags lesen", e),
    }
}

async fn failed_list(st: &Store, s: &Sitzung) -> Result<Vec<Value>, StoreError> {
    let newsletter = st.newsletter_target().await?.map(|(_, n)| n);
    Ok(st
        .failed_confirmations(&s.zugriff.umfang(RIGHT).kontakte("c"))
        .await?
        .into_iter()
        .map(|f| {
            json!({"contact_id": f.contact_id, "email": f.email, "tag_id": f.tag_id,
                   "name": f.name.or_else(|| newsletter.clone()), "error": f.error})
        })
        .collect())
}

pub(super) async fn failed(State(a): St, h: HeaderMap) -> Response {
    let s = tor!(a, h, false, Some(RIGHT));
    match failed_list(&a.o.store.fuer(s.mandant), &s).await {
        Ok(l) => ok(json!(l)),
        Err(e) => store_fehler("Gescheiterte Mails lesen", e),
    }
}

/// Requests every failed confirmation mail again (the person confirmed it in the banner).
pub(super) async fn retry(State(a): St, h: HeaderMap) -> Response {
    let s = tor!(a, h, true, Some(RIGHT));
    if !confirmed_header(&h) {
        return fehler(
            StatusCode::PRECONDITION_REQUIRED,
            "Bitte bestätigen, dass Mails verschickt werden sollen.",
        );
    }
    let st = a.o.store.fuer(s.mandant);
    let actor = Actor {
        user: Some(s.benutzer.id),
        channel: "verwaltung",
    };
    let now = (a.o.clock)();
    let again = async {
        let list = st
            .failed_confirmations(&s.zugriff.umfang(RIGHT).kontakte("c"))
            .await?;
        let mut queued = 0;
        for f in list {
            // A tag has no confirmation any more: an old failed mail for one is only dropped.
            let target = match f.tag_id {
                0 => Target::Newsletter,
                id => Target::Tag(id),
            };
            if target_gate(&a, &s, target, RIGHT).await.is_err() {
                continue;
            }
            st.forget_confirmation(f.contact_id, f.tag_id).await?;
            if f.tag_id != 0 {
                continue;
            }
            match st
                .assign(
                    target,
                    Confirmation::Email,
                    &[f.contact_id],
                    actor,
                    false,
                    now,
                )
                .await
            {
                Ok(o) => queued += o.queued,
                Err(StoreError::NotFound) => {}
                Err(e) => return Err(e),
            }
        }
        Ok::<_, StoreError>(queued)
    };
    match again.await {
        Ok(queued) => ok(json!({"queued": queued})),
        Err(e) => store_fehler("Erneut senden", e),
    }
}
