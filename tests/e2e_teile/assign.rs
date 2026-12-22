//! "Assign to another customer" and the page per person against the running program (card 8466046A): the preview
//! first, apply with its code through the administration and the assistant, old links in sent mails keep working.

use super::*;

#[tokio::test]
async fn as_assign_recipient_and_person_web_and_assistant() {
    let app = start().await;
    let chef = app.verwalter(&["Verwaltung"]).await;
    let now = chrono::Utc::now();
    let north = newsletter::mandanten::anlegen(&app.store, "Beispielverein Nord", None, now)
        .await
        .unwrap();
    newsletter::newsletter::abgleichen(&app.store)
        .await
        .unwrap();

    // A reader subscribes; the welcome mail carries the unsubscribe link that must keep working.
    let reader = unique("assign");
    let welcome = app.subscribe(&reader).await;
    let unsubscribe = link(&app.mail_text(&welcome).await, "/unsubscribe");
    let id = app.contact(&reader).await.id;

    // Administration: preview changes nothing, apply needs the consent and the code of the preview.
    let request = json!({"object_type": "recipient", "ids": [id], "target_customer": north,
        "consent_confirmed": true});
    let (s, preview) = app.v_post(&chef, "assign/preview", request.clone()).await;
    assert_eq!(s, 200, "{preview}");
    assert_eq!(preview["target"], "Beispielverein Nord", "{preview}");
    assert_eq!(app.contact(&reader).await.id, id);
    let mut apply = request;
    apply["code"] = preview["code"].clone();
    let (s, done) = app.v_post(&chef, "assign", apply).await;
    assert_eq!(s, 200, "{done}");

    // The old link from the sent mail still leads to the unsubscribe page.
    let path = unsubscribe.trim_start_matches(&app.base).to_string();
    assert_eq!(app.get(&path).await.status(), 200, "{path}");

    // Assistant: the same back again, preview first, then with the code.
    let mut mcp = app.mcp(&[]);
    let mut args = json!({"object_type": "recipient", "names": [reader], "source_customer": "Beispielverein Nord",
        "target_customer": "Standard", "consent_confirmed": true});
    let (err, text, d) = mcp.werkzeug("assign_to_newsletter", args.clone());
    assert!(!err && d["assigned"] == false, "{text}");
    args["confirmation_code"] = d["confirmation_code"].clone();
    let (err, text, d) = mcp.werkzeug("assign_to_newsletter", args);
    assert!(!err && d["assigned"] == true, "{text}");
    assert_eq!(app.get(&path).await.status(), 200, "{path}");

    // Page per person through the assistant: add a customer, the administration shows it.
    let (err, text, _) = mcp.werkzeug(
        "person_newsletters",
        json!({"action": "add", "email": chef.email, "customer": "Beispielverein Nord", "roles": ["Verwaltung"]}),
    );
    assert!(!err, "{text}");
    let (err, text, d) = mcp.werkzeug("people", json!({}));
    assert!(!err, "{text}");
    assert!(
        d["people"]
            .as_array()
            .unwrap()
            .iter()
            .any(|p| p["email"] == chef.email && p["newsletters"].as_array().unwrap().len() == 2),
        "{d}"
    );
    let user = d["people"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["email"] == chef.email)
        .unwrap()["id"]
        .clone();
    let (s, page) = app.v_get(&chef, &format!("people/{user}")).await;
    assert_eq!(s, 200, "{page}");
    let member = page["person"]["customers"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|c| c["member"] == true)
        .count();
    assert_eq!(member, 2, "{page}");
}
