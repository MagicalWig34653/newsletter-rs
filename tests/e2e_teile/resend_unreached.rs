//! Card 8F648176: a send during an outage of the mail server, and the resend to exactly those it did not reach. The
//! running program, MariaDB and a fake outgoing server that refuses, drops and recovers.

use super::*;
use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering::SeqCst};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

/// The outage: the recipient decides what happens.
const OUTAGE: u8 = 0;
const WORKS: u8 = 1;
/// Still down: not even a greeting.
const DOWN: u8 = 2;

const DELIVERED: [&str; 4] = ["anna.berger", "ben.krause", "clara.wolf", "david.schmitt"];
const REFUSED: [&str; 5] = [
    "eva.hartmann",
    "felix.brandt",
    "greta.lorenz",
    "hannes.vogt",
    "ida.seidel",
];
const DROPPED: [&str; 2] = ["jonas.fuchs", "klara.roth"];
const GONE: &str = "lukas.beck";

fn address(name: &str) -> String {
    format!("{name}@example.test")
}

type Received = Arc<std::sync::Mutex<Vec<String>>>;

/// Address, behaviour (changeable) and the recipient of every mail it fully received.
async fn outage_smtp() -> (String, Arc<AtomicU8>, Received) {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap().to_string();
    let mode = Arc::new(AtomicU8::new(OUTAGE));
    let received = Received::default();
    let (behaviour, got) = (mode.clone(), received.clone());
    tokio::spawn(async move {
        loop {
            let (socket, _) = listener.accept().await.unwrap();
            let (behaviour, got) = (behaviour.clone(), got.clone());
            // Closing then sends a reset instead of an orderly end.
            #[allow(deprecated)]
            socket.set_linger(Some(std::time::Duration::ZERO)).ok();
            tokio::spawn(async move {
                let (read, mut write) = socket.into_split();
                let mut lines = BufReader::new(read).lines();
                let mut to = String::new();
                if behaviour.load(SeqCst) == DOWN {
                    write.write_all(b"421 4.3.0 down\r\n").await.ok();
                    // Let the answer arrive before the connection goes.
                    tokio::time::sleep(std::time::Duration::from_millis(200)).await;
                    return;
                }
                write.write_all(b"220 fake\r\n").await.ok();
                while let Ok(Some(line)) = lines.next_line().await {
                    let upper = line.to_ascii_uppercase();
                    let outage = behaviour.load(SeqCst) == OUTAGE;
                    let answer: &str = if upper.starts_with("RCPT") {
                        to = line.split(['<', '>']).nth(1).unwrap_or("").to_string();
                        let name = to.split('@').next().unwrap_or("");
                        if outage && REFUSED.contains(&name) {
                            "451 4.3.0 temporary failure\r\n"
                        } else if outage && name == GONE {
                            "550 5.1.1 user unknown\r\n"
                        } else {
                            "250 ok\r\n"
                        }
                    } else if upper.starts_with("DATA") {
                        write.write_all(b"354 go\r\n").await.ok();
                        while let Ok(Some(l)) = lines.next_line().await {
                            if l == "." {
                                break;
                            }
                        }
                        got.lock().unwrap().push(to.clone());
                        if outage && DROPPED.contains(&to.split('@').next().unwrap_or("")) {
                            return;
                        }
                        "250 queued\r\n"
                    } else if upper.starts_with("QUIT") {
                        "221 bye\r\n"
                    } else {
                        "250 ok\r\n"
                    };
                    if write.write_all(answer.as_bytes()).await.is_err() {
                        return;
                    }
                }
            });
        }
    });
    (addr, mode, received)
}

/// Waits until the send is done; the pauses between the attempts (up to 30 minutes) are skipped.
async fn finish(app: &App, campaign: u64) {
    for _ in 0..600 {
        let status: String = sqlx::query_scalar("SELECT status FROM campaigns WHERE id = ?")
            .bind(campaign)
            .fetch_one(app.store.pool())
            .await
            .unwrap();
        if status == "done" {
            return;
        }
        let skipped = sqlx::query(
            "UPDATE deliveries SET next_attempt_at = UTC_TIMESTAMP(3) WHERE campaign_id = ? AND status = 'pending'",
        )
        .bind(campaign)
        .execute(app.store.pool())
        .await;
        // The send writes the same rows at the same time; a deadlock only means: on the next round.
        match skipped {
            Err(sqlx::Error::Database(e))
                if e.try_downcast_ref::<sqlx::mysql::MySqlDatabaseError>()
                    .is_some_and(|e| e.number() == 1213) => {}
            r => {
                r.unwrap();
            }
        }
        tokio::time::sleep(std::time::Duration::from_millis(150)).await;
    }
    panic!("the send does not finish");
}

fn count(received: &Received, name: &str) -> usize {
    let to = address(name);
    received
        .lock()
        .unwrap()
        .iter()
        .filter(|a| **a == to)
        .count()
}

#[tokio::test(flavor = "multi_thread")]
async fn ru_after_an_outage_only_the_unreached_get_the_newsletter_again() {
    let (smtp, mode, received) = outage_smtp().await;
    let app = start_with(None, Some(smtp), &[("NEWSLETTER_SEND_POLL_MS", "100")]).await;
    let chef = app.verwalter(&["Verwaltung"]).await;
    let order = DELIVERED
        .into_iter()
        .chain(REFUSED)
        .chain([GONE])
        .chain(DROPPED);
    for name in order {
        app.kontakt(&address(name), "subscribed").await;
    }
    let id = app
        .store
        .create_campaign(
            "Neues aus der Praxis im Januar",
            "Guten Tag,\n\nab Januar gelten neue Sprechzeiten.\n\nViele Grüße\nBeispielpraxis",
            None,
            chrono::Utc::now(),
        )
        .await
        .unwrap();
    app.store
        .approve_campaign(id, chrono::Utc::now())
        .await
        .unwrap();
    finish(&app, id).await;
    // No second mail after a broken connection (card 043186DB).
    for name in DROPPED {
        assert_eq!(count(&received, name), 1, "{name}");
    }

    // The same walk in a real browser, with `RESEND_BROWSER` (scripts/e2e.sh and `make resend-images`).
    if std::env::var_os("RESEND_BROWSER").is_some() {
        newsletter::benutzer::create_role(
            &app.store,
            "Report only",
            "",
            &["versand.lesen"],
            "web",
            None,
            chrono::Utc::now(),
        )
        .await
        .unwrap();
        let reader = app.verwalter(&["Report only"]).await;
        browser(&app, &chef, "outage", id, Some(&reader)).await;
        // Nothing was queued while the server was still down; now it recovers.
        mode.store(DOWN, SeqCst);
        browser(&app, &chef, "down", id, None).await;
        mode.store(WORKS, SeqCst);
        browser(&app, &chef, "send", id, None).await;
        finish(&app, id).await;
        browser(&app, &chef, "after", id, None).await;
    } else {
        let page = app.v_get(&chef, &format!("campaigns/{id}")).await.1;
        assert_eq!(page["resend"]["not_delivered"], 5, "{page}");
        assert_eq!(page["resend"]["unclear_count"], 2, "{page}");
        mode.store(DOWN, SeqCst);
        let (status, refused) = app
            .v_post(&chef, &format!("campaigns/{id}/resend"), json!({}))
            .await;
        assert_eq!(status, 409, "{refused}");
        assert!(
            refused.to_string().contains("Es wurde nichts gesendet"),
            "{refused}"
        );
        mode.store(WORKS, SeqCst);
        let sent = app
            .ok_post(&chef, &format!("campaigns/{id}/resend"), json!({}))
            .await;
        assert_eq!(sent["recipients"], 5, "{sent}");
        finish(&app, id).await;
    }
    for name in DELIVERED {
        assert_eq!(count(&received, name), 1, "delivered once: {name}");
    }
    for name in REFUSED {
        assert_eq!(count(&received, name), 1, "resent once: {name}");
    }
    for name in DROPPED {
        assert_eq!(count(&received, name), 1, "unclear stays out: {name}");
    }
    assert_eq!(count(&received, GONE), 0);

    // The assistant does the same over MCP, here with the unclear ones.
    let mut mcp = app.mcp(&[]);
    let (failed, text, _) = mcp.werkzeug("send_unreached", json!({"id": id}));
    assert!(!failed && text.contains("Noch nichts gesendet"), "{text}");
    let (failed, text, _) = mcp.werkzeug(
        "send_unreached",
        json!({"id": id, "include_unclear": true, "confirm": 2}),
    );
    assert!(!failed, "{text}");
    finish(&app, id).await;
    for name in DROPPED {
        assert_eq!(count(&received, name), 2, "sent again on request: {name}");
    }
    assert_eq!(count(&received, GONE), 0);
}

/// Runs e2e/resend.mjs on the state the test has prepared.
async fn browser(
    app: &App,
    staff: &Verwalter,
    mode: &str,
    campaign: u64,
    reader: Option<&Verwalter>,
) {
    let mut node = Command::new("node");
    node.arg(concat!(env!("CARGO_MANIFEST_DIR"), "/e2e/resend.mjs"))
        .env("BASE", &app.base)
        .env("SESSION", &staff.token)
        .env("MODE", mode)
        .env("CAMPAIGN", campaign.to_string());
    if let Some(reader) = reader {
        node.env("READONLY_SESSION", &reader.token);
    }
    let status = tokio::task::spawn_blocking(move || node.status())
        .await
        .unwrap()
        .expect("node");
    assert!(status.success(), "browser test {mode}");
}
