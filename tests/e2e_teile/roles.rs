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
        .get(format!("{}/verwaltung/api/sitzung", app.base))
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
