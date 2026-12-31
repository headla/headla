//! The security events on their way to the export (OWASP ASVS 5.0.0 V16.4.3). The events are `tracing`
//! events of the target `headla::security`: a layer in the server (`headla::export::events`) copies each
//! into this bounded queue, and each exporter pass moves the queue into the database (`headla_security_events`,
//! issue #122), where the sinks read them with an offset of their own. The queue is only the hand-off: an
//! event is kept once its row is written, which is soon: the copy wakes the exporter, which stores the burst
//! it belongs to a tenth of a second later. An event still in the queue when the process is killed (that
//! moment before the write) is not stored; the line on
//! standard error is still written. When the database refuses for long, the oldest queued events are dropped at
//! 10,000 and counted, and the exporter says so as an event (`log_events_dropped`).

use std::collections::VecDeque;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use tokio::sync::Notify;

/// The most events kept for the sink.
pub const CAPACITY: usize = 10_000;

/// One event waiting: the order it happened in and its JSON object (one line, without that order: the
/// order of a process starts again at each start, so only the stored id is an order, issue #422).
pub type Waiting = (u64, String);

#[derive(Default)]
pub struct EventQueue {
    items: Mutex<VecDeque<Waiting>>,
    next: AtomicU64,
    /// How many were dropped because the queue was full.
    pub dropped: AtomicU64,
    /// Woken by each new event, so the exporter stores it soon instead of at its next timed pass.
    pub wake: Notify,
}

impl std::fmt::Debug for EventQueue {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EventQueue").finish_non_exhaustive()
    }
}

impl EventQueue {
    /// Add an event: `event` is its name and `message` the line the log has.
    pub fn push(&self, time: &str, event: &str, message: &str) {
        let seq = self.next.fetch_add(1, Ordering::SeqCst) + 1;
        let line = serde_json::json!({
            "kind": "security", "time": time, "event": event, "message": message
        })
        .to_string();
        if let Ok(mut items) = self.items.lock() {
            if items.len() >= CAPACITY {
                items.pop_front();
                self.dropped.fetch_add(1, Ordering::Relaxed);
            }
            items.push_back((seq, line));
        }
        self.wake.notify_one();
    }

    /// The events after `seq`, in order, at most `limit`.
    pub fn after(&self, seq: u64, limit: usize) -> Vec<Waiting> {
        self.items
            .lock()
            .map(|items| {
                items
                    .iter()
                    .filter(|(s, _)| *s > seq)
                    .take(limit)
                    .cloned()
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Forget the events up to `seq`: every sink has them.
    pub fn trim(&self, seq: u64) {
        if let Ok(mut items) = self.items.lock() {
            while items.front().is_some_and(|(s, _)| *s <= seq) {
                items.pop_front();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn events_wait_in_order_and_each_sink_reads_after_its_own_place() {
        let q = EventQueue::default();
        q.push(
            "2026-01-01T00:00:00.000000Z",
            "authz_fail",
            "event=authz_fail path=/x",
        );
        q.push(
            "2026-01-01T00:00:01.000000Z",
            "sys_startup",
            "event=sys_startup",
        );
        let all = q.after(0, 10);
        assert_eq!(all.iter().map(|(s, _)| *s).collect::<Vec<_>>(), [1, 2]);
        let first: serde_json::Value = serde_json::from_str(&all[0].1).unwrap_or_default();
        assert_eq!(first["kind"], "security");
        assert_eq!(first["event"], "authz_fail");
        assert_eq!(first["message"], "event=authz_fail path=/x");
        assert!(
            first.get("seq").is_none(),
            "the queue's order stays in the tuple, not in the line that is stored: {first}"
        );
        assert_eq!(
            q.after(1, 10).len(),
            1,
            "a sink that has the first reads the second"
        );
        assert_eq!(q.after(0, 1).len(), 1, "a batch has a size");
        q.trim(1);
        assert_eq!(q.after(0, 10).len(), 1, "what every sink has is forgotten");
    }

    #[test]
    fn a_full_queue_drops_the_oldest_and_counts_them() {
        let q = EventQueue::default();
        for i in 0..CAPACITY + 5 {
            q.push("t", "e", &format!("m{i}"));
        }
        assert_eq!(q.dropped.load(Ordering::Relaxed), 5);
        let kept = q.after(0, CAPACITY + 10);
        assert_eq!(kept.len(), CAPACITY);
        assert_eq!(kept[0].0, 6, "the five oldest went");
    }
}
