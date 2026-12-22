//! A test run leaves no databases and temporary folders behind: not after a normal end, not after a failure, and after an abort the
//! next run removes them without touching a run that is still going.
//!
//! Each test starts this test binary again as its own "test run" (the ignored test `child_run`).

use newsletter::store::testdb;
use sqlx::Connection;
use sqlx::mysql::MySqlConnection;
use std::io::{BufRead, BufReader};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::Duration;

const MODE: &str = "LEFTOVER_CHILD_MODE";

/// Not a test of its own: one test run that creates a database and ends the way `LEFTOVER_CHILD_MODE` says.
#[tokio::test]
#[ignore = "helper, started by the tests below"]
async fn child_run() {
    let Ok(mode) = std::env::var(MODE) else {
        return;
    };
    let url = testdb::fresh_url().await;
    std::fs::write(testdb::temp_dir().join("data"), "x").unwrap();
    println!("folder={}", testdb::temp_dir().display());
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
fn run(mode: &str) -> (Run, String, PathBuf) {
    let mut child = Run(Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "child_run", "--ignored", "--nocapture"])
        .env(MODE, mode)
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap());
    let out = BufReader::new(child.0.stdout.take().unwrap());
    let mut lines = out.lines().map(Result::unwrap);
    let folder = lines
        .find_map(|l| l.split_once("folder=").map(|(_, path)| PathBuf::from(path)))
        .expect("the test run has a temporary folder");
    let database = lines
        .find_map(|l| l.split_once("database=").map(|(_, name)| name.to_string()))
        .expect("the test run created a database");
    // Keep reading so that the run never writes into a closed pipe.
    std::thread::spawn(move || lines.for_each(drop));
    (child, database, folder)
}

fn finished(mode: &str) -> (String, PathBuf) {
    let (mut child, database, folder) = run(mode);
    child.0.wait().unwrap();
    (database, folder)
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
    let (database, folder) = finished("finish");
    assert!(!exists(&database).await, "{database} is still there");
    assert!(!folder.exists(), "{folder:?} is still there");
}

#[tokio::test]
async fn failed_run_leaves_no_database() {
    let (database, folder) = finished("fail");
    assert!(!exists(&database).await, "{database} is still there");
    assert!(!folder.exists(), "{folder:?} is still there");
}

#[tokio::test]
async fn next_run_removes_what_an_aborted_run_left_and_spares_a_running_one() {
    let (running, running_database, running_folder) = run("hang");
    let (mut aborted, aborted_database, aborted_folder) = run("hang");
    aborted.0.kill().unwrap();
    aborted.0.wait().unwrap();

    finished("finish");
    assert!(
        !exists(&aborted_database).await,
        "{aborted_database} of the aborted run is still there"
    );
    assert!(
        !aborted_folder.exists(),
        "{aborted_folder:?} of the aborted run is still there"
    );
    assert!(running_folder.join("data").exists());
    assert!(
        exists(&running_database).await,
        "{running_database} of a running test run was removed"
    );

    drop(running);
    finished("finish");
    assert!(!exists(&running_database).await);
    assert!(!running_folder.exists());
}

/// Databases of older test code carry no run: they go once they are old, never while they may be in use.
#[tokio::test]
async fn databases_without_a_run_are_removed_only_when_old() {
    let mut conn = server().await;
    let token = newsletter::links::new_token()
        .replace(['-', '_'], "x")
        .to_lowercase();
    let old = format!("t_{}", &token[..16]);
    let empty = format!("t_{}", &token[16..32]);
    for sql in [
        format!("CREATE DATABASE {old}"),
        format!("CREATE TABLE {old}.data (id INT)"),
        format!("CREATE DATABASE {empty}"),
    ] {
        sqlx::query(sqlx::AssertSqlSafe(sql))
            .execute(&mut conn)
            .await
            .unwrap();
    }
    let hours = Duration::from_secs(6 * 3600);
    testdb::sweep_unnamed(&mut conn, &old, hours).await;
    assert!(exists(&old).await, "a young database was removed");
    testdb::sweep_unnamed(&mut conn, &old, Duration::ZERO).await;
    assert!(!exists(&old).await, "{old} is still there");
    // Without tables there is no age: it may just have been created.
    testdb::sweep_unnamed(&mut conn, &empty, Duration::ZERO).await;
    assert!(exists(&empty).await);
    sqlx::query(sqlx::AssertSqlSafe(format!("DROP DATABASE {empty}")))
        .execute(&mut conn)
        .await
        .unwrap();
}
