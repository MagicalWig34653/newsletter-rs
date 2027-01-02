//! Page „Medien“ (docs/konzept/media.md): upload, description, replace, restore, delete. Viewing needs
//! `versand.lesen`, every change `versand.bearbeiten`; the rules are those of the MCP tools (`crate::media`).

use super::{fehler, koerper, log, ok, tor};
use crate::benutzer::Sitzung;
use crate::media::{Medium, Refusal};
use crate::store::Store;
use crate::web::{App, St, api, failure};
use axum::body::Bytes;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use base64::Engine;
use serde::Deserialize;
use serde_json::{Value, json};

/// A file of [`crate::media::MAX_UPLOAD`] as base64 inside JSON.
pub(super) const MAX_BODY: usize = 21 * 1024 * 1024;

#[derive(Deserialize, Default)]
#[serde(default)]
struct File {
    filename: String,
    /// The file, base64.
    data: String,
    alt_text: String,
    confirm: bool,
}

impl File {
    fn bytes(&self) -> Result<Vec<u8>, Response> {
        base64::engine::general_purpose::STANDARD
            .decode(&self.data)
            .map_err(|_| {
                fehler(
                    StatusCode::BAD_REQUEST,
                    "Die Datei ist nicht angekommen. Bitte noch einmal.",
                )
            })
    }
}

fn refusal(r: Refusal) -> Response {
    match r {
        Refusal::NotFound => fehler(StatusCode::NOT_FOUND, "Nicht gefunden."),
        Refusal::Invalid(t) => fehler(StatusCode::BAD_REQUEST, &t),
        Refusal::Confirm(uses) => api(
            StatusCode::CONFLICT,
            json!({
                "fehler": "Die Datei wird verwendet.",
                "confirm_needed": true,
                "used_in": uses.used_in,
                "hidden": uses.hidden,
                "logo": uses.logo,
                "symbol": uses.symbol,
                "link_preview": uses.link_preview,
            }),
        ),
        Refusal::Locked => fehler(StatusCode::FORBIDDEN, crate::media::LOCKED_MESSAGE),
        Refusal::Database(e) => failure("media", e),
    }
}

/// The customer's store and address, for the links of its media.
async fn customer(a: &App, s: &Sitzung) -> Result<(Store, String, bool), Response> {
    let st = a.o.store.fuer(s.mandant);
    let c = st.customer().await.map_err(|e| failure("customer", e))?;
    let own = c.link_url.is_some();
    Ok((st, c.base_url(&a.o.public_url), own))
}

fn one(a: &App, basis: &str, m: &Medium) -> Value {
    m.describe(&a.o.public_url, basis)
}

pub(super) async fn list(State(a): St, h: HeaderMap) -> Response {
    // nl-frei: customer right `versand.lesen`, media belong to the customer and not to one newsletter
    let s = tor!(a, h, false, Some("versand.lesen"));
    let (st, basis, own_address) = match customer(&a, &s).await {
        Ok(v) => v,
        Err(r) => return r,
    };
    let (media, storage, uses, appearance, fetches) = match tokio::try_join!(
        st.media(),
        st.media_storage_use(),
        st.media_use_counts(),
        st.media_appearance_uses(),
        st.media_fetch_totals()
    ) {
        Ok(v) => v,
        Err(e) => return failure("media", e),
    };
    ok(json!({
        "media": media
            .iter()
            .map(|m| {
                let mut v = one(&a, &basis, m);
                v["uses"] = json!(uses.get(&m.id).copied().unwrap_or(0));
                v["fetches_total"] = json!(fetches.get(&m.id).copied().unwrap_or(0));
                let (logo, symbol, link_preview) =
                    appearance.get(&m.id).copied().unwrap_or_default();
                v["logo"] = json!(logo);
                v["symbol"] = json!(symbol);
                v["link_preview"] = json!(link_preview);
                v
            })
            .collect::<Vec<_>>(),
        "used_bytes": storage.used_bytes,
        "storage_limit_bytes": storage.limit_bytes,
        "own_address": own_address,
        "can_edit": s.zugriff.has("versand.bearbeiten"),
    }))
}

/// One medium with the newsletters that show it.
async fn with_uses(a: &App, s: &Sitzung, id: u64) -> Result<Value, Response> {
    let (st, basis, own_address) = customer(a, s).await?;
    let m = st.medium(id).await.map_err(refusal)?;
    let uses = st
        .media_uses(&m.token, &s.zugriff.scope("versand.lesen"))
        .await
        .map_err(|e| failure("media", e))?;
    let mut v = one(a, &basis, &m);
    v["used_in"] = json!(uses.used_in);
    v["hidden"] = json!(uses.hidden);
    v["logo"] = json!(uses.logo);
    v["symbol"] = json!(uses.symbol);
    v["link_preview"] = json!(uses.link_preview);
    v["in_sent"] = json!(uses.in_sent);
    v["own_address"] = json!(own_address);
    v["can_edit"] = json!(s.zugriff.has("versand.bearbeiten"));
    let beyond = st
        .media_uses(&m.token, &s.zugriff.scope("versand.bearbeiten"))
        .await
        .map_err(|e| failure("media", e))?;
    v["locked"] = json!(beyond.hidden > 0);
    v["fetches"] = st
        .media_fetches(m.id)
        .await
        .map_err(|e| failure("media", e))?
        .json();
    Ok(v)
}

pub(super) async fn detail(State(a): St, h: HeaderMap, Path(id): Path<u64>) -> Response {
    // nl-frei: customer right `versand.lesen`; `with_uses` filters the newsletter names by scope
    let s = tor!(a, h, false, Some("versand.lesen"));
    with_uses(&a, &s, id).await.map_or_else(|r| r, ok)
}

/// Logs the change and answers with the medium as it is now.
async fn done(a: &App, s: &Sitzung, action: &str, m: &Medium) -> Response {
    log(a, s, action, ("media", Some(m.id)), &m.filename).await;
    with_uses(a, s, m.id).await.map_or_else(|r| r, ok)
}

pub(super) async fn upload(State(a): St, h: HeaderMap, body: Bytes) -> Response {
    // nl-frei: customer right `versand.bearbeiten`, a new medium is in no newsletter yet
    let s = tor!(a, h, true, Some("versand.bearbeiten"));
    let f: File = koerper!(body);
    let data = match f.bytes() {
        Ok(d) => d,
        Err(r) => return r,
    };
    let st = a.o.store.fuer(s.mandant);
    match st
        .add_medium(&f.filename, data, &f.alt_text, (a.o.clock)())
        .await
    {
        Ok(m) => done(&a, &s, "media.upload", &m).await,
        Err(r) => refusal(r),
    }
}

pub(super) async fn describe(
    State(a): St,
    h: HeaderMap,
    Path(id): Path<u64>,
    body: Bytes,
) -> Response {
    // nl-frei: customer right `versand.bearbeiten`, the description changes no written newsletter
    let s = tor!(a, h, true, Some("versand.bearbeiten"));
    let f: File = koerper!(body);
    match a
        .o
        .store
        .fuer(s.mandant)
        .describe_medium(id, &f.alt_text)
        .await
    {
        Ok(m) => done(&a, &s, "media.alt_text", &m).await,
        Err(r) => refusal(r),
    }
}

pub(super) async fn replace(
    State(a): St,
    h: HeaderMap,
    Path(id): Path<u64>,
    body: Bytes,
) -> Response {
    let s = tor!(a, h, true, Some("versand.bearbeiten"));
    let f: File = koerper!(body);
    let data = match f.bytes() {
        Ok(d) => d,
        Err(r) => return r,
    };
    let edit = s.zugriff.scope("versand.bearbeiten");
    let st = a.o.store.fuer(s.mandant);
    match st
        .replace_medium(id, data, f.confirm, &edit, (a.o.clock)())
        .await
    {
        Ok(m) => done(&a, &s, "media.replace", &m).await,
        Err(r) => refusal(r),
    }
}

pub(super) async fn restore(State(a): St, h: HeaderMap, Path(id): Path<u64>) -> Response {
    let s = tor!(a, h, true, Some("versand.bearbeiten"));
    match a
        .o
        .store
        .fuer(s.mandant)
        .restore_medium(id, &s.zugriff.scope("versand.bearbeiten"), (a.o.clock)())
        .await
    {
        Ok(m) => done(&a, &s, "media.restore", &m).await,
        Err(r) => refusal(r),
    }
}

pub(super) async fn delete(
    State(a): St,
    h: HeaderMap,
    Path(id): Path<u64>,
    body: Bytes,
) -> Response {
    let s = tor!(a, h, true, Some("versand.bearbeiten"));
    let f: File = koerper!(body);
    let edit = s.zugriff.scope("versand.bearbeiten");
    match a
        .o
        .store
        .fuer(s.mandant)
        .delete_medium(id, f.confirm, &edit)
        .await
    {
        Ok(m) => {
            log(&a, &s, "media.delete", ("media", Some(m.id)), &m.filename).await;
            ok(json!({}))
        }
        Err(r) => refusal(r),
    }
}
