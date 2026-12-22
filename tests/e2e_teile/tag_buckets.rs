//! Three buckets for the tags of a draft (card 120147AB): "all of them", "at least one" and "none of them". The
//! number, the list and the mails that go out come from the same rule.

use super::*;

async fn new_tag(app: &App, w: &Verwalter, name: &str) -> u64 {
    let (s, v) = app
        .v_post(
            w,
            "tags",
            json!({"name": name, "kennung": name.to_lowercase()}),
        )
        .await;
    assert_eq!(s, 200, "{v}");
    v["id"].as_u64().unwrap()
}

async fn person(app: &App, name: &str, status: &str, tags: &[u64]) -> String {
    let email = unique(name);
    app.kontakt(&email, status).await;
    for tag in tags {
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
    email
}

async fn listed(app: &App, w: &Verwalter, id: &str, part: &str) -> Vec<String> {
    let (s, v) = app
        .v_get(w, &format!("recipients?campaign={id}&campaign_part={part}"))
        .await;
    assert_eq!(s, 200, "{v}");
    let mut list: Vec<String> = v["empfaenger"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["email"].as_str().unwrap().to_string())
        .collect();
    list.sort();
    list
}

fn names(v: &Value) -> Vec<String> {
    let mut names: Vec<String> = v
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["name"].as_str().unwrap().to_string())
        .collect();
    names.sort();
    names
}

#[tokio::test]
async fn a_and_b_or_c_without_d_reaches_exactly_the_expected_addresses() {
    let app = start().await;
    let w = app.verwalter(&["Verwaltung"]).await;
    let (a, b, c, d) = (
        new_tag(&app, &w, "Alpha").await,
        new_tag(&app, &w, "Beta").await,
        new_tag(&app, &w, "Gamma").await,
        new_tag(&app, &w, "Delta").await,
    );
    let mut gets = vec![
        person(&app, "ab", "subscribed", &[a, b]).await,
        person(&app, "ac", "subscribed", &[a, c]).await,
        person(&app, "abc", "subscribed", &[a, b, c]).await,
    ];
    gets.sort();
    // Each of these misses one condition.
    let with_d = person(&app, "abd", "subscribed", &[a, b, d]).await;
    let without_a = person(&app, "bc", "subscribed", &[b, c]).await;
    let only_a = person(&app, "a", "subscribed", &[a]).await;
    let gone = person(&app, "abgone", "unsubscribed", &[a, b]).await;

    let (s, v) = app
        .v_post(
            &w,
            "campaigns",
            json!({"betreff": "Drei Fächer", "text": "Guten Tag.", "tags_all": [a],
                   "tags_any": [b, c], "tags_none": [d]}),
        )
        .await;
    assert_eq!(s, 200, "{v}");
    let id = v["id"].to_string();

    // The draft names the buckets and the number.
    let (s, v) = app.v_get(&w, &format!("campaigns/{id}")).await;
    assert_eq!(s, 200, "{v}");
    assert_eq!(names(&v["versand"]["buckets"]["all"]), ["Alpha"], "{v}");
    assert_eq!(
        names(&v["versand"]["buckets"]["any"]),
        ["Beta", "Gamma"],
        "{v}"
    );
    assert_eq!(names(&v["versand"]["buckets"]["none"]), ["Delta"], "{v}");
    assert_eq!(v["empfaenger_bei_freigabe"], 3, "{v}");
    // Whoever has the tags but is not subscribed is named; whoever has the excluded tag is not part of the choice.
    let left = v["excluded"].as_array().unwrap();
    assert_eq!(left.len(), 1, "{v}");
    assert_eq!(left[0]["reason"], "unsubscribed", "{v}");

    // The number of an unsaved choice comes from the same rule.
    let (s, v) = app
        .v_get(
            &w,
            &format!("campaigns/tags?all={a}&any={b},{c}&none={d}&versand={id}"),
        )
        .await;
    assert_eq!(s, 200, "{v}");
    assert_eq!(v["selection"]["recipients"], 3, "{v}");

    // The list and the preview agree.
    assert_eq!(listed(&app, &w, &id, "included").await, gets);
    assert_eq!(
        listed(&app, &w, &id, "excluded").await,
        std::slice::from_ref(&gone)
    );

    // The mails go to exactly these people.
    assert_eq!(app.freigeben(&id).await, "3");
    app.warte_auf_bericht(&id, |b| b["status"] == "done").await;
    for email in &gets {
        assert_eq!(app.mails_an(email).await.len(), 1, "{email}");
    }
    for email in [&with_d, &without_a, &only_a, &gone] {
        assert_eq!(app.mails_an(email).await.len(), 0, "{email}");
    }
}

#[tokio::test]
async fn only_a_none_bucket_means_all_subscribers_without_that_tag() {
    let app = start().await;
    let w = app.verwalter(&["Verwaltung"]).await;
    let d = new_tag(&app, &w, "Delta").await;
    let keeps = person(&app, "plain", "subscribed", &[]).await;
    let _with = person(&app, "tagged", "subscribed", &[d]).await;
    let (s, v) = app
        .v_post(
            &w,
            "campaigns",
            json!({"betreff": "Ohne D", "text": "Guten Tag.", "tags_none": [d]}),
        )
        .await;
    assert_eq!(s, 200, "{v}");
    let id = v["id"].to_string();
    let (s, v) = app.v_get(&w, &format!("campaigns/{id}")).await;
    assert_eq!(s, 200, "{v}");
    assert_eq!(v["empfaenger_bei_freigabe"], 1, "{v}");
    assert_eq!(listed(&app, &w, &id, "included").await, [keeps]);
}

#[tokio::test]
async fn old_drafts_with_and_or_keep_their_addresses_and_the_old_fields_still_work() {
    let app = start().await;
    let w = app.verwalter(&["Verwaltung"]).await;
    let (a, b) = (
        new_tag(&app, &w, "Alpha").await,
        new_tag(&app, &w, "Beta").await,
    );
    let both = person(&app, "both", "subscribed", &[a, b]).await;
    let one = person(&app, "one", "subscribed", &[a]).await;
    for (word, expected, bucket) in [
        ("all", vec![both.clone()], "all"),
        ("any", vec![both.clone(), one.clone()], "any"),
    ] {
        let (s, v) = app
            .v_post(
                &w,
                "campaigns",
                json!({"betreff": format!("Alt {word}"), "text": "Guten Tag.",
                       "tags": [a, b], "tag_match": word}),
            )
            .await;
        assert_eq!(s, 200, "{v}");
        let id = v["id"].to_string();
        let (s, v) = app.v_get(&w, &format!("campaigns/{id}")).await;
        assert_eq!(s, 200, "{v}");
        assert_eq!(v["versand"]["tag_match"], word, "{v}");
        assert_eq!(
            names(&v["versand"]["buckets"][bucket]),
            ["Alpha", "Beta"],
            "{v}"
        );
        let mut expected = expected;
        expected.sort();
        assert_eq!(listed(&app, &w, &id, "included").await, expected, "{word}");
    }
    // One tag in the old form is "at least one".
    let (s, v) = app
        .v_post(
            &w,
            "campaigns",
            json!({"betreff": "Alt eins", "text": "Guten Tag.", "tags": [a]}),
        )
        .await;
    assert_eq!(s, 200, "{v}");
    let id = v["id"].to_string();
    let (_, v) = app.v_get(&w, &format!("campaigns/{id}")).await;
    assert_eq!(names(&v["versand"]["buckets"]["any"]), ["Alpha"], "{v}");
}

#[tokio::test]
async fn the_assistant_takes_the_three_buckets_by_name() {
    let app = start().await;
    let w = app.verwalter(&["Verwaltung"]).await;
    let (a, b, d) = (
        new_tag(&app, &w, "Alpha").await,
        new_tag(&app, &w, "Beta").await,
        new_tag(&app, &w, "Delta").await,
    );
    let _hit = person(&app, "hit", "subscribed", &[a, b]).await;
    let _miss = person(&app, "miss", "subscribed", &[a, b, d]).await;
    let mut mcp = app.mcp(&[]);
    let (err, text, data) = mcp.werkzeug(
        "entwurf_speichern",
        json!({"betreff": "Per Assistent", "text": "Guten Tag.\n\nNeues.\n",
               "tags_all": ["Alpha"], "tags_any": ["Beta"], "tags_none": ["Delta"]}),
    );
    assert!(!err, "{text}");
    assert_eq!(data["tags_all"], json!(["Alpha"]), "{data}");
    assert_eq!(data["tags_any"], json!(["Beta"]), "{data}");
    assert_eq!(data["tags_none"], json!(["Delta"]), "{data}");
    let id = data["id"].as_u64().unwrap();
    let (err, text, data) = mcp.werkzeug("check_draft", json!({"id": id}));
    assert!(!err, "{text}");
    assert_eq!(data["audience"]["recipients"], 1, "{data}");
    assert!(
        text.contains("ohne"),
        "the sentence names the excluded tag: {text}"
    );
    // A tag that does not exist is refused by name.
    let (err, text, _) = mcp.werkzeug(
        "entwurf_speichern",
        json!({"betreff": "Falsch", "text": "Guten Tag.", "tags_none": ["Gibtesnicht"]}),
    );
    assert!(err && text.contains("Gibtesnicht"), "{text}");
}
