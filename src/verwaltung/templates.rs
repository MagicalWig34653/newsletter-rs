//! Templates in the administration: a draft saved for later, a new draft from one, rename, delete, and the small
//! preview of the list. Rights as for drafts: reading needs `versand.lesen`, everything else `versand.bearbeiten`.

use super::{
    VORSCHAU_CSP, fehler, koerper, log, mark_edited, ok, store_fehler, tag_draft_gate, tor,
    versand_gate,
};
use crate::web::St;
use axum::body::Bytes;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, HeaderValue, header};
use axum::response::{Html, IntoResponse, Response};
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Deserialize, Default)]
#[serde(default)]
struct Body {
    /// The draft to save as a template.
    campaign: Option<u64>,
    name: String,
    /// Subject of a new draft from a template; without, the template's.
    subject: Option<String>,
}

pub(super) async fn list(State(a): St, h: HeaderMap) -> Response {
    let s = tor!(a, h, false, Some("versand.lesen"));
    let umfang = s.zugriff.umfang("versand.lesen");
    let edit = s.zugriff.umfang("versand.bearbeiten");
    let st = a.o.store.fuer(s.mandant);
    let templates = match st.templates(&umfang).await {
        Ok(t) => t,
        Err(e) => return store_fehler("Vorlagen lesen", e),
    };
    let newsletters = match crate::rechte::newsletter_im_umfang(&st, &umfang).await {
        Ok(n) => n,
        Err(e) => return store_fehler("Newsletter lesen", e),
    };
    let several = newsletters.len() > 1;
    let list: Vec<Value> = templates
        .iter()
        .map(|t| {
            let newsletter = newsletters.iter().find(|(id, _, _)| *id == t.newsletter_id);
            json!({
                "id": t.id,
                "name": t.name,
                "subject": t.subject,
                "newsletter_id": t.newsletter_id,
                "newsletter": newsletter.filter(|_| several).map(|(_, _, name)| name),
                "updated": t.updated_at.and_utc(),
                "blocks": t.blocks.is_some(),
                "editable": edit.enthaelt(t.newsletter_id),
            })
        })
        .collect();
    ok(json!({"templates": list}))
}

pub(super) async fn save(State(a): St, h: HeaderMap, body: Bytes) -> Response {
    let s = tor!(a, h, true, Some("versand.bearbeiten"));
    let b: Body = koerper!(body);
    let Some(campaign) = b.campaign else {
        return fehler(
            axum::http::StatusCode::UNPROCESSABLE_ENTITY,
            "Bitte den Entwurf nennen.",
        );
    };
    if let Err(r) = versand_gate(&a, &s, campaign, &s.zugriff.umfang("versand.bearbeiten")).await {
        return r;
    }
    let st = a.o.store.fuer(s.mandant);
    if let Err(r) = tag_draft_gate(&st, &s, campaign, "versand.bearbeiten").await {
        return r;
    }
    match st
        .template_from_campaign(campaign, &b.name, (a.o.clock)())
        .await
    {
        Ok(id) => {
            log(
                &a,
                &s,
                "template.save",
                ("template", Some(id)),
                b.name.trim(),
            )
            .await;
            ok(json!({"id": id}))
        }
        Err(e) => store_fehler("Vorlage speichern", e),
    }
}

pub(super) async fn rename(
    State(a): St,
    h: HeaderMap,
    Path(id): Path<u64>,
    body: Bytes,
) -> Response {
    let s = tor!(a, h, true, Some("versand.bearbeiten"));
    let b: Body = koerper!(body);
    let st = a.o.store.fuer(s.mandant);
    match st
        .template_rename(
            id,
            &b.name,
            &s.zugriff.umfang("versand.bearbeiten"),
            (a.o.clock)(),
        )
        .await
    {
        Ok(()) => {
            log(
                &a,
                &s,
                "template.rename",
                ("template", Some(id)),
                b.name.trim(),
            )
            .await;
            ok(json!({"id": id}))
        }
        Err(e) => store_fehler("Vorlage umbenennen", e),
    }
}

pub(super) async fn delete(State(a): St, h: HeaderMap, Path(id): Path<u64>) -> Response {
    let s = tor!(a, h, true, Some("versand.bearbeiten"));
    let st = a.o.store.fuer(s.mandant);
    match st
        .template_delete(id, &s.zugriff.umfang("versand.bearbeiten"))
        .await
    {
        Ok(t) => {
            log(&a, &s, "template.delete", ("template", Some(id)), &t.name).await;
            ok(json!({"id": id}))
        }
        Err(e) => store_fehler("Vorlage löschen", e),
    }
}

pub(super) async fn create_draft(
    State(a): St,
    h: HeaderMap,
    Path(id): Path<u64>,
    body: Bytes,
) -> Response {
    let s = tor!(a, h, true, Some("versand.bearbeiten"));
    let b: Body = koerper!(body);
    let st = a.o.store.fuer(s.mandant);
    match st
        .draft_from_template(
            id,
            b.subject.as_deref(),
            &s.zugriff.umfang("versand.bearbeiten"),
            (a.o.clock)(),
        )
        .await
    {
        Ok(draft) => {
            mark_edited(&a, &s, &st, draft).await;
            log(&a, &s, "template.use", ("template", Some(id)), "").await;
            ok(json!({"id": draft}))
        }
        Err(e) => store_fehler("Entwurf aus Vorlage", e),
    }
}

/// The template as a small page for the list's thumbnail: its HTML, or its text when it has none. Same rules as
/// the draft preview: no script, no forms, no requests but https images.
pub(super) async fn preview(State(a): St, h: HeaderMap, Path(id): Path<u64>) -> Response {
    let s = tor!(a, h, false, Some("versand.lesen"));
    let st = a.o.store.fuer(s.mandant);
    let t = match st.template(id, &s.zugriff.umfang("versand.lesen")).await {
        Ok(t) => t,
        Err(e) => return store_fehler("Vorlage lesen", e),
    };
    let html = match t.body_html.as_deref() {
        Some(html) => crate::versand::vorschau_html(html),
        None => format!(
            "<!doctype html><meta charset=\"utf-8\"><body style=\"font-family:sans-serif;white-space:pre-wrap;\
             padding:16px\">{}</body>",
            crate::hilfe::html_escape(&t.body_text)
        ),
    };
    let mut r = Html(html).into_response();
    let k = r.headers_mut();
    k.insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_static(VORSCHAU_CSP),
    );
    k.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    r
}
