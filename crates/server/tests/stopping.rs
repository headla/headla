//! The built `headla` binary stops in order when the system asks it to (issue #1472), also while it still starts (#1530, #1690): a start
//! that waits for another one, one in the middle of a migration, one that adds demo content, one whose blocking work hangs, and a stop when
//! nobody reads the output (#1721, `unread`).
//!
//! A new file: the closest tests are those of `binary.rs`, which hold what a process prints and answers, and that file has no room for these.
//! Windows has no SIGTERM.
#![cfg(unix)]

mod common;
#[path = "stopping/log.rs"]
mod log;
#[path = "stopping/open_requests.rs"]
mod open_requests;
#[path = "stopping/unread.rs"]
mod unread;

use common::running::{files_of, free_port, Ended, Running, START};
use common::wait::{held, until_async};
use headla_testkit::wait::wait_for_lock_waiters;
use headla_testkit::Env;
use sqlx::AssertSqlSafe;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::process::Command;
use std::sync::mpsc::channel;
use std::time::Duration;

/// Without a handler SIGTERM ends a process with no exit code, and process 1 of a container ignores it (issue #1472).
#[tokio::test]
async fn a_server_and_a_worker_stop_in_order_on_sigterm_as_on_ctrl_c() {
    headla_testkit::with_env(false, |env| async move {
        let port = free_port();
        let serve = ["serve", "--port", &port.to_string()];
        for args in [&serve[..], &["worker"]] {
            for signal in ["-TERM", "-INT"] {
                let running = Running::start(args, &env.schema, &[]);
                if args[0] == "serve" {
                    running.answers_at(port);
                }
                let ended = running.stopped_by(signal);
                let (status, said) = (ended.status, ended.said);
                assert_eq!(status.code(), Some(0), "{args:?} {signal}: {status}");
                // The log says how it started: without TLS here.
                let started = format!("event=sys_startup what={} ", args[0]);
                let in_log = |l: &String| l.contains(&started) && l.contains(" tls=false ");
                assert!(said.iter().any(in_log), "{said:?}");
            }
        }
        // Issue #1530: a start that waits for the setup lock of another start also ends on a signal, with code 0.
        let mut holder = env.db.pool.acquire().await.expect("a connection");
        let lock = sqlx::query("SELECT pg_advisory_lock(7212024)");
        lock.execute(&mut *holder).await.expect("the lock is taken");
        for args in [&serve[..], &["worker"]] {
            let waiting = Running::spawn(args, &env.schema, &[]);
            assert!(waits_for_the_setup_lock(&env, &waiting.name).await);
            let what = format!("{args:?} while starting");
            waiting
                .stopped_by("-TERM")
                .in_order_before_it_was_ready(&what);
        }
        let _ = std::fs::remove_dir_all(files_of(&env.schema));
    })
    .await;
}

/// Wait until the process whose connections are called `name` waits for the lock `headla-db` takes in `pool.rs` (`SETUP_LOCK`).
async fn waits_for_the_setup_lock(env: &Env, name: &str) -> bool {
    until_async(START.as_secs(), || async {
        let waiting: bool = sqlx::query_scalar(
            "SELECT EXISTS (SELECT FROM pg_locks l JOIN pg_stat_activity a USING (pid)
             WHERE a.datname = current_database() AND a.application_name = $1
               AND l.locktype = 'advisory' AND NOT l.granted AND l.classid = 0 AND l.objid = 7212024)",
        )
        .bind(name)
        .fetch_one(&env.db.pool)
        .await
        .expect("the locks can be read");
        held(waiting)
    })
    .await
}

/// Wait until the database has no connection called `name`: it ends the work of a process that is gone a moment later.
async fn has_no_connection_left(env: &Env, name: &str) -> bool {
    until_async(START.as_secs(), || async {
        let gone: bool = sqlx::query_scalar(
            "SELECT NOT EXISTS (SELECT FROM pg_stat_activity
             WHERE datname = current_database() AND application_name = $1)",
        )
        .bind(name)
        .fetch_one(&env.db.pool)
        .await
        .expect("the connections can be read");
        held(gone)
    })
    .await
}

/// The number of Headla's tables in `schema`.
async fn tables_in(env: &Env, schema: &str) -> i64 {
    sqlx::query_scalar(
        "SELECT count(*) FROM information_schema.tables WHERE table_schema = $1 AND table_name LIKE 'headla\\_%'",
    )
    .bind(schema)
    .fetch_one(&env.db.pool)
    .await
    .expect("the tables can be counted")
}

/// Issue #1690: a migration that a stop cuts is rolled back. Closest test: `a_server_and_a_worker_stop_in_order_on_sigterm_as_on_ctrl_c`,
/// whose project has every migration before the binary starts.
#[tokio::test]
async fn a_stop_in_the_middle_of_a_migration_leaves_nothing_of_it_and_the_next_start_succeeds() {
    headla_testkit::with_env(false, |env| async move {
        let schema = format!("{}_cut", env.schema);
        let make = AssertSqlSafe(format!("CREATE SCHEMA {schema}"));
        sqlx::query(make).execute(&env.db.pool).await.expect("made");
        // The last table the migration makes, made here and not committed: the migration stops at it until this transaction ends.
        let mut holder = env.db.pool.begin().await.expect("a transaction");
        let table = AssertSqlSafe(format!("CREATE TABLE {schema}.headla_role_policies ()"));
        sqlx::query(table)
            .execute(&mut *holder)
            .await
            .expect("held");
        let args = ["serve", "--port", "0", "--no-workers"];
        let cut = Running::spawn(&args, &schema, &[]);
        let name = cut.name.clone();
        wait_for_lock_waiters(&mut holder, 1, START).await;
        cut.stopped_by("-TERM")
            .in_order_before_it_was_ready("in a migration");
        holder.rollback().await.expect("let go");

        assert!(has_no_connection_left(&env, &name).await);
        assert_eq!(tables_in(&env, &schema).await, 0);
        let next = Running::start(&args, &schema, &[]);
        assert!(tables_in(&env, &schema).await > 0);
        // The start is complete: it also set up what comes after the migrations.
        let files = AssertSqlSafe(format!(
            "SELECT count(*) FROM {schema}.headla_collections WHERE collection = 'files'"
        ));
        let files: i64 = sqlx::query_scalar(files)
            .fetch_one(&env.db.pool)
            .await
            .expect("the collections can be read");
        assert_eq!(files, 1);
        assert_eq!(next.stopped_by("-TERM").status.code(), Some(0));
        headla_testkit::drop_schema(&schema).await;
        let _ = std::fs::remove_dir_all(files_of(&schema));
    })
    .await;
}

/// Start a demo in the project of `env`, ask it to stop while it adds the content, and let it go on: the content fails when it `fails`.
async fn stopped_while_demo_content_is_added(env: &Env, fails: bool) -> Ended {
    // The first table of the content is made after the accounts. Made here and not committed, it holds the start there.
    let mut holder = env.db.pool.begin().await.expect("a transaction");
    sqlx::query("CREATE TABLE articles ()")
        .execute(&mut *holder)
        .await
        .expect("held");
    let args = ["serve", "--demo", "--port", "0", "--no-workers"];
    let seeding = Running::spawn(&args, &env.schema, &[]);
    wait_for_lock_waiters(&mut holder, 1, START).await;
    seeding.signal("-TERM");
    // Time for the signal to arrive: the start has to go on although it was asked to stop.
    tokio::time::sleep(Duration::from_millis(500)).await;
    // A table that stays cannot be made again.
    let let_go = if fails {
        holder.commit().await
    } else {
        holder.rollback().await
    };
    let_go.expect("let go");
    let ended = seeding.ended();
    let _ = std::fs::remove_dir_all(files_of(&env.schema));
    ended
}

/// The demo administrator can sign in with the password that the process showed.
async fn shows_a_login_that_works(env: &Env, ended: &Ended) {
    let login = ended
        .said
        .iter()
        .find(|l| l.contains("admin@example.com"))
        .unwrap_or_else(|| panic!("no login was shown: {:?}", ended.said));
    let password = login.split_whitespace().last().unwrap_or_default();
    let admin = env.caller("admin@example.com", password).await;
    assert!(admin.is_ok(), "{admin:?}");
}

/// Issue #1690: the demo accounts exist as soon as their first rows are saved, and the next start makes no new ones, so a stop while the
/// demo content is added waits until it is complete and the logins are shown. Closest test: `demo_mode.rs`, whose starts get no signal.
#[tokio::test]
async fn a_stop_while_demo_content_is_added_still_shows_logins_that_work() {
    headla_testkit::with_env(false, |env| async move {
        let ended = stopped_while_demo_content_is_added(&env, false).await;
        ended.in_order_before_it_was_ready("while demo content is added");
        shows_a_login_that_works(&env, &ended).await;
        let complete: bool = sqlx::query_scalar("SELECT seeded FROM headla_settings")
            .fetch_one(&env.db.pool)
            .await
            .expect("the project row");
        assert!(complete);
    })
    .await;
}

/// Issue #1690: demo content that fails leaves a project that no later start completes, so a stop must not hide the error. Closest test:
/// the one above; its content is completed, and one project cannot hold both ends.
#[tokio::test]
async fn demo_content_that_fails_after_a_stop_was_asked_ends_the_start_with_its_error() {
    headla_testkit::with_env(false, |env| async move {
        let ended = stopped_while_demo_content_is_added(&env, true).await;
        assert_eq!(ended.status.code(), Some(1), "{:?}", ended.said);
        let why = |l: &String| l.starts_with("seeding demo content failed");
        assert!(ended.said.iter().any(why), "{:?}", ended.said);
        shows_a_login_that_works(&env, &ended).await;
    })
    .await;
}

/// Issue #1690: work on a blocking thread cannot be cut (a slow name lookup of the database host, say) and must not hold the exit. Here it
/// is the read of a certificate file that never gets an end. Closest test: `a_server_and_a_worker_stop_in_order_on_sigterm_as_on_ctrl_c`,
/// whose processes have no blocking work left when they stop.
#[test]
fn a_stop_does_not_wait_for_blocking_work_that_hangs() {
    for args in [&["serve", "--port", "0"][..], &["worker"]] {
        let pipe = files_of(&format!("headla-pipe-{}-{}", std::process::id(), args[0]));
        let made = Command::new("mkfifo").arg(&pipe).status();
        assert!(made.expect("mkfifo runs").success());
        // A database that agrees to TLS and says no more: the process then reads the certificate authority to trust.
        let database = TcpListener::bind("127.0.0.1:0").expect("a free port");
        let port = database.local_addr().expect("its address").port();
        std::thread::spawn(move || {
            let (mut connection, _) = database.accept().expect("a connection");
            let mut request = [0; 8];
            connection.read_exact(&mut request).expect("asks for TLS");
            connection.write_all(b"S").expect("agreed");
            // Keeps the connection open until the process is gone.
            let _ = connection.read_to_end(&mut Vec::new());
        });
        // Opening a pipe to write waits until somebody reads it.
        let (send, opened) = channel();
        let writer = pipe.clone();
        std::thread::spawn(move || send.send(std::fs::File::options().write(true).open(writer)));

        let url = format!("postgres://headla@127.0.0.1:{port}/headla");
        let file = pipe.to_string_lossy().into_owned();
        let more = [("DATABASE_URL", &*url), ("DATABASE_CA_FILE", &*file)];
        let hanging = Running::spawn(args, "headla_pipe", &more);
        let open = opened.recv_timeout(START).expect("the file is read");
        let ended = hanging.stopped_by("-TERM");
        ended.in_order_before_it_was_ready(&format!("{args:?} with a read that hangs"));
        drop(open);
        let _ = std::fs::remove_file(&pipe);
    }
}
