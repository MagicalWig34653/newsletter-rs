//! HTTP: JSON-API für die Oberfläche, Auslieferung der Oberfläche, Ein-Klick-Abmeldung und Healthcheck.

use crate::abos::Newsletter;
use crate::links;
use crate::mailer::{self, Mailer};
use crate::mailserver::Mailserver;
use crate::mandanten::{self, Mandant};
use crate::store::{SignupInput, Store, StoreError};
use axum::body::Bytes;
use axum::extract::{ConnectInfo, DefaultBodyLimit, Path, Query, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{Html, IntoResponse, Redirect, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use chrono::{DateTime, Utc};
use serde::Deserialize;
use serde_json::json;
use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};

/// Uhr (für Tests austauschbar).
pub type Clock = Arc<dyn Fn() -> DateTime<Utc> + Send + Sync>;

/// Einstellungen des HTTP-Teils.
#[derive(Clone)]
pub struct Options {
    pub store: Store,
    pub mailer: Arc<dyn Mailer>,
    pub public_url: String,
    /// Schlüssel der Mailserver-Passwörter (Verwaltung: Lesbarkeit prüfen, Passwort speichern).
    pub schluessel: crate::schluessel::Schluessel,
    /// Einstellungen der Installation aus der Datenbank: Assistenten-Zugang, Foto-Quellen, Proxys (ohne Neustart).
    pub installation: Arc<crate::installation::Installation>,
    /// Anmeldungen je IP und Minute.
    pub signup_limit: u32,
    /// Bestätigungs- und Abmelde-Link-Mails insgesamt je Stunde (Schutz des Postausgangs).
    pub mail_limit_per_hour: u32,
    pub clock: Clock,
    /// Öffentlicher MCP-Endpunkt `/mcp` mit OAuth; antwortet 404, solange der Schalter der Installation aus ist.
    pub mcp: Arc<crate::mcp::Server>,
    /// Versand-Einstellungen (Verwalter-Oberfläche: Test-Mail, Grenzen anzeigen).
    pub versand: crate::versand::Settings,
    /// Passkeys der Verwalter-Oberfläche und der OAuth-Anmeldung; `None` = nicht eingerichtet.
    pub passkey: Option<crate::passkey::Rp>,
    /// Wo Turnstile-Antworten geprüft werden (Anmeldung über den Server einer Website).
    pub turnstile_url: String,
}

impl Options {
    /// Prüft das Ziel eines Mailservers (siehe [`crate::mailserver::ziel_pruefen`]).
    pub async fn ziel_pruefen(&self, host: &str, port: u32) -> Result<(), StoreError> {
        crate::mailserver::ziel_pruefen(host, port, self.installation.interne_ziele()).await
    }
}

/// Inhaltsrichtlinie: nur eigene Skripte, Stile und Abrufe; keine fremden Quellen.
pub const CSP: &str = "default-src 'none'; script-src 'self'; style-src 'self'; img-src 'self' data:; \
                       connect-src 'self'; frame-src 'self'; manifest-src 'self'; form-action 'self'; base-uri 'none'; frame-ancestors 'none'";

const MAX_BODY: usize = 16 * 1024;
const MAX_SOURCE: usize = 64;
const INVALID_EMAIL: &str =
    "Bitte geben Sie eine gültige E-Mail-Adresse ein, zum Beispiel name@example.org.";

/// Gebaute Oberfläche (frontend/dist), im Release-Build eingebettet.
#[derive(rust_embed::RustEmbed)]
#[folder = "frontend/dist/"]
pub(crate) struct Assets;

/// Versand von Bestätigungs- und Abmelde-Link-Mails im Hintergrund: Die Antwort wartet nie auf den
/// Mailserver, damit weder Antwortzeit noch Status verraten, ob eine Adresse bekannt ist. Die
/// Warteschlange ist begrenzt; läuft sie über, wird die Mail verworfen und protokolliert.
#[derive(Clone)]
pub(crate) struct Outbox(tokio::sync::mpsc::Sender<OutboxEintrag>);

type OutboxEintrag = (&'static str, Mailserver, mailer::Mail);

const OUTBOX_LEN: usize = 1000;
const OUTBOX_PARALLEL: usize = 4;

impl Outbox {
    fn start(m: Arc<dyn Mailer>) -> Self {
        let (tx, mut rx) = tokio::sync::mpsc::channel::<OutboxEintrag>(OUTBOX_LEN);
        let sem = Arc::new(tokio::sync::Semaphore::new(OUTBOX_PARALLEL));
        tokio::spawn(async move {
            while let Some((what, ms, mail)) = rx.recv().await {
                let Ok(permit) = sem.clone().acquire_owned().await else {
                    return;
                };
                let m = m.clone();
                tokio::spawn(async move {
                    let r =
                        tokio::time::timeout(std::time::Duration::from_secs(30), m.send(&ms, mail));
                    match r.await {
                        Ok(Ok(())) => {}
                        Ok(Err(e)) => tracing::error!("{what} senden: {e}"),
                        Err(e) => tracing::error!("{what} senden: {e}"),
                    }
                    drop(permit);
                });
            }
        });
        Outbox(tx)
    }

    pub(crate) fn send(&self, what: &'static str, ms: Mailserver, mail: mailer::Mail) {
        if self.0.try_send((what, ms, mail)).is_err() {
            tracing::error!("{what}: Warteschlange voll, Mail verworfen");
        }
    }
}

pub(crate) struct App {
    pub(crate) o: Options,
    pub(crate) outbox: Outbox,
    /// Ursprung von `public_url` (z. B. `https://news.example.test`), wie Browser ihn in `Origin` senden.
    pub(crate) origin: String,
    /// Adressen des MCP-Endpunkts und des OAuth-Servers.
    pub(crate) adressen: crate::oauth::Adressen,
    limiter: Mutex<HashMap<String, (DateTime<Utc>, u32)>>,
    /// Sperren nach gescheiterten Anmeldungen.
    pub(crate) sperren: crate::sperre::Sperren,
    /// Beginn des aktuellen Stundenfensters und Zahl der Anfragen mit möglicher Mail darin.
    mail_window: Mutex<(DateTime<Utc>, u32)>,
    /// Erledigte Mail-Aktionen der Verwaltung gegen doppelte Klicks (siehe `mailfrage`).
    pub(crate) mail_klicks: crate::mailfrage::Klicks,
}

pub(crate) type St = State<Arc<App>>;

impl App {
    /// Der Standard-Mailserver eines Kunden für Bestätigungs-, Willkommens- und Link-Mails; ohne ihn geht
    /// nichts hinaus (der Grund steht im Log, die Antwort an den Leser bleibt gleich).
    pub(crate) async fn standard_mailserver(&self, was: &str, mandant: u64) -> Option<Mailserver> {
        match self.o.store.mailserver_standard(mandant).await {
            Ok(Some(m)) => Some(m),
            Ok(None) => {
                tracing::error!("{was}: {}", crate::versand::KEIN_MAILSERVER);
                None
            }
            Err(e) => {
                tracing::error!("{was}: Mailserver lesen: {e}");
                None
            }
        }
    }

    /// Absendername eines Kunden für die Seiten: der seines Standard-Mailservers, ohne ihn der Name des
    /// Kunden (beim ersten Kunden leer, er hat noch keinen eigenen Namen).
    pub(crate) async fn absender_name(&self, mandant: u64) -> String {
        match self.o.store.mailserver_standard(mandant).await {
            Ok(Some(m)) => m.absender_name,
            Ok(None) => match self.o.store.fuer(mandant).kunde().await {
                Ok(m) if m.kennung.is_some() => m.name,
                _ => String::new(),
            },
            Err(e) => {
                tracing::error!("Absender lesen: {e}");
                String::new()
            }
        }
    }

    /// Der Kunde zu einer Kennung aus Adresse oder Formular; leer: der erste. Unbekannt: 404.
    async fn kunde(&self, kennung: &str) -> Result<Mandant, Response> {
        let gefunden = if kennung.is_empty() {
            self.o.store.fuer(crate::mailserver::MANDANT).kunde().await
        } else {
            mandanten::je_kennung(&self.o.store, kennung).await
        };
        gefunden.map_err(|e| match e {
            StoreError::NotFound => (StatusCode::NOT_FOUND, "Nicht gefunden").into_response(),
            e => failure("Kunde lesen", e),
        })
    }
}

/// Baut den Router.
pub fn router(o: Options) -> Router {
    let origin = url::Url::parse(&o.public_url)
        .map(|u| u.origin().ascii_serialization())
        .unwrap_or_default();
    let outbox = Outbox::start(o.mailer.clone());
    let app = Arc::new(App {
        adressen: crate::oauth::Adressen::neu(&o.public_url),
        o,
        origin,
        outbox,
        limiter: Mutex::new(HashMap::new()),
        sperren: Default::default(),
        mail_window: Mutex::new((DateTime::<Utc>::MIN_UTC, 0)),
        mail_klicks: Default::default(),
    });
    // Nur die API bekommt die Prüfung gegen fremde Webseiten, nicht POST /abmelden (RFC 8058).
    let api_routes = Router::new()
        .route("/api/einstellungen", get(settings))
        .route("/api/anmelden", post(signup))
        .route("/api/bestaetigen", get(check_confirm).post(confirm))
        .route("/api/abmelden", get(check_unsubscribe).post(unsubscribe))
        .route("/api/abmeldelink", post(unsubscribe_link))
        .route(
            "/api/interesse/bestaetigen",
            get(vormerkung_pruefen).post(vormerkung_bestaetigen),
        )
        .route(
            "/api/interesse/abmelden",
            get(austragen_pruefen).post(austragen),
        )
        .route_layer(axum::middleware::from_fn_with_state(
            app.clone(),
            same_origin_json,
        ));
    // Remote-MCP und OAuth; ohne NEWSLETTER_MCP_HTTP=an antworten alle Pfade mit 404.
    let mcp_routes = Router::new()
        .route(
            "/mcp",
            post(crate::oauth::mcp_post)
                .get(crate::oauth::mcp_andere)
                .delete(crate::oauth::mcp_andere)
                .layer(DefaultBodyLimit::max(crate::oauth::MAX_MCP_BODY)),
        )
        .route(
            "/.well-known/oauth-protected-resource",
            get(crate::oauth::resource_metadata),
        )
        .route(
            "/.well-known/oauth-protected-resource/mcp",
            get(crate::oauth::resource_metadata),
        )
        .route(
            "/.well-known/oauth-authorization-server",
            get(crate::oauth::server_metadata),
        )
        .route(
            "/.well-known/oauth-authorization-server/mcp",
            get(crate::oauth::server_metadata),
        )
        .route("/oauth/register", post(crate::oauth::register))
        .route(
            "/oauth/authorize",
            get(crate::oauth::authorize_get).post(crate::oauth::authorize_post),
        )
        .route("/oauth/passkey.js", get(crate::oauth::passkey_js))
        .route("/oauth/code.js", get(crate::oauth::code_js))
        .route("/oauth/stil.css", get(crate::oauth::stil_css))
        .route(
            "/oauth/passkey/optionen",
            post(crate::oauth::passkey_optionen),
        )
        .route("/oauth/token", post(crate::oauth::token))
        .route("/oauth/revoke", post(crate::oauth::revoke));
    Router::new()
        .route("/health", get(health))
        .route("/ready", get(ready))
        // Alias aus der Zeit vor dem Regelwerk, prüft wie /ready.
        .route("/healthz", get(ready))
        .route("/", get(|| async { Redirect::to("/anmelden") }))
        .route("/anmelden", get(spa))
        .route("/anmelden/{newsletter}", get(newsletter_spa))
        .route("/bestaetigen", get(spa))
        // POST auf den Abmelde-Link: Ein-Klick-Abmeldung der Mail-Programme (RFC 8058), ohne JavaScript.
        .route("/abmelden", get(spa).post(one_click))
        // Ziele der Links in der Vormerk-Mail.
        .route("/vormerkung/bestaetigen", get(spa))
        .route("/vormerkung/abmelden", get(spa))
        .route("/assets/{*path}", get(asset))
        .route("/fotos/{datei}", get(foto))
        .route("/thema.css", get(theme_css))
        // Die öffentlichen Seiten weiterer Kunden.
        .route("/k/{kennung}/anmelden", get(kunden_spa))
        .route(
            "/k/{kennung}/anmelden/{newsletter}",
            get(kunden_newsletter_spa),
        )
        .route("/k/{kennung}/bestaetigen", get(kunden_spa))
        .route("/k/{kennung}/abmelden", get(kunden_spa).post(one_click))
        .route("/k/{kennung}/vormerkung/bestaetigen", get(kunden_spa))
        .route("/k/{kennung}/vormerkung/abmelden", get(kunden_spa))
        .route("/k/{kennung}/thema.css", get(kunden_thema_css))
        // Server zu Server mit Signatur, daher ohne die Ursprungsprüfung der Browser-API.
        .route("/api/website/anmelden", post(website_signup))
        .route("/api/website/interesse", post(website_interesse))
        .merge(api_routes)
        .merge(mcp_routes)
        .merge(crate::verwaltung::routes())
        .fallback(not_found)
        .layer(DefaultBodyLimit::max(MAX_BODY))
        .layer(axum::middleware::map_response(security_headers))
        .with_state(app)
}

/// Schutz vor Anfragen fremder Webseiten (CSRF): POST auf die API nur als JSON (`415` sonst; ein fremder
/// Ursprung braucht dafür eine Vorabfrage, die ohne CORS-Freigabe scheitert) und, falls der Browser einen
/// `Origin` mitschickt, nur vom eigenen Ursprung (`403` sonst). Abgelehnte Anfragen ändern nichts.
async fn same_origin_json(
    State(a): St,
    req: axum::extract::Request,
    next: axum::middleware::Next,
) -> Response {
    if req.method() == axum::http::Method::POST {
        let h = req.headers();
        let json = h
            .get(header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.split(';').next())
            .is_some_and(|m| m.trim().eq_ignore_ascii_case("application/json"));
        if !json {
            return api(
                StatusCode::UNSUPPORTED_MEDIA_TYPE,
                json!({"fehler": "Bitte versuchen Sie es noch einmal."}),
            );
        }
        if let Some(o) = h.get(header::ORIGIN)
            && o.as_bytes() != a.origin.as_bytes()
        {
            tracing::warn!("API-Anfrage von fremdem Ursprung abgelehnt: {o:?}");
            return api(
                StatusCode::FORBIDDEN,
                json!({"fehler": "Bitte versuchen Sie es noch einmal."}),
            );
        }
    }
    next.run(req).await
}

async fn security_headers(mut res: Response) -> Response {
    let h = res.headers_mut();
    // Seiten dürfen eine eigene, engere oder angepasste Richtlinie setzen (OAuth-Anmeldung: form-action).
    if !h.contains_key("content-security-policy") {
        h.insert("content-security-policy", HeaderValue::from_static(CSP));
    }
    h.insert(
        "x-content-type-options",
        HeaderValue::from_static("nosniff"),
    );
    // Seiten dürfen eine eigene Richtlinie setzen (OAuth-Anmeldung: „same-origin“, sonst schicken Browser beim
    // Abschicken des Formulars `Origin: null`).
    if !h.contains_key("referrer-policy") {
        h.insert("referrer-policy", HeaderValue::from_static("no-referrer"));
    }
    res
}

/// JSON-Antwort der API; nie zwischenspeichern (Antworten können zu Tokens gehören).
pub(crate) fn api(status: StatusCode, v: serde_json::Value) -> Response {
    let mut r = (status, Json(v)).into_response();
    r.headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    r
}

pub(crate) fn failure(what: &str, err: impl std::fmt::Display) -> Response {
    tracing::error!("{what}: {err}");
    api(
        StatusCode::SERVICE_UNAVAILABLE,
        json!({"fehler": "stoerung"}),
    )
}

fn invalid_link(kind: &str, err: StoreError) -> Response {
    match err {
        StoreError::NotFound => api(
            StatusCode::NOT_FOUND,
            json!({"fehler": "link-ungueltig", "art": kind}),
        ),
        StoreError::Expired => api(
            StatusCode::GONE,
            json!({"fehler": "link-ungueltig", "art": kind}),
        ),
        e @ (StoreError::Db(_) | StoreError::State(_)) => failure(kind, e),
    }
}

/// Prozess lebt; prüft bewusst keine Abhängigkeiten.
async fn health() -> Response {
    (
        StatusCode::OK,
        Json(json!({"status": "ok", "version": env!("CARGO_PKG_VERSION")})),
    )
        .into_response()
}

/// Bereit: Datenbank erreichbar und alle Migrationen dieses Programms eingespielt.
async fn ready(State(a): St) -> Response {
    let pruefung = async {
        a.o.store.ping().await?;
        a.o.store.schema_aktuell().await
    };
    let ok = tokio::time::timeout(std::time::Duration::from_secs(2), pruefung).await;
    match ok {
        Ok(Ok(true)) => (
            StatusCode::OK,
            Json(json!({"status": "ok", "version": env!("CARGO_PKG_VERSION")})),
        )
            .into_response(),
        Ok(Ok(false)) => (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(json!({"status": "error", "schema": "veraltet"})),
        )
            .into_response(),
        _ => (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(json!({"status": "error"})),
        )
            .into_response(),
    }
}

async fn spa() -> Response {
    match Assets::get("index.html") {
        Some(f) => {
            let mut r = Html(f.data.into_owned()).into_response();
            r.headers_mut()
                .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-cache"));
            r
        }
        None => (
            StatusCode::INTERNAL_SERVER_ERROR,
            "Oberfläche fehlt (frontend/dist nicht gebaut)",
        )
            .into_response(),
    }
}

/// Die Oberfläche mit Farbe des Kunden aus der Adresse.
async fn kunden_spa(State(a): St, uri: axum::http::Uri, Path(kennung): Path<String>) -> Response {
    let m = match a.kunde(&kennung).await {
        Ok(m) => m,
        Err(r) if r.status() == StatusCode::NOT_FOUND => return not_found(uri).await,
        Err(r) => return r,
    };
    let Some(f) = Assets::get("index.html") else {
        return spa().await;
    };
    let html = String::from_utf8_lossy(&f.data).replace(
        "href=\"/thema.css\"",
        &format!("href=\"/k/{}/thema.css\"", m.kennung.unwrap_or_default()),
    );
    let mut r = Html(html).into_response();
    r.headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-cache"));
    r
}

/// Die Seite eines Newsletters; nicht öffentliche und unbekannte gibt es nicht.
async fn newsletter_spa(State(a): St, uri: axum::http::Uri, Path(nl): Path<String>) -> Response {
    match oeffentlich(&a, crate::mailserver::MANDANT, &nl).await {
        Ok(true) => spa().await,
        Ok(false) => not_found(uri).await,
        Err(e) => failure("Newsletter lesen", e),
    }
}

async fn kunden_newsletter_spa(
    state: St,
    uri: axum::http::Uri,
    Path((kennung, nl)): Path<(String, String)>,
) -> Response {
    let a = &state.0;
    let m = match a.kunde(&kennung).await {
        Ok(m) => m,
        Err(r) if r.status() == StatusCode::NOT_FOUND => return not_found(uri).await,
        Err(r) => return r,
    };
    match oeffentlich(a, m.id, &nl).await {
        Ok(true) => kunden_spa(state, uri, Path(kennung)).await,
        Ok(false) => not_found(uri).await,
        Err(e) => failure("Newsletter lesen", e),
    }
}

async fn oeffentlich(a: &App, mandant: u64, kennung: &str) -> Result<bool, StoreError> {
    let liste = a.o.store.fuer(mandant).newsletter_liste().await?;
    Ok(liste
        .iter()
        .any(|n| n.oeffentlich == 1 && n.kennung == kennung))
}

/// Unbekannte Seiten: Status 404 mit der Oberfläche (sie zeigt „Seite nicht gefunden“);
/// unbekannte API-Pfade bekommen nur den Status.
async fn not_found(uri: axum::http::Uri) -> Response {
    if uri.path().starts_with("/api/") {
        return (StatusCode::NOT_FOUND, "Nicht gefunden").into_response();
    }
    let mut r = spa().await;
    if r.status() == StatusCode::OK {
        *r.status_mut() = StatusCode::NOT_FOUND;
    }
    r
}

async fn asset(Path(path): Path<String>) -> Response {
    match Assets::get(&format!("assets/{path}")) {
        Some(f) => {
            let mime = mime_guess::from_path(&path).first_or_octet_stream();
            let mut r = f.data.into_owned().into_response();
            let h = r.headers_mut();
            h.insert(
                header::CONTENT_TYPE,
                HeaderValue::from_str(mime.as_ref()).unwrap(),
            );
            // Dateinamen enthalten einen Inhalts-Hash (Vite).
            h.insert(
                header::CACHE_CONTROL,
                HeaderValue::from_static("public, max-age=31536000, immutable"),
            );
            r
        }
        None => (StatusCode::NOT_FOUND, "Nicht gefunden").into_response(),
    }
}

/// Foto aus dem Chat (siehe `crate::fotos`); der Name ist zufällig und ändert sich nie.
async fn foto(State(a): St, Path(datei): Path<String>) -> Response {
    let nicht_da = || (StatusCode::NOT_FOUND, "Nicht gefunden").into_response();
    let Some(token) = datei.strip_suffix(".jpg").filter(|t| t.len() == 43) else {
        return nicht_da();
    };
    match a.o.store.foto(token).await {
        Ok(Some(jpeg)) => {
            let mut r = jpeg.into_response();
            let h = r.headers_mut();
            h.insert(header::CONTENT_TYPE, HeaderValue::from_static("image/jpeg"));
            h.insert(
                header::CACHE_CONTROL,
                HeaderValue::from_static("public, max-age=31536000, immutable"),
            );
            r
        }
        Ok(None) => nicht_da(),
        Err(e) => {
            tracing::error!("Foto laden: {e}");
            StatusCode::SERVICE_UNAVAILABLE.into_response()
        }
    }
}

async fn theme_css(State(a): St) -> Response {
    farbe_css(&a, "").await
}

async fn kunden_thema_css(State(a): St, Path(kennung): Path<String>) -> Response {
    farbe_css(&a, &kennung).await
}

async fn farbe_css(a: &App, kennung: &str) -> Response {
    let farbe = match a.kunde(kennung).await {
        Ok(m) => m.farbe().to_string(),
        Err(r) => return r,
    };
    let mut r = crate::theme::css(&farbe).into_response();
    let h = r.headers_mut();
    h.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/css; charset=utf-8"),
    );
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-cache"));
    r
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct KundeParam {
    kunde: String,
    /// Kennung des Newsletters der Seite `/anmelden/<kennung>`.
    newsletter: String,
}

async fn settings(State(a): St, Query(q): Query<KundeParam>) -> Response {
    let m = match a.kunde(&q.kunde).await {
        Ok(m) => m,
        Err(r) => return r,
    };
    let liste = match a.o.store.fuer(m.id).newsletter_liste().await {
        Ok(l) => l,
        Err(e) => return failure("Newsletter lesen", e),
    };
    let offen: Vec<&Newsletter> = liste.iter().filter(|n| n.oeffentlich == 1).collect();
    let seite = offen.iter().find(|n| n.kennung == q.newsletter);
    if seite.is_none() && !q.newsletter.is_empty() {
        return (StatusCode::NOT_FOUND, "Nicht gefunden").into_response();
    }
    // Texte: die der Seite eines Newsletters, sonst die des einzigen öffentlichen, sonst die des Kunden.
    let texte = seite
        .or(match offen.as_slice() {
            [einer] => Some(einer),
            _ => None,
        })
        .map_or_else(|| m.texte(), |n| n.texte(&m));
    let mut v = json!({
        "absender": a.absender_name(m.id).await,
        "akzentfarbe": m.farbe(),
        "ueberschrift": texte.heading,
        "einleitung": texte.intro,
        "knopf": texte.button,
        "thema": texte.topic,
        "datenschutz_url": m.datenschutz_url,
        "impressum_url": m.impressum_url,
        "frist_tage": crate::store::confirm_ttl().num_days(),
    });
    // Bei nur einem Newsletter bleibt die Antwort wie vor der Trennung (sein Name ist ein interner Vorgabename);
    // die leere Liste heißt „zurzeit keine Anmeldung“.
    if liste.len() > 1 || offen.is_empty() {
        v["newsletter"] = json!(seite.map(|n| &n.kennung));
        v["liste"] = offen
            .iter()
            .map(|n| json!({"kennung": n.kennung, "name": n.name, "beschreibung": n.beschreibung.as_deref().unwrap_or_default()}))
            .collect();
    }
    api(StatusCode::OK, v)
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct SignupBody {
    email: String,
    einwilligung: bool,
    website: String,
    quelle: String,
    /// Kennung des Kunden (Anmeldeseite unter `/k/<kennung>/`); leer: der erste.
    kunde: String,
    /// Angekreuzte Newsletter (Kennungen); ohne das Feld der einzige öffentliche bzw. der Standard.
    newsletters: Option<Vec<String>>,
}

fn clean_source(s: &str) -> String {
    s.trim().chars().take(MAX_SOURCE).collect()
}

/// Eindeutige Normalform einer Adresse: lokaler Teil nur ASCII (Schreibweise bleibt), Domain nach IDNA
/// in ASCII und klein. `None` bei ungültiger Adresse. Gespeichert, verglichen und angeschrieben wird nur
/// diese Form; so trifft eine ähnlich aussehende Adresse (z. B. mit `İ`) keinen fremden Kontakt.
pub fn normalize_email(s: &str) -> Option<String> {
    if !plausible_email(s) {
        return None;
    }
    let at = s.rfind('@')?;
    let (local, domain) = (&s[..at], &s[at + 1..]);
    // Kein SMTPUTF8: Nicht-ASCII im lokalen Teil ablehnen; keine Domain-Literale wie [192.0.2.1].
    if !local.is_ascii() || domain.starts_with('[') {
        return None;
    }
    let domain = match url::Host::parse(domain) {
        Ok(url::Host::Domain(d)) => d,
        _ => return None,
    };
    let out = format!("{local}@{domain}");
    plausible_email(&out).then_some(out)
}

fn plausible_email(s: &str) -> bool {
    if s.is_empty()
        || s.len() > 254
        || s.contains([' ', ',', ';', '<', '>', '"'])
        || s.chars().any(char::is_control)
    {
        return false;
    }
    if s.parse::<lettre::Address>().is_err() {
        return false;
    }
    match s.rfind('@') {
        Some(at) if at > 0 => {
            let domain = &s[at + 1..];
            domain.contains('.') && !domain.ends_with('.') && !domain.starts_with('.')
        }
        _ => false,
    }
}

pub(crate) fn client_ip(
    headers: &HeaderMap,
    peer: SocketAddr,
    proxies: &crate::proxy::TrustedProxies,
) -> String {
    let xff = headers
        .get_all("x-forwarded-for")
        .iter()
        // Eine nicht lesbare Kopfzeile macht die Kette ungültig.
        .map(|v| v.to_str().unwrap_or("ungültig"));
    proxies.client_ip(peer.ip(), xff).to_string()
}

/// Schlüssel der Drossel: IPv4 je Adresse, IPv6 je /64 (ein Anschluss hat meist ein ganzes /64).
pub(crate) fn limit_key(ip: &str) -> String {
    match ip.parse::<std::net::IpAddr>() {
        Ok(std::net::IpAddr::V6(v6)) => {
            let s = v6.segments();
            format!("{:x}:{:x}:{:x}:{:x}::/64", s[0], s[1], s[2], s[3])
        }
        _ => ip.to_string(),
    }
}

impl App {
    /// Zählt eine Anmeldung je Schlüssel in festen Minutenfenstern.
    pub(crate) fn allow(&self, key: &str, now: DateTime<Utc>) -> bool {
        self.allow_n(key, self.o.signup_limit, chrono::Duration::minutes(1), now)
    }

    /// Zählt Anfragen je Schlüssel in festen Fenstern der Länge `window`, höchstens `limit` je Fenster.
    pub(crate) fn allow_n(
        &self,
        key: &str,
        limit: u32,
        window: chrono::Duration,
        now: DateTime<Utc>,
    ) -> bool {
        let mut m = self.limiter.lock().unwrap_or_else(|e| e.into_inner());
        if m.len() > 10_000 {
            m.retain(|_, (start, _)| now - *start < chrono::Duration::hours(1));
        }
        let e = m.entry(key.to_string()).or_insert((now, 0));
        if now - e.0 >= window {
            *e = (now, 0);
        }
        e.1 += 1;
        e.1 <= limit
    }

    /// Gesamtgrenze für Bestätigungs- und Abmelde-Link-Mails je Stunde (feste Stundenfenster).
    /// Gezählt wird jede gültige Anfrage, ob daraus eine Mail wird oder nicht; so bleibt die Antwort
    /// für bekannte und unbekannte Adressen gleich.
    pub(crate) fn allow_mail(&self, now: DateTime<Utc>) -> bool {
        let mut w = self.mail_window.lock().unwrap_or_else(|e| e.into_inner());
        if now - w.0 >= chrono::Duration::hours(1) {
            *w = (now, 0);
        }
        w.1 += 1;
        if w.1 == self.o.mail_limit_per_hour + 1 {
            tracing::warn!(
                "Gesamtgrenze von {} Bestätigungs-/Link-Mails je Stunde erreicht",
                self.o.mail_limit_per_hour
            );
        }
        w.1 <= self.o.mail_limit_per_hour
    }
}

async fn signup(
    State(a): St,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let now = (a.o.clock)();
    let ip = client_ip(&headers, peer, &a.o.installation.proxys());
    if !a.allow(&limit_key(&ip), now) {
        return api(StatusCode::TOO_MANY_REQUESTS, json!({"fehler": "zuviele"}));
    }
    let Ok(b) = serde_json::from_slice::<SignupBody>(&body) else {
        return api(
            StatusCode::BAD_REQUEST,
            json!({"fehler": "Bitte versuchen Sie es noch einmal.", "feld": "email"}),
        );
    };
    // Honeypot: Programme füllen das versteckte Feld; sie sehen dieselbe Antwort, es passiert aber nichts.
    if !b.website.is_empty() {
        return thanks();
    }
    let email = match check_email(&b) {
        Ok(v) => v,
        Err(r) => return r,
    };
    let kunde = match a.kunde(&b.kunde).await {
        Ok(m) => m,
        Err(r) => return r,
    };
    let wahl = match wahl(&a, &kunde, b.newsletters.as_deref()).await {
        Ok(w) => w,
        Err(r) => return r,
    };
    match check_einwilligung(&b) {
        Ok(source) => store_signup(&a, &kunde, wahl, email, source, ip, now).await,
        Err(r) => r,
    }
}

/// Die Newsletter, für die angemeldet wird.
async fn wahl(
    a: &App,
    kunde: &Mandant,
    gewuenscht: Option<&[String]>,
) -> Result<Vec<Newsletter>, Response> {
    let liste =
        a.o.store
            .fuer(kunde.id)
            .newsletter_liste()
            .await
            .map_err(|e| failure("Newsletter lesen", e))?;
    let offen: Vec<&Newsletter> = liste.iter().filter(|n| n.oeffentlich == 1).collect();
    let ablehnen = |text: &str| {
        Err(api(
            StatusCode::UNPROCESSABLE_ENTITY,
            json!({"fehler": text, "feld": "newsletter"}),
        ))
    };
    let nicht_zur_wahl =
        "Dieser Newsletter steht nicht zur Auswahl. Bitte laden Sie die Seite neu.";
    match gewuenscht {
        None => match offen.as_slice() {
            [einer] => Ok(vec![(*einer).clone()]),
            _ => match offen.iter().find(|n| n.standard == 1) {
                Some(n) => Ok(vec![(*n).clone()]),
                None => ablehnen(nicht_zur_wahl),
            },
        },
        Some([]) => ablehnen("Bitte wählen Sie mindestens einen Newsletter."),
        Some(kennungen) => {
            let gewaehlt: Vec<Newsletter> = offen
                .iter()
                .filter(|n| kennungen.contains(&n.kennung))
                .map(|n| (*n).clone())
                .collect();
            if kennungen
                .iter()
                .any(|k| !gewaehlt.iter().any(|n| &n.kennung == k))
            {
                return ablehnen(nicht_zur_wahl);
            }
            Ok(gewaehlt)
        }
    }
}

fn thanks() -> Response {
    api(StatusCode::OK, json!({"ergebnis": "danke"}))
}

/// Prüft die Adresse und liefert ihre Normalform.
fn check_email(b: &SignupBody) -> Result<String, Response> {
    normalize_email(b.email.trim()).ok_or_else(|| {
        api(
            StatusCode::UNPROCESSABLE_ENTITY,
            json!({"fehler": INVALID_EMAIL, "feld": "email"}),
        )
    })
}

/// Prüft die Einwilligung und liefert die Quelle.
fn check_einwilligung(b: &SignupBody) -> Result<String, Response> {
    if !b.einwilligung {
        return Err(api(
            StatusCode::UNPROCESSABLE_ENTITY,
            json!({"fehler": "Bitte bestätigen Sie mit dem Häkchen, dass Sie den Newsletter erhalten möchten.", "feld": "einwilligung"}),
        ));
    }
    let mut source = clean_source(&b.quelle);
    if source.is_empty() {
        source = "website".into();
    }
    Ok(source)
}

/// Adresse und Einwilligung zusammen; liefert Adresse und Quelle.
fn check_signup(b: &SignupBody) -> Result<(String, String), Response> {
    let email = check_email(b)?;
    Ok((email, check_einwilligung(b)?))
}

/// Speichert die Anmeldung und verschickt je Newsletter eine Bestätigungs-Mail im Hintergrund.
async fn store_signup(
    a: &App,
    kunde: &Mandant,
    mut wahl: Vec<Newsletter>,
    email: String,
    source: String,
    ip: String,
    now: DateTime<Utc>,
) -> Response {
    // Die Gesamtgrenze zählt je Mail; was darüber liegt, fällt still weg (gleiche Antwort).
    wahl.retain(|_| a.allow_mail(now));
    if wahl.is_empty() {
        return thanks();
    }
    let input = SignupInput {
        email,
        source,
        // Je Newsletter seine eigene Version, siehe `signup_abos`.
        consent_version: String::new(),
        ip,
        now,
    };
    let abos: Vec<(u64, String)> = wahl.iter().map(|n| (n.id, n.einwilligung())).collect();
    let (stored, tokens) = match a.o.store.fuer(kunde.id).signup_abos(&input, &abos).await {
        Ok(t) => t,
        Err(e) => return failure("Anmeldung speichern", e),
    };
    // Bereits angemeldet: keine Mail, aber dieselbe Antwort. Die Mails gehen im Hintergrund raus,
    // immer an die gespeicherte Adresse des Kontakts.
    if !tokens.is_empty()
        && let Some(ms) = a.standard_mailserver("Bestätigungs-Mail", kunde.id).await
    {
        for (id, token) in tokens {
            let Some(n) = wahl.iter().find(|n| n.id == id) else {
                continue;
            };
            let ms = n.absender(&ms);
            let mail = mailer::confirm_mail(
                &ms.absender_name,
                n.liste(),
                &stored,
                &links::confirm_link(&kunde.basis(&a.o.public_url), &token),
            );
            a.outbox.send("Bestätigungs-Mail", ms, mail);
        }
    }
    thanks()
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct WebsiteBody {
    #[serde(flatten)]
    form: SignupBody,
    leser_ip: String,
    turnstile: String,
    /// Kennung des Newsletters; ohne sie der Standard (bisherige Aufrufer).
    newsletter: String,
    /// Kennung des Tags; nur bei einer Vormerkung.
    tag: Option<String>,
    einwilligung_version: String,
    einwilligung_text: String,
}

/// Prüft die Signatur eines Website-Servers. Jeder Kunde hat seinen eigenen Schlüssel: wessen Schlüssel zur
/// Signatur passt, dem gehört die Anfrage. Ohne jeden Schlüssel gibt es den Weg nicht (404).
async fn website_tor(
    a: &App,
    uri: axum::http::Uri,
    headers: &HeaderMap,
    body: &Bytes,
) -> Result<(Mandant, crate::website::Zugang, DateTime<Utc>), Response> {
    // Jeder Kunde hat seinen eigenen Schlüssel: wessen Schlüssel zur Signatur passt, dem gehört die Anmeldung.
    let kunden = match mandanten::liste(&a.o.store).await {
        Ok(l) => l,
        Err(e) => return Err(failure("Website-Schlüssel lesen", e)),
    };
    let lesen = |wert: &Option<String>| {
        let wert = wert.as_deref()?;
        a.o.schluessel
            .entschluesseln(wert)
            .map_err(|e| tracing::error!("Website-Zugang nicht lesbar: {e}"))
            .ok()
    };
    let zugaenge: Vec<(Mandant, String)> = kunden
        .into_iter()
        .filter_map(|m| lesen(&m.website_schluessel).map(|k| (m, k)))
        .collect();
    if zugaenge.is_empty() {
        return Err(not_found(uri).await);
    }
    let now = (a.o.clock)();
    let kopf = |n: &str| headers.get(n).and_then(|v| v.to_str().ok());
    let Some((kunde, schluessel)) = zugaenge.into_iter().find(|(_, k)| {
        crate::website::pruefen(
            k,
            kopf("x-newsletter-zeit"),
            kopf("x-newsletter-signatur"),
            body,
            now.timestamp(),
        )
    }) else {
        tracing::warn!("Website-Anmeldung mit ungültiger Signatur abgewiesen");
        return Err(api(StatusCode::UNAUTHORIZED, json!({"fehler": "signatur"})));
    };
    let z = crate::website::Zugang {
        schluessel,
        // Ohne eigenes Geheimnis besteht keine Prüfung.
        turnstile_secret: lesen(&kunde.turnstile_secret).unwrap_or_default(),
        turnstile_url: a.o.turnstile_url.clone(),
    };
    Ok((kunde, z, now))
}

/// IP des Lesers, Drossel und Honeypot. `Err` ist die fertige Antwort.
fn website_leser(a: &App, b: &WebsiteBody, now: DateTime<Utc>) -> Result<String, Response> {
    let Ok(leser) = b.leser_ip.trim().parse::<std::net::IpAddr>() else {
        return Err(api(StatusCode::BAD_REQUEST, json!({"fehler": "leser_ip"})));
    };
    let ip = leser.to_string();
    if !a.allow(&limit_key(&ip), now) {
        return Err(api(
            StatusCode::TOO_MANY_REQUESTS,
            json!({"fehler": "zuviele"}),
        ));
    }
    if !b.form.website.is_empty() {
        return Err(thanks());
    }
    Ok(ip)
}

const ANMELDUNG_GESTOERT: &str =
    "Die Anmeldung ist gerade nicht möglich. Bitte versuchen Sie es später noch einmal.";
/// Auch für falsche Version oder Wortlaut: ein Fehler der Website, den der Leser nicht beheben kann; `feld` nennt ihn.
const VORMERKEN_GESTOERT: &str =
    "Das Vormerken ist gerade nicht möglich. Bitte versuchen Sie es später noch einmal.";

async fn turnstile_tor(
    z: &crate::website::Zugang,
    antwort: &str,
    ip: &str,
    gestoert: &str,
) -> Result<(), Response> {
    match crate::website::turnstile(z, antwort.trim(), ip).await {
        crate::website::Turnstile::Bestanden => Ok(()),
        crate::website::Turnstile::NichtBestanden => Err(api(
            StatusCode::UNPROCESSABLE_ENTITY,
            json!({"fehler": "Die Sicherheitsprüfung hat nicht geklappt. Bitte versuchen Sie es noch einmal.", "feld": "turnstile"}),
        )),
        crate::website::Turnstile::NichtErreichbar => Err(api(
            StatusCode::SERVICE_UNAVAILABLE,
            json!({"fehler": gestoert}),
        )),
    }
}

/// Anmeldung, die der Server der Website weiterreicht (siehe [`crate::website`]). Gedrosselt und
/// gespeichert wird mit der IP des Lesers, nicht mit der des Website-Servers.
async fn website_signup(
    State(a): St,
    uri: axum::http::Uri,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let (kunde, z, now) = match website_tor(&a, uri, &headers, &body).await {
        Ok(v) => v,
        Err(r) => return r,
    };
    let Ok(b) = serde_json::from_slice::<WebsiteBody>(&body) else {
        return api(StatusCode::BAD_REQUEST, json!({"fehler": "inhalt"}));
    };
    // Eine Vormerkung (mit `tag`) wird nie als Newsletter-Anmeldung eingespielt.
    if b.tag.is_some() {
        return api(StatusCode::BAD_REQUEST, json!({"fehler": "tag"}));
    }
    let ip = match website_leser(&a, &b, now) {
        Ok(v) => v,
        Err(r) => return r,
    };
    let (email, source) = match check_signup(&b.form) {
        Ok(v) => v,
        Err(r) => return r,
    };
    let liste = match a.o.store.fuer(kunde.id).newsletter_liste().await {
        Ok(l) => l,
        Err(e) => return failure("Newsletter lesen", e),
    };
    let Some(newsletter) = liste.into_iter().find(|n| {
        if b.newsletter.is_empty() {
            n.standard == 1
        } else {
            n.oeffentlich == 1 && n.kennung == b.newsletter
        }
    }) else {
        return api(StatusCode::NOT_FOUND, json!({"fehler": "newsletter"}));
    };
    if let Err(r) = turnstile_tor(&z, &b.turnstile, &ip, ANMELDUNG_GESTOERT).await {
        return r;
    }
    store_signup(&a, &kunde, vec![newsletter], email, source, ip, now).await
}

/// Vormerkung für einen Tag, die der Server der Website weiterreicht (Konzept Interessentenliste §3). Sie setzt
/// nach der Bestätigung nur den Tag.
async fn website_interesse(
    State(a): St,
    uri: axum::http::Uri,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let (kunde, z, now) = match website_tor(&a, uri, &headers, &body).await {
        Ok(v) => v,
        Err(r) => return r,
    };
    let Ok(b) = serde_json::from_slice::<WebsiteBody>(&body) else {
        return api(StatusCode::BAD_REQUEST, json!({"fehler": "inhalt"}));
    };
    let ip = match website_leser(&a, &b, now) {
        Ok(v) => v,
        Err(r) => return r,
    };
    // Eigener Satz: die Meldung der Newsletter-Anmeldung passt hier nicht.
    if !b.form.einwilligung {
        return api(
            StatusCode::UNPROCESSABLE_ENTITY,
            json!({"fehler": "Bitte bestätigen Sie die Einwilligung mit dem Häkchen.", "feld": "einwilligung"}),
        );
    }
    let (email, quelle) = match check_signup(&b.form) {
        Ok(v) => v,
        Err(r) => return r,
    };
    let abgelehnt = |feld: &str, text: &str| {
        api(
            StatusCode::UNPROCESSABLE_ENTITY,
            json!({"fehler": text, "feld": feld}),
        )
    };
    let version = b.einwilligung_version.trim();
    if version.is_empty() || version.chars().count() > 64 {
        return abgelehnt("einwilligung_version", VORMERKEN_GESTOERT);
    }
    let wortlaut = b.einwilligung_text.trim();
    if wortlaut.chars().count() > 1000 {
        return abgelehnt("einwilligung_text", VORMERKEN_GESTOERT);
    }
    if let Err(r) = turnstile_tor(&z, &b.turnstile, &ip, VORMERKEN_GESTOERT).await {
        return r;
    }
    let st = a.o.store.fuer(kunde.id);
    let wunsch = b.tag.as_deref().unwrap_or_default();
    // Nur die Kennung: ein umbenannter Name trifft nie versehentlich einen anderen Tag.
    let tag = match st.tag_finden(wunsch).await {
        Ok(t) if t.kennung == wunsch => t,
        Ok(_) | Err(StoreError::NotFound) => {
            return api(StatusCode::NOT_FOUND, json!({"fehler": "tag"}));
        }
        Err(e) => return failure("Tag lesen", e),
    };
    if !a.allow_mail(now) {
        return thanks();
    }
    let v = crate::tags::Vormerkung {
        email: email.clone(),
        version: version.into(),
        text: (!wortlaut.is_empty()).then(|| wortlaut.into()),
        quelle,
        ip,
        now,
    };
    let token = match st.vormerken(&tag, &v).await {
        Ok(t) => t,
        Err(e) => return failure("Vormerkung speichern", e),
    };
    if let Some(token) = token
        && let Some(ms) = a.standard_mailserver("Vormerk-Mail", kunde.id).await
    {
        let links = links::vormerkung_links(&kunde.basis(&a.o.public_url), &token);
        let mail = mailer::vormerk_mail(&ms.absender_name, &email, &tag, links);
        a.outbox.send("Vormerk-Mail", ms, mail);
    }
    thanks()
}

async fn vormerkung_pruefen(State(a): St, Query(q): Query<TokenParam>) -> Response {
    match a.o.store.vormerkung_pruefen(&q.token, (a.o.clock)()).await {
        Ok(tag) => api(StatusCode::OK, json!({"ok": true, "tag": tag})),
        Err(e) => invalid_link("vormerkung", e),
    }
}

async fn vormerkung_bestaetigen(
    State(a): St,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let ip = client_ip(&headers, peer, &a.o.installation.proxys());
    match a
        .o
        .store
        .vormerkung_bestaetigen(&token_body(&body).token, (a.o.clock)(), &ip)
        .await
    {
        Ok(()) => api(StatusCode::OK, json!({"ergebnis": "bestaetigt"})),
        Err(e) => invalid_link("vormerkung", e),
    }
}

async fn austragen_pruefen(State(a): St, Query(q): Query<TokenParam>) -> Response {
    match a.o.store.austragen_pruefen(&q.token).await {
        Ok(tag) => api(StatusCode::OK, json!({"ok": true, "tag": tag})),
        Err(e) => invalid_link("austragen", e),
    }
}

async fn austragen(State(a): St, body: Bytes) -> Response {
    match a
        .o
        .store
        .austragen(&token_body(&body).token, (a.o.clock)())
        .await
    {
        Ok(()) => api(StatusCode::OK, json!({"ergebnis": "ausgetragen"})),
        Err(e) => invalid_link("austragen", e),
    }
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct LinkBody {
    email: String,
    website: String,
    kunde: String,
}

/// Neuer Abmelde-Link per Mail. Antwortet für jede gültige Adresse gleich, damit niemand erfährt,
/// ob eine Adresse bekannt ist; eine Mail geht nur an angemeldete Adressen.
async fn unsubscribe_link(
    State(a): St,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    // Eigener Zähler mit derselben Grenze wie bei der Anmeldung.
    let now = (a.o.clock)();
    let key = format!(
        "abmeldelink {}",
        limit_key(&client_ip(&headers, peer, &a.o.installation.proxys()))
    );
    if !a.allow(&key, now) {
        return api(StatusCode::TOO_MANY_REQUESTS, json!({"fehler": "zuviele"}));
    }
    let b = serde_json::from_slice::<LinkBody>(&body).unwrap_or_default();
    let sent = || api(StatusCode::OK, json!({"ergebnis": "gesendet"}));
    if !b.website.is_empty() {
        return sent();
    }
    let Some(email) = normalize_email(b.email.trim()) else {
        return api(
            StatusCode::UNPROCESSABLE_ENTITY,
            json!({"fehler": INVALID_EMAIL, "feld": "email"}),
        );
    };
    if !a.allow_mail(now) {
        return sent();
    }
    let kunde = match a.kunde(&b.kunde).await {
        Ok(m) => m,
        Err(r) => return r,
    };
    match a
        .o
        .store
        .fuer(kunde.id)
        .unsubscribe_link_contact(&email, now)
        .await
    {
        Ok(c) => {
            if let Some(ms) = a.standard_mailserver("Abmelde-Link", kunde.id).await {
                let st = a.o.store.fuer(kunde.id);
                let abos = match st.newsletter_liste().await {
                    Ok(l) if l.len() > 1 => st.abmelde_links(c.id).await,
                    Ok(_) => Ok(vec![]),
                    Err(e) => Err(e),
                };
                let abos = match abos {
                    Ok(a) => a,
                    Err(e) => return failure("Abmelde-Link", e),
                };
                let mail = mailer::unsubscribe_link_mail(
                    &ms.absender_name,
                    &c,
                    &kunde.basis(&a.o.public_url),
                    &abos,
                );
                // Im Hintergrund: weder Dauer noch Fehler des Versands ändern die Antwort.
                a.outbox.send("Abmelde-Link", ms, mail);
            }
        }
        Err(StoreError::Db(e)) => return failure("Abmelde-Link", e),
        Err(_) => {}
    }
    sent()
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct TokenParam {
    token: String,
    /// Nur beim Abmelden: auch von allen anderen Newslettern.
    alle: bool,
}

fn token_body(body: &Bytes) -> TokenParam {
    serde_json::from_slice::<TokenParam>(body).unwrap_or_default()
}

/// Der Newsletter eines Links, wenn die Seiten ihn nennen sollen (Kunde mit mehreren).
async fn benannt(a: &App, id: Option<u64>) -> Result<Option<Newsletter>, StoreError> {
    match id {
        Some(id) => Ok(Some(a.o.store.newsletter(id).await?).filter(|n| n.liste().is_some())),
        None => Ok(None),
    }
}

async fn check_confirm(State(a): St, Query(q): Query<TokenParam>) -> Response {
    let nl = match a.o.store.bestaetigung(&q.token, (a.o.clock)()).await {
        Ok(id) => benannt(&a, id).await,
        Err(e) => return invalid_link("bestaetigen", e),
    };
    match nl {
        Ok(n) => api(
            StatusCode::OK,
            json!({"ok": true, "newsletter": n.map(|n| n.name)}),
        ),
        Err(e) => failure("Newsletter lesen", e),
    }
}

async fn confirm(
    State(a): St,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let ip = client_ip(&headers, peer, &a.o.installation.proxys());
    let (c, id) = match a
        .o
        .store
        .confirm_abo(&token_body(&body).token, (a.o.clock)(), &ip)
        .await
    {
        Ok(c) => c,
        Err(e) => return invalid_link("bestaetigen", e),
    };
    let kunde = match a.o.store.fuer(c.mandant_id).kunde().await {
        Ok(m) => m,
        Err(e) => return failure("Kunde lesen", e),
    };
    // Beim Wechsel der Adresse gehört der Link zu keinem Newsletter.
    let nl = match id {
        Some(id) => match a.o.store.newsletter(id).await {
            Ok(n) => Some(n),
            Err(e) => return failure("Newsletter lesen", e),
        },
        None => None,
    };
    let thema = nl
        .as_ref()
        .map_or_else(|| kunde.texte(), |n| n.texte(&kunde))
        .topic;
    let liste = nl.as_ref().and_then(Newsletter::liste);
    if let Some(ms) = a.standard_mailserver("Willkommens-Mail", kunde.id).await {
        let ms = nl.as_ref().map_or_else(|| ms.clone(), |n| n.absender(&ms));
        let mail = mailer::welcome_mail(
            &ms.absender_name,
            liste,
            &thema,
            &c,
            &kunde.basis(&a.o.public_url),
        );
        match tokio::time::timeout(
            std::time::Duration::from_secs(30),
            a.o.mailer.send(&ms, mail),
        )
        .await
        {
            Ok(Ok(())) => {}
            // Die Anmeldung gilt trotzdem; die Willkommens-Mail ist nur ein Gruß.
            Ok(Err(e)) => tracing::error!("Willkommens-Mail senden: {e}"),
            Err(e) => tracing::error!("Willkommens-Mail senden: {e}"),
        }
    }
    api(
        StatusCode::OK,
        json!({"ergebnis": "bestaetigt", "newsletter": liste, "thema": thema}),
    )
}

async fn check_unsubscribe(State(a): St, Query(q): Query<TokenParam>) -> Response {
    let nl = match a.o.store.abmeldung(&q.token).await {
        Ok(id) => benannt(&a, id).await,
        Err(e) => return invalid_link("abmelden", e),
    };
    match nl {
        Ok(n) => api(
            StatusCode::OK,
            json!({"ok": true, "newsletter": n.map(|n| n.name)}),
        ),
        Err(e) => failure("Newsletter lesen", e),
    }
}

async fn unsubscribe(State(a): St, body: Bytes) -> Response {
    let b = token_body(&body);
    let r = match a.o.store.abmelden(&b.token, (a.o.clock)(), b.alle).await {
        Ok(r) => r,
        Err(e) => return invalid_link("abmelden", e),
    };
    match benannt(&a, r.newsletter).await {
        Ok(n) => api(
            StatusCode::OK,
            json!({"ergebnis": "abgemeldet", "newsletter": n.map(|n| n.name), "weitere": r.weitere}),
        ),
        Err(e) => failure("Newsletter lesen", e),
    }
}

/// Ein-Klick-Abmeldung (RFC 8058): POST auf den Link aus `List-Unsubscribe`, Token in der URL.
/// Antwortet mit einer kleinen Seite ohne Skript, falls ein Mensch sie sieht.
async fn one_click(State(a): St, Query(q): Query<TokenParam>) -> Response {
    let page = |status: StatusCode, title: &str, text: &str, zur: &str| {
        let html = format!(
            "<!doctype html><html lang=\"de\"><head><meta charset=\"utf-8\">\
             <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\
             <meta name=\"color-scheme\" content=\"light dark\"><title>{title}</title></head>\
             <body><main><h1>{title}</h1><p>{text}</p><p><a href=\"{zur}/anmelden\">Zur Anmeldung</a></p></main></body></html>"
        );
        let mut r = (status, Html(html)).into_response();
        r.headers_mut()
            .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
        r
    };
    match a.o.store.abmelden(&q.token, (a.o.clock)(), false).await {
        Ok(r) => {
            let text = match benannt(&a, r.newsletter).await {
                Ok(Some(n)) => format!(
                    "Von „{}“ bekommen Sie keine E-Mails mehr.",
                    crate::hilfe::html_escape(&n.name)
                ),
                Ok(None) => "Sie erhalten ab jetzt keinen Newsletter mehr von uns.".into(),
                Err(e) => {
                    tracing::error!("Ein-Klick-Abmeldung: Newsletter lesen: {e}");
                    "Sie sind abgemeldet.".into()
                }
            };
            // Weitere Kunden haben ihre Anmeldeseite unter /k/<kennung>/.
            let zur = match a.o.store.fuer(r.contact.mandant_id).kunde().await {
                Ok(m) => m.basis(""),
                Err(_) => String::new(),
            };
            page(StatusCode::OK, "Sie sind abgemeldet", &text, &zur)
        }
        Err(StoreError::NotFound | StoreError::Expired) => page(
            StatusCode::NOT_FOUND,
            "Dieser Link ist nicht mehr gültig",
            "Wir können diesen Abmelde-Link leider nicht zuordnen.",
            "",
        ),
        Err(e @ (StoreError::Db(_) | StoreError::State(_))) => {
            tracing::error!("Ein-Klick-Abmeldung: {e}");
            page(
                StatusCode::SERVICE_UNAVAILABLE,
                "Das hat leider nicht geklappt",
                "Bitte versuchen Sie es später noch einmal.",
                "",
            )
        }
    }
}
