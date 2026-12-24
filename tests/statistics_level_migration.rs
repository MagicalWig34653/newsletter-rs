//! Migration 0094 (card 52DE217A): the statistics level per person. Whoever exists at the update keeps what they see
//! today, the detailed statistics. Real MariaDB (`TEST_DATABASE_URL`), database at migration 0093 with invented data.

use newsletter::store::{Store, testdb};
use sqlx::mysql::MySqlPoolOptions;

// An administrator, a member and a blocked person of an installation that already runs on roles.
const BEFORE: &str = "
INSERT INTO access_conversion (id) VALUES (1);
INSERT INTO users (id, email, name, superadmin, placed, created_at) VALUES
  (1, 'chef@example.test', 'Clara Chef', 1, 1, NOW(3)),
  (2, 'mia@example.test', 'Mia Muster', 0, 1, NOW(3));
INSERT INTO users (id, email, name, placed, created_at, disabled_at) VALUES
  (3, 'weg@example.test', 'Wim Weg', 1, NOW(3), NOW(3));
";

#[tokio::test]
async fn existing_people_keep_the_detailed_statistics() {
    let url = testdb::fresh_url().await;
    let pool = MySqlPoolOptions::new()
        .max_connections(4)
        .connect(&url)
        .await
        .unwrap();
    sqlx::migrate!("./migrations")
        .run_to(93, &pool)
        .await
        .expect("migrations up to 0093");
    sqlx::raw_sql(sqlx::AssertSqlSafe(BEFORE.to_string()))
        .execute(&pool)
        .await
        .unwrap();

    let store = Store::connect(&url).await.expect("update to the new state");

    let levels = || async {
        sqlx::query_as::<_, (u64, String)>("SELECT id, statistics_level FROM users ORDER BY id")
            .fetch_all(&pool)
            .await
            .unwrap()
    };
    assert_eq!(
        levels().await,
        [
            (1, "detailed".to_string()),
            (2, "detailed".to_string()),
            (3, "detailed".to_string())
        ]
    );
    for id in [1, 2, 3] {
        let person = newsletter::benutzer::benutzer(&store, id).await.unwrap();
        assert_eq!(
            person.statistics_level,
            newsletter::benutzer::StatisticsLevel::Detailed
        );
    }

    // The previous release does not know the column: a row it writes after a way back takes nothing away either.
    sqlx::query("INSERT INTO users (id, email, name, created_at) VALUES (4, 'alt@example.test', 'Alt', NOW(3))")
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(levels().await[3], (4, "detailed".to_string()));
}
