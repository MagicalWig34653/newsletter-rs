//! Rights move from per-newsletter rights groups to roles (card D3818C8E, docs/konzept/newsletter-list.md). A
//! database with data of the previous version is updated by `newsletter migrate` (the program as a process, real
//! MariaDB via `TEST_DATABASE_URL`). Per person and newsletter nobody may gain or lose a right. A failed preflight
//! stops the update before anything changed.

use newsletter::benutzer::RECHTE;
use newsletter::rechte::{NEWSLETTER_RECHTE, zugriff};
use newsletter::store::{Store, testdb};
use sqlx::mysql::{MySqlPool, MySqlPoolOptions};
use std::collections::{BTreeMap, BTreeSet};
use std::process::Command;

/// Three newsletters with rights groups as the previous version writes them. Groups 1 and 2 (`Verwaltung`,
/// `Adresspflege`) of the first one come from the migrations.
const OLD: &str = "
UPDATE mandanten SET name = 'Beispielpraxis' WHERE id = 1;
INSERT INTO mandanten (id, name, kennung) VALUES (2, 'Beispielverein', 'verein'), (3, 'Beispielladen', 'laden');
INSERT INTO newsletters (id, mandant_id, kennung, name, standard) VALUES
  (1, 1, 'praxis', 'Newsletter 1', 1), (2, 2, 'verein', 'Newsletter 1', 1), (3, 3, 'laden', 'Newsletter 1', 1);

-- The same groups again at the second newsletter, a different „Verwaltung“ at the third.
INSERT INTO user_groups (id, mandant_id, name, description) VALUES
  (11, 2, 'Verwaltung', 'Alles'), (12, 2, 'Adresspflege', 'Adressen'), (13, 3, 'Verwaltung', 'Nur ansehen'),
  (14, 2, 'Redaktion', 'Schreibt'), (15, 3, 'Ohne Liste', ''), (16, 3, 'Niemand', '');
INSERT INTO user_group_rights (group_id, `right`)
  SELECT 11, `right` FROM user_group_rights WHERE group_id = (SELECT id FROM user_groups WHERE mandant_id = 1 AND name = 'Verwaltung');
INSERT INTO user_group_rights (group_id, `right`)
  SELECT 12, `right` FROM user_group_rights WHERE group_id = (SELECT id FROM user_groups WHERE mandant_id = 1 AND name = 'Adresspflege');
INSERT INTO user_group_rights (group_id, `right`) VALUES
  (13, 'kontakte.lesen'), (13, 'benutzer.verwalten'),
  (14, 'versand.lesen'), (14, 'versand.bearbeiten'), (14, 'einstellungen.lesen'),
  (15, 'versand.freigeben'), (15, 'mailserver.verwalten'),
  (16, 'kontakte.export');
UPDATE user_groups SET alle_newsletter = 0 WHERE id IN (14, 15);
INSERT INTO gruppe_newsletter (group_id, newsletter_id) VALUES (14, 2);

INSERT INTO users (id, email, name, superadmin) VALUES
  (1, 'chef@example.test', 'Chef', 1), (2, 'mia@example.test', 'Mia', 0), (3, 'noah@example.test', 'Noah', 0),
  (4, 'gesperrt@example.test', 'Gesperrt', 0), (5, 'ohne-gruppe@example.test', 'Ohne Gruppe', 0),
  (6, 'zwei@example.test', 'Zwei', 0);
UPDATE users SET disabled_at = '2026-01-01' WHERE id = 4;
INSERT INTO mandant_mitglieder (mandant_id, user_id) VALUES
  (1, 1), (1, 2), (2, 2), (3, 3), (2, 4), (1, 5), (2, 6), (3, 6);
INSERT INTO user_group_members (user_id, group_id)
  SELECT 2, id FROM user_groups WHERE mandant_id = 1 AND name = 'Adresspflege';
INSERT INTO user_group_members (user_id, group_id) VALUES (2, 14), (2, 12), (3, 13), (3, 15), (4, 11), (6, 14), (6, 13);
";

async fn old_database() -> (String, MySqlPool) {
    let url = testdb::fresh_url().await;
    let pool = MySqlPoolOptions::new()
        .max_connections(2)
        .connect(&url)
        .await
        .unwrap();
    sqlx::migrate!("./migrations")
        .run_to(67, &pool)
        .await
        .expect("migrations up to 0067");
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

type Rights = BTreeMap<(u64, u64), BTreeSet<String>>;

/// The rights as the previous version grants them, straight from its tables: the union over the groups of a member
/// at that newsletter; a newsletter right only counts if the group covers the newsletter's list. Superadmins: all.
/// Locked accounts are counted with what they get back when unlocked.
async fn rights_before(pool: &MySqlPool) -> Rights {
    let members: Vec<(u64, u64, i64)> = sqlx::query_as(
        "SELECT u.id, m.id, CAST(u.superadmin AS SIGNED) FROM users u CROSS JOIN mandanten m \
         WHERE u.superadmin <> 0 OR EXISTS (SELECT 1 FROM mandant_mitglieder k WHERE k.user_id = u.id \
           AND k.mandant_id = m.id)",
    )
    .fetch_all(pool)
    .await
    .unwrap();
    let mut all = Rights::new();
    for (user, newsletter, superadmin) in members {
        let mut set = BTreeSet::new();
        if superadmin != 0 {
            set = RECHTE.iter().map(|(r, _)| (*r).to_string()).collect();
        } else {
            let rows: Vec<(String, i64)> = sqlx::query_as(
                "SELECT r.`right`, CAST(g.alle_newsletter <> 0 OR EXISTS (SELECT 1 FROM gruppe_newsletter gn \
                   JOIN newsletters n ON n.id = gn.newsletter_id WHERE gn.group_id = g.id AND n.mandant_id = ?) \
                   AS SIGNED) FROM user_group_members m JOIN user_groups g ON g.id = m.group_id \
                 JOIN user_group_rights r ON r.group_id = g.id WHERE m.user_id = ? AND g.mandant_id = ?",
            )
            .bind(newsletter)
            .bind(user)
            .bind(newsletter)
            .fetch_all(pool)
            .await
            .unwrap();
            for (right, list_covered) in rows {
                if list_covered != 0 || !NEWSLETTER_RECHTE.contains(&right.as_str()) {
                    set.insert(right);
                }
            }
        }
        if !set.is_empty() {
            all.insert((user, newsletter), set);
        }
    }
    all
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
            let access = zugriff(&store.fuer(*n), *u).await.unwrap();
            let set: BTreeSet<String> = access.rechte().into_iter().collect();
            // Every newsletter right reaches the newsletter's list.
            let list: u64 = sqlx::query_scalar("SELECT id FROM newsletters WHERE mandant_id = ?")
                .bind(n)
                .fetch_one(pool)
                .await
                .unwrap();
            for right in &set {
                assert!(
                    access.darf(right, list),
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
    assert_eq!(version, 67, "no migration may have run");
    assert_eq!(rights_before(&pool).await, before);
}
