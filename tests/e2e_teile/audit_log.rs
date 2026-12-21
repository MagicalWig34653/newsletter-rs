//! Audit log (card D39D6B66), against the running program: an action shows up in the administration and for the
//! assistant in words, the filters narrow it down, another customer never sees it.

use super::*;

impl App {
    /// The audit log of customer `customer` as the page reads it.
    async fn audit_of(&self, w: &Verwalter, customer: u64, query: &str) -> (u16, Value) {
        let r = self
            .http
            .get(format!("{}/verwaltung/api/audit-log?{query}", self.base))
            .header("cookie", format!("nl_verwaltung={}", w.token))
            .header("x-mandant", customer.to_string())
            .send()
            .await
            .unwrap();
        let s = r.status().as_u16();
        (s, r.json().await.unwrap_or(Value::Null))
    }

    /// A connected assistant of the person (the OAuth flow itself has its own test).
    async fn assistant_token(&self, email: &str) -> String {
        let token = newsletter::links::new_token();
        sqlx::query(
            "INSERT IGNORE INTO oauth_clients (id, name, redirect_uris, created_at) \
             VALUES ('audit-test', 'Beispiel-Assistent', '[]', NOW(3))",
        )
        .execute(self.store.pool())
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO oauth_tokens (token_hash, kind, family_id, client_id, user_id, resource, scope, created_at, \
             expires_at) SELECT SHA2(?, 256), 'access', UUID(), 'audit-test', id, ?, \
             'assistent.lesen assistent.versenden', NOW(3), NOW(3) + INTERVAL 1 DAY FROM users WHERE email = ?",
        )
        .bind(&token)
        .bind(format!("{}/mcp", self.base))
        .bind(email)
        .execute(self.store.pool())
        .await
        .unwrap();
        token
    }

    /// Tool call over HTTP: (is error, text, structured data).
    async fn tool(&self, token: &str, name: &str, args: Value) -> (bool, String, Value) {
        let r = self
            .http
            .post(format!("{}/mcp", self.base))
            .bearer_auth(token)
            .json(&json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call",
                          "params": {"name": name, "arguments": args}}))
            .send()
            .await
            .unwrap();
        assert_eq!(r.status(), 200, "{name}");
        let v: Value = r.json().await.unwrap();
        let result = &v["result"];
        (
            result["isError"] == true,
            result["content"][0]["text"]
                .as_str()
                .unwrap_or_default()
                .to_string(),
            result["structuredContent"].clone(),
        )
    }
}

fn entries(v: &Value) -> Vec<Value> {
    v["entries"].as_array().cloned().unwrap_or_default()
}

fn texts(v: &Value) -> Vec<String> {
    entries(v)
        .iter()
        .map(|e| e["text"].as_str().unwrap_or_default().to_string())
        .collect()
}

#[tokio::test]
async fn audit_log_shows_actions_in_words_filters_and_separates_customers() {
    let app = start_with(None, None, &[("NEWSLETTER_MCP_HTTP", "an")]).await;
    let w = app.verwalter(&["Verwaltung"]).await;
    let (s, d) = app.v_get(&w, "audit-log").await;
    assert_eq!(s, 200, "{d}");
    // The first person was created on the server itself.
    assert_eq!(texts(&d), ["Person angelegt"], "{d}");
    assert_eq!(entries(&d)[0]["who"], "Server (Befehlszeile)", "{d}");
    assert_eq!(d["more"], false);

    // Trigger actions in the administration.
    let (s, campaign) = app
        .v_post(
            &w,
            "versaende",
            json!({"betreff": "Herbstfest", "text": "Hallo"}),
        )
        .await;
    assert_eq!(s, 200, "{campaign}");
    let campaign = campaign["id"].as_u64().unwrap();
    let (s, t) = app
        .v_post(&w, "tags", json!({"name": "Kurs", "kennung": "kurs"}))
        .await;
    assert_eq!(s, 200, "{t}");
    let tag = t["id"].as_u64().unwrap();

    let (s, d) = app.v_get(&w, "audit-log").await;
    assert_eq!(s, 200, "{d}");
    assert_eq!(
        texts(&d),
        ["Tag angelegt", "Entwurf angelegt", "Person angelegt"],
        "{d}"
    );
    let draft = &entries(&d)[1];
    assert_eq!(draft["who"], "Leitung");
    assert_eq!(draft["area"], "Entwürfe und Versände");
    assert_eq!(draft["object"]["label"], "Herbstfest", "{draft}");
    assert_eq!(draft["object"]["type"], "campaign");
    assert_eq!(draft["object"]["id"], campaign);
    assert_eq!(draft["object"]["link"], format!("/drafts/{campaign}"));
    assert!(draft["at"].is_string());
    let filters = &d["filters"];
    assert_eq!(filters["people"][0]["name"], "Leitung", "{filters}");
    let person = filters["people"][0]["id"].as_u64().unwrap();
    assert!(
        filters["areas"]
            .as_array()
            .unwrap()
            .iter()
            .any(|a| a["key"] == "drafts" && a["label"] == "Entwürfe und Versände"),
        "{filters}"
    );

    // Every filter narrows the list.
    for (query, expected) in [
        (format!("person={person}"), 2),
        ("person=999999".into(), 0),
        ("area=drafts".into(), 1),
        ("action=tag.anlegen".into(), 1),
        (format!("object_type=campaign&object_id={campaign}"), 1),
        (format!("object_type=tag&object_id={tag}"), 1),
        ("from=2000-01-01&to=2000-01-31".into(), 0),
        ("from=2000-01-01".into(), 3),
        ("person=0".into(), 1),
        ("to=2000-01-01".into(), 0),
    ] {
        let (s, d) = app.v_get(&w, &format!("audit-log?{query}")).await;
        assert_eq!(s, 200, "{query}: {d}");
        assert_eq!(entries(&d).len(), expected, "{query}: {d}");
        assert_eq!(d["total"], expected, "{query}: {d}");
    }
    let (s, d) = app.v_get(&w, "audit-log?from=gestern").await;
    assert_eq!(s, 400, "{d}");

    // "Load more": keyset paging, no entry twice.
    let (_, first) = app.v_get(&w, "audit-log?limit=1").await;
    assert_eq!(first["more"], true);
    let before = entries(&first)[0]["id"].as_u64().unwrap();
    let (_, second) = app
        .v_get(&w, &format!("audit-log?limit=2&before={before}"))
        .await;
    assert_eq!(second["more"], false);
    assert_eq!(texts(&second), ["Entwurf angelegt", "Person angelegt"]);

    // Deleted objects stay readable, without a dead link.
    let (s, d) = app
        .v_post(&w, &format!("tags/{tag}/loeschen"), json!({}))
        .await;
    assert_eq!(s, 200, "{d}");
    let (_, d) = app.v_get(&w, "audit-log?action=tag.anlegen").await;
    assert_eq!(entries(&d)[0]["object"]["deleted"], true, "{d}");
    assert!(entries(&d)[0]["object"]["link"].is_null(), "{d}");

    // The assistant: same entries, same filters, "über den Assistenten".
    let token = app.assistant_token(&w.email).await;
    let (failed, t, _) = app
        .tool(&token, "tag_speichern", json!({"name": "Chor"}))
        .await;
    assert!(!failed, "{t}");
    let (failed, t, d) = app.tool(&token, "audit_log", json!({"area": "tags"})).await;
    assert!(!failed, "{t}");
    let by_assistant = &entries(&d)[0];
    assert_eq!(by_assistant["who"], "Leitung über den Assistenten", "{d}");
    assert_eq!(by_assistant["object"]["label"], "Chor", "{d}");
    assert!(
        t.contains("Leitung über den Assistenten: Tag angelegt"),
        "{t}"
    );
    let (failed, t, d) = app
        .tool(
            &token,
            "audit_log",
            json!({"person": "leitung", "action": "versand.anlegen", "from": "2000-01-01", "limit": 1}),
        )
        .await;
    assert!(!failed, "{t}");
    assert_eq!(texts(&d), ["Entwurf angelegt"], "{d}");
    let (failed, t, _) = app
        .tool(&token, "audit_log", json!({"person": "Niemand"}))
        .await;
    assert!(failed, "unknown person: {t}");

    // Another customer sees none of it.
    let other =
        newsletter::mandanten::anlegen(&app.store, "Beispielverein", None, chrono::Utc::now())
            .await
            .unwrap();
    let admin = app.verwalter(&["Verwaltung"]).await;
    sqlx::query("UPDATE users SET superadmin = 1 WHERE email = ?")
        .bind(&admin.email)
        .execute(app.store.pool())
        .await
        .unwrap();
    let (s, d) = app.audit_of(&admin, other, "").await;
    assert_eq!(s, 200, "{d}");
    for text in ["Herbstfest", "Winterpause", "Chor", "Kurs", "Leitung"] {
        assert!(!d.to_string().contains(text), "{text} leaked: {d}");
    }

    // Without the right: no log.
    let nobody = app.verwalter(&["Adresspflege"]).await;
    let (s, d) = app.v_get(&nobody, "audit-log").await;
    assert_eq!(s, 403, "{d}");
    let token = app.assistant_token(&nobody.email).await;
    let r = app
        .http
        .post(format!("{}/mcp", app.base))
        .bearer_auth(&token)
        .json(&json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call",
                      "params": {"name": "audit_log", "arguments": {}}}))
        .send()
        .await
        .unwrap();
    let body = r.text().await.unwrap();
    assert!(!body.contains("Herbstfest"), "{body}");
}

#[tokio::test]
async fn audit_log_never_shows_recipient_addresses() {
    let app = start().await;
    let w = app.verwalter(&["Verwaltung"]).await;
    let email = unique("protokoll");
    app.kontakt(&email, "subscribed").await;
    let contact: u64 = sqlx::query_scalar("SELECT id FROM contacts WHERE email = ?")
        .bind(&email)
        .fetch_one(app.store.pool())
        .await
        .unwrap();
    let (s, t) = app
        .v_post(&w, "tags", json!({"name": "Kurs", "kennung": "kurs"}))
        .await;
    assert_eq!(s, 200, "{t}");
    let (s, d) = app
        .v_post(
            &w,
            "tag-assignments",
            json!({"target": {"tag_id": t["id"]}, "contacts": [contact], "confirmation": "none"}),
        )
        .await;
    assert_eq!(s, 200, "{d}");
    let (_, d) = app.v_get(&w, "audit-log?area=recipients").await;
    let entry = &entries(&d)[0];
    assert!(!d.to_string().contains(&email), "address in log: {d}");
    assert_eq!(
        entry["object"]["link"],
        format!("/empfaenger/{contact}"),
        "{d}"
    );
    assert_eq!(entry["object"]["label"], "Empfänger ansehen", "{d}");
}

/// A failed login of a known person shows up for the customer: with the way and as "not signed in", never with the
/// address of the visitor. An unknown address leaves no trace.
#[tokio::test]
async fn audit_log_shows_failed_logins_without_the_address_of_the_visitor() {
    let app = start_with(None, None, &[("NEWSLETTER_MCP_HTTP", "an")]).await;
    let w = app.verwalter(&["Verwaltung"]).await;
    for (email, expected) in [("nobody@example.test", 401), (w.email.as_str(), 401)] {
        let r = app
            .http
            .post(format!("{}/verwaltung/api/anmelden/passwort", app.base))
            .header("origin", app.base.clone())
            .header("x-forwarded-for", "198.51.100.77")
            .json(&json!({"email": email, "passwort": "falsch"}))
            .send()
            .await
            .unwrap();
        assert_eq!(r.status(), expected, "{email}");
    }
    let (s, d) = app.v_get(&w, "audit-log?area=logins").await;
    assert_eq!(s, 200, "{d}");
    assert_eq!(texts(&d), ["Anmeldung fehlgeschlagen"], "{d}");
    let e = &entries(&d)[0];
    assert_eq!(e["who"], "Nicht angemeldet", "{e}");
    assert_eq!(e["details"], "Passwort", "{e}");
    assert_eq!(e["object"]["label"], "Leitung", "{e}");
    let all = d.to_string();
    for address in ["198.51.100.77", "127.0.0.1", "::1"] {
        assert!(
            !all.contains(address),
            "address {address} in the log: {all}"
        );
    }
    // The assistant reads the same row.
    let token = app.assistant_token(&w.email).await;
    let (error, text, _) = app
        .tool(&token, "audit_log", json!({"area": "logins"}))
        .await;
    assert!(!error, "{text}");
    assert!(text.contains("Anmeldung fehlgeschlagen"), "{text}");
    assert!(!text.contains("198.51.100.77"), "{text}");
}

impl App {
    async fn audit_csv(&self, w: &Verwalter, query: &str) -> (u16, String, String) {
        let r = self
            .http
            .get(format!(
                "{}/verwaltung/api/audit-log/export?{query}",
                self.base
            ))
            .header("cookie", format!("nl_verwaltung={}", w.token))
            .send()
            .await
            .unwrap();
        let s = r.status().as_u16();
        let kind = r
            .headers()
            .get("content-type")
            .map(|v| v.to_str().unwrap().to_string())
            .unwrap_or_default();
        (s, kind, r.text().await.unwrap())
    }
}

/// The CSV holds exactly the entries of the filter, in words, without addresses; without the right there is none.
/// The last change of an object is one short answer for the object pages.
#[tokio::test]
async fn audit_log_csv_has_exactly_the_filtered_entries_and_needs_the_right() {
    let app = start().await;
    let w = app.verwalter(&["Verwaltung"]).await;
    let email = unique("csv");
    app.kontakt(&email, "subscribed").await;
    let (_, c) = app
        .v_post(
            &w,
            "versaende",
            json!({"betreff": "Herbstfest", "text": "Hallo"}),
        )
        .await;
    let draft = c["id"].as_u64().unwrap();
    let (_, t) = app
        .v_post(&w, "tags", json!({"name": "=Kurs", "kennung": "kurs"}))
        .await;
    let tag = t["id"].as_u64().unwrap();

    let (s, kind, all) = app.audit_csv(&w, "").await;
    assert_eq!(s, 200, "{all}");
    assert!(kind.starts_with("text/csv"), "{kind}");
    assert_eq!(all.lines().count(), 1 + 3, "{all}");
    assert!(
        all.lines()
            .next()
            .unwrap()
            .starts_with("Zeit;Wer;Bereich;Was;Objekt;Einzelheiten")
    );

    let (s, _, drafts) = app.audit_csv(&w, "area=drafts").await;
    assert_eq!(s, 200);
    assert_eq!(drafts.lines().count(), 2, "{drafts}");
    assert!(
        drafts.contains("Entwurf angelegt") && drafts.contains("Herbstfest"),
        "{drafts}"
    );
    assert!(!drafts.contains("Tag angelegt"), "{drafts}");

    // Formulas from names stay text in a spreadsheet; no address of a recipient anywhere.
    let (_, _, tags) = app
        .audit_csv(&w, &format!("object_type=tag&object_id={tag}"))
        .await;
    assert_eq!(tags.lines().count(), 2, "{tags}");
    assert!(tags.contains("'=Kurs"), "{tags}");
    assert!(!all.contains(&email), "{all}");
    let (s, ..) = app.audit_csv(&w, "from=gestern").await;
    assert_eq!(s, 400);

    // Last change of an object.
    let (s, last) = app
        .v_get(
            &w,
            &format!("audit-log/last?object_type=campaign&object_id={draft}"),
        )
        .await;
    assert_eq!(s, 200, "{last}");
    assert_eq!(last["who"], "Leitung", "{last}");
    assert_eq!(last["text"], "Entwurf angelegt", "{last}");
    let (s, last) = app
        .v_get(&w, "audit-log/last?object_type=campaign&object_id=999999")
        .await;
    assert_eq!(s, 200, "{last}");
    // An object answer, never a bare `null`: the shared client reads `.error` of every body.
    assert!(last.is_object() && last["who"].is_null(), "{last}");

    let nobody = app.verwalter(&["Adresspflege"]).await;
    let (s, ..) = app.audit_csv(&nobody, "").await;
    assert_eq!(s, 403);
    let (s, last) = app
        .v_get(
            &nobody,
            &format!("audit-log/last?object_type=campaign&object_id={draft}"),
        )
        .await;
    assert_eq!(s, 403, "{last}");
}
