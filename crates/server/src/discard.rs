//! The end of a check run: what a project of [`Config::for_check`](crate::Config::for_check) left is removed (issue #1863: each start writes at
//! least the marker of its project beside its files).

use crate::config::{folder_of_a_check, CHECK_SCHEMA};
use crate::Started;

impl Started {
    /// Remove the project of a check run: its files with their folder or prefix, what it has in the cache, and its schema. It does nothing to
    /// any other project.
    pub async fn discard(&self) {
        let schema = self.db.pg_schema.as_deref().unwrap_or_default();
        let Some(run) = schema.strip_prefix(CHECK_SCHEMA) else {
            return;
        };
        let store = self.services.files.storage();
        for kept in store.keys().await.unwrap_or_default() {
            let _ = store.forget(&kept.key).await;
        }
        // Only an empty folder goes: whatever else lies in it is not the project's.
        let _ = folder_of_a_check(run).map(std::fs::remove_dir);
        self.services.ctx.cache.clear_prefix().await;
        self.db.drop_schema().await;
    }
}
