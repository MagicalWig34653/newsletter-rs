//! Requests the browser gives up (reload, closed tab, other newsletter) against the running program (card 360BE715):
//! they must not cost it database connections. Before, such a request was dropped in the middle of reading an answer
//! of the database; its connection was lost for good, and after ten of them no page of the administration loaded.

use super::*;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

/// A database on another host: the answers arrive in pieces with short pauses. Returns the address of the relay.
async fn database_far_away(db: &str) -> String {
    let mut url = url::Url::parse(db).unwrap();
    let target = format!("{}:{}", url.host_str().unwrap(), url.port().unwrap_or(3306));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    url.set_host(Some("127.0.0.1")).unwrap();
    url.set_port(Some(listener.local_addr().unwrap().port()))
        .unwrap();
    tokio::spawn(async move {
        while let Ok((client, _)) = listener.accept().await {
            let server = tokio::net::TcpStream::connect(&target).await.unwrap();
            client.set_nodelay(true).unwrap();
            let (mut from_client, mut to_client) = client.into_split();
            let (mut from_server, mut to_server) = server.into_split();
            tokio::spawn(async move { tokio::io::copy(&mut from_client, &mut to_server).await });
            tokio::spawn(async move {
                let mut piece = [0u8; 1448];
                while let Ok(n @ 1..) = from_server.read(&mut piece).await {
                    if to_client.write_all(&piece[..n]).await.is_err() {
                        break;
                    }
                    tokio::time::sleep(Duration::from_micros(500)).await;
                }
            });
        }
    });
    url.to_string()
}

#[tokio::test]
async fn pages_still_load_after_many_requests_were_given_up() {
    let db = database_far_away(&testdb::fresh_url().await).await;
    let app = start_with(Some(db), None, &[]).await;
    let w = app.verwalter(&["Verwaltung"]).await;
    let html = format!("<p>{}</p>", "Neues aus der Praxis. ".repeat(500));
    for i in 0..15 {
        app.ok_post(
            &w,
            "campaigns",
            json!({"betreff": format!("Entwurf {i}"), "text": "Hallo.", "html": html}),
        )
        .await;
    }
    let started = std::time::Instant::now();
    assert_eq!(app.v_get(&w, "campaigns").await.0, 200);
    let full = started.elapsed();

    // Four at a time, each given up at another moment of its way.
    for round in 0..60u32 {
        let given_up = (0..4u32).map(|i| {
            let after = full * ((round * 4 + i) % 23 + 1) / 23;
            let (app, w) = (&app, &w);
            async move {
                let _ = tokio::time::timeout(after, app.v_get(w, "campaigns")).await;
            }
        });
        futures_util::future::join_all(given_up).await;
    }

    for page in ["campaigns", "settings", "overview", "session"] {
        let (status, body) = app.v_get(&w, page).await;
        assert_eq!(status, 200, "{page} after given up requests: {body}");
    }
}
