//! An event on the bus becomes a job, which a worker runs.

mod common;

use common::{fast, until};
use headla_core::queue_name;
use headla_events::{names, Event, EventBus};
use headla_jobs::{start, Job, Queue, Registry, Rules};
use headla_testkit::with_env;
use serde::{Deserialize, Serialize};
use std::sync::{Arc, Mutex};

#[derive(Serialize, Deserialize)]
struct Announce {
    collection: String,
    id: i64,
}
impl Job for Announce {
    const NAME: &'static str = "test.announce";
}

#[tokio::test]
async fn an_item_event_becomes_a_job_that_a_worker_runs() {
    with_env(false, |env| async move {
        let queue = Queue::new(env.db.queue_pool(), queue_name(Some(&env.schema)));
        let bus = EventBus::new();
        let seen = Arc::new(Mutex::new(vec![]));
        let log = seen.clone();
        let registry = Arc::new(Registry::new().on::<Announce, _, _>(move |job, _| {
            let log = log.clone();
            async move {
                if let Ok(mut l) = log.lock() {
                    l.push((job.collection, job.id));
                }
                Ok(())
            }
        }));
        let rules = Rules::new().on(names::ITEM_CREATED, |e: &Event| {
            Some(Announce {
                collection: e.data["collection"].as_str()?.to_string(),
                id: e.data["id"].as_i64()?,
            })
        });
        let mut workers = start(&queue, registry, vec![], &fast());
        workers.listen(&queue, &bus, rules);
        // Only the created event is wanted; the other is ignored.
        bus.publish(Event::item(
            names::ITEM_UPDATED,
            "articles",
            headla_core::Key::Number(1),
            (None, None),
        ));
        bus.publish(Event::item(
            names::ITEM_CREATED,
            "articles",
            headla_core::Key::Number(7),
            (None, None),
        ));
        until(|| seen.lock().map(|s| !s.is_empty()).unwrap_or(false)).await;
        workers.stop().await;
        let got = seen.lock().map(|s| s.clone()).unwrap_or_default();
        assert_eq!(got, vec![("articles".to_string(), 7)]);
    })
    .await;
}
