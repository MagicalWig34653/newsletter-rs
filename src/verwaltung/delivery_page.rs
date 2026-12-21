//! Page "Zustellung" (card FBE7AD78, package 1): what happened to the mails of one send, from the data the program
//! already has. Needs `versand.lesen` and shows only sends within the person's scope.

use super::{fehler, ok, store_fehler, tor, versand_gate};
use crate::web::St;
use axum::extract::{Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Deserialize)]
pub(super) struct Params {
    campaign: Option<u64>,
}

fn send_json(c: &crate::versand::Campaign) -> Value {
    json!({"id": c.id, "subject": c.subject, "status": c.status, "approved_at": c.approved_at,
           "finished_at": c.finished_at})
}

/// The sends to choose from (released ones, newest first) and the summary of the chosen one, by default the newest.
pub(super) async fn page(State(a): St, h: HeaderMap, Query(p): Query<Params>) -> Response {
    let s = tor!(a, h, false, Some("versand.lesen"));
    let scope = s.zugriff.umfang("versand.lesen");
    let st = a.o.store.fuer(s.mandant);
    let all = match st.list_campaigns(200, &scope).await {
        Ok(l) => l,
        Err(e) => return store_fehler("Versände lesen", e),
    };
    let mut sends: Vec<&crate::versand::Campaign> =
        all.iter().filter(|c| c.status != "draft").collect();
    // Newest release first, whatever order the campaigns were created in.
    sends.sort_by(|a, b| b.approved_at.cmp(&a.approved_at).then(b.id.cmp(&a.id)));
    let chosen = match p.campaign {
        // A send outside the list (older than 200, another customer's, a draft) is only found if the scope allows it.
        Some(id) => {
            if let Err(r) = versand_gate(&a, &s, id, &scope).await {
                return r;
            }
            match st.campaign(id).await {
                Ok(c) if c.status != "draft" => Some(c),
                Ok(_) => return fehler(StatusCode::NOT_FOUND, "Nicht gefunden."),
                Err(e) => return store_fehler("Versand lesen", e),
            }
        }
        None => sends.first().map(|c| (*c).clone()),
    };
    let selected = match chosen {
        Some(c) => match st.delivery_summary(c.id).await {
            Ok(summary) => {
                json!({"id": c.id, "subject": c.subject, "status": c.status, "approved_at": c.approved_at,
                       "summary": summary})
            }
            Err(e) => return store_fehler("Zustellung lesen", e),
        },
        None => Value::Null,
    };
    ok(
        json!({"sends": sends.iter().map(|c| send_json(c)).collect::<Vec<_>>(), "selected": selected}),
    )
}
