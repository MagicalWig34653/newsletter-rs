//! Large imports against the running program with a single runtime thread: they stay fast, the service keeps
//! answering meanwhile, and too much is rejected in plain words (card 2C111D10).

use super::*;
use std::time::{Duration, Instant};

fn body(csv: String) -> Value {
    json!({"ausfuehren": false, "dateien": [{"art": "angemeldet", "name": "gross.csv", "inhalt": csv}]})
}

#[tokio::test]
async fn ai_large_imports_stay_quick_and_the_service_keeps_answering() {
    let app = start_with(None, None, &[("TOKIO_WORKER_THREADS", "1")]).await;
    let chef = app.verwalter(&["Verwaltung"]).await;

    // 100,000 rows: /health answers all the time. Short rows without an address, so the time goes into reading
    // the file and not into database lookups.
    let csv = format!("Email Address\n{}", "x\n".repeat(100_000));
    let http = app.http.clone();
    let health = format!("{}/health", app.base);
    let done = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let stop = done.clone();
    let probe = tokio::spawn(async move {
        let mut slowest = Duration::ZERO;
        while !stop.load(std::sync::atomic::Ordering::Relaxed) {
            let t = Instant::now();
            assert_eq!(http.get(&health).send().await.unwrap().status(), 200);
            slowest = slowest.max(t.elapsed());
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        slowest
    });
    let started = Instant::now();
    let (s, report) = app.v_post(&chef, "import", body(csv)).await;
    let took = started.elapsed();
    done.store(true, std::sync::atomic::Ordering::Relaxed);
    let slowest = probe.await.unwrap();
    println!("100k rows: {took:?}, slowest /health {slowest:?}");
    assert_eq!(s, 200, "{}", report["fehler"]);
    // The service keeps answering during the import; 2 s leaves room for a busy CI runner (measured 1.0-1.2 s there).
    assert!(slowest < Duration::from_secs(2), "/health {slowest:?}");

    // 400,000 short rows: read and answered in under 10 seconds.
    let started = Instant::now();
    let (s, report) = app
        .v_post(
            &chef,
            "import",
            body(format!("Email Address\n{}", "x\n".repeat(400_000))),
        )
        .await;
    let took = started.elapsed();
    println!("400k rows: {took:?}");
    assert_eq!(s, 200, "{}", report["fehler"]);
    assert!(took < Duration::from_secs(10), "{took:?}");

    let (s, answer) = app
        .v_post(
            &chef,
            "import",
            body(format!("Email Address\n{}", "x\n".repeat(400_001))),
        )
        .await;
    assert_eq!(s, 422);
    assert!(
        answer["fehler"]
            .as_str()
            .unwrap_or("")
            .contains("höchstens 400.000 Zeilen"),
        "{answer}"
    );
}
