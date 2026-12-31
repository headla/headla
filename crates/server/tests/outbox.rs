//! The transactional outbox against real PostgreSQL (issue #69; microservices.io, "Pattern:
//! Transactional outbox"): a job, a message or an event that a change causes is written in the
//! same transaction as the change, so a rolled-back change queues nothing and a committed one
//! always queues; a relay moves the rows to the queue at least once, also when the queue could
//! not be written the first times.

mod common;

use async_trait::async_trait;
use common::mails;
use headla_core::{queue_name, ApiError, ApiResult, Audit, Caller, NewLink, PendingJob, User};
use headla_core::{OutboxEvent, OutboxStore};
use headla_events::names;
use headla_jobs::{Job, Relay, Rules};
use headla_services::users::Invite;
use headla_testkit::{with_env, Env, ADMIN_PW};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;
use std::time::Duration;

/// A job an event rule makes.
#[derive(Serialize, Deserialize)]
struct Notify {
    id: i64,
}
impl Job for Notify {
    const NAME: &'static str = "test.notify";
}

/// An outbox store whose queue is "down" for the first `failures` moves: it fails as the real
/// one does when the queue table can't be written, and leaves every row where it was.
struct Down {
    inner: Arc<dyn OutboxStore>,
    failures: AtomicU32,
}

#[async_trait]
impl OutboxStore for Down {
    async fn add(&self, jobs: Vec<PendingJob>) -> ApiResult<()> {
        self.inner.add(jobs).await
    }
    async fn forward(&self, batch: usize) -> ApiResult<usize> {
        if self.failures.load(Ordering::SeqCst) > 0 {
            self.failures.fetch_sub(1, Ordering::SeqCst);
            return Err(ApiError::internal("the queue is not reachable"));
        }
        self.inner.forward(batch).await
    }
    async fn claim_events(&self, n: usize, lease: Duration) -> ApiResult<Vec<OutboxEvent>> {
        self.inner.claim_events(n, lease).await
    }
    async fn finish_event(&self, id: &str, jobs: Vec<PendingJob>) -> ApiResult<()> {
        self.inner.finish_event(id, jobs).await
    }
    async fn pending(&self) -> ApiResult<u64> {
        self.inner.pending().await
    }
}

async fn count(env: &Env, sql: &'static str) -> i64 {
    sqlx::query_scalar(sql)
        .fetch_one(&env.db.pool)
        .await
        .unwrap()
}

/// Rows waiting in the outbox.
async fn waiting(env: &Env) -> i64 {
    count(env, "SELECT count(*) FROM headla_outbox").await
}

/// Jobs of this schema's queue, whatever their state.
async fn queued(env: &Env) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM apalis.jobs WHERE job_type = $1")
        .bind(queue_name(Some(&env.schema)))
        .fetch_one(&env.db.pool)
        .await
        .unwrap()
}

fn user(email: &str) -> User {
    User {
        id: format!("id-{email}"),
        email: email.into(),
        password_hash: "x".into(),
        status: "active".into(),
        ..Default::default()
    }
}

/// An audit that carries a job and a link, as a service builds it.
fn carrying(email: &str, job: &str) -> Audit {
    let mut audit = Audit::new(
        &Caller::system(None),
        "create",
        "users",
        format!("id-{email}"),
    );
    audit.queue(PendingJob {
        id: job.into(),
        name: "test.job".into(),
        version: 1,
        payload: json!({"to": email}),
        max_attempts: 3,
    });
    audit.store_link(NewLink {
        token_hash: format!("hash-{job}"),
        user_id: format!("id-{email}"),
        purpose: "invite".into(),
        ttl_secs: 600,
        payload: String::new(),
    });
    audit
}

/// Insert a user with a job and a link attached, as a service does.
async fn add_user(env: &Env, email: &str, job: &str) -> ApiResult<()> {
    let audit = carrying(email, job);
    env.repos.users.insert(&user(email), &[], audit).await
}

async fn links(env: &Env) -> i64 {
    count(env, "SELECT count(*) FROM headla_one_time_tokens").await
}

#[tokio::test]
async fn a_rolled_back_change_queues_nothing_and_a_committed_one_always_queues() {
    with_env(false, |env| async move {
        add_user(&env, "taken@example.com", "j0").await.unwrap();
        // The first change committed: its job and its link are there, with it.
        assert_eq!((waiting(&env).await, links(&env).await), (1, 1));
        // The same address again fails (a unique index): the transaction is rolled back, and the
        // job and the link that were to go with it never existed.
        assert!(add_user(&env, "taken@example.com", "j1").await.is_err());
        let rolled_back = (waiting(&env).await, links(&env).await);
        assert_eq!(rolled_back, (1, 1), "nothing was queued and no link stored");
        add_user(&env, "free@example.com", "j2").await.unwrap();
        assert_eq!(waiting(&env).await, 2, "a committed change always queues");
        // Nothing is in the queue before the relay runs; after it, every row is, exactly once.
        assert_eq!(queued(&env).await, 0);
        assert_eq!(env.relay().flush().await.unwrap(), 2);
        assert_eq!((waiting(&env).await, queued(&env).await), (0, 2));
        assert_eq!(env.relay().flush().await.unwrap(), 0, "never moved twice");
    })
    .await;
}

#[tokio::test]
async fn an_invite_survives_a_queue_that_is_down_and_is_delivered_later() {
    with_env(true, |env| async move {
        let admin = Caller::system(None);
        let invite = Invite {
            email: "ina@example.com".into(),
            first_name: "Ina".into(),
            last_name: String::new(),
            roles: vec!["editor".into()],
        };
        env.services.users.invite(invite, &admin).await.unwrap();
        // The person, the link and the message were committed together.
        let person = count(
            &env,
            "SELECT count(*) FROM headla_users WHERE email = 'ina@example.com'",
        )
        .await;
        let links = count(
            &env,
            "SELECT count(*) FROM headla_one_time_tokens WHERE purpose = 'invite'",
        )
        .await;
        assert_eq!((person, links, waiting(&env).await), (1, 1, 1));
        // The queue is down for two passes: the message stays in the outbox, nothing is lost.
        let down = Down {
            inner: env.repos.outbox.clone(),
            failures: AtomicU32::new(2),
        };
        let relay = Relay::new(Arc::new(down), Rules::new());
        assert!(relay.flush().await.is_err());
        assert!(relay.flush().await.is_err());
        assert_eq!((waiting(&env).await, queued(&env).await), (1, 0));
        // The queue is back: the next pass moves it and a worker sends it.
        assert_eq!(relay.flush().await.unwrap(), 1);
        assert_eq!((waiting(&env).await, queued(&env).await), (0, 1));
        let workers = env.mail_workers();
        let sent = mails(&env, 1).await;
        workers.stop().await;
        assert_eq!(sent.len(), 1, "delivered later: {sent:?}");
        assert!(sent[0].contains("To: ina@example.com") && sent[0].contains("Hello Ina"));
    })
    .await;
}

/// The job a relay queued under the idempotency key of the row `id` before it stopped.
async fn left_in_queue(env: &Env, id: &str) {
    let envelope = json!({"name": "test.once", "version": 1, "payload": {"n": 1}});
    let insert = "INSERT INTO apalis.jobs (id, job_type, job, idempotency_key) VALUES ('01OLDER', $1, convert_to($2, 'UTF8'), $3)";
    sqlx::query(insert)
        .bind(queue_name(Some(&env.schema)))
        .bind(envelope.to_string())
        .bind(format!("outbox:{id}"))
        .execute(&env.db.pool)
        .await
        .unwrap();
}

#[tokio::test]
async fn a_row_moved_but_not_yet_removed_queues_one_job() {
    with_env(false, |env| async move {
        let job = PendingJob {
            id: "once-1".into(),
            name: "test.once".into(),
            version: 1,
            payload: json!({"n": 1}),
            max_attempts: 3,
        };
        env.repos.outbox.add(vec![job]).await.unwrap();
        // A relay that stopped after queuing the job but before removing the row leaves both.
        left_in_queue(&env, "once-1").await;
        // Delivery is at least once, and the key makes the second move harmless.
        env.relay().flush().await.unwrap();
        assert_eq!((waiting(&env).await, queued(&env).await), (0, 1));
    })
    .await;
}

#[tokio::test]
async fn an_event_is_written_with_its_change_and_becomes_the_jobs_of_its_rules() {
    with_env(true, |env| async move {
        let admin = env.caller("admin@example.com", ADMIN_PW).await.unwrap();
        let items = &env.services.items;
        // Nobody asked for the event: no row (the bus alone announces it).
        items
            .create("authors", &json!({"name": "Ada"}), &admin)
            .await
            .unwrap();
        assert_eq!(waiting(&env).await, 0);
        env.services.ctx.start_jobs_on(&[names::ITEM_CREATED]);
        let id = items
            .create("authors", &json!({"name": "Bo"}), &admin)
            .await
            .unwrap();
        assert_eq!(
            waiting(&env).await,
            1,
            "the event is in the outbox with its change"
        );
        // The outbox is a system table: its row is named by a time-ordered UUID, version 7 (issue #286).
        let row: String = sqlx::query_scalar("SELECT id FROM headla_outbox")
            .fetch_one(&env.db.pool)
            .await
            .unwrap();
        let version = (row.len() == 36).then(|| row.chars().nth(14)).flatten();
        assert_eq!(version, Some('7'), "outbox id {row}");
        let rules = Rules::new().on(names::ITEM_CREATED, |e: &headla_events::Event| {
            Some(Notify {
                id: e.data["id"].as_i64()?,
            })
        });
        let relay = Relay::new(env.repos.outbox.clone(), rules);
        assert_eq!(relay.flush().await.unwrap(), 1);
        let payload: String = sqlx::query_scalar(
            "SELECT convert_from(job, 'UTF8') FROM apalis.jobs WHERE job_type = $1",
        )
        .bind(queue_name(Some(&env.schema)))
        .fetch_one(&env.db.pool)
        .await
        .unwrap();
        let envelope: serde_json::Value = serde_json::from_str(&payload).unwrap();
        assert_eq!(envelope["name"], "test.notify");
        assert_eq!(envelope["payload"], json!({"id": id}));
        assert_eq!(waiting(&env).await, 0);
    })
    .await;
}
