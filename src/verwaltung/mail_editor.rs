//! The mail editor asks here for the HTML of its blocks: built by `mail_blocks`, the same function every saved
//! mail is built with, so what the canvas shows is what goes out.

use super::{koerper, ok, store_fehler, tor};
use crate::mail_blocks::{self, Block, Context};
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
    match a
        .o
        .store
        .fuer(s.mandant)
        .mail_context(&blocks, &a.o.public_url)
        .await
    {
        Ok(ctx) => ok(rendered(&blocks, &ctx)),
        Err(e) => store_fehler("Kunde lesen", e),
    }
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
        .map_err(|e| store_fehler("Kunde lesen", e))?;
    let c = mail_blocks::content(Some(value), text, None, text_manual, &ctx).map_err(invalid)?;
    *text = c.text;
    *html = c.html;
    Ok((c.blocks, c.text_manual))
}

/// The answer of `render`; also used by the assistant's `draft_read`.
pub(crate) fn rendered(blocks: &[Block], ctx: &Context) -> Value {
    let broken = blocks
        .iter()
        .position(|b| mail_blocks::validate(std::slice::from_ref(b), ctx).is_err());
    // The editor shows each block in the page: an embedded image loads by its link there.
    let parts: Vec<String> = blocks
        .iter()
        .map(
            |b| match mail_blocks::validate(std::slice::from_ref(b), ctx) {
                Ok(()) => match b {
                    Block::Image {
                        media, link, align, ..
                    } => mail_blocks::render_part(
                        &Block::Image {
                            media: *media,
                            embed: false,
                            link: link.clone(),
                            align: *align,
                        },
                        ctx,
                    ),
                    _ => mail_blocks::render_part(b, ctx),
                },
                Err(_) => String::new(),
            },
        )
        .collect();
    match mail_blocks::validate(blocks, ctx) {
        Ok(()) => json!({
            "html": mail_blocks::render_html(blocks, ctx),
            "text": mail_blocks::render_text(blocks),
            "parts": parts,
            "error": null,
        }),
        // Nothing to send while a block is broken: no HTML that could carry its link.
        Err(text) => json!({"html": null, "text": null, "parts": parts,
                            "error": {"index": broken, "text": text}}),
    }
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct ConvertBody {
    /// Save the conversion ("Übernehmen"); otherwise only before and after.
    execute: bool,
    /// State of the draft the preview was made from; a changed draft is not saved.
    revision: String,
}

/// Converting a pasted mail into blocks: before and after, saved only with `execute` on the state shown.
pub(super) async fn convert(
    State(a): St,
    h: HeaderMap,
    axum::extract::Path(id): axum::extract::Path<u64>,
    body: Bytes,
) -> Response {
    use crate::mail_convert::{ConvertError, Mode};
    let s = tor!(a, h, true, Some("versand.bearbeiten"));
    if let Err(r) = super::versand_gate(&a, &s, id, &s.zugriff.umfang("versand.bearbeiten")).await {
        return r;
    }
    let b: ConvertBody = koerper!(body);
    let st = a.o.store.fuer(s.mandant);
    if b.execute
        && let Err(r) = super::tag_draft_gate(&st, &s, id, "versand.bearbeiten").await
    {
        return r;
    }
    let mode = if b.execute {
        Mode::Save(Some(&b.revision))
    } else {
        Mode::Preview
    };
    match st.convert_campaign(id, mode).await {
        Ok(c) => {
            if c.saved {
                super::log(
                    &a,
                    &s,
                    "campaign.convert_blocks",
                    ("campaign", Some(id)),
                    "",
                )
                .await;
            }
            ok(c.json())
        }
        Err(ConvertError::Refused(text)) => {
            api(StatusCode::UNPROCESSABLE_ENTITY, json!({"fehler": text}))
        }
        Err(ConvertError::Changed) => super::fehler(
            StatusCode::CONFLICT,
            "Der Entwurf wurde inzwischen geändert. Bitte den Vergleich neu öffnen.",
        ),
        Err(ConvertError::Store(e)) => store_fehler("Entwurf umwandeln", e),
    }
}
