//! Behaviour every service shares, as a trait with default methods: reading
//! the permission engine, requiring a privilege and finishing a write.

use crate::shared::context::Context;
use async_trait::async_trait;
use headla_access::Access;
use headla_core::*;
use headla_events::Event;
use std::sync::Arc;

#[async_trait]
pub trait CrudService: Send + Sync {
    fn ctx(&self) -> &Context;

    /// The access that this service was given for one piece of work, so that all of it is checked with the same data model; None for a service that
    /// asks for the current one each time.
    fn given_access(&self) -> Option<Arc<Access>> {
        None
    }

    /// The current snapshot and permission engine, or the one this service was given.
    async fn access(&self) -> ApiResult<Arc<Access>> {
        match self.given_access() {
            Some(given) => Ok(given),
            None => self.ctx().access().await,
        }
    }

    /// 403 unless the caller may use `privilege` on `obj`; returns the engine.
    async fn require(&self, caller: &Caller, obj: &str, privilege: &str) -> ApiResult<Arc<Access>> {
        let a = self.access().await?;
        a.require(caller, obj, privilege)?;
        Ok(a)
    }

    /// 403 unless the caller may use `privilege` on `obj` without a column list: for what no declared field of the area stands for.
    async fn require_whole(&self, caller: &Caller, obj: &str, privilege: &str) -> ApiResult<()> {
        self.access().await?.require_whole(caller, obj, privilege)
    }

    /// A write was committed: clear the cache. A change of who may do what is saved with `save_permissions` or `save_with_policies`
    /// instead (`shared/saved.rs`).
    async fn written(&self) {
        self.ctx().written().await;
    }

    /// Tell subscribers what happened. Call it after the commit; it never waits.
    fn announce(&self, event: Event) {
        self.ctx().events.publish(event);
    }

    /// The audit entry of a change, carrying `event` when that event starts jobs.
    fn audit_of(
        &self,
        caller: &Caller,
        (action, coll, id): (&str, &str, &str),
        event: &str,
    ) -> Audit {
        let mut audit = Audit::new(caller, action, coll, id);
        self.carry(&mut audit, event);
        audit
    }

    /// Carry the event `name` with the change `audit` describes when it starts jobs.
    fn carry(&self, audit: &mut Audit, name: &str) {
        self.ctx().carry_event(audit, name);
    }
}
