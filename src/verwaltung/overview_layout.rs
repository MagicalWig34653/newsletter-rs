//! The own arrangement of the overview: everyone who sees the overview may arrange their own.
use super::*;
use crate::overview_layout as layout;

pub(super) async fn read(State(a): St, h: HeaderMap) -> Response {
    let s = tor!(a, h, false, Some("kontakte.lesen"));
    match layout::read(&a.o.store.fuer(s.mandant), s.benutzer.id, &s.zugriff).await {
        Ok(v) => ok(v),
        Err(e) => failure("Overview layout", e),
    }
}

#[derive(Deserialize)]
struct Arrangement {
    tiles: Value,
}

pub(super) async fn save(State(a): St, h: HeaderMap, body: Bytes) -> Response {
    let s = tor!(a, h, true, Some("kontakte.lesen"));
    let tiles = serde_json::from_slice::<Arrangement>(&body)
        .map_err(|_| "Die Anordnung ist unvollständig.".to_string())
        .and_then(|b| layout::parse(&s.zugriff, &b.tiles));
    let tiles = match tiles {
        Ok(t) => t,
        Err(e) => return fehler(StatusCode::BAD_REQUEST, &e),
    };
    match layout::save(&a.o.store.fuer(s.mandant), s.benutzer.id, &s.zugriff, tiles).await {
        Ok(v) => ok(v),
        Err(e) => failure("Save overview layout", e),
    }
}

pub(super) async fn reset(State(a): St, h: HeaderMap) -> Response {
    let s = tor!(a, h, true, Some("kontakte.lesen"));
    match layout::reset(&a.o.store.fuer(s.mandant), s.benutzer.id, &s.zugriff).await {
        Ok(v) => ok(v),
        Err(e) => failure("Save overview layout", e),
    }
}
