//! Card "Adresse in E-Mails" under Einstellungen (card 9BE7E000): which address the links in reader mails use.
//! Right `kunde.verwalten` with a fresh passkey confirmation; saved only after a passed check.

use super::{bestaetigt, fehler, koerper, log, ok, store_fehler, tor};
use crate::link_address::{self, MODE_DEFAULT, MODE_SUBDOMAIN, MODE_SYSTEM, MODE_WEBSITE};
use crate::mandanten::Mandant;
use crate::store::StoreError;
use crate::web::{App, St};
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
pub(crate) async fn state(a: &App, k: &Mandant) -> Result<Value, StoreError> {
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
        "url": k.basis(&a.o.public_url),
        "system_url": k.system_basis(&a.o.public_url),
        "system_host": system_host,
        "earlier_hosts": earlier,
        "website_url": k.link_url.as_deref().filter(|_| k.link_mode == MODE_WEBSITE),
        "website_key": k.website_schluessel.is_some(),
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
        MODE_SUBDOMAIN => {
            let host = match link_address::normalize_host(
                &b.host,
                &crate::host_routing::system_host(&a.o.public_url),
            ) {
                Ok(h) => h,
                Err(t) => return fehler(StatusCode::UNPROCESSABLE_ENTITY, &t),
            };
            if let Err(t) = owner_check(&a, s.mandant, &host).await {
                return t;
            }
            if let Err(t) = link_address::check_subdomain(
                &host,
                &a.o.schluessel,
                &a.o.installation.link_check_target(),
            )
            .await
            {
                return fehler(StatusCode::UNPROCESSABLE_ENTITY, &t);
            }
            link_address::set_subdomain(&a.o.store, s.mandant, &host, now).await
        }
        MODE_WEBSITE => {
            let url = match checked_page(&a, s.mandant, &b.url).await {
                Ok(u) => u,
                Err(r) => return r,
            };
            link_address::set_website(&a.o.store, s.mandant, &url, now).await
        }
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

/// Normalizes an entered page on the customer's website and checks that it answers with the customer's website key.
async fn checked_page(a: &App, customer: u64, input: &str) -> Result<String, Response> {
    let target = a.o.installation.link_check_target();
    let local = matches!(target, link_address::CheckTarget::Local(_));
    let url = link_address::normalize_page_url(input, local)
        .map_err(|t| fehler(StatusCode::UNPROCESSABLE_ENTITY, &t))?;
    let k =
        a.o.store
            .fuer(customer)
            .kunde()
            .await
            .map_err(|e| store_fehler("Kunde lesen", e))?;
    let Some(key) = k
        .website_schluessel
        .as_deref()
        .and_then(|v| a.o.schluessel.entschluesseln(v).ok())
    else {
        return Err(fehler(
            StatusCode::UNPROCESSABLE_ENTITY,
            "Es gibt noch keinen Schlüssel für die Website. Bitte zuerst die Schlüsseldatei erzeugen.",
        ));
    };
    link_address::check_website(&url, &key, &target)
        .await
        .map_err(|t| fehler(StatusCode::UNPROCESSABLE_ENTITY, &t))?;
    Ok(url)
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
    let (mut host, mut page) = (None, None);
    match b.mode.as_str() {
        MODE_DEFAULT => {}
        MODE_SUBDOMAIN => {
            let normalized = match link_address::normalize_host(
                &b.host,
                &crate::host_routing::system_host(&a.o.public_url),
            ) {
                Ok(h) => h,
                Err(t) => return fehler(StatusCode::UNPROCESSABLE_ENTITY, &t),
            };
            if let Err(t) = owner_check(&a, s.mandant, &normalized).await {
                return t;
            }
            if let Err(t) = link_address::check_subdomain(
                &normalized,
                &a.o.schluessel,
                &a.o.installation.link_check_target(),
            )
            .await
            {
                return fehler(StatusCode::UNPROCESSABLE_ENTITY, &t);
            }
            host = Some(normalized);
        }
        MODE_WEBSITE => match checked_page(&a, s.mandant, &b.url).await {
            Ok(u) => page = Some(u),
            Err(r) => return r,
        },
        _ => return fehler(StatusCode::UNPROCESSABLE_ENTITY, "Bitte einen Weg wählen."),
    }
    match link_address::set_form_address(
        &a.o.store,
        s.mandant,
        way,
        host.as_deref(),
        page.as_deref(),
        (a.o.clock)(),
    )
    .await
    {
        Ok(()) => {}
        Err(StoreError::State(t)) => return fehler(StatusCode::UNPROCESSABLE_ENTITY, &t),
        Err(e) => return store_fehler("Adresse des Formulars speichern", e),
    }
    log(
        &a,
        &s,
        "adresse_formular",
        ("optin_way", Some(way)),
        host.as_deref()
            .or(page.as_deref())
            .unwrap_or("Standard des Kunden"),
    )
    .await;
    ok(json!({"ergebnis": "gespeichert", "link_host": host, "link_page": page}))
}

/// Current address of the customer for the forms page ("Standard des Kunden"); read-only.
pub(super) async fn read(State(a): St, h: HeaderMap) -> Response {
    let s = tor!(a, h, false, Some("kontakte.lesen"));
    let k = match a.o.store.fuer(s.mandant).kunde().await {
        Ok(k) => k,
        Err(e) => return store_fehler("Kunde lesen", e),
    };
    match state(&a, &k).await {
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
    let k = match a.o.store.fuer(s.mandant).kunde().await {
        Ok(k) => k,
        Err(e) => return store_fehler("Kunde lesen", e),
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
    if let Err(e) = sqlx::query("UPDATE mandanten SET website_schluessel = ? WHERE id = ?")
        .bind(a.o.schluessel.verschluesseln(&key))
        .bind(s.mandant)
        .execute(a.o.store.pool())
        .await
    {
        return store_fehler("Schlüssel speichern", e.into());
    }
    log(
        &a,
        &s,
        "website_schluessel_erzeugt",
        ("mandant", Some(s.mandant)),
        "",
    )
    .await;
    ok(json!({"key": key, "file_name": "newsletter-key.txt"}))
}

/// An address of another customer is refused before the check (the check would pass on it).
async fn owner_check(a: &App, mandant: u64, host: &str) -> Result<(), Response> {
    match link_address::lookup(&a.o.store, host).await {
        Ok(link_address::HostMatch::Customer(c)) if c.mandant != mandant => Err(fehler(
            StatusCode::UNPROCESSABLE_ENTITY,
            "Diese Adresse gehört schon zu einem anderen Kunden.",
        )),
        Ok(_) => Ok(()),
        Err(e) => Err(store_fehler("Adresse lesen", e)),
    }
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
    let k = match a.o.store.fuer(mandant).kunde().await {
        Ok(k) => k,
        Err(e) => return store_fehler("Kunde lesen", e),
    };
    match state(a, &k).await {
        Ok(v) => ok(json!({"ergebnis": "gespeichert", "link_address": v})),
        Err(e) => store_fehler("Adresse lesen", e),
    }
}
