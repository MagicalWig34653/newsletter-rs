//! A test run that is killed leaves no test server behind.

use super::*;
use std::io::{BufRead, BufReader};

const MODE: &str = "LEFTOVER_CHILD_SERVER";

/// Not a test of its own: one test run that starts the program and never ends.
#[tokio::test]
#[ignore = "helper, started by the test below"]
async fn child_server() {
    if std::env::var_os(MODE).is_none() {
        return;
    }
    let app = start().await;
    println!("server={}", app.base);
    tokio::time::sleep(Duration::from_secs(600)).await;
}

#[tokio::test]
async fn killed_test_run_leaves_no_server() {
    let mut run = Proc(
        Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "test_leftovers::child_server",
                "--ignored",
                "--nocapture",
            ])
            .env(MODE, "1")
            .stdout(Stdio::piped())
            .spawn()
            .expect("test run"),
    );
    let base = BufReader::new(run.0.stdout.take().unwrap())
        .lines()
        .map(Result::unwrap)
        .find_map(|l| l.split_once("server=").map(|(_, base)| base.to_string()))
        .expect("the test run started the program");
    let health = format!("{base}/healthz");
    assert!(reqwest::get(&health).await.is_ok(), "program answers");

    // SIGKILL: no destructor of the test run gets a chance.
    run.0.kill().unwrap();
    run.0.wait().unwrap();
    for _ in 0..50 {
        if reqwest::get(&health).await.is_err() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    panic!("{base} still answers after its test run was killed");
}
