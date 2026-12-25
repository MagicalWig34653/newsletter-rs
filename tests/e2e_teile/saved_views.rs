//! Saved views of the recipient filters (card 7E4452B8): a filter under a name, for the person alone or for everyone
//! of the newsletter. Administration and assistant use the same rule.

use super::*;

async fn role(app: &App, name: &str, rights: &[&str]) {
    newsletter::benutzer::create_role(
        &app.store,
        name,
        "",
        rights,
        "web",
        None,
        chrono::Utc::now(),
    )
    .await
    .unwrap();
}

async fn reader(app: &App) -> Verwalter {
    app.verwalter(&["ViewReader"]).await
}

async fn readers(app: &App) {
    role(
        app,
        "ViewReader",
        &["kontakte.lesen", "assistent.lesen", "assistent.versenden"],
    )
    .await;
}

fn names(v: &Value) -> Vec<String> {
    v["views"]
        .as_array()
        .unwrap_or_else(|| panic!("no views: {v}"))
        .iter()
        .map(|view| view["name"].as_str().unwrap().to_string())
        .collect()
}

fn named<'a>(v: &'a Value, name: &str) -> &'a Value {
    v["views"]
        .as_array()
        .unwrap()
        .iter()
        .find(|view| view["name"] == name)
        .unwrap_or_else(|| panic!("{name} missing: {v}"))
}

#[tokio::test]
async fn a_saved_view_is_stored_applied_renamed_and_deleted() {
    let app = start().await;
    let w = app.verwalter(&["Verwaltung"]).await;
    app.kontakt("open-one@example.test", "pending").await;
    app.kontakt("reader-one@example.test", "subscribed").await;

    let (s, v) = app.v_get(&w, "saved-views?list=recipients").await;
    assert_eq!(s, 200, "{v}");
    assert_eq!(v["views"], json!([]));
    assert_eq!(v["total"], 2);

    let (s, created) = app
        .v_post(
            &w,
            "saved-views",
            json!({"list": "recipients", "name": " Wartende ", "filter": {"statuses": ["pending"], "search": "one"}}),
        )
        .await;
    assert_eq!(s, 200, "{created}");
    let id = created["id"].as_u64().unwrap();

    let (_, v) = app.v_get(&w, "saved-views?list=recipients").await;
    let view = named(&v, "Wartende");
    assert_eq!(view["shared"], false);
    assert_eq!(view["can_change"], true);
    assert_eq!(view["count"], 1, "{v}");
    // The stored filter gives the same list as the one it was saved from.
    assert_eq!(
        view["filter"],
        json!({"search": "one", "statuses": ["pending"]})
    );
    let (s, list) = app
        .v_get(&w, "recipients?search=one&statuses=pending")
        .await;
    assert_eq!((s, &list["gesamt"]), (200, &json!(1)), "{list}");

    let (s, r) = app
        .v_post(&w, &format!("saved-views/{id}"), json!({"name": "Offene"}))
        .await;
    assert_eq!(s, 200, "{r}");
    let (s, r) = app
        .v_post(
            &w,
            &format!("saved-views/{id}"),
            json!({"filter": {"statuses": ["subscribed"]}}),
        )
        .await;
    assert_eq!(s, 200, "{r}");
    let (_, v) = app.v_get(&w, "saved-views?list=recipients").await;
    assert_eq!(names(&v), ["Offene"]);
    assert_eq!(
        named(&v, "Offene")["filter"],
        json!({"statuses": ["subscribed"]})
    );
    assert_eq!(named(&v, "Offene")["count"], 1);

    let (s, r) = app
        .v_post(&w, &format!("saved-views/{id}/delete"), json!({}))
        .await;
    assert_eq!(s, 200, "{r}");
    let (_, v) = app.v_get(&w, "saved-views?list=recipients").await;
    assert_eq!(v["views"], json!([]));
}

#[tokio::test]
async fn saved_views_refuse_what_is_not_a_filter() {
    let app = start().await;
    let w = app.verwalter(&["Verwaltung"]).await;
    for body in [
        json!({"list": "recipients", "name": "", "filter": {"statuses": ["pending"]}}),
        json!({"list": "recipients", "name": "x".repeat(81), "filter": {"statuses": ["pending"]}}),
        json!({"list": "recipients", "name": "Leer", "filter": {}}),
        json!({"list": "recipients", "name": "Falsch", "filter": {"statuses": ["nope"]}}),
        json!({"list": "recipients", "name": "Vertippt", "filter": {"statusses": ["pending"]}}),
        json!({"list": "recipients", "name": "Entwurf", "filter": {"campaign": 1}}),
        json!({"list": "drafts", "name": "Andere Liste", "filter": {"search": "a"}}),
    ] {
        let (s, v) = app.v_post(&w, "saved-views", body.clone()).await;
        assert_eq!(s, 400, "{body} {v}");
    }
    let body = json!({"list": "recipients", "name": "Doppelt", "filter": {"search": "a"}});
    let (s, v) = app.v_post(&w, "saved-views", body.clone()).await;
    assert_eq!(s, 200, "{v}");
    let (s, v) = app.v_post(&w, "saved-views", body).await;
    assert_eq!(s, 409, "{v}");
}

#[tokio::test]
async fn private_views_stay_private_and_shared_views_change_only_with_the_right() {
    let app = start().await;
    readers(&app).await;
    let owner = reader(&app).await;
    let other = reader(&app).await;
    let manager = app.verwalter(&["Verwaltung"]).await;

    let save = |name: &str, shared: bool| json!({"list": "recipients", "name": name, "shared": shared, "filter": {"search": "a"}});
    let (s, v) = app
        .v_post(&owner, "saved-views", save("Nur meine", false))
        .await;
    assert_eq!(s, 200, "{v}");
    let private = v["id"].as_u64().unwrap();
    let (s, v) = app
        .v_post(&owner, "saved-views", save("Für alle", true))
        .await;
    assert_eq!(s, 200, "{v}");
    let shared = v["id"].as_u64().unwrap();

    for who in [&other, &manager] {
        let (_, v) = app.v_get(who, "saved-views?list=recipients").await;
        assert_eq!(names(&v), ["Für alle"]);
        for (path, body) in [
            (format!("saved-views/{private}"), json!({"name": "Fremd"})),
            (format!("saved-views/{private}/delete"), json!({})),
        ] {
            let (s, v) = app.v_post(who, &path, body).await;
            assert_eq!(s, 404, "{v}");
        }
    }

    let (_, v) = app.v_get(&other, "saved-views?list=recipients").await;
    assert_eq!(named(&v, "Für alle")["can_change"], false);
    for (path, body) in [
        (format!("saved-views/{shared}"), json!({"name": "Fremd"})),
        (format!("saved-views/{shared}/delete"), json!({})),
    ] {
        let (s, v) = app.v_post(&other, &path, body).await;
        assert_eq!(s, 403, "{v}");
    }

    // Who manages the newsletter may change a shared view, but not take it for someone's private one.
    let (s, v) = app
        .v_post(
            &manager,
            &format!("saved-views/{shared}"),
            json!({"name": "Für alle neu"}),
        )
        .await;
    assert_eq!(s, 200, "{v}");
    let (s, v) = app
        .v_post(
            &manager,
            &format!("saved-views/{shared}"),
            json!({"shared": false}),
        )
        .await;
    assert_eq!(s, 403, "{v}");
    let (s, v) = app
        .v_post(&manager, &format!("saved-views/{shared}/delete"), json!({}))
        .await;
    assert_eq!(s, 200, "{v}");
    let (_, v) = app.v_get(&owner, "saved-views?list=recipients").await;
    assert_eq!(names(&v), ["Nur meine"]);

    // Without the right to see recipients there are no views at all.
    role(&app, "NoRecipients", &["versand.lesen"]).await;
    let nobody = app.verwalter(&["NoRecipients"]).await;
    let (s, v) = app.v_get(&nobody, "saved-views?list=recipients").await;
    assert_eq!(s, 403, "{v}");
}

#[tokio::test]
async fn a_shared_view_is_seen_by_its_newsletter_only() {
    let app = start().await;
    let w = app.verwalter(&["Verwaltung"]).await;
    let other =
        newsletter::mandanten::anlegen(&app.store, "Beispielverein", None, chrono::Utc::now())
            .await
            .unwrap();
    sqlx::query("UPDATE users SET superadmin = 1 WHERE email = ?")
        .bind(&w.email)
        .execute(app.store.pool())
        .await
        .unwrap();
    let (s, v) = app
        .v_post(
            &w,
            "saved-views",
            json!({"list": "recipients", "name": "Für alle", "shared": true, "filter": {"search": "a"}}),
        )
        .await;
    assert_eq!(s, 200, "{v}");
    let id = v["id"].as_u64().unwrap();
    for (path, body) in [
        (format!("saved-views/{id}"), json!({"name": "Fremd"})),
        (format!("saved-views/{id}/delete"), json!({})),
    ] {
        let (s, v) = app.k_post(&w, other, &path, body).await;
        assert_eq!(s, 404, "{v}");
    }
    let r = app
        .http
        .get(format!(
            "{}/admin/api/saved-views?list=recipients",
            app.base
        ))
        .header("cookie", format!("nl_verwaltung={}", w.token))
        .header("x-mandant", other.to_string())
        .send()
        .await
        .unwrap();
    let v: Value = r.json().await.unwrap();
    assert_eq!(v["views"], json!([]), "{v}");
}

#[tokio::test]
async fn assistant_and_administration_share_views_and_rights() {
    let app = start_lokal(&[("NEWSLETTER_MCP_HTTP", "an")]).await;
    readers(&app).await;
    let owner = reader(&app).await;
    let other = reader(&app).await;
    app.kontakt("open-two@example.test", "pending").await;
    let mine = app.assistant_token(&owner.email).await;
    let theirs = app.assistant_token(&other.email).await;

    let (failed, text, data) = app
        .tool(
            &mine,
            "saved_view_create",
            json!({"name": "Wartende", "statuses": ["pending"]}),
        )
        .await;
    assert!(failed, "a filter belongs into `filter`: {text} {data}");
    let (failed, text, data) = app
        .tool(
            &mine,
            "saved_view_create",
            json!({"name": "Wartende", "filter": {"statuses": ["pending"]}}),
        )
        .await;
    assert!(!failed, "{text}");
    let private = data["id"].as_u64().unwrap();
    let (_, v) = app.v_get(&owner, "saved-views?list=recipients").await;
    assert_eq!(names(&v), ["Wartende"]);

    let (failed, text, data) = app.tool(&mine, "saved_views_list", json!({})).await;
    assert!(!failed, "{text}");
    assert_eq!(named(&data, "Wartende")["count"], 1, "{data}");
    assert!(text.contains("Wartende"), "{text}");
    let (failed, _, data) = app.tool(&theirs, "saved_views_list", json!({})).await;
    assert!(!failed);
    assert_eq!(data["views"], json!([]));
    for (tool, args) in [
        ("saved_view_update", json!({"id": private, "name": "Fremd"})),
        ("saved_view_delete", json!({"id": private})),
    ] {
        let (failed, text, _) = app.tool(&theirs, tool, args).await;
        assert!(failed, "{tool}: {text}");
    }

    let (failed, text, _) = app
        .tool(
            &mine,
            "saved_view_update",
            json!({"id": private, "shared": true, "name": "Offen"}),
        )
        .await;
    assert!(!failed, "{text}");
    for (tool, args) in [
        ("saved_view_update", json!({"id": private, "name": "Fremd"})),
        ("saved_view_delete", json!({"id": private})),
    ] {
        let (failed, text, _) = app.tool(&theirs, tool, args).await;
        assert!(failed, "{tool}: {text}");
    }
    let (_, v) = app.v_get(&other, "saved-views?list=recipients").await;
    assert_eq!(names(&v), ["Offen"]);
    let (failed, text, _) = app
        .tool(&mine, "saved_view_delete", json!({"id": private}))
        .await;
    assert!(!failed, "{text}");
    let (_, v) = app.v_get(&owner, "saved-views?list=recipients").await;
    assert_eq!(v["views"], json!([]));
}

#[tokio::test]
async fn a_view_with_a_deleted_tag_counts_the_list_without_it() {
    let app = start().await;
    let w = app.verwalter(&["Verwaltung"]).await;
    app.kontakt("open-three@example.test", "pending").await;
    let (s, tag) = app
        .v_post(&w, "tags", json!({"name": "Chor", "kennung": "chor"}))
        .await;
    assert_eq!(s, 200, "{tag}");
    let (s, v) = app
        .v_post(
            &w,
            "saved-views",
            json!({"list": "recipients", "name": "Chor", "filter": {"tags_all": [tag["id"]]}}),
        )
        .await;
    assert_eq!(s, 200, "{v}");
    let (_, v) = app.v_get(&w, "saved-views?list=recipients").await;
    assert_eq!(named(&v, "Chor")["count"], 0, "{v}");
    let (s, v) = app
        .v_post(&w, &format!("tags/{}/delete", tag["id"]), json!({}))
        .await;
    assert_eq!(s, 200, "{v}");
    let (_, v) = app.v_get(&w, "saved-views?list=recipients").await;
    assert_eq!(named(&v, "Chor")["count"], 1, "{v}");
}
