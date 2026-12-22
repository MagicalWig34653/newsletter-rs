//! A test run leaves no databases behind: not after a normal end, not after a failure, and after an abort the
//! next run removes them without touching a run that is still going.
//!
//! Each test starts this test binary again as its own "test run" (the ignored test `child_run`).

use newsletter::store::testdb;
use sqlx::Connection;
use sqlx::mysql::MySqlConnection;
use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};

const MODE: &str = "LEFTOVER_CHILD_MODE";

/// Not a test of its own: one test run that creates a database and ends the way `LEFTOVER_CHILD_MODE` says.
#[tokio::test]
#[ignore = "helper, started by the tests below"]
async fn child_run() {
    let Ok(mode) = std::env::var(MODE) else { return };
    let url = testdb::fresh_url().await;
    println!("database={}", url.rsplit('/').next().unwrap());
    match mode.as_str() {
        "fail" => panic!("failing on purpose"),
        "hang" => std::thread::sleep(std::time::Duration::from_secs(600)),
        _ => {}
    }
}

/// Kills the own child, also when an assertion fails first.
struct Run(Child);

impl Drop for Run {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// Starts a test run and returns it with the database it created.
fn run(mode: &str) -> (Run, String) {
    let mut child = Run(Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "child_run", "--ignored", "--nocapture"])
        .env(MODE, mode)
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap());
    let out = BufReader::new(child.0.stdout.take().unwrap());
    let mut lines = out.lines().map(Result::unwrap);
    let database = lines
        .find_map(|l| l.split_once("database=").map(|(_, name)| name.to_string()))
        .expect("the test run created a database");
    // Keep reading so that the run never writes into a closed pipe.
    std::thread::spawn(move || lines.for_each(drop));
    (child, database)
}

fn finished(mode: &str) -> String {
    let (mut child, database) = run(mode);
    child.0.wait().unwrap();
    database
}

async fn server() -> MySqlConnection {
    let url = std::env::var("TEST_DATABASE_URL").expect("TEST_DATABASE_URL");
    MySqlConnection::connect(url.trim_end_matches('/'))
        .await
        .unwrap()
}

async fn exists(database: &str) -> bool {
    let n: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM information_schema.schemata WHERE schema_name = ?",
    )
    .bind(database)
    .fetch_one(&mut server().await)
    .await
    .unwrap();
    n == 1
}

#[tokio::test]
async fn finished_run_leaves_no_database() {
    let database = finished("finish");
    assert!(!exists(&database).await, "{database} is still there");
}

#[tokio::test]
async fn failed_run_leaves_no_database() {
    let database = finished("fail");
    assert!(!exists(&database).await, "{database} is still there");
}

#[tokio::test]
async fn next_run_removes_what_an_aborted_run_left_and_spares_a_running_one() {
    let (running, running_database) = run("hang");
    let (mut aborted, aborted_database) = run("hang");
    aborted.0.kill().unwrap();
    aborted.0.wait().unwrap();

    finished("finish");
    assert!(
        !exists(&aborted_database).await,
        "{aborted_database} of the aborted run is still there"
    );
    assert!(
        exists(&running_database).await,
        "{running_database} of a running test run was removed"
    );

    drop(running);
    finished("finish");
    assert!(!exists(&running_database).await);
}
