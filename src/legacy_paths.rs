//! The German paths used before the paths became English (card E6D09A52). Sent mails, mail programs (one-click
//! POST), installed website libraries, installed apps and open tabs keep calling them: pages redirect to the English
//! path, everything else is served directly. Token and query stay as they are.

use crate::web::St;
use axum::extract::{Request, State};
use axum::http::{Method, Uri};
use axum::middleware::Next;
use axum::response::{IntoResponse, Redirect, Response};

/// Former path of the photos from before the media library; stored mails and drafts still contain it.
pub(crate) const PHOTOS: &str = "/fotos/";

/// The cookie of a session from before only reaches the former path: a page under `/admin` that finds nobody signed
/// in asks here, and a live session is handed on.
const MOVE_SESSION: &str = "/verwaltung/move-session";

/// Reader pages, their API and files, and the former names of the website API: former path, English path.
const READER: [(&str, &str); 15] = [
    ("/anmelden", "/subscribe"),
    ("/bestaetigen", "/confirm"),
    ("/abmelden", "/unsubscribe"),
    ("/vormerkung/bestaetigen", "/preregistration/confirm"),
    ("/vormerkung/abmelden", "/preregistration/unsubscribe"),
    ("/thema.css", "/theme.css"),
    ("/api/einstellungen", "/api/settings"),
    ("/api/anmelden", "/api/subscribe"),
    ("/api/bestaetigen", "/api/confirm"),
    ("/api/abmelden", "/api/unsubscribe"),
    ("/api/abmeldelink", "/api/unsubscribe-link"),
    ("/api/interesse/bestaetigen", "/api/preregistration/confirm"),
    (
        "/api/interesse/abmelden",
        "/api/preregistration/unsubscribe",
    ),
    ("/api/website/anmelden", "/api/website/subscribe"),
    ("/api/website/interesse", "/api/website/preregister"),
];

/// Path segments of the administration: former, English.
const ADMIN: [(&str, &str); 52] = [
    ("adresse", "address"),
    ("aktivieren", "activate"),
    ("andere-abmelden", "sign-out-others"),
    ("anhalten", "pause"),
    ("anmelden", "sign-in"),
    ("anmeldung", "sign-in"),
    ("aus", "disable"),
    ("beginnen", "begin"),
    ("benutzer", "users"),
    ("bestaetigung", "confirmation"),
    ("einrichten", "setup"),
    ("einstellungen", "settings"),
    ("empfaenger", "recipients"),
    ("empfaenger.csv", "recipients.csv"),
    ("entfernen", "remove"),
    ("entsperren", "unblock"),
    ("formulare", "forms"),
    ("fortsetzen", "resume"),
    ("freigeben", "release"),
    ("geraete", "devices"),
    ("kennung", "slug"),
    ("konto", "account"),
    ("kunden", "newsletter"),
    ("link-anfordern", "request-link"),
    ("loeschen", "delete"),
    ("mails-an-leser", "reader-mails"),
    ("mailserver", "mail-servers"),
    ("mandanten", "customers"),
    ("neu", "new"),
    ("optionen", "options"),
    ("passwort", "password"),
    ("passwort-vorschlag", "password-suggestion"),
    ("personen", "people"),
    ("rollen", "roles"),
    ("sitzung", "session"),
    ("sitzungen", "sessions"),
    ("sperren", "block"),
    ("standard", "default"),
    ("thema.js", "theme.js"),
    ("uebersicht", "overview"),
    ("versaende", "campaigns"),
    ("vorschau", "preview"),
    ("zweistufig", "two-factor"),
    // Already English, listed so that the table also names what stayed.
    ("code", "code"),
    ("icon", "icon"),
    ("api", "api"),
    ("tags", "tags"),
    ("templates", "templates"),
    ("media", "media"),
    ("import", "import"),
    ("server", "server"),
    ("drafts", "drafts"),
];

fn admin(rest: &str) -> String {
    match rest {
        "/personen/protokoll" => return "/audit-log".into(),
        "/versaende/neu" => return "/drafts/new".into(),
        _ => {}
    }
    let segments: Vec<&str> = rest.split('/').collect();
    let of_recipient = segments
        .iter()
        .any(|s| matches!(*s, "empfaenger" | "recipients"));
    segments
        .iter()
        .map(|s| {
            // „abmelden“ signs a person out, except on a recipient.
            if *s == "abmelden" {
                return if of_recipient {
                    "unsubscribe"
                } else {
                    "sign-out"
                };
            }
            ADMIN
                .iter()
                .find(|(old, _)| old == s)
                .map_or(*s, |(_, new)| *new)
        })
        .collect::<Vec<_>>()
        .join("/")
}

fn reader(path: &str) -> Option<String> {
    if let Some((_, new)) = READER.iter().find(|(old, _)| *old == path) {
        return Some((*new).into());
    }
    if let Some(newsletter) = path.strip_prefix("/anmelden/") {
        return Some(format!("/subscribe/{newsletter}"));
    }
    path.strip_prefix(PHOTOS).map(|f| format!("/photos/{f}"))
}

/// The English path of a former one; `None` if `path` is not a former path.
pub(crate) fn english(path: &str) -> Option<String> {
    if let Some(rest) = path.strip_prefix("/verwaltung") {
        return (rest.is_empty() || rest.starts_with('/'))
            .then(|| format!("/admin{}", admin(rest)));
    }
    if let Some(customer) = path.strip_prefix("/k/") {
        let (key, page) = customer.split_once('/')?;
        let page = format!("/{page}");
        return Some(format!("/c/{key}{}", reader(&page).unwrap_or(page)));
    }
    reader(path)
}

/// Whether a `GET` of the former path moves the browser to the English one. APIs and files are served directly. So
/// are the pages of the administration whose path below `/verwaltung/` has not changed: an app installed before
/// starts at `/verwaltung/` and leaves its window on a redirect; in a browser the page itself moves on to `/admin`.
fn redirects(old: &str, new: &str) -> bool {
    if let Some(rest) = new.strip_prefix("/admin") {
        let former = old.strip_prefix("/verwaltung").unwrap_or_default();
        let file = ["/api/", "/icon/", "/theme.js"]
            .iter()
            .any(|p| rest.starts_with(p));
        return !file && (former != rest || rest.is_empty());
    }
    !(new.starts_with("/api/") || new.starts_with("/photos/") || new.ends_with("/theme.css"))
}

/// Middleware in front of everything else, also before the mapping of customer addresses.
pub(crate) async fn gate(State(a): St, mut req: Request, next: Next) -> Response {
    let old = req.uri().path().to_string();
    if old == MOVE_SESSION && req.method() == Method::GET {
        let mut response = axum::http::StatusCode::NO_CONTENT.into_response();
        for cookie in crate::verwaltung::move_former_cookie(&a, req.headers()).await {
            response
                .headers_mut()
                .append(axum::http::header::SET_COOKIE, cookie);
        }
        return response;
    }
    let Some(new) = english(&old) else {
        return next.run(req).await;
    };
    let target = match req.uri().query() {
        Some(q) => format!("{new}?{q}"),
        None => new.clone(),
    };
    let read = matches!(*req.method(), Method::GET | Method::HEAD);
    // The cookie of a session from before reaches only the former path: hand it on to the new one.
    let cookies = if read && new.starts_with("/admin") && !new.starts_with("/admin/api/") {
        crate::verwaltung::move_former_cookie(&a, req.headers()).await
    } else {
        Vec::new()
    };
    let mut response = if read && redirects(&old, &new) {
        Redirect::temporary(&target).into_response()
    } else {
        match target.parse::<Uri>() {
            Ok(uri) => *req.uri_mut() = uri,
            Err(_) => return axum::http::StatusCode::NOT_FOUND.into_response(),
        }
        next.run(req).await
    };
    for cookie in cookies {
        response
            .headers_mut()
            .append(axum::http::header::SET_COOKIE, cookie);
    }
    response
}

#[cfg(test)]
mod tests {
    use super::english;

    #[test]
    fn former_paths_have_an_english_one() {
        for (old, new) in [
            (
                "/verwaltung/api/anmelden/passwort",
                "/admin/api/sign-in/password",
            ),
            ("/verwaltung/api/abmelden", "/admin/api/sign-out"),
            (
                "/verwaltung/api/konto/sitzungen/4/abmelden",
                "/admin/api/account/sessions/4/sign-out",
            ),
            (
                "/verwaltung/api/empfaenger/4/abmelden",
                "/admin/api/recipients/4/unsubscribe",
            ),
            (
                "/verwaltung/api/versaende/4/freigeben",
                "/admin/api/campaigns/4/release",
            ),
            ("/verwaltung/personen/protokoll", "/admin/audit-log"),
            ("/verwaltung/", "/admin/"),
            ("/k/verein/thema.css", "/c/verein/theme.css"),
            ("/k/verein/api", "/c/verein/api"),
            ("/fotos/abc.jpg", "/photos/abc.jpg"),
        ] {
            assert_eq!(english(old).as_deref(), Some(new), "{old}");
        }
    }

    #[test]
    fn english_and_unchanged_paths_stay() {
        for path in [
            "/admin/recipients",
            "/subscribe",
            "/mcp",
            "/oauth/token",
            "/.well-known/oauth-authorization-server",
            "/health",
            "/healthz",
            "/ready",
            "/api/website/subscribe",
            "/verwaltungsrat",
            "/anmeldenx",
        ] {
            assert_eq!(english(path), None, "{path}");
        }
    }
}
