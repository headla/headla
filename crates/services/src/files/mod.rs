//! Files (issue #3): upload, download, resized copies, metadata and delete. A file is an item of the collection `files` (`definition`), so who may
//! do what follows the grants and row policies of that collection, and the bytes are kept by a [`Storage`] driver (one of `drivers`, chosen by `choice`, or `Memory`) under a
//! key the database made. This file is the service and its wiring; the work is in `upload` (what comes in), `serve` (what goes out) and `change`
//! (metadata and delete).

mod ahead;
mod camera;
mod change;
pub mod choice;
pub mod codecs;
pub mod content;
mod copies;
pub mod definition;
pub mod drivers;
mod intake;
mod keep;
pub mod local;
mod making;
pub mod owner;
pub mod s3;
mod s3_bound;
mod s3_endpoint;
mod s3_list;
mod s3_write;
mod serve;
pub mod storage;
pub mod sweep;
mod turns;
mod unkept;
mod upload;

#[cfg(test)]
#[path = "files_tests.rs"]
mod tests;

use crate::items::revisions::RevisionService;
use crate::items::ItemService;
use crate::model::SchemaService;
use crate::shared::context::Context;
use crate::shared::crud::CrudService;
use copies::Copies;
use headla_core::files::Limits;
use headla_core::*;
use headla_db::{Repositories, SettingsRepository};
use intake::Intake;
use making::Making;
use serde_json::Value;
use std::sync::Arc;
use storage::{Memory, Storage};
use tokio::sync::OnceCell;
use turns::Turns;
use unkept::Unkept;

pub use ahead::Ahead;
pub(crate) use change::{as_written, fit_name, with_fitting_name};
pub use content::{Chunks, Content, CHUNK};
pub use headla_core::files::COLLECTION;
pub use intake::Share;
pub use serve::{Served, SNIFF_MOST};
pub use upload::Upload;

pub struct FileService {
    ctx: Arc<Context>,
    items: ItemService,
    revisions: RevisionService,
    schema: SchemaService,
    settings: Arc<dyn SettingsRepository>,
    storage: Arc<dyn Storage>,
    /// Set once the place is known to be this project's (`keep`).
    claimed: Arc<OnceCell<()>>,
    limits: Limits,
    intake: Intake,
    resizing: Turns,
    making: Making,
    copies: Copies,
    unkept: Unkept,
}

crate::opaque_debug!(FileService);

impl CrudService for FileService {
    fn ctx(&self) -> &Context {
        &self.ctx
    }
}

/// The file service, wired to its repositories, with bytes kept in memory and the default limits (the server gives it a disk).
pub(crate) fn build(ctx: &Arc<Context>, repos: &Repositories) -> FileService {
    FileService {
        ctx: ctx.clone(),
        items: crate::items::build(ctx, repos),
        revisions: crate::items::revisions::build(ctx, repos),
        schema: crate::model::build(ctx, repos),
        settings: repos.settings.clone(),
        storage: Arc::new(Memory::default()),
        claimed: Arc::default(),
        limits: Limits::default(),
        intake: Intake::new(&Limits::default()),
        resizing: Turns::new(),
        making: Making::default(),
        copies: Copies::default(),
        unkept: Unkept::default(),
    }
}

impl FileService {
    /// The service with another place for the bytes and other limits.
    pub fn configured(mut self, storage: Arc<dyn Storage>, limits: Limits) -> FileService {
        self.storage = storage;
        self.claimed = Arc::default();
        self.intake = Intake::new(&limits);
        self.limits = limits;
        self
    }

    /// The place the bytes are kept: the self-test reads its keys to see what the sweep forgot (issue #288).
    pub fn storage(&self) -> Arc<dyn Storage> {
        self.storage.clone()
    }

    /// Whose files the place holds: the start claims it, and the sweep asks before it removes anything (issue #1863).
    pub fn owner(&self) -> owner::Owner {
        owner::Owner::new(self.storage.clone(), self.settings.clone())
    }

    /// What may be uploaded.
    pub fn limits(&self) -> &Limits {
        &self.limits
    }

    /// The share of the memory for uploads that one upload holds: whoever reads the bytes over a connection takes it before the first one, and
    /// hands it on with the file ([`Upload::share`]). Waits for room; refused when there is none in time (issue #1489). The uploads of one person,
    /// API tokens included, hold a half of the memory at most (issue #1612).
    pub async fn begin(&self, caller: &Caller) -> ApiResult<Share> {
        self.intake.begin(upload::recorded_person(caller)?).await
    }

    /// Make the collection `files` when the project has none. Safe to call at every start.
    pub async fn ensure(&self) -> ApiResult<()> {
        let sys = Caller::system(None);
        if self.access().await?.collection(COLLECTION).is_some() {
            return Ok(());
        }
        self.schema
            .create_system_collection(definition::collection(), &sys)
            .await?;
        self.schema
            .update_collection(COLLECTION, &definition::titled(), &sys)
            .await
    }

    /// The key the bytes of file `id` are kept under (the caller has been checked by the caller of this).
    async fn key_of(&self, id: i64) -> ApiResult<String> {
        self.key_and_type(id).await.map(|(key, _)| key)
    }

    /// The key as [`key_of`](Self::key_of) gives it, and the type the whole file was found to have when it was uploaded (empty when the item has none).
    async fn key_and_type(&self, id: i64) -> ApiResult<(String, String)> {
        keep::key_and_type(&self.items, id).await
    }

    /// The metadata of file `id` as the caller may read it (404 for a file that is not there or that a row policy hides).
    pub async fn get(&self, id: i64, caller: &Caller) -> ApiResult<Value> {
        self.items
            .get(COLLECTION, Key::from(id), &Query::default(), caller)
            .await
    }
}
