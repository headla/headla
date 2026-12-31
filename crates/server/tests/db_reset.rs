//! `headla db reset` through the built binary, on a database of its own: it needs `HEADLA_DEV=1`, makes the database again and shows the
//! demo logins only when it added the demo content (issue #1690). It also completes the demo when nobody reads what it says (issue #1813).
//!
//! A new file: the closest test, `reset_gives_an_empty_database` in `crates/db/tests/reset.rs`, calls the function that drops the database,
//! and the server is not known there, so it sees neither the switch, the exit code nor the logins.

use headla_testkit::{database_url, with_env, Env};
use sqlx::{AssertSqlSafe, Connection};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// Where the project of a reset keeps its files.
fn files() -> PathBuf {
    std::env::temp_dir().join(format!("headla-reset-{}", std::process::id()))
}

/// `headla db reset` with `args` on the database at `url`. Nothing listens on port 1, so it never touches the cache of another test.
fn command(url: &str, dev: &str, args: &[&str]) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_headla"));
    command
        .args(["db", "reset"])
        .args(args)
        .env("DATABASE_URL", url)
        .env("HEADLA_DEV", dev)
        .env("REDIS_URL", "redis://127.0.0.1:1")
        .env("HEADLA_FILES_DIR", files())
        .env_remove("DB_SCHEMA")
        .env_remove("HEADLA_DEMO")
        .env_remove("HEADLA_DEMO_PASSWORD")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    command
}

/// Run that command: the exit code and what it printed for the person.
fn reset(url: &str, dev: &str, args: &[&str]) -> (Option<i32>, String) {
    let out = command(url, dev, args).output();
    let out = out.expect("the headla binary runs");
    let _ = std::fs::remove_dir_all(files());
    let printed = String::from_utf8_lossy(&out.stdout).into_owned();
    (out.status.code(), printed)
}

/// Run `headla db reset --demo` with both outputs closed before its first line: the exit code.
fn reset_unheard(url: &str) -> Option<i32> {
    let child = command(url, "1", &["--demo"]).spawn();
    let mut child = child.expect("the headla binary runs");
    drop((child.stdout.take(), child.stderr.take()));
    let status = child.wait().expect("it ends");
    let _ = std::fs::remove_dir_all(files());
    status.code()
}

/// The demo in the database at `url` was finished.
async fn has_a_complete_demo(url: &str) -> bool {
    let connected = sqlx::PgConnection::connect(url).await;
    let mut database = connected.expect("the new database");
    sqlx::query_scalar("SELECT seeded AND EXISTS (SELECT FROM articles) FROM headla_settings")
        .fetch_one(&mut database)
        .await
        .expect("the project row")
}

async fn is_there(env: &Env, database: &str) -> bool {
    sqlx::query_scalar("SELECT EXISTS (SELECT FROM pg_database WHERE datname = $1)")
        .bind(database)
        .fetch_one(&env.db.pool)
        .await
        .expect("the databases can be read")
}

#[tokio::test]
async fn db_reset_needs_the_development_switch_and_shows_the_logins_of_new_demo_content() {
    with_env(false, |env| async move {
        let name = format!("headla_it_db_reset_{}", std::process::id());
        let base = database_url();
        let (server, _) = base.rsplit_once('/').expect("a database in the address");
        let url = format!("{server}/{name}");

        let (code, printed) = reset(&url, "0", &["--demo"]);
        assert_eq!((code, printed.as_str()), (Some(2), ""));
        assert!(!is_there(&env, &name).await, "it touched the database");

        let (code, printed) = reset(&url, "1", &["--demo"]);
        assert_eq!(code, Some(0), "{printed}");
        let made = format!("Database \"{name}\" was dropped and created again, with fresh demo");
        let (logins, _) = printed.split_once(&made).unwrap_or_default();
        assert_eq!(logins.matches("admin@example.com").count(), 1, "{printed}");
        assert_eq!(printed.matches("Demo logins").count(), 1, "{printed}");

        let (code, printed) = reset(&url, "1", &[]);
        assert_eq!(code, Some(0), "{printed}");
        assert!(printed.contains("created again, empty"), "{printed}");
        assert!(!printed.contains("Demo logins"), "{printed}");

        assert_eq!(reset_unheard(&url), Some(0));
        assert!(has_a_complete_demo(&url).await);

        let drop = AssertSqlSafe(format!("DROP DATABASE \"{name}\" WITH (FORCE)"));
        let dropped = sqlx::query(drop).execute(&env.db.pool).await;
        dropped.expect("the database is dropped");
    })
    .await;
}

/// What the clients of [`server_without_tls`] sent: one entry for each connection, with what came after the question for TLS.
type Heard = Arc<Mutex<Vec<Vec<u8>>>>;

/// The question for TLS that a client of PostgreSQL sends before anything else (`SSLRequest`: its length 8, then its code 80877103).
const TLS_QUESTION: [u8; 8] = [0, 0, 0, 8, 4, 210, 22, 47];

fn hear(mut client: TcpStream) -> Vec<u8> {
    let limit = client.set_read_timeout(Some(Duration::from_secs(5)));
    limit.expect("a time limit");
    let mut first = [0; 8];
    if client.read_exact(&mut first).is_err() {
        return Vec::new();
    }
    if first != TLS_QUESTION {
        return first.to_vec();
    }
    let mut next = [0; 256];
    let read = client.write_all(b"N").and_then(|()| client.read(&mut next));
    next[..read.unwrap_or(0)].to_vec()
}

/// A server on this machine that answers "no TLS here" like a PostgreSQL without a certificate, and never lets anybody in: its port and
/// what it heard.
fn server_without_tls() -> (u16, Heard) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a free port");
    let port = listener.local_addr().expect("its address").port();
    let heard = Heard::default();
    let seen = heard.clone();
    std::thread::spawn(move || {
        for client in listener.incoming().flatten() {
            // Noted before the client learns that the connection ended.
            let mut seen = seen.lock().expect("not poisoned");
            let after = client.try_clone().map(hear).unwrap_or_default();
            seen.push(after);
        }
    });
    (port, heard)
}

/// Issue #1821: the settings are held to the rules of a start before the database is touched, so nothing goes in clear to another machine.
/// `hostaddr` leads the address of another machine to a server here, as a tunnel does. The closest test, the one above, resets a database
/// on this machine, where every mode is allowed; `a_remote_database_that_may_be_plain_stops_the_start_with_a_clear_message` starts Headla
/// and resets nothing.
#[test]
fn db_reset_holds_the_settings_to_the_rules_of_a_start_before_it_connects() {
    let (port, heard) = server_without_tls();
    let run = |host: &str, query: &str, seconds: &str| {
        let out = command(
            &format!("postgres://u:pw@{host}:{port}/h?{query}"),
            "1",
            &[],
        )
        .env("HEADLA_QUERY_SECONDS", seconds)
        .env_remove("HEADLA_ALLOW_PLAINTEXT")
        .env_remove("DATABASE_CA_FILE")
        .env_remove("PGSSLMODE")
        .output()
        .expect("the headla binary runs");
        let said = String::from_utf8_lossy(&out.stderr).into_owned();
        assert_eq!(out.status.code(), Some(1), "{said}");
        assert!(!said.contains("pw"), "the password is in: {said}");
        (said, std::mem::take(&mut *heard.lock().expect("heard")))
    };
    let remote = "db.example.com";

    let weak = "hostaddr=127.0.0.1&sslmode=verify-full&sslmode=disable";
    let (said, heard) = run(remote, weak, "30");
    assert!(
        said.contains("sslmode=disable") && said.contains("HEADLA_ALLOW_PLAINTEXT"),
        "{said}"
    );
    assert!(heard.is_empty(), "it connected: {heard:?}");

    // Without a mode the connection has to be encrypted: the server that cannot do that hears the question for TLS and nothing after it.
    let (said, heard) = run(remote, "hostaddr=127.0.0.1", "30");
    assert_eq!(heard, [Vec::<u8>::new()], "{said}");

    // Any other setting that stops a start stops it before the database is dropped, too.
    let (said, heard) = run("127.0.0.1", "sslmode=disable", "soon");
    assert!(said.contains("HEADLA_QUERY_SECONDS"), "{said}");
    assert!(heard.is_empty(), "it connected: {heard:?}");
}
