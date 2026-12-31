//! The filter bar of the lists "Versände", "Personen", "Tags" and "Formulare" (`crate::list_filter`).

use super::{failure, fehler, ok, tor};
use crate::list_filter::{self as lists, Filter, List, WRONG};
use crate::web::St;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use serde_json::json;

/// Which entries the filter in the address shows, with the sentence and the choices on offer.
pub(super) async fn show(
    State(a): St,
    h: HeaderMap,
    Path(list): Path<String>,
    Query(pairs): Query<Vec<(String, String)>>,
) -> Response {
    let Some(list) = List::parse(&list) else {
        return fehler(StatusCode::NOT_FOUND, "Diese Liste gibt es nicht.");
    };
    let s = tor!(a, h, false, Some(list.right()));
    let pairs = pairs.iter().map(|(k, v)| (k.as_str(), v.as_str()));
    let Some(mut filter) = Filter::from_pairs(list, pairs) else {
        return fehler(StatusCode::BAD_REQUEST, WRONG);
    };
    let store = a.o.store.fuer(s.mandant);
    let scope = s.zugriff.scope(list.right());
    let data = match lists::load(&store, list, &scope, (a.o.clock)()).await {
        Ok(data) => data,
        Err(e) => return failure("list filter", e),
    };
    let dropped = filter.drop_gone(&data);
    let ids = filter.ids(&data);
    ok(json!({
        "total": ids.len(),
        "ids": ids,
        "all": data.rows.len(),
        "sentence": filter.sentence(list, &data),
        "ways": filter.ways_out(list, &data),
        "choices": data.choices,
        "dropped": dropped,
    }))
}
