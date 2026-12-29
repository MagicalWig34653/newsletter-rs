//! Roles and access per newsletter (card D3818C8E), against the running program: a database of the previous version
//! is updated with `newsletter migrate`, then every person signs in and the rights the program grants over HTTP are
//! compared with what the old tables granted.

use super::*;
use crate::old_access::{OLD, rights_before};
use std::collections::BTreeSet;

struct Session {
    token: String,
    csrf: String,
}

async fn sign_in(app: &App, user: u64) -> Session {
    let (token, csrf) =
        newsletter::benutzer::sitzung_anlegen(&app.store, user, "127.0.0.1", chrono::Utc::now())
            .await
            .unwrap();
    Session { token, csrf }
}

/// The session as the administration page gets it, for one newsletter or the first one the person has.
async fn session_of(app: &App, s: &Session, newsletter: Option<u64>) -> (u16, Value) {
    let mut request = app
        .http
        .get(format!("{}/admin/api/session", app.base))
        .header("cookie", format!("nl_verwaltung={}", s.token));
    if let Some(n) = newsletter {
        request = request.header("x-mandant", n.to_string());
    }
    let r = request.send().await.unwrap();
    (r.status().as_u16(), r.json().await.unwrap_or(Value::Null))
}

fn visible(session: &Value) -> BTreeSet<u64> {
    session["mandanten"]
        .as_array()
        .expect("mandanten")
        .iter()
        .map(|m| m["id"].as_u64().unwrap())
        .collect()
}

fn rights(session: &Value) -> BTreeSet<String> {
    session["rechte"]
        .as_array()
        .expect("rechte")
        .iter()
        .map(|r| r.as_str().unwrap().to_string())
        .collect()
}

#[tokio::test]
async fn y_update_keeps_every_persons_rights_and_hides_other_newsletters() {
    let url = testdb::fresh_url().await;
    let old = sqlx::MySqlPool::connect(&url).await.unwrap();
    sqlx::migrate!("./migrations")
        .run_to(70, &old)
        .await
        .unwrap();
    sqlx::raw_sql(OLD).execute(&old).await.unwrap();
    sqlx::query("UPDATE users SET disabled_at = NULL")
        .execute(&old)
        .await
        .unwrap();
    let before = rights_before(&old).await;

    let out = program(&url, "http://127.0.0.1")
        .arg("migrate")
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let app = start_with(Some(url), None, &[]).await;

    let users: Vec<u64> = sqlx::query_scalar("SELECT id FROM users ORDER BY id")
        .fetch_all(&old)
        .await
        .unwrap();
    let mut compared = 0;
    for &user in &users {
        let s = sign_in(&app, user).await;
        let (status, first) = session_of(&app, &s, None).await;
        assert_eq!(status, 200, "person {user}: {first}");
        let expected: BTreeSet<u64> = before
            .keys()
            .filter(|(u, _)| *u == user)
            .map(|(_, n)| *n)
            .collect();
        assert_eq!(visible(&first), expected, "newsletters of person {user}");
        for n in 1..=3 {
            let (status, session) = session_of(&app, &s, Some(n)).await;
            match before.get(&(user, n)) {
                Some(old_rights) => {
                    assert_eq!(status, 200, "person {user}, newsletter {n}: {session}");
                    assert_eq!(
                        &rights(&session),
                        old_rights,
                        "person {user}, newsletter {n}"
                    );
                    compared += 1;
                }
                None => assert_eq!(status, 403, "person {user} must not see newsletter {n}"),
            }
        }
    }
    // The superadmin at all three, the others at one or two; the person without a role sees nothing.
    assert_eq!(compared, before.len());
    assert!(before.len() >= 8, "{before:?}");
    assert!(!before.keys().any(|(u, _)| *u == 5), "{before:?}");

    // The operator grants Noah a role at the first newsletter: it appears, with the rights of that role only,
    // and is gone again as soon as the access is removed. Noah stays signed in throughout.
    let operator = sign_in(&app, 1).await;
    let operator = Verwalter {
        email: String::new(),
        token: operator.token,
        csrf: operator.csrf,
    };
    let noah = sign_in(&app, 3).await;
    assert_eq!(session_of(&app, &noah, Some(1)).await.0, 403);
    let (status, body) = app
        .v_post(
            &operator,
            "people/3/customers",
            json!({"action": "add", "customer": 1, "roles": ["Adresspflege"]}),
        )
        .await;
    assert_eq!(status, 200, "{body}");
    let (status, session) = session_of(&app, &noah, Some(1)).await;
    assert_eq!(status, 200, "{session}");
    assert_eq!(visible(&session), BTreeSet::from([1, 3]));
    assert_eq!(
        &rights(&session),
        &before[&(2, 1)],
        "the role Mia holds there"
    );
    let (status, body) = app
        .v_post(
            &operator,
            "people/3/customers",
            json!({"action": "remove", "customer": 1}),
        )
        .await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(session_of(&app, &noah, Some(1)).await.0, 403);
    assert_eq!(
        visible(&session_of(&app, &noah, None).await.1),
        BTreeSet::from([3])
    );
}

/// A role for a newsletter group covers every newsletter in it, also one added later, ends at once when taken away,
/// and deleting the group names who loses access. Only the operator grants it.
#[tokio::test]
async fn y_a_group_role_covers_every_newsletter_of_the_group() {
    let app = start().await;
    let chef = app.verwalter(&["Verwaltung"]).await;
    let pool = app.store.pool();
    sqlx::query("UPDATE users SET superadmin = 1 WHERE email = ?")
        .bind(&chef.email)
        .execute(pool)
        .await
        .unwrap();
    let ok = async |w: &Verwalter, path: &str, body: Value| -> Value {
        let (status, v) = app.v_post(w, path, body).await;
        assert_eq!(status, 200, "{path}: {v}");
        v
    };
    let group = ok(&chef, "newsletter-groups", json!({"name": "Vereine"})).await["id"]
        .as_u64()
        .unwrap();
    let north = ok(&chef, "customers", json!({"name": "Verein Nord"})).await["id"]
        .as_u64()
        .unwrap();
    sqlx::query("UPDATE mandanten SET newsletter_group_id = ? WHERE id = ?")
        .bind(group)
        .bind(north)
        .execute(pool)
        .await
        .unwrap();
    let person = app.verwalter(&["Adresspflege"]).await;
    let id: u64 = sqlx::query_scalar("SELECT id FROM users WHERE email = ?")
        .bind(&person.email)
        .fetch_one(pool)
        .await
        .unwrap();
    let names = async || -> Vec<String> {
        let (status, v) = app.v_get(&person, "session").await;
        assert_eq!(status, 200, "{v}");
        v["mandanten"]
            .as_array()
            .unwrap()
            .iter()
            .map(|m| m["name"].as_str().unwrap().to_string())
            .collect()
    };
    assert_eq!(names().await, ["Standard"]);

    let path = format!("people/{id}/customers");
    let grant = json!({"action": "group_roles", "group": group, "roles": ["Adresspflege"]});
    let (status, v) = app.v_post(&person, &path, grant.clone()).await;
    assert_eq!(status, 403, "only the operator: {v}");
    ok(&chef, &path, grant).await;
    assert_eq!(names().await, ["Standard", "Verein Nord"]);
    let (_, page) = app.v_get(&chef, &format!("people/{id}")).await;
    assert_eq!(page["groups"][0]["name"], "Vereine", "{page}");
    assert_eq!(
        page["groups"][0]["selected"],
        json!(["Adresspflege"]),
        "{page}"
    );
    assert_eq!(page["groups"][0]["newsletters"], json!(["Verein Nord"]));
    // The entry is about the group, so it names no single newsletter.
    assert_eq!(page["activity"][0]["customer"], Value::Null, "{page}");

    // A newsletter added to the group later is covered.
    let south = ok(&chef, "customers", json!({"name": "Verein Süd"})).await["id"]
        .as_u64()
        .unwrap();
    sqlx::query("UPDATE mandanten SET newsletter_group_id = ? WHERE id = ?")
        .bind(group)
        .bind(south)
        .execute(pool)
        .await
        .unwrap();
    assert_eq!(names().await, ["Standard", "Verein Nord", "Verein Süd"]);

    // Taken away: gone at once. Then granted again through the assistant, only after a yes.
    ok(
        &chef,
        &path,
        json!({"action": "group_roles", "group": group, "roles": []}),
    )
    .await;
    assert_eq!(names().await, ["Standard"]);
    let mut mcp = app.mcp(&[]);
    // A person listed without any role reads as such, not as empty brackets.
    sqlx::query("INSERT INTO mandant_mitglieder (mandant_id, user_id) VALUES (?, ?)")
        .bind(south)
        .bind(id)
        .execute(pool)
        .await
        .unwrap();
    sqlx::query("UPDATE mandanten SET newsletter_group_id = NULL WHERE id = ?")
        .bind(south)
        .execute(pool)
        .await
        .unwrap();
    let (_, text, _) = mcp.werkzeug("people", json!({}));
    assert!(text.contains("Verein Süd [keine Rolle]"), "{text}");
    sqlx::query("DELETE FROM mandant_mitglieder WHERE mandant_id = ? AND user_id = ?")
        .bind(south)
        .bind(id)
        .execute(pool)
        .await
        .unwrap();
    sqlx::query("UPDATE mandanten SET newsletter_group_id = ? WHERE id = ?")
        .bind(group)
        .bind(south)
        .execute(pool)
        .await
        .unwrap();
    let (err, text, _) = mcp.werkzeug(
        "person_newsletters",
        json!({"email": person.email, "action": "group_roles", "group": "Vereine", "roles": ["Adresspflege"]}),
    );
    assert!(!err, "{text}");
    assert_eq!(names().await, ["Standard", "Verein Nord", "Verein Süd"]);

    // Deleting the group ends the access; who loses it is named before.
    let (_, list) = app.v_get(&chef, "newsletter-groups").await;
    assert_eq!(list["groups"][0]["people"], json!(["Leitung"]), "{list}");
    let (err, text, d) = mcp.werkzeug("newsletter_group_delete", json!({"group": "Vereine"}));
    assert!(!err && text.contains("Leitung"), "{text}");
    let (err, text, _) = mcp.werkzeug(
        "newsletter_group_delete",
        json!({"group": "Vereine", "confirmation_code": d["confirmation_code"].clone()}),
    );
    assert!(!err, "{text}");
    assert_eq!(names().await, ["Standard"]);
}

/// Removed from a newsletter and then from the group too: the person stays gone after the program's next start, which
/// runs `migrate`, also when that start is the update from an older version (card 5B6CE6C3).
#[tokio::test]
async fn y_a_person_without_access_stays_removed_after_a_restart() {
    let url = testdb::fresh_url().await;
    let app = start_with(Some(url.clone()), None, &[]).await;
    let chef = app.verwalter(&["Verwaltung"]).await;
    let ok = async |path: &str, body: Value| -> Value {
        let (status, v) = app.v_post(&chef, path, body).await;
        assert_eq!(status, 200, "{path}: {v}");
        v
    };
    let group = ok("newsletter-groups", json!({"name": "Vereine"})).await["id"]
        .as_u64()
        .unwrap();
    let north = ok("customers", json!({"name": "Verein Nord"})).await["id"]
        .as_u64()
        .unwrap();
    sqlx::query("UPDATE mandanten SET newsletter_group_id = ? WHERE id = ?")
        .bind(group)
        .bind(north)
        .execute(app.store.pool())
        .await
        .unwrap();
    let person = app.verwalter(&["Adresspflege"]).await;
    let id: u64 = sqlx::query_scalar("SELECT id FROM users WHERE email = ?")
        .bind(&person.email)
        .fetch_one(app.store.pool())
        .await
        .unwrap();
    let path = format!("people/{id}/customers");
    let through_group =
        |roles: &[&str]| json!({"action": "group_roles", "group": group, "roles": roles});
    ok(&path, through_group(&["Adresspflege"])).await;
    ok(&path, json!({"action": "remove", "customer": 1})).await;
    ok(&path, through_group(&[])).await;

    // As after an update from a version without the marker (migration 0092 leaves 0 for people without access).
    sqlx::query("UPDATE users SET placed = 0 WHERE id = ?")
        .bind(id)
        .execute(app.store.pool())
        .await
        .unwrap();

    let access = async || app.v_get(&chef, &format!("people/{id}")).await.1["customers"].clone();
    let before = access().await;
    let out = program(&url, "http://127.0.0.1")
        .arg("migrate")
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(access().await, before);
}

/// A person with a role at one newsletter only, against the running program: the administration and the assistant
/// show and change that newsletter and nothing of the other one (card DD214C80).
#[tokio::test]
async fn a_role_at_one_newsletter_sees_and_changes_only_it_in_administration_and_assistant() {
    let app = start_with(None, None, &[("NEWSLETTER_MCP_HTTP", "an")]).await;
    let chef = app.verwalter(&["Verwaltung"]).await;
    let other = app
        .ok_post(&chef, "customers", json!({"name": "Verein Nord"}))
        .await["id"]
        .as_u64()
        .expect("id");
    let theirs = unique("othernewsletter");
    let (s, v) = app
        .k_post(&chef, other, "recipients", json!({"email": theirs}))
        .await;
    assert_eq!(s, 200, "{v}");
    let (s, v) = app
        .k_post(
            &chef,
            other,
            "campaigns",
            json!({"betreff": "Nordbrief", "text": "Nur Nord"}),
        )
        .await;
    assert_eq!(s, 200, "{v}");
    let draft = v["id"].as_u64().expect("draft");

    let staff = app.verwalter(&["Verwaltung"]).await;
    sqlx::query("UPDATE users SET superadmin = 0 WHERE email = ?")
        .bind(&staff.email)
        .execute(app.store.pool())
        .await
        .unwrap();
    let token = app.assistant_token(&staff.email).await;
    let own = unique("ownnewsletter");

    // Administration: only the own newsletter is offered, the other one answers as if it did not exist.
    let (s, v) = get_at(&app, &staff, 1, "session").await;
    assert_eq!(s, 200, "{v}");
    assert_eq!(
        v["mandanten"].as_array().expect("mandanten").len(),
        1,
        "{v}"
    );
    for path in ["recipients", "campaigns"] {
        let (s, _) = get_at(&app, &staff, other, path).await;
        assert_eq!(s, 403, "{path}");
        let (s, v) = get_at(&app, &staff, 1, path).await;
        assert_eq!(s, 200, "{path}: {v}");
        let shown = v.to_string();
        assert!(
            !shown.contains(&theirs) && !shown.contains("Nordbrief"),
            "{shown}"
        );
    }
    let (s, _) = get_at(&app, &staff, 1, &format!("campaigns/{draft}")).await;
    assert_eq!(s, 404);
    let change = json!({"betreff": "Changed", "text": "x"});
    let (s, _) = app
        .k_post(&staff, 1, &format!("campaigns/{draft}"), change.clone())
        .await;
    assert_eq!(s, 404);
    let (s, _) = app
        .k_post(&staff, other, &format!("campaigns/{draft}"), change)
        .await;
    assert_eq!(s, 403);
    let (s, v) = app
        .k_post(&staff, 1, "recipients", json!({"email": own}))
        .await;
    assert_eq!(s, 200, "{v}");

    // Assistant: the same borders.
    let (err, text, _) = app.tool(&token, "newsletters", json!({})).await;
    assert!(!err && !text.contains("Verein Nord"), "{text}");
    for (name, args) in [
        ("draft_read", json!({"id": draft})),
        (
            "draft_read",
            json!({"id": draft, "newsletter": "Verein Nord"}),
        ),
        (
            "entwurf_speichern",
            json!({"id": draft, "betreff": "Changed", "text": "x"}),
        ),
        ("contact", json!({"email": theirs})),
        ("contacts", json!({"newsletter": "Verein Nord"})),
    ] {
        let (err, text, data) = app.tool(&token, name, args).await;
        assert!(err, "{name}: {text} {data}");
    }
    let (err, text, data) = app.tool(&token, "campaign_list", json!({})).await;
    assert!(
        !err && !format!("{text}{data}").contains("Nordbrief"),
        "{text}"
    );
    let (err, text, _) = app
        .tool(
            &token,
            "contact_note_save",
            json!({"email": own, "note": "Hallo"}),
        )
        .await;
    assert!(!err, "{text}");

    let unchanged: (String,) = sqlx::query_as("SELECT subject FROM campaigns WHERE id = ?")
        .bind(draft)
        .fetch_one(app.store.pool())
        .await
        .unwrap();
    assert_eq!(unchanged.0, "Nordbrief");
}

async fn get_at(app: &App, w: &Verwalter, newsletter: u64, path: &str) -> (u16, Value) {
    let r = app
        .http
        .get(format!("{}/admin/api/{path}", app.base))
        .header("cookie", format!("nl_verwaltung={}", w.token))
        .header("x-mandant", newsletter.to_string())
        .send()
        .await
        .unwrap();
    (r.status().as_u16(), r.json().await.unwrap_or(Value::Null))
}
