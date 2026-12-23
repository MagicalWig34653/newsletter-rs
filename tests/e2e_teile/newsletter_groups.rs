//! Newsletter groups against the running program (card 3BAF0BDA, step 1): the operator creates a group through the
//! administration, the assistant puts a newsletter into it and asks before deleting; the switcher data and the list
//! show the group, delete keeps the newsletter.

use super::*;

#[tokio::test]
async fn groups_through_the_administration_and_the_assistant() {
    let app = start().await;
    let chef = app.verwalter(&["Verwaltung"]).await;
    newsletter::mandanten::anlegen(&app.store, "Beispielverein Nord", None, chrono::Utc::now())
        .await
        .unwrap();
    newsletter::newsletter::abgleichen(&app.store)
        .await
        .unwrap();

    // Administration: create, a duplicate name is refused, an empty name too.
    let (s, made) = app
        .v_post(&chef, "newsletter-groups", json!({"name": "Vereine"}))
        .await;
    assert_eq!(s, 200, "{made}");
    let (s, dup) = app
        .v_post(&chef, "newsletter-groups", json!({"name": "Vereine"}))
        .await;
    assert_eq!(s, 409, "{dup}");
    let (s, _) = app
        .v_post(&chef, "newsletter-groups", json!({"name": "  "}))
        .await;
    assert_eq!(s, 409);

    // Assistant: put the newsletter into the group, the administration list and the session show it.
    let mut mcp = app.mcp(&[]);
    let (err, text, _) = mcp.werkzeug(
        "newsletter_group_assign",
        json!({"newsletter": "Beispielverein Nord", "group": "Vereine"}),
    );
    assert!(!err, "{text}");
    let (s, list) = app.v_get(&chef, "customers").await;
    assert_eq!(s, 200, "{list}");
    let nord = list["mandanten"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["name"] == "Beispielverein Nord")
        .unwrap();
    assert_eq!(nord["group"]["name"], "Vereine", "{list}");
    let (s, session) = app.v_get(&chef, "session").await;
    assert_eq!(s, 200, "{session}");
    let in_switcher = session["mandanten"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["name"] == "Beispielverein Nord")
        .unwrap();
    assert_eq!(in_switcher["group"], "Vereine", "{session}");

    // Deleting asks first and names the newsletter; with the code the group goes, the newsletter stays.
    let (err, text, d) = mcp.werkzeug("newsletter_group_delete", json!({"group": "Vereine"}));
    assert!(!err && text.contains("Beispielverein Nord"), "{text}");
    let (err, text, _) = mcp.werkzeug(
        "newsletter_group_delete",
        json!({"group": "Vereine", "confirmation_code": d["confirmation_code"].clone()}),
    );
    assert!(!err, "{text}");
    let (_, list) = app.v_get(&chef, "customers").await;
    let nord = list["mandanten"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["name"] == "Beispielverein Nord")
        .unwrap();
    assert!(nord["group"].is_null(), "{list}");
    let (_, groups) = app.v_get(&chef, "newsletter-groups").await;
    assert_eq!(groups["groups"].as_array().unwrap().len(), 0, "{groups}");
}

/// Putting a newsletter into a group gives everyone with a role for that group access: the operator reads who before
/// saving, the assistant names them. The newsletter list counts subscribers and people with access.
#[tokio::test]
async fn joining_a_group_names_who_gets_access() {
    let app = start().await;
    let chef = app.verwalter(&["Verwaltung"]).await;
    let person = app.verwalter(&["Adresspflege"]).await;
    let pool = app.store.pool();
    let (id, name): (u64, String) = sqlx::query_as("SELECT id, name FROM users WHERE email = ?")
        .bind(&person.email)
        .fetch_one(pool)
        .await
        .unwrap();
    let south = newsletter::mandanten::anlegen(&app.store, "Verein Süd", None, chrono::Utc::now())
        .await
        .unwrap();
    newsletter::mandanten::anlegen(&app.store, "Hofladen", None, chrono::Utc::now())
        .await
        .unwrap();
    newsletter::newsletter::abgleichen(&app.store)
        .await
        .unwrap();
    let (s, made) = app
        .v_post(&chef, "newsletter-groups", json!({"name": "Vereine"}))
        .await;
    assert_eq!(s, 200, "{made}");
    let group = made["id"].as_u64().unwrap();
    let grant = json!({"action": "group_roles", "group": group, "roles": ["Adresspflege"]});
    let (s, v) = app
        .v_post(&chef, &format!("people/{id}/customers"), grant)
        .await;
    assert_eq!(s, 200, "{v}");

    let who = format!("{name} (Adresspflege)");
    let path = format!("customers/{south}/group");
    let (s, change) = app.v_get(&chef, &format!("{path}?group={group}")).await;
    assert_eq!(s, 200, "{change}");
    assert_eq!(change, json!({"gain": [who], "lose": []}));
    let (s, v) = app.v_get(&person, &format!("{path}?group={group}")).await;
    assert_eq!(s, 403, "only the operator: {v}");
    let (s, done) = app.v_post(&chef, &path, json!({"group": group})).await;
    assert_eq!(s, 200, "{done}");
    assert_eq!(done["gain"], json!([who]), "{done}");
    // Taking it out again ends the access; the answer says for whom.
    let (_, change) = app.v_get(&chef, &path).await;
    assert_eq!(change, json!({"gain": [], "lose": [who]}));

    let mut mcp = app.mcp(&[]);
    let (err, text, _) = mcp.werkzeug(
        "newsletter_group_assign",
        json!({"newsletter": "Hofladen", "group": "Vereine"}),
    );
    assert!(!err && text.contains(&who), "{text}");

    let (_, list) = app.v_get(&chef, "customers").await;
    let row = list["mandanten"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["name"] == "Verein Süd")
        .unwrap();
    assert_eq!(row["subscribers"], 0, "{row}");
    assert_eq!(row["access_people"], 1, "{row}");
    let (err, text, _) = mcp.werkzeug("newsletters", json!({}));
    assert!(
        !err && text.contains("Verein Süd: 0 angemeldet, Zugriff: 1 Person."),
        "{text}"
    );
}
