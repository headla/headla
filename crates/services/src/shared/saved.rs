//! The one way to save a change of who may do what. It is one task that the request waits for and does not own, so it goes on when the client
//! goes away, and a right that was taken away never stays in force.
//!
//! - [`save_with_policies`] saves what the database policies are made from (issue #1844): a grant, a row policy, a deleted role or access
//!   policy, the data model. PostgreSQL alone enforces the row policies, so the change has to reach them.
//! - [`save_permissions`] saves what only the permission engine reads (issue #1872): the roles of a person, the settings of a role, which
//!   access policies it has.
//!
//! `crates/arch/src/rebuilds.rs` refuses a rebuild, or a message to the other instances, that is asked for anywhere else.

use crate::shared::context::Context;
use headla_core::*;
use headla_db::SchemaRepository;
use std::future::Future;
use std::sync::Arc;
use tracing::Instrument;

/// A change that is saved: what the save answered, and whether the database policies were made again after it.
#[derive(Debug)]
pub(crate) struct Saved<T> {
    pub value: T,
    pub rebuilt: ApiResult<()>,
}

impl<T> Saved<T> {
    /// What the save answered, or why the policies could not be made again.
    pub fn with_policies(self) -> ApiResult<T> {
        self.rebuilt.map(|()| self.value)
    }
}

/// Run `save`, then clear the cache, make the database policies again and tell every instance. The error is the one of `save`, and nothing
/// was saved then.
///
/// The request makes its checks before it calls this. `save` ends its transaction before it answers, because the rebuild waits for the lock
/// that the transaction holds (`headla_db`, `rls/turns.rs`). It keeps the time limit of a request; the rebuild has none.
pub(crate) async fn save_with_policies<T: Send + 'static>(
    ctx: &Arc<Context>,
    schema: &Arc<dyn SchemaRepository>,
    save: impl Future<Output = ApiResult<T>> + Send + 'static,
) -> ApiResult<Saved<T>> {
    let (ctx, schema) = (ctx.clone(), schema.clone());
    outlive_the_request(async move {
        let value = saved_and_cleared(&ctx, save).await?;
        let rebuilt = schema.sync_policies().await.map(|_| ());
        ctx.policies_changed().await;
        if let Err(e) = &rebuilt {
            // The client may be gone, and then no answer tells of it.
            tracing::error!(error = %e, "a change is saved; rebuilding the database policies after it failed");
        }
        Ok(Saved { value, rebuilt })
    })
    .await
}

/// Run `save`, then clear the cache and tell every instance; the database policies stay as they are. The error is the one of `save`, and
/// nothing was saved then. As with [`save_with_policies`], the request makes its checks first and `save` keeps the time limit of a request.
pub(crate) async fn save_permissions<T: Send + 'static>(
    ctx: &Arc<Context>,
    save: impl Future<Output = ApiResult<T>> + Send + 'static,
) -> ApiResult<T> {
    let ctx = ctx.clone();
    outlive_the_request(async move {
        let value = saved_and_cleared(&ctx, save).await?;
        ctx.policies_changed().await;
        Ok(value)
    })
    .await
}

/// Run `save` with the time limit of a request, which a task does not inherit, and clear the cache.
async fn saved_and_cleared<T>(
    ctx: &Context,
    save: impl Future<Output = ApiResult<T>>,
) -> ApiResult<T> {
    let value = headla_db::in_request(save).await?;
    ctx.written().await;
    Ok(value)
}

/// Run `task` to its end, also when the client goes away and the request that waits for it is dropped. It takes the database connections of
/// the caller of that request, so what signs a person in never waits behind signed-in callers (issue #1978).
async fn outlive_the_request<T: Send + 'static>(
    task: impl Future<Output = ApiResult<T>> + Send + 'static,
) -> ApiResult<T> {
    let done = tokio::spawn(headla_db::for_same_caller(task).in_current_span()).await;
    done.map_err(|e| ApiError::internal(format!("saving a change stopped: {e}")))?
}

#[cfg(test)]
#[path = "saved_tests.rs"]
mod tests;
