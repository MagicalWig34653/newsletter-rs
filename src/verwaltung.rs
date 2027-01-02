//! Administration UI: JSON API under `/admin/api/…` and delivery of the UI (`verwaltung.html`). Every route checks
//! exactly one right (see `docs/konzept/verwaltung.md`).
//!
//! Sign-in via cookie session (`benutzer::sitzung`). Changing requests must be JSON, come from the own origin and carry
//! the session's CSRF token in the header `X-CSRF-Token`.

use crate::admin_branding;
use crate::benutzer::StatisticsLevel;
use crate::benutzer::{self, Sitzung};
use crate::customer;
use crate::german_time::german_time;
use crate::mail_prompt::MailPrompt;
use crate::mailserver::MANDANT;
use crate::newsletter_groups;
use crate::permissions::Scope;
use crate::status_words::word;
use crate::store::{Store, StoreError, millis};
use crate::web::{
    ADD_MAIL_FAILED, App, Assets, CHANGE_MAIL_FAILED, MailRecord, St, api, client_ip, failure,
    limit_key,
};
use crate::{import, links, versand};
use axum::Router;
use axum::body::Bytes;
use axum::extract::{ConnectInfo, DefaultBodyLimit, Path, Query, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, Uri, header};
use axum::response::{Html, IntoResponse, Response};
use axum::routing::{get, post};
use base64::Engine;
use chrono::{DateTime, NaiveDateTime, SecondsFormat, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::Row;
use std::collections::HashSet;
use std::net::SocketAddr;
use std::sync::Arc;

const COOKIE: &str = "nl_verwaltung";
/// Size of an import (Mailchimp exports as text).
const MAX_IMPORT: usize = 20 * 1024 * 1024;
const SEITE: u32 = 50;

pub(crate) fn routes() -> Router<Arc<App>> {
    Router::new()
        .route("/admin", get(spa))
        .route("/admin/", get(spa))
        .route("/admin/theme.js", get(thema_js))
        .route("/admin/theme.css", get(admin_theme_css))
        .route("/admin/theme-preview.css", get(preview_theme_css))
        .route("/admin/branding/{picture}", get(branding_picture))
        .route(
            "/admin/api/branding",
            get(branding_read)
                .post(branding_save)
                .layer(DefaultBodyLimit::max(media::MAX_BODY)),
        )
        .route("/admin/icon/{datei}", get(icon_datei))
        .route("/admin/{*rest}", get(spa))
        .route("/admin/api/session", get(sitzung))
        .route("/admin/api/passkey/options", post(passkey_optionen))
        .route("/admin/api/sign-in", post(anmelden))
        .route(
            "/admin/api/sign-in/password",
            post(zugang::anmelden_passwort),
        )
        .route("/admin/api/sign-in/code", post(zugang::anmelden_code))
        .route(
            "/admin/api/password-suggestion",
            get(zugang::passwort_vorschlag),
        )
        .route(
            "/admin/api/setup/password",
            post(zugang::einrichten_passwort),
        )
        .route("/admin/api/account/sign-in", get(zugang::konto_anmeldung))
        .route("/admin/api/account/password", post(zugang::konto_passwort))
        .route(
            "/admin/api/account/password/remove",
            post(zugang::konto_passwort_entfernen),
        )
        .route(
            "/admin/api/account/two-factor/begin",
            post(zugang::zweistufig_beginnen),
        )
        .route(
            "/admin/api/account/two-factor/activate",
            post(zugang::zweistufig_aktivieren),
        )
        .route(
            "/admin/api/account/two-factor/disable",
            post(zugang::zweistufig_aus),
        )
        .route(
            "/admin/api/account/devices/{id}/remove",
            post(zugang::geraet_entfernen),
        )
        .route("/admin/api/sign-out", post(abmelden))
        .route("/admin/api/request-link", post(link_anfordern))
        .route("/admin/api/setup", get(einrichten_pruefen).post(einrichten))
        .route("/admin/api/setup/options", post(einrichten_optionen))
        .route(
            "/admin/api/account/passkeys",
            get(konto_passkeys).post(konto_passkey_anlegen),
        )
        .route(
            "/admin/api/account/passkeys/options",
            post(konto_passkey_optionen),
        )
        .route(
            "/admin/api/account/passkeys/{id}/name",
            post(konto_passkey_name),
        )
        .route(
            "/admin/api/account/passkeys/{id}/remove",
            post(konto_passkey_entfernen),
        )
        .route("/admin/api/account/sessions", get(konto_sitzungen))
        .route(
            "/admin/api/account/sessions/sign-out-others",
            post(konto_andere_abmelden),
        )
        .route(
            "/admin/api/account/sessions/{id}/sign-out",
            post(konto_sitzung_abmelden),
        )
        .route("/admin/api/account/name", post(konto_name))
        .route("/admin/api/account/address", post(konto_adresse))
        .route(
            "/admin/api/address",
            get(adresse_pruefen).post(adresse_bestaetigen),
        )
        .route(
            "/admin/api/confirmation",
            get(bestaetigung_stand).post(bestaetigen),
        )
        .route(
            "/admin/api/confirmation/options",
            post(bestaetigung_optionen),
        )
        .route("/admin/api/overview", get(uebersicht))
        .route("/admin/api/overview/series", get(overview_series))
        .route(
            "/admin/api/overview/layout",
            get(overview_layout::read).post(overview_layout::save),
        )
        .route(
            "/admin/api/overview/layout/reset",
            post(overview_layout::reset),
        )
        .route(
            "/admin/api/recipients",
            get(empfaenger_liste).post(empfaenger_anlegen),
        )
        .route("/admin/api/recipients.csv", get(empfaenger_csv))
        .route(
            "/admin/api/saved-views",
            get(saved_views::list).post(saved_views::create),
        )
        .route("/admin/api/saved-views/{id}", post(saved_views::update))
        .route(
            "/admin/api/saved-views/{id}/delete",
            post(saved_views::delete),
        )
        .route("/admin/api/tags", get(tags::liste).post(tags::anlegen))
        .route("/admin/api/tags/{id}", post(tags::aendern))
        .route("/admin/api/tags/{id}/delete", post(tags::loeschen))
        .route("/admin/api/recipients/{id}/tags", post(tags::setzen))
        .route("/admin/api/tag-assignments", post(assignments::assign))
        .route("/admin/api/resubscribe", post(assignments::resubscribe))
        .route(
            "/admin/api/resubscribe/preview",
            post(assignments::resubscribe_preview),
        )
        .route(
            "/admin/api/tag-assignments/preview",
            post(assignments::preview),
        )
        .route(
            "/admin/api/tag-assignments/targets",
            get(assignments::targets),
        )
        .route(
            "/admin/api/tag-assignments/failed",
            get(assignments::failed),
        )
        .route("/admin/api/tag-assignments/retry", post(assignments::retry))
        .route(
            "/admin/api/contact-groups",
            get(contact_groups::list).post(contact_groups::create),
        )
        .route(
            "/admin/api/contact-groups/{id}",
            post(contact_groups::rename),
        )
        .route(
            "/admin/api/contact-groups/{id}/delete",
            post(contact_groups::delete),
        )
        .route(
            "/admin/api/contact-groups/{id}/members",
            post(contact_groups::members),
        )
        .route("/admin/api/signup-mails", get(signup_mails::list))
        .route(
            "/admin/api/signup-mails/{key}",
            get(signup_mails::read).post(signup_mails::save),
        )
        .route(
            "/admin/api/signup-mails/{key}/preview",
            post(signup_mails::preview),
        )
        .route(
            "/admin/api/signup-mails/{key}/test",
            post(signup_mails::test),
        )
        .route(
            "/admin/api/signup-mails/{key}/publish",
            post(signup_mails::publish),
        )
        .route(
            "/admin/api/signup-mails/{key}/reset",
            post(signup_mails::reset),
        )
        .route(
            "/admin/api/signup-mails/{key}/restore",
            post(signup_mails::restore),
        )
        .route(
            "/admin/api/signup-mails/{key}/enabled",
            post(signup_mails::enabled),
        )
        .route("/admin/api/form-look", post(form_templates::look))
        .route(
            "/admin/api/form-templates/{target}",
            get(form_templates::read)
                .post(form_templates::save)
                .layer(DefaultBodyLimit::max(form_templates::MAX_BODY)),
        )
        .route(
            "/admin/api/form-templates/{target}/preview",
            post(form_templates::preview).layer(DefaultBodyLimit::max(form_templates::MAX_BODY)),
        )
        .route(
            "/admin/api/form-templates/{target}/discard",
            post(form_templates::discard),
        )
        .route(
            "/admin/api/form-templates/{target}/publish",
            post(form_templates::publish),
        )
        .route(
            "/admin/api/form-templates/{target}/restore",
            post(form_templates::restore),
        )
        .route(
            "/admin/api/form-templates/{target}/use-newsletter",
            post(form_templates::use_newsletter),
        )
        .route(
            "/admin/api/form-templates/{target}/preview-link",
            post(form_templates::preview_link),
        )
        .route("/admin/form-preview/{token}", get(form_templates::page))
        .route("/admin/api/list-filter/{list}", get(list_filter::show))
        .route("/admin/api/ways", get(ways::list).post(ways::create))
        .route("/admin/api/ways/{id}", post(ways::update))
        .route("/admin/api/ways/{id}/delete", post(ways::delete))
        .route("/admin/api/ways/{id}/test", post(ways::test))
        .route("/admin/api/ways/{id}/publish", post(ways::publish))
        .route("/admin/api/contacts/delete", post(contact_delete::delete))
        .route("/admin/api/recipients/{id}", get(empfaenger_einzeln))
        .route(
            "/admin/api/recipients/{id}/unsubscribe",
            post(empfaenger_abmelden),
        )
        .route(
            "/admin/api/recipients/{id}/address",
            post(empfaenger_adresse),
        )
        .route("/admin/api/recipients/{id}/note", post(recipient_note))
        .route(
            "/admin/api/campaigns",
            get(versand_liste).post(versand_anlegen),
        )
        .route(
            "/admin/api/campaigns/{id}",
            get(versand_einzeln).post(versand_aendern),
        )
        .route(
            "/admin/api/campaigns/{id}/versions",
            get(draft_versions_list),
        )
        .route(
            "/admin/api/campaigns/{id}/versions/{version}",
            get(draft_version_read),
        )
        .route(
            "/admin/api/campaigns/{id}/versions/restore",
            post(draft_version_restore),
        )
        .route("/admin/api/campaigns/preview", post(versand_vorschau))
        .route("/admin/api/mail-blocks/render", post(mail_editor::render))
        .route("/admin/api/mail-blocks/footer", get(mail_editor::footer))
        .route("/admin/api/mail-blocks/convert", post(mail_editor::convert))
        .route("/admin/api/ai-assist/status", get(ai_assist::status))
        .route("/admin/api/ai-assist", post(ai_assist::suggest))
        .route(
            "/admin/api/templates",
            get(templates::list).post(templates::save),
        )
        .route("/admin/api/templates/{id}", post(templates::rename))
        .route("/admin/api/templates/{id}/delete", post(templates::delete))
        .route(
            "/admin/api/templates/{id}/draft",
            post(templates::create_draft),
        )
        .route("/admin/api/templates/{id}/preview", get(templates::preview))
        .route("/admin/api/drafts/delete", post(drafts_delete))
        .route("/admin/api/campaigns/tags", get(campaign_tags))
        .route("/admin/preview/{token}", get(vorschau_seite))
        .route("/admin/thumbnail/{id}", get(draft_thumbnail))
        .route("/admin/api/campaigns/text-edit", post(text_edit::open))
        .route(
            "/admin/api/campaigns/text-edit/apply",
            post(text_edit::apply),
        )
        .route("/admin/text-edit/{token}", get(text_edit::page))
        .route("/admin/page-preview/{token}", get(page_preview_document))
        .route("/admin/api/campaigns/{id}/test", post(versand_test))
        .route("/admin/api/campaigns/{id}/copy", post(campaign_copy))
        .route(
            "/admin/api/campaigns/{id}/spam-check",
            get(campaign_spam_check),
        )
        .route("/admin/api/campaigns/{id}/release", post(versand_freigeben))
        .route(
            "/admin/api/campaigns/{id}/schedule",
            post(campaign_reschedule),
        )
        .route("/admin/api/campaigns/{id}/cancel", post(campaign_cancel))
        .route("/admin/api/campaigns/{id}/pause", post(versand_anhalten))
        .route("/admin/api/campaigns/{id}/resume", post(versand_fortsetzen))
        .route("/admin/api/campaigns/{id}/resend", post(campaign_resend))
        .route(
            "/admin/api/import",
            post(import_lauf).layer(DefaultBodyLimit::max(MAX_IMPORT)),
        )
        .route(
            "/admin/api/users",
            get(benutzer_liste).post(benutzer_anlegen),
        )
        .route("/admin/api/users/{id}/link", post(benutzer_link))
        .route("/admin/api/people/{id}/setup-link", post(setup_link))
        .route("/admin/api/users/{id}/remove", post(remove_person))
        .route("/admin/api/users/{id}/block", post(benutzer_sperren))
        .route("/admin/api/users/{id}/unblock", post(benutzer_entsperren))
        .route("/admin/api/users/{id}/roles", post(set_user_roles))
        .route("/admin/api/audit-log", get(audit_log))
        .route("/admin/api/audit-log/export", get(audit_log_export))
        .route("/admin/api/audit-log/last", get(audit_log_last))
        .route("/admin/api/people/{id}", get(people::person))
        .route(
            "/admin/api/people/{id}/customers",
            post(people::person_change),
        )
        .route("/admin/api/people/{id}/name", post(people::name))
        .route(
            "/admin/api/people/{id}/statistics-level",
            post(people::statistics_level),
        )
        .route("/admin/api/people/{id}/email", post(people::email))
        .route("/admin/api/people/{id}/sign-out", post(people::sign_out))
        .route(
            "/admin/api/people/{id}/manages-all",
            post(people::manages_all),
        )
        .route("/admin/api/assign/targets", get(assign::targets))
        .route("/admin/api/assign/preview", post(assign::preview))
        .route("/admin/api/assign", post(assign::apply))
        .route("/admin/api/roles", get(role_list).post(role_create))
        .route("/admin/api/roles/{id}", post(role_edit))
        .route("/admin/api/roles/{id}/rights", post(role_rights))
        .route("/admin/api/roles/{id}/delete", post(role_delete))
        .route("/admin/api/newsletter/{id}/slug", post(newsletter_kennung))
        .route(
            "/admin/api/settings",
            get(einstellungen).post(einstellungen_speichern),
        )
        .route(
            "/admin/api/deletion-periods",
            get(deletion_periods::read).post(deletion_periods::save),
        )
        .route(
            "/admin/api/settings/preview",
            post(signup_mails::branding_preview),
        )
        .route(
            "/admin/api/signup-protection",
            get(signup_protection).post(signup_protection_save),
        )
        .route(
            "/admin/api/signup-protection/rejections",
            get(signup_protection_rejections),
        )
        .route(
            "/admin/api/signup-protection/status-line",
            post(status_line_save),
        )
        .route(
            "/admin/api/ways/{id}/link-address",
            english(post(link_address::save_form)),
        )
        .route(
            "/admin/api/website-files",
            english(get(link_address::website_files)),
        )
        .route(
            "/admin/api/link-address",
            english(get(link_address::read).post(link_address::save)),
        )
        .route(
            "/admin/api/link-address/manage",
            english(get(link_address::manage)),
        )
        .route(
            "/admin/api/link-address/remove",
            english(post(link_address::remove)),
        )
        .route(
            "/admin/api/link-address/key",
            english(post(link_address::new_key)),
        )
        .route(
            "/admin/api/customers",
            get(mandanten_liste).post(mandant_anlegen),
        )
        .route("/admin/api/customers/{id}", post(mandant_umbenennen))
        .route(
            "/admin/api/customers/{id}/group",
            get(newsletter_group_change).post(newsletter_group_assign),
        )
        .route(
            "/admin/api/newsletter-groups",
            get(newsletter_groups_list).post(newsletter_group_create),
        )
        .route(
            "/admin/api/newsletter-groups/{id}",
            post(newsletter_group_rename),
        )
        .route(
            "/admin/api/newsletter-groups/{id}/delete",
            post(newsletter_group_delete),
        )
        .route(
            "/admin/api/customers/{id}/archive",
            english(post(customers::archive)),
        )
        .route(
            "/admin/api/customers/{id}/restore",
            english(post(customers::restore)),
        )
        .route(
            "/admin/api/customers/{id}/deletion",
            english(get(customers::deletion)),
        )
        .route(
            "/admin/api/customers/{id}/delete",
            english(post(customers::delete)),
        )
        .route(
            "/admin/api/customers/{id}/consent-proofs.csv",
            get(customers::consent_proofs),
        )
        .route(
            "/admin/api/installation",
            get(installation_lesen).post(installation_speichern),
        )
        .route(
            "/admin/api/mail-servers",
            get(mailserver_liste).post(mailserver_anlegen),
        )
        .route("/admin/api/mail-servers/{id}", post(mailserver_aendern))
        .route(
            "/admin/api/mail-servers/{id}/delete",
            post(mailserver_loeschen),
        )
        .route(
            "/admin/api/mail-servers/{id}/check",
            post(mail_server_check),
        )
        .route("/admin/api/mail-servers/{id}/test", post(mailserver_test))
        .route(
            "/admin/api/mail-servers/{id}/bounces",
            post(mail_server_bounces),
        )
        .route("/admin/api/domains", get(domains::list).post(domains::add))
        .route("/admin/api/domains/check", post(domains::check))
        .route("/admin/api/domains/remove", post(domains::remove))
        .route(
            "/admin/api/senders",
            get(senders::list).post(senders::create),
        )
        .route("/admin/api/senders/assignment", post(senders::assign))
        .route(
            "/admin/api/senders/{id}",
            get(senders::detail).post(senders::update),
        )
        .route("/admin/api/senders/{id}/delete", post(senders::delete))
        .route(
            "/admin/api/senders/{id}/default",
            post(senders::make_default),
        )
        .route("/admin/api/senders/{id}/check", post(senders::check))
        .route("/admin/api/senders/{id}/test", post(senders::test))
        .route(
            "/admin/api/senders/{id}/signature",
            post(senders::signature),
        )
        .route(
            "/admin/api/media",
            get(media::list)
                .post(media::upload)
                .layer(DefaultBodyLimit::max(media::MAX_BODY)),
        )
        .route("/admin/api/media/{id}", get(media::detail))
        .route("/admin/api/media/{id}/alt-text", post(media::describe))
        .route(
            "/admin/api/media/{id}/replace",
            post(media::replace).layer(DefaultBodyLimit::max(media::MAX_BODY)),
        )
        .route("/admin/api/media/{id}/restore", post(media::restore))
        .route("/admin/api/media/{id}/delete", post(media::delete))
}

/// Sets the appearance (system, light, dark) before the first paint, so that nothing flashes. As an own file because
/// the content policy allows no embedded scripts.
const THEMA_JS: &str = "(function(){var w='system';try{w=localStorage.getItem('nl-darstellung')||'system'}catch(e){}\
var d=w==='dunkel'||(w==='system'&&matchMedia('(prefers-color-scheme: dark)').matches);\
document.documentElement.classList.toggle('dark',d)})();\n";

async fn thema_js() -> Response {
    let mut r = THEMA_JS.into_response();
    let h = r.headers_mut();
    h.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/javascript; charset=utf-8"),
    );
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-cache"));
    r
}

/// The newsletter icon (images and manifest, built from frontend/public/icon/). It only belongs to the administration
/// and to the assistant's sign-in pages; the customers' pages do not show it. Unknown names: 404, never the UI.
/// A symbol, name or colour chosen for the administration takes the place of the program's own.
async fn icon_datei(State(a): St, Path(datei): Path<String>) -> Response {
    let Some(f) = Assets::get(&format!("icon/{datei}")).filter(|_| !datei.contains('/')) else {
        return (StatusCode::NOT_FOUND, "Nicht gefunden").into_response();
    };
    let typ = match datei.rsplit('.').next() {
        Some("webmanifest") => "application/manifest+json",
        Some("ico") => "image/x-icon",
        Some("svg") => "image/svg+xml",
        _ => "image/png",
    };
    let look = match admin_branding::load(&a.o.store).await {
        Ok(l) => l,
        // The program's own icon is better than none.
        Err(e) => {
            tracing::error!("read the look of the administration: {e}");
            Default::default()
        }
    };
    if typ == "application/manifest+json" {
        let mut manifest: Value = match serde_json::from_slice(&f.data) {
            Ok(v) => v,
            Err(e) => return failure("read the manifest", e),
        };
        if let Some(name) = &look.name {
            manifest["name"] = json!(name);
            manifest["short_name"] = json!(name);
        }
        if let Some(color) = &look.color {
            manifest["theme_color"] = json!(color);
        }
        return cached(typ, manifest.to_string().into_bytes());
    }
    if look.has_symbol {
        match admin_branding::picture(&a.o.store, admin_branding::Picture::Symbol).await {
            Ok(Some((_, data))) => return cached("image/png", data),
            Ok(None) => {}
            Err(e) => tracing::error!("read the symbol of the administration: {e}"),
        }
    }
    cached(typ, f.data.into_owned())
}

/// Always asked again: the symbol changes without a new address.
fn cached(typ: &'static str, data: Vec<u8>) -> Response {
    let mut r = data.into_response();
    let h = r.headers_mut();
    h.insert(header::CONTENT_TYPE, HeaderValue::from_static(typ));
    h.insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("max-age=0, must-revalidate"),
    );
    r
}

#[derive(Deserialize)]
struct PreviewTheme {
    color: String,
    font: String,
}

/// Stylesheet of the branding preview; made of the two values in the address alone.
async fn preview_theme_css(Query(q): Query<PreviewTheme>) -> Response {
    cached(
        "text/css; charset=utf-8",
        crate::theme::reader_css(&q.color, Some(&q.font)).into_bytes(),
    )
}

/// Colours of the administration: its own if chosen, otherwise those of the first newsletter as before.
async fn admin_theme_css(State(a): St) -> Response {
    let chosen = match admin_branding::load(&a.o.store).await {
        Ok(l) => l.color,
        Err(e) => return failure("read the look of the administration", e),
    };
    let color = match chosen {
        Some(c) => c,
        None => match a.o.store.fuer(crate::mailserver::MANDANT).customer().await {
            Ok(k) => k.color().to_string(),
            Err(e) => return failure("read newsletter", e),
        },
    };
    cached(
        "text/css; charset=utf-8",
        crate::theme::css(&color).into_bytes(),
    )
}

/// Logo and symbol of the administration, also before signing in.
async fn branding_picture(State(a): St, Path(picture): Path<String>) -> Response {
    let which = match picture.as_str() {
        "logo" => admin_branding::Picture::Logo,
        "symbol" => admin_branding::Picture::Symbol,
        _ => return (StatusCode::NOT_FOUND, "Nicht gefunden").into_response(),
    };
    match admin_branding::picture(&a.o.store, which).await {
        Ok(Some((_, data))) => cached("image/png", data),
        Ok(None) => (StatusCode::NOT_FOUND, "Nicht gefunden").into_response(),
        Err(e) => failure("read the look of the administration", e),
    }
}

/// Name, colour and which images are chosen: the sign-in page needs them before there is a session.
async fn branding_read(State(a): St) -> Response {
    match admin_branding::load(&a.o.store).await {
        Ok(l) => ok(json!(l)),
        Err(e) => failure("read the look of the administration", e),
    }
}

/// The page policy of the administration: the general one, with images also from https addresses and own fonts.
fn admin_csp() -> String {
    // The administration serves its own fonts.
    crate::web::CSP.replace(
        "img-src 'self' data:;",
        "img-src 'self' data: https:; font-src 'self';",
    )
}

async fn spa(uri: Uri) -> Response {
    if uri.path().starts_with("/admin/api/") {
        return api(StatusCode::NOT_FOUND, json!({"fehler": "nicht gefunden"}));
    }
    match Assets::get("verwaltung.html") {
        Some(f) => {
            let mut r = Html(f.data.into_owned()).into_response();
            r.headers_mut()
                .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-cache"));
            // Images of a pasted mail stay on their own https addresses; the editor shows them like the preview does.
            if let Ok(csp) = HeaderValue::from_str(&admin_csp()) {
                r.headers_mut().insert("content-security-policy", csp);
            }
            r
        }
        None => (
            StatusCode::INTERNAL_SERVER_ERROR,
            "Oberfläche fehlt (frontend/dist nicht gebaut)",
        )
            .into_response(),
    }
}

// ---------------------------------------------------------------- Gate: session, CSRF, right

/// The values of all cookies of this name, in the order of the request.
fn cookie_werte<'a>(h: &'a HeaderMap, name: &'a str) -> impl Iterator<Item = &'a str> {
    h.get_all(header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .filter_map(|p| p.trim().split_once('='))
        .filter(move |(k, _)| *k == name)
        .map(|(_, v)| v)
}

/// A cookie of the administration: unreadable for scripts, only for requests of the own site, `Secure` under https.
/// `alter` in seconds; 0 deletes it.
fn cookie(a: &App, name: &str, wert: &str, pfad: &str, alter: i64) -> Option<HeaderValue> {
    let secure = if a.o.public_url.starts_with("https://") {
        "; Secure"
    } else {
        ""
    };
    HeaderValue::from_str(&format!(
        "{name}={wert}; Path={pfad}; HttpOnly; SameSite=Strict; Max-Age={alter}{secure}"
    ))
    .ok()
}

/// Sets the session cookie; with an empty token and `alter` 0 deletes it.
fn sitzungs_cookie(a: &App, token: &str, alter: i64) -> Option<HeaderValue> {
    cookie(a, COOKIE, token, "/admin", alter)
}

/// A session cookie set before the paths became English is bound to `/verwaltung`: a live session gets it again for
/// `/admin`, and the old one is removed.
pub(crate) async fn move_former_cookie(a: &App, h: &HeaderMap) -> Vec<HeaderValue> {
    let token = cookie_token(h);
    if token.is_empty() {
        return Vec::new();
    }
    let live = matches!(
        benutzer::sitzung(&a.o.store, &token, (a.o.clock)()).await,
        Ok(Some(_))
    );
    let max_age = benutzer::sitzung_hoechstens().num_seconds();
    [
        live.then(|| sitzungs_cookie(a, &token, max_age)).flatten(),
        cookie(a, COOKIE, "", "/verwaltung", 0),
    ]
    .into_iter()
    .flatten()
    .collect()
}

/// Routes of the addresses in mails answer with `error`/`field`, also for refusals of the session checks.
fn english(
    route: axum::routing::MethodRouter<std::sync::Arc<App>>,
) -> axum::routing::MethodRouter<std::sync::Arc<App>> {
    route.layer(axum::middleware::from_fn(crate::web::english_wire_names))
}

fn cookie_token(h: &HeaderMap) -> String {
    cookie_werte(h, COOKIE)
        .next()
        .unwrap_or_default()
        .to_string()
}

fn fehler(status: StatusCode, text: &str) -> Response {
    api(status, json!({"fehler": text}))
}

/// The shared CSRF check with the admin UI's error codes (before any session check).
fn json_vom_eigenen_ursprung(a: &App, h: &HeaderMap) -> Result<(), Response> {
    crate::web::check_json_from_origin(h, &[&a.origin]).map_err(|status| {
        let code = if status == StatusCode::FORBIDDEN {
            "csrf"
        } else {
            "json"
        };
        fehler(status, code)
    })
}

/// The gate of every protected route: session (`401`), with `aendert` JSON, origin and CSRF token (`415`/`403`),
/// selected customer from the header `X-Mandant` (`403` without access), then exactly one right for it (`403`). `recht
/// = None` only for routes every signed-in person uses.
async fn tor(
    a: &App,
    h: &HeaderMap,
    aendert: bool,
    recht: Option<&str>,
) -> Result<Sitzung, Response> {
    if aendert {
        json_vom_eigenen_ursprung(a, h)?;
    }
    let mut s = match benutzer::sitzung(&a.o.store, &cookie_token(h), (a.o.clock)()).await {
        Ok(Some(s)) => s,
        Ok(None) => return Err(fehler(StatusCode::UNAUTHORIZED, "sitzung")),
        Err(e) => return Err(failure("Read session", e)),
    };
    if aendert {
        let t = h
            .get("x-csrf-token")
            .map(|v| v.as_bytes())
            .unwrap_or_default();
        if t != s.csrf.as_bytes() {
            return Err(fehler(StatusCode::FORBIDDEN, "csrf"));
        }
    }
    if let Some(wunsch) = h.get("x-mandant") {
        let m = wunsch
            .to_str()
            .ok()
            .and_then(|v| v.parse::<u64>().ok())
            .filter(|m| s.mandanten.iter().any(|(id, _)| id == m));
        let Some(m) = m else {
            return Err(api(StatusCode::FORBIDDEN, json!({"fehler": "kunde"})));
        };
        if m != s.mandant {
            let st = a.o.store.fuer(m);
            let neu = async {
                Ok::<_, StoreError>((
                    benutzer::benutzer(&st, s.benutzer.id).await?,
                    crate::permissions::access(&st, s.benutzer.id).await?,
                ))
            };
            (s.benutzer, s.zugriff) = neu.await.map_err(|e| failure("switch newsletter", e))?;
            s.rechte = s.zugriff.rights();
            s.mandant = m;
        }
    }
    if let Some(r) = recht
        && !s.zugriff.has(r)
    {
        return Err(api(
            StatusCode::FORBIDDEN,
            json!({"fehler": "recht", "recht": r}),
        ));
    }
    Ok(s)
}

macro_rules! tor {
    ($a:expr, $h:expr, $aendert:expr, $recht:expr) => {
        match tor(&$a, &$h, $aendert, $recht).await {
            Ok(s) => s,
            Err(r) => return r,
        }
    };
}

/// Sensitive changes (draft 27): only if the passkey was checked within the last 5 minutes. `text` tells the person
/// what they are to confirm for.
fn bestaetigt(a: &App, s: &Sitzung, text: &str) -> Result<(), Response> {
    if benutzer::frisch_bestaetigt(s, (a.o.clock)()) {
        return Ok(());
    }
    Err(api(
        StatusCode::FORBIDDEN,
        json!({"fehler": "bestaetigung", "text": text}),
    ))
}

macro_rules! bestaetigt {
    ($a:expr, $s:expr, $was:literal) => {
        if let Err(r) = bestaetigt(
            &$a,
            &$s,
            concat!(
                $was,
                " Das ist eine sensible Änderung. Danach wird sie gespeichert."
            ),
        ) {
            return r;
        }
    };
}

/// Prompt before a mail (`428` as long as the header is missing); returns the guard against double clicks, which
/// the action keeps after success with `.done()`.
macro_rules! mail_prompt {
    ($a:expr, $s:expr, $h:expr, $action:literal, $target:expr, $prompt:expr) => {
        match $a
            .mail_clicks
            .check(&$h, $s.benutzer.id, $s.mandant, $action, &$target, || {
                $prompt
            }) {
            Ok(k) => k,
            Err(r) => return r,
        }
    };
}

const BESTAETIGUNG_EXPORT: &str =
    "Sie laden die Empfängerliste herunter. Das sind sensible Daten. Danach startet der Download.";

/// Reads the JSON body; missing fields get default values.
fn koerper<T: serde::de::DeserializeOwned + Default>(b: &Bytes) -> Result<T, Response> {
    if b.is_empty() {
        return Ok(T::default());
    }
    serde_json::from_slice(b)
        .map_err(|_| fehler(StatusCode::BAD_REQUEST, "Die Anfrage ist ungültig."))
}

macro_rules! koerper {
    ($b:expr) => {
        match koerper(&$b) {
            Ok(v) => v,
            Err(r) => return r,
        }
    };
}

mod ai_assist;
mod assign;
mod assignments;
mod contact_delete;
mod contact_groups;
mod customers;
mod deletion_periods;
mod domains;
mod form_templates;
mod link_address;
mod list_filter;
mod mail_editor;
mod media;
mod people;
mod saved_views;
mod senders;
mod signup_mails;
mod tags;
mod templates;
mod text_edit;
mod ways;
pub(crate) use ways::{code_context, way_with_snippet};

/// Error of the database layer as a response.
fn store_fehler(was: &str, e: StoreError) -> Response {
    match e {
        StoreError::NotFound => fehler(StatusCode::NOT_FOUND, "Nicht gefunden."),
        StoreError::Expired => fehler(StatusCode::GONE, "Der Link ist abgelaufen."),
        StoreError::State(t) => fehler(StatusCode::CONFLICT, &t),
        StoreError::Forbidden(t) => fehler(StatusCode::FORBIDDEN, &t),
        e @ StoreError::Db(_) => {
            if let StoreError::Db(sqlx::Error::RowNotFound) = e {
                return fehler(StatusCode::NOT_FOUND, "Nicht gefunden.");
            }
            failure(was, e)
        }
    }
}

fn ok(v: Value) -> Response {
    api(StatusCode::OK, v)
}

async fn log(a: &App, s: &Sitzung, action: &str, object: (&str, Option<u64>), details: &str) {
    if let Err(e) = benutzer::protokollieren(
        a.o.store.pool(),
        s.mandant,
        Some(s.benutzer.id),
        "web",
        action,
        object,
        details,
        (a.o.clock)(),
    )
    .await
    {
        tracing::error!("Write audit log: {e}");
    }
}

/// The session for the page. Each newsletter names its group (`null`: none) so the switcher can sort them.
async fn sitzung_json(a: &App, s: &Sitzung) -> Value {
    let groups = newsletter_groups::of_newsletters(&a.o.store)
        .await
        .unwrap_or_default();
    json!({
        "benutzer": s.benutzer,
        "rechte": s.rechte,
        "all_contacts": s.zugriff.scope("kontakte.lesen") == Scope::All,
        "rechte_namen": benutzer::rechte_namen(Some(&s.rechte)),
        "csrf": s.csrf,
        "superadmin": s.benutzer.superadmin,
        "mandant": s.mandanten.iter().find(|(id, _)| *id == s.mandant).map(|(id, name)| json!({"id": id, "name": name})),
        "mandanten": s.mandanten.iter().map(|(id, name)| json!({"id": id, "name": name, "group": groups.get(id).map(|(_, g)| g)})).collect::<Vec<_>>(),
        "paused": s.paused,
        "operator": s.operator,
    })
}

/// Response if a mail is to go out but no mail server is set up yet.
fn kein_mailserver() -> Response {
    fehler(StatusCode::CONFLICT, versand::KEIN_MAILSERVER)
}

/// Default mail server or the finished error response.
macro_rules! standard_ms {
    ($a:expr, $mandant:expr) => {
        match $a.o.store.mailserver_standard($mandant).await {
            Ok(Some(m)) => m,
            Ok(None) => return kein_mailserver(),
            Err(e) => return failure("Read mail server", e),
        }
    };
}

// ---------------------------------------------------------------- Sign-in

async fn sitzung(State(a): St, h: HeaderMap) -> Response {
    let s = tor!(a, h, false, None);
    ok(sitzung_json(&a, &s).await)
}

/// Same answer for every failed sign-in; the reason is only in the log.
pub(crate) const ABGELEHNT: &str =
    "Anmeldung fehlgeschlagen. Bitte Passkey prüfen oder einen Link per E-Mail anfordern.";

pub(crate) enum Anmeldefehler {
    Abgelehnt,
    /// After too many failed attempts; `konto`: the account is locked, not the address.
    Gesperrt {
        bis: DateTime<Utc>,
        konto: bool,
    },
    /// Password correct, but with rights over all customers the second factor is missing.
    NurZweiteStufe,
    /// The mail code could not be sent.
    KeinCode,
    ZuVieleCodes,
    Store(StoreError),
}

impl Anmeldefehler {
    /// Status and text to the outside, for the administration as for the assistant's sign-in page. `falsch` is the
    /// sentence for `Abgelehnt` (it depends on the way); a database error comes back as `Err`.
    pub(crate) fn antwort(self, falsch: &str) -> Result<(StatusCode, String), StoreError> {
        let (status, text) = match self {
            Self::Abgelehnt => (StatusCode::UNAUTHORIZED, falsch),
            Self::Gesperrt { bis, .. } => {
                // Rounded up to the full minute: at the named time it really works again.
                let bis = german_time(bis + chrono::Duration::seconds(59)).format("%H:%M");
                return Ok((
                    StatusCode::TOO_MANY_REQUESTS,
                    format!("Zu viele Versuche. Die Anmeldung ist bis {bis} Uhr gesperrt."),
                ));
            }
            Self::NurZweiteStufe => (StatusCode::FORBIDDEN, zugang::NUR_ZWEITE_STUFE),
            Self::KeinCode => (StatusCode::SERVICE_UNAVAILABLE, zugang::KEIN_CODE),
            Self::ZuVieleCodes => (StatusCode::TOO_MANY_REQUESTS, zugang::ZU_VIELE_CODES),
            Self::Store(e) => return Err(e),
        };
        Ok((status, text.to_string()))
    }
}

fn adress_schluessel(ip: &str) -> String {
    format!("adresse:{}", limit_key(ip))
}

/// Sign-in by passkey with lockout after failed attempts; for the administration and the OAuth sign-in.
pub(crate) async fn passkey_anmelden(
    a: &App,
    rp: &crate::passkey::Rp,
    ip: &str,
    cred: &Value,
) -> Result<u64, Anmeldefehler> {
    let now = (a.o.clock)();
    let adresse = adress_schluessel(ip);
    if let Some(bis) = a.lockouts.locked_until(&adresse, now) {
        return Err(Anmeldefehler::Gesperrt { bis, konto: false });
    }
    let besitzer = crate::passkey::besitzer(&a.o.store, cred)
        .await
        .map_err(Anmeldefehler::Store)?;
    let konto = besitzer.map(|id| (id, format!("konto:{id}")));
    if let Some((_, k)) = &konto
        && let Some(bis) = a.lockouts.locked_until(k, now)
    {
        return Err(Anmeldefehler::Gesperrt { bis, konto: true });
    }
    match crate::passkey::anmeldung_pruefen(&a.o.store, rp, cred, now).await {
        Ok(uid) => Ok(uid),
        Err(crate::passkey::Fehler::Store(e)) => Err(Anmeldefehler::Store(e)),
        Err(crate::passkey::Fehler::Abgelehnt(grund)) => {
            tracing::info!(event = "signin.rejected", reason = %grund);
            let konto = konto.as_ref().map(|(_, k)| k.as_str());
            Err(fehlschlag(a, &adresse, konto, besitzer, "Passkey").await)
        }
    }
}

/// Counts a failed attempt for the address and the account; `user_id`: whom the lockout message concerns.
async fn fehlschlag(
    a: &App,
    adresse: &str,
    konto: Option<&str>,
    user_id: Option<u64>,
    weg: &str,
) -> Anmeldefehler {
    let now = (a.o.clock)();
    // A known person: the customers see the attempt (the way, never the address). Unknown ones belong to nobody.
    if let Some(id) = user_id
        && let Err(e) =
            benutzer::log_login(&a.o.store, id, None, "anmeldung.fehlgeschlagen", weg, now).await
    {
        tracing::error!("Record failed attempt: {e}");
    }
    let adresse_zu = a
        .lockouts
        .record_failure(adresse, crate::lockout::ADDRESS, now);
    if let Some(k) = konto
        && let Some(bis) = a.lockouts.record_failure(k, crate::lockout::ACCOUNT, now)
    {
        if let Some(id) = user_id {
            konto_sperre_melden(a, id).await;
        }
        return Anmeldefehler::Gesperrt { bis, konto: true };
    }
    match adresse_zu {
        Some(bis) => Anmeldefehler::Gesperrt { bis, konto: false },
        None => Anmeldefehler::Abgelehnt,
    }
}

/// Tells everyone who manages users that an account is locked after many failed attempts.
async fn konto_sperre_melden(a: &App, user_id: u64) {
    tracing::warn!(event = "signin.account_locked", user_id);
    let melden = async {
        let m = benutzer::konto_mandant(a.o.store.pool(), user_id).await?;
        let st = a.o.store.fuer(m);
        let wer = benutzer::benutzer(&st, user_id).await?.name;
        let mut an = Vec::new();
        for id in benutzer::verwalter_ids(&st).await? {
            an.push(benutzer::benutzer(&st, id).await?.email);
        }
        Ok::<_, StoreError>((wer, an))
    };
    let (wer, an) = match melden.await {
        Ok(x) => x,
        Err(e) => return tracing::error!("Account lock notice: {e}"),
    };
    let Some(ms) = konto_mailserver(a, user_id).await else {
        return;
    };
    for to in an {
        let sender = &ms.absender_name;
        let mail = crate::mailer::Mail {
            to,
            subject: format!("Anmeldung gesperrt: {wer} ({sender})"),
            body: format!(
                "Guten Tag,\n\nfür den Zugang von {wer} zur Newsletter-Verwaltung gab es sehr viele \
                 gescheiterte Anmeldungen. Die Anmeldung ist deshalb für 60 Minuten gesperrt.\n\n\
                 Die Sperre endet von selbst. Wenn {wer} dringend hinein muss, hilft „Link per E-Mail \
                 anfordern“ auf der Anmeldeseite. Ist ein Gerät verloren gegangen, sperren Sie den Zugang \
                 in der Verwaltung.\n\nFreundliche Grüße\n{sender}\n"
            ),
            headers: vec![],
            html: None,
            inline: vec![],
        };
        a.outbox.send("Account lock notice", ms.clone(), mail);
    }
}

/// Response of the administration to a failed sign-in; for a lockout with its end for the UI.
fn anmeldefehler(e: Anmeldefehler, falsch: &str) -> Response {
    let sperre = match e {
        Anmeldefehler::Gesperrt { bis, konto } => Some((bis, konto)),
        _ => None,
    };
    let (status, text) = match e.antwort(falsch) {
        Ok(a) => a,
        Err(e) => return failure("Sign in", e),
    };
    let mut j = json!({"fehler": text});
    if let Some((bis, konto)) = sperre {
        j["gesperrt_bis"] = json!(bis.to_rfc3339_opts(SecondsFormat::Secs, true));
        j["konto"] = json!(konto);
    }
    api(status, j)
}

/// Passkey settings, or `503` if the public address yields no RP ID.
fn rp(a: &App) -> Result<&crate::passkey::Rp, Response> {
    a.o.passkey.as_ref().ok_or_else(|| {
        api(
            StatusCode::SERVICE_UNAVAILABLE,
            json!({"fehler": "Die Anmeldung mit Passkey ist auf diesem Server nicht eingerichtet. \
                    Bitte die Verwaltung des Servers fragen (öffentliche Adresse mit https).",
                   "passkeys": "aus"}),
        )
    })
}

macro_rules! rp {
    ($a:expr) => {
        match rp(&$a) {
            Ok(r) => r,
            Err(r) => return r,
        }
    };
}

/// Sign-in requests without a session: own origin, JSON, at most 10 per minute and IP.
fn anmeldetor(a: &App, peer: SocketAddr, h: &HeaderMap, wofuer: &str) -> Result<String, Response> {
    json_vom_eigenen_ursprung(a, h)?;
    let now = (a.o.clock)();
    let ip = client_ip(h, peer, &a.o.installation.proxys());
    // The passkey offer runs on every page load, shared by everyone behind one connection.
    let limit = if wofuer == "anmelden-autofill" {
        60
    } else {
        10
    };
    if !a.allow_n(
        &format!("{wofuer}:{}", limit_key(&ip)),
        limit,
        chrono::Duration::minutes(1),
        now,
    ) {
        return Err(fehler(
            StatusCode::TOO_MANY_REQUESTS,
            "Zu viele Versuche. Bitte in einer Minute noch einmal versuchen.",
        ));
    }
    Ok(ip)
}

macro_rules! anmeldetor {
    ($a:expr, $peer:expr, $h:expr, $wofuer:expr) => {
        match anmeldetor(&$a, $peer, &$h, $wofuer) {
            Ok(ip) => ip,
            Err(r) => return r,
        }
    };
}

pub(crate) mod zugang;

/// New session with cookie as the response.
async fn mit_sitzung(a: &App, uid: u64, ip: &str, h: &HeaderMap) -> Response {
    let now = (a.o.clock)();
    let (token, _) = match benutzer::sitzung_anlegen(&a.o.store, uid, ip, now).await {
        Ok(t) => t,
        Err(e) => return failure("Create session", e),
    };
    let kennung = h
        .get(header::USER_AGENT)
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default();
    let geraet = benutzer::geraet_aus(kennung);
    if let Err(e) = benutzer::sitzung_geraet(&a.o.store, &token, geraet).await {
        return failure("Remember device of session", e);
    }
    let was = format!("Gerät: {geraet}");
    if let Err(e) =
        benutzer::log_login(&a.o.store, uid, Some(uid), "anmeldung.erfolg", &was, now).await
    {
        return failure("Record sign-in", e);
    }
    let s = match benutzer::sitzung(&a.o.store, &token, now).await {
        Ok(Some(s)) => s,
        Ok(None) => return fehler(StatusCode::UNAUTHORIZED, "sitzung"),
        Err(e) => return failure("Read session", e),
    };
    let mut r = ok(sitzung_json(a, &s).await);
    // With an expiry time instead of a pure session cookie: the sign-in survives closing the browser (also of the PWA
    // on the iPhone). The maximum session duration applies on the server regardless.
    let alter = benutzer::sitzung_hoechstens().num_seconds();
    if let Some(v) = sitzungs_cookie(a, &token, alter) {
        r.headers_mut().insert(header::SET_COOKIE, v);
    }
    r
}

#[derive(serde::Deserialize)]
struct PasskeyOptionsQuery {
    #[serde(default)]
    autofill: bool,
}

async fn passkey_optionen(
    State(a): St,
    Query(query): Query<PasskeyOptionsQuery>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    h: HeaderMap,
) -> Response {
    let rp = rp!(a);
    // Its own budget: the offer is requested on every page load and must not use up the button's attempts.
    let bucket = if query.autofill {
        "anmelden-autofill"
    } else {
        "anmelden-optionen"
    };
    let ip = anmeldetor!(a, peer, h, bucket);
    if let Some(bis) = a
        .lockouts
        .locked_until(&adress_schluessel(&ip), (a.o.clock)())
    {
        return anmeldefehler(Anmeldefehler::Gesperrt { bis, konto: false }, ABGELEHNT);
    }
    match crate::passkey::anmeldung_beginnen(&a.o.store, rp, (a.o.clock)()).await {
        Ok(o) => ok(o),
        Err(e) => failure("Begin passkey sign-in", e),
    }
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Anmeldung {
    credential: Value,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Bestaetigungseingabe {
    credential: Value,
    passwort: String,
    code: String,
}

async fn anmelden(
    State(a): St,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    h: HeaderMap,
    body: Bytes,
) -> Response {
    let rp = rp!(a);
    let ip = anmeldetor!(a, peer, h, "anmelden");
    let b: Anmeldung = koerper!(body);
    match passkey_anmelden(&a, rp, &ip, &b.credential).await {
        Ok(uid) => mit_sitzung(&a, uid, &ip, &h).await,
        Err(e) => anmeldefehler(e, ABGELEHNT),
    }
}

async fn abmelden(State(a): St, h: HeaderMap) -> Response {
    let s = tor!(a, h, true, None);
    if let Err(e) = benutzer::sitzung_beenden(&a.o.store, &cookie_token(&h)).await {
        return failure("Sign out", e);
    }
    log_login_event(&a, &s, "anmeldung.abgemeldet").await;
    let mut r = ok(json!({"ergebnis": "abgemeldet"}));
    if let Some(v) = sitzungs_cookie(&a, "", 0) {
        r.headers_mut().insert(header::SET_COOKIE, v);
    }
    r
}

/// What a setup link is sent for.
#[derive(Clone, Copy)]
pub(crate) enum LinkArt {
    /// New access from the UI.
    Einladung,
    /// The administration resets an access that is set up; the old one goes when the link is used.
    Reset,
    /// The person requested it themselves on the sign-in page.
    Wiederherstellung,
}

/// Subject of a link mail; the prompt before sending names it, too.
fn link_betreff(sender: &str, art: LinkArt) -> String {
    match art {
        LinkArt::Einladung => zugang_betreff(sender),
        LinkArt::Reset => format!("Neuer Zugangslink für die Newsletter-Verwaltung von {sender}"),
        LinkArt::Wiederherstellung => {
            format!("Zugang zur Newsletter-Verwaltung von {sender}")
        }
    }
}

/// The usual invitation, as it goes out while nobody changed it under "Mails an Leser".
pub(crate) fn invitation_mail(
    sender: &str,
    accent: &str,
    to: &str,
    link: &str,
) -> crate::mailer::Mail {
    link_mail(sender, accent, to, link, LinkArt::Einladung)
}

/// The mail for a setup link of this customer: an invitation in its own words where somebody published some.
pub(crate) async fn setup_mail(
    st: &crate::store::Store,
    sender: &str,
    to: &str,
    link: &str,
    art: LinkArt,
) -> crate::mailer::Mail {
    use crate::signup_mails::{Kind, TeamValues, team};
    if matches!(art, LinkArt::Einladung) {
        let values = TeamValues::invitation(link, &stunden_text(benutzer::einladung_ttl()));
        if let Some(mail) = team::own_mail(st, Kind::Invitation, None, sender, values, to).await {
            return mail;
        }
    }
    link_mail(sender, &accent_of(st).await, to, link, art)
}

/// Subject of that mail, for the prompt before sending.
async fn setup_subject(st: &crate::store::Store, sender: &str, art: LinkArt) -> String {
    setup_mail(st, sender, "", "", art).await.subject
}

pub(crate) fn link_mail(
    sender: &str,
    accent: &str,
    to: &str,
    link: &str,
    art: LinkArt,
) -> crate::mailer::Mail {
    let betreff = link_betreff(sender, art);
    let (einleitung, dauer) = match art {
        LinkArt::Einladung => (
            "für Sie wurde ein Zugang zur Newsletter-Verwaltung angelegt. Über diesen Link wählen Sie, wie Sie \
             sich künftig anmelden: mit einem Passwort oder mit einem Passkey (Fingerabdruck, \
             Gesichtserkennung oder Geräte-PIN):",
            "48 Stunden",
        ),
        LinkArt::Reset => (
            "die Verwaltung setzt Ihren Zugang zurück. Über diesen Link richten Sie ein neues Passwort oder einen \
             neuen Passkey ein. Bis dahin gilt der alte Zugang, danach nicht mehr:",
            "48 Stunden",
        ),
        LinkArt::Wiederherstellung => (
            "Sie (oder jemand mit Ihrer Adresse) haben „Passwort vergessen“ gewählt oder keinen Passkey zur \
             Hand. Über diesen Link richten Sie die Anmeldung neu ein:",
            "60 Minuten",
        ),
    };
    let ignore = match art {
        LinkArt::Einladung => crate::admin_mail::INVITATION_UNEXPECTED,
        _ => {
            "Wenn Sie nichts angefordert haben, können Sie diese E-Mail ignorieren; Ihre Anmeldung bleibt dann, \
              wie sie ist."
        }
    };
    crate::mailer::Mail {
        to: to.to_string(),
        subject: betreff,
        body: format!(
            "Guten Tag,\n\n{einleitung}\n{link}\n\n\
             Der Link ist {dauer} gültig und nur einmal verwendbar. {ignore}\n\n\
             Freundliche Grüße\n{sender}\n"
        ),
        headers: vec![],
        // Only the invitation is designed so far; the others follow once the draft is approved.
        html: matches!(art, LinkArt::Einladung)
            .then(|| crate::admin_mail::invitation(sender, accent, link, dauer)),
        inline: vec![],
    }
}

/// Mail server for mails about the account (see [`benutzer::konto_mandant`]); if the customer has none, that of the
/// first.
async fn konto_mailserver(a: &App, user_id: u64) -> Option<crate::mailserver::Mailserver> {
    let m = benutzer::konto_mandant(a.o.store.pool(), user_id)
        .await
        .unwrap_or(MANDANT);
    match a.standard_mailserver("Account mail", m).await {
        Some(ms) => Some(ms),
        None if m != MANDANT => a.standard_mailserver("Account mail", MANDANT).await,
        None => None,
    }
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct NurEmail {
    email: String,
    /// For which newsletter (ID); without a value the standard one.
    newsletter: Option<u64>,
    /// Adding a recipient: lift the block of a deleted address first.
    #[serde(default)]
    unblock: bool,
}

/// „Passwort vergessen“ or no passkey at hand: recovery link by mail; always answers the same.
async fn link_anfordern(
    State(a): St,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    h: HeaderMap,
    body: Bytes,
) -> Response {
    if let Err(r) = json_vom_eigenen_ursprung(&a, &h) {
        return r;
    }
    let gleich = || ok(json!({"ergebnis": "gesendet"}));
    let now = (a.o.clock)();
    let ip = client_ip(&h, peer, &a.o.installation.proxys());
    if !a.allow(&format!("link:{}", limit_key(&ip)), now) {
        return gleich();
    }
    // Independent of the address, so the error says nothing about who has an account.
    if !a.allow_mails(None, &limit_key(&ip), 1, now) {
        return fehler(
            StatusCode::TOO_MANY_REQUESTS,
            "Gerade gehen zu viele Mails hinaus. Bitte in einer Stunde noch einmal versuchen.",
        );
    }
    let b: NurEmail = koerper!(body);
    match benutzer::link_anfordern(&a.o.store, &b.email, &ip, now).await {
        Ok(Some((u, token))) => {
            let link = links::setup_link(&a.o.public_url, &token);
            if let Some(ms) = konto_mailserver(&a, u.id).await {
                let mail = link_mail(
                    &ms.absender_name,
                    crate::customer::DEFAULT_COLOR,
                    &u.email,
                    &link,
                    LinkArt::Wiederherstellung,
                );
                a.outbox.send("Sign-in link", ms, mail);
            }
        }
        Ok(None) => {}
        Err(e) => tracing::error!("Recovery link: {e}"),
    }
    gleich()
}

#[derive(Deserialize)]
struct TokenParam {
    #[serde(default)]
    token: String,
}

fn link_ungueltig(e: StoreError) -> Response {
    match e {
        StoreError::NotFound => fehler(StatusCode::NOT_FOUND, "Der Link ist nicht gültig."),
        e => store_fehler("Check link", e),
    }
}

/// Checks a setup link (without consuming it) and names whom it is for.
async fn einrichten_pruefen(State(a): St, Query(q): Query<TokenParam>) -> Response {
    let now = (a.o.clock)();
    let (lid, u) = match benutzer::link_pruefen(&a.o.store, &q.token, now).await {
        Ok(x) => x,
        Err(e) => return link_ungueltig(e),
    };
    let (ende, replaces_access) = match benutzer::link_info(&a.o.store, lid).await {
        Ok(t) => t,
        Err(e) => return failure("Read link", e),
    };
    let mandant = benutzer::konto_mandant(a.o.store.pool(), u.id)
        .await
        .unwrap_or(MANDANT);
    let z = match crate::anmeldung::zugang(&a.o.store, u.id).await {
        Ok(z) => z,
        Err(e) => return failure("Read access", e),
    };
    let zweistufig = z.as_ref().is_some_and(|z| z.zweistufig);
    ok(json!({
        "ergebnis": "gueltig",
        "zweistufig": zweistufig,
        "passwort_erlaubt": zweistufig || !z.as_ref().is_some_and(|z| z.superadmin),
        "hat_passwort": z.is_some_and(|z| z.passwort_hash.is_some()),
        "name": u.name,
        "email": u.email,
        "eingerichtet": u.eingerichtet,
        "replaces_access": replaces_access,
        "passkeys": a.o.passkey.is_some(),
        "absender": a.absender_name(mandant).await,
        // Rounded up: „noch 1 Minute“ as long as the link is valid.
        "noch_minuten": ((ende - millis(now)).num_seconds() + 59) / 60,
    }))
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Einrichtung {
    token: String,
    code: String,
    name: String,
    credential: Value,
}

async fn einrichten_optionen(
    State(a): St,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    h: HeaderMap,
    body: Bytes,
) -> Response {
    let rp = rp!(a);
    let _ip = anmeldetor!(a, peer, h, "einrichten-optionen");
    let b: Einrichtung = koerper!(body);
    let now = (a.o.clock)();
    let (lid, u) = match benutzer::link_pruefen(&a.o.store, &b.token, now).await {
        Ok(x) => x,
        Err(e) => return link_ungueltig(e),
    };
    match crate::passkey::registrierung_beginnen(&a.o.store, rp, u.id, Some(lid), now).await {
        Ok(o) => ok(o),
        Err(e) => store_fehler("Begin passkey setup", e),
    }
}

async fn einrichten(
    State(a): St,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    h: HeaderMap,
    body: Bytes,
) -> Response {
    let rp = rp!(a);
    let ip = anmeldetor!(a, peer, h, "einrichten");
    let b: Einrichtung = koerper!(body);
    let now = (a.o.clock)();
    let (lid, u) = match benutzer::link_pruefen(&a.o.store, &b.token, now).await {
        Ok(x) => x,
        Err(e) => return link_ungueltig(e),
    };
    let neu = match crate::passkey::registrierung_pruefen(
        &a.o.store,
        rp,
        u.id,
        Some(lid),
        &b.credential,
        now,
    )
    .await
    {
        Ok(n) => n,
        Err(crate::passkey::Fehler::Abgelehnt(grund)) => {
            tracing::info!(event = "admin.setup.rejected", reason = %grund);
            return fehler(
                StatusCode::BAD_REQUEST,
                "Der Passkey konnte nicht eingerichtet werden. Bitte noch einmal versuchen.",
            );
        }
        Err(crate::passkey::Fehler::Store(e)) => return failure("Check passkey", e),
    };
    if let Err(r) = zugang::zweite_stufe_fuer_link(&a, &ip, u.id, &b.code).await {
        return r;
    }
    match benutzer::einrichten(&a.o.store, &b.token, &neu, &b.name, now).await {
        Ok(uid) => mit_sitzung(&a, uid, &ip, &h).await,
        Err(StoreError::State(t)) => fehler(StatusCode::UNPROCESSABLE_ENTITY, &t),
        Err(e) => link_ungueltig(e),
    }
}

// ---------------------------------------------------------------- Account: own passkeys

async fn konto_passkeys(State(a): St, h: HeaderMap) -> Response {
    let s = tor!(a, h, false, None);
    match crate::passkey::liste(&a.o.store, s.benutzer.id).await {
        Ok(l) => ok(json!({"passkeys": l})),
        Err(e) => failure("Read passkeys", e),
    }
}

async fn konto_passkey_optionen(State(a): St, h: HeaderMap) -> Response {
    let s = tor!(a, h, true, None);
    bestaetigt!(a, s, "Sie fügen einen Passkey hinzu.");
    let rp = rp!(a);
    match crate::passkey::registrierung_beginnen(&a.o.store, rp, s.benutzer.id, None, (a.o.clock)())
        .await
    {
        Ok(o) => ok(o),
        Err(e) => failure("Begin passkey creation", e),
    }
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct NeuerPasskey {
    name: String,
    credential: Value,
}

async fn konto_passkey_anlegen(State(a): St, h: HeaderMap, body: Bytes) -> Response {
    let s = tor!(a, h, true, None);
    bestaetigt!(a, s, "Sie fügen einen Passkey hinzu.");
    let rp = rp!(a);
    let b: NeuerPasskey = koerper!(body);
    let now = (a.o.clock)();
    let neu = match crate::passkey::registrierung_pruefen(
        &a.o.store,
        rp,
        s.benutzer.id,
        None,
        &b.credential,
        now,
    )
    .await
    {
        Ok(n) => n,
        Err(crate::passkey::Fehler::Abgelehnt(grund)) => {
            tracing::info!(event = "admin.passkey.rejected", reason = %grund);
            return fehler(
                StatusCode::BAD_REQUEST,
                "Der Passkey konnte nicht angelegt werden. Bitte noch einmal versuchen.",
            );
        }
        Err(crate::passkey::Fehler::Store(e)) => return failure("Check passkey", e),
    };
    match crate::passkey::hinzufuegen(&a.o.store, &neu, &b.name, now).await {
        Ok(id) => ok(json!({"id": id})),
        Err(StoreError::State(t)) => fehler(StatusCode::UNPROCESSABLE_ENTITY, &t),
        Err(e) => store_fehler("Save passkey", e),
    }
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct NurName {
    name: String,
}

async fn konto_passkey_name(
    State(a): St,
    h: HeaderMap,
    Path(id): Path<u64>,
    body: Bytes,
) -> Response {
    let s = tor!(a, h, true, None);
    let b: NurName = koerper!(body);
    match crate::passkey::umbenennen(&a.o.store, s.benutzer.id, id, &b.name, (a.o.clock)()).await {
        Ok(()) => ok(json!({"ergebnis": "umbenannt"})),
        Err(StoreError::State(t)) => fehler(StatusCode::UNPROCESSABLE_ENTITY, &t),
        Err(e) => store_fehler("Rename passkey", e),
    }
}

async fn konto_passkey_entfernen(State(a): St, h: HeaderMap, Path(id): Path<u64>) -> Response {
    let s = tor!(a, h, true, None);
    bestaetigt!(a, s, "Sie entfernen einen Passkey.");
    match crate::passkey::entfernen(&a.o.store, s.benutzer.id, id, (a.o.clock)()).await {
        Ok(()) => ok(json!({"ergebnis": "entfernt"})),
        Err(e) => store_fehler("Remove passkey", e),
    }
}

// ---------------------------------------------------------------- Account: name, sign-in address, devices

async fn konto_name(State(a): St, h: HeaderMap, body: Bytes) -> Response {
    let s = tor!(a, h, true, None);
    let b: NurName = koerper!(body);
    match benutzer::name_setzen(&a.o.store, s.benutzer.id, &b.name, (a.o.clock)()).await {
        Ok(()) => ok(json!({"ergebnis": "gespeichert"})),
        Err(StoreError::State(t)) => fehler(StatusCode::UNPROCESSABLE_ENTITY, &t),
        Err(e) => store_fehler("Save name", e),
    }
}

/// Record a new sign-in address; it only counts after the click on the link to it. Also answers „gesendet“ for an
/// address that is already taken.
async fn konto_adresse(State(a): St, h: HeaderMap, body: Bytes) -> Response {
    let s = tor!(a, h, true, None);
    bestaetigt!(a, s, "Sie ändern Ihre Anmelde-Adresse.");
    let b: NurEmail = koerper!(body);
    let Some(email) = crate::web::normalize_email(&b.email) else {
        return fehler(
            StatusCode::UNPROCESSABLE_ENTITY,
            "Bitte eine gültige E-Mail-Adresse eingeben.",
        );
    };
    // One's own address: no mail, so no prompt either.
    if crate::store::norm_key(&email) == crate::store::norm_key(&s.benutzer.email) {
        return fehler(
            StatusCode::UNPROCESSABLE_ENTITY,
            "Das ist schon Ihre Adresse.",
        );
    }
    let now = (a.o.clock)();
    let Some(ms) = konto_mailserver(&a, s.benutzer.id).await else {
        return kein_mailserver();
    };
    let klick = mail_prompt!(
        a,
        s,
        h,
        "anmelde-adresse",
        email,
        MailPrompt {
            kind: "Bestätigungs-Mail",
            content: "Ein Link, mit dem Sie bestätigen, dass die neue Adresse künftig zur Anmeldung gilt."
                .into(),
            to: email.clone(),
            subject: anmeldeadresse_betreff(&ms.absender_name),
            sender: MailPrompt::sender_of(&ms),
            valid_for: Some("60 Minuten".into()),
            note: Some(format!(
                "Bis Sie den Link anklicken, gilt weiter {}. Danach geht ein Hinweis an diese bisherige Adresse.",
                s.benutzer.email
            )),
            button: "Bestätigungs-Mail senden",
        }
    );
    if !a.allow_n(
        &format!("anmeldeadresse:{}", s.benutzer.id),
        5,
        chrono::Duration::hours(1),
        now,
    ) {
        return fehler(
            StatusCode::TOO_MANY_REQUESTS,
            "Zu viele Versuche. Bitte in einer Stunde noch einmal versuchen.",
        );
    }
    match benutzer::adresswechsel_anfordern(&a.o.store, s.benutzer.id, &email, now).await {
        Ok(Some(token)) => {
            let link = links::sign_in_address_link(&a.o.public_url, &token);
            let (name, sender) = (&s.benutzer.name, ms.absender_name.clone());
            let mail = crate::mailer::Mail {
                to: email,
                subject: anmeldeadresse_betreff(&sender),
                body: format!(
                    "Guten Tag {name},\n\nfür Ihren Zugang zur Newsletter-Verwaltung soll künftig diese \
                     Adresse gelten. Bitte bestätigen Sie das über diesen Link:\n{link}\n\n\
                     Der Link ist 60 Minuten gültig und nur einmal verwendbar. Bis dahin bleibt alles beim \
                     Alten. Wenn Sie nichts geändert haben, können Sie diese E-Mail ignorieren.\n\n\
                     Freundliche Grüße\n{sender}\n"
                ),
                headers: vec![],
                html: None,
                inline: vec![],
            };
            klick.done();
            a.outbox.send("Mail to the new sign-in address", ms, mail);
        }
        Ok(None) => {}
        Err(StoreError::State(t)) => return fehler(StatusCode::UNPROCESSABLE_ENTITY, &t),
        Err(e) => return store_fehler("Note sign-in address", e),
    }
    ok(json!({"ergebnis": "gesendet"}))
}

fn anmeldeadresse_betreff(sender: &str) -> String {
    format!("Bitte bestätigen: Ihre neue Anmelde-Adresse ({sender})")
}

fn address_changed_subject(sender: &str) -> String {
    format!("Ihre Anmelde-Adresse wurde geändert ({sender})")
}

/// The notice to the old address after a change, by the person or by the administration.
pub(crate) fn address_changed_mail(sender: &str, to: &str, new: &str) -> crate::mailer::Mail {
    crate::mailer::Mail {
        to: to.to_string(),
        subject: address_changed_subject(sender),
        body: format!(
            "Guten Tag,\n\nfür Ihren Zugang zur Newsletter-Verwaltung gilt ab jetzt die Adresse \
             {new}.\n\nWenn Sie das nicht waren, melden Sie sich bitte sofort bei Ihrer \
             Verwaltung.\n\nFreundliche Grüße\n{sender}\n"
        ),
        headers: vec![],
        html: None,
        inline: vec![],
    }
}

/// Shows which address the link confirms (changes nothing: mail scanners open links).
async fn adresse_pruefen(State(a): St, Query(q): Query<TokenParam>) -> Response {
    match benutzer::adresswechsel_pruefen(&a.o.store, &q.token, (a.o.clock)()).await {
        Ok(email) => ok(json!({"email": email})),
        Err(e) => link_ungueltig(e),
    }
}

async fn adresse_bestaetigen(
    State(a): St,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    h: HeaderMap,
    body: Bytes,
) -> Response {
    let _ip = anmeldetor!(a, peer, h, "anmeldeadresse");
    let b: Einrichtung = koerper!(body);
    let (uid, alt, neu) =
        match benutzer::adresswechsel_bestaetigen(&a.o.store, &b.token, (a.o.clock)()).await {
            Ok(x) => x,
            Err(StoreError::State(t)) => return fehler(StatusCode::CONFLICT, &t),
            Err(e) => return link_ungueltig(e),
        };
    if let Some(ms) = konto_mailserver(&a, uid).await {
        let sender = ms.absender_name.clone();
        let mail = address_changed_mail(&sender, &alt, &neu);
        a.outbox.send("Notice to the old sign-in address", ms, mail);
    }
    ok(json!({"ergebnis": "geaendert", "email": neu}))
}

async fn konto_sitzungen(State(a): St, h: HeaderMap) -> Response {
    let s = tor!(a, h, false, None);
    let (uid, now) = (s.benutzer.id, (a.o.clock)());
    let read = async {
        Ok::<_, StoreError>((
            benutzer::angemeldete_geraete(&a.o.store, uid, s.id, now).await?,
            crate::anmeldung::connected_assistants(&a.o.store, uid, now).await?,
        ))
    };
    match read.await {
        Ok((l, assistants)) => ok(json!({"sitzungen": l, "assistants": assistants})),
        Err(e) => failure("Read sessions", e),
    }
}

/// Writes the event of the own login (sign-out) for the customers of the person; a failure is only logged.
async fn log_login_event(a: &App, s: &Sitzung, action: &str) {
    let now = (a.o.clock)();
    let uid = s.benutzer.id;
    if let Err(e) = benutzer::log_login(&a.o.store, uid, Some(uid), action, "", now).await {
        tracing::error!("Record sign-in: {e}");
    }
}

async fn konto_sitzung_abmelden(State(a): St, h: HeaderMap, Path(id): Path<u64>) -> Response {
    let s = tor!(a, h, true, None);
    match benutzer::geraet_abmelden(&a.o.store, s.benutzer.id, id).await {
        Ok(()) => {
            log_login_event(&a, &s, "anmeldung.sitzung_beendet").await;
            ok(json!({"ergebnis": "abgemeldet"}))
        }
        Err(e) => store_fehler("Sign out device", e),
    }
}

async fn konto_andere_abmelden(State(a): St, h: HeaderMap) -> Response {
    let s = tor!(a, h, true, None);
    match benutzer::andere_abmelden(&a.o.store, s.benutzer.id, s.id, (a.o.clock)()).await {
        Ok(()) => {
            log_login_event(&a, &s, "anmeldung.andere_beendet").await;
            ok(json!({"ergebnis": "abgemeldet"}))
        }
        Err(e) => failure("Sign out devices", e),
    }
}

// ---------------------------------------------------------------- Renewed confirmation

/// Is the last passkey check still sufficient? (Before the download, which no dialog can intercept.)
async fn bestaetigung_stand(State(a): St, h: HeaderMap) -> Response {
    let s = tor!(a, h, false, None);
    match bestaetigt(&a, &s, BESTAETIGUNG_EXPORT) {
        Ok(()) => ok(json!({"ergebnis": "bestaetigt"})),
        Err(r) => r,
    }
}

async fn bestaetigung_optionen(State(a): St, h: HeaderMap) -> Response {
    let s = tor!(a, h, true, None);
    let rp = rp!(a);
    match crate::passkey::bestaetigung_beginnen(&a.o.store, rp, s.benutzer.id, (a.o.clock)()).await
    {
        Ok(o) => ok(o),
        Err(e) => failure("Begin confirmation", e),
    }
}

async fn bestaetigen(
    State(a): St,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    h: HeaderMap,
    body: Bytes,
) -> Response {
    let s = tor!(a, h, true, None);
    let b: Bestaetigungseingabe = koerper!(body);
    let now = (a.o.clock)();
    if !a.allow_n(
        &format!("bestaetigen:{}", s.benutzer.id),
        10,
        chrono::Duration::minutes(1),
        now,
    ) {
        return fehler(
            StatusCode::TOO_MANY_REQUESTS,
            "Zu viele Versuche. Bitte in einer Minute noch einmal versuchen.",
        );
    }
    if !b.passwort.is_empty() {
        let ip = client_ip(&h, peer, &a.o.installation.proxys());
        if let Err(r) = zugang::bestaetigen_mit_passwort(&a, &ip, &s, &b.passwort, &b.code).await {
            return r;
        }
        return match benutzer::sitzung_bestaetigen(&a.o.store, s.id, now).await {
            Ok(()) => ok(json!({"ergebnis": "bestaetigt"})),
            Err(e) => failure("Save confirmation", e),
        };
    }
    let rp = rp!(a);
    match crate::passkey::bestaetigung_pruefen(&a.o.store, rp, s.benutzer.id, &b.credential, now)
        .await
    {
        Ok(()) => match benutzer::sitzung_bestaetigen(&a.o.store, s.id, now).await {
            Ok(()) => ok(json!({"ergebnis": "bestaetigt"})),
            Err(e) => failure("Save confirmation", e),
        },
        // Not 401: the session stays valid.
        Err(crate::passkey::Fehler::Abgelehnt(grund)) => {
            tracing::info!(event = "admin.confirm.rejected", reason = %grund);
            fehler(
                StatusCode::UNPROCESSABLE_ENTITY,
                "Die Bestätigung hat nicht geklappt. Bitte noch einmal versuchen.",
            )
        }
        Err(crate::passkey::Fehler::Store(e)) => failure("Check passkey", e),
    }
}

// ---------------------------------------------------------------- Overview

/// Condition „unzustellbar“: for a subscriber, the last completed delivery failed permanently. Deliveries before the
/// last confirmation (of the signup or a new address) do not count: the mailbox has been proven since. For everyone
/// else it is the confirmation mail ([`crate::confirmation_mails`]).
// nl-frei: state of the person itself (address undeliverable); queries using it filter with `Scope::contacts_sql`
const UNZUSTELLBAR: &str = concat!(
    "((c.status = 'subscribed' AND EXISTS (SELECT 1 FROM deliveries d WHERE d.contact_id = c.id \
     AND (d.status = 'failed' OR d.bounced_at IS NOT NULL) AND d.next_attempt_at >= COALESCE(c.confirmed_at, d.next_attempt_at) \
     AND NOT EXISTS (SELECT 1 FROM email_changes e WHERE e.contact_id = c.id AND e.at > d.next_attempt_at) AND d.id = (SELECT MAX(d2.id) FROM deliveries d2 WHERE d2.contact_id = c.id \
     AND d2.status IN ('sent', 'failed')))) OR ",
    crate::confirmation_mails::undeliverable_sql!(),
    ")"
);

async fn uebersicht(State(a): St, h: HeaderMap) -> Response {
    let s = tor!(a, h, false, Some("kontakte.lesen"));
    let umfang = s.zugriff.scope("kontakte.lesen");
    match uebersicht_daten(&a, &a.o.store.fuer(s.mandant), &umfang, &s).await {
        Ok(v) => ok(v),
        Err(e) => failure("Overview", e),
    }
}

mod overview;
mod overview_layout;
pub(crate) use overview::{Range, counts as overview_counts, series as overview_series_data};

#[derive(Deserialize)]
struct SeriesQuery {
    range: Option<String>,
}

/// The series behind the three charts of the overview. The send chart needs `versand.lesen` on top.
async fn overview_series(State(a): St, h: HeaderMap, Query(q): Query<SeriesQuery>) -> Response {
    let s = tor!(a, h, false, Some("kontakte.lesen"));
    if s.benutzer.statistics_level == StatisticsLevel::Simple {
        return fehler(
            StatusCode::FORBIDDEN,
            "Für Ihren Zugang ist die einfache Statistik eingestellt. Verläufe sieht, wer auch die ausführliche hat.",
        );
    }
    let Some(range) = Range::parse(q.range.as_deref().unwrap_or("30d")) else {
        return fehler(StatusCode::BAD_REQUEST, "Der Zeitraum ist nicht bekannt.");
    };
    let sends = s
        .zugriff
        .has("versand.lesen")
        .then(|| s.zugriff.scope("versand.lesen"));
    match overview_series_data(
        &a.o.store.fuer(s.mandant),
        &s.zugriff.scope("kontakte.lesen"),
        sends.as_ref(),
        range,
        (a.o.clock)(),
    )
    .await
    {
        Ok(series) => ok(json!(series)),
        Err(e) => failure("Overview", e),
    }
}

#[derive(Serialize)]
#[serde(rename_all = "snake_case")]
enum SetupTask {
    MailServer,
    TestEmail,
    AssistantTestAddress,
    ReportAddress,
    BackupPasskey,
}

/// Show setup tasks only to people who can complete them.
async fn setup_tasks(
    store: &Store,
    session: &Sitzung,
    default_mail_server: Option<u64>,
) -> Result<Vec<SetupTask>, StoreError> {
    let mut tasks = Vec::new();
    if session.zugriff.has("mailserver.verwalten") {
        if let Some(id) = default_mail_server {
            // A successful submission is recorded with empty details. Delivery to the inbox is unknown.
            let tested: bool = sqlx::query_scalar(
                "SELECT EXISTS (SELECT 1 FROM audit_log WHERE mandant_id = ? AND object_type = 'mailserver' \
                 AND object_id = ? AND action = 'mailserver.test' AND details = '')",
            )
            .bind(session.mandant)
            .bind(id)
            .fetch_one(store.pool())
            .await?;
            if !tested {
                tasks.push(SetupTask::TestEmail);
            }
        } else {
            tasks.push(SetupTask::MailServer);
        }
    }
    if session.zugriff.has("kunde.verwalten") && session.zugriff.has("einstellungen.lesen") {
        let customer = store.customer().await?;
        if customer.test_addresses().is_empty() {
            tasks.push(SetupTask::AssistantTestAddress);
        }
        if customer.feedback_addresses().is_empty() {
            tasks.push(SetupTask::ReportAddress);
        }
    }
    if crate::passkey::liste(store, session.benutzer.id)
        .await?
        .len()
        == 1
    {
        tasks.push(SetupTask::BackupPasskey);
    }
    Ok(tasks)
}

/// id, subject, status, approval, end.
type LetzterVersand = (
    u64,
    String,
    String,
    Option<NaiveDateTime>,
    Option<NaiveDateTime>,
    Option<NaiveDateTime>,
);

async fn uebersicht_daten(
    a: &App,
    st: &Store,
    umfang: &Scope,
    session: &Sitzung,
) -> Result<Value, StoreError> {
    let counts = overview::counts(st, umfang).await?;
    let month = overview::series(st, umfang, None, Range::Days30, (a.o.clock)()).await?;
    let (unzustellbar, n) = (counts.undeliverable, counts);
    let mut warnungen: Vec<Value> = vec![];
    // A send that is only planned has not happened: it is not the last one, the card names it apart.
    let now = millis((a.o.clock)());
    let letzter: Option<LetzterVersand> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT k.id, k.subject, k.status, k.approved_at, k.finished_at, k.scheduled_at FROM campaigns k \
         WHERE k.mandant_id = ? AND k.approved_at IS NOT NULL \
         AND NOT (k.status = 'approved' AND k.scheduled_at IS NOT NULL AND k.scheduled_at > ?) AND {} \
         ORDER BY k.approved_at DESC, k.id DESC LIMIT 1",
        umfang.campaigns_sql("k")
    )))
    .bind(st.mandant())
    .bind(now)
    .fetch_optional(st.pool())
    .await?;
    let planned_next: Option<(u64, String, NaiveDateTime)> =
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "SELECT k.id, k.subject, k.scheduled_at FROM campaigns k \
         WHERE k.mandant_id = ? AND k.status = 'approved' AND k.scheduled_at > ? AND {} \
         ORDER BY k.scheduled_at, k.id LIMIT 1",
            umfang.campaigns_sql("k")
        )))
        .bind(st.mandant())
        .bind(now)
        .fetch_optional(st.pool())
        .await?;
    let next_send = planned_next.map(|(id, betreff, scheduled_at)| {
        let planned = versand::Campaign {
            status: "approved".into(),
            scheduled_at: Some(scheduled_at),
            ..Default::default()
        };
        json!({"id": id, "betreff": betreff, "zustand": planned.state_phrase((a.o.clock)())})
    });
    // The empty start page offers the first draft only as long as there is none.
    let hat_entwurf: bool = sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
        "SELECT EXISTS (SELECT 1 FROM campaigns k WHERE k.mandant_id = ? AND k.status = 'draft' AND {})",
        umfang.campaigns_sql("k")
    )))
    .bind(st.mandant())
    .fetch_one(st.pool())
    .await?;
    let (drafts, drafts_ready): (i64, i64) = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT COUNT(*), COUNT(k.tested_hash) FROM campaigns k WHERE k.mandant_id = ? AND k.status = 'draft' AND {}",
        umfang.campaigns_sql("k")
    )))
    .bind(st.mandant())
    .fetch_one(st.pool())
    .await?;
    // The draft changed last: the overview offers to write on there. Only for people who may read drafts.
    let open_draft: Option<(u64, String, NaiveDateTime)> = if session.zugriff.has("versand.lesen") {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "SELECT k.id, k.subject, COALESCE(k.edited_at, k.created_at) FROM campaigns k \
             WHERE k.mandant_id = ? AND k.status = 'draft' AND {} \
             ORDER BY 3 DESC, k.id DESC LIMIT 1",
            session.zugriff.scope("versand.lesen").campaigns_sql("k")
        )))
        .bind(st.mandant())
        .fetch_optional(st.pool())
        .await?
    } else {
        None
    };
    let open_draft = open_draft
        .map(|(id, subject, saved_at)| json!({"id": id, "subject": subject, "saved_at": saved_at}));
    let letzter = match letzter {
        Some((id, betreff, status, freigabe, fertig, scheduled_at)) => {
            let planned = versand::Campaign {
                status: status.clone(),
                scheduled_at,
                ..Default::default()
            };
            let r = st.report(id).await?;
            let abgemeldet = st.unsubscribed_after(id).await?;
            let fehl = r.failed_count();
            let zustell = if r.sent + fehl > 0 {
                Some(r.sent as f64 / (r.sent + fehl) as f64)
            } else {
                None
            };
            let abmelde = if r.sent > 0 {
                Some(abgemeldet as f64 / r.sent as f64)
            } else {
                None
            };
            // Mail server warnings name no newsletter, so they stay as they are.
            if status == "paused" {
                warnungen.push(json!({"art": "angehalten", "text": format!("Der Versand „{betreff}“ ist angehalten."), "versand": id}));
            }
            if fehl > 0 {
                let (sendung, ist) = if fehl == 1 {
                    ("Sendung", "ist")
                } else {
                    ("Sendungen", "sind")
                };
                warnungen.push(json!({"art": "fehlschlaege", "text": format!("{fehl} {sendung} von „{betreff}“ {ist} endgültig gescheitert."), "versand": id}));
            }
            json!({
                "id": id, "betreff": betreff, "status": status, "zustand": planned.state_phrase((a.o.clock)()),
                "freigegeben": freigabe, "fertig": fertig, "gesendet": r.sent, "offen": r.pending,
                "fehlgeschlagen": fehl, "zustellquote": zustell, "abmeldequote": abmelde,
                "unsubscribed": abgemeldet,
            })
        }
        None => Value::Null,
    };
    // Every newsletter waiting for an approval or a password, not only the most recently approved one.
    let wartende: Vec<(u64, String, String)> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT k.id, k.subject, MIN(d.last_error) FROM deliveries d JOIN campaigns k ON k.id = d.campaign_id \
         WHERE k.mandant_id = ? AND k.status IN ('approved', 'sending') AND d.status = 'pending' \
         AND d.last_error LIKE 'Wartet: %' AND {} GROUP BY k.id, k.subject ORDER BY k.id",
        umfang.campaigns_sql("k")
    )))
    .bind(st.mandant())
    .fetch_all(st.pool())
    .await?;
    for (vid, betreff, roh) in wartende {
        let grund = versand::wartegrund(&roh);
        warnungen.push(json!({"art": "wartet", "text": format!("Der Versand „{betreff}“ wartet. {grund} Danach läuft er von selbst weiter."), "versand": vid}));
    }
    // Sends that stall because their outgoing server cannot be reached.
    let retrying: Vec<(u64, String, Option<String>, String)> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT k.id, k.subject, MAX(k.server_label), MIN(d.last_error) FROM deliveries d \
         JOIN campaigns k ON k.id = d.campaign_id WHERE k.mandant_id = ? AND k.status IN ('approved', 'sending') \
         AND d.status = 'pending' AND d.attempts > 0 AND d.last_error NOT LIKE 'Wartet: %' AND {} \
         GROUP BY k.id, k.subject ORDER BY k.id",
        umfang.campaigns_sql("k")
    )))
    .bind(st.mandant())
    .fetch_all(st.pool())
    .await?;
    for (vid, subject, label, raw) in retrying {
        let reason = versand::grund_einfach(&raw);
        if versand::is_server_outage(reason) {
            let server = label.map_or_else(String::new, |l| format!(" über „{l}“"));
            warnungen.push(json!({"art": "outage", "text": format!("Der Versand „{subject}“{server} stockt. {reason} Neue Versuche laufen von selbst."), "versand": vid}));
        }
    }
    let zaehler = st.send_counts_je_mailserver((a.o.clock)()).await?;
    let server = st.mailserver_liste(st.mandant()).await?;
    let default_mail_server = server.iter().find(|mail_server| mail_server.used_here);
    let setup_tasks = setup_tasks(
        st,
        session,
        default_mail_server.map(|mail_server| mail_server.id),
    )
    .await?;
    if server.is_empty() {
        warnungen.push(json!({"art": "mailserver", "text": versand::KEIN_MAILSERVER}));
    } else if default_mail_server.is_none() {
        warnungen.push(json!({"art": "mailserver", "text": "Noch kein Absender gewählt. Bitte unter „Absender“ einen anlegen oder auswählen; bis dahin gehen keine Bestätigungs-Mails hinaus."}));
    }
    for m in &server {
        if m.absender_mit_adresse() && m.used_here {
            warnungen.push(json!({"art": "absendername", "text": format!("Beim Absender „{}“ enthält der Name eine E-Mail-Adresse oder die Zeichen < >. In Postfächern wirkt das wie eine Fälschung. Bitte unter „Absender“ nur den Namen eintragen, zum Beispiel „Praxis Muster“.", m.absender_adresse)}));
        }
        let c = zaehler.get(&m.id).copied().unwrap_or_default();
        let lim = m.grenzen;
        if (lim.per_day > 0 && c.day >= u64::from(lim.per_day))
            || (lim.per_hour > 0 && c.hour >= u64::from(lim.per_hour))
        {
            warnungen.push(json!({"art": "grenze", "text": format!("Beim Mailserver „{}“ ist die Mengengrenze erreicht; der Versand läuft weiter, sobald sie es zulässt.", m.bezeichnung)}));
        }
    }
    // The volume limits belong to the mail server (all newsletters); the number „heute“ only if all are allowed.
    let heute: u64 = if *umfang == Scope::All {
        server
            .iter()
            .filter_map(|m| zaehler.get(&m.id))
            .map(|c| c.day)
            .sum()
    } else {
        let q = format!(
            "SELECT COUNT(*) FROM deliveries d JOIN campaigns k ON k.id = d.campaign_id \
             WHERE k.mandant_id = ? AND d.status = 'sent' AND d.sent_at > ? AND {}",
            umfang.campaigns_sql("k")
        );
        let n: i64 = sqlx::query_scalar(sqlx::AssertSqlSafe(q))
            .bind(st.mandant())
            .bind(millis((a.o.clock)() - chrono::Duration::days(1)))
            .fetch_one(st.pool())
            .await?;
        n as u64
    };
    if session.zugriff.has("mailserver.verwalten") {
        for text in crate::domains::warnings(st).await? {
            warnungen.push(json!({"art": "domain", "text": text}));
        }
    }
    if unzustellbar > 0 {
        let ist = if unzustellbar == 1 { "ist" } else { "sind" };
        warnungen.push(json!({"art": "unzustellbar", "text": format!("{unzustellbar} Empfänger {ist} zurzeit nicht erreichbar.")}));
    }
    Ok(json!({
        "angemeldet": n.subscribed,
        "unbestaetigt": n.pending,
        "abgemeldet": n.unsubscribed,
        "bereinigt": n.cleaned,
        "unzustellbar": unzustellbar,
        "letzter_versand": letzter,
        "new_subscribers_30d": month.signups(),
        "new_since": overview::new_since((a.o.clock)().date_naive()),
        "total": n.total,
        "next_send": next_send,
        "hat_entwurf": hat_entwurf,
        "open_draft": open_draft,
        "drafts": {"total": drafts, "ready": drafts_ready},
        "heute_gesendet": heute,
        "warnungen": warnungen,
        "setup_tasks": setup_tasks,
    }))
}

// ---------------------------------------------------------------- Recipients

mod contact_filter;
pub(crate) use contact_filter::{ContactFilter, filter_sql};

const EMPF_SPALTEN: &str =
    "c.id, c.email, c.status, c.source, c.signup_at, c.confirmed_at, c.unsubscribed_at";

fn empf_json(r: &sqlx::mysql::MySqlRow, unzustellbar: bool) -> Value {
    json!({
        "id": r.get::<u64, _>(0),
        "email": r.get::<String, _>(1),
        "status": r.get::<String, _>(2),
        "herkunft": r.get::<String, _>(3),
        "herkunft_text": herkunft_text(&r.get::<String, _>(3)),
        "angemeldet_am": r.get::<Option<NaiveDateTime>, _>(4),
        "bestaetigt_am": r.get::<Option<NaiveDateTime>, _>(5),
        "abgemeldet_am": r.get::<Option<NaiveDateTime>, _>(6),
        "unzustellbar": unzustellbar,
    })
}

async fn empfaenger_liste(State(a): St, h: HeaderMap, Query(f): Query<ContactFilter>) -> Response {
    let s = tor!(a, h, false, Some("kontakte.lesen"));
    match contact_page(
        &a.o.store.fuer(s.mandant),
        &s.zugriff.scope("kontakte.lesen"),
        &s.zugriff.scope("versand.lesen"),
        &f,
        (a.o.clock)(),
    )
    .await
    {
        Ok(page) => ok(
            json!({"empfaenger":page.contacts,"gesamt":page.total,"seite":page.page,"pro_seite":SEITE,"sentence":page.sentence}),
        ),
        Err(error) => error,
    }
}

pub(crate) struct ContactPage {
    pub contacts: Vec<Value>,
    pub total: i64,
    pub page: u32,
    pub per_page: u32,
    pub sentence: String,
}

pub(crate) async fn contact_page(
    store: &Store,
    scope: &Scope,
    draft_scope: &Scope,
    f: &ContactFilter,
    now: DateTime<Utc>,
) -> Result<ContactPage, Response> {
    let f = &f.with_campaign(store, draft_scope).await?;
    let (condition, pattern) = filter_sql(f, store.mandant(), scope)?;
    let page = f.page.max(1);
    // nl-frei: filter_sql applies `Scope::contacts_sql` to the selection and count.
    let q = format!(
        "SELECT {EMPF_SPALTEN}, ({UNZUSTELLBAR}) AS u FROM contacts c WHERE {condition} ORDER BY c.id DESC LIMIT ? OFFSET ?"
    );
    let mut selection = sqlx::query(sqlx::AssertSqlSafe(q));
    // nl-frei: same `Scope::contacts_sql` as the page above.
    let count_query = format!("SELECT COUNT(*) FROM contacts c WHERE {condition}");
    let mut count = sqlx::query_scalar::<_, i64>(sqlx::AssertSqlSafe(count_query));
    if let Some(m) = &pattern {
        selection = selection.bind(m.clone());
        count = count.bind(m.clone());
    }
    let rows = match selection
        .bind(SEITE)
        .bind(u64::from(page - 1) * u64::from(SEITE))
        .fetch_all(store.pool())
        .await
    {
        Ok(r) => r,
        Err(e) => return Err(failure("read contacts", e)),
    };
    let total = match count.fetch_one(store.pool()).await {
        Ok(n) => n,
        Err(e) => return Err(failure("count contacts", e)),
    };
    let ids: Vec<u64> = rows.iter().map(|r| r.get(0)).collect();
    let tags = match store.tag_marks(&ids, now).await {
        Ok(t) => t,
        Err(e) => return Err(store_fehler("read tags", e)),
    };
    let contacts: Vec<Value> = rows
        .iter()
        .map(|r| {
            let mut v = empf_json(r, r.get::<i64, _>(7) != 0);
            v["tags"] = json!(tags.get(&r.get::<u64, _>(0)).cloned().unwrap_or_default());
            v
        })
        .collect();
    Ok(ContactPage {
        contacts,
        total,
        page,
        per_page: SEITE,
        sentence: f.sentence(store).await?,
    })
}

/// Protection against formulas when opening the CSV in a spreadsheet.
pub(crate) fn csv_feld(s: &str) -> String {
    let s = if s.starts_with(['=', '+', '-', '@', '\t', '\r']) {
        format!("'{s}")
    } else {
        s.to_string()
    };
    if s.contains([';', '"', '\n', '\r']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s
    }
}

/// The recipient list as CSV (administration and assistant); `wo` and `muster` come from [`filter_sql`].
pub(crate) async fn csv_text(
    st: &Store,
    wo: &str,
    muster: Option<String>,
    tag: Option<u64>,
) -> Result<(String, usize), StoreError> {
    let q =
        format!("SELECT {EMPF_SPALTEN}, ({UNZUSTELLBAR}) FROM contacts c WHERE {wo} ORDER BY c.id");
    let mut sel = sqlx::query(sqlx::AssertSqlSafe(q));
    if let Some(m) = muster {
        sel = sel.bind(m);
    }
    let rows = sel.fetch_all(st.pool()).await?;
    let ids: Vec<u64> = rows.iter().map(|r| r.get(0)).collect();
    let tags = st.tags_von(&ids).await?;
    let zeit = |t: Option<NaiveDateTime>| {
        t.map(|t| t.format("%Y-%m-%d %H:%M:%S").to_string())
            .unwrap_or_default()
    };
    let mut out = String::from(
        "email;status;unzustellbar;herkunft;angemeldet_am;bestaetigt_am;abgemeldet_am;tags",
    );
    out.push_str(if tag.is_some() { ";tag_seit\n" } else { "\n" });
    for r in &rows {
        let eigene = tags.get(&r.get::<u64, _>(0)).map_or(&[][..], Vec::as_slice);
        let namen: Vec<String> = eigene
            .iter()
            .filter_map(|t| {
                let name = t["name"].as_str()?;
                Some(if t["herkunft"] == crate::assignments::ORIGIN_UNCONFIRMED {
                    format!("{name} (ohne Bestätigung)")
                } else {
                    name.to_string()
                })
            })
            .collect();
        out.push_str(
            &[
                csv_feld(&r.get::<String, _>(1)),
                csv_feld(&r.get::<String, _>(2)),
                if r.get::<i64, _>(7) != 0 {
                    "ja".into()
                } else {
                    "nein".into()
                },
                csv_feld(&match r.get::<String, _>(3) {
                    s if s == crate::assignments::SOURCE_UNCONFIRMED => herkunft_text(&s),
                    s => s,
                }),
                zeit(r.get(4)),
                zeit(r.get(5)),
                zeit(r.get(6)),
                csv_feld(&namen.join(", ")),
            ]
            .join(";"),
        );
        if let Some(tag) = tag {
            let seit = eigene
                .iter()
                .find(|t| t["id"] == tag)
                .and_then(|t| serde_json::from_value::<NaiveDateTime>(t["seit"].clone()).ok());
            out.push(';');
            out.push_str(&zeit(seit));
        }
        out.push('\n');
    }
    Ok((out, rows.len()))
}

async fn empfaenger_csv(
    State(a): St,
    mut h: HeaderMap,
    Query(f): Query<ContactFilter>,
) -> Response {
    if let Some(m) = f.kunde {
        h.insert("x-mandant", HeaderValue::from(m));
    }
    let s = tor!(a, h, false, Some("kontakte.export"));
    if let Err(r) = bestaetigt(&a, &s, BESTAETIGUNG_EXPORT) {
        return r;
    }
    let f = match f
        .with_campaign(
            &a.o.store.fuer(s.mandant),
            &s.zugriff.scope("versand.lesen"),
        )
        .await
    {
        Ok(f) => f,
        Err(r) => return r,
    };
    let (wo, muster) = match filter_sql(&f, s.mandant, &s.zugriff.scope("kontakte.export")) {
        Ok(v) => v,
        Err(r) => return r,
    };
    let (out, zeilen) =
        match csv_text(&a.o.store.fuer(s.mandant), &wo, muster, f.export_tag()).await {
            Ok(v) => v,
            Err(e) => return store_fehler("Export", e),
        };
    log(
        &a,
        &s,
        "kontakt.export",
        ("contact", None),
        &format!("{zeilen} Zeilen"),
    )
    .await;
    let mut r = out.into_response();
    let hd = r.headers_mut();
    hd.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/csv; charset=utf-8"),
    );
    hd.insert(
        header::CONTENT_DISPOSITION,
        HeaderValue::from_static("attachment; filename=\"empfaenger.csv\""),
    );
    hd.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    r
}

async fn empfaenger_einzeln(State(a): St, h: HeaderMap, Path(id): Path<u64>) -> Response {
    let s = tor!(a, h, false, Some("kontakte.lesen"));
    let umfang = s.zugriff.scope("kontakte.lesen");
    if let Err(r) = kontakt_gate(&a, &s, id, &umfang).await {
        return r;
    }
    let may_add = s.zugriff.scope("kontakte.anlegen");
    match empfaenger_daten(&a, &a.o.store.fuer(s.mandant), id, &umfang, &may_add).await {
        Ok(v) => ok(v),
        Err(e) => store_fehler("Read recipient", e),
    }
}

/// The person belongs to the customer and is within the scope of the right; otherwise „nicht gefunden“ (reveals nothing
/// about other newsletters).
async fn kontakt_gate(a: &App, s: &Sitzung, id: u64, umfang: &Scope) -> Result<(), Response> {
    match crate::permissions::contact_in_scope(&a.o.store.fuer(s.mandant), id, umfang).await {
        Ok(true) => Ok(()),
        Ok(false) => Err(fehler(StatusCode::NOT_FOUND, "Nicht gefunden.")),
        Err(e) => Err(failure("Check recipient", e)),
    }
}

/// How a subscription was confirmed, as it follows „bestätigt“ (card 8C22F95F).
pub(crate) fn confirmed_how(method: Option<&str>) -> &'static str {
    match method {
        Some("check") => " nach Sicherheitsprüfung",
        Some("button") => " per Knopf",
        _ => "",
    }
}

/// Like [`kontakt_gate`] for a send.
async fn versand_gate(a: &App, s: &Sitzung, id: u64, umfang: &Scope) -> Result<(), Response> {
    match crate::permissions::campaign_in_scope(&a.o.store.fuer(s.mandant), id, umfang).await {
        Ok(true) => Ok(()),
        Ok(false) => Err(fehler(StatusCode::NOT_FOUND, "Nicht gefunden.")),
        Err(e) => Err(failure("Check send", e)),
    }
}

async fn empfaenger_daten(
    a: &App,
    st: &Store,
    id: u64,
    umfang: &Scope,
    may_add: &Scope,
) -> Result<Value, StoreError> {
    let p = st.pool();
    // nl-frei: the caller has passed `kontakt_gate`
    let r = sqlx::query(
        "SELECT email, status, source, consent_text_version, signup_at, signup_ip, confirmed_at, confirm_ip, \
         unsubscribed_at, request_at, request_source, created_at, request_email, confirm_expires_at, ohne_bestaetigung, \
         COALESCE(note, '') FROM contacts WHERE id = ? AND mandant_id = ?",
    )
    .bind(id)
    .bind(st.mandant())
    .fetch_optional(p)
    .await?
    .ok_or(StoreError::NotFound)?;
    // nl-frei: the caller has passed `kontakt_gate`
    let unzustellbar: i64 = sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
        "SELECT COUNT(*) FROM contacts c WHERE c.id = ? AND {UNZUSTELLBAR}"
    )))
    .bind(id)
    .fetch_one(p)
    .await?;
    let mut verlauf: Vec<(NaiveDateTime, Value)> = vec![];
    let failure = crate::confirmation_mails::of_person(st, id).await?;
    let confirmation_mails = crate::confirmation_mails::sent(st, id).await?;
    let new_address_failure = match r.get::<Option<String>, _>(12) {
        Some(new) => crate::confirmation_mails::failure(st, id, &new).await?,
        None => None,
    };
    for (address, f) in [
        (None, &failure),
        (r.get::<Option<String>, _>(12), &new_address_failure),
    ] {
        if let Some(f) = f {
            let to = address.map(|a| format!(" an {a}")).unwrap_or_default();
            let text = format!("Bestätigungs-Mail{to} nicht zustellbar: {}", f.reason);
            verlauf.push((
                f.at,
                json!({"art": "sendung", "status": "failed", "text": text}),
            ));
        }
    }
    let t = |i: usize| r.get::<Option<NaiveDateTime>, _>(i);
    let ohne = if r.get::<bool, _>(14) {
        ", ohne Bestätigungs-Mail"
    } else {
        ""
    };
    let eintraege = st.entries_of(id, &r.get::<String, _>(0)).await?;
    if eintraege.is_empty()
        && let Some(at) = t(4)
    {
        verlauf.push((at, json!({"art": "anmeldung", "text": format!("Eingetragen (Herkunft: {}){ohne}", herkunft_text(&r.get::<String, _>(2))), "ip": r.get::<Option<String>, _>(5)})));
    }
    // Every entry stays visible, also a second form for an address that was already signed up.
    for (i, e) in eintraege.iter().enumerate() {
        let (suffix, ip) = if i == 0 {
            (ohne, r.get::<Option<String>, _>(5))
        } else {
            ("", None)
        };
        verlauf.push((
            e.at,
            json!({"art": "anmeldung", "text": format!("{}{suffix}", e.text), "ip": ip}),
        ));
    }
    // With several newsletters each subscription speaks for itself; the entry only mirrors one of them.
    let several = st.newsletter_liste().await?.len() > 1;
    let records = st.subscription_records(id, umfang).await?;
    // „Bestätigungs-Mail erneut senden“ takes the way of adding a recipient, which needs the newsletter: every one the
    // address waits for and the person may add to. An address without any subscription row goes to the default one.
    let status = r.get::<String, _>(1);
    let mut resend_newsletters: Vec<Value> = records
        .iter()
        .filter(|x| x.current == 1 && x.status == "pending" && may_add.includes(x.newsletter_id))
        .map(|x| json!({"id": x.newsletter_id, "name": x.newsletter}))
        .collect();
    if status == "pending" && !records.iter().any(|x| x.current == 1) {
        resend_newsletters.push(json!({"id": null, "name": null}));
    }
    if status == "cleaned" {
        resend_newsletters.clear();
    }
    let per_newsletter = several && records.iter().any(|x| x.current == 1);
    if !per_newsletter && let Some(at) = t(6) {
        let method = records
            .iter()
            .find(|x| x.current == 1)
            .and_then(|x| x.confirm_method.as_deref());
        verlauf.push((at, json!({"art": "bestaetigung", "text": format!("Anmeldung bestätigt{}", confirmed_how(method)), "ip": r.get::<Option<String>, _>(7)})));
    }
    for x in &records {
        if x.current == 1 && !per_newsletter {
            continue;
        }
        let of = |prefix: &str| match several {
            true => format!("{prefix} „{}“", x.newsletter),
            false => String::new(),
        };
        if let Some(at) = x.confirmed_at {
            let text = format!(
                "Anmeldung bestätigt{}{}",
                of(" für"),
                confirmed_how(x.confirm_method.as_deref())
            );
            verlauf.push((
                at,
                json!({"art": "bestaetigung", "text": text, "ip": x.confirm_ip}),
            ));
        }
        if let Some(at) = x.unsubscribed_at {
            let text = format!("Abgemeldet{}", of(" von"));
            verlauf.push((at, json!({"art": "abmeldung", "text": text})));
        }
    }
    let neue_adresse: Option<String> = r.get(12);
    if let Some(at) = t(9) {
        verlauf.push((at, json!({"art": "anfrage", "text": format!("Neue Anmeldung angefragt (Herkunft: {}), wartet auf Bestätigung", herkunft_text(&r.get::<Option<String>, _>(10).unwrap_or_default()))})));
    }
    if !per_newsletter && let Some(at) = t(8) {
        verlauf.push((at, json!({"art": "abmeldung", "text": "Abgemeldet"})));
    }
    let sendungen = sqlx::query(sqlx::AssertSqlSafe(format!(
        "SELECT IF(d.bounced_at IS NULL, d.status, 'failed'), d.sent_at, d.next_attempt_at, \
         IF(d.bounced_at IS NULL, d.last_error, d.bounce_detail), c.subject, c.id FROM deliveries d \
         JOIN campaigns c ON c.id = d.campaign_id WHERE d.contact_id = ? AND {} ORDER BY d.id",
        umfang.campaigns_sql("c")
    )))
    .bind(id)
    .fetch_all(p)
    .await?;
    for s in &sendungen {
        let status: String = s.get(0);
        let at: NaiveDateTime = s
            .get::<Option<NaiveDateTime>, _>(1)
            .unwrap_or_else(|| s.get(2));
        let betreff: String = s.get(4);
        let text = match status.as_str() {
            "sent" => format!("Newsletter „{betreff}“ zugestellt"),
            "failed" => format!(
                "Newsletter „{betreff}“ nicht zustellbar: {}",
                versand::grund_einfach(&s.get::<Option<String>, _>(3).unwrap_or_default())
            ),
            "skipped" => format!("Newsletter „{betreff}“ übersprungen (abgemeldet)"),
            _ => format!("Newsletter „{betreff}“ wartet auf Versand"),
        };
        verlauf.push((at, json!({"art": "sendung", "status": status, "text": text, "versand": s.get::<u64, _>(5)})));
    }
    let aenderungen = sqlx::query(
        "SELECT a.at, a.action, u.name, a.details FROM audit_log a LEFT JOIN users u ON u.id = a.user_id \
         WHERE a.object_type = 'contact' AND a.object_id = ? ORDER BY a.id",
    )
    .bind(id)
    .fetch_all(p)
    .await?;
    for z in &aenderungen {
        let wer: String = z
            .get::<Option<String>, _>(2)
            .unwrap_or_else(|| "System".into());
        // Entries for adding a recipient or a new address have details only when no confirmation mail went out: they say why.
        let added = z.get::<Option<String>, _>(3).unwrap_or_default();
        let was = match z.get::<String, _>(1).as_str() {
            "kontakt.anlegen" | "kontakt.aendern" if !added.is_empty() => added.as_str(),
            "kontakt.anlegen" => "hinzugefügt, Bestätigungs-Mail verschickt",
            "kontakt.abmelden" => "abgemeldet",
            "kontakt.aendern" => "neue Adresse eingetragen, Bestätigungs-Mail verschickt",
            "kontakt.aendern_verwerfen" => "neue Adresse verworfen",
            "kontakt.tag_setzen" => "ein Tag gesetzt",
            "kontakt.tag_ohne_bestaetigung" => "ein Tag ohne Bestätigung zugeordnet",
            "kontakt.tag_bestaetigung_angefordert" => {
                "eine Bestätigungs-Mail für einen Tag angefordert"
            }
            "kontakt.tag_entfernen" => "ein Tag entfernt",
            "kontakt.wieder_anmelden_bestaetigung" => {
                "eine Bestätigungs-Mail zum Wiederanmelden angefordert"
            }
            "kontakt.wieder_anmelden_ohne_bestaetigung" => "ohne Bestätigung wieder angemeldet",
            _ => "geändert",
        };
        // Tag entries say which tag and how.
        let details = z.get::<Option<String>, _>(3).unwrap_or_default();
        let of_tag = matches!(
            z.get::<String, _>(1).as_str(),
            "kontakt.tag_ohne_bestaetigung" | "kontakt.tag_bestaetigung_angefordert"
        );
        let text = if of_tag && !details.is_empty() {
            format!("Von {wer} {details}")
        } else {
            format!("Von {wer} {was}")
        };
        verlauf.push((z.get(0), json!({"art": "mitarbeiter", "text": text})));
    }
    let wechsel = sqlx::query(
        "SELECT at, old_email, new_email, confirm_ip FROM email_changes WHERE contact_id = ? ORDER BY id",
    )
    .bind(id)
    .fetch_all(p)
    .await?;
    for z in &wechsel {
        let ip: Option<String> = z.get(3);
        let (art, was) = match ip {
            Some(_) => ("bestaetigung", "Neue Adresse bestätigt"),
            None => ("mitarbeiter", "Adresse ersetzt"),
        };
        let text = format!(
            "{was}: von {} auf {}",
            z.get::<String, _>(1),
            z.get::<String, _>(2)
        );
        verlauf.push((z.get(0), json!({"art": art, "text": text, "ip": ip})));
    }
    let tags = st.tags_von(&[id]).await?.remove(&id).unwrap_or_default();
    let vormerkungen = st.vormerkungen(id, &r.get::<String, _>(0)).await?;
    let newsletter_tag = st
        .tag_marks(&[id], (a.o.clock)())
        .await?
        .remove(&id)
        .unwrap_or_default()
        .into_iter()
        .find(|m| m["newsletter"] == true);
    // Both proofs from before two entries were merged (assignment to another customer).
    // nl-frei: the person was already read through the filter above
    let merged: Vec<(NaiveDateTime, String, String)> = sqlx::query_as(
        "SELECT merged_at, from_customer, record FROM merged_consents WHERE contact_id = ? ORDER BY id",
    )
    .bind(id)
    .fetch_all(st.pool())
    .await?;
    let merged: Vec<Value> = merged
        .into_iter()
        .map(|(at, from, record)| {
            json!({"at": at, "from": from, "proofs": serde_json::from_str::<Value>(&record).unwrap_or_default()})
        })
        .collect();
    verlauf.sort_by_key(|(t, _)| *t);
    // A proof kept from before and the current row can name the same moment.
    verlauf.dedup();
    let subscriptions: Vec<Value> = records
        .iter()
        .filter(|x| several && x.current == 1)
        .map(|x| {
            json!({"newsletter": x.newsletter, "status": x.status, "signed_up_at": x.signed_up_at,
                   "confirmed_at": x.confirmed_at, "unsubscribed_at": x.unsubscribed_at,
                   "consent_wording": x.consent_wording, "consent_note": x.consent_note(), "confirmed_how": confirmed_how(x.confirm_method.as_deref())})
        })
        .collect();
    let verlauf: Vec<Value> = verlauf
        .into_iter()
        .map(|(t, mut v)| {
            v["zeit"] = json!(t);
            v
        })
        .collect();
    Ok(json!({
        "kontakt": {
            "id": id,
            "email": r.get::<String, _>(0),
            "status": r.get::<String, _>(1),
            "herkunft": r.get::<String, _>(2),
            "herkunft_text": herkunft_text(&r.get::<String, _>(2)),
            "einwilligung_version": r.get::<Option<String>, _>(3),
            "consent_wording": records.iter().filter(|x| x.current == 1).find_map(|x| x.consent_wording.as_deref()),
            "consent_note": records.iter().find(|x| x.current == 1).and_then(|x| x.consent_note()),
            "angemeldet_am": t(4), "anmelde_ip": r.get::<Option<String>, _>(5),
            "bestaetigt_am": t(6), "bestaetigungs_ip": r.get::<Option<String>, _>(7),
            "abgemeldet_am": t(8),
            "ohne_bestaetigung": r.get::<bool, _>(14),
            "note": r.get::<String, _>(15),
            "angelegt": r.get::<NaiveDateTime, _>(11),
            "unzustellbar": unzustellbar > 0,
            "undeliverable_reason": failure.as_ref().map(|f| f.reason),
            "undeliverable_since": failure.as_ref().map(|f| f.at),
            "undeliverable_address_named": failure.as_ref().map(|f| f.address_named),
            "new_address_failure": new_address_failure,
            "resend_newsletters": resend_newsletters,
            "neue_adresse_abgelaufen": neue_adresse.is_some()
                && t(13).is_some_and(|e| e < millis((a.o.clock)())),
            "neue_adresse": neue_adresse,
        },
        "verlauf": verlauf,
        "tags": tags,
        "newsletter_tag": newsletter_tag,
        "vormerkungen": vormerkungen,
        "merged": merged,
        "subscriptions": subscriptions,
        "confirmation_mails": confirmation_mails,
    }))
}

async fn empfaenger_anlegen(
    State(a): St,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    h: HeaderMap,
    body: Bytes,
) -> Response {
    let s = tor!(a, h, true, Some("kontakte.anlegen"));
    let b: NurEmail = koerper!(body);
    let Some(email) = crate::web::normalize_email(b.email.trim()) else {
        return keine_adresse();
    };
    let ziel = match ziel_pruefen(&a, &s, "kontakte.anlegen", b.newsletter).await {
        Ok(n) => n,
        Err(r) => return r,
    };
    let newsletter = match a.o.store.newsletter(ziel).await {
        Ok(n) => n,
        Err(e) => return store_fehler("Read newsletter", e),
    };
    // Before anything about the address is read: the hint says nothing about who is stored.
    if let Some(r) = domain_refusal(&a, &email, &b.email).await {
        return r;
    }
    let now = (a.o.clock)();
    // Never directly active (decision 9): normal flow with confirmation mail, origin „mitarbeiter“.
    let ms = newsletter.absender(&standard_ms!(a, s.mandant));
    let st = a.o.store.fuer(s.mandant);
    let may_lift = s.zugriff.scope(contact_delete::RIGHT).includes(ziel);
    let lift = match block_gate(&st, &email, b.unblock, may_lift).await {
        Ok(lift) => lift,
        Err(r) => return r,
    };
    let kunde = match st.customer().await {
        Ok(k) => k,
        Err(e) => return failure("read newsletter", e),
    };
    // No mail, so no prompt: already confirmed (`signup` changes nothing), or the last confirmation mail is not yet 15
    // minutes old or the daily maximum is reached (`signup` then sends nothing).
    let (status, no_mail) = match st.plan_add_recipient(&newsletter, &email, now).await {
        // A person that only exists in another newsletter stays untouched; the response names no ID.
        Ok(crate::abos::AddPlan::Elsewhere) => {
            return ok(json!({"id": null, "bestaetigung_gesendet": false, "grund": "vorhanden"}));
        }
        Ok(crate::abos::AddPlan::Proceed { status, no_mail }) => (status, no_mail),
        Err(e) => return store_fehler("Read recipient", e),
    };
    let new = status.is_none();
    let betreff = crate::signup_mails::newsletter_confirm(
        &st,
        &kunde,
        &newsletter,
        &ms.absender_name,
        &email,
        "",
    )
    .await
    .subject;
    let klick = if no_mail.is_some() {
        None
    } else {
        Some(mail_prompt!(
            a,
            s,
            h,
            "empfaenger",
            email,
            confirmation_prompt(
                &ms,
                betreff.clone(),
                &email,
                &BestFall::Anmeldung { vorhanden: status }
            )
        ))
    };
    // Only now, after the question about the mail: a cancelled dialog leaves the block in place.
    if lift
        && let Err(e) =
            crate::removal::unblock(&st, &email, (Some(s.benutzer.id), "web"), now).await
    {
        return store_fehler("Lift block", e);
    }
    let added = match st
        .add_recipient(
            &newsletter,
            &email,
            client_ip(&h, peer, &a.o.installation.proxys()),
            new,
            now,
        )
        .await
    {
        Ok(added) => added,
        Err(e) => return failure("Create recipient", e),
    };
    let mut gesendet = false;
    let mut failed = None;
    if let Some(tok) = added.token {
        let mail = crate::signup_mails::newsletter_confirm(
            &st,
            &kunde,
            &newsletter,
            &ms.absender_name,
            &added.email,
            &links::confirm_link(&kunde.base_url(&a.o.public_url), &tok),
        )
        .await;
        let record = MailRecord {
            store: st.clone(),
            user: Some(s.benutzer.id),
            channel: "web",
            action: "kontakt.anlegen",
            contact: added.id,
            failed: ADD_MAIL_FAILED,
            now: (a.o.clock)(),
        };
        failed = record.send(a.o.mailer.clone(), ms, mail).await.err();
        gesendet = failed.is_none();
        if gesendet && let Some(k) = klick {
            k.done();
        }
    } else {
        let detail = match no_mail {
            Some(reason) => reason.log_detail(),
            None => "hinzugefügt, keine Bestätigungs-Mail verschickt",
        };
        log(
            &a,
            &s,
            "kontakt.anlegen",
            ("contact", Some(added.id)),
            detail,
        )
        .await;
    }
    let reason = failed.as_ref().and_then(|f| f.reason);
    let grund = if failed.is_some() {
        Some(if reason.is_some() {
            "unzustellbar"
        } else {
            "versand_fehlgeschlagen"
        })
    } else if gesendet {
        None
    } else {
        no_mail.map(crate::abos::NoMail::code)
    };
    ok(json!({
        "id": added.id,
        "bestaetigung_gesendet": gesendet,
        "grund": grund,
        "reason": reason,
    }))
}

/// The answer for an address whose domain cannot take mail, shown at the field (card 103686A2).
async fn domain_refusal(a: &App, email: &str, typed: &str) -> Option<Response> {
    let message = a.o.installation.address_check.refusal(email, typed).await?;
    Some(api(
        StatusCode::UNPROCESSABLE_ENTITY,
        json!({"fehler": message, "feld": "email"}),
    ))
}

/// The case behind the confirmation mail to a recipient; it determines the text of the prompt.
enum BestFall {
    /// Add recipient: new (`None`) or already in the list with this status (pending, unsubscribed, cleaned).
    Anmeldung { vorhanden: Option<String> },
    /// A never confirmed address is immediately replaced by the new one.
    Ersetzen { alt: String },
    /// Subscribed recipient: the old address stays valid until confirmation.
    Wechsel { alt: String },
}

/// Prompt before the confirmation mail to a recipient (new address or new signup).
fn confirmation_prompt(
    ms: &crate::mailserver::Mailserver,
    betreff: String,
    an: &str,
    fall: &BestFall,
) -> MailPrompt {
    let hinweis = match fall {
        BestFall::Anmeldung { vorhanden: None } => {
            "Newsletter gehen erst nach der Bestätigung an die Adresse.".to_string()
        }
        BestFall::Anmeldung {
            vorhanden: Some(status),
        } => match status.as_str() {
            crate::store::STATUS_UNSUBSCRIBED => "Diese Adresse hat sich abgemeldet. Die Bestätigungs-Mail lädt \
                 sie ein, sich wieder anzumelden. Bis sie bestätigt, bekommt sie keinen Newsletter."
                .to_string(),
            crate::store::STATUS_CLEANED => "Mails an diese Adresse sind früher nicht angekommen, sie ist \
                 dauerhaft ausgeschlossen. Die Bestätigungs-Mail versucht es noch einmal. Newsletter gehen erst nach der \
                 Bestätigung an sie."
                .to_string(),
            crate::store::STATUS_OHNE => format!(
                "Für diese Adresse gilt bisher „{}“. Newsletter gehen erst nach der Bestätigung an sie.",
                word(crate::store::STATUS_OHNE)
            ),
            _ => "Die Adresse steht schon in der Liste, ist aber noch unbestätigt. Newsletter gehen erst nach \
                 der Bestätigung an sie."
                .to_string(),
        },
        BestFall::Ersetzen { alt } => format!(
            "{alt} ist noch unbestätigt und wird sofort ersetzt. Newsletter gehen erst nach der Bestätigung an \
             die neue Adresse."
        ),
        BestFall::Wechsel { alt } => format!(
            "Bis zur Bestätigung geht der Newsletter weiter an {alt}."
        ),
    };
    MailPrompt {
        kind: "Bestätigungs-Mail",
        content: "Ein Link, mit dem die Adresse die Anmeldung zum Newsletter bestätigt.".into(),
        to: an.to_string(),
        subject: betreff,
        sender: MailPrompt::sender_of(ms),
        valid_for: Some(format!("{} Tage", crate::store::confirm_ttl().num_days())),
        note: Some(hinweis),
        button: "Bestätigungs-Mail senden",
    }
}

/// The newsletter the person creates or imports something for: the requested one, otherwise the standard one or the
/// only allowed one. `403` if they lack the right for it; `422` if they have to choose.
async fn ziel_pruefen(
    a: &App,
    s: &Sitzung,
    recht: &str,
    wunsch: Option<u64>,
) -> Result<u64, Response> {
    let st = a.o.store.fuer(s.mandant);
    match crate::permissions::target_newsletter(&st, &s.zugriff.scope(recht), wunsch).await {
        Ok(Some(n)) => Ok(n),
        Ok(None) if wunsch.is_some() => Err(api(
            StatusCode::FORBIDDEN,
            json!({"fehler": "newsletter", "recht": recht}),
        )),
        Ok(None) => Err(fehler(
            StatusCode::UNPROCESSABLE_ENTITY,
            "Bitte den Newsletter wählen.",
        )),
        Err(e) => Err(failure("Select newsletter", e)),
    }
}

/// A deleted and blocked address comes back only when someone who may delete lifts the block on purpose (adding a
/// recipient or giving one a new address). `Ok(true)`: blocked and to be lifted, by the caller once nothing can be
/// cancelled any more (after the question about the mail).
async fn block_gate(
    st: &crate::store::Store,
    email: &str,
    unblock: bool,
    may_lift: bool,
) -> Result<bool, Response> {
    let blocked = match st.pool().acquire().await {
        Ok(mut c) => crate::removal::is_blocked(&mut c, st.mandant(), email).await,
        Err(e) => Err(e.into()),
    };
    match blocked {
        Ok(false) => Ok(false),
        Ok(true) if !unblock => Err(api(
            StatusCode::CONFLICT,
            json!({
                "fehler": "Diese Adresse wurde gelöscht und gesperrt, damit sie nicht wieder eingetragen wird.",
                "gesperrt": true,
                "darf_aufheben": may_lift,
                "feld": "email",
            }),
        )),
        Ok(true) if !may_lift => Err(fehler(
            StatusCode::FORBIDDEN,
            "Die Sperre aufheben darf nur, wer Empfänger löschen darf.",
        )),
        Ok(true) => Ok(true),
        Err(e) => Err(store_fehler("Read block", e)),
    }
}

fn keine_adresse() -> Response {
    api(
        StatusCode::UNPROCESSABLE_ENTITY,
        json!({"fehler": "Bitte eine gültige E-Mail-Adresse eingeben, zum Beispiel name@example.org.", "feld": "email"}),
    )
}

async fn empfaenger_adresse(
    State(a): St,
    h: HeaderMap,
    Path(id): Path<u64>,
    body: Bytes,
) -> Response {
    let s = tor!(a, h, true, Some("kontakte.aendern"));
    if let Err(r) = kontakt_gate(&a, &s, id, &s.zugriff.scope("kontakte.aendern")).await {
        return r;
    }
    let b: NurEmail = koerper!(body);
    let Some(email) = crate::web::normalize_email(b.email.trim()) else {
        return keine_adresse();
    };
    let ms = standard_ms!(a, s.mandant);
    // Read before the change: if that fails, no change is left without a mail. A changed address belongs to no
    // newsletter; the standard newsletter's confirmation mail applies.
    let st = a.o.store.fuer(s.mandant);
    let may_lift = kontakt_gate(&a, &s, id, &s.zugriff.scope(contact_delete::RIGHT))
        .await
        .is_ok();
    let lift = match block_gate(&st, &email, b.unblock, may_lift).await {
        Ok(lift) => lift,
        Err(r) => return r,
    };
    let kunde = match st.customer().await {
        Ok(k) => k,
        Err(e) => return failure("read newsletter", e),
    };
    let standard = match st.newsletter_liste().await.map(|l| l.into_iter().next()) {
        Ok(Some(n)) => n,
        Ok(None) => return failure("Read newsletter", "kein Newsletter"),
        Err(e) => return failure("Read newsletter", e),
    };
    // Discarded and rejected addresses send no mail: no prompt, the server answers right away.
    let fall = match a.o.store.fuer(s.mandant).adresse_fall(id, &email).await {
        Ok(f) => f,
        Err(e) => return store_fehler("Change address", e),
    };
    // Only a new address is asked about: discarding a pending change must work whatever DNS says.
    if matches!(
        fall,
        crate::store::AdressFall::Ersetzen { .. } | crate::store::AdressFall::Wechsel { .. }
    ) && let Some(r) = domain_refusal(&a, &email, &b.email).await
    {
        return r;
    }
    let best = match fall {
        crate::store::AdressFall::Verwerfen | crate::store::AdressFall::Abgelehnt => None,
        crate::store::AdressFall::Ersetzen { alt } => Some(BestFall::Ersetzen { alt }),
        crate::store::AdressFall::Wechsel { alt } => Some(BestFall::Wechsel { alt }),
    };
    let betreff = crate::signup_mails::newsletter_confirm(
        &st,
        &kunde,
        &standard,
        &ms.absender_name,
        &email,
        "",
    )
    .await
    .subject;
    let klick = match best {
        Some(b) => Some(mail_prompt!(
            a,
            s,
            h,
            "empfaenger-adresse",
            format!("{id}:{email}"),
            confirmation_prompt(&ms, betreff.clone(), &email, &b)
        )),
        None => {
            // Second click after the first has already replaced the never confirmed address: no error.
            if let Some(r) = a.mail_clicks.repeated(
                &h,
                s.benutzer.id,
                s.mandant,
                "empfaenger-adresse",
                &format!("{id}:{email}"),
            ) {
                return r;
            }
            None
        }
    };
    // Only now, after the question about the mail: a cancelled dialog leaves the block in place.
    if lift
        && let Err(e) =
            crate::removal::unblock(&st, &email, (Some(s.benutzer.id), "web"), (a.o.clock)()).await
    {
        return store_fehler("Lift block", e);
    }
    let token = match a
        .o
        .store
        .fuer(s.mandant)
        .adresse_aendern(id, &email, (a.o.clock)())
        .await
    {
        Ok(t) => t,
        Err(StoreError::State(t)) => {
            return api(StatusCode::CONFLICT, json!({"fehler": t, "feld": "email"}));
        }
        Err(e) => return store_fehler("Change address", e),
    };
    let Some(token) = token else {
        log(
            &a,
            &s,
            "kontakt.aendern_verwerfen",
            ("contact", Some(id)),
            "",
        )
        .await;
        return ok(json!({"ergebnis": "verworfen"}));
    };
    let mail = crate::signup_mails::newsletter_confirm(
        &st,
        &kunde,
        &standard,
        &ms.absender_name,
        &email,
        &links::confirm_link(&kunde.base_url(&a.o.public_url), &token),
    )
    .await;
    let record = MailRecord {
        store: st.clone(),
        user: Some(s.benutzer.id),
        channel: "web",
        action: "kontakt.aendern",
        contact: id,
        failed: CHANGE_MAIL_FAILED,
        now: (a.o.clock)(),
    };
    if let Err(not_sent) = record.send(a.o.mailer.clone(), ms, mail).await {
        let ergebnis = match not_sent.reason {
            Some(_) => "unzustellbar",
            None => "versand_fehlgeschlagen",
        };
        return ok(json!({"ergebnis": ergebnis, "reason": not_sent.reason, "email": email}));
    }
    if let Some(k) = klick {
        k.done();
    }
    ok(json!({"ergebnis": "bestaetigung_gesendet", "email": email}))
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct NoteBody {
    note: String,
}

/// Saves the note of an address; an empty note removes it.
async fn recipient_note(State(a): St, h: HeaderMap, Path(id): Path<u64>, body: Bytes) -> Response {
    let s = tor!(a, h, true, Some("kontakte.aendern"));
    if let Err(r) = kontakt_gate(&a, &s, id, &s.zugriff.scope("kontakte.aendern")).await {
        return r;
    }
    let b: NoteBody = koerper!(body);
    if b.note.chars().count() > crate::entries::NOTE_MAX_CHARS {
        return fehler(
            StatusCode::UNPROCESSABLE_ENTITY,
            "Die Notiz ist zu lang (höchstens 2000 Zeichen).",
        );
    }
    if let Err(e) = a.o.store.fuer(s.mandant).set_note(id, &b.note).await {
        return store_fehler("Save note", e);
    }
    log(&a, &s, "contact.note", ("contact", Some(id)), "").await;
    ok(json!({"ergebnis": "gespeichert"}))
}

async fn empfaenger_abmelden(State(a): St, h: HeaderMap, Path(id): Path<u64>) -> Response {
    let s = tor!(a, h, true, Some("kontakte.abmelden"));
    if let Err(r) = kontakt_gate(&a, &s, id, &s.zugriff.scope("kontakte.abmelden")).await {
        return r;
    }
    let st = a.o.store.fuer(s.mandant);
    match st
        .abmelden_im_umfang(id, &s.zugriff.scope("kontakte.abmelden"), (a.o.clock)())
        .await
    {
        Ok(()) => {}
        Err(StoreError::State(t)) => return fehler(StatusCode::CONFLICT, &t),
        Err(e) => return store_fehler("Unsubscribe recipient", e),
    }
    log(&a, &s, "kontakt.abmelden", ("contact", Some(id)), "").await;
    ok(json!({"ergebnis": "abgemeldet"}))
}

// ---------------------------------------------------------------- Sends

/// Who changed a draft last and when; `null` if nothing is recorded.
fn saved_json(edit: Option<(chrono::NaiveDateTime, Option<String>)>) -> Value {
    match edit {
        Some((at, by)) => json!({"at": at.and_utc(), "by": by}),
        None => Value::Null,
    }
}

/// Records the person as the last one to change the draft. The change itself is already stored, so a failure here
/// is only logged.
async fn mark_edited(a: &App, s: &Sitzung, st: &crate::store::Store, id: u64) {
    if let Err(e) = st.mark_edited(id, Some(s.benutzer.id), (a.o.clock)()).await {
        tracing::error!("Record draft change: {e}");
    }
}

/// What the draft view needs after a change: the new revision, who saved, and whether the last test mail still fits.
async fn draft_state(st: &crate::store::Store, id: u64) -> Result<Value, StoreError> {
    let revision = versand::fingerprint(&st.campaign(id).await?);
    let tested: Option<String> =
        // nl-frei: the caller checked the campaign against the scope (`versand_gate`)
        sqlx::query_scalar("SELECT tested_hash FROM campaigns WHERE id = ?")
            .bind(id)
            .fetch_one(st.pool())
            .await?;
    Ok(json!({
        "ergebnis": "gespeichert",
        "getestet": tested.as_deref() == Some(revision.as_str()),
        "revision": revision,
        "saved": saved_json(st.last_edit(id).await?),
    }))
}

/// The automatic save writes after every pause in typing; one log entry per person and draft in half an hour says
/// the same as fifty.
async fn log_draft_change(a: &App, s: &Sitzung, id: u64) {
    let since = (a.o.clock)() - chrono::Duration::minutes(30);
    let last: Result<Option<(Option<u64>, String, chrono::NaiveDateTime)>, _> = sqlx::query_as(
        "SELECT user_id, action, at FROM audit_log WHERE mandant_id = ? AND object_type = 'campaign' \
         AND object_id = ? ORDER BY id DESC LIMIT 1",
    )
    .bind(s.mandant)
    .bind(id)
    .fetch_optional(a.o.store.pool())
    .await;
    if let Ok(Some((user, action, at))) = last
        && user == Some(s.benutzer.id)
        && action == "versand.aendern"
        && at.and_utc() > since
    {
        return;
    }
    log(a, s, "versand.aendern", ("campaign", Some(id)), "").await;
}

/// The tags of a draft by bucket: `{"all": [{id, name}], "any": …, "none": …}`.
fn buckets_json(c: &versand::Campaign) -> Value {
    let mut map = serde_json::Map::new();
    for bucket in ["all", "any", "none"] {
        let tags: Vec<Value> = c
            .tags
            .iter()
            .filter(|t| t.bucket == bucket)
            .map(|t| json!({"id": t.id, "name": t.name}))
            .collect();
        map.insert(bucket.into(), json!(tags));
    }
    Value::Object(map)
}

fn versand_json(c: &versand::Campaign, now: DateTime<Utc>) -> Value {
    json!({
        "id": c.id,
        "betreff": c.subject,
        "status": c.status,
        "zustand": c.state_phrase(now),
        "scheduled_at": c.planned(now).map(|t| t.naive_utc()),
        "angelegt": c.created_at,
        "freigegeben": c.approved_at,
        "fertig": c.finished_at,
        "tags": c.tags.iter().map(|t| json!({"id": t.id, "name": t.name})).collect::<Vec<_>>(),
        "tag_match": c.tag_id.map(|_| {
            let set = c.tag_set();
            if set.all.len() > 1 && set.is_plain() { "all" } else { "any" }
        }),
        "buckets": buckets_json(c),
        "audience_sentence": c.tag_id.map(|_| c.with_tags()),
        "tags_label": c.tag_id.map(|_| c.tags_label()),
    })
}

async fn versand_liste(State(a): St, h: HeaderMap) -> Response {
    let s = tor!(a, h, false, Some("versand.lesen"));
    let umfang = s.zugriff.scope("versand.lesen");
    let st = a.o.store.fuer(s.mandant);
    let l = match st.list_campaigns(200, &umfang).await {
        Ok(l) => l,
        Err(e) => return failure("Read sends", e),
    };
    // Numbers per send (recipients, delivered, failed, open) only for approved ones; drafts have none yet.
    let ids: Vec<u64> = l
        .iter()
        .filter(|c| c.status != "draft")
        .map(|c| c.id)
        .collect();
    let zahlen = match st.zaehlung(&ids).await {
        Ok(z) => z,
        Err(e) => return failure("Count sends", e),
    };
    // Which drafts this person may also change and delete.
    let edit = s.zugriff.scope("versand.bearbeiten");
    let editable: HashSet<u64> = if edit == Scope::All {
        l.iter().map(|c| c.id).collect()
    } else {
        match st.list_campaigns(200, &edit).await {
            // A draft to a tag needs the right for all newsletters.
            Ok(own) => own
                .iter()
                .filter(|c| c.tag_id.is_none())
                .map(|c| c.id)
                .collect(),
            Err(e) => return failure("Read sends", e),
        }
    };
    let mut zeilen = Vec::with_capacity(l.len());
    for c in &l {
        let mut v = versand_json(c, (a.o.clock)());
        if c.status == "draft" {
            v["editable"] = json!(editable.contains(&c.id));
            let state = match st.draft_state(c).await {
                Ok(s) => s,
                Err(e) => return store_fehler("Read draft", e),
            };
            v["recipients"] = json!(state.recipients);
            v["tested"] = json!(state.tested);
            v["changed_at"] = json!(state.changed_at);
            v["changed_by"] = json!(state.changed_by);
        } else {
            let (n, ok_, fehl, offen) = zahlen.get(&c.id).copied().unwrap_or_default();
            v["empfaenger"] = json!(n);
            v["zugestellt"] = json!(ok_);
            v["gescheitert"] = json!(fehl);
            v["offen"] = json!(offen);
        }
        zeilen.push(v);
    }
    ok(json!({"versaende": zeilen}))
}

async fn versand_einzeln(State(a): St, h: HeaderMap, Path(id): Path<u64>) -> Response {
    let s = tor!(a, h, false, Some("versand.lesen"));
    let umfang = s.zugriff.scope("versand.lesen");
    if let Err(r) = versand_gate(&a, &s, id, &umfang).await {
        return r;
    }
    let st = &a.o.store.fuer(s.mandant);
    let c = match st.campaign(id).await {
        Ok(c) => c,
        Err(e) => return store_fehler("Read send", e),
    };
    let bericht = match st.report(id).await {
        Ok(r) => r,
        Err(e) => return store_fehler("Report", e),
    };
    // nl-frei: checked above by `versand_gate`
    let getestet: Option<String> =
        sqlx::query_scalar("SELECT tested_hash FROM campaigns WHERE id = ?")
            .bind(id)
            .fetch_one(st.pool())
            .await
            .unwrap_or(None);
    let audience = st.audience(&c).await.unwrap_or_default();
    let mut v = versand_json(&c, (a.o.clock)());
    v["text"] = json!(c.body_text);
    v["html"] = json!(c.body_html);
    let (blocks, text_manual) = match st.campaign_blocks(id).await {
        Ok(b) => b,
        Err(e) => return store_fehler("Read blocks", e),
    };
    v["blocks"] = blocks
        .and_then(|b| crate::mail_blocks::opened_blocks(&b, &c.status))
        .unwrap_or(Value::Null);
    v["text_manual"] = json!(text_manual);
    let revision = versand::fingerprint(&c);
    v["getestet"] = json!(getestet.as_deref() == Some(revision.as_str()));
    v["revision"] = json!(revision);
    v["saved"] = match st.last_edit(id).await {
        Ok(e) => saved_json(e),
        Err(e) => return store_fehler("Read last change", e),
    };
    // nl-frei: checked above by `versand_gate`
    let (label, config, pause_reason): (Option<String>, Option<String>, Option<String>) =
        sqlx::query_as(
            "SELECT server_label, approved_config, pause_reason FROM campaigns WHERE id = ?",
        )
        .bind(id)
        .fetch_one(st.pool())
        .await
        .unwrap_or_default();
    v["pause_reason"] = json!(pause_reason.filter(|_| c.status == "paused"));
    v["mailserver"] = match st.mailserver_fuer(c.mailserver_id).await {
        Ok(Some(mut m)) => {
            // A released send shows what it was released with.
            if let Some(config) =
                config.and_then(|t| serde_json::from_str::<crate::mailserver::SendConfig>(&t).ok())
            {
                config.apply(&mut m);
            }
            let name = label
                .filter(|_| c.status != "draft")
                .unwrap_or(m.bezeichnung);
            json!({"id": m.id, "bezeichnung": name, "absender_name": m.absender_name,
                   "absender_adresse": m.absender_adresse, "standard": m.default_for_all})
        }
        _ => label.map_or(Value::Null, |name| json!({"id": null, "bezeichnung": name})),
    };
    // Only someone who may open a recipient's page gets the id that links to it.
    let openable = if s.zugriff.has("kontakte.lesen") {
        let scope = s.zugriff.scope("kontakte.lesen");
        match crate::permissions::failed_recipients_in_scope(st, id, &scope).await {
            Ok(ids) => ids,
            Err(e) => return store_fehler("Read report recipients", e),
        }
    } else {
        Default::default()
    };
    let unsubscribed = match st.unsubscribed_after(id).await {
        Ok(n) => n,
        Err(e) => return store_fehler("Bericht", e),
    };
    // Simple statistics: how many it reached, not which addresses failed or why.
    let detailed = s.benutzer.statistics_level == StatisticsLevel::Detailed;
    let listed = if detailed { &bericht.failed[..] } else { &[] };
    let fehl: Vec<Value> = listed
        .iter()
        .map(|f| {
            let mut row = json!({"email": f.email, "grund": versand::grund_einfach(&f.error), "group": f.group});
            if openable.contains(&f.contact_id) {
                row["recipient_id"] = json!(f.contact_id);
            }
            row
        })
        .collect();
    // Sending again to the unreached (card 8F648176): offered for a finished send only. The unclear addresses are named
    // to whoever may send, also in the simple view: the question before sending lists them.
    let not_delivered = bericht.failed_in(versand::FailureGroup::NotDelivered);
    let unclear = bericht.failed_in(versand::FailureGroup::Unclear);
    let resend = if c.status == "done" && (!not_delivered.is_empty() || !unclear.is_empty()) {
        let allowed = s.zugriff.has("versand.freigeben")
            && versand_gate(&a, &s, id, &s.zugriff.scope("versand.freigeben"))
                .await
                .is_ok()
            && tag_draft_gate(st, &s, id, "versand.freigeben")
                .await
                .is_ok();
        json!({"allowed": allowed, "not_delivered": not_delivered.len(), "unclear_count": unclear.len(),
               "unclear": if allowed { unclear } else { vec![] }})
    } else {
        Value::Null
    };
    ok(json!({
        "versand": v,
        "resend": resend,
        "bericht": {"total": bericht.total, "sent": bericht.sent, "pending": bericht.pending, "skipped": bericht.skipped, "failed_deleted": bericht.failed_deleted, "failed": fehl, "failed_count": bericht.failed_count(), "unsubscribed": unsubscribed, "wartet": bericht.wartet, "outage": bericht.outage, "changed_at": bericht.changed_at, "sent_before_change": bericht.sent_before_change, "release_pending": bericht.release_pending},
        "hinweis": versand::hinweis_adressen(listed),
        "empfaenger_bei_freigabe": audience.recipients,
        "without_proof": audience.without_proof,
        "excluded": audience.excluded,
    }))
}

/// Spam assessment of the saved state, for the box „Test und Freigabe“.
async fn campaign_spam_check(State(a): St, h: HeaderMap, Path(id): Path<u64>) -> Response {
    let s = tor!(a, h, false, Some("versand.lesen"));
    if let Err(r) = versand_gate(&a, &s, id, &s.zugriff.scope("versand.lesen")).await {
        return r;
    }
    let st = &a.o.store.fuer(s.mandant);
    let c = match st.campaign(id).await {
        Ok(c) => c,
        Err(e) => return store_fehler("Read send", e),
    };
    match crate::spam_check::assess(st, &c).await {
        Ok(report) => ok(json!(report)),
        Err(e) => store_fehler("Spam estimate", e),
    }
}

// ---------------------------------------------------------------- HTML preview of the mail

// Previews are stored in the table `vorschauen`: with several replicas the `iframe` may fetch the document from another
// one than the one that built it. The page loads it as its own document into an `iframe`: only this way does its own
// policy apply and not that of the UI.
const VORSCHAU_MINUTEN: i64 = 60;
/// This many per person at the same time; another state replaces the oldest one of the same person.
const VORSCHAU_JE_PERSON: u32 = 12;

/// Stores the preview and returns its token. The same content of the same person (e.g. on every progress poll) keeps
/// its address, so the frame does not reload.
async fn vorschau_merken(
    store: &crate::store::Store,
    benutzer: u64,
    html: &str,
    jetzt: DateTime<Utc>,
) -> Result<String, sqlx::Error> {
    // Previews saved at the same moment (before and after in one dialog) can deadlock; the database then drops one
    // statement, and every step here is safe to run again.
    let mut retries = 3;
    loop {
        match save_preview(store, benutzer, html, jetzt).await {
            Err(e)
                if retries > 0
                    && e.as_database_error().and_then(|d| d.code()).as_deref() == Some("40001") =>
            {
                retries -= 1;
            }
            result => return result,
        }
    }
}

async fn save_preview(
    store: &crate::store::Store,
    benutzer: u64,
    html: &str,
    jetzt: DateTime<Utc>,
) -> Result<String, sqlx::Error> {
    let pool = store.pool();
    sqlx::query("DELETE FROM vorschauen WHERE expires_at <= ?")
        .bind(jetzt.naive_utc())
        .execute(pool)
        .await?;
    let vorhanden: Option<String> =
        sqlx::query_scalar("SELECT token FROM vorschauen WHERE user_id = ? AND html = ? LIMIT 1")
            .bind(benutzer)
            .bind(html)
            .fetch_optional(pool)
            .await?;
    let token = vorhanden.unwrap_or_else(links::new_token);
    // REPLACE gives a new `folge`: the row thereby counts as the newest again.
    sqlx::query("REPLACE INTO vorschauen (token, user_id, html, expires_at) VALUES (?, ?, ?, ?)")
        .bind(&token)
        .bind(benutzer)
        .bind(html)
        .bind((jetzt + chrono::Duration::minutes(VORSCHAU_MINUTEN)).naive_utc())
        .execute(pool)
        .await?;
    let grenze: Option<u64> = sqlx::query_scalar(
        "SELECT folge FROM vorschauen WHERE user_id = ? ORDER BY folge DESC LIMIT 1 OFFSET ?",
    )
    .bind(benutzer)
    .bind(VORSCHAU_JE_PERSON)
    .fetch_optional(pool)
    .await?;
    if let Some(grenze) = grenze {
        sqlx::query("DELETE FROM vorschauen WHERE user_id = ? AND folge <= ?")
            .bind(benutzer)
            .bind(grenze)
            .execute(pool)
            .await?;
    }
    Ok(token)
}

/// Policy of the preview page: no script, no forms, no frames; styles in the document and images only via https (as
/// sending allows them); `sandbox` also applies if someone opens the address directly.
const VORSCHAU_CSP: &str = "default-src 'none'; style-src 'unsafe-inline'; img-src https:; font-src https:; \
                            form-action 'none'; base-uri 'self'; frame-ancestors 'self'; sandbox";

#[derive(Deserialize, Default)]
#[serde(default)]
struct VorschauEingabe {
    /// Stored newsletter; without a value a new draft.
    id: Option<u64>,
    betreff: String,
    text: String,
    /// `None` = state from the database, empty = without HTML version.
    html: Option<String>,
    /// Not yet saved audience: tag ids, empty = subscribers; missing = as saved.
    tags: Option<Vec<u64>>,
    tag_match: Option<String>,
    tags_all: Option<Vec<u64>>,
    tags_any: Option<Vec<u64>>,
    tags_none: Option<Vec<u64>>,
}

/// The mail of `c` as it would go out, and the sender; `saved` is the number of the saved campaign, if any.
async fn preview_mail(
    a: &App,
    s: &Sitzung,
    mut c: versand::Campaign,
    saved: Option<u64>,
) -> Result<(crate::mailer::Mail, Option<crate::mailserver::Mailserver>), Response> {
    let st = a.o.store.fuer(s.mandant);
    if c.subject.trim().is_empty() {
        c.subject = "(ohne Betreff)".into();
    }
    if let Some(h) = &c.body_html {
        match crate::mail_blocks::embedded_as_links(
            st.pool(),
            c.mandant_id,
            &a.o.versand.public_url,
            h,
        )
        .await
        {
            Ok(h) => c.body_html = Some(h),
            Err(e) => return Err(store_fehler("Read media", e.into())),
        }
    }
    let f = footer_parts(a, s, &c, saved).await?;
    let mail = versand::vorschau_mail(&f.sender, f.newsletter.liste(), &f.view, &f.base, &f.legal);
    Ok((mail, f.mail_server))
}

/// What the footer below a newsletter depends on.
struct FooterParts {
    sender: String,
    newsletter: crate::abos::Newsletter,
    /// The newsletter as its readers see it (`footer_view`).
    view: versand::Campaign,
    base: String,
    legal: crate::mailer::Legal,
    mail_server: Option<crate::mailserver::Mailserver>,
}

/// The lines of the footer below `c`, with the code instead of the personal link; for the editor.
async fn newsletter_footer(
    a: &App,
    s: &Sitzung,
    c: versand::Campaign,
    saved: Option<u64>,
) -> Result<crate::signup_mails::Footer, Response> {
    let f = footer_parts(a, s, &c, saved).await?;
    let mut footer =
        crate::mailer::reader_footer(&f.sender, f.newsletter.liste(), &f.view, &f.base, "");
    footer.link = crate::mail_blocks::UNSUBSCRIBE_CODE.into();
    if let Some((_, url)) = &mut footer.only_tag {
        *url = "#".into();
    }
    Ok(footer.lines(&f.legal))
}

async fn footer_parts(
    a: &App,
    s: &Sitzung,
    c: &versand::Campaign,
    saved: Option<u64>,
) -> Result<FooterParts, Response> {
    let st = a.o.store.fuer(s.mandant);
    let (base, legal) = match st.customer().await {
        Ok(k) => (
            k.base_url(&a.o.versand.public_url),
            crate::mailer::Legal::of(&k),
        ),
        Err(e) => return Err(store_fehler("read newsletter", e)),
    };
    let ms = match st.mailserver_fuer(c.mailserver_id).await {
        Ok(m) => m,
        Err(e) => return Err(store_fehler("Read mail server", e)),
    };
    let newsletter = match saved {
        Some(id) => st.newsletter_von_versand(id).await,
        // A new draft: the newsletter it would be created in, otherwise the default.
        None => match crate::permissions::target_newsletter(
            &st,
            &s.zugriff.scope("versand.lesen"),
            None,
        )
        .await
        {
            Ok(Some(n)) => a.o.store.newsletter(n).await,
            Ok(None) => st
                .newsletter_liste()
                .await
                .and_then(|l| l.into_iter().next().ok_or(StoreError::NotFound)),
            Err(e) => Err(e),
        },
    };
    let newsletter = match newsletter {
        Ok(n) => n,
        Err(e) => return Err(store_fehler("Read newsletter", e)),
    };
    let ms = ms.map(|m| newsletter.absender(&m));
    let name = match &ms {
        Some(m) => m.absender_name.clone(),
        None => match st.customer().await {
            Ok(k) => k.name,
            Err(e) => return Err(store_fehler("read newsletter", e)),
        },
    };
    let view = match st.footer_view(c).await {
        Ok(v) => v,
        Err(e) => return Err(store_fehler("Read recipient", e)),
    };
    Ok(FooterParts {
        sender: name,
        newsletter,
        view,
        base,
        legal,
        mail_server: ms,
    })
}

/// A draft that is not created yet, for its preview and its footer.
fn new_draft(customer: u64, now: DateTime<Utc>) -> versand::Campaign {
    versand::Campaign {
        id: 0,
        mandant_id: customer,
        subject: String::new(),
        body_text: String::new(),
        body_html: None,
        status: "draft".into(),
        created_at: now.naive_utc(),
        approved_at: None,
        scheduled_at: None,
        finished_at: None,
        mailserver_id: None,
        tag_id: None,
        match_all: false,
        tags: vec![],
    }
}

/// Small preview in the draft list: the saved mail as its own document. It may load nothing at all, so no other
/// server learns that somebody looked at the list; images show as a calm placeholder.
const THUMBNAIL_CSP: &str = "default-src 'none'; style-src 'unsafe-inline'; img-src data:; form-action 'none'; \
                             base-uri 'none'; frame-ancestors 'self'; sandbox allow-same-origin";

/// Marks the document as a preview (the list checks for it).
const THUMBNAIL_HEAD: &str = "<meta charset=\"utf-8\"><meta name=\"mail-thumbnail\"><style>\
    html{overflow:hidden;background:#fff}img{max-width:100%}</style>";

async fn draft_thumbnail(State(a): St, h: HeaderMap, Path(id): Path<u64>) -> Response {
    let s = tor!(a, h, false, Some("versand.lesen"));
    if let Err(r) = versand_gate(&a, &s, id, &s.zugriff.scope("versand.lesen")).await {
        return r;
    }
    let c = match a.o.store.fuer(s.mandant).campaign(id).await {
        Ok(c) => c,
        Err(e) => return store_fehler("Read draft", e),
    };
    let (mail, _) = match preview_mail(&a, &s, c, Some(id)).await {
        Ok(m) => m,
        Err(r) => return r,
    };
    let body = mail.html.unwrap_or_else(|| {
        format!(
            "<pre style=\"font:18px/1.6 sans-serif;white-space:pre-wrap;margin:24px\">{}</pre>",
            crate::util::html_escape(&mail.body)
        )
    });
    let mut r = Html(versand::with_head(
        &crate::thumbnail::with_placeholders(&body),
        THUMBNAIL_HEAD,
    ))
    .into_response();
    let k = r.headers_mut();
    k.insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_static(THUMBNAIL_CSP),
    );
    k.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    r
}

async fn versand_vorschau(State(a): St, h: HeaderMap, body: Bytes) -> Response {
    let s = tor!(a, h, true, Some("versand.lesen"));
    let b: VorschauEingabe = koerper!(body);
    let st = a.o.store.fuer(s.mandant);
    let jetzt = (a.o.clock)();
    let mut c = match b.id {
        Some(id) => {
            if let Err(r) = versand_gate(&a, &s, id, &s.zugriff.scope("versand.lesen")).await {
                return r;
            }
            match st.campaign(id).await {
                Ok(c) => c,
                Err(e) => return store_fehler("Read send", e),
            }
        }
        None => new_draft(s.mandant, jetzt),
    };
    // In the draft the current, also unsaved state counts; afterwards only what is sent.
    if c.status == "draft" {
        if !b.betreff.trim().is_empty() || b.id.is_none() {
            c.subject = b.betreff.clone();
        }
        if !b.text.trim().is_empty() || b.id.is_none() {
            c.body_text = b.text.clone();
        }
        if let Some(html) = &b.html {
            c.body_html = Some(html.clone()).filter(|h| !h.trim().is_empty());
        }
        let set = match versand::TagSet::from_request(
            b.tags.as_deref(),
            b.tag_match.as_deref(),
            [
                b.tags_all.as_deref(),
                b.tags_any.as_deref(),
                b.tags_none.as_deref(),
            ],
        ) {
            Ok(set) => set,
            Err(m) => return fehler(StatusCode::UNPROCESSABLE_ENTITY, m),
        };
        if let Some(set) = set {
            let mut tags = vec![];
            for (bucket, ids) in [("all", &set.all), ("any", &set.any), ("none", &set.none)] {
                for &id in ids {
                    let name = st.tag(id).await.ok().map(|t| t.name);
                    tags.push(versand::CampaignTag {
                        id,
                        name,
                        bucket: bucket.into(),
                    });
                }
            }
            c.set_tags(tags);
        }
    }
    let (mail, ms) = match preview_mail(&a, &s, c, b.id).await {
        Ok(m) => m,
        Err(r) => return r,
    };
    let url = match mail.html.as_deref() {
        Some(html) => {
            let html = versand::vorschau_html(html);
            let token = match vorschau_merken(&a.o.store, s.benutzer.id, &html, jetzt).await {
                Ok(t) => t,
                Err(e) => return failure("Save preview", e),
            };
            Some(format!("/admin/preview/{token}"))
        }
        None => None,
    };
    ok(json!({
        "betreff": mail.subject,
        "absender": ms.map(|m| format!("{} <{}>", m.absender_name, m.absender_adresse)),
        "text": mail.body,
        "hat_html": url.is_some(),
        "url": url,
    }))
}

/// A mail without HTML as a small document.
pub(crate) fn text_document(text: &str) -> String {
    format!(
        "<!doctype html><meta charset=\"utf-8\"><body style=\"font-family:sans-serif;white-space:pre-wrap;\
         padding:16px\">{}</body>",
        crate::util::html_escape(text)
    )
}

/// The mail HTML as its own document for the `iframe`; only for the person who requested it.
async fn vorschau_seite(State(a): St, h: HeaderMap, Path(token): Path<String>) -> Response {
    stored_preview(&a, &h, &token, Some(VORSCHAU_CSP)).await
}

/// Preview of a reader page (card 336C5489): the reader app itself, so it runs under the normal policy of the
/// program's pages (its own scripts, no inline styles).
/// Policy of the reader pages, except that the admin may show the preview in a frame next to the editor.
const PAGE_PREVIEW_CSP: &str = "default-src 'none'; script-src 'self'; style-src 'self'; img-src 'self' data:; \
                                connect-src 'self'; frame-src 'self'; manifest-src 'self'; form-action 'self'; \
                                base-uri 'none'; frame-ancestors 'self'";

async fn page_preview_document(State(a): St, h: HeaderMap, Path(token): Path<String>) -> Response {
    stored_preview(&a, &h, &token, Some(PAGE_PREVIEW_CSP)).await
}

async fn stored_preview(
    a: &App,
    h: &HeaderMap,
    token: &str,
    csp: Option<&'static str>,
) -> Response {
    let html = match stored_html(a, h, token).await {
        Ok(h) => h,
        Err(r) => return r,
    };
    let mut r = Html(html).into_response();
    let k = r.headers_mut();
    if let Some(csp) = csp {
        k.insert(
            header::CONTENT_SECURITY_POLICY,
            preview_csp(csp, &a.o.public_url),
        );
    }
    k.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    r
}

/// A local installation on plain http serves its own images that way; the preview shows them like the sent mail.
fn preview_csp(csp: &'static str, public_url: &str) -> HeaderValue {
    let own = public_url.trim_end_matches('/');
    own.starts_with("http://")
        .then(|| csp.replace("img-src https:;", &format!("img-src https: {own};")))
        .and_then(|v| HeaderValue::from_str(&v).ok())
        .unwrap_or_else(|| HeaderValue::from_static(csp))
}

/// The HTML of a stored preview of the signed-in person (also the marked mail of "Text ändern").
async fn stored_html(a: &App, h: &HeaderMap, token: &str) -> Result<String, Response> {
    let jetzt = (a.o.clock)();
    let s = match benutzer::sitzung(&a.o.store, &cookie_token(h), jetzt).await {
        Ok(Some(s)) => s,
        Ok(None) => return Err(fehler(StatusCode::UNAUTHORIZED, "sitzung")),
        Err(e) => return Err(failure("Read session", e)),
    };
    let html: Option<String> = match sqlx::query_scalar(
        "SELECT html FROM vorschauen WHERE token = ? AND user_id = ? AND expires_at > ?",
    )
    .bind(token)
    .bind(s.benutzer.id)
    .bind(jetzt.naive_utc())
    .fetch_optional(a.o.store.pool())
    .await
    {
        Ok(h) => h,
        Err(e) => return Err(failure("Read preview", e)),
    };
    html.ok_or_else(|| fehler(StatusCode::NOT_FOUND, "Nicht gefunden."))
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Entwurf {
    betreff: String,
    text: String,
    html: Option<String>,
    /// For which newsletter (ID) the send is; without a value the standard one. Only on creation.
    newsletter: Option<u64>,
    /// Audience: tag ids, empty = subscribers; missing = unchanged.
    tags: Option<Vec<u64>>,
    /// Several tags: "all" (and) or "any" (or).
    tag_match: Option<String>,
    /// The three buckets instead of `tags`: all of them, at least one of them, none of them.
    tags_all: Option<Vec<u64>>,
    tags_any: Option<Vec<u64>>,
    tags_none: Option<Vec<u64>>,
    /// Revision the change was written on; a save on an older one is refused. Missing = write regardless.
    base: Option<String>,
    /// Blocks of the mail builder; the program builds HTML (and text) from them. Missing or null = HTML as sent.
    blocks: Option<Value>,
    /// The text version is the person's own (with blocks); otherwise it follows the blocks.
    text_manual: bool,
    /// Saved with the button or Ctrl/Cmd+S, not by itself: the saved state is kept as a version, whatever the time.
    #[serde(default)]
    pressed: bool,
}

/// Checks the chosen tags of a draft: right, customer and the buckets. `None` = leave the audience.
async fn audience_choice(
    st: &crate::store::Store,
    s: &Sitzung,
    b: &Entwurf,
) -> Result<Option<versand::TagSet>, Response> {
    let set = versand::TagSet::from_request(
        b.tags.as_deref(),
        b.tag_match.as_deref(),
        [
            b.tags_all.as_deref(),
            b.tags_any.as_deref(),
            b.tags_none.as_deref(),
        ],
    )
    .map_err(|m| {
        api(
            StatusCode::UNPROCESSABLE_ENTITY,
            json!({"fehler": m, "feld": "tags"}),
        )
    })?;
    let Some(set) = set else {
        return Ok(None);
    };
    if !set.is_empty() {
        tag_send_allowed(s, "versand.bearbeiten")?;
    }
    for t in set.ids() {
        if let Err(e) = st.tag(t).await {
            return Err(store_fehler("Read tag", e));
        }
    }
    Ok(Some(set))
}

/// Tags belong to the whole customer: sending to one needs the right for all newsletters.
fn tag_send_allowed(s: &Sitzung, right: &'static str) -> Result<(), Response> {
    if s.zugriff.scope(right) == Scope::All {
        return Ok(());
    }
    Err(fehler(
        StatusCode::FORBIDDEN,
        "An einen Tag senden darf nur, wer dieses Recht für alle Newsletter hat.",
    ))
}

/// Guard for actions on an existing draft that goes to a tag.
async fn tag_draft_gate(
    st: &crate::store::Store,
    s: &Sitzung,
    id: u64,
    right: &'static str,
) -> Result<(), Response> {
    match st.campaign(id).await {
        Ok(c) if c.tag_id.is_some() => tag_send_allowed(s, right),
        Ok(_) => Ok(()),
        Err(e) => Err(store_fehler("Read send", e)),
    }
}

/// Not yet saved choice whose recipients the draft wants to know: `?ids=1,2&match=all&versand=7`. The draft says which
/// newsletter's subscribers count.
#[derive(Deserialize, Default)]
#[serde(default)]
struct TagSelection {
    /// The older choice: ids with the word in `match`.
    ids: String,
    r#match: Option<String>,
    /// The three buckets, ids separated by commas.
    all: String,
    any: String,
    none: String,
    versand: Option<u64>,
}

/// The tags a draft can go to, each with the number of recipients, plus the number for a selection.
async fn campaign_tags(State(a): St, h: HeaderMap, Query(q): Query<TagSelection>) -> Response {
    let s = tor!(a, h, false, Some("versand.bearbeiten"));
    if s.zugriff.scope("versand.bearbeiten") != Scope::All {
        return ok(json!({"allowed": false, "tags": []}));
    }
    let st = a.o.store.fuer(s.mandant);
    let tags = match st.tags(&Scope::All).await {
        Ok(t) => t,
        Err(e) => return failure("Read tags", e),
    };
    let mut rows = vec![];
    for t in &tags {
        let one = versand::TagSet::legacy(&[t.id], false);
        match st.tag_counts(&one, q.versand).await {
            Ok(n) => rows.push(
                json!({"id": t.id, "name": t.name, "recipients": n.recipients,
                                      "without_proof": n.without_proof}),
            ),
            Err(e) => return failure("Count recipients", e),
        }
    }
    // Only tags of this customer are counted.
    let own = |list: &str| -> Vec<u64> {
        list.split(',')
            .filter_map(|id| id.parse().ok())
            .filter(|id| tags.iter().any(|t| t.id == *id))
            .collect()
    };
    let set = if q.all.is_empty() && q.any.is_empty() && q.none.is_empty() {
        versand::TagSet::legacy(&own(&q.ids), q.r#match.as_deref() == Some("all"))
    } else {
        versand::TagSet {
            all: own(&q.all),
            any: own(&q.any),
            none: own(&q.none),
        }
    };
    let set = match set.checked() {
        Ok(set) => set,
        Err(m) => return fehler(StatusCode::UNPROCESSABLE_ENTITY, m),
    };
    let sentence = versand::Campaign::sentence(
        [("all", &set.all), ("any", &set.any), ("none", &set.none)]
            .into_iter()
            .flat_map(|(bucket, ids)| ids.iter().map(move |id| (bucket, *id)))
            .map(|(bucket, id)| versand::CampaignTag {
                id,
                name: tags.iter().find(|t| t.id == id).map(|t| t.name.clone()),
                bucket: bucket.into(),
            })
            .collect(),
    );
    let selection = match st.tag_counts(&set, q.versand).await {
        Ok(n) => {
            json!({"recipients": n.recipients, "without_proof": n.without_proof, "excluded": n.excluded,
                   "sentence": sentence})
        }
        Err(e) => return failure("Count recipients", e),
    };
    ok(json!({"allowed": true, "tags": rows, "selection": selection}))
}

fn entwurf_pruefen(b: &Entwurf, public_url: &str) -> Result<(), Response> {
    if b.betreff.trim().is_empty() {
        return Err(api(
            StatusCode::UNPROCESSABLE_ENTITY,
            json!({"fehler": "Bitte einen Betreff eingeben.", "feld": "betreff"}),
        ));
    }
    if b.text.trim().is_empty() {
        return Err(api(
            StatusCode::UNPROCESSABLE_ENTITY,
            json!({"fehler": "Bitte einen Text eingeben.", "feld": "text"}),
        ));
    }
    // HTML built from blocks follows its own rules (`mail_blocks`); the image rule is for pasted HTML.
    if let Some(h) = &b.html
        && b.blocks.as_ref().is_none_or(Value::is_null)
        && !crate::media::images_allowed(h, public_url)
    {
        return Err(api(
            StatusCode::UNPROCESSABLE_ENTITY,
            json!({"fehler": crate::media::IMAGE_RULE_MESSAGE, "feld": "html"}),
        ));
    }
    Ok(())
}

async fn versand_anlegen(State(a): St, h: HeaderMap, body: Bytes) -> Response {
    let s = tor!(a, h, true, Some("versand.bearbeiten"));
    let mut b: Entwurf = koerper!(body);
    let (blocks, text_manual) = match mail_editor::apply_blocks(
        &a.o.store.fuer(s.mandant),
        &a.o.public_url,
        b.blocks.as_ref(),
        &mut b.text,
        &mut b.html,
        b.text_manual,
    )
    .await
    {
        Ok(v) => v,
        Err(r) => return r,
    };
    if let Err(r) = entwurf_pruefen(&b, &a.o.public_url) {
        return r;
    }
    let ziel = match ziel_pruefen(&a, &s, "versand.bearbeiten", b.newsletter).await {
        Ok(n) => n,
        Err(r) => return r,
    };
    let html = b.html.as_deref().filter(|h| !h.trim().is_empty());
    let st = a.o.store.fuer(s.mandant);
    let choice = match audience_choice(&st, &s, &b).await {
        Ok(c) => c,
        Err(r) => return r,
    };
    let created = match st
        .create_campaign_fuer(b.betreff.trim(), &b.text, html, ziel, (a.o.clock)())
        .await
    {
        Ok(id) => match &choice {
            Some(set) => st.set_campaign_tags(id, set).await.map(|()| id),
            None => Ok(id),
        },
        Err(e) => Err(e),
    };
    let created = match created {
        Ok(id) => st
            .set_campaign_blocks(id, blocks.as_deref(), text_manual)
            .await
            .map(|()| id),
        Err(e) => Err(e),
    };
    match created {
        Ok(id) => {
            mark_edited(&a, &s, &st, id).await;
            log(&a, &s, "versand.anlegen", ("campaign", Some(id)), "").await;
            ok(json!({"id": id}))
        }
        Err(StoreError::State(t)) => fehler(StatusCode::UNPROCESSABLE_ENTITY, &t),
        Err(e) => store_fehler("Create draft", e),
    }
}

async fn versand_aendern(State(a): St, h: HeaderMap, Path(id): Path<u64>, body: Bytes) -> Response {
    let s = tor!(a, h, true, Some("versand.bearbeiten"));
    if let Err(r) = versand_gate(&a, &s, id, &s.zugriff.scope("versand.bearbeiten")).await {
        return r;
    }
    let mut b: Entwurf = koerper!(body);
    let st = a.o.store.fuer(s.mandant);
    let (blocks, text_manual) = match mail_editor::apply_blocks(
        &st,
        &a.o.public_url,
        b.blocks.as_ref(),
        &mut b.text,
        &mut b.html,
        b.text_manual,
    )
    .await
    {
        Ok(v) => v,
        Err(r) => return r,
    };
    if let Err(r) = entwurf_pruefen(&b, &a.o.public_url) {
        return r;
    }
    let html = b.html.as_deref().filter(|h| !h.trim().is_empty());
    if let Err(r) = tag_draft_gate(&st, &s, id, "versand.bearbeiten").await {
        return r;
    }
    let choice = match audience_choice(&st, &s, &b).await {
        Ok(c) => c,
        Err(r) => return r,
    };
    let current = match st.campaign(id).await {
        Ok(c) => c,
        Err(e) => return store_fehler("Change draft", e),
    };
    // Written on an older version: keep what is there and say who changed it.
    if b.base
        .as_deref()
        .is_some_and(|base| base != versand::fingerprint(&current))
    {
        return draft_conflict(&st, id).await;
    }
    if choice.is_some() && current.status == "paused" {
        return fehler(
            StatusCode::CONFLICT,
            "Beim angehaltenen Versand bleiben die Empfänger; ändern lassen sich Betreff und Text.",
        );
    }
    // What was there before stays as an earlier version (`draft_versions`).
    if let Err(e) = st
        .keep_version(
            id,
            crate::draft_versions::Reason::Save {
                by: Some(s.benutzer.id),
                has_blocks: blocks.is_some(),
            },
            (a.o.clock)(),
        )
        .await
    {
        return store_fehler("Change draft", e);
    }
    let seen = b.base.is_some().then_some(&current);
    let mut saved = st
        .update_campaign_if_unchanged(id, b.betreff.trim(), &b.text, html, seen)
        .await;
    if matches!(saved, Ok(true))
        && let Some(set) = &choice
    {
        saved = st.set_campaign_tags(id, set).await.map(|()| true);
    }
    if matches!(saved, Ok(true)) {
        saved = st
            .set_campaign_blocks(id, blocks.as_deref(), text_manual)
            .await
            .map(|()| true);
    }
    match saved {
        Ok(true) => {}
        Ok(false) => return draft_conflict(&st, id).await,
        Err(e) => return store_fehler("Change draft", e),
    }
    // Saving what is already there is no change: who saved last stays.
    if !matches!(st.campaign(id).await, Ok(c) if versand::fingerprint(&c) == versand::fingerprint(&current))
    {
        mark_edited(&a, &s, &st, id).await;
        log_draft_change(&a, &s, id).await;
    }
    // "Speichern" pressed: the stored state is kept as a version, even if the draft saved itself a moment ago.
    if b.pressed
        && let Err(e) = st
            .keep_version(id, crate::draft_versions::Reason::Pressed, (a.o.clock)())
            .await
    {
        return store_fehler("Change draft", e);
    }
    match draft_state(&st, id).await {
        Ok(state) => ok(state),
        Err(e) => store_fehler("Read draft", e),
    }
}

/// Earlier versions of a draft (`draft_versions`), newest first.
async fn draft_versions_list(State(a): St, h: HeaderMap, Path(id): Path<u64>) -> Response {
    let s = tor!(a, h, false, Some("versand.lesen"));
    if let Err(r) = versand_gate(&a, &s, id, &s.zugriff.scope("versand.lesen")).await {
        return r;
    }
    match a.o.store.fuer(s.mandant).draft_versions(id).await {
        Ok(v) => ok(json!({"versions": v})),
        Err(e) => store_fehler("Read earlier versions", e),
    }
}

/// One earlier version with its content.
async fn draft_version_read(
    State(a): St,
    h: HeaderMap,
    Path((id, version)): Path<(u64, u64)>,
) -> Response {
    let s = tor!(a, h, false, Some("versand.lesen"));
    if let Err(r) = versand_gate(&a, &s, id, &s.zugriff.scope("versand.lesen")).await {
        return r;
    }
    match a.o.store.fuer(s.mandant).draft_version(id, version).await {
        Ok(v) => ok(json!(v)),
        Err(StoreError::NotFound) => fehler(
            StatusCode::NOT_FOUND,
            "Diese frühere Fassung gibt es nicht (mehr).",
        ),
        Err(e) => store_fehler("Read earlier version", e),
    }
}

/// Brings an earlier version back; the content until now becomes an earlier version itself.
#[derive(Deserialize, Default)]
#[serde(default)]
struct VersionChoice {
    version: u64,
}

async fn draft_version_restore(
    State(a): St,
    h: HeaderMap,
    Path(id): Path<u64>,
    body: Bytes,
) -> Response {
    let s = tor!(a, h, true, Some("versand.bearbeiten"));
    let VersionChoice { version } = koerper!(body);
    if let Err(r) = versand_gate(&a, &s, id, &s.zugriff.scope("versand.bearbeiten")).await {
        return r;
    }
    let st = a.o.store.fuer(s.mandant);
    if let Err(r) = tag_draft_gate(&st, &s, id, "versand.bearbeiten").await {
        return r;
    }
    match st.restore_version(id, version, (a.o.clock)()).await {
        Ok(()) => {}
        Err(StoreError::NotFound) => {
            return fehler(
                StatusCode::NOT_FOUND,
                "Diese frühere Fassung gibt es nicht (mehr).",
            );
        }
        Err(e) => return store_fehler("Restore earlier version", e),
    }
    mark_edited(&a, &s, &st, id).await;
    log(
        &a,
        &s,
        "versand.version_restore",
        ("campaign", Some(id)),
        "",
    )
    .await;
    match draft_state(&st, id).await {
        Ok(state) => ok(state),
        Err(e) => store_fehler("Read draft", e),
    }
}

async fn draft_conflict(st: &crate::store::Store, id: u64) -> Response {
    let saved = st
        .last_edit(id)
        .await
        .map(saved_json)
        .unwrap_or(Value::Null);
    api(
        StatusCode::CONFLICT,
        json!({
            "fehler": "Der Entwurf wurde inzwischen geändert. Ihre Fassung ist nicht gespeichert.",
            "conflict": saved,
        }),
    )
}

#[derive(Default, Deserialize)]
struct DraftChoice {
    ids: Vec<u64>,
    #[serde(default)]
    confirm: bool,
}

/// Deletes drafts for good, one or several; released and sent campaigns stay.
async fn drafts_delete(State(a): St, h: HeaderMap, body: Bytes) -> Response {
    let s = tor!(a, h, true, Some("versand.bearbeiten"));
    let b: DraftChoice = koerper!(body);
    if !b.confirm || b.ids.is_empty() || b.ids.len() > 200 {
        return fehler(
            StatusCode::UNPROCESSABLE_ENTITY,
            "Bitte wählen Sie höchstens 200 Entwürfe und bestätigen Sie das Löschen.",
        );
    }
    let deletion =
        a.o.store
            .fuer(s.mandant)
            .delete_drafts(
                &b.ids,
                &s.zugriff.scope("versand.bearbeiten"),
                true,
                (Some(s.benutzer.id), "web"),
                (a.o.clock)(),
            )
            .await;
    match deletion {
        Ok(d) => match d.refusal() {
            Some(why) => fehler(StatusCode::FORBIDDEN, &why),
            None => ok(json!({"deleted": d.drafts, "skipped": d.skipped, "missing": d.missing})),
        },
        Err(e) => store_fehler("Delete drafts", e),
    }
}

/// A released send stays as it was; its content becomes a new draft.
async fn campaign_copy(State(a): St, h: HeaderMap, Path(id): Path<u64>) -> Response {
    let s = tor!(a, h, true, Some("versand.bearbeiten"));
    if let Err(r) = versand_gate(&a, &s, id, &s.zugriff.scope("versand.bearbeiten")).await {
        return r;
    }
    let st = a.o.store.fuer(s.mandant);
    if let Err(r) = tag_draft_gate(&st, &s, id, "versand.bearbeiten").await {
        return r;
    }
    match st.copy_campaign(id, (a.o.clock)()).await {
        Ok(copy) => {
            log(&a, &s, "campaign.copy", ("campaign", Some(copy)), "").await;
            ok(json!({"id": copy}))
        }
        Err(e) => store_fehler("Copy campaign", e),
    }
}

async fn versand_test(State(a): St, h: HeaderMap, Path(id): Path<u64>) -> Response {
    let s = tor!(a, h, true, Some("versand.bearbeiten"));
    if let Err(r) = versand_gate(&a, &s, id, &s.zugriff.scope("versand.bearbeiten")).await {
        return r;
    }
    // Test mails only go to one's own address; a value in the body is ignored.
    let an = s.benutzer.email.clone();
    let st = a.o.store.fuer(s.mandant);
    if let Err(r) = tag_draft_gate(&st, &s, id, "versand.bearbeiten").await {
        return r;
    }
    // Prompt only where a mail really goes out; otherwise `send_test` names the reason (approval, mail server).
    let mut klick = None;
    if let Ok(c) = st.campaign(id).await
        && (c.status == "draft" || c.status == "paused")
        && let Ok(Some(ms)) = st.mailserver_fuer(c.mailserver_id).await
    {
        klick = Some(mail_prompt!(
            a,
            s,
            h,
            "versand-test",
            // Per version: a test mail of the changed draft right after the last one is not a double click.
            format!("{id}:{}", versand::fingerprint(&c)),
            MailPrompt {
                kind: "Test-Mail",
                content: "Der Entwurf zur Ansicht, mit dem Code zum Senden. Sie geht nur an Sie.".into(),
                to: an.clone(),
                subject: format!("[Test] {}", c.subject),
                sender: MailPrompt::sender_of(&ms),
                valid_for: None,
                note: Some(
                    if c.status == "paused" {
                        "Nichts geht an Empfänger. Erst „Fortsetzen“ mit dem Code aus dieser Mail schickt den Rest."
                    } else {
                        "Nichts geht an Empfänger. Erst „Senden“ mit dem Code aus dieser Mail schickt den \
                         Newsletter."
                    }
                    .into(),
                ),
                button: "Test-Mail senden",
            }
        ));
    }
    let sent = versand::send_test(
        versand::CodeEntry::DraftField,
        &st,
        a.o.mailer.as_ref(),
        &a.o.versand,
        id,
        &an,
    );
    match sent.await {
        Ok((_, empfaenger)) => {
            if let Some(k) = klick {
                k.done();
            }
            log(&a, &s, "versand.test", ("campaign", Some(id)), "").await;
            let warning = st.campaign_sender_warning(id).await.ok().flatten();
            ok(json!({"an": an, "empfaenger_bei_freigabe": empfaenger, "sender_warning": warning}))
        }
        Err(t) if t == StoreError::NotFound.to_string() => {
            fehler(StatusCode::NOT_FOUND, "Nicht gefunden.")
        }
        Err(t) => fehler(StatusCode::CONFLICT, &t),
    }
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Code {
    code: String,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Release {
    code: String,
    /// Chosen time (German time without an offset); absent = now.
    send_at: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Schedule {
    send_at: Option<String>,
}

fn send_time(text: Option<&str>) -> Result<Option<DateTime<Utc>>, Response> {
    match text.map(str::trim).filter(|t| !t.is_empty()) {
        None => Ok(None),
        Some(t) => crate::german_time::parse_send_time(t)
            .map(Some)
            .ok_or_else(|| {
                let why = crate::german_time::skipped_send_time(t);
                fehler(
                    StatusCode::BAD_REQUEST,
                    why.as_deref()
                        .unwrap_or("Bitte Tag und Uhrzeit vollständig angeben."),
                )
            }),
    }
}

async fn versand_freigeben(
    State(a): St,
    h: HeaderMap,
    Path(id): Path<u64>,
    body: Bytes,
) -> Response {
    let s = tor!(a, h, true, Some("versand.freigeben"));
    if let Err(r) = versand_gate(&a, &s, id, &s.zugriff.scope("versand.freigeben")).await {
        return r;
    }
    let b: Release = koerper!(body);
    let send_at = match send_time(b.send_at.as_deref()) {
        Ok(t) => t,
        Err(r) => return r,
    };
    if let Err(r) = tag_draft_gate(&a.o.store.fuer(s.mandant), &s, id, "versand.freigeben").await {
        return r;
    }
    let st = a.o.store.fuer(s.mandant);
    match st
        .approve_tested_campaign(id, b.code.trim(), (a.o.clock)(), send_at)
        .await
    {
        Ok(n) => {
            log(
                &a,
                &s,
                "versand.freigeben",
                ("campaign", Some(id)),
                &format!("{n} {}", if n == 1 { "Sendung" } else { "Sendungen" }),
            )
            .await;
            if let Some(at) = send_at {
                log(
                    &a,
                    &s,
                    "campaign.schedule",
                    ("campaign", Some(id)),
                    &moment(at),
                )
                .await;
            }
            let warning = st.campaign_sender_warning(id).await.ok().flatten();
            ok(
                json!({"sendungen": n, "sender_warning": warning, "scheduled_at": send_at.map(|t| t.naive_utc())}),
            )
        }
        Err(e) => store_fehler("Approve", e),
    }
}

async fn campaign_reschedule(
    State(a): St,
    h: HeaderMap,
    Path(id): Path<u64>,
    body: Bytes,
) -> Response {
    let s = tor!(a, h, true, Some("versand.freigeben"));
    if let Err(r) = versand_gate(&a, &s, id, &s.zugriff.scope("versand.freigeben")).await {
        return r;
    }
    let b: Schedule = koerper!(body);
    let send_at = match send_time(b.send_at.as_deref()) {
        Ok(t) => t,
        Err(r) => return r,
    };
    let st = a.o.store.fuer(s.mandant);
    if let Err(r) = tag_draft_gate(&st, &s, id, "versand.freigeben").await {
        return r;
    }
    match st.reschedule_send(id, send_at, (a.o.clock)()).await {
        Ok(()) => {
            let details = send_at.map_or_else(|| "sofort".to_string(), moment);
            log(
                &a,
                &s,
                "campaign.reschedule",
                ("campaign", Some(id)),
                &details,
            )
            .await;
            ok(json!({"scheduled_at": send_at.map(|t| t.naive_utc())}))
        }
        Err(e) => store_fehler("Change the send time", e),
    }
}

async fn campaign_cancel(State(a): St, h: HeaderMap, Path(id): Path<u64>) -> Response {
    let s = tor!(a, h, true, Some("versand.freigeben"));
    if let Err(r) = versand_gate(&a, &s, id, &s.zugriff.scope("versand.freigeben")).await {
        return r;
    }
    let st = a.o.store.fuer(s.mandant);
    if let Err(r) = tag_draft_gate(&st, &s, id, "versand.freigeben").await {
        return r;
    }
    match st.cancel_send(id, (a.o.clock)()).await {
        Ok(()) => {
            log(&a, &s, "campaign.cancel", ("campaign", Some(id)), "").await;
            ok(json!({}))
        }
        Err(e) => store_fehler("Cancel the planned send", e),
    }
}

fn moment(at: DateTime<Utc>) -> String {
    crate::german_time::german_moment(at)
}

async fn versand_anhalten(State(a): St, h: HeaderMap, Path(id): Path<u64>) -> Response {
    let s = tor!(a, h, true, Some("versand.freigeben"));
    if let Err(r) = versand_gate(&a, &s, id, &s.zugriff.scope("versand.freigeben")).await {
        return r;
    }
    match a.o.store.fuer(s.mandant).pause_campaign(id).await {
        Ok(()) => {
            log(&a, &s, "versand.anhalten", ("campaign", Some(id)), "").await;
            ok(json!({"ergebnis": "angehalten"}))
        }
        Err(e) => store_fehler("Pause", e),
    }
}

async fn versand_fortsetzen(
    State(a): St,
    h: HeaderMap,
    Path(id): Path<u64>,
    body: Bytes,
) -> Response {
    let s = tor!(a, h, true, Some("versand.freigeben"));
    if let Err(r) = versand_gate(&a, &s, id, &s.zugriff.scope("versand.freigeben")).await {
        return r;
    }
    // Only needed if the text was changed while the send was paused.
    let b: Code = koerper!(body);
    let code = Some(b.code.trim());
    match a.o.store.fuer(s.mandant).resume_campaign(id, code).await {
        Ok(()) => {
            log(&a, &s, "versand.fortsetzen", ("campaign", Some(id)), "").await;
            ok(json!({"ergebnis": "fortgesetzt"}))
        }
        Err(e) => store_fehler("Resume", e),
    }
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Resend {
    include_unclear: bool,
}

async fn campaign_resend(State(a): St, h: HeaderMap, Path(id): Path<u64>, body: Bytes) -> Response {
    let s = tor!(a, h, true, Some("versand.freigeben"));
    if let Err(r) = versand_gate(&a, &s, id, &s.zugriff.scope("versand.freigeben")).await {
        return r;
    }
    let st = a.o.store.fuer(s.mandant);
    if let Err(r) = tag_draft_gate(&st, &s, id, "versand.freigeben").await {
        return r;
    }
    let b: Resend = koerper!(body);
    let sent = versand::resend_unreached(&st, &*a.o.mailer, id, b.include_unclear, (a.o.clock)());
    match sent.await {
        Ok(recipients) => {
            let details = if b.include_unclear {
                format!("{recipients} Empfänger, Unklare mitgeschickt")
            } else {
                format!("{recipients} Empfänger")
            };
            log(&a, &s, "campaign.resend", ("campaign", Some(id)), &details).await;
            ok(json!({"recipients": recipients}))
        }
        Err(e) => store_fehler("Send again", e),
    }
}

// ---------------------------------------------------------------- Import

#[derive(Deserialize, Default)]
#[serde(default)]
struct ImportDatei {
    art: String,
    name: String,
    inhalt: String,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct ImportAuftrag {
    dateien: Vec<ImportDatei>,
    zeitzone: String,
    ohne_bestaetigung_ueberspringen: bool,
    ausfuehren: bool,
    /// For which newsletter (ID) is imported; without a value the standard one.
    newsletter: Option<u64>,
}

/// Reads the uploaded files; the second list names what a ZIP holds but is not imported.
fn read_import_files(
    files: &[ImportDatei],
    tz: chrono_tz::Tz,
) -> Result<(Vec<import::Gelesen>, Vec<String>), String> {
    let mut gelesen = vec![];
    let mut ausgelassen = vec![];
    for d in files {
        let name: String = d
            .name
            .chars()
            .filter(|c| !c.is_control())
            .take(100)
            .collect();
        // The ZIP is binary and therefore comes as Base64.
        if d.art == "zip" {
            let daten = base64::engine::general_purpose::STANDARD
                .decode(&d.inhalt)
                .map_err(|_| format!("{name}: Datei nicht lesbar"))?;
            let e = import::zip_lesen(&name, &daten, tz)?;
            gelesen.extend(e.dateien);
            ausgelassen.extend(e.ausgelassen);
        } else {
            let art = match d.art.as_str() {
                "angemeldet" => import::Art::Angemeldet,
                "abgemeldet" => import::Art::Abgemeldet,
                "bereinigt" => import::Art::Bereinigt,
                _ => return Err("Unbekannte Art der Datei.".into()),
            };
            gelesen.push(import::lesen(art, &name, d.inhalt.as_bytes(), tz)?);
        }
        import::check_row_total(&name, &gelesen)?;
    }
    Ok((gelesen, ausgelassen))
}

async fn import_lauf(State(a): St, h: HeaderMap, body: Bytes) -> Response {
    let s = tor!(a, h, true, Some("import.ausfuehren"));
    let b: ImportAuftrag = koerper!(body);
    let ziel = match ziel_pruefen(&a, &s, "import.ausfuehren", b.newsletter).await {
        Ok(n) => n,
        Err(r) => return r,
    };
    if b.dateien.is_empty() {
        return fehler(
            StatusCode::UNPROCESSABLE_ENTITY,
            "Bitte mindestens eine Datei wählen.",
        );
    }
    let tz: chrono_tz::Tz = if b.zeitzone.is_empty() {
        import::DEFAULT_TIMEZONE
    } else {
        match b.zeitzone.parse() {
            Ok(t) => t,
            Err(_) => return fehler(StatusCode::UNPROCESSABLE_ENTITY, "Unbekannte Zeitzone."),
        }
    };
    // Unpacking and reading is CPU work: keep it off the threads that serve requests.
    let files = b.dateien;
    let read = tokio::task::spawn_blocking(move || read_import_files(&files, tz)).await;
    let (gelesen, ausgelassen) = match read {
        Ok(Ok(v)) => v,
        Ok(Err(t)) => return fehler(StatusCode::UNPROCESSABLE_ENTITY, &t),
        Err(e) => return failure("Read import", e),
    };
    let opt = import::Optionen {
        einwilligung_version: import::SOURCE.into(),
        ohne_bestaetigung_ueberspringen: b.ohne_bestaetigung_ueberspringen,
        ausfuehren: b.ausfuehren,
        umfang: s.zugriff.scope("import.ausfuehren"),
        ziel: Some(ziel),
        tags: import::TagRights::of(&s.zugriff),
    };
    let (doubts, unchecked) =
        import::domain_doubts(&a.o.installation.address_check, &gelesen).await;
    let st = a.o.store.fuer(s.mandant);
    match import::importieren(&st, gelesen, &opt, (a.o.clock)()).await {
        Ok(mut bericht) => {
            bericht.domain_doubts = doubts;
            bericht.domains_unchecked = unchecked;
            bericht.ausgelassen = ausgelassen;
            if b.ausfuehren {
                let neu: u64 = bericht.neu.values().sum();
                let ge: u64 = bericht.geaendert.values().sum();
                log(
                    &a,
                    &s,
                    "import.ausfuehren",
                    ("import", None),
                    &format!(
                        "{neu} neue Adressen, {ge} geändert, {} ergänzt",
                        bericht.supplemented
                    ),
                )
                .await;
            }
            let mut v = serde_json::to_value(&bericht).unwrap_or(Value::Null);
            v["text"] = json!(bericht.text());
            ok(v)
        }
        Err(e) => store_fehler("Import", e),
    }
}

// ---------------------------------------------------------------- Users and groups

async fn benutzer_liste(State(a): St, h: HeaderMap) -> Response {
    let s = tor!(a, h, false, Some("benutzer.verwalten"));
    let st = a.o.store.fuer(s.mandant);
    let liste = match benutzer::liste(&st).await {
        Ok(l) => l,
        Err(e) => return failure("Read user", e),
    };
    let roles = match benutzer::roles(&st).await {
        Ok(r) => r,
        Err(e) => return failure("read roles", e),
    };
    let people: Vec<u64> = liste.iter().map(|b| b.id).collect();
    let role_ids: Vec<u64> = roles.iter().map(|r| r.id).collect();
    let reach = match benutzer::reach(&st, s.benutzer.id, &people, &role_ids).await {
        Ok(r) => r,
        Err(e) => return failure("Read rights", e),
    };
    let locked: serde_json::Map<String, Value> = roles
        .iter()
        .filter_map(|r| Some((r.name.clone(), json!(reach.locked.get(&r.id)?))))
        .collect();
    let names: Vec<&str> = roles.iter().map(|r| r.name.as_str()).collect();
    let verwalter = match benutzer::verwalter_ids(&st).await {
        Ok(v) => v,
        Err(e) => return failure("Read user", e),
    };
    let mehrere = match customer::active(&st).await {
        Ok(l) => l.len() > 1,
        Err(e) => return failure("read newsletters", e),
    };
    // Offer blocking only where it works; otherwise the reason is shown next to it.
    let liste: Vec<Value> = liste
        .into_iter()
        .map(|b| {
            let grund = if b.id == s.benutzer.id {
                Some("Sich selbst kann man nicht sperren.")
            } else if mehrere && !s.benutzer.superadmin && (b.superadmin || b.kunden > 1) {
                Some("Hat auch Zugang bei anderen Newslettern oder verwaltet alle.")
            } else if verwalter == [b.id] {
                Some("Einzige Person, die Personen verwalten darf.")
            } else {
                None
            };
            let changeable = reach.people.contains(&b.id);
            // Removing from the only customer locks the access: once removed, there is nothing left to do.
            let removable =
                changeable && b.id != s.benutzer.id && verwalter != [b.id] && !b.removed;
            let mut v = json!(b);
            v["sperrbar"] = json!(changeable && grund.is_none());
            v["sperr_grund"] = json!(grund);
            v["changeable"] = json!(changeable);
            v["removable"] = json!(removable);
            v
        })
        .collect();
    ok(json!({"benutzer": liste, "roles": names, "locked_roles": locked, "ich": s.benutzer.id}))
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct NeuerBenutzer {
    email: String,
    name: String,
    roles: Vec<String>,
    /// `false`: no mail, the answer carries the link to pass on.
    send_mail: Option<bool>,
}

async fn benutzer_anlegen(State(a): St, h: HeaderMap, body: Bytes) -> Response {
    let s = tor!(a, h, true, Some("benutzer.verwalten"));
    bestaetigt!(a, s, "Sie legen eine Person an.");
    let b: NeuerBenutzer = koerper!(body);
    let Some(adresse) = crate::web::normalize_email(b.email.trim()) else {
        return api(
            StatusCode::UNPROCESSABLE_ENTITY,
            json!({"fehler": "Bitte eine gültige E-Mail-Adresse eingeben.", "feld": "email"}),
        );
    };
    if b.name.trim().is_empty() {
        return api(
            StatusCode::UNPROCESSABLE_ENTITY,
            json!({"fehler": "Bitte einen Namen eingeben.", "feld": "name"}),
        );
    }
    let g: Vec<&str> = b.roles.iter().map(String::as_str).collect();
    let st = a.o.store.fuer(s.mandant);
    if let Err(e) = benutzer::check_grant(&st, s.benutzer.id, &g).await {
        return store_fehler("Create user", e);
    }
    let create = || {
        benutzer::anlegen(
            &st,
            &b.email,
            &b.name,
            &g,
            Some(s.benutzer.id),
            benutzer::einladung_ttl(),
            (a.o.clock)(),
        )
    };
    // Without a mail there is nothing to confirm, and a customer without a mail server can still get people.
    if b.send_mail == Some(false) {
        return match create().await {
            Ok((id, token)) => {
                let mut answer = json!({"id": id, "vorhanden": token.is_none()});
                if let Some(t) = token {
                    answer["link"] = json!(links::setup_link(&a.o.public_url, &t));
                }
                ok(answer)
            }
            Err(e) => store_fehler("Create user", e),
        };
    }
    let ms = standard_ms!(a, s.mandant);
    // If the address already belongs to this customer, is blocked, or the foreign account must not be connected, no
    // mail goes out: no prompt, `anlegen` reports the reason right away (as after the „Ja“ before).
    let fall = match benutzer::einladung_fall(&st, &adresse, s.benutzer.superadmin).await {
        Ok(f) => f,
        Err(e) => return failure("Read user", e),
    };
    let klick = match fall {
        benutzer::Einladung::Abgelehnt => {
            // Second click after the first has already created the person: no error.
            if let Some(r) =
                a.mail_clicks
                    .repeated(&h, s.benutzer.id, s.mandant, "einladen", &adresse)
            {
                return r;
            }
            None
        }
        benutzer::Einladung::Verbinden => Some(mail_prompt!(
            a,
            s,
            h,
            "einladen",
            adresse,
            MailPrompt {
                kind: "Einladung",
                content: "Ein Hinweis, dass die Person jetzt auch hier Zugang hat.".into(),
                to: adresse.clone(),
                subject: zugang_betreff(&ms.absender_name),
                sender: MailPrompt::sender_of(&ms),
                valid_for: None,
                note: Some(
                    "Die Adresse hat schon ein Konto bei einem anderen Newsletter. Es geht nur ein Hinweis auf den \
                     weiteren Zugang raus, kein neuer Link; angemeldet wird wie bisher."
                        .into(),
                ),
                button: "Einladen und E-Mail senden",
            }
        )),
        benutzer::Einladung::Neu => {
 let subject = setup_subject(&st, &ms.absender_name, LinkArt::Einladung).await;
Some(mail_prompt!(
            a,
            s,
            h,
            "einladen",
            adresse,
            MailPrompt {
                kind: "Einladung",
                content: "Ein Link, über den die Person Passwort oder Passkey einrichtet.".into(),
                to: adresse.clone(),
                subject,
                sender: MailPrompt::sender_of(&ms),
                valid_for: Some(stunden_text(benutzer::einladung_ttl())),
                note: None,
                button: "Einladen und E-Mail senden",
            }
        ))}
    };
    match create().await {
        Ok((id, token)) => {
            let vorhanden = token.is_none();
            let to = benutzer::benutzer(&st, id)
                .await
                .map(|u| u.email)
                .unwrap_or_default();
            let mail = match token {
                Some(t) => {
                    let link = links::setup_link(&a.o.public_url, &t);
                    setup_mail(&st, &ms.absender_name, &to, &link, LinkArt::Einladung).await
                }
                // The account already exists: no new link, only the notice about the additional access.
                None => zugang_mail(&st, &ms.absender_name, &to, &a.o.public_url).await,
            };
            let mail_sent = send_now(&a, "Einladung", &ms, mail).await;
            if let Some(k) = klick {
                k.done();
            }
            ok(json!({"id": id, "vorhanden": vorhanden, "mail_sent": mail_sent}))
        }
        Err(e) => store_fehler("Create user", e),
    }
}

/// Accent colour of the customer for mails to people with access.
pub(crate) async fn accent_of(st: &crate::store::Store) -> String {
    match st.customer().await {
        Ok(c) => c.color().to_string(),
        Err(_) => crate::customer::DEFAULT_COLOR.to_string(),
    }
}

pub(crate) fn zugang_betreff(sender: &str) -> String {
    format!("Ihr Zugang zur Newsletter-Verwaltung von {sender}")
}

/// „48 Stunden“ or „60 Minuten“ for the prompt before the mail.
fn stunden_text(d: chrono::Duration) -> String {
    if d.num_minutes() % 60 == 0 && d.num_hours() > 1 {
        format!("{} Stunden", d.num_hours())
    } else {
        format!("{} Minuten", d.num_minutes())
    }
}

/// The notice about access to one more customer: the customer's own where somebody published one.
pub(crate) async fn zugang_mail(
    st: &crate::store::Store,
    sender: &str,
    to: &str,
    public_url: &str,
) -> crate::mailer::Mail {
    use crate::signup_mails::{Kind, TeamValues, team};
    let link = format!("{public_url}/admin");
    let values = TeamValues::access(&link);
    match team::own_mail(st, Kind::AccessNotice, None, sender, values, to).await {
        Some(mail) => mail,
        None => access_mail(sender, to, &link),
    }
}

/// The usual notice, as it goes out while nobody changed it under "Mails an Leser".
pub(crate) fn access_mail(sender: &str, to: &str, link: &str) -> crate::mailer::Mail {
    crate::mailer::Mail {
        to: to.to_string(),
        subject: zugang_betreff(sender),
        body: format!(
            "Guten Tag,\n\nSie haben jetzt auch Zugang zum Newsletter von {sender}. Sie melden sich wie gewohnt an \
             und wählen oben den Newsletter:\n{link}\n\n\
             Noch keine Anmeldung eingerichtet? Dann auf der Anmeldeseite „Passwort vergessen“ wählen.\n\n\
             Freundliche Grüße\n{sender}\n"
        ),
        headers: vec![],
        html: None,
        inline: vec![],
    }
}

/// Sends a person a new setup link (invitation expired, device lost).
async fn benutzer_link(State(a): St, h: HeaderMap, Path(id): Path<u64>) -> Response {
    let s = tor!(a, h, true, Some("benutzer.verwalten"));
    bestaetigt!(a, s, "Sie schicken jemandem einen Anmelde-Link.");
    let now = (a.o.clock)();
    let st = a.o.store.fuer(s.mandant);
    // Only people of this customer; otherwise „nicht gefunden“ as before (in `link_neu`).
    let person = match benutzer::liste(&st).await {
        Ok(l) => l.into_iter().find(|b| b.id == id),
        Err(e) => return failure("Read user", e),
    };
    if person.is_some()
        && let Err(e) = benutzer::check_person(&st, s.benutzer.id, id).await
    {
        return store_fehler("Send link", e);
    }
    let Some(ms) = konto_mailserver(&a, id).await else {
        return kein_mailserver();
    };
    let reset = person.as_ref().is_some_and(|p| p.eingerichtet);
    let kind = if reset {
        LinkArt::Reset
    } else {
        LinkArt::Einladung
    };
    let klick = match &person {
        Some(p) => {
            let subject = setup_subject(&st, &ms.absender_name, kind).await;
            Some(mail_prompt!(
                a,
                s,
                h,
                "link",
                id.to_string(),
                MailPrompt {
                    kind: if reset {
                        "Zugang zurücksetzen"
                    } else {
                        "Einladung"
                    },
                    content: if reset {
                        "Ein Link, mit dem die Person ein neues Passwort oder einen neuen Passkey einrichtet. Bis sie ihn \
                     benutzt, gilt der alte Zugang."
                        .into()
                    } else {
                        "Ein Link, über den die Person Passwort oder Passkey einrichtet.".into()
                    },
                    to: p.email.clone(),
                    subject,
                    sender: MailPrompt::sender_of(&ms),
                    valid_for: Some(stunden_text(benutzer::einladung_ttl())),
                    note: None,
                    button: "Link schicken",
                }
            ))
        }
        None => None,
    };
    if !a.allow_mails(
        Some(st.mandant()),
        &format!("user {}", s.benutzer.id),
        1,
        now,
    ) {
        return fehler(
            StatusCode::TOO_MANY_REQUESTS,
            "Gerade gehen zu viele Mails hinaus. Bitte später noch einmal versuchen.",
        );
    }
    match benutzer::link_neu(&st, id, Some(s.benutzer.id), "web", now).await {
        Ok((u, token)) => {
            let link = links::setup_link(&a.o.public_url, &token);
            let mail = setup_mail(&st, &ms.absender_name, &u.email, &link, kind).await;
            // A click that could not send stays repeatable.
            if !send_now(&a, "Einrichtungslink", &ms, mail).await {
                return fehler(
                    StatusCode::BAD_GATEWAY,
                    if reset {
                        "Die E-Mail konnte nicht verschickt werden. Der alte Zugang gilt weiter. Bitte den Mailserver prüfen."
                    } else {
                        "Die E-Mail konnte nicht verschickt werden. Bitte den Mailserver prüfen."
                    },
                );
            }
            if let Some(k) = klick {
                k.done();
            }
            ok(json!({"ergebnis": "gesendet"}))
        }
        Err(e) => store_fehler("Send link", e),
    }
}

/// Sends a mail to a person while they wait, so the page can say when it did not go out.
async fn send_now(
    a: &App,
    what: &str,
    ms: &crate::mailserver::Mailserver,
    mail: crate::mailer::Mail,
) -> bool {
    let sending = tokio::time::timeout(
        std::time::Duration::from_secs(30),
        a.o.mailer.send(ms, mail),
    );
    match sending.await {
        Ok(Ok(())) => true,
        Ok(Err(e)) => {
            tracing::error!("{what}: {e}");
            false
        }
        Err(e) => {
            tracing::error!("{what}: {e}");
            false
        }
    }
}

/// A setup link to pass on, for somebody whose access was never set up.
async fn setup_link(State(a): St, h: HeaderMap, Path(id): Path<u64>) -> Response {
    let s = tor!(a, h, true, Some("benutzer.verwalten"));
    bestaetigt!(a, s, "Sie lassen sich einen Anmelde-Link anzeigen.");
    let st = a.o.store.fuer(s.mandant);
    match benutzer::hand_over_link(&st, id, s.benutzer.id, "web", (a.o.clock)()).await {
        Ok(token) => ok(json!({
            "link": links::setup_link(&a.o.public_url, &token),
            "valid_hours": benutzer::einladung_ttl().num_hours(),
        })),
        Err(e) => store_fehler("Show link", e),
    }
}

async fn benutzer_sperren(State(a): St, h: HeaderMap, Path(id): Path<u64>) -> Response {
    let s = tor!(a, h, true, Some("benutzer.verwalten"));
    bestaetigt!(a, s, "Sie sperren einen Zugang.");
    let st = a.o.store.fuer(s.mandant);
    match benutzer::sperren(&st, id, Some(s.benutzer.id), (a.o.clock)()).await {
        Ok(()) => ok(json!({"ergebnis": "gesperrt"})),
        Err(e) => store_fehler("Block", e),
    }
}

async fn remove_person(State(a): St, h: HeaderMap, Path(id): Path<u64>) -> Response {
    let s = tor!(a, h, true, Some("benutzer.verwalten"));
    bestaetigt!(a, s, "Sie entfernen eine Person bei diesem Newsletter.");
    let st = a.o.store.fuer(s.mandant);
    // The dialog has already named the consequence of removing the last newsletter.
    let done =
        benutzer::remove_from_customer(&st, id, true, Some(s.benutzer.id), "web", (a.o.clock)());
    match done.await {
        Ok(_) => ok(json!({"ergebnis": "entfernt"})),
        Err(e) => store_fehler("Remove", e),
    }
}

async fn benutzer_entsperren(State(a): St, h: HeaderMap, Path(id): Path<u64>) -> Response {
    let s = tor!(a, h, true, Some("benutzer.verwalten"));
    bestaetigt!(a, s, "Sie entsperren einen Zugang.");
    let st = a.o.store.fuer(s.mandant);
    match benutzer::entsperren(&st, id, Some(s.benutzer.id), (a.o.clock)()).await {
        Ok(()) => ok(json!({"ergebnis": "entsperrt"})),
        Err(e) => store_fehler("Unblock", e),
    }
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct RoleChoice {
    roles: Vec<String>,
}

async fn set_user_roles(State(a): St, h: HeaderMap, Path(id): Path<u64>, body: Bytes) -> Response {
    let s = tor!(a, h, true, Some("benutzer.verwalten"));
    bestaetigt!(a, s, "Sie ändern die Rollen einer Person.");
    let b: RoleChoice = koerper!(body);
    let g: Vec<&str> = b.roles.iter().map(String::as_str).collect();
    let st = a.o.store.fuer(s.mandant);
    match benutzer::set_person_roles(&st, id, &g, Some(s.benutzer.id), (a.o.clock)()).await {
        Ok(()) => ok(json!({"ergebnis": "gespeichert"})),
        Err(e) => store_fehler("set roles", e),
    }
}

/// The audit log of the chosen customer, filtered and in pages.
async fn audit_log(State(a): St, h: HeaderMap, Query(q): Query<crate::audit::Query>) -> Response {
    let s = tor!(a, h, false, Some("benutzer.verwalten"));
    let st = a.o.store.fuer(s.mandant);
    let person = match q.person.as_deref().filter(|p| !p.is_empty()) {
        Some(p) => match p.parse::<u64>() {
            Ok(id) => Some(id),
            Err(_) => return fehler(StatusCode::BAD_REQUEST, "Diese Person gibt es nicht."),
        },
        None => None,
    };
    let mut filter = match q.filter() {
        Ok(f) => f,
        Err(e) => return fehler(StatusCode::BAD_REQUEST, &e),
    };
    filter.person = person;
    let object = filter.object.clone();
    let page = crate::audit::list(&st, &filter, |right| s.zugriff.has(right)).await;
    let object_label = match &object {
        Some((kind, id)) => crate::audit::object_label(&st, kind, *id).await.map(Some),
        None => Ok(None),
    };
    match (page, crate::audit::choices(&st).await, object_label) {
        (Ok(page), Ok(filters), Ok(object_label)) => ok(json!({
            "entries": page.entries,
            "more": page.more,
            "total": page.total,
            "filters": filters,
            "object_label": object_label,
        })),
        (Err(e), ..) | (_, Err(e), _) | (.., Err(e)) => failure("Read audit log", e),
    }
}

/// The filter of the page for the export and the last change: the same checks as the log itself.
fn audit_filter(q: crate::audit::Query) -> Result<crate::audit::Filter, Response> {
    let person = match q.person.as_deref().filter(|p| !p.is_empty()) {
        Some(p) => match p.parse::<u64>() {
            Ok(id) => Some(id),
            Err(_) => {
                return Err(fehler(
                    StatusCode::BAD_REQUEST,
                    "Diese Person gibt es nicht.",
                ));
            }
        },
        None => None,
    };
    let mut filter = q
        .filter()
        .map_err(|e| fehler(StatusCode::BAD_REQUEST, &e))?;
    filter.person = person;
    Ok(filter)
}

/// The log as a CSV file: the same filters and the same right as looking at it, the words of the page, no addresses.
async fn audit_log_export(
    State(a): St,
    mut h: HeaderMap,
    Query(q): Query<crate::audit::Query>,
) -> Response {
    if let Some(m) = q.kunde {
        h.insert("x-mandant", HeaderValue::from(m));
    }
    let s = tor!(a, h, false, Some("benutzer.verwalten"));
    let filter = match audit_filter(q) {
        Ok(f) => f,
        Err(r) => return r,
    };
    let st = a.o.store.fuer(s.mandant);
    let entries = match crate::audit::all(&st, &filter, |right| s.zugriff.has(right)).await {
        Ok(e) => e,
        Err(e) => return store_fehler("Export audit log", e),
    };
    let mut out = String::from("Zeit;Wer;Bereich;Was;Objekt;Einzelheiten\n");
    for e in &entries {
        let at = german_time(e.at).format("%Y-%m-%d %H:%M");
        let object = match &e.object {
            None => String::new(),
            Some(o) if o.deleted => format!("{} (gelöscht)", e.object_kind),
            Some(o) if o.kind == "contact" => "Empfänger".into(),
            Some(o) => format!(
                "{} {}",
                e.object_kind,
                o.label.as_deref().unwrap_or_default()
            ),
        };
        let fields = [
            at.to_string(),
            e.who.clone(),
            e.area.to_string(),
            e.text.clone(),
            object,
            e.details.clone(),
        ];
        out.push_str(&fields.map(|f| csv_feld(&f)).join(";"));
        out.push('\n');
    }
    let mut r = out.into_response();
    let hd = r.headers_mut();
    hd.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/csv; charset=utf-8"),
    );
    hd.insert(
        header::CONTENT_DISPOSITION,
        HeaderValue::from_static("attachment; filename=\"protokoll.csv\""),
    );
    hd.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    r
}

/// Who changed an object last and when, for "Zuletzt geändert von …" on its page; an empty object if the log knows nothing.
async fn audit_log_last(
    State(a): St,
    h: HeaderMap,
    Query(q): Query<crate::audit::Query>,
) -> Response {
    let s = tor!(a, h, false, Some("benutzer.verwalten"));
    let mut filter = match audit_filter(q) {
        Ok(f) => f,
        Err(r) => return r,
    };
    if filter.object.is_none() {
        return fehler(StatusCode::BAD_REQUEST, "Bitte ein Objekt angeben.");
    }
    filter.limit = Some(1);
    let st = a.o.store.fuer(s.mandant);
    match crate::audit::list(&st, &filter, |right| s.zugriff.has(right)).await {
        Ok(p) => ok(p.entries.first().map_or(
            json!({}),
            |e| json!({"who": e.who, "at": e.at, "text": e.text}),
        )),
        Err(e) => store_fehler("Read audit log", e),
    }
}

fn rechte_liste() -> Vec<Value> {
    benutzer::rechte_namen(None)
}

async fn role_list(State(a): St, h: HeaderMap) -> Response {
    let s = tor!(a, h, false, Some("gruppen.verwalten"));
    let st = a.o.store.fuer(s.mandant);
    let roles = match benutzer::roles(&st).await {
        Ok(r) => r,
        Err(e) => return failure("read roles", e),
    };
    let ids: Vec<u64> = roles.iter().map(|r| r.id).collect();
    let reach = match benutzer::reach(&st, s.benutzer.id, &[], &ids).await {
        Ok(r) => r,
        Err(e) => return failure("Read rights", e),
    };
    let own: Vec<&String> = reach
        .own
        .entries()
        .filter(|(_, scope)| matches!(scope, Scope::All))
        .map(|(right, _)| right)
        .collect();
    let roles: Vec<Value> = roles
        .into_iter()
        .map(|r| {
            let reason = reach.fixed.get(&r.id);
            let mut v = json!(r);
            v["changeable"] = json!(reason.is_none());
            v["locked_reason"] = json!(reason);
            v
        })
        .collect();
    ok(json!({"own_rights": own, "roles": roles, "rights": rechte_liste()}))
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct NewRole {
    name: String,
    description: String,
    rights: Vec<String>,
}

async fn role_create(State(a): St, h: HeaderMap, body: Bytes) -> Response {
    let s = tor!(a, h, true, Some("gruppen.verwalten"));
    bestaetigt!(a, s, "Sie legen eine Rolle an.");
    let b: NewRole = koerper!(body);
    let r: Vec<&str> = b.rights.iter().map(String::as_str).collect();
    match benutzer::create_role(
        &a.o.store.fuer(s.mandant),
        &b.name,
        &b.description,
        &r,
        "web",
        Some(s.benutzer.id),
        (a.o.clock)(),
    )
    .await
    {
        Ok(id) => ok(json!({"id": id})),
        Err(StoreError::State(t)) => fehler(StatusCode::UNPROCESSABLE_ENTITY, &t),
        Err(e) => store_fehler("create role", e),
    }
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct RoleRights {
    rights: Vec<String>,
}

async fn role_rights(State(a): St, h: HeaderMap, Path(id): Path<u64>, body: Bytes) -> Response {
    let s = tor!(a, h, true, Some("gruppen.verwalten"));
    bestaetigt!(a, s, "Sie ändern die Rechte einer Rolle.");
    let b: RoleRights = koerper!(body);
    let r: Vec<&str> = b.rights.iter().map(String::as_str).collect();
    let st = a.o.store.fuer(s.mandant);
    match benutzer::set_role_rights(&st, id, &r, "web", Some(s.benutzer.id), (a.o.clock)()).await {
        Ok(()) => ok(json!({"ergebnis": "gespeichert"})),
        Err(StoreError::State(t)) => fehler(StatusCode::UNPROCESSABLE_ENTITY, &t),
        Err(e) => store_fehler("Set rights", e),
    }
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct RoleText {
    name: String,
    description: String,
}

async fn role_edit(State(a): St, h: HeaderMap, Path(id): Path<u64>, body: Bytes) -> Response {
    let s = tor!(a, h, true, Some("gruppen.verwalten"));
    let b: RoleText = koerper!(body);
    let st = a.o.store.fuer(s.mandant);
    let by = Some(s.benutzer.id);
    match benutzer::edit_role(&st, id, &b.name, &b.description, "web", by, (a.o.clock)()).await {
        Ok(()) => ok(json!({"ergebnis": "gespeichert"})),
        Err(e) => store_fehler("edit role", e),
    }
}

async fn role_delete(State(a): St, h: HeaderMap, Path(id): Path<u64>) -> Response {
    let s = tor!(a, h, true, Some("gruppen.verwalten"));
    bestaetigt!(a, s, "Sie löschen eine Rolle.");
    let st = a.o.store.fuer(s.mandant);
    match benutzer::delete_role(&st, id, "web", Some(s.benutzer.id), (a.o.clock)()).await {
        Ok(()) => ok(json!({"ergebnis": "gelöscht"})),
        Err(e) => store_fehler("delete role", e),
    }
}

// ---------------------------------------------------------------- Newsletter (name and identifier)

#[derive(Deserialize, Default)]
#[serde(default)]
struct Kennung {
    kennung: String,
}

async fn newsletter_kennung(
    State(a): St,
    h: HeaderMap,
    Path(id): Path<u64>,
    body: Bytes,
) -> Response {
    // Customer right: applies to all newsletters of the customer.
    let s = tor!(a, h, true, Some("newsletter.verwalten"));
    let b: Kennung = koerper!(body);
    let st = a.o.store.fuer(s.mandant);
    let (von, now) = (Some(s.benutzer.id), (a.o.clock)());
    match crate::newsletter::aendern(&st, id, None, Some(&b.kennung), None, von, "web", now).await {
        Ok(()) => ok(json!({"ergebnis": "gespeichert"})),
        Err(StoreError::State(t)) => fehler(StatusCode::UNPROCESSABLE_ENTITY, &t),
        Err(e) => store_fehler("Change newsletter", e),
    }
}

// ---------------------------------------------------------------- Settings

async fn einstellungen(State(a): St, h: HeaderMap) -> Response {
    let s = tor!(a, h, false, Some("einstellungen.lesen"));
    let o = &a.o;
    let k = match o.store.fuer(s.mandant).customer().await {
        Ok(k) => k,
        Err(e) => return failure("read newsletter", e),
    };
    let texte = k.texts();
    let farbe = k.color();
    let einwilligung = match crate::newsletter::einwilligung_version(&o.store.fuer(s.mandant)).await
    {
        Ok(v) => v,
        Err(e) => return failure("Read consent version", e),
    };
    let bestaetigungsmail =
        match crate::newsletter::bestaetigungsmail(&o.store.fuer(s.mandant)).await {
            Ok(v) => v,
            Err(e) => return failure("Read confirmation mail setting", e),
        };
    // The switch "Bestätigungs-Mail" belongs to the standard newsletter; the page links to the text of its mail.
    // The words of the signup page are a page of "Mails an Leser" too.
    let (confirm_mail, signup_mail) = match o.store.fuer(s.mandant).newsletter_liste().await {
        Ok(l) => {
            let key = |kind| {
                l.iter()
                    .find(|n| n.standard == 1)
                    .map(|n| crate::signup_mails::service::key(n.id, kind))
            };
            (
                key(crate::signup_mails::Kind::Confirm),
                key(crate::signup_mails::Kind::PageSignup),
            )
        }
        Err(e) => return failure("Read newsletter", e),
    };
    let darf = s.rechte.iter().any(|r| r == "kunde.verwalten");
    let mut v = json!({
        "bestaetigungsmail": bestaetigungsmail,
        "confirm_mail": confirm_mail,
        "signup_mail": signup_mail,
        "absender": a.absender_name(k.id).await,
        "oeffentliche_adresse": o.public_url,
        "akzentfarbe": farbe,
        "einwilligung_version": einwilligung,
        "texte": {"thema": texte.topic},
        "versuche": o.versand.max_attempts,
        "rueckmeldung_an": k.feedback_addresses().len(),
        "kunde": {
            "name": k.name,
            "anmeldeseite": k.signup_url(&o.public_url),
            "signup_page": k.signup_page,
            "already_subscribed_mail": k.already_subscribed_mail,
            "akzentfarbe": farbe,
            "datenschutz_url": k.datenschutz_url,
            "impressum_url": k.impressum_url,
            "contact": k.contact(),
            "website": k.website_schluessel.is_some(),
        },
    });
    v["symbol_prefix"] = json!(
        k.kennung
            .as_ref()
            .map_or_else(String::new, |k| format!("/c/{k}"))
    );
    v["link_preview"] = json!(
        crate::link_preview::of(
            &o.store.fuer(s.mandant),
            &k,
            &o.public_url,
            &a.absender_name(k.id).await,
            false,
        )
        .await
    );
    match link_address::state(&a, &k).await {
        Ok(l) => v["link_address"] = l,
        Err(e) => return failure("Read address used in mails", e),
    }
    let media = match o.store.fuer(s.mandant).media().await {
        Ok(list) => list,
        Err(e) => return failure("Read media", e),
    };
    let src = |id: Option<u64>| {
        media
            .iter()
            .find(|m| Some(m.id) == id)
            .map(|m| crate::media::path(&m.token, &m.filename))
    };
    v["kunde"]["font"] = json!(k.font.as_deref().unwrap_or("sans"));
    v["kunde"]["logo_src"] = json!(src(k.logo_media_id));
    v["kunde"]["logo_dark_src"] = json!(src(k.logo_dark_media_id));
    if darf {
        // For editing: the own inputs (empty = default). Never secrets.
        v["eigene"] = json!({
            "akzentfarbe": k.akzentfarbe, "thema": k.thema, "rueckmeldung_an": k.rueckmeldung_an,
            "pruefadressen": k.pruefadressen, "datenschutz_url": k.datenschutz_url,
            "impressum_url": k.impressum_url,
            "contact_name": k.contact_name, "contact_street": k.contact_street,
            "contact_city": k.contact_city, "contact_phone": k.contact_phone,
            "contact_email": k.contact_email, "contact_website": k.contact_website,
            "logo_media_id": k.logo_media_id,
            "logo_dark_media_id": k.logo_dark_media_id, "font": k.font,
            "symbol_media_id": k.symbol_media_id,
            "share_title": k.share_title, "share_description": k.share_description,
            "share_media_id": k.share_media_id,
        });
        v["logo_choices"] = json!(
            media
                .iter()
                .map(|m| json!({
                    "id": m.id,
                    "name": m.filename,
                    "width": m.width,
                    "src": crate::media::path(&m.token, &m.filename),
                }))
                .collect::<Vec<_>>()
        );
    }
    ok(v)
}

async fn einstellungen_speichern(State(a): St, h: HeaderMap, body: Bytes) -> Response {
    let s = tor!(a, h, true, Some("kunde.verwalten"));
    bestaetigt!(
        a,
        s,
        "Sie ändern Einstellungen und die Anbindung der Website."
    );
    let b: customer::CustomerSettings = koerper!(body);
    // The website key is only ever generated (key file); an empty value removes the connection.
    if b.website_schluessel
        .as_deref()
        .is_some_and(|k| !k.trim().is_empty())
    {
        return fehler(
            StatusCode::UNPROCESSABLE_ENTITY,
            "Der Website-Schlüssel lässt sich nicht eintippen. Bitte unter „Domains & Website“ die Schlüsseldatei erzeugen.",
        );
    }
    let b = match b.validate() {
        Ok(b) => b,
        Err(t) => return fehler(StatusCode::UNPROCESSABLE_ENTITY, &t),
    };
    let st = a.o.store.fuer(s.mandant);
    match customer::save_settings(&st, &b, &a.o.schluessel, Some(s.benutzer.id), (a.o.clock)())
        .await
    {
        Ok(()) => ok(json!({"ergebnis": "gespeichert"})),
        Err(StoreError::State(t)) => fehler(StatusCode::UNPROCESSABLE_ENTITY, &t),
        Err(e) => store_fehler("Save details", e),
    }
}

// ---------------------------------------------------------------- Signup protection

async fn signup_protection(State(a): St, h: HeaderMap) -> Response {
    let s = tor!(a, h, false, Some("einstellungen.lesen"));
    let module = match crate::signup_guard::Module::of(&a.o.store, &a.o.public_url).await {
        Ok(m) => m,
        Err(e) => return store_fehler("Read signup protection", e),
    };
    let level = s.benutzer.statistics_level;
    match module.overview(s.mandant, (a.o.clock)(), level).await {
        Ok(v) => ok(v),
        Err(e) => store_fehler("Read signup protection", e),
    }
}

#[derive(Deserialize)]
struct RejectionsQuery {
    reason: String,
    /// One way only (`system`, `domain`, `forms`, `turnstile`).
    way: Option<String>,
}

/// Where the rejections of one reason happened: website, form and step (card 3D2D4F65).
async fn signup_protection_rejections(
    State(a): St,
    h: HeaderMap,
    axum::extract::Query(q): axum::extract::Query<RejectionsQuery>,
) -> Response {
    let s = tor!(a, h, false, Some("einstellungen.lesen"));
    // Websites and forms belong to the detailed statistics (card 52DE217A).
    if s.benutzer.statistics_level == StatisticsLevel::Simple {
        return fehler(StatusCode::FORBIDDEN, crate::signup_guard::DETAILED_ONLY);
    }
    if !crate::signup_guard::is_reason(&q.reason) {
        return fehler(
            StatusCode::UNPROCESSABLE_ENTITY,
            "Diesen Grund gibt es nicht.",
        );
    }
    let module = match crate::signup_guard::Module::of(&a.o.store, &a.o.public_url).await {
        Ok(m) => m,
        Err(e) => return store_fehler("read signup protection", e),
    };
    match module
        .rejections(s.mandant, q.way.as_deref(), (a.o.clock)())
        .await
    {
        Ok(mut reasons) => ok(reasons
            .remove(&q.reason)
            .unwrap_or_else(|| json!({"total": 0, "sites": []}))),
        Err(e) => store_fehler("read signup protection", e),
    }
}

async fn signup_protection_save(State(a): St, h: HeaderMap, body: Bytes) -> Response {
    let s = tor!(a, h, true, Some("kunde.verwalten"));
    let b: crate::signup_guard::Switches = koerper!(body);
    let module = match crate::signup_guard::Module::of(&a.o.store, &a.o.public_url).await {
        Ok(m) => m,
        Err(e) => return store_fehler("Read signup protection", e),
    };
    let now = (a.o.clock)();
    match module
        .save(s.mandant, b, (Some(s.benutzer.id), "web"), now)
        .await
    {
        Ok(_) => match module
            .overview(s.mandant, now, s.benutzer.statistics_level)
            .await
        {
            Ok(v) => ok(v),
            Err(e) => store_fehler("Read signup protection", e),
        },
        Err(crate::signup_guard::SaveError::Invalid(t)) => {
            fehler(StatusCode::UNPROCESSABLE_ENTITY, &t)
        }
        Err(crate::signup_guard::SaveError::Field(field, t)) => api(
            StatusCode::UNPROCESSABLE_ENTITY,
            json!({"fehler": t, "text": t, "field": field}),
        ),
        Err(crate::signup_guard::SaveError::Store(e)) => store_fehler("Save signup protection", e),
    }
}

async fn status_line_save(State(a): St, h: HeaderMap, body: Bytes) -> Response {
    let s = tor!(a, h, true, Some("kunde.verwalten"));
    let b: crate::status_line::Change = koerper!(body);
    let st = a.o.store.fuer(s.mandant);
    let now = (a.o.clock)();
    match crate::status_line::save(&st, &b, (Some(s.benutzer.id), "web"), now).await {
        Ok(()) => {}
        Err(
            crate::signup_guard::SaveError::Invalid(t)
            | crate::signup_guard::SaveError::Field(_, t),
        ) => {
            return fehler(StatusCode::UNPROCESSABLE_ENTITY, &t);
        }
        Err(crate::signup_guard::SaveError::Store(e)) => {
            return store_fehler("Save status line", e);
        }
    }
    match crate::status_line::overview(&st).await {
        Ok(v) => ok(json!({"status_line": v})),
        Err(e) => store_fehler("Read signup protection", e),
    }
}

// ---------------------------------------------------------------- Customers (superadmin only)

/// For the whole installation, so only with the right for server settings.
async fn branding_save(State(a): St, h: HeaderMap, body: Bytes) -> Response {
    let s = match superadmin(&a, &h, true).await {
        Ok(s) => s,
        Err(r) => return r,
    };
    bestaetigt!(a, s, "Sie ändern Einstellungen der ganzen Installation.");
    let change: admin_branding::Change = koerper!(body);
    let st = a.o.store.fuer(s.mandant);
    match admin_branding::save(&st, &st, &change, "web", Some(s.benutzer.id), (a.o.clock)()).await {
        Ok(()) => ok(json!({"ergebnis": "gespeichert"})),
        Err(StoreError::State(t)) => fehler(StatusCode::UNPROCESSABLE_ENTITY, &t),
        Err(e) => store_fehler("save the look of the administration", e),
    }
}

/// A superadmin's session, or `403`.
async fn superadmin(a: &App, h: &HeaderMap, aendert: bool) -> Result<Sitzung, Response> {
    let s = tor(a, h, aendert, None).await?;
    if !s.benutzer.superadmin {
        return Err(api(StatusCode::FORBIDDEN, json!({"fehler": "recht"})));
    }
    Ok(s)
}

/// Renaming a newsletter; who holds it for a newsletter sees that one on the page „Newsletter“.
const RENAME_RIGHT: &str = "newsletter.bearbeiten";

/// May this person rename that newsletter? Superadmins hold every right everywhere.
async fn may_rename(a: &App, s: &Sitzung, newsletter: u64) -> Result<bool, StoreError> {
    let st = a.o.store.fuer(newsletter);
    Ok(crate::permissions::access(&st, s.benutzer.id)
        .await?
        .has(RENAME_RIGHT))
}

async fn mandanten_liste(State(a): St, h: HeaderMap) -> Response {
    let s = tor!(a, h, false, None);
    match customer::list_all(&a.o.store).await {
        Ok(mut l) => {
            if !s.benutzer.superadmin {
                let mut own = vec![];
                for m in l {
                    match may_rename(&a, &s, m.id).await {
                        Ok(true) => own.push(m),
                        Ok(false) => {}
                        Err(e) => return failure("read access", e),
                    }
                }
                if own.is_empty() {
                    return api(
                        StatusCode::FORBIDDEN,
                        json!({"fehler": "recht", "recht": RENAME_RIGHT}),
                    );
                }
                l = own;
            }
            let groups = match newsletter_groups::of_newsletters(&a.o.store).await {
                Ok(g) => g,
                Err(e) => return failure("read newsletter groups", e),
            };
            // The numbers in each row are for the operator only.
            let mut numbers = std::collections::HashMap::new();
            if s.benutzer.superadmin {
                for m in &l {
                    match newsletter_groups::counts(&a.o.store, m.id).await {
                        Ok(n) => numbers.insert(m.id, n),
                        Err(e) => return failure("count subscribers", e),
                    };
                }
            }
            let former = match customer::former_addresses(&a.o.store).await {
                Ok(f) => f,
                Err(e) => return failure("read former addresses", e),
            };
            ok(
                json!({"system_url": a.o.public_url, "mandanten": l.iter().map(|m| json!({
                "id": m.id, "name": m.name, "kennung": m.kennung,
                "first": m.id == crate::mailserver::MANDANT,
                "archived_at": m.archived_at.map(|t| t.and_utc()), "archived_by": m.archived_by,
                "anmeldeseite": m.signup_url(&a.o.public_url),
                "former_addresses": former.get(&m.id).cloned().unwrap_or_default(),
                "link_mode": m.link_mode,
                "signup_page": m.signup_page,
                // For the operator, who alone changes it.
                "storage_limit_mb": s.benutzer.superadmin.then_some(m.storage_limit_mb),
                "subscribers": numbers.get(&m.id).map(|n| n.0),
                "access_people": numbers.get(&m.id).map(|n| n.1),
                "group": groups.get(&m.id).map(|(id, name)| json!({"id": id, "name": name})),
            })).collect::<Vec<_>>()}),
            )
        }
        Err(e) => failure("read newsletters", e),
    }
}

async fn newsletter_groups_list(State(a): St, h: HeaderMap) -> Response {
    if let Err(r) = superadmin(&a, &h, false).await {
        return r;
    }
    match newsletter_groups::list(&a.o.store).await {
        Ok(groups) => ok(json!({"groups": groups})),
        Err(e) => failure("read newsletter groups", e),
    }
}

async fn newsletter_group_create(State(a): St, h: HeaderMap, body: Bytes) -> Response {
    let s = match superadmin(&a, &h, true).await {
        Ok(s) => s,
        Err(r) => return r,
    };
    let b: NurName = koerper!(body);
    match newsletter_groups::create(
        &a.o.store,
        &b.name,
        "web",
        Some(s.benutzer.id),
        (a.o.clock)(),
    )
    .await
    {
        Ok(id) => ok(json!({"id": id})),
        Err(e) => store_fehler("create newsletter group", e),
    }
}

async fn newsletter_group_rename(
    State(a): St,
    h: HeaderMap,
    Path(id): Path<u64>,
    body: Bytes,
) -> Response {
    let s = match superadmin(&a, &h, true).await {
        Ok(s) => s,
        Err(r) => return r,
    };
    let b: NurName = koerper!(body);
    match newsletter_groups::rename(
        &a.o.store,
        id,
        &b.name,
        "web",
        Some(s.benutzer.id),
        (a.o.clock)(),
    )
    .await
    {
        Ok(()) => ok(json!({"ergebnis": "gespeichert"})),
        Err(e) => store_fehler("rename newsletter group", e),
    }
}

/// Deleting a group deletes no newsletter; the answer names the ones that were in it.
async fn newsletter_group_delete(State(a): St, h: HeaderMap, Path(id): Path<u64>) -> Response {
    let s = match superadmin(&a, &h, true).await {
        Ok(s) => s,
        Err(r) => return r,
    };
    match newsletter_groups::delete(&a.o.store, id, "web", Some(s.benutzer.id), (a.o.clock)()).await
    {
        Ok(names) => ok(json!({"newsletters": names})),
        Err(e) => store_fehler("delete newsletter group", e),
    }
}

#[derive(Deserialize, Default)]
struct GroupChoice {
    group: Option<u64>,
}

/// What saving this choice would change for people, before it is saved.
async fn newsletter_group_change(
    State(a): St,
    h: HeaderMap,
    Path(id): Path<u64>,
    Query(q): Query<GroupChoice>,
) -> Response {
    if let Err(r) = superadmin(&a, &h, false).await {
        return r;
    }
    match newsletter_groups::access_change(&a.o.store, id, q.group).await {
        Ok(c) => ok(json!(c)),
        Err(e) => store_fehler("read access change", e),
    }
}

async fn newsletter_group_assign(
    State(a): St,
    h: HeaderMap,
    Path(id): Path<u64>,
    body: Bytes,
) -> Response {
    let s = match superadmin(&a, &h, true).await {
        Ok(s) => s,
        Err(r) => return r,
    };
    let b: GroupChoice = koerper!(body);
    let change = match newsletter_groups::access_change(&a.o.store, id, b.group).await {
        Ok(c) => c,
        Err(e) => return store_fehler("read access change", e),
    };
    match newsletter_groups::assign(
        &a.o.store,
        id,
        b.group,
        "web",
        Some(s.benutzer.id),
        (a.o.clock)(),
    )
    .await
    {
        Ok(()) => ok(json!({"ergebnis": "gespeichert", "gain": change.gain, "lose": change.lose})),
        Err(e) => store_fehler("put newsletter into group", e),
    }
}

#[derive(Deserialize, Default)]
struct NameAndAddress {
    #[serde(default)]
    name: String,
    address: Option<String>,
    storage_limit_mb: Option<u64>,
}

/// A refusal names the input it belongs to, so the dialog can show it there.
fn input_error(what: &str, (field, e): customer::InputError) -> Response {
    match e {
        StoreError::State(text) => api(
            StatusCode::CONFLICT,
            json!({"fehler": text, "text": text, "field": field}),
        ),
        e => store_fehler(what, e),
    }
}

async fn mandant_anlegen(State(a): St, h: HeaderMap, body: Bytes) -> Response {
    let s = match superadmin(&a, &h, true).await {
        Ok(s) => s,
        Err(r) => return r,
    };
    bestaetigt!(a, s, "Sie legen einen Newsletter an.");
    let b: NameAndAddress = koerper!(body);
    let created = customer::create_with_address(
        &a.o.store,
        &b.name,
        b.address.as_deref(),
        Some(s.benutzer.id),
        (a.o.clock)(),
    )
    .await;
    match created {
        Ok(id) => ok(json!({"id": id})),
        Err(e) => input_error("create newsletter", e),
    }
}

async fn mandant_umbenennen(
    State(a): St,
    h: HeaderMap,
    Path(id): Path<u64>,
    body: Bytes,
) -> Response {
    let s = tor!(a, h, true, None);
    match may_rename(&a, &s, id).await {
        Ok(true) => {}
        Ok(false) => {
            return api(
                StatusCode::FORBIDDEN,
                json!({"fehler": "recht", "recht": RENAME_RIGHT}),
            );
        }
        Err(e) => return failure("read access", e),
    }
    let b: NameAndAddress = koerper!(body);
    // Address and storage limit are changed by who creates newsletters; the name also by who may rename this one.
    if (b.address.is_some() || b.storage_limit_mb.is_some()) && !s.benutzer.superadmin {
        return api(StatusCode::FORBIDDEN, json!({"fehler": "recht"}));
    }
    if b.address.is_some() {
        bestaetigt!(a, s, "Sie ändern die Adresse der Anmeldeseite.");
    } else {
        bestaetigt!(a, s, "Sie benennen einen Newsletter um.");
    }
    // Checked before anything is saved: a refused number changes nothing.
    let limit = match b.storage_limit_mb.map(customer::check_storage_limit) {
        Some(Err(text)) => {
            return api(
                StatusCode::UNPROCESSABLE_ENTITY,
                json!({"fehler": text, "text": text, "field": "storage_limit_mb"}),
            );
        }
        v => v.and_then(Result::ok),
    };
    let saved = customer::update(
        &a.o.store,
        id,
        &b.name,
        b.address.as_deref(),
        "web",
        Some(s.benutzer.id),
        (a.o.clock)(),
    )
    .await;
    if let Err(e) = saved {
        return input_error("change newsletter", e);
    }
    if let Some(mb) = limit
        && let Err(e) = customer::set_storage_limit(
            &a.o.store,
            id,
            mb,
            "web",
            Some(s.benutzer.id),
            (a.o.clock)(),
        )
        .await
    {
        return store_fehler("Set storage limit", e);
    }
    ok(json!({"ergebnis": "gespeichert"}))
}

fn installation_antwort(a: &App) -> Value {
    let i = &a.o.installation;
    json!({
        "assistent_http": i.mcp_http(),
        "assistent_adresse": format!("{}/mcp", a.o.public_url),
        "foto_quellen": i.foto_quellen().join(", "),
        "proxys": i.proxys_zusatz_text(),
        "interne_mailserver": i.interne_ziele_freigegeben(),
        "adresse": a.o.public_url,
    })
}

async fn installation_antwort_voll(a: &App) -> Response {
    let mut v = installation_antwort(a);
    match crate::ai_assist::settings_json(&a.o.store).await {
        Ok(c) => v["claude"] = c,
        Err(e) => return failure("read Claude settings", e),
    }
    ok(v)
}

async fn installation_lesen(State(a): St, h: HeaderMap) -> Response {
    if let Err(r) = superadmin(&a, &h, false).await {
        return r;
    }
    installation_antwort_voll(&a).await
}

async fn installation_speichern(State(a): St, h: HeaderMap, body: Bytes) -> Response {
    let s = match superadmin(&a, &h, true).await {
        Ok(s) => s,
        Err(r) => return r,
    };
    // Security relevant: public access, fetching foreign addresses, trusting forwarded headers.
    bestaetigt!(a, s, "Sie ändern Einstellungen der ganzen Installation.");
    let change: crate::installation::Aenderung = koerper!(body);
    let claude: crate::ai_assist::SettingsChange = koerper!(body);
    let now = (a.o.clock)();
    // Check the Claude settings first so that a bad value changes nothing at all.
    if !claude.is_empty()
        && let Err(e) = crate::ai_assist::save_settings(
            &a.o.store,
            &a.o.schluessel,
            &claude,
            Some(s.benutzer.id),
            now,
        )
        .await
    {
        return fehler(StatusCode::BAD_REQUEST, &e);
    }
    if change.is_empty() {
        return installation_antwort_voll(&a).await;
    }
    match a
        .o
        .installation
        .setzen(
            &a.o.store,
            &change,
            &a.o.public_url,
            Some(s.benutzer.id),
            now,
        )
        .await
    {
        Ok(()) => {
            // After approving a mail server in the own network, waiting sends continue immediately.
            if let Err(e) = a.o.store.wartende_aller_wecken(now).await {
                tracing::warn!("Wake waiting sends: {e}");
            }
            installation_antwort_voll(&a).await
        }
        Err(e) => fehler(StatusCode::BAD_REQUEST, &e),
    }
}

/// Origin of a contact as plain text; one mapping for list, detail view and history.
pub fn herkunft_text(source: &str) -> String {
    match source.trim() {
        "website" => "Anmeldeseite".into(),
        "mitarbeiter" => "Von Mitarbeitern eingetragen".into(),
        "verwaltung" => "Verwaltung".into(),
        import::SOURCE => "Import aus Mailchimp".into(),
        crate::assignments::SOURCE_UNCONFIRMED => "Ohne Bestätigung zugeordnet".into(),
        "" => "unbekannt".into(),
        x => x.into(),
    }
}

// ---------------------------------------------------------------- Mail servers

async fn mailserver_liste(State(a): St, h: HeaderMap) -> Response {
    let s = tor!(a, h, false, Some("mailserver.verwalten"));
    let st = &a.o.store.fuer(s.mandant);
    let operator = s.benutzer.superadmin;
    let read = async {
        let mut list = Vec::new();
        let senders = st.senders().await?;
        for m in st.mailserver_liste(s.mandant).await? {
            let n = st.mailserver_in_benutzung(&m).await?;
            let mut v = m.json(&a.o.schluessel, n, operator);
            v["senders"] = json!(
                senders
                    .iter()
                    .filter(|x| x.mail_server_id == m.id)
                    .map(|x| format!("{} <{}>", x.name, x.address))
                    .collect::<Vec<_>>()
            );
            if operator {
                v["assigned_to"] = json!(st.assigned_to(m.id).await?);
                v["bounces"] = json!(crate::bounces::settings(&a.o.store, m.id).await?);
            }
            list.push(v);
        }
        Ok::<_, StoreError>(json!({"mailserver": list, "operator": operator}))
    };
    match read.await {
        Ok(v) => ok(v),
        Err(e) => failure("Read mail server", e),
    }
}

/// Servers belong to the installation: only whoever manages all of them creates, changes, deletes them or picks
/// the default (card 9BF35111).
fn operator_only(s: &Sitzung) -> Option<Response> {
    (!s.benutzer.superadmin).then(|| api(StatusCode::FORBIDDEN, json!({"fehler": "recht"})))
}

fn mailserver_fehler(was: &str, e: StoreError) -> Response {
    match e {
        StoreError::State(t) => fehler(StatusCode::UNPROCESSABLE_ENTITY, &t),
        e => store_fehler(was, e),
    }
}

async fn mailserver_anlegen(State(a): St, h: HeaderMap, body: Bytes) -> Response {
    let s = tor!(a, h, true, Some("mailserver.verwalten"));
    if let Some(r) = operator_only(&s) {
        return r;
    }
    bestaetigt!(a, s, "Sie legen einen Mailserver an.");
    let b: crate::mailserver::Eingabe = koerper!(body);
    if let Err(e) = a.o.ziel_pruefen(&b.host, b.port).await {
        return mailserver_fehler("Create mail server", e);
    }
    match a
        .o
        .store
        .mailserver_anlegen(&b, &a.o.schluessel, (a.o.clock)())
        .await
    {
        Ok(id) => {
            log(&a, &s, "mailserver.anlegen", ("mailserver", Some(id)), "").await;
            ok(json!({"ergebnis": "angelegt", "id": id}))
        }
        Err(e) => mailserver_fehler("Create mail server", e),
    }
}

async fn mailserver_aendern(
    State(a): St,
    h: HeaderMap,
    Path(id): Path<u64>,
    body: Bytes,
) -> Response {
    let s = tor!(a, h, true, Some("mailserver.verwalten"));
    if let Some(r) = operator_only(&s) {
        return r;
    }
    bestaetigt!(a, s, "Sie ändern die Zugangsdaten eines Mailservers.");
    let b: crate::mailserver::Eingabe = koerper!(body);
    let old = match a.o.store.installation_server(id).await {
        Ok(m) => m,
        Err(e) => return mailserver_fehler("Change mail server", e),
    };
    // An already stored target stays editable (label, sender, limits) as long as server and port stay; another target
    // is checked.
    let same_target = old.host.eq_ignore_ascii_case(b.host.trim()) && u32::from(old.port) == b.port;
    if !same_target && let Err(e) = a.o.ziel_pruefen(&b.host, b.port).await {
        return mailserver_fehler("Change mail server", e);
    }
    // A used server is switched only after the new settings delivered a test mail to the person changing it.
    let tested = async {
        let configs = a.o.store.untested_configs(id, &b, &a.o.schluessel).await?;
        crate::mailserver::test_configs(&*a.o.mailer, &configs, &s.benutzer.email).await?;
        Ok::<_, StoreError>(!configs.is_empty())
    };
    let test_to = match tested.await {
        Ok(true) => Some(s.benutzer.email.clone()),
        Ok(false) => None,
        Err(e) => return mailserver_fehler("Change mail server", e),
    };
    match a
        .o
        .store
        .mailserver_aendern(id, &b, &a.o.schluessel, (a.o.clock)())
        .await
    {
        Ok(()) => {
            log(&a, &s, "mailserver.aendern", ("mailserver", Some(id)), "").await;
            // A newly entered password moves a waiting send on immediately.
            if let Err(e) = a.o.store.wartende_aller_wecken((a.o.clock)()).await {
                tracing::warn!("Wake waiting sends: {e}");
            }
            ok(json!({"ergebnis": "gespeichert", "test_sent_to": test_to}))
        }
        Err(e) => mailserver_fehler("Change mail server", e),
    }
}

async fn mailserver_loeschen(State(a): St, h: HeaderMap, Path(id): Path<u64>) -> Response {
    let s = tor!(a, h, true, Some("mailserver.verwalten"));
    if let Some(r) = operator_only(&s) {
        return r;
    }
    bestaetigt!(a, s, "Sie löschen einen Mailserver.");
    match a.o.store.mailserver_loeschen(id).await {
        Ok(m) => {
            log(
                &a,
                &s,
                "mailserver.loeschen",
                ("mailserver", Some(id)),
                &m.bezeichnung,
            )
            .await;
            ok(json!({"ergebnis": "geloescht"}))
        }
        Err(e) => store_fehler("Delete mail server", e),
    }
}

/// The mailbox bounces are read from (card A4F0A6C5); stored only after a login that worked.
async fn mail_server_bounces(
    State(a): St,
    h: HeaderMap,
    Path(id): Path<u64>,
    body: Bytes,
) -> Response {
    let s = tor!(a, h, true, Some("mailserver.verwalten"));
    if let Some(r) = operator_only(&s) {
        return r;
    }
    bestaetigt!(a, s, "Sie ändern die Zugangsdaten eines Mailservers.");
    let input: crate::bounces::Input = koerper!(body);
    match crate::bounces::save(&a.o.store, &a.o.installation, &a.o.schluessel, id, &input).await {
        Ok(()) => {
            log(&a, &s, "mailserver.bounces", ("mailserver", Some(id)), "").await;
            ok(json!({"ergebnis": "gespeichert"}))
        }
        Err(e) => store_fehler("Save bounce mailbox", e),
    }
}

/// Connection check of one server; nothing is sent. Same access as the test mail.
async fn mail_server_check(State(a): St, h: HeaderMap, Path(id): Path<u64>) -> Response {
    let s = tor!(a, h, true, Some("mailserver.verwalten"));
    let m = match a.o.store.fuer(s.mandant).mailserver(id).await {
        Ok(m) => m,
        Err(e) => return store_fehler("Read mail server", e),
    };
    let report = crate::mail_check::check(
        &m,
        &a.o.schluessel,
        &a.o.installation,
        s.benutzer.superadmin,
    )
    .await;
    log(&a, &s, "mailserver.check", ("mailserver", Some(id)), "").await;
    ok(json!(report))
}

async fn mailserver_test(State(a): St, h: HeaderMap, Path(id): Path<u64>) -> Response {
    let s = tor!(a, h, true, Some("mailserver.verwalten"));
    let m = match a.o.store.fuer(s.mandant).mailserver(id).await {
        Ok(m) => m,
        Err(e) => return store_fehler("Read mail server", e),
    };
    if m.absender_adresse.is_empty() {
        return fehler(
            StatusCode::CONFLICT,
            &crate::mailserver::no_sender(&m.bezeichnung),
        );
    }
    let an = s.benutzer.email.clone();
    let klick = mail_prompt!(
        a,
        s,
        h,
        "mailserver-test",
        // A changed target is a new probe, not a double click.
        format!("{id}:{}:{}", m.host, m.port),
        MailPrompt {
            kind: "Test-Mail",
            content: "Eine Probe, ob dieser Mailserver Mails annimmt. Sie geht nur an Sie.".into(),
            to: an.clone(),
            subject: crate::mailserver::test_mail(&m, &an).subject,
            sender: MailPrompt::sender_of(&m),
            valid_for: None,
            note: None,
            button: "Test-Mail senden",
        }
    );
    // An already stored target is also checked before connecting (state from before this check, changed name).
    if let Err(e) = a.o.ziel_pruefen(&m.host, m.port.into()).await {
        return mailserver_fehler("Test mail", e);
    }
    match a
        .o
        .mailer
        .send(&m, crate::mailserver::test_mail(&m, &an))
        .await
    {
        Ok(()) => {
            klick.done();
            log(&a, &s, "mailserver.test", ("mailserver", Some(id)), "").await;
            ok(json!({"ergebnis": "verschickt", "an": an}))
        }
        Err(e) => {
            tracing::warn!("Test mail through mail server {id}: {e}");
            log(
                &a,
                &s,
                "mailserver.test",
                ("mailserver", Some(id)),
                "fehlgeschlagen",
            )
            .await;
            api(
                StatusCode::BAD_GATEWAY,
                json!({"fehler": crate::mailserver::fehler_einfach(&e.to_string())}),
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{admin_csp, csv_feld, herkunft_text};

    #[test]
    fn admin_csp_allows_the_self_hosted_fonts() {
        assert!(admin_csp().contains("font-src 'self';"), "{}", admin_csp());
    }

    #[test]
    fn csv_feld_quotiert_wagenruecklauf_und_schuetzt_formeln() {
        assert_eq!(csv_feld("a\r=1+1"), "\"a\r=1+1\"");
        assert_eq!(csv_feld("=1+1"), "'=1+1");
        assert_eq!(csv_feld("a;b"), "\"a;b\"");
    }

    #[test]
    fn herkunft_als_klartext() {
        assert_eq!(herkunft_text("website"), "Anmeldeseite");
        assert_eq!(herkunft_text("mitarbeiter"), "Von Mitarbeitern eingetragen");
        assert_eq!(herkunft_text(crate::import::SOURCE), "Import aus Mailchimp");
        assert_eq!(herkunft_text(""), "unbekannt");
        // Own sources (e.g. a flyer) stay readable.
        assert_eq!(herkunft_text("flyer"), "flyer");
    }
}

#[cfg(test)]
mod preview_csp_tests {
    #[test]
    fn only_a_plain_http_installation_gets_its_own_origin_for_images() {
        let csp = "default-src 'none'; img-src https:; sandbox";
        let of = |url| super::preview_csp(csp, url).to_str().unwrap().to_string();
        assert_eq!(of("https://news.example.test"), csp);
        assert_eq!(
            of("http://news.example.test/"),
            "default-src 'none'; img-src https: http://news.example.test; sandbox"
        );
    }
}
