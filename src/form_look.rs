//! The look of a newsletter's website for the preview of its forms (card 656D40E8): the server reads the styles of
//! one page. Only the websites entered for the newsletter, only https, never an address in an internal network (also
//! not after a redirect), with limits on size, number and time. The styles are only ever shown in the preview.

use crate::html_read::{self, Node};
use crate::mailserver::AufloeserFn;
use serde::{Deserialize, Serialize};
use std::net::SocketAddr;
use std::time::Duration;

const MAX_PAGE: usize = 1024 * 1024;
const MAX_CSS: usize = 1024 * 1024;
const MAX_SHEETS: usize = 12;
const MAX_REDIRECTS: usize = 3;
const TIME_PER_FILE: Duration = Duration::from_secs(6);
const TIME_IN_ALL: Duration = Duration::from_secs(20);

/// An element around the form on the page; rules like `.footer .nl-email` need it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Around {
    pub name: String,
    pub class: String,
    pub id: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Look {
    pub page_url: String,
    pub css: String,
    pub around: Vec<Around>,
    /// Styles that are missing in the preview, by address.
    pub missing: Vec<String>,
}

/// Who may be asked. `local` is only the test hook of the E2E build: http and this machine.
pub struct Rules<'a> {
    pub hosts: &'a [String],
    pub local: bool,
    /// Replaces the system's DNS in tests.
    pub resolver: Option<&'a AufloeserFn>,
}

impl Rules<'_> {
    /// Whether this address may be fetched at all, before its name is looked up.
    fn allows(&self, u: &url::Url) -> bool {
        let scheme =
            u.scheme() == "https" && u.port().is_none() || (self.local && u.scheme() == "http");
        scheme
            && u.username().is_empty()
            && u.password().is_none()
            && u.host_str()
                .is_some_and(|h| self.hosts.iter().any(|x| x.eq_ignore_ascii_case(h)))
    }
}

enum Refused {
    /// Another website, or not https.
    Host,
    /// The name leads into an internal network.
    Internal,
    NotFound,
    Status(u16),
    Size,
    Kind,
    Connection,
}

/// One file: every redirect is checked like the first address, and the connection goes to the address that was
/// checked (a second lookup could answer differently).
async fn fetch(
    start: &url::Url,
    rules: &Rules<'_>,
    kinds: &[&str],
    max: usize,
) -> Result<(url::Url, Vec<u8>), Refused> {
    let mut u = start.clone();
    for _ in 0..=MAX_REDIRECTS {
        if !rules.allows(&u) {
            return Err(Refused::Host);
        }
        let host = u.host_str().unwrap_or_default().to_string();
        let port = u.port_or_known_default().unwrap_or(443);
        let addresses = crate::mailserver::ziel_aufloesen(&host, port, rules.local, rules.resolver)
            .await
            .map_err(|e| match e {
                crate::mailserver::ZielFehler::NichtGefunden => Refused::NotFound,
                crate::mailserver::ZielFehler::Intern => Refused::Internal,
            })?;
        let addresses: Vec<SocketAddr> = addresses
            .iter()
            .map(|ip| SocketAddr::new(*ip, port))
            .collect();
        let client = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .no_proxy()
            .timeout(TIME_PER_FILE)
            .user_agent("newsletter-form-preview")
            .resolve_to_addrs(&host, &addresses)
            .build()
            .map_err(|_| Refused::Connection)?;
        let mut r = client
            .get(u.clone())
            .send()
            .await
            .map_err(|_| Refused::Connection)?;
        if r.status().is_redirection() {
            let next = r
                .headers()
                .get(reqwest::header::LOCATION)
                .and_then(|l| l.to_str().ok())
                .and_then(|l| u.join(l).ok());
            u = next.ok_or(Refused::Status(r.status().as_u16()))?;
            continue;
        }
        if !r.status().is_success() {
            return Err(Refused::Status(r.status().as_u16()));
        }
        let kind = r
            .headers()
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.split(';').next())
            .unwrap_or_default()
            .trim()
            .to_ascii_lowercase();
        if !kinds.contains(&kind.as_str()) {
            return Err(Refused::Kind);
        }
        let mut data = Vec::new();
        while let Some(part) = r.chunk().await.map_err(|_| Refused::Connection)? {
            if data.len() + part.len() > max {
                return Err(Refused::Size);
            }
            data.extend_from_slice(&part);
        }
        return Ok((u, data));
    }
    Err(Refused::Connection)
}

fn page_error(e: Refused, host: &str) -> String {
    match e {
        Refused::Host => format!(
            "Die Seite leitet auf eine Website weiter, die für diesen Newsletter nicht eingetragen ist ({host}). \
             Bitte tragen Sie die endgültige Adresse der Seite ein."
        ),
        Refused::Internal => {
            format!("Die Adresse {host} liegt in einem privaten Netz und wird nicht abgerufen.")
        }
        Refused::NotFound => {
            format!("Die Adresse {host} ist nicht zu finden. Bitte prüfen Sie die Schreibweise.")
        }
        Refused::Status(404) => "Unter dieser Adresse gibt es keine Seite.".into(),
        Refused::Status(n) => {
            format!("Die Seite hat nicht geantwortet wie erwartet (Antwort {n}).")
        }
        Refused::Size => "Die Seite ist zu groß, um ihr Aussehen zu laden.".into(),
        Refused::Kind => "Unter dieser Adresse steht keine Webseite.".into(),
        Refused::Connection => {
            format!("{host} antwortet gerade nicht. Bitte versuchen Sie es später noch einmal.")
        }
    }
}

/// The address as entered, checked against the websites of the newsletter; the message is for the person.
pub fn page_address(input: &str, rules: &Rules<'_>) -> Result<url::Url, String> {
    let input = input.trim();
    if input.is_empty() {
        return Err("Bitte tragen Sie die Adresse einer Seite Ihrer Website ein.".into());
    }
    let full = if input.contains("://") {
        input.to_string()
    } else {
        format!("https://{input}")
    };
    let mut u = url::Url::parse(&full)
        .ok()
        .filter(|u| u.host_str().is_some() && full.len() <= 500)
        .ok_or("Das ist keine gültige Adresse. Beispiel: https://www.ihre-praxis.de/newsletter.")?;
    u.set_fragment(None);
    if u.scheme() != "https" && !rules.local {
        return Err("Die Adresse muss mit https:// beginnen.".into());
    }
    let host = u.host_str().unwrap_or_default().to_string();
    if !rules.hosts.iter().any(|h| h.eq_ignore_ascii_case(&host)) {
        return Err(if rules.hosts.is_empty() {
            "Für diesen Newsletter ist noch keine Website eingetragen. Tragen Sie sie zuerst unter „Schutz vor Bots“ \
             ein."
                .into()
        } else {
            format!(
                "{host} ist für diesen Newsletter nicht eingetragen. Möglich: {}. Weitere Websites tragen Sie unter \
                 „Schutz vor Bots“ ein.",
                rules.hosts.join(", ")
            )
        });
    }
    if !rules.allows(&u) {
        return Err(
            "Bitte nur die normale Adresse der Seite eintragen, ohne Port und Anmeldedaten.".into(),
        );
    }
    Ok(u)
}

/// Reads the styles of a page.
pub async fn load(input: &str, rules: &Rules<'_>) -> Result<Look, String> {
    let page = page_address(input, rules)?;
    let host = page.host_str().unwrap_or_default().to_string();
    match tokio::time::timeout(TIME_IN_ALL, load_page(&page, &host, rules)).await {
        Ok(r) => r,
        Err(_) => Err(page_error(Refused::Connection, &host)),
    }
}

async fn load_page(page: &url::Url, host: &str, rules: &Rules<'_>) -> Result<Look, String> {
    let (base, body) = fetch(
        page,
        rules,
        &["text/html", "application/xhtml+xml"],
        MAX_PAGE,
    )
    .await
    .map_err(|e| page_error(e, host))?;
    let nodes = html_read::parse(&String::from_utf8_lossy(&body));
    let mut sheets = Vec::new();
    collect(&nodes, &mut sheets);
    let mut look = Look {
        page_url: page.to_string(),
        css: String::new(),
        around: around(&nodes),
        missing: Vec::new(),
    };
    let miss = |look: &mut Look, what: String| {
        if !look.missing.contains(&what) && look.missing.len() < 20 {
            look.missing.push(what);
        }
    };
    let mut loaded = 0;
    for sheet in sheets {
        let (css, at) = match sheet.source {
            Source::Inline(css) => (css, base.clone()),
            Source::Link(href) => {
                let Ok(u) = base.join(&href) else { continue };
                let name = shown(&u);
                loaded += 1;
                if loaded > MAX_SHEETS {
                    miss(&mut look, name);
                    continue;
                }
                match fetch(&u, rules, &["text/css"], MAX_CSS).await {
                    Ok((at, css)) => (String::from_utf8_lossy(&css).into_owned(), at),
                    Err(_) => {
                        miss(&mut look, name);
                        continue;
                    }
                }
            }
        };
        for import in imports(&css) {
            if let Ok(u) = at.join(&import) {
                miss(&mut look, shown(&u));
            }
        }
        let css = absolute(&css, &at);
        if look.css.len() + css.len() > MAX_CSS {
            miss(&mut look, shown(&at));
            continue;
        }
        if sheet.media.is_empty() {
            look.css.push_str(&css);
        } else {
            look.css
                .push_str(&format!("@media {} {{\n{css}\n}}", sheet.media));
        }
        look.css.push('\n');
    }
    // Nothing in here may end the `<style>` of the preview; for CSS `<\/` is the same as `</`.
    look.css = look.css.replace("</", "<\\/").replace("<!--", "");
    if look.css.trim().is_empty() {
        return Err("Auf dieser Seite ließ sich kein Aussehen (CSS) lesen.".into());
    }
    Ok(look)
}

/// Host and path of a style file, for the message what is missing.
fn shown(u: &url::Url) -> String {
    format!("{}{}", u.host_str().unwrap_or_default(), u.path())
        .chars()
        .take(120)
        .collect()
}

enum Source {
    Inline(String),
    Link(String),
}

struct Sheet {
    source: Source,
    media: String,
}

fn collect(nodes: &[Node], out: &mut Vec<Sheet>) {
    for n in nodes {
        let media: String = n
            .attribute("media")
            .unwrap_or_default()
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || " ():-,.<>=".contains(*c))
            .collect();
        let media = if media.trim() == "all" {
            String::new()
        } else {
            media.trim().to_string()
        };
        match n.name() {
            "style" => {
                let css = n
                    .children()
                    .iter()
                    .filter_map(|c| match c {
                        Node::Text { text, .. } => Some(text.as_str()),
                        Node::Element { .. } => None,
                    })
                    .collect();
                out.push(Sheet {
                    source: Source::Inline(css),
                    media,
                });
            }
            "link" => {
                let rel = n.attribute("rel").unwrap_or_default().to_ascii_lowercase();
                let rel: Vec<&str> = rel.split_whitespace().collect();
                if let Some(href) = n.attribute("href")
                    && rel.contains(&"stylesheet")
                    && !rel.contains(&"alternate")
                {
                    out.push(Sheet {
                        source: Source::Link(href.trim().to_string()),
                        media,
                    });
                }
            }
            "script" | "noscript" | "template" => {}
            _ => collect(n.children(), out),
        }
    }
}

/// The elements around the first sign-up form of the page, outermost first; without one only `html` and `body`.
fn around(nodes: &[Node]) -> Vec<Around> {
    fn find<'a>(nodes: &'a [Node], path: &mut Vec<&'a Node>, body: &mut Vec<&'a Node>) -> bool {
        for n in nodes {
            if !matches!(n, Node::Element { .. }) {
                continue;
            }
            let class = n.attribute("class").unwrap_or_default();
            if (n.name() == "form" && class.split_whitespace().any(|c| c == "nl-form"))
                || n.attribute("data-newsletter-form").is_some()
            {
                return true;
            }
            path.push(n);
            if n.name() == "body" {
                *body = path.clone();
            }
            if find(n.children(), path, body) {
                return true;
            }
            path.pop();
        }
        false
    }
    let (mut path, mut body) = (Vec::new(), Vec::new());
    let path = if find(nodes, &mut path, &mut body) {
        path
    } else {
        body
    };
    let clean = |v: Option<&str>| v.unwrap_or_default().chars().take(300).collect::<String>();
    path.into_iter()
        .take(40)
        .map(|n| Around {
            name: match n.name() {
                known @ ("html" | "body" | "main" | "section" | "article" | "aside" | "header"
                | "footer" | "nav" | "div") => known.to_string(),
                _ => "div".to_string(),
            },
            class: clean(n.attribute("class")),
            id: clean(n.attribute("id")),
        })
        .collect()
}

/// The addresses of `@import` rules: they are not followed, only named as missing.
fn imports(css: &str) -> Vec<String> {
    css.match_indices("@import")
        .take(20)
        .filter_map(|(i, _)| {
            let rule = css[i + 7..].split(';').next()?.trim();
            let rule = rule.strip_prefix("url(").unwrap_or(rule).trim();
            let end = rule
                .find(|c: char| c == ')' || c.is_whitespace())
                .unwrap_or(rule.len());
            Some(rule[..end].trim_matches(['"', '\'']).to_string()).filter(|a| !a.is_empty())
        })
        .collect()
}

/// Relative addresses in `url(…)` become whole ones: in the preview they would lead to the newsletter system.
fn absolute(css: &str, base: &url::Url) -> String {
    let mut out = String::with_capacity(css.len());
    let mut rest = css;
    while let Some(i) = rest.find("url(") {
        out.push_str(&rest[..i + 4]);
        rest = &rest[i + 4..];
        let Some(end) = rest.find(')') else { break };
        let address = rest[..end].trim().trim_matches(['"', '\'']);
        let fixed = address.starts_with('#') || address.starts_with("data:") || address.is_empty();
        match base.join(address) {
            Ok(u) if !fixed && matches!(u.scheme(), "http" | "https") => {
                out.push('"');
                out.push_str(&u.as_str().replace('"', "%22"));
                out.push('"');
            }
            _ => out.push_str(&rest[..end]),
        }
        rest = &rest[end..];
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::IpAddr;

    fn hosts() -> Vec<String> {
        vec![
            "www.example.test".into(),
            "127.0.0.1".into(),
            "localhost".into(),
        ]
    }

    fn internal(_: &str, _: u16) -> Vec<IpAddr> {
        vec!["203.0.113.7".parse().unwrap(), "10.0.0.5".parse().unwrap()]
    }

    #[tokio::test]
    async fn internal_and_foreign_addresses_are_refused() {
        let hosts = hosts();
        let rules = Rules {
            hosts: &hosts,
            local: false,
            resolver: Some(&internal),
        };
        for (address, word) in [
            ("https://www.example.test/", "privaten Netz"),
            ("https://127.0.0.1/", "privaten Netz"),
            ("https://localhost/", "privaten Netz"),
            ("https://andere.example.test/", "nicht eingetragen"),
            (
                "https://www.example.test.evil.example/",
                "nicht eingetragen",
            ),
            (
                "https://www.example.test@evil.example/",
                "nicht eingetragen",
            ),
            ("https://169.254.169.254/latest/", "nicht eingetragen"),
            ("http://www.example.test/", "https://"),
            ("file:///etc/passwd", "keine gültige Adresse"),
            ("https://www.example.test:8443/", "ohne Port"),
            ("https://u:p@www.example.test/", "ohne Port"),
            ("", "Bitte tragen Sie"),
        ] {
            let e = load(address, &rules).await.unwrap_err();
            assert!(e.contains(word), "{address}: {e}");
        }
        let none = Rules {
            hosts: &[],
            local: false,
            resolver: Some(&internal),
        };
        assert!(
            load("https://www.example.test", &none)
                .await
                .unwrap_err()
                .contains("noch keine Website")
        );
    }

    /// A small website; each path answers with its own head and body.
    async fn website(pages: &'static [(&'static str, &'static str, &'static str)]) -> String {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://127.0.0.1:{}", l.local_addr().unwrap().port());
        tokio::spawn(async move {
            while let Ok((mut s, _)) = l.accept().await {
                let mut b = [0; 2048];
                let n = s.read(&mut b).await.unwrap_or(0);
                let line = String::from_utf8_lossy(&b[..n]).into_owned();
                let path = line.split(' ').nth(1).unwrap_or("/").to_string();
                let answer = pages.iter().find(|(p, _, _)| *p == path).map_or(
                    "HTTP/1.1 404 Not Found\r\nconnection: close\r\ncontent-length: 0\r\n\r\n".to_string(),
                    |(_, head, body)| {
                        format!("HTTP/1.1 {head}\r\nconnection: close\r\ncontent-length: {}\r\n\r\n{body}", body.len())
                    },
                );
                let _ = s.write_all(answer.as_bytes()).await;
            }
        });
        base
    }

    #[tokio::test]
    async fn reads_the_styles_of_the_page_and_names_what_is_missing() {
        let base = website(&[
            ("/newsletter", "200 OK\r\ncontent-type: text/html; charset=utf-8",
             "<html class=\"js\"><head><link rel=\"stylesheet\" href=\"css/a.css\"><link rel=stylesheet href=\"https://fonts.example.test/f.css\">\
              <link rel=\"stylesheet\" href=\"/gone.css\"><link rel=\"stylesheet\" href=\"/data.json\">\
              <style media=\"(max-width: 600px)\">.b{color:red}</style></head>\
              <body class=\"home\"><script>x</script><footer id=\"foot\" class=\"dark\"><form class=\"x nl-form\"></form></footer></body></html>"),
            ("/css/a.css", "200 OK\r\ncontent-type: text/css",
             "@import url(\"more.css\");.a{background:url(../img/a.png)}</style><script>alert(1)</script>"),
            ("/data.json", "200 OK\r\ncontent-type: application/json", "{\"secret\":1}"),
        ])
        .await;
        let hosts = hosts();
        let rules = Rules {
            hosts: &hosts,
            local: true,
            resolver: None,
        };
        let look = load(&format!("{base}/newsletter#x"), &rules).await.unwrap();
        assert!(
            look.css.contains(&format!("url(\"{base}/img/a.png\")")),
            "{}",
            look.css
        );
        assert!(
            look.css
                .contains("@media (max-width: 600px) {\n.b{color:red}"),
            "{}",
            look.css
        );
        assert!(
            !look.css.contains("</") && !look.css.contains("secret"),
            "{}",
            look.css
        );
        assert_eq!(
            look.missing,
            [
                "127.0.0.1/css/more.css",
                "fonts.example.test/f.css",
                "127.0.0.1/gone.css",
                "127.0.0.1/data.json"
            ]
        );
        let names: Vec<(&str, &str, &str)> = look
            .around
            .iter()
            .map(|a| (a.name.as_str(), a.class.as_str(), a.id.as_str()))
            .collect();
        assert_eq!(
            names,
            [
                ("html", "js", ""),
                ("body", "home", ""),
                ("footer", "dark", "foot")
            ]
        );
    }

    #[tokio::test]
    async fn a_redirect_is_checked_like_the_first_address() {
        let base = website(&[
            (
                "/away",
                "302 Found\r\nlocation: http://evil.example.test/",
                "",
            ),
            ("/loop", "302 Found\r\nlocation: /loop", ""),
            ("/json", "200 OK\r\ncontent-type: application/json", "{}"),
        ])
        .await;
        let hosts = hosts();
        let rules = Rules {
            hosts: &hosts,
            local: true,
            resolver: None,
        };
        for (path, word) in [
            ("/away", "leitet auf eine Website weiter"),
            ("/loop", "antwortet gerade nicht"),
            ("/json", "keine Webseite"),
            ("/none", "keine Seite"),
        ] {
            let e = load(&format!("{base}{path}"), &rules).await.unwrap_err();
            assert!(e.contains(word), "{path}: {e}");
        }
    }
}
