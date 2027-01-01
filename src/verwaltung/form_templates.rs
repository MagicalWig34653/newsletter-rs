//! HTML of the sign-up forms (card 656D40E8): template of the newsletter (`newsletter` in the address) or the own HTML
//! of a form (its number). Looking needs `kontakte.lesen` like the page „Formulare“, changing the own right
//! `forms.edit_html`; what reaches the websites also a fresh passkey check. The work is done in `form_templates`,
//! which the MCP tools use too.

use super::{bestaetigt, fehler, koerper, log, ok, stored_html, tor, vorschau_merken};
use crate::form_look::TOO_OFTEN;
use crate::form_templates::{
    CONFLICT, Error, PREVIEW_MARKER, PreviewState, Templates, Wanted, sentences,
};
use crate::web::{App, St, api, failure};
use axum::body::Bytes;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{Html, IntoResponse, Response};
use serde::Deserialize;
use serde_json::json;

const READ: &str = "kontakte.lesen";
const EDIT: &str = crate::benutzer::EDIT_FORM_HTML;

/// Like the mail preview, but of the same origin, so the page can read how tall the form is. No script, no target, and
/// no link leaves the frame; the document narrows pictures and fonts to the newsletter's website.
const CSP: &str = "default-src 'none'; style-src 'unsafe-inline'; img-src data: http: https:; font-src data: http: https:; \
                   form-action 'none'; base-uri 'none'; frame-ancestors 'self'; sandbox allow-same-origin";

/// The HTML of a form (`form_html::MAX_LEN` characters) as JSON.
pub(super) const MAX_BODY: usize = 128 * 1024;

fn problem(what: &str, e: Error) -> Response {
    match e {
        Error::NotFound => fehler(StatusCode::NOT_FOUND, "Dieses Formular gibt es nicht."),
        Error::Invalid(problems) => api(
            StatusCode::UNPROCESSABLE_ENTITY,
            json!({"fehler": sentences(&problems), "field": "html", "problems": problems}),
        ),
        Error::Input(text) => api(
            StatusCode::UNPROCESSABLE_ENTITY,
            json!({"fehler": text, "field": "url"}),
        ),
        Error::State(text) => fehler(StatusCode::CONFLICT, &text),
        Error::Conflict => api(
            StatusCode::CONFLICT,
            json!({"fehler": CONFLICT, "conflict": true}),
        ),
        Error::Store(e) => failure(what, e),
    }
}

/// `newsletter` or the number of a form.
fn target(key: &str) -> Result<Option<u64>, Response> {
    if key == "newsletter" {
        return Ok(None);
    }
    key.parse()
        .map(Some)
        .map_err(|_| fehler(StatusCode::NOT_FOUND, "Dieses Formular gibt es nicht."))
}

macro_rules! target {
    ($key:expr) => {
        match target(&$key) {
            Ok(t) => t,
            Err(r) => return r,
        }
    };
}

fn object(form: Option<u64>, newsletter: u64) -> (&'static str, Option<u64>) {
    match form {
        Some(id) => ("form", Some(id)),
        None => ("mandant", Some(newsletter)),
    }
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Body {
    html: Option<String>,
    /// What the editor loaded; a newer change by someone else is refused.
    revision: Option<String>,
    version: u64,
    url: String,
    /// The form in which the newsletter's template is looked at.
    form: Option<u64>,
    state: PreviewState,
}

async fn state(templates: &Templates<'_>, form: Option<u64>) -> Response {
    match templates.read(form).await {
        Ok(v) => ok(v),
        Err(e) => problem("Read form template", e),
    }
}

pub(super) async fn read(State(a): St, h: HeaderMap, Path(key): Path<String>) -> Response {
    let s = tor!(a, h, false, Some(READ));
    let form = target!(key);
    let store = a.o.store.fuer(s.mandant);
    state(&Templates { store: &store }, form).await
}

pub(super) async fn save(
    State(a): St,
    h: HeaderMap,
    Path(key): Path<String>,
    body: Bytes,
) -> Response {
    let s = tor!(a, h, true, Some(EDIT));
    let form = target!(key);
    let b: Body = koerper!(body);
    // Forgotten in the request is not the same as emptied by the person.
    let Some(html) = b.html else {
        return fehler(StatusCode::UNPROCESSABLE_ENTITY, "Das HTML fehlt.");
    };
    let store = a.o.store.fuer(s.mandant);
    let templates = Templates { store: &store };
    match templates
        .save_draft(
            form,
            &html,
            b.revision.as_deref(),
            &s.benutzer.name,
            (a.o.clock)(),
        )
        .await
    {
        Ok(started) => {
            // It saves by itself while typing: one line per draft and person, not per pause.
            if started {
                log(&a, &s, "form_template.draft", object(form, s.mandant), "").await;
            }
            state(&templates, form).await
        }
        Err(e) => problem("Save form template", e),
    }
}

pub(super) async fn discard(
    State(a): St,
    h: HeaderMap,
    Path(key): Path<String>,
    body: Bytes,
) -> Response {
    let s = tor!(a, h, true, Some(EDIT));
    let form = target!(key);
    let b: Body = koerper!(body);
    let store = a.o.store.fuer(s.mandant);
    let templates = Templates { store: &store };
    match templates.discard_draft(form, b.revision.as_deref()).await {
        Ok(()) => {
            log(&a, &s, "form_template.discard", object(form, s.mandant), "").await;
            state(&templates, form).await
        }
        Err(e) => problem("Discard form template draft", e),
    }
}

pub(super) async fn publish(
    State(a): St,
    h: HeaderMap,
    Path(key): Path<String>,
    body: Bytes,
) -> Response {
    let s = tor!(a, h, true, Some(EDIT));
    let form = target!(key);
    bestaetigt!(a, s, "Sie veröffentlichen das HTML Ihrer Formulare.");
    let b: Body = koerper!(body);
    let store = a.o.store.fuer(s.mandant);
    let templates = Templates { store: &store };
    match templates
        .publish(
            form,
            b.revision.as_deref().unwrap_or_default(),
            &s.benutzer.name,
            (a.o.clock)(),
        )
        .await
    {
        Ok(()) => {
            log(&a, &s, "form_template.publish", object(form, s.mandant), "").await;
            state(&templates, form).await
        }
        Err(e) => problem("Publish form template", e),
    }
}

pub(super) async fn restore(
    State(a): St,
    h: HeaderMap,
    Path(key): Path<String>,
    body: Bytes,
) -> Response {
    let s = tor!(a, h, true, Some(EDIT));
    let form = target!(key);
    let b: Body = koerper!(body);
    let store = a.o.store.fuer(s.mandant);
    let templates = Templates { store: &store };
    match templates
        .restore(
            form,
            b.version,
            b.revision.as_deref(),
            &s.benutzer.name,
            (a.o.clock)(),
        )
        .await
    {
        Ok(()) => {
            log(&a, &s, "form_template.restore", object(form, s.mandant), "").await;
            state(&templates, form).await
        }
        Err(e) => problem("Restore form template", e),
    }
}

pub(super) async fn use_newsletter(
    State(a): St,
    h: HeaderMap,
    Path(key): Path<String>,
    body: Bytes,
) -> Response {
    let s = tor!(a, h, true, Some(EDIT));
    let Some(form) = target!(key) else {
        return fehler(StatusCode::NOT_FOUND, "Dieses Formular gibt es nicht.");
    };
    bestaetigt!(a, s, "Sie ändern das HTML eines Formulars.");
    let b: Body = koerper!(body);
    let store = a.o.store.fuer(s.mandant);
    let templates = Templates { store: &store };
    match templates
        .use_newsletter_template(form, b.revision.as_deref().unwrap_or_default())
        .await
    {
        Ok(()) => {
            log(
                &a,
                &s,
                "form_template.use_newsletter",
                ("form", Some(form)),
                "",
            )
            .await;
            state(&templates, Some(form)).await
        }
        Err(e) => problem("Use newsletter template", e),
    }
}

pub(super) async fn look(State(a): St, h: HeaderMap, body: Bytes) -> Response {
    let s = tor!(a, h, true, Some(EDIT));
    let b: Body = koerper!(body);
    let now = (a.o.clock)();
    if !a.o.installation.may_load_look(Some(s.benutzer.id), now) {
        return fehler(StatusCode::TOO_MANY_REQUESTS, TOO_OFTEN);
    }
    let store = a.o.store.fuer(s.mandant);
    let templates = Templates { store: &store };
    match templates.load_look(&b.url, local(&a), now).await {
        Ok(v) => {
            let host = v["host"].as_str().unwrap_or_default().to_string();
            log(
                &a,
                &s,
                "form_template.look",
                ("mandant", Some(s.mandant)),
                &host,
            )
            .await;
            ok(v)
        }
        Err(e) => problem("Load website look", e),
    }
}

/// Only the test hook of the E2E build reads pages of this machine; the operator's approval for internal mail
/// servers does not count here.
fn local(a: &App) -> bool {
    matches!(
        a.o.installation.link_check_target(),
        crate::link_address::CheckTarget::Local(_)
    )
}

/// The form with HTML that is not saved, for the frame next to the editor. Sends nothing and changes nothing.
pub(super) async fn preview(
    State(a): St,
    h: HeaderMap,
    Path(key): Path<String>,
    body: Bytes,
) -> Response {
    let s = tor!(a, h, true, Some(READ));
    let form = target!(key);
    let b: Body = koerper!(body);
    let store = a.o.store.fuer(s.mandant);
    let templates = Templates { store: &store };
    let look = match templates.look().await {
        Ok(l) => l,
        Err(e) => return problem("Read website look", e),
    };
    let html = b.html.unwrap_or_default();
    let preview = match templates.preview(form, &html, b.state, look.as_ref()).await {
        Ok(p) => p,
        Err(e) => return problem("Preview form", e),
    };
    match vorschau_merken(&a.o.store, s.benutzer.id, &preview.document, (a.o.clock)()).await {
        Ok(token) => ok(json!({
            "url": format!("/admin/form-preview/{token}"),
            "problems": preview.problems,
        })),
        Err(e) => failure("Save preview", e),
    }
}

/// A link that shows the draft on the page of the website for an hour.
pub(super) async fn preview_link(
    State(a): St,
    h: HeaderMap,
    Path(key): Path<String>,
    body: Bytes,
) -> Response {
    let s = tor!(a, h, true, Some(READ));
    let form = target!(key);
    let b: Body = koerper!(body);
    let store = a.o.store.fuer(s.mandant);
    let wanted = Wanted {
        shown: b.form,
        page: Some(&b.url),
        local: local(&a),
        user: Some(s.benutzer.id),
        remember: s.zugriff.allows(EDIT, s.mandant),
    };
    match (Templates { store: &store })
        .preview_link(form, wanted, (a.o.clock)())
        .await
    {
        Ok(link) => {
            log(
                &a,
                &s,
                "form_template.link",
                object(form, s.mandant),
                &link.about,
            )
            .await;
            ok(json!(link))
        }
        Err(e) => problem("Create form preview link", e),
    }
}

pub(super) async fn page(State(a): St, h: HeaderMap, Path(token): Path<String>) -> Response {
    let html = match stored_html(&a, &h, &token).await {
        Ok(h) => h,
        Err(r) => return r,
    };
    if !html.starts_with(PREVIEW_MARKER) {
        return fehler(StatusCode::NOT_FOUND, "Nicht gefunden.");
    }
    let mut r = Html(html).into_response();
    let k = r.headers_mut();
    k.insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_static(CSP),
    );
    k.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    r
}
