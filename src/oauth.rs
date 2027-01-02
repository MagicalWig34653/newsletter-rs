//! Public MCP endpoint (`/mcp`, Streamable HTTP without SSE) with a built-in OAuth server.
//!
//! Built like thermoctl: protected resource metadata (RFC 9728) and authorization server metadata (RFC 8414),
//! self-registration of clients (RFC 7591, public clients only), code flow with PKCE `S256`, `resource` is required and
//! binds the token to exactly this endpoint. Access tokens are valid for 1 hour, refresh tokens for 30 days and are
//! replaced on every renewal; a reused refresh token or a code exchanged twice blocks the whole sign-in (family).
//!
//! Registration gives a client no right. Rights only arise when a user (concept 2.3, `crate::benutzer`) signs in with
//! their passkey (`crate::passkey`) and consents. Scopes are the rights `assistent.lesen` (report, list) and
//! `assistent.versenden` (everything else); a token only carries rights the user has themselves, and every request
//! checks block and rights anew.
//!
//! Approving a send still needs the code from the test mail (see `crate::mcp`).

use axum::body::Bytes;
use axum::extract::{Query, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{Html, IntoResponse, Redirect, Response};
use base64::Engine;
use chrono::{DateTime, Duration, NaiveDateTime, Utc};
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::Digest;
use sqlx::Row;
use std::collections::HashMap;
use std::sync::Arc;

use crate::store::Store;
use crate::web::App;

/// All scopes in a fixed order; also rights of the user groups.
pub const SCOPES: [&str; 2] = ["assistent.lesen", "assistent.versenden"];

const CODE_TTL_MIN: i64 = 5;
const ACCESS_TTL_S: i64 = 3600;
const REFRESH_TTL_D: i64 = 30;
const MAX_CLIENTS: i64 = 1000;
const MAX_REDIRECTS: usize = 10;
const MAX_FELD: usize = 512;
/// Size of a request to /mcp (drafts with HTML).
pub const MAX_MCP_BODY: usize = 1024 * 1024;

type St = State<Arc<App>>;

fn b64(bytes: &[u8]) -> String {
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(bytes)
}

/// Public addresses, derived from `NEWSLETTER_PUBLIC_URL`.
pub(crate) struct Adressen {
    pub issuer: String,
    pub resource: String,
}

impl Adressen {
    pub fn neu(public_url: &str) -> Self {
        let issuer = public_url.trim_end_matches('/').to_string();
        Adressen {
            resource: format!("{issuer}/mcp"),
            issuer,
        }
    }
    fn metadaten_url(&self) -> String {
        format!("{}/.well-known/oauth-protected-resource/mcp", self.issuer)
    }
}

fn mcp_an(a: &App) -> bool {
    a.o.installation.mcp_http()
}

fn json_no_store(status: StatusCode, v: Value) -> Response {
    let mut r = (status, axum::Json(v)).into_response();
    r.headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    r
}

fn nicht_da() -> Response {
    (StatusCode::NOT_FOUND, "Nicht gefunden").into_response()
}

// ---------------------------------------------------------------------------------------------
// Metadata
// ---------------------------------------------------------------------------------------------

pub(crate) async fn resource_metadata(State(a): St) -> Response {
    if !mcp_an(&a) {
        return nicht_da();
    }
    let ad = &a.adressen;
    json_no_store(
        StatusCode::OK,
        json!({
            "resource": ad.resource,
            "authorization_servers": [ad.issuer],
            "scopes_supported": SCOPES,
            "bearer_methods_supported": ["header"],
            "resource_name": "Newsletter",
        }),
    )
}

pub(crate) async fn server_metadata(State(a): St) -> Response {
    if !mcp_an(&a) {
        return nicht_da();
    }
    let i = &a.adressen.issuer;
    json_no_store(
        StatusCode::OK,
        json!({
            "issuer": i,
            "authorization_endpoint": format!("{i}/oauth/authorize"),
            "token_endpoint": format!("{i}/oauth/token"),
            "registration_endpoint": format!("{i}/oauth/register"),
            "revocation_endpoint": format!("{i}/oauth/revoke"),
            "response_types_supported": ["code"],
            "grant_types_supported": ["authorization_code", "refresh_token"],
            "code_challenge_methods_supported": ["S256"],
            "token_endpoint_auth_methods_supported": ["none"],
            "revocation_endpoint_auth_methods_supported": ["none"],
            "scopes_supported": SCOPES,
            "authorization_response_iss_parameter_supported": true,
        }),
    )
}

// ---------------------------------------------------------------------------------------------
// Registration (RFC 7591)
// ---------------------------------------------------------------------------------------------

#[derive(Deserialize, Default)]
#[serde(default)]
struct Registrierung {
    client_name: Option<String>,
    redirect_uris: Vec<String>,
    token_endpoint_auth_method: Option<String>,
    grant_types: Option<Vec<String>>,
    response_types: Option<Vec<String>>,
}

/// Redirect address: https, or http only for the own machine (Claude Code, desktop apps).
fn redirect_ok(u: &str) -> bool {
    if u.len() > MAX_FELD {
        return false;
    }
    let Ok(url) = url::Url::parse(u) else {
        return false;
    };
    if url.fragment().is_some() || !url.username().is_empty() || url.password().is_some() {
        return false;
    }
    match url.scheme() {
        "https" => url.host_str().is_some(),
        "http" => matches!(
            url.host(),
            Some(url::Host::Domain("localhost"))
                | Some(url::Host::Ipv4(std::net::Ipv4Addr::LOCALHOST))
                | Some(url::Host::Ipv6(std::net::Ipv6Addr::LOCALHOST))
        ),
        _ => false,
    }
}

fn reg_fehler(text: &str) -> Response {
    json_no_store(
        StatusCode::BAD_REQUEST,
        json!({"error": "invalid_client_metadata", "error_description": text}),
    )
}

pub(crate) async fn register(
    State(a): St,
    axum::extract::ConnectInfo(peer): axum::extract::ConnectInfo<std::net::SocketAddr>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    if !mcp_an(&a) {
        return nicht_da();
    }
    let now = (a.o.clock)();
    let ip = crate::web::client_ip(&headers, peer, &a.o.installation.proxys());
    if !a.allow_n(
        &format!("register {}", crate::web::limit_key(&ip)),
        20,
        Duration::hours(1),
        now,
    ) {
        return json_no_store(
            StatusCode::TOO_MANY_REQUESTS,
            json!({"error": "temporarily_unavailable"}),
        );
    }
    let Ok(r) = serde_json::from_slice::<Registrierung>(&body) else {
        return reg_fehler("kein gültiges JSON");
    };
    if r.redirect_uris.is_empty() || r.redirect_uris.len() > MAX_REDIRECTS {
        return reg_fehler("redirect_uris: 1 bis 10 Adressen");
    }
    if let Some(u) = r.redirect_uris.iter().find(|u| !redirect_ok(u)) {
        return reg_fehler(&format!(
            "redirect_uri nicht erlaubt (https oder http://localhost, ohne Fragment): {u}"
        ));
    }
    if r.token_endpoint_auth_method
        .as_deref()
        .is_some_and(|m| m != "none")
    {
        return reg_fehler("nur öffentliche Clients (token_endpoint_auth_method none)");
    }
    if r.grant_types.as_ref().is_some_and(|g| {
        g.iter()
            .any(|t| t != "authorization_code" && t != "refresh_token")
    }) {
        return reg_fehler("grant_types: authorization_code und refresh_token");
    }
    if r.response_types
        .as_ref()
        .is_some_and(|g| g.iter().any(|t| t != "code"))
    {
        return reg_fehler("response_types: code");
    }
    let name: String = r
        .client_name
        .unwrap_or_default()
        .chars()
        .filter(|c| !c.is_control())
        .take(200)
        .collect();
    let name = if name.trim().is_empty() {
        "Unbenannter Client".to_string()
    } else {
        name.trim().to_string()
    };
    let pool = a.o.store.pool();
    // Never-used clients are removed after a day; beyond that a fixed upper limit.
    let alt = (now - Duration::days(1)).naive_utc();
    let res = async {
        sqlx::query("DELETE FROM oauth_clients WHERE last_used_at IS NULL AND created_at < ?")
            .bind(alt)
            .execute(pool)
            .await?;
        let n: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM oauth_clients")
            .fetch_one(pool)
            .await?;
        if n >= MAX_CLIENTS {
            return Ok(None);
        }
        let id = crate::links::new_token();
        sqlx::query(
            "INSERT INTO oauth_clients (id, name, redirect_uris, created_at) VALUES (?, ?, ?, ?)",
        )
        .bind(&id)
        .bind(&name)
        .bind(serde_json::to_string(&r.redirect_uris).unwrap_or_default())
        .bind(now.naive_utc())
        .execute(pool)
        .await?;
        Ok::<_, sqlx::Error>(Some(id))
    }
    .await;
    match res {
        Ok(Some(id)) => {
            tracing::info!(event = "oauth.register", client = %id, "client registered");
            json_no_store(
                StatusCode::CREATED,
                json!({
                    "client_id": id,
                    "client_id_issued_at": now.timestamp(),
                    "client_name": name,
                    "redirect_uris": r.redirect_uris,
                    "token_endpoint_auth_method": "none",
                    "grant_types": ["authorization_code", "refresh_token"],
                    "response_types": ["code"],
                }),
            )
        }
        Ok(None) => json_no_store(
            StatusCode::TOO_MANY_REQUESTS,
            json!({"error": "temporarily_unavailable"}),
        ),
        Err(e) => {
            tracing::error!("oauth.register: {e}");
            json_no_store(
                StatusCode::SERVICE_UNAVAILABLE,
                json!({"error": "temporarily_unavailable"}),
            )
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Sign-in and consent
// ---------------------------------------------------------------------------------------------

struct Client {
    id: String,
    name: String,
    redirect_uris: Vec<String>,
}

async fn client(store: &Store, id: &str) -> Result<Option<Client>, sqlx::Error> {
    if id.is_empty() || id.len() > 64 {
        return Ok(None);
    }
    let row = sqlx::query("SELECT id, name, redirect_uris FROM oauth_clients WHERE id = ?")
        .bind(id)
        .fetch_optional(store.pool())
        .await?;
    Ok(row.map(|r| Client {
        id: r.get("id"),
        name: r.get("name"),
        redirect_uris: serde_json::from_str(&r.get::<String, _>("redirect_uris"))
            .unwrap_or_default(),
    }))
}

/// Checked request to /oauth/authorize.
struct Anfrage {
    client: Client,
    redirect_uri: String,
    code_challenge: String,
    state: Option<String>,
    /// Requested scopes; empty = all the user has.
    scopes: Vec<String>,
}

enum AnfrageFehler {
    /// Without a valid client or redirect: only a page, no redirect.
    Seite(&'static str),
    /// Error back to the client.
    Zurueck {
        redirect_uri: String,
        state: Option<String>,
        error: &'static str,
        text: &'static str,
    },
    Db(sqlx::Error),
}

fn pkce_ok(s: &str) -> bool {
    (43..=128).contains(&s.len())
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-._~".contains(&b))
}

async fn pruefe_anfrage(a: &App, p: &HashMap<String, String>) -> Result<Anfrage, AnfrageFehler> {
    let get = |k: &str| p.get(k).map(String::as_str).unwrap_or_default();
    let client = client(&a.o.store, get("client_id"))
        .await
        .map_err(AnfrageFehler::Db)?
        .ok_or(AnfrageFehler::Seite(
            "Diese Anwendung ist hier nicht angemeldet. Bitte die Verbindung in der Anwendung neu einrichten.",
        ))?;
    let redirect_uri = match p.get("redirect_uri") {
        Some(u) if client.redirect_uris.iter().any(|r| r == u) => u.clone(),
        None if client.redirect_uris.len() == 1 => client.redirect_uris[0].clone(),
        _ => {
            return Err(AnfrageFehler::Seite(
                "Die Rücksprungadresse passt nicht zu dieser Anwendung.",
            ));
        }
    };
    let state = p
        .get("state")
        .filter(|s| !s.is_empty())
        .map(|s| s.chars().take(MAX_FELD).collect());
    let zurueck = |error, text| AnfrageFehler::Zurueck {
        redirect_uri: redirect_uri.clone(),
        state: state.clone(),
        error,
        text,
    };
    if get("response_type") != "code" {
        return Err(zurueck(
            "unsupported_response_type",
            "nur response_type=code",
        ));
    }
    if get("code_challenge_method") != "S256" || !pkce_ok(get("code_challenge")) {
        return Err(zurueck("invalid_request", "PKCE mit S256 ist Pflicht"));
    }
    if get("resource") != a.adressen.resource {
        return Err(zurueck(
            "invalid_target",
            "resource muss der MCP-Endpunkt sein",
        ));
    }
    let scopes: Vec<String> = get("scope").split_whitespace().map(String::from).collect();
    if scopes.iter().any(|s| !SCOPES.contains(&s.as_str())) {
        return Err(zurueck("invalid_scope", "unbekannter Scope"));
    }
    Ok(Anfrage {
        client,
        redirect_uri,
        code_challenge: get("code_challenge").to_string(),
        state,
        scopes,
    })
}

fn zurueck_url(redirect_uri: &str, pairs: &[(&str, &str)]) -> String {
    let mut u = url::Url::parse(redirect_uri).expect("geprüfte Adresse");
    {
        let mut q = u.query_pairs_mut();
        for (k, v) in pairs {
            q.append_pair(k, v);
        }
    }
    u.to_string()
}

fn weiter(url: &str) -> Response {
    let mut r = Redirect::to(url).into_response();
    r.headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    r
}

fn fehler_zurueck(f: AnfrageFehler, issuer: &str) -> Response {
    match f {
        AnfrageFehler::Seite(t) => seite(StatusCode::BAD_REQUEST, "Anmeldung nicht möglich", t),
        AnfrageFehler::Zurueck {
            redirect_uri,
            state,
            error,
            text,
        } => {
            let mut p = vec![
                ("error", error),
                ("error_description", text),
                ("iss", issuer),
            ];
            if let Some(s) = &state {
                p.push(("state", s));
            }
            weiter(&zurueck_url(&redirect_uri, &p))
        }
        AnfrageFehler::Db(e) => {
            tracing::error!("oauth.authorize: {e}");
            seite(
                StatusCode::SERVICE_UNAVAILABLE,
                "Das hat leider nicht geklappt",
                "Bitte später noch einmal versuchen.",
            )
        }
    }
}

/// The general policy plus the own heading font.
fn oauth_csp() -> String {
    crate::web::CSP.replace(
        "img-src 'self' data:;",
        "img-src 'self' data:; font-src 'self';",
    )
}

fn html_antwort(status: StatusCode, html: String) -> Response {
    let mut r = (status, Html(html)).into_response();
    let h = r.headers_mut();
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    h.insert("x-frame-options", HeaderValue::from_static("DENY"));
    // With „no-referrer“ browsers send `Origin: null` for the form and the check in `authorize_post` rejects it.
    // „same-origin“ names the origin only to the own site.
    h.insert("referrer-policy", HeaderValue::from_static("same-origin"));
    if let Ok(v) = HeaderValue::from_str(&oauth_csp()) {
        h.insert(header::CONTENT_SECURITY_POLICY, v);
    }
    r
}

/// Sign-in page with form. After submitting, the server redirects to the client's redirect address, and browsers check
/// this target against `form-action`, too; therefore exactly its origin is additionally allowed (checked in
/// `redirect_ok`: https or http://localhost).
fn formular_antwort(status: StatusCode, html: String, an: &Anfrage) -> Response {
    let mut r = html_antwort(status, html);
    let ziel = url::Url::parse(&an.redirect_uri)
        .map(|u| u.origin().ascii_serialization())
        .unwrap_or_default();
    let csp = if ziel.starts_with("http") {
        oauth_csp().replace(
            "form-action 'self';",
            &format!("form-action 'self' {ziel};"),
        )
    } else {
        oauth_csp()
    };
    if let Ok(v) = HeaderValue::from_str(&csp) {
        r.headers_mut().insert(header::CONTENT_SECURITY_POLICY, v);
    }
    r
}

fn rahmen(title: &str, inhalt: &str) -> String {
    format!(
        "<!doctype html><html lang=\"de\"><head><meta charset=\"utf-8\">\
         <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\
         <meta name=\"color-scheme\" content=\"light dark\"><title>{t}</title>\
         <link rel=\"icon\" type=\"image/png\" sizes=\"16x16\" href=\"/admin/icon/favicon-16.png\">\
         <link rel=\"icon\" type=\"image/png\" sizes=\"32x32\" href=\"/admin/icon/favicon-32.png\">\
         <link rel=\"apple-touch-icon\" sizes=\"180x180\" href=\"/admin/icon/apple-touch-icon.png\">\
         <link rel=\"stylesheet\" href=\"/oauth/stil.css\"></head>\
         <body><main class=\"oauth\"><p class=\"marke\">Newsletter-Verwaltung</p>\
         <section class=\"karte\"><h1>{t}</h1>{inhalt}</section></main></body></html>",
        t = crate::util::html_escape(title)
    )
}

fn seite(status: StatusCode, title: &str, text: &str) -> Response {
    html_antwort(
        status,
        rahmen(title, &format!("<p>{}</p>", crate::util::html_escape(text))),
    )
}

fn scope_text(s: &str) -> &'static str {
    match s {
        "assistent.lesen" => "Newsletter und Versandberichte ansehen",
        "assistent.versenden" => {
            "Newsletter-Entwürfe anlegen, Test-Mails schicken, Versand freigeben (nur mit dem Code aus der Test-Mail), anhalten und fortsetzen"
        }
        _ => "",
    }
}

/// `zweiter_schritt`: (identifier of the sign-in, code from the app instead of from the mail).
async fn formular(
    a: &App,
    an: &Anfrage,
    p: &HashMap<String, String>,
    fehler: Option<&str>,
    zweiter_schritt: Option<(&str, bool)>,
) -> String {
    let absender = a.absender_name(crate::mailserver::MANDANT).await;
    let ziel = url::Url::parse(&an.redirect_uri)
        .ok()
        .and_then(|u| u.host_str().map(String::from))
        .unwrap_or_default();
    let gewuenscht: Vec<&str> = if an.scopes.is_empty() {
        SCOPES.to_vec()
    } else {
        an.scopes.iter().map(String::as_str).collect()
    };
    let rechte: String = gewuenscht
        .iter()
        .map(|s| format!("<li>{}</li>", crate::util::html_escape(scope_text(s))))
        .collect();
    let verborgen: String = [
        "response_type",
        "client_id",
        "redirect_uri",
        "code_challenge",
        "code_challenge_method",
        "resource",
        "scope",
        "state",
    ]
    .iter()
    .filter_map(|k| {
        p.get(*k).map(|v| {
            format!(
                "<input type=\"hidden\" name=\"{k}\" value=\"{}\">",
                crate::util::html_escape(v)
            )
        })
    })
    .collect();
    let fehler = fehler
        .map(|f| {
            format!(
                "<div class=\"fehler\" role=\"alert\">{WARNUNG}<span>{}</span></div>",
                crate::util::html_escape(f)
            )
        })
        .unwrap_or_default();
    let anmeldung = match zweiter_schritt {
        Some((vorgang, app)) => code_formular(&verborgen, vorgang, app),
        None => anmelde_formular(&verborgen),
    };
    let skript = if zweiter_schritt.is_some() {
        "<script src=\"/oauth/code.js\"></script>"
    } else {
        "<script src=\"/oauth/passkey.js\"></script>"
    };
    rahmen(
        "Assistent verbinden",
        &format!(
            "<p><strong>{name}</strong> möchte im Newsletter von {absender} für Sie arbeiten. \
             Danach geht es zurück zu <strong>{ziel}</strong>.</p>\
             <p>Erlaubt wird nur, was Ihre Benutzergruppe darf:</p><ul>{rechte}</ul>\
             <p class=\"hinweis\">Den Namen der Anwendung hat sie selbst angegeben. Verbinden Sie nur, wenn \
             Sie das gerade selbst angestoßen haben.</p>{fehler}\
             {anmeldung}\
             <form method=\"post\" action=\"/oauth/authorize\">{verborgen}\
             <button type=\"submit\" name=\"entscheidung\" value=\"ablehnen\" class=\"zweitrangig\">\
             Ablehnen</button>\
             </form>\
             {skript}",
            name = crate::util::html_escape(&an.client.name),
            absender = crate::util::html_escape(&absender),
        ),
    )
}

/// E-mail and password, the passkey below: order and weight as on the sign-in page of the administration.
fn anmelde_formular(verborgen: &str) -> String {
    format!(
        "<div class=\"fehler\" role=\"alert\" id=\"passkey-meldung\" hidden>{WARNUNG}<span></span></div>\
         <form method=\"post\" action=\"/oauth/authorize\">{verborgen}\
         <input type=\"hidden\" name=\"entscheidung\" value=\"zulassen\">\
         <label for=\"email\">E-Mail-Adresse</label>\
         <input id=\"email\" type=\"email\" name=\"email\" autocomplete=\"username\" required>\
         <label for=\"passwort\">Passwort</label>\
         <input id=\"passwort\" type=\"password\" name=\"passwort\" autocomplete=\"current-password\" required>\
         <button type=\"submit\" class=\"primaer\">Anmelden und verbinden</button>\
         </form>\
         <p class=\"oder\">Lieber ohne Passwort?</p>\
         <form method=\"post\" action=\"/oauth/authorize\" id=\"passkey-form\">{verborgen}\
         <input type=\"hidden\" name=\"entscheidung\" value=\"zulassen\">\
         <input type=\"hidden\" name=\"passkey\" value=\"\">\
         <button type=\"button\" id=\"passkey-knopf\" class=\"zweitrangig\">{SCHLUESSEL}\
         Mit Passkey anmelden und verbinden</button>\
         <noscript><p>Für die Anmeldung mit Passkey braucht diese Seite JavaScript.</p></noscript>\
         </form>"
    )
}

fn code_formular(verborgen: &str, vorgang: &str, app: bool) -> String {
    let schritte = "<div class=\"schritte\" role=\"group\" aria-label=\"Anmeldung, Schritt 2 von 2\">\
         <span class=\"schritt erledigt\"><span class=\"nummer\">✓</span>Anmelden</span><span class=\"linie\"></span>\
         <span class=\"schritt aktiv\" aria-current=\"step\"><span class=\"nummer\">2</span>Bestätigen</span></div>";
    let auto = if app { " data-auto=\"1\"" } else { "" };
    let (hinweis, feld, merken, hilfe, wechsel) = if app {
        (
            "Bitte den Code aus Ihrer Authenticator-App eingeben.",
            "Code aus der App",
            "",
            "Nach der sechsten Ziffer wird der Code automatisch geprüft. Einfügen ist auch möglich.",
            "<button type=\"button\" class=\"textlink wechsel\" id=\"code-wechsel\" hidden>Wiederherstellungscode verwenden</button>",
        )
    } else {
        (
            "Wir haben Ihnen einen sechsstelligen Code per E-Mail geschickt. Er gilt 10 Minuten.",
            "Code aus der E-Mail",
            "<label class=\"haken\"><input type=\"checkbox\" name=\"merken\" value=\"1\"> \
             Dieses Gerät 90 Tage merken</label>\
             <p class=\"hinweis\">Nur an Ihrem eigenen Gerät.</p>",
            "Keine E-Mail? Schauen Sie im Spam-Ordner \
             nach. Für einen neuen Code gehen Sie zurück zur Anmeldung und melden sich noch einmal an.",
            "",
        )
    };
    format!(
        "{schritte}<p>{hinweis}</p>\
         <form method=\"post\" action=\"/oauth/authorize\">{verborgen}\
         <input type=\"hidden\" name=\"entscheidung\" value=\"zulassen\">\
         <input type=\"hidden\" name=\"vorgang\" value=\"{vorgang}\">\
         <label for=\"code\" id=\"code-titel\">{feld}</label>\
         <div class=\"code-area\" id=\"code-area\"{auto}>\
         <input id=\"code\" name=\"code\" inputmode=\"numeric\" autocomplete=\"one-time-code\" spellcheck=\"false\" \
         aria-describedby=\"code-hilfe\" required>\
         <div class=\"code-boxes\" aria-hidden=\"true\"><span class=\"code-box\"></span><span class=\"code-box\"></span>\
         <span class=\"code-box\"></span><span class=\"code-box\"></span><span class=\"code-box\"></span>\
         <span class=\"code-box\"></span></div></div>\
         <p class=\"hinweis\" id=\"code-hilfe\" role=\"status\" aria-live=\"polite\">{hilfe}</p>{wechsel}{merken}\
         <button type=\"submit\" class=\"primaer\" id=\"code-senden\">Anmelden und verbinden</button>\
         </form>\
         <form method=\"get\" action=\"/oauth/authorize\">{verborgen}\
         <button type=\"submit\" class=\"textlink\">Zurück zur Anmeldung</button>\
         </form>",
        vorgang = crate::util::html_escape(vorgang),
    )
}

pub(crate) async fn authorize_get(
    State(a): St,
    Query(p): Query<HashMap<String, String>>,
) -> Response {
    if !mcp_an(&a) {
        return nicht_da();
    }
    match pruefe_anfrage(&a, &p).await {
        Ok(an) => formular_antwort(StatusCode::OK, formular(&a, &an, &p, None, None).await, &an),
        Err(f) => fehler_zurueck(f, &a.adressen.issuer),
    }
}

fn db(e: crate::store::StoreError) -> sqlx::Error {
    match e {
        crate::store::StoreError::Db(e) => e,
        e => sqlx::Error::Protocol(e.to_string()),
    }
}

enum Angemeldet {
    /// Person and, if applicable, the cookie for the remembered device.
    Ja(u64, Option<HeaderValue>),
    /// Form once more: status, error text, second step (identifier, code from the app).
    Noch(StatusCode, Option<String>, Option<(String, bool)>),
}

const NICHT_GEKLAPPT: &str = "Die Anmeldung hat nicht geklappt. Bitte noch einmal versuchen.";

/// The same check including lockout as the sign-in of the administration: passkey, or e-mail and password with the code
/// from mail or app. The reason for a rejection only goes to the log.
async fn anmeldung_im_formular(
    a: &App,
    ip: &str,
    h: &HeaderMap,
    p: &HashMap<String, String>,
) -> Result<Angemeldet, sqlx::Error> {
    use crate::verwaltung::{Anmeldefehler, zugang};
    let get = |k: &str| p.get(k).map(String::as_str).unwrap_or_default();
    let abgelehnt = |e: Anmeldefehler,
                     falsch: &str,
                     schritt: Option<(String, bool)>|
     -> Result<Angemeldet, sqlx::Error> {
        // Back to the second step only after a wrong input, not after a lockout or outage.
        let schritt = schritt.filter(|_| matches!(e, Anmeldefehler::Abgelehnt));
        let (status, text) = e.antwort(falsch).map_err(db)?;
        Ok(Angemeldet::Noch(status, Some(text), schritt))
    };
    if !get("vorgang").is_empty() {
        let vorgang = get("vorgang");
        return match zugang::code_anmelden(a, ip, vorgang, get("code")).await {
            Ok((uid, app)) => {
                let cookie =
                    zugang::geraet_nach_anmeldung(a, h, uid, app, !get("merken").is_empty())
                        .await
                        .map_err(db)?;
                Ok(Angemeldet::Ja(uid, cookie))
            }
            Err(e) => {
                let offen = crate::anmeldung::vorgang(&a.o.store, vorgang, (a.o.clock)())
                    .await
                    .map_err(db)?
                    .map(|(_, _, hash)| (vorgang.to_string(), hash.is_none()));
                abgelehnt(e, zugang::CODE_FALSCH, offen)
            }
        };
    }
    if !get("email").is_empty() {
        let geraete = zugang::geraete_tokens(h);
        return match zugang::passwort_anmelden(a, ip, get("email"), get("passwort"), &geraete).await
        {
            Ok(zugang::Schritt::Fertig(uid)) => Ok(Angemeldet::Ja(uid, None)),
            Ok(zugang::Schritt::Code(v)) => {
                Ok(Angemeldet::Noch(StatusCode::OK, None, Some((v, false))))
            }
            Ok(zugang::Schritt::ZweiteStufe(v)) => {
                Ok(Angemeldet::Noch(StatusCode::OK, None, Some((v, true))))
            }
            Err(e) => abgelehnt(e, zugang::FALSCH, None),
        };
    }
    let nein = Ok(Angemeldet::Noch(
        StatusCode::UNAUTHORIZED,
        Some(NICHT_GEKLAPPT.to_string()),
        None,
    ));
    let Some(rp) = a.o.passkey.as_ref() else {
        return nein;
    };
    let Ok(cred) = serde_json::from_str::<Value>(get("passkey")) else {
        return nein;
    };
    match crate::verwaltung::passkey_anmelden(a, rp, ip, &cred).await {
        Ok(uid) => Ok(Angemeldet::Ja(uid, None)),
        Err(e) => abgelehnt(e, NICHT_GEKLAPPT, None),
    }
}

/// Script of the sign-in page (own file because the content policy allows no embedded scripts). Key symbol as on the
/// sign-in page of the administration (Lucide „key-round“).
const SCHLUESSEL: &str = "<svg aria-hidden=\"true\" width=\"16\" height=\"16\" viewBox=\"0 0 24 24\" \
     fill=\"none\" stroke=\"currentColor\" stroke-width=\"2\" stroke-linecap=\"round\" stroke-linejoin=\"round\">\
     <path d=\"M2.586 17.414A2 2 0 0 0 2 18.828V21a1 1 0 0 0 1 1h3a1 1 0 0 0 1-1v-1a1 1 0 0 1 1-1h1a1 1 0 0 0 \
     1-1v-1a1 1 0 0 1 1-1h.172a2 2 0 0 0 1.414-.586l.814-.814a6.5 6.5 0 1 0-4-4z\"/>\
     <circle cx=\"16.5\" cy=\"7.5\" r=\".5\" fill=\"currentColor\"/></svg>";

/// Warning symbol of the error messages as in the administration (Lucide „circle-alert“).
const WARNUNG: &str = "<svg class=\"fehler-symbol\" aria-hidden=\"true\" width=\"16\" height=\"16\" \
     viewBox=\"0 0 24 24\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"2\" stroke-linecap=\"round\" \
     stroke-linejoin=\"round\"><circle cx=\"12\" cy=\"12\" r=\"10\"/><line x1=\"12\" x2=\"12\" y1=\"8\" y2=\"12\"/>\
     <line x1=\"12\" x2=\"12.01\" y1=\"16\" y2=\"16\"/></svg>";

/// Styling of the OAuth pages like the sign-in of the administration (card, buttons, light and dark). Own file because
/// the CSP forbids embedded styles.
const STIL_CSS: &str = include_str!("oauth.css");

const HEADING_FONT: &[u8] =
    include_bytes!("../frontend/src/verwaltung/fonts/national-park-latin-wght-normal.woff2");

pub(crate) async fn heading_font() -> Response {
    let mut r = HEADING_FONT.into_response();
    let h = r.headers_mut();
    h.insert(header::CONTENT_TYPE, HeaderValue::from_static("font/woff2"));
    h.insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("max-age=86400"),
    );
    r
}

pub(crate) async fn stil_css() -> Response {
    let mut r = STIL_CSS.into_response();
    let h = r.headers_mut();
    h.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/css; charset=utf-8"),
    );
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-cache"));
    r
}

const PASSKEY_JS: &str = r#"(function(){
var f=document.getElementById('passkey-form'),k=document.getElementById('passkey-knopf'),m=document.getElementById('passkey-meldung');
if(!f||!k)return;
function bin(s){s=s.replace(/-/g,'+').replace(/_/g,'/');var r=atob(s),a=new Uint8Array(r.length);for(var i=0;i<r.length;i++)a[i]=r.charCodeAt(i);return a.buffer}
function txt(b){var a=new Uint8Array(b),s='';for(var i=0;i<a.length;i++)s+=String.fromCharCode(a[i]);return btoa(s).replace(/\+/g,'-').replace(/\//g,'_').replace(/=+$/,'')}
k.addEventListener('click',async function(){
var t=m.querySelector('span');
function zeige(x){t.textContent=x;m.hidden=!x}
zeige('');k.disabled=true;
try{
if(!window.PublicKeyCredential)throw new Error('Dieser Browser kann keine Passkeys. Bitte einen aktuellen Browser verwenden.');
var r=await fetch('/oauth/passkey/optionen',{method:'POST',headers:{'Content-Type':'application/json'},body:'{}'});
var o=await r.json();
if(!r.ok)throw new Error(o.fehler||'Das hat nicht geklappt. Bitte noch einmal versuchen.');
o.challenge=bin(o.challenge);
var c=await navigator.credentials.get({publicKey:o});
var x=c.response;
f.elements.passkey.value=JSON.stringify({id:c.id,rawId:txt(c.rawId),type:c.type,response:{clientDataJSON:txt(x.clientDataJSON),authenticatorData:txt(x.authenticatorData),signature:txt(x.signature),userHandle:x.userHandle?txt(x.userHandle):null}});
f.submit();
}catch(e){
zeige((e&&e.name==='NotAllowedError')?'Der Vorgang wurde abgebrochen oder hat zu lange gedauert. Bitte noch einmal versuchen.':((e&&e.name==='Error'&&e.message)||'Das hat nicht geklappt. Bitte noch einmal versuchen.'));
k.disabled=false;
}});
})();
"#;

/// The six boxes of the code entry (model: auth.js of the Fleet sign-in): the real field stays, the boxes only mirror
/// its content; after the sixth digit the form submits by itself.
const CODE_JS: &str = r#"(function(){
var a=document.getElementById('code-area'),c=document.getElementById('code'),f=c&&c.form;
if(!a||!f)return;
document.documentElement.classList.add('js');
var b=a.querySelectorAll('.code-box'),w=document.getElementById('code-wechsel'),t=document.getElementById('code-titel'),h=document.getElementById('code-hilfe');
var s=document.getElementById('code-senden'),an=false,tm=null,hilfe=h.textContent,titel=t.textContent,text=s.textContent;
function sync(){for(var i=0;i<b.length;i++){var d=c.value[i]||'';b[i].textContent=d;b[i].classList.toggle('filled',i<c.value.length);
var k=c.selectionStart===null?c.value.length:c.selectionStart;b[i].classList.toggle('current',i===Math.min(k,5));}}
function ziffern(){return !a.classList.contains('wh')}
c.addEventListener('input',function(){
if(ziffern())c.value=c.value.replace(/\D/g,'').slice(0,6);
sync();clearTimeout(tm);
if(a.dataset.auto&&ziffern()&&c.value.length===6&&!an)tm=setTimeout(function(){if(c.value.length===6&&!an){an=true;a.classList.add('pruefend');c.readOnly=true;h.textContent='Code wird geprüft …';s.textContent='Code wird geprüft …';f.requestSubmit(s)}},220);
});
['focus','click','keyup','select'].forEach(function(n){c.addEventListener(n,sync)});
if(w){w.hidden=false;w.addEventListener('click',function(){
var wh=a.classList.toggle('wh');c.value='';c.inputMode=wh?'text':'numeric';
c.setAttribute('autocapitalize',wh?'characters':'none');
t.textContent=wh?'Wiederherstellungscode':titel;h.textContent=wh?'Einer der Codes, die Sie beim Einschalten der zweiten Stufe notiert haben. Jeder gilt nur einmal.':hilfe;
w.textContent=wh?'Lieber den Code aus der App eingeben':'Wiederherstellungscode verwenden';sync();c.focus();});}
window.addEventListener('pageshow',function(e){if(e.persisted){an=false;c.readOnly=false;a.classList.remove('pruefend');c.value='';s.textContent=text;h.textContent=hilfe;sync()}});
sync();
})();
"#;

pub(crate) async fn code_js() -> Response {
    let mut r = CODE_JS.into_response();
    let h = r.headers_mut();
    h.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/javascript; charset=utf-8"),
    );
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-cache"));
    r
}

pub(crate) async fn passkey_js() -> Response {
    let mut r = PASSKEY_JS.into_response();
    let h = r.headers_mut();
    h.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/javascript; charset=utf-8"),
    );
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-cache"));
    r
}

/// Arguments for `navigator.credentials.get()` on the sign-in page.
pub(crate) async fn passkey_optionen(
    State(a): St,
    axum::extract::ConnectInfo(peer): axum::extract::ConnectInfo<std::net::SocketAddr>,
    headers: HeaderMap,
) -> Response {
    if !mcp_an(&a) {
        return nicht_da();
    }
    if let Some(o) = headers.get(header::ORIGIN)
        && o.as_bytes() != a.origin.as_bytes()
    {
        return json_no_store(
            StatusCode::FORBIDDEN,
            json!({"fehler": "Fremder Ursprung."}),
        );
    }
    let Some(rp) = a.o.passkey.as_ref() else {
        return json_no_store(
            StatusCode::SERVICE_UNAVAILABLE,
            json!({"fehler": "Die Anmeldung mit Passkey ist auf diesem Server nicht eingerichtet."}),
        );
    };
    let now = (a.o.clock)();
    let ip = crate::web::client_ip(&headers, peer, &a.o.installation.proxys());
    if !a.allow_n(
        &format!("oauth-login {}", crate::web::limit_key(&ip)),
        10,
        Duration::minutes(1),
        now,
    ) {
        return json_no_store(
            StatusCode::TOO_MANY_REQUESTS,
            json!({"fehler": "Zu viele Versuche. Bitte eine Minute warten."}),
        );
    }
    match crate::passkey::anmeldung_beginnen(&a.o.store, rp, now).await {
        Ok(o) => json_no_store(StatusCode::OK, o),
        Err(e) => {
            tracing::error!("oauth.passkey: {e}");
            json_no_store(
                StatusCode::SERVICE_UNAVAILABLE,
                json!({"fehler": "Bitte später noch einmal versuchen."}),
            )
        }
    }
}

/// Current assistant rights of an active user (empty if blocked or unknown): the sum over their customers. Whether a
/// tool is allowed for a particular customer is checked by `mcp::Server`.
async fn rechte(store: &Store, user_id: u64) -> Result<Vec<String>, sqlx::Error> {
    let mut r = Vec::new();
    for (kunde, _) in crate::benutzer::mandanten_von(store, user_id)
        .await
        .map_err(db)?
    {
        r.extend(
            crate::benutzer::rechte(&store.fuer(kunde), user_id)
                .await
                .map_err(db)?,
        );
    }
    Ok(SCOPES
        .iter()
        .filter(|s| r.iter().any(|x| x == *s))
        .map(|s| s.to_string())
        .collect())
}

/// Intersection of request (empty = everything) and rights, in a fixed order.
fn gewaehrt(wunsch: &[String], rechte: &[String]) -> Vec<String> {
    SCOPES
        .iter()
        .filter(|s| rechte.iter().any(|r| r == *s))
        .filter(|s| wunsch.is_empty() || wunsch.iter().any(|w| w == *s))
        .map(|s| s.to_string())
        .collect()
}

pub(crate) async fn authorize_post(
    State(a): St,
    axum::extract::ConnectInfo(peer): axum::extract::ConnectInfo<std::net::SocketAddr>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    if !mcp_an(&a) {
        return nicht_da();
    }
    if let Some(o) = headers.get(header::ORIGIN)
        && o.as_bytes() != a.origin.as_bytes()
    {
        tracing::warn!("oauth.authorize from a foreign origin rejected: {o:?}");
        return seite(
            StatusCode::FORBIDDEN,
            "Anmeldung nicht möglich",
            "Bitte die Anmeldung direkt auf dieser Seite abschicken.",
        );
    }
    let p: HashMap<String, String> = url::form_urlencoded::parse(&body).into_owned().collect();
    let an = match pruefe_anfrage(&a, &p).await {
        Ok(an) => an,
        Err(f) => return fehler_zurueck(f, &a.adressen.issuer),
    };
    let issuer = a.adressen.issuer.as_str();
    let mut zurueck = vec![("iss", issuer)];
    if let Some(s) = &an.state {
        zurueck.push(("state", s));
    }
    if p.get("entscheidung").map(String::as_str) != Some("zulassen") {
        let mut q = vec![("error", "access_denied")];
        q.extend(zurueck);
        return weiter(&zurueck_url(&an.redirect_uri, &q));
    }
    let now = (a.o.clock)();
    let ip = crate::web::client_ip(&headers, peer, &a.o.installation.proxys());
    if !a.allow_n(
        &format!("oauth-login {}", crate::web::limit_key(&ip)),
        10,
        Duration::minutes(1),
        now,
    ) {
        return formular_antwort(
            StatusCode::TOO_MANY_REQUESTS,
            formular(
                &a,
                &an,
                &p,
                Some("Zu viele Versuche. Bitte eine Minute warten."),
                None,
            )
            .await,
            &an,
        );
    }
    let store = &a.o.store;
    let uid = match anmeldung_im_formular(&a, &ip, &headers, &p).await {
        Ok(Angemeldet::Ja(uid, cookie)) => (uid, cookie),
        Ok(Angemeldet::Noch(status, text, schritt)) => {
            let schritt = schritt.as_ref().map(|(v, app)| (v.as_str(), *app));
            let f = formular(&a, &an, &p, text.as_deref(), schritt).await;
            return formular_antwort(status, f, &an);
        }
        Err(e) => return fehler_zurueck(AnfrageFehler::Db(e), issuer),
    };
    let (uid, geraet) = uid;
    let res = async {
        let scopes = gewaehrt(&an.scopes, &rechte(store, uid).await?);
        if scopes.is_empty() {
            return Ok(Err((
                StatusCode::FORBIDDEN,
                "Ihr Zugang hat keine Berechtigung für den Assistenten. Bitte bei der Verwaltung melden.",
            )));
        }
        let code = crate::links::new_token();
        let pool = store.pool();
        sqlx::query("DELETE FROM oauth_codes WHERE expires_at < ?")
            .bind((now - Duration::days(1)).naive_utc())
            .execute(pool)
            .await?;
        sqlx::query(
            "INSERT INTO oauth_codes (code_hash, client_id, user_id, redirect_uri, code_challenge, \
             resource, scope, family_id, expires_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(crate::util::sha256_hex(code.as_bytes()))
        .bind(&an.client.id)
        .bind(uid)
        .bind(&an.redirect_uri)
        .bind(&an.code_challenge)
        .bind(&a.adressen.resource)
        .bind(scopes.join(" "))
        .bind(crate::links::new_token())
        .bind((now + Duration::minutes(CODE_TTL_MIN)).naive_utc())
        .execute(pool)
        .await?;
        sqlx::query("UPDATE users SET last_login_at = ? WHERE id = ?")
            .bind(now.naive_utc())
            .bind(uid)
            .execute(pool)
            .await?;
        tracing::info!(event = "oauth.approve", user = uid, client = %an.client.id, scope = %scopes.join(" "));
        Ok::<_, sqlx::Error>(Ok(code))
    }
    .await;
    match res {
        Ok(Ok(code)) => {
            let mut q = vec![("code", code.as_str())];
            q.extend(zurueck);
            let mut r = weiter(&zurueck_url(&an.redirect_uri, &q));
            if let Some(c) = geraet {
                r.headers_mut().append(header::SET_COOKIE, c);
            }
            r
        }
        Ok(Err((status, text))) => {
            formular_antwort(status, formular(&a, &an, &p, Some(text), None).await, &an)
        }
        Err(e) => fehler_zurueck(AnfrageFehler::Db(e), issuer),
    }
}

// ---------------------------------------------------------------------------------------------
// Token endpoint
// ---------------------------------------------------------------------------------------------

fn token_fehler(error: &str, text: &str) -> Response {
    json_no_store(
        StatusCode::BAD_REQUEST,
        json!({"error": error, "error_description": text}),
    )
}

async fn familie_sperren(
    store: &Store,
    family: &str,
    now: DateTime<Utc>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE oauth_tokens SET revoked_at = ? WHERE family_id = ? AND revoked_at IS NULL",
    )
    .bind(now.naive_utc())
    .bind(family)
    .execute(store.pool())
    .await?;
    Ok(())
}

/// What a new pair of tokens comes from; it must still count when the pair is written.
enum Source<'a> {
    Code(&'a str),
    Refresh(&'a str),
}

/// Issues a new pair of access and refresh token in the same family; `None` if the assistant was disconnected meanwhile.
async fn ausstellen(
    a: &App,
    source: Source<'_>,
    family: &str,
    client: &str,
    user: u64,
    scope: &str,
    now: DateTime<Utc>,
) -> Result<Option<Value>, sqlx::Error> {
    let access = crate::links::new_token();
    let refresh = crate::links::new_token();
    let pool = a.o.store.pool();
    sqlx::query("DELETE FROM oauth_tokens WHERE expires_at < ?")
        .bind((now - Duration::days(1)).naive_utc())
        .execute(pool)
        .await?;
    // The row of the person first, as in `anmeldung::assistenten_trennen`: either the disconnect is done and the source
    // is gone, or it comes later and finds this pair.
    let mut tx = pool.begin().await?;
    sqlx::query("SELECT id FROM users WHERE id = ? FOR UPDATE")
        .bind(user)
        .execute(&mut *tx)
        .await?;
    let source = match source {
        Source::Code(hash) => {
            sqlx::query("SELECT 1 FROM oauth_codes WHERE code_hash = ? FOR UPDATE").bind(hash)
        }
        Source::Refresh(hash) => sqlx::query(
            "SELECT 1 FROM oauth_tokens WHERE token_hash = ? AND revoked_at IS NULL FOR UPDATE",
        )
        .bind(hash),
    };
    if source.fetch_optional(&mut *tx).await?.is_none() {
        return Ok(None);
    }
    for (t, kind, ende) in [
        (&access, "access", now + Duration::seconds(ACCESS_TTL_S)),
        (&refresh, "refresh", now + Duration::days(REFRESH_TTL_D)),
    ] {
        sqlx::query(
            "INSERT INTO oauth_tokens (token_hash, kind, family_id, client_id, user_id, resource, scope, \
             created_at, expires_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(crate::util::sha256_hex(t.as_bytes()))
        .bind(kind)
        .bind(family)
        .bind(client)
        .bind(user)
        .bind(&a.adressen.resource)
        .bind(scope)
        .bind(now.naive_utc())
        .bind(ende.naive_utc())
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    sqlx::query("UPDATE oauth_clients SET last_used_at = ? WHERE id = ?")
        .bind(now.naive_utc())
        .bind(client)
        .execute(pool)
        .await?;
    Ok(Some(json!({
        "access_token": access,
        "token_type": "Bearer",
        "expires_in": ACCESS_TTL_S,
        "refresh_token": refresh,
        "scope": scope,
    })))
}

pub(crate) async fn token(State(a): St, body: Bytes) -> Response {
    if !mcp_an(&a) {
        return nicht_da();
    }
    let p: HashMap<String, String> = url::form_urlencoded::parse(&body).into_owned().collect();
    let get = |k: &str| p.get(k).map(String::as_str).unwrap_or_default();
    let now = (a.o.clock)();
    let res = match get("grant_type") {
        "authorization_code" => code_tausch(&a, &p, now).await,
        "refresh_token" => {
            erneuern(
                &a,
                get("refresh_token"),
                get("client_id"),
                get("scope"),
                now,
            )
            .await
        }
        _ => {
            return token_fehler(
                "unsupported_grant_type",
                "authorization_code oder refresh_token",
            );
        }
    };
    match res {
        Ok(Ok(v)) => json_no_store(StatusCode::OK, v),
        Ok(Err((e, t))) => token_fehler(e, t),
        Err(e) => {
            tracing::error!("oauth.token: {e}");
            json_no_store(
                StatusCode::SERVICE_UNAVAILABLE,
                json!({"error": "temporarily_unavailable"}),
            )
        }
    }
}

type TokenErgebnis = Result<Result<Value, (&'static str, &'static str)>, sqlx::Error>;

async fn code_tausch(a: &App, p: &HashMap<String, String>, now: DateTime<Utc>) -> TokenErgebnis {
    let get = |k: &str| p.get(k).map(String::as_str).unwrap_or_default();
    let store = &a.o.store;
    let pool = store.pool();
    let h = crate::util::sha256_hex(get("code").as_bytes());
    let Some(row) = sqlx::query(
        "SELECT client_id, user_id, redirect_uri, code_challenge, resource, scope, family_id, \
         expires_at, used_at FROM oauth_codes WHERE code_hash = ?",
    )
    .bind(&h)
    .fetch_optional(pool)
    .await?
    else {
        return Ok(Err(("invalid_grant", "Code unbekannt")));
    };
    let family: String = row.get("family_id");
    // Consume exactly once; a second exchange blocks what arose from the first.
    let n =
        sqlx::query("UPDATE oauth_codes SET used_at = ? WHERE code_hash = ? AND used_at IS NULL")
            .bind(now.naive_utc())
            .bind(&h)
            .execute(pool)
            .await?
            .rows_affected();
    if n != 1 {
        familie_sperren(store, &family, now).await?;
        tracing::warn!(
            event = "oauth.code.replay",
            "code presented twice, sign-in blocked"
        );
        return Ok(Err(("invalid_grant", "Code schon benutzt")));
    }
    let expires: NaiveDateTime = row.get("expires_at");
    let challenge: String = row.get("code_challenge");
    let verifier = get("code_verifier");
    let resource = get("resource");
    if expires < now.naive_utc()
        || row.get::<String, _>("client_id") != get("client_id")
        || row.get::<String, _>("redirect_uri") != get("redirect_uri")
        || (!resource.is_empty() && resource != row.get::<String, _>("resource"))
        || !pkce_ok(verifier)
        || b64(&sha2::Sha256::digest(verifier.as_bytes())) != challenge
    {
        return Ok(Err((
            "invalid_grant",
            "Code, Client, Rücksprung oder PKCE passen nicht",
        )));
    }
    let user: u64 = row.get("user_id");
    let wunsch: Vec<String> = row
        .get::<String, _>("scope")
        .split_whitespace()
        .map(String::from)
        .collect();
    let scopes = gewaehrt(&wunsch, &rechte(store, user).await?);
    if scopes.is_empty() {
        return Ok(Err(("invalid_grant", "keine Berechtigung mehr")));
    }
    let scope = scopes.join(" ");
    let client = get("client_id");
    let Some(v) = ausstellen(a, Source::Code(&h), &family, client, user, &scope, now).await? else {
        return Ok(Err(("invalid_grant", "Assistent getrennt")));
    };
    tracing::info!(event = "oauth.token", user, "token issued");
    Ok(Ok(v))
}

async fn erneuern(
    a: &App,
    token: &str,
    client: &str,
    scope: &str,
    now: DateTime<Utc>,
) -> TokenErgebnis {
    let store = &a.o.store;
    let pool = store.pool();
    let h = crate::util::sha256_hex(token.as_bytes());
    let Some(row) = sqlx::query(
        "SELECT family_id, client_id, user_id, scope, expires_at, used_at, revoked_at \
         FROM oauth_tokens WHERE token_hash = ? AND kind = 'refresh'",
    )
    .bind(&h)
    .fetch_optional(pool)
    .await?
    else {
        return Ok(Err(("invalid_grant", "Refresh-Token unbekannt")));
    };
    let family: String = row.get("family_id");
    if row.get::<String, _>("client_id") != client {
        return Ok(Err((
            "invalid_grant",
            "Refresh-Token gehört zu einem anderen Client",
        )));
    }
    let gebraucht = row.get::<Option<NaiveDateTime>, _>("used_at").is_some()
        || row.get::<Option<NaiveDateTime>, _>("revoked_at").is_some();
    if gebraucht {
        familie_sperren(store, &family, now).await?;
        tracing::warn!(
            event = "oauth.refresh.replay",
            "refresh token reused, sign-in blocked"
        );
        return Ok(Err(("invalid_grant", "Refresh-Token schon benutzt")));
    }
    if row.get::<NaiveDateTime, _>("expires_at") < now.naive_utc() {
        return Ok(Err(("invalid_grant", "Refresh-Token abgelaufen")));
    }
    let n = sqlx::query(
        "UPDATE oauth_tokens SET used_at = ? WHERE token_hash = ? AND used_at IS NULL AND revoked_at IS NULL",
    )
    .bind(now.naive_utc())
    .bind(&h)
    .execute(pool)
    .await?
    .rows_affected();
    if n != 1 {
        familie_sperren(store, &family, now).await?;
        return Ok(Err(("invalid_grant", "Refresh-Token schon benutzt")));
    }
    let user: u64 = row.get("user_id");
    // A renewal can only narrow, never widen.
    let bisher: Vec<String> = row
        .get::<String, _>("scope")
        .split_whitespace()
        .map(String::from)
        .collect();
    let wunsch: Vec<String> = scope.split_whitespace().map(String::from).collect();
    let mut scopes = gewaehrt(&bisher, &rechte(store, user).await?);
    if !wunsch.is_empty() {
        scopes.retain(|s| wunsch.contains(s));
    }
    if scopes.is_empty() {
        familie_sperren(store, &family, now).await?;
        return Ok(Err(("invalid_grant", "keine Berechtigung mehr")));
    }
    let scope = scopes.join(" ");
    let Some(v) = ausstellen(a, Source::Refresh(&h), &family, client, user, &scope, now).await?
    else {
        return Ok(Err(("invalid_grant", "Assistent getrennt")));
    };
    tracing::info!(event = "oauth.token.refresh", user, "token refreshed");
    Ok(Ok(v))
}

/// RFC 7009: revokes the whole sign-in the token belongs to; always answers the same.
pub(crate) async fn revoke(State(a): St, body: Bytes) -> Response {
    if !mcp_an(&a) {
        return nicht_da();
    }
    let p: HashMap<String, String> = url::form_urlencoded::parse(&body).into_owned().collect();
    let token = p.get("token").map(String::as_str).unwrap_or_default();
    let client = p.get("client_id").map(String::as_str).unwrap_or_default();
    let now = (a.o.clock)();
    let row = sqlx::query("SELECT family_id, client_id FROM oauth_tokens WHERE token_hash = ?")
        .bind(crate::util::sha256_hex(token.as_bytes()))
        .fetch_optional(a.o.store.pool())
        .await;
    match row {
        Ok(Some(r)) if client.is_empty() || r.get::<String, _>("client_id") == client => {
            let fam: String = r.get("family_id");
            if let Err(e) = familie_sperren(&a.o.store, &fam, now).await {
                tracing::error!("oauth.revoke: {e}");
            } else {
                tracing::info!(event = "oauth.revoke", "sign-in revoked");
            }
        }
        Ok(_) => {}
        Err(e) => tracing::error!("oauth.revoke: {e}"),
    }
    json_no_store(StatusCode::OK, json!({}))
}

// ---------------------------------------------------------------------------------------------
// The MCP endpoint
// ---------------------------------------------------------------------------------------------

fn nicht_angemeldet(a: &App, ungueltig: bool) -> Response {
    let mut w = format!(
        "Bearer resource_metadata=\"{}\", scope=\"{}\"",
        a.adressen.metadaten_url(),
        SCOPES.join(" ")
    );
    if ungueltig {
        w.push_str(", error=\"invalid_token\"");
    }
    let mut r = json_no_store(
        StatusCode::UNAUTHORIZED,
        json!({"error": if ungueltig { "invalid_token" } else { "unauthorized" }}),
    );
    if let Ok(v) = HeaderValue::from_str(&w) {
        r.headers_mut().insert(header::WWW_AUTHENTICATE, v);
    }
    r
}

/// Checks the token: known, not revoked, not expired, for this endpoint; user active. Returns user and effective scopes
/// (token scopes intersected with the current rights).
async fn pruefe_token(
    a: &App,
    headers: &HeaderMap,
    now: DateTime<Utc>,
) -> Result<Result<(u64, Vec<String>), bool>, sqlx::Error> {
    let Some(auth) = headers.get(header::AUTHORIZATION) else {
        return Ok(Err(false));
    };
    let Some(t) = auth
        .to_str()
        .ok()
        .and_then(|v| v.strip_prefix("Bearer "))
        .map(str::trim)
        .filter(|t| !t.is_empty() && t.len() <= 128)
    else {
        return Ok(Err(true));
    };
    let row = sqlx::query(
        "SELECT user_id, scope, resource, expires_at FROM oauth_tokens \
         WHERE token_hash = ? AND kind = 'access' AND revoked_at IS NULL",
    )
    .bind(crate::util::sha256_hex(t.as_bytes()))
    .fetch_optional(a.o.store.pool())
    .await?;
    let Some(row) = row else {
        return Ok(Err(true));
    };
    if row.get::<NaiveDateTime, _>("expires_at") < now.naive_utc()
        || row.get::<String, _>("resource") != a.adressen.resource
    {
        return Ok(Err(true));
    }
    let user: u64 = row.get("user_id");
    let jetzt = rechte(&a.o.store, user).await?;
    if jetzt.is_empty() {
        return Ok(Err(true));
    }
    let token_scopes: Vec<String> = row
        .get::<String, _>("scope")
        .split_whitespace()
        .map(String::from)
        .collect();
    let scopes = gewaehrt(&token_scopes, &jetzt);
    if scopes.is_empty() {
        return Ok(Err(true));
    }
    Ok(Ok((user, scopes)))
}

pub(crate) async fn mcp_post(State(a): St, headers: HeaderMap, body: Bytes) -> Response {
    if !mcp_an(&a) {
        return nicht_da();
    }
    let server = a.o.mcp.clone();
    // Protection against DNS rebinding: browsers send Origin, it must be the own one.
    if let Some(o) = headers.get(header::ORIGIN)
        && o.as_bytes() != a.origin.as_bytes()
    {
        tracing::warn!(
            event = "mcp.http.auth",
            outcome = "denied",
            reason = "origin"
        );
        return json_no_store(StatusCode::FORBIDDEN, json!({"error": "forbidden_origin"}));
    }
    let now = (a.o.clock)();
    let (user, scopes) = match pruefe_token(&a, &headers, now).await {
        Ok(Ok(x)) => x,
        Ok(Err(ungueltig)) => {
            tracing::info!(
                event = "mcp.http.auth",
                outcome = "denied",
                invalid = ungueltig
            );
            return nicht_angemeldet(&a, ungueltig);
        }
        Err(e) => {
            tracing::error!("mcp: {e}");
            return json_no_store(
                StatusCode::SERVICE_UNAVAILABLE,
                json!({"error": "stoerung"}),
            );
        }
    };
    let text = String::from_utf8_lossy(&body);
    let msg: Value = match serde_json::from_str(&text) {
        Ok(v) => v,
        Err(e) => {
            return json_no_store(
                StatusCode::BAD_REQUEST,
                json!({"jsonrpc": "2.0", "id": null,
                       "error": {"code": -32700, "message": format!("kein JSON: {e}")}}),
            );
        }
    };
    if !msg.is_object() {
        return json_no_store(
            StatusCode::BAD_REQUEST,
            json!({"jsonrpc": "2.0", "id": null,
                   "error": {"code": -32600, "message": "genau eine JSON-RPC-Nachricht je Anfrage"}}),
        );
    }
    let methode = msg["method"].as_str().unwrap_or_default();
    if methode == "tools/call" {
        let name = msg["params"]["name"].as_str().unwrap_or_default();
        if let Some(noetig) = crate::mcp::scope(name)
            && !scopes.iter().any(|s| s == noetig)
        {
            tracing::info!(event = "mcp.tool", user, tool = name, outcome = "denied");
            let mut r = json_no_store(
                StatusCode::FORBIDDEN,
                json!({"error": "insufficient_scope", "scope": noetig}),
            );
            let w = format!(
                "Bearer error=\"insufficient_scope\", scope=\"{noetig}\", resource_metadata=\"{}\"",
                a.adressen.metadaten_url()
            );
            if let Ok(v) = HeaderValue::from_str(&w) {
                r.headers_mut().insert(header::WWW_AUTHENTICATE, v);
            }
            return r;
        }
        tracing::info!(event = "mcp.tool", user, tool = name);
    }
    let Some(mut antwort) = server.handle_fuer(&text, Some(user)).await else {
        // Notification or response of the client: accepted, without content.
        return StatusCode::ACCEPTED.into_response();
    };
    if methode == "tools/list"
        && let Some(liste) = antwort["result"]["tools"].as_array_mut()
    {
        liste.retain(|t| {
            crate::mcp::scope(t["name"].as_str().unwrap_or_default())
                .is_none_or(|s| scopes.iter().any(|x| x == s))
        });
    }
    json_no_store(StatusCode::OK, antwort)
}

pub(crate) async fn mcp_andere(State(a): St) -> Response {
    if !mcp_an(&a) {
        return nicht_da();
    }
    let mut r = StatusCode::METHOD_NOT_ALLOWED.into_response();
    r.headers_mut()
        .insert(header::ALLOW, HeaderValue::from_static("POST"));
    r
}
