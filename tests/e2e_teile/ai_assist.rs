//! AI help in the mail editor (card C9C4F5F2), against the running program and a faked Claude API: the key is
//! stored encrypted and never shown, every function (generate, rewrite, repair) answers with a proposal and changes
//! nothing, errors and the daily limit are explained, no recipient data leaves the program, and the assistant (MCP)
//! has the same functions.

use super::*;
use axum::extract::State;
use axum::http::HeaderMap;
use axum::response::IntoResponse;
use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

const KEY: &str = "sk-ant-test-0123456789abcdef";

/// What the faked API does with the next request.
enum Reply {
    /// A normal answer with this text.
    Text(String),
    /// An error status with a body like the real API sends.
    Status(u16),
    /// A normal answer after this many milliseconds.
    Slow(u64, String),
    /// The model declines.
    Refusal,
    /// The answer stops because it got too long.
    TooLong,
}

#[derive(Clone, Default)]
struct Fake {
    url: String,
    replies: Arc<Mutex<VecDeque<Reply>>>,
    /// Every request as (x-api-key, anthropic-version, body).
    seen: Arc<Mutex<Vec<(String, String, Value)>>>,
    /// The `anthropic-beta` header of every request.
    betas: Arc<Mutex<Vec<String>>>,
}

impl Fake {
    fn push(&self, r: Reply) {
        self.replies.lock().unwrap().push_back(r);
    }
    fn count(&self) -> usize {
        self.seen.lock().unwrap().len()
    }
    fn last_body(&self) -> Value {
        self.seen
            .lock()
            .unwrap()
            .last()
            .expect("a request")
            .2
            .clone()
    }
}

fn message(text: &str, stop: &str) -> Value {
    json!({
        "id": "msg_test", "type": "message", "role": "assistant", "model": "claude-sonnet-5-6",
        "content": [{"type": "text", "text": text}],
        "stop_reason": stop, "stop_details": null,
        "usage": {"input_tokens": 10, "output_tokens": 10}
    })
}

async fn messages(
    State(f): State<Fake>,
    h: HeaderMap,
    axum::Json(body): axum::Json<Value>,
) -> axum::response::Response {
    let header = |n: &str| {
        h.get(n)
            .and_then(|v| v.to_str().ok())
            .unwrap_or_default()
            .to_string()
    };
    f.seen
        .lock()
        .unwrap()
        .push((header("x-api-key"), header("anthropic-version"), body));
    f.betas.lock().unwrap().push(header("anthropic-beta"));
    let reply = f.replies.lock().unwrap().pop_front();
    match reply {
        None => (axum::http::StatusCode::INTERNAL_SERVER_ERROR, "no reply scripted").into_response(),
        Some(Reply::Text(t)) => axum::Json(message(&t, "end_turn")).into_response(),
        Some(Reply::Slow(ms, t)) => {
            tokio::time::sleep(Duration::from_millis(ms)).await;
            axum::Json(message(&t, "end_turn")).into_response()
        }
        Some(Reply::Refusal) => {
            let mut m = message("", "refusal");
            m["content"] = json!([]);
            m["stop_details"] = json!({"type": "refusal", "category": "general_harms", "explanation": "x"});
            axum::Json(m).into_response()
        }
        Some(Reply::TooLong) => axum::Json(message("<result>[", "max_tokens")).into_response(),
        Some(Reply::Status(s)) => (
            axum::http::StatusCode::from_u16(s).unwrap(),
            axum::Json(json!({"type": "error", "error": {"type": "api_error", "message": "upstream said no"}})),
        )
            .into_response(),
    }
}

async fn fake_claude() -> (String, Fake) {
    let mut f = Fake::default();
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    f.url = format!("http://{}", l.local_addr().unwrap());
    let app = axum::Router::new()
        .route("/v1/messages", axum::routing::post(messages))
        .with_state(f.clone());
    tokio::spawn(async move { axum::serve(l, app).await.unwrap() });
    (f.url.clone(), f)
}

/// The program wired to the faked API (the test hooks exist in the end-to-end build only).
async fn start_ai() -> (App, Fake) {
    let (url, fake) = fake_claude().await;
    let app = start_with(
        None,
        None,
        &[
            ("NEWSLETTER_CLAUDE_API_URL", &url),
            ("NEWSLETTER_CLAUDE_TIMEOUT_MS", "1500"),
        ],
    )
    .await;
    (app, fake)
}

async fn set_key(app: &App, w: &Verwalter) {
    let (s, v) = app
        .v_post(w, "installation", json!({"claude_key": KEY}))
        .await;
    assert_eq!(s, 200, "{v}");
}

fn blocks_reply() -> String {
    r#"Here you go.
<result>[{"type":"heading","text":"Neues aus der Praxis"},{"type":"text","text":"Liebe Leserinnen und Leser,\n**neu** ab Januar."},{"type":"button","label":"Termin buchen","url":"https://example.test/buchen"}]</result>"#
        .to_string()
}

async fn suggest(app: &App, w: &Verwalter, body: Value) -> (u16, Value) {
    app.v_post(w, "ai-assist", body).await
}

fn generate(text: &str) -> Value {
    json!({"action": "generate", "instruction": text})
}

#[tokio::test]
async fn without_a_key_the_help_is_locked_and_nothing_is_sent() {
    let (app, fake) = start_ai().await;
    let w = app.verwalter(&["Verwaltung"]).await;
    let (s, v) = app.v_get(&w, "ai-assist/status").await;
    assert_eq!(s, 200, "{v}");
    assert_eq!(v["available"], false, "{v}");
    assert_eq!(
        v["can_configure"], true,
        "first person is the operator: {v}"
    );
    assert_eq!(v["model"], "claude-sonnet-5-6", "{v}");

    let (s, v) = suggest(&app, &w, generate("Ein Brief")).await;
    assert_eq!(s, 409, "{v}");
    assert_eq!(v["fehler"], "not_configured", "{v}");
    assert!(
        v["text"]
            .as_str()
            .unwrap()
            .contains("In den Einstellungen einrichten"),
        "{v}"
    );
    assert_eq!(fake.count(), 0, "no request without a key");
}

#[tokio::test]
async fn the_key_is_stored_encrypted_by_the_operator_only_and_never_shown() {
    let (app, _fake) = start_ai().await;
    let operator = app.verwalter(&["Verwaltung"]).await;
    let other = app.verwalter(&["Verwaltung"]).await;

    // Only the operator may set it.
    let (s, _) = app
        .v_post(&other, "installation", json!({"claude_key": KEY}))
        .await;
    assert_eq!(s, 403);
    set_key(&app, &operator).await;

    // Stored encrypted (not the plain key anywhere in the database), shown only as "set".
    let stored: String =
        sqlx::query_scalar("SELECT wert FROM einstellungen WHERE name = 'claude_api_key'")
            .fetch_one(app.store.pool())
            .await
            .unwrap();
    assert!(
        stored.starts_with("v1:") && !stored.contains(KEY),
        "{stored}"
    );
    let (s, v) = app.v_get(&operator, "installation").await;
    assert_eq!(s, 200, "{v}");
    assert!(!v.to_string().contains(KEY), "{v}");
    assert_eq!(v["claude"]["key_set"], true, "{v}");
    assert_eq!(v["claude"]["model"], "claude-sonnet-5-6", "{v}");
    assert_eq!(
        v["claude"]["models"],
        json!(["claude-sonnet-5-6", "claude-opus-5-6", "claude-haiku-5-5"]),
        "{v}"
    );
    assert!(v["claude"]["daily_limit"].as_u64().unwrap() >= 1, "{v}");

    // The log says that the key changed, never what it is.
    let rows: Vec<String> = sqlx::query_scalar(
        "SELECT CONCAT(action, ' ', COALESCE(details, '')) FROM audit_log WHERE action = 'installation.einstellungen'",
    )
    .fetch_all(app.store.pool())
    .await
    .unwrap();
    assert!(
        rows.iter().any(|r| r.contains("Claude-Schlüssel")),
        "{rows:?}"
    );
    assert!(rows.iter().all(|r| !r.contains(KEY)), "{rows:?}");

    // A regular editor sees "available" but cannot configure.
    let (s, v) = app.v_get(&other, "ai-assist/status").await;
    assert_eq!(s, 200, "{v}");
    assert_eq!(v["available"], true, "{v}");
    assert_eq!(v["can_configure"], false, "{v}");

    // Removing the key locks the help again.
    let (s, v) = app
        .v_post(
            &operator,
            "installation",
            json!({"claude_key_remove": true}),
        )
        .await;
    assert_eq!(s, 200, "{v}");
    assert_eq!(v["claude"]["key_set"], false, "{v}");
}

#[tokio::test]
async fn generate_gives_a_proposal_and_changes_nothing_by_itself() {
    let (app, fake) = start_ai().await;
    let w = app.verwalter(&["Verwaltung"]).await;
    set_key(&app, &w).await;
    // A recipient and a draft exist; neither the recipient's address nor name may reach the API.
    let reader = unique("secretreader");
    app.kontakt(&reader, "subscribed").await;
    let draft = app
        .ok_post(
            &w,
            "campaigns",
            json!({"betreff": "Alt", "text": "Alter Text"}),
        )
        .await["id"]
        .as_u64()
        .unwrap();
    let before = draft_json(&app, &w, draft).await;

    fake.push(Reply::Text(blocks_reply()));
    let (s, v) = suggest(&app, &w, generate("Ein Brief über neue Termine im Januar")).await;
    assert_eq!(s, 200, "{v}");
    assert_eq!(v["kind"], "blocks", "{v}");
    assert_eq!(v["blocks"][0]["type"], "heading", "{v}");
    assert_eq!(v["blocks"][2]["url"], "https://example.test/buchen", "{v}");
    assert_eq!(v["model"], "claude-sonnet-5-6", "{v}");
    assert_eq!(v["used"], 1, "{v}");

    // What went to the API: our key, the chosen model, the description, no recipient data.
    let (key, version, body) = fake.seen.lock().unwrap()[0].clone();
    assert_eq!(key, KEY);
    assert!(!version.is_empty());
    assert_eq!(body["model"], "claude-sonnet-5-6", "{body}");
    let sent = body.to_string();
    assert!(
        sent.contains("Ein Brief über neue Termine im Januar"),
        "{sent}"
    );
    assert!(
        !sent.contains(&reader) && !sent.contains("secretreader"),
        "{sent}"
    );
    assert!(!sent.contains("Leitung"), "no user name: {sent}");

    // The draft is exactly as before: a proposal is never applied by the program.
    assert_eq!(draft_json(&app, &w, draft).await, before);
}

async fn draft_json(app: &App, w: &Verwalter, id: u64) -> Value {
    let (s, v) = app.v_get(w, &format!("campaigns/{id}")).await;
    assert_eq!(s, 200, "{v}");
    v["versand"].clone()
}

#[tokio::test]
async fn rewrite_and_repair_give_proposals_in_the_same_format() {
    let (app, fake) = start_ai().await;
    let w = app.verwalter(&["Verwaltung"]).await;
    set_key(&app, &w).await;

    fake.push(Reply::Text(
        "<result>Kurz: **neu** ab Januar.</result>".into(),
    ));
    let (s, v) = suggest(
        &app,
        &w,
        json!({"action": "rewrite", "style": "shorten", "input": "Wir freuen uns sehr, Ihnen mitteilen zu dürfen, dass ab Januar neue Termine da sind.", "format": "text"}),
    )
    .await;
    assert_eq!(s, 200, "{v}");
    assert_eq!(
        (v["kind"].as_str(), v["text"].as_str()),
        (Some("text"), Some("Kurz: **neu** ab Januar.")),
        "{v}"
    );
    assert!(
        fake.last_body()
            .to_string()
            .to_lowercase()
            .contains("shorter"),
        "the style is told to the model"
    );

    fake.push(Reply::Text(
        "<result><p style=\"margin:0\">Besser</p></result>".into(),
    ));
    let (s, v) = suggest(
        &app,
        &w,
        json!({"action": "rewrite", "style": "improve", "instruction": "freundlicher", "input": "<p>Hallo</p>", "format": "html"}),
    )
    .await;
    assert_eq!(s, 200, "{v}");
    assert_eq!(
        (v["kind"].as_str(), v["html"].as_str()),
        (Some("html"), Some("<p style=\"margin:0\">Besser</p>")),
        "{v}"
    );
    assert!(fake.last_body().to_string().contains("freundlicher"));

    fake.push(Reply::Text(
        "```html\n<result><table role=\"presentation\"><tr><td style=\"padding:8px\">Heil</td></tr></table></result>\n```".into(),
    ));
    let (s, v) = suggest(
        &app,
        &w,
        json!({"action": "repair", "html": "<div><b>kaputt</div>"}),
    )
    .await;
    assert_eq!(s, 200, "{v}");
    assert_eq!(v["kind"], "html", "{v}");
    assert!(v["html"].as_str().unwrap().starts_with("<table"), "{v}");
    assert!(
        fake.last_body()
            .to_string()
            .contains("<div><b>kaputt</div>")
    );
}

#[tokio::test]
async fn bad_input_and_unusable_answers_are_explained() {
    let (app, fake) = start_ai().await;
    let w = app.verwalter(&["Verwaltung"]).await;
    set_key(&app, &w).await;

    // Missing description / text: asked back, nothing sent, no use counted.
    for body in [
        json!({"action": "generate", "instruction": "  "}),
        json!({"action": "rewrite", "style": "improve", "input": " ", "format": "text"}),
        json!({"action": "repair", "html": ""}),
        json!({"action": "dance"}),
        json!({"action": "rewrite", "style": "yell", "input": "x", "format": "text"}),
    ] {
        let (s, v) = suggest(&app, &w, body.clone()).await;
        assert_eq!(s, 400, "{body}: {v}");
        assert!(v["text"].as_str().is_some_and(|t| !t.is_empty()), "{v}");
    }
    assert_eq!(fake.count(), 0);

    // Not a usable mail: broken blocks, unsafe HTML, an image block, empty answer.
    let unusable = [
        "<result>not json at all</result>",
        r#"<result>[{"type":"button","label":"Los","url":"javascript:alert(1)"}]</result>"#,
        r#"<result>[{"type":"image","media":1}]</result>"#,
        "<result>[]</result>",
    ];
    for t in unusable {
        fake.push(Reply::Text(t.into()));
        let (s, v) = suggest(&app, &w, generate("Brief")).await;
        assert_eq!(s, 422, "{t}: {v}");
        assert_eq!(v["fehler"], "unusable", "{v}");
    }
    for t in [
        "<result><script>alert(1)</script><p>x</p></result>",
        "<result><a href=\"javascript:alert(1)\">x</a></result>",
        "<result><img src=x onerror=alert(1)></result>",
    ] {
        fake.push(Reply::Text(t.into()));
        let (s, v) = suggest(&app, &w, json!({"action": "repair", "html": "<p>x</p>"})).await;
        assert_eq!(s, 422, "{t}: {v}");
    }
    // None of those used up the daily limit.
    let (_, v) = app.v_get(&w, "ai-assist/status").await;
    assert_eq!(v["used_today"], 0, "{v}");
}

#[tokio::test]
async fn api_errors_timeouts_and_refusals_are_shown_in_plain_words() {
    let (app, fake) = start_ai().await;
    let w = app.verwalter(&["Verwaltung"]).await;
    set_key(&app, &w).await;

    let cases: Vec<(Reply, u16, &str, &str)> = vec![
        (Reply::Status(401), 502, "key_rejected", "Schlüssel"),
        (Reply::Status(429), 503, "busy", "später"),
        (Reply::Status(529), 503, "busy", "später"),
        (Reply::Status(500), 502, "api_error", "nicht erreichbar"),
        (
            Reply::Slow(5000, blocks_reply()),
            504,
            "timeout",
            "nicht rechtzeitig",
        ),
        (Reply::Refusal, 422, "refused", "abgelehnt"),
        (Reply::TooLong, 422, "too_long", "zu lang"),
    ];
    for (reply, status, code, word) in cases {
        fake.push(reply);
        let (s, v) = suggest(&app, &w, generate("Brief")).await;
        assert_eq!((s, v["fehler"].as_str()), (status, Some(code)), "{v}");
        let text = v["text"].as_str().unwrap_or_default();
        assert!(text.contains(word), "{code}: {text}");
        assert!(
            !text.contains(KEY) && !text.contains("upstream said no"),
            "no raw API text: {text}"
        );
    }
    // Failed calls did not use up the limit.
    let (_, v) = app.v_get(&w, "ai-assist/status").await;
    assert_eq!(v["used_today"], 0, "{v}");
}

#[tokio::test]
async fn the_daily_limit_holds_per_person_and_the_model_is_a_setting() {
    let (app, fake) = start_ai().await;
    let w = app.verwalter(&["Verwaltung"]).await;
    let other = app.verwalter(&["Verwaltung"]).await;
    set_key(&app, &w).await;

    let (s, v) = app
        .v_post(
            &w,
            "installation",
            json!({"claude_daily_limit": 2, "claude_model": "claude-opus-5-6"}),
        )
        .await;
    assert_eq!(s, 200, "{v}");
    assert_eq!(
        (
            v["claude"]["daily_limit"].as_u64(),
            v["claude"]["model"].as_str()
        ),
        (Some(2), Some("claude-opus-5-6")),
        "{v}"
    );

    for i in 1..=2 {
        fake.push(Reply::Text(blocks_reply()));
        let (s, v) = suggest(&app, &w, generate("Brief")).await;
        assert_eq!(s, 200, "{v}");
        assert_eq!(v["used"], i, "{v}");
        assert_eq!(v["limit"], 2, "{v}");
    }
    assert_eq!(fake.last_body()["model"], "claude-opus-5-6");
    let (s, v) = suggest(&app, &w, generate("Brief")).await;
    assert_eq!((s, v["fehler"].as_str()), (429, Some("daily_limit")), "{v}");
    assert!(v["text"].as_str().unwrap().contains("Tageslimit"), "{v}");
    assert_eq!(fake.count(), 2, "the third request never left");
    let (_, v) = app.v_get(&w, "ai-assist/status").await;
    assert_eq!(
        (v["used_today"].as_u64(), v["daily_limit"].as_u64()),
        (Some(2), Some(2)),
        "{v}"
    );

    // The limit is per person.
    fake.push(Reply::Text(blocks_reply()));
    let (s, v) = suggest(&app, &other, generate("Brief")).await;
    assert_eq!(s, 200, "{v}");

    // Invalid settings are refused.
    for bad in [
        json!({"claude_model": "gpt-9"}),
        json!({"claude_daily_limit": 0}),
        json!({"claude_daily_limit": 100000}),
        json!({"claude_key": "  "}),
    ] {
        let (s, v) = app.v_post(&w, "installation", bad.clone()).await;
        assert_eq!(s, 400, "{bad}: {v}");
    }
}

#[tokio::test]
async fn without_the_right_to_edit_drafts_there_is_no_help() {
    let (app, fake) = start_ai().await;
    let w = app.verwalter(&["Verwaltung"]).await;
    set_key(&app, &w).await;
    newsletter::benutzer::create_role(
        &app.store,
        "Nur lesen",
        "",
        &["versand.lesen"],
        "web",
        None,
        chrono::Utc::now(),
    )
    .await
    .unwrap();
    let reader = app.verwalter(&["Nur lesen"]).await;
    fake.push(Reply::Text(blocks_reply()));
    let (s, _) = suggest(&app, &reader, generate("Brief")).await;
    assert!(s == 403 || s == 404, "{s}");
    let (s, _) = app.v_get(&reader, "ai-assist/status").await;
    assert!(s == 403 || s == 404, "{s}");
    assert_eq!(fake.count(), 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_assistant_has_the_same_functions_and_keeps_the_same_rules() {
    let (app, fake) = start_ai().await;
    let w = app.verwalter(&["Verwaltung"]).await;
    let mut mcp = app.mcp(&[
        ("NEWSLETTER_CLAUDE_API_URL", &fake.url),
        ("NEWSLETTER_CLAUDE_TIMEOUT_MS", "1500"),
    ]);

    // Without a key: a clear error that names the settings page.
    let (err, text, _) = mcp.werkzeug("ai_assist", generate_args("Brief"));
    assert!(
        err && text.contains("In den Einstellungen einrichten"),
        "{text}"
    );
    assert_eq!(fake.count(), 0);

    set_key(&app, &w).await;
    fake.push(Reply::Text(blocks_reply()));
    let (err, text, data) = mcp.werkzeug("ai_assist", generate_args("Ein Brief über Januar"));
    assert!(!err, "{text}");
    assert_eq!(data["kind"], "blocks", "{data}");
    assert_eq!(data["blocks"][1]["type"], "text", "{data}");
    assert!(
        text.contains("Vorschlag") && text.contains("entwurf_speichern"),
        "{text}"
    );

    fake.push(Reply::Text("<result>Kürzer.</result>".into()));
    let (err, text, data) = mcp.werkzeug(
        "ai_assist",
        json!({"action": "rewrite", "style": "shorten", "input": "Ein langer Satz.", "format": "text"}),
    );
    assert!(!err, "{text}");
    assert_eq!(data["text"], "Kürzer.", "{data}");

    fake.push(Reply::Text("<result><p>ok</p></result>".into()));
    let (err, text, data) = mcp.werkzeug("ai_assist", json!({"action": "repair", "html": "<p>ok"}));
    assert!(!err, "{text}");
    assert_eq!(data["html"], "<p>ok</p>", "{data}");

    fake.push(answer(&[HEAD, LINE, KEEP]));
    let (err, text, data) = mcp.werkzeug("ai_assist", convert_mail());
    assert!(!err, "{text}");
    assert_eq!(data["blocks"][3]["type"], "html", "{data}");

    // Same errors as in the editor, and nothing sent for bad input.
    let before = fake.count();
    let (err, text, _) = mcp.werkzeug("ai_assist", json!({"action": "repair", "html": ""}));
    assert!(err && !text.is_empty(), "{text}");
    assert_eq!(fake.count(), before);
    fake.push(Reply::Status(500));
    let (err, text, _) = mcp.werkzeug("ai_assist", generate_args("Brief"));
    assert!(err && text.contains("nicht erreichbar"), "{text}");

    // The request carries content only: no contact, no draft number, no customer data.
    let body = fake.last_body().to_string();
    assert!(!body.contains("@example.test"), "{body}");

    // The tool is listed once, with its three actions named.
    let list = mcp.anfrage("tools/list", json!({}));
    let tools = list["result"]["tools"].as_array().unwrap();
    let ai: Vec<&Value> = tools.iter().filter(|t| t["name"] == "ai_assist").collect();
    assert_eq!(ai.len(), 1);
    let d = ai[0]["description"].as_str().unwrap();
    assert!(
        d.contains("generate") && d.contains("rewrite") && d.contains("repair"),
        "{d}"
    );
}

fn generate_args(text: &str) -> Value {
    json!({"action": "generate", "instruction": text})
}

#[tokio::test]
async fn every_offered_model_answers_with_the_parameters_it_accepts() {
    let (app, fake) = start_ai().await;
    let w = app.verwalter(&["Verwaltung"]).await;
    set_key(&app, &w).await;
    // Haiku has no server-side fallback: `fallbacks` and its beta header must not be sent there.
    for (model, fallback) in [
        ("claude-sonnet-5-6", true),
        ("claude-opus-5-6", true),
        ("claude-haiku-5-5", false),
    ] {
        let (s, v) = app
            .v_post(&w, "installation", json!({"claude_model": model}))
            .await;
        assert_eq!(s, 200, "{v}");
        fake.push(Reply::Text(blocks_reply()));
        let (s, v) = suggest(&app, &w, generate("Brief")).await;
        assert_eq!(s, 200, "{v}");
        assert_eq!(v["model"], model, "{v}");
        let body = fake.last_body();
        assert_eq!(body["model"], model, "{body}");
        assert_eq!(body["output_config"]["effort"], "medium", "{body}");
        for absent in ["thinking", "temperature", "top_p", "top_k"] {
            assert!(body.get(absent).is_none(), "{model} {absent}: {body}");
        }
        assert_eq!(body.get("fallbacks").is_some(), fallback, "{model}: {body}");
        let beta = fake.betas.lock().unwrap().last().unwrap().clone();
        assert_eq!(!beta.is_empty(), fallback, "{model}: {beta}");
    }
}

#[tokio::test]
async fn a_stored_predecessor_model_moves_on_to_its_successor() {
    let (app, fake) = start_ai().await;
    let w = app.verwalter(&["Verwaltung"]).await;
    set_key(&app, &w).await;
    for (old, new) in [
        ("claude-sonnet-5-5", "claude-sonnet-5-6"),
        ("claude-opus-5-5", "claude-opus-5-6"),
    ] {
        sqlx::query(
            "REPLACE INTO einstellungen (name, wert, geaendert_am) VALUES ('claude_model', ?, NOW())",
        )
        .bind(old)
        .execute(app.store.pool())
        .await
        .unwrap();
        let (_, v) = app.v_get(&w, "installation").await;
        assert_eq!(v["claude"]["model"], new, "{v}");
        fake.push(Reply::Text(blocks_reply()));
        let (s, v) = suggest(&app, &w, generate("Brief")).await;
        assert_eq!(s, 200, "{v}");
        assert_eq!(fake.last_body()["model"], new);
    }
}

// --- converting a pasted mail with Claude (card 1D3EA1A9)

const PASTED: &str = "<body style=\"background-color:#eef2ff\"><h1 style=\"color:#1e3a8a\">Tag der offenen Tür</h1>\
<p>Kommen Sie <a href=\"https://beispielpraxis.example.test/tag\">gern vorbei</a>.</p>\
<img src=\"https://bilder.example.test/team.png\" alt=\"Team\"></body>";

const HEAD: &str = r##"{"type":"page","background":"#eef2ff"},{"type":"heading","text":"Tag der offenen Tür","look":{"color":"#1e3a8a"}}"##;
const LINE: &str = r#"{"type":"text","text":"Kommen Sie [gern vorbei](https://beispielpraxis.example.test/tag)."}"#;
const KEEP: &str = r#"{"type":"keep","id":1}"#;

fn answer(items: &[&str]) -> Reply {
    Reply::Text(format!("<result>[{}]</result>", items.join(",")))
}

fn convert_mail() -> Value {
    json!({"action": "convert", "html": PASTED})
}

#[tokio::test]
async fn claude_converts_a_mail_only_when_asked_and_only_into_blocks() {
    let (app, fake) = start_ai().await;
    let w = app.verwalter(&["Verwaltung"]).await;
    set_key(&app, &w).await;

    // The conversion by fixed rules never talks to Claude.
    let (s, v) = app
        .v_post(&w, "mail-blocks/convert", json!({"html": PASTED}))
        .await;
    assert_eq!(s, 200, "{v}");
    assert_eq!(fake.count(), 0);

    fake.push(answer(&[HEAD, LINE, KEEP]));
    let (s, v) = suggest(&app, &w, convert_mail()).await;
    assert_eq!(s, 200, "{v}");
    assert_eq!(fake.count(), 1);
    assert_eq!(v["kind"], "blocks", "{v}");
    let kept = &v["blocks"][3];
    assert_eq!(kept["type"], "html", "{v}");
    assert!(
        kept["html"]
            .as_str()
            .unwrap()
            .contains("bilder.example.test/team.png"),
        "{v}"
    );
    let html = v["html"].as_str().unwrap();
    assert!(
        html.contains("#1e3a8a") && html.contains("gern vorbei"),
        "{v}"
    );
    assert!(v["text"].as_str().unwrap().starts_with("Erkannt:"), "{v}");
    let prompt = fake.last_body()["messages"][0]["content"].to_string();
    assert!(
        prompt.contains("Tag der offenen") && prompt.contains("keep"),
        "{prompt}"
    );
}

#[tokio::test]
async fn an_answer_that_loses_words_or_links_or_brings_html_is_refused() {
    let (app, fake) = start_ai().await;
    let w = app.verwalter(&["Verwaltung"]).await;
    set_key(&app, &w).await;

    let no_link = r#"{"type":"text","text":"Kommen Sie gern vorbei."}"#;
    let other_link =
        r#"{"type":"text","text":"Kommen Sie [gern vorbei](https://boese.example.test/x)."}"#;
    let added = r#"{"type":"text","text":"Jetzt neu!"}"#;
    let foreign = r#"{"type":"html","html":"<p>Kommen Sie <a href=\"https://beispielpraxis.example.test/tag\">gern vorbei</a>.</p>"}"#;
    let cases: [&[&str]; 6] = [
        &[HEAD, no_link, KEEP],
        &[HEAD, other_link, KEEP],
        &[HEAD, LINE, added, KEEP],
        &[HEAD, foreign, KEEP],
        &[HEAD, LINE],
        &[HEAD, LINE, KEEP, KEEP],
    ];
    for items in cases {
        fake.push(answer(items));
        let (s, v) = suggest(&app, &w, convert_mail()).await;
        assert_eq!(s, 422, "{items:?}: {v}");
        assert!(v.get("blocks").is_none(), "{v}");
    }
    // A refused answer does not count against the daily limit.
    let (_, v) = app.v_get(&w, "ai-assist/status").await;
    assert_eq!(v["used_today"], 0, "{v}");
}
