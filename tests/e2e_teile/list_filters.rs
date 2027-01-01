//! The same filter bar for campaigns, people, tags and forms (card CCB3DE14): the administration and the assistant
//! filter with one rule, the sentence comes from the server, and saved views work on these lists too.

use super::*;

fn ids(v: &Value, key: &str) -> Vec<u64> {
    v[key]
        .as_array()
        .unwrap_or_else(|| panic!("no {key}: {v}"))
        .iter()
        .map(|item| {
            item.as_u64()
                .or_else(|| item["id"].as_u64())
                .unwrap_or_else(|| panic!("no id in {item}"))
        })
        .collect()
}

fn sorted(mut ids: Vec<u64>) -> Vec<u64> {
    ids.sort_unstable();
    ids
}

async fn matching(app: &App, w: &Verwalter, list: &str, query: &str) -> Value {
    let (s, v) = app.v_get(w, &format!("list-filter/{list}?{query}")).await;
    assert_eq!(s, 200, "{list}?{query}: {v}");
    v
}

fn call(m: &mut Mcp, tool: &str, args: Value) -> Value {
    let (failed, text, data) = m.werkzeug(tool, args);
    assert!(!failed, "{tool}: {text}");
    data
}

async fn tag(app: &App, w: &Verwalter, name: &str) -> u64 {
    let (s, v) = app.v_post(w, "tags", json!({"name": name})).await;
    assert_eq!(s, 200, "{v}");
    v["id"].as_u64().unwrap()
}

/// A released send with its state and day, set directly: the states of a send are not the subject here.
async fn send(app: &App, subject: &str, status: &str, day: &str, tag: Option<u64>) -> u64 {
    let id: u64 = app.newsletter(subject).parse().unwrap();
    // Without an open delivery the send worker would finish a paused send, so the delivery comes first,
    // while the worker still ignores the send as a draft.
    if status != "done" {
        let email = format!("open-{id}@example.test");
        app.kontakt(&email, "subscribed").await;
        let contact = app.contact(&email).await.id;
        sqlx::query(
            "INSERT INTO deliveries (campaign_id, contact_id, status, next_attempt_at) VALUES (?, ?, 'pending', NOW())",
        )
        .bind(id)
        .bind(contact)
        .execute(app.store.pool())
        .await
        .unwrap();
    }
    sqlx::query(
        "UPDATE campaigns SET status = ?, approved_at = ?, finished_at = IF(? = 'done', ?, NULL), tag_id = ? \
         WHERE id = ?",
    )
    .bind(status)
    .bind(format!("{day} 10:00:00"))
    .bind(status)
    .bind(format!("{day} 11:00:00"))
    .bind(tag)
    .bind(id)
    .execute(app.store.pool())
    .await
    .unwrap();
    if let Some(tag) = tag {
        sqlx::query("INSERT INTO campaign_tags (campaign_id, tag_id, bucket) VALUES (?, ?, 'any')")
            .bind(id)
            .bind(tag)
            .execute(app.store.pool())
            .await
            .unwrap();
    }
    id
}

#[tokio::test]
async fn campaigns_filter_by_period_tag_state_and_subject_the_same_way_over_http_and_mcp() {
    let app = start().await;
    let w = app.verwalter(&["Verwaltung"]).await;
    let choir = tag(&app, &w, "Chor").await;
    let old = send(&app, "Herbstbrief", "done", "2026-10-05", None).await;
    let tagged = send(&app, "Chorprobe", "done", "2026-11-20", Some(choir)).await;
    let paused = send(&app, "Winterbrief", "paused", "2026-11-25", None).await;
    app.newsletter("Entwurf bleibt draussen");
    let mut m = app.mcp(&[]);

    for (query, args, expected) in [
        (
            "from=2026-11-01&to=2026-11-30",
            json!({"sent_from": "2026-11-01", "sent_to": "2026-11-30"}),
            vec![tagged, paused],
        ),
        (
            &*format!("tags={choir}"),
            json!({"tags": ["Chor"]}),
            vec![tagged],
        ),
        (
            "states=done",
            json!({"states": ["done"]}),
            vec![old, tagged],
        ),
        ("search=winter", json!({"search": "winter"}), vec![paused]),
        (
            "states=done&from=2026-11-01",
            json!({"states": ["done"], "sent_from": "2026-11-01"}),
            vec![tagged],
        ),
    ] {
        let http = matching(&app, &w, "sends", query).await;
        assert_eq!(
            sorted(ids(&http, "ids")),
            sorted(expected.clone()),
            "{query}: {http}"
        );
        assert_eq!(http["total"], expected.len(), "{http}");
        assert_eq!(http["all"], 3, "{http}");
        let found = call(&mut m, "campaign_list", args.clone());
        assert_eq!(
            sorted(ids(&found, "newsletter")),
            sorted(expected),
            "{args}: {found}"
        );
        assert_eq!(found["sentence"], http["sentence"], "{args}");
    }

    let http = matching(&app, &w, "sends", &format!("tags={choir}&from=2026-11-01")).await;
    assert_eq!(http["sentence"], "Ab 01.11.2026, Tag „Chor“");
    // The sent day is the one the list shows, in German time.
    let none = matching(&app, &w, "sends", "states=running&search=brief").await;
    assert_eq!(none["ids"], json!([]), "{none}");
    assert_eq!(
        none["ways"],
        json!([{"kind": "states", "name": "Zustand", "count": 2}]),
        "only the step that brings sends back is offered: {none}"
    );
    let (s, v) = app.v_get(&w, "list-filter/sends?from=gestern").await;
    assert_eq!(s, 400, "{v}");
    let (failed, text, _) = m.werkzeug("campaign_list", json!({"states": ["weg"]}));
    assert!(failed, "{text}");
}

#[tokio::test]
async fn people_filter_by_role_state_and_name_the_same_way_over_http_and_mcp() {
    let app = start().await;
    let w = app.verwalter(&["Verwaltung"]).await;
    let (s, created) = app
        .v_post(&w, "users", json!({"name": "Mia Muster", "email": "mia@example.test", "roles": ["Adresspflege"], "send_mail": false}))
        .await;
    assert_eq!(s, 200, "{created}");
    let (_, users) = app.v_get(&w, "users").await;
    let mia = users["benutzer"]
        .as_array()
        .unwrap()
        .iter()
        .find(|u| u["email"] == "mia@example.test")
        .unwrap()["id"]
        .as_u64()
        .unwrap();
    let all = matching(&app, &w, "people", "").await;
    let role = all["choices"]["roles"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["name"] == "Adresspflege")
        .unwrap()["id"]
        .as_str()
        .and_then(|id| id.parse::<u64>().ok())
        .unwrap();
    let mut m = app.mcp(&[]);

    for (query, args) in [
        (format!("roles={role}"), json!({"roles": ["Adresspflege"]})),
        ("search=muster".to_string(), json!({"search": "muster"})),
        (
            format!("states=not_set_up&roles={role}"),
            json!({"states": ["not_set_up"], "roles": ["Adresspflege"]}),
        ),
    ] {
        let http = matching(&app, &w, "people", &query).await;
        assert_eq!(ids(&http, "ids"), vec![mia], "{query}: {http}");
        let found = call(&mut m, "people", args.clone());
        assert_eq!(ids(&found, "people"), vec![mia], "{args}: {found}");
        assert_eq!(found["sentence"], http["sentence"], "{args}");
    }
    // Whoever has not set up the access is shown as such in the list, so „Aktiv“ leaves them out.
    let http = matching(&app, &w, "people", "states=active").await;
    assert!(!ids(&http, "ids").contains(&mia), "{http}");
    assert!(
        !ids(
            &call(&mut m, "people", json!({"states": ["active"]})),
            "people"
        )
        .contains(&mia)
    );
    let http = matching(&app, &w, "people", "states=not_set_up").await;
    assert_eq!(
        http["sentence"], "Zustand „Noch nicht eingerichtet“",
        "{http}"
    );

    let http = matching(&app, &w, "people", "states=blocked").await;
    assert_eq!(
        (http["ids"].clone(), http["sentence"].clone()),
        (json!([]), json!("Zustand „Gesperrt“"))
    );
    assert_eq!(
        call(&mut m, "people", json!({"states": ["blocked"]}))["people"],
        json!([])
    );
}

#[tokio::test]
async fn tags_filter_by_name_the_same_way_over_http_and_mcp() {
    let app = start().await;
    let w = app.verwalter(&["Verwaltung"]).await;
    let choir = tag(&app, &w, "Chor").await;
    tag(&app, &w, "Tickets").await;
    let mut m = app.mcp(&[]);
    let http = matching(&app, &w, "tags", "search=CH").await;
    assert_eq!(ids(&http, "ids"), vec![choir], "{http}");
    assert_eq!(
        (http["all"].clone(), http["sentence"].clone()),
        (json!(2), json!("Name enthält „CH“"))
    );
    let found = call(&mut m, "tags", json!({"search": "CH"}));
    assert_eq!(ids(&found, "tags"), vec![choir], "{found}");
    assert_eq!(found["sentence"], http["sentence"]);
}

#[tokio::test]
async fn forms_filter_by_confirmation_mail_and_name_the_same_way_over_http_and_mcp() {
    let app = start().await;
    let w = app.verwalter(&["Verwaltung"]).await;
    let mut m = app.mcp(&[]);
    for (name, mail) in [("Fusszeile", true), ("Messestand", false)] {
        let (failed, text, _) = m.werkzeug(
            "optin_way_save",
            json!({"name": name, "confirmation_mail": mail, "publish": true}),
        );
        assert!(!failed, "{text}");
    }
    for (query, args, name) in [
        (
            "confirmation=yes",
            json!({"confirmation_mail": true}),
            "Fusszeile",
        ),
        (
            "confirmation=no",
            json!({"confirmation_mail": false}),
            "Messestand",
        ),
        ("search=messe", json!({"search": "messe"}), "Messestand"),
    ] {
        let http = matching(&app, &w, "forms", query).await;
        let found = call(&mut m, "optin_ways", args.clone());
        let listed = found["ways"].as_array().unwrap();
        assert_eq!(listed.len(), 1, "{found}");
        assert_eq!(listed[0]["name"], name, "{found}");
        assert_eq!(ids(&http, "ids"), ids(&found, "ways"), "{query}");
        assert_eq!(found["sentence"], http["sentence"], "{args}");
    }
}

#[tokio::test]
async fn saved_views_work_on_every_list_over_http_and_mcp() {
    let app = start().await;
    let w = app.verwalter(&["Verwaltung"]).await;
    send(&app, "Herbstbrief", "done", "2026-10-05", None).await;
    send(&app, "Winterbrief", "paused", "2026-11-25", None).await;
    tag(&app, &w, "Chor").await;
    let mut m = app.mcp(&[]);
    for (list, filter, count, total) in [
        ("sends", json!({"states": ["done"]}), 1, 2),
        ("people", json!({"search": "leitung"}), 1, 1),
        ("tags", json!({"search": "cho"}), 1, 1),
        ("forms", json!({"confirmation": ["yes"]}), 0, 0),
    ] {
        let (s, v) = app
            .v_post(
                &w,
                "saved-views",
                json!({"list": list, "name": "Meine", "filter": filter}),
            )
            .await;
        assert_eq!(s, 200, "{list}: {v}");
        let (s, v) = app.v_get(&w, &format!("saved-views?list={list}")).await;
        assert_eq!(s, 200, "{v}");
        assert_eq!(v["views"][0]["count"], count, "{list}: {v}");
        assert_eq!(v["total"], total, "{list}: {v}");
        assert_eq!(v["views"][0]["filter"], filter, "{list}: {v}");

        let found = call(&mut m, "saved_views_list", json!({"list": list}));
        assert!(
            found["views"].as_array().unwrap().is_empty(),
            "the view is private: {found}"
        );
        let made = call(
            &mut m,
            "saved_view_create",
            json!({"list": list, "name": "Assistent", "filter": filter, "shared": true}),
        );
        let (_, v) = app.v_get(&w, &format!("saved-views?list={list}")).await;
        assert_eq!(v["views"].as_array().unwrap().len(), 2, "{v}");
        call(&mut m, "saved_view_delete", json!({"id": made["id"]}));
    }
    let (s, v) = app
        .v_post(
            &w,
            "saved-views",
            json!({"list": "tags", "name": "Falsch", "filter": {"states": ["done"]}}),
        )
        .await;
    assert_eq!(s, 400, "a filter of another list is refused: {v}");
}

#[tokio::test]
async fn filtering_needs_the_right_of_the_list() {
    let app = start().await;
    newsletter::benutzer::create_role(
        &app.store,
        "OnlySends",
        "",
        &["versand.lesen"],
        "web",
        None,
        chrono::Utc::now(),
    )
    .await
    .unwrap();
    let w = app.verwalter(&["OnlySends"]).await;
    let (s, v) = app.v_get(&w, "list-filter/sends").await;
    assert_eq!(s, 200, "{v}");
    let (s, v) = app.v_get(&w, "saved-views?list=sends").await;
    assert_eq!(s, 200, "{v}");
    for path in [
        "list-filter/tags",
        "list-filter/forms",
        "list-filter/people",
        "saved-views?list=tags",
    ] {
        let (s, v) = app.v_get(&w, path).await;
        assert_eq!(s, 403, "{path}: {v}");
    }
}
