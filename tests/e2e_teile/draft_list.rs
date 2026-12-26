//! Draft list as list or tiles (card CB582188), against the running program: the list carries tags, recipients, test
//! state, last change and who made it, the same over HTTP and MCP; the small preview loads nothing from elsewhere.

use super::*;

async fn rows(app: &App, w: &Verwalter) -> Vec<Value> {
    let (s, v) = app.v_get(w, "campaigns").await;
    assert_eq!(s, 200, "{v}");
    v["versaende"].as_array().unwrap().clone()
}

fn row<'a>(rows: &'a [Value], id: &str) -> &'a Value {
    rows.iter()
        .find(|r| r["id"] == id.parse::<u64>().unwrap())
        .unwrap_or_else(|| panic!("no row {id}: {rows:?}"))
}

fn instant(v: &Value) -> chrono::DateTime<chrono::Utc> {
    let s = v.as_str().unwrap_or_else(|| panic!("no time: {v}"));
    s.parse::<chrono::DateTime<chrono::Utc>>()
        .or_else(|_| s.parse::<chrono::NaiveDateTime>().map(|t| t.and_utc()))
        .unwrap_or_else(|e| panic!("{s}: {e}"))
}

#[tokio::test]
async fn draft_list_has_the_same_fields_over_http_and_mcp() {
    let app = start().await;
    let w = app.verwalter(&["Verwaltung"]).await;
    app.kontakt(&unique("tilereader"), "subscribed").await;
    app.kontakt(&unique("tilereader"), "subscribed").await;
    let first = app.newsletter("Herbstzeit");
    let second = app.newsletter("Grippeschutz");
    app.ok_post(&w, &format!("campaigns/{first}/test"), json!({}))
        .await;

    // Somebody else changes the second draft: the list names that person.
    let other = app.verwalter(&["Verwaltung"]).await;
    sqlx::query("UPDATE users SET name = 'Mia Muster' WHERE email = ?")
        .bind(&other.email)
        .execute(app.store.pool())
        .await
        .unwrap();
    app.ok_post(
        &other,
        &format!("campaigns/{second}"),
        json!({"betreff": "Grippeschutz", "text": "Neuer Absatz."}),
    )
    .await;

    let list = rows(&app, &w).await;
    let (a, b) = (row(&list, &first), row(&list, &second));
    assert_eq!(a["recipients"], 2, "{a}");
    assert_eq!(a["tested"], true, "{a}");
    assert_eq!(a["tags"], json!([]), "{a}");
    assert_eq!(
        a["changed_by"],
        Value::Null,
        "never changed by a person: {a}"
    );
    assert_eq!(instant(&a["changed_at"]), instant(&a["angelegt"]), "{a}");
    assert_eq!(b["tested"], false, "{b}");
    assert_eq!(b["changed_by"], "Mia Muster", "{b}");
    assert!(instant(&b["changed_at"]) > instant(&b["angelegt"]), "{b}");

    let mut mcp = app.mcp(&[]);
    let (err, text, d) = mcp.werkzeug("campaign_list", json!({}));
    assert!(!err, "{text}");
    let told = d["newsletter"].as_array().unwrap();
    for id in [&first, &second] {
        let (http, mcp) = (row(&list, id), row(told, id));
        for field in ["recipients", "tested", "changed_by"] {
            assert_eq!(mcp[field], http[field], "{field}: {mcp}");
        }
        assert_eq!(mcp["tags"], json!([]), "{mcp}");
        assert_eq!(instant(&mcp["changed_at"]), instant(&http["changed_at"]));
    }
    assert!(
        text.contains("2 Empfänger, noch nicht getestet, geändert")
            && text.contains("von Mia Muster"),
        "{text}"
    );
    assert!(text.contains("Test-Mail verschickt"), "{text}");
}

#[tokio::test]
async fn draft_thumbnail_shows_the_mail_and_loads_nothing_from_elsewhere() {
    let app = start().await;
    let w = app.verwalter(&["Verwaltung"]).await;
    let saved = app
        .ok_post(
            &w,
            "campaigns",
            json!({"betreff": "Bilder", "text": "Text",
                   "html": "<p>Eigene Mail</p><img src=\"https://cdn.example.test/a.png\" alt=\"Bild\">"}),
        )
        .await;
    let id = saved["id"].to_string();

    let get = async |token: &str, id: &str| {
        app.http
            .get(format!("{}/admin/thumbnail/{id}", app.base))
            .header("cookie", format!("nl_verwaltung={token}"))
            .send()
            .await
            .unwrap()
    };
    let r = get(&w.token, &id).await;
    assert_eq!(r.status(), 200);
    let csp = r.headers()["content-security-policy"].to_str().unwrap();
    assert!(csp.contains("default-src 'none'"), "{csp}");
    assert!(csp.contains("img-src data:;"), "{csp}");
    assert!(!csp.contains("http"), "{csp}");
    let html = r.text().await.unwrap();
    assert!(html.contains("Eigene Mail"), "{html}");

    assert_eq!(get("", &id).await.status(), 401);
    assert_eq!(get(&w.token, "999999").await.status(), 404);
}
