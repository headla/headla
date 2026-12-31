//! ItemService: reading (cached in Redis per caller) and writing items. casbin
//! decides whether the privilege is allowed, column grants trim what is read or
//! written, and PostgreSQL row-level security decides which rows.

pub mod export;
#[cfg(test)]
mod one_to_one_world;
mod read;
#[cfg(test)]
mod relation_world;
pub mod revisions;
mod rights;
mod row;
mod write;

pub(crate) use read::display_of;
pub use read::Listed;

#[cfg(test)]
#[path = "items_tests.rs"]
mod tests;

use crate::shared::context::Context;
use crate::shared::crud::CrudService;
use headla_access::Access;
use headla_cache::CACHE_TTL_SECS;
use headla_core::*;
use headla_db::{ItemRepository, Repositories};
use headla_events::Event;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::sync::Arc;

/// The event for a committed change of one item.
pub(super) fn item_event(name: &str, coll: &str, id: Key, who: &Caller) -> Event {
    Event::item(name, coll, id, (who.user.clone(), who.request.clone()))
}

/// A missing item and one the caller's row policy hides get the same answer.
pub(super) fn item_not_found() -> ApiError {
    ApiError::not_found("Item not found.")
}

#[derive(Clone)]
pub struct ItemService {
    ctx: Arc<Context>,
    items: Arc<dyn ItemRepository>,
    /// The turns of the exports; every clone of the service shares them.
    exports: export::Turns,
    given: Option<Arc<Access>>,
}

crate::opaque_debug!(ItemService);

impl CrudService for ItemService {
    fn ctx(&self) -> &Context {
        &self.ctx
    }

    fn given_access(&self) -> Option<Arc<Access>> {
        self.given.clone()
    }
}

fn digest(text: &str) -> String {
    Sha256::digest(text.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// The item service, wired to its repository.
pub(crate) fn build(ctx: &Arc<Context>, repos: &Repositories) -> ItemService {
    ItemService::new(ctx.clone(), repos.items.clone())
}

impl ItemService {
    /// The key of an item of `coll` as a request names it: a whole number in a number collection, a UUID in a UUID collection, a
    /// text key in a text collection.
    /// Any other text is not found, so a key of the wrong kind never reaches the database.
    /// A caller without a right to `coll` is refused before the key is read, or the kind of its keys would tell that a hidden
    /// collection is there (issue #1376).
    pub async fn key(&self, coll: &str, raw: &str, caller: &Caller) -> ApiResult<Key> {
        let kind = self.known(coll, caller).await?.id_spec().key_kind();
        kind.parse(raw).ok_or_else(item_not_found)
    }

    /// The collection `coll`, for a caller who holds a right to its items. For anyone else a collection that is there and one that is
    /// not get the same refusal.
    pub async fn known(&self, coll: &str, caller: &Caller) -> ApiResult<Collection> {
        let a = self.access().await?;
        let holds = PRIVILEGES.iter().any(|p| a.can(caller, coll, p));
        let found = a.collection(coll).filter(|_| holds);
        found.cloned().ok_or_else(ApiError::forbidden)
    }

    pub fn new(ctx: Arc<Context>, items: Arc<dyn ItemRepository>) -> ItemService {
        ItemService {
            ctx,
            items,
            exports: export::Turns::new(),
            given: None,
        }
    }

    /// This service for one piece of work that is checked with `access` from its start to its end.
    fn with_access(&self, access: Arc<Access>) -> ItemService {
        ItemService {
            given: Some(access),
            ..self.clone()
        }
    }

    /// Redis key for one read by one caller. It holds every role whose grants the caller holds, so an answer saved while a base
    /// changes is never read by the caller who no longer holds it (issue #1128).
    async fn cache_key(
        &self,
        kind: &str,
        coll: &str,
        extra: &str,
        q: &Query,
        caller: &Caller,
    ) -> Option<String> {
        let g = self.ctx.cache.generation().await?;
        let text = format!(
            "{coll}|{extra}|{q:?}|{:?}|{}|{}",
            caller.user,
            caller.granting_roles().join(","),
            caller.superuser
        );
        Some(self.ctx.cache.key(g, kind, &digest(&text)))
    }

    async fn cached(&self, key: &Option<String>) -> Option<Value> {
        let hit = self.ctx.cache.get(key.as_deref()?).await?;
        serde_json::from_str(&hit).ok()
    }

    async fn remember(&self, key: Option<String>, v: &Value) {
        if let Some(k) = key {
            self.ctx.cache.set(&k, &v.to_string(), CACHE_TTL_SECS).await;
        }
    }
}
