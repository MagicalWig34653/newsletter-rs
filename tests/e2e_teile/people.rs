//! Every person can be edited on their page in every state (card 325F6B9C), against the running program:
//! create, put into the state, then change name, address and groups and sign out everywhere.

use super::*;

impl App {
    /// A person of the first customer in the group "Adresspflege".
    async fn member(&self, name: &str) -> (u64, String) {
        let email = unique("person");
        let (id, _) = newsletter::benutzer::anlegen(
            &self.store,
            &email,
            name,
            &["Adresspflege"],
            None,
            newsletter::benutzer::einladung_ttl(),
            chrono::Utc::now(),
        )
        .await
        .unwrap();
        (id, email)
    }

    async fn count(&self, sql: &str, id: u64) -> i64 {
        sqlx::query_scalar(sqlx::AssertSqlSafe(sql.to_string()))
            .bind(id)
            .fetch_one(self.store.pool())
            .await
            .unwrap()
    }

    pub(super) async fn exec(&self, sql: &str, id: u64) {
        sqlx::query(sqlx::AssertSqlSafe(sql.to_string()))
            .bind(id)
            .execute(self.store.pool())
            .await
            .unwrap();
    }

    /// A browser session, a remembered device and a connected assistant.
    async fn sign_in_somewhere(&self, id: u64) {
        newsletter::benutzer::sitzung_anlegen(&self.store, id, "192.0.2.7", chrono::Utc::now())
            .await
            .unwrap();
        self.exec(
            "INSERT INTO geraete (user_id, token_hash, art, merken, created_at, last_used_at, expires_at) \
             VALUES (?, SHA2(UUID(), 256), 'Mac', 1, NOW(3), NOW(3), NOW(3) + INTERVAL 30 DAY)",
            id,
        )
        .await;
        sqlx::query(
            "INSERT IGNORE INTO oauth_clients (id, name, redirect_uris, created_at) \
             VALUES ('assistant-test', 'Beispiel-Assistent', '[]', NOW(3))",
        )
        .execute(self.store.pool())
        .await
        .unwrap();
        self.exec(
            "INSERT INTO oauth_tokens (token_hash, kind, family_id, client_id, user_id, resource, scope, created_at, \
             expires_at) VALUES (SHA2(UUID(), 256), 'refresh', UUID(), 'assistant-test', ?, 'x', 'newsletter', \
             NOW(3), NOW(3) + INTERVAL 30 DAY)",
            id,
        )
        .await;
    }

    async fn signed_in_places(&self, id: u64) -> i64 {
        self.count("SELECT COUNT(*) FROM sessions WHERE user_id = ?", id)
            .await
            + self
                .count("SELECT COUNT(*) FROM geraete WHERE user_id = ?", id)
                .await
            + self
                .count(
                    "SELECT COUNT(*) FROM oauth_tokens WHERE user_id = ? AND revoked_at IS NULL",
                    id,
                )
                .await
    }

    pub(super) async fn ok_post(&self, w: &Verwalter, path: &str, body: Value) -> Value {
        let (s, v) = self.v_post(w, path, body).await;
        assert_eq!(s, 200, "{path}: {v}");
        v
    }

    /// Who manages all customers, as after setting up the server.
    pub(super) async fn chef(&self) -> Verwalter {
        let chef = self.verwalter(&["Verwaltung"]).await;
        let manages_all: bool = sqlx::query_scalar("SELECT superadmin FROM users WHERE email = ?")
            .bind(&chef.email)
            .fetch_one(self.store.pool())
            .await
            .unwrap();
        assert!(manages_all);
        chef
    }

    async fn page(&self, w: &Verwalter, id: u64) -> Value {
        let (s, v) = self.v_get(w, &format!("people/{id}")).await;
        assert_eq!(s, 200, "{v}");
        v
    }
}

/// Change everything about the person and check that the page shows it.
async fn edit_everything(app: &App, chef: &Verwalter, id: u64, state: &str) {
    let new_name = format!("Neuer Name {state}");
    app.ok_post(
        chef,
        &format!("people/{id}/name"),
        json!({"name": new_name}),
    )
    .await;
    let new_email = unique("neu");
    app.ok_post(
        chef,
        &format!("people/{id}/email"),
        json!({"email": new_email}),
    )
    .await;
    app.ok_post(
        chef,
        &format!("people/{id}/customers"),
        json!({"action": "groups", "customer": 1, "groups": ["Verwaltung"]}),
    )
    .await;
    app.sign_in_somewhere(id).await;
    assert!(app.signed_in_places(id).await >= 3, "{state}");
    app.ok_post(chef, &format!("people/{id}/sign-out"), json!({}))
        .await;
    assert_eq!(app.signed_in_places(id).await, 0, "{state}");

    let page = app.page(chef, id).await;
    assert_eq!(page["person"]["name"], new_name.as_str(), "{state}: {page}");
    assert_eq!(
        page["person"]["email"],
        new_email.as_str(),
        "{state}: {page}"
    );
    let groups = page["person"]["customers"][0]["selected"].clone();
    assert_eq!(groups, json!(["Verwaltung"]), "{state}: {page}");
    assert_eq!(page["devices"]["sessions"], json!([]), "{state}: {page}");
    assert_eq!(page["devices"]["assistants"], json!([]), "{state}: {page}");
    let actions: Vec<&str> = page["activity"]
        .as_array()
        .unwrap_or_else(|| panic!("{page}"))
        .iter()
        .filter_map(|a| a["action"].as_str())
        .collect();
    for action in ["user.rename", "user.email", "user.sign_out"] {
        assert!(actions.contains(&action), "{state}: {actions:?}");
    }
}

#[tokio::test]
async fn people_active_person_can_be_edited() {
    let app = start().await;
    let chef = app.chef().await;
    let (id, old) = app.member("Mia Muster").await;
    app.exec(
        "UPDATE users SET passwort_hash = 'x' WHERE id = ?", // set up
        id,
    )
    .await;
    let page = app.page(&chef, id).await;
    assert_eq!(page["person"]["set_up"], true, "{page}");
    assert_eq!(page["person"]["blocked"], false, "{page}");
    assert_eq!(page["sign_in"]["password"], true, "{page}");
    edit_everything(&app, &chef, id, "aktiv").await;
    // Who had set up a sign-in hears about the new address at the old one.
    let notice = app
        .mail_id(&old, "Ihre Anmelde-Adresse wurde geändert")
        .await;
    assert!(app.mail_text(&notice).await.contains("neu"), "{old}");
}

#[tokio::test]
async fn people_invited_person_can_be_edited() {
    let app = start().await;
    let chef = app.chef().await;
    let (id, _) = app.member("Mia Muster").await;
    let page = app.page(&chef, id).await;
    assert_eq!(page["person"]["set_up"], false, "{page}");
    assert!(page["sign_in"]["invitation_until"].is_string(), "{page}");
    edit_everything(&app, &chef, id, "eingeladen").await;
    // The invitation went to the old address and no longer counts; a new one goes to the new address.
    let page = app.page(&chef, id).await;
    assert_eq!(page["sign_in"]["invitation_until"], Value::Null, "{page}");
    app.ok_post(&chef, &format!("benutzer/{id}/link"), json!({}))
        .await;
    let email = page["person"]["email"].as_str().unwrap();
    app.mail_id(email, "Ihr Zugang zur Newsletter-Verwaltung")
        .await;
}

#[tokio::test]
async fn people_blocked_person_can_be_edited() {
    let app = start().await;
    let chef = app.chef().await;
    let (id, _) = app.member("Mia Muster").await;
    app.ok_post(&chef, &format!("benutzer/{id}/sperren"), json!({}))
        .await;
    edit_everything(&app, &chef, id, "gesperrt").await;
    let page = app.page(&chef, id).await;
    assert_eq!(
        page["person"]["blocked"], true,
        "editing does not unlock: {page}"
    );
    app.ok_post(&chef, &format!("benutzer/{id}/entsperren"), json!({}))
        .await;
    assert_eq!(app.page(&chef, id).await["person"]["blocked"], false);
}

#[tokio::test]
async fn people_removed_person_can_be_edited() {
    let app = start().await;
    let chef = app.chef().await;
    let (id, _) = app.member("Mia Muster").await;
    app.ok_post(&chef, &format!("benutzer/{id}/remove"), json!({}))
        .await;
    let page = app.page(&chef, id).await;
    assert_eq!(page["person"]["removed"], true, "{page}");
    edit_everything(&app, &chef, id, "entfernt").await;
    assert_eq!(app.page(&chef, id).await["person"]["removed"], true);
}

/// The assistant reads the page and changes the same things; sensitive changes need the confirmation code.
#[tokio::test]
async fn people_assistant_edits_a_blocked_person() {
    let app = start().await;
    let chef = app.chef().await;
    let (id, email) = app.member("Mia Muster").await;
    app.ok_post(&chef, &format!("benutzer/{id}/sperren"), json!({}))
        .await;
    app.sign_in_somewhere(id).await;
    let mut mcp = app.mcp(&[]);

    let (err, text, d) = mcp.werkzeug("person", json!({"email": email}));
    assert!(!err && d["person"]["blocked"] == true, "{text}");

    let new_email = unique("assistant");
    let mut args = json!({"email": email, "name": "Mia Neu", "new_email": new_email});
    let (err, text, d) = mcp.werkzeug("person_edit", args.clone());
    assert!(!err && d["changed"] == false, "{text}");
    assert_eq!(
        app.page(&chef, id).await["person"]["name"],
        "Mia Muster",
        "preview only"
    );
    args["confirmation_code"] = d["confirmation_code"].clone();
    let (err, text, d) = mcp.werkzeug("person_edit", args);
    assert!(!err && d["changed"] == true, "{text}");

    let (err, text, _) = mcp.werkzeug(
        "person_access",
        json!({"email": new_email, "action": "sign_out_everywhere"}),
    );
    assert!(!err, "{text}");
    assert_eq!(app.signed_in_places(id).await, 0);
    let page = app.page(&chef, id).await;
    assert_eq!(page["person"]["name"], "Mia Neu", "{page}");
    assert_eq!(page["person"]["email"], new_email.as_str(), "{page}");
}

/// The history keeps more than the newest few entries, and each says at which customer and what changed.
#[tokio::test]
async fn people_history_names_customer_and_content() {
    let app = start().await;
    let chef = app.chef().await;
    let (id, _) = app.member("Mia Muster").await;
    app.ok_post(
        &chef,
        &format!("people/{id}/customers"),
        json!({"action": "groups", "customer": 1, "groups": ["Verwaltung"]}),
    )
    .await;
    for n in 1..=6 {
        let body = json!({"name": format!("Mia {n}")});
        app.ok_post(&chef, &format!("people/{id}/name"), body).await;
    }
    let page = app.page(&chef, id).await;
    let entries = page["activity"]
        .as_array()
        .unwrap_or_else(|| panic!("{page}"));
    assert!(entries.len() >= 8, "older entries gone: {page}");
    let groups = entries
        .iter()
        .find(|a| a["action"] == "benutzer.gruppen")
        .unwrap_or_else(|| panic!("{page}"));
    assert_eq!(groups["details"], "Gruppen: Verwaltung", "{page}");
    assert_eq!(groups["customer"], page["customers"][0]["name"], "{page}");
}
