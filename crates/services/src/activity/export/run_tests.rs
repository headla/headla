//! The timing of the exporter's passes (issue #422): a security event wakes the exporter, a burst of them is one
//! store and not one per event, and the removal of sent events runs on the timer, not after every wake.
//!
//! The closest existing tests are `the_security_events_go_to_the_same_file_beside_the_activity_entries` and
//! `a_queued_event_is_stored_long_before_the_next_timed_pass` (crates/server/tests): they run against PostgreSQL,
//! which cannot count the calls a pass makes; this fake counts them, so these tests are new.

use super::*;
use async_trait::async_trait;
use headla_core::ApiResult;
use headla_db::{ExportBatch, SecurityBatchOps};
use std::sync::atomic::AtomicUsize;

/// An export that stores nothing for real: it counts the stores, the events stored and the removals.
#[derive(Default)]
struct Counts {
    stores: AtomicUsize,
    events: AtomicUsize,
    forgets: AtomicUsize,
}

/// The exporter's handle on the counts; the test keeps another.
#[derive(Clone, Default)]
struct Counting(Arc<Counts>);

impl std::ops::Deref for Counting {
    type Target = Counts;
    fn deref(&self) -> &Counts {
        &self.0
    }
}

#[async_trait]
impl ExportRepository for Counting {
    async fn take(&self, _: &str, _: i64, _: i64) -> ApiResult<Option<Box<dyn ExportBatch>>> {
        Ok(None)
    }

    async fn exported_to(&self, _: &[String]) -> ApiResult<i64> {
        Ok(0)
    }

    async fn append_security(&self, lines: &[String]) -> ApiResult<()> {
        self.stores.fetch_add(1, Ordering::SeqCst);
        self.events.fetch_add(lines.len(), Ordering::SeqCst);
        Ok(())
    }

    async fn take_security(
        &self,
        _: &str,
        _: i64,
        _: i64,
    ) -> ApiResult<Option<Box<dyn SecurityBatchOps>>> {
        Ok(None)
    }

    async fn forget_security(&self, _: &[String]) -> ApiResult<i64> {
        self.forgets.fetch_add(1, Ordering::SeqCst);
        Ok(0)
    }
}

#[tokio::test]
async fn a_burst_of_events_is_stored_in_few_passes_and_the_removal_waits_for_the_timer() {
    let counting = Counting::default();
    let queue = Arc::new(EventQueue::default());
    let exporter = Arc::new(Exporter::new(counting.clone(), vec![], Some(queue.clone())));
    let task = exporter.clone().spawn(Duration::from_secs(60));
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(
        counting.forgets.load(Ordering::SeqCst),
        1,
        "the first pass removes"
    );
    for i in 0..30 {
        queue.push("t", "authz_fail", &format!("event=authz_fail n={i}"));
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    tokio::time::sleep(Duration::from_millis(500)).await;
    exporter.stopped.store(true, Ordering::Relaxed);
    task.abort();
    assert_eq!(
        counting.events.load(Ordering::SeqCst),
        30,
        "every event is stored"
    );
    let stores = counting.stores.load(Ordering::SeqCst);
    assert!(
        (1..=6).contains(&stores),
        "a burst is a few stores, not one per event: {stores}"
    );
    assert_eq!(
        counting.forgets.load(Ordering::SeqCst),
        1,
        "a wake stores and sends; the removal waits for the timer"
    );
}
