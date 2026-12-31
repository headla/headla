//! Keeping a file that was accepted: its item, then its bytes under the key the database gave the item. A file whose bytes cannot be stored leaves
//! no item behind, whether or not anybody still waits for the answer (issue #1612).

use super::owner::Owner;
use super::storage::{self, Storage};
use super::{FileService, Share, COLLECTION};
use crate::items::ItemService;
use headla_core::*;
use serde_json::Value;
use std::sync::Arc;
use tokio::sync::OnceCell;

/// The key the bytes of file `id` are kept under, and the type the whole file was found to have when it was uploaded (empty when the item has
/// none). Whoever asks has checked the caller.
pub(super) async fn key_and_type(items: &ItemService, id: i64) -> ApiResult<(String, String)> {
    let (key, system) = (Key::from(id), Caller::system(None));
    let item = items
        .get(COLLECTION, key, &Query::default(), &system)
        .await?;
    let kind = item["type"].as_str().unwrap_or_default().to_string();
    match item["storage"].as_str() {
        Some(key) if storage::valid_key(key) => Ok((key.to_string(), kind)),
        _ => Err(ApiError::not_found("File not found.")),
    }
}

/// What it takes to keep one file of `caller`.
struct Keeping {
    items: ItemService,
    storage: Arc<dyn Storage>,
    owner: Owner,
    claimed: Arc<OnceCell<()>>,
    caller: Caller,
}

impl FileService {
    /// Make the item `meta` and store its `bytes`; returns the key of the item. The work is a task of its own: it goes on when the request is given
    /// up, so it ends with both or with neither. It holds the `share`, because the bytes are in memory until it ends.
    pub(super) async fn keep(
        &self,
        meta: Value,
        bytes: Vec<u8>,
        share: Option<Share>,
        caller: &Caller,
    ) -> ApiResult<i64> {
        let keeping = Keeping {
            items: self.items.clone(),
            storage: self.storage.clone(),
            owner: self.owner(),
            claimed: self.claimed.clone(),
            caller: caller.clone(),
        };
        // A task does not belong to the request that starts it, so it is told again whose connections it takes (issue
        // #1978) and that its queries have the time limit.
        let work = tokio::spawn(headla_db::for_same_caller(headla_db::in_request(
            async move {
                let _share = share;
                keeping.run(&meta, bytes).await
            },
        )));
        let kept = work.await;
        kept.map_err(|e| ApiError::internal(format!("keeping a file stopped: {e}")))?
    }
}

impl Keeping {
    async fn run(&self, meta: &Value, bytes: Vec<u8>) -> ApiResult<i64> {
        let made = self.items.create(COLLECTION, meta, &self.caller).await?;
        let id = made
            .number()
            .ok_or_else(|| ApiError::internal("a file has a number key"))?;
        let stored = match key_and_type(&self.items, id).await {
            Ok((key, _)) => self.store(key, bytes).await,
            Err(e) => Err(e),
        };
        if let Err(e) = &stored {
            // The client may be gone, and then no answer tells of it.
            tracing::error!(file = id, error = %e, "a file could not be stored; its item is removed");
            self.remove(id).await;
        }
        stored.map(|()| id)
    }

    /// Store the bytes, in a task of their own: a driver that panics is a write that failed. The place is claimed for this project before its
    /// first file (issue #1863): the store may not have answered at the start, and another project would take a place without a marker.
    async fn store(&self, key: String, bytes: Vec<u8>) -> ApiResult<()> {
        let (storage, owner) = (self.storage.clone(), self.owner.clone());
        let claimed = self.claimed.clone();
        let write = tokio::spawn(headla_db::for_same_caller(headla_db::in_request(
            async move {
                claimed.get_or_try_init(|| owner.hold()).await?;
                storage.put(&key, bytes).await
            },
        )));
        let written = write.await;
        written.map_err(|e| ApiError::internal(format!("storing a file stopped: {e}")))?
    }

    /// Remove the item of a file without bytes. The person who uploads may have no right to delete, so Headla does it.
    async fn remove(&self, id: i64) {
        let system = Caller::system(self.caller.user.clone());
        let removed = self.items.delete(COLLECTION, Key::from(id), &system).await;
        if let Err(e) = removed {
            tracing::error!(file = id, error = %e, "the item of a file without bytes could not be removed");
        }
    }
}
