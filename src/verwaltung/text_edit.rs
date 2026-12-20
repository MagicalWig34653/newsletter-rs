//! "Text ändern" in the draft view (card 51A9F673). Both calls only compute: the page saves the result like any
//! other change (automatic save with its version check, a new test mail afterwards).
//!
//! `open` marks the mail and keeps it as a preview of the person; `/verwaltung/text-edit/{token}` serves it for a
//! frame the page may reach into (same origin, still no scripts). `apply` writes the changed places back.

use super::{fehler, koerper, ok, stored_preview, tor, vorschau_merken};
use crate::text_edit::{self, Changes};
use crate::web::St;
use axum::body::Bytes;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{Html, IntoResponse, Response};
use serde::Deserialize;
use serde_json::json;

/// Like the preview, but without `sandbox`: the page reads what was typed. Scripts stay off (`default-src`).
const CSP: &str = "default-src 'none'; style-src 'unsafe-inline'; img-src https:; font-src https:; \
                   form-action 'none'; base-uri 'none'; frame-ancestors 'self'";

const NO_HTML: &str = "Diese Mail hat keine HTML-Fassung. Den Text ändern Sie im Feld „Text“.";

#[derive(Deserialize, Default)]
#[serde(default)]
struct Open {
    html: String,
}

pub(super) async fn open(State(a): St, h: HeaderMap, body: Bytes) -> Response {
    let s = tor!(a, h, true, Some("versand.bearbeiten"));
    let b: Open = koerper!(body);
    if b.html.trim().is_empty() {
        return fehler(StatusCode::UNPROCESSABLE_ENTITY, NO_HTML);
    }
    let marked = text_edit::annotate(&b.html);
    let token = match vorschau_merken(&a.o.store, s.benutzer.id, &marked, (a.o.clock)()).await {
        Ok(t) => t,
        Err(e) => return super::failure("Text ändern vorbereiten", e),
    };
    let places = text_edit::read(&b.html);
    ok(json!({
        "url": format!("/verwaltung/text-edit/{token}"),
        "texts": places.texts.iter().map(|r| text_edit::text_of(&b.html, r)).collect::<Vec<_>>(),
        "links": places.links.iter().map(|l| text_edit::text_of(&b.html, &l.value)).collect::<Vec<_>>(),
    }))
}

pub(super) async fn page(State(a): St, h: HeaderMap, Path(token): Path<String>) -> Response {
    let html = match stored_preview(&a, &h, &token).await {
        Ok(h) => h,
        Err(r) => return r,
    };
    if !html.starts_with(text_edit::MARKER) {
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

#[derive(Deserialize, Default)]
#[serde(default)]
struct Apply {
    /// The HTML as it was when "Text ändern" opened; the changes count from there.
    html: String,
    /// The text version as it is now (the person may have changed it meanwhile).
    text: String,
    #[serde(flatten)]
    changes: Changes,
    /// Passages typed since the last call, for the text version: what stands there now and what replaces it.
    text_sync: Vec<Sync>,
}

#[derive(Deserialize)]
struct Sync {
    index: usize,
    old: String,
    new: String,
}

pub(super) async fn apply(State(a): St, h: HeaderMap, body: Bytes) -> Response {
    tor!(a, h, true, Some("versand.bearbeiten"));
    let b: Apply = koerper!(body);
    if b.html.trim().is_empty() {
        return fehler(StatusCode::UNPROCESSABLE_ENTITY, NO_HTML);
    }
    let html = match text_edit::apply(&b.html, &b.changes) {
        Ok(h) => h,
        Err(t) => return fehler(StatusCode::UNPROCESSABLE_ENTITY, &t),
    };
    // The text version follows each passage it contains word for word; the page names the others.
    let mut text = b.text;
    let mut unchanged = vec![];
    for s in &b.text_sync {
        if s.old.trim() == s.new.trim() {
            continue;
        }
        match text_edit::replace_in_text(&text, &s.old, &s.new) {
            Some(t) => text = t,
            None => unchanged.push(s.index),
        }
    }
    ok(json!({"html": html, "text": text, "text_unchanged": unchanged}))
}
