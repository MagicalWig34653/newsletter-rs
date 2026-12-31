//! Each person arranges their own overview per newsletter, in the administration and through MCP (card 09E7441E).

use super::*;
use sha2::Digest;

const STANDARD: [(&str, &str); 9] = [
    ("started_draft", "l"),
    ("subscribed", "s"),
    ("pending", "s"),
    ("unsubscribed", "s"),
    ("undeliverable", "s"),
    ("subscribers_chart", "m"),
    ("changes_chart", "m"),
    ("last_send", "l"),
    ("sending_today", "l"),
];

fn tiles(list: &[(&str, &str)]) -> Value {
    Value::Array(
        list.iter()
            .map(|(id, size)| json!({"id": id, "size": size}))
            .collect(),
    )
}

/// An assistant connected over HTTP as the signed-in person `email`.
struct Assistant<'a> {
    app: &'a App,
    token: String,
}

impl<'a> Assistant<'a> {
    async fn connect(app: &'a App, email: &str) -> Assistant<'a> {
        let token = unique("token");
        let now = chrono::Utc::now().naive_utc();
        let pool = app.store.pool();
        sqlx::query("INSERT IGNORE INTO oauth_clients (id, name, redirect_uris, created_at) VALUES ('layout-test', 'Assistent', '[]', ?)")
            .bind(now)
            .execute(pool)
            .await
            .unwrap();
        let hash: String = sha2::Sha256::digest(token.as_bytes())
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        sqlx::query(
            "INSERT INTO oauth_tokens (token_hash, kind, family_id, client_id, user_id, resource, scope, created_at, \
             expires_at) SELECT ?, 'access', 'layout-test', 'layout-test', id, ?, 'assistent.lesen assistent.versenden', \
             ?, ? FROM users WHERE email = ?",
        )
        .bind(hash)
        .bind(format!("{}/mcp", app.base))
        .bind(now)
        .bind(now + chrono::Duration::hours(1))
        .bind(email)
        .execute(pool)
        .await
        .unwrap();
        Assistant { app, token }
    }

    async fn layout(&self, args: Value) -> Value {
        let r = self
            .app
            .http
            .post(format!("{}/mcp", self.app.base))
            .bearer_auth(&self.token)
            .header("accept", "application/json, text/event-stream")
            .json(&json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call",
                          "params": {"name": "overview_layout", "arguments": args}}))
            .send()
            .await
            .unwrap();
        assert_eq!(r.status(), 200);
        let v: Value = r.json().await.unwrap();
        v["result"].clone()
    }
}

async fn layout(app: &App, w: &Verwalter) -> Value {
    let (s, v) = app.v_get(w, "overview/layout").await;
    assert_eq!(s, 200, "{v}");
    v
}

#[tokio::test]
async fn overview_layout_belongs_to_one_person_and_newsletter() {
    let app = start_with(None, None, &[("NEWSLETTER_MCP_HTTP", "an")]).await;
    let anna = app.chef().await;
    let ben = app.verwalter(&["Verwaltung"]).await;

    let standard = layout(&app, &anna).await;
    assert_eq!(standard["tiles"], tiles(&STANDARD), "{standard}");
    assert_eq!(standard["customized"], false);

    // Moved (pending first), resized (last send M), removed (undeliverable), added (drafts).
    let mine = [
        ("pending", "s"),
        ("subscribed", "m"),
        ("unsubscribed", "s"),
        ("subscribers_chart", "m"),
        ("changes_chart", "l"),
        ("last_send", "m"),
        ("sending_today", "l"),
        ("drafts", "s"),
    ];
    let saved = app
        .ok_post(&anna, "overview/layout", json!({"tiles": tiles(&mine)}))
        .await;
    assert_eq!(saved["tiles"], tiles(&mine), "{saved}");
    let again = layout(&app, &anna).await;
    assert_eq!(again["tiles"], tiles(&mine), "{again}");
    assert_eq!(again["customized"], true);
    assert_eq!(layout(&app, &ben).await["tiles"], tiles(&STANDARD));

    // Warnings are no tile: they cannot be named, so they cannot be removed or moved.
    for bad in [
        json!([{"id": "warnings", "size": "l"}]),
        json!([{"id": "subscribed", "size": "xl"}]),
        json!([{"id": "subscribed", "size": "s"}, {"id": "subscribed", "size": "s"}]),
    ] {
        let (s, v) = app
            .v_post(&anna, "overview/layout", json!({"tiles": bad}))
            .await;
        assert_eq!(s, 400, "{v}");
    }
    assert_eq!(layout(&app, &anna).await["tiles"], tiles(&mine));

    // Another newsletter of the same person starts with the standard.
    let other =
        newsletter::customer::create(&app.store, "Beispielverein", None, chrono::Utc::now())
            .await
            .unwrap();
    let in_other: Value = app
        .http
        .get(format!("{}/admin/api/overview/layout", app.base))
        .header("cookie", format!("nl_verwaltung={}", anna.token))
        .header("x-mandant", other.to_string())
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(in_other["tiles"], tiles(&STANDARD), "{in_other}");

    // The started newsletter is a tile like every other one: removed and brought back.
    let removed = [("subscribed", "s")];
    app.ok_post(&anna, "overview/layout", json!({"tiles": tiles(&removed)}))
        .await;
    assert_eq!(layout(&app, &anna).await["tiles"], tiles(&removed));
    let back_again = [("subscribed", "s"), ("started_draft", "m")];
    app.ok_post(
        &anna,
        "overview/layout",
        json!({"tiles": tiles(&back_again)}),
    )
    .await;
    assert_eq!(layout(&app, &anna).await["tiles"], tiles(&back_again));
    app.ok_post(&anna, "overview/layout", json!({"tiles": tiles(&mine)}))
        .await;

    // The assistant reads and sets the own arrangement of the person it is connected as.
    let first = "Standard";
    let for_ben = Assistant::connect(&app, &ben.email).await;
    let read = for_ben.layout(json!({"newsletter": first})).await;
    assert_eq!(
        read["structuredContent"]["tiles"],
        tiles(&STANDARD),
        "{read}"
    );
    assert!(
        read["structuredContent"]["catalog"]
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e["id"] == "started_draft" && e["name"] == "Angefangen"),
        "{read}"
    );
    let bens = [
        ("last_send", "l"),
        ("started_draft", "l"),
        ("subscribed", "s"),
    ];
    let set = for_ben
        .layout(json!({"newsletter": first, "tiles": tiles(&bens)}))
        .await;
    assert_ne!(set["isError"], true, "{set}");
    assert_eq!(layout(&app, &ben).await["tiles"], tiles(&bens));
    assert_eq!(layout(&app, &anna).await["tiles"], tiles(&mine));
    let back = for_ben
        .layout(json!({"newsletter": first, "reset": true}))
        .await;
    assert_eq!(back["structuredContent"]["customized"], false, "{back}");
    assert_eq!(layout(&app, &ben).await["tiles"], tiles(&STANDARD));
    let refused = for_ben
        .layout(json!({"newsletter": first, "tiles": [{"id": "warnings", "size": "s"}]}))
        .await;
    assert_eq!(refused["isError"], true, "{refused}");

    // "Zurück zum Standard" in the administration.
    let reset = app.ok_post(&anna, "overview/layout/reset", json!({})).await;
    assert_eq!(reset["customized"], false);
    assert_eq!(reset["tiles"], tiles(&STANDARD));
}

#[tokio::test]
async fn overview_layout_shows_only_tiles_the_person_may_see_and_keeps_the_rest() {
    let app = start().await;
    let anna = app.chef().await;
    let mine = [("drafts", "s"), ("subscribed", "s"), ("last_send", "l")];
    app.ok_post(&anna, "overview/layout", json!({"tiles": tiles(&mine)}))
        .await;
    // Without the right to read sends the two send tiles are gone, without a gap.
    let role = app
        .ok_post(
            &anna,
            "roles",
            json!({"name": "Nur Adressen", "description": "Nur Empfänger ansehen"}),
        )
        .await["id"]
        .clone();
    app.ok_post(
        &anna,
        &format!("roles/{role}/rights"),
        json!({"rights": ["kontakte.lesen"]}),
    )
    .await;
    let without = app.verwalter(&["Nur Adressen"]).await;
    // She arranged this while she could still read sends.
    sqlx::query("UPDATE overview_layouts SET user_id = (SELECT id FROM users WHERE email = ?)")
        .bind(&without.email)
        .execute(app.store.pool())
        .await
        .unwrap();
    let seen = layout(&app, &without).await;
    assert_eq!(seen["tiles"], tiles(&[("subscribed", "s")]), "{seen}");
    // Saving what is visible keeps the hidden ones at their place.
    app.ok_post(
        &without,
        "overview/layout",
        json!({"tiles": tiles(&[("subscribed", "m")])}),
    )
    .await;
    let stored: String = sqlx::query_scalar("SELECT layout FROM overview_layouts")
        .fetch_one(app.store.pool())
        .await
        .unwrap();
    let stored: Value = serde_json::from_str(&stored).unwrap();
    assert_eq!(
        stored,
        tiles(&[("drafts", "s"), ("subscribed", "m"), ("last_send", "l")])
    );
}

/// Arrangements saved before the tile "Angefangen" existed get it once on top; nothing else changes.
#[tokio::test]
async fn overview_layout_gets_the_started_draft_tile_once_on_top() {
    let app = start().await;
    let anna = app.chef().await;
    let ben = app.verwalter(&["Verwaltung"]).await;
    let pool = app.store.pool();
    let annas = [("pending", "s"), ("last_send", "m")];
    for (who, stored) in [
        (&anna, tiles(&annas)),
        (&ben, tiles(&[("started_draft", "m"), ("subscribed", "s")])),
    ] {
        app.ok_post(who, "overview/layout", json!({"tiles": stored}))
            .await;
    }
    let migration = include_str!("../../migrations/0105_started_draft_tile.sql");
    for _ in 0..2 {
        sqlx::raw_sql(migration).execute(pool).await.unwrap();
    }
    let got = layout(&app, &anna).await;
    assert_eq!(
        got["tiles"],
        tiles(&[("started_draft", "l"), ("pending", "s"), ("last_send", "m")]),
        "{got}"
    );
    assert_eq!(got["customized"], true);
    assert_eq!(
        layout(&app, &ben).await["tiles"],
        tiles(&[("started_draft", "m"), ("subscribed", "s")]),
        "already arranged with the tile: stays where the person put it"
    );
    // Somebody who removed every tile gets it too, and it is no longer there once removed again.
    app.ok_post(&anna, "overview/layout", json!({"tiles": []}))
        .await;
    sqlx::raw_sql(migration).execute(pool).await.unwrap();
    assert_eq!(
        layout(&app, &anna).await["tiles"],
        tiles(&[("started_draft", "l")])
    );
}
