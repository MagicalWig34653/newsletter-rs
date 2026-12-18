//! Nachgebildeter Turnstile-Dienst (HTTP-Tests und E2E).

use axum::extract::Form;
use axum::http::StatusCode;
use axum::response::IntoResponse;
use serde_json::json;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

/// Antwort `gut` gilt (mit dem Geheimnis `turnstile-geheim`), `kaputt` ergibt 500. Merkt sich `remoteip`.
pub async fn turnstile_attrappe() -> (String, Arc<Mutex<Vec<String>>>) {
    let gesehen = Arc::new(Mutex::new(Vec::<String>::new()));
    let g = gesehen.clone();
    let app = axum::Router::new().route(
        "/siteverify",
        axum::routing::post(move |Form(f): Form<HashMap<String, String>>| {
            let g = g.clone();
            async move {
                g.lock()
                    .unwrap()
                    .push(f.get("remoteip").cloned().unwrap_or_default());
                let antwort = f.get("response").map(String::as_str).unwrap_or("");
                if antwort == "kaputt" {
                    return (StatusCode::INTERNAL_SERVER_ERROR, "weg").into_response();
                }
                let ok = antwort == "gut"
                    && f.get("secret").map(String::as_str) == Some("turnstile-geheim");
                axum::Json(json!({"success": ok, "error-codes": if ok { json!([]) } else { json!(["invalid-input-response"]) }}))
                    .into_response()
            }
        }),
    );
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}/siteverify", l.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(l, app).await.unwrap() });
    (url, gesehen)
}
