//! The nightly clean-up (`JobRepository::clean_up`) answers how many rows it removed in all: the sent message ids, the used or
//! expired links, the timed-out sessions and the spent refresh tokens it forgot (issues #79 and #853). Each kind has a different
//! number of old rows here, so a total that adds them wrongly cannot match.
//!
//! The closest test is `the_cleanup_forgets_what_is_old_and_keeps_what_is_fresh` in `crates/server/tests/retention.rs`, which
//! runs the same clean-up. It cannot be extended: it lives in the server crate, and the merge gate's mutation testing runs only
//! the tests of the crate it mutates (here `headla-db`); it also has one old row of each kind, so a wrong sum can still match.

mod common;

use common::config;
use headla_db::{Db, JobRepository, PgJobRepository};

/// Run each statement on the test schema.
async fn run(db: &Db, statements: &[&str]) {
    for sql in statements {
        sqlx::query(sqlx::AssertSqlSafe(*sql))
            .execute(&db.pool)
            .await
            .unwrap();
    }
}

#[tokio::test]
async fn the_cleanup_answers_the_sum_of_every_kind_it_removed() {
    if std::env::var("HEADLA_SKIP_INTEGRATION").as_deref() == Ok("1") {
        return;
    }
    let schema = format!("headla_it_clean_up_{}", std::process::id());
    let (db, _, guard) = Db::connect(&config(&schema))
        .await
        .expect("PostgreSQL (DATABASE_URL)");
    guard.release().await;
    let old = "now() - interval '30 days'";
    run(&db, &[
        "INSERT INTO headla_users (id, email, password_hash) VALUES ('u1', 'ann@example.com', 'x')",
        // Two old message ids and a fresh one.
        &format!("INSERT INTO headla_processed_messages (consumer, message_id, processed) VALUES ('mail.send', 'm1', {old}), ('mail.send', 'm2', {old}), ('mail.send', 'm3', now())"),
        // Three old links and a fresh one.
        &format!("INSERT INTO headla_one_time_tokens (token_hash, user_id, purpose, expires) VALUES ('l1', 'u1', 'reset', {old}), ('l2', 'u1', 'reset', {old}), ('l3', 'u1', 'invite', {old}), ('l4', 'u1', 'reset', now() + interval '1 hour')"),
        // One timed-out session and a live one.
        &format!("INSERT INTO headla_sessions (token_hash, id, user_id, expires, absolute_until, token_version) VALUES ('s1', 's1', 'u1', {old}, {old}, 0), ('s2', 's2', 'u1', now() + interval '1 hour', now() + interval '1 day', 0)"),
        // Two spent tokens past the longest idle timeout and a day (720 + 24 hours), and one inside it.
        "INSERT INTO headla_spent_tokens (token_hash, ended, spent_at) VALUES ('t1', true, now() - interval '745 hours'), ('t2', false, now() - interval '800 hours'), ('t3', true, now() - interval '743 hours')",
    ])
    .await;
    let jobs = PgJobRepository {
        db: db.clone(),
        queue: headla_core::queue_name(Some(&schema)),
    };
    let gone = jobs.clean_up(7).await.expect("the clean-up");
    db.drop_schema().await;
    assert_eq!(
        gone,
        2 + 3 + 1 + 2,
        "2 message ids, 3 links, 1 session, 2 spent tokens (no finished job)"
    );
}
