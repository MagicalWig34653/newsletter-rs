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
    let accent = match a.o.store.fuer(s.mandant).kunde().await {
        Ok(k) => k.farbe().to_string(),
        Err(e) => return store_fehler("read newsletter", e),
    };
    ok(rendered(&blocks, &Context::new(&accent)))
}

/// The answer of `render`; also used by the assistant's `draft_read`.
pub(crate) fn rendered(blocks: &[Block], ctx: &Context) -> Value {
    let broken = blocks
        .iter()
        .position(|b| mail_blocks::validate(std::slice::from_ref(b), ctx).is_err());
    let parts: Vec<String> = blocks
        .iter()
        .map(
            |b| match mail_blocks::validate(std::slice::from_ref(b), ctx) {
                Ok(()) => mail_blocks::render_part(b, ctx),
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
