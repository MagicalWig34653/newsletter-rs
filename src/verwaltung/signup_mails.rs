//! Page "Mails an Leser" (cards DD603CB1, 336C5489): signup mails, the system mail "Neuer Abmelde-Link" and the
//! confirmation pages per newsletter.
//! Right `newsletter.verwalten`, limited to the newsletters within it; the work is done in `signup_mails::service`,
//! which the MCP tools use too.

use super::{fehler, kein_mailserver, koerper, log, ok, store_fehler, tor};
use crate::benutzer::Sitzung;
use crate::signup_mails::Kind;
use crate::signup_mails::service::{self, Ctx, Error, Input};
use crate::store::{Store, StoreError};
use crate::web::{App, St, api, failure};
use axum::body::Bytes;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use base64::Engine;
use serde::Deserialize;
use serde_json::{Value, json};

const RIGHT: &str = "newsletter.verwalten";

pub(super) async fn newsletters(a: &App, s: &Sitzung) -> Result<Vec<u64>, Response> {
    crate::permissions::newsletters_in_scope(&a.o.store.fuer(s.mandant), &s.zugriff.scope(RIGHT))
        .await
        .map(|l| l.into_iter().map(|(id, _, _)| id).collect())
        .map_err(|e| store_fehler("Read newsletter", e))
}

fn answer(what: &str, r: Result<Value, Error>) -> Response {
    match r {
        Ok(v) => ok(v),
        Err(Error::NotFound) => fehler(StatusCode::NOT_FOUND, "Diese Mail gibt es nicht."),
        Err(Error::Field(field, text)) => api(
            StatusCode::UNPROCESSABLE_ENTITY,
            json!({"fehler": text, "feld": field, "field": field}),
        ),
        Err(Error::State(text)) => fehler(StatusCode::CONFLICT, &text),
        Err(Error::Conflict(text)) => api(
            StatusCode::CONFLICT,
            json!({"fehler": text, "conflict": true}),
        ),
        Err(Error::NoMailServer) => kein_mailserver(),
        Err(Error::Send(text)) => fehler(StatusCode::BAD_GATEWAY, &text),
        Err(Error::Store(e)) => failure(what, e),
    }
}

fn parse(key: &str) -> Result<(u64, Kind), Response> {
    service::parse_key(key)
        .ok_or_else(|| fehler(StatusCode::NOT_FOUND, "Diese Mail gibt es nicht."))
}

/// Where a mail from the address lives. The texts of the whole installation (`installation-<kind>`) are kept with the
/// first customer and only a superadmin reads or changes them.
struct Place {
    store: Store,
    newsletters: Vec<u64>,
    installation: bool,
    newsletter: u64,
    kind: Kind,
}

impl Place {
    fn ctx<'a>(&'a self, public_url: &'a str) -> Ctx<'a> {
        Ctx {
            store: &self.store,
            public_url,
            newsletters: &self.newsletters,
            installation: self.installation,
        }
    }

    /// What the audit log names: the newsletter, for the installation none.
    fn object(&self) -> (&'static str, Option<u64>) {
        if self.installation {
            ("installation", None)
        } else {
            ("newsletter", Some(self.newsletter))
        }
    }

    async fn installation(a: &App, kind: Kind) -> Result<Place, Response> {
        let store = a.o.store.fuer(crate::mailserver::MANDANT);
        let first = service::first_newsletter(&store)
            .await
            .map_err(|e| store_fehler("Read newsletter", e))?
            .ok_or_else(|| fehler(StatusCode::NOT_FOUND, "Diese Mail gibt es nicht."))?;
        Ok(Place {
            store,
            newsletters: vec![first],
            installation: true,
            newsletter: first,
            kind,
        })
    }
}

async fn place(a: &App, s: &Sitzung, key: &str) -> Result<Place, Response> {
    let (newsletter, kind) = parse(key)?;
    if newsletter == 0 {
        if !s.benutzer.superadmin {
            return Err(fehler(
                StatusCode::FORBIDDEN,
                "Texte für die ganze Installation ändert nur die Verwaltung der Installation.",
            ));
        }
        return Place::installation(a, kind).await;
    }
    Ok(Place {
        store: a.o.store.fuer(s.mandant),
        newsletters: newsletters(a, s).await?,
        installation: false,
        newsletter,
        kind,
    })
}

/// Sets up session and the place of the mail from the address.
macro_rules! setup {
    ($a:expr, $h:expr, $write:expr, $key:expr) => {{
        let s = tor!($a, $h, $write, Some(RIGHT));
        match place(&$a, &s, &$key).await {
            Ok(p) => (s, p),
            Err(r) => return r,
        }
    }};
}

pub(super) async fn list(State(a): St, h: HeaderMap) -> Response {
    let s = tor!(a, h, false, Some(RIGHT));
    let n = match newsletters(&a, &s).await {
        Ok(n) => n,
        Err(r) => return r,
    };
    let store = a.o.store.fuer(s.mandant);
    let ctx = Ctx {
        store: &store,
        public_url: &a.o.public_url,
        newsletters: &n,
        installation: false,
    };
    let mut mails = match service::list(&ctx).await {
        Ok(l) => l,
        Err(e) => return answer("Mails an Leser lesen", Err(e)),
    };
    if s.benutzer.superadmin {
        let all = match Place::installation(&a, Kind::ServerTest).await {
            Ok(p) => p,
            Err(r) => return r,
        };
        match service::list(&all.ctx(&a.o.public_url)).await {
            Ok(l) => mails.extend(l),
            Err(e) => return answer("Mails an Leser lesen", Err(e)),
        }
    }
    ok(json!({"mails": mails}))
}

pub(super) async fn read(State(a): St, h: HeaderMap, Path(key): Path<String>) -> Response {
    let (_, p) = setup!(a, h, false, key);
    let ctx = p.ctx(&a.o.public_url);
    answer(
        "Anmelde-Mail lesen",
        service::read(&ctx, p.newsletter, p.kind).await,
    )
}

pub(super) async fn save(
    State(a): St,
    h: HeaderMap,
    Path(key): Path<String>,
    body: Bytes,
) -> Response {
    let (s, p) = setup!(a, h, true, key);
    let b: Input = koerper!(body);
    let ctx = p.ctx(&a.o.public_url);
    let revision = b.revision.clone();
    let r = service::save(
        &ctx,
        p.newsletter,
        p.kind,
        b,
        revision.as_deref(),
        &s.benutzer.name,
        (a.o.clock)(),
    )
    .await;
    if r.is_ok() {
        log(&a, &s, "signup_mail.save", p.object(), &key).await;
    }
    answer("Anmelde-Mail speichern", r)
}

/// Preview of unsaved text, in the shape of the newsletter preview (`versaende/vorschau`).
pub(super) async fn preview(
    State(a): St,
    h: HeaderMap,
    Path(key): Path<String>,
    body: Bytes,
) -> Response {
    let (s, p) = setup!(a, h, false, key);
    let b: Input = koerper!(body);
    let ctx = p.ctx(&a.o.public_url);
    if p.kind.is_page() {
        return page_preview(&a, &s, &ctx, p.newsletter, p.kind, b).await;
    }
    let (mail, sender) = match service::preview(&ctx, p.newsletter, p.kind, b).await {
        Ok(r) => r,
        Err(e) => return answer("Vorschau", Err(e)),
    };
    let url = match mail.html.as_deref() {
        Some(html) => match mail_url(&a, &s, p.store.mandant(), html).await {
            Ok(u) => Some(u),
            Err(r) => return r,
        },
        None => None,
    };
    ok(json!({
        "betreff": mail.subject,
        "absender": sender,
        "text": mail.body,
        "hat_html": url.is_some(),
        "url": url,
    }))
}

pub(super) async fn test(State(a): St, h: HeaderMap, Path(key): Path<String>) -> Response {
    let (s, p) = setup!(a, h, true, key);
    let ctx = p.ctx(&a.o.public_url);
    let r = service::test(
        &ctx,
        &*a.o.mailer,
        p.newsletter,
        p.kind,
        &s.benutzer.email,
        (a.o.clock)(),
    )
    .await;
    if r.is_ok() {
        log(&a, &s, "signup_mail.test", p.object(), &key).await;
    }
    answer(
        "Test-Mail senden",
        r.map(|(mut v, subject)| {
            v["sent_to"] = json!(s.benutzer.email);
            v["sent_subject"] = json!(subject);
            v
        }),
    )
}

pub(super) async fn publish(State(a): St, h: HeaderMap, Path(key): Path<String>) -> Response {
    let (s, p) = setup!(a, h, true, key);
    let ctx = p.ctx(&a.o.public_url);
    let r = service::publish(&ctx, p.newsletter, p.kind, &s.benutzer.name, (a.o.clock)()).await;
    if r.is_ok() {
        log(&a, &s, "signup_mail.publish", p.object(), &key).await;
    }
    answer("Anmelde-Mail übernehmen", r)
}

pub(super) async fn reset(State(a): St, h: HeaderMap, Path(key): Path<String>) -> Response {
    let (s, p) = setup!(a, h, true, key);
    let ctx = p.ctx(&a.o.public_url);
    let r = service::reset(&ctx, p.newsletter, p.kind, (a.o.clock)()).await;
    if r.is_ok() {
        log(&a, &s, "signup_mail.reset", p.object(), &key).await;
    }
    answer("Anmelde-Mail zurücksetzen", r)
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct RestoreBody {
    version: u64,
}

/// "Zurückholen" of an earlier version: it becomes the open change, to test and publish as usual.
pub(super) async fn restore(
    State(a): St,
    h: HeaderMap,
    Path(key): Path<String>,
    body: Bytes,
) -> Response {
    let (s, p) = setup!(a, h, true, key);
    let b: RestoreBody = koerper!(body);
    let ctx = p.ctx(&a.o.public_url);
    let r = service::restore(
        &ctx,
        p.newsletter,
        p.kind,
        b.version,
        &s.benutzer.name,
        (a.o.clock)(),
    )
    .await;
    if r.is_ok() {
        log(&a, &s, "signup_mail.restore", p.object(), &key).await;
    }
    answer("Frühere Fassung zurückholen", r)
}

#[derive(Deserialize)]
#[serde(default)]
struct EnabledBody {
    enabled: bool,
}

impl Default for EnabledBody {
    fn default() -> Self {
        EnabledBody { enabled: true }
    }
}

pub(super) async fn enabled(
    State(a): St,
    h: HeaderMap,
    Path(key): Path<String>,
    body: Bytes,
) -> Response {
    let (s, p) = setup!(a, h, true, key);
    let b: EnabledBody = koerper!(body);
    if p.kind != Kind::Welcome {
        return fehler(StatusCode::NOT_FOUND, "Diese Mail gibt es nicht.");
    }
    let ctx = p.ctx(&a.o.public_url);
    let r = service::enable(&ctx, p.newsletter, b.enabled).await;
    if r.is_ok() {
        let what = if b.enabled { "an" } else { "aus" };
        log(
            &a,
            &s,
            "signup_mail.enabled",
            p.object(),
            &format!("{key}: {what}"),
        )
        .await;
    }
    answer("Willkommens-Mail schalten", r)
}

/// Which view of the reader app shows a page.
fn reader_view(kind: Kind) -> &'static str {
    match kind {
        Kind::PageSignup => "anmelden",
        Kind::PagePending => "danke",
        Kind::PageConfirmed => "bestaetigt",
        Kind::PageUnsubscribed => "abgemeldet",
        Kind::PagePendingSeveral => "danke",
        Kind::PageSignedUp => "angemeldet",
        Kind::PageConfirm => "bestaetigen",
        Kind::PageAlready => "schon-bestaetigt",
        Kind::PageUnsubscribe => "abmelden",
        Kind::PageUnsubscribeRequest => "abmeldelink",
        Kind::PageUnsubscribeRequested => "abmeldelink-danke",
        Kind::PageUnsubscribeInvalid => "link-ungueltig",
        Kind::PageClosed => "geschlossen",
        Kind::PageBusy | Kind::PageBusyUnsubscribe => "zuviele",
        Kind::PageError => "stoerung",
        Kind::PageNotFound => "unbekannt",
        Kind::PageTagConfirm => "vormerkung-bestaetigen",
        Kind::PageTagConfirmed => "vormerkung-bestaetigt",
        Kind::PageTagLeave => "vormerkung-austragen",
        Kind::PageTagLeft => "vormerkung-ausgetragen",
        Kind::PageTagInvalid => "vormerkung-ungueltig",
        _ => "link-ungueltig",
    }
}

/// Preview of a page in the real reader app: the app's page with the page and its frame in a meta tag, kept like
/// the mail previews and shown at `/admin/page-preview/<token>`.
async fn page_preview(
    a: &App,
    s: &Sitzung,
    ctx: &Ctx<'_>,
    newsletter: u64,
    kind: Kind,
    input: Input,
) -> Response {
    let (page, frame) = match service::page_preview(ctx, newsletter, kind, input).await {
        Ok(r) => r,
        Err(e) => return answer("Vorschau", Err(e)),
    };
    let url = if kind.is_plain_page() {
        plain_page_url(a, s, ctx, &page, &frame.sender).await
    } else {
        page_url(a, s, kind, &page, frame, None).await
    };
    match url {
        Ok(url) => ok(json!({"betreff": page.title, "hat_html": true, "url": url})),
        Err(r) => r,
    }
}

/// Preview of a page that readers get without the reader app, exactly as the server builds it.
async fn plain_page_url(
    a: &App,
    s: &Sitzung,
    ctx: &Ctx<'_>,
    page: &crate::signup_mails::Page,
    sender: &str,
) -> Result<String, Response> {
    use crate::signup_mails::installation::{document, page_body};
    let customer = ctx
        .store
        .customer()
        .await
        .map_err(|e| store_fehler("Read customer", e))?;
    let html = document(&page.title, &page_body(page, sender, ""), customer.color());
    super::vorschau_merken(&a.o.store, s.benutzer.id, &html, (a.o.clock)())
        .await
        .map(|token| format!("/admin/preview/{token}"))
        .map_err(|e| failure("Save preview", e))
}

async fn mail_url(a: &App, s: &Sitzung, mandant: u64, html: &str) -> Result<String, Response> {
    // The preview is a page: the logo inside the mail loads by its link there.
    let html =
        crate::mail_blocks::embedded_as_links(a.o.store.pool(), mandant, &a.o.public_url, html)
            .await
            .map_err(|e| failure("Read media", e))?;
    let html = crate::versand::vorschau_html(&html);
    super::vorschau_merken(&a.o.store, s.benutzer.id, &html, (a.o.clock)())
        .await
        .map(|token| format!("/admin/preview/{token}"))
        .map_err(|e| failure("Save preview", e))
}

/// `theme`: stylesheet instead of the stored one of the newsletter (branding that is not saved yet).
async fn page_url(
    a: &App,
    s: &Sitzung,
    kind: Kind,
    page: &crate::signup_mails::Page,
    frame: service::PageFrame,
    theme: Option<String>,
) -> Result<String, Response> {
    let Some(index) = crate::web::Assets::get("index.html") else {
        return Err(fehler(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Oberfläche fehlt (frontend/dist nicht gebaut)",
        ));
    };
    let data = json!({
        "view": reader_view(kind),
        "title": page.title,
        "html": page.html,
        "whole": page.whole,
        "controls": page.controls,
        "after": page.after,
        "kind": kind.key(),
        "sender": frame.sender,
        "legal": frame.legal.iter().map(|(l, u)| json!({"name": l, "adresse": u})).collect::<Vec<_>>(),
        "contact": frame.contact,
        "logo": frame.logo,
        "signup": frame.signup,
    });
    let mut html = String::from_utf8_lossy(&index.data).replace(
        "<head>",
        &format!(
            "<head><meta name=\"newsletter-page-preview\" content=\"{}\">",
            crate::util::html_escape(&data.to_string())
        ),
    );
    let stored = frame
        .customer
        .filter(|k| !k.is_empty())
        .map(|k| format!("/c/{k}/theme.css"));
    if let Some(href) = theme.or(stored) {
        html = html.replace(
            "href=\"/theme.css\"",
            &format!("href=\"{}\"", crate::util::html_escape(&href)),
        );
    }
    super::vorschau_merken(&a.o.store, s.benutzer.id, &html, (a.o.clock)())
        .await
        .map(|token| format!("/admin/page-preview/{token}"))
        .map_err(|e| failure("Save preview", e))
}

#[derive(serde::Deserialize, Default)]
#[serde(default)]
pub(super) struct BrandingInput {
    view: String,
    akzentfarbe: String,
    font: String,
    logo_media_id: Option<String>,
    logo_dark_media_id: Option<String>,
    symbol_media_id: Option<String>,
}

/// Settings, "Branding": signup page, confirmation mail or symbol as readers would get them with what is typed.
pub(super) async fn branding_preview(State(a): St, h: HeaderMap, body: Bytes) -> Response {
    let s = tor!(a, h, false, Some("einstellungen.lesen"));
    let b: BrandingInput = koerper!(body);
    let store = a.o.store.fuer(s.mandant);
    let standard = match store.newsletter_liste().await {
        Ok(l) => l.into_iter().find(|n| n.standard == 1).map(|n| n.id),
        Err(e) => return failure("Read newsletter", e),
    };
    let Some(newsletter) = standard else {
        return fehler(StatusCode::NOT_FOUND, "Diesen Newsletter gibt es nicht.");
    };
    // An unfinished entry keeps the stored value; "" is "no image".
    let id = |v: &Option<String>| v.as_ref().map(|v| v.parse::<u64>().ok());
    let accent = crate::theme::parse_hex(&b.akzentfarbe).map(|_| b.akzentfarbe.clone());
    let font = crate::theme::FONTS
        .contains(&b.font.as_str())
        .then(|| b.font.clone());
    if b.view == "tab" {
        let mut customer = match store.customer().await {
            Ok(k) => k,
            Err(e) => return failure("read newsletter", e),
        };
        if accent.is_some() {
            customer.akzentfarbe = accent;
        }
        if let Some(symbol) = id(&b.symbol_media_id) {
            customer.symbol_media_id = symbol;
        }
        let Some(png) = crate::reader_symbol::preview_png(&a, &customer).await else {
            return fehler(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Das Symbol lässt sich nicht zeichnen.",
            );
        };
        let symbol = base64::engine::general_purpose::STANDARD.encode(png);
        return ok(json!({"symbol": format!("data:image/png;base64,{symbol}")}));
    }
    let look = service::Look {
        accent: accent.clone(),
        font: font.clone(),
        logo: id(&b.logo_media_id),
        logo_dark: id(&b.logo_dark_media_id),
    };
    let ctx = Ctx {
        store: &store,
        public_url: &a.o.public_url,
        newsletters: &[newsletter],
        installation: false,
    };
    let url = if b.view == "mail" {
        match service::branding_mail(&ctx, newsletter, look).await {
            Ok(mail) => mail_url(&a, &s, s.mandant, mail.html.as_deref().unwrap_or_default()).await,
            Err(e) => return answer("Vorschau", Err(e)),
        }
    } else {
        match service::branding_page(&ctx, newsletter, look).await {
            Ok((page, frame)) => {
                let stored = match store.customer().await {
                    Ok(k) => k,
                    Err(e) => return failure("read newsletter", e),
                };
                let color = accent.unwrap_or_else(|| stored.color().to_string());
                let font = font.or(stored.font).unwrap_or_else(|| "sans".into());
                let theme = format!(
                    "/admin/theme-preview.css?color={}&font={font}",
                    color.replace('#', "%23")
                );
                page_url(&a, &s, Kind::PageSignup, &page, frame, Some(theme)).await
            }
            Err(e) => return answer("Vorschau", Err(e)),
        }
    };
    match url {
        Ok(url) => ok(json!({"url": url})),
        Err(r) => r,
    }
}

/// The messages of the forms and the bot check, in the words of this newsletter (card 7B2A7130).
pub(super) async fn messages(State(a): St, h: HeaderMap) -> Response {
    let s = tor!(a, h, false, Some(RIGHT));
    match a.o.store.fuer(s.mandant).reader_message_list().await {
        Ok(l) => ok(json!({"messages": l})),
        Err(e) => store_fehler("Read messages", e),
    }
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct MessageBody {
    text: String,
}

/// Saves own words for a message; empty: the program's words again. Takes effect at once.
pub(super) async fn save_message(
    State(a): St,
    h: HeaderMap,
    Path(key): Path<String>,
    body: Bytes,
) -> Response {
    let s = tor!(a, h, true, Some(RIGHT));
    let b: MessageBody = koerper!(body);
    let store = a.o.store.fuer(s.mandant);
    match store
        .save_reader_message(&key, &b.text, &s.benutzer.name, (a.o.clock)())
        .await
    {
        Ok(()) => {
            log(&a, &s, "reader_message.save", ("newsletter", None), &key).await;
            ok(json!({"result": "saved"}))
        }
        Err(StoreError::NotFound) => fehler(StatusCode::NOT_FOUND, "Diese Meldung gibt es nicht."),
        Err(StoreError::State(t)) => fehler(StatusCode::UNPROCESSABLE_ENTITY, &t),
        Err(e) => store_fehler("Save message", e),
    }
}
