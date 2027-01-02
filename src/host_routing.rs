//! Host mapping for customer addresses (way B, card 9BE7E000): on the address of a customer only its public
//! pages exist (without `/c/…`); unknown hosts get 404 as soon as one customer has an address; the system address
//! stays as it is, so links in older mails keep working.

use crate::link_address::{self, CustomerHost, HostMatch};
use crate::web::{App, St};
use axum::body::Body;
use axum::extract::{ConnectInfo, Request, State};
use axum::http::{Method, StatusCode, Uri};
use axum::middleware::Next;
use axum::response::{IntoResponse, Redirect, Response};
use serde_json::json;
use std::net::SocketAddr;

/// Pages of the customer that live under `/c/<kennung>` on the system address.
const PAGES: [&str; 6] = [
    "/subscribe",
    "/confirm",
    "/unsubscribe",
    "/preregistration/confirm",
    "/preregistration/unsubscribe",
    "/theme.css",
];

/// Reader API and files that also exist on a customer address.
const API: [&str; 7] = [
    "/api/settings",
    "/api/subscribe",
    "/api/confirm",
    "/api/unsubscribe",
    "/api/unsubscribe-link",
    "/api/preregistration/confirm",
    "/api/preregistration/unsubscribe",
];

/// Buttons of the reader pages without JavaScript: the form posts the token to the page itself. Opening the page
/// changes nothing and its script asks the API, so only the post is checked here.
const FORM_PATHS: [&str; 2] = ["/confirm", "/preregistration/confirm"];

/// Paths that carry a reader token: on a customer address a token only counts for that customer.
const TOKEN_PATHS: [&str; 6] = [
    "/api/confirm",
    "/api/unsubscribe",
    "/api/preregistration/confirm",
    "/api/preregistration/unsubscribe",
    "/unsubscribe",
    "/preregistration/unsubscribe",
];

/// Always open (health checks of the platform, check of an address that is not saved yet).
fn always_open(path: &str) -> bool {
    matches!(
        path,
        "/health" | "/ready" | "/healthz" | link_address::CHECK_PATH
    )
}

fn not_found() -> Response {
    (StatusCode::NOT_FOUND, "Nicht gefunden").into_response()
}

/// The host the reader called: `X-Forwarded-Host` only from a trusted proxy, otherwise `Host`.
fn request_host(a: &App, req: &Request) -> Option<String> {
    let h = req.headers();
    let peer = req
        .extensions()
        .get::<ConnectInfo<SocketAddr>>()
        .map(|c| c.0.ip());
    let forwarded = h
        .get("x-forwarded-host")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.split(',').next())
        .filter(|_| peer.is_some_and(|ip| a.o.installation.proxys().contains(ip)));
    let raw = forwarded.or_else(|| {
        h.get(axum::http::header::HOST)
            .and_then(|v| v.to_str().ok())
            .or_else(|| req.uri().host())
    })?;
    Some(link_address::host_only(raw))
}

pub(crate) fn system_host(public_url: &str) -> String {
    url::Url::parse(public_url)
        .ok()
        .and_then(|u| u.host_str().map(link_address::host_only))
        .unwrap_or_default()
}

/// Middleware in front of all routes.
pub(crate) async fn gate(State(a): St, req: Request, next: Next) -> Response {
    let path = req.uri().path().to_string();
    if always_open(&path) {
        return next.run(req).await;
    }
    let Some(host) = request_host(&a, &req) else {
        return next.run(req).await;
    };
    if host == system_host(&a.o.public_url) {
        return next.run(req).await;
    }
    let found = link_address::lookup(&a.o.store, &host).await;
    // An address of a deleted customer: its old mails still link here.
    if matches!(found, Ok(HostMatch::NoneConfigured | HostMatch::Unknown)) {
        match crate::customer_lifecycle::deleted_host(&a.o.store, &host).await {
            Ok(Some(key)) => {
                return match crate::web::deleted_link(&a, &key, req.uri()).await {
                    Some(r) => r,
                    None => not_found(),
                };
            }
            Ok(None) => {}
            Err(e) => {
                tracing::error!("Read deleted address: {e}");
                return StatusCode::SERVICE_UNAVAILABLE.into_response();
            }
        }
    }
    match found {
        Ok(HostMatch::NoneConfigured) => next.run(req).await,
        Ok(HostMatch::Unknown) => not_found(),
        Ok(HostMatch::Customer(c)) => customer(&a, c, req, next).await,
        Err(e) => {
            tracing::error!("Assign host: {e}");
            StatusCode::SERVICE_UNAVAILABLE.into_response()
        }
    }
}

async fn customer(a: &App, mut c: CustomerHost, mut req: Request, next: Next) -> Response {
    let path = req.uri().path().to_string();
    if path == "/" {
        return Redirect::to("/subscribe").into_response();
    }
    // Every newsletter has its own signup page below `/subscribe/`; unknown ones are rejected by its route.
    let page = PAGES.contains(&path.as_str())
        || crate::reader_symbol::FILES.contains(&path.as_str())
        || path.starts_with("/subscribe/");
    let open = page
        || API.contains(&path.as_str())
        || path.starts_with("/assets/")
        || path.starts_with("/photos/")
        || path.starts_with("/media/")
        || path.starts_with("/protection/");
    if !open {
        return not_found();
    }
    let form = req.method() == Method::POST && FORM_PATHS.contains(&path.as_str());
    if form || TOKEN_PATHS.contains(&path.as_str()) {
        req = match token_of_this_customer(a, &mut c, req).await {
            Ok(r) => r,
            // A person sent the button: they get a page, not the answer of the API.
            Err(r) if form && r.status() == StatusCode::NOT_FOUND => {
                return crate::web::dead_link_page(a, crate::mailserver::MANDANT).await;
            }
            Err(r) => return r,
        };
    }
    if page && let Some(k) = &c.kennung {
        let pq = req
            .uri()
            .path_and_query()
            .map_or(path.clone(), |p| p.as_str().to_string());
        match format!("/c/{k}{pq}").parse::<Uri>() {
            Ok(u) => *req.uri_mut() = u,
            Err(_) => return not_found(),
        }
    }
    req.extensions_mut().insert(c);
    next.run(req).await
}

/// A token of another customer counts as invalid on this address (same answer as an unknown token), unless
/// something was assigned between the two: then the request is served as the token's current customer.
async fn token_of_this_customer(
    a: &App,
    c: &mut CustomerHost,
    req: Request,
) -> Result<Request, Response> {
    let (parts, body) = req.into_parts();
    let bytes = axum::body::to_bytes(body, 64 * 1024)
        .await
        .map_err(|_| StatusCode::PAYLOAD_TOO_LARGE.into_response())?;
    let from_query = parts.uri.query().and_then(|q| {
        url::form_urlencoded::parse(q.as_bytes())
            .find(|(k, _)| k == "token")
            .map(|(_, v)| v.into_owned())
    });
    let token = from_query.unwrap_or_else(|| {
        serde_json::from_slice::<serde_json::Value>(&bytes)
            .ok()
            .and_then(|v| v["token"].as_str().map(String::from))
            .unwrap_or_default()
    });
    match owner_for_address(a, c, &token).await {
        Ok(true) => Ok(Request::from_parts(parts, Body::from(bytes))),
        Ok(false) => {
            tracing::warn!("link of another newsletter rejected on {}", c.host);
            Err((
                StatusCode::NOT_FOUND,
                axum::Json(json!({"fehler": "link-ungueltig"})),
            )
                .into_response())
        }
        Err(e) => {
            tracing::error!("Assign link: {e}");
            Err(StatusCode::SERVICE_UNAVAILABLE.into_response())
        }
    }
}

/// Whether the token may be used on this address; `c` then names the customer that owns it now.
async fn owner_for_address(
    a: &App,
    c: &mut CustomerHost,
    token: &str,
) -> Result<bool, crate::store::StoreError> {
    let Some(owner) = link_address::token_customer(&a.o.store, token).await? else {
        return Ok(true);
    };
    if owner == c.mandant {
        return Ok(true);
    }
    if !link_address::same_link_group(&a.o.store, owner, c.mandant).await? {
        return Ok(false);
    }
    c.kennung = a.o.store.fuer(owner).customer().await?.kennung;
    c.mandant = owner;
    Ok(true)
}

/// Answer to the check of a customer address: proves that this installation answers on the entered host.
pub(crate) async fn check_answer(
    State(a): St,
    axum::extract::Query(q): axum::extract::Query<std::collections::HashMap<String, String>>,
) -> Response {
    let Some(c) = q.get("c").filter(|c| (20..=100).contains(&c.len())) else {
        return not_found();
    };
    let mut r = link_address::check_answer(&a.o.schluessel, c).into_response();
    r.headers_mut().insert(
        axum::http::header::CACHE_CONTROL,
        axum::http::HeaderValue::from_static("no-store"),
    );
    r
}
