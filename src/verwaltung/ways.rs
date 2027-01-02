//! Page "Formulare": opt-in ways per customer (card B21060E7). Same right as tags (`newsletter.verwalten` to
//! change, `kontakte.lesen` to view); the embed code comes with every way.

use super::{koerper, log, ok, store_fehler, tor};
use crate::store::StoreError;
use crate::ways::{FieldSource, Integration, Way, WayInput};
use crate::web::{St, api};
use axum::body::Bytes;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Deserialize, Default)]
#[serde(default)]
struct Body {
    name: String,
    tag_id: Option<u64>,
    bot_protection: Option<crate::ways::BotProtection>,
    turnstile: Option<bool>,
    turnstile_site_key: Option<String>,
    /// Pasted secret key; empty or missing keeps the saved one.
    turnstile_secret_key: Option<String>,
    integration: Option<Integration>,
    confirmation_mail: Option<bool>,
    /// Missing keeps the saved address, empty removes it.
    privacy_url: Option<String>,
    /// "system": the website asks for the fields; "website": they stand in the page.
    field_source: Option<crate::ways::FieldSource>,
    /// Texts of the form. Missing keeps the saved one, empty goes back to the program's.
    heading: Option<String>,
    button_label: Option<String>,
    consent_text: Option<String>,
    /// Free the new form for everyone right away, without the test.
    publish: bool,
}

fn input(a: &crate::web::App, b: Body) -> Result<WayInput, Response> {
    let e = WayInput {
        name: b.name,
        tag_id: b.tag_id,
        bot_protection: b.bot_protection,
        turnstile: b.turnstile,
        turnstile_site_key: b.turnstile_site_key,
        turnstile_secret: crate::ways::seal_secret(
            &a.o.schluessel,
            b.turnstile_secret_key.as_deref(),
        ),
        integration: b.integration,
        confirmation_mail: b.confirmation_mail,
        privacy_url: b.privacy_url,
        field_source: b.field_source,
        heading: b.heading,
        button_label: b.button_label,
        consent_text: b.consent_text,
    };
    crate::ways::check(&e).map_err(field_error)?;
    Ok(e)
}

fn field_error((field, text): (&str, &str)) -> Response {
    api(
        StatusCode::UNPROCESSABLE_ENTITY,
        json!({"fehler": text, "feld": field, "field": field}),
    )
}

fn way_error(what: &str, e: StoreError) -> Response {
    match e {
        StoreError::State(t) => {
            let choice = t == crate::ways::MISSING_WEBSITE || t == crate::ways::NEEDS_CHECK;
            let field = if choice {
                "bot_protection"
            } else if t.contains("PHP-Bibliothek") {
                "field_source"
            } else if t.contains("Tag") {
                "tag_id"
            } else if t.contains("Secret Key") {
                "turnstile_secret"
            } else {
                "name"
            };
            let status = if choice || field == "turnstile_secret" {
                StatusCode::UNPROCESSABLE_ENTITY
            } else {
                StatusCode::CONFLICT
            };
            api(status, json!({"fehler": t, "feld": field, "field": field}))
        }
        e => store_fehler(what, e),
    }
}

async fn forms_changed(a: &crate::web::App) {
    crate::signup_guard::forms_changed(&a.o.store, &a.o.public_url).await;
}

/// What the embed code of a newsletter's forms needs besides the form.
pub(crate) struct CodeContext {
    public_url: String,
    /// The sitekey of the signup protection for forms, if the customer switched it on.
    pub protection: Option<String>,
    /// The signup page, if it is on.
    signup: Option<String>,
    /// The newsletter's own words for what the forms show by themselves.
    words: crate::reader_messages::Own,
    /// Height of the published fields, for the forms that get them from here.
    heights: std::collections::HashMap<u64, (f64, f64)>,
}

pub(crate) async fn code_context(
    store: &crate::store::Store,
    public_url: &str,
) -> Result<CodeContext, StoreError> {
    let customer = store.customer().await?;
    let mut heights = std::collections::HashMap::new();
    for w in store.ways().await? {
        if w.field_source == FieldSource::System {
            heights.insert(w.id, crate::form_templates::height(store, &w).await?);
        }
    }
    Ok(CodeContext {
        heights,
        words: store.reader_messages().await?,
        public_url: public_url.to_string(),
        protection: crate::signup_guard::forms_sitekey(store, public_url, store.mandant()).await,
        signup: customer
            .signup_page
            .then(|| customer.signup_url(public_url)),
    })
}

/// A way with its embed code, as the UI and MCP show it.
pub(crate) fn way_with_snippet(context: &CodeContext, w: &Way) -> Value {
    let (public_url, protection) = (&context.public_url, context.protection.as_deref());
    let mut v = json!(w);
    v["snippet"] = json!(match w.field_source {
        FieldSource::System => {
            let height = context.heights.get(&w.id).copied().unwrap_or((22.0, 22.0));
            context.words.in_code(&crate::ways::system_snippet(
                public_url,
                w,
                context.signup.as_deref(),
                height,
            ))
        }
        FieldSource::Website => context
            .words
            .in_code(&crate::ways::snippet(public_url, w, protection)),
    });
    // As they stand now, also where nothing is entered.
    v["button_label"] = json!(w.button_text());
    v["consent_text"] = json!(w.consent_sentence());
    v["install_instructions"] = json!(crate::ways::install_instructions(w));
    v["install_note"] = json!(crate::ways::install_note(
        public_url,
        w,
        protection.is_some()
    ));
    v["status"] = json!(w.status());
    v["privacy_link"] = json!(w.privacy_link());
    v
}

pub(super) async fn list(State(a): St, h: HeaderMap) -> Response {
    let s = tor!(a, h, false, Some("kontakte.lesen"));
    let store = a.o.store.fuer(s.mandant);
    match (
        code_context(&store, &a.o.public_url).await,
        store.ways().await,
    ) {
        (Ok(context), Ok(l)) => ok(json!(
            l.iter()
                .map(|w| way_with_snippet(&context, w))
                .collect::<Vec<_>>()
        )),
        (Err(e), _) | (_, Err(e)) => store_fehler("List opt-in forms", e),
    }
}

pub(super) async fn create(State(a): St, h: HeaderMap, body: Bytes) -> Response {
    let s = tor!(a, h, true, Some("newsletter.verwalten"));
    let b: Body = koerper!(body);
    let publish = b.publish;
    let e = match input(&a, b) {
        Ok(e) => e,
        Err(r) => return r,
    };
    match a.o.store.fuer(s.mandant).way_create(&e).await {
        Ok(id) => {
            forms_changed(&a).await;
            log(&a, &s, "form.create", ("form", Some(id)), &e.name).await;
            if publish {
                if let Err(error) = a.o.store.fuer(s.mandant).way_publish(id).await {
                    return way_error("Publish opt-in form", error);
                }
                log(&a, &s, "form.publish", ("form", Some(id)), "").await;
            }
            ok(json!({"id": id}))
        }
        Err(e) => way_error("Create opt-in form", e),
    }
}

pub(super) async fn update(
    State(a): St,
    h: HeaderMap,
    Path(id): Path<u64>,
    body: Bytes,
) -> Response {
    let s = tor!(a, h, true, Some("newsletter.verwalten"));
    let b: Body = koerper!(body);
    let e = match input(&a, b) {
        Ok(e) => e,
        Err(r) => return r,
    };
    match a.o.store.fuer(s.mandant).way_update(id, &e).await {
        Ok(()) => {
            forms_changed(&a).await;
            log(&a, &s, "form.update", ("form", Some(id)), &e.name).await;
            ok(json!({"id": id}))
        }
        Err(e) => way_error("Update opt-in form", e),
    }
}

#[derive(Deserialize, Default)]
struct TestBody {
    email: String,
}

pub(super) async fn test(
    State(a): St,
    headers: HeaderMap,
    Path(id): Path<u64>,
    body: Bytes,
) -> Response {
    let session = tor!(a, headers, true, Some("newsletter.verwalten"));
    let body: TestBody = koerper!(body);
    let store = a.o.store.fuer(session.mandant);
    match store.way_test(id, &body.email, (a.o.clock)()).await {
        Ok(()) => {
            log(&a, &session, "form.test", ("form", Some(id)), "").await;
            ok(json!({}))
        }
        Err(StoreError::State(message)) => field_error(("email", &message)),
        Err(error) => store_fehler("Set opt-in form test address", error),
    }
}

pub(super) async fn publish(State(a): St, headers: HeaderMap, Path(id): Path<u64>) -> Response {
    let session = tor!(a, headers, true, Some("newsletter.verwalten"));
    match a.o.store.fuer(session.mandant).way_publish(id).await {
        Ok(()) => {
            log(&a, &session, "form.publish", ("form", Some(id)), "").await;
            ok(json!({}))
        }
        Err(StoreError::State(message)) => api(StatusCode::CONFLICT, json!({"fehler": message})),
        Err(error) => store_fehler("Publish opt-in form", error),
    }
}

pub(super) async fn delete(State(a): St, h: HeaderMap, Path(id): Path<u64>) -> Response {
    let s = tor!(a, h, true, Some("newsletter.verwalten"));
    let st = a.o.store.fuer(s.mandant);
    // The log keeps the name, the row is gone afterwards.
    let name = st
        .ways()
        .await
        .ok()
        .and_then(|l| l.into_iter().find(|w| w.id == id));
    match st.way_delete(id).await {
        Ok(()) => {
            let name = name.map(|w| w.name).unwrap_or_default();
            log(&a, &s, "form.delete", ("form", Some(id)), &name).await;
            ok(json!({"ergebnis": "geloescht"}))
        }
        Err(e) => way_error("Delete opt-in form", e),
    }
}
