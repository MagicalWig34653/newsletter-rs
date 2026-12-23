//! Old environment values are not taken over any more (card 6126F783): a program that still finds the former
//! takeover variables starts with defaults and an empty administration.

use super::*;

/// The program with every former takeover variable set; also used by the test that kills its test run.
pub(super) fn start_with_former_variables(db: &str, port: u16, base: &str) -> Proc {
    let smtp = env("E2E_SMTP_ADDR");
    let (smtp_host, smtp_port) = smtp.rsplit_once(':').unwrap();
    Proc(
        program_command()
            .env("DATABASE_URL", db)
            .env("NEWSLETTER_ENCRYPTION_KEY", SCHLUESSEL)
            .env("NEWSLETTER_PUBLIC_URL", base)
            .env("NEWSLETTER_LISTEN", format!("127.0.0.1:{port}"))
            .env("RUST_LOG", "warn")
            .env("SMTP_HOST", smtp_host)
            .env("SMTP_PORT", smtp_port)
            .env("SMTP_TLS", "none")
            .env("SMTP_FROM", "newsletter@example.test")
            .env("NEWSLETTER_SENDER_NAME", "Old Sender")
            .env("NEWSLETTER_SEND_PER_MINUTE", "7")
            .env("NEWSLETTER_SIGNUP_HEADING", "Old heading")
            .env("NEWSLETTER_TOPIC", "old topic")
            .env("NEWSLETTER_ACCENT_COLOR", "#aa2200")
            .env("NEWSLETTER_REPORT_TO", "old@example.test")
            .env("NEWSLETTER_MCP_TEST_ADDRESSES", "old@example.test")
            .env("NEWSLETTER_MCP_HTTP", "an")
            .env("NEWSLETTER_TRUSTED_PROXIES", "10.0.0.0/8")
            .env("NEWSLETTER_FOTO_QUELLEN", "https://photos.example.test")
            .stdout(Stdio::null())
            .spawn()
            .expect("start program"),
    )
}

#[tokio::test]
async fn removed_variables_create_nothing() {
    let db = testdb::fresh_url().await;
    let port = free_port();
    let base = format!("http://127.0.0.1:{port}");
    let _child = start_with_former_variables(&db, port, &base);
    let http = reqwest::Client::new();
    let mut up = false;
    for _ in 0..1200 {
        if let Ok(r) = http.get(format!("{base}/healthz")).send().await
            && r.status() == 200
        {
            up = true;
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert!(up, "program did not start");
    // Give a late takeover (swarm replicas run it after the migration) time to show itself.
    tokio::time::sleep(Duration::from_secs(3)).await;

    let store = Store::connect(&db).await.unwrap();
    let count = |sql: &'static str| {
        let pool = store.pool().clone();
        async move {
            sqlx::query_scalar::<_, i64>(sql)
                .fetch_one(&pool)
                .await
                .unwrap()
        }
    };
    assert_eq!(count("SELECT COUNT(*) FROM mailserver").await, 0);
    assert_eq!(count("SELECT COUNT(*) FROM einstellungen").await, 0);
    assert_eq!(
        count(
            "SELECT COUNT(*) FROM newsletters WHERE ueberschrift IS NOT NULL OR thema IS NOT NULL \
             OR akzentfarbe IS NOT NULL OR rueckmeldung_an IS NOT NULL OR pruefadressen IS NOT NULL"
        )
        .await,
        0
    );
    let page: Value = http
        .get(format!("{base}/api/settings"))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap_or(Value::Null);
    assert!(!page.to_string().contains("Old heading"), "{page}");
}
