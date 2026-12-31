//! The closest tests are those of `access/roles_tests.rs` and `model/mod.rs`, which count the rebuilds of changes that are saved; no
//! repository there can fail or stop after the checks, so the answers of the helper itself are shown here.

use super::*;
use crate::testing::{services, Fakes};
use crate::Services;

fn rebuilds(f: &Fakes) -> usize {
    *f.schema.syncs.lock().unwrap()
}

async fn save<T: Send + 'static>(
    s: &Services,
    change: impl Future<Output = ApiResult<T>> + Send + 'static,
) -> ApiResult<Saved<T>> {
    save_with_policies(&s.ctx, &s.repos.schema, change).await
}

#[tokio::test]
async fn a_saved_change_is_answered_after_one_rebuild_and_a_refused_one_asks_for_none() {
    let (s, f) = services(Snapshot::default());
    let refused = save(&s, async { Err::<(), _>(ApiError::forbidden()) }).await;
    assert_eq!(refused.unwrap_err(), ApiError::forbidden());
    assert_eq!(rebuilds(&f), 0);
    let saved = save(&s, async { Ok(7) }).await.unwrap();
    assert_eq!(saved.with_policies(), Ok(7));
    assert_eq!(rebuilds(&f), 1);
}

#[tokio::test]
async fn a_save_that_stops_is_an_error_of_the_server() {
    let (s, f) = services(Snapshot::default());
    let stopped = save::<()>(&s, async { panic!("a test stops the save") }).await;
    assert!(matches!(stopped, Err(ApiError::Internal(_))), "{stopped:?}");
    assert_eq!(rebuilds(&f), 0);
}

#[test]
fn a_change_whose_rebuild_failed_answers_with_that_failure() {
    let failed = Saved {
        value: 7,
        rebuilt: Err(ApiError::internal("no rebuild")),
    };
    assert_eq!(
        failed.with_policies(),
        Err(ApiError::internal("no rebuild"))
    );
}
