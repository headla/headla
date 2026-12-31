//! Publishing the draft of an item for a test that is not about its version.

use crate::Env;
use headla_core::{ApiResult, Caller, Key};

impl Env {
    /// Publish the draft of the item as `who`, who has seen it as it is now.
    pub async fn publish_draft(&self, coll: &str, item: Key, who: &Caller) -> ApiResult<()> {
        let draft = self.repos.revisions.draft(coll, item).await?;
        let seen = draft.map_or(0, |d| d.version);
        let revisions = &self.services.revisions;
        revisions.publish_draft(coll, item, seen, who).await
    }
}
