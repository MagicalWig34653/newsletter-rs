//! Migration 0090 (card E2A85267): heading, intro and button from the settings become the published signup page of
//! each newsletter; newsletters without own words keep the default page. Real MariaDB (`TEST_DATABASE_URL`),
//! database at migration 0089 with invented data.

use newsletter::mail_blocks::Block;
use newsletter::signup_mails::Kind;
use newsletter::store::{Store, testdb};
use sqlx::mysql::MySqlPoolOptions;

// Customer 1 has one newsletter (the customer's words count, the newsletter columns are stale), customer 2 has two
// (own words per newsletter, the customer's as fallback), customer 3 never changed a word.
// The installation already runs on roles (`access_conversion`).
const BEFORE: &str = "
INSERT INTO access_conversion (id) VALUES (1);
UPDATE mandanten SET ueberschrift = 'Neues aus der Praxis', einleitung = 'Einmal im Monat.', knopf = 'Dabei sein'
  WHERE id = 1;
INSERT INTO mandanten (id, name, kennung, einleitung) VALUES
  (2, 'Beispielverein', 'verein', 'Alles aus dem Verein.'), (3, 'Beispielladen', 'laden', NULL);
INSERT INTO newsletters (id, mandant_id, kennung, name, standard, ueberschrift, einleitung, knopf) VALUES
  (21, 2, 'termine', 'Termine', 1, 'Unsere Termine', NULL, 'Eintragen'),
  (22, 2, 'berichte', 'Berichte', NULL, NULL, NULL, NULL),
  (31, 3, 'angebote', 'Angebote', 1, NULL, NULL, NULL),
  (11, 1, 'aktuell', 'Aktuelles', 1, 'Veraltet', 'Veraltet', 'Veraltet');
";

#[tokio::test]
async fn own_words_from_the_settings_become_the_published_signup_page() {
    let url = testdb::fresh_url().await;
    let pool = MySqlPoolOptions::new()
        .max_connections(4)
        .connect(&url)
        .await
        .unwrap();
    sqlx::migrate!("./migrations")
        .run_to(89, &pool)
        .await
        .expect("migrations up to 0086");
    sqlx::raw_sql(sqlx::AssertSqlSafe(BEFORE.to_string()))
        .execute(&pool)
        .await
        .unwrap();

    let store = Store::connect(&url).await.expect("update to the new state");

    for (customer, newsletter, heading, intro, button) in [
        (
            1,
            11,
            "Neues aus der Praxis",
            "Einmal im Monat.",
            "Dabei sein",
        ),
        (
            2,
            21,
            "Unsere Termine",
            "Alles aus dem Verein.",
            "Eintragen",
        ),
        (2, 22, "Newsletter", "Alles aus dem Verein.", "Anmelden"),
    ] {
        let row = store
            .fuer(customer)
            .signup_mail(newsletter, Kind::PageSignup)
            .await
            .unwrap()
            .unwrap_or_else(|| panic!("no signup page for newsletter {newsletter}"));
        assert!(
            row.published_at.is_some(),
            "published for newsletter {newsletter}"
        );
        assert_eq!(
            row.subject.as_deref(),
            Some(heading),
            "newsletter {newsletter}"
        );
        // The stored blocks are what the editor reads.
        let blocks: Vec<Block> = serde_json::from_str(row.blocks.as_deref().unwrap()).unwrap();
        assert!(
            matches!(&blocks[..], [Block::Text { text, .. }, Block::Form { button_label, .. }]
                if text == intro && button_label == button),
            "newsletter {newsletter}: {blocks:?}"
        );
    }
    let untouched = store
        .fuer(3)
        .signup_mail(31, Kind::PageSignup)
        .await
        .unwrap();
    assert!(
        untouched.is_none(),
        "a page without own words stays the default"
    );
}
