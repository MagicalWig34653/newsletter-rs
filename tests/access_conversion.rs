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
    database_at(70).await
}

async fn database_at(version: i64) -> (String, MySqlPool) {
    let url = testdb::fresh_url().await;
    let pool = MySqlPoolOptions::new()
        .max_connections(2)
        .connect(&url)
        .await
        .unwrap();
    sqlx::migrate!("./migrations")
        .run_to(version, &pool)
        .await
        .expect("old migrations");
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

/// The database holds two role names as equal that differ only in accents, „ß“/„ss“ or a trailing space. Groups of
/// different newsletters can be called like that; the update must not stop at the unique key of the role names.
#[tokio::test]
async fn group_names_the_database_holds_equal_do_not_stop_the_update() {
    let (url, pool) = old_database().await;
    run(
        &pool,
        "INSERT INTO user_groups (id, mandant_id, name, description) VALUES
           (21, 1, 'Außendienst', ''), (22, 2, 'Aussendienst', ''),
           (23, 1, 'Büro', ''), (24, 2, 'Buro', ''),
           (25, 1, 'Versand', ''), (26, 2, 'Versand ', '');
         INSERT INTO user_group_rights (group_id, `right`) VALUES
           (21, 'kontakte.lesen'), (22, 'versand.lesen'),
           (23, 'kontakte.lesen'), (24, 'kontakte.lesen'),
           (25, 'versand.lesen'), (26, 'versand.bearbeiten');
         INSERT INTO user_group_members (user_id, group_id) VALUES (2, 21), (2, 22), (2, 23), (2, 24), (2, 25), (2, 26);",
    )
    .await;
    let before = rights_before(&pool).await;

    let (ok, log) = migrate(&url);

    assert!(ok, "{log}");
    assert_eq!(rights_after(&url, &pool).await, before);
}

/// Up to v0.20.0 a signup through a form with a tag left the person „only preregistered“. Migration 0062 makes the
/// confirmed ones subscribers, so the preflight must not count them: the operator was told to delete them.
#[tokio::test]
async fn confirmed_tag_signups_of_v0_20_do_not_stop_the_update() {
    let (url, pool) = database_at(56).await;
    run(
        &pool,
        "INSERT INTO tags (id, mandant_id, kennung, name) VALUES (1, 2, 'fest', 'Sommerfest');
         INSERT INTO contacts (id, mandant_id, email, status, source, signup_at) VALUES
           (1, 2, 'bestaetigt@example.test', 'ohne', 'website', '2026-12-01');
         INSERT INTO contact_tags (contact_id, tag_id, seit, herkunft) VALUES (1, 1, '2026-12-01', 'formular');
         INSERT INTO tag_anmeldungen (mandant_id, tag_id, tag_name, contact_id, email, token, einwilligung_version,
           quelle, signup_at, expires_at, confirmed_at)
         VALUES (2, 1, 'Sommerfest', 1, 'bestaetigt@example.test', 'token-bestaetigt', 'v1', 'website', '2026-12-01',
           '2026-12-08', '2026-12-02');",
    )
    .await;

    let (ok, log) = migrate(&url);

    assert!(ok, "{log}");
    let abo: String = sqlx::query_scalar("SELECT status FROM abos WHERE contact_id = 1")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(abo, "subscribed");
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
