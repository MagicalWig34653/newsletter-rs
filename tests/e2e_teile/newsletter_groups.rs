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
    let (s, list) = app.v_get(&chef, "mandanten").await;
    assert_eq!(s, 200, "{list}");
    let nord = list["mandanten"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["name"] == "Beispielverein Nord")
        .unwrap();
    assert_eq!(nord["group"]["name"], "Vereine", "{list}");
    let (s, session) = app.v_get(&chef, "sitzung").await;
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
    let (_, list) = app.v_get(&chef, "mandanten").await;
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
