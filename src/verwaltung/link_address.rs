//! Card "Adresse in E-Mails" under "Domains & Website" (cards 9BE7E000, 5F17216F): which address the links in reader mails use.
//! Right `kunde.verwalten` with a fresh passkey confirmation; saved only after a passed check.

use super::{bestaetigt, fehler, koerper, log, ok, store_fehler, tor};
use crate::customer::Customer;
use crate::link_address::{self, AddressError, Checker, MODE_SUBDOMAIN, MODE_SYSTEM, MODE_WEBSITE};
use crate::store::StoreError;
use crate::web::{App, St, api};
use axum::body::Bytes;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Deserialize, Default)]
#[serde(default)]
struct Body {
    mode: String,
    host: String,
    /// Page on the website (way A).
    url: String,
}

/// State of the address for the settings page, the customer list and the assistant.
pub(crate) async fn state(a: &App, k: &Customer) -> Result<Value, StoreError> {
    let hosts = link_address::hosts(&a.o.store, k.id).await?;
    let host = k
        .link_url
        .as_deref()
        .filter(|_| k.link_mode == MODE_SUBDOMAIN)
        .and_then(|u| u.strip_prefix("https://"))
        .map(String::from);
    let earlier: Vec<&String> = hosts.iter().filter(|h| Some(*h) != host.as_ref()).collect();
    let system_host = crate::host_routing::system_host(&a.o.public_url);
    Ok(json!({
        "mode": if k.link_mode.is_empty() { MODE_SYSTEM } else { k.link_mode.as_str() },
        "host": host,
        "url": k.base_url(&a.o.public_url),
        "system_url": k.system_base_url(&a.o.public_url),
        "system_host": system_host,
        "earlier_hosts": earlier,
        "website_url": k.link_url.as_deref().filter(|_| k.link_mode == MODE_WEBSITE),
        "website_key": k.website_schluessel.is_some(),
        "privacy_url": k.datenschutz_url,
    }))
}

/// "Prüfen und speichern": checks the entered subdomain and saves it, or switches back to the system address.
pub(super) async fn save(State(a): St, h: HeaderMap, body: Bytes) -> Response {
    let s = tor!(a, h, true, Some("kunde.verwalten"));
    bestaetigt!(a, s, "Sie ändern die Adresse in E-Mails.");
    let b: Body = koerper!(body);
    let now = (a.o.clock)();
    let result = match b.mode.as_str() {
        MODE_SYSTEM => link_address::set_system(&a.o.store, s.mandant).await,
        MODE_SUBDOMAIN => match checker(&a).subdomain(s.mandant, &b.host).await {
            Ok(host) => link_address::set_subdomain(&a.o.store, s.mandant, &host, now).await,
            Err(e) => return rejected(e),
        },
        MODE_WEBSITE => match checker(&a).page(s.mandant, &b.url).await {
            Ok(url) => link_address::set_website(&a.o.store, s.mandant, &url, now).await,
            Err(e) => return rejected(e),
        },
        _ => return fehler(StatusCode::UNPROCESSABLE_ENTITY, "Bitte einen Weg wählen."),
    };
    match result {
        Ok(()) => {}
        Err(StoreError::State(t)) => return fehler(StatusCode::UNPROCESSABLE_ENTITY, &t),
        Err(e) => return store_fehler("Adresse in E-Mails speichern", e),
    }
    log(
        &a,
        &s,
        "adresse_in_mails",
        ("mandant", Some(s.mandant)),
        &format!("{} {}", b.mode, b.host.trim()),
    )
    .await;
    respond(&a, s.mandant).await
}

fn checker(a: &App) -> Checker<'_> {
    Checker {
        store: &a.o.store,
        key: &a.o.schluessel,
        target: a.o.installation.link_check_target(),
        public_url: &a.o.public_url,
    }
}

/// The message and, for a wrong entry, the input it belongs to.
fn rejected(e: AddressError) -> Response {
    match e {
        AddressError::Input { field, message } => api(
            StatusCode::UNPROCESSABLE_ENTITY,
            json!({"fehler": message, "feld": field}),
        ),
        AddressError::Store(StoreError::State(t)) => fehler(StatusCode::UNPROCESSABLE_ENTITY, &t),
        AddressError::Store(e) => store_fehler("Adresse in E-Mails speichern", e),
    }
}

/// Address of the confirmation link of one form ("Formulare", form dialog). `mode`: `default` (the customer's
/// address), `subdomain` (own address, `host`) or `website` (page on the website, `url`).
pub(super) async fn save_form(
    State(a): St,
    axum::extract::Path(way): axum::extract::Path<u64>,
    h: HeaderMap,
    body: Bytes,
) -> Response {
    let s = tor!(a, h, true, Some("kunde.verwalten"));
    bestaetigt!(a, s, "Sie ändern die Adresse eines Formulars.");
    let b: Body = koerper!(body);
    let (host, page) = match checker(&a)
        .form_address(s.mandant, way, &b.mode, &b.host, &b.url, (a.o.clock)())
        .await
    {
        Ok(v) => v,
        Err(e) => return rejected(e),
    };
    log(
        &a,
        &s,
        "adresse_formular",
        ("optin_way", Some(way)),
        host.as_deref()
            .or(page.as_deref())
            .unwrap_or("Standard des Newsletters"),
    )
    .await;
    ok(json!({"ergebnis": "gespeichert", "link_host": host, "link_page": page}))
}

/// Current address of the customer for the forms page ("Standard des Newsletters"); read-only.
pub(super) async fn read(State(a): St, h: HeaderMap) -> Response {
    let s = tor!(a, h, false, Some("kontakte.lesen"));
    current(&a, s.mandant).await
}

/// The same for "Domains & Website": the right to change the address is enough to see it there.
pub(super) async fn manage(State(a): St, h: HeaderMap) -> Response {
    let s = tor!(a, h, false, Some("kunde.verwalten"));
    current(&a, s.mandant).await
}

async fn current(a: &App, customer_id: u64) -> Response {
    let k = match a.o.store.fuer(customer_id).customer().await {
        Ok(k) => k,
        Err(e) => return store_fehler("read newsletter", e),
    };
    match state(a, &k).await {
        Ok(v) => ok(v),
        Err(e) => store_fehler("Adresse in E-Mails lesen", e),
    }
}

/// "Dateien herunterladen": `newsletter.php` and the PHP library as one ZIP for the customer's website (way A).
pub(super) async fn website_files(State(a): St, h: HeaderMap) -> Response {
    let _s = tor!(a, h, false, Some("einstellungen.lesen"));
    let zip = match crate::website_files::archive() {
        Ok(z) => z,
        Err(e) => {
            tracing::error!("Build website files archive: {e}");
            return fehler(
                StatusCode::SERVICE_UNAVAILABLE,
                "Die Dateien sind gerade nicht verfügbar.",
            );
        }
    };
    let mut r = zip.into_response();
    let headers = r.headers_mut();
    headers.insert(
        axum::http::header::CONTENT_TYPE,
        axum::http::HeaderValue::from_static("application/zip"),
    );
    headers.insert(
        axum::http::header::CONTENT_DISPOSITION,
        axum::http::HeaderValue::from_static("attachment; filename=\"newsletter-website.zip\""),
    );
    r
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct KeyBody {
    replace: bool,
}

/// "Schlüsseldatei erzeugen": a new website key, stored encrypted and handed out once as a file. An existing key
/// is only replaced after an explicit yes (it stops working at once).
pub(super) async fn new_key(State(a): St, h: HeaderMap, body: Bytes) -> Response {
    let s = tor!(a, h, true, Some("kunde.verwalten"));
    bestaetigt!(a, s, "Sie erzeugen einen neuen Schlüssel für die Website.");
    let b: KeyBody = koerper!(body);
    let k = match a.o.store.fuer(s.mandant).customer().await {
        Ok(k) => k,
        Err(e) => return store_fehler("read newsletter", e),
    };
    if k.website_schluessel.is_some() && !b.replace {
        return fehler(
            StatusCode::CONFLICT,
            "Es gibt schon einen Schlüssel. Ein neuer ersetzt ihn sofort; die Seite auf der Website braucht dann die \
             neue Datei.",
        );
    }
    let key = {
        use base64::Engine;
        let bytes: [u8; 36] = rand::random();
        base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(bytes)
    };
    // The one writer of customer settings: it also marks the connection as managed here and logs the change.
    let change = crate::customer::CustomerSettings {
        website_schluessel: Some(key.clone()),
        ..Default::default()
    };
    if let Err(e) = crate::customer::save_settings(
        &a.o.store.fuer(s.mandant),
        &change,
        &a.o.schluessel,
        Some(s.benutzer.id),
        (a.o.clock)(),
    )
    .await
    {
        return store_fehler("Schlüssel speichern", e);
    }
    ok(json!({"key": key, "file_name": "newsletter-key.txt"}))
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct RemoveBody {
    host: String,
}

/// Removes an earlier address; links in older mails that use it stop working.
pub(super) async fn remove(State(a): St, h: HeaderMap, body: Bytes) -> Response {
    let s = tor!(a, h, true, Some("kunde.verwalten"));
    bestaetigt!(a, s, "Sie entfernen eine frühere Adresse.");
    let b: RemoveBody = koerper!(body);
    if let Err(e) = link_address::remove_host(&a.o.store, s.mandant, b.host.trim()).await {
        return store_fehler("Adresse entfernen", e);
    }
    log(
        &a,
        &s,
        "adresse_entfernt",
        ("mandant", Some(s.mandant)),
        b.host.trim(),
    )
    .await;
    respond(&a, s.mandant).await
}

async fn respond(a: &App, mandant: u64) -> Response {
    let k = match a.o.store.fuer(mandant).customer().await {
        Ok(k) => k,
        Err(e) => return store_fehler("read newsletter", e),
    };
    match state(a, &k).await {
        Ok(v) => ok(json!({"ergebnis": "gespeichert", "link_address": v})),
        Err(e) => store_fehler("Adresse lesen", e),
    }
}
