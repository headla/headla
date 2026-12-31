//! Making cached entries stale after writes, and removing a whole prefix.

use crate::Cache;
use std::sync::atomic::Ordering;

impl Cache {
    /// Make every cached entry stale. Called after each committed write.
    pub async fn invalidate(&self) {
        self.stats.invalidations.fetch_add(1, Ordering::Relaxed);
        let mut c = redis::cmd("INCR");
        c.arg(self.generation_key());
        if self.run::<i64>(c).await.is_none() {
            self.dirty.store(true, Ordering::SeqCst);
        }
    }

    /// Delete every key under this cache's prefix (used after checks).
    pub async fn clear_prefix(&self) {
        let Some(mut conn) = self.connection().await else {
            return;
        };
        let mut cursor: u64 = 0;
        loop {
            let mut scan_cmd = redis::cmd("SCAN");
            let scan = scan_cmd
                .arg(cursor)
                .arg("MATCH")
                .arg(format!("{}*", self.prefix))
                .arg("COUNT")
                .arg(500)
                .query_async::<(u64, Vec<String>)>(&mut conn);
            let Ok(Ok((next, keys))) = tokio::time::timeout(self.waits.answer, scan).await else {
                return;
            };
            if !keys.is_empty() {
                let mut remove = redis::cmd("DEL");
                remove.arg(&keys);
                let _ =
                    tokio::time::timeout(self.waits.answer, remove.query_async::<i64>(&mut conn))
                        .await;
            }
            if next == 0 {
                return;
            }
            cursor = next;
        }
    }
}
