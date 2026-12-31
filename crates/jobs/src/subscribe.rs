//! From events to jobs: a rule says "when this event happens, queue that job".
//! The event bus only lives in one process and never waits, so a subscriber that
//! has slow work to do queues a job and returns; the job is stored and runs on
//! any instance. The bus is for work that may be lost: an event that starts a job
//! that must not be lost goes through the outbox instead (`Relay` turns the event
//! row a change wrote into the jobs of the same rules).

use crate::guard::survive;
use crate::job::{Envelope, Job};
use crate::queue::{Queue, QueueError};
use futures::future::BoxFuture;
use headla_core::PendingJob;
use headla_events::{Event, EventBus};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::watch;
use tokio::task::JoinHandle;

type Make =
    Arc<dyn Fn(&Queue, &Event) -> Option<BoxFuture<'static, Result<(), QueueError>>> + Send + Sync>;

/// The stored form of the job a rule makes from an event (for the outbox relay).
type MakePending = Arc<dyn Fn(&Event) -> Option<PendingJob> + Send + Sync>;

struct Rule {
    event: &'static str,
    make: Make,
    pending: MakePending,
}

/// Which events queue which jobs.
#[derive(Default)]
pub struct Rules {
    rules: Vec<Rule>,
}

impl std::fmt::Debug for Rules {
    /// Names the type only: it holds services, connections or secrets that `{:?}` must not write.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Rules").finish_non_exhaustive()
    }
}

impl Rules {
    pub fn new() -> Rules {
        Rules::default()
    }

    /// When `event` happens, queue the job `make` builds from it (None = this
    /// one is not interesting).
    pub fn on<J, F>(mut self, event: &'static str, make: F) -> Rules
    where
        J: Job,
        F: Fn(&Event) -> Option<J> + Send + Sync + 'static,
    {
        let make = Arc::new(make);
        let for_queue = make.clone();
        let queue_it: Make = Arc::new(move |queue: &Queue, e: &Event| {
            let job = for_queue(e)?;
            let queue = queue.clone();
            Some(Box::pin(async move { queue.enqueue_in(&job, Duration::ZERO).await }) as _)
        });
        let pending: MakePending = Arc::new(move |e: &Event| {
            let envelope = Envelope::of(&make(e)?).ok()?;
            Some(PendingJob {
                id: String::new(),
                name: envelope.name,
                version: envelope.version,
                payload: envelope.payload,
                max_attempts: J::MAX_ATTEMPTS.max(1),
            })
        });
        self.rules.push(Rule {
            event,
            make: queue_it,
            pending,
        });
        self
    }

    /// The jobs the rules make from `event`, as outbox rows (the relay fills in their ids).
    pub(crate) fn pending(&self, event: &Event) -> Vec<PendingJob> {
        self.rules
            .iter()
            .filter(|r| r.event == event.name)
            .filter_map(|r| (r.pending)(event))
            .collect()
    }

    /// The queuing of every job the rules make from `event`.
    pub(crate) fn react(
        &self,
        queue: &Queue,
        event: &Event,
    ) -> Vec<BoxFuture<'static, Result<(), QueueError>>> {
        self.rules
            .iter()
            .filter(|r| r.event == event.name)
            .filter_map(|r| (r.make)(queue, event))
            .collect()
    }

    pub fn is_empty(&self) -> bool {
        self.rules.is_empty()
    }
}

/// Listen to the bus until told to stop, queuing what the rules ask for.
pub(crate) fn run(
    queue: Queue,
    bus: &EventBus,
    rules: Rules,
    mut stopped: watch::Receiver<bool>,
) -> JoinHandle<()> {
    let mut events = bus.subscribe();
    tokio::spawn(async move {
        loop {
            tokio::select! {
                changed = stopped.changed() => {
                    if changed.is_err() || *stopped.borrow() {
                        return;
                    }
                }
                event = events.next() => {
                    let Some(event) = event else { return };
                    let queuings = survive("an event rule", async { rules.react(&queue, &event) }).await;
                    for queuing in queuings.unwrap_or_default() {
                        if let Err(e) = queuing.await {
                            tracing::error!(event = %event.name, error = %e, "could not queue the job of an event");
                        }
                    }
                }
            }
        }
    })
}
