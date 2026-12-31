//! The idempotent consumer pattern (microservices.io, "Pattern: Idempotent Consumer"): with
//! at-least-once delivery a handler can be run twice for one message, so it records the ids of
//! the messages it has handled and skips one it has seen. The PostgreSQL implementation (the
//! `headla_processed_messages` table, one row per consumer and message id) is in `headla-db`. The ports
//! (`Processed`, `Claim`) are in `headla-core`; only the in-memory implementation is here.

use async_trait::async_trait;
use headla_core::{Claim, Processed};
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// Remembers in memory only (one process): for tests and for a handler that has no database.
#[derive(Default, Debug)]
pub struct MemoryProcessed {
    /// (consumer, id) to when the marker was made, and whether the message was handled to the end.
    ids: Mutex<HashMap<(String, String), (Instant, bool)>>,
}

#[async_trait]
impl Processed for MemoryProcessed {
    async fn seen(&self, consumer: &str, id: &str) -> Result<bool, String> {
        let ids = self.ids.lock().map_err(|e| e.to_string())?;
        Ok(ids
            .get(&(consumer.to_string(), id.to_string()))
            .is_some_and(|(_, done)| *done))
    }

    async fn begin(
        &self,
        consumer: &str,
        id: &str,
        stale_after: Duration,
    ) -> Result<Claim, String> {
        let mut ids = self.ids.lock().map_err(|e| e.to_string())?;
        let key = (consumer.to_string(), id.to_string());
        match ids.get(&key) {
            None => {
                ids.insert(key, (Instant::now(), false));
                Ok(Claim::Fresh)
            }
            Some((_, true)) => Ok(Claim::Done),
            Some((since, false)) if since.elapsed() < stale_after => Ok(Claim::InFlight),
            Some((_, false)) => {
                ids.insert(key, (Instant::now(), false));
                Ok(Claim::MaybeDone)
            }
        }
    }

    async fn record(&self, consumer: &str, id: &str) -> Result<(), String> {
        let mut ids = self.ids.lock().map_err(|e| e.to_string())?;
        ids.insert(
            (consumer.to_string(), id.to_string()),
            (Instant::now(), true),
        );
        Ok(())
    }

    async fn release(&self, consumer: &str, id: &str) -> Result<(), String> {
        let mut ids = self.ids.lock().map_err(|e| e.to_string())?;
        let key = (consumer.to_string(), id.to_string());
        if ids.get(&key).is_some_and(|(_, done)| !*done) {
            ids.remove(&key);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn a_message_is_seen_only_by_the_consumer_that_recorded_it() {
        let p = MemoryProcessed::default();
        assert_eq!(p.seen("mail.send", "m1").await, Ok(false));
        assert_eq!(p.record("mail.send", "m1").await, Ok(()));
        assert_eq!(p.record("mail.send", "m1").await, Ok(()), "twice is fine");
        assert_eq!(p.seen("mail.send", "m1").await, Ok(true));
        assert_eq!(p.seen("mail.send", "m2").await, Ok(false));
        assert_eq!(p.seen("other", "m1").await, Ok(false));
    }

    #[tokio::test]
    async fn a_marker_is_fresh_then_in_flight_then_taken_over_when_stale_and_done_when_recorded() {
        let p = MemoryProcessed::default();
        let wait = Duration::from_secs(60);
        assert_eq!(p.begin("c", "m", wait).await, Ok(Claim::Fresh));
        assert_eq!(
            p.seen("c", "m").await,
            Ok(false),
            "marked, not handled to the end"
        );
        assert_eq!(p.begin("c", "m", wait).await, Ok(Claim::InFlight));
        // The run that made the marker is gone for longer than `stale_after`: it may have finished.
        assert_eq!(
            p.begin("c", "m", Duration::ZERO).await,
            Ok(Claim::MaybeDone)
        );
        assert_eq!(p.record("c", "m").await, Ok(()));
        assert_eq!(p.begin("c", "m", Duration::ZERO).await, Ok(Claim::Done));
        // A run that failed before the effect takes its marker away; a done message stays done.
        assert_eq!(p.begin("c", "x", wait).await, Ok(Claim::Fresh));
        assert_eq!(p.release("c", "x").await, Ok(()));
        assert_eq!(p.begin("c", "x", wait).await, Ok(Claim::Fresh));
        assert_eq!(p.release("c", "m").await, Ok(()));
        assert_eq!(p.seen("c", "m").await, Ok(true));
    }
}
