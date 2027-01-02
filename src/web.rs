//! HTTP: JSON API for the UI, delivery of the UI, one-click unsubscribe and health check.

use crate::abos::ConfirmedBy;
use crate::abos::Newsletter;
use crate::customer::{self, Customer};
use crate::link_address::CustomerHost;
use crate::links;
use crate::mailer::{self, Mailer, SendError};
use crate::mailserver::Mailserver;
use crate::signup_guard::{Module, Verdict, Way};
use crate::store::{SignupInput, Store, StoreError};
use crate::ways::BotProtection;
use axum::Extension;
use axum::body::Bytes;
use axum::extract::{ConnectInfo, DefaultBodyLimit, Path, Query, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{Html, IntoResponse, Redirect, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use chrono::{DateTime, Utc};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use verification::Submission;

/// Clock (replaceable for tests).
pub type Clock = Arc<dyn Fn() -> DateTime<Utc> + Send + Sync>;

/// Settings of the HTTP part.
#[derive(Clone)]
pub struct Options {
    pub store: Store,
    pub mailer: Arc<dyn Mailer>,
    pub public_url: String,
    /// Key of the mail server passwords (administration: check readability, store password).
    pub schluessel: crate::encryption::EncryptionKey,
    /// Settings of the installation from the database: assistant access, photo sources, proxies (without restart).
    pub installation: Arc<crate::installation::Installation>,
    /// Signups per IP and minute.
    pub signup_limit: u32,
    /// Confirmation and link mail requests per customer and hour.
    pub mail_limit_per_hour: u32,
    pub clock: Clock,
    /// Public MCP endpoint `/mcp` with OAuth; answers 404 as long as the installation's switch is off.
    pub mcp: Arc<crate::mcp::Server>,
    /// Send settings (administration UI: test mail, show limits).
    pub versand: crate::versand::Settings,
    /// Passkeys of the administration UI and the OAuth sign-in; `None` = not set up.
    pub passkey: Option<crate::passkey::Rp>,
    /// Where Turnstile responses are verified (signup via a website's server).
    pub turnstile_url: String,
}

impl Options {
    /// Checks the target of a mail server (see [`crate::mailserver::ziel_pruefen`]).
    pub async fn ziel_pruefen(&self, host: &str, port: u32) -> Result<(), StoreError> {
        crate::mailserver::ziel_pruefen(host, port, self.installation.interne_ziele()).await
    }
}

/// Content policy: only own scripts, styles and requests; no foreign sources.
pub const CSP: &str = "default-src 'none'; script-src 'self'; style-src 'self'; img-src 'self' data:; \
                       connect-src 'self'; worker-src blob:; frame-src 'self'; manifest-src 'self'; form-action 'self'; base-uri 'none'; frame-ancestors 'none'";

const MAX_BODY: usize = 16 * 1024;
const MAX_SOURCE: usize = 64;
const INVALID_EMAIL: &str =
    "Bitte geben Sie eine gültige E-Mail-Adresse ein, zum Beispiel name@example.org.";

/// Built UI (frontend/dist), embedded in the release build.
#[derive(rust_embed::RustEmbed)]
#[folder = "frontend/dist/"]
pub(crate) struct Assets;

/// Sending of confirmation and unsubscribe-link mails in the background: the response never waits for the mail server,
/// so that neither response time nor status reveal whether an address is known. The queue is bounded; if it overflows,
/// the mail is dropped and logged.
#[derive(Clone)]
pub(crate) struct Outbox(tokio::sync::mpsc::Sender<OutboxEintrag>);

type OutboxEintrag = (
    &'static str,
    Mailserver,
    mailer::Mail,
    Option<crate::confirmation_queue::Later>,
);

const OUTBOX_LEN: usize = 1000;
const OUTBOX_PARALLEL: usize = 4;

impl Outbox {
    fn start(m: Arc<dyn Mailer>) -> Self {
        let (tx, mut rx) = tokio::sync::mpsc::channel::<OutboxEintrag>(OUTBOX_LEN);
        let sem = Arc::new(tokio::sync::Semaphore::new(OUTBOX_PARALLEL));
        tokio::spawn(async move {
            while let Some((what, ms, mail, later)) = rx.recv().await {
                let Ok(permit) = sem.clone().acquire_owned().await else {
                    return;
                };
                let m = m.clone();
                tokio::spawn(async move {
                    let send = async {
                        match &later {
                            Some(l) => {
                                crate::confirmation_mails::send(
                                    &l.store, &*m, &ms, mail, l.contact, l.now,
                                )
                                .await
                            }
                            None => m.send(&ms, mail).await,
                        }
                    };
                    let failed = match tokio::time::timeout(
                        std::time::Duration::from_secs(30),
                        send,
                    )
                    .await
                    {
                        Ok(Ok(())) => None,
                        Ok(Err(e)) => Some(e.to_string()),
                        Err(e) => Some(e.to_string()),
                    };
                    if let Some(e) = failed {
                        tracing::error!("send {what}: {e}");
                        if let Some(later) = later {
                            later.queue(&e).await;
                        }
                    }
                    drop(permit);
                });
            }
        });
        Outbox(tx)
    }

    pub(crate) fn send(&self, what: &'static str, ms: Mailserver, mail: mailer::Mail) {
        if self.0.try_send((what, ms, mail, None)).is_err() {
            tracing::error!("{what}: queue full, mail dropped");
        }
    }

    /// A confirmation mail: if it cannot go out now, the send loop tries again.
    fn send_confirmation(
        &self,
        ms: Mailserver,
        mail: mailer::Mail,
        later: crate::confirmation_queue::Later,
    ) {
        use tokio::sync::mpsc::error::TrySendError;
        if let Err(
            TrySendError::Full((.., Some(later))) | TrySendError::Closed((.., Some(later))),
        ) = self
            .0
            .try_send(("Bestätigungs-Mail", ms, mail, Some(later)))
        {
            tokio::spawn(async move { later.queue("queue full").await });
        }
    }
}

/// A confirmation mail that did not go out; `reason` if that is about the address.
pub(crate) struct NotSent {
    pub(crate) reason: Option<&'static str>,
}

/// The history entry that belongs to a confirmation mail staff asked for.
pub(crate) struct MailRecord {
    pub(crate) store: Store,
    pub(crate) user: Option<u64>,
    pub(crate) channel: &'static str,
    pub(crate) action: &'static str,
    pub(crate) contact: u64,
    /// Detail of the entry if the mail could not be sent; empty detail means it was sent.
    pub(crate) failed: &'static str,
    pub(crate) now: DateTime<Utc>,
}

impl MailRecord {
    /// Sends the mail and only then writes the entry, so the history never names a mail that did not go out. Runs in
    /// its own task: a caller that goes away leaves neither the mail nor the entry behind.
    pub(crate) async fn send(
        self,
        mailer: Arc<dyn Mailer>,
        ms: Mailserver,
        mail: mailer::Mail,
    ) -> Result<(), NotSent> {
        tokio::spawn(async move {
            let limit = std::time::Duration::from_secs(30);
            let send = crate::confirmation_mails::send(
                &self.store,
                &*mailer,
                &ms,
                mail,
                self.contact,
                self.now,
            );
            let result = match tokio::time::timeout(limit, send).await {
                Ok(Ok(())) => Ok(()),
                Ok(Err(e)) => {
                    tracing::error!("Confirmation mail: {e}");
                    let reason = match &e {
                        SendError::Permanent(e) => crate::confirmation_mails::refusal(e),
                        _ => None,
                    };
                    Err(NotSent { reason })
                }
                Err(e) => {
                    tracing::error!("Confirmation mail: {e}");
                    Err(NotSent { reason: None })
                }
            };
            let sent = result.is_ok();
            let detail = if sent { "" } else { self.failed };
            if let Err(e) = crate::benutzer::protokollieren(
                self.store.pool(),
                self.store.mandant(),
                self.user,
                self.channel,
                self.action,
                ("contact", Some(self.contact)),
                detail,
                self.now,
            )
            .await
            {
                tracing::error!("Audit log: {e}");
            }
            result
        })
        .await
        .unwrap_or(Err(NotSent { reason: None }))
    }
}

/// Detail of the history entry when the confirmation mail for a new recipient could not be sent.
pub(crate) const ADD_MAIL_FAILED: &str =
    "hinzugefügt, die Bestätigungs-Mail ließ sich nicht verschicken";
/// The same for a new address.
pub(crate) const CHANGE_MAIL_FAILED: &str =
    "neue Adresse eingetragen, die Bestätigungs-Mail ließ sich nicht verschicken";

pub(crate) struct App {
    pub(crate) o: Options,
    pub(crate) outbox: Outbox,
    /// Origin of `public_url` (e.g. `https://news.example.test`), as browsers send it in `Origin`.
    pub(crate) origin: String,
    /// Addresses of the MCP endpoint and the OAuth server.
    pub(crate) adressen: crate::oauth::Adressen,
    limiter: Mutex<HashMap<String, (DateTime<Utc>, u32)>>,
    /// Lockouts after failed sign-ins.
    pub(crate) lockouts: crate::lockout::Lockouts,
    /// Finished mail actions of the administration, against double clicks (see `mail_prompt`).
    pub(crate) mail_clicks: crate::mail_prompt::Clicks,
}

pub(crate) type St = State<Arc<App>>;

impl App {
    /// The default mail server of a customer for confirmation, welcome and link mails; without it nothing goes out (the
    /// reason is in the log, the answer to the reader stays the same).
    pub(crate) async fn standard_mailserver(&self, was: &str, mandant: u64) -> Option<Mailserver> {
        match self.o.store.mailserver_standard(mandant).await {
            Ok(Some(m)) => Some(m),
            Ok(None) => {
                tracing::error!("{was}: {}", crate::versand::KEIN_MAILSERVER);
                None
            }
            Err(e) => {
                tracing::error!("{was}: Read mail server: {e}");
                None
            }
        }
    }

    /// Sender name of a customer for the pages: that of its default mail server, without one the customer's name (empty
    /// for the first customer, it has no name of its own yet).
    pub(crate) async fn absender_name(&self, mandant: u64) -> String {
        sender_name(&self.o.store, mandant).await
    }

    /// The customer of a request: on a customer address always that customer, otherwise as asked (see [`App::kunde`]).
    async fn customer_of(
        &self,
        host: &Option<Extension<CustomerHost>>,
        customer_key: &str,
    ) -> Result<Customer, Response> {
        match host {
            Some(Extension(c)) => self.kunde(c.kennung.as_deref().unwrap_or_default()).await,
            None => self.kunde(customer_key).await,
        }
    }

    /// The customer for an identifier from address or form; empty: the first. Unknown: 404.
    pub(crate) async fn kunde(&self, kennung: &str) -> Result<Customer, Response> {
        let gefunden = if kennung.is_empty() {
            self.o
                .store
                .fuer(crate::mailserver::MANDANT)
                .customer()
                .await
        } else {
            customer::by_key(&self.o.store, kennung).await
        };
        if let Ok(c) = &gefunden {
            crate::reader_messages::note(c.id);
        }
        gefunden.map_err(|e| match e {
            StoreError::NotFound => (StatusCode::NOT_FOUND, "Nicht gefunden").into_response(),
            e => failure("read newsletter", e),
        })
    }
}

/// Builds the router.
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
        lockouts: Default::default(),
        mail_clicks: Default::default(),
    });
    // Only the API gets the check against foreign websites, not POST /unsubscribe (RFC 8058).
    let api_routes = Router::new()
        .route("/api/settings", get(settings))
        .route("/api/subscribe", post(signup))
        .route("/api/confirm", get(check_confirm).post(confirm))
        .route("/api/unsubscribe", get(check_unsubscribe).post(unsubscribe))
        .route("/api/unsubscribe-link", post(unsubscribe_link))
        .route(
            "/api/preregistration/confirm",
            get(vormerkung_pruefen).post(vormerkung_bestaetigen),
        )
        .route(
            "/api/preregistration/unsubscribe",
            get(austragen_pruefen).post(austragen),
        )
        .route_layer(axum::middleware::from_fn_with_state(
            app.clone(),
            same_origin_json,
        ));
    // Remote MCP and OAuth; without NEWSLETTER_MCP_HTTP=an all paths answer with 404.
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
            "/oauth/national-park.woff2",
            get(crate::oauth::heading_font),
        )
        .route(
            "/oauth/passkey/optionen",
            post(crate::oauth::passkey_optionen),
        )
        .route("/oauth/token", post(crate::oauth::token))
        .route("/oauth/revoke", post(crate::oauth::revoke));
    let routes = Router::new()
        .route("/health", get(health))
        .route("/ready", get(ready))
        // Alias from the time before the rule set, checks like /ready.
        .route("/healthz", get(ready))
        .route(
            crate::link_address::CHECK_PATH,
            get(crate::host_routing::check_answer),
        )
        // The sign-in of the administration; signed in, it opens the overview. Customer addresses: host_routing.
        .route("/", get(|| async { Redirect::to("/admin") }))
        .route("/subscribe", get(first_signup_spa))
        .route("/subscribe/{newsletter}", get(newsletter_spa))
        .route("/confirm", get(first_spa).post(confirm_without_script))
        .route(crate::signup_mails::TEST_PAGE, get(test_page))
        .route("/test-mail.css", get(crate::signup_mails::test_page_css))
        // POST on the unsubscribe link: one-click unsubscribe of mail programs (RFC 8058), without JavaScript.
        .route("/unsubscribe", get(first_spa).post(one_click))
        // Targets of the links in the preregistration mail.
        .route(
            "/preregistration/confirm",
            get(first_spa).post(preregister_without_script),
        )
        .route(
            "/preregistration/unsubscribe",
            get(first_spa).post(one_click_preregistration),
        )
        .route("/assets/{*path}", get(asset))
        .route("/media/{token}/{filename}", get(media_file))
        .route("/photos/{datei}", get(photo))
        .route("/theme.css", get(theme_css))
        // The public pages of further customers.
        .route("/c/{kennung}/subscribe", get(customer_signup_spa))
        .route(
            "/c/{kennung}/subscribe/{newsletter}",
            get(kunden_newsletter_spa),
        )
        .route(
            "/c/{kennung}/confirm",
            get(kunden_spa).post(confirm_without_script),
        )
        .route("/c/{kennung}/unsubscribe", get(kunden_spa).post(one_click))
        .route(
            "/c/{kennung}/preregistration/confirm",
            get(kunden_spa).post(preregister_without_script),
        )
        .route(
            "/c/{kennung}/preregistration/unsubscribe",
            get(kunden_spa).post(one_click_preregistration),
        )
        .route("/c/{kennung}/theme.css", get(kunden_thema_css))
        // Server to server with a signature, therefore without the origin check of the browser API.
        // Opt-in ways: posted from any website by the embed code, open to every origin (no cookies involved).
        .route("/api/ways/{public_id}", post(way_signup))
        // One script line for all opt-in forms of a website (card 656D40E8).
        .route(crate::ways::FORM_SCRIPT_PATH, get(form_script))
        // The published fields of a form, asked for by that script.
        .route("/embed/forms/{public_id}", get(form_parts))
        // Signup protection: the widget and its two requests, also from a customer's website (CORS).
        .route(crate::signup_guard::SCRIPT_PATH, get(protection_script))
        .route("/protection/v1/status-line", get(protection_status_line))
        .route("/protection/v1/debug", get(protection_debug))
        .route(
            "/protection/v1/challenge",
            post(protection_challenge).options(protection_preflight),
        )
        .route(
            "/protection/v1/solve",
            post(protection_solve).options(protection_preflight),
        )
        .merge(website_routes())
        .merge(api_routes)
        .merge(mcp_routes)
        .merge(crate::verwaltung::routes())
        .merge(crate::reader_symbol::routes())
        .fallback(not_found)
        .layer(axum::middleware::from_fn_with_state(
            app.clone(),
            crate::reader_symbol::head_links,
        ))
        .layer(axum::middleware::from_fn_with_state(
            app.clone(),
            crate::reader_messages::layer,
        ))
        .layer(DefaultBodyLimit::max(MAX_BODY))
        .layer(axum::middleware::map_response(security_headers))
        .with_state(app.clone());
    // The host mapping runs before routing (it rewrites customer addresses to `/c/<kennung>/…`).
    Router::new()
        .fallback_service(routes)
        .layer(axum::middleware::from_fn_with_state(
            app.clone(),
            crate::host_routing::gate,
        ))
        // Former paths first, so everything behind it knows the English ones only.
        .layer(axum::middleware::from_fn_with_state(
            app,
            crate::legacy_paths::gate,
        ))
        .layer(axum::middleware::map_response(security_headers))
        // Outermost: everything above may read the database.
        .layer(axum::middleware::from_fn(run_to_the_end))
}

/// A request runs to its end even when the browser gives it up (reload, closed tab). Dropped in the middle of an answer
/// of the database, its connection would never come back to the pool: after ten of them no page loads any more.
async fn run_to_the_end(req: axum::extract::Request, next: axum::middleware::Next) -> Response {
    match tokio::spawn(next.run(req)).await {
        Ok(res) => res,
        Err(e) => std::panic::resume_unwind(e.into_panic()),
    }
}

/// Server-to-server API of the customer's website (signed, see [`crate::website`]).
fn website_routes() -> Router<Arc<App>> {
    Router::new()
        .route("/api/website/subscribe", post(website_signup))
        .route("/api/website/preregister", post(website_preregister))
        .route("/api/website/link", post(website_link))
        .route("/api/website/photo", post(website_photo))
        .route("/api/website/forms", post(website_form_signup))
        .route_layer(axum::middleware::from_fn(english_wire_names))
}

/// Website and address API: the handlers answer in the former wire names (shared with the pages of this program). A
/// library that signs with the former header gets them unchanged; everyone else gets the English names.
pub(crate) async fn english_wire_names(
    req: axum::extract::Request,
    next: axum::middleware::Next,
) -> Response {
    let former = req.headers().contains_key("x-newsletter-zeit");
    let res = next.run(req).await;
    let json = res
        .headers()
        .get(header::CONTENT_TYPE)
        .is_some_and(|v| v.as_bytes() == b"application/json");
    if former || !json {
        return res;
    }
    let (mut parts, body) = res.into_parts();
    let Ok(bytes) = axum::body::to_bytes(body, MAX_BODY).await else {
        return failure("Read API answer", "body not readable");
    };
    let body = match serde_json::from_slice::<serde_json::Value>(&bytes) {
        Ok(serde_json::Value::Object(fields)) => serde_json::Value::Object(english_fields(fields))
            .to_string()
            .into(),
        _ => bytes,
    };
    parts.headers.remove(header::CONTENT_LENGTH);
    Response::from_parts(parts, axum::body::Body::from(body))
}

fn english_fields(
    fields: serde_json::Map<String, serde_json::Value>,
) -> serde_json::Map<String, serde_json::Value> {
    let english = |value: serde_json::Value| match value.as_str() {
        Some("signatur") => "signature".into(),
        Some("zuviele") => "rate_limited".into(),
        Some("inhalt") => "content".into(),
        Some("stoerung") => "unavailable".into(),
        Some("leser_ip") => "reader_ip".into(),
        Some("einwilligung") => "consent".into(),
        Some("einwilligung_version") => "consent_version".into(),
        Some("einwilligung_text") => "consent_text".into(),
        Some("danke") => "accepted".into(),
        Some("gespeichert") => "saved".into(),
        _ => value,
    };
    fields
        .into_iter()
        .map(|(key, value)| match key.as_str() {
            "fehler" => ("error".into(), english(value)),
            "feld" => ("field".into(), english(value)),
            "ergebnis" => ("result".into(), english(value)),
            "sofort" => ("immediate".into(), value),
            _ => (key, value),
        })
        .collect()
}

/// The one rule against requests of foreign websites (CSRF): a changing request is JSON (`415` otherwise; a
/// foreign origin then needs a preflight, which fails without CORS) and, if the browser sends an `Origin`, comes
/// from one of `allowed` (`403` otherwise).
pub(crate) fn check_json_from_origin(h: &HeaderMap, allowed: &[&str]) -> Result<(), StatusCode> {
    let json = h
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.split(';').next())
        .is_some_and(|m| m.trim().eq_ignore_ascii_case("application/json"));
    if !json {
        return Err(StatusCode::UNSUPPORTED_MEDIA_TYPE);
    }
    if let Some(o) = h.get(header::ORIGIN)
        && !allowed.iter().any(|a| o.as_bytes() == a.as_bytes())
    {
        tracing::warn!("Request from foreign origin rejected: {o:?}");
        return Err(StatusCode::FORBIDDEN);
    }
    Ok(())
}

/// Public API: POSTs only from the own or the customer's address. Rejected requests change nothing.
async fn same_origin_json(
    State(a): St,
    req: axum::extract::Request,
    next: axum::middleware::Next,
) -> Response {
    if req.method() == axum::http::Method::POST {
        let customer_origin = req
            .extensions()
            .get::<crate::link_address::CustomerHost>()
            .map(|c| format!("https://{}", c.host));
        let mut allowed = vec![a.origin.as_str()];
        allowed.extend(customer_origin.as_deref());
        if let Err(status) = check_json_from_origin(req.headers(), &allowed) {
            return api(
                status,
                json!({"fehler": "Bitte versuchen Sie es noch einmal."}),
            );
        }
    }
    next.run(req).await
}

async fn security_headers(mut res: Response) -> Response {
    let h = res.headers_mut();
    // Pages may set their own, narrower or adapted policy (OAuth sign-in: form-action).
    if !h.contains_key("content-security-policy") {
        h.insert("content-security-policy", HeaderValue::from_static(CSP));
    }
    h.insert(
        "x-content-type-options",
        HeaderValue::from_static("nosniff"),
    );
    // Pages may set their own policy (OAuth sign-in: „same-origin“, otherwise browsers send `Origin: null` when
    // submitting the form).
    if !h.contains_key("referrer-policy") {
        h.insert("referrer-policy", HeaderValue::from_static("no-referrer"));
    }
    res
}

/// JSON response of the API; never cache (responses may belong to tokens).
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
        e @ (StoreError::Db(_) | StoreError::State(_) | StoreError::Forbidden(_)) => {
            failure(kind, e)
        }
    }
}

/// Process is alive; deliberately checks no dependencies.
async fn health() -> Response {
    (
        StatusCode::OK,
        Json(json!({"status": "ok", "version": env!("CARGO_PKG_VERSION")})),
    )
        .into_response()
}

/// Ready: database reachable and all migrations of this program applied.
async fn ready(State(a): St) -> Response {
    // As its own task: running out of time must not cut it off while it reads (see `run_to_the_end`).
    let check = tokio::spawn(async move {
        a.o.store.ping().await?;
        a.o.store.schema_aktuell().await
    });
    let ok = tokio::time::timeout(std::time::Duration::from_secs(2), check).await;
    match ok {
        Ok(Ok(Ok(true))) => (
            StatusCode::OK,
            Json(json!({"status": "ok", "version": env!("CARGO_PKG_VERSION")})),
        )
            .into_response(),
        Ok(Ok(Ok(false))) => (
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

/// A page of the first newsletter, with its link preview.
async fn first_spa(State(a): St, uri: axum::http::Uri) -> Response {
    match a.kunde("").await {
        Ok(m) => page_with_preview(&a, &m, uri.path(), |html| html.into_owned()).await,
        // The preview is an extra: the page itself loads as before.
        Err(_) => spa().await,
    }
}

async fn first_signup_spa(state: St, uri: axum::http::Uri) -> Response {
    match state.0.kunde("").await {
        Ok(m) if !m.signup_page => not_found(uri).await,
        Ok(_) => first_spa(state, uri).await,
        Err(r) => r,
    }
}

/// The reader page of newsletter `m` at `path` (without `/c/<kennung>`), its head carrying the link preview: the
/// signup page is public, every other page is reached by a personal link and stays neutral.
async fn page_with_preview(
    a: &App,
    m: &Customer,
    path: &str,
    adapt: impl FnOnce(std::borrow::Cow<'_, str>) -> String,
) -> Response {
    let Some(f) = Assets::get("index.html") else {
        return spa().await;
    };
    let html = adapt(String::from_utf8_lossy(&f.data));
    let below = path
        .strip_prefix("/subscribe")
        .filter(|p| p.is_empty() || p.starts_with('/'));
    let st = a.o.store.fuer(m.id);
    let sender = a.absender_name(m.id).await;
    let html = button_without_script(a, m, path, &sender, html).await;
    let public = &a.o.public_url;
    let preview = crate::link_preview::of(&st, m, public, &sender, below.is_none()).await;
    let url = below.map(|p| format!("{}{p}", m.signup_url(public)));
    let html = crate::link_preview::inject(&html, &preview, m, public, url.as_deref());
    let mut r = Html(html).into_response();
    r.headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-cache"));
    r
}

async fn customer_signup_spa(
    state: St,
    uri: axum::http::Uri,
    host: Option<Extension<CustomerHost>>,
    Path(kennung): Path<String>,
) -> Response {
    match state.0.kunde(&kennung).await {
        Ok(m) if !m.signup_page => not_found(uri).await,
        // Unknown ones are handled there.
        _ => kunden_spa(state, uri, host, Path(kennung)).await,
    }
}

/// Without JavaScript the app shows nothing; the confirmation pages then offer their button as a plain form that posts
/// to the address of the page (card 8C22F95F). The classes are those of the app's own page and button. Published own
/// words of the page „Anmeldung bestätigen“ or „Vormerkung bestätigen“ stand there too (card 7B2A7130).
async fn button_without_script(
    a: &App,
    m: &Customer,
    path: &str,
    sender: &str,
    html: String,
) -> String {
    use crate::signup_mails::Kind;
    let (kind, title, button) = match path {
        "/confirm" => (
            Kind::PageConfirm,
            "Anmeldung bestätigen",
            "Anmeldung bestätigen",
        ),
        "/preregistration/confirm" => (Kind::PageTagConfirm, "Eintrag bestätigen", "Bestätigen"),
        _ => return html,
    };
    let form = |words: &str| {
        format!(
            "<form method=\"post\"><button type=\"submit\" class=\"min-h-[54px] w-full cursor-pointer rounded-md \
             bg-primary px-6 py-3 text-[1.0625rem] font-semibold text-primary-foreground\">{}</button></form>",
            crate::util::html_escape(words)
        )
    };
    let signup = m.signup_url(&a.o.public_url);
    let input = crate::signup_mails::PageInput {
        customer: m,
        newsletter: None,
        sender,
        signup_url: &signup,
        tag: "",
    };
    let own = crate::signup_mails::installation::published_page(&a.o.store, kind, &input).await;
    let inner = match own {
        Some(page) => {
            let words = page.controls.clone().unwrap_or_default();
            let prompt = words.prompt.map_or_else(String::new, |p| {
                format!(
                    "<p class=\"page-text\">{}</p>",
                    crate::util::html_escape(&p)
                )
            });
            let button = words.button.unwrap_or_else(|| button.into());
            format!(
                "<div class=\"reader-page\">{}</div>",
                crate::signup_mails::installation::page_body(
                    &page,
                    sender,
                    &format!("{prompt}{}", form(&button))
                )
                // The app's styles take the size from a bare heading; the app writes its own with these classes.
                .replacen("<h1>", "<h1 class=\"mb-5 text-2xl font-semibold\">", 1)
            )
        }
        None => format!(
            "<p class=\"mb-7 text-lg font-bold text-primary\">{}</p>\
             <h1 class=\"mb-5 text-2xl font-semibold\">{title}</h1>{}",
            crate::util::html_escape(sender),
            form(button)
        ),
    };
    html.replace(
        "</body>",
        &format!(
            "<noscript><main class=\"flex min-h-screen justify-center px-4 py-[clamp(16px,6vh,72px)]\">\
             <div class=\"h-fit w-full max-w-xl rounded-xl border border-border bg-card p-[clamp(24px,6vw,48px)] shadow-(--schatten)\">\
             {inner}</div></main></noscript></body>"
        ),
    )
}

const LINK_DEAD: (&str, &str) = (
    "Dieser Link ist nicht mehr gültig",
    "Bitte tragen Sie sich auf der Website noch einmal ein.",
);

/// The answer page of the confirmation form without JavaScript.
fn form_answer(status: StatusCode, title: &str, text: &str) -> Response {
    plain_page(status, title, text, "")
}

/// Which newsletter a link belongs to: the one of its token, else the one in the address, else the installation's.
async fn link_customer(a: &App, uri: &axum::http::Uri, token: &str) -> u64 {
    if let Ok(Some(id)) = crate::link_address::token_customer(&a.o.store, token).await {
        return id;
    }
    let key = uri
        .path()
        .strip_prefix("/c/")
        .and_then(|p| p.split('/').next());
    match key {
        Some(key) => match a.kunde(key).await {
            Ok(c) => c.id,
            Err(_) => crate::mailserver::MANDANT,
        },
        None => crate::mailserver::MANDANT,
    }
}

/// The published own words of a page as the answer to a request without JavaScript; `None`: nobody changed it. `tag`
/// fills the page about a preregistration.
async fn own_answer(
    a: &App,
    status: StatusCode,
    customer_id: u64,
    newsletter: Option<u64>,
    kind: crate::signup_mails::Kind,
    tag: &str,
) -> Option<Response> {
    let customer = a.o.store.fuer(customer_id).customer().await.ok()?;
    let sender = a.absender_name(customer_id).await;
    let n = match newsletter {
        Some(id) => a.o.store.newsletter(id).await.ok(),
        None => None,
    };
    let signup = customer.signup_url(&a.o.public_url);
    let input = crate::signup_mails::PageInput {
        customer: &customer,
        newsletter: n.as_ref(),
        sender: &sender,
        signup_url: &signup,
        tag,
    };
    let page = crate::signup_mails::installation::published_page(&a.o.store, kind, &input).await?;
    let body = crate::signup_mails::installation::page_body(&page, &sender, "");
    let html = crate::signup_mails::installation::document(&page.title, &body, customer.color());
    Some(plain_response(status, html))
}

/// Published own words where there are some, otherwise the usual answer.
async fn answer_page(
    a: &App,
    status: StatusCode,
    customer_id: u64,
    newsletter: Option<u64>,
    kind: crate::signup_mails::Kind,
    title: &str,
    text: &str,
) -> Response {
    match own_answer(a, status, customer_id, newsletter, kind, "").await {
        Some(r) => r,
        None => form_answer(status, title, text),
    }
}

async fn already_page(a: &App, customer_id: u64) -> Response {
    answer_page(
        a,
        StatusCode::OK,
        customer_id,
        None,
        crate::signup_mails::Kind::PageAlready,
        "Sie sind schon angemeldet",
        "Ihre Anmeldung ist bereits bestätigt, Sie müssen nichts weiter tun.",
    )
    .await
}

/// A link that is not known here, as the answer to a button pressed without JavaScript.
pub(crate) async fn dead_link_page(a: &App, customer_id: u64) -> Response {
    dead_link(a, StatusCode::NOT_FOUND, customer_id).await
}

async fn dead_link(a: &App, status: StatusCode, customer_id: u64) -> Response {
    answer_page(
        a,
        status,
        customer_id,
        None,
        crate::signup_mails::Kind::PageLinkExpired,
        LINK_DEAD.0,
        LINK_DEAD.1,
    )
    .await
}

async fn paused_page(a: &App, customer_id: u64) -> Response {
    answer_page(
        a,
        StatusCode::SERVICE_UNAVAILABLE,
        customer_id,
        None,
        crate::signup_mails::Kind::PageClosed,
        "Zurzeit keine Anmeldung",
        PAUSED,
    )
    .await
}

async fn form_error_page(a: &App, customer_id: u64, e: StoreError) -> Response {
    match e {
        StoreError::NotFound => dead_link(a, StatusCode::NOT_FOUND, customer_id).await,
        StoreError::Expired => dead_link(a, StatusCode::GONE, customer_id).await,
        e => failure("Confirm without script", e),
    }
}

async fn confirm_without_script(
    State(a): St,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    uri: axum::http::Uri,
    headers: HeaderMap,
    Query(q): Query<TokenParam>,
) -> Response {
    let owner = link_customer(&a, &uri, &q.token).await;
    if paused_token(&a, &q.token).await.is_some() {
        return paused_page(&a, owner).await;
    }
    let ip = client_ip(&headers, peer, &a.o.installation.proxys());
    let confirmed =
        a.o.store
            .confirm_abo(&q.token, (a.o.clock)(), &ip, ConfirmedBy::Button)
            .await;
    match confirmed {
        Ok((c, id)) => match welcome(&a, &c, id).await {
            Ok(_) => {
                answer_page(
                    &a,
                    StatusCode::OK,
                    c.mandant_id,
                    id,
                    crate::signup_mails::Kind::PageConfirmed,
                    "Sie sind angemeldet",
                    "Sie können diese Seite schließen.",
                )
                .await
            }
            Err(r) => r,
        },
        Err(StoreError::NotFound) if already(&a, &q.token).await => already_page(&a, owner).await,
        Err(e) => form_error_page(&a, owner, e).await,
    }
}

async fn preregister_without_script(
    State(a): St,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    uri: axum::http::Uri,
    headers: HeaderMap,
    Query(q): Query<TokenParam>,
) -> Response {
    let owner = link_customer(&a, &uri, &q.token).await;
    if paused_token(&a, &q.token).await.is_some() {
        return paused_page(&a, owner).await;
    }
    match a.o.store.preregistration_confirmed(&q.token).await {
        Ok(true) => return already_page(&a, owner).await,
        Ok(false) => {}
        Err(e) => return failure("Confirm without script", e),
    }
    let ip = client_ip(&headers, peer, &a.o.installation.proxys());
    // The name of the tag is read before the link is used up.
    let tag =
        a.o.store
            .vormerkung_pruefen(&q.token, (a.o.clock)())
            .await
            .unwrap_or_default();
    let done =
        a.o.store
            .vormerkung_bestaetigen(&q.token, (a.o.clock)(), &ip, ConfirmedBy::Button)
            .await;
    match done {
        Ok(()) => match own_answer(
            &a,
            StatusCode::OK,
            owner,
            None,
            crate::signup_mails::Kind::PageTagConfirmed,
            &tag,
        )
        .await
        {
            Some(r) => r,
            None => form_answer(
                StatusCode::OK,
                "Ihr Eintrag ist bestätigt",
                "Sie können diese Seite schließen.",
            ),
        },
        Err(e) => form_error_page(&a, owner, e).await,
    }
}

/// The UI with the colour of the customer from the address.
async fn kunden_spa(
    State(a): St,
    uri: axum::http::Uri,
    host: Option<Extension<CustomerHost>>,
    Path(kennung): Path<String>,
) -> Response {
    let m = match a.kunde(&kennung).await {
        Ok(m) => m,
        Err(r) if r.status() == StatusCode::NOT_FOUND => {
            return match deleted_link(&a, &kennung, &uri).await {
                Some(r) => r,
                None => not_found(uri).await,
            };
        }
        Err(r) => return r,
    };
    let current = m.kennung.clone().unwrap_or_default();
    // A former address leads to the current one, path below it and token unchanged.
    if host.is_none() && current != kennung {
        let rest = uri
            .path_and_query()
            .and_then(|p| p.as_str().strip_prefix(&format!("/c/{kennung}")));
        if let Some(rest) = rest {
            return Redirect::temporary(&format!("/c/{current}{rest}")).into_response();
        }
    }
    let path = uri.path().strip_prefix(&format!("/c/{kennung}"));
    // On the customer's own address the paths have no `/c/…`; the page learns the customer from the meta tag.
    page_with_preview(&a, &m, path.unwrap_or_default(), |html| {
        if host.is_some() {
            html.replace(
                "<head>",
                &format!("<head><meta name=\"newsletter-customer\" content=\"{current}\">"),
            )
        } else {
            html.replace(
                "href=\"/theme.css\"",
                &format!("href=\"/c/{current}/theme.css\""),
            )
        }
    })
    .await
}

/// A link from an old mail of a deleted customer (`key` is its address key). `None`: no customer was deleted with
/// this key, or the path is not one a mail links to. A recipient who was assigned to another customer before keeps a
/// working link there; everyone else learns that no mails come any more.
pub(crate) async fn deleted_link(a: &App, key: &str, uri: &axum::http::Uri) -> Option<Response> {
    let page = [
        "/unsubscribe",
        "/confirm",
        "/preregistration/confirm",
        "/preregistration/unsubscribe",
    ]
    .into_iter()
    .find(|p| uri.path().ends_with(p))?;
    match crate::customer_lifecycle::deleted_key(&a.o.store, key).await {
        Ok(true) => {}
        Ok(false) => return None,
        Err(e) => return Some(failure("Read deleted customer", e)),
    }
    let query = uri.query().unwrap_or_default();
    let token = url::form_urlencoded::parse(query.as_bytes())
        .find(|(k, _)| k == "token")
        .map(|(_, v)| v.into_owned())
        .unwrap_or_default();
    let owner = async {
        match crate::link_address::token_customer(&a.o.store, &token).await? {
            Some(id) => a.o.store.fuer(id).customer().await.map(Some),
            None => Ok(None),
        }
    };
    Some(match owner.await {
        Ok(Some(m)) => {
            Redirect::to(&format!("{}{page}?{query}", m.base_url(&a.o.public_url))).into_response()
        }
        Ok(None) => gone_page(a).await,
        Err(e) => failure("Read customer of link", e),
    })
}

pub(crate) async fn gone_page(a: &App) -> Response {
    installation_answer(
        a,
        StatusCode::OK,
        crate::signup_mails::Kind::PageListGone,
        "Diese Liste gibt es nicht mehr, Sie bekommen keine Mails mehr.",
        "Den Newsletter, aus dem dieser Link stammt, gibt es nicht mehr. Sie müssen nichts tun.",
    )
    .await
}

/// A page of the installation: published own words where there are some.
pub(crate) async fn installation_answer(
    a: &App,
    status: StatusCode,
    kind: crate::signup_mails::Kind,
    title: &str,
    text: &str,
) -> Response {
    answer_page(
        a,
        status,
        crate::mailserver::MANDANT,
        None,
        kind,
        title,
        text,
    )
    .await
}

/// The page of a newsletter; non-public and unknown ones do not exist.
async fn newsletter_spa(State(a): St, uri: axum::http::Uri, Path(nl): Path<String>) -> Response {
    match oeffentlich(&a, crate::mailserver::MANDANT, &nl).await {
        Ok(true) => first_signup_spa(State(a), uri).await,
        Ok(false) => not_found(uri).await,
        Err(e) => failure("Read newsletter", e),
    }
}

async fn kunden_newsletter_spa(
    state: St,
    uri: axum::http::Uri,
    host: Option<Extension<CustomerHost>>,
    Path((kennung, nl)): Path<(String, String)>,
) -> Response {
    let a = &state.0;
    let m = match a.kunde(&kennung).await {
        Ok(m) => m,
        Err(r) if r.status() == StatusCode::NOT_FOUND => return not_found(uri).await,
        Err(r) => return r,
    };
    match oeffentlich(a, m.id, &nl).await {
        Ok(true) => customer_signup_spa(state, uri, host, Path(kennung)).await,
        Ok(false) => not_found(uri).await,
        Err(e) => failure("Read newsletter", e),
    }
}

async fn oeffentlich(a: &App, mandant: u64, kennung: &str) -> Result<bool, StoreError> {
    let liste = a.o.store.fuer(mandant).newsletter_liste().await?;
    Ok(liste
        .iter()
        .any(|n| n.oeffentlich == 1 && n.kennung == kennung))
}

/// Unknown pages: status 404 with the UI (it shows „Seite nicht gefunden“); unknown API paths only get the status.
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
            // File names contain a content hash (Vite).
            h.insert(
                header::CACHE_CONTROL,
                HeaderValue::from_static("public, max-age=31536000, immutable"),
            );
            r
        }
        None => (StatusCode::NOT_FOUND, "Nicht gefunden").into_response(),
    }
}

/// A medium under its link (see `crate::media`). The name in the link is cosmetic; the token decides.
/// `?v=` is the thumbnail of the administration; it is no reader and is not counted.
async fn media_file(
    State(a): St,
    Path((token, _)): Path<(String, String)>,
    Query(q): Query<std::collections::HashMap<String, String>>,
) -> Response {
    serve_counted(
        &a,
        &token,
        a.o.store.public_medium(&token).await,
        !q.contains_key("v"),
    )
    .await
}

/// Photos from before the media library: `/photos/<token>.jpg`.
async fn photo(State(a): St, Path(file): Path<String>) -> Response {
    let token = file.strip_suffix(".jpg").unwrap_or_default();
    serve_counted(&a, token, a.o.store.public_medium(token).await, true).await
}

/// Serves a medium and counts the fetch (see `Store::count_fetch`) when something was found.
async fn serve_counted(
    a: &App,
    token: &str,
    found: Result<Option<(String, Vec<u8>)>, sqlx::Error>,
    count: bool,
) -> Response {
    if count && matches!(found, Ok(Some(_))) {
        a.o.store.count_fetch(token).await;
    }
    serve_medium(found)
}

fn serve_medium(found: Result<Option<(String, Vec<u8>)>, sqlx::Error>) -> Response {
    match found {
        Ok(Some((mime, data))) => {
            let mut r = data.into_response();
            let h = r.headers_mut();
            h.insert(
                header::CONTENT_TYPE,
                HeaderValue::from_str(&mime)
                    .unwrap_or_else(|_| HeaderValue::from_static("application/octet-stream")),
            );
            // One day, so that a replaced file reaches every reader by the next day.
            h.insert(
                header::CACHE_CONTROL,
                HeaderValue::from_static("public, max-age=86400"),
            );
            h.insert(
                header::X_CONTENT_TYPE_OPTIONS,
                HeaderValue::from_static("nosniff"),
            );
            r
        }
        Ok(None) => (StatusCode::NOT_FOUND, "Nicht gefunden").into_response(),
        Err(e) => {
            tracing::error!("reading a medium: {e}");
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
    let css = match a.kunde(kennung).await {
        Ok(m) => crate::theme::reader_css(m.color(), m.font.as_deref()),
        Err(r) => return r,
    };
    let mut r = css.into_response();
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
    /// Identifier of the newsletter of the page `/subscribe/<kennung>`.
    newsletter: String,
}

async fn settings(
    State(a): St,
    host: Option<Extension<CustomerHost>>,
    Query(q): Query<KundeParam>,
) -> Response {
    let m = match a.customer_of(&host, &q.kunde).await {
        Ok(m) => m,
        Err(r) => return r,
    };
    let liste = match a.o.store.fuer(m.id).newsletter_liste().await {
        Ok(l) => l,
        Err(e) => return failure("Read newsletter", e),
    };
    let offen: Vec<&Newsletter> = liste.iter().filter(|n| n.oeffentlich == 1).collect();
    let seite = offen.iter().find(|n| n.kennung == q.newsletter);
    if seite.is_none() && !q.newsletter.is_empty() {
        return (StatusCode::NOT_FOUND, "Nicht gefunden").into_response();
    }
    let shown = page_newsletter(&offen, seite);
    let thema = shown.map_or_else(|| m.texts(), |n| n.texte(&m)).topic;
    let form = signup_form(&a, &m, shown.copied()).await;
    let mut v = json!({
        "absender": a.absender_name(m.id).await,
        "akzentfarbe": m.color(),
        "signup": form,
        "thema": thema,
        "datenschutz_url": m.datenschutz_url,
        "impressum_url": m.impressum_url,
    });
    if !m.contact().is_empty() {
        v["contact"] = json!(m.contact());
    }
    let (sender, signup_url) = (a.absender_name(m.id).await, m.signup_url(&a.o.public_url));
    let texts = crate::signup_mails::own_pages(
        &a.o.store.fuer(m.id),
        &crate::signup_mails::PageInput {
            customer: &m,
            newsletter: None,
            sender: &sender,
            signup_url: &signup_url,
            tag: "",
        },
    )
    .await;
    // Only what somebody published: the reader app has the words of every other page itself.
    if !texts.is_empty() {
        v["texts"] = json!(texts);
    }
    if let Some(logo) = a.o.store.fuer(m.id).newsletter_page_logo(&m).await {
        v["logo"] = json!(logo);
    }
    let way = if host.is_some() {
        Way::Domain
    } else {
        Way::System
    };
    match a.protection().await {
        Ok(module) => {
            if let Some(sitekey) = module.sitekey(m.id, way) {
                let status_line =
                    match crate::status_line::on_signup_page(&a.o.store.fuer(m.id)).await {
                        Ok(visible) => visible,
                        Err(e) => return failure("Read status line setting", e),
                    };
                v["protection"] = json!({
                    "status_line": status_line,
                    "sitekey": sitekey,
                    "action": crate::signup_guard::ACTION,
                    "script": crate::signup_guard::SCRIPT_PATH,
                    "api": crate::signup_guard::API_PATH,
                });
            }
        }
        Err(r) => return r,
    }
    // Confirmation and unsubscribe pages use this too; they must not lead to a page that is switched off.
    if !m.signup_page {
        v["signup_page"] = json!(false);
    }
    // Own words for what the form says by itself.
    match a.o.store.fuer(m.id).reader_messages().await {
        Ok(own) if !own.in_form().is_empty() => v["messages"] = json!(own.in_form()),
        Ok(_) => {}
        Err(e) => return failure("Read own messages", e),
    }
    // The page shows "no sign-up at the moment" instead of the form.
    if m.archived_at.is_some() {
        v["paused"] = json!(true);
    }
    // With only one newsletter the response stays as before the split (its name is an internal default name); the empty
    // list means „zurzeit keine Anmeldung“.
    if liste.len() > 1 || offen.is_empty() {
        v["newsletter"] = json!(seite.map(|n| &n.kennung));
        if offen.len() > 1 {
            v["several"] = json!(SeveralText::of(&a.absender_name(m.id).await, &form));
        }
        v["liste"] = offen
            .iter()
            .map(|n| json!({"kennung": n.kennung, "name": n.name, "beschreibung": n.beschreibung.as_deref().unwrap_or_default()}))
            .collect();
    }
    api(StatusCode::OK, v)
}

/// The newsletter whose signup page is shown: the addressed one, otherwise the standard one.
fn page_newsletter<'a>(
    public: &'a [&'a Newsletter],
    addressed: Option<&'a &'a Newsletter>,
) -> Option<&'a &'a Newsletter> {
    addressed
        .or_else(|| public.iter().find(|n| n.standard == 1))
        .or_else(|| public.first())
}

/// The signup page of a newsletter as readers get it (card E2A85267).
async fn signup_form(
    a: &App,
    customer: &Customer,
    newsletter: Option<&Newsletter>,
) -> crate::signup_mails::SignupForm {
    let sender = a.absender_name(customer.id).await;
    let signup_url = customer.signup_url(&a.o.public_url);
    let input = crate::signup_mails::PageInput {
        customer,
        newsletter,
        sender: &sender,
        signup_url: &signup_url,
        tag: "",
    };
    crate::signup_mails::signup_page(&a.o.store.fuer(customer.id), &input).await
}

/// What the signup page says around the list of several newsletters; part of the proof of consent.
#[derive(serde::Serialize)]
struct SeveralText {
    legend: String,
    note: String,
}

impl SeveralText {
    /// The page's own words, otherwise the usual ones.
    fn of(sender: &str, form: &crate::signup_mails::SignupForm) -> Self {
        let own = |words: &str, usual: String| match words.trim() {
            "" => usual,
            w => w.to_string(),
        };
        let from = match sender.trim() {
            "" => String::new(),
            s => format!("von {s} "),
        };
        SeveralText {
            legend: own(
                &form.choice_title,
                format!("Das möchte ich {from}per E-Mail erhalten:"),
            ),
            note: own(&form.choice_hint, "Für jeden gewählten Newsletter bekommen Sie eine eigene Bestätigungs-Mail. Erst mit dem Klick auf den \
                   Link darin sind Sie angemeldet. Von jedem Newsletter können Sie sich jederzeit über den Link in jeder \
                   E-Mail abmelden.".into()),
        }
    }

    /// Question, every chosen newsletter as the page describes it, and the note; `App.svelte` puts it together the
    /// same way.
    fn wording(&self, chosen: &[Newsletter]) -> String {
        let mut lines = vec![self.legend.clone()];
        lines.extend(
            chosen
                .iter()
                .map(|n| match n.beschreibung.as_deref().unwrap_or_default() {
                    "" => n.name.clone(),
                    d => format!("{}: {d}", n.name),
                }),
        );
        lines.push(self.note.clone());
        lines.join("\n")
    }
}

/// What the person agreed to on the signup page, to be recorded with the consent: the sentence next to the box, or
/// with several public newsletters the question with the chosen ones. A page loaded before the text changed is
/// refused: the record must say what the person saw. `None`: a caller that names no newsletter although there are
/// several has not shown the page.
async fn page_wording(
    a: &App,
    customer: &Customer,
    chosen: Option<&[Newsletter]>,
    seen: Option<&str>,
) -> Result<Option<String>, Response> {
    let list =
        a.o.store
            .fuer(customer.id)
            .newsletter_liste()
            .await
            .map_err(|e| failure("Read newsletters", e))?;
    let public: Vec<&Newsletter> = list.iter().filter(|n| n.oeffentlich == 1).collect();
    let current = if public.len() > 1 {
        let Some(chosen) = chosen else {
            return Ok(None);
        };
        // Every newsletter has a signup page with words of its own; the text sent back tells which one was open.
        let sender = a.absender_name(customer.id).await;
        let first = page_newsletter(&public, None).copied();
        let mut usual = None;
        for n in first.into_iter().chain(
            public
                .iter()
                .copied()
                .filter(|n| first.is_none_or(|f| f.id != n.id)),
        ) {
            let form = signup_form(a, customer, Some(n)).await;
            let wording = SeveralText::of(&sender, &form).wording(chosen);
            if seen.is_none_or(|s| s == wording) {
                return Ok(Some(wording));
            }
            usual.get_or_insert(wording);
        }
        usual.unwrap_or_default()
    } else {
        let shown = page_newsletter(&public, None).copied();
        signup_form(a, customer, shown).await.consent_wording()
    };
    if seen.is_some_and(|s| s != current) {
        return Err(api(
            StatusCode::UNPROCESSABLE_ENTITY,
            json!({"fehler": "Der Text zur Einwilligung wurde gerade geändert. Bitte laden Sie die Seite neu.",
                   "feld": "einwilligung"}),
        ));
    }
    Ok(Some(current))
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct SignupBody {
    email: String,
    einwilligung: bool,
    website: String,
    quelle: String,
    /// Identifier of the customer (signup page under `/c/<kennung>/`); empty: the first.
    kunde: String,
    /// Ticked newsletters (identifiers); without the field the only public one or the standard one.
    newsletters: Option<Vec<String>>,
    /// Answer of the signup protection's widget, if the page shows it.
    protection: String,
    /// The consent sentence the page showed next to the box.
    consent_wording: Option<String>,
}

fn clean_source(s: &str) -> String {
    s.chars()
        .filter(|c| !c.is_control())
        .collect::<String>()
        .trim()
        .chars()
        .take(MAX_SOURCE)
        .collect()
}

/// Unambiguous normal form of an address: local part ASCII only (spelling stays), domain per IDNA in ASCII and lower
/// case. `None` for an invalid address. Only this form is stored, compared and mailed; so a similar-looking address
/// (e.g. with `İ`) does not hit a foreign contact.
pub fn normalize_email(s: &str) -> Option<String> {
    if !plausible_email(s) {
        return None;
    }
    let at = s.rfind('@')?;
    let (local, domain) = (&s[..at], &s[at + 1..]);
    // No SMTPUTF8: reject non-ASCII in the local part; no domain literals like [192.0.2.1].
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
        // An unreadable header line makes the chain invalid.
        .map(|v| v.to_str().unwrap_or("ungültig"));
    proxies.client_ip(peer.ip(), xff).to_string()
}

/// Key of the throttle: IPv4 per address, IPv6 per /64 (one connection usually has a whole /64).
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
    /// Counts a signup per key in fixed one-minute windows.
    pub(crate) fn allow(&self, key: &str, now: DateTime<Utc>) -> bool {
        self.allow_n(key, self.o.signup_limit, chrono::Duration::minutes(1), now)
    }

    /// Counts requests per key in fixed windows of length `window`, at most `limit` per window.
    pub(crate) fn allow_n(
        &self,
        key: &str,
        limit: u32,
        window: chrono::Duration,
        now: DateTime<Utc>,
    ) -> bool {
        self.reserve(std::iter::once((key, limit)), window, 1, now)
    }

    fn reserve<'a>(
        &self,
        limits: impl Iterator<Item = (&'a str, u32)> + Clone,
        window: chrono::Duration,
        count: u32,
        now: DateTime<Utc>,
    ) -> bool {
        let mut counters = self.limiter.lock().unwrap_or_else(|e| e.into_inner());
        if counters.len() > 10_000 {
            counters.retain(|_, (start, _)| now - *start < chrono::Duration::hours(1));
        }
        let current = |(start, used)| if now - start < window { used } else { 0 };
        if limits.clone().any(|(key, limit)| {
            let used = counters.get(key).copied().map_or(0, current);
            count > limit.saturating_sub(used)
        }) {
            return false;
        }
        for (key, _) in limits {
            let counter = counters.entry(key.to_string()).or_insert((now, 0));
            *counter = match *counter {
                (start, used) if now - start < window => (start, used + count),
                _ => (now, count),
            };
        }
        true
    }

    /// Charge all possible mails in a request against both limits together, regardless of the address.
    /// Unscoped account-link requests share their own budget, separate from customer signups.
    pub(crate) fn allow_mails(
        &self,
        customer: Option<u64>,
        source: &str,
        count: usize,
        now: DateTime<Utc>,
    ) -> bool {
        let source_key = format!("mails-from {source}");
        let customer_key = format!("mails-for {customer:?}");
        let limits = [
            (source_key.as_str(), 30),
            (customer_key.as_str(), self.o.mail_limit_per_hour),
        ];
        self.reserve(
            limits.into_iter(),
            chrono::Duration::hours(1),
            u32::try_from(count).unwrap_or(u32::MAX),
            now,
        )
    }
}

fn mails_exhausted() -> Response {
    api(
        StatusCode::TOO_MANY_REQUESTS,
        json!({"fehler": "zuviele", "retry": "hour"}),
    )
}

async fn signup(
    State(a): St,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    host: Option<Extension<CustomerHost>>,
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
    // Honeypot: programs fill in the hidden field; they see the same response, but nothing happens.
    if !b.website.is_empty() {
        let page = match a.customer_of(&host, &b.kunde).await {
            Ok(kunde) => match wahl(&a, &kunde, b.newsletters.as_deref()).await {
                Ok(w) => Some(pending_page(&a, &kunde, &w).await),
                Err(_) => None,
            },
            Err(_) => None,
        };
        return danke(false, page);
    }
    let email = match check_email(&b) {
        Ok(v) => v,
        Err(r) => return r,
    };
    let kunde = match a.customer_of(&host, &b.kunde).await {
        Ok(m) => m,
        Err(r) => return r,
    };
    if kunde.archived_at.is_some() {
        return paused();
    }
    // Only the signup page posts here; opt-in forms and the website have their own endpoints.
    if !kunde.signup_page {
        return api(StatusCode::NOT_FOUND, json!({"fehler": "keine_seite"}));
    }
    let wahl = match wahl(&a, &kunde, b.newsletters.as_deref()).await {
        Ok(w) => w,
        Err(r) => return r,
    };
    let source = match check_einwilligung(&b) {
        Ok(source) => source,
        Err(r) => return r,
    };
    let chosen = b.newsletters.is_some().then_some(wahl.as_slice());
    let wording = match page_wording(&a, &kunde, chosen, b.consent_wording.as_deref()).await {
        Ok(w) => w,
        Err(r) => return r,
    };
    let way = if host.is_some() {
        Way::Domain
    } else {
        Way::System
    };
    let immediate = match signup_immediate(&a, kunde.id).await {
        Ok(mode) => mode,
        Err(response) => return response,
    };
    if let Err(r) = protection_check(
        &a,
        kunde.id,
        way,
        &b.protection,
        &ip,
        origin_of(&headers),
        now,
        immediate,
    )
    .await
    {
        return r;
    }
    if let Some(r) = domain_refusal(&a, &email, &b.email).await {
        return r;
    }
    let input = SignupInput {
        email,
        source,
        consent_version: String::new(),
        ip,
        now,
    };
    store_signup(&a, &kunde, wahl, input, immediate, wording.as_deref()).await
}

/// The answer if the domain of a new address cannot take mail (card 103686A2). Only after bot protection and the
/// limit per sender; it depends on the domain alone, so it tells nothing about who is stored.
async fn domain_refusal(a: &App, email: &str, typed: &str) -> Option<Response> {
    let message = a.o.installation.address_check.refusal(email, typed).await?;
    Some(api(
        StatusCode::UNPROCESSABLE_ENTITY,
        json!({"fehler": message, "feld": "email"}),
    ))
}

const PROTECTION_FAILED: &str = "Die Sicherheitsprüfung hat nicht geklappt. Bitte laden Sie die Seite neu und versuchen Sie es noch einmal.";

impl App {
    async fn protection(&self) -> Result<Arc<Module>, Response> {
        Module::of(&self.o.store, &self.o.public_url)
            .await
            .map_err(|e| failure("Read signup protection", e))
    }
}

/// The page a request came from; only its host name is ever kept.
fn origin_of(headers: &HeaderMap) -> Option<&str> {
    headers.get(header::ORIGIN).and_then(|o| o.to_str().ok())
}

/// The signup protection's verdict on one signup; the response if it does not pass.
#[allow(clippy::too_many_arguments)]
async fn protection_check(
    a: &App,
    customer: u64,
    way: Way,
    token: &str,
    ip: &str,
    origin: Option<&str>,
    now: DateTime<Utc>,
    required: bool,
) -> Result<(), Response> {
    let from = Submission { origin, form: None };
    match a
        .protection()
        .await?
        .check(customer, way, token, ip, from, now)
        .await
    {
        Verdict::Passed => Ok(()),
        Verdict::NotProtected if !required => Ok(()),
        Verdict::NotProtected => Err(api(
            StatusCode::SERVICE_UNAVAILABLE,
            json!({"fehler": ANMELDUNG_GESTOERT}),
        )),
        Verdict::Rejected => Err(api(
            StatusCode::UNPROCESSABLE_ENTITY,
            json!({"fehler": PROTECTION_FAILED, "feld": "protection", "message": PROTECTION_FAILED, "field": "protection"}),
        )),
        Verdict::Unavailable => Err(failure("Signup protection", "database unavailable")),
    }
}

/// The script of the opt-in forms. A few minutes in the browser's cache, then asked again: a correction reaches every
/// website soon, and an unchanged script costs one empty answer.
async fn form_script(headers: HeaderMap) -> Response {
    static SCRIPT: std::sync::LazyLock<(String, HeaderValue)> = std::sync::LazyLock::new(|| {
        use sha2::{Digest, Sha256};
        let script = crate::ways::form_script();
        let hash: String = Sha256::digest(script.as_bytes())[..12]
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        let etag = HeaderValue::from_str(&format!("\"{hash}\"")).expect("hex is a header value");
        (script, etag)
    });
    let (script, etag) = &*SCRIPT;
    // A proxy that compresses turns the tag into a weak one (`W/"…"`): the part in quotes still names the content.
    let known = headers
        .get(header::IF_NONE_MATCH)
        .and_then(|v| v.to_str().ok())
        .zip(etag.to_str().ok())
        .is_some_and(|(sent, own)| sent.contains(own));
    let mut r = if known {
        StatusCode::NOT_MODIFIED.into_response()
    } else {
        script.as_str().into_response()
    };
    let h = r.headers_mut();
    h.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/javascript; charset=utf-8"),
    );
    h.insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("public, max-age=300"),
    );
    // Public and the same for everyone: a website may load it with `crossorigin`.
    h.insert(
        header::ACCESS_CONTROL_ALLOW_ORIGIN,
        HeaderValue::from_static("*"),
    );
    h.insert(header::ETAG, etag.clone());
    r
}

/// The fields of a form for its place on a website (card 656D40E8): checked parts as JSON, never markup. The browser
/// asks on every view, so a published change shows at once.
async fn form_parts(
    State(a): St,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Path(public_id): Path<String>,
    Query(q): Query<HashMap<String, String>>,
) -> Response {
    // Every view of a page asks, and many readers may share one address: only a flood is turned away.
    let ip = client_ip(&headers, peer, &a.o.installation.proxys());
    let key = format!("form-parts:{}", limit_key(&ip));
    let mut r = if a.allow_n(&key, 600, chrono::Duration::minutes(1), (a.o.clock)()) {
        let link = q.get("preview").map(String::as_str);
        match read_form_parts(&a, &headers, &public_id, link).await {
            Ok(answer) => api(StatusCode::OK, answer),
            Err(StoreError::NotFound) => form_not_found(),
            Err(e) => failure("Read form template", e),
        }
    } else {
        api(
            StatusCode::TOO_MANY_REQUESTS,
            json!({"fehler": "Zu viele Anfragen. Bitte warten Sie kurz."}),
        )
    };
    r.headers_mut().insert(
        header::ACCESS_CONTROL_ALLOW_ORIGIN,
        HeaderValue::from_static("*"),
    );
    r
}

async fn read_form_parts(
    a: &App,
    headers: &HeaderMap,
    public_id: &str,
    link: Option<&str>,
) -> Result<serde_json::Value, StoreError> {
    let (customer, way) = a.o.store.way_public(public_id).await?;
    if way.integration != crate::ways::Integration::Domain {
        return Err(StoreError::NotFound);
    }
    let store = a.o.store.fuer(customer);
    let (parts, preview) = match link {
        Some(token) => {
            let now = (a.o.clock)();
            let (parts, preview) =
                crate::form_templates::linked(&store, &a.o.public_url, &way, token, now).await?;
            (parts, Some(preview))
        }
        None => {
            let parts = crate::form_templates::published(&store, &a.o.public_url, &way).await?;
            (parts, None)
        }
    };
    // A browser names the website it asks for; without that it is nobody's embed code.
    if headers.contains_key(header::ORIGIN) {
        crate::form_templates::seen(&store, &way, (a.o.clock)()).await?;
    }
    let parts: Vec<_> = parts.iter().map(crate::form_html::Part::json).collect();
    Ok(match preview {
        Some(preview) => json!({"parts": parts, "preview": preview}),
        None => json!({"parts": parts}),
    })
}

async fn protection_script() -> Response {
    // The core's widget offers `window.turnstile`; the embed code of forms reads the same object under our own name.
    static SCRIPT: std::sync::LazyLock<String> = std::sync::LazyLock::new(|| {
        // The core's widget runs inside the console output's wrapper, which hands it its own `fetch` and `Worker`.
        // The name `window.turnstile` is only borrowed: the two wrappers and older embed codes read it. A page with
        // Turnstile forms gets it back after a moment, so those forms load and use Cloudflare's widget (card 656D40E8).
        format!(
            "((before) => {{\n{}(function (fetch, Worker) {{\n{}\n}});\n{} = window.turnstile;\n{}\n{}}})(window.turnstile);\n",
            include_str!("debug_console.js"),
            verification::WIDGET,
            crate::signup_guard::SCRIPT_GLOBAL,
            include_str!("status_line.js"),
            include_str!("turnstile_name.js")
        )
    });
    let mut r = (
        [(header::CONTENT_TYPE, "text/javascript; charset=utf-8")],
        SCRIPT.as_str(),
    )
        .into_response();
    r.headers_mut().insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("public, max-age=3600"),
    );
    r
}

/// The answer of the core with CORS for pages the protection knows (forms on a customer's website).
fn protection_answer(
    module: &Module,
    headers: &HeaderMap,
    a: verification::BrowserAnswer,
) -> Response {
    let status = StatusCode::from_u16(a.status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
    let mut r = (status, [(header::CONTENT_TYPE, "application/json")], a.body).into_response();
    let h = r.headers_mut();
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    h.insert(header::VARY, HeaderValue::from_static("origin"));
    if let Some(origin) = headers.get(header::ORIGIN)
        && origin.to_str().is_ok_and(|o| module.allowed_origin(o))
    {
        h.insert(header::ACCESS_CONTROL_ALLOW_ORIGIN, origin.clone());
    }
    r
}

/// Whether the widget of the form shows its status line; any website may ask (card 4E74AE45).
async fn protection_status_line(
    State(a): St,
    axum::extract::Query(q): axum::extract::Query<std::collections::HashMap<String, String>>,
) -> Response {
    let form = q.get("form").map_or("", String::as_str);
    match crate::status_line::on_form(&a.o.store, form).await {
        Ok(visible) => (
            [
                (header::ACCESS_CONTROL_ALLOW_ORIGIN, "*"),
                (header::CACHE_CONTROL, "no-store"),
            ],
            Json(json!({"visible": visible})),
        )
            .into_response(),
        Err(e) => failure("Read status line setting", e),
    }
}

/// Whether the widget with this sitekey logs its steps to the console; any website may ask (card 77D0D146).
async fn protection_debug(
    State(a): St,
    axum::extract::Query(q): axum::extract::Query<std::collections::HashMap<String, String>>,
) -> Response {
    let module = match a.protection().await {
        Ok(m) => m,
        Err(r) => return r,
    };
    match module
        .debug_console(q.get("sitekey").map_or("", String::as_str))
        .await
    {
        Ok(console) => (
            [
                (header::ACCESS_CONTROL_ALLOW_ORIGIN, "*"),
                (header::CACHE_CONTROL, "no-store"),
            ],
            Json(json!({"console": console})),
        )
            .into_response(),
        Err(e) => failure("Read console output setting", e),
    }
}

async fn protection_preflight() -> Response {
    (
        StatusCode::NO_CONTENT,
        [
            (header::ACCESS_CONTROL_ALLOW_ORIGIN, "*"),
            (header::ACCESS_CONTROL_ALLOW_METHODS, "POST"),
            (header::ACCESS_CONTROL_ALLOW_HEADERS, "content-type"),
            (header::ACCESS_CONTROL_MAX_AGE, "600"),
        ],
    )
        .into_response()
}

fn visitor_ip(a: &App, headers: &HeaderMap, peer: SocketAddr) -> std::net::IpAddr {
    client_ip(headers, peer, &a.o.installation.proxys())
        .parse()
        .unwrap_or(peer.ip())
}

async fn protection_challenge(
    State(a): St,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let module = match a.protection().await {
        Ok(m) => m,
        Err(r) => return r,
    };
    let origin = headers.get(header::ORIGIN).and_then(|o| o.to_str().ok());
    let ip = visitor_ip(&a, &headers, peer);
    let answer = module.challenge(&body, origin, ip, (a.o.clock)()).await;
    protection_answer(&module, &headers, answer)
}

async fn protection_solve(
    State(a): St,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let module = match a.protection().await {
        Ok(m) => m,
        Err(r) => return r,
    };
    let ip = visitor_ip(&a, &headers, peer);
    let answer = module.solve(&body, ip, (a.o.clock)());
    protection_answer(&module, &headers, answer)
}

/// A confirmation page as the reader app shows it (card 336C5489); `newsletter` `None`: the customer's first.
async fn reader_page(
    a: &App,
    kunde: &Customer,
    newsletter: Option<&Newsletter>,
    kind: crate::signup_mails::Kind,
) -> Value {
    let sender = a.absender_name(kunde.id).await;
    let signup_url = kunde.signup_url(&a.o.public_url);
    let input = crate::signup_mails::PageInput {
        customer: kunde,
        newsletter,
        sender: &sender,
        signup_url: &signup_url,
        tag: "",
    };
    json!(crate::signup_mails::reader_page(&a.o.store.fuer(kunde.id), kind, &input).await)
}

/// The page "Bitte bestätigen" after a signup; for several newsletters at once the fixed text.
async fn pending_page(a: &App, kunde: &Customer, wahl: &[Newsletter]) -> Value {
    match wahl {
        [n] => reader_page(a, kunde, Some(n), crate::signup_mails::Kind::PagePending).await,
        _ => {
            let sender = a.absender_name(kunde.id).await;
            let signup_url = kunde.signup_url(&a.o.public_url);
            json!(
                crate::signup_mails::reader_page_several(
                    &a.o.store.fuer(kunde.id),
                    &crate::signup_mails::PageInput {
                        customer: kunde,
                        newsletter: None,
                        sender: &sender,
                        signup_url: &signup_url,
                        tag: "",
                    }
                )
                .await
            )
        }
    }
}

/// The newsletters being signed up to.
async fn wahl(
    a: &App,
    kunde: &Customer,
    gewuenscht: Option<&[String]>,
) -> Result<Vec<Newsletter>, Response> {
    let liste =
        a.o.store
            .fuer(kunde.id)
            .newsletter_liste()
            .await
            .map_err(|e| failure("Read newsletter", e))?;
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
    danke(false, None)
}

/// Response to signup and preregistration. `sofort`: the form counts without a confirmation mail. That depends only on
/// its setting, never on the address: the response does not reveal who is already stored.
/// `page`: the page "Bitte bestätigen" for the reader app (card 336C5489).
fn danke(sofort: bool, page: Option<Value>) -> Response {
    let mut v = json!({"ergebnis": "danke"});
    if sofort {
        v["sofort"] = json!(true);
    } else if let Some(page) = page {
        v["page"] = page;
    }
    api(StatusCode::OK, v)
}

/// Checks the address and returns its normal form.
fn check_email(b: &SignupBody) -> Result<String, Response> {
    normalize_email(b.email.trim()).ok_or_else(|| {
        api(
            StatusCode::UNPROCESSABLE_ENTITY,
            json!({"fehler": INVALID_EMAIL, "feld": "email"}),
        )
    })
}

/// Checks the consent and returns the source.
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

/// Address and consent together; returns address and source.
fn check_signup(b: &SignupBody) -> Result<(String, String), Response> {
    let email = check_email(b)?;
    Ok((email, check_einwilligung(b)?))
}

async fn signup_immediate(a: &App, customer: u64) -> Result<bool, Response> {
    crate::newsletter::bestaetigungsmail(&a.o.store.fuer(customer))
        .await
        .map(|confirmation_mail| !confirmation_mail)
        .map_err(|error| failure("Read signup confirmation setting", error))
}

/// Stores a signup and sends the confirmation messages in the background.
async fn store_signup(
    a: &App,
    kunde: &Customer,
    wahl: Vec<Newsletter>,
    input: SignupInput,
    sofort: bool,
    wording: Option<&str>,
) -> Response {
    if !a.allow_mails(Some(kunde.id), &limit_key(&input.ip), wahl.len(), input.now) {
        return mails_exhausted();
    }
    let page = Some(pending_page(a, kunde, &wahl).await);
    let st = a.o.store.fuer(kunde.id);
    let wahl = wahl
        .into_iter()
        .map(|n| {
            let consent = n.einwilligung();
            (n, consent)
        })
        .collect();
    let address = input.email.clone();
    let label = input.source.clone();
    let now = input.now;
    match signup_and_mail(a, kunde, wahl, input, sofort, None, wording).await {
        Ok(()) => {
            let entry = crate::entries::Entry {
                way: crate::entries::EntryWay::Signup,
                label: &label,
                form_id: None,
                tag_name: None,
                email: &address,
                at: now,
            };
            st.record_entry(&entry).await;
            danke(sofort, page)
        }
        Err(e) => failure("Save signup", e),
    }
}

/// Stores the signup for the chosen newsletters (each with its consent version) and sends the confirmation mails;
/// shared by the signup page, the PHP library and forms without tag.
async fn signup_and_mail(
    a: &App,
    kunde: &Customer,
    wahl: Vec<(Newsletter, String)>,
    input: SignupInput,
    immediate: bool,
    form_base: Option<&str>,
    wording: Option<&str>,
) -> Result<(), StoreError> {
    if wahl.is_empty() {
        return Ok(());
    }
    let abos: Vec<(u64, String)> = wahl.iter().map(|(n, v)| (n.id, v.clone())).collect();
    let st = a.o.store.fuer(kunde.id);
    let crate::abos::SignupOutcome {
        email: stored,
        tokens,
        already,
        contact,
    } = st.signup_abos(&input, &abos, immediate, wording).await?;
    // Subscribed to everything chosen: the answer looks like any other, only the info mail tells (card E81257AE).
    if kunde.already_subscribed_mail
        && already.len() == wahl.len()
        && let [(id, leave), ..] = already.as_slice()
        && let Some((n, _)) = wahl.iter().find(|(n, _)| n.id == *id)
    {
        let mut contact = st.contact_by_email(&stored).await?;
        let mut tx = st.pool().begin().await?;
        let due = crate::store::notify_daily(&mut tx, contact.id, "already", input.now).await?;
        tx.commit().await?;
        if due {
            contact.unsubscribe_token = leave.clone().or(contact.unsubscribe_token);
            send_info_mail(a, kunde, n, None, &contact).await;
        }
    }
    // The mails go out in the background, always to the stored address of the contact.
    if !tokens.is_empty()
        && let Some(ms) = a.standard_mailserver("Confirmation mail", kunde.id).await
    {
        for (id, token) in tokens {
            let Some((n, _)) = wahl.iter().find(|(n, _)| n.id == id) else {
                continue;
            };
            let ms = n.absender(&ms);
            let mail = crate::signup_mails::newsletter_confirm(
                &st,
                kunde,
                n,
                &ms.absender_name,
                &stored,
                &links::confirm_link(&kunde.confirm_base_url(&a.o.public_url, form_base), &token),
            )
            .await;
            let later = crate::confirmation_queue::Later {
                store: st.clone(),
                contact,
                token,
                confirm_base: form_base.map(str::to_string),
                now: input.now,
            };
            a.outbox.send_confirmation(ms, mail, later);
        }
    }
    Ok(())
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct WebsiteBody {
    email: String,
    #[serde(alias = "einwilligung")]
    consent: bool,
    /// Honeypot: people never fill it.
    website: String,
    #[serde(alias = "quelle")]
    source: String,
    #[serde(alias = "leser_ip")]
    reader_ip: String,
    turnstile: String,
    /// Newsletter key; without it the default newsletter (existing callers).
    newsletter: String,
    /// Public id of a form: its Turnstile secret key checks the answer. Without it the secret saved for the
    /// customer before the keys moved to the forms (existing callers).
    form: String,
    /// Id of the tag; preregistration only.
    tag: Option<String>,
    #[serde(alias = "einwilligung_version")]
    consent_version: String,
    #[serde(alias = "einwilligung_text")]
    consent_text: String,
}

impl WebsiteBody {
    /// The fields shared with the signup page of this program.
    fn signup(&self) -> SignupBody {
        SignupBody {
            email: self.email.clone(),
            einwilligung: self.consent,
            quelle: self.source.clone(),
            ..Default::default()
        }
    }
}

/// Checks the signature of a website server. Every customer has its own key: whoever's key matches the signature owns
/// the request. Without any key the way does not exist (404).
async fn website_tor(
    a: &App,
    uri: axum::http::Uri,
    headers: &HeaderMap,
    body: &Bytes,
) -> Result<(Customer, crate::website::Access, DateTime<Utc>), Response> {
    // Every customer has its own key: whoever's key matches the signature owns the signup.
    let kunden = match customer::list_all(&a.o.store).await {
        Ok(l) => l,
        Err(e) => return Err(failure("Read website key", e)),
    };
    let lesen = |wert: &Option<String>| {
        let wert = wert.as_deref()?;
        a.o.schluessel
            .decrypt(wert)
            .map_err(|e| tracing::error!("Website access not readable: {e}"))
            .ok()
    };
    let zugaenge: Vec<(Customer, String)> = kunden
        .into_iter()
        .filter_map(|m| lesen(&m.website_schluessel).map(|k| (m, k)))
        .collect();
    if zugaenge.is_empty() {
        return Err(not_found(uri).await);
    }
    let now = (a.o.clock)();
    let kopf = |n: &str| headers.get(n).and_then(|v| v.to_str().ok());
    let time = kopf("x-newsletter-time").or_else(|| kopf("x-newsletter-zeit"));
    let signature = kopf("x-newsletter-signature").or_else(|| kopf("x-newsletter-signatur"));
    let Some((kunde, schluessel)) = zugaenge
        .into_iter()
        .find(|(_, k)| crate::website::verify(k, time, signature, body, now.timestamp()))
    else {
        tracing::warn!("Website signup with an invalid signature rejected");
        return Err(api(StatusCode::UNAUTHORIZED, json!({"fehler": "signatur"})));
    };
    let z = crate::website::Access {
        key: schluessel,
        // Without an own secret no check passes.
        turnstile_secret: lesen(&kunde.turnstile_secret).unwrap_or_default(),
        turnstile_url: a.o.turnstile_url.clone(),
    };
    Ok((kunde, z, now))
}

/// Reader's IP, throttle and honeypot. `Err` is the finished response.
fn website_leser(a: &App, b: &WebsiteBody, now: DateTime<Utc>) -> Result<String, Response> {
    let Ok(leser) = b.reader_ip.trim().parse::<std::net::IpAddr>() else {
        return Err(api(StatusCode::BAD_REQUEST, json!({"fehler": "leser_ip"})));
    };
    let ip = leser.to_string();
    if !a.allow(&limit_key(&ip), now) {
        return Err(api(
            StatusCode::TOO_MANY_REQUESTS,
            json!({"fehler": "zuviele"}),
        ));
    }
    if !b.website.is_empty() {
        return Err(thanks());
    }
    Ok(ip)
}

const ANMELDUNG_GESTOERT: &str =
    "Die Anmeldung ist gerade nicht möglich. Bitte versuchen Sie es später noch einmal.";
/// Also for a wrong version or wording: an error of the website that the reader cannot fix; `feld` names it.
const VORMERKEN_GESTOERT: &str =
    "Das Vormerken ist gerade nicht möglich. Bitte versuchen Sie es später noch einmal.";

/// The answer of the built-in check for a form or the website. `Ok(true)`: passed, `Ok(false)`: not switched on.
#[allow(clippy::too_many_arguments)]
async fn torwache_check(
    a: &App,
    customer: u64,
    answer: &str,
    ip: &str,
    from: Submission<'_>,
    disturbed: &str,
    now: DateTime<Utc>,
) -> Result<bool, Response> {
    let module = a.protection().await?;
    match module
        .check(customer, Way::Forms, answer, ip, from, now)
        .await
    {
        Verdict::Passed => Ok(true),
        Verdict::NotProtected => Ok(false),
        Verdict::Rejected => Err(form_field_error("turnstile", PROTECTION_FAILED)),
        Verdict::Unavailable => Err(form_error(StatusCode::SERVICE_UNAVAILABLE, disturbed)),
    }
}

/// A signup the website's server sends (PHP library). One that names a form follows that form's protection; one
/// without follows the newsletter's switch, and Turnstile with the newsletter's own key otherwise.
#[allow(clippy::too_many_arguments)]
async fn website_check(
    a: &App,
    customer: &Customer,
    form: &str,
    z: crate::website::Access,
    answer: &str,
    ip: &str,
    disturbed: &str,
    now: DateTime<Utc>,
) -> Result<(), Response> {
    let form = form.trim();
    if form.is_empty() {
        let switches = crate::signup_guard::switches(&a.o.store.fuer(customer.id), customer.id)
            .await
            .map_err(|e| failure("Read signup protection", e))?;
        if switches.enabled
            && switches.forms
            && torwache_check(
                a,
                customer.id,
                answer,
                ip,
                Submission::default(),
                disturbed,
                now,
            )
            .await?
        {
            return Ok(());
        }
        if z.turnstile_secret.is_empty() {
            count_unprotected(a, customer.id, now).await;
        }
        return turnstile_tor(
            a,
            customer.id,
            &z,
            answer,
            ip,
            Submission::default(),
            disturbed,
            now,
        )
        .await;
    }
    let way = match a.o.store.fuer(customer.id).way_find(form).await {
        Ok(way) if way.public_id == form => way,
        Ok(_) | Err(StoreError::NotFound) => {
            return Err(api(StatusCode::NOT_FOUND, json!({"fehler": "formular"})));
        }
        Err(error) => return Err(failure("Read form", error)),
    };
    match way.bot_protection {
        BotProtection::None => {
            count_unprotected(a, customer.id, now).await;
            Ok(())
        }
        BotProtection::Torwache => {
            let from = Submission {
                origin: None,
                form: Some(&way.public_id),
            };
            if torwache_check(a, customer.id, answer, ip, from, disturbed, now).await? {
                Ok(())
            } else {
                Err(form_error(StatusCode::SERVICE_UNAVAILABLE, disturbed))
            }
        }
        BotProtection::Turnstile => {
            let mut z = z;
            z.turnstile_secret = way
                .turnstile_secret_enc
                .as_deref()
                .and_then(|value| a.o.schluessel.decrypt(value).ok())
                .unwrap_or_default();
            let from = Submission {
                origin: None,
                form: Some(&way.public_id),
            };
            turnstile_tor(a, customer.id, &z, answer, ip, from, disturbed, now).await
        }
    }
}

async fn count_unprotected(a: &App, customer: u64, now: DateTime<Utc>) {
    // Numbers only: a signup never fails because counting does.
    if let Ok(module) = a.protection().await {
        module.count_unprotected(customer, now).await;
    }
}

async fn count_turnstile(
    a: &App,
    customer: u64,
    answer: &crate::website::Turnstile,
    from: Submission<'_>,
    now: DateTime<Utc>,
) {
    let passed = match answer {
        crate::website::Turnstile::Passed => true,
        crate::website::Turnstile::Failed => false,
        crate::website::Turnstile::Unavailable => return,
    };
    // Numbers only: a signup never fails because counting does.
    if let Ok(module) = a.protection().await {
        module.count_turnstile(customer, passed, from, now).await;
    }
}

#[allow(clippy::too_many_arguments)]
async fn turnstile_tor(
    a: &App,
    customer: u64,
    z: &crate::website::Access,
    antwort: &str,
    ip: &str,
    from: Submission<'_>,
    gestoert: &str,
    now: DateTime<Utc>,
) -> Result<(), Response> {
    let answer = crate::website::turnstile(z, antwort.trim(), ip).await;
    // Without a key there is nothing Turnstile was asked.
    if !z.turnstile_secret.is_empty() {
        count_turnstile(a, customer, &answer, from, now).await;
    }
    match answer {
        crate::website::Turnstile::Passed => Ok(()),
        crate::website::Turnstile::Failed => Err(api(
            StatusCode::UNPROCESSABLE_ENTITY,
            json!({"fehler": "Die Sicherheitsprüfung hat nicht geklappt. Bitte versuchen Sie es noch einmal.", "feld": "turnstile"}),
        )),
        crate::website::Turnstile::Unavailable => Err(api(
            StatusCode::SERVICE_UNAVAILABLE,
            json!({"fehler": gestoert}),
        )),
    }
}

/// Signup passed on by the website's server (see [`crate::website`]). Throttled and stored with the reader's IP, not
/// with that of the website server.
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
    if kunde.archived_at.is_some() {
        return paused();
    }
    let Ok(b) = serde_json::from_slice::<WebsiteBody>(&body) else {
        return api(StatusCode::BAD_REQUEST, json!({"fehler": "inhalt"}));
    };
    // A preregistration (with `tag`) is never played in as a newsletter signup.
    if b.tag.is_some() {
        return api(StatusCode::BAD_REQUEST, json!({"fehler": "tag"}));
    }
    let ip = match website_leser(&a, &b, now) {
        Ok(v) => v,
        Err(r) => return r,
    };
    let (email, source) = match check_signup(&b.signup()) {
        Ok(v) => v,
        Err(r) => return r,
    };
    // Never cut: the record must say what the person saw.
    if b.consent_text.trim().chars().count() > 1000 {
        return api(
            StatusCode::UNPROCESSABLE_ENTITY,
            json!({"fehler": ANMELDUNG_GESTOERT, "feld": "einwilligung_text"}),
        );
    }
    let wording = consent_sentence(&b.consent_text);
    let liste = match a.o.store.fuer(kunde.id).newsletter_liste().await {
        Ok(l) => l,
        Err(e) => return failure("Read newsletter", e),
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
    if let Err(r) = website_check(
        &a,
        &kunde,
        &b.form,
        z,
        &b.turnstile,
        &ip,
        ANMELDUNG_GESTOERT,
        now,
    )
    .await
    {
        return r;
    }
    if let Some(r) = domain_refusal(&a, &email, &b.email).await {
        return r;
    }
    let immediate = match signup_immediate(&a, kunde.id).await {
        Ok(mode) => mode,
        Err(response) => return response,
    };
    let input = SignupInput {
        email,
        source,
        consent_version: String::new(),
        ip,
        now,
    };
    store_signup(
        &a,
        &kunde,
        vec![newsletter],
        input,
        immediate,
        wording.as_deref(),
    )
    .await
}

/// Entry for a tag passed on by the website's server (concept Interessentenliste §3). After confirmation it sets the
/// tag and signs the person up to the newsletter (unless they have unsubscribed).
async fn website_preregister(
    State(a): St,
    uri: axum::http::Uri,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let (kunde, z, now) = match website_tor(&a, uri, &headers, &body).await {
        Ok(v) => v,
        Err(r) => return r,
    };
    if kunde.archived_at.is_some() {
        return paused();
    }
    let Ok(b) = serde_json::from_slice::<WebsiteBody>(&body) else {
        return api(StatusCode::BAD_REQUEST, json!({"fehler": "inhalt"}));
    };
    let ip = match website_leser(&a, &b, now) {
        Ok(v) => v,
        Err(r) => return r,
    };
    // Own sentence: the message of the newsletter signup does not fit here.
    if !b.consent {
        return api(
            StatusCode::UNPROCESSABLE_ENTITY,
            json!({"fehler": "Bitte bestätigen Sie die Einwilligung mit dem Häkchen.", "feld": "einwilligung"}),
        );
    }
    let (email, quelle) = match check_signup(&b.signup()) {
        Ok(v) => v,
        Err(r) => return r,
    };
    let abgelehnt = |feld: &str, text: &str| {
        api(
            StatusCode::UNPROCESSABLE_ENTITY,
            json!({"fehler": text, "feld": feld}),
        )
    };
    let version = b.consent_version.trim();
    if version.is_empty() || version.chars().count() > 64 {
        return abgelehnt("einwilligung_version", VORMERKEN_GESTOERT);
    }
    let wortlaut = b.consent_text.trim();
    if wortlaut.chars().count() > 1000 {
        return abgelehnt("einwilligung_text", VORMERKEN_GESTOERT);
    }
    if let Err(r) = website_check(
        &a,
        &kunde,
        &b.form,
        z,
        &b.turnstile,
        &ip,
        VORMERKEN_GESTOERT,
        now,
    )
    .await
    {
        return r;
    }
    if let Some(r) = domain_refusal(&a, &email, &b.email).await {
        return r;
    }
    let st = a.o.store.fuer(kunde.id);
    let wunsch = b.tag.as_deref().unwrap_or_default();
    // Only the identifier: a renamed name never accidentally hits another tag.
    let tag = match st.tag_finden(wunsch).await {
        Ok(t) if t.kennung == wunsch => t,
        Ok(_) | Err(StoreError::NotFound) => {
            return api(StatusCode::NOT_FOUND, json!({"fehler": "tag"}));
        }
        Err(e) => return failure("Read tag", e),
    };
    let v = crate::tags::Vormerkung {
        email,
        version: version.into(),
        text: (!wortlaut.is_empty()).then(|| wortlaut.into()),
        quelle,
        ip,
        now,
    };
    if !a.allow_mails(Some(kunde.id), &limit_key(&v.ip), 1, now) {
        return mails_exhausted();
    }
    let address = v.email.clone();
    let label = v.quelle.clone();
    match store_interest(&a, &kunde, &tag, v, None).await {
        Ok(immediate) => {
            let entry = crate::entries::Entry {
                way: crate::entries::EntryWay::Signup,
                label: &label,
                form_id: None,
                tag_name: Some(&tag.name),
                email: &address,
                at: now,
            };
            st.record_entry(&entry).await;
            danke(immediate, None)
        }
        Err(error) => failure("Save tag pre-selection", error),
    }
}

/// "Sie sind bereits angemeldet" to a confirmed subscriber; `tag`: the display name of a newly added tag. The
/// caller has checked the daily limit.
async fn send_info_mail(
    a: &App,
    kunde: &Customer,
    n: &Newsletter,
    tag: Option<&str>,
    contact: &crate::store::Contact,
) {
    let Some(ms) = a
        .standard_mailserver("Info mail to a subscriber", kunde.id)
        .await
    else {
        return;
    };
    let ms = n.absender(&ms);
    let mail = crate::signup_mails::already_subscribed(
        &a.o.store.fuer(kunde.id),
        kunde,
        n,
        &ms.absender_name,
        tag,
        contact,
        &kunde.base_url(&a.o.public_url),
    )
    .await;
    a.outbox.send("Info mail to a subscriber", ms, mail);
}

/// Stores an entry for a tag and sends the confirmation mail; shared by the PHP library and the opt-in ways.
async fn store_interest(
    a: &App,
    kunde: &Customer,
    tag: &crate::tags::Tag,
    v: crate::tags::Vormerkung,
    form_base: Option<&str>,
) -> Result<bool, StoreError> {
    let st = a.o.store.fuer(kunde.id);
    match st.public_entry(tag, &v).await? {
        // Not a confirmed subscriber yet: the person signs up for the newsletter, which is the one confirmation
        // mail for this address (none while one is out). The tag follows with the same click.
        crate::tags::Entry::Newsletter => {
            let choice = st
                .newsletter_liste()
                .await?
                .into_iter()
                .filter(|n| n.standard == 1)
                .map(|n| (n, v.version.clone()))
                .collect::<Vec<_>>();
            let input = SignupInput {
                email: v.email.clone(),
                source: v.quelle.clone(),
                consent_version: v.version.clone(),
                ip: v.ip.clone(),
                now: v.now,
            };
            signup_and_mail(a, kunde, choice, input, false, form_base, v.text.as_deref()).await?;
        }
        // A confirmed subscriber: the answer of the form stays the same, only this mail tells.
        crate::tags::Entry::Known {
            contact,
            new_tag,
            mail: true,
        } => {
            let first = st
                .newsletter_liste()
                .await
                .ok()
                .and_then(|l| l.into_iter().next());
            if let Some(n) = first {
                send_info_mail(a, kunde, &n, new_tag.then_some(tag.name.as_str()), &contact).await;
            }
        }
        crate::tags::Entry::Known { .. } | crate::tags::Entry::Nothing => {}
    }
    Ok(!tag.confirmation_mail)
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct WayBody {
    email: String,
    consent: bool,
    consent_text: String,
    /// Honeypot: people never fill it.
    website: String,
    /// Answer of the check: `turnstile` from forms with Turnstile, `check` from forms with the signup protection.
    #[serde(alias = "check")]
    turnstile: String,
}

#[derive(Deserialize)]
struct WebsiteFormBody {
    form_id: String,
    #[serde(alias = "leser_ip")]
    reader_ip: std::net::IpAddr,
    #[serde(flatten)]
    entry: WayBody,
}

/// Entry from an opt-in way's embed code (card B21060E7). Same checks and double opt-in as the PHP library, but
/// the reader's IP comes from the connection and Turnstile is optional per way.
async fn way_signup(
    State(a): St,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    Path(public_id): Path<String>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    if native_post(&headers) {
        return form_without_script(&a, peer, &headers, &public_id).await;
    }
    let mut r = way_signup_inner(&a, peer, &public_id, &headers, &body).await;
    r.headers_mut()
        .insert("access-control-allow-origin", HeaderValue::from_static("*"));
    r
}

/// Whether the browser itself sent the form: the script did not load, and what comes back is shown as a page. The
/// script always sends `text/plain`.
fn native_post(headers: &HeaderMap) -> bool {
    headers
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.split(';').next())
        .is_some_and(|m| {
            ["application/x-www-form-urlencoded", "multipart/form-data"]
                .iter()
                .any(|form| m.trim().eq_ignore_ascii_case(form))
        })
}

/// Nothing is stored here: without the script there is no bot check, and the sentence next to the box is unknown.
async fn form_without_script(
    a: &App,
    peer: SocketAddr,
    headers: &HeaderMap,
    public_id: &str,
) -> Response {
    let ip = client_ip(headers, peer, &a.o.installation.proxys());
    if !a.allow(&limit_key(&ip), (a.o.clock)()) {
        let customer = match a.o.store.way_public(public_id).await {
            Ok((id, _)) => id,
            Err(_) => crate::mailserver::MANDANT,
        };
        return answer_page(
            a,
            StatusCode::TOO_MANY_REQUESTS,
            customer,
            None,
            crate::signup_mails::Kind::PageFormLimit,
            "Das waren zu viele Versuche",
            "Ihre Anmeldung ist nicht angekommen, es wurde nichts gespeichert. Bitte warten Sie kurz.",
        )
        .await;
    }
    let customer_id = match a.o.store.way_public(public_id).await {
        Ok((id, _)) => id,
        Err(StoreError::NotFound) => {
            return installation_answer(
                a,
                StatusCode::NOT_FOUND,
                crate::signup_mails::Kind::PageFormGone,
                "Dieses Formular gibt es nicht mehr",
                "Ihre Anmeldung ist nicht angekommen, es wurde nichts gespeichert.",
            )
            .await;
        }
        Err(e) => {
            tracing::error!("Read opt-in form: {e}");
            return installation_answer(
                a,
                StatusCode::SERVICE_UNAVAILABLE,
                crate::signup_mails::Kind::PageFormFailed,
                "Das hat gerade nicht geklappt",
                "Ihre Anmeldung ist nicht angekommen, es wurde nichts gespeichert. Bitte versuchen Sie es später \
                 noch einmal.",
            )
            .await;
        }
    };
    let signup = match a.o.store.fuer(customer_id).customer().await {
        Ok(c) => (c.signup_page && c.archived_at.is_none()).then(|| c.signup_url(&a.o.public_url)),
        Err(e) => {
            tracing::error!("Read form customer: {e}");
            None
        }
    };
    let more = signup.map_or_else(String::new, |url| {
        format!(
            "<p>Oder melden Sie sich hier zum Newsletter an: <a href=\"{}\">Zur Anmeldeseite</a></p>",
            crate::util::html_escape(&url)
        )
    });
    if let Some(r) = own_answer(
        a,
        StatusCode::BAD_REQUEST,
        customer_id,
        None,
        crate::signup_mails::Kind::PageFormPartial,
        "",
    )
    .await
    {
        return r;
    }
    plain_page(
        StatusCode::BAD_REQUEST,
        "Ihre Anmeldung ist noch nicht angekommen",
        "Ein Teil des Formulars konnte nicht geladen werden, deshalb wurde nichts gespeichert. Bitte gehen Sie zurück, \
         laden Sie die Seite neu und versuchen Sie es noch einmal.",
        &more,
    )
}

async fn way_signup_inner(
    a: &App,
    peer: SocketAddr,
    public_id: &str,
    headers: &HeaderMap,
    body: &Bytes,
) -> Response {
    let now = (a.o.clock)();
    let ip = client_ip(headers, peer, &a.o.installation.proxys());
    if !a.allow(&limit_key(&ip), now) {
        return api(
            StatusCode::TOO_MANY_REQUESTS,
            json!({"fehler": "Zu viele Versuche. Bitte warten Sie kurz."}),
        );
    }
    let (customer_id, way) = match a.o.store.way_public(public_id).await {
        Ok((customer_id, way)) if way.integration == crate::ways::Integration::Domain => {
            (customer_id, way)
        }
        Ok(_) | Err(StoreError::NotFound) => return form_not_found(),
        Err(error) => return failure("Read opt-in form", error),
    };
    let Ok(entry) = serde_json::from_slice::<WayBody>(body) else {
        return form_error(StatusCode::BAD_REQUEST, VORMERKEN_GESTOERT);
    };
    let customers = match customer::list_all(&a.o.store).await {
        Ok(customers) => customers,
        Err(error) => return failure("Read form customer", error),
    };
    let Some(customer) = customers
        .into_iter()
        .find(|customer| customer.id == customer_id)
    else {
        return form_not_found();
    };
    if customer.archived_at.is_some() {
        return form_error(StatusCode::SERVICE_UNAVAILABLE, PAUSED);
    }
    submit_way(a, &customer, way, entry, ip, origin_of(headers), now).await
}

/// The form ID is part of the signed body, and a website key can only submit for its own customer.
async fn website_form_signup(
    State(a): St,
    uri: axum::http::Uri,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let (customer, _, now) = match website_tor(&a, uri, &headers, &body).await {
        Ok(context) => context,
        Err(response) => return response,
    };
    if customer.archived_at.is_some() {
        return form_error(StatusCode::SERVICE_UNAVAILABLE, PAUSED);
    }
    let Ok(request) = serde_json::from_slice::<WebsiteFormBody>(&body) else {
        return form_error(StatusCode::BAD_REQUEST, VORMERKEN_GESTOERT);
    };
    let ip = request.reader_ip.to_string();
    if !a.allow(&limit_key(&ip), now) {
        return form_error(
            StatusCode::TOO_MANY_REQUESTS,
            "Zu viele Versuche. Bitte warten Sie kurz.",
        );
    }
    let (owner, way) = match a.o.store.way_public(&request.form_id).await {
        Ok((owner, way)) if way.integration == crate::ways::Integration::Php => (owner, way),
        Ok(_) | Err(StoreError::NotFound) => return form_not_found(),
        Err(error) => return failure("Read opt-in form", error),
    };
    // A form assigned to another customer still takes submissions of its former website for a while.
    let customer = if owner == customer.id {
        customer
    } else {
        match a
            .o
            .store
            .was_form_customer(&request.form_id, customer.id, now)
            .await
        {
            Ok(true) => match a.o.store.fuer(owner).customer().await {
                Ok(current) => current,
                Err(error) => return failure("Read opt-in form", error),
            },
            Ok(false) => return form_not_found(),
            Err(error) => return failure("Read opt-in form", error),
        }
    };
    submit_way(&a, &customer, way, request.entry, ip, None, now).await
}

fn form_not_found() -> Response {
    form_error(
        StatusCode::NOT_FOUND,
        "Dieses Formular ist nicht verfügbar.",
    )
}

fn form_error(status: StatusCode, message: &str) -> Response {
    // Older snippets read the German error key.
    api(status, json!({"message": message, "fehler": message}))
}

fn form_mails_exhausted() -> Response {
    form_error(
        StatusCode::TOO_MANY_REQUESTS,
        "Zurzeit gehen zu viele Anmeldungen ein. Bitte versuchen Sie es in einer Stunde noch einmal.",
    )
}

fn form_field_error(field: &str, message: &str) -> Response {
    api(
        StatusCode::UNPROCESSABLE_ENTITY,
        json!({"message": message, "field": field, "fehler": message, "feld": field}),
    )
}

fn form_thanks(immediate: bool) -> Response {
    // The German keys keep the already installed snippets working.
    let mut result = json!({"ok": true, "immediate": immediate, "ergebnis": "danke"});
    if immediate {
        result["sofort"] = json!(true);
    }
    api(StatusCode::OK, result)
}

/// The sentence next to the tick box as a form sent it, cut to the length that is kept.
fn consent_sentence(sent: &str) -> Option<String> {
    let wording: String = sent.trim().chars().take(1000).collect();
    (!wording.is_empty()).then_some(wording)
}

async fn submit_way(
    a: &App,
    customer: &Customer,
    way: crate::ways::Way,
    entry: WayBody,
    ip: String,
    origin: Option<&str>,
    now: DateTime<Utc>,
) -> Response {
    if !entry.website.is_empty() {
        return form_thanks(!way.confirmation_mail);
    }
    let Some(email) = normalize_email(entry.email.trim()) else {
        return form_field_error("email", INVALID_EMAIL);
    };
    if !way.published && way.test_email.as_deref() != Some(&crate::store::norm_key(&email)) {
        return form_error(
            StatusCode::UNPROCESSABLE_ENTITY,
            "Dieses Formular ist noch im Test. Eine Anmeldung für alle ist noch nicht möglich.",
        );
    }
    if !entry.consent {
        return form_field_error(
            "consent",
            "Bitte bestätigen Sie die Einwilligung mit dem Häkchen.",
        );
    }
    // Exactly the protection the form has; the answer of the other one does not count.
    let protection = way.bot_protection;
    if !way.confirmation_mail
        && (protection == BotProtection::None
            || (protection == BotProtection::Turnstile
                && way.integration == crate::ways::Integration::Domain))
    {
        return form_error(StatusCode::SERVICE_UNAVAILABLE, VORMERKEN_GESTOERT);
    }
    let public_id = way.public_id.clone();
    let from = Submission {
        origin,
        form: Some(&public_id),
    };
    match protection {
        BotProtection::None => count_unprotected(a, customer.id, now).await,
        BotProtection::Torwache => {
            match torwache_check(
                a,
                customer.id,
                &entry.turnstile,
                &ip,
                from,
                VORMERKEN_GESTOERT,
                now,
            )
            .await
            {
                Ok(true) => {}
                // Chosen but not running: never let it through unchecked.
                Ok(false) => {
                    return form_error(StatusCode::SERVICE_UNAVAILABLE, VORMERKEN_GESTOERT);
                }
                Err(r) => return r,
            }
        }
        BotProtection::Turnstile => {
            let access = crate::website::Access {
                key: String::new(),
                // The secret key belongs to the form, next to its site key.
                turnstile_secret: way
                    .turnstile_secret_enc
                    .as_deref()
                    .and_then(|value| a.o.schluessel.decrypt(value).ok())
                    .unwrap_or_default(),
                turnstile_url: a.o.turnstile_url.clone(),
            };
            let answer = crate::website::turnstile(&access, entry.turnstile.trim(), &ip).await;
            count_turnstile(a, customer.id, &answer, from, now).await;
            match answer {
                crate::website::Turnstile::Passed => {}
                crate::website::Turnstile::Failed => {
                    return form_field_error(
                        "turnstile",
                        "Die Sicherheitsprüfung hat nicht geklappt. Bitte versuchen Sie es noch einmal.",
                    );
                }
                crate::website::Turnstile::Unavailable => {
                    return form_error(StatusCode::SERVICE_UNAVAILABLE, VORMERKEN_GESTOERT);
                }
            }
        }
    }
    if let Some(message) =
        a.o.installation
            .address_check
            .refusal(&email, &entry.email)
            .await
    {
        return form_field_error("email", &message);
    }
    let store = a.o.store.fuer(customer.id);
    let Some(tag_id) = way.tag_id else {
        let newsletters = match store.newsletter_liste().await {
            Ok(list) => list,
            Err(error) => return failure("Read newsletters", error),
        };
        let wahl = newsletters
            .into_iter()
            .filter(|n| n.standard == 1)
            .map(|n| (n, format!("weg-{}", way.public_id)))
            .collect::<Vec<_>>();
        if !a.allow_mails(Some(customer.id), &limit_key(&ip), wahl.len(), now) {
            return form_mails_exhausted();
        }
        let input = SignupInput {
            email,
            source: clean_source(&way.name),
            consent_version: String::new(),
            ip,
            now,
        };
        let immediate = !way.confirmation_mail;
        let base = way.confirm_base();
        let address = input.email.clone();
        let wording = consent_sentence(&entry.consent_text);
        return match signup_and_mail(
            a,
            customer,
            wahl,
            input,
            immediate,
            base.as_deref(),
            wording.as_deref(),
        )
        .await
        {
            Ok(()) => {
                store
                    .record_entry(&form_entry(&way, &address, None, now))
                    .await;
                form_thanks(immediate)
            }
            Err(error) => failure("Save opt-in form entry", error),
        };
    };
    let mut tag = match store.tag(tag_id).await {
        Ok(tag) => tag,
        Err(error) => return failure("Read opt-in form tag", error),
    };
    tag.confirmation_mail = way.confirmation_mail;
    let address = email.clone();
    let record = crate::tags::Vormerkung {
        email,
        version: format!("weg-{}", way.public_id),
        text: consent_sentence(&entry.consent_text),
        quelle: clean_source(&way.name),
        ip,
        now,
    };
    if !a.allow_mails(Some(customer.id), &limit_key(&record.ip), 1, now) {
        return form_mails_exhausted();
    }
    match store_interest(a, customer, &tag, record, way.confirm_base().as_deref()).await {
        Ok(immediate) => {
            let entry = form_entry(&way, &address, Some(&tag.name), now);
            store.record_entry(&entry).await;
            form_thanks(immediate)
        }
        Err(error) => failure("Save opt-in form entry", error),
    }
}

/// The history entry for a person who came in through a form.
fn form_entry<'a>(
    way: &'a crate::ways::Way,
    email: &'a str,
    tag_name: Option<&'a str>,
    now: DateTime<Utc>,
) -> crate::entries::Entry<'a> {
    crate::entries::Entry {
        way: crate::entries::EntryWay::Form,
        label: &way.name,
        form_id: Some(way.id),
        tag_name,
        email,
        at: now,
    }
}

async fn vormerkung_pruefen(State(a): St, Query(q): Query<TokenParam>) -> Response {
    if let Some(r) = paused_token(&a, &q.token).await {
        return r;
    }
    match a.o.store.vormerkung_pruefen(&q.token, (a.o.clock)()).await {
        Ok(tag) => {
            let mut v = json!({"ok": true, "tag": tag});
            if a.o
                .store
                .preregistration_confirmed(&q.token)
                .await
                .unwrap_or(false)
            {
                v["already"] = json!(true);
            } else if let Some(check) = confirm_check(&a, &q.token, "").await {
                v["check"] = check;
            }
            api(StatusCode::OK, v)
        }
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
    let b = token_body(&body);
    let token = b.token;
    if let Some(r) = paused_token(&a, &token).await {
        return r;
    }
    if a.o
        .store
        .preregistration_confirmed(&token)
        .await
        .unwrap_or(false)
    {
        return already_signed_up();
    }
    let by = match confirmed_by(&a, &token, &b.protection, &ip, origin_of(&headers)).await {
        Ok(by) => by,
        Err(r) => return r,
    };
    match a
        .o
        .store
        .vormerkung_bestaetigen(&token, (a.o.clock)(), &ip, by)
        .await
    {
        Ok(()) => api(StatusCode::OK, json!({"ergebnis": "bestaetigt"})),
        Err(e) => invalid_link("vormerkung", e),
    }
}

async fn austragen_pruefen(State(a): St, Query(q): Query<TokenParam>) -> Response {
    match a.o.store.austragen_pruefen(&q.token).await {
        Ok(tag) => match a.o.store.tag_link_subscribed(&q.token).await {
            Ok(subscribed) => api(
                StatusCode::OK,
                json!({"ok": true, "tag": tag, "subscribed": subscribed}),
            ),
            Err(e) => failure("Read subscription", e),
        },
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

/// New unsubscribe link by mail. Answers the same for every valid address, so that nobody learns whether an address is
/// known; a mail only goes to subscribed addresses.
async fn unsubscribe_link(
    State(a): St,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    host: Option<Extension<CustomerHost>>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    // Own counter with the same limit as for signup.
    let now = (a.o.clock)();
    let source = limit_key(&client_ip(&headers, peer, &a.o.installation.proxys()));
    let key = format!("abmeldelink {source}");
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
    let kunde = match a.customer_of(&host, &b.kunde).await {
        Ok(m) => m,
        Err(r) => return r,
    };
    if !a.allow_mails(Some(kunde.id), &source, 1, now) {
        return mails_exhausted();
    }
    match a
        .o
        .store
        .fuer(kunde.id)
        .unsubscribe_link_contact(&email, now)
        .await
    {
        Ok(c) => {
            if let Some(ms) = a.standard_mailserver("Unsubscribe link", kunde.id).await {
                let st = a.o.store.fuer(kunde.id);
                let liste = match st.newsletter_liste().await {
                    Ok(l) => l,
                    Err(e) => return failure("Unsubscribe link", e),
                };
                let abos = if liste.len() > 1 {
                    match st.abmelde_links(c.id).await {
                        Ok(a) => a,
                        Err(e) => return failure("Unsubscribe link", e),
                    }
                } else {
                    vec![]
                };
                // Card 336C5489: the text of the customer's first newsletter ("Mails an Leser").
                let Some(n) = liste.first() else {
                    return sent();
                };
                let ms = n.absender(&ms);
                let mail = crate::signup_mails::unsubscribe_link_mail(
                    &st,
                    &kunde,
                    n,
                    &ms.absender_name,
                    &c,
                    &kunde.base_url(&a.o.public_url),
                    &abos,
                )
                .await;
                // In the background: neither duration nor errors of sending change the response.
                a.outbox.send("Unsubscribe link", ms, mail);
            }
        }
        Err(StoreError::Db(e)) => return failure("Unsubscribe link", e),
        Err(_) => {}
    }
    sent()
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct TokenParam {
    token: String,
    /// Only when unsubscribing: also from all other newsletters.
    alle: bool,
    /// Customer of the page (`/c/<id>/…`), for the page "Link abgelaufen" of an unknown link.
    kunde: String,
    /// Only when confirming: the answer of the bot protection; empty means the button.
    protection: String,
}

fn token_body(body: &Bytes) -> TokenParam {
    serde_json::from_slice::<TokenParam>(body).unwrap_or_default()
}

/// The newsletter of a link, if the pages should name it (customer with several).
async fn benannt(a: &App, id: Option<u64>) -> Result<Option<Newsletter>, StoreError> {
    match id {
        Some(id) => Ok(Some(a.o.store.newsletter(id).await?).filter(|n| n.liste().is_some())),
        None => Ok(None),
    }
}

const PAUSED: &str =
    "Eine Anmeldung ist zurzeit nicht möglich. Bitte versuchen Sie es später noch einmal.";

fn paused() -> Response {
    api(StatusCode::SERVICE_UNAVAILABLE, json!({"fehler": PAUSED}))
}

/// The answer for a confirmation link of a deactivated customer: nothing is confirmed.
async fn paused_token(a: &App, token: &str) -> Option<Response> {
    let archived = async {
        match crate::link_address::token_customer(&a.o.store, token).await? {
            Some(customer) => crate::customer_lifecycle::is_archived(&a.o.store, customer).await,
            None => Ok(false),
        }
    };
    match archived.await {
        Ok(true) => Some(paused()),
        Ok(false) => None,
        Err(e) => Some(failure("Read customer of link", e)),
    }
}

/// An invalid confirmation link, with the page "Link abgelaufen" of the customer of the page.
async fn invalid_confirm_link(
    a: &App,
    host: &Option<Extension<CustomerHost>>,
    kunde: &str,
    e: StoreError,
) -> Response {
    let r = invalid_link("bestaetigen", e);
    if !matches!(r.status(), StatusCode::NOT_FOUND | StatusCode::GONE) {
        return r;
    }
    let Ok(kunde) = a.customer_of(host, kunde).await else {
        return r;
    };
    let page = reader_page(a, &kunde, None, crate::signup_mails::Kind::PageLinkExpired).await;
    api(
        r.status(),
        json!({"fehler": "link-ungueltig", "art": "bestaetigen", "page": page}),
    )
}

async fn check_confirm(
    State(a): St,
    host: Option<Extension<CustomerHost>>,
    Query(q): Query<TokenParam>,
) -> Response {
    if let Some(r) = paused_token(&a, &q.token).await {
        return r;
    }
    let nl = match a.o.store.bestaetigung(&q.token, (a.o.clock)()).await {
        Ok(id) => benannt(&a, id).await,
        Err(StoreError::NotFound) if already(&a, &q.token).await => {
            return api(StatusCode::OK, json!({"ok": true, "already": true}));
        }
        Err(e) => return invalid_confirm_link(&a, &host, &q.kunde, e).await,
    };
    match nl {
        Ok(n) => {
            let mut v = json!({"ok": true, "newsletter": n.map(|n| n.name)});
            if let Some(check) = confirm_check(&a, &q.token, "").await {
                v["check"] = check;
            }
            api(StatusCode::OK, v)
        }
        Err(e) => failure("Read newsletter", e),
    }
}

/// Whether the link was already used for a subscription that still counts; a failing read counts as no.
async fn already(a: &App, token: &str) -> bool {
    a.o.store
        .already_confirmed(token)
        .await
        .unwrap_or_else(|e| {
            tracing::error!("Read used confirmation link: {e}");
            false
        })
}

/// What the confirmation page needs to run the bot protection; `base` is the address of this program for a page on
/// the customer's website. Without it (unknown link, protection not readable) the page keeps its button.
async fn confirm_check(a: &App, token: &str, base: &str) -> Option<Value> {
    let customer = match crate::link_address::token_customer(&a.o.store, token).await {
        Ok(customer) => customer?,
        Err(e) => {
            tracing::error!("Read customer of confirmation link: {e}");
            return None;
        }
    };
    let module = a.protection().await.ok()?;
    match module.confirm_sitekey(customer).await {
        Ok(sitekey) => Some(json!({
            "sitekey": sitekey?,
            "action": crate::signup_guard::ACTION,
            "script": format!("{base}{}", crate::signup_guard::SCRIPT_PATH),
            "api": format!("{base}{}", crate::signup_guard::API_PATH),
        })),
        Err(e) => {
            tracing::error!("Signup protection: {e}");
            None
        }
    }
}

/// How a confirmation arrives: with an answer of the bot protection it must pass, without one it is the button.
async fn confirmed_by(
    a: &App,
    token: &str,
    answer: &str,
    ip: &str,
    origin: Option<&str>,
) -> Result<ConfirmedBy, Response> {
    if answer.is_empty() {
        return Ok(ConfirmedBy::Button);
    }
    let customer = crate::link_address::token_customer(&a.o.store, token)
        .await
        .map_err(|e| failure("Read customer of confirmation link", e))?;
    // An unknown link is answered as such by the confirmation itself.
    let Some(customer) = customer else {
        return Ok(ConfirmedBy::Button);
    };
    let now = (a.o.clock)();
    protection_check(a, customer, Way::Confirm, answer, ip, origin, now, true).await?;
    Ok(ConfirmedBy::Check)
}

async fn confirm(
    State(a): St,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    host: Option<Extension<CustomerHost>>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let ip = client_ip(&headers, peer, &a.o.installation.proxys());
    let b = token_body(&body);
    if let Some(r) = paused_token(&a, &b.token).await {
        return r;
    }
    let origin = origin_of(&headers);
    let by = match confirmed_by(&a, &b.token, &b.protection, &ip, origin).await {
        Ok(by) => by,
        // A second tab or a reload: the link is already used, whatever the check says.
        Err(_) if already(&a, &b.token).await => return already_signed_up(),
        Err(r) => return r,
    };
    let (c, id) = match a
        .o
        .store
        .confirm_abo(&b.token, (a.o.clock)(), &ip, by)
        .await
    {
        Ok(c) => c,
        Err(StoreError::NotFound) if already(&a, &b.token).await => return already_signed_up(),
        Err(e) => return invalid_confirm_link(&a, &host, &b.kunde, e).await,
    };
    match welcome(&a, &c, id).await {
        Ok((list, topic)) => {
            let page = match confirmed_page(&a, &c, id).await {
                Ok(p) => p,
                Err(r) => return r,
            };
            api(
                StatusCode::OK,
                json!({"ergebnis": "bestaetigt", "newsletter": list, "thema": topic, "page": page}),
            )
        }
        Err(r) => r,
    }
}

fn already_signed_up() -> Response {
    api(StatusCode::OK, json!({"ergebnis": "schon-bestaetigt"}))
}

/// The page "Anmeldung bestätigt" of the confirmed newsletter (a changed address: the customer's first).
async fn confirmed_page(
    a: &App,
    c: &crate::store::Contact,
    id: Option<u64>,
) -> Result<Value, Response> {
    let kunde =
        a.o.store
            .fuer(c.mandant_id)
            .customer()
            .await
            .map_err(|e| failure("read newsletter", e))?;
    let n = match id {
        Some(id) => Some(
            a.o.store
                .newsletter(id)
                .await
                .map_err(|e| failure("Read newsletter", e))?,
        ),
        None => None,
    };
    Ok(reader_page(
        a,
        &kunde,
        n.as_ref(),
        crate::signup_mails::Kind::PageConfirmed,
    )
    .await)
}

/// Welcome mail after a confirmation (only a greeting: the subscription counts even if it fails).
/// Returns the newsletter name (only for customers with several) and its topic for the page.
async fn welcome(
    a: &App,
    c: &crate::store::Contact,
    id: Option<u64>,
) -> Result<(Option<String>, String), Response> {
    let kunde = match a.o.store.fuer(c.mandant_id).customer().await {
        Ok(m) => m,
        Err(e) => return Err(failure("read newsletter", e)),
    };
    // On an address change the link belongs to no newsletter.
    let nl = match id {
        Some(id) => match a.o.store.newsletter(id).await {
            Ok(n) => Some(n),
            Err(e) => return Err(failure("Read newsletter", e)),
        },
        None => None,
    };
    let thema = nl
        .as_ref()
        .map_or_else(|| kunde.texts(), |n| n.texte(&kunde))
        .topic;
    let liste = nl.as_ref().and_then(Newsletter::liste);
    // Without a newsletter (a changed address) the standard newsletter's welcome mail applies.
    let st = a.o.store.fuer(kunde.id);
    let wahl = match &nl {
        Some(n) => Some(n.clone()),
        None => st
            .newsletter_liste()
            .await
            .ok()
            .and_then(|l| l.into_iter().next()),
    };
    if let Some(n) = wahl
        && let Some(ms) = a.standard_mailserver("Welcome mail", kunde.id).await
    {
        let ms = n.absender(&ms);
        let Some(mail) = crate::signup_mails::newsletter_welcome(
            &st,
            &kunde,
            &n,
            &ms.absender_name,
            &thema,
            c,
            &kunde.base_url(&a.o.public_url),
        )
        .await
        else {
            return Ok((liste.map(str::to_string), thema));
        };
        match tokio::time::timeout(
            std::time::Duration::from_secs(30),
            a.o.mailer.send(&ms, mail),
        )
        .await
        {
            Ok(Ok(())) => {}
            // The signup counts anyway; the welcome mail is only a greeting.
            Ok(Err(e)) => tracing::error!("Send welcome mail: {e}"),
            Err(e) => tracing::error!("Send welcome mail: {e}"),
        }
    }
    Ok((liste.map(str::to_string), thema))
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct WebsiteLinkBody {
    action: String,
    token: String,
    reader_ip: String,
    /// false: only check (opening the page), true: carry out (the reader pressed the button or one-click POST).
    run: bool,
    /// The answer of the bot protection if the website's page confirms by itself.
    protection: String,
}

/// Way A: the page on the customer's website forwards a reader link (signed with the website key). The token must
/// belong to the customer of the key. Same store functions as the pages of this program.
#[derive(Deserialize, Default)]
#[serde(default)]
struct WebsitePhotoBody {
    token: String,
}

/// Photo of a newsletter for the page on the customer's website (way A): the page asks signed and serves the image
/// under its own address, so mails with photos do not show the address of the newsletter system.
async fn website_photo(
    State(a): St,
    uri: axum::http::Uri,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let (kunde, _, _) = match website_tor(&a, uri, &headers, &body).await {
        Ok(v) => v,
        Err(r) => return r,
    };
    let b = serde_json::from_slice::<WebsitePhotoBody>(&body).unwrap_or_default();
    if b.token.len() != 43 {
        return (StatusCode::NOT_FOUND, "Nicht gefunden").into_response();
    }
    let found = a.o.store.fuer(kunde.id).customer_medium(&b.token).await;
    serve_counted(&a, &b.token, found, true).await
}

async fn website_link(
    State(a): St,
    uri: axum::http::Uri,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let (kunde, _, now) = match website_tor(&a, uri, &headers, &body).await {
        Ok(v) => v,
        Err(r) => return r,
    };
    let b = serde_json::from_slice::<WebsiteLinkBody>(&body).unwrap_or_default();
    let invalid = |status: StatusCode| api(status, json!({"result": "invalid"}));
    let result = |r: Result<&str, StoreError>| match r {
        Ok(e) => api(StatusCode::OK, json!({"result": e})),
        Err(StoreError::NotFound) => invalid(StatusCode::NOT_FOUND),
        Err(StoreError::Expired) => api(StatusCode::GONE, json!({"result": "expired"})),
        Err(e) => failure("Website link", e),
    };
    if !matches!(
        b.action.as_str(),
        "confirm" | "unsubscribe" | "preregister-confirm" | "preregister-remove"
    ) {
        return api(
            StatusCode::UNPROCESSABLE_ENTITY,
            json!({"fehler": "action"}),
        );
    }
    // After an assignment the old customer's website may still carry the link: it acts for the current owner.
    let ours = match crate::link_address::token_customer(&a.o.store, &b.token).await {
        Ok(Some(m)) => match crate::link_address::same_link_group(&a.o.store, m, kunde.id).await {
            Ok(v) => v,
            Err(e) => return failure("Assign link", e),
        },
        Ok(None) => false,
        Err(e) => return failure("Assign link", e),
    };
    if !ours {
        return invalid(StatusCode::NOT_FOUND);
    }
    // A deactivated customer takes nothing in; leaving stays possible, as on the pages of this program.
    if matches!(b.action.as_str(), "confirm" | "preregister-confirm")
        && let Some(r) = paused_token(&a, &b.token).await
    {
        return r;
    }
    let ip = b
        .reader_ip
        .parse::<std::net::IpAddr>()
        .map(|i| i.to_string())
        .unwrap_or_default();
    let st = &a.o.store;
    let confirming = matches!(b.action.as_str(), "confirm" | "preregister-confirm");
    let done = match b.action.as_str() {
        "confirm" => st.already_confirmed(&b.token).await,
        "preregister-confirm" => st.preregistration_confirmed(&b.token).await,
        _ => Ok(false),
    };
    match done {
        Ok(true) => return api(StatusCode::OK, json!({"result": "already"})),
        Ok(false) => {}
        Err(e) => return failure("Website link", e),
    }
    let by = if confirming && b.run {
        match confirmed_by(&a, &b.token, &b.protection, &ip, None).await {
            Ok(by) => by,
            Err(r) => return r,
        }
    } else {
        ConfirmedBy::Button
    };
    // A valid confirmation link with what the website's page needs to run the bot protection.
    let valid = |check: Option<Value>| {
        let mut v = json!({"result": "valid"});
        if let Some(check) = check {
            v["check"] = check;
        }
        api(StatusCode::OK, v)
    };
    if confirming && !b.run {
        let found = if b.action == "confirm" {
            st.bestaetigung(&b.token, now).await.map(drop)
        } else {
            st.vormerkung_pruefen(&b.token, now).await.map(drop)
        };
        let base = a.o.public_url.trim_end_matches('/');
        return match found {
            Ok(()) => valid(confirm_check(&a, &b.token, base).await),
            Err(e) => result(Err(e)),
        };
    }
    match (b.action.as_str(), b.run) {
        ("confirm", true) => match st.confirm_abo(&b.token, now, &ip, by).await {
            Ok((c, id)) => match welcome(&a, &c, id).await {
                Ok(_) => result(Ok("confirmed")),
                Err(r) => r,
            },
            Err(e) => result(Err(e)),
        },
        ("unsubscribe", false) => result(st.abmeldung(&b.token).await.map(|_| "valid")),
        ("unsubscribe", true) => result(
            st.abmelden(&b.token, now, false)
                .await
                .map(|_| "unsubscribed"),
        ),
        ("preregister-confirm", true) => result(
            st.vormerkung_bestaetigen(&b.token, now, &ip, by)
                .await
                .map(|()| "confirmed"),
        ),
        ("preregister-remove", false) => {
            result(st.austragen_pruefen(&b.token).await.map(|_| "valid"))
        }
        _ => result(st.austragen(&b.token, now).await.map(|()| "removed")),
    }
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
        Err(e) => failure("Read newsletter", e),
    }
}

async fn unsubscribe(State(a): St, body: Bytes) -> Response {
    let b = token_body(&body);
    let r = match a.o.store.abmelden(&b.token, (a.o.clock)(), b.alle).await {
        Ok(r) => r,
        Err(e) => return invalid_link("abmelden", e),
    };
    let kunde = match a.o.store.fuer(r.contact.mandant_id).customer().await {
        Ok(k) => k,
        Err(e) => return failure("read newsletter", e),
    };
    let n = match r.newsletter {
        Some(id) => match a.o.store.newsletter(id).await {
            Ok(n) => Some(n),
            Err(e) => return failure("Read newsletter", e),
        },
        None => None,
    };
    let page = reader_page(
        &a,
        &kunde,
        n.as_ref(),
        crate::signup_mails::Kind::PageUnsubscribed,
    )
    .await;
    let name = n.filter(|n| n.liste().is_some()).map(|n| n.name);
    api(
        StatusCode::OK,
        json!({"ergebnis": "abgemeldet", "newsletter": name, "weitere": r.weitere, "page": page}),
    )
}

/// Back to the signup page of the same customer (on its own address without `/c/…`). `None`: it is switched off.
async fn signup_path(
    a: &App,
    uri: &axum::http::Uri,
    host: Option<&Extension<CustomerHost>>,
    page: &str,
) -> Option<String> {
    let base = uri.path().strip_suffix(page).unwrap_or_default();
    let key = base.strip_prefix("/c/").unwrap_or_default();
    if a.kunde(key).await.is_ok_and(|m| !m.signup_page) {
        return None;
    }
    Some(match host {
        Some(_) => "/subscribe".to_string(),
        None => format!("{base}/subscribe"),
    })
}

fn one_click_page(signup: Option<&str>, status: StatusCode, title: &str, text: &str) -> Response {
    let more = signup.map_or_else(String::new, |s| {
        format!("<p><a href=\"{s}\">Zur Anmeldung</a></p>")
    });
    plain_page(status, title, text, &more)
}

/// Page without script, styled like the reader pages: calm, centred, light or dark by the visitor's setting.
fn plain_page(status: StatusCode, title: &str, text: &str, more: &str) -> Response {
    let main = format!("<h1>{title}</h1><p>{text}</p>{more}");
    plain_response(
        status,
        crate::signup_mails::installation::document(title, &main, crate::customer::DEFAULT_COLOR),
    )
}

/// Where the links of a test mail and of the preview lead.
async fn test_page(State(a): St) -> Response {
    let kind = crate::signup_mails::Kind::PageTestMail;
    let id = crate::mailserver::MANDANT;
    match own_answer(&a, StatusCode::OK, id, None, kind, "").await {
        Some(r) => r,
        None => crate::signup_mails::test_page().await.into_response(),
    }
}

/// A page the server built, with the policy for a page without script.
fn plain_response(status: StatusCode, html: String) -> Response {
    let mut r = (status, Html(html)).into_response();
    let h = r.headers_mut();
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    // Only what the program built and no script: the inline style of this one page may be allowed.
    h.insert(
        "content-security-policy",
        HeaderValue::from_static(
            "default-src 'none'; style-src 'unsafe-inline'; img-src 'self'; manifest-src 'self'; base-uri 'none'; \
             form-action 'none'; frame-ancestors 'none'",
        ),
    );
    r
}

/// One-click unsubscribe (RFC 8058) at the address of the tag: the button of a mail program ends all mails, so the
/// newsletter ends, too. Mails to tags carried this address until their footer got two links.
async fn one_click_preregistration(
    State(a): St,
    uri: axum::http::Uri,
    host: Option<Extension<CustomerHost>>,
    Query(q): Query<TokenParam>,
) -> Response {
    let signup = signup_path(&a, &uri, host.as_ref(), "/preregistration/unsubscribe").await;
    let now = (a.o.clock)();
    let owner = link_customer(&a, &uri, &q.token).await;
    use crate::signup_mails::Kind;
    let done = match a.o.store.abmelden(&q.token, now, false).await {
        Ok(r) if r.weitere.is_empty() => Ok((
            NOTHING_MORE.to_string(),
            Kind::PageUnsubscribed,
            None,
            String::new(),
        )),
        Ok(r) => Ok((
            unsubscribed_text(&a, r.newsletter).await,
            Kind::PageUnsubscribed,
            r.newsletter,
            String::new(),
        )),
        // An entry that never became a person: only the entry itself.
        Err(StoreError::NotFound) => {
            let tag =
                a.o.store
                    .austragen_pruefen(&q.token)
                    .await
                    .unwrap_or_default();
            let left = a.o.store.austragen(&q.token, now).await;
            left.map(|()| (NOTHING_MORE.to_string(), Kind::PageTagLeft, None, tag))
        }
        Err(e) => Err(e),
    };
    match done {
        Ok((text, kind, newsletter, tag)) => {
            match own_answer(&a, StatusCode::OK, owner, newsletter, kind, &tag).await {
                Some(r) => r,
                None => one_click_page(
                    signup.as_deref(),
                    StatusCode::OK,
                    "Sie sind abgemeldet",
                    &text,
                ),
            }
        }
        Err(e) => {
            tracing::warn!("one-click removal: {e}");
            let (status, kind) = match e {
                crate::store::StoreError::NotFound => (StatusCode::NOT_FOUND, Kind::PageTagInvalid),
                _ => (StatusCode::SERVICE_UNAVAILABLE, Kind::PageError),
            };
            match own_answer(&a, status, owner, None, kind, "").await {
                Some(r) => r,
                None => one_click_page(
                    signup.as_deref(),
                    status,
                    "Das hat leider nicht geklappt",
                    "Wir konnten den Eintrag mit diesem Link nicht löschen.",
                ),
            }
        }
    }
}

/// Follows the heading „Sie sind abgemeldet“.
const NOTHING_MORE: &str = "Sie bekommen keine weiteren Mails von uns.";

/// What ended, with several newsletters by name.
async fn unsubscribed_text(a: &App, newsletter: Option<u64>) -> String {
    match benannt(a, newsletter).await {
        Ok(Some(n)) => format!(
            "Von „{}“ bekommen Sie keine E-Mails mehr.",
            crate::util::html_escape(&n.name)
        ),
        Ok(None) => "Sie erhalten ab jetzt keinen Newsletter mehr von uns.".into(),
        Err(e) => {
            tracing::error!("One-click unsubscribe: read newsletter: {e}");
            "Sie sind abgemeldet.".into()
        }
    }
}

/// One-click unsubscribe (RFC 8058): POST on the link from `List-Unsubscribe`, token in the URL. Answers with a small
/// page without script, in case a human sees it.
async fn one_click(
    State(a): St,
    uri: axum::http::Uri,
    host: Option<Extension<CustomerHost>>,
    Query(q): Query<TokenParam>,
) -> Response {
    let signup = signup_path(&a, &uri, host.as_ref(), "/unsubscribe").await;
    let page = |status, title, text| one_click_page(signup.as_deref(), status, title, text);
    let owner = link_customer(&a, &uri, &q.token).await;
    use crate::signup_mails::Kind;
    match a.o.store.abmelden(&q.token, (a.o.clock)(), false).await {
        Ok(r) => {
            let done = own_answer(
                &a,
                StatusCode::OK,
                owner,
                r.newsletter,
                Kind::PageUnsubscribed,
                "",
            )
            .await;
            match done {
                Some(r) => r,
                None => {
                    let text = unsubscribed_text(&a, r.newsletter).await;
                    page(StatusCode::OK, "Sie sind abgemeldet", &text)
                }
            }
        }
        Err(e @ (StoreError::NotFound | StoreError::Expired)) => {
            // A mail program unsubscribing from a deleted customer: nothing comes any more, so this succeeded.
            let key = uri
                .path()
                .strip_prefix("/c/")
                .and_then(|p| p.split('/').next());
            if matches!(e, StoreError::NotFound)
                && let Some(key) = key
                && matches!(
                    crate::customer_lifecycle::deleted_key(&a.o.store, key).await,
                    Ok(true)
                )
            {
                return gone_page(&a).await;
            }
            let kind = Kind::PageUnsubscribeInvalid;
            match own_answer(&a, StatusCode::NOT_FOUND, owner, None, kind, "").await {
                Some(r) => r,
                None => page(
                    StatusCode::NOT_FOUND,
                    "Dieser Link ist nicht mehr gültig",
                    "Wir können diesen Abmelde-Link leider nicht zuordnen.",
                ),
            }
        }
        Err(e @ (StoreError::Db(_) | StoreError::State(_) | StoreError::Forbidden(_))) => {
            tracing::error!("One-click unsubscribe: {e}");
            let status = StatusCode::SERVICE_UNAVAILABLE;
            match own_answer(&a, status, owner, None, Kind::PageError, "").await {
                Some(r) => r,
                None => page(
                    status,
                    "Das hat leider nicht geklappt",
                    "Bitte versuchen Sie es später noch einmal.",
                ),
            }
        }
    }
}

/// The sender name readers see for a newsletter: the one of its default mail server, otherwise its own name.
pub(crate) async fn sender_name(store: &Store, mandant: u64) -> String {
    match store.mailserver_standard(mandant).await {
        Ok(Some(m)) => m.absender_name,
        Ok(None) => match store.fuer(mandant).customer().await {
            Ok(m) if m.kennung.is_some() => m.name,
            _ => String::new(),
        },
        Err(e) => {
            tracing::error!("Read sender: {e}");
            String::new()
        }
    }
}
