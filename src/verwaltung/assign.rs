//! "Assign to another customer", only for who manages all customers. What happens is decided by
//! [`crate::assign`].

use super::*;
use crate::assign::{self, Actor, ObjectType, Outcome, Request};

fn actor(s: &Sitzung) -> Actor {
    Actor {
        user: Some(s.benutzer.id),
        way: "web",
    }
}

fn request(body: &Bytes) -> Result<Request, Response> {
    serde_json::from_slice(body)
        .map_err(|_| fehler(StatusCode::BAD_REQUEST, "Die Anfrage ist ungültig."))
}

pub(super) async fn targets(State(a): St, h: HeaderMap) -> Response {
    if let Err(r) = superadmin(&a, &h, false).await {
        return r;
    }
    match assign::targets(&a.o.store).await {
        Ok(t) => ok(json!({"customers": t})),
        Err(e) => store_fehler("Ziele lesen", e),
    }
}

pub(super) async fn preview(State(a): St, h: HeaderMap, body: Bytes) -> Response {
    let s = match superadmin(&a, &h, true).await {
        Ok(s) => s,
        Err(r) => return r,
    };
    let q = match request(&body) {
        Ok(q) => q,
        Err(r) => return r,
    };
    match assign::preview(&a.o.store, &q, actor(&s), (a.o.clock)()).await {
        Ok(p) => ok(json!(p)),
        Err(e) => store_fehler("Vorschau zum Zuweisen", e),
    }
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Code {
    code: String,
}

pub(super) async fn apply(State(a): St, h: HeaderMap, body: Bytes) -> Response {
    let s = match superadmin(&a, &h, true).await {
        Ok(s) => s,
        Err(r) => return r,
    };
    bestaetigt!(a, s, "Sie weisen etwas einem anderen Newsletter zu.");
    let q = match request(&body) {
        Ok(q) => q,
        Err(r) => return r,
    };
    let code = koerper!(body);
    let Code { code } = code;
    match assign::assign(&a.o.store, &q, &code, actor(&s), (a.o.clock)()).await {
        Ok(Outcome::Done(p)) => {
            // The preview announced the hint mail to a person who is new at the target.
            if q.object_type == ObjectType::Person && p.existing.is_empty() {
                super::people::hint(&a, q.target_customer, q.ids[0]).await;
            }
            ok(json!(p))
        }
        Ok(Outcome::Changed(p)) => api(
            StatusCode::CONFLICT,
            json!({"fehler": "Inzwischen hat sich etwas geändert. Bitte prüfen Sie die neue Vorschau.", "preview": p}),
        ),
        Ok(Outcome::Refused(text, p)) => api(
            StatusCode::UNPROCESSABLE_ENTITY,
            json!({"fehler": text, "preview": p}),
        ),
        Err(e) => store_fehler("Zuweisen", e),
    }
}
