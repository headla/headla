//! The model as a test builds it: a collection as the system sees it through `model_view` (issue #577), for a crate that may not
//! reach the access engine itself (`headla-api` answers only what a model view gives).

use headla_access::{model_view, Access, SeenCollection};
use headla_core::model::{Collection, Snapshot};
use headla_core::Caller;

/// `c` as the system sees it: every field, each with every right. None when the access engine does not build.
pub async fn seen_by_system(c: Collection) -> Option<SeenCollection> {
    let snap = Snapshot {
        collections: vec![c],
        ..Default::default()
    };
    let access = Access::build(snap).await.ok()?;
    model_view(&access, &Caller::system(None))
        .into_iter()
        .next()
}
