//! What every service shares: the schema snapshot with its permission engine,
//! the Redis cache, and telling other instances when policies change.

use crate::auth::breach::RangeSource;
use headla_access::{Access, EnforcerSlot};
use headla_cache::{Cache, SNAPSHOT_TTL_SECS};
use headla_core::net::hosts::OutboundHosts;
use headla_core::*;
use headla_db::SnapshotRepository;
use headla_events::EventBus;
use headla_mail::Outbox;
use std::sync::{Arc, RwLock};
use std::time::Duration;

pub struct Context {
    pub snapshots: Arc<dyn SnapshotRepository>,
    pub cache: Arc<Cache>,
    /// Where services say what happened, after it is committed.
    pub events: Arc<EventBus>,
    /// Where services put the messages to send (never sent inside a request).
    pub outbox: Arc<dyn Outbox>,
    /// The address of this server as people reach it, for links in emails.
    pub public_url: String,
    /// Where the optional breached-password check asks (never called while the setting is off).
    pub breach: Arc<dyn RangeSource>,
    /// The hosts that Headla may call: what the outbound clients keep to and what an address is checked against when it is saved.
    pub hosts: OutboundHosts,
    /// The time the services that depend on it ask for (the wall clock; a test sets its own).
    pub clock: crate::shared::clock::Clock,
    /// The events that start jobs (see [`Context::start_jobs_on`]).
    job_events: RwLock<Vec<String>>,
    enforcer: EnforcerSlot,
}

crate::opaque_debug!(Context);

impl Context {
    pub fn new(
        snapshots: Arc<dyn SnapshotRepository>,
        cache: Arc<Cache>,
        events: Arc<EventBus>,
        outbox: Arc<dyn Outbox>,
        public_url: String,
        breach: Arc<dyn RangeSource>,
    ) -> Context {
        Context {
            snapshots,
            cache,
            events,
            outbox,
            public_url,
            breach,
            hosts: OutboundHosts::Every,
            clock: crate::shared::clock::wall(),
            job_events: RwLock::default(),
            enforcer: EnforcerSlot::default(),
        }
    }

    /// The snapshot JSON: from Redis when cached, else from the database (and cached).
    async fn snapshot_json(&self) -> ApiResult<String> {
        let key = self
            .cache
            .generation()
            .await
            .map(|g| self.cache.key(g, "snapshot", "all"));
        if let Some(k) = &key {
            let hit = self.cache.get(k).await;
            if let Some(t) = hit.filter(|t| serde_json::from_str::<Snapshot>(t).is_ok()) {
                return Ok(t);
            }
        }
        let text = self.stored_json().await?;
        if let Some(k) = &key {
            self.cache.set(k, &text, SNAPSHOT_TTL_SECS).await;
        }
        Ok(text)
    }

    /// The snapshot JSON as the database has it now.
    async fn stored_json(&self) -> ApiResult<String> {
        let snap = self.snapshots.load().await?;
        serde_json::to_string(&snap).map_err(|e| ApiError::internal(e.to_string()))
    }

    /// [`access`](Self::access) without the cache, which is cleared only after a change is committed: for who has to know what is true now.
    pub async fn stored_access(&self) -> ApiResult<Arc<Access>> {
        let text = self.stored_json().await?;
        self.enforcer.get_or_build(&text).await
    }

    /// Collections, roles and grants with the casbin enforcer built from them.
    pub async fn access(&self) -> ApiResult<Arc<Access>> {
        let text = self.snapshot_json().await?;
        self.enforcer.get_or_build(&text).await
    }

    /// Make the events `names` start jobs: a change that causes one writes the event to the
    /// outbox in its own transaction, and the relay turns it into the jobs its rules ask for
    /// (transactional outbox). The in-memory bus still announces every event, but it is only
    /// for work that may be lost: it does not survive a restart and a slow reader misses events.
    pub fn start_jobs_on(&self, names: &[&str]) {
        if let Ok(mut all) = self.job_events.write() {
            all.extend(names.iter().map(|n| n.to_string()));
        }
    }

    /// If the event `name` starts jobs, carry it with the change `audit` describes.
    pub fn carry_event(&self, audit: &mut Audit, name: &str) {
        let wanted = self
            .job_events
            .read()
            .is_ok_and(|all| all.iter().any(|n| n == name));
        if wanted {
            audit.announce(name);
        }
    }

    /// After a committed write: every cached read is stale.
    pub async fn written(&self) {
        self.cache.invalidate().await;
    }

    /// After grants, row policies or memberships change: rebuild this process's
    /// enforcer and tell other instances through Redis. Only `shared/saved.rs` calls it.
    pub async fn policies_changed(&self) {
        self.enforcer.reset();
        self.cache.publish("policies", "reload").await;
    }

    /// Listen for reload messages from other instances (runs until the process ends).
    pub fn listen_for_policy_changes(self: &Arc<Self>) {
        let me = self.clone();
        tokio::spawn(async move {
            loop {
                let slot = me.clone();
                me.cache
                    .subscribe("policies", move |_| slot.enforcer.reset())
                    .await;
                tokio::time::sleep(Duration::from_secs(5)).await;
            }
        });
    }
}
