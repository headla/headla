//! A stop of a server whose output nobody reads any more (issue #1721), as after `headla serve | head`, and a start whose output is closed
//! before its first line (issue #1813).
//!
//! Closest test: `a_stop_answers_the_open_requests_refuses_new_ones_and_does_not_wait_for_ever`, whose helper reads the output to its end
//! on purpose, so its server never meets a closed pipe.

use super::common::running::{files_of, free_port, Ended, Running, START};
use super::common::wait::{held, until_async};
use super::open_requests::{finished, open_request, until_refused, SIGN_IN};
use std::net::TcpStream;

/// The process on the project in `schema` ended with code 0; its files are removed.
fn in_order(ended: &Ended, schema: &str) {
    assert_eq!(ended.status.code(), Some(0), "{:?}", ended.said);
    let _ = std::fs::remove_dir_all(files_of(schema));
}

#[tokio::test]
async fn a_stop_answers_the_open_requests_also_when_nobody_reads_the_output() {
    headla_testkit::with_env(true, |env| async move {
        let port = free_port();
        let args = ["serve", "--port", &port.to_string(), "--no-workers"];
        let server = Running::unread(&args, &env.schema);
        let open = open_request(port, "/auth/login", SIGN_IN);
        server.signal("-TERM");
        until_refused(port);
        let answer = finished(open, SIGN_IN);
        assert!(answer.starts_with("HTTP/1.1 401"), "{answer:?}");
        in_order(&server.ended(), &env.schema);
    })
    .await;
}

/// Issue #1813: the logins are shown before the demo content is added, so a start that ended at the closed output left a project that no
/// later start completes. The log is closed too, as after `2>&1 | head`, and without Redis there is a warning to write to it. Closest test:
/// the one above, whose output is open until the server is ready.
#[tokio::test]
async fn a_demo_start_whose_output_is_closed_completes_the_demo_and_stops_in_order() {
    headla_testkit::with_env(false, |env| async move {
        let port = free_port();
        let shown = port.to_string();
        let args = ["serve", "--demo", "--port", &shown, "--no-workers"];
        let no_redis = [("REDIS_URL", "redis://127.0.0.1:1")];
        let server = Running::unheard(&args, &env.schema, &no_redis, false);
        let listens = until_async(START.as_secs(), || async {
            held(TcpStream::connect(("127.0.0.1", port)).is_ok())
        })
        .await;
        assert!(listens, "the start ended or hangs");
        let ping = server.get(port, "/server/ping");
        assert!(ping.starts_with("HTTP/1.1 200"), "{ping}");
        let complete: bool = sqlx::query_scalar(
            "SELECT seeded AND EXISTS (SELECT FROM articles) FROM headla_settings",
        )
        .fetch_one(&env.db.pool)
        .await
        .expect("the project row");
        assert!(complete);
        in_order(&server.stopped_by("-TERM"), &env.schema);
    })
    .await;
}

/// Issue #1813, the start lines of a worker. Closest test: the one above; a worker listens on no port, so its log says when it runs.
#[tokio::test]
async fn a_worker_whose_output_is_closed_runs_and_stops_in_order() {
    headla_testkit::with_env(false, |env| async move {
        let mut worker = Running::unheard(&["worker"], &env.schema, &[], true);
        worker.until_it_says("event=sys_startup what=worker ");
        in_order(&worker.stopped_by("-TERM"), &env.schema);
    })
    .await;
}
