//! What the Jobs page and the health panel read (`JobRepository::list` and `JobRepository::stats`) in the database crate itself: a page of
//! this project's jobs with how many there are in all, and the counts by state.
//!
//! The closest test is `the_cleanup_answers_the_sum_of_every_kind_it_removed` in `clean_up.rs`, which has a job repository too. It cannot be
//! extended: it holds that no job is there. The tests of these reads over HTTP are in the server crate (`crates/server/tests/jobs.rs`), and
//! the merge gate's mutation testing runs only the tests of the crate it mutates (here `headla-db`).

mod common;
#[path = "common/schema.rs"]
mod schema;

use headla_core::{queue_name, JobFilter, JobStats};
use headla_db::{JobRepository, PgJobRepository};
use schema::schema;

/// Six jobs of the queue `$1`: two that wait, one that runs, one that failed for good, one that was cancelled and one that is done.
const JOBS: &str = r#"INSERT INTO apalis.jobs (id, job_type, job, status, attempts, max_attempts, last_result, done_at)
    SELECT $1 || n, $1, convert_to('{"name": "' || name || '", "version": 1, "payload": {}}', 'UTF8'), status, attempts, 3, result, done
    FROM (VALUES (1, 'mail.send', 'Pending', 0, NULL::jsonb, NULL::timestamptz), (2, 'webhook.send', 'Failed', 1, NULL, now()),
        (3, 'mail.send', 'Running', 1, NULL, NULL), (4, 'mail.send', 'Failed', 3, NULL, now()),
        (5, 'mail.send', 'Killed', 0, '{"Err": "Cancelled by a person"}', now()), (6, 'mail.send', 'Done', 1, NULL, now()))
        AS job (n, name, status, attempts, result, done)"#;

#[tokio::test]
async fn the_jobs_are_listed_by_page_and_counted_by_state() {
    let Some(db) = schema("job_reads").await else {
        return;
    };
    let queue = queue_name(db.pg_schema.as_deref());
    let jobs = PgJobRepository {
        db: db.clone(),
        queue: queue.clone(),
    };
    let made = sqlx::query(JOBS).bind(&queue).execute(&db.pool).await;
    let mails = JobFilter {
        state: None,
        name: Some("mail.send".into()),
        limit: 2,
        offset: 1,
    };
    let page = jobs.list(&mails).await;
    let stats = jobs.stats().await;
    db.drop_schema().await;
    made.unwrap();
    let (page, total) = page.unwrap();
    let page: Vec<_> = page.into_iter().map(|j| (j.id, j.state)).collect();
    let job = |n: u8, state: &str| (format!("{queue}{n}"), state.to_string());
    assert_eq!(page, [job(5, "cancelled"), job(4, "failed")]);
    assert_eq!(total, 5, "every mail, beyond the page");
    let counted = JobStats {
        queued: 2,
        running: 1,
        failed: 1,
        cancelled: 1,
        done_24h: 1,
        failed_24h: 1,
    };
    assert_eq!(stats.unwrap(), counted);
}
