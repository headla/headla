//! The exporter: every few seconds it sends what is new in the activity list and the security
//! events to each sink the operator named (OWASP ASVS 5.0.0 V16.4.3). The model is the outbox relay
//! (issue #69): an offset per sink in PostgreSQL says how far each list has been sent; it moves only
//! after the sink accepted the batch, in the transaction that holds the offset row, so two instances
//! do not send the same entries, nothing is skipped, and a batch whose answer was lost is sent again.
//! A file also says how far it has been written (its last line), so a crash between the write and the
//! offset does not repeat entries in the file.
//!
//! The security events are stored first (issue #122): each pass moves the events the server log copied
//! into the queue ([`EventQueue`]) into the database, then the sinks read them from there. An event is
//! in the database before it is sent, so a process that is killed after that is sent by the next one.
//!
//! A queued event wakes the exporter, which waits [`SETTLE`] more so a burst of events is one store and one send,
//! not one per event; and passes never follow each other closer than that. The removal of the events every sink
//! has runs on the timer only (issue #422), so a flood of events is not a flood of removals.

use super::events::EventQueue;
use super::{Item, Sink};
use futures::future::join_all;
use headla_db::{ExportRepository, SecurityEvent};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// Entries in one batch.
pub const BATCH: i64 = 200;
/// How long the exporter waits after a wake, and between two passes, so a burst of events is one pass.
pub const SETTLE: Duration = Duration::from_millis(100);
/// Batches one pass sends to one sink before it waits for the next pass (a long backlog is
/// worked off over passes, not in one go).
const PASS: usize = 25;

pub struct Exporter {
    export: Box<dyn ExportRepository>,
    sinks: Vec<Arc<dyn Sink>>,
    events: Option<Arc<EventQueue>>,
    /// The sinks that failed on the last pass, so an outage is one line and so is its end.
    failing: Mutex<HashMap<&'static str, bool>>,
    /// How many events were dropped from the queue when the last drop was announced.
    announced: AtomicU64,
    pub stopped: AtomicBool,
}

impl std::fmt::Debug for Exporter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Exporter").finish_non_exhaustive()
    }
}

/// The JSON line of an activity entry.
pub fn line_of(entry: &headla_db::Entry) -> Item {
    let mut value = serde_json::to_value(entry).unwrap_or_default();
    if let Some(object) = value.as_object_mut() {
        object.insert("kind".into(), "activity".into());
    }
    Item {
        line: value.to_string(),
        id: Some(entry.id),
    }
}

/// The key a security line holds as `true` when its `seq` is a stored id (issue #422): a file sink reads only
/// such lines as its floor, never a line written before the events were stored.
pub const STORED: &str = "stored";

/// The JSON line of a stored security event: its id is the order (`seq`), which the queue's line does
/// not know, since the order of a process starts again at each start.
pub fn security_item(event: &SecurityEvent) -> Item {
    let line = match serde_json::from_str::<serde_json::Value>(&event.line) {
        Ok(mut value) => {
            if let Some(object) = value.as_object_mut() {
                object.insert("seq".into(), event.id.into());
                object.insert(STORED.into(), true.into());
            }
            value.to_string()
        }
        Err(_) => event.line.clone(),
    };
    Item { line, id: None }
}

impl Exporter {
    pub fn new(
        export: impl ExportRepository + 'static,
        sinks: Vec<Arc<dyn Sink>>,
        events: Option<Arc<EventQueue>>,
    ) -> Exporter {
        Exporter {
            export: Box::new(export),
            sinks,
            events,
            failing: Mutex::default(),
            announced: AtomicU64::new(0),
            stopped: AtomicBool::new(false),
        }
    }

    /// One pass: the security events are stored, then every sink gets what is new (activity and
    /// events), then the events that every sink has are removed. Returns the entries sent.
    pub async fn pass(&self) -> usize {
        let sent = self.send().await;
        self.forget().await;
        sent
    }

    /// Store the queued security events and give every sink what is new, all sinks side by side, so one that is stuck keeps nothing from
    /// the others (issue #1721). Returns the entries sent.
    async fn send(&self) -> usize {
        let stored = self.store().await;
        self.report("security events", stored);
        let each = self.sinks.iter().map(|sink| async move {
            let mut sent = 0;
            let result = self.to(sink.as_ref(), &mut sent).await;
            self.report(sink.name(), result);
            sent
        });
        join_all(each).await.into_iter().sum()
    }

    /// Remove the stored security events that every sink has.
    async fn forget(&self) {
        let names: Vec<String> = self.sinks.iter().map(|s| s.name().to_string()).collect();
        let forgotten = self.export.forget_security(&names).await;
        self.report(
            "security events removal",
            forgotten.map(|_| ()).map_err(|e| e.to_string()),
        );
    }

    /// Move the queued security events into the database, in order, and forget them in the queue. A
    /// database that refuses leaves them in the queue for the next pass.
    async fn store(&self) -> Result<(), String> {
        let Some(events) = &self.events else {
            return Ok(());
        };
        loop {
            let waiting = events.after(0, BATCH as usize);
            let Some(last) = waiting.last().map(|(seq, _)| *seq) else {
                break;
            };
            let lines: Vec<String> = waiting.into_iter().map(|(_, line)| line).collect();
            self.export
                .append_security(&lines)
                .await
                .map_err(|e| e.to_string())?;
            events.trim(last);
        }
        let dropped = events.dropped.load(Ordering::Relaxed);
        let announced = self.announced.swap(dropped, Ordering::Relaxed);
        if dropped > announced {
            tracing::warn!(
                target: "headla::security",
                event = "log_events_dropped",
                "event=log_events_dropped dropped={}",
                dropped - announced
            );
        }
        Ok(())
    }

    async fn to(&self, sink: &dyn Sink, sent: &mut usize) -> Result<(), String> {
        for _ in 0..PASS {
            let floor = sink.floor().await;
            let taken = self.export.take(sink.name(), floor, BATCH).await;
            let Some(batch) = taken.map_err(|e| e.to_string())? else {
                break;
            };
            let items: Vec<Item> = batch.entries().iter().map(line_of).collect();
            sink.deliver(&items).await?;
            *sent += items.len();
            batch.commit().await.map_err(|e| e.to_string())?;
        }
        self.events_to(sink, sent).await
    }

    async fn events_to(&self, sink: &dyn Sink, sent: &mut usize) -> Result<(), String> {
        for _ in 0..PASS {
            let floor = sink.security_floor().await;
            let taken = self.export.take_security(sink.name(), floor, BATCH).await;
            let Some(batch) = taken.map_err(|e| e.to_string())? else {
                break;
            };
            let items: Vec<Item> = batch.events().iter().map(security_item).collect();
            sink.deliver(&items).await?;
            *sent += items.len();
            batch.commit().await.map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    /// One line when a sink starts to fail and one when it works again; never one per pass.
    fn report(&self, sink: &'static str, result: Result<(), String>) {
        let was = self
            .failing
            .lock()
            .ok()
            .and_then(|mut f| f.insert(sink, result.is_err()))
            .unwrap_or(false);
        match (was, result) {
            (false, Err(e)) => tracing::warn!(
                sink,
                error = %e,
                "the log export fails; the entries wait and are sent when it works"
            ),
            (true, Ok(())) => tracing::warn!(sink, "the log export works again"),
            _ => {}
        }
    }

    /// Stop the passes and send what is new once more, so the stop itself reaches the sink; the
    /// offsets are in the database, so the next start goes on from here.
    pub async fn stop(&self) {
        self.stopped.store(true, Ordering::Relaxed);
        self.pass().await;
    }

    /// Run a pass every `every` until [`Exporter::stopped`] is set, and soon after a security event is
    /// queued (after a pass that sent nothing, it waits for the time or for that event, whichever first, then
    /// [`SETTLE`]). The removal of sent events runs at most once per `every`.
    pub fn spawn(self: Arc<Self>, every: Duration) -> tokio::task::JoinHandle<()> {
        tokio::spawn(async move {
            let mut due = tokio::time::Instant::now();
            while !self.stopped.load(Ordering::Relaxed) {
                let sent = self.send().await;
                if tokio::time::Instant::now() >= due {
                    self.forget().await;
                    due = tokio::time::Instant::now() + every;
                }
                if sent == 0 {
                    self.idle(every).await;
                } else {
                    tokio::time::sleep(SETTLE).await;
                }
            }
        })
    }

    /// Wait until the time is up, or until a security event is queued and [`SETTLE`] has passed.
    async fn idle(&self, every: Duration) {
        match &self.events {
            Some(events) => {
                tokio::select! {
                    () = tokio::time::sleep(every) => {}
                    () = events.wake.notified() => tokio::time::sleep(SETTLE).await,
                }
            }
            None => tokio::time::sleep(every).await,
        }
    }
}

#[cfg(test)]
#[path = "run_tests.rs"]
mod tests;
