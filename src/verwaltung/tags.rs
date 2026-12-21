//! Seite „Tags“ und Tags einer Person (Konzept Interessentenliste §4, §5). Keine eigenen Rechte.

use super::{fehler, koerper, kontakt_gate, log, ok, store_fehler, tor};
use crate::assignments::{Actor, Reason, Target};
use crate::store::StoreError;
use crate::tags::{Feldfehler, TagEingabe};
use crate::web::{St, api};
use axum::body::Bytes;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use serde::Deserialize;
use serde_json::json;

#[derive(Deserialize, Default)]
#[serde(default)]
struct Angaben {
    name: String,
    kennung: String,
    /// No longer taken: refused with a pointer to the page "Anmelde-Mails".
    mail_betreff: Option<String>,
    mail_text: Option<String>,
    bestaetigungsmail: Option<bool>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Zuordnung {
    tag_id: u64,
    newsletter_tag: bool,
    aktiv: bool,
    reason: String,
    all: bool,
}

fn feldfehler((feld, text): Feldfehler) -> Response {
    api(
        StatusCode::UNPROCESSABLE_ENTITY,
        json!({"fehler": text, "feld": feld}),
    )
}

fn eingabe(a: &Angaben) -> Result<TagEingabe, Response> {
    for (field, value) in [
        ("mail_betreff", &a.mail_betreff),
        ("mail_text", &a.mail_text),
    ] {
        if value.as_deref().is_some_and(|v| !v.trim().is_empty()) {
            return Err(feldfehler((field, crate::signup_mails::MOVED)));
        }
    }
    let mut e = crate::tags::eingabe(&a.name).map_err(feldfehler)?;
    e.bestaetigungsmail = a.bestaetigungsmail;
    Ok(e)
}

/// Protokoll: Name, dazu der Schalter, wenn er mitgeschickt wurde.
fn details(e: &TagEingabe) -> String {
    match e.bestaetigungsmail {
        Some(an) => format!("{}; {}", e.name, crate::newsletter::mail_wort(an)),
        None => e.name.clone(),
    }
}

/// Wie [`store_fehler`]; ein vergebener Name bzw. eine vergebene Kennung nennt dazu das Feld.
fn tag_fehler(was: &str, e: StoreError) -> Response {
    match e {
        StoreError::State(t) => {
            let feld = if t.contains("Kennung") {
                "kennung"
            } else {
                "name"
            };
            api(StatusCode::CONFLICT, json!({"fehler": t, "feld": feld}))
        }
        e => store_fehler(was, e),
    }
}

pub(super) async fn liste(State(a): St, h: HeaderMap) -> Response {
    let s = tor!(a, h, false, Some("kontakte.lesen"));
    match a
        .o
        .store
        .fuer(s.mandant)
        .tags(&s.zugriff.umfang("kontakte.lesen"))
        .await
    {
        Ok(l) => ok(json!(l)),
        Err(e) => store_fehler("Tags lesen", e),
    }
}

pub(super) async fn anlegen(State(a): St, h: HeaderMap, body: Bytes) -> Response {
    let s = tor!(a, h, true, Some("newsletter.verwalten"));
    let b: Angaben = koerper!(body);
    let e = match eingabe(&b) {
        Ok(e) => e,
        Err(r) => return r,
    };
    let kennung = b.kennung.trim();
    let kennung = (!kennung.is_empty()).then_some(kennung);
    if let Some(Err(f)) = kennung.map(crate::tags::kennung_pruefen) {
        return feldfehler(f);
    }
    match a.o.store.fuer(s.mandant).tag_anlegen(&e, kennung).await {
        Ok(id) => {
            log(&a, &s, "tag.anlegen", ("tag", Some(id)), &details(&e)).await;
            ok(json!({"id": id}))
        }
        Err(e) => tag_fehler("Tag anlegen", e),
    }
}

pub(super) async fn aendern(
    State(a): St,
    h: HeaderMap,
    Path(id): Path<u64>,
    body: Bytes,
) -> Response {
    let s = tor!(a, h, true, Some("newsletter.verwalten"));
    let b: Angaben = koerper!(body);
    let e = match eingabe(&b) {
        Ok(e) => e,
        Err(r) => return r,
    };
    match a.o.store.fuer(s.mandant).tag_aendern(id, &e).await {
        Ok(()) => {
            log(&a, &s, "tag.aendern", ("tag", Some(id)), &details(&e)).await;
            ok(json!({"id": id}))
        }
        Err(e) => tag_fehler("Tag ändern", e),
    }
}

pub(super) async fn loeschen(State(a): St, h: HeaderMap, Path(id): Path<u64>) -> Response {
    let s = tor!(a, h, true, Some("newsletter.verwalten"));
    let st = a.o.store.fuer(s.mandant);
    let weg = async {
        let tag = st.tag(id).await?;
        st.tag_loeschen(id).await?;
        Ok::<_, StoreError>(tag.name)
    };
    match weg.await {
        Ok(name) => {
            log(&a, &s, "tag.loeschen", ("tag", Some(id)), &name).await;
            ok(json!({"ergebnis": "geloescht"}))
        }
        Err(e) => tag_fehler("Tag löschen", e),
    }
}

/// Removes a tag at one address. Assigning goes through `tag-assignments`, which asks for the way.
pub(super) async fn setzen(
    State(a): St,
    h: HeaderMap,
    Path(id): Path<u64>,
    body: Bytes,
) -> Response {
    let s = tor!(a, h, true, Some("kontakte.aendern"));
    let b: Zuordnung = koerper!(body);
    if b.aktiv {
        return fehler(
            StatusCode::UNPROCESSABLE_ENTITY,
            "Bitte über „Tag setzen“ mit der Wahl mit oder ohne Bestätigung.",
        );
    }
    let (target, reason) = match (b.newsletter_tag, b.reason.as_str()) {
        (true, "wrong") => (Target::Newsletter, Reason::Wrong),
        (true, "unwanted") => (Target::Newsletter, Reason::Unwanted),
        (true, _) => {
            return fehler(StatusCode::UNPROCESSABLE_ENTITY, "Bitte den Grund wählen.");
        }
        (false, _) if b.tag_id != 0 => (Target::Tag(b.tag_id), Reason::Wrong),
        (false, _) => return fehler(StatusCode::UNPROCESSABLE_ENTITY, "Bitte einen Tag wählen."),
    };
    let right = if reason == Reason::Unwanted {
        "kontakte.abmelden"
    } else {
        "kontakte.aendern"
    };
    if let Err(r) = super::assignments::target_gate(&a, &s, target, right).await {
        return r;
    }
    if let Err(r) = kontakt_gate(&a, &s, id, &s.zugriff.umfang(right)).await {
        return r;
    }
    let actor = Actor {
        user: Some(s.benutzer.id),
        channel: "verwaltung",
    };
    match a
        .o
        .store
        .fuer(s.mandant)
        .unassign(target, reason, b.all, id, actor, (a.o.clock)())
        .await
    {
        Ok(_) => ok(json!({"ergebnis": "gespeichert"})),
        Err(e) => store_fehler("Tag entfernen", e),
    }
}
