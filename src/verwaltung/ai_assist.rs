//! AI help in the mail editor: whether it is available (`GET .../ai-assist/status`) and the proposal itself
//! (`POST .../ai-assist`). It needs the right to edit drafts and never saves anything: the answer is only a
//! proposal that the person looks at and applies or discards in the editor.

use super::{api, koerper, ok, tor};
use crate::ai_assist::{self, AiError};
use crate::web::St;
use axum::body::Bytes;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use serde_json::json;

fn error_response(e: &AiError) -> Response {
    let status = StatusCode::from_u16(e.status()).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
    api(status, json!({"fehler": e.code(), "text": e.text()}))
}

pub(super) async fn status(State(a): St, h: HeaderMap) -> Response {
    let s = tor!(a, h, false, Some("versand.bearbeiten"));
    match ai_assist::status(&a.o.store, s.benutzer.id, (a.o.clock)()).await {
        Ok(st) => {
            let mut v = st.json();
            v["can_configure"] = json!(s.benutzer.superadmin);
            ok(v)
        }
        Err(e) => error_response(&e),
    }
}

pub(super) async fn suggest(State(a): St, h: HeaderMap, body: Bytes) -> Response {
    let s = tor!(a, h, true, Some("versand.bearbeiten"));
    let mut request: ai_assist::Request = koerper!(body);
    request.public_url = a.o.public_url.clone();
    match ai_assist::suggest(
        &a.o.store.fuer(s.mandant),
        &a.o.schluessel,
        &a.o.installation.claude_endpoint(),
        s.benutzer.id,
        (a.o.clock)(),
        &request,
    )
    .await
    {
        Ok(v) => ok(v.json()),
        Err(e) => error_response(&e),
    }
}
