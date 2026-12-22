//! Audience preview of a draft (card 870B3BA2): the number the draft shows is the number of mails that go out, every
//! reason for "not included" has a case, and the list, the assistant and the HTTP interface tell the same.

use super::*;

fn reasons(v: &Value) -> std::collections::BTreeMap<String, u64> {
    v.as_array()
        .expect("excluded list")
        .iter()
        .map(|r| {
            assert!(r["label"].as_str().is_some_and(|l| !l.is_empty()), "{r}");
            (
                r["reason"].as_str().unwrap().to_string(),
                r["count"].as_u64().unwrap(),
            )
        })
        .collect()
}

async fn addresses(app: &App, w: &Verwalter, query: &str) -> Vec<String> {
    let (s, v) = app.v_get(w, &format!("recipients?{query}")).await;
    assert_eq!(s, 200, "{v}");
    let mut list: Vec<String> = v["empfaenger"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["email"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(v["gesamt"], list.len(), "{v}");
    list.sort();
    list
}

#[tokio::test]
async fn preview_number_is_the_number_of_mails_sent_and_each_reason_is_named() {
    let app = start().await;
    let w = app.verwalter(&["Verwaltung"]).await;
    let mut gets = vec![];
    for i in 0..3 {
        let email = unique(&format!("gets{i}"));
        app.kontakt(&email, "subscribed").await;
        gets.push(email);
    }
    gets.sort();
    let mut left_out = vec![];
    for (name, status) in [
        ("unsub", "unsubscribed"),
        ("pending", "pending"),
        ("cleaned", "cleaned"),
        ("none", "ohne"),
    ] {
        let email = unique(name);
        app.kontakt(&email, status).await;
        left_out.push(email);
    }
    left_out.sort();
    let id = app.newsletter("Vorschau");

    // The draft: the number and one line per reason.
    let (s, v) = app.v_get(&w, &format!("campaigns/{id}")).await;
    assert_eq!(s, 200, "{v}");
    assert_eq!(v["empfaenger_bei_freigabe"], 3, "{v}");
    let expected: std::collections::BTreeMap<String, u64> = [
        ("unsubscribed", 1),
        ("pending", 1),
        ("undeliverable", 1),
        ("not_subscribed", 1),
    ]
    .into_iter()
    .map(|(k, n)| (k.to_string(), n))
    .collect();
    assert_eq!(reasons(&v["excluded"]), expected, "{v}");

    // The list opens with the same people, in both parts.
    assert_eq!(
        addresses(&app, &w, &format!("campaign={id}&campaign_part=included")).await,
        gets
    );
    assert_eq!(
        addresses(&app, &w, &format!("campaign={id}&campaign_part=excluded")).await,
        left_out
    );
    let (s, v) = app
        .v_get(
            &w,
            &format!("recipients?campaign={id}&campaign_part=included"),
        )
        .await;
    assert_eq!(s, 200, "{v}");
    assert!(
        v["sentence"].as_str().unwrap().contains(&id),
        "the sentence names the draft: {v}"
    );
    // Somebody else's or a missing draft names nobody.
    let (s, _) = app.v_get(&w, "recipients?campaign=999999").await;
    assert_eq!(s, 404);

    // The assistant: same number, same reasons, the same people in the list, and a small sample.
    let mut mcp = app.mcp(&[]);
    let (err, text, data) = mcp.werkzeug("check_draft", json!({"id": id.parse::<u64>().unwrap()}));
    assert!(!err, "{text}");
    assert_eq!(data["audience"]["recipients"], 3, "{data}");
    assert_eq!(reasons(&data["audience"]["excluded"]), expected, "{data}");
    assert!(text.contains("3 "), "{text}");
    let sample: Vec<&str> = data["audience"]["sample"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e.as_str().unwrap())
        .collect();
    assert_eq!(sample.len(), 3, "{data}");
    assert!(sample.iter().all(|e| gets.iter().any(|g| g == e)), "{data}");
    for (part, want) in [("included", &gets), ("excluded", &left_out)] {
        let (err, text, data) = mcp.werkzeug(
            "contacts",
            json!({"campaign": id.parse::<u64>().unwrap(), "campaign_part": part}),
        );
        assert!(!err, "{text}");
        let mut list: Vec<String> = data["contacts"]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| c["email"].as_str().unwrap().to_string())
            .collect();
        list.sort();
        assert_eq!(&list, want, "{part}: {data}");
    }

    // Released, the mails go to exactly these people and to nobody else.
    assert_eq!(app.freigeben(&id).await, "3");
    app.warte_auf_bericht(&id, |b| b["status"] == "done").await;
    for email in &gets {
        assert_eq!(app.mails_an(email).await.len(), 1, "{email}");
    }
    for email in &left_out {
        assert_eq!(app.mails_an(email).await.len(), 0, "{email}");
    }
    // Afterwards the list shows who got the mail.
    assert_eq!(
        addresses(&app, &w, &format!("campaign={id}&campaign_part=included")).await,
        gets
    );
}

#[tokio::test]
async fn preview_with_tags_names_whoever_only_has_the_tag() {
    let app = start().await;
    let w = app.verwalter(&["Verwaltung"]).await;
    let (s, tag) = app
        .v_post(&w, "tags", json!({"name": "Kurs", "kennung": "kurs"}))
        .await;
    assert_eq!(s, 200, "{tag}");
    let tag = tag["id"].as_u64().unwrap();
    let mut gets = vec![];
    for (name, status, tagged) in [
        ("tagged", "subscribed", true),
        ("untagged", "subscribed", false),
        ("tagunsub", "unsubscribed", true),
        ("handtag", "ohne", true),
    ] {
        let email = unique(name);
        app.kontakt(&email, status).await;
        if tagged {
            sqlx::query(
                "INSERT INTO contact_tags (contact_id, tag_id, seit, herkunft) \
                 SELECT id, ?, NOW(3), 'verwaltung' FROM contacts WHERE email = ?",
            )
            .bind(tag)
            .bind(&email)
            .execute(app.store.pool())
            .await
            .unwrap();
        }
        if name == "tagged" {
            gets.push(email);
        }
    }
    let (s, v) = app
        .v_post(
            &w,
            "campaigns",
            json!({"betreff": "Kursinfo", "text": "Neue Termine.", "tags": [tag]}),
        )
        .await;
    assert_eq!(s, 200, "{v}");
    let id = v["id"].to_string();
    let (s, v) = app.v_get(&w, &format!("campaigns/{id}")).await;
    assert_eq!(s, 200, "{v}");
    assert_eq!(v["empfaenger_bei_freigabe"], 1, "{v}");
    let found = reasons(&v["excluded"]);
    // Whoever does not carry the tag is no reason: only the people who have it and still get nothing.
    assert_eq!(found.get("unsubscribed"), Some(&1), "{v}");
    assert_eq!(found.get("not_subscribed"), Some(&1), "{v}");
    assert_eq!(found.len(), 2, "{v}");
    assert_eq!(v["without_proof"], 2, "{v}");
    let hand = v["excluded"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["reason"] == "not_subscribed")
        .unwrap();
    assert!(hand["label"].as_str().unwrap().contains("Tag"), "{hand}");
    assert_eq!(
        addresses(&app, &w, &format!("campaign={id}&campaign_part=included")).await,
        gets
    );
    // The count of an unsaved choice comes from the same function.
    let (s, v) = app
        .v_get(
            &w,
            &format!("campaigns/tags?ids={tag}&match=any&versand={id}"),
        )
        .await;
    assert_eq!(s, 200, "{v}");
    assert_eq!(v["selection"]["recipients"], 1, "{v}");
    assert_eq!(reasons(&v["selection"]["excluded"]), found, "{v}");
}

#[tokio::test]
async fn nobody_reached_says_why_and_the_list_needs_the_right_to_read_people() {
    let app = start().await;
    let w = app.verwalter(&["Verwaltung"]).await;
    app.kontakt(&unique("away"), "unsubscribed").await;
    let id = app.newsletter("Leer");
    let (s, v) = app.v_get(&w, &format!("campaigns/{id}")).await;
    assert_eq!(s, 200, "{v}");
    assert_eq!(v["empfaenger_bei_freigabe"], 0, "{v}");
    assert_eq!(reasons(&v["excluded"]).get("unsubscribed"), Some(&1), "{v}");

    // Reading drafts without reading people: the number and the reasons, but no list.
    newsletter::benutzer::create_role(
        &app.store,
        "Nur Entwürfe",
        "",
        &["versand.lesen"],
        "web",
        None,
        chrono::Utc::now(),
    )
    .await
    .unwrap();
    let reader = app.verwalter(&["Nur Entwürfe"]).await;
    let (s, v) = app.v_get(&reader, &format!("campaigns/{id}")).await;
    assert_eq!(s, 200, "{v}");
    assert_eq!(reasons(&v["excluded"]).get("unsubscribed"), Some(&1), "{v}");
    let (s, _) = app
        .v_get(
            &reader,
            &format!("recipients?campaign={id}&campaign_part=excluded"),
        )
        .await;
    assert_eq!(s, 403);
}
