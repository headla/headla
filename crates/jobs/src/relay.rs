//! The relay of the transactional outbox: it moves the rows a commit wrote (jobs, and events
//! that start jobs) to the job queue. Delivery is at least once: a row goes away in the same
//! transaction that queues its job, and a row that is moved twice queues one job (its id is the
//! job's idempotency key). If the queue cannot be written the rows stay, and the next pass tries
//! again, so a message is never lost between the commit and the queue.

use crate::guard::survive;
use crate::subscribe::Rules;
use headla_core::{ApiResult, PendingJob};
use headla_core::{OutboxEvent, OutboxStore};
use headla_events::Event;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::watch;
use tokio::task::JoinHandle;

/// Rows taken in one go.
const BATCH: usize = 100;
/// How long a claimed event row is kept from other relays while its jobs are queued.
const LEASE: Duration = Duration::from_secs(30);

/// Moves outbox rows to the queue.
#[derive(Clone)]
pub struct Relay {
    store: Arc<dyn OutboxStore>,
    rules: Arc<Rules>,
}

impl std::fmt::Debug for Relay {
    /// Names the type only: it holds services, connections or secrets that `{:?}` must not write.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Relay").finish_non_exhaustive()
    }
}

/// The event a row stands for; None when the row can't be read as one.
fn event_of(row: &OutboxEvent) -> Option<Event> {
    let text = |key: &str| row.payload.get(key).and_then(|v| v.as_str());
    // A person is named; an API token is not (an event's user is a person only).
    let by = (
        text("user")
            .filter(|u| !u.starts_with("token:"))
            .map(String::from),
        text("request").map(String::from),
    );
    let item = text("item")?;
    if row.name.starts_with("item.") {
        let id = headla_core::Key::read(item)?;
        Some(Event::item(&row.name, text("collection")?, id, by))
    } else if row.name.starts_with("user.") {
        Some(Event::user(&row.name, item, by))
    } else {
        None
    }
}

impl Relay {
    pub fn new(store: Arc<dyn OutboxStore>, rules: Rules) -> Relay {
        Relay {
            store,
            rules: Arc::new(rules),
        }
    }

    /// The jobs of one event row, with stable ids (the row's id and the position).
    fn jobs_of(&self, row: &OutboxEvent) -> Vec<PendingJob> {
        let Some(event) = event_of(row) else {
            tracing::error!(event = %row.name, id = %row.id, "an outbox event row can't be read; it is given up");
            return vec![];
        };
        let mut jobs = self.rules.pending(&event);
        for (i, job) in jobs.iter_mut().enumerate() {
            job.id = format!("{}-{i}", row.id);
        }
        jobs
    }

    /// One pass: move every due row to the queue. Returns how many rows were moved.
    pub async fn flush(&self) -> ApiResult<usize> {
        let mut moved = 0;
        loop {
            let n = self.store.forward(BATCH).await?;
            moved += n;
            if n < BATCH {
                break;
            }
        }
        for row in self.store.claim_events(BATCH, LEASE).await? {
            let jobs = self.jobs_of(&row);
            self.store.finish_event(&row.id, jobs).await?;
            moved += 1;
        }
        Ok(moved)
    }

    /// Flush every `poll` until told to stop.
    pub(crate) fn run(self, poll: Duration, mut stopped: watch::Receiver<bool>) -> JoinHandle<()> {
        tokio::spawn(async move {
            loop {
                if let Some(Err(e)) = survive("the outbox relay", self.flush()).await {
                    tracing::error!(error = %e, "the outbox relay could not move its rows; it tries again");
                }
                tokio::select! {
                    changed = stopped.changed() => {
                        if changed.is_err() || *stopped.borrow() {
                            return;
                        }
                    }
                    _ = tokio::time::sleep(poll) => {}
                }
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn row(name: &str, payload: serde_json::Value) -> OutboxEvent {
        OutboxEvent {
            id: "e1".into(),
            name: name.into(),
            payload,
        }
    }

    fn event(r: &OutboxEvent) -> Event {
        event_of(r).unwrap_or_else(|| Event::new("", json!(null), None, None))
    }

    #[test]
    fn an_item_row_becomes_an_item_event_and_a_token_is_not_a_person() {
        let r = row(
            "item.created",
            json!({"collection": "articles", "item": "7", "user": "token:t1", "request": "r1"}),
        );
        let e = event(&r);
        assert_eq!(e.name, "item.created");
        assert_eq!(e.data, json!({"collection": "articles", "id": 7}));
        assert_eq!((e.user, e.request), (None, Some("r1".into())));
    }

    #[test]
    fn a_user_row_becomes_a_user_event_and_a_bad_row_is_nothing() {
        let r = row(
            "user.deleted",
            json!({"collection": "users", "item": "u9", "user": "u1"}),
        );
        let e = event(&r);
        assert_eq!(
            (e.data["id"].as_str(), e.user.as_deref()),
            (Some("u9"), Some("u1"))
        );
        // "x" is a text key since issue #509; text with a space is no key of any kind.
        assert!(event_of(&row(
            "item.created",
            json!({"collection": "a", "item": "x y"})
        ))
        .is_none());
        assert!(event_of(&row("other.thing", json!({"item": "1"}))).is_none());
        assert!(event_of(&row("user.created", json!({}))).is_none());
    }

    /// A store that panics on its first move and then moves nothing, counting the moves.
    struct Panicky(std::sync::atomic::AtomicU32);

    #[async_trait::async_trait]
    impl OutboxStore for Panicky {
        async fn add(&self, _jobs: Vec<PendingJob>) -> ApiResult<()> {
            Ok(())
        }
        async fn forward(&self, _batch: usize) -> ApiResult<usize> {
            if self.0.fetch_add(1, std::sync::atomic::Ordering::SeqCst) == 0 {
                panic!("the store broke");
            }
            Ok(0)
        }
        async fn claim_events(&self, _n: usize, _lease: Duration) -> ApiResult<Vec<OutboxEvent>> {
            Ok(vec![])
        }
        async fn finish_event(&self, _id: &str, _jobs: Vec<PendingJob>) -> ApiResult<()> {
            Ok(())
        }
        async fn pending(&self) -> ApiResult<u64> {
            Ok(0)
        }
    }

    #[tokio::test]
    async fn a_panic_in_a_pass_does_not_end_the_relay() {
        let store = Arc::new(Panicky(std::sync::atomic::AtomicU32::new(0)));
        let relay = Relay::new(store.clone(), Rules::new());
        let (stop, stopped) = watch::channel(false);
        let task = relay.run(Duration::from_millis(10), stopped);
        let mut passes = 0;
        for _ in 0..200 {
            passes = store.0.load(std::sync::atomic::Ordering::SeqCst);
            if passes >= 3 {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        let _ = stop.send(true);
        let _ = task.await;
        assert!(passes >= 3, "the relay stopped after {passes} pass(es)");
    }
}
