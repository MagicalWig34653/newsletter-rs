//! Statistics level per person (card 52DE217A), against the running program: "simple" gets the few numbers, the
//! detailed ones (course over time, days, reasons) only with "detailed", for the assistant and on the server.

use super::*;

fn days_of_ways(v: &Value) -> Vec<usize> {
    v["ways"]
        .as_array()
        .unwrap_or_else(|| panic!("no ways: {v}"))
        .iter()
        .map(|w| w["days"].as_array().unwrap().len())
        .collect()
}

#[tokio::test]
async fn detailed_statistics_only_for_people_with_that_level() {
    let app = start_with(None, None, &[("NEWSLETTER_MCP_HTTP", "an")]).await;
    let chef = app.chef().await;
    let chef_assistant = app.assistant_token(&chef.email).await;
    for i in 0..3 {
        app.kontakt(&unique(&format!("leser{i}")), "subscribed")
            .await;
    }

    // Set up on the server: everything, as before.
    let (error, text, data) = app.tool(&chef_assistant, "overview", json!({})).await;
    assert!(!error, "{text}");
    assert!(data["series"]["subscribers"].is_array(), "{data}");

    // A new person starts with the simple statistics.
    let newsletter: String = sqlx::query_scalar("SELECT name FROM mandanten WHERE id = 1")
        .fetch_one(app.store.pool())
        .await
        .unwrap();
    let email = unique("praxis");
    let (error, text, _) = app
        .tool(
            &chef_assistant,
            "person_create",
            json!({"email": email, "name": "Paula Praxis", "newsletter": newsletter,
                   "roles": ["Verwaltung"], "send_invitation": false}),
        )
        .await;
    assert!(!error, "{text}");
    let (error, text, person) = app
        .tool(&chef_assistant, "person", json!({"email": email}))
        .await;
    assert!(!error, "{text}");
    assert_eq!(person["person"]["statistics_level"], "simple", "{person}");
    assert!(text.contains("Statistiken: Einfach"), "{text}");
    let id = person["person"]["id"].as_u64().unwrap();
    let assistant = app.assistant_token(&email).await;
    let (token, csrf) =
        newsletter::benutzer::sitzung_anlegen(&app.store, id, "127.0.0.1", chrono::Utc::now())
            .await
            .unwrap();
    let paula = Verwalter {
        email: email.clone(),
        token,
        csrf,
    };

    // Simple: the numbers in sentences, no course over time, also when a longer range is asked for.
    for range in ["30d", "12m", "all"] {
        let (error, text, data) = app
            .tool(&assistant, "overview", json!({"range": range}))
            .await;
        assert!(!error, "{text}");
        assert!(text.contains("3 angemeldet"), "{text}");
        assert!(text.contains("Neue Anmeldungen: 3"), "{text}");
        assert!(!text.contains(" bis "), "no course over time: {text}");
        assert_eq!(data["level"], "simple", "{data}");
        assert_eq!(data["totals"]["signups"], 3, "{data}");
        assert_eq!(data["counts"]["subscribed"], 3, "{data}");
        assert!(data.get("series").is_none(), "{data}");
    }

    // Signup protection: state and totals, no days and no reasons.
    let (error, text, data) = app.tool(&assistant, "signup_protection", json!({})).await;
    assert!(!error, "{text}");
    assert!(days_of_ways(&data).iter().all(|n| *n == 0), "{data}");
    assert!(
        data["ways"]
            .as_array()
            .unwrap()
            .iter()
            .all(|w| w["reasons"] == json!([])),
        "{data}"
    );

    // The same on the server, without the assistant.
    let (status, answer) = app.v_get(&paula, "overview/series?range=12m").await;
    assert_eq!(status, 403, "{answer}");
    assert!(!answer.to_string().contains("subscribers"), "{answer}");
    let (status, data) = app.v_get(&paula, "signup-protection").await;
    assert_eq!(status, 200, "{data}");
    assert!(days_of_ways(&data).iter().all(|n| *n == 0), "{data}");
    let (status, answer) = app.v_get(&paula, "overview").await;
    assert_eq!(status, 200, "warnings and numbers stay: {answer}");

    // Nobody gives it to themselves.
    let (error, text, _) = app
        .tool(
            &assistant,
            "person_edit",
            json!({"email": email, "statistics_level": "detailed"}),
        )
        .await;
    assert!(error, "{text}");
    let path = format!("people/{id}/statistics-level");
    let (status, answer) = app
        .v_post(&paula, &path, json!({"level": "detailed"}))
        .await;
    assert_ne!(status, 200, "{answer}");
    let (error, _, data) = app.tool(&assistant, "overview", json!({})).await;
    assert!(!error);
    assert_eq!(data["level"], "simple", "{data}");

    // Who manages people sets it; it counts at once, for the same connected assistant.
    let (error, text, _) = app
        .tool(
            &chef_assistant,
            "person_edit",
            json!({"email": email, "statistics_level": "everything"}),
        )
        .await;
    assert!(error, "{text}");
    let (error, text, _) = app
        .tool(
            &chef_assistant,
            "person_edit",
            json!({"email": email, "statistics_level": "detailed"}),
        )
        .await;
    assert!(!error, "{text}");
    assert!(text.contains("Einfach und ausführlich"), "{text}");
    let (error, text, data) = app.tool(&assistant, "overview", json!({})).await;
    assert!(!error, "{text}");
    assert_eq!(data["level"], "detailed", "{data}");
    assert!(data["series"]["subscribers"].is_array(), "{data}");
    let (_, _, data) = app.tool(&assistant, "signup_protection", json!({})).await;
    assert!(days_of_ways(&data).iter().all(|n| *n == 30), "{data}");
    let (status, series) = app.v_get(&paula, "overview/series").await;
    assert_eq!(status, 200, "{series}");
    assert!(series["subscribers"].is_array(), "{series}");

    // And back, on the server.
    let (status, answer) = app.v_post(&chef, &path, json!({"level": "simple"})).await;
    assert_eq!(status, 200, "{answer}");
    let (status, _) = app.v_get(&paula, "overview/series").await;
    assert_eq!(status, 403);
    let (_, log) = app.v_get(&chef, "audit-log").await;
    assert!(log.to_string().contains("Statistiken geändert"), "{log}");
}
