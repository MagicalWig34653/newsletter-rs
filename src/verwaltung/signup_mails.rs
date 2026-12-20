//! Page "Anmelde-Mails" (card DD603CB1): confirmation and welcome mail per newsletter, confirmation mail per tag.
//! Right `newsletter.verwalten`, limited to the newsletters within it; the work is done in `signup_mails::service`,
//! which the MCP tools use too.

use super::{fehler, kein_mailserver, koerper, log, ok, store_fehler, tor};
use crate::benutzer::Sitzung;
use crate::signup_mails::service::{self, Ctx, Error};
use crate::signup_mails::{Kind, Scope, Template};
use crate::web::{App, St, api, failure};
use axum::body::Bytes;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use serde::Deserialize;
use serde_json::{Value, json};

const RIGHT: &str = "newsletter.verwalten";

async fn newsletters(a: &App, s: &Sitzung) -> Result<Vec<u64>, Response> {
    crate::rechte::newsletter_im_umfang(&a.o.store.fuer(s.mandant), &s.zugriff.umfang(RIGHT))
        .await
        .map(|l| l.into_iter().map(|(id, _, _)| id).collect())
        .map_err(|e| store_fehler("Newsletter lesen", e))
}

fn answer(what: &str, r: Result<Value, Error>) -> Response {
    match r {
        Ok(v) => ok(v),
        Err(Error::NotFound) => fehler(StatusCode::NOT_FOUND, "Diese Mail gibt es nicht."),
        Err(Error::Field(field, text)) => api(
            StatusCode::UNPROCESSABLE_ENTITY,
            json!({"fehler": text, "feld": field, "field": field}),
        ),
        Err(Error::State(text)) => fehler(StatusCode::CONFLICT, &text),
        Err(Error::NoMailServer) => kein_mailserver(),
        Err(Error::Send(text)) => fehler(StatusCode::BAD_GATEWAY, &text),
        Err(Error::Store(e)) => failure(what, e),
    }
}

fn parse(key: &str) -> Result<(Scope, Kind), Response> {
    service::parse_key(key)
        .ok_or_else(|| fehler(StatusCode::NOT_FOUND, "Diese Mail gibt es nicht."))
}

/// Sets up session, the person's newsletters and the mail from the address.
macro_rules! setup {
    ($a:expr, $h:expr, $write:expr, $key:expr) => {{
        let s = tor!($a, $h, $write, Some(RIGHT));
        let n = match newsletters(&$a, &s).await {
            Ok(n) => n,
            Err(r) => return r,
        };
        let target = match parse(&$key) {
            Ok(t) => t,
            Err(r) => return r,
        };
        (s, n, target)
    }};
}

fn object(scope: Scope) -> (&'static str, Option<u64>) {
    match scope {
        Scope::Newsletter(id) => ("newsletter", Some(id)),
        Scope::Tag(id) => ("tag", Some(id)),
    }
}

pub(super) async fn list(State(a): St, h: HeaderMap) -> Response {
    let s = tor!(a, h, false, Some(RIGHT));
    let n = match newsletters(&a, &s).await {
        Ok(n) => n,
        Err(r) => return r,
    };
    let store = a.o.store.fuer(s.mandant);
    let ctx = Ctx {
        store: &store,
        public_url: &a.o.public_url,
        newsletters: &n,
    };
    answer(
        "Anmelde-Mails lesen",
        service::list(&ctx).await.map(|l| json!({"mails": l})),
    )
}

pub(super) async fn read(State(a): St, h: HeaderMap, Path(key): Path<String>) -> Response {
    let (s, n, (scope, kind)) = setup!(a, h, false, key);
    let store = a.o.store.fuer(s.mandant);
    let ctx = Ctx {
        store: &store,
        public_url: &a.o.public_url,
        newsletters: &n,
    };
    answer("Anmelde-Mail lesen", service::read(&ctx, scope, kind).await)
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct SaveBody {
    subject: String,
    text: String,
    html: Option<String>,
}

pub(super) async fn save(
    State(a): St,
    h: HeaderMap,
    Path(key): Path<String>,
    body: Bytes,
) -> Response {
    let (s, n, (scope, kind)) = setup!(a, h, true, key);
    let b: SaveBody = koerper!(body);
    let store = a.o.store.fuer(s.mandant);
    let ctx = Ctx {
        store: &store,
        public_url: &a.o.public_url,
        newsletters: &n,
    };
    let t = Template {
        subject: b.subject,
        text: b.text,
        html: b.html,
    };
    let r = service::save(&ctx, scope, kind, t, &s.benutzer.name, (a.o.clock)()).await;
    if r.is_ok() {
        log(&a, &s, "signup_mail.save", object(scope), &key).await;
    }
    answer("Anmelde-Mail speichern", r)
}

pub(super) async fn test(State(a): St, h: HeaderMap, Path(key): Path<String>) -> Response {
    let (s, n, (scope, kind)) = setup!(a, h, true, key);
    let store = a.o.store.fuer(s.mandant);
    let ctx = Ctx {
        store: &store,
        public_url: &a.o.public_url,
        newsletters: &n,
    };
    let r = service::test(
        &ctx,
        &*a.o.mailer,
        scope,
        kind,
        &s.benutzer.email,
        (a.o.clock)(),
    )
    .await;
    if r.is_ok() {
        log(&a, &s, "signup_mail.test", object(scope), &key).await;
    }
    answer(
        "Test-Mail senden",
        r.map(|(mut v, subject)| {
            v["sent_to"] = json!(s.benutzer.email);
            v["sent_subject"] = json!(subject);
            v
        }),
    )
}

pub(super) async fn publish(State(a): St, h: HeaderMap, Path(key): Path<String>) -> Response {
    let (s, n, (scope, kind)) = setup!(a, h, true, key);
    let store = a.o.store.fuer(s.mandant);
    let ctx = Ctx {
        store: &store,
        public_url: &a.o.public_url,
        newsletters: &n,
    };
    let r = service::publish(&ctx, scope, kind, &s.benutzer.name, (a.o.clock)()).await;
    if r.is_ok() {
        log(&a, &s, "signup_mail.publish", object(scope), &key).await;
    }
    answer("Anmelde-Mail übernehmen", r)
}

pub(super) async fn reset(State(a): St, h: HeaderMap, Path(key): Path<String>) -> Response {
    let (s, n, (scope, kind)) = setup!(a, h, true, key);
    let store = a.o.store.fuer(s.mandant);
    let ctx = Ctx {
        store: &store,
        public_url: &a.o.public_url,
        newsletters: &n,
    };
    let r = service::reset(&ctx, scope, kind, (a.o.clock)()).await;
    if r.is_ok() {
        log(&a, &s, "signup_mail.reset", object(scope), &key).await;
    }
    answer("Anmelde-Mail zurücksetzen", r)
}

#[derive(Deserialize)]
#[serde(default)]
struct EnabledBody {
    enabled: bool,
}

impl Default for EnabledBody {
    fn default() -> Self {
        EnabledBody { enabled: true }
    }
}

pub(super) async fn enabled(
    State(a): St,
    h: HeaderMap,
    Path(key): Path<String>,
    body: Bytes,
) -> Response {
    let (s, n, (scope, kind)) = setup!(a, h, true, key);
    let b: EnabledBody = koerper!(body);
    let Scope::Newsletter(id) = scope else {
        return fehler(StatusCode::NOT_FOUND, "Diese Mail gibt es nicht.");
    };
    if kind != Kind::Welcome {
        return fehler(StatusCode::NOT_FOUND, "Diese Mail gibt es nicht.");
    }
    let store = a.o.store.fuer(s.mandant);
    let ctx = Ctx {
        store: &store,
        public_url: &a.o.public_url,
        newsletters: &n,
    };
    let r = service::enable(&ctx, id, b.enabled).await;
    if r.is_ok() {
        let what = if b.enabled { "an" } else { "aus" };
        log(
            &a,
            &s,
            "signup_mail.enabled",
            object(scope),
            &format!("{key}: {what}"),
        )
        .await;
    }
    answer("Willkommens-Mail schalten", r)
}
