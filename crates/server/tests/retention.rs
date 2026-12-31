//! What is kept only while it is useful goes when it is not (issue #79; ASVS 5.0.0 V14.1.2: each
//! protection level has documented retention; OWASP Logging Cheat Sheet, "Disposal of logs"): the
//! nightly clean-up forgets finished jobs, the ids of sent messages, links that expired or were used,
//! sessions that timed out and spent refresh tokens, and leaves everything that is still fresh.

mod common;

use common::wait::{seen, until_async};
use headla::{jobs, start, Config};
use headla_db::Repositories;
use headla_jobs::RunConfig;
use headla_services::activity::export::Settings;
use headla_testkit::{with_env, Env};

async fn count(env: &Env, table: &'static str) -> i64 {
    sqlx::query_scalar(sqlx::AssertSqlSafe(format!("SELECT count(*) FROM {table}")))
        .fetch_one(&env.db.pool)
        .await
        .unwrap()
}

#[tokio::test]
async fn the_cleanup_forgets_what_is_old_and_keeps_what_is_fresh() {
    with_env(true, |env| async move {
        let user: String = sqlx::query_scalar("SELECT id FROM headla_users WHERE email = 'editor@example.com'")
            .fetch_one(&env.db.pool)
            .await
            .unwrap();
        for (id, age) in [("old", 30), ("fresh", 0)] {
            sqlx::query("INSERT INTO headla_processed_messages (consumer, message_id, processed) VALUES ('mail.send', $1, now() - make_interval(days => $2))")
                .bind(id)
                .bind(age)
                .execute(&env.db.pool)
                .await
                .unwrap();
            sqlx::query("INSERT INTO headla_one_time_tokens (token_hash, user_id, purpose, expires) VALUES ($1, $2, 'reset', now() - make_interval(days => $3) + interval '10 minutes')")
                .bind(id)
                .bind(&user)
                .bind(age)
                .execute(&env.db.pool)
                .await
                .unwrap();
            sqlx::query("INSERT INTO headla_sessions (token_hash, id, user_id, expires, absolute_until, token_version) VALUES ($1, $1, $2, now() - make_interval(days => $3), now() - make_interval(days => $3), 0)")
                .bind(id)
                .bind(&user)
                .bind(age)
                .execute(&env.db.pool)
                .await
                .unwrap();
        }
        // Issue #853: a spent refresh token is kept a day past the longest idle timeout (720 hours).
        for (hash, hours) in [("spent-old", 745), ("spent-fresh", 743)] {
            sqlx::query("INSERT INTO headla_spent_tokens (token_hash, ended, spent_at) VALUES ($1, true, now() - make_interval(hours => $2))")
                .bind(hash)
                .bind(hours)
                .execute(&env.db.pool)
                .await
                .unwrap();
        }
        let before = (count(&env, "headla_processed_messages").await, count(&env, "headla_one_time_tokens").await, count(&env, "headla_sessions").await);
        let gone = env.repos.jobs.clean_up(7).await.unwrap();
        assert_eq!(gone, 4, "the old message id, link, session and spent token");
        let after = (count(&env, "headla_processed_messages").await, count(&env, "headla_one_time_tokens").await, count(&env, "headla_sessions").await);
        assert_eq!((before.0 - after.0, before.1 - after.1, before.2 - after.2), (1, 1, 1));
        let fresh: i64 = sqlx::query_scalar("SELECT count(*) FROM headla_processed_messages WHERE message_id = 'fresh'")
            .fetch_one(&env.db.pool)
            .await
            .unwrap();
        assert_eq!(fresh, 1);
        let spent: Vec<String> = sqlx::query_scalar("SELECT token_hash FROM headla_spent_tokens ORDER BY 1")
            .fetch_all(&env.db.pool)
            .await
            .unwrap();
        assert_eq!(spent, ["old", "spent-fresh"], "the removed session's token is spent now; the fresh one stays");
    })
    .await;
}

/// Issue #1502: the nightly job of the running server reads the sinks once at the start, so an entry a sink still waits for stays, also
/// when the file of a secret goes away later. Closest tests: the one above and
/// `an_entry_waits_for_the_export_before_retention_may_remove_it` in `log_export.rs`; both ask the repository and start no job.
#[tokio::test]
async fn the_retention_job_keeps_an_entry_that_a_sink_of_the_start_still_waits_for() {
    if std::env::var("HEADLA_SKIP_INTEGRATION").as_deref() == Ok("1") {
        return;
    }
    let read = |name: &str| (name == "HEADLA_LOG_EXPORT_FILE").then(|| "export.jsonl".to_string());
    for (log_export, kept) in [
        (Settings::collect(read, |_| None), 1),
        (Settings::default(), 0),
    ] {
        let base =
            Config::for_check(std::process::id(), &format!("retention{kept}"), false).unwrap();
        let started = start(&Config { log_export, ..base }).await.unwrap();
        sqlx::query("INSERT INTO headla_activity (action, collection, item, \"timestamp\") VALUES ('old', 'test', '1', now() - interval '9 days')")
            .execute(&started.db.pool)
            .await
            .unwrap();
        let queue = jobs::queue(&started);
        queue
            .enqueue(&jobs::ForgetActivity { days: 1 })
            .await
            .unwrap();
        let quick = RunConfig {
            poll: std::time::Duration::from_millis(200),
            ..RunConfig::default()
        };
        // The jobs of the server and no exporter: the sink has sent nothing yet.
        let workers = jobs::run_with(&started, jobs::registry(&started), vec![], &quick);
        let repos: &Repositories = &started.repos;
        let done = until_async(30, || async {
            let stats = repos.jobs.stats().await.unwrap();
            seen(stats.done_24h, stats.done_24h == 1)
        })
        .await;
        let left: i64 =
            sqlx::query_scalar("SELECT count(*) FROM headla_activity WHERE action = 'old'")
                .fetch_one(&started.db.pool)
                .await
                .unwrap();
        workers.stop().await;
        started.discard().await;
        assert_eq!((done, left), (1, kept));
    }
}
