//! The mail editor asks here for the HTML of its blocks: built by `mail_blocks`, the same function every saved
//! mail is built with, so what the canvas shows is what goes out.

use super::{koerper, ok, store_fehler, tor};
use crate::mail_blocks::{self, Block, Context};
use crate::signup_mails::service;
use crate::web::{St, api};
use axum::body::Bytes;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Deserialize, Default)]
#[serde(default)]
struct Body {
    blocks: Value,
    /// Key of the mail to readers being edited; its canvas also shows the lines from the settings.
    mail: Option<String>,
    /// A newsletter draft: its canvas shows the lines of its footer.
    draft: bool,
    /// Number of that draft; without one it is not created yet.
    campaign: Option<u64>,
}

/// HTML and text of the whole mail (none while a block is broken), one HTML piece per block for the canvas, and the first broken block. A broken
/// block gets an empty piece, so a bad link never reaches the canvas.
pub(super) async fn render(State(a): St, h: HeaderMap, body: Bytes) -> Response {
    let s = tor!(a, h, false, Some("versand.lesen"));
    let b: Body = koerper!(body);
    let blocks = match mail_blocks::parse(&b.blocks.to_string()) {
        Ok(v) => v,
        Err(e) => return api(StatusCode::UNPROCESSABLE_ENTITY, json!({"fehler": e})),
    };
    let store = a.o.store.fuer(s.mandant);
    let mut ctx = match store.mail_context(&blocks, &a.o.public_url).await {
        Ok(ctx) => ctx,
        Err(e) => return store_fehler("read newsletter", e),
    };
    let mut text = None;
    if let Some((newsletter, kind)) = b.mail.as_deref().and_then(service::parse_key) {
        let own = match super::signup_mails::newsletters(&a, &s).await {
            Ok(v) => v,
            Err(r) => return r,
        };
        let service_ctx = service::Ctx {
            store: &store,
            public_url: &a.o.public_url,
            newsletters: &own,
            installation: false,
        };
        // Contact and legal lines are what every reader of this newsletter gets; an unknown one shows none.
        if kind.is_page() {
            // A page draws its own buttons and lines.
            if let Ok(look) = service::page_look(&service_ctx, newsletter, kind).await {
                ctx.reader = look;
            }
        }
        if let Ok((frame, whole)) =
            service::canvas_frame(&service_ctx, newsletter, kind, &blocks).await
        {
            ctx.frame = Some(frame);
            text = Some(whole);
        }
    }
    if b.draft {
        match draft_footer(&a, &s, b.campaign).await {
            Ok(footer) => ctx.frame = Some(footer.newsletter_values()),
            Err(r) => return r,
        }
    }
    let mut v = rendered(&blocks, &ctx);
    if let Some(text) = text
        && !v["text"].is_null()
    {
        v["text"] = json!(text);
    }
    ok(v)
}

/// The footer below a draft, in the words its readers get.
async fn draft_footer(
    a: &crate::web::App,
    s: &crate::benutzer::Sitzung,
    campaign: Option<u64>,
) -> Result<crate::signup_mails::Footer, Response> {
    let c = match campaign {
        Some(id) => {
            super::versand_gate(a, s, id, &s.zugriff.scope("versand.lesen")).await?;
            a.o.store
                .fuer(s.mandant)
                .campaign(id)
                .await
                .map_err(|e| store_fehler("Read draft", e))?
        }
        None => super::new_draft(s.mandant, (a.o.clock)()),
    };
    super::newsletter_footer(a, s, c, campaign).await
}

#[derive(Deserialize)]
pub(super) struct FooterQuery {
    campaign: Option<u64>,
}

/// The usual footer of a draft: what its lines say, to start from when one is changed, and the whole of it written
/// out for a mail of pasted HTML.
pub(super) async fn footer(
    State(a): St,
    h: HeaderMap,
    axum::extract::Query(q): axum::extract::Query<FooterQuery>,
) -> Response {
    let s = tor!(a, h, false, Some("versand.lesen"));
    let footer = match draft_footer(&a, &s, q.campaign).await {
        Ok(f) => f,
        Err(r) => return r,
    };
    let (html, text) = footer.newsletter_written_out();
    ok(json!({
        "lines": {
            "reason": footer.part_markup(mail_blocks::Part::Reason),
            "contact": footer.part_markup(mail_blocks::Part::Contact),
            "legal": footer.part_markup(mail_blocks::Part::Legal),
        },
        "html": html,
        "text": text,
        "unsubscribe_code": mail_blocks::UNSUBSCRIBE_CODE,
    }))
}

/// Blocks sent with a draft: HTML and text come from `mail_blocks` and replace what was sent; returns the blocks to
/// store next to them and whether the text is the person's own. Without blocks HTML and text stay as sent.
pub(super) async fn apply_blocks(
    st: &crate::store::Store,
    public_url: &str,
    blocks: Option<&Value>,
    text: &mut String,
    html: &mut Option<String>,
    text_manual: bool,
) -> Result<(Option<String>, bool), Response> {
    let Some(value) = blocks.filter(|v| !v.is_null()) else {
        return Ok((None, true));
    };
    let invalid = |e: String| {
        api(
            StatusCode::UNPROCESSABLE_ENTITY,
            json!({"fehler": e, "feld": "blocks"}),
        )
    };
    let list: Vec<Block> = serde_json::from_value(value.clone())
        .map_err(|e| invalid(format!("Die Bausteine sind nicht lesbar: {e}")))?;
    let ctx = st
        .mail_context(&list, public_url)
        .await
        .map_err(|e| store_fehler("read newsletter", e))?;
    let c = mail_blocks::content(Some(value), text, None, text_manual, &ctx).map_err(invalid)?;
    *text = c.text;
    *html = c.html;
    Ok((c.blocks, c.text_manual))
}

/// The answer of `render`; also used by the assistant's `draft_read`.
pub(crate) fn rendered(blocks: &[Block], ctx: &Context) -> Value {
    // Showing is not saving: whether a form belongs here is checked when the page or mail is saved.
    let ctx = &Context {
        allow_form: true,
        allow_others: true,
        allow_controls: true,
        allow_report: true,
        allow_frame: true,
        ..ctx.clone()
    };
    let broken = blocks
        .iter()
        .position(|b| mail_blocks::validate(std::slice::from_ref(b), ctx).is_err());
    // The editor shows each block in the page: an embedded image loads by its link there.
    let parts: Vec<String> = mail_blocks::canvas_parts(&mail_blocks::linked(blocks), ctx)
        .into_iter()
        .zip(blocks)
        .map(
            |(part, b)| match mail_blocks::validate(std::slice::from_ref(b), ctx) {
                Ok(()) => part,
                Err(_) => String::new(),
            },
        )
        .collect();
    let page = mail_blocks::canvas_page(blocks, ctx);
    let rows = mail_blocks::canvas_rows(blocks);
    match mail_blocks::validate(blocks, ctx) {
        Ok(()) => {
            // A mail to readers is a whole mail and brings its own text (`render`); a draft shows what is stored.
            let (html, text) = if matches!(blocks.first(), Some(Block::Page { whole: true, .. })) {
                (
                    mail_blocks::render_html(blocks, ctx),
                    mail_blocks::render_text(blocks),
                )
            } else {
                let stored = mail_blocks::without_default_footer(blocks.to_vec());
                mail_blocks::draft_content(&stored, ctx, None)
            };
            json!({
            "html": html,
            "text": text,
            "parts": parts,
            "page": page, "rows": rows,
            "error": null,
            })
        }
        // Nothing to send while a block is broken: no HTML that could carry its link.
        Err(text) => json!({"html": null, "text": null, "parts": parts, "page": page, "rows": rows,
                            "error": {"index": broken, "text": text}}),
    }
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct ConvertBody {
    html: String,
}

/// Converting pasted HTML into blocks for the mail editor. Nothing is saved: the editor shows before and after,
/// and "Übernehmen" puts the blocks into the mail, which is then saved like any other change.
pub(super) async fn convert(State(a): St, h: HeaderMap, body: Bytes) -> Response {
    let s = tor!(a, h, false, Some("versand.lesen"));
    let b: ConvertBody = koerper!(body);
    let st = a.o.store.fuer(s.mandant);
    let ctx = match st.convert_context(&b.html, &a.o.public_url).await {
        Ok(c) => c,
        Err(e) => return store_fehler("Read newsletter", e),
    };
    match crate::mail_convert::convert(&b.html, &ctx) {
        Ok(c) => ok(crate::mail_convert::answer(&c, &ctx)),
        Err(text) => api(StatusCode::UNPROCESSABLE_ENTITY, json!({"fehler": text})),
    }
}
