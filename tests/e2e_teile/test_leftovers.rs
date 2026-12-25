//! A test run that is killed leaves no test server behind, and these tests leave nothing of it either.

use super::*;
use sqlx::Connection;
use sqlx::mysql::MySqlConnection;
use std::io::{BufRead, BufReader};
use std::path::PathBuf;

const MODE: &str = "LEFTOVER_CHILD_SERVER";
/// The other way the end-to-end tests start the program (`removed_variables`).
const FORMER_VARIABLES: &str = "former-variables";

/// Not a test of its own: one test run that starts the program and never ends.
#[tokio::test]
#[ignore = "helper, started by the tests below"]
async fn child_server() {
    let Ok(mode) = std::env::var(MODE) else {
        return;
    };
    let (_server, base, db) = if mode == FORMER_VARIABLES {
        let db = testdb::fresh_url().await;
        let port = free_port();
        let base = format!("http://127.0.0.1:{port}");
        let server = removed_variables::start_with_former_variables(&db, port, &base);
        for _ in 0..1200 {
            if reqwest::get(format!("{base}/healthz")).await.is_ok() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        (server, base, db)
    } else {
        let app = start().await;
        (app._child, app.base, app.db)
    };
    println!("folder={}", testdb::temp_dir().display());
    println!("database={}", db.rsplit('/').next().unwrap());
    println!("server={base}");
    tokio::time::sleep(Duration::from_secs(600)).await;
}

/// Kills a test run while its server is up: the server has to end, and nothing of the run may stay.
async fn kill_a_test_run(mode: &str) {
    let mut run = Proc(
        Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "test_leftovers::child_server",
                "--ignored",
                "--nocapture",
            ])
            .env(MODE, mode)
            .stdout(Stdio::piped())
            .spawn()
            .expect("test run"),
    );
    let mut lines = BufReader::new(run.0.stdout.take().unwrap())
        .lines()
        .map(Result::unwrap);
    let mut value = |key: &str| {
        lines
            .find_map(|l| l.split_once(key).map(|(_, v)| v.to_string()))
            .expect("output of the test run")
    };
    let folder = PathBuf::from(value("folder="));
    let database = value("database=");
    let base = value("server=");
    let health = format!("{base}/healthz");
    assert!(reqwest::get(&health).await.is_ok(), "program answers");

    // SIGKILL: no destructor of the test run gets a chance.
    run.0.kill().unwrap();
    run.0.wait().unwrap();
    let mut ended = false;
    for _ in 0..50 {
        if reqwest::get(&health).await.is_err() {
            ended = true;
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert!(ended, "{base} still answers after its test run was killed");

    // What the killed run left goes now, not only when the next run starts.
    let server = env("TEST_DATABASE_URL");
    let mut conn = MySqlConnection::connect(server.trim_end_matches('/'))
        .await
        .unwrap();
    testdb::sweep_dead_runs(&mut conn).await;
    let left: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM information_schema.schemata WHERE schema_name = ?",
    )
    .bind(&database)
    .fetch_one(&mut conn)
    .await
    .unwrap();
    assert_eq!(left, 0, "{database} of the killed test run is still there");
    assert!(
        !folder.exists(),
        "{folder:?} of the killed test run is still there"
    );
}

#[tokio::test]
async fn killed_test_run_leaves_no_server() {
    kill_a_test_run("usual").await;
}

#[tokio::test]
async fn killed_test_run_leaves_no_server_with_former_variables() {
    kill_a_test_run(FORMER_VARIABLES).await;
}

/// A start of the program that bypasses `program_command` would not name its parent and outlive a killed run.
#[test]
fn every_start_of_the_program_names_its_parent() {
    let tests = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests");
    let mut sources = vec![tests.join("e2e.rs")];
    sources.extend(
        std::fs::read_dir(tests.join("e2e_teile"))
            .unwrap()
            .map(|e| e.unwrap().path()),
    );
    let start = ["env!(\"CARGO_BIN_", "EXE_newsletter\")"].concat();
    let found: usize = sources
        .iter()
        .map(|p| std::fs::read_to_string(p).unwrap().matches(&start).count())
        .sum();
    assert_eq!(found, 1, "start the program with program_command()");
}
