//! "Text ändern" (card 51A9F673; mails from blocks: card BDCDE5EA). Both calls only compute: the page saves the result like any
//! other change (automatic save with its version check, a new test mail afterwards).
//!
//! `open` marks the mail and keeps it as a preview of the person; `/admin/text-edit/{token}` serves it for a
//! frame the page may reach into (same origin, still no scripts). `apply` writes the changed places back.

use super::{fehler, koerper, ok, stored_html, tor, vorschau_merken};
use crate::mail_blocks::{self, Block, Context};
use crate::signup_mails::service;
use crate::text_edit::{self, Changes};
use crate::web::St;
use axum::body::Bytes;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{Html, IntoResponse, Response};
use serde::Deserialize;
use serde_json::{Value, json};

/// Like the preview, but without `sandbox`: the page reads what was typed. Scripts stay off (`default-src`).
const CSP: &str = "default-src 'none'; style-src 'unsafe-inline'; img-src 'self' https:; font-src https:; \
                   form-action 'none'; base-uri 'none'; frame-ancestors 'self'";

const NO_HTML: &str = "Diese Mail hat keine HTML-Fassung. Den Text ändern Sie im Feld „Text“.";

#[derive(Deserialize, Default)]
#[serde(default)]
struct Open {
    html: String,
    /// A mail from blocks sends them instead of HTML.
    blocks: Option<Value>,
    /// The key of a mail or page under "Mails an Leser": it is shown with its logo and footer.
    mail: Option<String>,
}

/// The one right of a request: blocks need what the canvas of "Gestalten" needs (also shown on "Mails an Leser"),
/// pasted HTML the right to edit the mail: a draft, or with `reader_mail` one under "Mails an Leser".
fn right(body: &[u8]) -> &'static str {
    let v = serde_json::from_slice::<Value>(body).unwrap_or_default();
    if !v["blocks"].is_null() {
        "versand.lesen"
    } else if v["reader_mail"] == true {
        "newsletter.verwalten"
    } else {
        "versand.bearbeiten"
    }
}

/// The blocks sent, with what is needed to build them.
async fn read_blocks(
    a: &crate::web::App,
    newsletter: u64,
    value: &Value,
) -> Result<(Vec<Block>, Context), Response> {
    let blocks = mail_blocks::parse(&value.to_string())
        .map_err(|e| fehler(StatusCode::UNPROCESSABLE_ENTITY, &e))?;
    let ctx =
        a.o.store
            .fuer(newsletter)
            .mail_context(&blocks, &a.o.public_url)
            .await
            .map_err(|e| super::store_fehler("read newsletter", e))?;
    Ok((blocks, ctx))
}

/// Logo and fixed lines of the confirmation mail are changed under "Gestalten"; typing works on the other blocks.
/// Returns those, and the parts set aside with their positions.
fn split_frame(blocks: Vec<Block>) -> (Vec<Block>, Vec<(usize, Block)>) {
    let (mut content, mut frame) = (vec![], vec![]);
    for (i, b) in blocks.into_iter().enumerate() {
        match b {
            Block::Logo { .. } | Block::Small { .. } => frame.push((i, b)),
            b => content.push(b),
        }
    }
    (content, frame)
}

/// The reader mail or page a request names, if the person may change it.
async fn reader_mail(
    a: &crate::web::App,
    s: &crate::benutzer::Sitzung,
    key: &str,
    blocks: &[Block],
) -> Result<service::Typing, Response> {
    let not_found = || fehler(StatusCode::NOT_FOUND, "Diese Mail gibt es nicht.");
    let (newsletter, kind) = service::parse_key(key).ok_or_else(not_found)?;
    let own = super::signup_mails::newsletters(a, s).await?;
    let store = a.o.store.fuer(s.mandant);
    let ctx = service::Ctx {
        store: &store,
        public_url: &a.o.public_url,
        newsletters: &own,
        installation: false,
    };
    service::typing(&ctx, newsletter, kind, blocks)
        .await
        .map_err(|_| not_found())
}

/// What the frame shows, and what stands in the places one can type into.
struct Marked {
    html: String,
    texts: Vec<String>,
    links: Vec<String>,
}

/// A campaign draft, or one's own HTML of a reader mail: the places of `source` as they stand.
fn marked_source(source: &str, frame: impl FnOnce(String) -> String) -> Marked {
    let places = text_edit::read(source);
    let words = |r| text_edit::text_of(source, r);
    Marked {
        html: frame(text_edit::annotate(source)),
        texts: places.texts.iter().map(words).collect(),
        links: places.links.iter().map(|l| words(&l.value)).collect(),
    }
}

/// A reader mail or page from blocks: it is shown as it arrives, with one's places numbered block by block, as they
/// are written back.
fn marked_reader_mail(mail: &service::Typing, blocks: &[Block], ctx: &Context) -> Marked {
    let (mut texts, mut links) = (vec![], vec![]);
    let ctx = &Context {
        reader: mail.reader.clone(),
        ..ctx.clone()
    };
    let html = mail.blocks(blocks, &mut |b| {
        let shown = mail_blocks::linked(std::slice::from_ref(b));
        let html = mail_blocks::render_part(&shown[0], ctx);
        let places = text_edit::read(&html);
        let marked = text_edit::annotate_from(&html, texts.len(), links.len());
        texts.extend(places.texts.iter().map(|r| text_edit::text_of(&html, r)));
        links.extend(
            places
                .links
                .iter()
                .map(|l| text_edit::text_of(&html, &l.value)),
        );
        marked
    });
    Marked {
        html: format!("{}{html}", text_edit::MARKER),
        texts,
        links,
    }
}

pub(super) async fn open(State(a): St, h: HeaderMap, body: Bytes) -> Response {
    let s = tor!(a, h, true, Some(right(&body)));
    let b: Open = koerper!(body);
    let marked = match &b.blocks {
        Some(value) => {
            let (blocks, ctx) = match read_blocks(&a, s.mandant, value).await {
                Ok(v) => v,
                Err(r) => return r,
            };
            match &b.mail {
                Some(key) => match reader_mail(&a, &s, key, &blocks).await {
                    Ok(mail) => marked_reader_mail(&mail, &blocks, &ctx),
                    Err(r) => return r,
                },
                // An embedded image loads by its link here, as on the canvas.
                None => {
                    let content = mail_blocks::linked(&split_frame(blocks).0);
                    marked_source(&mail_blocks::render_html(&content, &ctx), |m| m)
                }
            }
        }
        None if b.html.trim().is_empty() => {
            return fehler(StatusCode::UNPROCESSABLE_ENTITY, NO_HTML);
        }
        None => match &b.mail {
            Some(key) => match reader_mail(&a, &s, key, &[]).await {
                Ok(mail) => marked_source(&b.html, |m| mail.own_html(&m)),
                Err(r) => return r,
            },
            None => marked_source(&b.html, |m| m),
        },
    };
    let token = match vorschau_merken(&a.o.store, s.benutzer.id, &marked.html, (a.o.clock)()).await
    {
        Ok(t) => t,
        Err(e) => return super::failure("Prepare text change", e),
    };
    ok(json!({
        "url": format!("/admin/text-edit/{token}"),
        "texts": marked.texts,
        "links": marked.links,
    }))
}

pub(super) async fn page(State(a): St, h: HeaderMap, Path(token): Path<String>) -> Response {
    let html = match stored_html(&a, &h, &token).await {
        Ok(h) => h,
        Err(r) => return r,
    };
    if !html.starts_with(text_edit::MARKER) {
        return fehler(StatusCode::NOT_FOUND, "Nicht gefunden.");
    }
    let mut r = Html(html).into_response();
    let k = r.headers_mut();
    k.insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_static(CSP),
    );
    k.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    r
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Apply {
    /// The HTML as it was when "Text ändern" opened; the changes count from there.
    html: String,
    /// The blocks as they were then, for a mail from blocks; the changes go into them.
    blocks: Option<Value>,
    /// The text version as it is now (the person may have changed it meanwhile).
    text: String,
    #[serde(flatten)]
    changes: Changes,
    /// Passages typed since the last call, for the text version: what stands there now and what replaces it.
    text_sync: Vec<Sync>,
}

#[derive(Deserialize)]
struct Sync {
    index: usize,
    old: String,
    new: String,
}

pub(super) async fn apply(State(a): St, h: HeaderMap, body: Bytes) -> Response {
    let s = tor!(a, h, true, Some(right(&body)));
    let b: Apply = koerper!(body);
    let (key, changed) = match &b.blocks {
        Some(value) => {
            let (blocks, ctx) = match read_blocks(&a, s.mandant, value).await {
                Ok(v) => v,
                Err(r) => return r,
            };
            let (content, frame) = split_frame(blocks);
            match mail_blocks::change_places(&content, &ctx, &b.changes) {
                Ok(mut next) => {
                    for (i, part) in frame {
                        next.insert(i.min(next.len()), part);
                    }
                    ("blocks", json!(next))
                }
                Err(t) => return fehler(StatusCode::UNPROCESSABLE_ENTITY, &t),
            }
        }
        None => {
            if b.html.trim().is_empty() {
                return fehler(StatusCode::UNPROCESSABLE_ENTITY, NO_HTML);
            }
            match text_edit::apply(&b.html, &b.changes) {
                Ok(h) => ("html", Value::String(h)),
                Err(t) => return fehler(StatusCode::UNPROCESSABLE_ENTITY, &t),
            }
        }
    };
    // The text version follows each passage it contains word for word; the page names the others.
    let mut text = b.text;
    let mut unchanged = vec![];
    for s in &b.text_sync {
        if s.old.trim() == s.new.trim() {
            continue;
        }
        match text_edit::replace_in_text(&text, &s.old, &s.new) {
            Some(t) => text = t,
            None => unchanged.push(s.index),
        }
    }
    let mut answer = json!({"text": text, "text_unchanged": unchanged});
    answer[key] = changed;
    ok(answer)
}
