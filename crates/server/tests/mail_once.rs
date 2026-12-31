//! A message is sent once, however often its job runs (issue #70; microservices.io, "Pattern:
//! Idempotent Consumer"; RFC 5322 section 3.6.4, `Message-ID`): the queue delivers at least once,
//! so a job whose worker stopped after the message was sent runs again. The sent id is recorded in
//! PostgreSQL, the repeated run sends nothing, and the id is the message's `Message-ID`.

mod common;

use common::mails;
use common::wait::{seen, until_async};
use headla_jobs::Queue;
use headla_mail::{OutgoingMail, SendMail};
use headla_testkit::{with_env, Env};

fn job(env: &Env, id: &str) -> SendMail {
    let mail = OutgoingMail::new("ann@example.com", "test", &[("project", "Shop")]);
    SendMail::seal(&mail, env.mailer.jobs_box(), id).unwrap()
}

async fn recorded(env: &Env) -> i64 {
    sqlx::query_scalar(
        "SELECT count(*) FROM headla_processed_messages WHERE consumer = 'mail.send'",
    )
    .fetch_one(&env.db.pool)
    .await
    .unwrap()
}

#[tokio::test]
async fn the_same_job_run_twice_sends_one_message() {
    with_env(false, |env| async move {
        let first = job(&env, "7c1e9a");
        env.mailer.deliver(first.clone()).await.unwrap();
        env.mailer.deliver(first).await.unwrap();
        let sent = env.mails();
        assert_eq!(sent.len(), 1, "one message for two runs: {sent:?}");
        assert!(
            sent[0].contains("Message-ID: <7c1e9a@localhost>"),
            "{}",
            sent[0]
        );
        assert_eq!(recorded(&env).await, 1, "the sent id is in the database");
        // Another id is another message.
        env.mailer.deliver(job(&env, "5d2f00")).await.unwrap();
        assert_eq!(env.mails().len(), 2, "another id is another message");
    })
    .await;
}

#[tokio::test]
async fn a_job_the_queue_delivers_twice_sends_once_and_keeps_its_five_tries() {
    with_env(false, |env| async move {
        let queue: &Queue = &env.queue;
        // The same message queued twice, as the queue does when a worker died before it marked
        // the job done: two jobs, one message id.
        queue.enqueue(&job(&env, "aa11bb")).await.unwrap();
        queue.enqueue(&job(&env, "aa11bb")).await.unwrap();
        let workers = env.mail_workers();
        mails(&env, 1).await;
        let done = wait_for_done(&env, 2).await;
        workers.stop().await;
        assert_eq!(done, 2, "both jobs finished");
        assert_eq!(env.mails().len(), 1, "and one message was sent");
        let attempts: Vec<(i32,)> =
            sqlx::query_as("SELECT max_attempts FROM apalis.jobs WHERE job_type = $1")
                .bind(queue.name())
                .fetch_all(&env.db.pool)
                .await
                .unwrap();
        assert!(attempts.iter().all(|a| a.0 == 5), "{attempts:?}");
    })
    .await;
}

/// Wait until `n` jobs of the queue are done, at most 10 seconds.
async fn wait_for_done(env: &Env, n: i64) -> i64 {
    until_async(10, || async {
        let done: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM apalis.jobs WHERE job_type = $1 AND status = 'Done'",
        )
        .bind(env.queue.name())
        .fetch_one(&env.db.pool)
        .await
        .unwrap();
        seen(done, done >= n)
    })
    .await
}

/// The window that is left (issue #117; microservices.io, "Pattern: Idempotent Consumer"; RFC 5321
/// section 4.5.4.1: a second delivery after a lost acknowledgement is possible): the message is
/// marked as being sent in PostgreSQL before the transport is called. A run that finds a young mark
/// waits; one that finds an old mark that was never finished knows the message may have been
/// delivered and takes it over.
#[tokio::test]
async fn the_mark_made_before_the_send_is_fresh_then_in_flight_then_taken_over_when_old_then_done()
{
    use headla_core::Claim;
    use std::time::Duration;
    with_env(false, |env| async move {
        let store = &env.repos.processed;
        let wait = Duration::from_secs(3600);
        assert_eq!(store.begin("mail.send", "w1", wait).await, Ok(Claim::Fresh));
        assert!(!store.seen("mail.send", "w1").await.unwrap(), "marked, not sent to the end");
        assert_eq!(store.begin("mail.send", "w1", wait).await, Ok(Claim::InFlight));
        // The run that made the mark is gone: the mark is older than the wait, the message may have
        // been delivered, and exactly one of two runs that look at the same moment takes it over.
        sqlx::query("UPDATE headla_processed_messages SET processed = now() - interval '2 minutes' WHERE message_id = 'w1'")
            .execute(&env.db.pool)
            .await
            .unwrap();
        let one_minute = Duration::from_secs(60);
        let (a, b) = tokio::join!(
            store.begin("mail.send", "w1", one_minute),
            store.begin("mail.send", "w1", one_minute)
        );
        let mut claims = [a.unwrap(), b.unwrap()];
        claims.sort_by_key(|c| format!("{c:?}"));
        assert_eq!(claims, [Claim::InFlight, Claim::MaybeDone], "one run takes it over");
        store.record("mail.send", "w1").await.unwrap();
        assert_eq!(store.begin("mail.send", "w1", Duration::ZERO).await, Ok(Claim::Done));
        // A failed send takes its mark away, so the retry is fresh; a sent message stays sent.
        assert_eq!(store.begin("mail.send", "w2", wait).await, Ok(Claim::Fresh));
        store.release("mail.send", "w2").await.unwrap();
        assert_eq!(store.begin("mail.send", "w2", wait).await, Ok(Claim::Fresh));
        store.release("mail.send", "w1").await.unwrap();
        assert!(store.seen("mail.send", "w1").await.unwrap());
    })
    .await;
}

#[tokio::test]
async fn a_message_whose_run_stopped_after_the_send_is_sent_again_only_when_its_mark_is_old() {
    with_env(false, |env| async move {
        let job = job(&env, "stop01");
        // The run sent the message and stopped before the record: only the mark is left.
        env.mailer.deliver(job.clone()).await.unwrap();
        sqlx::query("UPDATE headla_processed_messages SET state = 'sending' WHERE message_id = 'stop01'")
            .execute(&env.db.pool)
            .await
            .unwrap();
        let soon = env.mailer.deliver(job.clone()).await;
        assert!(soon.is_err(), "a young mark means it may still be sending: wait");
        assert_eq!(env.mails().len(), 1, "nothing sent while the mark is young");
        sqlx::query("UPDATE headla_processed_messages SET processed = now() - interval '5 minutes' WHERE message_id = 'stop01'")
            .execute(&env.db.pool)
            .await
            .unwrap();
        env.mailer.deliver(job).await.unwrap();
        let sent = env.mails();
        assert_eq!(sent.len(), 2, "the old mark means it may have been lost: sent again");
        assert!(sent.iter().all(|m| m.contains("Message-ID: <stop01@localhost>")), "same id");
        assert_eq!(recorded(&env).await, 1, "and recorded as sent at last");
    })
    .await;
}
