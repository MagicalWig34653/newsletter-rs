//! Preflight before access moves to roles (card D3818C8E, docs/konzept/newsletter-list.md): `newsletter access
//! preflight` reads the old data, reports per newsletter and changes nothing. The program runs as a process against a
//! real MariaDB (`TEST_DATABASE_URL`) with a database in the state before the conversion.

use newsletter::store::testdb;
use sqlx::mysql::{MySqlPool, MySqlPoolOptions};
use std::process::Command;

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
    run(
        &pool,
        "UPDATE mandanten SET name = 'Beispielpraxis' WHERE id = 1;
         INSERT INTO mandanten (id, name, kennung) VALUES (2, 'Beispielverein', 'verein');
         INSERT INTO newsletters (mandant_id, kennung, name, standard) VALUES (1, 'praxis', 'Newsletter 1', 1),
           (2, 'verein', 'Newsletter 1', 1);
         INSERT INTO contacts (mandant_id, email, status) VALUES (2, 'mia@example.test', 'subscribed');",
    )
    .await;
    (url, pool)
}

async fn run(pool: &MySqlPool, sql: &str) {
    sqlx::raw_sql(sqlx::AssertSqlSafe(sql.to_string()))
        .execute(pool)
        .await
        .unwrap();
}

fn preflight(url: &str) -> (bool, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_newsletter"))
        .args(["access", "preflight"])
        .env_clear()
        .env("DATABASE_URL", url)
        .output()
        .unwrap();
    let text =
        String::from_utf8_lossy(&out.stdout).into_owned() + &String::from_utf8_lossy(&out.stderr);
    (out.status.success(), text)
}

/// Every table with its row count and checksum: the preflight must leave all of it alone.
async fn fingerprint(pool: &MySqlPool) -> Vec<(String, i64)> {
    let tables: Vec<String> = sqlx::query_scalar(
        "SELECT CAST(table_name AS CHAR) FROM information_schema.tables WHERE table_schema = DATABASE() \
         ORDER BY table_name",
    )
    .fetch_all(pool)
    .await
    .unwrap();
    let mut all = Vec::new();
    for t in tables {
        let (_, sum): (String, Option<i64>) =
            sqlx::query_as(sqlx::AssertSqlSafe(format!("CHECKSUM TABLE `{t}`")))
                .fetch_one(pool)
                .await
                .unwrap();
        all.push((t, sum.unwrap_or(0)));
    }
    all
}

#[tokio::test]
async fn a_clean_stock_passes_and_nothing_changes() {
    let (url, pool) = old_database().await;
    let before = fingerprint(&pool).await;

    let (ok, report) = preflight(&url);

    assert!(ok, "{report}");
    assert!(
        report.contains("Beispielpraxis: 1 innere Liste, 0 nur vorgemerkt"),
        "{report}"
    );
    assert!(
        report.contains("Beispielverein: 1 innere Liste, 0 nur vorgemerkt"),
        "{report}"
    );
    assert!(report.contains("Die Umstellung kann laufen."), "{report}");
    assert_eq!(fingerprint(&pool).await, before);
}

#[tokio::test]
async fn two_inner_lists_and_preregistered_people_stop_the_conversion() {
    let (url, pool) = old_database().await;
    run(
        &pool,
        "INSERT INTO newsletters (mandant_id, kennung, name) VALUES (2, 'extra', 'Zweite Liste');
         INSERT INTO contacts (mandant_id, email, status) VALUES (1, 'a@example.test', 'ohne'),
           (1, 'b@example.test', 'ohne');",
    )
    .await;
    let before = fingerprint(&pool).await;

    let (ok, report) = preflight(&url);

    assert!(!ok, "{report}");
    assert!(
        report.contains("Beispielpraxis: 1 innere Liste, 2 nur vorgemerkt"),
        "{report}"
    );
    assert!(
        report.contains("Beispielverein: 2 innere Listen, 0 nur vorgemerkt"),
        "{report}"
    );
    assert!(report.contains("Die Umstellung läuft nicht"), "{report}");
    assert!(
        report.contains("Beispielverein: die inneren Listen zu einer zusammenlegen."),
        "{report}"
    );
    assert!(
        report.contains("Beispielpraxis: die 2 Vorgemerkten bestätigen lassen oder löschen."),
        "{report}"
    );
    // No addresses in the report: it goes into logs.
    assert!(!report.contains("@example.test"), "{report}");
    assert_eq!(fingerprint(&pool).await, before);
}

#[tokio::test]
async fn an_empty_database_passes() {
    let url = testdb::fresh_url().await;
    let (ok, report) = preflight(&url);
    assert!(ok, "{report}");
    assert!(report.contains("Die Umstellung kann laufen."), "{report}");
}

/// After the conversion, „only preregistered“ is normal (tag sign-up without a subscription). update.sh runs the
/// preflight before every update, so it must not stop an installation that is converted already.
#[tokio::test]
async fn a_converted_stock_passes_even_with_preregistered_people() {
    let (url, pool) = old_database().await;
    let migrate = Command::new(env!("CARGO_BIN_EXE_newsletter"))
        .arg("migrate")
        .env_clear()
        .env("DATABASE_URL", &url)
        .output()
        .unwrap();
    assert!(
        migrate.status.success(),
        "{}",
        String::from_utf8_lossy(&migrate.stderr)
    );
    run(
        &pool,
        "INSERT INTO contacts (mandant_id, email, status) VALUES (2, 'tom@example.test', 'ohne')",
    )
    .await;
    let before = fingerprint(&pool).await;

    let (ok, report) = preflight(&url);

    assert!(ok, "{report}");
    assert!(report.contains("schon gelaufen"), "{report}");
    assert_eq!(fingerprint(&pool).await, before);
}
