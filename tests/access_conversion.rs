//! Rights move from per-newsletter rights groups to roles (card D3818C8E, docs/konzept/newsletter-list.md). A
//! database with data of the previous version is updated by `newsletter migrate` (the program as a process, real
//! MariaDB via `TEST_DATABASE_URL`). Per person and newsletter nobody may gain or lose a right. A failed preflight
//! stops the update before anything changed.

#[path = "gemeinsam/old_access.rs"]
mod old_access;

use newsletter::permissions::access;
use newsletter::store::{Store, testdb};
use old_access::{OLD, Rights, rights_before};
use sqlx::mysql::{MySqlPool, MySqlPoolOptions};
use std::collections::BTreeSet;
use std::process::Command;

async fn old_database() -> (String, MySqlPool) {
    let url = testdb::fresh_url().await;
    let pool = MySqlPoolOptions::new()
        .max_connections(2)
        .connect(&url)
        .await
        .unwrap();
    sqlx::migrate!("./migrations")
        .run_to(70, &pool)
        .await
        .expect("migrations up to 0070");
    run(&pool, OLD).await;
    (url, pool)
}

async fn run(pool: &MySqlPool, sql: &str) {
    sqlx::raw_sql(sqlx::AssertSqlSafe(sql.to_string()))
        .execute(pool)
        .await
        .unwrap();
}

fn migrate(url: &str) -> (bool, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_newsletter"))
        .arg("migrate")
        .env_clear()
        .env("DATABASE_URL", url)
        .output()
        .unwrap();
    let text =
        String::from_utf8_lossy(&out.stdout).into_owned() + &String::from_utf8_lossy(&out.stderr);
    (out.status.success(), text)
}

/// The rights the program itself grants now (accounts unlocked for the comparison).
async fn rights_after(url: &str, pool: &MySqlPool) -> Rights {
    let store = Store::connect_ohne_migration(url).await.unwrap();
    run(pool, "UPDATE users SET disabled_at = NULL").await;
    let users: Vec<u64> = sqlx::query_scalar("SELECT id FROM users")
        .fetch_all(pool)
        .await
        .unwrap();
    let newsletters: Vec<u64> = sqlx::query_scalar("SELECT id FROM mandanten")
        .fetch_all(pool)
        .await
        .unwrap();
    let mut all = Rights::new();
    for u in &users {
        for n in &newsletters {
            let access = access(&store.fuer(*n), *u).await.unwrap();
            let set: BTreeSet<String> = access.rights().into_iter().collect();
            // Every newsletter right reaches the newsletter's list.
            let list: u64 = sqlx::query_scalar("SELECT id FROM newsletters WHERE mandant_id = ?")
                .bind(n)
                .fetch_one(pool)
                .await
                .unwrap();
            for right in &set {
                assert!(
                    access.allows(right, list),
                    "{u} at {n}: {right} without its list"
                );
            }
            if !set.is_empty() {
                all.insert((*u, *n), set);
            }
        }
    }
    all
}

fn set(rights: &[&str]) -> BTreeSet<String> {
    rights.iter().map(|r| (*r).to_string()).collect()
}

#[tokio::test]
async fn nobody_gains_or_loses_a_right() {
    let (url, pool) = old_database().await;
    let before = rights_before(&pool).await;
    // The oracle itself, pinned for the interesting cases.
    assert_eq!(
        before[&(3, 3)],
        set(&[
            "kontakte.lesen",
            "benutzer.verwalten",
            "mailserver.verwalten"
        ])
    );
    assert_eq!(
        before[&(6, 2)],
        set(&["versand.lesen", "versand.bearbeiten", "einstellungen.lesen"])
    );
    assert!(!before.contains_key(&(5, 1)), "member without a group");

    let (ok, log) = migrate(&url);
    assert!(ok, "{log}");

    assert_eq!(rights_after(&url, &pool).await, before);

    // Equal groups of different newsletters are one role, a different one keeps its name with an addition.
    let roles: Vec<String> = sqlx::query_scalar("SELECT name FROM roles ORDER BY name")
        .fetch_all(&pool)
        .await
        .unwrap();
    assert_eq!(
        roles,
        [
            "Adresspflege",
            "Niemand",
            "Ohne Liste",
            "Redaktion",
            "Verwaltung",
            "Verwaltung (Beispielladen)"
        ]
    );
    // The seeded text named the old rights groups; „Gruppen“ now means newsletter groups.
    let seeded: String =
        sqlx::query_scalar("SELECT description FROM roles WHERE name = 'Verwaltung'")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert!(
        seeded.contains("Rollen") && !seeded.contains("Gruppen"),
        "{seeded}"
    );

    // A second start converts nothing again.
    let grants = "SELECT COUNT(*) FROM access_grants";
    let n: i64 = sqlx::query_scalar(grants).fetch_one(&pool).await.unwrap();
    let (ok, log) = migrate(&url);
    assert!(ok, "{log}");
    let again: i64 = sqlx::query_scalar(grants).fetch_one(&pool).await.unwrap();
    assert_eq!(again, n);
}

#[tokio::test]
async fn a_failed_preflight_leaves_the_database_alone() {
    let (url, pool) = old_database().await;
    run(
        &pool,
        "INSERT INTO newsletters (mandant_id, kennung, name) VALUES (2, 'extra', 'Zweite Liste')",
    )
    .await;
    let before = rights_before(&pool).await;

    let (ok, log) = migrate(&url);

    assert!(!ok, "{log}");
    assert!(
        log.contains("Beispielverein: die inneren Listen zu einer zusammenlegen."),
        "{log}"
    );
    let version: i64 =
        sqlx::query_scalar("SELECT CAST(MAX(version) AS SIGNED) FROM _sqlx_migrations")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(version, 70, "no migration may have run");
    assert_eq!(rights_before(&pool).await, before);
}

/// Instances of a swarm are ready only once rights are converted, not merely once the tables exist: an interrupted
/// update would otherwise serve people without any rights.
#[tokio::test]
async fn migrations_without_the_conversion_are_not_ready() {
    let (url, pool) = old_database().await;
    sqlx::migrate!("./migrations").run(&pool).await.unwrap();
    let store = Store::connect_ohne_migration(&url).await.unwrap();
    assert!(!store.schema_aktuell().await.unwrap());
    store.migrate().await.unwrap();
    assert!(store.schema_aktuell().await.unwrap());
}
